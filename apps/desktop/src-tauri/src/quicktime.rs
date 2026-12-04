//! Apple's screen-capture protocol over USB: what QuickTime on a Mac speaks to
//! an iPhone to show its screen. Apple never documented it; Daniel Paulus
//! worked it out in quicktime_video_hack (doc/technical_documentation.md
//! there), and the tests below replay that project's byte dumps.
//!
//! Everything here is plain bytes in, replies and media out, so it can be
//! tested without a phone. `iphone_usb` moves the bytes over the cable.
//!
//! Every packet is `[u32 length][u32 kind]…`, little-endian, with four-letter
//! codes stored as little-endian integers ("sync" arrives as `cnys`). The
//! phone opens with PING, asks for clocks (SYNC CWPA, CVRP, CLOK, TIME…), each
//! of which needs a reply, and then sends the picture (ASYN FEED, H.264) and
//! the sound (ASYN EAT!, 48 kHz 16-bit stereo PCM). We ask for each next
//! picture with ASYN NEED.

use std::time::Instant;

pub const fn fourcc(name: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*name)
}

const PING: u32 = fourcc(b"ping");
const SYNC: u32 = fourcc(b"sync");
const ASYN: u32 = fourcc(b"asyn");
const RPLY: u32 = fourcc(b"rply");

// SYNC requests, each answered with a RPLY.
const CWPA: u32 = fourcc(b"cwpa");
const AFMT: u32 = fourcc(b"afmt");
const CVRP: u32 = fourcc(b"cvrp");
const CLOK: u32 = fourcc(b"clok");
const TIME: u32 = fourcc(b"time");
const SKEW: u32 = fourcc(b"skew");
const OG: u32 = fourcc(b"go! ");
const STOP: u32 = fourcc(b"stop");

// ASYN messages, never answered.
const FEED: u32 = fourcc(b"feed");
const EAT: u32 = fourcc(b"eat!");
const NEED: u32 = fourcc(b"need");
const HPD1: u32 = fourcc(b"hpd1");
const HPA1: u32 = fourcc(b"hpa1");
const HPD0: u32 = fourcc(b"hpd0");
const HPA0: u32 = fourcc(b"hpa0");

// Serialized values.
const DICT: u32 = fourcc(b"dict");
const KEYV: u32 = fourcc(b"keyv");
const STRK: u32 = fourcc(b"strk");
const IDXK: u32 = fourcc(b"idxk");
const BULV: u32 = fourcc(b"bulv");
const STRV: u32 = fourcc(b"strv");
const DATV: u32 = fourcc(b"datv");
const NMBV: u32 = fourcc(b"nmbv");
const SBUF: u32 = fourcc(b"sbuf");
const SDAT: u32 = fourcc(b"sdat");
const STIA: u32 = fourcc(b"stia");
const FDSC: u32 = fourcc(b"fdsc");
const VDIM: u32 = fourcc(b"vdim");
const EXTN: u32 = fourcc(b"extn");
const LPCM: u32 = fourcc(b"lpcm");

/// The clock reference that means "none".
const EMPTY_CLOCK: u64 = 1;
/// Far bigger than any real packet (a 4K key frame is a few MB). A length
/// beyond it means the stream is out of step, which nothing can repair.
const MAX_PACKET: usize = 64 << 20;
/// Where, in a format description's extensions, the H.264 decoder
/// configuration (`avcC`) is kept: key 49 holds a dictionary, key 105 in it.
const SAMPLE_DESCRIPTION_ATOMS: u16 = 49;
const AVCC: u16 = 105;
const START_CODE: [u8; 4] = [0, 0, 0, 1];

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

/// Splits the byte stream from the phone into whole packets.
#[derive(Default)]
pub struct Framer {
    buffer: Vec<u8>,
}

impl Framer {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// The next whole packet, its length included, once it has all arrived.
    pub fn next_packet(&mut self) -> Result<Option<Vec<u8>>, String> {
        let Some(length) = u32_at(&self.buffer, 0) else { return Ok(None) };
        let length = length as usize;
        if !(8..=MAX_PACKET).contains(&length) {
            return Err(format!("out of step: a packet of {length} bytes"));
        }
        if self.buffer.len() < length {
            return Ok(None);
        }
        let rest = self.buffer.split_off(length);
        Ok(Some(std::mem::replace(&mut self.buffer, rest)))
    }
}

