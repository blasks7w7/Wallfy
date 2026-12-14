# Wallfy

**English** · [Español](README.es.md)

Wallfy is a local music player for Linux and Windows. Version 2 is a full rewrite: a Rust core (library, audio, lyrics, artwork) with a web interface on [Tauri](https://tauri.app). It plays **FLAC, MP3, M4A/AAC, Opus, OGG and WAV** from your own folders, shows synced lyrics with word-by-word animation, and can be restyled with community themes.

> Looking for Wallfy 1 (egui)? It stays available under the [`v0.3.0` tag and release](https://github.com/blasks7w7/Wallfy/releases/tag/v0.3.0).

## What's in Wallfy 2

- **Library**: home page, songs, albums, artists, playlists, liked songs and recently played. Search ignores accents. Artist portraits and missing album covers can be fetched online.
- **Playback**: in-process decoding (no FFmpeg needed), gapless transitions, seeking and volume changes without interruptions, queue with drag-and-drop, shuffle without repeats within a cycle, repeat all or one.
- **Synced lyrics** from several providers, best timing first: your own `.ttml`/`.lrc`/`.txt` files and embedded tags, then [lrc.red](https://lrc.red) (word-synced), [LRCLIB](https://lrclib.net) and NetEase Cloud Music. Word-by-word fill, glow on long notes, duets and background vocals, timing offsets per song, romanization (Japanese, Chinese, Korean, Cyrillic, Greek) and optional translation.
- **Edit anything** without touching your files: titles, artists, album, year, track number and covers of songs, albums, artists and playlists.
- **Customize mode** (F2): move, resize, hide or re-icon any element, rename any text, add images and GIFs that loop in time with the song's BPM. Ctrl+Z undoes every change.
- **Themes** in [Spicetify](https://spicetify.app) format (`color.ini`, `user.css`, `theme.js`). Wallfy uses Spotify's class names and color variables, so many Spicetify themes restyle it directly. Install from a GitHub link or a folder; a theme's code only runs after you allow it.
- **Equalizer and mixing**: a 10-band equalizer with preamp, live response curve and presets (including your own); crossfade of up to 12 s that keeps continuous albums gapless and can follow the beat using the BPM.
- **Visualizer** on the real audio spectrum, a now-playing panel, listening stats (time listened, top songs, artists and albums, history), media keys and desktop media controls, single instance, English and Spanish.

## Install

### Windows 10 and 11 (x64)

Download `Wallfy-…-windows-x64.zip` from [Releases](https://github.com/blasks7w7/Wallfy/releases), extract it and run `Wallfy.exe`. Releases also include an installer (`.exe` / `.msi`) when available. Wallfy needs the Microsoft Edge WebView2 Runtime, which up-to-date Windows 10 and Windows 11 already include. Settings are stored in `%APPDATA%\Wallfy`.

### Linux (x86_64)

Download `Wallfy-…-linux-x86_64.tar.gz`, extract it and run `./install.sh` to add Wallfy to your launcher (no root needed). It requires WebKitGTK 4.1:

```sh
sudo pacman -S webkit2gtk-4.1          # Arch
sudo apt install libwebkit2gtk-4.1-0   # Debian / Ubuntu
```

Settings are stored in `~/.config/wallfy`. On first launch, Wallfy 2 imports your Wallfy 1 folder, volume, liked songs, recent tracks, playlists and artist names without modifying Wallfy 1's files.

```sh
wallfy '/path/to/song.flac' '/path/to/other.opus'   # open files (reuses the running window)
wallfy --install-theme https://github.com/user/theme
```

## Build from source

Requirements: Rust (stable), Node.js with npm, CMake, and on Linux WebKitGTK 4.1 development files.

```sh
npm ci
npx tauri dev                    # development
npx tauri build                  # installers for the current system
./scripts/package-linux.sh       # release archive for Linux
./scripts/package-windows.sh     # cross-compile the Windows ZIP from Linux (MinGW)
```

Tests:

```sh
cd src-tauri
cargo test                                   # core: queue, tags, lyrics parsing, themes, tempo, stats…
cargo test --test engine -- --ignored        # real audio device (volume 0, needs ffmpeg)
cargo test --test online -- --ignored        # live lyric and artwork providers
```

Pushing a `v*` tag builds Windows and Linux installers with GitHub Actions and attaches them to a draft release.

## Privacy

Wallfy plays local files and never uploads audio. Online features send only what they need and can be turned off in Settings:

| Feature | Sends | To |
| --- | --- | --- |
| Lyrics | title, artist, album, length or ISRC | lrc.red, LRCLIB, NetEase; MusicBrainz and Deezer to find an ISRC |
| Translation (off by default) | lyric text | Google Translate |
| Portraits and covers | artist and album names | Deezer, iTunes Search |
| Themes | — (downloads from the link you enter) | GitHub |

Results are cached on your computer. Listening stats never leave it.

## Project layout

| Path | Purpose |
| --- | --- |
| `src-tauri/src/player.rs`, `queue.rs` | Audio engine and play order |
| `src-tauri/src/library.rs`, `covers.rs`, `art.rs` | Library, tags, artwork |
| `src-tauri/src/lyrics.rs`, `lyric_tools.rs` | Lyric providers, LRC/TTML parsing, romanization, translation |
| `src-tauri/src/themes.rs`, `tempo.rs`, `spectrum.rs`, `stats.rs`, `media.rs` | Themes, BPM, visualizer, stats, media keys |
| `src-tauri/crates/lyric-romanize` | Romanization from lyssna-lyrics |
| `src/` | Interface (Preact + TypeScript) |

## Credits and license

Wallfy 2 is licensed under the [GNU AGPL-3.0-or-later](LICENSE). Wallfy 1 (up to v0.3.0) remains under the MIT license.

- Lyrics timing model, animations and romanization are adapted from [lyssna-lyrics](https://github.com/LyssnaHQ/lyssna-lyrics) (AGPL-3.0), itself based on [Spicy Lyrics](https://github.com/Spikerko/spicy-lyrics).
- Theme format and color keys follow [Spicetify](https://github.com/spicetify/cli).
- The visualizer's physics-based bars are inspired by [wave-visualizer](https://github.com/alonsocarballar/wave-visualizer); Wallfy's implementation is its own.
- Lyrics: lrc.red, LRCLIB, NetEase Cloud Music. Artwork: Deezer, iTunes Search. Metadata: MusicBrainz.

Wallfy is not affiliated with Spotify, Apple, Deezer or any lyrics provider.
