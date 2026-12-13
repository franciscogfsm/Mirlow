/**
 * Development only: renders the interface in an ordinary browser, with the
 * backend replaced by canned answers, so each state can be looked at (and
 * screenshotted) without a phone or even the engine. It is not part of the
 * production build, which only includes index.html.
 *
 *   npm run dev -w @mirlow/desktop
 *   http://127.0.0.1:5183/preview.html?phase=ready&theme=dark&lang=pt&sheet=settings
 *
 * phase: starting | ready | connecting | mirroring | paused | audio | recovering | error
 * (With `mirroring` the stage stays empty: the picture is a native window
 * that only exists inside the real app.)
 * &version=1.14.0 makes the app that version, to see its what's-new note.
 * With `paused`: &locked=1 for a locked phone, &sound=1 for sound still playing,
 * &orientation=landscape for a sideways picture.
 */
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { requestSetup } from "./lib/androidSetup";
import type {
  AndroidLink,
  AndroidStatus,
  Diagnostics,
  Phase,
  RemoteState,
  RemoteStatus,
  Settings,
  Status,
  Support,
} from "./lib/api";
import "./styles.css";

const params = new URLSearchParams(location.search);
const phase = (params.get("phase") ?? "ready") as Phase;

let settings: Settings = {
  name: params.get("name") ?? "LIVING-ROOM-PC",
  sound: true,
  compatibility: false,
  theme: (params.get("theme") ?? "system") as Settings["theme"],
  language: (params.get("lang") ?? "system") as Settings["language"],
  control: params.has("remote"),
  pointerSpeed: 5,
  androidWifi: params.has("phones"),
  startWithWindows: false,
  startInTray: false,
  recordMicrophone: params.has("mic"),
  microphone: "",
  microphoneVolume: 100,
};

// preview.html?phones=Pixel 9,Galaxy S24 shows Android over Wi-Fi on, with those phones ready;
// &usb=Galaxy A55 adds one plugged in by cable, and &allow=1 one waiting for "Allow USB debugging";
// &pairing=waiting (or searching, pairing, paired, refused, notFound) shows the setup.
const qrSize = 29;
const androidLink: AndroidLink = {
  enabled: params.has("phones"),
  available: true,
  phones: [
    ...(params.get("phones") ?? "")
      .split(",")
      .filter(Boolean)
      .map((name, index) => ({ serial: `adb-${index}._adb-tls-connect._tcp`, name, usb: false, authorized: true })),
    ...(params.get("usb") ? [{ serial: "R58N123ABC", name: params.get("usb")!, usb: true, authorized: true }] : []),
    ...(params.get("allow") ? [{ serial: "R58N999XYZ", name: "Android", usb: true, authorized: false }] : []),
  ],
  pairing:
    params.get("pairing") === "waiting" || !params.get("pairing")
      ? {
          state: "waiting",
          qr: {
            size: qrSize,
            modules: Array.from({ length: qrSize * qrSize }, (_, i) =>
              (i * 7919) % 5 < 2 || (i % qrSize < 7 && Math.floor(i / qrSize) < 7) ? "1" : "0",
            ).join(""),
          },
        }
      : ({ state: params.get("pairing") } as AndroidLink["pairing"]),
  mirroring: null,
};

// preview.html?remote=waiting (or connected, bluetoothOff, unsupported…) shows mouse and keyboard on;
// &support=unsupported (or noBluetooth, bluetoothOff, checking) what this PC can do.
const remote: RemoteStatus = {
  state: (params.get("remote") ?? "off") as RemoteState,
  support: (params.get("support") ?? "supported") as Support,
  host: params.get("remote") === "connected" ? "Ana's iPhone" : null,
  pcName: settings.name,
};

const picture = params.get("orientation") === "landscape" ? { width: 2532, height: 1170 } : { width: 1170, height: 2532 };

