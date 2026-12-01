//! Page renderer: turns a project into the 1-bit bitmap that is previewed and printed.
//! Also owns the font book (system fonts for family / bold / italic choices).

use crate::app::{HAlign, Object, ObjectType, Project, SerializableColor, VAlign};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use base64::Engine as _;
use eframe::egui;
use image::GrayImage;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Printable width of the X6 in dots.
pub const PAPER_WIDTH: usize = 384;
/// Supersampling factor used while drawing (box-filtered down afterwards).
const SS: usize = 2;

/// 1-bit result: pixel 0 = black dot, 255 = white.
pub type Bitmap = GrayImage;

// ---------------------------------------------------------------------------
// Fonts
// ---------------------------------------------------------------------------

/// (display name, file stems for regular / bold / italic / bold-italic)
const FAMILIES: [(&str, [&str; 4]); 7] = [
    ("Arial", ["arial", "arialbd", "ariali", "arialbi"]),
    ("Times New Roman", ["times", "timesbd", "timesi", "timesbi"]),
    ("Courier New", ["cour", "courbd", "couri", "courbi"]),
    ("Verdana", ["verdana", "verdanab", "verdanai", "verdanaz"]),
    ("Segoe UI", ["segoeui", "segoeuib", "segoeuii", "segoeuiz"]),
    ("Calibri", ["calibri", "calibrib", "calibrii", "calibriz"]),
    ("Consolas", ["consola", "consolab", "consolai", "consolaz"]),
];

pub struct FamilyInfo {
    pub name: &'static str,
    /// regular, bold, italic, bold-italic
    files: [Option<PathBuf>; 4],
}

pub struct FontBook {
    pub families: Vec<FamilyInfo>,
    default_bytes: Arc<Vec<u8>>,
    cache: Mutex<HashMap<(String, usize), Arc<Vec<u8>>>>,
}

fn style_index(bold: bool, italic: bool) -> usize {
    (bold as usize) | ((italic as usize) << 1)
}

