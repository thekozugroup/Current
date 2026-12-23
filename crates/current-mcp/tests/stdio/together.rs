//! Calls at the same time, from one client or several, and calls that are repeated.

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn two_processes_share_runs() {
    let endpoint = Endpoint::slow(300).await;
    let (dir, mut one) = setup(&endpoint);
    let mut two = Client::start(dir.path());
    let id = id(&one.ok(
        "create_simulation",
        with(small("Shared"), json!({"concurrency": 1})),
    ));
    one.ok("run_simulation", json!({"id": id, "wait_seconds": 0}));
    let listed = two.ok("list_simulations", json!({}));
    assert_eq!(listed["simulations"][0]["status"], "running");
    let message = two.fail("run_simulation", json!({"id": id}));
    assert!(message.contains("already running"), "{message}");

    // Closing a server leaves the runs of others alone.
    let mut three = Client::start(dir.path());
    three.ok("get_simulation", json!({"id": id, "wait_seconds": 0}));
    three.close();
    let state = one.ok("get_simulation", json!({"id": id, "wait_seconds": 0}));
    assert_eq!(state["status"], "running");

    let stopped = two.ok("cancel_simulation", json!({"id": id}));
    assert_eq!(stopped["status"], "cancelled");
    let seen = one.ok("get_simulation", json!({"id": id}));
    assert_eq!(seen["status"], "cancelled");

    // A server that was killed cannot stop its run. The message says how long it takes.
    let id = self::id(&one.ok(
        "simulate",
        with(
            small("Orphan"),
            json!({"concurrency": 1, "wait_seconds": 0}),
        ),
    ));
    one.kill();
    let call = two.call("cancel_simulation", json!({"id": id}));
    assert!(text(&call).contains("90 seconds"), "{}", text(&call));
    two.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_makes_repeated_calls_safe() {
    let endpoint = Endpoint::slow(100).await;
    let (_dir, mut client) = setup(&endpoint);
    let args = with(
        small("Once"),
        json!({"idempotency_key": "price-1", "concurrency": 1}),
    );
    let first = client.ok("simulate", with(args.clone(), json!({"wait_seconds": 0})));
    assert_eq!(first["status"], "running");
    assert_eq!(first["existed"], false);
    let call = client.call("simulate", with(args.clone(), json!({"name": "Twice"})));
    let second = &call["structuredContent"];
    assert_eq!(second["id"], first["id"]);
    assert_eq!(second["existed"], true);
    assert_eq!(second["status"], "completed");
    assert!(text(&call).contains("used before"), "{}", text(&call));
    let calls = endpoint.calls();
    let third = client.ok("simulate", args.clone());
    assert_eq!(third["id"], first["id"]);
    assert_eq!(endpoint.calls(), calls, "the run was paid twice");
    let created = checked(&mut client, "create_simulation", args);
    assert_eq!(created["id"], first["id"]);
    assert_eq!(created["existed"], true);
    assert_eq!(client.ok("list_simulations", json!({}))["total"], 1);

    let draft = with(small("Draft"), json!({"idempotency_key": "d"}));
    let one = client.ok("create_simulation", draft.clone());
    let two = client.ok("create_simulation", draft);
    assert_eq!(one["id"], two["id"]);
    assert_eq!(
        (&one["existed"], &two["existed"]),
        (&json!(false), &json!(true))
    );
    client.close();
}

/// Four changes at the same moment, over and over: every one finds its turn.
#[tokio::test(flavor = "multi_thread")]
async fn four_changes_at_once_are_never_refused() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (_dir, mut client) = setup(&endpoint);
    let id = id(&client.ok("create_simulation", small("Busy")));
    for i in 0..25 {
        let results = client.together(&[
            ("update_simulation", json!({"id": id, "rounds": 3 + i % 5})),
            (
                "update_simulation",
                json!({"id": id, "question": format!("Question {i}?")}),
            ),
            (
                "update_simulation",
                json!({"id": id, "population": {"size": 10 + i}}),
            ),
            (
                "update_simulation",
                json!({"id": id, "context": format!("Context {i}.")}),
            ),
        ]);
        for result in &results {
            assert_ne!(result["isError"], true, "{i}: {}", text(result));
        }
    }
    client.close();
}

