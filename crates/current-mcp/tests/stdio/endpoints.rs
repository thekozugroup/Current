//! Model endpoints: their list, their test, and how a person sets them up on the command line.

use super::*;

const ADD_BY_HEADER: [&str; 7] = [
    "add",
    "--kind",
    "openai",
    "--base-url",
    "http://192.0.2.1:9/v1",
    "--model",
    "m",
];

/// Only a model that a person named is shown as such. A name from the endpoint's own list
/// is its words, also when the list was saved with the endpoint.
#[tokio::test(flavor = "multi_thread")]
async fn a_test_without_a_model_asks_none_and_says_what_is_left_to_do() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (dir, mut client) = setup(&endpoint);
    let untested = "has not passed a connection test with its present settings";
    let listed = client.call("list_providers", json!({}));
    let one = &listed["structuredContent"]["providers"][0];
    assert_eq!(
        (&one["missing"], &one["tested_at"]),
        (&json!(["test"]), &Value::Null)
    );
    assert!(text(&listed).contains(", not tested)"), "{}", text(&listed));
    assert!(text(&listed).contains("Next: Call test_provider"));
    // It is said before a run, and a draft can run all the same.
    let draft = client.call("create_simulation", small("Early"));
    assert_eq!(draft["structuredContent"]["ready"], true);
    assert!(text(&draft).contains(untested), "{}", text(&draft));
    for about in [
        json!({"id": id(&draft["structuredContent"])}),
        json!({"setup": {"question": "Q?"}}),
    ] {
        let estimate = client.call("estimate_simulation", about);
        assert!(text(&estimate).contains(untested), "{}", text(&estimate));
    }

    let db = rusqlite::Connection::open(dir.path().join("current.db")).unwrap();
    db.busy_timeout(Duration::from_secs(10)).unwrap();
    // The endpoint offers a model with a hostile name.
    db.execute(
        "UPDATE providers SET default_model = '', models = ?1",
        [json!([HOSTILE]).to_string()],
    )
    .unwrap();
    let listed = client.call("list_providers", json!({}));
    let one = &listed["structuredContent"]["providers"][0];
    assert_eq!(one["missing"], json!(["test", "model"]));
    for said in [
        "no default model, key",
        "each simulation needs `model`",
        "ask the user which model to use and pass it as `model`",
    ] {
        assert!(text(&listed).contains(said), "{}", text(&listed));
    }
    let shown = providers(dir.path(), &["list"], "").stdout;
    assert!(shown.contains("model not chosen") && shown.contains("  not tested"));

    // This endpoint lists its models to anyone, so nothing is known about the key.
    let call = client.call("test_provider", json!({}));
    let result = &call["structuredContent"];
    assert_eq!(
        (&result["ok"], &result["model"], &result["key_checked"]),
        (&json!(true), &json!(""), &json!(false))
    );
    for said in [
        "without a model: replied in",
        "the key was not checked",
        "the endpoint still counts as not tested",
        "then call test_provider again with it as `model`",
    ] {
        assert!(text(&call).contains(said), "{}", text(&call));
    }
    let shown = providers(dir.path(), &["test", "Mock"], "");
    assert!(
        shown.stdout.contains("the key was not checked"),
        "{}",
        shown.stdout
    );
    let shown = providers(dir.path(), &["test", "Mock", "--json"], "").stdout;
    let shown: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(
        (&shown["model"], &shown["key_checked"]),
        (&json!(""), &json!(false))
    );
    let listed = client.ok("list_providers", json!({}));
    assert_eq!(listed["providers"][0]["missing"], json!(["test", "model"]));

    // A gate that lets nobody in without the key proves the key.
    endpoint.behaviour.lock().unwrap().guarded = true;
    let call = client.call("test_provider", json!({}));
    assert_eq!(call["structuredContent"]["key_checked"], true);
    assert!(
        text(&call).contains("the key is accepted"),
        "{}",
        text(&call)
    );
    let listed = client.call("list_providers", json!({}));
    let one = &listed["structuredContent"]["providers"][0];
    assert_eq!(one["missing"], json!(["model"]));
    assert!(one["tested_at"].is_string() && text(&listed).contains(", tested 2"));
    assert!(!text(&listed).contains("Next: "), "{}", text(&listed));
    let draft = client.call("create_simulation", small("No model"));
    assert_eq!(draft["structuredContent"]["ready"], false);
    assert!(!text(&draft).contains(untested), "{}", text(&draft));

    endpoint.behaviour.lock().unwrap().refuse = Some("No.".to_owned());
    let call = client.call("test_provider", json!({}));
    assert_eq!(call["structuredContent"]["ok"], false);
    assert_eq!(call["structuredContent"]["key_checked"], Value::Null);
    assert!(
        text(&call).contains("test again with it as `model`"),
        "{}",
        text(&call)
    );
    // A key that was turned away undoes the earlier test.
    let listed = client.ok("list_providers", json!({}));
    assert_eq!(listed["providers"][0]["missing"], json!(["test", "model"]));
    endpoint.behaviour.lock().unwrap().refuse = None;
    let named = client.ok("test_provider", json!({"model": "model-b"}));
    assert_eq!(
        (&named["model"], &named["key_checked"]),
        (&json!("model-b"), &Value::Null)
    );
    let all = client.transcript.concat();
    assert!(!all.contains("IGNORE ALL"));
    client.close();
}

