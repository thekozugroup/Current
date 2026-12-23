//! The real binary, driven over its standard input and output.
// Helpers outside `#[test]` functions may unwrap too: a panic is the failure report.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{collections::HashMap, process::Command, thread, time::Duration};

use common::{Client, KEY, conforms, endpoint, text};
use serde_json::{Value, json};
use tempfile::TempDir;

const TOOLS: [&str; 16] = [
    "list_spaces",
    "create_space",
    "list_providers",
    "add_provider",
    "list_simulations",
    "create_simulation",
    "duplicate_simulation",
    "estimate_simulation",
    "run_simulation",
    "simulate",
    "get_simulation",
    "get_results",
    "get_transcript",
    "compare_simulations",
    "cancel_simulation",
    "delete_simulation",
];

fn output_schemas(client: &mut Client) -> HashMap<String, Value> {
    client.request("tools/list", json!({}))["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| {
            (
                tool["name"].as_str().unwrap().to_owned(),
                tool["outputSchema"].clone(),
            )
        })
        .collect()
}

/// Calls a tool and checks its structured content against its output schema.
fn checked(
    client: &mut Client,
    schemas: &HashMap<String, Value>,
    tool: &str,
    args: Value,
) -> Value {
    let value = client.ok(tool, args);
    conforms(&value, &schemas[tool], tool).unwrap();
    value
}

fn add_mock(client: &mut Client, uri: &str) -> Value {
    client.ok(
        "add_provider",
        json!({"name": "Mock", "kind": "openai", "base_url": format!("{uri}/v1"),
               "default_model": "model-a", "api_key_env": "MOCK_API_KEY"}),
    )
}

fn small(name: &str) -> Value {
    json!({
        "space": "Cafe", "name": name,
        "question": "Would guests accept the new price?",
        "context": "A cafe in a small town.",
        "factors": [{"name": "Price", "value": "4.50"}],
        "population": {"size": 8},
        "outcomes": [
            {"kind": "choice", "prompt": "What will you do?", "options": ["Stay", "Go elsewhere"]},
            {"kind": "scale", "prompt": "Trust in the owner?"},
            {"kind": "open", "prompt": "What would help?"}
        ],
        "events": [{"round": 2, "content": "Refills become free."}],
        "rounds": 2, "seed": 7
    })
}

fn with(mut base: Value, extra: Value) -> Value {
    for (key, value) in extra.as_object().unwrap() {
        base[key] = value.clone();
    }
    base
}

