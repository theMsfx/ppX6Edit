use crate::printer::{self, PrintMsg, PrintSettings};
use crate::render::{self, FontBook};
use base64::Engine as _;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Context, CursorIcon, FontId, Key, Layout, Margin,
    Modifiers, PointerButton, Pos2, Rect, RichText, Rounding, Sense, Shape, Stroke, TextStyle, Ui,
    Vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Design tokens
// ---------------------------------------------------------------------------

const WORKSPACE: Color32 = Color32::from_rgb(22, 23, 26);
const PANEL: Color32 = Color32::from_rgb(32, 33, 37);
const BORDER: Color32 = Color32::from_rgb(52, 54, 60);
const WIDGET: Color32 = Color32::from_rgb(46, 48, 54);
const WIDGET_HOVER: Color32 = Color32::from_rgb(60, 63, 71);
const WIDGET_ACTIVE: Color32 = Color32::from_rgb(72, 76, 86);
const TEXT: Color32 = Color32::from_rgb(226, 228, 233);
const TEXT_WEAK: Color32 = Color32::from_rgb(138, 144, 156);
const ACCENT: Color32 = Color32::from_rgb(84, 140, 255);
const ACCENT_BG: Color32 = Color32::from_rgb(38, 62, 110);
const DANGER: Color32 = Color32::from_rgb(240, 110, 110);

const SUPPORT_BMC_URL: &str = "https://buymeacoffee.com/themsfx";
const SUPPORT_KOFI_URL: &str = "https://ko-fi.com/themsfx";

/// Marker so pasted text is only accepted when it came from ppX6Edit.
const CLIP_PREFIX: &str = "ppX6Edit:objects:";

const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 8.0;
const MAX_HISTORY: usize = 100;

fn apply_theme(ctx: &Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(24, 25, 28);
    v.faint_bg_color = Color32::from_rgb(38, 40, 45);
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.window_rounding = Rounding::same(10.0);
    v.menu_rounding = Rounding::same(8.0);
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = ACCENT_BG;
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);

    let r = Rounding::same(6.0);
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.weak_bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.noninteractive.rounding = r;

    v.widgets.inactive.bg_fill = WIDGET;
    v.widgets.inactive.weak_bg_fill = WIDGET;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::TRANSPARENT);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.inactive.rounding = r;

    v.widgets.hovered.bg_fill = WIDGET_HOVER;
    v.widgets.hovered.weak_bg_fill = WIDGET_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(86, 90, 100));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.hovered.rounding = r;

    v.widgets.active.bg_fill = WIDGET_ACTIVE;
    v.widgets.active.weak_bg_fill = WIDGET_ACTIVE;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.active.rounding = r;

    v.widgets.open.bg_fill = WIDGET_ACTIVE;
    v.widgets.open.weak_bg_fill = WIDGET_ACTIVE;
    v.widgets.open.rounding = r;
    ctx.set_visuals(v);

    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(10.0, 4.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.menu_margin = Margin::same(6.0);
        s.spacing.indent = 12.0;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.0));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.0));
        s.text_styles
            .insert(TextStyle::Heading, FontId::proportional(17.0));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(11.5));
    });
}

// ---------------------------------------------------------------------------
// Serializable data types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct SerializableRect {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl SerializableRect {
    pub fn from_rect(rect: Rect) -> Self {
        Self {
            min_x: rect.min.x,
            min_y: rect.min.y,
            max_x: rect.max.x,
            max_y: rect.max.y,
        }
    }

    pub fn to_rect(&self) -> Rect {
        Rect::from_min_max(pos2(self.min_x, self.min_y), pos2(self.max_x, self.max_y))
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct SerializableColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl SerializableColor {
    pub fn from_color(color: Color32) -> Self {
        let [r, g, b, a] = color.to_srgba_unmultiplied();
        Self { r, g, b, a }
    }

    pub fn to_color(self) -> Color32 {
        Color32::from_rgba_unmultiplied(self.r, self.g, self.b, self.a)
    }
}

fn default_stroke_color() -> SerializableColor {
    SerializableColor::from_color(Color32::from_rgb(40, 44, 56))
}

fn default_stroke_width() -> f32 {
    2.0
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum HAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum VAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

// ---------------------------------------------------------------------------
// Data models
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum ObjectType {
    Text,
    Image,
    Rectangle,
    Line,
    Ellipse,
    QrCode,
}

impl ObjectType {
    fn label(self) -> &'static str {
        match self {
            ObjectType::Text => "Text",
            ObjectType::Image => "Image",
            ObjectType::Rectangle => "Rectangle",
            ObjectType::Line => "Line",
            ObjectType::Ellipse => "Ellipse",
            ObjectType::QrCode => "QR Code",
        }
    }

    fn icon(self) -> IconKind {
        match self {
            ObjectType::Text => IconKind::Text,
            ObjectType::Image => IconKind::Image,
            ObjectType::Rectangle => IconKind::Rectangle,
            ObjectType::Line => IconKind::Line,
            ObjectType::Ellipse => IconKind::Ellipse,
            ObjectType::QrCode => IconKind::Qr,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Object {
    pub id: String,
    pub object_type: ObjectType,
    pub bounds: SerializableRect,
    pub image_data: Option<Arc<str>>,
    pub text_content: Option<String>,
    pub text_color: SerializableColor,
    pub text_font_size: f32,
    pub rect_fill_color: Option<SerializableColor>,
    #[serde(default = "default_stroke_color")]
    pub stroke_color: SerializableColor,
    #[serde(default = "default_stroke_width")]
    pub stroke_width: f32,
    #[serde(default)]
    pub corner_radius: f32,
    /// Lines only: run from bottom-left to top-right instead of top-left to bottom-right.
    #[serde(default)]
    pub flip: bool,
    #[serde(default)]
    pub text_align: HAlign,
    #[serde(default)]
    pub text_valign: VAlign,
    /// Font family name ("" = built-in default font)
    #[serde(default)]
    pub font_family: String,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    /// Clockwise rotation in degrees: 0, 90, 180 or 270 (text and images)
    #[serde(default)]
    pub rotation: u16,
}

impl Object {
    pub fn new(object_type: ObjectType, bounds: Rect) -> Self {
        let fill = match object_type {
            ObjectType::Rectangle | ObjectType::Ellipse => Some(SerializableColor::from_color(
                Color32::from_rgb(214, 226, 250),
            )),
            _ => None,
        };
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            object_type,
            bounds: SerializableRect::from_rect(bounds),
            image_data: None,
            text_content: match object_type {
                ObjectType::Text => Some("Text".to_string()),
                ObjectType::QrCode => Some("https://example.com".to_string()),
                _ => None,
            },
            text_color: SerializableColor::from_color(Color32::BLACK),
            text_font_size: 28.0,
            rect_fill_color: fill,
            stroke_color: if object_type == ObjectType::Rectangle
                || object_type == ObjectType::Ellipse
            {
                SerializableColor::from_color(Color32::from_rgb(60, 90, 160))
            } else {
                default_stroke_color()
            },
            stroke_width: if object_type == ObjectType::Line {
                3.0
            } else {
                2.0
            },
            corner_radius: 0.0,
            flip: false,
            text_align: HAlign::Left,
            text_valign: VAlign::Top,
            font_family: String::new(),
            bold: false,
            italic: false,
            rotation: 0,
        }
    }

    pub fn bounds_rect(&self) -> Rect {
        self.bounds.to_rect()
    }

    pub fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = SerializableRect::from_rect(bounds);
    }

    fn line_points(&self) -> (Pos2, Pos2) {
        let r = self.bounds_rect();
        if self.flip {
            (r.left_bottom(), r.right_top())
        } else {
            (r.left_top(), r.right_bottom())
        }
    }

    fn display_name(&self) -> String {
        match (&self.object_type, &self.text_content) {
            (ObjectType::Text, Some(t)) if !t.trim().is_empty() => {
                let line = t.lines().next().unwrap_or("");
                let short: String = line.chars().take(22).collect();
                if line.chars().count() > 22 {
                    format!("{short}...")
                } else {
                    short
                }
            }
            (ObjectType::QrCode, Some(t)) if !t.is_empty() => {
                let short: String = t.chars().take(18).collect();
                format!("QR: {short}")
            }
            _ => self.object_type.label().to_string(),
        }
    }
}

// ---------------------------------------------------------------------------
// Project (what gets saved) and history snapshots
// ---------------------------------------------------------------------------

#[derive(Clone, Serialize, Deserialize)]
pub struct Project {
    pub width: f32,
    pub height: f32,
    pub objects: Vec<Object>,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            width: 384.0,
            height: 300.0,
            objects: vec![],
        }
    }
}

impl Project {
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_json(data: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(data)
    }
}

#[derive(Clone)]
struct Snapshot {
    objects: Vec<Object>,
    width: f32,
    height: f32,
    selected: Vec<String>,
}

// ---------------------------------------------------------------------------
// UI state types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Select,
    Text,
    Rectangle,
    Ellipse,
    Line,
    Qr,
}

impl Tool {
    fn label(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Text => "Text",
            Tool::Rectangle => "Rectangle",
            Tool::Ellipse => "Ellipse",
            Tool::Line => "Line",
            Tool::Qr => "QR Code",
        }
    }

    fn shortcut(self) -> &'static str {
        match self {
            Tool::Select => "V",
            Tool::Text => "T",
            Tool::Rectangle => "R",
            Tool::Ellipse => "E",
            Tool::Line => "L",
            Tool::Qr => "Q",
        }
    }

    fn icon(self) -> IconKind {
        match self {
            Tool::Select => IconKind::Select,
            Tool::Text => IconKind::Text,
            Tool::Rectangle => IconKind::Rectangle,
            Tool::Ellipse => IconKind::Ellipse,
            Tool::Line => IconKind::Line,
            Tool::Qr => IconKind::Qr,
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Tool::Select => "Click to select, drag to move. Drag handles to resize. Alt = no snapping. Space + drag or middle mouse to pan, Ctrl + scroll to zoom.",
            Tool::Text => "Click or drag on the page to place a text box.",
            Tool::Rectangle => "Click or drag on the page to draw a rectangle.",
            Tool::Ellipse => "Click or drag on the page to draw an ellipse.",
            Tool::Line => "Drag on the page to draw a line.",
            Tool::Qr => "Click or drag on the page to place a QR code, then edit its data in the inspector.",
        }
    }

    fn object_type(self) -> Option<ObjectType> {
        match self {
            Tool::Select => None,
            Tool::Text => Some(ObjectType::Text),
            Tool::Rectangle => Some(ObjectType::Rectangle),
            Tool::Ellipse => Some(ObjectType::Ellipse),
            Tool::Line => Some(ObjectType::Line),
            Tool::Qr => Some(ObjectType::QrCode),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IconKind {
    Select,
    Text,
    Image,
    Rectangle,
    Ellipse,
    Line,
    Qr,
}

/// A smart-guide line shown while dragging.
#[derive(Clone, Copy)]
struct Guide {
    vertical: bool,
    pos: f32,
}

#[derive(Clone)]
enum Interaction {
    None,
    Move {
        start: Pos2,
        origs: Vec<(String, Rect)>,
    },
    GroupResize {
        handle: usize,
        orig: Rect,
        origs: Vec<(String, Rect)>,
    },
    Resize {
        id: String,
        handle: usize,
        orig: Rect,
    },
    Create {
        id: String,
        start: Pos2,
    },
    Marquee {
        start: Pos2,
        end: Pos2,
        base: Vec<String>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AlignMode {
    Left,
    HCenter,
    Right,
    Top,
    VMiddle,
    Bottom,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    New,
    Open,
    Save,
    SaveAs,
    Print,
    Quit,
    Undo,
    Redo,
    Delete,
    Duplicate,
    BringToFront,
    SendToBack,
    Deselect,
    SelectAll,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    Zoom100,
    InsertImage,
    SetTool(Tool),
    Nudge(i8, i8, bool),
    ToggleHelp,
    ToggleAbout,
    Rotate,
    Copy,
    Cut,
    ToggleGrid,
    ToggleSnap,
}

#[derive(Clone, Copy)]
struct View {
    origin: Pos2,
    zoom: f32,
}

impl View {
    fn to_screen(&self, p: Pos2) -> Pos2 {
        self.origin + p.to_vec2() * self.zoom
    }
    fn to_world(&self, p: Pos2) -> Pos2 {
        ((p - self.origin) / self.zoom).to_pos2()
    }
    fn rect_to_screen(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(r.min), self.to_screen(r.max))
    }
}

// ---------------------------------------------------------------------------
// Geometry helpers
// ---------------------------------------------------------------------------

fn handle_positions(r: Rect) -> [Pos2; 8] {
    [
        r.left_top(),
        r.center_top(),
        r.right_top(),
        r.right_center(),
        r.right_bottom(),
        r.center_bottom(),
        r.left_bottom(),
        r.left_center(),
    ]
}

fn handle_hit(screen_rect: Rect, p: Pos2) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (i, hp) in handle_positions(screen_rect).iter().enumerate() {
        let d = hp.distance(p);
        if d <= 8.0 && best.map_or(true, |(_, bd)| d < bd) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
}

fn handle_cursor(handle: usize) -> CursorIcon {
    match handle {
        0 | 4 => CursorIcon::ResizeNwSe,
        2 | 6 => CursorIcon::ResizeNeSw,
        1 | 5 => CursorIcon::ResizeVertical,
        _ => CursorIcon::ResizeHorizontal,
    }
}

fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 <= f32::EPSILON {
        return p.distance(a);
    }
    let t = (((p - a).dot(ab)) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// Quarter turn clockwise about the object's center (swaps its box dimensions).
/// The result is nudged back onto the page when it would stick out but fits.
fn rotate_object(o: &mut Object, page: Vec2) {
    let r = o.bounds_rect();
    let mut nr = Rect::from_center_size(r.center(), vec2(r.height(), r.width()));
    let mut d = Vec2::ZERO;
    if nr.width() <= page.x {
        if nr.min.x < 0.0 {
            d.x = -nr.min.x;
        } else if nr.max.x > page.x {
            d.x = page.x - nr.max.x;
        }
    }
    if nr.height() <= page.y {
        if nr.min.y < 0.0 {
            d.y = -nr.min.y;
        } else if nr.max.y > page.y {
            d.y = page.y - nr.max.y;
        }
    }
    nr = nr.translate(d);
    o.set_bounds(nr);
    match o.object_type {
        ObjectType::Text | ObjectType::Image => o.rotation = (o.rotation + 90) % 360,
        ObjectType::Line => o.flip = !o.flip,
        _ => {}
    }
}

/// Smallest correction that moves one of `cands` onto one of `targets` within `thr`.
/// Returns (adjustment, target position).
fn best_adjust(cands: &[f32], targets: &[f32], thr: f32) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32)> = None;
    for &c in cands {
        for &t in targets {
            let d = t - c;
            if d.abs() <= thr && best.map_or(true, |(b, _)| d.abs() < b.abs()) {
                best = Some((d, t));
            }
        }
    }
    best
}

fn ellipse_points(c: Pos2, rx: f32, ry: f32, n: usize) -> Vec<Pos2> {
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32 * std::f32::consts::TAU;
            pos2(c.x + rx * t.cos(), c.y + ry * t.sin())
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Icons and small reusable widgets
// ---------------------------------------------------------------------------

fn draw_icon(p: &egui::Painter, c: Pos2, kind: IconKind, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    match kind {
        IconKind::Select => {
            let pts = vec![
                c + vec2(-5.0, -8.0),
                c + vec2(-5.0, 7.0),
                c + vec2(-1.5, 3.5),
                c + vec2(1.5, 9.0),
                c + vec2(4.0, 8.0),
                c + vec2(1.0, 2.5),
                c + vec2(6.0, 2.5),
            ];
            p.add(Shape::closed_line(pts, st));
        }
        IconKind::Text => {
            p.text(
                c,
                Align2::CENTER_CENTER,
                "T",
                FontId::proportional(20.0),
                color,
            );
        }
        IconKind::Image => {
            let r = Rect::from_center_size(c, vec2(18.0, 14.0));
            p.rect_stroke(r, 2.0, st);
            p.circle_filled(r.min + vec2(5.5, 4.5), 1.8, color);
            p.add(Shape::line(
                vec![
                    c + vec2(-7.0, 5.0),
                    c + vec2(-2.0, 0.0),
                    c + vec2(1.0, 3.0),
                    c + vec2(4.0, -0.5),
                    c + vec2(7.0, 5.0),
                ],
                st,
            ));
        }
        IconKind::Rectangle => {
            p.rect_stroke(Rect::from_center_size(c, vec2(17.0, 13.0)), 2.0, st);
        }
        IconKind::Ellipse => {
            p.add(Shape::closed_line(ellipse_points(c, 9.0, 7.0, 32), st));
        }
        IconKind::Line => {
            p.line_segment([c + vec2(-8.0, 8.0), c + vec2(8.0, -8.0)], st);
        }
        IconKind::Qr => {
            for (dx, dy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0)] {
                let cc = c + vec2(dx * 5.5, dy * 5.5);
                p.rect_stroke(Rect::from_center_size(cc, vec2(7.0, 7.0)), 1.0, st);
                p.rect_filled(Rect::from_center_size(cc, vec2(2.5, 2.5)), 0.0, color);
            }
            p.rect_filled(
                Rect::from_center_size(c + vec2(5.5, 5.5), vec2(3.5, 3.5)),
                0.0,
                color,
            );
        }
    }
}

fn tool_button(ui: &mut Ui, icon: IconKind, active: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
    let bg = if active {
        ACCENT_BG
    } else if resp.hovered() {
        WIDGET_HOVER
    } else {
        Color32::TRANSPARENT
    };
    let p = ui.painter();
    p.rect_filled(rect, 8.0, bg);
    if active {
        p.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, ACCENT));
    }
    draw_icon(
        p,
        rect.center(),
        icon,
        if active { Color32::WHITE } else { TEXT },
    );
    resp.on_hover_text(tip)
}