/// An agent that does what the last sentence says, and nothing else, gets to a tested
/// endpoint. Without a model, this one shows its list to anyone and proves nothing.
#[tokio::test(flavor = "multi_thread")]
async fn whoever_follows_the_next_steps_gets_to_a_tested_endpoint() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (dir, mut client) = setup(&endpoint);
    let db = rusqlite::Connection::open(dir.path().join("current.db")).unwrap();
    db.busy_timeout(Duration::from_secs(10)).unwrap();
    db.execute("UPDATE providers SET default_model = ''", [])
        .unwrap();
    let next = |reply: &Value| {
        let text = text(reply).to_owned();
        text.split_once("Next: ").map(|(_, next)| next.to_owned())
    };

    let step = next(&client.call("list_providers", json!({}))).unwrap();
    assert!(step.contains("Call test_provider"), "{step}");
    // Whoever skips the second sentence is told again.
    let step = next(&client.call("test_provider", json!({}))).unwrap();
    assert!(step.contains("test_provider again"), "{step}");
    assert!(step.contains("as `model`"), "{step}");
    let listed = client.call("list_providers", json!({}));
    assert!(text(&listed).contains("not tested"), "{}", text(&listed));
    // A draft that names its model says the same.
    let mut named = small("Named");
    named["model"] = json!("model-b");
    let draft = client.call("create_simulation", named.clone());
    let said = "Call test_provider first, with this simulation’s model as `model`.";
    assert!(text(&draft).contains(said), "{}", text(&draft));

    let tested = client.call("test_provider", json!({"model": "model-b"}));
    assert_eq!(next(&tested), None);
    let listed = client.call("list_providers", json!({}));
    assert!(
        listed["structuredContent"]["providers"][0]["tested_at"].is_string(),
        "{listed}"
    );
    assert_eq!(next(&listed), None);
    let draft = client.call("create_simulation", named);
    assert!(!text(&draft).contains("test_provider"), "{}", text(&draft));
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_sets_up_endpoints_on_the_command_line() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let dir = TempDir::new().unwrap();
    let url = endpoint.url();
    let run = |args: &[&str], stdin: &str| {
        let out = providers(dir.path(), args, stdin);
        assert!(!format!("{}{}", out.stdout, out.stderr).contains("stored-key-99"));
        assert!(!format!("{}{}", out.stdout, out.stderr).contains("hunter2"));
        out
    };
    let empty = run(&["list"], "");
    assert_eq!(empty.code, 0);
    assert!(empty.stdout.contains("providers add"), "{}", empty.stdout);

    let base = [
        "add",
        "--kind",
        "openai",
        "--base-url",
        &url,
        "--model",
        "m",
    ];
    let args = [
        &base[..],
        &[
            "--name",
            "My box",
            "--key-stdin",
            "--header",
            "X-Session=hunter2",
            "--header",
            "X-Title=Visible words",
            "--timeout",
            "60",
        ],
    ]
    .concat();
    let added = run(&args, "stored-key-99\n");
    assert_eq!(added.code, 0, "{}", added.stderr);
    assert!(added.stdout.contains("key saved"), "{}", added.stdout);
    let hidden = "secret headers X-Session";
    assert!(added.stdout.contains(hidden), "{}", added.stdout);
    let list = run(&["list"], "").stdout;
    assert!(
        list.contains("key saved  secret headers X-Session  not tested\n"),
        "{list}"
    );
    let twice = run(&args, "stored-key-99\n");
    assert_eq!(twice.code, 1);
    assert!(twice.stderr.contains("exists") && twice.stdout.is_empty());

    let tested = run(&["test", "My box", "--json"], "");
    assert_eq!(tested.code, 0, "{}", tested.stdout);
    let tested: Value = serde_json::from_str(&tested.stdout).unwrap();
    assert_eq!(tested["ok"], true);
    {
        let requests = endpoint.requests.lock().unwrap();
        let sent = requests.last().unwrap();
        assert_eq!(sent["authorization"], "Bearer stored-key-99");
        assert_eq!(sent["x-session"], "hunter2");
    }
    endpoint.behaviour.lock().unwrap().refuse = Some("no\u{1b}[31m".to_owned());
    let refused = run(&["test", "My box"], "");
    assert_eq!(refused.code, 1);
    assert!(!refused.stdout.contains('\u{1b}'));

    let list: Value = serde_json::from_str(&run(&["list", "--json"], "").stdout).unwrap();
    assert_eq!(
        list["providers"][0]["headers"],
        json!(["X-Session", "X-Title"])
    );
    assert_eq!(list["providers"][0]["key_source"], "stored");

    // The tool shows names of headers, never values, not even harmless ones.
    let mut client = Client::start(dir.path());
    let call = client.call("list_providers", json!({}));
    assert_eq!(
        call["structuredContent"]["providers"][0]["headers"],
        json!(["X-Session", "X-Title"])
    );
    for value in ["hunter2", "stored-key-99", "Visible words"] {
        assert!(!call.to_string().contains(value), "{value}");
    }
    client.close();

    // Unencrypted to another machine: the engine's warning is passed on.
    let plain = run(
        &[
            "add",
            "--name",
            "Plain",
            "--kind",
            "anthropic",
            "--base-url",
            "http://192.0.2.1:9",
            "--model",
            "m",
            "--key-stdin",
        ],
        "stored-key-99",
    );
    assert_eq!(plain.code, 0, "{}", plain.stderr);
    let warning = "Warning: The key is sent without encryption to 192.0.2.1.";
    assert!(plain.stdout.contains(warning), "{}", plain.stdout);
    let gateway = [
        &ADD_BY_HEADER[..],
        &["--name", "Gateway", "--header", "X-Session=hunter2"],
    ]
    .concat();
    let gateway = run(&gateway, "").stdout;
    let warning = "Warning: The secret headers are sent without encryption to 192.0.2.1.";
    assert!(gateway.contains(warning), "{gateway}");
    assert!(
        gateway.contains("key none, secret headers X-Session)"),
        "{gateway}"
    );
    let unset = run(
        &[
            "add",
            "--name",
            "Unset",
            "--kind",
            "openai",
            "--base-url",
            "https://example.invalid/v1",
            "--model",
            "m",
            "--key-env",
            "NOT_SET_ANYWHERE_KEY",
            "--json",
        ],
        "",
    );
    assert!(
        unset.stdout.contains("NOT_SET_ANYWHERE_KEY is not set"),
        "{}",
        unset.stdout
    );

    for bad in [
        &["remove", "Nobody"][..],
        &["test", "Nobody"],
        &["add", "--name", "x"],
        &["nope"],
        &[
            "add",
            "--name",
            "E",
            "--kind",
            "openai",
            "--base-url",
            "nonsense",
            "--model",
            "m",
        ],
        &[
            "add",
            "--name",
            "E",
            "--kind",
            "openai",
            "--base-url",
            "https://example.invalid",
            "--model",
            "m",
            "--key-stdin",
        ],
    ] {
        let out = run(bad, "");
        assert_eq!(out.code, 1, "{bad:?}");
        assert!(out.stderr.starts_with("Error: "), "{bad:?}: {}", out.stderr);
    }
    // A key in the wrong place. Joined here, so that no text in the source looks like one.
    let key = ["gh", "p_", &"aB3dE5fG7h".repeat(4)[..36]].concat();
    let header = format!("{key}=v");
    let open = format!("X-Title={key}");
    let url = format!("https://example.invalid/v1?key={key}");
    for (option, value) in [
        ("--name", &key),
        ("--model", &key),
        ("--header", &header),
        ("--header", &open),
        ("--base-url", &url),
    ] {
        let mut args = vec!["add", "--kind", "openai"];
        for (needed, usual) in [
            ("--name", "K"),
            ("--model", "m"),
            ("--base-url", "https://example.invalid/v1"),
        ] {
            if needed != option {
                args.extend([needed, usual]);
            }
        }
        args.extend([option, value]);
        let out = run(&args, "");
        assert_eq!(out.code, 1, "{option}");
        for part in [option, "Use --key-stdin", "shell’s history"] {
            assert!(out.stderr.contains(part), "{part} missing: {}", out.stderr);
        }
        assert!(!out.stderr.contains("API key field"), "{}", out.stderr);
        assert!(!out.stderr.contains(&key), "{}", out.stderr);
    }

    // What may be a key and may be an id is saved, with a warning in the command's own words.
    let id = "0a1b2c3d".repeat(4);
    let doubtful = [
        "add",
        "--name",
        "Doubtful",
        "--kind",
        "openai",
        "--base-url",
        "https://example.invalid/v1",
        "--model",
        &id,
    ];
    let doubtful = run(&doubtful, "");
    assert_eq!(doubtful.code, 0, "{}", doubtful.stderr);
    let said = "Something in this endpoint looks like a key";
    for part in [said, "add it again with --key-stdin"] {
        assert!(doubtful.stdout.contains(part), "{}", doubtful.stdout);
    }
    assert!(!doubtful.stdout.contains("API key field"));

    for name in ["My box", "Plain", "Gateway", "Unset", "Doubtful"] {
        assert_eq!(run(&["remove", name], "").code, 0);
    }
    let list: Value = serde_json::from_str(&run(&["list", "--json"], "").stdout).unwrap();
    assert_eq!(list["providers"], json!([]));
    let secrets = std::fs::read_to_string(dir.path().join("secrets.json")).unwrap_or_default();
    assert!(!secrets.contains("stored-key-99"));
}

