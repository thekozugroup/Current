//! Every operation as a typed method. The JSON routes and the MCP server both end here.

use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::{Duration, Instant},
};

use tokio::runtime::Runtime;
use tokio_util::sync::CancellationToken;

use crate::{
    api::{types::*, validate, views},
    engine::{self, Estimate, Live, Run, prompts},
    error::{ApiError, ErrorCode},
    layout,
    metrics::{self, Comparison, Results},
    model::{
        KeySource, Provider, ProviderKind, Segment, Simulation, SimulationConfig, SimulationStatus,
        Space, Usage,
    },
    providers::{
        self, ChatRequest, Endpoint, ModelClient, ProviderError, RetryPolicy, Role,
        is_secret_header, json, normalize_base_url,
    },
    report::export,
    sample,
    secrets::{HIDDEN, ProviderSecrets, Secret, SecretStore},
    statement::{self, Origin},
    storage::{RunData, RunStart, Store},
    util::{clip, new_id, now, one_line, round_to},
};

const DEFAULT_TIMEOUT: u32 = 120;

/// The runtime every model call and run lives on. Created on first use.
pub(crate) fn runtime() -> Result<&'static Runtime, ApiError> {
    static RUNTIME: OnceLock<Option<Runtime>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(4)
                .thread_name("current-core")
                .enable_all()
                .build()
                .ok()
        })
        .as_ref()
        .ok_or_else(|| ApiError::internal("Current could not start its worker threads."))
}

/// Settings that tests change.
#[derive(Debug, Clone, Default)]
pub struct CoreOptions {
    /// How model calls are retried.
    pub retry: RetryPolicy,
}

/// A run going on in this process.
struct ActiveRun {
    /// Tells this run from a later one of the same simulation.
    token: String,
    stop: CancellationToken,
}

/// One data folder and the runs this process has going in it.
pub struct Core {
    data_dir: PathBuf,
    store: Arc<Store>,
    secrets: SecretStore,
    runs: Arc<Mutex<HashMap<String, ActiveRun>>>,
    options: CoreOptions,
    /// Graph positions of the runs looked at last, by simulation id.
    layouts: Mutex<Vec<(String, Layout)>>,
}

/// Graph positions, and the first agent of the run they belong to: a simulation that ran
/// again has other people.
#[derive(Clone)]
struct Layout {
    first_agent: String,
    points: Arc<Vec<(f64, f64)>>,
}

/// Simulations whose graph positions are kept in memory.
const KEPT_LAYOUTS: usize = 32;

impl std::fmt::Debug for Core {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Core")
            .field("data_dir", &self.data_dir)
            .finish_non_exhaustive()
    }
}

/// The data folder: `CURRENT_DATA_DIR` when set, otherwise the platform's usual place.
fn default_data_dir() -> Result<PathBuf, ApiError> {
    if let Some(dir) = std::env::var_os("CURRENT_DATA_DIR").filter(|dir| !dir.is_empty()) {
        return Ok(dir.into());
    }
    directories::ProjectDirs::from("", "", "Current")
        .map(|dirs| dirs.data_dir().to_owned())
        .ok_or_else(|| {
            ApiError::new(
                ErrorCode::Storage,
                "Current could not find your home folder. Set CURRENT_DATA_DIR to a folder it can use.",
            )
        })
}

impl Core {
    /// The instance for the user's data folder. Opened on first use, and tried again
    /// after a failure.
    pub fn global() -> Result<Arc<Self>, ApiError> {
        static GLOBAL: Mutex<Option<Arc<Core>>> = Mutex::new(None);
        let mut global = GLOBAL.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(core) = &*global {
            return Ok(Arc::clone(core));
        }
        let core = Self::open(default_data_dir()?, CoreOptions::default())?;
        *global = Some(Arc::clone(&core));
        Ok(core)
    }

    /// Opens a data folder, creating it when needed.
    pub fn open(data_dir: impl Into<PathBuf>, options: CoreOptions) -> Result<Arc<Self>, ApiError> {
        let data_dir = data_dir.into();
        let store = Arc::new(Store::open(&data_dir)?);
        let secrets = SecretStore::new(&data_dir);
        let moved = store.move_headers(&data_dir, |id, found| {
            let add = |mut known: ProviderSecrets| {
                for (name, value) in &found {
                    known
                        .headers
                        .entry(name.clone())
                        .or_insert_with(|| Secret::new(value.clone()));
                }
                Ok((known, ()))
            };
            secrets.change(id, add, |()| Ok(()))
        });
        // With a damaged keys file there is nowhere to move them to. They keep working
        // from the database, are never shown, and move the next time Current opens.
        if let Err(error) = moved
            && !secrets.is_damaged().unwrap_or(true)
        {
            return Err(error);
        }
        Ok(Arc::new(Self {
            secrets,
            data_dir,
            store,
            runs: Arc::default(),
            options,
            layouts: Mutex::default(),
        }))
    }

