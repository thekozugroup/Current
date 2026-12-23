//! The HTTP layer under both clients: retries, timeouts, redaction and the memory of
//! which optional parameters an endpoint does not accept.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use reqwest::{
    Client, ClientBuilder, Method, StatusCode,
    header::{HeaderMap, HeaderName, HeaderValue, LOCATION, RETRY_AFTER},
};
use serde_json::Value;

use super::{Endpoint, Gate, KeyCheck, ProviderError, catalog, is_secret_header};
use crate::{
    model::ProviderKind,
    secrets::Secret,
    util::{Rng, one_line},
};

/// Largest reply read, errors and model lists included. A long chat reply is well under 1 MB.
const MAX_REPLY: usize = 4 * 1024 * 1024;

/// Shortest secret that is hidden in an answer. Servers without real keys are given words
/// such as `ollama`, which an answer may use.
const LEAST_IN_ANSWERS: usize = 12;

/// Asks the gate on a thread of its own: it may wait for a database or a file that another
/// program has locked, while the replies to other calls of the same task come in.
async fn admitted(gate: &Arc<dyn Gate>) -> Result<(), ProviderError> {
    let gate = Arc::clone(gate);
    let asked = tokio::task::spawn_blocking(move || gate.admit()).await;
    match asked.map_err(tokio::task::JoinError::try_into_panic) {
        Ok(answer) => answer.map_err(ProviderError::NotSent),
        Err(Ok(panic)) => std::panic::resume_unwind(panic),
        Err(Err(_)) => Err(ProviderError::NotSent(
            "Current is closing, so no request was sent.".to_owned(),
        )),
    }
}

/// Optional parameters found not to work. Shared by all calls of one client, so the
/// cost of finding out is one extra request per run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Quirks {
    pub no_json_mode: bool,
    pub no_temperature: bool,
    pub no_effort: bool,
    /// Newer OpenAI models take `max_completion_tokens` instead of `max_tokens`.
    pub completion_tokens_name: bool,
    /// Highest `max_tokens` the endpoint's context window left room for.
    pub token_cap: Option<u32>,
}

pub(super) struct Http {
    client: Client,
    endpoint: Endpoint,
    headers: HeaderMap,
    quirks: Mutex<Quirks>,
    /// Route that answers only to a valid key, where the list of models is open to anyone.
    key_route: Option<&'static str>,
}