/// Far from the total, a refusal is never about the total. It would be if the numbers of the
/// setup that was read were compared with the setup that was about to run.
fn assert_refused_for_what_happened(results: &[Value]) {
    for message in results.iter().filter(|r| r["isError"] == true).map(text) {
        assert!(!message.contains("--max-total-calls"), "{message}");
    }
}

/// Checks and starts of a run are one step: a larger setup never slips in between. The
/// endpoint must never answer, so that a run that has started goes on until it is deleted.
fn race_for_the_limit(one: &mut Client, mut other: Option<&mut Client>, attempts: u64) {
    let draft = |name: String| {
        with(
            small(&name),
            json!({"population": {"size": 4}, "rounds": 1, "events": [], "concurrency": 1}),
        )
    };
    let alone = other.is_none();
    let (mut started, mut refused, mut turn) = (0, 0, 0);
    // Which one wins depends on the machine, so go on until both have won. In one server, a
    // change that comes with the start may win every time.
    until("the race is over", || {
        let id = id(&one.ok("create_simulation", draft(format!("Race {turn}"))));
        let run = ("run_simulation", json!({"id": id, "wait_seconds": 0}));
        let grow = (
            "update_simulation",
            json!({"id": id, "population": {"size": 200}, "rounds": 20}),
        );
        let run_first = turn % 2 == 0;
        match &mut other {
            None => {
                let calls = if run_first { [run, grow] } else { [grow, run] };
                assert_refused_for_what_happened(&one.together(&calls));
            }
            Some(other) => {
                // The second comes at another moment of the first each time, or after it.
                let pause = Duration::from_millis(15 * (turn / 2 % 10));
                let (running, growing);
                if run_first {
                    running = one.post_all(&[run]);
                    thread::sleep(pause);
                    growing = other.post_all(&[grow]);
                } else {
                    growing = other.post_all(&[grow]);
                    thread::sleep(pause);
                    running = one.post_all(&[run]);
                }
                other.results(&growing);
                assert_refused_for_what_happened(&one.results(&running));
            }
        }
        let now = one.ok(
            "get_simulation",
            json!({"id": id, "wait_seconds": 0, "setup": true}),
        );
        if now["status"] == "draft" {
            refused += 1;
            assert_eq!(now["config"]["population"]["size"], 200, "{now}");
        } else {
            started += 1;
            assert_eq!(now["config"]["population"]["size"], 4, "{now}");
            assert_eq!(now["config"]["rounds"], 1);
        }
        one.ok("delete_simulation", json!({"id": id}));
        turn += 1;
        turn >= attempts && refused > 0 && (started > 0 || alone)
    });
}

