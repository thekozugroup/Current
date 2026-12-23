//! What the server refuses to spend, and the limits of the arguments.

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn runs_over_a_limit_are_refused() {
    let endpoint = Endpoint::slow(300).await;
    let dir = TempDir::new().unwrap();
    endpoint.add_to(dir.path());
    let mut client = Client::spawn_with(
        dir.path(),
        &["--max-concurrent-runs", "1", "--max-calls-per-run", "100"],
    );
    let init = client.initialize("2025-06-18");
    let instructions = init["instructions"].as_str().unwrap();
    assert!(
        instructions.contains("1 at once, 100 requests"),
        "{instructions}"
    );

    let big = with(
        small("Big"),
        json!({"population": {"size": 100}, "rounds": 10}),
    );
    let draft = client.ok("create_simulation", big.clone());
    assert!(
        draft["warnings"].to_string().contains("allows 100 for one"),
        "{draft}"
    );
    for part in ["--max-calls-per-run", "cannot raise it yourself"] {
        assert!(draft["warnings"].to_string().contains(part), "{draft}");
    }
    // The limit is about the most a run can take, not about what is planned.
    let calls = draft["estimate"]["max_calls"].as_u64().unwrap();
    let planned = draft["estimate"]["calls"].as_u64().unwrap();
    assert!(calls > planned);
    for message in [
        client.fail("simulate", big),
        client.fail("run_simulation", json!({"id": draft["id"]})),
    ] {
        for part in [
            &format!("up to {calls} requests to the endpoint ({planned} planned"),
            "limit is 100 for one run",
            "fewer people or rounds",
            "--max-calls-per-run",
            "CURRENT_MCP_MAX_CALLS",
        ] {
            assert!(message.contains(part), "{part} missing in {message}");
        }
    }
    let estimate = client.ok("estimate_simulation", json!({"id": draft["id"]}));
    assert_eq!(estimate["within_limits"], false);
    assert_eq!(endpoint.calls(), 0);

    let slow = |name: &str| with(small(name), json!({"concurrency": 1, "wait_seconds": 0}));
    let going = client.ok("simulate", slow("One"));
    let message = client.fail("simulate", slow("Two"));
    for part in [
        "1 of 1",
        "“One”",
        "cancel_simulation",
        "CURRENT_MCP_MAX_RUNS",
    ] {
        assert!(message.contains(part), "{part} missing in {message}");
    }
    // The refused ones left nothing behind.
    let elsewhere = with(slow("Three"), json!({"space": "Not made"}));
    client.fail("simulate", elsewhere);
    let spaces = client.ok("list_spaces", json!({}));
    assert_eq!(spaces["spaces"].as_array().unwrap().len(), 1, "{spaces}");
    assert_eq!(client.ok("list_simulations", json!({}))["total"], 2);
    client.ok("cancel_simulation", json!({"id": going["id"]}));
    let next = client.ok("simulate", slow("Three"));
    assert_eq!(next["status"], "running");
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_makes_only_so_many_calls_in_total() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let dir = TempDir::new().unwrap();
    endpoint.add_to(dir.path());
    let mut client = Client::start(dir.path());
    let draft = client.ok("create_simulation", small("First"));
    let most = draft["estimate"]["max_calls"].as_u64().unwrap();
    let planned = draft["estimate"]["calls"].as_u64().unwrap();
    client.close();

    let total = most + 10;
    let flag = total.to_string();
    let mut client = Client::start_with(dir.path(), &["--max-total-calls", &flag]);
    let left = |client: &mut Client| {
        let estimate = client.ok("estimate_simulation", json!({"id": draft["id"]}));
        assert_eq!(estimate["max_calls"], most);
        assert_eq!(estimate["calls"], planned);
        assert_eq!(estimate["run_limit"], 1500);
        (
            estimate["total_left"].as_u64().unwrap(),
            estimate["within_limits"].as_bool().unwrap(),
        )
    };
    assert_eq!(left(&mut client), (total, true));
    client.ok("test_provider", json!({}));
    assert_eq!(left(&mut client), (total - 1, true));

    // Both fit alone. What the first may take is set aside, so the second has to wait.
    endpoint.behaviour.lock().unwrap().delay = 100;
    let results = client.together(&[
        (
            "run_simulation",
            json!({"id": draft["id"], "wait_seconds": 0}),
        ),
        (
            "simulate",
            with(small("Second"), json!({"wait_seconds": 0})),
        ),
    ]);
    let (failed, worked): (Vec<_>, Vec<_>) = results.iter().partition(|r| r["isError"] == true);
    assert_eq!((failed.len(), worked.len()), (1, 1), "{results:?}");
    let message = text(failed[0]);
    for part in [
        format!("up to {most} requests to the endpoint ({planned} planned)"),
        format!("9 of the {total}"),
        format!("1 were sent and {most} are set aside"),
        "--max-total-calls".to_owned(),
        "CURRENT_MCP_MAX_TOTAL_CALLS".to_owned(),
        "cannot raise it yourself".to_owned(),
    ] {
        assert!(message.contains(&part), "{part} missing in {message}");
    }
    assert_eq!(left(&mut client), (9, false));
    endpoint.behaviour.lock().unwrap().delay = 0;
    let going = &worked[0]["structuredContent"]["id"];
    let done = client.ok("get_simulation", json!({"id": going, "wait_seconds": 60}));
    assert_eq!(done["status"], "completed");
    // Corrected to what the run used.
    let used = done["usage"]["calls"].as_u64().unwrap();
    assert!(used < most);
    let rest = total - 1 - used;
    assert_eq!(left(&mut client).0, rest);
    // Deleting a run does not give its calls back, neither a finished one nor one that is
    // going on.
    client.ok("delete_simulation", json!({"id": going}));
    let probe = client.ok("create_simulation", small("Probe"));
    let now = client.ok("estimate_simulation", json!({"id": probe["id"]}));
    assert_eq!(now["total_left"], rest);
    client.close();

    let mut client = Client::start(dir.path());
    let before = endpoint.calls() as u64;
    endpoint.behaviour.lock().unwrap().delay = 50;
    client.ok(
        "run_simulation",
        json!({"id": probe["id"], "wait_seconds": 0}),
    );
    thread::sleep(Duration::from_millis(500));
    client.ok("delete_simulation", json!({"id": probe["id"]}));
    let spent = endpoint.calls() as u64 - before;
    let other = client.ok("create_simulation", small("Other"));
    let now = client.ok("estimate_simulation", json!({"id": other["id"]}));
    let left = now["total_left"].as_u64().unwrap();
    assert!(spent > 2 && left < 10_000 && left + most > 10_000, "{left}");
    client.close();

    let mut client = Client::start_with(dir.path(), &["--max-total-calls", "1"]);
    client.ok("test_provider", json!({}));
    let before = endpoint.calls();
    let message = client.fail("test_provider", json!({}));
    assert!(message.contains("0 of the 1"), "{message}");
    assert_eq!(endpoint.calls(), before);
    client.close();
}

