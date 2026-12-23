//! Ready-made settings for common endpoints.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::ProviderKind;

/// Starting values for the provider form.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProviderPreset {
    /// Stable id, for example `ollama`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Wire protocol.
    pub kind: ProviderKind,
    /// Base URL. Empty for the custom preset.
    pub base_url: String,
    /// Whether the endpoint runs on this machine.
    pub local: bool,
    /// Whether the endpoint refuses requests without a key.
    pub needs_key: bool,
    /// Environment variable people usually keep this key in.
    pub api_key_env: Option<String>,
    /// Page where a key is created or the server is downloaded.
    pub url: Option<String>,
}

/// Every preset, in the order to show them.
///
/// There are no model names here on purpose: they go out of date, and `providers/models`
/// lists the current ones.
pub fn presets() -> Vec<ProviderPreset> {
    use ProviderKind::{Anthropic, Openai};
    [
        (
            "openai",
            "OpenAI",
            Openai,
            "https://api.openai.com/v1",
            "OPENAI_API_KEY",
            "https://platform.openai.com/api-keys",
        ),
        (
            "anthropic",
            "Anthropic",
            Anthropic,
            "https://api.anthropic.com",
            "ANTHROPIC_API_KEY",
            "https://platform.claude.com/settings/keys",
        ),
        (
            "openrouter",
            "OpenRouter",
            Openai,
            "https://openrouter.ai/api/v1",
            "OPENROUTER_API_KEY",
            "https://openrouter.ai/keys",
        ),
        (
            "ollama",
            "Ollama",
            Openai,
            "http://localhost:11434/v1",
            "",
            "https://ollama.com/download",
        ),
        (
            "lmstudio",
            "LM Studio",
            Openai,
            "http://localhost:1234/v1",
            "",
            "https://lmstudio.ai",
        ),
        (
            "groq",
            "Groq",
            Openai,
            "https://api.groq.com/openai/v1",
            "GROQ_API_KEY",
            "https://console.groq.com/keys",
        ),
        (
            "together",
            "Together AI",
            Openai,
            "https://api.together.ai/v1",
            "TOGETHER_API_KEY",
            "https://api.together.ai/settings/api-keys",
        ),
        (
            "mistral",
            "Mistral",
            Openai,
            "https://api.mistral.ai/v1",
            "MISTRAL_API_KEY",
            "https://console.mistral.ai/api-keys",
        ),
        (
            "deepseek",
            "DeepSeek",
            Openai,
            "https://api.deepseek.com",
            "DEEPSEEK_API_KEY",
            "https://platform.deepseek.com/api_keys",
        ),
        (
            "gemini",
            "Google Gemini",
            Openai,
            "https://generativelanguage.googleapis.com/v1beta/openai",
            "GEMINI_API_KEY",
            "https://aistudio.google.com/apikey",
        ),
        ("custom", "Custom endpoint", Openai, "", "", ""),
    ]
    .into_iter()
    .map(|(id, name, kind, base_url, env, url)| {
        let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        ProviderPreset {
            id: id.to_owned(),
            name: name.to_owned(),
            kind,
            base_url: base_url.to_owned(),
            local: base_url.starts_with("http://localhost"),
            needs_key: !env.is_empty(),
            api_key_env: some(env),
            url: some(url),
        }
    })
    .collect()
}
