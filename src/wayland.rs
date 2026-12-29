use crate::app::{now, Phase, Stage, StageInfo, Teto};
use crate::app::{parse_fling, parse_hide_minutes};
use calloop::timer::{TimeoutAction, Timer};
use calloop::{EventLoop, LoopHandle};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::registry_handlers;
use smithay_client_toolkit::seat::pointer::{
    CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer,
};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_pointer::WlPointer;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, QueueHandle};

const SCRATCH_CAP_PIXELS: u64 = 2_000_000;

#[derive(Clone, PartialEq, Debug)]
enum RegionKey {
    None,
    Whole,
    Rects(Vec<(i32, i32, i32, i32)>),
}

struct WayCell {
    layer: LayerSurface,
    output: Option<WlOutput>,
    mon_geom: (i32, i32, i32, i32),
    scale: i32,
    w: i32,
    h: i32,
    ox: f64,
    oy: f64,
    rk: RegionKey,
    force_redraw: bool,
    slot_ready: [bool; 2],
    slot_full: [bool; 2],
    slot_pending: [Vec<(f64, f64, f64, f64)>; 2],
    buffers: [Option<Buffer>; 2],
    buf_next: usize,
}

impl WayCell {
    fn invalidate_slots(&mut self) {
        self.slot_ready = [false, false];
        self.slot_full = [false, false];
        self.slot_pending = [Vec::new(), Vec::new()];
    }
}

pub struct WaylandStage {
    registry_state: RegistryState,
    compositor_state: CompositorState,
    shm: Shm,
    output_state: OutputState,
    seat_state: SeatState,
    layer_shell: LayerShell,
    pool: SlotPool,
    cells: Vec<WayCell>,
    cursor_surface: Option<WlSurface>,
    pointer: Option<ThemedPointer>,
    conn: Connection,
    stage_w: i32,
    stage_h: i32,
    pointer_pos: (f64, f64),
    dirty: bool,
    visible: bool,
    feeding: bool,
    quit: bool,
    last_boxes: Vec<(f64, f64, f64, f64)>,
    scratch: Option<Pixmap>,
    pool_reused: bool,
}