#[derive(Clone, Copy)]
enum AlignIcon {
    H(HAlign),
    V(VAlign),
    Obj(AlignMode),
}

/// Small icon button used for text and object alignment.
fn align_button(ui: &mut Ui, icon: AlignIcon, active: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 28.0), Sense::click());
    let bg = if active {
        ACCENT_BG
    } else if resp.hovered() {
        WIDGET_HOVER
    } else {
        WIDGET
    };
    let col = if active { Color32::WHITE } else { TEXT };
    let p = ui.painter();
    p.rect_filled(rect, 6.0, bg);
    if active {
        p.rect_stroke(rect, 6.0, Stroke::new(1.0_f32, ACCENT));
    }
    let c = rect.center();
    let st = Stroke::new(1.6_f32, col);
    match icon {
        AlignIcon::H(a) => {
            for (i, w) in [14.0_f32, 9.0, 14.0, 6.0].iter().enumerate() {
                let y = c.y - 6.0 + i as f32 * 4.0;
                let (x0, x1) = match a {
                    HAlign::Left => (c.x - 7.0, c.x - 7.0 + w),
                    HAlign::Center => (c.x - w / 2.0, c.x + w / 2.0),
                    HAlign::Right => (c.x + 7.0 - w, c.x + 7.0),
                };
                p.line_segment([pos2(x0, y), pos2(x1, y)], st);
            }
        }
        AlignIcon::V(a) => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(16.0, 16.0)),
                2.0,
                Stroke::new(1.0_f32, col.gamma_multiply(0.55)),
            );
            let y = match a {
                VAlign::Top => c.y - 5.0,
                VAlign::Middle => c.y,
                VAlign::Bottom => c.y + 5.0,
            };
            p.rect_filled(
                Rect::from_center_size(pos2(c.x, y), vec2(10.0, 2.5)),
                1.0,
                col,
            );
        }
        AlignIcon::Obj(m) => {
            let horizontal = matches!(m, AlignMode::Left | AlignMode::HCenter | AlignMode::Right);
            let lens = [12.0_f32, 7.0];
            let offs = [-4.5_f32, 4.5];
            let guide = Stroke::new(1.4_f32, col.gamma_multiply(0.7));
            if horizontal {
                let gx = match m {
                    AlignMode::Left => c.x - 7.0,
                    AlignMode::HCenter => c.x,
                    _ => c.x + 7.0,
                };
                p.line_segment([pos2(gx, c.y - 9.0), pos2(gx, c.y + 9.0)], guide);
                for (l, o) in lens.iter().zip(offs) {
                    let (x0, x1) = match m {
                        AlignMode::Left => (gx + 1.5, gx + 1.5 + l),
                        AlignMode::HCenter => (gx - l / 2.0, gx + l / 2.0),
                        _ => (gx - 1.5 - l, gx - 1.5),
                    };
                    p.rect_filled(
                        Rect::from_min_max(pos2(x0, c.y + o - 2.0), pos2(x1, c.y + o + 2.0)),
                        1.0,
                        col,
                    );
                }
            } else {
                let gy = match m {
                    AlignMode::Top => c.y - 7.0,
                    AlignMode::VMiddle => c.y,
                    _ => c.y + 7.0,
                };
                p.line_segment([pos2(c.x - 9.0, gy), pos2(c.x + 9.0, gy)], guide);
                for (l, o) in lens.iter().zip(offs) {
                    let (y0, y1) = match m {
                        AlignMode::Top => (gy + 1.5, gy + 1.5 + l),
                        AlignMode::VMiddle => (gy - l / 2.0, gy + l / 2.0),
                        _ => (gy - 1.5 - l, gy - 1.5),
                    };
                    p.rect_filled(
                        Rect::from_min_max(pos2(c.x + o - 2.0, y0), pos2(c.x + o + 2.0, y1)),
                        1.0,
                        col,
                    );
                }
            }
        }
    }
    resp.on_hover_text(tip)
}

fn menu_item(ui: &mut Ui, label: &str, shortcut: &str, enabled: bool) -> bool {
    let clicked = ui
        .add_enabled(enabled, egui::Button::new(label).shortcut_text(shortcut))
        .clicked();
    if clicked {
        ui.close_menu();
    }
    clicked
}

fn toolbar_button(ui: &mut Ui, label: &str, tip: &str, enabled: bool) -> bool {
    ui.add_enabled(enabled, egui::Button::new(label).min_size(vec2(0.0, 26.0)))
        .on_hover_text(tip)
        .clicked()
}

fn caption(text: &str) -> RichText {
    RichText::new(text).small().color(TEXT_WEAK)
}

fn section_header(ui: &mut Ui, title: &str) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(title.to_uppercase())
            .small()
            .strong()
            .color(TEXT_WEAK),
    );
    ui.add_space(2.0);
}

// ---------------------------------------------------------------------------
// Textures
// ---------------------------------------------------------------------------

fn decode_texture(ctx: &Context, obj: &Object) -> Option<egui::TextureHandle> {
    let data = obj.image_data.as_ref()?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.as_bytes())
        .ok()?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(
        format!("img-{}", obj.id),
        color_image,
        egui::TextureOptions::LINEAR,
    ))
}

fn draw_object(
    painter: &egui::Painter,
    ctx: &Context,
    view: View,
    obj: &Object,
    textures: &mut HashMap<String, Option<egui::TextureHandle>>,
    fonts: &FontBook,
    qr: &mut HashMap<String, Option<(usize, Vec<bool>)>>,
) {
    let r = view.rect_to_screen(obj.bounds_rect());
    let z = view.zoom;
    let stroke = if obj.stroke_width > 0.0 {
        Stroke::new(obj.stroke_width * z, obj.stroke_color.to_color())
    } else {
        Stroke::NONE
    };
    match obj.object_type {
        ObjectType::Text => {
            let pad = 6.0 * z;
            let clip = painter.clip_rect().intersect(r);
            let p = painter.with_clip_rect(clip);
            if let Some(content) = &obj.text_content {
                let color = obj.text_color.to_color();
                let rot = ((obj.rotation / 90) % 4) as u8;
                // Layout box = the unrotated box; rotated 90/270 swaps width and height.
                let (lw, lh) = if rot % 2 == 1 {
                    (r.height(), r.width())
                } else {
                    (r.width(), r.height())
                };
                let family = fonts.egui_family(&obj.font_family, obj.bold, obj.italic);
                let mut job = egui::text::LayoutJob::simple(
                    content.clone(),
                    FontId::new((obj.text_font_size * z).clamp(1.0, 1000.0), family),
                    color,
                    (lw - 2.0 * pad).max(1.0),
                );
                job.halign = match obj.text_align {
                    HAlign::Left => Align::LEFT,
                    HAlign::Center => Align::Center,
                    HAlign::Right => Align::RIGHT,
                };
                let galley = p.layout_job(job);
                // With a non-left halign, rows are laid out around x = 0, so anchor there.
                let lx = match obj.text_align {
                    HAlign::Left => pad,
                    HAlign::Center => lw / 2.0,
                    HAlign::Right => lw - pad,
                };
                let gh = galley.size().y;
                let ly = match obj.text_valign {
                    VAlign::Top => pad,
                    VAlign::Middle => lh / 2.0 - gh / 2.0,
                    VAlign::Bottom => lh - pad - gh,
                };
                // Map the local anchor into the on-page box for the rotation.
                let pos = match rot {
                    0 => r.min + vec2(lx, ly),
                    1 => pos2(r.max.x - ly, r.min.y + lx),
                    2 => pos2(r.max.x - lx, r.max.y - ly),
                    _ => pos2(r.min.x + ly, r.max.y - lx),
                };
                let angle = rot as f32 * std::f32::consts::FRAC_PI_2;
                p.add(Shape::Text(
                    egui::epaint::TextShape::new(pos, galley, color).with_angle(angle),
                ));
            }
        }
        ObjectType::QrCode => {
            painter.rect_filled(r, 0.0, Color32::WHITE);
            let data = obj.text_content.clone().unwrap_or_default();
            let entry = qr
                .entry(data.clone())
                .or_insert_with(|| render::qr_matrix(&data));
            match entry {
                Some((n, dark)) => {
                    let side = r.width().min(r.height());
                    let m = side / *n as f32;
                    let origin = r.center() - vec2(side, side) / 2.0;
                    for (i, d) in dark.iter().enumerate() {
                        if *d {
                            let (x, y) = ((i % *n) as f32, (i / *n) as f32);
                            painter.rect_filled(
                                Rect::from_min_size(origin + vec2(x * m, y * m), vec2(m, m))
                                    .expand(0.3),
                                0.0,
                                Color32::BLACK,
                            );
                        }
                    }
                }
                None => {
                    painter.rect_stroke(
                        r,
                        0.0,
                        Stroke::new(1.0_f32, Color32::from_rgb(200, 120, 120)),
                    );
                    painter.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        "No QR data",
                        FontId::proportional(13.0),
                        Color32::from_rgb(160, 90, 90),
                    );
                }
            }
        }
        ObjectType::Image => {
            let tex = textures
                .entry(obj.id.clone())
                .or_insert_with(|| decode_texture(ctx, obj))
                .clone();
            match tex {
                Some(t) => {
                    // Quad with rotated UVs so images can be turned in 90 degree steps.
                    let rot = ((obj.rotation / 90) % 4) as usize;
                    let corners = [
                        r.left_top(),
                        r.right_top(),
                        r.right_bottom(),
                        r.left_bottom(),
                    ];
                    let base = [
                        pos2(0.0, 0.0),
                        pos2(1.0, 0.0),
                        pos2(1.0, 1.0),
                        pos2(0.0, 1.0),
                    ];
                    let mut mesh = egui::Mesh::with_texture(t.id());
                    for i in 0..4 {
                        mesh.vertices.push(egui::epaint::Vertex {
                            pos: corners[i],
                            uv: base[(i + 4 - rot) % 4],
                            color: Color32::WHITE,
                        });
                    }
                    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
                    painter.add(Shape::mesh(mesh));
                }
                None => {
                    painter.rect_filled(r, 2.0, Color32::from_rgb(230, 230, 235));
                    painter.rect_stroke(
                        r,
                        2.0,
                        Stroke::new(1.0_f32, Color32::from_rgb(160, 160, 170)),
                    );
                    painter.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        "Image unavailable",
                        FontId::proportional(13.0),
                        Color32::from_rgb(110, 110, 120),
                    );
                }
            }
        }
        ObjectType::Rectangle => {
            let rounding = (obj.corner_radius * z).min(r.width().min(r.height()) / 2.0);
            if let Some(fill) = obj.rect_fill_color {
                painter.rect_filled(r, rounding, fill.to_color());
            }
            if stroke.width > 0.0 {
                painter.rect_stroke(r, rounding, stroke);
            }
        }
        ObjectType::Ellipse => {
            let n = (((r.width() + r.height()) / 6.0) as usize).clamp(24, 160);
            let pts = ellipse_points(r.center(), r.width() / 2.0, r.height() / 2.0, n);
            let fill = obj
                .rect_fill_color
                .map(|c| c.to_color())
                .unwrap_or(Color32::TRANSPARENT);
            painter.add(Shape::convex_polygon(pts, fill, stroke));
        }
        ObjectType::Line => {
            let (a, b) = obj.line_points();
            painter.line_segment([view.to_screen(a), view.to_screen(b)], stroke);
        }
    }
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