impl FontBook {
    fn new() -> Self {
        let windir = std::env::var("windir")
            .or_else(|_| std::env::var("SystemRoot"))
            .unwrap_or_else(|_| "C:\\Windows".to_string());
        let dir = PathBuf::from(windir).join("Fonts");
        let mut families = vec![];
        for (name, stems) in FAMILIES {
            let files = stems.map(|s| {
                let p = dir.join(format!("{s}.ttf"));
                p.is_file().then_some(p)
            });
            if files[0].is_some() {
                families.push(FamilyInfo { name, files });
            }
        }
        let default_bytes = egui::FontDefinitions::default()
            .font_data
            .get("Ubuntu-Light")
            .map(|d| d.font.to_vec())
            .unwrap_or_default();
        Self {
            families,
            default_bytes: Arc::new(default_bytes),
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Builds the font book and registers every available family with egui.
    pub fn install(ctx: &egui::Context) -> Arc<Self> {
        let book = Self::new();
        let mut defs = egui::FontDefinitions::default();
        let fallback = defs
            .families
            .get(&egui::FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        for fam in &book.families {
            for (i, file) in fam.files.iter().enumerate() {
                let Some(path) = file else { continue };
                let Ok(bytes) = std::fs::read(path) else {
                    continue;
                };
                let key = format!("{}-{}", fam.name, i);
                defs.font_data
                    .insert(key.clone(), egui::FontData::from_owned(bytes));
                let mut list = vec![key.clone()];
                list.extend(fallback.iter().cloned());
                defs.families
                    .insert(egui::FontFamily::Name(key.into()), list);
            }
        }
        ctx.set_fonts(defs);
        Arc::new(book)
    }

    fn find(&self, family: &str) -> Option<&FamilyInfo> {
        if family.is_empty() {
            return None;
        }
        self.families.iter().find(|f| f.name == family)
    }

    /// Family used for newly created text boxes.
    pub fn default_family(&self) -> String {
        if self.find("Arial").is_some() {
            "Arial".to_string()
        } else {
            String::new()
        }
    }

    /// True when bold / italic variants exist for this family.
    pub fn has_styles(&self, family: &str) -> bool {
        self.find(family).is_some()
    }

    fn pick_style(fam: &FamilyInfo, bold: bool, italic: bool) -> usize {
        let want = style_index(bold, italic);
        if fam.files[want].is_some() {
            want
        } else if bold && fam.files[1].is_some() {
            1
        } else if italic && fam.files[2].is_some() {
            2
        } else {
            0
        }
    }

    /// egui font family for drawing on the canvas.
    pub fn egui_family(&self, family: &str, bold: bool, italic: bool) -> egui::FontFamily {
        match self.find(family) {
            Some(fam) => {
                let idx = Self::pick_style(fam, bold, italic);
                egui::FontFamily::Name(format!("{}-{}", fam.name, idx).into())
            }
            None => egui::FontFamily::Proportional,
        }
    }

    /// Raw TTF bytes for the rasterizer.
    fn bytes(&self, family: &str, bold: bool, italic: bool) -> Arc<Vec<u8>> {
        let Some(fam) = self.find(family) else {
            return self.default_bytes.clone();
        };
        let idx = Self::pick_style(fam, bold, italic);
        let key = (fam.name.to_string(), idx);
        if let Some(b) = self.cache.lock().unwrap().get(&key) {
            return b.clone();
        }
        let data = fam.files[idx]
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .map(Arc::new)
            .unwrap_or_else(|| self.default_bytes.clone());
        self.cache.lock().unwrap().insert(key, data.clone());
        data
    }
}

// ---------------------------------------------------------------------------
// QR codes
// ---------------------------------------------------------------------------

/// Module matrix of a QR code (row-major, true = dark) and its width in modules.
pub fn qr_matrix(data: &str) -> Option<(usize, Vec<bool>)> {
    if data.is_empty() {
        return None;
    }
    let code =
        qrcode::QrCode::with_error_correction_level(data.as_bytes(), qrcode::EcLevel::M).ok()?;
    let n = code.width();
    let dark = code
        .to_colors()
        .into_iter()
        .map(|c| c == qrcode::Color::Dark)
        .collect();
    Some((n, dark))
}

// ---------------------------------------------------------------------------
// Rasterizer
// ---------------------------------------------------------------------------

struct Canvas {
    w: usize,
    h: usize,
    px: Vec<f32>, // luminance 0..1
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![1.0; w * h],
        }
    }

    #[inline]
    fn blend(&mut self, x: i32, y: i32, lum: f32, a: f32) {
        if a <= 0.0 || x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let i = y as usize * self.w + x as usize;
        self.px[i] = self.px[i] * (1.0 - a) + lum * a;
    }
}

/// (luminance, alpha) of a stored color.
fn lum_alpha(c: SerializableColor) -> (f32, f32) {
    (
        (0.299 * c.r as f32 + 0.587 * c.g as f32 + 0.114 * c.b as f32) / 255.0,
        c.a as f32 / 255.0,
    )
}

#[inline]
fn cov(signed_distance: f32) -> f32 {
    (0.5 - signed_distance).clamp(0.0, 1.0)
}

/// Paints a shape described by a signed distance function (negative inside).
fn paint_sdf(
    cv: &mut Canvas,
    bbox: (f32, f32, f32, f32),
    margin: f32,
    sd: impl Fn(f32, f32) -> f32,
    fill: Option<(f32, f32)>,
    stroke: Option<((f32, f32), f32)>,
) {
    let x0 = (bbox.0 - margin - 1.0).floor().max(0.0) as i32;
    let y0 = (bbox.1 - margin - 1.0).floor().max(0.0) as i32;
    let x1 = (bbox.2 + margin + 1.0).ceil().min(cv.w as f32) as i32;
    let y1 = (bbox.3 + margin + 1.0).ceil().min(cv.h as f32) as i32;
    for y in y0..y1 {
        for x in x0..x1 {
            let d = sd(x as f32 + 0.5, y as f32 + 0.5);
            if let Some((l, a)) = fill {
                cv.blend(x, y, l, a * cov(d));
            }
            if let Some(((l, a), w)) = stroke {
                cv.blend(x, y, l, a * cov(d.abs() - w / 2.0));
            }
        }
    }
}

fn dist_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let len2 = abx * abx + aby * aby;
    let t = if len2 <= f32::EPSILON {
        0.0
    } else {
        (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / len2).clamp(0.0, 1.0)
    };
    (p.0 - (a.0 + abx * t)).hypot(p.1 - (a.1 + aby * t))
}

