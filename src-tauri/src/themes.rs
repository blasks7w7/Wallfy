//! Community themes, in Spicetify's layout: a folder with `color.ini` (color schemes),
//! `user.css` and optionally `theme.js`. Themes live in `<config>/themes/<name>/` and are
//! served to the interface through `theme://localhost/<name>/<file>`.
use crate::net;
use serde::Serialize;
use std::{
    fs,
    io::{Cursor, Read},
    path::{Component, Path, PathBuf},
};

const MAX_DOWNLOAD: u64 = 60 << 20;
const MAX_FILE: u64 = 20 << 20;

#[derive(Serialize)]
pub struct Theme {
    pub name: String,
    pub color_ini: Option<String>,
    pub has_css: bool,
    pub has_js: bool,
    /// Hash of theme.js, to ask again if the file changes.
    pub js_hash: Option<String>,
    pub preview: Option<String>,
}

pub fn root(dir: &Path) -> PathBuf {
    dir.join("themes")
}

fn is_theme(path: &Path) -> bool {
    ["color.ini", "user.css", "theme.js"].iter().any(|f| path.join(f).is_file())
}

fn clean_name(name: &str) -> Option<String> {
    let name: String = name
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '\0') && !c.is_control())
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .to_string();
    (!name.is_empty() && name.len() <= 80).then_some(name)
}

pub fn list(dir: &Path) -> Vec<Theme> {
    let mut themes: Vec<Theme> = fs::read_dir(root(dir))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let js = fs::read(path.join("theme.js")).ok();
            Some(Theme {
                color_ini: fs::read_to_string(path.join("color.ini")).ok(),
                has_css: path.join("user.css").is_file(),
                has_js: js.is_some(),
                js_hash: js.map(|bytes| format!("{:016x}", crate::art::fnv(&String::from_utf8_lossy(&bytes)))),
                preview: ["screenshot.png", "screenshot.jpg", "preview.png", "preview.jpg", "screenshots/screenshot.png"]
                    .into_iter()
                    .find(|f| path.join(f).is_file())
                    .map(str::to_string),
                name,
            })
        })
        .collect();
    themes.sort_by_key(|t| t.name.to_lowercase());
    themes
}

/// Copy a theme folder (or every theme folder inside it). Returns installed names.
pub fn install_folder(dir: &Path, source: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    find_themes(source, 0, &mut found);
    // Built and source copies of the same theme: keep the built one.
    let built: Vec<PathBuf> = found
        .iter()
        .filter(|p| p.file_name().is_some_and(|n| n == "release" || n == "dist"))
        .filter_map(|p| p.parent().map(Path::to_path_buf))
        .collect();
    found.retain(|p| !(p.file_name().is_some_and(|n| n == "src") && p.parent().is_some_and(|parent| built.iter().any(|b| b == parent))));
    if found.is_empty() {
        return Err("No se encontró ningún tema (color.ini, user.css o theme.js).".into());
    }
    let mut names = Vec::new();
    for folder in found {
        let name = clean_name(&theme_name(&folder)).ok_or("Nombre de tema no válido")?;
        let target = root(dir).join(&name);
        let tmp = root(dir).join(format!(".{name}.tmp"));
        let _ = fs::remove_dir_all(&tmp);
        copy_dir(&folder, &tmp, 0).map_err(|e| e.to_string())?;
        let _ = fs::remove_dir_all(&target);
        fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
        names.push(name);
    }
    Ok(names)
}

/// Folder name, or the repository's name for generic folders ("release", "src"…).
fn theme_name(folder: &Path) -> String {
    const GENERIC: [&str; 7] = ["release", "dist", "src", "theme", "build", "out", "themes"];
    let strip = |name: &str| {
        let mut name = name.to_string();
        for suffix in ["-HEAD", "-main", "-master"] {
            if let Some(stripped) = name.strip_suffix(suffix) {
                name = stripped.to_string();
            }
        }
        name
    };
    let mut current = folder;
    loop {
        let name = current.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if !GENERIC.contains(&name.to_lowercase().as_str()) || current.parent().is_none() {
            return strip(&name);
        }
        current = current.parent().unwrap();
    }
}

fn find_themes(path: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    if depth > 3 {
        return;
    }
    if is_theme(path) {
        found.push(path.to_path_buf());
        return;
    }
    let Ok(entries) = fs::read_dir(path) else { return };
    let mut dirs: Vec<_> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| e.path())
        .collect();
    dirs.sort();
    for dir in dirs {
        find_themes(&dir, depth + 1, found);
    }
}

fn copy_dir(from: &Path, to: &Path, depth: usize) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    if depth > 6 {
        return Ok(());
    }
    for entry in fs::read_dir(from)?.flatten() {
        let kind = entry.file_type()?;
        let name = entry.file_name();
        if name.to_string_lossy().starts_with(".git") {
            continue;
        }
        if kind.is_dir() {
            copy_dir(&entry.path(), &to.join(&name), depth + 1)?;
        } else if kind.is_file() && entry.metadata()?.len() <= MAX_FILE {
            fs::copy(entry.path(), to.join(&name))?;
        }
        // Symlinks are skipped: a theme cannot point outside its folder.
    }
    Ok(())
}

