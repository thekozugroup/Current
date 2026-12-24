//! A pretend model endpoint that speaks both protocols, and helpers to drive routes.
#![allow(dead_code)]

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use current_core::{ApiError, Core, CoreOptions, providers::RetryPolicy};
use serde_json::{Value, json};
use tempfile::TempDir;
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate, matchers::any};

/// The key every test provider uses. No reply may ever contain it.
pub const KEY: &str = "sk-test-do-not-leak-4242";

/// Whatever must not wait in a test would wait longer than this if it did: for a held database
/// or lock it is 10 s, for the pauses and replies here at least 40 s. Anything shorter passes,
/// because a busy machine can take seconds for nothing.
pub const HELD_UP: Duration = Duration::from_secs(9);

/// What the endpoint gets wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    None,
    /// First replies are wrapped in prose and fences, or cut off.
    Messy,
    /// Rejects `response_format`.
    NoJsonMode,
    /// Rejects `temperature` and `output_config`.
    NoSampling,
    /// Every third request is told to come back, but none twice.
    Busy,
    /// Always a server error.
    Down,
    /// Always an error that quotes the key.
    BadKey,
    /// Talks nonsense for one agent.
    OneOddAgent,
    /// Never manages themes or the report.
    NoAnalysis,
}

/// What a scripted test sees of a request.
pub struct Ask<'a> {
    pub system: &'a str,
    pub user: &'a str,
    /// The first reply was not good enough.
    pub again: bool,
}

/// Changes the usual reply. A string is sent as it is, and `{"status": 500}` is an error,
/// with `"retryAfter"` for the header of that name.
pub type Script = Arc<dyn Fn(&Ask<'_>, Value) -> Value + Send + Sync>;

#[derive(Clone)]
pub struct Model {
    fault: Fault,
    script: Option<Script>,
    delay: Duration,
    count: Arc<AtomicUsize>,
    pub seen: Arc<Mutex<Vec<Value>>>,
}

fn after<'a>(text: &'a str, start: &str) -> &'a str {
    text.split_once(start).map_or("", |(_, rest)| rest)
}

/// Turns `person-007` style numbers in names into a stable opinion.
fn persona(system: &str) -> usize {
    let name = after(system, "You are ").split(',').next().unwrap_or("");
    name.bytes().map(usize::from).sum()
}

fn wants_keys(user: &str, prefix: char) -> usize {
    user.lines()
        .filter(|line| {
            line.strip_prefix(prefix)
                .and_then(|rest| rest.split_once([':', ' ']))
                .is_some_and(|(number, _)| number.parse::<usize>().is_ok())
        })
        .count()
}

const STANCES: [&str; 5] = [
    "strongly oppose",
    "oppose",
    "neutral",
    "support",
    "strongly support",
];

