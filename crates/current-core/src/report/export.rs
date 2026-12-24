//! Markdown and JSON files.

use std::{cell::Cell, fmt::Write as _};

use super::escape::{paragraphs, text};
use crate::{
    figures::{fixed, no_points, percent, points, signed},
    metrics::{
        Decision, FinalSource, NotableReason, Quote, Responses, Results, SegmentAnswer,
        SegmentResult, Share, may_be_noise,
    },
    model::{Simulation, Stage},
    storage::RunData,
};

/// A share, or words when there is no one behind it.
pub fn share(share: &Share) -> String {
    share
        .known()
        .map_or_else(|| "no answers".to_owned(), percent)
}

/// A change since the first answers. Without a discussion there is nothing to compare, and
/// without clear answers on one side there is no change either. `beyond_noise` is false when
/// answers that only vary could explain it.
fn change(change: Option<f64>, beyond_noise: Option<bool>, source: FinalSource) -> String {
    match change {
        None if source == FinalSource::Baseline => "no discussion".to_owned(),
        None => "no answers".to_owned(),
        // What rounds to nothing is shown as nothing.
        Some(change) if no_points(change) => "no change".to_owned(),
        Some(change) if beyond_noise == Some(false) => {
            format!("{} (may be chance)", points(change))
        }
        Some(change) => points(change),
    }
}

/// How many of how many.
pub(super) fn count_of(share: &Share) -> String {
    match share.total {
        0 => "no clear answers".to_owned(),
        total => format!("{} of {total}", share.count),
    }
}

fn of(share: &Share) -> String {
    match share.total {
        0 => count_of(share),
        _ => format!("{} ({})", count_of(share), percent(share.share)),
    }
}

fn interval(share: &Share) -> String {
    if share.total == 0 {
        return String::new();
    }
    format!("{} to {}", percent(share.low), percent(share.high))
}

/// Said after a number that people without a clear answer could change.
pub fn doubt(in_doubt: bool) -> &'static str {
    if in_doubt { " (in doubt)" } else { "" }
}

/// Whether a share is in doubt. Without anyone behind it there is nothing to doubt.
fn is_doubted(share: &Share, in_doubt: bool) -> bool {
    share.total > 0 && in_doubt
}

/// [`doubt`] for a share.
pub(super) fn share_doubt(share: &Share, in_doubt: bool) -> &'static str {
    doubt(is_doubted(share, in_doubt))
}

/// Puts [`doubt`] after numbers, and keeps in mind whether one needed it. The text cannot tell:
/// somebody may have written the same words.
#[derive(Default)]
struct Doubts(Cell<bool>);

impl Doubts {
    fn mark(&self, in_doubt: bool) -> &'static str {
        self.0.set(self.0.get() || in_doubt);
        doubt(in_doubt)
    }

    fn mark_share(&self, share: &Share, in_doubt: bool) -> &'static str {
        self.mark(is_doubted(share, in_doubt))
    }

    /// A share with its mark.
    fn share(&self, share: &Share, in_doubt: bool) -> String {
        of(share) + self.mark_share(share, in_doubt)
    }

    /// The same for a mean.
    fn mean(&self, value: Option<f64>, in_doubt: bool) -> String {
        mean(value) + self.mark(value.is_some() && in_doubt)
    }
}

/// Who is behind a result, in words.
pub fn counts(responses: &Responses) -> String {
    format!(
        "{} asked, {} clear, {} unclear, {} without a reply{}{}",
        responses.asked,
        responses.clear,
        responses.unclear,
        responses.no_reply,
        match responses.not_reached {
            0 => String::new(),
            late => format!(", {late} not asked before the run ended"),
        },
        if responses.in_doubt && responses.clear == 0 {
            ", so there is no result"
        } else if responses.in_doubt {
            ", so the result is in doubt"
        } else {
            ""
        }
    )
}

/// Lines that say how many people are behind a result and behind the first answers.
fn answers(
    out: &mut String,
    source: FinalSource,
    latest: Option<&Responses>,
    baseline: Option<&Responses>,
) {
    let last = match source {
        FinalSource::Poll => "Answers in the final poll",
        FinalSource::LastRound => "Last known views",
        FinalSource::Baseline => "Answers",
    };
    let baseline = baseline.filter(|_| source != FinalSource::Baseline);
    let lines: Vec<String> = [(last, latest), ("First answers", baseline)]
        .into_iter()
        .filter_map(|(name, responses)| Some(format!("{name}: {}.", counts(responses?))))
        .collect();
    if !lines.is_empty() {
        let _ = writeln!(out, "\n{}", lines.join(" "));
    }
}

