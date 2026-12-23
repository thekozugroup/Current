//! Setting up simulations: list, create, change, duplicate and estimate.

use std::{
    hash::{BuildHasher, RandomState},
    time::Duration,
};

use current_core::{
    CopiedFrom, ErrorReason, Results, Simulation, SimulationConfig, SimulationCreate,
    SimulationDuplicate, SimulationStatus, SimulationUpdate,
};
use serde_json::{Map, Value};

use super::{
    Reply, count, fitting, more, next_page,
    providers::{find_provider, untested},
    reply,
    setup::{apply, config_from, model_for, problems},
    spaces::{known_space, space_for, space_names},
};
use crate::{
    error::{ToolError, tool_field},
    input,
    ledger::{set_aside, smaller_run},
    output,
    render::{clip, line, percent, word},
    server::Server,
};

/// The simulation that a copy was made from.
pub(super) fn original(from: CopiedFrom) -> output::Ref {
    output::Ref {
        id: from.id,
        name: from.name,
    }
}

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
    let of = (s.support_total)
        .map(|total| format!(" of {total} people"))
        .unwrap_or_default();
    let support = s
        .support
        .map(|share| format!(", support {}{of}{doubt}", percent(share)))
        .or_else(|| (s.support_total == Some(0)).then(|| ", no clear answers on support".into()))
        .unwrap_or_default();
    format!(
        "\n- {} / {} ({}{support}), created {}, id `{}`{}{}",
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

pub(super) fn cost(estimate: &current_core::Estimate) -> output::Cost {
    output::Cost {
        calls: estimate.calls,
        max_calls: estimate.max_calls,
        prompt_tokens: estimate.prompt_tokens,
        completion_tokens: estimate.completion_tokens,
    }
}

/// Why this server would refuse a run now, in advance. The engine decides when it starts.
fn over_limit(server: &Server, estimate: &current_core::Estimate) -> Option<String> {
    let (most, limit) = (estimate.max_calls, server.ledger.limits.calls);
    if most > limit {
        return Some(format!(
            "This run can send up to {most} requests to the endpoint and this server allows {limit} for one run, so it will refuse this one. {}",
            smaller_run()
        ));
    }
    server.ledger.shortage(&server.core, most)
}

/// The endpoint a saved setup names, when it still exists.
pub(super) fn provider_of(
    server: &Server,
    config: &SimulationConfig,
) -> Result<Option<current_core::Provider>, ToolError> {
    let Some(id) = &config.provider_id else {
        return Ok(None);
    };
    Ok(server.core.providers()?.into_iter().find(|p| &p.id == id))
}

/// A saved simulation with everything to know before running it.
fn draft(server: &Server, simulation: &Simulation) -> Result<output::Draft, ToolError> {
    let config = &simulation.config;
    let provider = provider_of(server, config)?;
    let estimate = server.core.estimate_for(&simulation.id, config.clone())?;
    let problems = problems(&estimate);
    let mut warnings = estimate.warnings.clone();
    warnings.extend(over_limit(server, &estimate));
    if simulation.status != SimulationStatus::Completed {
        warnings.extend(provider.as_ref().and_then(untested));
    }
    Ok(output::Draft {
        id: simulation.id.clone(),
        name: simulation.name.clone(),
        space: output::Ref {
            name: space_names(server)?
                .remove(&simulation.space_id)
                .unwrap_or_default(),
            id: simulation.space_id.clone(),
        },
        status: simulation.status.into(),
        revision: simulation.revision,
        ready: problems.is_empty(),
        problems,
        model: model_for(config, provider.as_ref()),
        provider: provider.map(|p| output::Ref {
            id: p.id,
            name: p.name,
        }),
        population_size: config.population.size,
        rounds: config.rounds,
        estimate: cost(&estimate),
        warnings,
    })
}

pub(super) fn warning_lines(warnings: &[String]) -> String {
    warnings
        .iter()
        .map(|warning| format!("\nWarning: {}", line(warning)))
        .collect()
}

pub(super) fn problem_lines(problems: &[output::Problem]) -> String {
    problems
        .iter()
        .map(|problem| format!("\n- `{}`: {}", problem.argument, problem.message))
        .collect()
}

/// Size, cost, warnings, and either the problems or the next step.
fn draft_text(draft: &output::Draft, next: &str) -> String {
    let provider = draft
        .provider
        .as_ref()
        .map_or("no endpoint".to_owned(), |p| format!("“{}”", line(&p.name)));
    let mut text = format!(
        "\n{} people, {} rounds, model {} on {provider}, {} requests to the endpoint planned, {} at most.{}",
        draft.population_size,
        draft.rounds,
        if draft.model.is_empty() {
            "not set".to_owned()
        } else {
            line(&draft.model)
        },
        draft.estimate.calls,
        draft.estimate.max_calls,
        warning_lines(&draft.warnings),
    );
    if draft.ready {
        text.push_str(&format!("\n\nNext: {next}"));
    } else {
        text.push_str(&format!(
            "\n\nIt cannot run yet:{}\n\nNext: Fix these with update_simulation.",
            problem_lines(&draft.problems)
        ));
    }
    text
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

/// The simulation an earlier call with this key made.
pub(super) fn earlier(server: &Server, key: Option<&str>) -> Result<Option<Simulation>, ToolError> {
    match key.map(str::trim) {
        None | Some("") => Ok(None),
        Some(key) => Ok(server.core.simulation_by_key(key)?),
    }
}

/// What to say when an idempotency key was used before.
fn existing_text(draft: &output::Draft, simulation: &Simulation) -> String {
    let next = match simulation.status {
        SimulationStatus::Draft => "run_simulation with this id.",
        _ => "get_simulation with this id.",
    };
    format!(
        "This idempotency key was used before, so nothing was created and the other arguments were ignored. It belongs to “{}”, id `{}`, which is {}.{}",
        line(&draft.name),
        draft.id,
        word(draft.status),
        draft_text(draft, next)
    )
}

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

fn change_lines(changed: &[String]) -> String {
    changed
        .iter()
        .map(|change| format!("\n- {change}"))
        .collect()
}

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
        match before.status {
            SimulationStatus::Running => {
                return Err(ToolError::new(
                    "This simulation is running, so its setup cannot change.",
                )
                .next(
                    "Wait for it with get_simulation, or stop it with cancel_simulation first.",
                ));
            }
            SimulationStatus::Completed => {
                return Err(ToolError::new(
                    "This simulation is completed, so its setup is fixed: its results belong to it.",
                )
                .next("Use duplicate_simulation with the same changes under `changes`."));
            }
            _ => {}
        }
    }
    let space = target
        .space
        .as_deref()
        .map(|wanted| known_space(server, wanted))
        .transpose()?;
    if let Some(name) = target.name.as_deref().map(str::trim)
        && name != before.name
    {
        changed.push(format!("Name: “{}”", line(name)));
    }
    if let Some(space) = space.as_ref().filter(|space| space.id != before.space_id) {
        changed.push(format!("Space: “{}”", line(&space.name)));
    }
    if changed.is_empty() {
        return Err(ToolError::new("Nothing would change.").next("Pass at least one new value."));
    }
    let discarded = if new_setup {
        run_data(server, &before)?
    } else {
        None
    };
    if let Some(what) = &discarded
        && !target.discard_previous.unwrap_or(false)
    {
        return Err(ToolError::field(
            "discard_previous",
            format!("A new setup deletes {what}. Pass true to agree."),
        )
        .next(KEEP));
    }
    if new_setup {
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
    if changes.proposition.is_none()
        && !before.config.proposition.is_empty()
        && after.config.proposition.is_empty()
    {
        changed.push(STATEMENT_GONE.to_owned());
    }
    let draft = draft(server, &after)?;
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
    reply(text, &result).map(Some)
}

/// What to do instead of agreeing to delete what a run collected.
pub(super) const KEEP: &str = "Read what is there with get_results, or keep it and work with a copy made with duplicate_simulation.";

const STATEMENT_GONE: &str =
    "Statement removed, because it no longer fits: the model writes a new one";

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

pub(super) fn duplicate(server: &Server, args: input::Duplicate) -> Result<Reply, ToolError> {
    let _turn = args.idempotency_key.is_some().then(|| server.creating());
    // Asked again, the original may have changed or be gone. The copy is what counts.
    if let Some(copy) = earlier(server, args.idempotency_key.as_deref())? {
        return existing_copy(server, args.id, &copy, &args.changes.unwrap_or_default());
    }
    let source = server.core.simulation(&args.id)?;
    let changes = args.changes.unwrap_or_default();
    // Checked before anything is copied, so that a mistake leaves nothing behind.
    let mut config = source.config.clone();
    apply(server, &mut config, &changes).map_err(|error| error.inside("changes"))?;
    server
        .core
        .estimate(config)
        .map_err(|error| ToolError::from(error).inside("changes"))?;
    let made = server
        .core
        .find_or_duplicate_simulation(SimulationDuplicate {
            id: args.id.clone(),
            name: args.name,
            space_id: None,
            external_key: args.idempotency_key,
        })?;
    let copy = made.simulation;
    if !made.created {
        // Another process used the same key a moment ago.
        return existing_copy(server, args.id, &copy, &changes);
    }
    // The copy carries the statement and seed that make the two comparable.
    let mut config = copy.config.clone();
    let updated = apply(server, &mut config, &changes).and_then(|changed| {
        let changed_copy = server.core.update_simulation(SimulationUpdate {
            id: copy.id.clone(),
            config: Some(config),
            expected_revision: Some(copy.revision),
            ..SimulationUpdate::default()
        })?;
        Ok((changed_copy, changed))
    });
    let carried = copy;
    let (copy, mut changed) = match updated {
        Ok(updated) => updated,
        Err(error) => {
            server.core.delete_unused_draft(&carried)?;
            return Err(error.inside("changes"));
        }
    };
    let mut draft = draft(server, &copy)?;
    let not_run = matches!(source.status, SimulationStatus::Draft)
        && (copy.config.proposition.is_empty() || copy.config.seed.is_none());
    if not_run {
        draft.warnings.push("The original has not run yet, so the two runs will write their own statement and seed. Run the original first, then duplicate it, to compare like with like.".to_owned());
    }
    let dropped = !carried.config.proposition.is_empty() && copy.config.proposition.is_empty();
    if dropped && changes.proposition.is_none() {
        changed.push(STATEMENT_GONE.to_owned());
    }
    let next = if copy.config.question != carried.config.question
        || copy.config.proposition != carried.config.proposition
    {
        draft.warnings.push("The copy asks something else than the original or measures support against another statement, so comparing their numbers says little.".to_owned());
        "run_simulation with this id."
    } else if not_run {
        "run_simulation with this id."
    } else {
        "run_simulation with this id, then compare_simulations."
    };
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

/// What the time of a run depends on. How long one reply takes is up to the endpoint.
fn time(calls: u32, concurrency: u32) -> String {
    format!(
        "Time: about {} times as long as one reply of the endpoint takes, with {concurrency} requests at once. A reply in a run takes longer than the one word that test_provider measures.",
        calls.div_ceil(concurrency.max(1))
    )
}

pub(super) fn estimate(server: &Server, args: input::Estimate) -> Result<Reply, ToolError> {
    let (id, name, provider, concurrency, estimate) = match (args.id, args.setup) {
        (Some(id), None) => {
            let simulation = server.core.simulation(&id)?;
            let concurrency = simulation.config.concurrency;
            let provider = provider_of(server, &simulation.config)?;
            let estimate = server.core.estimate_for(&id, simulation.config)?;
            let name = format!("“{}”", line(&simulation.name));
            (Some(id), name, provider, concurrency, estimate)
        }
        (None, Some(setup)) => {
            // Without an endpoint the numbers are the same. It is one more problem.
            let provider = match find_provider(server, setup.provider.as_deref()) {
                Err(error) if setup.provider.is_some() => return Err(error.inside("setup")),
                found => found.ok(),
            };
            let config = config_from(&setup, provider.as_ref().map(|p| p.id.clone()));
            let concurrency = config.concurrency;
            let estimate = server
                .core
                .estimate(config)
                .map_err(|error| ToolError::from(error).inside("setup"))?;
            (
                None,
                "This setup".to_owned(),
                provider,
                concurrency,
                estimate,
            )
        }
        _ => {
            return Err(ToolError::field(
                "id",
                "Give either `id` or `setup`, not both and not neither.",
            ));
        }
    };
    let breakdown: Map<String, Value> = match serde_json::to_value(&estimate.breakdown) {
        Ok(Value::Object(map)) => map
            .into_iter()
            .map(|(key, value)| (tool_field(&key), value))
            .collect(),
        _ => Map::new(),
    };
    let refusal = over_limit(server, &estimate);
    let (total_left, total_set_aside) = server.ledger.left(&server.core);
    let result = output::Estimate {
        id,
        cost: cost(&estimate),
        breakdown,
        run_limit: server.ledger.limits.calls,
        total_left,
        total_set_aside,
        within_limits: refusal.is_none(),
        problems: problems(&estimate),
        segments: estimate
            .segments
            .into_iter()
            .map(|s| output::SegmentSize {
                name: s.name,
                size: s.size,
            })
            .collect(),
        warnings: (estimate.warnings.into_iter())
            .chain(provider.as_ref().and_then(untested))
            .collect(),
        time: time(estimate.calls, concurrency),
    };
    let mut text = format!(
        "{name} plans {} requests to the endpoint and can send up to {}, with second questions after unclear answers. Requests that fail and are repeated count too, and the run ends when it has sent that many. That is roughly {} tokens sent and {} received. Limits compare with the upper number: this server allows {} for one run and has {} left in total{}.",
        result.cost.calls,
        result.cost.max_calls,
        result.cost.prompt_tokens,
        result.cost.completion_tokens,
        result.run_limit,
        result.total_left,
        set_aside(result.total_set_aside),
    );
    text.push_str(&format!("\n{}", result.time));
    if let Some(refusal) = refusal {
        text.push_str(&format!("\nWarning: {refusal}"));
    }
    if !result.segments.is_empty() {
        let sizes: Vec<_> = result
            .segments
            .iter()
            .map(|s| format!("{} {}", line(&s.name), s.size))
            .collect();
        text.push_str(&format!("\nPeople per segment: {}.", sizes.join(", ")));
    }
    text.push_str(&warning_lines(&result.warnings));
    if !result.problems.is_empty() {
        text.push_str(&format!(
            "\n\nIt cannot run yet:{}",
            problem_lines(&result.problems)
        ));
    }
    reply(text, &result)
}
