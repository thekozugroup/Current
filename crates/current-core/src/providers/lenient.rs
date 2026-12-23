//! A JSON reader for what models write instead of JSON.
//!
//! Beyond the standard it takes comments, trailing commas, single quotes, bare keys,
//! `True`/`False`/`None`, `+0.5`, raw line breaks in strings, stray quotes inside
//! strings, and objects that stop half way. Work is limited in proportion to the length
//! of the text, so no reply can keep a thread busy.

use serde_json::{Map, Number, Value};

/// Deepest nesting read. Nothing Current asks for goes past four.
const MAX_DEPTH: usize = 32;
/// Characters the reader may look at, for each character of text.
const EFFORT: usize = 64;
/// Characters the reader may look at in all, about a second of work at worst.
const MAX_EFFORT: usize = 32 * 1024 * 1024;

fn effort(text: &str) -> usize {
    (text.len().saturating_mul(EFFORT).saturating_add(1024)).min(MAX_EFFORT)
}

/// Objects found in a text.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Found {
    /// Complete ones, with the length of their source.
    pub complete: Vec<(usize, Value)>,
    /// What there is of an object that the text ends inside. Its unfinished last value
    /// is left out.
    pub cut: Option<Value>,
}

/// Finds every outermost object in a text, in order.
pub(super) fn objects(text: &str) -> Found {
    let mut reader = Reader {
        text,
        at: 0,
        cut: false,
        effort: effort(text),
    };
    let mut found = Found::default();
    let mut from = 0;
    while let Some(start) = text
        .get(from..)
        .and_then(|rest| rest.find('{'))
        .map(|offset| from + offset)
    {
        if reader.effort == 0 {
            break;
        }
        (reader.at, reader.cut) = (start, false);
        match reader.value(0) {
            Some(value) if reader.cut => {
                let useful = value.as_object().is_some_and(|object| !object.is_empty());
                if found.cut.is_none() && useful {
                    found.cut = Some(value);
                }
                from = start + 1;
            }
            Some(value) => {
                found.complete.push((reader.at - start, value));
                from = reader.at;
            }
            // A brace in prose must not hide a later object.
            None => from = start + 1,
        }
    }
    found
}

