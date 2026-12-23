//! Reading results: metrics, posts and comparisons.

use current_core::{PostsRequest, SimulationStatus};
use serde_json::Value;

use super::{Reply, reply, runs::WAIT_MORE};
use crate::{
    error::ToolError,
    input, output,
    render::{self, BASIS, clip, line, percent, points},
    server::Server,
};

pub(super) fn get_results(server: &Server, args: input::GetResults) -> Result<Reply, ToolError> {
    let simulation = server.core.simulation(&args.id)?;
    let results = server.core.results(&args.id)?;
    let status = render::status(simulation.status);
    let next = match (simulation.status, results.is_some()) {
        (SimulationStatus::Running, _) => Some(format!("These numbers are partial. {WAIT_MORE}")),
        (SimulationStatus::Draft, _) => Some("Call run_simulation first.".to_owned()),
        (_, false) => Some("Nothing was collected. run_simulation starts it again.".to_owned()),
        _ => None,
    };
    let summary = results
        .as_ref()
        .map(|results| render::summary(&simulation, results));
    let mut text = match &summary {
        Some(summary) => render::summary_text(&simulation.name, simulation.status, summary),
        None => format!(
            "\"{}\" is {status} and has no results yet.",
            line(&simulation.name)
        ),
    };
    let mut full = None;
    if args.detail == input::Detail::Full
        && let Some(results) = &results
    {
        text.push_str(&render::full_text(results));
        full = match serde_json::to_value(results) {
            Ok(Value::Object(map)) => Some(map),
            _ => return Err(ToolError::new("The results could not be written.")),
        };
    }
    if let Some(next) = &next {
        text.push_str(&format!("\nNext: {next}"));
    }
    let result = output::Results {
        id: simulation.id,
        name: simulation.name,
        status: status.to_owned(),
        summary,
        full,
        next,
    };
    reply(text, &result)
}

pub(super) fn transcript(server: &Server, args: input::Transcript) -> Result<Reply, ToolError> {
    let simulation = server.core.simulation(&args.id)?;
    let limit = args.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) {
        return Err(ToolError::field("limit", "Choose between 1 and 200 posts."));
    }
    let offset = args.offset.unwrap_or(0);
    let themes = server
        .core
        .results(&args.id)?
        .map(|results| results.themes.items)
        .unwrap_or_default();
    let agent_id = match args.agent.as_deref().map(str::trim) {
        None => None,
        Some(wanted) => Some(
            server
                .core
                .graph(&args.id)?
                .agents
                .into_iter()
                .find(|a| a.id == wanted || a.name.eq_ignore_ascii_case(wanted))
                .ok_or_else(|| {
                    ToolError::field("agent", "Nobody in this simulation has this id or name.")
                        .next("Read the transcript without `agent` to see who wrote.")
                })?
                .id,
        ),
    };
    let theme_id = match args.theme.as_deref().map(str::trim) {
        None => None,
        Some(wanted) if wanted.eq_ignore_ascii_case("other") => Some("other".to_owned()),
        Some(wanted) => Some(
            themes
                .iter()
                .find(|t| t.id == wanted || t.title.eq_ignore_ascii_case(wanted))
                .ok_or_else(|| {
                    let titles: Vec<_> = themes.iter().map(|t| t.title.as_str()).collect();
                    ToolError::field(
                        "theme",
                        if titles.is_empty() {
                            "This simulation has no themes yet.".to_owned()
                        } else {
                            format!(
                                "There is no such theme. Themes: {}, other.",
                                titles.join(", ")
                            )
                        },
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
    let posts: Vec<_> = page
        .posts
        .into_iter()
        .map(|view| output::Post {
            theme: view
                .post
                .theme_id
                .as_ref()
                .and_then(|id| themes.iter().find(|t| &t.id == id))
                .map(|t| t.title.clone()),
            seq: view.post.seq,
            round: view.post.round,
            author_id: view.post.agent_id,
            author: view.agent_name,
            occupation: view.occupation,
            stance: view.stance,
            text: view.post.content,
            reply_to: view.parent.map(|p| p.agent_name),
            replies: view.replies,
            agrees: view.agrees,
            disagrees: view.disagrees,
        })
        .collect();
    let shown = u32::try_from(posts.len()).unwrap_or(u32::MAX);
    let end = offset.saturating_add(shown);
    let next_offset = (end < page.total && shown > 0).then_some(end);
    let mut text = format!(
        "\"{}\": {shown} of {} posts. {BASIS}",
        line(&simulation.name),
        page.total
    );
    for post in &posts {
        let to = post
            .reply_to
            .as_ref()
            .map(|name| format!(" to {name}"))
            .unwrap_or_default();
        text.push_str(&format!(
            "\n- [round {}] {} ({}, stance {:+.1}){to}: {}",
            post.round,
            post.author,
            line(&post.occupation),
            post.stance,
            clip(&line(&post.text), 300)
        ));
    }
    if let Some(next) = next_offset {
        text.push_str(&format!("\n\nMore with offset {next}."));
    }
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

fn delta_text(change: &output::Delta) -> String {
    format!(
        "{} to {}, {} (95% interval {} to {}){}",
        percent(change.a.share),
        percent(change.b.share),
        points(change.delta),
        points(change.low),
        points(change.high),
        if change.clear {
            ""
        } else {
            ", not clearly different from zero"
        }
    )
}

pub(super) fn compare(server: &Server, args: input::Compare) -> Result<Reply, ToolError> {
    let comparison = server.core.compare(&args.a, &args.b)?;
    let name = |id: &str| -> Result<output::Ref, ToolError> {
        let simulation = server.core.simulation(id)?;
        Ok(output::Ref {
            id: simulation.id,
            name: simulation.name,
        })
    };
    let result = output::Comparison {
        a: name(&args.a)?,
        b: name(&args.b)?,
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
            })
            .collect(),
        note: comparison.note,
        basis: BASIS.to_owned(),
    };
    let mut text = format!(
        "## \"{}\" against \"{}\"\n{BASIS}\n",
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
            result.other_differences.join(", ")
        ));
    }
    text.push_str(&format!("\n\nSupport: {}", delta_text(&result.support)));
    for decision in &result.decisions {
        text.push_str(&format!("\n\n{}", line(&decision.prompt)));
        for option in &decision.options {
            text.push_str(&format!(
                "\n- {}: {}",
                line(&option.option),
                delta_text(&option.change)
            ));
        }
    }
    text.push_str(&format!("\n\n{}", result.note));
    reply(text, &result)
}
