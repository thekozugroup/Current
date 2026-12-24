//! `get_results` and `get_transcript`: what one run found, and what its people wrote.

use current_core::{Agent, PostsRequest, Simulation, SimulationStatus, Theme, words::signed};

use super::{
    Reply,
    collected::run_again,
    cost::{cost, cost_text, usage_out},
    count, fitting,
    follow::{WAIT_MORE, unsaved},
    more, next_page, reply,
};
use crate::{
    error::ToolError,
    input, output,
    render::{self, BASIS, line, quoted, size, word},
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
    let next = next_step(&simulation, results.is_some());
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

/// What to call next, or what to know about results that can still change.
fn next_step(simulation: &Simulation, has_results: bool) -> Option<String> {
    match simulation.status {
        SimulationStatus::Running if simulation.end_unsaved => {
            let why = simulation.error.as_deref().unwrap_or_default();
            let next = unsaved(simulation.error_reason);
            Some(format!(
                "Warnings can be missing here until the end is saved. {why} {next}"
            ))
        }
        SimulationStatus::Running if has_results => Some(format!(
            "The run is still going and these numbers will change. {WAIT_MORE}"
        )),
        SimulationStatus::Running => Some(format!("Nobody has answered yet. {WAIT_MORE}")),
        SimulationStatus::Draft => Some("Call run_simulation first.".to_owned()),
        status if !has_results => Some(format!("Nobody answered. {}", run_again(status, None))),
        _ => None,
    }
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
            .map_or_else(|| "unknown".to_owned(), |stance| signed(stance, 1)),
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
