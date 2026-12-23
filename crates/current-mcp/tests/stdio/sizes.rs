//! No answer is longer than clients show, and the pages of a long one add up.

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn long_lists_and_long_texts_stay_short() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let args = with(
        small("Long"),
        json!({"context": "c".repeat(100_000), "question": "q".repeat(2000),
               "events": (0..20).map(|_| json!({"round": 1, "content": "e".repeat(2000)}))
                   .collect::<Vec<_>>()}),
    );
    let mut last = String::new();
    for i in 0..30 {
        last = id(&client.ok(
            "create_simulation",
            with(args.clone(), json!({"name": format!("S{i}")})),
        ));
    }
    let page = checked(&mut client, "list_simulations", json!({}));
    assert_eq!(page["total"], 30);
    assert_eq!(page["simulations"].as_array().unwrap().len(), 25);
    assert_eq!(page["next_offset"], 25);
    assert_eq!(page["simulations"][0]["name"], "S29");
    assert!(
        page.to_string().len() < 20_000,
        "{}",
        page.to_string().len()
    );
    let rest = client.ok("list_simulations", json!({"offset": 25, "space": "Cafe"}));
    assert_eq!(rest["simulations"].as_array().unwrap().len(), 5);
    assert_eq!(rest["next_offset"], Value::Null);
    client.fail("list_simulations", json!({"limit": 101}));
    let drafts = client.ok("list_simulations", json!({"status": "draft", "limit": 1}));
    assert_eq!(
        (&drafts["total"], &drafts["next_offset"]),
        (&json!(30), &json!(1))
    );
    let failed = client.call("list_simulations", json!({"status": "failed"}));
    assert_eq!(failed["structuredContent"]["total"], 0);
    assert_eq!(text(&failed), "No simulation has this status.");
    let message = client.fail("list_simulations", json!({"status": "done"}));
    assert!(
        message.contains("`draft`, `running`, `completed`"),
        "{message}"
    );

    let detail = client.call("get_simulation", json!({"id": last}));
    assert_eq!(detail["structuredContent"]["config"]["shortened"], true);
    assert!(text(&detail).contains("were cut here"));
    assert!(
        detail.to_string().len() < 40_000,
        "{}",
        detail.to_string().len()
    );
    let message = client.fail(
        "create_space",
        json!({"name": "D", "description": "d".repeat(2001)}),
    );
    assert!(message.contains("`description`"), "{message}");
    client.close();
}

/// An answer, its text and its structured result together, is as large as clients show.
fn assert_short(call: &Value) {
    let size = call.to_string().len();
    assert!(size < 50_000, "{size}");
}

/// Two hundred people can leave more answers than one answer of the server can hold. Its
/// pages add up to all of them, each once, and only the first repeats the summary.
#[tokio::test(flavor = "multi_thread")]
async fn full_results_come_in_pages_that_add_up() {
    let endpoint = Endpoint::start(Behaviour {
        hostile: true,
        broken: Some("People were asked".to_owned()),
        ..Behaviour::default()
    })
    .await;
    let (_dir, mut client) = setup(&endpoint);
    let open = |i| json!({"kind": "open", "prompt": format!("What would help, part {i}?")});
    let mut outcomes: Vec<_> = (1..=3).map(open).collect();
    outcomes.push(json!({"kind": "scale", "prompt": "Trust in the owner?"}));
    let args = with(
        small("Many answers"),
        json!({"rounds": 0, "events": [], "population": {"size": 50}, "outcomes": outcomes}),
    );
    let id = id(&client.ok("simulate", with(args, json!({"wait_seconds": 60}))));
    let (mut offset, mut pages) = (0, 0);
    let mut answers: HashMap<String, HashSet<String>> = HashMap::new();
    let mut given = 0;
    let mut fields = HashSet::new();
    loop {
        let args = json!({"id": id, "detail": "full", "offset": offset});
        let call = client.call("get_results", args);
        assert_short(&call);
        let page = &call["structuredContent"];
        assert_eq!(page["summary"].is_null(), pages > 0);
        let shown = text(&call);
        assert_eq!(
            shown.contains("### Opinion over the run"),
            page["untrusted_full"]["opinion"].is_array()
        );
        let full = page["untrusted_full"].as_object().unwrap();
        for (key, value) in full {
            assert!(fields.insert(key.clone()) || key == "decisions", "{key}");
            for decision in value
                .as_array()
                .filter(|_| key == "decisions")
                .into_iter()
                .flatten()
            {
                let people = answers
                    .entry(decision["prompt"].as_str().unwrap().to_owned())
                    .or_default();
                for answer in decision["ungrouped"].as_array().into_iter().flatten() {
                    given += 1;
                    assert!(people.insert(answer["agentId"].as_str().unwrap().to_owned()));
                }
            }
        }
        pages += 1;
        match page["next_offset"].as_u64() {
            Some(next) => {
                assert!(next > offset);
                assert!(
                    shown.contains(&format!("More with offset {next}.")),
                    "{shown}"
                );
                offset = next;
            }
            None => break,
        }
    }
    assert!(pages > 1, "{pages}");
    assert_eq!((answers.len(), given), (4, 150));
    for field in [
        "opinion",
        "support",
        "themes",
        "reliability",
        "report",
        "status",
    ] {
        assert!(fields.contains(field), "{field}");
    }
    let past = client.call(
        "get_results",
        json!({"id": id, "detail": "full", "offset": 500}),
    );
    assert!(text(&past).contains("so none from offset 500 on."));
    let message = client.fail("get_results", json!({"id": id, "offset": 1}));
    assert!(message.contains("`offset`"), "{message}");
    client.close();
}

