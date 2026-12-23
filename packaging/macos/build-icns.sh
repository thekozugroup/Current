#!/usr/bin/env bash
#
# Builds the icon for macOS 14 and 15 from the drawings made for each size, so that it stays clear at 16 pixels.
# Native Shell would scale all sizes down from the largest one.
#
#   packaging/macos/build-icns.sh <output.icns>
#
# The files in assets/icon/hicolor/ have the inset of a macOS icon (the tile fills 13/16 of the canvas).
set -euo pipefail
[ "$#" -eq 1 ] || { echo "usage: build-icns.sh <output.icns>" >&2; exit 1; }
icons=$(cd "$(dirname "$0")/../../assets/icon" && pwd -P)

work=$(mktemp -d "${TMPDIR:-/tmp}/build-icns.XXXXXX")
trap 'rm -rf "$work"' EXIT
set=$work/Current.iconset
mkdir "$set"

size() { cp "$icons/hicolor/$1x$1.png" "$set/icon_$2.png"; }
size 16 16x16
size 32 16x16@2x
size 32 32x32
size 64 32x32@2x
size 128 128x128
size 256 128x128@2x
size 256 256x256
size 512 256x256@2x
size 512 512x512
cp "$icons/icon-macos.png" "$set/icon_512x512@2x.png"

iconutil --convert icns --output "$1" "$set"
printf 'Built %s from the drawings for each size\n' "$1"
