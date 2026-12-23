//! Making a simulation once, however often and from wherever it is asked for: spaces by their
//! name, simulations by their idempotency key.

use current_core::{Simulation, SimulationConfig, SimulationCreate};

use super::spaces::space_for;
use crate::{error::ToolError, input, server::Server};

/// The simulation an earlier call with this key made.
pub(super) fn earlier(server: &Server, key: Option<&str>) -> Result<Option<Simulation>, ToolError> {
    match key.map(str::trim) {
        None | Some("") => Ok(None),
        Some(key) => Ok(server.core.simulation_by_key(key)?),
    }
}

/// A simulation that was saved, or found by its idempotency key.
pub(super) struct Made {
    pub(super) simulation: Simulation,
    pub(super) created: bool,
    pub(super) space_created: bool,
}

/// Saves a setup in a space, which is created when its name is new. Spaces and keys are
/// looked up and made in one step by the engine, so that calls at the same time, also from
/// other processes, end up with one of each.
pub(super) fn make(
    server: &Server,
    place: &input::Place,
    config: SimulationConfig,
) -> Result<Made, ToolError> {
    let (space_id, space_created) = space_for(server, &place.space)?;
    let made = server
        .core
        .find_or_create_simulation(SimulationCreate {
            space_id: space_id.clone(),
            name: place.name.clone(),
            config: Some(config),
            external_key: place.idempotency_key.clone(),
        })
        .map_err(ToolError::from);
    let is_new = made.as_ref().is_ok_and(|made| made.created);
    // Kept when somebody else put something into it since.
    let removed = space_created && !is_new && server.core.delete_empty_space(&space_id)?;
    let made = made?;
    Ok(Made {
        space_created: space_created && !removed,
        simulation: made.simulation,
        created: made.created,
    })
}

/// Removes what [`make`] saved, when the run could not start. Leaves alone what somebody
/// changed since or got by the same idempotency key.
pub(super) fn undo(server: &Server, made: &Made) -> Result<(), ToolError> {
    let simulation = &made.simulation;
    if made.created {
        server.core.delete_unused_draft(simulation)?;
    }
    if made.space_created {
        server.core.delete_empty_space(&simulation.space_id)?;
    }
    Ok(())
}