/// A mean with two decimals, or words when there is nothing to average.
fn mean(value: Option<f64>) -> String {
    value.map_or_else(|| "no data".to_owned(), |value| fixed(value, 2))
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
        text(&quote.text),
        text(&quote.agent_name)
    );
}

/// Who wrote what, under the parts a model wrote.
const WRITTEN: &str = "The model wrote this summary, the findings and the names of themes and groups. Current computed the numbers in the tables.";

/// What the mark of [`doubt`] means, once below everything.
const DOUBT: &str =
    "“In doubt” means that the people without a clear answer could change the number.";

fn bullets(out: &mut String, title: &str, items: &[String]) {
    if !items.is_empty() {
        let _ = writeln!(out, "### {title}\n");
        for item in items {
            let _ = writeln!(out, "- {}", text(item));
        }
        out.push('\n');
    }
}

/// The whole result as a Markdown document.
pub(crate) fn markdown(simulation: &Simulation, results: &Results) -> String {
    let mut out = format!("# {}\n\n", text(&simulation.name));
    let doubts = Doubts::default();
    summary(&mut out, results);
    inputs(&mut out, simulation);
    measures(&mut out, simulation, results, &doubts);
    opinion(&mut out, results, &doubts);
    for item in &results.decisions {
        decision(&mut out, item, results.final_source);
    }
    themes(&mut out, results, &doubts);
    segments(&mut out, results, &doubts);
    voices(&mut out, results);
    findings(&mut out, results);
    reliability(&mut out, results, &doubts);
    if doubts.0.get() {
        let _ = writeln!(out, "\n{DOUBT}");
    }
    out
}

/// Warnings that forbid using the result, then the report in short.
fn summary(out: &mut String, results: &Results) {
    // Above every number, the ones in the summary included.
    for warning in results.reliability.warnings.iter().filter(|w| w.unusable) {
        let _ = writeln!(out, "**{}**\n", text(&warning.message));
    }
    if let Some(report) = &results.report {
        let _ = writeln!(
            out,
            "**{}**\n\n{}\n\n{WRITTEN}\n",
            text(&report.headline),
            text(&report.summary)
        );
    }
}

/// The numbers for the whole group.
fn measures(out: &mut String, simulation: &Simulation, results: &Results, doubts: &Doubts) {
    let _ = writeln!(out, "## Results\n");
    if !simulation.proposition.is_empty() {
        let _ = writeln!(out, "Statement: “{}”\n", text(&simulation.proposition));
    }
    let _ = writeln!(out, "| Measure | Result | 95% interval |\n|---|---|---|");
    let bands = &results.support.latest;
    for (name, share) in [
        ("Support", &bands.support),
        ("Neutral", &bands.neutral),
        ("Oppose", &bands.oppose),
    ] {
        let _ = writeln!(
            out,
            "| {name} | {} | {} |",
            doubts.share(share, results.support.responses.in_doubt),
            interval(share)
        );
    }
    let _ = writeln!(
        out,
        "| Change in support | {} | |",
        change(
            results.support.change,
            results.support.change_beyond_noise,
            results.final_source
        )
    );
    mood(out, results, doubts);
    minds_changed(out, results, doubts);
    answers(
        out,
        results.final_source,
        Some(&results.support.responses),
        Some(&results.support.baseline_responses),
    );
    let feelings = &results.sentiment.responses;
    if feelings.left_out() > 0 {
        let _ = writeln!(out, "\nSentiment: {}.", counts(feelings));
    }
    out.push('\n');
}

/// Rows for the mood, and for how much people agree.
fn mood(out: &mut String, results: &Results, doubts: &Doubts) {
    let moods = &results.sentiment;
    let in_doubt = moods.responses.in_doubt;
    let _ = writeln!(
        out,
        "| Sentiment | {} | |",
        match &moods.label {
            Some(label) => format!("{label} ({}){}", mean(moods.mean), doubts.mark(in_doubt)),
            None => mean(None),
        }
    );
    for (name, share) in [
        ("positive", &moods.positive),
        ("neutral", &moods.neutral),
        ("negative", &moods.negative),
    ] {
        if let Some(share) = share {
            let _ = writeln!(
                out,
                "| Sentiment: {} | {} | {} |",
                name,
                doubts.share(share, in_doubt),
                interval(share)
            );
        }
    }
    for (name, score) in [
        ("Agreement", &results.consensus),
        ("Polarization", &results.polarization),
    ] {
        let value = score
            .score
            .map(|value| format!(" ({}){}", fixed(value, 2), doubts.mark(score.in_doubt)))
            .unwrap_or_default();
        let _ = writeln!(out, "| {name} | {}{value} | |", score.label);
    }
}

