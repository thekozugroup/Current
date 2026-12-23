//! Who said what in a run, looked up by person, poll and round, and how many people are
//! behind each question.

use std::collections::{HashMap, HashSet};

use super::{
    doubt::{enough, judged, support_judged, usable},
    types::{Bands, FinalSource, Moods, Quote, Responses},
};
use crate::{
    model::{Agent, AgentState, Phase, Post, SimulationStatus, Stage},
    storage::RunData,
};

/// An agent's view with its owner, at one moment.
#[derive(Clone, Copy)]
pub(super) struct View<'a> {
    pub(super) agent: &'a Agent,
    pub(super) state: &'a AgentState,
}

/// Lookups over a run's data.
pub(super) struct Index<'a> {
    pub(super) data: &'a RunData,
    /// Whether the run ended before it was done, so that some people were never asked.
    pub(super) stopped: bool,
    pub(super) agents: HashMap<&'a str, &'a Agent>,
    pub(super) baseline: HashMap<&'a str, &'a AgentState>,
    pub(super) stability: HashMap<&'a str, &'a AgentState>,
    pub(super) finals: HashMap<&'a str, &'a AgentState>,
    /// Baseline and round states per agent, oldest first.
    pub(super) history: HashMap<&'a str, Vec<&'a AgentState>>,
    pub(super) posts: HashMap<&'a str, &'a Post>,
    /// Who answered an open question. The last poll asks them.
    pub(super) open: HashSet<&'a str>,
    pub(super) last_round: u32,
}

impl<'a> Index<'a> {
    pub(super) fn new(data: &'a RunData, status: SimulationStatus) -> Self {
        let mut index = Self {
            data,
            stopped: matches!(
                status,
                SimulationStatus::Failed | SimulationStatus::Cancelled
            ),
            agents: data.agents.iter().map(|a| (a.id.as_str(), a)).collect(),
            baseline: HashMap::new(),
            stability: HashMap::new(),
            finals: HashMap::new(),
            history: HashMap::new(),
            posts: data.posts.iter().map(|p| (p.id.as_str(), p)).collect(),
            open: (data.open_answers.iter())
                .map(|answer| answer.agent_id.as_str())
                .collect(),
            last_round: 0,
        };
        for state in &data.states {
            let id = state.agent_id.as_str();
            match state.stage {
                Stage::Baseline => {
                    index.baseline.insert(id, state);
                    index.history.entry(id).or_default().push(state);
                }
                Stage::Stability => {
                    index.stability.insert(id, state);
                }
                Stage::Round => {
                    index.last_round = index.last_round.max(state.round);
                    index.history.entry(id).or_default().push(state);
                }
                Stage::Final => {
                    index.finals.insert(id, state);
                }
            }
        }
        for states in index.history.values_mut() {
            states.sort_by_key(|state| (state.stage, state.round));
        }
        index
    }

