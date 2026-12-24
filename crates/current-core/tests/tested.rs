//! Endpoints without a model or a test: what a test checks then, and what is still missing.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use common::{Fault, HELD_UP, KEY, Lab, options, send};
use current_core::Core;
use serde_json::{Value, json};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate, matchers::any};

/// Takes one key for a chat, and for its list of models too unless that is `open`.
struct Endpoint {
    open: bool,
}

impl Respond for Endpoint {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let given = request.headers.get("authorization");
        let known = given.is_some_and(|key| *key == format!("Bearer {KEY}"));
        let list = request.url.path().ends_with("/models");
        if !(known || list && self.open) {
            return ResponseTemplate::new(401);
        }
        ResponseTemplate::new(200).set_body_json(if list {
            json!({"data": [{"id": "model-a"}]})
        } else {
            json!({"choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}]})
        })
    }
}

struct Setting {
    dir: tempfile::TempDir,
    core: Arc<Core>,
    server: MockServer,
}

impl Setting {
    async fn new(open: bool) -> Self {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(Endpoint { open })
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(dir.path(), options()).unwrap();
        Self { dir, core, server }
    }

    fn draft(&self) -> Value {
        json!({"name": "Home", "kind": "openai", "baseUrl": format!("{}/v1", self.server.uri()), "apiKey": KEY})
    }

    async fn call(&self, route: &str, body: Value) -> Value {
        send(&self.core, route, body).await.unwrap()
    }

