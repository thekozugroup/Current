//! `duplicate_simulation`: a copy with changes, and whether it can be compared with its
//! original.

use current_core::{Simulation, SimulationDuplicate, SimulationStatus, SimulationUpdate};

use super::{
    Reply,
    draft::{draft, draft_text, existing_text},
    once::earlier,
    reply,
    setup::{apply, change_lines, statement_gone},
};
use crate::{error::ToolError, input, output, render::line, server::Server};

pub(super) fn duplicate(server: &Server, args: input::Duplicate) -> Result<Reply, ToolError> {
    let _turn = args.idempotency_key.is_some().then(|| server.creating());
    let changes = args.changes.unwrap_or_default();
    // Asked again, the original may have changed or be gone. The copy is what counts.
    if let Some(copy) = earlier(server, args.idempotency_key.as_deref())? {
        return existing_copy(server, args.id, &copy, &changes);
    }
    let source = server.core.simulation(&args.id)?;
    check(server, &source, &changes)?;
    let made = server
        .core
        .find_or_duplicate_simulation(SimulationDuplicate {
            id: args.id.clone(),
            name: args.name,
            space_id: None,
            external_key: args.idempotency_key,
        })?;
    if !made.created {
        // Another process used the same key a moment ago.
        return existing_copy(server, args.id, &made.simulation, &changes);
    }
    // The copy carries the statement and seed that make the two comparable.
    let carried = made.simulation;
    let (copy, changed) = change_copy(server, &carried, &changes)?;
    let mut draft = draft(server, &copy)?;
    let (warnings, next) = comparability(source.status, &carried, &copy);
    draft
        .warnings
        .extend(warnings.into_iter().map(str::to_owned));
    let text = format!(
        "Created the draft “{}”, id `{}`.{}\n{}",
        line(&draft.name),
        draft.id,
        if changed.is_empty() {
            "\nNo changes: the setup is the same.".to_owned()
        } else {
            change_lines(&changed)
        },
        draft_text(&draft, next),
    );
    let result = output::Duplicated {
        draft,
        existed: false,
        source_id: args.id,
        changed,
    };
    reply(text, &result)
}

/// Checks the changes before anything is copied, so that a mistake leaves nothing behind.
fn check(server: &Server, source: &Simulation, changes: &input::Changes) -> Result<(), ToolError> {
    let mut config = source.config.clone();
    apply(server, &mut config, changes).map_err(|error| error.inside("changes"))?;
    server
        .core
        .estimate(config)
        .map_err(|error| ToolError::from(error).inside("changes"))?;
    Ok(())
}

/// Applies the changes to a new copy and says what they did. Deletes the copy when that
/// fails.
fn change_copy(
    server: &Server,
    copy: &Simulation,
    changes: &input::Changes,
) -> Result<(Simulation, Vec<String>), ToolError> {
    let mut config = copy.config.clone();
    let updated = apply(server, &mut config, changes).and_then(|changed| {
        let changed_copy = server.core.update_simulation(SimulationUpdate {
            id: copy.id.clone(),
            config: Some(config),
            expected_revision: Some(copy.revision),
            ..SimulationUpdate::default()
        })?;
        Ok((changed_copy, changed))
    });
    match updated {
        Ok((changed_copy, mut changed)) => {
            changed.extend(statement_gone(changes, &copy.config, &changed_copy.config));
            Ok((changed_copy, changed))
        }
        Err(error) => {
            server.core.delete_unused_draft(copy)?;
            Err(error.inside("changes"))
        }
    }
}

/// What makes the numbers of a copy and its original hard to compare, and the next step.
/// `carried` is the copy as it was before the changes.
fn comparability(
    source: SimulationStatus,
    carried: &Simulation,
    copy: &Simulation,
) -> (Vec<&'static str>, &'static str) {
    let mut warnings = Vec::new();
    if source == SimulationStatus::Draft
        && (copy.config.proposition.is_empty() || copy.config.seed.is_none())
    {
        warnings.push("The original has not run yet, so the two runs will write their own statement and seed. Run the original first, then duplicate it, to compare like with like.");
    }
    if copy.config.question != carried.config.question
        || copy.config.proposition != carried.config.proposition
    {
        warnings.push("The copy asks something else than the original or measures support against another statement, so comparing their numbers says little.");
    }
    let next = if warnings.is_empty() {
        "run_simulation with this id, then compare_simulations."
    } else {
        "run_simulation with this id."
    };
    (warnings, next)
}

/// The reply when the key of a copy was used before. Says so when that copy is not what this
/// call asks for: another call made it, or the first one ended before it was changed.
fn existing_copy(
    server: &Server,
    source_id: String,
    simulation: &Simulation,
    changes: &input::Changes,
) -> Result<Reply, ToolError> {
    let mut draft = draft(server, simulation)?;
    let missing = apply(server, &mut simulation.config.clone(), changes).unwrap_or_default();
    if !missing.is_empty() {
        draft.warnings.push(format!(
            "That simulation differs from what this call asks for. Missing: {}. Use another key for another copy, or change this one with update_simulation.",
            missing.join("; ")
        ));
    }
    let text = existing_text(&draft, simulation);
    let result = output::Duplicated {
        draft,
        source_id,
        changed: Vec::new(),
        existed: true,
    };
    reply(text, &result)
}
