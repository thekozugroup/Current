//! Reading agents' answers. Labels, numbers and near-misses are all accepted: a small
//! model that writes "Somewhat opposed" has still answered.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    model::{Answer, Emotion, Outcome, OutcomeKind},
    util::{clip, one_line, round_to},
};

/// Longest post kept.
const MAX_POST: usize = 600;

/// Stance labels from most against to most for.
pub(super) const STANCES: [(&str, f64); 7] = [
    ("strongly oppose", -1.0),
    ("oppose", -0.67),
    ("slightly oppose", -0.33),
    ("neutral", 0.0),
    ("slightly support", 0.33),
    ("support", 0.67),
    ("strongly support", 1.0),
];

/// Sentiment labels from most negative to most positive.
pub(super) const SENTIMENTS: [(&str, f64); 5] = [
    ("very negative", -1.0),
    ("negative", -0.5),
    ("mixed", 0.0),
    ("positive", 0.5),
    ("very positive", 1.0),
];

/// Label closest to a stance.
pub(super) fn stance_label(stance: f64) -> &'static str {
    STANCES
        .iter()
        .min_by(|a, b| (a.1 - stance).abs().total_cmp(&(b.1 - stance).abs()))
        .map_or("neutral", |label| label.0)
}

fn words(value: &Value) -> Option<String> {
    let text = value.as_str()?;
    let text: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let text = one_line(&text);
    (!text.is_empty()).then_some(text)
}

/// A number, also when it comes as text such as `"0.5"` or `"7/10"`.
fn number(value: &Value) -> Option<f64> {
    let found = value.as_f64().or_else(|| {
        let text = value.as_str()?.trim();
        let end = text
            .find(|c: char| !matches!(c, '0'..='9' | '.' | '-' | '+'))
            .unwrap_or(text.len());
        text[..end].parse().ok()
    })?;
    found.is_finite().then_some(found)
}

/// Maps a number on an unknown scale to -1..1.
fn signed_unit(value: f64) -> f64 {
    let scaled = match value.abs() {
        v if v <= 1.0 => value,
        v if v <= 10.0 => value / 10.0,
        _ => value / 100.0,
    };
    round_to(scaled.clamp(-1.0, 1.0), 2)
}

fn has(text: &str, options: &[&str]) -> bool {
    options.iter().any(|option| text.contains(option))
}

pub(super) fn stance(value: &Value) -> Option<f64> {
    if let Some(number) = number(value) {
        return Some(signed_unit(number));
    }
    let text = words(value)?;
    if has(
        &text,
        &[
            "neutral",
            "neither",
            "unsure",
            "undecided",
            "mixed",
            "no opinion",
        ],
    ) {
        return Some(0.0);
    }
    // "disagree" contains "agree", so the negative side goes first.
    let sign = if has(&text, &["oppos", "against", "disagree", "reject"]) {
        -1.0
    } else if has(&text, &["support", "favo", "agree", "accept"]) {
        1.0
    } else {
        return None;
    };
    let strength = if has(&text, &["strong", "very", "fully", "completely"]) {
        1.0
    } else if has(&text, &["slight", "somewhat", "lean", "mild", "partly"]) {
        0.33
    } else {
        0.67
    };
    Some(sign * strength)
}

pub(super) fn sentiment(value: &Value) -> Option<f64> {
    if let Some(number) = number(value) {
        return Some(signed_unit(number));
    }
    let text = words(value)?;
    let strength = if has(&text, &["very", "strong", "extreme"]) {
        1.0
    } else {
        0.5
    };
    if has(&text, &["mixed", "neutral"]) {
        Some(0.0)
    } else if text.contains("negative") {
        Some(-strength)
    } else if text.contains("positive") {
        Some(strength)
    } else {
        None
    }
}

pub(super) fn confidence(value: &Value) -> Option<f64> {
    if let Some(number) = number(value) {
        return Some(signed_unit(number).abs());
    }
    let text = words(value)?;
    if has(&text, &["high", "very", "certain"]) {
        Some(0.85)
    } else if has(&text, &["medium", "moderate", "fairly"]) {
        Some(0.5)
    } else if has(&text, &["low", "not sure", "unsure"]) {
        Some(0.25)
    } else {
        None
    }
}

pub(super) fn emotion(value: &Value) -> Option<Emotion> {
    let text = words(value)?;
    if let Some(found) = Emotion::ALL
        .into_iter()
        .find(|emotion| text.contains(emotion.as_str()))
    {
        return Some(found);
    }
    // Words outside the list that models reach for.
    let synonyms: [(&[&str], Emotion); 7] = [
        (
            &["excite", "thrill", "happy", "delight"],
            Emotion::Enthusiastic,
        ),
        (
            &["optimis", "relie", "content", "satisf", "pleased"],
            Emotion::Hopeful,
        ),
        (&["interest", "intrigu", "surprise"], Emotion::Curious),
        (
            &["sceptic", "doubt", "cautious", "suspicio", "wary"],
            Emotion::Skeptical,
        ),
        (
            &["worr", "concern", "nervous", "afraid", "fear", "uneasy"],
            Emotion::Anxious,
        ),
        (
            &["annoy", "disappoint", "irritat", "upset", "resign"],
            Emotion::Frustrated,
        ),
        (&["furious", "outrag", "anger"], Emotion::Angry),
    ];
    synonyms
        .into_iter()
        .find(|(names, _)| has(&text, names))
        .map(|(_, emotion)| emotion)
}