/// Rows for how many changed their position, and what that means.
fn minds_changed(out: &mut String, results: &Results, doubts: &Doubts) {
    if let Some(minds) = &results.minds_changed {
        let _ = writeln!(
            out,
            "| Minds changed | {} | {} |",
            doubts.share(&minds.changed, minds.in_doubt),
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
    } else if results.final_source != FinalSource::Baseline {
        let _ = writeln!(out, "| Minds changed | no answers | |");
    }
}

/// The positions after each step of the run.
fn opinion(out: &mut String, results: &Results, doubts: &Doubts) {
    if results.opinion.len() <= 1 {
        return;
    }
    let _ = writeln!(
        out,
        "### Opinion over the run\n\n| Point | Support | Neutral | Oppose | Agreement | News |\n|---|---|---|---|---|---|"
    );
    for point in &results.opinion {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} |",
            text(&point.label),
            share(&point.bands.support)
                + doubts.mark_share(&point.bands.support, point.responses.in_doubt),
            share(&point.bands.neutral),
            share(&point.bands.oppose),
            point.consensus.score.map_or_else(
                || "no answers".to_owned(),
                |score| fixed(score, 2) + doubts.mark(point.consensus.in_doubt)
            ),
            text(&point.events.join(" "))
        );
    }
    out.push('\n');
}

/// What people wrote about.
fn themes(out: &mut String, results: &Results, doubts: &Doubts) {
    if !results.themes.items.is_empty() {
        let _ = writeln!(out, "## Themes\n");
        for theme in &results.themes.items {
            let _ = writeln!(
                out,
                "### {}\n\n{} Raised by {} writers.{}\n",
                text(&theme.title),
                text(&theme.summary),
                of(&theme.authors),
                theme
                    .lean
                    .map(|lean| format!(
                        " Their mean stance is {}{}.",
                        signed(lean, 2),
                        doubts.mark(theme.lean_in_doubt)
                    ))
                    .unwrap_or_default()
            );
            for item in &theme.quotes {
                quote(out, item);
            }
        }
    }
    if results.themes.other_posts.is_none() {
        let _ = writeln!(out, "## Themes\n\nPosts were not sorted into themes.\n");
    }
}

/// The numbers for each segment. The last column is for the first choice question, if any.
fn segments(out: &mut String, results: &Results, doubts: &Doubts) {
    if results.segments.is_empty() {
        return;
    }
    let choice = results
        .decisions
        .iter()
        .find_map(|decision| match decision {
            Decision::Choice { segments, .. } => Some(segments),
            _ => None,
        });
    let (head, line) = match choice {
        Some(_) => (" Top choice |", "---|"),
        None => ("", ""),
    };
    let _ = writeln!(
        out,
        "## Segments\n\n| Segment | People | Support | Sentiment |{head}\n|---|---|---|---|{line}"
    );
    for segment in &results.segments {
        let support = &segment.bands.support;
        let in_doubt = segment.responses.in_doubt;
        let _ = write!(
            out,
            "| {} | {} | {} | {} |",
            text(&segment.name),
            segment.size,
            if segment.counts_only && support.total > 0 {
                count_of(support) + doubts.mark(in_doubt)
            } else {
                doubts.share(support, in_doubt)
            },
            doubts.mean(segment.sentiment, segment.sentiment_responses.in_doubt),
        );
        if let Some(answers) = choice {
            let _ = write!(out, " {} |", top_choice(segment, answers, doubts));
        }
        out.push('\n');
    }
    out.push('\n');
}

/// What most of a segment chose, or why there is no such option.
fn top_choice(segment: &SegmentResult, answers: &[SegmentAnswer], doubts: &Doubts) -> String {
    let behind = answers
        .iter()
        .find(|answer| answer.segment_id == segment.id)
        .and_then(|answer| answer.responses);
    match (&segment.top_decision, behind) {
        (_, None) => "No final poll".to_owned(),
        (Some(top), Some(behind)) => text(&top.option) + doubts.mark(behind.in_doubt),
        (None, Some(behind)) if behind.clear == 0 => "no clear answers".to_owned(),
        (None, Some(behind)) => format!("No clear winner{}", doubts.mark(behind.in_doubt)),
    }
}

