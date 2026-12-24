//! Whole runs against an endpoint that counts requests, in virtual time.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, OnceLock, atomic::AtomicBool},
};

use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::*;
use crate::{
    engine::{Live, Run, RunGate, estimate},
    model::{Population, SimulationConfig, SimulationStatus},
    providers::{ChatReply, ChatRequest, Gate, KeyCheck, ModelClient, Role},
    statement::Origin,
    storage::{RunStart, Store, TEST_SPACE},
};

/// Lets `most` requests through in any `window` and refuses the others at once.
struct Limited {
    gate: Arc<RunGate>,
    policy: RetryPolicy,
    most: usize,
    window: Duration,
    /// Whether a refusal says how long to wait, in whole seconds.
    tells: bool,
    passed: Mutex<VecDeque<Instant>>,
    refused: Mutex<Vec<Instant>>,
}

impl Limited {
    async fn once(&self, request: &ChatRequest) -> Sent<ChatReply> {
        self.gate
            .admit()
            .map_err(|reason| (ProviderError::NotSent(reason), None))?;
        let now = Instant::now();
        let full_until = {
            let mut passed = self.passed.lock().unwrap();
            while passed.front().is_some_and(|at| *at + self.window <= now) {
                passed.pop_front();
            }
            if passed.len() < self.most {
                passed.push_back(now);
                None
            } else {
                Some(passed.front().map_or(now, |first| *first + self.window))
            }
        };
        if let Some(until) = full_until {
            self.refused.lock().unwrap().push(now);
            tokio::time::sleep(Duration::from_millis(30)).await;
            let wait = Duration::from_secs((until - now).as_secs_f64().ceil() as u64);
            let remote = "Slow down".to_owned();
            return Err((
                ProviderError::RateLimited { remote },
                self.tells.then_some(wait),
            ));
        }
        tokio::time::sleep(Duration::from_millis(900)).await;
        let (_, user) = &request.turns[0];
        Ok(ChatReply {
            text: reply(&request.system, user).to_string(),
            truncated: false,
            prompt_tokens: 1,
            completion_tokens: 1,
        })
    }
}

impl ModelClient for Limited {
    fn chat<'a>(
        &'a self,
        request: &'a ChatRequest,
    ) -> BoxFuture<'a, Result<ChatReply, ProviderError>> {
        assert!(matches!(request.turns[0].0, Role::User));
        Box::pin(async move {
            let sent = self.gate.pace.send(self.policy, || self.once(request));
            sent.await.map_err(|(error, _)| error)
        })
    }

    fn models(&self) -> BoxFuture<'_, Result<Vec<String>, ProviderError>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn check(&self) -> BoxFuture<'_, Result<KeyCheck, ProviderError>> {
        Box::pin(async { Ok(KeyCheck::NoKey) })
    }
}

fn reply(system: &str, user: &str) -> Value {
    let posts = |key: char| {
        (user.lines())
            .filter_map(|line| line.strip_prefix(key)?.split([':', ' ']).next())
            .filter(|number| number.parse::<u32>().is_ok())
            .count()
    };
    if system.contains("briefing notes") {
        json!({"brief": "Prices rise.", "proposition": "Prices should rise."})
    } else if user.contains("First name starts with") {
        let people = user
            .lines()
            .filter(|l| l.contains("First name starts with"));
        let people: Vec<Value> = (1..=people.count())
            .map(|n| json!({"n": n, "name": format!("Ann {n}"), "age": 40, "bio": "Reads."}))
            .collect();
        json!({ "people": people })
    } else if user.contains("Do the one thing") {
        json!({"action": "post", "target": "", "text": "It is too much.", "stance": "oppose",
               "reason": "Price.", "sentiment": "negative", "emotion": "worried"})
    } else if user.contains("in private") {
        json!({"opinion": "Too much.", "stance": "oppose", "sentiment": "negative",
               "emotion": "worried", "confidence": "high"})
    } else if user.contains("main topics") {
        json!({"themes": [{"title": "Price", "summary": "It is high."}]})
    } else if user.contains("For every post") {
        (1..=posts('p'))
            .map(|n| (format!("p{n}"), json!(1)))
            .collect()
    } else {
        json!({"headline": "They were against it", "summary": "It cost too much.",
               "findings": [{"title": "The price was too high", "detail": "", "evidence": []}]})
    }
}

