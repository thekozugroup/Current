//! Tool arguments. Doc comments become the descriptions a model reads.

use std::collections::BTreeMap;

use current_core::{OutcomeKind, ProviderKind};
use rmcp::model::JsonObject;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::error::ToolError;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NoArgs {}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateSpace {
    /// Name of the new space, up to 80 characters. Must not be in use.
    pub name: String,
    /// Notes about what belongs in this space.
    pub description: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    /// Any endpoint with an OpenAI-compatible `/chat/completions` route.
    Openai,
    /// The Anthropic Messages API.
    Anthropic,
}

impl From<Kind> for ProviderKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Openai => Self::Openai,
            Kind::Anthropic => Self::Anthropic,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AddProvider {
    /// A name to refer to the provider by, for example `Local Ollama`.
    pub name: String,
    /// Which protocol the endpoint speaks. Use `openai` for OpenAI, OpenRouter, Ollama,
    /// LM Studio, vLLM, Groq and other compatible servers.
    pub kind: Kind,
    /// Base URL without the route, for example `http://localhost:11434/v1`.
    pub base_url: String,
    /// Model used when a simulation does not name one.
    pub default_model: String,
    /// NAME of an environment variable of this server that holds the API key, for
    /// example `OPENAI_API_KEY`. Never pass the key itself. Leave out for local
    /// endpoints that need no key.
    pub api_key_env: Option<String>,
    /// Extra request headers that are not secrets. Credential headers are refused.
    pub headers: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ListSimulations {
    /// Only this space, by id or exact name. All spaces when left out.
    pub space: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Factor {
    /// What varies, for example `Price`.
    pub name: String,
    /// Its value in this run, for example `$49 a month, up from $39`.
    pub value: String,
    /// Optional detail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Segment {
    /// Name of the group, for example `Long-time customers`.
    pub name: String,
    /// Who these people are.
    #[serde(default)]
    pub description: String,
    /// Percentage of the population. Shares are scaled to add up to 100.
    pub share: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Population {
    /// Number of simulated people, 4 to 200. Defaults to 24.
    pub size: Option<u32>,
    /// Groups. Leave out for one general, varied population.
    #[serde(default)]
    pub segments: Vec<Segment>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum AnswerKind {
    /// One of the listed options.
    Choice,
    /// A number in a range.
    Scale,
    /// Short free text.
    Open,
}

impl From<AnswerKind> for OutcomeKind {
    fn from(kind: AnswerKind) -> Self {
        match kind {
            AnswerKind::Choice => Self::Choice,
            AnswerKind::Scale => Self::Scale,
            AnswerKind::Open => Self::Open,
        }
    }
}

impl From<OutcomeKind> for AnswerKind {
    fn from(kind: OutcomeKind) -> Self {
        match kind {
            OutcomeKind::Choice => Self::Choice,
            OutcomeKind::Scale => Self::Scale,
            OutcomeKind::Open => Self::Open,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Outcome {
    /// `choice` picks one option, `scale` gives a number, `open` gives short text.
    pub kind: AnswerKind,
    /// The question put to each simulated person, for example `What will you do?`.
    pub prompt: String,
    /// 2 to 10 options, for `choice` only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// Lowest value of a `scale`. Defaults to 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale_min: Option<f64>,
    /// Highest value of a `scale`. Defaults to 10.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale_max: Option<f64>,
    /// What the lowest value means.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_label: Option<String>,
    /// What the highest value means.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Event {
    /// Round in which it happens, counted from 1.
    pub round: u32,
    /// The news everyone hears, for example `A competitor announces a free tier`.
    pub content: String,
}

/// Arguments of `create_simulation`. `simulate` takes the same and a timeout.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewSimulation {
    /// Space (project) to put it in, by id or exact name. An unknown name creates the space.
    pub space: String,
    /// Name of the simulation, up to 120 characters.
    pub name: String,
    /// What you want to learn, for example `Would customers accept the new price?`.
    pub question: String,
    /// Background the simulated people should know: an announcement, a policy, notes.
    pub context: Option<String>,
    /// The variables of the scenario, held true for everyone. Change one between runs
    /// to see its effect.
    #[serde(default)]
    pub factors: Vec<Factor>,
    /// Who takes part.
    #[serde(default)]
    pub population: Population,
    /// What to measure, besides support, sentiment and themes, which are always measured.
    #[serde(default)]
    pub outcomes: Vec<Outcome>,
    /// News that arrives during the discussion.
    #[serde(default)]
    pub events: Vec<Event>,
    /// Discussion rounds, 0 to 20. Defaults to 6. With 0 people answer once and never talk.
    pub rounds: Option<u32>,
    /// Model endpoint, by id or exact name. May be left out when only one is set up.
    pub provider: Option<String>,
    /// Model to use. Defaults to the provider's default model.
    pub model: Option<String>,
    /// Statement that support is measured against. Written by the model from the
    /// question when left out.
    pub proposition: Option<String>,
    /// Sampling temperature, 0 to 2. Defaults to 0.8.
    pub temperature: Option<f64>,
    /// Requests in flight at once, 1 to 32. Defaults to 4.
    pub concurrency: Option<u32>,
    /// Share of people active in each round, 0.1 to 1. Defaults to 0.6.
    pub active_share: Option<f64>,
    /// Ask the first question twice to measure answer noise. Defaults to true.
    pub stability_check: Option<bool>,
    /// Makes personas and scheduling repeatable.
    pub seed: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Changes {
    /// New values by factor name. A name the simulation has is updated, a new name is added.
    #[serde(default)]
    pub factors: Vec<Factor>,
    /// Names of factors to take out.
    #[serde(default)]
    pub remove_factors: Vec<String>,
    /// The complete new list of events. Replaces the old list. `[]` removes all events.
    pub events: Option<Vec<Event>>,
    /// Discussion rounds, 0 to 20.
    pub rounds: Option<u32>,
    /// Number of simulated people, 4 to 200.
    pub population_size: Option<u32>,
    /// Provider, by id or exact name.
    pub provider: Option<String>,
    /// Model. When the provider changes and this is left out, its default model is used.
    pub model: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Duplicate {
    /// Simulation to copy.
    pub id: String,
    /// Name of the copy. Defaults to the original name with "copy".
    pub name: Option<String>,
    /// What to change in the copy.
    pub changes: Option<Changes>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ById {
    /// Simulation id.
    pub id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Run {
    /// Simulation id.
    pub id: String,
    /// Wait for the run to finish and return its results. Defaults to true.
    pub wait: Option<bool>,
    /// Longest to wait, in seconds. Defaults to 300, at most 3600.
    pub timeout_seconds: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Get {
    /// Simulation id.
    pub id: String,
    /// Block up to this many seconds while the simulation is running. Defaults to 0,
    /// at most 3600.
    pub wait_seconds: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Detail {
    /// The key numbers, themes, segments, warnings and the written report.
    #[default]
    Summary,
    /// Also every metric, including opinion per round, flows, voices and engagement.
    Full,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct GetResults {
    /// Simulation id.
    pub id: String,
    /// `summary` (default) or `full`.
    #[serde(default)]
    pub detail: Detail,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Transcript {
    /// Simulation id.
    pub id: String,
    /// Only this round. 0 is the first reactions.
    pub round: Option<u32>,
    /// Only posts by this person, by agent id or exact name.
    pub agent: Option<String>,
    /// Only this theme, by theme id or title, or `other` for posts without one.
    pub theme: Option<String>,
    /// Posts to return, 1 to 200. Defaults to 50.
    pub limit: Option<u32>,
    /// Posts to skip.
    pub offset: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Compare {
    /// First simulation id, usually the original.
    pub a: String,
    /// Second simulation id, usually the variation. Differences are `b` minus `a`.
    pub b: String,
}

/// Reads a tool's arguments. Missing and unknown top-level names are reported all at
/// once; a value of the wrong type is reported with its path.
pub(crate) fn parse<T: DeserializeOwned + JsonSchema>(
    arguments: Option<JsonObject>,
) -> Result<T, ToolError> {
    let arguments = arguments.unwrap_or_default();
    let schema = crate::schema::input::<T>();
    let mut problems = Vec::new();
    let known = schema.get("properties").and_then(Value::as_object);
    for name in schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if arguments.get(name).is_none_or(Value::is_null) {
            problems.push((name.to_owned(), "This argument is required.".to_owned()));
        }
    }
    for name in arguments.keys() {
        if known.is_none_or(|known| !known.contains_key(name)) {
            let message = if name.eq_ignore_ascii_case("api_key") {
                "API keys are never accepted through MCP. Put the key in an environment variable of this server and pass its name as api_key_env."
            } else {
                "This tool has no argument with this name."
            };
            problems.push((name.clone(), message.to_owned()));
        }
    }
    if !problems.is_empty() {
        return Err(ToolError::fields(problems));
    }
    serde_path_to_error::deserialize(Value::Object(arguments)).map_err(|error| {
        let path = error.path().to_string();
        let path = if path == "." {
            "arguments".to_owned()
        } else {
            path
        };
        ToolError::field(path, without_values(&error.into_inner().to_string()))
    })
}

const TIMEOUT: &str = "timeout_seconds";

/// Schema of `simulate`: a new simulation and how long to wait for it.
pub(crate) fn simulate_schema() -> std::sync::Arc<JsonObject> {
    let mut schema = (*crate::schema::input::<NewSimulation>()).clone();
    if let Some(Value::Object(properties)) = schema.get_mut("properties") {
        properties.insert(
            TIMEOUT.to_owned(),
            serde_json::json!({
                "type": "integer",
                "minimum": 0,
                "description": "Longest to wait for the run, in seconds. Defaults to 300, at most 3600."
            }),
        );
    }
    std::sync::Arc::new(schema)
}

/// Reads the arguments of `simulate`.
pub(crate) fn parse_simulate(
    arguments: Option<JsonObject>,
) -> Result<(NewSimulation, Option<u32>), ToolError> {
    let mut arguments = arguments.unwrap_or_default();
    let timeout = match arguments.remove(TIMEOUT) {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_u64()
                .and_then(|seconds| u32::try_from(seconds).ok())
                .ok_or_else(|| ToolError::field(TIMEOUT, "Enter a whole number of seconds."))?,
        ),
    };
    Ok((parse(Some(arguments))?, timeout))
}

/// Serde quotes the value it could not read. That value could be a secret.
fn without_values(message: &str) -> String {
    let mut out = String::new();
    for (i, part) in message.split('"').enumerate() {
        if i % 2 == 0 {
            out.push_str(part);
        } else {
            out.push_str("\"...\"");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn object(value: Value) -> Option<JsonObject> {
        value.as_object().cloned()
    }

    #[test]
    fn names_every_missing_and_unknown_argument() {
        let text = parse::<NewSimulation>(object(json!({"nmae": "x"})))
            .unwrap_err()
            .text();
        for field in ["`space`", "`name`", "`question`", "`nmae`"] {
            assert!(text.contains(field), "{field} missing in {text}");
        }
    }

    #[test]
    fn wrong_types_are_named_with_their_path_and_without_the_value() {
        let text = parse::<NewSimulation>(object(json!({
            "space": "s", "name": "n", "question": "q",
            "factors": [{"name": "Price", "value": "1"}],
            "population": {"size": "sk-hidden"}
        })))
        .unwrap_err()
        .text();
        assert!(text.contains("`population.size`"), "{text}");
        assert!(!text.contains("sk-hidden"), "{text}");
    }

    #[test]
    fn simulate_takes_the_fields_flat() {
        let (simulation, timeout) = parse_simulate(object(json!({
            "space": "s", "name": "n", "question": "q", "timeout_seconds": 5
        })))
        .unwrap();
        assert_eq!(simulation.question, "q");
        assert_eq!(timeout, Some(5));
        assert!(parse_simulate(object(json!({"space": "s", "nope": 1}))).is_err());
    }
}
