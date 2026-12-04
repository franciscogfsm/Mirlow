//! Mirrors an iPhone over its USB cable, with the screen-capture mode
//! QuickTime uses on a Mac (see `quicktime` for the protocol).
//!
//! Windows gives the iPhone to Apple's own driver, so the libusb-win32 filter
//! driver is added on top of it for that one device (`setup`): Apple's driver
//! keeps working, and we can send the iPhone the request that switches on its
//! hidden capture configuration and then read the picture from it.
//!
//! All of it runs in a process of its own (`mirlow --usb-iphone`), never in
//! the app: the switch makes the iPhone leave and return on the bus, and a
//! USB handle that outlives that can take its process down with it. If this
//! process dies, the app and AirPlay over Wi-Fi carry on.
//!
//! It reports what it is doing as `@@usb <event>` lines on stdout.

use crate::quicktime::{Framer, Session};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const APPLE: u16 = 0x05ac;
/// iPhones and iPads (and the last iPods) use product ids 0x12xx.
const IOS_PRODUCTS: std::ops::RangeInclusive<u16> = 0x1200..=0x12ff;
/// The interface subclass of usbmux, present whenever an iOS device is.
const USBMUX_SUBCLASS: u8 = 0xfe;
/// The interface subclass of the capture configuration, once switched on.
const CAPTURE_SUBCLASS: u8 = 0x2a;
/// The screen we describe to the phone: portrait, the size of a recent
/// iPhone's panel. It is a hint; the phone picks the size it sends.
const DISPLAY: (u32, u32) = (1206, 2622);

/// How long the phone takes to leave the bus and come back in its capture
/// configuration. It goes back to normal on its own if nobody claims it
/// within a few seconds, so this polls briskly.
const SWITCH_TIMEOUT: Duration = Duration::from_secs(10);
const SWITCH_POLL: Duration = Duration::from_millis(50);
/// How long the phone must stay on the bus after a switch to count as settled.
const SETTLED: Duration = Duration::from_millis(750);
/// How long the phone may take to make the capture configuration active.
const ACTIVE_TIMEOUT: Duration = Duration::from_secs(5);
/// Past this, a phone that was never seen leaving is taken as switched anyway.
const SWITCH_GRACE: Duration = Duration::from_secs(3);
/// How long the phone may stay silent after the switch before it is nudged,
/// and before giving up on it.
const PING_NUDGE: Duration = Duration::from_secs(1);
const PING_TIMEOUT: Duration = Duration::from_secs(8);
/// How long to wait for the phone to confirm the end of a session.
const STOP_TIMEOUT: Duration = Duration::from_secs(2);

/// Exit codes, for the app to tell the cases apart.
pub const EXIT_NO_DRIVER: i32 = 2;
pub const EXIT_NO_IPHONE: i32 = 3;
pub const EXIT_NO_CAPTURE: i32 = 4;
pub const EXIT_LOST: i32 = 5;
/// Setup only: Windows would not run the filter driver, so it was taken off.
pub const EXIT_BLOCKED: i32 = 6;

fn emit(event: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "@@usb {event}");
    let _ = out.flush();
}

/// Where Mirlow keeps the libusb-win32 files: next to the app once installed,
/// in the source tree during development.
pub fn files_dir() -> PathBuf {
    let bundled = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("usb")));
    match bundled {
        Some(dir) if dir.join("libusb0.dll").is_file() => dir,
        _ => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources").join("usb"),
    }
}

/// `mirlow --usb-iphone [file.h264] [seconds]`: mirror until the app closes
/// our stdin (when `MIRLOW_SUPERVISED` is set) or for `seconds` (20 by
/// default). The picture is written to `file.h264` as raw H.264 and the sound
/// next to it as 48 kHz 16-bit stereo PCM (`file.h264.pcm`).
pub use platform::switch_main;

pub fn main(args: &[String]) -> i32 {
    let output = args.first().map(PathBuf::from);
    let seconds = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(20);
    let stop = Arc::new(AtomicBool::new(false));
    if std::env::var_os("MIRLOW_SUPERVISED").is_some() {
        let stop = stop.clone();
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
            stop.store(true, Ordering::SeqCst);
        });
    } else {
        let stop = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(seconds));
            stop.store(true, Ordering::SeqCst);
        });
    }
    match platform::run(output.as_deref(), &stop) {
        Ok(()) => 0,
        Err((code, message)) => {
            emit(&format!("error {message}"));
            code
        }
    }
}

