use crate::app::{parse_fling, parse_hide_minutes, Stage, StageInfo, Teto};
use calloop::generic::Generic;
use calloop::timer::{TimeoutAction, Timer};
use calloop::{EventLoop, Interest, Mode, PostAction};
use std::os::fd::{AsFd, OwnedFd};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as RandrExt;
use x11rb::protocol::shape::{self, ConnectionExt as ShapeExt};
use x11rb::protocol::xproto::ConnectionExt as XprotoExt;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

pub struct X11StageState {
    dirty: bool,
    visible: bool,
    feeding: bool,
    pointer_pos: (f64, f64),
    quit: bool,
    last_region: Vec<(i16, i16, u16, u16)>,
    resized: bool,
}

impl Stage for X11StageState {
    fn changed(&mut self, _bubble: bool) {
        self.dirty = true;
    }
    fn resized(&mut self) {
        self.resized = true;
        self.dirty = true;
    }
    fn set_visible(&mut self, on: bool) {
        self.visible = on;
        self.last_region.clear();
        self.dirty = true;
    }
    fn feed_begin(&mut self) {
        self.feeding = true;
        self.dirty = true;
    }
    fn feed_end(&mut self) {
        self.feeding = false;
        self.dirty = true;
    }
    fn pointer(&self) -> (f64, f64) {
        self.pointer_pos
    }
    fn quit(&mut self) {
        self.quit = true;
    }
    fn take_quit(&mut self) -> bool {
        self.quit
    }
}

struct X11App {
    teto: Teto,
    st: X11StageState,
    conn: RustConnection,
    win: Window,
    gc: Gcontext,
    width: u16,
    height: u16,
    pixmap: Option<Pixmap>,
    bgra: Vec<u8>,
    has_shape: bool,
    next_tick: Instant,
    next_type: Instant,
    next_frame: Instant,
    next_watch: Instant,
    next_greet: Option<Instant>,
    next_chatter: Option<Instant>,
    last_chatter_cfg: String,
    cmds: Receiver<String>,
}

impl X11App {
    fn apply_input_shape(&mut self) {
        if !self.has_shape {
            return;
        }
        let t = &self.teto;
        let whole = t.press_at.is_some() || t.feeding;
        let mut rects: Vec<(i16, i16, u16, u16)> = Vec::new();
        if self.st.visible && !t.hidden {
            if whole {
                rects.push((0, 0, self.width, self.height));
            } else {
                let push = |v: &mut Vec<(i16, i16, u16, u16)>, x: f64, y: f64, w: f64, h: f64| {
                    v.push((
                        x.round().clamp(-30000.0, 30000.0) as i16,
                        y.round().clamp(-30000.0, 30000.0) as i16,
                        w.round().clamp(1.0, 30000.0) as u16,
                        h.round().clamp(1.0, 30000.0) as u16,
                    ));
                };
                push(&mut rects, t.bx, t.by, t.bw(), t.bh());
                if let Some((x, y, bw, bh)) = t.bubble_rect {
                    push(&mut rects, x, y, bw, bh + 4.0);
                }
            }
        }
        if rects == self.st.last_region {
            return;
        }
        self.st.last_region = rects.clone();
        let xrects: Vec<Rectangle> = rects
            .iter()
            .map(|(x, y, w, h)| Rectangle {
                x: *x,
                y: *y,
                width: *w,
                height: *h,
            })
            .collect();
        let _ = self.conn.shape_rectangles(
            shape::SO::SET,
            shape::SK::INPUT,
            ClipOrdering::UNSORTED,
            self.win,
            0,
            0,
            &xrects,
        );
    }

    fn flush_draw(&mut self) {
        if !self.st.dirty {
            return;
        }
        self.st.dirty = false;
        let layout = self.teto.bubble_layout();
        self.teto.bubble_rect = layout.map(|(x, y, bw, bh, _)| (x, y, bw, bh));
        self.apply_input_shape();
        let visible = self.st.visible && !self.teto.hidden;
        if !visible {
            return;
        }
        let w = self.width as u32;
        let h = self.height as u32;
        let need = match &self.pixmap {
            Some(p) => p.width() != w || p.height() != h,
            None => true,
        };
        if need {
            self.pixmap = Pixmap::new(w, h);
            self.bgra.resize((w * h * 4) as usize, 0);
        }
        let Some(pix) = self.pixmap.as_mut() else {
            return;
        };
        pix.data_mut().fill(0);
        self.teto.compose_into(&mut pix.as_mut(), 0.0, 0.0);
        let src = pix.data();
        let dst = &mut self.bgra;
        if dst.len() != src.len() {
            dst.resize(src.len(), 0);
        }
        for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        let _ = self.conn.put_image(
            ImageFormat::Z_PIXMAP,
            self.win,
            self.gc,
            self.width,
            self.height,
            0,
            0,
            0,
            32,
            dst,
        );
        let _ = self.conn.flush();
    }