/// The `[u32 length][u32 kind][payload]` items a value is made of, in order.
/// Stops at the first one that does not fit.
fn items(mut bytes: &[u8]) -> impl Iterator<Item = (u32, &[u8])> {
    std::iter::from_fn(move || {
        let length = u32_at(bytes, 0)? as usize;
        let kind = u32_at(bytes, 4)?;
        if length < 8 || length > bytes.len() {
            bytes = &[];
            return None;
        }
        let payload = &bytes[8..length];
        bytes = &bytes[length..];
        Some((kind, payload))
    })
}

enum Key<'k> {
    Text(&'k str),
    Index(u16),
}

/// The value under `key` in a dictionary's payload: its kind and payload.
fn lookup<'a>(dict: &'a [u8], key: Key) -> Option<(u32, &'a [u8])> {
    items(dict).filter(|(kind, _)| *kind == KEYV).find_map(|(_, entry)| {
        let mut parts = items(entry);
        let (kind, name) = parts.next()?;
        let found = match key {
            Key::Text(text) => kind == STRK && name == text.as_bytes(),
            Key::Index(index) => kind == IDXK && u16_at(name, 0) == Some(index),
        };
        if found {
            parts.next()
        } else {
            None
        }
    })
}

fn item(kind: u32, payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + payload.len());
    bytes.extend(((8 + payload.len()) as u32).to_le_bytes());
    bytes.extend(kind.to_le_bytes());
    bytes.extend(payload);
    bytes
}

fn dict(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut payload = Vec::new();
    for (key, value) in entries {
        let mut entry = item(STRK, key.as_bytes());
        entry.extend(value);
        payload.extend(item(KEYV, &entry));
    }
    item(DICT, &payload)
}

fn float(value: f64) -> Vec<u8> {
    let mut payload = vec![6];
    payload.extend(value.to_le_bytes());
    item(NMBV, &payload)
}

fn int(value: u32) -> Vec<u8> {
    let mut payload = vec![3];
    payload.extend(value.to_le_bytes());
    item(NMBV, &payload)
}

fn boolean(value: bool) -> Vec<u8> {
    item(BULV, &[value as u8])
}

fn text(value: &str) -> Vec<u8> {
    item(STRV, value.as_bytes())
}

fn asyn(clock: u64, kind: u32, payload: &[u8]) -> Vec<u8> {
    let mut bytes = clock.to_le_bytes().to_vec();
    bytes.extend(kind.to_le_bytes());
    bytes.extend(payload);
    item(ASYN, &bytes)
}

fn reply(correlation: u64, payload: &[u8]) -> Vec<u8> {
    let mut bytes = correlation.to_le_bytes().to_vec();
    bytes.extend(payload);
    item(RPLY, &bytes)
}

fn clock_reply(correlation: u64, clock: u64) -> Vec<u8> {
    let mut payload = 0u32.to_le_bytes().to_vec();
    payload.extend(clock.to_le_bytes());
    reply(correlation, &payload)
}

pub fn ping() -> Vec<u8> {
    let mut payload = 0u32.to_le_bytes().to_vec();
    payload.extend(1u32.to_le_bytes());
    item(PING, &payload)
}

/// Tells the phone what screen it is showing on. `demo` is Apple's showroom
/// status bar (9:41, full battery), which mirroring must not turn on.
fn hpd1(demo: bool, hevc: bool, width: u32, height: u32) -> Vec<u8> {
    let size = dict(&[("Width", float(width as f64)), ("Height", float(height as f64))]);
    let info = dict(&[
        ("Valeria", boolean(demo)),
        ("HEVCDecoderSupports444", boolean(hevc)),
        ("DisplaySize", size),
    ]);
    asyn(EMPTY_CLOCK, HPD1, &info)
}

/// Asks for the sound, as 48 kHz 16-bit stereo PCM. The phone stops playing
/// it itself, as it does for any AirPlay speaker.
fn hpa1(device_audio_clock: u64) -> Vec<u8> {
    let mut format = 48000f64.to_le_bytes().to_vec();
    for value in [LPCM, 12, 4, 1, 4, 2, 16, 0] {
        format.extend(value.to_le_bytes());
    }
    format.extend(48000f64.to_le_bytes());
    format.extend(48000f64.to_le_bytes());
    let info = dict(&[
        ("BufferAheadInterval", float(0.07300000000000001)),
        ("deviceUID", text("Valeria")),
        ("ScreenLatency", float(0.04)),
        ("formats", item(DATV, &format)),
        ("EDIDAC3Support", int(0)),
        ("deviceName", text("Valeria")),
    ]);
    asyn(device_audio_clock, HPA1, &info)
}

