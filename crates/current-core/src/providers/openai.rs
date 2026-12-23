//! OpenAI-compatible chat completions.

use futures_util::future::BoxFuture;
use reqwest::{
    Method,
    header::{AUTHORIZATION, HeaderMap},
};
use serde_json::{Value, json};

use super::{ChatReply, ChatRequest, Endpoint, ModelClient, ProviderError, http, http::Http};

/// Client for any endpoint with `/chat/completions` and, ideally, `/models`.
pub(crate) struct OpenAiClient(Http);

impl OpenAiClient {
    /// Prepares a client. Does not contact the endpoint.
    pub fn new(endpoint: Endpoint) -> Result<Self, ProviderError> {
        let mut headers = HeaderMap::new();
        if let Some(key) = &endpoint.api_key {
            let bearer = format!("Bearer {}", key.expose().trim());
            headers.insert(AUTHORIZATION, http::secret_value("the API key", &bearer)?);
        }
        Http::new(endpoint, headers).map(Self)
    }
}

impl ModelClient for OpenAiClient {
    fn chat<'a>(
        &'a self,
        request: &'a ChatRequest,
    ) -> BoxFuture<'a, Result<ChatReply, ProviderError>> {
        Box::pin(async move {
            let mut messages = vec![json!({"role": "system", "content": request.system})];
            messages.extend(
                request
                    .turns
                    .iter()
                    .map(|(role, text)| json!({"role": role.as_str(), "content": text})),
            );
            let reply = self
                .0
                .send_adapting("/chat/completions", request.max_tokens, |quirks, limit| {
                    let mut body = json!({
                        "model": request.model,
                        "messages": messages,
                        "stream": false,
                    });
                    let limit_name = if quirks.completion_tokens_name {
                        "max_completion_tokens"
                    } else {
                        "max_tokens"
                    };
                    body[limit_name] = json!(limit);
                    if !quirks.no_temperature {
                        body["temperature"] = json!(request.temperature);
                    }
                    if request.json && !quirks.no_json_mode {
                        body["response_format"] = json!({"type": "json_object"});
                    }
                    body
                })
                .await?;
            parse_reply(&reply).map_err(|error| self.0.cleaned(error))
        })
    }

    fn models(&self) -> BoxFuture<'_, Result<Vec<String>, ProviderError>> {
        Box::pin(async move { Ok(model_ids(&self.0.send(Method::GET, "/models", None).await?)) })
    }
}

/// Reads ids from `{data: [...]}`, `{models: [...]}` or a bare array.
pub(super) fn model_ids(reply: &Value) -> Vec<String> {
    let list = reply
        .get("data")
        .or_else(|| reply.get("models"))
        .unwrap_or(reply);
    let mut ids: Vec<String> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            item.as_str().or_else(|| {
                ["id", "name", "model"]
                    .iter()
                    .find_map(|key| item[*key].as_str())
            })
        })
        .map(str::to_owned)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

fn parse_reply(reply: &Value) -> Result<ChatReply, ProviderError> {
    let choice = &reply["choices"][0];
    let message = &choice["message"];
    if let Some(refusal) = message["refusal"].as_str().filter(|text| !text.is_empty()) {
        return Err(ProviderError::Refused {
            remote: refusal.to_owned(),
        });
    }
    if message.is_null() && choice["text"].is_null() {
        return Err(ProviderError::BadReply {
            detail: "It had no message in it.".to_owned(),
        });
    }
    // Some servers put the whole answer in a reasoning field when a chat template is off.
    let text = [
        &message["content"],
        &choice["text"],
        &message["reasoning_content"],
        &message["reasoning"],
    ]
    .into_iter()
    .map(content_text)
    .find(|text| !text.trim().is_empty())
    .unwrap_or_default();
    let count = |key: &str| reply["usage"][key].as_u64().unwrap_or(0);
    Ok(ChatReply {
        text,
        truncated: choice["finish_reason"] == "length",
        prompt_tokens: count("prompt_tokens"),
        completion_tokens: count("completion_tokens"),
    })
}

/// Text of a content field: a string, or an array of parts of which only text counts.
fn content_text(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| {
                !matches!(
                    part["type"].as_str(),
                    Some("thinking" | "reasoning" | "redacted_thinking")
                )
            })
            .filter_map(|part| {
                part.as_str()
                    .or_else(|| part["text"].as_str())
                    .or_else(|| part["text"]["value"].as_str())
            })
            .collect(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_content_shape() {
        let text = |message: Value| {
            parse_reply(&json!({"choices": [{"message": message}]}))
                .unwrap()
                .text
        };
        assert_eq!(text(json!({"content": "plain"})), "plain");
        assert_eq!(
            text(json!({"content": [
                {"type": "thinking", "text": "hmm"},
                {"type": "text", "text": "a"},
                {"type": "output_text", "text": {"value": "b"}}
            ]})),
            "ab"
        );
        assert_eq!(
            text(json!({"content": null, "reasoning_content": "r"})),
            "r"
        );
        assert_eq!(text(json!({"content": "", "reasoning": "r"})), "r");
    }

    #[test]
    fn missing_message_and_refusal_are_errors() {
        assert!(matches!(
            parse_reply(&json!({"choices": []})),
            Err(ProviderError::BadReply { .. })
        ));
        assert!(matches!(
            parse_reply(&json!({"choices": [{"message": {"refusal": "No."}}]})),
            Err(ProviderError::Refused { .. })
        ));
    }

    #[test]
    fn model_lists_come_in_three_shapes() {
        assert_eq!(
            model_ids(&json!({"data": [{"id": "b"}, {"id": "a"}]})),
            ["a", "b"]
        );
        assert_eq!(model_ids(&json!({"models": [{"name": "x"}]})), ["x"]);
        assert_eq!(model_ids(&json!(["y"])), ["y"]);
        assert!(model_ids(&json!({"object": "list"})).is_empty());
    }
}
