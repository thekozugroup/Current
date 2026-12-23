//! Two callers at once: starting while somebody saves, saving over each other, limits on
//! what a run may cost, and making a space once.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{
    collections::HashSet,
    sync::{
        Arc, Barrier,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use common::{Fault, Lab, options, send};
use current_core::{
    Core, ErrorCode, ErrorReason, RunRequest, SimulationConfig, SimulationCreate, SimulationStatus,
    SimulationUpdate, SpaceCreate,
};
use serde_json::{Value, json};

fn change(id: &str, config: &SimulationConfig, expected: Option<u32>) -> SimulationUpdate {
    SimulationUpdate {
        id: id.to_owned(),
        config: Some(config.clone()),
        expected_revision: expected,
        ..SimulationUpdate::default()
    }
}

/// Runs both at about the same time. The first three attempts save first and the last three
/// run first, so both orders are always covered; between them the save comes ever later.
fn race<A: Send, B: Send>(
    (attempt, attempts): (u32, u32),
    step: Duration,
    run: impl FnOnce() -> A + Send,
    save: impl FnOnce() -> B + Send,
) -> (A, B) {
    let start = Barrier::new(2);
    let (ran, saved) = (AtomicBool::new(false), AtomicBool::new(false));
    let wait = |flag: &AtomicBool| {
        while !flag.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_micros(200));
        }
    };
    std::thread::scope(|scope| {
        let run = scope.spawn(|| {
            start.wait();
            if attempt < 3 {
                wait(&saved);
            }
            let result = run();
            ran.store(true, Ordering::SeqCst);
            result
        });
        let save = scope.spawn(|| {
            start.wait();
            if attempt + 3 >= attempts {
                wait(&ran);
            } else {
                std::thread::sleep(step * attempt);
            }
            let result = save();
            saved.store(true, Ordering::SeqCst);
            result
        });
        (run.join().unwrap(), save.join().unwrap())
    })
}

/// The app starts a run while another process saves a new setup. Whoever comes first, a
/// save that was accepted is what is stored and what runs.
#[tokio::test(flavor = "multi_thread")]
async fn a_save_during_the_start_is_never_lost() {
    let lab = Lab::new("openai", Fault::None, 40).await;
    let other = Core::open(lab.dir.path(), options()).unwrap();
    let (mut saved, mut ran) = (0, 0);
    for attempt in 0..40 {
        let id = lab.create(lab.config()).await;
        let mut config = lab.core.simulation(&id).unwrap().config;
        config.question = "Would guests accept lower prices?".into();
        config.seed = None;
        let (run, save) = race(
            (attempt, 40),
            Duration::from_millis(2),
            || lab.core.run_simulation(&id),
            || other.update_simulation(change(&id, &config, None)),
        );
        let now = lab.core.simulation(&id).unwrap();
        for error in [run.as_ref().err(), save.as_ref().err()]
            .into_iter()
            .flatten()
        {
            assert_eq!(error.code, ErrorCode::Conflict, "{error}");
        }
        assert!(run.is_ok() || save.is_ok());
        ran += u32::from(run.is_ok());
        if save.is_ok() {
            saved += 1;
            assert_eq!(now.config.question, config.question, "attempt {attempt}");
        }
        let _ = lab.core.cancel_simulation(&id);
    }
    assert!(saved > 0 && ran > 0, "{saved} saves, {ran} runs");
}

