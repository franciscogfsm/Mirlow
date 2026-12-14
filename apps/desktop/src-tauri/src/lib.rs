mod autostart;
mod awake;
mod capture;
mod diagnostics;
mod engine;
mod iphone_usb;
mod letterbox;
mod miracast;
mod quicktime;
mod remote;
mod scrcpy;
mod settings;
mod tray;
mod updater;
mod video;

use engine::{Engine, Status};
use miracast::Miracast;
use remote::Remote;
use scrcpy::Scrcpy;
use settings::Settings;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, RunEvent, State};

struct AppState {
    settings: Arc<Mutex<Settings>>,
    config_dir: PathBuf,
    engine_dir: PathBuf,
}

#[tauri::command]
fn get_status(engine: State<'_, Engine>) -> Status {
    engine.status()
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

/// Saves new settings. The engine is restarted only if a setting it reads at
/// launch (name, sound, decoding, live picture for mouse and keyboard) changed.
#[tauri::command]
fn update_settings(
    settings: Settings,
    state: State<'_, AppState>,
    engine: State<'_, Engine>,
    miracast: State<'_, Miracast>,
    remote: State<'_, Remote>,
) -> Result<Settings, String> {
    let mut next = settings.normalized();
    autostart::set(next.start_with_windows)?;
    let restart = {
        let mut current = state.settings.lock().unwrap();
        // Android over Wi-Fi is switched by its own commands, which pairing
        // also uses; settings sent from before a pairing must not undo it.
        next.android_wifi = current.android_wifi;
        let restart = current.name != next.name
            || current.sound != next.sound
            || current.compatibility != next.compatibility
            || current.control != next.control;
        remote.enable(next.control);
        *current = next.clone();
        restart
    };
    next.save(&state.config_dir).map_err(|error| error.to_string())?;
    if restart {
        engine.restart();
        miracast.refresh();
    }
    Ok(next)
}

/// Turns the AirPlay picture `quarters` quarter turns clockwise.
#[tauri::command]
fn turn_picture(quarters: u8, engine: State<'_, Engine>) {
    engine.turn(quarters);
}

#[tauri::command]
fn restart_engine(app: AppHandle, engine: State<'_, Engine>) {
    miracast::disconnect(&app);
    scrcpy::stop(&app);
    engine.restart();
}

#[tauri::command]
fn get_android_link(scrcpy: State<'_, Scrcpy>) -> scrcpy::Link {
    scrcpy.link()
}

/// Turns Android over Wi-Fi on or off, and saves that.
fn set_android_wifi(state: &AppState, scrcpy: &Scrcpy, enabled: bool) {
    let saved = {
        let mut settings = state.settings.lock().unwrap();
        if settings.android_wifi == enabled {
            None
        } else {
            settings.android_wifi = enabled;
            Some(settings.clone())
        }
    };
    if let Some(settings) = saved {
        let _ = settings.save(&state.config_dir);
        scrcpy.enable(enabled);
    }
}

#[tauri::command]
fn android_enable(enabled: bool, state: State<'_, AppState>, scrcpy: State<'_, Scrcpy>) {
    set_android_wifi(&state, &scrcpy, enabled);
}

/// Shows a QR code for an Android phone to scan, and pairs with it.
#[tauri::command]
fn android_pair(state: State<'_, AppState>, scrcpy: State<'_, Scrcpy>) {
    set_android_wifi(&state, &scrcpy, true);
    scrcpy.pair();
}

/// Pairs with the Android phone showing `code`.
#[tauri::command]
fn android_pair_code(code: String, state: State<'_, AppState>, scrcpy: State<'_, Scrcpy>) {
    set_android_wifi(&state, &scrcpy, true);
    scrcpy.pair_with_code(code);
}

#[tauri::command]
fn android_cancel_pairing(scrcpy: State<'_, Scrcpy>) {
    scrcpy.cancel_pairing();
}

/// Mirrors the paired Android phone connected as `serial`.
#[tauri::command]
fn android_mirror(serial: String, scrcpy: State<'_, Scrcpy>) -> Result<(), String> {
    scrcpy.mirror(&serial)
}

/// Sends files dropped on the window to the Android phone being mirrored.
#[tauri::command]
fn android_send_files(paths: Vec<PathBuf>, scrcpy: State<'_, Scrcpy>) -> Result<(), String> {
    scrcpy.send_files(paths)
}

#[tauri::command]
fn get_remote_status(remote: State<'_, Remote>) -> remote::RemoteStatus {
    remote.status()
}

/// The picture has taken the pointer, or let it go. While it has it, the
/// mouse goes to the phone, its movement multiplied by `scale`.
#[tauri::command]
fn remote_capture(captured: bool, scale: f64, apple: bool, remote: State<'_, Remote>) {
    remote.capture(captured, scale, apple);
}

/// Called when the picture lost the pointer without being asked to (the
/// phone turned, and the engine's new picture took the focus for a moment).
/// True when it may take it back: Esc was not pressed, and the focus is with
/// Mirlow or the engine, not another app. Brings Mirlow forward if need be.
#[tauri::command]
fn resume_capture(app: AppHandle, engine: State<'_, Engine>, remote: State<'_, Remote>) -> bool {
    if remote.escaped_within(std::time::Duration::from_secs(2)) {
        return false;
    }
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
        let mut owner = 0u32;
        // SAFETY: plain queries; the id is written into a local.
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut owner)) };
        let engine_pid = engine.pid();
        if owner == 0 || (owner != std::process::id() && owner != engine_pid) {
            return false;
        }
        if owner == engine_pid {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
        }
        true
    }
    #[cfg(not(windows))]
    {
        let _ = (app, engine);
        false
    }
}

