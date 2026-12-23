//! Spaces.

use std::collections::HashMap;

use current_core::{ErrorCode, SpaceUpdate, limits};

use super::{Reply, reply};
use crate::{
    error::ToolError,
    input, output,
    render::{clip, line},
    server::Server,
};

/// Longest description shown in lists.
const DESCRIPTION_SHOWN: usize = 300;

fn space_out(space: current_core::Space) -> output::Space {
    output::Space {
        id: space.id,
        name: space.name,
        description: clip(&space.description, DESCRIPTION_SHOWN),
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
            "\n- {} ({} simulations), id `{}`{}",
            line(&space.name),
            space.simulations,
            space.id,
            if space.description.is_empty() {
                String::new()
            } else {
                format!(": {}", line(&space.description))
            }
        ));
    }
    reply(text, &output::Spaces { spaces })
}

pub(super) fn create_space(server: &Server, args: input::CreateSpace) -> Result<Reply, ToolError> {
    // Checked first, because the description is added in a second step.
    let long = |text: &String| text.trim().chars().count() > limits::DESCRIPTION;
    if args.description.as_ref().is_some_and(long) {
        return Err(ToolError::field(
            "description",
            format!(
                "Shorten the description to {} characters.",
                limits::DESCRIPTION
            ),
        ));
    }
    let in_use = |ids: &str| {
        ToolError::field("name", format!("A space with this name exists, id {ids}."))
            .next("Use that space, or choose another name.")
    };
    let found = match server.core.find_or_create_space(&args.name) {
        Ok(found) => found,
        Err(error) if error.code == ErrorCode::Conflict => {
            return Err(in_use(&ids_of(server, &args.name)?.join(", ")));
        }
        Err(error) => return Err(error.into()),
    };
    if !found.created {
        return Err(in_use(&found.space.id));
    }
    let space = match args.description {
        None => found.space,
        Some(description) => server.core.update_space(SpaceUpdate {
            id: found.space.id,
            name: None,
            description: Some(description),
        })?,
    };
    let space = space_out(space);
    reply(
        format!(
            "Created the space \"{}\", id `{}`.",
            line(&space.name),
            space.id
        ),
        &space,
    )
}

/// Ids of all spaces with a name.
fn ids_of(server: &Server, name: &str) -> Result<Vec<String>, ToolError> {
    let spaces = server.core.spaces()?.into_iter();
    Ok(spaces
        .filter(|space| space.name == name.trim())
        .map(|space| space.id)
        .collect())
}

/// Finds the space a new simulation goes into, or makes it. Returns its id and whether it is
/// new.
pub(super) fn space_for(server: &Server, wanted: &str) -> Result<(String, bool), ToolError> {
    let wanted = wanted.trim();
    if server.core.spaces()?.iter().any(|space| space.id == wanted) {
        return Ok((wanted.to_owned(), false));
    }
    if is_id(wanted) {
        return Err(ToolError::field("space", "There is no space with this id.")
            .next("Call list_spaces, or pass a name to create a space."));
    }
    match server.core.find_or_create_space(wanted) {
        Ok(found) => Ok((found.space.id, found.created)),
        Err(error) if error.code == ErrorCode::Conflict => {
            Err(several(&ids_of(server, wanted)?.join(", ")))
        }
        Err(error) => Err(ToolError::from(error).renamed("name", "space")),
    }
}

fn several(ids: &str) -> ToolError {
    ToolError::field(
        "space",
        format!("Several spaces have this name. Use an id: {ids}."),
    )
}

/// Finds a space that has to exist.
pub(super) fn known_space(server: &Server, wanted: &str) -> Result<current_core::Space, ToolError> {
    find_space(server, wanted)?.ok_or_else(|| {
        ToolError::field("space", "There is no space with this id or name.")
            .next("Call list_spaces.")
    })
}

/// Finds a space by id or exact name. `None` when nothing matches.
fn find_space(server: &Server, wanted: &str) -> Result<Option<current_core::Space>, ToolError> {
    let wanted = wanted.trim();
    let mut spaces = server.core.spaces()?;
    if let Some(at) = spaces.iter().position(|space| space.id == wanted) {
        return Ok(Some(spaces.swap_remove(at)));
    }
    spaces.retain(|space| space.name == wanted);
    if spaces.len() > 1 {
        let ids: Vec<_> = spaces.iter().map(|space| space.id.as_str()).collect();
        return Err(several(&ids.join(", ")));
    }
    Ok(spaces.pop())
}

/// Whether a text has the shape of one of Current's ids.
fn is_id(text: &str) -> bool {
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
