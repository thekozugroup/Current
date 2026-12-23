//! The configured endpoints: saving them, trying them and asking for their models.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use super::{
    Core,
    endpoint_draft::{USE_KEY_FIELD, apply, change},
    endpoint_keys::{endpoint, public},
    endpoint_warnings::{as_text, warnings},
};
use crate::{
    api::{
        types::{
            Deleted, ModelList, ProviderDraft, ProviderProbe, ProviderTestResult, ProviderUpdate,
        },
        validate,
    },
    error::{ApiError, ErrorCode},
    model::Provider,
    providers::{self, ChatRequest, Gate, KeyCheck, ModelClient, ProviderError, RetryPolicy, Role},
    secrets::ProviderSecrets,
    util::{new_id, now},
};

/// The error for an endpoint that has no list of models, when there is nothing else to ask.
const NOT_LISTED: &str =
    "This endpoint does not list its models. Check the base URL, or type the model name.";

impl Core {
    /// Every configured provider, oldest first.
    pub fn providers(&self) -> Result<Vec<Provider>, ApiError> {
        let secrets = self.known_secrets();
        let providers = self.store.providers()?;
        Ok(providers
            .into_iter()
            .map(|provider| public(provider, &secrets))
            .collect())
    }

    /// One provider.
    pub fn provider(&self, id: &str) -> Result<Provider, ApiError> {
        let provider = self.store.provider(id)?;
        Ok(public(provider, &self.known_secrets()))
    }

    /// Adds a provider. Needs a name, kind and base URL.
    pub fn create_provider(&self, draft: ProviderDraft) -> Result<Provider, ApiError> {
        let kind = (draft.kind)
            .ok_or_else(|| ApiError::invalid_field("kind", "Choose the API format."))?;
        let id = new_id();
        let blank = Provider::blank(id.clone(), kind, now());
        self.secrets.change(
            &id,
            |secrets| {
                let (mut provider, secrets) = apply(blank, secrets, draft)?;
                validate::name(&provider.name, "name", 80)?;
                provider.tested_at = self.proven.tested_at(&provider, &secrets, None);
                Ok((secrets, provider))
            },
            |provider| self.store.save_provider(provider),
        )?;
        self.provider(&id)
    }

    /// Changes a provider. Fails when a stored key would go to another host from now on and
    /// the request does not name that host.
    pub fn update_provider(&self, request: ProviderUpdate) -> Result<Provider, ApiError> {
        let id = request.id;
        // The row is read under the same lock, so two changes at once do not mix.
        self.secrets.change(
            &id,
            |before| {
                let current = self.store.provider(&id)?;
                let host = request.send_key_to.as_deref();
                let old = (current.clone(), before.clone());
                let (mut provider, after) = change(current, before, request.changes, host)?;
                validate::name(&provider.name, "name", 80)?;
                let old = Some((&old.0, &old.1));
                provider.tested_at = self.proven.tested_at(&provider, &after, old);
                provider.updated_at = now();
                Ok((after, provider))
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

    /// Resolves a probe to the provider it describes. Fails when the draft would send a
    /// stored key to another host and the probe does not name that host.
    fn probe(&self, probe: &ProviderProbe) -> Result<(Provider, ProviderSecrets), ApiError> {
        let mut check = validate::Checker::default();
        let model = probe.model.as_deref().unwrap_or_default();
        check.model(model, "model", USE_KEY_FIELD);
        check.finish()?;
        let (provider, secrets) = match &probe.id {
            Some(id) => (self.store.provider(id)?, self.secrets.get(id)?),
            None => {
                let draft = probe.draft.as_ref();
                let kind = draft.and_then(|draft| draft.kind).ok_or_else(|| {
                    ApiError::invalid_field("draft.kind", "Choose the API format.")
                })?;
                let blank = Provider::blank(String::new(), kind, String::new());
                (blank, ProviderSecrets::default())
            }
        };
        let draft = probe.draft.clone().unwrap_or_default();
        change(provider, secrets, draft, probe.send_key_to.as_deref())
    }

    /// A client for a quick question: one attempt and a short wait.
    fn quick_client(
        provider: &Provider,
        secrets: &ProviderSecrets,
        gate: Option<Arc<dyn Gate>>,
    ) -> Result<Arc<dyn ModelClient>, ProviderError> {
        let mut endpoint = endpoint(provider, secrets, RetryPolicy::default())?;
        endpoint.gate = gate;
        endpoint.retry.attempts = 1;
        endpoint.timeout = endpoint.timeout.min(Duration::from_secs(60));
        providers::connect(endpoint)
    }

    /// Asks a model for one word. Without a model, only checks the address and the key: which
    /// model to use is for the user to say. An endpoint's error is part of the result, not an
    /// `Err`.
    pub async fn test_provider(
        &self,
        request: ProviderProbe,
    ) -> Result<ProviderTestResult, ApiError> {
        self.test_provider_through(request, None).await
    }

    /// Like [`Core::test_provider`], and asks `gate` before every request. A test can take
    /// more than one: a list of models with and without the key, or another try without a
    /// parameter that the endpoint does not know.
    pub async fn test_provider_through(
        &self,
        request: ProviderProbe,
        gate: Option<Arc<dyn Gate>>,
    ) -> Result<ProviderTestResult, ApiError> {
        let (provider, secrets) = self.probe(&request)?;
        let named = request.model.as_deref().map(str::trim).unwrap_or_default();
        let model = if named.is_empty() {
            provider.default_model.clone()
        } else {
            named.to_owned()
        };
        let started = Instant::now();
        let outcome = async {
            let client = Self::quick_client(&provider, &secrets, gate)?;
            if model.is_empty() {
                return client.check().await.map(Some);
            }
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
                .map(|_| None)
        }
        .await;
        self.keep_test(request.id.as_deref(), &provider, &secrets, &outcome);
        if let Err(error) = &outcome
            && let Some(detail) = error.detail()
        {
            let trace = &self.store.trace;
            trace.write("testing an endpoint", &error.to_string(), Some(detail));
        }
        let warnings = warnings(&provider, &secrets);
        Ok(ProviderTestResult {
            ok: outcome.is_ok(),
            key_checked: match &outcome {
                Ok(Some(KeyCheck::Accepted)) => Some(true),
                Ok(Some(KeyCheck::NotChecked)) => Some(false),
                Ok(Some(KeyCheck::NoKey) | None) | Err(_) => None,
            },
            latency_ms: u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX),
            warning: as_text(&warnings),
            warnings,
            error_reason: outcome.as_ref().err().and_then(ProviderError::reason),
            remote_text: outcome.as_ref().err().and_then(ProviderError::remote_text),
            error: outcome.err().map(|error| match error {
                ProviderError::NotFound { .. } if model.is_empty() => NOT_LISTED.to_owned(),
                error => error.to_string(),
            }),
            model,
        })
    }

    /// Asks an endpoint which models it offers.
    pub async fn list_models(&self, request: ProviderProbe) -> Result<ModelList, ApiError> {
        let (provider, secrets) = self.probe(&request)?;
        let client = Self::quick_client(&provider, &secrets, None)?;
        match client.models().await {
            Ok(models) => {
                let warnings = warnings(&provider, &secrets);
                Ok(ModelList {
                    models,
                    warning: as_text(&warnings),
                    warnings,
                })
            }
            Err(error @ ProviderError::NotFound { .. }) => Err(ApiError {
                remote_text: error.remote_text(),
                ..ApiError::new(ErrorCode::Provider, NOT_LISTED)
            }),
            Err(error) => (self.store.trace).noted("listing models", Err(error.into())),
        }
    }
}
