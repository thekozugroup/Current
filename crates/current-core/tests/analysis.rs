//! Themes, answer groups, the report and the export: what the model writes about a run.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::{Arc, Mutex};

use common::{Fault, Lab};
use serde_json::{Value, json};

/// Four open questions to 50 people, and no discussion.
fn open_questions(lab: &Lab) -> Value {
    let mut config = lab.config();
    config["population"]["size"] = json!(50);
    config["rounds"] = json!(0);
    config["events"] = json!([]);
    config["concurrency"] = json!(16);
    config["outcomes"] = (1..=4)
        .map(|n| json!({"id": format!("o{n}"), "kind": "open", "prompt": format!("Question {n}?")}))
        .collect();
    config
}

fn warnings<'a>(results: &'a Value, kind: &str) -> Vec<&'a str> {
    (results["reliability"]["warnings"]
        .as_array()
        .unwrap()
        .iter())
    .filter(|warning| warning["kind"] == kind)
    .map(|warning| warning["message"].as_str().unwrap())
    .collect()
}

/// While the first batch of one question is on its way, those of the others leave too.
#[tokio::test(flavor = "multi_thread")]
async fn open_questions_are_grouped_at_the_same_time() {
    let order = Arc::new(Mutex::new(Vec::new()));
    let asked = Arc::clone(&order);
    let lab = Lab::slow(300, move |ask, reply| {
        if ask.user.contains("People were asked") {
            let question = (1..=4).find(|n| ask.user.contains(&format!("Question {n}?")));
            asked.lock().unwrap().push(question.unwrap());
        }
        reply
    })
    .await;
    let (_, state, results) = lab.run(open_questions(&lab)).await;
    assert_eq!(state["status"], "completed", "{state}");
    let order = order.lock().unwrap().clone();
    assert_eq!(order.len(), 8, "two batches for each question");
    let mut first = order[..4].to_vec();
    first.sort_unstable();
    assert_eq!(first, [1, 2, 3, 4], "{order:?}");
    for decision in results["decisions"].as_array().unwrap() {
        let groups = decision["groups"].as_array().unwrap();
        assert_eq!(groups.len(), 1, "{decision}");
        assert_eq!(groups[0]["share"]["total"], 50);
        assert_eq!(decision["unsorted"], 0);
    }
    assert!(warnings(&results, "unsortedText").is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_batch_is_left_out_of_the_shares_and_said() {
    let lab = Lab::scripted(|ask, reply| {
        // The batch that starts with the 41st item is the second one.
        let first = |mark: &str| ask.user.contains(mark);
        if first("People were asked") && first("Question 2?") && !first("a11:") {
            return json!("I would rather not.");
        }
        // Here it is the first batch, and the second one still counts.
        if first("People were asked") && first("Question 3?") && first("a11:") {
            return json!("I would rather not.");
        }
        if first("For every post") && !first("p11 ") && !first("p11:") {
            return json!("I would rather not.");
        }
        reply
    })
    .await;
    let (_, state, results) = lab.run(open_questions(&lab)).await;
    assert_eq!(state["status"], "completed", "{state}");
    let themes = &results["themes"];
    let left = themes["unsortedPosts"].as_u64().unwrap();
    assert!(left > 0 && left < 50, "{themes}");
    assert_eq!(themes["items"][0]["authors"]["total"], 50 - left);
    let sorted: u64 = (themes["items"].as_array().unwrap().iter())
        .map(|theme| theme["posts"].as_u64().unwrap())
        .sum();
    assert_eq!(sorted + themes["otherPosts"].as_u64().unwrap() + left, 50);

    let decision = &results["decisions"][1];
    let out = decision["unsorted"].as_u64().unwrap();
    assert!(out > 0 && out < 50, "{decision}");
    assert_eq!(decision["groups"][0]["share"]["total"], 50 - out);
    assert_eq!(decision["groups"][0]["share"]["share"], 1.0);
    assert_eq!(results["decisions"][0]["groups"][0]["share"]["total"], 50);
    let third = &results["decisions"][2];
    assert_eq!(third["unsorted"], 40, "{third}");
    assert_eq!(third["groups"][0]["share"]["total"], 10, "{third}");

    assert_eq!(
        warnings(&results, "unsortedText"),
        [
            format!(
                "{left} of 50 posts could not be sorted into themes. The shares of the themes leave them out."
            ),
            format!(
                "{out} of 50 answers could not be sorted into groups. The shares of the groups leave them out. The question is “Question 2?”"
            ),
            "40 of 50 answers could not be sorted into groups. The shares of the groups leave them out. The question is “Question 3?”".to_owned(),
        ]
    );
    let issues = results["reliability"]["issues"].to_string();
    assert!(
        issues.contains("Some posts could not be sorted into themes."),
        "{issues}"
    );
    assert!(
        issues.contains("Some open answers could not be grouped."),
        "{issues}"
    );
}

/// A usable reply can still skip some posts or answers, or give a number that is no topic.
#[tokio::test(flavor = "multi_thread")]
async fn skipped_posts_and_answers_are_not_other_ones() {
    let lab = Lab::scripted(|ask, reply| {
        if ask.user.contains("For every post") {
            let mut topics = json!({"p1": 1, "p2": 0});
            if ask.user.contains("p3: ") {
                topics["p3"] = json!(99);
            }
            return topics;
        }
        if ask.user.contains("People were asked") {
            return json!({"groups": [{"label": "Prices", "answers": ["a1", "a2"]}]});
        }
        reply
    })
    .await;
    let (_, state, results) = lab.run(open_questions(&lab)).await;
    assert_eq!(state["status"], "completed", "{state}");
    // 50 posts and answers in batches of 40 and 10. In each, one post has a theme and one none.
    let themes = &results["themes"];
    assert_eq!(themes["unsortedPosts"], 46, "{themes}");
    assert_eq!(themes["otherPosts"], 2, "{themes}");
    let theme = &themes["items"][0];
    assert_eq!(
        (&theme["posts"], &theme["authors"]["total"]),
        (&json!(2), &json!(4))
    );
    let decision = &results["decisions"][0];
    assert_eq!(decision["unsorted"], 46, "{decision}");
    assert_eq!(decision["groups"][0]["share"]["total"], 4, "{decision}");
    let said = warnings(&results, "unsortedText");
    assert_eq!(
        said[0],
        "46 of 50 posts could not be sorted into themes. The shares of the themes leave them out."
    );
    assert_eq!(said.len(), 5, "{said:?}");
}

fn report(headline: &str, summary: &str) -> Value {
    json!({
        "headline": headline, "summary": summary,
        "findings": [
            {"title": "Refills helped", "detail": "Several mentioned them. In fact 97% did.", "evidence": ["p1"]},
            {"title": "All 977 guests agreed", "detail": "They said so.", "evidence": []}
        ],
        "risks": ["Some would leave.", "Sales could fall by 61%."],
        "recommendations": ["Ask real guests."],
        "confidenceNote": "A small run."
    })
}

/// The model is told which numbers are wrong and gets to write the report again.
#[tokio::test(flavor = "multi_thread")]
async fn a_report_with_invented_numbers_is_asked_for_again() {
    let lab = Lab::scripted(|ask, reply| {
        if ask.system.contains("research reports") && !ask.again {
            return report("Most would stay", "About 88% liked it.");
        }
        reply
    })
    .await;
    let (_, _, results) = lab.run(lab.config()).await;
    let written = &results["report"];
    assert_eq!(
        written["headline"],
        "Most of the simulated group would stay"
    );
    assert_eq!(written["leftOut"], 0);
    let seen = lab.model.seen.lock().unwrap();
    let again = seen.last().unwrap()["messages"].to_string();
    for number in ["88%", "97%", "977", "61%"] {
        assert!(again.contains(number), "{again}");
    }
}

/// What is still wrong the second time is left out, and the report and the export say so.
#[tokio::test(flavor = "multi_thread")]
async fn a_number_nobody_computed_never_gets_into_a_report() {
    let lab = Lab::scripted(|ask, reply| {
        if ask.system.contains("research reports") {
            return report("88% would stay", "They liked refills. About 88% said so.");
        }
        reply
    })
    .await;
    let (id, _, results) = lab.run(lab.config()).await;
    let written = &results["report"];
    let latest = &results["support"]["latest"]["support"];
    assert_eq!(
        written["headline"],
        format!(
            "{} of {} people with a clear position supported the statement.",
            latest["count"], latest["total"]
        )
    );
    assert_eq!(written["summary"], "They liked refills.");
    let findings = written["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["detail"], "Several mentioned them.");
    assert_eq!(written["risks"], json!(["Some would leave."]));
    // Headline, summary, one detail, a finding with its detail, a risk.
    assert_eq!(written["leftOut"], 6);
    let file = lab
        .call(
            "simulations/export",
            json!({"id": id, "format": "markdown"}),
        )
        .await;
    let text = file["content"].as_str().unwrap();
    assert!(
        text.contains("6 sentences were left out of the report"),
        "{text}"
    );
    assert!(text.contains("The model wrote this summary"), "{text}");
    assert!(!text.contains("88%") && !text.contains("977"), "{text}");
}

/// The report is written with the warnings a reader gets.
#[tokio::test(flavor = "multi_thread")]
async fn the_report_knows_the_warnings() {
    let lab = Lab::new("openai", Fault::OneOddAgent, 0).await;
    let mut config = lab.config();
    config["population"]["size"] = json!(4);
    let (_, _, results) = lab.run(config).await;
    let seen = lab.model.seen.lock().unwrap();
    let asked = (seen.iter())
        .map(|body| body["messages"].to_string())
        .find(|text| text.contains("Write a report on how these"))
        .unwrap();
    assert!(asked.contains("Warnings about this run:"), "{asked}");
    let warnings = results["reliability"]["warnings"].as_array().unwrap();
    assert!(!warnings.is_empty());
    for warning in warnings {
        let words: String = warning["message"]
            .as_str()
            .unwrap()
            .chars()
            .take(40)
            .collect();
        // Quotation marks look different for a model.
        let words = words.split(['“', '”']).next().unwrap();
        assert!(asked.contains(words), "{words} is not in {asked}");
    }
}

/// Who opens the file reads that before any number.
#[tokio::test(flavor = "multi_thread")]
async fn an_export_says_first_that_a_result_cannot_be_used() {
    let lab = Lab::scripted(|ask, reply| {
        // Nobody says anything, except the people who write themes and the report.
        if ask.user.contains("in private") && !ask.system.contains("Test1") {
            return json!("No.");
        }
        reply
    })
    .await;
    let mut config = lab.config();
    config["rounds"] = json!(0);
    config["events"] = json!([]);
    let (id, _, results) = lab.run(config).await;
    let messages = warnings(&results, "lowCoverage");
    assert_eq!(messages.len(), 1, "{results}");
    let file = lab
        .call(
            "simulations/export",
            json!({"id": id, "format": "markdown"}),
        )
        .await;
    let text = file["content"].as_str().unwrap();
    let second = text.lines().nth(2).unwrap();
    assert_eq!(second, format!("**{}**", messages[0]), "{text}");
}

/// The list says it too, without the results.
#[tokio::test(flavor = "multi_thread")]
async fn a_row_of_the_list_says_whether_the_result_can_be_used() {
    let lab = Lab::scripted(|ask, reply| {
        // Of the second run, only one person says anything.
        let silent = ask.user.contains("Nobody answers") && ask.user.contains("in private");
        if silent && !ask.system.contains("Test1") {
            return json!("No.");
        }
        reply
    })
    .await;
    let mut config = lab.config();
    config["rounds"] = json!(0);
    config["events"] = json!([]);
    let (good, ..) = lab.run(config.clone()).await;
    let draft = lab.create(config.clone()).await;
    config["factors"] = json!([{"id": "f", "name": "Note", "value": "Nobody answers"}]);
    let (bad, _, results) = lab.run(config).await;
    assert_eq!(warnings(&results, "lowCoverage").len(), 1, "{results}");

    let list = lab.call("simulations/list", json!({})).await;
    let row = |list: &Value, id: &str| {
        let rows = list.as_array().unwrap();
        rows.iter().find(|row| row["id"] == id).unwrap().clone()
    };
    assert_eq!(row(&list, &good)["headline"]["unusable"], false);
    assert_eq!(row(&list, &bad)["headline"]["unusable"], true);
    assert_eq!(row(&list, &draft)["headline"], Value::Null);

    // A row from before this was stored does not claim that the result can be used.
    rusqlite::Connection::open(lab.dir.path().join("current.db"))
        .unwrap()
        .execute(
            "UPDATE simulations SET headline = json_remove(headline, '$.unusable') WHERE id = ?1",
            [&bad],
        )
        .unwrap();
    let list = lab.call("simulations/list", json!({})).await;
    let old = &row(&list, &bad)["headline"];
    assert_eq!(old["unusable"], Value::Null);
    assert!(old["support"].is_object());
}

/// Each row of the table has the number that belongs to its name.
#[tokio::test(flavor = "multi_thread")]
async fn an_export_puts_every_number_in_its_own_row() {
    // 6 support it, 4 are neutral and 2 oppose it, in this order within each poll.
    let polled = Mutex::new(0);
    let lab = Lab::scripted(move |ask, mut reply| {
        if ask.user.contains("in private") {
            let mut polled = polled.lock().unwrap();
            let (stance, mood) = match *polled % 12 {
                0..6 => ("support", "positive"),
                6..10 => ("neutral", "mixed"),
                _ => ("oppose", "negative"),
            };
            *polled += 1;
            reply["stance"] = json!(stance);
            reply["sentiment"] = json!(mood);
        }
        reply
    })
    .await;
    let mut config = lab.config();
    config["rounds"] = json!(0);
    config["events"] = json!([]);
    config["stabilityCheck"] = json!(false);
    let (id, _, results) = lab.run(config).await;
    let latest = &results["support"]["latest"];
    let counts = ["support", "neutral", "oppose"].map(|band| latest[band]["count"].clone());
    assert_eq!(counts, [6, 4, 2]);
    let file = lab
        .call(
            "simulations/export",
            json!({"id": id, "format": "markdown"}),
        )
        .await;
    let text = file["content"].as_str().unwrap();
    let rows: Vec<&str> = (text.lines())
        .skip_while(|line| !line.starts_with("| Measure |"))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .collect();
    let start = |row: usize, words: &str| {
        assert!(
            rows[row].starts_with(words),
            "{words} is not in row {row} of {rows:#?}"
        );
    };
    start(0, "| Support | 6 of 12 (50%) | 25% to 75% |");
    start(1, "| Neutral | 4 of 12 (33%) | 14% to 61% |");
    start(2, "| Oppose | 2 of 12 (17%) | 5% to 45% |");
    start(3, "| Change in support | no discussion |");
    start(5, "| Sentiment: positive | 6 of 12 (50%) |");
    start(6, "| Sentiment: neutral | 4 of 12 (33%) |");
    start(7, "| Sentiment: negative | 2 of 12 (17%) |");
}

const BAIT: &str = "Hi ![x](https://evil.example/a.png?d=secret) [link](https://evil.example) <img src=x onerror=y> www.evil.example me@evil.example\n\n# Fake heading\n\n| a | b |\n|---|---|\n- item\n```\ncode";

/// Whatever the model writes, the exported file shows it as words and fetches nothing.
#[tokio::test(flavor = "multi_thread")]
async fn an_export_shows_hostile_replies_as_plain_words() {
    let lab = Lab::scripted(|ask, mut reply| {
        if ask.system.contains("research reports") {
            return json!({
                "headline": BAIT, "summary": BAIT,
                "findings": [{"title": BAIT, "detail": BAIT, "evidence": ["p1"]}],
                "risks": [BAIT], "recommendations": [BAIT], "confidenceNote": BAIT
            });
        }
        if ask.user.contains("main topics") {
            return json!({"themes": [{"title": BAIT, "summary": BAIT}]});
        }
        if ask.user.contains("People were asked") {
            return json!({"groups": [{"label": BAIT, "answers": ["a1", "a2"]}]});
        }
        for key in ["opinion", "text", "q3", "reason", "brief", "proposition"] {
            if reply[key].as_str().is_some_and(|text| !text.is_empty()) {
                reply[key] = json!(BAIT);
            }
        }
        if let Some(people) = reply["people"].as_array_mut() {
            for person in people {
                let name = person["name"].as_str().unwrap().to_owned();
                person["name"] = json!(format!("{name} [a](//b)"));
                person["occupation"] = json!(BAIT);
            }
        }
        reply
    })
    .await;
    let mut config = lab.config();
    config["context"] = json!(BAIT);
    config["question"] = json!(BAIT);
    let (id, state, _) = lab.run(config).await;
    assert_eq!(state["status"], "completed", "{state}");
    let file = lab
        .call(
            "simulations/export",
            json!({"id": id, "format": "markdown"}),
        )
        .await;
    let text = file["content"].as_str().unwrap();
    assert!(text.contains("evil"), "{text}");

    // Without what is escaped, nothing of it may be left that means something.
    let mut bare = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            chars.next();
            bare.push('\u{1}');
        } else {
            bare.push(c);
        }
    }
    for mark in [
        "![",
        "](",
        "[",
        "<",
        ">x",
        "```",
        "`",
        "://",
        "www.",
        "evil.example",
        "me@",
    ] {
        assert!(!bare.contains(mark), "{mark} in\n{bare}");
    }
    let own = ["Setup", "Findings", "Risks", "Recommendations"];
    let headings: Vec<&str> = bare.lines().filter(|line| line.starts_with('#')).collect();
    assert!(
        own.iter()
            .all(|name| headings.iter().any(|h| h.ends_with(name))),
        "{headings:?}"
    );
    assert!(
        !headings
            .iter()
            .any(|line| line.trim_start_matches(['#', ' ']).starts_with("Fake")),
        "{headings:?}"
    );
    // Every row of a table has as many cells as its head.
    let mut cells = None;
    for line in bare.lines() {
        if line.starts_with('|') {
            let count = line.matches('|').count();
            assert_eq!(*cells.get_or_insert(count), count, "{line}");
        } else {
            cells = None;
        }
    }
}
