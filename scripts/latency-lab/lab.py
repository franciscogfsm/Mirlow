"""
Glass-to-glass latency lab for AirPlay receivers on Windows.

The iPhone opens http://<pc>:8765/ in Safari. The page shows the PC's clock
(synchronised over the network) as a column of black/white bars between a red
and a blue marker. It is mirrored to an engine started here; this script
screenshots the engine's window, reads the clock back off the picture and
compares it with the real time. Same process serves the clock and reads it, so
both use one clock.

Every setup runs the same engine binary (Mirlow's, which is UxPlay plus small
patches), so only the settings differ between rows.

  python -I lab.py <config> [av:<config> ...]   (configs listed in CONFIGS)
  LAB_AT=3640,100 python lab.py ...            (window on a second monitor)

  <config>     picture delay: 300 readings, median / P95 / P99
  av:<config>  lip sync: the phone plays a flash-and-beep video, the script
               times each flash on screen against its beep in the speakers

Needs: Python with numpy and pillow; Mirlow installed (or LAB_EXE pointing at an
engine); for av: GStreamer's gst-launch-1.0 (LAB_GST, default MSYS2 ucrt64) and
ffmpeg on PATH to make the test video once. Output goes to ./out.
"""
import ctypes
import ctypes.wintypes as wt
import json
import os
import socket
import statistics
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import numpy as np
from PIL import ImageGrab

ctypes.windll.shcore.SetProcessDpiAwareness(2)
HERE = Path(__file__).parent / "out"
HERE.mkdir(exist_ok=True)
ENGINE = Path(r"C:\Program Files\Mirlow\engine")
EXE = Path(os.environ.get("LAB_EXE", ENGINE / "bin" / "mirlow-engine.exe"))
NAME = "Mirlow Lab"
user32 = ctypes.windll.user32
# Mirlow asks for the screen's size, and 1088 lines on a 1080 screen so the iPhone sends H.265.
SCREEN = f"{user32.GetSystemMetrics(0)}x{max(user32.GetSystemMetrics(1), 1088)}"
# Low-latency sound output, used where the engine's own sync is switched off.
LIVE_AUDIO = ("queue max-size-time=100000000 max-size-buffers=0 max-size-bytes=0 leaky=downstream"
              " ! wasapi2sink low-latency=true buffer-time=60000 latency-time=10000")
BASE = ["-n", NAME, "-nh", "-key", str(HERE / "lab.pem"), "-vs", "d3d11videosink"]
CONFIGS = {
    # UxPlay as it comes: 30 fps, 1080p, H.264, picture held back to match the sound.
    "uxplay": [],
    # UxPlay tuned by hand for speed: its own live mode, 60 fps.
    "uxplay-tuned": ["-fps", "60", "-vsync", "no", "-as", LIVE_AUDIO],
    # The same, also sized to the screen with H.265, as Mirlow does.
    "uxplay-tuned-h265": ["-fps", "60", "-s", SCREEN, "-h265", "-vsync", "no", "-as", LIVE_AUDIO],
    # Mirlow 1.13.
    "mirlow-1.13": ["-fps", "60", "-s", SCREEN, "-h265"],
    # Mirlow 1.14: picture live, sound timed to its picture (patch 0005).
    "mirlow": ["-fps", "60", "-s", SCREEN, "-h265", "-vsync", "live", "-60"],
    # The same, asking the phone for 120 frames a second.
    "mirlow-120": ["-fps", "120", "-s", SCREEN, "-h265", "-vsync", "live", "-60"],
}
# "x,y": put the engine's window there, for example on a second monitor.
AT = os.environ.get("LAB_AT")
BITS, CHECK = 24, 4
SAMPLES = int(os.environ.get("LAB_SAMPLES", "400"))

state = {"step": "starting", "config": "", "mode": "clock", "rtt": []}


def now_ms():
    return time.time() * 1000.0