/// The H.264 decoder configuration of a video format description.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    /// SPS and PPS, each behind a start code.
    pub parameter_sets: Vec<u8>,
    /// Bytes in front of each NAL unit in a sample, in place of a start code.
    nal_length: usize,
}

fn video_format(fdsc: &[u8]) -> Option<VideoFormat> {
    let (mut width, mut height, mut avcc) = (0, 0, None);
    for (kind, payload) in items(fdsc) {
        match kind {
            VDIM => {
                width = u32_at(payload, 0)?;
                height = u32_at(payload, 4)?;
            }
            EXTN => {
                let (_, atoms) = lookup(payload, Key::Index(SAMPLE_DESCRIPTION_ATOMS))?;
                let (kind, config) = lookup(atoms, Key::Index(AVCC))?;
                avcc = (kind == DATV).then_some(config);
            }
            _ => {}
        }
    }
    let (parameter_sets, nal_length) = parse_avcc(avcc?)?;
    Some(VideoFormat { width, height, parameter_sets, nal_length })
}

/// SPS and PPS behind start codes, and the NAL length size, from an `avcC`.
fn parse_avcc(avcc: &[u8]) -> Option<(Vec<u8>, usize)> {
    let nal_length = (*avcc.get(4)? & 3) as usize + 1;
    let mut sets = Vec::new();
    let mut at = 5;
    for mask in [0x1f, 0xff] {
        let count = *avcc.get(at)? & mask;
        at += 1;
        for _ in 0..count {
            let length = u16::from_be_bytes(avcc.get(at..at + 2)?.try_into().ok()?) as usize;
            at += 2;
            sets.extend(START_CODE);
            sets.extend(avcc.get(at..at + length)?);
            at += length;
        }
    }
    Some((sets, nal_length))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioFormat {
    pub rate: f64,
    pub channels: u32,
    pub bits: u32,
}

/// Reads an AudioStreamBasicDescription; only plain PCM is understood.
fn audio_format(asbd: &[u8]) -> Option<AudioFormat> {
    let rate = f64::from_le_bytes(asbd.get(0..8)?.try_into().ok()?);
    (u32_at(asbd, 8)? == LPCM).then_some(AudioFormat {
        rate,
        channels: u32_at(asbd, 28)?,
        bits: u32_at(asbd, 32)?,
    })
}

/// One picture from the phone, ready for an H.264 decoder.
#[derive(Debug)]
pub struct VideoFrame {
    /// NAL units behind start codes, led by SPS and PPS on every key frame.
    pub annexb: Vec<u8>,
    /// When the phone showed it, in nanoseconds on its own clock.
    #[allow(dead_code)] // for pacing, once the picture goes to the engine's player
    pub pts_ns: Option<i64>,
    pub key_frame: bool,
}

/// The parts of a CMSampleBuffer we use: its data, timing and format.
struct Sample<'a> {
    data: &'a [u8],
    pts_ns: Option<i64>,
    format: Option<&'a [u8]>,
}

fn sample(sbuf: &[u8]) -> Option<Sample<'_>> {
    let (mut data, mut pts_ns, mut format) = (None, None, None);
    for (kind, payload) in items(sbuf) {
        match kind {
            SDAT => data = Some(payload),
            FDSC => format = Some(payload),
            // Duration, presentation time, decode time: 24-byte CMTimes.
            STIA => pts_ns = cm_time_ns(payload.get(24..48)?),
            _ => {}
        }
    }
    Some(Sample { data: data?, pts_ns, format })
}

/// A CMTime (value, timescale, flags, epoch) in nanoseconds, if valid.
fn cm_time_ns(time: &[u8]) -> Option<i64> {
    let value = u64_at(time, 0)? as i64;
    let scale = u32_at(time, 8)? as i32;
    let valid = u32_at(time, 12)? & 1 == 1;
    (valid && scale > 0).then(|| (value as i128 * 1_000_000_000 / scale as i128) as i64)
}

/// Turns length-prefixed NAL units into start-code ones, with the parameter
/// sets in front when the picture is a key frame, so a decoder can start on
/// any key frame.
fn to_annexb(data: &[u8], format: &VideoFormat) -> Option<(Vec<u8>, bool)> {
    let size = format.nal_length;
    let mut units = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let length = data.get(at..at + size)?.iter().fold(0usize, |n, &b| n << 8 | b as usize);
        at += size;
        units.push(data.get(at..at + length)?);
        at += length;
    }
    let key_frame = units.iter().any(|unit| unit.first().is_some_and(|b| b & 0x1f == 5));
    let mut annexb = Vec::with_capacity(data.len() + format.parameter_sets.len() + 16);
    if key_frame {
        annexb.extend(&format.parameter_sets);
    }
    for unit in units {
        annexb.extend(START_CODE);
        annexb.extend(unit);
    }
    Some((annexb, key_frame))
}

