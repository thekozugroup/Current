//! How far the results can be trusted: failed answers, and the warnings.

use super::{
    stats::{count, ratio},
    types::{Decision, FinalSource, Reliability, Responses, Results, Warning, WarningKind},
};
use crate::{
    model::{Action, OutcomeKind, Phase, SimulationStatus, Stage},
    storage::RunData,
    util::{clip, quoted_last},
};

/// Share of people whose answer failed in the poll that gives the result: the final poll,
/// or the first answers without a discussion. `None` when that poll was not taken.
pub(super) fn failed_poll_rate(data: &RunData) -> Option<f64> {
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
pub(super) struct Asked {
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
    pub(super) fn count(data: &RunData) -> Self {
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

/// Fills in the rates and the warnings, which need the other results.
pub(super) fn finish_reliability(results: &mut Results, asked: &Asked) {
    set_rates(&mut results.reliability);
    // What makes the whole result doubtful goes first, then the single questions.
    let whole = [
        ended_early(results, asked),
        copied_example(results, asked),
        low_coverage(results),
    ];
    let mut warnings: Vec<Warning> = whole.into_iter().flatten().collect();
    warnings.extend(missing_answers(results));
    warnings.extend(unclear_answers(asked));
    warnings.extend(failed_calls(results, asked));
    warnings.extend(low_spread(results));
    warnings.extend(near_unanimous(results));
    warnings.extend(repeated_posts(results));
    warnings.extend(within_noise(results));
    warnings.extend(missing_analysis(results));
    warnings.extend(unsorted_text(results));
    results.reliability.warnings = warnings;
}

/// A warning about the run as a whole.
fn warning(kind: WarningKind, message: String) -> Warning {
    Warning {
        kind,
        message,
        outcome_id: None,
        unusable: unusable(kind),
    }
}

fn set_rates(r: &mut Reliability) {
    r.coverage = ratio(r.answered, r.planned).min(1.0);
    // Runs from before steps were counted have only the replies to go by.
    let tried = match r.usage.steps {
        0 => r.usage.calls + r.usage.failed_calls,
        steps => steps,
    };
    r.failed_call_rate = ratio(r.usage.failed_calls, tried);
}

fn ended_early(results: &Results, asked: &Asked) -> Option<Warning> {
    const LAST_VIEWS: &str = "so these are the last views collected. Questions that only the final poll asks have no final result.";
    let over = matches!(
        results.status,
        SimulationStatus::Failed | SimulationStatus::Cancelled
    );
    if !over || results.final_source == FinalSource::Poll {
        return None;
    }
    let message = if asked.polled > 0 {
        format!("Too few people answered the final poll, {LAST_VIEWS}")
    } else if asked.discussion {
        format!("The run ended without a final poll, {LAST_VIEWS}")
    } else {
        "The run ended early. These numbers stand only for the people who answered.".to_owned()
    };
    Some(warning(WarningKind::Incomplete, message))
}

fn copied_example(results: &Results, asked: &Asked) -> Option<Warning> {
    let copied = results.reliability.copied_examples;
    // Two answers can match the example by chance.
    (copied >= 2 && copied as usize * 10 >= asked.replies).then(|| {
        warning(
            WarningKind::CopiedExample,
            format!(
                "{copied} of {} answers copy the example from the prompt. Do not use this result. Try a larger model.",
                asked.replies
            ),
        )
    })
}

fn low_coverage(results: &Results) -> Option<Warning> {
    let r = &results.reliability;
    (results.status != SimulationStatus::Running && r.coverage < 0.8).then(|| {
        let message = match r.answered {
            0 => format!(
                "None of the {} people gave a clear answer, so there are no final numbers.",
                r.planned
            ),
            _ => format!(
                "Only {} of {} people are behind the final numbers. Do not use this result.",
                r.answered, r.planned
            ),
        };
        warning(WarningKind::LowCoverage, message)
    })
}

fn unclear_answers(asked: &Asked) -> Option<Warning> {
    (asked.unclear * 20 > asked.points).then(|| {
        let message = if asked.unclear >= asked.points {
            format!(
                "None of the {} questions in the polls got a clear answer, even when asked twice, so there are no numbers for them.",
                asked.points
            )
        } else {
            format!(
                "{} of {} questions in the polls got no clear answer, even when asked twice. They are left out of the numbers.",
                asked.unclear, asked.points
            )
        };
        warning(WarningKind::UnclearAnswers, message)
    })
}

fn failed_calls(results: &Results, asked: &Asked) -> Option<Warning> {
    let steps = results.reliability.failed_call_rate;
    let in_poll = results.reliability.failed_poll_rate.unwrap_or_default();
    if steps <= 0.1 && in_poll <= 0.1 {
        return None;
    }
    let poll = if in_poll == 0.0 {
        String::new()
    } else {
        let poll = if asked.discussion {
            "final poll"
        } else {
            "first answers"
        };
        format!(", and {:.0}% in the {poll}", in_poll * 100.0)
    };
    let message = format!(
        "{:.0}% of steps got no usable reply from the model{poll}. A larger model or fewer requests at once may help.",
        steps * 100.0
    );
    Some(warning(WarningKind::FailedCalls, message))
}

fn low_spread(results: &Results) -> Option<Warning> {
    let spread = results.reliability.baseline_spread;
    let first = &results.support.baseline_responses;
    let nearly_same = spread.is_some_and(|spread| spread < 0.15);
    (nearly_same && first.clear >= 2 && !first.in_doubt).then(|| {
        warning(
            WarningKind::LowSpread,
            "First answers were nearly the same. The model may be writing one opinion for everyone."
                .to_owned(),
        )
    })
}

/// One warning for each choice that nearly everyone answered the same way.
fn near_unanimous(results: &Results) -> Vec<Warning> {
    let agreed = |decision: &Decision| {
        let Decision::Choice {
            prompt,
            options,
            responses,
            ..
        } = decision
        else {
            return None;
        };
        if responses.is_some_and(|responses| responses.in_doubt) {
            return None;
        }
        let top = options
            .iter()
            .find(|o| o.latest.is_some_and(|s| s.total >= 2 && s.share >= 0.95))?;
        let message = format!(
            "Nearly everyone answered “{}” to {} Real groups rarely agree this much.",
            clip(&top.option, 60),
            quoted_last(&clip(prompt, 80))
        );
        Some(warning(WarningKind::NearUnanimous, message))
    };
    results.decisions.iter().filter_map(agreed).collect()
}

fn repeated_posts(results: &Results) -> Option<Warning> {
    let repeated = results.reliability.repeated_posts;
    (repeated > 0.2).then(|| {
        warning(
            WarningKind::RepetitivePosts,
            format!(
                "{:.0}% of posts nearly repeat an earlier one.",
                repeated * 100.0
            ),
        )
    })
}

fn within_noise(results: &Results) -> Option<Warning> {
    let minds = results.minds_changed.as_ref()?;
    (minds.detectable == Some(false) && minds.changed.count > 0).then(|| {
        warning(
            WarningKind::WithinNoise,
            "The change in views cannot be told apart from the model varying its answers."
                .to_owned(),
        )
    })
}

fn missing_analysis(results: &Results) -> Option<Warning> {
    if results.status != SimulationStatus::Completed {
        return None;
    }
    let mut missing = Vec::new();
    if results.themes.items.is_empty() {
        missing.push("themes");
    }
    if results.report.is_none() {
        missing.push("the written report");
    }
    (!missing.is_empty()).then(|| {
        warning(
            WarningKind::MissingAnalysis,
            format!(
                "The model could not produce {}. The numbers are not affected.",
                missing.join(" or ")
            ),
        )
    })
}