struct Outcome {
    status: SimulationStatus,
    error: Option<String>,
    /// People with a clear stance in the first poll and in the last.
    clear: [u32; 2],
    issues: usize,
    requests: u32,
    refused: usize,
    most: u32,
    took: Duration,
}

/// 50 people and 6 rounds, with the usual delays.
async fn run(concurrency: u32, limit: (usize, Duration), tells: bool) -> Outcome {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(dir.path()).unwrap());
    store.insert_space(&TEST_SPACE).unwrap();
    let config = SimulationConfig {
        question: "Should prices rise?".to_owned(),
        population: Population {
            size: 50,
            segments: Vec::new(),
        },
        outcomes: Vec::new(),
        rounds: 6,
        concurrency,
        ..SimulationConfig::default()
    };
    let origin = Origin::default();
    store
        .insert_simulation("a", "s", "One", &config, &origin)
        .unwrap();
    let planned = estimate(&config, Vec::new());
    store
        .start_run(&RunStart {
            id: "a",
            token: "t",
            config: &store.simulation("a").unwrap().config,
            seed: 1,
            revision: None,
            calls: (planned.calls, planned.max_calls),
            max_calls: Some(planned.max_calls),
            provider_name: "P",
            model: "m",
        })
        .unwrap();
    let stop = CancellationToken::new();
    let gate = Arc::new(RunGate {
        store: Arc::clone(&store),
        id: "a".to_owned(),
        token: "t".to_owned(),
        limit: Some(planned.max_calls),
        stop: stop.clone(),
        failure: OnceLock::new(),
        lost: AtomicBool::new(false),
        pace: Pace::default(),
    });
    let client = Arc::new(Limited {
        gate: Arc::clone(&gate),
        policy: RetryPolicy::default(),
        most: limit.0,
        window: limit.1,
        tells,
        passed: Mutex::default(),
        refused: Mutex::default(),
    });
    let started = Instant::now();
    let run = Arc::new(Run {
        store: Arc::clone(&store),
        client: Arc::clone(&client) as Arc<dyn ModelClient>,
        id: "a".to_owned(),
        token: "t".to_owned(),
        live: Mutex::new(Live::new(&config)),
        config,
        model: "m".to_owned(),
        seed: 1,
        stop,
        gate,
        proof: Box::new(|_| ()),
    });
    run.execute().await;
    let took = started.elapsed();
    let simulation = store.simulation("a").unwrap();
    let data = store.run_data("a").unwrap();
    let results = crate::metrics::compute("a", simulation.status, &data);
    let clear = results.map_or([0, 0], |r| {
        [&r.support.baseline, &r.support.latest].map(|bands| bands.support.total)
    });
    let refused = client.refused.lock().unwrap().len();
    Outcome {
        status: simulation.status,
        error: simulation.error,
        clear,
        issues: data.issues.len(),
        requests: simulation.usage.calls,
        refused,
        most: planned.max_calls,
        took,
    }
}

const SECOND: Duration = Duration::from_secs(1);

