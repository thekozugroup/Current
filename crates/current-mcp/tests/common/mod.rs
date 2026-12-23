//! A pretend model endpoint and a client that drives the real binary over stdio.

use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate, matchers::any};

/// The key the mock endpoint is given through the environment. No reply may hold it.
pub const KEY: &str = "sk-test-do-not-leak-4242";

const WAIT: Duration = Duration::from_secs(90);

fn after<'a>(text: &'a str, start: &str) -> &'a str {
    text.split_once(start).map_or("", |(_, rest)| rest)
}

fn numbered(user: &str, prefix: char) -> usize {
    user.lines()
        .filter(|line| {
            line.strip_prefix(prefix)
                .and_then(|rest| rest.split_once([':', ' ']))
                .is_some_and(|(number, _)| number.parse::<usize>().is_ok())
        })
        .count()
}

/// Plays every step of a run. Opinions depend on the persona's name and on the price,
/// so that changing the factor changes the result.
fn answer(system: &str, user: &str) -> Value {
    const STANCES: [&str; 5] = [
        "strongly oppose",
        "oppose",
        "neutral",
        "support",
        "strongly support",
    ];
    if system.contains("briefing notes") {
        return json!({"brief": "The cafe changes its price.", "proposition": "The new price is acceptable."});
    }
    if system.contains("descriptions of ordinary people") {
        let people: Vec<Value> = user
            .lines()
            .filter(|line| line.contains("First name starts with"))
            .enumerate()
            .map(|(i, line)| {
                let initial = after(line, "starts with ").chars().next().unwrap_or('A');
                json!({"n": i + 1, "name": format!("{initial}na Test{}", line.len() * 7 + i),
                       "age": 30 + i, "occupation": "Clerk", "location": "Town",
                       "bio": "Drinks coffee daily."})
            })
            .collect();
        return json!({"people": people});
    }
    let name = after(system, "You are ").split(',').next().unwrap_or("");
    let me: usize = name.bytes().map(usize::from).sum();
    let cheap = usize::from(system.contains("3.00") || user.contains("3.00"));
    if user.contains("in private") {
        let mut reply = json!({
            "opinion": format!("As person {me} I have a view on the price."),
            "stance": STANCES[(me % 3) + 2 * cheap], "sentiment": "mixed",
            "emotion": "curious", "confidence": "high"
        });
        for line in user.lines() {
            let Some((key, rest)) = line
                .strip_prefix("- \"q")
                .and_then(|line| line.split_once("\": "))
            else {
                continue;
            };
            reply[format!("q{key}")] = if rest.contains("Copy one of") {
                json!(if me.is_multiple_of(3) && cheap == 0 {
                    "Go elsewhere"
                } else {
                    "Stay"
                })
            } else if rest.contains("A number from") {
                json!(me % 11)
            } else {
                json!("Smaller cups.")
            };
        }
        return reply;
    }
    if user.contains("Do the one thing") {
        let action = ["post", "reply", "agree", "disagree", "pass"][(me + user.len()) % 5];
        let marked = matches!(action, "reply" | "agree" | "disagree") && numbered(user, 'p') > 0;
        return json!({
            "thought": "Hm.", "action": action, "target": if marked { "p1" } else { "" },
            "text": if matches!(action, "post" | "reply") { format!("Person {me} adds point {}.", user.len()) } else { String::new() },
            "stance": STANCES[(me % 3) + 2 * cheap], "reason": "What others said.",
            "sentiment": "positive", "emotion": "hopeful"
        });
    }
    if user.contains("main topics") {
        return json!({"themes": [
            {"title": "Price", "summary": "People talk about the price."},
            {"title": "Habit", "summary": "People talk about routine."}
        ]});
    }
    if user.contains("For every post") {
        return Value::Object(
            (1..=numbered(user, 'p'))
                .map(|i| (format!("p{i}"), json!(i % 3)))
                .collect(),
        );
    }
    if user.contains("People were asked") {
        let answers: Vec<String> = (1..=numbered(user, 'a')).map(|i| format!("a{i}")).collect();
        return json!({"groups": [{"label": "Smaller cups", "answers": answers}]});
    }
    if system.contains("research reports") {
        return json!({
            "headline": "Most of the simulated group would stay",
            "summary": "They discussed the price.",
            "findings": [{"title": "Price came up", "detail": "Several mentioned it.", "evidence": ["p1"]}],
            "risks": ["Some would leave."], "recommendations": ["Ask real guests."],
            "confidenceNote": "A small run."
        });
    }
    json!("ok")
}

