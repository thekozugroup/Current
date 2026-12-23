//! Writes `src/api/types.ts` and the route table in `docs/api.md`.
//!
//! `cargo run -p current-core --example export_types` regenerates both.
//! Add `-- --check` to only report whether they are up to date.
#![allow(clippy::print_stdout)]

use std::{fs, path::Path, process::ExitCode};

use current_core::contract::{TABLE_END, TABLE_START, route_table, typescript};

fn main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let check = std::env::args().any(|arg| arg == "--check");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let docs = root.join("docs/api.md");
    let text = fs::read_to_string(&docs)?.replace("\r\n", "\n");
    let (before, rest) = text.split_once(TABLE_START).ok_or("no table start")?;
    let (_, after) = rest.split_once(TABLE_END).ok_or("no table end")?;
    let docs_text = format!(
        "{before}{TABLE_START}\n\n{}\n{TABLE_END}{after}",
        route_table()
    );

    let mut stale = false;
    for (path, wanted) in [
        (root.join("src/api/types.ts"), typescript()),
        (docs, docs_text),
    ] {
        let current = fs::read_to_string(&path).unwrap_or_default();
        if current.replace("\r\n", "\n") == wanted {
            continue;
        }
        let name = path.strip_prefix(&root)?.display().to_string();
        if check {
            stale = true;
            println!("{name} is out of date");
        } else {
            fs::create_dir_all(path.parent().ok_or("no parent")?)?;
            fs::write(&path, wanted)?;
            println!("Wrote {name}");
        }
    }
    if stale {
        println!("Run: cargo run -p current-core --example export_types");
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}