PAGE = r"""<!doctype html><html><head><meta name=viewport content="width=device-width,initial-scale=1,user-scalable=no">
<style>html,body{margin:0;height:100%;background:#808080;overflow:hidden;font:600 17px -apple-system,sans-serif}
canvas{display:block;width:100vw}#msg{position:fixed;left:0;right:0;bottom:0;padding:10px;background:#000;color:#fff;text-align:center}
#v{display:none;position:fixed;inset:0;width:100vw;height:100vh;object-fit:cover;background:#000}
#go{display:none;position:fixed;left:50%;top:40%;transform:translate(-50%,-50%);padding:24px 36px;font-size:26px;border-radius:18px;border:0;background:#0a84ff;color:#fff;z-index:2}
</style></head><body><canvas id=c></canvas><video id=v src="/av.mp4" playsinline loop preload=auto></video>
<button id=go>Tap to play</button><div id=msg>syncing…</div><script>
const BITS=24,CHECK=4,N=BITS+CHECK;let offset=null,bestRtt=1e9;
const c=document.getElementById('c'),g=c.getContext('2d'),msg=document.getElementById('msg');
const local=()=>performance.timeOrigin+performance.now();
async function sync(){for(let i=0;i<12;i++){const t0=local();const r=await fetch('/t?'+Math.random());const j=await r.json();const t1=local();
 const rtt=t1-t0;if(rtt<bestRtt+2){bestRtt=Math.min(bestRtt,rtt);offset=j.t-(t0+t1)/2;}}
 bestRtt+=1;}
const vid=document.getElementById('v'),go=document.getElementById('go');
go.onclick=()=>{vid.muted=false;vid.play();go.style.display='none';};
async function poll(){try{const s=await (await fetch('/state?rtt='+bestRtt.toFixed(1)+'&r='+Math.random())).json();
 msg.textContent=s.text+(offset===null?'':'  ·  rtt '+bestRtt.toFixed(0)+' ms');
 const av=s.mode==='av';c.style.display=av?'none':'block';vid.style.display=av?'block':'none';
 if(!av){vid.pause();go.style.display='none';}else if(vid.paused)go.style.display='block';}catch(e){}}
sync();setInterval(sync,8000);setInterval(poll,700);
function draw(){const h=innerHeight-60,w=innerWidth;c.width=w;c.height=h;c.style.height=h+'px';
 if(offset!==null){const v=Math.floor(local()+offset)%(1<<BITS);let sum=0;for(let i=0;i<BITS;i+=4)sum+=(v>>i)&15;
  const code=v*16+(sum&15);const m=h*0.08,bar=(h-2*m)/N;g.fillStyle='#f00';g.fillRect(0,0,w,m);
  for(let i=0;i<N;i++){g.fillStyle=((code>>(N-1-i))&1)?'#fff':'#000';g.fillRect(0,m+i*bar,w,bar+1);}
  g.fillStyle='#00f';g.fillRect(0,h-m,w,m);}
 requestAnimationFrame(draw);}
requestAnimationFrame(draw);
</script></body></html>"""


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        if self.path.startswith("/t"):
            body = json.dumps({"t": now_ms()}).encode()
            kind = "application/json"
        elif self.path.startswith("/state"):
            try:
                state["rtt"].append(float(self.path.split("rtt=")[1].split("&")[0]))
            except (IndexError, ValueError):
                pass
            body = json.dumps({"text": state["step"], "mode": state["mode"]}).encode()
            kind = "application/json"
        elif self.path.startswith("/av.mp4"):
            return self.send_video()
        else:
            body = PAGE.encode()
            kind = "text/html"
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def send_video(self):
        # Safari only plays video from servers that answer byte ranges.
        data = (HERE / "av.mp4").read_bytes()
        start, end = 0, len(data) - 1
        rng = self.headers.get("Range")
        if rng and rng.startswith("bytes="):
            a, _, b = rng[6:].partition("-")
            start = int(a) if a else 0
            end = min(int(b), end) if b else end
            self.send_response(206)
            self.send_header("Content-Range", f"bytes {start}-{end}/{len(data)}")
        else:
            self.send_response(200)
        self.send_header("Content-Type", "video/mp4")
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Length", str(end - start + 1))
        self.end_headers()
        try:
            self.wfile.write(data[start:end + 1])
        except (ConnectionError, OSError):
            pass


def engine_env():
    env = {k: v for k, v in os.environ.items() if not k.startswith(("GST_", "GSTREAMER_"))}
    root = env.get("SystemRoot", r"C:\Windows")
    env.update({
        "PATH": f"{EXE.parent};{root}\\System32;{root}",
        "HOME": str(HERE),
        "GST_PLUGIN_SYSTEM_PATH_1_0": str(EXE.parent.parent / "lib" / "gstreamer-1.0"),
        "GST_PLUGIN_SCANNER_1_0": str(EXE.parent.parent / "libexec" / "gstreamer-1.0" / "gst-plugin-scanner.exe"),
        "GST_REGISTRY_1_0": str(HERE / "registry.bin"),
    })
    for k in ("MIRLOW_LIVE_PROBE", "GST_DEBUG"):
        if os.environ.get("LAB_" + k):
            env[k] = os.environ["LAB_" + k]
    return env


