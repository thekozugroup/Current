//! The written report. The model gets the computed numbers and real posts. Its evidence has
//! to point at those posts, and it may state no number that it was not given: it is asked
//! once more when it does, and what is still wrong then is left out.

use std::fmt::Write as _;

use serde_json::Value;

use super::{
    Finding, Report,
    digest::digest,
    numbers::{Known, sentences},
    themes::note,
};
use crate::{
    engine::{
        Run, STEADY, Stop,
        prompts::{Prompt, QUOTED},
    },
    metrics::{self, Decision, Quote, Results},
    model::{Phase, SimulationConfig, SimulationStatus, Stage},
    providers::json::{Gap, Reading},
    util::{clip, one_line, quoted},
};

/// Writes the report from the stored run. A failure is noted and does not end the run.
pub(crate) async fn run(run: &Run, proposition: &str) -> Result<(), Stop> {
    run.begin(Phase::Report, 1, "Writing the report")?;
    let data = run.store.run_data(&run.id)?;
    // As the reader will see it, with the warnings a finished run has.
    let Some(results) = metrics::compute(&run.id, SimulationStatus::Completed, &data) else {
        return Ok(());
    };
    let quotes = quotes(&results);
    let digest = digest(proposition, &results);
    let known = known(&run.config, &results, &digest, &quotes);
    let prompt = prompt(&run.config, &digest, &quotes);
    let draft = run
        .call_until_clear(prompt, STEADY, 4096, |value, _| {
            read(value, &quotes).map(|report| Draft::new(report, &known))
        })
        .await;
    let failed = "The report could not be written.";
    match draft {
        Ok(draft) => match checked(draft.report, &known, &results) {
            Some(report) => {
                run.save(|writer| writer.report(&report)).await?;
                if let Some(note) = report.left_out_note() {
                    run.note(Phase::Report, note.into()).await?;
                }
            }
            None => {
                let failure = format!(
                    "{failed} The model stated numbers that the results do not have: {}.",
                    draft.unknown.join(", ")
                );
                run.note(Phase::Report, failure.into()).await?;
            }
        },
        Err(error) => note(run, Phase::Report, failed, error).await?,
    }
    Ok(())
}

/// A report as the model wrote it, with the numbers in it that nobody gave it.
#[derive(Debug)]
struct Draft {
    report: Report,
    unknown: Vec<String>,
}

impl Draft {
    fn new(report: Report, known: &Known) -> Self {
        let findings = (report.findings.iter()).flat_map(|f| [&f.title, &f.detail]);
        let mut unknown: Vec<String> = Vec::new();
        for text in [&report.headline, &report.summary, &report.confidence_note]
            .into_iter()
            .chain(findings)
            .chain(&report.risks)
            .chain(&report.recommendations)
        {
            for number in known.unknown_in(text) {
                if !unknown.contains(&number) {
                    unknown.push(number);
                }
            }
        }
        unknown.truncate(12);
        Self { report, unknown }
    }
}

impl Reading for Draft {
    fn unclear(&self) -> Option<Gap> {
        (!self.unknown.is_empty()).then(|| Gap {
            reason: format!(
                "it states numbers that are not in the results: {}. Use only the numbers given above, or none",
                self.unknown.join(", ")
            ),
            // The whole report again: a sentence can lean on the one before it.
            keys: Vec::new(),
        })
    }

    fn join(self, second: Self) -> Self {
        if second.unknown.len() > self.unknown.len() {
            self
        } else {
            second
        }
    }
}

/// What the report may state: the numbers in the prompt, and the changes between them.
fn known(config: &SimulationConfig, r: &Results, digest: &str, quotes: &[Quote]) -> Known {
    let mut known = Known::new(
        &format!("{} {} {digest}", config.question, config.population.size),
        config.rounds,
    );
    for quote in quotes {
        known.mentioned(&quote.text);
    }
    let pair = |share: &metrics::Share| (share.count, share.total);
    let (first, last) = (&r.support.baseline, &r.support.latest);
    for (first, last) in [
        (&first.support, &last.support),
        (&first.neutral, &last.neutral),
        (&first.oppose, &last.oppose),
    ] {
        known.moved(pair(first), pair(last));
    }
    let mut before = &first.support;
    for point in r.opinion.iter().filter(|p| p.stage == Stage::Round) {
        known.moved(pair(before), pair(&point.bands.support));
        before = &point.bands.support;
    }
    for decision in &r.decisions {
        match decision {
            Decision::Choice { options, .. } => {
                for option in options {
                    if let Some(latest) = &option.latest {
                        known.moved(pair(&option.baseline), pair(latest));
                    }
                }
            }
            // Rounded once, so it can differ from that of the two rounded means.
            Decision::Scale {
                change: Some(change),
                ..
            } => known.changed(*change),
            _ => {}
        }
    }
    known
}

/// Leaves out every sentence with a number that is not known. `None` when no finding is left.
fn checked(mut report: Report, known: &Known, results: &Results) -> Option<Report> {
    let mut left_out = 0;
    let mut clean = |text: &mut String| {
        let all = sentences(text);
        let good: Vec<&str> = (all.iter().copied())
            .filter(|sentence| known.unknown_in(sentence).is_empty())
            .collect();
        if good.len() < all.len() {
            left_out += all.len() - good.len();
            *text = good.join(" ");
        }
    };
    clean(&mut report.headline);
    clean(&mut report.summary);
    clean(&mut report.confidence_note);
    for finding in &mut report.findings {
        clean(&mut finding.title);
        clean(&mut finding.detail);
    }
    for line in report.risks.iter_mut().chain(&mut report.recommendations) {
        clean(line);
    }
    // Details without their finding would hang in the air.
    report.findings.retain(|finding| {
        if finding.title.is_empty() {
            left_out += sentences(&finding.detail).len();
        }
        !finding.title.is_empty()
    });
    report.risks.retain(|line| !line.is_empty());
    report.recommendations.retain(|line| !line.is_empty());
    for text in [&mut report.headline, &mut report.summary] {
        if text.is_empty() {
            *text = outcome(results);
        }
    }
    report.left_out = u32::try_from(left_out).unwrap_or(u32::MAX);
    (!report.findings.is_empty()).then_some(report)
}

/// The result in one line, in Current's words.
fn outcome(results: &Results) -> String {
    let support = &results.support.latest.support;
    if support.total == 0 {
        return "No one took a clear position.".to_owned();
    }
    format!(
        "{} of {} people with a clear position supported the statement.",
        support.count, support.total
    )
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

fn prompt(config: &SimulationConfig, digest: &str, quotes: &[Quote]) -> Prompt {
    let mut user = format!(
        "{QUOTED}\n\nQuestion behind the simulation: {}\n\nResults:\n{digest}",
        quoted(&config.question, 2_000)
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
- Use only the numbers above, exactly as they are. Do not invent, estimate or add up any.
- Findings that a warning puts in doubt, or that rest on a number marked "in doubt", have to say so.
- Plain words. No exclamation marks.
Keys, in this order:
- "headline": the answer to the question in at most 14 words
- "summary": three or four sentences
- "findings": 3 to 5 items, each with "title" (one short sentence), "detail" (one to three sentences) and "evidence" (list of posts such as "p2")
- "risks": 2 to 4 short sentences on what could go wrong
- "recommendations": 2 to 4 short sentences on what to change or check with real people
- "confidenceNote": one or two sentences on how far to trust this run, with the warnings that matter most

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
        left_out: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