/// How requests are sent to this address.
fn connection(url: &reqwest::Url, timeout: Duration) -> ClientBuilder {
    let builder = Client::builder()
        .user_agent(concat!("Current/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15).min(timeout))
        .timeout(timeout)
        // Headers go along with a redirect, to any host.
        .redirect(reqwest::redirect::Policy::none())
        // Every request is counted, so none may be repeated out of sight.
        .retry(reqwest::retry::never());
    // A system proxy cannot reach a model server on this machine.
    if is_loopback(url) {
        builder.no_proxy()
    } else {
        builder
    }
}

impl Http {
    pub(super) fn new(endpoint: Endpoint, mut headers: HeaderMap) -> Result<Self, ProviderError> {
        let url = reqwest::Url::parse(&endpoint.base_url)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https") && url.has_host())
            .ok_or_else(|| {
                ProviderError::Setup(
                    "The base URL is not valid. It should look like https://api.example.com/v1."
                        .to_owned(),
                )
            })?;
        for (name, value) in &endpoint.headers {
            headers.insert(header_name(name)?, secret_value(name, value.expose())?);
        }
        let client = connection(&url, endpoint.timeout).build().map_err(|_| {
            ProviderError::Setup("Current could not set up a secure connection.".to_owned())
        })?;
        Ok(Self {
            client,
            endpoint,
            headers,
            quirks: Mutex::new(Quirks::default()),
            key_route: (url.host_str() == Some("openrouter.ai")).then_some("/key"),
        })
    }

    fn quirks(&self) -> Quirks {
        *self.quirks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn learn(&self, new: Quirks) {
        let mut known = self.quirks.lock().unwrap_or_else(PoisonError::into_inner);
        *known = merge(*known, new);
    }

    /// Sends a request, retrying rate limits, server errors, timeouts and lost connections.
    /// With a shared pace, waiting out a rate limit is not one of the attempts.
    pub(super) async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, ProviderError> {
        let policy = self.endpoint.retry;
        let pace = self.endpoint.gate.as_ref().and_then(|gate| gate.pace());
        let mut attempt = 1;
        loop {
            let once = || self.send_once(method.clone(), path, body);
            let result = match pace {
                Some(pace) => pace.send(policy, once).await,
                None => once().await,
            };
            let (error, retry_after) = match result {
                Ok(value) => return Ok(value),
                Err(failure) => failure,
            };
            let retryable = match error {
                ProviderError::RateLimited { .. } => pace.is_none(),
                ProviderError::Server { .. }
                | ProviderError::Reported { .. }
                | ProviderError::Timeout { .. }
                | ProviderError::Unreachable { .. } => true,
                _ => false,
            };
            if !retryable || attempt >= policy.attempts {
                return Err(error);
            }
            let backoff = policy.base_delay.saturating_mul(1 << (attempt - 1).min(16));
            // Half fixed, half random, so parallel calls do not come back together.
            let jittered = backoff.mul_f64(0.5 + Rng::from_entropy().unit() * 0.5);
            let wait = retry_after.map_or(jittered, |asked| asked.max(jittered));
            tokio::time::sleep(wait.min(policy.max_delay)).await;
            attempt += 1;
        }
    }

    /// Checks the address and the key by asking for the list of models.
    pub(super) async fn check(
        &self,
        models: &str,
        key_header: &str,
    ) -> Result<KeyCheck, ProviderError> {
        let has_key = self.endpoint.api_key.is_some();
        if let Some(route) = self.key_route.filter(|_| has_key) {
            self.send(Method::GET, route, None).await?;
            return Ok(KeyCheck::Accepted);
        }
        let reply = self.send(Method::GET, models, None).await?;
        if !catalog::is_list(&reply) {
            return Err(ProviderError::BadReply {
                detail: "It was not a list of models. Check the base URL.".to_owned(),
            });
        }
        if !has_key {
            return Ok(KeyCheck::NoKey);
        }
        // Many servers show the list to anyone. Only a refusal without the key says that the
        // key was looked at.
        let mut headers = self.headers.clone();
        headers.remove(key_header);
        let nobody = Self {
            client: self.client.clone(),
            endpoint: self.endpoint.clone(),
            headers,
            quirks: Mutex::new(Quirks::default()),
            key_route: None,
        };
        Ok(match nobody.send(Method::GET, models, None).await {
            Err(ProviderError::Auth { .. } | ProviderError::Rejected { .. }) => KeyCheck::Accepted,
            _ => KeyCheck::NotChecked,
        })
    }

    async fn send_once(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, (ProviderError, Option<Duration>)> {
        let url = format!("{}{path}", self.endpoint.base_url);
        let mut request = self
            .client
            .request(method, url)
            .headers(self.headers.clone());
        if let Some(body) = body {
            request = request.json(body);
        }
        if let Some(gate) = &self.endpoint.gate {
            admitted(gate).await.map_err(|error| (error, None))?;
        }
        let mut response = request
            .send()
            .await
            .map_err(|e| (self.transport(&e), None))?;
        let status = response.status();
        let retry_after = retry_after(response.headers());
        if status.is_redirection() {
            let remote = self.quotable(&redirect_target(&response));
            return Err((ProviderError::Redirected { remote }, None));
        }
        let mut bytes: Vec<u8> = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| (self.transport(&e), None))?
        {
            if bytes.len() + chunk.len() > MAX_REPLY {
                let detail = "It was larger than 4 MB, so Current stopped reading.".to_owned();
                return Err((ProviderError::BadReply { detail }, None));
            }
            bytes.extend_from_slice(&chunk);
        }
        let parsed: Option<Value> = serde_json::from_slice(&bytes).ok();

        if !status.is_success() {
            let error = if status == StatusCode::FORBIDDEN && is_web_page(&bytes) {
                ProviderError::Blocked { status: 403 }
            } else {
                let remote = self.remote(parsed.as_ref(), &bytes);
                self.hinted(status_error(status, remote))
            };
            return Err((error, retry_after));
        }
        match parsed {
            Some(value) if reports_error(&value) => {
                let remote = self.remote(Some(&value), &bytes);
                let code = value
                    .pointer("/error/code")
                    .and_then(Value::as_u64)
                    .and_then(|code| u16::try_from(code).ok())
                    .and_then(|code| StatusCode::from_u16(code).ok())
                    .filter(|code| code.as_u16() >= 400);
                let error = match code {
                    Some(code) => status_error(code, remote),
                    // LM Studio answers 200 to a path it does not have.
                    None if remote.to_lowercase().contains("unexpected endpoint") => {
                        ProviderError::NotFound {
                            hint: String::new(),
                            remote,
                        }
                    }
                    None => ProviderError::Reported { remote },
                };
                Err((self.hinted(error), retry_after))
            }
            Some(mut value) => {
                self.hide_in_answer(&mut value);
                Ok(value)
            }
            None if is_stream(&bytes) => Err((
                ProviderError::BadReply {
                    detail: "It streams its replies piece by piece, although Current asks for whole ones. Turn streaming off in the server’s settings, or use another endpoint.".to_owned(),
                },
                None,
            )),
            None => {
                let hint = self.missing_version().unwrap_or_default();
                Err((
                    ProviderError::BadReply {
                        detail: format!("It was not JSON. Check that the base URL points to the API. {hint}")
                            .trim_end()
                            .to_owned(),
                    },
                    None,
                ))
            }
        }
    }

    /// Advice for the most common wrong base URL of an OpenAI-compatible server.
    fn missing_version(&self) -> Option<&'static str> {
        let url = reqwest::Url::parse(&self.endpoint.base_url).ok()?;
        let versioned = url.path_segments()?.any(|part| {
            part.strip_prefix('v')
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        });
        (self.endpoint.kind == ProviderKind::Openai && !versioned).then_some(
            "Most servers of this type need /v1 at the end of the base URL. Try adding it.",
        )
    }

    fn hinted(&self, error: ProviderError) -> ProviderError {
        match (error, self.missing_version()) {
            (ProviderError::NotFound { remote, .. }, Some(hint)) => ProviderError::NotFound {
                hint: format!(" {hint}"),
                remote,
            },
            (error, _) => error,
        }
    }

    fn transport(&self, error: &reqwest::Error) -> ProviderError {
        if error.is_timeout() && !error.is_connect() {
            return ProviderError::Timeout {
                secs: self.endpoint.timeout.as_secs(),
            };
        }
        // The deepest cause is the one that says something ("connection refused").
        let mut cause: &dyn std::error::Error = error;
        while let Some(next) = cause.source() {
            cause = next;
        }
        let cause = cause.to_string();
        // The full text names what the certificate says, which is for its owner to write.
        let (advice, detail) = if cause.contains("certificate") {
            let advice = "Its security certificate was not accepted. Check the base URL, or ask whoever runs the endpoint.";
            (advice, "certificate not accepted".to_owned())
        } else {
            let advice = "Check that it is running and that the base URL is right.";
            (advice, self.redact(&cause))
        };
        ProviderError::Unreachable { advice, detail }
    }

    /// The endpoint's own error text, without secrets.
    fn remote(&self, parsed: Option<&Value>, bytes: &[u8]) -> String {
        let from_json = parsed.and_then(|value| {
            let error = value.get("error").unwrap_or(value);
            let error = error.get(0).unwrap_or(error);
            let message = ["message", "detail", "msg", "error"]
                .iter()
                .find_map(|key| error.get(*key).and_then(Value::as_str))
                .or_else(|| error.as_str())?;
            // OpenRouter puts the upstream provider's message one level deeper.
            let raw = error
                .pointer("/metadata/raw")
                .and_then(Value::as_str)
                .map(|raw| format!(" {raw}"))
                .unwrap_or_default();
            Some(format!("{message}{raw}"))
        });
        let text = from_json.unwrap_or_else(|| {
            let body = String::from_utf8_lossy(bytes);
            // An HTML error page says nothing useful.
            if is_web_page(bytes) {
                String::new()
            } else {
                body.into_owned()
            }
        });
        self.quotable(&text)
    }

    /// Words of the endpoint on one line and without secrets. [`ProviderError::remote_text`]
    /// cuts them to the length of a quote.
    fn quotable(&self, text: &str) -> String {
        self.redact(&one_line(text))
    }

    /// Treats a refusal, which comes in a normal reply, like the text of an error.
    pub(super) fn cleaned(&self, error: ProviderError) -> ProviderError {
        match error {
            ProviderError::Refused { remote } => ProviderError::Refused {
                remote: self.quotable(&remote),
            },
            other => other,
        }
    }

    /// Hides every secret of this endpoint in a text of an error, also when it is written the
    /// way JSON or a URL writes it.
    fn redact(&self, text: &str) -> String {
        hide(
            text,
            &spellings(self.endpoint.headers.values(), &self.endpoint, 4),
        )
    }

    /// Hides the key and the secret headers in every text of an answer, which is stored and
    /// exported: some servers repeat what they were sent.
    fn hide_in_answer(&self, answer: &mut Value) {
        let headers = (self.endpoint.headers.iter())
            .filter(|(name, _)| is_secret_header(name))
            .map(|(_, value)| value);
        let secrets = spellings(headers, &self.endpoint, LEAST_IN_ANSWERS);
        if !secrets.is_empty() {
            hide_in(answer, &secrets);
        }
    }

    /// Sends a chat body, leaving out optional parameters the endpoint turns out to reject.
    pub(super) async fn send_adapting(
        &self,
        path: &str,
        max_tokens: u32,
        build: impl Fn(Quirks, u32) -> Value + Send + Sync,
    ) -> Result<Value, ProviderError> {
        let mut quirks = self.quirks();
        // Each pass switches off at least one thing, so this ends.
        loop {
            let limit = quirks
                .token_cap
                .map_or(max_tokens, |cap| cap.min(max_tokens));
            let body = build(quirks, limit);
            let error = match self.send(Method::POST, path, Some(&body)).await {
                Ok(value) => {
                    self.learn(quirks);
                    return Ok(value);
                }
                Err(error) => error,
            };
            let next = match &error {
                ProviderError::Rejected {
                    status: 400 | 413 | 422,
                    remote,
                } => adapt(quirks, &body, limit, remote),
                // Some local servers answer 500 to parameters they do not know.
                ProviderError::Server { remote, .. } if mentions_json_mode(remote) => {
                    adapt(quirks, &body, limit, remote)
                }
                _ => None,
            };
            match next {
                Some(next) => quirks = next,
                None => return Err(error),
            }
        }
    }
}

/// The key of an endpoint and some of its headers as they can turn up in a text, longest
/// first and at least so many bytes long.
fn spellings<'a>(
    headers: impl Iterator<Item = &'a Secret>,
    endpoint: &'a Endpoint,
    least: usize,
) -> Vec<&'a str> {
    let mut secrets: Vec<&str> = (endpoint.api_key.iter().chain(headers))
        // A header may hold `Bearer <key>`: hide the key on its own as well.
        .flat_map(|secret| {
            let whole = secret.expose().trim();
            [whole, whole.rsplit(' ').next().unwrap_or(whole)]
        })
        .filter(|secret| secret.len() >= least)
        .collect();
    // One secret can start another. The rest of the longer one must not stay.
    secrets.sort_unstable_by_key(|secret| std::cmp::Reverse(secret.len()));
    secrets.dedup();
    secrets
}

