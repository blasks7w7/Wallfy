#!/bin/sh
set -eu

project=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
if ! command -v cargo >/dev/null 2>&1 && command -v flatpak-spawn >/dev/null 2>&1; then
    exec flatpak-spawn --host sh "$project/scripts/package-linux.sh" "$@"
fi
binary=${1:-"$project/target/release/wallfy"}
output=${2:-"$project/dist"}
name="Wallfy-Linux-$(uname -m)"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
mkdir -p "$stage/$name" "$output"
install -m 755 "$binary" "$stage/$name/wallfy"
install -m 644 "$project/README.md" "$stage/$name/README.md"
install -m 644 "$project/LICENSE" "$stage/$name/LICENSE"
minimum=$(readelf --version-info "$binary" | awk '$0 ~ /Name: GLIBC_[0-9]/ {for (i=1;i<=NF;i++) if ($i ~ /^GLIBC_[0-9]/) {sub(/^GLIBC_/,"",$i); print $i}}' | sort -Vu | tail -n 1)
printf '%s\n' "$minimum" > "$stage/$name/glibc-min"
cat > "$stage/$name/Ejecutar-Wallfy.sh" <<'LAUNCHER'
#!/bin/sh
set -eu
folder=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ "${1:-}" != "--help" ]; then
    for dependency in ffmpeg ffprobe ffplay zenity fc-match; do
        if ! command -v "$dependency" >/dev/null 2>&1; then
            printf 'Instala %s para usar Wallfy en este equipo.\n' "$dependency" >&2
            exit 1
        fi
    done
fi
exec "$folder/wallfy" "$@"
LAUNCHER
chmod 755 "$stage/$name/Ejecutar-Wallfy.sh"
cat > "$stage/$name/LEEME.txt" <<EOF_TEXT
Wallfy para Linux $(uname -m)

Extrae la carpeta y ejecuta Ejecutar-Wallfy.sh desde una sesión gráfica.
Si el USB está montado sin permisos de ejecución, copia la carpeta a tu equipo.

Requisitos del equipo:
  glibc $minimum o posterior.
  FFmpeg (ffmpeg, ffprobe y ffplay), Zenity y Fontconfig.
  Fuentes CJK si quieres mostrar kanji en su escritura original.

La configuración se guarda en el equipo donde se abre Wallfy.
El paquete contiene la aplicación y el lanzador, no la biblioteca personal.
EOF_TEXT
tar -czf "$output/$name.tar.gz" -C "$stage" "$name"
(cd "$output" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
printf '%s\n' "$output/$name.tar.gz"
