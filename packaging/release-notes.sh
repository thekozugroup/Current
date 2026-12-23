#!/usr/bin/env bash
#
# Prints the text of the release page: which file to take, how to check it, and the version's section of CHANGELOG.md.
#
#   packaging/release-notes.sh 1.2.3
#   packaging/release-notes.sh Unreleased
set -euo pipefail
cd "$(dirname "$0")/.."

[ "$#" -eq 1 ] || { echo "usage: release-notes.sh <version>" >&2; exit 1; }

# The sentence that introduces the list before there is a release would be wrong on the page of one.
changes=$(awk -v heading="## [$1]" '
  index($0, "## ") == 1 { inside = index($0, heading) == 1; next }
  /^\[[^]]+\]: / { next }
  /^The first release will contain/ { next }
  inside { print }
' CHANGELOG.md)

if [ -z "${changes//[[:space:]]/}" ]; then
  echo "release-notes: CHANGELOG.md has no section for $1" >&2
  exit 1
fi

version=$1
[ "$version" != Unreleased ] || version=$(packaging/version.sh)

cat <<EOF
## Which file to take

| System | File |
| --- | --- |
| macOS 14 or later | \`Current-$version-macos-universal.dmg\` |
| Windows 10 or 11 | \`Current-$version-windows-x64-setup.exe\`, or the \`.zip\` to run it without installing |
| Linux | \`Current-$version-linux-x86_64.flatpak\`, or \`Current-$version-linux-x86_64.tar.gz\` if you have GTK 4.14 and WebKitGTK 6.0 |
| Only the MCP server | \`current-mcp-$version-…\` for your system |

macOS and Windows warn you the first time you open Current, because it has no Apple or Windows certificate yet. The [install steps](https://github.com/thekozugroup/Current#install) show how to open it.

To check that a file was built here, use the [GitHub CLI](https://cli.github.com):

\`\`\`sh
gh attestation verify <file> --repo thekozugroup/Current
\`\`\`

\`SHA256SUMS\` has the checksums of all files.

## What is new

EOF
printf '%s\n' "$changes" | sed '/./,$!d'
