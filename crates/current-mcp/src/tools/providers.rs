//! Providers. No key is ever read from or written to the protocol.

use current_core::ProviderDraft;
use serde::Serialize;

use super::{Reply, reply};
use crate::{error::ToolError, input, output, render::line, server::Server};

/// The word an enum of the core serialises to.
pub(super) fn word(value: impl Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn provider_out(provider: current_core::Provider) -> output::Provider {
    output::Provider {
        kind: word(provider.kind),
        key_source: word(provider.key_source),
        id: provider.id,
        name: provider.name,
        base_url: provider.base_url,
        default_model: provider.default_model,
        api_key_env: provider.api_key_env,
        headers: provider.headers.into_keys().collect(),
    }
}

pub(super) fn list_providers(server: &Server) -> Result<Reply, ToolError> {
    let providers: Vec<_> = server
        .core
        .providers()?
        .into_iter()
        .map(provider_out)
        .collect();
    let mut text = if providers.is_empty() {
        "No providers yet. Add one with add_provider, or in the Current app under Settings."
            .to_owned()
    } else {
        "Providers:".to_owned()
    };
    for p in &providers {
        text.push_str(&format!(
            "\n- {} ({}, {}, model {}, key: {}), id `{}`",
            line(&p.name),
            p.kind,
            p.base_url,
            p.default_model,
            p.key_source,
            p.id
        ));
    }
    reply(text, &output::Providers { providers })
}

const KEY_PREFIXES: [&str; 14] = [
    "sk-",
    "sk_",
    "gsk_",
    "xai-",
    "hf_",
    "r8_",
    "pplx-",
    "nvapi-",
    "csk-",
    "fw_",
    "AIza",
    "ghp_",
    "github_pat_",
    "Bearer ",
];

/// A long run of letters mixed with digits, as keys have and names do not.
fn has_random_run(value: &str, separator: impl Fn(char) -> bool, length: usize) -> bool {
    value.split(separator).any(|part| {
        part.len() >= length
            && part.chars().any(|c| c.is_ascii_digit())
            && part.chars().any(|c| c.is_ascii_alphabetic())
    })
}

/// Whether a value given as a variable name is not one, most likely a pasted key.
fn not_a_variable_name(value: &str) -> bool {
    value.len() > 64
        || value.starts_with(|c: char| c.is_ascii_digit())
        || !value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        || KEY_PREFIXES.iter().any(|prefix| value.starts_with(prefix))
        || has_random_run(value, |c| c == '_', 20)
}

pub(super) fn add_provider(server: &Server, args: input::AddProvider) -> Result<Reply, ToolError> {
    let mut problems = Vec::new();
    let variable = args
        .api_key_env
        .as_deref()
        .map(str::trim)
        .unwrap_or_default();
    if !variable.is_empty() && not_a_variable_name(variable) {
        problems.push((
            "api_key_env".to_owned(),
            "This looks like an API key, not the name of an environment variable. Keys must not travel through MCP. Set the key in this server's environment, pass the variable's name (such as OPENAI_API_KEY), and consider revoking a key that was pasted into a conversation.".to_owned(),
        ));
    }
    for (name, value) in args.headers.iter().flatten() {
        let looks_secret = current_core::providers::is_secret_header(name)
            || KEY_PREFIXES.iter().any(|prefix| value.starts_with(prefix))
            || has_random_run(value, |c| !c.is_ascii_alphanumeric(), 24);
        if looks_secret {
            problems.push((
                "headers".to_owned(),
                format!("Current treats the header \"{name}\" as a credential, and credentials must not travel through MCP. Use api_key_env for the key, or add the header in the Current app."),
            ));
        }
    }
    if args.default_model.trim().is_empty() {
        problems.push(("default_model".to_owned(), "Name a model.".to_owned()));
    }
    let name = args.name.trim();
    if server.core.providers()?.iter().any(|p| p.name == name) {
        problems.push((
            "name".to_owned(),
            "A provider with this name exists. Use it, or choose another name.".to_owned(),
        ));
    }
    if !problems.is_empty() {
        return Err(ToolError::fields(problems));
    }
    let provider = provider_out(server.core.create_provider(ProviderDraft {
        name: Some(args.name),
        kind: Some(args.kind.into()),
        base_url: Some(args.base_url),
        default_model: Some(args.default_model),
        headers: args.headers,
        api_key_env: args.api_key_env,
        ..ProviderDraft::default()
    })?);
    let warning = provider
        .api_key_env
        .as_ref()
        .filter(|_| provider.key_source == "none")
        .map(|name| {
            format!("The environment variable {name} is not set for this server. Add it to the server's env in the MCP client configuration and restart the server.")
        });
    let mut text = format!(
        "Added the provider \"{}\", id `{}`.",
        line(&provider.name),
        provider.id
    );
    if let Some(warning) = &warning {
        text.push_str(&format!("\n{warning}"));
    }
    reply(text, &output::AddedProvider { provider, warning })
}

/// Finds a provider by id or exact name, or takes the only one.
pub(super) fn find_provider(
    server: &Server,
    wanted: Option<&str>,
) -> Result<current_core::Provider, ToolError> {
    let mut providers = server.core.providers()?;
    let names = providers
        .iter()
        .map(|p| format!("\"{}\"", p.name))
        .collect::<Vec<_>>()
        .join(", ");
    let none = || {
        ToolError::field("provider", "No provider is set up.")
            .next("Call add_provider, or add one in the Current app under Settings.")
    };
    if providers.is_empty() {
        return Err(none());
    }
    let Some(wanted) = wanted.map(str::trim).filter(|w| !w.is_empty()) else {
        return match providers.len() {
            1 => providers.pop().ok_or_else(none),
            _ => Err(ToolError::field(
                "provider",
                format!("Several providers are set up. Choose one: {names}."),
            )),
        };
    };
    if let Some(at) = providers.iter().position(|p| p.id == wanted) {
        return Ok(providers.swap_remove(at));
    }
    providers.retain(|p| p.name == wanted);
    match providers.len() {
        1 => providers.pop().ok_or_else(none),
        0 => Err(ToolError::field(
            "provider",
            format!("There is no provider with this id or name. Providers: {names}."),
        )),
        _ => Err(ToolError::field(
            "provider",
            "Several providers have this name. Use the id from list_providers.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_keys_are_told_apart_from_variable_names() {
        for name in [
            "OPENAI_API_KEY",
            "openrouter_api_key",
            "AZURE_OPENAI_GPT4_API_KEY_EASTUS2",
            "TOKEN",
        ] {
            assert!(!not_a_variable_name(name), "{name}");
        }
        for key in [
            "sk-abc",
            "gsk_Zr8yQ1",
            "AIzaSyA1234567890abcdefg",
            "AKfjq3Lm9Zt2Qv8Xc4Bn7Ds1",
            "0123456789abcdef0123456789abcdef",
            "org_a81jf0qk2mzp4nd7sxe9rtb",
            "has space",
        ] {
            assert!(not_a_variable_name(key), "{key}");
        }
    }
}
