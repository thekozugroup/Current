//! Setting up simulations: list, create, change, duplicate and estimate.

use current_core::{
    PostsRequest, Simulation, SimulationConfig, SimulationCreate, SimulationDuplicate,
    SimulationStatus, SimulationUpdate, SpaceCreate,
};
use serde_json::{Map, Value};

use super::{
    Reply,
    providers::find_provider,
    reply,
    setup::{apply, config_from, model_for, problems},
    spaces::{find_space, is_id, known_space, space_names},
};
use crate::{
    error::{ToolError, tool_field},
    input, output,
    render::{self, clip, line, percent},
    server::Server,
};

const PAGE: u32 = 25;
const LARGEST_PAGE: u32 = 100;
/// Longest question in a list.
const QUESTION: usize = 200;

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
    let all = server
        .core
        .simulations(space.as_ref().map(|s| s.id.as_str()))?;
    let total = u32::try_from(all.len()).unwrap_or(u32::MAX);
    let simulations: Vec<_> = all
        .into_iter()
        .skip(offset as usize)
        .take(limit as usize)
        .map(|s| output::SimulationRow {
            support: s.headline.as_ref().map(|h| h.support.share),
            status: render::status(s.status).to_owned(),
            space: output::Ref {
                name: names.get(&s.space_id).cloned().unwrap_or_default(),
                id: s.space_id,
            },
            id: s.id,
            name: s.name,
            question: clip(&s.question, QUESTION),
            rounds: s.rounds,
            population_size: s.population_size,
            created_at: s.created_at,
        })
        .collect();
    let end = offset.saturating_add(u32::try_from(simulations.len()).unwrap_or(u32::MAX));
    let next_offset = (end < total && !simulations.is_empty()).then_some(end);
    let mut text = match (total, simulations.len()) {
        (0, _) => "No simulations yet.".to_owned(),
        (_, 0) => format!("There are {total} simulations, so none from offset {offset} on."),
        (_, shown) => format!("{shown} of {total} simulations, newest first:"),
    };
    for s in &simulations {
        let support = s
            .support
            .map(|share| format!(", support {}", percent(share)))
            .unwrap_or_default();
        text.push_str(&format!(
            "\n- {} / {} ({}{support}), created {}, id `{}`",
            line(&s.space.name),
            line(&s.name),
            s.status,
            s.created_at,
            s.id
        ));
    }
    if let Some(next) = next_offset {
        text.push_str(&format!("\n\nMore with offset {next}."));
    }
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
        prompt_tokens: estimate.prompt_tokens,
        completion_tokens: estimate.completion_tokens,
    }
}

