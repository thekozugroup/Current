//! Getting a usable JSON object out of whatever a model writes.
//!
//! Small models wrap JSON in prose, fences or thinking tags, and write JSON that is not
//! quite JSON. [`candidates`] finds every object worth trying, and [`ask`] sends one
//! repair request when none of them has the expected shape.

use serde_json::Value;

use super::{ChatRequest, ModelClient, ProviderError, Role, lenient};
use crate::{
    model::Usage,
    util::{clip, curly, one_line},
};

/// Reply limit for a second try after the first one was cut off.
const RAISED_LIMIT: u32 = 16_000;

/// Why a step produced nothing.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub(crate) enum AskError {
    /// The endpoint failed.
    #[error(transparent)]
    Provider(#[from] ProviderError),
    /// The model replied, but not with the JSON that was asked for, twice.
    #[error("The model’s reply could not be used. A larger model usually fixes this.")]
    Unusable {
        /// What was wrong with the last reply, in the words that the model gets.
        reason: String,
    },
}

impl AskError {
    /// What stands behind the message, for the record in the data folder.
    pub(crate) fn detail(&self) -> Option<&str> {
        match self {
            Self::Provider(error) => error.detail(),
            Self::Unusable { reason } => Some(reason),
        }
    }
}

/// Which keys a request asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wanted {
    /// Every key the prompt describes.
    All,
    /// Only those the first reply left open.
    Open,
}

/// What a usable reply left open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Gap {
    /// What is missing or unclear, and what is allowed instead.
    pub reason: String,
    /// The keys to ask for again. Empty when the whole answer has to come again.
    pub keys: Vec<String>,
}

/// A reply that can be usable and still leave something open.
pub(crate) trait Reading: Sized {
    /// What is missing or unclear. `None` when all is clear.
    fn unclear(&self) -> Option<Gap>;
    /// Fills what this reply left open from a second one. What was clear stays.
    fn join(self, second: Self) -> Self;
}

/// A reply that is either usable or not.
struct Whole<T>(T);

impl<T> Reading for Whole<T> {
    fn unclear(&self) -> Option<Gap> {
        None
    }
    fn join(self, second: Self) -> Self {
        second
    }
}

/// Sends a request and reads the reply with `read`. When no JSON in the reply is
/// accepted, asks once more and says what was wrong.
pub(crate) async fn ask<T>(
    client: &dyn ModelClient,
    request: ChatRequest,
    usage: &mut Usage,
    read: impl Fn(&Value) -> Result<T, String>,
) -> Result<T, AskError> {
    ask_until_clear(client, request, usage, |value, _| read(value).map(Whole))
        .await
        .map(|Whole(value)| value)
}

/// Like [`ask`], and also asks once more when the reply leaves something unclear, then
/// only for the keys that are open. What is still unclear after that stays open in the
/// result.
pub(crate) async fn ask_until_clear<T: Reading>(
    client: &dyn ModelClient,
    mut request: ChatRequest,
    usage: &mut Usage,
    read: impl Fn(&Value, Wanted) -> Result<T, String>,
) -> Result<T, AskError> {
    request.json = true;
    let first = client.chat(&request).await?;
    first.add_to(usage);
    let more_room = first.truncated && request.max_tokens < RAISED_LIMIT;
    // A reply that ran out of room is asked for again in full, so its complete objects
    // count but not what is left of a cut-off one.
    let (kept, gap) = match read_reply(&first.text, !more_room, |value| read(value, Wanted::All)) {
        Ok(value) => match value.unclear() {
            None => return Ok(value),
            Some(gap) => (Some(value), gap),
        },
        Err(reason) => {
            let keys = Vec::new();
            (None, Gap { reason, keys })
        }
    };
    let mut wanted = Wanted::All;

    if more_room {
        // Repeating the cut-off text would not help. Give the model room instead.
        request.max_tokens = RAISED_LIMIT;
    } else {
        let shown = clip(&first.text, 1500);
        if !shown.is_empty() {
            request.turns.push((Role::Assistant, shown));
            let Gap { reason, keys } = gap;
            let again = if keys.is_empty() {
                format!(
                    "That reply could not be used: {reason}. Send the answer again as one JSON object with the keys described above. No other text."
                )
            } else {
                wanted = Wanted::Open;
                let keys: Vec<String> = keys.iter().map(|key| format!("\"{key}\"")).collect();
                format!(
                    "Part of that reply was missing or unclear: {reason}. The rest is fine. Send one JSON object with only {}. No other text.",
                    keys.join(", ")
                )
            };
            request.turns.push((Role::User, again));
        }
    }
    let second = match client.chat(&request).await {
        Ok(reply) => {
            reply.add_to(usage);
            read_reply(&reply.text, true, |value| read(value, wanted))
        }
        Err(error) if kept.is_none() => return Err(AskError::Provider(error)),
        Err(error) => Err(error.to_string()),
    };
    match (kept, second) {
        (Some(kept), Ok(second)) => Ok(kept.join(second)),
        (Some(kept), Err(_)) => Ok(kept),
        (None, Ok(second)) => Ok(second),
        // Better part of the first reply than nothing.
        (None, Err(reason)) => read_reply(&first.text, true, |value| read(value, Wanted::All))
            .map_err(|_| AskError::Unusable {
                reason: curly(&reason),
            }),
    }
}

