//! Checks the numbers in a text a model wrote against those it was given.
//!
//! Every number in digits has to be one of these:
//!
//! - a number from the prompt, or one of them rounded;
//! - `x of y`: a share from the results, the rest of that share, or the same fraction in
//!   smaller numbers;
//! - a percentage: one from the prompt, or that of such a share;
//! - points and other differences: between the first and the last value of the same thing.
//!
//! Numbers in words are checked in `x of y`, before `percent` and `points`, and before a
//! word for people. This shows that a number exists, not that it is used for the right
//! thing.

/// Numbers in words up to twelve, and the tens.
const WORDS: [(&str, f64); 21] = [
    ("no", 0.0),
    ("zero", 0.0),
    ("one", 1.0),
    ("two", 2.0),
    ("three", 3.0),
    ("four", 4.0),
    ("five", 5.0),
    ("six", 6.0),
    ("seven", 7.0),
    ("eight", 8.0),
    ("nine", 9.0),
    ("ten", 10.0),
    ("eleven", 11.0),
    ("twelve", 12.0),
    ("fifteen", 15.0),
    ("twenty", 20.0),
    ("thirty", 30.0),
    ("forty", 40.0),
    ("fifty", 50.0),
    ("sixty", 60.0),
    ("eighty", 80.0),
];

/// Words for the people in a run.
const PEOPLE: [&str; 9] = [
    "people",
    "persons",
    "participants",
    "respondents",
    "members",
    "writers",
    "supporters",
    "opponents",
    "others",
];

/// What a text may state.
#[derive(Debug, Default)]
pub(super) struct Known {
    plain: Vec<f64>,
    percents: Vec<f64>,
    /// `x of y`.
    shares: Vec<(f64, f64)>,
    /// Differences between two values of the same thing.
    changes: Vec<f64>,
    /// The same in points of a percentage.
    points: Vec<f64>,
    rounds: u32,
}

impl Known {
    /// What the setup and the results say.
    pub(super) fn new(results: &str, rounds: u32) -> Self {
        let mut known = Self {
            rounds,
            ..Self::default()
        };
        for number in read(results) {
            match number.kind {
                Kind::Of(total) => known.shares.push((number.value, total)),
                Kind::Percent => known.percents.push(number.value),
                Kind::Points => known.points.push(number.value.abs()),
                Kind::Plain | Kind::Round => known.plain.push(number.value),
            }
        }
        known.plain.push(f64::from(rounds));
        let parts: Vec<f64> = (known.shares.iter())
            .flat_map(|(part, total)| [*part, *total, total - part])
            .collect();
        known.plain.extend(parts);
        known
    }

    /// What people wrote. It can be repeated, but it is no share of anybody.
    pub(super) fn mentioned(&mut self, text: &str) {
        let plain = read(text).into_iter();
        self.plain
            .extend(plain.filter(|n| n.kind == Kind::Plain).map(|n| n.value));
    }

    /// The first and the last share of the same thing, each as `(part, total)`.
    pub(super) fn moved(&mut self, first: (u32, u32), last: (u32, u32)) {
        if first.1 == 0 || last.1 == 0 {
            return;
        }
        let percent = |(part, total): (u32, u32)| f64::from(part) * 100.0 / f64::from(total);
        let (from, to) = (percent(first), percent(last));
        self.points
            .extend([(to - from).abs(), (to.round() - from.round()).abs()]);
        self.changes
            .push((f64::from(last.0) - f64::from(first.0)).abs());
    }

    /// The difference between the first and the last value of the same thing.
    pub(super) fn changed(&mut self, change: f64) {
        self.changes.push(change.abs());
    }

    /// The numbers in a text that are not known, as they are written there.
    pub(super) fn unknown_in(&self, text: &str) -> Vec<String> {
        (read(text).into_iter())
            .filter(|number| !self.has(number))
            .map(|number| number.written)
            .collect()
    }

