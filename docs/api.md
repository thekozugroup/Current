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
| `simulations/create` | `SimulationCreate` | `Simulation` | Creates a draft. With an `externalKey` that is taken, returns that simulation instead. |
| `simulations/update` | `SimulationUpdate` | `Simulation` | Renames, moves or changes the setup of a simulation. New setup for a failed or cancelled one deletes its results and makes it a draft again. |
| `simulations/duplicate` | `SimulationDuplicate` | `Simulation` | Copies a setup into a new draft, keeping the statement and seed so both can be compared. |
| `simulations/delete` | `IdRequest` | `Deleted` | Deletes a simulation. Stops it first when it is running. |
| `simulations/run` | `RunRequest` | `RunState` | Starts a draft, or a failed or cancelled simulation again from the beginning. Returns at once. |
| `simulations/cancel` | `IdRequest` | `RunState` | Asks a run to stop. What was collected is kept. The status changes within seconds. |
| `simulations/progress` | `IdRequest` | `RunState` | Status, progress and cost of a run. Cheap to poll. |
| `simulations/results` | `IdRequest` | `Results \| null` | Every metric and the written report. Null until the first answers are in. |
| `simulations/graph` | `IdRequest` | `Graph` | Agents with their position, follow links and the state of everyone at each point of the run. |
| `simulations/posts` | `PostsRequest` | `PostList` | Posts, filtered by round, author, theme or kind. |
| `simulations/agent` | `AgentRequest` | `AgentDetail` | One agent with their views over time, posts and connections. |
| `simulations/estimate` | `EstimateRequest` | `Estimate` | Model calls and tokens a setup will need, head counts per segment, warnings, and what keeps it from running. |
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

**Changing a stopped run.** New setup for a failed or cancelled simulation deletes what
that run collected and makes it a draft again, because old answers do not belong to a new
question. A new name or another space changes nothing else.

**Creating once.** Send an `externalKey` of up to 128 characters with
`simulations/create` when a request may be repeated. If a simulation with that key exists,
it is returned as it is and nothing is created. The key is unique in the data folder, and
deleting the simulation frees it. In Rust, `Core::simulation_by_key` looks one up.

**The statement.** When `proposition` is empty, the model writes the statement people are
asked about. It is told not to name factor values, so that the same statement fits a copy
with other values. If a value did get in and you change that factor, the statement is
cleared and written again at the next run. A statement you wrote stays when a factor
changes, and `simulations/estimate` warns when it mentions the old value. Send `id` along
with the setup to get that warning before saving. A new question clears either kind,
unless you send a new statement with it.

**Unknown fields and limits.** A field the API does not know is refused, and `fields` names
it. Texts have limits too, for routes and typed methods alike: 120 characters for a factor
name, 500 for its value, 1,000 for its note, 80 for a segment name, 1,000 for its
description, 1,000 for an outcome question, 200 for an option, 100 for a scale label,
2,000 for an event and 200 for a model name.

**Following a run.** Poll `simulations/progress` about once a second. `status` goes from
`running` to `completed`, `failed` or `cancelled`. `simulations/results`,
`simulations/graph` and `simulations/posts` work during a run too and show what is there
so far. `simulations/results` is `null` until the first answers are in.

**When the final poll fails.** If fewer than half of the people answer it, the run ends as
`failed` and `error` says how many did. The results stay readable: `finalSource` is
`lastRound`, support and mood come from the last round of discussion, and outcomes, which
only the poll measures, have `null` for `latest`, `mean` and `median`. A run with 0 rounds
has no final poll and ends with its first answers.

**Unclear answers.** Current does not guess. When an answer fits none of the allowed values
or more than one, that person is asked once more. What is still unclear counts as missing
and shows up in `reliability.unclearAnswers`. `reliability.copiedExamples` counts replies
that only repeat the format example. With many of those, a `copiedExample` warning says
not to use the result.

**Comparing.** `simulations/compare` lists every part of the setup that differs, the
statement included. `seeds` is separate because two runs normally have different ones.
`clear` means that the 95% interval of a difference (Newcombe's hybrid score interval)
leaves out 0.

**Drawing the graph.** `layout` in `simulations/graph` has a position for every agent, from
0 to 1 in both directions, and their number of followers. People of one segment are
together. The positions belong to the simulation and never change. They are made for an
area half as wide again as it is high, such as 900 by 600: at that size no two people are
less than 20 pixels apart.

**Several processes.** The app and the MCP server share one database. Each can follow and
cancel runs the other started. A run whose process disappeared is marked as failed after
a short while.

**API keys.** `providers/create` and `providers/update` accept `apiKey` or the name of an
environment variable in `apiKeyEnv`. A saved key wins over the variable. Keys are kept in
`secrets.json` in the data folder, readable only by you on macOS and Linux, and no route
returns them. `keySource` tells where a key comes from. A variable that holds an unexpanded
placeholder such as `${OPENAI_API_KEY}` counts as unset.

**Extra headers.** Every header value is treated like a key: it is kept in `secrets.json`,
reads `[hidden]`, and sending `[hidden]` back keeps the stored value. Only the values of
`anthropic-beta`, `anthropic-version`, `http-referer`, `openai-organization`,
`openai-project`, `user-agent` and `x-title` are shown.

**Where a key goes.** Redirects are not followed, so a key only reaches the address you
entered. The error names the address the endpoint pointed to. Plain `http://` is allowed
for model servers on a local network, and `warning` in a provider and in a test result says
when a key is sent to another machine unencrypted. A reply larger than 4 MB is refused.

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
