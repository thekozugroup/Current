//! Markdown text blocks, and the compact summary they are made from.

use current_core::{self as core, Decision, Results, Share, Simulation, SimulationStatus};
use serde::Serialize;
use serde_json::{Map, Value};

pub(crate) use current_core::words::percent;
use current_core::words::{counts, left_out, share as known};

use crate::{
    input::AnswerKind,
    output::{self, FinalSource, Summary},
};

mod words;
pub(crate) use words::{clip, line, quoted, visible};

/// Said with every result summary.
pub(crate) const BASIS: &str = "Simulated reactions from model-written personas, not a forecast.";

/// Most bytes of one answer, its text and its structured result together. Claude Code, for
/// one, shows a result up to 50,000 characters or 25,000 tokens. Bytes, because one
/// character of some scripts is a token.
pub(crate) const ANSWER: usize = 50_000;
/// Bytes of an answer kept for what stands around its list or its longest part.
pub(crate) const AROUND: usize = 2_000;
/// Lengths to which the texts of a setup are cut when an answer that has no pages would be
/// too large, one after the other until it fits. Only a setup near its limits needs this.
pub(crate) const CUTS: [usize; 4] = [100, 50, 25, 12];

/// How many bytes a value takes up in an answer.
pub(crate) fn size(value: &impl Serialize) -> usize {
    serde_json::to_string(value).map_or(0, |json| json.len())
}

/// Longest quote kept in a summary.
const QUOTE: usize = 240;

/// How to read the numbers. Said with every result summary.
const LEGEND: &str = "Support is a stance above +0.2, oppose below -0.2, on a scale from -1 to 1. Intervals cover sample size only, not how close personas are to real people. Noise is how much answers vary when a question is asked twice.";

/// A mean with its sign.
fn signed(value: Option<f64>) -> String {
    value.map_or_else(|| "no data".to_owned(), |value| format!("{value:+.2}"))
}

/// A difference between shares, in percentage points.
pub(crate) fn points(delta: f64) -> String {
    let value = (delta * 100.0).round();
    let value = if value == 0.0 { 0.0 } else { value };
    format!("{value:+} points")
}

/// A change since the first answers, and whether it says anything: `amount` with its sign, or
/// words when there is none.
fn moved(amount: String, since: &str, beyond_noise: Option<bool>) -> String {
    // What rounds to nothing is shown as nothing.
    if !amount.contains(|c: char| ('1'..='9').contains(&c)) {
        return format!("no change{since}");
    }
    let noise = match beyond_noise {
        Some(true) => "beyond noise",
        Some(false) => "may be noise",
        None => "noise not measured",
    };
    format!("{amount}{since} ({noise})")
}

const SINCE: &str = " from before discussion";

/// Said after a number that people without a clear answer could change.
fn doubt(in_doubt: bool) -> &'static str {
    if in_doubt { " (in doubt)" } else { "" }
}

/// Reasons why no number of these results must be used.
pub(crate) fn unusable(results: &Results) -> Vec<String> {
    let warnings = results.reliability.warnings.iter();
    warnings
        .filter(|warning| warning.unusable)
        .map(|warning| warning.message.clone())
        .collect()
}

/// Warnings that stand above everything else.
pub(crate) fn warned(warnings: &[String]) -> String {
    match warnings {
        [] => String::new(),
        _ => format!("Warning: {}\n\n", line(&warnings.join(" "))),
    }
}

