//! What the server says it has spent, compared with what the endpoint received.
// Helpers outside `#[test]` functions may unwrap too: a panic is the failure report.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{
    thread,
    time::{Duration, Instant},
};

use common::{Behaviour, Client, Endpoint, HELD_UP, id, small, text, until, with};
use serde_json::{Value, json};
use tempfile::TempDir;

/// Requests a run of these tests has on their way at most.
const AT_ONCE: usize = 16;

fn number(value: &Value) -> usize {
    usize::try_from(value.as_u64().unwrap()).unwrap()
}

/// An endpoint and a server that may send it so many requests.
struct Till {
    endpoint: Endpoint,
    dir: TempDir,
    client: Client,
    total: usize,
    /// Requests that may have been counted and then cut off before they arrived.
    slack: usize,
}

impl Till {
    async fn open(total: usize, behaviour: Behaviour) -> Self {
        let endpoint = Endpoint::start(behaviour).await;
        let dir = TempDir::new().unwrap();
        endpoint.add_to(dir.path());
        let client = Client::start_with(dir.path(), &["--max-total-calls", &total.to_string()]);
        Self {
            endpoint,
            dir,
            client,
            total,
            slack: 0,
        }
    }

    /// What an estimate says. The setup it is about is not saved, so this changes nothing.
    fn estimate(&mut self) -> Value {
        let setup = json!({"setup": {"question": "Q?"}});
        self.client.ok("estimate_simulation", setup)
    }

    /// What the server says it has used.
    fn used(&mut self) -> usize {
        self.total - number(&self.estimate()["total_left"])
    }

    /// What it keeps for runs that are going on.
    fn set_aside(&mut self) -> usize {
        number(&self.estimate()["total_set_aside"])
    }

    /// Compares that with what arrived at the endpoint, and returns it.
    fn check(&mut self, what: &str) -> usize {
        // Long enough for a request that should not have been sent.
        thread::sleep(Duration::from_millis(150));
        let (used, arrived, slack) = (self.used(), self.endpoint.calls(), self.slack);
        assert!(
            arrived <= used && used <= arrived + slack,
            "{what}: {arrived} arrived, {used} counted, up to {slack} cut off"
        );
        assert!(arrived <= self.total, "{what}: {arrived}");
        used
    }

    /// Starts a run, waits, cancels it, and returns what it says it sent.
    fn start_and_cancel(&mut self, id: &str, pause: u64) -> usize {
        let run = json!({"id": id, "discard_previous": true, "wait_seconds": 0});
        self.client.ok("run_simulation", run);
        thread::sleep(Duration::from_millis(pause));
        self.client.ok("cancel_simulation", json!({"id": id}));
        self.slack += AT_ONCE;
        let state = self.client.ok("get_simulation", json!({"id": id}));
        assert_eq!(state["status"], "cancelled", "{state}");
        number(&state["usage"]["calls"])
    }

    fn behave(&self, change: impl FnOnce(&mut Behaviour)) {
        change(&mut self.endpoint.behaviour.lock().unwrap());
    }
}

fn many_at_once(name: &str) -> Value {
    let extra = json!({"population": {"size": 24}, "concurrency": AT_ONCE});
    with(small(name), extra)
}

/// Finished, failed, cancelled, repeated, changed and deleted runs, and tests of the
/// endpoint, one after the other in one server.
#[tokio::test(flavor = "multi_thread")]
async fn the_server_counts_what_the_endpoint_receives() {
    let mut till = Till::open(9_000, Behaviour::default()).await;
    till.client.ok("test_provider", json!({}));
    assert_eq!(till.check("a test"), 1);
    let done = till.client.ok("simulate", many_at_once("Finished"));
    let mut used = 1 + number(&done["usage"]["calls"]);
    assert_eq!(till.check("a finished run"), used);

    // Cancelled at every stage, and run again without a look in between.
    let draft = id(&till
        .client
        .ok("create_simulation", many_at_once("Cancelled")));
    till.behave(|now| now.delay = 40);
    for pause in [0, 60, 150, 300, 600] {
        used += till.start_and_cancel(&draft, pause);
    }
    assert_eq!(till.check("runs that were cancelled and repeated"), used);

    // A new setup deletes what the last run used, and does not give it back.
    used += till.start_and_cancel(&draft, 200);
    let change = json!({"id": draft, "rounds": 3, "discard_previous": true});
    till.client.ok("update_simulation", change);
    assert_eq!(till.check("a run that was changed"), used);
    // The same for a run that sent something and got no answer yet: there is nothing to agree
    // to, but still something to count.
    used += till.start_and_cancel(&draft, 30);
    let change = json!({"id": draft, "rounds": 4, "discard_previous": true});
    till.client.ok("update_simulation", change);
    assert_eq!(till.check("a run without answers that was changed"), used);

    // A run that is deleted while it is going on is stopped first, so it costs what it sent
    // and not all that was set aside. Waiting for the replies would take longer than HELD_UP.
    till.behave(|now| now.delay = 12_000);
    let run = json!({"id": draft, "wait_seconds": 0});
    till.client.ok("run_simulation", run);
    thread::sleep(Duration::from_millis(600));
    let asked = Instant::now();
    till.client.ok("delete_simulation", json!({"id": draft}));
    assert!(asked.elapsed() < HELD_UP, "it was waited for");
    till.behave(|now| now.delay = 0);
    till.slack += AT_ONCE;
    let after = till.check("a run that was deleted");
    assert!(after > used);

    // Requests that failed and were sent again count one by one.
    till.behave(|now| now.broken = Some(String::new()));
    let result = till.client.call("test_provider", json!({}));
    assert_eq!(result["structuredContent"]["ok"], false);
    assert_eq!(till.check("a test that failed"), after + 1);
    till.behave(|now| {
        now.broken = None;
        now.refuse = Some("No".to_owned());
    });
    let failed = till.client.call("simulate", many_at_once("Refused"));
    let failed = &failed["structuredContent"];
    assert_eq!(failed["status"], "failed", "{failed}");
    till.slack += AT_ONCE;
    let sent = number(&failed["usage"]["calls"]);
    assert!(sent > 0);
    assert_eq!(till.check("a run that failed"), after + 1 + sent);
    till.client.close();
}

