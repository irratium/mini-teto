use crate::gfx::{self, Gfx};
use crate::lines::{self, Song};
use crate::sound::Sound;
use chrono::Timelike;
use rand::seq::SliceRandom;
use rand::Rng;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};
use tiny_skia::{LineCap, LineJoin, Pixmap, PixmapMut, Transform};

pub const ART_W: f64 = 29.0;
pub const ART_H: f64 = 31.0;
pub const FRAMES: [&str; 11] = [
    "idle", "blink", "talk", "happy", "sleep", "shock", "dizzy", "cheer", "wink", "eat", "chew",
];
static EMBEDDED_SPRITES: [(&str, &[u8]); 11] = [
    ("idle", include_bytes!("../sprites/idle.png")),
    ("blink", include_bytes!("../sprites/blink.png")),
    ("talk", include_bytes!("../sprites/talk.png")),
    ("happy", include_bytes!("../sprites/happy.png")),
    ("sleep", include_bytes!("../sprites/sleep.png")),
    ("shock", include_bytes!("../sprites/shock.png")),
    ("dizzy", include_bytes!("../sprites/dizzy.png")),
    ("cheer", include_bytes!("../sprites/cheer.png")),
    ("wink", include_bytes!("../sprites/wink.png")),
    ("eat", include_bytes!("../sprites/eat.png")),
    ("chew", include_bytes!("../sprites/chew.png")),
];

pub const HUNGER_SECONDS: f64 = 3.0 * 3600.0;
pub const FEEDS_TO_FULL: f64 = 3.0;
pub const FLY_HUNGER: f64 = 0.01;
pub const FEED_TIMEOUT: f64 = 45.0;
const MENU_W: f64 = 220.0;
const SLIDER_X: f64 = 100.0;
const SLIDER_END: f64 = 52.0;

pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

fn home_dir() -> PathBuf {
    if let Some(h) = env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(h);
    }
    #[cfg(unix)]
    if let Ok(passwd) = fs::read_to_string("/etc/passwd") {
        let uid = current_uid().to_string();
        for line in passwd.lines() {
            let fields: Vec<&str> = line.split(':').collect();
            if fields.len() >= 6 && fields[2] == uid {
                return PathBuf::from(fields[5]);
            }
        }
    }
    if let Some(h) = env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
        return PathBuf::from(h);
    }
    PathBuf::from(".")
}

pub fn config_dir() -> PathBuf {
    let default_name = "mini-teto";
    #[cfg(windows)]
    {
        let base = env::var_os("APPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(home_dir);
        base.join(default_name)
    }
    #[cfg(not(windows))]
    {
        let base = env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".config"));
        base.join(default_name)
    }
}

pub fn state_dir() -> PathBuf {
    let default_name = "mini-teto";
    #[cfg(windows)]
    {
        let base = env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(home_dir);
        base.join(default_name)
    }
    #[cfg(not(windows))]
    {
        let base = env::var_os("XDG_STATE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".local/state"));
        base.join(default_name)
    }
}

pub fn current_uid() -> u32 {
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                if let Some(first) = rest.split_whitespace().next() {
                    if let Ok(uid) = first.parse::<u32>() {
                        return uid;
                    }
                }
            }
        }
    }
    0
}

pub fn socket_path() -> PathBuf {
    if let Some(custom) = env::var_os("MINI_TETO_SOCKET") {
        return PathBuf::from(custom);
    }
    #[cfg(windows)]
    {
        PathBuf::from("mini-teto-command")
    }
    #[cfg(not(windows))]
    {
        let runtime = env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        runtime.join(format!("mini-teto-{}.sock", current_uid()))
    }
}

pub fn load_json(path: &Path, defaults: Value) -> Value {
    let mut base = match defaults {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    if let Ok(text) = fs::read_to_string(path) {
        if let Ok(Value::Object(src)) = serde_json::from_str::<Value>(&text) {
            for (k, v) in src {
                base.insert(k, v);
            }
        }
    }
    Value::Object(base)
}

pub fn save_json(path: &Path, value: &Value) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|s| s.to_str()).unwrap_or("")
    ));
    if let Ok(mut f) = fs::File::create(&tmp) {
        use std::io::Write;
        let _ = serde_json::to_writer_pretty(&mut f, value);
        let _ = f.flush();
        let _ = fs::rename(&tmp, path);
    }
}

fn user_name() -> String {
    let uid = current_uid().to_string();
    if let Ok(passwd) = fs::read_to_string("/etc/passwd") {
        for line in passwd.lines() {
            let mut fields = line.split(':');
            let _user = fields.next();
            let _pass = fields.next();
            let id = fields.next().unwrap_or("");
            let _gid = fields.next();
            let gecos = fields.next().unwrap_or("");
            if id == uid {
                let first = gecos.split(',').next().unwrap_or("").trim();
                if !first.is_empty() {
                    return first.to_string();
                }
            }
        }
    }
    for key in ["LOGNAME", "USER", "LNAME", "USERNAME"] {
        if let Ok(v) = env::var(key) {
            if !v.is_empty() {
                return v;
            }
        }
    }
    "friend".into()
}

#[cfg(unix)]
pub fn read_battery() -> Option<(i32, String)> {
    for bat in ["BAT0", "BAT1", "battery"] {
        let base = Path::new("/sys/class/power_supply").join(bat);
        if base.join("capacity").exists() {
            let cap = fs::read_to_string(base.join("capacity"))
                .ok()?
                .trim()
                .parse::<i32>()
                .ok()?;
            let status = fs::read_to_string(base.join("status"))
                .unwrap_or_default()
                .trim()
                .to_string();
            return Some((cap, status));
        }
    }
    None
}

#[cfg(unix)]
pub fn read_cpu() -> Option<(u64, u64)> {
    let stat = fs::read_to_string("/proc/stat").ok()?;
    let line = stat.lines().next()?;
    let mut vals = line
        .split_whitespace()
        .skip(1)
        .filter_map(|v| v.parse::<u64>().ok());
    let vals: Vec<u64> = vals.by_ref().collect();
    if vals.len() < 5 {
        return None;
    }
    Some((vals[3] + vals[4], vals.iter().sum()))
}

#[cfg(windows)]
pub fn read_battery() -> Option<(i32, String)> {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
        return None;
    }
    if s.BatteryFlag == 128 || s.BatteryLifePercent > 100 {
        return None;
    }
    let status = if (s.BatteryFlag & 8) != 0 || s.ACLineStatus == 1 {
        "Charging"
    } else {
        "Discharging"
    };
    Some((s.BatteryLifePercent as i32, status.to_string()))
}

#[cfg(windows)]
pub fn read_cpu() -> Option<(u64, u64)> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    let mut idle: FILETIME = unsafe { std::mem::zeroed() };
    let mut kernel: FILETIME = unsafe { std::mem::zeroed() };
    let mut user: FILETIME = unsafe { std::mem::zeroed() };
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return None;
    }
    let n = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    Some((n(idle), n(kernel) + n(user)))
}

pub struct StageInfo {
    pub rects: Vec<(f64, f64, f64, f64)>,
    pub area: (f64, f64),
    pub primary_index: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Home,
    Held,
    Fly,
    Rest,
    Walk,
    Chase,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuAction {
    Volume,
    Voice,
    Feed,
    Chat,
    Sing,
    Bigger,
    Smaller,
    Side,
    Lang,
    Hide,
    Quit,
}

pub trait Stage {
    fn changed(&mut self, bubble: bool);
    fn resized(&mut self);
    fn set_visible(&mut self, on: bool);
    fn feed_begin(&mut self);
    fn feed_end(&mut self);
    fn pointer(&self) -> (f64, f64);
    fn quit(&mut self) {}
    #[allow(dead_code)]
    fn take_quit(&mut self) -> bool {
        false
    }
}

pub struct Teto {
    pub cfg: Value,
    pub state: Value,
    pub sound: Sound,
    pub name: String,
    pub gfx: Gfx,
    pub sprites: HashMap<String, Pixmap>,

    pub bx: f64,
    pub by: f64,
    pub vx: f64,
    pub vy: f64,
    pub phase: Phase,
    pub facing: f64,
    pub impact: f64,
    pub squash: f64,
    pub squash_t: Option<f64>,
    pub sway: f64,
    pub drag_vx: f64,
    pub trail: Vec<(f64, f64, f64)>,
    pub grab_off: (f64, f64),
    pub press_at: Option<(f64, f64)>,
    pub moved: bool,
    pub rest_until: f64,

    pub mood: String,
    pub mood_until: f64,
    pub petting_until: f64,
    pub pokes: i32,
    pub last_poke: f64,
    pub last_touch: f64,
    pub text: String,
    pub shown: usize,
    pub sticky: bool,
    pub voice: bool,
    pub voice_loop_vol: f32,
    pub hush_at: f64,
    pub menu: bool,
    pub menu_hover: i32,
    pub hidden: bool,
    pub hide_until: f64,
    pub hide_gen: u64,
    pub pending_sounds: Vec<(f64, String, f64, f64)>,
    pub last_tick_frame: String,
    pub last_tick_bob: f64,
    pub tick: i32,
    pub music_status: String,
    pub music_artist: String,
    pub music_title: String,
    pub last_track: String,
    pub last_music_line: f64,
    pub warned_low: bool,
    pub was_status: String,
    pub last_hot: f64,
    pub hot_ticks: i32,
    pub cpu_prev: Option<(u64, u64)>,
    pub booted: bool,

    pub feeding: bool,
    pub cursor: (f64, f64),
    pub next_hop: f64,
    pub next_beg: f64,
    pub feed_until: f64,
    pub last_hunger_say: f64,
    pub vol_drag: bool,
    pub last_frame: f64,
    pub frame_ms: u64,
    pub n_logic: u64,
    pub n_draw: u64,

    pub song_bag: Vec<usize>,
    pub last_song: Option<usize>,
    pub bags: HashMap<String, Vec<usize>>,
    pub lasts: HashMap<String, usize>,
    pub lines: HashMap<&'static str, HashMap<&'static str, &'static [&'static str]>>,

    pub stage_rects: Vec<(f64, f64, f64, f64)>,
    pub stage_area: (f64, f64),
    pub stage_primary: usize,
    pub bubble_rect: Option<(f64, f64, f64, f64)>,

    #[cfg(target_os = "linux")]
    music_rx: Option<mpsc::Receiver<(String, String, String)>>,
}

