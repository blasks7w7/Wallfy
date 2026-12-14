# Wallfy

[English](README.md) · **Español**

Wallfy es un reproductor de música local para Linux y Windows. La versión 2 está reescrita por completo: un núcleo en Rust (biblioteca, audio, letras y portadas) con una interfaz web sobre [Tauri](https://tauri.app). Reproduce **FLAC, MP3, M4A/AAC, Opus, OGG y WAV** desde tus carpetas, muestra letras sincronizadas con animación palabra por palabra y admite temas de la comunidad.

> ¿Buscas Wallfy 1 (egui)? Sigue disponible en la [etiqueta y el release `v0.3.0`](https://github.com/blasks7w7/Wallfy/releases/tag/v0.3.0).

## Novedades de Wallfy 2

- **Biblioteca**: inicio, canciones, álbumes, artistas, playlists, favoritos y recientes. La búsqueda ignora los acentos. Puede descargar retratos de artistas y las portadas que falten.
- **Reproducción**: decodificación propia (no necesita FFmpeg), paso entre canciones sin pausas, búsqueda y volumen sin cortes, cola que se reordena arrastrando, aleatorio sin repetir dentro de una vuelta y repetición de todo o de una canción.
- **Letras sincronizadas** de varios proveedores, con prioridad a la mejor sincronización: tus archivos `.ttml`/`.lrc`/`.txt` y las etiquetas, luego [lrc.red](https://lrc.red) (por palabra), [LRCLIB](https://lrclib.net) y NetEase Cloud Music. Relleno palabra por palabra, brillo en notas largas, dúos y coros, desfase por canción, lectura latina (japonés, chino, coreano, cirílico y griego) y traducción opcional.
- **Edita cualquier detalle** sin tocar tus archivos: título, artistas, álbum, año, número de pista y portada de canciones, álbumes, artistas y playlists.
- **Modo personalización** (F2): mueve, redimensiona, oculta o cambia el icono de cualquier elemento, edita cualquier texto y añade imágenes o GIF que siguen el BPM de la canción. Ctrl+Z deshace cada cambio.
- **Temas** en formato [Spicetify](https://spicetify.app) (`color.ini`, `user.css`, `theme.js`). Wallfy usa los nombres de clase y las variables de color de Spotify, así que muchos temas de Spicetify lo transforman directamente. Se instalan desde un enlace de GitHub o una carpeta; el código de un tema solo se ejecuta si lo permites.
- **Ecualizador y mezcla**: ecualizador de 10 bandas con preamplificador, curva en tiempo real y presets (propios incluidos); fundido entre canciones de hasta 12 s, que respeta los álbumes continuos y puede ajustarse al ritmo con el BPM.
- **Visualizador** con el espectro real del audio, panel de reproducción, estadísticas de escucha (tiempo, canciones, artistas y álbumes más escuchados, historial), teclas multimedia y controles del escritorio, instancia única, inglés y español.

## Instalar

### Windows 10 y 11 (x64)

Descarga `Wallfy-…-windows-x64.zip` desde [Releases](https://github.com/blasks7w7/Wallfy/releases), extráelo y abre `Wallfy.exe`. Cuando estén disponibles, los releases incluyen también un instalador (`.exe` / `.msi`). Wallfy necesita Microsoft Edge WebView2 Runtime, que Windows 10 actualizado y Windows 11 ya traen. La configuración se guarda en `%APPDATA%\Wallfy`.

### Linux (x86_64)

Descarga `Wallfy-…-linux-x86_64.tar.gz`, extráelo y ejecuta `./install.sh` para añadir Wallfy a tu launcher (sin permisos de administrador). Necesita WebKitGTK 4.1:

```sh
sudo pacman -S webkit2gtk-4.1          # Arch
sudo apt install libwebkit2gtk-4.1-0   # Debian / Ubuntu
```

La configuración se guarda en `~/.config/wallfy`. En el primer arranque, Wallfy 2 importa de Wallfy 1 la carpeta, el volumen, los favoritos, los recientes, las playlists y los nombres de artistas, sin modificar los archivos de Wallfy 1.

```sh
wallfy '/ruta/canción.flac' '/ruta/otra.opus'      # abre archivos (reutiliza la ventana abierta)
wallfy --install-theme https://github.com/usuario/tema
```

## Compilar

Requisitos: Rust (stable), Node.js con npm, CMake y, en Linux, los archivos de desarrollo de WebKitGTK 4.1.

```sh
npm ci
npx tauri dev                    # desarrollo
npx tauri build                  # instaladores para el sistema actual
./scripts/package-linux.sh       # archivo de release para Linux
./scripts/package-windows.sh     # ZIP de Windows compilado desde Linux (MinGW)
```

Pruebas:

```sh
cd src-tauri
cargo test                                   # núcleo: cola, etiquetas, letras, temas, tempo, estadísticas…
cargo test --test engine -- --ignored        # dispositivo de audio real (volumen 0, necesita ffmpeg)
cargo test --test online -- --ignored        # proveedores de letras y portadas en línea
```

Al subir una etiqueta `v*`, GitHub Actions compila los instaladores de Windows y Linux y los adjunta a un release en borrador.

## Privacidad

Wallfy reproduce archivos locales y nunca sube el audio. Las funciones en línea envían solo lo necesario y se pueden desactivar en Ajustes:

| Función | Envía | A |
| --- | --- | --- |
| Letras | título, artista, álbum, duración o ISRC | lrc.red, LRCLIB, NetEase; MusicBrainz y Deezer para encontrar el ISRC |
| Traducción (desactivada por defecto) | texto de la letra | Google Translate |
| Retratos y portadas | nombres de artista y álbum | Deezer, iTunes Search |
| Temas | — (descarga el enlace que indiques) | GitHub |

Los resultados se guardan en tu equipo. Las estadísticas de escucha nunca salen de él.

## Estructura

| Ruta | Función |
| --- | --- |
| `src-tauri/src/player.rs`, `queue.rs` | Motor de audio y orden de reproducción |
| `src-tauri/src/library.rs`, `covers.rs`, `art.rs` | Biblioteca, etiquetas y portadas |
| `src-tauri/src/lyrics.rs`, `lyric_tools.rs` | Proveedores de letras, LRC/TTML, lectura latina y traducción |
| `src-tauri/src/themes.rs`, `tempo.rs`, `spectrum.rs`, `stats.rs`, `media.rs` | Temas, BPM, visualizador, estadísticas y teclas multimedia |
| `src-tauri/crates/lyric-romanize` | Lectura latina de lyssna-lyrics |
| `src/` | Interfaz (Preact + TypeScript) |

## Créditos y licencia

Wallfy 2 se distribuye bajo la [GNU AGPL-3.0 o posterior](LICENSE). Wallfy 1 (hasta la v0.3.0) sigue bajo la licencia MIT.

- El modelo de tiempos, las animaciones y la lectura latina de las letras están adaptados de [lyssna-lyrics](https://github.com/LyssnaHQ/lyssna-lyrics) (AGPL-3.0), basado a su vez en [Spicy Lyrics](https://github.com/Spikerko/spicy-lyrics).
- El formato de temas y las claves de color siguen a [Spicetify](https://github.com/spicetify/cli).
- Las barras con física del visualizador se inspiran en [wave-visualizer](https://github.com/alonsocarballar/wave-visualizer); la implementación de Wallfy es propia.
- Letras: lrc.red, LRCLIB y NetEase Cloud Music. Portadas: Deezer e iTunes Search. Metadatos: MusicBrainz.

Wallfy no está afiliado a Spotify, Apple, Deezer ni a ningún proveedor de letras.
