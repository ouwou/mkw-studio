//! Look and feel. The frame is neutral grey; colour is kept for things on the track.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;

pub use egui_phosphor::regular as icon;
use egui::{
    Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2,
    pos2, vec2,
};

static LIGHT: AtomicBool = AtomicBool::new(false);

pub struct Pal {
    pub back: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub go: Color32,
    pub bad: Color32,
}
const fn c(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}
const DARK: Pal = Pal {
    back: c(0x131416),
    panel: c(0x1b1c1f),
    raised: c(0x27292d),
    hover: c(0x33363b),
    line: c(0x2e3035),
    text: c(0xeceef0),
    dim: c(0xa0a5ad),
    accent: c(0xffb52e),
    on_accent: c(0x241800),
    go: c(0x43c874),
    bad: c(0xff6b5e),
};
const PAPER: Pal = Pal {
    back: c(0xdfe2e5),
    panel: c(0xf6f7f8),
    raised: c(0xe8eaed),
    hover: c(0xdadde1),
    line: c(0xd3d7db),
    text: c(0x1d2024),
    dim: c(0x5c636c),
    accent: c(0xffb01f),
    on_accent: c(0x241800),
    go: c(0x1f9d50),
    bad: c(0xcf3a2c),
};
pub fn p() -> &'static Pal {
    if LIGHT.load(Relaxed) { &PAPER } else { &DARK }
}
pub fn is_light() -> bool {
    LIGHT.load(Relaxed)
}
pub fn set_light(ctx: &egui::Context, on: bool) {
    LIGHT.store(on, Relaxed);
    apply(ctx);
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn black(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("black".into()))
}
pub fn body(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn fill(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("solid".into()))
}

pub fn fonts(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    let mut add = |n: &str, b: &'static [u8]| f.font_data.insert(n.into(), Arc::new(FontData::from_static(b)));
    add("m", include_bytes!("../assets/Medium.ttf"));
    add("b", include_bytes!("../assets/Bold.ttf"));
    add("x", include_bytes!("../assets/ExtraBold.ttf"));
    f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "m".into());
    egui_phosphor::add_to_fonts(&mut f, egui_phosphor::Variant::Regular);
    egui_phosphor::add_font_bytes_as_family(&mut f, "solid", egui_phosphor::Variant::Fill.font_bytes());
    let base = f.families[&FontFamily::Proportional].clone();
    for (name, key) in [("bold", "b"), ("black", "x")] {
        let mut l = base.clone();
        l[0] = key.into();
        f.families.insert(FontFamily::Name(name.into()), l);
    }
    ctx.set_fonts(f);
}

pub fn apply(ctx: &egui::Context) {
    let q = p();
    ctx.set_theme(if is_light() { egui::Theme::Light } else { egui::Theme::Dark });
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, body(12.5)),
            (TextStyle::Body, body(14.)),
            (TextStyle::Button, body(14.)),
            (TextStyle::Heading, black(20.)),
            (TextStyle::Monospace, FontId::monospace(12.5)),
        ]
        .into();
        s.spacing.item_spacing = vec2(8., 7.);
        s.spacing.button_padding = vec2(10., 5.);
        s.spacing.interact_size = vec2(36., 26.);
        s.spacing.slider_width = 118.;
        s.spacing.combo_width = 60.;
        s.spacing.menu_margin = Margin::same(8);
        s.spacing.scroll = egui::style::ScrollStyle::thin();
        s.interaction.selectable_labels = false;
        s.interaction.tooltip_delay = 0.25;
        let v = &mut s.visuals;
        v.dark_mode = !is_light();
        v.override_text_color = Some(q.text);
        v.weak_text_color = Some(q.dim);
        v.panel_fill = q.panel;
        v.window_fill = q.panel;
        v.window_stroke = Stroke::new(1., q.line);
        v.window_corner_radius = 12.into();
        v.menu_corner_radius = 10.into();
        v.extreme_bg_color = q.back;
        v.faint_bg_color = q.raised;
        v.selection.bg_fill = q.accent.gamma_multiply(0.45);
        v.selection.stroke = Stroke::new(1., q.accent);
        v.hyperlink_color = q.accent;
        v.slider_trailing_fill = true;
        for (w, bg, st) in [
            (&mut v.widgets.noninteractive, q.panel, q.line),
            (&mut v.widgets.inactive, q.raised, q.raised),
            (&mut v.widgets.hovered, q.hover, q.hover),
            (&mut v.widgets.active, q.hover, q.accent),
            (&mut v.widgets.open, q.hover, q.hover),
        ] {
            w.bg_fill = bg;
            w.weak_bg_fill = bg;
            w.bg_stroke = Stroke::new(1., st);
            w.fg_stroke = Stroke::new(1.5, q.text);
            w.corner_radius = CornerRadius::same(8);
            w.expansion = 0.;
        }
    });
}