impl Teto {
    pub fn new() -> Self {
        let cfg = load_json(
            &config_dir().join("config.json"),
            json!({
                "scale": 4,
                "side": "right",
                "lang": "auto",
                "voice": true,
                "sounds": true,
                "volume": 0.6,
                "chatter": "normal",
                "monitor": -1,
                "x11_managed": false
            }),
        );
        let mut state = load_json(
            &state_dir().join("state.json"),
            json!({"love": 0, "sat": 1.0, "sat_at": now()}),
        );
        if let Some(m) = state.as_object_mut() {
            m.remove("bread_day");
            m.remove("bread_box");
        }
        let mut sprites = HashMap::new();
        let skin = config_dir().join("skin");
        for name in FRAMES {
            let custom = skin.join(format!("{name}.png"));
            if custom.exists() {
                if let Ok(data) = fs::read(&custom) {
                    if let Ok(pix) = Pixmap::decode_png(&data) {
                        sprites.insert(name.to_string(), pix);
                    }
                }
                continue;
            }
            if let Some((_, bytes)) = EMBEDDED_SPRITES.iter().find(|(k, _)| *k == name) {
                if let Ok(pix) = Pixmap::decode_png(bytes) {
                    sprites.insert(name.to_string(), pix);
                }
            }
        }
        if !sprites.contains_key("idle") {
            eprintln!("mini-teto: sprites missing");
            std::process::exit(1);
        }
        let mut t = Self {
            cfg,
            state,
            sound: Sound::new(),
            name: user_name(),
            gfx: Gfx::new(1.0),
            sprites,
            bx: 0.0,
            by: 0.0,
            vx: 0.0,
            vy: 0.0,
            phase: Phase::Home,
            facing: 1.0,
            impact: 0.0,
            squash: 1.0,
            squash_t: None,
            sway: 0.0,
            drag_vx: 0.0,
            trail: Vec::new(),
            grab_off: (0.0, 0.0),
            press_at: None,
            moved: false,
            rest_until: 0.0,
            mood: "idle".into(),
            mood_until: 0.0,
            petting_until: 0.0,
            pokes: 0,
            last_poke: 0.0,
            last_touch: now(),
            text: String::new(),
            shown: 0,
            sticky: false,
            voice: true,
            voice_loop_vol: 0.0,
            hush_at: 0.0,
            menu: false,
            menu_hover: -1,
            hidden: false,
            hide_until: 0.0,
            hide_gen: 0,
            pending_sounds: Vec::new(),
            last_tick_frame: String::new(),
            last_tick_bob: f64::NAN,
            tick: 0,
            music_status: String::new(),
            music_artist: String::new(),
            music_title: String::new(),
            last_track: String::new(),
            last_music_line: 0.0,
            warned_low: false,
            was_status: String::new(),
            last_hot: 0.0,
            hot_ticks: 0,
            cpu_prev: None,
            booted: false,
            feeding: false,
            cursor: (0.0, 0.0),
            next_hop: 0.0,
            next_beg: 0.0,
            feed_until: 0.0,
            last_hunger_say: 0.0,
            vol_drag: false,
            last_frame: 0.0,
            frame_ms: 16,
            n_logic: 0,
            n_draw: 0,
            song_bag: Vec::new(),
            last_song: None,
            bags: HashMap::new(),
            lasts: HashMap::new(),
            lines: lines::lines(),
            stage_rects: vec![(0.0, 0.0, 1280.0, 720.0)],
            stage_area: (1280.0, 720.0),
            stage_primary: 0,
            bubble_rect: None,
            #[cfg(target_os = "linux")]
            music_rx: start_music_watch(),
        };
        if let Some(rate) = t.max_refresh_rate() {
            let ms = ((1_000_000.0 / rate) as i64).clamp(6, 16) as u64;
            t.frame_ms = ms;
        }
        t
    }

    fn max_refresh_rate(&self) -> Option<f64> {
        None
    }

    pub fn update_stage_info(&mut self, info: StageInfo) {
        self.stage_rects = info.rects;
        self.stage_area = info.area;
        self.stage_primary = info.primary_index;
    }

