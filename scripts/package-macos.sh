#!/usr/bin/env bash
# 打 macOS .app 包：cargo build --release → dist/my-hppt-ide.app → zip
# 用法：bash scripts/package-macos.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_DIR="$ROOT/src"
OUT="$ROOT/dist"
APP="$OUT/my-hppt-ide.app"
VERSION="$(grep -m1 '^version' "$APP_DIR/Cargo.toml" | sed 's/.*"\(.*\)".*/\1/')"
ARCH="$(uname -m)"

cd "$APP_DIR"
cargo build --release

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/gpui-kit-demo "$APP/Contents/MacOS/my-hppt-ide"
chmod +x "$APP/Contents/MacOS/my-hppt-ide"
cp "$ROOT/scripts/Info.plist" "$APP/Contents/Info.plist"
printf 'APPL????' > "$APP/Contents/PkgInfo"

# ad-hoc 签名（本机可双击运行；分发到别的机器首次仍需右键 → 打开，或 xattr -dr com.apple.quarantine）
codesign --force --deep --sign - "$APP"

ZIP="$OUT/my-hppt-ide-${VERSION}-macos-${ARCH}.zip"
rm -f "$ZIP"
ditto -c -k --sequesterRsrc --keepParent "$APP" "$ZIP"

echo "✅ $APP"
echo "✅ $ZIP"