    fn handle_cmd(&mut self, cmd: &str) {
        let (name, arg) = cmd.split_once(' ').unwrap_or((cmd, ""));
        let known = matches!(
            name,
            "say"
                | "sing"
                | "feed"
                | "eat"
                | "hide"
                | "show"
                | "poke"
                | "menu"
                | "home"
                | "quit"
                | "fling"
        );
        match name {
            "say" => self
                .teto
                .say(&mut self.st, if arg.is_empty() { "!" } else { arg }),
            "sing" => self.teto.sing(&mut self.st),
            "feed" => self.teto.feed(&mut self.st),
            "eat" => self.teto.eat(&mut self.st),
            "hide" => {
                let m = parse_hide_minutes(arg);
                self.teto.hide(&mut self.st, m);
            }
            "show" => self.teto.show_internal(&mut self.st),
            "poke" => self.teto.poke(&mut self.st),
            "menu" => self.teto.toggle_menu(&mut self.st),
            "home" => self.teto.go_home(),
            "quit" => self.st.quit = true,
            "fling" => {
                let (vx, vy) = parse_fling(arg);
                self.teto.fling(&mut self.st, vx, vy);
            }
            _ => {}
        }
        if known {
            self.st.changed(true);
        }
    }

    fn on_pointer_press(&mut self, x: f64, y: f64, button: u8) {
        if button == 4 || button == 5 {
            self.teto.pet(&mut self.st);
            return;
        }
        let gbutton = if button == 3 { 3 } else { 1 };
        let b = self.teto.bubble_rect;
        if self.teto.feeding {
            self.teto.press(&mut self.st, x, y, gbutton);
        } else if let Some((bx, by, bw, bh)) = b {
            if x >= bx && x <= bx + bw && y >= by && y <= by + bh {
                if self.teto.menu {
                    self.teto.menu_press(&mut self.st, x, y, bx, by);
                } else {
                    self.teto.quiet(&mut self.st);
                }
            } else {
                self.teto.press(&mut self.st, x, y, gbutton);
            }
        } else {
            self.teto.press(&mut self.st, x, y, gbutton);
        }
        self.st.dirty = true;
        self.flush_draw();
    }

    fn on_pointer_motion(&mut self, x: f64, y: f64) {
        self.st.pointer_pos = (x, y);
        let b = self.teto.bubble_rect;
        if self.teto.vol_drag {
            if let Some((bx, _, _, _)) = b {
                self.teto.menu_move(&mut self.st, x, bx);
            }
        } else if self.teto.menu {
            if let Some((bx, by, bw, bh)) = b {
                if x >= bx && x <= bx + bw && y >= by && y <= by + bh {
                    let row = self.teto.menu_row_at(x, y, bx, by);
                    if row != self.teto.menu_hover {
                        self.teto.menu_hover = row;
                        self.st.changed(true);
                    }
                }
            }
        }
        self.teto.motion(&mut self.st, x, y);
    }

    fn on_pointer_release(&mut self, x: f64, y: f64) {
        self.teto.release(&mut self.st, x, y);
        self.st.changed(false);
    }

