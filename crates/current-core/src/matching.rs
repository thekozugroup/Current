//! Turning a model's words into one of the values it was offered.
//!
//! An answer is read only when it is a copy of an allowed value, or a copy with nothing
//! but words from a short closed list around it ("I would say ..."). Nothing is worked
//! out from a sentence: a word in it can be about someone else, about the past or about
//! what a person turns down. Everything else is no answer. The caller asks again or
//! records it as missing, because a wrong reading is worse than none.
//!
//! Copies are recognised in every language. The word lists are English.

use unicode_normalization::UnicodeNormalization;

use crate::{model::Emotion, util::one_line};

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

/// Longest answer read as a choice, in characters. A longer one is a story.
const MAX_CHOICE: usize = 300;
/// Longest answer read as a stance, a feeling or a number, in characters.
const MAX_LABEL: usize = 120;

/// Words that may stand before a choice: "I would say", "My final answer is", "I'd
/// probably go with", "Option:".
const BEFORE: &[&str] = &[
    "i",
    "id",
    "ill",
    "im",
    "am",
    "would",
    "will",
    "my",
    "the",
    "final",
    "answer",
    "choice",
    "option",
    "is",
    "say",
    "think",
    "choose",
    "pick",
    "select",
    "go",
    "with",
    "probably",
    "definitely",
    "certainly",
    "absolutely",
];
/// Words that may stand after a choice: "..., definitely", "... is my answer".
const AFTER: &[&str] = &[
    "probably",
    "definitely",
    "certainly",
    "absolutely",
    "is",
    "my",
    "the",
    "answer",
    "choice",
    "i",
    "think",
];
/// Also allowed after a choice, unless the choice is a refusal. "No, I would" takes the
/// "No" back.
const AFTER_CONSENT: &[&str] = &["would", "will"];
/// Words that make an option a refusal.
const NEGATORS: &[&str] = &["no", "not", "never", "nope", "none", "nothing", "neither"];

/// Words for yes and no. The synonyms below count when the two options are one of each.
const YES: &[&str] = &["yes", "yeah", "yep", "yup"];
const NO: &[&str] = &["no", "nope", "nah"];
/// Whole refusals, as they are split into words.
const NO_PHRASES: &[&str] = &[
    "no way",
    "no never",
    "no thanks",
    "no not really",
    "no i would not",
    "i would not",
    "definitely not",
    "absolutely not",
    "certainly not",
];
/// A yes when nothing else is said. Next to a "no" they only stress it.
const YES_ALONE: &[&str] = &["absolutely", "definitely", "certainly", "of course"];

/// Words around a stance, a feeling or a confidence that do not change it.
const AROUND_LABEL: &[&str] = &[
    "i",
    "id",
    "im",
    "am",
    "would",
    "say",
    "my",
    "the",
    "this",
    "it",
    "is",
    "to",
    "of",
    "a",
    "answer",
    "stance",
    "position",
    "view",
    "statement",
    "sentiment",
    "mood",
    "emotion",
    "feel",
    "feeling",
    "feelings",
    "confidence",
];

/// Words that carry too little to identify a factor's value.
const FILLERS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "but", "by", "do", "for", "from", "i", "if", "in",
    "is", "it", "me", "my", "of", "on", "or", "so", "that", "the", "them", "then", "there", "they",
    "this", "to", "we", "will", "with", "would", "you",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Break {
    /// Nothing, or a comma, a dash, a bracket or a colon.
    None,
    /// The end of a sentence.
    Hard,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    text: String,
    /// Punctuation between this token and the one before.
    before: Break,
}

fn is_currency(c: char) -> bool {
    matches!(c, '$' | '¢' | '£' | '¤' | '¥' | '\u{20A0}'..='\u{20CF}')
}

/// Signs that change what a value says. Dashes depend on their place, see [`tokens`].
fn is_sign(c: char) -> bool {
    is_currency(c)
        || matches!(
            c,
            '+' | '%'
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

/// One spelling for everything that reads the same: Unicode compatibility forms, letters
/// typed with a separate accent, case, quotes, and characters nobody sees.
fn normalized(text: &str) -> String {
    let mut spelled = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            // Compatibility forms would turn "1½" into "11/2" and "m²" into "m2".
            '¼'..='¾' | '⅐'..='⅞' => spelled.push(' '),
            '²' | '³' | '¹' | '⁰'..='⁹' | '₀'..='₉' => spelled.push('^'),
            _ => {}
        }
        spelled.push(c);
    }
    let mut folded = String::with_capacity(spelled.len());
    // Upper case first, so that "ß" and "SS" meet.
    for c in spelled
        .nfkc()
        .flat_map(char::to_uppercase)
        .flat_map(char::to_lowercase)
    {
        match c {
            // What is left of the dot in "İ".
            '\u{307}' if folded.ends_with('i') => {}
            '’' | '‘' | 'ʼ' => folded.push('\''),
            // Soft hyphens, joiners, direction marks, variation selectors and skin tones.
            '\u{AD}'
            | '\u{61C}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2069}'
            | '\u{FE0E}'
            | '\u{FE0F}'
            | '\u{FEFF}'
            | '\u{1F3FB}'..='\u{1F3FF}' => {}
            other => folded.push(other),
        }
    }
    folded.nfc().collect()
}