#[tauri::command]
fn get_engine_log(engine: State<'_, Engine>) -> String {
    engine.log()
}

/// The programs that receive a phone, and so must get through the firewall:
/// the engine for AirPlay, and the app itself for Miracast.
fn receivers(app: &AppHandle) -> Vec<PathBuf> {
    let mut programs = vec![engine::program(&app.state::<AppState>().engine_dir)];
    programs.extend(std::env::current_exe().ok());
    // Firewall rules hold plain paths; a "\\?\C:\..." one would never match.
    programs
        .into_iter()
        .map(|path| match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
            Some(plain) if !plain.starts_with("UNC\\") => PathBuf::from(plain),
            _ => path,
        })
        .collect()
}

#[tauri::command]
async fn get_diagnostics(app: AppHandle) -> diagnostics::Diagnostics {
    diagnostics::collect(app.state::<Miracast>().status(), &receivers(&app))
}

/// Puts right everything that stops a phone from finding this PC: switches
/// the Wi-Fi on, then, behind one Windows permission prompt, lets Mirlow
/// through the firewall, makes a public network private and installs
/// Wireless Display for Android. Returns what things look like afterwards.
#[tauri::command]
async fn fix_all(app: AppHandle) -> diagnostics::Diagnostics {
    use miracast::AndroidStatus;
    let programs = receivers(&app);
    let miracast = app.state::<Miracast>();
    let before = diagnostics::collect(miracast.status(), &programs);

    if before.wifi_off || before.android == AndroidStatus::WifiOff {
        diagnostics::turn_on_wifi();
    }
    let fixes = diagnostics::Fixes {
        firewall: if before.firewall_allowed { &[] } else { &programs },
        private_network: before.network.as_ref().is_some_and(|network| network.category == "public"),
        wireless_display: before.android == AndroidStatus::NeedsFeature,
    };
    if fixes.any() && diagnostics::fix(&fixes) && !fixes.firewall.is_empty() {
        app.state::<Engine>().restart();
    }

    miracast.retry();
    // Listening again takes a moment; wait for the answer, within reason.
    for _ in 0..50 {
        if miracast.status() != AndroidStatus::Starting {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    diagnostics::collect(miracast.status(), &programs)
}

/// Where setting up iPhone mirroring over USB stands.
#[tauri::command]
async fn iphone_usb_status() -> iphone_usb::Status {
    iphone_usb::status()
}

/// Opens Apple Devices, which USB mirroring needs, in the Microsoft Store.
#[tauri::command]
fn iphone_usb_get_apple() {
    diagnostics::open_settings(iphone_usb::APPLE_DEVICES_STORE);
}

/// Adds the USB filter driver to the iPhone plugged in, or takes it off,
/// behind one Windows permission prompt. Says how it went: "done",
/// "noIphone", "blocked" (Windows refused the driver, nothing changed) or
/// "declined".
#[tauri::command]
async fn iphone_usb_driver(install: bool) -> &'static str {
    match if install { iphone_usb::setup() } else { iphone_usb::remove() } {
        0 => "done",
        iphone_usb::EXIT_NO_IPHONE => "noIphone",
        iphone_usb::EXIT_BLOCKED => "blocked",
        _ => "declined",
    }
}

#[tauri::command]
fn open_network_settings() {
    diagnostics::open_network_settings();
}

/// Opens a page of Windows Settings the help sheet points to.
#[tauri::command]
fn open_windows_settings(page: &str) {
    const PAGES: [&str; 3] = ["ms-settings:optionalfeatures", "ms-settings:project", "ms-settings:bluetooth"];
    if PAGES.contains(&page) {
        diagnostics::open_settings(page);
    }
}

/// Opens a web page in the default browser. Windows' own explorer is used
/// there because the opener plugin can fail silently on some PCs.
#[tauri::command]
fn open_link(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only https links.".into());
    }
    #[cfg(windows)]
    return std::process::Command::new("explorer").arg(url).spawn().map(|_| ()).map_err(|e| e.to_string());
    #[cfg(not(windows))]
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Saves what the picture shows as a PNG in Pictures\Mirlow, and says where.
#[tauri::command]
async fn capture_screenshot(app: AppHandle) -> Result<String, String> {
    capture::screenshot(&app).map(|path| path.to_string_lossy().into_owned())
}

/// Starts or stops recording the picture into Videos\Mirlow; `capture:recording`
/// reports how it goes.
#[tauri::command]
fn capture_record(recording: bool, app: AppHandle) -> Result<(), String> {
    if recording {
        capture::start(&app)
    } else {
        capture::stop(&app);
        Ok(())
    }
}

#[tauri::command]
async fn list_microphones() -> Result<Vec<capture::Microphone>, String> {
    capture::microphones()
}

#[tauri::command]
fn capture_recording(app: AppHandle) -> bool {
    capture::recording(&app)
}

/// Tells the native video window where the interface wants the picture.
#[tauri::command]
fn layout_video(app: AppHandle, rect: video::Rect, visible: bool, radius: i32) {
    video::layout(&app, rect, radius, visible);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
/// Notes why Mirlow stopped, should anything panic. A release build stops at
/// once when something does, and would otherwise leave no trace of why.
fn note_panics() {
    let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("app.mirlow.desktop")) else {
        return;
    };
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        let line = format!("{seconds} Mirlow {} [{thread}] {info}\n", env!("CARGO_PKG_VERSION"));
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("crash.log")) {
            use std::io::Write;
            let _ = file.write_all(line.as_bytes());
        }
        previous(info);
    }));
}