impl Stage for WaylandStage {
    fn changed(&mut self, _bubble: bool) {
        self.dirty = true;
    }
    fn resized(&mut self) {
        for cell in &mut self.cells {
            cell.force_redraw = true;
            cell.invalidate_slots();
        }
        self.dirty = true;
    }
    fn set_visible(&mut self, on: bool) {
        self.visible = on;
        self.dirty = true;
    }
    fn feed_begin(&mut self) {
        self.feeding = true;
        if let Some(p) = &self.pointer {
            let _ = p.hide_cursor();
        }
        self.dirty = true;
    }
    fn feed_end(&mut self) {
        self.feeding = false;
        if let Some(p) = &self.pointer {
            let _ = p.set_cursor(&self.conn, CursorIcon::Default);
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

pub struct WaylandApp {
    pub teto: Teto,
    stage: WaylandStage,
    next_tick: Instant,
    next_type: Instant,
    next_frame: Instant,
    next_watch: Instant,
    next_trim: Instant,
    next_greet: Option<Instant>,
    next_chatter: Option<Instant>,
    cmds: Receiver<String>,
    last_chatter_cfg: String,
}

impl WaylandApp {
    fn sync_stage(&mut self) {
        let mut rects = Vec::new();
        for cell in &self.stage.cells {
            if cell.w > 0 && cell.h > 0 {
                rects.push((cell.ox, cell.oy, cell.w as f64, cell.h as f64));
            } else {
                rects.push((0.0, 0.0, 1280.0, 720.0));
            }
        }
        if rects.is_empty() {
            rects.push((0.0, 0.0, 1280.0, 720.0));
        }
        let area = (
            if self.stage.stage_w > 0 {
                self.stage.stage_w as f64
            } else {
                1280.0
            },
            if self.stage.stage_h > 0 {
                self.stage.stage_h as f64
            } else {
                720.0
            },
        );
        self.teto.update_stage_info(StageInfo {
            rects,
            area,
            primary_index: 0,
        });
    }

    fn recompute_layout(&mut self) {
        let mut placed: Vec<(usize, f64, f64)> = Vec::new();
        for (i, c) in self.stage.cells.iter().enumerate() {
            if c.w > 0 && c.h > 0 {
                let (gx, gy, gw, gh) = c.mon_geom;
                let px = gx as f64 + ((gw - c.w) / 2) as f64;
                let py = gy as f64 + (gh - c.h) as f64;
                placed.push((i, px, py));
            }
        }
        if placed.is_empty() {
            return;
        }
        let ux = placed.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let uy = placed.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
        let mut sw = 0.0_f64;
        let mut sh = 0.0_f64;
        for (i, px, py) in placed {
            let c = &mut self.stage.cells[i];
            c.ox = px - ux;
            c.oy = py - uy;
            sw = sw.max(c.ox + c.w as f64);
            sh = sh.max(c.oy + c.h as f64);
        }
        self.stage.stage_w = sw as i32;
        self.stage.stage_h = sh as i32;
    }

    fn create_layers(&mut self, qh: &QueueHandle<Self>) -> Result<(), String> {
        let outputs = self.stage.output_state.outputs();
        let mut specs: Vec<(Option<WlOutput>, (i32, i32, i32, i32), i32)> = Vec::new();
        for output in outputs {
            let info = self.stage.output_state.info(&output);
            if let Some(info) = info {
                let (gx, gy) = info.logical_position.unwrap_or((0, 0));
                let (gw, gh) = info.logical_size.unwrap_or((1280, 720));
                let scale = info.scale_factor.max(1);
                specs.push((Some(output), (gx, gy, gw, gh), scale));
            } else {
                specs.push((Some(output), (0, 0, 1280, 720), 1));
            }
        }
        if specs.is_empty() {
            specs.push((None, (0, 0, 1920, 1080), 1));
        }
        let mut cells = Vec::new();
        for (output, geom, scale) in specs {
            let surface = self.stage.compositor_state.create_surface(qh);
            let layer = self.stage.layer_shell.create_layer_surface(
                qh,
                surface,
                Layer::Top,
                Some("mini-teto"),
                output.as_ref(),
            );
            layer.set_anchor(Anchor::LEFT | Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            layer.set_size(0, 0);
            layer.commit();
            cells.push(WayCell {
                layer,
                output,
                mon_geom: geom,
                scale,
                w: 0,
                h: 0,
                ox: 0.0,
                oy: 0.0,
                rk: RegionKey::None,
                force_redraw: true,
                slot_ready: [false, false],
                slot_full: [false, false],
                slot_pending: [Vec::new(), Vec::new()],
                buffers: [None, None],
                buf_next: 0,
            });
        }
        self.stage.cells = cells;
        Ok(())
    }

    fn cell_index_for_surface(&self, surface: &WlSurface) -> Option<usize> {
        self.stage
            .cells
            .iter()
            .position(|c| c.layer.wl_surface() == surface)
    }

    fn flush_draw(&mut self) {
        if !self.stage.dirty {
            return;
        }
        self.stage.dirty = false;
        self.sync_stage();
        let visible = self.stage.visible && !self.teto.hidden;
        let layout = if visible {
            self.teto.bubble_layout()
        } else {
            None
        };
        self.teto.bubble_rect = layout.map(|(x, y, bw, bh, _)| (x, y, bw, bh));
        let current_boxes = if visible {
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
                boxes.push((t.cursor.0 - 170.0, t.cursor.1 - 170.0, 340.0, 340.0));
            }
            boxes
        } else {
            Vec::new()
        };
        let mut todo_raw = current_boxes.clone();
        todo_raw.extend(self.stage.last_boxes.iter().copied());
        let todo = dedup_boxes(&todo_raw);
        self.stage.last_boxes = current_boxes.clone();
        let whole_global = visible && (self.teto.press_at.is_some() || self.teto.feeding);

        let WaylandApp { teto, stage, .. } = self;
        let WaylandStage {
            cells,
            pool,
            compositor_state,
            scratch,
            pool_reused,
            ..
        } = stage;
        let mut skipped = false;
        for cell in cells.iter_mut() {
            let (w, h, ox, oy) = (
                cell.w,
                cell.h,
                cell.ox.round() as i32,
                cell.oy.round() as i32,
            );
            if w <= 0 || h <= 0 {
                continue;
            }
            let cell_rect = (ox as f64, oy as f64, w as f64, h as f64);
            add_pending_boxes(
                &mut cell.slot_pending[0],
                &mut cell.slot_full[0],
                &todo,
                cell_rect,
            );
            add_pending_boxes(
                &mut cell.slot_pending[1],
                &mut cell.slot_full[1],
                &todo,
                cell_rect,
            );
            let target_slot = cell.buf_next;
            let visual = cell.force_redraw
                || !cell.slot_ready[target_slot]
                || cell.slot_full[target_slot]
                || !cell.slot_pending[target_slot].is_empty();
            let content_here = visible
                && current_boxes.iter().any(|b| {
                    b.0 < cell_rect.0 + cell_rect.2
                        && b.0 + b.2 > cell_rect.0
                        && b.1 < cell_rect.1 + cell_rect.3
                        && b.1 + b.3 > cell_rect.1
                });
            let mut rects: Vec<(i32, i32, i32, i32)> = Vec::new();
            if content_here {
                rects.push((
                    (teto.bx - ox as f64).round() as i32,
                    (teto.by - oy as f64).round() as i32,
                    teto.bw() as i32,
                    teto.bh() as i32,
                ));
                if let Some((bx, by, bw, bh)) = teto.bubble_rect {
                    rects.push((
                        (bx - ox as f64).round() as i32,
                        (by - oy as f64).round() as i32,
                        bw as i32,
                        bh as i32 + 4,
                    ));
                }
            }
            let key = if whole_global {
                RegionKey::Whole
            } else {
                RegionKey::Rects(rects)
            };
            let region_changed = cell.rk != key;
            if !visual {
                if region_changed {
                    let mut region_guard: Option<Region> = None;
                    if let Ok(region) = Region::new(compositor_state) {
                        match &key {
                            RegionKey::Whole => region.add(0, 0, w, h),
                            RegionKey::Rects(rs) => {
                                for r in rs {
                                    region.add(r.0, r.1, r.2, r.3);
                                }
                            }
                            RegionKey::None => {}
                        }
                        cell.layer.set_input_region(Some(region.wl_region()));
                        region_guard = Some(region);
                    }
                    cell.layer.commit();
                    cell.rk = key;
                    drop(region_guard);
                }
                continue;
            }
            let slot = target_slot;
            let stride = w * 4;
            let existing = cell.buffers[slot].take();
            let is_new = !matches!(&existing, Some(b) if b.height() == h && b.stride() == stride);
            if is_new && existing.is_some() {
                *pool_reused = true;
            }
            let buf = match existing {
                Some(b) if !is_new => b,
                _ => match pool.create_buffer(
                    w,
                    h,
                    stride,
                    wayland_client::protocol::wl_shm::Format::Argb8888,
                ) {
                    Ok((b, _)) => b,
                    Err(_) => {
                        skipped = true;
                        continue;
                    }
                },
            };
            let fresh_zero = is_new && !*pool_reused;
            let copy_boxes = std::mem::take(&mut cell.slot_pending[slot]);
            let full_this =
                cell.force_redraw || cell.slot_full[slot] || !cell.slot_ready[slot] || is_new;
            let src_boxes: &[(f64, f64, f64, f64)] = if full_this {
                &current_boxes
            } else {
                &copy_boxes
            };
            let mut iboxes: Vec<(i32, i32, i32, i32)> = Vec::new();
            for b in src_boxes {
                let x0 = (b.0.round() as i32).max(ox);
                let y0 = (b.1.round() as i32).max(oy);
                let x1 = ((b.0 + b.2).ceil() as i32).min(ox + w);
                let y1 = ((b.1 + b.3).ceil() as i32).min(oy + h);
                if x1 > x0 && y1 > y0 {
                    let ib = (x0, y0, x1, y1);
                    if !iboxes.contains(&ib) {
                        iboxes.push(ib);
                    }
                }
            }
            let need_render = visible && !iboxes.is_empty();
            let mut sbox = (0i32, 0i32, 0i32, 0i32);
            let mut temp: Option<Pixmap> = None;
            if need_render {
                let sx0 = iboxes.iter().map(|b| b.0).min().unwrap();
                let sy0 = iboxes.iter().map(|b| b.1).min().unwrap();
                let sx1 = iboxes.iter().map(|b| b.2).max().unwrap();
                let sy1 = iboxes.iter().map(|b| b.3).max().unwrap();
                sbox = (sx0, sy0, sx1, sy1);
                let sw = (sx1 - sx0) as u32;
                let sh = (sy1 - sy0) as u32;
                let fit_existing = scratch
                    .as_ref()
                    .map_or(false, |p| p.width() >= sw && p.height() >= sh);
                if !fit_existing {
                    if (sw as u64) * (sh as u64) <= SCRATCH_CAP_PIXELS {
                        *scratch = Pixmap::new(sw, sh);
                    } else {
                        temp = Pixmap::new(sw, sh);
                    }
                }
                if let Some(pix) = temp.as_mut().or_else(|| scratch.as_mut()) {
                    let pstride = pix.width() as usize * 4;
                    let cw = sw as usize * 4;
                    let ch = sh as usize;
                    let data = pix.data_mut();
                    for y in 0..ch {
                        let start = y * pstride;
                        data[start..start + cw].fill(0);
                    }
                    teto.compose_into(&mut pix.as_mut(), sx0 as f64, sy0 as f64);
                }
            }
            let mut wrote = false;
            if let Some(canvas) = buf.canvas(pool) {
                if full_this && !fresh_zero {
                    canvas.fill(0);
                }
                if need_render {
                    if let Some(pix) = temp.as_ref().or(scratch.as_ref()) {
                        let sdata = pix.data();
                        let spw = pix.width() as i32;
                        let sph = pix.height() as i32;
                        for &(x0, y0, x1, y1) in &iboxes {
                            copy_rect(
                                canvas,
                                w,
                                h,
                                x0 - ox,
                                y0 - oy,
                                sdata,
                                spw,
                                sph,
                                x0 - sbox.0,
                                y0 - sbox.1,
                                x1 - x0,
                                y1 - y0,
                            );
                        }
                    }
                } else if !visible {
                    for &(x0, y0, x1, y1) in &iboxes {
                        let row_bytes = (x1 - x0) as usize * 4;
                        let dx = (x0 - ox) as usize * 4;
                        for y in (y0 - oy)..(y1 - oy) {
                            let start = (y as usize) * (w as usize) * 4 + dx;
                            canvas[start..start + row_bytes].fill(0);
                        }
                    }
                }
                wrote = true;
            }
            if !wrote {
                cell.buffers[slot] = Some(buf);
                cell.slot_pending[slot] = copy_boxes;
                skipped = true;
                continue;
            }
            let mut region_guard: Option<Region> = None;
            if region_changed {
                if let Ok(region) = Region::new(compositor_state) {
                    match &key {
                        RegionKey::Whole => region.add(0, 0, w, h),
                        RegionKey::Rects(rs) => {
                            for r in rs {
                                region.add(r.0, r.1, r.2, r.3);
                            }
                        }
                        RegionKey::None => {}
                    }
                    cell.layer.set_input_region(Some(region.wl_region()));
                    region_guard = Some(region);
                }
            }
            let surface = cell.layer.wl_surface();
            surface.damage_buffer(0, 0, w, h);
            if buf.attach_to(surface).is_ok() {
                cell.layer.commit();
                cell.rk = key;
                cell.force_redraw = false;
                cell.slot_ready[slot] = true;
                cell.slot_full[slot] = false;
                cell.slot_pending[slot].clear();
                cell.buf_next = (slot + 1) % 2;
            } else {
                cell.slot_pending[slot] = copy_boxes;
                skipped = true;
            }
            cell.buffers[slot] = Some(buf);
            drop(region_guard);
        }
        if skipped {
            stage.dirty = true;
        }
    }

    fn hide_cursor_if_feeding(&self) {
        if self.stage.feeding {
            if let Some(p) = &self.stage.pointer {
                let _ = p.hide_cursor();
            }
        }
    }

    fn on_pointer_frame(&mut self, _pointer: &WlPointer, events: &[PointerEvent]) {
        let mut need_flush = false;
        for event in events {
            let Some(idx) = self.cell_index_for_surface(&event.surface) else {
                continue;
            };
            let (ox, oy) = (self.stage.cells[idx].ox, self.stage.cells[idx].oy);
            let x = event.position.0 + ox;
            let y = event.position.1 + oy;
            match &event.kind {
                PointerEventKind::Enter { .. } => {
                    if self.stage.feeding {
                        self.hide_cursor_if_feeding();
                    } else if let Some(p) = &self.stage.pointer {
                        let _ = p.set_cursor(&self.stage.conn, CursorIcon::Default);
                    }
                }
                PointerEventKind::Leave { .. } => {}
                PointerEventKind::Motion { .. } => {
                    self.stage.pointer_pos = (x, y);
                    if self.stage.feeding {
                        self.hide_cursor_if_feeding();
                    }
                    let b = self.teto.bubble_rect;
                    if self.teto.vol_drag {
                        if let Some((bx, _, _, _)) = b {
                            self.teto.menu_move(&mut self.stage, x, bx);
                            need_flush = true;
                        }
                    } else if self.teto.menu {
                        if let Some((bx, by, bw, bh)) = b {
                            if x >= bx && x <= bx + bw && y >= by && y <= by + bh {
                                let row = self.teto.menu_row_at(x, y, bx, by);
                                if row != self.teto.menu_hover {
                                    self.teto.menu_hover = row;
                                    self.stage.changed(true);
                                    need_flush = true;
                                }
                            }
                        }
                    }
                    self.teto.motion(&mut self.stage, x, y);
                    if self.stage.dirty {
                        need_flush = true;
                    }
                }
                PointerEventKind::Press { button, .. } => {
                    let b = self.teto.bubble_rect;
                    if self.teto.feeding {
                        let btn = if *button == 0x111 { 3 } else { 1 };
                        self.teto.press(&mut self.stage, x, y, btn);
                    } else if let Some((bx, by, bw, bh)) = b {
                        if x >= bx && x <= bx + bw && y >= by && y <= by + bh {
                            if self.teto.menu {
                                self.teto.menu_press(&mut self.stage, x, y, bx, by);
                            } else {
                                self.teto.quiet(&mut self.stage);
                            }
                        } else {
                            let btn = if *button == 0x111 { 3 } else { 1 };
                            self.teto.press(&mut self.stage, x, y, btn);
                        }
                    } else {
                        let btn = if *button == 0x111 { 3 } else { 1 };
                        self.teto.press(&mut self.stage, x, y, btn);
                    }
                    self.stage.dirty = true;
                    self.flush_draw();
                    need_flush = false;
                }
                PointerEventKind::Release { .. } => {
                    self.teto.release(&mut self.stage, x, y);
                    self.stage.changed(false);
                    self.flush_draw();
                    need_flush = false;
                }
                PointerEventKind::Axis {
                    horizontal,
                    vertical,
                    ..
                } => {
                    if !vertical.is_none() || !horizontal.is_none() {
                        self.teto.pet(&mut self.stage);
                        need_flush = true;
                    }
                }
            }
        }
        if need_flush {
            self.flush_draw();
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
                .say(&mut self.stage, if arg.is_empty() { "!" } else { arg }),
            "sing" => self.teto.sing(&mut self.stage),
            "feed" => self.teto.feed(&mut self.stage),
            "eat" => self.teto.eat(&mut self.stage),
            "hide" => {
                let minutes = parse_hide_minutes(arg);
                self.teto.hide(&mut self.stage, minutes);
            }
            "show" => self.teto.show_internal(&mut self.stage),
            "poke" => self.teto.poke(&mut self.stage),
            "menu" => self.teto.toggle_menu(&mut self.stage),
            "home" => {
                self.teto.go_home();
                self.sync_stage();
            }
            "quit" => self.stage.quit = true,
            "fling" => {
                let (vx, vy) = parse_fling(arg);
                self.teto.fling(&mut self.stage, vx, vy);
            }
            _ => {}
        }
        if known {
            self.stage.changed(true);
        }
    }

    fn on_timer(&mut self) -> Duration {
        while let Ok(cmd) = self.cmds.try_recv() {
            self.handle_cmd(&cmd);
        }
        let now_i = Instant::now();
        let now_s = now();
        if now_i >= self.next_tick {
            self.next_tick = now_i + Duration::from_millis(125);
            self.teto.on_tick(&mut self.stage);
        }
        if now_i >= self.next_type {
            self.next_type = now_i + Duration::from_millis(38);
            self.teto.on_type(&mut self.stage);
        }
        if now_i >= self.next_frame {
            let active = self.teto.on_frame(&mut self.stage);
            let ms = if active { self.teto.frame_ms } else { 33 };
            self.next_frame = now_i + Duration::from_millis(ms);
        }
        if now_i >= self.next_watch {
            self.next_watch = now_i + Duration::from_secs(5);
            self.teto.check_hunger(&mut self.stage);
            self.teto.on_watch(&mut self.stage);
        }
        if now_i >= self.next_trim {
            self.next_trim = now_i + Duration::from_secs(60);
        }
        if let Some(greet) = self.next_greet {
            if now_i >= greet {
                self.next_greet = None;
                self.teto.greet(&mut self.stage);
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
            self.last_chatter_cfg = chatter_cfg;
            self.next_chatter = self.reschedule_chatter();
        }
        if let Some(chatter) = self.next_chatter {
            if now_i >= chatter {
                self.teto.chatter(&mut self.stage);
                self.next_chatter = self.reschedule_chatter();
            }
        }
        if now_s < 0.0 {
            self.next_frame = now_i;
        }
        self.flush_draw();
        let mut next = self.next_frame;
        next = next.min(self.next_tick);
        next = next.min(self.next_type);
        next = next.min(self.next_watch);
        next = next.min(self.next_trim);
        if let Some(g) = self.next_greet {
            next = next.min(g);
        }
        if let Some(c) = self.next_chatter {
            next = next.min(c);
        }
        let dur = next
            .checked_duration_since(now_i)
            .unwrap_or(Duration::from_millis(1))
            .max(Duration::from_millis(1));
        dur
    }

    fn reschedule_chatter(&self) -> Option<Instant> {
        let minutes = match self
            .teto
            .cfg
            .get("chatter")
            .and_then(|v| v.as_str())
            .unwrap_or("normal")
        {
            "quiet" => 0.0,
            "chatty" => 3.0,
            "normal" => 9.0,
            _ => 9.0,
        };
        if minutes <= 0.0 {
            return None;
        }
        let extra = rand::random::<f64>() * 120.0;
        Some(Instant::now() + Duration::from_secs_f64(minutes * 60.0 + extra))
    }
}

impl CompositorHandler for WaylandApp {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _new_factor: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _new_transform: wayland_client::protocol::wl_output::Transform,
    ) {
    }
    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _time: u32,
    ) {
    }
    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _output: &WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _output: &WlOutput,
    ) {
    }
}

impl OutputHandler for WaylandApp {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.stage.output_state
    }
    fn new_output(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _output: WlOutput) {}
    fn update_output(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, output: WlOutput) {
        if let Some(info) = self.stage.output_state.info(&output) {
            let (gx, gy) = info.logical_position.unwrap_or((0, 0));
            let (gw, gh) = info.logical_size.unwrap_or((1280, 720));
            for cell in &mut self.stage.cells {
                if cell.output.as_ref() == Some(&output) {
                    cell.mon_geom = (gx, gy, gw, gh);
                    cell.scale = info.scale_factor.max(1);
                }
            }
        }
    }
    fn output_destroyed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _output: WlOutput) {
    }
}

