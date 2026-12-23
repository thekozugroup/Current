//! The TypeScript contract, written from the Rust types.
//!
//! `src/api/types.ts` and the route table in `docs/api.md` are generated. Regenerate
//! both with `cargo run -p current-core --example export_types`.

use std::{
    any::TypeId,
    collections::{BTreeMap, HashSet},
    fmt::Write as _,
};

use ts_rs::{Config, TS, TypeVisitor};

use crate::{ApiError, api, api::RouteVisitor};

/// Marks where the generated table starts in `docs/api.md`.
pub const TABLE_START: &str = "<!-- routes:start -->";
/// Marks where the generated table ends in `docs/api.md`.
pub const TABLE_END: &str = "<!-- routes:end -->";

/// Collects every named type reachable from the routes, sorted by name.
struct Types {
    config: Config,
    seen: HashSet<TypeId>,
    declarations: BTreeMap<String, String>,
}

impl TypeVisitor for Types {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if !self.seen.insert(TypeId::of::<T>()) {
            return;
        }
        // Only types of this crate have a file of their own. The rest are built in.
        if T::output_path().is_some() {
            let docs = T::docs().unwrap_or_default();
            let declaration = format!("{docs}export {}", T::decl(&self.config));
            self.declarations
                .insert(T::ident(&self.config), tidy(&declaration));
        }
        T::visit_dependencies(self);
        T::visit_generics(self);
    }
}

struct Contract {
    types: Types,
    routes: String,
    table: String,
}

impl RouteVisitor for Contract {
    fn route<Request: TS + 'static, Response: TS + 'static>(&mut self, name: &str, about: &str) {
        self.types.visit::<Request>();
        self.types.visit::<Response>();
        let (request, response) = (
            Request::name(&self.types.config),
            Response::name(&self.types.config),
        );
        let _ = writeln!(
            self.routes,
            "  /** {about} */\n  \"{name}\": {{ request: {request}; response: {response} }};"
        );
        let _ = writeln!(
            self.table,
            "| `{name}` | `{request}` | `{}` | {about} |",
            response.replace('|', "\\|")
        );
    }
}

fn build() -> Contract {
    let config = Config::new().with_large_int("number");
    let mut contract = Contract {
        types: Types {
            config,
            seen: HashSet::new(),
            declarations: BTreeMap::new(),
        },
        routes: String::new(),
        table: "| Route | Request | Response | What it does |\n|---|---|---|---|\n".to_owned(),
    };
    contract.types.visit::<ApiError>();
    api::describe(&mut contract);
    contract
}

/// Lays out a declaration for reading: one field per line, short comments on one line.
fn tidy(declaration: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    let mut comment: Option<Vec<&str>> = None;
    let mut push = |depth: usize, text: &str| {
        let _ = writeln!(out, "{}{}", "  ".repeat(depth), text.trim_end());
    };
    for line in declaration.lines().map(str::trim) {
        if line == "/**" {
            comment = Some(Vec::new());
            continue;
        }
        if let Some(text) = &mut comment {
            if line != "*/" {
                text.push(line.trim_start_matches('*').trim());
                continue;
            }
            if let [only] = text[..] {
                push(depth, &format!("/** {only} */"));
            } else {
                push(depth, "/**");
                text.iter()
                    .for_each(|line| push(depth, &format!(" * {line}")));
                push(depth, " */");
            }
            comment = None;
            continue;
        }
        // The last field of an object shares its line with what follows the object.
        let rest = match line.split_once(", }") {
            Some((field, rest)) => {
                push(depth, &format!("{field};"));
                depth = depth.saturating_sub(1);
                format!("}}{rest}")
            }
            None => line.to_owned(),
        };
        match rest.strip_suffix(',') {
            Some(field) => push(depth, &format!("{field};")),
            None => push(depth, &rest),
        }
        if rest.ends_with('{') || rest.contains("{ \"kind\"") {
            depth += 1;
        }
    }
    out.trim_end().replace("\"kind\"", "kind")
}

/// The content of `src/api/types.ts`.
pub fn typescript() -> String {
    let contract = build();
    let mut out = "// Generated from the Rust types in crates/current-core. Do not edit.\n// Regenerate with: cargo run -p current-core --example export_types\n\n".to_owned();
    for declaration in contract.types.declarations.values() {
        let _ = writeln!(out, "{declaration}\n");
    }
    let _ = write!(
        out,
        "/** Every route with its request and response body. */\nexport interface Routes {{\n{}}}\n\n/** Name of a route. */\nexport type RouteName = keyof Routes;\n",
        contract.routes
    );
    out
}

/// The route table for `docs/api.md`.
pub fn route_table() -> String {
    build().table
}
