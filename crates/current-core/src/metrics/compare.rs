//! Differences between two simulations.

use super::{
    stats::{Mean, newcombe},
    to_decimals,
    types::{
        Comparison, ComparisonCaveat, Decision, DecisionDelta, FactorDifference, FinalSource,
        NotCompared, NotComparedReason, OptionDelta, OptionResult, Responses, ResponsesPair,
        Results, ScaleDelta, SeedPair, Share, ShareDelta, SidePair,
    },
};
use crate::{
    model::{Factor, Outcome, Simulation, SimulationStatus},
    util::{clip, one_line, quoted_last, round_to},
};

/// Most characters of a question that the note repeats.
const PROMPT_IN_NOTE: usize = 100;

/// Compares two finished simulations: `b - a` for support and every shared choice and scale.
pub fn compare(a: (&Simulation, &Results), b: (&Simulation, &Results)) -> Comparison {
    let (factors, order) = factor_differences(&a.0.config.factors, &b.0.config.factors);
    let mut other_differences = other_differences(a.0, b.0);
    if order {
        other_differences.push("Order of factors".to_owned());
    }
    let support_responses = ResponsesPair {
        a: Some(a.1.support.responses),
        b: Some(b.1.support.responses),
    };
    let partial = [a.1, b.1].iter().any(|results| {
        results.status != SimulationStatus::Completed
            || results.final_source == FinalSource::LastRound
    });
    let unusable = SidePair {
        a: cannot_be_used(a.1),
        b: cannot_be_used(b.1),
    };
    let sides = Sides {
        partial,
        unusable: unusable.a || unusable.b,
    };
    let support = delta(
        a.1.support.latest.support,
        b.1.support.latest.support,
        sides.doubted(&support_responses),
    );
    let Questions {
        decisions,
        scales,
        not_compared,
    } = questions(a.1, b.1, sides);
    let (mine, theirs) = (a.1, b.1);
    let polled = [mine, theirs].map(|results| results.final_source == FinalSource::Poll);
    let finished = [mine, theirs].map(|results| results.status == SimulationStatus::Completed);
    let mut note = if !other_differences.is_empty() {
        "More than the factors differ, so the factors alone do not explain the difference."
    } else if factors.is_empty() {
        if polled == [true, true] && finished == [true, true] {
            if a.0.config.seed.is_some() && a.0.config.seed == b.0.config.seed {
                "The setups and seeds are the same, so any difference shows how much results vary with the same mix of people. With another seed they can vary more."
            } else {
                "The setups are the same, so any difference shows how much results vary between runs."
            }
        } else {
            "The setups are the same, but these are not the final polls of two completed runs, so the difference does not show how much results vary between runs."
        }
    } else if factors.len() > 1 {
        "Several factors differ. Change one at a time to see what each does."
    } else if mine.final_source != theirs.final_source {
        "One factor differs, but the two sides were measured at different points, so the difference cannot be put down to it."
    } else if support.a.total == 0 && support.b.total == 0 {
        "One factor differs, but no one took a clear position on either side, so support cannot be compared."
    } else if support.delta.is_none() {
        "One factor differs, but no one took a clear position on one side, so support cannot be compared."
    } else if sides.doubted(&support_responses) {
        "One factor differs, but the difference in support cannot be called clear."
    } else if support.clear {
        "One factor differs, and the difference in support is larger than chance among these people would explain."
    } else {
        "One factor differs, and the difference in support is small enough to be chance."
    }
    .to_owned();
    let unusable_note = match (unusable.a, unusable.b) {
        (false, false) => None,
        (true, true) => Some("Do not use this comparison: neither run’s result is usable."),
        (true, false) => Some("Do not use this comparison: the first run’s result is not usable."),
        (false, true) => Some("Do not use this comparison: the second run’s result is not usable."),
    };
    if let Some(text) = unusable_note {
        note.insert_str(0, &format!("{text} "));
    }
    if mine.final_source != theirs.final_source {
        note.push_str(&format!(
            " The first run’s numbers come from {}, the second run’s from {}.",
            measured(mine),
            measured(theirs)
        ));
    } else if polled != [true, true] {
        note.push_str(&format!(
            " Both runs’ numbers come from {}.",
            measured(mine)
        ));
    }
    if let Some(doubts) = doubts(&support, &support_responses, &decisions, &scales) {
        note.push_str(&doubts);
    }
    match finished {
        [true, true] => {}
        [false, false] => note.push_str(" Neither run was completed."),
        [first, _] => note.push_str(if first {
            " The second run was not completed."
        } else {
            " The first run was not completed."
        }),
    }
    let changes: Vec<&ShareDelta> = std::iter::once(&support)
        .chain(
            decisions
                .iter()
                .flat_map(|d| d.options.iter().map(|o| &o.change)),
        )
        .collect();
    let differences = changes.iter().filter(|c| c.delta.is_some()).count()
        + scales.iter().filter(|scale| scale.delta.is_some()).count();
    let clear = changes.iter().any(|c| c.clear) || scales.iter().any(|scale| scale.clear);
    let chance_note = clear.then(|| chance_note(differences));
    if let Some(text) = &chance_note {
        note.push_str(&format!(" {text}"));
    }
    Comparison {
        a: a.0.id.clone(),
        b: b.0.id.clone(),
        factors,
        other_differences,
        seeds: SeedPair {
            a: a.0.config.seed,
            b: b.0.config.seed,
        },
        support,
        caveat: caveat(&support_responses, partial),
        support_responses,
        decisions,
        scales,
        not_compared,
        unusable,
        differences: super::count(differences),
        chance_note,
        note,
    }
}