    fn has(&self, number: &Number) -> bool {
        let value = number.value;
        let near = |known: &f64| number.rounds_to(*known);
        match number.kind {
            Kind::Round => (1.0..=f64::from(self.rounds)).contains(&value),
            Kind::Of(total) => self.shares.iter().any(|(part, whole)| {
                let same = |part: f64| (value * whole - part * total).abs() < 1e-9;
                total <= *whole && total > 0.0 && (same(*part) || same(whole - part))
            }),
            Kind::Percent => {
                self.percents.iter().any(near)
                    || self.shares.iter().any(|(part, whole)| {
                        let percent = part * 100.0 / whole;
                        *whole > 0.0 && (near(&percent) || near(&(100.0 - percent)))
                    })
            }
            Kind::Points => self.points.iter().chain(&self.changes).any(near),
            Kind::Plain if value < 0.0 => {
                let change = |known: &f64| number.rounds_to(-known);
                self.plain.iter().any(near) || self.changes.iter().any(change)
            }
            // "0.4 below zero" is fine for a value of -0.4.
            Kind::Plain => (self.plain.iter())
                .chain(&self.changes)
                .any(|known| near(&known.abs())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    Percent,
    Points,
    /// A part of this many.
    Of(f64),
    /// The number of a round.
    Round,
}

#[derive(Debug, Clone, PartialEq)]
struct Number {
    value: f64,
    /// Digits after the point.
    decimals: i32,
    kind: Kind,
    written: String,
}

impl Number {
    /// Whether this is the known value, or that value rounded.
    fn rounds_to(&self, known: f64) -> bool {
        let half = 0.5 * 10f64.powi(-self.decimals);
        let whole = known.fract() == 0.0 && self.decimals == 0;
        (self.value - known).abs() <= if whole { 1e-9 } else { half + 1e-9 }
    }
}

/// One piece of a text: a word, a number or a mark.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number {
        value: f64,
        decimals: i32,
        written: String,
    },
    /// In lower case.
    Word(String),
    Mark(char),
}

fn tokens(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let digit = |at: usize| chars.get(at).is_some_and(char::is_ascii_digit);
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        let start = at;
        if c.is_ascii_digit() {
            let mut decimals = 0;
            while digit(at) {
                at += 1;
            }
            // 1,200
            while chars.get(at) == Some(&',')
                && (1..=3).all(|next| digit(at + next))
                && !digit(at + 4)
            {
                at += 4;
            }
            if chars.get(at) == Some(&'.') && digit(at + 1) {
                at += 1;
                while digit(at) {
                    at += 1;
                    decimals += 1;
                }
            }
            let digits: String = chars[start..at].iter().filter(|c| **c != ',').collect();
            let before = |back: usize| start.checked_sub(back).and_then(|at| chars.get(at));
            // A minus, not the dash of "18-24" or "round-3".
            let minus = matches!(before(1), Some('-' | '−'))
                && !before(2).is_some_and(|c| c.is_alphanumeric());
            let value: f64 = digits.parse().unwrap_or(f64::NAN);
            let sign = if minus { "-" } else { "" };
            found.push(Token::Number {
                value: if minus { -value } else { value },
                decimals,
                written: format!("{sign}{}", chars[start..at].iter().collect::<String>()),
            });
        } else if c.is_alphabetic() {
            // "p2" and "Q3" are names.
            while chars.get(at).is_some_and(|c| c.is_alphanumeric()) {
                at += 1;
            }
            let word: String = chars[start..at].iter().collect();
            found.push(Token::Word(word.to_lowercase()));
        } else {
            if !c.is_whitespace() {
                found.push(Token::Mark(c));
            }
            at += 1;
        }
    }
    found
}

/// The number a token stands for, with its digits after the point, and whether it is a word.
fn number(token: Option<&Token>) -> Option<(f64, i32, String, bool)> {
    match token? {
        Token::Number {
            value,
            decimals,
            written,
        } => Some((*value, *decimals, written.clone(), false)),
        Token::Word(word) => {
            let (word, value) = WORDS.iter().find(|(known, _)| known == word)?;
            Some((*value, 0, (*word).to_owned(), true))
        }
        Token::Mark(_) => None,
    }
}

/// Every number that a text states.
fn read(text: &str) -> Vec<Number> {
    let tokens = tokens(text);
    let word = |at: usize, words: &[&str]| matches!(tokens.get(at), Some(Token::Word(word)) if words.contains(&word.as_str()));
    let mark = |at: usize, marks: &[char]| matches!(tokens.get(at), Some(Token::Mark(mark)) if marks.contains(mark));
    let mut found = Vec::new();
    let mut at = 0;
    while at < tokens.len() {
        let here = at;
        at += 1;
        let Some((value, decimals, written, in_words)) = number(tokens.get(here)) else {
            continue;
        };
        // "18 of 24", "18 out of the 24", "18/24" and "18 in 24".
        let mut next = here + 1;
        if word(next, &["out"]) {
            next += 1;
        }
        if word(next, &["of", "in"]) || mark(next, &['/']) {
            // Not a share: "one of the two camps".
            if in_words && value == 1.0 && word(next + 1, &["the", "these"]) {
                continue;
            }
            next += 1;
            while word(next, &["the", "all", "these", "every"]) {
                next += 1;
            }
            let total = number(tokens.get(next)).filter(|(total, ..)| *total > 1.0);
            let percent = mark(next + 1, &['%']) || word(next + 1, &["percent"]);
            if let Some((total, _, total_written, _)) = total.filter(|_| !percent) {
                found.push(Number {
                    value,
                    decimals,
                    kind: Kind::Of(total),
                    written: format!("{written} of {total_written}"),
                });
                at = next + 1;
                continue;
            }
        }
        let mut after = here + 1;
        while mark(after, &['-', '‑']) {
            after += 1;
        }
        let percent = mark(after, &['%'])
            || word(after, &["percent"])
            || (word(after, &["per"]) && word(after + 1, &["cent"]));
        let points = |at| word(at, &["point", "points"]);
        let round = here > 0 && word(here - 1, &["round", "rounds"]);
        let of_people =
            word(after, &PEOPLE) || (word(after, &["simulated", "of"]) && word(after + 1, &PEOPLE));
        let kind = if points(after)
            || ((mark(after, &['%']) || word(after, &["percent", "percentage"]))
                && points(after + 1))
        {
            Kind::Points
        } else if percent {
            Kind::Percent
        } else if round {
            Kind::Round
        } else if in_words && !(of_people && value > 1.0) {
            continue;
        } else {
            Kind::Plain
        };
        found.push(Number {
            value: if kind == Kind::Points {
                value.abs()
            } else {
                value
            },
            decimals,
            written: match kind {
                Kind::Percent if in_words => format!("{written} percent"),
                Kind::Percent => format!("{written}%"),
                Kind::Points => format!("{written} points"),
                _ => written,
            },
            kind,
        });
    }
    found
}

