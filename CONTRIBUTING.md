# Contributing

Thanks for helping with Current. This page covers setup, the checks a change must pass and how to send it.

By taking part you agree to the [code of conduct](CODE_OF_CONDUCT.md).

## Report a bug or suggest a change

[Open an issue](https://github.com/thekozugroup/Current/issues/new/choose) and pick a form. Search existing issues first. Remove API keys and private text from anything you paste. For security problems, follow [SECURITY.md](SECURITY.md) and do not open a public issue.

For a large change, open an issue before you write the code so we can agree on the approach.

## Set up

You need Git, Rust 1.97 or later, `nsh` 0.10.1 and:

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
```

If you changed an API type or route, also regenerate the types:

```sh
cargo run -p current-core --example export_types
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
