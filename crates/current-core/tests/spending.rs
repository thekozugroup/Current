//! Every request that reaches an endpoint is counted, and no run sends more than it may.
//! The pretend endpoint's own count is the measure in all of these.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use common::{Fault, Lab, options, send};
use current_core::{
    Core, CoreOptions, ProviderDraft, ProviderKind, ProviderProbe, SimulationStatus,
    SimulationSummary,
    providers::{Gate, RetryPolicy},
};
use serde_json::{Value, json};

async fn received(lab: &Lab) -> u64 {
    lab.server.received_requests().await.unwrap().len() as u64
}

async fn counted(lab: &Lab, id: &str) -> u64 {
    let state = lab.call("simulations/progress", json!({"id": id})).await;
    state["usage"]["calls"].as_u64().unwrap()
}

/// Makes the run that is going on look as if it had sent so many requests more.
fn pretend_sent(lab: &Lab, more: u64) {
    let db = rusqlite::Connection::open(lab.dir.path().join("current.db")).unwrap();
    db.busy_timeout(Duration::from_secs(10)).unwrap();
    db.execute(
        "UPDATE simulations SET usage = json_set(usage, '$.calls', json_extract(usage, '$.calls') + ?1)",
        [i64::try_from(more).unwrap()],
    )
    .unwrap();
}

