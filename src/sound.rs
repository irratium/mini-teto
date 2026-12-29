use rand::Rng;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

const RATE: usize = 24000;
const BLOCK: usize = 240; // 10 ms
const IDLE_CLOSE: f64 = 12.0;

const NOTES: [(&str, i32); 12] = [
    ("C", 0),
    ("C#", 1),
    ("D", 2),
    ("D#", 3),
    ("E", 4),
    ("F", 5),
    ("F#", 6),
    ("G", 7),
    ("G#", 8),
    ("A", 9),
    ("A#", 10),
    ("B", 11),
];

fn note_hz(name: &str) -> f32 {
    let octave: i32 = name.chars().last().unwrap().to_digit(10).unwrap() as i32;
    let base = &name[..name.len() - 1];
    let semitone = NOTES
        .iter()
        .find(|(n, _)| *n == base)
        .map(|(_, v)| *v)
        .unwrap_or(0);
    440.0 * 2.0_f32.powf((semitone + (octave - 4) * 12 - 9) as f32 / 12.0)
}

fn n(sec: f32) -> usize {
    (RATE as f32 * sec) as usize
}

fn envelope(length: usize, attack: f32, release: f32) -> Vec<f32> {
    let a = n(attack).max(1);
    let r = n(release).max(1);
    let mut out = vec![1.0_f32; length];
    for i in 0..a.min(length) {
        out[i] = i as f32 / a as f32;
    }
    for i in 0..r.min(length) {
        out[length - 1 - i] *= i as f32 / r as f32;
    }
    out
}

fn lowpass(xs: &[f32], a: f32) -> Vec<f32> {
    let mut y = Vec::with_capacity(xs.len());
    let mut acc = 0.0_f32;
    for &v in xs {
        acc += a * (v - acc);
        y.push(acc);
    }
    y
}

fn sweep(f0: f32, f1: f32, sec: f32, square: bool) -> Vec<f32> {
    let count = n(sec);
    let mut out = Vec::with_capacity(count);
    let mut ph = 0.0_f32;
    for i in 0..count {
        let f = f0 + (f1 - f0) * i as f32 / (count.max(2) - 1) as f32;
        ph += 2.0 * PI * f / RATE as f32;
        let s = ph.sin();
        if square {
            out.push(if s >= 0.0 { 0.6 } else { -0.6 });
        } else {
            out.push(s);
        }
    }
    out
}

fn noise(sec: f32) -> Vec<f32> {
    let mut rng = rand::thread_rng();
    (0..n(sec))
        .map(|_| rng.gen_range(-1.0_f32..1.0_f32))
        .collect()
}

fn bell(freq: f32, sec: f32, decay: f32) -> Vec<f32> {
    (0..n(sec))
        .map(|i| {
            let t = i as f32 / RATE as f32;
            (2.0 * PI * freq * t)
                .sin()
                .mul_add(1.0, (2.0 * PI * freq * 2.01 * t).sin() * 0.35)
                * (-decay * t).exp()
                * 0.55
        })
        .collect()
}

fn mixin(dst: &mut [f32], src: &[f32], at: usize, gain: f32) {
    for (i, &v) in src.iter().enumerate() {
        let j = at + i;
        if j < dst.len() {
            dst[j] += v * gain;
        }
    }
}