/// GitHub repository URL (optionally `/tree/<branch>/<path>`) or a direct .zip URL.
pub fn install_url(dir: &Path, input: &str) -> Result<Vec<String>, String> {
    let url = url::Url::parse(input.trim()).map_err(|_| "Enlace no válido")?;
    if url.scheme() != "https" {
        return Err("Usa un enlace https://".into());
    }
    let (zip_url, subpath) = match url.host_str() {
        Some("github.com" | "www.github.com") => {
            let parts: Vec<_> = url.path_segments().map(|s| s.filter(|p| !p.is_empty()).collect()).unwrap_or_default();
            if parts.len() < 2 {
                return Err("Enlace de GitHub incompleto: usa https://github.com/usuario/repositorio".into());
            }
            let repo = parts[1].trim_end_matches(".git");
            let (reference, sub) = if parts.len() >= 4 && parts[2] == "tree" {
                (parts[3].to_string(), parts[4..].join("/"))
            } else {
                ("HEAD".to_string(), String::new())
            };
            (format!("https://codeload.github.com/{}/{repo}/zip/{reference}", parts[0]), sub)
        }
        _ if url.path().ends_with(".zip") => (url.to_string(), String::new()),
        _ => return Err("Usa un repositorio de GitHub o un enlace a un .zip".into()),
    };
    let bytes = net::bytes(net::client().ok_or("Sin conexión")?.get(&zip_url).timeout(std::time::Duration::from_secs(120)), MAX_DOWNLOAD)
        .ok_or("No se pudo descargar el tema (¿enlace correcto? máximo 60 MB)")?;
    let staging = root(dir).join(format!(".descarga-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    let result = extract(&bytes, &staging).and_then(|_| {
        // Archives from GitHub contain one top folder (repo-branch/).
        let mut base = staging.clone();
        let entries: Vec<_> = fs::read_dir(&staging).map_err(|e| e.to_string())?.flatten().collect();
        if entries.len() == 1 && entries[0].path().is_dir() {
            base = entries[0].path();
        }
        if !subpath.is_empty() {
            base = base.join(&subpath);
        }
        install_folder(dir, &base)
    });
    let _ = fs::remove_dir_all(&staging);
    result
}

fn extract(bytes: &[u8], target: &Path) -> Result<(), String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Archivo .zip dañado: {e}"))?;
    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(|e| e.to_string())?;
        let Some(relative) = file.enclosed_name() else { continue };
        if file.is_symlink() || relative.components().any(|c| !matches!(c, Component::Normal(_))) {
            continue;
        }
        let path = target.join(relative);
        if file.is_dir() {
            fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            continue;
        }
        total += file.size();
        if file.size() > MAX_FILE || total > MAX_DOWNLOAD * 3 {
            return Err("El tema es demasiado grande".into());
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut data = Vec::with_capacity(file.size() as usize);
        file.by_ref().take(MAX_FILE).read_to_end(&mut data).map_err(|e| e.to_string())?;
        fs::write(&path, data).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn remove(dir: &Path, name: &str) -> Result<(), String> {
    let name = clean_name(name).ok_or("Nombre de tema no válido")?;
    let path = root(dir).join(name);
    if !path.starts_with(root(dir)) || !path.is_dir() {
        return Err("Tema desconocido".into());
    }
    fs::remove_dir_all(path).map_err(|e| e.to_string())
}

/// Resolve `<name>/<file>` inside the themes folder, refusing anything outside it.
pub fn file(dir: &Path, relative: &str) -> Option<PathBuf> {
    let relative = Path::new(relative);
    if relative.components().any(|c| !matches!(c, Component::Normal(_))) {
        return None;
    }
    let base = root(dir).canonicalize().ok()?;
    let path = base.join(relative).canonicalize().ok()?;
    (path.starts_with(&base) && path.is_file()).then_some(path)
}

pub fn mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("ini" | "txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn installs_nested_themes_and_refuses_escapes() {
        let base = std::env::temp_dir().join(format!("wallfy-themes-{}", std::process::id()));
        let source = base.join("repo");
        fs::create_dir_all(source.join("Dark/assets")).unwrap();
        fs::create_dir_all(source.join("Light")).unwrap();
        fs::write(source.join("Dark/color.ini"), "[base]\ntext = ffffff\n").unwrap();
        fs::write(source.join("Dark/assets/a.png"), b"x").unwrap();
        fs::write(source.join("Light/user.css"), "body{}").unwrap();
        let config = base.join("config");
        let names = install_folder(&config, &source).unwrap();
        assert_eq!(names, ["Dark", "Light"]);
        // A repository with release/ and src/ copies installs once, under the repo name.
        let repo = base.join("luminous-HEAD");
        for sub in ["release", "src"] {
            fs::create_dir_all(repo.join(sub)).unwrap();
            fs::write(repo.join(sub).join("color.ini"), "[x]\ntext = 000000\n").unwrap();
        }
        assert_eq!(install_folder(&config, &repo).unwrap(), ["luminous"]);
        remove(&config, "luminous").unwrap();
        assert!(file(&config, "Dark/assets/a.png").is_some());
        assert!(file(&config, "../repo/Dark/color.ini").is_none());
        assert_eq!(list(&config).len(), 2);
        remove(&config, "Dark").unwrap();
        assert_eq!(list(&config).len(), 1);
        fs::remove_dir_all(base).unwrap();
    }
}
