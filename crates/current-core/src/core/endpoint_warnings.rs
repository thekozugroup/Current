//! What the user should know about an endpoint that works: a key in the wrong place, or one
//! that is sent without encryption.

use super::endpoint_keys::env_key;
use crate::{
    keys::{self, Look},
    model::{Provider, ProviderWarning, ProviderWarningReason},
    providers::{self, is_secret_header},
    secrets::ProviderSecrets,
};

/// Warnings as one text.
pub(super) fn as_text(warnings: &[ProviderWarning]) -> Option<String> {
    let texts: Vec<&str> = (warnings.iter())
        .map(|warning| warning.message.as_str())
        .collect();
    (!texts.is_empty()).then(|| texts.join(" "))
}

/// What the user should know about an endpoint that works.
pub(super) fn warnings(provider: &Provider, secrets: &ProviderSecrets) -> Vec<ProviderWarning> {
    let found = [
        (
            ProviderWarningReason::Unencrypted,
            unencrypted(provider, secrets),
        ),
        (ProviderWarningReason::LooksLikeKey, in_the_open(provider)),
    ];
    (found.into_iter())
        .filter_map(|(reason, message)| {
            Some(ProviderWarning {
                reason,
                message: message?,
            })
        })
        .collect()
}

/// A warning when a part of a setup that is stored and shown as it is could be a key.
/// What surely is one is refused, see `endpoint_draft`. The rest can also be an id.
fn in_the_open(provider: &Provider) -> Option<String> {
    let models = std::iter::once(&provider.default_model).chain(&provider.models);
    // Ids of organizations and projects look like keys and are none.
    let values = provider
        .headers
        .iter()
        .filter(|(name, _)| !is_secret_header(name) && !name.to_lowercase().starts_with("openai-"))
        .map(|(_, value)| value)
        // Names are checked when they are entered. Earlier versions did not.
        .chain(provider.headers.keys());
    let found: Vec<(&str, Look)> = [
        ("the base URL", keys::find_in_url(&provider.base_url)),
        (
            "a model name",
            models.filter_map(|model| keys::find(model)).max(),
        ),
        (
            "a header",
            values.filter_map(|value| keys::find(value)).max(),
        ),
    ]
    .into_iter()
    .filter_map(|(place, look)| Some((place, look?)))
    .collect();
    let surest = found.iter().map(|(_, look)| *look).max()?;
    let places: Vec<&str> = found.iter().map(|(place, _)| *place).collect();
    let harmless = if surest == Look::Id {
        " It may be an account id, which is fine."
    } else {
        ""
    };
    Some(format!(
        "Something in {} looks like a key.{harmless} It is stored and shown as it is. If it is a key, enter it in the API key field instead.",
        places.join(" and ")
    ))
}

/// A warning when something goes over the network in the clear, and what. Allowed, because
/// model servers on a local network rarely have a certificate.
fn unencrypted(provider: &Provider, secrets: &ProviderSecrets) -> Option<String> {
    let url = reqwest::Url::parse(&provider.base_url).ok()?;
    let key = secrets.api_key.is_some() || env_key(provider).is_some();
    let headers = provider.headers.keys().any(|name| is_secret_header(name));
    let what = match (key, headers) {
        (true, true) => "The key and the secret headers are",
        (true, false) => "The key is",
        (false, true) => "The secret headers are",
        (false, false) => "The prompts are",
    };
    (url.scheme() == "http" && !providers::is_loopback(&url)).then(|| {
        format!(
            "{what} sent without encryption to {}.",
            url.host_str().unwrap_or_default()
        )
    })
}
