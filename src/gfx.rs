use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap};
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap,
    PixmapMut, PixmapPaint, Rect, Stroke, Transform,
};

pub type Rgb = (f64, f64, f64);

pub const INK: Rgb = (0.353, 0.122, 0.169);
pub const PAPER: Rgb = (1.0, 0.973, 0.973);
pub const PINK: Rgb = (0.965, 0.788, 0.812);
pub const RED: Rgb = (0.839, 0.259, 0.373);
pub const LILAC: Rgb = (0.561, 0.420, 0.788);
pub const SKY: Rgb = (0.231, 0.576, 0.769);
pub const GOLD: Rgb = (0.945, 0.812, 0.420);

pub fn rgba(rgb: Rgb, alpha: f64) -> Color {
    Color::from_rgba8(
        (rgb.0.clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb.1.clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb.2.clamp(0.0, 1.0) * 255.0).round() as u8,
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

pub fn rounded_path(x: f64, y: f64, w: f64, h: f64, r: f64) -> Option<Path> {
    let mut b = PathBuilder::new();
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r <= 0.0 {
        b.push_rect(Rect::from_ltrb(
            x as f32,
            y as f32,
            (x + w) as f32,
            (y + h) as f32,
        )?);
        return b.finish();
    }
    let k = 0.552_284_749_8 * r;
    let (x0, y0, x1, y1) = (x as f32, y as f32, (x + w) as f32, (y + h) as f32);
    let (r, k) = (r as f32, k as f32);
    b.move_to(x0 + r, y0);
    b.line_to(x1 - r, y0);
    b.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
    b.line_to(x1, y1 - r);
    b.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    b.line_to(x0 + r, y1);
    b.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
    b.line_to(x0, y0 + r);
    b.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
    b.close();
    b.finish()
}

pub fn fill_path(pix: &mut PixmapMut, path: &Path, rgb: Rgb, alpha: f64, transform: Transform) {
    let mut paint = Paint::default();
    paint.set_color(rgba(rgb, alpha));
    paint.anti_alias = true;
    pix.fill_path(path, &paint, FillRule::Winding, transform, None);
}

pub fn stroke_path(
    pix: &mut PixmapMut,
    path: &Path,
    rgb: Rgb,
    alpha: f64,
    width: f64,
    cap: LineCap,
    join: LineJoin,
    transform: Transform,
) {
    let mut paint = Paint::default();
    paint.set_color(rgba(rgb, alpha));
    paint.anti_alias = true;
    let stroke = Stroke {
        width: width.max(0.05) as f32,
        line_cap: cap,
        line_join: join,
        ..Stroke::default()
    };
    pix.stroke_path(path, &paint, &stroke, transform, None);
}

pub fn fill_rounded(
    pix: &mut PixmapMut,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    rgb: Rgb,
    alpha: f64,
    transform: Transform,
) {
    if let Some(p) = rounded_path(x, y, w, h, r) {
        fill_path(pix, &p, rgb, alpha, transform);
    }
}

pub fn stroke_rounded(
    pix: &mut PixmapMut,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    rgb: Rgb,
    alpha: f64,
    width: f64,
    transform: Transform,
) {
    if let Some(p) = rounded_path(x, y, w, h, r) {
        stroke_path(
            pix,
            &p,
            rgb,
            alpha,
            width,
            LineCap::Round,
            LineJoin::Round,
            transform,
        );
    }
}

pub fn fill_rect(
    pix: &mut PixmapMut,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rgb: Rgb,
    alpha: f64,
    transform: Transform,
) {
    if let Some(rect) = Rect::from_ltrb(x as f32, y as f32, (x + w) as f32, (y + h) as f32) {
        let mut paint = Paint::default();
        paint.set_color(rgba(rgb, alpha));
        pix.fill_rect(rect, &paint, transform, None);
    }
}

pub fn draw_baguette(pix: &mut PixmapMut, x: f64, y: f64, length: f64, direction: f64, tilt: f64) {
    let th = length * 0.26;
    let lw = 1.2_f64.max(length * 0.03);
    let tr = Transform::identity()
        .pre_translate(x as f32, y as f32)
        .pre_scale(direction as f32, 1.0)
        .pre_rotate((tilt.to_degrees()) as f32);
    fill_rounded(
        pix,
        0.0,
        -th / 2.0,
        length,
        th,
        th / 2.0,
        (0.725, 0.482, 0.173),
        1.0,
        tr,
    );
    stroke_rounded(pix, 0.0, -th / 2.0, length, th, th / 2.0, INK, 1.0, lw, tr);
    fill_rounded(
        pix,
        th * 0.25,
        -th / 2.0 + lw,
        length - th * 0.5,
        th * 0.42,
        th * 0.2,
        (0.925, 0.722, 0.384),
        1.0,
        tr,
    );
    let mut b = PathBuilder::new();
    for k in 0..4 {
        let xx = length * (0.22 + k as f64 * 0.19);
        b.move_to((xx - th * 0.14) as f32, (th * 0.12) as f32);
        b.line_to((xx + th * 0.14) as f32, (-th * 0.3) as f32);
    }
    if let Some(p) = b.finish() {
        stroke_path(
            pix,
            &p,
            (1.0, 0.93, 0.74),
            1.0,
            1.0_f64.max(th * 0.12),
            LineCap::Round,
            LineJoin::Round,
            tr,
        );
    }
}

pub struct TextResult {
    pub w: i32,
    pub h: i32,
}

pub struct Gfx {
    pub font_system: FontSystem,
    pub swash: SwashCache,
    pub family: String,
    pub scale: f32,
}

impl Gfx {
    pub fn new(scale: f32) -> Self {
        let mut font_system = FontSystem::new();
        let mut dirs: Vec<std::path::PathBuf> = Vec::new();
        let cfg = crate::app::config_dir();
        dirs.push(cfg.join("fonts"));
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                dirs.push(dir.join("fonts"));
            }
        }
        dirs.push(std::path::PathBuf::from("fonts"));
        #[cfg(not(windows))]
        if let Some(data) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            dirs.push(std::path::PathBuf::from(data).join("fonts/mini-teto"));
        } else if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            dirs.push(std::path::PathBuf::from(home).join(".local/share/fonts/mini-teto"));
        }
        for dir in dirs {
            if dir.is_dir() {
                font_system.db_mut().load_fonts_dir(&dir);
            }
        }
        let preferred = [
            "Fredoka",
            "Nunito",
            "Comic Neue",
            "Noto Sans",
            "DejaVu Sans",
            "Segoe UI",
            "Arial",
            "Noto Sans CJK JP",
        ];
        let mut found = "Noto Sans".to_string();
        for want in preferred {
            let has = font_system.db().faces().any(|face| {
                face.families
                    .iter()
                    .any(|(name, _)| name.eq_ignore_ascii_case(want))
            });
            if has {
                found = want.to_string();
                break;
            }
        }
        Self {
            font_system,
            swash: SwashCache::new(),
            family: found,
            scale,
        }
    }

    fn make_buffer(
        &mut self,
        text: &str,
        size: f64,
        bold: bool,
        width: Option<f64>,
    ) -> (Buffer, f32, f32) {
        let px = (size * 4.0 / 3.0) as f32;
        let line_h = (px * 1.35).max(px + 2.0);
        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(px, line_h));
        buffer.set_wrap(Wrap::WordOrGlyph);
        if let Some(width) = width {
            buffer.set_size(Some((width as f32).max(1.0)), None);
        } else {
            buffer.set_size(None, None);
        }
        let attrs = Attrs::new()
            .family(Family::Name(&self.family))
            .weight(if bold { Weight::BOLD } else { Weight::NORMAL });
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.font_system, false);
        let mut w = 0.0_f32;
        let mut h = 0.0_f32;
        for run in buffer.layout_runs() {
            w = w.max(run.line_w);
            h = h.max(run.line_top + run.line_height);
        }
        (buffer, w, h)
    }

    pub fn measure_text(
        &mut self,
        text: &str,
        size: f64,
        bold: bool,
        width: Option<f64>,
    ) -> TextResult {
        let (_buffer, w, h) = self.make_buffer(text, size, bold, width);
        TextResult {
            w: (w.ceil() as i32).max(0),
            h: (h.ceil() as i32).max(1),
        }
    }

    pub fn draw_text(
        &mut self,
        pix: &mut PixmapMut,
        text: &str,
        x: f64,
        y: f64,
        size: f64,
        rgb: Rgb,
        bold: bool,
        width: Option<f64>,
        outline: Option<Rgb>,
    ) -> TextResult {
        let (mut buffer, wf, hf) = self.make_buffer(text, size, bold, width);
        let w = (wf.ceil() as i32).max(0);
        let h = (hf.ceil() as i32).max(1);
        let ox = x.round() as i32;
        let oy = y.round() as i32;
        let scale = self.scale;
        let target_w = pix.width() as i32;
        let target_h = pix.height() as i32;
        let draw_pass = |buffer: &mut Buffer,
                         font_system: &mut FontSystem,
                         swash: &mut SwashCache,
                         pix: &mut PixmapMut,
                         color: Rgb,
                         dx: f32,
                         dy: f32| {
            let cosmic_color = cosmic_text::Color::rgba(
                (color.0.clamp(0.0, 1.0) * 255.0).round() as u8,
                (color.1.clamp(0.0, 1.0) * 255.0).round() as u8,
                (color.2.clamp(0.0, 1.0) * 255.0).round() as u8,
                255,
            );
            buffer.draw(font_system, swash, cosmic_color, |gx, gy, gw, gh, pc| {
                if gw != 1 || gh != 1 {
                    return;
                }
                let px = ((ox as f32) + dx + (gx as f32) * scale).round() as i32;
                let py = ((oy as f32) + dy + (gy as f32) * scale).round() as i32;
                if px < 0 || py < 0 || px >= target_w || py >= target_h {
                    return;
                }
                let (r, g, b, a) = pc.as_rgba_tuple();
                let a = a as f32 / 255.0;
                if a <= 0.0 {
                    return;
                }
                let idx = ((py as u32 * pix.width() + px as u32) * 4) as usize;
                let data = pix.data_mut();
                let da = data[idx + 3] as f32 / 255.0;
                let out_a = a + da * (1.0 - a);
                if out_a <= 0.0 {
                    return;
                }
                let inv = 1.0 - a;
                let mix = |s: u8, d: u8| -> u8 {
                    (((s as f32 / 255.0) * a + (d as f32 / 255.0) * inv) * 255.0)
                        .clamp(0.0, 255.0)
                        .round() as u8
                };
                data[idx] = mix(r, data[idx]);
                data[idx + 1] = mix(g, data[idx + 1]);
                data[idx + 2] = mix(b, data[idx + 2]);
                data[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
            });
        };
        if let Some(outline_rgb) = outline {
            let radius = 1.6_f32;
            for i in 0..12 {
                let ang = i as f32 * std::f32::consts::TAU / 12.0;
                let (dx, dy) = (ang.cos() * radius, ang.sin() * radius);
                draw_pass(
                    &mut buffer,
                    &mut self.font_system,
                    &mut self.swash,
                    pix,
                    outline_rgb,
                    dx,
                    dy,
                );
            }
        }
        draw_pass(
            &mut buffer,
            &mut self.font_system,
            &mut self.swash,
            pix,
            rgb,
            0.0,
            0.0,
        );
        let _ = (bold, width);
        TextResult { w, h }
    }

    pub fn draw_sprite(
        &self,
        pix: &mut PixmapMut,
        sprite: &Pixmap,
        x: f64,
        _y: f64,
        bw: f64,
        bh: f64,
        yy: f64,
        phase_held: bool,
        facing: f64,
        squash: f64,
        sway_deg: f64,
        px: f64,
    ) {
        let sw = sprite.width() as f64;
        let sh = sprite.height() as f64;
        let sx = if sprite.width() != 29 { bw / sw } else { px };
        let sy = if sprite.height() != 31 { bh / sh } else { px };
        let pivot_y = if phase_held { yy } else { yy + bh };
        let tr = Transform::identity()
            .pre_translate((x + bw / 2.0) as f32, pivot_y as f32)
            .pre_rotate(sway_deg as f32)
            .pre_translate(0.0, ((yy + bh) - pivot_y) as f32)
            .pre_scale((facing * (2.0 - squash)) as f32, squash as f32)
            .pre_translate((-bw / 2.0) as f32, (-bh) as f32)
            .pre_scale(sx as f32, sy as f32);
        let paint = PixmapPaint {
            opacity: 1.0,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        };
        pix.draw_pixmap(0, 0, sprite.as_ref(), &paint, tr, None);
    }
}
