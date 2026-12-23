//! Checks what somebody entered for an endpoint and puts it on top of what is saved.

use crate::{
    api::{types::ProviderDraft, validate},
    error::{ApiError, ErrorReason, FieldError},
    keys::{self, Look},
    model::Provider,
    providers::{is_secret_header, normalize_base_url},
    secrets::{HIDDEN, ProviderSecrets, Secret},
    util::{clip, quoted_last},
};

/// Where a key goes, in the form for an endpoint.
pub(super) const USE_KEY_FIELD: &str = "Enter it in the API key field instead.";

/// Puts a draft on top of a saved provider, like [`apply`]. Refuses to take a key that was
/// saved for one host to another one, unless `confirmed` names the new host. Servers do move,
/// but nobody should give a key away by accident.
pub(super) fn change(
    provider: Provider,
    secrets: ProviderSecrets,
    draft: ProviderDraft,
    confirmed: Option<&str>,
) -> Result<(Provider, ProviderSecrets), ApiError> {
    let old_url = provider.base_url.clone();
    // What comes with the draft is meant for the address in it.
    let new_key = draft.api_key.is_some();
    let new_headers: Vec<String> = (draft.headers.iter().flatten())
        .filter(|(_, value)| value.trim() != HIDDEN)
        .map(|(name, _)| name.trim().to_owned())
        .collect();
    let (provider, secrets) = apply(provider, secrets, draft)?;
    let host = |url: &str| {
        let url = reqwest::Url::parse(url).ok()?;
        let port = url.port().map(|port| format!(":{port}"));
        Some(format!("{}{}", url.host_str()?, port.unwrap_or_default()))
    };
    let key = secrets.api_key.is_some() && !new_key;
    let headers = (secrets.headers.keys()).any(|name| !new_headers.contains(name));
    let (old, new) = (host(&old_url), host(&provider.base_url).unwrap_or_default());
    let known = old.as_ref() == Some(&new)
        || confirmed.is_some_and(|host| host.trim().eq_ignore_ascii_case(&new));
    if known || !(key || headers) {
        return Ok((provider, secrets));
    }
    let old = old.unwrap_or_else(|| "another address".to_owned());
    let message = if key {
        format!(
            "The saved key belongs to {old}. Enter the key for {new}, or confirm that the saved one may be sent there."
        )
    } else {
        format!(
            "The saved header values belong to {old}. Enter those for {new}, or confirm that the saved ones may be sent there."
        )
    };
    Err(ApiError {
        host: Some(new),
        ..ApiError::invalid(vec![FieldError {
            field: "baseUrl".to_owned(),
            message,
            reason: Some(ErrorReason::StoredKeyNewHost),
        }])
    })
}

/// Puts a draft's values on top of a provider and checks the result. Secret values go
/// to the secrets, never to the provider.
pub(super) fn apply(
    mut provider: Provider,
    mut secrets: ProviderSecrets,
    draft: ProviderDraft,
) -> Result<(Provider, ProviderSecrets), ApiError> {
    let mut check = validate::Checker::default();
    // What was typed is never repeated where it may be a key.
    let is_key = ErrorReason::LooksLikeKey;
    if let Some(name) = draft.name {
        provider.name = name.trim().to_owned();
        check.require_or(
            is_key,
            keys::find(&provider.name).is_none(),
            "name",
            "This looks like a key, not a name. Enter it in the API key field instead.",
        );
    }
    if let Some(kind) = draft.kind {
        provider.kind = kind;
    }
    if let Some(url) = draft.base_url {
        provider.base_url = url;
    }
    check.limit(&provider.base_url, validate::URL, "baseUrl", "the base URL");
    provider.base_url = normalize_base_url(provider.kind, &provider.base_url);
    let url = reqwest::Url::parse(&provider.base_url).ok();
    check.require(
        url.as_ref()
            .is_some_and(|url| matches!(url.scheme(), "http" | "https") && url.has_host()),
        "baseUrl",
        "Enter a full URL, for example https://api.example.com/v1.",
    );
    if let Some(url) = &url {
        check.require_or(
            ErrorReason::PartsInUrl,
            url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none(),
            "baseUrl",
            "Leave keys and parameters out of the URL. Use the API key field or a header.",
        );
        check.require_or(
            is_key,
            keys::find_in_url(&provider.base_url) != Some(Look::Known),
            "baseUrl",
            "There is a key in this URL. Take it out and enter it in the API key field.",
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
        check.require(
            provider.models.len() <= validate::MODELS,
            "models",
            "Keep at most 2,000 models.",
        );
    }
    check.model(&provider.default_model, "defaultModel", USE_KEY_FIELD);
    for (index, model) in provider.models.iter().enumerate() {
        check.model(model, format!("models[{index}]"), USE_KEY_FIELD);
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
        check.require(
            headers.len() <= validate::HEADERS,
            "headers",
            format!("Use at most {} headers.", validate::HEADERS),
        );
        let mut names = std::collections::HashSet::new();
        for (name, value) in headers {
            let name = name.trim().to_owned();
            let value = value.trim();
            if name.is_empty() {
                continue;
            }
            if keys::find(&name).is_some() {
                check.require_or(
                    is_key,
                    false,
                    "headers",
                    "The name of a header looks like a key. Enter the key in the API key field instead, or as the header’s value.",
                );
                continue;
            }
            if reqwest::header::HeaderName::from_bytes(name.as_bytes()).is_err() {
                check.require(
                    false,
                    "headers",
                    "The name of a header has characters that are not allowed there, such as a space or a colon. Enter only the name, such as X-Api-Key, and put the rest in its value.",
                );
                continue;
            }
            let shown = clip(&name, 60);
            check.limit(&name, validate::HEADER_NAME, "headers", "the header’s name");
            check.limit(
                value,
                validate::HEADER_VALUE,
                "headers",
                &format!("the value of the header “{shown}”"),
            );
            check.require(
                names.insert(name.to_lowercase()),
                "headers",
                format!("The header “{shown}” is there twice. Capitals make no difference in a header’s name. Keep one of them."),
            );
            check.require(
                reqwest::header::HeaderValue::from_str(value).is_ok(),
                "headers",
                format!("The value of the header “{shown}” has characters that cannot be sent. Enter it again."),
            );
            if !is_secret_header(&name) {
                check.require_or(
                    is_key,
                    keys::find(value) != Some(Look::Known),
                    "headers",
                    format!("The value of the header “{shown}” looks like a key, and this header is stored and shown as it is. Enter the key in the API key field instead."),
                );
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
                format!("Enter a value for the header {}", quoted_last(&shown)),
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
        check.limit(key, validate::HEADER_VALUE, "apiKey", "the key");
        secrets.api_key = (!key.is_empty()).then(|| Secret::new(key));
    }
    if let Some(name) = draft.api_key_env {
        let name = name.trim();
        let is_name = !name.starts_with(|c: char| c.is_ascii_digit())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if keys::find(name).is_some() {
            check.require_or(
                is_key,
                false,
                "apiKeyEnv",
                "This looks like a key, not the name of a variable. Enter it in the API key field instead.",
            );
        } else {
            check.require(
                is_name,
                "apiKeyEnv",
                "Enter the name of an environment variable, such as OPENAI_API_KEY: letters, digits and underscores, not starting with a digit.",
            );
            check.limit(name, validate::VARIABLE, "apiKeyEnv", "the variable’s name");
        }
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
    use crate::{
        core::{Core, CoreOptions},
        model::ProviderKind,
    };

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