/// `mirlow --usb-iphone-setup`: adds the filter driver to every iPhone plugged
/// in, behind one Windows permission prompt. Returns the script's exit code:
/// 0 when done, [`EXIT_NO_IPHONE`] when no iPhone is plugged in,
/// [`EXIT_BLOCKED`] when Windows refused the driver, 1 on failure or a
/// declined prompt.
pub fn setup() -> i32 {
    let usb = files_dir().display().to_string().replace('\'', "''");
    let script = format!(
        "$ErrorActionPreference = 'Stop'
$usb = '{usb}'
$phones = @(Get-PnpDevice -PresentOnly | Where-Object {{ $_.InstanceId -match '^USB\\\\VID_05AC&PID_12[0-9A-F]{{2}}\\\\[^\\\\]+$' }})
if ($phones.Count -eq 0) {{ exit {EXIT_NO_IPHONE} }}
$driver = Join-Path $env:SystemRoot 'System32\\drivers\\libusb0.sys'
$ours = Join-Path $usb 'libusb0.sys'
if (-not (Test-Path $driver)) {{
  Copy-Item $ours $driver
}} elseif ((Get-FileHash $driver).Hash -ne (Get-FileHash $ours).Hash) {{
  # Another version is in place. Windows holds the file while the filter
  # runs on an iPhone, so it comes off ours first and goes back on below.
  foreach ($phone in $phones) {{
    & (Join-Path $usb 'install-filter.exe') uninstall \"--device-id=$($phone.InstanceId)\" | Out-Null
    pnputil /restart-device \"$($phone.InstanceId)\" | Out-Null
  }}
  Start-Sleep -Seconds 2
  Copy-Item $ours $driver -Force
}}
foreach ($phone in $phones) {{
  $filters = (Get-PnpDeviceProperty -InstanceId $phone.InstanceId -KeyName 'DEVPKEY_Device_UpperFilters' -ErrorAction SilentlyContinue).Data
  if ($filters -contains 'libusb0') {{ continue }}
  & (Join-Path $usb 'install-filter.exe') install \"--device-id=$($phone.InstanceId)\" | Out-Null
  if ($LASTEXITCODE -ne 0) {{ exit 1 }}
  # The filter joins the device's drivers when it next starts.
  pnputil /restart-device \"$($phone.InstanceId)\" | Out-Null
  # A filter Windows will not load (Memory Integrity can refuse it) stops the
  # whole device, iTunes and photo import included. Then it comes off again.
  $deadline = (Get-Date).AddSeconds(10)
  do {{
    Start-Sleep -Milliseconds 500
    $status = (Get-PnpDevice -InstanceId $phone.InstanceId -ErrorAction SilentlyContinue).Status
  }} while ($status -ne 'OK' -and (Get-Date) -lt $deadline)
  if ($status -ne 'OK') {{
    & (Join-Path $usb 'install-filter.exe') uninstall \"--device-id=$($phone.InstanceId)\" | Out-Null
    pnputil /restart-device \"$($phone.InstanceId)\" | Out-Null
    exit {EXIT_BLOCKED}
  }}
}}
exit 0"
    );
    elevated(&script)
}

/// `mirlow --usb-iphone-remove`: takes the filter driver off every iPhone this
/// PC has seen, plugged in or not. Run by the uninstaller.
pub fn remove() -> i32 {
    let usb = files_dir().display().to_string().replace('\'', "''");
    let script = format!(
        "$usb = '{usb}'
Get-PnpDevice | Where-Object {{ $_.InstanceId -match '^USB\\\\VID_05AC&PID_12[0-9A-F]{{2}}\\\\[^\\\\]+$' }} | Where-Object {{
  (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName 'DEVPKEY_Device_UpperFilters' -ErrorAction SilentlyContinue).Data -contains 'libusb0'
}} | ForEach-Object {{
  & (Join-Path $usb 'install-filter.exe') uninstall \"--device-id=$($_.InstanceId)\" | Out-Null
}}
exit 0"
    );
    elevated(&script)
}

/// Where setting up USB mirroring stands, for Settings.
#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Apple's mobile device support is installed: the Apple Devices app
    /// (which runs it inside the app, with no Windows service) or iTunes
    /// (which installs the Apple Mobile Device Service).
    /// Without it Windows keeps the iPhone in its photo mode, where the
    /// capture mode cannot be switched on.
    pub apple_support: bool,
    /// An iPhone or iPad is plugged in.
    pub iphone: bool,
    /// Every iPhone plugged in has the filter driver.
    pub driver: bool,
    /// Mirlow has the driver files to install (a development tree may not).
    pub files: bool,
}

/// The Microsoft Store page of Apple Devices, Apple's free app.
pub const APPLE_DEVICES_STORE: &str = "ms-windows-store://pdp/?productid=9NP83LWLPZ9K";

