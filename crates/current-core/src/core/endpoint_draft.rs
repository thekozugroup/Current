//! Checks what somebody entered for an endpoint and puts it on top of what is saved.

use std::collections::{BTreeMap, HashSet};

use crate::{
    api::{types::ProviderDraft, validate},
    error::{ApiError, ErrorReason, FieldError, HeldBack},
    keys::{self, Look},
    model::{Provider, ProviderKind},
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
    let held_back = match (key, headers) {
        _ if known => None,
        (true, true) => Some(HeldBack::Both),
        (true, false) => Some(HeldBack::Key),
        (false, true) => Some(HeldBack::Headers),
        (false, false) => None,
    };
    let Some(held_back) = held_back else {
        return Ok((provider, secrets));
    };
    let old = old.unwrap_or_else(|| "another address".to_owned());
    let message = match held_back {
        HeldBack::Key => format!(
            "The saved key belongs to {old}. Enter the key for {new}, or confirm that the saved one may be sent there."
        ),
        HeldBack::Headers => format!(
            "The saved header values belong to {old}. Enter those for {new}, or confirm that the saved ones may be sent there."
        ),
        HeldBack::Both => format!(
            "The saved key and header values belong to {old}. Enter those for {new}, or confirm that the saved ones may be sent there."
        ),
    };
    Err(ApiError {
        host: Some(new),
        held_back: Some(held_back),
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
    provider: Provider,
    secrets: ProviderSecrets,
    draft: ProviderDraft,
) -> Result<(Provider, ProviderSecrets), ApiError> {
    let mut edit = Edit {
        provider,
        secrets,
        check: validate::Checker::default(),
    };
    if let Some(name) = draft.name {
        edit.name(&name);
    }
    edit.address(draft.kind, draft.base_url);
    edit.models(draft.default_model, draft.models);
    edit.hide_old_values();
    if let Some(headers) = draft.headers {
        edit.headers(headers);
    }
    if let Some(key) = draft.api_key {
        edit.key(&key);
    }
    if let Some(name) = draft.api_key_env {
        edit.key_variable(name.trim());
    }
    if let Some(secs) = draft.timeout_secs {
        edit.timeout(secs);
    }
    edit.check.finish()?;
    Ok((edit.provider, edit.secrets))
}

/// An endpoint while a draft is put on top of it, and what is wrong with the draft. What was
/// typed is never repeated where it may be a key.
struct Edit {
    provider: Provider,
    secrets: ProviderSecrets,
    check: validate::Checker,
}

impl Edit {
    fn name(&mut self, name: &str) {
        name.trim().clone_into(&mut self.provider.name);
        self.check.require_or(
            ErrorReason::LooksLikeKey,
            keys::find(&self.provider.name).is_none(),
            "name",
            "This looks like a key, not a name. Enter it in the API key field instead.",
        );
    }

    /// The API format and the base URL, which is written differently for each format.
    fn address(&mut self, kind: Option<ProviderKind>, base_url: Option<String>) {
        let provider = &mut self.provider;
        if let Some(kind) = kind {
            provider.kind = kind;
        }
        if let Some(url) = base_url {
            provider.base_url = url;
        }
        let check = &mut self.check;
        check.limit(&provider.base_url, validate::URL, "baseUrl", "the base URL");
        provider.base_url = normalize_base_url(provider.kind, &provider.base_url);
        let url = reqwest::Url::parse(&provider.base_url).ok();
        check.require(
            url.as_ref()
                .is_some_and(|url| matches!(url.scheme(), "http" | "https") && url.has_host()),
            "baseUrl",
            "Enter a full URL, for example https://api.example.com/v1.",
        );
        let Some(url) = url else { return };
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
            ErrorReason::LooksLikeKey,
            keys::find_in_url(&provider.base_url) != Some(Look::Known),
            "baseUrl",
            "There is a key in this URL. Take it out and enter it in the API key field.",
        );
    }

    fn models(&mut self, default_model: Option<String>, models: Option<Vec<String>>) {
        let (provider, check) = (&mut self.provider, &mut self.check);
        if let Some(model) = default_model {
            model.trim().clone_into(&mut provider.default_model);
        }
        if let Some(models) = models {
            let mut seen = HashSet::new();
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
    }

    /// Moves values to the secrets that are still with the endpoint, from before every header
    /// counted as one, when they could not move.
    fn hide_old_values(&mut self) {
        for (name, value) in &mut self.provider.headers {
            if is_secret_header(name) && value != HIDDEN {
                let value = std::mem::replace(value, HIDDEN.to_owned());
                self.secrets
                    .headers
                    .insert(name.clone(), Secret::new(value));
            }
        }
    }

    /// Replaces all headers. A value that is the placeholder stays the saved one.
    fn headers(&mut self, headers: BTreeMap<String, String>) {
        let mut saved = std::mem::take(&mut self.secrets.headers);
        self.provider.headers.clear();
        self.check.require(
            headers.len() <= validate::HEADERS,
            "headers",
            format!("Use at most {} headers.", validate::HEADERS),
        );
        let mut names = HashSet::new();
        for (name, value) in headers {
            let (name, value) = (name.trim(), value.trim());
            if name.is_empty() || !self.header_name(name) {
                continue;
            }
            self.header(name, value, names.insert(name.to_lowercase()));
            if is_secret_header(name) {
                self.secret_header(name, value, &mut saved);
            } else {
                self.open_header(name, value);
            }
        }
    }

    /// Checks a header's name. Returns whether its value is worth a look.
    fn header_name(&mut self, name: &str) -> bool {
        let field = "headers";
        if keys::find(name).is_some() {
            self.check.require_or(
                ErrorReason::LooksLikeKey,
                false,
                field,
                "The name of a header looks like a key. Enter the key in the API key field instead, or as the header’s value.",
            );
            return false;
        }
        let allowed = reqwest::header::HeaderName::from_bytes(name.as_bytes()).is_ok();
        self.check.require(
            allowed,
            field,
            "The name of a header has characters that are not allowed there, such as a space or a colon. Enter only the name, such as X-Api-Key, and put the rest in its value.",
        );
        if allowed {
            (self.check).limit(name, validate::HEADER_NAME, field, "the header’s name");
        }
        allowed
    }

    /// Checks what applies to every header. `first` is whether no other one has its name.
    fn header(&mut self, name: &str, value: &str, first: bool) {
        let shown = clip(name, 60);
        self.check.limit(
            value,
            validate::HEADER_VALUE,
            "headers",
            &format!("the value of the header “{shown}”"),
        );
        self.check.require(
            first,
            "headers",
            format!("The header “{shown}” is there twice. Capitals make no difference in a header’s name. Keep one of them."),
        );
        self.check.require(
            can_be_sent(value),
            "headers",
            format!("The value of the header “{shown}” has characters that cannot be sent. Enter it again."),
        );
    }

    /// A header whose value is stored and shown as it is.
    fn open_header(&mut self, name: &str, value: &str) {
        self.check.require_or(
            ErrorReason::LooksLikeKey,
            keys::find(value) != Some(Look::Known),
            "headers",
            format!(
                "The value of the header “{}” looks like a key, and this header is stored and shown as it is. Enter the key in the API key field instead.",
                clip(name, 60)
            ),
        );
        (self.provider.headers).insert(name.to_owned(), value.to_owned());
    }

    /// A header whose value nobody gets to see again. `saved` has the ones from before.
    fn secret_header(&mut self, name: &str, value: &str, saved: &mut BTreeMap<String, Secret>) {
        let secret = if value == HIDDEN {
            saved.remove(name)
        } else {
            Some(Secret::new(value))
        };
        self.check.require(
            secret.is_some(),
            "headers",
            format!(
                "Enter a value for the header {}",
                quoted_last(&clip(name, 60))
            ),
        );
        if let Some(secret) = secret {
            self.secrets.headers.insert(name.to_owned(), secret);
            (self.provider.headers).insert(name.to_owned(), HIDDEN.to_owned());
        }
    }

    /// The key itself. An empty one removes the saved one.
    fn key(&mut self, key: &str) {
        let key = key.trim();
        self.check.require(
            can_be_sent(key),
            "apiKey",
            "The key has characters that cannot be sent. Paste it again.",
        );
        (self.check).limit(key, validate::HEADER_VALUE, "apiKey", "the key");
        self.secrets.api_key = (!key.is_empty()).then(|| Secret::new(key));
    }

    /// The variable that holds the key. An empty name means none.
    fn key_variable(&mut self, name: &str) {
        let check = &mut self.check;
        if keys::find(name).is_some() {
            check.require_or(
                ErrorReason::LooksLikeKey,
                false,
                "apiKeyEnv",
                "This looks like a key, not the name of a variable. Enter it in the API key field instead.",
            );
        } else {
            check.require(
                !name.starts_with(|c: char| c.is_ascii_digit())
                    && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
                "apiKeyEnv",
                "Enter the name of an environment variable, such as OPENAI_API_KEY: letters, digits and underscores, not starting with a digit.",
            );
            check.limit(name, validate::VARIABLE, "apiKeyEnv", "the variable’s name");
        }
        self.provider.api_key_env = (!name.is_empty()).then(|| name.to_owned());
    }

    fn timeout(&mut self, secs: u32) {
        self.check.require(
            (5..=1800).contains(&secs),
            "timeoutSecs",
            "Choose between 5 and 1,800 seconds.",
        );
        self.provider.timeout_secs = secs;
    }
}

/// Whether a text can be the value of a header.
fn can_be_sent(value: &str) -> bool {
    reqwest::header::HeaderValue::from_str(value).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Core, CoreOptions};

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
