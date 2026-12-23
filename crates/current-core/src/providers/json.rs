//! Getting a usable JSON object out of whatever a model writes.
//!
//! Small models wrap JSON in prose, fences or thinking tags, leave trailing commas and
//! put raw line breaks in strings. [`candidates`] finds every object worth trying, and
//! [`ask`] sends one repair request when none of them has the expected shape.

use serde_json::Value;

use super::{ChatRequest, ModelClient, ProviderError, Role};
use crate::{
    model::Usage,
    util::{clip, one_line},
};

/// Reply limit for a second try after the first one was cut off.
const RAISED_LIMIT: u32 = 16_000;

/// Why a step produced nothing.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AskError {
    /// The endpoint failed.
    #[error(transparent)]
    Provider(#[from] ProviderError),
    /// The model replied, but not with the JSON that was asked for, twice.
    #[error(
        "The model did not return the format Current asked for ({reason}). A larger model usually fixes this."
    )]
    Unusable {
        /// What was wrong with the last reply.
        reason: String,
    },
}

/// Sends a request and reads the reply with `read`. When no JSON in the reply is
/// accepted, asks once more and says what was wrong.
pub async fn ask<T>(
    client: &dyn ModelClient,
    mut request: ChatRequest,
    usage: &mut Usage,
    read: impl Fn(&Value) -> Result<T, String>,
) -> Result<T, AskError> {
    request.json = true;
    let first = client.chat(&request).await?;
    first.add_to(usage);
    let reason = match read_reply(&first.text, &read) {
        Ok(value) => return Ok(value),
        Err(reason) => reason,
    };

    if first.truncated && request.max_tokens < RAISED_LIMIT {
        // Repeating the cut-off text would not help. Give the model room instead.
        request.max_tokens = RAISED_LIMIT;
    } else {
        let shown = clip(&first.text, 1500);
        if !shown.is_empty() {
            request.turns.push((Role::Assistant, shown));
            request.turns.push((
                Role::User,
                format!(
                    "That reply could not be used: {reason}. Send the answer again as one JSON object with the keys described above. No other text."
                ),
            ));
        }
    }
    let second = client.chat(&request).await?;
    second.add_to(usage);
    read_reply(&second.text, &read).map_err(|reason| AskError::Unusable { reason })
}

fn read_reply<T>(text: &str, read: impl Fn(&Value) -> Result<T, String>) -> Result<T, String> {
    let mut reason = "it had no JSON object in it".to_owned();
    for (index, value) in candidates(text).iter().enumerate() {
        match read(value) {
            Ok(result) => return Ok(result),
            // The first candidate is the likeliest, so its problem is the one to report.
            Err(problem) if index == 0 => reason = one_line(&problem),
            Err(_) => {}
        }
    }
    Err(reason)
}

/// Every JSON object in the text, most likely first.
pub fn candidates(text: &str) -> Vec<Value> {
    let text = strip_thinking(text);
    let mut found = Vec::new();
    let mut add = |piece: &str| {
        if let Some(value) = parse_lenient(piece) {
            // `[{...}]` around a single answer is a common slip.
            let value = match value {
                Value::Array(mut items) if items.len() == 1 && items[0].is_object() => {
                    items.remove(0)
                }
                other => other,
            };
            if (value.is_object() || value.is_array()) && !found.contains(&value) {
                found.push(value);
            }
        }
    };
    add(&text);
    // The last fence is usually the final answer; earlier ones are drafts.
    let fences: Vec<&str> = text.split("```").skip(1).step_by(2).collect();
    for fence in fences.iter().rev() {
        add(fence.trim_start_matches(|c: char| c.is_ascii_alphabetic()));
    }
    let mut objects = balanced_objects(&text);
    objects.sort_by_key(|piece| std::cmp::Reverse(piece.len()));
    for piece in objects {
        add(piece);
    }
    found
}