impl LayerShellHandler for WaylandApp {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _layer: &LayerSurface) {
        self.stage.quit = true;
    }
    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        let Some(idx) = self.stage.cells.iter().position(|c| &c.layer == layer) else {
            return;
        };
        let first = self.stage.stage_w == 0;
        let (cw, ch) = configure.new_size;
        let (mw, mh) = {
            let g = self.stage.cells[idx].mon_geom;
            (g.2, g.3)
        };
        {
            let cell = &mut self.stage.cells[idx];
            cell.w = if cw > 0 { cw as i32 } else { mw.max(1280) };
            cell.h = if ch > 0 { ch as i32 } else { mh.max(720) };
            cell.force_redraw = true;
            cell.invalidate_slots();
        }
        self.recompute_layout();
        self.sync_stage();
        if first || self.teto.phase == Phase::Home {
            self.teto.go_home();
            self.sync_stage();
        }
        self.stage.dirty = true;
    }
}

impl SeatHandler for WaylandApp {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.stage.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer && self.stage.pointer.is_none() {
            if let Some(surface) = self.stage.cursor_surface.take() {
                if let Ok(pointer) = self.stage.seat_state.get_pointer_with_theme(
                    qh,
                    &seat,
                    self.stage.shm.wl_shm(),
                    surface,
                    ThemeSpec::System,
                ) {
                    self.stage.pointer = Some(pointer);
                }
            }
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer {
            if let Some(p) = self.stage.pointer.take() {
                drop(p);
            }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
}

impl PointerHandler for WaylandApp {
    fn pointer_frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        pointer: &WlPointer,
        events: &[PointerEvent],
    ) {
        self.on_pointer_frame(pointer, events);
    }
}

impl ShmHandler for WaylandApp {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.stage.shm
    }
}

