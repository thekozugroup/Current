//! Spaces.

use std::collections::HashMap;

use current_core::{ErrorCode, Simulation, SpaceUpdate, limits};

use super::{Reply, count, fitting, more, next_page, reply};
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

pub(super) fn list_spaces(server: &Server, args: input::ListSpaces) -> Result<Reply, ToolError> {
    let all = server.core.spaces()?;
    let total = count(all.len());
    let offset = args.offset.unwrap_or(0);
    let from = all.into_iter().skip(offset as usize).map(space_out);
    let (spaces, lines) = fitting(from.collect(), 0, |space| {
        format!(
            "\n- {} ({} simulations), id `{}`{}",
            line(&space.name),
            space.simulations,
            space.id,
            if space.description.is_empty() {
                String::new()
            } else {
                format!(": {}", line(&space.description))
            }
        )
    });
    let next_offset = next_page(offset, spaces.len(), total);
    let mut text = match (total, spaces.len()) {
        (0, _) => "No spaces yet.".to_owned(),
        (_, 0) => format!("There are {total} spaces, so none from offset {offset} on."),
        _ => "Spaces:".to_owned(),
    };
    text.push_str(&lines.concat());
    text.push_str(&more(next_offset));
    reply(
        text,
        &output::Spaces {
            next_offset,
            spaces,
        },
    )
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
            "Created the space “{}”, id `{}`.",
            line(&space.name),
            space.id
        ),
        &space,
    )
}

fn in_use(ids: &str) -> ToolError {
    ToolError::field("name", format!("A space with this name exists, id {ids}."))
        .next("Use that space, or choose another name.")
}

pub(super) fn rename_space(server: &Server, args: input::RenameSpace) -> Result<Reply, ToolError> {
    let before = known_space(server, &args.space)?;
    let same_name = (args.name.as_ref()).is_some_and(|name| name.trim() == before.name);
    if args.description.is_none() {
        if same_name {
            return Err(ToolError::field("name", "The space has this name already."));
        }
        if args.name.is_none() {
            return Err(ToolError::new("Nothing was changed.")
                .next("Pass a new `name`, a new `description` or both."));
        }
    }
    let name = args.name.filter(|_| !same_name);
    if let Some(name) = &name {
        let others = ids_of(server, name.trim())?;
        if !others.is_empty() {
            return Err(in_use(&others.join(", ")));
        }
    }
    let (renamed, described) = (name.is_some(), args.description.is_some());
    let space = space_out(server.core.update_space(SpaceUpdate {
        id: before.id,
        name,
        description: args.description,
    })?);
    let mut text = if renamed {
        format!(
            "Renamed the space “{}” to “{}”, id `{}`.",
            line(&before.name),
            line(&space.name),
            space.id
        )
    } else {
        format!("The space “{}”, id `{}`.", line(&space.name), space.id)
    };
    if described {
        text.push_str(&match space.description.as_str() {
            "" => " It has no description now.".to_owned(),
            new => format!(" Its description is now: {}", line(new)),
        });
    }
    reply(text, &space)
}

pub(super) fn delete_space(server: &Server, args: input::DeleteSpace) -> Result<Reply, ToolError> {
    let space = known_space(server, &args.space)?;
    if !server.core.delete_empty_space(&space.id)? {
        return Err(ToolError::new(format!(
            "Nothing was deleted: “{}” has simulations in it.",
            line(&space.name)
        ))
        .next("Move them with update_simulation, then try again. list_simulations shows them."));
    }
    let result = output::Deleted {
        id: space.id,
        name: space.name,
        deleted: true,
    };
    reply(
        format!("Deleted the empty space “{}”.", line(&result.name)),
        &result,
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

/// The space that a simulation is in.
pub(super) fn space_of(server: &Server, simulation: &Simulation) -> Result<output::Ref, ToolError> {
    Ok(output::Ref {
        name: space_names(server)?
            .remove(&simulation.space_id)
            .unwrap_or_default(),
        id: simulation.space_id.clone(),
    })
}
