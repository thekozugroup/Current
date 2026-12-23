//! `current-mcp`: the Model Context Protocol server of Current.
//!
//! It speaks JSON-RPC over stdio and shares its data folder with the desktop app.
//! Standard output carries protocol messages only. Everything else goes to stderr.

mod cli;
mod error;
mod input;
mod ledger;
mod output;
mod program;
mod render;
mod schema;
mod server;
mod stdio;
mod tools;

use std::{ffi::OsString, io::Write, path::PathBuf, process::ExitCode, sync::Arc, time::Duration};

use current_core::{Core, CoreOptions};
use rmcp::{ServiceExt, service::ServerInitializeError};
use tokio::io::DuplexStream;

use crate::{ledger::Limits, server::Server};

const HELP: &str = "\
current-mcp: the MCP server of Current. It speaks MCP over stdio and is started by an
MCP client, not by hand.

Usage:
  current-mcp [options]                 Serve MCP on standard input and output
  current-mcp providers <command>       Add, list, test and remove model endpoints.
                                        See current-mcp providers --help

Options:
  --data-dir <path>          Folder with the database and keys file. The desktop app and
                             the server must use the same one to see each other’s work.
                             Defaults to the app’s folder.
  --max-concurrent-runs <n>  Runs this server may have going at once. Defaults to 2.
  --max-calls-per-run <n>    Most requests one run may send to the endpoint, counting
                             retries and a second question after every answer. Defaults
                             to 1500. Runs that could need more are refused.
  --max-total-calls <n>      Requests that all runs and endpoint tests of this server
                             together may send, until it is started again. Defaults to
                             10000.
  --version                  Print the version
  --help                     Print this help

Environment, used when the option is not given:
  CURRENT_DATA_DIR           Same as --data-dir
  CURRENT_MCP_MAX_RUNS       Same as --max-concurrent-runs
  CURRENT_MCP_MAX_CALLS      Same as --max-calls-per-run
  CURRENT_MCP_MAX_TOTAL_CALLS  Same as --max-total-calls
  CURRENT_MCP_LOG            Detail of the log on stderr: error, warn (default), info, debug
";

#[derive(Debug, PartialEq)]
enum Command {
    Serve {
        data_dir: Option<PathBuf>,
        limits: Limits,
    },
    Providers {
        data_dir: Option<PathBuf>,
        args: Vec<OsString>,
    },
    Version,
    Help,
}

/// Reads a limit. Zero would switch the server off without saying so.
fn limit(name: &str, value: &str) -> Result<u32, String> {
    value
        .trim()
        .parse()
        .ok()
        .filter(|value| *value > 0)
        .ok_or_else(|| format!("{name} needs a whole number above 0."))
}

fn parse_args(
    args: impl IntoIterator<Item = OsString>,
    env: impl Fn(&str) -> Option<String>,
) -> Result<Command, String> {
    let mut args = args.into_iter();
    let mut data_dir = None;
    let (mut runs, mut calls, mut total) = (None, None, None);
    while let Some(arg) = args.next() {
        let Some(text) = arg.to_str() else {
            return Err("An argument is not valid Unicode text.".to_owned());
        };
        let (flag, inline) = match text.split_once('=') {
            Some((flag, value)) => (flag, Some(OsString::from(value))),
            None => (text, None),
        };
        let mut value = || {
            inline
                .clone()
                .or_else(|| args.next())
                .filter(|value| !value.is_empty())
        };
        match flag {
            "--version" | "-V" => return Ok(Command::Version),
            "--help" | "-h" => return Ok(Command::Help),
            "providers" => {
                return Ok(Command::Providers {
                    data_dir,
                    args: args.collect(),
                });
            }
            "--data-dir" => {
                let folder = value().ok_or("--data-dir needs a folder path after it.")?;
                data_dir = Some(folder.into());
            }
            "--max-concurrent-runs" | "--max-calls-per-run" | "--max-total-calls" => {
                let value = value().unwrap_or_default();
                let number = limit(flag, &value.to_string_lossy())?;
                let target = match flag {
                    "--max-concurrent-runs" => &mut runs,
                    "--max-calls-per-run" => &mut calls,
                    _ => &mut total,
                };
                *target = Some(number);
            }
            // It could be a key that was pasted in the wrong place.
            _ if flag.starts_with('-') && !cli::looks_like_a_key(flag) => {
                return Err(format!(
                    "Unknown option “{flag}”. See {}.",
                    program::command("--help")
                ));
            }
            _ => {
                return Err(format!(
                    "There is an argument this program does not know. See {}.",
                    program::command("--help")
                ));
            }
        }
    }
    let from_env = |name: &str| {
        env(name)
            .filter(|value| !value.trim().is_empty())
            .map(|value| limit(name, &value))
            .transpose()
    };
    let defaults = Limits::default();
    let one = |given: Option<u32>, name: &str, default: u32| match given {
        Some(given) => Ok::<_, String>(given),
        None => Ok(from_env(name)?.unwrap_or(default)),
    };
    Ok(Command::Serve {
        data_dir,
        limits: Limits {
            runs: one(runs, "CURRENT_MCP_MAX_RUNS", defaults.runs)?,
            calls: one(calls, "CURRENT_MCP_MAX_CALLS", defaults.calls)?,
            total: one(total, "CURRENT_MCP_MAX_TOTAL_CALLS", defaults.total)?,
        },
    })
}

