//! `list_simulations`: the rows, their text and the pages.

use super::{
    Reply, count, fitting, more, next_page, reply,
    spaces::{known_space, space_names},
};
use crate::{
    error::ToolError,
    input, output,
    render::{clip, line, percent, word},
    server::Server,
};

const PAGE: u32 = 25;
const LARGEST_PAGE: u32 = 100;
/// Longest question in a list.
const QUESTION: usize = 200;

fn simulation_line(s: &output::SimulationRow) -> String {
    let doubt = match s.support_in_doubt {
        Some(true) => ", in doubt",
        Some(false) => "",
        None => ", missing answers not counted",
    };
    let unknown = match s.unusable {
        None => ", not checked whether it can be used: see get_results",
        Some(_) => "",
    };
    let of = (s.support_total)
        .map(|total| format!(" of {total} people"))
        .unwrap_or_default();
    let support = s
        .support
        .map(|share| format!(", support {}{of}{doubt}{unknown}", percent(share)))
        .or_else(|| (s.support_total == Some(0)).then(|| ", no clear answers on support".into()))
        .unwrap_or_default();
    let first = if s.unusable == Some(true) {
        "Not to be used: "
    } else {
        ""
    };
    format!(
        "\n- {first}{} / {} ({}{support}), created {}, id `{}`{}{}",
        line(&s.space.name),
        line(&s.name),
        word(s.status),
        s.created_at,
        s.id,
        (s.copied_from.as_ref()).map_or_else(String::new, |id| format!(", copy of `{id}`")),
        (s.error.as_ref()).map_or_else(String::new, |error| format!(". {}", line(error)))
    )
}

pub(super) fn list_simulations(
    server: &Server,
    args: input::ListSimulations,
) -> Result<Reply, ToolError> {
    let limit = args.limit.unwrap_or(PAGE);
    if !(1..=LARGEST_PAGE).contains(&limit) {
        return Err(ToolError::field(
            "limit",
            "Choose between 1 and 100 simulations.",
        ));
    }
    let offset = args.offset.unwrap_or(0);
    let space = args
        .space
        .as_deref()
        .map(|wanted| known_space(server, wanted))
        .transpose()?;
    let names = space_names(server)?;
    let mut all = server
        .core
        .simulations(space.as_ref().map(|s| s.id.as_str()))?;
    let any = !all.is_empty();
    if let Some(status) = args.status {
        all.retain(|simulation| input::Status::from(simulation.status) == status);
    }
    let total = count(all.len());
    let rows = all
        .into_iter()
        .skip(offset as usize)
        .take(limit as usize)
        .map(|s| output::SimulationRow {
            unusable: s.headline.as_ref().and_then(|h| h.unusable),
            support: s.headline.as_ref().and_then(|h| h.support.known()),
            support_total: s.headline.as_ref().map(|h| h.support.total),
            support_in_doubt: (s.headline.as_ref())
                .and_then(|h| h.support_responses)
                .map(|responses| responses.in_doubt),
            status: s.status.into(),
            space: output::Ref {
                name: names.get(&s.space_id).cloned().unwrap_or_default(),
                id: s.space_id,
            },
            id: s.id,
            name: s.name,
            question: clip(&s.question, QUESTION),
            rounds: s.rounds,
            population_size: s.population_size,
            error: s.error.map(|error| clip(&error, QUESTION)),
            copied_from: s.copied_from.map(|from| from.id),
            created_at: s.created_at,
        })
        .collect();
    let (simulations, lines) = fitting(rows, 0, simulation_line);
    let next_offset = next_page(offset, simulations.len(), total);
    let mut text = match (total, simulations.len()) {
        (0, _) if any => "No simulation has this status.".to_owned(),
        (0, _) => "No simulations yet.".to_owned(),
        (_, 0) => format!("There are {total} simulations, so none from offset {offset} on."),
        (_, shown) => format!("{shown} of {total} simulations, newest first:"),
    };
    text.push_str(&lines.concat());
    text.push_str(&more(next_offset));
    let result = output::Simulations {
        total,
        next_offset,
        simulations,
    };
    reply(text, &result)
}