    pub fn lang(&self) -> &'static str {
        let want = self
            .cfg
            .get("lang")
            .and_then(|v| v.as_str())
            .unwrap_or("auto");
        if want == "ru" {
            return "ru";
        }
        if want == "en" {
            return "en";
        }
        let loc = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|k| env::var(k).ok().filter(|v| !v.is_empty()))
            .unwrap_or_default()
            .to_lowercase();
        if loc.starts_with("ru") || loc.starts_with("uk") || loc.starts_with("be") {
            "ru"
        } else {
            "en"
        }
    }

    pub fn px(&self) -> f64 {
        self.cfg
            .get("scale")
            .and_then(|v| v.as_i64())
            .unwrap_or(4)
            .clamp(2, 9) as f64
    }
    pub fn bw(&self) -> f64 {
        ART_W * self.px()
    }
    pub fn bh(&self) -> f64 {
        ART_H * self.px()
    }
    pub fn mon(&self) -> i32 {
        self.cfg
            .get("monitor")
            .and_then(|v| v.as_i64())
            .unwrap_or(-1) as i32
    }
    pub fn side(&self) -> String {
        self.cfg
            .get("side")
            .and_then(|v| v.as_str())
            .unwrap_or("right")
            .to_string()
    }
    pub fn volume_cfg(&self) -> f64 {
        self.cfg
            .get("volume")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.6)
    }
    pub fn voices_on(&self) -> bool {
        self.cfg
            .get("voice")
            .and_then(|v| v.as_bool())
            .unwrap_or(true)
    }
    pub fn sounds_on(&self) -> bool {
        self.cfg
            .get("sounds")
            .and_then(|v| v.as_bool())
            .unwrap_or(true)
    }

    pub fn save(&self) {
        save_json(&config_dir().join("config.json"), &self.cfg);
    }
    pub fn save_state(&self) {
        save_json(&state_dir().join("state.json"), &self.state);
    }

    fn state_f(&self, key: &str, default: f64) -> f64 {
        self.state
            .get(key)
            .and_then(|v| v.as_f64())
            .unwrap_or(default)
    }
    fn state_i(&self, key: &str, default: i64) -> i64 {
        self.state
            .get(key)
            .and_then(|v| v.as_i64())
            .unwrap_or(default)
    }
    fn state_set(&mut self, key: &str, value: Value) {
        if let Some(m) = self.state.as_object_mut() {
            m.insert(key.to_string(), value);
        }
    }
    fn state_set_f(&mut self, key: &str, value: f64) {
        self.state_set(key, json!(value));
    }

    pub fn satiety(&self) -> f64 {
        let at = self.state_f("sat_at", now());
        let drained = (now() - at) / HUNGER_SECONDS;
        (self.state_f("sat", 1.0) - drained).clamp(0.0, 1.0)
    }

    pub fn vol(&self, k: f64) -> f64 {
        if self.sounds_on() {
            self.volume_cfg() * k
        } else {
            0.0
        }
    }

    pub fn play(&self, name: &str, pitch: f64, k: f64) {
        self.sound.play(name, self.vol(k), pitch);
    }

    fn rect_index(&self, cx: f64) -> usize {
        if self.stage_rects.is_empty() {
            return 0;
        }
        let mut best = 0usize;
        let mut best_gap = f64::INFINITY;
        for (i, (x, _, w, _)) in self.stage_rects.iter().enumerate() {
            let gap = if *x <= cx && cx < *x + *w {
                0.0
            } else {
                (cx - *x).abs().min((cx - (*x + *w)).abs())
            };
            if gap < best_gap {
                best_gap = gap;
                best = i;
            }
        }
        best
    }

    pub fn index_at(&self, cx: f64) -> usize {
        self.rect_index(cx)
    }

    pub fn floor_at(&self, cx: f64) -> f64 {
        let i = self.rect_index(cx);
        let r = self
            .stage_rects
            .get(i)
            .copied()
            .unwrap_or((0.0, 0.0, 1280.0, 720.0));
        r.1 + r.3
    }

    pub fn floor_y(&self) -> f64 {
        self.floor_at(self.bx + self.bw() / 2.0) - self.bh() - 2.0
    }

    pub fn fits(&self, x: f64, y: f64) -> bool {
        let mut got = 0.0;
        for (rx, ry, rw, rh) in &self.stage_rects {
            let ix = (x + self.bw()).min(rx + rw) - x.max(*rx);
            let iy = (y + self.bh()).min(ry + rh) - y.max(*ry);
            if ix > 0.0 && iy > 0.0 {
                got += ix * iy;
            }
        }
        got >= self.bw() * self.bh() - 1.0
    }

    fn home_index(&self) -> usize {
        let n = self.stage_rects.len().max(1);
        let idx = self.mon();
        if idx >= 0 && (idx as usize) < n {
            return idx as usize;
        }
        self.stage_primary.min(n - 1)
    }

    pub fn monitor_rect(&self) -> (f64, f64, f64, f64) {
        let i = self.home_index();
        self.stage_rects
            .get(i)
            .copied()
            .unwrap_or((0.0, 0.0, 1280.0, 720.0))
    }

    pub fn home_x(&self) -> f64 {
        let (x, _, w, _) = self.monitor_rect();
        if self.side() == "right" {
            x + w - self.bw() - 24.0
        } else {
            x + 24.0
        }
    }

    pub fn go_home(&mut self) {
        self.bx = self.home_x();
        self.by = self.floor_y();
        self.phase = Phase::Home;
        self.facing = if self.side() == "right" { 1.0 } else { -1.0 };
    }

    fn pick_line(&mut self, concrete: &str, key: &str) -> &'static str {
        let pool: &'static [&'static str] = self
            .lines
            .get(concrete)
            .and_then(|m| m.get(key))
            .copied()
            .unwrap_or(&[]);
        if pool.is_empty() {
            return "";
        }
        if pool.len() < 5 {
            return pool[rand::thread_rng().gen_range(0..pool.len())];
        }
        let id = format!("{concrete}:{key}");
        if !self.bags.contains_key(&id) || self.bags[&id].is_empty() {
            let mut bag: Vec<usize> = (0..pool.len()).collect();
            bag.shuffle(&mut rand::thread_rng());
            if let Some(last) = self.lasts.get(&id).copied() {
                if bag.last().copied() == Some(last) && bag.len() > 1 {
                    let n = bag.len();
                    bag.swap(0, n - 1);
                }
            }
            self.bags.insert(id.clone(), bag);
        }
        let bag = self.bags.get_mut(&id).unwrap();
        let idx = bag.pop().unwrap();
        self.lasts.insert(id, idx);
        pool[idx]
    }

    fn fill_line(text: &str, values: &[(&str, String)]) -> String {
        let mut out = text.to_string();
        for (k, v) in values {
            out = out.replace(&format!("{{{k}}}"), v);
        }
        out
    }

    fn say_filled(&mut self, stage: &mut dyn Stage, text: String, sticky: bool, voice: bool) {
        if self.hidden {
            return;
        }
        self.text = text;
        self.shown = 0;
        self.sticky = sticky;
        self.voice = voice;
        self.menu = false;
        self.hush_at = 0.0;
        self.update_voice_loop();
        stage.changed(true);
    }

    pub fn say(&mut self, stage: &mut dyn Stage, text: &str) {
        let line = Self::fill_line(text, &[("name", self.name.clone())]);
        self.say_filled(stage, line, false, true);
    }

    pub fn say_from(&mut self, stage: &mut dyn Stage, key: &str, extra: &[(&str, String)]) {
        let lang = self.lang();
        let line = self.pick_line(lang, key).to_string();
        let mut vals: Vec<(&str, String)> = vec![("name", self.name.clone())];
        vals.extend_from_slice(extra);
        let line = Self::fill_line(&line, &vals);
        self.say_filled(stage, line, false, true);
    }

    pub fn quiet(&mut self, stage: &mut dyn Stage) {
        self.text.clear();
        self.shown = 0;
        self.update_voice_loop();
        stage.changed(true);
    }

    fn update_voice_loop(&mut self) {
        let bubble_visible = self.bubble_layout().is_some();
        let active = bubble_visible
            && self.talking()
            && self.shown > 0
            && self.voice
            && self.voices_on()
            && !self.hidden
            && !self.menu;
        let target = if active { self.vol(0.55) as f32 } else { 0.0 };
        if (target - self.voice_loop_vol).abs() > 0.0005 {
            self.voice_loop_vol = target;
            self.sound.voice_loop(target as f64);
        }
    }

    pub fn on_type(&mut self, stage: &mut dyn Stage) {
        let total = self.text.chars().count();
        if !self.text.is_empty() && self.shown < total {
            self.shown += 1;
            if self.shown >= total && !self.sticky {
                self.hush_at = now() + 1.6 + self.text.split_whitespace().count() as f64 * 0.38;
            }
            self.update_voice_loop();
            stage.changed(true);
        } else if !self.text.is_empty() && self.hush_at > 0.0 && now() > self.hush_at && !self.menu
        {
            self.quiet(stage);
        }
        self.update_voice_loop();
    }

    pub fn talking(&self) -> bool {
        !self.text.is_empty() && self.shown < self.text.chars().count()
    }

    pub fn set_mood(&mut self, stage: &mut dyn Stage, m: &str, sec: f64) {
        self.mood = m.to_string();
        self.mood_until = if sec > 0.0 { now() + sec } else { 0.0 };
        stage.changed(false);
    }

    pub fn settle(&mut self, stage: &mut dyn Stage) {
        if matches!(self.phase, Phase::Held | Phase::Fly | Phase::Chase) {
            return;
        }
        let playing = self.music_status == "Playing";
        let idle_min = (now() - self.last_touch) / 60.0;
        let hour = chrono::Local::now().hour();
        let drowsy = !playing && idle_min > if (1..6).contains(&hour) { 6.0 } else { 20.0 };
        self.mood = if playing {
            "dance".into()
        } else if drowsy {
            "sleep".into()
        } else {
            "idle".into()
        };
        stage.changed(false);
    }

    pub fn touched(&mut self, stage: &mut dyn Stage) -> bool {
        self.last_touch = now();
        if self.mood == "sleep" {
            self.set_mood(stage, "happy", 1.5);
            self.say_from(stage, "wake", &[]);
            return true;
        }
        false
    }

    pub fn frame(&self) -> &'static str {
        let t = self.tick;
        if matches!(self.phase, Phase::Held | Phase::Fly) {
            return "shock";
        }
        if self.phase == Phase::Chase && self.feeding {
            if self.by < self.floor_y() - 4.0 {
                return "cheer";
            }
            return if t % 4 < 2 { "talk" } else { "happy" };
        }
        if self.mood == "dizzy" {
            return "dizzy";
        }
        if self.mood == "sleep" {
            return "sleep";
        }
        if self.mood == "eat" {
            return if t % 6 < 3 { "eat" } else { "chew" };
        }
        if self.mood == "sing" || (self.sticky && !self.text.is_empty()) {
            return if t % 3 != 1 { "talk" } else { "happy" };
        }
        if self.talking() {
            return if t % 2 == 0 { "talk" } else { "idle" };
        }
        if self.mood == "dance" {
            return if t % 8 < 4 { "cheer" } else { "happy" };
        }
        if now() < self.petting_until {
            return if t % 6 < 3 { "wink" } else { "happy" };
        }
        if self.mood == "happy" || self.mood == "shock" {
            return if self.mood == "happy" {
                "happy"
            } else {
                "shock"
            };
        }
        if t % 37 == 0 || t % 37 == 2 {
            "blink"
        } else {
            "idle"
        }
    }

    pub fn bob(&self) -> f64 {
        let t = self.tick as usize;
        let px = self.px();
        if self.mood == "sleep" {
            return [0.0, 0.0, 1.0, 1.0, 1.0, 0.0][t % 6] * px * 0.5;
        }
        if self.mood == "dance" || self.mood == "sing" {
            return [0.0, -2.0, -4.0, -2.0][t % 4] * px * 0.5;
        }
        if self.phase == Phase::Walk
            || (self.phase == Phase::Chase && self.by >= self.floor_y() - 1.0)
        {
            return [0.0, -2.0][t % 2] * px;
        }
        [0.0, 0.0, 0.0, 0.0, -1.0, -1.0, -1.0, -1.0][t % 8] * px * 0.25
    }

    fn target_sway(&self) -> f64 {
        match self.phase {
            Phase::Held => (-self.drag_vx / 45.0).clamp(-28.0, 28.0),
            Phase::Fly => (self.vx / 30.0).clamp(-40.0, 40.0),
            Phase::Chase => (self.vx / 40.0).clamp(-14.0, 14.0),
            _ => {
                if self.mood == "dance" {
                    [(-8.0), 0.0, 8.0, 0.0][((self.tick / 2) % 4) as usize]
                } else if self.mood == "dizzy" {
                    (self.tick as f64 * 0.9).sin() * 6.0
                } else {
                    0.0
                }
            }
        }
    }

    fn flush_music(&mut self, stage: &mut dyn Stage) {
        #[cfg(target_os = "linux")]
        if let Some(rx) = &self.music_rx {
            let mut msgs = Vec::new();
            while let Ok(m) = rx.try_recv() {
                msgs.push(m);
            }
            for (status, artist, title) in msgs {
                self.on_music(stage, status, artist, title);
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = stage;
    }

    fn on_music(&mut self, stage: &mut dyn Stage, status: String, artist: String, title: String) {
        let was = self.music_status.clone();
        self.music_status = status;
        self.music_artist = artist;
        self.music_title = title;
        if self.music_status != was && matches!(self.mood.as_str(), "idle" | "dance" | "sleep") {
            self.settle(stage);
        }
        if !self.booted || self.music_status != "Playing" || self.music_title.is_empty() {
            return;
        }
        if self.music_title == self.last_track {
            return;
        }
        let title = self.music_title.clone();
        self.last_track = title.clone();
        if now() - self.last_music_line < 120.0 || !self.text.is_empty() {
            return;
        }
        self.last_music_line = now();
        let hay = format!("{} {}", self.music_artist, title).to_lowercase();
        let me = ["teto", "テト", "重音", "kasane"]
            .iter()
            .any(|k| hay.contains(k));
        if me || rand::thread_rng().gen_bool(0.45) {
            let artist = if self.music_artist.is_empty() {
                "?".to_string()
            } else {
                self.music_artist.clone()
            };
            let key = if me { "music_teto" } else { "music" };
            self.say_from(stage, key, &[("title", title), ("artist", artist)]);
        }
    }

    pub fn on_tick(&mut self, stage: &mut dyn Stage) {
        self.tick += 1;
        self.flush_music(stage);
        let t = now();
        self.flush_sounds();
        if self.hidden && self.hide_until > 0.0 && t >= self.hide_until {
            self.show_internal(stage);
        }
        if self.mood_until > 0.0 && t > self.mood_until {
            self.mood_until = 0.0;
            self.settle(stage);
        }
        if self.mood == "idle" && self.tick % 240 == 0 {
            self.settle(stage);
            if self.mood == "sleep" {
                self.say_from(stage, "sleepy", &[]);
                if !self.text.is_empty() {
                    self.voice = false;
                    self.update_voice_loop();
                }
            }
        }
        if self.phase == Phase::Rest && t > self.rest_until {
            self.phase = if (self.bx - self.home_x()).abs() > 4.0 {
                Phase::Walk
            } else {
                Phase::Home
            };
        }
        if !self.hidden {
            let frame_now = self.frame().to_string();
            let bob_now = self.bob();
            let effects = matches!(
                self.mood.as_str(),
                "dance" | "sing" | "sleep" | "dizzy" | "eat"
            ) || (self.sticky && !self.text.is_empty())
                || now() < self.petting_until
                || self.feeding;
            let visual_changed = effects
                || frame_now != self.last_tick_frame
                || (bob_now - self.last_tick_bob).abs() > 0.01;
            self.last_tick_frame = frame_now;
            self.last_tick_bob = bob_now;
            if visual_changed {
                stage.changed(false);
            }
        }
    }

    pub fn on_frame(&mut self, stage: &mut dyn Stage) -> bool {
        self.flush_sounds();
        let t = now();
        let dt = if self.last_frame != 0.0 {
            (t - self.last_frame).clamp(0.004, 0.05)
        } else {
            0.016
        };
        self.last_frame = t;
        let moving = matches!(self.phase, Phase::Fly | Phase::Walk | Phase::Chase);
        match self.phase {
            Phase::Fly => {
                self.vy += 2600.0 * dt;
                let sat = (self.satiety() - FLY_HUNGER * dt).max(0.0);
                self.state_set_f("sat", sat);
                self.state_set_f("sat_at", t);
                let inside = self.fits(self.bx, self.by);
                let nx = self.bx + self.vx * dt;
                if !inside || self.fits(nx, self.by) {
                    self.bx = nx;
                } else {
                    self.vx = -self.vx * 0.55;
                    self.play("pop", 0.8, 0.5);
                }
                let ny = self.by + self.vy * dt;
                if self.vy > 0.0 || !inside || self.fits(self.bx, ny) {
                    self.by = ny;
                } else {
                    self.vy = -self.vy * 0.3;
                }
                let w = self.stage_area.0;
                if self.bx < 0.0 {
                    self.bx = 0.0;
                    self.vx = -self.vx * 0.55;
                    self.play("pop", 0.8, 0.5);
                }
                if self.bx > w - self.bw() {
                    self.bx = w - self.bw();
                    self.vx = -self.vx * 0.55;
                    self.play("pop", 0.8, 0.5);
                }
                if self.by < 0.0 {
                    self.by = 0.0;
                    self.vy = -self.vy * 0.4;
                }
                let fy = self.floor_y();
                if self.by >= fy {
                    self.by = fy;
                    self.impact = self.impact.max(self.vy.abs());
                    self.squash_t = Some(t);
                    if self.vy.abs() > 650.0 {
                        self.vy = -self.vy * 0.42;
                        self.vx *= 0.75;
                        let k = 0.9 + rand::thread_rng().gen_range(0.0..0.2);
                        self.play("boing", k, 1.0);
                    } else {
                        self.vy = 0.0;
                        self.vx = 0.0;
                        self.phase = Phase::Rest;
                        let hard = self.impact > 1500.0;
                        self.rest_until = t + if hard { 3.4 } else { 1.4 };
                        self.landed(stage, hard);
                        self.update_voice_loop();
                    }
                }
                if self.vx.abs() > 30.0 {
                    self.facing = if self.vx > 0.0 { 1.0 } else { -1.0 };
                }
            }
            Phase::Walk => {
                let d = self.home_x() - self.bx;
                self.facing = if d > 0.0 { 1.0 } else { -1.0 };
                self.bx += d.signum() * d.abs().min(170.0 * dt);
                self.by = self.floor_y();
                if !self.fits(self.bx, self.by) {
                    self.go_home();
                    self.settle(stage);
                } else if d.abs() < 1.0 {
                    self.go_home();
                    self.settle(stage);
                }
            }
            Phase::Chase => self.chase(stage, dt),
            _ => {}
        }
        let mut sq = 1.0;
        if let Some(st) = self.squash_t {
            let t2 = t - st;
            if t2 < 0.33 {
                sq = 1.0 - 0.18 * (-t2 * 9.0).exp() * (t2 * 30.0).cos();
            } else {
                self.squash_t = None;
            }
        }
        let target = self.target_sway();
        self.sway += (target - self.sway) * 0.25;
        let active = moving
            || self.squash_t.is_some()
            || (self.sway - target).abs() > 0.2
            || sq != self.squash;
        if active {
            self.squash = sq;
            stage.changed(false);
        }
        self.n_logic += 1;
        active
    }

    pub fn greet(&mut self, stage: &mut dyn Stage) {
        self.booted = true;
        let h = chrono::Local::now().hour();
        let part = if h < 5 {
            "greet_night"
        } else if h < 12 {
            "greet_morning"
        } else if h < 18 {
            "greet_day"
        } else if h < 23 {
            "greet_evening"
        } else {
            "greet_night"
        };
        self.say_from(stage, part, &[]);
        self.settle(stage);
    }

    pub fn chatter(&mut self, stage: &mut dyn Stage) {
        if !(!self.text.is_empty()
            || self.menu
            || self.mood == "sleep"
            || self.hidden
            || self.feeding)
        {
            if self.satiety() < 0.35 && rand::thread_rng().gen_bool(0.5) {
                self.say_from(stage, "hungry_hint", &[]);
            } else {
                self.say_from(stage, "chat", &[]);
            }
        }
    }

    pub fn check_hunger(&mut self, stage: &mut dyn Stage) {
        let sat = self.satiety();
        if sat > 0.5 {
            self.last_hunger_say = 0.0;
            return;
        }
        let now = now();
        if now - self.last_hunger_say < 300.0 + sat.clamp(0.0, 0.5) / 0.5 * 1500.0 {
            return;
        }
        if !self.booted
            || !self.text.is_empty()
            || self.menu
            || self.hidden
            || self.feeding
            || self.mood == "sleep"
        {
            return;
        }
        self.last_hunger_say = now;
        self.say_from(
            stage,
            if sat > 0.2 {
                "hungry_1"
            } else if sat > 0.0 {
                "hungry_2"
            } else {
                "starving"
            },
            &[],
        );
        if sat <= 0.2 {
            self.set_mood(stage, "shock", 1.6);
        }
    }

    pub fn schedule_sound(&mut self, delay_ms: f64, name: &str, pitch: f64, k: f64) {
        self.pending_sounds
            .push((now() + delay_ms / 1000.0, name.to_string(), pitch, k));
    }

    pub fn flush_sounds(&mut self) {
        let t = now();
        let mut due = Vec::new();
        let mut keep = Vec::new();
        for item in self.pending_sounds.drain(..) {
            if item.0 <= t {
                due.push(item);
            } else {
                keep.push(item);
            }
        }
        self.pending_sounds = keep;
        for (_, name, pitch, k) in due {
            self.play(&name, pitch, k);
        }
    }

    pub fn on_watch(&mut self, stage: &mut dyn Stage) {
        if let Some((cap, status)) = read_battery() {
            let low = cap <= 15 && status != "Charging";
            if low && !self.warned_low {
                self.warned_low = true;
                self.set_mood(stage, "shock", 2.0);
                self.say_from(stage, "battery_low", &[("n", cap.to_string())]);
            }
            if !low {
                self.warned_low = false;
            }
            if status == "Charging"
                && !self.was_status.is_empty()
                && self.was_status != "Charging"
                && self.booted
            {
                self.say_from(stage, "charging", &[]);
            }
            self.was_status = status;
        }
        if let Some((idle, total)) = read_cpu() {
            if let Some((old_idle, old_total)) = self.cpu_prev {
                let dt = total.saturating_sub(old_total);
                let di = idle.saturating_sub(old_idle);
                let load = if dt > 0 {
                    1.0 - di as f64 / dt as f64
                } else {
                    0.0
                };
                self.hot_ticks = if load > 0.88 { self.hot_ticks + 1 } else { 0 };
                if self.hot_ticks >= 3 && now() - self.last_hot > 600.0 {
                    self.last_hot = now();
                    self.set_mood(stage, "shock", 1.8);
                    let n = (load * 100.0).round_ties_even() as i64;
                    self.say_from(stage, "cpu_hot", &[("n", n.to_string())]);
                }
            }
            self.cpu_prev = Some((idle, total));
        }
    }

    pub fn eat(&mut self, stage: &mut dyn Stage) {
        self.touched(stage);
        self.set_mood(stage, "eat", 4.2);
        self.say_from(stage, "eat", &[]);
        for i in 0..4 {
            self.schedule_sound(900.0 * (i + 1) as f64, "crunch", 1.0, 1.0);
        }
    }

    pub fn sing(&mut self, stage: &mut dyn Stage) {
        self.touched(stage);
        if self.song_bag.is_empty() {
            let mut bag: Vec<usize> = (0..lines::SONGS.len()).collect();
            bag.shuffle(&mut rand::thread_rng());
            if bag.len() > 1 && bag.last().copied() == self.last_song {
                let n = bag.len();
                bag.swap(0, n - 1);
            }
            self.song_bag = bag;
        }
        let last = self.song_bag.pop().unwrap();
        self.last_song = Some(last);
        let song: Song = lines::SONGS[last % lines::SONGS.len()];
        self.say_filled(stage, song.words.to_string(), false, false);
        self.sound.sing(song.score, self.vol(0.8));
        let secs: f64 = song
            .score
            .split_whitespace()
            .map(|item| {
                item.split_once(':')
                    .and_then(|(_, ms)| ms.parse::<f64>().ok())
                    .unwrap_or(250.0)
            })
            .sum::<f64>()
            / 1000.0;
        self.set_mood(stage, "sing", (secs + 0.3).max(2.0));
    }

    pub fn feed(&mut self, stage: &mut dyn Stage) {
        self.touched(stage);
        if self.feeding || matches!(self.phase, Phase::Held | Phase::Fly) {
            return;
        }
        if self.satiety() >= 0.99 {
            self.say_from(stage, "full_refuse", &[]);
            self.set_mood(stage, "happy", 1.6);
            return;
        }
        let now = now();
        self.feeding = true;
        self.phase = Phase::Chase;
        self.mood = "feed".into();
        self.mood_until = 0.0;
        self.vx = 0.0;
        self.vy = 0.0;
        self.next_hop = 0.0;
        self.next_beg = now + 3.0;
        self.feed_until = now + FEED_TIMEOUT;
        self.cursor = stage.pointer();
        stage.feed_begin();
        self.say_from(stage, "feed_start", &[]);
        self.play("open", 1.3, 1.0);
    }

    pub fn end_feed(&mut self, stage: &mut dyn Stage, why: Option<&str>) {
        if !self.feeding {
            return;
        }
        self.feeding = false;
        stage.feed_end();
        self.mood = "idle".into();
        if let Some(key) = why {
            self.say_from(stage, key, &[]);
        }
    }

    pub fn caught(&mut self, stage: &mut dyn Stage) {
        self.end_feed(stage, None);
        let sat = (self.satiety() + 1.0 / FEEDS_TO_FULL).min(1.0);
        self.state_set_f("sat", sat);
        self.state_set_f("sat_at", now());
        self.save_state();
        self.set_mood(stage, "eat", 4.2);
        let full = sat > 0.99;
        self.say_from(stage, if full { "fed_full" } else { "fed_more" }, &[]);
        for i in 0..4 {
            self.schedule_sound(900.0 * (i + 1) as f64, "crunch", 1.0, 1.0);
        }
        if full {
            self.schedule_sound(3700.0, "chime", 1.0, 1.0);
        }
    }

    fn chase(&mut self, stage: &mut dyn Stage, dt: f64) {
        let now = now();
        let fy = self.floor_y();
        let w = self.stage_area.0;
        if self.feeding {
            let (cx, cy) = stage.pointer();
            self.cursor = (cx, cy);
            let dx = cx - self.bw() / 2.0 - self.bx;
            let goal = if dx.abs() < 6.0 {
                0.0
            } else {
                (dx * 7.0).clamp(-520.0, 520.0)
            };
            self.vx += (goal - self.vx) * 0.22;
            if self.vx.abs() > 25.0 {
                self.facing = if self.vx > 0.0 { 1.0 } else { -1.0 };
            }
            if self.by >= fy - 0.5 && now > self.next_hop && cy < self.by + self.bh() * 0.35 {
                let need = (self.by - cy + self.bh() * 0.5).max(40.0);
                self.vy = -(2.0 * 2600.0 * need).sqrt().min(1550.0);
                self.next_hop = now + 0.32;
                let pitch = 1.1 + rand::thread_rng().gen_range(0.0..0.2);
                self.play("pop", pitch, 0.5);
            }
        } else {
            self.vx *= 0.8;
        }
        self.vy += 2600.0 * dt;
        let inside = self.fits(self.bx, self.by);
        let nx = (self.bx + self.vx * dt).min(w - self.bw()).max(0.0);
        if !inside || self.fits(nx, self.by) {
            self.bx = nx;
        } else {
            self.vx = 0.0;
        }
        let ny = self.by + self.vy * dt;
        if self.vy > 0.0 || !inside || self.fits(self.bx, ny) {
            self.by = ny;
        } else {
            self.vy = 0.0;
        }
        if self.by < 0.0 {
            self.by = 0.0;
            self.vy = 0.0;
        }
        if self.by >= fy {
            if self.vy > 500.0 {
                self.squash_t = Some(now);
            }
            self.by = fy;
            self.vy = 0.0;
            if !self.feeding {
                self.phase = Phase::Rest;
                self.rest_until = now + if self.mood == "eat" { 4.4 } else { 1.0 };
                return;
            }
        }
        if !self.feeding {
            return;
        }
        let (cx, cy) = self.cursor;
        if self.bx <= cx
            && cx <= self.bx + self.bw()
            && self.by + self.bh() * 0.1 <= cy
            && cy <= self.by + self.bh() * 0.95
        {
            self.caught(stage);
        } else if now > self.feed_until {
            self.end_feed(stage, Some("feed_timeout"));
        } else if now > self.next_beg && !self.talking() {
            self.next_beg = now + 3.2 + rand::thread_rng().gen_range(0.0..2.0);
            self.say_from(stage, "feed_beg", &[]);
        }
    }

    pub fn hide(&mut self, stage: &mut dyn Stage, minutes: f64) {
        self.end_feed(stage, None);
        self.quiet(stage);
        self.menu = false;
        self.hidden = true;
        self.update_voice_loop();
        self.hide_gen = self.hide_gen.wrapping_add(1);
        let secs = (minutes * 60.0) as i64;
        self.hide_until = now() + secs.max(1) as f64;
        stage.set_visible(false);
    }

    pub fn show_internal(&mut self, stage: &mut dyn Stage) {
        self.hide_gen = self.hide_gen.wrapping_add(1);
        self.hide_until = 0.0;
        if self.hidden {
            self.hidden = false;
            stage.set_visible(true);
            self.say_from(stage, "back", &[]);
        }
    }

    pub fn poke(&mut self, stage: &mut dyn Stage) {
        if self.touched(stage) {
            return;
        }
        let now = now();
        self.pokes = if now - self.last_poke < 2.5 {
            self.pokes + 1
        } else {
            1
        };
        self.last_poke = now;
        let p = 1.0 + self.pokes as f64 * 0.08;
        self.play("pop", p, 1.0);
        if self.pokes >= 5 {
            self.set_mood(stage, "shock", 1.8);
            self.say_from(stage, "poke", &[]);
            self.pokes = 0;
        } else {
            self.set_mood(stage, "happy", 1.2);
            if self.pokes == 1 {
                self.say_from(stage, "click", &[]);
            }
        }
    }

    pub fn pet(&mut self, stage: &mut dyn Stage) {
        self.touched(stage);
        let fresh = now() > self.petting_until;
        self.petting_until = now() + 1.4;
        if fresh && (self.text.is_empty() || self.text.chars().count() > 14) {
            self.say_from(stage, "pet", &[]);
        }
        let love = self.state_i("love", 0) + 1;
        self.state_set("love", json!(love));
        if love % 10 == 0 {
            self.save_state();
        }
        self.set_mood(stage, "happy", 1.6);
    }

    pub fn press(&mut self, stage: &mut dyn Stage, x: f64, y: f64, button: u32) {
        if self.feeding {
            self.end_feed(stage, Some("feed_cancel"));
            return;
        }
        if button == 3 {
            self.toggle_menu(stage);
            return;
        }
        self.press_at = Some((x, y));
        self.grab_off = (x - self.bx, y - self.by);
        self.moved = false;
        self.trail = vec![(x, y, now())];
    }

    pub fn motion(&mut self, stage: &mut dyn Stage, x: f64, y: f64) {
        self.cursor = (x, y);
        if self.press_at.is_none() {
            return;
        }
        let (sx, sy) = self.press_at.unwrap();
        if !self.moved && (x - sx).hypot(y - sy) > 8.0 {
            self.moved = true;
            self.phase = Phase::Held;
            self.menu = false;
            self.touched(stage);
            self.mood = "held".into();
            self.say_from(stage, "held", &[]);
            self.play("open", 1.2, 1.0);
        }
        if !self.moved {
            return;
        }
        let w = self.stage_area.0;
        self.bx = (x - self.grab_off.0).clamp(-self.bw() / 2.0, w - self.bw() / 2.0);
        self.by = (y - self.grab_off.1).clamp(0.0, self.floor_y());
        let now = now();
        self.trail.push((x, y, now));
        self.trail.retain(|(_, _, t)| now - *t < 0.09);
        if self.trail.len() > 1 {
            let a = self.trail[0];
            let b = *self.trail.last().unwrap();
            self.drag_vx = (b.0 - a.0) / (b.2 - a.2).max(0.001);
        }
        stage.changed(false);
    }

    pub fn release(&mut self, stage: &mut dyn Stage, _x: f64, _y: f64) {
        if self.vol_drag {
            self.menu_release(stage);
            return;
        }
        if self.press_at.is_none() {
            return;
        }
        self.press_at = None;
        if self.moved {
            let now = now();
            let s: Vec<(f64, f64, f64)> = self
                .trail
                .iter()
                .copied()
                .filter(|p| now - p.2 < 0.09)
                .collect();
            let mut vx = 0.0;
            let mut vy = 0.0;
            if s.len() > 1 {
                let a = s[0];
                let b = *s.last().unwrap();
                let dt = (b.2 - a.2).max(0.001);
                vx = (b.0 - a.0) / dt;
                vy = (b.1 - a.1) / dt;
            }
            self.vx = vx.clamp(-4000.0, 4000.0);
            self.vy = vy.clamp(-4000.0, 4000.0);
            self.impact = 0.0;
            self.drag_vx = 0.0;
            self.phase = Phase::Fly;
            self.mood = "idle".into();
            self.update_voice_loop();
            if vx.hypot(vy) > 600.0 {
                self.play("boing", 1.0, 1.0);
            }
            return;
        }
        self.poke(stage);
    }

    pub fn fling(&mut self, stage: &mut dyn Stage, vx: f64, vy: f64) {
        if self.phase == Phase::Held {
            return;
        }
        self.vx = vx;
        self.vy = vy;
        self.impact = 0.0;
        self.phase = Phase::Fly;
        self.mood = "idle".into();
        self.update_voice_loop();
        self.play("boing", 1.0, 1.0);
        stage.changed(false);
    }

    fn landed(&mut self, stage: &mut dyn Stage, hard: bool) {
        self.save_state();
        if self.stage_rects.len() > 1 {
            let idx = self.index_at(self.bx + self.bw() / 2.0) as i64;
            if idx != self.mon() as i64 {
                if let Some(m) = self.cfg.as_object_mut() {
                    m.insert("monitor".into(), json!(idx));
                }
                self.save();
            }
        }
        if hard {
            self.set_mood(stage, "dizzy", 3.2);
            self.say_from(stage, "thrown", &[]);
            self.play("boing", 0.7, 1.0);
        } else {
            self.set_mood(stage, "happy", 1.2);
            self.say_from(stage, "dropped", &[]);
        }
    }

    pub fn menu_items(&self) -> Vec<(String, MenuAction)> {
        let lang = self.lang();
        let m = lines::menu(lang);
        let voice_label = if self.voices_on() {
            m["voice_on"]
        } else {
            m["voice_off"]
        };
        let side_label = if self.side() == "right" {
            m["side_left"]
        } else {
            m["side_right"]
        };
        vec![
            (m["volume"].to_string(), MenuAction::Volume),
            (voice_label.to_string(), MenuAction::Voice),
            (m["feed"].to_string(), MenuAction::Feed),
            (m["chat"].to_string(), MenuAction::Chat),
            (m["sing"].to_string(), MenuAction::Sing),
            (m["bigger"].to_string(), MenuAction::Bigger),
            (m["smaller"].to_string(), MenuAction::Smaller),
            (side_label.to_string(), MenuAction::Side),
            (m["lang"].to_string(), MenuAction::Lang),
            (m["hide"].to_string(), MenuAction::Hide),
            (m["quit"].to_string(), MenuAction::Quit),
        ]
    }

    pub fn toggle_menu(&mut self, stage: &mut dyn Stage) {
        self.touched(stage);
        self.menu = !self.menu;
        self.menu_hover = -1;
        if self.menu {
            self.text.clear();
            self.play("pop", 1.4, 1.0);
        }
        self.update_voice_loop();
        stage.changed(true);
    }

    pub fn set_cfg(&mut self, stage: &mut dyn Stage, key: &str, value: Value) {
        if let Some(m) = self.cfg.as_object_mut() {
            m.insert(key.to_string(), value);
        }
        self.save();
        self.update_voice_loop();
        if key == "scale" || key == "side" {
            self.go_home();
            stage.resized();
        }
        stage.changed(true);
    }

    pub fn menu_click(&mut self, stage: &mut dyn Stage, i: usize) {
        let items = self.menu_items();
        if i >= items.len() || items[i].1 == MenuAction::Volume {
            return;
        }
        self.menu = false;
        self.play("pop", 1.2, 1.0);
        match items[i].1 {
            MenuAction::Voice => {
                let v = !self.voices_on();
                self.set_cfg(stage, "voice", json!(v));
            }
            MenuAction::Feed => self.feed(stage),
            MenuAction::Chat => self.say_from(stage, "chat", &[]),
            MenuAction::Sing => self.sing(stage),
            MenuAction::Bigger => {
                let v = (self.px() as i64 + 1).min(9);
                self.set_cfg(stage, "scale", json!(v));
            }
            MenuAction::Smaller => {
                let v = (self.px() as i64 - 1).max(2);
                self.set_cfg(stage, "scale", json!(v));
            }
            MenuAction::Side => {
                let v = if self.side() == "right" {
                    "left"
                } else {
                    "right"
                };
                self.set_cfg(stage, "side", json!(v));
            }
            MenuAction::Lang => {
                let v = if self.lang() == "ru" { "en" } else { "ru" };
                self.set_cfg(stage, "lang", json!(v));
            }
            MenuAction::Hide => self.hide(stage, 60.0),
            MenuAction::Quit => stage.quit(),
            MenuAction::Volume => {}
        }
        stage.changed(true);
    }

    pub fn menu_row_at(&self, _x: f64, y: f64, _bx: f64, by: f64) -> i32 {
        let i = ((y - by - 32.0) / 28.0).floor() as i32;
        let items = self.menu_items();
        if i >= 0 && (i as usize) < items.len() && y - by >= 32.0 {
            i
        } else {
            -1
        }
    }

    pub fn menu_press(&mut self, stage: &mut dyn Stage, x: f64, y: f64, bx: f64, by: f64) {
        let i = self.menu_row_at(x, y, bx, by);
        let items = self.menu_items();
        if i < 0 || i as usize >= items.len() {
            return;
        }
        if items[i as usize].1 == MenuAction::Volume {
            if x >= bx + SLIDER_X - 12.0 {
                self.vol_drag = true;
                self.menu_move(stage, x, bx);
            }
            return;
        }
        self.menu_click(stage, i as usize);
    }

    pub fn menu_move(&mut self, stage: &mut dyn Stage, x: f64, bx: f64) {
        let x0 = bx + SLIDER_X;
        let x1 = bx + MENU_W - SLIDER_END;
        let v = ((((x - x0) / (x1 - x0)).clamp(0.0, 1.0)) * 20.0).round_ties_even() / 20.0;
        if (v - self.volume_cfg()).abs() > f64::EPSILON {
            if let Some(m) = self.cfg.as_object_mut() {
                m.insert("volume".into(), json!(v));
            }
            stage.changed(true);
        }
    }

    pub fn menu_release(&mut self, stage: &mut dyn Stage) {
        if self.vol_drag {
            self.vol_drag = false;
            self.save();
            self.play("pop", 1.2, 1.0);
            stage.changed(true);
        }
    }

    pub fn bubble_size(&mut self) -> (f64, f64) {
        if self.menu {
            return (MENU_W, 34.0 + 28.0 * self.menu_items().len() as f64 + 8.0);
        }
        let res = self.gfx.measure_text(&self.text, 11.0, true, Some(270.0));
        (
            (res.w as f64 + 30.0).clamp(70.0, 300.0),
            res.h as f64 + 24.0,
        )
    }

    pub fn bubble_layout(&mut self) -> Option<(f64, f64, f64, f64, bool)> {
        if (self.text.is_empty() && !self.menu) || self.phase == Phase::Fly {
            return None;
        }
        let (bw, bh) = self.bubble_size();
        let w = self.stage_area.0;
        let frac = if self.side() == "right" { 0.78 } else { 0.22 };
        let x = (self.bx + self.bw() / 2.0 - bw * frac)
            .min(w - bw - 8.0)
            .max(8.0);
        let below = self.by < bh + 60.0;
        let y = if below {
            self.by + self.bh() + 14.0
        } else {
            self.by + self.bob() - bh - 16.0
        };
        Some((x, y, bw, bh, below))
    }

    pub fn paint_baguette(&mut self, pix: &mut PixmapMut, x: f64, y: f64, ref_x: Option<f64>) {
        let side = if ref_x.unwrap_or(x) >= self.bx + self.bw() / 2.0 {
            1.0
        } else {
            -1.0
        };
        let tilt = -0.5 + (self.tick as f64 * 0.7).sin() * 0.06;
        gfx::draw_baguette(pix, x, y, 22.0 * self.px(), side, tilt);
    }

    pub fn paint_pet(&mut self, pix: &mut PixmapMut, x: f64, y: f64) {
        self.n_draw += 1;
        let px = self.px();
        let bw = self.bw();
        let bh = self.bh();
        let t = self.tick;
        let fy = self.floor_y();
        let lift = (fy - self.by).max(0.0);
        let sw = bw * 0.62 * (1.0 - lift / 600.0).max(0.35);
        let tr = Transform::identity()
            .pre_translate((x + bw / 2.0) as f32, (y + bh + lift - 3.0) as f32)
            .pre_scale((sw / 2.0) as f32, (sw * 0.11) as f32);
        let mut cb = tiny_skia::PathBuilder::new();
        cb.push_circle(0.0, 0.0, 1.0);
        if let Some(circle) = cb.finish() {
            gfx::fill_path(
                pix,
                &circle,
                gfx::INK,
                0.25 * (1.0 - lift / 600.0).max(0.2),
                tr,
            );
        }
        let frame = self.frame();
        let yy = y + self.bob();
        let sway = self.sway;
        let phase_held = self.phase == Phase::Held;
        if let Some(surf) = self.sprites.get(frame).or_else(|| self.sprites.get("idle")) {
            self.gfx.draw_sprite(
                pix,
                surf,
                x,
                y,
                bw,
                bh,
                yy,
                phase_held,
                self.facing,
                self.squash,
                sway,
                px,
            );
        }
        if self.mood == "dance" || self.mood == "sing" || (self.sticky && !self.text.is_empty()) {
            for (i, (glyph, col)) in [("♪", gfx::RED), ("♫", gfx::LILAC), ("♬", gfx::SKY)]
                .iter()
                .enumerate()
            {
                let tt = ((t + i as i32 * 6) % 18) as f64 / 18.0;
                let base = if i == 1 { 0.95 } else { 0.05 + i as f64 * 0.4 };
                let gx = x + bw * base + (tt * 6.0 + i as f64).sin() * 6.0;
                let gy = y + bh * 0.15 - tt * 70.0 - 20.0;
                self.gfx.draw_text(
                    pix,
                    glyph,
                    gx,
                    gy,
                    14.0 + i as f64 * 2.0,
                    *col,
                    true,
                    None,
                    Some(gfx::PAPER),
                );
            }
        }
        if self.mood == "sleep" {
            for i in 0..3 {
                let tt = ((t + i * 8) % 24) as f64 / 24.0;
                self.gfx.draw_text(
                    pix,
                    "z",
                    x + bw * 0.7 + tt * 30.0,
                    y + bh * 0.1 - tt * 50.0 - 16.0,
                    11.0 + tt * 8.0,
                    gfx::LILAC,
                    true,
                    None,
                    Some(gfx::PAPER),
                );
            }
        }
        if now() < self.petting_until {
            for i in 0..4 {
                let tt = ((t as f64 * 1.5 + i as f64 * 4.0) % 16.0) / 16.0;
                self.gfx.draw_text(
                    pix,
                    "❤",
                    x + bw * (0.1 + i as f64 * 0.22),
                    y + bh * 0.2 - tt * 60.0 - 16.0,
                    12.0 + (i % 2) as f64 * 5.0,
                    gfx::RED,
                    true,
                    None,
                    Some(gfx::PAPER),
                );
            }
        }
        if self.mood == "dizzy" {
            for i in 0..3 {
                let a = t as f64 * 0.5 + i as f64 * std::f64::consts::TAU / 3.0;
                self.gfx.draw_text(
                    pix,
                    "★",
                    x + bw / 2.0 + a.cos() * bw * 0.42 - 8.0,
                    y + bh * 0.02 + a.sin() * bw * 0.12 - 10.0,
                    13.0,
                    gfx::GOLD,
                    true,
                    None,
                    Some(gfx::INK),
                );
            }
        }
        if self.mood == "eat" {
            for i in 0..4 {
                let tt = ((t + i * 3) % 10) as f64 / 10.0;
                let col = if i % 2 == 0 {
                    (0.725, 0.482, 0.173)
                } else {
                    (0.925, 0.722, 0.384)
                };
                gfx::fill_rect(
                    pix,
                    x + bw * 0.55 + (i as f64 - 1.5) * px * 2.0 + tt * 6.0,
                    y + bh * 0.5 + tt * bh * 0.45,
                    px,
                    px,
                    col,
                    1.0 - tt,
                    Transform::identity(),
                );
            }
        }
    }

    pub fn paint_bubble(
        &mut self,
        pix: &mut PixmapMut,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        tail_x: f64,
        below: bool,
    ) {
        for (dx, dy, col) in [(0.0, 3.0, gfx::INK), (0.0, 0.0, gfx::PAPER)] {
            gfx::fill_rounded(
                pix,
                x + dx,
                y + dy,
                w,
                h,
                14.0,
                col,
                1.0,
                Transform::identity(),
            );
        }
        let tx = (tail_x - 8.0).max(x + 16.0).min(x + w - 30.0);
        let mut b = tiny_skia::PathBuilder::new();
        let (base_y, tip_y) = if below {
            (y, y - 10.0)
        } else {
            (y + h, y + h + 10.0)
        };
        b.move_to(tx as f32, base_y as f32);
        b.line_to((tx + 8.0) as f32, tip_y as f32);
        b.line_to((tx + 16.0) as f32, base_y as f32);
        b.close();
        if let Some(tail) = b.finish() {
            gfx::fill_path(pix, &tail, gfx::PAPER, 1.0, Transform::identity());
            gfx::stroke_path(
                pix,
                &tail,
                gfx::INK,
                1.0,
                2.0,
                LineCap::Butt,
                LineJoin::Miter,
                Transform::identity(),
            );
        }
        gfx::stroke_rounded(
            pix,
            x,
            y,
            w,
            h,
            14.0,
            gfx::INK,
            1.0,
            2.0,
            Transform::identity(),
        );
        gfx::fill_rect(
            pix,
            tx + 1.5,
            if below { y - 1.0 } else { y + h - 3.0 },
            13.0,
            4.0,
            gfx::PAPER,
            1.0,
            Transform::identity(),
        );
        if self.menu {
            let m = lines::menu(self.lang());
            let title = format!("{} · {} ❤", m["title"], self.state_i("love", 0));
            self.gfx.draw_text(
                pix,
                &title,
                x + 14.0,
                y + 9.0,
                10.0,
                gfx::RED,
                true,
                None,
                None,
            );
            let sat = self.satiety();
            let gx = x + w - 14.0 - 58.0;
            let gy = y + 12.0;
            let gw = 58.0;
            gfx::fill_rounded(
                pix,
                gx,
                gy,
                gw,
                9.0,
                4.5,
                gfx::PINK,
                1.0,
                Transform::identity(),
            );
            if sat > 0.01 {
                gfx::fill_rounded(
                    pix,
                    gx,
                    gy,
                    gw * sat.max(9.0 / gw),
                    9.0,
                    4.5,
                    if sat < 0.2 { gfx::RED } else { gfx::GOLD },
                    1.0,
                    Transform::identity(),
                );
            }
            gfx::stroke_rounded(
                pix,
                gx,
                gy,
                gw,
                9.0,
                4.5,
                gfx::INK,
                1.0,
                1.5,
                Transform::identity(),
            );
            gfx::draw_baguette(pix, gx - 27.0, gy + 10.0, 22.0, 1.0, -0.35);
            let items = self.menu_items();
            for (i, (label, act)) in items.iter().enumerate() {
                let ry = y + 32.0 + i as f64 * 28.0;
                if *act == MenuAction::Volume {
                    let vol = self.volume_cfg().clamp(0.0, 1.0);
                    let x0 = x + SLIDER_X;
                    let x1 = x + w - SLIDER_END;
                    let cy = ry + 12.0;
                    self.gfx.draw_text(
                        pix,
                        label,
                        x + 18.0,
                        ry + 3.0,
                        10.5,
                        gfx::INK,
                        true,
                        None,
                        None,
                    );
                    gfx::fill_rounded(
                        pix,
                        x0,
                        cy - 3.0,
                        x1 - x0,
                        6.0,
                        3.0,
                        gfx::PINK,
                        1.0,
                        Transform::identity(),
                    );
                    gfx::fill_rounded(
                        pix,
                        x0,
                        cy - 3.0,
                        ((x1 - x0) * vol).max(6.0),
                        6.0,
                        3.0,
                        gfx::RED,
                        1.0,
                        Transform::identity(),
                    );
                    let mut kb = tiny_skia::PathBuilder::new();
                    kb.push_circle((x0 + (x1 - x0) * vol) as f32, cy as f32, 7.0);
                    if let Some(circle) = kb.finish() {
                        gfx::fill_path(pix, &circle, gfx::PAPER, 1.0, Transform::identity());
                        gfx::stroke_path(
                            pix,
                            &circle,
                            gfx::INK,
                            1.0,
                            2.0,
                            LineCap::Butt,
                            LineJoin::Miter,
                            Transform::identity(),
                        );
                    }
                    let pct = format!("{}%", (vol * 100.0).round() as i32);
                    self.gfx.draw_text(
                        pix,
                        &pct,
                        x + w - 42.0,
                        ry + 3.0,
                        9.5,
                        gfx::INK,
                        true,
                        None,
                        None,
                    );
                    continue;
                }
                if i as i32 == self.menu_hover {
                    gfx::fill_rounded(
                        pix,
                        x + 8.0,
                        ry,
                        w - 16.0,
                        24.0,
                        9.0,
                        gfx::PINK,
                        1.0,
                        Transform::identity(),
                    );
                }
                self.gfx.draw_text(
                    pix,
                    label,
                    x + 18.0,
                    ry + 3.0,
                    10.5,
                    gfx::INK,
                    true,
                    None,
                    None,
                );
            }
        } else {
            let shown: String = self.text.chars().take(self.shown).collect();
            self.gfx.draw_text(
                pix,
                &shown,
                x + 15.0,
                y + 12.0,
                11.0,
                gfx::INK,
                true,
                Some(w - 30.0),
                None,
            );
        }
    }

    pub fn compose_into(&mut self, pix: &mut PixmapMut, ox: f64, oy: f64) {
        self.bubble_rect = None;
        let (bx, by) = (self.bx, self.by);
        self.paint_pet(pix, bx - ox, by - oy);
        if self.feeding {
            let (cx, cy) = self.cursor;
            self.paint_baguette(pix, cx - ox, cy - oy, Some(cx));
        }
        if let Some((x, y, bw, bh, below)) = self.bubble_layout() {
            self.paint_bubble(
                pix,
                x - ox,
                y - oy,
                bw,
                bh,
                bx + self.bw() / 2.0 - ox,
                below,
            );
            self.bubble_rect = Some((x, y, bw, bh));
        }
    }
}

pub fn parse_hide_minutes(arg: &str) -> f64 {
    arg.trim().parse::<f64>().unwrap_or(60.0)
}

pub fn parse_fling(arg: &str) -> (f64, f64) {
    let mut parts = arg.split_whitespace().filter_map(|v| v.parse::<f64>().ok());
    let vx = parts.next().unwrap_or(-1800.0);
    let vy = parts.next().unwrap_or(-1500.0);
    (vx, vy)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Dummy;
    impl Stage for Dummy {
        fn changed(&mut self, _b: bool) {}
        fn resized(&mut self) {}
        fn set_visible(&mut self, _on: bool) {}
        fn feed_begin(&mut self) {}
        fn feed_end(&mut self) {}
        fn pointer(&self) -> (f64, f64) {
            (900.0, 650.0)
        }
        fn quit(&mut self) {}
        fn take_quit(&mut self) -> bool {
            false
        }
    }
    #[test]
    fn drag_paints_and_flings() {
        let mut t = Teto::new();
        let mut st = Dummy;
        t.update_stage_info(StageInfo {
            rects: vec![(0.0, 0.0, 1280.0, 720.0)],
            area: (1280.0, 720.0),
            primary_index: 0,
        });
        t.go_home();
        let (hx, hy) = (t.bx + 20.0, t.by + 30.0);
        t.press(&mut st, hx, hy, 1);
        for i in 1..40 {
            let x = hx - i as f64 * 4.0;
            let y = hy - i as f64 * 3.0;
            t.motion(&mut st, x, y);
            let mut pix = Pixmap::new(1280, 720).unwrap();
            t.compose_into(&mut pix.as_mut(), 0.0, 0.0);
            let _ = t.on_frame(&mut st);
        }
        t.release(&mut st, hx - 160.0, hy - 120.0);
        for _ in 0..180 {
            let _ = t.on_frame(&mut st);
            let mut pix = Pixmap::new(1280, 720).unwrap();
            t.compose_into(&mut pix.as_mut(), 0.0, 0.0);
        }
    }
}

#[cfg(target_os = "linux")]
fn start_music_watch() -> Option<mpsc::Receiver<(String, String, String)>> {
    use zbus::blocking::{Connection, MessageIterator};
    use zbus::zvariant::OwnedValue;
    use zbus::MatchRule;
    let conn = Connection::session().ok()?;
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.freedesktop.DBus.Properties")
        .ok()?
        .member("PropertiesChanged")
        .ok()?
        .path("/org/mpris/MediaPlayer2")
        .ok()?
        .build();
    let iter = MessageIterator::for_match_rule(rule, &conn, Some(64)).ok()?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut players: HashMap<String, (String, String, String)> = HashMap::new();
        for msg in iter.flatten() {
            let Ok((iface, props, _)) =
                msg.body()
                    .deserialize::<(String, HashMap<String, OwnedValue>, Vec<String>)>()
            else {
                continue;
            };
            if iface != "org.mpris.MediaPlayer2.Player" {
                continue;
            }
            let sender = msg
                .header()
                .sender()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let state = {
                let entry = players
                    .entry(sender)
                    .or_insert_with(|| (String::new(), String::new(), String::new()));
                if let Some(v) = props.get("PlaybackStatus") {
                    if let Ok(s) = String::try_from(v.clone()) {
                        entry.0 = s;
                    }
                }
                if let Some(v) = props.get("Metadata") {
                    if let Ok(map) = HashMap::<String, OwnedValue>::try_from(v.clone()) {
                        if let Some(a) = map.get("xesam:artist") {
                            if let Ok(list) = Vec::<String>::try_from(a.clone()) {
                                entry.1 = list.join(", ");
                            } else if let Ok(s) = String::try_from(a.clone()) {
                                entry.1 = s;
                            }
                        }
                        if let Some(t) = map.get("xesam:title") {
                            if let Ok(s) = String::try_from(t.clone()) {
                                entry.2 = s;
                            }
                        }
                    }
                }
                entry.clone()
            };
            if players.len() > 16 {
                if let Some(k) = players.keys().next().cloned() {
                    players.remove(&k);
                }
            }
            if tx.send(state).is_err() {
                break;
            }
        }
    });
    Some(rx)
}

