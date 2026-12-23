# API

Everything Current can do goes through one function in the `current-core` crate:

```rust
pub async fn dispatch(route: &str, body: &str) -> Result<String, ApiError>
```

The desktop app calls it over its native bridge. The body and the reply are JSON. An
empty body counts as `{}`. The function can be awaited from any thread and any executor,
because the work happens on a runtime the crate owns. It never waits for a simulation to
finish: `simulations/run` starts the run and returns.

The types below live in [`src/api/types.ts`](../src/api/types.ts). Its `Routes` interface
maps each route name to `{ request, response }`.

## Routes

<!-- routes:start -->

| Route | Request | Response | What it does |
|---|---|---|---|
| `app/info` | `Empty` | `AppInfo` | Version, data folder and whether there is any data yet. |
| `app/sample/load` | `Empty` | `SampleLoaded` | Adds the sample space, or finds it when it is already there. |
| `spaces/list` | `Empty` | `Array<Space>` | Every space, oldest first. |
| `spaces/create` | `SpaceCreate` | `Space` | Creates a space. |
| `spaces/update` | `SpaceUpdate` | `Space` | Renames a space or changes its notes. |
| `spaces/delete` | `IdRequest` | `Deleted` | Deletes a space with all its simulations. |
| `providers/presets` | `Empty` | `Array<ProviderPreset>` | Starting values for common endpoints. |
| `providers/list` | `Empty` | `Array<Provider>` | Every configured provider, oldest first. |
| `providers/create` | `ProviderDraft` | `Provider` | Adds a provider. |
| `providers/update` | `ProviderUpdate` | `Provider` | Changes a provider. |
| `providers/delete` | `IdRequest` | `Deleted` | Deletes a provider and its saved key. Results of past runs stay. |
| `providers/test` | `ProviderProbe` | `ProviderTestResult` | Sends one small request. Reports the time it took or the endpoint's error. |
| `providers/models` | `ProviderProbe` | `ModelList` | Asks an endpoint which models it offers. Does not save them. |
| `simulations/list` | `SimulationListRequest` | `Array<SimulationSummary>` | Simulations of one space or of all, newest first. |
| `simulations/get` | `IdRequest` | `Simulation` | One simulation with its setup. |
| `simulations/create` | `SimulationCreate` | `Simulation` | Creates a draft. |
| `simulations/update` | `SimulationUpdate` | `Simulation` | Renames, moves or changes the setup of a simulation. |
| `simulations/duplicate` | `SimulationDuplicate` | `Simulation` | Copies a setup into a new draft, keeping the statement and seed so both can be compared. |
| `simulations/delete` | `IdRequest` | `Deleted` | Deletes a simulation. Stops it first when it is running. |
| `simulations/run` | `IdRequest` | `RunState` | Starts a draft, or a failed or cancelled simulation again from the beginning. Returns at once. |
| `simulations/cancel` | `IdRequest` | `RunState` | Asks a run to stop. What was collected is kept. The status changes within seconds. |
| `simulations/progress` | `IdRequest` | `RunState` | Status, progress and cost of a run. Cheap to poll. |
| `simulations/results` | `IdRequest` | `Results \| null` | Every metric and the written report. Null until the first answers are in. |
| `simulations/graph` | `IdRequest` | `Graph` | Agents, follow links and the state of everyone at each point of the run. |
| `simulations/posts` | `PostsRequest` | `PostList` | Posts, filtered by round, author, theme or kind. |
| `simulations/agent` | `AgentRequest` | `AgentDetail` | One agent with their views over time, posts and connections. |
| `simulations/estimate` | `EstimateRequest` | `Estimate` | Model calls and tokens a setup will need, head counts per segment, and warnings. |
| `simulations/compare` | `CompareRequest` | `Comparison` | Differences between two simulations, with intervals. |
| `simulations/export` | `ExportRequest` | `ExportedFile` | A Markdown report or a JSON file, as text for the caller to save. |
| `population/suggest` | `PopulationSuggest` | `SuggestedPopulation` | Segments that fit a question, suggested by the chosen model. |

<!-- routes:end -->

## Errors

```json
{
  "code": "invalid",
  "message": "Choose between 0 and 20 rounds.",
  "fields": [{ "field": "config.rounds", "message": "Choose between 0 and 20 rounds." }]
}
```

| Code | Meaning |
|---|---|
| `invalid` | The request has a problem. `fields` names each one, for example `config.outcomes[0].options` |
| `not_found` | The record or route does not exist |
| `conflict` | Not possible in the current state, such as starting a run twice |
| `provider` | The model endpoint failed or refused |
| `storage` | The data folder could not be read or written |
| `internal` | A bug in Current |

`message` is written for people and safe to show. It never contains an API key.

## Things worth knowing

**Drafts and runs.** `simulations/create` and `simulations/update` accept an unfinished
setup and only reject values that are out of range. `simulations/run` checks that it is
complete. A completed simulation keeps its setup: use `simulations/duplicate` to change
something and run again. The copy keeps the statement and the seed, so
`simulations/compare` shows the effect of what you changed.

**Following a run.** Poll `simulations/progress` about once a second. `status` goes from
`running` to `completed`, `failed` or `cancelled`. `simulations/results`,
`simulations/graph` and `simulations/posts` work during a run too and show what is there
so far. `simulations/results` is `null` until the first answers are in.

**Several processes.** The app and the MCP server share one database. Each can follow and
cancel runs the other started. A run whose process disappeared is marked as failed after
a short while.

**API keys.** `providers/create` and `providers/update` accept `apiKey` or the name of an
environment variable in `apiKeyEnv`. A saved key wins over the variable. Keys are kept in
`secrets.json` in the data folder, readable only by you on macOS and Linux, and no route
returns them. `keySource` tells where a key comes from. Headers whose names look like credentials
are treated the same way: their value reads `[hidden]`, and sending `[hidden]` back keeps
the stored value.

**Connection tests.** `providers/test` and `providers/models` take a saved provider
(`id`), unsaved form values (`draft`), or both, in which case the draft goes on top. A
failed test is a normal reply with `ok: false` and the reason in `error`.

**Shares.** Every share comes as `{ count, total, share, low, high }`. `share` runs from
0 to 1, `low` and `high` are a 95% Wilson interval. The interval covers sample size only.
It says nothing about how close simulated people are to real ones.

**Data folder.** `app/info` returns it. Set `CURRENT_DATA_DIR` to use another one.

## Using it from Rust

`current_core::Core` has the same operations as typed methods, without JSON:

```rust
let core = Core::global()?;
let state = core.run_simulation(&id)?;
let done = core.wait(&id, |state| eprintln!("{}", state.progress.message)).await?;
let results = core.results(&id)?;
```

## Changing the API

Routes are listed once, in `crates/current-core/src/api/mod.rs`. The TypeScript types and
the table above are generated from there:

```sh
cargo run -p current-core --example export_types
```

To check that both are up to date without writing anything, which `cargo test` also does:

```sh
cargo run -p current-core --example export_types -- --check
```

## Trying a real endpoint

```sh
CURRENT_TEST_BASE_URL=http://localhost:11434/v1 CURRENT_TEST_MODEL=llama3.1 \
  cargo run -p current-core --example simulate
```

Set `CURRENT_TEST_API_KEY` when the endpoint needs a key, and `CURRENT_TEST_KIND=anthropic`
for the Anthropic protocol.
