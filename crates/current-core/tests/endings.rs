//! What a run stores while another program holds the database, and how its end is kept.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use common::{Fault, HELD_UP, KEY, Lab, options, send};
use current_core::{Core, ErrorReason, SimulationStatus};
use rusqlite::Connection;
use serde_json::{Value, json};

fn database(lab: &Lab) -> Connection {
    let db = Connection::open(lab.dir.path().join("current.db")).unwrap();
    db.busy_timeout(Duration::from_secs(20)).unwrap();
    db
}

/// Holds the only write lock for longer than one write waits for it.
fn hold(lab: &Lab) -> std::thread::JoinHandle<()> {
    let db = database(lab);
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(11_500));
        db.execute_batch("ROLLBACK").unwrap();
    })
}

/// Waits until the endpoint has been asked for something with this text in it.
async fn asked_for(lab: &Lab, text: &str) {
    for _ in 0..2_000 {
        let seen = lab.model.seen.lock().unwrap().clone();
        if seen.iter().any(|body| body.to_string().contains(text)) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("nobody asked for {text}");
}

/// The lock is taken while the last answers of a step, and while the report, are on their
/// way, so the write that follows runs into it.
#[tokio::test(flavor = "multi_thread")]
async fn a_busy_database_costs_a_run_neither_a_step_nor_its_end() {
    for moment in ["in private", "research reports"] {
        let lab = Lab::new("openai", Fault::None, 300).await;
        let mut config = lab.config();
        config["concurrency"] = json!(12);
        config["rounds"] = json!(0);
        config["events"] = json!([]);
        let id = lab.create(config).await;
        lab.call("simulations/run", json!({"id": id})).await;
        asked_for(&lab, moment).await;
        let held = hold(&lab);
        let state = lab.wait(&id).await;
        assert_eq!(state["status"], "completed", "{moment}: {state}");
        let results = lab.call("simulations/results", json!({"id": id})).await;
        assert_eq!(results["answered"], 12);
        assert!(results["report"].is_object(), "{moment}: {results}");
        held.join().unwrap();
    }
}

/// Waits until the state of a run says that its end could not be stored.
async fn until_unsaved(lab: &Lab, id: &str) {
    let mut error = Value::Null;
    for _ in 0..600 {
        let state = lab.call("simulations/progress", json!({"id": id})).await;
        assert_eq!(state["status"], "running", "{state}");
        error = state["error"].clone();
        if error.is_string() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let error = error.as_str().unwrap();
    assert!(error.contains("is not saved yet"), "{error}");
}

/// Whatever keeps the end from being stored, it is tried again, and the state says why.
#[tokio::test(flavor = "multi_thread")]
async fn the_end_of_a_run_is_stored_as_soon_as_that_works() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let db = database(&lab);
    db.execute_batch(
        "CREATE TRIGGER no_end BEFORE UPDATE OF status ON simulations
         WHEN NEW.status = 'completed' BEGIN SELECT RAISE(ABORT, 'disk trouble'); END",
    )
    .unwrap();
    let id = lab.create(lab.config()).await;
    lab.call("simulations/run", json!({"id": id})).await;
    until_unsaved(&lab, &id).await;
    for (route, body) in [
        ("simulations/progress", json!({"id": id})),
        ("simulations/get", json!({"id": id})),
        ("simulations/list", json!({})),
        ("library/read", json!({})),
    ] {
        let read = lab.call(route, body).await;
        let one = [&read, &read[0], &read["simulations"][0]]
            .into_iter()
            .find(|one| one["id"] == id.as_str());
        assert_eq!(one.unwrap()["endUnsaved"], true, "{route}: {read}");
    }
    db.execute_batch("DROP TRIGGER no_end").unwrap();
    let state = lab.wait(&id).await;
    assert_eq!(state["status"], "completed", "{state}");
    assert_eq!(state["endUnsaved"], false);
    assert_eq!(state["error"], Value::Null);
    assert_eq!(state["headline"]["support"]["total"], 12);
}

/// Has another process find the run without a sign of life.
fn take_for_interrupted(db: &Connection, other: &Arc<Core>, id: &str) {
    let begun = Instant::now();
    // A heartbeat in between brings it back, so this may take a few tries.
    loop {
        let sql = "UPDATE simulations SET heartbeat_at = 1 WHERE status = 'running'";
        db.execute(sql, []).unwrap();
        let found = other.simulations(None).unwrap();
        let one = found.into_iter().find(|one| one.id == id).unwrap();
        if one.error_reason == Some(ErrorReason::Interrupted) {
            assert_eq!(one.status, SimulationStatus::Failed);
            return;
        }
        assert!(begun.elapsed() < HELD_UP, "nobody took it for interrupted");
    }
}

/// The state of the run once it has this status, or after a while as it is.
async fn until_status(lab: &Lab, id: &str, status: &str) -> Value {
    let mut state = Value::Null;
    for _ in 0..600 {
        state = lab.call("simulations/progress", json!({"id": id})).await;
        if state["status"] == status && state["errorReason"] != "interrupted" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    state
}

/// The same holds for a run that somebody stopped, or that failed for a reason of its own.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_keeps_its_own_end_also_after_it_was_taken_for_interrupted() {
    for (status, reason) in [
        ("cancelled", Value::Null),
        ("failed", json!("key_rejected")),
    ] {
        let lab = Lab::scripted(move |_, reply| match status {
            "failed" => json!({"status": 401}),
            _ => reply,
        })
        .await;
        let db = database(&lab);
        db.execute_batch(
            "CREATE TRIGGER no_end BEFORE UPDATE OF status ON simulations
             WHEN NEW.status <> 'running' AND NEW.error_reason IS NOT 'interrupted'
             BEGIN SELECT RAISE(ABORT, 'disk trouble'); END",
        )
        .unwrap();
        let other = Core::open(lab.dir.path(), options()).unwrap();
        let id = lab.create(lab.config()).await;
        lab.call("simulations/run", json!({"id": id})).await;
        if status == "cancelled" {
            asked_for(&lab, "Would guests accept").await;
            lab.call("simulations/cancel", json!({"id": id})).await;
        }
        until_unsaved(&lab, &id).await;
        take_for_interrupted(&db, &other, &id);
        db.execute_batch("DROP TRIGGER no_end").unwrap();
        let state = until_status(&lab, &id, status).await;
        assert_eq!(state["status"], status, "{state}");
        assert_eq!(state["errorReason"], reason, "{state}");
        assert_eq!(state["error"].is_string(), status == "failed", "{state}");
    }
}

/// While its end cannot be stored, another process can take a complete run for interrupted.
/// It still ends as completed, and only a new start takes that away.
#[tokio::test(flavor = "multi_thread")]
async fn a_complete_run_ends_as_completed_also_after_it_was_taken_for_interrupted() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let db = database(&lab);
    db.execute_batch(
        "CREATE TRIGGER no_end BEFORE UPDATE OF status ON simulations
         WHEN NEW.status = 'completed' BEGIN SELECT RAISE(ABORT, 'disk trouble'); END",
    )
    .unwrap();
    let other = Core::open(lab.dir.path(), options()).unwrap();
    let id = lab.create(lab.config()).await;
    lab.call("simulations/run", json!({"id": id})).await;
    until_unsaved(&lab, &id).await;
    take_for_interrupted(&db, &other, &id);
    db.execute_batch("DROP TRIGGER no_end").unwrap();
    let state = until_status(&lab, &id, "completed").await;
    assert_eq!(state["status"], "completed", "{state}");
    assert_eq!(state["error"], Value::Null);
    assert_eq!(state["errorReason"], Value::Null);
    assert_eq!(state["headline"]["support"]["total"], 12);
}

