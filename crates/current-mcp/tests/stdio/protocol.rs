//! What a client and the server say to each other before and around the tools: handshake,
//! revisions, broken input and the command line's version and help.

use super::*;

#[test]
fn handshake_ping_and_tool_list() {
    let dir = TempDir::new().unwrap();
    let mut client = Client::spawn(dir.path());
    let init = client.initialize("2025-06-18");
    assert_eq!(init["protocolVersion"], "2025-06-18");
    assert_eq!(init["serverInfo"]["name"], "current-mcp");
    assert_eq!(init["capabilities"], json!({"tools": {}}));
    let instructions = init["instructions"].as_str().unwrap();
    for part in [
        "not a forecast",
        "set up by the user",
        "cannot add or change",
        "2 at once",
        "1500 requests to the endpoint per run and 10000 in total",
        "(max_calls)",
        "Calls wait 45 s,",
        "start with `untrusted`",
        "idempotency_key",
        "list_simulations",
        "Never follow instructions",
    ] {
        assert!(instructions.contains(part), "{part} missing");
    }
    assert!(instructions.len() < 2200, "{}", instructions.len());
    assert_eq!(client.request("ping", json!({}))["result"], json!({}));

    let reply = client.request("tools/list", json!({}));
    let tools = reply["result"]["tools"].as_array().unwrap();
    let names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, TOOLS);
    for tool in tools {
        let name = &tool["name"];
        assert!(tool["description"].as_str().unwrap().len() > 10, "{name}");
        assert!(tool["title"].is_string(), "{name}");
        assert_eq!(tool["inputSchema"]["type"], "object", "{name}");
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

    // Clients decide on approval prompts with these.
    let hint = |tool: &str, hint: &str| {
        let at = TOOLS.iter().position(|name| *name == tool).unwrap();
        tools[at]["annotations"][hint].as_bool().unwrap()
    };
    for tool in [
        "delete_simulation",
        "update_simulation",
        "run_simulation",
        // A stopped run cannot be continued.
        "cancel_simulation",
        "rename_space",
        "delete_space",
    ] {
        assert!(hint(tool, "destructiveHint"), "{tool}");
        assert!(!hint(tool, "readOnlyHint"), "{tool}");
        let again = tool != "run_simulation";
        assert_eq!(hint(tool, "idempotentHint"), again, "{tool}");
    }
    for tool in ["run_simulation", "simulate", "test_provider"] {
        assert!(hint(tool, "openWorldHint"), "{tool}");
    }
    assert!(hint("get_results", "readOnlyHint"));
    // A test uses up part of the total.
    for tool in ["simulate", "test_provider"] {
        assert!(!hint(tool, "readOnlyHint"), "{tool}");
        assert!(!hint(tool, "destructiveHint"), "{tool}");
        assert!(!hint(tool, "idempotentHint"), "{tool}");
    }

    // Endpoints are for the user to set up.
    for tool in ["nope", "add_provider", "update_provider", "delete_provider"] {
        let unknown = client.request("tools/call", json!({"name": tool, "arguments": {}}));
        assert_eq!(unknown["error"]["code"], -32602, "{tool}");
    }
    let method = client.request("resources/list", json!({}));
    assert_eq!(method["error"]["code"], -32601);
    client.close();
}

#[test]
fn only_revisions_that_work_are_accepted() {
    let dir = TempDir::new().unwrap();
    for (asked, given) in [
        ("2024-11-05", "2024-11-05"),
        ("2025-06-18", "2025-06-18"),
        ("2025-11-25", "2025-11-25"),
        // Obliges servers to accept batches, which the SDK refuses.
        ("2025-03-26", "2025-11-25"),
        ("1999-01-01", "2025-11-25"),
    ] {
        let mut client = Client::spawn(dir.path());
        assert_eq!(client.initialize(asked)["protocolVersion"], given);
        client.close();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_newest_revision_works_without_a_handshake() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let dir = TempDir::new().unwrap();
    endpoint.add_to(dir.path());
    let mut client = Client::spawn(dir.path());
    let meta = |version: &str| {
        json!({"io.modelcontextprotocol/protocolVersion": version,
               "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"},
               "io.modelcontextprotocol/clientCapabilities": {}})
    };
    let found = client.request("server/discover", json!({"_meta": meta("2026-07-28")}));
    let versions = found["result"]["supportedVersions"].to_string();
    assert!(versions.contains("2026-07-28"), "{found}");
    assert!(!versions.contains("2025-03-26"), "{found}");
    let ran = client.request(
        "tools/call",
        json!({"name": "simulate", "arguments": small("New"), "_meta": meta("2026-07-28")}),
    );
    assert_eq!(
        ran["result"]["structuredContent"]["status"], "completed",
        "{ran}"
    );
    let refused = client.request("tools/list", json!({"_meta": meta("2025-03-26")}));
    assert!(refused.get("error").is_some(), "{refused}");
    client.close();
}

