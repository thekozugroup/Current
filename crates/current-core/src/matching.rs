//! Turning a model's words into one of the values it was offered.
//!
//! The order is always the same: the exact text, then ignoring case and punctuation,
//! then loosely. A loose match counts only when it fits exactly one candidate, on whole
//! words, and nothing near it says the opposite. Everything else is no answer. The
//! caller asks again or records it as missing, because a wrong reading is worse than
//! none.

use crate::{
    model::Emotion,
    util::{one_line, round_to},
};

/// Stance labels from most against to most for.
pub(crate) const STANCES: [(&str, f64); 7] = [
    ("strongly oppose", -1.0),
    ("oppose", -0.67),
    ("slightly oppose", -0.33),
    ("neutral", 0.0),
    ("slightly support", 0.33),
    ("support", 0.67),
    ("strongly support", 1.0),
];

/// Sentiment labels from most negative to most positive.
pub(crate) const SENTIMENTS: [(&str, f64); 5] = [
    ("very negative", -1.0),
    ("negative", -0.5),
    ("mixed", 0.0),
    ("positive", 0.5),
    ("very positive", 1.0),
];

/// Confidence labels from least to most sure.
pub(crate) const CONFIDENCES: [(&str, f64); 3] = [("low", 0.25), ("medium", 0.5), ("high", 0.85)];

/// Longest text read as a stance or a feeling. Anything longer is a story, and the
/// words in a story can be about someone else.
const MAX_LABEL_WORDS: usize = 9;

