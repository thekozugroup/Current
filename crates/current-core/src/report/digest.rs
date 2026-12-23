//! The results in words, for the model that writes the report.

use std::fmt::Write as _;

use super::export::{counts, share};
use crate::{
    metrics::{self, Decision, FinalSource, Results, WarningKind},
    model::Stage,
    util::quoted,
};

/// Said after a change that answers which only vary could explain.
fn may_be_noise(change: Option<f64>, beyond_noise: Option<bool>) -> &'static str {
    match (change, beyond_noise) {
        (Some(change), Some(false)) if change != 0.0 => ", may be noise",
        _ => "",
    }
}

/// The numbers in words, for the model.
pub(super) fn digest(proposition: &str, r: &Results) -> String {
    let mut text = String::new();
    let of = |share: &metrics::Share| match share.total {
        0 => "no clear answers".to_owned(),
        total => format!("{} of {total}", share.count),
    };
    let positions = |bands: &metrics::Bands, verbs: [&str; 3]| {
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
    };
    let _ = writeln!(
        text,
        "Statement: {}\nAt the end: {}",
        quoted(proposition, 300),
        positions(&r.support.latest, ["support", "are neutral", "oppose"])
    );
    // Only where it matters, so that a full poll does not cost words.
    let behind = |responses: &metrics::Responses| match responses.left_out() {
        0 => String::new(),
        _ => format!(" People behind this: {}.", counts(responses)),
    };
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
        let mut before = &first.support;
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
    if !may_be_noise(r.support.change, r.support.change_beyond_noise).is_empty() {
        let _ = writeln!(text, "The change in support since the start may be noise.");
    }
    let _ = writeln!(
        text,
        "Mood: {}. Agreement: {}. Two camps: {}.",
        match (&r.sentiment.label, r.sentiment.mean) {
            (Some(label), Some(mean)) => {
                format!(
                    "{} ({mean:.2} on a scale from -1 to 1)",
                    label.to_lowercase()
                )
            }
            _ => "unknown".to_owned(),
        },
        r.consensus.label.to_lowercase(),
        r.polarization.label.to_lowercase()
    );
    if let Some(minds) = &r.minds_changed {
        let _ = writeln!(
            text,
            "Changed position: {}. {}",
            of(&minds.changed),
            minds.note
        );
    }
    for decision in &r.decisions {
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
    for segment in &r.segments {
        let _ = writeln!(
            text,
            "Group {}: {} support it, mood {}.",
            quoted(&segment.name, 200),
            of(&segment.bands.support),
            segment
                .sentiment
                .map_or_else(|| "unknown".to_owned(), |mood| format!("{mood:.2}"))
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
                .map(|lean| format!(", who lean {lean:+.2}"))
                .unwrap_or_default(),
            quoted(&theme.summary, 400)
        );
    }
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
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_is_told_which_changes_may_be_noise() {
        assert_eq!(may_be_noise(Some(0.1), Some(false)), ", may be noise");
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
