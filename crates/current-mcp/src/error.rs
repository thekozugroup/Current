//! Tool failures. They reach the client as results with `isError: true`, written so
//! that the caller knows what to do next.

use current_core::{ApiError, ErrorCode, FieldError};

/// Why a tool call did not work.
#[derive(Debug)]
pub(crate) struct ToolError {
    message: String,
    fields: Vec<FieldError>,
    next: Option<String>,
}

impl ToolError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            fields: Vec::new(),
            next: None,
        }
    }

    /// Adds the step that gets the caller unstuck.
    pub(crate) fn next(mut self, step: impl Into<String>) -> Self {
        self.next = Some(step.into());
        self
    }

    /// Problems with named arguments.
    pub(crate) fn fields(fields: Vec<(String, String)>) -> Self {
        Self {
            message: "Some arguments need attention.".to_owned(),
            fields: fields
                .into_iter()
                .map(|(field, message)| FieldError { field, message })
                .collect(),
            next: Some("Fix these arguments and call the tool again.".to_owned()),
        }
    }

    pub(crate) fn field(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::fields(vec![(field.into(), message.into())])
    }

    pub(crate) fn text(&self) -> String {
        let mut text = format!("Error: {}", self.message);
        for field in &self.fields {
            text.push_str(&format!("\n- `{}`: {}", field.field, field.message));
        }
        if let Some(next) = &self.next {
            text.push_str(&format!("\n\nNext: {next}"));
        }
        text
    }
}

/// The core names inputs as the app's API does (`config.population.size`). Tools take
/// them flat and in snake case (`population.size`).
pub(crate) fn tool_field(field: &str) -> String {
    let field = field.strip_prefix("config.").unwrap_or(field);
    match field {
        "providerId" => return "provider".to_owned(),
        "spaceId" => return "space".to_owned(),
        _ => {}
    }
    let mut out = String::with_capacity(field.len() + 4);
    for c in field.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

impl From<ApiError> for ToolError {
    fn from(error: ApiError) -> Self {
        let next = match error.code {
            ErrorCode::Invalid => "Fix these arguments and call the tool again.",
            ErrorCode::NotFound => {
                "Check the id. list_simulations, list_spaces and list_providers show the ids that exist."
            }
            ErrorCode::Conflict => "Check the simulation's status with get_simulation.",
            ErrorCode::Provider => {
                "Check the provider's base URL, model and key, then try again. The key is read from the environment of this server."
            }
            ErrorCode::Storage => {
                "Check that the data folder exists and that this user can write to it."
            }
            ErrorCode::Internal => "Try again. If it keeps happening, restart the server.",
        };
        let fields: Vec<FieldError> = error
            .fields
            .into_iter()
            .map(|field| FieldError {
                field: tool_field(&field.field),
                message: field.message,
            })
            .collect();
        let message = if fields.is_empty() {
            error.message
        } else {
            "Some arguments need attention.".to_owned()
        };
        Self {
            message,
            fields,
            next: Some(next.to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_field_names_become_argument_names() {
        assert_eq!(tool_field("config.population.size"), "population.size");
        assert_eq!(tool_field("config.providerId"), "provider");
        assert_eq!(
            tool_field("config.outcomes[0].scaleMax"),
            "outcomes[0].scale_max"
        );
        assert_eq!(tool_field("apiKeyEnv"), "api_key_env");
    }
}
