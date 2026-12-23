//! Every operation as a typed method. The JSON routes and the MCP server both end here.
//!
//! This file opens the data folder. Each of the others adds the methods of one subject.

mod active;
mod endpoint_draft;
mod endpoint_keys;
mod endpoint_place;
mod endpoint_proof;
mod endpoint_warnings;
mod endpoints;
mod outcomes;
mod population;
mod runs;
mod runtime;
mod setup;
mod simulations;
mod spaces;

pub(crate) use runtime::runtime;
pub use simulations::SimulationPage;

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use tokio_util::sync::CancellationToken;

use self::{active::ActiveRuns, endpoint_proof::Proven, outcomes::Layout};

use crate::{
    api::{
        types::{AppInfo, Library, LibraryRequest, SampleLoaded},
        views,
    },
    error::{ApiError, ErrorCode},
    providers::RetryPolicy,
    sample,
    secrets::{ProviderSecrets, Secret, SecretStore},
    storage::{Store, Wait},
    trace::Trace,
};

/// Settings that tests change.
#[derive(Debug, Clone, Default)]
pub struct CoreOptions {
    /// How model calls are retried.
    pub retry: RetryPolicy,
}

/// One data folder and the runs this process has going in it.
pub struct Core {
    data_dir: PathBuf,
    pub(crate) store: Arc<Store>,
    secrets: SecretStore,
    runs: Arc<ActiveRuns>,
    /// Parent of what stops each run.
    closing: CancellationToken,
    options: CoreOptions,
    /// Graph positions of the runs looked at last, by simulation id.
    layouts: Mutex<Vec<(String, Layout)>>,
    /// Endpoint settings that passed a test.
    proven: Proven,
}

/// What [`Core::give_space_back`] does, for the record of errors.
const GIVING_BACK: &str = "giving free space back to the disk";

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
        let opened = Self::open_folder(data_dir.clone(), options);
        Trace::new(&data_dir).noted("opening the data folder", opened)
    }

    fn open_folder(data_dir: PathBuf, options: CoreOptions) -> Result<Arc<Self>, ApiError> {
        let store = Arc::new(Store::open(&data_dir)?);
        let secrets = SecretStore::new(&data_dir);
        secrets.clean_up();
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
        if let Err(error) = moved {
            if !secrets.is_damaged().unwrap_or(true) {
                return Err(error);
            }
            let doing = "moving header values to the keys file";
            store.trace.dropped(doing, &error);
        }
        let core = Arc::new(Self {
            secrets,
            data_dir,
            store,
            runs: Arc::default(),
            closing: CancellationToken::new(),
            options,
            layouts: Mutex::default(),
            proven: Proven::default(),
        });
        core.give_space_back();
        Ok(core)
    }

    /// Makes the database file smaller in the background, when much of it is free. Nobody
    /// waits for it, and it can be done another time.
    fn give_space_back(&self) {
        let store = Arc::clone(&self.store);
        let begun = store.has_space_to_give_back().and_then(|worth_it| {
            if worth_it {
                let work = Arc::clone(&store);
                runtime()?.spawn_blocking(move || {
                    if let Err(error) = work.give_back() {
                        work.trace.dropped(GIVING_BACK, &error);
                    }
                });
            }
            Ok(())
        });
        if let Err(error) = begun {
            store.trace.dropped(GIVING_BACK, &error);
        }
    }

    /// The keys by endpoint. A damaged file reads as empty here, so that an endpoint can
    /// still be repaired or deleted. Anything that needs a key reports the damage.
    fn known_secrets(&self) -> BTreeMap<String, ProviderSecrets> {
        self.secrets.all().unwrap_or_else(|error| {
            self.store.trace.dropped("reading the keys", &error);
            BTreeMap::new()
        })
    }

    // App

    /// Version, data folder and whether there is any data yet.
    pub fn info(&self) -> Result<AppInfo, ApiError> {
        Ok(AppInfo {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            data_dir: self.data_dir.to_string_lossy().into_owned(),
            empty: self.store.spaces()?.is_empty() && self.store.providers()?.is_empty(),
            own_runs: self.own_runs(),
        })
    }

    /// The lists of spaces and simulations, or what changed in them since the caller read the
    /// version it names.
    pub fn library(&self, request: &LibraryRequest) -> Result<Library, ApiError> {
        self.sweep(Wait::Never)?;
        // One that nobody handed out is as good as none.
        let known = (request.since.as_deref()).and_then(|version| version.parse().ok());
        let changes = self.store.changes(known)?;
        Ok(Library {
            version: changes.count.to_string(),
            whole: changes.whole,
            spaces: changes.spaces,
            simulations: changes
                .simulations
                .into_iter()
                .map(views::summary)
                .collect(),
        })
    }

    /// Adds the sample space, or finds it when it is already there.
    pub fn load_sample(&self) -> Result<SampleLoaded, ApiError> {
        sample::load(&self.store)
    }

    /// How often a whole run was loaded, which takes longest of all.
    #[cfg(feature = "testing")]
    pub fn loads(&self) -> usize {
        self.store.loads.load(std::sync::atomic::Ordering::Relaxed)
    }
}
