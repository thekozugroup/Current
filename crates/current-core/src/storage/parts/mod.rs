//! Reading a part of a run: a page of posts, one person, or the newest frames of the graph.
//! What that takes follows the part and not the run. Everything at once is in `runs`.

use std::fmt::Write as _;

use rusqlite::{Connection, OptionalExtension, Row, ToSql, params, params_from_iter};

use super::{
    RunData, Store,
    rows::{from_json, word},
    run_data::{agent_row, post_row, reaction_row, state_row, theme_row},
};
use crate::{
    api::types::{
        AgentDetail, AgentOpenAnswer, AgentRef, ParentPost, PostList, PostView, PostsRequest,
    },
    error::ApiError,
    model::{Agent, AgentState, SimulationConfig, Theme},
    util::clip,
};

const DEFAULT_LIMIT: u32 = 200;
const MAX_LIMIT: u32 = 1000;

/// A post with its author, the author's stance at that time, the post it answers, and what
/// others made of it. Nobody's word about their own post counts.
const POST: &str = "SELECT p.*, a.name AS agent_name, a.occupation, a.segment_id,
    (SELECT s.stance FROM agent_states s
        WHERE s.agent_id = p.agent_id AND s.stage IN ('baseline', 'round') AND s.round = p.round
        ORDER BY s.stage DESC LIMIT 1) AS stance,
    q.agent_id AS parent_agent_id, q.content AS parent_content, b.name AS parent_agent_name,
    (SELECT count(*) FROM posts r WHERE r.parent_id = p.id AND r.agent_id <> p.agent_id) AS replies,
    (SELECT count(*) FROM reactions r
        WHERE r.post_id = p.id AND r.agent_id <> p.agent_id AND r.kind = 'agree') AS agrees,
    (SELECT count(*) FROM reactions r
        WHERE r.post_id = p.id AND r.agent_id <> p.agent_id AND r.kind = 'disagree') AS disagrees
    FROM posts p JOIN agents a ON a.id = p.agent_id
    LEFT JOIN posts q ON q.id = p.parent_id LEFT JOIN agents b ON b.id = q.agent_id";

impl Store {
    /// The posts a request asks for, and how many there are in all.
    pub(crate) fn posts(&self, request: &PostsRequest) -> Result<PostList, ApiError> {
        self.read(|c| {
            exists(c, &request.id)?;
            page(c, request)
        })
    }

    /// The same for the request that `find` makes of the people and themes of the run.
    /// Returns the themes as well.
    pub(crate) fn posts_found<E: From<ApiError>>(
        &self,
        id: &str,
        find: impl FnOnce(&[Agent], &[Theme]) -> Result<PostsRequest, E>,
    ) -> Result<(PostList, Vec<Theme>), E> {
        let (agents, themes) = self.read(|c| {
            exists(c, id)?;
            Ok((agents(c, id)?, themes(c, id)?))
        })?;
        let request = PostsRequest {
            id: id.to_owned(),
            ..find(&agents, &themes)?
        };
        Ok((self.posts(&request)?, themes))
    }

    /// One person with their views over time, posts and connections.
    pub(crate) fn agent(&self, id: &str, agent_id: &str) -> Result<AgentDetail, ApiError> {
        self.read(|c| {
            let config = config(c, id)?;
            let agent = c
                .prepare_cached("SELECT * FROM agents WHERE simulation_id = ?1 AND id = ?2")?
                .query_row([id, agent_id], agent_row)
                .optional()?
                .ok_or_else(|| ApiError::not_found("agent"))?;
            let mut trajectory: Vec<AgentState> = c
                .prepare_cached(
                    "SELECT * FROM agent_states WHERE agent_id = ?1 AND stage <> 'stability'",
                )?
                .query_map([agent_id], state_row)?
                .collect::<Result<_, _>>()?;
            trajectory.sort_by_key(|state| (state.stage, state.round));
            let segment = (config.population.segments.iter())
                .find(|segment| Some(&segment.id) == agent.segment_id.as_ref());
            Ok(AgentDetail {
                segment_name: segment.map(|segment| segment.name.clone()),
                trajectory,
                posts: c
                    .prepare_cached(&format!("{POST} WHERE p.agent_id = ?1 ORDER BY p.seq"))?
                    .query_map([agent_id], view_row)?
                    .collect::<Result<_, _>>()?,
                open_answers: open_answers(c, &config, agent_id)?,
                following: linked(c, "followee_id", "follower_id", agent_id)?,
                followers: linked(c, "follower_id", "followee_id", agent_id)?,
                agent,
            })
        })
    }

