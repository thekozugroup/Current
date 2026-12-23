//! Model endpoints. Tools can list and test them. Only a person can add or change one,
//! in the app or with `current-mcp providers`, because an endpoint receives an API key.

use current_core::ProviderProbe;

use super::{Context, Reply, blocking, reply, word};
use crate::{
    error::ToolError,
    input, output,
    render::{full_error, line, quoted},
    server::Server,
};

pub(crate) fn provider_out(provider: current_core::Provider) -> output::Provider {
    output::Provider {
        kind: word(provider.kind),
        key_source: word(provider.key_source),
        id: provider.id,
        name: provider.name,
        base_url: provider.base_url,
        default_model: provider.default_model,
        api_key_env: provider.api_key_env,
        // Names only: a value can be a credential.
        headers: provider.headers.into_keys().collect(),
    }
}

/// How the user adds an endpoint. The agent passes this on.
fn how_to_add(server: &Server) -> String {
    let folder = server
        .data_dir
        .as_ref()
        .map(|dir| format!(" --data-dir \"{dir}\""))
        .unwrap_or_default();
    format!(
        "Ask the user to add one in the Current app under Settings, or with `current-mcp providers add{folder}` in a terminal. You cannot do this yourself, because an endpoint receives the user's API key."
    )
}

pub(super) fn list_providers(server: &Server) -> Result<Reply, ToolError> {
    let providers: Vec<_> = server
        .core
        .providers()?
        .into_iter()
        .map(provider_out)
        .collect();
    let mut text = if providers.is_empty() {
        format!("No model endpoint is set up. {}", how_to_add(server))
    } else {
        "Model endpoints:".to_owned()
    };
    for p in &providers {
        text.push_str(&format!(
            "\n- {} ({}, {}, model {}, key: {}), id `{}`",
            line(&p.name),
            p.kind,
            p.base_url,
            line(&p.default_model),
            p.key_source,
            p.id
        ));
        if let (Some(name), "none") = (&p.api_key_env, p.key_source.as_str()) {
            text.push_str(&format!(
                ". The variable {name} is not set for this server: the user adds it to the MCP client's configuration"
            ));
        }
    }
    reply(text, &output::Providers { providers })
}

pub(super) async fn test_provider(
    server: &Server,
    args: input::TestProvider,
    context: &Context,
) -> Result<Reply, ToolError> {
    let test = blocking(server, move |server| {
        let provider = find_provider(server, args.provider.as_deref())?;
        let probe = ProviderProbe {
            id: Some(provider.id.clone()),
            draft: None,
            model: args.model,
        };
        let tested =
            tokio::runtime::Handle::current().block_on(server.core.test_provider(probe))?;
        Ok((provider, tested))
    });
    let (provider, tested) = tokio::select! {
        () = server.closing.cancelled() => return Err(ToolError::new("This server is closing.")),
        () = context.ct.cancelled() => return Err(ToolError::new("The request was cancelled.")),
        done = test => done?,
    };
    let result = output::TestedProvider {
        provider: output::Ref {
            id: provider.id,
            name: provider.name,
        },
        model: tested.model,
        ok: tested.ok,
        latency_ms: tested.latency_ms,
        untrusted_text: tested.error.iter().map(|_| "error".to_owned()).collect(),
        error: full_error(tested.error.as_deref(), tested.remote_text.as_deref()),
        warning: tested.warning,
    };
    let mut text = format!(
        "\"{}\" with model {}: ",
        line(&result.provider.name),
        line(&result.model)
    );
    match &result.error {
        None => text.push_str(&format!("replied in {} ms.", result.latency_ms)),
        Some(error) => text.push_str(&format!(
            "no usable reply.\n\n{}\n\nNext: Tell the user. Only the user can change an endpoint, in the Current app under Settings or with `current-mcp providers`.",
            quoted([error])
        )),
    }
    if let Some(warning) = &result.warning {
        text.push_str(&format!("\n\nWarning: {}", line(warning)));
    }
    reply(text, &result)
}

/// Finds a provider by id or exact name, or takes the only one.
pub(super) fn find_provider(
    server: &Server,
    wanted: Option<&str>,
) -> Result<current_core::Provider, ToolError> {
    let mut providers = server.core.providers()?;
    let names = providers
        .iter()
        .map(|p| format!("\"{}\"", line(&p.name)))
        .collect::<Vec<_>>()
        .join(", ");
    let none = || ToolError::new("No model endpoint is set up.").next(how_to_add(server));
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
