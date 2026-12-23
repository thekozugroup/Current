//! The answers to the outcomes: choices, scales and open questions.

use std::cmp::Reverse;

use super::{
    change::{beyond_noise, change},
    doubt::{judged, lead},
    index::{Index, View, moment_of},
    segments::in_segment,
    stats::{count, mean, median, share, stdev},
    types::{
        AnswerGroup, Bin, Decision, FinalSource, OptionResult, Quote, Responses, SegmentAnswer,
    },
};
use crate::{
    model::{AgentState, Answer, OpenAnswer, Outcome, OutcomeKind, Stage},
    util::round_to,
};

/// Decimals of the answers and means on a scale. A whole step is little on a wide scale and
/// everything on one from 0 to 1.
pub(crate) fn decimals(min: f64, max: f64) -> u32 {
    if max - min <= 2.0 { 2 } else { 1 }
}

/// Rounds a value on a scale with that many decimals.
pub(crate) fn to_decimals(value: f64, decimals: u32) -> f64 {
    round_to(value, i32::try_from(decimals).unwrap_or(4))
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
pub(super) fn tally(views: &[View<'_>], outcome: &Outcome) -> Vec<usize> {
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
pub(super) fn leader(counts: &[usize]) -> Option<usize> {
    let most = *counts.iter().max().filter(|most| **most > 0)?;
    let mut leaders = counts.iter().enumerate().filter(|(_, c)| **c == most);
    match (leaders.next(), leaders.next()) {
        (Some((index, _)), None) => Some(index),
        _ => None,
    }
}

/// Counts the answers to one outcome.
pub(super) fn decision(
    index: &Index<'_>,
    outcome: &Outcome,
    views: &[View<'_>],
    first: &[View<'_>],
    source: FinalSource,
) -> Decision {
    let question = Question {
        index,
        outcome,
        views,
        first,
        source,
    };
    match outcome.kind {
        OutcomeKind::Choice => question.choice(),
        OutcomeKind::Scale => question.scale(),
        OutcomeKind::Open => question.open(),
    }
}

/// One outcome with the answers it got.
struct Question<'a> {
    index: &'a Index<'a>,
    outcome: &'a Outcome,
    /// Views of the poll that gives the result, or none without one.
    views: &'a [View<'a>],
    /// Views before the discussion.
    first: &'a [View<'a>],
    source: FinalSource,
}

impl Question<'_> {
    fn discussed(&self) -> bool {
        self.source != FinalSource::Baseline
    }

    /// What came back in the poll that gives the result.
    fn last(
        &self,
        segment: Option<&str>,
        clear: &dyn Fn(&AgentState) -> bool,
    ) -> Option<Responses> {
        let (stage, _) = moment_of(self.source);
        (self.index.measured(self.source))
            .then(|| self.index.polled(stage, segment, clear))
            .flatten()
    }

    /// What came back in the poll before the discussion.
    fn baseline(&self, clear: &dyn Fn(&AgentState) -> bool) -> Option<Responses> {
        self.index.polled(Stage::Baseline, None, clear)
    }

    /// The answers of each segment, as `read` counts them.
    fn segments(
        &self,
        clear: &dyn Fn(&AgentState) -> bool,
        read: impl Fn(&[View<'_>]) -> SegmentCounts,
    ) -> Vec<SegmentAnswer> {
        (self.index.data.config.population.segments.iter())
            .map(|segment| {
                let found = read(&in_segment(self.views, &segment.id));
                SegmentAnswer {
                    segment_id: segment.id.clone(),
                    segment_name: segment.name.clone(),
                    responses: (self.last(Some(&segment.id), clear))
                        .map(|responses| judged(responses, lead(&found.counts))),
                    total: count(found.total),
                    counts: found.counts.into_iter().map(count).collect(),
                    mean: found.mean,
                }
            })
            .collect()
    }

    fn choice(&self) -> Decision {
        let outcome = self.outcome;
        let clear = |state: &AgentState| chosen(state, outcome).is_some();
        let (now, before) = (tally(self.views, outcome), tally(self.first, outcome));
        let responses = self.last(None, &clear).map(|r| judged(r, lead(&now)));
        let baseline_responses = self.baseline(&clear).map(|r| judged(r, lead(&before)));
        let in_doubt = any_in_doubt([responses, baseline_responses]);
        Decision::Choice {
            outcome_id: outcome.id.clone(),
            prompt: outcome.prompt.clone(),
            options: self.options(&now, &before, in_doubt),
            top: leader(&now).and_then(|i| outcome.options.get(i).cloned()),
            segments: self.segments(&clear, |views| {
                let counts = tally(views, outcome);
                SegmentCounts {
                    total: counts.iter().sum(),
                    counts,
                    mean: None,
                }
            }),
            responses,
            baseline_responses,
        }
    }

    /// Each option with its shares now and before the discussion.
    fn options(&self, now: &[usize], before: &[usize], in_doubt: bool) -> Vec<OptionResult> {
        let measured = self.index.measured(self.source);
        let (total, first_total) = (now.iter().sum(), before.iter().sum());
        (self.outcome.options.iter())
            .zip(now.iter().zip(before))
            .map(|(option, (now, before))| {
                let latest = measured.then(|| share(*now, total));
                let baseline = share(*before, first_total);
                let change = latest
                    .filter(|_| self.discussed())
                    .and_then(|latest| change(&latest, &baseline));
                let chose = |state: &AgentState| {
                    let same = chosen(state, self.outcome)? == option;
                    Some(f64::from(u8::from(same)))
                };
                OptionResult {
                    option: option.clone(),
                    latest,
                    baseline,
                    change,
                    change_beyond_noise: beyond_noise(
                        self.index, self.views, change, in_doubt, chose,
                    ),
                }
            })
            .collect()
    }

    fn scale(&self) -> Decision {
        let outcome = self.outcome;
        let (min, max) = outcome.range();
        let decimals = decimals(min, max);
        let shown = |value: f64| to_decimals(value, decimals);
        let exact = |values: &[f64]| mean(values.iter().copied());
        let values = |views: &[View<'_>]| -> Vec<f64> {
            (views.iter())
                .filter_map(|view| rated(view.state, outcome))
                .collect()
        };
        let clear = |state: &AgentState| rated(state, outcome).is_some();
        let (now, before) = (values(self.views), values(self.first));
        let responses = self.last(None, &clear).map(|r| judged(r, None));
        let baseline_responses = self.baseline(&clear).map(|r| judged(r, None));
        let in_doubt = any_in_doubt([responses, baseline_responses]);
        let change = match (exact(&now), exact(&before)) {
            (Some(now), Some(before)) if self.discussed() => Some(shown(now - before)),
            _ => None,
        };
        let place = |state: &AgentState| {
            (max > min).then_some((rated(state, outcome)? - min) / (max - min))
        };
        Decision::Scale {
            outcome_id: outcome.id.clone(),
            prompt: outcome.prompt.clone(),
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
            change_beyond_noise: beyond_noise(self.index, self.views, change, in_doubt, place),
            distribution: histogram(&now, min, max),
            segments: self.segments(&clear, |views| {
                let values = values(views);
                SegmentCounts {
                    total: values.len(),
                    counts: Vec::new(),
                    mean: exact(&values).map(shown),
                }
            }),
            responses,
            baseline_responses,
        }
    }

    fn open(&self) -> Decision {
        let (data, outcome) = (self.index.data, self.outcome);
        let answers = || (data.open_answers.iter()).filter(|a| a.outcome_id == outcome.id);
        let unsorted = answers()
            .map(|answer| (answer.outcome_id.clone(), answer.agent_id.clone()))
            .filter(|key| data.unsorted_answers.contains(key))
            .count();
        let answered = answers().count();
        let (groups, ungrouped) = self.sorted(answers());
        let groups = (groups.into_iter())
            .map(|(label, mut quotes)| {
                let share = share(quotes.len(), answered - unsorted);
                quotes.truncate(3);
                AnswerGroup {
                    label: label.to_owned(),
                    share,
                    quotes,
                }
            })
            .collect();
        // Answers to an open question are shown even when the poll that asked it failed.
        let first = data.config.rounds == 0;
        let asked = if first { Stage::Baseline } else { Stage::Final };
        let responses = (self.index)
            .polled(asked, None, |state| {
                answers().any(|answer| answer.agent_id == state.agent_id)
            })
            .map(|counts| judged(counts, None));
        Decision::Open {
            outcome_id: outcome.id.clone(),
            prompt: outcome.prompt.clone(),
            answered: count(answered),
            groups,
            ungrouped,
            unsorted: count(unsorted),
            responses,
            baseline_responses: responses.filter(|_| first),
        }
    }

    /// Answers in words by group, the largest group first, and those without a group.
    fn sorted<'a>(
        &self,
        answers: impl Iterator<Item = &'a OpenAnswer>,
    ) -> (Vec<(&'a str, Vec<Quote>)>, Vec<Quote>) {
        let mut groups: Vec<(&str, Vec<Quote>)> = Vec::new();
        let mut ungrouped = Vec::new();
        for answer in answers {
            let quote = self.quote(answer);
            match answer.group.as_deref() {
                None => ungrouped.push(quote),
                Some(label) => match groups.iter_mut().find(|(name, _)| *name == label) {
                    Some((_, quotes)) => quotes.push(quote),
                    None => groups.push((label, vec![quote])),
                },
            }
        }
        groups.sort_by_key(|(_, quotes)| Reverse(quotes.len()));
        (groups, ungrouped)
    }

    fn quote(&self, answer: &OpenAnswer) -> Quote {
        let agent = answer.agent_id.as_str();
        let state =
            (self.index.finals.get(agent).copied()).or_else(|| self.index.at(agent, u32::MAX));
        Quote {
            agent_id: answer.agent_id.clone(),
            agent_name: self.index.name(agent),
            text: answer.text.clone(),
            post_id: None,
            round: None,
            stance: state.and_then(|state| state.stance),
        }
    }
}

/// How the people of one segment answered.
struct SegmentCounts {
    /// People per option. Empty for a scale.
    counts: Vec<usize>,
    total: usize,
    mean: Option<f64>,
}

fn any_in_doubt(responses: [Option<Responses>; 2]) -> bool {
    responses.into_iter().flatten().any(|r| r.in_doubt)
}

/// One column per whole number for short whole-number scales, otherwise ten equal ones. A
/// scale with two decimals, such as 0 to 1, always gets ten.
pub(super) fn histogram(values: &[f64], min: f64, max: f64) -> Vec<Bin> {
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
