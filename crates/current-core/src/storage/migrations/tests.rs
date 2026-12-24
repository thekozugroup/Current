//! Databases of earlier versions, and one of a later one.

use std::fs;

use super::*;
use crate::{
    model::SimulationStatus,
    storage::{INTERRUPTED, Store},
};

/// A database as an earlier version left it, with a row in every table that matters.
pub(in crate::storage) fn database_of_version(path: &Path, version: usize) {
    let old = Connection::open(path).unwrap();
    old.execute_batch(MIGRATIONS[0]).unwrap();
    old.execute_batch(include_str!("../../../tests/fixtures/schema-v1.sql"))
        .unwrap();
    for step in &MIGRATIONS[1..version] {
        old.execute_batch(step).unwrap();
    }
    if version > 2 {
        old.execute(
            "UPDATE agent_states SET unclear = '[\"stance\",\"o1\"]', copied_example = 1 WHERE agent_id = 'a1'",
            [],
        )
        .unwrap();
    }
    if version > 1 {
        old.execute(
            "INSERT INTO issues (simulation_id, phase, message) VALUES ('sim1', 'rounds', 'Old trouble')",
            [],
        )
        .unwrap();
    }
    old.pragma_update(None, "user_version", version as i64)
        .unwrap();
}

#[test]
fn upgrades_an_older_database_and_keeps_its_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("current.db");
    {
        let old = Connection::open(&path).unwrap();
        old.execute_batch(MIGRATIONS[0]).unwrap();
        old.pragma_update(None, "user_version", 1).unwrap();
        old.execute_batch(include_str!("../../../tests/fixtures/schema-v1.sql"))
            .unwrap();
    }

    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.spaces().unwrap()[0].name, "Old space");
    let provider = store.provider("p1").unwrap();
    assert_eq!((provider.timeout_secs, provider.models.len()), (120, 2));
    let simulation = store.simulation("sim1").unwrap();
    assert_eq!(simulation.status, SimulationStatus::Completed);
    // Settings added since then take their defaults.
    assert!(simulation.config.stability_check);
    assert_eq!(simulation.config.question, "Will it land?");
    let data = store.run_data("sim1").unwrap();
    assert_eq!(
        (data.agents.len(), data.posts.len(), data.states.len()),
        (2, 2, 2)
    );
    assert!(!data.states[0].kept_stance && data.states[0].unclear.is_empty());
    // Values survive the move to a table that allows missing ones.
    assert!(
        data.states
            .iter()
            .all(|s| s.sentiment.is_some() && s.confidence.is_some())
    );
    assert_eq!(data.posts[1].parent_id.as_deref(), Some("post1"));

    let backup = Connection::open(dir.path().join("current.backup-v1.db")).unwrap();
    let names: i64 = backup
        .query_row("SELECT count(*) FROM agents", [], |row| row.get(0))
        .unwrap();
    assert_eq!(names, 2);

    // Opening again changes nothing.
    drop(store);
    assert_eq!(Store::open(dir.path()).unwrap().spaces().unwrap().len(), 1);
}

#[test]
fn every_earlier_version_is_copied_before_it_is_upgraded() {
    for version in 1..MIGRATIONS.len() {
        let dir = tempfile::tempdir().unwrap();
        database_of_version(&dir.path().join("current.db"), version);
        let store = Store::open(dir.path()).unwrap();
        let simulation = store.simulation("sim1").unwrap();
        assert_eq!(
            (simulation.revision, simulation.remote_text),
            (1, None),
            "{version}"
        );
        assert_eq!(simulation.config.question, "Will it land?");
        let data = store.run_data("sim1").unwrap();
        assert_eq!((data.agents.len(), data.states.len()), (2, 2));
        assert!(data.states.iter().all(|state| state.stance.is_some()));
        // What stayed unclear comes along from the version that first kept it.
        let mark = |id: &str| {
            let state = data.states.iter().find(|s| s.agent_id == id).unwrap();
            (state.unclear.join(" "), state.copied_example)
        };
        let kept = version > 2;
        let marked = if kept { "stance o1" } else { "" };
        assert_eq!(mark("a1"), (marked.to_owned(), kept), "{version}");
        assert_eq!(mark("a2"), (String::new(), false));
        assert_eq!(data.issues.len(), usize::from(version > 1));
        // Everything the results have now is computed from what was stored then.
        let results = crate::metrics::compute("sim1", simulation.status, &data).unwrap();
        assert!(results.sentiment.positive.is_some());
        assert!(results.opinion.iter().all(|p| p.consensus.score.is_some()));
        let notable: Vec<_> = (results.notable_posts.iter())
            .map(|post| (post.post_id.as_str(), post.replies))
            .collect();
        assert_eq!(notable, [("post1", 1)]);
        assert_eq!(results.voices.top[0].share, 1.0);
        assert!(data.issues.iter().all(|issue| issue.remote_text.is_none()));
        // A statement from before counts as written for the question it was saved with.
        let origin = store.statement_origin("sim1").unwrap();
        assert!(!origin.asks_something_else("Will it land?"));

        let copies: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains("backup"))
            .collect();
        assert_eq!(copies, [format!("current.backup-v{version}.db")]);
        let copy = Connection::open(dir.path().join(&copies[0])).unwrap();
        let number = |sql: &str| -> i64 { copy.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(number("PRAGMA user_version"), version as i64);
        assert_eq!(number("SELECT count(*) FROM agent_states"), 2);
        let columns = "SELECT count(*) FROM pragma_table_info('simulations') WHERE name = ";
        assert_eq!(
            number(&format!("{columns}'revision'")),
            i64::from(version > 3)
        );
        assert_eq!(
            number(&format!("{columns}'external_key'")),
            i64::from(version > 2)
        );
    }
}

