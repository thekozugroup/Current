//! Every sentence of the server has curly quotation marks and apostrophes, as the engine's.
#![allow(missing_docs, clippy::unwrap_used)]

/// The texts in a source file, as written there. Comments and tests are left out.
fn literals(source: &str) -> Vec<&str> {
    let source = source.split("#[cfg(test)]\nmod tests {").next().unwrap();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(c) = source[at..].chars().next() {
        let rest = &source[at..];
        // The end of a text, after which it closes with `mark`.
        let quoted = |mark: char| {
            let mut escaped = false;
            rest[1..].find(|c| {
                let ends = c == mark && !escaped;
                escaped = c == '\\' && !escaped;
                ends
            })
        };
        at += if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if let Some(raw) = rest.strip_prefix("r#\"") {
            let length = raw.find("\"#").unwrap();
            found.push(&raw[..length]);
            length + 5
        } else if c == '"' {
            let length = quoted('"').unwrap();
            found.push(&rest[1..=length]);
            length + 2
        } else if c == '\'' && (rest.starts_with("'\\") || rest.chars().nth(2) == Some('\'')) {
            quoted('\'').unwrap() + 2
        } else {
            c.len_utf8()
        };
    }
    found
}

/// Every text in the code is for a reader, unless it is known not to be.
#[test]
fn quotation_marks_and_apostrophes_are_curly() {
    // Quoting for a shell, what role markers can stand in, and the harmless code fence.
    const CODE: [&str; 5] = [
        r#"\"{path}\""#,
        "'{}'",
        r"'\''",
        r#"*_`[](){}\"'“”‘’|/#<>-=\u{2022}"#,
        "'''",
    ];
    let mut folders = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut read = 0;
    let mut straight = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            // Git on Windows may check files out with other line ends.
            let source = std::fs::read_to_string(&path)
                .unwrap()
                .replace("\r\n", "\n");
            for text in literals(&source) {
                read += 1;
                if text.contains(['"', '\'']) && !CODE.contains(&text) {
                    straight.push(format!("{}: {text}", path.display()));
                }
            }
        }
    }
    assert!(read > 500, "{read}");
    assert!(straight.is_empty(), "{straight:#?}");
}
