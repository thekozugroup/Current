//! Reading results: metrics, posts and comparisons.

use current_core::{Agent, PostsRequest, Results, Simulation, SimulationStatus, Theme};

use super::{
    Reply,
    collected::run_again,
    cost::cost,
    count, fitting, more, next_page, reply,
    runs::{UNSAVED, WAIT_MORE, cost_text, is_unsaved, usage_out},
};
use crate::{
    error::ToolError,
    input,
    output::{self, Caveat},
    render::{self, ANSWER, AROUND, BASIS, CUTS, clip, line, percent, points, quoted, size, word},
    server::Server,
};

/// Posts on a page.
const PAGE: u32 = 20;
pub(super) fn get_results(server: &Server, args: input::GetResults) -> Result<Reply, ToolError> {
    let in_full = args.detail == input::Detail::Full;
    if args.offset.is_some() && !in_full {
        return Err(ToolError::field(
            "offset",
            "Only the full results have pages. Pass detail: `full` with it.",
        ));
    }
    let offset = args.offset.unwrap_or(0);
    let simulation = server.core.simulation(&args.id)?;
    let results = server.core.results(&args.id)?;
    let next = match (simulation.status, results.is_some()) {
        (SimulationStatus::Running, _)
            if is_unsaved(simulation.status, simulation.error.as_ref()) =>
        {
            simulation.error.as_ref().map(|error| {
                format!("Warnings can be missing here until the end is saved. {error} {UNSAVED}")
            })
        }
        (SimulationStatus::Running, true) => Some(format!(
            "The run is still going and these numbers will change. {WAIT_MORE}"
        )),
        (SimulationStatus::Running, false) => Some(format!("Nobody has answered yet. {WAIT_MORE}")),
        (SimulationStatus::Draft, _) => Some("Call run_simulation first.".to_owned()),
        (_, false) => Some(format!(
            "Nobody answered. {}",
            run_again(simulation.status, None)
        )),
        _ => None,
    };
    let summary = results
        .as_ref()
        .filter(|_| offset == 0)
        .map(|results| render::summary(&simulation, results));
    let unusable = results.as_ref().map(render::unusable).unwrap_or_default();
    let mut text = match &summary {
        Some(summary) => render::summary_text(&simulation, summary, &unusable),
        None if results.is_some() => format!(
            "{}“{}”: more of its full results.\n",
            render::warned(&unusable),
            line(&simulation.name)
        ),
        None => format!(
            "“{}” is {} and has no results.",
            line(&simulation.name),
            word(simulation.status)
        ),
    };
    let estimate = cost(&server.core.estimate(simulation.config.clone())?);
    let usage = usage_out(&simulation.usage);
    let (mut full, mut next_offset) = (None, None);
    if in_full && let Some(results) = &results {
        let unwritten = |_| ToolError::new("The results could not be written.");
        let parts = render::parts(results).map_err(unwritten)?;
        let total = count(parts.len());
        let from = parts.into_iter().skip(offset as usize).collect();
        // The first page also holds the summary.
        let used = size(&text) + size(&summary);
        let (page, texts) = fitting(from, used, |part| part.text.clone());
        next_offset = next_page(offset, page.len(), total);
        if page.is_empty() {
            text = format!("There are {total} parts, so none from offset {offset} on.\n");
        }
        text.push_str(&texts.concat());
        full = Some(render::joined(page));
    }
    text.push_str(&format!("\n{}", cost_text(&estimate, &usage)));
    text.push_str(&more(next_offset));
    if let Some(next) = &next {
        text.push_str(&format!("\n\nNext: {next}"));
    }
    let result = output::Results {
        unusable,
        estimate,
        usage,
        id: simulation.id,
        name: simulation.name,
        status: simulation.status.into(),
        summary,
        untrusted_full: full,
        next_offset,
        next,
    };
    reply(text, &result)
}

fn post_line(post: &output::Post) -> String {
    let words = &post.untrusted;
    let to = words
        .reply_to
        .as_ref()
        .map(|name| format!(" to {name}"))
        .unwrap_or_default();
    format!(
        "- [round {}, stance {}, {} replies, {} agree, {} disagree] {} ({}){to}: {}",
        post.round,
        post.stance
            .map_or_else(|| "unknown".to_owned(), |stance| format!("{stance:+.1}")),
        post.replies,
        post.agrees,
        post.disagrees,
        words.author,
        words.occupation,
        line(&words.text)
    )
}

fn author_id(people: &[Agent], wanted: &str) -> Result<String, ToolError> {
    people
        .iter()
        .find(|person| person.id == wanted || person.name.eq_ignore_ascii_case(wanted))
        .map(|person| person.id.clone())
        .ok_or_else(|| {
            ToolError::field("author", "Nobody in this simulation has this id or name.")
                .next("Read the transcript without `author` to see who wrote.")
        })
}

