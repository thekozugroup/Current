//! Whole runs through the JSON routes, against a pretend endpoint.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{collections::HashSet, time::Duration};

use common::{Fault, KEY, Lab, options, send};
use current_core::{Core, ErrorCode};
use serde_json::{Value, json};

async fn full_run(kind: &'static str) {
    let lab = Lab::new(kind, Fault::None, 0).await;
    let id = lab.create(lab.config()).await;
    let state = lab.finish(&id).await;
    assert_eq!(state["status"], "completed", "{state}");
    assert_eq!(state["progress"]["fraction"], 1.0);

    let results = lab.call("simulations/results", json!({"id": id})).await;
    assert_eq!(results["answered"], 12);
    assert_eq!(results["finalSource"], "poll");
    assert_eq!(results["opinion"].as_array().unwrap().len(), 5);
    assert_eq!(results["opinion"][2]["events"][0], "Refills become free.");
    let kinds: Vec<&str> = results["decisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["choice", "scale", "open"]);
    assert_eq!(results["decisions"][2]["groups"][0]["share"]["count"], 12);
    assert_eq!(results["mindsChanged"]["noise"]["count"], 0);
    assert_eq!(results["segments"].as_array().unwrap().len(), 2);
    assert_eq!(results["themes"]["items"].as_array().unwrap().len(), 2);
    assert_eq!(results["reliability"]["issues"], json!([]));
    let report = &results["report"];
    assert_eq!(report["headline"], "Most of the simulated group would stay");
    // Made-up evidence is dropped, real evidence points at a stored post.
    assert_eq!(
        report["findings"][0]["evidence"].as_array().unwrap().len(),
        1
    );

    let estimate = lab
        .call("simulations/estimate", json!({"config": lab.config()}))
        .await;
    // The number of posts, and with it the calls for themes, is the only guess.
    let spread =
        (state["usage"]["calls"].as_i64().unwrap() - estimate["calls"].as_i64().unwrap()).abs();
    assert!(spread <= 1, "{estimate} against {}", state["usage"]);

    let graph = lab.call("simulations/graph", json!({"id": id})).await;
    assert_eq!(graph["agents"].as_array().unwrap().len(), 12);
    let frames = graph["frames"].as_array().unwrap();
    assert_eq!(frames.len(), 5);
    assert!(
        frames
            .iter()
            .all(|f| f["states"].as_array().unwrap().len() == 12)
    );
    let ids: HashSet<&str> = graph["agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    let links = frames
        .iter()
        .flat_map(|f| f["interactions"].as_array().unwrap());
    let links: Vec<&Value> = links.chain(graph["follows"].as_array().unwrap()).collect();
    assert!(links.len() > 40);
    for link in links {
        for end in ["fromId", "toId", "followerId", "followeeId"] {
            assert!(
                link[end].as_str().is_none_or(|id| ids.contains(id)),
                "{link}"
            );
        }
    }

    let posts = lab.call("simulations/posts", json!({"id": id})).await;
    let total = posts["total"].as_u64().unwrap();
    assert!(total > 12);
    let first = lab
        .call(
            "simulations/posts",
            json!({"id": id, "round": 0, "limit": 5}),
        )
        .await;
    assert_eq!(
        (
            first["total"].as_u64(),
            first["posts"].as_array().unwrap().len()
        ),
        (Some(12), 5)
    );
    let theme = &results["themes"]["items"][0]["id"];
    let themed = lab
        .call("simulations/posts", json!({"id": id, "themeId": theme}))
        .await;
    assert_eq!(themed["total"], results["themes"]["items"][0]["posts"]);
    let replies = lab
        .call("simulations/posts", json!({"id": id, "kind": "reply"}))
        .await;
    assert!(
        replies["posts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["parent"]["agentName"].is_string())
    );

    let agent = &graph["agents"][0]["id"];
    let detail = lab
        .call("simulations/agent", json!({"id": id, "agentId": agent}))
        .await;
    assert_eq!(detail["trajectory"].as_array().unwrap().len(), 5);
    assert_eq!(detail["segmentName"], "Daily guests");
    assert_eq!(detail["openAnswers"][0]["prompt"], "What would help?");

    let markdown = lab
        .call(
            "simulations/export",
            json!({"id": id, "format": "markdown"}),
        )
        .await;
    let text = markdown["content"].as_str().unwrap();
    assert_eq!(markdown["fileName"], "prices.md");
    for part in [
        "# Prices",
        "## Results",
        "## Themes",
        "## Findings",
        "Refills become free.",
        "do not forecast",
    ] {
        assert!(text.contains(part), "{part} is missing from\n{text}");
    }
    let file = lab
        .call("simulations/export", json!({"id": id, "format": "json"}))
        .await;
    let file: Value = serde_json::from_str(file["content"].as_str().unwrap()).unwrap();
    assert_eq!(file["agents"].as_array().unwrap().len(), 12);
    assert_eq!(file["posts"].as_array().unwrap().len() as u64, total);

    // Every agent hears the news, whatever the active share is.
    let bodies = lab.model.seen.lock().unwrap().clone();
    let informed = bodies
        .iter()
        .filter(|b| b.to_string().contains("News you have just heard"))
        .count();
    assert_eq!(informed, 12);

    // The key is in its own file and nowhere else.
    for entry in std::fs::read_dir(lab.dir.path()).unwrap() {
        let path = entry.unwrap().path();
        let holds = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).contains(KEY);
        assert_eq!(holds, path.ends_with("secrets.json"), "{}", path.display());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn full_run_openai() {
    full_run("openai").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn full_run_anthropic() {
    full_run("anthropic").await;
}

/// Runs with a fault that has to be absorbed without a trace.
async fn absorbs(kind: &'static str, fault: Fault) -> Lab {
    let lab = Lab::new(kind, fault, 0).await;
    let id = lab.create(lab.config()).await;
    let state = lab.finish(&id).await;
    assert_eq!(state["status"], "completed", "{state}");
    assert_eq!(state["usage"]["failedCalls"], 0, "{state}");
    lab
}

#[tokio::test(flavor = "multi_thread")]
async fn malformed_json_is_read_or_repaired() {
    absorbs("openai", Fault::Messy).await;
    absorbs("anthropic", Fault::Messy).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn falls_back_when_json_mode_is_rejected() {
    let lab = absorbs("openai", Fault::NoJsonMode).await;
    let bodies = lab.model.seen.lock().unwrap();
    let with = |on: bool| {
        bodies
            .iter()
            .filter(|b| b.get("response_format").is_some() == on)
            .count()
    };
    // Learned once, not once per call.
    assert!(
        with(true) <= 6 && with(false) > 40,
        "{} {}",
        with(true),
        with(false)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn falls_back_when_sampling_settings_are_rejected() {
    absorbs("anthropic", Fault::NoSampling).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn waits_out_rate_limits() {
    absorbs("openai", Fault::Busy).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dead_endpoint_fails_the_run_with_a_reason() {
    let lab = Lab::new("openai", Fault::Down, 0).await;
    let id = lab.create(lab.config()).await;
    let state = lab.finish(&id).await;
    assert_eq!(state["status"], "failed");
    let error = state["error"].as_str().unwrap();
    assert!(
        error.contains("server error (500)") && !error.contains("crashed"),
        "{error}"
    );
    assert_eq!(state["remoteText"], "The model crashed");
    assert_eq!(
        lab.call("simulations/results", json!({"id": id})).await,
        Value::Null
    );
    let error = lab
        .fail(
            "simulations/export",
            json!({"id": id, "format": "markdown"}),
        )
        .await;
    assert_eq!(error.code, ErrorCode::Conflict);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_endpoint_that_quotes_the_key_does_not_leak_it() {
    for kind in ["openai", "anthropic"] {
        let lab = Lab::new(kind, Fault::BadKey, 0).await;
        let id = lab.create(lab.config()).await;
        let state = lab.finish(&id).await;
        assert_eq!(state["status"], "failed");
        assert!(
            state["error"]
                .as_str()
                .unwrap()
                .contains("rejected the API key")
        );
        let test = lab
            .call("providers/test", json!({"id": lab.provider}))
            .await;
        assert_eq!(test["ok"], false);
        lab.fail("providers/models", json!({"id": lab.provider}))
            .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_odd_agent_does_not_stop_the_others() {
    let lab = Lab::new("openai", Fault::OneOddAgent, 0).await;
    let id = lab.create(lab.config()).await;
    let state = lab.finish(&id).await;
    assert_eq!(state["status"], "completed", "{state}");
    let results = lab.call("simulations/results", json!({"id": id})).await;
    assert_eq!(
        (&results["answered"], &results["reliability"]["planned"]),
        (&json!(11), &json!(12))
    );
    let issues = results["reliability"]["issues"].as_array().unwrap();
    assert!(issues.iter().all(|issue| issue["agentId"].is_string()));
    assert!(!issues.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn numbers_survive_without_themes_and_report() {
    let lab = Lab::new("openai", Fault::NoAnalysis, 0).await;
    let id = lab.create(lab.config()).await;
    assert_eq!(lab.finish(&id).await["status"], "completed");
    let results = lab.call("simulations/results", json!({"id": id})).await;
    assert_eq!(
        (&results["answered"], &results["report"]),
        (&json!(12), &Value::Null)
    );
    let phases: Vec<&Value> = results["reliability"]["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|issue| &issue["phase"])
        .collect();
    assert_eq!(phases, ["themes", "report"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_keeps_what_was_collected() {
    let lab = Lab::new("openai", Fault::None, 60).await;
    let mut config = lab.config();
    config["rounds"] = json!(20);
    let id = lab.create(config).await;
    lab.call("simulations/run", json!({"id": id})).await;
    let busy = lab.fail("simulations/run", json!({"id": id})).await;
    assert_eq!(busy.code, ErrorCode::Conflict);
    let locked = lab
        .fail(
            "simulations/update",
            json!({"id": id, "config": lab.config()}),
        )
        .await;
    assert_eq!(locked.code, ErrorCode::Conflict);
    loop {
        let state = lab.call("simulations/progress", json!({"id": id})).await;
        assert_eq!(state["status"], "running", "{state}");
        if state["progress"]["round"].as_u64() >= Some(2) {
            assert_eq!(state["headline"], Value::Null, "{state}");
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    lab.call("simulations/cancel", json!({"id": id})).await;
    let state = lab.wait(&id).await;
    assert_eq!(state["status"], "cancelled");
    assert_eq!(state["headline"]["support"]["total"], 12, "{state}");
    // Only a poll asks this, and there was no final one.
    assert_eq!(state["headline"]["topDecision"], Value::Null, "{state}");
    let results = lab.call("simulations/results", json!({"id": id})).await;
    assert_eq!(results["finalSource"], "lastRound");
    assert_eq!(results["reliability"]["warnings"][0]["kind"], "incomplete");

    // It can start over, and the old answers are gone.
    let mut config = lab.config();
    config["rounds"] = json!(0);
    config["events"] = json!([]);
    lab.call("simulations/update", json!({"id": id, "config": config}))
        .await;
    assert_eq!(lab.finish(&id).await["status"], "completed");
    let results = lab.call("simulations/results", json!({"id": id})).await;
    assert_eq!(results["finalSource"], "baseline");
    assert_eq!(results["engagement"]["posts"], 12);
}

/// Stopping inside round 1 leaves the first answers of everyone the round did not reach. They
/// are not the final result.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_stopped_in_its_first_round_has_no_final_answers() {
    let lab = Lab::new("openai", Fault::None, 300).await;
    let mut config = lab.config();
    config["concurrency"] = json!(1);
    config["activeShare"] = json!(1.0);
    config["stabilityCheck"] = json!(false);
    let id = lab.create(config).await;
    lab.call("simulations/run", json!({"id": id})).await;
    loop {
        let state = lab.call("simulations/progress", json!({"id": id})).await;
        assert_eq!(state["status"], "running", "{state}");
        let progress = &state["progress"];
        if progress["phase"] == "rounds" && progress["stepDone"].as_u64() >= Some(1) {
            assert_eq!(progress["round"], 0, "{state}");
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    lab.call("simulations/cancel", json!({"id": id})).await;
    assert_eq!(lab.wait(&id).await["status"], "cancelled");
    let results = lab.call("simulations/results", json!({"id": id})).await;
    assert_eq!(results["finalSource"], "lastRound");
    let (mut choices, mut scales) = (0, 0);
    for decision in results["decisions"].as_array().unwrap() {
        match decision["kind"].as_str().unwrap() {
            "choice" => {
                choices += 1;
                assert_eq!(decision["top"], Value::Null);
                for option in decision["options"].as_array().unwrap() {
                    assert_eq!(option["latest"], Value::Null);
                }
                assert_ne!(decision["options"][0]["baseline"]["total"], 0);
            }
            "scale" => {
                scales += 1;
                for field in ["mean", "median", "change", "spread"] {
                    assert_eq!(decision[field], Value::Null, "{decision}");
                }
                assert_eq!(decision["answered"], 0);
                assert_ne!(decision["baselineMean"], Value::Null);
            }
            _ => continue,
        }
        for segment in decision["segments"].as_array().unwrap() {
            assert_eq!(segment["total"], 0, "{decision}");
        }
    }
    assert!(choices > 0 && scales > 0, "{results}");
    for segment in results["segments"].as_array().unwrap() {
        assert_eq!(segment["topDecision"], Value::Null);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn another_process_can_follow_and_stop_a_run() {
    let lab = Lab::new("openai", Fault::None, 60).await;
    let mut config = lab.config();
    config["rounds"] = json!(20);
    let id = lab.create(config).await;
    let other = Core::open(lab.dir.path(), options()).unwrap();
    lab.call("simulations/run", json!({"id": id})).await;
    let state = send(&other, "simulations/progress", json!({"id": id}))
        .await
        .unwrap();
    assert_eq!(state["status"], "running");
    send(&other, "simulations/cancel", json!({"id": id}))
        .await
        .unwrap();
    assert_eq!(lab.wait(&id).await["status"], "cancelled");
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_stops_the_run() {
    let lab = Lab::new("openai", Fault::None, 60).await;
    let id = lab.create(lab.config()).await;
    lab.call("simulations/run", json!({"id": id})).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    lab.call("spaces/delete", json!({"id": lab.space})).await;
    let gone = lab.fail("simulations/get", json!({"id": id})).await;
    assert_eq!(gone.code, ErrorCode::NotFound);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let before = lab.model.seen.lock().unwrap().len();
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(lab.model.seen.lock().unwrap().len(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_without_its_process_is_marked_as_failed() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let id = lab.create(lab.config()).await;
    let database = std::fs::read_dir(lab.dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|e| e == "db"))
        .unwrap();
    rusqlite::Connection::open(database)
        .unwrap()
        .execute(
            "UPDATE simulations SET status = 'running', run_token = 'gone', heartbeat_at = 1000000000,
                started_at = '2001-09-08T01:46:40.000Z' WHERE id = ?1",
            [&id],
        )
        .unwrap();
    let list = lab.call("simulations/list", json!({})).await;
    assert_eq!(list[0]["status"], "failed");
    assert_eq!(
        list[0]["error"],
        "Current stopped before this run was finished. Run it again to get the full result."
    );
    assert_eq!(list[0]["errorReason"], "interrupted");
    // It ended with its last sign of life, not when somebody looked.
    assert_eq!(list[0]["finishedAt"], "2001-09-09T01:46:40.000Z");
    assert_eq!(lab.finish(&id).await["status"], "completed");
}

#[tokio::test(flavor = "multi_thread")]
async fn no_rounds_gives_first_reactions_only() {
    let lab = Lab::new("anthropic", Fault::None, 0).await;
    let mut config = lab.config();
    config["rounds"] = json!(0);
    config["events"] = json!([]);
    config["stabilityCheck"] = json!(false);
    let id = lab.create(config).await;
    assert_eq!(lab.finish(&id).await["status"], "completed");
    let results = lab.call("simulations/results", json!({"id": id})).await;
    assert_eq!(results["mindsChanged"], Value::Null);
    assert_eq!(results["support"]["change"], Value::Null);
    assert_eq!(results["decisions"][2]["answered"], 12);
    assert!(results["report"].is_object());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_same_seed_draws_the_same_people_and_links() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let first = lab.create(lab.config()).await;
    lab.finish(&first).await;
    let copy = lab
        .call("simulations/duplicate", json!({"id": first}))
        .await;
    assert_eq!(copy["name"], "Copy of Prices");
    assert_eq!(
        copy["config"]["proposition"],
        "The cafe should raise prices."
    );
    let mut config = copy["config"].clone();
    config["factors"][0]["value"] = json!("5.00");
    let second = copy["id"].as_str().unwrap();
    lab.call(
        "simulations/update",
        json!({"id": second, "config": config}),
    )
    .await;
    lab.finish(second).await;

    let mut shapes = Vec::new();
    for id in [first.as_str(), second] {
        let graph = lab.call("simulations/graph", json!({"id": id})).await;
        let agents = graph["agents"].as_array().unwrap().clone();
        let at = |id: &Value| agents.iter().position(|a| a["id"] == *id);
        let links: HashSet<_> = graph["follows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| (at(&f["followerId"]), at(&f["followeeId"])))
            .collect();
        let people: Vec<_> = agents
            .iter()
            .map(|a| (a["traits"].clone(), a["influence"].clone()))
            .collect();
        shapes.push((people, links));
    }
    assert_eq!(shapes[0], shapes[1]);

    let compared = lab
        .call("simulations/compare", json!({"a": first, "b": second}))
        .await;
    assert_eq!(
        compared["factors"],
        json!([{"name": "New price", "a": "4.50", "b": "5.00"}])
    );
    assert_eq!(compared["otherDifferences"], json!([]));
    assert_eq!(compared["support"]["delta"], 0.0);
    assert_eq!(
        compared["note"],
        "One factor differs, and the difference in support is small enough to be chance."
    );
}

/// Each way for a run to end leaves the time, which lists and comparisons sort by.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_ended_says_when() {
    let lab = Lab::new("openai", Fault::None, 100).await;
    let ids = [
        lab.create(lab.config()).await,
        lab.create(lab.config()).await,
    ];
    let began = lab
        .call("spaces/update", json!({"id": lab.space, "name": "S"}))
        .await;
    let began = began["updatedAt"].as_str().unwrap();
    for id in &ids {
        lab.call("simulations/run", json!({"id": id})).await;
        let list = lab.call("simulations/list", json!({})).await;
        let run = list
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == id.as_str());
        assert_eq!(run.unwrap()["finishedAt"], Value::Null);
    }
    lab.call("simulations/cancel", json!({"id": ids[1]})).await;
    for (id, status) in ids.iter().zip(["completed", "cancelled"]) {
        assert_eq!(lab.wait(id).await["status"], status);
        let list = lab.call("simulations/list", json!({})).await;
        let run = list
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == id.as_str());
        let finished = run.unwrap()["finishedAt"].as_str().expect(status);
        assert!(finished > began, "{finished}, {began}");
    }
}

/// The heart of a run does not beat while the computer sleeps. When it wakes, a list may be
/// asked for before the next beat.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_of_this_process_outlives_a_sleep_of_the_computer() {
    let lab = Lab::new("openai", Fault::None, 100).await;
    let id = lab.create(lab.config()).await;
    lab.call("simulations/run", json!({"id": id})).await;
    let database = rusqlite::Connection::open(lab.dir.path().join("current.db")).unwrap();
    database
        .busy_timeout(std::time::Duration::from_secs(10))
        .unwrap();
    for _ in 0..5 {
        database
            .execute(
                "UPDATE simulations SET heartbeat_at = 1000 WHERE id = ?1",
                [&id],
            )
            .unwrap();
        let list = lab.call("simulations/list", json!({})).await;
        assert_eq!(list[0]["status"], "running", "{list}");
    }
    assert_eq!(lab.wait(&id).await["status"], "completed");
}

/// Its numbers still change, although there are some already.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_is_going_on_is_not_compared() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let mut ids = Vec::new();
    for _ in 0..2 {
        ids.push(lab.run(lab.config()).await.0);
    }
    let (done, going) = (&ids[0], &ids[1]);
    lab.call("simulations/compare", json!({"a": done, "b": going}))
        .await;
    rusqlite::Connection::open(lab.dir.path().join("current.db"))
        .unwrap()
        .execute(
            "UPDATE simulations SET status = 'running', heartbeat_at = unixepoch() WHERE id = ?1",
            [going],
        )
        .unwrap();
    for (a, b, field) in [(done, going, "b"), (going, done, "a")] {
        let error = lab
            .fail("simulations/compare", json!({"a": a, "b": b}))
            .await;
        assert_eq!(error.fields[0].field, field);
        assert!(error.message.contains("no finished results"), "{error}");
        // The same words for a program that compares them itself.
        assert_eq!(lab.core.comparable(a, b).unwrap_err(), error);
    }
    let twice = lab.core.comparable(done, done).unwrap_err();
    assert_eq!(twice.fields[0].field, "b");
    assert_eq!(twice.message, "Choose two different simulations.");
}