fn make(name: &str, pitch: f32) -> Option<Vec<f32>> {
    let rng = &mut rand::thread_rng();
    match name {
        "blip" => {
            let f = 520.0 * pitch;
            let raw = sweep(f * 1.08, f * 0.94, 0.045, true);
            let x = lowpass(&raw, 0.35);
            let e = envelope(x.len(), 0.002, 0.02);
            Some(x.iter().zip(e.iter()).map(|(a, b)| a * b * 0.55).collect())
        }
        "pop" => {
            let x = sweep(900.0 * pitch, 320.0 * pitch, 0.06, false);
            let e = envelope(x.len(), 0.001, 0.04);
            Some(x.iter().zip(e.iter()).map(|(a, b)| a * b * 0.5).collect())
        }
        "boing" => {
            let mut out = Vec::with_capacity(n(0.42));
            let mut ph = 0.0_f32;
            for i in 0..n(0.42) {
                let t = i as f32 / RATE as f32;
                let f = 220.0 + 260.0 * (2.0 * PI * 2.6 * t).sin().abs() * (-3.0 * t).exp();
                ph += 2.0 * PI * f / RATE as f32;
                out.push(ph.sin() * (-4.0 * t).exp() * 0.6);
            }
            Some(out)
        }
        "crunch" => {
            let mut out = vec![0.0_f32; n(0.28)];
            for k in 0..5 {
                let raw = noise(0.035);
                let burst = lowpass(&raw, 0.55);
                let e = envelope(burst.len(), 0.001, 0.03);
                let mixed: Vec<f32> = burst.iter().zip(e.iter()).map(|(a, b)| a * b).collect();
                let at = n(0.02 + k as f32 * 0.05 + rng.gen_range(0.0_f32..0.01));
                mixin(&mut out, &mixed, at, 0.7 - k as f32 * 0.1);
            }
            Some(out.into_iter().map(|v| v * 0.6).collect())
        }
        "jingle" => {
            let mut out = vec![0.0_f32; n(0.9)];
            for (i, note) in ["C6", "E6", "G6", "C7"].iter().enumerate() {
                mixin(
                    &mut out,
                    &bell(note_hz(note), 0.5, 7.0),
                    n(0.09 * i as f32),
                    0.8,
                );
            }
            Some(out)
        }
        "chime" => {
            let mut out = vec![0.0_f32; n(0.68)];
            mixin(&mut out, &bell(1318.5, 0.5, 6.0), 0, 1.0);
            mixin(&mut out, &bell(1975.5, 0.55, 6.0), n(0.11), 1.0);
            Some(out.into_iter().map(|v| v * 0.7).collect())
        }
        "open" => {
            let x = sweep(380.0, 980.0, 0.14, false);
            let e = envelope(x.len(), 0.01, 0.08);
            Some(x.iter().zip(e.iter()).map(|(a, b)| a * b * 0.4).collect())
        }
        _ => None,
    }
}

struct VoiceSample {
    data: Vec<f32>,
    sr: f64,
}

static VOICE: OnceLock<VoiceSample> = OnceLock::new();

fn parse_wav_mono(bytes: &[u8]) -> Option<(Vec<f32>, f64)> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    let mut rate = 0u32;
    let mut channels = 0u16;
    let mut bits = 0u16;
    let mut data: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().ok()?) as usize;
        let start = pos + 8;
        let end = start.saturating_add(size).min(bytes.len());
        let body = &bytes[start..end];
        if id == b"fmt " && body.len() >= 16 {
            let format = u16::from_le_bytes(body[0..2].try_into().ok()?);
            channels = u16::from_le_bytes(body[2..4].try_into().ok()?);
            rate = u32::from_le_bytes(body[4..8].try_into().ok()?);
            bits = u16::from_le_bytes(body[14..16].try_into().ok()?);
            if format != 1 || channels == 0 {
                return None;
            }
        } else if id == b"data" {
            data = Some(body);
        }
        pos = end + (size & 1);
    }
    let data = data?;
    if bits != 16 || rate == 0 || channels == 0 {
        return None;
    }
    let ch = channels as usize;
    let frames = data.len() / (2 * ch);
    let mut mono = Vec::with_capacity(frames);
    for frame in 0..frames {
        let mut sum = 0.0_f32;
        for c in 0..ch {
            let i = (frame * ch + c) * 2;
            let v = i16::from_le_bytes([data[i], data[i + 1]]) as f32 / 32768.0;
            sum += v;
        }
        mono.push(sum / ch as f32);
    }
    Some((mono, rate as f64))
}