/// What one packet from the phone came to.
#[derive(Debug, Default)]
pub struct Output {
    /// Packets to send back, in order.
    pub send: Vec<Vec<u8>>,
    pub video: Option<VideoFrame>,
    /// Set when the picture's size or encoding changes (it does on rotation).
    pub video_format: Option<VideoFormat>,
    /// PCM samples in the negotiated [`AudioFormat`].
    pub audio: Option<Vec<u8>>,
    pub audio_format: Option<AudioFormat>,
    /// The phone has stopped a clock: the session is ending.
    pub stopped: bool,
    /// Something we did not understand and passed over.
    pub note: Option<String>,
}

/// One capture session with the phone, from its PING to its STOP.
pub struct Session {
    started: Instant,
    /// The screen size we tell the phone we have.
    display: (u32, u32),
    device_audio_clock: u64,
    device_video_clock: u64,
    format: Option<VideoFormat>,
    stopping: bool,
}

impl Session {
    pub fn new(display: (u32, u32)) -> Self {
        Session {
            started: Instant::now(),
            display,
            device_audio_clock: 0,
            device_video_clock: 0,
            format: None,
            stopping: false,
        }
    }

    pub fn handle(&mut self, packet: &[u8]) -> Result<Output, String> {
        let malformed = || format!("malformed packet of {} bytes", packet.len());
        let mut out = Output::default();
        match u32_at(packet, 4).ok_or_else(malformed)? {
            PING => out.send.push(ping()),
            SYNC => {
                let clock = u64_at(packet, 8).ok_or_else(malformed)?;
                let kind = u32_at(packet, 16).ok_or_else(malformed)?;
                let id = u64_at(packet, 20).ok_or_else(malformed)?;
                self.sync(kind, clock, id, packet, &mut out).ok_or_else(malformed)?;
            }
            ASYN => {
                let kind = u32_at(packet, 16).ok_or_else(malformed)?;
                self.asyn(kind, packet, &mut out).ok_or_else(malformed)?;
            }
            RPLY => {}
            kind => out.note = Some(format!("unknown packet {}", name(kind))),
        }
        Ok(out)
    }

    fn sync(&mut self, kind: u32, clock: u64, id: u64, packet: &[u8], out: &mut Output) -> Option<()> {
        // Our clocks only have to be distinct numbers the phone can name.
        match kind {
            CWPA => {
                self.device_audio_clock = u64_at(packet, 28)?;
                out.send.push(hpd1(false, false, self.display.0, self.display.1));
                out.send.push(clock_reply(id, self.device_audio_clock + 0x1000));
                out.send.push(hpa1(self.device_audio_clock));
            }
            AFMT => {
                out.audio_format = audio_format(packet.get(28..)?);
                out.send.push(reply(id, &[&0u32.to_le_bytes()[..], &dict(&[("Error", int(0))])].concat()));
            }
            CVRP => {
                self.device_video_clock = u64_at(packet, 28)?;
                let format = items(packet.get(36..)?)
                    .find(|(kind, _)| *kind == DICT)
                    .and_then(|(_, info)| lookup(info, Key::Text("FormatDescription")))
                    .and_then(|(_, fdsc)| video_format(fdsc));
                if format.is_some() && format != self.format {
                    out.video_format = format.clone();
                    self.format = format;
                }
                out.send.push(clock_reply(id, self.device_video_clock + 0x1000af));
                out.send.push(asyn(self.device_video_clock, NEED, &[]));
            }
            CLOK => out.send.push(clock_reply(id, clock + 0x10000)),
            TIME => {
                let nanos = self.started.elapsed().as_nanos() as u64;
                let mut time = 0u32.to_le_bytes().to_vec();
                time.extend(nanos.to_le_bytes());
                time.extend(1_000_000_000u32.to_le_bytes());
                time.extend(1u32.to_le_bytes());
                time.extend(0u64.to_le_bytes());
                out.send.push(reply(id, &time));
            }
            // How fast our audio clock runs against the phone's: we play at
            // the rate it sends, so exactly its own.
            SKEW => out.send.push(reply(id, &[&0u32.to_le_bytes()[..], &48000f64.to_le_bytes()].concat())),
            OG => out.send.push(reply(id, &0u64.to_le_bytes())),
            STOP => {
                out.send.push(reply(id, &0u64.to_le_bytes()));
                out.stopped = true;
            }
            other => out.note = Some(format!("unknown request {}", name(other))),
        }
        Some(())
    }

