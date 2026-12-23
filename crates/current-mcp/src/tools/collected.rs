//! What a failed or cancelled run left behind. A new run or a new setup deletes it, so the
//! agent has to agree first.

use current_core::{Results, Simulation, SimulationStatus};

use crate::{error::ToolError, render::word, server::Server};

/// What to do instead of agreeing to delete what a run collected.
pub(super) const KEEP: &str = "Read what is there with get_results, or keep it and work with a copy made with duplicate_simulation.";

fn can_leave_something(status: SimulationStatus) -> bool {
    matches!(
        status,
        SimulationStatus::Failed | SimulationStatus::Cancelled
    )
}

/// What a failed or cancelled run left behind, in words. `None` when there is nothing.
/// `results` are those of the run, when they are at hand.
fn left_behind(status: SimulationStatus, results: Option<&Results>) -> Option<String> {
    if !can_leave_something(status) {
        return None;
    }
    // Nobody writes before the first answers, so without results there are no posts either.
    let results = results?;
    let posts = results.engagement.posts + results.engagement.replies;
    (results.answered > 0 || posts > 0).then(|| {
        format!(
            "{posts} posts and the answers of {} people from the {} run",
            results.answered,
            word(status)
        )
    })
}

/// [`left_behind`] for a simulation whose results are not at hand.
pub(super) fn run_data(
    server: &Server,
    simulation: &Simulation,
) -> Result<Option<String>, ToolError> {
    // Computing results takes long, so not for a run that cannot have left anything.
    if !can_leave_something(simulation.status) {
        return Ok(None);
    }
    let results = server.core.results(&simulation.id)?;
    Ok(left_behind(simulation.status, results.as_ref()))
}

/// The step that runs a failed or cancelled simulation again, as it has to be called.
pub(super) fn run_again(status: SimulationStatus, results: Option<&Results>) -> String {
    match left_behind(status, results) {
        Some(_) => "To start again from the beginning, call run_simulation with discard_previous: true. That deletes what was collected.",
        None => "run_simulation starts again from the beginning.",
    }
    .to_owned()
}