/// Removes `<think>` blocks, including one that was opened by the chat template.
fn strip_thinking(text: &str) -> String {
    let mut text = text.to_owned();
    for tag in ["think", "thinking", "reasoning"] {
        let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
        while let Some(end) = text.find(&close) {
            let start = text[..end].find(&open).unwrap_or(0);
            text.replace_range(start..end + close.len(), "");
        }
    }
    text.trim().to_owned()
}

/// Top-level `{...}` spans, ignoring braces inside strings.
fn balanced_objects(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(start) = text[at..].find('{').map(|offset| at + offset) {
        let (mut depth, mut in_string, mut escaped) = (0usize, false, false);
        let mut end = None;
        for (index, byte) in bytes.iter().enumerate().skip(start) {
            match byte {
                _ if escaped => escaped = false,
                b'\\' if in_string => escaped = true,
                b'"' => in_string = !in_string,
                b'{' if !in_string => depth += 1,
                b'}' if !in_string => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(index + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        match end {
            Some(end) => {
                spans.push(&text[start..end]);
                at = end;
            }
            // An unbalanced brace in prose must not hide a later object.
            None => at = start + 1,
        }
    }
    spans
}

fn parse_lenient(text: &str) -> Option<Value> {
    let text = text.trim();
    if !text.starts_with(['{', '[']) {
        return None;
    }
    serde_json::from_str(text)
        .ok()
        .or_else(|| serde_json::from_str(&mend(text)).ok())
}

/// Fixes trailing commas, raw control characters in strings and `+0.5` numbers.
fn mend(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let (mut in_string, mut escaped) = (false, false);
    for (index, &c) in chars.iter().enumerate() {
        if in_string {
            match c {
                _ if escaped => {
                    escaped = false;
                    out.push(c);
                }
                '\\' => {
                    escaped = true;
                    out.push(c);
                }
                '"' => {
                    in_string = false;
                    out.push(c);
                }
                '\n' => out.push_str("\\n"),
                '\r' => {}
                '\t' => out.push(' '),
                _ => out.push(c),
            }
            continue;
        }
        let next = chars[index + 1..].iter().find(|c| !c.is_whitespace());
        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            ',' if matches!(next, Some('}' | ']')) => {}
            '+' if matches!(next, Some('0'..='9')) => {}
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn first(text: &str) -> Value {
        candidates(text).into_iter().next().unwrap()
    }

    #[test]
    fn finds_json_in_common_wrappings() {
        let want = json!({"a": 1});
        for text in [
            r#"{"a": 1}"#,
            "```json\n{\"a\": 1}\n```",
            "Sure! Here it is:\n```\n{\"a\": 1}\n```\nHope that helps.",
            r#"The answer is {"a": 1} as requested."#,
            r#"<think>maybe {"a": 2}</think>{"a": 1}"#,
            r#"maybe {"a": 2}</think> {"a": 1}"#,
            r#"[{"a": 1}]"#,
            r#"{"a": +1,}"#,
        ] {
            assert_eq!(first(text), want, "{text}");
        }
    }

    #[test]
    fn survives_braces_in_strings_and_prose() {
        assert_eq!(
            first(r#"Use {curly here. {"a": "b } c \" {"}"#),
            json!({"a": "b } c \" {"})
        );
        assert_eq!(first("{\"a\": \"one\ntwo\"}"), json!({"a": "one\ntwo"}));
        assert!(candidates("no json at all").is_empty());
        assert!(candidates("{\"a\": \"cut o").is_empty());
    }

    #[test]
    fn later_candidates_are_tried_when_the_first_has_the_wrong_shape() {
        let text = r#"Example: {"example": true, "padding": "long enough"} Answer: {"a": 5}"#;
        let read = |value: &Value| value["a"].as_i64().ok_or_else(|| "no \"a\"".to_owned());
        assert_eq!(read_reply(text, read), Ok(5));
    }
}