#[tokio::test(flavor = "multi_thread")]
async fn a_setup_that_grows_while_it_starts_never_passes_the_limit() {
    let endpoint = Endpoint::slow(NEVER).await;
    let dir = TempDir::new().unwrap();
    endpoint.add_to(dir.path());
    let mut client = Client::start_with(
        dir.path(),
        &["--max-calls-per-run", "100", "--max-total-calls", "100000"],
    );
    race_for_the_limit(&mut client, None, 30);
    let mut other = Client::start(dir.path());
    race_for_the_limit(&mut client, Some(&mut other), 30);

    // A change within the limits: what is set aside is what the run that started can take.
    let args = json!({"population": {"size": 4}, "rounds": 1, "events": [], "concurrency": 1});
    let (mut started, mut turn) = (0, 0);
    // The change comes later each time, so sooner or later the run wins.
    until("a run has started", || {
        let draft = client.ok("create_simulation", with(small("Aside"), args.clone()));
        let about = json!({"id": draft["id"]});
        let left = |client: &mut Client, key: &str| {
            let estimate = client.ok("estimate_simulation", about.clone());
            estimate[key].as_u64().unwrap()
        };
        // What the run before kept is given back only when that run has ended.
        until("nothing is set aside", || {
            left(&mut client, "total_set_aside") == 0
        });
        let before = left(&mut client, "total_left");
        let running = client.post_all(&[(
            "run_simulation",
            json!({"id": draft["id"], "wait_seconds": 0}),
        )]);
        thread::sleep(Duration::from_millis(10 * turn));
        other.call("update_simulation", json!({"id": draft["id"], "rounds": 2}));
        let ran = client.results(&running);
        assert_refused_for_what_happened(&ran);
        if ran[0]["isError"] != true {
            started += 1;
            let after = left(&mut client, "total_left");
            assert_eq!(before - after, left(&mut client, "max_calls"), "{turn}");
        }
        client.ok("delete_simulation", about.clone());
        turn += 1;
        turn >= 20 && started > 0
    });
    other.close();
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn changes_at_the_same_time_all_arrive() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (dir, mut client) = setup(&endpoint);
    let mut other = Client::start(dir.path());
    let id = id(&client.ok("create_simulation", small("Shared")));
    for i in 0..15 {
        let (rounds, size) = (3 + i % 5, 10 + i);
        let question = format!("Question {i}?");
        let theirs = other.post_all(&[(
            "update_simulation",
            json!({"id": id, "population": {"size": size}}),
        )]);
        let done = client.together(&[
            ("update_simulation", json!({"id": id, "rounds": rounds})),
            ("update_simulation", json!({"id": id, "question": question})),
        ]);
        let theirs = other.results(&theirs);
        let mut revisions: Vec<_> = done
            .iter()
            .chain(&theirs)
            .map(|result| {
                assert_ne!(result["isError"], true, "{}", text(result));
                let revision = result["structuredContent"]["revision"].as_u64().unwrap();
                assert!(text(result).contains(&format!("now revision {revision}.")));
                revision
            })
            .collect();
        revisions.sort_unstable();
        let now = client.ok("get_simulation", json!({"id": id}));
        assert_eq!(now["config"]["rounds"], rounds, "{i}");
        assert_eq!(now["config"]["question"], question.as_str(), "{i}");
        assert_eq!(now["config"]["population"]["size"], size, "{i}");
        // Each one wrote a revision of its own, one after the other.
        let last = now["revision"].as_u64().unwrap();
        assert_eq!(revisions, [last - 2, last - 1, last]);
    }
    client.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_space_or_key_is_made_once_however_many_ask() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (dir, mut client) = setup(&endpoint);
    let mut other = Client::start(dir.path());
    for i in 0..15 {
        let space = format!("New {i}");
        let make = |name: &str, extra: Value| {
            let args = with(small(name), json!({"space": space}));
            ("create_simulation", with(args, extra))
        };
        let key = json!({"idempotency_key": format!("key-{i}")});
        let theirs = other.post_all(&[make("D", key.clone()), make("A", json!({}))]);
        let ours = client.together(&[
            make("B", json!({})),
            make("C", json!({})),
            make("D", key.clone()),
        ]);
        let theirs = other.results(&theirs);
        let all: Vec<_> = ours
            .iter()
            .chain(&theirs)
            .map(|result| {
                assert_ne!(result["isError"], true, "{}", text(result));
                result["structuredContent"].clone()
            })
            .collect();
        assert!(all.iter().all(|made| made["space"] == all[0]["space"]));
        let new = all.iter().filter(|made| made["space_created"] == true);
        assert_eq!(new.count(), 1, "{all:?}");
        let keyed: Vec<_> = all.iter().filter(|made| made["name"] == "D").collect();
        assert_eq!(keyed[0]["id"], keyed[1]["id"]);
        assert_ne!(keyed[0]["existed"], keyed[1]["existed"]);
    }
    let spaces = client.ok("list_spaces", json!({}));
    assert_eq!(spaces["spaces"].as_array().unwrap().len(), 15);
    assert_eq!(client.ok("list_simulations", json!({}))["total"], 60);
    // Two at once: one makes it, the other is told that it exists, with its id.
    let made = client.together(&[
        ("create_space", json!({"name": "Twice"})),
        ("create_space", json!({"name": "Twice"})),
    ]);
    let (failed, worked): (Vec<_>, Vec<_>) = made.iter().partition(|r| r["isError"] == true);
    let id = worked[0]["structuredContent"]["id"].as_str().unwrap();
    assert!(text(failed[0]).contains(id), "{}", text(failed[0]));
    client.close();
}

