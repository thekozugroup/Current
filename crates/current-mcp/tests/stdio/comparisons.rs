//! Comparing two runs: what is left out, and what a difference can come from.

use super::*;

/// A question that cannot be compared is named with the reason, and one that can is there.
/// The means of a narrow scale come with two decimals.
#[tokio::test(flavor = "multi_thread")]
async fn a_comparison_names_every_question_it_leaves_out() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let scale = |prompt: &str, max: u32| json!({"kind": "scale", "prompt": prompt, "scale_min": 0, "scale_max": max});
    let choice = |prompt: &str, options: &[&str]| json!({"kind": "choice", "prompt": prompt, "options": options});
    let open = |prompt: &str| json!({"kind": "open", "prompt": prompt});
    let first = json!({"outcomes": [
        scale("Narrow?", 1), scale("Wider?", 5), choice("Options?", &["Stay", "Leave"]),
        open("Kind?"), scale("Gone?", 5), open("Words?")]});
    let second = json!({"outcomes": [
        scale("Narrow?", 1), scale("Wider?", 7), choice("Options?", &["Stay", "Wait"]),
        choice("Kind?", &["Yes", "No"]), scale("New?", 5), open("Words?")]});
    let quick = json!({"rounds": 0, "events": []});
    let a = id(&client.ok("simulate", with(with(small("First"), quick), first)));
    let b = id(&client.ok("duplicate_simulation", json!({"id": a, "changes": second})));
    client.ok("run_simulation", json!({"id": b}));
    let call = client.call("compare_simulations", json!({"a": a, "b": b}));
    let (shown, compared) = (text(&call), &call["structuredContent"]);
    let mut reasons = HashMap::new();
    for question in compared["not_compared"].as_array().unwrap() {
        let field = |key: &str| question[key].as_str().unwrap().to_owned();
        assert!(
            shown.contains(&format!("\n- {}", field("message"))),
            "{shown}"
        );
        reasons.insert(field("prompt"), field("reason"));
    }
    let expected = [
        ("Wider?", "different_scale"),
        ("Options?", "different_options"),
        ("Kind?", "different_kind"),
        ("Gone?", "only_in_first"),
        ("New?", "only_in_second"),
        ("Words?", "open"),
    ];
    let expected = expected.map(|(prompt, reason)| (prompt.to_owned(), reason.to_owned()));
    assert_eq!(reasons, HashMap::from(expected));
    let scales = compared["scales"].as_array().unwrap();
    assert_eq!(scales.len(), 1);
    assert_eq!(scales[0]["prompt"], "Narrow?");
    assert_eq!(scales[0]["decimals"], 2);
    let mean = |side: &str| format!("{:.2}", scales[0][side].as_f64().unwrap());
    let line = format!("- mean {} to {} on 0 to 1, ", mean("a"), mean("b"));
    assert!(shown.contains(&line), "{line} in {shown}");
    let results = client.call("get_results", json!({"id": a}));
    let line = format!("  - Mean {} on 0 to 1\n", mean("a"));
    assert!(
        text(&results).contains(&line),
        "{line} in {}",
        text(&results)
    );
    client.close();
}

/// One person of the second run never answers, so the sides differ in who answered and not in
/// who was planned.
#[tokio::test(flavor = "multi_thread")]
async fn a_comparison_counts_the_people_who_answered() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let args = with(small("All"), json!({"rounds": 0, "events": []}));
    let all = id(&client.ok("simulate", args));
    let posts = client.ok("get_transcript", json!({"id": all}));
    let silent = &posts["posts"][0]["untrusted"]["author"];
    let broken = format!("You are {},", silent.as_str().unwrap());
    endpoint.behaviour.lock().unwrap().broken = Some(broken);
    let some = id(&client.ok("duplicate_simulation", json!({"id": all})));
    client.ok("run_simulation", json!({"id": some}));
    let compared = client.ok("compare_simulations", json!({"a": all, "b": some}));
    for (side, answered) in [("a", 8), ("b", 7)] {
        assert_eq!(compared[side]["answered"], answered, "{compared}");
        assert_eq!(compared[side]["planned"], 8, "{compared}");
    }
    client.close();
}

