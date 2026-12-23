#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
root="$PWD"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
icons="$tmp/Rainy.iconset"
mkdir -p "$icons" dist-macos
for size in 16 32 128 256 512; do
  for factor in 1 2; do
    suffix=""
    if [ "$factor" = 2 ]; then suffix="@2x"; fi
    sips -z "$((size*factor))" "$((size*factor))" apps/desktop/src-tauri/icons/icon.png --out "$icons/icon_${size}x${size}${suffix}.png" >/dev/null
  done
done
echo "Preparing universal application icon"
iconutil -c icns "$icons" -o apps/desktop/src-tauri/icons/icon.icns
cd apps/desktop
tauri build --target universal-apple-darwin --bundles app --config '{"bundle":{"icon":["icons/icon.icns","icons/icon.png"]}}'
cd "$root"
app="target/universal-apple-darwin/release/bundle/macos/RAINY PDF.app"
name=$(/usr/libexec/PlistBuddy -c "Print :CFBundleExecutable" "$app/Contents/Info.plist")
bin="$app/Contents/MacOS/$name"
test "$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$app/Contents/Info.plist")" = "1.2.2"
lipo "$bin" -verify_arch arm64 x86_64
mkdir -p "$app/Contents/Resources"
cp LICENSE "$app/Contents/Resources/LICENSE.txt"
cp crates/pdf-core/fonts/LICENSE.txt "$app/Contents/Resources/FONT-LICENSE.txt"
codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"
"$bin" &
pid=$!
sleep 12
kill -0 "$pid"
kill "$pid"
wait "$pid" || true
mkdir "$tmp/disk"
ditto "$app" "$tmp/disk/RAINY PDF.app"
ln -s /Applications "$tmp/disk/Applications"
echo "RAINY PDF-ийг Applications хавтас руу чирж суулгана уу." >"$tmp/disk/Суулгах заавар.txt"
dmg="$root/dist-macos/RAINY-PDF-Universal.dmg"
hdiutil create -ov -volname "RAINY PDF" -srcfolder "$tmp/disk" -format UDZO "$dmg"
hdiutil verify "$dmg"
mkdir -p "$tmp/mounted"
hdiutil attach "$dmg" -readonly -nobrowse -mountpoint "$tmp/mounted"
trap 'hdiutil detach "$tmp/mounted" && rm -rf "$tmp"' EXIT
mounted="$tmp/mounted/RAINY PDF.app"
codesign --verify --deep --strict "$mounted"
lipo "$mounted/Contents/MacOS/$name" -verify_arch arm64 x86_64
test "$(readlink "$tmp/mounted/Applications")" = /Applications
hdiutil detach "$tmp/mounted"
trap 'rm -rf "$tmp"' EXIT
cd dist-macos
shasum -a 256 RAINY-PDF-Universal.dmg >RAINY-PDF-Universal.dmg.sha256
