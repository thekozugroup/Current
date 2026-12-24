//! Writes `tests/results/engine-results.json`: what the engine makes of the runs in
//! `engine-cases.json` beside it. The interface's tests compare their own results with it.
//!
//! `cargo run -p current-core --example engine_results` writes it anew.
//! Add `-- --check` to only report whether it is up to date.
#![allow(clippy::print_stdout)]

use std::{fs, path::Path, process::ExitCode};

use current_core::cases::engine_results;

fn main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/results");
    let wanted = engine_results(&fs::read_to_string(folder.join("engine-cases.json"))?)?;
    let path = folder.join("engine-results.json");
    let current = fs::read_to_string(&path).unwrap_or_default();
    if current.replace("\r\n", "\n") == wanted {
        return Ok(ExitCode::SUCCESS);
    }
    if std::env::args().any(|arg| arg == "--check") {
        println!("tests/results/engine-results.json is out of date");
        println!("Run: cargo run -p current-core --example engine_results");
        return Ok(ExitCode::FAILURE);
    }
    fs::write(&path, wanted)?;
    println!("Wrote tests/results/engine-results.json");
    Ok(ExitCode::SUCCESS)
}
