#!/usr/bin/env bash
#
# Prints the app's version, after checking that every file that states it agrees and that the build number has grown.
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

# `build` has to grow with every release. This sees the releases whose tags are in the clone.
build_of() { sed -n 's/^  "build": \([0-9]*\).*/\1/p' | head -n 1; }
build=$(build_of < nsh.json)
[ -n "$build" ] || fail "nsh.json has no build number"
while read -r tag; do
  [ -n "$tag" ] && [ "$tag" != "v$app" ] || continue
  released=$(git show "$tag:nsh.json" | build_of)
  [ "$build" -gt "${released:-0}" ] || fail "build is $build in nsh.json, but $tag already had $released: raise it"
done < <(git tag --list 'v[0-9]*')
printf '%s\n' "$app"
