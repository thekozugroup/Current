//! `create_simulation`: a new draft, or the one that its idempotency key made before.

use current_core::Simulation;

use super::{
    Reply,
    draft::{draft, draft_text, existing_text},
    once::{earlier, make},
    providers::find_provider,
    reply,
    setup::config_from,
};
use crate::{error::ToolError, input, output, render::line, server::Server};

/// The reply when an idempotency key was used before.
fn existing(
    server: &Server,
    simulation: &Simulation,
    space_created: bool,
) -> Result<Reply, ToolError> {
    let draft = draft(server, simulation)?;
    let text = existing_text(&draft, simulation);
    let result = output::Created {
        draft,
        space_created,
        existed: true,
    };
    reply(text, &result)
}

pub(super) fn create(
    server: &Server,
    place: input::Place,
    setup: input::Setup,
) -> Result<Reply, ToolError> {
    let _turn = place.idempotency_key.is_some().then(|| server.creating());
    if let Some(simulation) = earlier(server, place.idempotency_key.as_deref())? {
        return existing(server, &simulation, false);
    }
    let provider = find_provider(server, setup.provider.as_deref())?;
    let made = make(server, &place, config_from(&setup, Some(provider.id)))?;
    if !made.created {
        return existing(server, &made.simulation, made.space_created);
    }
    let draft = draft(server, &made.simulation)?;
    let text = format!(
        "Created the draft “{}” in “{}”{}. Id `{}`.{}",
        line(&draft.name),
        line(&draft.space.name),
        if made.space_created {
            " (new space)"
        } else {
            ""
        },
        draft.id,
        draft_text(&draft, "run_simulation with this id."),
    );
    let result = output::Created {
        draft,
        space_created: made.space_created,
        existed: false,
    };
    reply(text, &result)
}
