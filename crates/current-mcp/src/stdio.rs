//! Standard input and output around `rmcp`.
//!
//! `rmcp` drops a line it cannot parse without a word, and answers some broken requests
//! without their id, so that the caller waits forever. Every line is checked here first.
//! This is also where the end of the input is noticed at once: `rmcp` first waits for
//! open requests, and a run would go on spending meanwhile.

use std::time::Duration;

use rmcp::model::ClientJsonRpcMessage;
use serde::{Deserialize, de::IgnoredAny};
use serde_json::{Value, json};
use tokio::{
    io::{
        AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader,
        DuplexStream,
    },
    sync::mpsc,
    task::JoinHandle,
};
use tokio_util::sync::CancellationToken;

const PIPE: usize = 64 * 1024;
/// Longest line held here. `rmcp` has the same limit and answers a longer one itself.
const MAX_LINE: usize = 16 * 1024 * 1024;
/// How long to wait for the client to take the last replies.
const LAST_WORDS: Duration = Duration::from_secs(2);

/// The two ends `rmcp` talks to, and the tasks behind them.
pub(crate) struct Stdio {
    pub(crate) reader: DuplexStream,
    pub(crate) writer: DuplexStream,
    pub(crate) tasks: Tasks,
}

pub(crate) struct Tasks {
    input: JoinHandle<()>,
    output: JoinHandle<()>,
}

impl Tasks {
    /// Reads no further. `rmcp` then sees the end of the input, answers what is still
    /// open and ends.
    pub(crate) fn stop_reading(&self) {
        self.input.abort();
    }

    /// Waits until everything `rmcp` wrote has left the process.
    pub(crate) async fn finish(self) {
        if tokio::time::timeout(LAST_WORDS, self.output).await.is_err() {
            tracing::warn!("The client did not read the last replies.");
        }
    }
}

/// Starts passing messages on. `closing` is set when either side of the client is gone.
pub(crate) fn open(closing: &CancellationToken) -> Stdio {
    let (stdin, stdout) = rmcp::transport::stdio();
    let (reader, to_server) = tokio::io::duplex(PIPE);
    let (writer, from_server) = tokio::io::duplex(PIPE);
    // Whole lines only, so that a reply made here never lands inside another message.
    let (lines, queue) = mpsc::channel(64);
    let input = {
        let (lines, closing) = (lines.clone(), closing.clone());
        tokio::spawn(async move {
            if let Err(error) = pass_in(stdin, to_server, lines).await {
                tracing::warn!("Standard input could not be read: {error}");
            }
            closing.cancel();
        })
    };
    tokio::spawn(async move {
        let mut from = BufReader::new(from_server);
        loop {
            let mut line = Vec::new();
            match from.read_until(b'\n', &mut line).await {
                Ok(read) if read > 0 => {
                    if lines.send(line).await.is_err() {
                        return;
                    }
                }
                _ => return,
            }
        }
    });
    let output = {
        let closing = closing.clone();
        tokio::spawn(async move { pass_out(queue, stdout, closing).await })
    };
    Stdio {
        reader,
        writer,
        tasks: Tasks { input, output },
    }
}

async fn pass_out(
    mut queue: mpsc::Receiver<Vec<u8>>,
    mut stdout: impl AsyncWrite + Unpin,
    closing: CancellationToken,
) {
    let mut broken = false;
    while let Some(line) = queue.recv().await {
        if broken {
            continue;
        }
        let written = async {
            stdout.write_all(&line).await?;
            stdout.flush().await
        };
        if let Err(error) = written.await {
            // Nobody can follow the runs of this server any more.
            tracing::warn!("Standard output is closed: {error}");
            broken = true;
            closing.cancel();
        }
    }
}