    fn on_timer(&mut self) -> Duration {
        while let Ok(cmd) = self.cmds.try_recv() {
            self.handle_cmd(&cmd);
        }
        let now_i = Instant::now();
        if now_i >= self.next_tick {
            self.next_tick = now_i + Duration::from_millis(125);
            self.teto.on_tick(&mut self.st);
        }
        if now_i >= self.next_type {
            self.next_type = now_i + Duration::from_millis(38);
            self.teto.on_type(&mut self.st);
        }
        if now_i >= self.next_frame {
            let active = self.teto.on_frame(&mut self.st);
            let ms = if active { self.teto.frame_ms } else { 33 };
            self.next_frame = now_i + Duration::from_millis(ms);
        }
        if now_i >= self.next_watch {
            self.next_watch = now_i + Duration::from_secs(5);
            self.teto.check_hunger(&mut self.st);
            self.teto.on_watch(&mut self.st);
        }
        if let Some(g) = self.next_greet {
            if now_i >= g {
                self.next_greet = None;
                self.teto.greet(&mut self.st);
            }
        }
        let chatter_cfg = self
            .teto
            .cfg
            .get("chatter")
            .and_then(|v| v.as_str())
            .unwrap_or("normal")
            .to_string();
        if chatter_cfg != self.last_chatter_cfg {
            self.last_chatter_cfg = chatter_cfg.clone();
            self.next_chatter = reschedule_chatter(&chatter_cfg);
        }
        if let Some(c) = self.next_chatter {
            if now_i >= c {
                self.teto.chatter(&mut self.st);
                self.next_chatter = reschedule_chatter(&chatter_cfg);
            }
        }
        self.flush_draw();
        let _ = self.conn.flush();
        let mut next = self
            .next_frame
            .min(self.next_tick)
            .min(self.next_type)
            .min(self.next_watch);
        if let Some(g) = self.next_greet {
            next = next.min(g);
        }
        if let Some(c) = self.next_chatter {
            next = next.min(c);
        }
        next.checked_duration_since(now_i)
            .unwrap_or(Duration::from_millis(1))
            .max(Duration::from_millis(1))
    }

    fn handle_event(&mut self, ev: Event) {
        match ev {
            Event::ButtonPress(e) => {
                self.on_pointer_press(e.event_x as f64, e.event_y as f64, e.detail);
            }
            Event::ButtonRelease(e) => {
                if e.detail != 4 && e.detail != 5 {
                    self.on_pointer_release(e.event_x as f64, e.event_y as f64);
                }
            }
            Event::MotionNotify(e) => {
                self.on_pointer_motion(e.event_x as f64, e.event_y as f64);
            }
            Event::Expose(e) => {
                if e.count == 0 {
                    self.st.changed(true);
                }
            }
            Event::DestroyNotify(_) => {
                self.st.quit = true;
            }
            _ => {}
        }
    }
}

fn reschedule_chatter(cfg: &str) -> Option<Instant> {
    let minutes = match cfg {
        "quiet" => 0.0,
        "chatty" => 3.0,
        "normal" => 9.0,
        _ => 9.0,
    };
    if minutes <= 0.0 {
        None
    } else {
        Some(
            Instant::now()
                + Duration::from_secs_f64(minutes * 60.0 + rand::random::<f64>() * 120.0),
        )
    }
}

fn find_argb_visual(conn: &RustConnection, screen: usize) -> Option<(u8, Visualid, Colormap)> {
    let setup = conn.setup();
    let scr = &setup.roots[screen];
    for d in &scr.allowed_depths {
        if d.depth == 32 {
            for v in &d.visuals {
                if v.class == VisualClass::TRUE_COLOR {
                    let cm = conn.generate_id().ok()?;
                    let _ = conn.create_colormap(ColormapAlloc::NONE, cm, scr.root, v.visual_id);
                    return Some((32, v.visual_id, cm));
                }
            }
        }
    }
    None
}

fn query_rects(
    conn: &RustConnection,
    screen: usize,
    root: Window,
) -> (Vec<(f64, f64, f64, f64)>, usize, (i32, i32)) {
    let scr = &conn.setup().roots[screen];
    let mut rects: Vec<(i32, i32, i32, i32)> = Vec::new();
    let mut primary = 0usize;
    if conn
        .randr_query_version(1, 5)
        .ok()
        .and_then(|c| c.reply().ok())
        .is_some()
    {
        if let Some(reply) = conn
            .randr_get_monitors(root, true)
            .ok()
            .and_then(|c| c.reply().ok())
        {
            for (i, m) in reply.monitors.iter().enumerate() {
                rects.push((m.x as i32, m.y as i32, m.width as i32, m.height as i32));
                if m.primary {
                    primary = i;
                }
            }
        }
    }
    if rects.is_empty() {
        rects.push((
            0,
            0,
            scr.width_in_pixels as i32,
            scr.height_in_pixels as i32,
        ));
    }
    let ox = rects.iter().map(|r| r.0).min().unwrap_or(0);
    let oy = rects.iter().map(|r| r.1).min().unwrap_or(0);
    let out = rects
        .iter()
        .map(|(x, y, w, h)| ((x - ox) as f64, (y - oy) as f64, *w as f64, *h as f64))
        .collect();
    (out, primary, (ox, oy))
}