    fn runs(&self) -> MutexGuard<'_, HashMap<String, ActiveRun>> {
        self.runs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Marks runs that lost their process, so no list shows them as running forever.
    fn sweep(&self) -> Result<(), ApiError> {
        let mine: Vec<String> = self.runs().keys().cloned().collect();
        self.store.sweep_stale(&mine)
    }

    // App

    /// Version, data folder and whether there is any data yet.
    pub fn info(&self) -> Result<AppInfo, ApiError> {
        Ok(AppInfo {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            data_dir: self.data_dir.to_string_lossy().into_owned(),
            empty: self.store.spaces()?.is_empty() && self.store.providers()?.is_empty(),
        })
    }

    /// Adds the sample space, or finds it when it is already there.
    pub fn load_sample(&self) -> Result<SampleLoaded, ApiError> {
        sample::load(&self.store)
    }

    // Spaces

    /// Every space, oldest first.
    pub fn spaces(&self) -> Result<Vec<Space>, ApiError> {
        self.store.spaces()
    }

    /// Creates a space.
    pub fn create_space(&self, request: SpaceCreate) -> Result<Space, ApiError> {
        let name = validate::name(&request.name, "name", 80)?;
        let id = new_id();
        let description = request.description.unwrap_or_default();
        self.store.insert_space(&id, &name, description.trim())?;
        self.store.space(&id)
    }

    /// Renames a space or changes its notes.
    pub fn update_space(&self, request: SpaceUpdate) -> Result<Space, ApiError> {
        let name = request
            .name
            .map(|name| validate::name(&name, "name", 80))
            .transpose()?;
        self.store.update_space(
            &request.id,
            name.as_deref(),
            request.description.as_deref().map(str::trim),
        )?;
        self.store.space(&request.id)
    }

    /// Deletes a space with all its simulations.
    pub fn delete_space(&self, id: &str) -> Result<Deleted, ApiError> {
        let inside = self.store.simulations(Some(id))?;
        self.store.delete_space(id)?;
        let runs = self.runs();
        for simulation in inside {
            if let Some(run) = runs.get(&simulation.id) {
                run.stop.cancel();
            }
        }
        Ok(Deleted { id: id.to_owned() })
    }

    // Providers

    /// Every configured provider, oldest first.
    ///
    /// With a damaged keys file the list still works, so a provider can be repaired or
    /// deleted. Anything that needs a key reports the damage.
    pub fn providers(&self) -> Result<Vec<Provider>, ApiError> {
        let secrets = self.secrets.all().unwrap_or_default();
        let providers = self.store.providers()?;
        Ok(providers
            .into_iter()
            .map(|provider| public(provider, &secrets))
            .collect())
    }

    /// One provider.
    pub fn provider(&self, id: &str) -> Result<Provider, ApiError> {
        let provider = self.store.provider(id)?;
        Ok(public(provider, &self.secrets.all().unwrap_or_default()))
    }

    /// Adds a provider. Needs a name, kind and base URL.
    pub fn create_provider(&self, draft: ProviderDraft) -> Result<Provider, ApiError> {
        let now = now();
        let blank = Provider {
            id: new_id(),
            name: String::new(),
            kind: ProviderKind::Openai,
            base_url: String::new(),
            default_model: String::new(),
            models: Vec::new(),
            headers: BTreeMap::new(),
            api_key_env: None,
            key_source: KeySource::None,
            warning: None,
            timeout_secs: DEFAULT_TIMEOUT,
            created_at: now.clone(),
            updated_at: now,
        };
        let mut check = validate::Checker::default();
        check.require(draft.kind.is_some(), "kind", "Choose the type of endpoint.");
        check.finish()?;
        let id = blank.id.clone();
        self.secrets.change(
            &id,
            |secrets| {
                let (provider, secrets) = apply(blank, secrets, draft)?;
                validate::name(&provider.name, "name", 80)?;
                Ok((secrets, provider))
            },
            |provider| self.store.save_provider(provider),
        )?;
        self.provider(&id)
    }

    /// Changes a provider.
    pub fn update_provider(&self, request: ProviderUpdate) -> Result<Provider, ApiError> {
        let id = request.id;
        // The row is read under the same lock, so two changes at once do not mix.
        self.secrets.change(
            &id,
            |secrets| {
                let current = self.store.provider(&id)?;
                let (mut provider, secrets) = apply(current, secrets, request.changes)?;
                validate::name(&provider.name, "name", 80)?;
                provider.updated_at = now();
                Ok((secrets, provider))
            },
            |provider| self.store.save_provider(provider),
        )?;
        self.provider(&id)
    }

    /// Deletes a provider and its saved key.
    pub fn delete_provider(&self, id: &str) -> Result<Deleted, ApiError> {
        self.store.provider(id)?;
        // The key goes first: when that fails, the provider is still there to try again.
        // A damaged file has nothing left to remove, and must not keep the provider.
        self.secrets.forget(id)?;
        self.store.delete_provider(id)?;
        Ok(Deleted { id: id.to_owned() })
    }

