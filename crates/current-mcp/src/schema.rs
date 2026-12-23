//! JSON Schemas for tool arguments and structured results.

use std::sync::Arc;

use rmcp::model::JsonObject;
use schemars::{
    JsonSchema,
    generate::SchemaSettings,
    transform::{RecursiveTransform, Transform},
};
use serde_json::Value;

fn build<T: JsonSchema>(settings: SchemaSettings, arguments: bool) -> JsonObject {
    // Inlined, because not every client follows `$ref`.
    let mut schema = settings
        .with(|settings| settings.inline_subschemas = true)
        .into_generator()
        .into_root_schema_for::<T>();
    // Titles repeat the Rust type names and number formats are not JSON Schema formats.
    RecursiveTransform(|schema: &mut schemars::Schema| {
        schema.remove("format");
        schema.remove("title");
        schema.remove("$schema");
        if arguments {
            // The descriptions name the defaults that matter.
            schema.remove("default");
            if schema.get("properties").is_some() {
                schema.insert("additionalProperties".to_owned(), Value::from(false));
            }
        }
        single_types(schema, arguments);
    })
    .transform(&mut schema);
    let mut object = match Value::from(schema) {
        Value::Object(object) => object,
        _ => JsonObject::new(),
    };
    // The root describes the tool, not a type: the tool has its own description.
    object.remove("description");
    object.insert("type".to_owned(), Value::from("object"));
    object
}

/// Some clients map schemas onto a dialect with one `type` per place, so `["x", "null"]`
/// is not used. An argument that may be left out is simply its type (`null` counts as
/// left out); a result that may be null says so with `anyOf`.
fn single_types(schema: &mut schemars::Schema, arguments: bool) {
    let Some(object) = schema.as_object_mut() else {
        return;
    };
    let is_null = |value: &Value| value.get("type").is_some_and(|kind| kind == "null");
    if arguments
        && let Some(Value::Array(branches)) = object.get("anyOf")
        && let [branch, null] = branches.as_slice()
        && is_null(null)
        && let Value::Object(branch) = branch.clone()
    {
        object.remove("anyOf");
        for (key, value) in branch {
            object.entry(key).or_insert(value);
        }
    }
    let Some(Value::Array(kinds)) = object.get("type") else {
        return;
    };
    let [kind] = kinds
        .iter()
        .filter(|kind| *kind != "null")
        .collect::<Vec<_>>()[..]
    else {
        return;
    };
    let kind = kind.clone();
    if arguments {
        object.insert("type".to_owned(), kind);
        return;
    }
    let description = object.remove("description");
    let mut value = std::mem::take(object);
    value.insert("type".to_owned(), kind);
    object.insert(
        "anyOf".to_owned(),
        serde_json::json!([value, {"type": "null"}]),
    );
    if let Some(description) = description {
        object.insert("description".to_owned(), description);
    }
}

/// Schema of a tool's arguments.
pub(crate) fn input<T: JsonSchema>() -> Arc<JsonObject> {
    Arc::new(build::<T>(
        SchemaSettings::draft2020_12().for_deserialize(),
        true,
    ))
}

/// Schema of a tool that takes the arguments of two types side by side.
pub(crate) fn inputs<A: JsonSchema, B: JsonSchema>() -> Arc<JsonObject> {
    with::<B>(input::<A>())
}

/// Adds the arguments of another type to a schema.
pub(crate) fn with<T: JsonSchema>(schema: Arc<JsonObject>) -> Arc<JsonObject> {
    let mut all = (*schema).clone();
    let more = input::<T>();
    if let Some(Value::Object(more)) = more.get("properties")
        && let Some(Value::Object(properties)) = all.get_mut("properties")
    {
        properties.extend(more.clone());
    }
    if let Some(Value::Array(more)) = more.get("required") {
        match all
            .entry("required")
            .or_insert_with(|| Value::Array(Vec::new()))
        {
            Value::Array(required) => required.extend(more.clone()),
            other => *other = Value::Array(more.clone()),
        }
    }
    Arc::new(all)
}

/// Schema of a tool's structured result.
pub(crate) fn output<T: JsonSchema>() -> Arc<JsonObject> {
    Arc::new(build::<T>(
        SchemaSettings::draft2020_12().for_serialize(),
        false,
    ))
}

/// Keeps names, types and limits of nested arguments and drops their descriptions, for
/// tools whose description refers to `create_simulation`. Its schema has them all.
pub(crate) fn brief(schema: Arc<JsonObject>) -> Arc<JsonObject> {
    fn strip(schema: &mut Value, keep: bool) {
        let Some(object) = schema.as_object_mut() else {
            return;
        };
        if !keep {
            object.remove("description");
        }
        if let Some(Value::Object(properties)) = object.get_mut("properties") {
            for property in properties.values_mut() {
                strip(property, false);
            }
        }
        if let Some(items) = object.get_mut("items") {
            strip(items, false);
        }
    }
    let mut schema = (*schema).clone();
    if let Some(Value::Object(properties)) = schema.get_mut("properties") {
        for property in properties.values_mut() {
            strip(property, true);
        }
    }
    Arc::new(schema)
}
