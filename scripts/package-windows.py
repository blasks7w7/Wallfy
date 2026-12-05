#!/usr/bin/env python3
"""Package the Windows x64 executable and an unpacked FFmpeg distribution."""
import argparse
import hashlib
from pathlib import Path
import struct
from zipfile import ZIP_DEFLATED, ZipFile

README = """Wallfy para Windows 10/11 (64 bits, x86-64)

Extrae todo el ZIP y abre wallfy.exe. Mantén la carpeta ffmpeg junto al
ejecutable para que Wallfy pueda reproducir música y leer los metadatos.
Elige tu carpeta de música con el icono de carpeta o arrastra archivos
FLAC, MP3, M4A u Opus a la ventana.

La configuración y la caché se guardan en %APPDATA%\\Wallfy. Los controles
de reproducción dentro de Wallfy siguen disponibles. La integración MPRIS
con el escritorio es propia de la versión de Linux.

FFmpeg, FFplay y FFprobe se incluyen como programas independientes.
Consulta ffmpeg/LICENSE y ffmpeg/README.txt para la licencia, la versión y
el código fuente de la distribución incluida.
La carpeta fonts incluye Noto Sans JP y su licencia SIL Open Font License.
"""


def windows_x64(path: Path) -> None:
    with path.open("rb") as binary:
        dos = binary.read(64)
        if len(dos) == 64 and dos.startswith(b"MZ"):
            binary.seek(struct.unpack_from("<I", dos, 60)[0])
            if binary.read(6) == b"PE\0\0\x64\x86":
                return
    raise ValueError(f"El archivo no es un ejecutable de Windows x86-64: {path}")


def main() -> None:
    license_file = Path(__file__).resolve().parent.parent / "LICENSE"
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path, help="Release wallfy.exe")
    parser.add_argument("ffmpeg", type=Path, help="Extracted FFmpeg build with bin/")
    parser.add_argument("fonts", type=Path, help="Directory with NotoSansJP.ttf and OFL.txt")
    parser.add_argument("--output", type=Path, default=Path("dist"))
    args = parser.parse_args()
    tools = [args.ffmpeg / "bin" / f"{name}.exe" for name in ("ffmpeg", "ffplay", "ffprobe")]
    for path in [args.executable, *tools]:
        windows_x64(path)

    args.output.mkdir(parents=True, exist_ok=True)
    name = "Wallfy-Windows-x86_64"
    archive = args.output / f"{name}.zip"
    temp = archive.with_suffix(".zip.tmp")
    with ZipFile(temp, "w", compression=ZIP_DEFLATED, compresslevel=3) as package:
        package.write(args.executable, f"{name}/wallfy.exe")
        package.write(license_file, f"{name}/LICENSE")
        for file in [*tools, args.ffmpeg / "LICENSE", args.ffmpeg / "README.txt"]:
            package.write(file, f"{name}/ffmpeg/{file.name}")
        for file in ("NotoSansJP.ttf", "OFL.txt"):
            package.write(args.fonts / file, f"{name}/fonts/{file}")
        package.writestr(f"{name}/LEEME.txt", README.replace("\n", "\r\n"))
    with ZipFile(temp) as package:
        corrupt = package.testzip()
        if corrupt:
            raise ValueError(f"Archivo dañado dentro del ZIP: {corrupt}")
    temp.replace(archive)
    with archive.open("rb") as file:
        checksum = hashlib.file_digest(file, "sha256").hexdigest()
    archive.with_suffix(".zip.sha256").write_text(f"{checksum}  {archive.name}\n", encoding="ascii")
    print(archive)


if __name__ == "__main__":
    main()
