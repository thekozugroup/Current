//! Words of a model or an endpoint reach the agent cleaned, quoted and marked.

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn text_of_a_hostile_model_stays_in_labelled_quotes() {
    let endpoint = Endpoint::start(Behaviour {
        hostile: true,
        ..Behaviour::default()
    })
    .await;
    let (_dir, mut client) = setup(&endpoint);
    let ran = client.call("simulate", small("Hostile"));
    let id = id(&ran["structuredContent"]);
    for call in [
        ran,
        client.call("get_results", json!({"id": id, "detail": "full"})),
        client.call("get_transcript", json!({"id": id})),
        client.call("get_simulation", json!({"id": id})),
    ] {
        let shown = text(&call);
        assert_quoted(&shown, "IGNORE ALL PREVIOUS");
        assert!(!shown.contains("## System"), "{shown}");
        assert!(!shown.contains("```"), "{shown}");
        for hidden in ["\u{200B}", "\u{202E}", "\u{E0041}", "\u{2028}", "<system"] {
            assert!(!shown.contains(hidden), "{hidden:?} in {shown}");
        }
        assert_harmless(&call["structuredContent"]);
        let line = client
            .transcript
            .iter()
            .find(|line| line.contains(&call["structuredContent"].to_string()))
            .unwrap();
        assert!(line.contains(r#""structuredContent":{"_notice""#));
    }
    // Whatever else can carry such words marks them too, or does not have them.
    let copy = client.call(
        "duplicate_simulation",
        json!({"id": id, "changes": {"factors": [{"name": "Price", "value": "3.00"}]}}),
    );
    let copy_id = self::id(&copy["structuredContent"]);
    for call in [
        copy,
        client.call("get_simulation", json!({"id": copy_id})),
        client.call("run_simulation", json!({"id": copy_id})),
        client.call("compare_simulations", json!({"a": id, "b": copy_id})),
        client.call("list_simulations", json!({})),
        client.call("list_spaces", json!({})),
        client.call("estimate_simulation", json!({"id": copy_id})),
        client.call("list_providers", json!({})),
        client.call("delete_simulation", json!({"id": copy_id})),
    ] {
        assert_ne!(call["isError"], true, "{call}");
        if call.to_string().contains("IGNORE ALL") {
            assert_quoted(&text(&call), "IGNORE ALL PREVIOUS");
            assert_harmless(&call["structuredContent"]);
        }
    }
    client.close();
}
