# Development

## Prerequisites

Every platform needs:

- Git
- Rust from [rustup](https://rustup.rs), 1.97 or later, with `rustfmt` and `clippy`
- Native Shell 0.10.1, the `nsh` command ([installation guide](https://nsh.dev/docs/installation))

Install `nsh` on macOS or Linux:

```sh
curl -fsSL https://nsh.dev/install.sh | NSH_VERSION=v0.10.1 sh
```

On Windows, in PowerShell:

```powershell
$env:NSH_VERSION = "v0.10.1"; irm https://nsh.dev/install.ps1 | iex
```

Without `NSH_VERSION` both install the latest release, which may be newer than the one this app is built with. Check what you have with `nsh --version`. Do not run `nsh upgrade` or `nsh update` in this repository: [vendor/README.md](../vendor/README.md) lists what has to change together when the app moves to another version.

Then add your platform’s tools:

| Platform | Tools |
| --- | --- |
| macOS 14 or later | Xcode command line tools: `xcode-select --install` |
| Windows 10 1809 or later | Visual Studio Build Tools with the “Desktop development with C++” workload and the Windows SDK. If a build cannot find `libclang`, install LLVM |
| Debian, Ubuntu 24.04 or later | `sudo apt install libgtk-4-dev libwebkitgtk-6.0-dev clang` |
| Fedora | `sudo dnf install gtk4-devel webkitgtk6.0-devel clang` |
| Arch | `sudo pacman -S gtk4 webkitgtk-6.0 clang` |

Linux needs GTK 4.14 or later.

## Run the app

```sh
git clone https://github.com/thekozugroup/Current.git
cd Current
nsh run
```

`nsh run` opens the app in the development host for your system and reloads it when TSX files change. The first build compiles the Rust crates and takes a while.

To keep development data apart from your own, set `CURRENT_DATA_DIR` to an empty folder before you start.

## Project layout

| Path | Contents |
| --- | --- |
| `App.tsx` | Entry point of the interface |
| `src/` | Screens, components, state and the API client |
| `tests/` | Interface tests (`*.test.tsx`) |
| `ext/current-native/` | The bridge crate that exposes the Rust core to TSX |
| `crates/current-core/` | Storage, endpoints, simulation engine, metrics and sample data |
| `crates/current-mcp/` | The MCP server |
| `nsh.json`, `theme.json` | App metadata, window settings and colours |
| `assets/` | Icon sources and generated icons |
| `docs/` | Documentation |
| `packaging/` | Scripts that build and check the release files |
| `vendor/` | Copies of two icon crates, explained in [vendor/README.md](../vendor/README.md) |
| `.github/` | Workflows, issue forms and the pull request template |

The root `Cargo.toml` is a workspace for `crates/*`. `ext/current-native` is a workspace of its own, built by `nsh`, so Cargo commands at the root do not include it.

## How the interface talks to the Rust core

1. A screen calls `request(route, body)` from `src/api/client.ts`.
2. The client calls `Current.request(route, body)`, a native module imported from `current-native`.
3. The bridge in `ext/current-native` hands the route and the JSON body to `current_core::dispatch`.
4. The core answers with JSON, or with an error of the form `{ "code", "message" }`.

A simulation run is started on the core’s own runtime and the call returns at once. The interface polls `simulations/progress`. The MCP server links the same core and uses the same database. The routes are listed in [api.md](api.md).

## Checks and tests

Run these from the repository folder before you open a pull request.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The bridge crate is checked separately:

```sh
cargo fmt --manifest-path ext/current-native/Cargo.toml --check
cargo clippy --manifest-path ext/current-native/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path ext/current-native/Cargo.toml
```

Check and test the interface:

```sh
nsh check
nsh test
```

`nsh check` compiles the Rust crates the app uses and type checks the TSX. `nsh test` runs the interface tests without opening a window.

These tests answer the interface from a stand-in for the core, `tests/fake-core.ts`. The stand-in quotes sentences of the engine, and two checks keep it true. The first lists every quoted sentence that is no longer in the engine's source. It needs Node 22 or later:

```sh
node tests/compare-sentences.mjs
```

The second runs the interface on the real core. `nsh test` leaves the hidden folder `tests/.live/` out, because these tests write to a data folder. Give each file a folder of its own:

```sh
CURRENT_DATA_DIR="$(mktemp -d)" nsh test tests/.live/core.test.tsx
```

`tests/.live/lists.test.tsx` and `tests/.live/rules.test.tsx` run small simulations too. Start the endpoint they ask first, with `node tests/.live/endpoint.mjs`, and stop it afterwards. It answers on this computer only.

`tests/.live/results.test.tsx` moves through the pages with the keyboard and measures what is on screen, so it needs a real window: add `--target linux --headless`, as in the next section.

CI runs both.

### Screenshots

With a target, the tests run in the real app and keep pictures of the window as `.nsh/shot-<name>.png`. On Linux, `--headless` draws on a virtual display, which needs Xvfb:

```sh
nsh test tests/screens.test.tsx --target linux --headless
```

GitHub’s Linux runners have only the font DejaVu Sans, which is wider than most. A text that fits on your computer can be cut there, so a test never names the letter at which a text is cut.

### A run against a real endpoint

This example runs a small simulation and prints the report. It stores its data in a temporary folder.

```sh
CURRENT_TEST_BASE_URL=http://localhost:11434/v1 CURRENT_TEST_MODEL=<model> \
  cargo run -p current-core --example simulate
```

Set `CURRENT_TEST_KIND` to `anthropic` for an Anthropic endpoint and `CURRENT_TEST_API_KEY` if a key is needed.

## Regenerate the API types

`src/api/types.ts` and the route table in `docs/api.md` are generated from the Rust types. Do not edit them by hand. After changing a type or a route:

```sh
cargo run -p current-core --example export_types
```

To check that they are up to date without writing:

```sh
cargo run -p current-core --example export_types -- --check
```

## Regenerate the engine's results for the interface's tests

The interface's tests work out results by themselves, in `tests/results/engine-rules.ts`. So that these rules cannot drift from the engine's, two files have the same runs for both:

- `tests/results/engine-cases.json` is written by hand. Each entry of `runs` has the answers of a small group: `first`, `again` (the first answers asked twice), `rounds` and `last` (the final poll). Every list in them has one value for each person, in the same order. `null` is an answer that was not clear, and `"no reply"` stands for none at all. Whoever is missing at the end of a list was not asked before the run ended. People, posts and themes are named by their place, counted from 0. `comparisons` names pairs of runs. `seed` is optional: two runs with the same setup and the same `seed` are compared as such. What a field means when it is left out is in `crates/current-core/src/cases.rs`.
- `tests/results/engine-results.json` is what the engine makes of them: `runs` has the results and `headlines` the row in the list, by the name of the run, and `comparisons` has the pairs by `first / second`. Ids are counted from 1, such as `person-1`. Do not edit it by hand.

The limits that the interface draws, in `src/viz/limits.ts`, are compared with them: a limit changed in the engine fails `tests/results/engine-run.test.ts` until the interface has it too.

A run in these files cannot set its question, statement, background, events, temperature, share of active people, endpoint or model, nor turn off asking the first answers twice. So the names of these parts in `otherDifferences` are not compared.

After changing a rule of the engine or a run:

```sh
cargo run -p current-core --example engine_results
```

Add `-- --check` to only see whether the file is up to date.

## Rebuild the icon

The icons in `assets/icon/` are generated from the SVG files there. The script needs Node 18 or later and the `resvg` renderer:

```sh
cargo install resvg --locked
node assets/icon/build.mjs
```

Set `RESVG` to the renderer’s path if it is not on your `PATH`.

## Package the app

Each system packages its own build. The commands below make a plain package for trying things out. The downloads of a release are built by the release workflow, which also adds the MCP server, the icon and the license notices: see [releasing.md](releasing.md).

```sh
nsh package --target macos --sign -
nsh package --target windows
nsh package --target linux --format flatpak
```

Output goes to `.nsh/out/`.

- macOS: `--sign -` signs ad hoc. The result is not notarized.
- Windows: the installer is written only when Inno Setup 6 is installed (`winget install JRSoftware.InnoSetup`).
- Linux: the bundle is written only when `flatpak-builder` is installed, and it needs the GNOME runtime and SDK.
