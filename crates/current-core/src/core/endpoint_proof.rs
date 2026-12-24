//! Whether an endpoint was tested with the settings it has. A run that got answers is a test.
//!
//! A form tests what is typed and saves it afterwards. So that this counts, the settings that
//! passed are remembered until Current quits: as hashes with a random salt, never on disk.

use std::{
    hash::{BuildHasher, RandomState},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use super::{Core, runtime};
use crate::{
    engine::Proof,
    error::ErrorReason,
    model::Provider,
    providers::{KeyCheck, ProviderError},
    secrets::ProviderSecrets,
    storage::Wait,
    util::now,
};

/// How many tested settings are remembered. Somebody who fills in a form needs one.
const KEPT: usize = 32;

/// What [`Core::keep`] does, for the record of errors.
const KEEPING: &str = "keeping whether an endpoint was tested";

/// What was learned about endpoints, by their settings.
#[derive(Default)]
pub(super) struct Proven {
    salt: RandomState,
    learned: Mutex<Learned>,
}

#[derive(Default)]
struct Learned {
    /// How often something was learned.
    count: u64,
    /// The latest about each of the last settings.
    settings: Vec<Known>,
}

#[derive(Clone)]
struct Known {
    mark: u64,
    /// When they passed. `None` when the key was rejected since.
    tested_at: Option<String>,
    /// The count when this was learned.
    number: u64,
}

impl Proven {
    fn learned(&self) -> MutexGuard<'_, Learned> {
        (self.learned.lock()).unwrap_or_else(PoisonError::into_inner)
    }

    fn known(&self, mark: u64) -> Option<Known> {
        let learned = self.learned();
        let known = learned.settings.iter().find(|known| known.mark == mark);
        known.cloned()
    }

    /// What was learned about these settings after `before`, a [`Proven::count`].
    fn newer(&self, provider: &Provider, secrets: &ProviderSecrets, before: u64) -> Option<Known> {
        self.known(self.mark(provider, secrets))
            .filter(|known| known.number > before)
    }

    /// How often something was learned until now, for [`Core::keep_run`].
    pub(super) fn count(&self) -> u64 {
        self.learned().count
    }

    /// Names everything that decides whether an endpoint answers. The model does not: it can
    /// be another one in each simulation.
    fn mark(&self, provider: &Provider, secrets: &ProviderSecrets) -> u64 {
        let headers: Vec<(&str, &str)> = (provider.headers.iter())
            .map(|(name, value)| {
                let secret = secrets.headers.get(name).map(|secret| secret.expose());
                (name.as_str(), secret.unwrap_or(value))
            })
            .collect();
        self.salt.hash_one((
            provider.kind,
            &provider.base_url,
            secrets.api_key.as_ref().map(|key| key.expose()),
            &provider.api_key_env,
            headers,
        ))
    }

    /// Remembers when these settings passed, or with `None` that they no longer do.
    fn remember(&self, mark: u64, at: Option<&str>) {
        let mut learned = self.learned();
        learned.count += 1;
        let number = learned.count;
        learned.settings.retain(|known| known.mark != mark);
        if learned.settings.len() >= KEPT {
            learned.settings.remove(0);
        }
        learned.settings.push(Known {
            mark,
            tested_at: at.map(str::to_owned),
            number,
        });
    }

    /// When an endpoint that is about to be saved was tested. `before` is what it is now,
    /// whose test still counts when nothing that matters changes.
    pub(super) fn tested_at(
        &self,
        provider: &Provider,
        secrets: &ProviderSecrets,
        before: Option<(&Provider, &ProviderSecrets)>,
    ) -> Option<String> {
        let mark = self.mark(provider, secrets);
        if let Some((old, old_secrets)) = before
            && old.tested_at.is_some()
            && self.mark(old, old_secrets) == mark
        {
            return old.tested_at.clone();
        }
        self.known(mark).and_then(|known| known.tested_at)
    }
}

impl Core {
    /// Keeps the outcome of a test, also with the saved endpoint `id` when it has the settings
    /// that were tested. A failure says nothing for good, except about the key.
    pub(super) fn keep_test(
        &self,
        id: Option<&str>,
        provider: &Provider,
        secrets: &ProviderSecrets,
        outcome: &Result<Option<KeyCheck>, ProviderError>,
    ) {
        let at = match outcome {
            Ok(Some(KeyCheck::NotChecked)) => return,
            Ok(None | Some(KeyCheck::Accepted | KeyCheck::NoKey)) => Some(now()),
            Err(error) if error.reason() == Some(ErrorReason::KeyRejected) => None,
            Err(_) => return,
        };
        self.keep(id, provider, secrets, at);
    }

    /// When the settings of a run that got answers passed. For an endpoint that was not tested
    /// before the run, nothing shows that another process found its key rejected meanwhile.
    fn date_after_run(&self, provider: &Provider) -> Option<String> {
        let saved = self.store.provider(&provider.id).ok();
        // Unlike a change of the settings, a test leaves `updated_at` alone.
        let saved = saved.filter(|saved| saved.updated_at == provider.updated_at);
        let date = match &saved {
            Some(saved) => &saved.tested_at,
            None => &provider.tested_at,
        };
        if date.is_none() && provider.tested_at.is_some() {
            // Another process found the key rejected since.
            return None;
        }
        date.clone().or_else(|| Some(now()))
    }

    /// Keeps what a run found out about the settings it started with, when `before` was the
    /// [`Proven::count`]. Its answers may be older than what a test found meanwhile, so that
    /// stands, and so does the date of an earlier test. A rejected key is what ended the run.
    pub(super) fn keep_run(
        &self,
        provider: &Provider,
        secrets: &ProviderSecrets,
        proof: Proof,
        before: u64,
    ) {
        let at = match proof {
            Proof::KeyRejected => None,
            Proof::Answered => match self.proven.newer(provider, secrets, before) {
                Some(known) => known.tested_at,
                None => self.date_after_run(provider),
            },
        };
        self.keep(Some(&provider.id), provider, secrets, at);
    }

    fn keep(
        &self,
        id: Option<&str>,
        provider: &Provider,
        secrets: &ProviderSecrets,
        at: Option<String>,
    ) {
        let mark = self.proven.mark(provider, secrets);
        self.proven.remember(mark, at.as_deref());
        let Some(id) = id else { return };
        let kept = (|| {
            let saved = self.store.provider(id)?;
            if saved.tested_at == at
                || self.proven.mark(&saved, &self.secrets.get(id)?) != mark
                || self.store.set_tested(&saved, at.as_deref(), Wait::Never)?
            {
                return Ok(());
            }
            // Somebody else is writing. Neither a test nor a run waits for that.
            let store = Arc::clone(&self.store);
            runtime()?.spawn_blocking(move || {
                if let Err(error) = store.set_tested(&saved, at.as_deref(), Wait::ForTurn) {
                    store.trace.dropped(KEEPING, &error);
                }
            });
            Ok(())
        })();
        if let Err(error) = kept {
            self.store.trace.dropped(KEEPING, &error);
        }
    }
}