impl ProvidesRegistryState for WaylandApp {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.stage.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_compositor!(WaylandApp);
smithay_client_toolkit::delegate_output!(WaylandApp);
smithay_client_toolkit::delegate_shm!(WaylandApp);
smithay_client_toolkit::delegate_seat!(WaylandApp);
smithay_client_toolkit::delegate_pointer!(WaylandApp);
smithay_client_toolkit::delegate_layer!(WaylandApp);
smithay_client_toolkit::delegate_registry!(WaylandApp);

pub fn can_use_layer_shell() -> bool {
    let Ok(conn) = Connection::connect_to_env() else {
        return false;
    };
    let Ok((globals, _queue)) = registry_queue_init::<WaylandApp>(&conn) else {
        return false;
    };
    let contents = globals.contents();
    contents
        .clone_list()
        .iter()
        .any(|g| g.interface == "zwlr_layer_shell_v1")
}

pub fn run_wayland(cmds: Receiver<String>) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("wayland: {e}"))?;
    let (globals, mut queue) =
        registry_queue_init::<WaylandApp>(&conn).map_err(|e| format!("globals: {e}"))?;
    let qh = queue.handle();
    let registry_state = RegistryState::new(&globals);
    let compositor_state = CompositorState::bind(&globals, &qh).map_err(|e| e.to_string())?;
    let shm = Shm::bind(&globals, &qh).map_err(|e| e.to_string())?;
    let output_state = OutputState::new(&globals, &qh);
    let seat_state = SeatState::new(&globals, &qh);
    let layer_shell = LayerShell::bind(&globals, &qh).map_err(|e| e.to_string())?;
    let pool = SlotPool::new(1024 * 1024, &shm).map_err(|e| e.to_string())?;
    let cursor_surface = Some(compositor_state.create_surface(&qh));
    let mut teto = Teto::new();
    teto.update_stage_info(StageInfo {
        rects: vec![(0.0, 0.0, 1280.0, 720.0)],
        area: (1280.0, 720.0),
        primary_index: 0,
    });
    let now_i = Instant::now();
    let mut app = WaylandApp {
        teto,
        stage: WaylandStage {
            registry_state,
            compositor_state,
            shm,
            output_state,
            seat_state,
            layer_shell,
            pool,
            cells: Vec::new(),
            cursor_surface,
            pointer: None,
            conn: conn.clone(),
            stage_w: 0,
            stage_h: 0,
            pointer_pos: (0.0, 0.0),
            dirty: true,
            visible: true,
            feeding: false,
            quit: false,
            last_boxes: Vec::new(),
            scratch: None,
            pool_reused: false,
        },
        next_tick: now_i + Duration::from_millis(125),
        next_type: now_i + Duration::from_millis(38),
        next_frame: now_i + Duration::from_millis(16),
        next_watch: now_i + Duration::from_secs(5),
        next_trim: now_i + Duration::from_secs(60),
        next_greet: Some(now_i + Duration::from_millis(2500)),
        next_chatter: None,
        cmds,
        last_chatter_cfg: String::new(),
    };
    app.last_chatter_cfg = app
        .teto
        .cfg
        .get("chatter")
        .and_then(|v| v.as_str())
        .unwrap_or("normal")
        .to_string();
    app.next_chatter = app.reschedule_chatter();
    queue
        .roundtrip(&mut app)
        .map_err(|e| format!("roundtrip: {e}"))?;
    app.create_layers(&qh)?;
    queue
        .roundtrip(&mut app)
        .map_err(|e| format!("roundtrip: {e}"))?;
    app.sync_stage();
    app.flush_draw();
    let mut event_loop: EventLoop<WaylandApp> = EventLoop::try_new().map_err(|e| e.to_string())?;
    let handle: LoopHandle<WaylandApp> = event_loop.handle();
    WaylandSource::new(conn.clone(), queue)
        .insert(handle.clone())
        .map_err(|e| format!("wayland source: {e}"))?;
    let timer = Timer::from_duration(Duration::from_millis(8));
    handle
        .insert_source(timer, |_, _, app: &mut WaylandApp| {
            let delay = app.on_timer();
            TimeoutAction::ToDuration(delay)
        })
        .map_err(|e| format!("timer: {e}"))?;
    while !app.stage.quit {
        event_loop
            .dispatch(None, &mut app)
            .map_err(|e| format!("dispatch: {e}"))?;
    }
    app.teto.save_state();
    Ok(())
}