/// Refuses a run that is expected to need more model calls than the user allows.
pub(super) fn check_cost(server: &Server, cost: &output::Cost) -> Result<(), ToolError> {
    let limit = server.limits.calls;
    if cost.calls <= limit {
        return Ok(());
    }
    Err(ToolError::new(format!(
        "Nothing was started: this run is expected to make {} model calls (about {} tokens sent and {} received), and the limit is {limit} calls for one run.",
        cost.calls, cost.prompt_tokens, cost.completion_tokens
    ))
    .next("Either use fewer people or rounds, or ask the user to raise the limit with --max-calls-per-run or CURRENT_MCP_MAX_CALLS in the MCP client's configuration. You cannot raise it yourself."))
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
    let problems = problems(config, provider.as_ref());
    let mut warnings = estimate.warnings.clone();
    if estimate.calls > server.limits.calls {
        warnings.push(format!(
            "This server allows {} model calls for one run, so it will refuse this one. Use fewer people or rounds, or ask the user to raise the limit.",
            server.limits.calls
        ));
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
        status: render::status(simulation.status).to_owned(),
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
        .map_or("no endpoint".to_owned(), |p| {
            format!("\"{}\"", line(&p.name))
        });
    let mut text = format!(
        "\n{} people, {} rounds, model {} on {provider}, about {} model calls.{}",
        draft.population_size,
        draft.rounds,
        if draft.model.is_empty() {
            "not set".to_owned()
        } else {
            line(&draft.model)
        },
        draft.estimate.calls,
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

/// A simulation that was just saved.
pub(super) struct Made {
    pub(super) simulation: Simulation,
    pub(super) space_created: bool,
}

/// Saves a setup in a space, which is created when its name is new.
pub(super) fn make(
    server: &Server,
    place: &input::Place,
    config: SimulationConfig,
) -> Result<Made, ToolError> {
    let (space, space_created) = match find_space(server, &place.space)? {
        Some(space) => (space, false),
        None if is_id(place.space.trim()) => {
            return Err(ToolError::field("space", "There is no space with this id.")
                .next("Call list_spaces, or pass a name to create a space."));
        }
        None => {
            let created = server
                .core
                .create_space(SpaceCreate {
                    name: place.space.clone(),
                    description: None,
                })
                .map_err(|error| ToolError::from(error).renamed("name", "space"))?;
            (created, true)
        }
    };
    let made = server.core.create_simulation(SimulationCreate {
        space_id: space.id.clone(),
        name: place.name.clone(),
        config: Some(config),
        external_key: place.idempotency_key.clone(),
    });
    match made {
        Ok(simulation) => Ok(Made {
            simulation,
            space_created,
        }),
        Err(error) => {
            if space_created {
                server.core.delete_space(&space.id)?;
            }
            Err(error.into())
        }
    }
}

/// Removes what [`make`] saved, when the run could not start.
pub(super) fn undo(server: &Server, made: &Made) -> Result<(), ToolError> {
    server.core.delete_simulation(&made.simulation.id)?;
    if made.space_created {
        server.core.delete_space(&made.simulation.space_id)?;
    }
    Ok(())
}

/// The simulation an earlier call with this key made.
pub(super) fn earlier(
    server: &Server,
    place: &input::Place,
) -> Result<Option<Simulation>, ToolError> {
    match place.idempotency_key.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(key) => Ok(server.core.simulation_by_key(key)?),
    }
}

pub(super) fn create(
    server: &Server,
    place: input::Place,
    setup: input::Setup,
) -> Result<Reply, ToolError> {
    let _turn = place.idempotency_key.is_some().then(|| server.creating());
    if let Some(simulation) = earlier(server, &place)? {
        let draft = draft(server, &simulation)?;
        let next = match simulation.status {
            SimulationStatus::Draft => "run_simulation with this id.",
            _ => "get_simulation with this id.",
        };
        let text = format!(
            "This idempotency key was used before, so nothing was created and the other arguments were ignored. It belongs to \"{}\", id `{}`, which is {}.{}",
            line(&draft.name),
            draft.id,
            draft.status,
            draft_text(&draft, next)
        );
        let result = output::Created {
            draft,
            space_created: false,
            existed: true,
        };
        return reply(text, &result);
    }
    let provider = find_provider(server, setup.provider.as_deref())?;
    let made = make(server, &place, config_from(&setup, Some(provider.id)))?;
    let draft = draft(server, &made.simulation)?;
    let text = format!(
        "Created the draft \"{}\" in \"{}\"{}. Id `{}`.{}",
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

/// What a failed or cancelled run left behind, in words. `None` when there is nothing.
pub(super) fn run_data(
    server: &Server,
    simulation: &Simulation,
) -> Result<Option<String>, ToolError> {
    if !matches!(
        simulation.status,
        SimulationStatus::Failed | SimulationStatus::Cancelled
    ) {
        return Ok(None);
    }
    let answered = server
        .core
        .results(&simulation.id)?
        .map_or(0, |results| results.answered);
    let posts = server
        .core
        .posts(&PostsRequest {
            id: simulation.id.clone(),
            round: None,
            agent_id: None,
            theme_id: None,
            kind: None,
            offset: None,
            limit: Some(1),
        })?
        .total;
    Ok((answered > 0 || posts > 0).then(|| {
        format!(
            "{posts} posts and the answers of {answered} people from the {} run",
            render::status(simulation.status)
        )
    }))
}

fn change_lines(changed: &[String]) -> String {
    changed
        .iter()
        .map(|change| format!("\n- {change}"))
        .collect()
}

pub(super) fn update(
    server: &Server,
    target: input::Target,
    changes: input::Changes,
) -> Result<Reply, ToolError> {
    let before = server.core.simulation(&target.id)?;
    let mut config = before.config.clone();
    let mut changed = apply(server, &mut config, &changes)?;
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
        changed.push(format!("Name: \"{}\"", line(name)));
    }
    if let Some(space) = space.as_ref().filter(|space| space.id != before.space_id) {
        changed.push(format!("Space: \"{}\"", line(&space.name)));
    }
    if changed.is_empty() {
        return Err(ToolError::new("Nothing would change.").next("Pass at least one new value."));
    }
    let discarded = if new_setup {
        run_data(server, &before)?
    } else {
        None
    };
    let after = server.core.update_simulation(SimulationUpdate {
        id: before.id.clone(),
        name: target.name,
        space_id: space.map(|space| space.id),
        config: new_setup.then_some(config),
        ..SimulationUpdate::default()
    })?;
    if changes.proposition.is_none()
        && !before.config.proposition.is_empty()
        && after.config.proposition.is_empty()
    {
        changed.push(
            "Statement removed, because it no longer fits: the model writes a new one".to_owned(),
        );
    }
    let draft = draft(server, &after)?;
    let lost = discarded
        .as_ref()
        .map(|what| format!("\nDeleted, because the setup changed: {what}."))
        .unwrap_or_default();
    let next = match after.status {
        SimulationStatus::Completed => "get_results with this id.",
        SimulationStatus::Running => "get_simulation with this id.",
        _ => "run_simulation with this id.",
    };
    let text = format!(
        "Changed \"{}\", id `{}`.{}{lost}\n{}",
        line(&draft.name),
        draft.id,
        change_lines(&changed),
        draft_text(&draft, next),
    );
    let result = output::Updated {
        draft,
        changed,
        discarded,
    };
    reply(text, &result)
}

pub(super) fn duplicate(server: &Server, args: input::Duplicate) -> Result<Reply, ToolError> {
    let source = server.core.simulation(&args.id)?;
    let changes = args.changes.unwrap_or_default();
    // Checked before anything is copied, so that a mistake leaves nothing behind.
    let mut config = source.config.clone();
    apply(server, &mut config, &changes).map_err(|error| error.inside("changes"))?;
    server
        .core
        .estimate(config)
        .map_err(|error| ToolError::from(error).inside("changes"))?;
    let copy = server.core.duplicate_simulation(SimulationDuplicate {
        id: args.id.clone(),
        name: args.name,
        space_id: None,
    })?;
    // The copy carries the statement and seed that make the two comparable.
    let mut config = copy.config.clone();
    let updated = apply(server, &mut config, &changes).and_then(|changed| {
        let copy = server.core.update_simulation(SimulationUpdate {
            id: copy.id.clone(),
            config: Some(config),
            ..SimulationUpdate::default()
        })?;
        Ok((copy, changed))
    });
    let (copy, changed) = match updated {
        Ok(updated) => updated,
        Err(error) => {
            server.core.delete_simulation(&copy.id)?;
            return Err(error.inside("changes"));
        }
    };
    let mut draft = draft(server, &copy)?;
    let not_run = matches!(source.status, SimulationStatus::Draft)
        && (copy.config.proposition.is_empty() || copy.config.seed.is_none());
    if not_run {
        draft.warnings.push("The original has not run yet, so the two runs will write their own statement and seed. Run the original first, then duplicate it, to compare like with like.".to_owned());
    }
    let text = format!(
        "Created the draft \"{}\", id `{}`.{}\n{}",
        line(&draft.name),
        draft.id,
        if changed.is_empty() {
            "\nNo changes: the setup is the same.".to_owned()
        } else {
            change_lines(&changed)
        },
        draft_text(
            &draft,
            "run_simulation with this id, then compare_simulations."
        ),
    );
    let result = output::Duplicated {
        draft,
        source_id: args.id,
        changed,
    };
    reply(text, &result)
}

pub(super) fn estimate(server: &Server, args: input::Estimate) -> Result<Reply, ToolError> {
    let (id, name, estimate, problems) = match (args.id, args.setup) {
        (Some(id), None) => {
            let simulation = server.core.simulation(&id)?;
            let provider = provider_of(server, &simulation.config)?;
            let problems = problems(&simulation.config, provider.as_ref());
            let estimate = server.core.estimate_for(&id, simulation.config)?;
            let name = format!("\"{}\"", line(&simulation.name));
            (Some(id), name, estimate, problems)
        }
        (None, Some(setup)) => {
            let provider = find_provider(server, setup.provider.as_deref());
            // Without an endpoint the numbers are the same. It is one more problem.
            let provider = match provider {
                Err(error) if setup.provider.is_some() => return Err(error.inside("setup")),
                found => found.ok(),
            };
            let config = config_from(&setup, provider.as_ref().map(|p| p.id.clone()));
            let problems = problems(&config, provider.as_ref());
            let estimate = server
                .core
                .estimate(config)
                .map_err(|error| ToolError::from(error).inside("setup"))?;
            (None, "This setup".to_owned(), estimate, problems)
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
    let result = output::Estimate {
        id,
        cost: cost(&estimate),
        breakdown,
        max_calls: server.limits.calls,
        within_limit: estimate.calls <= server.limits.calls,
        segments: estimate
            .segments
            .into_iter()
            .map(|s| output::SegmentSize {
                name: s.name,
                size: s.size,
            })
            .collect(),
        problems,
        warnings: estimate.warnings,
    };
    let mut text = format!(
        "{name} is expected to make {} model calls (before retries), with roughly {} tokens sent and {} received. This server allows {} calls for one run{}.",
        result.cost.calls,
        result.cost.prompt_tokens,
        result.cost.completion_tokens,
        result.max_calls,
        if result.within_limit {
            ""
        } else {
            ", so it would refuse this one. Use fewer people or rounds, or ask the user to raise the limit"
        }
    );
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