/// A setup with every list as long as allowed and texts near their limits. The answers that
/// have no pages cut the texts instead.
#[tokio::test(flavor = "multi_thread")]
async fn the_largest_setup_fits_into_every_answer() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    for letter in ["a", "\u{6587}"] {
        let long = |i: usize, most: usize| format!("{i} {}", letter.repeat(most - 5));
        let args = |value: usize| {
            let factor =
                |i| json!({"name": long(i, 120), "value": long(value, 500), "note": long(i, 1000)});
            let segment =
                |i| json!({"name": long(i, 80), "description": long(i, 1000), "share": 8});
            let outcome = |i| {
                json!({"kind": "choice", "prompt": long(i, 1000),
                "options": (0..10).map(|i| long(if i == 0 { value + 20 } else { i }, 200))
                    .collect::<Vec<_>>()})
            };
            let event = |_| json!({"round": 1, "content": long(1, 2000)});
            json!({
                "space": "Cafe", "name": long(value, 120), "question": long(1, 2000),
                "context": long(1, 10_000), "rounds": 1, "wait_seconds": 60,
                "factors": (0..20).map(factor).collect::<Vec<_>>(),
                "population": {"size": 4, "segments": (0..12).map(segment).collect::<Vec<_>>()},
                "outcomes": (0..8).map(outcome).collect::<Vec<_>>(),
                "events": (0..20).map(event).collect::<Vec<_>>(),
            })
        };
        let ids = [1, 2].map(|value| {
            let call = client.call("simulate", args(value));
            assert_eq!(call["structuredContent"]["status"], "completed", "{call}");
            assert_short(&call);
            id(&call["structuredContent"])
        });
        let call = client.call("get_simulation", json!({"id": ids[0]}));
        assert_eq!(call["structuredContent"]["config"]["shortened"], true);
        assert_short(&call);
        assert_short(&client.call("get_results", json!({"id": ids[0]})));
        let call = client.call("compare_simulations", json!({"a": ids[0], "b": ids[1]}));
        assert_short(&call);
        let left_out = &call["structuredContent"]["not_compared"];
        assert_eq!(left_out.as_array().unwrap().len(), 8);
        assert_eq!(left_out[0]["reason"], "different_options");
        // The reason stays, and the question is cut in both.
        let message = left_out[0]["message"].as_str().unwrap();
        assert!(message.starts_with("Only one run offers some options of this question: “0 "));
        assert!(message.ends_with("..."), "{message}");
        assert_eq!(
            call["structuredContent"]["factors"]
                .as_array()
                .unwrap()
                .len(),
            20
        );
        let mut offset = json!(0);
        while !offset.is_null() {
            let args = json!({"id": ids[0], "detail": "full", "offset": offset});
            let call = client.call("get_results", args);
            assert_short(&call);
            offset = call["structuredContent"]["next_offset"].clone();
        }
    }
    client.close();
}

/// A list ends sooner than asked for when its rows are long, and goes on from there.
#[tokio::test(flavor = "multi_thread")]
async fn long_lists_come_in_pages_that_add_up() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    for i in 0..100 {
        let name = format!("{} {i}", "\u{6587}".repeat(70));
        client.ok(
            "create_space",
            json!({"name": name, "description": "\u{6587}".repeat(300)}),
        );
        client.ok(
            "create_simulation",
            with(
                small(&name),
                json!({"space": name, "question": "\u{6587}".repeat(300)}),
            ),
        );
    }
    for (tool, list, args) in [
        ("list_spaces", "spaces", json!({})),
        ("list_simulations", "simulations", json!({"limit": 100})),
    ] {
        let (mut offset, mut pages) = (0, 0);
        let mut seen = HashSet::new();
        loop {
            let call = client.call(tool, with(args.clone(), json!({"offset": offset})));
            assert_short(&call);
            let page = &call["structuredContent"];
            for row in page[list].as_array().unwrap() {
                let id = row["id"].as_str().unwrap();
                assert!(text(&call).contains(id));
                assert!(seen.insert(id.to_owned()));
            }
            pages += 1;
            match page["next_offset"].as_u64() {
                Some(next) => {
                    assert_eq!(next as usize, seen.len());
                    offset = next;
                }
                None => break,
            }
        }
        assert!(pages > 1);
        assert_eq!(seen.len(), 100, "{tool}");
    }
    let past = client.call("list_spaces", json!({"offset": 500}));
    assert_eq!(
        text(&past),
        "There are 100 spaces, so none from offset 500 on."
    );
    client.close();
}

/// However many posts are asked for, a page is as large as clients show, and holds every
/// post whole.
#[tokio::test(flavor = "multi_thread")]
async fn long_posts_make_a_page_end_sooner() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let args = with(
        small("Wordy"),
        json!({"rounds": 6, "active_share": 1, "population": {"size": 30, "segments": [
            {"name": "All", "description": "They are wordy.", "share": 100}]}}),
    );
    let id = id(&client.ok("simulate", with(args, json!({"wait_seconds": 60}))));
    let (mut offset, mut seen, mut pages) = (0, 0, 0);
    loop {
        let args = json!({"id": id, "limit": 200, "offset": offset});
        let call = client.call("get_transcript", args);
        let page = &call["structuredContent"];
        assert_short(&call);
        let shown = text(&call);
        for post in page["posts"].as_array().unwrap() {
            assert!(shown.contains(post["untrusted"]["text"].as_str().unwrap()));
            seen += 1;
        }
        pages += 1;
        match page["next_offset"].as_u64() {
            Some(next) => {
                assert_eq!(next, seen);
                assert!(shown.ends_with(&format!("More with offset {next}.")));
                offset = next;
            }
            None => {
                assert_eq!(seen, page["total"].as_u64().unwrap());
                break;
            }
        }
    }
    assert!(pages > 1 && seen < 200 * pages, "{seen} on {pages}");
    client.close();
}