enum PrintState {
    Idle,
    Running {
        rx: std::sync::mpsc::Receiver<PrintMsg>,
        status: String,
        progress: f32,
    },
    Done(String),
    Failed(String),
}

struct PreviewData {
    tex: egui::TextureHandle,
    w: usize,
    h: usize,
}

/// Everything the print dialog needs.
struct PrintUi {
    energy: i32,
    dither: bool,
    trim: bool,
    copies: i32,
    feed: i32,
    address: String,
    state: PrintState,
    /// True when the last job was a paper feed rather than a print.
    last_was_feed: bool,
    preview: Option<PreviewData>,
    /// Hash of (project, options) the preview was rendered from.
    preview_key: u64,
    last_check: Instant,
}

impl PrintUi {
    fn new() -> Self {
        Self {
            energy: 5,
            dither: true,
            trim: true,
            copies: 1,
            feed: 80,
            address: String::new(),
            state: PrintState::Idle,
            last_was_feed: false,
            preview: None,
            preview_key: 0,
            last_check: Instant::now() - Duration::from_secs(10),
        }
    }
}

pub struct App {
    project: Project,
    path: Option<PathBuf>,
    dirty: bool,
    selected: Vec<String>,
    tool: Tool,

    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    drag_snapshot: Option<Snapshot>,
    edit_session: bool,

    interaction: Interaction,
    zoom: f32,
    pan: Vec2,
    canvas_rect: Rect,
    needs_fit: bool,
    cursor_world: Option<Pos2>,

