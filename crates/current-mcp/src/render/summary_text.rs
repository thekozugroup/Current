//! The summary as Markdown: one function for each of its sections.
//!
//! Words of a person or a model are quoted. Everything else is this server's.

use current_core::{
    Simulation, SimulationStatus,
    words::{self, fixed, left_out},
};

use super::{
    line,
    numbers::{SINCE, doubt, missing, moved, people, percent, points, signed},
    quoted, warned, word,
};
use crate::{
    input::AnswerKind,
    output::{self, FinalSource, Summary},
};

/// How to read the numbers. Said with every result summary.
const LEGEND: &str = "Support is a stance above +0.2, oppose below -0.2, on a scale from -1 to 1. Intervals cover sample size only, not how close personas are to real people. Noise is how much answers vary when a question is asked twice.";

/// The summary as Markdown, below the reasons not to use it.
pub(crate) fn summary_text(
    simulation: &Simulation,
    summary: &Summary,
    unusable: &[String],
) -> String {
    [
        warned(unusable),
        heading(simulation, summary),
        support(&summary.support),
        moods_and_scores(summary),
        (summary.minds_changed.as_ref()).map_or_else(String::new, minds_changed),
        decisions(simulation, &summary.decisions),
        themes(&summary.untrusted_themes, summary.unsorted_posts),
        segments(&summary.segments),
        read_with_care(&summary.warnings, unusable),
        (summary.untrusted_report.as_ref()).map_or_else(String::new, report),
    ]
    .concat()
}

/// What was run, how to read it, how many answered and what they were asked about.
fn heading(simulation: &Simulation, summary: &Summary) -> String {
    let source = source_text(
        simulation.status,
        simulation.config.rounds,
        summary.final_source,
    );
    let mut text = format!(
        "## {} ({})\n{} {LEGEND}\n{} of {} people answered.{source}\n",
        line(&simulation.name),
        word(simulation.status),
        summary.basis,
        summary.answered,
        summary.planned
    );
    if !summary.untrusted_proposition.is_empty() {
        text.push_str(&format!(
            "\nStatement people supported or opposed. {}\n",
            quoted([&summary.untrusted_proposition])
        ));
    }
    text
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

fn support(support: &output::Support) -> String {
    let change = support
        .change_from_baseline
        .map(|delta| {
            let beyond = support.change_beyond_noise;
            format!(", {}", moved(points(delta), SINCE, beyond))
        })
        .unwrap_or_default();
    let others = match (support.neutral_share, support.oppose_share) {
        (Some(neutral), Some(oppose)) => {
            format!(" Neutral {}, oppose {}.", percent(neutral), percent(oppose))
        }
        _ => String::new(),
    };
    format!(
        "\n- Support: {}{change}.{others} People: {}.\n",
        counted(&support.latest),
        people(&support.responses)
    )
}

/// One line for sentiment, agreement and polarization.
fn moods_and_scores(summary: &Summary) -> String {
    format!(
        "- Sentiment: {}.{} Agreement: {}. Polarization: {}.\n",
        mood(&summary.sentiment, summary.final_source),
        missing(&summary.sentiment.responses),
        score(&summary.consensus),
        score(&summary.polarization),
    )
}

fn mood(mood: &output::Sentiment, source: FinalSource) -> String {
    let Some(label) = &mood.label else {
        return signed(None);
    };
    let before = match (mood.mean, mood.baseline_mean) {
        (Some(now), Some(before)) if source != FinalSource::Baseline => {
            let change = match mood.change_beyond_noise {
                _ if signed(Some(now)) == signed(Some(before)) => "no change",
                Some(true) => "a change of more than chance",
                Some(false) => "the change may be chance",
                None => "noise not measured",
            };
            format!("; {} before discussion, {change}", signed(Some(before)))
        }
        _ => String::new(),
    };
    format!(
        "{} ({}; {} positive, {} negative{before})",
        label.to_lowercase(),
        signed(mood.mean),
        percent(mood.positive_share.unwrap_or_default()),
        percent(mood.negative_share.unwrap_or_default())
    )
}

fn score(score: &output::Score) -> String {
    let value = score.score.map(|value| format!(" ({})", fixed(value, 2)));
    let sure = if score.score.is_some() && score.in_doubt {
        ", in doubt"
    } else {
        ""
    };
    score.label.to_lowercase() + &value.unwrap_or_default() + sure
}

fn minds_changed(minds: &output::MindsChanged) -> String {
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
            let clear = over.low > 0.0 || over.high < 0.0;
            format!(
                ", a difference of {} (95% interval {})",
                words::difference(over.delta * 100.0, 0, clear, " points"),
                words::interval(over.low * 100.0, over.high * 100.0, 0, clear, " points")
            )
        })
        .unwrap_or_default();
    let sure = if minds.in_doubt { ", in doubt" } else { "" };
    format!(
        "- Minds changed: {} of {}{noise}{over}{sure}. {}\n",
        minds.changed.count,
        minds.changed.total,
        line(&minds.note)
    )
}

fn decisions(simulation: &Simulation, decisions: &[output::Decision]) -> String {
    if decisions.is_empty() {
        return String::new();
    }
    let each = decisions.iter().map(|one| decision(simulation, one));
    format!("\n### Decisions\n{}", each.collect::<String>())
}