/// Replaces secrets in every text of a value, and leaves the names of its fields.
fn hide_in(value: &mut Value, secrets: &[&str]) {
    match value {
        Value::String(text) => *text = hide(text, secrets),
        Value::Array(items) => items.iter_mut().for_each(|item| hide_in(item, secrets)),
        Value::Object(fields) => fields.values_mut().for_each(|item| hide_in(item, secrets)),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fn hide(text: &str, secrets: &[&str]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        if let Some(length) = secrets.iter().find_map(|secret| spelled(rest, secret)) {
            out.push_str("[hidden]");
            rest = rest.get(length..).unwrap_or_default();
        } else {
            out.push(first);
            rest = rest.get(first.len_utf8()..).unwrap_or_default();
        }
    }
    out
}

/// Scheme, host and port of a redirect, or nothing when it names none. The rest of the
/// address can hold a secret.
fn redirect_target(response: &reqwest::Response) -> String {
    response
        .headers()
        .get(LOCATION)
        .and_then(|location| location.to_str().ok())
        .and_then(|location| response.url().join(location).ok())
        .filter(reqwest::Url::has_host)
        .map(|url| url.origin().ascii_serialization())
        .unwrap_or_default()
}

/// Length of `secret` at the start of `text`. Each character may be written as it is, with
/// a backslash or as `\u002b` like in JSON, or as `%2B` like in a URL.
fn spelled(text: &str, secret: &str) -> Option<usize> {
    let mut rest = text;
    for c in secret.chars() {
        rest = plain(rest, c)
            .or_else(|| in_json(rest, c))
            .or_else(|| in_url(rest, c))?;
    }
    Some(text.len() - rest.len())
}

fn plain(text: &str, c: char) -> Option<&str> {
    // In JSON, a backslash and a quote never stand alone.
    text.strip_prefix(c)
        .filter(|_| c != '\\' || !text.starts_with("\\\\"))
}

fn in_json(text: &str, c: char) -> Option<&str> {
    let rest = text.strip_prefix('\\')?;
    if matches!(c, '/' | '"' | '\\')
        && let Some(rest) = rest.strip_prefix(c)
    {
        return Some(rest);
    }
    let rest = rest.strip_prefix('u')?;
    let code = u32::from_str_radix(rest.get(..4)?, 16).ok()?;
    (code == u32::from(c)).then(|| rest.get(4..)).flatten()
}

fn in_url(text: &str, c: char) -> Option<&str> {
    if c == ' ' {
        return text.strip_prefix('+').or_else(|| text.strip_prefix("%20"));
    }
    let mut rest = text;
    for byte in c.encode_utf8(&mut [0; 4]).bytes() {
        let code = rest.strip_prefix('%')?.get(..2)?;
        if u8::from_str_radix(code, 16) != Ok(byte) {
            return None;
        }
        rest = rest.get(3..)?;
    }
    Some(rest)
}

fn is_web_page(bytes: &[u8]) -> bool {
    bytes.trim_ascii_start().starts_with(b"<")
}

/// Server-sent events, which some servers send even when asked not to.
fn is_stream(bytes: &[u8]) -> bool {
    let start = bytes.trim_ascii_start();
    [&b"data:"[..], b"event:", b": "]
        .iter()
        .any(|prefix| start.starts_with(prefix))
}

/// Whether a reply with a success status is an error message. An `error` that is false or
/// empty beside a real answer is not.
fn reports_error(reply: &Value) -> bool {
    let error = match reply.get("error") {
        None | Some(Value::Null | Value::Bool(false)) => false,
        Some(Value::String(text)) => !text.trim().is_empty(),
        Some(Value::Object(fields)) => !fields.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Number(number)) => number.as_f64() != Some(0.0),
        Some(Value::Bool(true)) => true,
    };
    let answered = ["choices", "content", "data", "models"].iter().any(|key| {
        reply
            .get(*key)
            .and_then(Value::as_array)
            .is_some_and(|items| !items.is_empty())
    });
    error && !answered
}