fn theme_id(status: SimulationStatus, themes: &[Theme], wanted: &str) -> Result<String, ToolError> {
    if themes.is_empty() {
        let message = if status == SimulationStatus::Running {
            "Themes are worked out after the discussion, so there are none yet."
        } else {
            "This simulation has no themes."
        };
        return Err(ToolError::field("theme", message).next("Read the transcript without `theme`."));
    }
    if wanted.eq_ignore_ascii_case("other") {
        return Ok("other".to_owned());
    }
    themes
        .iter()
        .find(|theme| theme.id == wanted || theme.title.eq_ignore_ascii_case(wanted))
        .map(|theme| theme.id.clone())
        .ok_or_else(|| {
            let titles: Vec<_> = themes.iter().map(|theme| theme.title.as_str()).collect();
            ToolError::field(
                "theme",
                "There is no such theme. Use one of the titles below, or other.",
            )
            .quote(titles.join("; "))
        })
}

pub(super) fn transcript(server: &Server, args: input::Transcript) -> Result<Reply, ToolError> {
    let simulation = server.core.simulation(&args.id)?;
    let limit = args.limit.unwrap_or(PAGE);
    if !(1..=200).contains(&limit) {
        return Err(ToolError::field("limit", "Choose between 1 and 200 posts."));
    }
    let offset = args.offset.unwrap_or(0);
    // One load of the run: names are looked up in what the posts are read from.
    let (page, themes) = server.core.read_posts(&args.id, |people, themes| {
        Ok::<_, ToolError>(PostsRequest {
            id: args.id.clone(),
            round: args.round,
            agent_id: (args.author.as_deref())
                .map(|wanted| author_id(people, wanted.trim()))
                .transpose()?,
            theme_id: (args.theme.as_deref())
                .map(|wanted| theme_id(simulation.status, themes, wanted.trim()))
                .transpose()?,
            kind: None,
            offset: Some(offset),
            limit: Some(limit),
        })
    })?;
    let posts = page
        .posts
        .into_iter()
        .map(|view| output::Post {
            seq: view.post.seq,
            round: view.post.round,
            stance: view.stance,
            replies: view.replies,
            agrees: view.agrees,
            disagrees: view.disagrees,
            untrusted: output::PostWords {
                author: view.agent_name,
                occupation: view.occupation,
                text: view.post.content,
                reply_to: view.parent.map(|p| p.agent_name),
                theme: view
                    .post
                    .theme_id
                    .as_ref()
                    .and_then(|id| themes.iter().find(|t| &t.id == id))
                    .map(|t| t.title.clone()),
            },
            author_id: view.post.agent_id,
        })
        .collect();
    let (posts, lines) = fitting(posts, 0, post_line);
    let next_offset = next_page(offset, posts.len(), page.total);
    let mut text = format!(
        "“{}”: {} of {} posts. {BASIS}",
        line(&simulation.name),
        posts.len(),
        page.total
    );
    if !lines.is_empty() {
        text.push_str(&format!("\n\n{}", quoted(lines)));
    }
    text.push_str(&more(next_offset));
    let result = output::Transcript {
        id: simulation.id,
        total: page.total,
        offset,
        next_offset,
        posts,
    };
    reply(text, &result)
}

fn delta(change: &current_core::ShareDelta) -> output::Delta {
    output::Delta {
        a: render::share(&change.a),
        b: render::share(&change.b),
        delta: change.delta,
        low: change.low,
        high: change.high,
        clear: change.clear,
    }
}

const NO_ANSWERS: &str = "no clear answers";

/// The end of a line about a difference: what keeps it from being clear.
fn unless_clear(clear: bool, caveat: Option<Caveat>, unusable: bool) -> &'static str {
    if unusable {
        ", not to be used"
    } else if caveat == Some(Caveat::MissingAnswers) {
        ", in doubt because of people without a clear answer"
    } else if clear {
        ""
    } else {
        ", not clearly different from zero"
    }
}

fn delta_text(change: &output::Delta, caveat: Option<Caveat>, unusable: bool) -> String {
    let side = |share: &output::Share| share.share.map_or(NO_ANSWERS.to_owned(), percent);
    let (a, b) = (side(&change.a), side(&change.b));
    let (Some(delta), Some(low), Some(high)) = (change.delta, change.low, change.high) else {
        return format!("{a} to {b}, so there is no difference to show");
    };
    format!(
        "{a} to {b}, {} (95% interval {} to {}){}",
        points(delta),
        points(low),
        points(high),
        unless_clear(change.clear, caveat, unusable)
    )
}