#[cfg(test)]
mod render_tests {
    use super::*;
    #[test]
    fn sprite_visible_with_sway_and_squash() {
        let mut t = Teto::new();
        t.update_stage_info(StageInfo {
            rects: vec![(0.0, 0.0, 1280.0, 720.0)],
            area: (1280.0, 720.0),
            primary_index: 0,
        });
        t.go_home();
        for sway in [0.0, 5.0, 20.0, 40.0, -30.0] {
            t.sway = sway;
            let mut pix = Pixmap::new(1280, 720).unwrap();
            t.paint_pet(&mut pix.as_mut(), t.bx, t.by);
            let n = pix.data().chunks_exact(4).filter(|p| p[3] > 0).count();
            println!("sway {sway}: nonzero alpha pixels {n}");
            assert!(n > 1000, "sprite disappeared at sway {sway}");
        }
        t.squash = 1.3;
        t.facing = -1.0;
        let mut pix = Pixmap::new(1280, 720).unwrap();
        t.paint_pet(&mut pix.as_mut(), t.bx, t.by);
        let n = pix.data().chunks_exact(4).filter(|p| p[3] > 0).count();
        println!("squash/facing: {n}");
        assert!(n > 1000);
    }
}

#[cfg(test)]
mod voice_loop_tests {
    use super::*;
    struct Dummy;
    impl Stage for Dummy {
        fn changed(&mut self, _b: bool) {}
        fn resized(&mut self) {}
        fn set_visible(&mut self, _on: bool) {}
        fn feed_begin(&mut self) {}
        fn feed_end(&mut self) {}
        fn pointer(&self) -> (f64, f64) {
            (900.0, 650.0)
        }
    }
    #[test]
    fn voice_stops_when_bubble_not_drawn() {
        let mut t = Teto::new();
        t.cfg
            .as_object_mut()
            .unwrap()
            .insert("voice".into(), serde_json::json!(true));
        t.update_stage_info(StageInfo {
            rects: vec![(0.0, 0.0, 1280.0, 720.0)],
            area: (1280.0, 720.0),
            primary_index: 0,
        });
        t.go_home();
        let mut st = Dummy;
        t.say_filled(&mut st, "abcdef".into(), false, true);
        t.on_type(&mut st);
        assert!(t.talking());
        assert!(
            t.voice_loop_vol > 0.0,
            "voice should play while typing bubble is drawn"
        );
        t.phase = Phase::Fly;
        t.update_voice_loop();
        assert_eq!(
            t.voice_loop_vol, 0.0,
            "voice must stop when bubble is hidden in flight"
        );
        t.say_filled(&mut st, "abcdef".into(), false, true);
        assert_eq!(
            t.voice_loop_vol, 0.0,
            "no voice when text bubble is not drawn"
        );
        t.phase = Phase::Rest;
        t.update_voice_loop();
        assert_eq!(
            t.voice_loop_vol, 0.0,
            "voice waits until symbols start appearing"
        );
        t.on_type(&mut st);
        assert!(
            t.voice_loop_vol > 0.0,
            "voice resumes when bubble is drawn again"
        );
    }
}

