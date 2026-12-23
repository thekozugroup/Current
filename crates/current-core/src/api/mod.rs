//! The JSON surface. One table lists every route with its request and response types.
//! Both the dispatcher and the TypeScript contract are made from it.

pub mod types;
pub(crate) mod validate;
pub(crate) mod views;

use std::{sync::Arc, time::Duration};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
#[cfg(feature = "contract")]
use ts_rs::TS;

use self::types::*;
use crate::{
    core::{Core, runtime},
    engine::Estimate,
    error::{ApiError, ErrorCode},
    keys,
    metrics::{Comparison, Results},
    model::{Provider, Simulation, Space},
    providers::{ProviderPreset, presets},
    util::{clip, quoted_last},
};

/// How long an app that quits waits for its runs. A stopped run ends within moments, so only a
/// database that cannot be written takes this long.
const QUIT_LIMIT: Duration = Duration::from_secs(5);

/// Receives every route. Used to write the contract.
#[cfg(feature = "contract")]
pub(crate) trait RouteVisitor {
    fn route<Request: TS + 'static, Response: TS + 'static>(&mut self, name: &str, about: &str);
}

macro_rules! routes {
    ($(
        #[doc = $about:literal]
        $name:literal: $request:ty => $response:ty = |$core:ident, $body:ident| $reply:expr;
    )*) => {
        async fn handle(core: Arc<Core>, route: &str, body: &str) -> Result<String, ApiError> {
            match route {
                $($name => {
                    let $core = &core;
                    let $body: $request = parse(body)?;
                    let reply: $response = $reply;
                    encode(&reply)
                })*
                _ => Err(ApiError::new(
                    ErrorCode::NotFound,
                    format!("There is no route named {}", quoted_last(route)),
                )),
            }
        }

        #[cfg(feature = "contract")]
        pub(crate) fn describe(visitor: &mut impl RouteVisitor) {
            $(visitor.route::<$request, $response>($name, $about.trim());)*
        }
    };
}

