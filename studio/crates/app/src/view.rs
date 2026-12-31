//! One to four views of the track, and everything the mouse does in them.
use egui::{Align2, Color32, CursorIcon, Key, PointerButton, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use glam::{Mat4, Vec3, Vec4, vec3};
use mkw_formats::{kcl, kmp::*};
use mkw_models::render::{Flat, Inst, Item, Style, View};

use crate::sculpt::Hand;
use crate::course::{Pick, Tag, obj_model, obj_name, turn};
use crate::theme::{icon as ic, *};
use crate::{App, Lens};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Proj { Persp, Top, Front, Side }
pub const PROJS: [(Proj, &str, &str); 4] = [(Proj::Persp, "3D", "Free camera"), (Proj::Top, "Top", "Looking down"), (Proj::Front, "Front", "Looking north"), (Proj::Side, "Side", "Looking west")];
pub const STYLES: [(Style, &str, &str); 5] = [(Style::Rendered, "Rendered", "As in the game"), (Style::FullBright, "Full bright", "No shadows"), (Style::Light, "Light only", "Shadows alone"), (Style::Wire, "Wireframe", "Edges"), (Style::Collision, "Collision", "What karts touch")];
#[derive(Clone)]
pub struct Pane { pub proj: Proj, pub style: Style, pub pos: Vec3, pub yaw: f32, pub pitch: f32, pub center: Vec3, pub upp: f32, pub cut: bool, pub cut_at: f32, pub tex: Option<egui::TextureId>, /** Up and down, in radians. */ pub fov: f32 }
#[derive(Clone, PartialEq)]
pub enum Drag { Move(Vec3), Axis(usize), Box(Pos2), Paint, Line(Vec3) }
pub const FOV: f32 = 1.1;
const REACH: f32 = 600000.;
pub const GRIDS: [f32; 8] = [10., 50., 100., 250., 500., 1000., 2500., 5000.];

impl Pane {
    pub fn new(proj: Proj) -> Self {
        Self { proj, style: if proj == Proj::Persp { Style::Rendered } else { Style::Wire }, pos: Vec3::ZERO, yaw: 0., pitch: -0.3, center: Vec3::ZERO, upp: 60., cut: false, cut_at: 5000., tex: None, fov: FOV }
    }
    pub fn look(&mut self, from: Vec3, to: Vec3) {
        let d = (to - from).normalize_or(Vec3::Z);
        (self.pos, self.yaw, self.pitch) = (from, d.x.atan2(d.z), d.y.asin());
    }
    pub fn forward(&self) -> Vec3 {
        vec3(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), self.yaw.cos() * self.pitch.cos())
    }
    /// Right, up, towards the viewer.
    pub fn axes(&self) -> (Vec3, Vec3, Vec3) {
        match self.proj {
            Proj::Persp => { let f = self.forward(); let r = f.cross(Vec3::Y).normalize_or(Vec3::X); (r, r.cross(f), -f) }
            Proj::Top => (Vec3::X, -Vec3::Z, Vec3::Y),
            Proj::Front => (Vec3::X, Vec3::Y, Vec3::Z),
            Proj::Side => (-Vec3::Z, Vec3::Y, Vec3::X),
        }
    }
    pub fn clip(&self, r: Rect) -> Mat4 {
        let (rt, up, to) = self.axes();
        if self.proj == Proj::Persp { return Mat4::perspective_infinite_reverse_rh(self.fov, r.width() / r.height().max(1.), 20.) * Mat4::look_to_rh(self.pos, -to, Vec3::Y); }
        let row = |a: Vec3, k: f32, o: f32| (a * k).extend(o - a.dot(self.center) * k);
        Mat4::from_cols(row(rt, 2. / (r.width() * self.upp), 0.), row(up, 2. / (r.height() * self.upp), 0.), row(to, 0.5 / REACH, 0.5), Vec4::W).transpose()
    }
    pub fn project(&self, r: Rect, p: Vec3) -> Option<Pos2> {
        let q = self.clip(r) * p.extend(1.);
        (q.w > 1e-3).then(|| pos2(r.center().x + q.x / q.w * r.width() / 2., r.center().y - q.y / q.w * r.height() / 2.))
    }
    pub fn ray(&self, r: Rect, at: Pos2) -> (Vec3, Vec3) {
        let (rt, up, to) = self.axes();
        let d = at - r.center();
        if self.proj == Proj::Persp { let k = (self.fov / 2.).tan() / (r.height() / 2.); (self.pos, (-to + rt * d.x * k - up * d.y * k).normalize()) } else { (self.center + (rt * d.x - up * d.y) * self.upp + to * REACH, -to) }
    }
    pub fn unit(&self, r: Rect, p: Vec3) -> f32 {
        if self.proj == Proj::Persp { (p - self.pos).length() * 2. * (self.fov / 2.).tan() / r.height() } else { self.upp }
    }
}

/// Lines and shapes drawn over the models.
#[derive(Default)]
pub struct Over { pub lines: Vec<(Vec3, Vec3, f32, Color32)>, pub tris: Vec<Flat> }
impl Over {
    pub fn line(&mut self, a: Vec3, b: Vec3, w: f32, c: Color32) { self.lines.push((a, b, w, c)); }
    pub fn path(&mut self, p: &[Vec3], w: f32, c: Color32) { p.windows(2).for_each(|x| self.line(x[0], x[1], w, c)); }
    pub fn tri(&mut self, p: [Vec3; 3], c: Color32) { let c = c.to_srgba_unmultiplied(); self.tris.extend(p.map(|p| Flat { p, c })); }
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, k: Color32) { self.tri([a, b, c], k); self.tri([a, c, d], k); }
    pub fn cube(&mut self, m: Mat4, w: f32, c: Color32) {
        let p = |i: usize| m.transform_point3(vec3((i & 1) as f32 * 2. - 1., (i >> 1 & 1) as f32 * 2. - 1., (i >> 2 & 1) as f32 * 2. - 1.));
        for i in 0..8 { for k in [1, 2, 4] { if i & k == 0 { self.line(p(i), p(i | k), w, c); } } }
    }
    fn bake(&self, v: &Pane, r: Rect, out: &mut Vec<Flat>) {
        out.extend_from_slice(&self.tris);
        let to = v.axes().2;
        for &(a, b, w, c) in &self.lines {
            let side = |p: Vec3| { let t = if v.proj == Proj::Persp { v.pos - p } else { to }; (b - a).cross(t).normalize_or_zero() * w * 0.5 * v.unit(r, p).max(0.02) };
            let (s, t) = (side(a), side(b));
            let c = c.to_srgba_unmultiplied();
            out.extend([a - s, a + s, b + t, a - s, b + t, b - t].map(|p| Flat { p, c }));
        }
    }
}
pub fn fade(c: Color32, a: f32) -> Color32 { let [r, g, b, k] = c.to_srgba_unmultiplied(); Color32::from_rgba_unmultiplied(r, g, b, (k as f32 * a) as u8) }
pub fn tag_color(t: &Tag) -> Color32 {
    let c = |h: u32| Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8);
    match t { b"CKPT" => c(0x78c8ff), b"ENPT" => c(0xff6e60), b"ITPT" => c(0x6ee68c), b"JGPT" => c(0xc496ff), b"POTI" => c(0x82dce6), b"CAME" => c(0xff96c8), b"AREA" => c(0xf0dc70), b"CNPT" => c(0xff78d0), b"KTPT" => c(0xffffff), _ => c(0xffb52e) }
}
pub fn surface_color(flag: u16) -> Color32 { let h = kcl::SURFACES[(flag & 31) as usize].2; Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8) }
pub fn hit(o: Vec3, d: Vec3, v: [Vec3; 3]) -> Option<f32> {
    let (a, b) = (v[1] - v[0], v[2] - v[0]);
    let p = d.cross(b);
    let k = a.dot(p);
    if k.abs() < 1e-6 { return None; }
    let s = o - v[0];
    let u = s.dot(p) / k;
    let q = s.cross(a);
    let w = d.dot(q) / k;
    let t = b.dot(q) / k;
    (u >= 0. && w >= 0. && u + w <= 1. && t > 1.).then_some(t)
}
fn walk(ctx: &egui::Context, right: Vec3, fwd: Vec3) -> Vec3 {
    ctx.input(|i| {
        let k = |a: Key| i.key_down(a) as u8 as f32;
        (fwd * (k(Key::W) - k(Key::S)) + right * (k(Key::D) - k(Key::A)) + Vec3::Y * (k(Key::E) - k(Key::Q))).normalize_or_zero() * if i.modifiers.shift { 3. } else { 1. }
    })
}
/// Sections each job works on.
pub fn tags(l: Lens) -> &'static [Tag] {
    match l { Lens::Objects => &const { [*b"GOBJ"] }, Lens::Race => &const { [*b"KTPT", *b"CKPT", *b"JGPT", *b"ENPT", *b"ITPT", *b"CNPT", *b"MSPT"] }, Lens::Cameras => &const { [*b"CAME", *b"AREA", *b"POTI"] }, _ => &[] }
}