/// What a clear difference leaves open.
fn chance_note(differences: usize) -> String {
    let mut text = "A clear difference is beyond chance among the people in these two runs. Whole runs vary too, so run each setup again to check.".to_owned();
    if differences > 1 {
        text.push_str(&format!(
            " Of the {differences} differences here, about 1 in 20 can look clear by chance."
        ));
    }
    text
}

fn cannot_be_used(results: &Results) -> bool {
    let warnings = &results.reliability.warnings;
    warnings.iter().any(|warning| warning.unusable)
}

/// What holds for every difference between two runs.
#[derive(Clone, Copy)]
struct Sides {
    /// A run stopped early, or has no final poll.
    partial: bool,
    /// The result of a run should not be used at all.
    unusable: bool,
}

impl Sides {
    /// Whether no difference in this question can be called clear.
    fn doubted(self, responses: &ResponsesPair) -> bool {
        self.unusable || in_doubt(responses)
    }
}

#[derive(Default)]
struct Questions {
    decisions: Vec<DecisionDelta>,
    scales: Vec<ScaleDelta>,
    not_compared: Vec<NotCompared>,
}

/// Every question of both runs: either compared, or named with the reason why not.
fn questions(a: &Results, b: &Results, sides: Sides) -> Questions {
    let mut found = Questions::default();
    // Each question has one partner, also when a question is asked twice.
    let mut left: Vec<&Decision> = b.decisions.iter().collect();
    for mine in &a.decisions {
        let asked = prompt(mine);
        let partner = |alike: bool| {
            left.iter()
                .position(|other| same(prompt(other), asked) && (!alike || same_kind(mine, other)))
        };
        let other = partner(true)
            .or_else(|| partner(false))
            .map(|at| left.remove(at));
        let mut leave_out = |reason| found.not_compared.push(not_compared(asked, reason));
        match (mine, other) {
            (_, None) => leave_out(NotComparedReason::OnlyInFirst),
            (Decision::Open { .. }, Some(Decision::Open { .. })) => {
                leave_out(NotComparedReason::Open);
            }
            (
                Decision::Choice {
                    options, responses, ..
                },
                Some(Decision::Choice {
                    options: others,
                    responses: their_responses,
                    ..
                }),
            ) => {
                if responses.is_none() || their_responses.is_none() {
                    leave_out(NotComparedReason::NoFinalPoll);
                    continue;
                }
                let responses = ResponsesPair {
                    a: *responses,
                    b: *their_responses,
                };
                let shared = shared_options(options, others, sides.doubted(&responses));
                if shared.len() < options.len().max(others.len()) {
                    leave_out(NotComparedReason::DifferentOptions);
                }
                if !shared.is_empty() {
                    found.decisions.push(DecisionDelta {
                        prompt: asked.to_owned(),
                        options: shared,
                        caveat: caveat(&responses, sides.partial),
                        responses,
                    });
                }
            }
            (Decision::Scale { .. }, Some(theirs @ Decision::Scale { .. })) => {
                let (Some(mine), Some(theirs)) = (Scale::of(mine), Scale::of(theirs)) else {
                    continue;
                };
                if (mine.min, mine.max) != (theirs.min, theirs.max) {
                    leave_out(NotComparedReason::DifferentScale);
                } else if mine.responses.is_some() && theirs.responses.is_some() {
                    found.scales.push(scale_delta(asked, &mine, &theirs, sides));
                } else {
                    leave_out(NotComparedReason::NoFinalPoll);
                }
            }
            _ => leave_out(NotComparedReason::DifferentKind),
        }
    }
    let rest = left.into_iter();
    found
        .not_compared
        .extend(rest.map(|other| not_compared(prompt(other), NotComparedReason::OnlyInSecond)));
    found
}

