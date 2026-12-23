#!/usr/bin/env bash
#
# Gives a built Current.app its Liquid Glass icon.
#
#   packaging/macos/apply-icon.sh path/to/Current.app assets/icon/Current.icon
#
# macOS 26 and later draw the icon from Assets.car, named by CFBundleIconName.
# macOS 14 and 15 keep using the .icns that the app already has.
#
# Needs a Mac with Xcode 26 or later. The app is signed ad hoc at the end, so
# run this before you sign it with a Developer ID.
set -euo pipefail

fail() {
  printf 'apply-icon: %s\n' "$1" >&2
  exit 1
}

[ "$#" -eq 2 ] || fail "usage: apply-icon.sh <Current.app> <Current.icon>"
app=${1%/}
icon=${2%/}
contents=$app/Contents
plist=$contents/Info.plist
resources=$contents/Resources
name=$(basename "$icon" .icon)

[ "$(uname -s)" = Darwin ] || fail "this needs macOS, because it uses Xcode's actool"
[ -f "$plist" ] || fail "$app is not an app: it has no Contents/Info.plist"
[ -d "$resources" ] || fail "$app has no Contents/Resources"
case $icon in *.icon) ;; *) fail "$icon is not an Icon Composer document (.icon)" ;; esac
[ -f "$icon/icon.json" ] || fail "$icon has no icon.json"
# actool can resolve a relative path against an earlier working directory.
icon=$(cd "$icon" && pwd -P)
xcrun --find actool >/dev/null 2>&1 || fail "actool was not found: install Xcode 26 and select it with xcode-select"

plist_get() { /usr/libexec/PlistBuddy -c "Print :$1" "$plist" 2>/dev/null || true; }

# Older versions of actool reject .icon documents without saying why.
version=$(xcrun actool --version --output-format human-readable-text | sed -n 's/^ *short-bundle-version: *//p')
[[ ${version%%.*} =~ ^[0-9]+$ ]] || fail "could not read the version of actool"
[ "${version%%.*}" -ge 26 ] || fail "actool $version is too old: .icon documents need Xcode 26 or later"

# The fallback has to be there before macOS 14 and 15 can use it.
icns=$(plist_get CFBundleIconFile)
[ -n "$icns" ] || fail "Info.plist names no fallback icon (CFBundleIconFile)"
[ -f "$resources/${icns%.icns}.icns" ] || fail "the fallback icon ${icns%.icns}.icns is missing from Contents/Resources"

# A second run may replace this script's catalog, but not one that holds other assets.
old_name=$(plist_get CFBundleIconName)
if [ -e "$resources/Assets.car" ] && [ "$old_name" != "$name" ]; then
  fail "Contents/Resources already has an Assets.car that this script did not make"
fi

signature=$(codesign --display --verbose=2 "$app" 2>&1 || true)
case $signature in
  *Authority=*) fail "$app is signed with a certificate: apply the icon first, then sign" ;;
esac

target=$(plist_get LSMinimumSystemVersion)
target=${target:-14.0}

work=$(mktemp -d "${TMPDIR:-/tmp}/apply-icon.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/compiled"

status=0
xcrun actool "$icon" \
  --compile "$work/compiled" \
  --app-icon "$name" \
  --include-all-app-icons \
  --platform macosx \
  --target-device mac \
  --minimum-deployment-target "$target" \
  --development-region en \
  --enable-on-demand-resources NO \
  --output-partial-info-plist "$work/partial-info.plist" \
  --output-format human-readable-text \
  --errors --warnings >"$work/actool.log" 2>&1 || status=$?
# actool can report an error, or write nothing, and still exit with 0.
if [ "$status" -ne 0 ] || [ ! -s "$work/compiled/Assets.car" ] ||
  grep -Eq '(^|[[:space:]])error: ' "$work/actool.log"; then
  cat "$work/actool.log" >&2
  fail "actool could not compile $icon"
fi
printf 'Compiled %s with actool %s for macOS %s and later\n' "$icon" "$version" "$target"

# Read the entitlements before the changes below break the old signature.
codesign --display --entitlements - --xml "$app" >"$work/entitlements.plist" 2>/dev/null || true

cp "$work/compiled/Assets.car" "$resources/Assets.car"
printf 'Installed Contents/Resources/Assets.car\n'

if [ -n "$old_name" ]; then
  /usr/libexec/PlistBuddy -c "Set :CFBundleIconName $name" "$plist"
else
  /usr/libexec/PlistBuddy -c "Add :CFBundleIconName string $name" "$plist"
fi
printf 'Set CFBundleIconName to %s; %s.icns stays as the icon for macOS 14 and 15\n' "$name" "${icns%.icns}"

# Signing the app fails if a program inside it has no signature of its own.
main=$(plist_get CFBundleExecutable)
for file in "$contents"/MacOS/* "$contents"/Helpers/* "$contents"/Frameworks/*.dylib; do
  [ -f "$file" ] || continue
  [ "$file" != "$contents/MacOS/$main" ] || continue
  if ! codesign --verify "$file" 2>/dev/null; then
    codesign --force --sign - "$file"
    printf 'Signed %s ad hoc\n' "${file#"$app"/}"
  fi
done

if [ -s "$work/entitlements.plist" ]; then
  codesign --force --sign - --entitlements "$work/entitlements.plist" "$app"
else
  codesign --force --sign - "$app"
fi
codesign --verify --deep --strict "$app"
# Finder and the Dock look at the app's date to notice a new icon.
touch "$app"
printf 'Signed %s ad hoc and verified the signature\n' "$app"
