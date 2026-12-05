#!/bin/sh
# Install for the current user; no root access and no shell-specific launcher configuration.
set -eu
project_dir=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
if ! command -v cargo >/dev/null 2>&1 && command -v flatpak-spawn >/dev/null 2>&1; then
    exec flatpak-spawn --host sh "$project_dir/scripts/install.sh" "$@"
fi
if [ "${1-}" != "--no-build" ]; then
    cargo build --release --manifest-path "$project_dir/Cargo.toml"
fi
for required in ffmpeg ffplay ffprobe zenity fc-match; do
    if ! command -v "$required" >/dev/null 2>&1; then
        printf 'Falta / Missing: %s\n' "$required" >&2
        exit 1
    fi
done
install -Dm755 "$project_dir/target/release/wallfy" "$HOME/.local/bin/wallfy"
install -Dm644 "$project_dir/assets/wallfy.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/wallfy.svg"
python3 - <<'PY'
import os
from pathlib import Path
home=Path.home()
# Exec uses the desktop-entry quoting rules, not shell interpolation.
binary=str(home/'.local/bin/wallfy')
quoted='"'+binary.replace('\\','\\\\\\\\').replace('"','\\\\"').replace('`','\\\\`').replace('$','\\\\$')+'"'
desktop=home/'.local/share/applications/wallfy.desktop'
desktop.parent.mkdir(parents=True,exist_ok=True)
desktop.write_text('''[Desktop Entry]
Version=1.0
Type=Application
Name=Wallfy
GenericName=Music Player
GenericName[es]=Reproductor de música
Comment=Your music, your layout
Comment[es]=Tu música, a tu manera
Exec='''+quoted+''' %F
Icon=wallfy
Terminal=false
StartupNotify=true
StartupWMClass=wallfy
Categories=AudioVideo;Audio;Player;
MimeType=audio/flac;audio/x-flac;audio/mpeg;audio/mp4;audio/x-m4a;audio/opus;audio/ogg;application/ogg;
Keywords=music;audio;player;flac;mp3;opus;
Keywords[es]=música;audio;reproductor;
''',encoding='utf-8')
PY
if command -v desktop-file-validate >/dev/null 2>&1; then desktop-file-validate "$HOME/.local/share/applications/wallfy.desktop"; fi
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database "$HOME/.local/share/applications"; fi
printf 'Wallfy instalado. Búscalo en el launcher. / Installed: open Wallfy from your launcher.\n'
