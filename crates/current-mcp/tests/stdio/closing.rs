//! The end of the server: what happens to its runs, and what can hold it up.

use super::*;

/// Less than the 5 s that the server gives its runs to end, so that a run which uses them up is
/// noticed.
const LATE: Duration = Duration::from_secs(4);

#[tokio::test(flavor = "multi_thread")]
async fn closing_the_server_stops_its_runs_at_once_and_the_data_stays() {
    let endpoint = Endpoint::slow(400).await;
    let (dir, mut client) = setup(&endpoint);
    let id = id(&client.ok(
        "create_simulation",
        with(small("Left"), json!({"concurrency": 1})),
    ));
    let started = client.ok("run_simulation", json!({"id": id, "wait_seconds": 0}));
    assert_eq!(started["status"], "running");
    // A call that waits must not keep the run going.
    let waiting = client.post(
        "tools/call",
        json!({"name": "get_simulation", "arguments": {"id": id, "wait_seconds": 60}}),
    );
    thread::sleep(Duration::from_millis(500));
    let closed = Instant::now();
    client.hang_up();
    let reply = client.reply(waiting);
    let message = text(&reply["result"]);
    assert!(message.contains("server is closing"), "{message}");
    client.wait();
    assert!(closed.elapsed() < LATE, "{:?}", closed.elapsed());
    let calls = endpoint.calls();
    thread::sleep(Duration::from_millis(1000));
    assert_eq!(endpoint.calls(), calls, "the run went on");

    let mut client = Client::start(dir.path());
    let state = client.ok("get_simulation", json!({"id": id}));
    assert_eq!(state["status"], "cancelled");
    client.close();
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_termination_signal_stops_runs_and_says_so() {
    let endpoint = Endpoint::slow(400).await;
    let (dir, mut client) = setup(&endpoint);
    let waiting = client.post(
        "tools/call",
        json!({"name": "simulate", "arguments": with(small("Signal"), json!({"concurrency": 1})),
               "_meta": {"progressToken": 1}}),
    );
    client.notification();
    client.terminate();
    let message = text(&client.reply(waiting)["result"]);
    assert!(message.contains("stopped the run"), "{message}");
    assert!(!message.contains("continues"), "{message}");
    client.wait();

    let mut client = Client::start(dir.path());
    let listed = client.ok("list_simulations", json!({}));
    assert_eq!(listed["simulations"][0]["status"], "cancelled");
    client.close();
}

#[test]
fn a_locked_database_does_not_hold_up_other_requests() {
    let dir = TempDir::new().unwrap();
    let mut client = Client::start(dir.path());
    let lock = rusqlite::Connection::open(dir.path().join("current.db")).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    let waiting: Vec<_> = (0..4)
        .map(|i| {
            client.post(
                "tools/call",
                json!({"name": "create_space", "arguments": {"name": format!("S{i}")}}),
            )
        })
        .collect();
    thread::sleep(Duration::from_millis(200));
    let asked = Instant::now();
    client.request("ping", json!({}));
    assert!(asked.elapsed() < HELD_UP, "{:?}", asked.elapsed());
    let message = text(&client.next()["result"]);
    assert!(
        message.contains("Another program is using Current’s data"),
        "{message}"
    );
    assert!(!message.contains("folder"), "{message}");
    lock.execute_batch("ROLLBACK").unwrap();
    drop(waiting);
}

/// The endpoint answers nothing here. So whatever the server says or does, it does while the
/// run and two tests still wait, on a computer of any speed.
#[tokio::test(flavor = "multi_thread")]
async fn many_tests_hold_up_neither_other_calls_nor_the_end() {
    let endpoint = Endpoint::slow(NEVER).await;
    let (dir, mut client) = setup(&endpoint);
    let going = client.ok(
        "simulate",
        with(varied("Going"), json!({"wait_seconds": 0})),
    );
    let tests = vec![("test_provider", json!({})); 600];
    let sent = client.post_all(&tests);
    let mut refused = 0;
    while refused < 598 {
        let message = client.next();
        assert!(sent.contains(&message["id"].as_u64().unwrap()), "{message}");
        let message = text(&message["result"]);
        assert!(message.contains("2 tests are going on"), "{message}");
        assert!(message.contains("call the tool again"), "{message}");
        refused += 1;
    }
    // The first request of the run and the two tests are on their way.
    until("three requests arrived", || endpoint.calls() == 3);
    // Any other reply before these would be that of a test that had ended.
    client.request("ping", json!({}));
    let state = client.ok(
        "get_simulation",
        json!({"id": going["id"], "wait_seconds": 0}),
    );
    assert_eq!(state["status"], "running");

    // The tests are answered, although the endpoint never answers, and the process ends.
    client.hang_up();
    for _ in 0..2 {
        let message = text(&client.next()["result"]);
        assert!(message.contains("server is closing"), "{message}");
    }
    client.wait();
    assert_eq!(endpoint.calls(), 3, "requests went on after the end");
    // The run was stopped and stored, not left behind.
    let mut later = Client::start(dir.path());
    let state = later.ok("get_simulation", json!({"id": going["id"]}));
    assert_eq!(state["status"], "cancelled");
    later.close();
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_stops_reading_ends_the_server_and_its_runs() {
    use std::{
        io::{BufRead, BufReader, Write},
        process::Stdio,
    };

    let endpoint = Endpoint::slow(200).await;
    let (dir, client) = setup(&endpoint);
    client.close();
    let mut child = Command::new(env!("CARGO_BIN_EXE_current-mcp"))
        .arg("--data-dir")
        .arg(dir.path())
        .env("MOCK_API_KEY", KEY)
        .env("NO_PROXY", "127.0.0.1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "test", "version": "1"}}});
    let run = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
        "name": "simulate", "arguments": with(varied("Deaf"), json!({"wait_seconds": 0}))}});
    let ready = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    writeln!(stdin, "{hello}\n{ready}\n{run}").unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    for _ in 0..2 {
        line.clear();
        stdout.read_line(&mut line).unwrap();
    }
    assert!(line.contains("running"), "{line}");
    drop(stdout);
    let ping = json!({"jsonrpc": "2.0", "id": 3, "method": "ping"});
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(8) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("the server went on without a reader");
        }
        // The next reply finds nobody. More than one, because a process that another test
        // starts right now holds a copy of the pipe for a moment.
        let _ = writeln!(stdin, "{ping}");
        thread::sleep(Duration::from_millis(20));
    }
    let calls = endpoint.calls();
    thread::sleep(Duration::from_millis(500));
    assert_eq!(endpoint.calls(), calls);
    drop(stdin);
}