fn prompt(decision: &Decision) -> &str {
    match decision {
        Decision::Choice { prompt, .. }
        | Decision::Scale { prompt, .. }
        | Decision::Open { prompt, .. } => prompt,
    }
}

fn same_kind(a: &Decision, b: &Decision) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

fn not_compared(prompt: &str, reason: NotComparedReason) -> NotCompared {
    let why = match reason {
        NotComparedReason::Open => "Answers in free text are not compared",
        NotComparedReason::OnlyInFirst => "Only the first run asks this question",
        NotComparedReason::OnlyInSecond => "Only the second run asks this question",
        NotComparedReason::DifferentKind => {
            "The two runs ask for different kinds of answers to this question"
        }
        NotComparedReason::DifferentScale => "The two runs use different scales for this question",
        NotComparedReason::DifferentOptions => "Only one run offers some options of this question",
        NotComparedReason::NoFinalPoll => {
            "A run without a final poll has no final answers to this question"
        }
    };
    let asked = quoted_last(&clip(&one_line(prompt), PROMPT_IN_NOTE));
    NotCompared {
        prompt: prompt.to_owned(),
        reason,
        message: format!("{why}: {asked}"),
    }
}

fn shared_options(
    mine: &[OptionResult],
    theirs: &[OptionResult],
    doubted: bool,
) -> Vec<OptionDelta> {
    mine.iter()
        .filter_map(|mine| {
            let other = theirs.iter().find(|o| same(&o.option, &mine.option))?;
            Some(OptionDelta {
                option: mine.option.clone(),
                change: delta(mine.latest?, other.latest?, doubted),
            })
        })
        .collect()
}

/// The final answers to a scale.
struct Scale {
    min: f64,
    max: f64,
    decimals: u32,
    shown: Option<f64>,
    exact: Option<f64>,
    spread: f64,
    answered: u32,
    responses: Option<Responses>,
}

impl Scale {
    fn of(decision: &Decision) -> Option<Self> {
        let Decision::Scale {
            min,
            max,
            decimals,
            mean,
            exact_mean,
            spread,
            answered,
            responses,
            ..
        } = decision
        else {
            return None;
        };
        Some(Self {
            min: *min,
            max: *max,
            decimals: *decimals,
            shown: *mean,
            exact: *exact_mean,
            spread: spread.unwrap_or_default(),
            answered: *answered,
            responses: *responses,
        })
    }

    /// The mean as a part of the scale, from 0 to 1.
    fn part(&self) -> Option<Mean> {
        let range = self.max - self.min;
        (range > 0.0).then_some(Mean {
            mean: (self.exact? - self.min) / range,
            variance: (self.spread / range).powi(2),
            n: f64::from(self.answered),
        })
    }
}

fn scale_delta(prompt: &str, a: &Scale, b: &Scale, sides: Sides) -> ScaleDelta {
    let responses = ResponsesPair {
        a: a.responses,
        b: b.responses,
    };
    let range = a.max - a.min;
    let interval = a.part().zip(b.part()).map(|(a, b)| b.minus(&a));
    let delta = a
        .exact
        .zip(b.exact)
        .map(|(first, second)| to_decimals(second - first, a.decimals));
    let end = |part: f64| to_decimals(part * range, a.decimals + 1);
    ScaleDelta {
        prompt: prompt.to_owned(),
        min: a.min,
        max: a.max,
        decimals: a.decimals,
        a: a.shown,
        b: b.shown,
        delta,
        low: interval.map(|(low, _)| end(low)),
        high: interval.map(|(_, high)| end(high)),
        clear: !sides.doubted(&responses)
            && delta.is_some_and(|delta| delta != 0.0)
            && interval.is_some_and(|(low, high)| low > 0.0 || high < 0.0),
        caveat: caveat(&responses, sides.partial),
        responses,
    }
}

