#!/usr/bin/env bash
#
# Writes the licence notices of the third-party code in a download.
#
#   packaging/licenses/build.sh app <output> <target>...    the app and current-mcp
#   packaging/licenses/build.sh mcp <output> <target>...    current-mcp alone
#
# Needs cargo-about 0.9. For `app`, run `nsh package` first: it generates the project the notices are read from.
set -euo pipefail
cd "$(dirname "$0")/../.."

[ "$#" -ge 3 ] || { echo "usage: build.sh app|mcp <output> <target>..." >&2; exit 1; }
kind=$1
output=$2
shift 2

targets=()
for target in "$@"; do targets+=(--target "$target"); done

part=$output.part
trap 'rm -f "$part"' EXIT

section() { # title, manifest
  printf '\n================================================================================\n%s\n' "$1"
  # Through a file: under PowerShell, cargo-about refuses to write to anything but a console or a file it opens.
  cargo about generate --fail "${targets[@]}" --config packaging/licenses/about.toml \
    --manifest-path "$2" --output-file "$part" packaging/licenses/about.hbs
  cat "$part"
}

{
  echo "Current is released under the MIT licence. It contains the third-party code listed here, under these licences."
  if [ "$kind" = app ]; then
    case $1 in
      *-darwin) runner=macos-app ;;
      *-windows-*) runner=windows-app ;;
      *) runner=linux-app ;;
    esac
    # `nsh package` writes the first folder and `nsh run` and `nsh test` the second. Both name the same crates.
    project=.nsh/rust-describe
    [ -f "$project/$runner/Cargo.toml" ] || project=.nsh/rust
    section "The app" "$project/$runner/Cargo.toml"
  fi
  section "current-mcp" crates/current-mcp/Cargo.toml
} > "$output"
printf 'Wrote %s (%s lines)\n' "$output" "$(wc -l < "$output" | tr -d ' ')"
