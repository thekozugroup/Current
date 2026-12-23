//! Reading agents' answers: which key holds what, and what a value is. Matching words to
//! the allowed values is [`crate::matching`]'s work.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    matching,
    metrics::{decimals, to_decimals},
    model::{Answer, Emotion, Outcome, OutcomeKind},
    util::clip,
};

/// Longest post kept.
const MAX_POST: usize = 600;

/// Label closest to a stance.
pub(super) fn stance_label(stance: f64) -> &'static str {
    matching::STANCES
        .iter()
        .min_by(|a, b| (a.1 - stance).abs().total_cmp(&(b.1 - stance).abs()))
        .map_or("neutral", |label| label.0)
}

/// The text of an answer. A list around a single answer is a common slip.
fn word(value: &Value) -> Option<&str> {
    match value {
        Value::String(text) => Some(text),
        Value::Array(items) => match items.as_slice() {
            [only] => only.as_str(),
            _ => None,
        },
        _ => None,
    }
}

// Agents are shown labels for these four and never a scale of numbers, so a number is not
// an answer to any of them.

pub(super) fn stance(value: &Value) -> Option<f64> {
    matching::stance(word(value)?)
}

pub(super) fn sentiment(value: &Value) -> Option<f64> {
    matching::sentiment(word(value)?)
}

pub(super) fn confidence(value: &Value) -> Option<f64> {
    matching::confidence(word(value)?)
}

pub(super) fn emotion(value: &Value) -> Option<Emotion> {
    matching::emotion(word(value)?)
}

/// Text of a key, tidied. Placeholders and empty values count as missing.
pub(super) fn text(value: &Value) -> Option<String> {
    written(value).filter(|text| bare(text) != "none")
}

/// Free text that is not a placeholder. "None" can be one, or the answer to a question such
/// as "What worries you?".
fn written(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    let placeholder = matches!(
        bare(text).as_str(),
        "" | "null" | "n/a" | "na" | "empty" | "…"
    );
    (!placeholder).then(|| clip(text, MAX_POST))
}

fn bare(text: &str) -> String {
    text.trim_matches(['"', '.', '-', ' ']).to_lowercase()
}

/// Matches an answer to one of the options and returns that option's own text.
pub(super) fn choice(value: &Value, options: &[String]) -> Option<String> {
    let given = match value {
        Value::Number(number) => match number.as_f64() {
            Some(whole) if whole.fract() == 0.0 && whole.abs() < 1e15 => format!("{whole:.0}"),
            _ => number.to_string(),
        },
        Value::Bool(true) => "Yes".to_owned(),
        Value::Bool(false) => "No".to_owned(),
        other => word(other)?.to_owned(),
    };
    options.get(matching::option(&given, options)?).cloned()
}

fn scale(value: &Value, outcome: &Outcome) -> Option<f64> {
    let (min, max) = outcome.range();
    let number = match value.as_f64() {
        // Agents saw both ends, so a number outside them answers something else.
        Some(number) => (min..=max).contains(&number).then_some(number),
        None => matching::number(word(value)?, min, max),
    }?;
    Some(to_decimals(number, decimals(min, max)).clamp(min, max))
}

/// Answers to `choice` and `scale` outcomes, from the keys `q1`, `q2` and so on. An answer
/// that fits nothing is left out.
pub(super) fn answers(value: &Value, outcomes: &[Outcome]) -> BTreeMap<String, Answer> {
    let mut found = BTreeMap::new();
    for (index, outcome) in outcomes.iter().enumerate() {
        let given = &value[format!("q{}", index + 1)];
        let answer = match outcome.kind {
            OutcomeKind::Choice => choice(given, &outcome.options).map(Answer::Choice),
            OutcomeKind::Scale => scale(given, outcome).map(Answer::Scale),
            OutcomeKind::Open => None,
        };
        if let Some(answer) = answer {
            found.insert(outcome.id.clone(), answer);
        }
    }
    found
}