fn merge(a: Quirks, b: Quirks) -> Quirks {
    Quirks {
        no_json_mode: a.no_json_mode || b.no_json_mode,
        no_temperature: a.no_temperature || b.no_temperature,
        no_effort: a.no_effort || b.no_effort,
        completion_tokens_name: a.completion_tokens_name || b.completion_tokens_name,
        token_cap: match (a.token_cap, b.token_cap) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        },
    }
}

fn mentions_json_mode(detail: &str) -> bool {
    let detail = detail.to_lowercase();
    [
        "response_format",
        "response format",
        "json_object",
        "json mode",
        "json_schema",
    ]
    .iter()
    .any(|word| detail.contains(word))
}

/// Works out what to leave out next. `None` means there is nothing left to try.
fn adapt(quirks: Quirks, body: &Value, limit: u32, detail: &str) -> Option<Quirks> {
    let text = detail.to_lowercase();
    let sent = |key: &str| body.get(key).is_some();
    let mut next = quirks;
    if sent("max_tokens") && text.contains("max_completion_tokens") {
        next.completion_tokens_name = true;
    } else if sent("response_format") && mentions_json_mode(&text) {
        next.no_json_mode = true;
    } else if sent("temperature") && text.contains("temperature") {
        next.no_temperature = true;
    } else if sent("output_config") && (text.contains("output_config") || text.contains("effort")) {
        next.no_effort = true;
    } else if limit > 256
        && (text.contains("context") || text.contains("max_tokens") || text.contains("too large"))
    {
        next.token_cap = Some((limit / 2).max(256));
    } else if sent("response_format") {
        // The message does not say what is wrong, so drop the least necessary first.
        next.no_json_mode = true;
    } else if sent("output_config") {
        next.no_effort = true;
    } else if sent("temperature") {
        next.no_temperature = true;
    } else {
        return None;
    }
    Some(next)
}

