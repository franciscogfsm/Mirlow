# Third-party notices

Mirlow is proprietary software. Copyright (c) 2026 Francisco Martins. All
rights reserved. Its terms are in [`LICENSE`](LICENSE).

Mirlow is distributed together with the third-party software below. Each
component keeps its own licence, and nothing in Mirlow's licence limits the
rights those licences give you.

## AirPlay engine

**Windows.** The AirPlay engine, installed in `engine/`, is Mirlow's own
receiver (`mirlow-engine.exe`), under Mirlow's licence. It is built with the
Rust libraries listed, with their licences, in `engine/THIRD-PARTY-RUNTIME.md`;
their licence texts are installed in `engine/licenses/crates/`. They include
**fdk-aac-rs**, a Rust translation of the Fraunhofer FDK AAC library, under the
FDK AAC licence.

The FairPlay handshake is done by a separate program, `mirlow-fairplay.exe`,
which the engine starts and talks to only through lines of text on a pipe. It
is GPL-3.0-or-later: it is built from `engine/fairplay/main.c` in the Mirlow
repository and the unmodified FairPlay files of **UxPlay**
(<https://github.com/FDH2/UxPlay>), which come from **playfair** and
**shairplay**. Its licence text is installed in `engine/licenses/mirlow-fairplay/`.

**Linux.** The Linux package's engine is **UxPlay** (GPL-3.0), built from the
commit recorded in `engine/UXPLAY_COMMIT` with the patches in `engine/patches/`
applied. Those patches are the complete set of changes and are licensed, like
UxPlay, under GPL-3.0-or-later. UxPlay incorporates earlier work, including
RPiPlay, AirplayServer, shairplay and playfair (GPL-3.0 and LGPL-2.1), llhttp
(MIT), and a minimal mDNS responder; see UxPlay's README and LICENSE. It uses
the system's GStreamer. Next to it, in `engine/lib/`, is the unmodified
**libplist** shared library from Ubuntu 24.04 (LGPL-2.1-or-later,
<https://github.com/libimobiledevice/libplist>), with its licence in
`engine/licenses/libplist/`; it can be replaced with any compatible build.

## Android over Wi-Fi

**scrcpy** — <https://github.com/Genymobile/scrcpy> — Apache-2.0. Mirlow
ships the unmodified Windows release of scrcpy, of the version pinned in
`scripts/fetch-scrcpy.ps1`, installed in `scrcpy/` with its `LICENSE.txt`. It
includes scrcpy's server for the phone (Apache-2.0), **adb** from the Android
SDK Platform-Tools (Apache-2.0), **SDL** (zlib), **FFmpeg** (LGPL-2.1-or-later)
and **libusb** (LGPL-2.1-or-later), as built by the scrcpy project; how they
are built is in scrcpy's repository, under `app/deps/`.

## iPhone over USB

**libusb-win32** — <https://sourceforge.net/projects/libusb-win32/> — LGPL-2.1-or-later
(the driver and library; the installer tool is GPL-2.0-or-later). Mirlow ships
the unmodified 64-bit files of the official release pinned in
`scripts/fetch-libusb.ps1` (`libusb0.sys`, `libusb0.dll`,
`install-filter.exe`), installed in `usb/` with their `LICENSE.txt`. The
Mirlow application loads `libusb0.dll` at run time; you may replace it with a
modified version, as `LICENSE` explains.

The protocol Mirlow speaks to the iPhone over the cable was worked out by
**quicktime_video_hack** (<https://github.com/danielpaulus/quicktime_video_hack>,
MIT, Copyright (c) 2019 danielpaulus). Mirlow's tests replay its recorded
messages, kept with its licence in `apps/desktop/src-tauri/fixtures/quicktime/`.

## Desktop application

The Mirlow window is built with [Tauri](https://tauri.app) (MIT or Apache-2.0),
[React](https://react.dev) (MIT), [Motion](https://motion.dev) (MIT),
[Radix UI](https://www.radix-ui.com) (MIT), [Tailwind CSS](https://tailwindcss.com)
(MIT), [Lucide](https://lucide.dev) icons (ISC), and the Rust crates listed in
`apps/desktop/src-tauri/Cargo.lock`, each under its own licence. Most are
MIT or Apache-2.0. These are under the Mozilla Public License 2.0, used
unmodified, and their source code is available from crates.io at the versions
in `Cargo.lock`: `cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext`
and `selectors` (<https://crates.io>, <https://mozilla.org/MPL/2.0/>).
`webpki-root-certs` is under CDLA-Permissive-2.0.
On Windows it uses the Microsoft Edge WebView2 Runtime, which is a component of
Windows and is governed by Microsoft's terms.

## Getting the source code

The complete corresponding source for the GPL parts of the AirPlay engine (the
FairPlay helper, and for Linux the UxPlay revision and its patches) and the
scripts that build them are published at:

<https://github.com/franciscogfsm/mirlow>

Each release is tagged, so that source for any installer can be checked
out by its version number. The Rust libraries' sources are on crates.io
(<https://crates.io>) at the versions listed in `engine/THIRD-PARTY-RUNTIME.md`.
scrcpy's, with the scripts that build the libraries it ships, are published by
the scrcpy project (<https://github.com/Genymobile/scrcpy>), and
libusb-win32's with each of its releases (<https://sourceforge.net/projects/libusb-win32/files/>). If you cannot obtain any of them
there, open an issue on the Mirlow repository and we will provide the source
for the versions we distributed, for at least three years after that release.

## Trademarks

Mirlow is an independent project. It is not affiliated with, endorsed by, or
certified by Apple Inc. AirPlay, iPhone, iPad and Mac are trademarks of Apple
Inc. Windows is a trademark of the Microsoft group of companies. These names
are used only to describe what Mirlow works with.