pub fn run_x11(cmds: Receiver<String>) -> Result<(), String> {
    let (conn, screen) = RustConnection::connect(None).map_err(|e| format!("x11: {e}"))?;
    let root = conn.setup().roots[screen].root;
    let (argb_depth, visual, cmap) =
        find_argb_visual(&conn, screen).ok_or("x11: no ARGB visual")?;
    let (rects, primary, origin) = query_rects(&conn, screen, root);
    let width = rects
        .iter()
        .map(|r| r.0 + r.2)
        .fold(0.0_f64, f64::max)
        .ceil()
        .max(1.0) as u16;
    let height = rects
        .iter()
        .map(|r| r.1 + r.3)
        .fold(0.0_f64, f64::max)
        .ceil()
        .max(1.0) as u16;
    let mut teto = Teto::new();
    teto.update_stage_info(StageInfo {
        rects: rects.clone(),
        area: (width as f64, height as f64),
        primary_index: primary,
    });
    teto.go_home();
    let win = conn.generate_id().map_err(|e| e.to_string())?;
    let gc = conn.generate_id().map_err(|e| e.to_string())?;
    let event_mask = EventMask::EXPOSURE
        | EventMask::BUTTON_PRESS
        | EventMask::BUTTON_RELEASE
        | EventMask::POINTER_MOTION
        | EventMask::STRUCTURE_NOTIFY;
    let aux = CreateWindowAux::new()
        .background_pixel(0)
        .border_pixel(0)
        .override_redirect(1)
        .colormap(cmap)
        .event_mask(event_mask);
    conn.create_window(
        argb_depth,
        win,
        root,
        origin.0 as i16,
        origin.1 as i16,
        width,
        height,
        0,
        WindowClass::INPUT_OUTPUT,
        visual,
        &aux,
    )
    .map_err(|e| e.to_string())?;
    conn.create_gc(gc, win, &CreateGCAux::new())
        .map_err(|e| e.to_string())?;
    let title = b"mini Teto";
    let _ = conn.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        title,
    );
    let has_shape = conn
        .shape_query_version()
        .ok()
        .and_then(|c| c.reply().ok())
        .is_some();
    conn.map_window(win).map_err(|e| e.to_string())?;
    conn.flush().map_err(|e| e.to_string())?;
    let now_i = Instant::now();
    let chatter_cfg = teto
        .cfg
        .get("chatter")
        .and_then(|v| v.as_str())
        .unwrap_or("normal")
        .to_string();
    let mut app = X11App {
        teto,
        st: X11StageState {
            dirty: true,
            visible: true,
            feeding: false,
            pointer_pos: (0.0, 0.0),
            quit: false,
            last_region: Vec::new(),
            resized: false,
        },
        conn,
        win,
        gc,
        width,
        height,
        pixmap: None,
        bgra: Vec::new(),
        has_shape,
        next_tick: now_i + Duration::from_millis(125),
        next_type: now_i + Duration::from_millis(38),
        next_frame: now_i + Duration::from_millis(16),
        next_watch: now_i + Duration::from_secs(5),
        next_greet: Some(now_i + Duration::from_millis(2500)),
        next_chatter: reschedule_chatter(&chatter_cfg),
        last_chatter_cfg: chatter_cfg,
        cmds,
    };
    let mut event_loop: EventLoop<X11App> = EventLoop::try_new().map_err(|e| e.to_string())?;
    let handle = event_loop.handle();
    let fd: OwnedFd = app
        .conn
        .stream()
        .as_fd()
        .try_clone_to_owned()
        .map_err(|e| e.to_string())?;
    handle
        .insert_source(
            Generic::new(fd, Interest::READ, Mode::Level),
            |_, _, app: &mut X11App| {
                loop {
                    match app.conn.poll_for_event() {
                        Ok(Some(ev)) => app.handle_event(ev),
                        Ok(None) => break,
                        Err(_) => {
                            app.st.quit = true;
                            break;
                        }
                    }
                }
                let _ = app.conn.flush();
                Ok(PostAction::Continue)
            },
        )
        .map_err(|e| format!("x11 source: {e}"))?;
    handle
        .insert_source(
            Timer::from_duration(Duration::from_millis(8)),
            |_, _, app: &mut X11App| {
                let d = app.on_timer();
                TimeoutAction::ToDuration(d)
            },
        )
        .map_err(|e| format!("timer: {e}"))?;
    while !app.st.quit {
        event_loop
            .dispatch(None, &mut app)
            .map_err(|e| format!("x11 dispatch: {e}"))?;
        let _ = app.conn.flush();
    }
    app.teto.save_state();
    Ok(())
}