fn status_error(status: StatusCode, remote: String) -> ProviderError {
    let code = status.as_u16();
    let lower = remote.to_lowercase();
    let no_credit = [
        "insufficient_quota",
        "exceeded your current quota",
        "credit balance",
    ]
    .iter()
    .any(|text| lower.contains(text));
    let not_found = |remote| ProviderError::NotFound {
        hint: String::new(),
        remote,
    };
    match code {
        401 | 403 => ProviderError::Auth {
            status: code,
            remote,
        },
        402 => ProviderError::Quota { remote },
        400 | 429 if no_credit => ProviderError::Quota { remote },
        404 => not_found(remote),
        400 if lower.contains("model") && lower.contains("not found") => not_found(remote),
        429 => ProviderError::RateLimited { remote },
        408 | 409 | 425 | 500.. => ProviderError::Server {
            status: code,
            remote,
        },
        _ => ProviderError::Rejected {
            status: code,
            remote,
        },
    }
}

fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let number = |name: &str| headers.get(name)?.to_str().ok()?.trim().parse::<f64>().ok();
    if let Some(millis) = number("retry-after-ms") {
        return Duration::try_from_secs_f64(millis / 1000.0).ok();
    }
    if let Some(secs) = number(RETRY_AFTER.as_str()) {
        return Duration::try_from_secs_f64(secs).ok();
    }
    let date = httpdate::parse_http_date(headers.get(RETRY_AFTER)?.to_str().ok()?).ok()?;
    date.duration_since(std::time::SystemTime::now()).ok()
}