// ---------------------------------------------------------------- small widgets

pub fn dim(s: impl Into<String>) -> RichText {
    RichText::new(s).color(p().dim).size(13.)
}
pub fn title(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).font(black(19.)));
}
/// A heading inside a panel, with air above it.
pub fn head(ui: &mut Ui, s: &str) {
    ui.add_space(10.);
    ui.label(RichText::new(s).font(bold(14.)));
}
pub fn note(ui: &mut Ui, s: impl Into<String>) {
    ui.add(egui::Label::new(dim(s)).wrap());
}
pub fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 28.), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_height(28.);
        ui.label(dim(label));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
}
pub fn value(ui: &mut Ui, label: &str, v: impl Into<String>) {
    row(ui, label, |ui| {
        ui.label(v.into());
    });
}
pub fn slide(ui: &mut Ui, label: &str, v: &mut f32, r: std::ops::RangeInclusive<f32>, unit: &str) -> Response {
    let span = r.end() - r.start();
    let mut out = None;
    row(ui, label, |ui| {
        // "#" marks a number with nothing beyond its ends, "n" a count. All others may be typed beyond what the bar covers
        let (lo, hi) = (*r.start(), *r.end()); let hard = unit == "#" || unit == "%" || lo > hi || lo == 0. && hi <= 1. || unit.is_empty() && span <= 2.;
        let free = if hard { r.clone() } else { (if lo < 0. { f32::NEG_INFINITY } else { lo * 0.1 })..=f32::INFINITY };
        let dec = if unit == "#" || unit == "n" { 0 } else if span <= 4. { 2 } else if span < 30. { 1 } else { 0 };
        let suffix = if unit.is_empty() || unit == "#" || unit == "n" { String::new() } else { format!(" {unit}") };
        let a = ui.add_sized(vec2(66., 26.), egui::DragValue::new(v).range(free).suffix(suffix).fixed_decimals(dec).speed(span / 300.));
        ui.spacing_mut().slider_width = (ui.available_width() - 4.).clamp(40., 126.);
        let b = ui.add(egui::Slider::new(v, r).clamping(if hard { egui::SliderClamping::Always } else { egui::SliderClamping::Edits }).show_value(false));
        out = Some(a.union(b));
    });
    out.unwrap()
}

/// Icon-only button with a name on hover.
pub fn tool(ui: &mut Ui, ic: &str, on: bool, tip: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32., 32.), Sense::click());
    let q = p();
    if on || resp.hovered() {
        ui.painter().rect_filled(r, 8., if on { q.accent } else { q.hover });
    }
    let col = if on { q.on_accent } else if ui.is_enabled() { q.text } else { q.dim.gamma_multiply(0.5) };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, ic, body(18.), col);
    resp.on_hover_text(tip)
}