/// The rest of the report.
fn findings(out: &mut String, results: &Results) {
    let Some(report) = &results.report else {
        return;
    };
    let _ = writeln!(out, "## Findings\n");
    for finding in &report.findings {
        let _ = writeln!(
            out,
            "### {}\n\n{}\n",
            text(&finding.title),
            text(&finding.detail)
        );
        for item in &finding.evidence {
            quote(out, item);
        }
    }
    bullets(out, "Risks", &report.risks);
    bullets(out, "Recommendations", &report.recommendations);
    if let Some(note) = report.left_out_note() {
        let _ = writeln!(out, "{note}\n");
    }
}

/// What the result rests on.
fn reliability(out: &mut String, results: &Results, doubts: &Doubts) {
    let reliability = &results.reliability;
    let usage = &reliability.usage;
    let failed = match usage.steps {
        // From before steps were counted.
        0 => format!("{} steps failed", usage.failed_calls),
        steps => format!("{} of {steps} steps failed", usage.failed_calls),
    };
    let _ = writeln!(
        out,
        "## Reliability\n\n- {} of {} people gave a clear answer\n- {} model calls, {failed}\n- Mean confidence {}",
        reliability.answered,
        reliability.planned,
        usage.calls,
        reliability.mean_confidence.map_or_else(
            || mean(None),
            |confidence| {
                let behind = reliability.confidence_responses;
                percent(confidence) + doubts.mark(behind.is_some_and(|behind| behind.in_doubt))
            }
        )
    );
    for warning in &reliability.warnings {
        let _ = writeln!(out, "- {}", text(&warning.message));
    }
    if let Some(report) = &results.report
        && !report.confidence_note.is_empty()
    {
        let _ = writeln!(out, "\n{}", text(&report.confidence_note));
    }
    let _ = writeln!(out, "\n{}", reliability.caveat);
}

/// Whose posts and which posts drew the most responses.
fn voices(out: &mut String, results: &Results) {
    if !results.voices.top.is_empty() {
        let _ = writeln!(
            out,
            "## Leading voices\n\nWhose posts others responded to. A reply counts 2, an agreement 1 and a disagreement 0.5. The share is out of everyone’s total. It measures attention, not persuasion.\n\n| Person | Share | Replies | Agree | Disagree | Stance |\n|---|---|---|---|---|---|"
        );
        for voice in &results.voices.top {
            let _ = writeln!(
                out,
                "| {}, {} | {} | {} | {} | {} | {} |",
                text(&voice.name),
                text(&voice.occupation),
                percent(voice.share),
                voice.replies,
                voice.agrees,
                voice.disagrees,
                mean(voice.stance)
            );
        }
        out.push('\n');
    }
    if !results.notable_posts.is_empty() {
        let _ = writeln!(out, "## Notable posts\n");
        for post in &results.notable_posts {
            let reason = match post.reason {
                NotableReason::MostReplies => "Most replies",
                NotableReason::MostAgreement => "Most agreement",
                NotableReason::MostDisagreement => "Most disagreement",
                NotableReason::NextByScore => "Next by weighted responses",
            };
            let _ = writeln!(
                out,
                "{reason}: {} replies, {} agree, {} disagree.\n",
                post.replies, post.agrees, post.disagrees
            );
            quote(
                out,
                &Quote {
                    agent_id: post.agent_id.clone(),
                    agent_name: format!("{}, {}", post.agent_name, post.occupation),
                    text: post.text.clone(),
                    post_id: None,
                    round: Some(post.round),
                    stance: post.stance,
                },
            );
        }
    }
}

fn inputs(out: &mut String, simulation: &Simulation) {
    let config = &simulation.config;
    let _ = writeln!(out, "## Setup\n\n- Question: {}", text(&config.question));
    for factor in &config.factors {
        let _ = writeln!(out, "- {}: {}", text(&factor.name), text(&factor.value));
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
            text(&segment.name),
            segment.share,
            text(&segment.description)
        );
    }
    for event in &config.events {
        let _ = writeln!(
            out,
            "- News in round {}: {}",
            event.round,
            text(&event.content)
        );
    }
    if let Some(model) = &simulation.model {
        let _ = writeln!(out, "- Model: {}", text(model));
    }
    if let Some(seed) = config.seed {
        let _ = writeln!(out, "- Seed: {seed}");
    }
    out.push('\n');
    if !config.context.trim().is_empty() {
        let _ = writeln!(out, "### Background\n\n{}\n", paragraphs(&config.context));
    }
}

