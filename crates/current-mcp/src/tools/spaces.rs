//! Spaces.

use std::collections::HashMap;

use current_core::SpaceCreate;

use super::{Reply, reply};
use crate::{error::ToolError, input, output, render::line, server::Server};

fn space_out(space: current_core::Space) -> output::Space {
    output::Space {
        id: space.id,
        name: space.name,
        description: space.description,
        simulations: space.simulation_count,
    }
}

pub(super) fn list_spaces(server: &Server) -> Result<Reply, ToolError> {
    let spaces: Vec<_> = server.core.spaces()?.into_iter().map(space_out).collect();
    let mut text = if spaces.is_empty() {
        "No spaces yet.".to_owned()
    } else {
        "Spaces:".to_owned()
    };
    for space in &spaces {
        text.push_str(&format!(
            "\n- {} ({} simulations), id `{}`",
            line(&space.name),
            space.simulations,
            space.id
        ));
    }
    reply(text, &output::Spaces { spaces })
}

pub(super) fn create_space(server: &Server, args: input::CreateSpace) -> Result<Reply, ToolError> {
    let name = args.name.trim();
    if let Some(existing) = server.core.spaces()?.iter().find(|s| s.name == name) {
        return Err(ToolError::field(
            "name",
            format!("A space with this name exists, id {}.", existing.id),
        )
        .next("Use that space, or choose another name."));
    }
    let space = space_out(server.core.create_space(SpaceCreate {
        name: args.name,
        description: args.description,
    })?);
    reply(
        format!(
            "Created the space \"{}\", id `{}`.",
            line(&space.name),
            space.id
        ),
        &space,
    )
}

/// Finds a space by id or exact name. `None` when nothing matches.
pub(super) fn find_space(
    server: &Server,
    wanted: &str,
) -> Result<Option<current_core::Space>, ToolError> {
    let wanted = wanted.trim();
    let mut spaces = server.core.spaces()?;
    if let Some(at) = spaces.iter().position(|space| space.id == wanted) {
        return Ok(Some(spaces.swap_remove(at)));
    }
    spaces.retain(|space| space.name == wanted);
    if spaces.len() > 1 {
        let ids: Vec<_> = spaces.iter().map(|space| space.id.as_str()).collect();
        return Err(ToolError::field(
            "space",
            format!(
                "Several spaces have this name. Use an id: {}.",
                ids.join(", ")
            ),
        ));
    }
    Ok(spaces.pop())
}

/// Whether a text has the shape of one of Current's ids.
pub(super) fn is_id(text: &str) -> bool {
    text.len() == 36
        && text.chars().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

pub(super) fn space_names(server: &Server) -> Result<HashMap<String, String>, ToolError> {
    Ok(server
        .core
        .spaces()?
        .into_iter()
        .map(|space| (space.id, space.name))
        .collect())
}
