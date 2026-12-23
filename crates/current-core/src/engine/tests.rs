//! What only a client of our own can do to a run.

use std::sync::OnceLock;

use futures_util::future::BoxFuture;

use super::*;
use crate::{
    providers::{ChatReply, ChatRequest, KeyCheck, ProviderError},
    statement::Origin,
    storage::RunStart,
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

fn run(store: &Arc<Store>, client: impl ModelClient + 'static) -> Arc<Run> {
    let config = SimulationConfig::default();
    store.insert_space("s", "Space", "").unwrap();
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
    let gate = RunGate {
        store: Arc::clone(store),
        id: "a".to_owned(),
        token: "t".to_owned(),
        limit: None,
        stop: stop.clone(),
        failure: OnceLock::new(),
        pace: Pace::default(),
    };
    Arc::new(Run {
        store: Arc::clone(store),
        client: Arc::new(client),
        id: "a".to_owned(),
        token: "t".to_owned(),
        live: Mutex::new(Live::new(&config)),
        config,
        model: "m".to_owned(),
        seed: 1,
        stop,
        gate: Arc::new(gate),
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
    run(&store, Broken(cause)).execute().await;
    let ended = store.simulation("a").unwrap();
    assert_eq!(ended.status, SimulationStatus::Failed);
    assert_eq!(
        ended.error.as_deref(),
        Some("Something went wrong inside Current. Run the simulation again.")
    );
    let record = std::fs::read_to_string(dir.path().join(crate::trace::FILE)).unwrap();
    let line =
        "a run, in the phase Preparing: It broke off. (byte 1 is no boundary with [hidden] in)";
    assert!(record.contains(line), "{record}");
    assert!(!record.contains("a1B2") && !record.contains("dear"));
}