/// Words that turn what follows them around.
const NEGATORS: &[&str] = &[
    "not",
    "never",
    "no",
    "nor",
    "neither",
    "none",
    "nothing",
    "nobody",
    "without",
    "hardly",
    "barely",
    "scarcely",
    "refuse",
    "refusing",
    "avoid",
    "against",
    "instead",
    "rather",
    "unable",
    "unwilling",
    "unlikely",
    "doubt",
    "stop",
    "except",
    "anything",
    "far",
    "nowhere",
    "fail",
    "less",
    "nope",
    "non",
];
/// Words that turn around what came before them in the same clause.
const LATE_NEGATORS: &[&str] = &["not", "never", "hardly"];
/// Words that start a new thought, so a negation does not reach past them.
const BREAKS: &[&str] = &[
    "because", "but", "however", "although", "though", "since", "as", "so", "if", "unless",
    "while", "until",
];
const SUBJECTS: &[&str] = &[
    "i", "id", "ill", "im", "ive", "we", "wed", "well", "my", "it", "its",
];
/// Words that carry too little to identify an option on their own.
const FILLERS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "but", "by", "do", "for", "from", "i", "if", "in",
    "is", "it", "me", "my", "of", "on", "or", "so", "that", "the", "them", "then", "there", "they",
    "this", "to", "we", "will", "with", "would", "you",
];
/// What may follow the option "No" when it is an answer. "No idea" and "no way to tell"
/// are not answers.
const AFTER_NO: &[&str] = &[
    "i",
    "id",
    "im",
    "we",
    "it",
    "its",
    "this",
    "that",
    "the",
    "thanks",
    "thank",
    "never",
    "definitely",
    "absolutely",
    "not",
    "really",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Break {
    /// Directly after the token before.
    None,
    /// A comma, a dash or a bracket.
    Soft,
    /// A colon or a question mark.
    Label,
    /// The end of a sentence.
    Hard,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    text: String,
    /// Punctuation between this token and the one before.
    before: Break,
    /// A sign such as `+` or `%`, which changes what the neighbouring value means.
    sign: bool,
}

fn is_currency(c: char) -> bool {
    matches!(c, '$' | '¢' | '£' | '¤' | '¥' | '\u{20A0}'..='\u{20CF}')
}

fn is_sign(c: char) -> bool {
    is_currency(c)
        || matches!(
            c,
            '+' | '-'
                | '−'
                | '%'
                | '‰'
                | '#'
                | '/'
                | '\\'
                | '<'
                | '>'
                | '='
                | '~'
                | '&'
                | '@'
                | '^'
                | '|'
                | '°'
                | '±'
                | '×'
                | '÷'
                | '≈'
                | '≠'
                | '≤'
                | '≥'
        )
}

/// Splits text into words, numbers and symbols. Case, quotes and punctuation go; signs,
/// currency and emoji stay, because options may differ in nothing else.
fn tokens(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text
        .chars()
        .map(|c| match c {
            '’' | '‘' | 'ʼ' => '\'',
            other => other,
        })
        // Variation selectors, joiners and skin tones do not change what an emoji says.
        .filter(|c| !matches!(c, '\u{FE0E}' | '\u{FE0F}' | '\u{200B}'..='\u{200D}' | '\u{1F3FB}'..='\u{1F3FF}'))
        .collect();
    let at = |index: usize| chars.get(index).copied();
    let digit = |index: Option<usize>| index.and_then(at).is_some_and(|c| c.is_numeric());
    let mut out: Vec<Token> = Vec::new();
    let mut gap = Break::None;
    let mut index = 0;
    while let Some(c) = at(index) {
        let previous = index.checked_sub(1).and_then(at);
        if c.is_alphanumeric() {
            let mut word = String::new();
            while let Some(c) = at(index) {
                let inside_number = digit(index.checked_sub(1)) && digit(Some(index + 1));
                let thousands = c == ','
                    && inside_number
                    && digit(Some(index + 2))
                    && digit(Some(index + 3))
                    && !digit(Some(index + 4));
                if c.is_alphanumeric() || (c == '.' && inside_number) {
                    word.extend(c.to_lowercase());
                } else if !(thousands
                    || (c == '\'' && at(index + 1).is_some_and(char::is_alphanumeric)))
                {
                    break;
                } else if c == '\'' {
                    word.push('\'');
                }
                index += 1;
            }
            push_word(&mut out, &word, gap);
            gap = Break::None;
            continue;
        }
        index += 1;
        let next = at(index);
        let dash = matches!(c, '-' | '−' | '–' | '—');
        let symbol = if dash {
            // A minus sits in front of a value ("-10%") or behind a grade ("B-"). Any
            // other dash is punctuation.
            let leads = previous.is_none_or(|p| !p.is_alphanumeric())
                && next.is_some_and(|n| n.is_numeric() || is_currency(n));
            let trails = c == '-'
                && previous.is_some_and(char::is_alphanumeric)
                && next.is_none_or(|n| !n.is_alphanumeric() && n != '-');
            leads || trails
        } else {
            is_sign(c) || (!c.is_ascii() && !c.is_whitespace() && !is_punctuation(c))
        };
        if symbol {
            out.push(Token {
                text: if dash { '-' } else { c }.to_string(),
                before: gap,
                sign: is_sign(c) || dash,
            });
            gap = Break::None;
        } else {
            let this = match c {
                '.' | '!' | ';' | '\n' | '…' | '。' | '！' => Break::Hard,
                ':' | '?' | '？' | '：' => Break::Label,
                c if c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '*' | '_') => Break::None,
                '-' if previous.is_some_and(char::is_alphanumeric) => Break::None,
                _ => Break::Soft,
            };
            if this as u8 > gap as u8 {
                gap = this;
            }
        }
    }
    out
}

fn is_punctuation(c: char) -> bool {
    matches!(
        c,
        '“' | '”'
            | '„'
            | '«'
            | '»'
            | '‹'
            | '›'
            | '…'
            | '·'
            | '•'
            | '–'
            | '—'
            | '¿'
            | '¡'
            | '、'
            | '。'
            | '，'
            | '！'
            | '？'
            | '：'
            | '；'
            | '「'
            | '」'
            | '（'
            | '）'
            | '\u{A0}'
    )
}

