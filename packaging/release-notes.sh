#!/usr/bin/env bash
#
# Prints the section of CHANGELOG.md for a version, without its heading.
#
#   packaging/release-notes.sh 1.2.3
#   packaging/release-notes.sh Unreleased
set -euo pipefail
cd "$(dirname "$0")/.."

[ "$#" -eq 1 ] || { echo "usage: release-notes.sh <version>" >&2; exit 1; }

notes=$(awk -v heading="## [$1]" '
  index($0, "## ") == 1 { inside = index($0, heading) == 1; next }
  /^\[[^]]+\]: / { next }
  inside { print }
' CHANGELOG.md)

if [ -z "${notes//[[:space:]]/}" ]; then
  echo "release-notes: CHANGELOG.md has no section for $1" >&2
  exit 1
fi
printf '%s\n' "$notes" | sed '/./,$!d'
