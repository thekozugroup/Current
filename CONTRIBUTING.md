# Contributing

Thanks for helping with Current. This page covers setup, the checks a change must pass and how to send it.

By taking part you agree to the [code of conduct](CODE_OF_CONDUCT.md).

## Report a bug or suggest a change

[Open an issue](https://github.com/thekozugroup/Current/issues/new/choose) and pick a form. Search existing issues first. Remove API keys and private text from anything you paste. For security problems, follow [SECURITY.md](SECURITY.md) and do not open a public issue.

For a large change, open an issue before you write the code so we can agree on the approach.

## Set up

You need Git, Rust 1.97 or later, `nsh` 0.10.1, Node 22 or later and:

| System | Also install |
| --- | --- |
| macOS 14 or later | Xcode command line tools |
| Windows 10 1809 or later | Visual Studio Build Tools with the C++ workload and the Windows SDK |
| Linux | GTK 4.14 or later and WebKitGTK 6.0 development packages, and clang |

[docs/development.md](docs/development.md) has the install commands.

## Where things live

| To change | Look in |
| --- | --- |
| A screen or component | `src/`, `App.tsx` |
| Interface tests | `tests/` |
| The simulation engine, storage or metrics | `crates/current-core/` |
| An endpoint type or preset | `crates/current-core/src/providers/` |
| The MCP server | `crates/current-mcp/` |
| The bridge between TSX and Rust | `ext/current-native/` |
| Packaging and release scripts | `packaging/` |
| The copied icon crates | `vendor/` |
| CI, release workflows and issue forms | `.github/` |

## Checks

A change must pass all of these:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo fmt --manifest-path ext/current-native/Cargo.toml --check
cargo clippy --manifest-path ext/current-native/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path ext/current-native/Cargo.toml
nsh check
nsh test
# The generated API types match the Rust types
cargo run -p current-core --example export_types -- --check
# The results the interface tests expect match what the engine computes
cargo run -p current-core --example engine_results -- --check
# The engine’s sentences that the interface tests quote are still in its source
node tests/compare-sentences.mjs
# Every file states the same version
packaging/version.sh
# The engine and the MCP server still build with the oldest Rust they promise
rustup toolchain install 1.89 --profile minimal
cargo +1.89 check --workspace --locked
```

CI also tests the interface in GTK windows and on the real core, on Linux. [docs/development.md](docs/development.md#checks-and-tests) shows how to run those tests. CI builds and starts the Windows app too. The Audit workflow checks the dependencies.

If you changed an API type or route, regenerate the types. If you changed what the engine computes, rewrite the expected results:

```sh
cargo run -p current-core --example export_types
cargo run -p current-core --example engine_results
```

## Code

- Add tests for new behaviour and for the bug you fix. If a change cannot be tested, say why.
- Avoid `unwrap()` and `expect()` on paths that can fail while the app runs. Return an error.
- Document public Rust items.
- Never write an API key to the database, a log, an error message or a test fixture.
- If you change what a metric means, update [docs/metrics.md](docs/metrics.md).

## Interface text

Use sentence case. Name buttons with a verb and an object. An error says what happened and how to fix it. No exclamation marks or emoji.

## Commits and pull requests

- Keep each pull request to one change.
- Write commit subjects that say what changes, such as “Keep the seed when duplicating a simulation”.
- Describe the behaviour before and after, link the issue and list the checks you ran.
- Add screenshots in light and dark for visible changes.
- Add a line under **Unreleased** in [CHANGELOG.md](CHANGELOG.md) when users would notice the change.

Write your own code and text. Do not copy from projects whose licence is incompatible with MIT. Contributions are released under the [MIT licence](LICENSE).
