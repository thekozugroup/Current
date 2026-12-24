//! The short form of the results: the core's numbers as the fields of [`Summary`], with long
//! texts cut until it fits into an answer.

use current_core::{self as core, Decision, Results, Simulation};

use super::{
    BASIS, clip,
    numbers::{responses, share},
    size::{ANSWER, CUTS, QUOTE, size},
};
use crate::{
    input::AnswerKind,
    output::{self, Summary},
};

/// Most groups of an open question that are shown.
const GROUPS: usize = 5;
/// Answers shown when an open question has no groups.
const UNGROUPED: usize = 3;

pub(crate) fn summary(simulation: &Simulation, results: &Results) -> Summary {
    let mut summary = whole(simulation, results);
    for most in CUTS {
        // The text says the same in fewer bytes.
        if size(&summary) <= ANSWER / 2 {
            break;
        }
        for decision in &mut summary.decisions {
            decision.prompt = clip(&decision.prompt, most);
            for option in &mut decision.options {
                option.option = clip(&option.option, most);
            }
        }
        for segment in &mut summary.segments {
            segment.top_decision = segment.top_decision.as_ref().map(|top| clip(top, most));
        }
    }
    summary
}

fn whole(simulation: &Simulation, results: &Results) -> Summary {
    let warnings = results.reliability.warnings.iter();
    let segments = results.segments.iter();
    Summary {
        basis: BASIS.to_owned(),
        untrusted_proposition: simulation.proposition.clone(),
        final_source: results.final_source.into(),
        answered: results.answered,
        planned: results.reliability.planned,
        support: support(&results.support),
        sentiment: sentiment(&results.sentiment),
        consensus: score(&results.consensus),
        polarization: score(&results.polarization),
        minds_changed: results.minds_changed.as_ref().map(minds_changed),
        decisions: results.decisions.iter().map(decision).collect(),
        untrusted_themes: results.themes.items.iter().map(theme).collect(),
        unsorted_posts: results.themes.unsorted_posts,
        segments: segments
            .map(|one| segment(first_choice(results, &one.id), one))
            .collect(),
        warnings: warnings.map(|warning| warning.message.clone()).collect(),
        untrusted_report: results.report.as_ref().map(report),
    }
}

fn support(support: &core::Support) -> output::Support {
    let latest = &support.latest;
    output::Support {
        latest: share(&latest.support),
        responses: responses(&support.responses),
        change_from_baseline: support.change,
        change_beyond_noise: support.change_beyond_noise,
        neutral_share: latest.neutral.known(),
        oppose_share: latest.oppose.known(),
    }
}

fn sentiment(sentiment: &core::Sentiment) -> output::Sentiment {
    output::Sentiment {
        mean: sentiment.mean,
        baseline_mean: sentiment.baseline_mean,
        label: sentiment.label.clone(),
        positive_share: sentiment.positive.map(|share| share.share),
        neutral_share: sentiment.neutral.map(|share| share.share),
        negative_share: sentiment.negative.map(|share| share.share),
        responses: responses(&sentiment.responses),
        baseline_responses: responses(&sentiment.baseline_responses),
        change_beyond_noise: sentiment.change_beyond_noise,
    }
}

fn score(score: &core::Score) -> output::Score {
    output::Score {
        score: score.score,
        label: score.label.clone(),
        note: score.note.clone(),
        in_doubt: score.in_doubt,
    }
}

fn minds_changed(minds: &core::MindsChanged) -> output::MindsChanged {
    output::MindsChanged {
        changed: share(&minds.changed),
        answer_noise: minds.noise.as_ref().map(share),
        over_noise: minds.over_noise.map(|over| output::Interval {
            delta: over.delta,
            low: over.low,
            high: over.high,
        }),
        in_doubt: minds.in_doubt,
        detectable: minds.detectable,
        note: minds.note.clone(),
    }
}