    /// Resolves a probe to the provider it describes.
    fn probe(&self, probe: &ProviderProbe) -> Result<(Provider, ProviderSecrets), ApiError> {
        let (provider, secrets) = match &probe.id {
            Some(id) => (self.store.provider(id)?, self.secrets.get(id)?),
            None => {
                let draft = probe.draft.as_ref();
                let kind = draft.and_then(|draft| draft.kind).ok_or_else(|| {
                    ApiError::invalid_field("draft.kind", "Choose the type of endpoint.")
                })?;
                let blank = Provider {
                    id: String::new(),
                    name: String::new(),
                    kind,
                    base_url: String::new(),
                    default_model: String::new(),
                    models: Vec::new(),
                    headers: BTreeMap::new(),
                    api_key_env: None,
                    key_source: KeySource::None,
                    warning: None,
                    timeout_secs: DEFAULT_TIMEOUT,
                    created_at: String::new(),
                    updated_at: String::new(),
                };
                (blank, ProviderSecrets::default())
            }
        };
        apply(provider, secrets, probe.draft.clone().unwrap_or_default())
    }

    /// A client for a quick question: one attempt and a short wait.
    fn quick_client(
        provider: &Provider,
        secrets: &ProviderSecrets,
    ) -> Result<Arc<dyn ModelClient>, ProviderError> {
        let mut endpoint = endpoint(provider, secrets, RetryPolicy::default())?;
        endpoint.retry.attempts = 1;
        endpoint.timeout = endpoint.timeout.min(Duration::from_secs(60));
        providers::connect(endpoint)
    }

