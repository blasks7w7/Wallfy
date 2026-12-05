//! Load custom fonts and fallbacks for scripts outside the built-in fonts.
use eframe::egui::{self, FontData, FontDefinitions, FontFamily};
#[cfg(unix)]
use std::process::Command;
use std::{collections::HashSet, path::PathBuf};

pub fn install(ctx: &egui::Context, custom: &[PathBuf]) -> Vec<String> {
    let mut fonts = FontDefinitions::default();
    let mut seen = HashSet::new();
    let mut loaded = Vec::new();
    let mut files: Vec<(PathBuf, u32)> = custom.iter().map(|p| (p.clone(), 0)).collect();
    #[cfg(unix)]
    for lang in ["ja", "zh-cn", "ko", "ar", "he", "hi", "th"] {
        if let Ok(output) = Command::new("fc-match")
            .args(["-f", "%{file}\n%{index}\n", &format!("sans:lang={lang}")])
            .output()
        {
            let value = String::from_utf8_lossy(&output.stdout);
            let mut lines = value.lines();
            if let Some(path) = lines.next() {
                files.push((
                    PathBuf::from(path),
                    lines.next().and_then(|v| v.parse().ok()).unwrap_or(0),
                ));
            }
        }
    }
    #[cfg(windows)]
    {
        let japanese = std::env::current_exe().ok().and_then(|exe| {
            let path = exe.parent()?.join("fonts").join("NotoSansJP.ttf");
            path.is_file().then_some(path)
        });
        if let Some(path) = &japanese {
            files.push((path.clone(), 0));
        }
        if let Some(system) = std::env::var_os("WINDIR") {
            let folder = PathBuf::from(system).join("Fonts");
            if japanese.is_none() {
                for name in ["YuGothR.ttc", "meiryo.ttc", "msgothic.ttc"] {
                    files.push((folder.join(name), 0));
                }
            }
            for name in ["msyh.ttc", "malgun.ttf", "segoeui.ttf", "arial.ttf"] {
                files.push((folder.join(name), 0));
            }
        }
    }
    for (path, index) in files {
        if !seen.insert(path.clone()) {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&path) {
            if ab_glyph::FontRef::try_from_slice_and_index(&bytes, index).is_err() {
                continue;
            }
            let name = format!("fallback-{}", loaded.len());
            let mut data = FontData::from_owned(bytes);
            data.index = index;
            fonts
                .font_data
                .insert(name.clone(), std::sync::Arc::new(data));
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                fonts.families.entry(family).or_default().push(name.clone());
            }
            loaded.push(path.to_string_lossy().into_owned());
        }
    }
    ctx.set_fonts(fonts);
    loaded
}

pub fn valid(path: &std::path::Path) -> bool {
    std::fs::read(path)
        .ok()
        .is_some_and(|bytes| ab_glyph::FontRef::try_from_slice(&bytes).is_ok())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn system_cjk_font_contains_kanji() {
        use ab_glyph::Font;
        let output = Command::new("fc-match")
            .args(["-f", "%{file}", "sans:lang=ja"])
            .output()
            .unwrap();
        let path = PathBuf::from(String::from_utf8(output.stdout).unwrap());
        let bytes = std::fs::read(path).unwrap();
        let font = ab_glyph::FontRef::try_from_slice(&bytes).unwrap();
        for c in ['夜', '歌', '音', '楽', '名'] {
            assert_ne!(font.glyph_id(c).0, 0, "Missing glyph: {c}");
        }
    }
}
