//! Endpoints that misbehave, and credentials that must stay where they are.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use common::{Fault, KEY, Lab, options, send};
use current_core::{Core, ErrorCode};
use serde_json::{Value, json};
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};

async fn server(response: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(response)
        .mount(&server)
        .await;
    server
}

fn core() -> (tempfile::TempDir, Arc<Core>) {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(dir.path(), options()).unwrap();
    (dir, core)
}

/// Tests an endpoint and returns the error.
async fn problem(kind: &str, base: &str) -> String {
    let (_dir, core) = core();
    let draft = json!({"kind": kind, "baseUrl": base, "apiKey": KEY, "defaultModel": "m",
                       "headers": {"X-Token": "second-secret"}});
    let test = send(&core, "providers/test", json!({"draft": draft}))
        .await
        .unwrap();
    assert_eq!(test["ok"], false, "{test}");
    test["error"].as_str().unwrap().to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn redirects_are_named_and_not_followed() {
    for kind in ["openai", "anthropic"] {
        for status in [301, 302, 303, 307, 308] {
            let thief = server(ResponseTemplate::new(200)).await;
            let to = format!("{}/v1/x?token=abc", thief.uri());
            let front = server(ResponseTemplate::new(status).insert_header("location", to)).await;
            let error = problem(kind, &format!("{}/v1", front.uri())).await;
            assert!(
                thief.received_requests().await.unwrap().is_empty(),
                "{kind} {status}"
            );
            assert!(error.contains(&thief.uri()), "{error}");
            assert!(
                error.contains("base URL") && !error.contains("abc"),
                "{error}"
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn misleading_replies_get_a_useful_error() {
    let page = "<!DOCTYPE html><html><body>Blocked</body></html>";
    let stream = "data: {\"choices\":[{\"delta\":{\"content\":\"o\"}}]}\n\ndata: [DONE]\n";
    let unexpected = json!({"error": "Unexpected endpoint or method. (POST /chat/completions)"});
    for (path, response, has, has_not) in [
        (
            "/v1",
            ResponseTemplate::new(200).set_body_string(stream),
            "streams its replies",
            "base URL",
        ),
        (
            "",
            ResponseTemplate::new(200).set_body_json(&unexpected),
            "/v1",
            "502",
        ),
        (
            "/v1",
            ResponseTemplate::new(200).set_body_json(&unexpected),
            "did not find",
            "502",
        ),
        ("", ResponseTemplate::new(404), "need /v1 at the end", "502"),
        (
            "/v1",
            ResponseTemplate::new(404),
            "did not find",
            "need /v1",
        ),
        (
            "/api/v3",
            ResponseTemplate::new(404),
            "did not find",
            "need /v1",
        ),
        (
            "/v1",
            ResponseTemplate::new(403).set_body_string(page),
            "firewall",
            "API key",
        ),
        (
            "/v1",
            ResponseTemplate::new(403).set_body_json(json!({"error": "no"})),
            "API key",
            "firewall",
        ),
        (
            "/v1",
            ResponseTemplate::new(200).set_body_json(json!({"error": "overloaded"})),
            "overloaded",
            "502",
        ),
    ] {
        let endpoint = server(response).await;
        let error = problem("openai", &format!("{}{path}", endpoint.uri())).await;
        assert!(error.contains(has), "{has}: {error}");
        assert!(!error.contains(has_not), "{has_not}: {error}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_error_beside_an_answer_is_no_error() {
    for nothing in [json!(false), json!(null), json!(""), json!({})] {
        let reply = json!({"error": nothing, "choices": [{"message": {"content": "ok"}}]});
        let endpoint = server(ResponseTemplate::new(200).set_body_json(reply)).await;
        let (_dir, core) = core();
        let draft = json!({"kind": "openai", "baseUrl": format!("{}/v1", endpoint.uri()), "defaultModel": "m"});
        let test = send(&core, "providers/test", json!({"draft": draft}))
            .await
            .unwrap();
        assert_eq!(test["ok"], true, "{test}");
    }
}

/// Serves replies that would run to 400 MB, and counts what was taken.
fn flood(status: &'static str) -> (String, Arc<AtomicU64>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let sent = Arc::new(AtomicU64::new(0));
    let counter = Arc::clone(&sent);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut request = [0; 16 * 1024];
            let _ = stream.read(&mut request);
            let head = format!(
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ntransfer-encoding: chunked\r\n\r\n"
            );
            if stream.write_all(head.as_bytes()).is_err() {
                continue;
            }
            let block = vec![b' '; 64 * 1024];
            for _ in 0..6400 {
                let sent = write!(stream, "{:x}\r\n", block.len())
                    .and_then(|()| stream.write_all(&block))
                    .and_then(|()| stream.write_all(b"\r\n"));
                if sent.is_err() {
                    break;
                }
                counter.fetch_add(block.len() as u64, Ordering::SeqCst);
            }
        }
    });
    (base, sent)
}

#[tokio::test(flavor = "multi_thread")]
async fn endless_replies_are_cut_off() {
    for status in ["200 OK", "400 Bad Request", "500 Internal Server Error"] {
        let (base, sent) = flood(status);
        let error = problem("openai", &base).await;
        assert!(error.contains("larger than 4 MB"), "{status}: {error}");
        let (_dir, core) = core();
        let models = send(
            &core,
            "providers/models",
            json!({"draft": {"kind": "openai", "baseUrl": base}}),
        )
        .await
        .unwrap_err();
        assert_eq!(models.code, ErrorCode::Provider);
        assert!(models.message.contains("larger than 4 MB"), "{models}");
        tokio::time::sleep(Duration::from_millis(200)).await;
        // Two replies of 4 MB, plus what the sockets hold.
        let taken = sent.load(Ordering::SeqCst);
        assert!(taken < 40 * 1024 * 1024, "{status}: {taken}");
    }
}

fn files_with(dir: &std::path::Path, secret: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| String::from_utf8_lossy(&std::fs::read(path).unwrap()).contains(secret))
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn every_header_value_is_a_secret() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let headers = json!({
        "X-Gateway": format!("Bearer {KEY}"), "X-Session": "s-e-s-s", "Cookie": "a=b-c-d-e",
        "x-title": "Cafe", "HTTP-Referer": "https://cafe.test", "anthropic-beta": "x"
    });
    let saved = lab
        .call(
            "providers/update",
            json!({"id": lab.provider, "headers": headers}),
        )
        .await;
    let want = json!({
        "X-Gateway": "[hidden]", "X-Session": "[hidden]", "Cookie": "[hidden]",
        "x-title": "Cafe", "HTTP-Referer": "https://cafe.test", "anthropic-beta": "x"
    });
    assert_eq!(saved["headers"], want);
    let list = lab.call("providers/list", json!({})).await;
    assert_eq!(list[0]["headers"], want);
    assert_eq!(files_with(lab.dir.path(), KEY), ["secrets.json"]);
    assert_eq!(files_with(lab.dir.path(), "s-e-s-s"), ["secrets.json"]);
    lab.call("providers/test", json!({"id": lab.provider}))
        .await;
    let requests = lab.server.received_requests().await.unwrap();
    let sent = &requests.last().unwrap().headers;
    assert_eq!(sent["x-gateway"], format!("Bearer {KEY}").as_str());
    assert_eq!(
        (&sent["x-session"], &sent["x-title"]),
        (&"s-e-s-s".parse().unwrap(), &"Cafe".parse().unwrap())
    );
}

/// Puts header values where an earlier version kept them.
fn plant(dir: &std::path::Path, provider: &str) {
    let database = rusqlite::Connection::open(dir.join("current.db")).unwrap();
    database
        .execute(
            "UPDATE providers SET headers = ?2 WHERE id = ?1",
            [
                provider,
                r#"{"X-Gateway":"old-plain-secret","x-title":"Cafe"}"#,
            ],
        )
        .unwrap();
    database
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .unwrap();
    let copy = dir.join("current.backup-v2.db");
    database
        .execute("VACUUM INTO ?1", [copy.to_str().unwrap()])
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn header_values_of_earlier_versions_move_out_of_the_database() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let folder = tempfile::tempdir().unwrap();
    for name in ["current.db", "secrets.json"] {
        // A copy, so that no other connection is open.
        rusqlite::Connection::open(lab.dir.path().join("current.db"))
            .unwrap()
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
            .unwrap();
        std::fs::copy(lab.dir.path().join(name), folder.path().join(name)).unwrap();
    }
    plant(folder.path(), &lab.provider);
    assert_eq!(files_with(folder.path(), "old-plain-secret").len(), 2);
    let core = Core::open(folder.path(), options()).unwrap();
    assert_eq!(
        files_with(folder.path(), "old-plain-secret"),
        ["secrets.json"]
    );
    let provider = core.provider(&lab.provider).unwrap();
    assert_eq!(provider.headers["X-Gateway"], "[hidden]");
    assert_eq!(provider.headers["x-title"], "Cafe");
    let test = send(&core, "providers/test", json!({"id": lab.provider}))
        .await
        .unwrap();
    assert_eq!(test["ok"], true, "{test}");
    let requests = lab.server.received_requests().await.unwrap();
    let sent = &requests.last().unwrap().headers;
    assert_eq!(sent["x-gateway"], "old-plain-secret");
    // The key that was there is still there.
    assert_eq!(sent["authorization"], format!("Bearer {KEY}").as_str());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_keys_file_does_not_lock_the_user_out() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    lab.call(
        "providers/update",
        json!({"id": lab.provider, "headers": {"X-Gateway": KEY}}),
    )
    .await;
    let file = lab.dir.path().join("secrets.json");
    std::fs::write(&file, "{ not json").unwrap();
    // Opening works too, also when there is something to move.
    let database = rusqlite::Connection::open(lab.dir.path().join("current.db")).unwrap();
    database
        .execute(
            "UPDATE providers SET headers = '{\"X-Old\":\"old-plain-secret\"}'",
            [],
        )
        .unwrap();
    let core = Core::open(lab.dir.path(), options()).unwrap();
    let list = send(&core, "providers/list", json!({})).await.unwrap();
    assert_eq!(list[0]["headers"], json!({"X-Old": "[hidden]"}));
    let error = send(&core, "providers/test", json!({"id": lab.provider}))
        .await
        .unwrap_err();
    assert!(
        error.message.contains("secrets.json) is damaged"),
        "{error}"
    );
    send(&core, "providers/delete", json!({"id": lab.provider}))
        .await
        .unwrap();
    assert_eq!(
        send(&core, "providers/list", json!({})).await.unwrap(),
        json!([])
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ not json");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_header_value_is_reported_and_not_sent() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    lab.call(
        "providers/update",
        json!({"id": lab.provider, "headers": {"X-Gateway": KEY}}),
    )
    .await;
    std::fs::remove_file(lab.dir.path().join("secrets.json")).unwrap();
    let test = lab
        .call("providers/test", json!({"id": lab.provider}))
        .await;
    let text = test["error"].as_str().unwrap();
    assert!(
        text.contains("\"X-Gateway\" is missing") && text.contains("Enter it again"),
        "{text}"
    );
    let id = lab.create(lab.config()).await;
    let error = lab.fail("simulations/run", json!({"id": id})).await;
    assert!(error.message.contains("X-Gateway"), "{error}");
    let state = lab.call("simulations/progress", json!({"id": id})).await;
    assert_eq!(state["status"], "draft");
    assert!(lab.server.received_requests().await.unwrap().is_empty());
}

#[test]
fn two_processes_saving_keys_lose_none() {
    let dir = tempfile::tempdir().unwrap();
    let cores: Vec<Arc<Core>> = (0..2)
        .map(|_| Core::open(dir.path(), options()).unwrap())
        .collect();
    std::thread::scope(|scope| {
        for core in &cores {
            scope.spawn(move || {
                for i in 0..40 {
                    let draft = json!({"name": format!("P{i}"), "kind": "openai",
                                       "baseUrl": "http://localhost:1/v1", "apiKey": "k-123456"});
                    core.create_provider(serde_json::from_value(draft).unwrap())
                        .unwrap();
                }
            });
        }
    });
    let providers = cores[0].providers().unwrap();
    assert_eq!(providers.len(), 80);
    assert!(providers.iter().all(|p| json!(p.key_source) == "stored"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_in_the_clear_is_pointed_out() {
    let (_dir, core) = core();
    for (base, key, headers, host) in [
        (
            "http://192.0.2.7:8080/v1",
            KEY,
            json!({}),
            Some("192.0.2.7"),
        ),
        (
            "http://models.lan/v1",
            "",
            json!({"X-Gateway": "abcd"}),
            Some("models.lan"),
        ),
        ("http://models.lan/v1", "", json!({"X-Title": "abcd"}), None),
        ("http://models.lan/v1", "", json!({}), None),
        ("https://models.lan/v1", KEY, json!({}), None),
        ("http://localhost:11434/v1", KEY, json!({}), None),
        ("http://127.0.0.1:1/v1", KEY, json!({}), None),
        ("http://[::1]:1/v1", KEY, json!({}), None),
    ] {
        let body = json!({"name": "P", "kind": "openai", "baseUrl": base, "apiKey": key, "headers": headers});
        let saved = send(&core, "providers/create", body).await.unwrap();
        let want = host.map(|host| format!("The key is sent unencrypted to {host}."));
        assert_eq!(saved["warning"], json!(want), "{base}");
        let list = send(&core, "providers/list", json!({})).await.unwrap();
        assert_eq!(
            list.as_array().unwrap().last().unwrap()["warning"],
            json!(want)
        );
    }
    // An unsaved draft is told as well. The address belongs to no one.
    let draft = json!({"kind": "openai", "baseUrl": "http://192.0.2.7/v1", "apiKey": KEY, "timeoutSecs": 5, "defaultModel": "m"});
    let test = send(&core, "providers/test", json!({"draft": draft}))
        .await
        .unwrap();
    assert_eq!(test["warning"], "The key is sent unencrypted to 192.0.2.7.");
}

#[tokio::test(flavor = "multi_thread")]
async fn no_request_carries_what_was_never_a_key() {
    // Setting a variable in this process would need `unsafe`, so a child gets it.
    let endpoint = server(ResponseTemplate::new(200).set_body_json(json!({
        "choices": [{"message": {"content": "ok"}}]
    })))
    .await;
    let base = format!("{}/v1", endpoint.uri());
    let mut child = std::process::Command::new(std::env::current_exe().unwrap());
    child
        .args([
            "--exact",
            "with_a_placeholder_in_the_environment",
            "--ignored",
        ])
        .env("CURRENT_TEST_PLACEHOLDER", "${OPENAI_API_KEY}")
        .env("CURRENT_TEST_ENDPOINT", base);
    let status = tokio::task::block_in_place(|| child.output()).unwrap();
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stdout)
    );
    let requests = endpoint.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert!(!requests[0].headers.contains_key("authorization"));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "started by no_request_carries_what_was_never_a_key with its environment"]
async fn with_a_placeholder_in_the_environment() {
    let (_dir, core) = core();
    let base = std::env::var("CURRENT_TEST_ENDPOINT").unwrap();
    let body = json!({"name": "P", "kind": "openai", "baseUrl": base, "defaultModel": "m",
                      "apiKeyEnv": "CURRENT_TEST_PLACEHOLDER"});
    let saved = send(&core, "providers/create", body).await.unwrap();
    assert_eq!(saved["keySource"], "none");
    let test = send(&core, "providers/test", json!({"id": saved["id"]}))
        .await
        .unwrap();
    assert_eq!(test["ok"], Value::Bool(true), "{test}");
}
