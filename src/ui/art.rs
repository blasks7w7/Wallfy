//! A bounded cache of static/animated media. Decoding never runs on the UI thread.
use eframe::egui::{
    self, pos2, vec2, Color32, ColorImage, Painter, Rect, Stroke, TextureHandle, TextureOptions,
};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{mpsc, Arc, Mutex},
    time::Duration,
};

#[derive(Clone, Copy, Default)]
pub struct AnimationClock {
    pub song: Option<f64>,
    pub song_advancing: bool,
    pub bpm: Option<f64>,
    pub offset: f64,
    pub wall: f64,
}
#[derive(Clone, Copy)]
pub struct Texture {
    pub id: egui::TextureId,
    pub aspect: f32,
}
struct Clip {
    frames: Vec<ColorImage>,
    duration: f64,
}
struct Cached {
    clip: Clip,
    textures: HashMap<(bool, u32), (TextureHandle, usize)>,
    used: u64,
    bytes: usize,
}
struct Job {
    path: PathBuf,
    ctx: egui::Context,
}
pub struct Images {
    cache: HashMap<PathBuf, Cached>,
    pending: HashSet<PathBuf>,
    failed: HashSet<PathBuf>,
    jobs: mpsc::Sender<Job>,
    results: mpsc::Receiver<(PathBuf, Result<Clip, String>)>,
    counter: u64,
    pub clock: AnimationClock,
    pub sync: bool,
    pub beats: f32,
    pub needs_tempo: bool,
    pub errors: Vec<String>,
}
impl Default for Images {
    fn default() -> Self {
        let (jobs, rx) = mpsc::channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        let (tx, results) = mpsc::channel();
        for _ in 0..2 {
            let jobs = rx.clone();
            let results = tx.clone();
            std::thread::spawn(move || loop {
                let job = match jobs.lock().unwrap().recv() {
                    Ok(job) => job,
                    Err(_) => break,
                };
                let result = decode(&job.path);
                let _ = results.send((job.path, result));
                job.ctx.request_repaint();
            });
        }
        Self {
            cache: HashMap::new(),
            pending: HashSet::new(),
            failed: HashSet::new(),
            jobs,
            results,
            counter: 0,
            clock: AnimationClock::default(),
            sync: true,
            beats: 4.0,
            needs_tempo: false,
            errors: Vec::new(),
        }
    }
}
impl Images {
    pub fn poll(&mut self, _ctx: &egui::Context) {
        while let Ok((path, result)) = self.results.try_recv() {
            self.pending.remove(&path);
            match result {
                Ok(clip) => {
                    let bytes = clip
                        .frames
                        .iter()
                        .map(|f| f.pixels.len() * 4)
                        .sum::<usize>();
                    while !self.cache.is_empty()
                        && (self.cache.len() >= 64
                            || self.cache.values().map(|v| v.bytes).sum::<usize>() + bytes
                                > 128 * 1024 * 1024)
                    {
                        let oldest = self
                            .cache
                            .iter()
                            .min_by_key(|(_, v)| v.used)
                            .map(|(k, _)| k.clone())
                            .unwrap();
                        self.cache.remove(&oldest);
                    }
                    self.cache.insert(
                        path,
                        Cached {
                            clip,
                            textures: HashMap::new(),
                            used: self.counter,
                            bytes,
                        },
                    );
                }
                Err(error) => {
                    self.failed.insert(path);
                    self.errors.push(error);
                }
            }
        }
    }
    pub fn texture(&mut self, ctx: &egui::Context, path: &Path) -> Option<Texture> {
        self.texture_with(ctx, path, self.sync, self.beats)
    }
    pub fn texture_with(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        sync: bool,
        beats: f32,
    ) -> Option<Texture> {
        self.counter = self.counter.wrapping_add(1);
        if let Some(entry) = self.cache.get_mut(path) {
            entry.used = self.counter;
            let index = frame_index(
                entry.clip.frames.len(),
                entry.clip.duration,
                self.clock,
                sync,
                beats,
            );
            let key = if entry.clip.frames.len() == 1 {
                (false, 0)
            } else {
                (sync, beats.to_bits())
            };
            // Reusing one file with different tempos must not overwrite another widget's texture.
            if entry.textures.len() >= 16 && !entry.textures.contains_key(&key) {
                entry.textures.clear();
            }
            let (texture, previous) = entry.textures.entry(key).or_insert_with(|| {
                (
                    ctx.load_texture(
                        path.to_string_lossy(),
                        entry.clip.frames[index].clone(),
                        TextureOptions::LINEAR,
                    ),
                    index,
                )
            });
            if *previous != index {
                texture.set(entry.clip.frames[index].clone(), TextureOptions::LINEAR);
                *previous = index;
            }
            if entry.clip.frames.len() > 1 {
                self.needs_tempo |= sync;
                if !sync || self.clock.song.is_none() || self.clock.song_advancing {
                    ctx.request_repaint_after(Duration::from_millis(40));
                }
            }
            let size = texture.size();
            return Some(Texture {
                id: texture.id(),
                aspect: size[0] as f32 / size[1] as f32,
            });
        }
        if self.pending.len() < 24
            && !self.failed.contains(path)
            && self.pending.insert(path.to_path_buf())
        {
            let _ = self.jobs.send(Job {
                path: path.to_path_buf(),
                ctx: ctx.clone(),
            });
        }
        None
    }
}