/// The word an enum serialises to, so that a text says what the structured result says.
pub(crate) fn word(value: impl Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

pub(crate) fn share(share: &Share) -> output::Share {
    output::Share {
        count: share.count,
        total: share.total,
        share: share.known(),
        low: share.known().map(|_| share.low),
        high: share.known().map(|_| share.high),
    }
}

pub(crate) fn responses(responses: &core::Responses) -> output::Responses {
    output::Responses {
        asked: responses.asked,
        clear: responses.clear,
        unclear: responses.unclear,
        no_reply: responses.no_reply,
        not_reached: responses.not_reached,
        in_doubt: responses.in_doubt,
    }
}

/// Who is behind a result, in words.
fn behind(responses: &output::Responses) -> String {
    counts(&core::Responses {
        asked: responses.asked,
        clear: responses.clear,
        unclear: responses.unclear,
        no_reply: responses.no_reply,
        not_reached: responses.not_reached,
        in_doubt: responses.in_doubt,
    })
}

/// Who is behind a result, only when that is not everyone.
fn missing(responses: &output::Responses) -> String {
    if responses.clear == responses.asked + responses.not_reached {
        return String::new();
    }
    format!(" People: {}.", behind(responses))
}

fn quote(quote: &core::Quote) -> output::Quote {
    output::Quote {
        name: quote.agent_name.clone(),
        text: clip(&quote.text, QUOTE),
        stance: quote.stance,
    }
}

fn decision(decision: &Decision) -> output::Decision {
    let empty = |kind: AnswerKind, prompt: &str| output::Decision {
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
    };
    match decision {
        Decision::Choice {
            prompt,
            options,
            responses: behind,
            ..
        } => output::Decision {
            responses: behind.as_ref().map(responses),
            final_answers: options.iter().any(|option| option.latest.is_some()),
            answered: options
                .first()
                .and_then(|option| option.latest)
                .map(|latest| latest.total),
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
            ..empty(AnswerKind::Choice, prompt)
        },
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
            ..empty(AnswerKind::Scale, prompt)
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
            let mut shown: Vec<_> = groups
                .iter()
                .take(5)
                .map(|group| output::OpenGroup {
                    label: group.label.clone(),
                    count: group.share.count,
                    share: Some(group.share.share),
                    example: group.quotes.first().map(|quote| clip(&quote.text, QUOTE)),
                })
                .collect();
            if shown.is_empty() {
                // Without grouping, show a few answers as they were given.
                let answers = ungrouped.iter().take(3);
                shown.extend(answers.map(|quote| output::OpenGroup {
                    label: "Ungrouped answer".to_owned(),
                    count: 1,
                    share: None,
                    example: Some(clip(&quote.text, QUOTE)),
                }));
            }
            output::Decision {
                responses: behind.as_ref().map(responses),
                final_answers: *answered > 0 || behind.is_some(),
                answered: (*answered > 0 || behind.is_some()).then_some(*answered),
                untrusted_groups: shown,
                unsorted: Some(*unsorted),
                ..empty(AnswerKind::Open, prompt)
            }
        }
    }
}