/// Adds a word. A contracted "not" becomes a word of its own.
fn push_word(out: &mut Vec<Token>, word: &str, before: Break) {
    let plain: String = word.chars().filter(|c| *c != '\'').collect();
    let stem = match plain.as_str() {
        "cannot" | "cant" => Some("can"),
        "wont" => Some("will"),
        "dont" | "doesnt" | "didnt" | "isnt" | "arent" | "wasnt" | "werent" | "wouldnt"
        | "couldnt" | "shouldnt" | "hasnt" | "havent" | "hadnt" | "aint" | "neednt" | "mustnt" => {
            plain.strip_suffix("nt")
        }
        _ => None,
    };
    let mut push = |text: &str, before| {
        out.push(Token {
            text: text.to_owned(),
            before,
            sign: false,
        });
    };
    match stem {
        Some(stem) => {
            push(stem, before);
            push("not", Break::None);
        }
        None => push(&plain, before),
    }
}

fn is(token: &Token, words: &[&str]) -> bool {
    words.contains(&token.text.as_str())
}

/// Text of the token at a position. Empty outside the text.
fn word(text: &[Token], at: usize) -> &str {
    text.get(at).map_or("", |token| token.text.as_str())
}

/// Text of the token before a position.
fn word_before(text: &[Token], at: usize) -> &str {
    at.checked_sub(1).map_or("", |before| word(text, before))
}

/// Start positions of `needle` in `text`, comparing the tokens only.
fn runs(text: &[Token], needle: &[Token]) -> Vec<usize> {
    if needle.is_empty() || needle.len() > text.len() {
        return Vec::new();
    }
    text.windows(needle.len())
        .enumerate()
        .filter(|(_, window)| window.iter().zip(needle).all(|(a, b)| a.text == b.text))
        .map(|(at, _)| at)
        .collect()
}

/// Whether `text[start..end]` is turned around by a negation before or after it.
fn negated(text: &[Token], start: usize, end: usize) -> bool {
    // Backwards to the start of the clause. "I would never, ever switch" ends a clause on
    // the negation itself, which then still applies.
    let earlier = text
        .get(..start)
        .unwrap_or_default()
        .iter()
        .enumerate()
        .rev();
    for (before, previous) in earlier {
        let Some(token) = text.get(before + 1) else {
            break;
        };
        match token.before {
            Break::Hard | Break::Label => break,
            Break::Soft => {
                let whole_clause = before + 1 == start
                    && text
                        .get(end)
                        .is_none_or(|token| token.before != Break::None);
                if whole_clause || is(token, SUBJECTS) {
                    break;
                }
            }
            Break::None if is(previous, BREAKS) => break,
            Break::None => {}
        }
        // "No I would keep it" answers a question first.
        let interjection = previous.text == "no" && is(token, SUBJECTS);
        if is(previous, NEGATORS) && !interjection {
            return true;
        }
    }
    // Forwards: "Definitely not", "Switch stores? Never", "Switching is not for me".
    for (offset, token) in text.iter().enumerate().skip(end) {
        let first = offset == end;
        match token.before {
            Break::None => {}
            Break::Label if first => return is(token, NEGATORS),
            _ => return false,
        }
        if is(token, BREAKS) {
            return false;
        }
        if is(token, LATE_NEGATORS) || (first && token.text == "no") {
            return true;
        }
    }
    false
}

/// Whether a sign right beside `text[start..end]` makes it a different value: "C" in
/// "C++", "10" in "-10%".
fn altered(text: &[Token], start: usize, end: usize) -> bool {
    let touches = |token: Option<&Token>| token.is_some_and(|token| token.sign);
    touches(start.checked_sub(1).and_then(|at| text.get(at)))
        || text
            .get(end)
            .is_some_and(|token| token.sign && token.before == Break::None)
}

/// Removes a list marker such as "2)", "B." or "(3)" from the front.
fn without_marker(text: &str) -> Option<&str> {
    let text = text.trim_start();
    let inner = text.strip_prefix('(').unwrap_or(text);
    let end = inner.find([')', '.', ':'])?;
    let marker = inner.get(..end)?;
    let short = !marker.is_empty()
        && (marker.chars().all(|c| c.is_ascii_digit()) && marker.len() <= 2
            || marker.len() == 1 && marker.chars().all(|c| c.is_ascii_alphabetic()));
    let rest = inner.get(end + 1..)?;
    (short && rest.starts_with(char::is_whitespace)).then(|| rest.trim())
}