/// A repeated call gives the same copy, whatever has happened since.
#[tokio::test(flavor = "multi_thread")]
async fn a_key_makes_repeated_copies_safe() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let (dir, mut client) = setup(&endpoint);
    let original = client.ok("simulate", small("Original"));
    let cheaper = json!({"factors": [{"name": "Price", "value": "3.00"}],
        "events": [{"round": 1, "content": "Tea is free. "}],
        "outcomes": [{"kind": "scale", "prompt": "Trust in the owner?"}],
        "population": {"segments": [{"name": "Regulars", "share": 100}]}});
    let args = json!({"id": original["id"], "name": "Copy", "changes": cheaper,
        "idempotency_key": "copy-1"});
    let first = checked(&mut client, "duplicate_simulation", args.clone());
    assert_eq!(first["existed"], false);
    let call = client.call("duplicate_simulation", args.clone());
    let second = &call["structuredContent"];
    assert_eq!(
        (&second["id"], &second["existed"]),
        (&first["id"], &json!(true))
    );
    assert_eq!(second["revision"], first["revision"]);
    assert_eq!(second["changed"], json!([]));
    assert!(text(&call).contains("used before"), "{}", text(&call));
    assert!(!text(&call).contains("differs from"), "{}", text(&call));
    // Also after the copy has run and the original is gone.
    client.ok("run_simulation", json!({"id": first["id"]}));
    client.ok("delete_simulation", json!({"id": original["id"]}));
    let third = client.call("duplicate_simulation", args.clone());
    assert_eq!(third["structuredContent"]["id"], first["id"], "{third}");
    assert_eq!(third["structuredContent"]["status"], "completed");
    assert!(!text(&third).contains("differs from"), "{}", text(&third));
    // Another request under the same key is not passed off as done.
    let other = with(args.clone(), json!({"changes": {"rounds": 4}}));
    let call = client.call("duplicate_simulation", other);
    assert_eq!(call["structuredContent"]["id"], first["id"]);
    assert!(text(&call).contains("differs from"), "{}", text(&call));
    assert_eq!(client.ok("list_simulations", json!({}))["total"], 1);

    // Two programs at once make one copy, with the changes in it.
    let mut other = Client::start(dir.path());
    for i in 0..10 {
        let args = json!({"id": first["id"], "idempotency_key": format!("k{i}"),
            "changes": {"rounds": 3}});
        let call = [("duplicate_simulation", args)];
        let theirs = other.post_all(&call);
        let ours = client.together(&call);
        let theirs = other.results(&theirs);
        let copies: Vec<_> = (ours.iter().chain(&theirs))
            .map(|call| {
                assert_ne!(call["isError"], true, "{}", text(call));
                &call["structuredContent"]
            })
            .collect();
        assert_eq!(copies[0]["id"], copies[1]["id"]);
        assert_ne!(copies[0]["existed"], copies[1]["existed"]);
        let copy = client.ok("get_simulation", json!({"id": copies[0]["id"]}));
        assert_eq!(copy["config"]["rounds"], 3, "{copy}");
    }
    assert_eq!(client.ok("list_simulations", json!({}))["total"], 11);
    other.close();
    client.close();
}
