//! Shapes run data for the graph, the post list and the agent inspector.

use std::collections::HashMap;

use super::types::*;
use crate::{
    error::ApiError,
    metrics::{self, OpinionPoint, Received, Results},
    model::{Agent, AgentState, Post, PostKind, ReactionKind, Simulation, Stage},
    storage::RunData,
    util::clip,
};

const DEFAULT_LIMIT: u32 = 200;
const MAX_LIMIT: u32 = 1000;

pub(crate) fn summary(simulation: Simulation) -> SimulationSummary {
    SimulationSummary {
        id: simulation.id,
        space_id: simulation.space_id,
        name: simulation.name,
        revision: simulation.revision,
        status: simulation.status,
        question: simulation.config.question,
        progress: simulation.progress,
        rounds: simulation.config.rounds,
        population_size: simulation.config.population.size,
        error: simulation.error,
        error_reason: simulation.error_reason,
        remote_text: simulation.remote_text,
        headline: simulation.headline,
        copied_from: simulation.copied_from,
        sample: simulation.sample,
        created_at: simulation.created_at,
        updated_at: simulation.updated_at,
        started_at: simulation.started_at,
        finished_at: simulation.finished_at,
    }
}

pub(crate) fn run_state(simulation: Simulation) -> RunState {
    RunState {
        id: simulation.id,
        status: simulation.status,
        revision: simulation.revision,
        progress: simulation.progress,
        usage: simulation.usage,
        headline: simulation.headline,
        error: simulation.error,
        error_reason: simulation.error_reason,
        remote_text: simulation.remote_text,
    }
}

pub(crate) fn graph(
    simulation: &Simulation,
    data: RunData,
    results: Option<&Results>,
    layout: &[(f64, f64)],
) -> Graph {
    let points: &[OpinionPoint] = results.map_or(&[], |results| &results.opinion);
    let authors: HashMap<&str, &str> = data
        .posts
        .iter()
        .map(|post| (post.id.as_str(), post.agent_id.as_str()))
        .collect();
    let mut current: HashMap<&str, &AgentState> = HashMap::new();
    let frames = points
        .iter()
        .map(|point| {
            for state in &data.states {
                if state.stage == point.stage && state.round == point.round {
                    current.insert(&state.agent_id, state);
                }
            }
            let mut interactions = Vec::new();
            if point.stage == Stage::Round {
                for post in data.posts.iter().filter(|post| post.round == point.round) {
                    if let Some(parent) = &post.parent_id
                        && let Some(author) = authors.get(parent.as_str())
                    {
                        interactions.push(Interaction {
                            from_id: post.agent_id.clone(),
                            to_id: (*author).to_owned(),
                            kind: InteractionKind::Reply,
                            post_id: parent.clone(),
                        });
                    }
                }
                for reaction in data.reactions.iter().filter(|r| r.round == point.round) {
                    if let Some(author) = authors.get(reaction.post_id.as_str()) {
                        interactions.push(Interaction {
                            from_id: reaction.agent_id.clone(),
                            to_id: (*author).to_owned(),
                            kind: match reaction.kind {
                                ReactionKind::Agree => InteractionKind::Agree,
                                ReactionKind::Disagree => InteractionKind::Disagree,
                            },
                            post_id: reaction.post_id.clone(),
                        });
                    }
                }
            }
            GraphFrame {
                stage: point.stage,
                round: point.round,
                label: point.label.clone(),
                events: point.events.clone(),
                bands: point.bands,
                states: data
                    .agents
                    .iter()
                    .filter_map(|agent| {
                        let state = current.get(agent.id.as_str())?;
                        Some(GraphState {
                            agent_id: agent.id.clone(),
                            stance: state.stance,
                            sentiment: state.sentiment,
                            emotion: state.emotion,
                            action: state.action,
                        })
                    })
                    .collect(),
                interactions,
            }
        })
        .collect();
    let mut followers: HashMap<&str, u32> = HashMap::new();
    for link in &data.follows {
        *followers.entry(link.followee_id.as_str()).or_default() += 1;
    }
    let layout = data
        .agents
        .iter()
        .zip(layout)
        .map(|(agent, (x, y))| GraphNode {
            agent_id: agent.id.clone(),
            x: *x,
            y: *y,
            followers: followers
                .get(agent.id.as_str())
                .copied()
                .unwrap_or_default(),
        })
        .collect();
    Graph {
        layout,
        simulation_id: simulation.id.clone(),
        segments: simulation.config.population.segments.clone(),
        frames,
        agents: data.agents,
        follows: data.follows,
    }
}