fn make_seamless_loop(x: &[f32], sr: f64) -> Vec<f32> {
    let n = x.len();
    if n < 8 {
        return x.to_vec();
    }
    let c = ((sr * 0.010) as usize).min(n / 4).max(1);
    let l = n - c;
    let mut y = Vec::with_capacity(l);
    let fade_start = l - c;
    for i in 0..l {
        let orig = x[c + i];
        if i >= fade_start && c > 1 {
            let k = i - fade_start;
            let t = (k as f32 + 1.0) / c as f32;
            let w = t * PI / 2.0;
            let target = x[k.min(c - 1)];
            y.push(orig * w.cos() + target * w.sin());
        } else {
            y.push(orig);
        }
    }
    y
}

fn voice_sample() -> &'static VoiceSample {
    VOICE.get_or_init(|| {
        let bytes: &[u8] = include_bytes!("../assets/teto_repeating_fragment.wav");
        let (mono, sr) = parse_wav_mono(bytes).unwrap_or_else(|| (vec![0.0; 1024], 44100.0));
        let data = make_seamless_loop(&mono, sr);
        VoiceSample { data, sr }
    })
}

fn sample_at(data: &[f32], phase: f64) -> f32 {
    let len = data.len();
    if len == 0 {
        return 0.0;
    }
    let p = phase.rem_euclid(len as f64);
    let i = p.floor() as usize % len;
    let frac = (p - p.floor()) as f32;
    let j = (i + 1) % len;
    data[i] * (1.0 - frac) + data[j] * frac
}

fn voice(freq: f32, sec: f32) -> Vec<f32> {
    let count = n(sec);
    let e = envelope(count, 0.03, 0.12_f32.min(sec / 3.0));
    let mut out = Vec::with_capacity(count);
    let mut ph = 0.0_f32;
    let mut acc = 0.0_f32;
    let mut acc2 = 0.0_f32;
    for i in 0..count {
        let t = i as f32 / RATE as f32;
        let vib = 1.0 + 0.012 * (2.0 * PI * 5.5 * t).sin() * (t / 0.15).min(1.0);
        ph += freq * vib / RATE as f32;
        let saw = 2.0 * (ph % 1.0) - 1.0;
        acc += 0.18 * (saw - acc);
        acc2 += 0.5 * (saw - acc2);
        let onset = (t / 0.04).clamp(0.3, 1.0);
        out.push((acc * 0.7 + acc2 * 0.25) * e[i] * onset * 0.55);
    }
    out
}

pub fn sing(score: &str) -> Vec<f32> {
    let mut out = Vec::new();
    for item in score.split_whitespace() {
        let mut parts = item.splitn(3, ':');
        let note = parts.next().unwrap_or("-");
        let ms = parts.next().unwrap_or("");
        let ms_num: i32 = if ms.is_empty() {
            250
        } else {
            ms.parse().unwrap_or(250)
        };
        let sec = (ms_num as f32 / 1000.0).max(0.05);
        if note == "-" {
            out.extend(std::iter::repeat(0.0_f32).take(n(sec)));
        } else {
            out.extend(voice(note_hz(note), sec));
        }
    }
    out
}

#[cfg(not(windows))]
fn candidates() -> Vec<(&'static str, Vec<String>)> {
    let mut out = Vec::new();
    if which("pw-cat") {
        out.push((
            "pw-cat",
            vec![
                "--playback".into(),
                "--raw".into(),
                "--format".into(),
                "s16".into(),
                "--rate".into(),
                RATE.to_string(),
                "--channels".into(),
                "1".into(),
                "-P".into(),
                "{ media.name = \"mini Teto\" node.name = \"mini-teto\" }".into(),
                "-".into(),
            ],
        ));
    }
    if which("pacat") {
        out.push((
            "pacat",
            vec![
                "--playback".into(),
                "--raw".into(),
                "--format=s16le".into(),
                format!("--rate={RATE}"),
                "--channels=1".into(),
                "--client-name=mini Teto".into(),
                "--stream-name=mini Teto".into(),
                "--latency-msec=40".into(),
            ],
        ));
    }
    if which("aplay") {
        out.push((
            "aplay",
            vec![
                "-q".into(),
                "-t".into(),
                "raw".into(),
                "-f".into(),
                "S16_LE".into(),
                "-r".into(),
                RATE.to_string(),
                "-c".into(),
                "1".into(),
            ],
        ));
    }
    out
}

