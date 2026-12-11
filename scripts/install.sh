#!/bin/sh
# Install Wallfy for the current user (no root): binary, icon and launcher entry.
# From a source checkout it builds first; from a release archive it installs the
# included binary.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -x "$here/wallfy" ]; then
    binary="$here/wallfy"; icon="$here/wallfy.svg"
else
    root=$(CDPATH= cd -- "$here/.." && pwd)
    if ! command -v cargo >/dev/null 2>&1 && command -v flatpak-spawn >/dev/null 2>&1; then
        exec flatpak-spawn --host sh "$0" "$@"
    fi
    (cd "$root" && npm ci && npx tauri build --no-bundle)
    binary="$root/src-tauri/target/release/wallfy"; icon="$root/assets/wallfy.svg"
fi
install -Dm755 "$binary" "$HOME/.local/bin/wallfy"
install -Dm644 "$icon" "$HOME/.local/share/icons/hicolor/scalable/apps/wallfy.svg"
mkdir -p "$HOME/.local/share/applications"
cat > "$HOME/.local/share/applications/wallfy.desktop" <<DESKTOP
[Desktop Entry]
Version=1.0
Type=Application
Name=Wallfy
GenericName=Music Player
GenericName[es]=Reproductor de música
Comment=Your music, your way
Comment[es]=Tu música, a tu manera
Exec="$HOME/.local/bin/wallfy" %F
Icon=wallfy
Terminal=false
StartupNotify=true
StartupWMClass=wallfy
Categories=AudioVideo;Audio;Player;
MimeType=audio/flac;audio/x-flac;audio/mpeg;audio/mp4;audio/x-m4a;audio/opus;audio/ogg;application/ogg;audio/wav;audio/aac;
Keywords=music;audio;player;flac;mp3;opus;lyrics;
Keywords[es]=música;audio;reproductor;letras;
DESKTOP
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$HOME/.local/share/applications" || true
echo "Wallfy installed. Open it from your launcher, or run: ~/.local/bin/wallfy"
