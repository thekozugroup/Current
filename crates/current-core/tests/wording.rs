//! What Current writes for a person: people see an "endpoint", whatever the code calls it,
//! and curly quotation marks.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Fault, Lab, send};
use current_core::Core;
use serde_json::{Value, json};

/// Collects every sentence for a person from a reply.
fn sentences(value: &Value, found: &mut Vec<String>) {
    const FOR_PEOPLE: [&str; 9] = [
        "message",
        "error",
        "warning",
        "note",
        "caveat",
        "label",
        "warnings",
        "otherDifferences",
        "content",
    ];
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                match value {
                    Value::String(text) if FOR_PEOPLE.contains(&key.as_str()) => {
                        found.push(text.clone());
                    }
                    Value::Array(items) if FOR_PEOPLE.contains(&key.as_str()) => {
                        found.extend(items.iter().filter_map(Value::as_str).map(str::to_owned));
                        sentences(value, found);
                    }
                    other => sentences(other, found),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| sentences(item, found)),
        _ => {}
    }
}

struct Reader {
    found: Vec<String>,
}

impl Reader {
    async fn ask(&mut self, core: &std::sync::Arc<Core>, route: &str, body: Value) -> Value {
        let reply = match send(core, route, body).await {
            Ok(value) => value,
            Err(error) => serde_json::to_value(error).unwrap(),
        };
        sentences(&reply, &mut self.found);
        reply
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn people_read_endpoint_and_never_provider() {
    let mut reader = Reader { found: Vec::new() };

    // Everything around endpoints that is missing, wrong or gone.
    let lab = Lab::new("openai", Fault::None, 0).await;
    let core = &lab.core;
    let gone = "no-such-id";
    let long = "x".repeat(9_000);
    let local = "http://localhost:1/v1";
    for (route, body) in [
        ("providers/update", json!({"id": gone})),
        ("providers/delete", json!({"id": gone})),
        ("providers/test", json!({"id": gone})),
        ("providers/models", json!({"id": gone})),
        ("providers/test", json!({})),
        ("providers/create", json!({})),
        ("providers/create", json!({"kind": "openai"})),
        (
            "providers/create",
            json!({"kind": "openai", "name": long, "baseUrl": "https://u:p@h/v1?k=v", "apiKey": long,
                   "apiKeyEnv": "sk-1", "defaultModel": long, "models": [long], "timeoutSecs": 1,
                   "headers": {"bad name": "v", "X-A": long, "x-a": "", "X-B": "[hidden]"}}),
        ),
        (
            "providers/update",
            json!({"id": lab.provider, "apiKeyEnv": "not a name"}),
        ),
        (
            "providers/update",
            json!({"id": lab.provider, "baseUrl": "http://moved.test/v1"}),
        ),
        (
            "providers/update",
            json!({"id": lab.provider, "baseUrl": format!("{}/v1", lab.server.uri())}),
        ),
        (
            "providers/test",
            json!({"draft": {"kind": "openai", "baseUrl": local, "defaultModel": "m"}}),
        ),
        (
            "population/suggest",
            json!({"providerId": gone, "question": "Why?"}),
        ),
        (
            "population/suggest",
            json!({"providerId": lab.provider, "question": "", "count": 99}),
        ),
        ("simulations/estimate", json!({"config": {}})),
        (
            "simulations/estimate",
            json!({"config": {"question": "Q", "providerId": gone, "population": {"size": 8, "segments": [
                {"name": "a", "share": 95}, {"name": "b", "share": 5}]}}}),
        ),
        ("simulations/export", json!({"id": gone, "format": "json"})),
    ] {
        reader.ask(core, route, body).await;
    }

    // Without a model of its own.
    let bare = json!({"name": "Bare", "kind": "openai", "baseUrl": local});
    let bare = lab.call("providers/create", bare).await["id"].clone();
    let suggest = json!({"providerId": bare, "question": "Why?"});
    reader.ask(core, "population/suggest", suggest).await;
    let mut config = lab.config();
    config["providerId"] = bare.clone();
    let id = lab.create(config).await;
    reader.ask(core, "simulations/run", json!({"id": id})).await;
    lab.call("providers/delete", json!({"id": bare})).await;
    reader.ask(core, "simulations/run", json!({"id": id})).await;
    let limited = lab.create(lab.config()).await;
    let run = json!({"id": limited, "maxCalls": 1});
    reader.ask(core, "simulations/run", run).await;
    let run = json!({"id": limited, "expectedRevision": 9});
    reader.ask(core, "simulations/run", run).await;

    // A finished run, its files, and the comparison with one on another endpoint.
    let (first, ..) = lab.run(lab.config()).await;
    let twin = json!({"name": "Twin", "kind": "openai", "baseUrl": format!("{}/v1", lab.server.uri()),
                      "apiKey": common::KEY, "defaultModel": "model-a", "headers": {"X-Gateway": "abcd"}});
    let twin = lab.call("providers/create", twin).await["id"].clone();
    let mut config = lab.config();
    config["providerId"] = twin.clone();
    let (second, ..) = lab.run(config.clone()).await;
    let both = json!({"a": first, "b": second});
    let compared = reader.ask(core, "simulations/compare", both).await;
    assert_eq!(compared["otherDifferences"], json!(["Endpoint"]));
    for id in [&first, &second] {
        reader
            .ask(core, "simulations/results", json!({"id": id}))
            .await;
        for format in ["markdown", "json"] {
            let body = json!({"id": id, "format": format});
            let file = lab.call("simulations/export", body).await;
            let text = file["content"].as_str().unwrap();
            if format == "markdown" {
                reader.found.push(text.to_owned());
            } else {
                sentences(&serde_json::from_str(text).unwrap(), &mut reader.found);
            }
        }
        reader.ask(core, "simulations/run", json!({"id": id})).await;
    }
    // Its header value is gone, then the whole keys file is damaged.
    let stopped = lab.create(config).await;
    let secrets = lab.dir.path().join("secrets.json");
    let text = std::fs::read_to_string(&secrets).unwrap();
    for content in [text.replace("X-Gateway", "X-Else"), "{".to_owned()] {
        std::fs::write(&secrets, content).unwrap();
        for (route, body) in [
            ("providers/test", json!({"id": twin})),
            ("simulations/run", json!({"id": stopped})),
            ("simulations/estimate", json!({"id": stopped})),
            ("providers/update", json!({"id": twin, "name": "x"})),
        ] {
            reader.ask(core, route, body).await;
        }
    }

    // Every way an endpoint can fail, during a run and in a test.
    for status in [302, 400, 401, 402, 403, 404, 418, 429, 500, 503] {
        let lab = Lab::scripted(move |_, _| json!({"status": status})).await;
        for route in ["providers/test", "providers/models"] {
            let body = json!({"id": lab.provider});
            reader.ask(&lab.core, route, body).await;
        }
        let id = lab.create(lab.config()).await;
        lab.finish(&id).await;
        reader
            .ask(&lab.core, "simulations/get", json!({"id": id}))
            .await;
    }
    for fault in [Fault::BadKey, Fault::Down, Fault::NoAnalysis] {
        let lab = Lab::new("anthropic", fault, 0).await;
        let (id, ..) = lab.run(lab.config()).await;
        for route in ["simulations/get", "simulations/results"] {
            reader.ask(&lab.core, route, json!({"id": id})).await;
        }
    }

    assert!(reader.found.len() > 150, "{}", reader.found.len());
    let mut about_endpoints = 0;
    for text in &reader.found {
        // Names of fields and routes stay as they are.
        let plain = text.replace("providerId", "").replace("providers/", "");
        assert!(!plain.to_lowercase().contains("provider"), "{text}");
        assert!(!text.contains('!') && !text.contains('\u{2014}'), "{text}");
        assert!(!text.contains(['"', '\'']), "{text}");
        one_mark(text);
        about_endpoints += usize::from(text.to_lowercase().contains("endpoint"));
    }
    assert!(about_endpoints > 30, "{about_endpoints}");
}

/// A quoted text that ends in a mark is not followed by another one.
fn one_mark(text: &str) {
    for end in ['?', '!', '.'] {
        for mark in ['.', ','] {
            assert!(!text.contains(&format!("{end}”{mark}")), "{text}");
        }
    }
}

/// Warnings, notes and exports that quote questions with a mark at their end.
#[tokio::test(flavor = "multi_thread")]
async fn a_quoted_question_ends_its_sentence() {
    let questions = [
        "What will you do on the first Saturday?",
        "Finish the sentence: I will go there.",
        "Pick one!",
    ];
    let mut texts = Vec::new();
    // Everyone is clear, some are, no one is.
    let mut run = async |clear: usize| {
        let lab = Lab::scripted(move |ask, mut reply| {
            let who: usize = ask.system.bytes().map(usize::from).sum();
            for key in ["q1", "q2", "q3"] {
                if reply.get(key).is_some() {
                    reply[key] = json!(if who % 4 < clear {
                        "Yes"
                    } else {
                        "Hard to say"
                    });
                }
            }
            reply
        })
        .await;
        let mut ids = Vec::new();
        for value in ["4.50", "3.00"] {
            let mut config = lab.config();
            config["population"] = json!({"size": 40});
            config["rounds"] = json!(0);
            config["events"] = json!([]);
            config["proposition"] = json!("The new price of 4.50 is acceptable.");
            config["factors"] = json!([{"name": "Price now?", "value": value}]);
            config["outcomes"] = questions
                .iter()
                .map(|prompt| json!({"prompt": prompt, "options": ["Yes", "No"]}))
                .collect();
            let (id, state, results) = lab.run(config).await;
            assert_eq!(state["status"], "completed", "{state}");
            sentences(&results, &mut texts);
            for format in ["markdown", "json"] {
                let body = json!({"id": id, "format": format});
                let file = lab.call("simulations/export", body).await;
                texts.push(file["content"].as_str().unwrap().to_owned());
            }
            ids.push(id);
        }
        let both = json!({"a": ids[0], "b": ids[1]});
        sentences(&lab.call("simulations/compare", both).await, &mut texts);
    };
    run(4).await;
    run(2).await;
    run(0).await;
    for text in &texts {
        one_mark(text);
    }
    let all = texts.join("\n");
    let first = questions[0];
    for part in [
        format!("Nearly everyone answered “Yes” to “{first}” Real groups"),
        format!("people gave no clear answer to “{first}” They are left out"),
        format!("Nobody gave a clear answer to this question, so it has no result: “{first}”"),
        "could explain the difference in the answers to “".to_owned(),
        format!("” and “{}”", questions[2]),
    ] {
        assert!(all.contains(&part), "{part}");
    }
}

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

/// Every text in the code is for a person, unless it is known not to be.
#[test]
fn quotation_marks_and_apostrophes_are_curly() {
    // Prompts, code, and lists of what models write.
    const FILES: [&str; 7] = [
        "prompts.rs",
        "migrations.rs",
        "contract.rs",
        "cases.rs",
        "matching_lists.rs",
        "matching_tests.rs",
        "tests.rs",
    ];
    // SQL.
    const STARTS: [&str; 6] = [
        "SELECT ",
        "UPDATE ",
        "INSERT ",
        "DELETE ",
        "WITH people AS",
        "json_set(",
    ];
    // What a model is told about its reply, with keys as it has to write them. A person who
    // gets to read it sees curly marks, see `util::curly`.
    const FOR_MODELS: [&str; 14] = [
        "the key ",
        "the keys ",
        "it has no keys such as ",
        "the proposition states a value from the facts",
        r#"\"{key}\" must be {allowed}"#,
        r#"fewer than two segments have a \"name\""#,
        r#"no person in the list has a \"name\""#,
        r#"no theme has a \"title\""#,
        r#"no group has a \"label\" and \"answers\""#,
        r"\nFor every post, give the number",
        r#"- \"label\": 2 to 7 words"#,
        "\nName the {wanted} main topics.",
        "\nWrite a report on how these",
        r#"\"{}\""#,
    ];
    let mut folders = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut read = 0;
    let (mut straight, mut doubled) = (Vec::new(), Vec::new());
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            if !name.ends_with(".rs") || FILES.contains(&name.as_str()) {
                continue;
            }
            // Git on Windows may check files out with other line ends.
            let source = std::fs::read_to_string(&path)
                .unwrap()
                .replace("\r\n", "\n");
            for text in literals(&source) {
                read += 1;
                let exempt = (STARTS.iter().chain(&FOR_MODELS))
                    .any(|start| text.starts_with(start))
                    || text == r#"\"{key}\""#;
                if text.contains(['"', '\'']) && !exempt {
                    straight.push(format!("{name}: {text}"));
                }
                // What is quoted may end in a mark of its own, see `util::quoted_last`.
                if text.contains("}”.") || text.contains("}”,") {
                    doubled.push(format!("{name}: {text}"));
                }
            }
        }
    }
    assert!(read > 1_000, "{read}");
    assert!(straight.is_empty(), "{straight:#?}");
    assert!(doubled.is_empty(), "{doubled:#?}");
}
