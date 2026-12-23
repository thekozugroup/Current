//! Reading results: metrics, posts and comparisons.

use current_core::{PostsRequest, Results, Simulation, SimulationStatus};

use super::{
    Reply, count, fitting, more, next_page, reply,
    runs::{WAIT_MORE, cost_text, usage_out},
    simulations::{cost, run_again},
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
    let mut text = match &summary {
        Some(summary) => render::summary_text(&simulation.name, simulation.status.into(), summary),
        None if results.is_some() => {
            format!("“{}”: more of its full results.\n", line(&simulation.name))
        }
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

pub(super) fn transcript(server: &Server, args: input::Transcript) -> Result<Reply, ToolError> {
    let simulation = server.core.simulation(&args.id)?;
    let limit = args.limit.unwrap_or(PAGE);
    if !(1..=200).contains(&limit) {
        return Err(ToolError::field("limit", "Choose between 1 and 200 posts."));
    }
    let offset = args.offset.unwrap_or(0);
    // Computing results takes long, so only for a page that names themes.
    let load_themes = || -> Result<_, ToolError> {
        let results = server.core.results(&args.id)?;
        Ok(results.map_or_else(Vec::new, |results| results.themes.items))
    };
    let mut themes = match args.theme {
        Some(_) => load_themes()?,
        None => Vec::new(),
    };
    let agent_id = match args.author.as_deref().map(str::trim) {
        None => None,
        Some(wanted) => Some(
            server
                .core
                .graph(&args.id)?
                .agents
                .into_iter()
                .find(|a| a.id == wanted || a.name.eq_ignore_ascii_case(wanted))
                .ok_or_else(|| {
                    ToolError::field("author", "Nobody in this simulation has this id or name.")
                        .next("Read the transcript without `author` to see who wrote.")
                })?
                .id,
        ),
    };
    let theme_id = match args.theme.as_deref().map(str::trim) {
        None => None,
        Some(_) if themes.is_empty() => {
            return Err(ToolError::field(
                "theme",
                if simulation.status == SimulationStatus::Running {
                    "Themes are worked out after the discussion, so there are none yet."
                } else {
                    "This simulation has no themes."
                },
            )
            .next("Read the transcript without `theme`."));
        }
        Some(wanted) if wanted.eq_ignore_ascii_case("other") => Some("other".to_owned()),
        Some(wanted) => Some(
            themes
                .iter()
                .find(|t| t.id == wanted || t.title.eq_ignore_ascii_case(wanted))
                .ok_or_else(|| {
                    ToolError::field(
                        "theme",
                        "There is no such theme. Use one of the titles below, or other.",
                    )
                    .quote(
                        themes
                            .iter()
                            .map(|theme| theme.title.as_str())
                            .collect::<Vec<_>>()
                            .join("; "),
                    )
                })?
                .id
                .clone(),
        ),
    };
    let page = server.core.posts(&PostsRequest {
        id: args.id.clone(),
        round: args.round,
        agent_id,
        theme_id,
        kind: None,
        offset: Some(offset),
        limit: Some(limit),
    })?;
    if args.theme.is_none() && page.posts.iter().any(|view| view.post.theme_id.is_some()) {
        themes = load_themes()?;
    }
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

fn delta_text(change: &output::Delta, caveat: Option<Caveat>) -> String {
    let side = |share: &output::Share| match share.total {
        0 => "no clear answers".to_owned(),
        _ => percent(share.share),
    };
    let (a, b) = (side(&change.a), side(&change.b));
    let (Some(delta), Some(low), Some(high)) = (change.delta, change.low, change.high) else {
        return format!("{a} to {b}, so there is no difference to show");
    };
    format!(
        "{a} to {b}, {} (95% interval {} to {}){}",
        points(delta),
        points(low),
        points(high),
        if caveat == Some(Caveat::MissingAnswers) {
            ", in doubt because of people without a clear answer"
        } else if change.clear {
            ""
        } else {
            ", not clearly different from zero"
        }
    )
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
    let [a, b] = [a, b].map(|(simulation, results)| output::Side {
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
                caveat: d.caveat.map(Caveat::from),
            })
            .collect(),
        caveat: comparison.caveat.map(Caveat::from),
        note: comparison.note,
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
}

fn comparison_text(result: &output::Comparison) -> String {
    let lead = result
        .warning
        .as_ref()
        .map(|warning| format!("Warning: {warning}\n\n"))
        .unwrap_or_default();
    let mut text = format!(
        "{lead}## “{}” against “{}”\n{BASIS} Intervals cover sample size only.\n",
        line(&result.b.name),
        line(&result.a.name)
    );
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
        delta_text(&result.support, result.caveat)
    ));
    for decision in &result.decisions {
        text.push_str(&format!("\n\n{}", line(&decision.prompt)));
        for option in &decision.options {
            text.push_str(&format!(
                "\n- {}: {}",
                line(&option.option),
                delta_text(&option.change, decision.caveat)
            ));
        }
    }
    text.push_str(&format!("\n\n{}", line(&result.note)));
    text
}