/// What the final numbers of a run are.
fn measured(results: &Results) -> &'static str {
    match results.final_source {
        FinalSource::Poll => "its final poll",
        FinalSource::LastRound => "the last round of discussion",
        FinalSource::Baseline => "the first answers",
    }
}

/// Whether two texts are the same to a reader. Capitals count: the model sees them.
fn same(a: &str, b: &str) -> bool {
    one_line(a) == one_line(b)
}

/// Whether people without a clear answer could change a side.
fn in_doubt(responses: &ResponsesPair) -> bool {
    let sides = [responses.a, responses.b];
    sides.into_iter().flatten().any(|side| side.in_doubt)
}

/// A sentence for every difference that the people without a clear answer could explain.
fn doubts(
    support: &ShareDelta,
    support_responses: &ResponsesPair,
    decisions: &[DecisionDelta],
    scales: &[ScaleDelta],
) -> Option<String> {
    let choices = decisions.iter().map(|decision| {
        let known = decision.options.iter().any(|o| o.change.delta.is_some());
        (known, &decision.responses, &decision.prompt)
    });
    let scales = scales
        .iter()
        .map(|scale| (scale.delta.is_some(), &scale.responses, &scale.prompt));
    // Joined by "and" alone, because no comma may follow a quoted question.
    let mut prompts: Vec<String> = choices
        .chain(scales)
        .filter(|(known, responses, _)| *known && in_doubt(responses))
        .map(|(.., prompt)| clip(&one_line(prompt), PROMPT_IN_NOTE))
        .collect();
    let answers = prompts.pop().map(|last| {
        let others: String = (prompts.iter())
            .map(|prompt| format!("“{prompt}” and "))
            .collect();
        format!("in the answers to {others}{}", quoted_last(&last))
    });
    let place = match (
        support.delta.is_some() && in_doubt(support_responses),
        answers,
    ) {
        (true, Some(answers)) => format!("in support and {answers}"),
        (true, None) => "in support.".to_owned(),
        (false, Some(answers)) => answers,
        (false, None) => return None,
    };
    Some(format!(
        " People without a clear answer could explain the difference {place}"
    ))
}

fn caveat(responses: &ResponsesPair, partial: bool) -> Option<ComparisonCaveat> {
    if in_doubt(responses) {
        Some(ComparisonCaveat::MissingAnswers)
    } else {
        partial.then_some(ComparisonCaveat::PartialRun)
    }
}

/// `b - a` with its interval. A side without anyone behind it gives no difference, and one in
/// doubt no clear one.
fn delta(a: Share, b: Share, doubted: bool) -> ShareDelta {
    let pair = |share: Share| (f64::from(share.count), f64::from(share.total));
    let exact = |share: Share| f64::from(share.count) / f64::from(share.total);
    let known = (a.total > 0 && b.total > 0).then(|| {
        let (low, high) = newcombe(pair(b), pair(a));
        (exact(b) - exact(a), low, high)
    });
    ShareDelta {
        a,
        b,
        delta: known.map(|(delta, ..)| round_to(delta, 4)),
        low: known.map(|(_, low, _)| round_to(low, 4)),
        high: known.map(|(.., high)| round_to(high, 4)),
        clear: !doubted && known.is_some_and(|(_, low, high)| low > 0.0 || high < 0.0),
    }
}

/// Factors that differ, and whether the same factors come in another order.
fn factor_differences(mine: &[Factor], theirs: &[Factor]) -> (Vec<FactorDifference>, bool) {
    let note = |factor: &Factor| one_line(factor.note.as_deref().unwrap_or_default());
    let full = |factor: &Factor| match note(factor) {
        note if note.is_empty() => factor.value.clone(),
        note => format!("{} ({note})", factor.value),
    };
    let mut left: Vec<(usize, &Factor)> = theirs.iter().enumerate().collect();
    let mut differences = Vec::new();
    let mut order = Vec::new();
    for factor in mine {
        // Each factor has one partner, also when a name is used twice.
        let Some(at) = left
            .iter()
            .position(|(_, other)| same(&other.name, &factor.name))
        else {
            differences.push(FactorDifference {
                name: factor.name.clone(),
                a: Some(factor.value.clone()),
                b: None,
            });
            continue;
        };
        let (position, other) = left.remove(at);
        order.push(position);
        let notes = note(factor) != note(other);
        if notes || !same(&factor.value, &other.value) {
            let show = |factor: &Factor| {
                if notes {
                    full(factor)
                } else {
                    factor.value.clone()
                }
            };
            differences.push(FactorDifference {
                name: factor.name.clone(),
                a: Some(show(factor)),
                b: Some(show(other)),
            });
        }
    }
    differences.extend(left.into_iter().map(|(_, factor)| FactorDifference {
        name: factor.name.clone(),
        a: None,
        b: Some(factor.value.clone()),
    }));
    (differences, !order.is_sorted())
}

