#!/usr/bin/env bash
#
# Builds the macOS downloads: the app as a disk image, and current-mcp on its own. Both run on Apple silicon and Intel.
#
#   packaging/macos/package.sh
#
# Writes to .nsh/dist/. Needs macOS with Xcode 26, `nsh`, cargo-about and both Rust targets:
#   rustup target add aarch64-apple-darwin x86_64-apple-darwin
set -euo pipefail
cd "$(dirname "$0")/../.."

version=$(packaging/version.sh)
targets=(aarch64-apple-darwin x86_64-apple-darwin)
app=.nsh/out/Current.app
dist=.nsh/dist
work=.nsh/packaging-macos
rm -rf "$work" "$app"
mkdir -p "$work" "$dist"

echo "::group::Build current-mcp"
for target in "${targets[@]}"; do
  MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --release --locked --package current-mcp --target "$target"
done
mcp=$work/current-mcp
lipo -create -output "$mcp" target/{aarch64,x86_64}-apple-darwin/release/current-mcp
codesign --force --sign - --identifier io.github.thekozugroup.Current.mcp "$mcp"
echo "::endgroup::"

echo "::group::Build Current.app"
# Without --sign: the app changes below, and apply-icon.sh signs the result.
nsh package --target macos --arch universal
echo "::endgroup::"

echo "::group::Complete and sign Current.app"
cp "$mcp" "$app/Contents/MacOS/current-mcp"
cp LICENSE "$app/Contents/Resources/LICENSE.txt"
packaging/licenses/build.sh app "$app/Contents/Resources/THIRD-PARTY-LICENSES.txt" "${targets[@]}"
icns=$(/usr/libexec/PlistBuddy -c "Print :CFBundleIconFile" "$app/Contents/Info.plist")
packaging/macos/build-icns.sh "$app/Contents/Resources/${icns%.icns}.icns"
packaging/macos/apply-icon.sh "$app" assets/icon/Current.icon
echo "::endgroup::"

echo "::group::Check Current.app"
for file in "$app/Contents/MacOS/Current" "$app/Contents/MacOS/current-mcp"; do
  lipo "$file" -verify_arch arm64 x86_64
  codesign --verify --strict --all-architectures --verbose=2 "$file"
done
codesign --verify --deep --strict --all-architectures --verbose=2 "$app"
codesign --display --verbose=2 "$app"
for program in Current current-mcp; do
  built=$(vtool -show-build "$app/Contents/MacOS/$program" | grep -E "architecture|minos")
  printf '%s\n' "$built"
  # GitHub has no Mac with macOS 14 left to start the app on, so at least check what the programs ask for.
  awk '$1 == "minos" && $2 != "14.0" { newer = 1 } END { exit newer }' <<<"$built" ||
    { echo "$program was not built for macOS 14" >&2; exit 1; }
done
plutil -p "$app/Contents/Info.plist"
echo "::endgroup::"

echo "::group::Pack"
stage=$work/stage
mkdir "$stage"
ditto "$app" "$stage/Current.app"
ln -s /Applications "$stage/Applications"
cp packaging/macos/window.dsstore "$stage/.DS_Store"
dmg=$dist/Current-$version-macos-universal.dmg
# hdiutil fails now and then with "Resource busy" when the system is indexing the new volume.
for attempt in 1 2 3; do
  hdiutil create -volname Current -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$dmg" && break
  [ "$attempt" -lt 3 ] || exit 1
  sleep 10
done
hdiutil verify "$dmg"

name=current-mcp-$version-macos-universal
mkdir "$work/$name"
cp "$mcp" LICENSE "$work/$name/"
packaging/licenses/build.sh mcp "$work/$name/THIRD-PARTY-LICENSES.txt" "${targets[@]}"
COPYFILE_DISABLE=1 tar -czf "$dist/$name.tar.gz" -C "$work" "$name"
echo "::endgroup::"
ls -l "$dist"
