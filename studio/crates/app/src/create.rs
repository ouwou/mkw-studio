//! The New track page: draw a track on a map, or bring a 3D model, and see it finished right away.
use mkw_formats::kmp::{get_u16, get_vec};
use std::path::{Path, PathBuf};

use egui::{Align2, Color32, Key, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use glam::{Mat4, Vec3, Vec4, vec3};
use mkw_formats::kcl;
use mkw_models::{art, render::{Item, Renderer, Style, View}, scene::Scene};

use crate::course::Course;
use crate::jobs::{Job, finished};
use crate::maker::{self, Order, Plan, Report, Sky, Stop, THEMES};
use crate::theme::{icon as ic, *};
use crate::{App, Page, vfs};

/// A 3D view that turns round something.
pub struct Orbit { pub yaw: f32, pub pitch: f32, pub zoom: f32, pub spin: bool, tex: Option<egui::TextureId> }
impl Default for Orbit { fn default() -> Self { Self { yaw: 0.6, pitch: 0.75, zoom: 1., spin: false, tex: None } } }
impl Orbit {
    pub fn show(&mut self, ui: &mut Ui, r: Rect, rs: &eframe::egui_wgpu::RenderState, gpu: &mut Renderer, items: &[Item], low: Vec3, high: Vec3, time: f32) {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(r, ui.scope_id().with("orbit"), Sense::click_and_drag());
        if resp.dragged() { let d = resp.drag_delta(); self.yaw -= d.x * 0.01; self.pitch = (self.pitch + d.y * 0.01).clamp(-1.5, 1.5); self.spin = false; }
        if resp.hovered() { self.zoom = (self.zoom * (1. - ctx.input(|i| i.smooth_scroll_delta.y) * 0.002)).clamp(0.05, 6.); }
        if resp.double_clicked() { self.spin = !self.spin; }
        if self.spin { self.yaw += ctx.input(|i| i.stable_dt).min(0.1) * 0.4; ctx.request_repaint(); }
        let (mid, big) = ((low + high) / 2., (high - low).length().max(1.));
        let back = vec3(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), self.yaw.cos() * self.pitch.cos());
        let eye = mid + back * big * 1.05 * self.zoom;
        let rt = (-back).cross(Vec3::Y).normalize_or(Vec3::X);
        let look = Mat4::from_cols(rt.extend(0.), rt.cross(-back).extend(0.), back.extend(0.), Vec4::W).transpose();
        let bg = if is_light() { [0.8, 0.82, 0.86, 1.] } else { [0.1, 0.11, 0.13, 1.] };
        let v = View { clip: Mat4::perspective_infinite_reverse_rh(0.75, r.width() / r.height().max(1.), (big * 0.002).max(1.)) * Mat4::look_to_rh(eye, -back, Vec3::Y), look, eye, style: Style::Rendered, cut: 1e9, back: bg };
        let k = ctx.pixels_per_point();
        let (tex, fresh) = gpu.draw(0, [(r.width() * k) as u32, (r.height() * k) as u32], &v, items, &[], &[], time);
        if fresh || self.tex.is_none() {
            let tv = tex.create_view(&Default::default());
            let mut er = rs.renderer.write();
            match self.tex { Some(id) => er.update_egui_texture_from_wgpu_texture(&rs.device, &tv, wgpu::FilterMode::Linear, id), None => self.tex = Some(er.register_native_texture(&rs.device, &tv, wgpu::FilterMode::Linear)) }
        }
        ui.painter().image(self.tex.unwrap(), r, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
    }
}
type Done = Result<(Course, Report), String>;
pub struct Create {
    pub model: bool,
    /// A battle arena instead of a track.
    pub arena: Option<maker::arena::Arena>,
    pub name: String,
    pub plan: Plan,
    pub sel: Option<usize>,
    undo: Vec<Plan>, redo: Vec<Plan>,
    was: Option<Plan>,
    mid: Vec3, unit: f32, framed: bool,
    drag: Option<usize>,
    pub scene: Option<(PathBuf, std::sync::Arc<Scene>)>,
    loading: Option<Job<Result<(PathBuf, Scene), String>>>,
    pub order: Order,
    pub by_hand: bool,
    ground: Vec<[Pos2; 3]>,
    job: Option<Job<Result<(Course, Report), String>>>,
    dirty: Option<f64>,
    pub ready: Option<Done>,
    gpu: Option<Renderer>, items: Vec<Item>, orbit: Orbit, box_: (Vec3, Vec3),
    /// The file this drawing was saved to before.
    pub file: Option<PathBuf>,
}
impl Default for Create { fn default() -> Self { Self { model: false, arena: None, name: "My track".into(), plan: preset(0), sel: None, undo: vec![], redo: vec![], was: None, mid: Vec3::ZERO, unit: 60., framed: false, drag: None, scene: None, loading: None, order: Order::default(), by_hand: false, ground: vec![], job: None, dirty: Some(0.), ready: None, gpu: None, items: vec![], orbit: Orbit::default(), box_: Default::default(), file: None } } }
pub const PRESETS: [&str; 4] = ["Hills and a bridge", "Oval", "Figure eight", "Long and winding"];
pub fn preset(i: usize) -> Plan {
    let s = |x: f32, y: f32, z: f32| Stop { at: [x, y, z], ..Default::default() };
    let stops = match i {
        1 => vec![s(0., 0., 12000.), s(-14000., 0., 12000.), Stop { bank: -14., ..s(-22000., 0., 0.) }, Stop { items: true, ..s(-14000., 0., -12000.) }, Stop { boost: true, ..s(0., 0., -12000.) }, s(14000., 0., -12000.), Stop { bank: -14., ..s(22000., 0., 0.) }, Stop { items: true, ..s(14000., 0., 12000.) }],
        2 => (0..12).map(|k| { let t = k as f32 / 12. * std::f32::consts::TAU; Stop { items: k == 2 || k == 8, ..s(t.sin() * 20000., 1600. + (t).cos() * 1600., -(t * 2.).sin() * 12000.) } }).collect(),
        3 => vec![s(0., 0., 20000.), s(-12000., 0., 20000.), s(-20000., 500., 12000.), Stop { items: true, ..s(-12000., 1200., 6000.) }, s(-20000., 1800., -2000.), s(-13000., 2400., -10000.), s(-20000., 2600., -19000.), Stop { boost: true, ..s(-8000., 2600., -22000.) }, Stop { gap: true, ..s(4000., 2400., -20000.) }, Stop { items: true, ..s(12000., 1600., -13000.) }, s(21000., 1200., -17000.), s(26000., 900., -6000.), s(16000., 600., -1000.), s(20000., 300., 8000.), Stop { items: true, ..s(12000., 0., 14000.) }],
        _ => vec![s(0., 0., 16000.), s(0., 0., 4000.), s(-3000., 300., -9000.), Stop { bank: 12., ..s(-13000., 1200., -15000.) }, Stop { items: true, ..s(-22000., 2200., -7000.) }, s(-20000., 2600., 5000.), Stop { boost: true, ..s(-10000., 2400., 7000.) }, s(4000., 2600., 6500.), s(13000., 2600., 6000.), Stop { bank: -10., ..s(20000., 1800., -2000.) }, Stop { items: true, ..s(19000., 1000., -13000.) }, s(28000., 600., -19000.), Stop { gap: true, ..s(33000., 300., -8000.) }, s(33000., -100., 1500.), s(30000., 0., 14000.), Stop { items: true, bank: 8., ..s(18000., 0., 24000.) }, s(5000., 0., 25000.)],
    };
    Plan { stops, ..Default::default() }
}
pub fn drawings(lib: &Path) -> PathBuf { lib.join("drawings") }
/// The drawing a track in the library came from.
pub fn drawing_of(lib: &Path, track: &Path) -> PathBuf { drawings(lib).join(track.with_extension("json").file_name().unwrap_or_default()) }

impl App {
    /// Starts the page with nothing on it but a first idea.
    pub fn new_track(&mut self) { if self.make.file.is_some() { self.make = Create::default(); } self.page = Page::Make; }
    pub fn bring_model(&mut self, ctx: &egui::Context, p: PathBuf) {
        self.page = Page::Make; self.make.model = true;
        self.make.loading = Some(Job::start(ctx, format!("Reading {}", p.file_name().unwrap_or_default().to_string_lossy()), move || maker::open_model(&p).map(|s| (p, s))));
    }
    /// Opens the drawing of a track again.
    pub fn redraw(&mut self, ctx: &egui::Context, track: &Path) {
        let f = drawing_of(&self.set.library, track);
        match std::fs::read(&f).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())) {
            Ok(plan) => { self.make = Create { plan, name: crate::library::label(track), file: Some(track.into()), ..Default::default() }; self.page = Page::Make; }
            Err(e) => self.say(ctx, format!("The drawing can't be read: {e}")),
        }
    }
    fn make_changed(&mut self, ctx: &egui::Context) { self.make.dirty = Some(ctx.input(|i| i.time)); }
    /// Keeps the finished track in the library and opens it.
    pub fn keep_track(&mut self, ctx: &egui::Context) {
        let Some(Ok((c, _))) = &self.make.ready else { return };
        let dir = self.set.library.join("tracks");
        // a track that was drawn here before is replaced, anything else gets a new name
        let to = match &self.make.file { Some(f) if crate::library::label(f) == self.make.name => f.clone(), _ => maker::free_name(&dir, &self.make.name) };
        let r = std::fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|()| vfs::write_safely(&to, &c.bytes())).and_then(|()| {
            if self.make.model || self.make.arena.is_some() { return Ok(()); }
            let d = drawing_of(&self.set.library, &to); std::fs::create_dir_all(drawings(&self.set.library)).map_err(|e| e.to_string())?;
            vfs::write_safely(&d, &serde_json::to_vec_pretty(&self.make.plan).map_err(|e| e.to_string())?)
        });
        match r {
            Ok(()) => { if !self.make.model && self.make.arena.is_none() { self.make.file = Some(to.clone()); } self.lib.refresh(ctx, &self.set.library.clone(), &self.set.sources); self.open(ctx, &to); self.say(ctx, "Your track is ready. Press Play to drive it") }
            Err(e) => self.say(ctx, e),
        }
    }
    pub fn poll_make(&mut self, ctx: &egui::Context) {
        if let Some(r) = finished(&mut self.make.loading) { match r {
            Ok((p, s)) => {
                let m = &mut self.make;
                m.order = Order { surfaces: s.mats.iter().map(|m| (m.name.clone(), maker::guess(&m.name))).collect(), ..Order { scale: m.order.scale, ..Default::default() } };
                // game models are in game units already, and Blender works in metres
                let (lo, hi) = s.bounds(); let w = (hi - lo).x.max((hi - lo).z);
                m.order.scale = if w > 20_000. { 1. } else if w < 40. { (40_000. / w.max(0.01)).round() } else { 100. };
                m.name = crate::library::label(&p); m.scene = Some((p, std::sync::Arc::new(s))); (m.framed, m.ground, m.by_hand, m.ready, m.dirty) = (false, vec![], false, None, Some(0.));
            }
            Err(e) => self.say(ctx, e),
        } }
        if let Some(r) = finished(&mut self.make.job) {
            let m = &mut self.make;
            if let Ok((c, _)) = &r {
                let g = m.gpu.get_or_insert_with(|| Renderer::new(&self.rs.device, &self.rs.queue));
                m.items = crate::library::stage(g, c);
                let far = c.lap.iter().fold((Vec3::MAX, Vec3::MIN), |a, p| (a.0.min(*p), a.1.max(*p)));
                m.box_ = if let Some(a) = &m.arena { (vec3(-a.size, 5500., -a.size), vec3(a.size, 7000., a.size)) } else if c.lap.is_empty() { (Vec3::ZERO, Vec3::splat(9000.)) } else { far };
            }
            m.ready = Some(r);
        }
        if self.page != Page::Make { return; }
        let now = ctx.input(|i| i.time);
        // wait until the hand rests
        if let Some(t) = self.make.dirty && self.make.job.is_none() && self.make.drag.is_none() {
            if now - t < 0.25 { ctx.request_repaint_after(std::time::Duration::from_millis(100)); return; }
            self.make.dirty = None;
            let (game, name) = (self.set.files(), self.make.name.clone());
            if let Some(p) = self.make.arena.clone() {
                self.make.job = Some(Job::start(ctx, "Building", move || { let (a, r) = maker::arena::build(&p, &game)?; Ok((Course::from_file(&name, Path::new(""), a)?, r)) }));
            } else if self.make.model {
                let Some((_, s)) = &self.make.scene else { return };
                let (s, mut o) = (s.clone(), self.make.order.clone()); if !self.make.by_hand { o.lap.clear(); }
                self.make.job = Some(Job::start(ctx, "Building", move || { let (a, r) = maker::make((*s).clone(), &o, &game)?; Ok((Course::from_file(&name, Path::new(""), a)?, r)) }));
            } else {
                let p = self.make.plan.clone();
                self.make.job = Some(Job::start(ctx, "Building", move || { let (a, r) = maker::make_drawn(&p, &game)?; Ok((Course::from_file(&name, Path::new(""), a)?, r)) }));
            }
        }
    }
    pub fn make_page(&mut self, ui: &mut Ui) {
        let q = p();
        let ctx = ui.ctx().clone();
        if self.make.was.is_none() { self.make.was = Some(self.make.plan.clone()); }
        egui::Panel::left("make").exact_size(330.).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
            egui::Panel::bottom("make_go").show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin { top: 8, ..Default::default() })).show(ui, |ui| self.make_go(ui, &ctx));
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                title(ui, "New track");
                ui.horizontal_wrapped(|ui| for (on, arena, t) in [(false, false, format!("{}  Draw it", ic::PENCIL_LINE)), (true, false, format!("{}  From a 3D model", ic::CUBE)), (false, true, format!("{}  Arena", ic::SWORD))] {
                    let now = (self.make.model, self.make.arena.is_some()); if ui.selectable_label(now == (on, arena), t).clicked() && now != (on, arena) { self.make.model = on; self.make.arena = arena.then(Default::default); self.make.framed = false; self.make.ready = None; self.make_changed(&ctx); }
                });
                ui.add_space(6.);
                if self.make.arena.is_some() { self.arena_side(ui, &ctx); } else if self.make.model { self.model_side(ui, &ctx); } else { self.draw_side(ui, &ctx); }
            });
        });
        let r = ui.available_rect_before_wrap();
        let side = r.width() > r.height() * 1.25;
        let (a, b) = if side { r.split_left_right_at_fraction(0.5) } else { r.split_top_bottom_at_fraction(0.5) };
        if self.make.arena.is_some() { self.arena_view(ui, a.shrink(5.)); } else if !self.make.model || self.make.scene.is_some() { self.map_view(ui, &ctx, a.shrink(5.)); } else {
            ui.painter().text(a.center() - vec2(0., 20.), Align2::CENTER_CENTER, ic::CUBE, body(60.), q.dim);
            ui.painter().text(a.center() + vec2(0., 34.), Align2::CENTER_CENTER, "Drop a .glb, .gltf or .obj file here", body(16.), q.dim);
        }
        let b = b.shrink(5.);
        let m = &mut self.make;
        match (&m.ready, m.gpu.as_mut()) {
            (Some(Ok(_)), Some(g)) => { m.orbit.show(ui, b, &self.rs, g, &m.items, m.box_.0, m.box_.1, self.time); ui.painter().text(b.left_bottom() + vec2(12., -12.), Align2::LEFT_BOTTOM, "Drag to turn, scroll to zoom, double-click to spin", body(12.5), Color32::WHITE); if ctx.input(|i| i.focused) { ctx.request_repaint(); } }
            _ => { ui.painter().rect_filled(b, 8., q.panel); let t = match &m.ready { Some(Err(e)) => e.clone(), _ => m.job.as_ref().or(None).map_or(String::new(), |j| format!("{}...", j.name)) }; let bad = matches!(m.ready, Some(Err(_))); let g = ui.painter().layout(t, body(15.), if bad { q.bad } else { q.dim }, b.width() * 0.8); ui.painter().galley(b.center() - g.size() / 2., g, q.text); }
        }
        if m.job.is_some() { ui.put(Rect::from_center_size(b.right_top() + vec2(-24., 24.), vec2(24., 24.)), egui::Spinner::new()); }
        // one step back for every change that came to rest
        if !ctx.input(|i| i.pointer.any_down()) && self.make.was.as_ref() != Some(&self.make.plan) { let now = self.make.plan.clone(); if let Some(w) = self.make.was.replace(now) { self.make.undo.push(w); self.make.redo.clear(); } self.make_changed(&ctx); }
        if !ctx.text_edit_focused() && !self.make.model && self.make.arena.is_none() {
            let hit = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k));
            if hit(Key::Z) { self.step_plan(&ctx, true); } if hit(Key::Y) { self.step_plan(&ctx, false); }
            if ctx.input(|i| i.key_pressed(Key::Delete)) && let Some(i) = self.make.sel && self.make.plan.stops.len() > 3 { self.make.plan.stops.remove(i); self.make.sel = None; }
            if ctx.input(|i| i.key_pressed(Key::Escape)) { self.make.sel = None; }
        }
    }
    pub fn step_plan(&mut self, ctx: &egui::Context, back: bool) {
        let m = &mut self.make;
        let (a, b) = if back { (&mut m.undo, &mut m.redo) } else { (&mut m.redo, &mut m.undo) };
        let Some(p) = a.pop() else { return }; b.push(std::mem::replace(&mut m.plan, p)); m.was = Some(m.plan.clone()); m.sel = None;
        self.make_changed(ctx);
    }
    fn make_go(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p();
        if let Some(Ok((_, r))) = &self.make.ready {
            if self.make.arena.is_some() { note(ui, format!("{} faces, {:.1} MB.", r.triangles, r.bytes as f32 / 1048576.)); } else { note(ui, format!("A lap takes about {:.0} seconds. {} faces, {:.1} MB.", r.seconds, r.triangles, r.bytes as f32 / 1048576.)); }
            for n in r.notes.iter().filter(|n| !n.starts_with("Moved by") && !n.starts_with("The start was")) { ui.colored_label(q.bad, format!("{}  {n}", ic::INFO)); }
        }
        row(ui, "Name", |ui| _ = ui.add(egui::TextEdit::singleline(&mut self.make.name).desired_width(210.)));
        let ok = matches!(self.make.ready, Some(Ok(_))) && self.make.job.is_none() && self.make.dirty.is_none();
        if ui.add_enabled_ui(ok, |ui| primary(ui, &format!("{}  Make this {}", ic::FLAG_CHECKERED, if self.make.arena.is_some() { "arena" } else { "track" }))).inner.on_hover_text("Saves it in your library and opens it in the editor").clicked() { self.keep_track(ctx); }
    }
    fn arena_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        use maker::arena::MIDDLES; let Some(a) = &mut self.make.arena else { return }; let old = a.clone(); note(ui, "Everything for balloon and coin battles, for up to 12 players: starts, item boxes, coins, and ways for the computer's drivers. Change it like any track afterwards.");
        head(ui, "The place"); row(ui, "Look", |ui| _ = egui::ComboBox::from_id_salt("theme").width(180.).selected_text(THEMES.iter().find(|t| t.name == a.theme).map_or("", |t| t.label)).show_ui(ui, |ui| for t in &THEMES { ui.selectable_value(&mut a.theme, t.name.into(), t.label); }));
        row(ui, "Shape", |ui| { ui.selectable_value(&mut a.round, false, "Square"); ui.selectable_value(&mut a.round, true, "Round"); }); slide(ui, "Size", &mut a.size, 4000.0..=20_000., "").on_hover_text("From the middle to the edge. The game's own arenas have 8,000 to 15,000");
        row(ui, "Middle", |ui| _ = egui::ComboBox::from_id_salt("middle").width(180.).selected_text(MIDDLES.iter().find(|m| m.0 == a.middle).map_or("", |m| m.1)).show_ui(ui, |ui| for m in MIDDLES { ui.selectable_value(&mut a.middle, m.0.into(), m.1); }));
        if !matches!(a.middle.as_str(), "flat" | "pit") { slide(ui, "How high", &mut a.high, 200.0..=3000., ""); } switch(ui, "Walls around", &mut a.walls); if !a.walls { note(ui, "Karts can fall off the edge."); }
        head(ui, "In it"); for (n, v, most) in [("Cover in each quarter", &mut a.cover, 12.), ("Boost panels in each quarter", &mut a.boosts, 6.)] { let mut f = *v as f32; if slide(ui, n, &mut f, 0.0..=most, "n").changed() { *v = f.round().max(0.) as u32; } }
        switch(ui, "Item boxes", &mut a.item_boxes); switch(ui, "Coins for coin battles", &mut a.coins); if wide(ui, &format!("{}  Shuffle", ic::SHUFFLE)).clicked() { a.seed = a.seed.wrapping_add(1).max(1); } if *a != old { self.make_changed(ctx); }
    }
    /// The arena from above: cover, boxes, coins and starts.
    fn arena_view(&mut self, ui: &mut Ui, r: Rect) {
        let q = p(); ui.painter().rect_filled(r, 8., q.panel); let (Some(a), Some(Ok((c, _)))) = (&self.make.arena, &self.make.ready) else { return }; let k = r.width().min(r.height()) / (a.size * 2.5); let to = |x: f32, z: f32| r.center() + vec2(x, z) * k; let paint = ui.painter().with_clip_rect(r);
        if a.round { paint.circle_filled(r.center(), a.size * k, q.back); } else { paint.rect_filled(Rect::from_center_size(r.center(), vec2(a.size, a.size) * 2. * k), 4., q.back); } if a.middle == "pit" { paint.circle_filled(r.center(), a.size * 0.22 * k, q.panel); } else if a.middle != "flat" { paint.circle_filled(r.center(), a.size * 0.4 * k, q.dim.gamma_multiply(0.15)); }
        if let Some(t) = c.doc.files.get("course.kcl").and_then(|b| kcl::parse(b).ok()) { for t in t.iter().filter(|t| matches!(t.flag & 31, 6 | 12)) { let m = (Vec3::from(t.p[0]) + Vec3::from(t.p[1]) + Vec3::from(t.p[2])) / 3.; if m.x.abs().max(m.z.abs()) < a.size * 0.97 || t.flag & 31 == 6 { let l: Vec<Pos2> = t.p.iter().map(|p| to(p[0], p[2])).collect(); let c = if t.flag & 31 == 6 { q.accent } else { q.dim }; let wide = ((l[1] - l[0]).x * (l[2] - l[0]).y - (l[1] - l[0]).y * (l[2] - l[0]).x).abs(); let (a, b) = [(l[0], l[1]), (l[1], l[2]), (l[2], l[0])].into_iter().max_by(|x, y| x.0.distance(x.1).total_cmp(&y.0.distance(y.1))).unwrap(); if wide > a.distance(b) { paint.add(egui::Shape::convex_polygon(l, c, Stroke::NONE)); } else { paint.line_segment([a, b], Stroke::new(1.5, c)); } } } }
        for o in c.doc.kmp.rows(b"GOBJ") { let v = get_vec(o, 4); let box_ = get_u16(o, 0) == 101; paint.circle_filled(to(v[0], v[2]), if box_ { 5. } else { 2.5 }, if box_ { Color32::from_rgb(90, 180, 250) } else { Color32::from_rgb(240, 200, 70) }); }
        for (i, o) in c.doc.kmp.rows(b"KTPT").iter().enumerate() { let v = get_vec(o, 0); paint.text(to(v[0], v[2]), Align2::CENTER_CENTER, (i + 1).to_string(), bold(13.), q.text); }
    }
    fn draw_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        note(ui, "Click the road on the map to add a point, drag points to move them. Drag the dots in the strip below it for hills.");
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("preset").selected_text("Start from...").show_ui(ui, |ui| for (i, n) in PRESETS.iter().enumerate() { if ui.selectable_label(false, *n).clicked() { let old = self.make.plan.clone(); self.make.plan = Plan { stops: preset(i).stops, ..old }; (self.make.sel, self.make.framed) = (None, false); } });
            if ui.add_enabled_ui(!self.make.undo.is_empty(), |ui| tool(ui, ic::ARROW_COUNTER_CLOCKWISE, false, "Undo (Ctrl+Z)")).inner.clicked() { self.step_plan(ctx, true); }
            if ui.add_enabled_ui(!self.make.redo.is_empty(), |ui| tool(ui, ic::ARROW_CLOCKWISE, false, "Redo (Ctrl+Y)")).inner.clicked() { self.step_plan(ctx, false); }
        });
        let m = &mut self.make;
        head(ui, "The place");
        row(ui, "Look", |ui| _ = egui::ComboBox::from_id_salt("theme").width(180.).selected_text(THEMES.iter().find(|t| t.name == m.plan.theme).map_or("", |t| t.label)).show_ui(ui, |ui| for t in &THEMES { ui.selectable_value(&mut m.plan.theme, t.name.into(), t.label); }));
        slide(ui, "Road width", &mut m.plan.width, 900.0..=5000., "");
        percent(ui, "Hills", &mut m.plan.hills);
        percent(ui, "Trees and rocks", &mut m.plan.scenery);
        switch(ui, "Rails everywhere", &mut m.plan.rails);
        ui.horizontal_wrapped(|ui| { if ui.button(format!("{}  Shuffle the land", ic::SHUFFLE)).clicked() { m.plan.seed = m.plan.seed.wrapping_add(1).max(1); } if ui.button(format!("{}  Turn round", ic::ARROWS_LEFT_RIGHT)).on_hover_text("Race the other way").clicked() { let s = &mut m.plan.stops; s[1..].reverse(); let n = s.len(); let flags: Vec<_> = s.iter().map(|x| (x.gap, x.boost, x.road.clone(), x.rails)).collect(); for i in 0..n { let f = flags[(i + 1) % n].clone(); (s[i].gap, s[i].boost, s[i].road, s[i].rails) = f; s[i].bank = -s[i].bank; } } });
        let Some(i) = m.sel.filter(|i| *i < m.plan.stops.len()) else { return };
        let (n, base) = (m.plan.stops.len(), m.plan.width);
        head(ui, &if i == 0 { "Point 1: start and finish".to_owned() } else { format!("Point {} of {n}", i + 1) });
        let s = &mut m.plan.stops[i];
        slide(ui, "Height", &mut s.at[1], -4000.0..=9000., "");
        let mut w = if s.width > 0. { s.width } else { base }; if slide(ui, "Width here", &mut w, 600.0..=7000., "").changed() { s.width = w; }
        slide(ui, "Leans to the side", &mut s.bank, -45.0..=45., "°").on_hover_text("Above 0 the right side goes down");
        row(ui, "Road from here on", |ui| _ = egui::ComboBox::from_id_salt("road").width(150.).selected_text(if s.road.is_empty() { "The usual one".into() } else { word(&s.road) }).show_ui(ui, |ui| { ui.selectable_value(&mut s.road, String::new(), "The usual one"); for k in art::KINDS.iter().filter(|k| !matches!(**k, "lava" | "water" | "leaves" | "bark" | "windows" | "banner" | "checker" | "kerb" | "boost")) { ui.selectable_value(&mut s.road, (*k).into(), word(k)); } }));
        switch(ui, "Item boxes here", &mut s.items);
        switch(ui, "Boost panel here", &mut s.boost);
        switch(ui, "Rails from here on", &mut s.rails);
        if i > 0 { switch(ui, "Jump right behind this point", &mut s.gap); }
        ui.horizontal(|ui| {
            if ui.add_enabled(n > 3, egui::Button::new(format!("{}  Remove point", ic::TRASH))).clicked() { m.plan.stops.remove(i); m.sel = None; }
            else if i > 0 && ui.button(format!("{}  Start here", ic::FLAG_CHECKERED)).clicked() { m.plan.stops.rotate_left(i); m.sel = Some(0); }
        });
    }
    fn model_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        note(ui, "In Blender choose File, Export, glTF 2.0. Materials keep their pictures and colours. Names help: \"road\", \"grass\", \"wall\", \"boost\" pick the right surface by themselves.");
        if wide(ui, &format!("{}  Open a 3D model", ic::FOLDER_OPEN)).clicked() && let Some(p) = rfd::FileDialog::new().add_filter("3D models", &["glb", "gltf", "obj", "brres", "szs"]).pick_file() { self.bring_model(ctx, p); }
        if more(ui, "How to prepare a model") { self.guide("Making a track from a 3D model"); }
        if let Some(j) = &self.make.loading { ui.label(dim(&j.name)); }
        let Some((_, s)) = self.make.scene.clone() else { return };
        let m = &mut self.make;
        let before = (m.order.clone(), m.by_hand);
        let (lo, hi) = s.bounds(); let d = (hi - lo) * m.order.scale;
        head(ui, "Size");
        slide(ui, "Game units per unit", &mut m.order.scale, 1.0..=1000., "");
        note(ui, format!("The track is {:.0} by {:.0} units, or about {:.0} by {:.0} metres. Roads in the game are 2,000 to 3,000 units wide.", d.x, d.z, d.x / 100., d.z / 100.));
        head(ui, "What karts feel");
        for t in &s.mats {
            if !s.parts.iter().any(|p| s.mats[p.mat].name == t.name) { continue; }
            let v = m.order.surfaces.entry(t.name.clone()).or_insert(maker::AUTO);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(16., 16.), Sense::hover());
                let c = match *v { maker::AUTO => q_dim(), maker::NOTHING => Color32::TRANSPARENT, x => hex(kcl::SURFACES[(x & 31) as usize].2) };
                ui.painter().rect(r, 4., c, Stroke::new(1., q_dim()), egui::StrokeKind::Inside);
                let (r, l) = ui.allocate_exact_size(vec2(124., 24.), Sense::hover());
                ui.painter().with_clip_rect(r).text(r.left_center(), Align2::LEFT_CENTER, &t.name, body(14.), p().text);
                l.on_hover_text(&t.name);
                egui::ComboBox::from_id_salt(&t.name).width(130.).height(420.).selected_text(maker::surface_name(*v)).show_ui(ui, |ui| for x in [maker::AUTO, maker::NOTHING].into_iter().chain(0..32) { ui.selectable_value(v, x, maker::surface_name(x)).on_hover_text(match x { maker::AUTO => "Ground where one can stand, wall where it's steep", maker::NOTHING => "Only to look at", x => kcl::SURFACES[x as usize].1 }); });
            });
        }
        head(ui, "The way round");
        switch(ui, "Draw it myself", &mut m.by_hand);
        note(ui, if m.by_hand { "Click along the road on the map, starting at the start line. Drag points to move them, Delete removes one." } else { "The studio follows the road by itself, starting on the longest straight." });
        if m.by_hand && !m.order.lap.is_empty() && ui.button(format!("{}  Clear the line", ic::TRASH)).clicked() { m.order.lap.clear(); }
        switch(ui, "The other way round", &mut m.order.reverse);
        head(ui, "Finish");
        switch(ui, "Add item boxes", &mut m.order.item_boxes);
        switch(ui, "Work out light and shade", &mut m.order.light);
        let sky = |s: &Sky| match s { Sky::None => "None".to_owned(), Sky::Course(i) => crate::play::SLOTS[*i as usize].0.into(), s => THEMES.iter().find(|t| t.sky_of() == *s).map_or("Colours".into(), |t| format!("{} colours", t.label)) };
        row(ui, "Sky", |ui| _ = egui::ComboBox::from_id_salt("sky").width(180.).height(420.).selected_text(sky(&m.order.sky)).show_ui(ui, |ui| { for t in &THEMES { let k = t.sky_of(); let n = sky(&k); ui.selectable_value(&mut m.order.sky, k, n); } for i in 0..32 { ui.selectable_value(&mut m.order.sky, Sky::Course(i), format!("From {}", crate::play::SLOTS[i as usize].0)); } ui.selectable_value(&mut m.order.sky, Sky::None, "None"); }));
        row(ui, "Largest picture", |ui| _ = egui::ComboBox::from_id_salt("detail").width(100.).selected_text(m.order.detail.to_string()).show_ui(ui, |ui| for k in [128, 256, 512, 1024] { ui.selectable_value(&mut m.order.detail, k, k.to_string()); }));
        if (m.order.clone(), m.by_hand) != before { self.make_changed(ctx); }
    }
    /// The track from above, with the points that can be moved, and below it the heights along the way.
    fn map_view(&mut self, ui: &mut Ui, ctx: &egui::Context, r: Rect) {
        let q = p();
        let model = self.make.model;
        let m = &mut self.make;
        let hand = !model || m.by_hand;
        let (map, strip) = if model { (r, Rect::NOTHING) } else { r.split_top_bottom_at_y(r.bottom() - 110.) };
        let paint = ui.painter().with_clip_rect(map);
        paint.rect_filled(map, 8., q.panel);
        // everything on the map in game units; a model's own units are scaled on the way
        let k = if model { m.order.scale } else { 1. };
        if model && m.ground.is_empty() && let Some((_, s)) = &m.scene {
            let l: Vec<_> = maker::solid(s, &m.order).0.into_iter().filter(|t| matches!(t.1 & 31, 0..=8 | 11 | 19 | 21..=23)).map(|t| t.0.map(|v| pos2(v[0], v[2]))).collect(); m.ground = l;
        }
        let pts: Vec<Vec3> = if model { if m.by_hand { m.order.lap.iter().map(|p| Vec3::from(*p) * k).collect() } else { vec![] } } else { m.plan.stops.iter().map(|s| s.at.into()).collect() };
        if !m.framed {
            let all: Vec<Vec3> = if model { m.scene.iter().flat_map(|(_, s)| { let (a, b) = s.bounds(); [a * k, b * k] }).collect() } else { pts.clone() };
            if !all.is_empty() { let (lo, hi) = all.iter().fold((Vec3::MAX, Vec3::MIN), |a, p| (a.0.min(*p), a.1.max(*p))); m.mid = (lo + hi) / 2.; m.unit = ((hi - lo).x / (map.width() - 90.)).max((hi - lo).z / (map.height() - 90.)).max(4.); m.framed = true; }
        }
        let (mid, unit) = (m.mid, m.unit);
        let to = |p: Vec3| map.center() + vec2(p.x - mid.x, p.z - mid.z) / unit;
        let from = |s: Pos2| { let d = (s - map.center()) * unit; vec3(mid.x + d.x, 0., mid.z + d.y) };
        let resp = ui.interact(map, ui.scope_id().with("map"), Sense::click_and_drag());
        let step = 5000f32 * (unit / 40.).log2().ceil().exp2().max(0.25);
        let (a, b) = (from(map.min), from(map.max));
        let mut x = (a.x / step).ceil() * step; while x < b.x { let s = to(vec3(x, 0., 0.)).x; paint.vline(s, map.y_range(), Stroke::new(1., q.raised)); x += step; }
        let mut z = (a.z / step).ceil() * step; while z < b.z { let s = to(vec3(0., 0., z)).y; paint.hline(map.x_range(), s, Stroke::new(1., q.raised)); z += step; }
        if model { let mut me = egui::Mesh::default(); for t in &m.ground { let i = me.vertices.len() as u32; for v in t { me.colored_vertex(to(vec3(v.x * k, 0., v.y * k)), q.dim.gamma_multiply(0.55)); } me.add_triangle(i, i + 1, i + 2); } paint.add(me); }
        // ---- the line
        let n = pts.len();
        let line: Vec<(usize, Vec3)> = if n > 2 { maker::line(&pts, 24) } else { pts.iter().copied().enumerate().collect() };
        let shape = |l: Vec<Pos2>, w: f32, c: Color32| egui::Shape::Path(egui::epaint::PathShape { points: l, closed: n > 2, fill: Color32::TRANSPARENT, stroke: egui::epaint::PathStroke::new(w, c) });
        if n > 1 {
            if model { paint.add(shape(line.iter().map(|p| to(p.1)).collect(), 3., q.accent)); }
            else { let w = m.plan.width / unit; paint.add(shape(line.iter().map(|p| to(p.1)).collect(), w + 5., q.text.gamma_multiply(0.5))); paint.add(shape(line.iter().map(|p| to(p.1)).collect(), w, q.dim)); }
        }
        if model && !m.by_hand && let Some(Ok((c, rep))) = &m.ready && !rep.notes.is_empty() | true {
            let by = rep.moved; let l: Vec<Pos2> = c.lap.iter().map(|p| to(*p - by)).collect();
            if let (Some(a), Some(b)) = (l.first(), l.get(8)) { arrow(&paint, *a, *b, q.go); }
            paint.add(egui::Shape::line(l, Stroke::new(3., q.accent)));
        }
        if n > 2 { arrow(&paint, to(line[0].1), to(line[14.min(line.len() - 1)].1), q.go); }
        let near = resp.hover_pos().and_then(|h| (0..n).map(|i| (i, to(pts[i]).distance(h))).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|x| x.1 < 16.).map(|x| x.0));
        for (i, v) in pts.iter().enumerate() {
            let c = to(*v); let on = m.sel == Some(i);
            paint.circle(c, if on || near == Some(i) { 9. } else { 7. }, if on { q.accent } else if i == 0 { q.go } else { q.text }, Stroke::new(2., q.panel));
            if !model { let s = &m.plan.stops[i]; let mut x = 14.; for (on, icon) in [(s.items, ic::CUBE), (s.boost, ic::LIGHTNING), (s.gap, ic::ARROW_BEND_UP_RIGHT)] { if on { paint.text(c + vec2(x, -12.), Align2::LEFT_CENTER, icon, body(15.), q.accent); x += 17.; } } }
        }
        // ---- hands
        if resp.hovered() {
            let w = ctx.input(|i| i.smooth_scroll_delta.y);
            if w != 0. && let Some(h) = resp.hover_pos() { let p = from(h); m.unit = (m.unit * (1. - w * 0.0025)).clamp(1., 600.); let d = (h - map.center()) * m.unit; m.mid = vec3(p.x - d.x, m.mid.y, p.z - d.y); }
        }
        let main = ctx.input(|i| i.pointer.primary_down());
        if resp.drag_started() && main { let at = ctx.input(|i| i.pointer.press_origin()).unwrap_or_default(); m.drag = hand.then(|| (0..n).find(|i| to(pts[*i]).distance(at) < 16.)).flatten(); if m.drag.is_some() { m.sel = m.drag; } }
        let put = |m: &mut Create, i: usize, p: Vec3| if model { let y = m.order.lap[i][1]; m.order.lap[i] = [p.x / k, y, p.z / k]; } else { let s = &mut m.plan.stops[i]; (s.at[0], s.at[2]) = (p.x, p.z); };
        if resp.dragged() {
            match m.drag { Some(i) if main && i < n => { let d = resp.drag_delta() * unit; put(m, i, pts[i] + vec3(d.x, 0., d.y)); } _ => { let d = resp.drag_delta() * unit; m.mid -= vec3(d.x, 0., d.y); } }
        }
        let mut changed = false;
        if resp.drag_stopped() { changed = m.drag.take().is_some(); }
        if resp.clicked() && hand && let Some(h) = resp.interact_pointer_pos() {
            if let Some(i) = near { m.sel = Some(i); } else if model {
                // the height comes from the model's ground, highest first
                let p = from(h); let g = m.scene.as_ref().map(|(_, s)| maker::solid(s, &m.order).0).unwrap_or_default(); let y = mkw_formats::lap::Ground::new(g).heights(p.x / k, p.z / k).into_iter().map(|h| h.0).fold(f32::MIN, f32::max);
                if y > f32::MIN { m.order.lap.push([p.x / k, y, p.z / k]); m.sel = Some(m.order.lap.len() - 1); changed = true; }
            } else if let Some((i, v)) = line.iter().min_by(|a, b| to(a.1).distance(h).total_cmp(&to(b.1).distance(h))).filter(|l| to(l.1).distance(h) < (m.plan.width / unit / 2.).max(14.)) { let p = from(h); m.plan.stops.insert(i + 1, Stop { at: [p.x, v.y, p.z], ..Default::default() }); m.sel = Some(i + 1); }
            else { m.sel = None; }
        }
        if model && hand && ctx.input(|i| i.key_pressed(Key::Delete)) && let Some(i) = m.sel && i < m.order.lap.len() { m.order.lap.remove(i); m.sel = None; changed = true; }
        if near.is_some() && hand { ctx.set_cursor_icon(egui::CursorIcon::Grab); }
        paint.text(map.left_bottom() + vec2(12., -12.), Align2::LEFT_BOTTOM, format!("One square is {:.0} metres", step / 100.), body(12.5), q.dim);
        // ---- heights
        if !model {
            let r = strip.with_min_y(strip.top() + 6.); let paint = ui.painter().with_clip_rect(r); paint.rect_filled(r, 8., q.panel);
            let mut far = vec![0f32]; for w in line.windows(2) { far.push(far.last().unwrap() + (w[1].1 - w[0].1).with_y(0.).length()); }
            let total = far.last().unwrap().max(1.);
            let (lo, hi) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.y), a.1.max(p.y))); let (lo, hi) = (lo - 400., hi.max(lo + 2500.) + 400.);
            let at = |f: f32, y: f32| pos2(r.left() + 14. + f / total * (r.width() - 28.), r.bottom() - 12. - (y - lo) / (hi - lo) * (r.height() - 26.));
            paint.add(egui::Shape::line(line.iter().zip(&far).map(|(p, f)| at(*f, p.1.y)).collect(), Stroke::new(3., q.dim)));
            for i in 0..n {
                let f = line.iter().position(|l| l.0 == i).map_or(0., |k| far[k]); let c = at(f, pts[i].y);
                let re = ui.interact(Rect::from_center_size(c, vec2(18., 30.)), ui.scope_id().with(("high", i)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical);
                if re.dragged() { m.sel = Some(i); m.plan.stops[i].at[1] = (m.plan.stops[i].at[1] - re.drag_delta().y / (r.height() - 26.) * (hi - lo)).clamp(-20_000., 40_000.); }
                if re.clicked() { m.sel = Some(i); }
                paint.circle(c, if m.sel == Some(i) || re.hovered() { 7. } else { 5. }, if m.sel == Some(i) { q.accent } else if i == 0 { q.go } else { q.text }, Stroke::new(2., q.panel));
            }
            paint.text(r.left_top() + vec2(10., 6.), Align2::LEFT_TOP, "Height along the lap", body(12.5), q.dim);
        }
        if changed { self.make_changed(ctx); }
    }
}
fn percent(ui: &mut Ui, label: &str, v: &mut f32) { let mut x = *v * 100.; if slide(ui, label, &mut x, 0.0..=100., "%").changed() { *v = x / 100.; } }
fn word(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }
fn q_dim() -> Color32 { p().dim }
fn hex(c: u32) -> Color32 { Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8) }
fn arrow(p: &egui::Painter, a: Pos2, b: Pos2, c: Color32) { let d = (b - a).normalized(); if !d.x.is_finite() { return; } let e = a + d * 46.; p.line_segment([a, e], Stroke::new(4., c)); for s in [-1f32, 1.] { p.line_segment([e, e - d * 13. + vec2(-d.y, d.x) * 9. * s], Stroke::new(4., c)); } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_first_idea_can_be_built() { for i in 0..PRESETS.len() { maker::draw(&preset(i)).unwrap(); } }
}
