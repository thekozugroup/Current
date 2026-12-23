//! Routes that need no run: records, validation, providers and the sample.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Fault, KEY, Lab, send};
use current_core::{Core, CoreOptions, ErrorCode, ErrorReason};
use serde_json::{Value, json};

fn fields(error: &current_core::ApiError) -> Vec<&str> {
    error.fields.iter().map(|f| f.field.as_str()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn spaces_and_simulations_can_be_managed() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let blank = lab.fail("spaces/create", json!({"name": "  "})).await;
    assert_eq!(
        (blank.code, fields(&blank)),
        (ErrorCode::Invalid, vec!["name"])
    );
    let missing = lab.fail("spaces/create", json!({})).await;
    assert_eq!(fields(&missing), ["name"]);

    let second = lab.call("spaces/create", json!({"name": " Second "})).await;
    assert_eq!(second["name"], "Second");
    lab.call(
        "spaces/update",
        json!({"id": second["id"], "description": "Notes"}),
    )
    .await;
    let spaces = lab.call("spaces/list", json!({})).await;
    assert_eq!(spaces.as_array().unwrap().len(), 2);
    assert_eq!(
        (&spaces[1]["name"], &spaces[1]["description"]),
        (&json!("Second"), &json!("Notes"))
    );
    // Whoever changes only the name keeps the notes.
    let rename = json!({"id": second["id"], "name": "Renamed"});
    lab.call("spaces/update", rename).await;
    let spaces = lab.call("spaces/list", json!({})).await;
    assert_eq!(
        (&spaces[1]["name"], &spaces[1]["description"]),
        (&json!("Renamed"), &json!("Notes"))
    );

    let id = lab.create(json!({"question": "Why?"})).await;
    let moved = lab
        .call(
            "simulations/update",
            json!({"id": id, "name": "Other", "spaceId": second["id"]}),
        )
        .await;
    assert_eq!(
        (&moved["name"], &moved["config"]["question"]),
        (&json!("Other"), &json!("Why?"))
    );
    let here = lab
        .call("simulations/list", json!({"spaceId": lab.space}))
        .await;
    assert_eq!(here, json!([]));
    let there = lab
        .call("simulations/list", json!({"spaceId": second["id"]}))
        .await;
    assert_eq!(there[0]["name"], "Other");

    let error = lab.fail("simulations/run", json!({"id": id})).await;
    assert_eq!(fields(&error), ["config.providerId"]);
    let error = lab
        .fail(
            "simulations/create",
            json!({"spaceId": lab.space, "name": "x", "config": {"rounds": 99}}),
        )
        .await;
    assert_eq!(fields(&error), ["config.rounds"]);
    let error = lab
        .fail(
            "simulations/create",
            json!({"spaceId": "nope", "name": "x"}),
        )
        .await;
    assert_eq!(error.code, ErrorCode::NotFound);

    lab.call("spaces/delete", json!({"id": second["id"]})).await;
    assert_eq!(
        lab.fail("simulations/get", json!({"id": id})).await.code,
        ErrorCode::NotFound
    );
    assert_eq!(lab.fail("nope", json!({})).await.code, ErrorCode::NotFound);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_statement_nobody_wrote_goes_with_its_question() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let mine = json!({"question": "Old?", "proposition": "The old thing is good."});
    let id = lab.create(mine).await;
    let config = json!({"question": "New?", "proposition": "The old thing is good."});
    let ask = json!({"id": id, "config": config});
    let warnings = |estimate: &Value| estimate["warnings"].as_array().unwrap().clone();
    // The estimate says that the words may no longer fit, before saving and after.
    let before = lab.call("simulations/estimate", ask.clone()).await;
    let kept = lab.call("simulations/update", ask).await;
    assert_eq!(kept["config"]["proposition"], "The old thing is good.");
    let after = lab.call("simulations/estimate", json!({"id": id})).await;
    for estimate in [before, after] {
        let list = warnings(&estimate);
        assert_eq!(list.len(), 1, "{list:?}");
        assert!(list[0].as_str().unwrap().contains("another question"));
    }
    // New words are for the new question.
    let config = json!({"question": "New?", "proposition": "The new thing is good."});
    lab.call("simulations/update", json!({"id": id, "config": config}))
        .await;
    let settled = lab.call("simulations/estimate", json!({"id": id})).await;
    assert!(warnings(&settled).is_empty());

    // A copy carries the statement that the model wrote for the first run.
    let (first, ..) = lab.run(lab.config()).await;
    let copy = lab
        .call("simulations/duplicate", json!({"id": first}))
        .await;
    let mut config = copy["config"].clone();
    assert_eq!(config["proposition"], "The cafe should raise prices.");
    config["question"] = json!("Something else?");
    let update = json!({"id": copy["id"], "config": config});
    let dropped = lab.call("simulations/update", update).await;
    assert_eq!(dropped["config"]["proposition"], "");
}

#[tokio::test(flavor = "multi_thread")]
async fn provider_secrets_go_in_and_never_come_out() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let id = &lab.provider;
    let list = lab.call("providers/list", json!({})).await;
    assert_eq!(list[0]["keySource"], "stored");
    assert!(list[0].get("apiKey").is_none());

    // Header values are hidden, whatever the name, and can be kept.
    let updated = lab
        .call(
            "providers/update",
            json!({"id": id, "headers": {"X-Api-Token": KEY, "X-Title": "Cafe"}}),
        )
        .await;
    assert_eq!(
        updated["headers"],
        json!({"X-Api-Token": "[hidden]", "X-Title": "Cafe"})
    );
    assert_eq!(updated["keySource"], "stored");
    let kept = lab
        .call(
            "providers/update",
            json!({"id": id, "headers": {"X-Api-Token": "[hidden]"}}),
        )
        .await;
    assert_eq!(kept["headers"], json!({"X-Api-Token": "[hidden]"}));
    lab.call("providers/test", json!({"id": id})).await;
    let requests = lab.server.received_requests().await.unwrap();
    assert_eq!(requests.last().unwrap().headers["x-api-token"], KEY);
    let error = lab
        .fail(
            "providers/update",
            json!({"id": id, "headers": {"Other-Secret": "[hidden]"}}),
        )
        .await;
    assert_eq!(fields(&error), ["headers"]);

    // A body that does not parse must not be quoted back.
    let error = lab
        .fail("providers/update", json!({"id": id, "timeoutSecs": KEY}))
        .await;
    assert_eq!(error.code, ErrorCode::Invalid);

    let cleared = lab
        .call("providers/update", json!({"id": id, "apiKey": ""}))
        .await;
    assert_eq!(cleared["keySource"], "none");
    lab.call("providers/delete", json!({"id": id})).await;
    let file = std::fs::read_to_string(lab.dir.path().join("secrets.json")).unwrap();
    assert!(!file.contains(KEY));
}