/// Whether a URL points to this machine.
pub(crate) fn is_loopback(url: &reqwest::Url) -> bool {
    url.host_str().is_some_and(|host| {
        // A dot at the end only says that the name is complete.
        let name = host.strip_suffix('.').unwrap_or(host);
        name == "localhost"
            || name.ends_with(".localhost")
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                // `::ffff:127.0.0.1` is 127.0.0.1 written as an IPv6 address.
                .map(|ip| ip.to_canonical())
                .is_ok_and(|ip| ip.is_loopback() || ip.is_unspecified())
    })
}

pub(super) fn header_name(name: &str) -> Result<HeaderName, ProviderError> {
    // The name is not repeated: it can be a key that went into the wrong field.
    HeaderName::from_bytes(name.trim().as_bytes()).map_err(|_| {
        ProviderError::Setup(
            "The name of a header is not valid. Enter it again in the endpoint’s settings."
                .to_owned(),
        )
    })
}

/// A header value marked sensitive, so no layer logs it.
pub(super) fn secret_value(name: &str, value: &str) -> Result<HeaderValue, ProviderError> {
    let mut value = HeaderValue::from_str(value.trim()).map_err(|_| {
        ProviderError::Setup(format!(
            "The value for {name} has characters that cannot be sent. Paste it again."
        ))
    })?;
    value.set_sensitive(true);
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        sync::{
            Arc,
            atomic::{AtomicU32, Ordering},
        },
    };

    use reqwest::header::AUTHORIZATION;
    use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate, matchers::any};

    use crate::providers::{RetryPolicy, connect};

    /// Speaks just enough HTTP/2 to refuse every request, and counts them.
    fn refuse_streams(mut stream: TcpStream, requests: &AtomicU32) -> std::io::Result<()> {
        const HEADERS: u8 = 1;
        const RST_STREAM: u8 = 3;
        const SETTINGS: u8 = 4;
        const REFUSED_STREAM: u8 = 7;
        stream.read_exact(&mut [0; 24])?;
        stream.write_all(&[0, 0, 0, SETTINGS, 0, 0, 0, 0, 0])?;
        loop {
            let mut head = [0; 9];
            stream.read_exact(&mut head)?;
            let length = u32::from_be_bytes([0, head[0], head[1], head[2]]);
            std::io::copy(&mut (&stream).take(length.into()), &mut std::io::sink())?;
            if head[3] == HEADERS {
                requests.fetch_add(1, Ordering::SeqCst);
                let mut reset = [0, 0, 4, RST_STREAM, 0, 0, 0, 0, 0, 0, 0, 0, REFUSED_STREAM];
                reset[5..9].copy_from_slice(&head[5..]);
                stream.write_all(&reset)?;
            }
        }
    }

    /// The HTTP library sends a request again by itself when an HTTP/2 server refuses it,
    /// unless it is told not to. Nobody would count those.
    #[tokio::test]
    async fn nothing_is_sent_again_out_of_sight() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let url = reqwest::Url::parse(&url).unwrap();
        let requests = Arc::new(AtomicU32::new(0));
        let seen = Arc::clone(&requests);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                // Ends with an error when the client is gone.
                let _ = refuse_streams(stream, &seen);
            }
        });
        let client = connection(&url, Duration::from_secs(20))
            .http2_prior_knowledge()
            .build()
            .unwrap();
        let sent = client.post(url).json(&json!({"a": 1})).send().await;
        assert!(sent.is_err());
        assert_eq!(requests.load(Ordering::SeqCst), 1);
    }

    const GOOD: &str = "good-key";

    /// Lists its models to anyone if `open`, and answers a wrong key with 401 otherwise.
    struct Lister {
        open: bool,
        list: Value,
    }

    impl Respond for Lister {
        fn respond(&self, request: &Request) -> ResponseTemplate {
            let given = ["authorization", "x-api-key"]
                .iter()
                .find_map(|name| request.headers.get(*name)?.to_str().ok());
            let known = given.is_some_and(|key| key.trim_start_matches("Bearer ") == GOOD);
            let path = request.url.path();
            if path.ends_with("/models") && (self.open || known) {
                ResponseTemplate::new(200).set_body_json(&self.list)
            } else if path.ends_with("/key") && known {
                ResponseTemplate::new(200).set_body_json(json!({"data": {}}))
            } else {
                ResponseTemplate::new(401)
            }
        }
    }

    async fn lister(open: bool, list: Value) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(Lister { open, list })
            .mount(&server)
            .await;
        server
    }

    fn quick(kind: ProviderKind, base_url: String, key: Option<&str>) -> Endpoint {
        Endpoint {
            kind,
            base_url,
            api_key: key.map(Secret::new),
            headers: [("X-Team".to_owned(), Secret::new("cafe"))].into(),
            timeout: Duration::from_secs(20),
            retry: RetryPolicy {
                attempts: 1,
                ..RetryPolicy::default()
            },
            gate: None,
        }
    }

    #[tokio::test]
    async fn a_check_looks_at_the_key_and_asks_no_model() {
        for kind in [ProviderKind::Openai, ProviderKind::Anthropic] {
            for (open, key, expected) in [
                (false, Some(GOOD), Some(KeyCheck::Accepted)),
                (false, Some("wrong"), None),
                (false, None, None),
                (true, Some(GOOD), Some(KeyCheck::NotChecked)),
                (true, Some("wrong"), Some(KeyCheck::NotChecked)),
                (true, None, Some(KeyCheck::NoKey)),
            ] {
                let server = lister(open, json!({"data": []})).await;
                let found = connect(quick(kind, server.uri(), key))
                    .unwrap()
                    .check()
                    .await;
                match (expected, found) {
                    (Some(expected), Ok(found)) => assert_eq!(found, expected, "{open} {key:?}"),
                    (None, Err(ProviderError::Auth { .. })) => {}
                    (_, found) => panic!("{kind:?} {open} {key:?}: {found:?}"),
                }
                let requests = server.received_requests().await.unwrap();
                for request in requests {
                    assert_eq!(request.method.as_str(), "GET");
                    assert_eq!(request.headers["x-team"], "cafe");
                }
            }
        }
    }

    #[tokio::test]
    async fn an_answer_that_is_no_list_is_not_the_right_address() {
        let server = lister(true, json!({"status": "running"})).await;
        let client = connect(quick(ProviderKind::Openai, server.uri(), None)).unwrap();
        assert_eq!(
            client.check().await.unwrap_err().to_string(),
            "The endpoint sent a reply Current could not read. It was not a list of models. Check the base URL."
        );
    }

    /// OpenRouter lists its models to anyone, also with a wrong key.
    #[tokio::test]
    async fn an_open_list_with_a_route_for_the_key_is_asked_there() {
        let http = |url: &str, key: &str| {
            let endpoint = quick(ProviderKind::Openai, url.to_owned(), Some(key));
            let bearer = secret_value("the API key", &format!("Bearer {key}")).unwrap();
            Http::new(endpoint, [(AUTHORIZATION, bearer)].into_iter().collect()).unwrap()
        };
        assert_eq!(
            http("https://openrouter.ai/api/v1", GOOD).key_route,
            Some("/key")
        );
        assert_eq!(http("https://api.example.com/v1", GOOD).key_route, None);
        let server = lister(true, json!({"data": []})).await;
        for (key, accepted) in [(GOOD, true), ("wrong", false)] {
            let mut http = http(&server.uri(), key);
            http.key_route = Some("/key");
            match http.check("/models", AUTHORIZATION.as_str()).await {
                Ok(KeyCheck::Accepted) if accepted => {}
                Err(ProviderError::Auth { .. }) if !accepted => {}
                found => panic!("{key}: {found:?}"),
            }
        }
    }

    #[test]
    fn a_key_is_hidden_however_it_is_written() {
        let secret = "aB/c+d=9\"é";
        let json = serde_json::to_string(secret).unwrap();
        for written in [
            secret,
            json.trim_matches('"'),
            json.trim_start_matches('"').strip_suffix('"').unwrap(),
            "aB\\/c+d=9\\\"\\u00e9",
            "aB\\u002Fc\\u002bd\\u003d9\\u0022\\u00E9",
            "aB%2Fc%2Bd%3D9%22%C3%A9",
            "aB%2fc%2bd=9%22%c3%a9",
        ] {
            assert_eq!(spelled(written, secret), Some(written.len()), "{written}");
        }
        assert_eq!(spelled("Basic+x%20y z", "Basic x y"), Some(11));
        assert_eq!(spelled("a\\\\b", "a\\b"), Some(4));
        assert_eq!(spelled("a\\b", "a\\b"), Some(3));
        for other in [
            "aB/c+d",
            "aB%2Gc",
            "aB\\u00",
            "ab/c+d=9\"é",
            "",
            "aB%",
            "aB%é",
        ] {
            assert_eq!(spelled(other, secret), None, "{other}");
        }
    }

    #[test]
    fn retry_after_reads_seconds_millis_and_dates() {
        let with = |name: &'static str, value: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(name, HeaderValue::from_str(value).unwrap());
            retry_after(&headers)
        };
        assert_eq!(with("retry-after", "2"), Some(Duration::from_secs(2)));
        assert_eq!(
            with("retry-after-ms", "250"),
            Some(Duration::from_millis(250))
        );
        assert_eq!(with("retry-after", "-1"), None);
        assert_eq!(with("retry-after", "soon"), None);
        let soon = std::time::SystemTime::now() + Duration::from_secs(30);
        let wait = with("retry-after", &httpdate::fmt_http_date(soon)).unwrap();
        assert!(wait.as_secs() >= 27 && wait.as_secs() <= 30);
    }

    #[test]
    fn adapt_drops_what_the_message_names() {
        let body = json!({"response_format": {}, "temperature": 1, "max_tokens": 2000});
        let step = |detail: &str| adapt(Quirks::default(), &body, 2000, detail).unwrap();
        assert!(step("'response_format.type' must be 'json_schema'").no_json_mode);
        assert!(step("Unsupported value: 'temperature'").no_temperature);
        assert!(step("Use 'max_completion_tokens' instead").completion_tokens_name);
        assert_eq!(step("maximum context length is 4096").token_cap, Some(1000));
        assert!(step("Bad request").no_json_mode);
        assert_eq!(
            adapt(Quirks::default(), &json!({}), 100, "Bad request"),
            None
        );
    }

    #[test]
    fn statuses_map_to_useful_errors() {
        let map = |code, detail: &str| {
            status_error(StatusCode::from_u16(code).unwrap(), detail.to_owned())
        };
        assert!(map(401, "").is_fatal());
        assert!(map(404, "").is_fatal());
        assert!(map(429, "You exceeded your current quota").is_fatal());
        assert!(matches!(
            map(429, "slow down"),
            ProviderError::RateLimited { .. }
        ));
        assert!(matches!(
            map(529, "overloaded"),
            ProviderError::Server { .. }
        ));
        assert!(!map(400, "bad").is_fatal());
    }

    #[test]
    fn every_way_to_write_this_machine_is_local() {
        let local = |url: &str| is_loopback(&reqwest::Url::parse(url).unwrap());
        for host in [
            "localhost",
            "localhost.",
            "LOCALHOST",
            "models.localhost",
            "127.0.0.1",
            "127.8.9.1",
            "0.0.0.0",
            "[::1]",
            "[::]",
            "[::ffff:127.0.0.1]",
        ] {
            assert!(local(&format!("http://{host}:1/v1")), "{host}");
        }
        for host in [
            "192.168.0.2",
            "[::ffff:192.0.2.1]",
            "localhost.example.com",
            "notlocalhost",
            "10.0.0.1",
        ] {
            assert!(!local(&format!("http://{host}/v1")), "{host}");
        }
    }
}