fn answer(system: &str, user: &str) -> Value {
    if system.contains("briefing notes") {
        return json!({"brief": "The cafe raises prices.", "proposition": "The cafe should raise prices."});
    }
    if system.contains("descriptions of ordinary people") {
        let people: Vec<Value> = user
            .lines()
            .filter(|line| line.contains("First name starts with"))
            .enumerate()
            .map(|(i, line)| {
                let initial = after(line, "starts with ").chars().next().unwrap_or('A');
                let mark = line.len() * 7 + i;
                json!({"n": i + 1, "name": format!("{initial}na Test{mark}"), "age": 30 + i,
                       "occupation": "Clerk", "location": "Town", "bio": "Drinks coffee daily."})
            })
            .collect();
        return json!({"people": people});
    }
    let me = persona(system);
    if user.contains("in private") {
        let shift = if user.contains("Now answer in private") {
            1
        } else {
            0
        };
        let mut reply = json!({
            "opinion": format!("As person {me} I have a view on the price of coffee."),
            "stance": STANCES[(me % 4) + shift],
            "sentiment": "mixed", "emotion": "curious", "confidence": "high"
        });
        for line in user.lines() {
            let Some((key, rest)) = line
                .strip_prefix("- \"q")
                .and_then(|l| l.split_once("\": "))
            else {
                continue;
            };
            reply[format!("q{key}")] = if rest.contains("Copy one of") {
                json!(if me.is_multiple_of(3) {
                    "Go elsewhere"
                } else {
                    "Stay"
                })
            } else if rest.contains("A number from") {
                json!(me % 11)
            } else {
                json!("Smaller cups at the old price.")
            };
        }
        return reply;
    }
    if user.contains("Do the one thing") {
        let feed = wants_keys(user, 'p');
        let action = ["post", "reply", "agree", "disagree", "pass"][(me + user.len()) % 5];
        let marked = matches!(action, "reply" | "agree" | "disagree") && feed > 0;
        return json!({
            "thought": "Hm.", "action": action,
            "target": if marked { "p1" } else { "" },
            "text": if matches!(action, "post" | "reply") { format!("Person {me} adds point {}.", user.len()) } else { String::new() },
            "stance": STANCES[me % 5], "reason": "The news about refills.",
            "sentiment": "positive", "emotion": "hopeful"
        });
    }
    if user.contains("main topics") {
        return json!({"themes": [
            {"title": "Price of coffee", "summary": "People talk about the price."},
            {"title": "Refills", "summary": "People like refills."}
        ]});
    }
    if user.contains("For every post") {
        let posts = wants_keys(user, 'p');
        return Value::Object(
            (1..=posts)
                .map(|i| (format!("p{i}"), json!(i % 3)))
                .collect(),
        );
    }
    if user.contains("People were asked") {
        let answers: Vec<String> = (1..=wants_keys(user, 'a'))
            .map(|i| format!("a{i}"))
            .collect();
        return json!({"groups": [{"label": "Smaller cups", "answers": answers}]});
    }
    if system.contains("research reports") {
        return json!({
            "headline": "Most of the simulated group would stay",
            "summary": "They grumbled about the price but liked the refills.",
            "findings": [{"title": "Refills helped", "detail": "Several mentioned them.", "evidence": ["p1", "p99"]}],
            "risks": ["Some would leave."], "recommendations": ["Ask real guests."],
            "confidenceNote": "A small run."
        });
    }
    if system.contains("balanced studies") {
        return json!({"segments": [
            {"name": "Daily guests", "description": "Come every day.", "share": 2},
            {"name": "Tourists", "description": "Come once.", "share": 1}
        ]});
    }
    json!("ok")
}

impl Model {
    fn error(status: u16, message: &str) -> ResponseTemplate {
        ResponseTemplate::new(status).set_body_json(json!({"error": {"message": message}}))
    }
}

impl Respond for Model {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let openai = request.headers.contains_key("authorization");
        let anthropic = request.headers.contains_key("x-api-key");
        match self.fault {
            Fault::Down => return Self::error(500, "The model crashed"),
            Fault::BadKey => {
                return Self::error(401, &format!("Incorrect API key provided: {KEY}"));
            }
            _ => {}
        }
        if !openai && !anthropic {
            return Self::error(401, "No key");
        }
        if request.url.path().ends_with("/models") {
            return ResponseTemplate::new(200)
                .set_body_json(json!({"data": [{"id": "model-b"}, {"id": "model-a"}]}));
        }
        let body: Value = request.body_json().unwrap();
        let again = {
            let mut seen = self.seen.lock().unwrap();
            let again = seen.contains(&body);
            seen.push(body.clone());
            again
        };
        let number = self.count.fetch_add(1, Ordering::SeqCst);
        let messages = body["messages"].as_array().unwrap();
        let system = body["system"]
            .as_str()
            .or(messages[0]["content"].as_str())
            .unwrap_or("")
            .to_owned();
        let user = messages
            .iter()
            .find(|m| m["role"] == "user")
            .and_then(|m| m["content"].as_str())
            .unwrap_or("")
            .to_owned();
        let repairing = messages.iter().any(|m| m["role"] == "assistant");