#[tokio::test(flavor = "multi_thread")]
async fn endpoints_can_be_tried_before_saving() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let base = format!("{}/v1/", lab.server.uri());
    let draft = json!({"kind": "openai", "baseUrl": base, "apiKey": KEY});
    let test = lab.call("providers/test", json!({"draft": draft})).await;
    assert_eq!(
        (&test["ok"], &test["model"], &test["error"]),
        (&json!(true), &json!("model-a"), &Value::Null)
    );
    let models = lab.call("providers/models", json!({"draft": draft})).await;
    assert_eq!(models["models"], json!(["model-a", "model-b"]));
    // Unsaved changes on top of a saved provider, which keeps its key.
    let wrong = json!({"id": lab.provider, "draft": {"baseUrl": "http://127.0.0.1:9"},
                       "sendKeyTo": "127.0.0.1:9"});
    let test = lab.call("providers/test", wrong).await;
    assert_eq!(test["ok"], false);
    assert!(
        test["error"]
            .as_str()
            .unwrap()
            .ends_with("Check that it is running and that the base URL is right.")
    );
    // The reason is for somebody who helps, not part of the sentence.
    let record = std::fs::read_to_string(lab.dir.path().join("current.log")).unwrap();
    assert!(record.contains("testing an endpoint: "), "{record}");
    assert!(record.contains("refused"), "{record}");
    let error = lab
        .fail(
            "providers/test",
            json!({"draft": {"kind": "openai", "baseUrl": "localhost"}}),
        )
        .await;
    assert_eq!(fields(&error), ["baseUrl"]);
    assert!(
        lab.call("providers/presets", json!({}))
            .await
            .as_array()
            .unwrap()
            .len()
            >= 8
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn segments_can_be_suggested() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let body = json!({"question": "Raise prices?", "providerId": lab.provider});
    let segments = lab.call("population/suggest", body).await["segments"].clone();
    assert_eq!(
        (&segments[0]["share"], &segments[1]["share"]),
        (&json!(67.0), &json!(33.0))
    );
    assert!(segments[0]["id"].as_str().is_some_and(|id| !id.is_empty()));
    let error = lab
        .fail(
            "population/suggest",
            json!({"question": "", "providerId": lab.provider}),
        )
        .await;
    assert_eq!(fields(&error), ["question"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sample_works_everywhere_a_run_does() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(dir.path(), CoreOptions::default()).unwrap();
    assert_eq!(
        send(&core, "app/info", json!({})).await.unwrap()["empty"],
        true
    );
    let loaded = send(&core, "app/sample/load", json!({})).await.unwrap();
    let again = send(&core, "app/sample/load", json!({})).await.unwrap();
    assert_eq!(
        (&again["created"], &again["simulationId"]),
        (&json!(false), &loaded["simulationId"])
    );
    assert_eq!(
        send(&core, "app/info", json!({})).await.unwrap()["empty"],
        false
    );

    let id = json!({"id": loaded["simulationId"]});
    let results = send(&core, "simulations/results", id.clone())
        .await
        .unwrap();
    let support = |round: usize| {
        results["opinion"][round]["bands"]["support"]["count"]
            .as_u64()
            .unwrap()
    };
    assert!(support(3) >= support(2) + 5);
    let graph = send(&core, "simulations/graph", id.clone()).await.unwrap();
    assert_eq!(graph["frames"].as_array().unwrap().len(), 8);
    let mut export = id.clone();
    export["format"] = json!("markdown");
    let file = send(&core, "simulations/export", export).await.unwrap();
    assert!(
        file["content"]
            .as_str()
            .unwrap()
            .contains("| Support | 16 of 28 (57%) |")
    );

    // The copy is a draft that needs a provider before it can run.
    let copy = send(&core, "simulations/duplicate", id).await.unwrap();
    assert_eq!(
        (&copy["status"], &copy["sample"]),
        (&json!("draft"), &json!(false))
    );
}

/// What the contract calls required is asked for by name, not looked up as an empty id.
#[tokio::test(flavor = "multi_thread")]
async fn what_is_required_is_named_when_it_is_missing() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    for (route, body, field) in [
        ("simulations/get", json!({}), "id"),
        ("simulations/posts", json!({"limit": 5}), "id"),
        (
            "population/suggest",
            json!({"question": "Why?"}),
            "providerId",
        ),
        (
            "population/suggest",
            json!({"providerId": lab.provider}),
            "question",
        ),
    ] {
        let error = lab.fail(route, body).await;
        assert_eq!(error.code, ErrorCode::Invalid, "{route}");
        assert_eq!(fields(&error), [field], "{route}");
        assert_eq!(error.message, format!("“{field}” is required."));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_is_made_once_for_a_key() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let id = lab.create(lab.config()).await;
    let request = json!({"id": id, "name": "Variant", "externalKey": " v2 "});
    let copy = lab.call("simulations/duplicate", request.clone()).await;
    assert_eq!(
        (&copy["name"], &copy["externalKey"]),
        (&json!("Variant"), &json!("v2"))
    );
    assert_eq!(
        lab.call("simulations/duplicate", request.clone()).await["id"],
        copy["id"]
    );
    // The answer may have been lost while somebody deleted the original.
    lab.call("simulations/delete", json!({"id": id})).await;
    assert_eq!(
        lab.call("simulations/duplicate", request).await["id"],
        copy["id"]
    );
    // Keys are the same kind everywhere: another way to make a simulation finds it too.
    let create = json!({"spaceId": lab.space, "name": "New", "externalKey": "v2"});
    assert_eq!(
        lab.call("simulations/create", create).await["id"],
        copy["id"]
    );
    let list = lab.call("simulations/list", json!({})).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    for wrong in ["", " ", &"x".repeat(129)] {
        let body = json!({"id": copy["id"], "externalKey": wrong});
        let error = lab.fail("simulations/duplicate", body).await;
        assert_eq!(fields(&error), ["externalKey"]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_in_place_of_a_model_is_refused_and_forgotten() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let key = format!("sk-proj-{}", "a1B2c3D4e5F6".repeat(4));
    let config = json!({"model": key});
    let id = lab.create(json!({})).await;
    for (route, body, field) in [
        (
            "simulations/create",
            json!({"spaceId": lab.space, "name": "x", "config": config}),
            "config.model",
        ),
        (
            "simulations/update",
            json!({"id": id, "config": config}),
            "config.model",
        ),
        (
            "simulations/estimate",
            json!({"config": config}),
            "config.model",
        ),
        (
            "providers/test",
            json!({"id": lab.provider, "model": key}),
            "model",
        ),
        (
            "population/suggest",
            json!({"providerId": lab.provider, "question": "Why?", "model": key}),
            "model",
        ),
    ] {
        let error = lab.fail(route, body).await;
        assert_eq!(fields(&error), [field], "{route}");
        assert_eq!(error.reason, Some(ErrorReason::LooksLikeKey), "{route}");
        assert!(!format!("{error:?}").contains(&key), "{route}");
    }
    // The id of a deployment stays allowed.
    let config = json!({"model": "0123456789abcdef0123456789abcdef"});
    lab.call("simulations/update", json!({"id": id, "config": config}))
        .await;
}