pub fn _unused(_: HashMap<String, String>) {}

#[cfg(test)]
fn clear_rect(master: &mut Pixmap, b: (f64, f64, f64, f64)) {
    let w = master.width() as i32;
    let h = master.height() as i32;
    let x0 = (b.0.floor() as i32).max(0);
    let y0 = (b.1.floor() as i32).max(0);
    let x1 = ((b.0 + b.2).ceil() as i32).min(w);
    let y1 = ((b.1 + b.3).ceil() as i32).min(h);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let data = master.data_mut();
    for y in y0..y1 {
        let start = ((y * w + x0) * 4) as usize;
        let end = ((y * w + x1) * 4) as usize;
        data[start..end].fill(0);
    }
}

#[allow(clippy::too_many_arguments)]
fn copy_rect(
    canvas: &mut [u8],
    cw: i32,
    ch: i32,
    dst_x: i32,
    dst_y: i32,
    src: &[u8],
    sw: i32,
    sh: i32,
    src_x: i32,
    src_y: i32,
    rw: i32,
    rh: i32,
) {
    let x0 = dst_x.max(0);
    let y0 = dst_y.max(0);
    let x1 = (dst_x + rw).min(cw);
    let y1 = (dst_y + rh).min(ch);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let sx0 = src_x + (x0 - dst_x);
    let sy0 = src_y + (y0 - dst_y);
    let width = x1 - x0;
    if sx0 < 0 || sy0 < 0 || sx0 + width > sw || sy0 + (y1 - y0) > sh {
        return;
    }
    for dy in y0..y1 {
        let sy = sy0 + (dy - y0);
        let s_start = ((sy * sw + sx0) as usize) * 4;
        let d_start = ((dy * cw + x0) as usize) * 4;
        let wbytes = width as usize * 4;
        if s_start + wbytes > src.len() || d_start + wbytes > canvas.len() {
            return;
        }
        let srow = &src[s_start..s_start + wbytes];
        let drow = &mut canvas[d_start..d_start + wbytes];
        for (s, d) in srow.chunks_exact(4).zip(drow.chunks_exact_mut(4)) {
            let v = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
            let out = (v & 0xFF00_FF00) | ((v & 0x00FF_0000) >> 16) | ((v & 0x0000_00FF) << 16);
            d.copy_from_slice(&out.to_le_bytes());
        }
    }
}