    /// Sends one small request. An endpoint's error is part of the result, not an `Err`.
    pub async fn test_provider(
        &self,
        request: ProviderProbe,
    ) -> Result<ProviderTestResult, ApiError> {
        let (provider, secrets) = self.probe(&request)?;
        let named = request.model.as_deref().map(str::trim).unwrap_or_default();
        let mut model = [named, provider.default_model.as_str()]
            .into_iter()
            .find(|model| !model.is_empty())
            .or(provider.models.first().map(String::as_str))
            .unwrap_or_default()
            .to_owned();
        let mut started = Instant::now();
        let outcome = async {
            let client = Self::quick_client(&provider, &secrets)?;
            if model.is_empty() {
                model = client.models().await?.into_iter().next().ok_or_else(|| {
                    ProviderError::Setup(
                        "The endpoint lists no models. Enter a model name.".to_owned(),
                    )
                })?;
            }
            started = Instant::now();
            client
                .chat(&ChatRequest {
                    model: model.clone(),
                    system: "Answer in one word.".to_owned(),
                    turns: vec![(Role::User, "Say ok.".to_owned())],
                    temperature: 0.0,
                    max_tokens: 64,
                    json: false,
                })
                .await
        }
        .await;
        Ok(ProviderTestResult {
            ok: outcome.is_ok(),
            latency_ms: u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX),
            model,
            warning: unencrypted(&provider, &secrets),
            error: outcome
                .err()
                .map(|error| error.to_string().trim().to_owned()),
        })
    }

    /// Asks an endpoint which models it offers.
    pub async fn list_models(&self, request: ProviderProbe) -> Result<ModelList, ApiError> {
        let (provider, secrets) = self.probe(&request)?;
        let client = Self::quick_client(&provider, &secrets)?;
        match client.models().await {
            Ok(models) => Ok(ModelList { models }),
            Err(ProviderError::NotFound { .. }) => Err(ApiError::new(
                ErrorCode::Provider,
                "This endpoint does not list its models. Check the base URL, or type the model name.",
            )),
            Err(error) => Err(error.into()),
        }
    }

    // Simulations

    /// Simulations of one space or of all, newest first.
    pub fn simulations(&self, space_id: Option<&str>) -> Result<Vec<SimulationSummary>, ApiError> {
        self.sweep()?;
        if let Some(id) = space_id {
            self.store.space(id)?;
        }
        let simulations = self.store.simulations(space_id)?;
        Ok(simulations.into_iter().map(views::summary).collect())
    }

    /// One simulation with its setup.
    pub fn simulation(&self, id: &str) -> Result<Simulation, ApiError> {
        self.sweep()?;
        self.store.simulation(id)
    }

    /// The simulation created with an external key, if there is one.
    pub fn simulation_by_key(&self, external_key: &str) -> Result<Option<Simulation>, ApiError> {
        self.sweep()?;
        self.store
            .simulation_id_by_key(external_key.trim())?
            .map(|id| self.store.simulation(&id))
            .transpose()
    }

    /// Creates a draft. With an external key that is taken, returns the simulation that
    /// has it and creates nothing.
    pub fn create_simulation(&self, request: SimulationCreate) -> Result<Simulation, ApiError> {
        let name = validate::name(&request.name, "name", 120)?;
        let key = request.external_key.as_deref().map(str::trim);
        if let Some(key) = key {
            let mut check = validate::Checker::default();
            check.require(
                !key.is_empty(),
                "externalKey",
                "Enter a key, or leave this field out.",
            );
            check.require(
                key.chars().count() <= 128,
                "externalKey",
                "Use at most 128 characters for the key.",
            );
            check.finish()?;
        }
        let mut config = request.config.unwrap_or_default();
        validate::normalize(&mut config);
        validate::config(&config, false)?;
        let id = new_id();
        let origin = Origin::of(&config, false);
        let Some(key) = key else {
            self.store
                .insert_simulation(&id, &request.space_id, &name, &config, &origin)?;
            return self.store.simulation(&id);
        };
        let place = (id.as_str(), request.space_id.as_str(), name.as_str());
        let id = self
            .store
            .insert_keyed_simulation(key, place, &config, &origin)?;
        self.simulation(&id)
    }

    /// Renames, moves or changes the setup of a simulation. A failed or cancelled one
    /// goes back to a draft without results when its setup changes.
    pub fn update_simulation(&self, request: SimulationUpdate) -> Result<Simulation, ApiError> {
        self.sweep()?;
        let name = request
            .name
            .map(|name| validate::name(&name, "name", 120))
            .transpose()?;
        let config = match request.config {
            None => None,
            Some(mut config) => {
                validate::normalize(&mut config);
                validate::config(&config, false)?;
                Some(config)
            }
        };
        self.store.update_simulation(
            &request.id,
            name.as_deref(),
            request.space_id.as_deref(),
            config,
        )?;
        self.store.simulation(&request.id)
    }

    /// Copies a setup into a new draft. The copy keeps the statement and the seed, so a
    /// change in one factor is the only difference between the two runs. A statement
    /// written by a model is dropped later, when a value it states changes.
    pub fn duplicate_simulation(
        &self,
        request: SimulationDuplicate,
    ) -> Result<Simulation, ApiError> {
        let original = self.simulation(&request.id)?;
        let mut origin = self.store.statement_origin(&request.id)?;
        let mut config = original.config;
        validate::normalize(&mut config);
        validate::config(&config, false)?;
        if config.proposition.is_empty() {
            config.proposition = original.proposition;
            origin = Origin::of(&config, true);
        }
        let name = match request.name {
            Some(name) => validate::name(&name, "name", 120)?,
            None => {
                let base: String = original.name.chars().take(110).collect();
                format!("{base} copy")
            }
        };
        let space_id = request.space_id.unwrap_or(original.space_id);
        let id = new_id();
        self.store
            .insert_simulation(&id, &space_id, &name, &config, &origin)?;
        self.store.simulation(&id)
    }

    /// Deletes a simulation. Stops it first when it is running.
    pub fn delete_simulation(&self, id: &str) -> Result<Deleted, ApiError> {
        self.store.delete_simulation(id)?;
        if let Some(run) = self.runs().get(id) {
            run.stop.cancel();
        }
        Ok(Deleted { id: id.to_owned() })
    }

    /// Starts a run in the background and returns at once.
    pub fn run_simulation(self: &Arc<Self>, id: &str) -> Result<RunState, ApiError> {
        let simulation = self.simulation(id)?;
        let mut config = simulation.config;
        validate::normalize(&mut config);
        validate::config(&config, true)?;
        let provider_id = config.provider_id.clone().unwrap_or_default();
        let provider = self.store.provider(&provider_id).map_err(|error| {
            if error.code == ErrorCode::NotFound {
                ApiError::invalid_field(
                    "config.providerId",
                    "The provider for this simulation was deleted. Choose another one.",
                )
            } else {
                error
            }
        })?;
        let model = if config.model.is_empty() {
            provider.default_model.clone()
        } else {
            config.model.clone()
        };
        if model.is_empty() {
            return Err(ApiError::invalid_field(
                "config.model",
                "Choose a model, or set a default model for the provider.",
            ));
        }
        let seed = *config
            .seed
            .get_or_insert_with(|| uuid::Uuid::new_v4().as_u128() as u32);
        let client = providers::connect(endpoint(
            &provider,
            &self.secrets.get(&provider_id)?,
            self.options.retry,
        )?)?;
        let runtime = runtime()?;

        let token = new_id();
        let stop = CancellationToken::new();
        {
            let mut runs = self.runs();
            self.store.start_run(&RunStart {
                id,
                token: &token,
                config: &config,
                provider_name: &provider.name,
                model: &model,
            })?;
            runs.insert(
                id.to_owned(),
                ActiveRun {
                    token: token.clone(),
                    stop: stop.clone(),
                },
            );
        }
        let run = Arc::new(Run {
            store: Arc::clone(&self.store),
            client,
            id: id.to_owned(),
            token,
            live: Mutex::new(Live::new(&config)),
            config,
            model,
            seed: u64::from(seed),
            stop,
        });
        let runs = Arc::clone(&self.runs);
        runtime.spawn(async move {
            Arc::clone(&run).execute().await;
            let mut runs = runs.lock().unwrap_or_else(PoisonError::into_inner);
            // The simulation may already be running again.
            if runs
                .get(&run.id)
                .is_some_and(|active| active.token == run.token)
            {
                runs.remove(&run.id);
            }
        });
        self.run_state(id)
    }

    /// Asks a run to stop, in this process or another.
    pub fn cancel_simulation(&self, id: &str) -> Result<RunState, ApiError> {
        self.simulation(id)?;
        self.store.request_cancel(id)?;
        if let Some(run) = self.runs().get(id) {
            run.stop.cancel();
        }
        self.run_state(id)
    }

    /// Status, progress and cost of a run.
    pub fn run_state(&self, id: &str) -> Result<RunState, ApiError> {
        Ok(views::run_state(self.simulation(id)?))
    }

    /// Waits until a run is over, wherever it is running. Calls `on_change` whenever
    /// its progress changes.
    pub async fn wait(
        self: &Arc<Self>,
        id: &str,
        mut on_change: impl FnMut(&RunState) + Send,
    ) -> Result<RunState, ApiError> {
        let mut last = None;
        loop {
            let state = self.run_state(id)?;
            if state.status != SimulationStatus::Running {
                return Ok(state);
            }
            if last.as_ref() != Some(&state.progress) {
                on_change(&state);
                last = Some(state.progress);
            }
            // On our own runtime, so callers do not need one with a timer.
            let pause = runtime()?.spawn(tokio::time::sleep(Duration::from_millis(400)));
            let _ = pause.await;
        }
    }

    /// Every metric and the written report. `None` until the first answers are in.
    pub fn results(&self, id: &str) -> Result<Option<Results>, ApiError> {
        let simulation = self.simulation(id)?;
        let data = self.store.run_data(id)?;
        Ok(metrics::compute(id, simulation.status, &data))
    }

    /// Agents, follow links and everyone's state at each point of the run.
    pub fn graph(&self, id: &str) -> Result<Graph, ApiError> {
        let simulation = self.simulation(id)?;
        let data = self.store.run_data(id)?;
        let results = metrics::compute(id, simulation.status, &data);
        let layout = self.layout(&simulation, &data);
        Ok(views::graph(&simulation, data, results.as_ref(), &layout))
    }

    /// Where the agents are drawn. Computed once for each run and process.
    fn layout(&self, simulation: &Simulation, data: &RunData) -> Arc<Vec<(f64, f64)>> {
        let first_agent = data.agents.first().map_or("", |agent| agent.id.as_str());
        let layouts = || self.layouts.lock().unwrap_or_else(PoisonError::into_inner);
        let known = layouts()
            .iter()
            .find(|(id, layout)| *id == simulation.id && layout.first_agent == first_agent)
            .map(|(_, layout)| Arc::clone(&layout.points));
        if let Some(points) = known {
            return points;
        }
        let seed = simulation.config.seed.unwrap_or_default();
        let points = Arc::new(layout::layout(&data.agents, &data.follows, u64::from(seed)));
        let mut layouts = layouts();
        layouts.retain(|(id, _)| *id != simulation.id);
        if layouts.len() >= KEPT_LAYOUTS {
            layouts.remove(0);
        }
        layouts.push((
            simulation.id.clone(),
            Layout {
                first_agent: first_agent.to_owned(),
                points: Arc::clone(&points),
            },
        ));
        points
    }

    /// Posts, filtered.
    pub fn posts(&self, request: &PostsRequest) -> Result<PostList, ApiError> {
        Ok(views::posts(&self.store.run_data(&request.id)?, request))
    }

    /// One agent with their views over time, posts and connections.
    pub fn agent(&self, id: &str, agent_id: &str) -> Result<AgentDetail, ApiError> {
        views::agent(&self.store.run_data(id)?, agent_id)
    }

    /// What a setup will cost.
    pub fn estimate(&self, mut config: SimulationConfig) -> Result<Estimate, ApiError> {
        validate::normalize(&mut config);
        validate::config(&config, false)?;
        Ok(engine::estimate(&config))
    }

    /// Like [`Core::estimate`] for changes to an existing simulation. Also warns when the
    /// user's own statement states a factor value that is another one now.
    pub fn estimate_for(&self, id: &str, config: SimulationConfig) -> Result<Estimate, ApiError> {
        let mut config = config;
        validate::normalize(&mut config);
        let mut estimate = self.estimate(config.clone())?;
        let before = self.store.simulation(id)?.config;
        let origin = self.store.statement_origin(id)?;
        let origin = statement::carry_over(&before, &origin, &mut config);
        for factor in origin.outdated(&config.proposition, &config.factors) {
            estimate.warnings.push(format!(
                "Your statement mentions \"{}\", but \"{}\" has another value now. Change the statement, or clear it to have a new one written.",
                clip(&one_line(&factor.value), 80),
                clip(&one_line(&factor.name), 80)
            ));
        }
        Ok(estimate)
    }

    /// Differences between two simulations, `b - a`.
    pub fn compare(&self, a: &str, b: &str) -> Result<Comparison, ApiError> {
        let load = |id: &str, field: &str| {
            let simulation = self.simulation(id)?;
            let results = self
                .results(id)?
                .filter(|_| simulation.status != SimulationStatus::Running)
                .ok_or_else(|| {
                    ApiError::invalid_field(
                        field,
                        format!(
                            "\"{}\" has no finished results to compare.",
                            simulation.name
                        ),
                    )
                })?;
            Ok::<_, ApiError>((simulation, results))
        };
        if a == b {
            return Err(ApiError::invalid_field(
                "b",
                "Choose two different simulations.",
            ));
        }
        let (a, b) = (load(a, "a")?, load(b, "b")?);
        Ok(metrics::compare((&a.0, &a.1), (&b.0, &b.1)))
    }

    /// A Markdown report or a JSON file.
    pub fn export(&self, id: &str, format: ExportFormat) -> Result<ExportedFile, ApiError> {
        let simulation = self.simulation(id)?;
        let data = self.store.run_data(id)?;
        let results = metrics::compute(id, simulation.status, &data);
        Ok(match format {
            ExportFormat::Markdown => {
                let results = results.ok_or_else(|| {
                    ApiError::conflict(
                        "There are no results to export yet. Run the simulation first.",
                    )
                })?;
                ExportedFile {
                    file_name: export::file_name(&simulation, "md"),
                    media_type: "text/markdown".to_owned(),
                    content: export::markdown(&simulation, &results),
                }
            }
            ExportFormat::Json => ExportedFile {
                file_name: export::file_name(&simulation, "json"),
                media_type: "application/json".to_owned(),
                content: export::json(&simulation, results.as_ref(), &data)?,
            },
        })
    }

    /// Segments that fit a question, suggested by the chosen model.
    pub async fn suggest_population(
        &self,
        request: PopulationSuggest,
    ) -> Result<SuggestedPopulation, ApiError> {
        let mut check = validate::Checker::default();
        check.require(
            !request.question.trim().is_empty(),
            "question",
            "Write the question first, so the segments can fit it.",
        );
        check.require(
            request.count.is_none_or(|count| (2..=8).contains(&count)),
            "count",
            "Choose between 2 and 8 segments.",
        );
        check.finish()?;
        let provider = self.store.provider(&request.provider_id)?;
        let secrets = self.secrets.get(&provider.id)?;
        let model = request
            .model
            .filter(|model| !model.trim().is_empty())
            .unwrap_or(provider.default_model.clone());
        if model.is_empty() {
            return Err(ApiError::invalid_field(
                "model",
                "Choose a model, or set a default model for the provider.",
            ));
        }
        let client = providers::connect(endpoint(&provider, &secrets, self.options.retry)?)?;
        let (system, user) = prompts::suggest_segments(
            &request.question,
            request.context.as_deref().unwrap_or_default(),
            request.audience.as_deref().unwrap_or_default(),
            request.count,
        );
        let chat = ChatRequest {
            model,
            system,
            turns: vec![(Role::User, user)],
            temperature: engine::STEADY,
            max_tokens: 2048,
            json: true,
        };
        json::ask(client.as_ref(), chat, &mut Usage::default(), read_segments)
            .await
            .map(|segments| SuggestedPopulation { segments })
            .map_err(|error| ApiError::new(ErrorCode::Provider, error.to_string()))
    }
}

