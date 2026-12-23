//! Reading back everything that a run stored. A part of it is read in `parts`.

use std::{collections::HashSet, sync::atomic::Ordering};

use rusqlite::{Connection, OptionalExtension, Row};

use super::{
    Store,
    rows::{all, from_json, from_word, parsed, unreadable},
};
use crate::{
    error::ApiError,
    model::{
        Action, Agent, AgentState, Emotion, Follow, Issue, OpenAnswer, Phase, Post, Reaction,
        SimulationConfig, Stage, Theme, Usage,
    },
    report::Report,
};

/// Everything stored about one run. Metrics are computed from this and nothing else.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RunData {
    pub config: SimulationConfig,
    pub usage: Usage,
    /// In creation order.
    pub agents: Vec<Agent>,
    pub follows: Vec<Follow>,
    /// Ordered by stage, round, then agent.
    pub states: Vec<AgentState>,
    /// Ordered by `seq`.
    pub posts: Vec<Post>,
    pub reactions: Vec<Reaction>,
    pub themes: Vec<Theme>,
    pub open_answers: Vec<OpenAnswer>,
    /// Posts that could not be sorted into themes, by id. Those that fit none are not here.
    pub unsorted_posts: HashSet<String>,
    /// The same for answers and groups, as `(outcome id, agent id)`.
    pub unsorted_answers: HashSet<(String, String)>,
    pub issues: Vec<Issue>,
    pub report: Option<Report>,
}

impl Store {
    /// Loads everything a run stored, as one consistent snapshot.
    pub(crate) fn run_data(&self, id: &str) -> Result<RunData, ApiError> {
        self.loads.fetch_add(1, Ordering::Relaxed);
        self.read(|c| load(c, id))
    }
}

