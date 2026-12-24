//! The results in words, for the model that writes the report.

use std::fmt::Write as _;

use super::export::{count_of as of, counts, doubt, share, share_doubt};
use crate::{
    figures::{fixed, signed},
    metrics::{self, Decision, FinalSource, Results, WarningKind},
    model::Stage,
    util::quoted,
};

/// Said after a change that answers which only vary could explain.
fn may_be_noise(change: Option<f64>, beyond_noise: Option<bool>) -> &'static str {
    if metrics::may_be_noise(change, beyond_noise) {
        ", may be chance"
    } else {
        ""
    }
}

/// The numbers in words, for the model.
pub(super) fn digest(proposition: &str, r: &Results) -> String {
    let mut text = String::new();
    support(&mut text, proposition, r);
    moods(&mut text, r);
    for item in &r.decisions {
        decision(&mut text, item);
    }
    parts(&mut text, r);
    warnings(&mut text, r);
    text
}

fn positions(bands: &metrics::Bands, verbs: [&str; 3]) -> String {
    if bands.support.total == 0 {
        return "no one took a clear position.".to_owned();
    }
    let [support, neutral, oppose] = verbs;
    format!(
        "{} {support} it, {} {neutral}, {} {oppose} it.",
        of(&bands.support),
        of(&bands.neutral),
        of(&bands.oppose)
    )
}

/// Who is behind a number. Only where it matters, so that a full poll does not cost words.
fn behind(responses: &metrics::Responses) -> String {
    match responses.left_out() {
        0 => String::new(),
        _ => format!(" People behind this: {}.", counts(responses)),
    }
}

/// The statement, and who supported it at the end, at the start and around news.
fn support(text: &mut String, proposition: &str, r: &Results) {
    let _ = writeln!(
        text,
        "Statement: {}\nAt the end: {}",
        quoted(proposition, 300),
        positions(&r.support.latest, ["support", "are neutral", "oppose"])
    );
    if r.support.responses.left_out() > 0 {
        let _ = writeln!(text, "{}", behind(&r.support.responses).trim_start());
    }
    if r.final_source != FinalSource::Baseline {
        let first = &r.support.baseline;
        let _ = writeln!(
            text,
            "At the start: {}",
            positions(first, ["supported", "were neutral", "opposed"])
        );
        rounds(text, r);
    }
    if metrics::may_be_noise(r.support.change, r.support.change_beyond_noise) {
        let _ = writeln!(text, "The change in support since the start may be chance.");
    }
}

/// What each round with news did to the support.
fn rounds(text: &mut String, r: &Results) {
    let mut before = &r.support.baseline.support;
    for point in r.opinion.iter().filter(|p| p.stage == Stage::Round) {
        if !point.events.is_empty() {
            let _ = writeln!(
                text,
                "Round {}: news {}. Support went from {} to {} in that round.",
                point.round,
                quoted(&point.events.join(" "), 240),
                share(before),
                share(&point.bands.support)
            );
        }
        before = &point.bands.support;
    }
}

/// The mood of the whole group, and how many changed their position.
fn moods(text: &mut String, r: &Results) {
    let _ = writeln!(
        text,
        "Mood: {}. Agreement: {}{}. Two camps: {}{}.",
        match (&r.sentiment.label, r.sentiment.mean) {
            (Some(label), Some(mean)) => {
                format!(
                    "{} ({} on a scale from -1 to 1){}",
                    label.to_lowercase(),
                    fixed(mean, 2),
                    doubt(r.sentiment.responses.in_doubt)
                )
            }
            _ => "unknown".to_owned(),
        },
        r.consensus.label.to_lowercase(),
        doubt(r.consensus.score.is_some() && r.consensus.in_doubt),
        r.polarization.label.to_lowercase(),
        doubt(r.polarization.score.is_some() && r.polarization.in_doubt)
    );
    if let Some(minds) = &r.minds_changed {
        let _ = writeln!(
            text,
            "Changed position: {}{}. {}",
            of(&minds.changed),
            share_doubt(&minds.changed, minds.in_doubt),
            minds.note
        );
    }
}