/// Text of a key, tidied. Placeholders and empty values count as missing.
pub(super) fn text(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    let bare = text.trim_matches(['"', '.', '-', ' ']).to_lowercase();
    if matches!(
        bare.as_str(),
        "" | "none" | "null" | "n/a" | "na" | "empty" | "..." | "…"
    ) {
        return None;
    }
    Some(clip(text, MAX_POST))
}

fn normal(text: &str) -> String {
    words(&Value::String(text.to_owned())).unwrap_or_default()
}

/// Matches an answer to one of the options and returns that option's own text.
pub(super) fn choice(value: &Value, options: &[String]) -> Option<String> {
    let given = match value {
        Value::String(text) => normal(text),
        Value::Number(number) => normal(&number.to_string()),
        Value::Bool(true) => "yes".to_owned(),
        Value::Bool(false) => "no".to_owned(),
        // Some models return a list with the one option in it.
        Value::Array(items) if items.len() == 1 => return choice(&items[0], options),
        _ => return None,
    };
    if given.is_empty() {
        return None;
    }
    if let Some(exact) = options.iter().find(|option| normal(option) == given) {
        return Some(exact.clone());
    }
    let padded = format!(" {given} ");
    // "Yes, keep shopping there" contains "keep shopping there". The longest match wins,
    // so "not support" is not read as "support".
    let contained = options
        .iter()
        .filter(|option| {
            let option = normal(option);
            !option.is_empty() && padded.contains(&format!(" {option} "))
        })
        .max_by_key(|option| option.len());
    if let Some(option) = contained {
        return Some(option.clone());
    }
    // A shortened option counts when it fits only one.
    let mut shortened = options
        .iter()
        .filter(|option| given.len() >= 3 && format!(" {} ", normal(option)).contains(&padded));
    match (shortened.next(), shortened.next()) {
        (Some(option), None) => Some(option.clone()),
        _ => None,
    }
}

/// Answers to `choice` and `scale` outcomes, from the keys `q1`, `q2` and so on.
pub(super) fn answers(value: &Value, outcomes: &[Outcome]) -> BTreeMap<String, Answer> {
    let mut found = BTreeMap::new();
    for (index, outcome) in outcomes.iter().enumerate() {
        let given = &value[format!("q{}", index + 1)];
        let answer = match outcome.kind {
            OutcomeKind::Choice => choice(given, &outcome.options).map(Answer::Choice),
            OutcomeKind::Scale => {
                let (min, max) = outcome.range();
                number(given).map(|n| Answer::Scale(round_to(n.clamp(min, max), 1)))
            }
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
            let text = text(&value[format!("q{}", index + 1)])?;
            Some((outcome.id.clone(), text))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stance_reads_labels_numbers_and_near_misses() {
        for (label, value) in STANCES {
            assert_eq!(stance(&json!(label)), Some(value));
            assert_eq!(stance(&json!(label.to_uppercase())), Some(value));
        }
        for (given, want) in [
            (json!("Somewhat opposed"), Some(-0.33)),
            (json!("strongly_support"), Some(1.0)),
            (json!("I disagree"), Some(-0.67)),
            (json!("neither support nor oppose"), Some(0.0)),
            (json!(0.4), Some(0.4)),
            (json!("-0.4"), Some(-0.4)),
            (json!(-7), Some(-0.7)),
            (json!("banana"), None),
            (json!(null), None),
        ] {
            assert_eq!(stance(&given), want, "{given}");
        }
        assert_eq!(stance_label(0.5), "slightly support");
        assert_eq!(stance_label(-0.9), "strongly oppose");
    }

    #[test]
    fn other_scales_read_labels() {
        for (label, value) in SENTIMENTS {
            assert_eq!(sentiment(&json!(label)), Some(value));
        }
        assert_eq!(confidence(&json!("High")), Some(0.85));
        assert_eq!(confidence(&json!(0.3)), Some(0.3));
        assert_eq!(emotion(&json!("Skeptical")), Some(Emotion::Skeptical));
        assert_eq!(emotion(&json!("worried")), Some(Emotion::Anxious));
        assert_eq!(emotion(&json!("purple")), None);
    }

    #[test]
    fn choices_match_loosely_but_not_wrongly() {
        let options = ["Keep shopping there", "Shop there less", "Switch stores"].map(String::from);
        let pick = |given: &str| choice(&json!(given), &options);
        assert_eq!(
            pick("keep shopping there.").as_deref(),
            Some("Keep shopping there")
        );
        assert_eq!(
            pick("I would switch stores").as_deref(),
            Some("Switch stores")
        );
        assert_eq!(pick("switch").as_deref(), Some("Switch stores"));
        // "there" fits two options.
        assert_eq!(pick("there"), None);
        assert_eq!(pick("maybe"), None);
        let both = ["Support", "Not support"].map(String::from);
        assert_eq!(
            choice(&json!("not support it"), &both).as_deref(),
            Some("Not support")
        );
        let yes = ["Yes", "No"].map(String::from);
        assert_eq!(choice(&json!(true), &yes).as_deref(), Some("Yes"));
    }

    #[test]
    fn scales_are_clamped_and_partial_answers_kept() {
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
        let read = answers(&json!({"q1": "14/10", "q2": "Z"}), &outcomes);
        assert_eq!(
            read,
            BTreeMap::from([("trust".to_owned(), Answer::Scale(10.0))])
        );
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
