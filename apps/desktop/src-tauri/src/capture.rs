//! Screenshots and recordings of the mirrored picture.
//!
//! Whatever the phone, the picture is a window inside Mirlow's (see
//! [`crate::video`]), drawn by the AirPlay engine, Miracast or scrcpy. Rather
//! than reach into each of those, Mirlow's window is copied as Windows draws
//! it, and the picture cut out of that: it looks the same whichever drew it,
//! and windows on top of Mirlow are left out. Its sound is the PC's own
//! output, recorded as it plays.
//!
//! Recordings are H.264 video and AAC sound in an MP4, encoded by Windows'
//! own Media Foundation (on the graphics card where there is one), so nothing
//! has to be bundled for it.

mod media;

pub use media::{Area, Picture};
use media::{fitted, name_in, platform, record, run_with_com};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use tauri::{AppHandle, Emitter, Manager};

/// Sent when a recording has been saved, or could not be.
pub const EVENT: &str = "capture:recording";

/// What became of a recording.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum Recording {
    Started,
    Saved { path: String },
    Failed,
}

/// The recording in progress, if there is one.
#[derive(Default)]
pub struct Recorder {
    stop: Mutex<Option<Arc<AtomicBool>>>,
}

/// Saves what the picture shows now as a PNG in Pictures\Mirlow.
pub fn screenshot(app: &AppHandle) -> Result<PathBuf, String> {
    let (window, area) = crate::video::picture_on_screen(app).ok_or("Nothing is being mirrored.")?;
    let dir = app.path().picture_dir().map_err(|error| error.to_string())?.join("Mirlow");
    let path = name_in(&dir, "png")?;
    let (width, height) = (area.2, area.3);
    run_with_com(move || {
        let pixels = media::opaque(platform::Grabber::new(width, height)?.grab(window, area)?);
        platform::save_png(&path, width as u32, height as u32, &pixels)?;
        Ok(path)
    })
}

/// Starts recording the picture and the PC's sound into Videos\Mirlow, until
/// [`stop`] or the picture goes away.
pub fn start(app: &AppHandle) -> Result<(), String> {
    let recorder = app.state::<Recorder>();
    let mut current = recorder.stop.lock().unwrap();
    if current.is_some() {
        return Ok(());
    }
    let (_, area) = crate::video::picture_on_screen(app).ok_or("Nothing is being mirrored.")?;
    let dir = app.path().video_dir().map_err(|error| error.to_string())?.join("Mirlow");
    let path = name_in(&dir, "mp4")?;
    let stop = Arc::new(AtomicBool::new(false));
    *current = Some(stop.clone());
    drop(current);

    let (width, height) = fitted(area.2, area.3);
    let microphone = {
        let state = app.state::<crate::AppState>();
        let settings = state.settings.lock().unwrap();
        settings.record_microphone.then(|| (settings.microphone.clone(), settings.microphone_volume))
    };
    let app = app.clone();
    let _ = app.emit(EVENT, Recording::Started);
    thread::spawn(move || {
        let source = {
            let app = app.clone();
            move || crate::video::picture_state(&app)
        };
        let result = {
            let _com = platform::Com::new();
            let microphone = microphone.as_ref().map(|(device, volume)| (device.as_str(), *volume));
            record(&path, width, height, source, &stop, microphone)
        };
        app.state::<Recorder>().stop.lock().unwrap().take();
        let _ = app.emit(
            EVENT,
            match result {
                Ok(()) => Recording::Saved { path: path.to_string_lossy().into_owned() },
                Err(error) => {
                    let _ = std::fs::remove_file(&path);
                    app.state::<crate::engine::Engine>().note(format!("recording failed: {error}"));
                    Recording::Failed
                }
            },
        );
    });
    Ok(())
}

/// The microphones a recording can mix in, as Windows' id and its name.
#[derive(Debug, Clone, Serialize)]
pub struct Microphone {
    id: String,
    name: String,
}

pub fn microphones() -> Result<Vec<Microphone>, String> {
    run_with_com(|| {
        Ok(platform::microphones()?.into_iter().map(|(id, name)| Microphone { id, name }).collect())
    })
}

/// Ends the recording; [`EVENT`] tells when it is saved.
pub fn stop(app: &AppHandle) {
    if let Some(stop) = app.state::<Recorder>().stop.lock().unwrap().as_ref() {
        stop.store(true, Ordering::SeqCst);
    }
}

pub fn recording(app: &AppHandle) -> bool {
    app.state::<Recorder>().stop.lock().unwrap().is_some()
}

/// Sent with `true` when the picture has been all black for a while (a
/// streaming app hiding its video from screen sharing), `false` once it is not.
pub const DARK_EVENT: &str = "capture:dark";

/// Looks at a tiny copy of the picture every couple of seconds, for as long
/// as Mirlow runs, and says through [`DARK_EVENT`] when it stays black.
pub fn watch_dark(app: AppHandle) {
    const EVERY: std::time::Duration = std::time::Duration::from_secs(2);
    const CHECKS: u32 = 3; // about six seconds, so a fade to black in a film does not count
    thread::spawn(move || {
        let Ok(mut grabber) = platform::Grabber::new(32, 32) else { return };
        let (mut black_for, mut told) = (0, false);
        loop {
            thread::sleep(EVERY);
            let dark = match crate::video::picture_state(&app) {
                Picture::Shown { window, area } => match grabber.grab(window, area) {
                    Ok(pixels) => is_black(pixels),
                    Err(_) => continue,
                },
                // Paused or behind a sheet: nothing to look at, keep what was said.
                Picture::Hidden => continue,
                Picture::Gone => false,
            };
            black_for = if dark { black_for + 1 } else { 0 };
            let now = black_for >= CHECKS;
            if now != told {
                told = now;
                let _ = app.emit(DARK_EVENT, now);
            }
        }
    });
}

/// Whether BGRA pixels are all black, allowing for the faint noise of video.
fn is_black(pixels: &[u8]) -> bool {
    pixels.chunks_exact(4).all(|p| p[0] <= 16 && p[1] <= 16 && p[2] <= 16)
}

#[cfg(test)]
mod tests {
    use super::is_black;

    #[test]
    fn black_allows_noise_but_not_a_picture() {
        assert!(is_black(&[0, 0, 0, 0, 12, 9, 16, 255]));
        assert!(!is_black(&[0, 0, 0, 0, 200, 200, 200, 255]));
        assert!(!is_black(&[0, 0, 0, 0, 0, 0, 40, 0])); // one dim red pixel is still a picture
    }
}

