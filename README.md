# Wallfy

**English** · [Español](README.es.md)

Wallfy is a local music player for Linux and Windows, written in Rust with egui. It plays **FLAC, MP3, M4A, and Opus** through FFmpeg. It includes a dark interface in English and Spanish, track, album, and artist views, playlists, favorites, recently played tracks, search, a playback queue, shuffle, repeat, volume control, and lyrics.

![Wallfy's song library and playback controls with sample tracks](docs/screenshots/library.png)

## Run and install

### Windows 10 and 11 (x64)

Extract the portable package and open `wallfy.exe`. Keep the included `ffmpeg` and `fonts` folders beside the executable. The package bundles FFmpeg and Noto Sans JP. Wallfy stores its settings in `%APPDATA%\Wallfy`.

To build on Windows with Rust and a configured toolchain, run `cargo build --locked --release`. Wallfy looks for FFmpeg, FFplay, and FFprobe in the `ffmpeg` subfolder beside the executable or on your PATH. The `scripts/package-windows.py` script builds the ZIP from the executable, an FFmpeg distribution with a `bin` folder, and a folder containing `NotoSansJP.ttf` and `OFL.txt`.

### Linux

On Arch Linux, install the dependencies and build Wallfy:

```sh
sudo pacman -S rust ffmpeg zenity fontconfig noto-fonts noto-fonts-cjk aubio
cargo run --release
```

Aubio is optional and can estimate BPM. You can also use the file's BPM tags or enter the tempo manually. Noto CJK provides coverage for Japanese kanji, Chinese, and Korean. Other scripts depend on your installed fonts. You can add TTF, OTF, or TTC fonts in Settings.

To install the executable, icon, and launcher entry for your user account:

```sh
./scripts/install.sh
```

The script also works from VSCodium Flatpak by building and running the tools on the host. It needs no administrator permissions and leaves your Hyprland or Caelestia settings alone. The launcher finds Wallfy through its `.desktop` file, which also lets you open audio files with Wallfy from your file manager.

```sh
wallfy '/path/to/song.flac'
wallfy '/path/to/one.mp3' '/path/to/two.opus'
wallfy --ajuste
wallfy --vista artists
wallfy --help
```

If `~/.local/bin` is absent from your PATH, use `~/.local/bin/wallfy` or open Wallfy from the launcher.

## Use the library

- Use the folder icon to select your music library. Wallfy remembers the folder, scans subfolders, and skips symbolic link loops. Refresh to pick up changes.
- Drop audio files onto the window or press **Ctrl+O** to add them to the session. The first track plays immediately and the rest go into the queue.
- The sidebar opens tracks, albums, artists, playlists, favorites, and recently played tracks. Hover over the icons for descriptions.
- Click a track to play it. Right-click for cover art, frames, favorites, artist credits, queue, and playlist actions.
- Each artist page shows a circular portrait, albums, and tracks. Wallfy searches Deezer for portraits and can use Wikimedia Commons when it finds a related profile. It caches photos in `retratos/` and gives priority to images you choose. **Photo source** opens the profile or image page. Artist names in the playback panel open their artist pages. Right-click to change the display name while retaining the file tags.
- Artist credits split on `;`, `feat.`, `ft.`, `featuring`, ` & `, ` / `, and comma-separated lists of three or more names. Names such as `AC/DC` and `Tyler, The Creator` stay intact. Use **Edit artists** to correct credits by separating names with semicolons.
- The queue opens in the right panel. Drag rows to reorder them, double-click to play an entry, or open its context menu to remove it or play it next.
- Repeat cycles through off, the entire collection, and one track. Shuffle plays the selection once per cycle without repeating tracks.
- The lyrics and queue buttons switch the right panel's contents. The playback controls stay available throughout.

Press **Space** to play or pause, **Ctrl+← / Ctrl+→** to skip backward or forward, **Ctrl+O** to open a file, and **F2** to open Customize. On Linux, MPRIS connects Wallfy to the desktop player and media keys.

## Customize the layout

The gear icon opens **Settings** inside Wallfy. Open **Customize** to enter editing mode. You can close Settings and keep editing, then select the checkmark in the header to finish. Wallfy saves changes automatically.

![Wallfy's customization panel open over the album library with Aero frames](docs/screenshots/customize.png)

### Ordered

Drag cards, navigation icons, and controls within their groups to reorder them. Each cell keeps its place without overlapping other cells. Drag a panel header to another panel's edge to dock it above, below, or alongside it. Drop it in the center to swap the panels. Drag dividers to resize the panels.

Select **+** to add an image or animation to a panel. Drag decorations to reorder them or move them between panels. Each panel has a dedicated, scrollable area for decorations.

### Free / absolute

Set individual positions and sizes within each panel. Select an item and drag its bottom-right corner to resize it. Controls can move outside their original rows and overlap other items.

Right-click a panel header to undock it into a floating panel inside Wallfy. Drag its header to move it and its corner to resize it. Drag it to another panel to dock it again. Decorations can belong to a panel or sit on the full canvas.

Restore the layout to return to a usable arrangement and keep your images. Restore an individual item to clear its customization. When you switch back to Ordered, canvas decorations move to the decorations panel. Decorations that already belong to panels use their reserved rows.

### Cover art, frames, and icons

- **Cover art or portrait** sets the image for a track, album, artist, or playlist.
- **Outer frame** sets the border and header around the card, with the title above the cover. Choose a simple border, the **Aero / Windows 7** style, or an image, GIF, or video.
- **Icon or image** replaces the artwork on a control.

Media frames use eight pieces around an empty center, so opaque artwork can also serve as a border. Use the left, top, right, and bottom sliders to set which portion of the source image forms each edge. Adjust the frame width and apply it to one card or the entire library. Artist portraits use circular borders.

Wallfy accepts **JPG, PNG, WebP, GIF, MP4, WebM, MKV, MOV, and M4V**. It copies imported media into its settings directory so you can move the original files. Decorative videos play silently.

### Animations, progress bars, and themes

Under **Settings → General**, you can choose:

- English or Spanish.
- The Obsidian, Violet, Ocean, Forest, or Aero theme, or your own background, panel, text, and accent colors.
- A straight progress bar or decorative bars. Both let you seek. The decorative bars show a stylized playback indicator.
- BPM sync and the number of beats in each animation loop. You can also set these per item. At 120 BPM and four beats per loop, for example, a GIF completes a loop every two seconds. A synced animation freezes when playback pauses and follows the track position when you seek.

Wallfy uses BPM tags, an Aubio estimate from up to 90 seconds of audio, or a tempo you enter manually. The estimate assumes a constant tempo. Animations retain their original duration when BPM is unavailable and use their own clock when sync is off.

To limit resource use, Wallfy samples animations at up to **96 frames, 24 fps, and 256 pixels per side** while preserving the full loop duration. Static images are reduced to 768 pixels. The decoded-media cache holds up to 128 MiB and 64 items, and decoding runs on a background thread.

## Lyrics

When you open Lyrics, Wallfy first looks for an `.lrc` or `.txt` file beside the audio. It looks up lyrics online if it finds no local file. Synchronized lyrics follow the current line, and clicking a line seeks to its timestamp. Wallfy also displays plain lyrics and identifies instrumental tracks. [LRCLIB](https://lrclib.net)

The online lookup sends only the title, artist, album, and duration. It runs when you open the Lyrics panel and caches results for offline use. Wallfy respects the service's retry delays. You can turn online lookup off under **Settings → Library**. Availability depends on the file metadata and the LRCLIB catalog.

## Configuration and source code

Wallfy stores `interfaz.json` in `${XDG_CONFIG_HOME:-~/.config}/wallfy` on Linux and in `%APPDATA%\Wallfy` on Windows. The settings directory also holds imported media in `imagenes/`, added fonts in `fonts/`, extracted covers in `caratulas/`, lyrics in `letras/`, and tempo estimates in `tempo-v2.json`. On its first run on Linux, Wallfy reads the previous `reproductor` settings if available. It saves to a temporary file before renaming it to protect the existing layout.

Use a separate settings directory to experiment:

```sh
cargo run -- --config-dir /tmp/wallfy-test
```

| File | Responsibility |
| --- | --- |
| `src/audio.rs` | Playback processes, pause, position, volume, queue, and repeat |
| `src/library.rs` | Files, tags, cache, and artist credits |
| `src/config.rs` | JSON settings and migration |
| `src/layout.rs` | Docked panels and reordering |
| `src/ui/docking.rs`, `editor.rs` | Dragging, resizing, and layout modes |
| `src/ui/views.rs`, `cards.rs`, `player.rs` | Library, cards, playback, queue, and lyrics |
| `src/ui/settings.rs`, `icons.rs` | Customization, themes, language, and vector icons |
| `src/ui/art.rs` | Media cache, animation, and frames with empty centers |
| `src/analysis.rs`, `lyrics.rs` | Tempo and lyrics |
| `src/fonts.rs`, `desktop.rs` | Fonts and MPRIS |

Run the project's checks and build a release:

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Integration tests require FFmpeg, FFplay, and Aubio. Playback tests use a dummy audio device. Lyrics tests run offline. To capture the interface in a graphical session without registering MPRIS, run:

```sh
wallfy --config-dir /tmp/wallfy-test --screenshot /tmp/wallfy.png
```

## References

Nocturne's artist page, queue, and lyrics informed Wallfy's navigation and feature design. Wallfy is an independent implementation in Rust. [Jeffser/Nocturne](https://github.com/Jeffser/Nocturne) · [Artist page](https://github.com/Jeffser/Nocturne/blob/36363fbeb7770159cac15aed7f2a1f60f14cf78b/src/widgets/artist/page.py) · [Queue](https://github.com/Jeffser/Nocturne/blob/36363fbeb7770159cac15aed7f2a1f60f14cf78b/src/widgets/playing/queue_page.py) · [Lyrics](https://github.com/Jeffser/Nocturne/blob/36363fbeb7770159cac15aed7f2a1f60f14cf78b/src/widgets/lyrics/helpers.py)

### More customization and lyrics controls

Under **Settings → General**, choose a scale of 70, 80, 90, 100, or 120%. In **Customize**, you can edit interface labels, change card titles and subtitles, resize the selected item, and save multiple layout profiles. In Ordered mode, items resize within the panel space and you can drag decorations between panels. In Free mode, press **Delete** to hide an item and use **Customize** to bring it back. **Delete** removes decorations in either mode. **Ctrl+Z** undoes layout changes during the session.

In Lyrics, **Paste LRCLIB link** attaches a track page or API link to the current song. **Rōmaji** displays an automatic reading of Japanese and lets you search in that form. Some kanji can have multiple readings. Under **General**, **Tap tempo** estimates BPM from at least four taps. Use **½×** and **2×** to correct a half-time or double-time estimate.

After building Wallfy on Linux, run this command to create an archive you can copy to a USB drive:

```sh
./scripts/package-linux.sh
```

The archive includes instructions and the requirements for the destination computer.

## License

Wallfy's source code is available under the [MIT License](LICENSE). Dependencies, FFmpeg, and Noto Sans JP retain their own licenses.
