//! Model endpoints. Tools can list and test them. Only a person can add or change one,
//! in the app or with `current-mcp providers`, because an endpoint receives an API key.

use std::sync::Arc;

use current_core::{
    ErrorReason, KeySource, ProviderProbe, ProviderStep, ProviderTestResult, SimulationConfig,
    providers::Gate,
};

use super::{Context, Reply, blocking, reply};
use crate::{
    error::ToolError,
    input, output, program,
    render::{line, quoted, word},
    server::{Server, TESTS},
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
        tested_at: provider.tested_at,
        missing: provider.missing.into_iter().map(word).collect(),
    }
}

/// What to know before a run on an endpoint that no test has passed.
pub(super) fn untested(provider: &current_core::Provider) -> Option<String> {
    provider.missing.contains(&ProviderStep::Test).then(|| {
        format!(
            "“{}” has not passed a connection test with its present settings. Call test_provider first{}.",
            line(&provider.name),
            // Without a model the test may leave open whether the key works.
            if provider.missing.contains(&ProviderStep::Model) {
                ", with this simulation’s model as `model`"
            } else {
                ""
            }
        )
    })
}

/// The endpoint a saved setup names, when it still exists.
pub(super) fn provider_of(
    server: &Server,
    config: &SimulationConfig,
) -> Result<Option<current_core::Provider>, ToolError> {
    let Some(id) = &config.provider_id else {
        return Ok(None);
    };
    Ok(server.core.providers()?.into_iter().find(|p| &p.id == id))
}

/// How the user adds an endpoint. The agent passes this on.
fn how_to_add() -> String {
    format!(
        "Ask the user to add one in the Current app under Settings, or with `{}` in a terminal. You cannot do this yourself, because an endpoint receives the user’s API key.",
        program::command("providers add")
    )
}

pub(super) fn list_providers(server: &Server) -> Result<Reply, ToolError> {
    let providers = server.core.providers()?;
    let mut text = if providers.is_empty() {
        format!("No model endpoint is set up. {}", how_to_add())
    } else {
        "Model endpoints:".to_owned()
    };
    for p in &providers {
        text.push_str(&format!(
            "\n- {} ({}, {}, {}, key: {}, {}), id `{}`",
            line(&p.name),
            word(p.kind),
            p.base_url,
            match p.default_model.as_str() {
                "" => "no default model".to_owned(),
                model => format!("model {}", line(model)),
            },
            word(p.key_source),
            (p.tested_at.as_ref())
                .map_or_else(|| "not tested".to_owned(), |at| format!("tested {at}")),
            p.id
        ));
        if !p.headers.is_empty() {
            // Names only: a value can be a credential.
            let names: Vec<_> = p.headers.keys().map(String::as_str).collect();
            text.push_str(&format!(", headers: {}", names.join(", ")));
        }
        if let (Some(name), KeySource::None) = (&p.api_key_env, p.key_source) {
            text.push_str(&format!(
                ". The variable {name} is not set for this server: the user adds it to the MCP client’s configuration"
            ));
        }
        if p.missing.contains(&ProviderStep::Model) {
            text.push_str(
                ". Without a default model, each simulation needs `model`: ask the user which one",
            );
        }
    }
    let mut untested = (providers.iter())
        .filter(|p| p.missing.contains(&ProviderStep::Test))
        .peekable();
    if untested.peek().is_some() {
        text.push_str(
            "\n\nNext: Call test_provider for an endpoint that is not tested, before a run on it.",
        );
        if untested.any(|p| p.missing.contains(&ProviderStep::Model)) {
            text.push_str(
                " If it has no default model, ask the user which model to use and pass it as `model`.",
            );
        }
    }
    let providers = providers.into_iter().map(provider_out).collect();
    reply(text, &output::Providers { providers })
}