struct Mask {
    w: usize,
    h: usize,
    a: Vec<f32>,
}

/// Lays text out (wrap + alignment) into a coverage mask the size of the *unrotated* box.
fn text_mask(o: &Object, fonts: &FontBook, lw: f32, lh: f32, k: f32) -> Mask {
    let w = lw.ceil().max(1.0) as usize;
    let h = lh.ceil().max(1.0) as usize;
    let mut m = Mask {
        w,
        h,
        a: vec![0.0; w * h],
    };
    let Some(text) = &o.text_content else {
        return m;
    };
    let bytes = fonts.bytes(&o.font_family, o.bold, o.italic);
    let Ok(font) = FontRef::try_from_slice(&bytes) else {
        return m;
    };
    let size = (o.text_font_size * k).max(1.0);
    let scaled = font.as_scaled(PxScale::from(size));
    let pad = 6.0 * k;
    let max_w = (lw - 2.0 * pad).max(1.0);

    let width_of = |s: &str| -> f32 {
        let mut w = 0.0;
        let mut prev = None;
        for ch in s.chars() {
            let id = scaled.glyph_id(ch);
            if let Some(p) = prev {
                w += scaled.kern(p, id);
            }
            w += scaled.h_advance(id);
            prev = Some(id);
        }
        w
    };

    let mut lines: Vec<String> = vec![];
    for para in text.split('\n') {
        let mut cur = String::new();
        for word in para.split(' ') {
            let candidate = if cur.is_empty() {
                word.to_string()
            } else {
                format!("{cur} {word}")
            };
            if cur.is_empty() || width_of(&candidate) <= max_w {
                cur = candidate;
            } else {
                lines.push(std::mem::take(&mut cur));
                cur = word.to_string();
            }
        }
        lines.push(cur);
    }

    let line_h = scaled.height() + scaled.line_gap();
    let block = line_h * lines.len() as f32;
    let top = match o.text_valign {
        VAlign::Top => pad,
        VAlign::Middle => (lh - block) / 2.0,
        VAlign::Bottom => lh - pad - block,
    };
    for (i, line) in lines.iter().enumerate() {
        let lwid = width_of(line);
        let x = match o.text_align {
            HAlign::Left => pad,
            HAlign::Center => (lw - lwid) / 2.0,
            HAlign::Right => lw - pad - lwid,
        };
        let base_y = top + i as f32 * line_h + scaled.ascent();
        let mut cx = x;
        let mut prev = None;
        for ch in line.chars() {
            let id = scaled.glyph_id(ch);
            if let Some(p) = prev {
                cx += scaled.kern(p, id);
            }
            let glyph = id.with_scale_and_position(size, ab_glyph::point(cx, base_y));
            cx += scaled.h_advance(id);
            prev = Some(id);
            if let Some(og) = font.outline_glyph(glyph) {
                let bb = og.px_bounds();
                og.draw(|gx, gy, c| {
                    let x = bb.min.x as i32 + gx as i32;
                    let y = bb.min.y as i32 + gy as i32;
                    if x >= 0 && y >= 0 && (x as usize) < m.w && (y as usize) < m.h {
                        let idx = y as usize * m.w + x as usize;
                        m.a[idx] = (m.a[idx] + c).min(1.0);
                    }
                });
            }
        }
    }
    m
}