    fn asyn(&mut self, kind: u32, packet: &[u8], out: &mut Output) -> Option<()> {
        match kind {
            FEED => {
                let (_, sbuf) = items(packet.get(20..)?).find(|(kind, _)| *kind == SBUF)?;
                let sample = sample(sbuf)?;
                if let Some(format) = sample.format.and_then(video_format) {
                    if self.format.as_ref() != Some(&format) {
                        out.video_format = Some(format.clone());
                        self.format = Some(format);
                    }
                }
                // Without a format there is nothing to decode it with yet.
                if let Some(format) = &self.format {
                    let (annexb, key_frame) = to_annexb(sample.data, format)?;
                    out.video = Some(VideoFrame { annexb, pts_ns: sample.pts_ns, key_frame });
                }
                if !self.stopping && self.device_video_clock != 0 {
                    out.send.push(asyn(self.device_video_clock, NEED, &[]));
                }
            }
            EAT => {
                let (_, sbuf) = items(packet.get(20..)?).find(|(kind, _)| *kind == SBUF)?;
                out.audio = Some(sample(sbuf)?.data.to_vec());
            }
            // Properties, time bases, rates and released clocks: nothing we
            // have to act on.
            _ => {}
        }
        Some(())
    }

    /// What to send to end the session: stop the sound, then the picture.
    /// The phone answers with SYNC STOP for each clock.
    pub fn stop(&mut self) -> Vec<Vec<u8>> {
        self.stopping = true;
        let audio_clock = if self.device_audio_clock != 0 { self.device_audio_clock } else { EMPTY_CLOCK };
        vec![asyn(audio_clock, HPA0, &[]), asyn(EMPTY_CLOCK, HPD0, &[])]
    }
}

