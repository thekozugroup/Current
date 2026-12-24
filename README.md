<div align="center">
  <img src="assets/icon/icon-macos.png" width="128" alt="Current app icon">
  <h1>Current</h1>
  <p>A desktop app and MCP server that runs a simulated population through a scenario and reports what they decided, felt and talked about.</p>

  <a href="https://github.com/thekozugroup/Current/releases"><img src="https://img.shields.io/github/v/release/thekozugroup/Current?style=flat-square" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/thekozugroup/Current?style=flat-square" alt="MIT license"></a>
  <a href="https://github.com/thekozugroup/Current/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/thekozugroup/Current/ci.yml?branch=main&style=flat-square&label=CI" alt="CI status"></a>
  <img src="https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-555?style=flat-square" alt="Platforms: macOS, Windows, Linux">
</div>

<br>

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/overview-dark.png">
    <img src="docs/screenshots/overview-light.png" width="860" alt="The Overview tab of a finished simulation: a report, support, sentiment, opinion over rounds and decisions as widgets">
  </picture>
</div>

> [!NOTE]
> Current has no release yet. Until the first one, [build it from source](#build-from-source). The install steps below describe the first release.

> [!WARNING]
> Current’s builds are not signed with an Apple or Windows certificate, so macOS and Windows warn you the first time you open the app. The [install steps](#install) show how to open it.

## What it is

You write a question, add background and the variables of your scenario, and describe who is in the population. A language model plays each person: they answer on their own, discuss for a number of rounds, then answer again in private. Current compares the two sets of answers and shows where opinion landed, how it moved and why. It runs on your computer and works with any endpoint that speaks the OpenAI chat completions API or the Anthropic Messages API.

Simulations are kept in spaces, which the sidebar lists with their simulations beneath them. A finished simulation has two tabs. **Overview** is a dashboard of its results. **Simulation** shows the inputs that prompted the run, the outcomes you defined, and the graph of people round by round, with what each of them said.

| New simulation | Simulation |
| --- | --- |
| ![The form for a new simulation](docs/screenshots/new-simulation.png) | ![The Simulation tab: inputs, outputs, the graph of people and their posts](docs/screenshots/simulation-graph.png) |

The screens show example data on macOS 26.

## What you get from a run

The Overview tab is a grid of widgets. Each widget comes in up to three sizes. You can add, remove, resize and reorder them, and go back to the default layout.

| Widget | Why it is there |
| --- | --- |
| Support | The share of people who support the statement, with counts, an interval and the change since the first answers. Answers “how does this land” and shows how much the sample size can bear |
| Opinion over rounds | Shows when opinion moved and which event it moved after |
| Decisions | The choices, scales and open questions you defined, answered by every person |
| Sentiment and Tone | How the scenario feels, which can differ from whether people accept it |
| Agreement | Tells a lukewarm population apart from two camps |
| Minds changed | Shows whether discussion did more than asking twice would |
| Core themes | The reasons behind the numbers, with quotes |
| Segments | Which groups differ from which |
| Leading voices and Notable posts | Who and what drew the most responses |
| Activity and Run details | How much people posted, and what the run took in model calls and time |
| Checks | What was checked about the run and what was found, such as people who gave no clear answer |
| Report | A written summary with its findings |

The formulas are in [docs/metrics.md](docs/metrics.md).

## How a simulation works

1. Current turns your question, background and factors into one statement that people can support or oppose.
2. It builds the population: the model writes names and short biographies around traits drawn from a seed, and Current links the people in a follow network.
3. Every person answers alone. This is the baseline, and by default the question is asked twice to measure answer noise.
4. In each round, the people who are active read a feed, then post, reply, agree, disagree or pass. Events you scheduled reach everyone.
5. Every person answers again in private.
6. Current computes the metrics, and the model names the themes and writes the report.

## Install

Download the file for your system, and `SHA256SUMS`, from the [Releases page](https://github.com/thekozugroup/Current/releases). Before you open the file, [check the download](#check-the-download).

### macOS

Current needs macOS 14 or later.

1. Download `Current-<version>-macos-universal.dmg`. It runs on Apple silicon and Intel Macs.
2. Open it and drag **Current** into **Applications**.
3. Open Current. macOS blocks it because the build is not signed. Close the message.
4. Open **System Settings**, choose **Privacy & Security**, scroll down and click **Open Anyway** next to the note about Current. On macOS 14 you can instead Control-click the app and choose **Open**.

If macOS says the app is damaged, or no **Open Anyway** button appears, open **Terminal** and run this command, which removes the download flag from the app:

```sh
xattr -dr com.apple.quarantine /Applications/Current.app
```

Only do this for a copy you downloaded from this repository’s Releases page and [checked](#check-the-download).

### Windows

Current needs Windows 10 (version 1809 or later) or Windows 11.

1. Download `Current-<version>-windows-x64-setup.exe`. If you would rather not install anything, download the `.zip` instead, unpack it and run `Current.exe`.
2. Run it. If Windows shows “Windows protected your PC”, click **More info**, then **Run anyway**.
3. After installing, start Current from the Start menu.

The Windows downloads are for x64 processors. No Arm version is built or tested.

### Linux

The Flatpak is for 64-bit Intel and AMD processors and works on any distribution with Flatpak.

1. Install Flatpak with your distribution’s package manager. [flatpak.org/setup](https://flatpak.org/setup/) has the steps for each one.
2. Download `Current-<version>-linux-x86_64.flatpak`.
3. Add Flathub, which provides the GNOME runtime the app needs, then install the file. Run these commands in the folder you downloaded it to, and use the file’s actual name:

```sh
flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./Current-<version>-linux-x86_64.flatpak
```

4. Start Current from your app launcher, or run `flatpak run io.github.thekozugroup.Current`.

Without Flatpak, use `Current-<version>-linux-x86_64.tar.gz`. It needs GTK 4.14, WebKitGTK 6.0 and glibc 2.39 or later:

```sh
tar -xzf Current-<version>-linux-x86_64.tar.gz
./Current/Current
```

## Add an endpoint

Current needs a model to run a simulation. To look around first, choose **Load sample space** on the first screen. The sample is written by hand and needs no key.

1. Choose **Add endpoint…** on the first screen, or in **Settings**.
2. Under **Service**, choose a service (OpenAI, Anthropic, OpenRouter, Ollama, LM Studio and others) or a custom endpoint with your own base URL.
3. Enter an API key if the endpoint needs one and choose a default model. Choose **Test connection**, then **Add endpoint**.

A run makes many model calls, and a paid endpoint charges for them. [docs/providers.md](docs/providers.md) covers each endpoint and where keys are stored.

## Run your first simulation

1. Choose **New simulation**, on the first screen or in the sidebar.
2. Under **What do you want to find out?**, write your question, for example “How will members react if the co-op raises its annual fee from $40 to $55?” **Background (optional)** and **Factors (optional)** can stay empty.
3. Check **Model**. A simulation starts with 24 people and 6 rounds, which you can change under **People** and **Discussion**.
4. Read the estimate of model calls at the bottom, then choose **Run**. **Overview** shows the progress, and **Stop** ends the run after you confirm. You can use other apps meanwhile: Current notifies you when the run is over.
5. When the run finishes, read the results on **Overview**: start with **Report** and **Support**, then check **Checks** for anything that limits them. Open **Simulation** and select a person to read what they said.

To keep a copy, use **Export** for a Markdown report or the data as JSON. To compare two finished simulations, open their space.

## Check the download

The builds have no Apple or Windows certificate, so check the file against `SHA256SUMS` before you open it. Run the command in the folder that holds both files.

| System | Command |
| --- | --- |
| macOS | `shasum -a 256 --check --ignore-missing SHA256SUMS` |
| Linux | `sha256sum --check --ignore-missing SHA256SUMS` |

Your file should be listed with `OK`. On Windows, run these in PowerShell with the name of your file, and check that the two long values match (capital letters do not matter):

```powershell
Get-FileHash .\Current-<version>-windows-x64-setup.exe
Select-String "windows-x64-setup.exe" .\SHA256SUMS
```

A match means the file is the one in the release. It does not show who built it.

A release also carries a signed statement of where its files were built. To check it, run this with the [GitHub CLI](https://cli.github.com):

```sh
gh attestation verify <file> --repo thekozugroup/Current
```

## Update

Current does not look for updates. To hear about new versions, watch this repository’s releases on GitHub (**Watch**, **Custom**, **Releases**). Quit Current, download the new version, [check it](#check-the-download) and install it over the old one:

| Installed from | How to update |
| --- | --- |
| Disk image | Drag the new **Current** into **Applications** and replace the old one. macOS blocks it once again, as on the first install |
| Windows installer | Run the new installer |
| `.zip` or `.tar.gz` | Unpack it and use the new folder in place of the old one |
| Flatpak | `flatpak install --user --reinstall ./Current-<version>-linux-x86_64.flatpak` |

Your spaces, simulations, endpoints and keys are kept. If you use `current-mcp`, update it too and restart your MCP client.

### Go back to an older version

When a new version changes the format of the database, it first saves a copy named `current.backup-v<n>.db` in the data folder, where `<n>` is the number of the old format. An older version cannot open the changed database. To go back:

1. Quit Current and every MCP client that runs `current-mcp`.
2. In the data folder (**Settings**, **General**, **Data folder**), move `current.db` to another folder, with `current.db-wal` and `current.db-shm` if they are there.
3. Rename the backup with the highest number to `current.db`.
4. Install the older version.

Anything you made after the update is not in the backup. If there is no new backup, the format did not change: install the older version and keep the database as it is.

## Remove Current

Removing the app leaves your data and keys on the computer. To remove them for good, delete the app and then its folders. This cannot be undone.

| System | Remove the app | Then delete |
| --- | --- | --- |
| macOS | Move **Current** from **Applications** to the Trash | `~/Library/Application Support/Current` and `~/Library/Application Support/io.github.thekozugroup.Current` |
| Windows | Uninstall **Current** in **Settings**, **Apps**, or delete the unzipped folder | `%APPDATA%\Current` (the data is in its `data` folder) and `%APPDATA%\io.github.thekozugroup.Current` |
| Linux, archive | Delete the `Current` folder | `~/.local/share/current` and `~/.local/share/io.github.thekozugroup.Current` |
| Linux, Flatpak | `flatpak uninstall --user --delete-data io.github.thekozugroup.Current` | Nothing more. The command deletes the data |

The first folder in each row holds the database, its backups and `secrets.json` with your API keys. The second holds window and layout choices and logs. Also:

- If you set `CURRENT_DATA_DIR` or `--data-dir`, delete that data folder too.
- Delete any separate copy of `current-mcp` and its entry in your MCP client’s settings.
- To make sure a key can no longer be used, revoke it with the service that issued it.

## Use it from an agent

`current-mcp` is an MCP server that lets an agent create simulations, run them, read the results and compare two runs. It uses the same data folder as the app, so a simulation made in one shows up in the other. Keep the app and the server at the same version when they share that folder.

An agent cannot add or change an endpoint or a key: you add endpoints in the app’s Settings or with `/path/to/current-mcp providers add`. The server also caps how many runs an agent has going at once and how many requests it can send to your endpoint, for one run and in total, until you raise the limits.

Every release has the server as a download of its own (`current-mcp-<version>-...`), and the app’s downloads contain it. Until the first release is out, build it from source. You need Git and Rust 1.89 or later:

```sh
git clone https://github.com/thekozugroup/Current.git
cd Current
cargo build --release -p current-mcp
```

Then point your MCP client at the binary, which `cargo` puts in `target/release`:

```json
{
  "mcpServers": {
    "current": {
      "command": "/path/to/current-mcp"
    }
  }
}
```

[docs/mcp.md](docs/mcp.md) has the configuration for each client, the tools, the limits and how to run the server next to the Flatpak app.

## Build from source

You need Git, Rust 1.97 or later, the Native Shell command `nsh` 0.10.1 and your platform’s build tools. Then run:

```sh
git clone https://github.com/thekozugroup/Current.git
cd Current
nsh run
```

[docs/development.md](docs/development.md) lists the prerequisites, tests and packaging commands.

## Repository layout

| Folder | Contents |
| --- | --- |
| `App.tsx`, `src/` | The interface, written in TSX for [Native Shell](https://nsh.dev) |
| `ext/current-native/` | The bridge from the interface to Rust |
| `crates/current-core/` | The simulation engine, metrics, endpoints and SQLite storage, in Rust |
| `crates/current-mcp/` | The MCP server |
| `tests/` | Interface tests |
| `assets/`, `packaging/`, `vendor/` | Icons, release scripts and two copied icon crates |
| `docs/`, `.github/` | Guides, and the CI and release workflows |

## Limits

Current reports the reactions of simulated people. It does not forecast what real people will do. Models tend to give less varied and more agreeable answers than people, and two models can give different results for the same setup. Use a run to find objections and segments worth testing with real people, and to compare versions of a scenario. Read [the limits of the metrics](docs/metrics.md#limits) before you rely on a number.

## Acknowledgements

- [MiroFish](https://github.com/666ghj/MiroFish) prompted this project. Current is an independent implementation and shares no code with it.
- [Native Shell](https://nsh.dev) provides the native interface and the Rust runtime.
- Research the design draws on:
  - Park et al., “Generative Agent Simulations of 1,000 People”, [arXiv:2411.10109](https://arxiv.org/abs/2411.10109)
  - Park et al., “Generative Agents: Interactive Simulacra of Human Behavior”, [arXiv:2304.03442](https://arxiv.org/abs/2304.03442)
  - Yang et al., “OASIS: Open Agent Social Interaction Simulations with One Million Agents”, [arXiv:2411.11581](https://arxiv.org/abs/2411.11581)

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md). Report security problems as described in [SECURITY.md](SECURITY.md). Changes are listed in [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE). Copyright Current contributors.