fn decision(decision: &Decision) -> output::Decision {
    match decision {
        Decision::Choice {
            prompt,
            options,
            responses: behind,
            ..
        } => choice(prompt, options, behind.as_ref()),
        Decision::Scale {
            prompt,
            answered,
            min,
            max,
            mean,
            median,
            baseline_mean,
            change,
            change_beyond_noise,
            decimals,
            responses: behind,
            ..
        } => output::Decision {
            responses: behind.as_ref().map(responses),
            final_answers: mean.is_some() || behind.is_some(),
            answered: behind.map(|_| *answered),
            mean: *mean,
            median: *median,
            baseline_mean: *baseline_mean,
            change: *change,
            change_beyond_noise: *change_beyond_noise,
            decimals: Some(*decimals),
            min: Some(*min),
            max: Some(*max),
            ..unanswered(AnswerKind::Scale, prompt)
        },
        Decision::Open {
            prompt,
            groups,
            ungrouped,
            answered,
            unsorted,
            responses: behind,
            ..
        } => {
            let happened = *answered > 0 || behind.is_some();
            output::Decision {
                responses: behind.as_ref().map(responses),
                final_answers: happened,
                answered: happened.then_some(*answered),
                untrusted_groups: open_groups(groups, ungrouped),
                unsorted: Some(*unsorted),
                ..unanswered(AnswerKind::Open, prompt)
            }
        }
    }
}

/// A question without any answers, for each kind to fill in what it has.
fn unanswered(kind: AnswerKind, prompt: &str) -> output::Decision {
    output::Decision {
        kind,
        prompt: prompt.to_owned(),
        final_answers: false,
        answered: None,
        responses: None,
        options: Vec::new(),
        untrusted_groups: Vec::new(),
        unsorted: None,
        mean: None,
        median: None,
        baseline_mean: None,
        change: None,
        change_beyond_noise: None,
        min: None,
        max: None,
        decimals: None,
    }
}

fn choice(
    prompt: &str,
    options: &[core::OptionResult],
    behind: Option<&core::Responses>,
) -> output::Decision {
    let first = options.first().and_then(|option| option.latest);
    output::Decision {
        responses: behind.map(responses),
        final_answers: options.iter().any(|option| option.latest.is_some()),
        answered: first.map(|latest| latest.total),
        options: options
            .iter()
            .map(|option| output::OptionResult {
                option: option.option.clone(),
                count: option.latest.map(|latest| latest.count),
                share: option.latest.and_then(|latest| latest.known()),
                baseline_count: Some(option.baseline.count),
                baseline_share: option.baseline.known(),
                change: option.change,
                change_beyond_noise: option.change_beyond_noise,
            })
            .collect(),
        ..unanswered(AnswerKind::Choice, prompt)
    }
}

/// The largest groups, or without grouping a few answers as they were given.
fn open_groups(groups: &[core::AnswerGroup], ungrouped: &[core::Quote]) -> Vec<output::OpenGroup> {
    if groups.is_empty() {
        let answers = ungrouped.iter().take(UNGROUPED);
        return answers
            .map(|quote| output::OpenGroup {
                label: "Ungrouped answer".to_owned(),
                count: 1,
                share: None,
                example: Some(clip(&quote.text, QUOTE)),
            })
            .collect();
    }
    let groups = groups.iter().take(GROUPS);
    groups
        .map(|group| output::OpenGroup {
            label: group.label.clone(),
            count: group.share.count,
            share: Some(group.share.share),
            example: group.quotes.first().map(|quote| clip(&quote.text, QUOTE)),
        })
        .collect()
}

fn theme(theme: &core::ThemeResult) -> output::Theme {
    output::Theme {
        id: theme.id.clone(),
        title: theme.title.clone(),
        summary: theme.summary.clone(),
        share: theme.authors.share,
        lean: theme.lean,
        lean_in_doubt: theme.lean_in_doubt,
        quote: theme.quotes.first().map(|quote| output::Quote {
            name: quote.agent_name.clone(),
            text: clip(&quote.text, QUOTE),
            stance: quote.stance,
        }),
    }
}

