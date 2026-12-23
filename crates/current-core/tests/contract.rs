//! Fails when the generated files are older than the Rust types.
#![allow(missing_docs, clippy::unwrap_used)]

use std::{fs, path::Path};

use current_core::contract::{TABLE_END, TABLE_START, route_table, typescript};

const FIX: &str = "is out of date. Run: cargo run -p current-core --example export_types";

fn read(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    fs::read_to_string(path)
        .unwrap_or_default()
        .replace("\r\n", "\n")
}

#[test]
fn typescript_matches_the_rust_types() {
    assert!(
        read("src/api/types.ts") == typescript(),
        "src/api/types.ts {FIX}"
    );
}

#[test]
fn docs_list_every_route() {
    let docs = read("docs/api.md");
    let table = docs
        .split_once(TABLE_START)
        .and_then(|(_, rest)| rest.split_once(TABLE_END));
    assert!(
        table.is_some_and(|(table, _)| table.trim() == route_table().trim()),
        "docs/api.md {FIX}"
    );
}