pub(super) async fn test_provider(
    server: &Server,
    args: input::TestProvider,
    context: &Context,
) -> Result<Reply, ToolError> {
    // Refused and not queued: whoever sends hundreds would hold every thread otherwise.
    let Ok(permit) = Arc::clone(&server.testing).try_acquire_owned() else {
        return Err(ToolError::new(format!(
            "No request was sent: {TESTS} tests are going on, which is as many as this server does at once."
        ))
        .next("Wait for them to answer, then call the tool again."));
    };
    let (closing, cancelled) = (server.closing.clone(), context.ct.clone());
    let (provider, tested, stopped) = blocking(server, move |server| {
        let _permit = permit;
        let provider = find_provider(server, args.provider.as_deref())?;
        let probe = ProviderProbe {
            id: Some(provider.id.clone()),
            draft: None,
            model: args.model,
            // For the user to give, in the app: with it a saved key goes to another host.
            send_key_to: None,
        };
        let gate = server.ledger.gate(&server.core)?;
        // Leaving this early drops the request.
        let tested = tokio::runtime::Handle::current().block_on(async {
            tokio::select! {
                biased;
                () = closing.cancelled() => Err(is_closing()),
                () = cancelled.cancelled() => Err(ToolError::new("The request was cancelled.")),
                tested = server.core.test_provider_through(probe, Some(Arc::clone(&gate) as Arc<dyn Gate>)) => Ok(tested?),
            }
        })?;
        let stopped = (gate.refused()).then(|| server.ledger.after_stopped_test(&server.core));
        Ok((provider, tested, stopped))
    })
    .await?;
    let no_model = tested.model.is_empty();
    let mut text = format!(
        "“{}” {}: ",
        line(&provider.name),
        if no_model {
            "without a model".to_owned()
        } else {
            format!("with model {}", line(&tested.model))
        }
    );
    match &tested.error {
        None if no_model => text.push_str(&format!(
            "{}\n\nNext: {}",
            without_model(&tested),
            if tested.key_checked == Some(false) {
                "Ask the user which model to use, then call test_provider again with it as `model`."
            } else {
                "To test a model as well, ask the user which one and pass it as `model`."
            }
        )),
        None => text.push_str(&format!("replied in {} ms.", tested.latency_ms)),
        Some(error) => {
            text.push_str(&format!("no usable reply. {error}"));
            if let Some(said) = &tested.remote_text {
                text.push_str(&format!("\n\n{}", quoted([said])));
            }
            let next = stopped.unwrap_or_else(|| {
                format!(
                    "{}Tell the user. Only the user can change an endpoint, in the Current app under Settings or with `{}`.",
                    if no_model {
                        "If the user knows the name of a model, test again with it as `model`. "
                    } else if tested.error_reason == Some(ErrorReason::KeyRejected) {
                        ""
                    } else {
                        "If the error asks for another model, test again with that as `model`. Otherwise: "
                    },
                    program::command("providers")
                )
            });
            text.push_str(&format!("\n\nNext: {next}"));
        }
    }
    if let Some(warning) = &tested.warning {
        text.push_str(&format!("\n\nWarning: {}", line(warning)));
    }
    let result = output::TestedProvider {
        provider: output::Ref {
            id: provider.id,
            name: provider.name,
        },
        model: tested.model,
        ok: tested.ok,
        key_checked: tested.key_checked,
        latency_ms: tested.latency_ms,
        error: tested.error,
        untrusted_endpoint_text: tested.remote_text,
        warning: tested.warning,
    };
    reply(text, &result)
}

/// What a test that asked no model has found out.
pub(crate) fn without_model(tested: &ProviderTestResult) -> String {
    let found = match tested.key_checked {
        Some(true) => "The address is right and the key is accepted.",
        Some(false) => {
            "The address is right, but the key was not checked. A wrong key shows only when a model is asked, so the endpoint still counts as not tested."
        }
        None => "The address is right. No key is set.",
    };
    format!("replied in {} ms. {found}", tested.latency_ms)
}

fn is_closing() -> ToolError {
    ToolError::new("This server is closing.")
}

/// Why there is not one provider to choose.
pub(crate) enum Miss {
    None,
    Several,
}

/// The provider with this id, or the only one with this exact name.
pub(crate) fn pick(
    mut providers: Vec<current_core::Provider>,
    wanted: &str,
) -> Result<current_core::Provider, Miss> {
    let wanted = wanted.trim();
    if let Some(at) = providers.iter().position(|p| p.id == wanted) {
        return Ok(providers.swap_remove(at));
    }
    providers.retain(|p| p.name == wanted);
    match providers.pop() {
        None => Err(Miss::None),
        Some(provider) if providers.is_empty() => Ok(provider),
        Some(_) => Err(Miss::Several),
    }
}

/// Finds a provider by id or exact name, or takes the only one.
pub(super) fn find_provider(
    server: &Server,
    wanted: Option<&str>,
) -> Result<current_core::Provider, ToolError> {
    let mut providers = server.core.providers()?;
    let names = providers
        .iter()
        .map(|p| format!("“{}”", line(&p.name)))
        .collect::<Vec<_>>()
        .join(", ");
    let none = || ToolError::new("No model endpoint is set up.").next(how_to_add());
    if providers.is_empty() {
        return Err(none());
    }
    let Some(wanted) = wanted.map(str::trim).filter(|w| !w.is_empty()) else {
        return match providers.len() {
            1 => providers.pop().ok_or_else(none),
            _ => Err(ToolError::field(
                "provider",
                format!("Several endpoints are set up. Choose one: {names}."),
            )),
        };
    };
    pick(providers, wanted).map_err(|miss| {
        let message = match miss {
            Miss::None => {
                format!("There is no endpoint with this id or name. Endpoints: {names}.")
            }
            Miss::Several => {
                "Several endpoints have this name. Use the id from list_providers.".to_owned()
            }
        };
        ToolError::field("provider", message)
    })
}
