//! What an endpoint says about its models: which of them hold a conversation, and which are
//! the newest.
//!
//! Endpoints describe their models in different ways. The date is in `created` (seconds) for
//! OpenAI, OpenRouter, Groq, Mistral, Together AI and vLLM, and in `created_at` (RFC 3339)
//! for Anthropic. For Ollama, `created` is when the model was last changed on that machine.
//! DeepSeek documents no date, and neither Google Gemini nor LM Studio documents one.

use std::{cmp::Reverse, collections::HashSet};

use serde_json::Value;

/// Words that name another job than conversation: a model has one if a part of its name
/// starts with it. The parts of `text-embedding-3-large` are `text`, `embedding`, `3`, `large`.
const STARTS: [&str; 12] = [
    // Embedding and ranking.
    "embed",
    "minilm",
    "rerank",
    // Speech.
    "transcri",
    "whisper",
    // Images and video.
    "diffusion",
    "imagen",
    // Moderation.
    "guard",
    "moderation",
    "safeguard",
    "shieldgemma",
    // Models that only continue a text.
    "davinci",
];

/// The same for words that are too short or too common to stand for longer ones.
const PARTS: [&str; 18] = [
    "bge", "gte", "asr", "audio", "live", "orpheus", "realtime", "speech", "stt", "tts", "voice",
    "dall", "flux", "image", "sora", "veo", "video", "babbage",
];

/// Values of a model's `type` that rule out a conversation. Together AI and LM Studio use them.
const OTHER_TYPES: [&str; 9] = [
    "audio",
    "embedding",
    "embeddings",
    "image",
    "moderation",
    "rerank",
    "transcribe",
    "transcription",
    "video",
];

/// Whether a reply is a list of models at all, also an empty one.
pub(super) fn is_list(reply: &Value) -> bool {
    reply.is_array() || reply.get("data").is_some() || reply.get("models").is_some()
}

/// The models of a reply that can hold a conversation: the newest first, then those without
/// a date by name. Reads `{data: [...]}`, `{models: [...]}` and a bare array.
pub(super) fn for_conversation(reply: &Value) -> Vec<String> {
    let list = reply
        .get("data")
        .or_else(|| reply.get("models"))
        .unwrap_or(reply);
    let mut models: Vec<(Option<i64>, &str)> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|model| Some((model, id(model)?)))
        .filter(|(model, id)| holds_conversation(model, id))
        .map(|(model, id)| (date(model), id))
        .collect();
    // `None` is the smallest, so models without a date come last.
    models.sort_unstable_by_key(|&(date, id)| (Reverse(date), id));
    let mut seen = HashSet::new();
    models
        .into_iter()
        .filter(|(_, id)| seen.insert(*id))
        .map(|(_, id)| id.to_owned())
        .collect()
}

fn id(model: &Value) -> Option<&str> {
    model.as_str().or_else(|| {
        ["id", "name", "model"]
            .iter()
            .find_map(|key| model[*key].as_str())
    })
}

/// When a model came out, in seconds. Some endpoints write 0 for "not known".
fn date(model: &Value) -> Option<i64> {
    let seconds = model["created"].as_i64().or_else(|| {
        let written: jiff::Timestamp = model["created_at"].as_str()?.parse().ok()?;
        Some(written.as_second())
    })?;
    (seconds > 0).then_some(seconds)
}

/// What the endpoint states about a model counts before what its name suggests.
fn holds_conversation(model: &Value, id: &str) -> bool {
    if let Some(chat) = model["capabilities"]["completion_chat"].as_bool() {
        return chat;
    }
    match model["type"].as_str() {
        Some("chat") => return true,
        Some(other) if OTHER_TYPES.contains(&other) => return false,
        _ => {}
    }
    let writes_text = [&model["architecture"], model]
        .into_iter()
        .find_map(|place| place["output_modalities"].as_array())
        .is_none_or(|kinds| kinds.iter().any(|kind| kind == "text"));
    writes_text && !named_for_another_job(id)
}