/// Everything in the setup that shapes a result, except factors and seed.
fn other_differences(a: &Simulation, b: &Simulation) -> Vec<String> {
    let (x, y) = (&a.config, &b.config);
    let segments = |s: &Simulation| -> Vec<(String, String, f64)> {
        s.config
            .population
            .segments
            .iter()
            .map(|s| (one_line(&s.name), one_line(&s.description), s.share))
            .collect()
    };
    let events = |s: &Simulation| -> Vec<(u32, String)> {
        let mut events: Vec<_> = s
            .config
            .events
            .iter()
            .map(|e| (e.round, one_line(&e.content)))
            .collect();
        // Only the order within a round matters.
        events.sort_by_key(|event| event.0);
        events
    };
    let outcomes = |s: &Simulation| -> Vec<_> { s.config.outcomes.iter().map(asked).collect() };
    // The statement and model the run used, or the ones it was set up with.
    let statement = |s: &Simulation| {
        one_line(if s.proposition.is_empty() {
            &s.config.proposition
        } else {
            &s.proposition
        })
    };
    let model = |s: &Simulation| s.model.clone().unwrap_or_else(|| s.config.model.clone());
    [
        ("Question", same(&x.question, &y.question)),
        ("Statement", statement(a) == statement(b)),
        ("Background", same(&x.context, &y.context)),
        ("Number of people", x.population.size == y.population.size),
        ("Segments", segments(a) == segments(b)),
        ("Outcomes", outcomes(a) == outcomes(b)),
        ("Events", events(a) == events(b)),
        ("Rounds", x.rounds == y.rounds),
        (
            "People active in each round",
            x.active_share == y.active_share,
        ),
        ("Temperature", x.temperature == y.temperature),
        (
            "First answers asked twice",
            x.stability_check == y.stability_check,
        ),
        (
            "Endpoint",
            x.provider_id == y.provider_id && a.provider_name == b.provider_name,
        ),
        ("Model", model(a) == model(b)),
    ]
    .into_iter()
    .filter(|(_, equal)| !equal)
    .map(|(name, _)| name.to_owned())
    .collect()
}