#[tokio::test(flavor = "multi_thread")]
async fn parallel_changes_of_one_revision_lose_nothing() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let cores: Vec<Arc<Core>> = (0..3)
        .map(|_| Core::open(lab.dir.path(), options()).unwrap())
        .collect();
    for _ in 0..10 {
        let id = lab.create(lab.config()).await;
        let before = lab.core.simulation(&id).unwrap();
        // Each caller changes a part of its own.
        let edit = |config: &mut SimulationConfig, who: usize| match who {
            0 => config.context = "Changed by the first.".into(),
            1 => config.rounds = 5,
            _ => config.temperature = 0.4,
        };
        let start = Barrier::new(3);
        let (start, before, id) = (&start, &before, id.as_str());
        let failed: Vec<usize> = std::thread::scope(|scope| {
            let threads: Vec<_> = cores
                .iter()
                .enumerate()
                .map(|(who, core)| {
                    scope.spawn(move || {
                        let mut config = before.config.clone();
                        edit(&mut config, who);
                        start.wait();
                        let saved =
                            core.update_simulation(change(id, &config, Some(before.revision)));
                        match saved {
                            Ok(after) => {
                                assert_eq!(after.revision, before.revision + 1);
                                None
                            }
                            Err(error) => {
                                assert_eq!(error.code, ErrorCode::Conflict, "{error}");
                                assert!(error.message.contains("changed since it was read"));
                                Some(who)
                            }
                        }
                    })
                })
                .collect();
            threads
                .into_iter()
                .filter_map(|t| t.join().unwrap())
                .collect()
        });
        assert_eq!(failed.len(), 2, "exactly one change goes through");
        for who in failed {
            let fresh = lab.core.simulation(id).unwrap();
            let mut config = fresh.config;
            edit(&mut config, who);
            lab.core
                .update_simulation(change(id, &config, Some(fresh.revision)))
                .unwrap();
        }
        let now = lab.core.simulation(id).unwrap();
        assert_eq!(now.revision, before.revision + 3);
        assert_eq!(
            (now.config.context.as_str(), now.config.rounds),
            ("Changed by the first.", 5)
        );
        assert_eq!(now.config.temperature, 0.4);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_revision_counts_changes_to_name_and_setup() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let id = lab.create(lab.config()).await;
    let revision = |value: &Value| value["revision"].as_u64().unwrap();
    let get = async || lab.call("simulations/get", json!({"id": id})).await;
    let first = get().await;
    assert_eq!(revision(&first), 1);
    let update = async |body: Value| {
        let mut body = body;
        body["id"] = json!(id);
        revision(&lab.call("simulations/update", body).await)
    };
    assert_eq!(update(json!({"name": "Prices"})).await, 1, "the same name");
    assert_eq!(update(json!({"config": first["config"]})).await, 1);
    let space = lab.call("spaces/create", json!({"name": "Else"})).await;
    let there = json!({"spaceId": space["id"]});
    assert_eq!(update(there.clone()).await, 2, "a move");
    assert_eq!(update(there).await, 2, "the same space");
    let both = json!({"name": "Other", "spaceId": lab.space});
    assert_eq!(update(both).await, 3, "a move and a new name");
    let mut config = first["config"].clone();
    config["rounds"] = json!(1);
    config["events"] = json!([]);
    let both = json!({"name": "Third", "config": config, "expectedRevision": 3});
    let now = update(both.clone()).await;
    assert_eq!(now, 4, "a new name and a new setup");
    let mut stale = both;
    stale["id"] = json!(id);
    stale["name"] = json!("Never");
    let error = lab.fail("simulations/update", stale).await;
    assert_eq!(error.code, ErrorCode::Conflict);
    assert_eq!(get().await["name"], "Third");
    let list = lab.call("simulations/list", json!({})).await;
    assert_eq!(revision(&list[0]), now);

    // A run for an older revision does not start.
    let old = json!({"id": id, "expectedRevision": now - 1});
    let error = lab.fail("simulations/run", old).await;
    assert_eq!(error.code, ErrorCode::Conflict);
    assert_eq!(get().await["status"], "draft");
    let current = json!({"id": id, "expectedRevision": now});
    assert_eq!(
        lab.call("simulations/run", current).await["status"],
        "running"
    );
    assert_eq!(lab.wait(&id).await["status"], "completed");
    // The start raises the revision by one, whether it draws the seed or not.
    assert_eq!(revision(&get().await), now + 1);
    let mut config = lab.config();
    config["seed"] = json!(null);
    let id = lab.create(config).await;
    lab.finish(&id).await;
    let after = lab.call("simulations/get", json!({"id": id})).await;
    assert!(after["config"]["seed"].is_number());
    assert_eq!(revision(&after), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_above_the_limit_does_not_start() {
    let lab = Lab::new("openai", Fault::Messy, 0).await;
    let id = lab.create(lab.config()).await;
    let estimate = lab.call("simulations/estimate", json!({"id": id})).await;
    let most = estimate["maxCalls"].as_u64().unwrap();
    let error = lab
        .fail("simulations/run", json!({"id": id, "maxCalls": most - 1}))
        .await;
    assert_eq!(error.code, ErrorCode::OverLimit);
    for number in [
        most.to_string(),
        (most - 1).to_string(),
        estimate["calls"].to_string(),
    ] {
        assert!(error.message.contains(&number), "{number}: {error}");
    }
    let state = lab.call("simulations/progress", json!({"id": id})).await;
    assert_eq!(state["status"], "draft");
    assert!(lab.server.received_requests().await.unwrap().is_empty());
    lab.call("simulations/run", json!({"id": id, "maxCalls": most}))
        .await;
    let state = lab.wait(&id).await;
    assert_eq!(state["status"], "completed");
    assert!(state["usage"]["calls"].as_u64().unwrap() <= most);
}

/// However bad the replies are, a run stays within the limit it was started with.
#[tokio::test(flavor = "multi_thread")]
async fn the_limit_holds_when_nothing_is_ever_clear() {
    let lab = Lab::scripted(|ask, mut reply| {
        if ask.user.contains("Do the one thing") {
            // Everyone writes in every round, and never says how they feel.
            reply["action"] = json!("post");
            reply["text"] = json!(format!("A point of its own, {}.", ask.user.len()));
        }
        if let Some(people) = reply["people"].as_array_mut()
            && people.len() > 1
        {
            people.truncate(1);
        }
        for key in ["emotion", "q1", "confidence"] {
            if reply.get(key).is_some() {
                reply[key] = json!("who knows");
            }
        }
        reply
    })
    .await;
    let mut config = lab.config();
    config["activeShare"] = json!(1.0);
    config["population"]["size"] = json!(4);
    let estimate = lab
        .call("simulations/estimate", json!({"config": config}))
        .await;
    let (_, state, _) = lab.run(config).await;
    let used = state["usage"]["calls"].as_u64().unwrap();
    let planned = estimate["calls"].as_u64().unwrap();
    assert!(used > planned, "{used} calls, {planned} planned: {state}");
    assert!(used <= estimate["maxCalls"].as_u64().unwrap(), "{used}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_growing_setup_never_slips_past_the_limit() {
    const LIMIT: u32 = 1500;
    let lab = Lab::new("openai", Fault::None, 200).await;
    let other = Core::open(lab.dir.path(), options()).unwrap();
    let (mut ran, mut refused) = (0, 0);
    for attempt in 0..200 {
        let id = lab.create(lab.config()).await;
        let mut large = lab.core.simulation(&id).unwrap().config;
        large.population.size = 200;
        large.rounds = 20;
        let (run, _) = race(
            (attempt, 200),
            Duration::from_micros(400),
            || {
                lab.core.start_run(&RunRequest {
                    id: id.clone(),
                    max_calls: Some(LIMIT),
                    ..RunRequest::default()
                })
            },
            || other.update_simulation(change(&id, &large, None)),
        );
        let now = lab.core.simulation(&id).unwrap();
        let most = lab.core.estimate(now.config).unwrap().max_calls;
        match run {
            Ok(_) => {
                ran += 1;
                assert!(most <= LIMIT, "a run of up to {most} calls started");
            }
            Err(error) => {
                refused += 1;
                assert!(
                    matches!(error.code, ErrorCode::Conflict | ErrorCode::OverLimit),
                    "{error}"
                );
                assert_eq!(now.status, SimulationStatus::Draft);
            }
        }
        let _ = lab.core.cancel_simulation(&id);
        let _ = lab.core.delete_simulation(&id);
    }
    assert!(ran > 0 && refused > 0, "{ran} ran, {refused} were refused");
}

#[test]
fn a_space_is_made_once_however_many_ask() {
    let dir = tempfile::tempdir().unwrap();
    let cores: Vec<Arc<Core>> = (0..2)
        .map(|_| Core::open(dir.path(), options()).unwrap())
        .collect();
    for round in 0..10 {
        let start = Barrier::new(8);
        let name = format!(" Space {round} ");
        let found: Vec<_> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..8)
                .map(|i| {
                    let (core, start, name) = (&cores[i % 2], &start, name.as_str());
                    scope.spawn(move || {
                        start.wait();
                        core.find_or_create_space(name).unwrap()
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        let ids: HashSet<&str> = found.iter().map(|f| f.space.id.as_str()).collect();
        assert_eq!(ids.len(), 1);
        assert_eq!(found.iter().filter(|f| f.created).count(), 1);
        assert_eq!(found[0].space.name, name.trim());
    }
    assert_eq!(cores[0].spaces().unwrap().len(), 10);

    // Two spaces of one name are allowed, and then the name is no answer.
    let twin = SpaceCreate {
        name: "Space 0".into(),
        description: None,
    };
    cores[1].create_space(twin).unwrap();
    let error = cores[0].find_or_create_space("Space 0").unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict);
    assert!(error.message.contains("Several spaces"), "{error}");
    // Capitals make another name.
    assert!(cores[0].find_or_create_space("space 1").unwrap().created);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_keyed_simulation_says_whether_it_is_new() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let request = |key: Option<&str>| current_core::SimulationCreate {
        space_id: lab.space.clone(),
        name: "x".into(),
        config: None,
        external_key: key.map(str::to_owned),
    };
    let make = |key| lab.core.find_or_create_simulation(request(key)).unwrap();
    let first = make(Some("job"));
    let again = make(Some("job"));
    assert!(first.created && !again.created);
    assert_eq!(first.simulation.id, again.simulation.id);
    assert!(make(None).created && make(None).created);

    let cores: Vec<Arc<Core>> = (0..2)
        .map(|_| Core::open(lab.dir.path(), options()).unwrap())
        .collect();
    for round in 0..10 {
        let start = Barrier::new(8);
        let key = format!("race-{round}");
        let made: Vec<_> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..8)
                .map(|i| {
                    let (core, start, request) = (&cores[i % 2], &start, request(Some(&key)));
                    scope.spawn(move || {
                        start.wait();
                        core.find_or_create_simulation(request).unwrap()
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert_eq!(made.iter().filter(|m| m.created).count(), 1);
    }
}

/// A run that starts deletes what an earlier one collected, so whoever read that is told.
#[tokio::test(flavor = "multi_thread")]
async fn every_start_is_a_new_revision() {
    let lab = Lab::new("openai", Fault::None, 300).await;
    let id = lab.create(lab.config()).await;
    let revision = || lab.core.simulation(&id).unwrap().revision;
    let start = |expected_revision| {
        lab.core.start_run(&RunRequest {
            id: id.clone(),
            expected_revision,
            ..RunRequest::default()
        })
    };
    for _ in 0..2 {
        let before = revision();
        start(Some(before)).unwrap();
        assert_eq!(revision(), before + 1);
        lab.core.cancel_simulation(&id).unwrap();
        lab.wait(&id).await;
        assert_eq!(revision(), before + 1);
        let error = start(Some(before)).unwrap_err();
        assert_eq!(error.code, ErrorCode::Conflict);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn undoing_leaves_alone_what_somebody_uses() {
    let lab = Lab::new("openai", Fault::None, 300).await;
    let space = lab.core.find_or_create_space("New").unwrap().space.id;
    let id = lab.create(lab.config()).await;
    let made = lab.core.simulation(&id).unwrap();
    lab.core
        .update_simulation(current_core::SimulationUpdate {
            id: id.clone(),
            name: Some("Renamed".into()),
            space_id: Some(space.clone()),
            ..Default::default()
        })
        .unwrap();
    assert!(!lab.core.delete_unused_draft(&made).unwrap());
    assert!(!lab.core.delete_empty_space(&space).unwrap());
    lab.core.run_simulation(&id).unwrap();
    let now = lab.core.simulation(&id).unwrap();
    assert!(!lab.core.delete_unused_draft(&now).unwrap());
    lab.core.delete_simulation(&id).unwrap();
    assert!(lab.core.delete_empty_space(&space).unwrap());
    assert!(!lab.core.delete_empty_space(&space).unwrap());
    let id = lab.create(lab.config()).await;
    let made = lab.core.simulation(&id).unwrap();
    assert!(lab.core.delete_unused_draft(&made).unwrap());
    assert!(lab.core.simulation(&id).is_err());
}

/// Each core has its own connection, as a process would.
#[test]
fn a_draft_that_another_process_got_by_its_key_stays() {
    let dir = tempfile::tempdir().unwrap();
    let [one, two] = [(); 2].map(|()| Core::open(dir.path(), options()).unwrap());
    let space = one.find_or_create_space("Here").unwrap().space.id;
    let request = |key: &str| SimulationCreate {
        space_id: space.clone(),
        name: "x".into(),
        config: None,
        external_key: Some(key.into()),
    };

    // Nobody else has it, so it goes, and the key is free again.
    let made = one.find_or_create_simulation(request("a")).unwrap();
    assert!(made.created);
    assert!(one.delete_unused_draft(&made.simulation).unwrap());
    let again = two.find_or_create_simulation(request("a")).unwrap();
    assert!(again.created);

    // The other process created with the same key, or looked it up.
    let got = one.find_or_create_simulation(request("a")).unwrap();
    assert!(!got.created);
    assert!(!two.delete_unused_draft(&again.simulation).unwrap());
    let made = one.find_or_create_simulation(request("b")).unwrap();
    let seen = two.simulation_by_key("b").unwrap().unwrap();
    assert_eq!(seen.revision, 1, "being found is no change");
    assert!(!one.delete_unused_draft(&made.simulation).unwrap());
    assert!(!two.delete_unused_draft(&seen).unwrap());

    // The other process moved it, or moved it and back.
    let there = two.find_or_create_space("There").unwrap().space.id;
    for places in [vec![&there], vec![&there, &space]] {
        let request = SimulationCreate {
            external_key: None,
            ..request("")
        };
        let made = one.create_simulation(request).unwrap();
        for place in places {
            two.update_simulation(SimulationUpdate {
                id: made.id.clone(),
                space_id: Some(place.clone()),
                ..SimulationUpdate::default()
            })
            .unwrap();
        }
        assert!(!one.delete_unused_draft(&made).unwrap());
        // Neither does one that was not where the caller says.
        let mut elsewhere = two.simulation(&made.id).unwrap();
        elsewhere.space_id = "elsewhere".into();
        assert!(!one.delete_unused_draft(&elsewhere).unwrap());
    }
    assert_eq!(one.simulations(None).unwrap().len(), 4);

    // At the same time, whoever is told that it exists finds it.
    for round in 0..40 {
        let made = one
            .find_or_create_simulation(request(&format!("k{round}")))
            .unwrap();
        let start = Barrier::new(2);
        let (deleted, found) = std::thread::scope(|scope| {
            let undo = scope.spawn(|| {
                start.wait();
                one.delete_unused_draft(&made.simulation).unwrap()
            });
            let get = scope.spawn(|| {
                start.wait();
                two.find_or_create_simulation(request(&format!("k{round}")))
                    .unwrap()
            });
            (undo.join().unwrap(), get.join().unwrap())
        });
        assert_eq!(deleted, found.created);
        assert!(one.simulation(&found.simulation.id).is_ok());
    }
}

/// The caller can go on saving after its own start.
/// Somebody renames the simulation right after it started. The caller has not seen that, so
/// the reply has the revision of the start. A trigger stands in for the other person,
/// because no pause is long enough to be sure of the moment.
#[tokio::test(flavor = "multi_thread")]
async fn a_start_does_not_answer_with_the_revision_of_a_later_change() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let id = lab.create(lab.config()).await;
    let db = rusqlite::Connection::open(lab.dir.path().join("current.db")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER rename AFTER UPDATE OF status ON simulations WHEN NEW.status = 'running'
         BEGIN UPDATE simulations SET name = 'Theirs', revision = revision + 1 WHERE id = NEW.id; END",
    )
    .unwrap();
    let started = lab.call("simulations/run", json!({"id": id})).await;
    assert_eq!(started["revision"], 2);
    assert_eq!(lab.core.simulation(&id).unwrap().revision, 3);
    let mine = json!({"id": id, "name": "Mine", "expectedRevision": started["revision"]});
    let error = lab.fail("simulations/update", mine).await;
    assert_eq!(error.code, ErrorCode::Conflict);
    lab.core.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_answers_with_the_new_revision() {
    let lab = Lab::new("openai", Fault::None, 100).await;
    let id = lab.create(lab.config()).await;
    let started = lab
        .call("simulations/run", json!({"id": id, "expectedRevision": 1}))
        .await;
    assert_eq!(started["revision"], 2);
    let rename = json!({"id": id, "name": "Mine", "expectedRevision": started["revision"]});
    let renamed = lab.call("simulations/update", rename).await;
    assert_eq!(renamed["revision"], 3);
    let state = lab.call("simulations/progress", json!({"id": id})).await;
    assert_eq!(state["revision"], 3);
    let state = lab.call("simulations/cancel", json!({"id": id})).await;
    assert_eq!(state["revision"], 3);
    let state = lab.wait(&id).await;
    assert_eq!(state["revision"], 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_stops_runs_even_while_the_database_is_locked() {
    let lab = Lab::new("openai", Fault::None, 200).await;
    let id = lab.create(lab.config()).await;
    lab.core.run_simulation(&id).unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let lock = rusqlite::Connection::open(lab.dir.path().join("current.db")).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    lab.core.close();
    let calls = async || lab.server.received_requests().await.unwrap().len();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let before = calls().await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(calls().await, before);
    lock.execute_batch("ROLLBACK").unwrap();
    assert_eq!(lab.wait(&id).await["status"], "cancelled");
    let gone = std::time::Instant::now();
    while !lab.core.is_idle() {
        assert!(gone.elapsed() < Duration::from_secs(5));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // Nothing starts any more, so nothing can slip in while a program ends.
    let before = calls().await;
    lab.core.run_simulation(&id).unwrap();
    assert_eq!(lab.wait(&id).await["status"], "cancelled");
    assert_eq!(calls().await, before);
}

/// Another program holds the lock of the data folder and does not let go.
#[tokio::test(flavor = "multi_thread")]
async fn a_stuck_neighbour_does_not_stop_everything() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let id = lab.create(lab.config()).await;
    let path = lab.dir.path().join("current.lock");
    let held = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .unwrap();
    held.lock().unwrap();
    // More savers than worker threads, so a blocked worker would show.
    let savers: Vec<_> = (0..8)
        .map(|i| {
            let (core, provider) = (Arc::clone(&lab.core), lab.provider.clone());
            tokio::spawn(async move {
                let began = std::time::Instant::now();
                let body = json!({"id": provider, "name": format!("P{i}")});
                (send(&core, "providers/update", body).await, began.elapsed())
            })
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let began = std::time::Instant::now();
    lab.call("providers/list", json!({})).await;
    lab.call("providers/test", json!({"id": lab.provider}))
        .await;
    assert_eq!(lab.finish(&id).await["status"], "completed");
    assert!(began.elapsed() < Duration::from_secs(8), "readers waited");
    for saver in savers {
        let (reply, waited) = saver.await.unwrap();
        let error = reply.unwrap_err();
        assert_eq!(error.code, ErrorCode::Busy);
        assert!(error.message.contains("current.lock"), "{error}");
        assert!(waited > Duration::from_secs(9) && waited < Duration::from_secs(20));
    }
    drop(held);
    let body = json!({"id": lab.provider, "name": "Free again"});
    assert_eq!(
        lab.call("providers/update", body).await["name"],
        "Free again"
    );
}

/// Another process keeps the database locked for writing. Whatever waits for it is out of the
/// way of everything else: reads, runs and requests to an endpoint go on.
#[tokio::test(flavor = "multi_thread")]
async fn a_locked_database_holds_up_only_what_writes() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let id = lab.create(lab.config()).await;
    // Lost by its process, so that every list would like to write as well.
    let other = rusqlite::Connection::open(lab.dir.path().join("current.db")).unwrap();
    other
        .execute(
            "UPDATE simulations SET status = 'running', run_token = 'gone', heartbeat_at = 1000",
            [],
        )
        .unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    // More than there are workers, and by several routes.
    let writers: Vec<_> = (0..12)
        .map(|i| {
            let (route, body) = match i % 3 {
                0 => ("spaces/create", json!({"name": format!("S{i}")})),
                1 => (
                    "simulations/create",
                    json!({"spaceId": lab.space, "name": "N"}),
                ),
                _ => ("simulations/cancel", json!({"id": id})),
            };
            let core = Arc::clone(&lab.core);
            tokio::spawn(async move { send(&core, route, body).await })
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let began = std::time::Instant::now();
    for (route, body) in [
        ("spaces/list", json!({})),
        ("simulations/list", json!({})),
        ("simulations/get", json!({"id": id})),
        ("simulations/results", json!({"id": id})),
        ("providers/test", json!({"id": lab.provider})),
    ] {
        lab.call(route, body).await;
    }
    assert!(
        began.elapsed() < Duration::from_secs(3),
        "{:?}",
        began.elapsed()
    );
    assert!(lab.core.is_idle());
    other.execute_batch("ROLLBACK").unwrap();
    let mut done = 0;
    for writer in writers {
        // The lost run cannot be cancelled any more.
        done += usize::from(writer.await.unwrap().is_ok());
    }
    assert_eq!(done, 8);
    let list = lab.call("simulations/list", json!({})).await;
    let lost = list
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id.as_str())
        .unwrap();
    assert_eq!(lost["status"], "failed");
}

/// Refusals that a caller answers in different ways differ in more than their words.
#[tokio::test(flavor = "multi_thread")]
async fn conflicts_say_which_kind_they_are() {
    let lab = Lab::new("openai", Fault::None, 100).await;
    let id = lab.create(lab.config()).await;
    let stale = json!({"id": id, "expectedRevision": 9});
    let error = lab.fail("simulations/run", stale).await;
    assert_eq!(error.reason, Some(ErrorReason::RevisionChanged));
    lab.call("simulations/run", json!({"id": id})).await;
    let update = json!({"id": id, "config": {"question": "New?"}});
    for (route, body) in [
        ("simulations/run", json!({"id": id})),
        ("simulations/update", update.clone()),
    ] {
        let error = lab.fail(route, body).await;
        assert_eq!(error.reason, Some(ErrorReason::AlreadyRunning), "{route}");
    }
    assert_eq!(lab.wait(&id).await["status"], "completed");
    for (route, body) in [
        ("simulations/run", json!({"id": id})),
        ("simulations/update", update),
    ] {
        let error = lab.fail(route, body).await;
        assert_eq!(error.reason, Some(ErrorReason::AlreadyCompleted), "{route}");
    }
}
