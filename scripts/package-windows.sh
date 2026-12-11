#!/bin/sh
# Cross-compile Wallfy for 64-bit Windows from Linux (MinGW) and pack a portable ZIP.
# Needs: rustup target x86_64-pc-windows-gnu, mingw-w64-gcc, cmake, npm.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
target=x86_64-pc-windows-gnu
version=$(node -p "require('./package.json').version")
npx tauri build --target "$target" --no-bundle
out="$root/release/Wallfy-$version-windows-x64"
rm -rf "$out" "$out.zip"
mkdir -p "$out"
cp "src-tauri/target/$target/release/wallfy.exe" "$out/Wallfy.exe"
# Older WebView2 loaders are a separate DLL on GNU builds.
find "src-tauri/target/$target/release" -maxdepth 1 -name 'WebView2Loader.dll' -exec cp {} "$out/" \;
cp LICENSE "$out/LICENSE.txt"
cat > "$out/README.txt" <<TXT
Wallfy $version for Windows 10 and 11 (64-bit)

Run Wallfy.exe. No installation is needed.

Wallfy needs the Microsoft Edge WebView2 Runtime, which Windows 10 (updated)
and Windows 11 already include. If Wallfy does not open, install it from:
https://developer.microsoft.com/microsoft-edge/webview2/

Settings and caches are stored in %APPDATA%\\Wallfy.
License: AGPL-3.0-or-later (see LICENSE.txt).
TXT
(cd "$root/release" && python3 -c "import shutil,sys; shutil.make_archive(sys.argv[1], 'zip', '.', sys.argv[2])" "Wallfy-$version-windows-x64" "Wallfy-$version-windows-x64")
sha256sum "$out.zip" | sed "s|$root/release/||" > "$out.zip.sha256"
echo "$out.zip"