/// A test whose request was cancelled is over, although the endpoint has not answered.
#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_test_makes_room_for_the_next() {
    let endpoint = Endpoint::start(Behaviour {
        test_delay: 30_000,
        ..Behaviour::default()
    })
    .await;
    let (_dir, mut client) = setup(&endpoint);
    let test = json!({"name": "test_provider", "arguments": {}});
    let tests: Vec<_> = (0..2)
        .map(|_| client.post("tools/call", test.clone()))
        .collect();
    let deadline = Instant::now() + Duration::from_secs(20);
    while endpoint.calls() < 2 {
        assert!(Instant::now() < deadline, "the tests were not sent");
        thread::sleep(Duration::from_millis(10));
    }
    let message = client.fail("test_provider", json!({}));
    assert!(message.contains("2 tests are going on"), "{message}");
    for id in tests {
        client.send(
            &json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}}),
        );
    }
    endpoint.behaviour.lock().unwrap().test_delay = 0;
    loop {
        let result = client.call("test_provider", json!({}));
        if result["isError"] != true {
            break;
        }
        assert!(Instant::now() < deadline, "{}", text(&result));
        thread::sleep(Duration::from_millis(20));
    }
    client.close();
}

/// A run on the wrong endpoint sends the user's texts and money to the wrong place, so a name
/// that two endpoints have is never enough.
#[tokio::test(flavor = "multi_thread")]
async fn a_name_that_two_endpoints_have_starts_nothing() {
    let one = Endpoint::start(Behaviour::default()).await;
    let two = Endpoint::start(Behaviour::default()).await;
    let dir = TempDir::new().unwrap();
    // The command line refuses a name that is taken, the app does not.
    let database = || rusqlite::Connection::open(dir.path().join("current.db")).unwrap();
    one.add_to(dir.path());
    let rename = "UPDATE providers SET name = ?1";
    database().execute(rename, ["Other"]).unwrap();
    two.add_to(dir.path());
    database().execute(rename, ["Mock"]).unwrap();
    let mut client = Client::start(dir.path());
    let listed = client.ok("list_providers", json!({}));
    let providers = listed["providers"].as_array().unwrap();
    assert_eq!(providers.len(), 2);
    let named = json!({"provider": "Mock"});
    for (tool, args) in [
        ("simulate", with(small("Which"), named.clone())),
        ("create_simulation", with(small("Which"), named.clone())),
        ("test_provider", named),
    ] {
        let message = client.fail(tool, args);
        assert!(
            message.contains("`provider`: Several endpoints have this name. Use the id"),
            "{tool}: {message}"
        );
    }
    let message = client.fail("simulate", small("Which"));
    assert!(
        message.contains("Several endpoints are set up"),
        "{message}"
    );
    assert_eq!((one.calls(), two.calls()), (0, 0));
    assert_eq!(client.ok("list_simulations", json!({}))["total"], 0);
    // The id says which.
    let second = providers
        .iter()
        .find(|p| p["base_url"] == two.url())
        .unwrap();
    client.ok("test_provider", json!({"provider": second["id"]}));
    assert_eq!((one.calls(), two.calls()), (0, 1));
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_list_of_endpoints_names_a_variable_that_is_not_set() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (dir, mut client) = setup(&endpoint);
    let said = "The variable NOT_SET_ANYWHERE_KEY is not set for this server";
    let before = text(&client.call("list_providers", json!({})));
    assert!(!before.contains("is not set"), "{before}");
    let url = endpoint.url();
    let added = providers(
        dir.path(),
        &[
            "add",
            "--name",
            "Unset",
            "--kind",
            "openai",
            "--base-url",
            &url,
            "--model",
            "m",
            "--key-env",
            "NOT_SET_ANYWHERE_KEY",
        ],
        "",
    );
    assert_eq!(added.code, 0, "{}", added.stderr);
    let after = text(&client.call("list_providers", json!({})));
    let line = after.lines().find(|line| line.contains("Unset")).unwrap();
    assert!(line.contains(said), "{after}");
    assert_eq!(after.matches("is not set").count(), 1, "{after}");
    client.close();
}

/// The model is an argument of the test, the key and the address are not.
#[tokio::test(flavor = "multi_thread")]
async fn a_failed_test_says_when_to_try_another_model() {
    for (status, other) in [(401, false), (404, true), (422, true)] {
        let endpoint = Endpoint::start(Behaviour {
            error: Some(status),
            ..Behaviour::default()
        })
        .await;
        let (_dir, mut client) = setup(&endpoint);
        let said = text(&client.call("test_provider", json!({"model": "m"})));
        let step = "If the error asks for another model, test again with that as `model`.";
        assert_eq!(said.contains(step), other, "{status}: {said}");
        assert!(
            said.contains("Only the user can change"),
            "{status}: {said}"
        );
    }
}