/// The sentences of a text.
pub(super) fn sentences(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    let mut ended = false;
    while let Some((at, c)) = chars.next() {
        if matches!(c, '.' | '!' | '?' | '…') {
            ended = true;
        } else if c.is_whitespace() {
            let new = (chars.peek())
                .is_some_and(|(_, next)| !next.is_lowercase() && !next.is_whitespace());
            if ended && new {
                found.push(text[start..at].trim());
                start = at;
                ended = false;
            }
        } else if !matches!(c, '”' | '"' | '’' | '\'' | ')') {
            ended = false;
        }
    }
    found.push(text[start..].trim());
    found.retain(|sentence| !sentence.is_empty());
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> Known {
        let mut known = Known::new(
            "Statement: \"A 20% rise to 1,200 dollars.\" At the end: 18 of 24 support it, 4 of 24 are neutral, 2 of 24 oppose it. Mood: calm (-0.42 on a scale). Mean 3.7.",
            6,
        );
        known.moved((12, 24), (18, 24));
        known.changed(0.5);
        known.mentioned("I would pay 9.50, and 95% of my friends too. 7 of 8 agree.");
        known
    }

    #[test]
    fn numbers_from_the_results_pass() {
        for text in [
            "18 of 24 supported it.",
            "18 of the 24 people supported it, and 6 of 24 did not.",
            "Three out of four supported it, or 75%.",
            "Eighteen people is a word too long to read, 18 people is not.",
            "8% opposed it, 8.3 percent to be exact, and 92% did not.",
            "Support rose by 25 percentage points, or 6 people.",
            "The mood was -0.42, about 0.4 below zero.",
            "The mean rose by 0.5 to 3.7, so nearly 4.",
            "After the 20% rise to 1200 dollars, one said they pay 9.50.",
            "In round 3, views moved.",
            "One of the two reasons was the price. No one cited p7 or Q9.",
        ] {
            assert_eq!(known().unknown_in(text), [""; 0], "{text}");
        }
    }

    #[test]
    fn numbers_from_nowhere_do_not() {
        for (text, wrong) in [
            ("19 of 24 supported it.", "19 of 24"),
            ("18 of 30 supported it.", "18 of 30"),
            ("Nine out of ten supported it.", "nine of ten"),
            ("180 of 240 supported it.", "180 of 240"),
            ("80% supported it.", "80%"),
            ("Eighty percent supported it.", "eighty percent"),
            ("95% of friends agree.", "95%"),
            ("7 of 8 agree.", "7 of 8"),
            ("Support rose by 30 points.", "30 points"),
            ("The mood was +0.7.", "0.7"),
            ("The mean was -3.7.", "-3.7"),
            ("Eleven people left.", "eleven"),
            ("Sales would grow 14x.", "14"),
            ("In round 9, views moved.", "9"),
            ("It takes 1,300 dollars.", "1,300"),
        ] {
            assert_eq!(known().unknown_in(text), [wrong], "{text}");
        }
    }

    #[test]
    fn a_text_is_cut_between_its_sentences() {
        assert_eq!(
            sentences("It cost 3.5 points. “Why?” 4 asked. Some, e.g. men, left…  Fine"),
            [
                "It cost 3.5 points.",
                "“Why?”",
                "4 asked.",
                "Some, e.g. men, left…",
                "Fine"
            ]
        );
        assert!(sentences("  ").is_empty());
    }
}
