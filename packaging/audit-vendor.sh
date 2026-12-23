#!/usr/bin/env bash
#
# Looks for advisories about the crates copied into vendor/, and says when their authors have published newer ones.
#
#   packaging/audit-vendor.sh
#
# `cargo deny` matches advisories against crates from a registry, so it passes over a copy in this repository. This
# checks the same versions as published, in a project made for the purpose. Needs cargo-deny and curl.
set -euo pipefail
cd "$(dirname "$0")/.."

field() { sed -n "s/^$1 = \"\([^\"]*\)\".*/\1/p" "$2" | head -n 1; } # name, Cargo.toml

newest() { # crate
  curl --fail --silent --show-error --retry 3 "https://index.crates.io/${1:0:2}/${1:2:2}/$1" |
    grep '"yanked":false' | sed -n 's/.*"vers":"\([0-9.]*\)".*/\1/p' | sort -V | tail -n 1
}

work=$(mktemp -d "${TMPDIR:-/tmp}/audit-vendor.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/src"
touch "$work/src/lib.rs"
# The requirement is written with or without "=" in front; the version alone is wanted.
native_shell=$(sed -n 's/^nsh-core = "=\{0,1\}\([^"]*\)".*/\1/p' ext/current-native/Cargo.toml)
{
  printf '[package]\nname = "vendored"\nversion = "0.0.0"\nedition = "2024"\nlicense = "MIT"\npublish = false\n\n'
  printf '[workspace]\n\n[dependencies]\nnsh-core = "=%s"\n' "$native_shell"
  for manifest in vendor/*/Cargo.toml; do
    printf '%s = "=%s"\n' "$(field name "$manifest")" "$(field version "$manifest")"
  done
} > "$work/Cargo.toml"
cat "$work/Cargo.toml"

for manifest in vendor/*/Cargo.toml; do
  name=$(field name "$manifest")
  copied=$(field version "$manifest")
  published=$(newest "$name")
  if [ "$published" != "$copied" ]; then
    echo "::warning file=$manifest::$name $published is published, and vendor/ has $copied. See vendor/README.md"
  fi
done

cargo deny --config deny.toml --manifest-path "$work/Cargo.toml" check advisories