/// The one loud button on a panel.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    let q = p();
    ui.add_sized(vec2(ui.available_width(), 34.), egui::Button::new(RichText::new(text).font(bold(14.)).color(q.on_accent)).fill(q.accent).corner_radius(9))
}
pub fn wide(ui: &mut Ui, text: &str) -> Response {
    ui.add_sized(vec2(ui.available_width(), 30.), egui::Button::new(text))
}

/// One line in a list: icon, name, quiet detail at the right.
pub fn item(ui: &mut Ui, ic: &str, ic_col: Color32, name: &str, detail: &str, on: bool) -> Response {
    let q = p();
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::click());
    if !ui.is_rect_visible(r) {
        return resp;
    }
    if on || resp.hovered() {
        ui.painter().rect_filled(r, 7., if on { q.accent.gamma_multiply(if is_light() { 0.5 } else { 0.26 }) } else { q.raised });
    }
    ui.painter().text(pos2(r.left() + 17., r.center().y), Align2::CENTER_CENTER, ic, body(17.), ic_col);
    let d = ui.painter().text(pos2(r.right() - 9., r.center().y), Align2::RIGHT_CENTER, detail, body(13.), q.dim);
    let clip = Rect::from_min_max(r.min, pos2(d.left() - 6., r.bottom()));
    ui.painter().with_clip_rect(clip.intersect(ui.clip_rect())).text(pos2(r.left() + 34., r.center().y), Align2::LEFT_CENTER, name, body(14.), q.text);
    resp
}

pub fn toggle(ui: &mut Ui, label: &str, col: Color32, v: &mut bool, detail: &str) -> Response {
    let r = item(ui, if *v { icon::EYE } else { icon::EYE_CLOSED }, if *v { col } else { p().dim }, label, detail, false);
    if r.clicked() {
        *v = !*v;
    }
    r
}

pub fn switch(ui: &mut Ui, label: &str, v: &mut bool) {
    row(ui, label, |ui| {
        let q = p();
        let (r, resp) = ui.allocate_exact_size(vec2(36., 20.), Sense::click());
        if resp.clicked() {
            *v = !*v;
        }
        let t = ui.ctx().animate_bool(resp.id, *v);
        ui.painter().rect_filled(r, 10., if *v { q.accent } else { q.hover });
        ui.painter().circle_filled(pos2(r.left() + 10. + 16. * t, r.center().y), 7., if *v { q.on_accent } else { q.dim });
    });
}

/// A quiet link to a page of the guide.
pub fn more(ui: &mut Ui, text: &str) -> bool {
    ui.add(egui::Label::new(RichText::new(format!("{}  {text}", icon::QUESTION)).font(body(13.)).color(p().accent)).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Opens the guide").clicked()
}

pub fn key(ui: &mut Ui, k: &str) {
    egui::Frame::new().fill(p().raised).corner_radius(5).inner_margin(Margin::symmetric(6, 1)).show(ui, |ui| ui.label(RichText::new(k).font(bold(12.))));
}

pub fn cover(ui: &Ui, tex: &egui::TextureHandle, r: Rect, round: impl Into<CornerRadius>) {
    let s = tex.resolution_vec2();
    let (a, b) = (s.x / s.y, r.width() / r.height());
    let k = if a > b { vec2(b / a, 1.) } else { vec2(1., a / b) };
    let uv = Rect::from_center_size(pos2(0.5, 0.5), k);
    ui.painter().add(egui::epaint::RectShape::filled(r, round, Color32::WHITE).with_texture(tex.id(), uv));
}

pub fn outline(ui: &Ui, r: Rect, round: f32, w: f32, col: Color32) {
    ui.painter().rect_stroke(r, round, Stroke::new(w, col), StrokeKind::Inside);
}

pub fn popup_frame(ui: &Ui) -> egui::Frame {
    egui::Frame::popup(ui.style()).inner_margin(Margin::same(12)).corner_radius(12)
}
pub const fn size(w: f32, h: f32) -> Vec2 {
    Vec2::new(w, h)
}