/// Splits text into words, numbers and symbols. Case, quotes and punctuation go; signs,
/// currency and emoji stay, because options may differ in nothing else.
fn tokens(text: &str) -> Vec<Token> {
    let chars: Vec<char> = normalized(text).chars().collect();
    let at = |index: usize| chars.get(index).copied();
    let digit = |index: Option<usize>| index.and_then(at).is_some_and(|c| c.is_numeric());
    // ".5" is a number too.
    let decimal = |index: usize| at(index) == Some('.') && digit(Some(index + 1));
    let value = |index: usize| {
        at(index).is_some_and(|c| c.is_numeric() || is_currency(c)) || decimal(index)
    };
    let mut out: Vec<Token> = Vec::new();
    let mut gap = Break::None;
    let mut index = 0;
    while let Some(c) = at(index) {
        let previous = index.checked_sub(1).and_then(at);
        let bare = decimal(index) && previous.is_none_or(|p| !p.is_alphanumeric() && p != '.');
        if c.is_alphanumeric() || bare {
            let mut word = String::new();
            if bare {
                word.push_str("0.");
                index += 1;
            }
            while let Some(c) = at(index) {
                let inside_number = digit(index.checked_sub(1)) && digit(Some(index + 1));
                let thousands = matches!(c, ',' | '\'')
                    && inside_number
                    && digit(Some(index + 2))
                    && digit(Some(index + 3))
                    && !digit(Some(index + 4));
                if c.is_alphanumeric() || (c == '.' && inside_number) {
                    word.extend(c.to_lowercase());
                } else if !(thousands
                    || (c == '\''
                        && !inside_number
                        && at(index + 1).is_some_and(char::is_alphanumeric)))
                {
                    // Also in "5'0", which is not 50.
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
        let dash = matches!(c, '-' | '‐' | '−' | '–' | '—');
        // A dash at the very start with a number behind it.
        let loose = dash
            && out.is_empty()
            && next.is_some_and(char::is_whitespace)
            && (index..chars.len())
                .find(|i| at(*i).is_some_and(|c| !c.is_whitespace()))
                .is_some_and(value);
        let symbol = if dash {
            // A minus sits in front of a value ("-10%") or behind a grade ("B-"). A dash
            // that ends the text can be one as well, however it is typed. Any other dash
            // is punctuation.
            let leads = previous.is_none_or(|p| !p.is_alphanumeric()) && value(index);
            let last = !out.is_empty() && !chars.iter().skip(index).any(|c| c.is_alphanumeric());
            let trails = last
                || (matches!(c, '-' | '‐' | '−')
                    && previous.is_some_and(char::is_alphanumeric)
                    && next.is_none_or(|n| !n.is_alphanumeric() && n != '-'));
            loose || leads || trails
        } else if c == ',' {
            // ",5" is half of something in many countries, and not 5.
            previous.is_none_or(|p| !p.is_alphanumeric()) && digit(Some(index))
        } else {
            is_sign(c) || (!c.is_ascii() && !c.is_whitespace() && !is_punctuation(c))
        };
        if symbol {
            out.push(Token {
                text: if loose {
                    // Kept apart from a real minus: "- 10" can be a list item or "-10".
                    "- ".to_owned()
                } else {
                    if dash { '-' } else { c }.to_string()
                },
                before: gap,
            });
            gap = Break::None;
        } else {
            if matches!(c, '.' | '!' | '?' | ';' | '\n' | '。') {
                gap = Break::Hard;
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

/// Text of the tokens, one space between them.
fn joined(text: &[Token]) -> String {
    let words: Vec<&str> = text.iter().map(|token| token.text.as_str()).collect();
    words.join(" ")
}

/// Whether a sentence ends inside these tokens.
fn broken(text: &[Token]) -> bool {
    text.iter().skip(1).any(|token| token.before == Break::Hard)
}

fn asks(text: &str) -> bool {
    text.contains(['?', '？', '¿'])
}

/// "Would I", "Is my answer": the words of a statement in the order of a question.
fn turned_round(text: &[Token]) -> bool {
    matches!(word(text, 0), "would" | "will" | "is" | "am")
        && matches!(word(text, 1), "i" | "my" | "the" | "this" | "it")
}

/// The answer without the white space around it. `None` when it is empty or a story.
/// It is not cut, because the rest may take back what the start says.
fn short(text: &str, limit: usize) -> Option<&str> {
    let text = text.trim();
    (!text.is_empty() && text.chars().nth(limit).is_none()).then_some(text)
}

fn only<T>(mut found: impl Iterator<Item = (usize, T)>) -> Option<usize> {
    match (found.next(), found.next()) {
        (Some((index, _)), None) => Some(index),
        _ => None,
    }
}

/// Position of the option that the text is a copy of, alone or among words that say
/// nothing. `None` for everything else.
pub(crate) fn option(text: &str, options: &[String]) -> Option<usize> {
    let text = short(text, MAX_CHOICE)?;
    let line = one_line(text);
    let exact = options.iter().map(|option| one_line(option));
    if let Some(found) = only(exact.enumerate().filter(|(_, option)| *option == line)) {
        return Some(found);
    }
    let given = tokens(&line);
    if given.is_empty() {
        return None;
    }
    let choices: Vec<Vec<Token>> = options.iter().map(|option| tokens(option)).collect();
    let same = |choice: &Vec<Token>| {
        choice.len() == given.len()
            && runs(&given, choice) == [0]
            && broken(choice) == broken(&given)
    };
    if let Some(found) = only(
        choices
            .iter()
            .enumerate()
            .filter(|(_, choice)| same(choice)),
    ) {
        return Some(found);
    }
    // From here on a line break separates sentences.
    let given = tokens(text);
    if asks(text) || turned_round(&given) {
        return None;
    }
    framed(&given, &choices).or_else(|| yes_or_no(&given, &choices))
}

/// The one option in the text, when all other words are on the lists around a choice.
fn framed(given: &[Token], choices: &[Vec<Token>]) -> Option<usize> {
    let (index, start, end) = lone_span(given, choices)?;
    let choice = choices.get(index)?;
    let (before, after) = (given.get(..start)?, given.get(end..)?);
    let refusal = choice.iter().any(|token| is(token, NEGATORS));
    let harmless = before.iter().all(|token| is(token, BEFORE))
        && after
            .iter()
            .all(|token| is(token, AFTER) || (!refusal && is(token, AFTER_CONSENT)));
    // "Probably buy" is not a plain "Buy" when "Buy, but probably later" is on offer.
    let leans_elsewhere = choices.iter().enumerate().any(|(other, option)| {
        other != index
            && !runs(option, choice).is_empty()
            && before
                .iter()
                .chain(after)
                .any(|extra| option.iter().any(|token| token.text == extra.text))
    });
    (harmless && !leans_elsewhere).then_some(index)
}

/// The only place where the text has an option in it, as index, start and end. An option
/// inside a longer one belongs to the longer one, so "not support" is not "support".
fn lone_span(given: &[Token], choices: &[Vec<Token>]) -> Option<(usize, usize, usize)> {
    let mut spans: Vec<(usize, usize, usize)> = Vec::new();
    for (index, choice) in choices.iter().enumerate() {
        for start in runs(given, choice) {
            let end = start + choice.len();
            if !broken(given.get(start..end).unwrap_or_default()) {
                spans.push((index, start, end));
            }
        }
    }
    let longest = *spans.iter().max_by_key(|(_, start, end)| end - start)?;
    let (_, from, to) = longest;
    spans
        .iter()
        .all(|span| {
            *span == longest || (from <= span.1 && span.2 <= to && span.2 - span.1 < to - from)
        })
        .then_some(longest)
}

/// Reads other words for yes and no, when the options are one of each. Only words that
/// may stand before a choice may come first, and nothing may follow.
fn yes_or_no(given: &[Token], choices: &[Vec<Token>]) -> Option<usize> {
    let [first, second] = choices else {
        return None;
    };
    let kind = |choice: &[Token]| match choice {
        [only] if is(only, YES) => Some(true),
        [only] if is(only, NO) => Some(false),
        _ => None,
    };
    let yes_first = match (kind(first)?, kind(second)?) {
        (true, false) => true,
        (false, true) => false,
        _ => return None,
    };
    if broken(given) {
        return None;
    }
    let text = joined(given);
    let ends_with = |phrases: &[&str]| {
        phrases.iter().any(|phrase| {
            text.strip_suffix(phrase).is_some_and(|before| {
                (before.is_empty() || before.ends_with(' '))
                    && before.split_whitespace().all(|word| BEFORE.contains(&word))
            })
        })
    };
    let said_yes = ends_with(YES) || ends_with(YES_ALONE);
    let said_no = ends_with(NO) || ends_with(NO_PHRASES);
    (said_yes != said_no).then_some(usize::from(said_yes != yes_first))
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

/// What a text says beside the words around a label. `None` when it is too long, has
/// more than one sentence or asks something.
fn label(text: &str) -> Option<String> {
    let found = tokens(short(text, MAX_LABEL)?);
    if broken(&found) || turned_round(&found) {
        return None;
    }
    let telling: Vec<Token> = found
        .into_iter()
        .filter(|token| !is(token, AROUND_LABEL))
        .collect();
    (!telling.is_empty()).then(|| joined(&telling))
}

/// A stance as -1..1, from one of the labels or words that mean the same.
pub(crate) fn stance(text: &str) -> Option<f64> {
    const FOR: &[&str] = &[
        "support",
        "supportive",
        "supporting",
        "in favor",
        "in favour",
        "agree",
    ];
    const AGAINST: &[&str] = &["oppose", "opposed", "opposing", "against", "disagree"];
    const MIDDLE: &[&str] = &[
        "neutral",
        "undecided",
        "unsure",
        "ambivalent",
        "indifferent",
        "on fence",
        "neither support nor oppose",
        "neither oppose nor support",
        "neither agree nor disagree",
    ];
    const STRONG: &[&str] = &["strongly", "fully", "completely", "totally", "firmly"];
    const SLIGHT: &[&str] = &["slightly", "somewhat", "mildly", "lean", "leaning"];

    let text = label(text)?;
    if MIDDLE.contains(&text.as_str()) {
        return Some(0.0);
    }
    let sign = |text: &str| match (FOR.contains(&text), AGAINST.contains(&text)) {
        (true, _) => Some(1.0),
        (_, true) => Some(-1.0),
        _ => None,
    };
    let strength = |word: &str| match (STRONG.contains(&word), SLIGHT.contains(&word)) {
        (true, _) => Some(1.0),
        (_, true) => Some(0.33),
        _ => None,
    };
    if let Some(sign) = sign(&text) {
        return Some(sign * 0.67);
    }
    // "Strongly support" and "support it strongly".
    let leading = text
        .split_once(' ')
        .and_then(|(first, rest)| Some(sign(rest)? * strength(first)?));
    leading.or_else(|| {
        let (rest, last) = text.rsplit_once(' ')?;
        Some(sign(rest)? * strength(last)?)
    })
}

/// A sentiment as -1..1.
pub(crate) fn sentiment(text: &str) -> Option<f64> {
    const STRONG: &[&str] = &["very", "extremely", "strongly"];
    const PLAIN: &[&str] = &[
        "mostly", "somewhat", "slightly", "mildly", "fairly", "quite",
    ];

    let text = label(text)?;
    let sign = |text: &str| match text {
        "positive" => Some(1.0),
        "negative" => Some(-1.0),
        _ => None,
    };
    match text.as_str() {
        "mixed" | "neutral" => return Some(0.0),
        "happy" => return Some(0.5),
        "sad" | "disappointed" => return Some(-0.5),
        _ => {}
    }
    if let Some(sign) = sign(&text) {
        return Some(sign * 0.5);
    }
    let (first, rest) = text.split_once(' ')?;
    let strength = match (STRONG.contains(&first), PLAIN.contains(&first)) {
        (true, _) => 1.0,
        (_, true) => 0.5,
        _ => return None,
    };
    Some(sign(rest)? * strength)
}

/// How sure someone is, as 0..1.
pub(crate) fn confidence(text: &str) -> Option<f64> {
    const SURE: &[&str] = &["confident", "sure", "certain"];
    const UNSURE: &[&str] = &["unsure", "uncertain", "doubtful"];
    const VERY: &[&str] = &["very", "quite", "pretty", "really", "extremely"];
    const FULLY: &[&str] = &["very", "highly", "extremely", "completely", "absolutely"];
    const HALF: &[&str] = &["fairly", "somewhat", "moderately", "reasonably"];

    let text = label(text)?;
    let [low, medium, high] = CONFIDENCES.map(|(_, value)| value);
    let plain = |text: &str| match text {
        "low" => Some(low),
        "medium" | "moderate" => Some(medium),
        "high" => Some(high),
        _ if UNSURE.contains(&text) => Some(low),
        _ if SURE.contains(&text) => Some(high),
        _ => None,
    };
    if let Some(value) = plain(&text) {
        return Some(value);
    }
    let (first, rest) = text.split_once(' ')?;
    let fits = match rest {
        "low" | "high" => VERY.contains(&first),
        _ if UNSURE.contains(&rest) => VERY.contains(&first),
        _ if SURE.contains(&rest) && HALF.contains(&first) => return Some(medium),
        _ if SURE.contains(&rest) => FULLY.contains(&first),
        _ => false,
    };
    fits.then(|| plain(rest)).flatten()
}

/// An emotion from the fixed list, or a word that plainly means the same.
pub(crate) fn emotion(text: &str) -> Option<Emotion> {
    const DEGREES: &[&str] = &[
        "very",
        "quite",
        "really",
        "extremely",
        "mostly",
        "somewhat",
        "slightly",
        "mildly",
        "bit",
        "cautiously",
    ];

    let text = label(text)?;
    let word = match text.split_once(' ') {
        Some((first, rest)) if DEGREES.contains(&first) => rest,
        _ => text.as_str(),
    };
    Some(match word {
        "enthusiastic" | "enthusiasm" | "excited" | "excitement" | "thrilled" => {
            Emotion::Enthusiastic
        }
        "hopeful" | "optimistic" | "optimism" => Emotion::Hopeful,
        "curious" | "curiosity" | "intrigued" | "interested" => Emotion::Curious,
        "neutral" | "indifferent" => Emotion::Neutral,
        "skeptical" | "sceptical" | "skepticism" | "scepticism" | "doubtful" => Emotion::Skeptical,
        "anxious" | "anxiety" | "worried" | "nervous" | "concerned" | "uneasy" | "afraid" => {
            Emotion::Anxious
        }
        "frustrated" | "frustration" | "annoyed" | "irritated" => Emotion::Frustrated,
        "angry" | "anger" | "furious" | "outraged" => Emotion::Angry,
        _ => return None,
    })
}

/// A number on a scale from `min` to `max`. The scale was shown, so a value outside it is
/// not an answer. The number may stand among a few words, as in "about 7", and in front
/// of the top of the scale, as in "7/10" and "7 out of 10".
pub(crate) fn number(text: &str, min: f64, max: f64) -> Option<f64> {
    const AROUND: &[&str] = &[
        "i", "id", "would", "say", "my", "the", "answer", "is", "score", "rating", "a", "about",
        "around", "roughly",
    ];
    let text = short(text, MAX_LABEL)?;
    if asks(text) {
        return None;
    }
    let found = tokens(text);
    if broken(&found) {
        return None;
    }
    let mut rest: Vec<&str> = found
        .iter()
        .map(|token| token.text.as_str())
        .skip_while(|word| AROUND.contains(word))
        .collect();
    let same = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let top = |word: &str| plain_number(word).is_some_and(|top| same(top, max));
    match rest[..] {
        [.., "out", "of", last] if top(last) => rest.truncate(rest.len() - 3),
        [.., "/" | "of", last] if top(last) => rest.truncate(rest.len() - 2),
        // A percentage only fits a scale of 0 to 100.
        [.., "%"] if same(min, 0.0) && same(max, 100.0) => rest.truncate(rest.len() - 1),
        _ => {}
    }
    let sign = match rest.first() {
        Some(&"-") => -1.0,
        Some(&"+") => 1.0,
        _ => 0.0,
    };
    let mut rest = rest.get(usize::from(sign != 0.0)..)?;
    if let [mark, others @ ..] = rest
        && mark.chars().all(is_currency)
    {
        rest = others;
    }
    let [word] = rest else {
        return None;
    };
    // "1.000" is one or a thousand, depending on where someone lives.
    if max >= 1000.0 && word.rsplit_once('.').is_some_and(|(_, end)| end.len() == 3) {
        return None;
    }
    let value = plain_number(word)? * if sign < 0.0 { -1.0 } else { 1.0 };
    (min..=max).contains(&value).then_some(value)
}

/// Digits with at most one point. Not "7th", "3x" or "1e1".
fn plain_number(word: &str) -> Option<f64> {
    let plain = word.chars().all(|c| c.is_ascii_digit() || c == '.');
    plain.then(|| word.parse().ok()).flatten()
}

#[cfg(test)]
#[path = "matching_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "matching_lists.rs"]
mod lists;
