# Mirlow patches to UxPlay

Mirlow builds UxPlay from the commit recorded in `../UXPLAY_COMMIT`, with the
patches in this folder applied in order. They are the complete set of changes
Mirlow makes to UxPlay, and are licensed, like UxPlay itself, under GPL-3.0.

| Patch | What it does |
| --- | --- |
| `0001-mirlow-supervisor-events.patch` | When the environment variable `MIRLOW_SUPERVISED` is set, UxPlay prints one machine-readable line (`@@mirlow <event> …`) for each state change the desktop app cares about, and shuts down cleanly when its standard input closes. That includes the device's screen going to sleep and waking (`video-pause`, `video-resume`, so a locked phone's last frame can be hidden) and whether its sound can be heard (`sound 1`/`sound 0`, from the level meter already in the audio pipeline). Without the variable, behaviour is unchanged. |
| `0002-windows-do-not-link-wsock32.patch` | Stops linking the legacy `wsock32` library on Windows. See below. |
| `0003-windows-fix-udp-recvfrom-address-length.patch` | Passes the right address-length pointer to `recvfrom`. Without it there is no sound on Windows. See below. |
| `0004-linux-supervised-and-window.patch` | Turns on what 0001 adds on Linux too (0001 only set it up on Windows), and when `MIRLOW_WINDOW` holds an X11 window id, draws the picture into that window, which the desktop app has placed inside its own. |
| `0007-mark-reverse-http-replies.patch` | Marks every message on a reverse-HTTP (PTTH) connection as the phone's reply, as the code meant to (it called the getter, not the setter). Without it the reverse connection closes and AirPlay video (`-hls`, YouTube) never starts. |
| `0008-hls-do-not-pause-for-buffering-once-playing.patch` | Honours HLS buffering only until the video first plays. GStreamer's `hlsdemux2` reports buffering throughout playback, often stuck below 100%, so pausing for it froze YouTube a few seconds in (upstream FDH2/UxPlay#641). |
| `0009-hls-report-picture-size.patch` | Reports a 16:9 `video-size` (0001's event) when an HLS video starts, so the desktop app takes the player window into its own as it does a mirrored picture. HLS reports no size of its own. |
| `0010-hls-register-custom-profile.patch` | Backport of upstream d4b7373: registers the `get_custom_profile` callback, without which `-custom` was parsed and ignored. The desktop app passes `-custom` to keep YouTube on H.264, because the player froze when it stepped up from an H.264 stream to a VP9 one. |
| `0011-hls-ignore-scrub-and-rate-without-current-video.patch` | Ignores `/scrub` and `/rate` after a `playlistRemove` has left no current video. Changing quality in the YouTube app sends `playlistRemove` and then `playlistInsert`, which UxPlay does not implement (upstream #629, #545). The seek then went to the removed item's paused player and never returned, and because that thread also answers the phone, the phone dropped the connection. |
| `0012-hls-playlist-insert-and-video-events.patch` | Implements `playlistInsert` (upstream #629, #545), which the YouTube app sends to change quality. The inserted item starts like a `/play` body, and the phone gets the reverse video events it waits for: `loading`, then `playing` with the clock once the new player is ready, then `paused`/`playing` after a pause or a scrub. Reverse-channel requests now go one at a time, each after the phone answers. A `-custom` profile that would leave no stream keeps them all. |
| `0013-hls-play-the-best-stream.patch` | Sets playbin's `connection-speed` to 100 Mbps for HLS, so the player takes the best stream at once. Left to measure the download speed itself, it started at 240p and rarely passed 480p, because YouTube paces HLS downloads at about playback speed. |
| `0014-hls-refresh-live-playlists.patch` | YouTube live streams froze after about a minute: a live playlist grows while it plays, but UxPlay fetched it from the phone once and served that copy for ever. Each time the player asks for a live playlist (no `#EXT-X-ENDLIST`), the engine now asks the phone for a newer copy and serves it on the next request. |
| `0015-turn-the-picture.patch` | When the desktop app writes `turn N` to standard input (0001's pipe), sets `rotate-method` on the video sink to N quarter turns clockwise, while the picture plays and on pipelines made later. The iPhone Camera app keeps its screen upright when the phone is turned, so a user filming sideways turns the picture here. Direct3D 11 and OpenGL sinks rotate on the GPU; `d3dvideosink` has no such property and stays upright. |

## Why 0002 exists

UxPlay 1.74's built-in mDNS responder selects the network interface for its
announcements with `setsockopt(IP_MULTICAST_IF)`. The Windows build linked
`wsock32` ahead of `ws2_32`, so that call resolved to the Winsock 1 wrapper,
which renumbers IP-level options: Winsock 2's `IP_MULTICAST_IF` (9) is
Winsock 1's `IP_DONTFRAGMENT`. The interface was therefore never set, and
Windows sent the announcements out of whichever adapter had the best route
metric. On a PC that also has a virtual adapter (WSL, Hyper-V, a VPN) that is
often not the Wi-Fi adapter, and no iPhone ever sees the receiver.

Everything UxPlay uses is in `ws2_32`, so dropping `wsock32` is the whole fix.

## Why 0003 exists

When a network adapter does not timestamp received packets (the default for
most Wi-Fi adapters on Windows), UxPlay 1.74 reads its UDP sockets through a
fallback `recvfrom` call. That call passed `&addrlen`, the address of the
pointer parameter, where it should have passed `addrlen`. With no source
address wanted, Winsock was handed a length of zero and rejected every read
with `WSAEFAULT`, leaving the datagram queued, so `select` reported the socket
readable again at once. The audio thread spun on that forever and never
decoded a packet: the picture (sent over TCP) worked, the sound (sent over
UDP) did not, and the NTP clock exchange timed out. Passing `addrlen` itself
is the whole fix, and is worth offering upstream.
