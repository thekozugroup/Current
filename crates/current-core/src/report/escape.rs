//! Words of a model, an endpoint or a person inside a Markdown document.
//!
//! A report is shared and opened in whatever shows Markdown. An image in it would be
//! fetched as soon as somebody looks, and its address can carry words of the background. So
//! nothing but Current itself writes Markdown: in every other text, what could be read as
//! such gets a backslash. A reader then sees exactly the characters that were written.

/// Characters with a meaning in the middle of a line: images, links, HTML, code, emphasis,
/// strikethrough, tables and headings.
const MARKS: [char; 12] = ['\\', '`', '*', '_', '[', ']', '<', '>', '|', '~', '#', '&'];

/// A text on one line that a reader sees as it is and that changes nothing around it.
pub(super) fn text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (at, word) in text.split_whitespace().enumerate() {
        let word: String = word.chars().filter(|c| !is_hidden(*c)).collect();
        if at > 0 {
            out.push(' ');
        }
        // Many viewers turn an address into a link without any mark around it.
        let address = is_address(&word);
        let start = if at == 0 { list_mark(&word) } else { None };
        for (index, c) in word.char_indices() {
            if MARKS.contains(&c) || (address && c.is_ascii_punctuation()) || start == Some(index) {
                out.push('\\');
            }
            out.push(c);
        }
    }
    out
}

/// A text of several lines, each in a paragraph of its own.
pub(super) fn paragraphs(source: &str) -> String {
    let lines: Vec<String> = (source.lines())
        .map(text)
        .filter(|line| !line.is_empty())
        .collect();
    lines.join("\n\n")
}

/// Control characters, and those that show the text after them in another order.
fn is_hidden(c: char) -> bool {
    c.is_control() || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Whether a viewer may turn a word into a link: `https://a.example`, `www.a.example`,
/// `a.example/x` and `me@a.example`.
fn is_address(word: &str) -> bool {
    let between_letters = word.split('.').collect::<Vec<_>>().windows(2).any(|parts| {
        let ends = parts[0]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric);
        ends && parts[1].chars().next().is_some_and(char::is_alphabetic)
    });
    between_letters || word.contains("://") || word.contains('@')
}

/// Where the mark is that would make a list, a rule or the line under a heading of a text
/// that starts with this word.
fn list_mark(word: &str) -> Option<usize> {
    if word.starts_with(['-', '+', '=']) {
        return Some(0);
    }
    let digits = word.bytes().take_while(u8::is_ascii_digit).count();
    let ordered = digits > 0 && matches!(&word[digits..], "." | ")");
    ordered.then_some(digits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_read_as_markdown() {
        for (written, safe) in [
            (
                "![x](http://a.example/?q=1)",
                r"\!\[x\]\(http\:\/\/a\.example\/\?q\=1\)",
            ),
            ("[ref]: x", r"\[ref\]: x"),
            ("<img src=x>", r"\<img src=x\>"),
            ("&#33;", r"\&\#33;"),
            ("# One\n\n## Two", r"\# One \#\# Two"),
            ("a | b", r"a \| b"),
            (r"a \| b", r"a \\\| b"),
            (
                "`code` ~~gone~~ **loud**",
                r"\`code\` \~\~gone\~\~ \*\*loud\*\*",
            ),
            ("- item", r"\- item"),
            ("---", r"\---"),
            ("===", r"\==="),
            ("1. item", r"1\. item"),
            ("12) item", r"12\) item"),
            ("see www.a.example now", r"see www\.a\.example now"),
            ("a.example/x", r"a\.example\/x"),
            ("me@a.example", r"me\@a\.example"),
            ("one\u{202E}two\u{7}", "onetwo"),
        ] {
            assert_eq!(text(written), safe, "{written}");
        }
    }

    #[test]
    fn ordinary_words_stay_as_they_are() {
        for words in [
            "It costs $4.50, not 3.",
            "Fine (for now): yes!",
            "Half-price, 10% off + refills = good",
            "2.5 points",
            "“Why?”",
            "Café on 5th Street; open 9:00-17:00",
        ] {
            assert_eq!(text(words), words);
        }
        assert_eq!(paragraphs("One.\n\n  Two.\n"), "One.\n\nTwo.");
    }
}
