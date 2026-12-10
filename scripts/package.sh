#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

metadata="$(cargo metadata --locked --no-deps --format-version 1)"
version="$(python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "oxiuml"))' <<< "$metadata")"
target_dir="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])' <<< "$metadata")"
cargo build --locked -p oxiuml --release
bin="$target_dir/release/oxiuml"
if [[ ! -f "$bin" ]]; then
  printf 'Cargo release binary not found: %s\n' "$bin" >&2
  exit 1
fi

case "$(uname -s)" in
  Darwin) platform="macos-aarch64" ;;
  Linux) platform="linux-x86_64" ;;
  *) echo "Unsupported packaging platform: $(uname -s)" >&2; exit 1 ;;
esac
mkdir -p dist
stage="dist/oxiuml-${version}-${platform}"
rm -rf "$stage"
mkdir -p "$stage"
cp "$bin" "$stage/oxiuml"
cp README.md LICENSE "$stage/"

if [[ "$(uname -s)" == Darwin ]]; then
  app="$stage/oxiuml.app"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  cp "$bin" "$app/Contents/MacOS/oxiuml"
  cmp "$stage/oxiuml" "$app/Contents/MacOS/oxiuml"
  cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>oxiuml</string>
<key>CFBundleDisplayName</key><string>oxiuml</string>
<key>CFBundleIdentifier</key><string>org.oxiuml.app</string>
<key>CFBundleVersion</key><string>${version}</string>
<key>CFBundleShortVersionString</key><string>${version}</string>
<key>CFBundleExecutable</key><string>oxiuml</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>oxiuml</string>
</dict></plist>
PLIST
  iconset="$(mktemp -d)/oxiuml.iconset"
  mkdir -p "$iconset"
  for size in 16 32 64 128 256 512; do
    sips -s format png -z "$size" "$size" crates/oxiuml/assets/icon.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    if (( double <= 1024 )); then
      sips -s format png -z "$double" "$double" crates/oxiuml/assets/icon.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
    fi
  done
  iconutil -c icns "$iconset" -o "$app/Contents/Resources/oxiuml.icns"
fi

archive="dist/oxiuml-${version}-${platform}.tar.gz"
tar -czf "$archive" -C dist "$(basename "$stage")"
printf 'Archive: %s (%s bytes)\n' "$archive" "$(wc -c < "$archive" | tr -d ' ')"
printf 'Executable: %s (%s bytes)\n' "$stage/oxiuml" "$(wc -c < "$stage/oxiuml" | tr -d ' ')"
