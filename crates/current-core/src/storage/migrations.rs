//! Schema versions. `PRAGMA user_version` records which one a file has.
//!
//! Never edit a released migration. Add a new one at the end instead.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    path::Path,
};

use rusqlite::{Connection, TransactionBehavior};

use super::file::files;
use crate::{
    error::{ApiError, ErrorCode, ErrorReason},
    providers::is_secret_header,
    secrets::HIDDEN,
    util::{FolderLock, private_file},
};

pub(super) const MIGRATIONS: &[&str] = &[
    // 1: spaces, providers, simulations and everything a run produces.
    r"
    CREATE TABLE spaces (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        description TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    ) STRICT;
    CREATE TABLE providers (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        kind TEXT NOT NULL,
        base_url TEXT NOT NULL,
        default_model TEXT NOT NULL DEFAULT '',
        models TEXT NOT NULL DEFAULT '[]',
        headers TEXT NOT NULL DEFAULT '{}',
        api_key_env TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    ) STRICT;
    CREATE TABLE simulations (
        id TEXT PRIMARY KEY,
        space_id TEXT NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        status TEXT NOT NULL,
        config TEXT NOT NULL,
        progress TEXT NOT NULL,
        error TEXT,
        usage TEXT NOT NULL,
        headline TEXT,
        provider_name TEXT,
        model TEXT,
        proposition TEXT NOT NULL DEFAULT '',
        brief TEXT NOT NULL DEFAULT '',
        report TEXT,
        sample INTEGER NOT NULL DEFAULT 0,
        run_token TEXT,
        heartbeat_at INTEGER,
        cancel_requested INTEGER NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        started_at TEXT,
        finished_at TEXT
    ) STRICT;
    CREATE INDEX simulations_by_space ON simulations(space_id, created_at);
    CREATE TABLE agents (
        id TEXT PRIMARY KEY,
        simulation_id TEXT NOT NULL REFERENCES simulations(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        name TEXT NOT NULL,
        age INTEGER NOT NULL,
        occupation TEXT NOT NULL,
        location TEXT NOT NULL,
        traits TEXT NOT NULL,
        bio TEXT NOT NULL,
        influence REAL NOT NULL,
        activity REAL NOT NULL,
        segment_id TEXT
    ) STRICT;
    CREATE INDEX agents_by_simulation ON agents(simulation_id, position);
    CREATE TABLE follows (
        follower_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
        followee_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
        PRIMARY KEY (follower_id, followee_id)
    ) STRICT, WITHOUT ROWID;
    CREATE INDEX follows_by_followee ON follows(followee_id);
    CREATE TABLE themes (
        id TEXT PRIMARY KEY,
        simulation_id TEXT NOT NULL REFERENCES simulations(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        title TEXT NOT NULL,
        summary TEXT NOT NULL
    ) STRICT;
    CREATE INDEX themes_by_simulation ON themes(simulation_id, position);
    CREATE TABLE posts (
        id TEXT PRIMARY KEY,
        simulation_id TEXT NOT NULL REFERENCES simulations(id) ON DELETE CASCADE,
        seq INTEGER NOT NULL,
        round INTEGER NOT NULL,
        agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
        kind TEXT NOT NULL,
        parent_id TEXT REFERENCES posts(id) ON DELETE CASCADE,
        content TEXT NOT NULL,
        theme_id TEXT REFERENCES themes(id) ON DELETE SET NULL,
        UNIQUE (simulation_id, seq)
    ) STRICT;
    CREATE INDEX posts_by_agent ON posts(agent_id);
    CREATE INDEX posts_by_parent ON posts(parent_id);
    CREATE INDEX posts_by_theme ON posts(theme_id);
    CREATE TABLE reactions (
        agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
        post_id TEXT NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
        round INTEGER NOT NULL,
        kind TEXT NOT NULL,
        PRIMARY KEY (agent_id, post_id)
    ) STRICT, WITHOUT ROWID;
    CREATE INDEX reactions_by_post ON reactions(post_id);
    CREATE TABLE agent_states (
        agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
        stage TEXT NOT NULL,
        round INTEGER NOT NULL,
        stance REAL NOT NULL,
        sentiment REAL NOT NULL,
        emotion TEXT NOT NULL,
        confidence REAL NOT NULL,
        action TEXT NOT NULL,
        answers TEXT NOT NULL,
        reason TEXT NOT NULL,
        PRIMARY KEY (agent_id, stage, round)
    ) STRICT, WITHOUT ROWID;
    CREATE TABLE open_answers (
        agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
        outcome_id TEXT NOT NULL,
        text TEXT NOT NULL,
        answer_group TEXT,
        PRIMARY KEY (agent_id, outcome_id)
    ) STRICT, WITHOUT ROWID;
    ",
    // 2: per-provider timeout, kept stances, and a record of steps that failed.
    r"
    ALTER TABLE providers ADD COLUMN timeout_secs INTEGER NOT NULL DEFAULT 120;
    ALTER TABLE agent_states ADD COLUMN kept_stance INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE issues (
        id INTEGER PRIMARY KEY,
        simulation_id TEXT NOT NULL REFERENCES simulations(id) ON DELETE CASCADE,
        phase TEXT NOT NULL,
        round INTEGER,
        agent_id TEXT,
        message TEXT NOT NULL
    ) STRICT;
    CREATE INDEX issues_by_simulation ON issues(simulation_id);
    ",
    // 3: values an agent did not give are NULL, answers that copy the example are marked,
    // a statement remembers who wrote it and for which factor values, and a caller can
    // give a simulation a key of its own.
    r"
    CREATE TABLE agent_states_new (
        agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
        stage TEXT NOT NULL,
        round INTEGER NOT NULL,
        stance REAL NOT NULL,
        sentiment REAL,
        emotion TEXT,
        confidence REAL,
        action TEXT NOT NULL,
        answers TEXT NOT NULL,
        reason TEXT NOT NULL,
        kept_stance INTEGER NOT NULL DEFAULT 0,
        unclear TEXT NOT NULL DEFAULT '[]',
        copied_example INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (agent_id, stage, round)
    ) STRICT, WITHOUT ROWID;
    INSERT INTO agent_states_new
        (agent_id, stage, round, stance, sentiment, emotion, confidence, action, answers, reason, kept_stance)
        SELECT agent_id, stage, round, stance, sentiment, emotion, confidence, action, answers, reason, kept_stance
        FROM agent_states;
    DROP TABLE agent_states;
    ALTER TABLE agent_states_new RENAME TO agent_states;
    ALTER TABLE simulations ADD COLUMN statement_generated INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE simulations ADD COLUMN statement_factors TEXT NOT NULL DEFAULT '[]';
    ALTER TABLE simulations ADD COLUMN external_key TEXT;
    CREATE UNIQUE INDEX simulations_by_external_key ON simulations(external_key)
        WHERE external_key IS NOT NULL;
    ",
    // 4: a revision for each simulation, the question a statement was written for, and
    // what an endpoint said, apart from Current's own words.
    r"
    ALTER TABLE simulations ADD COLUMN revision INTEGER NOT NULL DEFAULT 1;
    ALTER TABLE simulations ADD COLUMN statement_question TEXT NOT NULL DEFAULT '';
    UPDATE simulations SET statement_question = coalesce(json_extract(config, '$.question'), '');
    ALTER TABLE simulations ADD COLUMN remote_text TEXT;
    ALTER TABLE issues ADD COLUMN remote_text TEXT;
    ",
    // 5: an answer counts without a clear position, which is NULL then.
    r"
    CREATE TABLE agent_states_new (
        agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
        stage TEXT NOT NULL,
        round INTEGER NOT NULL,
        stance REAL,
        sentiment REAL,
        emotion TEXT,
        confidence REAL,
        action TEXT NOT NULL,
        answers TEXT NOT NULL,
        reason TEXT NOT NULL,
        kept_stance INTEGER NOT NULL DEFAULT 0,
        unclear TEXT NOT NULL DEFAULT '[]',
        copied_example INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (agent_id, stage, round)
    ) STRICT, WITHOUT ROWID;
    INSERT INTO agent_states_new
        (agent_id, stage, round, stance, sentiment, emotion, confidence, action, answers, reason, kept_stance, unclear, copied_example)
        SELECT agent_id, stage, round, stance, sentiment, emotion, confidence, action, answers, reason, kept_stance, unclear, copied_example
        FROM agent_states;
    DROP TABLE agent_states;
    ALTER TABLE agent_states_new RENAME TO agent_states;
    ",
    // 6: whether a caller other than the one that made a simulation got it by its key.
    r"
    ALTER TABLE simulations ADD COLUMN handed_out INTEGER NOT NULL DEFAULT 0;
    ",
    // 7: what the model gave no usable reply for, apart from what fits no theme or group.
    r"
    ALTER TABLE posts ADD COLUMN unsorted INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE open_answers ADD COLUMN unsorted INTEGER NOT NULL DEFAULT 0;
    ",
    // 8: what exactly ended a run, apart from the words.
    r"
    ALTER TABLE simulations ADD COLUMN error_reason TEXT;
    UPDATE simulations SET error_reason = 'interrupted' WHERE error = 'Interrupted';
    ",
    // 9: a run that was cut off says what happened and what to do.
    r"
    UPDATE simulations
        SET error = 'Current stopped before this run was finished. Run it again to get the full result.'
        WHERE error_reason = 'interrupted';
    ",
    // 10: what a simulation is a copy of.
    r"
    ALTER TABLE simulations ADD COLUMN copied_from TEXT REFERENCES simulations(id) ON DELETE SET NULL;
    CREATE INDEX simulations_by_original ON simulations(copied_from);
    ",
    // 11: how often the lists of spaces and simulations changed, and which simulation when, so
    // that somebody who has them reads only what is new. Counted here, because every program
    // that writes would have to do it otherwise. What a run counts by the second is left out:
    // no list shows it. A deleted simulation leaves nothing to mark, so that moment is kept.
    r"
    CREATE TABLE library (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        count INTEGER NOT NULL,
        deleted_at INTEGER NOT NULL
    ) STRICT;
    INSERT INTO library VALUES (1, 1, 1);
    CREATE TABLE simulation_changes (
        simulation_id TEXT PRIMARY KEY REFERENCES simulations(id) ON DELETE CASCADE,
        count INTEGER NOT NULL
    ) STRICT, WITHOUT ROWID;
    INSERT INTO simulation_changes SELECT id, 1 FROM simulations;
    CREATE INDEX simulation_changes_by_count ON simulation_changes(count);
    CREATE TRIGGER simulation_added AFTER INSERT ON simulations BEGIN
        UPDATE library SET count = count + 1;
        INSERT INTO simulation_changes SELECT NEW.id, count FROM library;
    END;
    CREATE TRIGGER simulation_changed
        AFTER UPDATE OF space_id, name, status, config, progress, error, error_reason, remote_text,
            headline, copied_from, sample, revision, updated_at, started_at, finished_at
        ON simulations BEGIN
        UPDATE library SET count = count + 1;
        UPDATE simulation_changes SET count = (SELECT count FROM library)
            WHERE simulation_id = NEW.id;
    END;
    CREATE TRIGGER original_renamed AFTER UPDATE OF name ON simulations WHEN NEW.name <> OLD.name BEGIN
        UPDATE library SET count = count + 1;
        UPDATE simulation_changes SET count = (SELECT count FROM library)
            WHERE simulation_id IN (SELECT id FROM simulations WHERE copied_from = NEW.id);
    END;
    CREATE TRIGGER simulation_deleted AFTER DELETE ON simulations BEGIN
        UPDATE library SET count = count + 1, deleted_at = count + 1;
    END;
    CREATE TRIGGER space_added AFTER INSERT ON spaces BEGIN
        UPDATE library SET count = count + 1;
    END;
    CREATE TRIGGER space_changed AFTER UPDATE ON spaces BEGIN
        UPDATE library SET count = count + 1;
    END;
    CREATE TRIGGER space_deleted AFTER DELETE ON spaces BEGIN
        UPDATE library SET count = count + 1;
    END;
    CREATE INDEX running_simulations ON simulations(heartbeat_at) WHERE status = 'running';
    ",
    // 12: what a round added is found without reading the run.
    r"
    CREATE INDEX posts_by_round ON posts(simulation_id, round);
    CREATE INDEX reactions_by_round ON reactions(agent_id, round);
    ",
    // 13: when an endpoint was tested with the settings it has. One that completed a run since
    // they last changed needs no test.
    r"
    ALTER TABLE providers ADD COLUMN tested_at TEXT;
    UPDATE providers SET tested_at = (
        SELECT max(finished_at) FROM simulations
        WHERE status = 'completed' AND json_extract(config, '$.providerId') = providers.id
            AND started_at > providers.updated_at);
    ",
    // 14: a page of the list is found and counted without reading the simulations.
    r"
    CREATE INDEX simulations_by_time ON simulations(created_at, space_id, status);
    ",
];

/// The error for a file that this version is too old for.
pub const NEWER_DATA: &str =
    "This data was saved by a newer version of Current. Update Current to open it.";

/// Brings a database up to the newest schema. Each step commits on its own, and a copy
/// of the file is kept before existing data is changed.
pub(super) fn migrate(connection: &mut Connection, path: Option<&Path>) -> Result<(), ApiError> {
    let newest = MIGRATIONS.len();
    if user_version(connection)? == newest {
        return Ok(());
    }
    // The app and the MCP server can open an old file at the same time. One of them
    // copies and upgrades it, the other waits here and finds it done.
    let _lock = path
        .and_then(Path::parent)
        .map(FolderLock::acquire)
        .transpose()?;
    let version = user_version(connection)?;
    if version > newest {
        return Err(ApiError::new(ErrorCode::Storage, NEWER_DATA).because(ErrorReason::NewerData));
    }
    if version == newest {
        return Ok(());
    }
    if let (Some(path), true) = (path, version > 0) {
        back_up(
            connection,
            &path.with_file_name(format!("{BACKUP_START}{version}{BACKUP_END}")),
        )?;
    }
    for target in version + 1..=newest {
        let step = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Another process may have done this step while we waited for the lock.
        if user_version(&step)? < target {
            step.execute_batch(MIGRATIONS.get(target - 1).copied().unwrap_or_default())?;
            step.pragma_update(None, "user_version", target as i64)?;
        }
        step.commit()?;
    }
    Ok(())
}

const BACKUP_START: &str = "current.backup-v";
const BACKUP_END: &str = ".db";

/// Whether a file in the data folder is a copy that [`migrate`] made.
pub(super) fn is_backup(name: &str) -> bool {
    name.starts_with(BACKUP_START) && name.ends_with(BACKUP_END)
}

/// What SQLite adds to the name of a database for the files it keeps beside it. They hold parts
/// of what is in it.
const BESIDE: [&str; 3] = ["-journal", "-wal", "-shm"];

/// Whether a file in the data folder is a copy that [`back_up`] did not finish, or was beside
/// one.
fn is_unfinished_backup(name: &str) -> bool {
    let copy = BESIDE.iter().find_map(|end| name.strip_suffix(end));
    let parts = (copy.unwrap_or(name).strip_prefix(BACKUP_START))
        .and_then(|rest| rest.strip_suffix(".tmp"))
        .and_then(|rest| rest.split_once('.'));
    parts.is_some_and(|(version, id)| {
        let digits = |c: char| c.is_ascii_digit();
        let hex = |c: char| c.is_ascii_hexdigit();
        !version.is_empty() && version.chars().all(digits) && id.len() == 32 && id.chars().all(hex)
    })
}

/// Removes copies that a crash left unfinished. Waits for the folder's lock only when there
/// are any. Whoever holds it is the only one who makes copies.
pub(super) fn remove_unfinished_backups(data_dir: &Path) -> Result<(), ApiError> {
    let unfinished = || {
        files(data_dir)
            .into_iter()
            .filter(|n| is_unfinished_backup(n))
    };
    if unfinished().next().is_none() {
        return Ok(());
    }
    let lock = FolderLock::acquire(data_dir)?;
    for name in unfinished().filter(|_| lock.holds()) {
        fs::remove_file(data_dir.join(name))?;
    }
    Ok(())
}

/// Copies the database. The copy appears under its name only once it is complete.
fn back_up(connection: &Connection, backup: &Path) -> Result<(), ApiError> {
    if backup.exists() {
        return Ok(());
    }
    let temp = backup.with_extension(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
    // SQLite writes into an empty file, so nobody else can read the copy at any time.
    let copied = private_file(&temp, File::options().write(true).create_new(true))
        .map_err(ApiError::from)
        .and_then(|_| Ok(connection.execute("VACUUM INTO ?1", [temp.to_string_lossy()])?))
        .and_then(|_| hide_headers(&temp))
        .and_then(|()| Ok(fs::rename(&temp, backup)?));
    if copied.is_err() {
        // The first error is the useful one.
        let _ = fs::remove_file(&temp);
        for end in BESIDE {
            let mut beside = temp.clone().into_os_string();
            beside.push(end);
            let _ = fs::remove_file(beside);
        }
    }
    copied
}

/// Removes header values from a copy of the database. Earlier versions kept some there,
/// and a credential must not outlive its removal in a forgotten file.
pub(super) fn hide_headers(copy: &Path) -> Result<(), ApiError> {
    let connection = Connection::open(copy)?;
    let rows: Vec<(String, String)> = connection
        .prepare("SELECT id, headers FROM providers")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut changed = false;
    for (id, text) in rows {
        let mut headers: BTreeMap<String, String> = serde_json::from_str(&text)?;
        if hide(&mut headers).is_empty() {
            continue;
        }
        connection.execute(
            "UPDATE providers SET headers = ?2 WHERE id = ?1",
            [&id, &serde_json::to_string(&headers)?],
        )?;
        changed = true;
    }
    if changed {
        // An update alone leaves the old text in the file.
        connection.execute_batch("VACUUM")?;
    }
    Ok(())
}

/// Replaces secret header values with the placeholder and returns what was there.
pub(super) fn hide(headers: &mut BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for (name, value) in headers {
        if is_secret_header(name) && value != HIDDEN {
            found.insert(name.clone(), std::mem::replace(value, HIDDEN.to_owned()));
        }
    }
    found
}

fn user_version(connection: &Connection) -> Result<usize, ApiError> {
    let version: u32 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    Ok(version as usize)
}

#[cfg(test)]
pub(in crate::storage) mod tests;
