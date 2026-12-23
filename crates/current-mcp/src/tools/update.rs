//! `update_simulation`: changes to a setup, its name or its space, also when somebody else
//! changes it at the same moment.

use std::{
    hash::{BuildHasher, RandomState},
    time::Duration,
};

use current_core::{ErrorReason, Simulation, SimulationStatus, SimulationUpdate, Space};

use super::{
    Reply,
    collected::{KEEP, run_again, run_data},
    draft::{draft, draft_text},
    reply,
    setup::{apply, change_lines, statement_gone},
    spaces::known_space,
};
use crate::{error::ToolError, input, output, render::line, server::Server};

/// How often a change is applied again to a setup that somebody else changed meanwhile.
const TRIES: usize = 5;

/// A pause before another try, random so that calls that got in each other's way do not do
/// it again: up to 10 ms after the first try and up to 10 ms more after each other one.
fn pause(tried: u64) {
    let random = RandomState::new().hash_one(tried);
    std::thread::sleep(Duration::from_micros(random % (tried * 10_000)));
}

pub(super) fn update(
    server: &Server,
    target: &input::Target,
    changes: &input::Changes,
) -> Result<Reply, ToolError> {
    for tried in 0..TRIES {
        if tried > 0 {
            pause(tried as u64);
        }
        if let Some(done) = try_update(server, target, changes)? {
            return Ok(done);
        }
    }
    Err(ToolError::new(format!(
        "Nothing was changed: something else changed this simulation {TRIES} times while the call was working."
    ))
    .next("Read it with get_simulation, then call update_simulation again."))
}

/// Applies the changes to the setup as it is now. `None` when it changed in between, so
/// that they have to be applied to the new one.
fn try_update(
    server: &Server,
    target: &input::Target,
    changes: &input::Changes,
) -> Result<Option<Reply>, ToolError> {
    let before = server.core.simulation(&target.id)?;
    let mut config = before.config.clone();
    let mut changed = apply(server, &mut config, changes)?;
    let new_setup = !changed.is_empty();
    if new_setup {
        setup_can_change(before.status)?;
    }
    let space = target
        .space
        .as_deref()
        .map(|wanted| known_space(server, wanted))
        .transpose()?;
    changed.extend(place_lines(target, &before, space.as_ref()));
    if changed.is_empty() {
        return Err(ToolError::new("Nothing would change.").next("Pass at least one new value."));
    }
    let mut discarded = None;
    if new_setup {
        discarded = agreed_to_delete(server, target, &before)?;
        // What the run sent is deleted with it, so it is counted first.
        server.ledger.settle(&server.core);
    }
    let after = match server.core.update_simulation(SimulationUpdate {
        id: before.id.clone(),
        name: target.name.clone(),
        space_id: space.map(|space| space.id),
        config: new_setup.then_some(config),
        expected_revision: Some(before.revision),
    }) {
        Ok(after) => after,
        Err(error) if error.reason == Some(ErrorReason::RevisionChanged) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    changed.extend(statement_gone(changes, &before.config, &after.config));
    updated(server, &after, changed, discarded).map(Some)
}

/// An error when the setup of a simulation with this status is fixed.
fn setup_can_change(status: SimulationStatus) -> Result<(), ToolError> {
    match status {
        SimulationStatus::Running => Err(ToolError::new(
            "This simulation is running, so its setup cannot change.",
        )
        .next("Wait for it with get_simulation, or stop it with cancel_simulation first.")),
        SimulationStatus::Completed => Err(ToolError::new(
            "This simulation is completed, so its setup is fixed: its results belong to it.",
        )
        .next("Use duplicate_simulation with the same changes under `changes`.")),
        SimulationStatus::Draft | SimulationStatus::Failed | SimulationStatus::Cancelled => Ok(()),
    }
}

/// What changes about the name and the space.
fn place_lines(target: &input::Target, before: &Simulation, space: Option<&Space>) -> Vec<String> {
    let name = target.name.as_deref().map(str::trim);
    let name = name.filter(|name| *name != before.name);
    let space = space.filter(|space| space.id != before.space_id);
    name.map(|name| format!("Name: “{}”", line(name)))
        .into_iter()
        .chain(space.map(|space| format!("Space: “{}”", line(&space.name))))
        .collect()
}

/// What a new setup deletes, once the caller has agreed to it.
fn agreed_to_delete(
    server: &Server,
    target: &input::Target,
    before: &Simulation,
) -> Result<Option<String>, ToolError> {
    let collected = run_data(server, before)?;
    match &collected {
        Some(what) if !target.discard_previous.unwrap_or(false) => Err(ToolError::field(
            "discard_previous",
            format!("A new setup deletes {what}. Pass true to agree."),
        )
        .next(KEEP)),
        _ => Ok(collected),
    }
}

/// The reply about a simulation that was changed.
fn updated(
    server: &Server,
    after: &Simulation,
    changed: Vec<String>,
    discarded: Option<String>,
) -> Result<Reply, ToolError> {
    let draft = draft(server, after)?;
    let lost = discarded
        .as_ref()
        .map(|what| format!("\nDeleted, because the setup changed: {what}."))
        .unwrap_or_default();
    let next = match after.status {
        SimulationStatus::Completed => "get_results with this id.".to_owned(),
        SimulationStatus::Running => "get_simulation with this id.".to_owned(),
        SimulationStatus::Draft => "run_simulation with this id.".to_owned(),
        SimulationStatus::Failed | SimulationStatus::Cancelled => {
            run_again(after.status, server.core.results(&after.id)?.as_ref())
        }
    };
    let text = format!(
        "Changed “{}”, id `{}`, now revision {}.{}{lost}\n{}",
        line(&draft.name),
        draft.id,
        draft.revision,
        change_lines(&changed),
        draft_text(&draft, &next),
    );
    let result = output::Updated {
        draft,
        changed,
        discarded,
    };
    reply(text, &result)
}
