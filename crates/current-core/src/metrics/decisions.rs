//! The answers to the outcomes: choices, scales and open questions.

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
    model::{AgentState, Answer, Outcome, OutcomeKind, Stage},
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

pub(super) fn decision(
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