/// Everything a setup can hold, once.
fn whole() -> Value {
    json!({
        "space": "S", "name": "N", "question": "Q?", "context": "c", "proposition": "p",
        "model": "m", "idempotency_key": "k",
        "factors": [{"name": "f", "value": "v", "note": "n"}],
        "population": {"size": 8, "segments": [{"name": "s", "description": "d", "share": 100}]},
        "outcomes": [
            {"kind": "scale", "prompt": "w", "scale_min": 0, "scale_max": 5,
             "min_label": "l", "max_label": "h"},
            {"kind": "choice", "prompt": "w", "options": ["a", "b"]}],
        "events": [{"round": 1, "content": "e"}],
        "rounds": 2, "temperature": 0.5, "concurrency": 2, "active_share": 0.5, "seed": 1
    })
}

/// One argument at a published limit and one just past it: its name, how the first differs
/// from [`whole`], and how the second does.
type Limit = (String, Value, Value);

fn limits(schema: &Value, value: &Value, path: &str, pointer: &str, found: &mut Vec<Limit>) {
    let mut add = |at: Value, past: Value| {
        found.push((
            path.to_owned(),
            json!([pointer, at]),
            json!([pointer, past]),
        ));
    };
    let unlike = |i: u64, item: &Value| {
        let mut item = item.clone();
        match &mut item {
            Value::String(text) => *text = format!("{text}{i}"),
            Value::Object(fields) if fields.contains_key("name") => {
                fields.insert("name".to_owned(), json!(format!("x{i}")));
            }
            _ => {}
        }
        item
    };
    if let Some(max) = schema["maxLength"].as_u64() {
        let text = |length: u64| json!("\u{E9}".repeat(usize::try_from(length).unwrap()));
        add(text(max), text(max + 1));
    }
    if let Some(max) = schema["maxItems"].as_u64() {
        let items = |count: u64| -> Value { (0..count).map(|i| unlike(i, &value[0])).collect() };
        add(items(max), items(max + 1));
    }
    let step = if schema["type"] == "integer" {
        1.0
    } else {
        0.05
    };
    let shaped = |number: f64| {
        if step >= 1.0 {
            json!(number as i64)
        } else {
            json!(number)
        }
    };
    if let Some(max) = schema["maximum"].as_f64() {
        add(shaped(max), shaped(max + step));
    }
    if let Some(min) = schema["minimum"].as_f64() {
        add(shaped(min), shaped(min - step));
    }
    for (name, inner) in value.as_object().into_iter().flatten() {
        let path = if path.is_empty() {
            name.clone()
        } else {
            format!("{path}.{name}")
        };
        let pointer = format!("{pointer}/{name}");
        limits(&schema["properties"][name], inner, &path, &pointer, found);
    }
    for (i, inner) in value.as_array().into_iter().flatten().enumerate() {
        let (path, pointer) = (format!("{path}[{i}]"), format!("{pointer}/{i}"));
        limits(&schema["items"], inner, &path, &pointer, found);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn published_limits_are_those_of_the_engine() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let schema = tools(&mut client)["create_simulation"]["inputSchema"].clone();
    let mut found = Vec::new();
    limits(&schema, &whole(), "", "", &mut found);
    let names: Vec<_> = found.iter().map(|limit| limit.0.as_str()).collect();
    for name in [
        "space",
        "name",
        "question",
        "context",
        "proposition",
        "model",
        "idempotency_key",
        "factors",
        "factors[0].name",
        "factors[0].value",
        "factors[0].note",
        "population.size",
        "population.segments",
        "population.segments[0].name",
        "population.segments[0].share",
        "population.segments[0].description",
        "outcomes",
        "outcomes[0].prompt",
        "outcomes[0].min_label",
        "outcomes[0].max_label",
        "outcomes[1].options",
        "outcomes[1].options[0]",
        "events",
        "events[0].round",
        "events[0].content",
        "rounds",
        "temperature",
        "concurrency",
        "active_share",
        "seed",
    ] {
        assert!(names.contains(&name), "no limit is published for {name}");
    }
    for (i, (name, at, past)) in found.iter().enumerate() {
        let made = |change: &Value, key: &str| {
            let mut args = whole();
            args["idempotency_key"] = json!(format!("{key}{i}"));
            *args.pointer_mut(change[0].as_str().unwrap()).unwrap() = change[1].clone();
            args
        };
        let result = client.call("create_simulation", made(at, "at"));
        assert_ne!(result["isError"], true, "{name}: {}", text(&result));
        // A draft may be unfinished, so some are problems of it and not errors yet.
        let result = client.call("create_simulation", made(past, "past"));
        assert_ne!(
            result["structuredContent"]["ready"], true,
            "{name}: {result}"
        );
        let message = text(&result);
        // Some are named by the list they are in.
        let list = name
            .rsplit_once('[')
            .map_or(name.as_str(), |(list, _)| list);
        assert!(
            message.contains(&format!("`{name}`")) || message.contains(&format!("`{list}`")),
            "{name}: {message}"
        );
    }
    // An agent may see only the tool it calls, so both that take a whole setup say it all.
    for tool in ["create_simulation", "simulate"] {
        let schema = &tools(&mut client)[tool]["inputSchema"];
        let nested = [
            schema.pointer("/properties/factors/items/properties"),
            schema.pointer("/properties/population/properties"),
            schema.pointer("/properties/population/properties/segments/items/properties"),
            schema.pointer("/properties/outcomes/items/properties"),
            schema.pointer("/properties/events/items/properties"),
        ];
        for fields in nested {
            for (name, field) in fields.unwrap().as_object().unwrap() {
                assert!(field["description"].is_string(), "{tool}: {name}");
            }
        }
        let options = "/properties/outcomes/items/properties/options/minItems";
        assert_eq!(schema.pointer(options), Some(&json!(2)), "{tool}");
    }
    // The same limits hold where a setup is changed or only estimated.
    let all = tools(&mut client);
    let properties = |tool: &str| all[tool]["inputSchema"]["properties"].clone();
    let setups = [
        properties("simulate"),
        properties("update_simulation"),
        properties("duplicate_simulation")["changes"]["properties"].clone(),
        properties("estimate_simulation")["setup"]["properties"].clone(),
    ];
    for (name, own) in schema["properties"].as_object().unwrap() {
        // Elsewhere it only names one that exists.
        if name == "space" {
            continue;
        }
        for theirs in setups.iter().filter_map(|setup| setup.get(name)) {
            for limit in ["maxLength", "maxItems", "minimum", "maximum"] {
                assert_eq!(theirs[limit], own[limit], "{name}.{limit}");
            }
        }
    }
    client.close();
}