fn read_segments(value: &serde_json::Value) -> Result<Vec<Segment>, String> {
    let items = value
        .as_array()
        .or_else(|| value["segments"].as_array())
        .ok_or("the key \"segments\" with a list is missing")?;
    let mut segments: Vec<Segment> = items
        .iter()
        .filter_map(|item| {
            let name = one_line(item["name"].as_str()?);
            let share = item["share"].as_f64().or_else(|| {
                let text = item["share"].as_str()?;
                text.trim().trim_end_matches('%').trim().parse().ok()
            });
            (!name.is_empty()).then(|| Segment {
                id: new_id(),
                name,
                description: one_line(item["description"].as_str().unwrap_or_default()),
                share: share.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(0.0),
            })
        })
        .take(12)
        .collect();
    if segments.len() < 2 {
        return Err("fewer than two segments have a \"name\"".to_owned());
    }
    let total: f64 = segments.iter().map(|s| s.share).sum();
    let count = segments.len() as f64;
    for segment in &mut segments {
        segment.share = if total > 0.0 {
            round_to(segment.share / total * 100.0, 0)
        } else {
            round_to(100.0 / count, 0)
        };
    }
    // Rounding can leave a point or two over. The largest segment takes them.
    let rest = 100.0 - segments.iter().map(|s| s.share).sum::<f64>();
    if let Some(largest) = segments
        .iter_mut()
        .max_by(|a, b| a.share.total_cmp(&b.share))
    {
        largest.share += rest;
    }
    Ok(segments)
}

