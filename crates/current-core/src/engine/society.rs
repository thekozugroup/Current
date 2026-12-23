//! The people while a run is going: what each has read, said and thinks.

use std::collections::{HashMap, HashSet};

use super::prompts::{FeedItem, Memory};
use crate::{
    model::{Agent, AgentState, Event, Post, Reaction, SimulationConfig},
    storage::StepRecord,
};

/// The population while the run is going.
pub(super) struct Society {
    pub(super) agents: Vec<Agent>,
    names: HashMap<String, usize>,
    pub(super) follows: HashMap<String, HashSet<String>>,
    /// Current view per agent. `None` until an agent has answered once.
    pub(super) states: Vec<Option<AgentState>>,
    pub(super) posts: Vec<Post>,
    reactions: Vec<Reaction>,
    /// Posts each agent has been shown.
    pub(super) seen: Vec<HashSet<String>>,
    /// The last feed each agent read.
    last_feed: Vec<Vec<String>>,
    /// Which events each agent has heard of.
    heard_events: Vec<Vec<bool>>,
}

impl Society {
    pub(super) fn new(agents: Vec<Agent>, config: &SimulationConfig) -> Self {
        let count = agents.len();
        Self {
            names: agents
                .iter()
                .enumerate()
                .map(|(index, agent)| (agent.id.clone(), index))
                .collect(),
            agents,
            follows: HashMap::new(),
            states: vec![None; count],
            posts: Vec::new(),
            reactions: Vec::new(),
            seen: vec![HashSet::new(); count],
            last_feed: vec![Vec::new(); count],
            heard_events: vec![vec![false; config.events.len()]; count],
        }
    }

    pub(super) fn absorb(&mut self, record: &StepRecord) {
        for state in &record.states {
            if let Some(index) = self.names.get(&state.agent_id) {
                self.states[*index] = Some(state.clone());
            }
        }
        self.posts.extend(record.posts.iter().cloned());
        self.reactions.extend(record.reactions.iter().cloned());
    }

    pub(super) fn read(
        &mut self,
        index: usize,
        feed: Vec<String>,
        round: u32,
        config: &SimulationConfig,
    ) {
        self.seen[index].extend(feed.iter().cloned());
        self.last_feed[index] = feed;
        for (heard, event) in self.heard_events[index].iter_mut().zip(&config.events) {
            *heard |= event.round <= round;
        }
    }

    /// Events so far: those the agent knows, and those that are news to them, including
    /// any they missed because a call failed.
    pub(super) fn events<'a>(
        &self,
        index: usize,
        round: u32,
        config: &'a SimulationConfig,
    ) -> (Vec<&'a Event>, Vec<&'a Event>) {
        let (known, news): (Vec<_>, Vec<_>) = config
            .events
            .iter()
            .zip(&self.heard_events[index])
            .filter(|(event, _)| event.round <= round)
            .partition(|(_, heard)| **heard);
        let events = |list: Vec<(&'a Event, &bool)>| list.into_iter().map(|(e, _)| e).collect();
        (events(known), events(news))
    }

    pub(super) fn said(&self, index: usize, limit: usize) -> Vec<&str> {
        let id = &self.agents[index].id;
        let mut texts: Vec<&str> = self
            .posts
            .iter()
            .rev()
            .filter(|post| post.agent_id == *id)
            .take(limit)
            .map(|post| post.content.as_str())
            .collect();
        texts.reverse();
        texts
    }

    fn name(&self, agent_id: &str) -> &str {
        self.names
            .get(agent_id)
            .map_or("Someone", |index| self.agents[*index].name.as_str())
    }

    fn post(&self, id: &str) -> Option<&Post> {
        self.posts.iter().find(|post| post.id == id)
    }

    pub(super) fn item<'a>(&'a self, reader: usize, post: &'a Post) -> FeedItem<'a> {
        let author = self.names.get(&post.agent_id).copied();
        let me = self.agents.get(reader).map(|agent| agent.id.as_str());
        let answers = post
            .parent_id
            .as_deref()
            .and_then(|id| self.post(id))
            .map(|parent| {
                if Some(parent.agent_id.as_str()) == me {
                    "you"
                } else {
                    self.name(&parent.agent_id)
                }
            });
        FeedItem {
            author: self.name(&post.agent_id),
            occupation: author.map_or("", |index| self.agents[index].occupation.as_str()),
            answers,
            post,
            marked: self
                .reactions
                .iter()
                .any(|r| Some(r.agent_id.as_str()) == me && r.post_id == post.id),
        }
    }

    pub(super) fn memory(&self, index: usize) -> Memory<'_> {
        Memory {
            state: self.states[index].as_ref(),
            said: self.said(index, 3),
            heard: self.last_feed[index]
                .iter()
                .filter_map(|id| self.post(id))
                .take(5)
                .map(|post| (self.name(&post.agent_id), post.content.as_str()))
                .collect(),
        }
    }

    /// Just enough data to count engagement.
    pub(super) fn engagement(&self) -> crate::storage::RunData {
        crate::storage::RunData {
            posts: self.posts.clone(),
            reactions: self.reactions.clone(),
            ..Default::default()
        }
    }
}
