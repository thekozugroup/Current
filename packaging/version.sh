#!/usr/bin/env bash
#
# Prints the app's version, after checking that every file that states it agrees.
#
#   packaging/version.sh           check and print the version
#   packaging/version.sh v1.2.3    also check it against a tag
set -euo pipefail
cd "$(dirname "$0")/.."

fail() {
  printf 'version: %s\n' "$1" >&2
  exit 1
}

# The first `"version": "…"` of nsh.json, and the first `version = "…"` of a Cargo.toml.
app=$(sed -n 's/^  "version": "\([^"]*\)".*/\1/p' nsh.json | head -n 1)
crates=$(sed -n 's/^version = "\([^"]*\)".*/\1/p' Cargo.toml | head -n 1)
bridge=$(sed -n 's/^version = "\([^"]*\)".*/\1/p' ext/current-native/Cargo.toml | head -n 1)

[[ $app =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || fail "nsh.json has no usable version: '$app'"
[ "$crates" = "$app" ] || fail "Cargo.toml says $crates, but nsh.json says $app"
[ "$bridge" = "$app" ] || fail "ext/current-native/Cargo.toml says $bridge, but nsh.json says $app"
if [ "$#" -gt 0 ] && [ "$1" != "v$app" ]; then
  fail "the tag is $1, but the files say $app: the tag must be v$app"
fi
printf '%s\n' "$app"
