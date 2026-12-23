//! Tool arguments. Doc comments become the descriptions a model reads.

use current_core::OutcomeKind;
use rmcp::model::JsonObject;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{error::ToolError, render::clip};

/// Seconds a call waits for a run when it does not say.
pub(crate) const DEFAULT_WAIT: u32 = 45;
/// Longest a call waits.
pub(crate) const MAX_WAIT: u32 = 600;

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct NoArgs {}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CreateSpace {
    /// Name of the new space, up to 80 characters. Must not be in use.
    pub name: String,
    /// Notes about what belongs in this space, up to 2,000 characters.
    pub description: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct TestProvider {
    /// Endpoint, by id or exact name. May be left out when only one is set up.
    pub provider: Option<String>,
    /// Model to ask. Defaults to the endpoint's default model.
    pub model: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListSimulations {
    /// Only this space, by id or exact name. All spaces when left out.
    pub space: Option<String>,
    /// Simulations to return. Defaults to 25.
    #[schemars(range(min = 1, max = 100))]
    pub limit: Option<u32>,
    /// Simulations to skip.
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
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
pub(crate) struct Segment {
    /// Name of the group, for example `Long-time customers`.
    pub name: String,
    /// Who these people are.
    #[serde(default)]
    pub description: String,
    /// Percentage of the population. Shares are scaled to add up to 100.
    #[schemars(range(min = 0, max = 100))]
    pub share: f64,
}

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct Population {
    /// Number of simulated people. Defaults to 24.
    #[schemars(range(min = 4, max = 200))]
    pub size: Option<u32>,
    /// Groups. Leave out for one general, varied population.
    #[schemars(length(max = 12))]
    pub segments: Option<Vec<Segment>>,
}

// Without comments on the variants, the schema is a plain list of words.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum AnswerKind {
    Choice,
    Scale,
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
pub(crate) struct Outcome {
    /// `choice` picks one option, `scale` gives a number, `open` gives short text.
    pub kind: AnswerKind,
    /// The question put to each simulated person, for example `What will you do?`.
    pub prompt: String,
    /// 2 to 10 options, for `choice` only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 10))]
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
pub(crate) struct Event {
    /// Round in which it happens, counted from 1. Not after the last round.
    #[schemars(range(min = 1, max = 20))]
    pub round: u32,
    /// The news everyone hears, for example `A competitor announces a free tier`.
    pub content: String,
}

/// Where a new simulation goes. Used together with [`Setup`].
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Place {
    /// Space (project) to put it in, by id or exact name. An unknown name creates the space.
    pub space: String,
    /// Name of the simulation, up to 120 characters.
    pub name: String,
    /// A key you choose for this request, up to 128 characters. Pass one whenever the call
    /// may be repeated, for example after a timeout: the same key returns the first
    /// simulation and never creates or runs a second one.
    pub idempotency_key: Option<String>,
}

/// What a simulation is about.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub(crate) struct Setup {
    /// What you want to learn, for example `Would customers accept the new price?`.
    pub question: String,
    /// Background the simulated people should know: an announcement, a policy, notes.
    /// Only the first 12,000 characters are used.
    pub context: Option<String>,
    /// The variables of the scenario, held true for everyone. Change one between runs
    /// to see its effect.
    #[serde(default)]
    #[schemars(length(max = 20))]
    pub factors: Vec<Factor>,
    /// Who takes part.
    #[serde(default)]
    pub population: Population,
    /// What to measure, besides support, sentiment and themes, which are always measured.
    #[serde(default)]
    #[schemars(length(max = 8))]
    pub outcomes: Vec<Outcome>,
    /// News that arrives during the discussion.
    #[serde(default)]
    #[schemars(length(max = 20))]
    pub events: Vec<Event>,
    /// Discussion rounds. Defaults to 6. With 0 people answer once and never talk.
    #[schemars(range(max = 20))]
    pub rounds: Option<u32>,
    /// Model endpoint, by id or exact name. May be left out when only one is set up.
    pub provider: Option<String>,
    /// Model to use. Defaults to the endpoint's default model.
    pub model: Option<String>,
    /// Statement that support is measured against, up to 240 characters. Written by the
    /// model from the question when left out.
    pub proposition: Option<String>,
    /// Sampling temperature. Defaults to 0.8.
    #[schemars(range(min = 0, max = 2))]
    pub temperature: Option<f64>,
    /// Requests in flight at once. Defaults to 4.
    #[schemars(range(min = 1, max = 32))]
    pub concurrency: Option<u32>,
    /// Share of people active in each round. Defaults to 0.6.
    #[schemars(range(min = 0.1, max = 1))]
    pub active_share: Option<f64>,
    /// Ask the first question twice to measure answer noise. Defaults to true.
    pub stability_check: Option<bool>,
    /// Makes personas and scheduling repeatable.
    pub seed: Option<u32>,
}

/// How long `simulate` waits.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Wait {
    /// Longest to wait for the run, in seconds. Defaults to 45. The run goes on after that.
    #[schemars(range(max = 600))]
    pub timeout_seconds: Option<u32>,
}

/// Parts of a setup that change. Every field left out stays as it is.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct Changes {
    /// New question. Without a new `proposition` the statement is written again.
    pub question: Option<String>,
    /// New background. An empty text removes it.
    pub context: Option<String>,
    /// New values, matched by name: a factor that exists gets the new value, another name
    /// is added.
    #[serde(default)]
    #[schemars(length(max = 20))]
    pub factors: Vec<Factor>,
    /// Names of factors to take out.
    #[serde(default)]
    #[schemars(length(max = 20))]
    pub remove_factors: Vec<String>,
    /// New size, or the complete new list of segments, or both.
    pub population: Option<Population>,
    /// The complete new list of outcomes. `[]` removes all.
    #[schemars(length(max = 8))]
    pub outcomes: Option<Vec<Outcome>>,
    /// The complete new list of events. `[]` removes all.
    #[schemars(length(max = 20))]
    pub events: Option<Vec<Event>>,
    /// Discussion rounds.
    #[schemars(range(max = 20))]
    pub rounds: Option<u32>,
    /// Endpoint, by id or exact name.
    pub provider: Option<String>,
    /// Model. When the endpoint changes and this is left out, its default model is used.
    pub model: Option<String>,
    /// New statement. An empty text has a new one written.
    pub proposition: Option<String>,
    /// Sampling temperature.
    #[schemars(range(min = 0, max = 2))]
    pub temperature: Option<f64>,
    /// Requests in flight at once.
    #[schemars(range(min = 1, max = 32))]
    pub concurrency: Option<u32>,
    /// Share of people active in each round.
    #[schemars(range(min = 0.1, max = 1))]
    pub active_share: Option<f64>,
    /// Ask the first question twice.
    pub stability_check: Option<bool>,
    /// Seed.
    pub seed: Option<u32>,
}

/// Which simulation `update_simulation` changes. Used together with [`Changes`].
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Target {
    /// Simulation id.
    pub id: String,
    /// New name.
    pub name: Option<String>,
    /// Space to move it to, by id or exact name.
    pub space: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Duplicate {
    /// Simulation to copy.
    pub id: String,
    /// Name of the copy. Defaults to the original name with "copy".
    pub name: Option<String>,
    /// What to change in the copy. Same fields and shapes as in update_simulation.
    pub changes: Option<Changes>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Estimate {
    /// A simulation that exists. Give this or `setup`.
    pub id: Option<String>,
    /// A setup that is not saved, with the arguments of create_simulation except `space`,
    /// `name` and `idempotency_key`.
    pub setup: Option<Setup>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ById {
    /// Simulation id.
    pub id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Run {
    /// Simulation id.
    pub id: String,
    /// Wait for the run and return its results. Defaults to true.
    pub wait: Option<bool>,
    /// Longest to wait, in seconds. Defaults to 45. The run goes on after that.
    #[schemars(range(max = 600))]
    pub timeout_seconds: Option<u32>,
    /// Needed when a failed or cancelled run left results: they are deleted.
    pub discard_previous: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Get {
    /// Simulation id.
    pub id: String,
    /// Longest to wait while it is running, in seconds. Defaults to 45. 0 returns at once.
    #[schemars(range(max = 600))]
    pub wait_seconds: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Detail {
    #[default]
    Summary,
    Full,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetResults {
    /// Simulation id.
    pub id: String,
    /// `summary` (default) or `full`.
    #[serde(default)]
    pub detail: Detail,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Transcript {
    /// Simulation id.
    pub id: String,
    /// Only this round. 0 is the first reactions.
    #[schemars(range(max = 20))]
    pub round: Option<u32>,
    /// Only posts by this person, by exact name.
    pub agent: Option<String>,
    /// Only this theme, by title or theme id, or `other` for posts without one.
    pub theme: Option<String>,
    /// Posts to return. Defaults to 20.
    #[schemars(range(min = 1, max = 200))]
    pub limit: Option<u32>,
    /// Posts to skip.
    pub offset: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Compare {
    /// First simulation id, usually the original.
    pub a: String,
    /// Second simulation id, usually the variation. Differences are `b` minus `a`.
    pub b: String,
}

/// Arguments of a call whose names fit the tool's schema.
pub(crate) struct Arguments(Value);

/// Most problems named in one reply.
const MAX_PROBLEMS: usize = 20;

impl Arguments {
    /// Checks the names at every level. Missing and unknown ones are reported together.
    /// `null` counts as left out everywhere.
    pub(crate) fn new(
        arguments: Option<JsonObject>,
        schema: &JsonObject,
    ) -> Result<Self, ToolError> {
        let mut arguments = Value::Object(arguments.unwrap_or_default());
        tidy(&mut arguments);
        let mut problems = Vec::new();
        check_names(&arguments, schema, "", &mut problems);
        problems.truncate(MAX_PROBLEMS);
        if problems.is_empty() {
            Ok(Self(arguments))
        } else {
            Err(ToolError::fields(problems))
        }
    }

    /// Reads the fields of one type. A value of the wrong type is reported with its path.
    pub(crate) fn read<T: DeserializeOwned>(&self) -> Result<T, ToolError> {
        serde_path_to_error::deserialize(&self.0).map_err(|error| {
            let path = error.path().to_string();
            let path = if path == "." {
                "arguments".to_owned()
            } else {
                path
            };
            ToolError::field(path, without_values(&error.into_inner().to_string()))
        })
    }
}

/// Removes `null` fields, and writes `2.0` as `2`: JSON Schema calls both an integer.
fn tidy(value: &mut Value) {
    match value {
        Value::Object(object) => {
            object.retain(|_, value| !value.is_null());
            object.values_mut().for_each(tidy);
        }
        Value::Array(items) => items.iter_mut().for_each(tidy),
        Value::Number(number) => {
            if let Some(float) = number.as_f64().filter(|_| number.is_f64())
                && float.fract() == 0.0
                && float.abs() < 9e15
            {
                *value = Value::from(float as i64);
            }
        }
        Value::Null | Value::Bool(_) | Value::String(_) => {}
    }
}

fn check_names(value: &Value, schema: &JsonObject, at: &str, problems: &mut Vec<(String, String)>) {
    let join = |name: &str| {
        let name = clip(name, 60);
        if at.is_empty() {
            name
        } else {
            format!("{at}.{name}")
        }
    };
    match value {
        Value::Object(object) => {
            let known = schema.get("properties").and_then(Value::as_object);
            let required = schema.get("required").and_then(Value::as_array);
            for name in required.into_iter().flatten().filter_map(Value::as_str) {
                if !object.contains_key(name) {
                    problems.push((join(name), "This argument is required.".to_owned()));
                }
            }
            for (name, value) in object {
                match known.and_then(|known| known.get(name)) {
                    Some(Value::Object(schema)) => {
                        check_names(value, schema, &join(name), problems);
                    }
                    Some(_) => {}
                    None if name.to_lowercase().contains("api_key") => problems.push((
                        join(name),
                        "Keys and endpoints are never accepted through MCP. The user adds them in the Current app or with `current-mcp providers add`.".to_owned(),
                    )),
                    None => problems.push((
                        join(name),
                        "This tool has no argument with this name.".to_owned(),
                    )),
                }
            }
        }
        Value::Array(items) => {
            if let Some(Value::Object(schema)) = schema.get("items") {
                for (i, item) in items.iter().enumerate() {
                    check_names(item, schema, &format!("{at}[{i}]"), problems);
                }
            }
        }
        _ => {}
    }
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
    use crate::schema;
    use serde_json::json;

    fn create(value: Value) -> Result<(Place, Setup), String> {
        let schema = schema::inputs::<Place, Setup>();
        let arguments =
            Arguments::new(value.as_object().cloned(), &schema).map_err(|error| error.text())?;
        Ok((
            arguments.read().map_err(|error| error.text())?,
            arguments.read().map_err(|error| error.text())?,
        ))
    }

    #[test]
    fn names_every_missing_and_unknown_argument_at_every_level() {
        let text = create(json!({"nmae": "x", "population": {"sise": 5},
            "factors": [{"name": "Price"}]}))
        .unwrap_err();
        for field in [
            "`space`",
            "`name`",
            "`question`",
            "`nmae`",
            "`population.sise`",
            "`factors[0].value`",
        ] {
            assert!(text.contains(field), "{field} missing in {text}");
        }
    }

    #[test]
    fn wrong_types_are_named_with_their_path_and_without_the_value() {
        let text = create(json!({
            "space": "s", "name": "n", "question": "q",
            "population": {"size": "sk-hidden"}
        }))
        .unwrap_err();
        assert!(text.contains("`population.size`"), "{text}");
        assert!(!text.contains("sk-hidden"), "{text}");
    }

    #[test]
    fn null_counts_as_left_out_everywhere() {
        let (place, setup) = create(json!({
            "space": "s", "name": "n", "question": "q", "idempotency_key": null,
            "context": null, "factors": null, "population": null, "outcomes": null,
            "events": null, "rounds": null, "provider": null, "seed": null
        }))
        .unwrap();
        assert!(place.idempotency_key.is_none());
        assert!(setup.factors.is_empty() && setup.rounds.is_none());
        let (_, setup) = create(json!({"space": "s", "name": "n", "question": "q",
            "population": {"size": null, "segments": null}}))
        .unwrap();
        assert!(setup.population.size.is_none());
        assert!(create(json!({"space": null, "name": "n", "question": "q"})).is_err());
    }

    #[test]
    fn a_whole_number_may_be_written_as_a_float() {
        let (_, setup) = create(json!({"space": "s", "name": "n", "question": "q",
            "rounds": 2.0, "temperature": 1.0}))
        .unwrap();
        assert_eq!(setup.rounds, Some(2));
        assert_eq!(setup.temperature, Some(1.0));
        assert!(
            create(json!({"space": "s", "name": "n", "question": "q", "rounds": 2.5})).is_err()
        );
    }

    #[test]
    fn published_limits_match_what_is_enforced() {
        let schema = Value::Object((*schema::inputs::<Place, Setup>()).clone());
        let at = |path: &str| schema.pointer(&format!("/properties/{path}")).cloned();
        for (path, low, high) in [
            ("population/properties/size", json!(4), json!(200)),
            ("rounds", json!(0), json!(20)),
            ("concurrency", json!(1), json!(32)),
        ] {
            let property = at(path).unwrap();
            assert_eq!(property["minimum"], low, "{path}");
            assert_eq!(property["maximum"], high, "{path}");
        }
        assert_eq!(at("temperature").unwrap()["maximum"].as_f64(), Some(2.0));
        assert_eq!(at("active_share").unwrap()["minimum"].as_f64(), Some(0.1));
        for (path, most) in [
            ("factors", 20),
            ("outcomes", 8),
            ("events", 20),
            ("population/properties/segments", 12),
        ] {
            assert_eq!(at(path).unwrap()["maxItems"], most, "{path}");
        }
        assert!(!schema.to_string().contains("\"default\""));
    }
}