pub fn frame_index(
    count: usize,
    duration: f64,
    clock: AnimationClock,
    sync: bool,
    beats: f32,
) -> usize {
    if count < 2 {
        return 0;
    }
    let phase = if sync {
        if let (Some(position), Some(bpm)) =
            (clock.song, clock.bpm.filter(|v| v.is_finite() && *v > 0.0))
        {
            ((position - clock.offset) * bpm / 60.0 / (beats as f64).clamp(0.25, 32.0))
                .rem_euclid(1.0)
        } else {
            (clock.song.unwrap_or(clock.wall) / duration.max(0.01)).rem_euclid(1.0)
        }
    } else {
        (clock.wall / duration.max(0.01)).rem_euclid(1.0)
    };
    ((phase * count as f64).floor() as usize).min(count - 1)
}
pub fn supported(path: &Path) -> bool {
    path.extension().and_then(|p| p.to_str()).is_some_and(|e| {
        [
            "png", "jpg", "jpeg", "webp", "gif", "mp4", "webm", "mkv", "mov", "m4v",
        ]
        .iter()
        .any(|s| s.eq_ignore_ascii_case(e))
    })
}
pub fn animated(path: &Path) -> bool {
    path.extension().and_then(|p| p.to_str()).is_some_and(|e| {
        ["gif", "mp4", "webm", "mkv", "mov", "m4v"]
            .iter()
            .any(|s| s.eq_ignore_ascii_case(e))
    })
}
pub fn dimensions(path: &Path) -> Result<(u32, u32, f64), String> {
    let output = crate::platform::command("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,duration:format=duration",
            "-of",
            "json",
            "-i",
        ])
        .arg(path)
        .output()
        .map_err(|e| e.to_string())?;
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let stream = &value["streams"][0];
    let w = stream["width"].as_u64().unwrap_or(0) as u32;
    let h = stream["height"].as_u64().unwrap_or(0) as u32;
    let duration = value["format"]["duration"]
        .as_str()
        .or_else(|| stream["duration"].as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);
    if !output.status.success() || w == 0 || h == 0 {
        return Err("El archivo no contiene una imagen o vídeo compatible.".into());
    }
    Ok((w, h, duration))
}
fn decode(path: &Path) -> Result<Clip, String> {
    if !animated(path) {
        let image = image::open(path).map_err(|e| e.to_string())?;
        let image = if image.width() > 768 || image.height() > 768 {
            image.thumbnail(768, 768)
        } else {
            image
        }
        .into_rgba8();
        return Ok(Clip {
            frames: vec![ColorImage::from_rgba_unmultiplied(
                [image.width() as usize, image.height() as usize],
                image.as_raw(),
            )],
            duration: 1.0,
        });
    }
    let (width, height, mut duration) = dimensions(path)?;
    if duration <= 0.0
        && path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("gif"))
    {
        duration = 0.1;
    }
    if !duration.is_finite() || duration <= 0.0 {
        return Err("La animación no tiene una duración válida.".into());
    }
    let scale = (256.0 / width.max(height) as f64).min(1.0);
    let w = (width as f64 * scale).round().max(1.0) as usize;
    let h = (height as f64 * scale).round().max(1.0) as usize;
    let fps = (96.0 / duration).min(24.0);
    let mut command = crate::platform::command("ffmpeg");
    command.args([
        "-v",
        "error",
        "-nostdin",
        "-threads",
        "1",
        "-filter_threads",
        "1",
    ]);
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gif"))
    {
        command.args(["-ignore_loop", "1"]);
    }
    let output = command
        .arg("-i")
        .arg(path)
        .args([
            "-an",
            "-vf",
            &format!("fps={fps},scale={w}:{h}"),
            "-frames:v",
            "96",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!("No se pudo decodificar {}", path.display()));
    }
    let frames: Vec<_> = output
        .stdout
        .chunks_exact(w * h * 4)
        .map(|bytes| ColorImage::from_rgba_unmultiplied([w, h], bytes))
        .collect();
    if frames.is_empty() {
        return Err("La animación no contiene fotogramas.".into());
    }
    Ok(Clip { frames, duration })
}

