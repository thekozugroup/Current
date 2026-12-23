//! Every number the app shows, computed from stored answers and posts. Nothing here
//! calls a model.

mod compare;
mod stats;
mod types;

use std::collections::{BTreeSet, HashMap, HashSet};

pub use compare::compare;
pub use types::*;

use self::stats::{direction, mean, median, newcombe, repeated_share, share, stdev};
use crate::{
    model::{
        Action, Agent, AgentState, Answer, Band, Emotion, Outcome, OutcomeKind, Phase, Post,
        PostKind, ReactionKind, SimulationStatus, Stage,
    },
    storage::RunData,
    util::{clip, quoted_last, round_to},
};

/// Segments smaller than this show counts instead of percentages.
const SMALL_SEGMENT: u32 = 10;
/// Most voices listed.
const TOP_VOICES: usize = 8;
/// Most notable posts listed.
const NOTABLE_POSTS: usize = 5;
const CAVEAT: &str = "These people are simulated. Their reactions can surface arguments and weak spots worth checking. They do not forecast what real people will do, and the intervals reflect sample size only.";

/// An agent's view with its owner, at one moment.
#[derive(Clone, Copy)]
struct View<'a> {
    agent: &'a Agent,
    state: &'a AgentState,
}

/// Whether an answer in a poll tells anything: a position, a mood, an emotion, a confidence
/// or an answer to an outcome that could be read. `open` says whether the person also
/// answered an open question. An opinion in free text alone is no number.
pub(crate) fn usable(state: &AgentState, open: bool) -> bool {
    open || state.stance.is_some()
        || state.sentiment.is_some()
        || state.emotion.is_some()
        || state.confidence.is_some()
        || !state.answers.is_empty()
}

/// Whether enough people answered the final poll for it to stand for the group.
pub(crate) fn enough(answered: usize, people: usize) -> bool {
    answered > 0 && answered * 2 >= people
}

/// Decimals of the answers and means on a scale. A whole step is little on a wide scale and
/// everything on one from 0 to 1.
pub(crate) fn decimals(min: f64, max: f64) -> u32 {
    if max - min <= 2.0 { 2 } else { 1 }
}

/// Rounds a value on a scale with that many decimals.
pub(crate) fn to_decimals(value: f64, decimals: u32) -> f64 {
    round_to(value, i32::try_from(decimals).unwrap_or(4))
}

/// Lookups over a run's data.
struct Index<'a> {
    data: &'a RunData,
    /// Whether the run ended before it was done, so that some people were never asked.
    stopped: bool,
    agents: HashMap<&'a str, &'a Agent>,
    baseline: HashMap<&'a str, &'a AgentState>,
    stability: HashMap<&'a str, &'a AgentState>,
    finals: HashMap<&'a str, &'a AgentState>,
    /// Baseline and round states per agent, oldest first.
    history: HashMap<&'a str, Vec<&'a AgentState>>,
    posts: HashMap<&'a str, &'a Post>,
    /// Who answered an open question. The last poll asks them.
    open: HashSet<&'a str>,
    last_round: u32,
}

impl<'a> Index<'a> {
    fn new(data: &'a RunData, status: SimulationStatus) -> Self {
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
    fn at(&self, agent: &str, round: u32) -> Option<&'a AgentState> {
        self.history
            .get(agent)?
            .iter()
            .rev()
            .find(|state| state.round <= round)
            .copied()
    }

