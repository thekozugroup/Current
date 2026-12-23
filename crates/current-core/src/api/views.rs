//! Shapes stored simulations and runs for the lists, the progress and the graph.

use std::collections::HashMap;

use super::types::*;
use crate::{
    metrics::{OpinionPoint, Results},
    model::{Agent, AgentState, ReactionKind, Simulation, Stage},
    storage::RunData,
};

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
        end_unsaved: simulation.end_unsaved,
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
        end_unsaved: simulation.end_unsaved,
        error: simulation.error,
        error_reason: simulation.error_reason,
        remote_text: simulation.remote_text,
    }
}

/// The frames of a run after the first `held`, with the numbers that belong to them.
fn frames(data: &RunData, results: Option<&Results>, held: usize) -> Vec<GraphFrame> {
    let points: &[OpinionPoint] = results.map_or(&[], |results| &results.opinion);
    let authors: HashMap<&str, &str> = data
        .posts
        .iter()
        .map(|post| (post.id.as_str(), post.agent_id.as_str()))
        .collect();
    let mut current: HashMap<&str, &AgentState> = HashMap::new();
    let mut frames = Vec::new();
    for (at, point) in points.iter().enumerate() {
        for state in &data.states {
            if state.stage == point.stage && state.round == point.round {
                current.insert(&state.agent_id, state);
            }
        }
        if at >= held {
            frames.push(GraphFrame {
                stage: point.stage,
                round: point.round,
                label: point.label.clone(),
                events: point.events.clone(),
                bands: point.bands,
                states: (data.agents.iter())
                    .filter_map(|agent| Some(state_view(current.get(agent.id.as_str())?)))
                    .collect(),
                interactions: match point.stage {
                    Stage::Round => interactions(data, &authors, point.round),
                    Stage::Baseline | Stage::Stability | Stage::Final => Vec::new(),
                },
            });
        }
    }
    frames
}

fn state_view(state: &AgentState) -> GraphState {
    GraphState {
        agent_id: state.agent_id.clone(),
        stance: state.stance,
        sentiment: state.sentiment,
        emotion: state.emotion,
        action: state.action,
    }
}

/// Who replied and reacted to whom in a round.
fn interactions(data: &RunData, authors: &HashMap<&str, &str>, round: u32) -> Vec<Interaction> {
    let edge = |from: &str, post: &str, kind| {
        Some(Interaction {
            from_id: from.to_owned(),
            to_id: (*authors.get(post)?).to_owned(),
            kind,
            post_id: post.to_owned(),
        })
    };
    let replies = (data.posts.iter())
        .filter(|post| post.round == round)
        .filter_map(|post| {
            let parent = post.parent_id.as_deref()?;
            edge(&post.agent_id, parent, InteractionKind::Reply)
        });
    let reactions = (data.reactions.iter())
        .filter(|reaction| reaction.round == round)
        .filter_map(|reaction| {
            let kind = match reaction.kind {
                ReactionKind::Agree => InteractionKind::Agree,
                ReactionKind::Disagree => InteractionKind::Disagree,
            };
            edge(&reaction.agent_id, &reaction.post_id, kind)
        });
    replies.chain(reactions).collect()
}

/// Which run people belong to: one that starts again has others.
pub(crate) fn run_of(agents: &[Agent]) -> String {
    agents
        .first()
        .map_or_else(String::new, |agent| agent.id.clone())
}

/// The whole graph.
pub(crate) fn graph(
    simulation: &Simulation,
    data: RunData,
    results: Option<&Results>,
    layout: &[(f64, f64)],
) -> Graph {
    let frames = frames(&data, results, 0);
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
        run: run_of(&data.agents),
        after: 0,
        frame_count: frames.len() as u32,
        segments: simulation.config.population.segments.clone(),
        frames,
        agents: data.agents,
        follows: data.follows,
    }
}

/// Only the frames after the first `held`. `data` has what they need, see
/// [`Store::newest_frames`](crate::storage::Store::newest_frames).
pub(crate) fn newer_frames(
    simulation_id: &str,
    data: &RunData,
    results: Option<&Results>,
    held: u32,
) -> Graph {
    Graph {
        simulation_id: simulation_id.to_owned(),
        run: run_of(&data.agents),
        after: held,
        frame_count: results.map_or(0, |results| results.opinion.len() as u32),
        frames: frames(data, results, held as usize),
        agents: Vec::new(),
        layout: Vec::new(),
        segments: Vec::new(),
        follows: Vec::new(),
    }
}