fn decision(out: &mut String, decision: &Decision, source: FinalSource) {
    match decision {
        Decision::Choice {
            prompt,
            options,
            responses,
            baseline_responses,
            ..
        } => {
            let _ = writeln!(
                out,
                "### {}\n\n| Option | Result | 95% interval | Change |\n|---|---|---|---|",
                text(prompt)
            );
            for option in options {
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} |",
                    text(&option.option),
                    option
                        .latest
                        .as_ref()
                        .map_or_else(|| "No final poll".to_owned(), of),
                    option.latest.as_ref().map(interval).unwrap_or_default(),
                    if option.latest.is_some() {
                        change(option.change, option.change_beyond_noise, source)
                    } else {
                        String::new()
                    }
                );
            }
            answers(out, source, responses.as_ref(), baseline_responses.as_ref());
        }
        Decision::Scale {
            prompt,
            min,
            max,
            mean,
            median,
            baseline_mean,
            change,
            change_beyond_noise,
            responses,
            baseline_responses,
            ..
        } => {
            let noise = if may_be_noise(*change, *change_beyond_noise) {
                " The change may be chance."
            } else {
                ""
            };
            let show = |value: &Option<f64>| {
                value.map_or_else(|| "no answers".to_owned(), |value| value.to_string())
            };
            if mean.is_none() && baseline_mean.is_some() {
                let _ = writeln!(
                    out,
                    "### {}\n\nOn a scale from {min} to {max}: no final result, first mean {}.",
                    text(prompt),
                    show(baseline_mean)
                );
            } else {
                let _ = writeln!(
                    out,
                    "### {}\n\nOn a scale from {min} to {max}: mean {}, median {}, first mean {}.{noise}",
                    text(prompt),
                    show(mean),
                    show(median),
                    show(baseline_mean)
                );
            }
            answers(out, source, responses.as_ref(), baseline_responses.as_ref());
        }
        Decision::Open {
            prompt,
            groups,
            ungrouped,
            responses,
            ..
        } => {
            let _ = writeln!(out, "### {}\n", text(prompt));
            for group in groups {
                let _ = writeln!(out, "- {}: {}", text(&group.label), of(&group.share));
            }
            if groups.is_empty() {
                for answer in ungrouped {
                    let _ = writeln!(
                        out,
                        "- {}: {}",
                        text(&answer.agent_name),
                        text(&answer.text)
                    );
                }
            }
            answers(out, FinalSource::Baseline, responses.as_ref(), None);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_says_when_it_may_be_noise() {
        let text = |by, beyond| change(by, beyond, FinalSource::Poll);
        assert_eq!(text(Some(0.14), Some(false)), "+14 points (may be chance)");
        assert_eq!(text(Some(0.14), Some(true)), "+14 points");
        assert_eq!(text(Some(0.14), None), "+14 points");
        assert_eq!(text(Some(0.0), Some(false)), "no change");
    }

    #[test]
    fn a_half_goes_away_from_zero() {
        let share = Share {
            count: 23,
            total: 40,
            share: 0.575,
            low: 0.125,
            high: 0.625,
        };
        assert_eq!(of(&share), "23 of 40 (58%)");
        assert_eq!(interval(&share), "13% to 63%");
        assert_eq!(change(Some(-0.125), None, FinalSource::Poll), "-13 points");
        assert_eq!(mean(Some(0.125)), "0.13");
    }

    #[test]
    fn people_who_were_not_asked_are_named() {
        let mut behind = Responses {
            asked: 14,
            clear: 14,
            ..Responses::default()
        };
        assert_eq!(
            counts(&behind),
            "14 asked, 14 clear, 0 unclear, 0 without a reply"
        );
        (behind.not_reached, behind.in_doubt) = (10, true);
        assert_eq!(
            counts(&behind),
            "14 asked, 14 clear, 0 unclear, 0 without a reply, 10 not asked before the run ended, so the result is in doubt"
        );
    }
}