        match self.fault {
            Fault::NoJsonMode if body.get("response_format").is_some() => {
                return Self::error(400, "response_format is not supported by this model");
            }
            Fault::NoSampling
                if body.get("temperature").is_some() || body.get("output_config").is_some() =>
            {
                let field = if body.get("temperature").is_some() {
                    "temperature"
                } else {
                    "output_config"
                };
                return Self::error(400, &format!("{field}: this field is not supported"));
            }
            Fault::Busy if number.is_multiple_of(3) && !again => {
                return Self::error(429, "Slow down").insert_header("retry-after", "0");
            }
            _ => {}
        }

        let mut reply = answer(&system, &user);
        if let Some(script) = &self.script {
            let ask = Ask {
                system: &system,
                user: &user,
                again: repairing,
            };
            reply = script(&ask, reply);
            if let Some(status) = reply["status"].as_u64() {
                let error = Self::error(status as u16, "Scripted failure");
                return match reply["retryAfter"].as_str() {
                    Some(wait) => error.insert_header("retry-after", wait),
                    None => error,
                };
            }
        }
        // A script can hold back the reply it gives as `text`.
        let held = reply["heldMs"].as_u64().map(Duration::from_millis);
        if held.is_some() {
            reply = reply["text"].take();
        }
        let mut text = match reply {
            Value::String(text) => text,
            other => other.to_string(),
        };
        match self.fault {
            Fault::Messy if !repairing => {
                text = match number % 4 {
                    0 => format!("Sure, here it is:\n```json\n{text}\n```\nHope that helps."),
                    1 => format!("<think>{{\"stance\": \"no\"}}</think>{text}"),
                    2 => text.replacen("}", ",}", 1),
                    _ => text[..text.len() / 3].to_owned(),
                };
            }
            Fault::OneOddAgent if user.contains("in private") || user.contains("Do the one") => {
                let first = self.first_agent(&system);
                if first {
                    text = "I would rather not.".to_owned();
                }
            }
            Fault::NoAnalysis if user.contains("main topics") || system.contains("research") => {
                text = "No.".to_owned();
            }
            _ => {}
        }
        let reply = if anthropic {
            json!({"content": [{"type": "text", "text": text}], "stop_reason": "end_turn",
                   "usage": {"input_tokens": 100, "output_tokens": 20}})
        } else {
            json!({"choices": [{"message": {"role": "assistant", "content": text}, "finish_reason": "stop"}],
                   "usage": {"prompt_tokens": 100, "completion_tokens": 20}})
        };
        ResponseTemplate::new(200)
            .set_body_json(reply)
            .set_delay(held.unwrap_or(self.delay))
    }
}

impl Model {
    /// Whether this persona was the first one ever asked something private.
    fn first_agent(&self, system: &str) -> bool {
        let seen = self.seen.lock().unwrap();
        seen.iter()
            .filter_map(|body| body["messages"][0]["content"].as_str())
            .find(|text| text.starts_with("You are "))
            == Some(system)
    }
}

/// A data folder, a pretend endpoint and a provider that points at it.
pub struct Lab {
    pub dir: TempDir,
    pub core: Arc<Core>,
    pub server: MockServer,
    pub model: Model,
    pub kind: &'static str,
    pub provider: String,
    pub space: String,
}

pub fn options() -> CoreOptions {
    CoreOptions {
        retry: RetryPolicy {
            base_delay: Duration::from_millis(5),
            max_delay: Duration::from_millis(20),
            ..RetryPolicy::default()
        },
    }
}

pub async fn send(core: &Arc<Core>, route: &str, body: Value) -> Result<Value, ApiError> {
    let reply = core.dispatch(route, &body.to_string()).await;
    let text = match &reply {
        Ok(text) => text.clone(),
        Err(error) => format!(
            "{error:?} {error} {}",
            serde_json::to_string(error).unwrap()
        ),
    };
    assert!(!text.contains(KEY), "{route} leaked the key");
    reply.map(|text| serde_json::from_str(&text).unwrap())
}

impl Lab {
    pub async fn new(kind: &'static str, fault: Fault, delay_ms: u64) -> Self {
        Self::build(kind, fault, delay_ms, None).await
    }

