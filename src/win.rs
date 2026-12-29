use crate::app::{parse_fling, parse_hide_minutes, Stage, StageInfo, Teto};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC,
    GetMonitorInfoW, ReleaseDC, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, HMONITOR,
    MONITORINFO,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, VK_LBUTTON, VK_RBUTTON,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClassNameW, GetCursorPos,
    GetForegroundWindow, GetMessageW, GetWindowRect, LoadCursorW, PostQuitMessage,
    RegisterClassExW, SetTimer, ShowCursor, ShowWindow, TranslateMessage, UpdateLayeredWindow,
    IDC_ARROW, MSG, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WINDOW_EX_STYLE, WM_DESTROY,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

static APP_PTR: AtomicPtr<WinApp> = AtomicPtr::new(null_mut());

pub struct WinStageState {
    dirty: bool,
    visible: bool,
    feeding: bool,
    pointer_pos: (f64, f64),
    quit: bool,
}

impl Stage for WinStageState {
    fn changed(&mut self, _bubble: bool) {
        self.dirty = true;
    }
    fn resized(&mut self) {
        self.dirty = true;
    }
    fn set_visible(&mut self, on: bool) {
        self.visible = on;
        self.dirty = true;
    }
    fn feed_begin(&mut self) {
        if !self.feeding {
            self.feeding = true;
            unsafe {
                ShowCursor(0);
            }
        }
        self.dirty = true;
    }
    fn feed_end(&mut self) {
        if self.feeding {
            self.feeding = false;
            unsafe {
                ShowCursor(1);
            }
        }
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

struct WinApp {
    teto: Teto,
    st: WinStageState,
    hwnd: HWND,
    width: i32,
    height: i32,
    origin: (i32, i32),
    pixmap: Option<Pixmap>,
    memdc: HDC,
    hbitmap: HBITMAP,
    bits: *mut u8,
    bitmap_size: (i32, i32),
    win_left: i32,
    win_top: i32,
    shown: bool,
    covered: bool,
    last_fs_check: Instant,
    was_down: bool,
    next_tick: Instant,
    next_type: Instant,
    next_frame: Instant,
    next_watch: Instant,
    next_greet: Option<Instant>,
    next_chatter: Option<Instant>,
    last_chatter_cfg: String,
    cmds: Receiver<String>,
}

impl WinApp {
    fn ensure_bitmap(&mut self, need_w: i32, need_h: i32) -> bool {
        let cap_w = self
            .bitmap_size
            .0
            .max(need_w.max(480).min(self.width.max(need_w)));
        let cap_h = self.bitmap_size.1.max(need_h.max(self.height.max(1)));
        if self.bitmap_size == (cap_w, cap_h) && !self.hbitmap.is_null() {
            return true;
        }
        unsafe {
            if !self.hbitmap.is_null() {
                DeleteObject(self.hbitmap as HGDIOBJ);
                self.hbitmap = null_mut();
            }
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: cap_w,
                biHeight: -cap_h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            };
            let mut bits: *mut c_void = null_mut();
            let hbmp = CreateDIBSection(self.memdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if hbmp.is_null() {
                return false;
            }
            SelectObject(self.memdc, hbmp as HGDIOBJ);
            self.hbitmap = hbmp;
            self.bits = bits as *mut u8;
            self.bitmap_size = (cap_w, cap_h);
            true
        }
    }

    fn content_boxes(
        &self,
        layout: Option<(f64, f64, f64, f64, bool)>,
    ) -> Vec<(f64, f64, f64, f64)> {
        let t = &self.teto;
        let pad = 110.0;
        let mut boxes = vec![(
            t.bx - pad,
            t.by - pad,
            t.bw() + 2.0 * pad,
            t.bh() + 2.0 * pad,
        )];
        if let Some((x, y, bw, bh, _)) = layout {
            boxes.push((x - 4.0, y - 16.0, bw + 8.0, bh + 34.0));
        }
        let fy = t.floor_y();
        let lift = (fy - t.by).max(0.0);
        let sw = t.bw() * 0.62 * (1.0 - lift / 600.0).max(0.35);
        let sh = sw * 0.22;
        boxes.push((
            t.bx + t.bw() / 2.0 - sw / 2.0 - 4.0,
            fy + t.bh() - 3.0 - sw * 0.11 - 4.0,
            sw + 8.0,
            sh + 8.0,
        ));
        if t.feeding {
            let r = 170.0_f64.max(t.px() * 24.0 + 40.0);
            boxes.push((t.cursor.0 - r, t.cursor.1 - r, 2.0 * r, 2.0 * r));
        }
        boxes
    }

    fn buttons_down() -> bool {
        unsafe {
            let state = GetAsyncKeyState(VK_LBUTTON as i32) | GetAsyncKeyState(VK_RBUTTON as i32);
            (state as u16 & 0x8000) != 0
        }
    }

    fn update_window_visibility(&mut self) {
        let should_show = self.st.visible && !self.teto.hidden && !self.covered;
        if should_show != self.shown {
            self.shown = should_show;
            unsafe {
                if should_show {
                    ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                } else {
                    ShowWindow(self.hwnd, SW_HIDE);
                }
            }
        }
    }

    fn flush_draw(&mut self) {
        self.update_window_visibility();
        if !self.st.dirty {
            return;
        }
        self.st.dirty = false;
        let layout = self.teto.bubble_layout();
        self.teto.bubble_rect = layout.map(|(x, y, bw, bh, _)| (x, y, bw, bh));
        if !self.st.visible || self.teto.hidden || self.covered {
            return;
        }
        let boxes = self.content_boxes(layout);
        if boxes.is_empty() {
            return;
        }
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for &(x, y, w, h) in &boxes {
            min_x = min_x.min(x.floor());
            min_y = min_y.min(y.floor());
            max_x = max_x.max((x + w).ceil());
            max_y = max_y.max((y + h).ceil());
        }
        let sx0 = min_x.max(0.0) as i32;
        let sy0 = min_y.max(0.0) as i32;
        let sx1 = (max_x.min(self.width as f64)) as i32;
        let sy1 = (max_y.min(self.height as f64)) as i32;
        let aw = sx1 - sx0;
        let ah = sy1 - sy0;
        if aw <= 0 || ah <= 0 {
            return;
        }
        if !self.ensure_bitmap(aw, ah) {
            return;
        }
        let (cap_w, cap_h) = self.bitmap_size;
        let need = match &self.pixmap {
            Some(p) => p.width() != cap_w as u32 || p.height() != cap_h as u32,
            None => true,
        };
        if need {
            self.pixmap = Pixmap::new(cap_w as u32, cap_h as u32);
        }
        let Some(pix) = self.pixmap.as_mut() else {
            return;
        };
        let stride = cap_w as usize * 4;
        let row_bytes = aw as usize * 4;
        {
            let data = pix.data_mut();
            for y in 0..ah as usize {
                let s = y * stride;
                data[s..s + row_bytes].fill(0);
            }
        }
        self.teto
            .compose_into(&mut pix.as_mut(), sx0 as f64, sy0 as f64);
        let src = pix.data();
        self.win_left = sx0;
        self.win_top = sy0;
        unsafe {
            if self.bits.is_null() {
                return;
            }
            let dst = std::slice::from_raw_parts_mut(self.bits, stride * cap_h as usize);
            for y in 0..ah as usize {
                let srow = &src[y * stride..y * stride + row_bytes];
                let drow = &mut dst[y * stride..y * stride + row_bytes];
                for (s, d) in srow.chunks_exact(4).zip(drow.chunks_exact_mut(4)) {
                    let v = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
                    let out =
                        (v & 0xFF00_FF00) | ((v & 0x00FF_0000) >> 16) | ((v & 0x0000_00FF) << 16);
                    d.copy_from_slice(&out.to_le_bytes());
                }
            }
            let screen = GetDC(null_mut());
            let pt_dst = POINT {
                x: self.origin.0 + sx0,
                y: self.origin.1 + sy0,
            };
            let size = SIZE { cx: aw, cy: ah };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(
                self.hwnd, screen, &pt_dst, &size, self.memdc, &pt_src, 0, &blend, ULW_ALPHA,
            );
            ReleaseDC(null_mut(), screen);
        }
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
            "quit" => {
                self.st.quit = true;
                unsafe { PostQuitMessage(0) };
            }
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

    fn cursor_stage_pos(&self) -> (f64, f64) {
        unsafe {
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            ((p.x - self.origin.0) as f64, (p.y - self.origin.1) as f64)
        }
    }

    fn poll_feed_input(&mut self) {
        if !self.teto.feeding {
            return;
        }
        let pos = self.cursor_stage_pos();
        self.st.pointer_pos = pos;
        self.teto.cursor = pos;
        unsafe {
            let state = GetAsyncKeyState(VK_LBUTTON as i32) | GetAsyncKeyState(VK_RBUTTON as i32);
            let down = (state as u16 & 0x8000) != 0;
            if down && !self.was_down {
                self.teto.press(&mut self.st, pos.0, pos.1, 1);
            }
            self.was_down = down;
        }
    }

    fn check_fullscreen(&mut self) {
        if self.last_fs_check.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.last_fs_check = Instant::now();
        let full = is_fullscreen_in_front();
        if full != self.covered {
            self.covered = full;
            self.st.dirty = true;
        }
    }

    fn on_pointer_press(&mut self, x: f64, y: f64, button: u32) {
        let was_feeding = self.teto.feeding;
        self.st.pointer_pos = (x, y);
        self.teto.cursor = (x, y);
        let b = self.teto.bubble_rect;
        if self.teto.feeding {
            self.teto.press(&mut self.st, x, y, button);
        } else if let Some((bx, by, bw, bh)) = b {
            if x >= bx && x <= bx + bw && y >= by && y <= by + bh {
                if self.teto.menu {
                    self.teto.menu_press(&mut self.st, x, y, bx, by);
                } else {
                    self.teto.quiet(&mut self.st);
                }
            } else {
                self.teto.press(&mut self.st, x, y, button);
            }
        } else {
            self.teto.press(&mut self.st, x, y, button);
        }
        if !was_feeding && self.teto.feeding {
            self.was_down = true;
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
        if self.st.dirty {
            self.flush_draw();
        }
    }

    fn on_timer(&mut self) {
        while let Ok(cmd) = self.cmds.try_recv() {
            let was_feeding = self.teto.feeding;
            self.handle_cmd(&cmd);
            if !was_feeding && self.teto.feeding {
                self.was_down = Self::buttons_down();
            }
        }
        self.poll_feed_input();
        self.check_fullscreen();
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
            self.next_frame =
                now_i + Duration::from_millis(if active { self.teto.frame_ms } else { 33 });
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

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = APP_PTR.load(Ordering::SeqCst);
    if msg == WM_TIMER {
        if !ptr.is_null() {
            let app = &mut *ptr;
            if app.hwnd.is_null() {
                app.hwnd = hwnd;
            }
            app.on_timer();
        }
        return 0;
    }
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    if !ptr.is_null() {
        let app = &mut *ptr;
        match msg {
            WM_MOUSEMOVE => {
                let x = (lparam & 0xFFFF) as i16 as f64 + app.win_left as f64;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as f64 + app.win_top as f64;
                app.on_pointer_motion(x, y);
                return 0;
            }
            WM_LBUTTONDOWN => {
                SetCapture(hwnd);
                let x = (lparam & 0xFFFF) as i16 as f64 + app.win_left as f64;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as f64 + app.win_top as f64;
                app.on_pointer_press(x, y, 1);
                return 0;
            }
            WM_RBUTTONDOWN => {
                let x = (lparam & 0xFFFF) as i16 as f64 + app.win_left as f64;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as f64 + app.win_top as f64;
                app.on_pointer_press(x, y, 3);
                return 0;
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                ReleaseCapture();
                let x = (lparam & 0xFFFF) as i16 as f64 + app.win_left as f64;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as f64 + app.win_top as f64;
                app.teto.release(&mut app.st, x, y);
                app.st.changed(false);
                app.flush_draw();
                return 0;
            }
            WM_MOUSEWHEEL => {
                app.teto.pet(&mut app.st);
                return 0;
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

struct MonitorData {
    work: Vec<(i32, i32, i32, i32)>,
    primary: usize,
}

unsafe extern "system" fn monitor_proc(
    mon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> i32 {
    let out = &mut *(data as *mut MonitorData);
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(mon, &mut info) != 0 {
        let r = info.rcWork;
        if (info.dwFlags & 1) != 0 {
            out.primary = out.work.len();
        }
        out.work
            .push((r.left, r.top, r.right - r.left, r.bottom - r.top));
    }
    1
}

fn query_monitors() -> MonitorData {
    let mut data = MonitorData {
        work: Vec::new(),
        primary: 0,
    };
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(monitor_proc),
            (&mut data as *mut MonitorData) as LPARAM,
        );
    }
    if data.work.is_empty() {
        data.work.push((0, 0, 1280, 720));
    }
    data
}

fn is_fullscreen_in_front() -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }
        let mut class_buf = [0u16; 64];
        let n = GetClassNameW(hwnd, class_buf.as_mut_ptr(), 64);
        if n > 0 {
            let name = String::from_utf16_lossy(&class_buf[..n as usize]);
            if matches!(
                name.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "SHELLDLL_DefView"
            ) {
                return false;
            }
        }
        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut r) == 0 {
            return false;
        }
        let mon = {
            use windows_sys::Win32::Graphics::Gdi::MonitorFromWindow;
            use windows_sys::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST;
            MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)
        };
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

pub fn run_win(cmds: Receiver<String>) -> Result<(), String> {
    unsafe {
        let hinstance = GetModuleHandleW(null());
        let class_name: Vec<u16> = "MiniTetoWnd\0".encode_utf16().collect();
        let title: Vec<u16> = "mini Teto\0".encode_utf16().collect();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
        let mon = query_monitors();
        let ox = mon.work.iter().map(|w| w.0).min().unwrap_or(0);
        let oy = mon.work.iter().map(|w| w.1).min().unwrap_or(0);
        let right = mon.work.iter().map(|w| w.0 + w.2).max().unwrap_or(1280);
        let bottom = mon.work.iter().map(|w| w.1 + w.3).max().unwrap_or(720);
        let width = (right - ox).max(1);
        let height = (bottom - oy).max(1);
        let rects: Vec<(f64, f64, f64, f64)> = mon
            .work
            .iter()
            .map(|(x, y, w, h)| ((x - ox) as f64, (y - oy) as f64, *w as f64, *h as f64))
            .collect();
        let mut teto = Teto::new();
        teto.update_stage_info(StageInfo {
            rects,
            area: (width as f64, height as f64),
            primary_index: mon.primary,
        });
        teto.go_home();
        let memdc = CreateCompatibleDC(null_mut());
        let now_i = Instant::now();
        let chatter_cfg = teto
            .cfg
            .get("chatter")
            .and_then(|v| v.as_str())
            .unwrap_or("normal")
            .to_string();
        let mut app = Box::new(WinApp {
            teto,
            st: WinStageState {
                dirty: true,
                visible: true,
                feeding: false,
                pointer_pos: (0.0, 0.0),
                quit: false,
            },
            hwnd: null_mut(),
            width,
            height,
            origin: (ox, oy),
            pixmap: None,
            memdc,
            hbitmap: null_mut(),
            bits: null_mut(),
            bitmap_size: (0, 0),
            win_left: 0,
            win_top: 0,
            shown: false,
            covered: false,
            last_fs_check: Instant::now() - Duration::from_secs(2),
            was_down: true,
            next_tick: now_i + Duration::from_millis(125),
            next_type: now_i + Duration::from_millis(38),
            next_frame: now_i + Duration::from_millis(16),
            next_watch: now_i + Duration::from_secs(5),
            next_greet: Some(now_i + Duration::from_millis(2500)),
            next_chatter: reschedule_chatter(&chatter_cfg),
            last_chatter_cfg: chatter_cfg,
            cmds,
        });
        let ex_style: WINDOW_EX_STYLE =
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(
            ex_style,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            ox,
            oy,
            width,
            height,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            return Err("win32: CreateWindowExW failed".into());
        }
        app.hwnd = hwnd;
        let ptr: *mut WinApp = &mut *app;
        APP_PTR.store(ptr, Ordering::SeqCst);
        SetTimer(hwnd, 1, 8, None);
        app.flush_draw();
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP_PTR.store(null_mut(), Ordering::SeqCst);
        if !app.hbitmap.is_null() {
            DeleteObject(app.hbitmap as HGDIOBJ);
        }
        DeleteDC(app.memdc);
        app.teto.save_state();
        let _ = DestroyWindow(hwnd);
        Ok(())
    }
}