fn read_reply<T>(
    text: &str,
    cut_too: bool,
    read: impl Fn(&Value) -> Result<T, String>,
) -> Result<T, String> {
    let mut reason = "it had no JSON object in it".to_owned();
    let (complete, cut) = found(text);
    let cut = cut.filter(|_| cut_too);
    for (index, value) in complete.iter().chain(&cut).enumerate() {
        match read(value) {
            Ok(result) => return Ok(result),
            // The first candidate is the likeliest, so its problem is the one to report.
            Err(problem) if index == 0 => reason = one_line(&problem),
            Err(_) => {}
        }
    }
    Err(reason)
}

/// Every JSON object in the text, most likely first. An object that the text ends inside
/// comes last, with the parts that were finished.
#[cfg(test)]
fn candidates(text: &str) -> Vec<Value> {
    let (mut complete, cut) = found(text);
    complete.extend(cut);
    complete
}

fn found(text: &str) -> (Vec<Value>, Option<Value>) {
    let text = strip_thinking(text);
    let mut complete = Vec::new();
    let mut add = |value: Value| {
        // `[{...}]` around a single answer is a common slip.
        let value = match value {
            Value::Array(mut items) if items.len() == 1 => match items.pop() {
                Some(item) if item.is_object() => item,
                item => Value::Array(item.into_iter().collect()),
            },
            other => other,
        };
        if (value.is_object() || value.is_array()) && !complete.contains(&value) {
            complete.push(value);
        }
    };
    let parse = |piece: &str| {
        let strict = serde_json::from_str(piece.trim()).ok();
        strict.or_else(|| lenient::whole(piece))
    };
    if let Some(value) = parse(&text) {
        add(value);
    }
    // The last fence is usually the final answer; earlier ones are drafts.
    let fences: Vec<&str> = text.split("```").skip(1).step_by(2).collect();
    for fence in fences.iter().rev().take(8) {
        if let Some(value) = parse(fence.trim_start_matches(|c: char| c.is_ascii_alphabetic())) {
            add(value);
        }
    }
    let mut objects = lenient::objects(&text);
    objects
        .complete
        .sort_by_key(|(length, _)| std::cmp::Reverse(*length));
    for (_, value) in objects.complete.into_iter().take(64) {
        add(value);
    }
    (complete, objects.cut)
}

/// Removes `<think>` blocks, including one that was opened by the chat template: a closing
/// tag without an opening one takes everything before it along.
fn strip_thinking(text: &str) -> String {
    const TAGS: [&str; 3] = ["think>", "thinking>", "reasoning>"];
    let mut kept = String::with_capacity(text.len());
    // Where each tag was first opened, in what is kept.
    let mut opened: [Option<usize>; 3] = [None; 3];
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        let (before, tag) = rest.split_at(at);
        kept.push_str(before);
        let name = tag.trim_start_matches('<');
        let brackets = tag.len() - name.len();
        // Of "<<think>" only the last bracket belongs to the tag.
        kept.push_str(tag.get(1..brackets).unwrap_or_default());
        let closing = name.strip_prefix('/');
        let found = TAGS
            .iter()
            .position(|tag| closing.unwrap_or(name).starts_with(tag));
        let Some(index) = found else {
            kept.push('<');
            rest = name;
            continue;
        };
        rest = closing
            .unwrap_or(name)
            .get(TAGS[index].len()..)
            .unwrap_or_default();
        if closing.is_none() {
            opened[index].get_or_insert(kept.len());
            kept.push('<');
            kept.push_str(TAGS[index]);
            continue;
        }
        kept.truncate(opened[index].unwrap_or(0));
        for start in &mut opened {
            start.take_if(|start| *start >= kept.len());
        }
    }
    kept.push_str(rest);
    kept.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::assert_grows_with_length;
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
    fn thinking_is_removed_in_one_pass() {
        for (text, kept) in [
            ("<think>a</think>b", "b"),
            ("a</think>b", "b"),
            ("x <think>a</think> y <think>b</think> z", "x  y  z"),
            ("<think>a<think>b</think>c", "c"),
            ("<think>a</think>b</think>c", "c"),
            ("<thinking>a</thinking>b<reasoning>c</reasoning>d", "bd"),
            ("k<think>a<reasoning>b</think>c</reasoning>d", "d"),
            ("<<think>a</think>b", "<b"),
            ("1 < 2 and </b> <think>open", "1 < 2 and </b> <think>open"),
            ("a <", "a <"),
            ("</think>", ""),
        ] {
            assert_eq!(strip_thinking(text), kept, "{text}");
        }
        for (part, kept) in [("</think>", 0), ("<", 1)] {
            let text = |length: usize| part.repeat(length / part.len());
            assert_grows_with_length(part, &text(250_000), &text(2_000_000), |text| {
                assert_eq!(strip_thinking(text).len(), text.len() * kept);
            });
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
        assert_eq!(read_reply(text, false, read), Ok(5));
    }
}