#[cfg(test)]
mod cell_render_tests {
    use super::*;
    #[test]
    fn cell_offset_left_corner() {
        let mut t = Teto::new();
        let rects = vec![(1920.0, 0.0, 2560.0, 1394.0), (0.0, 360.0, 1920.0, 1034.0)];
        t.update_stage_info(StageInfo {
            rects,
            area: (4480.0, 1394.0),
            primary_index: 0,
        });
        t.cfg
            .as_object_mut()
            .unwrap()
            .insert("side".into(), serde_json::json!("left"));
        t.cfg
            .as_object_mut()
            .unwrap()
            .insert("monitor".into(), serde_json::json!(0));
        t.go_home();
        println!("home {} {}", t.bx, t.by);
        let mut pix = Pixmap::new(2560, 1394).unwrap();
        t.compose_into(&mut pix.as_mut(), 1920.0, 0.0);
        let n = pix.data().chunks_exact(4).filter(|p| p[3] > 0).count();
        println!("left-corner cell nonzero alpha pixels {n}");
        assert!(n > 1000);
    }
}

#[cfg(test)]
mod drag_render_tests {
    use super::*;
    struct Dummy;
    impl Stage for Dummy {
        fn changed(&mut self, _b: bool) {}
        fn resized(&mut self) {}
        fn set_visible(&mut self, _on: bool) {}
        fn feed_begin(&mut self) {}
        fn feed_end(&mut self) {}
        fn pointer(&self) -> (f64, f64) {
            (900.0, 650.0)
        }
    }
    #[test]
    fn drag_throw_side_left_never_empty() {
        let mut t = Teto::new();
        for (k, v) in [
            ("side", "left"),
            ("lang", "ru"),
            ("monitor", "0"),
            ("scale", "4"),
        ] {
            t.cfg
                .as_object_mut()
                .unwrap()
                .insert(k.into(), serde_json::json!(v));
        }
        let mut st = Dummy;
        let rects = vec![(1920.0, 0.0, 2560.0, 1394.0), (0.0, 360.0, 1920.0, 1034.0)];
        t.update_stage_info(StageInfo {
            rects,
            area: (4480.0, 1394.0),
            primary_index: 0,
        });
        t.go_home();
        let mut right = Pixmap::new(2560, 1394).unwrap();
        let mut left = Pixmap::new(1920, 1034).unwrap();
        let mut check = |t: &mut Teto, label: &str| {
            right.data_mut().fill(0);
            left.data_mut().fill(0);
            t.compose_into(&mut right.as_mut(), 1920.0, 0.0);
            let nr = right.data().chunks_exact(4).filter(|p| p[3] > 0).count();
            t.compose_into(&mut left.as_mut(), 0.0, 360.0);
            let nl = left.data().chunks_exact(4).filter(|p| p[3] > 0).count();
            println!(
                "{label}: bx {:.1} by {:.1} phase {:?} right {nr} left {nl} text {}",
                t.bx, t.by, t.phase, t.text
            );
            assert!(nr + nl > 200, "empty render at {label}");
        };
        check(&mut t, "start");
        let (hx, hy) = (t.bx + 40.0, t.by + 50.0);
        t.press(&mut st, hx, hy, 1);
        for i in 1..=30 {
            let x = hx - i as f64 * 12.0;
            let y = hy - i as f64 * 4.0;
            t.motion(&mut st, x, y);
            check(&mut t, &format!("drag {i}"));
            let _ = t.on_frame(&mut st);
        }
        t.release(&mut st, hx - 360.0, hy - 120.0);
        for i in 0..180 {
            check(&mut t, &format!("fly {i}"));
            let _ = t.on_frame(&mut st);
        }
    }
}