EnumProc = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)


def window_of(pid):
    found = []

    def cb(hwnd, _):
        p = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(p))
        if p.value == pid and user32.IsWindowVisible(hwnd):
            r = wt.RECT()
            user32.GetWindowRect(hwnd, ctypes.byref(r))
            area = (r.right - r.left) * (r.bottom - r.top)
            if area > 10000:
                found.append((area, hwnd, (r.left, r.top, r.right, r.bottom)))
        return True

    user32.EnumWindows(EnumProc(cb), 0)
    return max(found)[1:] if found else (None, None)


def on_top(hwnd, rect):
    """Keep the picture on top (the screenshot reads the screen, not the window), at LAB_AT if set."""
    x, y = map(int, AT.split(",")) if AT else rect[:2]
    user32.SetWindowPos(hwnd, ctypes.c_void_p(-1), x, y, 0, 0, 0x0001 | 0x0010 | (0x0002 if rect[:2] == (x, y) else 0))
    r = wt.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(r))
    return r.left, r.top, r.right, r.bottom


def classify(rows):
    r, g, b = rows[:, 0].astype(int), rows[:, 1].astype(int), rows[:, 2].astype(int)
    red = (r > 140) & (g < 100) & (b < 100)
    blue = (b > 140) & (r < 100) & (g < 110)
    return red, blue


def runs(mask):
    out, start = [], None
    for i, v in enumerate(mask):
        if v and start is None:
            start = i
        elif not v and start is not None:
            out.append((start, i))
            start = None
    if start is not None:
        out.append((start, len(mask)))
    return out


