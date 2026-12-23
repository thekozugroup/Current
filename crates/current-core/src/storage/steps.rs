//! Writing what one step of a run produced: people, posts, answers and themes.

use rusqlite::{Transaction, params};

use super::rows::{json, word};
use crate::{
    error::ApiError,
    model::{Agent, AgentState, Emotion, Follow, Issue, OpenAnswer, Post, Reaction, Theme},
};

/// What a step of a run adds.
#[derive(Debug, Clone, Default)]
pub(crate) struct StepRecord {
    pub agents: Vec<Agent>,
    pub follows: Vec<Follow>,
    pub states: Vec<AgentState>,
    pub posts: Vec<Post>,
    pub reactions: Vec<Reaction>,
    pub open_answers: Vec<OpenAnswer>,
    pub issues: Vec<Issue>,
}

pub(super) fn insert_step(
    t: &Transaction<'_>,
    id: &str,
    record: &StepRecord,
) -> Result<(), ApiError> {
    insert_agents(t, id, &record.agents)?;
    insert_follows(t, &record.follows)?;
    insert_posts(t, id, &record.posts)?;
    insert_reactions(t, &record.reactions)?;
    insert_states(t, &record.states)?;
    insert_open_answers(t, &record.open_answers)?;
    insert_issues(t, id, &record.issues)
}

fn insert_agents(t: &Transaction<'_>, id: &str, agents: &[Agent]) -> Result<(), ApiError> {
    if agents.is_empty() {
        return Ok(());
    }
    let present: i64 = t.query_row(
        "SELECT count(*) FROM agents WHERE simulation_id = ?1",
        [id],
        |row| row.get(0),
    )?;
    let mut statement = t.prepare_cached(
        "INSERT INTO agents (id, simulation_id, position, name, age, occupation, location, traits, bio, influence, activity, segment_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    )?;
    for (position, agent) in (present..).zip(agents) {
        statement.execute(params![
            agent.id,
            id,
            position,
            agent.name,
            agent.age,
            agent.occupation,
            agent.location,
            json(&agent.traits)?,
            agent.bio,
            agent.influence,
            agent.activity,
            agent.segment_id,
        ])?;
    }
    Ok(())
}

fn insert_follows(t: &Transaction<'_>, follows: &[Follow]) -> Result<(), ApiError> {
    let mut follow =
        t.prepare_cached("INSERT INTO follows (follower_id, followee_id) VALUES (?1, ?2)")?;
    for link in follows {
        follow.execute([&link.follower_id, &link.followee_id])?;
    }
    Ok(())
}

fn insert_posts(t: &Transaction<'_>, id: &str, posts: &[Post]) -> Result<(), ApiError> {
    let mut post = t.prepare_cached(
        "INSERT INTO posts (id, simulation_id, seq, round, agent_id, kind, parent_id, content, theme_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;
    for item in posts {
        post.execute(params![
            item.id,
            id,
            item.seq,
            item.round,
            item.agent_id,
            word(&item.kind)?,
            item.parent_id,
            item.content,
            item.theme_id,
        ])?;
    }
    Ok(())
}

fn insert_reactions(t: &Transaction<'_>, reactions: &[Reaction]) -> Result<(), ApiError> {
    // The first reaction to a post counts. Replacing it would rewrite an earlier round.
    let mut reaction = t.prepare_cached(
        "INSERT INTO reactions (agent_id, post_id, round, kind) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT DO NOTHING",
    )?;
    for item in reactions {
        reaction.execute(params![
            item.agent_id,
            item.post_id,
            item.round,
            word(&item.kind)?
        ])?;
    }
    Ok(())
}

fn insert_states(t: &Transaction<'_>, states: &[AgentState]) -> Result<(), ApiError> {
    let mut state = t.prepare_cached(
        "INSERT INTO agent_states (agent_id, stage, round, stance, sentiment, emotion, confidence, action, answers, reason, kept_stance, unclear, copied_example)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
    )?;
    for item in states {
        state.execute(params![
            item.agent_id,
            item.stage.as_str(),
            item.round,
            item.stance,
            item.sentiment,
            item.emotion.map(Emotion::as_str),
            item.confidence,
            item.action.as_str(),
            json(&item.answers)?,
            item.reason,
            item.kept_stance,
            json(&item.unclear)?,
            item.copied_example,
        ])?;
    }
    Ok(())
}

fn insert_open_answers(t: &Transaction<'_>, open_answers: &[OpenAnswer]) -> Result<(), ApiError> {
    let mut answer = t.prepare_cached(
        "INSERT INTO open_answers (agent_id, outcome_id, text, answer_group) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for item in open_answers {
        answer.execute(params![
            item.agent_id,
            item.outcome_id,
            item.text,
            item.group
        ])?;
    }
    Ok(())
}

fn insert_issues(t: &Transaction<'_>, id: &str, issues: &[Issue]) -> Result<(), ApiError> {
    let mut issue = t.prepare_cached(
        "INSERT INTO issues (simulation_id, phase, round, agent_id, message, remote_text) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for item in issues {
        issue.execute(params![
            id,
            word(&item.phase)?,
            item.round,
            item.agent_id,
            item.message,
            item.remote_text
        ])?;
    }
    Ok(())
}

pub(super) fn insert_themes(
    t: &Transaction<'_>,
    id: &str,
    themes: &[Theme],
) -> Result<(), ApiError> {
    for (position, theme) in themes.iter().enumerate() {
        t.execute(
            "INSERT INTO themes (id, simulation_id, position, title, summary) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![theme.id, id, position as i64, theme.title, theme.summary],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{Store, Writer, lock};

    #[test]
    fn the_first_reaction_to_a_post_counts() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let sample = crate::sample::load(&store).unwrap();
        let id = sample.simulation_id.as_str();
        let first = store.run_data(id).unwrap().reactions;
        let earlier = &first[0];
        let mut again = earlier.clone();
        again.round += 5;
        lock(&store.writer)
            .execute(
                "UPDATE simulations SET status = 'running', run_token = 'me' WHERE id = ?1",
                [id],
            )
            .unwrap();
        let writer = Writer {
            store: &store,
            id,
            token: "me",
        };
        writer
            .step(&StepRecord {
                reactions: vec![again],
                ..StepRecord::default()
            })
            .unwrap();
        let now = store.run_data(id).unwrap().reactions;
        assert_eq!(json(&now).unwrap(), json(&first).unwrap());
    }
}