fn scale_text(scale: &output::ScaleDelta, unusable: bool) -> String {
    let digits = scale.decimals as usize;
    let side =
        |mean: Option<f64>| mean.map_or(NO_ANSWERS.to_owned(), |mean| format!("{mean:.digits$}"));
    let (a, b) = (side(scale.a), side(scale.b));
    let ends = format!("on {} to {}", scale.min, scale.max);
    let (Some(delta), Some(low), Some(high)) = (scale.delta, scale.low, scale.high) else {
        return format!("mean {a} to {b} {ends}, so there is no difference to show");
    };
    // The interval has one more decimal. A difference of -0.0 is 0.
    let fine = digits + 1;
    format!(
        "mean {a} to {b} {ends}, {:+.digits$} (95% interval {:+.fine$} to {:+.fine$}){}",
        delta + 0.0,
        low + 0.0,
        high + 0.0,
        unless_clear(scale.clear, scale.caveat, unusable)
    )
}

fn pair(responses: &current_core::ResponsesPair) -> output::ResponsesPair {
    let side = |side: &Option<current_core::Responses>| side.as_ref().map(render::responses);
    output::ResponsesPair {
        a: side(&responses.a),
        b: side(&responses.b),
    }
}

/// A simulation with its results, for a comparison. `argument` is the one that names it.
fn finished(server: &Server, id: &str, argument: &str) -> Result<(Simulation, Results), ToolError> {
    let simulation = server.core.simulation(id)?;
    let results = match simulation.status {
        SimulationStatus::Running => None,
        _ => server.core.results(id)?,
    };
    match results {
        Some(results) => Ok((simulation, results)),
        None => Err(ToolError::field(
            argument,
            format!(
                "“{}” has no finished results to compare.",
                line(&simulation.name)
            ),
        )),
    }
}

pub(super) fn compare(server: &Server, args: input::Compare) -> Result<Reply, ToolError> {
    if args.a == args.b {
        return Err(ToolError::field("b", "Choose two different simulations."));
    }
    let (a, b) = (
        finished(server, &args.a, "a")?,
        finished(server, &args.b, "b")?,
    );
    let comparison = current_core::compare((&a.0, &a.1), (&b.0, &b.1));
    let mut unusable = Vec::new();
    for (simulation, results) in [&a, &b] {
        let reasons = render::unusable(results);
        if !reasons.is_empty() {
            unusable.push(format!("“{}”: {}", simulation.name, reasons.join(" ")));
        }
    }
    let [a, b] = [a, b].map(|(simulation, results)| output::Side {
        unusable: !render::unusable(&results).is_empty(),
        status: simulation.status.into(),
        answered: results.answered,
        planned: simulation.config.population.size,
        id: simulation.id,
        name: simulation.name,
    });
    let partial: Vec<_> = [&a, &b]
        .into_iter()
        .filter(|side| side.status != input::Status::Completed)
        .map(|side| {
            format!(
                "“{}” is {} ({} of {} people answered)",
                line(&side.name),
                word(side.status),
                side.answered,
                side.planned
            )
        })
        .collect();
    let warning = (!partial.is_empty()).then(|| {
        format!(
            "Not like with like: {}. A difference can come from that alone.",
            partial.join(", and ")
        )
    });
    let mut result = output::Comparison {
        unusable,
        a,
        b,
        factors: comparison
            .factors
            .into_iter()
            .map(|f| output::Difference {
                factor: f.name,
                a: f.a,
                b: f.b,
            })
            .collect(),
        other_differences: comparison.other_differences,
        support: delta(&comparison.support),
        support_responses: pair(&comparison.support_responses),
        decisions: comparison
            .decisions
            .iter()
            .map(|d| output::DecisionDelta {
                prompt: d.prompt.clone(),
                options: d
                    .options
                    .iter()
                    .map(|o| output::OptionDelta {
                        option: o.option.clone(),
                        change: delta(&o.change),
                    })
                    .collect(),
                responses: pair(&d.responses),
                caveat: d.caveat.map(Caveat::from),
            })
            .collect(),
        scales: comparison
            .scales
            .into_iter()
            .map(|s| output::ScaleDelta {
                responses: pair(&s.responses),
                caveat: s.caveat.map(Caveat::from),
                prompt: s.prompt,
                min: s.min,
                max: s.max,
                decimals: s.decimals,
                a: s.a,
                b: s.b,
                delta: s.delta,
                low: s.low,
                high: s.high,
                clear: s.clear,
            })
            .collect(),
        not_compared: comparison
            .not_compared
            .into_iter()
            .map(|left_out| output::NotCompared {
                prompt: left_out.prompt,
                reason: left_out.reason.into(),
                message: left_out.message,
            })
            .collect(),
        differences: comparison.differences,
        caveat: comparison.caveat.map(Caveat::from),
        note: comparison.note,
        chance_note: comparison.chance_note,
        warning,
        basis: BASIS.to_owned(),
    };
    let mut text = comparison_text(&result);
    for most in CUTS {
        if size(&text) + size(&result) <= ANSWER - AROUND {
            break;
        }
        shorten(&mut result, most);
        text = comparison_text(&result);
    }
    reply(text, &result)
}