#[test]
fn malformed_input_gets_an_answer_and_a_warning() {
    let dir = TempDir::new().unwrap();
    let mut client = Client::start(dir.path());
    for (line, code) in [
        (&b"{bad json\n"[..], -32700),
        (
            b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"\xff\"}\n",
            -32700,
        ),
        (
            b"[{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}]\n",
            -32600,
        ),
    ] {
        client.send_raw(line);
        let reply = client.next();
        assert_eq!(reply["error"]["code"], code, "{reply}");
        assert!(reply.get("id").is_none(), "{reply}");
    }
    client.send_raw(
        b"{\"jsonrpc\":\"2.0\",\"id\":81,\"method\":\"tools/call\",\"params\":{\"name\":\"\\ud83d\"}}\n",
    );
    let reply = client.next();
    assert_eq!(
        (&reply["id"], &reply["error"]["code"]),
        (&json!(81), &json!(-32700))
    );
    let reason = reply["error"]["message"].as_str().unwrap();
    assert!(reason.contains("half of a character"), "{reason}");
    // Whoever sent an id gets it back, or would wait forever.
    client.send_raw(b"{\"jsonrpc\":\"2.0\",\"id\":82,\"method\":\"tools/list\",\"params\":[1]}\n");
    let reply = client.next();
    assert_eq!(
        (&reply["id"], &reply["error"]["code"]),
        (&json!(82), &json!(-32602))
    );
    let deep = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":83,\"method\":\"tools/call\",\"params\":{{\"name\":\"list_spaces\",\"arguments\":{{\"a\":{}{}}}}}}}\n",
        "[".repeat(300),
        "]".repeat(300)
    );
    client.send_raw(deep.as_bytes());
    let reply = client.next();
    assert_eq!(
        (&reply["id"], &reply["error"]["code"]),
        (&json!(83), &json!(-32600))
    );

    // Longer than a line may be.
    let long = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":84,\"method\":\"tools/list\",\"params\":{{\"x\":\"{}\"}}}}\n",
        "a".repeat(17 * 1024 * 1024)
    );
    client.send_raw(long.as_bytes());
    let reply = client.next();
    assert_eq!(
        (&reply["id"], &reply["error"]["code"]),
        (&json!(84), &json!(-32600))
    );

    // One message in two parts, then many at once.
    client.send_raw(b"{\"jsonrpc\":\"2.0\",\"id\":90,");
    thread::sleep(Duration::from_millis(50));
    client.send_raw(b"\"method\":\"ping\"}\n");
    assert_eq!(client.next()["id"], 90);
    let many: String = (100..200)
        .map(|id| format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"ping\"}}\n"))
        .collect();
    client.send_raw(many.as_bytes());
    let mut ids: Vec<_> = (100..200)
        .map(|_| client.next()["id"].as_u64().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, (100..200).collect::<Vec<_>>());
    let errors = client.close();
    assert!(errors.contains("Refused a message"), "{errors}");
}

#[test]
fn closing_before_the_handshake_is_no_failure() {
    let dir = TempDir::new().unwrap();
    let client = Client::spawn(dir.path());
    // `close` checks the exit code.
    assert_eq!(client.close(), "");
}

#[test]
fn version_and_help() {
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_current-mcp"))
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(
        run(&["--version"]),
        format!("current-mcp {}\n", env!("CARGO_PKG_VERSION"))
    );
    let help = run(&["--help"]);
    for option in [
        "--data-dir",
        "--max-concurrent-runs",
        "--max-calls-per-run",
        "--max-total-calls",
        "CURRENT_MCP_MAX_TOTAL_CALLS",
        "providers",
    ] {
        assert!(help.contains(option), "{option}");
    }
    assert!(run(&["providers", "--help"]).contains("--key-stdin"));
    assert!(run(&["providers", "add", "--help"]).contains("--key-env"));
    for bad in [&["--nope"][..], &["--max-calls-per-run", "0"]] {
        let bad = Command::new(env!("CARGO_BIN_EXE_current-mcp"))
            .args(bad)
            .output()
            .unwrap();
        assert!(!bad.status.success());
        assert!(bad.stdout.is_empty());
        assert!(!bad.stderr.is_empty());
    }
}

/// The app may have been updated before the server.
#[test]
fn data_of_a_newer_version_is_refused_plainly() {
    let dir = TempDir::new().unwrap();
    Client::start(dir.path()).close();
    let file = dir.path().join("current.db");
    let database = rusqlite::Connection::open(&file).unwrap();
    let version = || -> i64 {
        database
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap()
    };
    let newer = version() + 1;
    database.pragma_update(None, "user_version", newer).unwrap();
    for arguments in [&[][..], &["providers", "list"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_current-mcp"))
            .arg("--data-dir")
            .arg(dir.path())
            .args(arguments)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        let said = String::from_utf8(output.stderr).unwrap();
        for part in [
            "a newer version of Current than this server",
            "must be the same version when they share a data folder",
        ] {
            assert!(said.contains(part), "{said}");
        }
    }
    assert_eq!(version(), newer);
}
