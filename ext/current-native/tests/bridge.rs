//! Goes through the bridge to the real core, with a data folder of its own.
//!
//! One test, as the core opens its data folder once per process.

use current_native::Current;
use serde_json::{Value, json};

async fn ask(route: &str, body: Value) -> Result<Value, Value> {
    let parse = |text: String| serde_json::from_str(&text).expect("the bridge speaks JSON");
    Current::request(route.to_owned(), body.to_string())
        .await
        .map(parse)
        .map_err(parse)
}

#[tokio::test(flavor = "current_thread")]
async fn answers_come_from_the_core_and_errors_arrive_whole() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    // SAFETY: nothing else runs in this process yet: it is its only test, before the first request.
    unsafe { std::env::set_var("CURRENT_DATA_DIR", folder.path()) };

    let info = ask("app/info", json!({})).await.expect("app/info");
    assert_eq!(info["dataDir"], json!(folder.path()));
    assert_eq!(info["empty"], json!(true));

    let sample = ask("app/sample/load", json!({})).await.expect("the sample");
    let id = &sample["simulationId"];

    let spaces = ask("spaces/list", json!({})).await.expect("spaces");
    assert_eq!(spaces[0]["id"], sample["spaceId"]);
    let simulations = ask("simulations/list", json!({}))
        .await
        .expect("simulations");
    assert_eq!(simulations[0]["id"], *id);
    let results = ask("simulations/results", json!({ "id": id }))
        .await
        .expect("results");
    assert!(results.is_object());

    let missing = ask("simulations/get", json!({ "id": "missing" }))
        .await
        .expect_err("no such id");
    assert_eq!(missing["code"], "not_found");
    let invalid = ask("spaces/create", json!({ "name": "" }))
        .await
        .expect_err("no name");
    assert_eq!(invalid["code"], "invalid");
    assert_eq!(invalid["fields"][0]["field"], "name");
    let route = ask("nothing/here", json!({}))
        .await
        .expect_err("no such route");
    assert_eq!(route["code"], "not_found");
}