/// The one option equal to the text, ignoring case and punctuation.
fn same(text: &[Token], options: &[Vec<Token>]) -> Option<usize> {
    if text.is_empty() {
        return None;
    }
    only(options.iter().enumerate().filter(|(_, option)| {
        option.len() == text.len() && option.iter().zip(text).all(|(a, b)| a.text == b.text)
    }))
}

fn only<T>(mut found: impl Iterator<Item = (usize, T)>) -> Option<usize> {
    match (found.next(), found.next()) {
        (Some((index, _)), None) => Some(index),
        _ => None,
    }
}

/// Position of the option that the text names, or `None` when it names none, several, or
/// turns one down.
pub(crate) fn option(text: &str, options: &[String]) -> Option<usize> {
    let trimmed = one_line(text);
    if trimmed.is_empty() {
        return None;
    }
    if let Some(exact) = only(
        options
            .iter()
            .enumerate()
            .filter(|(_, option)| one_line(option) == trimmed),
    ) {
        return Some(exact);
    }
    let lower = trimmed.to_lowercase();
    if let Some(found) = only(
        options
            .iter()
            .enumerate()
            .filter(|(_, option)| one_line(option).to_lowercase() == lower),
    ) {
        return Some(found);
    }
    let choices: Vec<Vec<Token>> = options.iter().map(|option| tokens(option)).collect();
    // From the original, whose line breaks still separate sentences.
    let given = tokens(text);
    if let Some(found) = same(&given, &choices) {
        return Some(found);
    }
    if let Some(rest) = without_marker(&trimmed)
        && let Some(found) = same(&tokens(rest), &choices)
        // With options such as "2" and "No", "2) No" could mean either.
        && !choices.iter().any(|option| {
            option.len() == 1 && word(option, 0) == word(&given, 0)
        })
    {
        return Some(found);
    }
    mentioned(&given, &choices).or_else(|| shortened(&given, &choices))
}

/// Options named inside a longer answer. A mention inside a longer option's mention
/// belongs to the longer one, so "not support" does not also mention "support".
fn mentioned(given: &[Token], choices: &[Vec<Token>]) -> Option<usize> {
    let mut spans: Vec<(usize, usize, usize)> = Vec::new();
    for (index, choice) in choices.iter().enumerate() {
        spans.extend(
            runs(given, choice)
                .into_iter()
                .map(|start| (index, start, start + choice.len())),
        );
    }
    let covered = |&(index, start, end): &(usize, usize, usize)| {
        spans.iter().any(|&(other, from, to)| {
            other != index && from <= start && end <= to && to - from > end - start
        })
    };
    let mut fits: Vec<usize> = Vec::new();
    for span in spans.iter().filter(|span| !covered(span)) {
        let &(index, start, end) = span;
        // A sign or an unfinished "no ..." makes the whole answer unclear, not just this
        // mention, so it cannot settle on another option either.
        if altered(given, start, end) {
            return None;
        }
        let bare_no = choices
            .get(index)
            .is_some_and(|choice| choice.len() == 1 && word(choice, 0) == "no");
        if bare_no
            && given
                .get(end)
                .is_some_and(|next| next.before == Break::None && !is(next, AFTER_NO))
        {
            continue;
        }
        if !negated(given, start, end) && !fits.contains(&index) {
            fits.push(index);
        }
    }
    let [index] = fits[..] else {
        return None;
    };
    let chosen = choices.get(index)?;
    let count = |text: &[Token], wanted: &Token| {
        text.iter()
            .filter(|token| token.text == wanted.text)
            .count()
    };
    // "Yes, later" is not a plain "Yes" when "Yes, but later" is on offer.
    let leans_elsewhere = choices.iter().enumerate().any(|(other, choice)| {
        other != index
            && runs(choice, chosen).first().is_some_and(|start| {
                let own = *start..*start + chosen.len();
                choice.iter().enumerate().any(|(at, extra)| {
                    !own.contains(&at) && count(given, extra) > count(chosen, extra)
                })
            })
    });
    (!leans_elsewhere).then_some(index)
}