fn which(name: &str) -> bool {
    if name.contains('/') {
        return std::path::Path::new(name).exists();
    }
    std::env::var_os("PATH")
        .map(|p| {
            std::env::split_paths(&p).any(|dir| {
                let candidate = dir.join(name);
                candidate.is_file()
            })
        })
        .unwrap_or(false)
}

#[cfg(not(windows))]
#[derive(Clone)]
enum Player {
    Command(&'static str, Vec<String>),
}

#[cfg(windows)]
#[derive(Clone)]
enum Player {
    WinAudio,
}

#[cfg(not(windows))]
fn player_command() -> Option<Player> {
    let silence = vec![0u8; RATE / 50 * 2];
    for (name, args) in candidates() {
        let Ok(mut child) = Command::new(name)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(&silence);
        }
        let start = Instant::now();
        let mut ok = false;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    ok = status.success();
                    break;
                }
                Ok(None) => {
                    if start.elapsed() > Duration::from_secs(4) {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
        if ok {
            return Some(Player::Command(name, args));
        }
    }
    None
}

#[cfg(windows)]
fn player_command() -> Option<Player> {
    if win_audio::probe() {
        Some(Player::WinAudio)
    } else {
        None
    }
}

#[cfg(not(windows))]
struct Stream {
    child: Child,
}

#[cfg(not(windows))]
impl Stream {
    fn write(&mut self, data: &[u8]) -> std::io::Result<()> {
        if let Some(stdin) = self.child.stdin.as_mut() {
            stdin.write_all(data)?;
            stdin.flush()
        } else {
            Ok(())
        }
    }
    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
    fn close(mut self) {
        if let Some(stdin) = self.child.stdin.take() {
            drop(stdin);
        }
        let start = Instant::now();
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) if start.elapsed() > Duration::from_secs(1) => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    return;
                }
                Ok(None) => thread::sleep(Duration::from_millis(10)),
                Err(_) => return,
            }
        }
    }
}

#[cfg(windows)]
struct Stream {
    inner: win_audio::WinStream,
}

#[cfg(windows)]
impl Stream {
    fn write(&mut self, data: &[u8]) -> std::io::Result<()> {
        self.inner.write(data)
    }
    fn alive(&mut self) -> bool {
        self.inner.alive()
    }
    fn close(self) {}
}

#[cfg(windows)]
mod win_audio {
    use super::*;
    use std::ffi::c_void;
    use std::ptr;

    type HWAVEOUT = *mut c_void;
    type WAVEOUT = c_void;

    #[repr(C)]
    struct WaveFormatEx {
        format_tag: u16,
        channels: u16,
        samples_per_sec: u32,
        avg_bytes_per_sec: u32,
        block_align: u16,
        bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct WaveHdr {
        lp_data: *mut i8,
        dw_buffer_length: u32,
        dw_bytes_recorded: u32,
        dw_user: usize,
        dw_flags: u32,
        dw_loops: u32,
        lp_next: *mut WaveHdr,
        reserved: usize,
    }