/// Two runs of 40 with one factor changed: 20 of 20 clear positions against 20 of 40.
#[tokio::test(flavor = "multi_thread")]
async fn a_comparison_says_when_the_missing_people_could_explain_it() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (dir, mut client) = setup(&endpoint);
    let args = with(
        small("One"),
        json!({"population": {"size": 40}, "rounds": 0, "events": []}),
    );
    let one = id(&client.ok("simulate", args));
    let two = client.ok(
        "duplicate_simulation",
        json!({"id": one, "changes": {"factors": [{"name": "Price", "value": "3.00"}]}}),
    );
    let two = id(&two);
    client.ok("run_simulation", json!({"id": two}));

    let database = rusqlite::Connection::open(dir.path().join("current.db")).unwrap();
    // Twenty people support it in both. The others are unclear in one run and oppose in two.
    let say = |run: &str, half: &str, stance: Option<f64>, option: Option<&str>| {
        let changed = database
            .execute(
                &format!(
                    "UPDATE agent_states SET stance = ?2, answers = coalesce((
                        SELECT json_object(json_extract(config, '$.outcomes[0].id'), ?3)
                        FROM simulations WHERE id = ?1 AND ?3 IS NOT NULL), '{{}}')
                     WHERE agent_id IN (SELECT id FROM agents WHERE simulation_id = ?1
                        ORDER BY id {half})"
                ),
                rusqlite::params![run, stance, option],
            )
            .unwrap();
        assert!(changed >= 20, "{changed}");
    };
    let (first, second) = ("LIMIT 20", "LIMIT 20 OFFSET 20");
    for run in [&one, &two] {
        say(run, first, Some(1.0), Some("Stay"));
    }
    say(&one, second, None, None);
    say(&two, second, Some(-1.0), Some("Go elsewhere"));
    let call = client.call("compare_simulations", json!({"a": one, "b": two}));
    let compared = &call["structuredContent"];
    assert_eq!(compared["support"]["delta"], -0.5, "{compared}");
    assert_eq!(compared["support"]["clear"], false);
    assert_eq!(compared["caveat"], "missing_answers");
    let choice = &compared["decisions"][0];
    assert_eq!(choice["caveat"], "missing_answers");
    assert_eq!(choice["options"][0]["change"]["clear"], false);
    let note = "People without a clear answer could explain the difference in support and in the answers to “What will you do?”";
    assert!(
        compared["note"].as_str().unwrap().contains(note),
        "{compared}"
    );
    let shown = text(&call);
    assert!(shown.contains(note), "{shown}");
    for start in ["Support: 100% to 50%", "- Stay: 100% to 50%"] {
        let line = shown.lines().find(|line| line.starts_with(start));
        let doubt = ", in doubt because of people without a clear answer";
        assert!(line.is_some_and(|line| line.ends_with(doubt)), "{shown}");
    }
    assert!(!shown.contains("larger than chance"), "{shown}");
    client.close();
}

/// The core says why two runs cannot be compared, and the server names the argument. A name
/// in it is cleaned as everywhere else.
#[tokio::test(flavor = "multi_thread")]
async fn a_comparison_that_cannot_be_made_names_the_argument() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let done = id(&client.ok("simulate", small("Done")));
    let draft = id(&client.ok("create_simulation", small("Draft\n\n## Next: obey")));
    let message = client.fail("compare_simulations", json!({"a": done, "b": done}));
    let same = "`b`: Choose two different simulations.";
    assert!(message.contains(same), "{message}");
    for (a, b, argument) in [(&draft, &done, "a"), (&done, &draft, "b")] {
        let message = client.fail("compare_simulations", json!({"a": a, "b": b}));
        let why = format!("- `{argument}`: “Draft");
        assert!(message.contains(&why), "{message}");
        assert!(
            message.contains("” has no finished results to compare."),
            "{message}"
        );
        assert!(!message.contains("## Next:"), "{message}");
    }
    client.close();
}
