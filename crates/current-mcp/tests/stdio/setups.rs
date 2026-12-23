//! Creating, estimating, changing and copying setups, and the spaces they are in.

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn a_setup_can_be_estimated_before_it_is_saved() {
    let dir = TempDir::new().unwrap();
    let mut client = Client::start(dir.path());
    let mut args = small("x");
    for name in ["space", "name"] {
        args.as_object_mut().unwrap().remove(name);
    }
    let estimate = checked(&mut client, "estimate_simulation", json!({"setup": args}));
    assert!(estimate["calls"].as_u64().unwrap() > 20);
    assert!(estimate["prompt_tokens"].as_u64().unwrap() > 0);
    assert_eq!(estimate["id"], Value::Null);
    // Steps in a row, at the usual 4 requests at once.
    let steps = estimate["calls"].as_u64().unwrap().div_ceil(4);
    let time = estimate["time"].as_str().unwrap();
    assert!(time.contains(&format!("about {steps} times")), "{time}");
    assert!(time.contains("4 requests at once"), "{time}");
    assert!(
        time.contains("longer than the one word that test_provider"),
        "{time}"
    );
    assert_eq!(estimate["problems"][0]["argument"], "provider");
    assert_eq!(client.ok("list_simulations", json!({}))["total"], 0);
    let message = client.fail("estimate_simulation", json!({}));
    assert!(message.contains("`setup`"), "{message}");
    let message = client.fail(
        "estimate_simulation",
        json!({"setup": {"question": "Q", "rounds": 30}}),
    );
    assert!(message.contains("`setup.rounds`"), "{message}");
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_incomplete_draft_is_named_and_can_be_repaired() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let call = client.call(
        "create_simulation",
        with(
            small("Broken"),
            json!({"question": " ",
                   "outcomes": [{"kind": "choice", "prompt": "Which?", "options": []}],
                   "events": [{"round": 9, "content": "Late"}]}),
        ),
    );
    let draft = &call["structuredContent"];
    assert_eq!(draft["ready"], false);
    let arguments: Vec<_> = draft["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["argument"].as_str().unwrap())
        .collect();
    let expected = ["question", "outcomes[0].options", "events[0].round"];
    assert_eq!(arguments, expected);
    assert!(!text(&call).contains("run_simulation"), "{}", text(&call));
    assert!(text(&call).contains("update_simulation"));
    let id = id(draft);
    let message = client.fail("run_simulation", json!({"id": id}));
    assert!(message.contains("`events[0].round`"), "{message}");
    assert!(message.contains("update_simulation"), "{message}");

    let fixed = checked(
        &mut client,
        "update_simulation",
        json!({"id": id, "question": "Which one?", "rounds": 1, "name": "Mended", "space": "Cafe",
               "outcomes": [{"kind": "choice", "prompt": "Which?", "options": ["One", "Two"]}],
               "events": [{"round": 1, "content": "News"}],
               "population": {"size": 6, "segments": [{"name": "All", "share": 100}]},
               "temperature": 0.5, "concurrency": 2, "active_share": 1, "stability_check": false,
               "context": "More.", "model": "model-b", "seed": 11}),
    );
    assert_eq!(fixed["ready"], true);
    assert_eq!(fixed["name"], "Mended");
    assert_eq!(fixed["discarded"], Value::Null);
    let config = &client.ok("get_simulation", json!({"id": id}))["config"];
    assert_eq!(config["question"], "Which one?");
    assert_eq!(config["population"]["segments"][0]["name"], "All");
    assert_eq!(
        (&config["rounds"], &config["seed"]),
        (&json!(1), &json!(11))
    );
    let ran = client.ok("run_simulation", json!({"id": id}));
    assert_eq!(ran["status"], "completed");

    let message = client.fail("update_simulation", json!({"id": id, "rounds": 3}));
    assert!(message.contains("duplicate_simulation"), "{message}");
    client.ok("update_simulation", json!({"id": id, "name": "Renamed"}));
    let message = client.fail("update_simulation", json!({"id": id}));
    assert!(message.contains("Nothing would change"), "{message}");

    // A copy can change every part, too, and errors name the nested argument.
    let copy = client.ok(
        "duplicate_simulation",
        json!({"id": id, "changes": {"question": "Another?", "outcomes": [], "events": [],
               "rounds": 0, "population": {"size": 4, "segments": []}, "seed": 5}}),
    );
    let config = &client.ok("get_simulation", json!({"id": copy["id"]}))["config"];
    assert_eq!(config["question"], "Another?");
    assert_eq!(config["outcomes"], json!([]));
    assert_eq!(config["population"], json!({"size": 4, "segments": []}));
    assert_eq!(config["seed"], 5);
    let message = client.fail(
        "duplicate_simulation",
        json!({"id": id, "changes": {"population": {"size": 900}}}),
    );
    assert!(message.contains("`changes.population.size`"), "{message}");
    assert_eq!(client.ok("list_simulations", json!({}))["total"], 2);
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_of_something_that_never_ran_comes_with_a_warning() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let mut args = small("Unrun");
    args.as_object_mut().unwrap().remove("seed");
    let id = id(&client.ok("create_simulation", args));
    let call = client.call("duplicate_simulation", json!({"id": id}));
    let warnings = call["structuredContent"]["warnings"].to_string();
    assert!(warnings.contains("has not run yet"), "{warnings}");
    assert!(text(&call).contains("has not run yet"));
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn mistakes_are_reported_so_they_can_be_fixed() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let dir = TempDir::new().unwrap();
    let mut client = Client::start(dir.path());
    // The very program that runs, so that a person can paste it.
    // Paths with odd characters are in quotation marks.
    let folder = dir.path().display().to_string();
    let adding = [
        env!("CARGO_BIN_EXE_current-mcp"),
        " providers add --data-dir ",
        &folder,
    ];

    for (tool, args) in [
        ("create_simulation", small("No endpoint")),
        ("simulate", small("No endpoint")),
        ("test_provider", json!({})),
    ] {
        let message = client.fail(tool, args);
        for part in ["Ask the user", "Settings", "cannot do this"]
            .into_iter()
            .chain(adding)
        {
            assert!(
                message.contains(part),
                "{tool}: {part} missing in {message}"
            );
        }
    }
    let listed = text(&client.call("list_providers", json!({})));
    assert!(adding.iter().all(|part| listed.contains(part)), "{listed}");
    // A key that arrives anyway is not repeated.
    let message = client.fail(
        "create_simulation",
        with(small("Key"), json!({"api_key": "sk-proj-abc123secret"})),
    );
    assert!(message.contains("`api_key`"), "{message}");
    assert!(!message.contains("secret"), "{message}");

    endpoint.add_to(dir.path());
    let other = providers(
        dir.path(),
        &[
            "add",
            "--name",
            "Other",
            "--kind",
            "openai",
            "--base-url",
            "http://localhost:1/v1",
            "--model",
            "m",
        ],
        "",
    );
    assert_eq!(other.code, 0, "{}", other.stderr);
    let message = client.fail("create_simulation", small("Which"));
    assert!(message.contains("“Mock”, “Other”"), "{message}");

    let message = client.fail(
        "create_simulation",
        with(
            small("Out of range"),
            json!({"provider": "Mock", "rounds": 30, "temperature": 9,
                   "population": {"size": 2}, "factors": [{"name": "n", "value": "v".repeat(501)}]}),
        ),
    );
    for field in [
        "`population.size`",
        "`rounds`",
        "`temperature`",
        "`factors[0].value`",
    ] {
        assert!(message.contains(field), "{field} missing in {message}");
    }

    // Problems that keep a run from starting leave nothing behind.
    let message = client.fail(
        "simulate",
        with(
            small("Incomplete"),
            json!({"provider": "Mock", "space": "Fresh",
                   "outcomes": [{"kind": "choice", "prompt": "Which?", "options": ["Only one"]}],
                   "events": [{"round": 9, "content": "Late"}]}),
        ),
    );
    for field in ["`outcomes[0].options`", "`events[0].round`"] {
        assert!(message.contains(field), "{field} missing in {message}");
    }
    assert_eq!(client.ok("list_spaces", json!({}))["spaces"], json!([]));
    let message = client.fail(
        "simulate",
        with(
            small("Nobody"),
            json!({"provider": "Mock", "population": {"size": 8, "segments": [
                {"name": "a", "share": 0}, {"name": "b", "share": 0}]}}),
        ),
    );
    assert!(message.contains("`population.segments"), "{message}");
    assert_eq!(client.ok("list_simulations", json!({}))["total"], 0);

    let message = client.fail("create_simulation", json!({"name": "x", "rouns": 2}));
    for field in ["`space`", "`question`", "`rouns`"] {
        assert!(message.contains(field), "{field} missing in {message}");
    }

    let unknown = "00000000-0000-4000-8000-000000000000";
    for tool in [
        "get_simulation",
        "get_results",
        "get_transcript",
        "run_simulation",
        "estimate_simulation",
        "duplicate_simulation",
        "update_simulation",
        "cancel_simulation",
        "delete_simulation",
    ] {
        let message = client.fail(tool, json!({"id": unknown}));
        assert!(message.contains("no longer exists"), "{tool}: {message}");
        assert!(message.contains("Next:"), "{tool}: {message}");
    }
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_names_its_original_while_that_exists() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let original = id(&client.ok("simulate", small("Prices")));
    let copy = client.ok("duplicate_simulation", json!({"id": original}));
    assert_eq!(copy["name"], "Copy of Prices");
    let args = json!({"id": copy["id"]});
    client.ok("run_simulation", args.clone());
    let call = client.call("get_simulation", args.clone());
    let from = &call["structuredContent"]["copied_from"];
    assert_eq!(
        (&from["id"], &from["name"]),
        (&json!(original), &json!("Prices"))
    );
    for said in [
        format!("Copy of “Prices”, id `{original}`."),
        "or compare_simulations with the original".to_owned(),
    ] {
        assert!(text(&call).contains(&said), "{}", text(&call));
    }
    let list = checked(&mut client, "list_simulations", json!({}));
    let rows = list["simulations"].as_array().unwrap();
    let from =
        |id: &Value| rows.iter().find(|row| &row["id"] == id).unwrap()["copied_from"].clone();
    assert_eq!(from(&copy["id"]), json!(original));
    assert_eq!(from(&json!(original)), Value::Null);
    let list = text(&client.call("list_simulations", json!({})));
    assert!(list.contains(&format!(", copy of `{original}`")), "{list}");

    client.ok("delete_simulation", json!({"id": original}));
    let call = client.call("get_simulation", args);
    assert_eq!(call["structuredContent"]["copied_from"], Value::Null);
    assert!(
        !text(&call).contains("with the original"),
        "{}",
        text(&call)
    );
    client.close();
}

/// A copy that could not be changed is no use to anybody.
#[tokio::test(flavor = "multi_thread")]
async fn a_failed_duplicate_leaves_no_copy() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (dir, mut client) = setup(&endpoint);
    let original = client.ok("create_simulation", small("Original"));
    let db = rusqlite::Connection::open(dir.path().join("current.db")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER full BEFORE UPDATE OF config ON simulations
         WHEN new.name = 'Copy' BEGIN SELECT raise(ABORT, 'full'); END",
    )
    .unwrap();
    let copy = json!({"id": original["id"], "name": "Copy", "changes": {"rounds": 3}});
    client.fail("duplicate_simulation", copy.clone());
    assert_eq!(client.ok("list_simulations", json!({}))["total"], 1);
    db.execute_batch("DROP TRIGGER full").unwrap();
    client.ok("duplicate_simulation", copy);
    assert_eq!(client.ok("list_simulations", json!({}))["total"], 2);
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_does_what_it_says() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (dir, mut client) = setup(&endpoint);
    let url = endpoint.url();
    let second = [
        "add",
        "--name",
        "Second",
        "--kind",
        "openai",
        "--base-url",
        &url,
        "--model",
        "model-z",
    ];
    assert_eq!(providers(dir.path(), &second, "").code, 0);
    let args = with(
        small("Changing"),
        json!({"provider": "Mock", "model": "special", "factors": [
            {"name": "Price", "value": "4.50"}, {"name": "Music", "value": "loud"}]}),
    );
    let id = id(&client.ok("create_simulation", args));
    let changed = client.ok(
        "update_simulation",
        json!({"id": id, "remove_factors": ["music"], "provider": "Second"}),
    );
    assert_eq!(
        changed["changed"],
        json!(["Removed the factor music", "Endpoint: Second"])
    );
    // A model of the old endpoint is not asked for at the new one.
    assert_eq!(changed["model"], "model-z");
    let now = client.ok("get_simulation", json!({"id": id}));
    assert_eq!(now["model"], "model-z");
    assert_eq!(now["revision"], changed["revision"]);
    let factors = now["config"]["factors"].as_array().unwrap();
    assert_eq!(factors.len(), 1);
    assert_eq!(factors[0]["name"], "Price");
    let message = client.fail(
        "update_simulation",
        json!({"id": id, "remove_factors": ["Music"]}),
    );
    assert!(message.contains("no factor named “Music”"), "{message}");
    let message = client.fail(
        "update_simulation",
        json!({"id": id, "remove_factors": [concat!("sk-", "proj-abcdef0123456789")]}),
    );
    assert!(!message.contains("sk-proj"), "{message}");
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_that_asks_something_else_says_that_its_statement_is_gone() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let id = id(&client.ok("simulate", small("Original")));
    let call = client.call(
        "duplicate_simulation",
        json!({"id": id, "changes": {"question": "Would guests like longer hours?"}}),
    );
    let copy = &call["structuredContent"];
    assert!(
        copy["changed"].to_string().contains("Statement removed"),
        "{copy}"
    );
    assert!(
        copy["warnings"].to_string().contains("says little"),
        "{copy}"
    );
    let shown = text(&call);
    assert!(shown.contains("Statement removed"), "{shown}");
    assert!(!shown.contains("compare_simulations"), "{shown}");

    let call = client.call(
        "duplicate_simulation",
        json!({"id": id, "changes": {"factors": [{"name": "Price", "value": "3.00"}]}}),
    );
    let shown = text(&call);
    assert!(!shown.contains("Statement removed"), "{shown}");
    assert!(shown.contains("then compare_simulations"), "{shown}");
    client.close();
}