/// A four-letter code as text, for messages.
fn name(code: u32) -> String {
    String::from_utf8_lossy(&code.to_be_bytes()).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! fixture {
        ($name:literal) => {
            include_bytes!(concat!("../fixtures/quicktime/", $name)).as_slice()
        };
    }

    fn handle(session: &mut Session, packet: &[u8]) -> Output {
        session.handle(packet).expect("packet handled")
    }

    #[test]
    fn answers_ping() {
        let ping_in = [16, 0, 0, 0, b'g', b'n', b'i', b'p', 0, 0, 0, 0, 1, 0, 0, 0];
        let out = handle(&mut Session::new((1920, 1200)), &ping_in);
        assert_eq!(out.send, vec![ping_in.to_vec()]);
    }

    #[test]
    fn describes_display_and_sound_as_quicktime_does() {
        assert_eq!(hpd1(true, true, 1920, 1200), fixture!("asyn-hpd1"));
        assert_eq!(hpa1(0x1_1453_92f0), fixture!("asyn-hpa1"));
    }

    #[test]
    fn answers_audio_clock_with_display_and_sound_requests() {
        let packet = fixture!("cwpa-request1");
        let out = handle(&mut Session::new((1920, 1200)), packet);
        assert_eq!(out.send.len(), 3);
        assert_eq!(u32_at(&out.send[0], 16), Some(HPD1));
        // The reply carries the request's correlation id.
        assert_eq!(&out.send[1][4..8], b"ylpr");
        assert_eq!(&out.send[1][8..16], &packet[20..28]);
        assert_eq!(u32_at(&out.send[2], 16), Some(HPA1));
        assert_eq!(u64_at(&out.send[2], 8), u64_at(packet, 28));
    }

    #[test]
    fn replies_match_quicktime() {
        for (request, expected) in [
            (fixture!("afmt-request"), fixture!("afmt-reply")),
            (fixture!("og-request"), fixture!("og-reply")),
            (fixture!("skew-request"), fixture!("skew-reply")),
            (fixture!("stop-request"), fixture!("stop-reply")),
        ] {
            assert_eq!(handle(&mut Session::new((1920, 1200)), request).send, vec![expected.to_vec()]);
        }
    }

    #[test]
    fn reads_audio_format() {
        let out = handle(&mut Session::new((1920, 1200)), fixture!("afmt-request"));
        assert_eq!(out.audio_format, Some(AudioFormat { rate: 48000.0, channels: 2, bits: 16 }));
    }

    #[test]
    fn answers_time_with_a_cmtime() {
        let out = handle(&mut Session::new((1920, 1200)), fixture!("time-request1"));
        let answer = &out.send[0];
        assert_eq!(answer.len(), 44);
        assert_eq!(&answer[8..16], &fixture!("time-request1")[20..28]);
        assert_eq!(u32_at(answer, 28), Some(1_000_000_000));
    }

    #[test]
    fn video_clock_gives_format_and_first_need() {
        let mut session = Session::new((1920, 1200));
        let packet = fixture!("cvrp-request");
        let out = handle(&mut session, packet);
        let format = out.video_format.expect("format in CVRP");
        assert!(format.width > 0 && format.height > 0);
        // SPS (type 7) then PPS (type 8).
        assert_eq!(&format.parameter_sets[..4], &START_CODE);
        assert_eq!(format.parameter_sets[4] & 0x1f, 7);
        assert!(format.parameter_sets.windows(5).any(|w| w[..4] == START_CODE && w[4] & 0x1f == 8));
        assert_eq!(out.send.len(), 2);
        assert_eq!(u32_at(&out.send[1], 16), Some(NEED));
        assert_eq!(u64_at(&out.send[1], 8), u64_at(packet, 28));
    }

    #[test]
    fn feed_becomes_annexb_and_asks_for_more() {
        let mut session = Session::new((1920, 1200));
        handle(&mut session, fixture!("cvrp-request"));
        let out = handle(&mut session, fixture!("asyn-feed"));
        let frame = out.video.expect("a picture");
        assert_eq!(&frame.annexb[..4], &START_CODE);
        assert!(frame.annexb.len() > 80_000);
        assert!(frame.pts_ns.is_some());
        if frame.key_frame {
            assert_eq!(frame.annexb[4] & 0x1f, 7);
        }
        assert_eq!(out.send.len(), 1);
        assert_eq!(u32_at(&out.send[0], 16), Some(NEED));
    }

    #[test]
    fn feed_alone_carries_its_format() {
        // The feed dump holds its own format description.
        let out = handle(&mut Session::new((1920, 1200)), fixture!("asyn-feed"));
        assert!(out.video_format.is_some());
        assert!(out.video.is_some());
        // No video clock yet, so no NEED.
        assert!(out.send.is_empty());
    }

    #[test]
    fn eat_gives_pcm() {
        // This dump was saved without its length.
        let body = fixture!("asyn-eat");
        let packet = [&(body.len() as u32 + 4).to_le_bytes()[..], body].concat();
        let out = handle(&mut Session::new((1920, 1200)), &packet);
        let pcm = out.audio.expect("sound");
        assert!(!pcm.is_empty() && pcm.len() % 4 == 0);
    }

    #[test]
    fn stop_messages_match_quicktime() {
        let mut session = Session::new((1920, 1200));
        let stop = session.stop();
        assert_eq!(stop[1], asyn(EMPTY_CLOCK, HPD0, &[]));
        assert_eq!(u32_at(&stop[0], 16), Some(HPA0));
    }

    #[test]
    fn framer_reassembles_and_rejects_garbage() {
        let a = fixture!("cwpa-request1");
        let b = fixture!("asyn-need");
        let stream = [a, b].concat();
        let mut framer = Framer::default();
        // Arrives in awkward pieces.
        for chunk in stream.chunks(7) {
            framer.push(chunk);
        }
        assert_eq!(framer.next_packet().unwrap().as_deref(), Some(a));
        assert_eq!(framer.next_packet().unwrap().as_deref(), Some(b));
        assert_eq!(framer.next_packet().unwrap(), None);

        framer.push(&[3, 0, 0, 0, 0, 0, 0, 0]);
        assert!(framer.next_packet().is_err());
    }

    #[test]
    fn malformed_packets_are_errors_not_panics() {
        let mut session = Session::new((1920, 1200));
        for packet in [fixture!("cvrp-request"), fixture!("asyn-feed"), fixture!("afmt-request")] {
            for cut in [5, 12, 21, 30, 40, packet.len() / 2] {
                let _ = session.handle(&packet[..cut.min(packet.len())]);
            }
        }
        // Truncated inside the samples: the NAL lengths run past the end.
        let mut feed = fixture!("asyn-feed").to_vec();
        feed.truncate(5000);
        let _ = session.handle(&feed);
    }
}