#[tokio::test(start_paused = true)]
async fn a_run_keeps_to_the_rate_of_the_endpoint_and_loses_nobody() {
    for concurrency in [4, 32] {
        for (most, window) in [(10, SECOND), (120, 60 * SECOND)] {
            for tells in [true, false] {
                let case = format!("{concurrency} at once, {most} in {window:?}, {tells}");
                let end = run(concurrency, (most, window), tells).await;
                eprintln!(
                    "{case}: {} requests of {}, {} refused, {:?}",
                    end.requests, end.most, end.refused, end.took
                );
                assert_eq!(
                    (end.status, end.error),
                    (SimulationStatus::Completed, None),
                    "{case}"
                );
                assert_eq!((end.clear, end.issues), ([50, 50], 0), "{case}");
                assert!(end.requests <= end.most, "{case}: {}", end.requests);
                // The endpoint alone needs this long for what got through.
                let passed = end.requests - end.refused as u32;
                let least = window * passed / most as u32;
                assert!(end.took < 3 * least + 60 * SECOND, "{case}: {:?}", end.took);
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn an_endpoint_without_a_limit_is_not_held_back() {
    let end = run(32, (usize::MAX, SECOND), false).await;
    assert_eq!((end.status, end.refused), (SimulationStatus::Completed, 0));
    // Steps wait for each other, but no request waits for its turn.
    assert!(end.took < 30 * SECOND, "{:?}", end.took);
}

#[tokio::test(start_paused = true)]
async fn an_endpoint_that_refuses_everything_ends_the_run() {
    let end = run(32, (0, SECOND), false).await;
    assert_eq!(end.status, SimulationStatus::Failed);
    let error = end.error.unwrap();
    assert!(error.contains("limiting requests"), "{error}");
    assert!(end.requests < 60, "{}", end.requests);
    assert!(end.took < 600 * SECOND, "{:?}", end.took);
}

fn refusal(asked: Option<Duration>) -> (ProviderError, Option<Duration>) {
    let remote = String::new();
    (ProviderError::RateLimited { remote }, asked)
}

/// Sends `calls` at once to an endpoint that refuses everything before `from`, and returns
/// when each request left.
async fn departures(calls: usize, from: Duration, asked: Option<Duration>) -> Vec<Duration> {
    let pace = Pace::default();
    let left = Mutex::new(Vec::new());
    let start = Instant::now();
    let policy = RetryPolicy::default();
    let send = || {
        pace.send(policy, || async {
            left.lock().unwrap().push(start.elapsed());
            tokio::time::sleep(Duration::from_millis(10)).await;
            if start.elapsed() < from {
                Err(refusal(asked))
            } else {
                Ok(())
            }
        })
    };
    for result in futures_util::future::join_all((0..calls).map(|_| send())).await {
        result.unwrap();
    }
    left.into_inner().unwrap()
}

#[tokio::test(start_paused = true)]
async fn everybody_waits_as_long_as_the_endpoint_asks_and_one_goes_first() {
    let asked = 7 * SECOND;
    let left = departures(20, asked, Some(asked)).await;
    assert_eq!(left.len(), 40);
    assert!(left[..20].iter().all(|at| at.is_zero()), "{left:?}");
    // The first refusal came after 10 ms, and the test takes 10 ms as well.
    assert!(left[20] >= asked && left[20] < asked + SECOND, "{left:?}");
    assert!(left[21] >= left[20] + Duration::from_millis(10), "{left:?}");
}

#[tokio::test(start_paused = true)]
async fn without_a_hint_the_pauses_grow() {
    let left = departures(20, 10 * SECOND, None).await;
    let tests: Vec<f64> = left[19..]
        .windows(2)
        .map(|w| (w[1] - w[0]).as_secs_f64())
        .collect();
    // 0.6, 1.2, 2.4 and 4.8 seconds, each at least half of that.
    for (wait, full) in tests.iter().zip([0.6, 1.2, 2.4, 4.8]) {
        assert!((full * 0.5..full + 0.1).contains(wait), "{tests:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn other_errors_come_back_at_once() {
    let pace = Pace::default();
    let sent = Mutex::new(0);
    let result: Sent<()> = pace
        .send(RetryPolicy::default(), || async {
            *sent.lock().unwrap() += 1;
            Err((ProviderError::Timeout { secs: 1 }, None))
        })
        .await;
    assert!(matches!(result, Err((ProviderError::Timeout { .. }, None))));
    assert_eq!(*sent.lock().unwrap(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_test_that_never_answers_does_not_hold_the_others_for_long() {
    let pace = Pace::default();
    let first = Mutex::new(true);
    let once = || async {
        if std::mem::take(&mut *first.lock().unwrap()) {
            return Err(refusal(None));
        }
        Ok(())
    };
    // Refused once, then dropped while it is the one that goes first.
    let policy = RetryPolicy::default();
    let dropped = pace.send(policy, || async {
        once().await?;
        std::future::pending::<Sent<()>>().await
    });
    assert!(tokio::time::timeout(2 * SECOND, dropped).await.is_err());
    let start = Instant::now();
    pace.send(policy, once).await.unwrap();
    assert!(start.elapsed() < SECOND, "{:?}", start.elapsed());
}