fn count_headlines(db: &Connection) {
    db.execute_batch(
        "CREATE TABLE written (id TEXT);
         CREATE TRIGGER counted AFTER UPDATE OF headline ON simulations
         WHEN NEW.headline IS NOT NULL BEGIN INSERT INTO written VALUES (NEW.id); END",
    )
    .unwrap();
}

/// Key numbers take the whole run to compute, so that happens once and not in each round.
#[tokio::test(flavor = "multi_thread")]
async fn key_numbers_are_computed_once_when_a_run_is_over() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let db = database(&lab);
    count_headlines(&db);
    let mut config = lab.config();
    config["rounds"] = json!(8);
    let id = lab.create(config).await;
    let state = lab.finish(&id).await;
    assert_eq!(state["headline"]["support"]["total"], 12, "{state}");
    let written: u32 = db
        .query_row("SELECT count(*) FROM written", [], |row| row.get(0))
        .unwrap();
    assert_eq!(written, 1);
}

/// A run whose program went away gets them from whoever finds it. They are those of a run
/// that was stopped: without a final poll nobody has a final answer to a question.
#[tokio::test(flavor = "multi_thread")]
async fn an_interrupted_run_gets_its_key_numbers_too() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let db = database(&lab);
    // With its final poll, stopped before that, and stopped before anyone spoke in a round.
    for lost in ["", "'final'", "'final', 'round'"] {
        let (id, ..) = lab.run(lab.config()).await;
        let polled = lost.is_empty();
        if !polled {
            let gone = format!(
                "DELETE FROM agent_states WHERE stage IN ({lost}) AND agent_id IN
                 (SELECT id FROM agents WHERE simulation_id = ?1)"
            );
            assert!(db.execute(&gone, [&id]).unwrap() >= 12);
        }
        db.execute(
            "UPDATE simulations SET status = 'running', run_token = 'gone', heartbeat_at = 0, headline = NULL WHERE id = ?1",
            [&id],
        )
        .unwrap();
        let other: Arc<Core> = Core::open(lab.dir.path(), options()).unwrap();
        let state = send(&other, "simulations/progress", json!({"id": id}))
            .await
            .unwrap();
        assert_eq!(state["status"], "failed", "{state}");
        let headline = &state["headline"];
        assert_eq!(headline["support"]["total"], 12, "{state}");
        assert_eq!(headline["topDecision"].is_object(), polled, "{state}");
        let results = lab.call("simulations/results", json!({"id": id})).await;
        assert_eq!(headline["support"], results["support"]["latest"]["support"]);
    }
}

