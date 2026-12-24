//! Clients for model endpoints.
//!
//! [`ModelClient`] is the only thing the engine knows about. Two implementations
//! exist: [`openai`] for every endpoint with a `/chat/completions` route, and
//! [`anthropic`] for the Messages API. Retrying, timeouts, redaction and parameter
//! fallback live in the shared HTTP layer so both behave the same way.

mod anthropic;
mod catalog;
mod http;
pub(crate) mod json;
mod lenient;
mod openai;
mod presets;

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use futures_util::future::BoxFuture;

use crate::{
    engine::Pace,
    error::ErrorReason,
    model::{ProviderKind, Usage},
    secrets::Secret,
    util::clip,
};

pub(crate) use http::is_loopback;
pub use presets::ProviderPreset;
pub(crate) use presets::presets;

/// Longest piece of an endpoint's own text to pass on.
pub(crate) const MAX_REMOTE: usize = 300;

/// Why a call to an endpoint failed. The message holds only Current's own words;
/// [`ProviderError::remote_text`] has the endpoint's. Secrets are removed from both.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub(crate) enum ProviderError {
    /// 401 or 403.
    #[error("The endpoint rejected the API key ({status}). Check the key in Settings.")]
    Auth {
        /// HTTP status.
        status: u16,
        /// The endpoint's own words.
        remote: String,
    },
    /// 404: wrong URL or unknown model.
    #[error(
        "The endpoint did not find the URL or the model. Check the base URL and model name.{hint}"
    )]
    NotFound {
        /// Advice that fits this URL, after a space. Empty when there is none.
        hint: String,
        /// The endpoint's own words.
        remote: String,
    },
    /// A 3xx. Following it could hand the credentials to another host.
    #[error(
        "The endpoint redirects to another address, which could receive your key. If you trust that address, enter it as the base URL."
    )]
    Redirected {
        /// Scheme, host and port of the new address. The endpoint chose it.
        remote: String,
    },
    /// The endpoint answered with success and an error message inside.
    #[error("The endpoint reported an error. Try again in a moment.")]
    Reported {
        /// The endpoint's own words.
        remote: String,
    },
    /// 429 after every retry.
    #[error("The endpoint is limiting requests. Send fewer at once, or try again later.")]
    RateLimited {
        /// The endpoint's own words.
        remote: String,
    },
    /// 402, or a 429 that waiting will not fix.
    #[error(
        "The account behind this endpoint has no credit left. Add credit to it, then run again."
    )]
    Quota {
        /// The endpoint's own words.
        remote: String,
    },
    /// Any other 4xx.
    #[error("The endpoint did not accept the request ({status}). Try another model.")]
    Rejected {
        /// HTTP status.
        status: u16,
        /// The endpoint's own words.
        remote: String,
    },
    /// 5xx after every retry.
    #[error("The endpoint had a server error ({status}). Try again in a moment.")]
    Server {
        /// HTTP status.
        status: u16,
        /// The endpoint's own words.
        remote: String,
    },
    /// No reply in time, after every retry.
    #[error(
        "The endpoint did not reply within {secs} seconds. Raise the timeout in Settings or pick a faster model."
    )]
    Timeout {
        /// The limit that was hit.
        secs: u64,
    },
    /// Could not connect.
    #[error("Current could not reach the endpoint. {advice}")]
    Unreachable {
        /// What is wrong, if that is known, and what to do.
        advice: &'static str,
        /// What the system reported, without secrets.
        detail: String,
    },
    /// 403 with a web page: something between Current and the endpoint answered.
    #[error(
        "A web page answered instead of the endpoint ({status}). A firewall, a proxy or a sign-in page may be in the way."
    )]
    Blocked {
        /// HTTP status.
        status: u16,
    },
    /// The model declined to answer.
    #[error("The model declined to answer. Reword the question or choose another model.")]
    Refused {
        /// Reason given, if any.
        remote: String,
    },
    /// A reply that is not what the protocol promises.
    #[error("The endpoint sent a reply Current could not read. {detail}")]
    BadReply {
        /// Short reason.
        detail: String,
    },
    /// The provider's settings cannot make a request.
    #[error("{0}")]
    Setup(String),
    /// The [`Gate`] held the request back.
    #[error("{0}")]
    NotSent(String),
}

impl ProviderError {
    /// Whether every further call is bound to fail the same way.
    pub fn is_fatal(&self) -> bool {
        matches!(
            self,
            Self::Auth { .. }
                | Self::NotFound { .. }
                | Self::Redirected { .. }
                | Self::Quota { .. }
                | Self::Setup(_)
                | Self::NotSent(_)
        )
    }