/// Writes to stdout before any protocol traffic, for `--help` and `--version`.
fn print(text: &str) -> ExitCode {
    match std::io::stdout().write_all(text.as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn main() -> ExitCode {
    match parse_args(std::env::args_os().skip(1), |name| std::env::var(name).ok()) {
        Ok(Command::Help) => print(HELP),
        Ok(Command::Version) => print(&format!("current-mcp {}\n", env!("CARGO_PKG_VERSION"))),
        Ok(Command::Serve { data_dir, limits }) => serve(data_dir, limits),
        Ok(Command::Providers { data_dir, args }) => {
            tracing_to_stderr();
            cli::run(args, data_dir)
        }
        Err(message) => {
            tracing_to_stderr();
            tracing::error!("{message}");
            ExitCode::from(2)
        }
    }
}

fn tracing_to_stderr() {
    let level = std::env::var("CURRENT_MCP_LOG")
        .ok()
        .and_then(|level| level.parse::<tracing::Level>().ok())
        .unwrap_or(tracing::Level::WARN);
    // Fails only when a subscriber is already set, which leaves logging working.
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_max_level(level)
        .with_ansi(false)
        .try_init();
}

/// Opens the data. The advice for a newer file is about this program, not about the app.
fn open(data_dir: Option<PathBuf>) -> Result<Arc<Core>, current_core::ApiError> {
    let core = match data_dir {
        Some(dir) => Core::open(dir, CoreOptions::default()),
        None => Core::global(),
    };
    core.map_err(|mut error| {
        if error.reason == Some(current_core::ErrorReason::NewerData) {
            error.message = format!(
                "The data folder was last opened by a newer version of Current than this server, {}. The app and the server must be the same version when they share a data folder. Install the current-mcp of the app’s version. Nothing was changed.",
                env!("CARGO_PKG_VERSION")
            );
        }
        error
    })
}

fn serve(data_dir: Option<PathBuf>, limits: Limits) -> ExitCode {
    tracing_to_stderr();
    let named_dir = data_dir.clone().or_else(|| {
        std::env::var_os("CURRENT_DATA_DIR")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
    });
    if let Some(dir) = named_dir {
        program::use_data_dir(&dir);
    }
    let core = match open(data_dir) {
        Ok(core) => core,
        Err(error) => {
            tracing::error!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!("Current could not start its worker threads: {error}");
            return ExitCode::FAILURE;
        }
    };
    let code = runtime.block_on(session(Server::new(core, limits)));
    // A read from stdin cannot be interrupted, so do not wait for it.
    runtime.shutdown_background();
    code
}

/// How long open requests may take to end once the runs have stopped.
const LAST_REPLIES: Duration = Duration::from_secs(2);

/// Serves one client until it closes the input or the process is asked to end.
async fn session(server: Server) -> ExitCode {
    let stdio = stdio::open(&server.closing);
    let closing = server.closing.clone();
    tokio::spawn(async move {
        stop_signal().await;
        closing.cancel();
    });
    let serving = {
        let server = server.clone();
        tokio::spawn(async move {
            let code = serve_client(&server, (stdio.reader, stdio.writer)).await;
            server.closing.cancel();
            code
        })
    };
    server.closing.cancelled().await;
    // Runs stop first and at once: each second more is another paid request. Calls that
    // wait for a run or an endpoint return by themselves as soon as `closing` is set.
    server.shutdown().await;
    stdio.tasks.stop_reading();
    let code = match tokio::time::timeout(LAST_REPLIES, serving).await {
        Ok(Ok(code)) => code,
        Ok(Err(error)) => {
            tracing::error!("The session ended unexpectedly: {error}");
            ExitCode::FAILURE
        }
        // A request that is still open must not keep the process alive.
        Err(_) => ExitCode::SUCCESS,
    };
    stdio.tasks.finish().await;
    code
}

async fn serve_client(server: &Server, pipes: (DuplexStream, DuplexStream)) -> ExitCode {
    let service = match server.clone().serve(pipes).await {
        Ok(service) => service,
        // A client that only looks whether the program starts is no failure.
        Err(ServerInitializeError::ConnectionClosed(_)) => return ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("The client did not complete the handshake: {error}");
            return ExitCode::FAILURE;
        }
    };
    match service.waiting().await {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("The session ended unexpectedly: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Resolves when the client or the user asks the process to end.
async fn stop_signal() {
    let interrupt = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut terminate) => tokio::select! {
                () = interrupt => {}
                _ = terminate.recv() => {}
            },
            Err(_) => interrupt.await,
        }
    }
    #[cfg(not(unix))]
    interrupt.await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, String> {
        parse_args(args.iter().map(OsString::from), |_| None)
    }

    fn serving(
        data_dir: Option<&str>,
        (runs, calls, total): (u32, u32, u32),
    ) -> Result<Command, String> {
        Ok(Command::Serve {
            data_dir: data_dir.map(PathBuf::from),
            limits: Limits { runs, calls, total },
        })
    }

    #[test]
    fn flags() {
        assert_eq!(parse(&[]), serving(None, (2, 1500, 10_000)));
        for args in [&["--data-dir", "/x"][..], &["--data-dir=/x"]] {
            assert_eq!(parse(args), serving(Some("/x"), (2, 1500, 10_000)));
        }
        assert_eq!(parse(&["--version"]), Ok(Command::Version));
        assert_eq!(parse(&["--help"]), Ok(Command::Help));
        assert!(parse(&["--data-dir"]).is_err());
        assert!(parse(&["--port"]).is_err());
        let Ok(Command::Providers { data_dir, args }) =
            parse(&["--data-dir", "/x", "providers", "list", "--json"])
        else {
            panic!("not read");
        };
        assert_eq!(data_dir, Some("/x".into()));
        assert_eq!(args, ["list", "--json"]);
    }

    #[test]
    fn a_pasted_key_is_not_repeated() {
        // Joined here, so that no text in the source has the form of a key.
        let secret = ["sk", "proj", "abcdefghijklmnop"].join("-");
        for key in [
            secret.clone(),
            format!("-{secret}"),
            format!("--{}", secret.replace("abc", "abc=")),
            ["AKfjq3Lm9Zt2", "Qv8Xc4Bn7Ds1"].concat(),
            "short".to_owned(),
        ] {
            let message = parse(&[&key]).unwrap_err();
            for start in [&*key, &key[..5]] {
                assert!(!message.contains(start), "{message}");
            }
        }
        assert!(parse(&["--port=1"]).unwrap_err().contains("“--port”"));
    }

    #[test]
    fn limits_come_from_flags_then_from_the_environment() {
        let env = |name: &str| match name {
            "CURRENT_MCP_MAX_RUNS" => Some("5".to_owned()),
            "CURRENT_MCP_MAX_CALLS" => Some("900".to_owned()),
            "CURRENT_MCP_MAX_TOTAL_CALLS" => Some("7000".to_owned()),
            _ => None,
        };
        let parse_with = |args: &[&str]| parse_args(args.iter().map(OsString::from), env);
        assert_eq!(parse_with(&[]), serving(None, (5, 900, 7000)));
        assert_eq!(
            parse_with(&[
                "--max-concurrent-runs",
                "1",
                "--max-calls-per-run=80",
                "--max-total-calls",
                "90"
            ]),
            serving(None, (1, 80, 90))
        );
        for bad in ["0", "-1", "many", ""] {
            assert!(parse(&["--max-calls-per-run", bad]).is_err(), "{bad}");
        }
        let broken = parse_args([], |_| Some("x".to_owned()));
        assert!(broken.unwrap_err().contains("CURRENT_MCP_MAX_RUNS"));
    }
}