    #[link(name = "winmm")]
    extern "system" {
        fn waveOutOpen(
            phwo: *mut HWAVEOUT,
            u_device_id: u32,
            pwfx: *const WaveFormatEx,
            dw_callback: usize,
            dw_instance: usize,
            fdw_open: u32,
        ) -> u32;
        fn waveOutPrepareHeader(hwo: HWAVEOUT, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutWrite(hwo: HWAVEOUT, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutUnprepareHeader(hwo: HWAVEOUT, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutReset(hwo: HWAVEOUT) -> u32;
        fn waveOutClose(hwo: HWAVEOUT) -> u32;
    }

    const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
    const WHDR_DONE: u32 = 0x0000_0001;
    const WIN_BUFFERS: usize = 4;

    struct WinBuf {
        hdr: Box<WaveHdr>,
        data: Vec<u8>,
        prepared: bool,
        queued: bool,
    }

    impl WinBuf {
        fn new() -> Self {
            Self {
                hdr: Box::new(WaveHdr {
                    lp_data: ptr::null_mut(),
                    dw_buffer_length: 0,
                    dw_bytes_recorded: 0,
                    dw_user: 0,
                    dw_flags: 0,
                    dw_loops: 0,
                    lp_next: ptr::null_mut(),
                    reserved: 0,
                }),
                data: Vec::new(),
                prepared: false,
                queued: false,
            }
        }
    }

    pub struct WinStream {
        hwo: HWAVEOUT,
        bufs: [WinBuf; WIN_BUFFERS],
        next: usize,
    }

    pub fn probe() -> bool {
        let wf = WaveFormatEx {
            format_tag: 1,
            channels: 1,
            samples_per_sec: RATE as u32,
            avg_bytes_per_sec: (RATE * 2) as u32,
            block_align: 2,
            bits_per_sample: 16,
            cb_size: 0,
        };
        let mut hwo: HWAVEOUT = ptr::null_mut();
        let ok = unsafe { waveOutOpen(&mut hwo, WAVE_MAPPER, &wf, 0, 0, 0) == 0 && !hwo.is_null() };
        if !hwo.is_null() {
            unsafe {
                waveOutClose(hwo);
            }
        }
        ok
    }

    impl WinStream {
        pub fn open() -> Option<WinStream> {
            let wf = WaveFormatEx {
                format_tag: 1,
                channels: 1,
                samples_per_sec: RATE as u32,
                avg_bytes_per_sec: (RATE * 2) as u32,
                block_align: 2,
                bits_per_sample: 16,
                cb_size: 0,
            };
            let mut hwo: HWAVEOUT = ptr::null_mut();
            let r = unsafe { waveOutOpen(&mut hwo, WAVE_MAPPER, &wf, 0, 0, 0) };
            if r == 0 && !hwo.is_null() {
                Some(WinStream {
                    hwo,
                    bufs: [WinBuf::new(), WinBuf::new(), WinBuf::new(), WinBuf::new()],
                    next: 0,
                })
            } else {
                None
            }
        }

        pub fn write(&mut self, data: &[u8]) -> std::io::Result<()> {
            if data.is_empty() {
                return Ok(());
            }
            let idx = self.next;
            self.next = (self.next + 1) % WIN_BUFFERS;
            let slot = &mut self.bufs[idx];
            if slot.queued {
                let start = Instant::now();
                loop {
                    let flags = unsafe { (*slot.hdr).dw_flags };
                    if (flags & WHDR_DONE) != 0 {
                        break;
                    }
                    if start.elapsed() > Duration::from_secs(2) {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::TimedOut,
                            "waveOut buffer timeout",
                        ));
                    }
                    thread::sleep(Duration::from_millis(1));
                }
                slot.queued = false;
            }
            unsafe {
                if slot.prepared {
                    waveOutUnprepareHeader(
                        self.hwo,
                        &mut *slot.hdr,
                        std::mem::size_of::<WaveHdr>() as u32,
                    );
                    slot.prepared = false;
                }
                slot.data.clear();
                slot.data.extend_from_slice(data);
                {
                    let h = &mut *slot.hdr;
                    h.lp_data = slot.data.as_mut_ptr() as *mut i8;
                    h.dw_buffer_length = slot.data.len() as u32;
                    h.dw_bytes_recorded = 0;
                    h.dw_user = 0;
                    h.dw_flags = 0;
                    h.dw_loops = 0;
                    h.lp_next = ptr::null_mut();
                    h.reserved = 0;
                }
                if waveOutPrepareHeader(
                    self.hwo,
                    &mut *slot.hdr,
                    std::mem::size_of::<WaveHdr>() as u32,
                ) != 0
                {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::Other,
                        "waveOutPrepareHeader",
                    ));
                }
                slot.prepared = true;
                if waveOutWrite(
                    self.hwo,
                    &mut *slot.hdr,
                    std::mem::size_of::<WaveHdr>() as u32,
                ) != 0
                {
                    waveOutUnprepareHeader(
                        self.hwo,
                        &mut *slot.hdr,
                        std::mem::size_of::<WaveHdr>() as u32,
                    );
                    slot.prepared = false;
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::Other,
                        "waveOutWrite",
                    ));
                }
                slot.queued = true;
            }
            Ok(())
        }

        pub fn alive(&self) -> bool {
            true
        }
    }

    impl Drop for WinStream {
        fn drop(&mut self) {
            unsafe {
                waveOutReset(self.hwo);
                for slot in &mut self.bufs {
                    if slot.prepared {
                        waveOutUnprepareHeader(
                            self.hwo,
                            &mut *slot.hdr,
                            std::mem::size_of::<WaveHdr>() as u32,
                        );
                        slot.prepared = false;
                    }
                }
                waveOutClose(self.hwo);
            }
        }
    }
}

