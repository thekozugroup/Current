//! Tool arguments. Doc comments become the descriptions a model reads.

use current_core::{OutcomeKind, SimulationStatus, limits};
use rmcp::model::JsonObject;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{cli::has_the_shape_of_a_key, error::ToolError, program, render::clip};

/// Seconds a call waits for a run when it does not say.
pub(crate) const DEFAULT_WAIT: u32 = 45;
/// Longest a call waits.
pub(crate) const MAX_WAIT: u32 = 600;

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct NoArgs {}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CreateSpace {
    /// Name of the new space. Must not be in use.
    #[schemars(length(max = limits::SPACE_NAME))]
    pub name: String,
    /// Notes about what belongs in this space.
    #[schemars(length(max = limits::DESCRIPTION))]
    pub description: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct RenameSpace {
    /// Space, by id or exact name.
    pub space: String,
    /// New name. Must not be in use.
    #[schemars(length(max = limits::SPACE_NAME))]
    pub name: Option<String>,
    /// New description. An empty text removes it.
    #[schemars(length(max = limits::DESCRIPTION))]
    pub description: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct DeleteSpace {
    /// Space, by id or exact name.
    pub space: String,
}

// Without comments on the variants, the schema is a plain list of words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Status {
    Draft,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl From<SimulationStatus> for Status {
    fn from(status: SimulationStatus) -> Self {
        match status {
            SimulationStatus::Draft => Self::Draft,
            SimulationStatus::Running => Self::Running,
            SimulationStatus::Completed => Self::Completed,
            SimulationStatus::Failed => Self::Failed,
            SimulationStatus::Cancelled => Self::Cancelled,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct TestProvider {
    /// Endpoint, by id or exact name. Needed when there are several.
    pub provider: Option<String>,
    /// Defaults to the endpoint’s default model, if it has one.
    #[schemars(length(max = limits::MODEL))]
    pub model: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListSpaces {
    /// Spaces to skip.
    pub offset: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListSimulations {
    /// Only this space, by id or exact name. All spaces when left out.
    pub space: Option<String>,
    /// Only those with this status.
    pub status: Option<Status>,
    /// Simulations to return. Defaults to 25.
    #[schemars(range(min = 1, max = 100))]
    pub limit: Option<u32>,
    /// Simulations to skip.
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Factor {
    /// What varies, for example `Price`.
    #[schemars(length(max = limits::FACTOR_NAME))]
    pub name: String,
    /// Its value in this run, for example `$49 a month, up from $39`.
    #[schemars(length(max = limits::FACTOR_VALUE))]
    pub value: String,
    /// Optional detail.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = limits::FACTOR_NOTE))]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Segment {
    /// For example `Long-time customers`.
    #[schemars(length(max = limits::SEGMENT_NAME))]
    pub name: String,
    /// Who these people are.
    #[serde(default)]
    #[schemars(length(max = limits::SEGMENT_DESCRIPTION))]
    pub description: String,
    /// Percentage of the population. Shares are scaled to add up to 100.
    #[schemars(range(min = 0, max = limits::SHARE))]
    pub share: f64,
}

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct Population {
    /// Number of people. Defaults to 24.
    #[schemars(range(min = limits::MIN_PEOPLE, max = limits::MAX_PEOPLE))]
    pub size: Option<u32>,
    /// Leave out for one varied population.
    #[schemars(length(max = limits::SEGMENTS))]
    pub segments: Option<Vec<Segment>>,
}

// Without comments on the variants, the schema is a plain list of words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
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
    /// The question to each person, for example `What will you do?`.
    #[schemars(length(max = limits::OUTCOME_PROMPT))]
    pub prompt: String,
    /// 2 to 10 options, for `choice` only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(min = 2, max = limits::OPTIONS), inner(length(max = limits::OPTION)))]
    pub options: Vec<String>,
    /// Lowest value, for `scale`. Defaults to 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale_min: Option<f64>,
    /// Highest value, for `scale`. Defaults to 10.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale_max: Option<f64>,
    /// What the lowest value means.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = limits::LABEL))]
    pub min_label: Option<String>,
    /// What the highest value means.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = limits::LABEL))]
    pub max_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Event {
    /// Counted from 1. Not after the last round.
    #[schemars(range(min = 1, max = limits::ROUNDS))]
    pub round: u32,
    /// The news everyone hears.
    #[schemars(length(max = limits::EVENT))]
    pub content: String,
}

/// Where a new simulation goes. Used together with [`Setup`].
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Place {
    /// Space, by id or exact name. A new name creates one.
    #[schemars(length(max = limits::SPACE_NAME))]
    pub space: String,
    /// Name of the simulation.
    #[schemars(length(max = limits::SIMULATION_NAME))]
    pub name: String,
    /// The same key returns the first simulation and never makes or runs a second one: pass one
    /// when the call may be repeated.
    #[schemars(length(max = limits::EXTERNAL_KEY))]
    pub idempotency_key: Option<String>,
}

/// What a simulation is about.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub(crate) struct Setup {
    /// What you want to learn, for example `Would customers accept the new price?`.
    #[schemars(length(max = limits::QUESTION))]
    pub question: String,
    /// What people should know. Only the first 12,000 characters are used.
    #[schemars(length(max = limits::BACKGROUND))]
    pub context: Option<String>,
    /// Variables of the scenario, true for everyone. Change one between runs to see its
    /// effect.
    #[serde(default)]
    #[schemars(length(max = limits::FACTORS))]
    pub factors: Vec<Factor>,
    /// Who takes part.
    #[serde(default)]
    pub population: Population,
    /// What to measure besides support, sentiment and themes.
    #[serde(default)]
    #[schemars(length(max = limits::OUTCOMES))]
    pub outcomes: Vec<Outcome>,
    /// News that arrives during the discussion.
    #[serde(default)]
    #[schemars(length(max = limits::EVENTS))]
    pub events: Vec<Event>,
    /// Discussion rounds. Defaults to 6. With 0 people answer once and never talk.
    #[schemars(range(max = limits::ROUNDS))]
    pub rounds: Option<u32>,
    /// Endpoint, by id or exact name. Needed when there are several.
    pub provider: Option<String>,
    /// Defaults to the endpoint’s default model.
    #[schemars(length(max = limits::MODEL))]
    pub model: Option<String>,
    /// Statement that support is measured against. The model writes it when left out.
    #[schemars(length(max = limits::STATEMENT))]
    pub proposition: Option<String>,
    /// Sampling temperature. Defaults to 0.8.
    #[schemars(range(min = 0, max = limits::TEMPERATURE))]
    pub temperature: Option<f64>,
    /// Requests in flight at once. Defaults to 4.
    #[schemars(range(min = 1, max = limits::CONCURRENCY))]
    pub concurrency: Option<u32>,
    /// Share of people active in each round. Defaults to 0.6.
    #[schemars(range(min = limits::MIN_ACTIVE_SHARE, max = 1))]
    pub active_share: Option<f64>,
    /// Ask the first question twice to measure answer noise. Defaults to true.
    pub stability_check: Option<bool>,
    /// Makes personas and scheduling repeatable.
    #[schemars(range(max = u32::MAX))]
    pub seed: Option<u32>,
}

/// How long a call waits for a run. Used together with [`Setup`], [`Run`] or [`Get`].
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Wait {
    /// Longest to wait for the run, in seconds. Defaults to 45. 0 returns at once. If your
    /// client gives up first, only the reply is lost: the run goes on.
    #[schemars(range(max = MAX_WAIT))]
    pub wait_seconds: Option<u32>,
}

/// Parts of a setup that change. Every field left out stays as it is.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct Changes {
    /// New question. Without a new `proposition` the statement is written again.
    #[schemars(length(max = limits::QUESTION))]
    pub question: Option<String>,
    /// New background. An empty text removes it.
    #[schemars(length(max = limits::BACKGROUND))]
    pub context: Option<String>,
    /// New values, matched by name: a factor that exists gets the new value, another name
    /// is added.
    #[serde(default)]
    #[schemars(length(max = limits::FACTORS))]
    pub factors: Vec<Factor>,
    /// Names of factors to take out.
    #[serde(default)]
    #[schemars(length(max = limits::FACTORS), inner(length(max = limits::FACTOR_NAME)))]
    pub remove_factors: Vec<String>,
    /// New size, or the complete new list of segments, or both.
    pub population: Option<Population>,
    /// The complete new list of outcomes. `[]` removes all.
    #[schemars(length(max = limits::OUTCOMES))]
    pub outcomes: Option<Vec<Outcome>>,
    /// The complete new list of events. `[]` removes all.
    #[schemars(length(max = limits::EVENTS))]
    pub events: Option<Vec<Event>>,
    /// Discussion rounds.
    #[schemars(range(max = limits::ROUNDS))]
    pub rounds: Option<u32>,
    /// Endpoint, by id or exact name.
    pub provider: Option<String>,
    /// Left out with a new endpoint, its default model is used.
    #[schemars(length(max = limits::MODEL))]
    pub model: Option<String>,
    /// New statement. An empty text has a new one written.
    #[schemars(length(max = limits::STATEMENT))]
    pub proposition: Option<String>,
    /// Sampling temperature.
    #[schemars(range(min = 0, max = limits::TEMPERATURE))]
    pub temperature: Option<f64>,
    /// Requests in flight at once.
    #[schemars(range(min = 1, max = limits::CONCURRENCY))]
    pub concurrency: Option<u32>,
    /// Share of people active in each round.
    #[schemars(range(min = limits::MIN_ACTIVE_SHARE, max = 1))]
    pub active_share: Option<f64>,
    /// Ask the first question twice.
    pub stability_check: Option<bool>,
    /// Seed.
    #[schemars(range(max = u32::MAX))]
    pub seed: Option<u32>,
}

/// Which simulation `update_simulation` changes. Used together with [`Changes`].
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Target {
    /// Simulation id.
    pub id: String,
    /// New name.
    #[schemars(length(max = limits::SIMULATION_NAME))]
    pub name: Option<String>,
    /// Space to move it to, by id or exact name.
    pub space: Option<String>,
    /// Needed to delete what a run collected.
    pub discard_previous: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Duplicate {
    /// Simulation to copy.
    pub id: String,
    /// Defaults to “Copy of” and the original’s name.
    #[schemars(length(max = limits::SIMULATION_NAME))]
    pub name: Option<String>,
    /// What to change in the copy.
    pub changes: Option<Changes>,
    /// As in create_simulation: the same key returns the same copy.
    #[schemars(length(max = limits::EXTERNAL_KEY))]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Estimate {
    /// A simulation that exists. Give this or `setup`.
    pub id: Option<String>,
    /// A setup that is not saved: the arguments of create_simulation except `space`, `name`
    /// and `idempotency_key`.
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
    /// Needed when running again would delete what a failed or cancelled run collected.
    pub discard_previous: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Get {
    /// Simulation id.
    pub id: String,
    /// Return the setup also while it is running.
    pub setup: Option<bool>,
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
    /// Parts of `full` to skip.
    pub offset: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Transcript {
    /// Simulation id.
    pub id: String,
    /// Only this round. 0 is the first answers.
    #[schemars(range(max = limits::ROUNDS))]
    pub round: Option<u32>,
    /// Only posts by this person, by exact name or author_id.
    pub author: Option<String>,
    /// Only this theme, by title or theme id, or `other` for posts without one.
    pub theme: Option<String>,
    /// Posts to return. Defaults to 20. Long posts make a page end sooner.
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

/// Arguments of a call whose names fit the tool’s schema.
pub(crate) struct Arguments<'a> {
    values: Value,
    schema: &'a JsonObject,
}

/// Most problems named in one reply.
const MAX_PROBLEMS: usize = 20;

impl<'a> Arguments<'a> {
    /// Checks the names at every level. Missing and unknown ones are reported together.
    /// `null` counts as left out everywhere.
    pub(crate) fn new(
        arguments: Option<JsonObject>,
        schema: &'a JsonObject,
    ) -> Result<Self, ToolError> {
        let mut arguments = Value::Object(arguments.unwrap_or_default());
        tidy(&mut arguments);
        let mut problems = Vec::new();
        check_names(&arguments, schema, "", &mut problems);
        problems.truncate(MAX_PROBLEMS);
        if problems.is_empty() {
            Ok(Self {
                values: arguments,
                schema,
            })
        } else {
            Err(ToolError::fields(problems))
        }
    }

    /// Reads the fields of one type. A value of the wrong type is reported with its path.
    pub(crate) fn read<T: DeserializeOwned>(&self) -> Result<T, ToolError> {
        serde_path_to_error::deserialize(&self.values).map_err(|error| {
            // Its own words are those of Rust, and they repeat the value, which could be a
            // secret. The path is enough to look up what the schema says.
            let path = error.path().to_string();
            let (value, schema) = at(&self.values, self.schema, &path);
            let field = if path == "." { "arguments" } else { &path };
            ToolError::field(field, expected(value, schema))
        })
    }
}

/// The value and the schema at a path such as `factors[0].value`.
fn at<'v>(
    mut value: &'v Value,
    schema: &'v JsonObject,
    path: &str,
) -> (&'v Value, Option<&'v JsonObject>) {
    let mut schema = Some(schema);
    for step in path.split(['.', '[']).filter(|step| !step.is_empty()) {
        let (inner, below) = match step.strip_suffix(']') {
            Some(index) => (
                index.parse::<usize>().ok().and_then(|i| value.get(i)),
                schema.and_then(|schema| schema.get("items")),
            ),
            None => (
                value.get(step),
                schema
                    .and_then(|schema| schema.get("properties"))
                    .and_then(|properties| properties.get(step)),
            ),
        };
        let Some(inner) = inner else { break };
        value = inner;
        schema = below.and_then(Value::as_object);
    }
    (value, schema)
}

/// What an argument has to be, in the words of its schema.
fn expected(value: &Value, schema: Option<&JsonObject>) -> String {
    let given = match value {
        Value::Null => "null",
        Value::Bool(_) => "true or false",
        Value::Number(_) => "a number",
        Value::String(_) => "text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    };
    let get = |key: &str| schema.and_then(|schema| schema.get(key));
    let names = |names: Vec<&str>| {
        let names: Vec<_> = names.iter().map(|name| format!("`{name}`")).collect();
        names.join(", ")
    };
    if let Some(Value::Array(words)) = get("enum") {
        let words = names(words.iter().filter_map(Value::as_str).collect());
        return format!("This has to be one of {words}.");
    }
    let bound = |key: &str| get(key).and_then(Value::as_f64);
    let range = match (bound("minimum"), bound("maximum")) {
        (Some(low), Some(high)) => format!(" from {low} to {high}"),
        (Some(low), None) => format!(" from {low} up"),
        (None, Some(high)) => format!(" up to {high}"),
        (None, None) => String::new(),
    };
    let wanted = match get("type").and_then(Value::as_str) {
        Some("integer") => format!("a whole number{range}"),
        Some("number") => format!("a number{range}"),
        Some("string") => "text".to_owned(),
        Some("boolean") => "true or false".to_owned(),
        Some("array") => "a list".to_owned(),
        Some("object") => match get("properties").and_then(Value::as_object) {
            Some(fields) => {
                let fields = names(fields.keys().map(String::as_str).collect());
                format!("an object with {fields}")
            }
            None => "an object".to_owned(),
        },
        _ => "of another type".to_owned(),
    };
    if wanted.starts_with(given) || (given == "a number" && wanted.contains("number")) {
        format!("This has to be {wanted}.")
    } else {
        format!("This has to be {wanted}, not {given}.")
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
        let name = if has_the_shape_of_a_key(name) {
            "[hidden]".to_owned()
        } else {
            clip(name, 60)
        };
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
            if schema.get("items").is_some() {
                let message = "This has to be a list, not an object.".to_owned();
                problems.push((at.to_owned(), message));
                return;
            }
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
                        format!(
                            "Keys and endpoints are never accepted through MCP. The user adds them in the Current app or with `{}`.",
                            program::command("providers add")
                        ),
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

    /// An object where a list belongs is that, and not a list of unknown names.
    #[test]
    fn an_object_in_place_of_a_list_is_named_as_such() {
        for (extra, field) in [
            (
                json!({"population": {"segments": {"name": "x", "share": 3}}}),
                "population.segments",
            ),
            (json!({"factors": {"Price": "3"}}), "factors"),
            (json!({"outcomes": {}}), "outcomes"),
        ] {
            let mut args = json!({"space": "s", "name": "n", "question": "q"});
            for (key, value) in extra.as_object().unwrap() {
                args[key] = value.clone();
            }
            let text = create(args).unwrap_err();
            let line = format!("- `{field}`: This has to be a list, not an object.");
            assert_eq!(text.matches("\n- `").count(), 1, "{text}");
            assert!(text.contains(&line), "{text}");
        }
    }

    #[test]
    fn wrong_types_are_named_in_the_words_of_the_schema() {
        let base = json!({"space": "s", "name": "n", "question": "q"});
        for (extra, field, message) in [
            (
                json!({"population": {"size": "sk-hidden"}}),
                "population.size",
                "This has to be a whole number from 4 to 200, not text.",
            ),
            (
                json!({"population": 30}),
                "population",
                "This has to be an object with `segments`, `size`, not a number.",
            ),
            (
                json!({"factors": "sk-hidden"}),
                "factors",
                "This has to be a list, not text.",
            ),
            (
                json!({"factors": ["sk-hidden"]}),
                "factors[0]",
                "This has to be an object with `name`, `note`, `value`, not text.",
            ),
            (
                json!({"factors": [{"name": "a", "value": 5}]}),
                "factors[0].value",
                "This has to be text, not a number.",
            ),
            (
                json!({"outcomes": [{"kind": "sk-hidden", "prompt": "x"}]}),
                "outcomes[0].kind",
                "This has to be one of `choice`, `scale`, `open`.",
            ),
            (
                json!({"rounds": 2.5}),
                "rounds",
                "This has to be a whole number from 0 to 20.",
            ),
            (
                json!({"seed": -1}),
                "seed",
                "This has to be a whole number from 0 to 4294967295.",
            ),
            (
                json!({"temperature": true}),
                "temperature",
                "This has to be a number from 0 to 2, not true or false.",
            ),
            (
                json!({"stability_check": "yes"}),
                "stability_check",
                "This has to be true or false, not text.",
            ),
        ] {
            let mut args = base.clone();
            for (key, value) in extra.as_object().unwrap() {
                args[key] = value.clone();
            }
            let text = create(args).unwrap_err();
            assert!(
                text.contains(&format!("\n- `{field}`: {message}\n")),
                "{field}: {text}"
            );
            assert!(!text.contains("sk-hidden"), "{text}");
        }
    }

    #[test]
    fn a_key_in_the_place_of_a_name_is_not_repeated() {
        let text = create(json!({"space": "s", "name": "n", "question": "q",
            "sk-proj-abcdef123": "x", "rouns": 2}))
        .unwrap_err();
        assert!(
            text.contains("`rouns`") && text.contains("`[hidden]`"),
            "{text}"
        );
        assert!(!text.contains("sk-"), "{text}");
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
