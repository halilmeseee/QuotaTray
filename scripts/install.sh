#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
AUTOSTART="ask"
BIN_SRC=""
ICON_SRC=""

usage() {
    printf '%s\n' "Usage: install.sh [--autostart | --no-autostart] [--binary PATH] [--icon PATH]"
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --autostart)
            AUTOSTART="yes"
            shift
            ;;
        --no-autostart)
            AUTOSTART="no"
            shift
            ;;
        --binary)
            [ "$#" -ge 2 ] || { printf 'Missing argument for --binary\n' >&2; exit 1; }
            BIN_SRC="$2"
            shift 2
            ;;
        --icon)
            [ "$#" -ge 2 ] || { printf 'Missing argument for --icon\n' >&2; exit 1; }
            ICON_SRC="$2"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            printf 'Unknown option: %s\n' "$1" >&2
            usage >&2
            exit 1
            ;;
    esac
done

if [ -z "$BIN_SRC" ]; then
    if [ -f "$SCRIPT_DIR/quotatray" ]; then
        BIN_SRC="$SCRIPT_DIR/quotatray"
    elif [ -f "$SCRIPT_DIR/../src-tauri/target/release/quotatray" ]; then
        BIN_SRC="$SCRIPT_DIR/../src-tauri/target/release/quotatray"
    else
        printf 'Error: quotatray binary not found. Build first or pass --binary PATH.\n' >&2
        exit 1
    fi
fi

if [ -z "$ICON_SRC" ]; then
    if [ -f "$SCRIPT_DIR/quotatray.png" ]; then
        ICON_SRC="$SCRIPT_DIR/quotatray.png"
    elif [ -f "$SCRIPT_DIR/../src-tauri/icons/icon.png" ]; then
        ICON_SRC="$SCRIPT_DIR/../src-tauri/icons/icon.png"
    else
        printf 'Error: icon not found. Pass --icon PATH.\n' >&2
        exit 1
    fi
fi

BIN_DIR="$HOME/.local/bin"
ICON_DIR="$HOME/.local/share/icons/hicolor/512x512/apps"
APP_DIR="$HOME/.local/share/applications"
AUTOSTART_DIR="$HOME/.config/autostart"

mkdir -p "$BIN_DIR" "$ICON_DIR" "$APP_DIR"

cp "$BIN_SRC" "$BIN_DIR/quotatray"
chmod 0755 "$BIN_DIR/quotatray"

cp "$ICON_SRC" "$ICON_DIR/quotatray.png"
chmod 0644 "$ICON_DIR/quotatray.png"

DESKTOP_CONTENT="[Desktop Entry]
Type=Application
Name=QuotaTray
Comment=Local AI CLI usage tracker in the system tray
Exec=$BIN_DIR/quotatray
Icon=quotatray
Terminal=false
Categories=Utility;Development;
StartupNotify=false
"

printf '%s' "$DESKTOP_CONTENT" > "$APP_DIR/quotatray.desktop"
chmod 0644 "$APP_DIR/quotatray.desktop"

if [ "$AUTOSTART" = "ask" ] && [ -t 0 ]; then
    printf 'Start QuotaTray automatically on login? [y/N] '
    IFS= read -r reply || reply=""
    case "$reply" in
        [Yy]|[Yy][Ee][Ss]) AUTOSTART="yes" ;;
        *) AUTOSTART="no" ;;
    esac
fi

if [ "$AUTOSTART" = "yes" ]; then
    AUTOSTART_CONTENT="[Desktop Entry]
Type=Application
Name=QuotaTray
Comment=Local AI CLI usage tracker in the system tray
Exec=$BIN_DIR/quotatray --hidden
Icon=quotatray
Terminal=false
Categories=Utility;Development;
StartupNotify=false
"
    mkdir -p "$AUTOSTART_DIR"
    printf '%s' "$AUTOSTART_CONTENT" > "$AUTOSTART_DIR/quotatray.desktop"
    chmod 0644 "$AUTOSTART_DIR/quotatray.desktop"
elif [ "$AUTOSTART" = "no" ]; then
    rm -f "$AUTOSTART_DIR/quotatray.desktop"
fi

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

printf 'Installed QuotaTray to %s/quotatray\n' "$BIN_DIR"
case ":$PATH:" in
    *":$BIN_DIR:"*) ;;
    *) printf 'Note: add %s to your PATH to run quotatray from the shell.\n' "$BIN_DIR" ;;
esac