enum Event {
    Fx(String, f64, f64),
    Sing(String, f64),
    Voice(f64),
}

struct Voice {
    data: Vec<f32>,
    pos: usize,
    vol: f64,
    kind: &'static str,
}

pub struct Sound {
    tx: Option<mpsc::Sender<Event>>,
}

impl Sound {
    pub fn new() -> Self {
        #[cfg(test)]
        {
            return Self { tx: None };
        }
        #[cfg(not(test))]
        {
            let (tx, rx) = mpsc::channel::<Event>();
            let enabled = Arc::new(AtomicBool::new(true));
            let enabled_thread = enabled.clone();
            thread::spawn(move || run(rx, enabled_thread));
            Self { tx: Some(tx) }
        }
    }

    pub fn play(&self, name: &str, volume: f64, pitch: f64) {
        if volume > 0.0 {
            if let Some(tx) = &self.tx {
                let _ = tx.send(Event::Fx(name.into(), volume, pitch));
            }
        }
    }

    pub fn sing(&self, score: &str, volume: f64) {
        if volume > 0.0 {
            if let Some(tx) = &self.tx {
                let _ = tx.send(Event::Sing(score.into(), volume));
            }
        }
    }

    pub fn voice_loop(&self, volume: f64) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Event::Voice(volume.max(0.0)));
        }
    }
}

fn render(
    kind: &'static str,
    what: &str,
    pitch: f64,
    cache: &mut HashMap<(String, i64), Vec<f32>>,
) -> Vec<f32> {
    if kind == "sing" {
        return sing(what);
    }
    if what == "crunch" {
        return make(what, pitch as f32).unwrap_or_default();
    }
    let key = (what.to_string(), (pitch * 100.0).round() as i64);
    if let Some(found) = cache.get(&key) {
        return found.clone();
    }
    let made = make(what, pitch as f32).unwrap_or_default();
    cache.insert(key, made.clone());
    made
}

fn open_stream(player: &Player) -> Option<Stream> {
    match player {
        #[cfg(not(windows))]
        Player::Command(name, args) => {
            let child = Command::new(name)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()?;
            #[cfg(target_os = "linux")]
            if let Some(stdin) = child.stdin.as_ref() {
                use std::os::fd::AsFd;
                let _ = rustix::pipe::fcntl_setpipe_size(stdin.as_fd(), 4096);
            }
            Some(Stream { child })
        }
        #[cfg(windows)]
        Player::WinAudio => {
            let inner = win_audio::WinStream::open()?;
            Some(Stream { inner })
        }
    }
}

