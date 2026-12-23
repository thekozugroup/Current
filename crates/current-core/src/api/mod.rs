//! The JSON surface. One table lists every route with its request and response types.
//! Both the dispatcher and the TypeScript contract are made from it.

pub mod types;
pub(crate) mod validate;
pub(crate) mod views;

use std::sync::Arc;

use serde::{Serialize, de::DeserializeOwned};
use ts_rs::TS;

use self::types::*;
use crate::{
    core::{Core, runtime},
    engine::Estimate,
    error::{ApiError, ErrorCode},
    metrics::{Comparison, Results},
    model::{Provider, Simulation, Space},
    providers::{ProviderPreset, presets},
};

/// Receives every route. Used to write the contract.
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
                    format!("There is no route named \"{route}\"."),
                )),
            }
        }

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
    /// Every configured provider, oldest first.
    "providers/list": Empty => Vec<Provider> = |core, _body| core.providers()?;
    /// Adds a provider.
    "providers/create": ProviderDraft => Provider = |core, body| core.create_provider(body)?;
    /// Changes a provider.
    "providers/update": ProviderUpdate => Provider = |core, body| core.update_provider(body)?;
    /// Deletes a provider and its saved key. Results of past runs stay.
    "providers/delete": IdRequest => Deleted = |core, body| core.delete_provider(&body.id)?;
    /// Sends one small request. Reports the time it took or the endpoint's error.
    "providers/test": ProviderProbe => ProviderTestResult = |core, body| core.test_provider(body).await?;
    /// Asks an endpoint which models it offers. Does not save them.
    "providers/models": ProviderProbe => ModelList = |core, body| core.list_models(body).await?;

    /// Simulations of one space or of all, newest first.
    "simulations/list": SimulationListRequest => Vec<SimulationSummary> = |core, body| core.simulations(body.space_id.as_deref())?;
    /// One simulation with its setup.
    "simulations/get": IdRequest => Simulation = |core, body| core.simulation(&body.id)?;
    /// Creates a draft.
    "simulations/create": SimulationCreate => Simulation = |core, body| core.create_simulation(body)?;
    /// Renames, moves or changes the setup of a simulation.
    "simulations/update": SimulationUpdate => Simulation = |core, body| core.update_simulation(body)?;
    /// Copies a setup into a new draft, keeping the statement and seed so both can be compared.
    "simulations/duplicate": SimulationDuplicate => Simulation = |core, body| core.duplicate_simulation(body)?;
    /// Deletes a simulation. Stops it first when it is running.
    "simulations/delete": IdRequest => Deleted = |core, body| core.delete_simulation(&body.id)?;
    /// Starts a draft, or a failed or cancelled simulation again from the beginning. Returns at once.
    "simulations/run": IdRequest => RunState = |core, body| core.run_simulation(&body.id)?;
    /// Asks a run to stop. What was collected is kept. The status changes within seconds.
    "simulations/cancel": IdRequest => RunState = |core, body| core.cancel_simulation(&body.id)?;
    /// Status, progress and cost of a run. Cheap to poll.
    "simulations/progress": IdRequest => RunState = |core, body| core.run_state(&body.id)?;
    /// Every metric and the written report. Null until the first answers are in.
    "simulations/results": IdRequest => Option<Results> = |core, body| core.results(&body.id)?;
    /// Agents, follow links and the state of everyone at each point of the run.
    "simulations/graph": IdRequest => Graph = |core, body| core.graph(&body.id)?;
    /// Posts, filtered by round, author, theme or kind.
    "simulations/posts": PostsRequest => PostList = |core, body| core.posts(&body)?;
    /// One agent with their views over time, posts and connections.
    "simulations/agent": AgentRequest => AgentDetail = |core, body| core.agent(&body.id, &body.agent_id)?;
    /// Model calls and tokens a setup will need, head counts per segment, and warnings.
    "simulations/estimate": EstimateRequest => Estimate = |core, body| core.estimate(body.config)?;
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
    Core::global()?.dispatch(route, body).await
}

impl Core {
    /// Like [`dispatch`], for a particular data folder.
    pub async fn dispatch(self: &Arc<Self>, route: &str, body: &str) -> Result<String, ApiError> {
        let (core, route, body) = (Arc::clone(self), route.to_owned(), body.to_owned());
        runtime()?
            .spawn(async move { handle(core, &route, &body).await })
            .await
            .unwrap_or_else(|_| {
                Err(ApiError::internal(
                    "Something went wrong inside Current. Try again.",
                ))
            })
    }
}

fn parse<T: DeserializeOwned>(body: &str) -> Result<T, ApiError> {
    let body = if body.trim().is_empty() { "{}" } else { body };
    serde_json::from_str(body).map_err(|error| {
        // Only the kind of problem: the full text can quote values such as a key.
        let text = error.to_string();
        let message = match text
            .split_once('`')
            .and_then(|(_, rest)| rest.split_once('`'))
        {
            Some((field, _)) if text.starts_with("missing field") => {
                return ApiError::invalid_field(field, format!("\"{field}\" is required."));
            }
            _ => format!(
                "The request body is not valid JSON for this route (line {}, column {}).",
                error.line(),
                error.column()
            ),
        };
        ApiError::new(ErrorCode::Invalid, message)
    })
}

fn encode<T: Serialize>(value: &T) -> Result<String, ApiError> {
    Ok(serde_json::to_string(value)?)
}