/// The helper modes the app starts copies of itself in, which do their work
/// and exit without opening a window. Returns the exit code, or `None` for a
/// normal start.
pub fn helper(args: &[String]) -> Option<i32> {
    match args.first()?.as_str() {
        "--usb-iphone" => Some(iphone_usb::main(&args[1..])),
        "--usb-iphone-switch" => Some(iphone_usb::switch_main(args.get(1).map_or("", String::as_str))),
        "--usb-iphone-setup" => Some(iphone_usb::setup()),
        "--usb-iphone-remove" => Some(iphone_usb::remove()),
        _ => None,
    }
}

pub fn run() {
    note_panics();
    // The picture is another program's window placed inside Mirlow's, which
    // X11 allows and Wayland does not; under Wayland, XWayland stands in.
    #[cfg(target_os = "linux")]
    std::env::set_var("GDK_BACKEND", "x11");
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Opening Mirlow again (from the desktop icon, say) brings back the
            // one that is already running.
            tray::reveal_window(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(video::Video::default())
        .manage(capture::Recorder::default())
        // Closing the window keeps Mirlow running in the notification area, so
        // the PC stays discoverable. Quitting is done from the tray menu.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            get_settings,
            update_settings,
            restart_engine,
            turn_picture,
            get_android_link,
            android_enable,
            android_pair,
            android_pair_code,
            android_cancel_pairing,
            android_mirror,
            android_send_files,
            get_engine_log,
            get_remote_status,
            remote_capture,
            resume_capture,
            get_diagnostics,
            fix_all,
            iphone_usb_status,
            iphone_usb_get_apple,
            iphone_usb_driver,
            open_network_settings,
            open_windows_settings,
            open_link,
            layout_video,
            capture_screenshot,
            capture_record,
            capture_recording,
            list_microphones,
            tray::set_tray_text,
            tray::reveal,
            updater::check_update,
            updater::install_update,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let config_dir = app.path().app_config_dir()?;
            let data_dir = app.path().app_local_data_dir()?;
            let resource_dir = app.path().resource_dir().ok();
            let engine_dir = engine::locate(resource_dir.as_deref());

            let settings = Arc::new(Mutex::new(Settings::load(&config_dir)));
            let hidden_start = autostart::launched() || settings.lock().unwrap().start_in_tray;
            // Refreshed each launch, so the entry follows the app if it moves.
            if settings.lock().unwrap().start_with_windows {
                let _ = autostart::set(true);
            }
            app.manage(AppState {
                settings: settings.clone(),
                config_dir,
                engine_dir: engine_dir.clone(),
            });
            let engine = Engine::start(handle.clone(), engine_dir, data_dir, settings.clone());
            let control = settings.lock().unwrap().control;
            app.manage(Remote::start(handle.clone(), engine.clone(), control));
            awake::start(engine.clone());
            let scrcpy_dir = scrcpy::locate(resource_dir.as_deref());
            app.manage(Scrcpy::start(handle.clone(), engine.clone(), settings.clone(), scrcpy_dir));
            app.manage(Miracast::start(handle, settings, engine.clone()));
            app.manage(engine);
            tray::create(app.handle())?;
            capture::watch_dark(app.handle().clone());
            // The interface shows the window when it is ready. Should it
            // never be, the window still appears rather than staying hidden.
            let handle = app.handle().clone();
            // Opened at sign-in or set to start in the tray, Mirlow stays
            // there until a phone connects.
            tray::START_HIDDEN.store(hidden_start, std::sync::atomic::Ordering::Relaxed);
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(5));
                if hidden_start {
                    return;
                }
                let hidden = handle
                    .get_webview_window("main")
                    .is_some_and(|window| !window.is_visible().unwrap_or(true));
                if hidden {
                    tray::reveal_window(&handle);
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building the Mirlow application");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            app.state::<Remote>().shutdown();
            app.state::<Scrcpy>().shutdown();
            app.state::<Miracast>().shutdown();
            app.state::<Engine>().shutdown();
        }
    });
}