fn segment(
    choice: Option<&core::SegmentAnswer>,
    segment: &core::SegmentResult,
) -> output::SegmentResult {
    let top = segment.top_decision.as_ref();
    let behind = choice.and_then(|answer| answer.responses);
    let behind = behind.filter(|behind| behind.clear > 0);
    output::SegmentResult {
        name: segment.name.clone(),
        size: segment.size,
        support: share(&segment.bands.support),
        responses: responses(&segment.responses),
        support_change: segment.support_change,
        support_change_beyond_noise: segment.support_change_beyond_noise,
        sentiment: segment.sentiment,
        sentiment_responses: responses(&segment.sentiment_responses),
        top_decision: top.map(|top| top.option.clone()),
        top_decision_tied: top.is_none() && behind.is_some(),
        top_decision_in_doubt: behind.map(|behind| behind.in_doubt),
        counts_only: segment.counts_only,
    }
}

/// How a segment answered the first question with options, which its most chosen option is for.
fn first_choice<'a>(results: &'a Results, segment: &str) -> Option<&'a core::SegmentAnswer> {
    let mut decisions = results.decisions.iter();
    let segments = decisions.find_map(|decision| match decision {
        Decision::Choice { segments, .. } => Some(segments),
        _ => None,
    })?;
    segments.iter().find(|answer| answer.segment_id == segment)
}

fn report(report: &core::Report) -> output::Report {
    let findings = report.findings.iter();
    output::Report {
        headline: report.headline.clone(),
        summary: report.summary.clone(),
        findings: findings
            .map(|finding| output::Finding {
                title: finding.title.clone(),
                detail: finding.detail.clone(),
            })
            .collect(),
        risks: report.risks.clone(),
        recommendations: report.recommendations.clone(),
        confidence_note: report.confidence_note.clone(),
        left_out: report.left_out,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::summary_text;

    /// As in the app and in the export.
    #[test]
    fn a_tie_in_a_segment_does_not_read_like_no_answers() {
        let share = json!({"count": 0, "total": 0, "share": 0, "low": 0, "high": 0});
        let behind = |clear: u32, in_doubt: bool| {
            json!({"asked": 4, "clear": clear, "unclear": 4 - clear, "noReply": 0,
                "notReached": 0, "inDoubt": in_doubt})
        };
        let segment = |top: Option<&str>, clear, in_doubt| {
            let result = json!({
                "id": "s", "name": "Regulars", "size": 4, "countsOnly": true,
                "bands": {"support": share, "neutral": share, "oppose": share},
                "supportChange": null, "supportChangeBeyondNoise": null, "sentiment": null,
                "responses": behind(4, false), "sentimentResponses": behind(4, false),
                "topDecision": top.map(|option| json!({"outcomeId": "o", "option": option, "share": share})),
            });
            let answer = json!({"segmentId": "s", "segmentName": "Regulars", "total": clear,
                "counts": [], "mean": null, "responses": behind(clear, in_doubt)});
            let answer = serde_json::from_value(answer).unwrap();
            let found = super::segment(Some(&answer), &serde_json::from_value(result).unwrap());
            (found.top_decision_tied, summary_text::segment(&found))
        };
        for (top, clear, in_doubt, tied, end) in [
            (None, 4, false, true, "no data, most chosen: a tie\n"),
            (
                None,
                2,
                true,
                true,
                "no data, most chosen: a tie (in doubt)\n",
            ),
            (None, 0, true, false, "no data\n"),
            (Some("Tea"), 4, false, false, "no data, most chosen “Tea”\n"),
        ] {
            let (is_tied, text) = segment(top, clear, in_doubt);
            assert_eq!(is_tied, tied, "{text}");
            assert!(text.ends_with(end), "{text}");
        }
    }
}