fn decision(simulation: &Simulation, decision: &output::Decision) -> String {
    let mut text = format!(
        "- {} ({} answers)\n",
        line(&decision.prompt),
        decision
            .answered
            .map_or_else(|| "no final".to_owned(), |answered| answered.to_string())
    );
    if let Some(responses) = &decision.responses {
        text.push_str(&format!("  - {}\n", people(responses)));
    }
    if decision.answered == Some(0) {
        text.push_str("  - No clear answers.\n");
        return text;
    }
    if !decision.final_answers {
        text.push_str(match simulation.status {
            SimulationStatus::Running => "  - No final answers yet.\n",
            _ if simulation.config.rounds == 0 => "  - No final answers: the run ended first.\n",
            _ => "  - No final answers: the final poll did not happen.\n",
        });
    }
    text.push_str(&match decision.kind {
        AnswerKind::Choice => decision.options.iter().map(option).collect(),
        AnswerKind::Scale => scale(decision),
        AnswerKind::Open => open(decision),
    });
    text
}

fn scale(decision: &output::Decision) -> String {
    let (Some(min), Some(max)) = (decision.min, decision.max) else {
        return String::new();
    };
    let decimals = decision.decimals.unwrap_or(1);
    let shown = |mean| fixed(mean, decimals);
    match (decision.mean, decision.baseline_mean) {
        (Some(mean), _) => {
            let change = decision
                .change
                .map(|change| {
                    let amount = words::signed(change, decimals);
                    format!(", {}", moved(amount, SINCE, decision.change_beyond_noise))
                })
                .unwrap_or_default();
            format!("  - Mean {} on {min} to {max}{change}\n", shown(mean))
        }
        (None, Some(mean)) => {
            format!(
                "  - Before discussion: mean {} on {min} to {max}\n",
                shown(mean)
            )
        }
        (None, None) => String::new(),
    }
}

/// The groups of an open question, in the words of the model.
fn open(decision: &output::Decision) -> String {
    let mut text = String::new();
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
    text
}

fn option(option: &output::OptionResult) -> String {
    let final_answers = option.share.zip(option.count);
    let first_answers = option.baseline_share.zip(option.baseline_count);
    let numbers = if let Some((share, count)) = final_answers {
        let change = option
            .change
            .map(|change| {
                let beyond = option.change_beyond_noise;
                format!(", {}", moved(points(change), "", beyond))
            })
            .unwrap_or_default();
        format!("{} ({count}){change}", percent(share))
    } else if let Some((share, count)) = first_answers {
        format!("before discussion {} ({count})", percent(share))
    } else {
        "no data".to_owned()
    };
    format!("  - {}: {numbers}\n", line(&option.option))
}

fn themes(themes: &[output::Theme], unsorted_posts: u32) -> String {
    if themes.is_empty() {
        return String::new();
    }
    let themes = themes.iter().map(|theme| {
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
    let left_out = match unsorted_posts {
        0 => String::new(),
        1 => "1 post could not be sorted, and these shares leave it out.\n".to_owned(),
        posts => format!("{posts} posts could not be sorted, and these shares leave them out.\n"),
    };
    format!("\n### Themes\n{left_out}{}\n", quoted(themes))
}

fn segments(segments: &[output::SegmentResult]) -> String {
    if segments.is_empty() {
        return String::new();
    }
    let each: String = segments.iter().map(segment).collect();
    format!("\n### Segments\n{each}")
}

pub(super) fn segment(segment: &output::SegmentResult) -> String {
    let support = match segment.support.share {
        None => "no clear answers".to_owned(),
        Some(_) if segment.counts_only => {
            format!("{} of {}", segment.support.count, segment.support.total)
        }
        Some(share) => percent(share),
    };
    let sure = doubt(segment.top_decision_in_doubt == Some(true));
    let top = match &segment.top_decision {
        Some(top) => format!(", most chosen “{}”{sure}", line(top)),
        None if segment.top_decision_tied => format!(", most chosen: a tie{sure}"),
        None => String::new(),
    };
    format!(
        "- {} (n={}): support {support}{}, sentiment {}{}{top}\n",
        line(&segment.name),
        segment.size,
        doubt(segment.support.share.is_some() && segment.responses.in_doubt),
        signed(segment.sentiment),
        doubt(segment.sentiment.is_some() && segment.sentiment_responses.in_doubt),
    )
}

/// The warnings that do not stand above everything already.
fn read_with_care(warnings: &[String], unusable: &[String]) -> String {
    let others: String = warnings
        .iter()
        .filter(|warning| !unusable.contains(warning))
        .map(|warning| format!("- {}\n", line(warning)))
        .collect();
    if others.is_empty() {
        return others;
    }
    format!("\n### Read with care\n{others}")
}

fn report(report: &output::Report) -> String {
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
    let left_out = left_out(report.left_out).map_or_else(String::new, |note| format!("{note}\n"));
    format!("\n### Report\n{left_out}{}\n", quoted(lines))
}

#[cfg(test)]
mod tests {
    use current_core::Share;

    use super::*;
    use crate::render::share;

    #[test]
    fn a_share_of_nobody_is_said_and_not_shown() {
        assert_eq!(counted(&share(&Share::default())), "no clear answers");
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
