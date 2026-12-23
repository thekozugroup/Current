//! Markdown text blocks, and the compact summary they are made from.

use current_core::{self as core, Decision, Results, Share, Simulation};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::{
    input::{AnswerKind, Status},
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
pub(crate) const CUTS: [usize; 3] = [100, 50, 25];

/// How many bytes a value takes up in an answer.
pub(crate) fn size(value: &impl Serialize) -> usize {
    serde_json::to_string(value).map_or(0, |json| json.len())
}

/// Longest quote kept in a summary.
const QUOTE: usize = 240;

/// How to read the numbers. Said with every result summary.
const LEGEND: &str = "Support is a stance above +0.2, oppose below -0.2, on a scale from -1 to 1. Intervals cover sample size only, not how close personas are to real people.";

/// A mean with its sign.
fn signed(value: Option<f64>) -> String {
    value.map_or_else(|| "no data".to_owned(), |value| format!("{value:+.2}"))
}

pub(crate) fn percent(share: f64) -> String {
    format!("{:.0}%", share * 100.0)
}

/// A difference between shares, in percentage points.
pub(crate) fn points(delta: f64) -> String {
    let value = (delta * 100.0).round();
    let value = if value == 0.0 { 0.0 } else { value };
    format!("{value:+} points")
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
        share: share.share,
        low: share.low,
        high: share.high,
    }
}

fn responses(responses: &core::Responses) -> output::Responses {
    output::Responses {
        asked: responses.asked,
        clear: responses.clear,
        unclear: responses.unclear,
        no_reply: responses.no_reply,
        in_doubt: responses.in_doubt,
    }
}

/// Who is behind a result, in words.
fn behind(responses: &output::Responses) -> String {
    format!(
        "{} asked, {} clear, {} unclear, {} without a reply{}",
        responses.asked,
        responses.clear,
        responses.unclear,
        responses.no_reply,
        if responses.in_doubt { ", in doubt" } else { "" }
    )
}

/// A share of a band, or words when there is no one it could be a share of.
pub(crate) fn known(share: &Share) -> String {
    share
        .known()
        .map_or_else(|| "no answers".to_owned(), percent)
}

fn quote(quote: &core::Quote) -> output::Quote {
    output::Quote {
        name: quote.agent_name.clone(),
        text: clip(&quote.text, QUOTE),
        stance: quote.stance,
    }
}

fn decision(decision: &Decision, polled: bool) -> output::Decision {
    let empty = |kind: AnswerKind, prompt: &str| output::Decision {
        kind,
        prompt: prompt.to_owned(),
        final_answers: polled,
        answered: 0,
        responses: None,
        options: Vec::new(),
        untrusted_groups: Vec::new(),
        mean: None,
        median: None,
        baseline_mean: None,
        change: None,
        min: None,
        max: None,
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
                .map_or(0, |option| option.latest.unwrap_or(option.baseline).total),
            options: options
                .iter()
                .map(|option| output::OptionResult {
                    option: option.option.clone(),
                    count: option.latest.map(|latest| latest.count),
                    share: option.latest.map(|latest| latest.share),
                    baseline_count: Some(option.baseline.count),
                    baseline_share: Some(option.baseline.share),
                    change: option.change,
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
            responses: behind,
            ..
        } => output::Decision {
            responses: behind.as_ref().map(responses),
            final_answers: mean.is_some() || behind.is_some(),
            answered: *answered,
            mean: *mean,
            median: *median,
            baseline_mean: *baseline_mean,
            change: *change,
            min: Some(*min),
            max: Some(*max),
            ..empty(AnswerKind::Scale, prompt)
        },
        Decision::Open {
            prompt,
            groups,
            ungrouped,
            answered,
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
                answered: *answered,
                untrusted_groups: shown,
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
            neutral_share: latest.neutral.share,
            oppose_share: latest.oppose.share,
        },
        sentiment: output::Sentiment {
            mean: results.sentiment.mean,
            baseline_mean: results.sentiment.baseline_mean,
            label: results.sentiment.label.clone(),
            positive_share: results.sentiment.positive.map(|share| share.share),
            neutral_share: results.sentiment.neutral.map(|share| share.share),
            negative_share: results.sentiment.negative.map(|share| share.share),
        },
        consensus: score(&results.consensus),
        polarization: score(&results.polarization),
        minds_changed: results
            .minds_changed
            .as_ref()
            .map(|minds| output::MindsChanged {
                changed: share(&minds.changed),
                answer_noise: minds.noise.as_ref().map(share),
                detectable: minds.detectable,
                note: minds.note.clone(),
            }),
        decisions: results
            .decisions
            .iter()
            .map(|d| decision(d, results.final_source != core::FinalSource::LastRound))
            .collect(),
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
                quote: theme.quotes.first().map(quote),
            })
            .collect(),
        segments: results
            .segments
            .iter()
            .map(|segment| output::SegmentResult {
                name: segment.name.clone(),
                size: segment.size,
                support: share(&segment.bands.support),
                support_change: segment.support_change,
                sentiment: segment.sentiment,
                top_decision: segment.top_decision.as_ref().map(|top| top.option.clone()),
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
        }),
    }
}