/// An endpoint on which every second request fails and no answer is ever clear, so that a
/// run wants far more requests than its estimate allows for.
async fn worst() -> Lab {
    let number = AtomicUsize::new(0);
    Lab::scripted(move |_, mut reply| {
        if number.fetch_add(1, Ordering::SeqCst) % 2 == 1 {
            return json!({"status": 500});
        }
        for key in ["emotion", "q1", "confidence"] {
            if reply.get(key).is_some() {
                reply[key] = json!("who knows");
            }
        }
        reply
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_never_sends_more_requests_than_it_may() {
    for concurrency in [1_u64, 6, 32] {
        let lab = worst().await;
        let mut config = lab.config();
        config["concurrency"] = json!(concurrency);
        let id = lab.create(config).await;
        let estimate = lab.call("simulations/estimate", json!({"id": id})).await;
        let most = estimate["maxCalls"].as_u64().unwrap();
        lab.call("simulations/run", json!({"id": id, "maxCalls": most}))
            .await;
        let state = lab.wait(&id).await;
        assert_eq!(state["status"], "failed", "{state}");
        let error = state["error"].as_str().unwrap();
        // What happened and what to do. How requests are counted is for the guide.
        let reason = format!(
            "The run reached its limit of {most} requests to the endpoint. Check the endpoint, then run the simulation again."
        );
        assert_eq!(error, reason);
        assert_eq!(state["usage"]["calls"], most, "{state}");
        tokio::time::sleep(Duration::from_millis(100)).await;
        // Those on their way at the limit may have been cut off before they arrived.
        let arrived = received(&lab).await;
        let least = most - (concurrency - 1);
        assert!((least..=most).contains(&arrived), "{arrived} of {most}");
        // What it has is kept, as after any other failure.
        let results = lab.call("simulations/results", json!({"id": id})).await;
        let clear = &results["support"]["baselineResponses"]["clear"];
        assert!(clear.as_u64() >= Some(6), "{clear}");

        // Without a limit the same run is free to go on.
        let free = lab.create(lab.config()).await;
        let state = lab.finish(&free).await;
        assert_eq!(state["status"], "completed", "{state}");
        let used = state["usage"]["calls"].as_u64().unwrap();
        assert!(used > most, "{used} of {most}");
        assert_eq!(received(&lab).await, arrived + used);
    }
}

/// The last thing a run asks for is the report. Held back there, it has failed too,
/// although an endpoint that breaks down there only costs the report.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_held_back_at_its_very_last_request_has_failed() {
    let probe = Lab::new("openai", Fault::None, 0).await;
    let (_, state, _) = probe.run(probe.config()).await;
    let needed = state["usage"]["calls"].as_u64().unwrap();
    let lab = Lab::scripted(|ask, reply| {
        if ask.system.contains("research reports") {
            return json!("Not now.");
        }
        reply
    })
    .await;
    let id = lab.create(lab.config()).await;
    let estimate = lab.call("simulations/estimate", json!({"id": id})).await;
    let most = estimate["maxCalls"].as_u64().unwrap();
    lab.call("simulations/run", json!({"id": id, "maxCalls": most}))
        .await;
    // As if so many requests had been repeated that the first one for the report is the last.
    pretend_sent(&lab, most - needed);
    let state = lab.wait(&id).await;
    assert_eq!(state["status"], "failed", "{state}");
    assert_eq!(state["usage"]["calls"], most);
    assert_eq!(received(&lab).await, needed);
}

/// It ends where it is, instead of going through the rest with people who say nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_at_its_limit_takes_no_further_step() {
    let lab = Lab::new("openai", Fault::None, 20).await;
    let id = lab.create(lab.config()).await;
    let estimate = lab.call("simulations/estimate", json!({"id": id})).await;
    let most = estimate["maxCalls"].as_u64().unwrap();
    lab.call("simulations/run", json!({"id": id, "maxCalls": most}))
        .await;
    // Enough for the preparation, the people and half of the first answers.
    pretend_sent(&lab, most - 10);
    let state = lab.wait(&id).await;
    assert_eq!(state["status"], "failed", "{state}");
    assert_eq!(state["progress"]["phase"], "baseline", "{state}");
}

/// However a run ends, its number holds every request that arrived, and at most those that
/// were cut off on their way on top.
#[tokio::test(flavor = "multi_thread")]
async fn no_request_is_lost_when_a_run_ends_early() {
    let lab = Lab::new("openai", Fault::None, 60).await;
    // Far longer than any pause below, also when this test has to wait for its turn.
    let mut config = lab.config();
    config["rounds"] = json!(20);
    let other = Core::open(lab.dir.path(), options()).unwrap();
    let db = rusqlite::Connection::open(lab.dir.path().join("current.db")).unwrap();
    db.busy_timeout(Duration::from_secs(10)).unwrap();
    for ending in ["cancel", "cancel elsewhere", "interrupted"] {
        for pause in [0, 20, 90, 200] {
            let before = received(&lab).await;
            let id = lab.create(config.clone()).await;
            lab.call("simulations/run", json!({"id": id})).await;
            tokio::time::sleep(Duration::from_millis(pause)).await;
            let status = match ending {
                "cancel" => {
                    lab.call("simulations/cancel", json!({"id": id})).await;
                    "cancelled"
                }
                "cancel elsewhere" => {
                    let id = json!({"id": id});
                    send(&other, "simulations/cancel", id).await.unwrap();
                    "cancelled"
                }
                _ => {
                    // As after a long sleep: another process takes the run for dead. A
                    // heartbeat in between brings it back, so this may take a few tries.
                    loop {
                        db.execute(
                            "UPDATE simulations SET heartbeat_at = 1 WHERE id = ?1 AND status = 'running'",
                            [&id],
                        )
                        .unwrap();
                        let found = other.simulations(None).unwrap();
                        let ended = |one: &SimulationSummary| {
                            one.id == id && one.status != SimulationStatus::Running
                        };
                        if found.iter().any(ended) {
                            break;
                        }
                    }
                    "failed"
                }
            };
            let state = lab.wait(&id).await;
            assert_eq!(state["status"], status, "{ending}: {state}");
            // Until nothing arrives any more, long enough for a request that should not have
            // been sent. A busy machine can take a while to deliver those on their way.
            let mut arrived = 0;
            loop {
                tokio::time::sleep(Duration::from_millis(300)).await;
                let now = received(&lab).await - before;
                if now == std::mem::replace(&mut arrived, now) {
                    break;
                }
            }
            let count = counted(&lab, &id).await;
            assert!(
                arrived <= count && count <= arrived + 6,
                "{ending} after {pause} ms: {arrived} arrived, {count} counted"
            );
        }
    }
}

/// A process can be killed at any moment, so what the database says has to be enough at
/// every moment.
#[tokio::test(flavor = "multi_thread")]
async fn the_stored_count_is_never_behind() {
    let lab = Lab::new("openai", Fault::Busy, 5).await;
    let id = lab.create(lab.config()).await;
    lab.call("simulations/run", json!({"id": id})).await;
    let mut looks = 0;
    loop {
        let arrived = received(&lab).await;
        let state = lab.call("simulations/progress", json!({"id": id})).await;
        let count = state["usage"]["calls"].as_u64().unwrap();
        assert!(arrived <= count, "{arrived} arrived, {count} stored");
        looks += 1;
        if state["status"] != "running" {
            break;
        }
    }
    assert!(looks > 20, "{looks}");
    assert_eq!(received(&lab).await, counted(&lab, &id).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn failed_and_repeated_requests_count() {
    let lab = Lab::new("openai", Fault::Down, 0).await;
    let (_, state, _) = lab.run(lab.config()).await;
    assert_eq!(state["status"], "failed", "{state}");
    assert_eq!(state["usage"]["calls"], received(&lab).await);
    // Every step was tried four times.
    let steps = state["usage"]["steps"].as_u64().unwrap();
    assert!(received(&lab).await >= steps * 4, "{state}");

    for fault in [Fault::NoJsonMode, Fault::NoSampling, Fault::Messy] {
        for kind in ["openai", "anthropic"] {
            let lab = Lab::new(kind, fault, 0).await;
            let (_, state, _) = lab.run(lab.config()).await;
            assert_eq!(state["status"], "completed", "{fault:?}: {state}");
            assert_eq!(state["usage"]["calls"], received(&lab).await, "{fault:?}");
        }
    }
}

/// One request that keeps failing is sent four times, as the guide says.
#[tokio::test(flavor = "multi_thread")]
async fn a_failing_request_is_sent_four_times() {
    let lab = Lab::new("openai", Fault::Down, 0).await;
    let body = json!({"providerId": lab.provider, "question": "Why?"});
    lab.fail("population/suggest", body).await;
    assert_eq!(received(&lab).await, 4);
}

/// The first reply was paid for, even when the run stops during the second question.
#[tokio::test(flavor = "multi_thread")]
async fn a_first_reply_keeps_its_tokens_when_the_run_stops_during_the_second() {
    let core = Arc::new(Mutex::new(None::<(Arc<Core>, String)>));
    let stop = Arc::clone(&core);
    let lab = Lab::scripted(move |ask, reply| {
        if ask.again {
            let (core, id) = stop.lock().unwrap().clone().unwrap();
            core.cancel_simulation(&id).unwrap();
        }
        if ask.system.contains("briefing notes") {
            return json!("No JSON at all.");
        }
        reply
    })
    .await;
    let id = lab.create(lab.config()).await;
    *core.lock().unwrap() = Some((Arc::clone(&lab.core), id.clone()));
    let state = lab.finish(&id).await;
    assert_eq!(state["status"], "cancelled", "{state}");
    assert_eq!(state["usage"]["calls"], 2);
    // The second reply counts as well when it arrived in the moment of the stop.
    let tokens = state["usage"]["promptTokens"].as_u64().unwrap();
    assert!([100, 200].contains(&tokens), "{state}");
}

#[derive(Debug, Default)]
struct Purse {
    left: AtomicU32,
    sent: AtomicU32,
}

impl Gate for Purse {
    fn admit(&self) -> Result<(), String> {
        let take = |left: u32| left.checked_sub(1);
        self.left
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, take)
            .map_err(|_| "Nothing is left.".to_owned())?;
        self.sent.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_test_of_an_endpoint_asks_before_each_of_its_requests() {
    // Two requests: one that is refused, and one without the parameter that was refused.
    for left in 0..4 {
        let lab = Lab::new("openai", Fault::NoSampling, 0).await;
        let purse = Arc::new(Purse {
            left: left.into(),
            ..Purse::default()
        });
        let probe = ProviderProbe {
            draft: Some(ProviderDraft {
                kind: Some(ProviderKind::Openai),
                base_url: Some(format!("{}/v1", lab.server.uri())),
                api_key: Some(common::KEY.to_owned()),
                ..ProviderDraft::default()
            }),
            model: Some("model-a".to_owned()),
            ..ProviderProbe::default()
        };
        let gate = Arc::clone(&purse) as Arc<dyn Gate>;
        let result = lab.core.test_provider_through(probe, Some(gate)).await;
        let result = result.unwrap();
        assert_eq!(result.ok, left >= 2, "{result:?}");
        if left < 2 {
            assert_eq!(result.error.as_deref(), Some("Nothing is left."));
        }
        let sent = purse.sent.load(Ordering::SeqCst);
        assert_eq!(sent, left.min(2));
        assert_eq!(received(&lab).await, u64::from(sent));
    }
}

/// What cannot be counted is not sent.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_sent_that_cannot_be_counted() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let db = rusqlite::Connection::open(lab.dir.path().join("current.db")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER full BEFORE UPDATE OF usage ON simulations
         WHEN json_extract(new.usage, '$.calls') = 5
         BEGIN SELECT raise(ABORT, 'full'); END",
    )
    .unwrap();
    let (_, state, _): (_, Value, _) = lab.run(lab.config()).await;
    assert_eq!(state["status"], "failed", "{state}");
    assert_eq!(state["usage"]["calls"], 4);
    assert!((1..=4).contains(&received(&lab).await));
}

/// Over real connections, with delays a tenth of the usual ones. An endpoint that lets 10
/// requests through in 300 ms gets a run with 32 at once, within the estimate.
#[tokio::test(flavor = "multi_thread")]
async fn a_rate_limit_slows_the_whole_run_and_costs_no_answers() {
    let passed: Mutex<VecDeque<Instant>> = Mutex::default();
    let lab = Lab::scripted(move |_, reply| {
        let now = Instant::now();
        let mut passed = passed.lock().unwrap();
        while (passed.front()).is_some_and(|at| at.elapsed() >= Duration::from_millis(300)) {
            passed.pop_front();
        }
        if passed.len() >= 10 {
            return json!({"status": 429});
        }
        passed.push_back(now);
        reply
    })
    .await;
    let retry = RetryPolicy {
        base_delay: Duration::from_millis(60),
        max_delay: Duration::from_millis(4500),
        ..RetryPolicy::default()
    };
    let core = Core::open(lab.dir.path(), CoreOptions { retry }).unwrap();
    let mut config = lab.config();
    config["population"]["size"] = json!(50);
    config["rounds"] = json!(6);
    config["concurrency"] = json!(32);
    let id = lab.create(config).await;
    let estimate = lab.call("simulations/estimate", json!({"id": id})).await;
    let most = &estimate["maxCalls"];
    let request = json!({"id": id, "maxCalls": most});
    send(&core, "simulations/run", request).await.unwrap();
    let state = lab.wait(&id).await;
    assert_eq!(state["status"], "completed", "{state}");
    assert!(state["usage"]["calls"].as_u64() <= most.as_u64(), "{state}");
    let results = lab.call("simulations/results", json!({"id": id})).await;
    let support = &results["support"];
    for poll in ["baselineResponses", "responses"] {
        assert_eq!(support[poll]["clear"], 50, "{support}");
    }
    assert_eq!(results["reliability"]["issues"], json!([]));
}

/// The header is obeyed and not only read, by the calls of a run and by single ones. With
/// the delays used here a call that ignores it is back after 5 ms.
#[tokio::test(flavor = "multi_thread")]
async fn nobody_comes_back_before_the_endpoint_asked_them_to() {
    let arrivals: Arc<Mutex<Vec<Instant>>> = Arc::default();
    let seen = Arc::clone(&arrivals);
    let lab = Lab::scripted(move |_, reply| {
        let mut seen = seen.lock().unwrap();
        seen.push(Instant::now());
        if seen.len() == 1 {
            return json!({"status": 429, "retryAfter": "1"});
        }
        reply
    })
    .await;
    let retry = RetryPolicy {
        max_delay: Duration::from_secs(5),
        ..options().retry
    };
    let core = Core::open(lab.dir.path(), CoreOptions { retry }).unwrap();
    let id = lab.create(lab.config()).await;
    let run = ("simulations/run", json!({"id": id}));
    let single = (
        "population/suggest",
        json!({"question": "Who comes here?", "providerId": lab.provider}),
    );
    for (route, body) in [run, single] {
        arrivals.lock().unwrap().clear();
        send(&core, route, body).await.unwrap();
        lab.wait(&id).await;
        let arrivals = arrivals.lock().unwrap();
        let waited = arrivals[1] - arrivals[0];
        assert!(waited >= Duration::from_secs(1), "{route}: {waited:?}");
    }
}
