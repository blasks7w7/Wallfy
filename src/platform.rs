use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub fn command(name: &str) -> Command {
    #[cfg(unix)]
    {
        Command::new(name)
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let bundled = std::env::current_exe().ok().and_then(|exe| {
            let path = exe.parent()?.join("ffmpeg").join(format!("{name}.exe"));
            path.is_file().then_some(path)
        });
        let mut command = Command::new(bundled.as_deref().unwrap_or_else(|| Path::new(name)));
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        command
    }
}

#[derive(Clone, Copy)]
pub enum Picker {
    Folder,
    Audio,
    Font,
    Media,
}

impl Picker {
    fn title(self, english: bool) -> &'static str {
        let (es, en) = match self {
            Self::Folder => ("Carpeta de música", "Music folder"),
            Self::Audio => ("Abrir canción", "Open track"),
            Self::Font => ("Elegir fuente", "Choose font"),
            Self::Media => ("Imagen, GIF o vídeo", "Image, GIF or video"),
        };
        if english {
            en
        } else {
            es
        }
    }

    fn extensions(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Folder => ("", &[]),
            Self::Audio => ("Audio", &["flac", "mp3", "m4a", "opus"]),
            Self::Font => ("Fonts", &["ttf", "otf", "ttc"]),
            Self::Media => (
                "Media",
                &[
                    "jpg", "jpeg", "png", "webp", "gif", "mp4", "webm", "mkv", "mov", "m4v",
                ],
            ),
        }
    }
}

#[cfg(windows)]
pub fn pick(kind: Picker, folder: Option<&Path>, english: bool) -> Result<Option<PathBuf>, String> {
    let mut dialog = rfd::FileDialog::new().set_title(kind.title(english));
    if let Some(path) = folder {
        dialog = dialog.set_directory(path);
    }
    if matches!(kind, Picker::Folder) {
        Ok(dialog.pick_folder())
    } else {
        let (name, extensions) = kind.extensions();
        Ok(dialog.add_filter(name, extensions).pick_file())
    }
}

#[cfg(unix)]
pub fn pick(kind: Picker, folder: Option<&Path>, english: bool) -> Result<Option<PathBuf>, String> {
    use std::os::unix::ffi::OsStringExt;
    let mut cmd = Command::new("zenity");
    cmd.env("GTK_THEME", "Adwaita:dark")
        .arg("--file-selection")
        .arg("--title")
        .arg(kind.title(english));
    if matches!(kind, Picker::Folder) {
        cmd.arg("--directory");
    } else {
        let (name, extensions) = kind.extensions();
        let mut patterns = Vec::new();
        for extension in extensions {
            patterns.push(format!("*.{extension}"));
            patterns.push(format!("*.{}", extension.to_ascii_uppercase()));
        }
        cmd.arg(format!("--file-filter={name} | {}", patterns.join(" ")));
    }
    if let Some(folder) = folder.filter(|_| matches!(kind, Picker::Folder | Picker::Audio)) {
        cmd.arg("--filename").arg(folder.join(""));
    }
    let output = cmd.output().map_err(|error| format!("zenity: {error}"))?;
    if output.status.code() == Some(1) {
        return Ok(None);
    }
    if !output.status.success() {
        return Err("Could not open file picker / No se pudo abrir el selector".into());
    }
    let mut bytes = output.stdout;
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    Ok((!bytes.is_empty()).then(|| PathBuf::from(std::ffi::OsString::from_vec(bytes))))
}