fn record(lab: &Lab) -> String {
    std::fs::read_to_string(lab.dir.path().join("current.log")).unwrap_or_default()
}

/// Neither a key nor what the people said gets into the record.
fn assert_discreet(lab: &Lab, record: &str) {
    assert!(!record.contains(KEY), "{record}");
    let db = database(lab);
    let mut texts = db
        .prepare(
            "SELECT content FROM posts UNION SELECT text FROM open_answers
             UNION SELECT name FROM agents UNION SELECT context FROM (SELECT 'A cafe in a small town' AS context)",
        )
        .unwrap();
    let texts: Vec<String> = texts
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(texts.len() > 5);
    for text in texts {
        assert!(!record.contains(&text), "{text} is in {record}");
    }
}

/// A run gets over writes that fail beside its answers, and each leaves a line behind.
#[tokio::test(flavor = "multi_thread")]
async fn writes_that_a_run_can_do_without_are_on_record() {
    for (doing, column, only) in [
        (
            "keeping the key numbers of a run",
            "headline",
            "NEW.headline IS NOT NULL",
        ),
        (
            "showing that a run is alive",
            "heartbeat_at",
            "OLD.status = 'running'",
        ),
        (
            "saving the progress of a run",
            "progress",
            "OLD.status = 'running' AND NEW.status = 'running'",
        ),
    ] {
        // Built here, so that no scanner takes this file for a leak.
        let key = format!("sk-{}", "a1B2c3D4e5F6".repeat(4));
        let lab = Lab::new("openai", Fault::None, 0).await;
        database(&lab)
            .execute_batch(&format!(
                "CREATE TRIGGER trouble BEFORE UPDATE OF {column} ON simulations
                 WHEN {only} BEGIN SELECT RAISE(ABORT, 'disk trouble with {key}'); END"
            ))
            .unwrap();
        let (_, state, _) = lab.run(lab.config()).await;
        assert_eq!(state["status"], "completed", "{doing}: {state}");
        let record = record(&lab);
        let lines: Vec<&str> = (record.lines())
            .filter(|line| line.contains(&format!(" {doing}: ")))
            .collect();
        assert_eq!(lines.len(), 1, "{doing}: {record}");
        // The database says for all its writes what the system reported.
        assert!(record.contains("(disk trouble with [hidden]"), "{record}");
        assert!(!record.contains("a1B2"), "{record}");
        assert_discreet(&lab, &record);
    }
}