fn env_key(provider: &Provider) -> Option<Secret> {
    let value = std::env::var(provider.api_key_env.as_deref()?).ok()?;
    let value = value.trim();
    (!value.is_empty() && !is_placeholder(value)).then(|| Secret::new(value))
}

/// Whether a variable holds the unexpanded name of another one: `${NAME}`, `$NAME` or
/// `%NAME%`. Some programs pass their settings on like that when the variable is unset.
fn is_placeholder(value: &str) -> bool {
    let is_name = |name: &str| {
        name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    let between = |start: &str, end: &str| value.strip_prefix(start)?.strip_suffix(end);
    between("${", "}").is_some()
        || value.strip_prefix('$').is_some_and(is_name)
        || between("%", "%").is_some_and(is_name)
}

/// A warning when a key or a secret header goes over the network in the clear. Allowed,
/// because model servers on a local network rarely have a certificate.
fn unencrypted(provider: &Provider, secrets: &ProviderSecrets) -> Option<String> {
    let url = reqwest::Url::parse(&provider.base_url).ok()?;
    let sends_secret = secrets.api_key.is_some()
        || env_key(provider).is_some()
        || provider.headers.keys().any(|name| is_secret_header(name));
    (url.scheme() == "http" && !providers::is_loopback(&url) && sends_secret).then(|| {
        format!(
            "The key is sent unencrypted to {}.",
            url.host_str().unwrap_or_default()
        )
    })
}

fn key_source(provider: &Provider, secrets: &ProviderSecrets) -> KeySource {
    if secrets.api_key.is_some() {
        KeySource::Stored
    } else if env_key(provider).is_some() {
        KeySource::Env
    } else {
        KeySource::None
    }
}

/// A provider as callers may see it: no header value that could be a credential.
fn public(mut provider: Provider, secrets: &BTreeMap<String, ProviderSecrets>) -> Provider {
    let secrets = secrets.get(&provider.id).cloned().unwrap_or_default();
    provider.key_source = key_source(&provider, &secrets);
    provider.warning = unencrypted(&provider, &secrets);
    for (name, value) in &mut provider.headers {
        if is_secret_header(name) {
            HIDDEN.clone_into(value);
        }
    }
    provider
}

fn endpoint(
    provider: &Provider,
    secrets: &ProviderSecrets,
    retry: RetryPolicy,
) -> Result<Endpoint, ProviderError> {
    let headers = provider
        .headers
        .iter()
        .map(|(name, value)| {
            let value = match secrets.headers.get(name) {
                Some(secret) => secret.clone(),
                // The placeholder stands for a value that is gone. Sending it would only
                // earn a confusing answer.
                None if value == HIDDEN => {
                    return Err(ProviderError::Setup(format!(
                        "The saved value of the header \"{name}\" is missing. Enter it again in the provider's settings."
                    )));
                }
                None => Secret::new(value.clone()),
            };
            Ok((name.clone(), value))
        })
        .collect::<Result<_, _>>()?;
    Ok(Endpoint {
        kind: provider.kind,
        base_url: provider.base_url.clone(),
        api_key: secrets.api_key.clone().or_else(|| env_key(provider)),
        headers,
        timeout: Duration::from_secs(u64::from(provider.timeout_secs)),
        retry,
    })
}

/// Puts a draft's values on top of a provider and checks the result. Secret values go
/// to the secrets, never to the provider.
fn apply(
    mut provider: Provider,
    mut secrets: ProviderSecrets,
    draft: ProviderDraft,
) -> Result<(Provider, ProviderSecrets), ApiError> {
    let mut check = validate::Checker::default();
    if let Some(name) = draft.name {
        provider.name = name.trim().to_owned();
    }
    if let Some(kind) = draft.kind {
        provider.kind = kind;
    }
    if let Some(url) = draft.base_url {
        provider.base_url = url;
    }
    provider.base_url = normalize_base_url(provider.kind, &provider.base_url);
    let url = reqwest::Url::parse(&provider.base_url).ok();
    check.require(
        url.as_ref()
            .is_some_and(|url| matches!(url.scheme(), "http" | "https") && url.has_host()),
        "baseUrl",
        "Enter a full URL, for example https://api.example.com/v1.",
    );
    if let Some(url) = &url {
        check.require(
            url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none(),
            "baseUrl",
            "Leave keys and parameters out of the URL. Use the API key field or a header.",
        );
    }
    if let Some(model) = draft.default_model {
        provider.default_model = model.trim().to_owned();
    }
    if let Some(models) = draft.models {
        let mut seen = std::collections::HashSet::new();
        provider.models = models
            .into_iter()
            .map(|model| model.trim().to_owned())
            .filter(|model| !model.is_empty() && seen.insert(model.clone()))
            .collect();
    }
    // Values from before every header counted as a secret, when they could not move.
    for (name, value) in &mut provider.headers {
        if is_secret_header(name) && value != HIDDEN {
            let value = std::mem::replace(value, HIDDEN.to_owned());
            secrets.headers.insert(name.clone(), Secret::new(value));
        }
    }
    if let Some(headers) = draft.headers {
        let mut kept = std::mem::take(&mut secrets.headers);
        provider.headers.clear();
        for (name, value) in headers {
            let name = name.trim().to_owned();
            let value = value.trim();
            if name.is_empty() {
                continue;
            }
            check.require(
                reqwest::header::HeaderName::from_bytes(name.as_bytes()).is_ok()
                    && reqwest::header::HeaderValue::from_str(value).is_ok(),
                "headers",
                format!("\"{name}\" is not a valid header."),
            );
            if !is_secret_header(&name) {
                provider.headers.insert(name, value.to_owned());
                continue;
            }
            let secret = if value == HIDDEN {
                kept.remove(&name)
            } else {
                Some(Secret::new(value))
            };
            check.require(
                secret.is_some(),
                "headers",
                format!("Enter a value for the header \"{name}\"."),
            );
            if let Some(secret) = secret {
                secrets.headers.insert(name.clone(), secret);
                provider.headers.insert(name, HIDDEN.to_owned());
            }
        }
    }
    if let Some(key) = draft.api_key {
        let key = key.trim();
        check.require(
            reqwest::header::HeaderValue::from_str(key).is_ok(),
            "apiKey",
            "The key has characters that cannot be sent. Paste it again.",
        );
        secrets.api_key = (!key.is_empty()).then(|| Secret::new(key));
    }
    if let Some(name) = draft.api_key_env {
        let name = name.trim();
        check.require(
            name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "apiKeyEnv",
            "Enter the name of an environment variable, such as OPENAI_API_KEY, not the key itself.",
        );
        provider.api_key_env = (!name.is_empty()).then(|| name.to_owned());
    }
    if let Some(secs) = draft.timeout_secs {
        check.require(
            (5..=1800).contains(&secs),
            "timeoutSecs",
            "Choose between 5 and 1,800 seconds.",
        );
        provider.timeout_secs = secs;
    }
    check.finish()?;
    Ok((provider, secrets))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn suggested_shares_always_total_100() {
        let read = |shares: [serde_json::Value; 3]| {
            let items: Vec<_> = shares
                .iter()
                .enumerate()
                .map(|(i, share)| json!({"name": format!("S{i}"), "share": share}))
                .collect();
            read_segments(&json!({"segments": items})).unwrap()
        };
        for shares in [
            [json!(33.3), json!(33.3), json!(33.3)],
            [json!("50%"), json!("30 %"), json!("40")],
            [json!(null), json!(0), json!("many")],
            [json!(0.5), json!(0.25), json!(0.25)],
        ] {
            let total: f64 = read(shares).iter().map(|s| s.share).sum();
            assert_eq!(total, 100.0);
        }
        assert!(read_segments(&json!({"segments": [{"name": "One"}]})).is_err());
    }

    #[test]
    fn unexpanded_placeholders_are_not_keys() {
        for value in [
            "${OPENAI_API_KEY}",
            "$OPENAI_API_KEY",
            "%OPENAI_API_KEY%",
            "${KEY:-}",
            "$_k",
        ] {
            assert!(is_placeholder(value), "{value}");
        }
        for value in [
            "sk-abc",
            "$",
            "%",
            "%%",
            "$2b$10$abc",
            "a$KEY",
            "%41%42",
            "$KEY-1",
            "{KEY}",
        ] {
            assert!(!is_placeholder(value), "{value}");
        }
    }

    #[test]
    fn an_api_key_pasted_as_a_variable_name_is_caught_without_echoing_it() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(dir.path(), CoreOptions::default()).unwrap();
        let error = core
            .create_provider(ProviderDraft {
                name: Some("X".into()),
                kind: Some(ProviderKind::Openai),
                base_url: Some("https://user:sk-very-secret@x.test/v1?key=sk-very-secret".into()),
                api_key_env: Some("sk-very-secret".into()),
                ..ProviderDraft::default()
            })
            .unwrap_err();
        let fields: Vec<_> = error.fields.iter().map(|f| f.field.as_str()).collect();
        assert_eq!(fields, ["baseUrl", "apiKeyEnv"]);
        assert!(!format!("{error:?}").contains("very"));
    }
}