    /// Whether a model was asked for anything.
    async fn chatted(&self) -> bool {
        let requests = self.server.received_requests().await.unwrap();
        requests.iter().any(|one| one.method.as_str() == "POST")
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_test_without_a_model_never_picks_one() {
    for open in [false, true] {
        let setting = Setting::new(open).await;
        // The first of a list would be a choice nobody made.
        let mut draft = setting.draft();
        draft["models"] = json!(["model-a"]);
        let test = setting
            .call("providers/test", json!({"draft": draft}))
            .await;
        assert_eq!((&test["ok"], &test["model"]), (&json!(true), &json!("")));
        assert_eq!(test["keyChecked"], !open);
        assert!(!setting.chatted().await);

        let saved = setting.call("providers/create", draft).await;
        assert_eq!(saved["defaultModel"], "");
        // A key that nobody checked is no reason to call it tested.
        let missing = if open {
            json!(["test", "model"])
        } else {
            json!(["model"])
        };
        assert_eq!(saved["missing"], missing);
        assert_eq!(saved["testedAt"].is_null(), open);

        let probe = json!({"id": saved["id"], "model": "model-a"});
        let test = setting.call("providers/test", probe).await;
        assert_eq!(
            (&test["ok"], &test["keyChecked"]),
            (&json!(true), &Value::Null)
        );
        assert!(setting.chatted().await);
        let list = setting.call("providers/list", json!({})).await;
        assert_eq!(list[0]["missing"], json!(["model"]));
        assert_eq!(list[0]["defaultModel"], "");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_endpoint_without_a_list_says_so_when_there_is_no_model() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(dir.path(), options()).unwrap();
    let draft = json!({"kind": "openai", "baseUrl": server.uri()});
    let test = send(&core, "providers/test", json!({"draft": draft}))
        .await
        .unwrap();
    assert_eq!(test["ok"], false);
    assert_eq!(
        test["error"],
        "This endpoint does not list its models. Check the base URL, or type the model name."
    );
}

/// A run that got answers is as good as a test, for the settings it ran with and no others.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_got_answers_counts_as_a_test() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let look = async || lab.call("providers/list", json!({})).await[0].clone();
    let change = async |body: Value| {
        let mut body = body;
        body["id"] = json!(lab.provider);
        lab.call("providers/update", body).await
    };
    let steps = |provider: &Value| provider["missing"].to_string();
    assert!(steps(&look().await).contains("test"));
    let (_, state, _) = lab.run(lab.config()).await;
    assert_eq!(state["status"], "completed");
    let tested = look().await;
    assert!(tested["testedAt"].is_string() && !steps(&tested).contains("test"));
    // A later run leaves the date alone.
    lab.run(lab.config()).await;
    assert_eq!(look().await["testedAt"], tested["testedAt"]);

    // The settings change while a run is under way, so it says nothing about the new ones.
    let changed = change(json!({"headers": {"X-Team": "red"}})).await;
    assert_eq!(changed["testedAt"], Value::Null);
    let id = lab.create(lab.config()).await;
    lab.call("simulations/run", json!({"id": id})).await;
    change(json!({"headers": {"X-Team": "blue"}})).await;
    assert_eq!(lab.wait(&id).await["status"], "completed");
    assert_eq!(look().await["testedAt"], Value::Null);
    // The ones it ran with count when they come back.
    let back = change(json!({"headers": {"X-Team": "red"}})).await;
    assert!(back["testedAt"].is_string());

    // No answers prove nothing, and a rejected key takes the proof back.
    lab.server.reset().await;
    for (status, still) in [(400, true), (401, false)] {
        let mock = Mock::given(any()).respond_with(ResponseTemplate::new(status));
        let mock = mock.mount_as_scoped(&lab.server).await;
        let (_, state, _) = lab.run(lab.config()).await;
        assert_eq!(state["status"], "failed", "{state}");
        assert_eq!(look().await["testedAt"].is_string(), still, "{status}");
        drop(mock);
    }
}

/// What was learned last about the settings counts. A run knows only how they were when it
/// started, and its answers may be older than a test that somebody made meanwhile.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_does_not_undo_a_test_made_meanwhile() {
    // Whether the endpoint passed a test before the run. Then each test made during the run, and
    // whether it finds the key rejected. The third is by another process, which this one hears
    // of only from the database. The last leaves nothing in the database that shows it.
    for (tested, tests, elsewhere) in [
        (true, vec![false], false),
        (true, vec![true], false),
        (true, vec![true], true),
        (true, vec![true, false], false),
        (false, vec![true], false),
    ] {
        let rejects = Arc::new(AtomicBool::new(false));
        let lab = Lab::scripted({
            let rejects = Arc::clone(&rejects);
            move |ask, reply| {
                if ask.user.contains("research reports") || ask.system.contains("research reports")
                {
                    return json!({"heldMs": 1_500});
                }
                match rejects.load(Ordering::SeqCst) {
                    true => json!({"status": 401}),
                    false => reply,
                }
            }
        })
        .await;
        let other = Core::open(lab.dir.path(), options()).unwrap();
        let test = async |core: &Arc<Core>| {
            let body = json!({"id": lab.provider, "model": "m"});
            send(core, "providers/test", body).await.unwrap()["ok"].clone()
        };
        let look = async || lab.call("providers/list", json!({})).await[0]["testedAt"].clone();
        if tested {
            assert_eq!(test(&lab.core).await, true);
        }
        let before = look().await;
        assert_eq!(before.is_string(), tested);
        let id = lab.create(lab.config()).await;
        lab.call("simulations/run", json!({"id": id})).await;
        let begun = Instant::now();
        while lab.call("simulations/progress", json!({"id": id})).await["progress"]["phase"]
            != "report"
        {
            assert!(begun.elapsed() < HELD_UP);
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        for rejected in &tests {
            rejects.store(*rejected, Ordering::SeqCst);
            let core = if elsewhere { &other } else { &lab.core };
            assert_eq!(test(core).await, !rejected);
        }
        let learned = look().await;
        assert_eq!(learned != before, tested);
        assert_eq!(lab.wait(&id).await["status"], "completed");
        let case = format!("tested: {tested}, {tests:?}, elsewhere: {elsewhere}");
        assert_eq!(look().await, learned, "{case}");
    }
}

/// A test counts for the settings it was made with, whether they were saved before or after.
#[tokio::test(flavor = "multi_thread")]
async fn a_test_counts_until_the_settings_change() {
    let setting = Setting::new(false).await;
    let untested = setting.call("providers/create", setting.draft()).await;
    assert_eq!(untested["missing"], json!(["test", "model"]));
    let id = untested["id"].clone();
    let change = async |body: Value| {
        let mut body = body;
        body["id"] = id.clone();
        setting.call("providers/update", body).await
    };
    let test = async |body: Value| {
        let mut body = body;
        body["id"] = id.clone();
        setting.call("providers/test", body).await
    };
    let look = async || setting.call("providers/list", json!({})).await[0].clone();

    assert_eq!(test(json!({})).await["ok"], true);
    let at = look().await["testedAt"].clone();
    assert!(at.is_string());
    // These say nothing about whether it answers.
    let body = json!({"name": "Work", "timeoutSecs": 30, "models": ["m"], "defaultModel": "m"});
    let kept = change(body).await;
    assert_eq!((&kept["testedAt"], &kept["missing"]), (&at, &json!([])));

    for body in [
        json!({"kind": "anthropic"}),
        json!({"baseUrl": format!("{}/v2", setting.server.uri())}),
        json!({"apiKey": "another one"}),
        json!({"apiKey": ""}),
        json!({"headers": {"X-Team": "red"}}),
        json!({"headers": {"X-Title": "Red"}}),
        json!({"apiKeyEnv": "NO_SUCH_VARIABLE"}),
    ] {
        let changed = change(body.clone()).await;
        assert_eq!(changed["testedAt"], Value::Null, "{body}");
        assert_eq!(changed["missing"], json!(["test"]), "{body}");
        // Back to what passed. That still counts.
        let mut back = setting.draft();
        back["headers"] = json!({});
        back["apiKeyEnv"] = json!("");
        assert!(change(back).await["testedAt"].is_string(), "{body}");
    }

    // Tried in the form, then saved.
    let draft = json!({"headers": {"X-Team": "blue"}});
    assert_eq!(test(json!({"draft": draft})).await["ok"], true);
    assert_eq!(look().await["headers"], json!({}));
    assert!(change(draft).await["testedAt"].is_string());

    // The key is taken back.
    setting.server.reset().await;
    let refused = ResponseTemplate::new(401);
    let refuse = Mock::given(any()).respond_with(refused);
    refuse.mount(&setting.server).await;
    assert_eq!(test(json!({})).await["errorReason"], "key_rejected");
    assert_eq!(look().await["missing"], json!(["test"]));

    // What passed is not written down anywhere, and neither is the key.
    for file in std::fs::read_dir(setting.dir.path()).unwrap() {
        let path = file.unwrap().path();
        if path.file_name().unwrap() != "secrets.json" && path.is_file() {
            let text = std::fs::read(&path).unwrap();
            let found = text.windows(KEY.len()).any(|part| part == KEY.as_bytes());
            assert!(!found, "{}", path.display());
        }
    }
}
