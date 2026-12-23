//! Markdown text blocks, and the compact summary they are made from.

use current_core::{self as core, Decision, Results, Share, Simulation, SimulationStatus};

use crate::output::{self, Summary};

/// Said with every result summary.
pub(crate) const BASIS: &str = "Simulated reactions from model-written personas, not a forecast.";

/// Longest quote kept in a summary.
const QUOTE: usize = 240;

pub(crate) fn clip(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}...", text[..end].trim_end()),
        None => text.to_owned(),
    }
}

/// Keeps text from breaking the list it is shown in.
pub(crate) fn line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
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

pub(crate) fn status(status: SimulationStatus) -> &'static str {
    match status {
        SimulationStatus::Draft => "draft",
        SimulationStatus::Running => "running",
        SimulationStatus::Completed => "completed",
        SimulationStatus::Failed => "failed",
        SimulationStatus::Cancelled => "cancelled",
    }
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

fn quote(quote: &core::Quote) -> output::Quote {
    output::Quote {
        name: quote.agent_name.clone(),
        text: clip(&line(&quote.text), QUOTE),
        stance: quote.stance,
    }
}

fn decision(decision: &Decision) -> output::Decision {
    let empty = |kind: &str, prompt: &str| output::Decision {
        kind: kind.to_owned(),
        prompt: prompt.to_owned(),
        options: Vec::new(),
        mean: None,
        median: None,
        change: None,
        min: None,
        max: None,
    };
    match decision {
        Decision::Choice {
            prompt, options, ..
        } => output::Decision {
            options: options
                .iter()
                // No latest value means the final poll did not happen: list nothing
                // instead of repeating the first answers.
                .filter_map(|option| {
                    option.latest.map(|latest| output::OptionResult {
                        option: option.option.clone(),
                        count: latest.count,
                        share: latest.share,
                        change: option.change,
                        example: None,
                    })
                })
                .collect(),
            ..empty("choice", prompt)
        },
        Decision::Scale {
            prompt,
            min,
            max,
            mean,
            median,
            change,
            ..
        } => output::Decision {
            mean: *mean,
            median: *median,
            change: *change,
            min: Some(*min),
            max: Some(*max),
            ..empty("scale", prompt)
        },
        Decision::Open {
            prompt,
            groups,
            ungrouped,
            ..
        } => {
            let grouped = groups.iter().take(5).map(|group| output::OptionResult {
                option: group.label.clone(),
                count: group.share.count,
                share: group.share.share,
                change: None,
                example: group.quotes.first().map(|q| clip(&line(&q.text), QUOTE)),
            });
            let mut options: Vec<_> = grouped.collect();
            if options.is_empty() {
                // Without grouping, show a few answers as they were given.
                options = ungrouped
                    .iter()
                    .take(3)
                    .map(|q| output::OptionResult {
                        option: "Ungrouped answer".to_owned(),
                        count: 1,
                        share: 0.0,
                        change: None,
                        example: Some(clip(&line(&q.text), QUOTE)),
                    })
                    .collect();
            }
            output::Decision {
                options,
                ..empty("open", prompt)
            }
        }
    }
}