/// Runs that were cut off under an earlier version say the same as those of today.
#[test]
fn an_old_word_for_a_run_that_was_cut_off_becomes_a_sentence() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("current.db");
    database_of_version(&path, 7);
    let old = Connection::open(&path).unwrap();
    old.execute_batch("UPDATE simulations SET status = 'failed', error = 'Interrupted'")
        .unwrap();
    drop(old);
    let simulation = Store::open(dir.path()).unwrap().simulation("sim1").unwrap();
    assert_eq!(simulation.error.as_deref(), Some(INTERRUPTED));
    assert_eq!(simulation.error_reason, Some(ErrorReason::Interrupted));
}

/// An endpoint that worked before there was a note of it needs no test after an update.
#[test]
fn an_endpoint_that_completed_a_run_counts_as_tested() {
    for (started, tested) in [("2026-02-01", Some("2026-02-02")), ("2025-12-01", None)] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("current.db");
        database_of_version(&path, 7);
        let old = Connection::open(&path).unwrap();
        old.execute(
            "UPDATE simulations SET started_at = ?1, finished_at = '2026-02-02',
                config = json_set(config, '$.providerId', 'p1')",
            [started],
        )
        .unwrap();
        drop(old);
        let provider = Store::open(dir.path()).unwrap().provider("p1").unwrap();
        assert_eq!(provider.tested_at.as_deref(), tested);
    }
}

#[test]
fn processes_that_upgrade_at_once_make_one_good_backup() {
    for _ in 0..5 {
        let dir = tempfile::tempdir().unwrap();
        {
            let old = Connection::open(dir.path().join("current.db")).unwrap();
            old.execute_batch(MIGRATIONS[0]).unwrap();
            old.pragma_update(None, "user_version", 1).unwrap();
            old.execute_batch(include_str!("../../../tests/fixtures/schema-v1.sql"))
                .unwrap();
            old.execute(
                "UPDATE providers SET headers = '{\"X-Gateway\":\"plain-secret\"}'",
                [],
            )
            .unwrap();
        }
        let start = std::sync::Barrier::new(6);
        std::thread::scope(|scope| {
            for _ in 0..6 {
                scope.spawn(|| {
                    start.wait();
                    let store = Store::open(dir.path()).unwrap();
                    assert_eq!(store.run_data("sim1").unwrap().states.len(), 2);
                });
            }
        });
        let backup = dir.path().join("current.backup-v1.db");
        let bytes = fs::read(&backup).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("plain-secret"));
        let version: i64 = Connection::open(&backup)
            .unwrap()
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 1, "the copy is of the old state");
        let leftovers = fs::read_dir(dir.path())
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .contains(".tmp")
            })
            .count();
        assert_eq!(leftovers, 0);
    }
}

#[test]
fn refuses_a_database_from_the_future() {
    let dir = tempfile::tempdir().unwrap();
    Connection::open(dir.path().join("current.db"))
        .unwrap()
        .pragma_update(None, "user_version", 999)
        .unwrap();
    let error = Store::open(dir.path()).unwrap_err();
    assert!(error.message.contains("newer version"));
    assert_eq!(error.reason, Some(ErrorReason::NewerData));
}

/// Such a copy has questions and answers in it, and nobody would look for it.
#[test]
fn a_copy_that_a_crash_left_unfinished_is_removed_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let id = "0123456789abcdef0123456789abcdef";
    let left = [
        format!("current.backup-v1.{id}.tmp"),
        format!("current.backup-v12.{id}.tmp"),
        // Without the copy, which can go first.
        format!("current.backup-v3.{id}.tmp-journal"),
        format!("current.backup-v3.{id}.tmp-wal"),
        format!("current.backup-v3.{id}.tmp-shm"),
    ];
    let others = [
        "current.backup-v1.db".to_owned(),
        "current.backup-v1.tmp".to_owned(),
        "current.backup-v1.0123.tmp".to_owned(),
        format!("current.backup-v.{id}.tmp"),
        format!("current.backup-vx.{id}.tmp"),
        format!("current.backup-v1.{id}.tmp.txt"),
        format!("current.backup-v1.{id}.tmp-other"),
        format!("my current.backup-v1.{id}.tmp"),
        format!("other.{id}.tmp"),
    ];
    let inside = dir.path().join("folder");
    fs::create_dir(&inside).unwrap();
    for name in left.iter().chain(&others) {
        fs::write(dir.path().join(name), "a copy").unwrap();
    }
    fs::write(inside.join(&left[0]), "a copy").unwrap();
    Store::open(dir.path()).unwrap();
    for name in &left {
        assert!(!dir.path().join(name).exists(), "{name}");
    }
    for name in &others {
        assert!(dir.path().join(name).exists(), "{name}");
    }
    assert!(inside.join(&left[0]).exists());
}