fn run(rx: mpsc::Receiver<Event>, enabled: Arc<AtomicBool>) {
    let Some(player) = player_command() else {
        enabled.store(false, Ordering::SeqCst);
        return;
    };
    let mut cache: HashMap<(String, i64), Vec<f32>> = HashMap::new();
    let mut failures = 0;
    let mut stream: Option<Stream> = None;
    let mut last_write = Instant::now();
    let mut voices: Vec<Voice> = Vec::new();
    let mut voice_target = 0.0_f64;
    let mut voice_gain = 0.0_f64;
    let mut voice_phase = 0.0_f64;

    loop {
        let voice_active = voice_target > 0.0001 || voice_gain > 0.0001;
        let first = if voices.is_empty() && !voice_active {
            rx.recv_timeout(Duration::from_secs(1)).ok()
        } else {
            rx.try_recv().ok()
        };
        let mut item = first;
        while let Some(event) = item {
            match event {
                Event::Fx(what, vol, pitch) => {
                    let data = render("fx", &what, pitch, &mut cache);
                    if !data.is_empty() {
                        voices.push(Voice {
                            data,
                            pos: 0,
                            vol,
                            kind: "fx",
                        });
                    }
                }
                Event::Sing(score, vol) => {
                    let data = render("sing", &score, 1.0, &mut cache);
                    voices.retain(|v| v.kind != "sing");
                    if !data.is_empty() {
                        voices.push(Voice {
                            data,
                            pos: 0,
                            vol,
                            kind: "sing",
                        });
                    }
                }
                Event::Voice(v) => {
                    voice_target = v;
                }
            }
            item = rx.try_recv().ok();
        }
        let voice_active = voice_target > 0.0001 || voice_gain > 0.0001;
        if voices.is_empty() && !voice_active {
            if let Some(s) = stream.take() {
                if last_write.elapsed().as_secs_f64() > IDLE_CLOSE {
                    s.close();
                } else {
                    stream = Some(s);
                }
            }
            continue;
        }
        let need_open = match stream.as_mut() {
            None => true,
            Some(s) => !s.alive(),
        };
        if need_open {
            if let Some(old) = stream.take() {
                old.close();
            }
            if failures > 5 {
                enabled.store(false, Ordering::SeqCst);
                return;
            }
            match open_stream(&player) {
                Some(s) => stream = Some(s),
                None => {
                    failures += 1;
                    voices.clear();
                    continue;
                }
            }
        }
        let mut block = [0.0_f64; BLOCK];
        for v in &mut voices {
            let end = (v.pos + BLOCK).min(v.data.len());
            if v.pos < end {
                for (i, x) in v.data[v.pos..end].iter().enumerate() {
                    block[i] += *x as f64 * v.vol;
                }
            }
            v.pos += BLOCK;
        }
        voices.retain(|v| v.pos < v.data.len());
        if voice_active {
            let vs = voice_sample();
            let len = vs.data.len() as f64;
            let step = vs.sr / RATE as f64;
            let fade = 1.0 / (0.005 * RATE as f64);
            for slot in &mut block {
                if voice_gain < voice_target {
                    voice_gain = (voice_gain + fade).min(voice_target);
                } else if voice_gain > voice_target {
                    voice_gain = (voice_gain - fade).max(voice_target);
                }
                if voice_gain > 0.0 && len > 0.0 {
                    *slot += sample_at(&vs.data, voice_phase) as f64 * voice_gain;
                }
                voice_phase += step;
                if len > 0.0 && voice_phase >= len {
                    voice_phase %= len;
                }
            }
        }
        let mut bytes = Vec::with_capacity(BLOCK * 2);
        for x in block {
            let s = (x * 32767.0).clamp(-32767.0, 32767.0) as i16;
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        let ok = stream
            .as_mut()
            .map(|s| s.write(&bytes).is_ok())
            .unwrap_or(false);
        if ok {
            last_write = Instant::now();
        } else {
            if let Some(s) = stream.take() {
                s.close();
            }
            voices.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn voice_fragment_is_seamless_and_used_for_singing() {
        let v = voice_sample();
        println!("voice loop {} samples, sr {}", v.data.len(), v.sr);
        assert!(v.data.len() > 1000);
        let rms = (v.data.iter().map(|x| x * x).sum::<f32>() / v.data.len() as f32).sqrt();
        assert!(rms > 0.05);
        let seam = (v.data[v.data.len() - 1] - v.data[0]).abs();
        let typical = v
            .data
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0_f32, f32::max);
        println!("seam step {seam:.4} max step {typical:.4}");
        assert!(seam <= typical + 0.01);
        let song = sing("C4:120 D4:120 -:100");
        let expect = n(0.12) + n(0.12) + n(0.10);
        assert_eq!(song.len(), expect);
        assert!(song.iter().any(|x| x.abs() > 0.01));
        let note = voice(440.0, 0.2);
        assert_eq!(note.len(), n(0.2));
        assert!(note.iter().any(|x| x.abs() > 0.01));
    }
}
