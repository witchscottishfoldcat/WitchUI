#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --examples --locked --release
dest="${1:-$CARGO_TARGET_DIR/dist}"
for example in queue counter desk; do
    if [[ $example == queue ]]; then name="WitchUI Queue"; elif [[ $example == desk ]]; then name="WitchUI Desk"; else name="WitchUI Counter"; fi
    name="$name 0.3"
    app="$dest/$name.app"
    mkdir -p "$app/Contents/MacOS"
    cp "$CARGO_TARGET_DIR/release/examples/$example" "$app/Contents/MacOS/$example.new"
    mv "$app/Contents/MacOS/$example.new" "$app/Contents/MacOS/$example"
    cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>$example</string>
<key>CFBundleIdentifier</key><string>local.witchui.$example.v3</string>
<key>CFBundleShortVersionString</key><string>0.3.0</string>
<key>CFBundleName</key><string>$name</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSEnvironment</key><dict>
<key>MallocSpaceEfficient</key><string>1</string>
<key>MallocMaxMagazines</key><string>1</string>
<key>MallocNanoZone</key><string>0</string>
</dict></dict></plist>
PLIST
    codesign --force --sign - "$app"
    codesign --verify --deep --strict "$app"
done