struct Model {
    delay: Duration,
    keys: Arc<Mutex<Vec<String>>>,
}

impl Respond for Model {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        if let Some(value) = request.headers.get("authorization") {
            self.keys
                .lock()
                .unwrap()
                .push(value.to_str().unwrap_or_default().to_owned());
        }
        let body: Value = request.body_json().unwrap();
        let messages = body["messages"].as_array().unwrap();
        let system = messages[0]["content"].as_str().unwrap_or("");
        let user = messages
            .iter()
            .find(|message| message["role"] == "user")
            .and_then(|message| message["content"].as_str())
            .unwrap_or("");
        let text = match answer(system, user) {
            Value::String(text) => text,
            other => other.to_string(),
        };
        ResponseTemplate::new(200)
            .set_body_json(json!({
                "choices": [{"message": {"role": "assistant", "content": text}, "finish_reason": "stop"}],
                "usage": {"prompt_tokens": 100, "completion_tokens": 20}
            }))
            .set_delay(self.delay)
    }
}

/// A mock endpoint and the `Authorization` headers it received.
pub async fn endpoint(delay_ms: u64) -> (MockServer, Arc<Mutex<Vec<String>>>) {
    let server = MockServer::start().await;
    let keys = Arc::new(Mutex::new(Vec::new()));
    Mock::given(any())
        .respond_with(Model {
            delay: Duration::from_millis(delay_ms),
            keys: Arc::clone(&keys),
        })
        .mount(&server)
        .await;
    (server, keys)
}

fn command(data_dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_current-mcp"));
    command
        .arg("--data-dir")
        .arg(data_dir)
        .env("MOCK_API_KEY", KEY);
    // The mock is local; a proxy of this machine must not get in the way.
    for name in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"] {
        command.env_remove(name).env_remove(name.to_lowercase());
    }
    command.env_remove("CURRENT_DATA_DIR");
    command
}

/// A running `current-mcp` and what it said.
pub struct Client {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    reader: Option<JoinHandle<()>>,
    errors: Option<JoinHandle<String>>,
    next_id: u64,
    /// Every line of stdout, as received.
    pub transcript: Vec<String>,
    /// Notifications from the server, in order.
    pub notifications: Vec<Value>,
}

