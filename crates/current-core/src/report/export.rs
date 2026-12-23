//! Markdown and JSON files.

use std::fmt::Write as _;

use crate::{
    metrics::{Decision, Quote, Results, Share},
    model::{Simulation, Stage},
    storage::RunData,
    util::one_line,
};

/// `0.417` as `42%`.
pub(crate) fn percent(share: f64) -> String {
    format!("{:.0}%", share * 100.0)
}

fn points(change: Option<f64>) -> String {
    match change.map(|change| (change * 100.0).round()) {
        None => "no discussion".to_owned(),
        Some(0.0) => "no change".to_owned(),
        Some(points) => format!("{points:+.0} points"),
    }
}

fn of(share: &Share) -> String {
    format!(
        "{} of {} ({})",
        share.count,
        share.total,
        percent(share.share)
    )
}

fn interval(share: &Share) -> String {
    format!("{} to {}", percent(share.low), percent(share.high))
}

/// A mean with two decimals, or words when there is nothing to average.
fn mean(value: Option<f64>) -> String {
    value.map_or_else(|| "no data".to_owned(), |value| format!("{value:.2}"))
}

/// Text that is safe inside a table cell.
fn cell(text: &str) -> String {
    one_line(text).replace('|', "\\|")
}

fn quote(out: &mut String, quote: &Quote) {
    let round = quote
        .round
        .map(|round| {
            if round == 0 {
                ", first reaction".to_owned()
            } else {
                format!(", round {round}")
            }
        })
        .unwrap_or_default();
    let _ = writeln!(
        out,
        "> {}\n> ({}{round})\n",
        one_line(&quote.text),
        quote.agent_name
    );
}

fn bullets(out: &mut String, title: &str, items: &[String]) {
    if !items.is_empty() {
        let _ = writeln!(out, "### {title}\n");
        for item in items {
            let _ = writeln!(out, "- {}", one_line(item));
        }
        out.push('\n');
    }
}