/// What an outcome asks. Ids differ between copies and do not matter.
fn asked(outcome: &Outcome) -> Outcome {
    let label = |label: &Option<String>| {
        label
            .as_deref()
            .map(one_line)
            .filter(|label| !label.is_empty())
    };
    let (min, max) = outcome.range();
    let scale = outcome.kind == crate::model::OutcomeKind::Scale;
    Outcome {
        id: String::new(),
        kind: outcome.kind,
        prompt: one_line(&outcome.prompt),
        options: outcome.options.iter().map(|o| one_line(o)).collect(),
        scale_min: scale.then_some(min),
        scale_max: scale.then_some(max),
        min_label: label(&outcome.min_label),
        max_label: label(&outcome.max_label),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        metrics::{Responses, stats::share},
        model::{Event, OutcomeKind, Segment, test_simulation},
    };

    #[test]
    fn interval_uses_both_samples() {
        let change = delta(share(12, 24), share(18, 24), false);
        assert_eq!(
            (change.delta, change.low, change.high),
            (Some(0.25), Some(-0.0222), Some(0.4767))
        );
        assert!(!change.clear);
        // Nothing can differ from no answers.
        for (a, b) in [((0, 0), (5, 5)), ((5, 5), (0, 0)), ((0, 0), (0, 0))] {
            let none = delta(share(a.0, a.1), share(b.0, b.1), false);
            assert_eq!((none.delta, none.low, none.high), (None, None, None));
            assert!(!none.clear);
        }
    }

    #[test]
    fn clear_works_in_both_directions() {
        for (a, b, low, high, clear) in [
            ((48, 80), (56, 70), 0.0524, 0.3339, true),
            ((56, 70), (48, 80), -0.3339, -0.0524, true),
            ((9, 10), (3, 10), -0.8090, -0.1705, true),
            ((12, 24), (18, 24), -0.0222, 0.4767, false),
            // The simple interval has no width here and called this certain.
            ((4, 4), (2, 4), -0.85, 0.1021, false),
            ((10, 10), (10, 10), -0.2775, 0.2775, false),
        ] {
            let change = delta(share(a.0, a.1), share(b.0, b.1), false);
            let (found_low, found_high) = (change.low.unwrap(), change.high.unwrap());
            assert!((found_low - low).abs() < 2e-4, "{a:?} {b:?} {change:?}");
            assert!((found_high - high).abs() < 2e-4, "{a:?} {b:?} {change:?}");
            assert_eq!(change.clear, clear, "{a:?} {b:?}");
        }
    }

    #[test]
    fn a_side_in_doubt_makes_no_difference_clear() {
        let judged = |in_doubt| {
            Some(Responses {
                in_doubt,
                ..Responses::default()
            })
        };
        for (a, b) in [(true, false), (false, true), (true, true), (false, false)] {
            let pair = ResponsesPair {
                a: judged(a),
                b: judged(b),
            };
            let change = delta(share(0, 40), share(40, 40), in_doubt(&pair));
            assert_eq!(change.clear, !a && !b);
            // The numbers themselves stay.
            assert_eq!(change.delta, Some(1.0));
            for partial in [false, true] {
                let expected = match (a || b, partial) {
                    (true, _) => Some(ComparisonCaveat::MissingAnswers),
                    (false, true) => Some(ComparisonCaveat::PartialRun),
                    (false, false) => None,
                };
                assert_eq!(caveat(&pair, partial), expected);
            }
        }
    }

    /// When everyone answers with one end of a scale, its mean is a share.
    #[test]
    fn a_scale_has_the_interval_of_a_share_on_its_own_range() {
        let of = |count: f64| {
            let part = count / 40.0;
            Scale {
                min: 0.0,
                max: 10.0,
                decimals: 1,
                shown: None,
                exact: Some(part * 10.0),
                spread: (part * (1.0 - part)).sqrt() * 10.0,
                answered: 40,
                responses: None,
            }
        };
        let sides = Sides {
            partial: false,
            unusable: false,
        };
        let found = scale_delta("How much?", &of(20.0), &of(30.0), sides);
        let (low, high) = newcombe((30.0, 40.0), (20.0, 40.0));
        assert_eq!(found.delta, Some(2.5));
        assert_eq!(found.low, Some(round_to(low * 10.0, 2)));
        assert_eq!(found.high, Some(round_to(high * 10.0, 2)));
    }

    /// What is shown as no difference is not called a clear one, however many people agree.
    #[test]
    fn a_difference_that_rounds_to_nothing_is_not_clear() {
        let of = |mean: f64| Scale {
            min: 0.0,
            max: 10.0,
            decimals: 1,
            shown: Some(to_decimals(mean, 1)),
            exact: Some(mean),
            spread: 0.0,
            answered: 2000,
            responses: None,
        };
        let sides = Sides {
            partial: false,
            unusable: false,
        };
        let found = scale_delta("How much?", &of(5.0), &of(5.04), sides);
        assert_eq!((found.delta, found.clear), (Some(0.0), false));
        assert!(found.low > Some(0.0));
        assert!(scale_delta("How much?", &of(5.0), &of(5.4), sides).clear);
    }

    fn differences(change: impl FnOnce(&mut Simulation)) -> Vec<String> {
        let a = setup();
        let mut b = setup();
        change(&mut b);
        assert_eq!(
            factor_differences(&a.config.factors, &b.config.factors).0,
            []
        );
        other_differences(&a, &b)
    }

    fn setup() -> Simulation {
        let mut s = test_simulation();
        let c = &mut s.config;
        c.question = "Should we?".into();
        c.context = "It rains.".into();
        c.population.segments = vec![
            Segment {
                id: "s1".into(),
                name: "Old".into(),
                description: "Over 60".into(),
                share: 50.0,
            },
            Segment {
                id: "s2".into(),
                name: "Young".into(),
                description: "Under 30".into(),
                share: 50.0,
            },
        ];
        c.outcomes = vec![Outcome {
            id: "o".into(),
            prompt: "Buy?".into(),
            options: vec!["Yes".into(), "No".into()],
            ..Outcome::default()
        }];
        c.events = vec![Event {
            id: "e".into(),
            round: 1,
            content: "News".into(),
        }];
        s.proposition = "We should.".into();
        s.model = Some("m".into());
        s.provider_name = Some("P".into());
        s
    }

    #[test]
    fn every_part_of_the_setup_is_compared() {
        type Change = fn(&mut Simulation);
        let cases: [(&str, Change); 27] = [
            ("Question", |s| s.config.question = "Should they?".into()),
            ("Question", |s| s.config.question = "SHOULD we?".into()),
            ("Statement", |s| s.proposition = "We should not.".into()),
            ("Background", |s| s.config.context.clear()),
            ("Number of people", |s| s.config.population.size += 1),
            ("Segments", |s| {
                s.config.population.segments[0].name = "Older".into()
            }),
            ("Segments", |s| {
                s.config.population.segments[0].description.clear()
            }),
            ("Segments", |s| {
                s.config.population.segments[0].share = 50.004
            }),
            ("Segments", |s| s.config.population.segments.reverse()),
            ("Outcomes", |s| s.config.outcomes[0].prompt = "Rent?".into()),
            ("Outcomes", |s| {
                s.config.outcomes[0].options[1] = "Never".into()
            }),
            ("Outcomes", |s| s.config.outcomes[0].options.reverse()),
            ("Outcomes", |s| {
                s.config.outcomes[0].kind = OutcomeKind::Open
            }),
            ("Outcomes", |s| {
                s.config.outcomes[0].min_label = Some("Low".into())
            }),
            ("Outcomes", |s| s.config.outcomes.clear()),
            ("Events", |s| s.config.events[0].round = 2),
            ("Events", |s| s.config.events[0].content = "Other".into()),
            ("Events", |s| s.config.events.clear()),
            ("Rounds", |s| s.config.rounds += 1),
            ("People active in each round", |s| {
                s.config.active_share -= 0.1
            }),
            ("Temperature", |s| s.config.temperature -= 0.1),
            ("First answers asked twice", |s| {
                s.config.stability_check = !s.config.stability_check
            }),
            ("Endpoint", |s| s.config.provider_id = Some("other".into())),
            ("Endpoint", |s| s.provider_name = Some("Other".into())),
            ("Model", |s| s.model = Some("n".into())),
            ("Model", |s| s.model = None),
            ("Statement", |s| s.proposition.clear()),
        ];
        for (label, change) in cases {
            assert_eq!(differences(change), [label]);
        }
        assert!(differences(|_| {}).is_empty());
        // Ids and white space say nothing about the setup, and a seed is meant to differ.
        assert!(
            differences(|s| {
                s.id = "x".into();
                s.config.outcomes[0].id = "x".into();
                s.config.events[0].id = "x".into();
                s.config.question = " Should  we? ".into();
                s.config.seed = Some(9);
            })
            .is_empty()
        );
    }

    #[test]
    fn factors_are_paired_and_notes_count() {
        let factor = |name: &str, value: &str, note: Option<&str>| Factor {
            id: String::new(),
            name: name.into(),
            value: value.into(),
            note: note.map(str::to_owned),
        };
        let show = |a: &[Factor], b: &[Factor]| -> (Vec<String>, bool) {
            let (found, order) = factor_differences(a, b);
            let text = |value: Option<String>| value.unwrap_or_else(|| "-".into());
            let lines = found
                .into_iter()
                .map(|d| format!("{}: {} > {}", d.name, text(d.a), text(d.b)))
                .collect();
            (lines, order)
        };
        let price = factor("Price", "$4", None);
        let (lines, _) = show(
            std::slice::from_ref(&price),
            &[factor("Price", "$4", Some("per cup"))],
        );
        assert_eq!(lines, ["Price: $4 > $4 (per cup)"]);
        let blank = [factor("Price", " $4 ", Some(" "))];
        assert!(show(std::slice::from_ref(&price), &blank).0.is_empty());
        // Two factors of one name do not both match the same partner.
        let (lines, _) = show(
            &[price.clone(), price.clone()],
            &[price.clone(), factor("Price", "$5", None)],
        );
        assert_eq!(lines, ["Price: $4 > $5"]);
        let staff = factor("Staff", "two", None);
        let (lines, order) = show(
            &[price.clone(), staff.clone()],
            &[staff.clone(), price.clone()],
        );
        assert!(lines.is_empty() && order);
        let (lines, order) = show(&[price], &[staff]);
        assert_eq!(lines, ["Price: $4 > -", "Staff: - > two"]);
        assert!(!order);
    }
}