pub(crate) fn summary(simulation: &Simulation, results: &Results) -> Summary {
    let mut summary = whole_summary(simulation, results);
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

fn whole_summary(simulation: &Simulation, results: &Results) -> Summary {
    let latest = &results.support.latest;
    Summary {
        basis: BASIS.to_owned(),
        untrusted_proposition: simulation.proposition.clone(),
        final_source: results.final_source.into(),
        answered: results.answered,
        planned: results.reliability.planned,
        support: output::Support {
            latest: share(&latest.support),
            responses: responses(&results.support.responses),
            change_from_baseline: results.support.change,
            change_beyond_noise: results.support.change_beyond_noise,
            neutral_share: latest.neutral.known(),
            oppose_share: latest.oppose.known(),
        },
        sentiment: output::Sentiment {
            mean: results.sentiment.mean,
            baseline_mean: results.sentiment.baseline_mean,
            label: results.sentiment.label.clone(),
            positive_share: results.sentiment.positive.map(|share| share.share),
            neutral_share: results.sentiment.neutral.map(|share| share.share),
            negative_share: results.sentiment.negative.map(|share| share.share),
            responses: responses(&results.sentiment.responses),
            baseline_responses: responses(&results.sentiment.baseline_responses),
            change_beyond_noise: results.sentiment.change_beyond_noise,
        },
        consensus: score(&results.consensus),
        polarization: score(&results.polarization),
        minds_changed: results
            .minds_changed
            .as_ref()
            .map(|minds| output::MindsChanged {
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
            }),
        decisions: results.decisions.iter().map(decision).collect(),
        untrusted_themes: results
            .themes
            .items
            .iter()
            .map(|theme| output::Theme {
                id: theme.id.clone(),
                title: theme.title.clone(),
                summary: theme.summary.clone(),
                share: theme.authors.share,
                lean: theme.lean,
                lean_in_doubt: theme.lean_in_doubt,
                quote: theme.quotes.first().map(quote),
            })
            .collect(),
        unsorted_posts: results.themes.unsorted_posts,
        segments: results
            .segments
            .iter()
            .map(|segment| output::SegmentResult {
                name: segment.name.clone(),
                size: segment.size,
                support: share(&segment.bands.support),
                responses: responses(&segment.responses),
                support_change: segment.support_change,
                support_change_beyond_noise: segment.support_change_beyond_noise,
                sentiment: segment.sentiment,
                sentiment_responses: responses(&segment.sentiment_responses),
                top_decision: segment.top_decision.as_ref().map(|top| top.option.clone()),
                top_decision_in_doubt: (segment.top_decision.as_ref())
                    .and_then(|top| behind_top(results, top, &segment.id))
                    .map(|behind| behind.in_doubt),
                counts_only: segment.counts_only,
            })
            .collect(),
        warnings: results
            .reliability
            .warnings
            .iter()
            .map(|warning| warning.message.clone())
            .collect(),
        untrusted_report: results.report.as_ref().map(|report| output::Report {
            headline: report.headline.clone(),
            summary: report.summary.clone(),
            findings: report
                .findings
                .iter()
                .map(|finding| output::Finding {
                    title: finding.title.clone(),
                    detail: finding.detail.clone(),
                })
                .collect(),
            risks: report.risks.clone(),
            recommendations: report.recommendations.clone(),
            confidence_note: report.confidence_note.clone(),
            left_out: report.left_out,
        }),
    }
}

/// Who in a segment answered the question of its most chosen option.
fn behind_top(
    results: &Results,
    top: &core::TopDecision,
    segment: &str,
) -> Option<core::Responses> {
    results
        .decisions
        .iter()
        .find_map(|decision| match decision {
            Decision::Choice {
                outcome_id,
                segments,
                ..
            } if *outcome_id == top.outcome_id => {
                segments.iter().find(|s| s.segment_id == segment)?.responses
            }
            _ => None,
        })
}

fn score(score: &core::Score) -> output::Score {
    output::Score {
        score: score.score,
        label: score.label.clone(),
        note: score.note.clone(),
        in_doubt: score.in_doubt,
    }
}

fn counted(share: &output::Share) -> String {
    let (Some(part), Some(low), Some(high)) = (share.share, share.low, share.high) else {
        return "no clear answers".to_owned();
    };
    format!(
        "{} ({} of {}, 95% interval {} to {})",
        percent(part),
        share.count,
        share.total,
        percent(low),
        percent(high)
    )
}

/// The outcomes of a summary. Answers in the model's own words are quoted.
fn decisions_text(simulation: &Simulation, summary: &Summary) -> String {
    let mut text = String::new();
    for decision in &summary.decisions {
        text.push_str(&format!(
            "- {} ({} answers)\n",
            line(&decision.prompt),
            decision
                .answered
                .map_or_else(|| "no final".to_owned(), |answered| answered.to_string())
        ));
        if let Some(responses) = &decision.responses {
            text.push_str(&format!("  - {}\n", behind(responses)));
        }
        if decision.answered == Some(0) {
            text.push_str("  - No clear answers.\n");
            continue;
        }
        if !decision.final_answers {
            text.push_str(match simulation.status {
                SimulationStatus::Running => "  - No final answers yet.\n",
                _ if simulation.config.rounds == 0 => {
                    "  - No final answers: the run ended first.\n"
                }
                _ => "  - No final answers: the final poll did not happen.\n",
            });
        }
        if let (Some(min), Some(max)) = (decision.min, decision.max) {
            let digits = decision.decimals.unwrap_or(1) as usize;
            match (decision.mean, decision.baseline_mean) {
                (Some(mean), _) => {
                    let change = decision
                        .change
                        .map(|change| {
                            let amount = format!("{change:+.digits$}");
                            format!(", {}", moved(amount, SINCE, decision.change_beyond_noise))
                        })
                        .unwrap_or_default();
                    text.push_str(&format!(
                        "  - Mean {mean:.digits$} on {min} to {max}{change}\n"
                    ));
                }
                (None, Some(mean)) => text.push_str(&format!(
                    "  - Before discussion: mean {mean:.digits$} on {min} to {max}\n"
                )),
                (None, None) => {}
            }
        }
        if decision.kind == AnswerKind::Open {
            if let (Some(unsorted @ 1..), Some(answered)) = (decision.unsorted, decision.answered) {
                text.push_str(&format!(
                    "  - {unsorted} of {answered} answers could not be sorted, and the groups leave them out\n"
                ));
            }
            if !decision.untrusted_groups.is_empty() {
                let answers = decision.untrusted_groups.iter().map(|group| {
                    let example = group.example.as_deref().unwrap_or_default();
                    format!("- n={}: {}. Example: “{example}”", group.count, group.label)
                });
                text.push_str(&format!("\n{}\n\n", quoted(answers)));
            }
            continue;
        }
        for option in &decision.options {
            let numbers = match (option.share, option.count) {
                (Some(share), Some(count)) => {
                    let change = option
                        .change
                        .map(|change| {
                            let beyond = option.change_beyond_noise;
                            format!(", {}", moved(points(change), "", beyond))
                        })
                        .unwrap_or_default();
                    format!("{} ({count}){change}", percent(share))
                }
                _ => match (option.baseline_share, option.baseline_count) {
                    (Some(share), Some(count)) => {
                        format!("before discussion {} ({count})", percent(share))
                    }
                    _ => "no data".to_owned(),
                },
            };
            text.push_str(&format!("  - {}: {numbers}\n", line(&option.option)));
        }
    }
    text
}

fn report_text(report: &output::Report) -> String {
    let mut lines = vec![report.headline.clone(), report.summary.clone()];
    lines.extend(
        report
            .findings
            .iter()
            .map(|finding| match finding.detail.as_str() {
                "" => format!("- {}", finding.title),
                detail => format!("- {}: {detail}", finding.title),
            }),
    );
    lines.extend(report.risks.iter().map(|risk| format!("- Risk: {risk}")));
    let checks = report.recommendations.iter();
    lines.extend(checks.map(|check| format!("- Next check: {check}")));
    if !report.confidence_note.is_empty() {
        lines.push(format!("Confidence: {}", report.confidence_note));
    }
    quoted(lines)
}

/// Where the final numbers come from, when that is not a final poll.
fn source_text(status: SimulationStatus, rounds: u32, source: FinalSource) -> &'static str {
    let running = status == SimulationStatus::Running;
    match source {
        FinalSource::Poll => "",
        FinalSource::LastRound if running => {
            " The final poll is still to come: these numbers come from the last round people took part in."
        }
        FinalSource::LastRound => {
            " The final poll did not happen: these numbers come from the last round people took part in."
        }
        FinalSource::Baseline if rounds == 0 => " These are first answers, without a discussion.",
        FinalSource::Baseline if running => {
            " These are first answers: the discussion has given none yet."
        }
        FinalSource::Baseline => {
            " These are first answers: the run ended before the discussion gave any."
        }
    }
}