/// An option cut short: "switch" for "Switch stores".
fn shortened(given: &[Token], choices: &[Vec<Token>]) -> Option<usize> {
    let index = only(
        choices
            .iter()
            .enumerate()
            .filter(|(_, choice)| !runs(choice, given).is_empty()),
    )?;
    let choice = choices.get(index)?;
    let start = *runs(choice, given).first()?;
    let left: Vec<&Token> = choice
        .iter()
        .enumerate()
        .filter(|(at, _)| !(start..start + given.len()).contains(at))
        .map(|(_, token)| token)
        .collect();
    // What was left out must not change the meaning.
    let picture = given
        .iter()
        .all(|token| !token.sign && !token.text.contains(char::is_alphanumeric));
    let harmless = left.iter().all(|token| {
        (picture || !is(token, NEGATORS))
            && (!token.sign || token.text == "%" || token.text.chars().all(is_currency))
    });
    let telling = given
        .iter()
        .any(|token| !is(token, FILLERS) && !is(token, NEGATORS));
    // "A" for "Plan A" when the other option is "Plan B".
    let distinct = !given.iter().all(|token| is(token, NEGATORS))
        && left.iter().all(|token| {
            choices
                .iter()
                .all(|choice| choice.iter().any(|other| other.text == token.text))
        });
    (harmless && (telling || distinct)).then_some(index)
}

/// Pairs of options that an answer could not tell apart, as positions.
pub(crate) fn confusable(options: &[String]) -> Option<(usize, usize)> {
    let key = |option: &String| -> Vec<String> {
        let words: Vec<String> = tokens(option).into_iter().map(|token| token.text).collect();
        if words.is_empty() {
            vec![one_line(option).to_lowercase()]
        } else {
            words
        }
    };
    let keys: Vec<Vec<String>> = options.iter().map(key).collect();
    keys.iter().enumerate().find_map(|(second, key)| {
        keys.iter()
            .take(second)
            .position(|earlier| earlier == key)
            .map(|first| (first, second))
    })
}

/// Whether a statement states a factor's value: any number in it, or the whole value
/// when it has none.
pub(crate) fn mentions_value(statement: &str, value: &str) -> bool {
    outdated_value(statement, value, None)
}

/// Whether a statement states a part of the old value that the new one no longer has.
pub(crate) fn outdated_value(statement: &str, old: &str, new: Option<&str>) -> bool {
    let (statement, old) = (tokens(statement), tokens(old));
    let new = tokens(new.unwrap_or_default());
    let mut gone = amounts(&old);
    if gone.is_empty() {
        // "Yes" or "on" is in too many sentences to mean anything.
        let telling = old
            .iter()
            .any(|token| token.text.chars().count() > 3 && !is(token, FILLERS));
        return telling && runs(&new, &old).is_empty() && !runs(&statement, &old).is_empty();
    }
    let same = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let kept = amounts(&new);
    gone.retain(|amount| !kept.iter().any(|other| same(*amount, *other)));
    amounts(&statement)
        .iter()
        .any(|amount| gone.iter().any(|other| same(*amount, *other)))
}

/// Numbers in a text, with units such as `cm` or `pm` cut off.
fn amounts(tokens: &[Token]) -> Vec<f64> {
    tokens
        .iter()
        .filter_map(|token| {
            let end = token
                .text
                .find(|c: char| !c.is_ascii_digit() && c != '.')
                .unwrap_or(token.text.len());
            token.text.get(..end)?.parse().ok()
        })
        .collect()
}

fn exact_label<const N: usize>(text: &[Token], labels: &[(&str, f64); N]) -> Option<f64> {
    labels
        .iter()
        .find(|(label, _)| {
            label.split(' ').count() == text.len()
                && label
                    .split(' ')
                    .zip(text)
                    .all(|(word, token)| word == token.text)
        })
        .map(|(_, value)| *value)
}

/// The tokens of a label, or `None` when the text is too long to be one or is only a
/// number. No scale of numbers was ever shown, so a number says nothing.
fn label(text: &str) -> Option<Vec<Token>> {
    let text = without_marker(text).unwrap_or(text);
    let found = tokens(text);
    let wordy = found
        .iter()
        .any(|token| token.text.chars().any(char::is_alphabetic));
    (wordy && found.len() <= MAX_LABEL_WORDS).then_some(found)
}