    /// What the frames of the graph after the first `held` are made of: the last view everyone
    /// had until then, and what came later. The rest of the run is left out, so other numbers
    /// than those of these frames would be wrong. Each frame is stored in one step, and none
    /// changes afterwards.
    pub(crate) fn newest_frames(&self, id: &str, held: u32) -> Result<RunData, ApiError> {
        // The first frame is the start, the next one is round 1.
        let known = held.saturating_sub(1);
        self.read(|c| {
            let config = config(c, id)?;
            let mut states: Vec<AgentState> = c
                .prepare_cached(NEWEST_STATES)?
                .query_map(params![id, known], state_row)?
                .collect::<Result<_, _>>()?;
            states.sort_by_key(|state| (state.stage, state.round));
            let reactions = c
                .prepare_cached(
                    "SELECT r.* FROM agents a JOIN reactions r ON r.agent_id = a.id AND r.round > ?2
                     WHERE a.simulation_id = ?1 ORDER BY r.round, a.position",
                )?
                .query_map(params![id, known], reaction_row)?
                .collect::<Result<_, _>>()?;
            // The posts they are about can be older.
            let posts = c
                .prepare_cached(
                    "WITH new AS (SELECT id, parent_id FROM posts WHERE simulation_id = ?1 AND round > ?2)
                     SELECT * FROM posts WHERE id IN (
                        SELECT id FROM new UNION SELECT parent_id FROM new UNION
                        SELECT r.post_id FROM agents a JOIN reactions r ON r.agent_id = a.id AND r.round > ?2
                            WHERE a.simulation_id = ?1)
                     ORDER BY seq",
                )?
                .query_map(params![id, known], post_row)?
                .collect::<Result<_, _>>()?;
            Ok(RunData {
                config,
                agents: agents(c, id)?,
                states,
                posts,
                reactions,
                ..RunData::default()
            })
        })
    }
}

/// Each part finds its rows by the key, which is the person, the stage and the round.
const NEWEST_STATES: &str = "WITH people AS (SELECT id, position FROM agents WHERE simulation_id = ?1)
    SELECT s.*, a.position FROM people a JOIN agent_states s
        ON s.agent_id = a.id AND s.stage IN ('baseline', 'final')
    UNION ALL
    SELECT s.*, a.position FROM people a JOIN agent_states s
        ON s.agent_id = a.id AND s.stage = 'round' AND s.round > ?2
    UNION ALL
    SELECT s.*, a.position FROM people a JOIN agent_states s
        ON s.agent_id = a.id AND s.stage = 'round' AND s.round =
            (SELECT max(round) FROM agent_states WHERE agent_id = a.id AND stage = 'round' AND round <= ?2)
    ORDER BY position";

fn page(c: &Connection, request: &PostsRequest) -> Result<PostList, ApiError> {
    let kind = request.kind.map(|kind| word(&kind)).transpose()?;
    let mut which = "WHERE p.simulation_id = ?".to_owned();
    let mut values: Vec<&dyn ToSql> = vec![&request.id];
    if let Some(round) = &request.round {
        which.push_str(" AND p.round = ?");
        values.push(round);
    }
    if let Some(agent) = &request.agent_id {
        which.push_str(" AND p.agent_id = ?");
        values.push(agent);
    }
    if let Some(kind) = &kind {
        which.push_str(" AND p.kind = ?");
        values.push(kind);
    }
    match &request.theme_id {
        None => {}
        Some(theme) if theme == "other" => which.push_str(" AND p.theme_id IS NULL"),
        Some(theme) => {
            which.push_str(" AND p.theme_id = ?");
            values.push(theme);
        }
    }
    let total = c
        .prepare_cached(&format!("SELECT count(*) FROM posts p {which}"))?
        .query_row(params_from_iter(&values), |row| row.get(0))?;
    let limit = request.limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT);
    let offset = request.offset.unwrap_or(0);
    let _ = write!(which, " ORDER BY p.seq LIMIT {limit} OFFSET {offset}");
    let posts = c
        .prepare(&format!("{POST} {which}"))?
        .query_map(params_from_iter(&values), view_row)?
        .collect::<Result<_, _>>()?;
    Ok(PostList { total, posts })
}