    textures: HashMap<String, Option<egui::TextureHandle>>,
    focus_text: bool,
    show_help: bool,
    show_about: bool,
    show_print: bool,
    print: PrintUi,
    fonts: Arc<FontBook>,
    qr_cache: HashMap<String, Option<(usize, Vec<bool>)>>,
    show_grid: bool,
    snap_grid: bool,
    snap_objects: bool,
    grid_size: f32,
    guides: Vec<Guide>,
    allow_close: bool,
    toast: Option<(String, Instant, bool)>,
    last_title: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_theme(&cc.egui_ctx);
        let fonts = FontBook::install(&cc.egui_ctx);
        Self {
            project: Project::default(),
            path: None,
            dirty: false,
            selected: vec![],
            tool: Tool::Select,
            undo: vec![],
            redo: vec![],
            drag_snapshot: None,
            edit_session: false,
            interaction: Interaction::None,
            zoom: 1.0,
            pan: Vec2::ZERO,
            canvas_rect: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
            needs_fit: true,
            cursor_world: None,
            textures: HashMap::new(),
            focus_text: false,
            show_help: false,
            show_about: false,
            show_print: false,
            print: PrintUi::new(),
            fonts,
            qr_cache: HashMap::new(),
            show_grid: false,
            snap_grid: false,
            snap_objects: true,
            grid_size: 16.0,
            guides: vec![],
            allow_close: false,
            toast: None,
            last_title: String::new(),
        }
    }

    // ----- state helpers ---------------------------------------------------

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            objects: self.project.objects.clone(),
            width: self.project.width,
            height: self.project.height,
            selected: self.selected.clone(),
        }
    }

    fn restore(&mut self, s: Snapshot) {
        self.project.objects = s.objects;
        self.project.width = s.width;
        self.project.height = s.height;
        let objects = &self.project.objects;
        self.selected = s
            .selected
            .into_iter()
            .filter(|id| objects.iter().any(|o| &o.id == id))
            .collect();
    }

    fn push_undo(&mut self, snap: Snapshot) {
        self.undo.push(snap);
        if self.undo.len() > MAX_HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    fn do_undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            let cur = self.snapshot();
            self.redo.push(cur);
            self.restore(prev);
            self.dirty = true;
        }
    }

    fn do_redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            let cur = self.snapshot();
            self.undo.push(cur);
            self.restore(next);
            self.dirty = true;
        }
    }

    /// Index of the selected object, only when exactly one object is selected.
    fn selected_index(&self) -> Option<usize> {
        if self.selected.len() != 1 {
            return None;
        }
        let id = &self.selected[0];
        self.project.objects.iter().position(|o| &o.id == id)
    }

    fn is_selected(&self, id: &str) -> bool {
        self.selected.iter().any(|s| s == id)
    }

    /// Indices of all selected objects in z-order (bottom to top).
    fn selected_indices(&self) -> Vec<usize> {
        self.project
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| self.is_selected(&o.id))
            .map(|(i, _)| i)
            .collect()
    }

    fn select_only(&mut self, id: &str) {
        self.selected = vec![id.to_string()];
    }

    fn toggle_selected(&mut self, id: &str) {
        if self.is_selected(id) {
            self.selected.retain(|s| s != id);
        } else {
            self.selected.push(id.to_string());
        }
    }

    fn selection_bounds(&self) -> Option<Rect> {
        self.selected_indices()
            .into_iter()
            .map(|i| self.project.objects[i].bounds_rect())
            .reduce(|a, b| a.union(b))
    }

    fn align_selection(&mut self, mode: AlignMode) {
        let idx = self.selected_indices();
        let Some(bb) = self.selection_bounds() else {
            return;
        };
        if idx.len() < 2 {
            return;
        }
        let snap = self.snapshot();
        for i in idx {
            let o = &mut self.project.objects[i];
            let r = o.bounds_rect();
            let d = match mode {
                AlignMode::Left => vec2(bb.min.x - r.min.x, 0.0),
                AlignMode::HCenter => vec2(bb.center().x - r.center().x, 0.0),
                AlignMode::Right => vec2(bb.max.x - r.max.x, 0.0),
                AlignMode::Top => vec2(0.0, bb.min.y - r.min.y),
                AlignMode::VMiddle => vec2(0.0, bb.center().y - r.center().y),
                AlignMode::Bottom => vec2(0.0, bb.max.y - r.max.y),
            };
            o.set_bounds(r.translate(d));
        }
        if snap.objects != self.project.objects {
            self.push_undo(snap);
        }
    }

    /// Sets text alignment on every selected text object.
    fn set_text_align(&mut self, h: Option<HAlign>, v: Option<VAlign>) {
        let idx: Vec<usize> = self
            .selected_indices()
            .into_iter()
            .filter(|&i| self.project.objects[i].object_type == ObjectType::Text)
            .collect();
        if idx.is_empty() {
            return;
        }
        let snap = self.snapshot();
        for i in idx {
            let o = &mut self.project.objects[i];
            if let Some(h) = h {
                o.text_align = h;
            }
            if let Some(v) = v {
                o.text_valign = v;
            }
        }
        if snap.objects != self.project.objects {
            self.push_undo(snap);
        }
    }

    fn obj_mut(&mut self, id: &str) -> Option<&mut Object> {
        self.project.objects.iter_mut().find(|o| o.id == id)
    }

    fn show_toast(&mut self, msg: impl Into<String>, error: bool) {
        self.toast = Some((msg.into(), Instant::now(), error));
    }

    fn view(&self) -> View {
        View {
            origin: self.canvas_rect.min + self.pan,
            zoom: self.zoom,
        }
    }

    fn file_label(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".to_string())
    }

    // ----- view helpers ----------------------------------------------------

    fn zoom_at(&mut self, anchor: Vec2, new_zoom: f32) {
        let nz = new_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let k = nz / self.zoom;
        self.pan = anchor - (anchor - self.pan) * k;
        self.zoom = nz;
    }

    fn fit_view(&mut self) {
        let size = self.canvas_rect.size();
        let avail = vec2((size.x - 96.0).max(100.0), (size.y - 96.0).max(100.0));
        let z = (avail.x / self.project.width)
            .min(avail.y / self.project.height)
            .clamp(MIN_ZOOM, 2.0);
        self.zoom = z;
        self.pan = (size - vec2(self.project.width, self.project.height) * z) / 2.0;
    }

    // ----- hit testing -----------------------------------------------------

    fn hit_test(&self, wp: Pos2, zoom: f32) -> Option<String> {
        let tol = 5.0 / zoom;
        for o in self.project.objects.iter().rev() {
            let r = o.bounds_rect();
            let hit = match o.object_type {
                ObjectType::Line => {
                    let (a, b) = o.line_points();
                    dist_to_segment(wp, a, b) <= tol.max(o.stroke_width / 2.0 + 2.0 / zoom)
                }
                ObjectType::Ellipse => {
                    let rx = r.width() / 2.0 + tol;
                    let ry = r.height() / 2.0 + tol;
                    let c = r.center();
                    let nx = (wp.x - c.x) / rx.max(0.001);
                    let ny = (wp.y - c.y) / ry.max(0.001);
                    nx * nx + ny * ny <= 1.0
                }
                _ => r.expand(tol).contains(wp),
            };
            if hit {
                return Some(o.id.clone());
            }
        }
        None
    }

    // ----- object creation -------------------------------------------------

    fn default_size(kind: ObjectType) -> Vec2 {
        match kind {
            ObjectType::Text => vec2(220.0, 52.0),
            ObjectType::Line => vec2(140.0, 0.0),
            ObjectType::QrCode => vec2(120.0, 120.0),
            _ => vec2(150.0, 100.0),
        }
    }

    /// Creates an object with app-level defaults (e.g. the default font for text).
    fn new_object(&self, kind: ObjectType, bounds: Rect) -> Object {
        let mut obj = Object::new(kind, bounds);
        if kind == ObjectType::Text {
            obj.font_family = self.fonts.default_family();
        }
        obj
    }

    fn create_default_at(&mut self, kind: ObjectType, wp: Pos2) {
        let snap = self.snapshot();
        let size = Self::default_size(kind);
        let obj = self.new_object(kind, Rect::from_center_size(wp, size));
        self.selected = vec![obj.id.clone()];
        self.project.objects.push(obj);
        self.push_undo(snap);
        self.tool = Tool::Select;
        if kind == ObjectType::Text || kind == ObjectType::QrCode {
            self.focus_text = true;
        }
    }

    // ----- snapping ---------------------------------------------------------

    /// Snap lines (x or y coordinates) from the page and from objects not in `exclude`.
    fn snap_targets(&self, x_axis: bool, exclude: &[String]) -> Vec<f32> {
        let mut t = if x_axis {
            vec![0.0, self.project.width / 2.0, self.project.width]
        } else {
            vec![0.0, self.project.height / 2.0, self.project.height]
        };
        for o in &self.project.objects {
            if exclude.contains(&o.id) {
                continue;
            }
            let r = o.bounds_rect();
            if x_axis {
                t.extend([r.min.x, r.center().x, r.max.x]);
            } else {
                t.extend([r.min.y, r.center().y, r.max.y]);
            }
        }
        t
    }

    /// Snaps a point to object/page guides first, then the grid. Records smart guides.
    fn snap_point(
        &mut self,
        p: Pos2,
        zoom: f32,
        exclude: &[String],
        do_x: bool,
        do_y: bool,
    ) -> Pos2 {
        let thr = 6.0 / zoom;
        let mut out = p;
        for (x_axis, enabled) in [(true, do_x), (false, do_y)] {
            if !enabled {
                continue;
            }
            let v = if x_axis { p.x } else { p.y };
            let mut snapped = None;
            if self.snap_objects {
                let targets = self.snap_targets(x_axis, exclude);
                if let Some((adj, g)) = best_adjust(&[v], &targets, thr) {
                    snapped = Some(v + adj);
                    self.guides.push(Guide {
                        vertical: x_axis,
                        pos: g,
                    });
                }
            }
            if snapped.is_none() && self.snap_grid {
                let g = self.grid_size.max(1.0);
                snapped = Some((v / g).round() * g);
            }
            if let Some(s) = snapped {
                if x_axis {
                    out.x = s;
                } else {
                    out.y = s;
                }
            }
        }
        out
    }

    // ----- canvas interaction ---------------------------------------------

    fn begin_drag(&mut self, view: View, sp: Pos2, additive: bool, snap_on: bool) {
        let wp = view.to_world(sp);
        match self.tool.object_type() {
            None => {
                // Group resize handles (multi-selection)
                if self.selected.len() > 1 {
                    if let Some(bb) = self.selection_bounds() {
                        if let Some(h) = handle_hit(view.rect_to_screen(bb), sp) {
                            let origs = self.selected_origs();
                            self.drag_snapshot = Some(self.snapshot());
                            self.interaction = Interaction::GroupResize {
                                handle: h,
                                orig: bb,
                                origs,
                            };
                            return;
                        }
                    }
                }
                if let Some(i) = self.selected_index() {
                    let obj = &self.project.objects[i];
                    let sr = view.rect_to_screen(obj.bounds_rect());
                    if let Some(h) = handle_hit(sr, sp) {
                        let (id, orig) = (obj.id.clone(), obj.bounds_rect());
                        self.drag_snapshot = Some(self.snapshot());
                        self.interaction = Interaction::Resize {
                            id,
                            handle: h,
                            orig,
                        };
                        return;
                    }
                }
                if let Some(id) = self.hit_test(wp, view.zoom) {
                    if !self.is_selected(&id) {
                        if additive {
                            self.selected.push(id);
                        } else {
                            self.select_only(&id);
                        }
                    }
                    // Dragging any member of the selection moves the whole selection.
                    let origs = self.selected_origs();
                    self.drag_snapshot = Some(self.snapshot());
                    self.interaction = Interaction::Move { start: wp, origs };
                } else {
                    // Empty space: start a selection box.
                    if !additive {
                        self.selected.clear();
                    }
                    self.interaction = Interaction::Marquee {
                        start: wp,
                        end: wp,
                        base: self.selected.clone(),
                    };
                }
            }
            Some(kind) => {
                self.drag_snapshot = Some(self.snapshot());
                self.guides.clear();
                let start = if snap_on {
                    self.snap_point(wp, view.zoom, &[], true, true)
                } else {
                    wp
                };
                self.guides.clear();
                let obj = self.new_object(kind, Rect::from_min_size(start, Vec2::ZERO));
                let id = obj.id.clone();
                self.project.objects.push(obj);
                self.selected = vec![id.clone()];
                self.interaction = Interaction::Create { id, start };
            }
        }
    }

    fn selected_origs(&self) -> Vec<(String, Rect)> {
        self.selected_indices()
            .into_iter()
            .map(|i| {
                let o = &self.project.objects[i];
                (o.id.clone(), o.bounds_rect())
            })
            .collect()
    }

    fn update_drag(&mut self, view: View, sp: Pos2, snap_on: bool) {
        let wp = view.to_world(sp);
        self.guides.clear();
        match self.interaction.clone() {
            Interaction::None => {}
            Interaction::Move { start, origs } => {
                let mut delta = wp - start;
                if snap_on {
                    let ids: Vec<String> = origs.iter().map(|(i, _)| i.clone()).collect();
                    if let Some(bb) = origs.iter().map(|(_, r)| *r).reduce(|a, b| a.union(b)) {
                        let moved = bb.translate(delta);
                        let thr = 6.0 / view.zoom;
                        let grid = self.grid_size.max(1.0);
                        for x_axis in [true, false] {
                            let cands = if x_axis {
                                [moved.min.x, moved.center().x, moved.max.x]
                            } else {
                                [moved.min.y, moved.center().y, moved.max.y]
                            };
                            let targets = self.snap_targets(x_axis, &ids);
                            let hit = if self.snap_objects {
                                best_adjust(&cands, &targets, thr)
                            } else {
                                None
                            };
                            let adj = if let Some((adj, g)) = hit {
                                self.guides.push(Guide {
                                    vertical: x_axis,
                                    pos: g,
                                });
                                Some(adj)
                            } else if self.snap_grid {
                                let edge = cands[0];
                                Some((edge / grid).round() * grid - edge)
                            } else {
                                None
                            };
                            if let Some(a) = adj {
                                if x_axis {
                                    delta.x += a;
                                } else {
                                    delta.y += a;
                                }
                            }
                        }
                    }
                }
                for (id, orig) in origs {
                    if let Some(o) = self.obj_mut(&id) {
                        o.set_bounds(orig.translate(delta));
                    }
                }
            }
            Interaction::Marquee { start, base, .. } => {
                let area = Rect::from_two_pos(start, wp);
                self.selected = self
                    .project
                    .objects
                    .iter()
                    .filter(|o| base.contains(&o.id) || o.bounds_rect().intersects(area))
                    .map(|o| o.id.clone())
                    .collect();
                self.interaction = Interaction::Marquee {
                    start,
                    end: wp,
                    base,
                };
            }
            Interaction::Resize { id, handle, orig } => {
                let is_line = self
                    .project
                    .objects
                    .iter()
                    .any(|o| o.id == id && o.object_type == ObjectType::Line);
                let min_size = if is_line { 0.0 } else { 4.0 };
                let left = matches!(handle, 0 | 6 | 7);
                let right = matches!(handle, 2 | 3 | 4);
                let top = matches!(handle, 0 | 1 | 2);
                let bottom = matches!(handle, 4 | 5 | 6);
                let w = if snap_on {
                    self.snap_point(wp, view.zoom, &[id.clone()], left || right, top || bottom)
                } else {
                    wp
                };
                let (mut lo, mut hi) = (orig.min, orig.max);
                if left {
                    lo.x = w.x.min(hi.x - min_size);
                }
                if right {
                    hi.x = w.x.max(lo.x + min_size);
                }
                if top {
                    lo.y = w.y.min(hi.y - min_size);
                }
                if bottom {
                    hi.y = w.y.max(lo.y + min_size);
                }
                if let Some(o) = self.obj_mut(&id) {
                    o.set_bounds(Rect::from_min_max(lo, hi));
                }
            }
            Interaction::GroupResize {
                handle,
                orig,
                origs,
            } => {
                let ids: Vec<String> = origs.iter().map(|(i, _)| i.clone()).collect();
                let left = matches!(handle, 0 | 6 | 7);
                let right = matches!(handle, 2 | 3 | 4);
                let top = matches!(handle, 0 | 1 | 2);
                let bottom = matches!(handle, 4 | 5 | 6);
                let w = if snap_on {
                    self.snap_point(wp, view.zoom, &ids, left || right, top || bottom)
                } else {
                    wp
                };
                let min_size = 8.0;
                let (mut lo, mut hi) = (orig.min, orig.max);
                if left {
                    lo.x = w.x.min(hi.x - min_size);
                }
                if right {
                    hi.x = w.x.max(lo.x + min_size);
                }
                if top {
                    lo.y = w.y.min(hi.y - min_size);
                }
                if bottom {
                    hi.y = w.y.max(lo.y + min_size);
                }
                let nb = Rect::from_min_max(lo, hi);
                let sx = if orig.width() > 0.001 {
                    nb.width() / orig.width()
                } else {
                    1.0
                };
                let sy = if orig.height() > 0.001 {
                    nb.height() / orig.height()
                } else {
                    1.0
                };
                for (id, r) in origs {
                    let map =
                        |p: Pos2| nb.min + vec2((p.x - orig.min.x) * sx, (p.y - orig.min.y) * sy);
                    if let Some(o) = self.obj_mut(&id) {
                        o.set_bounds(Rect::from_min_max(map(r.min), map(r.max)));
                    }
                }
            }
            Interaction::Create { id, start } => {
                let w = if snap_on {
                    self.snap_point(wp, view.zoom, &[id.clone()], true, true)
                } else {
                    wp
                };
                if let Some(o) = self.obj_mut(&id) {
                    o.set_bounds(Rect::from_two_pos(start, w));
                    if o.object_type == ObjectType::Line {
                        o.flip = (w.x - start.x) * (w.y - start.y) < 0.0;
                    }
                }
            }
        }
    }

    fn end_drag(&mut self) {
        self.guides.clear();
        match std::mem::replace(&mut self.interaction, Interaction::None) {
            Interaction::None => {}
            Interaction::Create { id, .. } => {
                let mut focus = false;
                if let Some(o) = self.obj_mut(&id) {
                    let r = o.bounds_rect();
                    focus = matches!(o.object_type, ObjectType::Text | ObjectType::QrCode);
                    if r.width() < 6.0 && r.height() < 6.0 {
                        let size = Self::default_size(o.object_type);
                        o.set_bounds(Rect::from_min_size(r.min, size));
                    }
                }
                if let Some(s) = self.drag_snapshot.take() {
                    self.push_undo(s);
                }
                self.tool = Tool::Select;
                if focus {
                    self.focus_text = true;
                }
            }
            Interaction::Marquee { .. } => {}
            Interaction::Move { .. }
            | Interaction::Resize { .. }
            | Interaction::GroupResize { .. } => {
                if let Some(s) = self.drag_snapshot.take() {
                    if s.objects != self.project.objects {
                        self.push_undo(s);
                    }
                }
            }
        }
        self.drag_snapshot = None;
    }

    // ----- actions ---------------------------------------------------------

    fn confirm_discard(&self) -> bool {
        if !self.dirty {
            return true;
        }
        rfd::MessageDialog::new()
            .set_title("Unsaved changes")
            .set_description("This project has unsaved changes. Discard them and continue?")
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes
    }

    fn reset_project(&mut self, project: Project, path: Option<PathBuf>) {
        self.project = project;
        self.path = path;
        self.dirty = false;
        self.selected.clear();
        self.undo.clear();
        self.redo.clear();
        self.textures.clear();
        self.interaction = Interaction::None;
        self.drag_snapshot = None;
        self.needs_fit = true;
    }

    fn save(&mut self, force_dialog: bool) {
        let path = if force_dialog || self.path.is_none() {
            rfd::FileDialog::new()
                .add_filter("ppX6Edit project", &["json"])
                .set_file_name("untitled.json")
                .save_file()
        } else {
            self.path.clone()
        };
        let Some(path) = path else { return };
        let result = self
            .project
            .to_json()
            .map_err(|e| e.to_string())
            .and_then(|json| std::fs::write(&path, json).map_err(|e| e.to_string()));
        match result {
            Ok(()) => {
                self.path = Some(path);
                self.dirty = false;
                self.show_toast("Project saved", false);
            }
            Err(e) => self.show_toast(format!("Could not save: {e}"), true),
        }
    }

    fn open(&mut self) {
        if !self.confirm_discard() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .add_filter("ppX6Edit project", &["json"])
            .pick_file()
        else {
            return;
        };
        let loaded = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|s| Project::from_json(&s).map_err(|e| e.to_string()));
        match loaded {
            Ok(p) => {
                self.reset_project(p, Some(path));
                self.show_toast("Project opened", false);
            }
            Err(e) => self.show_toast(format!("Could not open file: {e}"), true),
        }
    }

    fn insert_image(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "bmp", "gif"])
            .pick_file()
        else {
            return;
        };
        let img = match image::open(&path) {
            Ok(i) => i,
            Err(e) => {
                self.show_toast(format!("Could not read image: {e}"), true);
                return;
            }
        };
        let mut buffer = vec![];
        if img
            .write_to(
                &mut std::io::Cursor::new(&mut buffer),
                image::ImageFormat::Png,
            )
            .is_err()
        {
            self.show_toast("Could not encode image", true);
            return;
        }
        let (mut w, mut h) = (img.width() as f32, img.height() as f32);
        let fit = (self.project.width * 0.8 / w)
            .min(self.project.height * 0.8 / h)
            .min(1.0);
        w *= fit;
        h *= fit;
        let center = pos2(self.project.width / 2.0, self.project.height / 2.0);
        let mut obj = Object::new(
            ObjectType::Image,
            Rect::from_center_size(center, vec2(w, h)),
        );
        obj.image_data = Some(Arc::from(
            base64::engine::general_purpose::STANDARD.encode(buffer),
        ));
        let snap = self.snapshot();
        self.selected = vec![obj.id.clone()];
        self.project.objects.push(obj);
        self.push_undo(snap);
        self.tool = Tool::Select;
    }

    /// Rotates every selected object a quarter turn clockwise (about its own center).
    fn rotate_selection(&mut self) {
        let idx = self.selected_indices();
        if idx.is_empty() {
            return;
        }
        let snap = self.snapshot();
        let page = vec2(self.project.width, self.project.height);
        for i in idx {
            rotate_object(&mut self.project.objects[i], page);
        }
        self.push_undo(snap);
    }

    /// Puts the selection on the system clipboard as text, so it can be pasted into any project.
    fn copy_selection(&mut self, ctx: &Context) -> bool {
        let idx = self.selected_indices();
        if idx.is_empty() {
            return false;
        }
        let objs: Vec<&Object> = idx.iter().map(|&i| &self.project.objects[i]).collect();
        match serde_json::to_string(&objs) {
            Ok(json) => {
                ctx.copy_text(format!("{CLIP_PREFIX}{json}"));
                self.show_toast(format!("Copied {} object(s)", objs.len()), false);
                true
            }
            Err(_) => false,
        }
    }

    /// Pastes objects copied with `copy_selection` (possibly from another project or window).
    fn paste_text(&mut self, text: &str) -> bool {
        let Some(json) = text.strip_prefix(CLIP_PREFIX) else {
            return false;
        };
        let Ok(mut objs) = serde_json::from_str::<Vec<Object>>(json) else {
            return false;
        };
        if objs.is_empty() {
            return false;
        }
        let snap = self.snapshot();
        let mut ids = vec![];
        for o in &mut objs {
            o.id = uuid::Uuid::new_v4().to_string();
            let r = o.bounds_rect().translate(vec2(16.0, 16.0));
            o.set_bounds(r);
            ids.push(o.id.clone());
        }
        let n = objs.len();
        self.project.objects.extend(objs);
        self.selected = ids;
        self.push_undo(snap);
        self.tool = Tool::Select;
        self.show_toast(format!("Pasted {n} object(s)"), false);
        true
    }

    /// Moves the selected objects to the top or bottom of the stack, keeping their relative order.
    fn reorder_selection(&mut self, to_front: bool) {
        let snap = self.snapshot();
        let (sel, rest): (Vec<Object>, Vec<Object>) = std::mem::take(&mut self.project.objects)
            .into_iter()
            .partition(|o| self.selected.contains(&o.id));
        self.project.objects = if to_front {
            rest.into_iter().chain(sel).collect()
        } else {
            sel.into_iter().chain(rest).collect()
        };
        if snap.objects != self.project.objects {
            self.push_undo(snap);
        }
    }

    fn run_action(&mut self, ctx: &Context, action: Action) {
        match action {
            Action::New => {
                if self.confirm_discard() {
                    self.reset_project(Project::default(), None);
                }
            }
            Action::Open => self.open(),
            Action::Save => self.save(false),
            Action::SaveAs => self.save(true),
            Action::Quit => {
                if self.confirm_discard() {
                    self.allow_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Action::Undo => self.do_undo(),
            Action::Redo => self.do_redo(),
            Action::Delete => {
                if !self.selected.is_empty() {
                    let snap = self.snapshot();
                    let sel = std::mem::take(&mut self.selected);
                    self.project.objects.retain(|o| !sel.contains(&o.id));
                    self.push_undo(snap);
                }
            }
            Action::Duplicate => {
                let idx = self.selected_indices();
                if !idx.is_empty() {
                    let snap = self.snapshot();
                    let mut new_ids = vec![];
                    for i in idx {
                        let mut copy = self.project.objects[i].clone();
                        copy.id = uuid::Uuid::new_v4().to_string();
                        let r = copy.bounds_rect().translate(vec2(16.0, 16.0));
                        copy.set_bounds(r);
                        new_ids.push(copy.id.clone());
                        self.project.objects.push(copy);
                    }
                    self.selected = new_ids;
                    self.push_undo(snap);
                }
            }
            Action::BringToFront => self.reorder_selection(true),
            Action::SendToBack => self.reorder_selection(false),
            Action::Deselect => {
                self.selected.clear();
                self.tool = Tool::Select;
            }
            Action::SelectAll => {
                self.selected = self.project.objects.iter().map(|o| o.id.clone()).collect();
                self.tool = Tool::Select;
            }
            Action::ZoomIn | Action::ZoomOut | Action::Zoom100 => {
                let anchor = self.canvas_rect.size() / 2.0;
                let target = match action {
                    Action::ZoomIn => self.zoom * 1.25,
                    Action::ZoomOut => self.zoom / 1.25,
                    _ => 1.0,
                };
                self.zoom_at(anchor, target);
            }
            Action::ZoomFit => self.needs_fit = true,
            Action::InsertImage => self.insert_image(),
            Action::SetTool(t) => self.tool = t,
            Action::Nudge(dx, dy, big) => {
                let idx = self.selected_indices();
                if !idx.is_empty() {
                    let step = if big { 10.0 } else { 1.0 };
                    let snap = self.snapshot();
                    for i in idx {
                        let o = &mut self.project.objects[i];
                        let r = o
                            .bounds_rect()
                            .translate(vec2(dx as f32 * step, dy as f32 * step));
                        o.set_bounds(r);
                    }
                    self.push_undo(snap);
                }
            }
            Action::ToggleHelp => self.show_help = !self.show_help,
            Action::ToggleAbout => self.show_about = !self.show_about,
            Action::Rotate => self.rotate_selection(),
            Action::Copy => {
                self.copy_selection(ctx);
            }
            Action::Cut => {
                if self.copy_selection(ctx) {
                    self.run_action(ctx, Action::Delete);
                }
            }
            Action::ToggleGrid => self.show_grid = !self.show_grid,
            Action::ToggleSnap => self.snap_grid = !self.snap_grid,
            Action::Print => {
                if !matches!(self.print.state, PrintState::Running { .. }) {
                    self.print.state = PrintState::Idle;
                }
                self.print.preview_key = 0;
                self.show_print = true;
            }
        }
    }

    // ----- keyboard --------------------------------------------------------

    fn handle_shortcuts(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        let typing = ctx.wants_keyboard_input();
        let has_sel = !self.selected.is_empty();
        if !typing {
            // Ctrl+C / X / V arrive as events (paste carries the clipboard text).
            let events = ctx.input(|i| i.events.clone());
            for ev in events {
                match ev {
                    egui::Event::Copy => {
                        self.copy_selection(ctx);
                    }
                    egui::Event::Cut => {
                        if self.copy_selection(ctx) {
                            actions.push(Action::Delete);
                        }
                    }
                    egui::Event::Paste(text) => {
                        self.paste_text(&text);
                    }
                    _ => {}
                }
            }
        }
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
                actions.push(Action::SaveAs);
            }
            if i.consume_key(Modifiers::COMMAND, Key::S) {
                actions.push(Action::Save);
            }
            if i.consume_key(Modifiers::COMMAND, Key::O) {
                actions.push(Action::Open);
            }
            if i.consume_key(Modifiers::COMMAND, Key::P) {
                actions.push(Action::Print);
            }
            if i.consume_key(Modifiers::COMMAND, Key::N) {
                actions.push(Action::New);
            }
            if typing {
                return;
            }
            if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || i.consume_key(Modifiers::COMMAND, Key::Y)
            {
                actions.push(Action::Redo);
            }
            if i.consume_key(Modifiers::COMMAND, Key::Z) {
                actions.push(Action::Undo);
            }
            if i.consume_key(Modifiers::COMMAND, Key::R) {
                actions.push(Action::Rotate);
            }
            if i.consume_key(Modifiers::COMMAND, Key::A) {
                actions.push(Action::SelectAll);
            }
            if i.consume_key(Modifiers::COMMAND, Key::D) {
                actions.push(Action::Duplicate);
            }
            if i.consume_key(Modifiers::COMMAND, Key::Equals)
                || i.consume_key(Modifiers::COMMAND, Key::Plus)
            {
                actions.push(Action::ZoomIn);
            }
            if i.consume_key(Modifiers::COMMAND, Key::Minus) {
                actions.push(Action::ZoomOut);
            }
            if i.consume_key(Modifiers::COMMAND, Key::Num0) {
                actions.push(Action::ZoomFit);
            }
            if i.consume_key(Modifiers::COMMAND, Key::Num1) {
                actions.push(Action::Zoom100);
            }
            if i.modifiers.command || i.modifiers.alt {
                return;
            }
            let tools = [
                (Key::V, Tool::Select),
                (Key::T, Tool::Text),
                (Key::R, Tool::Rectangle),
                (Key::E, Tool::Ellipse),
                (Key::L, Tool::Line),
                (Key::Q, Tool::Qr),
            ];
            for (k, t) in tools {
                if i.key_pressed(k) {
                    actions.push(Action::SetTool(t));
                }
            }
            if i.key_pressed(Key::I) {
                actions.push(Action::InsertImage);
            }
            if i.key_pressed(Key::F1) {
                actions.push(Action::ToggleHelp);
            }
            if i.key_pressed(Key::Escape) {
                actions.push(Action::Deselect);
            }
            if has_sel {
                if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                    actions.push(Action::Delete);
                }
                let big = i.modifiers.shift;
                if i.key_pressed(Key::ArrowLeft) {
                    actions.push(Action::Nudge(-1, 0, big));
                }
                if i.key_pressed(Key::ArrowRight) {
                    actions.push(Action::Nudge(1, 0, big));
                }
                if i.key_pressed(Key::ArrowUp) {
                    actions.push(Action::Nudge(0, -1, big));
                }
                if i.key_pressed(Key::ArrowDown) {
                    actions.push(Action::Nudge(0, 1, big));
                }
            }
        });
    }

    // ----- panels ----------------------------------------------------------

    fn menu_bar(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        let has_sel = !self.selected.is_empty();
        let (can_undo, can_redo) = (!self.undo.is_empty(), !self.redo.is_empty());
        egui::TopBottomPanel::top("menu_bar")
            .frame(
                egui::Frame::none()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(8.0, 3.0)),
            )
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.label(RichText::new("ppX6Edit").strong().color(ACCENT));
                    ui.add_space(6.0);
                    ui.menu_button("File", |ui| {
                        ui.set_min_width(210.0);
                        if menu_item(ui, "New", "Ctrl+N", true) {
                            actions.push(Action::New);
                        }
                        if menu_item(ui, "Open...", "Ctrl+O", true) {
                            actions.push(Action::Open);
                        }
                        ui.separator();
                        if menu_item(ui, "Save", "Ctrl+S", true) {
                            actions.push(Action::Save);
                        }
                        if menu_item(ui, "Save As...", "Ctrl+Shift+S", true) {
                            actions.push(Action::SaveAs);
                        }
                        ui.separator();
                        if menu_item(ui, "Print...", "Ctrl+P", true) {
                            actions.push(Action::Print);
                        }
                        ui.separator();
                        if menu_item(ui, "Exit", "", true) {
                            actions.push(Action::Quit);
                        }
                    });
                    ui.menu_button("Edit", |ui| {
                        ui.set_min_width(210.0);
                        if menu_item(ui, "Undo", "Ctrl+Z", can_undo) {
                            actions.push(Action::Undo);
                        }
                        if menu_item(ui, "Redo", "Ctrl+Y", can_redo) {
                            actions.push(Action::Redo);
                        }
                        ui.separator();
                        if menu_item(ui, "Cut", "Ctrl+X", has_sel) {
                            actions.push(Action::Cut);
                        }
                        if menu_item(ui, "Copy", "Ctrl+C", has_sel) {
                            actions.push(Action::Copy);
                        }
                        ui.add_enabled(false, egui::Button::new("Paste").shortcut_text("Ctrl+V"))
                            .on_disabled_hover_text(
                                "Use Ctrl+V to paste objects copied from any ppX6Edit project",
                            );
                        ui.separator();
                        if menu_item(ui, "Select All", "Ctrl+A", true) {
                            actions.push(Action::SelectAll);
                        }
                        if menu_item(ui, "Duplicate", "Ctrl+D", has_sel) {
                            actions.push(Action::Duplicate);
                        }
                        if menu_item(ui, "Delete", "Del", has_sel) {
                            actions.push(Action::Delete);
                        }
                        if menu_item(ui, "Deselect", "Esc", has_sel) {
                            actions.push(Action::Deselect);
                        }
                    });
                    ui.menu_button("Insert", |ui| {
                        ui.set_min_width(210.0);
                        for t in [
                            Tool::Text,
                            Tool::Rectangle,
                            Tool::Ellipse,
                            Tool::Line,
                            Tool::Qr,
                        ] {
                            if menu_item(ui, t.label(), t.shortcut(), true) {
                                actions.push(Action::SetTool(t));
                            }
                        }
                        ui.separator();
                        if menu_item(ui, "Image...", "I", true) {
                            actions.push(Action::InsertImage);
                        }
                    });
                    ui.menu_button("Arrange", |ui| {
                        ui.set_min_width(210.0);
                        if menu_item(ui, "Bring to Front", "", has_sel) {
                            actions.push(Action::BringToFront);
                        }
                        if menu_item(ui, "Send to Back", "", has_sel) {
                            actions.push(Action::SendToBack);
                        }
                        ui.separator();
                        if menu_item(ui, "Rotate 90 degrees", "Ctrl+R", has_sel) {
                            actions.push(Action::Rotate);
                        }
                    });
                    ui.menu_button("View", |ui| {
                        ui.set_min_width(210.0);
                        if menu_item(ui, "Zoom In", "Ctrl +", true) {
                            actions.push(Action::ZoomIn);
                        }
                        if menu_item(ui, "Zoom Out", "Ctrl -", true) {
                            actions.push(Action::ZoomOut);
                        }
                        if menu_item(ui, "Actual Size (100%)", "Ctrl+1", true) {
                            actions.push(Action::Zoom100);
                        }
                        if menu_item(ui, "Fit to Window", "Ctrl+0", true) {
                            actions.push(Action::ZoomFit);
                        }
                        ui.separator();
                        ui.checkbox(&mut self.show_grid, "Show grid");
                        ui.checkbox(&mut self.snap_grid, "Snap to grid");
                        ui.checkbox(&mut self.snap_objects, "Smart guides (snap to objects)");
                        ui.horizontal(|ui| {
                            ui.label("Grid size");
                            ui.add(
                                egui::DragValue::new(&mut self.grid_size)
                                    .range(2.0..=100.0)
                                    .suffix(" px"),
                            );
                        });
                    });
                    ui.menu_button("Help", |ui| {
                        if menu_item(ui, "Keyboard Shortcuts", "F1", true) {
                            actions.push(Action::ToggleHelp);
                        }
                        if menu_item(ui, "About / Support ppX6Edit", "", true) {
                            actions.push(Action::ToggleAbout);
                        }
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let name = self.file_label();
                        let label = if self.dirty {
                            RichText::new(format!("{name}  (unsaved)"))
                                .color(Color32::from_rgb(235, 190, 90))
                        } else {
                            RichText::new(name).color(TEXT_WEAK)
                        };
                        ui.label(label);
                    });
                });
            });
    }

    fn action_bar(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        let has_sel = !self.selected.is_empty();
        let (can_undo, can_redo) = (!self.undo.is_empty(), !self.redo.is_empty());
        egui::TopBottomPanel::top("action_bar")
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(36, 37, 42))
                    .inner_margin(Margin::symmetric(10.0, 5.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if toolbar_button(ui, "Undo", "Undo (Ctrl+Z)", can_undo) {
                        actions.push(Action::Undo);
                    }
                    if toolbar_button(ui, "Redo", "Redo (Ctrl+Y)", can_redo) {
                        actions.push(Action::Redo);
                    }
                    ui.separator();
                    if toolbar_button(ui, "Duplicate", "Duplicate selection (Ctrl+D)", has_sel) {
                        actions.push(Action::Duplicate);
                    }
                    if toolbar_button(ui, "To Front", "Bring to front", has_sel) {
                        actions.push(Action::BringToFront);
                    }
                    if toolbar_button(ui, "To Back", "Send to back", has_sel) {
                        actions.push(Action::SendToBack);
                    }
                    let del = ui
                        .add_enabled(
                            has_sel,
                            egui::Button::new(RichText::new("Delete").color(if has_sel { DANGER } else { TEXT_WEAK }))
                                .min_size(vec2(0.0, 26.0)),
                        )
                        .on_hover_text("Delete selection (Del)");
                    if del.clicked() {
                        actions.push(Action::Delete);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toolbar_button(ui, "Fit", "Fit page to window (Ctrl+0)", true) {
                            actions.push(Action::ZoomFit);
                        }
                        if toolbar_button(ui, "+", "Zoom in (Ctrl +)", true) {
                            actions.push(Action::ZoomIn);
                        }
                        let pct = format!("{:.0}%", self.zoom * 100.0);
                        if ui
                            .add(egui::Button::new(pct).min_size(vec2(56.0, 26.0)))
                            .on_hover_text("Reset to 100% (Ctrl+1)")
                            .clicked()
                        {
                            actions.push(Action::Zoom100);
                        }
                        if toolbar_button(ui, "-", "Zoom out (Ctrl -)", true) {
                            actions.push(Action::ZoomOut);
                        }
                        ui.separator();
                        if ui
                            .selectable_label(self.snap_grid, "Snap")
                            .on_hover_text("Snap to grid (smart guides stay on; hold Alt to bypass all snapping)")
                            .clicked()
                        {
                            actions.push(Action::ToggleSnap);
                        }
                        if ui
                            .selectable_label(self.show_grid, "Grid")
                            .on_hover_text("Show grid")
                            .clicked()
                        {
                            actions.push(Action::ToggleGrid);
                        }
                    });
                });
            });
    }

    fn status_bar(&mut self, ctx: &Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(26.0)
            .frame(
                egui::Frame::none()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(12.0, 4.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(caption(self.tool.hint()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let sel = self.selected.len();
                        ui.label(caption(&format!(
                            "{} object(s)  |  {} selected",
                            self.project.objects.len(),
                            sel
                        )));
                        ui.separator();
                        let pos = match self.cursor_world {
                            Some(p) => format!("x {:.0}   y {:.0}", p.x, p.y),
                            None => "x -   y -".to_string(),
                        };
                        ui.label(caption(&pos));
                    });
                });
            });
    }

    fn tool_panel(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        egui::SidePanel::left("tool_panel")
            .resizable(false)
            .exact_width(60.0)
            .frame(
                egui::Frame::none()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(8.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for t in [
                        Tool::Select,
                        Tool::Text,
                        Tool::Rectangle,
                        Tool::Ellipse,
                        Tool::Line,
                        Tool::Qr,
                    ] {
                        let tip = format!("{} ({})", t.label(), t.shortcut());
                        if tool_button(ui, t.icon(), self.tool == t, &tip).clicked() {
                            actions.push(Action::SetTool(t));
                        }
                    }
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(6.0);
                    if tool_button(ui, IconKind::Image, false, "Insert image... (I)").clicked() {
                        actions.push(Action::InsertImage);
                    }
                });
            });
    }

    fn inspector_panel(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        egui::SidePanel::right("inspector")
            .resizable(true)
            .default_width(280.0)
            .width_range(240.0..=420.0)
            .frame(
                egui::Frame::none()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(14.0, 10.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        match self.selected_index() {
                            Some(i) => self.object_properties(ui, i),
                            None if self.selected.len() > 1 => self.multi_properties(ui, actions),
                            None => self.page_properties(ui),
                        }
                        ui.add_space(10.0);
                        ui.separator();
                        self.layers_section(ui, actions);
                    });
            });
    }

    /// Applies an edit made through the inspector; coalesces one editing
    /// gesture (a drag or a focused text field) into a single undo step.
    fn commit_inspector_edit(&mut self, before: Snapshot) {
        if !self.edit_session {
            self.push_undo(before);
            self.edit_session = true;
        }
        self.dirty = true;
    }

    fn page_properties(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Page").heading());
        ui.label(caption(
            "Nothing selected. Pick an object to edit its properties.",
        ));
        ui.add_space(8.0);
        section_header(ui, "Page size");
        let before = self.snapshot();
        let (mut w, mut h) = (self.project.width, self.project.height);
        let mut changed = false;
        egui::Grid::new("page_size")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label("Width");
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut w)
                            .speed(1.0)
                            .max_decimals(1)
                            .range(16.0..=8000.0)
                            .suffix(" px"),
                    )
                    .changed();
                ui.end_row();
                ui.label("Height");
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut h)
                            .speed(1.0)
                            .max_decimals(1)
                            .range(16.0..=8000.0)
                            .suffix(" px"),
                    )
                    .changed();
                ui.end_row();
            });
        ui.add_space(4.0);
        ui.label(caption("Printer presets (the paper is 384 dots wide)"));
        ui.horizontal_wrapped(|ui| {
            for (label, preset_h) in [
                ("384 x 200", 200.0_f32),
                ("384 x 300", 300.0),
                ("384 x 400", 400.0),
            ] {
                if ui
                    .button(label)
                    .on_hover_text("A 384 px wide page prints 1:1 on the X6")
                    .clicked()
                {
                    w = 384.0;
                    h = preset_h;
                    changed = true;
                }
            }
        });
        let content_bottom = self
            .project
            .objects
            .iter()
            .map(|o| o.bounds_rect().max.y)
            .fold(0.0_f32, f32::max);
        let has_objects = !self.project.objects.is_empty();
        if ui
            .add_enabled(has_objects, egui::Button::new("Fit height to content"))
            .on_hover_text(
                "Shrink the page to the lowest object plus a margin, so no paper is wasted",
            )
            .clicked()
        {
            h = (content_bottom + 12.0).max(16.0);
            changed = true;
        }
        if changed {
            self.project.width = w;
            self.project.height = h;
            self.commit_inspector_edit(before);
        }
    }

    fn object_properties(&mut self, ui: &mut Ui, idx: usize) {
        let before = self.snapshot();
        let mut obj = self.project.objects[idx].clone();
        let kind = obj.object_type;
        let mut changed = false;

        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            draw_icon(ui.painter(), rect.center(), kind.icon(), ACCENT);
            ui.label(RichText::new(kind.label()).heading());
        });

        // --- Position & size
        section_header(ui, "Position & size");
        let b = obj.bounds_rect();
        let (mut x, mut y, mut w, mut h) = (b.min.x, b.min.y, b.width(), b.height());
        let mut geom = false;
        egui::Grid::new("geom")
            .num_columns(4)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label("X");
                geom |= ui
                    .add(egui::DragValue::new(&mut x).speed(1.0).max_decimals(1))
                    .changed();
                ui.label("Y");
                geom |= ui
                    .add(egui::DragValue::new(&mut y).speed(1.0).max_decimals(1))
                    .changed();
                ui.end_row();
                ui.label("W");
                geom |= ui
                    .add(
                        egui::DragValue::new(&mut w)
                            .speed(1.0)
                            .max_decimals(1)
                            .range(0.0..=20000.0),
                    )
                    .changed();
                ui.label("H");
                geom |= ui
                    .add(
                        egui::DragValue::new(&mut h)
                            .speed(1.0)
                            .max_decimals(1)
                            .range(0.0..=20000.0),
                    )
                    .changed();
                ui.end_row();
            });
        if geom {
            obj.set_bounds(Rect::from_min_size(pos2(x, y), vec2(w, h)));
            changed = true;
        }
        let page_size = vec2(self.project.width, self.project.height);
        ui.horizontal(|ui| {
            if ui
                .button("Rotate 90°")
                .on_hover_text("Rotate clockwise (Ctrl+R)")
                .clicked()
            {
                rotate_object(&mut obj, page_size);
                changed = true;
            }
            if matches!(kind, ObjectType::Text | ObjectType::Image) && obj.rotation != 0 {
                ui.label(caption(&format!("rotated {}°", obj.rotation)));
            }
        });

        // --- QR code
        if kind == ObjectType::QrCode {
            section_header(ui, "QR code");
            ui.label(caption("Data (text or URL)"));
            let mut content = obj.text_content.clone().unwrap_or_default();
            let te = ui.add(
                egui::TextEdit::multiline(&mut content)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("https://example.com"),
            );
            if self.focus_text {
                te.request_focus();
                self.focus_text = false;
            }
            if te.changed() {
                obj.text_content = Some(content);
                changed = true;
            }
            match render::qr_matrix(obj.text_content.as_deref().unwrap_or("")) {
                None => {
                    ui.label(caption(
                        "Enter some data. Very long data does not fit in a QR code.",
                    ));
                }
                Some((n, _)) => {
                    let br = obj.bounds_rect();
                    let side_dots = br.width().min(br.height()) * render::PAPER_WIDTH as f32
                        / self.project.width;
                    let module = (side_dots / n as f32).floor();
                    let warn = if module < 2.0 {
                        "  Too small to scan reliably: make it bigger."
                    } else {
                        ""
                    };
                    ui.label(caption(&format!(
                        "{n} x {n} modules, {module:.0} dot(s) per module when printed.{warn}"
                    )));
                }
            }
        }

        // --- Text
        if kind == ObjectType::Text {
            section_header(ui, "Text");
            let mut content = obj.text_content.clone().unwrap_or_default();
            let te = ui.add(
                egui::TextEdit::multiline(&mut content)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("Type your text"),
            );
            if self.focus_text {
                te.request_focus();
                self.focus_text = false;
            }
            if te.changed() {
                obj.text_content = Some(content);
                changed = true;
            }
            ui.add_space(4.0);
            ui.label(caption("Font"));
            let styles = self.fonts.has_styles(&obj.font_family);
            ui.horizontal(|ui| {
                let current = if obj.font_family.is_empty() {
                    "Default".to_string()
                } else {
                    obj.font_family.clone()
                };
                egui::ComboBox::from_id_source("font_family")
                    .selected_text(current)
                    .width(140.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(obj.font_family.is_empty(), "Default")
                            .clicked()
                            && !obj.font_family.is_empty()
                        {
                            obj.font_family.clear();
                            changed = true;
                        }
                        for fam in &self.fonts.families {
                            let sel = obj.font_family == fam.name;
                            if ui.selectable_label(sel, fam.name).clicked() && !sel {
                                obj.font_family = fam.name.to_string();
                                changed = true;
                            }
                        }
                    });
                ui.add_enabled_ui(styles, |ui| {
                    if ui
                        .selectable_label(obj.bold, RichText::new("B").strong())
                        .on_hover_text("Bold")
                        .clicked()
                    {
                        obj.bold = !obj.bold;
                        changed = true;
                    }
                    if ui
                        .selectable_label(obj.italic, RichText::new("I").italics())
                        .on_hover_text("Italic")
                        .clicked()
                    {
                        obj.italic = !obj.italic;
                        changed = true;
                    }
                });
            });
            if !styles {
                ui.label(caption("Pick a font family to enable bold and italic."));
            }
            ui.add_space(4.0);
            ui.label(caption("Font size"));
            let mut size = obj.text_font_size;
            if ui
                .add(egui::Slider::new(&mut size, 8.0..=200.0).suffix(" px"))
                .changed()
            {
                obj.text_font_size = size;
                changed = true;
            }
            ui.label(caption("Alignment"));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (a, tip) in [
                    (HAlign::Left, "Align left"),
                    (HAlign::Center, "Align center"),
                    (HAlign::Right, "Align right"),
                ] {
                    if align_button(ui, AlignIcon::H(a), obj.text_align == a, tip).clicked()
                        && obj.text_align != a
                    {
                        obj.text_align = a;
                        changed = true;
                    }
                }
                ui.add_space(10.0);
                for (v, tip) in [
                    (VAlign::Top, "Align to top"),
                    (VAlign::Middle, "Align to middle"),
                    (VAlign::Bottom, "Align to bottom"),
                ] {
                    if align_button(ui, AlignIcon::V(v), obj.text_valign == v, tip).clicked()
                        && obj.text_valign != v
                    {
                        obj.text_valign = v;
                        changed = true;
                    }
                }
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(caption("Color"));
                let mut c = obj.text_color.to_color();
                if ui.color_edit_button_srgba(&mut c).changed() {
                    obj.text_color = SerializableColor::from_color(c);
                    changed = true;
                }
            });
        }

        // --- Appearance
        if matches!(
            kind,
            ObjectType::Rectangle | ObjectType::Ellipse | ObjectType::Line
        ) {
            section_header(ui, "Appearance");
            if kind != ObjectType::Line {
                ui.horizontal(|ui| {
                    let mut has_fill = obj.rect_fill_color.is_some();
                    if ui.checkbox(&mut has_fill, "Fill").changed() {
                        obj.rect_fill_color = if has_fill {
                            Some(SerializableColor::from_color(Color32::from_rgb(
                                214, 226, 250,
                            )))
                        } else {
                            None
                        };
                        changed = true;
                    }
                    if let Some(fc) = obj.rect_fill_color {
                        let mut c = fc.to_color();
                        if ui.color_edit_button_srgba(&mut c).changed() {
                            obj.rect_fill_color = Some(SerializableColor::from_color(c));
                            changed = true;
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.label(if kind == ObjectType::Line {
                    "Color"
                } else {
                    "Outline"
                });
                let mut c = obj.stroke_color.to_color();
                if ui.color_edit_button_srgba(&mut c).changed() {
                    obj.stroke_color = SerializableColor::from_color(c);
                    changed = true;
                }
            });
            ui.label(caption("Line width"));
            let mut sw = obj.stroke_width;
            if ui
                .add(egui::Slider::new(&mut sw, 0.0..=30.0).suffix(" px"))
                .changed()
            {
                obj.stroke_width = sw;
                changed = true;
            }
            if kind == ObjectType::Rectangle {
                ui.label(caption("Corner radius"));
                let mut cr = obj.corner_radius;
                if ui
                    .add(egui::Slider::new(&mut cr, 0.0..=100.0).suffix(" px"))
                    .changed()
                {
                    obj.corner_radius = cr;
                    changed = true;
                }
            }
        }

        if changed {
            self.project.objects[idx] = obj;
            self.commit_inspector_edit(before);
        }
    }

    fn multi_properties(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let n = self.selected.len();
        ui.label(RichText::new(format!("{n} objects")).heading());
        ui.label(caption(
            "Shift/Ctrl+click adds or removes objects. Drag on empty space for a selection box.",
        ));

        if let Some(bb) = self.selection_bounds() {
            section_header(ui, "Selection bounds");
            ui.label(caption(&format!(
                "X {:.0}   Y {:.0}   W {:.0}   H {:.0}",
                bb.min.x,
                bb.min.y,
                bb.width(),
                bb.height()
            )));
        }

        section_header(ui, "Align objects");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let modes = [
                (AlignMode::Left, "Align left edges"),
                (AlignMode::HCenter, "Align horizontal centers"),
                (AlignMode::Right, "Align right edges"),
                (AlignMode::Top, "Align top edges"),
                (AlignMode::VMiddle, "Align vertical centers"),
                (AlignMode::Bottom, "Align bottom edges"),
            ];
            for (i, (m, tip)) in modes.into_iter().enumerate() {
                if i == 3 {
                    ui.add_space(8.0);
                }
                if align_button(ui, AlignIcon::Obj(m), false, tip).clicked() {
                    self.align_selection(m);
                }
            }
        });

        let texts: Vec<(HAlign, VAlign)> = self
            .selected_indices()
            .into_iter()
            .map(|i| &self.project.objects[i])
            .filter(|o| o.object_type == ObjectType::Text)
            .map(|o| (o.text_align, o.text_valign))
            .collect();
        if !texts.is_empty() {
            section_header(ui, &format!("Text alignment ({} text)", texts.len()));
            let all_h = |a: HAlign| texts.iter().all(|t| t.0 == a);
            let all_v = |v: VAlign| texts.iter().all(|t| t.1 == v);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (a, tip) in [
                    (HAlign::Left, "Align text left"),
                    (HAlign::Center, "Align text center"),
                    (HAlign::Right, "Align text right"),
                ] {
                    if align_button(ui, AlignIcon::H(a), all_h(a), tip).clicked() {
                        self.set_text_align(Some(a), None);
                    }
                }
                ui.add_space(10.0);
                for (v, tip) in [
                    (VAlign::Top, "Align text to top"),
                    (VAlign::Middle, "Align text to middle"),
                    (VAlign::Bottom, "Align text to bottom"),
                ] {
                    if align_button(ui, AlignIcon::V(v), all_v(v), tip).clicked() {
                        self.set_text_align(None, Some(v));
                    }
                }
            });
        }

        section_header(ui, "Actions");
        ui.horizontal(|ui| {
            if ui.button("Duplicate").clicked() {
                actions.push(Action::Duplicate);
            }
            if ui.button(RichText::new("Delete").color(DANGER)).clicked() {
                actions.push(Action::Delete);
            }
        });
    }

    fn layers_section(&mut self, ui: &mut Ui, _actions: &mut Vec<Action>) {
        section_header(ui, &format!("Layers ({})", self.project.objects.len()));
        if self.project.objects.is_empty() {
            ui.label(caption(
                "No objects yet. Use the tools on the left to add some.",
            ));
            return;
        }
        let rows: Vec<(String, ObjectType, String)> = self
            .project
            .objects
            .iter()
            .rev()
            .map(|o| (o.id.clone(), o.object_type, o.display_name()))
            .collect();
        for (id, kind, name) in rows {
            let is_sel = self.is_selected(&id);
            let (rect, resp) =
                ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
            let p = ui.painter();
            if is_sel {
                p.rect_filled(rect, 6.0, ACCENT_BG);
                p.rect_stroke(rect, 6.0, Stroke::new(1.0_f32, ACCENT));
            } else if resp.hovered() {
                p.rect_filled(rect, 6.0, WIDGET_HOVER);
            }
            draw_icon(
                p,
                pos2(rect.min.x + 18.0, rect.center().y),
                kind.icon(),
                if is_sel { Color32::WHITE } else { TEXT_WEAK },
            );
            p.text(
                pos2(rect.min.x + 38.0, rect.center().y),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(13.5),
                if is_sel { Color32::WHITE } else { TEXT },
            );
            if resp.clicked() {
                let additive = ui.input(|i| i.modifiers.shift || i.modifiers.command);
                if additive {
                    self.toggle_selected(&id);
                } else {
                    self.select_only(&id);
                }
                self.tool = Tool::Select;
            }
        }
    }

    // ----- canvas ----------------------------------------------------------

    fn canvas_ui(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let ctx = ui.ctx().clone();
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        self.canvas_rect = rect;
        if self.needs_fit {
            self.fit_view();
            self.needs_fit = false;
        }
        let space = ctx.input(|i| i.key_down(Key::Space)) && !ctx.wants_keyboard_input();

        // --- zoom & scroll
        if let Some(hp) = response.hover_pos() {
            let (zd, scroll) = ctx.input(|i| (i.zoom_delta(), i.smooth_scroll_delta));
            if (zd - 1.0).abs() > 1e-4 {
                self.zoom_at(hp - rect.min, self.zoom * zd);
            } else if scroll != Vec2::ZERO {
                self.pan += scroll;
            }
        }

        // --- panning
        let panning = response.dragged_by(PointerButton::Middle)
            || (space && response.dragged_by(PointerButton::Primary));
        if panning {
            self.pan += response.drag_delta();
        }

        let view = self.view();
        self.cursor_world = response.hover_pos().map(|p| view.to_world(p));

        // --- pointer interaction
        let additive = ctx.input(|i| i.modifiers.shift || i.modifiers.command);
        let snap_on = !ctx.input(|i| i.modifiers.alt);
        if !space {
            if response.drag_started_by(PointerButton::Primary) {
                let start = ctx
                    .input(|i| i.pointer.press_origin())
                    .or_else(|| response.interact_pointer_pos());
                if let Some(sp) = start {
                    self.begin_drag(view, sp, additive, snap_on);
                }
            }
            if response.dragged_by(PointerButton::Primary) {
                if let Some(sp) = response.interact_pointer_pos() {
                    self.update_drag(view, sp, snap_on);
                }
            }
            if response.clicked_by(PointerButton::Primary) {
                if let Some(sp) = response.interact_pointer_pos() {
                    let wp = view.to_world(sp);
                    match self.tool.object_type() {
                        Some(kind) => self.create_default_at(kind, wp),
                        None => match self.hit_test(wp, view.zoom) {
                            Some(id) if additive => self.toggle_selected(&id),
                            Some(id) => self.select_only(&id),
                            None if additive => {}
                            None => self.selected.clear(),
                        },
                    }
                }
            }
        }
        if response.drag_stopped() {
            self.end_drag();
        }
        if response.double_clicked() {
            if let Some(i) = self.selected_index() {
                if self.project.objects[i].object_type == ObjectType::Text {
                    self.focus_text = true;
                }
            }
        }
        if response.secondary_clicked() {
            if let Some(sp) = response.interact_pointer_pos() {
                match self.hit_test(view.to_world(sp), view.zoom) {
                    // Right-clicking inside the current selection keeps the whole group.
                    Some(id) if self.is_selected(&id) => {}
                    Some(id) => self.select_only(&id),
                    None => self.selected.clear(),
                }
            }
        }
        let has_sel = !self.selected.is_empty();
        response.context_menu(|ui| {
            if has_sel {
                if menu_item(ui, "Duplicate", "Ctrl+D", true) {
                    actions.push(Action::Duplicate);
                }
                if menu_item(ui, "Bring to Front", "", true) {
                    actions.push(Action::BringToFront);
                }
                if menu_item(ui, "Send to Back", "", true) {
                    actions.push(Action::SendToBack);
                }
                ui.separator();
                if menu_item(ui, "Delete", "Del", true) {
                    actions.push(Action::Delete);
                }
            } else {
                if menu_item(ui, "Fit to Window", "Ctrl+0", true) {
                    actions.push(Action::ZoomFit);
                }
                if menu_item(ui, "Actual Size", "Ctrl+1", true) {
                    actions.push(Action::Zoom100);
                }
                if menu_item(ui, "Insert Image...", "I", true) {
                    actions.push(Action::InsertImage);
                }
            }
        });

        // --- cursor icon
        let view = self.view();
        if panning {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        } else if space && response.hovered() {
            ctx.set_cursor_icon(CursorIcon::Grab);
        } else if let Some(hp) = response.hover_pos().or(response.interact_pointer_pos()) {
            match &self.interaction {
                Interaction::Resize { handle, .. } | Interaction::GroupResize { handle, .. } => {
                    ctx.set_cursor_icon(handle_cursor(*handle))
                }
                Interaction::Move { .. } => ctx.set_cursor_icon(CursorIcon::Grabbing),
                Interaction::Create { .. } | Interaction::Marquee { .. } => {
                    ctx.set_cursor_icon(CursorIcon::Crosshair)
                }
                Interaction::None => {
                    if self.tool != Tool::Select {
                        ctx.set_cursor_icon(CursorIcon::Crosshair);
                    } else if let Some(i) = self.selected_index() {
                        let sr = view.rect_to_screen(self.project.objects[i].bounds_rect());
                        if let Some(h) = handle_hit(sr, hp) {
                            ctx.set_cursor_icon(handle_cursor(h));
                        } else if self.hit_test(view.to_world(hp), view.zoom).is_some() {
                            ctx.set_cursor_icon(CursorIcon::Grab);
                        }
                    } else if self.selected.len() > 1 {
                        let over_handle = self
                            .selection_bounds()
                            .and_then(|bb| handle_hit(view.rect_to_screen(bb), hp));
                        if let Some(h) = over_handle {
                            ctx.set_cursor_icon(handle_cursor(h));
                        } else if self.hit_test(view.to_world(hp), view.zoom).is_some() {
                            ctx.set_cursor_icon(CursorIcon::Grab);
                        }
                    } else if self.hit_test(view.to_world(hp), view.zoom).is_some() {
                        ctx.set_cursor_icon(CursorIcon::Grab);
                    }
                }
            }
        }

        // --- paint
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, WORKSPACE);

        let page = view.rect_to_screen(Rect::from_min_size(
            Pos2::ZERO,
            vec2(self.project.width, self.project.height),
        ));
        for k in (1..=8).rev() {
            let e = k as f32 * 2.5;
            painter.rect_filled(
                page.expand(e).translate(vec2(0.0, e * 0.6)),
                4.0 + e,
                Color32::from_black_alpha(10),
            );
        }
        painter.rect_filled(page, 1.0, Color32::WHITE);

        // grid (dots) when enabled and not too dense to be useful
        if self.show_grid || self.snap_grid {
            let step = self.grid_size.max(1.0) * view.zoom;
            if step >= 6.0 {
                let dot = Color32::from_rgb(205, 208, 216);
                let page_clip = painter.with_clip_rect(page.intersect(rect));
                let (cols, rows) = (
                    (self.project.width / self.grid_size.max(1.0)).ceil() as i32,
                    (self.project.height / self.grid_size.max(1.0)).ceil() as i32,
                );
                if cols * rows < 40_000 {
                    for gy in 0..=rows {
                        for gx in 0..=cols {
                            let p = view.to_screen(pos2(
                                gx as f32 * self.grid_size.max(1.0),
                                gy as f32 * self.grid_size.max(1.0),
                            ));
                            page_clip.circle_filled(p, 0.9, dot);
                        }
                    }
                }
            }
        }
        painter.text(
            page.left_top() - vec2(0.0, 8.0),
            Align2::LEFT_BOTTOM,
            format!(
                "Page  {:.0} x {:.0} px",
                self.project.width, self.project.height
            ),
            FontId::proportional(12.0),
            TEXT_WEAK,
        );

        {
            let page_painter = painter.clone();
            let App {
                project,
                textures,
                fonts,
                qr_cache,
                ..
            } = self;
            for obj in &project.objects {
                draw_object(&page_painter, &ctx, view, obj, textures, fonts, qr_cache);
            }
        }

        if self.project.objects.is_empty() {
            painter.text(
                page.center() - vec2(0.0, 12.0),
                Align2::CENTER_CENTER,
                "Empty page",
                FontId::proportional(22.0),
                Color32::from_rgb(190, 193, 202),
            );
            painter.text(
                page.center() + vec2(0.0, 16.0),
                Align2::CENTER_CENTER,
                "Pick a tool on the left, then click or drag here",
                FontId::proportional(14.0),
                Color32::from_rgb(170, 174, 184),
            );
        }

        // hover outline
        if self.tool == Tool::Select && matches!(self.interaction, Interaction::None) && !panning {
            if let Some(hp) = response.hover_pos() {
                if let Some(id) = self.hit_test(view.to_world(hp), view.zoom) {
                    if !self.is_selected(&id) {
                        if let Some(o) = self.project.objects.iter().find(|o| o.id == id) {
                            painter.rect_stroke(
                                view.rect_to_screen(o.bounds_rect()),
                                0.0,
                                Stroke::new(1.5_f32, ACCENT.gamma_multiply(0.6)),
                            );
                        }
                    }
                }
            }
        }

        // multi-selection: per-object outlines plus a group box
        if self.selected.len() > 1 {
            for i in self.selected_indices() {
                let sr = view.rect_to_screen(self.project.objects[i].bounds_rect());
                painter.rect_stroke(sr, 0.0, Stroke::new(1.5_f32, ACCENT));
            }
            if let Some(bb) = self.selection_bounds() {
                let gr = view.rect_to_screen(bb);
                painter.rect_stroke(gr, 0.0, Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.8)));
                for hp in handle_positions(gr) {
                    let hr = Rect::from_center_size(hp, vec2(9.0, 9.0));
                    painter.rect_filled(hr, 2.0, Color32::WHITE);
                    painter.rect_stroke(hr, 2.0, Stroke::new(1.5_f32, ACCENT));
                }
                let label = format!(
                    "{} objects  {:.0} x {:.0}",
                    self.selected.len(),
                    bb.width(),
                    bb.height()
                );
                let galley =
                    painter.layout_no_wrap(label, FontId::proportional(11.5), Color32::WHITE);
                let bg = Rect::from_center_size(
                    pos2(gr.center().x, gr.max.y + 16.0),
                    galley.size() + vec2(12.0, 6.0),
                );
                painter.rect_filled(bg, 4.0, ACCENT);
                painter.galley(bg.center() - galley.size() / 2.0, galley, Color32::WHITE);
            }
        }

        // selection box while dragging on empty space
        if let Interaction::Marquee { start, end, .. } = &self.interaction {
            let mr = Rect::from_two_pos(view.to_screen(*start), view.to_screen(*end));
            painter.rect_filled(mr, 0.0, ACCENT.gamma_multiply(0.15));
            painter.rect_stroke(mr, 0.0, Stroke::new(1.0_f32, ACCENT));
        }

        // selection outline + handles (single selection)
        if let Some(i) = self.selected_index() {
            let o = &self.project.objects[i];
            let sr = view.rect_to_screen(o.bounds_rect());
            painter.rect_stroke(sr, 0.0, Stroke::new(1.5_f32, ACCENT));
            for hp in handle_positions(sr) {
                let hr = Rect::from_center_size(hp, vec2(9.0, 9.0));
                painter.rect_filled(hr, 2.0, Color32::WHITE);
                painter.rect_stroke(hr, 2.0, Stroke::new(1.5_f32, ACCENT));
            }
            let b = o.bounds_rect();
            let label = format!("{:.0} x {:.0}", b.width(), b.height());
            let pos = pos2(sr.center().x, sr.max.y + 20.0);
            let galley = painter.layout_no_wrap(label, FontId::proportional(11.5), Color32::WHITE);
            let bg = Rect::from_center_size(pos, galley.size() + vec2(12.0, 6.0));
            painter.rect_filled(bg, 4.0, ACCENT);
            painter.galley(bg.center() - galley.size() / 2.0, galley, Color32::WHITE);
        }

        // smart guides while dragging
        let guide_color = Color32::from_rgb(255, 90, 200);
        for g in &self.guides {
            let (a, b) = if g.vertical {
                (
                    view.to_screen(pos2(g.pos, 0.0)),
                    view.to_screen(pos2(g.pos, self.project.height)),
                )
            } else {
                (
                    view.to_screen(pos2(0.0, g.pos)),
                    view.to_screen(pos2(self.project.width, g.pos)),
                )
            };
            painter.line_segment([a, b], Stroke::new(1.0_f32, guide_color));
        }
    }

    // ----- floating UI -----------------------------------------------------

    fn about_window(&mut self, ctx: &Context) {
        let mut open = self.show_about;
        egui::Window::new("About ppX6Edit")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(360.0);
                ui.label(RichText::new("ppX6Edit").heading().color(ACCENT));
                ui.label(caption(&format!("Version {}", env!("CARGO_PKG_VERSION"))));
                ui.add_space(6.0);
                ui.label("A WYSIWYG label and graphics editor for the Mafiti Portable Printer X6, with built-in Bluetooth printing.");
                ui.add_space(6.0);
                ui.label(caption("Free and open source under the MIT License."));
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(RichText::new("Like it? Keep the paper rolling!").strong());
                ui.label(caption(
                    "ppX6Edit is a free hobby project. If it saved you time, a coffee helps a lot.",
                ));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.hyperlink_to("Buy me a coffee", SUPPORT_BMC_URL);
                    ui.label("·");
                    ui.hyperlink_to("Support on Ko-fi", SUPPORT_KOFI_URL);
                });
            });
        self.show_about = open;
    }

    fn help_window(&mut self, ctx: &Context) {
        let mut open = self.show_help;
        egui::Window::new("Keyboard shortcuts")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let rows = [
                    (
                        "V / T / R / E / L / Q",
                        "Select, Text, Rectangle, Ellipse, Line, QR tools",
                    ),
                    ("Ctrl+C / X / V", "Copy, cut, paste (also between projects)"),
                    ("Ctrl+R", "Rotate selection 90 degrees"),
                    ("Hold Alt while dragging", "Temporarily disable snapping"),
                    ("I", "Insert image"),
                    (
                        "Shift/Ctrl + click",
                        "Add or remove an object from the selection",
                    ),
                    (
                        "Drag on empty space",
                        "Select several objects with a selection box",
                    ),
                    ("Ctrl+A", "Select all"),
                    ("Delete", "Delete selection"),
                    ("Arrow keys", "Nudge selection (Shift = 10 px)"),
                    ("Ctrl+D", "Duplicate selection"),
                    ("Ctrl+Z / Ctrl+Y", "Undo / Redo"),
                    ("Ctrl+S / Ctrl+Shift+S", "Save / Save as"),
                    ("Ctrl+N / Ctrl+O", "New / Open"),
                    ("Ctrl+P", "Print the page on the X6"),
                    ("Ctrl + scroll", "Zoom at cursor"),
                    ("Scroll / Space + drag / middle mouse", "Pan the view"),
                    ("Ctrl+0 / Ctrl+1", "Fit to window / 100%"),
                    ("Esc", "Deselect and return to Select"),
                    ("Double-click text", "Edit text in the inspector"),
                    ("Right-click", "Context menu"),
                ];
                egui::Grid::new("shortcut_grid")
                    .num_columns(2)
                    .spacing([24.0, 8.0])
                    .show(ui, |ui| {
                        for (k, d) in rows {
                            ui.label(RichText::new(k).strong().color(ACCENT));
                            ui.label(d);
                            ui.end_row();
                        }
                    });
            });
        self.show_help = open;
    }

    // ----- printing --------------------------------------------------------

    /// Hash of everything that influences the rendered page.
    fn print_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        if let Ok(json) = serde_json::to_string(&self.project) {
            json.hash(&mut h);
        }
        self.print.dither.hash(&mut h);
        self.print.trim.hash(&mut h);
        h.finish()
    }

    fn render_bitmap(&self) -> render::Bitmap {
        render::render_page(
            &self.project,
            &self.fonts,
            self.print.dither,
            self.print.trim,
        )
    }

    /// Re-renders the preview when the page or the options changed.
    fn refresh_preview(&mut self, ctx: &Context) {
        if self.print.preview.is_some()
            && self.print.last_check.elapsed() < Duration::from_millis(250)
        {
            return;
        }
        self.print.last_check = Instant::now();
        let key = self.print_key();
        if self.print.preview.is_some() && key == self.print.preview_key {
            return;
        }
        let bmp = self.render_bitmap();
        let (w, h) = (bmp.width() as usize, bmp.height() as usize);
        let img = egui::ColorImage::from_gray([w, h], bmp.as_raw());
        let tex = ctx.load_texture("print-preview", img, egui::TextureOptions::NEAREST);
        self.print.preview = Some(PreviewData { tex, w, h });
        self.print.preview_key = key;
    }

    fn print_dialog(&mut self, ctx: &Context) {
        if !self.show_print {
            return;
        }
        self.refresh_preview(ctx);
        let running = matches!(self.print.state, PrintState::Running { .. });
        let mut open = true;
        let (mut start, mut close, mut feed_now) = (false, false, false);
        egui::Window::new("Print")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(430.0);
                section_header(ui, "Preview (exactly what will be printed)");
                if let Some(pv) = &self.print.preview {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(40, 42, 48))
                        .rounding(8.0)
                        .inner_margin(Margin::same(8.0))
                        .show(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                                    let size = vec2(pv.w as f32, pv.h as f32);
                                    ui.image(egui::load::SizedTexture::new(pv.tex.id(), size));
                                });
                            });
                        });
                    ui.label(caption(&format!(
                        "{} x {} dots, about 48 x {:.0} mm of paper per copy",
                        pv.w,
                        pv.h,
                        pv.h as f32 / 8.0
                    )));
                }

                ui.add_space(6.0);
                section_header(ui, "Settings");
                egui::Grid::new("print_grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Darkness");
                        ui.add(egui::Slider::new(&mut self.print.energy, 1..=10));
                        ui.end_row();
                        ui.label("Copies");
                        ui.add(egui::DragValue::new(&mut self.print.copies).range(1..=20));
                        ui.end_row();
                        ui.label("Feed after print");
                        ui.add(egui::Slider::new(&mut self.print.feed, 0..=300).suffix(" dots"));
                        ui.end_row();
                        ui.label("");
                        ui.checkbox(&mut self.print.dither, "Dither gray tones");
                        ui.end_row();
                        ui.label("");
                        ui.checkbox(&mut self.print.trim, "Trim blank paper at the bottom");
                        ui.end_row();
                    });
                ui.collapsing("Printer", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Bluetooth address");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.print.address)
                                .hint_text("auto-detect (printer named X6)")
                                .desired_width(200.0),
                        );
                    });
                    ui.label(caption(
                        "Leave empty to find the printer by its name. Enter an address like 00:11:22:33:44:55 to pick one.",
                    ));
                });

                ui.add_space(8.0);
                match &self.print.state {
                    PrintState::Idle => {}
                    PrintState::Running { status, progress, .. } => {
                        ui.add(egui::ProgressBar::new(*progress).show_percentage().animate(true));
                        ui.label(status.as_str());
                    }
                    PrintState::Done(m) => {
                        ui.label(
                            RichText::new(format!("Done: {m}"))
                                .strong()
                                .color(Color32::from_rgb(110, 210, 150)),
                        );
                    }
                    PrintState::Failed(e) => {
                        ui.label(RichText::new(format!("Failed: {e}")).color(DANGER));
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let label = match self.print.state {
                        PrintState::Running { .. } => "Printing...",
                        PrintState::Done(_) if !self.print.last_was_feed => "Print again",
                        PrintState::Done(_) => "Print",
                        PrintState::Failed(_) => "Retry",
                        PrintState::Idle => "Print",
                    };
                    if ui.add_enabled(!running, egui::Button::new(label)).clicked() {
                        start = true;
                    }
                    if ui
                        .add_enabled(
                            !running && self.print.feed > 0,
                            egui::Button::new(format!("Feed {} dots now", self.print.feed)),
                        )
                        .on_hover_text("Advance the paper without printing (uses the \"Feed after print\" setting)")
                        .clicked()
                    {
                        feed_now = true;
                    }
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                });
            });
        if start {
            self.start_print(ctx);
        }
        if feed_now {
            self.start_feed(ctx);
        }
        if close || !open {
            self.show_print = false;
        }
    }

    fn print_settings(&self) -> PrintSettings {
        PrintSettings {
            energy: self.print.energy.clamp(1, 10) as u8,
            copies: self.print.copies.clamp(1, 20) as u32,
            feed: self.print.feed.clamp(0, 1000) as u16,
            address: self.print.address.trim().to_string(),
        }
    }

    fn start_print(&mut self, ctx: &Context) {
        let bmp = self.render_bitmap();
        let settings = self.print_settings();
        self.print.last_was_feed = false;
        let (tx, rx) = std::sync::mpsc::channel();
        let wake_ctx = ctx.clone();
        std::thread::spawn(move || {
            printer::print(bmp, settings, tx, move || wake_ctx.request_repaint());
        });
        self.print.state = PrintState::Running {
            rx,
            status: "Starting...".to_string(),
            progress: 0.0,
        };
    }

    /// Advances the paper by the "Feed after print" amount without printing.
    fn start_feed(&mut self, ctx: &Context) {
        let settings = self.print_settings();
        self.print.last_was_feed = true;
        let (tx, rx) = std::sync::mpsc::channel();
        let wake_ctx = ctx.clone();
        std::thread::spawn(move || {
            printer::feed(settings, tx, move || wake_ctx.request_repaint());
        });
        self.print.state = PrintState::Running {
            rx,
            status: "Starting...".to_string(),
            progress: 0.0,
        };
    }

    fn poll_print(&mut self, ctx: &Context) {
        let mut finished: Option<PrintState> = None;
        if let PrintState::Running {
            rx,
            status,
            progress,
        } = &mut self.print.state
        {
            loop {
                match rx.try_recv() {
                    Ok(PrintMsg::Status(s)) => *status = s,
                    Ok(PrintMsg::Progress(p)) => *progress = p,
                    Ok(PrintMsg::Done(m)) => {
                        finished = Some(PrintState::Done(m));
                        break;
                    }
                    Ok(PrintMsg::Failed(e)) => {
                        finished = Some(PrintState::Failed(e));
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        finished = Some(PrintState::Failed(
                            "Print job ended unexpectedly".to_string(),
                        ));
                        break;
                    }
                }
            }
            ctx.request_repaint_after(Duration::from_millis(150));
        }
        if let Some(state) = finished {
            match &state {
                PrintState::Done(m) => self.show_toast(m.clone(), false),
                PrintState::Failed(e) => {
                    self.show_toast(e.chars().take(90).collect::<String>(), true)
                }
                _ => {}
            }
            self.print.state = state;
        }
    }

    fn toast_ui(&mut self, ctx: &Context) {
        let Some((msg, at, is_err)) = self.toast.clone() else {
            return;
        };
        if at.elapsed() > Duration::from_millis(3500) {
            self.toast = None;
            return;
        }
        egui::Area::new(egui::Id::new("toast"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -44.0])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(if is_err {
                        Color32::from_rgb(90, 36, 40)
                    } else {
                        Color32::from_rgb(34, 60, 48)
                    })
                    .rounding(20.0)
                    .inner_margin(Margin::symmetric(18.0, 9.0))
                    .show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(msg).color(Color32::WHITE)).extend());
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(120));
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let mut actions: Vec<Action> = vec![];

        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            actions.push(Action::Quit);
        }

        self.handle_shortcuts(ctx, &mut actions);
        self.menu_bar(ctx, &mut actions);
        self.action_bar(ctx, &mut actions);
        self.status_bar(ctx);
        self.tool_panel(ctx, &mut actions);
        self.inspector_panel(ctx, &mut actions);
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(WORKSPACE))
            .show(ctx, |ui| self.canvas_ui(ui, &mut actions));
        self.help_window(ctx);
        self.about_window(ctx);
        self.print_dialog(ctx);
        self.poll_print(ctx);
        self.toast_ui(ctx);

        if !actions.is_empty() {
            ctx.request_repaint();
        }
        for a in actions {
            self.run_action(ctx, a);
        }

        // End the current inspector editing gesture once nothing is being edited.
        if !ctx.is_using_pointer() && !ctx.wants_keyboard_input() {
            self.edit_session = false;
        }

        let title = format!(
            "{}{} - ppX6Edit",
            self.file_label(),
            if self.dirty { " *" } else { "" }
        );
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }
}