pub(super) fn load(c: &Connection, id: &str) -> Result<RunData, ApiError> {
    let (config, usage, report) = c
        .query_row(
            "SELECT config, usage, report FROM simulations WHERE id = ?1",
            [id],
            |row| {
                Ok((
                    from_json(row, "config")?,
                    from_json(row, "usage")?,
                    row.get::<_, Option<String>>("report")?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found("simulation"))?;
    let (report, unread) = written_report(report);
    let mut issues = issues(c, id)?;
    issues.extend(unread);
    Ok(RunData {
        config,
        usage,
        agents: agents(c, id)?,
        follows: follows(c, id)?,
        states: states(c, id)?,
        posts: posts(c, id)?,
        reactions: reactions(c, id)?,
        themes: themes(c, id)?,
        open_answers: open_answers(c, id)?,
        unsorted_posts: unsorted_posts(c, id)?,
        unsorted_answers: unsorted_answers(c, id)?,
        issues,
        report,
    })
}

/// The report, and what to say when it cannot be read. The numbers do not depend on it, so
/// they stay.
fn written_report(stored: Option<String>) -> (Option<Report>, Option<Issue>) {
    match stored.map(|text| serde_json::from_str(&text)).transpose() {
        Ok(report) => (report.flatten(), None),
        Err(_) => (
            None,
            Some(Issue {
                phase: Phase::Report,
                round: None,
                agent_id: None,
                message: "The written report could not be read, so it is left out.".to_owned(),
                remote_text: None,
            }),
        ),
    }
}

pub(super) fn agents(c: &Connection, id: &str) -> Result<Vec<Agent>, ApiError> {
    let query = "SELECT * FROM agents WHERE simulation_id = ?1 ORDER BY position";
    all(c, query, [id], agent_row)
}

fn follows(c: &Connection, id: &str) -> Result<Vec<Follow>, ApiError> {
    let query = "SELECT f.* FROM follows f JOIN agents a ON a.id = f.follower_id
         WHERE a.simulation_id = ?1 ORDER BY f.follower_id, f.followee_id";
    all(c, query, [id], follow_row)
}

fn states(c: &Connection, id: &str) -> Result<Vec<AgentState>, ApiError> {
    let query = "SELECT s.* FROM agent_states s JOIN agents a ON a.id = s.agent_id
         WHERE a.simulation_id = ?1 ORDER BY s.round, a.position";
    let mut states: Vec<AgentState> = all(c, query, [id], state_row)?;
    // Stable, so agents keep their order.
    states.sort_by_key(|state| (state.stage, state.round));
    Ok(states)
}

fn posts(c: &Connection, id: &str) -> Result<Vec<Post>, ApiError> {
    let query = "SELECT * FROM posts WHERE simulation_id = ?1 ORDER BY seq";
    all(c, query, [id], post_row)
}

fn reactions(c: &Connection, id: &str) -> Result<Vec<Reaction>, ApiError> {
    let query = "SELECT r.* FROM reactions r JOIN agents a ON a.id = r.agent_id
         WHERE a.simulation_id = ?1 ORDER BY r.round, a.position";
    all(c, query, [id], reaction_row)
}

pub(super) fn themes(c: &Connection, id: &str) -> Result<Vec<Theme>, ApiError> {
    let query = "SELECT * FROM themes WHERE simulation_id = ?1 ORDER BY position";
    all(c, query, [id], theme_row)
}

fn open_answers(c: &Connection, id: &str) -> Result<Vec<OpenAnswer>, ApiError> {
    let query = "SELECT o.* FROM open_answers o JOIN agents a ON a.id = o.agent_id
         WHERE a.simulation_id = ?1 ORDER BY o.outcome_id, a.position";
    all(c, query, [id], |row| {
        Ok(OpenAnswer {
            outcome_id: row.get("outcome_id")?,
            agent_id: row.get("agent_id")?,
            text: row.get("text")?,
            group: row.get("answer_group")?,
        })
    })
}

fn unsorted_posts(c: &Connection, id: &str) -> Result<HashSet<String>, ApiError> {
    let query = "SELECT id FROM posts WHERE simulation_id = ?1 AND unsorted";
    all(c, query, [id], |row| row.get(0))
}

fn unsorted_answers(c: &Connection, id: &str) -> Result<HashSet<(String, String)>, ApiError> {
    let query =
        "SELECT o.outcome_id, o.agent_id FROM open_answers o JOIN agents a ON a.id = o.agent_id
         WHERE a.simulation_id = ?1 AND o.unsorted";
    all(c, query, [id], |row| Ok((row.get(0)?, row.get(1)?)))
}

fn issues(c: &Connection, id: &str) -> Result<Vec<Issue>, ApiError> {
    let query = "SELECT * FROM issues WHERE simulation_id = ?1 ORDER BY id";
    all(c, query, [id], |row| {
        Ok(Issue {
            phase: from_word(row, "phase")?,
            round: row.get("round")?,
            agent_id: row.get("agent_id")?,
            message: row.get("message")?,
            remote_text: row.get("remote_text")?,
        })
    })
}

pub(super) fn agent_row(row: &Row<'_>) -> rusqlite::Result<Agent> {
    Ok(Agent {
        id: row.get("id")?,
        name: row.get("name")?,
        age: row.get("age")?,
        occupation: row.get("occupation")?,
        location: row.get("location")?,
        traits: from_json(row, "traits")?,
        bio: row.get("bio")?,
        influence: row.get("influence")?,
        activity: row.get("activity")?,
        segment_id: row.get("segment_id")?,
    })
}

fn follow_row(row: &Row<'_>) -> rusqlite::Result<Follow> {
    Ok(Follow {
        follower_id: row.get("follower_id")?,
        followee_id: row.get("followee_id")?,
    })
}

pub(super) fn state_row(row: &Row<'_>) -> rusqlite::Result<AgentState> {
    let emotion: Option<String> = row.get("emotion")?;
    let emotion = emotion.map(|word| Emotion::parse(&word).ok_or(unreadable("emotion")));
    Ok(AgentState {
        agent_id: row.get("agent_id")?,
        stage: parsed(row, "stage", Stage::parse)?,
        round: row.get("round")?,
        stance: row.get("stance")?,
        sentiment: row.get("sentiment")?,
        emotion: emotion.transpose()?,
        confidence: row.get("confidence")?,
        action: parsed(row, "action", Action::parse)?,
        answers: from_json(row, "answers")?,
        reason: row.get("reason")?,
        kept_stance: row.get("kept_stance")?,
        unclear: from_json(row, "unclear")?,
        copied_example: row.get("copied_example")?,
    })
}

pub(super) fn post_row(row: &Row<'_>) -> rusqlite::Result<Post> {
    Ok(Post {
        id: row.get("id")?,
        seq: row.get("seq")?,
        round: row.get("round")?,
        agent_id: row.get("agent_id")?,
        kind: from_word(row, "kind")?,
        parent_id: row.get("parent_id")?,
        content: row.get("content")?,
        theme_id: row.get("theme_id")?,
    })
}

pub(super) fn reaction_row(row: &Row<'_>) -> rusqlite::Result<Reaction> {
    Ok(Reaction {
        agent_id: row.get("agent_id")?,
        post_id: row.get("post_id")?,
        round: row.get("round")?,
        kind: from_word(row, "kind")?,
    })
}

fn theme_row(row: &Row<'_>) -> rusqlite::Result<Theme> {
    Ok(Theme {
        id: row.get("id")?,
        title: row.get("title")?,
        summary: row.get("summary")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use crate::{error::ErrorCode, model::SimulationStatus, storage::lock};

    /// Damage is never read as an answer that somebody gave.
    #[test]
    fn damaged_values_are_reported_and_not_guessed() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let id = crate::sample::load(&store).unwrap().simulation_id;
        let change = |sql: &str| {
            lock(&store.writer).execute(sql, []).unwrap();
        };
        let good = store.run_data(&id).unwrap();
        for column in ["stage", "action", "emotion"] {
            let only = "WHERE (agent_id, stage, round) IN
                (SELECT agent_id, stage, round FROM agent_states LIMIT 1)";
            // Undone each time: the next column is damaged alone.
            change("CREATE TABLE copy AS SELECT * FROM agent_states");
            change(&format!(
                "UPDATE agent_states SET {column} = 'a secret' {only}"
            ));
            let error = store.run_data(&id).unwrap_err();
            assert_eq!(error.code, ErrorCode::Storage);
            assert!(error.message.contains("is damaged"), "{error}");
            let text = fs::read_to_string(dir.path().join(crate::trace::FILE)).unwrap();
            assert!(text.contains(&format!("“{column}”")), "{text}");
            assert!(!text.contains("a secret"), "{text}");
            change("DELETE FROM agent_states");
            change("INSERT INTO agent_states SELECT * FROM copy");
            change("DROP TABLE copy");
        }
        // The report is words about the numbers. They stay, and the loss is named.
        change("UPDATE simulations SET report = '{'");
        let data = store.run_data(&id).unwrap();
        assert!(data.report.is_none());
        let issue = data.issues.last().unwrap();
        assert!(issue.message.contains("report could not be read"));
        assert_eq!(data.issues.len(), good.issues.len() + 1);
        assert_eq!(data.states.len(), good.states.len());
        // A simulation in an unknown state can still be opened, and says why it is there.
        change("UPDATE simulations SET status = 'paused'");
        let simulation = store.simulation(&id).unwrap();
        assert_eq!(simulation.status, SimulationStatus::Failed);
        assert!(simulation.error.unwrap().contains("could not be read"));
    }
}
