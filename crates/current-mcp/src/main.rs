//! `current-mcp`: the Model Context Protocol server of Current.
//!
//! It speaks JSON-RPC over stdio and shares its data folder with the desktop app.
//! Standard output carries protocol messages only. Everything else goes to stderr.

mod error;
mod input;
mod output;
mod render;
mod schema;
mod server;
mod tools;

use std::{ffi::OsString, io::Write, path::PathBuf, process::ExitCode, sync::Arc};

use current_core::{Core, CoreOptions};
use rmcp::ServiceExt;

use crate::server::Server;

const HELP: &str = "\
current-mcp: the MCP server of Current. It speaks MCP over stdio and is started by an
MCP client, not by hand.

Usage: current-mcp [--data-dir <path>]

Options:
  --data-dir <path>  Folder with the database and keys file. The desktop app and the
                     server must use the same one to see each other's work.
                     CURRENT_DATA_DIR does the same. Defaults to the app's folder.
  --version          Print the version
  --help             Print this help

Environment:
  CURRENT_DATA_DIR   Data folder, when --data-dir is not given
  CURRENT_MCP_LOG    Detail of the log on stderr: error, warn (default), info, debug
";

#[derive(Debug, PartialEq)]
enum Command {
    Serve { data_dir: Option<PathBuf> },
    Version,
    Help,
}

fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Command, String> {
    let mut args = args.into_iter();
    let mut data_dir = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--version" | "-V") => return Ok(Command::Version),
            Some("--help" | "-h") => return Ok(Command::Help),
            Some("--data-dir") => {
                data_dir = Some(
                    args.next()
                        .filter(|value| !value.is_empty())
                        .ok_or("--data-dir needs a folder path after it.")?
                        .into(),
                );
            }
            Some(other) if other.starts_with("--data-dir=") => {
                let value = &other["--data-dir=".len()..];
                if value.is_empty() {
                    return Err("--data-dir needs a folder path after it.".to_owned());
                }
                data_dir = Some(value.into());
            }
            _ => {
                return Err(format!(
                    "Unknown argument \"{}\". Run current-mcp --help.",
                    arg.to_string_lossy()
                ));
            }
        }
    }
    Ok(Command::Serve { data_dir })
}

/// Writes to stdout before any protocol traffic, for `--help` and `--version`.
fn print(text: &str) -> ExitCode {
    match std::io::stdout().write_all(text.as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn main() -> ExitCode {
    match parse_args(std::env::args_os().skip(1)) {
        Ok(Command::Help) => print(HELP),
        Ok(Command::Version) => print(&format!("current-mcp {}\n", env!("CARGO_PKG_VERSION"))),
        Ok(Command::Serve { data_dir }) => serve(data_dir),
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

fn open(data_dir: Option<PathBuf>) -> Result<Arc<Core>, current_core::ApiError> {
    match data_dir {
        Some(dir) => Core::open(dir, CoreOptions::default()),
        None => Core::global(),
    }
}

fn serve(data_dir: Option<PathBuf>) -> ExitCode {
    tracing_to_stderr();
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
    let server = Server::new(core);
    let code = runtime.block_on(async {
        let session = async {
            match server.clone().serve(rmcp::transport::stdio()).await {
                Ok(service) => match service.waiting().await {
                    Ok(_) => ExitCode::SUCCESS,
                    Err(error) => {
                        tracing::error!("The session ended unexpectedly: {error}");
                        ExitCode::FAILURE
                    }
                },
                Err(error) => {
                    tracing::error!("The client did not complete the handshake: {error}");
                    ExitCode::FAILURE
                }
            }
        };
        let code = tokio::select! {
            code = session => code,
            () = stop_signal() => ExitCode::SUCCESS,
        };
        server.shutdown().await;
        code
    });
    // A read from stdin cannot be interrupted, so do not wait for it.
    runtime.shutdown_background();
    code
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
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn flags() {
        assert_eq!(parse(&[]), Ok(Command::Serve { data_dir: None }));
        for args in [&["--data-dir", "/x"][..], &["--data-dir=/x"]] {
            let expected = Command::Serve {
                data_dir: Some("/x".into()),
            };
            assert_eq!(parse(args), Ok(expected));
        }
        assert_eq!(parse(&["--version"]), Ok(Command::Version));
        assert_eq!(parse(&["--help"]), Ok(Command::Help));
        assert!(parse(&["--data-dir"]).is_err());
        assert!(parse(&["--port"]).is_err());
    }
}