fn add_pending_boxes(
    pending: &mut Vec<(f64, f64, f64, f64)>,
    full: &mut bool,
    boxes: &[(f64, f64, f64, f64)],
    cell: (f64, f64, f64, f64),
) {
    if *full {
        return;
    }
    for &b in boxes {
        if !(b.0 < cell.0 + cell.2
            && b.0 + b.2 > cell.0
            && b.1 < cell.1 + cell.3
            && b.1 + b.3 > cell.1)
        {
            continue;
        }
        let key = (
            b.0.round() as i64,
            b.1.round() as i64,
            (b.0 + b.2).round() as i64,
            (b.1 + b.3).round() as i64,
        );
        let dup = pending.iter().any(|p| {
            (
                p.0.round() as i64,
                p.1.round() as i64,
                (p.0 + p.2).round() as i64,
                (p.1 + p.3).round() as i64,
            ) == key
        });
        if !dup {
            pending.push(b);
        }
    }
    if pending.len() > 48 {
        pending.clear();
        *full = true;
    }
}

fn dedup_boxes(boxes: &[(f64, f64, f64, f64)]) -> Vec<(f64, f64, f64, f64)> {
    let mut out = Vec::new();
    let mut keys: Vec<(i64, i64, i64, i64)> = Vec::new();
    for &(x, y, w, h) in boxes {
        if w <= 0.0 || h <= 0.0 {
            continue;
        }
        let key = (
            x.round() as i64,
            y.round() as i64,
            (x + w).round() as i64,
            (y + h).round() as i64,
        );
        if !keys.contains(&key) {
            keys.push(key);
            out.push((x, y, w, h));
        }
    }
    out
}

