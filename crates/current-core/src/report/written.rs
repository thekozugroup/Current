//! The written report. The model gets the computed numbers and real posts, and its
//! evidence has to point at those posts.

use std::fmt::Write as _;

use serde_json::Value;

use super::{
    Finding, Report,
    export::{counts, share},
    themes::note,
};
use crate::{
    engine::{
        Run, STEADY, Stop,
        prompts::{Prompt, QUOTED},
    },
    metrics::{self, Decision, FinalSource, Quote, Results},
    model::{Phase, SimulationConfig, SimulationStatus, Stage},
    util::{clip, one_line, quoted},
};

/// Writes the report from the stored run. A failure is noted and does not end the run.
pub(crate) async fn run(run: &Run, proposition: &str) -> Result<(), Stop> {
    run.begin(Phase::Report, 1, "Writing the report")?;
    let data = run.store.run_data(&run.id)?;
    let Some(results) = metrics::compute(&run.id, SimulationStatus::Running, &data) else {
        return Ok(());
    };
    let quotes = quotes(&results);
    let prompt = prompt(&run.config, proposition, &results, &quotes);
    match run
        .call(prompt, STEADY, 4096, |value| read(value, &quotes))
        .await
    {
        Ok(report) => run.writer().report(&report)?,
        Err(error) => note(
            run,
            Phase::Report,
            "The report could not be written.",
            error,
        )?,
    }
    Ok(())
}

/// Posts the report may cite: up to three per theme.
fn quotes(results: &Results) -> Vec<Quote> {
    let mut quotes: Vec<Quote> = Vec::new();
    for theme in &results.themes.items {
        for quote in &theme.quotes {
            if !quotes.iter().any(|known| known.post_id == quote.post_id) {
                quotes.push(quote.clone());
            }
        }
    }
    quotes.truncate(18);
    quotes
}

/// Said after a change that answers which only vary could explain.
fn may_be_noise(change: Option<f64>, beyond_noise: Option<bool>) -> &'static str {
    match (change, beyond_noise) {
        (Some(change), Some(false)) if change != 0.0 => ", may be noise",
        _ => "",
    }
}

/// The numbers in words, for the model.
fn digest(proposition: &str, r: &Results) -> String {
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
    text
}

fn prompt(
    config: &SimulationConfig,
    proposition: &str,
    results: &Results,
    quotes: &[Quote],
) -> Prompt {
    let mut user = format!(
        "{QUOTED}\n\nQuestion behind the simulation: {}\n\nResults:\n{}",
        quoted(&config.question, 2_000),
        digest(proposition, results)
    );
    if !quotes.is_empty() {
        user.push_str("\nPosts you can cite:\n");
        for (index, quote) in quotes.iter().enumerate() {
            let _ = writeln!(
                user,
                "p{} {}: {}",
                index + 1,
                quote.agent_name,
                quoted(&quote.text, 220)
            );
        }
    }
    user.push_str(
        r#"
Write a report on how these simulated people reacted.
Rules:
- Write in the past tense about "the simulated group". Never say what real people will do.
- Use only the numbers above. Do not invent any.
- Plain words. No exclamation marks.
Keys, in this order:
- "headline": the answer to the question in at most 14 words
- "summary": three or four sentences
- "findings": 3 to 5 items, each with "title" (one short sentence), "detail" (one to three sentences) and "evidence" (list of posts such as "p2")
- "risks": 2 to 4 short sentences on what could go wrong
- "recommendations": 2 to 4 short sentences on what to change or check with real people
- "confidenceNote": one or two sentences on how far to trust this run

Shape:
{"headline": "...", "summary": "...", "findings": [{"title": "...", "detail": "...", "evidence": ["p2"]}], "risks": ["..."], "recommendations": ["..."], "confidenceNote": "..."}"#,
    );
    (
        "You write short, careful research reports. Reply with one JSON object and nothing else."
            .to_owned(),
        user,
    )
}

fn read(value: &Value, quotes: &[Quote]) -> Result<Report, String> {
    let text = |value: &Value, max| {
        value
            .as_str()
            .map(|text| clip(&one_line(text), max))
            .filter(|text| !text.is_empty() && text != "...")
    };
    let required = |key: &str, max| {
        text(&value[key], max).ok_or_else(|| format!("the key \"{key}\" is missing"))
    };
    let lines = |key: &str| -> Vec<String> {
        value[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| text(item, 400).or_else(|| text(&item["title"], 400)))
            .take(6)
            .collect()
    };
    let findings: Vec<Finding> = value["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            Some(Finding {
                title: text(&item["title"], 200).or_else(|| text(item, 200))?,
                detail: text(&item["detail"], 800).unwrap_or_default(),
                evidence: item["evidence"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|id| {
                        let number: usize =
                            id.as_str()?.trim().trim_start_matches('p').parse().ok()?;
                        quotes.get(number.checked_sub(1)?).cloned()
                    })
                    .take(4)
                    .collect(),
            })
        })
        .take(6)
        .collect();
    if findings.is_empty() {
        return Err("the key \"findings\" with at least one \"title\" is missing".to_owned());
    }
    Ok(Report {
        headline: required("headline", 160)?,
        summary: required("summary", 1500)?,
        findings,
        risks: lines("risks"),
        recommendations: lines("recommendations"),
        confidence_note: text(&value["confidenceNote"], 600)
            .or_else(|| text(&value["confidence_note"], 600))
            .unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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

    #[test]
    fn evidence_must_point_at_real_posts() {
        let quotes = vec![Quote {
            agent_id: "a".into(),
            agent_name: "Ada".into(),
            text: "Fine.".into(),
            post_id: Some("x".into()),
            round: Some(1),
            stance: Some(0.5),
        }];
        let report = read(
            &json!({
                "headline": "H", "summary": "S",
                "findings": [{"title": "T", "detail": "D", "evidence": ["p1", "p7", "zz"]}],
                "risks": ["R", ""]
            }),
            &quotes,
        )
        .unwrap();
        assert_eq!(report.findings[0].evidence, quotes);
        assert_eq!(report.risks, ["R"]);
        assert!(read(&json!({"headline": "H", "summary": "S"}), &quotes).is_err());
    }
}