/// Positions of words from a list that nothing turns around. `None` when one of them is
/// turned around, because the opposite of a label is not a label.
fn plain(text: &[Token], words: &[&str]) -> Option<Vec<usize>> {
    let found: Vec<usize> = text
        .iter()
        .enumerate()
        .filter(|(_, token)| is(token, words))
        .map(|(at, _)| at)
        .collect();
    let clear = found.iter().all(|at| !negated(text, *at, at + 1));
    clear.then_some(found)
}

/// A stance as -1..1, from one of the labels or words that mean the same.
pub(crate) fn stance(text: &str) -> Option<f64> {
    const FOR: &[&str] = &[
        "support",
        "supports",
        "supporting",
        "supportive",
        "favor",
        "favour",
        "favorable",
        "favourable",
        "agree",
        "agrees",
        "accept",
        "approve",
        "endorse",
    ];
    const AGAINST: &[&str] = &[
        "oppose",
        "opposes",
        "opposed",
        "opposing",
        "against",
        "disagree",
        "disagrees",
        "reject",
        "disapprove",
    ];
    const MIDDLE: &[&str] = &["neutral", "undecided", "ambivalent", "indifferent"];
    const STRONG: &[&str] = &[
        "strongly",
        "strong",
        "very",
        "fully",
        "completely",
        "totally",
        "absolutely",
        "firmly",
    ];
    const SLIGHT: &[&str] = &[
        "slightly", "slight", "somewhat", "leaning", "lean", "mildly", "partly",
    ];

    let text = label(text)?;
    if let Some(value) = exact_label(&text, &STANCES) {
        return Some(value);
    }
    let words: Vec<&str> = text.iter().map(|token| token.text.as_str()).collect();
    if let ["neither", first, "nor", second, ..] = words[..]
        && (FOR.contains(&first) && AGAINST.contains(&second)
            || AGAINST.contains(&first) && FOR.contains(&second))
    {
        return Some(0.0);
    }
    // "Against" is itself in the list of negations, so it is looked for on its own.
    let against = plain(&text, AGAINST)?;
    let (support, middle) = (plain(&text, FOR)?, plain(&text, MIDDLE)?);
    let (sign, at) = match (&support[..], &against[..], &middle[..]) {
        ([], [], [_]) => return Some(0.0),
        ([at], [], []) => (1.0, *at),
        ([], [at], []) => (-1.0, *at),
        _ => return None,
    };
    let near = |words: &[&str]| {
        let from = at.saturating_sub(2);
        text.iter()
            .take(at + 3)
            .skip(from)
            .any(|token| is(token, words))
    };
    let strength = match (near(STRONG), near(SLIGHT)) {
        (true, true) => return None,
        (true, false) => 1.0,
        (false, true) => 0.33,
        (false, false) => 0.67,
    };
    Some(sign * strength)
}

/// A sentiment as -1..1.
pub(crate) fn sentiment(text: &str) -> Option<f64> {
    let text = label(text)?;
    if let Some(value) = exact_label(&text, &SENTIMENTS) {
        return Some(value);
    }
    let middle = plain(&text, &["mixed", "neutral"])?;
    let good = plain(&text, &["positive"])?;
    let bad = plain(&text, &["negative"])?;
    let (sign, at) = match (&middle[..], &good[..], &bad[..]) {
        ([_], [], []) => return Some(0.0),
        ([], [at], []) => (1.0, *at),
        ([], [], [at]) => (-1.0, *at),
        _ => return None,
    };
    let strong = matches!(word_before(&text, at), "very" | "extremely" | "strongly");
    Some(round_to(sign * if strong { 1.0 } else { 0.5 }, 2))
}