pub fn paint_image(p: &Painter, texture: Texture, rect: Rect, circle: bool) {
    let target_aspect = rect.width() / rect.height().max(1.0);
    let crop = if texture.aspect > target_aspect {
        vec2(target_aspect / texture.aspect, 1.0)
    } else {
        vec2(1.0, texture.aspect / target_aspect)
    };
    let uv = Rect::from_center_size(pos2(0.5, 0.5), crop);
    if !circle {
        p.image(texture.id, rect, uv, Color32::WHITE);
        return;
    }
    let mut mesh = egui::Mesh::with_texture(texture.id);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.center(),
        uv: uv.center(),
        color: Color32::WHITE,
    });
    for i in 0..=64 {
        let a = i as f32 / 64.0 * std::f32::consts::TAU;
        let v = vec2(a.cos(), a.sin()) * 0.5;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: rect.center() + v * rect.size(),
            uv: uv.center() + v * uv.size(),
            color: Color32::WHITE,
        });
        if i > 0 {
            mesh.indices.extend([0, i, i + 1]);
        }
    }
    p.add(mesh);
}
/// Eight slices around an empty centre: even an opaque source never covers the song artwork.
pub fn border_patches(rect: Rect, insets: [f32; 4], thickness: f32, top: f32) -> Vec<(Rect, Rect)> {
    if !rect.is_positive() {
        return Vec::new();
    }
    let t = thickness
        .max(0.0)
        .min(rect.width().min(rect.height()) * 0.25);
    let top = top.clamp(t, rect.height() * 0.45);
    let xs = [rect.left(), rect.left() + t, rect.right() - t, rect.right()];
    let ys = [
        rect.top(),
        rect.top() + top,
        rect.bottom() - t,
        rect.bottom(),
    ];
    let us = [
        0.0,
        insets[0].clamp(0.01, 0.45),
        1.0 - insets[2].clamp(0.01, 0.45),
        1.0,
    ];
    let vs = [
        0.0,
        insets[1].clamp(0.01, 0.45),
        1.0 - insets[3].clamp(0.01, 0.45),
        1.0,
    ];
    let mut patches = Vec::new();
    for y in 0..3 {
        for x in 0..3 {
            if x == 1 && y == 1 {
                continue;
            }
            patches.push((
                Rect::from_min_max(pos2(xs[x], ys[y]), pos2(xs[x + 1], ys[y + 1])),
                Rect::from_min_max(pos2(us[x], vs[y]), pos2(us[x + 1], vs[y + 1])),
            ));
        }
    }
    patches
}
pub fn paint_border(
    p: &Painter,
    texture: Texture,
    rect: Rect,
    insets: [f32; 4],
    thickness: f32,
    top: f32,
) {
    for (dest, uv) in border_patches(rect, insets, thickness, top) {
        p.image(texture.id, dest, uv, Color32::WHITE);
    }
}
pub fn placeholder(p: &Painter, rect: Rect, seed: &str, circle: bool) {
    let hash = seed
        .bytes()
        .fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let palettes = [
        [76, 63, 112],
        [44, 83, 84],
        [119, 76, 62],
        [76, 83, 116],
        [99, 67, 91],
        [81, 95, 63],
    ];
    let [r, g, b] = palettes[hash as usize % palettes.len()];
    let color = Color32::from_rgb(r, g, b);
    let c = rect.center();
    let radius = rect.width().min(rect.height()) * 0.43;
    if circle {
        p.circle_filled(c, radius, color);
    } else {
        p.rect_filled(rect, 5, color);
    }
    p.circle_filled(c, radius * 0.82, Color32::from_black_alpha(100));
    for scale in [0.62, 0.7, 0.78] {
        p.circle_stroke(
            c,
            radius * scale,
            Stroke::new(1.0_f32, Color32::from_white_alpha(25)),
        );
    }
    p.circle_filled(c, radius * 0.27, color.gamma_multiply(1.6));
    p.circle_filled(c, 3.0, Color32::from_rgb(18, 17, 22));
    if circle {
        super::icons::draw(
            p,
            Rect::from_center_size(c, vec2(radius, radius)),
            super::icons::Icon::Artist,
            Color32::from_white_alpha(190),
        );
    }
}