const status: Status = {
  phase,
  name: settings.name,
  client:
    phase === "connecting" || phase === "audio" || phase === "mirroring" || phase === "paused"
      ? { name: "Ana's iPhone", model: "iPhone16,1", pin: params.get("pin") }
      : null,
  video: phase === "mirroring" || phase === "paused" ? picture : null,
  error: phase === "error" ? "crashed" : null,
  softwareDecoding: false,
  sound: params.get("sound") === "1" || phase === "audio",
  locked: params.get("locked") === "1",
};

const diagnostics: Diagnostics = {
  firewallAllowed: params.get("firewall") === "ok",
  // preview.html?wifi=off shows a PC with its Wi-Fi switched off, and so no network.
  network:
    params.get("wifi") === "off"
      ? null
      : { name: "Home Wi-Fi", category: params.get("network") === "public" ? "public" : "private" },
  wifiOff: params.get("wifi") === "off",
  android: (params.get("android") as AndroidStatus | null) ?? "listening",
};

mockWindows("main");
mockIPC((command, payload) => {
  switch (command) {
    case "get_status":
      return status;
    case "get_settings":
      return settings;
    case "update_settings":
      settings = (payload as { settings: Settings }).settings;
      return settings;
    case "get_diagnostics":
      return diagnostics;
    case "get_android_link":
      return androidLink;
    case "get_remote_status":
      return { ...remote, state: settings.control ? (remote.state === "off" ? "waiting" : remote.state) : "off" };
    case "get_engine_log":
      return "UxPlay 1.74: An Open-Source AirPlay mirroring and audio-streaming server.\n[mirlow] the engine exited unexpectedly";
    case "check_update":
      return params.get("update") ? { version: params.get("update") } : null;
    case "install_update":
      return new Promise((_, reject) => setTimeout(() => reject("offline"), 2000));
    case "fix_all":
      return new Promise((resolve) =>
        setTimeout(() => {
          diagnostics.firewallAllowed = true;
          diagnostics.wifiOff = false;
          diagnostics.network = { name: "Home Wi-Fi", category: "private" };
          if (diagnostics.android === "needsFeature" || diagnostics.android === "wifiOff") {
            diagnostics.android = "listening";
          }
          resolve(diagnostics);
        }, 1500),
      );
    // &recording=1 shows a recording in progress; &mini=1 is not mocked (it is the window's size).
    case "capture_recording":
      return params.has("recording");
    case "list_microphones":
      return [
        { id: "a", name: "Microphone (USB Headset)" },
        { id: "b", name: "Microphone Array (Realtek Audio)" },
      ];
    case "capture_screenshot":
      return "C:\\Users\\Ana\\Pictures\\Mirlow\\Mirlow 2026-11-09 16.40.12.png";
    case "plugin:app|version":
      return params.get("version") ?? "0.1.0";
    case "plugin:window|is_fullscreen":
    case "plugin:window|is_maximized":
      return false;
    default:
      return null;
  }
});

// &setup=1 opens the settings onto pairing a phone (with &sheet=settings).
if (params.has("setup")) requestSetup();
// &seen=1 skips the one-time notes (thank-you, what's new), as on a PC that has seen them.
if (params.has("seen")) {
  localStorage.setItem("mirlow.welcomeSeen", "1");
  localStorage.setItem("mirlow.lastVersion", "0.1.0");
  localStorage.setItem("mirlow.thanks2000Seen", "1");
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

// Open a sheet straight away when asked to, for screenshots.
const sheet = params.get("sheet");
if (sheet) {
  window.setTimeout(() => {
    if (sheet === "settings" || sheet === "support") {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: ",", ctrlKey: true }));
      // The thank-you note opens from its row in the settings.
      if (sheet === "support") {
        window.setTimeout(() => document.querySelector<HTMLButtonElement>("button:has(.lucide-message-circle)")?.click(), 400);
      }
    } else {
      document.querySelector<HTMLButtonElement>("button[data-help]")?.click();
    }
  }, 600);
}
