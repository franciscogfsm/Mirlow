<div align="center">

<img src="apps/web/public/icon.png" width="96" alt="Mirlow logo">

# Mirlow

**Mirror your iPhone or Android phone to Windows in 28 ms. For free.**

Open Mirlow, tap Screen Mirroring on your iPhone or Smart View on your Android, and your screen is on your PC.<br>
No app on the phone, no account, no cable.

[![Downloads](https://img.shields.io/github/downloads/franciscogfsm/Mirlow/total?style=flat&label=downloads&color=2EA043)](https://github.com/franciscogfsm/Mirlow/releases)
[![Latest release](https://img.shields.io/github/v/release/franciscogfsm/Mirlow?style=flat&label=release&color=0969DA)](https://github.com/franciscogfsm/Mirlow/releases/latest)
[![Stars](https://img.shields.io/github/stars/franciscogfsm/Mirlow?style=flat&color=E3B341)](https://github.com/franciscogfsm/Mirlow/stargazers)
[![Licence](https://img.shields.io/badge/licence-GPL--3.0-A42E2B?style=flat)](LICENSE)
[![Platform](https://img.shields.io/badge/Windows-10%20%C2%B7%2011-0078D4?style=flat&logo=windows&logoColor=white)](#install)

### [Download for Windows](https://github.com/franciscogfsm/Mirlow/releases/latest/download/Mirlow-Setup-x64.exe)

<sub>Windows 10 and 11, 64-bit · No account · No signup</sub>

<br>

<img src="apps/web/public/og.png" width="820" alt="Mirror your phone to Windows. For free.">

<br>
<br>

# 28 ms

**from your iPhone's screen to your PC's.**<br>
89% less delay than UxPlay as it comes, with the sound landing within 10 ms of the picture.<br>
UxPlay tuned by hand gets the same speed, but its sound plays 76 ms before the picture.

<br>

| **28 ms** | **9× faster** | **9 ms** |
| :---: | :---: | :---: |
| phone to PC | than UxPlay's default | between sound and picture |

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/speed-dark.svg">
  <img src="docs/speed-light.svg" width="820" alt="Delay from iPhone screen to PC screen: UxPlay with default settings 254 ms, Mirlow 1.13 227 ms, Mirlow 1.14 28 ms.">
</picture>

<sub>Measured on an iPhone 16 Pro Max and a Windows 11 PC on the same Wi‑Fi. [How we measured](#how-we-measured)</sub>

</div>

## Mirlow at a glance

| | |
| --- | --- |
| **Delay, phone to PC** | 28 ms. Fast enough to type and play on. |
| **Sound against picture** | Within 10 ms. Lips and voices stay together. |
| **Phones** | iPhone, iPad, Mac and Android, in one app. |
| **Android** | Over Wi‑Fi, a USB cable, or Smart View. |
| **iPhone over USB** | A steadier picture than Wi‑Fi, after a one-time setup. |
| **Control** | Your PC's mouse and keyboard on your phone, over Bluetooth. |
| **Capture** | Screenshots and recordings, with your microphone if you want. |
| **Getting started** | Install, open, tap. Nothing to install on the phone. |
| **Download** | 21 MB, engine included. |
| **Price** | Free. No account, no trial, no watermark. |

## How it works

| 1. Open Mirlow | 2. Tap Screen Mirroring | 3. See it on your PC |
| --- | --- | --- |
| Your PC becomes discoverable the moment the app opens. There is nothing to set up. | On an iPhone or iPad it is in Control Centre. On Android it is called Smart View, Cast or Wireless display. Choose your PC from the list. | Your screen appears with its sound, and follows along as you rotate your phone. |

## What you get

- **Almost no delay.** What you do on your phone is on your PC 28 ms later, fast enough to type and play on.
- **Wireless mirroring.** Uses the screen mirroring built into your iPhone, iPad, Mac or Android phone. No app needed, and a USB cable works too.
- **Sound in step.** Hear your phone's audio through your PC speakers, within 10 ms of the picture.
- **Control it from your PC.** Use your mouse and keyboard on your phone, over Bluetooth.
- **Screenshots and recordings.** One key saves a picture or a video, with your voice if you want.
- **Full screen or mini window.** One key takes your phone edge to edge, another shrinks it to a small window that stays on top.
- **Starts with Windows.** Mirlow can wait in the tray so your phone always finds your PC.
- **Private by design.** Everything stays on your own network. No servers, no account, no tracking.
- **Free, for real.** No trial, no watermark, no subscription. The code is here for anyone to read.

## How it got 9× faster

Mirlow receives AirPlay with [UxPlay](https://github.com/FDH2/UxPlay), and the speed comes from changing where it waits.

**The picture stopped waiting for the sound.** By default, UxPlay holds every frame back so it can be shown together with its sound. That keeps lips and voices together, and it is most of the delay you feel. Mirlow shows each frame the moment the graphics card has decoded it.

**The sound waits instead.** We logged every packet an iPhone sends and found that the sound arrives about 180 ms ahead of the picture it belongs to, steadily, minute after minute. So Mirlow keeps that sound and plays each piece when the frame with the same timestamp reaches the screen. The picture never waits, and the sound has a head start that soaks up Wi‑Fi hiccups. The result is sound 9 ms behind the picture, closer than the 61 ms we measured with UxPlay's own synchronisation on the same setup. The change is a small patch to the engine: [`engine/patches/0005-live-picture-timed-sound.patch`](engine/patches/0005-live-picture-timed-sound.patch).

**H.265 on every screen.** An iPhone only sends H.265 video when the receiver asks for a picture taller than 1080 lines, and below that it sends H.264, which reached the PC about 100 ms later in our tests. On a Full HD screen Mirlow asks for 1088 lines, which is enough to get H.265.

And the basics:

- **60 frames per second.** UxPlay asks for 30 unless told otherwise.
- **Decoded by your graphics card**, with Direct3D 11. On a PC where that fails, Mirlow switches by itself to a mode that works.
- **Sharp in full screen.** Mirlow asks for a picture as tall as your screen.
- **Android with almost no delay.** Over Wi‑Fi or a USB cable, Android phones go through [scrcpy](https://github.com/Genymobile/scrcpy).
- **Small.** The app is built with Rust and Tauri rather than a bundled browser, so the installer is about 21 MB, engine included.

## How we measured

We measured the whole trip, from the iPhone's screen to the PC's screen, with no camera involved:

1. The PC serves a web page that shows its own clock as a column of black and white bars, synchronised over the network to within a few milliseconds.
2. The iPhone opens the page in Safari and mirrors it to the PC.
3. A script reads the bars back off the PC's screen many times a second and compares the time they show with the real time. The difference is the delay. Each setup got 300 readings.

For lip sync, the iPhone plays a video that flashes white and beeps once a second, and the script records the PC's screen and the engine's sound together to time each flash against its beep.

| Setup | Phone to PC, median | 80% of frames within | Sound vs picture |
| --- | ---: | ---: | ---: |
| UxPlay, default settings | 254 ms | | same method as 1.13 |
| UxPlay tuned: `-vsync no -fps 60` | 137 ms | 124 to 151 ms | not measured |
| UxPlay tuned, plus H.265 at screen size | 30 ms | 23 to 36 ms | sound 76 ms early |
| Mirlow 1.13 | 227 ms | 218 to 236 ms | sound 61 ms late |
| **Mirlow 1.14** | **28 ms** | **20 to 36 ms** | **sound 9 ms late** |

The tuned rows are the fastest settings we could find for UxPlay on its own. They show the picture as it arrives, as Mirlow does, but play the sound as it arrives too, and an iPhone sends the sound well ahead of its picture. Mirlow is the only setup here that is both fast and in sync.

Every setup ran the same engine binary with different settings, so the settings are the only difference. iPhone 16 Pro Max (iOS AirPlay 960), Windows 11 PC with a 3440×1440 screen, both on the same Wi‑Fi, all tested on the same day. Your numbers will depend on your phone and your Wi‑Fi, but the gap between the setups should hold.

**Try it yourself.** The script is in [`scripts/latency-lab`](scripts/latency-lab/lab.py). Run `python scripts/latency-lab/lab.py` on a Windows PC with Mirlow installed and follow what it prints. It measures picture delay (median, P95 and P99) and lip sync for each setup and saves every reading to `scripts/latency-lab/out/results.json`. The screen is read in software, so the monitor's own delay (the same for every setup) is not included.

## Install

1. [Download the installer](https://github.com/franciscogfsm/Mirlow/releases/latest/download/Mirlow-Setup-x64.exe) and run it.
2. Open Mirlow.
3. On your iPhone, open Control Centre, tap **Screen Mirroring** and choose your PC.
   On Android, open **Smart View**, **Cast** or **Wireless display** and choose your PC.

An iPhone, iPad or Mac needs to be on the same Wi-Fi or wired network as the PC.
An Android phone connects to the PC directly over Miracast, so the PC needs a
Wi-Fi adapter that supports it. Google Pixel phones do not have Miracast and
cannot connect. Windows also needs its **Wireless Display** optional feature,
which is not installed by default; if your phone doesn't see the PC, open
"Can't see this PC?" in Mirlow and it will install it for you.

The installer is not code-signed yet, so Windows may say "Windows protected
your PC" the first time. Choose **More info**, then **Run anyway**. You do not
have to take that on trust: every release lists the installer's SHA-256 in
`SHA256SUMS.txt`, and you can compare it with your download by running
`Get-FileHash .\Mirlow-Setup-x64.exe` in PowerShell.

## Questions

<details>
<summary><b>Do I need to install anything on my iPhone?</b></summary>

No. Mirlow works with the Screen Mirroring button that is already in Control Centre.
</details>

<details>
<summary><b>My PC doesn't appear on my iPhone. What now?</b></summary>

Check that both devices are on the same network, then use the "Can't see this
PC?" link inside Mirlow. It can allow the app through the Windows firewall for
you, which is the usual cause.
</details>

<details>
<summary><b>Can it play films from streaming apps?</b></summary>

Mirlow mirrors your screen. Apps that protect their video, such as most film
and TV services, show a black picture when mirrored. That is decided by those
apps, not by Mirlow.
</details>

<details>
<summary><b>Does my screen go through the internet?</b></summary>

No. Your phone sends its screen straight to your PC, over your local network
or a direct Wi-Fi link.
Mirlow has no servers and collects nothing.
</details>

<details>
<summary><b>Is Mirlow made by Apple or Google?</b></summary>

No. Mirlow is an independent open-source project built on
[UxPlay](https://github.com/FDH2/UxPlay). It is not affiliated with, endorsed
by, or certified by Apple Inc. or Google LLC.
</details>

## Support the project

If Mirlow is useful to you, [star the repository](https://github.com/franciscogfsm/Mirlow/stargazers)
so other people can find it.

- Stuck? [Ask a question](https://github.com/franciscogfsm/Mirlow/discussions/categories/q-a).
- Want something new? [Suggest a feature](https://github.com/franciscogfsm/Mirlow/discussions/categories/ideas) and upvote the ones you like. The most-voted are built first.
- Something broken? [Report a problem](https://github.com/franciscogfsm/Mirlow/issues/new/choose).

---

## How it is built

| Part | Where | What it is |
| --- | --- | --- |
| Desktop app | [`apps/desktop`](apps/desktop) | Tauri 2 (Rust) and React. The window, the notification-area icon, settings and diagnostics. |
| Engine integration | [`apps/desktop/src-tauri/src`](apps/desktop/src-tauri/src) | Runs and supervises the AirPlay engine, receives Android phones through the Miracast receiver built into Windows, and places the picture inside the app. |
| AirPlay engine | [`engine`](engine) | [UxPlay](https://github.com/FDH2/UxPlay) at a pinned commit, plus a few small [patches](engine/patches), including the live timing above. Mirlow does not reimplement the protocol. |
| Website | [`apps/web`](apps/web) | Next.js, exported as static files. English and European Portuguese. |
| Design system | [`packages/ui`](packages/ui) | Colour tokens, the logo, and the glass material used by both the app and the site. |
| Translations | [`packages/i18n`](packages/i18n) | One set of strings for the app and the site. |
| Build scripts | [`scripts`](scripts) | Build the engine, assemble its runtime, build the installer. |

Three decisions shape the rest:

- **Nothing to install besides Mirlow.** The installer carries the engine and
  every library it needs (GStreamer, FFmpeg and their dependencies). UxPlay is
  built with its internal mDNS responder, so Apple's Bonjour is not required.
- **The picture is drawn natively.** Video is decoded and rendered with
  Direct3D 11 by GStreamer, in a window that belongs to the engine. Mirlow
  adopts that window as a child of its own and lays it out; the web view never
  touches video frames. See [`video.rs`](apps/desktop/src-tauri/src/video.rs).
- **The engine tells Mirlow what is happening.** A patch makes UxPlay print one
  machine-readable line per state change, so the interface reflects real
  connections, real picture sizes and real disconnections. Nothing in the app
  is simulated.

## What has and has not been verified

Verified on Windows 11 (the machine this was built on):

- The engine builds, and runs from its bundled runtime with no MSYS2,
  GStreamer or Bonjour on the PATH.
- It advertises `_airplay._tcp` and `_raop._tcp` over mDNS on the Wi-Fi
  interface (observed with an independent mDNS listener).
- Mirlow starts it, tracks its state, restarts it after a crash, stops it
  cleanly on exit, and the engine never outlives the app.
- A real Direct3D 11 video window from another process is adopted, sized to
  the picture's proportions, follows portrait/landscape changes, and is
  released on disconnect (exercised with the development stand-in engine).
- The website builds, in both languages, with language detection and hreflang.
- The installer builds.

- With a real iPhone 16 Pro Max: discovery, mirroring, sound, and the delay
  and lip sync in [How we measured](#how-we-measured).

Before publishing a release, run [`docs/VALIDATION.md`](docs/VALIDATION.md).

## Build it yourself

```powershell
git clone --recurse-submodules https://github.com/franciscogfsm/mirlow
cd mirlow
npm install
.\scripts\build-engine.ps1 -InstallDeps   # once: builds the AirPlay engine
.\scripts\fetch-scrcpy.ps1                # once: scrcpy, for Android over Wi-Fi
npm run dev:desktop                       # the app
npm run dev:web                           # the website, at http://localhost:5184
```

Prerequisites and everything else are in
[`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md). Building the installer and
publishing a release are in [`docs/RELEASING.md`](docs/RELEASING.md).

## Licence

Mirlow is free software under the [GNU General Public License v3.0 or
later](LICENSE), the licence of the UxPlay engine it is built on. The software
shipped with it, and how to get all the source, are listed in
[`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md).

The licence covers the code. It does not cover the name "Mirlow" or the
Mirlow logo: a modified version has to be distributed under a different name
and its own branding, and must not suggest that it is the original.