/// Draws a mask onto the canvas, rotated clockwise by `rot` quarter turns.
fn blit_mask(cv: &mut Canvas, m: &Mask, rot: u8, ox: i32, oy: i32, lum: f32, alpha: f32) {
    for my in 0..m.h {
        for mx in 0..m.w {
            let c = m.a[my * m.w + mx];
            if c <= 0.0 {
                continue;
            }
            let (dx, dy) = match rot % 4 {
                0 => (mx, my),
                1 => (m.h - 1 - my, mx),
                2 => (m.w - 1 - mx, m.h - 1 - my),
                _ => (my, m.w - 1 - mx),
            };
            cv.blend(ox + dx as i32, oy + dy as i32, lum, alpha * c);
        }
    }
}

/// Renders the page to the printer bitmap.
/// `trim` removes blank paper below the last drawn dot (keeping a small margin).
pub fn render_page(project: &Project, fonts: &FontBook, dither: bool, trim: bool) -> Bitmap {
    let pw = project.width.max(1.0);
    let ph = project.height.max(1.0);
    let k = SS as f32 * PAPER_WIDTH as f32 / pw; // buffer pixels per page unit
    let out_h = ((ph * PAPER_WIDTH as f32 / pw).round() as usize).max(1);
    let mut cv = Canvas::new(PAPER_WIDTH * SS, out_h * SS);

    for o in &project.objects {
        let b = o.bounds_rect();
        let (x0, y0, x1, y1) = (b.min.x * k, b.min.y * k, b.max.x * k, b.max.y * k);
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let (hx, hy) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
        let stroke_w = o.stroke_width.max(0.0) * k;
        let stroke = if o.stroke_width > 0.0 {
            Some((lum_alpha(o.stroke_color), stroke_w))
        } else {
            None
        };
        let fill = o.rect_fill_color.map(lum_alpha);

        match o.object_type {
            ObjectType::Rectangle => {
                let r = (o.corner_radius * k).min(hx.min(hy)).max(0.0);
                paint_sdf(
                    &mut cv,
                    (x0, y0, x1, y1),
                    stroke_w / 2.0,
                    |px, py| {
                        let qx = (px - cx).abs() - (hx - r);
                        let qy = (py - cy).abs() - (hy - r);
                        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
                    },
                    fill,
                    stroke,
                );
            }
            ObjectType::Ellipse => {
                let (rx, ry) = (hx.max(0.5), hy.max(0.5));
                paint_sdf(
                    &mut cv,
                    (x0, y0, x1, y1),
                    stroke_w / 2.0,
                    |px, py| {
                        let (ex, ey) = ((px - cx) / rx, (py - cy) / ry);
                        let k0 = ex.hypot(ey);
                        let k1 = ((px - cx) / (rx * rx)).hypot((py - cy) / (ry * ry));
                        if k1 <= f32::EPSILON {
                            -rx.min(ry)
                        } else {
                            k0 * (k0 - 1.0) / k1
                        }
                    },
                    fill,
                    stroke,
                );
            }
            ObjectType::Line => {
                let (a, bpt) = if o.flip {
                    ((x0, y1), (x1, y0))
                } else {
                    ((x0, y0), (x1, y1))
                };
                let width = o.stroke_width.max(1.0) * k;
                let col = lum_alpha(o.stroke_color);
                paint_sdf(
                    &mut cv,
                    (x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)),
                    width / 2.0,
                    |px, py| dist_to_segment((px, py), a, bpt) - width / 2.0,
                    Some(col),
                    None,
                );
            }
            ObjectType::Image => {
                let Some(data) = &o.image_data else { continue };
                let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data.as_bytes())
                else {
                    continue;
                };
                let Ok(img) = image::load_from_memory(&bytes) else {
                    continue;
                };
                let mut im = img.to_rgba8();
                for _ in 0..((o.rotation / 90) % 4) {
                    im = image::imageops::rotate90(&im);
                }
                let (w, h) = (
                    (x1 - x0).round().max(1.0) as u32,
                    (y1 - y0).round().max(1.0) as u32,
                );
                let im = image::imageops::resize(&im, w, h, image::imageops::FilterType::Triangle);
                let (bx, by) = (x0.round() as i32, y0.round() as i32);
                for (px, py, p) in im.enumerate_pixels() {
                    let l =
                        (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
                    cv.blend(bx + px as i32, by + py as i32, l, p[3] as f32 / 255.0);
                }
            }
            ObjectType::QrCode => {
                let Some(data) = &o.text_content else {
                    continue;
                };
                let Some((n, dark)) = qr_matrix(data) else {
                    continue;
                };
                // Whole dots per module keeps the code crisp and scannable.
                let side_dots = (((x1 - x0).min(y1 - y0)) / SS as f32).floor();
                let module = ((side_dots / n as f32).floor() as usize).max(1);
                let total = (module * n * SS) as f32;
                let ox = (((x0 + x1) / 2.0 - total / 2.0) / SS as f32).round() as i32 * SS as i32;
                let oy = (((y0 + y1) / 2.0 - total / 2.0) / SS as f32).round() as i32 * SS as i32;
                let m = (module * SS) as i32;
                for (i, d) in dark.iter().enumerate() {
                    if !*d {
                        continue;
                    }
                    let (mx, my) = ((i % n) as i32, (i / n) as i32);
                    for yy in 0..m {
                        for xx in 0..m {
                            cv.blend(ox + mx * m + xx, oy + my * m + yy, 0.0, 1.0);
                        }
                    }
                }
            }
            ObjectType::Text => {
                let rot = ((o.rotation / 90) % 4) as u8;
                let (bw, bh) = (x1 - x0, y1 - y0);
                let (lw, lh) = if rot % 2 == 1 { (bh, bw) } else { (bw, bh) };
                let mask = text_mask(o, fonts, lw, lh, k);
                let (l, a) = lum_alpha(o.text_color);
                blit_mask(
                    &mut cv,
                    &mask,
                    rot,
                    x0.round() as i32,
                    y0.round() as i32,
                    l,
                    a,
                );
            }
        }
    }

    // Box-filter down to printer dots.
    let (w, mut h) = (PAPER_WIDTH, out_h);
    let mut lum = vec![0.0f32; w * h];
    let norm = (SS * SS) as f32;
    for y in 0..h {
        for x in 0..w {
            let mut s = 0.0;
            for sy in 0..SS {
                for sx in 0..SS {
                    s += cv.px[(y * SS + sy) * cv.w + x * SS + sx];
                }
            }
            lum[y * w + x] = s / norm;
        }
    }

    if trim {
        let last = (0..h)
            .rev()
            .find(|&y| lum[y * w..(y + 1) * w].iter().any(|&v| v < 0.92));
        let keep = last.map(|y| y + 1 + 8).unwrap_or(8);
        h = keep.clamp(8, h);
        lum.truncate(w * h);
    }

    let mut out = GrayImage::new(w as u32, h as u32);
    if dither {
        // Floyd-Steinberg
        for y in 0..h {
            for x in 0..w {
                let old = lum[y * w + x];
                let new = if old < 0.5 { 0.0 } else { 1.0 };
                let err = old - new;
                out.put_pixel(
                    x as u32,
                    y as u32,
                    image::Luma([if new == 0.0 { 0 } else { 255 }]),
                );
                if x + 1 < w {
                    lum[y * w + x + 1] += err * 7.0 / 16.0;
                }
                if y + 1 < h {
                    if x > 0 {
                        lum[(y + 1) * w + x - 1] += err * 3.0 / 16.0;
                    }
                    lum[(y + 1) * w + x] += err * 5.0 / 16.0;
                    if x + 1 < w {
                        lum[(y + 1) * w + x + 1] += err * 1.0 / 16.0;
                    }
                }
            }
        }
    } else {
        for y in 0..h {
            for x in 0..w {
                let v = if lum[y * w + x] < 0.5 { 0 } else { 255 };
                out.put_pixel(x as u32, y as u32, image::Luma([v]));
            }
        }
    }
    out
}
