# Releasing

A version tag starts the [Release workflow](../.github/workflows/release.yml). It builds every download, starts the programs in them and creates a draft release. Nothing is public until a maintainer publishes the draft. Any other run of the workflow is a dry run, which creates no release.

## Cut a release

1. **Set the version.** Use the same version in all of these:

   | File | Field |
   | --- | --- |
   | `nsh.json` | `version`, and add 1 to `build` |
   | `Cargo.toml` | `version` under `[workspace.package]` |
   | `ext/current-native/Cargo.toml` | `version` |

   Then bring the three lock files up to date and check the result. `nsh check` updates `nsh.lock`:

   ```sh
   cargo update --workspace
   cargo update --workspace --manifest-path ext/current-native/Cargo.toml
   nsh check
   packaging/version.sh
   ```

   `build` has to grow with every release: macOS shows it as the build number. `packaging/version.sh` fails if it has not grown since the releases whose tags are in your clone, so run `git fetch --tags` first. The workflow makes the same check.

2. **Update `CHANGELOG.md`.** Rename the `Unreleased` section to `## [1.2.3] - 2027-01-31`, start a new empty `Unreleased` section above it and update the links at the end. `packaging/release-notes.sh` writes the text of the release page: which file to take, how to check it and, under **What is new**, this section. To see it:

   ```sh
   packaging/release-notes.sh 1.2.3
   ```

   When screens changed since the last release, replace the four pictures in `docs/screenshots/` (`overview-light.png`, `overview-dark.png`, `new-simulation.png`, `simulation-graph.png`). The **Screens** workflow draws them on macOS and keeps them as the artifact `screens-macos-26`. The two pictures of the Linux software centre entry, `linux-overview.png` and `linux-new-simulation.png`, come from the artifacts `screens-linux-rest` and `screens-linux-setup-screens` of the **CI** workflow; `nsh.json` names their addresses under `store.linux.screenshots`.

3. **Do a dry run.** Merge the change into `main`. A dry run starts by itself, on a pull request and on `main`, when one of these changes: `Cargo.toml`, `Cargo.lock`, `ext/current-native/Cargo.toml`, `nsh.json`, `nsh.lock`, `LICENSE`, `vendor/`, `assets/icon/`, `.github/workflows/release.yml` or `packaging/` (apart from `macos/screen-mode.swift` and `macos/window-buttons.py`). A new version therefore starts one. To start one by hand, open **Actions**, choose **Release** and **Run workflow**, and leave **dry run** selected. When it has passed, download the `release` artifact from the run and try the files for your own system.

4. **Tag it.** The tag is the version with a `v` in front. The workflow stops if it differs from the files.

   ```sh
   git tag -a v1.2.3 -m "Current 1.2.3"
   git push origin v1.2.3
   ```

   GitHub does not always have a Mac free, and cancels a job that waits for one longer than about 15 minutes. The **Retry** workflow starts it again, up to three times. GitHub often runs its schedule only every few hours, so to save time open **Actions**, choose **Retry** and **Run workflow**.