fn score(score: &core::Score) -> output::Score {
    output::Score {
        score: score.score,
        label: score.label.clone(),
        note: score.note.clone(),
    }
}

fn counted(share: &output::Share) -> String {
    if share.total == 0 {
        return "no clear answers".to_owned();
    }
    format!(
        "{} ({} of {}, 95% interval {} to {})",
        percent(share.share),
        share.count,
        share.total,
        percent(share.low),
        percent(share.high)
    )
}

/// The outcomes of a summary. Answers in the model's own words are quoted.
fn decisions_text(summary: &Summary) -> String {
    let mut text = String::new();
    for decision in &summary.decisions {
        text.push_str(&format!(
            "- {} ({} answers)\n",
            line(&decision.prompt),
            decision.answered
        ));
        if let Some(responses) = &decision.responses {
            text.push_str(&format!("  - {}\n", behind(responses)));
        }
        if decision.final_answers && decision.answered == 0 {
            text.push_str("  - No clear answers.\n");
            continue;
        }
        if !decision.final_answers {
            text.push_str("  - No final answers: the final poll did not happen.\n");
        }
        if let (Some(min), Some(max)) = (decision.min, decision.max) {
            match (decision.mean, decision.baseline_mean) {
                (Some(mean), _) => {
                    let change = decision
                        .change
                        .map(|change| format!(", {change:+.1} from before discussion"))
                        .unwrap_or_default();
                    text.push_str(&format!("  - Mean {mean:.1} on {min} to {max}{change}\n"));
                }
                (None, Some(mean)) => text.push_str(&format!(
                    "  - Before discussion: mean {mean:.1} on {min} to {max}\n"
                )),
                (None, None) => {}
            }
        }
        if decision.kind == AnswerKind::Open {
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
                        .map(|change| format!(", {}", points(change)))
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
            .map(|finding| format!("- {}: {}", finding.title, finding.detail)),
    );
    lines.extend(report.risks.iter().map(|risk| format!("- Risk: {risk}")));
    let checks = report.recommendations.iter();
    lines.extend(checks.map(|check| format!("- Next check: {check}")));
    lines.push(format!("Confidence: {}", report.confidence_note));
    quoted(lines)
}

/// The summary as Markdown.
pub(crate) fn summary_text(name: &str, state: Status, summary: &Summary) -> String {
    let mut text = format!("## {} ({})\n", line(name), word(state));
    text.push_str(&format!("{} {LEGEND}\n", summary.basis));
    text.push_str(&format!(
        "{} of {} people answered.",
        summary.answered, summary.planned
    ));
    text.push_str(match summary.final_source {
        FinalSource::LastRound => " The final poll did not happen: these numbers come from the last round people took part in.\n",
        FinalSource::Baseline => " These are first answers, without a discussion.\n",
        FinalSource::Poll => "\n",
    });
    if !summary.untrusted_proposition.is_empty() {
        text.push_str(&format!(
            "\nStatement people supported or opposed. {}\n",
            quoted([&summary.untrusted_proposition])
        ));
    }
    let change = summary
        .support
        .change_from_baseline
        .map(|delta| format!(", {} from before discussion", points(delta)))
        .unwrap_or_default();
    let others = match summary.support.latest.total {
        0 => String::new(),
        _ => format!(
            " Neutral {}, oppose {}.",
            percent(summary.support.neutral_share),
            percent(summary.support.oppose_share)
        ),
    };
    text.push_str(&format!(
        "\n- Support: {}{change}.{others} People: {}.\n",
        counted(&summary.support.latest),
        behind(&summary.support.responses)
    ));
    let score = |score: &output::Score| {
        let value = score.score.map(|value| format!(" ({value:.2})"));
        score.label.to_lowercase() + &value.unwrap_or_default()
    };
    text.push_str(&format!(
        "- Sentiment: {}. Consensus: {}. Polarization: {}.\n",
        match &summary.sentiment.label {
            Some(label) => format!(
                "{} ({}; {} positive, {} negative)",
                label.to_lowercase(),
                signed(summary.sentiment.mean),
                percent(summary.sentiment.positive_share.unwrap_or_default()),
                percent(summary.sentiment.negative_share.unwrap_or_default())
            ),
            None => signed(None),
        },
        score(&summary.consensus),
        score(&summary.polarization),
    ));
    if let Some(minds) = &summary.minds_changed {
        let noise = minds
            .answer_noise
            .as_ref()
            .map(|noise| format!(", answer noise {}", percent(noise.share)))
            .unwrap_or_default();
        text.push_str(&format!(
            "- Minds changed: {} of {}{noise}. {}\n",
            minds.changed.count,
            minds.changed.total,
            line(&minds.note)
        ));
    }
    if !summary.decisions.is_empty() {
        text.push_str(&format!("\n### Decisions\n{}", decisions_text(summary)));
    }
    if !summary.untrusted_themes.is_empty() {
        let themes = summary.untrusted_themes.iter().map(|theme| {
            let quote = theme
                .quote
                .as_ref()
                .map(|quote| format!(": “{}” ({})", quote.text, quote.name))
                .unwrap_or_default();
            format!(
                "- {} of writers, lean {}: {}{quote}",
                percent(theme.share),
                signed(theme.lean),
                theme.title
            )
        });
        text.push_str(&format!("\n### Themes\n{}\n", quoted(themes)));
    }
    if !summary.segments.is_empty() {
        text.push_str("\n### Segments\n");
        for segment in &summary.segments {
            let support = if segment.support.total == 0 {
                "no clear answers".to_owned()
            } else if segment.counts_only {
                format!("{} of {}", segment.support.count, segment.support.total)
            } else {
                percent(segment.support.share)
            };
            let top = segment
                .top_decision
                .as_ref()
                .map(|top| format!(", mostly “{}”", line(top)))
                .unwrap_or_default();
            text.push_str(&format!(
                "- {} (n={}): support {support}, sentiment {}{top}\n",
                line(&segment.name),
                segment.size,
                signed(segment.sentiment)
            ));
        }
    }
    if !summary.warnings.is_empty() {
        text.push_str("\n### Read with care\n");
        for warning in &summary.warnings {
            text.push_str(&format!("- {}\n", line(warning)));
        }
    }
    if let Some(report) = &summary.untrusted_report {
        text.push_str(&format!("\n### Report\n{}\n", report_text(report)));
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
            "- {}: support {}, neutral {}, oppose {}, mean stance {}, sentiment {}, consensus {}\n",
            line(&point.label),
            known(&point.bands.support),
            known(&point.bands.neutral),
            known(&point.bands.oppose),
            signed(point.bands.mean_stance),
            signed(point.mean_sentiment),
            (point.consensus.score)
                .map_or_else(|| "no data".to_owned(), |score| format!("{score:.2}")),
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
    format!("\nMoves between bands: {}.\n", flows.join(", "))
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
    format!("\nEmotions: {}.\n", emotions.join(", "))
}

fn by_segment_text(decision: &Decision) -> String {
    let (prompt, options, segments) = match decision {
        Decision::Choice {
            prompt,
            options,
            segments,
            ..
        } => (prompt, Some(options), segments),
        Decision::Scale {
            prompt, segments, ..
        } => (prompt, None, segments),
        Decision::Open { .. } => return String::new(),
    };
    if segments.is_empty() {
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
            (None, Some(mean)) => format!("mean {mean:.1}"),
            (None, None) => "no answers".to_owned(),
        };
        text.push_str(&format!(
            "- {} (n={}): {answers}\n",
            line(&segment.segment_name),
            segment.total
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
            "\nSupport among people who posted {}, among everyone {}.\n",
            percent(gap.posters.share),
            percent(gap.everyone.share)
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
        r.mean_confidence
            .map_or_else(|| "no data".to_owned(), |mean| format!("{mean:.2}")),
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
            "24 asked, 13 clear, 9 unclear, 2 without a reply, in doubt"
        );
    }
}
