# Changelog

All notable changes to this project are documented here. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-24

### Added

- Desktop app for macOS, Windows and Linux, with light and dark appearance.
- Spaces that group related simulations, listed in the sidebar with their simulations beneath them.
- Simulations defined by a question, background, factors, segments of people, outcomes, timed events and a number of rounds.
- Endpoints for the OpenAI chat completions API and the Anthropic Messages API, with a list of known services and model lists. Keys are saved apart from the database, in a file that only your user account can read on macOS and Linux.
- A simulation engine with first answers, discussion over a follow network, a private final poll and a check of how much answers change when asked twice.
- An Overview tab with a dashboard of widgets in three sizes that you can add, remove, resize and reorder: support, opinion over rounds, decisions, sentiment, tone, agreement, minds changed, core themes, segments, leading voices, notable posts, activity, checks, run details and a written report.
- A Simulation tab with the inputs, the outcomes and the graph of people round by round, with each person’s history.
- Counts of unclear answers and missing replies beside every share, and a warning where they could change a result.
- Comparison of two simulations, with intervals and plain words.
- Export as Markdown or JSON.
- An estimate of model calls before a run.
- A sample space that works without an API key.
- `current-mcp`, an MCP server that shares data with the app, with limits on runs and on requests to your endpoint.
- Text that follows the system’s text size, and a **Text size** setting on macOS.
- A question before quitting while a run started in the app is still going.
- A question before stopping a run.
- A notification when a run finishes or fails while you use another app.
- A question before a saved key or header goes to a new host.
- A connection test, which also works without a model.
- The report at the top of the **Overview** tab.
- A notice above the numbers when a result must not be used.
- Marks in `list_simulations` on results that must not be used.

[Unreleased]: https://github.com/thekozugroup/Current/compare/v0.1.0...main
[0.1.0]: https://github.com/thekozugroup/Current/releases/tag/v0.1.0