/// Extract covers lazily, off the UI thread. Sidecar artwork always takes precedence.
pub fn extract_cover(track: &Path, output: &Path) -> bool {
    if output.is_file() {
        return true;
    }
    if let Some(parent) = output.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    crate::platform::command("ffmpeg")
        .args([
            "-v",
            "error",
            "-nostdin",
            "-threads",
            "1",
            "-filter_threads",
            "1",
            "-y",
            "-i",
        ])
        .arg(track)
        .args([
            "-an",
            "-map",
            "0:v:0",
            "-frames:v",
            "1",
            "-vf",
            "scale=600:600:force_original_aspect_ratio=decrease",
        ])
        .arg(output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn paint_ring(p: &Painter, texture: Texture, rect: Rect, thickness: f32) {
    let mut mesh = egui::Mesh::with_texture(texture.id);
    let radius = rect.width().min(rect.height()) * 0.5;
    let inner = (radius - thickness).max(radius * 0.5);
    for i in 0..=64 {
        let angle = i as f32 / 64.0 * std::f32::consts::TAU;
        let unit = vec2(angle.cos(), angle.sin());
        for r in [radius, inner] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: rect.center() + unit * r,
                uv: pos2(0.5, 0.5) + unit * (r / radius * 0.5),
                color: Color32::WHITE,
            });
        }
        if i > 0 {
            let a = (i - 1) * 2;
            mesh.indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }
    p.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bpm_frames_follow_song_position_and_freeze_while_paused() {
        let mut clock = AnimationClock {
            song: Some(0.5),
            song_advancing: true,
            bpm: Some(120.0),
            offset: 0.0,
            wall: 100.0,
        };
        assert_eq!(frame_index(16, 3.0, clock, true, 4.0), 4);
        clock.wall = 101.0;
        assert_eq!(frame_index(16, 3.0, clock, true, 4.0), 4);
        clock.song = Some(2.0);
        assert_eq!(frame_index(16, 3.0, clock, true, 4.0), 0);
        clock.song = Some(1.0);
        assert_eq!(frame_index(16, 3.0, clock, true, 4.0), 8);
    }
    #[test]
    fn media_border_never_paints_the_artwork_center() {
        let outer = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 240.0));
        let center = Rect::from_min_max(pos2(10.0, 30.0), pos2(190.0, 230.0));
        let patches = border_patches(outer, [0.1, 0.2, 0.1, 0.1], 10.0, 30.0);
        assert_eq!(patches.len(), 8);
        for (dest, uv) in patches {
            assert!(!dest.intersects(center.shrink(0.1)));
            assert!(outer.contains_rect(dest));
            assert!(Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)).contains_rect(uv));
        }
    }
    #[test]
    fn gif_and_video_decode_multiple_frames_with_bounded_memory() {
        let dir = std::env::temp_dir().join(format!("wallfy-animation-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for ext in ["gif", "mp4"] {
            let path = dir.join(format!("animation.{ext}"));
            assert!(crate::platform::command("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=64x64:rate=12:duration=1",
                    "-an"
                ])
                .arg(&path)
                .status()
                .unwrap()
                .success());
            let clip = decode(&path).unwrap();
            assert!(clip.frames.len() > 1 && clip.frames.len() <= 96);
            assert_ne!(
                clip.frames.first().unwrap().pixels,
                clip.frames.last().unwrap().pixels
            );
            assert!(clip.frames[0].width() <= 256);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