impl Client {
    pub fn spawn(data_dir: &Path) -> Self {
        let mut child = command(data_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let mut stderr = child.stderr.take().unwrap();
        let (sender, lines) = mpsc::channel();
        let reader = thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let _ = sender.send(line.unwrap());
            }
        });
        let errors = thread::spawn(move || {
            let mut text = String::new();
            let _ = stderr.read_to_string(&mut text);
            text
        });
        Self {
            stdin: child.stdin.take(),
            child,
            lines,
            reader: Some(reader),
            errors: Some(errors),
            next_id: 1,
            transcript: Vec::new(),
            notifications: Vec::new(),
        }
    }

    /// A client that has done the handshake.
    pub fn start(data_dir: &Path) -> Self {
        let mut client = Self::spawn(data_dir);
        client.initialize("2025-06-18");
        client
    }

    pub fn initialize(&mut self, version: &str) -> Value {
        let reply = self.request(
            "initialize",
            json!({"protocolVersion": version, "capabilities": {},
                   "clientInfo": {"name": "test", "version": "1"}}),
        );
        self.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        reply["result"].clone()
    }

    pub fn send(&mut self, message: &Value) {
        let stdin = self.stdin.as_mut().unwrap();
        writeln!(stdin, "{message}").unwrap();
        stdin.flush().unwrap();
    }

    /// Sends a request without waiting. Returns its id.
    pub fn post(&mut self, method: &str, params: Value) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        id
    }

    /// Takes one line, checking that stdout holds nothing but JSON-RPC.
    fn take(&mut self, line: String) -> Value {
        let message: Value = serde_json::from_str(&line)
            .unwrap_or_else(|_| panic!("stdout has a line that is not JSON: {line}"));
        assert_eq!(message["jsonrpc"], "2.0", "{line}");
        assert!(
            message.get("method").is_some() || message.get("id").is_some(),
            "{line}"
        );
        assert!(!line.contains(KEY), "the key was written to stdout: {line}");
        self.transcript.push(line);
        message
    }

    /// Reads until the reply with this id. Notifications on the way are kept.
    pub fn reply(&mut self, id: u64) -> Value {
        let deadline = Instant::now() + WAIT;
        loop {
            let line = self
                .lines
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .expect("no reply from the server");
            let message = self.take(line);
            if message["id"] == id {
                return message;
            }
            assert!(message.get("id").is_none(), "unexpected reply: {message}");
            self.notifications.push(message);
        }
    }

    pub fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.post(method, params);
        self.reply(id)
    }

    /// Calls a tool and returns its result.
    pub fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let reply = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        assert!(reply.get("error").is_none(), "{tool}: {reply}");
        reply["result"].clone()
    }

    /// Calls a tool that must work and returns its structured content.
    pub fn ok(&mut self, tool: &str, arguments: Value) -> Value {
        let result = self.call(tool, arguments);
        assert_ne!(result["isError"], true, "{tool}: {}", text(&result));
        result["structuredContent"].clone()
    }

    /// Calls a tool that must fail and returns the message.
    pub fn fail(&mut self, tool: &str, arguments: Value) -> String {
        let result = self.call(tool, arguments);
        assert_eq!(result["isError"], true, "{tool}: {result}");
        assert!(
            result.get("structuredContent").is_none(),
            "{tool}: {result}"
        );
        text(&result)
    }

    /// Asks the process to end, as a client does when stdin was not enough.
    #[cfg(unix)]
    pub fn terminate(&self) {
        let status = Command::new("kill")
            .args(["-TERM", &self.child.id().to_string()])
            .status()
            .unwrap();
        assert!(status.success());
    }

    /// Closes stdin and waits for the process to end. Returns what it wrote to stderr.
    pub fn close(mut self) -> String {
        drop(self.stdin.take());
        self.wait()
    }

    /// Waits for the process to end on its own account.
    pub fn wait(mut self) -> String {
        let deadline = Instant::now() + Duration::from_secs(30);
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < deadline, "the server did not exit");
            thread::sleep(Duration::from_millis(20));
        };
        assert!(status.success(), "{status}");
        self.reader.take().unwrap().join().unwrap();
        while let Ok(line) = self.lines.try_recv() {
            self.take(line);
        }
        self.errors.take().unwrap().join().unwrap()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // Only the process this client started.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn text(result: &Value) -> String {
    result["content"][0]["text"].as_str().unwrap().to_owned()
}

/// Checks a value against the parts of JSON Schema that the output schemas use.
pub fn conforms(value: &Value, schema: &Value, at: &str) -> Result<(), String> {
    if schema == &Value::Bool(true) {
        return Ok(());
    }
    if let Some(options) = schema["anyOf"].as_array().or(schema["oneOf"].as_array()) {
        return options
            .iter()
            .find(|option| conforms(value, option, at).is_ok())
            .map(|_| ())
            .ok_or_else(|| format!("{at}: {value} matches no alternative"));
    }
    let kind = match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    };
    let allowed: Vec<&str> = match &schema["type"] {
        Value::String(one) => vec![one],
        Value::Array(many) => many.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    if !allowed.is_empty()
        && !allowed
            .iter()
            .any(|a| *a == kind || (*a == "number" && kind == "integer"))
    {
        return Err(format!("{at}: expected {allowed:?}, got {value}"));
    }
    if let Value::Object(object) = value {
        for name in schema["required"].as_array().into_iter().flatten() {
            let name = name.as_str().unwrap();
            if !object.contains_key(name) {
                return Err(format!("{at}.{name} is missing"));
            }
        }
        for (name, inner) in object {
            if let Some(schema) = schema["properties"].get(name) {
                conforms(inner, schema, &format!("{at}.{name}"))?;
            }
        }
    }
    if let (Value::Array(items), Some(schema)) = (value, schema.get("items")) {
        for (i, item) in items.iter().enumerate() {
            conforms(item, schema, &format!("{at}[{i}]"))?;
        }
    }
    Ok(())
}