/// A run on an endpoint that fails in the poll tries each request four times. It ends at the most
/// its estimate allows, says so, and the server's total holds as well.
#[tokio::test(flavor = "multi_thread")]
async fn retries_cannot_pass_a_limit() {
    let broken = Behaviour {
        broken: Some("in private".to_owned()),
        ..Behaviour::default()
    };
    let mut till = Till::open(40, broken).await;
    let tiny = json!({"population": {"size": 8}, "rounds": 0, "events": [], "outcomes": [],
        "stability_check": false, "proposition": "The price is fine.", "concurrency": 8});
    let draft = till
        .client
        .ok("create_simulation", with(small("Tiny"), tiny));
    let most = number(&draft["estimate"]["max_calls"]);
    assert!(most <= 40, "{draft}");
    let call = till.client.call(
        "run_simulation",
        json!({"id": draft["id"], "wait_seconds": 60}),
    );
    let ended = &call["structuredContent"];
    assert_eq!(ended["status"], "failed", "{ended}");
    let reason = format!("The run reached its limit of {most} requests to the endpoint.");
    assert!(text(&call).contains(&reason), "{}", text(&call));
    assert_eq!(ended["usage"]["calls"], most);
    till.slack += 8;
    assert_eq!(till.check("a run at its limit"), most);
    // What is left is not enough for the same again.
    let again = json!({"id": draft["id"], "discard_previous": true});
    let message = till.client.fail("run_simulation", again);
    assert!(
        message.contains(&format!("{} of the 40 requests", 40 - most)),
        "{message}"
    );
    assert_eq!(till.check("a refused run"), most);
    till.client.close();
}

/// Starting and cancelling in a loop, which once sent requests without end.
#[tokio::test(flavor = "multi_thread")]
async fn a_loop_of_starts_and_cancels_ends_at_the_total() {
    let slow = Behaviour {
        delay: 300,
        ..Behaviour::default()
    };
    let small_one = json!({"population": {"size": 4}, "rounds": 0, "events": [], "outcomes": [],
        "stability_check": false});
    for (total, setup, pause) in [
        (40, with(small("Few"), small_one), 30),
        (600, many_at_once("Many"), 700),
    ] {
        let mut till = Till::open(total, slow.clone()).await;
        let draft = till.client.ok("create_simulation", setup);
        let run = json!({"id": draft["id"], "discard_previous": true, "wait_seconds": 0});
        let mut runs = 0;
        let message = loop {
            let started = till.client.call("run_simulation", run.clone());
            if started["isError"] == true {
                break text(&started);
            }
            runs += 1;
            assert!(runs <= total, "nothing was refused");
            thread::sleep(Duration::from_millis(pause));
            till.client
                .ok("cancel_simulation", json!({"id": draft["id"]}));
            till.slack += AT_ONCE;
        };
        assert!(runs > 2, "{runs}");
        assert!(message.contains("--max-total-calls"), "{message}");
        let used = till.check("the loop");
        assert!(used + number(&draft["estimate"]["max_calls"]) > total);
        till.client.close();
    }
}