pub(crate) fn summary(simulation: &Simulation, results: &Results) -> Summary {
    let latest = &results.support.latest;
    Summary {
        basis: BASIS.to_owned(),
        proposition: simulation.proposition.clone(),
        answered: results.answered,
        planned: results.reliability.planned,
        support: output::Support {
            latest: share(&latest.support),
            change_from_baseline: results.support.change,
            neutral_share: latest.neutral.share,
            oppose_share: latest.oppose.share,
        },
        sentiment: output::Sentiment {
            mean: results.sentiment.mean,
            baseline_mean: results.sentiment.baseline_mean,
            label: results.sentiment.label.clone(),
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
        decisions: results.decisions.iter().map(decision).collect(),
        themes: results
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
        report: results.report.as_ref().map(|report| output::Report {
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
    format!(
        "{} ({} of {}, 95% interval {} to {})",
        percent(share.share),
        share.count,
        share.total,
        percent(share.low),
        percent(share.high)
    )
}

/// The summary as Markdown.
pub(crate) fn summary_text(name: &str, state: SimulationStatus, summary: &Summary) -> String {
    let mut text = format!("## {} ({})\n", line(name), status(state));
    text.push_str(&format!("{}\n", summary.basis));
    if !summary.proposition.is_empty() {
        text.push_str(&format!("\nProposition: {}\n", line(&summary.proposition)));
    }
    let change = summary
        .support
        .change_from_baseline
        .map(|delta| format!(", {} from before discussion", points(delta)))
        .unwrap_or_default();
    text.push_str(&format!(
        "\n- Support: {}{change}. Neutral {}, oppose {}.\n",
        counted(&summary.support.latest),
        percent(summary.support.neutral_share),
        percent(summary.support.oppose_share),
    ));
    text.push_str(&format!(
        "- Sentiment: {} ({:+.2}). Consensus: {} ({:.2}). Polarization: {} ({:.2}).\n",
        summary.sentiment.label.to_lowercase(),
        summary.sentiment.mean,
        summary.consensus.label.to_lowercase(),
        summary.consensus.score,
        summary.polarization.label.to_lowercase(),
        summary.polarization.score,
    ));
    if let Some(minds) = &summary.minds_changed {
        let noise = minds
            .answer_noise
            .as_ref()
            .map(|noise| format!(", answer noise {}", percent(noise.share)))
            .unwrap_or_default();
        text.push_str(&format!(
            "- Minds changed: {} of {}{noise}. {}\n",
            minds.changed.count, minds.changed.total, minds.note
        ));
    }

    if !summary.decisions.is_empty() {
        text.push_str("\n### Decisions\n");
        for decision in &summary.decisions {
            text.push_str(&format!("- {}\n", line(&decision.prompt)));
            if let (Some(mean), Some(min), Some(max)) = (decision.mean, decision.min, decision.max)
            {
                let change = decision
                    .change
                    .map(|change| format!(", {change:+.1} from before discussion"))
                    .unwrap_or_default();
                text.push_str(&format!("  - Mean {mean:.1} on {min} to {max}{change}\n"));
            }
            for option in &decision.options {
                match &option.example {
                    Some(example) => text.push_str(&format!(
                        "  - {} ({}): \"{example}\"\n",
                        line(&option.option),
                        option.count
                    )),
                    None => {
                        let change = option
                            .change
                            .map(|change| format!(", {}", points(change)))
                            .unwrap_or_default();
                        text.push_str(&format!(
                            "  - {}: {} ({}){change}\n",
                            line(&option.option),
                            percent(option.share),
                            option.count
                        ));
                    }
                }
            }
        }
    }
    if !summary.themes.is_empty() {
        text.push_str("\n### Themes\n");
        for theme in &summary.themes {
            text.push_str(&format!(
                "- {} ({} of writers, lean {:+.2})",
                line(&theme.title),
                percent(theme.share),
                theme.lean
            ));
            if let Some(quote) = &theme.quote {
                text.push_str(&format!(": \"{}\" ({})", quote.text, quote.name));
            }
            text.push('\n');
        }
    }
    if !summary.segments.is_empty() {
        text.push_str("\n### Segments\n");
        for segment in &summary.segments {
            let support = if segment.counts_only {
                format!("{} of {}", segment.support.count, segment.support.total)
            } else {
                percent(segment.support.share)
            };
            let top = segment
                .top_decision
                .as_ref()
                .map(|top| format!(", mostly \"{}\"", line(top)))
                .unwrap_or_default();
            text.push_str(&format!(
                "- {} (n={}): support {support}, sentiment {:+.2}{top}\n",
                line(&segment.name),
                segment.size,
                segment.sentiment
            ));
        }
    }
    if !summary.warnings.is_empty() {
        text.push_str("\n### Read with care\n");
        for warning in &summary.warnings {
            text.push_str(&format!("- {warning}\n"));
        }
    }
    if let Some(report) = &summary.report {
        text.push_str(&format!(
            "\n### Report\n{}\n\n{}\n",
            report.headline, report.summary
        ));
        for finding in &report.findings {
            text.push_str(&format!("- {}: {}\n", finding.title, finding.detail));
        }
        for (title, items) in [
            ("Risks", &report.risks),
            ("Next checks", &report.recommendations),
        ] {
            if !items.is_empty() {
                text.push_str(&format!("\n{title}:\n"));
                for item in items {
                    text.push_str(&format!("- {item}\n"));
                }
            }
        }
        text.push_str(&format!("\nConfidence: {}\n", report.confidence_note));
    }
    text
}

/// The parts of the full results that the summary leaves out, briefly.
pub(crate) fn full_text(results: &Results) -> String {
    let mut text = String::from("\n### Opinion over the run\n");
    for point in &results.opinion {
        text.push_str(&format!(
            "- {}: support {}, neutral {}, oppose {}\n",
            point.label,
            percent(point.bands.support.share),
            percent(point.bands.neutral.share),
            percent(point.bands.oppose.share)
        ));
    }
    text.push_str(&format!(
        "\nEngagement: {} posts, {} replies, {} reactions.\n",
        results.engagement.posts, results.engagement.replies, results.engagement.reactions
    ));
    if !results.voices.top.is_empty() {
        let names: Vec<_> = results
            .voices
            .top
            .iter()
            .map(|voice| voice.name.as_str())
            .collect();
        text.push_str(&format!("Most engaged voices: {}.\n", names.join(", ")));
    }
    text.push_str(
        "Every metric, including flows between bands and each agent count, is in `full` of the structured result.\n",
    );
    text
}
