//! Media keys and the desktop's media controls: MPRIS on Linux, SMTC on Windows.
pub use souvlaki::{MediaControlEvent, SeekDirection};
use souvlaki::{MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
use std::{path::PathBuf, sync::mpsc, time::Duration};

pub enum Update {
    Track { title: String, artist: String, album: String, duration: f64, cover: Option<PathBuf> },
    Playback { playing: bool, paused: bool, position: f64 },
    Volume(f64),
}

#[derive(Clone)]
pub struct Media {
    tx: mpsc::Sender<Update>,
}

impl Media {
    pub fn send(&self, update: Update) {
        let _ = self.tx.send(update);
    }
}

/// `hwnd` is the main window handle (required on Windows, ignored elsewhere).
pub fn start(hwnd: Option<usize>, on_event: impl Fn(MediaControlEvent) + Send + 'static) -> Option<Media> {
    let (tx, rx) = mpsc::channel::<Update>();
    let (ready_tx, ready_rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("wallfy-media".into())
        .spawn(move || {
            let config = PlatformConfig {
                display_name: "Wallfy",
                dbus_name: "wallfy",
                hwnd: hwnd.map(|h| h as *mut std::ffi::c_void),
            };
            let mut controls = match MediaControls::new(config) {
                Ok(controls) => controls,
                Err(error) => {
                    eprintln!("Controles multimedia no disponibles: {error:?}");
                    let _ = ready_tx.send(false);
                    return;
                }
            };
            if let Err(error) = controls.attach(on_event) {
                eprintln!("Controles multimedia no disponibles: {error:?}");
                let _ = ready_tx.send(false);
                return;
            }
            let _ = ready_tx.send(true);
            for update in rx {
                let result = match update {
                    Update::Track { title, artist, album, duration, cover } => {
                        let cover = cover.and_then(|p| url::Url::from_file_path(p).ok()).map(String::from);
                        controls.set_metadata(MediaMetadata {
                            title: Some(&title),
                            artist: Some(&artist),
                            album: Some(&album),
                            cover_url: cover.as_deref(),
                            duration: (duration > 0.0).then(|| Duration::from_secs_f64(duration)),
                        })
                    }
                    Update::Playback { playing, paused, position } => {
                        let progress = Some(MediaPosition(Duration::from_secs_f64(position.max(0.0))));
                        controls.set_playback(if !playing {
                            MediaPlayback::Stopped
                        } else if paused {
                            MediaPlayback::Paused { progress }
                        } else {
                            MediaPlayback::Playing { progress }
                        })
                    }
                    Update::Volume(volume) => set_volume(&mut controls, volume),
                };
                if let Err(error) = result {
                    eprintln!("Controles multimedia: {error:?}");
                }
            }
        })
        .ok()?;
    ready_rx.recv().ok()?.then_some(Media { tx })
}

#[cfg(target_os = "linux")]
fn set_volume(controls: &mut MediaControls, volume: f64) -> Result<(), souvlaki::Error> {
    controls.set_volume(volume)
}

#[cfg(not(target_os = "linux"))]
fn set_volume(_: &mut MediaControls, _: f64) -> Result<(), souvlaki::Error> {
    Ok(())
}