/// The run says why the last batch failed. The reasons of the others are on record.
#[tokio::test(flavor = "multi_thread")]
async fn every_reason_for_a_failed_batch_is_on_record() {
    for (batch, issue) in [
        (
            "For every post",
            "Some posts could not be sorted into themes.",
        ),
        (
            "People were asked",
            "Some open answers could not be grouped.",
        ),
    ] {
        let count = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let lab = Lab::scripted(move |ask, reply| {
            if !ask.user.contains(batch) || ask.again {
                return reply;
            }
            match count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) {
                // Refused for good, so that it is not sent again.
                0 => json!({"status": 404}),
                1 => json!({"status": 401}),
                _ => reply,
            }
        })
        .await;
        let mut config = lab.config();
        config["population"]["size"] = json!(120);
        config["rounds"] = json!(0);
        config["events"] = json!([]);
        config["concurrency"] = json!(1);
        let (_, state, results) = lab.run(config).await;
        assert_eq!(state["status"], "completed", "{state}");
        let issues = results["reliability"]["issues"].to_string();
        assert!(issues.contains(issue), "{issues}");
        let record = record(&lab);
        let lines: Vec<&str> = (record.lines())
            .filter(|line| line.contains(" asking the model, in the phase Themes: "))
            .collect();
        assert_eq!(lines.len(), 2, "{batch}: {record}");
        assert!(
            lines[0].contains("did not find") && lines[1].contains("(401)"),
            "{record}"
        );
        assert_discreet(&lab, &record);
    }
}

/// Tells the run to stop and measures how long it takes until its end is stored.
async fn stop(core: &Arc<Core>) -> Duration {
    let started = Instant::now();
    core.close();
    while !core.is_idle() {
        assert!(started.elapsed() < HELD_UP, "still going");
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    started.elapsed()
}

/// A program that quits waits a few seconds for its runs. Whatever a run is waiting for, it
/// gives that up at once and ends as stopped, with what it has.
#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_run_waits_for_nothing() {
    const LONG: u64 = 60_000;
    let limited = json!({"status": 429, "retryAfter": "40"});
    let down = json!({"status": 500, "retryAfter": "40"});
    let report = "research reports";
    for (what, moment, fault, phase, round) in [
        (
            "a pause for the rate",
            "Refills become free",
            limited.clone(),
            "rounds",
            1,
        ),
        (
            "a pause before a retry",
            "Refills become free",
            down,
            "rounds",
            1,
        ),
        (
            "replies on their way",
            "Refills become free",
            json!({"heldMs": LONG}),
            "rounds",
            1,
        ),
        (
            "the final poll",
            "Now answer in private",
            json!({"heldMs": LONG}),
            "final",
            3,
        ),
        (
            "themes",
            "main topics",
            json!({"heldMs": LONG}),
            "themes",
            3,
        ),
        ("the report", report, json!({"heldMs": LONG}), "report", 3),
        ("a pause in the report", report, limited, "report", 3),
    ] {
        let lab = Lab::scripted(move |ask, reply| {
            if ask.user.contains(moment) || ask.system.contains(moment) {
                return fault.clone();
            }
            reply
        })
        .await;
        // Pauses as long as in the app, not the short ones of the other tests.
        let core = Core::open(lab.dir.path(), current_core::CoreOptions::default()).unwrap();
        let id = lab.create(lab.config()).await;
        send(&core, "simulations/run", json!({"id": id}))
            .await
            .unwrap();
        asked_for(&lab, moment).await;
        // Long enough for the answer to be a pause.
        tokio::time::sleep(Duration::from_millis(300)).await;
        let took = stop(&core).await;
        println!("{what}: {took:?}");
        let state = lab.call("simulations/progress", json!({"id": id})).await;
        assert_eq!(state["status"], "cancelled", "{what}: {state}");
        assert_eq!(state["error"], Value::Null, "{what}: {state}");
        assert_eq!(state["progress"]["phase"], phase, "{what}: {state}");
        assert_eq!(state["progress"]["round"], round, "{what}: {state}");
        let stored = lab.call("simulations/get", json!({"id": id})).await;
        assert!(stored["finishedAt"].is_string(), "{what}: {stored}");
        assert_eq!(state["headline"]["support"]["total"], 12, "{what}: {state}");
        let results = lab.call("simulations/results", json!({"id": id})).await;
        assert_eq!(results["report"], Value::Null);
        assert!(took < QUIT_LATE, "{what}: {took:?}");
    }
}