#[cfg(test)]
mod damage_tests {
    use super::*;
    fn damage(t: &mut Teto) -> Vec<(f64, f64, f64, f64)> {
        let pad = 110.0;
        let mut v = vec![(
            t.bx - pad,
            t.by - pad,
            t.bw() + 2.0 * pad,
            t.bh() + 2.0 * pad,
        )];
        if let Some((x, y, bw, bh, _)) = t.bubble_layout() {
            v.push((x - 4.0, y - 16.0, bw + 8.0, bh + 34.0));
        }
        let fy = t.floor_y();
        let lift = (fy - t.by).max(0.0);
        let sw = t.bw() * 0.62 * (1.0 - lift / 600.0).max(0.35);
        let sh = sw * 0.22;
        v.push((
            t.bx + t.bw() / 2.0 - sw / 2.0 - 4.0,
            fy + t.bh() - 3.0 - sw * 0.11 - 4.0,
            sw + 8.0,
            sh + 8.0,
        ));
        if t.feeding {
            v.push((t.cursor.0 - 170.0, t.cursor.1 - 170.0, 340.0, 340.0));
        }
        v
    }
    fn clear(pix: &mut Pixmap, b: (f64, f64, f64, f64)) {
        let w = pix.width() as i32;
        let h = pix.height() as i32;
        let x0 = (b.0.floor() as i32).max(0);
        let y0 = (b.1.floor() as i32).max(0);
        let x1 = ((b.0 + b.2).ceil() as i32).min(w);
        let y1 = ((b.1 + b.3).ceil() as i32).min(h);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        for y in y0..y1 {
            let s = ((y * w + x0) * 4) as usize;
            let e = ((y * w + x1) * 4) as usize;
            pix.data_mut()[s..e].fill(0);
        }
    }
    #[test]
    fn damage_master_equals_full() {
        let mut t = Teto::new();
        let rects = vec![(0.0, 0.0, 1280.0, 720.0)];
        t.update_stage_info(StageInfo {
            rects,
            area: (1280.0, 720.0),
            primary_index: 0,
        });
        t.go_home();
        let mut master = Pixmap::new(1280, 720).unwrap();
        let mut full = Pixmap::new(1280, 720).unwrap();
        let mut prev: Vec<(f64, f64, f64, f64)> = Vec::new();
        let mut check = |t: &mut Teto, master: &mut Pixmap, label: &str| {
            let cur = damage(t);
            let mut todo = cur.clone();
            todo.extend(prev.iter().copied());
            for b in &todo {
                clear(master, *b);
            }
            t.compose_into(&mut master.as_mut(), 0.0, 0.0);
            full.data_mut().fill(0);
            t.compose_into(&mut full.as_mut(), 0.0, 0.0);
            prev = cur;
            if master.data() != full.data() {
                let diff = master
                    .data()
                    .chunks_exact(4)
                    .zip(full.data().chunks_exact(4))
                    .filter(|(a, b)| a != b)
                    .count();
                let mut bbox = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
                for (i, (a, b)) in master
                    .data()
                    .chunks_exact(4)
                    .zip(full.data().chunks_exact(4))
                    .enumerate()
                {
                    if a != b {
                        let x = (i as i32) % 1280;
                        let y = (i as i32) / 1280;
                        bbox = (bbox.0.min(x), bbox.1.min(y), bbox.2.max(x), bbox.3.max(y));
                    }
                }
                panic!(
                    "{label}: diff pixels {diff} bbox {bbox:?} pet {:.1},{:.1}",
                    t.bx, t.by
                );
            }
        };
        check(&mut t, &mut master, "idle");
        t.press_at = Some((0.0, 0.0)); // dummy
        t.bx += 100.0;
        t.by -= 50.0;
        check(&mut t, &mut master, "moved");
        t.say(
            &mut DummyStage,
            "Привет! Это длинный текст для пузыря, который должен красиво переноситься.",
        );
        t.shown = 25;
        check(&mut t, &mut master, "text");
        for _ in 0..12 {
            t.tick += 1;
            t.bx -= 60.0;
            t.by = (t.by - 70.0).max(5.0);
            check(&mut t, &mut master, "text-move");
        }
        t.toggle_menu(&mut DummyStage);
        check(&mut t, &mut master, "menu");
        t.toggle_menu(&mut DummyStage);
        t.feeding = true;
        t.cursor = (1000.0, 500.0);
        check(&mut t, &mut master, "feed");
        t.cursor = (300.0, 650.0);
        check(&mut t, &mut master, "feed2");
        t.feeding = false;
        t.press_at = None;
        t.say(&mut DummyStage, "x");
        t.shown = 0;
        check(&mut t, &mut master, "clear");
        let mut old = master.data().to_vec();
        master.data_mut().fill(0);
        t.compose_into(&mut master.as_mut(), 0.0, 0.0);
        assert_eq!(old, master.data());
    }
    struct DummyStage;
    impl Stage for DummyStage {
        fn changed(&mut self, _b: bool) {}
        fn resized(&mut self) {}
        fn set_visible(&mut self, _on: bool) {}
        fn feed_begin(&mut self) {}
        fn feed_end(&mut self) {}
        fn pointer(&self) -> (f64, f64) {
            (900.0, 650.0)
        }
    }
}