    /// What a program may want to act on, apart from the words.
    pub(crate) fn reason(&self) -> Option<ErrorReason> {
        match self {
            Self::Auth { .. } => Some(ErrorReason::KeyRejected),
            Self::Timeout { .. } => Some(ErrorReason::Timeout),
            Self::NotFound { .. }
            | Self::Redirected { .. }
            | Self::Unreachable { .. }
            | Self::Setup(_) => Some(ErrorReason::EndpointSetup),
            // Not a matter of the endpoint's settings, or nobody can tell.
            Self::Reported { .. }
            | Self::RateLimited { .. }
            | Self::Quota { .. }
            | Self::Rejected { .. }
            | Self::Server { .. }
            | Self::Blocked { .. }
            | Self::Refused { .. }
            | Self::BadReply { .. }
            | Self::NotSent(_) => None,
        }
    }

    /// What the system reported, for the record in the data folder.
    pub(crate) fn detail(&self) -> Option<&str> {
        match self {
            Self::Unreachable { detail, .. } => Some(detail),
            _ => None,
        }
    }

    /// What the endpoint itself said, if anything. Not part of the message: a stranger may
    /// have written it.
    pub fn remote_text(&self) -> Option<String> {
        match self {
            Self::Auth { remote, .. }
            | Self::NotFound { remote, .. }
            | Self::Reported { remote }
            | Self::RateLimited { remote }
            | Self::Quota { remote }
            | Self::Rejected { remote, .. }
            | Self::Server { remote, .. }
            | Self::Redirected { remote }
            | Self::Refused { remote } => (!remote.is_empty()).then(|| clip(remote, MAX_REMOTE)),
            Self::Timeout { .. }
            | Self::Unreachable { .. }
            | Self::Blocked { .. }
            | Self::BadReply { .. }
            | Self::Setup(_)
            | Self::NotSent(_) => None,
        }
    }
}

/// Everything needed to talk to one endpoint. `Debug` hides credentials.
#[derive(Debug, Clone)]
pub(crate) struct Endpoint {
    /// Wire protocol.
    pub kind: ProviderKind,
    /// Base URL.
    pub base_url: String,
    /// API key, if any.
    pub api_key: Option<Secret>,
    /// Extra headers. All values are treated as secret.
    pub headers: BTreeMap<String, Secret>,
    /// Limit for one attempt.
    pub timeout: Duration,
    /// How to retry.
    pub retry: RetryPolicy,
    /// Asked before every request, retries included. `None` lets all through.
    pub gate: Option<Arc<dyn Gate>>,
}

/// Counts requests at the moment they are sent, and can hold them back.
pub trait Gate: Send + Sync + std::fmt::Debug {
    /// Called once for each HTTP request, right before it is sent. An error holds it back:
    /// nothing is sent, nothing is tried again, and the text says why. It may block: it runs
    /// on a thread for that. When the call is dropped meanwhile, it still runs to its end.
    fn admit(&self) -> Result<(), String>;

    /// The pace that all requests through this gate share, so that one refusal for the rate
    /// slows all of them down. With `None` each call backs off by itself.
    fn pace(&self) -> Option<&Pace> {
        None
    }
}

/// When and how long to wait between attempts.
#[derive(Debug, Clone, Copy)]
pub struct RetryPolicy {
    /// Attempts in total, including the first.
    pub attempts: u32,
    /// Wait before the second attempt. Doubles each time.
    pub base_delay: Duration,
    /// Longest wait, also applied to `Retry-After`.
    pub max_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            attempts: 4,
            base_delay: Duration::from_millis(600),
            max_delay: Duration::from_secs(45),
        }
    }
}

/// Who wrote a chat turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// Us.
    User,
    /// The model.
    Assistant,
}

impl Role {
    fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
        }
    }
}

/// One request to a model.
#[derive(Debug, Clone)]
pub(crate) struct ChatRequest {
    /// Model id.
    pub model: String,
    /// System prompt.
    pub system: String,
    /// Conversation. Starts and ends with a user turn.
    pub turns: Vec<(Role, String)>,
    /// Sampling temperature. Dropped when the endpoint does not take one.
    pub temperature: f64,
    /// Limit on the reply, including any reasoning.
    pub max_tokens: u32,
    /// Whether the reply should be a JSON object.
    pub json: bool,
}

/// A model's reply.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ChatReply {
    /// Reply text without reasoning blocks.
    pub text: String,
    /// Whether the reply hit `max_tokens`.
    pub truncated: bool,
    /// Tokens sent.
    pub prompt_tokens: u64,
    /// Tokens received.
    pub completion_tokens: u64,
}

impl ChatReply {
    pub(crate) fn add_to(&self, usage: &mut Usage) {
        usage.prompt_tokens += self.prompt_tokens;
        usage.completion_tokens += self.completion_tokens;
    }
}

/// What a check without a model found out about the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyCheck {
    /// There is no key to check.
    NoKey,
    /// The endpoint accepts this key and turns away a request without one.
    Accepted,
    /// The endpoint answers whether or not there is a key, so a wrong one goes unnoticed.
    NotChecked,
}