/// Whatever another program does to a run, it costs at least what it sent: all that was set
/// aside, because the number is gone or not its own.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_another_program_touched_costs_all_that_was_set_aside() {
    // So slow that the run is still going when the other program gets to it, however busy
    // the computer is: each round takes at least one reply.
    let slow = Behaviour {
        delay: 500,
        ..Behaviour::default()
    };
    for what in ["deleted", "changed", "run again", "interrupted"] {
        let mut till = Till::open(20_000, slow.clone()).await;
        let mut other = Client::start(till.dir.path());
        let long = with(many_at_once(what), json!({"rounds": 20}));
        let draft = till.client.ok("create_simulation", long);
        let most = number(&draft["estimate"]["max_calls"]);
        let id = json!({"id": draft["id"]});
        let run = json!({"id": draft["id"], "wait_seconds": 0});
        till.client.ok("run_simulation", run);
        until("the run sends requests", || till.endpoint.calls() > 5);
        let mut theirs = 0;
        match what {
            "deleted" => {
                other.ok("delete_simulation", id.clone());
            }
            "interrupted" => {
                // As after a long sleep of the computer. Again when the run reported in
                // between.
                let db = rusqlite::Connection::open(till.dir.path().join("current.db")).unwrap();
                db.busy_timeout(Duration::from_secs(10)).unwrap();
                until("the run is interrupted", || {
                    db.execute("UPDATE simulations SET heartbeat_at = 1", [])
                        .unwrap();
                    let look = json!({"id": draft["id"], "wait_seconds": 0});
                    other.ok("get_simulation", look)["error"] == current_core::INTERRUPTED
                });
            }
            _ => {
                other.ok("cancel_simulation", id.clone());
                if what == "changed" {
                    let change = json!({"id": draft["id"], "rounds": 1, "discard_previous": true});
                    other.ok("update_simulation", change);
                } else {
                    // Their run has to end, so it gets its replies at once.
                    till.behave(|now| now.delay = 0);
                    let again = json!({"id": draft["id"], "discard_previous": true});
                    other.ok("run_simulation", again);
                    let mut done = Value::Null;
                    until("their run ends", || {
                        done = other.ok("get_simulation", id.clone());
                        done["finished"] == true
                    });
                    theirs = number(&done["usage"]["calls"]);
                }
            }
        }
        till.behave(|now| now.delay = 60);
        until("the first run has ended", || till.set_aside() == 0);
        // Nothing goes on that nobody counts.
        let mut before = 0;
        until("requests stop", || {
            let now = till.endpoint.calls();
            let same = now == before;
            before = now;
            thread::sleep(Duration::from_millis(700));
            same && till.endpoint.calls() == now
        });
        let arrived = till.endpoint.calls() - theirs;
        assert!(arrived > 5, "{what}: {arrived}");
        assert_eq!(till.used(), most, "{what}");
        assert!(arrived <= most, "{what}: {arrived} of {most}");
        other.close();
        till.client.close();
    }
}

