#!/bin/sh
# Build Wallfy for Linux x86_64 and pack a release archive with an installer script.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
version=$(node -p "require('./package.json').version")
npx tauri build --no-bundle
name="Wallfy-$version-linux-x86_64"
out="$root/release/$name"
rm -rf "$out" "$out.tar.gz"
mkdir -p "$out"
cp src-tauri/target/release/wallfy assets/wallfy.svg scripts/install.sh "$out/"
cp LICENSE "$out/LICENSE"
cat > "$out/README.txt" <<TXT
Wallfy $version for Linux (x86_64)

Install for your user (no root needed):   ./install.sh
Or run it directly:                       ./wallfy

Requires WebKitGTK 4.1 and GTK 3 (Arch: webkit2gtk-4.1; Debian/Ubuntu: libwebkit2gtk-4.1-0).
Settings and caches are stored in ~/.config/wallfy.
License: AGPL-3.0-or-later (see LICENSE).
TXT
tar -C "$root/release" -czf "$out.tar.gz" "$name"
(cd "$root/release" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "$out.tar.gz"
