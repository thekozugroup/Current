//! Schema versions. `PRAGMA user_version` records which one a file has.
//!
//! Never edit a released migration. Add a new one at the end instead.

use std::path::Path;

use rusqlite::{Connection, TransactionBehavior};

use crate::error::{ApiError, ErrorCode};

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
];

/// Brings a database up to the newest schema. Each step commits on its own, and a copy
/// of the file is kept before existing data is changed.
pub(super) fn migrate(connection: &mut Connection, path: Option<&Path>) -> Result<(), ApiError> {
    let newest = MIGRATIONS.len();
    let version = user_version(connection)?;
    if version > newest {
        return Err(ApiError::new(
            ErrorCode::Storage,
            "This data was saved by a newer version of Current. Update Current to open it.",
        ));
    }
    if version == newest {
        return Ok(());
    }
    if let (Some(path), true) = (path, version > 0) {
        let backup = path.with_extension(format!("backup-v{version}.db"));
        if !backup.exists() {
            connection.execute("VACUUM INTO ?1", [backup.to_string_lossy()])?;
        }
    }
    for target in version + 1..=newest {
        let step = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Another process may have done this step while we waited for the lock.
        if user_version(&step)? < target {
            step.execute_batch(MIGRATIONS[target - 1])?;
            step.pragma_update(None, "user_version", target as i64)?;
        }
        step.commit()?;
    }
    Ok(())
}

fn user_version(connection: &Connection) -> Result<usize, ApiError> {
    let version: u32 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    Ok(version as usize)
}