/// The whole result as a Markdown document.
pub(crate) fn markdown(simulation: &Simulation, results: &Results) -> String {
    let mut out = format!("# {}\n\n", one_line(&simulation.name));
    if let Some(report) = &results.report {
        let _ = writeln!(out, "**{}**\n\n{}\n", report.headline, report.summary);
    }
    inputs(&mut out, simulation);

    let _ = writeln!(out, "## Results\n");
    if !simulation.proposition.is_empty() {
        let _ = writeln!(out, "Statement: \"{}\"\n", simulation.proposition);
    }
    let _ = writeln!(out, "| Measure | Result | 95% interval |\n|---|---|---|");
    let bands = &results.support.latest;
    for (name, share) in [
        ("Support", &bands.support),
        ("Neutral", &bands.neutral),
        ("Oppose", &bands.oppose),
    ] {
        let _ = writeln!(out, "| {name} | {} | {} |", of(share), interval(share));
    }
    let _ = writeln!(
        out,
        "| Change in support | {} | |",
        points(results.support.change)
    );
    let _ = writeln!(
        out,
        "| Sentiment | {} | |",
        match &results.sentiment.label {
            Some(label) => format!("{label} ({})", mean(results.sentiment.mean)),
            None => mean(None),
        }
    );
    let _ = writeln!(
        out,
        "| Consensus | {} ({:.2}) | |",
        results.consensus.label, results.consensus.score
    );
    let _ = writeln!(
        out,
        "| Polarization | {} ({:.2}) | |",
        results.polarization.label, results.polarization.score
    );
    if let Some(minds) = &results.minds_changed {
        let _ = writeln!(
            out,
            "| Minds changed | {} | {} |",
            of(&minds.changed),
            interval(&minds.changed)
        );
        if let Some(noise) = &minds.noise {
            let _ = writeln!(
                out,
                "| Answer noise | {} | {} |",
                of(noise),
                interval(noise)
            );
        }
        let _ = writeln!(out, "\n{}", minds.note);
    }
    out.push('\n');

    if results.opinion.len() > 1 {
        let _ = writeln!(
            out,
            "### Opinion over the run\n\n| Point | Support | Neutral | Oppose | News |\n|---|---|---|---|---|"
        );
        for point in &results.opinion {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                point.label,
                percent(point.bands.support.share),
                percent(point.bands.neutral.share),
                percent(point.bands.oppose.share),
                cell(&point.events.join(" "))
            );
        }
        out.push('\n');
    }
    for decision in &results.decisions {
        self::decision(&mut out, decision);
    }
    if !results.themes.items.is_empty() {
        let _ = writeln!(out, "## Themes\n");
        for theme in &results.themes.items {
            let _ = writeln!(
                out,
                "### {}\n\n{} Raised by {} writers.{}\n",
                theme.title,
                theme.summary,
                of(&theme.authors),
                theme
                    .lean
                    .map(|lean| format!(" Their mean stance is {lean:+.2}."))
                    .unwrap_or_default()
            );
            for item in &theme.quotes {
                quote(&mut out, item);
            }
        }
    }
    if !results.segments.is_empty() {
        let _ = writeln!(
            out,
            "## Segments\n\n| Segment | People | Support | Sentiment | Top choice |\n|---|---|---|---|---|"
        );
        for segment in &results.segments {
            let support = &segment.bands.support;
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                cell(&segment.name),
                segment.size,
                if segment.counts_only {
                    format!("{} of {}", support.count, support.total)
                } else {
                    of(support)
                },
                mean(segment.sentiment),
                segment
                    .top_decision
                    .as_ref()
                    .map_or_else(|| "No clear winner".to_owned(), |top| cell(&top.option))
            );
        }
        out.push('\n');
    }
    if let Some(report) = &results.report {
        let _ = writeln!(out, "## Findings\n");
        for finding in &report.findings {
            let _ = writeln!(out, "### {}\n\n{}\n", finding.title, finding.detail);
            for item in &finding.evidence {
                quote(&mut out, item);
            }
        }
        bullets(&mut out, "Risks", &report.risks);
        bullets(&mut out, "Recommendations", &report.recommendations);
    }

    let reliability = &results.reliability;
    let usage = &reliability.usage;
    let failed = match usage.steps {
        // From before steps were counted.
        0 => format!("{} steps failed", usage.failed_calls),
        steps => format!("{} of {steps} steps failed", usage.failed_calls),
    };
    let _ = writeln!(
        out,
        "## Reliability\n\n- {} of {} people answered\n- {} model calls, {failed}\n- Mean confidence {}",
        reliability.answered,
        reliability.planned,
        usage.calls,
        reliability
            .mean_confidence
            .map_or_else(|| mean(None), percent)
    );
    for warning in &reliability.warnings {
        let _ = writeln!(out, "- {}", warning.message);
    }
    if let Some(report) = &results.report
        && !report.confidence_note.is_empty()
    {
        let _ = writeln!(out, "\n{}", report.confidence_note);
    }
    let _ = writeln!(out, "\n{}", reliability.caveat);
    out
}

fn inputs(out: &mut String, simulation: &Simulation) {
    let config = &simulation.config;
    let _ = writeln!(
        out,
        "## Setup\n\n- Question: {}",
        one_line(&config.question)
    );
    for factor in &config.factors {
        let _ = writeln!(
            out,
            "- {}: {}",
            one_line(&factor.name),
            one_line(&factor.value)
        );
    }
    let _ = writeln!(
        out,
        "- Population: {} people, {} rounds",
        config.population.size, config.rounds
    );
    for segment in &config.population.segments {
        let _ = writeln!(
            out,
            "- Segment: {} ({}%). {}",
            one_line(&segment.name),
            segment.share,
            one_line(&segment.description)
        );
    }
    for event in &config.events {
        let _ = writeln!(
            out,
            "- News in round {}: {}",
            event.round,
            one_line(&event.content)
        );
    }
    if let Some(model) = &simulation.model {
        let _ = writeln!(out, "- Model: {model}");
    }
    if let Some(seed) = config.seed {
        let _ = writeln!(out, "- Seed: {seed}");
    }
    out.push('\n');
    if !config.context.trim().is_empty() {
        let _ = writeln!(out, "### Background\n\n{}\n", config.context.trim());
    }
}