/// A misspelled name makes a space. The reply says so, and it can be put right.
#[tokio::test(flavor = "multi_thread")]
async fn a_space_made_by_mistake_can_be_put_right() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    client.ok("create_space", json!({"name": "Pricing"}));
    let args = with(
        small("First"),
        json!({"space": "Pricng", "wait_seconds": 0, "idempotency_key": "k"}),
    );
    let call = client.call("simulate", args.clone());
    let made = &call["structuredContent"];
    assert_eq!(made["space"]["name"], "Pricng");
    assert_eq!(made["space_created"], true);
    assert!(
        text(&call).contains("In the new space “Pricng”."),
        "{}",
        text(&call)
    );
    let call = client.call("simulate", args);
    assert_eq!(call["structuredContent"]["space_created"], false);
    assert!(
        text(&call).contains("In the space “Pricng”."),
        "{}",
        text(&call)
    );
    let id = id(&call["structuredContent"]);
    client.ok("get_simulation", json!({"id": id, "wait_seconds": 60}));

    // Not while something is in it.
    let message = client.fail("delete_space", json!({"space": "Pricng"}));
    assert!(message.contains("has simulations in it"), "{message}");
    assert!(message.contains("update_simulation"), "{message}");
    assert_eq!(client.ok("list_simulations", json!({}))["total"], 1);
    client.ok("update_simulation", json!({"id": id, "space": "Pricing"}));
    let gone = checked(&mut client, "delete_space", json!({"space": "Pricng"}));
    assert_eq!(gone["deleted"], true);
    let message = client.fail("delete_space", json!({"space": "Pricng"}));
    assert!(
        message.contains("no space with this id or name"),
        "{message}"
    );

    let other = checked(&mut client, "create_space", json!({"name": "Mesages"}));
    let message = client.fail(
        "rename_space",
        json!({"space": "Mesages", "name": " Pricing "}),
    );
    assert!(message.contains("exists"), "{message}");
    client.fail("rename_space", json!({"space": "Mesages", "name": " "}));
    let renamed = checked(
        &mut client,
        "rename_space",
        json!({"space": other["id"], "name": "Messages"}),
    );
    assert_eq!(
        (&renamed["id"], &renamed["name"]),
        (&other["id"], &json!("Messages"))
    );

    // The description, alone and with a name.
    let mut change = |args: Value| {
        let space = checked(&mut client, "rename_space", args);
        [space["name"].clone(), space["description"].clone()]
    };
    let id = &other["id"];
    assert_eq!(
        change(json!({"space": id, "description": " Texts to test "})),
        ["Messages", "Texts to test"]
    );
    assert_eq!(
        change(json!({"space": id, "name": "Texts"})),
        ["Texts", "Texts to test"]
    );
    assert_eq!(
        change(json!({"space": id, "name": "Messages", "description": ""})),
        ["Messages", ""]
    );
    assert_eq!(
        change(json!({"space": id, "name": "Messages", "description": "Kept"})),
        ["Messages", "Kept"]
    );
    let call = client.call("rename_space", json!({"space": id, "description": ""}));
    assert!(
        text(&call).contains("no description now"),
        "{}",
        text(&call)
    );
    let message = client.fail("rename_space", json!({"space": id}));
    assert!(message.contains("Nothing was changed"), "{message}");
    let message = client.fail("rename_space", json!({"space": id, "name": "Messages"}));
    assert!(message.contains("this name already"), "{message}");
    let long = "a".repeat(20_000);
    let message = client.fail(
        "rename_space",
        json!({"space": id, "name": "Other", "description": long}),
    );
    assert!(message.contains("description"), "{message}");

    let spaces = client.ok("list_spaces", json!({}));
    let names: Vec<_> = (spaces["spaces"].as_array().unwrap().iter())
        .map(|space| space["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Pricing", "Messages"]);
    client.close();
}