async fn pass_in(
    stdin: impl AsyncRead + Unpin,
    mut to: DuplexStream,
    replies: mpsc::Sender<Vec<u8>>,
) -> std::io::Result<()> {
    let mut stdin = BufReader::with_capacity(PIPE, stdin);
    let mut line = Vec::new();
    loop {
        line.clear();
        line.shrink_to(PIPE);
        let limit = MAX_LINE as u64 + 1;
        (&mut stdin)
            .take(limit)
            .read_until(b'\n', &mut line)
            .await?;
        if line.is_empty() {
            return Ok(());
        }
        if line.last() != Some(&b'\n') {
            if line.len() <= MAX_LINE {
                tracing::warn!("The input ended in the middle of a message, which was dropped.");
                return Ok(());
            }
            // Too long to hold. `rmcp` skips the rest and answers with the request's id.
            to.write_all(&line).await?;
            loop {
                let part = stdin.fill_buf().await?;
                if part.is_empty() {
                    return Ok(());
                }
                let end = part.iter().position(|byte| *byte == b'\n');
                let used = end.map_or(part.len(), |at| at + 1);
                to.write_all(&part[..used]).await?;
                stdin.consume(used);
                if end.is_some() {
                    break;
                }
            }
            continue;
        }
        match check(&line) {
            None => to.write_all(&line).await?,
            Some(refusal) => {
                tracing::warn!("Refused a message: {}", refusal.reason);
                let mut reply = refusal.reply();
                reply.push(b'\n');
                // Fails only when the output is gone, which ends the session elsewhere.
                let _ = replies.send(reply).await;
            }
        }
    }
}

/// Why a message is not passed on.
#[derive(Debug, PartialEq)]
struct Refusal {
    id: Option<Value>,
    code: i32,
    reason: String,
}

impl Refusal {
    /// The reply. Without a readable id the field is left out, as MCP asks.
    fn reply(&self) -> Vec<u8> {
        let mut reply = json!({
            "jsonrpc": "2.0",
            "error": {"code": self.code, "message": self.reason}
        });
        if let Some(id) = &self.id {
            reply["id"] = id.clone();
        }
        reply.to_string().into_bytes()
    }
}

/// The parts of a message that can be read however deep the rest is nested.
#[derive(Deserialize)]
struct Envelope {
    #[serde(default)]
    id: Option<Value>,
    #[serde(default)]
    method: Option<IgnoredAny>,
}

const PARSE_ERROR: i32 = -32700;
const INVALID_REQUEST: i32 = -32600;
const INVALID_PARAMS: i32 = -32602;

