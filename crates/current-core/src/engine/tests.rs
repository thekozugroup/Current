//! What only a client of our own can do to a run.

use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};

use futures_util::future::BoxFuture;

use serde_json::json;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};

use super::*;
use crate::{
    model::ProviderKind,
    providers::{
        self, ChatReply, ChatRequest, Endpoint, Gate, KeyCheck, ProviderError, RetryPolicy,
    },
    statement::Origin,
    storage::{RunStart, TEST_SPACE},
};

/// Breaks off with this message instead of asking anyone.
struct Broken(String);

impl ModelClient for Broken {
    fn chat<'a>(&'a self, _: &'a ChatRequest) -> BoxFuture<'a, Result<ChatReply, ProviderError>> {
        Box::pin(async { std::panic::panic_any(self.0.clone()) })
    }

    fn models(&self) -> BoxFuture<'_, Result<Vec<String>, ProviderError>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn check(&self) -> BoxFuture<'_, Result<KeyCheck, ProviderError>> {
        Box::pin(async { Ok(KeyCheck::NoKey) })
    }
}

/// A run that has just started, with the client that `connect` makes for its gate.
fn run(store: &Arc<Store>, connect: impl FnOnce(Arc<RunGate>) -> Arc<dyn ModelClient>) -> Arc<Run> {
    let config = SimulationConfig::default();
    store.insert_space(&TEST_SPACE).unwrap();
    store
        .insert_simulation("a", "s", "One", &config, &Origin::default())
        .unwrap();
    store
        .start_run(&RunStart {
            id: "a",
            token: "t",
            config: &store.simulation("a").unwrap().config,
            seed: 1,
            revision: None,
            calls: (1, 3),
            max_calls: None,
            provider_name: "P",
            model: "m",
        })
        .unwrap();
    let stop = CancellationToken::new();
    let gate = Arc::new(RunGate {
        store: Arc::clone(store),
        id: "a".to_owned(),
        token: "t".to_owned(),
        limit: None,
        stop: stop.clone(),
        failure: OnceLock::new(),
        lost: AtomicBool::new(false),
        pace: Pace::default(),
    });
    Arc::new(Run {
        store: Arc::clone(store),
        client: connect(Arc::clone(&gate)),
        id: "a".to_owned(),
        token: "t".to_owned(),
        live: Mutex::new(Live::new(&config)),
        config,
        model: "m".to_owned(),
        seed: 1,
        stop,
        gate,
        proof: Box::new(|_| ()),
    })
}

/// The run ends as failed, and the record says where and why it broke off, but not what a
/// person said or a key.
#[tokio::test(flavor = "multi_thread")]
async fn why_a_run_broke_off_is_on_record() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(dir.path()).unwrap());
    // Built here, so that no scanner takes this file for a leak.
    let key = format!("sk-{}", "a1B2c3D4e5F6".repeat(4));
    let cause = format!("byte 1 is no boundary with {key} in `The café is too dear`");
    run(&store, |_| Arc::new(Broken(cause))).execute().await;
    let ended = store.simulation("a").unwrap();
    assert_eq!(ended.status, SimulationStatus::Failed);
    assert_eq!(
        ended.error.as_deref(),
        Some("Something went wrong inside Current. Run the simulation again.")
    );
    assert_eq!(ended.error_reason, Some(ErrorReason::Internal));
    let record = std::fs::read_to_string(dir.path().join(crate::trace::FILE)).unwrap();
    let line =
        "a run, in the phase Preparing: It broke off. (byte 1 is no boundary with [hidden] in)";
    assert!(record.contains(line), "{record}");
    assert!(!record.contains("a1B2") && !record.contains("dear"));
}

/// All calls of a run share one task. While another program holds the database, one of them
/// waits to be counted, and the reply to another arrives.
#[tokio::test(flavor = "multi_thread")]
async fn replies_are_taken_while_a_request_waits_to_be_counted() {
    let server = MockServer::start().await;
    let reply = json!({"choices": [{"message": {"content": "{}"}, "finish_reason": "stop"}]});
    Mock::given(any())
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(reply)
                .set_delay(Duration::from_millis(600)),
        )
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(dir.path()).unwrap());
    let run = run(&store, |gate| {
        providers::connect(Endpoint {
            kind: ProviderKind::Openai,
            base_url: format!("{}/v1", server.uri()),
            api_key: None,
            headers: std::collections::BTreeMap::new(),
            timeout: Duration::from_secs(20),
            retry: RetryPolicy::default(),
            gate: Some(gate as Arc<dyn Gate>),
        })
        .unwrap()
    });
    let calls = tokio::spawn({
        let run = Arc::clone(&run);
        async move {
            run.each(vec![0, 300], |later| {
                let run = Arc::clone(&run);
                async move {
                    tokio::time::sleep(Duration::from_millis(later)).await;
                    let prompt = ("s".to_owned(), "u".to_owned());
                    let read = |_: &serde_json::Value| Ok(());
                    run.call(prompt, STEADY, 100, read).await.is_ok()
                }
            })
            .await
        }
    });
    let sent = async || server.received_requests().await.unwrap().len();
    while sent().await == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let other = rusqlite::Connection::open(dir.path().join("current.db")).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert_eq!(run.live().done, 1, "the reply waited for the database");
    // What is not counted is not sent.
    assert_eq!(sent().await, 1);
    other.execute_batch("ROLLBACK").unwrap();
    assert_eq!(calls.await.unwrap(), [true, true]);
    assert_eq!(store.simulation("a").unwrap().usage.calls, 2);
}

/// Whether the simulation shows as over but not saved belongs to one run. It is gone with that
/// run, also when another process ended it, and what is left of the run says nothing about
/// the next one.
#[tokio::test(flavor = "multi_thread")]
async fn a_lost_run_leaves_no_mark_on_the_next_one() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(dir.path()).unwrap());
    let lost = run(&store, |_| Arc::new(Broken("lost".to_owned())));
    let shown = || store.simulation("a").unwrap().end_unsaved;
    lost.mark_unsaved(&ApiError::busy());
    assert!(shown());
    rusqlite::Connection::open(dir.path().join("current.db"))
        .unwrap()
        .execute("UPDATE simulations SET status = 'failed'", [])
        .unwrap();
    lost.gate.lost.store(true, Ordering::SeqCst);
    Arc::clone(&lost).execute().await;
    store
        .start_run(&RunStart {
            id: "a",
            token: "next",
            config: &store.simulation("a").unwrap().config,
            seed: 1,
            revision: None,
            calls: (1, 3),
            max_calls: None,
            provider_name: "P",
            model: "m",
        })
        .unwrap();
    assert!(!shown(), "the mark outlived its run");
    lost.mark_unsaved(&ApiError::busy());
    assert!(!shown(), "marked by a run that is over");
}

/// A run that another process took for interrupted while it still went on stays interrupted. Its
/// next request is what tells it, and that is no stop by a person.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_was_cut_off_does_not_pass_for_a_stopped_one() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(dir.path()).unwrap());
    let run = run(&store, |_| Arc::new(Broken("cut off".to_owned())));
    rusqlite::Connection::open(dir.path().join("current.db"))
        .unwrap()
        .execute(
            "UPDATE simulations SET status = 'failed', error_reason = 'interrupted'",
            [],
        )
        .unwrap();
    run.gate.admit().unwrap_err();
    assert!(run.stop.is_cancelled());
    run.execute().await;
    let ended = store.simulation("a").unwrap();
    assert_eq!(ended.status, SimulationStatus::Failed);
    assert_eq!(ended.error_reason, Some(ErrorReason::Interrupted));
}