fn decision(text: &mut String, decision: &Decision) {
    match decision {
        Decision::Choice {
            prompt,
            options,
            responses,
            ..
        } => {
            let options: Vec<String> = options
                .iter()
                .filter_map(|o| {
                    Some(format!(
                        "{} {} (first {}{})",
                        quoted(&o.option, 200),
                        of(o.latest.as_ref()?),
                        of(&o.baseline),
                        may_be_noise(o.change, o.change_beyond_noise)
                    ))
                })
                .collect();
            if !options.is_empty() {
                let _ = writeln!(
                    text,
                    "Asked {}: {}.{}",
                    quoted(prompt, 1000),
                    options.join("; "),
                    responses.as_ref().map(behind).unwrap_or_default()
                );
            }
        }
        Decision::Scale {
            prompt,
            min,
            max,
            mean: Some(mean),
            baseline_mean,
            change,
            change_beyond_noise,
            responses,
            ..
        } => {
            let _ = writeln!(
                text,
                "Asked {} from {min} to {max}: mean {mean}, first {}{}.{}",
                quoted(prompt, 1000),
                baseline_mean.map_or_else(|| "unknown".to_owned(), |mean| mean.to_string()),
                may_be_noise(*change, *change_beyond_noise),
                responses.as_ref().map(behind).unwrap_or_default()
            );
        }
        Decision::Scale { .. } => {}
        Decision::Open { prompt, groups, .. } => {
            let groups: Vec<String> = groups
                .iter()
                .take(5)
                .map(|g| format!("{} ({})", quoted(&g.label, 100), g.share.count))
                .collect();
            if !groups.is_empty() {
                let _ = writeln!(
                    text,
                    "Asked {}: {}.",
                    quoted(prompt, 1000),
                    groups.join("; ")
                );
            }
        }
    }
}

/// The segments and the themes.
fn parts(text: &mut String, r: &Results) {
    for segment in &r.segments {
        let _ = writeln!(
            text,
            "Group {}: {} support it{}, mood {}.",
            quoted(&segment.name, 200),
            of(&segment.bands.support),
            share_doubt(&segment.bands.support, segment.responses.in_doubt),
            segment.sentiment.map_or_else(
                || "unknown".to_owned(),
                |mood| fixed(mood, 2) + doubt(segment.sentiment_responses.in_doubt)
            )
        );
    }
    for theme in &r.themes.items {
        let _ = writeln!(
            text,
            "Topic {}: raised by {} writers{}. {}",
            quoted(&theme.title, 100),
            of(&theme.authors),
            theme
                .lean
                .map(|lean| format!(
                    ", who lean {}{}",
                    signed(lean, 2),
                    doubt(theme.lean_in_doubt)
                ))
                .unwrap_or_default(),
            quoted(&theme.summary, 400)
        );
    }
}

fn warnings(text: &mut String, r: &Results) {
    // The report is what is missing here, so that warning says nothing yet.
    let warnings: Vec<&str> = (r.reliability.warnings.iter())
        .filter(|warning| warning.kind != WarningKind::MissingAnalysis)
        .map(|warning| warning.message.as_str())
        .collect();
    if !warnings.is_empty() {
        text.push_str("Warnings about this run:\n");
        for warning in warnings {
            let _ = writeln!(text, "- {}", quoted(warning, 400));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_is_told_which_changes_may_be_noise() {
        assert_eq!(may_be_noise(Some(0.1), Some(false)), ", may be chance");
        for (change, beyond) in [
            (Some(0.1), Some(true)),
            (Some(0.1), None),
            (Some(0.0), Some(false)),
            (None, None),
        ] {
            assert_eq!(may_be_noise(change, beyond), "");
        }
    }
}