/// A model endpoint.
pub(crate) trait ModelClient: Send + Sync {
    /// Sends one request, retrying as the policy allows.
    fn chat<'a>(
        &'a self,
        request: &'a ChatRequest,
    ) -> BoxFuture<'a, Result<ChatReply, ProviderError>>;

    /// Lists the models that can hold a conversation, the newest first where the endpoint
    /// gives dates. Fails with `NotFound` when the endpoint has no such route.
    fn models(&self) -> BoxFuture<'_, Result<Vec<String>, ProviderError>>;

    /// Checks the address and the key without a request to a model. Fails with `NotFound`
    /// when the endpoint does not list its models.
    fn check(&self) -> BoxFuture<'_, Result<KeyCheck, ProviderError>>;
}

/// Builds the client for an endpoint.
pub(crate) fn connect(endpoint: Endpoint) -> Result<Arc<dyn ModelClient>, ProviderError> {
    Ok(match endpoint.kind {
        ProviderKind::Openai => Arc::new(openai::OpenAiClient::new(endpoint)?),
        ProviderKind::Anthropic => Arc::new(anthropic::AnthropicClient::new(endpoint)?),
    })
}

/// Tidies a base URL: trims it and removes a route pasted along with it.
pub(crate) fn normalize_base_url(kind: ProviderKind, url: &str) -> String {
    let mut url = url.trim().trim_end_matches('/');
    let routes: &[&str] = match kind {
        ProviderKind::Openai => &["/chat/completions", "/completions", "/models", "/responses"],
        ProviderKind::Anthropic => &["/v1/messages", "/messages", "/v1/models", "/v1"],
    };
    for route in routes {
        if let Some(rest) = url.strip_suffix(route) {
            url = rest.trim_end_matches('/');
            break;
        }
    }
    url.to_owned()
}

/// Header names whose values are harmless and useful to see. Everything else may be a
/// credential, whatever it is called.
const PUBLIC_HEADERS: [&str; 7] = [
    "anthropic-beta",
    "anthropic-version",
    "http-referer",
    "openai-organization",
    "openai-project",
    "user-agent",
    "x-title",
];

/// Whether a header's value is treated like a key: every header, except for a short list
/// of names that never carry one.
pub fn is_secret_header(name: &str) -> bool {
    !PUBLIC_HEADERS.contains(&name.trim().to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_program_acts_on_has_a_word() {
        use ProviderError as E;
        let said = || "said".to_owned();
        let setup = Some(ErrorReason::EndpointSetup);
        for (error, reason) in [
            (
                E::Auth {
                    status: 401,
                    remote: said(),
                },
                Some(ErrorReason::KeyRejected),
            ),
            (E::Timeout { secs: 5 }, Some(ErrorReason::Timeout)),
            (
                E::NotFound {
                    hint: said(),
                    remote: said(),
                },
                setup,
            ),
            (E::Redirected { remote: said() }, setup),
            (
                E::Unreachable {
                    advice: "said",
                    detail: said(),
                },
                setup,
            ),
            (E::Setup(said()), setup),
            (E::Reported { remote: said() }, None),
            (E::RateLimited { remote: said() }, None),
            (E::Quota { remote: said() }, None),
            (
                E::Rejected {
                    status: 422,
                    remote: said(),
                },
                None,
            ),
            (
                E::Server {
                    status: 500,
                    remote: said(),
                },
                None,
            ),
            (E::Blocked { status: 403 }, None),
            (E::Refused { remote: said() }, None),
            (E::BadReply { detail: said() }, None),
            (E::NotSent(said()), None),
        ] {
            assert_eq!(error.reason(), reason, "{error:?}");
        }
    }

    #[test]
    fn base_urls_lose_pasted_routes() {
        let openai = |url| normalize_base_url(ProviderKind::Openai, url);
        assert_eq!(
            openai(" http://localhost:11434/v1/ "),
            "http://localhost:11434/v1"
        );
        assert_eq!(
            openai("https://openrouter.ai/api/v1/chat/completions"),
            "https://openrouter.ai/api/v1"
        );
        for url in [
            "https://api.anthropic.com/v1/messages",
            "https://api.anthropic.com/v1",
            "https://api.anthropic.com/",
        ] {
            assert_eq!(
                normalize_base_url(ProviderKind::Anthropic, url),
                "https://api.anthropic.com"
            );
        }
    }

    #[test]
    fn only_a_few_header_names_are_public() {
        for name in [
            "X-Gateway",
            "X-Access-Pass",
            "X-Session",
            "Authorization",
            "X-Team",
            "",
        ] {
            assert!(is_secret_header(name), "{name}");
        }
        for name in [
            "anthropic-version",
            "HTTP-Referer",
            " X-Title ",
            "OpenAI-Project",
        ] {
            assert!(!is_secret_header(name), "{name}");
        }
    }

    #[test]
    fn endpoint_debug_hides_credentials() {
        let endpoint = Endpoint {
            kind: ProviderKind::Openai,
            base_url: "http://x".into(),
            api_key: Some(Secret::new("sk-very-secret")),
            headers: [("X-Token".to_owned(), Secret::new("very-hidden"))].into(),
            timeout: Duration::from_secs(1),
            retry: RetryPolicy::default(),
            gate: None,
        };
        assert!(!format!("{endpoint:?}").contains("very"));
    }
}
