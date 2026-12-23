//! Setups: limits, unknown fields, editing after a run, comparing, keys and the graph.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{collections::HashSet, sync::Arc};

use common::{Fault, Lab, options, send};
use current_core::{
    Core, ErrorCode, SimulationConfig, SimulationCreate, SimulationUpdate, SpaceCreate,
};
use serde_json::{Value, json};

#[tokio::test(flavor = "multi_thread")]
async fn changing_the_setup_of_a_stopped_run_starts_afresh() {
    for ending in ["failed", "cancelled"] {
        let lab = Lab::new("openai", Fault::None, 0).await;
        let (id, _, before) = lab.run(lab.config()).await;
        assert!(before["report"].is_object());
        rusqlite::Connection::open(lab.dir.path().join("current.db"))
            .unwrap()
            .execute(
                "UPDATE simulations SET status = ?2, error = 'Stopped' WHERE id = ?1",
                [&id, ending],
            )
            .unwrap();
        // A new name or place says nothing about the setup, and neither does saving the
        // same one again.
        let space = lab.call("spaces/create", json!({"name": "Other"})).await;
        let stored = lab.call("simulations/get", json!({"id": id})).await;
        let kept = lab
            .call(
                "simulations/update",
                json!({"id": id, "name": "New", "spaceId": space["id"], "config": stored["config"]}),
            )
            .await;
        assert_eq!(
            (&kept["status"], &kept["name"]),
            (&json!(ending), &json!("New"))
        );
        let results = lab.call("simulations/results", json!({"id": id})).await;
        assert_eq!(results["report"], before["report"]);

        let mut config = stored["config"].clone();
        config["question"] = json!("Another question?");
        config["population"]["segments"][1]["name"] = json!("Tourists");
        let fresh = lab
            .call("simulations/update", json!({"id": id, "config": config}))
            .await;
        assert_eq!(fresh["status"], "draft");
        for field in [
            "error",
            "headline",
            "model",
            "providerName",
            "startedAt",
            "finishedAt",
        ] {
            assert_eq!(fresh[field], Value::Null, "{field}");
        }
        assert_eq!(
            (&fresh["proposition"], &fresh["brief"]),
            (&json!(""), &json!(""))
        );
        assert_eq!(fresh["usage"]["calls"], 0);
        let results = lab.call("simulations/results", json!({"id": id})).await;
        assert_eq!(results, Value::Null);
        let graph = lab.call("simulations/graph", json!({"id": id})).await;
        assert_eq!(
            (&graph["agents"], &graph["layout"]),
            (&json!([]), &json!([]))
        );
        let posts = lab.call("simulations/posts", json!({"id": id})).await;
        assert_eq!(posts["total"], 0);
        assert_eq!(lab.finish(&id).await["status"], "completed");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn compare_never_calls_different_setups_the_same() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let (a, ..) = lab.run(lab.config()).await;
    let (b, ..) = lab.run(lab.config()).await;
    let same = lab
        .call("simulations/compare", json!({"a": a, "b": b}))
        .await;
    assert_eq!(
        same["note"],
        "The setups and seeds are the same, so any difference shows how much results vary with the same mix of people. With another seed they can vary more."
    );
    assert_eq!(same["seeds"], json!({"a": 7, "b": 7}));

    let mut config = lab.config();
    config["factors"][0]["note"] = json!("Coffee is now free on Fridays");
    config["seed"] = json!(8);
    config["stabilityCheck"] = json!(false);
    config["outcomes"][0]["options"] = json!(["Stay", "Leave"]);
    let (c, ..) = lab.run(config).await;
    let other = lab
        .call("simulations/compare", json!({"a": a, "b": c}))
        .await;
    assert_eq!(
        other["factors"],
        json!([{"name": "New price", "a": "4.50", "b": "4.50 (Coffee is now free on Fridays)"}])
    );
    assert_eq!(
        other["otherDifferences"],
        json!(["Outcomes", "First answers asked twice"])
    );
    assert_eq!(other["seeds"], json!({"a": 7, "b": 8}));
    // The endpoint goes on answering "Go elsewhere", which this run does not offer.
    assert_eq!(
        other["note"],
        "More than the factors differ, so the factors alone do not explain the difference. People without a clear answer could explain the difference in the answers to “What will you do?”"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_misspelt_field_is_named() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    for (route, body, field) in [
        (
            "simulations/create",
            json!({"spaceId": lab.space, "name": "x", "config": {"roundz": 3}}),
            "config.roundz",
        ),
        (
            "simulations/create",
            json!({"spaceId": lab.space, "name": "x", "config": {"factors": [{"name": "a"}, {"nam": "b"}]}}),
            "config.factors[1].nam",
        ),
        (
            "providers/update",
            json!({"id": lab.provider, "base_url": "http://x"}),
            "base_url",
        ),
        (
            "providers/test",
            json!({"id": lab.provider, "draft": {"key": common::KEY}}),
            "draft.key",
        ),
        (
            "simulations/posts",
            json!({"id": "x", "agent": "y"}),
            "agent",
        ),
        ("spaces/list", json!({"id": "x"}), "id"),
    ] {
        let error = lab.fail(route, body).await;
        assert_eq!(error.code, ErrorCode::Invalid, "{route}");
        assert_eq!(error.fields.len(), 1, "{error:?}");
        assert_eq!(error.fields[0].field, field, "{route}");
    }
    let error = lab
        .fail(
            "simulations/estimate",
            json!({"config": {"population": {"sise": 3}}}),
        )
        .await;
    assert!(error.message.contains("size, segments") || error.message.contains("segments, size"));
    // Header names are the user's own.
    lab.call(
        "providers/update",
        json!({"id": lab.provider, "headers": {"X-Any": "a"}, "models": null}),
    )
    .await;
}

fn too_long() -> Vec<(&'static str, Value)> {
    let long = |n: usize| "x".repeat(n + 1);
    vec![
        (
            "config.factors[0].name",
            json!({"factors": [{"name": long(120)}]}),
        ),
        (
            "config.factors[0].value",
            json!({"factors": [{"value": long(500)}]}),
        ),
        (
            "config.factors[0].note",
            json!({"factors": [{"note": long(1000)}]}),
        ),
        (
            "config.population.segments[0].name",
            json!({"population": {"segments": [{"name": long(80)}]}}),
        ),
        (
            "config.population.segments[0].description",
            json!({"population": {"segments": [{"description": long(1000)}]}}),
        ),
        (
            "config.outcomes[0].prompt",
            json!({"outcomes": [{"prompt": long(1000)}]}),
        ),
        (
            "config.outcomes[0].options[1]",
            json!({"outcomes": [{"options": ["a", long(200)]}]}),
        ),
        (
            "config.outcomes[0].minLabel",
            json!({"outcomes": [{"kind": "scale", "minLabel": long(100)}]}),
        ),
        (
            "config.outcomes[0].maxLabel",
            json!({"outcomes": [{"kind": "scale", "maxLabel": long(100)}]}),
        ),
        (
            "config.events[0].content",
            json!({"events": [{"content": long(2000)}]}),
        ),
        ("config.model", json!({"model": long(200)})),
        ("config.question", json!({"question": long(2000)})),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn long_texts_are_refused_by_routes_and_typed_methods() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let id = lab.create(json!({})).await;
    for (field, config) in too_long() {
        let error = lab
            .fail(
                "simulations/create",
                json!({"spaceId": lab.space, "name": "x", "config": config}),
            )
            .await;
        assert_eq!(error.fields[0].field, field);
        // The MCP server does not go through the routes.
        let config: SimulationConfig = serde_json::from_value(config).unwrap();
        let created = lab.core.create_simulation(SimulationCreate {
            space_id: lab.space.clone(),
            name: "x".into(),
            config: Some(config.clone()),
            ..SimulationCreate::default()
        });
        assert_eq!(created.unwrap_err().fields[0].field, field);
        let updated = lab.core.update_simulation(SimulationUpdate {
            id: id.clone(),
            config: Some(config.clone()),
            ..SimulationUpdate::default()
        });
        assert_eq!(updated.unwrap_err().fields[0].field, field);
        assert_eq!(
            lab.core.estimate(config).unwrap_err().fields[0].field,
            field
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_external_key_makes_creating_repeatable() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let body = json!({"spaceId": lab.space, "name": "One", "externalKey": " job-1 "});
    let first = lab.call("simulations/create", body.clone()).await;
    assert_eq!(first["externalKey"], "job-1");
    let mut again = body.clone();
    again["name"] = json!("Two");
    let second = lab.call("simulations/create", again).await;
    assert_eq!(
        (&second["id"], &second["name"]),
        (&first["id"], &json!("One"))
    );
    // Without a key every request makes a new one, and a copy does not take the key over.
    lab.create(json!({})).await;
    lab.create(json!({})).await;
    let copy = lab
        .call("simulations/duplicate", json!({"id": first["id"]}))
        .await;
    assert_eq!(copy["externalKey"], Value::Null);
    let list = lab.call("simulations/list", json!({})).await;
    assert_eq!(list.as_array().unwrap().len(), 4);

    for key in ["", "  ", &"k".repeat(129)] {
        let mut body = body.clone();
        body["externalKey"] = json!(key);
        let error = lab.fail("simulations/create", body).await;
        assert_eq!(error.fields[0].field, "externalKey");
    }

    // It survives a restart, and a deleted simulation frees it.
    let other = Core::open(lab.dir.path(), options()).unwrap();
    let found = other.simulation_by_key("job-1").unwrap().unwrap();
    assert_eq!(json!(found.id), first["id"]);
    assert!(other.simulation_by_key("job-2").unwrap().is_none());
    lab.call("simulations/delete", json!({"id": first["id"]}))
        .await;
    assert!(other.simulation_by_key("job-1").unwrap().is_none());
    let new = lab.call("simulations/create", body).await;
    assert_ne!(new["id"], first["id"]);
}

#[test]
fn two_processes_with_one_key_create_one_simulation() {
    let dir = tempfile::tempdir().unwrap();
    let space = Core::open(dir.path(), options())
        .unwrap()
        .create_space(SpaceCreate {
            name: "S".into(),
            description: None,
        })
        .unwrap()
        .id;
    // Each core has its own connection, as a process would.
    let cores: Vec<Arc<Core>> = (0..6)
        .map(|_| Core::open(dir.path(), options()).unwrap())
        .collect();
    for round in 0..10 {
        let start = std::sync::Barrier::new(cores.len());
        let ids: HashSet<String> = std::thread::scope(|scope| {
            let threads: Vec<_> = cores
                .iter()
                .map(|core| {
                    let request = SimulationCreate {
                        space_id: space.clone(),
                        name: "x".into(),
                        config: None,
                        external_key: Some(format!("key-{round}")),
                    };
                    let start = &start;
                    scope.spawn(move || {
                        start.wait();
                        core.create_simulation(request).unwrap().id
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert_eq!(ids.len(), 1);
    }
    assert_eq!(cores[0].simulations(None).unwrap().len(), 10);
}

#[test]
fn loading_the_sample_many_times_at_once_makes_one() {
    let dir = tempfile::tempdir().unwrap();
    let cores: Vec<Arc<Core>> = (0..6)
        .map(|_| Core::open(dir.path(), options()).unwrap())
        .collect();
    let start = std::sync::Barrier::new(cores.len());
    let loaded: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = cores
            .iter()
            .map(|core| {
                let start = &start;
                scope.spawn(move || {
                    start.wait();
                    core.load_sample().unwrap()
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert_eq!(loaded.iter().filter(|l| l.created).count(), 1);
    let ids: HashSet<_> = loaded.iter().map(|l| &l.simulation_id).collect();
    assert_eq!(ids.len(), 1);
    assert_eq!(cores[0].spaces().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_graph_says_where_everyone_stands() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(dir.path(), options()).unwrap();
    let id = core.load_sample().unwrap().simulation_id;
    let graph = send(&core, "simulations/graph", json!({"id": id}))
        .await
        .unwrap();
    let agents = graph["agents"].as_array().unwrap();
    let layout = graph["layout"].as_array().unwrap();
    assert_eq!(layout.len(), 28);
    for (node, agent) in layout.iter().zip(agents) {
        assert_eq!(node["agentId"], agent["id"]);
        for axis in ["x", "y"] {
            assert!((0.0..=1.0).contains(&node[axis].as_f64().unwrap()));
        }
        let followers = graph["follows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["followeeId"] == agent["id"])
            .count();
        assert_eq!(node["followers"], followers);
    }
    // The same on the next call and after a restart.
    let again = send(&core, "simulations/graph", json!({"id": id}))
        .await
        .unwrap();
    assert_eq!(again["layout"], graph["layout"]);
    let other = Core::open(dir.path(), options()).unwrap();
    let again = send(&other, "simulations/graph", json!({"id": id}))
        .await
        .unwrap();
    assert_eq!(again["layout"], graph["layout"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_estimate_says_what_a_run_would_refuse() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let bare = lab
        .call(
            "providers/create",
            json!({"name": "Bare", "kind": "openai", "baseUrl": "http://localhost:1/v1"}),
        )
        .await;
    let broken = lab
        .call(
            "providers/create",
            json!({"name": "Broken", "kind": "openai", "baseUrl": "http://localhost:1/v1",
                   "defaultModel": "m", "headers": {"X-Gateway": "abcd"}}),
        )
        .await;
    let gone = lab
        .call(
            "providers/create",
            json!({"name": "Gone", "kind": "openai", "baseUrl": "http://localhost:1/v1", "defaultModel": "m"}),
        )
        .await;
    lab.call("providers/delete", json!({"id": gone["id"]}))
        .await;
    // The value of a header disappears, as after a restore from a copy.
    let secrets = lab.dir.path().join("secrets.json");
    let text = std::fs::read_to_string(&secrets).unwrap();
    std::fs::write(&secrets, text.replace("\"X-Gateway\"", "\"X-Else\"")).unwrap();

    let with = |changes: Value| {
        let mut config = lab.config();
        for (key, value) in changes.as_object().unwrap() {
            config[key] = value.clone();
        }
        config
    };
    for (config, fields) in [
        (with(json!({})), vec![]),
        (with(json!({"question": ""})), vec!["config.question"]),
        (json!({}), vec!["config.question", "config.providerId"]),
        (
            with(json!({"question": " ", "providerId": bare["id"]})),
            vec!["config.question", "config.model"],
        ),
        (
            with(json!({"providerId": bare["id"], "model": "m"})),
            vec![],
        ),
        (
            with(json!({"providerId": gone["id"]})),
            vec!["config.providerId"],
        ),
        (
            with(json!({"providerId": broken["id"], "rounds": 1})),
            vec!["config.providerId", "config.events[0].round"],
        ),
    ] {
        let sorted = |problems: &Value| -> Vec<Value> {
            let mut list = problems.as_array().unwrap().clone();
            list.sort_by_key(|problem| problem["field"].to_string());
            list
        };
        let id = lab.create(config.clone()).await;
        let typed: SimulationConfig = serde_json::from_value(config.clone()).unwrap();
        let checked = serde_json::to_value(lab.core.check_setup(&typed).unwrap()).unwrap();
        let mut names: Vec<_> = checked
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["field"].as_str().unwrap().to_owned())
            .collect();
        names.sort();
        let mut fields = fields;
        fields.sort_unstable();
        assert_eq!(names, fields);
        for request in [
            json!({"id": id}),
            json!({"config": config}),
            json!({"id": id, "config": config}),
        ] {
            let estimate = lab.call("simulations/estimate", request).await;
            assert_eq!(sorted(&estimate["problems"]), sorted(&checked));
            assert_eq!(estimate["ready"], json!(fields.is_empty()));
            assert!(estimate["calls"].as_u64() > Some(0));
        }
        if fields.is_empty() {
            lab.call("simulations/run", json!({"id": id})).await;
            lab.call("simulations/cancel", json!({"id": id})).await;
        } else {
            let error = lab.fail("simulations/run", json!({"id": id})).await;
            assert_eq!(error.code, ErrorCode::Invalid);
            let refused = serde_json::to_value(&error.fields).unwrap();
            assert_eq!(sorted(&refused), sorted(&checked));
        }
    }
    let error = lab.fail("simulations/estimate", json!({})).await;
    assert_eq!(error.fields[0].field, "config");

    // A damaged keys file is a problem of the endpoint, not of the estimate.
    let id = lab.create(lab.config()).await;
    std::fs::write(&secrets, "{").unwrap();
    let estimate = lab.call("simulations/estimate", json!({"id": id})).await;
    assert_eq!(estimate["problems"][0]["field"], "config.providerId");
    let error = lab.fail("simulations/run", json!({"id": id})).await;
    assert_eq!(error.code, ErrorCode::Storage);
}

#[tokio::test(flavor = "multi_thread")]
async fn texts_around_a_setup_have_limits_too() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let long = |n: usize| "é".repeat(n);
    for (route, base, field, limit) in [
        ("spaces/create", json!({"name": "x"}), "description", 2_000),
        ("spaces/create", json!({}), "name", 80),
        ("spaces/update", json!({"id": lab.space}), "name", 80),
        (
            "spaces/update",
            json!({"id": lab.space}),
            "description",
            2_000,
        ),
        (
            "population/suggest",
            json!({"providerId": lab.provider}),
            "question",
            2_000,
        ),
        (
            "population/suggest",
            json!({"providerId": lab.provider, "question": "Why?"}),
            "context",
            200_000,
        ),
        (
            "population/suggest",
            json!({"providerId": lab.provider, "question": "Why?"}),
            "audience",
            1_000,
        ),
        (
            "population/suggest",
            json!({"providerId": lab.provider, "question": "Why?"}),
            "model",
            200,
        ),
    ] {
        let mut body = base;
        body[field] = json!(long(limit + 1));
        let error = lab.fail(route, body.clone()).await;
        assert_eq!(error.fields[0].field, field, "{route}");
        body[field] = json!(long(limit));
        lab.call(route, body).await;
    }
}

/// A copy names its original by id and by the name it has now, until that is deleted.
#[tokio::test(flavor = "multi_thread")]
async fn a_copy_knows_what_it_was_copied_from() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let first = lab.create(lab.config()).await;
    let look = async |id: &str| {
        let one = lab.call("simulations/get", json!({"id": id})).await;
        let list = lab.call("simulations/list", json!({})).await;
        let row = (list.as_array().unwrap().iter()).find(|row| row["id"] == id);
        assert_eq!(row.unwrap()["copiedFrom"], one["copiedFrom"]);
        one["copiedFrom"].clone()
    };
    assert_eq!(look(&first).await, Value::Null);
    let copy = lab
        .call("simulations/duplicate", json!({"id": first}))
        .await;
    assert_eq!(copy["copiedFrom"], json!({"id": first, "name": "Prices"}));
    let copy = copy["id"].as_str().unwrap();
    let rename = json!({"id": first, "name": "Autumn prices"});
    lab.call("simulations/update", rename).await;
    assert_eq!(
        look(copy).await,
        json!({"id": first, "name": "Autumn prices"})
    );
    lab.call("simulations/delete", json!({"id": first})).await;
    assert_eq!(look(copy).await, Value::Null);
}