/// How sure someone is, as 0..1.
pub(crate) fn confidence(text: &str) -> Option<f64> {
    let text = label(text)?;
    if let Some(value) = exact_label(&text, &CONFIDENCES) {
        return Some(value);
    }
    let low = plain(&text, &["low", "uncertain", "unsure", "doubtful"])?;
    let medium = plain(&text, &["medium", "moderate"])?;
    let high = plain(&text, &["high", "certain", "sure", "confident"])?;
    let halfway = text.iter().any(|token| {
        is(
            token,
            &["fairly", "somewhat", "moderately", "quite", "reasonably"],
        )
    });
    let [low_label, medium_label, high_label] = CONFIDENCES.map(|(_, value)| value);
    match (low.is_empty(), medium.is_empty(), high.is_empty(), halfway) {
        (false, true, true, false) => Some(low_label),
        (true, false, true, _) => Some(medium_label),
        (true, true, false, false) => Some(high_label),
        (true, true, false, true) if !text.iter().any(|token| token.text == "high") => {
            Some(medium_label)
        }
        _ => None,
    }
}

/// An emotion from the fixed list, or a word that plainly means the same.
pub(crate) fn emotion(text: &str) -> Option<Emotion> {
    const WORDS: [(Emotion, &[&str]); 8] = [
        (
            Emotion::Enthusiastic,
            &[
                "enthusiastic",
                "enthusiasm",
                "excited",
                "excitement",
                "thrilled",
            ],
        ),
        (
            Emotion::Hopeful,
            &["hopeful", "hope", "optimistic", "optimism"],
        ),
        (
            Emotion::Curious,
            &["curious", "curiosity", "intrigued", "interested"],
        ),
        (Emotion::Neutral, &["neutral", "indifferent"]),
        (
            Emotion::Skeptical,
            &[
                "skeptical",
                "sceptical",
                "skepticism",
                "scepticism",
                "doubtful",
            ],
        ),
        (
            Emotion::Anxious,
            &[
                "anxious",
                "anxiety",
                "worried",
                "nervous",
                "concerned",
                "uneasy",
                "afraid",
            ],
        ),
        (
            Emotion::Frustrated,
            &["frustrated", "frustration", "annoyed", "irritated"],
        ),
        (Emotion::Angry, &["angry", "anger", "furious", "outraged"]),
    ];
    let text = label(text)?;
    let mut found = None;
    for (emotion, words) in WORDS {
        if !plain(&text, words)?.is_empty() {
            if found.is_some() {
                return None;
            }
            found = Some(emotion);
        }
    }
    found
}

/// A number on a scale from `min` to `max`. The scale was shown, so a value outside it is
/// not an answer. Text counts when it holds one number, or one number "out of" the top.
pub(crate) fn number(text: &str, min: f64, max: f64) -> Option<f64> {
    let found = tokens(text);
    let mut values: Vec<(usize, f64)> = Vec::new();
    for (at, token) in found.iter().enumerate() {
        if token.text.starts_with(char::is_numeric) {
            // "7th" and "3x" are not plain numbers.
            let value: f64 = token.text.parse().ok()?;
            let minus = word_before(&found, at) == "-";
            values.push((at, if minus { -value } else { value }));
        }
    }
    let (at, value) = match values[..] {
        [only] => only,
        // "7/10" and "7 out of 10", when 10 is the top of the scale.
        [(first, value), (second, top)]
            if (top - max).abs() < 1e-9
                && match second - first {
                    2 => matches!(word(&found, first + 1), "/" | "of"),
                    3 => (word(&found, first + 1), word(&found, first + 2)) == ("out", "of"),
                    _ => false,
                } =>
        {
            (first, value)
        }
        _ => return None,
    };
    let compared = matches!(word_before(&found, at), "<" | ">" | "≤" | "≥" | "/");
    let dangling = values.len() == 1 && found.get(at + 1).is_some_and(|next| next.text == "/");
    let turned = found.iter().any(|token| {
        is(
            token,
            &[
                "not", "never", "below", "above", "under", "over", "than", "between",
            ],
        )
    });
    // A percentage only fits a scale of 0 to 100.
    let percent = found.iter().any(|token| token.text == "%") && (max - 100.0).abs() > 1e-9;
    let inside = (min..=max).contains(&value);
    (!compared && !dangling && !turned && !percent && inside).then_some(value)
}

#[cfg(test)]
#[path = "matching_tests.rs"]
mod tests;
