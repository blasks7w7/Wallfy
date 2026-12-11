//! Animated images (GIF, animated WebP) turned into a sprite sheet, so the interface can
//! pick the frame itself and keep the loop in time with the song's tempo.
use image::{codecs::gif::GifDecoder, codecs::webp::WebPDecoder, AnimationDecoder, Frame, RgbaImage};
use serde::Serialize;
use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

const MAX_FRAMES: usize = 96;
const MAX_SIDE: u32 = 256;

#[derive(Clone, Serialize)]
pub struct Sprite {
    /// Sprite sheet inside Wallfy's images folder (served by `cover://…/f/`).
    pub sheet: String,
    pub frames: usize,
    pub columns: usize,
    pub width: u32,
    pub height: u32,
    /// Length of one loop of the original animation, in milliseconds.
    pub duration: f64,
}

fn frames(path: &Path) -> Result<Vec<Frame>, String> {
    let reader = BufReader::new(File::open(path).map_err(|e| e.to_string())?);
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let frames = match extension.as_str() {
        "gif" => GifDecoder::new(reader).map_err(|e| e.to_string())?.into_frames().collect_frames(),
        "webp" => WebPDecoder::new(reader).map_err(|e| e.to_string())?.into_frames().collect_frames(),
        _ => return Err("Usa un GIF o un WebP animado".into()),
    };
    frames.map_err(|e| e.to_string())
}

pub fn sprite(dir: &Path, path: &Path) -> Result<Sprite, String> {
    let base = dir.join("imagenes").canonicalize().map_err(|e| e.to_string())?;
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    if !path.starts_with(&base) {
        return Err("La imagen debe importarse primero".into());
    }
    let stamp = std::fs::metadata(&path).and_then(|m| m.modified()).map(|t| format!("{t:?}")).unwrap_or_default();
    let key = format!("{:016x}", crate::art::fnv(&format!("{}|{stamp}", path.display())));
    let sheet_path: PathBuf = base.join("sprites").join(format!("{key}.png"));
    let info_path = sheet_path.with_extension("json");
    if let Some(info) = std::fs::read(&info_path).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) {
        if sheet_path.is_file() {
            if let Ok(sprite) = serde_json::from_value::<SpriteInfo>(info) {
                return Ok(sprite.with_sheet(&sheet_path));
            }
        }
    }
    let all = frames(&path)?;
    if all.is_empty() {
        return Err("La animación no tiene fotogramas".into());
    }
    let duration: f64 = all
        .iter()
        .map(|f| {
            let (n, d) = f.delay().numer_denom_ms();
            // Browsers treat very short GIF delays as 100 ms.
            let ms = n as f64 / d.max(1) as f64;
            if ms < 20.0 { 100.0 } else { ms }
        })
        .sum();
    // Sample evenly when the animation has more frames than the sheet holds.
    let picked: Vec<&Frame> = if all.len() > MAX_FRAMES {
        (0..MAX_FRAMES).map(|i| &all[i * all.len() / MAX_FRAMES]).collect()
    } else {
        all.iter().collect()
    };
    let (w0, h0) = picked[0].buffer().dimensions();
    let scale = (MAX_SIDE as f64 / w0.max(h0) as f64).min(1.0);
    let (w, h) = (((w0 as f64 * scale).round() as u32).max(1), ((h0 as f64 * scale).round() as u32).max(1));
    let columns = (picked.len() as f64).sqrt().ceil() as usize;
    let rows = picked.len().div_ceil(columns);
    let mut sheet = RgbaImage::new(w * columns as u32, h * rows as u32);
    for (i, frame) in picked.iter().enumerate() {
        let resized = image::imageops::resize(frame.buffer(), w, h, image::imageops::FilterType::Triangle);
        image::imageops::replace(&mut sheet, &resized, (i % columns) as i64 * w as i64, (i / columns) as i64 * h as i64);
    }
    std::fs::create_dir_all(sheet_path.parent().unwrap()).map_err(|e| e.to_string())?;
    sheet.save_with_format(&sheet_path, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    let info = SpriteInfo { frames: picked.len(), columns, width: w, height: h, duration };
    let _ = std::fs::write(&info_path, serde_json::to_vec(&info).unwrap_or_default());
    Ok(info.with_sheet(&sheet_path))
}

#[derive(Serialize, serde::Deserialize)]
struct SpriteInfo {
    frames: usize,
    columns: usize,
    width: u32,
    height: u32,
    duration: f64,
}

impl SpriteInfo {
    fn with_sheet(self, sheet: &Path) -> Sprite {
        Sprite {
            sheet: sheet.display().to_string(),
            frames: self.frames,
            columns: self.columns,
            width: self.width,
            height: self.height,
            duration: self.duration,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{codecs::gif::GifEncoder, Delay, Rgba};

    #[test]
    fn gif_becomes_a_sprite_sheet() {
        let dir = std::env::temp_dir().join(format!("wallfy-sprite-{}", std::process::id()));
        let images = dir.join("imagenes");
        std::fs::create_dir_all(&images).unwrap();
        let path = images.join("test.gif");
        {
            let file = File::create(&path).unwrap();
            let mut encoder = GifEncoder::new(file);
            for i in 0..5u8 {
                let frame = RgbaImage::from_pixel(40, 20, Rgba([i * 50, 0, 0, 255]));
                encoder.encode_frame(Frame::from_parts(frame, 0, 0, Delay::from_numer_denom_ms(100, 1))).unwrap();
            }
        }
        let sprite = sprite(&dir, &path).unwrap();
        assert_eq!(sprite.frames, 5);
        assert_eq!((sprite.width, sprite.height), (40, 20));
        assert!((sprite.duration - 500.0).abs() < 1.0);
        let sheet = image::open(&sprite.sheet).unwrap();
        assert_eq!(sheet.width(), 40 * sprite.columns as u32);
        // Cached the second time.
        assert_eq!(super::sprite(&dir, &path).unwrap().sheet, sprite.sheet);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
