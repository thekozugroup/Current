//! Every number the app shows, computed from stored answers and posts. Nothing here
//! calls a model. This file puts the results together; each part has its own.

mod change;
mod compare;
mod conversation;
mod decisions;
mod doubt;
mod index;
mod mood;
mod position;
mod reliability;
mod segments;
mod stats;
mod themes;
mod types;

pub(crate) use change::may_be_noise;
pub use compare::compare;
pub(crate) use conversation::{Received, received};
pub(crate) use decisions::{decimals, to_decimals};
pub(crate) use doubt::{enough, usable};
pub use types::*;

use self::{
    change::{beyond_noise, change, minds_changed},
    conversation::{engagement, notable_posts, voices},
    decisions::decision,
    doubt::judged,
    index::{Index, View, moment_of},
    mood::sentiment,
    position::{bands, consensus, opinion, polarization, supports},
    reliability::{Asked, coverage, failed_call_rate, failed_poll_rate, warnings},
    segments::segments,
    stats::{average, count, repeated_share, stdev},
    themes::themes,
};
use crate::{
    model::{AgentState, SimulationStatus, Stage},
    storage::RunData,
    util::round_to,
};

const CAVEAT: &str = "These people are simulated. Their reactions can surface arguments and weak spots worth checking. They do not forecast what real people will do, and the intervals reflect sample size only.";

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
            coverage: coverage(answered, data.config.population.size),
            failed_call_rate: failed_call_rate(&data.usage),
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
            // They look at the other results as well.
            warnings: Vec::new(),
            issues: data.issues.iter().take(20).cloned().collect(),
            caveat: CAVEAT.to_owned(),
        },
        report: data.report.clone(),
    };
    results.reliability.warnings = warnings(&results, &Asked::count(data));
    Some(results)
}

/// The short version for lists.
pub(crate) fn headline(results: &Results) -> Headline {
    // The first choice, tie or not. Another one would pass for it.
    let first = (results.decisions.iter()).find_map(|decision| match decision {
        Decision::Choice {
            outcome_id,
            options,
            top,
            responses,
            ..
        } => {
            let most = options.iter().find(|one| Some(&one.option) == top.as_ref());
            let top = most.and_then(|option| {
                Some(TopDecision {
                    outcome_id: outcome_id.clone(),
                    option: option.option.clone(),
                    share: option.latest?,
                })
            });
            Some((top, *responses))
        }
        _ => None,
    });
    let (top_decision, top_decision_responses) = first.unwrap_or_default();
    Headline {
        unusable: Some(results.unusable()),
        support: results.support.latest.support,
        support_responses: Some(results.support.responses),
        support_change: results.support.change,
        support_change_beyond_noise: results.support.change_beyond_noise,
        sentiment_responses: Some(results.sentiment.responses),
        sentiment: results.sentiment.mean,
        sentiment_label: results.sentiment.label.clone(),
        top_decision,
        top_decision_responses,
        text: results.report.as_ref().map(|r| r.headline.clone()),
    }
}

#[cfg(test)]
mod tests;