/// The summary as Markdown, below the reasons not to use it.
pub(crate) fn summary_text(
    simulation: &Simulation,
    summary: &Summary,
    unusable: &[String],
) -> String {
    let mut text = warned(unusable);
    text.push_str(&format!(
        "## {} ({})\n",
        line(&simulation.name),
        word(simulation.status)
    ));
    text.push_str(&format!("{} {LEGEND}\n", summary.basis));
    text.push_str(&format!(
        "{} of {} people answered.",
        summary.answered, summary.planned
    ));
    text.push_str(source_text(
        simulation.status,
        simulation.config.rounds,
        summary.final_source,
    ));
    text.push('\n');
    if !summary.untrusted_proposition.is_empty() {
        text.push_str(&format!(
            "\nStatement people supported or opposed. {}\n",
            quoted([&summary.untrusted_proposition])
        ));
    }
    let change = summary
        .support
        .change_from_baseline
        .map(|delta| {
            let beyond = summary.support.change_beyond_noise;
            format!(", {}", moved(points(delta), SINCE, beyond))
        })
        .unwrap_or_default();
    let others = match (summary.support.neutral_share, summary.support.oppose_share) {
        (Some(neutral), Some(oppose)) => {
            format!(" Neutral {}, oppose {}.", percent(neutral), percent(oppose))
        }
        _ => String::new(),
    };
    text.push_str(&format!(
        "\n- Support: {}{change}.{others} People: {}.\n",
        counted(&summary.support.latest),
        behind(&summary.support.responses)
    ));
    let score = |score: &output::Score| {
        let value = score.score.map(|value| format!(" ({value:.2})"));
        let sure = if score.score.is_some() && score.in_doubt {
            ", in doubt"
        } else {
            ""
        };
        score.label.to_lowercase() + &value.unwrap_or_default() + sure
    };
    let mood = &summary.sentiment;
    let before = match (mood.mean, mood.baseline_mean) {
        (Some(now), Some(before)) if summary.final_source != FinalSource::Baseline => {
            let change = match mood.change_beyond_noise {
                _ if signed(Some(now)) == signed(Some(before)) => "no change",
                Some(true) => "a change beyond noise",
                Some(false) => "the change may be noise",
                None => "noise not measured",
            };
            format!("; {before:+.2} before discussion, {change}")
        }
        _ => String::new(),
    };
    text.push_str(&format!(
        "- Sentiment: {}.{} Consensus: {}. Polarization: {}.\n",
        match &summary.sentiment.label {
            Some(label) => format!(
                "{} ({}; {} positive, {} negative{before})",
                label.to_lowercase(),
                signed(summary.sentiment.mean),
                percent(summary.sentiment.positive_share.unwrap_or_default()),
                percent(summary.sentiment.negative_share.unwrap_or_default())
            ),
            None => signed(None),
        },
        missing(&summary.sentiment.responses),
        score(&summary.consensus),
        score(&summary.polarization),
    ));
    if let Some(minds) = &summary.minds_changed {
        let noise = minds
            .answer_noise
            .as_ref()
            .and_then(|noise| noise.share)
            .map(|share| format!(", answer noise {}", percent(share)))
            .unwrap_or_default();
        let over = minds
            .over_noise
            .as_ref()
            .map(|over| {
                format!(
                    ", a difference of {} (95% interval {} to {})",
                    points(over.delta),
                    points(over.low),
                    points(over.high)
                )
            })
            .unwrap_or_default();
        let sure = if minds.in_doubt { ", in doubt" } else { "" };
        text.push_str(&format!(
            "- Minds changed: {} of {}{noise}{over}{sure}. {}\n",
            minds.changed.count,
            minds.changed.total,
            line(&minds.note)
        ));
    }
    if !summary.decisions.is_empty() {
        text.push_str(&format!(
            "\n### Decisions\n{}",
            decisions_text(simulation, summary)
        ));
    }
    if !summary.untrusted_themes.is_empty() {
        let themes = summary.untrusted_themes.iter().map(|theme| {
            let quote = theme
                .quote
                .as_ref()
                .map(|quote| format!(": “{}” ({})", quote.text, quote.name))
                .unwrap_or_default();
            format!(
                "- {} of writers, lean {}{}: {}{quote}",
                percent(theme.share),
                signed(theme.lean),
                doubt(theme.lean.is_some() && theme.lean_in_doubt),
                theme.title
            )
        });
        let left_out = match summary.unsorted_posts {
            0 => String::new(),
            1 => "1 post could not be sorted, and these shares leave it out.\n".to_owned(),
            posts => {
                format!("{posts} posts could not be sorted, and these shares leave them out.\n")
            }
        };
        text.push_str(&format!("\n### Themes\n{left_out}{}\n", quoted(themes)));
    }
    if !summary.segments.is_empty() {
        text.push_str("\n### Segments\n");
        for segment in &summary.segments {
            let support = match segment.support.share {
                None => "no clear answers".to_owned(),
                Some(_) if segment.counts_only => {
                    format!("{} of {}", segment.support.count, segment.support.total)
                }
                Some(share) => percent(share),
            };
            let top = segment
                .top_decision
                .as_ref()
                .map(|top| {
                    let sure = doubt(segment.top_decision_in_doubt == Some(true));
                    format!(", most chosen “{}”{sure}", line(top))
                })
                .unwrap_or_default();
            text.push_str(&format!(
                "- {} (n={}): support {support}{}, sentiment {}{}{top}\n",
                line(&segment.name),
                segment.size,
                doubt(segment.support.share.is_some() && segment.responses.in_doubt),
                signed(segment.sentiment),
                doubt(segment.sentiment.is_some() && segment.sentiment_responses.in_doubt),
            ));
        }
    }
    let mut others = (summary.warnings.iter())
        .filter(|warning| !unusable.contains(warning))
        .peekable();
    if others.peek().is_some() {
        text.push_str("\n### Read with care\n");
        for warning in others {
            text.push_str(&format!("- {}\n", line(warning)));
        }
    }
    if let Some(report) = &summary.untrusted_report {
        let left_out =
            left_out(report.left_out).map_or_else(String::new, |note| format!("{note}\n"));
        text.push_str(&format!(
            "\n### Report\n{left_out}{}\n",
            report_text(report)
        ));
    }
    text
}

