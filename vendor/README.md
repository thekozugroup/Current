# Vendored crates

`nsh-icon` and `nsh-icon-lucide` are copies of the crates of the same names, version 0.2.5, as published on crates.io. Their source is [native-shell/nsh-icon](https://github.com/native-shell/nsh-icon), and each folder has its licence.

They are here for one reason. As published, both crates accept any `nsh-core` from 0.7 up. When a `nsh-core` newer than the one this app is built with is released, a fresh build takes the newer one for the icons and the app’s own for everything else, and the app does not compile. The copies require the app’s version, so a build does not depend on what was published last.

The copies differ from the published crates in these lines only:

- `Cargo.toml` of both crates: `nsh-core`, and `nsh-engine` for the tests, are required as `0.10.1`, the version of Native Shell this app is built with.
- `Cargo.toml` of `nsh-icon-lucide`: `nsh-icon` is taken from `../nsh-icon`.
- `Cargo.toml` of both crates: `test = false` and `doctest = false`. The crates’ own tests are their authors’ to run, and building them here would compile the whole Native Shell engine a second time.
- `Cargo.toml.orig` and `.cargo_vcs_info.json` are left out.

`nsh.json` lists both by path, and the root `Cargo.toml` keeps this folder out of the workspace.

## Moving to another version of Native Shell

Change the version in all of these together:

- `nsh-core` and `nsh-engine` in `vendor/nsh-icon/Cargo.toml` and `vendor/nsh-icon-lucide/Cargo.toml`
- `nsh-core` in `ext/current-native/Cargo.toml`
- `version` of `setup-nsh` in `.github/workflows/`
- `NSH_VERSION` and the versions named in `docs/development.md`
- the version of `nsh` named in `CONTRIBUTING.md` and `README.md`
- the Rust version named in those three guides, and `RUSTUP_TOOLCHAIN` in `.github/workflows/`, if the new version needs a newer Rust

If the published icon crates changed as well, copy the new ones here and make the changes above again.