    /// The agent's latest view up to and including a round, not counting the final poll.
    pub(super) fn at(&self, agent: &str, round: u32) -> Option<&'a AgentState> {
        self.history
            .get(agent)?
            .iter()
            .rev()
            .find(|state| state.round <= round)
            .copied()
    }

    /// Views at the end of a round, with inactive agents carried forward.
    pub(super) fn round_views(&self, round: u32) -> Vec<&'a AgentState> {
        self.data
            .agents
            .iter()
            .filter_map(|agent| self.at(&agent.id, round))
            .collect()
    }

    /// Whether this state from the poll that gives the result says anything.
    pub(super) fn tells(&self, state: &AgentState) -> bool {
        let last = match state.stage {
            Stage::Final => true,
            Stage::Baseline => self.data.config.rounds == 0,
            Stage::Stability | Stage::Round => false,
        };
        usable(state, last && self.open.contains(state.agent_id.as_str()))
    }

    /// What came back from everyone, or from one segment. `clear` says whether someone's
    /// answer to the question could be read.
    fn account(
        &self,
        segment: Option<&str>,
        state: impl Fn(&str) -> Option<&'a AgentState>,
        failed: &HashSet<&str>,
        clear: impl Fn(&AgentState) -> bool,
    ) -> Responses {
        let mut found = Responses::default();
        let people = (self.data.agents.iter())
            .filter(|agent| segment.is_none() || agent.segment_id.as_deref() == segment);
        for agent in people {
            match state(&agent.id) {
                Some(state) if clear(state) => found.clear += 1,
                Some(_) => found.unclear += 1,
                None if failed.contains(agent.id.as_str()) => found.no_reply += 1,
                None => found.not_reached += u32::from(self.stopped),
            }
        }
        found.asked = found.clear + found.missing();
        found
    }

    /// What came back in a private poll. `None` when the poll was not taken.
    pub(super) fn polled(
        &self,
        stage: Stage,
        segment: Option<&str>,
        clear: impl Fn(&AgentState) -> bool,
    ) -> Option<Responses> {
        let (states, phase) = match stage {
            Stage::Final => (&self.finals, Phase::Final),
            _ => (&self.baseline, Phase::Baseline),
        };
        let failed: HashSet<&str> = (self.data.issues.iter())
            .filter(|issue| issue.phase == phase)
            .filter_map(|issue| issue.agent_id.as_deref())
            .collect();
        (!states.is_empty() || !failed.is_empty())
            .then(|| self.account(segment, |id| states.get(id).copied(), &failed, clear))
    }

    /// What is known of everyone at the end of a round, or with `u32::MAX` after a
    /// discussion without a final poll.
    fn known(
        &self,
        round: u32,
        segment: Option<&str>,
        clear: impl Fn(&AgentState) -> bool,
    ) -> Responses {
        let failed = (self.data.issues.iter())
            .filter(|issue| matches!(issue.phase, Phase::Baseline | Phase::Rounds))
            .filter(|issue| issue.round.unwrap_or_default() <= round)
            .filter_map(|issue| issue.agent_id.as_deref())
            .collect();
        self.account(segment, |id| self.at(id, round), &failed, clear)
    }

    /// What came back on a question that polls and rounds both ask, at one moment.
    pub(super) fn moment(
        &self,
        (stage, round): (Stage, u32),
        segment: Option<&str>,
        clear: impl Fn(&AgentState) -> bool,
    ) -> Responses {
        match stage {
            Stage::Round => self.known(round, segment, clear),
            _ => self.polled(stage, segment, clear).unwrap_or_default(),
        }
    }

    /// What came back on the statement at one moment, with the verdict on `bands`.
    pub(super) fn position(
        &self,
        at: (Stage, u32),
        segment: Option<&str>,
        bands: &Bands,
    ) -> Responses {
        support_judged(
            self.moment(at, segment, |state| state.stance.is_some()),
            bands,
        )
    }

    /// What came back on how people feel at one moment, with the verdict on `moods`.
    pub(super) fn mood(
        &self,
        at: (Stage, u32),
        segment: Option<&str>,
        moods: Option<&Moods>,
    ) -> Responses {
        let gap = moods.map(|moods| moods.positive.count.abs_diff(moods.negative.count));
        judged(
            self.moment(at, segment, |state| state.sentiment.is_some()),
            gap,
        )
    }

    /// Whether there are final answers to the questions that only polls ask: the outcomes and
    /// how sure people are. Rounds do not ask them. When a run stops before its final poll no
    /// one has a final answer, and the first ones are not passed off as that.
    pub(super) fn measured(&self, source: FinalSource) -> bool {
        match source {
            FinalSource::Poll => true,
            FinalSource::LastRound => false,
            FinalSource::Baseline => self.data.config.rounds == 0 || !self.stopped,
        }
    }

    pub(super) fn final_views(&self) -> (FinalSource, Vec<View<'a>>) {
        // A poll that was stopped halfway would speak for only some of the agents.
        let told = self
            .finals
            .values()
            .filter(|state| self.tells(state))
            .count();
        let source = if enough(told, self.data.agents.len()) {
            FinalSource::Poll
        } else if self.last_round > 0 {
            FinalSource::LastRound
        } else {
            FinalSource::Baseline
        };
        let views = self
            .data
            .agents
            .iter()
            .filter_map(|agent| {
                let id = agent.id.as_str();
                let state = match source {
                    FinalSource::Poll => *self.finals.get(id)?,
                    FinalSource::LastRound => self.at(id, u32::MAX)?,
                    FinalSource::Baseline => *self.baseline.get(id)?,
                };
                Some(View { agent, state })
            })
            .collect();
        (source, views)
    }

    pub(super) fn baseline_views(&self) -> Vec<View<'a>> {
        self.data
            .agents
            .iter()
            .filter_map(|agent| {
                let state = *self.baseline.get(agent.id.as_str())?;
                Some(View { agent, state })
            })
            .collect()
    }

    pub(super) fn name(&self, agent: &str) -> String {
        self.agents
            .get(agent)
            .map_or_else(String::new, |agent| agent.name.clone())
    }

    pub(super) fn quote(&self, post: &Post) -> Quote {
        Quote {
            agent_id: post.agent_id.clone(),
            agent_name: self.name(&post.agent_id),
            text: post.content.clone(),
            post_id: Some(post.id.clone()),
            round: Some(post.round),
            stance: self
                .at(&post.agent_id, post.round)
                .and_then(|state| state.stance),
        }
    }
}

/// The moment that gives the result.
pub(super) fn moment_of(source: FinalSource) -> (Stage, u32) {
    match source {
        FinalSource::Poll => (Stage::Final, 0),
        FinalSource::LastRound => (Stage::Round, u32::MAX),
        FinalSource::Baseline => (Stage::Baseline, 0),
    }
}
