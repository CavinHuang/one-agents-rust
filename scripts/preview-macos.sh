#!/bin/sh
# Assemble an ad-hoc signed local build with its own macOS application identity.
set -eu
cd "$(dirname "$0")/.."
cargo build --offline -p onerust-ui --bin onerust
out="${CARGO_TARGET_DIR:-target}"
app="$out/OneRust.app"
mkdir -p "$app/Contents/MacOS"
cp "$out/debug/onerust" "$app/Contents/MacOS/OneRust.new"
mv "$app/Contents/MacOS/OneRust.new" "$app/Contents/MacOS/OneRust"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>OneRust</string>
<key>CFBundleDisplayName</key><string>OneRust</string>
<key>CFBundleExecutable</key><string>OneRust</string>
<key>CFBundleIdentifier</key><string>local.onerust.preview</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
printf '%s\n' "$app"