fn view_row(row: &Row<'_>) -> rusqlite::Result<PostView> {
    let post = post_row(row)?;
    let parent = match &post.parent_id {
        Some(id) => Some(ParentPost {
            id: id.clone(),
            agent_id: row.get("parent_agent_id")?,
            agent_name: row.get("parent_agent_name")?,
            excerpt: clip(&row.get::<_, String>("parent_content")?, 140),
        }),
        None => None,
    };
    Ok(PostView {
        agent_name: row.get("agent_name")?,
        occupation: row.get("occupation")?,
        segment_id: row.get("segment_id")?,
        stance: row.get("stance")?,
        parent,
        replies: row.get("replies")?,
        agrees: row.get("agrees")?,
        disagrees: row.get("disagrees")?,
        post,
    })
}

fn exists(c: &Connection, id: &str) -> Result<(), ApiError> {
    let known: bool = c
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM simulations WHERE id = ?1)")?
        .query_row([id], |row| row.get(0))?;
    known
        .then_some(())
        .ok_or_else(|| ApiError::not_found("simulation"))
}

fn config(c: &Connection, id: &str) -> Result<SimulationConfig, ApiError> {
    c.prepare_cached("SELECT config FROM simulations WHERE id = ?1")?
        .query_row([id], |row| from_json(row, "config"))
        .optional()?
        .ok_or_else(|| ApiError::not_found("simulation"))
}

fn agents(c: &Connection, id: &str) -> Result<Vec<Agent>, ApiError> {
    Ok(
        c.prepare_cached("SELECT * FROM agents WHERE simulation_id = ?1 ORDER BY position")?
            .query_map([id], agent_row)?
            .collect::<Result<_, _>>()?,
    )
}

fn themes(c: &Connection, id: &str) -> Result<Vec<Theme>, ApiError> {
    Ok(
        c.prepare_cached("SELECT * FROM themes WHERE simulation_id = ?1 ORDER BY position")?
            .query_map([id], theme_row)?
            .collect::<Result<_, _>>()?,
    )
}

/// A person's answers to the open questions, in the order of the questions.
fn open_answers(
    c: &Connection,
    config: &SimulationConfig,
    agent_id: &str,
) -> Result<Vec<AgentOpenAnswer>, ApiError> {
    let mut answer =
        c.prepare_cached("SELECT text FROM open_answers WHERE agent_id = ?1 AND outcome_id = ?2")?;
    let mut found = Vec::new();
    for outcome in &config.outcomes {
        let text = answer
            .query_row([agent_id, &outcome.id], |row| row.get(0))
            .optional()?;
        if let Some(text) = text {
            found.push(AgentOpenAnswer {
                outcome_id: outcome.id.clone(),
                prompt: outcome.prompt.clone(),
                text,
            });
        }
    }
    Ok(found)
}

/// The people at the `far` end of the follow links that have this one at the `near` end.
fn linked(
    c: &Connection,
    far: &str,
    near: &str,
    agent_id: &str,
) -> Result<Vec<AgentRef>, ApiError> {
    Ok(c.prepare_cached(&format!(
        "SELECT a.id, a.name FROM follows f JOIN agents a ON a.id = f.{far} WHERE f.{near} = ?1 ORDER BY a.id"
    ))?
    .query_map([agent_id], |row| {
        Ok(AgentRef {
            id: row.get("id")?,
            name: row.get("name")?,
        })
    })?
    .collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests;
