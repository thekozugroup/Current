#!/usr/bin/env bash
#
# Builds the Linux downloads for this machine's processor: the app as a Flatpak and as an archive, and current-mcp on
# its own.
#
#   packaging/linux/package.sh
#
# Writes to .nsh/dist/. Needs `nsh` and the packages in docs/development.md, and also cargo-about, musl-tools, flatpak,
# flatpak-builder, appstream and the GNOME runtime. docs/releasing.md has the commands that install them.
set -euo pipefail
cd "$(dirname "$0")/../.."

version=$(packaging/version.sh)
id=io.github.thekozugroup.Current
arch=$(uname -m)
out=.nsh/out
dist=.nsh/dist
work=.nsh/packaging-linux
rm -rf "$work"
mkdir -p "$work" "$dist"

echo "::group::Build current-mcp"
# musl makes a static program, which runs on any distribution and inside the Flatpak.
cargo build --release --locked --package current-mcp --target "$arch-unknown-linux-musl"
mcp=target/$arch-unknown-linux-musl/release/current-mcp
echo "::endgroup::"

echo "::group::Build Current"
nsh package --target linux --format flatpak
echo "::endgroup::"

echo "::group::Complete and archive Current"
cp "$mcp" LICENSE "$out/Current/"
packaging/licenses/build.sh app "$out/Current/THIRD-PARTY-LICENSES.txt" "$arch-unknown-linux-gnu"
# The Flatpak manifest reads this archive.
tar -czf "$out/Current.tar.gz" --owner=0 --group=0 --numeric-owner -C "$out" Current
cp "$out/Current.tar.gz" "$dist/Current-$version-linux-$arch.tar.gz"
echo "::endgroup::"

echo "::group::Build the Flatpak"
manifest=$out/flatpak/$id.yml
# Puts current-mcp on the sandbox's PATH: `flatpak run --command=current-mcp <id>`.
if ! grep -q 'bin/current-mcp' "$manifest"; then
  sed -i "s|^\( *\)- ln -s \.\./lib/$id/Current /app/bin/Current\$|&\n\1- ln -s ../lib/$id/current-mcp /app/bin/current-mcp|" "$manifest"
  grep -q 'bin/current-mcp' "$manifest" || { echo "The Flatpak manifest has a new form: $manifest" >&2; exit 1; }
fi
cat "$manifest"
flatpak-builder --force-clean --disable-rofiles-fuse --state-dir="$work/state" --repo="$work/repo" "$work/build" "$manifest"
flatpak build-bundle --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo \
  "$work/repo" "$dist/Current-$version-linux-$arch.flatpak" "$id"
echo "::endgroup::"

echo "::group::Pack current-mcp"
name=current-mcp-$version-linux-$arch
mkdir "$work/$name"
cp "$mcp" LICENSE "$work/$name/"
packaging/licenses/build.sh mcp "$work/$name/THIRD-PARTY-LICENSES.txt" "$arch-unknown-linux-musl"
tar -czf "$dist/$name.tar.gz" --owner=0 --group=0 --numeric-owner -C "$work" "$name"
echo "::endgroup::"
ls -l "$dist"