5. **Review the draft.** It appears under [Releases](https://github.com/thekozugroup/Current/releases) when the workflow has finished. Only maintainers see it there. Check the notes and that there are nine files, then choose **Publish release**.

If something is wrong, delete the draft and the tag, fix it and start again from step 3. Once a release is public, publish a new version instead: people may already have the files and their checksums.

A version with a suffix, such as `1.2.3-beta.1`, becomes a pre-release.

## What a release contains

| File | Contents |
| --- | --- |
| `Current-<version>-macos-universal.dmg` | The app for macOS 14 or later, on Apple silicon and Intel |
| `Current-<version>-windows-x64-setup.exe` | Installer for the current user. It needs no administrator rights |
| `Current-<version>-windows-x64.zip` | The same app to run from any folder |
| `Current-<version>-linux-x86_64.flatpak` | The app for any distribution with Flatpak. It uses the GNOME 50 runtime from Flathub |
| `Current-<version>-linux-x86_64.tar.gz` | The app for systems with GTK 4.14, WebKitGTK 6.0 and glibc 2.39 or later |
| `current-mcp-<version>-macos-universal.tar.gz` | Only the MCP server, on Apple silicon and Intel |
| `current-mcp-<version>-windows-x64.zip` | Only the MCP server |
| `current-mcp-<version>-linux-x86_64.tar.gz` | Only the MCP server, as a static program that runs on any distribution |
| `SHA256SUMS` | Checksums of the other eight |

Before these files are collected, the app on the disk image is started on macOS 26, on macOS 15 and on an Intel Mac.

To check a download, put it in one folder with `SHA256SUMS` and run `sha256sum --check --ignore-missing SHA256SUMS`. On macOS the command is `shasum -a 256 --check --ignore-missing SHA256SUMS`.

A tagged release also gets a signed statement that the Release workflow built its files from that tag. A dry run does not. To check a file, use the [GitHub CLI](https://cli.github.com):

```sh
gh attestation verify <file> --repo thekozugroup/Current
```

Every download has the licence and `THIRD-PARTY-LICENSES.txt`, which `cargo-about` writes from the crates that were compiled in. On Windows, Native Shell adds Microsoft’s shader compiler, `dxcompiler.dll`, with its own licence files beside it. The Windows programs have the C runtime inside and need no Visual C++ Redistributable. The app contains `current-mcp` as well:

| Download | Path of the server |
| --- | --- |
| Disk image | `/Applications/Current.app/Contents/MacOS/current-mcp` |
| Installer | `%LOCALAPPDATA%\Programs\Current\current-mcp.exe` |
| `.zip`, `.tar.gz` | `current-mcp` in the `Current` folder |
| Flatpak | `flatpak run --command=current-mcp io.github.thekozugroup.Current` |

### Flatpak permissions

`linux.flatpak.finishArgs` in `nsh.json` lists everything the app may use outside its sandbox:

| Permission | Reason |
| --- | --- |
| `--share=network` | Reach the model endpoints, including servers on `localhost` |
| `--socket=wayland` | Show the window |
| `--socket=fallback-x11` | Show the window where there is no Wayland |
| `--share=ipc` | Shared memory, which X11 needs to draw at a usable speed |
| `--device=dri` | Draw with the GPU |

There is no access to the home folder. The app keeps its data in `~/.var/app/io.github.thekozugroup.Current/data`.

## What is not signed

There is no Apple or Windows certificate yet. The checksums show that a file is the one from the release. The signed statement shows that the Release workflow built it. Neither stops the warnings below.

- **macOS.** The app has an ad hoc signature. Apple silicon needs one to run a program at all, but it names no developer, so Gatekeeper blocks the first start. People have to allow the app in **System Settings**, **Privacy & Security**.
- **Windows.** The installer and the programs have no signature. SmartScreen shows “Windows protected your PC”, and people have to choose **More info** and **Run anyway**.
- **Linux.** The Flatpak bundle is not signed with a GPG key. `flatpak install` accepts it as a local file.

The app does not update itself. `updater` is not set in `nsh.json`, because an update has to be as trustworthy as the first download. Set it up after signing; the [Native Shell guide](https://nsh.dev/docs/app-updates) describes how. The update archives must be made from the finished app, or an update would remove `current-mcp`.

### Sign and notarize for macOS

You need a membership in the Apple Developer Program, a **Developer ID Application** certificate and an App Store Connect API key.

1. Add these repository secrets under **Settings**, **Secrets and variables**, **Actions**:

   | Secret | Value |
   | --- | --- |
   | `MACOS_CERTIFICATE` | The certificate and its private key, exported as `.p12`, in Base64 |
   | `MACOS_CERTIFICATE_PASSWORD` | The password of the `.p12` file |
   | `MACOS_IDENTITY` | The name of the certificate: `Developer ID Application: …` |
   | `NOTARY_KEY` | The `.p8` file of the API key, in Base64 |
   | `NOTARY_KEY_ID`, `NOTARY_ISSUER` | The identifiers of the API key and its issuer |

2. In the `macos` job, before **Package**, import the certificate into a temporary keychain with `security create-keychain`, `security import` and `security set-key-partition-list`. Pass the secrets to these two steps only.
3. In `packaging/macos/package.sh`, sign again right after `apply-icon.sh`, from the inside out. The icon has to be in place first, because `apply-icon.sh` refuses an app that already has a certificate:

   ```sh
   codesign --force --options runtime --timestamp --sign "$MACOS_IDENTITY" "$app/Contents/MacOS/current-mcp"
   codesign --force --options runtime --timestamp --sign "$MACOS_IDENTITY" "$app"
   ```

   Add `--entitlements` with a file if the app needs any. Start the signed app before you release it: the `runtime` option turns on Hardened Runtime, which these builds have not been tested with.
4. Notarize the finished disk image, and attach the result so that it also opens without a connection:

   ```sh
   codesign --timestamp --sign "$MACOS_IDENTITY" "$dmg"
   xcrun notarytool submit "$dmg" --key notary.p8 --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER" --wait
   xcrun stapler staple "$dmg"
   ```

5. Sign the separate `current-mcp` the same way. Notarize it inside a `.zip`, as a program on its own cannot hold the attached result.
6. Take the warning out of the README.

### Sign for Windows

You need a code signing certificate, or a signing service such as Azure Trusted Signing. The private key of a new certificate is kept on hardware or in a service, so plan for the tool of your provider in place of a file.

1. Add the credentials of the service as repository secrets, and pass them only to the **Package** step of the `windows` job.
2. In `packaging/windows/package.ps1`, sign `Current.exe` and `current-mcp.exe` in `.nsh\out\Current` before `Compress-Archive` and before Inno Setup packs them, then sign the finished installer:

   ```powershell
   signtool sign /fd SHA256 /tr <timestamp server> /td SHA256 /n "<name on the certificate>" <file>
   ```

3. Copy the signed `current-mcp.exe` into its own archive as well.

SmartScreen can go on warning for a while: it trusts a certificate once enough people have run files signed with it.

## Build the downloads yourself

Each system builds its own files, with the script the workflow uses. All of them write to `.nsh/dist/`. Install the tools in [development.md](development.md#prerequisites) and `cargo-about` first:

```sh
cargo install cargo-about --version 0.9.3 --locked
```

**macOS**, with Xcode 26 or later:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
packaging/macos/package.sh
```

**Windows**, in PowerShell 7.4 or later, with Git for Windows and Inno Setup 6 (`winget install JRSoftware.InnoSetup`). The script downloads `rcedit`, a tool that sets the icon and version details of the programs, and checks its checksum:

```powershell
packaging/windows/package.ps1
```

**Linux**, on Ubuntu 24.04. A newer system makes an archive that does not start on older ones:

```sh
sudo apt install musl-tools flatpak flatpak-builder appstream elfutils
rustup target add x86_64-unknown-linux-musl
flatpak --user remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak --user install flathub org.gnome.Platform//50 org.gnome.Sdk//50
packaging/linux/package.sh
```

`packaging/smoke.py` starts the finished programs and checks that they work, as the workflow does. A second build does not give the same bytes, so its checksums differ from the released ones.

## The other workflows

| Workflow | What it does |
| --- | --- |
| [CI](../.github/workflows/ci.yml) | Lints and tests the Rust code on Linux, macOS and Windows. Tests the interface without a window and in GTK windows, also on the real core. Builds and starts the Windows app |
| [Screens](../.github/workflows/screens.yml) | Draws the interface on macOS 15 and macOS 26. It fails if the macOS window buttons are out of line with the sidebar |
| [Audit](../.github/workflows/audit.yml) | Checks the dependencies of everything that ships, on every change to `main`, every pull request and once a day. A failing daily run opens an issue |
| [Retry](../.github/workflows/retry.yml) | Runs jobs on `main` again, once, when GitHub had no machine for them |
| [Icon](../.github/workflows/icon.yml) | Compiles the Icon Composer document and draws previews of it |

Pictures of the interface are files of a run, kept for 30 days: `screens-macos-…` from Screens and `screens-linux-…` from the **GTK windows** jobs of CI.

A newer push to `main` does not cancel the run of the one before, so each pushed commit keeps its result. Retry looks twice an hour for runs that a push started, and acts only when every job that failed had no machine. A run that is still red after that needs a person.

`deny.toml` holds the rules of the audit. A new dependency with a licence that is not on its list fails the Audit workflow. Before you add a licence there, check that it fits an app under the MIT licence, and add it to `packaging/licenses/about.toml` too.

The versions of Rust, `nsh`, `cargo-about` and `cargo-deny` are written in the workflows. Dependabot does not raise them.
