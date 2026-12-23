# MCP server

`current-mcp` lets an agent create and run Current simulations as one step of a larger
task. A simulation is a population of model-written personas that reads a scenario, talks
it over for a few rounds and is polled before and after. You might use it to see how a
price change, announcement or policy could be received, or to compare two wordings.

The results are simulated reactions. They are not a forecast of what real people will do.

The server speaks the [Model Context Protocol](https://modelcontextprotocol.io) over
stdio. It shares its database with the desktop app, so a simulation made in one shows up
in the other.

## Get the binary

Build it from source with a recent Rust toolchain:

```sh
git clone https://github.com/thekozugroup/Current.git
cd <the cloned folder>
cargo build --release -p current-mcp
```

The binary is `target/release/current-mcp` (`current-mcp.exe` on Windows). The examples
below use `/path/to/current-mcp`; replace it with the full path to your copy.

> **[To be completed by the orchestrator: how to get `current-mcp` from a release
> download.]**

## Configure your client

A run needs a model endpoint. If it takes an API key, the key must be in the
**environment of the server process**, which your client sets when it starts the server.
Exporting a variable in a terminal is not enough for a client started from the dock or
the start menu. Local servers such as Ollama need no key, so you can leave the `env`
parts out.

### Claude Code

```sh
claude mcp add --env OPENAI_API_KEY="$OPENAI_API_KEY" --transport stdio current \
  -- /path/to/current-mcp
```

Keep another option, such as `--transport stdio`, between `--env` and the server name.
Add `--scope user` to use the server in every project. This command stores the value of
the key in Claude Code's settings. To keep it out of the file, use a project `.mcp.json`
that refers to the variable:

```json
{
  "mcpServers": {
    "current": {
      "command": "/path/to/current-mcp",
      "env": { "OPENAI_API_KEY": "${OPENAI_API_KEY}" }
    }
  }
}
```

[Claude Code MCP documentation](https://code.claude.com/docs/en/mcp)

### Claude Desktop

Open Settings, then Developer, then Edit config. The file is
`~/Library/Application Support/Claude/claude_desktop_config.json` on macOS and
`%APPDATA%\Claude\claude_desktop_config.json` on Windows.

```json
{
  "mcpServers": {
    "current": {
      "command": "/path/to/current-mcp",
      "env": { "OPENAI_API_KEY": "your key" }
    }
  }
}
```

Quit Claude Desktop completely and open it again. On Windows, write backslashes in the
path twice.
[Connecting local servers](https://modelcontextprotocol.io/docs/develop/connect-local-servers)

### Codex

In `~/.codex/config.toml`:

```toml
[mcp_servers.current]
command = "/path/to/current-mcp"
env_vars = ["OPENAI_API_KEY"]   # forwarded from your environment
tool_timeout_sec = 600          # the default of 60 is too short for a run
```

[Codex MCP documentation](https://developers.openai.com/codex/mcp)

### Cursor

In `~/.cursor/mcp.json` for every project, or `.cursor/mcp.json` for one:

```json
{
  "mcpServers": {
    "current": {
      "command": "/path/to/current-mcp",
      "env": { "OPENAI_API_KEY": "${env:OPENAI_API_KEY}" }
    }
  }
}
```

[Cursor MCP documentation](https://cursor.com/docs/mcp)

### Options

| Option | Meaning |
|---|---|
| `--data-dir <path>` | Folder with the database and keys file. `CURRENT_DATA_DIR` does the same |
| `--version` | Print the version |
| `--help` | Print the options |
| `CURRENT_MCP_LOG` | Environment variable: `error`, `warn` (default), `info` or `debug`. Logs go to stderr |

## Long runs

A run makes many model calls and can take minutes.

- `run_simulation` and `simulate` wait up to `timeout_seconds` (300 by default, at most
  3600). If time runs out they return the progress, and
  `get_simulation` with `wait_seconds` carries on waiting.
- If your client stops waiting sooner than that, pass a smaller `timeout_seconds`, or use
  `run_simulation` with `wait: false`.
- Cancelling a request stops the waiting, not the run. Use `cancel_simulation` to stop a
  run.
- **A run lives in the server process.** When the client closes the server, runs that the
  server started are stopped and saved as cancelled, with what they had collected. If the
  process is killed outright, the run is later shown as failed with "Interrupted".
- Clients that ask for progress notifications get them while a call waits.

## Tools

`space` and `provider` arguments take an id or an exact name.

| Tool | Arguments | What it does |
|---|---|---|
| `list_spaces` | none | Lists spaces, which are projects that group simulations |
| `create_space` | `name`, `description?` | Creates a space |
| `list_providers` | none | Lists model endpoints. Never returns keys |
| `add_provider` | `name`, `kind` (`openai` or `anthropic`), `base_url`, `default_model`, `api_key_env?`, `headers?` | Adds an endpoint |
| `list_simulations` | `space?` | Lists simulations, newest first |
| `create_simulation` | `space`, `name`, `question`, `context?`, `factors?`, `population?`, `outcomes?`, `events?`, `rounds?`, `provider?`, `model?`, `proposition?`, `temperature?`, `concurrency?`, `active_share?`, `stability_check?`, `seed?` | Creates a draft. An unknown space name creates the space. `provider` may be left out when there is only one |
| `duplicate_simulation` | `id`, `name?`, `changes?` | Copies a setup, optionally changing factors, events, rounds, population size, provider or model |
| `estimate_simulation` | `id` | Expected model calls, tokens and warnings |
| `run_simulation` | `id`, `wait?`, `timeout_seconds?` | Runs a draft, or a failed or cancelled simulation again |
| `simulate` | the arguments of `create_simulation`, `timeout_seconds?` | Creates, runs and waits in one call |
| `get_simulation` | `id`, `wait_seconds?` | Setup, status and progress |
| `get_results` | `id`, `detail?` (`summary` or `full`) | Results. `full` adds every metric |
| `get_transcript` | `id`, `round?`, `agent?`, `theme?`, `limit?`, `offset?` | What the simulated people wrote |
| `compare_simulations` | `a`, `b` | Differing factors and changes (`b` minus `a`) with 95% intervals |
| `cancel_simulation` | `id` | Stops a run and keeps what was collected |
| `delete_simulation` | `id` | Deletes a simulation and its results |

The shapes of the nested arguments:

- `factors`: `[{ "name", "value", "note"? }]`
- `population`: `{ "size"?: 4 to 200, "segments"?: [{ "name", "description"?, "share" }] }`
- `outcomes`: `[{ "kind": "choice" | "scale" | "open", "prompt", "options"?, "scale_min"?, "scale_max"?, "min_label"?, "max_label"? }]`
- `events`: `[{ "round", "content" }]`
- `changes`: `{ "factors"?, "remove_factors"?, "events"?, "rounds"?, "population_size"?, "provider"?, "model"? }`.
  Factors are matched by name: an existing name gets the new value, a new name is added.
  `events` replaces the whole list.

Each tool returns a short Markdown text and the same facts as structured content. A tool
that fails returns a result marked as an error, naming the arguments to fix and what to
do next.

## Example: test a price change

Ask the agent something like: "We are thinking of raising our plan from $39 to $49.
Simulate how customers would take it, then check whether $44 does better."

**1. Make sure there is an endpoint.** The agent calls `list_providers`. If it is empty:

```json
{ "name": "add_provider", "arguments": {
    "name": "OpenAI", "kind": "openai",
    "base_url": "https://api.openai.com/v1",
    "default_model": "a model your account can use",
    "api_key_env": "OPENAI_API_KEY" } }
```

**2. Run the first variant.**

```json
{ "name": "simulate", "arguments": {
    "space": "Pricing", "name": "Team plan at $49",
    "question": "Would current customers accept the new price?",
    "context": "Project tool for small teams. The price has not changed in two years.",
    "factors": [{ "name": "Price", "value": "$49 a month, up from $39" }],
    "population": { "size": 30, "segments": [
      { "name": "Long-time customers", "share": 60 },
      { "name": "Joined this year", "share": 40 } ] },
    "outcomes": [{ "kind": "choice", "prompt": "What will you do?",
      "options": ["Stay on the plan", "Downgrade", "Cancel"] }],
    "rounds": 4 } }
```

**3. Copy it and change one thing.** Do this after the first run, so that the copy keeps
the same proposition and seed and the two can be compared.

```json
{ "name": "duplicate_simulation", "arguments": {
    "id": "the id from step 2", "name": "Team plan at $44",
    "changes": { "factors": [{ "name": "Price", "value": "$44 a month, up from $39" }] } } }
```

**4. Run the copy** with `run_simulation`, then **compare**:

```json
{ "name": "compare_simulations", "arguments": { "a": "first id", "b": "second id" } }
```

The reply lists the factor that differs, the change in support and in each option with a
95% interval, and says when a change is not clearly different from zero. With 30 people
the intervals are wide, and they cover sample size only, not how close simulated people
are to real customers. Treat a result as a lead to check with real people.

`get_transcript` shows the reasons behind the numbers, and `get_results` on each
simulation gives themes, segments and reliability warnings.

## Where data lives

The server and the desktop app use the same folder:

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/Current` |
| Linux | `~/.local/share/current` |
| Windows | `%APPDATA%\Current\data` |

It holds `current.db` (SQLite) and `secrets.json`. `--data-dir` or `CURRENT_DATA_DIR`
selects another folder; use the same one for the app and the server. A sandboxed install
of the app, such as a Flatpak, keeps its data under `~/.var/app/`, so point the server
there to share it.

## How keys are handled

- No tool accepts an API key, and no tool returns one.
- `add_provider` takes only the **name** of an environment variable, and rejects values
  that look like a key. It also rejects headers that carry credentials.
- If you paste a key into a conversation with an agent, revoke it. Refusing it here does
  not remove it from the conversation.
- Keys saved in the desktop app are kept in `secrets.json` in the data folder, readable
  only by you on macOS and Linux. The server can run simulations with them.
- A provider that names an environment variable sends that variable's value to its base
  URL. An agent that can call `add_provider` chooses both, so give the server only the
  keys it needs, and keep your client's approval prompt for `add_provider` turned on.
