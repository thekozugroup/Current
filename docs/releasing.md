# Releasing

A version tag starts the [Release workflow](../.github/workflows/release.yml). It builds every download, starts the programs in them and creates a draft release. Nothing is public until a maintainer publishes the draft.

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

   `build` has to grow with every release: macOS shows it as the build number. The workflow does not check it.

2. **Update `CHANGELOG.md`.** Rename the `Unreleased` section to `## [1.2.3] - 2027-01-31`, start a new empty `Unreleased` section above it and update the links at the end. The text of the section becomes the release notes. To see them:

   ```sh
   packaging/release-notes.sh 1.2.3
   ```

   For the first release, also make these changes, which describe a project without one:

   - remove the “no release yet” note at the top of `README.md`;
   - remove the sentences that begin “Until the first release is out” in `README.md` and [mcp.md](mcp.md), and keep the build command where it still applies;
   - add `overview-light.png`, `overview-dark.png`, `new-simulation.png` and `simulation-graph.png` to `docs/screenshots/`, and uncomment the two picture blocks in `README.md`.

3. **Do a dry run.** Merge the change into `main`. Open **Actions**, choose **Release** and **Run workflow**, and leave **dry run** selected. When it has passed, download the `release` artifact from the run and try the files for your own system.

4. **Tag it.** The tag is the version with a `v` in front. The workflow stops if it differs from the files.

   ```sh
   git tag -a v1.2.3 -m "Current 1.2.3"
   git push origin v1.2.3
   ```

5. **Review the draft.** It appears under [Releases](https://github.com/thekozugroup/Current/releases) when the workflow has finished. Check the notes and that there are nine files, then choose **Publish release**.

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

To check a download, put it in one folder with `SHA256SUMS` and run `sha256sum --check --ignore-missing SHA256SUMS`. On macOS the command is `shasum -a 256 --check --ignore-missing SHA256SUMS`.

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

There is no Apple or Windows certificate yet. The checksums show that a file is the one from the release. They do not show who built it.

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

**Windows**, in PowerShell 7.4 or later, with Inno Setup 6 (`winget install JRSoftware.InnoSetup`). The script downloads `rcedit`, a tool that puts the icon in the app, and checks its checksum:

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
| [CI](../.github/workflows/ci.yml) | Formatting, lints and tests on all three systems, the interface tests, and an audit of the dependencies |
| [Screens](../.github/workflows/screens.yml) | Pictures of the interface on macOS 15, macOS 26 and Linux. It fails if the macOS window buttons are out of line with the sidebar |
| [Icon](../.github/workflows/icon.yml) | Compiles the Icon Composer document and draws previews of it |

`deny.toml` holds the rules of the audit. A new dependency with a licence that is not on its list fails CI. Before you add a licence there, check that it fits an app under the MIT licence, and add it to `packaging/licenses/about.toml` too.

The versions of Rust, `nsh`, `cargo-about` and `cargo-deny` are written in the workflows. Dependabot does not raise them.