def decode(img):
    a = np.asarray(img)
    h, w = a.shape[:2]
    col = a[:, w // 2 - 3: w // 2 + 4, :3].mean(axis=1)
    red, blue = classify(col)
    reds = [x for x in runs(red) if x[1] - x[0] > 6]
    blues = [x for x in runs(blue) if x[1] - x[0] > 6]
    if not reds or not blues:
        return None
    top = max(reds, key=lambda x: x[1] - x[0])[1]
    below = [x for x in blues if x[0] > top]
    if not below:
        return None
    bottom = below[0][0]
    n = BITS + CHECK
    bar = (bottom - top) / n
    if bar < 4:
        return None
    code = 0
    for i in range(n):
        y = int(top + (i + 0.5) * bar)
        lum = a[y, w // 2 - 20: w // 2 + 20, :3].mean()
        code = code * 2 + (1 if lum > 128 else 0)
    value, check = code >> CHECK, code & 15
    if sum((value >> i) & 15 for i in range(0, BITS, 4)) & 15 != check:
        return None
    return value


def start_engine(name, tag):
    args = [str(EXE)] + BASE + CONFIGS[name]
    log = open(HERE / f"engine-{tag}.log", "w")
    proc = subprocess.Popen(args, env=engine_env(), cwd=HERE, stdout=log, stderr=subprocess.STDOUT,
                            creationflags=0x08000000)
    return proc, log


def stop_engine(proc, log):
    proc.terminate()
    try:
        proc.wait(5)
    except subprocess.TimeoutExpired:
        proc.kill()
    log.close()


GST = Path(os.environ.get("LAB_GST", r"C:\msys64\ucrt64\bin"))
RATE = 48000

gdi32 = ctypes.windll.gdi32
gdi32.GetPixel.restype = ctypes.c_uint32
_screen = user32.GetDC(0)
_mem = gdi32.CreateCompatibleDC(_screen)
gdi32.SelectObject(_mem, gdi32.CreateCompatibleBitmap(_screen, 16, 16))


def pixel_lum(x, y):
    """Mean brightness of a few pixels around (x, y) on screen: ~7 ms, vs ~130 for a PIL grab."""
    gdi32.BitBlt(_mem, 0, 0, 16, 16, _screen, x - 8, y - 8, 0x00CC0020)
    s = 0
    for i, j in ((4, 4), (12, 4), (8, 8), (4, 12), (12, 12)):
        c = gdi32.GetPixel(_mem, i, j)
        s += (c & 255) + ((c >> 8) & 255) + ((c >> 16) & 255)
    return s / 15


def onsets(times, values, threshold, gap):
    """Times where values first rise above threshold, at least `gap` apart."""
    out, last = [], -1e18
    for t, v, prev in zip(times[1:], values[1:], values[:-1]):
        if v >= threshold > prev and t - last > gap:
            out.append(t)
            last = t
    return out


def measure_av(name, seconds=40):
    """Lip sync: when the flash reaches the screen vs when its beep reaches the speakers."""
    tag = f"av-{name}"
    proc, log = start_engine(name, tag)
    state["mode"] = "av"
    state["step"] = f"[{tag}] Mirror to {NAME}, then tap Play"
    print(f"\n== {tag}: waiting for the iPhone to mirror to '{NAME}' and play the video …", flush=True)
    audio_t, audio_v, lock = [], [], threading.Lock()
    rec = subprocess.Popen(
        # Only the engine's own sound, so other apps (a voice call) cannot fake a beep.
        [str(GST / "gst-launch-1.0.exe"), "-q", "wasapi2src", "loopback=true", "low-latency=true",
         "loopback-mode=include-process-tree", f"loopback-target-pid={proc.pid}", "!",
         "audioconvert", "!", "audioresample", "!", f"audio/x-raw,format=S16LE,channels=1,rate={RATE}", "!",
         "fdsink", "fd=1", "sync=false"],
        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env={**os.environ, "PATH": f"{GST};{os.environ['PATH']}"},
        creationflags=0x08000000)
    running = True

    def read_audio():
        block = 480  # 10 ms
        while running:
            raw = rec.stdout.read(block * 2)
            if not raw:
                break
            t_end = now_ms()
            s = np.abs(np.frombuffer(raw, dtype=np.int16).astype(np.int32))
            # Envelope per 1 ms, each stamped with its time.
            env = s[: len(s) // 48 * 48].reshape(-1, 48).max(axis=1)
            with lock:
                for i, e in enumerate(env):
                    audio_t.append(t_end - (len(env) - i) * 1.0)
                    audio_v.append(int(e))

    reader = threading.Thread(target=read_audio, daemon=True)
    reader.start()
    vid_t, vid_v = [], []
    started = None
    try:
        deadline = time.time() + 600
        while time.time() < deadline:
            hwnd, rect = window_of(proc.pid)
            if not rect:
                time.sleep(0.2)
                continue
            rect = on_top(hwnd, rect)
            cx, cy = (rect[0] + rect[2]) // 2, (rect[1] + rect[3]) // 2
            # A burst of fast pixel reads between window checks.
            for _ in range(40):
                t = now_ms()
                vid_v.append(pixel_lum(cx, cy))
                vid_t.append(t)
            if started is None and len(onsets(vid_t[-200:], vid_v[-200:], 150, 500)) >= 2:
                started = time.time()
                state["step"] = f"[{tag}] measuring… leave it playing"
                print("   flashes seen, measuring", flush=True)
            if started and time.time() - started > seconds:
                break
    finally:
        running = False
        rec.kill()
        stop_engine(proc, log)
        state["mode"] = "clock"
    with lock:
        at, av = list(audio_t), list(audio_v)
    flashes = onsets(vid_t, vid_v, 150, 500)
    # The beep's loudness follows the phone's volume, so the threshold does too.
    beeps = onsets(at, av, max(300, 0.3 * float(np.percentile(av, 99.5))) if av else 1e9, 500)
    pairs = []
    for f in flashes:
        near = [b - f for b in beeps if -600 < b - f < 600]
        if near:
            pairs.append(min(near, key=abs))
    step = statistics.median(np.diff(vid_t)) if len(vid_t) > 2 else 0
    print(f"   {len(flashes)} flashes, {len(beeps)} beeps, screen sampled every {step:.1f} ms", flush=True)
    if len(pairs) < 5:
        print("   not enough flash/beep pairs")
        return tag, None
    res = summary(pairs)
    print(f"   {tag}: sound {'after' if res['median'] > 0 else 'before'} picture by {abs(res['median']):.0f} ms "
          f"(p10 {res['p10']:.0f}, p90 {res['p90']:.0f}), n={res['n']}", flush=True)
    return tag, res


def measure(name):
    proc, log = start_engine(name, name)
    state["rtt"] = []
    state["step"] = f"[{name}] Control Centre → Screen Mirroring → {NAME}"
    print(f"\n== {name}: waiting for the iPhone to mirror to '{NAME}' …", flush=True)
    lat, bad, t_first = [], 0, None
    deadline = time.time() + 600
    try:
        while len(lat) < SAMPLES and time.time() < deadline:
            hwnd, rect = window_of(proc.pid)
            if not rect:
                time.sleep(0.2)
                continue
            # Keep the picture on top: the screenshot reads the screen, not the window.
            rect = on_top(hwnd, rect)
            t = now_ms()
            img = ImageGrab.grab(bbox=rect, all_screens=True)
            v = decode(img)
            if v is None:
                bad += 1
                if bad % 50 == 0:
                    img.save(HERE / f"last-unreadable-{name}.png")
                time.sleep(0.01)
                continue
            d = (int(t) - v) % (1 << BITS)
            if d > 5000:
                bad += 1
                continue
            if t_first is None:
                t_first = time.time()
                state["step"] = f"[{name}] measuring… keep the page open"
            # Skip the first 3 s: the stream settles after connecting.
            if time.time() - t_first > 3:
                lat.append(d)
                if len(lat) % 100 == 0:
                    print(f"   {len(lat)} samples, median so far {statistics.median(lat):.0f} ms", flush=True)
            time.sleep(0.015)
    finally:
        stop_engine(proc, log)
    rtts = [r for r in state["rtt"] if r < 1000]
    if rtts:
        print(f"   clock sync: best round trip {statistics.median(rtts):.0f} ms (error at most half of that)", flush=True)
    if not lat:
        print(f"   no readings ({bad} unreadable)")
        return name, None
    res = summary(lat)
    res["unreadable"] = bad
    print(f"   {name}: median {res['median']:.0f} ms (p95 {res['p95']:.0f}, p99 {res['p99']:.0f}), n={res['n']}", flush=True)
    return name, res


def summary(xs):
    """Median and tail of a sample, plus the raw values so others can check the maths."""
    xs = sorted(xs)
    at = lambda q: xs[min(len(xs) - 1, int(q * len(xs)))]
    return {"median": statistics.median(xs), "p10": at(0.10), "p90": at(0.90), "p95": at(0.95), "p99": at(0.99),
            "n": len(xs), "samples": xs}


assert summary(range(100)) | {"samples": 0} == {"median": 49.5, "p10": 10, "p90": 90, "p95": 95, "p99": 99, "n": 100, "samples": 0}


def main():
    names = sys.argv[1:] or ["uxplay", "uxplay-tuned-h265", "mirlow", "av:uxplay-tuned-h265", "av:mirlow"]
    for n in names:
        if n.removeprefix("av:") not in CONFIGS:
            sys.exit(f"unknown config {n}; choose from {', '.join(CONFIGS)}")
    if not EXE.exists():
        sys.exit(f"no engine at {EXE}; install Mirlow or set LAB_EXE")
    if any(n.startswith("av:") for n in names) and not (HERE / "av.mp4").exists():
        # One second loop: a 60 ms white flash with a 1 kHz beep at the same instant.
        subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "lavfi", "-i", "color=c=black:s=720x1280:r=60:d=180",
                        "-f", "lavfi", "-i", r"aevalsrc=if(lt(mod(t\,1)\,0.06)\,0.8*sin(2*PI*1000*t)\,0):s=48000:d=180",
                        "-vf", "drawbox=x=0:y=0:w=iw:h=ih:color=white:t=fill:enable='lt(mod(t,1),0.06)'",
                        "-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p", "-g", "60",
                        "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart", str(HERE / "av.mp4")], check=True)
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.connect(("192.0.2.1", 9))  # no packet is sent; this just picks the LAN address
        ip = s.getsockname()[0]
    server = ThreadingHTTPServer(("0.0.0.0", 8765), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    print(f"Open on the iPhone (Safari): http://{ip}:8765/", flush=True)
    results = {}
    for n in names:
        name, res = measure_av(n[3:]) if n.startswith("av:") else measure(n)
        results[name] = res
        state["step"] = "switching… wait"
        time.sleep(3)
    state["step"] = "done, thank you!"
    (HERE / "results.json").write_text(json.dumps(results, indent=2))
    print("\nRESULTS")
    for n, r in results.items():
        print(f"  {n:22s} " + (f"median {r['median']:.0f} ms  p10 {r['p10']:.0f}  p90 {r['p90']:.0f}"
                                f"  p95 {r['p95']:.0f}  p99 {r['p99']:.0f}" if r else "no data"))
    time.sleep(2)


if __name__ == "__main__":
    main()