/// Answers without a group that come with one part of an `open` question. A run can leave
/// 200 of them for each of its questions.
const UNGROUPED: usize = 20;
/// Like [`CUTS`], for one part of the full results. Longer than an id, which stays whole.
const PART_CUTS: [usize; 2] = [300, 100];
/// Longest option in the counts by segment, which repeat it for each of them.
const OPTION: usize = 60;

/// A part of the full results: one field of them, or one or more entries of a field that is
/// a list. `text` holds what the summary leaves out, so that clients which show only the text
/// get the same facts.
#[derive(Serialize)]
pub(crate) struct Part {
    key: String,
    value: Value,
    #[serde(skip)]
    pub(crate) text: String,
}

/// The full results in parts, always the same ones in the same order.
pub(crate) fn parts(results: &Results) -> serde_json::Result<Vec<Part>> {
    let Value::Object(mut fields) = serde_json::to_value(results)? else {
        return Ok(Vec::new());
    };
    fields.remove("decisions");
    // A small one first, because it shares its page with the summary.
    let texts = [
        ("mindsChanged", moves_text(results)),
        ("opinion", opinion_text(results)),
        ("sentiment", emotions_text(results)),
        ("engagement", engagement_text(results)),
        ("voices", voices_text(results)),
        ("notablePosts", notable_text(results)),
        ("reliability", reliability_text(results)),
    ];
    let mut parts = Vec::new();
    for (key, text) in texts {
        parts.extend(fields.remove(key).map(|value| Part {
            key: key.to_owned(),
            value,
            text,
        }));
    }
    for decision in &results.decisions {
        let mut text = by_segment_text(decision);
        for piece in pieces(decision) {
            parts.push(Part {
                key: "decisions".to_owned(),
                value: Value::Array(vec![serde_json::to_value(piece)?]),
                text: std::mem::take(&mut text),
            });
        }
    }
    parts.extend(fields.into_iter().map(|(key, value)| Part {
        key,
        value,
        text: String::new(),
    }));
    for part in &mut parts {
        for most in PART_CUTS {
            if size(part) <= ANSWER / 2 {
                break;
            }
            cut_texts(&mut part.value, most);
        }
    }
    Ok(parts)
}

