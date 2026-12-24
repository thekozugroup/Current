//! Whether an endpoint was tested with the settings it has. A run that got answers is a test.
//!
//! A form tests what is typed and saves it afterwards. So that this counts, the settings that
//! passed are remembered until Current quits: as hashes with a random salt, never on disk.

use std::{
    hash::{BuildHasher, RandomState},
    sync::{Arc, Mutex, PoisonError},
};

use super::{Core, runtime};
use crate::{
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

/// Settings that passed a test, and when.
#[derive(Default)]
pub(super) struct Proven {
    salt: RandomState,
    settings: Mutex<Vec<(u64, String)>>,
}

impl Proven {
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
        let mut settings = (self.settings.lock()).unwrap_or_else(PoisonError::into_inner);
        settings.retain(|(known, _)| *known != mark);
        if let Some(at) = at {
            if settings.len() >= KEPT {
                settings.remove(0);
            }
            settings.push((mark, at.to_owned()));
        }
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
        let settings = (self.settings.lock()).unwrap_or_else(PoisonError::into_inner);
        let known = settings.iter().find(|(known, _)| *known == mark);
        known.map(|(_, at)| at.clone())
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

    /// Keeps that a run got answers with these settings, or with `false` that the endpoint
    /// rejected the key. The date of an earlier test stays.
    pub(super) fn keep_run(&self, provider: &Provider, secrets: &ProviderSecrets, answered: bool) {
        let at = answered.then(|| provider.tested_at.clone().unwrap_or_else(now));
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