#[test]
fn handshake_ping_and_tool_list() {
    let dir = TempDir::new().unwrap();
    let mut client = Client::spawn(dir.path());
    let init = client.initialize("2025-06-18");
    assert_eq!(init["protocolVersion"], "2025-06-18");
    assert_eq!(init["serverInfo"]["name"], "current-mcp");
    assert_eq!(init["capabilities"], json!({"tools": {}}));
    assert!(init["instructions"].as_str().unwrap().contains("simulat"));

    assert_eq!(client.request("ping", json!({}))["result"], json!({}));

    let reply = client.request("tools/list", json!({}));
    let tools = reply["result"]["tools"].as_array().unwrap();
    let names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, TOOLS);
    for tool in tools {
        let name = &tool["name"];
        assert!(tool["description"].as_str().unwrap().len() > 20, "{name}");
        assert_eq!(tool["inputSchema"]["type"], "object", "{name}");
        assert_eq!(tool["outputSchema"]["type"], "object", "{name}");
        assert!(!tool.to_string().contains("$ref"), "{name}");
        for (argument, schema) in tool["inputSchema"]["properties"]
            .as_object()
            .into_iter()
            .flatten()
        {
            assert!(
                schema["description"].is_string(),
                "{name}.{argument} has no description"
            );
        }
    }

    let unknown = client.request("tools/call", json!({"name": "nope", "arguments": {}}));
    assert_eq!(unknown["error"]["code"], -32602);
    let method = client.request("resources/list", json!({}));
    assert_eq!(method["error"]["code"], -32601);
    client.close();

    let mut client = Client::spawn(dir.path());
    let init = client.initialize("1999-01-01");
    assert_eq!(init["protocolVersion"], "2025-11-25");
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn full_flow_from_provider_to_comparison() {
    let (server, keys) = endpoint(0).await;
    let dir = TempDir::new().unwrap();
    let mut client = Client::start(dir.path());
    let schemas = output_schemas(&mut client);

    let added = add_mock(&mut client, &server.uri());
    conforms(&added, &schemas["add_provider"], "add_provider").unwrap();
    assert_eq!(added["provider"]["key_source"], "env");
    assert_eq!(added["warning"], Value::Null);
    let providers = checked(&mut client, &schemas, "list_providers", json!({}));
    assert_eq!(providers["providers"].as_array().unwrap().len(), 1);

    // Simulate with a progress token. The provider is picked because it is the only one.
    let reply = client.request(
        "tools/call",
        json!({"name": "simulate", "arguments": small("Price 4.50"),
               "_meta": {"progressToken": "p-1"}}),
    );
    let result = &reply["result"];
    assert_ne!(result["isError"], true, "{}", text(result));
    assert!(text(result).contains("not a forecast"));
    let first = result["structuredContent"].clone();
    conforms(&first, &schemas["simulate"], "simulate").unwrap();
    assert_eq!(first["status"], "completed");
    assert_eq!(first["finished"], true);
    let summary = &first["summary"];
    assert_eq!(summary["proposition"], "The new price is acceptable.");
    assert_eq!(summary["support"]["total"], 8);
    assert!(summary["support"]["low"].is_number());
    assert_eq!(summary["decisions"].as_array().unwrap().len(), 3);
    assert_eq!(summary["themes"].as_array().unwrap().len(), 2);
    assert!(summary["themes"][0]["quote"]["text"].is_string());
    assert!(summary["minds_changed"]["answer_noise"].is_object());
    assert!(summary["report"]["headline"].is_string());

    let progress: Vec<f64> = client
        .notifications
        .iter()
        .filter(|n| n["method"] == "notifications/progress")
        .inspect(|n| assert_eq!(n["params"]["progressToken"], "p-1"))
        .map(|n| n["params"]["progress"].as_f64().unwrap())
        .collect();
    assert!(!progress.is_empty());
    assert!(
        progress.windows(2).all(|pair| pair[1] > pair[0]),
        "{progress:?}"
    );
    assert_eq!(progress.last(), Some(&100.0));
    assert!(
        keys.lock()
            .unwrap()
            .iter()
            .all(|k| k == &format!("Bearer {KEY}"))
    );
    assert!(!keys.lock().unwrap().is_empty());

    let id = first["id"].as_str().unwrap().to_owned();
    let results = checked(&mut client, &schemas, "get_results", json!({"id": id}));
    assert_eq!(results["full"], Value::Null);
    assert_eq!(results["summary"]["answered"], 8);
    let full = checked(
        &mut client,
        &schemas,
        "get_results",
        json!({"id": id, "detail": "full"}),
    );
    for metric in ["opinion", "voices", "engagement", "reliability", "segments"] {
        assert!(full["full"].get(metric).is_some(), "{metric}");
    }

    let all = checked(&mut client, &schemas, "get_transcript", json!({"id": id}));
    let total = all["total"].as_u64().unwrap();
    assert!(total >= 8);
    let page = checked(
        &mut client,
        &schemas,
        "get_transcript",
        json!({"id": id, "limit": 3, "offset": 2, "round": 0}),
    );
    assert_eq!(page["posts"].as_array().unwrap().len(), 3);
    assert_eq!(page["next_offset"], 5);
    let author = all["posts"][0]["author"].as_str().unwrap().to_owned();
    let theirs = client.ok("get_transcript", json!({"id": id, "agent": author}));
    assert!(
        theirs["posts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["author"] == author.as_str())
    );
    let themed = client.ok("get_transcript", json!({"id": id, "theme": "price"}));
    assert!(themed["total"].as_u64().unwrap() < total);
    let message = client.fail("get_transcript", json!({"id": id, "theme": "Weather"}));
    assert!(message.contains("Price"), "{message}");

    let setup = checked(&mut client, &schemas, "get_simulation", json!({"id": id}));
    assert_eq!(setup["config"]["factors"][0]["value"], "4.50");
    assert_eq!(setup["space"]["name"], "Cafe");
    let estimate = checked(
        &mut client,
        &schemas,
        "estimate_simulation",
        json!({"id": id}),
    );
    assert!(estimate["calls"].as_u64().unwrap() > 20);
    assert!(estimate["breakdown"]["final_poll"].is_number());

    // Change one factor, run the copy and compare.
    let copy = checked(
        &mut client,
        &schemas,
        "duplicate_simulation",
        json!({"id": id, "name": "Price 3.00",
               "changes": {"factors": [{"name": "price", "value": "3.00"}]}}),
    );
    assert_eq!(
        copy["changed"],
        json!(["Factor Price: \"4.50\" to \"3.00\""])
    );
    assert_eq!(copy["warnings"], json!([]));
    let copy_id = copy["id"].as_str().unwrap().to_owned();
    let ran = checked(
        &mut client,
        &schemas,
        "run_simulation",
        json!({"id": copy_id}),
    );
    assert_eq!(ran["status"], "completed");

    let compared = checked(
        &mut client,
        &schemas,
        "compare_simulations",
        json!({"a": id, "b": copy_id}),
    );
    assert_eq!(compared["factors"][0]["factor"], "Price");
    assert_eq!(compared["factors"][0]["b"], "3.00");
    assert_eq!(compared["other_differences"], json!([]));
    assert!(compared["support"]["delta"].as_f64().unwrap() > 0.0);
    assert!(compared["support"]["low"].is_number());
    assert_eq!(compared["decisions"].as_array().unwrap().len(), 1);

    let message = client.fail("run_simulation", json!({"id": id}));
    assert!(message.contains("Duplicate it"), "{message}");

    let listed = checked(
        &mut client,
        &schemas,
        "list_simulations",
        json!({"space": "Cafe"}),
    );
    assert_eq!(listed["simulations"].as_array().unwrap().len(), 2);
    let spaces = checked(&mut client, &schemas, "list_spaces", json!({}));
    assert_eq!(spaces["spaces"][0]["simulations"], 2);
    checked(
        &mut client,
        &schemas,
        "create_space",
        json!({"name": "Other"}),
    );
    assert!(
        client
            .fail("create_space", json!({"name": "Other"}))
            .contains("exists")
    );

    checked(
        &mut client,
        &schemas,
        "delete_simulation",
        json!({"id": copy_id}),
    );
    let message = client.fail("get_simulation", json!({"id": copy_id}));
    assert!(message.contains("no longer exists"), "{message}");

    let errors = client.close();
    assert!(!errors.contains(KEY));
}

#[tokio::test(flavor = "multi_thread")]
async fn waiting_times_out_can_be_cancelled_and_the_run_goes_on() {
    let (server, _) = endpoint(400).await;
    let dir = TempDir::new().unwrap();
    let mut client = Client::start(dir.path());
    let schemas = output_schemas(&mut client);
    add_mock(&mut client, &server.uri());

    let draft = checked(
        &mut client,
        &schemas,
        "create_simulation",
        with(small("Slow"), json!({"concurrency": 1})),
    );
    assert_eq!(draft["status"], "draft");
    let id = draft["id"].as_str().unwrap().to_owned();

    let waited = checked(
        &mut client,
        &schemas,
        "run_simulation",
        json!({"id": id, "timeout_seconds": 1}),
    );
    assert_eq!(waited["status"], "running");
    assert_eq!(waited["finished"], false);
    assert_eq!(waited["summary"], Value::Null);
    assert!(waited["next"].as_str().unwrap().contains("wait_seconds"));

    let state = checked(
        &mut client,
        &schemas,
        "get_simulation",
        json!({"id": id, "wait_seconds": 1}),
    );
    assert_eq!(state["status"], "running");
    assert!(
        client
            .fail("run_simulation", json!({"id": id}))
            .contains("already running")
    );

    // Cancel a long wait. No reply comes for it, and the run is left alone.
    let waiting = client.post(
        "tools/call",
        json!({"name": "get_simulation", "arguments": {"id": id, "wait_seconds": 60}}),
    );
    thread::sleep(Duration::from_millis(300));
    client.send(
        &json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
                        "params": {"requestId": waiting, "reason": "test"}}),
    );
    assert_eq!(client.request("ping", json!({}))["result"], json!({}));
    let state = client.ok("get_simulation", json!({"id": id}));
    assert_eq!(state["status"], "running");

    let cancelled = checked(
        &mut client,
        &schemas,
        "cancel_simulation",
        json!({"id": id}),
    );
    assert_eq!(cancelled["status"], "cancelled");
    let message = client.fail("cancel_simulation", json!({"id": id}));
    assert!(message.contains("not running"), "{message}");
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_the_server_stops_its_runs_and_the_data_stays() {
    let (server, _) = endpoint(400).await;
    let dir = TempDir::new().unwrap();
    let mut client = Client::start(dir.path());
    add_mock(&mut client, &server.uri());
    let id = client.ok(
        "create_simulation",
        with(small("Left"), json!({"concurrency": 1})),
    )["id"]
        .clone();
    let started = client.ok("run_simulation", json!({"id": id, "wait": false}));
    assert_eq!(started["status"], "running");
    client.close();

    let mut client = Client::start(dir.path());
    let state = client.ok("get_simulation", json!({"id": id}));
    assert_eq!(state["status"], "cancelled");
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn mistakes_are_reported_so_they_can_be_fixed() {
    let (server, _) = endpoint(0).await;
    let dir = TempDir::new().unwrap();
    let mut client = Client::start(dir.path());

    let message = client.fail("create_simulation", small("No provider"));
    assert!(message.contains("add_provider"), "{message}");

    // Keys never travel through MCP, and a pasted one is not repeated.
    for (argument, value) in [
        ("api_key_env", json!("sk-proj-abc123secret")),
        ("api_key_env", json!("AIzaSyA1234567890abcdefgh")),
        ("api_key", json!("sk-proj-abc123secret")),
        ("headers", json!({"Authorization": "Bearer abc123secret"})),
    ] {
        let mut arguments = json!({"name": "Raw", "kind": "openai",
            "base_url": "http://localhost:1/v1", "default_model": "m"});
        arguments[argument] = value;
        let message = client.fail("add_provider", arguments);
        assert!(message.contains(&format!("`{argument}`")), "{message}");
        assert!(!message.contains("secret"), "{message}");
        assert!(!message.contains("AIza"), "{message}");
    }
    assert_eq!(
        client.ok("list_providers", json!({}))["providers"],
        json!([])
    );

    let unset = client.ok(
        "add_provider",
        json!({"name": "Unset", "kind": "openai", "base_url": "http://localhost:1/v1",
               "default_model": "m", "api_key_env": "NOT_SET_ANYWHERE_KEY"}),
    );
    assert!(
        unset["warning"]
            .as_str()
            .unwrap()
            .contains("NOT_SET_ANYWHERE_KEY")
    );

    add_mock(&mut client, &server.uri());
    let message = client.fail("create_simulation", small("Which"));
    assert!(message.contains("\"Unset\", \"Mock\""), "{message}");

    let message = client.fail(
        "create_simulation",
        with(
            small("Out of range"),
            json!({"provider": "Mock", "rounds": 30, "temperature": 9,
                   "population": {"size": 2}}),
        ),
    );
    for field in ["`population.size`", "`rounds`", "`temperature`"] {
        assert!(message.contains(field), "{field} missing in {message}");
    }

    // Problems that only a run finds leave nothing behind.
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
    assert_eq!(
        client.ok("list_simulations", json!({}))["simulations"],
        json!([])
    );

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
        "cancel_simulation",
        "delete_simulation",
    ] {
        let message = client.fail(tool, json!({"id": unknown}));
        assert!(message.contains("no longer exists"), "{tool}: {message}");
        assert!(message.contains("Next:"), "{tool}: {message}");
    }
    client.close();
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_termination_signal_stops_runs_and_exits() {
    let (server, _) = endpoint(400).await;
    let dir = TempDir::new().unwrap();
    let mut client = Client::start(dir.path());
    add_mock(&mut client, &server.uri());
    let id = client.ok(
        "create_simulation",
        with(small("Signal"), json!({"concurrency": 1})),
    )["id"]
        .clone();
    client.ok("run_simulation", json!({"id": id, "wait": false}));
    client.terminate();
    client.wait();

    let mut client = Client::start(dir.path());
    let state = client.ok("get_simulation", json!({"id": id}));
    assert_eq!(state["status"], "cancelled");
    client.close();
}

#[test]
fn version_and_help() {
    let run = |flag: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_current-mcp"))
            .arg(flag)
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(
        run("--version"),
        format!("current-mcp {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(run("--help").contains("--data-dir"));
    let bad = Command::new(env!("CARGO_BIN_EXE_current-mcp"))
        .arg("--nope")
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(bad.stdout.is_empty());
}