routes! {
    /// Version, data folder and whether there is any data yet.
    "app/info": Empty => AppInfo = |core, _body| core.info()?;
    /// Adds the sample space, or finds it when it is already there.
    "app/sample/load": Empty => SampleLoaded = |core, _body| core.load_sample()?;
    /// Stops every run of this program, as `simulations/cancel` does, and returns once each has stored how it ended, after 5 seconds at most. For an app that is about to quit.
    "app/runs/stop": Empty => RunsStopped = |core, _body| RunsStopped {
        still_running: core.stop_all_runs(QUIT_LIMIT).await?,
    };

    /// Every space and simulation. With the `version` of an earlier answer, only what changed since. Cheap to poll.
    "library/read": LibraryRequest => Library = |core, body| core.library(&body)?;

    /// Every space, oldest first.
    "spaces/list": Empty => Vec<Space> = |core, _body| core.spaces()?;
    /// Creates a space.
    "spaces/create": SpaceCreate => Space = |core, body| core.create_space(body)?;
    /// Renames a space or changes its notes.
    "spaces/update": SpaceUpdate => Space = |core, body| core.update_space(body)?;
    /// Deletes a space with all its simulations.
    "spaces/delete": IdRequest => Deleted = |core, body| core.delete_space(&body.id)?;

    /// Starting values for common endpoints.
    "providers/presets": Empty => Vec<ProviderPreset> = |_core, _body| presets();
    /// Every endpoint, oldest first.
    "providers/list": Empty => Vec<Provider> = |core, _body| core.providers()?;
    /// Adds an endpoint.
    "providers/create": ProviderDraft => Provider = |core, body| core.create_provider(body)?;
    /// Changes an endpoint.
    "providers/update": ProviderUpdate => Provider = |core, body| core.update_provider(body)?;
    /// Deletes an endpoint and its saved key. Results of past runs stay.
    "providers/delete": IdRequest => Deleted = |core, body| core.delete_provider(&body.id)?;
    /// Asks a model for one word or, when none is chosen, checks the address and the key. Reports the time it took or the endpoint's error.
    "providers/test": ProviderProbe => ProviderTestResult = |core, body| core.test_provider(body).await?;
    /// Asks an endpoint which models it offers for conversation, the newest first where it gives dates. Does not save them.
    "providers/models": ProviderProbe => ModelList = |core, body| core.list_models(body).await?;

    /// Simulations of one space or of all, newest first.
    "simulations/list": SimulationListRequest => Vec<SimulationSummary> = |core, body| core.simulations(body.space_id.as_deref())?;
    /// One simulation with its setup.
    "simulations/get": IdRequest => Simulation = |core, body| core.simulation(&body.id)?;
    /// Creates a draft. With an `externalKey` that is taken, returns that simulation instead.
    "simulations/create": SimulationCreate => Simulation = |core, body| core.create_simulation(body)?;
    /// Renames, moves or changes the setup of a simulation. New setup for a failed or cancelled one deletes its results and makes it a draft again.
    "simulations/update": SimulationUpdate => Simulation = |core, body| core.update_simulation(body)?;
    /// Copies a setup into a new draft, keeping the statement and seed so both can be compared.
    "simulations/duplicate": SimulationDuplicate => Simulation = |core, body| core.duplicate_simulation(body)?;
    /// Deletes a simulation. Stops it first when it is running.
    "simulations/delete": IdRequest => Deleted = |core, body| core.delete_simulation(&body.id)?;
    /// Starts a draft, or a failed or cancelled simulation again from the beginning. Returns at once.
    "simulations/run": RunRequest => RunState = |core, body| core.start_run(&body)?;
    /// Asks a run to stop. What was collected is kept. The status changes within seconds.
    "simulations/cancel": IdRequest => RunState = |core, body| core.cancel_simulation(&body.id)?;
    /// Status, progress and cost of a run. Cheap to poll.
    "simulations/progress": IdRequest => RunState = |core, body| core.run_state(&body.id)?;
    /// Every metric and the written report. Null until the first answers are in.
    "simulations/results": IdRequest => Option<Results> = |core, body| core.results(&body.id)?;
    /// People with their position, follow links and the state of everyone at each point of the run. With `run` and `after`, only the points that came since.
    "simulations/graph": GraphRequest => Graph = |core, body| core.graph_after(&body)?;
    /// Posts, filtered by round, author, theme or kind.
    "simulations/posts": PostsRequest => PostList = |core, body| core.posts(&body)?;
    /// One person with their views over time, posts and connections.
    "simulations/agent": AgentRequest => AgentDetail = |core, body| core.agent(&body.id, &body.agent_id)?;
    /// Model calls and tokens a setup will need, head counts per segment, warnings, and what keeps it from running.
    "simulations/estimate": EstimateRequest => Estimate = |core, body| match (&body.id, body.config) {
        (Some(id), Some(config)) => core.estimate_for(id, config)?,
        (Some(id), None) => core.estimate_saved(id)?,
        (None, Some(config)) => core.estimate(config)?,
        (None, None) => return Err(ApiError::invalid_field(
            "config",
            "Send a setup, or the id of a simulation.",
        )),
    };
    /// Differences between two simulations, with intervals.
    "simulations/compare": CompareRequest => Comparison = |core, body| core.compare(&body.a, &body.b)?;
    /// A Markdown report or a JSON file, as text for the caller to save.
    "simulations/export": ExportRequest => ExportedFile = |core, body| core.export(&body.id, body.format)?;

    /// Segments that fit a question, suggested by the chosen model.
    "population/suggest": PopulationSuggest => SuggestedPopulation = |core, body| core.suggest_population(body).await?;
}

