#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"

if ! command -v cargo >/dev/null 2>&1; then
  echo "ERROR: cargoが見つかりません。"
  echo "rustupを https://rustup.rs/ からインストールしてください。"
  exit 1
fi

cargo build --release

SOURCE_BINARY="target/release/photo-location-map"
TEMP_APP="PhotoLocationMap.app.new"
FINAL_APP="PhotoLocationMap.app"

if [ ! -x "$SOURCE_BINARY" ]; then
  echo "ERROR: $SOURCE_BINARYが見つかりません。"
  exit 1
fi

rm -rf "$TEMP_APP"
mkdir -p "$TEMP_APP/Contents/MacOS"
mkdir -p "$TEMP_APP/Contents/Resources"
cp "$SOURCE_BINARY" "$TEMP_APP/Contents/MacOS/PhotoLocationMap"
cp "packaging/Info.plist" "$TEMP_APP/Contents/Info.plist"
chmod +x "$TEMP_APP/Contents/MacOS/PhotoLocationMap"

ICON_TMP="$(mktemp -d)"
trap 'rm -rf "$ICON_TMP"' EXIT
ICONSET="$ICON_TMP/PhotoLocationMap.iconset"
mkdir -p "$ICONSET"
for SIZE in 16 32 128 256 512; do
  sips -z "$SIZE" "$SIZE" "assets/icon.png" --out "$ICONSET/icon_${SIZE}x${SIZE}.png" >/dev/null
  DOUBLE_SIZE=$((SIZE * 2))
  sips -z "$DOUBLE_SIZE" "$DOUBLE_SIZE" "assets/icon.png" \
    --out "$ICONSET/icon_${SIZE}x${SIZE}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" \
  -o "$TEMP_APP/Contents/Resources/PhotoLocationMap.icns"

codesign --force --deep --sign - "$TEMP_APP"

rm -rf "$FINAL_APP"
mv "$TEMP_APP" "$FINAL_APP"

echo
echo "ビルド完了: PhotoLocationMap.app"