/// Finds messages that would otherwise be dropped or answered without an id.
fn check(line: &[u8]) -> Option<Refusal> {
    let refuse = |id: Option<Value>, code: i32, reason: &str| {
        Some(Refusal {
            id,
            code,
            reason: reason.to_owned(),
        })
    };
    let Ok(text) = std::str::from_utf8(line) else {
        return refuse(None, PARSE_ERROR, "The message is not valid UTF-8.");
    };
    let text = text.trim_start_matches('\u{feff}').trim();
    if text.is_empty() || serde_json::from_str::<ClientJsonRpcMessage>(text).is_ok() {
        return None;
    }
    if let Err(error) = serde_json::from_str::<IgnoredAny>(text) {
        // The position helps. The text itself could hold anything.
        return refuse(
            None,
            PARSE_ERROR,
            &format!("The message is not valid JSON (column {}).", error.column()),
        );
    }
    if text.starts_with('[') {
        return refuse(
            None,
            INVALID_REQUEST,
            "Batches are not supported. Send one message per line.",
        );
    }
    let envelope = text
        .starts_with('{')
        .then(|| serde_json::from_str::<Envelope>(text).ok())
        .flatten();
    // The message is JSON, so only two things are left that keep it from being read.
    let unreadable = |id: Option<Value>, error: &serde_json::Error| {
        if error.to_string().starts_with("recursion limit") {
            refuse(id, INVALID_REQUEST, "The message is nested too deeply.")
        } else {
            refuse(
                id,
                PARSE_ERROR,
                &format!(
                    "A text in the message holds half of a character: a \\ud800 to \\udfff escape without its other half (before column {}). Send the whole character.",
                    error.column()
                ),
            )
        }
    };
    let Some(envelope) = envelope else {
        if let Err(error) = serde_json::from_str::<Value>(text) {
            return unreadable(None, &error);
        }
        return refuse(
            None,
            INVALID_REQUEST,
            "The message is not a JSON-RPC request.",
        );
    };
    let id = envelope
        .id
        .filter(|id| id.is_string() || id.is_i64() || id.is_u64());
    match (envelope.method, id) {
        (Some(_), Some(id)) => match serde_json::from_str::<Value>(text) {
            Err(error) => unreadable(Some(id), &error),
            Ok(message) if message.get("params").is_some_and(|p| !p.is_object()) => {
                refuse(Some(id), INVALID_PARAMS, "`params` has to be an object.")
            }
            Ok(_) => refuse(
                Some(id),
                INVALID_REQUEST,
                "The message is not a valid JSON-RPC 2.0 request.",
            ),
        },
        // `rmcp` ignores notifications it does not know and refuses the rest.
        _ => {
            tracing::warn!("Received a message that is not a valid request or notification.");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(line: &[u8]) -> (Option<Value>, i32) {
        let refusal = check(line).unwrap();
        (refusal.id, refusal.code)
    }

    #[test]
    fn good_messages_pass() {
        for line in [
            r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":"a","method":"tools/list","params":{}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/something_new","params":{"a":1}}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"no/such","params":{}}"#,
            "\r\n",
        ] {
            assert_eq!(check(line.as_bytes()), None, "{line}");
        }
    }

    #[test]
    fn broken_messages_get_an_error_with_the_id_when_there_is_one() {
        assert_eq!(refused(b"{bad json"), (None, PARSE_ERROR));
        assert_eq!(
            refused(b"{\"jsonrpc\":\"2.0\",\"id\":80,\"method\":\"\xff\"}"),
            (None, PARSE_ERROR)
        );
        assert_eq!(refused(b"42"), (None, INVALID_REQUEST));
        assert_eq!(
            refused(br#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#),
            (None, INVALID_REQUEST)
        );
        assert_eq!(
            refused(br#"{"jsonrpc":"2.0","id":82,"method":"tools/list","params":[1]}"#),
            (Some(json!(82)), INVALID_PARAMS)
        );
        assert_eq!(
            refused(br#"{"jsonrpc":"1.0","id":"x","method":"ping"}"#),
            (Some(json!("x")), INVALID_REQUEST)
        );
        let deep = format!(
            r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{{"name":"x","arguments":{{"a":{}1{}}}}}}}"#,
            "[".repeat(300),
            "]".repeat(300)
        );
        assert_eq!(refused(deep.as_bytes()), (Some(json!(9)), INVALID_REQUEST));
    }

    #[test]
    fn half_a_character_is_not_called_deep_nesting() {
        for (half, id) in [
            (
                r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"\ud83d"}}"#,
                Some(json!(5)),
            ),
            (
                r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"a\udc4d b"}}"#,
                Some(json!(5)),
            ),
            (r#"{"jsonrpc":"2.0","id":"\ud83d","method":"ping"}"#, None),
        ] {
            let refusal = check(half.as_bytes()).unwrap();
            assert_eq!((refusal.id, refusal.code), (id, PARSE_ERROR), "{half}");
            assert!(
                refusal.reason.contains("half of a character"),
                "{}",
                refusal.reason
            );
        }
        let whole =
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"\ud83d\udc4d"}}"#;
        assert_eq!(check(whole.as_bytes()), None);
    }

    #[test]
    fn the_id_is_left_out_when_it_could_not_be_read() {
        let reply = |line: &[u8]| -> Value {
            serde_json::from_slice(&check(line).unwrap().reply()).unwrap()
        };
        assert!(reply(b"{").get("id").is_none());
        assert_eq!(reply(br#"{"id":5,"method":"x"}"#)["id"], 5);
    }
}