/// Handles one request against the shared data folder.
///
/// Can be awaited from any thread and any executor: the work happens on a runtime this
/// crate owns. Never waits for a simulation to finish.
pub async fn dispatch(route: &str, body: &str) -> Result<String, ApiError> {
    // Opening the data folder can wait for another program.
    let core = join(runtime()?.spawn_blocking(Core::global).await)?;
    core.dispatch(route, body).await
}

/// The result of a task. One that panicked is an error like any other.
fn join<T>(ended: Result<Result<T, ApiError>, tokio::task::JoinError>) -> Result<T, ApiError> {
    ended.unwrap_or_else(|_| {
        Err(ApiError::internal(
            "Something went wrong inside Current. Try again.",
        ))
    })
}

impl Core {
    /// Like [`dispatch`], for a particular data folder.
    ///
    /// Each request gets a thread of its own from start to end. A route may wait for the
    /// database, for another program or for an endpoint, and may compute for long, without
    /// holding up the runs, which share the workers of the runtime. This is the one place
    /// that sees to it, so a new route has nothing to do.
    pub async fn dispatch(self: &Arc<Self>, route: &str, body: &str) -> Result<String, ApiError> {
        let (core, route, body) = (Arc::clone(self), route.to_owned(), body.to_owned());
        let runtime = runtime()?;
        let work = move || {
            let trace = &Arc::clone(&core).store.trace;
            trace.noted(&route, runtime.block_on(handle(core, &route, &body)))
        };
        join(runtime.spawn_blocking(work).await)
    }
}

fn parse<T: DeserializeOwned + Serialize>(body: &str) -> Result<T, ApiError> {
    let body = if body.trim().is_empty() { "{}" } else { body };
    let request: T = serde_json::from_str(body).map_err(|error| {
        // Only the kind of problem: the full text can quote values such as a key.
        let text = error.to_string();
        let message = match text
            .split_once('`')
            .and_then(|(_, rest)| rest.split_once('`'))
        {
            Some((field, _)) if text.starts_with("missing field") => {
                return ApiError::invalid_field(field, format!("“{field}” is required."));
            }
            _ => format!(
                "The request body is not valid JSON for this route (line {}, column {}).",
                error.line(),
                error.column()
            ),
        };
        ApiError::new(ErrorCode::Invalid, message)
    })?;
    // A misspelt field would otherwise fall back to its default without a word. What the
    // request type writes out is what it knows.
    let sent: Value = serde_json::from_str(body)?;
    let mut check = validate::Checker::default();
    unknown_fields(&sent, &serde_json::to_value(&request)?, "", &mut check);
    check.finish()?;
    Ok(request)
}

/// Reports every field that was sent and is not part of the request.
fn unknown_fields(sent: &Value, known: &Value, path: &str, check: &mut validate::Checker) {
    match (sent, known) {
        (Value::Object(sent), Value::Object(known)) => {
            for (name, value) in sent {
                let dot = if path.is_empty() { "" } else { "." };
                // Names can be long, and a value may have been sent as one by mistake.
                let shown = match keys::find(name) {
                    Some(_) => "[hidden]".to_owned(),
                    None => clip(name, 60),
                };
                let field = format!("{path}{dot}{shown}");
                match known.get(name) {
                    Some(known) => unknown_fields(value, known, &field, check),
                    None => {
                        let names: Vec<&str> = known.keys().map(String::as_str).collect();
                        let hint = if names.is_empty() {
                            "Leave it out.".to_owned()
                        } else {
                            format!("Use one of: {}.", names.join(", "))
                        };
                        check.require(
                            false,
                            field,
                            format!("There is no field named “{shown}” here. {hint}"),
                        );
                    }
                }
            }
        }
        (Value::Array(sent), Value::Array(known)) => {
            for (index, (sent, known)) in sent.iter().zip(known).enumerate() {
                unknown_fields(sent, known, &format!("{path}[{index}]"), check);
            }
        }
        _ => {}
    }
}

fn encode<T: Serialize>(value: &T) -> Result<String, ApiError> {
    Ok(serde_json::to_string(value)?)
}