/// A test costs what it sent, and nothing when it was refused.
#[tokio::test(flavor = "multi_thread")]
async fn a_test_costs_what_it_sent() {
    let mut till = Till::open(4, Behaviour::default()).await;
    let long = json!({"model": "m".repeat(201)});
    till.client.fail("test_provider", long);
    till.client
        .fail("test_provider", json!({"provider": "Nobody"}));
    assert_eq!(till.check("refused tests"), 0);
    // Without a model it asks for the list, with the key and without, and no model.
    let db = rusqlite::Connection::open(till.dir.path().join("current.db")).unwrap();
    db.execute("UPDATE providers SET default_model = ''", [])
        .unwrap();
    till.client.ok("test_provider", json!({}));
    assert_eq!(till.check("the two lists"), 2);
    till.client.ok("test_provider", json!({"model": "m"}));
    assert_eq!(till.check("the question"), 3);
    // One is left, which is enough for the address and not for the key.
    let checked = till.client.ok("test_provider", json!({}));
    assert_eq!(
        (&checked["ok"], &checked["key_checked"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(till.check("the last list"), 4);
    let message = till.client.fail("test_provider", json!({}));
    assert!(message.contains("0 of the 4 requests"), "{message}");
    assert_eq!(till.check("nothing"), 4);
    till.client.close();
}

/// Runs give back what they did not send, so waiting comes first when that can be enough.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_only_has_to_wait_is_told_so() {
    let behaviour = Behaviour {
        delay: 100,
        ..Behaviour::default()
    };
    let mut till = Till::open(150, behaviour).await;
    let going = till
        .client
        .ok("simulate", with(small("First"), json!({"wait_seconds": 0})));
    let most = number(&going["estimate"]["max_calls"]);
    let going = id(&going);
    assert!(most < 150 && 150 < 2 * most, "{most}");
    let next = id(&till.client.ok("create_simulation", small("Second")));
    let large = with(small("Large"), json!({"population": {"size": 20}}));
    let large = till.client.ok("create_simulation", large);
    assert!(number(&large["estimate"]["max_calls"]) > 150);

    let left = format!("{} of the 150", 150 - most);
    let named = format!("“First” (`{going}`)");
    let estimate = till.client.call("estimate_simulation", json!({"id": next}));
    let facts = &estimate["structuredContent"];
    assert_eq!(number(&facts["total_set_aside"]), most);
    assert_eq!(number(&facts["total_left"]), 150 - most);
    let refused = till.client.fail("run_simulation", json!({"id": next}));
    for said in [&text(&estimate), &refused] {
        for part in [&left, &format!("{most} "), "set aside", &named] {
            assert!(said.contains(part), "{part} missing in {said}");
        }
        let wait = said.find("Wait with get_simulation").unwrap();
        assert!(wait < said.find("ask the user to raise").unwrap(), "{said}");
        // What was sent does not come back.
        let (_, back) = said.split_once("At most ").unwrap();
        let back: usize = back.split(' ').next().unwrap().parse().unwrap();
        assert!(0 < back && back <= most, "{said}");
        assert!(back < most || said == &text(&estimate), "{said}");
    }
    // Everything given back would not be enough for this one.
    let about = json!({"id": large["id"]});
    let estimate = till.client.call("estimate_simulation", about.clone());
    let refused = till.client.fail("run_simulation", about);
    for said in [&text(&estimate), &refused] {
        assert!(said.contains("Ask the user to raise the limit"), "{said}");
        assert!(!said.contains("Wait with"), "{said}");
    }

    till.behave(|now| now.delay = 0);
    let done = json!({"id": going, "wait_seconds": 60});
    assert_eq!(till.client.ok("get_simulation", done)["finished"], true);
    till.client.ok("run_simulation", json!({"id": next}));
    till.client.close();
}

/// Whether a run fits is about the most it can send, for one run and in total.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_whose_plan_fits_can_still_be_too_large() {
    let endpoint = Endpoint::start(Behaviour::default()).await;
    let dir = TempDir::new().unwrap();
    endpoint.add_to(dir.path());
    let setup = json!({"setup": {"question": "Q?"}});
    let mut client = Client::start(dir.path());
    let estimate = client.ok("estimate_simulation", setup.clone());
    client.close();
    let (planned, most) = (number(&estimate["calls"]), number(&estimate["max_calls"]));
    assert!(planned + 1 < most);
    for option in ["--max-calls-per-run", "--max-total-calls"] {
        for (limit, fits) in [(planned + 1, false), (most - 1, false), (most, true)] {
            let mut client = Client::start_with(dir.path(), &[option, &limit.to_string()]);
            let estimate = client.ok("estimate_simulation", setup.clone());
            assert_eq!(estimate["within_limits"], fits, "{option} {limit}");
            client.close();
        }
    }
}

/// An endpoint that limits requests slows a run down and costs it nobody, although each
/// refused request counts.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_on_an_endpoint_that_limits_requests_ends_well() {
    let limited = Behaviour {
        rate: Some(3),
        ..Behaviour::default()
    };
    let mut till = Till::open(1_000, limited).await;
    let setup = json!({"population": {"size": 24}, "rounds": 3, "concurrency": 32,
        "wait_seconds": 90});
    let call = till.client.call("simulate", with(small("Limited"), setup));
    let done = &call["structuredContent"];
    assert_eq!(done["status"], "completed", "{}", text(&call));
    let refused = *till.endpoint.refused.lock().unwrap();
    assert!(refused > 3, "{refused}");
    let calls = number(&done["usage"]["calls"]);
    assert!(calls <= number(&done["estimate"]["max_calls"]));
    assert_eq!(till.check("a run that was refused often"), calls);
    let people = &done["summary"]["support"]["responses"];
    assert_eq!(people["clear"], 24, "{people}");
    till.client.close();
}

/// A run that is over and could not be saved still has its requests set aside. Whoever is
/// refused because of that hears why the wait can be long.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_is_over_but_not_saved_is_named_as_that() {
    let mut till = Till::open(150, Behaviour::default()).await;
    let db = rusqlite::Connection::open(till.dir.path().join("current.db")).unwrap();
    db.busy_timeout(Duration::from_secs(10)).unwrap();
    db.execute_batch(
        "CREATE TRIGGER no_end BEFORE UPDATE OF status ON simulations
         WHEN NEW.status IN ('completed', 'cancelled', 'failed')
         BEGIN SELECT RAISE(ABORT, 'disk trouble'); END",
    )
    .unwrap();
    let args = with(small("Over"), json!({"wait_seconds": 600}));
    let over = id(&till.client.ok("simulate", args));
    let next = id(&till.client.ok("create_simulation", small("Second")));
    let refused = till.client.fail("run_simulation", json!({"id": next}));
    let named = format!("“Over” (`{over}`, over but not saved yet)");
    assert!(refused.contains(&named), "{refused}");
    db.execute_batch("DROP TRIGGER no_end").unwrap();
    till.client.close();
}