impl App {
    pub fn set_fly(&mut self, ctx: &egui::Context, on: bool) {
        self.fly = on;
        if on { self.eye_pane(); }
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(if on { egui::CursorGrab::Locked } else { egui::CursorGrab::None }));
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!on));
    }
    pub fn eye_pane(&mut self) -> usize {
        let k = if self.panes[self.active].proj == Proj::Persp && self.active < self.count { self.active } else { (0..self.count).find(|&k| self.panes[k].proj == Proj::Persp).unwrap_or(0) };
        if self.panes[k].proj != Proj::Persp { let (c, t) = (self.panes[k].center, self.panes[k].tex); self.panes[k] = Pane { tex: t, center: c, pos: c + Vec3::Y * 4000., ..Pane::new(Proj::Persp) }; }
        self.active = k;
        k
    }
    pub fn focus(&mut self, p: Vec3, dist: f32) {
        let k = self.eye_pane();
        // from above, so the camera doesn't end up under the floor
        self.panes[k].pitch = self.panes[k].pitch.min(-0.42);
        let f = self.panes[k].forward();
        self.panes[k].pos = p - f * dist;
        self.panes.iter_mut().for_each(|q| q.center = p);
    }
    pub fn tick(&mut self, ctx: &egui::Context, dt: f32) {
        if !self.fly { return; }
        if !ctx.input(|i| i.focused) && self.tour.is_none() { return self.set_fly(ctx, false); }
        let k = self.eye_pane();
        let (mut wheel, mut mv) = (0., egui::Vec2::ZERO);
        ctx.input(|i| i.events.iter().for_each(|e| match e { egui::Event::MouseMoved(d) => mv += *d, egui::Event::MouseWheel { delta, unit, .. } => wheel += if *unit == egui::MouseWheelUnit::Line { delta.y } else { delta.y / 50. }, _ => {} }));
        self.set.fly_speed = (self.set.fly_speed * 1.18f32.powf(wheel)).clamp(300., 120000.);
        let s = 0.0024 * self.set.look_speed;
        let v = &mut self.panes[k];
        v.yaw -= mv.x * s;
        v.pitch = (v.pitch - mv.y * s * if self.set.invert_look { -1. } else { 1. }).clamp(-1.5, 1.5);
        let (r, _, to) = v.axes();
        v.pos += walk(ctx, r, -to) * self.set.fly_speed * dt;
        ctx.request_repaint();
    }
    pub fn sel_pos(&self) -> Option<Vec3> {
        if self.lens == Lens::Shape { return self.shape_box().map(|(a, b)| (a + b) / 2. + self.shape.by.by); }
        let c = self.course.as_ref()?;
        let p: Vec<Vec3> = self.sel.iter().filter_map(|p| c.pos(*p)).collect();
        (!p.is_empty()).then(|| p.iter().sum::<Vec3>() / p.len() as f32)
    }
    fn sel_move(&mut self, d: Vec3) {
        if self.lens == Lens::Shape { self.shape.by.by += d; return; }
        let s = self.sel.clone();
        if let Some(c) = &mut self.course { s.iter().for_each(|p| c.shift(*p, d)); }
    }
    pub fn snapped(&self, p: Vec3) -> Vec3 {
        if !self.snap { return p; }
        let g = GRIDS[self.grid];
        vec3((p.x / g).round() * g, p.y, (p.z / g).round() * g)
    }
    pub fn views(&mut self, ui: &mut Ui) {
        self.keep_shape();
        self.strip(ui);
        let full = ui.available_rect_before_wrap();
        let rects = self.layout(ui, full);
        self.shown = rects.clone();
        self.hovered = None;
        for &(k, r) in &rects { self.input(ui, k, r); }
        let (items, over) = (self.items(), self.overlay());
        let mut solid = vec![];
        let c = self.course.as_ref().unwrap();
        let any_solid = rects.iter().any(|(k, _)| self.panes[*k].style == Style::Collision) || self.lens == Lens::Surface;
        if any_solid {
            for (t, f) in c.tris.iter().zip(&c.flags) {
                if self.hide_surface >> (f & 31) & 1 == 1 { continue; }
                let mut col = surface_color(*f).to_array();
                if self.lens == Lens::Surface && self.brush != (f & 31) { col = col.map(|x| (x as u32 * 4 / 5) as u8); col[3] = 255; }
                solid.extend(t.map(|p| Flat { p, c: col }));
            }
        }
        let ppp = ui.ctx().pixels_per_point();
        for &(k, r) in &rects {
            let v = self.panes[k].clone();
            let (rt, up, to) = v.axes();
            let back = if matches!(v.style, Style::Wire | Style::Collision) || v.proj != Proj::Persp { [0.086, 0.094, 0.11, 1.] } else { [0.32, 0.5, 0.72, 1.] };
            let mut o = vec![];
            let mut own = Over::default();
            if v.proj != Proj::Persp { self.grid_lines(&v, r, &mut own); }
            own.bake(&v, r, &mut o);
            over.bake(&v, r, &mut o);
            let mut own = Over::default();
            self.arrows(&v, r, &mut own);
            own.bake(&v, r, &mut o);
            let view = View { clip: v.clip(r), look: Mat4::from_cols(rt.extend(0.), up.extend(0.), to.extend(0.), Vec4::W).transpose(), eye: v.pos, style: if self.lens == Lens::Surface && v.style != Style::Wire { Style::Collision } else { v.style }, cut: if v.cut { v.cut_at } else { 1e9 }, back };
            let show = view.style == Style::Collision;
            let size = [(r.width() * ppp) as u32, (r.height() * ppp) as u32];
            self.gpu.scene = if v.proj == Proj::Persp { self.scene(v.pos) } else { Default::default() };
            let (tex, fresh) = self.gpu.draw(k, size, &view, &items, if show { &solid } else { &[] }, &o, self.time);
            if fresh || self.panes[k].tex.is_none() {
                let tv = tex.create_view(&Default::default());
                let mut er = self.rs.renderer.write();
                match self.panes[k].tex { Some(id) => er.update_egui_texture_from_wgpu_texture(&self.rs.device, &tv, wgpu::FilterMode::Linear, id), None => self.panes[k].tex = Some(er.register_native_texture(&self.rs.device, &tv, wgpu::FilterMode::Linear)) }
            }
            ui.painter().image(self.panes[k].tex.unwrap(), r, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
            self.labels(ui, k, r);
        }
        for &(k, r) in &rects {
            self.header(ui, k, r, rects.len());
            if rects.len() > 1 && k == self.active { outline(ui, r, 0., 2., p().accent.gamma_multiply(0.8)); }
        }
    }
    fn layout(&mut self, ui: &mut Ui, r: Rect) -> Vec<(usize, Rect)> {
        if let Some(k) = self.maxed { return vec![(k.min(self.count - 1), r)]; }
        let g = 2.;
        let (x, y) = (r.left() + r.width() * self.split.x, r.top() + r.height() * self.split.y);
        let b = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
        let (l, t, rr, bt) = (r.left(), r.top(), r.right(), r.bottom());
        let out = match (self.count, self.stacked) {
            (1, _) => vec![r],
            (2, false) => vec![b(l, t, x - g, bt), b(x + g, t, rr, bt)],
            (2, true) => vec![b(l, t, rr, y - g), b(l, y + g, rr, bt)],
            (3, false) => vec![b(l, t, x - g, bt), b(x + g, t, rr, y - g), b(x + g, y + g, rr, bt)],
            (3, true) => vec![b(l, t, rr, y - g), b(l, y + g, x - g, bt), b(x + g, y + g, rr, bt)],
            _ => vec![b(l, t, x - g, y - g), b(x + g, t, rr, y - g), b(l, y + g, x - g, bt), b(x + g, y + g, rr, bt)],
        };
        let bar = |rect: Rect, name: &str, cur| { let q = ui.interact(rect.expand(3.), ui.scope_id().with(name), Sense::drag()).on_hover_and_drag_cursor(cur); if q.hovered() || q.dragged() { ui.painter().rect_filled(rect, 0., p().accent); } q.drag_delta() };
        if self.count > 1 && !(self.count == 2 && self.stacked) {
            let top = if self.count == 3 && self.stacked { y } else { t };
            self.split.x = (self.split.x + bar(b(x - g, top, x + g, bt), "vx", CursorIcon::ResizeHorizontal).x / r.width()).clamp(0.2, 0.8);
        }
        if self.count > 2 || (self.count == 2 && self.stacked) {
            let left = if self.count == 3 && !self.stacked { x } else { l };
            self.split.y = (self.split.y + bar(b(left, y - g, rr, y + g), "hy", CursorIcon::ResizeVertical).y / r.height()).clamp(0.2, 0.8);
        }
        out.into_iter().enumerate().collect()
    }
    fn strip(&mut self, ui: &mut Ui) {
        let q = p();
        egui::Frame::new().fill(q.panel).inner_margin(egui::Margin { left: 8, right: 8, top: 0, bottom: 6 }).show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let hint = match (self.placing, self.lens) {
                (Some(id), _) => format!("Click to place {}, or drag to lay a line of them.  Shift keeps placing, Esc stops", obj_name(id).to_lowercase()),
                (_, Lens::Surface) => format!("Drag to paint {}.  Alt+click picks up a surface", kcl::SURFACES[self.brush as usize].0.to_lowercase()),
                (_, Lens::Shape) if self.craft.hand != Hand::Pick => match self.craft.hand { Hand::Road => "Click to put down points of the road.  Drag one to move it, with Alt up and down.  Enter builds it", Hand::Sculpt => "Drag over the land.  [ and ] change the size, Esc stops", _ => "Click the corners.  Enter makes it solid, Backspace takes one back" }.into(),
                (_, Lens::Shape) => "Click a piece, then drag it.  Shift+click takes more, drag empty space for a box".into(),
                (_, Lens::Look) => "Click any surface to see its pictures".into(),
                (_, Lens::Race | Lens::Cameras) => "Drag points to move them.  Ctrl+D adds one after the selected point".into(),
                _ => "Drag to move, Shift+click for more, drag empty space for a box".into(),
            };
            if ui.available_width() > 720. { ui.label(dim(hint)); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                for (n, icon) in [(4, ic::GRID_FOUR), (3, ic::SQUARE_SPLIT_HORIZONTAL), (2, ic::COLUMNS), (1, ic::SQUARE)] {
                    let on = self.count == n && self.maxed.is_none();
                    if tool(ui, icon, on, &format!("{n} view{}  (Alt+{n}){}", if n == 1 { "" } else { "s" }, if on && (n == 2 || n == 3) { ". Click again to flip" } else { "" })).clicked() {
                        if on { self.stacked = !self.stacked; }
                        (self.count, self.maxed, self.active) = (n, None, self.active.min(n - 1));
                    }
                }
                ui.add_space(8.);
                if tool(ui, ic::MAGNET, self.snap, "Snap to grid when moving (G)").clicked() { self.snap = !self.snap; }
                let b = ui.button(format!("{}  {}", ic::GRID_NINE, GRIDS[self.grid])).on_hover_text("Grid size, in game units ( [ and ] ). A kart is about 200 wide.");
                egui::Popup::menu(&b).show(|ui| for (k, g) in GRIDS.iter().enumerate() { if item(ui, ic::GRID_NINE, q.text, &g.to_string(), "", k == self.grid).clicked() { self.grid = k; ui.close(); } });
                if ui.button(format!("{}  Fly", ic::AIRPLANE_TILT)).on_hover_text("Fly through the 3D view (Z). WASD to move, wheel for speed").clicked() { self.set_fly(&ui.ctx().clone(), true); }
            });
        }));
    }
    fn header(&mut self, ui: &mut Ui, k: usize, r: Rect, shown: usize) {
        if self.fly && k == self.active { return; }
        let q = p();
        let mut ui = ui.new_child(egui::UiBuilder::new().id_salt(("pane", k)).max_rect(Rect::from_min_size(r.min + vec2(8., 8.), vec2(r.width() - 16., 28.))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let ui = &mut ui;
        ui.set_clip_rect(r);
        ui.spacing_mut().item_spacing.x = 4.;
        ui.visuals_mut().widgets.inactive.weak_bg_fill = q.panel.gamma_multiply(0.88);
        let now = PROJS.iter().find(|x| x.0 == self.panes[k].proj).unwrap().1;
        let b = ui.button(RichText::new(format!("{now}  {}", ic::CARET_DOWN)).font(bold(13.)));
        egui::Popup::menu(&b).show(|ui| for (x, n, d) in PROJS {
            if item(ui, if x == Proj::Persp { ic::CUBE } else { ic::SQUARE }, q.text, n, d, self.panes[k].proj == x).clicked() {
                let v = &mut self.panes[k];
                if v.proj == Proj::Persp && x != Proj::Persp { v.center = v.pos + v.forward() * 3000.; }
                (v.proj, v.style) = (x, if (x == Proj::Persp) != (v.proj == Proj::Persp) { Pane::new(x).style } else { v.style });
                ui.close();
            }
        });
        let now = STYLES.iter().find(|x| x.0 == self.panes[k].style).unwrap().1;
        let b = ui.button(RichText::new(if r.width() < 300. { ic::EYE.to_owned() } else { format!("{now}  {}", ic::CARET_DOWN) }).size(13.)).on_hover_text("How this view is drawn");
        egui::Popup::menu(&b).width(270.).show(|ui| {
            for (x, n, d) in STYLES { if item(ui, ic::EYE, q.text, n, d, self.panes[k].style == x).clicked() { self.panes[k].style = x; ui.close(); } }
            ui.separator();
            let v = &mut self.panes[k];
            switch(ui, "Cut away roofs", &mut v.cut);
            if v.cut { slide(ui, "Cut at height", &mut v.cut_at, -5000.0..=30000.0, ""); }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().button_padding.x = 6.;
            if self.maxed.is_none() && shown > 1 && ui.button(ic::X).on_hover_text("Close this view").clicked() { self.panes[k..].rotate_left(1); self.count -= 1; self.active = 0; }
            if self.count > 1 && ui.button(if self.maxed.is_some() { ic::ARROWS_IN_SIMPLE } else { ic::ARROWS_OUT_SIMPLE }).on_hover_text("Fill the window (Space)").clicked() { self.maxed = if self.maxed.is_some() { None } else { Some(k) }; }
        });
    }
    fn input(&mut self, ui: &mut Ui, k: usize, r: Rect) {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(r, ui.scope_id().with(("view", k)), Sense::click_and_drag());
        let at = resp.interact_pointer_pos().or(resp.hover_pos());
        if resp.hovered() { self.hovered = Some(k); }
        if self.fly { return; }
        if resp.is_pointer_button_down_on() || resp.clicked() { self.active = k; ctx.memory_mut(|m| m.stop_text_input()); }
        let persp = self.panes[k].proj == Proj::Persp;
        let (rt, up, to) = self.panes[k].axes();
        let d = resp.drag_delta();
        let (wheel, alt, shift, dt) = ctx.input(|i| (i.smooth_scroll_delta().y, i.modifiers.alt, i.modifiers.shift, i.stable_dt.min(0.05)));
        if resp.hovered() && wheel != 0. {
            let v = &mut self.panes[k];
            if persp { let dir = at.map_or(-to, |a| v.ray(r, a).1); v.pos += dir * wheel * 25.; } else {
                let before = at.map(|a| v.ray(r, a).0);
                v.upp = (v.upp * 0.9965f32.powf(wheel)).clamp(0.5, 1200.);
                if let (Some(b), Some(a)) = (before, at) { v.center += b - v.ray(r, a).0; }
            }
        }
        let look = resp.dragged_by(PointerButton::Secondary);
        if look && persp {
            let v = &mut self.panes[k];
            v.yaw -= d.x * 0.005;
            v.pitch = (v.pitch - d.y * 0.005).clamp(-1.5, 1.5);
            let s = walk(&ctx, rt, -to);
            v.pos += s * self.set.fly_speed * dt;
            if s != Vec3::ZERO { ctx.request_repaint(); }
        }
        if resp.dragged_by(PointerButton::Middle) || (look && !persp) {
            let v = &mut self.panes[k];
            let u = if persp { 12. } else { v.upp };
            let m = (up * d.y - rt * d.x) * u;
            if persp { v.pos += m } else { v.center += m }
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
        let Some(at) = at else { return };
        let v = self.panes[k].clone();
        if let Some(id) = self.placing {
            ctx.set_cursor_icon(CursorIcon::Crosshair);
            if resp.drag_started_by(PointerButton::Primary) { let a = ctx.input(|i| i.pointer.press_origin()).unwrap_or(at); self.drag = self.ground(&v, r, a).map(Drag::Line); }
            let from = if let Some(Drag::Line(a)) = self.drag { Some(a) } else { None };
            if (resp.clicked() || resp.drag_stopped()) && let Some(p) = self.ground(&v, r, at) {
                self.place(&ctx, id, from.unwrap_or(p), p);
                self.drag = None;
                if !shift { self.placing = None; }
            }
            return;
        }
        if self.lens == Lens::Surface {
            if resp.hovered() { ctx.set_cursor_icon(CursorIcon::Crosshair); }
            if (resp.clicked() || resp.dragged_by(PointerButton::Primary)) && let Some((p, i)) = self.ground_tri(&v, r, at) {
                if alt { self.brush = self.course.as_ref().unwrap().flags[i] & 31; return; }
                if self.drag != Some(Drag::Paint) {
                    self.course.as_mut().unwrap().mark(format!("paint {}", kcl::SURFACES[self.brush as usize].0.to_lowercase()));
                    self.drag = Some(Drag::Paint);
                }
                self.paint(p, i);
            }
            if resp.drag_stopped() || resp.clicked() { self.drag = None; }
            return;
        }
        if self.lens == Lens::Look {
            if resp.clicked() { self.air = None; self.pick_material(&v, r, at); }
            return;
        }
        if self.lens == Lens::Shape && self.craft.hand != Hand::Pick { return self.craft_pane(&ctx, &v, r, at, d, &resp, alt); }
        if resp.drag_started_by(PointerButton::Primary) {
            let from = ctx.input(|i| i.pointer.press_origin()).unwrap_or(at);
            self.drag = self.grab(&v, r, from, shift);
            if matches!(self.drag, Some(Drag::Move(_) | Drag::Axis(_))) && self.lens != Lens::Shape { let w = self.sel_name(); self.course.as_mut().unwrap().mark(format!("move {w}")); }
        }
        if resp.dragged_by(PointerButton::Primary) {
            match self.drag.clone() {
                Some(Drag::Axis(a)) => if let Some(c) = self.sel_pos() {
                    let (axis, u) = (Vec3::AXES[a], v.unit(r, c));
                    if let (Some(p0), Some(p1)) = (v.project(r, c), v.project(r, c + axis * u * 50.)) { let s = p1 - p0; self.sel_move(axis * u * 50. * d.dot(s) / s.length_sq().max(9.)); }
                },
                Some(Drag::Move(raw)) => if let Some(c) = self.sel_pos() {
                    let raw = raw + slide_by(&v, r, at, at - d, c);
                    self.drag = Some(Drag::Move(raw));
                    let to = self.snapped(raw);
                    self.sel_move((to - c) * vec3(1., matches!(v.proj, Proj::Front | Proj::Side) as u8 as f32, 1.));
                },
                _ => {}
            }
        }
        if resp.drag_stopped() {
            if let Some(Drag::Box(a)) = self.drag {
                let b = Rect::from_two_pos(a, at);
                if self.lens == Lens::Shape { self.drag = None; return self.shape_in(&v, r, b, shift); }
                let c = self.course.as_ref().unwrap();
                let hit: Vec<Pick> = tags(self.lens).iter().filter(|t| self.show(t)).flat_map(|t| c.picks(*t)).filter(|p| c.pos(*p).and_then(|q| v.project(r, q)).is_some_and(|q| b.contains(q)) && !(&p.tag == b"CKPT" && p.pt != 2)).collect();
                if shift { self.sel.extend(hit) } else { self.sel = hit }
            }
            self.drag = None;
            if self.lens == Lens::Shape { self.shape_commit(&ctx); }
        }
        if self.lens == Lens::Shape {
            if resp.clicked() { self.shape_click(&v, r, at, shift); }
            if resp.double_clicked() && let Some((a, b)) = self.shape_box() { self.focus((a + b) / 2., (b - a).length().max(2000.) * 1.2); }
            return;
        }
        if resp.clicked() {
            let h = self.find(&v, r, at);
            match (h, shift) { (Some(h), true) => if let Some(i) = self.sel.iter().position(|x| *x == h) { self.sel.remove(i); } else { self.sel.push(h) }, (h, false) => self.sel = h.into_iter().collect(), _ => {} }
        }
        if resp.double_clicked() && let Some(p) = self.sel_pos() { self.focus(p, 2500.); }
        resp.context_menu(|ui| {
            if self.sel.is_empty() { note(ui, "Click something first"); return; }
            if ui.button(format!("{}  Go to it", ic::CROSSHAIR)).clicked() { if let Some(p) = self.sel_pos() { self.focus(p, 2500.); } ui.close(); }
            if ui.button(format!("{}  Duplicate", ic::COPY)).clicked() { self.duplicate(); ui.close(); }
            if ui.button(format!("{}  Drop to the ground", ic::ARROW_LINE_DOWN)).clicked() { self.drop_down(); ui.close(); }
            if ui.button(format!("{}  Delete", ic::TRASH)).clicked() { self.delete(&ctx); ui.close(); }
        });
    }
    pub fn drop_down(&mut self) {
        let w = self.sel_name();
        let Some(c) = &mut self.course else { return };
        c.mark(format!("drop {w}"));
        for p in self.sel.clone() {
            if &p.tag == b"CKPT" { continue; }
            let Some(q) = c.pos(p) else { continue };
            let o = q + Vec3::Y * 200.;
            if let Some(t) = c.tris.iter().zip(&c.flags).filter(|(_, f)| solid_ground(**f)).filter_map(|(t, _)| hit(o, Vec3::NEG_Y, *t)).min_by(f32::total_cmp) { c.shift(p, Vec3::Y * (200. - t)); }
        }
    }
    /// The first ground straight down from a point.
    pub fn below(&self, o: Vec3) -> Option<Vec3> {
        let c = self.course.as_ref()?;
        c.tris.iter().zip(&c.flags).filter(|(_, f)| solid_ground(**f)).filter_map(|(t, _)| hit(o, Vec3::NEG_Y, *t)).min_by(f32::total_cmp).map(|t| o - Vec3::Y * t)
    }
    fn ground_tri(&self, v: &Pane, r: Rect, at: Pos2) -> Option<(Vec3, usize)> {
        let (o, d) = v.ray(r, at);
        let c = self.course.as_ref()?;
        let roof = if v.cut { v.cut_at } else { 1e9 };
        c.tris.iter().enumerate().filter(|(i, _)| self.hide_surface >> (c.flags[*i] & 31) & 1 == 0 && (self.lens == Lens::Surface || solid_ground(c.flags[*i]))).filter_map(|(i, t)| hit(o, d, *t).map(|t| (t, i))).filter(|(t, _)| (o + d * *t).y < roof).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(t, i)| (o + d * t, i))
    }
    fn ground(&self, v: &Pane, r: Rect, at: Pos2) -> Option<Vec3> { self.ground_tri(v, r, at).map(|x| x.0) }
    fn paint(&mut self, at: Vec3, i: usize) {
        let (brush, rad, trick) = (self.brush, self.brush_size, self.brush_trick);
        let c = self.course.as_mut().unwrap();
        let b = std::sync::Arc::make_mut(&mut c.doc.kcl);
        let up = |t: &[Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]).normalize_or(Vec3::Y);
        let n = up(&c.tris[i]);
        for (j, t) in c.tris.iter().enumerate() {
            let near = j == i || (((t[0] + t[1] + t[2]) / 3. - at).length() < rad && up(t).dot(n) > 0.7);
            if near {
                // shade stays; the variant goes back to 0 because its meaning changes with the surface
                let f = c.flags[j] & !0x20FF | brush | (self.brush_variant << 5) | (trick as u16) << 13;
                c.flags[j] = f;
                _ = kcl::set_flag(b, j, f);
            }
        }
    }
    fn pick_material(&mut self, v: &Pane, r: Rect, at: Pos2) {
        let (o, d) = v.ray(r, at);
        let roof = if v.cut { v.cut_at } else { 1e9 };
        let mut best: Option<(f32, String, usize)> = None;
        for i in self.items().iter().filter(|i| !i.sky) {
            let m = self.gpu.model(i.model).clone();
            let name = self.ids.iter().find(|x| *x.1 == i.model).map(|x| x.0.clone()).unwrap_or_default();
            for inst in &i.at {
                for dr in &m.draws {
                    for t in m.index[dr.first as usize..(dr.first + dr.count) as usize].chunks_exact(3) {
                        let w = |k: usize| { let q = &m.verts[t[k] as usize]; (inst.m * m.nodes[q.node as usize]).transform_point3(q.pos.into()) };
                        if let Some(t) = hit(o, d, [w(0), w(1), w(2)]) && (o + d * t).y < roof && best.as_ref().is_none_or(|b| t < b.0) { best = Some((t, name.clone(), dr.material)); }
                    }
                }
            }
        }
        self.mat = best.map(|b| (b.1, b.2));
    }
    /// The mouse while a road is drawn, land is shaped or solid ground is put down.
    fn craft_pane(&mut self, ctx: &egui::Context, v: &Pane, r: Rect, at: Pos2, d: egui::Vec2, resp: &egui::Response, alt: bool) {
        ctx.set_cursor_icon(CursorIcon::Crosshair); let press = ctx.input(|i| i.pointer.press_origin()).unwrap_or(at);
        // where there's no land, the height of the last point goes on
        let spot = |s: &Self, at: Pos2, y: Option<f32>| s.ground(v, r, at).or_else(|| { let (o, d) = v.ray(r, at); let t = (y? - o.y) / d.y; (t > 0. && t < 300_000.).then(|| o + d * t) });
        let close = |l: &[Vec3], at: Pos2| l.iter().enumerate().filter_map(|(i, p)| Some((i, v.project(r, *p)?.distance(at)))).filter(|x| x.1 < 14.).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        match self.craft.hand {
            Hand::Road => {
                let l: Vec<Vec3> = self.road.road.stops.iter().map(|s| s.at).collect();
                if resp.drag_started_by(PointerButton::Primary) { if let Some(i) = close(&l, press) { self.road.mark(); self.road.sel = Some(i); self.drag = Some(Drag::Move(l[i])); } else { self.drag = None; } }
                if resp.dragged_by(PointerButton::Primary) && let (Some(Drag::Move(_)), Some(i)) = (&self.drag, self.road.sel) && let Some(s) = self.road.road.stops.get_mut(i) { let side = matches!(v.proj, Proj::Front | Proj::Side); if alt || side { s.at.y -= d.y * v.unit(r, s.at); } if !alt { let m = slide_by(v, r, at, at - d, s.at); s.at += if side { m.with_y(0.) } else { m }; } }
                if resp.drag_stopped() { self.drag = None; }
                if resp.clicked() { let y = l.last().map(|p| p.y); let p = spot(self, at, y); self.road_click(close(&l, at), p); }
            }
            Hand::Sculpt => {
                self.craft.at = self.ground(v, r, at); if resp.drag_started_by(PointerButton::Primary) || resp.clicked() { self.craft.path = self.ground(v, r, press).into_iter().collect(); }
                if resp.dragged_by(PointerButton::Primary) && let Some(p) = self.craft.at && self.craft.path.last().is_none_or(|q| q.distance(p) > self.craft.brush.size / 5.) && self.craft.path.len() < 400 { self.craft.path.push(p); }
                if resp.drag_stopped() || resp.clicked() { self.craft_stroke(ctx); }
            }
            Hand::Sheet => {
                let y = self.craft.sheet.points.last().map(|p| p.y); let mut p = spot(self, at, y);
                // corners that are there already are taken exactly
                if let (Some(q), Some(c)) = (p, &self.course) && let Some(n) = c.tris.iter().flatten().chain(&self.craft.sheet.points).filter(|x| x.distance(q) < 4000.).filter_map(|x| Some((*x, v.project(r, *x)?.distance(at)))).filter(|x| x.1 < 12.).min_by(|a, b| a.1.total_cmp(&b.1)) { p = Some(n.0); }
                self.craft.at = p; if resp.clicked() && let Some(p) = p { let l = &mut self.craft.sheet.points; if l.len() > 2 && l[0] == p && self.craft.sheet.wall <= 0. { self.craft_sheet(ctx); } else if l.last() != Some(&p) { l.push(p); } }
            }
            Hand::Pick => {}
        }
    }
    fn grab(&mut self, v: &Pane, r: Rect, at: Pos2, shift: bool) -> Option<Drag> {
        if let Some(c) = self.sel_pos() {
            let u = v.unit(r, c);
            for a in 0..3 { for t in [30., 42., 54., 66., 76.] { if v.project(r, c + Vec3::AXES[a] * u * t).is_some_and(|p| p.distance(at) < 9.) && v.axes().2.dot(Vec3::AXES[a]).abs() < 0.95 { return Some(Drag::Axis(a)); } } }
        }
        if self.lens == Lens::Shape { return if self.shape_grab(v, r, at) { self.sel_pos().map(Drag::Move) } else { Some(Drag::Box(at)) }; }
        match self.find(v, r, at) {
            Some(h) => if !self.sel.contains(&h) { if !shift { self.sel.clear(); } self.sel.push(h); },
            None => return if self.sel_pos().and_then(|c| v.project(r, c)).is_some_and(|p| p.distance(at) < 24.) { self.sel_pos().map(Drag::Move) } else { Some(Drag::Box(at)) },
        }
        self.sel_pos().map(Drag::Move)
    }
    pub fn show(&self, t: &Tag) -> bool { !self.hidden.contains(t) }
    fn find(&self, v: &Pane, r: Rect, at: Pos2) -> Option<Pick> {
        let c = self.course.as_ref()?;
        let mut best: Option<(f32, Pick)> = None;
        for t in tags(self.lens).iter().filter(|t| self.show(t)) {
            for p in c.picks(*t) {
                let Some(mut w) = c.pos(p) else { continue };
                let mut reach = 13.;
                if t == b"GOBJ" {
                    if !self.seen_row(p.row) { continue; }
                    let row = &c.doc.kmp.rows(t)[p.row];
                    if let Some((_, m)) = obj_model(c, get_u16(row, 0)) {
                        let s: Vec3 = get_vec(row, 28).into();
                        w.y += (m.min.y + m.max.y) / 2. * s.y;
                        reach = ((m.max - m.min).max_element() * s.max_element() * 0.4 / v.unit(r, w).max(0.01)).clamp(12., 110.);
                    }
                }
                if v.proj == Proj::Persp && (w - v.pos).length() > 90000. { continue; }
                let Some(q) = v.project(r, w) else { continue };
                let mut d = q.distance(at);
                if &p.tag == b"CKPT" && p.pt == 2 {
                    let (a, b) = (c.pos(Pick { pt: 0, ..p }).and_then(|a| v.project(r, a)), c.pos(Pick { pt: 1, ..p }).and_then(|a| v.project(r, a)));
                    if let (Some(a), Some(b)) = (a, b) { let e = b - a; let k = ((at - a).dot(e) / e.length_sq().max(1.)).clamp(0., 1.); d = (a + e * k).distance(at) + 3.; }
                }
                if d < reach {
                    let score = d + if v.proj == Proj::Persp { (w - v.pos).length() / 300. } else { reach / 20. };
                    if best.is_none_or(|b| score < b.0) { best = Some((score, p)); }
                }
            }
        }
        best.map(|b| b.1)
    }
    fn items(&self) -> Vec<Item> {
        let Some(c) = &self.course else { return vec![] };
        let one = Inst { m: Mat4::IDENTITY, mark: [0.; 4] };
        let mut out = vec![];
        for (n, sky) in [("vrcorn_model.brres", true), ("course_model.brres", false), ("course_d_model.brres", false)] {
            if n == "course_d_model.brres" && self.ids.contains_key("course_model.brres") { continue; }
            if let Some(&m) = self.ids.get(n) { out.push(Item { model: m, at: vec![one], sky }); }
        }
        let mut by = std::collections::BTreeMap::<usize, Vec<Inst>>::new();
        if self.show(b"GOBJ") {
            for (i, g) in c.doc.kmp.rows(b"GOBJ").iter().enumerate() {
                if !self.seen_row(i) { continue; } let id = get_u16(g, 0);
                let Some((f, _)) = obj_model(c, id) else { continue };
                let mut a: Vec3 = get_vec(g, 16).into();
                if matches!(id, 101 | 102) { a.y += self.time * 60. + i as f32 * 40.; }
                let on = self.sel.iter().any(|p| &p.tag == b"GOBJ" && p.row == i);
                if let Some(m) = self.ids.get(f) { by.entry(*m).or_default().push(Inst { m: turn(get_vec(g, 4).into(), a, get_vec(g, 28).into()), mark: [1., 0.7, 0.18, if on { 0.4 } else { 0. }] }); }
            }
        }
        if let (Some(id), Some(k), Some(at)) = (self.placing, self.hovered, self.mouse)
            && let Some((f, _)) = obj_model(c, id) && let Some(r) = self.shown.iter().find(|x| x.0 == k)
            && let Some(p) = self.ground(&self.panes[k], r.1, at) && let Some(m) = self.ids.get(f)
        {
            let from = if let Some(Drag::Line(a)) = self.drag { a } else { p };
            for (q, yaw) in self.row_of(id, from, p) { by.entry(*m).or_default().push(Inst { m: turn(q, Vec3::Y * yaw, Vec3::ONE), mark: [1., 1., 1., 0.35] }); }
        }
        out.extend(by.into_iter().map(|(model, at)| Item { model, at, sky: false }));
        out
    }
    /// Places for one object, or for an even row between two points.
    pub fn row_of(&self, id: u16, a: Vec3, b: Vec3) -> Vec<(Vec3, f32)> {
        let lift = Vec3::Y * if matches!(id, 101 | 102) { 180. } else { 0. };
        let len = (b - a).length();
        if len < self.spacing * 0.6 { return vec![(self.snapped(b) + lift, self.lap_yaw(b))]; }
        let n = (len / self.spacing).round().max(1.) as usize;
        (0..=n).map(|i| { let p = a.lerp(b, i as f32 / n as f32); (p + lift, self.lap_yaw(p)) }).collect()
    }
    fn lap_yaw(&self, p: Vec3) -> f32 {
        let l = &self.course.as_ref().unwrap().lap;
        let Some(i) = (0..l.len().saturating_sub(1)).min_by(|a, b| (l[*a] - p).length_squared().total_cmp(&(l[*b] - p).length_squared())) else { return 0. };
        let d = l[i + 1] - l[i];
        d.x.atan2(d.z).to_degrees()
    }
    fn grid_lines(&self, v: &Pane, r: Rect, o: &mut Over) {
        let (rt, up, to) = v.axes();
        let mut g = GRIDS[self.grid];
        while g / v.upp < 9. { g *= 2.; }
        let (w, h) = (r.width() * v.upp / 2., r.height() * v.upp / 2.);
        let (cx, cy) = (v.center.dot(rt), v.center.dot(up));
        let back = to * (v.center.dot(to) - REACH * 0.98);
        let mut run = |c: f32, half: f32, oc: f32, oh: f32, a: Vec3, b: Vec3| {
            let mut i = ((c - half) / g).ceil() as i32;
            while (i as f32) * g < c + half {
                let k = if i == 0 { 0.7 } else if i % 8 == 0 { 0.32 } else { 0.12 };
                o.line(a * (i as f32 * g) + b * (oc - oh) + back, a * (i as f32 * g) + b * (oc + oh) + back, 1., fade(Color32::from_rgb(120, 140, 170), k));
                i += 1;
            }
        };
        run(cx, w, cy, h, rt, up);
        run(cy, h, cx, w, up, rt);
    }
    fn arrows(&self, v: &Pane, r: Rect, o: &mut Over) {
        let Some(c) = self.sel_pos() else { return };
        let u = v.unit(r, c);
        for (a, col) in Vec3::AXES.into_iter().zip([Color32::from_rgb(255, 92, 92), Color32::from_rgb(110, 225, 110), Color32::from_rgb(96, 160, 255)]) {
            if v.axes().2.dot(a).abs() > 0.97 { continue; }
            let e = c + a * u * 62.;
            o.line(c, e, 3.5, col);
            let (s, t) = (a.yzx() * u * 6., a.zxy() * u * 6.);
            for (x, y) in [(s, t), (t, -s), (-s, -t), (-t, s)] { o.tri([e + a * u * 16., e + x, e + y], col); }
        }
    }
    fn overlay(&self) -> Over {
        let mut o = Over::default();
        let Some(c) = &self.course else { return o };
        let k = &c.doc.kmp;
        let acc = p().accent;
        if self.lens == Lens::Shape { self.shape_over(&mut o); self.craft_over(&mut o); }
        self.ghost_over(&mut o);
        if self.lens == Lens::History { self.history_over(&mut o); return o; }
        let on = |t: &Tag, i: usize| self.sel.iter().any(|p| &p.tag == t && p.row == i);
        let up = Vec3::Y;
        let head = |o: &mut Over, p: Vec3, yaw: f32, s: f32, col| { let (z, x) = yaw.to_radians().sin_cos(); let (f, r) = (vec3(z, 0., x), vec3(x, 0., -z)); o.tri([p + f * s * 1.6, p - f * s * 0.8 + r * s, p - f * s * 0.8 - r * s], fade(col, 0.85)); o.line(p, p + up * s * 3., 2., col); };
        if self.lens == Lens::Race {
            if self.show(b"CKPT") {
                for (i, r) in k.rows(b"CKPT").iter().enumerate() {
                    let e = |j| c.pos(Pick { tag: *b"CKPT", row: i, pt: j }).unwrap();
                    let (a, b, key) = (e(0), e(1), r[17] != 255);
                    let col = if on(b"CKPT", i) { acc } else if key { Color32::from_rgb(255, 200, 60) } else { tag_color(b"CKPT") };
                    let h = up * if key { 900. } else { 550. };
                    o.quad(a, b, b + h, a + h, fade(col, if on(b"CKPT", i) { 0.4 } else { 0.16 }));
                    for (x, y) in [(a, b), (a, a + h), (b, b + h)] { o.line(x, y, if key { 3. } else { 1.5 }, col); }
                }
            }
            for (t, g) in [(b"ENPT", b"ENPH"), (b"ITPT", b"ITPH")] {
                if !self.show(t) { continue; }
                let paths = c.paths(*t, *g);
                for (pts, next) in &paths {
                    let l: Vec<Vec3> = pts.iter().map(|p| *p + up * 60.).collect();
                    o.path(&l, 3., tag_color(t));
                    for n in next { if let (Some(a), Some(b)) = (l.last(), paths.get(*n).and_then(|x| x.0.first())) { o.line(*a, *b + up * 60., 2., fade(tag_color(t), 0.7)); } }
                }
            }
            for t in [b"KTPT", b"JGPT", b"CNPT", b"MSPT"] {
                if !self.show(t) { continue; }
                for (i, r) in k.rows(t).iter().enumerate() { head(&mut o, get_vec(r, 0).into(), get_f32(r, 16), 230., if on(t, i) { acc } else { tag_color(t) }); }
            }
        }
        if matches!(self.lens, Lens::Cameras | Lens::Objects) && self.show(b"POTI") {
            let used: Vec<u16> = self.sel.iter().filter(|p| &p.tag == b"GOBJ").map(|p| get_u16(&k.rows(b"GOBJ")[p.row], 40)).collect();
            for (i, r) in k.rows(b"POTI").iter().enumerate() {
                let hot = used.contains(&(i as u16)) || on(b"POTI", i);
                if self.lens == Lens::Objects && !hot { continue; }
                let mut pts: Vec<Vec3> = (0..r.len() / 16).map(|j| get_vec(r, 4 + j * 16).into()).collect();
                if r[3] == 0 && pts.len() > 2 { pts.push(pts[0]); }
                o.path(&pts, if hot { 3. } else { 1.5 }, if hot { acc } else { fade(tag_color(b"POTI"), 0.7) });
            }
        }
        if self.lens == Lens::Cameras {
            self.flight_over(&mut o);
            if self.show(b"AREA") {
                for (i, r) in k.rows(b"AREA").iter().enumerate() {
                    let col = if on(b"AREA", i) { acc } else { tag_color(b"AREA") };
                    let m = turn(get_vec(r, 4).into(), get_vec(r, 16).into(), get_vec(r, 28).into()) * Mat4::from_translation(up * 5000.) * Mat4::from_scale(Vec3::splat(5000.));
                    if r[0] == 0 { o.cube(m, 2., col) } else { let ring = |y: f32| -> Vec<Vec3> { (0..=40).map(|j| { let (s, q) = (j as f32 / 40. * std::f32::consts::TAU).sin_cos(); m.transform_point3(vec3(q, y, s)) }).collect() }; o.path(&ring(-1.), 2., col); o.path(&ring(1.), 2., col); }
                }
            }
            if self.show(b"CAME") {
                for (i, r) in k.rows(b"CAME").iter().enumerate().filter(|(_, r)| matches!(r[0], 4 | 5)) {
                    let col = if on(b"CAME", i) { acc } else { tag_color(b"CAME") };
                    let v = |a| Vec3::from(get_vec(r, a));
                    o.line(v(12), v(44), 1.5, fade(col, 0.6));
                    o.line(v(44), v(56), 2.5, col);
                }
            }
        }
        if self.lens == Lens::Objects {
            for p in self.sel.iter().filter(|p| &p.tag == b"GOBJ") {
                let r = &k.rows(b"GOBJ")[p.row];
                let (min, max) = obj_model(c, get_u16(r, 0)).map_or((Vec3::splat(-100.), Vec3::splat(100.)), |(_, m)| (m.min, m.max));
                o.cube(turn(get_vec(r, 4).into(), get_vec(r, 16).into(), get_vec(r, 28).into()) * Mat4::from_translation((min + max) / 2.) * Mat4::from_scale((max - min) / 2. + 4.), 2., acc);
            }
        }
        if let Some(l) = c.lap.get(self.lap_at) { o.line(*l, *l + up * 2500., 3., acc); }
        o
    }
    fn labels(&mut self, ui: &mut Ui, k: usize, r: Rect) {
        let v = self.panes[k].clone();
        let q = p();
        let pt = ui.painter_at(r);
        let persp = v.proj == Proj::Persp;
        let c = self.course.as_ref().unwrap();
        let ink = Color32::from_rgb(20, 22, 26);
        let mut used: Vec<Rect> = vec![];
        for t in tags(self.lens).iter().filter(|t| self.show(t)) {
            for x in c.picks(*t) {
                if t == b"GOBJ" && !self.seen_row(x.row) { continue; }
                let Some(w) = c.pos(x) else { continue };
                let on = self.sel.contains(&x);
                let far = if persp { (w - v.pos).length() } else { 0. };
                if far > 60000. { continue; }
                let Some(s) = v.project(r, w).filter(|s| r.contains(*s)) else { continue };
                let row = &c.doc.kmp.rows(t)[x.row];
                let bare = t == b"GOBJ" && obj_model(c, get_u16(row, 0)).is_none();
                if t != b"GOBJ" || bare { if !(t == b"CKPT" && x.pt != 2 && !on) { pt.circle(s, if on { 7. } else { 4. }, if on { q.accent } else { tag_color(t) }, Stroke::new(1.5, ink)); } }
                let text = match t { b"GOBJ" if on || (bare && far < 15000.) => obj_name(get_u16(row, 0)).to_owned(), b"CKPT" if x.pt == 2 && row[17] == 0 => "Finish line".into(), b"CKPT" if x.pt == 2 && row[17] != 255 => format!("Key {}", row[17]), b"CKPT" if x.pt < 2 => continue, b"KTPT" => "Start".into(), b"CAME" if x.pt == 0 => format!("Camera {}", x.row + 1), b"AREA" => format!("Area {}", x.row + 1), b"JGPT" if far < 25000. => format!("Respawn {}", x.row + 1), _ if on => format!("{}", x.row + 1), _ => continue };
                let g = pt.layout_no_wrap(text, bold(12.), if on { q.on_accent } else { ink });
                let b = Rect::from_center_size(s - vec2(0., 20.), g.size() + vec2(12., 4.));
                if b.top() < r.top() + 40. || used.iter().any(|u| u.intersects(b)) { continue; }
                used.push(b);
                pt.rect_filled(b, 6., if on { q.accent } else { tag_color(t) });
                pt.galley(b.center() - g.size() / 2., g, ink);
            }
        }
        if self.lens == Lens::Surface && self.hovered == Some(k) && let Some(at) = self.mouse && let Some((w, i)) = self.ground_tri(&v, r, at) {
            let ring: Vec<Pos2> = (0..=36).filter_map(|j| { let (s, c) = (j as f32 / 36. * std::f32::consts::TAU).sin_cos(); v.project(r, w + vec3(c, 0.05, s) * self.brush_size) }).collect();
            pt.line(ring.clone(), Stroke::new(4., ink));
            pt.line(ring, Stroke::new(2., Color32::WHITE));
            shadowed(&pt, at + vec2(16., 18.), Align2::LEFT_TOP, kcl::SURFACES[(c.flags[i] & 31) as usize].0, 14., Color32::WHITE);
        }
        if let (Some(Drag::Box(a)), true, Some(b)) = (&self.drag, k == self.active, ui.ctx().pointer_interact_pos()) { pt.rect(Rect::from_two_pos(*a, b), 2., q.accent.gamma_multiply(0.15), Stroke::new(1.5, q.accent), egui::StrokeKind::Inside); }
        if !persp {
            let c = pos2(r.left() + 22., r.bottom() - 22.);
            let (rt, up, _) = v.axes();
            for (dir, a) in [(vec2(1., 0.), rt), (vec2(0., -1.), up)] {
                let i = (0..3).find(|i| a[*i].abs() > 0.5).unwrap_or(0);
                let col = [Color32::from_rgb(255, 110, 110), Color32::from_rgb(120, 225, 120), Color32::from_rgb(120, 175, 255)][i];
                pt.arrow(c, dir * 26., Stroke::new(2., col));
                pt.text(c + dir * 36., Align2::CENTER_CENTER, format!("{}{}", if a[i] < 0. { "-" } else { "" }, ["X", "Y", "Z"][i]), bold(12.), col);
            }
        }
        if self.fly && k == self.active {
            let c = r.center();
            for d in [vec2(1., 0.), vec2(-1., 0.), vec2(0., 1.), vec2(0., -1.)] { pt.line_segment([c + d * 5., c + d * 12.], Stroke::new(1.5, Color32::WHITE)); }
            shadowed(&pt, pos2(c.x, r.bottom() - 20.), Align2::CENTER_BOTTOM, &format!("Speed {:.1}x     Wheel: speed   Shift: faster   E Q: up, down   Z: stop", self.set.fly_speed / 6000.), 14., Color32::WHITE);
        }
    }
}
use glam::Vec3Swizzles as _;
fn slide_by(v: &Pane, r: Rect, now: Pos2, was: Pos2, c: Vec3) -> Vec3 {
    if v.proj != Proj::Persp { return v.ray(r, now).0 - v.ray(r, was).0; }
    let on = |q| { let (o, d) = v.ray(r, q); let t = (c.y - o.y) / d.y; (t > 0. && t < 200000.).then(|| o + d * t) };
    on(now).zip(on(was)).map_or(Vec3::ZERO, |(a, b)| a - b)
}
/// Surfaces a thing can stand on, or that stop the eye.
pub fn solid_ground(f: u16) -> bool { !matches!(f & 31, 13 | 14 | 16 | 18 | 24 | 26 | 27 | 28 | 31 | 20) }
pub fn shadowed(pt: &egui::Painter, at: Pos2, a: Align2, s: &str, size: f32, col: Color32) {
    for d in [vec2(-1.5, 0.), vec2(1.5, 0.), vec2(0., -1.5), vec2(0., 1.5)] { pt.text(at + d, a, s, bold(size), Color32::from_black_alpha(190)); }
    pt.text(at, a, s, bold(size), col);
}