/// Lookups for turning posts into views.
struct Poster<'a> {
    agents: HashMap<&'a str, &'a Agent>,
    posts: HashMap<&'a str, &'a Post>,
    received: HashMap<&'a str, Received>,
    stances: HashMap<(&'a str, u32), Option<f64>>,
}

impl<'a> Poster<'a> {
    fn new(data: &'a RunData) -> Self {
        Self {
            agents: data.agents.iter().map(|a| (a.id.as_str(), a)).collect(),
            posts: data.posts.iter().map(|p| (p.id.as_str(), p)).collect(),
            received: metrics::received(data),
            stances: data
                .states
                .iter()
                .filter(|state| matches!(state.stage, Stage::Baseline | Stage::Round))
                .map(|state| ((state.agent_id.as_str(), state.round), state.stance))
                .collect(),
        }
    }

    fn name(&self, agent: &str) -> String {
        self.agents
            .get(agent)
            .map_or_else(String::new, |agent| agent.name.clone())
    }

    fn view(&self, post: &Post) -> PostView {
        let agent = self.agents.get(post.agent_id.as_str());
        let got = self
            .received
            .get(post.id.as_str())
            .copied()
            .unwrap_or_default();
        PostView {
            agent_name: self.name(&post.agent_id),
            occupation: agent.map_or_else(String::new, |agent| agent.occupation.clone()),
            segment_id: agent.and_then(|agent| agent.segment_id.clone()),
            stance: self
                .stances
                .get(&(post.agent_id.as_str(), post.round))
                .copied()
                .flatten(),
            parent: post
                .parent_id
                .as_deref()
                .and_then(|id| self.posts.get(id))
                .map(|parent| ParentPost {
                    id: parent.id.clone(),
                    agent_id: parent.agent_id.clone(),
                    agent_name: self.name(&parent.agent_id),
                    excerpt: clip(&parent.content, 140),
                }),
            replies: got.replies,
            agrees: got.agrees,
            disagrees: got.disagrees,
            post: post.clone(),
        }
    }
}

pub(crate) fn posts(data: &RunData, request: &PostsRequest) -> PostList {
    let matches = |post: &&Post| {
        request.round.is_none_or(|round| post.round == round)
            && request
                .agent_id
                .as_ref()
                .is_none_or(|agent| post.agent_id == *agent)
            && request.kind.is_none_or(|kind: PostKind| post.kind == kind)
            && request.theme_id.as_deref().is_none_or(|theme| {
                if theme == "other" {
                    post.theme_id.is_none()
                } else {
                    post.theme_id.as_deref() == Some(theme)
                }
            })
    };
    let found: Vec<&Post> = data.posts.iter().filter(matches).collect();
    let poster = Poster::new(data);
    PostList {
        total: found.len() as u32,
        posts: found
            .into_iter()
            .skip(request.offset.unwrap_or(0) as usize)
            .take(request.limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT) as usize)
            .map(|post| poster.view(post))
            .collect(),
    }
}

pub(crate) fn agent(data: &RunData, id: &str) -> Result<AgentDetail, ApiError> {
    let agent = data
        .agents
        .iter()
        .find(|agent| agent.id == id)
        .ok_or_else(|| ApiError::not_found("agent"))?;
    let poster = Poster::new(data);
    let link = |id: &String| AgentRef {
        id: id.clone(),
        name: poster.name(id),
    };
    Ok(AgentDetail {
        segment_name: agent.segment_id.as_ref().and_then(|id| {
            let segments = &data.config.population.segments;
            Some(segments.iter().find(|s| s.id == *id)?.name.clone())
        }),
        trajectory: data
            .states
            .iter()
            .filter(|state| state.agent_id == id && state.stage != Stage::Stability)
            .cloned()
            .collect(),
        posts: data
            .posts
            .iter()
            .filter(|post| post.agent_id == id)
            .map(|post| poster.view(post))
            .collect(),
        open_answers: data
            .config
            .outcomes
            .iter()
            .filter_map(|outcome| {
                let answer = data
                    .open_answers
                    .iter()
                    .find(|a| a.agent_id == id && a.outcome_id == outcome.id)?;
                Some(AgentOpenAnswer {
                    outcome_id: outcome.id.clone(),
                    prompt: outcome.prompt.clone(),
                    text: answer.text.clone(),
                })
            })
            .collect(),
        following: data
            .follows
            .iter()
            .filter(|f| f.follower_id == id)
            .map(|f| link(&f.followee_id))
            .collect(),
        followers: data
            .follows
            .iter()
            .filter(|f| f.followee_id == id)
            .map(|f| link(&f.follower_id))
            .collect(),
        agent: agent.clone(),
    })
}