fn named_for_another_job(id: &str) -> bool {
    let id = id.to_lowercase();
    let name = id.rsplit('/').next().unwrap_or(&id);
    // A variant follows a colon. In a model somebody trained, the name follows it:
    // `ft:<name>:<organization>`.
    let name = name.strip_prefix("ft:").unwrap_or(name);
    let name = name.split(':').next().unwrap_or(name);
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| PARTS.contains(&part) || STARTS.iter().any(|start| part.starts_with(start)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn model_lists_come_in_three_shapes() {
        let list = json!({"data": [{"id": "b"}, {"id": "a"}, {"id": "b"}]});
        assert_eq!(for_conversation(&list), ["a", "b"]);
        let list = json!({"models": [{"name": "x"}]});
        assert_eq!(for_conversation(&list), ["x"]);
        assert_eq!(for_conversation(&json!(["y"])), ["y"]);
        assert!(for_conversation(&json!({"object": "list"})).is_empty());
        // Ollama without a model answers with null.
        for list in [json!({"data": null}), json!({"models": []}), json!([])] {
            assert!(is_list(&list), "{list}");
        }
        assert!(!is_list(&json!({"status": "running"})));
    }

    #[test]
    fn the_newest_model_comes_first() {
        let seconds = json!({"data": [
            {"id": "a-old", "created": 1_600_000_000},
            {"id": "b-unknown", "created": 0},
            {"id": "a-undated"},
            {"id": "z-new", "created": 1_790_000_000},
            {"id": "y-new", "created": 1_790_000_000}
        ]});
        assert_eq!(
            for_conversation(&seconds),
            ["y-new", "z-new", "a-old", "a-undated", "b-unknown"]
        );
        let written = json!({"data": [
            {"id": "a", "created_at": "1970-01-01T00:00:00Z"},
            {"id": "b", "created_at": "2025-02-19T00:00:00Z"},
            {"id": "c", "created_at": "2026-09-21T00:00:00Z"}
        ]});
        assert_eq!(for_conversation(&written), ["c", "b", "a"]);
    }

    #[test]
    fn names_for_another_job_are_left_out() {
        for id in [
            "text-embedding-3-large",
            "nomic-embed-text:latest",
            "bge-m3",
            "all-minilm",
            "qwen3-reranker-8b",
            "whisper-large-v3-turbo",
            "gpt-4o-mini-transcribe",
            "gpt-4o-mini-tts",
            "tts-1",
            "gpt-4o-realtime-preview",
            "gpt-live-1.2",
            "canopylabs/orpheus-v1-english",
            "gpt-image-1",
            "dall-e-3",
            "models/imagen-4.0-generate-001",
            "black-forest-labs/FLUX.1-schnell",
            "stable-diffusion-3.5",
            "sora-2",
            "models/veo-3.0",
            "omni-moderation-latest",
            "meta-llama/Llama-Guard-4-12B",
            "openai/gpt-oss-safeguard-20b",
            "babbage-002",
            "davinci-002",
        ] {
            let list = json!({"data": [{"id": id, "created": 1_790_000_000}]});
            assert!(for_conversation(&list).is_empty(), "{id}");
        }
    }

    #[test]
    fn models_for_conversation_stay() {
        for id in [
            "gpt-5.5-pro",
            "o3-mini",
            "chat-latest",
            "claude-opus-5-6",
            "models/gemini-2.5-flash",
            "llama3.2-vision:11b",
            "qwen/qwen3-vl-30b-a3b-instruct",
            "mistralai/codestral-2508",
            "gemma3:4b",
            "accounts/image-lab/models/llama-v3p1-8b-instruct",
            "ft:gpt-4o-mini:voice-lab:support:abc",
            "llama3:audio",
            "olive-7b",
            "liveliness-7b",
        ] {
            assert_eq!(for_conversation(&json!([{"id": id}])), [id]);
        }
    }

    #[test]
    fn what_the_endpoint_states_counts_before_the_name() {
        let list = json!([
            {"id": "a", "capabilities": {"completion_chat": false}},
            {"id": "b-audio", "capabilities": {"completion_chat": true}},
            {"id": "c", "type": "embedding"},
            {"id": "d-guard", "type": "chat"},
            {"id": "e", "architecture": {"output_modalities": ["transcription"]}},
            {"id": "f", "architecture": {"output_modalities": ["image", "text"]}},
            {"id": "g", "output_modalities": ["speech"]},
            {"id": "h", "type": "model"}
        ]);
        assert_eq!(for_conversation(&list), ["b-audio", "d-guard", "f", "h"]);
    }
}
