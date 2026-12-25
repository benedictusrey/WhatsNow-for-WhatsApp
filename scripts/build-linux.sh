#!/bin/sh
# Builds the WhatsNow AppImage on Linux. Maintained solely by @benedictusrey.
# Needs Rust, Node.js 22+ and npm. The result is written to dist/linux/.
set -eu
cd "$(dirname "$0")/.."
target=x86_64-unknown-linux-gnu
version=$(cat VERSION)

# Linked statically, so the backend runs on any distribution, old or new.
(cd core && RUSTFLAGS="-C target-feature=+crt-static" \
  cargo build --locked --release --target "$target" --bin whatsnow-backend)
mkdir -p electron-linux/bin dist/linux
cp "${CARGO_TARGET_DIR:-core/target}/$target/release/whatsnow-backend" electron-linux/bin/

cd electron-linux
test "$(node -p 'require("./package.json").version')" = "$version" ||
  { echo "electron-linux/package.json is not version $version" >&2; exit 1; }
npm ci --no-audit --no-fund
npm test
npx electron-builder --linux AppImage --x64 --publish never
cd ..
name="WhatsNow_${version}_linux_x86_64.AppImage"
cp "electron-linux/dist/$name" "dist/linux/$name"
(cd dist/linux && sha256sum "$name")
