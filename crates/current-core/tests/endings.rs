//! What a run stores while another program holds the database, and how its end is kept.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{sync::Arc, time::Duration};

use common::{Fault, Lab, options, send};
use current_core::Core;
use rusqlite::Connection;
use serde_json::{Value, json};

fn database(lab: &Lab) -> Connection {
    let db = Connection::open(lab.dir.path().join("current.db")).unwrap();
    db.busy_timeout(Duration::from_secs(20)).unwrap();
    db
}

/// Holds the only write lock for longer than one write waits for it.
fn hold(lab: &Lab) -> std::thread::JoinHandle<()> {
    let db = database(lab);
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(11_500));
        db.execute_batch("ROLLBACK").unwrap();
    })
}

/// Waits until the endpoint has been asked for something with this text in it.
async fn asked_for(lab: &Lab, text: &str) {
    for _ in 0..2_000 {
        let seen = lab.model.seen.lock().unwrap().clone();
        if seen.iter().any(|body| body.to_string().contains(text)) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("nobody asked for {text}");
}

/// The lock is taken while the last answers of a step, and while the report, are on their
/// way, so the write that follows runs into it.
#[tokio::test(flavor = "multi_thread")]
async fn a_busy_database_costs_a_run_neither_a_step_nor_its_end() {
    for moment in ["in private", "research reports"] {
        let lab = Lab::new("openai", Fault::None, 300).await;
        let mut config = lab.config();
        config["concurrency"] = json!(12);
        config["rounds"] = json!(0);
        config["events"] = json!([]);
        let id = lab.create(config).await;
        lab.call("simulations/run", json!({"id": id})).await;
        asked_for(&lab, moment).await;
        let held = hold(&lab);
        let state = lab.wait(&id).await;
        assert_eq!(state["status"], "completed", "{moment}: {state}");
        let results = lab.call("simulations/results", json!({"id": id})).await;
        assert_eq!(results["answered"], 12);
        assert!(results["report"].is_object(), "{moment}: {results}");
        held.join().unwrap();
    }
}

/// Whatever keeps the end from being stored, it is tried again, and the state says why.
#[tokio::test(flavor = "multi_thread")]
async fn the_end_of_a_run_is_stored_as_soon_as_that_works() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let db = database(&lab);
    db.execute_batch(
        "CREATE TRIGGER no_end BEFORE UPDATE OF status ON simulations
         WHEN NEW.status = 'completed' BEGIN SELECT RAISE(ABORT, 'disk trouble'); END",
    )
    .unwrap();
    let id = lab.create(lab.config()).await;
    lab.call("simulations/run", json!({"id": id})).await;
    let mut error = Value::Null;
    for _ in 0..600 {
        let state = lab.call("simulations/progress", json!({"id": id})).await;
        assert_eq!(state["status"], "running", "{state}");
        error = state["error"].clone();
        if error.is_string() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let error = error.as_str().unwrap();
    assert!(error.contains("could not be saved yet"), "{error}");
    db.execute_batch("DROP TRIGGER no_end").unwrap();
    let state = lab.wait(&id).await;
    assert_eq!(state["status"], "completed", "{state}");
    assert_eq!(state["error"], Value::Null);
    assert_eq!(state["headline"]["support"]["total"], 12);
}

fn count_headlines(db: &Connection) {
    db.execute_batch(
        "CREATE TABLE written (id TEXT);
         CREATE TRIGGER counted AFTER UPDATE OF headline ON simulations
         WHEN NEW.headline IS NOT NULL BEGIN INSERT INTO written VALUES (NEW.id); END",
    )
    .unwrap();
}

/// Key numbers take the whole run to compute, so that happens once and not in each round.
#[tokio::test(flavor = "multi_thread")]
async fn key_numbers_are_computed_once_when_a_run_is_over() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let db = database(&lab);
    count_headlines(&db);
    let mut config = lab.config();
    config["rounds"] = json!(8);
    let id = lab.create(config).await;
    let state = lab.finish(&id).await;
    assert_eq!(state["headline"]["support"]["total"], 12, "{state}");
    let written: u32 = db
        .query_row("SELECT count(*) FROM written", [], |row| row.get(0))
        .unwrap();
    assert_eq!(written, 1);
}

/// A run whose program went away gets them from whoever finds it. They are those of a run
/// that was stopped: without a final poll nobody has a final answer to a question.
#[tokio::test(flavor = "multi_thread")]
async fn an_interrupted_run_gets_its_key_numbers_too() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let db = database(&lab);
    // With its final poll, stopped before that, and stopped before anyone spoke in a round.
    for lost in ["", "'final'", "'final', 'round'"] {
        let (id, ..) = lab.run(lab.config()).await;
        let polled = lost.is_empty();
        if !polled {
            let gone = format!(
                "DELETE FROM agent_states WHERE stage IN ({lost}) AND agent_id IN
                 (SELECT id FROM agents WHERE simulation_id = ?1)"
            );
            assert!(db.execute(&gone, [&id]).unwrap() >= 12);
        }
        db.execute(
            "UPDATE simulations SET status = 'running', run_token = 'gone', heartbeat_at = 0, headline = NULL WHERE id = ?1",
            [&id],
        )
        .unwrap();
        let other: Arc<Core> = Core::open(lab.dir.path(), options()).unwrap();
        let state = send(&other, "simulations/progress", json!({"id": id}))
            .await
            .unwrap();
        assert_eq!(state["status"], "failed", "{state}");
        let headline = &state["headline"];
        assert_eq!(headline["support"]["total"], 12, "{state}");
        assert_eq!(headline["topDecision"].is_object(), polled, "{state}");
        let results = lab.call("simulations/results", json!({"id": id})).await;
        assert_eq!(headline["support"], results["support"]["latest"]["support"]);
    }
}