#[cfg(test)]
mod buffer_sim_tests {
    use super::*;
    use crate::app::{Stage, StageInfo, Teto};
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
    fn damage(
        t: &mut Teto,
        layout: Option<(f64, f64, f64, f64, bool)>,
    ) -> Vec<(f64, f64, f64, f64)> {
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
            boxes.push((t.cursor.0 - 170.0, t.cursor.1 - 170.0, 340.0, 340.0));
        }
        dedup_boxes(&boxes)
    }
    fn rgba_to_bgra(src: &[u8]) -> Vec<u8> {
        let mut out = vec![0u8; src.len()];
        for (s, d) in src.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        out
    }
    #[test]
    fn scratch_render_matches_full_frame() {
        let mut t = Teto::new();
        let mut st = Dummy;
        t.update_stage_info(StageInfo {
            rects: vec![(0.0, 0.0, 1280.0, 720.0)],
            area: (1280.0, 720.0),
            primary_index: 0,
        });
        t.go_home();
        t.say(&mut st, "hello render test");
        for _ in 0..4 {
            t.on_type(&mut st);
        }
        let (w, h) = (1280i32, 720i32);
        let mut full = Pixmap::new(w as u32, h as u32).unwrap();
        t.compose_into(&mut full.as_mut(), 0.0, 0.0);
        let layout = t.bubble_layout();
        let boxes = damage(&mut t, layout);
        let mut iboxes = Vec::new();
        for b in &boxes {
            let x0 = (b.0.round() as i32).max(0);
            let y0 = (b.1.round() as i32).max(0);
            let x1 = ((b.0 + b.2).ceil() as i32).min(w);
            let y1 = ((b.1 + b.3).ceil() as i32).min(h);
            if x1 > x0 && y1 > y0 {
                iboxes.push((x0, y0, x1, y1));
            }
        }
        let sx0 = iboxes.iter().map(|b| b.0).min().unwrap();
        let sy0 = iboxes.iter().map(|b| b.1).min().unwrap();
        let sx1 = iboxes.iter().map(|b| b.2).max().unwrap();
        let sy1 = iboxes.iter().map(|b| b.3).max().unwrap();
        let sw = (sx1 - sx0) as u32;
        let sh = (sy1 - sy0) as u32;
        let mut scratch = Pixmap::new(sw, sh).unwrap();
        scratch.data_mut().fill(0);
        t.compose_into(&mut scratch.as_mut(), sx0 as f64, sy0 as f64);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        for &(x0, y0, x1, y1) in &iboxes {
            copy_rect(
                &mut buf,
                w,
                h,
                x0,
                y0,
                scratch.data(),
                sw as i32,
                sh as i32,
                x0 - sx0,
                y0 - sy0,
                x1 - x0,
                y1 - y0,
            );
        }
        let expect = rgba_to_bgra(full.data());
        assert_eq!(buf, expect);
    }
    #[test]
    fn menu_feed_alternating_buffers_match_current_frame() {
        let mut t = Teto::new();
        let mut st = Dummy;
        t.update_stage_info(StageInfo {
            rects: vec![(0.0, 0.0, 1280.0, 720.0)],
            area: (1280.0, 720.0),
            primary_index: 0,
        });
        t.go_home();
        let (w, h) = (1280i32, 720i32);
        let mut master_pix = Pixmap::new(w as u32, h as u32).unwrap();
        let mut full_pix = Pixmap::new(w as u32, h as u32).unwrap();
        let mut slots: [Vec<u8>; 2] = [
            vec![0u8; (w * h * 4) as usize],
            vec![0u8; (w * h * 4) as usize],
        ];
        let mut slot_init = [false, false];
        let mut slot_ready = [false, false];
        let mut slot_full = [false, false];
        let mut slot_pending: [Vec<(f64, f64, f64, f64)>; 2] = [Vec::new(), Vec::new()];
        let mut buf_next = 0usize;
        let mut force_redraw = true;
        let mut last_boxes: Vec<(f64, f64, f64, f64)> = Vec::new();
        let mut step = 0usize;
        let mut sim_flush = |t: &mut Teto, label: &str| {
            step += 1;
            let layout = t.bubble_layout();
            let cur = damage(t, layout);
            let mut raw = cur.clone();
            raw.extend(last_boxes.iter().copied());
            let todo = dedup_boxes(&raw);
            last_boxes = cur;
            // incremental master update, exactly as Wayland flush_draw
            for b in &todo {
                clear_rect(&mut master_pix, *b);
            }
            t.compose_into(&mut master_pix.as_mut(), 0.0, 0.0);
            full_pix.data_mut().fill(0);
            t.compose_into(&mut full_pix.as_mut(), 0.0, 0.0);
            if master_pix.data() != full_pix.data() {
                let diff = master_pix
                    .data()
                    .chunks_exact(4)
                    .zip(full_pix.data().chunks_exact(4))
                    .filter(|(a, b)| a != b)
                    .count();
                let mut bbox = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
                for (i, (a, b)) in master_pix
                    .data()
                    .chunks_exact(4)
                    .zip(full_pix.data().chunks_exact(4))
                    .enumerate()
                {
                    if a != b {
                        let x = (i as i32) % w;
                        let y = (i as i32) / w;
                        bbox = (bbox.0.min(x), bbox.1.min(y), bbox.2.max(x), bbox.3.max(y));
                    }
                }
                panic!("step {step} {label}: MASTER mismatch {diff} px bbox {bbox:?} menu {} feeding {} text {:?}", t.menu, t.feeding, t.text);
            }
            let cell_rect = (0.0, 0.0, w as f64, h as f64);
            add_pending_boxes(&mut slot_pending[0], &mut slot_full[0], &todo, cell_rect);
            add_pending_boxes(&mut slot_pending[1], &mut slot_full[1], &todo, cell_rect);
            let slot = buf_next;
            let visual = force_redraw
                || !slot_ready[slot]
                || slot_full[slot]
                || !slot_pending[slot].is_empty();
            if !visual {
                return;
            }
            // Emulate compositor backpressure: frame is skipped and must be
            // accumulated into the pending damage of both buffers.
            if matches!(step, 3 | 10 | 11 | 20 | 33) {
                return;
            }
            let is_new = !slot_init[slot];
            let full_this = force_redraw || slot_full[slot] || !slot_ready[slot] || is_new;
            let copy_boxes = std::mem::take(&mut slot_pending[slot]);
            let buf = &mut slots[slot];
            if full_this {
                buf.fill(0);
                copy_rect(buf, w, h, 0, 0, master_pix.data(), w, h, 0, 0, w, h);
            } else {
                for b in &copy_boxes {
                    let x0 = (b.0.round() as i32).max(0);
                    let y0 = (b.1.round() as i32).max(0);
                    let x1 = ((b.0 + b.2).ceil() as i32).min(w);
                    let y1 = ((b.1 + b.3).ceil() as i32).min(h);
                    if x1 <= x0 || y1 <= y0 {
                        continue;
                    }
                    copy_rect(
                        buf,
                        w,
                        h,
                        x0,
                        y0,
                        master_pix.data(),
                        w,
                        h,
                        x0,
                        y0,
                        x1 - x0,
                        y1 - y0,
                    );
                }
            }
            slot_init[slot] = true;
            slot_ready[slot] = true;
            slot_full[slot] = false;
            force_redraw = false;
            buf_next = (slot + 1) % 2;
            let expect = rgba_to_bgra(full_pix.data());
            if buf.as_slice() != expect.as_slice() {
                let diff = buf
                    .chunks_exact(4)
                    .zip(expect.chunks_exact(4))
                    .filter(|(a, b)| a != b)
                    .count();
                let mut bbox = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
                for (i, (a, b)) in buf.chunks_exact(4).zip(expect.chunks_exact(4)).enumerate() {
                    if a != b {
                        let x = (i as i32) % w;
                        let y = (i as i32) / w;
                        bbox = (bbox.0.min(x), bbox.1.min(y), bbox.2.max(x), bbox.3.max(y));
                    }
                }
                panic!("step {step} {label}: slot {slot} mismatch {diff} px bbox {bbox:?} menu {} feeding {} text {:?}", t.menu, t.feeding, t.text);
            }
        };
        let _ = &mut sim_flush;
        sim_flush(&mut t, "idle");
        sim_flush(&mut t, "idle2");
        t.toggle_menu(&mut st);
        sim_flush(&mut t, "menu-open");
        t.menu_hover = 2;
        sim_flush(&mut t, "menu-hover");
        let (x, y, bw, bh, _) = t.bubble_layout().unwrap();
        let row_y = y + 32.0 + 2.0 * 28.0 + 12.0;
        t.menu_press(&mut st, x + 50.0, row_y, x, y);
        sim_flush(&mut t, "feed-press");
        t.release(&mut st, x + 50.0, row_y);
        sim_flush(&mut t, "feed-release");
        for i in 0..40 {
            t.on_type(&mut st);
            let _ = t.on_frame(&mut st);
            sim_flush(&mut t, &format!("chase {i}"));
        }
        t.toggle_menu(&mut st);
        sim_flush(&mut t, "menu2-open");
        t.toggle_menu(&mut st);
        sim_flush(&mut t, "menu2-close");
        t.release(&mut st, 0.0, 0.0);
        sim_flush(&mut t, "release2");
    }
}