/// Answers to `open` outcomes, as `(outcome id, text)`.
pub(super) fn open_answers(value: &Value, outcomes: &[Outcome]) -> Vec<(String, String)> {
    outcomes
        .iter()
        .enumerate()
        .filter(|(_, outcome)| outcome.kind == OutcomeKind::Open)
        .filter_map(|(index, outcome)| {
            let text = written(&value[format!("q{}", index + 1)])?;
            Some((outcome.id.clone(), text))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_never_answer_a_question_about_labels() {
        for number in [
            json!(1),
            json!(2),
            json!(7),
            json!(0.4),
            json!(-7),
            json!(null),
        ] {
            assert_eq!(stance(&number), None, "{number}");
            assert_eq!(sentiment(&number), None, "{number}");
            assert_eq!(confidence(&number), None, "{number}");
            assert_eq!(emotion(&number), None, "{number}");
        }
        assert_eq!(stance(&json!(["support"])), Some(0.67));
        assert_eq!(stance(&json!(["support", "oppose"])), None);
        assert_eq!(stance_label(0.5), "slightly support");
        assert_eq!(stance_label(-0.9), "strongly oppose");
    }

    #[test]
    fn choices_come_as_text_booleans_numbers_and_lists() {
        let pick = |given: Value, options: &[&str]| {
            let options: Vec<String> = options.iter().map(|o| (*o).to_owned()).collect();
            choice(&given, &options)
        };
        assert_eq!(
            pick(json!("-10%"), &["+10%", "-10%"]).as_deref(),
            Some("-10%")
        );
        assert_eq!(pick(json!(true), &["Yes", "No"]).as_deref(), Some("Yes"));
        assert_eq!(pick(json!(false), &["Yes", "No"]).as_deref(), Some("No"));
        assert_eq!(pick(json!(true), &["Stay", "Go"]), None);
        assert_eq!(pick(json!(2.0), &["1", "2"]).as_deref(), Some("2"));
        assert_eq!(pick(json!(2), &["Yes", "No"]), None);
        assert_eq!(pick(json!(["No"]), &["Yes", "No"]).as_deref(), Some("No"));
        assert_eq!(pick(json!(["Yes", "No"]), &["Yes", "No"]), None);
        assert_eq!(pick(json!({"answer": "No"}), &["Yes", "No"]), None);
    }

    #[test]
    fn scales_take_only_what_was_on_offer() {
        let outcomes = [
            Outcome {
                id: "trust".into(),
                kind: OutcomeKind::Scale,
                ..Outcome::default()
            },
            Outcome {
                id: "act".into(),
                options: vec!["A".into(), "B".into()],
                ..Outcome::default()
            },
        ];
        let read = |q1: Value| answers(&json!({"q1": q1, "q2": "Z"}), &outcomes);
        let trust = |value| BTreeMap::from([("trust".to_owned(), Answer::Scale(value))]);
        assert_eq!(read(json!(7)), trust(7.0));
        assert_eq!(read(json!("7/10")), trust(7.0));
        for outside in [
            json!(-5),
            json!(40),
            json!("14/10"),
            json!("1,000"),
            json!("lots"),
        ] {
            assert_eq!(read(outside.clone()), BTreeMap::new(), "{outside}");
        }
    }

    #[test]
    fn a_narrow_scale_keeps_two_decimals() {
        let read = |max: f64, value: f64| {
            let outcome = Outcome {
                kind: OutcomeKind::Scale,
                scale_min: Some(0.0),
                scale_max: Some(max),
                ..Outcome::default()
            };
            scale(&json!(value), &outcome)
        };
        assert_eq!(read(1.0, 0.456), Some(0.46));
        assert_eq!(read(10.0, 4.56), Some(4.6));
    }

    #[test]
    fn none_answers_an_open_question() {
        let outcomes = [Outcome {
            id: "worry".into(),
            kind: OutcomeKind::Open,
            ..Outcome::default()
        }];
        let read = |text: &str| open_answers(&json!({"q1": text}), &outcomes);
        assert_eq!(read(" None. "), [("worry".to_owned(), "None.".to_owned())]);
        for empty in ["", "...", "…", "null", "n/a"] {
            assert_eq!(read(empty), [], "{empty}");
        }
    }

    #[test]
    fn placeholders_are_not_text() {
        assert_eq!(text(&json!(" none ")), None);
        assert_eq!(text(&json!("...")), None);
        assert_eq!(
            text(&json!(" Fine by me. ")).as_deref(),
            Some("Fine by me.")
        );
    }
}