/// Cuts every text in a value.
fn cut_texts(value: &mut Value, most: usize) {
    match value {
        Value::String(text) => *text = clip(text, most),
        Value::Array(items) => items.iter_mut().for_each(|item| cut_texts(item, most)),
        Value::Object(fields) => fields.values_mut().for_each(|field| cut_texts(field, most)),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Parts as the object they were taken from.
pub(crate) fn joined(parts: Vec<Part>) -> Map<String, Value> {
    let mut whole = Map::new();
    for part in parts {
        match (whole.get_mut(&part.key), part.value) {
            (Some(Value::Array(there)), Value::Array(mut more)) => there.append(&mut more),
            (_, value) => {
                whole.insert(part.key, value);
            }
        }
    }
    whole
}

/// A decision, more than once when it has many answers without a group: each time with the
/// next of them, and with the groups only the first time.
fn pieces(decision: &Decision) -> Vec<Decision> {
    let Decision::Open { ungrouped, .. } = decision else {
        return vec![decision.clone()];
    };
    let mut pieces = Vec::new();
    // At least once, also without such answers.
    for start in (0..ungrouped.len().max(1)).step_by(UNGROUPED) {
        let mut piece = decision.clone();
        if let Decision::Open {
            groups, ungrouped, ..
        } = &mut piece
        {
            if start > 0 {
                groups.clear();
            }
            *ungrouped = ungrouped.drain(..).skip(start).take(UNGROUPED).collect();
        }
        pieces.push(piece);
    }
    pieces
}

fn opinion_text(results: &Results) -> String {
    let mut text = String::from("\n### Opinion over the run\n");
    for point in &results.opinion {
        text.push_str(&format!(
            "- {}: support {}{}, neutral {}, oppose {}, mean stance {}, sentiment {}{}, consensus {}\n",
            line(&point.label),
            known(&point.bands.support),
            doubt(point.bands.support.total > 0 && point.responses.in_doubt),
            known(&point.bands.neutral),
            known(&point.bands.oppose),
            signed(point.bands.mean_stance),
            signed(point.mean_sentiment),
            doubt(point.mean_sentiment.is_some() && point.sentiment_responses.in_doubt),
            point.consensus.score.map_or_else(
                || "no data".to_owned(),
                |score| format!("{score:.2}{}", doubt(point.consensus.in_doubt))
            ),
        ));
    }
    text
}

fn moves_text(results: &Results) -> String {
    let flows: Vec<_> = results
        .minds_changed
        .iter()
        .flat_map(|minds| &minds.flows)
        .filter(|flow| flow.count > 0)
        .map(|flow| format!("{} {} to {}", flow.count, word(flow.from), word(flow.to)))
        .collect();
    if flows.is_empty() {
        return String::new();
    }
    let in_doubt = (results.minds_changed.as_ref()).is_some_and(|minds| minds.in_doubt);
    format!(
        "\nMoves between bands: {}{}.\n",
        flows.join(", "),
        doubt(in_doubt)
    )
}

fn emotions_text(results: &Results) -> String {
    let emotions: Vec<_> = results
        .sentiment
        .emotions
        .iter()
        .filter(|item| item.share.count > 0)
        .map(|item| format!("{} {}", item.emotion.as_str(), item.share.count))
        .collect();
    if emotions.is_empty() {
        return String::new();
    }
    format!(
        "\nEmotions: {}.{}\n",
        emotions.join(", "),
        missing(&responses(&results.sentiment.emotion_responses))
    )
}

fn by_segment_text(decision: &Decision) -> String {
    let mut digits = 1;
    let (prompt, options, segments) = match decision {
        Decision::Choice {
            prompt,
            options,
            segments,
            ..
        } => (prompt, Some(options), segments),
        Decision::Scale {
            prompt,
            segments,
            decimals,
            ..
        } => {
            digits = *decimals as usize;
            (prompt, None, segments)
        }
        Decision::Open { .. } => return String::new(),
    };
    // Without a final poll the counts are 0, which is not that no one chose an option.
    if segments.iter().all(|segment| segment.responses.is_none()) {
        return String::new();
    }
    let mut text = format!("\n{}, by segment:\n", line(prompt));
    for segment in segments {
        let answers = match (options, segment.mean) {
            (Some(options), _) => options
                .iter()
                .zip(&segment.counts)
                .map(|(option, count)| format!("{} {count}", line(&clip(&option.option, OPTION))))
                .collect::<Vec<_>>()
                .join(", "),
            (None, Some(mean)) => format!("mean {mean:.digits$}"),
            (None, None) => "no answers".to_owned(),
        };
        text.push_str(&format!(
            "- {} (n={}): {answers}{}\n",
            line(&segment.segment_name),
            segment.total,
            doubt(segment.total > 0 && segment.responses.is_some_and(|behind| behind.in_doubt))
        ));
    }
    text
}

fn engagement_text(results: &Results) -> String {
    let mut text = format!(
        "\nEngagement: {} posts, {} replies, {} reactions.\n",
        results.engagement.posts, results.engagement.replies, results.engagement.reactions
    );
    for round in &results.engagement.rounds {
        text.push_str(&format!(
            "- Round {}: {} of {} active people took part, {} posts, {} replies, {} agree, {} disagree\n",
            round.round,
            round.participants,
            round.active,
            round.posts,
            round.replies,
            round.agrees,
            round.disagrees
        ));
    }
    text
}

fn voices_text(results: &Results) -> String {
    let mut text = String::new();
    if let Some(gap) = &results.voices.gap {
        text.push_str(&format!(
            "\nSupport among people who posted {}, among everyone {}{}.\n",
            known(&gap.posters),
            known(&gap.everyone),
            doubt(gap.in_doubt)
        ));
    }
    if !results.voices.top.is_empty() {
        let voices = results.voices.top.iter().map(|voice| {
            format!(
                "- weighted share {}, {} replies, {} agree, {} disagree, stance {}: {}, {}",
                percent(voice.share),
                voice.replies,
                voice.agrees,
                voice.disagrees,
                signed(voice.stance),
                voice.name,
                voice.occupation
            )
        });
        text.push_str(&format!("\nMost engaged voices. {}\n", quoted(voices)));
    }
    text
}

fn notable_text(results: &Results) -> String {
    if results.notable_posts.is_empty() {
        return String::new();
    }
    let posts = results.notable_posts.iter().map(|post| {
        let reason = match post.reason {
            core::NotableReason::MostReplies => "most replies",
            core::NotableReason::MostAgreement => "most agreement",
            core::NotableReason::MostDisagreement => "most disagreement",
            core::NotableReason::NextByScore => "next by weighted responses",
        };
        format!(
            "- {reason}, round {}, {} replies, {} agree, {} disagree: {}: {}",
            post.round,
            post.replies,
            post.agrees,
            post.disagrees,
            post.agent_name,
            clip(&post.text, QUOTE)
        )
    });
    format!("\nNotable posts. {}\n", quoted(posts))
}

fn reliability_text(results: &Results) -> String {
    let r = &results.reliability;
    format!(
        "\nReliability: {} of {} people answered, {} of steps failed, mean confidence {}, spread of first answers {}, repeated posts {}, unclear answers {}.\n",
        r.answered,
        r.planned,
        percent(r.failed_call_rate),
        r.mean_confidence.map_or_else(
            || "no data".to_owned(),
            |mean| {
                let in_doubt = r.confidence_responses.is_some_and(|behind| behind.in_doubt);
                format!("{mean:.2}{}", doubt(in_doubt))
            }
        ),
        r.baseline_spread
            .map_or_else(|| "no data".to_owned(), |spread| format!("{spread:.2}")),
        percent(r.repeated_posts),
        r.unclear_answers
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_answers_are_said_and_not_shown_as_a_share() {
        let none = Share::default();
        assert_eq!(known(&none), "no answers");
        assert_eq!(counted(&share(&none)), "no clear answers");
        let people = core::Responses {
            asked: 24,
            clear: 13,
            unclear: 9,
            no_reply: 2,
            not_reached: 0,
            in_doubt: true,
        };
        assert_eq!(
            behind(&responses(&people)),
            "24 asked, 13 clear, 9 unclear, 2 without a reply, so the result is in doubt"
        );
        let stopped = core::Responses {
            clear: 5,
            unclear: 0,
            no_reply: 0,
            asked: 5,
            not_reached: 3,
            in_doubt: true,
        };
        let behind = " People: 5 asked, 5 clear, 0 unclear, 0 without a reply, 3 not asked before the run ended, so the result is in doubt.";
        assert_eq!(missing(&responses(&stopped)), behind);
        let all = core::Responses {
            not_reached: 0,
            in_doubt: false,
            ..stopped
        };
        assert_eq!(missing(&responses(&all)), "");
    }

    /// A change is called no more than it is.
    #[test]
    fn a_change_says_whether_it_is_more_than_noise() {
        let change = |delta, beyond| moved(points(delta), SINCE, beyond);
        let since = "+14 points from before discussion";
        assert_eq!(change(0.14, Some(true)), format!("{since} (beyond noise)"));
        assert_eq!(change(0.14, Some(false)), format!("{since} (may be noise)"));
        assert_eq!(change(0.14, None), format!("{since} (noise not measured)"));
        for nothing in [0.0, 0.004, -0.004] {
            assert_eq!(
                change(nothing, Some(false)),
                "no change from before discussion"
            );
        }
        assert_eq!(moved("-0.0".to_owned(), "", Some(false)), "no change");
        assert_eq!(
            moved("-0.05".to_owned(), "", None),
            "-0.05 (noise not measured)"
        );
    }

    /// First answers stand for a run without rounds, and for one that ended before any.
    #[test]
    fn the_text_says_where_the_numbers_come_from() {
        use SimulationStatus::{Cancelled, Completed, Running};
        assert_eq!(source_text(Completed, 2, FinalSource::Poll), "");
        let whole = source_text(Completed, 0, FinalSource::Baseline);
        assert_eq!(whole, " These are first answers, without a discussion.");
        for (status, source, words) in [
            (
                Cancelled,
                FinalSource::Baseline,
                "ended before the discussion",
            ),
            (Running, FinalSource::Baseline, "has given none yet"),
            (Cancelled, FinalSource::LastRound, "did not happen"),
            (Running, FinalSource::LastRound, "still to come"),
        ] {
            let text = source_text(status, 2, source);
            assert!(text.contains(words), "{text}");
        }
    }
}