    /// Views at the end of a round, with inactive agents carried forward.
    fn round_views(&self, round: u32) -> Vec<&'a AgentState> {
        self.data
            .agents
            .iter()
            .filter_map(|agent| self.at(&agent.id, round))
            .collect()
    }

    /// Whether this state from the poll that gives the result says anything.
    fn tells(&self, state: &AgentState) -> bool {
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
    fn polled(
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
    fn moment(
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
    fn position(&self, at: (Stage, u32), segment: Option<&str>, bands: &Bands) -> Responses {
        support_judged(
            self.moment(at, segment, |state| state.stance.is_some()),
            bands,
        )
    }

    /// What came back on how people feel at one moment, with the verdict on `moods`.
    fn mood(&self, at: (Stage, u32), segment: Option<&str>, moods: Option<&Moods>) -> Responses {
        let gap = moods.map(|moods| moods.positive.count.abs_diff(moods.negative.count));
        judged(
            self.moment(at, segment, |state| state.sentiment.is_some()),
            gap,
        )
    }

    /// Whether there are final answers to the questions that only polls ask: the outcomes and
    /// how sure people are. Rounds do not ask them. When a run stops before its final poll no
    /// one has a final answer, and the first ones are not passed off as that.
    fn measured(&self, source: FinalSource) -> bool {
        match source {
            FinalSource::Poll => true,
            FinalSource::LastRound => false,
            FinalSource::Baseline => self.data.config.rounds == 0 || !self.stopped,
        }
    }

    fn final_views(&self) -> (FinalSource, Vec<View<'a>>) {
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

    fn baseline_views(&self) -> Vec<View<'a>> {
        self.data
            .agents
            .iter()
            .filter_map(|agent| {
                let state = *self.baseline.get(agent.id.as_str())?;
                Some(View { agent, state })
            })
            .collect()
    }

    fn name(&self, agent: &str) -> String {
        self.agents
            .get(agent)
            .map_or_else(String::new, |agent| agent.name.clone())
    }

    fn quote(&self, post: &Post) -> Quote {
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
fn moment_of(source: FinalSource) -> (Stage, u32) {
    match source {
        FinalSource::Poll => (Stage::Final, 0),
        FinalSource::LastRound => (Stage::Round, u32::MAX),
        FinalSource::Baseline => (Stage::Baseline, 0),
    }
}

/// Whether so many people are missing that a mean or a share cannot speak for the group.
fn many(missing: u32, people: u32) -> bool {
    missing > 0 && missing * 10 >= people
}

/// Whether the people without a clear answer could change how a question reads: a tenth of
/// everyone, or as many as lie between the two counts that are compared.
fn doubtful(responses: &Responses, gap: Option<u32>) -> bool {
    let missing = responses.left_out();
    many(missing, responses.people()) || (missing > 0 && gap.is_some_and(|gap| missing >= gap))
}

/// The counts with the verdict on them. Everything that asks whether a question is in
/// doubt, the warnings included, reads it from here.
fn judged(mut responses: Responses, gap: Option<u32>) -> Responses {
    responses.in_doubt = doubtful(&responses, gap);
    responses
}

/// The same for the position on the statement.
fn support_judged(responses: Responses, bands: &Bands) -> Responses {
    let gap = bands.support.count.abs_diff(bands.oppose.count);
    judged(responses, Some(gap))
}

/// How far the first option is ahead of the second. `None` with fewer than two.
fn lead(counts: &[usize]) -> Option<u32> {
    let mut counts = counts.to_vec();
    counts.sort_unstable();
    let first = counts.pop()?;
    Some(count(first - counts.pop()?))
}

/// The change between two shares. `None` when one of them has no one behind it.
fn change(now: &Share, before: &Share) -> Option<f64> {
    Some(round_to(now.known()? - before.known()?, 4))
}

/// Whether a change since the first answers is more than answers that vary. `value` reads
/// what changed from a state, from 0 to 1. Everyone is compared with themselves, once with
/// the first answer and once with the repeated one: a change that depends on which of the
/// two is taken is noise. `None` without a change or without repeated answers.
fn beyond_noise(
    index: &Index<'_>,
    views: &[View<'_>],
    change: Option<f64>,
    in_doubt: bool,
    value: impl Fn(&AgentState) -> Option<f64>,
) -> Option<bool> {
    let change = change?;
    let since = |before: &HashMap<&str, &AgentState>| -> Vec<f64> {
        views
            .iter()
            .filter_map(|view| {
                let before = before.get(view.agent.id.as_str())?;
                Some(value(view.state)? - value(before)?)
            })
            .collect()
    };
    let again = since(&index.stability);
    if again.is_empty() {
        return None;
    }
    let way = direction(&since(&index.baseline));
    let same_way = way == direction(&again) && f64::from(way) * change > 0.0;
    Some(same_way && !in_doubt)
}

/// 1 for someone who supports the statement, 0 for anyone else with a clear position.
fn supports(state: &AgentState) -> Option<f64> {
    let support = Band::of(state.stance?) == Band::Support;
    Some(f64::from(u8::from(support)))
}

/// Computes every metric. `None` until the first answers are in.
pub(crate) fn compute(
    simulation_id: &str,
    status: SimulationStatus,
    data: &RunData,
) -> Option<Results> {
    let index = Index::new(data, status);
    let (source, views) = index.final_views();
    if views.is_empty() {
        return None;
    }
    let first = index.baseline_views();
    let discussed = source != FinalSource::Baseline;
    let latest = bands(views.iter().map(|view| view.state));
    let baseline = bands(first.iter().map(|view| view.state));
    let baseline_responses = index.position((Stage::Baseline, 0), None, &baseline);
    let responses = index.position(moment_of(source), None, &latest);
    let in_doubt = responses.in_doubt || (discussed && baseline_responses.in_doubt);
    let measured = index.measured(source);
    let polled: &[View<'_>] = if measured { &views } else { &[] };
    let answered = count(views.iter().filter(|view| index.tells(view.state)).count());

    let minds_changed = discussed
        .then(|| minds_changed(&index, &views, in_doubt))
        .flatten();
    let support_change = change(&latest.support, &baseline.support).filter(|_| discussed);
    let confidence_responses = measured
        .then(|| {
            let (stage, _) = moment_of(source);
            index.polled(stage, None, |state| state.confidence.is_some())
        })
        .flatten()
        .map(|counts| judged(counts, None));
    let states: Vec<&AgentState> = views.iter().map(|view| view.state).collect();
    let consensus = consensus(&states, responses.in_doubt);
    let mut results = Results {
        simulation_id: simulation_id.to_owned(),
        status,
        final_source: source,
        answered,
        support: Support {
            latest,
            baseline,
            change: support_change,
            change_beyond_noise: beyond_noise(&index, &views, support_change, in_doubt, supports),
            responses,
            baseline_responses,
        },
        opinion: opinion(&index),
        decisions: data
            .config
            .outcomes
            .iter()
            .map(|outcome| decision(&index, outcome, polled, &first, source))
            .collect(),
        sentiment: sentiment(&index, &views, &first, source),
        consensus,
        polarization: polarization(&latest, &views, responses.in_doubt),
        minds_changed,
        themes: themes(&index, &views),
        segments: segments(&index, &views, polled, &first, source),
        voices: voices(&index, &views, responses.in_doubt),
        notable_posts: notable_posts(&index),
        engagement: engagement(data),
        reliability: Reliability {
            planned: data.config.population.size,
            answered,
            coverage: 0.0,
            failed_call_rate: 0.0,
            failed_poll_rate: failed_poll_rate(data),
            mean_confidence: average(polled.iter().filter_map(|v| v.state.confidence), 4),
            confidence_responses,
            baseline_spread: stdev(first.iter().filter_map(|v| v.state.stance))
                .map(|spread| round_to(spread, 4)),
            repeated_posts: round_to(
                repeated_share(data.posts.iter().map(|post| post.content.as_str())),
                4,
            ),
            kept_stances: count(data.states.iter().filter(|s| s.kept_stance).count()),
            unclear_answers: count(data.states.iter().map(|s| s.unclear.len()).sum()),
            copied_examples: count(data.states.iter().filter(|s| s.copied_example).count()),
            usage: data.usage.clone(),
            warnings: Vec::new(),
            issues: data.issues.iter().take(20).cloned().collect(),
            caveat: CAVEAT.to_owned(),
        },
        report: data.report.clone(),
    };
    finish_reliability(&mut results, &Asked::count(data));
    Some(results)
}

/// The short version for lists.
pub(crate) fn headline(results: &Results) -> Headline {
    let top = results
        .decisions
        .iter()
        .find_map(|decision| match decision {
            Decision::Choice {
                outcome_id,
                options,
                top: Some(top),
                responses,
                ..
            } => {
                let option = options.iter().find(|option| option.option == *top)?;
                let top = TopDecision {
                    outcome_id: outcome_id.clone(),
                    option: top.clone(),
                    share: option.latest?,
                };
                Some((top, *responses))
            }
            _ => None,
        });
    let (top_decision, top_decision_responses) = top.unzip();
    Headline {
        support: results.support.latest.support,
        support_responses: Some(results.support.responses),
        support_change: results.support.change,
        support_change_beyond_noise: results.support.change_beyond_noise,
        sentiment_responses: Some(results.sentiment.responses),
        sentiment: results.sentiment.mean,
        sentiment_label: results.sentiment.label.clone(),
        top_decision,
        top_decision_responses: top_decision_responses.flatten(),
        text: results.report.as_ref().map(|r| r.headline.clone()),
    }
}

/// A mean rounded for showing. `None` when there is nothing to average.
fn average(values: impl Iterator<Item = f64>, places: i32) -> Option<f64> {
    mean(values).map(|mean| round_to(mean, places))
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn bands<'a>(states: impl Iterator<Item = &'a AgentState>) -> Bands {
    let stances: Vec<f64> = states.filter_map(|state| state.stance).collect();
    let of = |band| {
        share(
            stances.iter().filter(|s| Band::of(**s) == band).count(),
            stances.len(),
        )
    };
    Bands {
        support: of(Band::Support),
        neutral: of(Band::Neutral),
        oppose: of(Band::Oppose),
        mean_stance: average(stances.iter().copied(), 4),
    }
}

fn opinion(index: &Index<'_>) -> Vec<OpinionPoint> {
    let (source, last) = index.final_views();
    let point = |stage, round, label: String, states: &[&AgentState]| {
        let bands = bands(states.iter().copied());
        // Without a poll the last round is the result, with everything known by then.
        let ends = source == FinalSource::LastRound && round == index.last_round;
        let at = (stage, if ends { u32::MAX } else { round });
        let responses = index.position(at, None, &bands);
        let felt = moods(states.iter().copied());
        OpinionPoint {
            stage,
            round,
            label,
            bands,
            mean_sentiment: average(states.iter().filter_map(|s| s.sentiment), 4),
            consensus: consensus(states, responses.in_doubt),
            responses,
            sentiment_responses: index.mood(at, None, felt.as_ref()),
            events: if stage == Stage::Round {
                index
                    .data
                    .config
                    .events
                    .iter()
                    .filter(|event| event.round == round)
                    .map(|event| event.content.clone())
                    .collect()
            } else {
                Vec::new()
            },
        }
    };
    let mut points = vec![point(
        Stage::Baseline,
        0,
        "Start".to_owned(),
        &index.round_views(0),
    )];
    for round in 1..=index.last_round {
        let views = index.round_views(round);
        points.push(point(Stage::Round, round, format!("Round {round}"), &views));
    }
    if source == FinalSource::Poll {
        let states: Vec<&AgentState> = last.iter().map(|view| view.state).collect();
        points.push(point(
            Stage::Final,
            index.last_round,
            "Final poll".to_owned(),
            &states,
        ));
    }
    points
}

fn chosen<'a>(state: &'a AgentState, outcome: &Outcome) -> Option<&'a str> {
    match state.answers.get(&outcome.id)? {
        Answer::Choice(option) => Some(option),
        Answer::Scale(_) => None,
    }
}

fn rated(state: &AgentState, outcome: &Outcome) -> Option<f64> {
    match state.answers.get(&outcome.id)? {
        Answer::Scale(value) => Some(*value),
        Answer::Choice(_) => None,
    }
}

/// Agents per option, in the order of the options.
fn tally(views: &[View<'_>], outcome: &Outcome) -> Vec<usize> {
    outcome
        .options
        .iter()
        .map(|option| {
            views
                .iter()
                .filter(|view| chosen(view.state, outcome) == Some(option))
                .count()
        })
        .collect()
}

/// Index of the single largest count.
fn leader(counts: &[usize]) -> Option<usize> {
    let most = *counts.iter().max().filter(|most| **most > 0)?;
    let mut leaders = counts.iter().enumerate().filter(|(_, c)| **c == most);
    match (leaders.next(), leaders.next()) {
        (Some((index, _)), None) => Some(index),
        _ => None,
    }
}

fn in_segment<'a>(views: &[View<'a>], id: &str) -> Vec<View<'a>> {
    views
        .iter()
        .filter(|view| view.agent.segment_id.as_deref() == Some(id))
        .copied()
        .collect()
}

fn decision(
    index: &Index<'_>,
    outcome: &Outcome,
    views: &[View<'_>],
    first: &[View<'_>],
    source: FinalSource,
) -> Decision {
    let discussed = source != FinalSource::Baseline;
    let measured = index.measured(source);
    // The poll that gives the result, and the first one.
    let last = |segment: Option<&str>, clear: &dyn Fn(&AgentState) -> bool| {
        measured
            .then(|| index.polled(moment_of(source).0, segment, clear))
            .flatten()
    };
    let polls = |clear: &dyn Fn(&AgentState) -> bool| {
        (
            last(None, clear),
            index.polled(Stage::Baseline, None, clear),
        )
    };
    let doubts = |last: Option<Responses>, first: Option<Responses>| {
        [last, first].into_iter().flatten().any(|r| r.in_doubt)
    };
    let outcome_id = outcome.id.clone();
    let prompt = outcome.prompt.clone();
    let config = &index.data.config;
    match outcome.kind {
        OutcomeKind::Choice => {
            let (now, before) = (tally(views, outcome), tally(first, outcome));
            let (total, first_total) = (now.iter().sum(), before.iter().sum());
            let clear = |state: &AgentState| chosen(state, outcome).is_some();
            let (responses, baseline_responses) = polls(&clear);
            let responses = responses.map(|counts| judged(counts, lead(&now)));
            let baseline_responses = baseline_responses.map(|counts| judged(counts, lead(&before)));
            let in_doubt = doubts(responses, baseline_responses);
            Decision::Choice {
                outcome_id,
                prompt,
                options: outcome
                    .options
                    .iter()
                    .zip(now.iter().zip(&before))
                    .map(|(option, (now, before))| {
                        let latest = measured.then(|| share(*now, total));
                        let baseline = share(*before, first_total);
                        let change = latest
                            .filter(|_| discussed)
                            .and_then(|latest| change(&latest, &baseline));
                        let chose = |state: &AgentState| {
                            let same = chosen(state, outcome)? == option;
                            Some(f64::from(u8::from(same)))
                        };
                        OptionResult {
                            option: option.clone(),
                            latest,
                            baseline,
                            change,
                            change_beyond_noise: beyond_noise(
                                index, views, change, in_doubt, chose,
                            ),
                        }
                    })
                    .collect(),
                top: leader(&now).and_then(|i| outcome.options.get(i).cloned()),
                segments: config
                    .population
                    .segments
                    .iter()
                    .map(|segment| {
                        let counts = tally(&in_segment(views, &segment.id), outcome);
                        SegmentAnswer {
                            segment_id: segment.id.clone(),
                            segment_name: segment.name.clone(),
                            responses: last(Some(&segment.id), &clear)
                                .map(|found| judged(found, lead(&counts))),
                            total: count(counts.iter().sum()),
                            counts: counts.into_iter().map(count).collect(),
                            mean: None,
                        }
                    })
                    .collect(),
                responses,
                baseline_responses,
            }
        }
        OutcomeKind::Scale => {
            let (min, max) = outcome.range();
            let values = |views: &[View<'_>]| -> Vec<f64> {
                views
                    .iter()
                    .filter_map(|view| rated(view.state, outcome))
                    .collect()
            };
            let (now, before) = (values(views), values(first));
            let decimals = decimals(min, max);
            let exact = |values: &[f64]| mean(values.iter().copied());
            let shown = |value: f64| to_decimals(value, decimals);
            let clear = |state: &AgentState| rated(state, outcome).is_some();
            let (responses, baseline_responses) = polls(&clear);
            let [responses, baseline_responses] =
                [responses, baseline_responses].map(|counts| counts.map(|c| judged(c, None)));
            let change = match (exact(&now), exact(&before)) {
                (Some(now), Some(before)) if discussed => Some(shown(now - before)),
                _ => None,
            };
            let place = |state: &AgentState| {
                (max > min).then_some((rated(state, outcome)? - min) / (max - min))
            };
            Decision::Scale {
                outcome_id,
                prompt,
                min,
                max,
                decimals,
                min_label: outcome.min_label.clone(),
                max_label: outcome.max_label.clone(),
                answered: count(now.len()),
                mean: exact(&now).map(shown),
                median: median(&now).map(shown),
                exact_mean: exact(&now).map(|mean| round_to(mean, 4)),
                spread: stdev(now.iter().copied()).map(|spread| round_to(spread, 4)),
                baseline_mean: exact(&before).map(shown),
                change,
                change_beyond_noise: beyond_noise(
                    index,
                    views,
                    change,
                    doubts(responses, baseline_responses),
                    place,
                ),
                distribution: histogram(&now, min, max),
                segments: config
                    .population
                    .segments
                    .iter()
                    .map(|segment| {
                        let values = values(&in_segment(views, &segment.id));
                        SegmentAnswer {
                            segment_id: segment.id.clone(),
                            segment_name: segment.name.clone(),
                            responses: last(Some(&segment.id), &clear)
                                .map(|found| judged(found, None)),
                            total: count(values.len()),
                            counts: Vec::new(),
                            mean: exact(&values).map(shown),
                        }
                    })
                    .collect(),
                responses,
                baseline_responses,
            }
        }
        OutcomeKind::Open => {
            let stance = |agent: &str| {
                let asked = index.finals.get(agent).copied();
                asked.or_else(|| index.at(agent, u32::MAX))?.stance
            };
            let mut groups: Vec<(&str, Vec<Quote>)> = Vec::new();
            let mut ungrouped = Vec::new();
            let (mut answered, mut unsorted) = (0, 0);
            for answer in &index.data.open_answers {
                if answer.outcome_id != outcome.id {
                    continue;
                }
                answered += 1;
                let key = (answer.outcome_id.clone(), answer.agent_id.clone());
                unsorted += usize::from(index.data.unsorted_answers.contains(&key));
                let quote = Quote {
                    agent_id: answer.agent_id.clone(),
                    agent_name: index.name(&answer.agent_id),
                    text: answer.text.clone(),
                    post_id: None,
                    round: None,
                    stance: stance(&answer.agent_id),
                };
                match answer.group.as_deref() {
                    None => ungrouped.push(quote),
                    Some(label) => match groups.iter_mut().find(|(name, _)| *name == label) {
                        Some((_, quotes)) => quotes.push(quote),
                        None => groups.push((label, vec![quote])),
                    },
                }
            }
            groups.sort_by_key(|(_, quotes)| std::cmp::Reverse(quotes.len()));
            // Answers to an open question are shown even when the poll that asked it failed.
            let first = index.data.config.rounds == 0;
            let asked = if first { Stage::Baseline } else { Stage::Final };
            let responses = index.polled(asked, None, |state| {
                (index.data.open_answers.iter())
                    .any(|a| a.outcome_id == outcome.id && a.agent_id == state.agent_id)
            });
            let responses = responses.map(|counts| judged(counts, None));
            Decision::Open {
                outcome_id,
                prompt,
                answered: count(answered),
                groups: groups
                    .into_iter()
                    .map(|(label, mut quotes)| {
                        let share = share(quotes.len(), answered - unsorted);
                        quotes.truncate(3);
                        AnswerGroup {
                            label: label.to_owned(),
                            share,
                            quotes,
                        }
                    })
                    .collect(),
                ungrouped,
                unsorted: count(unsorted),
                responses,
                baseline_responses: responses.filter(|_| first),
            }
        }
    }
}

/// One column per whole number for short whole-number scales, otherwise ten equal ones. A
/// scale with two decimals, such as 0 to 1, always gets ten.
fn histogram(values: &[f64], min: f64, max: f64) -> Vec<Bin> {
    let whole =
        min.fract() == 0.0 && max.fract() == 0.0 && max - min <= 20.0 && decimals(min, max) == 1;
    let bins = if whole { (max - min) as usize + 1 } else { 10 };
    let width = (max - min) / 10.0;
    let mut counts = vec![0u32; bins];
    for value in values {
        let at = if whole {
            (value - min).round()
        } else {
            // 0.6 / 0.2 is a little less than 3.
            ((value - min) / width + 1e-9).floor()
        };
        if let Some(count) = counts.get_mut((at.max(0.0) as usize).min(bins - 1)) {
            *count += 1;
        }
    }
    counts
        .into_iter()
        .enumerate()
        .map(|(i, count)| {
            let (from, to) = if whole {
                (min + i as f64, min + i as f64)
            } else {
                (min + width * i as f64, min + width * (i + 1) as f64)
            };
            Bin {
                from: round_to(from, 4),
                to: round_to(to, 4),
                count,
            }
        })
        .collect()
}

/// Sentiment in words.
pub(crate) fn sentiment_label(value: f64) -> &'static str {
    match value {
        v if v <= -0.6 => "Very negative",
        v if v <= -0.2 => "Negative",
        v if v < 0.2 => "Mixed",
        v if v < 0.6 => "Positive",
        _ => "Very positive",
    }
}

/// People by mood. `None` when no one said how they feel.
fn moods<'a>(states: impl Iterator<Item = &'a AgentState>) -> Option<Moods> {
    let felt: Vec<f64> = states.filter_map(|state| state.sentiment).collect();
    let of = |labels: [&str; 2]| {
        let in_it = felt
            .iter()
            .filter(|v| labels.contains(&sentiment_label(**v)));
        share(in_it.count(), felt.len())
    };
    (!felt.is_empty()).then(|| Moods {
        positive: of(["Positive", "Very positive"]),
        neutral: of(["Mixed"; 2]),
        negative: of(["Negative", "Very negative"]),
    })
}

fn sentiment(
    index: &Index<'_>,
    views: &[View<'_>],
    first: &[View<'_>],
    source: FinalSource,
) -> Sentiment {
    let of = |views: &[View<'_>]| moods(views.iter().map(|view| view.state));
    let (latest, baseline) = (of(views), of(first));
    let exact = |views: &[View<'_>]| mean(views.iter().filter_map(|v| v.state.sentiment));
    let (now, before) = (exact(views), exact(first));
    let change = match (now, before) {
        (Some(now), Some(before)) if source != FinalSource::Baseline => Some(now - before),
        _ => None,
    };
    let at = moment_of(source);
    let responses = index.mood(at, None, latest.as_ref());
    let baseline_responses = index.mood((Stage::Baseline, 0), None, baseline.as_ref());
    let known: Vec<Emotion> = views.iter().filter_map(|v| v.state.emotion).collect();
    let felt = Emotion::ALL.map(|emotion| known.iter().filter(|felt| **felt == emotion).count());
    let mean = now.map(|mean| round_to(mean, 4));
    Sentiment {
        mean,
        baseline_mean: before.map(|mean| round_to(mean, 4)),
        label: mean.map(|mean| sentiment_label(mean).to_owned()),
        positive: latest.map(|moods| moods.positive),
        neutral: latest.map(|moods| moods.neutral),
        negative: latest.map(|moods| moods.negative),
        baseline,
        change_beyond_noise: beyond_noise(
            index,
            views,
            change,
            responses.in_doubt || baseline_responses.in_doubt,
            |state| state.sentiment.map(|felt| f64::midpoint(felt, 1.0)),
        ),
        responses,
        baseline_responses,
        emotions: Emotion::ALL
            .into_iter()
            .zip(felt)
            .map(|(emotion, people)| EmotionShare {
                emotion,
                share: share(people, known.len()),
            })
            .collect(),
        emotion_responses: judged(
            index.moment(at, None, |state| state.emotion.is_some()),
            lead(&felt),
        ),
    }
}

/// A score without anyone behind it.
fn no_score(in_doubt: bool) -> Score {
    Score {
        score: None,
        label: "No clear answers".to_owned(),
        note: None,
        in_doubt,
    }
}

/// `in_doubt` says that people without a clear position could change the picture. Then the
/// agreement of the others says nothing about how the model writes.
fn consensus(states: &[&AgentState], in_doubt: bool) -> Score {
    let stances: Vec<f64> = states.iter().filter_map(|state| state.stance).collect();
    let Some(spread) = stdev(stances.iter().copied()) else {
        return no_score(in_doubt);
    };
    let score = (1.0 - spread).clamp(0.0, 1.0);
    let label = match score {
        s if s >= 0.8 => "Strong agreement",
        s if s >= 0.6 => "Broad agreement",
        s if s >= 0.4 => "Mixed views",
        _ => "Divided",
    };
    Score {
        score: Some(round_to(score, 4)),
        label: label.to_owned(),
        note: if stances.len() < 2 {
            Some("One person always agrees with themselves.".to_owned())
        } else {
            (score >= 0.8 && !in_doubt).then(|| {
                "Agreement this high can come from one model writing every answer.".to_owned()
            })
        },
        in_doubt,
    }
}

/// `2 x supporters x opponents x distance between their mean stances`.
fn polarization(bands: &Bands, views: &[View<'_>], in_doubt: bool) -> Score {
    if bands.support.total == 0 {
        return no_score(in_doubt);
    }
    let camp = |band| {
        mean(
            views
                .iter()
                .filter_map(|v| v.state.stance)
                .filter(|stance| Band::of(*stance) == band),
        )
    };
    let (support, oppose) = (bands.support.share, bands.oppose.share);
    let score = match (camp(Band::Support), camp(Band::Oppose)) {
        (Some(for_it), Some(against)) => {
            (2.0 * support * oppose * (for_it - against)).clamp(0.0, 1.0)
        }
        // One camp alone is no split.
        _ => 0.0,
    };
    let label = match score {
        s if s < 0.1 => "Low",
        s if s < 0.3 => "Some",
        s if s < 0.6 => "High",
        _ => "Two camps",
    };
    Score {
        score: Some(round_to(score, 4)),
        label: label.to_owned(),
        note: None,
        in_doubt,
    }
}

/// `None` when no one took a clear position both times.
fn minds_changed(index: &Index<'_>, views: &[View<'_>], in_doubt: bool) -> Option<MindsChanged> {
    const BANDS: [Band; 3] = [Band::Support, Band::Neutral, Band::Oppose];
    let pairs: Vec<(Band, Band)> = views
        .iter()
        .filter_map(|view| {
            let before = index.baseline.get(view.agent.id.as_str())?;
            Some((Band::of(before.stance?), Band::of(view.state.stance?)))
        })
        .collect();
    if pairs.is_empty() {
        return None;
    }
    let changed = share(pairs.iter().filter(|(a, b)| a != b).count(), pairs.len());
    let retest: Vec<bool> = index
        .stability
        .iter()
        .filter_map(|(agent, again)| {
            let before = index.baseline.get(agent)?;
            Some(Band::of(before.stance?) != Band::of(again.stance?))
        })
        .collect();
    let noise =
        (!retest.is_empty()).then(|| share(retest.iter().filter(|c| **c).count(), retest.len()));
    let over_noise = noise.map(|noise| {
        let pair = |share: Share| (f64::from(share.count), f64::from(share.total));
        let exact = |share: Share| f64::from(share.count) / f64::from(share.total);
        let (low, high) = newcombe(pair(changed), pair(noise));
        Difference {
            delta: round_to(exact(changed) - exact(noise), 4),
            low: round_to(low, 4),
            high: round_to(high, 4),
        }
    });
    let larger = over_noise.map(|difference| difference.low > 0.0);
    let detectable = larger.map(|larger| larger && !in_doubt);
    let note = match (noise, larger) {
        _ if changed.count == 0 => "No views changed.".to_owned(),
        (Some(_), Some(true)) if in_doubt => {
            "Too many people gave no clear position to say whether the discussion changed views."
                .to_owned()
        }
        (Some(noise), Some(larger)) => {
            let changed = match noise.count {
                0 => "none".to_owned(),
                count => count.to_string(),
            };
            let verdict = if larger {
                "is larger than that"
            } else {
                "cannot be told apart from that"
            };
            format!(
                "Asking the same question twice changed {changed} of {} views. The change after the discussion {verdict}.",
                noise.total
            )
        }
        _ => "First answers were not all asked twice, so some of this change may be noise."
            .to_owned(),
    };
    Some(MindsChanged {
        changed,
        noise,
        over_noise,
        detectable,
        in_doubt,
        flows: BANDS
            .into_iter()
            .flat_map(|from| BANDS.map(|to| (from, to)))
            .map(|(from, to)| Flow {
                from,
                to,
                count: count(pairs.iter().filter(|pair| **pair == (from, to)).count()),
            })
            .collect(),
        note,
    })
}

fn themes(index: &Index<'_>, views: &[View<'_>]) -> Themes {
    let data = index.data;
    if data.themes.is_empty() {
        return Themes::default();
    }
    let sorted = || (data.posts.iter()).filter(|post| !data.unsorted_posts.contains(&post.id));
    let writers: HashSet<&str> = sorted().map(|post| post.agent_id.as_str()).collect();
    let engagement = received(data);
    let stances: HashMap<&str, f64> = views
        .iter()
        .filter_map(|view| Some((view.agent.id.as_str(), view.state.stance?)))
        .collect();
    let mut items: Vec<ThemeResult> = data
        .themes
        .iter()
        .filter_map(|theme| {
            let mut posts: Vec<&Post> = data
                .posts
                .iter()
                .filter(|post| post.theme_id.as_ref() == Some(&theme.id))
                .collect();
            if posts.is_empty() {
                return None;
            }
            // In a fixed order, because the last digit of a sum depends on it.
            let authors: BTreeSet<&str> = posts.iter().map(|p| p.agent_id.as_str()).collect();
            let leans: Vec<f64> = (authors.iter())
                .filter_map(|id| stances.get(id).copied())
                .collect();
            let moods: Vec<f64> = (posts.iter())
                .filter_map(|post| index.at(&post.agent_id, post.round)?.sentiment)
                .collect();
            let few = |known: usize, all: usize| many(count(all - known), count(all));
            let total = posts.len();
            // Most engaged first, then the fuller post, then the earlier one.
            posts.sort_by(|a, b| {
                let score = |p: &Post| engagement.get(p.id.as_str()).map_or(0.0, Received::score);
                score(b)
                    .total_cmp(&score(a))
                    .then(b.content.len().min(240).cmp(&a.content.len().min(240)))
                    .then(a.seq.cmp(&b.seq))
            });
            let mut quoted = HashSet::new();
            let quotes = posts
                .iter()
                .filter(|post| quoted.insert(post.agent_id.as_str()))
                .take(3)
                .map(|post| index.quote(post))
                .collect();
            Some(ThemeResult {
                id: theme.id.clone(),
                title: theme.title.clone(),
                summary: theme.summary.clone(),
                authors: share(authors.len(), writers.len()),
                posts: count(total),
                lean: average(leans.iter().copied(), 4),
                lean_in_doubt: few(leans.len(), authors.len()),
                sentiment: average(moods.iter().copied(), 4),
                sentiment_in_doubt: few(moods.len(), total),
                quotes,
            })
        })
        .collect();
    items.sort_by(|a, b| {
        (b.authors.count, b.posts)
            .cmp(&(a.authors.count, a.posts))
            .then_with(|| a.title.cmp(&b.title))
    });
    Themes {
        items,
        other_posts: Some(count(
            sorted().filter(|post| post.theme_id.is_none()).count(),
        )),
        unsorted_posts: count(data.unsorted_posts.len()),
    }
}

/// `polled` are the views of the poll that gives the result, or none without one.
fn segments(
    index: &Index<'_>,
    views: &[View<'_>],
    polled: &[View<'_>],
    first: &[View<'_>],
    source: FinalSource,
) -> Vec<SegmentResult> {
    let data = index.data;
    let discussed = source != FinalSource::Baseline;
    let at = moment_of(source);
    let choice = data
        .config
        .outcomes
        .iter()
        .find(|outcome| outcome.kind == OutcomeKind::Choice);
    data.config
        .population
        .segments
        .iter()
        .map(|segment| {
            let members = in_segment(views, &segment.id);
            let now = bands(members.iter().map(|view| view.state));
            let before = bands(in_segment(first, &segment.id).iter().map(|view| view.state));
            let id = Some(segment.id.as_str());
            let responses = index.position(at, id, &now);
            let first_responses = index.position((Stage::Baseline, 0), id, &before);
            let in_doubt = responses.in_doubt || first_responses.in_doubt;
            let support_change = change(&now.support, &before.support).filter(|_| discussed);
            let felt = moods(members.iter().map(|view| view.state));
            SegmentResult {
                id: segment.id.clone(),
                name: segment.name.clone(),
                size: count(members.len()),
                bands: now,
                support_change,
                support_change_beyond_noise: beyond_noise(
                    index,
                    &members,
                    support_change,
                    in_doubt,
                    supports,
                ),
                responses,
                sentiment_responses: index.mood(at, id, felt.as_ref()),
                sentiment: average(members.iter().filter_map(|v| v.state.sentiment), 4),
                top_decision: choice.and_then(|outcome| {
                    let counts = tally(&in_segment(polled, &segment.id), outcome);
                    let top = leader(&counts)?;
                    Some(TopDecision {
                        outcome_id: outcome.id.clone(),
                        option: outcome.options.get(top)?.clone(),
                        share: share(*counts.get(top)?, counts.iter().sum()),
                    })
                }),
                counts_only: count(members.len()) < SMALL_SEGMENT,
            }
        })
        .collect()
}

/// Engagement one post received from people other than its author.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Received {
    pub replies: u32,
    pub agrees: u32,
    pub disagrees: u32,
}

impl Received {
    fn score(&self) -> f64 {
        2.0 * f64::from(self.replies) + f64::from(self.agrees) + 0.5 * f64::from(self.disagrees)
    }
}

pub(crate) fn received(data: &RunData) -> HashMap<&str, Received> {
    let authors: HashMap<&str, &str> = data
        .posts
        .iter()
        .map(|post| (post.id.as_str(), post.agent_id.as_str()))
        .collect();
    let mut totals: HashMap<&str, Received> = HashMap::new();
    for post in &data.posts {
        if let Some(parent) = post.parent_id.as_deref()
            && authors
                .get(parent)
                .is_some_and(|author| *author != post.agent_id)
        {
            totals.entry(parent).or_default().replies += 1;
        }
    }
    for reaction in &data.reactions {
        if authors
            .get(reaction.post_id.as_str())
            .is_some_and(|author| *author != reaction.agent_id)
        {
            let total = totals.entry(reaction.post_id.as_str()).or_default();
            match reaction.kind {
                ReactionKind::Agree => total.agrees += 1,
                ReactionKind::Disagree => total.disagrees += 1,
            }
        }
    }
    totals
}

fn voices(index: &Index<'_>, views: &[View<'_>], in_doubt: bool) -> Voices {
    let mut per_agent: HashMap<&str, Received> = HashMap::new();
    for (post, got) in received(index.data) {
        if let Some(post) = index.posts.get(post) {
            let total = per_agent.entry(post.agent_id.as_str()).or_default();
            total.replies += got.replies;
            total.agrees += got.agrees;
            total.disagrees += got.disagrees;
        }
    }
    let everyones: f64 = per_agent.values().map(Received::score).sum();
    let mut top: Vec<Voice> = views
        .iter()
        .filter_map(|view| {
            let got = per_agent.get(view.agent.id.as_str())?;
            Some(Voice {
                agent_id: view.agent.id.clone(),
                name: view.agent.name.clone(),
                occupation: view.agent.occupation.clone(),
                segment_id: view.agent.segment_id.clone(),
                score: got.score(),
                // Whoever is in here got a response, so this is above 0.
                share: round_to(got.score() / everyones, 4),
                replies: got.replies,
                agrees: got.agrees,
                disagrees: got.disagrees,
                stance: view.state.stance,
            })
        })
        .collect();
    top.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.agent_id.cmp(&b.agent_id))
    });
    top.truncate(TOP_VOICES);

    let posters: HashSet<&str> = index
        .data
        .posts
        .iter()
        .filter(|post| post.round > 0)
        .map(|post| post.agent_id.as_str())
        .collect();
    let spoke: Vec<&AgentState> = (views.iter())
        .filter(|view| posters.contains(view.agent.id.as_str()))
        .map(|view| view.state)
        .collect();
    let posters = bands(spoke.iter().copied()).support;
    let silent = count(spoke.len()) - posters.total;
    let in_doubt = in_doubt || many(silent, count(spoke.len()));
    let everyone = bands(views.iter().map(|view| view.state)).support;
    let gap = change(&posters, &everyone).map(|gap| VoiceGap {
        posters,
        everyone,
        gap,
        in_doubt,
    });
    Voices { top, gap }
}

/// The posts with the most replies, agreement and disagreement, then those with the highest
/// score. A post is listed once, so one that leads twice makes room for another that is
/// level with it, or for none.
fn notable_posts(index: &Index<'_>) -> Vec<NotablePost> {
    let received = received(index.data);
    let mut left: Vec<(&Post, Received)> = (index.data.posts.iter())
        .filter_map(|post| Some((post, *received.get(post.id.as_str())?)))
        .collect();
    // Among equals the higher score goes first, then the earlier post.
    left.sort_by(|(a, x), (b, y)| {
        (y.score().total_cmp(&x.score()))
            .then(a.seq.cmp(&b.seq))
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut found = Vec::new();
    for reason in [
        NotableReason::MostReplies,
        NotableReason::MostAgreement,
        NotableReason::MostDisagreement,
    ] {
        let of = |got: &Received| match reason {
            NotableReason::MostReplies => got.replies,
            NotableReason::MostAgreement => got.agrees,
            _ => got.disagrees,
        };
        let most = received.values().map(of).max().unwrap_or_default();
        let at = left.iter().position(|(_, got)| most > 0 && of(got) == most);
        found.extend(at.map(|at| (reason, left.remove(at))));
    }
    let others = left
        .into_iter()
        .map(|post| (NotableReason::NextByScore, post));
    found.extend(others);
    found.truncate(NOTABLE_POSTS);
    found
        .into_iter()
        .map(|(reason, (post, got))| {
            let author = index.agents.get(post.agent_id.as_str());
            NotablePost {
                post_id: post.id.clone(),
                reason,
                agent_id: post.agent_id.clone(),
                agent_name: index.name(&post.agent_id),
                occupation: author.map_or_else(String::new, |agent| agent.occupation.clone()),
                round: post.round,
                text: post.content.clone(),
                stance: index.quote(post).stance,
                replies: got.replies,
                agrees: got.agrees,
                disagrees: got.disagrees,
            }
        })
        .collect()
}

fn engagement(data: &RunData) -> Engagement {
    let last = data
        .states
        .iter()
        .filter(|state| state.stage == Stage::Round)
        .map(|state| state.round)
        .max()
        .unwrap_or(0);
    let (mut all_active, mut all_participants) = (0, 0);
    let rounds = (1..=last)
        .map(|round| {
            let mut activity = RoundActivity {
                round,
                active: 0,
                participants: 0,
                participation: None,
                posts: 0,
                replies: 0,
                agrees: 0,
                disagrees: 0,
            };
            for state in data
                .states
                .iter()
                .filter(|state| state.stage == Stage::Round && state.round == round)
            {
                activity.active += u32::from(state.action != Action::Idle);
                activity.participants += u32::from(state.action.is_participation());
                match state.action {
                    Action::Post => activity.posts += 1,
                    Action::Reply => activity.replies += 1,
                    Action::Agree => activity.agrees += 1,
                    Action::Disagree => activity.disagrees += 1,
                    Action::Pass | Action::Idle | Action::Failed => {}
                }
            }
            all_active += activity.active;
            all_participants += activity.participants;
            activity.participation =
                (activity.active > 0).then(|| ratio(activity.participants, activity.active));
            activity
        })
        .collect();
    let kind = |kind| count(data.posts.iter().filter(|post| post.kind == kind).count());
    Engagement {
        posts: kind(PostKind::Post),
        replies: kind(PostKind::Reply),
        reactions: count(data.reactions.len()),
        participation: (all_active > 0).then(|| ratio(all_participants, all_active)),
        rounds,
    }
}

fn ratio(part: u32, whole: u32) -> f64 {
    if whole == 0 {
        0.0
    } else {
        round_to(f64::from(part) / f64::from(whole), 4)
    }
}

/// Share of people whose answer failed in the poll that gives the result: the final poll,
/// or the first answers without a discussion. `None` when that poll was not taken.
fn failed_poll_rate(data: &RunData) -> Option<f64> {
    let (stage, phase) = if data.config.rounds > 0 {
        (Stage::Final, Phase::Final)
    } else {
        (Stage::Baseline, Phase::Baseline)
    };
    let answered = data.states.iter().filter(|s| s.stage == stage).count();
    let failed = data
        .issues
        .iter()
        .filter(|issue| issue.phase == phase && issue.agent_id.is_some())
        .count();
    (answered + failed > 0).then(|| ratio(count(failed), count(answered + failed)))
}

/// How much was asked, to weigh what went wrong.
struct Asked {
    /// Answers that came back.
    replies: usize,
    /// Closed questions in the private polls: position, mood, emotion, confidence and
    /// outcomes. Rounds would hide what the polls lack, the more the longer a run is.
    points: usize,
    /// Those that stayed open.
    unclear: usize,
    /// People who answered the final poll.
    polled: usize,
    /// Whether the setup has a discussion.
    discussion: bool,
}

impl Asked {
    fn count(data: &RunData) -> Self {
        let outcomes = data
            .config
            .outcomes
            .iter()
            .filter(|outcome| outcome.kind != OutcomeKind::Open)
            .count();
        let mut asked = Self {
            replies: 0,
            points: 0,
            unclear: 0,
            polled: 0,
            discussion: data.config.rounds > 0,
        };
        for state in &data.states {
            if matches!(state.action, Action::Idle | Action::Failed) {
                continue;
            }
            asked.replies += 1;
            if state.stage != Stage::Round {
                asked.points += 4 + outcomes;
                asked.unclear += state.unclear.len();
            }
            asked.polled += usize::from(state.stage == Stage::Final);
        }
        asked
    }
}

/// Whether a warning means that the whole result should not be used.
fn unusable(kind: WarningKind) -> bool {
    matches!(kind, WarningKind::CopiedExample | WarningKind::LowCoverage)
}

/// Warnings for each question whose reading the people without a clear answer could change.
fn missing_answers(results: &Results) -> Vec<Warning> {
    let warning = |message: String, id: Option<&String>| Warning {
        kind: WarningKind::MissingAnswers,
        message,
        outcome_id: id.cloned(),
        unusable: false,
    };
    let some = |responses: &Responses, question: &str, left_out: &str| {
        let who = match (responses.missing(), responses.not_reached) {
            (0, late) => format!(
                "The run ended before {late} of {} people gave an answer {question}",
                responses.people()
            ),
            (missing, 0) => format!(
                "{missing} of {} people gave no clear answer {question}",
                responses.asked
            ),
            (missing, late) => format!(
                "{missing} of {} people gave no clear answer {question} The run ended before it asked {late} more.",
                responses.asked
            ),
        };
        format!("{who} They are left out of the {left_out}.")
    };
    const SHARES: &str = "shares, so the real split may differ";
    const MEAN: &str = "mean, so the real one may differ";
    let support = &results.support;
    let mut found = Vec::new();
    if support.responses.in_doubt {
        // Without a single clear answer there is no share, split or mean to speak of.
        let message = if support.responses.clear == 0 {
            "Nobody gave a clear answer on whether they support the statement, so there is no result for it.".to_owned()
        } else {
            let question = "on whether they support the statement.";
            some(&support.responses, question, SHARES)
        };
        found.push(warning(message, None));
    }
    for decision in &results.decisions {
        let (id, prompt, responses, left_out) = match decision {
            Decision::Choice {
                outcome_id,
                prompt,
                responses,
                ..
            } => (outcome_id, prompt, responses, SHARES),
            Decision::Scale {
                outcome_id,
                prompt,
                responses,
                ..
            } => (outcome_id, prompt, responses, MEAN),
            Decision::Open {
                outcome_id,
                prompt,
                responses,
                ..
            } => (outcome_id, prompt, responses, SHARES),
        };
        if let Some(responses) = responses
            && responses.in_doubt
        {
            let prompt = quoted_last(&clip(prompt, 80));
            let message = if responses.clear == 0 {
                format!(
                    "Nobody gave a clear answer to this question, so it has no result: {prompt}"
                )
            } else {
                some(responses, &format!("to {prompt}"), left_out)
            };
            found.push(warning(message, Some(id)));
        }
    }
    found.extend(missing_moods(results));
    found
}

/// One warning for how people feel, their emotion and their confidence.
fn missing_moods(results: &Results) -> Option<Warning> {
    let asked = [
        ("mood", Some(results.sentiment.responses)),
        ("emotion", Some(results.sentiment.emotion_responses)),
        ("confidence", results.reliability.confidence_responses),
    ];
    let doubted: Vec<(&str, Responses)> = (asked.into_iter())
        .filter_map(|(name, responses)| Some((name, responses?)))
        .filter(|(_, responses)| responses.in_doubt)
        .collect();
    let names: Vec<&str> = doubted.iter().map(|(name, _)| *name).collect();
    let (last, others) = names.split_last()?;
    let names = match others {
        [] => (*last).to_owned(),
        others => format!("{} or {last}", others.join(", ")),
    };
    let most = doubted.iter().map(|(_, responses)| responses);
    let most = most.max_by_key(|responses| responses.left_out())?;
    let message = if doubted.iter().all(|(_, responses)| responses.clear == 0) {
        format!("Nobody gave a clear answer on their {names}, so there are no numbers for it.")
    } else {
        let up_to = if others.is_empty() { "" } else { "Up to " };
        format!(
            "{up_to}{} of {} people gave no clear answer on their {names}. They are left out of those numbers.",
            most.left_out(),
            most.people()
        )
    };
    Some(Warning {
        kind: WarningKind::MissingMood,
        message,
        outcome_id: None,
        unusable: false,
    })
}

/// Warnings for posts and answers that the shares of themes and groups leave out.
fn unsorted_text(results: &Results) -> Vec<Warning> {
    let warning = |message: String, id: Option<&String>| Warning {
        kind: WarningKind::UnsortedText,
        message,
        outcome_id: id.cloned(),
        unusable: false,
    };
    let mut found = Vec::new();
    let unsorted = results.themes.unsorted_posts;
    if unsorted > 0 {
        let total = results.engagement.posts + results.engagement.replies;
        found.push(warning(
            format!(
                "{unsorted} of {total} posts could not be sorted into themes. The shares of the themes leave them out."
            ),
            None,
        ));
    }
    for decision in &results.decisions {
        if let Decision::Open {
            outcome_id,
            prompt,
            answered,
            unsorted: unsorted @ 1..,
            ..
        } = decision
        {
            let prompt = quoted_last(&clip(prompt, 80));
            let message = if unsorted == answered {
                format!("The answers to this question could not be sorted into groups: {prompt}")
            } else {
                format!(
                    "{unsorted} of {answered} answers could not be sorted into groups. The shares of the groups leave them out. The question is {prompt}"
                )
            };
            found.push(warning(message, Some(outcome_id)));
        }
    }
    found
}

fn finish_reliability(results: &mut Results, asked: &Asked) {
    let missing = missing_answers(results);
    let unsorted = unsorted_text(results);
    let first_in_doubt = results.support.baseline_responses.in_doubt;
    let mut warnings = Vec::new();
    let mut warn = |kind, message: String| {
        warnings.push(Warning {
            kind,
            message,
            outcome_id: None,
            unusable: unusable(kind),
        });
    };
    let r = &mut results.reliability;
    r.coverage = ratio(r.answered, r.planned).min(1.0);
    // Runs from before steps were counted have only the replies to go by.
    let tried = match r.usage.steps {
        0 => r.usage.calls + r.usage.failed_calls,
        steps => steps,
    };
    r.failed_call_rate = ratio(r.usage.failed_calls, tried);

    let over = matches!(
        results.status,
        SimulationStatus::Failed | SimulationStatus::Cancelled
    );
    if over && results.final_source != FinalSource::Poll {
        const LAST_VIEWS: &str = "so these are the last views collected. Questions that only the final poll asks have no final result.";
        let message = if asked.polled > 0 {
            format!("Too few people answered the final poll, {LAST_VIEWS}")
        } else if asked.discussion {
            format!("The run ended without a final poll, {LAST_VIEWS}")
        } else {
            "The run ended early. These numbers stand only for the people who answered.".to_owned()
        };
        warn(WarningKind::Incomplete, message);
    }
    // Two answers can match the example by chance.
    if r.copied_examples >= 2 && r.copied_examples as usize * 10 >= asked.replies {
        warn(
            WarningKind::CopiedExample,
            format!(
                "{} of {} answers copy the example from the prompt. Do not use this result. Try a larger model.",
                r.copied_examples, asked.replies
            ),
        );
    }
    if results.status != SimulationStatus::Running && r.coverage < 0.8 {
        warn(
            WarningKind::LowCoverage,
            match r.answered {
                0 => format!(
                    "None of the {} people gave a clear answer, so there are no final numbers.",
                    r.planned
                ),
                _ => format!(
                    "Only {} of {} people are behind the final numbers. Do not use this result.",
                    r.answered, r.planned
                ),
            },
        );
    }
    if asked.unclear * 20 > asked.points {
        warn(
            WarningKind::UnclearAnswers,
            if asked.unclear >= asked.points {
                format!(
                    "None of the {} questions in the polls got a clear answer, even when asked twice, so there are no numbers for them.",
                    asked.points
                )
            } else {
                format!(
                    "{} of {} questions in the polls got no clear answer, even when asked twice. They are left out of the numbers.",
                    asked.unclear, asked.points
                )
            },
        );
    }
    let failed_in_poll = r.failed_poll_rate.unwrap_or_default();
    if r.failed_call_rate > 0.1 || failed_in_poll > 0.1 {
        let poll = if failed_in_poll == 0.0 {
            String::new()
        } else {
            let poll = if asked.discussion {
                "final poll"
            } else {
                "first answers"
            };
            format!(", and {:.0}% in the {poll}", failed_in_poll * 100.0)
        };
        warn(
            WarningKind::FailedCalls,
            format!(
                "{:.0}% of steps got no usable reply from the model{poll}. A larger model or fewer requests at once may help.",
                r.failed_call_rate * 100.0
            ),
        );
    }
    let nearly_same = r.baseline_spread.is_some_and(|spread| spread < 0.15);
    if nearly_same && results.support.baseline_responses.clear >= 2 && !first_in_doubt {
        warn(
            WarningKind::LowSpread,
            "First answers were nearly the same. The model may be writing one opinion for everyone."
                .to_owned(),
        );
    }
    for decision in &results.decisions {
        if let Decision::Choice {
            prompt,
            options,
            responses,
            ..
        } = decision
            && !responses.is_some_and(|responses| responses.in_doubt)
            && let Some(top) = options
                .iter()
                .find(|o| o.latest.is_some_and(|s| s.total >= 2 && s.share >= 0.95))
        {
            warn(
                WarningKind::NearUnanimous,
                format!(
                    "Nearly everyone answered “{}” to {} Real groups rarely agree this much.",
                    clip(&top.option, 60),
                    quoted_last(&clip(prompt, 80))
                ),
            );
        }
    }
    if r.repeated_posts > 0.2 {
        warn(
            WarningKind::RepetitivePosts,
            format!(
                "{:.0}% of posts nearly repeat an earlier one.",
                r.repeated_posts * 100.0
            ),
        );
    }
    if results
        .minds_changed
        .as_ref()
        .is_some_and(|minds| minds.detectable == Some(false) && minds.changed.count > 0)
    {
        warn(
            WarningKind::WithinNoise,
            "The change in views cannot be told apart from the model varying its answers."
                .to_owned(),
        );
    }
    if results.status == SimulationStatus::Completed {
        let mut missing = Vec::new();
        if results.themes.items.is_empty() {
            missing.push("themes");
        }
        if results.report.is_none() {
            missing.push("the written report");
        }
        if !missing.is_empty() {
            warn(
                WarningKind::MissingAnalysis,
                format!(
                    "The model could not produce {}. The numbers are not affected.",
                    missing.join(" or ")
                ),
            );
        }
    }
    // After what makes the whole result doubtful, before the rest.
    let at = warnings
        .iter()
        .take_while(|warning| warning.kind == WarningKind::Incomplete || warning.unusable)
        .count();
    warnings.splice(at..at, missing);
    warnings.extend(unsorted);
    results.reliability.warnings = warnings;
}

#[cfg(test)]
mod tests;
