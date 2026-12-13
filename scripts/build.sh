#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
MANIFEST="$REPO_ROOT/src-tauri/Cargo.toml"
BIN_PATH="$REPO_ROOT/src-tauri/target/release/quotatray"
ICON_PATH="$REPO_ROOT/src-tauri/icons/icon.png"
DIST_DIR="$REPO_ROOT/dist"

cd "$REPO_ROOT"

# Keep the build machine's home path out of the binary.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~"

if cargo tauri --version >/dev/null 2>&1; then
    printf '%s\n' "Building QuotaTray with cargo tauri build..."
    cargo tauri build
else
    printf '%s\n' "cargo-tauri not found; building with cargo build --release..."
    cargo build --release --manifest-path "$MANIFEST"
fi

if [ ! -f "$BIN_PATH" ]; then
    printf 'Error: release binary not found at %s\n' "$BIN_PATH" >&2
    exit 1
fi

if [ ! -f "$ICON_PATH" ]; then
    printf 'Error: icon not found at %s\n' "$ICON_PATH" >&2
    exit 1
fi

ARCH=$(uname -m)
PKG_NAME="quotatray-linux-$ARCH"
STAGE_ROOT=$(mktemp -d)
trap 'rm -rf "$STAGE_ROOT"' EXIT INT TERM

STAGE_DIR="$STAGE_ROOT/$PKG_NAME"
mkdir -p "$STAGE_DIR" "$DIST_DIR"

cp "$BIN_PATH" "$STAGE_DIR/quotatray"
cp "$ICON_PATH" "$STAGE_DIR/quotatray.png"
cp "$SCRIPT_DIR/install.sh" "$STAGE_DIR/install.sh"
cp "$SCRIPT_DIR/uninstall.sh" "$STAGE_DIR/uninstall.sh"
if [ -f "$REPO_ROOT/README.md" ]; then
    cp "$REPO_ROOT/README.md" "$STAGE_DIR/README.md"
fi

chmod 0755 "$STAGE_DIR/quotatray" "$STAGE_DIR/install.sh" "$STAGE_DIR/uninstall.sh"
chmod 0644 "$STAGE_DIR/quotatray.png"

ARCHIVE="$DIST_DIR/$PKG_NAME.tar.gz"
tar -C "$STAGE_ROOT" -czf "$ARCHIVE" "$PKG_NAME"

printf 'Archive created: %s\n' "$ARCHIVE"
