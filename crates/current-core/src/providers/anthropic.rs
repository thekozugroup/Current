//! Anthropic Messages API.

use futures_util::future::BoxFuture;
use reqwest::{
    Method,
    header::{HeaderMap, HeaderValue},
};
use serde_json::{Value, json};

use super::{
    ChatReply, ChatRequest, Endpoint, KeyCheck, ModelClient, ProviderError, catalog, http,
    http::Http,
};

const MODELS: &str = "/v1/models?limit=1000";

const KEY: &str = "x-api-key";

/// Client for `POST /v1/messages`.
pub(crate) struct AnthropicClient(Http);

impl AnthropicClient {
    /// Prepares a client. Does not contact the endpoint.
    pub fn new(endpoint: Endpoint) -> Result<Self, ProviderError> {
        let mut headers = HeaderMap::new();
        headers.insert("anthropic-version", HeaderValue::from_static("2023-06-01"));
        if let Some(key) = &endpoint.api_key {
            headers.insert(KEY, http::secret_value("the API key", key.expose())?);
        }
        Http::new(endpoint, headers).map(Self)
    }
}

impl ModelClient for AnthropicClient {
    fn chat<'a>(
        &'a self,
        request: &'a ChatRequest,
    ) -> BoxFuture<'a, Result<ChatReply, ProviderError>> {
        Box::pin(async move {
            let messages: Vec<Value> = request
                .turns
                .iter()
                .map(|(role, text)| json!({"role": role.as_str(), "content": text}))
                .collect();
            let reply = self
                .0
                .send_adapting("/v1/messages", request.max_tokens, |quirks, limit| {
                    let mut body = json!({
                        "model": request.model,
                        "system": request.system,
                        "messages": messages,
                        "max_tokens": limit,
                    });
                    // Current models reject a temperature and think by default. Older
                    // ones are the other way round. The first reply shows which it is.
                    if !quirks.no_temperature {
                        // This API's range ends at 1.
                        body["temperature"] = json!(request.temperature.min(1.0));
                    }
                    if !quirks.no_effort {
                        body["output_config"] = json!({"effort": "low"});
                    }
                    body
                })
                .await?;
            parse_reply(&reply).map_err(|error| self.0.cleaned(error))
        })
    }

    fn models(&self) -> BoxFuture<'_, Result<Vec<String>, ProviderError>> {
        Box::pin(async move {
            let reply = self.0.send(Method::GET, MODELS, None).await?;
            Ok(catalog::for_conversation(&reply))
        })
    }

    fn check(&self) -> BoxFuture<'_, Result<KeyCheck, ProviderError>> {
        Box::pin(self.0.check(MODELS, KEY))
    }
}

fn parse_reply(reply: &Value) -> Result<ChatReply, ProviderError> {
    let stop = reply["stop_reason"].as_str().unwrap_or_default();
    if stop == "refusal" {
        let detail = reply["stop_details"]["explanation"]
            .as_str()
            .unwrap_or_default();
        return Err(ProviderError::Refused {
            remote: detail.to_owned(),
        });
    }
    let Some(blocks) = reply["content"].as_array() else {
        return Err(ProviderError::BadReply {
            detail: "It had no content in it.".to_owned(),
        });
    };
    let text = blocks
        .iter()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect();
    let count = |key: &str| reply["usage"][key].as_u64().unwrap_or(0);
    Ok(ChatReply {
        text,
        truncated: stop == "max_tokens",
        prompt_tokens: count("input_tokens")
            + count("cache_read_input_tokens")
            + count("cache_creation_input_tokens"),
        completion_tokens: count("output_tokens"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_text_and_skips_thinking() {
        let reply = parse_reply(&json!({
            "content": [{"type": "thinking", "thinking": "hmm"}, {"type": "text", "text": "{}"}],
            "stop_reason": "end_turn",
            "usage": {"input_tokens": 3, "output_tokens": 4}
        }))
        .unwrap();
        assert_eq!(reply.text, "{}");
        assert_eq!((reply.prompt_tokens, reply.completion_tokens), (3, 4));
    }

    #[test]
    fn refusals_are_errors() {
        let reply = json!({"content": [], "stop_reason": "refusal", "stop_details": null});
        assert!(matches!(
            parse_reply(&reply),
            Err(ProviderError::Refused { .. })
        ));
    }
}
