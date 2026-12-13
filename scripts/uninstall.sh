#!/bin/sh
set -eu

PURGE="no"

usage() {
    printf '%s\n' "Usage: uninstall.sh [--purge]"
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --purge)
            PURGE="yes"
            shift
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

if command -v pkill >/dev/null 2>&1; then
    pkill -x quotatray >/dev/null 2>&1 || true
fi

rm -f \
    "$HOME/.local/bin/quotatray" \
    "$HOME/.local/share/icons/hicolor/512x512/apps/quotatray.png" \
    "$HOME/.local/share/applications/quotatray.desktop" \
    "$HOME/.config/autostart/quotatray.desktop"

CONFIG_DIR="$HOME/.config/com.halilmeseee.quotatray"
if [ "$PURGE" = "yes" ]; then
    rm -rf "$CONFIG_DIR"
elif [ -d "$CONFIG_DIR" ]; then
    printf 'Settings preserved at %s (re-run with --purge to remove).\n' "$CONFIG_DIR"
fi

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
fi

printf '%s\n' "QuotaTray uninstalled."