/// Reads a text that is one object or list from start to end.
pub(super) fn whole(text: &str) -> Option<Value> {
    let text = text.trim();
    let mut reader = Reader {
        text,
        at: 0,
        cut: false,
        effort: effort(text),
    };
    let value = text.starts_with(['{', '[']).then(|| reader.value(0))??;
    reader.space();
    (reader.at == text.len() && !reader.cut).then_some(value)
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    /// The text ended inside a value.
    cut: bool,
    effort: usize,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        self.text.get(self.at..).unwrap_or_default()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn next(&mut self) -> Option<char> {
        self.effort = self.effort.checked_sub(1)?;
        let c = self.peek()?;
        self.at += c.len_utf8();
        Some(c)
    }

    fn eat(&mut self, wanted: &str) -> bool {
        let found = self.rest().starts_with(wanted);
        if found {
            self.at += wanted.len();
        }
        found
    }

    /// Skips white space and comments.
    fn space(&mut self) {
        loop {
            while self.peek().is_some_and(char::is_whitespace) {
                if self.next().is_none() {
                    return;
                }
            }
            let end = if self.rest().starts_with("//") {
                "\n"
            } else if self.rest().starts_with("/*") {
                "*/"
            } else {
                return;
            };
            let length = self
                .rest()
                .find(end)
                .map_or(self.rest().len(), |offset| offset + end.len());
            self.effort = self.effort.saturating_sub(length);
            self.at += length;
        }
    }

    /// Reads a value. `None` when there is none here. Sets `cut` when the text ends first.
    fn value(&mut self, depth: usize) -> Option<Value> {
        self.space();
        match self.peek()? {
            '{' if depth < MAX_DEPTH => self.object(depth),
            '[' if depth < MAX_DEPTH => self.list(depth),
            '"' | '\'' => self.string().map(Value::String),
            '0'..='9' | '+' | '-' | '.' => self.number(),
            _ => self.word(),
        }
    }

    fn object(&mut self, depth: usize) -> Option<Value> {
        let mut object = Map::new();
        self.next()?;
        loop {
            self.space();
            let key = match self.peek() {
                None => return self.unfinished(Value::Object(object)),
                Some('}') => {
                    self.next()?;
                    return Some(Value::Object(object));
                }
                Some('"' | '\'') => self.string(),
                Some(c) if c.is_alphabetic() || c == '_' => Some(self.bare()),
                Some(_) => return None,
            };
            if self.cut {
                return Some(Value::Object(object));
            }
            let key = key?;
            self.space();
            if self.peek().is_none() {
                return self.unfinished(Value::Object(object));
            }
            if !self.eat(":") {
                return None;
            }
            self.space();
            if self.peek().is_none() {
                return self.unfinished(Value::Object(object));
            }
            let value = self.value(depth + 1);
            if self.cut {
                // A list or object that stops half way still holds its finished parts.
                if let Some(value @ (Value::Object(_) | Value::Array(_))) = value {
                    object.insert(key, value);
                }
                return Some(Value::Object(object));
            }
            object.insert(key, value?);
            self.space();
            match self.peek() {
                Some('}') | None => {}
                Some(',') => {
                    self.next()?;
                }
                Some(_) => return None,
            }
        }
    }

    fn list(&mut self, depth: usize) -> Option<Value> {
        let mut items = Vec::new();
        self.next()?;
        loop {
            self.space();
            match self.peek() {
                None => return self.unfinished(Value::Array(items)),
                Some(']') => {
                    self.next()?;
                    return Some(Value::Array(items));
                }
                Some(_) => {}
            }
            let item = self.value(depth + 1);
            if self.cut {
                // An item that stops half way is no item.
                return Some(Value::Array(items));
            }
            items.push(item?);
            self.space();
            match self.peek() {
                Some(']') | None => {}
                Some(',') => {
                    self.next()?;
                }
                Some(_) => return None,
            }
        }
    }

    fn unfinished(&mut self, value: Value) -> Option<Value> {
        self.cut = true;
        Some(value)
    }

    /// Reads a quoted string. A quote inside it does not end it unless what follows
    /// could follow a string.
    fn string(&mut self) -> Option<String> {
        let quote = self.next()?;
        let mut out = String::new();
        loop {
            let Some(c) = self.next() else {
                self.cut = self.at >= self.text.len();
                return None;
            };
            match c {
                '\\' => match self.next() {
                    None => {
                        self.cut = self.at >= self.text.len();
                        return None;
                    }
                    Some('n') => out.push('\n'),
                    Some('t') => out.push(' '),
                    Some('r' | 'b' | 'f') => {}
                    Some('u') => out.push(self.escaped()?),
                    Some(other) => out.push(other),
                },
                '\t' => out.push(' '),
                '\r' => {}
                c if c == quote && self.ends_here() => return Some(out),
                c => out.push(c),
            }
        }
    }

    fn ends_here(&self) -> bool {
        let rest = self.rest().trim_start();
        rest.is_empty()
            || rest.starts_with([',', '}', ']', ':'])
            || rest.starts_with("//")
            || rest.starts_with("/*")
    }

    /// The character of a `\uXXXX` escape, which may take two of them.
    fn escaped(&mut self) -> Option<char> {
        let first = self.hex()?;
        if !(0xD800..0xDC00).contains(&first) {
            return Some(char::from_u32(first).unwrap_or('\u{FFFD}'));
        }
        if !self.eat("\\u") {
            return Some('\u{FFFD}');
        }
        let second = self.hex()?;
        let joined = second
            .checked_sub(0xDC00)
            .filter(|low| *low < 0x400)
            .map(|low| 0x10000 + ((first - 0xD800) << 10) + low);
        Some(joined.and_then(char::from_u32).unwrap_or('\u{FFFD}'))
    }

    fn hex(&mut self) -> Option<u32> {
        let mut value = 0;
        for _ in 0..4 {
            let Some(c) = self.next() else {
                self.cut = self.at >= self.text.len();
                return None;
            };
            value = value * 16 + c.to_digit(16)?;
        }
        Some(value)
    }

    fn number(&mut self) -> Option<Value> {
        let length = self
            .rest()
            .find(|c: char| !matches!(c, '0'..='9' | '+' | '-' | '.' | 'e' | 'E'))
            .unwrap_or(self.rest().len());
        let text = self.rest().get(..length)?.to_owned();
        self.effort = self.effort.saturating_sub(length);
        self.at += length;
        if self.at == self.text.len() {
            // More digits may have followed.
            self.cut = true;
            return None;
        }
        let text = text.trim_start_matches('+');
        if let Ok(whole) = text.parse::<i64>() {
            return Some(Value::from(whole));
        }
        Number::from_f64(text.parse().ok()?).map(Value::Number)
    }

    fn word(&mut self) -> Option<Value> {
        let value = match self.bare().as_str() {
            "true" | "True" | "TRUE" => Value::Bool(true),
            "false" | "False" | "FALSE" => Value::Bool(false),
            "null" | "None" | "NULL" | "undefined" | "NaN" => Value::Null,
            _ if self.at == self.text.len() => {
                self.cut = true;
                return None;
            }
            _ => return None,
        };
        Some(value)
    }

    fn bare(&mut self) -> String {
        let length = self
            .rest()
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '$')))
            .unwrap_or(self.rest().len());
        let word = self.rest().get(..length).unwrap_or_default().to_owned();
        self.effort = self.effort.saturating_sub(length);
        self.at += length;
        word
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn only(text: &str) -> Value {
        let found = objects(text);
        assert_eq!(found.complete.len(), 1, "{text}: {found:?}");
        found.complete[0].1.clone()
    }

    #[test]
    fn reads_what_models_write() {
        for (text, want) in [
            (
                "{\"a\": 1, // the first\n \"b\": 2}",
                json!({"a": 1, "b": 2}),
            ),
            ("{/* one */ \"a\": 1 /* two */}", json!({"a": 1})),
            (
                "{'a': 'it's fine', 'b': 'x'}",
                json!({"a": "it's fine", "b": "x"}),
            ),
            ("{a: 1, some_key: \"x\"}", json!({"a": 1, "some_key": "x"})),
            (
                "{\"a\": True, \"b\": False, \"c\": None}",
                json!({"a": true, "b": false, "c": null}),
            ),
            (
                "{\"a\": +0.5, \"b\": -.5, \"c\": 1e3,}",
                json!({"a": 0.5, "b": -0.5, "c": 1000.0}),
            ),
            ("{\"a\": [1, 2,], }", json!({"a": [1, 2]})),
            (
                "{\"a\": \"one\ntwo\tthree\"}",
                json!({"a": "one\ntwo three"}),
            ),
            (
                "{\"a\": \"she said \"no\" to me\"}",
                json!({"a": "she said \"no\" to me"}),
            ),
            (
                r#"{"a": "\u00e9 \ud83d\udc4d \\ \/ \""}"#,
                json!({"a": "é 👍 \\ / \""}),
            ),
            (
                "{\"url\": \"https://x.test/a\"}",
                json!({"url": "https://x.test/a"}),
            ),
        ] {
            assert_eq!(only(text), want, "{text}");
        }
    }

    #[test]
    fn a_cut_off_object_keeps_its_finished_parts() {
        for (text, want) in [
            ("{\"a\": 1, \"b\": \"cut o", Some(json!({"a": 1}))),
            ("{\"a\": 1, \"b\": 2", Some(json!({"a": 1}))),
            ("{\"a\": 1, \"b", Some(json!({"a": 1}))),
            ("{\"a\": 1, \"b\":", Some(json!({"a": 1}))),
            ("{\"a\": true, \"b\": tr", Some(json!({"a": true}))),
            (
                "{\"p\": [{\"n\": 1}, {\"n\": 2}, {\"n\"",
                Some(json!({"p": [{"n": 1}, {"n": 2}]})),
            ),
            ("{\"a\": \"cut o", None),
            ("{", None),
        ] {
            let found = objects(text);
            assert_eq!(found.cut, want, "{text}");
        }
    }

    #[test]
    fn agrees_with_the_standard_parser_on_valid_json() {
        let text = r#"{"a": [1, -2.5, "x\ny", {"b": null}], "c": {"d": false, "e": ""}}"#;
        assert_eq!(only(text), serde_json::from_str::<Value>(text).unwrap());
        assert_eq!(whole(text), serde_json::from_str(text).ok());
        assert_eq!(whole("{\"a\": 1} and more"), None);
    }

    #[test]
    fn hostile_text_costs_little() {
        // Eight times the text may take about eight times as long. Quadratic work would
        // take 64 times as long. A ratio of best times holds on a busy machine too.
        let time = |text: &str| {
            let runs = (0..3).map(|_| {
                let started = std::time::Instant::now();
                objects(text);
                started.elapsed()
            });
            runs.min().unwrap_or_default()
        };
        for (before, repeated) in [
            ("", "{"),
            ("", "{\""),
            ("", "{\"a\":"),
            ("", "{'"),
            ("", "{a:["),
            ("", "{/*"),
            ("{\"a\": \"", "\" "),
            ("{\"a\": 1 ", " "),
        ] {
            let text = |times: usize| format!("{before}{}", repeated.repeat(times));
            let short = time(&text(4_000)).max(std::time::Duration::from_millis(2));
            let long = time(&text(32_000));
            assert!(long < short * 25, "{repeated:?}: {short:?}, then {long:?}");
        }
        // Junk before an object does not hide it.
        assert_eq!(
            only(&format!("{} {{\"a\": 5}}", "{".repeat(20))),
            json!({"a": 5})
        );
    }
}