/// Asks Windows, in one PowerShell run (starting it is the slow part).
pub fn status() -> Status {
    const SCRIPT: &str = "\
        $apple = @(Get-Service 'Apple Mobile Device Service', 'AppleMobileDeviceService' -ErrorAction SilentlyContinue).Count -gt 0 -or \
            @(Get-AppxPackage -Name 'AppleInc.AppleDevices' -ErrorAction SilentlyContinue).Count -gt 0; \
        $phones = @(Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Where-Object { $_.InstanceId -match '^USB\\\\VID_05AC&PID_12[0-9A-F]{2}\\\\[^\\\\]+$' }); \
        $filtered = @($phones | Where-Object { (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName 'DEVPKEY_Device_UpperFilters' -ErrorAction SilentlyContinue).Data -contains 'libusb0' }); \
        @{ apple = $apple; iphone = $phones.Count -gt 0; driver = $phones.Count -gt 0 -and $filtered.Count -eq $phones.Count } | ConvertTo-Json -Compress";
    let files = files_dir().join("install-filter.exe").is_file();
    let Some(value) = crate::diagnostics::hidden("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .output()
        .ok()
        .and_then(|output| serde_json::from_slice::<serde_json::Value>(&output.stdout).ok())
    else {
        return Status { files, ..Status::default() };
    };
    let flag = |key: &str| value.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
    Status { apple_support: flag("apple"), iphone: flag("iphone"), driver: flag("driver"), files }
}

fn elevated(script: &str) -> i32 {
    let parameters = format!(
        "-NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand {}",
        crate::diagnostics::encode_command(script)
    );
    crate::diagnostics::run_elevated("powershell.exe", &parameters).map_or(1, |code| code as i32)
}

/// The endpoints of the capture interface.
#[derive(Debug, Clone, Copy)]
struct Capture {
    configuration: u8,
    interface: u8,
    alternate: u8,
    bulk_in: u8,
    bulk_out: u8,
}

/// Writes what arrives to files, and tells the app how it is going.
struct Sink {
    video: Option<std::fs::File>,
    audio: Option<std::fs::File>,
    /// A key frame has arrived.
    started: bool,
    frames: u64,
    sound_packets: u64,
    bytes: u64,
    since: Instant,
}

impl Sink {
    fn new(output: Option<&Path>) -> Self {
        let open = |path: PathBuf| std::fs::File::create(path).ok();
        Sink {
            video: output.and_then(|path| open(path.to_path_buf())),
            audio: output.and_then(|path| open(PathBuf::from(format!("{}.pcm", path.display())))),
            started: false,
            frames: 0,
            sound_packets: 0,
            bytes: 0,
            since: Instant::now(),
        }
    }

    fn take(&mut self, out: &crate::quicktime::Output) {
        if let Some(format) = &out.video_format {
            emit(&format!("video {}x{}", format.width, format.height));
        }
        if let Some(format) = &out.audio_format {
            emit(&format!("audio {}Hz {}ch {}bit", format.rate, format.channels, format.bits));
        }
        // A decoder can only start on a key frame.
        if let Some(frame) = out.video.as_ref().filter(|f| self.started || f.key_frame) {
            self.started = true;
            self.frames += 1;
            self.bytes += frame.annexb.len() as u64;
            if self.frames == 1 {
                emit("first-frame");
            }
            if let Some(file) = &mut self.video {
                let _ = file.write_all(&frame.annexb);
            }
        }
        if let Some(pcm) = &out.audio {
            self.sound_packets += 1;
            if let Some(file) = &mut self.audio {
                let _ = file.write_all(pcm);
            }
        }
        if let Some(note) = &out.note {
            emit(&format!("note {note}"));
        }
        if self.since.elapsed() >= Duration::from_secs(2) {
            let seconds = self.since.elapsed().as_secs_f64();
            emit(&format!(
                "stats frames={} fps={:.1} kbps={:.0} sound={}",
                self.frames,
                self.frames as f64 / seconds,
                self.bytes as f64 * 8.0 / 1000.0 / seconds,
                self.sound_packets
            ));
            self.frames = 0;
            self.bytes = 0;
            self.sound_packets = 0;
            self.since = Instant::now();
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use libusb0::{Device, Handle, Libusb0};

    pub fn run(output: Option<&Path>, stop: &AtomicBool) -> Result<(), (i32, String)> {
        let usb = Libusb0::load(&files_dir()).map_err(|e| (EXIT_NO_DRIVER, format!("no-driver {e}")))?;
        emit("searching");
        let Some(phone) = usb.find_phone() else {
            // Without the filter driver an iPhone is invisible here.
            return Err((EXIT_NO_IPHONE, "no-iphone".into()));
        };
        // The capture configuration can stay listed after a session ends, so
        // only the configuration the phone has active says it is on.
        let handle = usb.open(&phone).ok_or((EXIT_NO_CAPTURE, "could not open the iPhone".to_string()))?;
        let active = handle.configuration();
        emit(&format!("active configuration={active:?}"));
        let leftover = capture_of(&phone).is_some_and(|capture| active == Some(capture.configuration));
        // Still valid: nothing has been switched yet.
        handle.close();

        // Left on by an earlier session, which may have died mid-way, the
        // phone answers neither on it nor to being switched off. Cycling its
        // port is as good as unplugging it.
        if leftover {
            switch_in_own_process("cycle")?;
        }
        switch_in_own_process("on")?;

        let phone = usb.find_phone().ok_or((EXIT_LOST, "lost the iPhone after switching".to_string()))?;
        let capture = capture_of(&phone).ok_or((EXIT_NO_CAPTURE, "no capture configuration".to_string()))?;
        emit(&format!(
            "capture configuration={} interface={} in={:#x} out={:#x}",
            capture.configuration, capture.interface, capture.bulk_in, capture.bulk_out
        ));
        let handle = usb.open(&phone).ok_or((EXIT_NO_CAPTURE, "could not open the iPhone".to_string()))?;
        claim(&handle, capture).map_err(|e| (EXIT_NO_CAPTURE, e))?;
        emit("connected");

        let result = stream(&handle, capture, output, stop);

        // Back to normal, so Apple Devices and photo import work again. The
        // interface is let go first, while the handle is still valid; after
        // the request it is stale and is never closed (closing a stale one is
        // what crashes). The process exits soon after.
        handle.release_interface(capture.interface);
        handle.control_out(0x40, 0x52, 0, 0);
        emit("stopped");
        result
    }

    /// Sends the iPhone the request that turns on its capture configuration,
    /// and waits for it to come back on the bus with it.
    /// Runs a switch (`on`, `off` or `cycle`) in a short-lived copy of this
    /// program. The switch leaves the handle it went through stale, and that
    /// process ends holding it, after the phone is back and settled; this one
    /// then opens the phone afresh. iPhoneMirror works the same way.
    fn switch_in_own_process(action: &str) -> Result<(), (i32, String)> {
        let exe = std::env::current_exe().map_err(|e| (EXIT_NO_CAPTURE, e.to_string()))?;
        let status = std::process::Command::new(exe)
            .args(["--usb-iphone-switch", action])
            .stdin(std::process::Stdio::null())
            .status()
            .map_err(|e| (EXIT_NO_CAPTURE, e.to_string()))?;
        match status.code() {
            Some(0) => Ok(()),
            code => Err((code.unwrap_or(EXIT_NO_CAPTURE), format!("switch {action} failed"))),
        }
    }

    /// `mirlow --usb-iphone-switch on|off|cycle`: switches the phone's capture
    /// configuration on or off, or cycles its port, and returns once the
    /// phone has come back and stayed put.
    pub fn switch_main(action: &str) -> i32 {
        let result = (|| {
            let usb = Libusb0::load(&files_dir()).map_err(|e| (EXIT_NO_DRIVER, format!("no-driver {e}")))?;
            let phone = usb.find_phone().ok_or((EXIT_NO_IPHONE, "no-iphone".to_string()))?;
            let handle = usb.open(&phone).ok_or((EXIT_NO_CAPTURE, "could not open the iPhone".to_string()))?;
            let request = match action {
                "on" => handle.control_out(0x40, 0x52, 0, 2),
                "off" => handle.control_out(0x40, 0x52, 0, 0),
                "cycle" => handle.cycle_port(),
                _ => return Err((1, format!("unknown switch {action}"))),
            };
            emit(&format!("switch {action} request={request}"));
            wait_for_return(&usb, action == "on")?;
            wait_until_settled(&usb);
            // The handle is stale now and is never closed: this process ends.
            Ok(())
        })();
        match result {
            Ok(()) => 0,
            Err((code, message)) => {
                emit(&format!("error {message}"));
                code
            }
        }
    }

    /// Waits for the phone to stay on the bus for a moment, as Windows
    /// finishes starting the new configuration's parts.
    fn wait_until_settled(usb: &Libusb0) {
        let started = Instant::now();
        let mut present_since = Instant::now();
        while started.elapsed() < SWITCH_TIMEOUT {
            if usb.find_phone().is_none() {
                present_since = Instant::now();
            } else if present_since.elapsed() >= SETTLED {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        emit(&format!("settled after {} ms", started.elapsed().as_millis()));
    }

    /// Waits for the phone to leave the bus and come back, with the capture
    /// configuration if `capture` is set.
    fn wait_for_return(usb: &Libusb0, on: bool) -> Result<Option<Capture>, (i32, String)> {
        let started = Instant::now();
        // Wait to see it go, or the old listing would be taken for the new one.
        let mut gone = false;
        while started.elapsed() < SWITCH_TIMEOUT {
            std::thread::sleep(SWITCH_POLL);
            match usb.find_phone() {
                None => gone = true,
                Some(phone) if gone || started.elapsed() > SWITCH_GRACE => {
                    let capture = capture_of(&phone);
                    if capture.is_some() || !on {
                        emit(&format!("back after {} ms (seen leaving: {gone})", started.elapsed().as_millis()));
                        for i in phone.interfaces() {
                            emit(&format!(
                                "  configuration={} interface={} alternate={} class={:#x}/{:#x} endpoints={:x?}",
                                i.configuration, i.number, i.alternate, i.class, i.subclass, i.endpoints
                            ));
                        }
                        return Ok(capture);
                    }
                }
                Some(_) => {}
            }
        }
        Err((EXIT_NO_CAPTURE, format!("the iPhone did not come back{}", if on { " in its capture configuration" } else { "" })))
    }

    /// Waits for the phone to make the capture configuration its active one,
    /// then claims its interface. Selecting the configuration ourselves
    /// before the phone has committed to it leaves the pipes dead, so that is
    /// only done when the claim says it is needed.
    fn claim(handle: &Handle, capture: Capture) -> Result<(), String> {
        let started = Instant::now();
        let mut active = handle.configuration();
        while active != Some(capture.configuration) && started.elapsed() < ACTIVE_TIMEOUT {
            std::thread::sleep(Duration::from_millis(100));
            active = handle.configuration();
        }
        emit(&format!("active configuration={active:?} after {} ms", started.elapsed().as_millis()));
        let claimed = handle.claim_interface(capture.interface);
        if claimed < 0 {
            emit(&format!("claim={claimed} {}; selecting configuration {}", handle.error(), capture.configuration));
            let selected = handle.set_configuration(capture.configuration);
            if selected < 0 || handle.claim_interface(capture.interface) < 0 {
                return Err(format!("could not claim interface {} (select={selected}): {}", capture.interface, handle.error()));
            }
        }
        if capture.alternate != 0 {
            handle.set_alternate(capture.alternate);
        }
        // shortcut: experiment switches while USB capture is being brought up
        // on real phones; remove once the working sequence is settled.
        if std::env::var_os("MIRLOW_USB_CLEAR_HALT").is_some() {
            // CLEAR_FEATURE(ENDPOINT_HALT) on both pipes, as quicktime_video_hack does.
            let a = handle.control_out(0x02, 0x01, 0, capture.bulk_in as u16);
            let b = handle.control_out(0x02, 0x01, 0, capture.bulk_out as u16);
            emit(&format!("clear-halt in={a} out={b}"));
        }
        Ok(())
    }

    fn stream(handle: &Handle, capture: Capture, output: Option<&Path>, stop: &AtomicBool) -> Result<(), (i32, String)> {
        let mut session = Session::new(DISPLAY);
        let mut framer = Framer::default();
        let mut sink = Sink::new(output);
        let size = std::env::var("MIRLOW_USB_READ").ok().and_then(|v| v.parse().ok()).unwrap_or(1 << 20);
        let mut buffer = vec![0u8; size];
        let mut stopping: Option<Instant> = None;
        let mut transient_errors = 0;
        let connected = Instant::now();
        let mut heard = false;
        let mut nudged = false;
        let mut timeouts = 0u32;
        let send = |packet: &[u8]| handle.bulk_write(capture.bulk_out, packet, 1000);
        loop {
            if stopping.is_none() && stop.load(Ordering::SeqCst) {
                for packet in session.stop() {
                    send(&packet);
                }
                stopping = Some(Instant::now());
            }
            if stopping.is_some_and(|since| since.elapsed() > STOP_TIMEOUT) {
                return Ok(());
            }
            let count = handle.bulk_read(capture.bulk_in, &mut buffer, 200);
            if count == libusb0::TIMED_OUT {
                timeouts += 1;
                if !heard && !nudged && connected.elapsed() > PING_NUDGE {
                    // A freshly switched iPhone can open its pipes before it
                    // starts talking on them. This vendor request and a PING
                    // of our own get it going, as they do for iPhoneMirror.
                    nudged = true;
                    let kick = handle.control_out(0x40, 0x40, 0x6400, 0x6400);
                    let sent = send(&crate::quicktime::ping());
                    emit(&format!("nudge control={kick} ping-sent={sent} timeouts={timeouts} {}", handle.error()));
                }
                if !heard && connected.elapsed() > PING_TIMEOUT {
                    return Err((EXIT_NO_CAPTURE, "no-ping the iPhone opened its pipes but said nothing; keep it unlocked".into()));
                }
                continue;
            }
            if !heard {
                heard = true;
                emit(&format!("first-bytes {count} after {} ms", connected.elapsed().as_millis()));
            }
            if count < 0 {
                // The pipe can be missing for a moment just after the switch.
                if count == libusb0::NOT_FOUND && transient_errors < 20 {
                    transient_errors += 1;
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                }
                if stopping.is_some() {
                    return Ok(());
                }
                return Err((EXIT_LOST, format!("read failed ({count}): {}", handle.error())));
            }
            framer.push(&buffer[..count as usize]);
            loop {
                let packet = match framer.next_packet() {
                    Ok(Some(packet)) => packet,
                    Ok(None) => break,
                    Err(e) => return Err((EXIT_LOST, e)),
                };
                match session.handle(&packet) {
                    Ok(out) => {
                        for reply in &out.send {
                            if !send(reply) && stopping.is_none() {
                                return Err((EXIT_LOST, "could not answer the iPhone".into()));
                            }
                        }
                        sink.take(&out);
                    }
                    // One packet we cannot read is not the end of the session.
                    Err(e) => emit(&format!("note {e}")),
                }
            }
        }
    }

    /// The capture interface of a device, if its capture configuration is on.
    fn capture_of(device: &Device) -> Option<Capture> {
        device.interfaces().into_iter().find_map(|interface| {
            if interface.class != 0xff || interface.subclass != CAPTURE_SUBCLASS {
                return None;
            }
            let bulk = |inward: bool| {
                interface
                    .endpoints
                    .iter()
                    .copied()
                    .find(|&(address, attributes)| attributes & 3 == 2 && (address & 0x80 != 0) == inward)
                    .map(|(address, _)| address)
            };
            Some(Capture {
                configuration: interface.configuration,
                interface: interface.number,
                alternate: interface.alternate,
                bulk_in: bulk(true)?,
                bulk_out: bulk(false)?,
            })
        })
    }

    /// The libusb-win32 library, loaded at run time so that a PC without it
    /// gets a message instead of a process that cannot start.
    mod libusb0 {
        use super::{APPLE, IOS_PRODUCTS, USBMUX_SUBCLASS};
        use std::ffi::{c_char, c_int, c_void, CStr};
        use std::path::Path;
        use std::ptr::null_mut;
        use windows::core::{HSTRING, PCSTR};
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH};

        /// What a transfer returns when its time ran out.
        pub const TIMED_OUT: i32 = -116;
        /// What a transfer returns when the device or pipe is gone.
        pub const NOT_FOUND: i32 = -5;

        // The structures of lusb0_usb.h, which packs them to single bytes.
        #[repr(C, packed)]
        #[derive(Clone, Copy)]
        struct EndpointDescriptor {
            length: u8,
            descriptor_type: u8,
            address: u8,
            attributes: u8,
            max_packet_size: u16,
            interval: u8,
            refresh: u8,
            synch_address: u8,
            extra: *mut u8,
            extra_length: c_int,
        }

        #[repr(C, packed)]
        #[derive(Clone, Copy)]
        struct InterfaceDescriptor {
            length: u8,
            descriptor_type: u8,
            number: u8,
            alternate: u8,
            endpoint_count: u8,
            class: u8,
            subclass: u8,
            protocol: u8,
            name_index: u8,
            endpoints: *mut EndpointDescriptor,
            extra: *mut u8,
            extra_length: c_int,
        }

        #[repr(C, packed)]
        #[derive(Clone, Copy)]
        struct Interface {
            settings: *mut InterfaceDescriptor,
            setting_count: c_int,
        }

        #[repr(C, packed)]
        #[derive(Clone, Copy)]
        struct ConfigDescriptor {
            length: u8,
            descriptor_type: u8,
            total_length: u16,
            interface_count: u8,
            value: u8,
            name_index: u8,
            attributes: u8,
            max_power: u8,
            interfaces: *mut Interface,
            extra: *mut u8,
            extra_length: c_int,
        }

        #[repr(C, packed)]
        #[derive(Clone, Copy)]
        struct DeviceDescriptor {
            length: u8,
            descriptor_type: u8,
            usb_version: u16,
            class: u8,
            subclass: u8,
            protocol: u8,
            max_packet_size: u8,
            vendor: u16,
            product: u16,
            device_version: u16,
            manufacturer_index: u8,
            product_index: u8,
            serial_index: u8,
            configuration_count: u8,
        }

        #[repr(C, packed)]
        struct RawDevice {
            next: *mut RawDevice,
            prev: *mut RawDevice,
            filename: [c_char; 512],
            bus: *mut RawBus,
            descriptor: DeviceDescriptor,
            config: *mut ConfigDescriptor,
            dev: *mut c_void,
            devnum: u8,
            child_count: u8,
            children: *mut *mut RawDevice,
        }

        #[repr(C, packed)]
        struct RawBus {
            next: *mut RawBus,
            prev: *mut RawBus,
            dirname: [c_char; 512],
            devices: *mut RawDevice,
            location: u32,
            root: *mut RawDevice,
        }

        type Void = unsafe extern "C" fn();
        type Count = unsafe extern "C" fn() -> c_int;
        type Busses = unsafe extern "C" fn() -> *mut RawBus;
        type Open = unsafe extern "C" fn(*mut RawDevice) -> *mut c_void;
        type Control = unsafe extern "C" fn(*mut c_void, c_int, c_int, c_int, c_int, *mut c_char, c_int, c_int) -> c_int;
        type WithInt = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
        type Bulk = unsafe extern "C" fn(*mut c_void, c_int, *mut c_char, c_int, c_int) -> c_int;
        type StrError = unsafe extern "C" fn() -> *const c_char;
        type Reset = unsafe extern "C" fn(*mut c_void, u32) -> c_int;
        type Close = unsafe extern "C" fn(*mut c_void) -> c_int;

        pub struct Libusb0 {
            find_busses: Count,
            find_devices: Count,
            busses: Busses,
            open: Open,
            control: Control,
            set_configuration: WithInt,
            claim_interface: WithInt,
            release_interface: WithInt,
            set_alternate: WithInt,
            bulk_read: Bulk,
            bulk_write: Bulk,
            strerror: StrError,
            reset_ex: Reset,
            close: Close,
        }

        /// A device as libusb0 last saw it: the pointer stays valid until the
        /// next search, which is why each search starts from scratch.
        pub struct Device {
            raw: *mut RawDevice,
        }

        pub struct Handle<'a> {
            usb: &'a Libusb0,
            raw: *mut c_void,
        }

        pub struct InterfaceInfo {
            pub configuration: u8,
            pub number: u8,
            pub alternate: u8,
            pub class: u8,
            pub subclass: u8,
            /// (address, attributes) of each endpoint.
            pub endpoints: Vec<(u8, u8)>,
        }

        impl Libusb0 {
            pub fn load(dir: &Path) -> Result<Self, String> {
                // Altered search path: the library's own folder comes first,
                // not a libusb0.dll some other program put on the PATH.
                let path = dir.join("libusb0.dll");
                let module = unsafe { LoadLibraryExW(&HSTRING::from(path.as_os_str()), None, LOAD_WITH_ALTERED_SEARCH_PATH) }
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                macro_rules! function {
                    ($name:literal) => {{
                        let address = unsafe { GetProcAddress(module, PCSTR(concat!($name, "\0").as_ptr())) }
                            .ok_or_else(|| format!("libusb0.dll has no {}", $name))?;
                        unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(address) }
                    }};
                }
                let init: Void = function!("usb_init");
                unsafe { init() };
                Ok(Libusb0 {
                    find_busses: function!("usb_find_busses"),
                    find_devices: function!("usb_find_devices"),
                    busses: function!("usb_get_busses"),
                    open: function!("usb_open"),
                    control: function!("usb_control_msg"),
                    set_configuration: function!("usb_set_configuration"),
                    claim_interface: function!("usb_claim_interface"),
                    release_interface: function!("usb_release_interface"),
                    set_alternate: function!("usb_set_altinterface"),
                            bulk_read: function!("usb_bulk_read"),
                    bulk_write: function!("usb_bulk_write"),
                    strerror: function!("usb_strerror"),
                    reset_ex: function!("usb_reset_ex"),
                    close: function!("usb_close"),
                })
            }

            /// The first iPhone or iPad libusb0 can see (only those with the
            /// filter driver on them).
            pub fn find_phone(&self) -> Option<Device> {
                unsafe {
                    (self.find_busses)();
                    (self.find_devices)();
                    let mut bus = (self.busses)();
                    while !bus.is_null() {
                        let mut raw = std::ptr::addr_of!((*bus).devices).read_unaligned();
                        while !raw.is_null() {
                            let device = Device { raw };
                            let descriptor = device.descriptor();
                            if descriptor.vendor == APPLE
                                && IOS_PRODUCTS.contains(&{ descriptor.product })
                                && device.interfaces().iter().any(|i| i.class == 0xff && i.subclass == USBMUX_SUBCLASS)
                            {
                                return Some(device);
                            }
                            raw = std::ptr::addr_of!((*raw).next).read_unaligned();
                        }
                        bus = std::ptr::addr_of!((*bus).next).read_unaligned();
                    }
                }
                None
            }

            pub fn open(&self, device: &Device) -> Option<Handle<'_>> {
                let raw = unsafe { (self.open)(device.raw) };
                (!raw.is_null()).then_some(Handle { usb: self, raw })
            }
        }

        impl Device {
            fn descriptor(&self) -> DeviceDescriptor {
                unsafe { std::ptr::addr_of!((*self.raw).descriptor).read_unaligned() }
            }

            /// Every interface setting of every configuration.
            pub fn interfaces(&self) -> Vec<InterfaceInfo> {
                let mut found = Vec::new();
                unsafe {
                    let configs = std::ptr::addr_of!((*self.raw).config).read_unaligned();
                    if configs.is_null() {
                        return found;
                    }
                    for c in 0..self.descriptor().configuration_count as usize {
                        let config = configs.add(c).read_unaligned();
                        if config.interfaces.is_null() {
                            continue;
                        }
                        for i in 0..config.interface_count as usize {
                            let interface = config.interfaces.add(i).read_unaligned();
                            if interface.settings.is_null() {
                                continue;
                            }
                            for s in 0..interface.setting_count.max(0) as usize {
                                let setting = interface.settings.add(s).read_unaligned();
                                let mut endpoints = Vec::new();
                                if !setting.endpoints.is_null() {
                                    for e in 0..setting.endpoint_count as usize {
                                        let endpoint = setting.endpoints.add(e).read_unaligned();
                                        endpoints.push((endpoint.address, endpoint.attributes));
                                    }
                                }
                                found.push(InterfaceInfo {
                                    configuration: config.value,
                                    number: setting.number,
                                    alternate: setting.alternate,
                                    class: setting.class,
                                    subclass: setting.subclass,
                                    endpoints,
                                });
                            }
                        }
                    }
                }
                found
            }
        }

        impl Handle<'_> {
            /// A vendor or standard request with no data. Returns its result.
            pub fn control_out(&self, request_type: u8, request: u8, value: u16, index: u16) -> c_int {
                unsafe {
                    (self.usb.control)(self.raw, request_type as c_int, request as c_int, value as c_int, index as c_int, null_mut(), 0, 1000)
                }
            }

            /// The active configuration, asked of the device itself.
            pub fn configuration(&self) -> Option<u8> {
                let mut value: c_char = 0;
                let read = unsafe { (self.usb.control)(self.raw, 0x80, 0x08, 0, 0, &mut value, 1, 1000) };
                (read == 1).then_some(value as u8)
            }

            pub fn set_configuration(&self, value: u8) -> c_int {
                unsafe { (self.usb.set_configuration)(self.raw, value as c_int) }
            }

            pub fn claim_interface(&self, number: u8) -> c_int {
                unsafe { (self.usb.claim_interface)(self.raw, number as c_int) }
            }

            pub fn release_interface(&self, number: u8) -> c_int {
                unsafe { (self.usb.release_interface)(self.raw, number as c_int) }
            }

            pub fn set_alternate(&self, alternate: u8) -> c_int {
                unsafe { (self.usb.set_alternate)(self.raw, alternate as c_int) }
            }


            /// Closes a handle that is still valid (never one a switch made stale).
            pub fn close(self) {
                unsafe { (self.usb.close)(self.raw) };
            }

            /// Power-cycles the phone's port: as good as unplugging it.
            pub fn cycle_port(&self) -> c_int {
                const CYCLE_PORT: u32 = 1 << 1;
                unsafe { (self.usb.reset_ex)(self.raw, CYCLE_PORT) }
            }

            /// Bytes read, [`TIMED_OUT`], or another negative error.
            pub fn bulk_read(&self, endpoint: u8, buffer: &mut [u8], timeout_ms: i32) -> i32 {
                let size = buffer.len().min(i32::MAX as usize) as c_int;
                unsafe { (self.usb.bulk_read)(self.raw, endpoint as c_int, buffer.as_mut_ptr().cast(), size, timeout_ms) }
            }

            /// Whether all of `bytes` went out.
            pub fn bulk_write(&self, endpoint: u8, bytes: &[u8], timeout_ms: i32) -> bool {
                let mut sent = 0;
                while sent < bytes.len() {
                    let rest = &bytes[sent..];
                    let count = unsafe {
                        (self.usb.bulk_write)(self.raw, endpoint as c_int, rest.as_ptr() as *mut c_char, rest.len() as c_int, timeout_ms)
                    };
                    if count <= 0 {
                        return false;
                    }
                    sent += count as usize;
                }
                true
            }

            pub fn error(&self) -> String {
                let text = unsafe { (self.usb.strerror)() };
                if text.is_null() {
                    return String::new();
                }
                unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub fn switch_main(_action: &str) -> i32 {
        EXIT_NO_DRIVER
    }

    pub fn run(_output: Option<&Path>, _stop: &AtomicBool) -> Result<(), (i32, String)> {
        Err((EXIT_NO_DRIVER, "no-driver USB mirroring of iPhones is only on Windows".into()))
    }
}