    /// An endpoint whose replies a test can change.
    pub async fn scripted(
        script: impl Fn(&Ask<'_>, Value) -> Value + Send + Sync + 'static,
    ) -> Self {
        Self::slow(0, script).await
    }

    /// The same, and every reply takes so long.
    pub async fn slow(
        delay_ms: u64,
        script: impl Fn(&Ask<'_>, Value) -> Value + Send + Sync + 'static,
    ) -> Self {
        Self::build("openai", Fault::None, delay_ms, Some(Arc::new(script))).await
    }

    /// Runs a setup to the end and returns the id, the last state and the results.
    pub async fn run(&self, config: Value) -> (String, Value, Value) {
        let id = self.create(config).await;
        let state = self.finish(&id).await;
        let results = self.call("simulations/results", json!({"id": id})).await;
        (id, state, results)
    }

    async fn build(
        kind: &'static str,
        fault: Fault,
        delay_ms: u64,
        script: Option<Script>,
    ) -> Self {
        let server = MockServer::start().await;
        let model = Model {
            fault,
            script,
            delay: Duration::from_millis(delay_ms),
            count: Arc::default(),
            seen: Arc::default(),
        };
        Mock::given(any())
            .respond_with(model.clone())
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(dir.path(), options()).unwrap();
        let base = match kind {
            "openai" => format!("{}/v1", server.uri()),
            _ => server.uri(),
        };
        let provider = send(
            &core,
            "providers/create",
            json!({"name": "Test", "kind": kind, "baseUrl": base, "apiKey": KEY, "defaultModel": "model-a"}),
        )
        .await
        .unwrap();
        let space = send(&core, "spaces/create", json!({"name": "Cafe"}))
            .await
            .unwrap();
        Self {
            dir,
            core,
            server,
            model,
            kind,
            provider: provider["id"].as_str().unwrap().to_owned(),
            space: space["id"].as_str().unwrap().to_owned(),
        }
    }

    pub async fn call(&self, route: &str, body: Value) -> Value {
        match send(&self.core, route, body).await {
            Ok(value) => value,
            Err(error) => panic!("{route}: {error:?}"),
        }
    }

    pub async fn fail(&self, route: &str, body: Value) -> ApiError {
        match send(&self.core, route, body).await {
            Ok(value) => panic!("{route} worked: {value}"),
            Err(error) => error,
        }
    }

    pub fn config(&self) -> Value {
        json!({
            "question": "Would guests accept higher prices?",
            "context": "A cafe in a small town.",
            "factors": [{"name": "New price", "value": "4.50"}],
            "population": {"size": 12, "segments": [
                {"id": "daily", "name": "Daily guests", "share": 50},
                {"id": "rare", "name": "Rare guests", "share": 50}
            ]},
            "outcomes": [
                {"id": "act", "kind": "choice", "prompt": "What will you do?", "options": ["Stay", "Go elsewhere"]},
                {"id": "trust", "kind": "scale", "prompt": "Trust in the owner?"},
                {"id": "help", "kind": "open", "prompt": "What would help?"}
            ],
            "events": [{"round": 2, "content": "Refills become free."}],
            "rounds": 3, "providerId": self.provider, "concurrency": 6, "seed": 7
        })
    }

    pub async fn create(&self, config: Value) -> String {
        let created = self
            .call(
                "simulations/create",
                json!({"spaceId": self.space, "name": "Prices", "config": config}),
            )
            .await;
        created["id"].as_str().unwrap().to_owned()
    }

    /// Runs to the end and returns the last state.
    pub async fn finish(&self, id: &str) -> Value {
        let started = self.call("simulations/run", json!({"id": id})).await;
        assert_eq!(started["status"], "running");
        self.wait(id).await
    }

    pub async fn wait(&self, id: &str) -> Value {
        for _ in 0..1200 {
            let state = self.call("simulations/progress", json!({"id": id})).await;
            if state["status"] != "running" {
                return state;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the run did not end")
    }
}