/// Room for the reason in front of a question that is not compared.
const REASON: usize = 75;

/// Cuts the texts of the two setups.
fn shorten(comparison: &mut output::Comparison, most: usize) {
    for factor in &mut comparison.factors {
        factor.factor = clip(&factor.factor, most);
        for value in [&mut factor.a, &mut factor.b].into_iter().flatten() {
            *value = clip(value, most);
        }
    }
    for decision in &mut comparison.decisions {
        decision.prompt = clip(&decision.prompt, most);
        for option in &mut decision.options {
            option.option = clip(&option.option, most);
        }
    }
    for scale in &mut comparison.scales {
        scale.prompt = clip(&scale.prompt, most);
    }
    for left_out in &mut comparison.not_compared {
        left_out.prompt = clip(&left_out.prompt, most);
        left_out.message = clip(&left_out.message, REASON + most);
    }
}

fn comparison_text(result: &output::Comparison) -> String {
    let lead = result
        .warning
        .as_ref()
        .map(|warning| format!("Warning: {warning}\n\n"))
        .unwrap_or_default();
    let unusable = result.a.unusable || result.b.unusable;
    let mut text = render::warned(&result.unusable);
    text.push_str(&format!(
        "{lead}## “{}” against “{}”\n{BASIS} Intervals cover sample size only.\n",
        line(&result.b.name),
        line(&result.a.name)
    ));
    if result.factors.is_empty() {
        text.push_str("\nNo factor differs.");
    }
    for factor in &result.factors {
        let value = |v: &Option<String>| v.as_ref().map_or("not set".to_owned(), |v| line(v));
        text.push_str(&format!(
            "\n- {}: {} to {}",
            line(&factor.factor),
            value(&factor.a),
            value(&factor.b)
        ));
    }
    if !result.other_differences.is_empty() {
        text.push_str(&format!(
            "\nAlso different: {}.",
            line(&result.other_differences.join(", "))
        ));
    }
    text.push_str(&format!(
        "\n\nSupport: {}",
        delta_text(&result.support, result.caveat, unusable)
    ));
    for decision in &result.decisions {
        text.push_str(&format!("\n\n{}", line(&decision.prompt)));
        for option in &decision.options {
            text.push_str(&format!(
                "\n- {}: {}",
                line(&option.option),
                delta_text(&option.change, decision.caveat, unusable)
            ));
        }
    }
    for scale in &result.scales {
        text.push_str(&format!(
            "\n\n{}\n- {}",
            line(&scale.prompt),
            scale_text(scale, unusable)
        ));
    }
    if !result.not_compared.is_empty() {
        text.push_str("\n\nNot compared:");
        for left_out in &result.not_compared {
            text.push_str(&format!("\n- {}", line(&left_out.message)));
        }
    }
    text.push_str(&format!("\n\n{}", line(&result.note)));
    text
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use current_core::{Core, CoreOptions};

    use super::*;
    use crate::ledger::Limits;

    /// The numbers of a run take long to compute, and loading it takes longest of all.
    #[test]
    fn a_page_of_posts_never_loads_the_whole_run() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(dir.path(), CoreOptions::default()).unwrap();
        let id = core.load_sample().unwrap().simulation_id;
        let results = core.results(&id).unwrap().unwrap();
        let theme = results.themes.items[0].title.clone();
        let author = results.themes.items[0].quotes[0].agent_name.clone();
        let server = Server::new(Arc::clone(&core), Limits::default());
        for (author, theme) in [
            (None, None),
            (Some(author), None),
            (None, Some(theme.clone())),
            (None, Some("other".to_owned())),
        ] {
            let before = core.loads();
            let args = serde_json::json!({"id": id, "author": author, "theme": theme});
            let page = transcript(&server, serde_json::from_value(args).unwrap()).unwrap();
            assert_eq!(core.loads(), before, "{author:?} {theme:?}");
            assert!(author.is_none() || page.text.contains(author.as_deref().unwrap()));
        }
    }
}