fn decision(out: &mut String, decision: &Decision) {
    match decision {
        Decision::Choice {
            prompt, options, ..
        } => {
            let _ = writeln!(
                out,
                "### {}\n\n| Option | Result | 95% interval | Change |\n|---|---|---|---|",
                one_line(prompt)
            );
            for option in options {
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} |",
                    cell(&option.option),
                    option
                        .latest
                        .as_ref()
                        .map_or_else(|| "No final poll".to_owned(), of),
                    option.latest.as_ref().map(interval).unwrap_or_default(),
                    if option.latest.is_some() {
                        points(option.change)
                    } else {
                        String::new()
                    }
                );
            }
        }
        Decision::Scale {
            prompt,
            min,
            max,
            mean,
            median,
            baseline_mean,
            answered,
            ..
        } => {
            let show = |value: &Option<f64>| {
                value.map_or_else(|| "no answers".to_owned(), |value| value.to_string())
            };
            if mean.is_none() && baseline_mean.is_some() {
                let _ = writeln!(
                    out,
                    "### {}\n\nOn a scale from {min} to {max}: no final result, first mean {}.",
                    one_line(prompt),
                    show(baseline_mean)
                );
                out.push('\n');
                return;
            }
            let _ = writeln!(
                out,
                "### {}\n\nOn a scale from {min} to {max}: mean {}, median {}, first mean {}. {answered} answers.",
                one_line(prompt),
                show(mean),
                show(median),
                show(baseline_mean)
            );
        }
        Decision::Open {
            prompt,
            groups,
            ungrouped,
            ..
        } => {
            let _ = writeln!(out, "### {}\n", one_line(prompt));
            for group in groups {
                let _ = writeln!(out, "- {}: {}", group.label, of(&group.share));
            }
            if groups.is_empty() {
                for answer in ungrouped {
                    let _ = writeln!(out, "- {}: {}", answer.agent_name, one_line(&answer.text));
                }
            }
        }
    }
    out.push('\n');
}

/// Everything about a run as JSON: setup, results, agents, posts and answers.
pub(crate) fn json(
    simulation: &Simulation,
    results: Option<&Results>,
    data: &RunData,
) -> serde_json::Result<String> {
    let states =
        |stage: Stage| -> Vec<_> { data.states.iter().filter(|s| s.stage == stage).collect() };
    let open: Vec<_> = data
        .open_answers
        .iter()
        .map(|answer| {
            serde_json::json!({
                "outcomeId": answer.outcome_id,
                "agentId": answer.agent_id,
                "text": answer.text,
                "group": answer.group,
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "format": "current.simulation",
        "version": 1,
        "simulation": simulation,
        "results": results,
        "agents": data.agents,
        "follows": data.follows,
        "states": {
            "baseline": states(Stage::Baseline),
            "stability": states(Stage::Stability),
            "rounds": states(Stage::Round),
            "final": states(Stage::Final),
        },
        "posts": data.posts,
        "reactions": data.reactions,
        "openAnswers": open,
    }))
}

/// A file name made from the simulation's name.
pub(crate) fn file_name(simulation: &Simulation, extension: &str) -> String {
    let slug: String = simulation
        .name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let slug: Vec<&str> = slug.split_whitespace().take(8).collect();
    let slug = if slug.is_empty() {
        "simulation".to_owned()
    } else {
        slug.join("-")
    };
    format!("{slug}.{extension}")
}
