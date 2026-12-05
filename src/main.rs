#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;
use wallfy::{config, ui::PlayerApp};

fn main() -> eframe::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mut config_dir = config::directory().unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    let mut screenshot = None;
    let mut adjustment = false;
    let mut view = String::from("canciones");
    let mut files = Vec::new();
    let mut isolated = false;
    let mut positional = false;
    while let Some(arg) = args.next() {
        if !positional && arg == "--" {
            positional = true;
        } else if !positional && arg == "--config-dir" {
            config_dir = args
                .next()
                .map(PathBuf::from)
                .unwrap_or_else(|| usage_error("--config-dir necesita una ruta / needs a path"));
            isolated = true;
        } else if !positional && arg == "--screenshot" {
            screenshot =
                Some(args.next().map(PathBuf::from).unwrap_or_else(|| {
                    usage_error("--screenshot necesita una ruta / needs a path")
                }));
        } else if !positional && arg == "--ajuste" {
            adjustment = true;
        } else if !positional && arg == "--vista" {
            view = args
                .next()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        } else if !positional && (arg == "--help" || arg == "-h") {
            println!("Wallfy — Tu música, a tu manera\n\nwallfy [ARCHIVO…] [--ajuste] [--vista canciones|albumes|artistas|playlists]\n       [--config-dir RUTA] [--screenshot IMAGEN.png]\n\nFLAC · MP3 · M4A · Opus\nF2: Personalizar | Espacio: reproducir/pausar | Ctrl+O: abrir archivo\nSpace: play/pause | Ctrl+Left/Right: previous/next");
            return Ok(());
        } else if !positional && arg.to_string_lossy().starts_with('-') {
            usage_error("Opción desconocida / Unknown option. Usa --help.");
        } else {
            let value = arg.to_string_lossy();
            let path = if value.starts_with("file:") {
                url::Url::parse(&value)
                    .ok()
                    .and_then(|u| u.to_file_path().ok())
                    .unwrap_or_else(|| usage_error("URI no válida / Invalid URI"))
            } else {
                PathBuf::from(arg)
            };
            #[cfg(unix)]
            let path = path.canonicalize().unwrap_or(path);
            #[cfg(windows)]
            let path = std::path::absolute(&path).unwrap_or(path);
            files.push(path);
        }
    }
    if !isolated
        && screenshot.is_none()
        && !adjustment
        && view == "canciones"
        && wallfy::desktop::forward(&files)
    {
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_app_id("wallfy")
            .with_title("Wallfy")
            .with_inner_size([1320.0, 920.0])
            .with_min_inner_size([540.0, 420.0]),
        renderer: eframe::Renderer::Glow,
        // EGL can block a synchronized swap when a Wayland surface is off-screen.
        // Wallfy already schedules playback and animation repaints at fixed intervals.
        vsync: false,
        ..Default::default()
    };
    eframe::run_native(
        "Wallfy",
        options,
        Box::new(move |cc| {
            let mut app = PlayerApp::new(cc, config_dir, screenshot);
            app.show_view(&view);
            if adjustment {
                app.open_editor();
            }
            if !files.is_empty() {
                app.open_files(files, &cc.egui_ctx);
            }
            Ok(Box::new(app))
        }),
    )
}
fn usage_error(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(2)
}
