//! The Shape page of the editor: choosing pieces of the track and moving, stretching, copying, deleting and adding them.
use std::collections::BTreeSet;

use egui::{Pos2, Rect, Ui, vec2};
use glam::{Mat4, Vec3, vec3};
use mkw_formats::kcl;
use mkw_models::{art, brres::Brres, import, scene::Scene};

use crate::shape::{self, BLOCKS, Block, Chosen, Mesh, Move, With};
use crate::theme::{icon as ic, *};
use crate::view::{Over, Pane, fade, surface_color};
use crate::{App, Lens, maker};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum By { #[default] Piece, Material, Face, Corner, Ground, Solid }
pub struct Reshape { pub file: String, pub mesh: Option<Result<Mesh, String>>, pub on: Chosen, pub by: Move, pub with: With, pub pick: By, pub block: Block, pub surface: u16, /** Copied, for this track or another. */ pub held: Option<shape::Held>, pub more: crate::builder::Builder }
impl Default for Reshape { fn default() -> Self { Self { file: "course_model.brres".into(), mesh: None, on: Default::default(), by: Default::default(), with: Default::default(), pick: By::Piece, block: Default::default(), surface: 0, held: None, more: Default::default() } } }
/// A size that suits a scene: game models are in game units already, everything else is taken for metres.
pub fn suits(s: &Scene) -> f32 { let (a, b) = s.bounds(); if (b - a).max_element() > 3000. { 1. } else { 100. } }
/// Any game model as a .glb file for Blender and other programs.
pub fn to_glb(brres: &[u8]) -> Result<Vec<u8>, String> { let b = Brres::parse(brres)?; let mut s = Scene::from_brres(&b, None)?; s.resize(0.01); let l: Vec<_> = mkw_models::motion::list(&b).iter().filter_map(|n| mkw_models::motion::read(&b, n).ok()).collect(); import::write_moving(&s, &l, 0.01) }

impl App {
    /// Reads the model anew when it's needed or something else changed it.
    pub fn keep_shape(&mut self) {
        if self.lens != Lens::Shape || self.labour.is_some() { return; }
        let Some(c) = &self.course else { return };
        if self.shape.mesh.as_ref().is_some_and(|m| m.as_ref().is_ok_and(|m| m.fresh(c) && m.file == self.shape.file)) { return; }
        // the same trouble needn't be found every frame
        if let Some(Err(_)) = &self.shape.mesh { return; }
        if c.doc.files.get(&self.shape.file).is_none() && let Some(n) = ["course_model.brres", "course_d_model.brres"].iter().find(|n| c.doc.files.get(n).is_some()) { self.shape.file = (*n).into(); }
        self.shape.mesh = Some(shape::mesh(c, &self.shape.file)); (self.shape.on, self.shape.by) = Default::default();
    }
    pub fn forget_shape(&mut self) { self.shape.mesh = None; self.sketch.forget(); (self.shape.on, self.shape.by) = Default::default(); }
    pub fn shape_box(&self) -> Option<(Vec3, Vec3)> { let m = self.shape.mesh.as_ref()?.as_ref().ok()?; if self.shape.on.is_empty() { return None; } shape::bounds(m, self.course.as_ref()?, &self.shape.on) }
    pub fn choose(&mut self, faces: BTreeSet<u32>, more: bool) {
        let (Some(Ok(m)), Some(c)) = (&self.shape.mesh, &self.course) else { return };
        let on = &mut self.shape.on;
        if !more { *on = Chosen::default(); }
        if more && !faces.is_empty() && faces.is_subset(&on.faces) { for f in &faces { on.faces.remove(f); } on.ground = shape::under(m, c, &on.faces); return; }
        let g = shape::under(m, c, &faces); on.faces.extend(faces); on.ground.extend(g);
    }
    fn shape_hit(&self, v: &Pane, r: Rect, at: Pos2) -> Option<(bool, u32)> {
        let (o, d) = v.ray(r, at); let roof = if v.cut { v.cut_at } else { 1e9 };
        let c = self.course.as_ref()?;
        if matches!(self.shape.pick, By::Ground | By::Solid) { return c.tris.iter().enumerate().filter_map(|(i, t)| Some((crate::view::hit(o, d, *t)?, i as u32))).filter(|(t, _)| (o + d * *t).y < roof).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| (true, x.1)); }
        self.shape.mesh.as_ref()?.as_ref().ok()?.hit(o, d, roof).map(|x| (false, x.1))
    }
    pub fn shape_click(&mut self, v: &Pane, r: Rect, at: Pos2, more: bool) {
        let Some((ground, i)) = self.shape_hit(v, r, at) else { if !more { self.shape.on = Default::default(); } return };
        if ground { let l = if self.shape.pick == By::Solid { [i].into() } else { shape::ground_piece(self.course.as_ref().unwrap(), i) }; let on = &mut self.shape.on; if !more { *on = Default::default(); } if more && l.is_subset(&on.ground) { for x in &l { on.ground.remove(x); } } else { on.ground.extend(l); } return; }
        let Some(Ok(m)) = &self.shape.mesh else { return }; let f = m.faces[i as usize];
        if self.shape.pick == By::Corner { let near = f.p.into_iter().filter_map(|p| Some((v.project(r, p)?.distance(at), p))).min_by(|a, b| a.0.total_cmp(&b.0)); let Some((_, p)) = near else { return }; let on = &mut self.shape.on; if !more { *on = Default::default(); } match on.corners.iter().position(|q| q.distance(p) < 1.) { Some(i) if more => { on.corners.remove(i); } None => on.corners.push(p), _ => {} } return; }
        let l: BTreeSet<u32> = match self.shape.pick { By::Material => match m.mat[f.obj as usize] { Some(x) => m.of_mat(x).collect(), None => m.piece(f.piece).collect() }, By::Face => [i].into(), _ => m.piece(f.piece).collect() };
        self.choose(l, more);
    }
    /// True if the pointer is on something that's chosen already, so a drag moves it.
    pub fn shape_grab(&self, v: &Pane, r: Rect, at: Pos2) -> bool { if self.shape.on.corners.iter().any(|p| v.project(r, *p).is_some_and(|q| q.distance(at) < 12.)) { return true; } match self.shape_hit(v, r, at) { Some((true, i)) => self.shape.on.ground.contains(&i), Some((false, i)) => self.shape.on.faces.contains(&i), None => false } }
    /// Chooses every piece that lies in the box as a whole.
    pub fn shape_in(&mut self, v: &Pane, r: Rect, b: Rect, more: bool) {
        let Some(Ok(m)) = &self.shape.mesh else { return };
        let inside = |p: &[Vec3; 3]| p.iter().all(|p| v.project(r, *p).is_some_and(|s| b.contains(s)));
        if matches!(self.shape.pick, By::Ground | By::Solid) { let l: Vec<u32> = self.course.as_ref().unwrap().tris.iter().enumerate().filter(|t| inside(t.1)).map(|t| t.0 as u32).collect(); if !more { self.shape.on = Default::default(); } self.shape.on.ground.extend(l); return; }
        if self.shape.pick == By::Corner { let mut l: Vec<Vec3> = m.faces.iter().flat_map(|f| f.p).filter(|p| v.project(r, *p).is_some_and(|s| b.contains(s))).collect(); l.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.z.total_cmp(&b.z)).then(a.y.total_cmp(&b.y))); l.dedup(); if !more { self.shape.on = Default::default(); } self.shape.on.corners.extend(l); return; }
        let mut l = BTreeSet::new();
        if self.shape.pick == By::Face { l.extend(m.faces.iter().enumerate().filter(|f| inside(&f.1.p)).map(|f| f.0 as u32)); }
        else { let mut out = vec![false; m.pieces as usize]; for f in &m.faces { if !out[f.piece as usize] && !inside(&f.p) { out[f.piece as usize] = true; } } l.extend(m.faces.iter().enumerate().filter(|f| !out[f.1.piece as usize]).map(|f| f.0 as u32)); }
        self.choose(l, more);
    }
    pub fn shape_done(&mut self, ctx: &egui::Context, r: Result<(Mesh, Chosen), String>) {
        self.shape.by = Move::default();
        match r { Ok((m, on)) => { self.shape.mesh = Some(Ok(m)); self.shape.on = on; } Err(e) => { self.forget_shape(); self.say(ctx, e); } }
        self.upload();
    }
    pub fn take_mesh(&mut self) -> Option<Mesh> { match self.shape.mesh.take() { Some(Ok(m)) => Some(m), x => { self.shape.mesh = x; None } } }
    /// Carries out the move that is shown.
    pub fn shape_commit(&mut self, ctx: &egui::Context) {
        if self.shape.by == Move::default() || self.shape.on.is_empty() { return; }
        let Some(m) = self.take_mesh() else { return };
        let (on, by, w) = (self.shape.on.clone(), self.shape.by, self.shape.with);
        self.labour(ctx, "Reshaping", move |c| Ok((Some(shape::change(c, m, &on, &by, &w, "reshape the track")?), String::new())));
    }
    pub fn shape_delete(&mut self, ctx: &egui::Context) {
        if self.shape.on.is_empty() { return; }
        let Some(m) = self.take_mesh() else { return };
        let (on, w) = (self.shape.on.clone(), self.shape.with);
        self.labour(ctx, "Deleting", move |c| Ok((Some((shape::delete(c, m, &on, &w)?, Chosen::default())), "Deleted. Ctrl+Z brings it back".into())));
    }
    pub fn shape_copy(&mut self, ctx: &egui::Context) {
        let Some((a, b)) = self.shape_box() else { return }; let Some(m) = self.take_mesh() else { return };
        let (on, w) = (self.shape.on.clone(), self.shape.with); let by = Move { by: vec3((b.x - a.x) + 200., 0., 0.), ..Default::default() };
        self.labour(ctx, "Copying", move |c| Ok((Some(shape::copy(c, m, &on, &by, &w)?), String::new())));
    }
    pub fn shape_lift(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.course else { return }; if self.shape.on.is_empty() { return; }
        // the system only tells us about Ctrl+V when there is some text to paste
        match shape::lift(c, &self.shape.file, &self.shape.on) { Ok(h) => { self.shape.held = Some(h); ctx.copy_text("A piece of a track, copied in Mario Kart Wii Studio".into()); self.say(ctx, "Copied. Ctrl+V puts it into this track or any other you open"); } Err(e) => self.say(ctx, e) }
    }
    pub fn shape_put(&mut self, ctx: &egui::Context) {
        let Some(h) = self.shape.held.clone() else { return self.say(ctx, "Choose a piece and press Ctrl+C first") }; let at = self.shape_spot(); let Some(m) = self.take_mesh() else { return self.say(ctx, "This track's model can't be changed") };
        self.labour(ctx, "Putting it in", move |c| Ok((Some(shape::put(c, m, &h, Mat4::from_translation(at))?), String::new())));
    }
    /// Where new things go: the ground in the middle of the 3D view.
    pub fn shape_spot(&mut self) -> Vec3 {
        let k = self.eye_pane(); let v = &self.panes[k]; let (o, d) = (v.pos, v.forward());
        let c = self.course.as_ref().unwrap();
        c.tris.iter().filter_map(|t| crate::view::hit(o, d, *t)).min_by(f32::total_cmp).map_or(o + d * 3000., |t| o + d * t.min(12_000.))
    }
    pub fn shape_add(&mut self, ctx: &egui::Context, s: Scene, o: &maker::Order, what: &str) {
        let at = self.shape_spot(); let Some(m) = self.take_mesh() else { return self.say(ctx, "This track's model can't be changed") };
        let (o, what) = (o.clone(), what.to_owned()); self.labour(ctx, "Putting it in", move |c| Ok((Some(shape::add(c, m, s, Mat4::from_translation(at), &o, &what)?), String::new())));
    }
    pub fn shape_over(&self, o: &mut Over) {
        let (Some(Ok(m)), Some(c), Some((a, b))) = (&self.shape.mesh, &self.course, self.shape_box()) else { return };
        let go = self.shape.by.about((a + b) / 2.); let acc = p().accent; let few = self.shape.on.faces.len() < 4000;
        let lift = |t: [Vec3; 3]| { let t = t.map(|p| go.transform_point3(p)); let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or(Vec3::Y); t.map(|p| p + Vec3::Y * 4. - n * 3.) };
        for i in &self.shape.on.faces { if let Some(f) = m.faces.get(*i as usize) { let t = lift(f.p); o.tri(t, fade(acc, 0.34)); if few { for (x, y) in [(0, 1), (1, 2), (2, 0)] { o.line(t[x], t[y], 1., fade(acc, 0.8)); } } } }
        if self.shape.on.faces.is_empty() { for i in &self.shape.on.ground { if let Some(t) = c.tris.get(*i as usize) { let t = lift(*t); o.tri(t, fade(surface_color(c.flags[*i as usize]), 0.6)); for (x, y) in [(0, 1), (1, 2), (2, 0)] { o.line(t[x], t[y], 1., acc); } } } }
        for q in &self.shape.on.corners { let t = go.transform_point3(*q); let s = 14.; for d in [Vec3::X, Vec3::Y, Vec3::Z] { o.line(t - d * s, t + d * s, 3., acc); } }
        if self.shape.with.soft > 0. { let mid = (a + b) / 2. + self.shape.by.by; let r = ((b - a) / 2.).with_y(0.).max_element() + self.shape.with.soft; let ring: Vec<Vec3> = (0..=48).map(|i| { let (s, c) = (i as f32 / 48. * std::f32::consts::TAU).sin_cos(); mid + vec3(c, 0., s) * r }).collect(); o.path(&ring, 2., fade(acc, 0.7)); }
    }
    pub fn shape_left(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        title(ui, "Shape");
        note(ui, "The track itself. Click a piece, then drag it, or change it at the right. The ground karts drive on goes along.");
        if let Some(Err(e)) = &self.shape.mesh { ui.colored_label(p().bad, e); if ui.button("Try again").clicked() { self.forget_shape(); } return; }
        let names: Vec<String> = { let c = self.course.as_ref().unwrap(); ["course_model.brres", "course_d_model.brres", "vrcorn_model.brres"].iter().filter(|n| c.doc.files.get(n).is_some()).map(|n| n.to_string()).collect() };
        ui.add_space(4.);
        self.craft_hands(ui); ui.add_space(6.);
        ui.label(dim("A click picks"));
        ui.horizontal_wrapped(|ui| for (k, n, t) in [(By::Piece, "Piece", "Everything that hangs together"), (By::Material, "Material", "Everything with the same picture"), (By::Face, "Face", "One triangle. Good for pulling hills with a soft edge"), (By::Corner, "Corner", "Single points of the shape. Whatever meets there goes along. Drag a box for many"), (By::Ground, "Ground only", "Solid ground of one kind that hangs together, invisible walls and floors too"), (By::Solid, "Solid face", "One solid triangle. Shift+click takes more, or drag a box")] { if ui.selectable_label(self.shape.pick == k, n).on_hover_text(t).clicked() { self.shape.pick = k; } });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            head(ui, "Add something");
            let b = &mut self.shape.block;
            ui.horizontal_wrapped(|ui| for (n, t) in BLOCKS { if ui.selectable_label(b.kind == n, n).on_hover_text(t).clicked() { b.kind = n.into(); } });
            row(ui, "Picture", |ui| _ = egui::ComboBox::from_id_salt("block look").width(140.).height(400.).selected_text(&b.look).show_ui(ui, |ui| for k in art::KINDS { ui.selectable_value(&mut b.look, k.into(), k); }));
            row(ui, "Karts feel", |ui| _ = egui::ComboBox::from_id_salt("block feel").width(140.).height(400.).selected_text(maker::surface_name(b.surface)).show_ui(ui, |ui| for x in std::iter::once(maker::NOTHING).chain(0..32) { ui.selectable_value(&mut b.surface, x, maker::surface_name(x)); }));
            for (n, k) in [("Width", 0), ("Height", 1), ("Length", 2)] { slide(ui, n, &mut b.size[k], 100.0..=20_000., ""); }
            let b = b.clone();
            if wide(ui, &format!("{}  Add it", ic::PLUS)).on_hover_text("Appears in the middle of the 3D view").clicked() { match shape::block(&b) { Ok((s, o)) => self.shape_add(&ctx, s, &o, &b.kind.to_lowercase()), Err(e) => self.say(&ctx, e) } }
            if wide(ui, &format!("{}  Put a 3D model in", ic::CUBE)).on_hover_text(".glb, .gltf, .obj or a game model").clicked() && let Some(f) = rfd::FileDialog::new().add_filter("3D models", &["glb", "gltf", "obj", "brres", "szs"]).pick_file() {
                match maker::open_model(&f) { Ok(mut s) => { let k = suits(&s); let (lo, hi) = s.bounds(); s.transform(Mat4::from_scale(Vec3::splat(k)) * Mat4::from_translation(-((lo + hi) / 2.).with_y(lo.y))); self.shape_add(&ctx, s, &Default::default(), "a 3D model"); } Err(e) => self.say(&ctx, e) }
            }
            self.builder_left(ui, &ctx);
            if self.shape.held.is_some() && wide(ui, &format!("{}  Put in the copied piece", ic::CLIPBOARD)).on_hover_text("Ctrl+V. It keeps its pictures and the ground karts drive on").clicked() { self.shape_put(&ctx); }
            if names.len() > 1 { head(ui, "Model"); for n in &names { if ui.selectable_label(self.shape.file == *n, match n.as_str() { "vrcorn_model.brres" => "Sky", "course_model.brres" => "Track", _ => "Shadows" }).clicked() && self.shape.file != *n { self.shape.file = n.clone(); self.forget_shape(); } } }
            head(ui, "By material");
            let Some(Ok(m)) = &self.shape.mesh else { return };
            let mut n = vec![0; m.mdl.mats.len()]; for f in &m.faces { if let Some(x) = m.mat[f.obj as usize] { n[x] += 1; } }
            let mut go = None;
            for (i, x) in m.mdl.mats.iter().enumerate().filter(|x| n[x.0] > 0) { if item(ui, ic::PALETTE, p().accent, &x.block.name, &n[i].to_string(), false).clicked() { go = Some(m.of_mat(i).collect()); } }
            if let Some(l) = go { let more = ui.input(|i| i.modifiers.shift); self.choose(l, more); }
        });
    }
    pub fn shape_right(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if self.craft.hand != crate::sculpt::Hand::Pick { return self.craft_facts(ui); }
        let Some((a, b)) = self.shape_box() else {
            title(ui, "Nothing chosen"); note(ui, "Click a piece of the track in any view. Shift+click takes more, dragging over empty space takes everything inside the box.");
            if more(ui, "How shapes work") { self.guide("Changing the shape of a track"); return; }
            ui.add_space(8.);
            if wide(ui, &format!("{}  Redraw the small map", ic::MAP_TRIFOLD)).on_hover_text("Makes the map at the side of the race screen fit the track again").clicked() { let r = shape::redraw_map(self.course.as_mut().unwrap()); self.shape.mesh = None; self.upload(); self.say(&ctx, r.map_or_else(|e| e, |()| "The small map fits the track again".into())); }
            if wide(ui, &format!("{}  Save the track as a 3D model", ic::EXPORT)).on_hover_text("A .glb file for Blender. Bring it back under New track").clicked() { let f = self.shape.file.clone(); self.save_glb(&ctx, &f); }
            self.whole_track(ui, &ctx);
            self.ground_files(ui);
            return;
        };
        let (Some(Ok(m)), Some(c)) = (&self.shape.mesh, &self.course) else { return };
        let on = &self.shape.on;
        title(ui, &if !on.corners.is_empty() { format!("{} corner{}", on.corners.len(), if on.corners.len() == 1 { "" } else { "s" }) } else if on.faces.len() == 1 { "One face".to_owned() } else if on.faces.is_empty() { "Solid ground".into() } else { m.faces[*on.faces.first().unwrap() as usize].obj.to_string().parse::<usize>().ok().map_or(String::new(), |o| m.mdl.objs[o].name.clone()) });
        let kinds: BTreeSet<u16> = on.ground.iter().map(|i| c.flags[*i as usize] & 31).collect();
        note(ui, format!("{} faces to look at, {} solid{}.", on.faces.len(), on.ground.len(), if kinds.is_empty() { String::new() } else { format!(": {}", kinds.iter().map(|k| kcl::SURFACES[*k as usize].0).collect::<Vec<_>>().join(", ")) }));
        let mats: Vec<String> = m.mdl.mats.iter().map(|x| x.block.name.clone()).collect(); let now = on.faces.first().and_then(|i| m.mat[m.faces[*i as usize].obj as usize]);
        ui.horizontal(|ui| {
            if ui.button(format!("{}  Go to", ic::CROSSHAIR)).clicked() { let d = (b - a).length().max(2000.) * 1.2; self.focus((a + b) / 2., d); }
            if ui.button(ic::COPY).on_hover_text("Duplicate (Ctrl+D)").clicked() { self.shape_copy(&ctx); }
            if ui.button(ic::CLIPBOARD).on_hover_text("Copy, to put it into another track (Ctrl+C, then Ctrl+V there)").clicked() { self.shape_lift(&ctx); }
            if ui.button(ic::TRASH).on_hover_text("Delete (Del)").clicked() { self.shape_delete(&ctx); }
        });
        if self.shape.on.is_empty() { return; }
        head(ui, "Move, turn and stretch");
        let s = &mut self.shape.by; let mut hold = false;
        for (n, v, speed, suffix) in [("Move", &mut s.by, 10., ""), ("Turn", &mut s.turn, 0.5, "°"), ("Size", &mut s.size, 0.01, "x")] {
            row(ui, n, |ui| { ui.spacing_mut().item_spacing.x = 4.; for (k, l) in [(2, "Z "), (1, "Y "), (0, "X ")] { let r = ui.add_sized(vec2(68., 26.), egui::DragValue::new(&mut v[k]).speed(speed).prefix(l).suffix(suffix).max_decimals(2)); hold |= r.dragged() || r.has_focus(); } });
        }
        ui.horizontal(|ui| { for (n, t, m) in [("Turn 90°", "A quarter turn", Move { turn: Vec3::Y * 90., ..Default::default() }), ("Mirror", "Swaps left and right", Move { size: vec3(-1., 1., 1.), ..Default::default() }), ("Double", "Twice as big", Move { size: Vec3::splat(2.), ..Default::default() })] { if ui.button(n).on_hover_text(t).clicked() { self.shape.by = m; } } });
        slide(ui, "Soft edge", &mut self.shape.with.soft, 0.0..=20_000., "").on_hover_text("Pulls everything nearby along, less the further away it is. Good for hills and bends");
        switch(ui, "Ground karts drive on", &mut self.shape.with.ground);
        switch(ui, "What you see", &mut self.shape.with.model);
        switch(ui, "Objects and race points on it", &mut self.shape.with.race);
        // numbers count once the hand lets go
        if !hold && self.drag.is_none() && !ctx.input(|i| i.pointer.any_down()) { self.shape_commit(&ctx); }
        if self.shape.on.is_empty() { return; }
        self.builder_right(ui, &ctx); if self.shape.on.is_empty() { return; }
        if self.shape.on.faces.is_empty() && self.shape.on.ground.is_empty() { return; }
        head(ui, "What karts feel");
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("solid").width(150.).height(420.).selected_text(kcl::SURFACES[self.shape.surface as usize].0).show_ui(ui, |ui| for (i, k) in kcl::SURFACES.iter().enumerate() { ui.selectable_value(&mut self.shape.surface, i as u16, k.0).on_hover_text(k.1); });
            if ui.button("Make it this").clicked() { let f = self.shape.surface; self.shape_solid(&ctx, Some(f)); }
        });
        if !self.shape.on.ground.is_empty() {
            if wide(ui, "Karts pass through it").clicked() { self.shape_solid(&ctx, None); }
            let mut turn = None; ui.horizontal(|ui| { if ui.button("Turn the solid side").on_hover_text("Walls and floors stop karts from one side only. This takes the other").clicked() { turn = Some(false); } if ui.button("Both sides").on_hover_text("Solid from the front and the back").clicked() { turn = Some(true); } });
            if let Some(both) = turn { let on = self.shape.on.ground.clone(); match crate::sculpt::turn_over(self.course.as_mut().unwrap(), &on, both) { Ok(g) => { self.shape.on.ground = g; self.upload(); } Err(e) => self.say(&ctx, e) } }
        }
        if !self.shape.on.faces.is_empty() {
            head(ui, "Material");
            let mut to = None;
            egui::ComboBox::from_id_salt("dress").width(220.).height(420.).selected_text(now.and_then(|i| mats.get(i)).cloned().unwrap_or_default()).show_ui(ui, |ui| for (i, n) in mats.iter().enumerate() { if ui.selectable_label(now == Some(i), n).clicked() { to = Some(i); } });
            if let Some(i) = to && let Some(m) = self.take_mesh() { let on = self.shape.on.clone(); self.labour(&ctx, "Dressing it", move |c| Ok((Some(shape::dress(c, m, &on, i)?), String::new()))); return; }
        }
    }
    fn shape_solid(&mut self, ctx: &egui::Context, f: Option<u16>) {
        let (Some(Ok(m)), Some(c)) = (&self.shape.mesh, &mut self.course) else { return };
        match shape::make_solid(c, m, &self.shape.on, f) { Ok(g) => self.shape.on.ground = g, Err(e) => self.say(ctx, e) }
    }
    pub fn save_glb(&mut self, ctx: &egui::Context, file: &str) {
        let Some(b) = self.course.as_ref().and_then(|c| c.doc.files.get(file)) else { return };
        let r = to_glb(b); let name = format!("{}.glb", self.course.as_ref().unwrap().name);
        self.write_glb(ctx, r, &name);
    }
    pub fn write_glb(&mut self, ctx: &egui::Context, r: Result<Vec<u8>, String>, name: &str) {
        match r { Ok(b) => if let Some(p) = rfd::FileDialog::new().add_filter("3D model", &["glb"]).set_file_name(name).save_file() { let r = std::fs::write(&p, b); self.say(ctx, r.map_or_else(|e| e.to_string(), |()| "Saved. Blender opens it with File, Import, glTF 2.0".into())); }, Err(e) => self.say(ctx, e) }
    }
}