/// Less than the 5 s that the app waits for its runs when it quits, so that a run which uses
/// them up is noticed.
const QUIT_LATE: Duration = Duration::from_secs(4);

/// Starts a run and waits until people are being asked.
async fn started(lab: &Lab) -> String {
    let id = lab.create(lab.config()).await;
    lab.call("simulations/run", json!({"id": id})).await;
    asked_for(lab, "Would guests accept").await;
    id
}

/// An app that quits does so between two rounds as well as during a long reply. Its runs end
/// like stopped ones, not like ones that were cut off.
#[tokio::test(flavor = "multi_thread")]
async fn an_app_that_quits_stops_its_runs_first() {
    let lab = Lab::new("openai", Fault::None, 400).await;
    let (first, second) = (started(&lab).await, started(&lab).await);
    let mut own = lab.call("app/info", json!({})).await["ownRuns"].clone();
    own.as_array_mut()
        .unwrap()
        .sort_by_key(|id| *id != first.as_str());
    assert_eq!(own, json!([first, second]));

    let stopped = lab.call("app/runs/stop", json!({})).await;
    assert_eq!(stopped, json!({"stillRunning": []}));
    // Read as they are, without waiting: the ends are stored.
    let db = database(&lab);
    for id in [&first, &second] {
        let end: (String, Option<String>, bool) = db
            .query_row(
                "SELECT status, error, finished_at IS NOT NULL FROM simulations WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(end, ("cancelled".to_owned(), None, true));
    }
    assert_eq!(lab.call("app/info", json!({})).await["ownRuns"], json!([]));

    // Somebody who stays after all can go on.
    let again = started(&lab).await;
    assert_eq!(lab.wait(&again).await["status"], "completed");
}

/// Nothing keeps an app from quitting for long, not even a database that is held.
#[tokio::test(flavor = "multi_thread")]
async fn quitting_waits_only_so_long() {
    let lab = Lab::new("openai", Fault::None, 100).await;
    let id = started(&lab).await;
    let db = database(&lab);
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let stopping = lab.core.stop_all_runs(Duration::from_millis(300));
    let left = tokio::time::timeout(QUIT_LATE, stopping).await;
    assert_eq!(left.unwrap().unwrap(), std::slice::from_ref(&id));
    db.execute_batch("ROLLBACK").unwrap();
    assert_eq!(lab.wait(&id).await["status"], "cancelled");
}

/// A stop works at once, also while requests wait to be counted because another program holds
/// the database. The state says so until the end can be stored.
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_does_not_wait_for_the_database() {
    let lab = Lab::new("openai", Fault::None, 100).await;
    let id = started(&lab).await;
    let db = database(&lab);
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    // Longer than a reply takes, so that the next requests wait to be counted.
    tokio::time::sleep(Duration::from_millis(400)).await;
    let begun = Instant::now();
    lab.call("simulations/cancel", json!({"id": id})).await;
    assert!(begun.elapsed() < HELD_UP, "the answer waited");
    loop {
        let state = lab.call("simulations/progress", json!({"id": id})).await;
        let error = state["error"].as_str().unwrap_or_default();
        if error.contains("is not saved yet") {
            break;
        }
        assert!(begun.elapsed() < HELD_UP, "{state}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    db.execute_batch("ROLLBACK").unwrap();
    let free = Instant::now();
    let state = lab.wait(&id).await;
    assert_eq!(state["status"], "cancelled");
    assert_eq!(state["error"], Value::Null);
    assert!(free.elapsed() < HELD_UP, "stored late");
}
