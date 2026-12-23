//! Where the key of an endpoint comes from, who gets to see it, and how it gets to the client.

use std::{collections::BTreeMap, time::Duration};

use super::endpoint_warnings::{as_text, warnings};
use crate::{
    model::{KeySource, Provider, ProviderStep},
    providers::{Endpoint, ProviderError, RetryPolicy, is_secret_header},
    secrets::{HIDDEN, ProviderSecrets, Secret},
};

pub(super) fn env_key(provider: &Provider) -> Option<Secret> {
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
pub(super) fn public(
    mut provider: Provider,
    secrets: &BTreeMap<String, ProviderSecrets>,
) -> Provider {
    let secrets = secrets.get(&provider.id).cloned().unwrap_or_default();
    provider.key_source = key_source(&provider, &secrets);
    provider.warnings = warnings(&provider, &secrets);
    provider.warning = as_text(&provider.warnings);
    provider.missing = [
        (provider.tested_at.is_none(), ProviderStep::Test),
        (provider.default_model.is_empty(), ProviderStep::Model),
    ]
    .into_iter()
    .filter_map(|(missing, step)| missing.then_some(step))
    .collect();
    for (name, value) in &mut provider.headers {
        if is_secret_header(name) {
            HIDDEN.clone_into(value);
        }
    }
    provider
}

pub(super) fn endpoint(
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
                        "The saved value of the header “{name}” is missing. Enter it again in the endpoint’s settings."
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
        gate: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
