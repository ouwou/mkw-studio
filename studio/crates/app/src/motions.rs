//! Movements and skeletons of characters, vehicles, objects and track models: played, drawn by keyframes, exchanged with Blender.
use std::sync::Arc;

use egui::{Align2, Color32, Rect, RichText, Sense, Ui, pos2, vec2};
use glam::{Mat4, Vec3};
use mkw_formats::archive::{Archive, yaz0_pack};
use mkw_models::{anim::{Curve, Motion}, brres::{Bone, Brres, Model, pose}, import, mdl::{MODELS, Mdl}, motion::{self, Bring}};

use crate::{App, view::fade};
use crate::theme::{icon as ic, *};

type Res<T> = Result<T, String>;
pub const PARTS: [&str; 3] = ["Size", "Turn", "Place"];
pub const AXES: [&str; 3] = ["X", "Y", "Z"];
pub fn bones(b: &Brres, model: Option<&str>) -> Res<Vec<Bone>> { Ok(Model::load(b, model, &|_| None)?.bones) }
/// The model whose bones the movements belong to: the one with the most of them.
pub fn main_model(b: &Brres) -> Res<String> { let l: Vec<String> = b.list(MODELS).map(|f| f.name.clone()).collect(); l.iter().filter_map(|n| Some((bones(b, Some(n)).ok()?.len(), n))).max_by(|a, b| a.0.cmp(&b.0).then(b.1.len().cmp(&a.1.len()))).map(|x| x.1.clone()).ok_or("There's no 3D model in this file.".into()) }
/// Takes all animations of a 3D file in. Those with a name the file has already take its place.
pub fn take_in(b: &mut Brres, model: &str, file: &std::path::Path, how: &Bring, only: Option<&str>, name: Option<&str>) -> Res<(Vec<String>, motion::Brought)> {
    let own = bones(b, Some(model))?; let raw = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?; let mut names = vec![];
    if raw.starts_with(b"bres") || raw.starts_with(b"Yaz0") || raw.starts_with(&[0x55, 0xAA, 0x38, 0x2D]) {
        // another file of the game: its bones may sit elsewhere
        let mut l = vec![]; if raw.starts_with(b"bres") { l.push(raw); } else { l.extend(Archive::parse(&raw)?.entries.into_iter().filter_map(|e| e.data.map(|d| d.to_vec())).filter(|d| d.starts_with(b"bres"))); } let mut moves = vec![];
        for d in l { let x = Brres::parse(&d)?; let Ok(from) = main_model(&x).and_then(|n| bones(&x, Some(&n))) else { continue }; for n in motion::list(&x) { if only.is_some_and(|o| o != n) { continue; } let m = motion::read(&x, &n)?.onto(&from, &own); if !m.tracks.is_empty() { moves.push(m); } } }
        if moves.is_empty() { return Err("No movement in this file fits these bones.".into()); } for m in &mut moves { if let Some(n) = name { m.name = n.into(); } let old = motion::list(b).contains(&m.name).then(|| m.name.clone()); motion::put(b, old.as_deref(), Some(m))?; names.push(m.name.clone()); } return Ok((names, motion::Brought { bones: own.len(), size: 1., turns: false, unknown: vec![], moves }));
    }
    let t = import::takes(&raw, file.parent().unwrap_or(std::path::Path::new(".")))?; let mut got = motion::bring(&t, &own, how)?; if let Some(o) = only { got.moves.retain(|m| m.name == o); if got.moves.is_empty() { return Err(format!("There's no animation \"{o}\" in this file. There are: {}.", t.clips.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", "))); } } if let (Some(n), 1) = (name, got.moves.len()) { got.moves[0].name = n.into(); }
    let had = motion::list(b); for m in &mut got.moves { let old = had.contains(&m.name).then(|| motion::read(b, &m.name).ok()).flatten(); if let Some(o) = &old { /* other programs count 24 pictures a second and lose one or two; the game steers by this number */ if m.frames.abs_diff(o.frames) <= 3 { m.stretch(o.frames); } (m.repeats, m.rule) = (o.repeats, o.rule); for t in &mut m.tracks { if let Some(x) = o.tracks.iter().find(|x| x.bone == t.bone) { t.rule = x.rule; } } } motion::put(b, old.map(|o| o.name).as_deref(), Some(m))?; names.push(m.name.clone()); } Ok((names, got))
}
/// New values for a bone at rest: size, turn, place.
pub fn sit(b: &mut Brres, model: &str, bone: &str, v: [Vec3; 3], stay: bool) -> Res<()> { let mut m = Mdl::read(b, Some(model))?; let i = m.bones.iter().position(|x| x.block.name == bone).ok_or_else(|| format!("There's no bone {bone}. There are: {}.", m.bones.iter().map(|b| b.block.name.as_str()).collect::<Vec<_>>().join(", ")))?; motion::set_rest(&mut m, i, v, stay)?; let made = m.write(); b.put(MODELS, model, Some(&made)) }

#[derive(Default)]
pub struct Motions { /** Which file of which archive, and its bytes. */ of: Option<(String, String, usize)>, model: String, /** The model without a movement. */ still: Option<Arc<Model>>, names: Vec<String>, pub now: Option<Motion>, was: Option<Motion>, pub play: bool, pub frame: f32, bone: Option<usize>, pub on: bool, show: bool, rest: bool, stay: bool, value: Option<[Vec3; 3]>, name: String, error: Option<String> }
enum Do { Pick(Option<String>), Put(Option<String>, Option<Motion>), In, Out, Sit([Vec3; 3]) }
impl App {
    /// Reads the movements of the file whose model is seen.
    pub fn motions_ready(&mut self) {
        let Some((at, path, d)) = self.files.seen() else { self.motions.of = None; return }; let mark = (at, path, d.as_ptr() as usize); if self.motions.of.as_ref().is_some_and(|o| (o.0.as_str(), o.1.as_str(), o.2) == mark) { return; } let (key, d) = ((mark.0.to_owned(), mark.1.to_owned(), mark.2), d.to_vec());
        let m = &mut self.motions; let same = m.of.as_ref().is_some_and(|o| (&o.0, &o.1) == (&key.0, &key.1)); let keep = m.now.as_ref().map(|x| x.name.clone()).filter(|_| same); if !same { (m.frame, m.bone, m.value, m.rest) = (0., None, None, false); m.stay = true; m.show = false; } m.of = Some(key); m.error = None; m.still = None; m.value = None;
        match Brres::parse(&d).and_then(|b| { let n = main_model(&b)?; Ok((Model::load(&b, Some(&n), &|_| None)?, n, motion::list(&b), keep.and_then(|k| motion::read(&b, &k).ok()))) }) { Ok((x, n, l, now)) => { (m.model, m.names) = (n, l); m.still = Some(Arc::new(x)); m.was = now.clone(); m.now = now; } Err(e) => m.error = Some(e) }
        self.motions_show();
    }
    /// Puts the chosen movement on what is seen.
    fn motions_show(&mut self) { let m = &self.motions; if m.of.is_none() || !m.on { return; } let now = m.now.clone(); self.files.wear(&m.model, |x| { let mut x = x.clone(); x.anims.motion = now.clone(); x }); }
    /// The moment to draw, if a movement is looked at instead of all going on by itself.
    pub fn motions_time(&mut self, ctx: &egui::Context) -> Option<f32> { let m = &mut self.motions; if !m.on { return None; } let n = m.now.as_ref()?.frames.max(1) as f32; if m.play { m.frame += ctx.input(|i| i.stable_dt).min(0.1) * 60.; if m.frame >= n { m.frame = if m.now.as_ref().unwrap().repeats { m.frame % n } else { 0. }; } ctx.request_repaint(); } Some((m.frame.min(n - 0.01) / 60.).max(0.)) }
    fn motions_do(&mut self, ctx: &egui::Context, d: Do) {
        let Some((path, raw)) = self.files.seen().map(|x| (x.1.to_owned(), x.2.to_vec())) else { return }; let mut say = None; let go = |app: &mut Self, say: &mut Option<String>| -> Res<Option<Vec<u8>>> { let mut b = Brres::parse(&raw)?; let model = app.motions.model.clone(); Ok(match d {
            Do::Pick(n) => { let x = n.map(|n| motion::read(&b, &n)).transpose()?; let m = &mut app.motions; m.on = true; m.play = x.is_some(); m.frame = 0.; m.name = x.as_ref().map_or(String::new(), |x| x.name.clone()); m.was = x.clone(); m.now = x; app.motions_show(); None }
            Do::Put(old, new) => { motion::put(&mut b, old.as_deref(), new.as_ref())?; app.motions.now = new; Some(b.bytes) }
            Do::In => { let Some(p) = rfd::FileDialog::new().add_filter("Movements", &["glb", "gltf", "brres", "szs"]).pick_file() else { return Ok(None) }; let (n, g) = take_in(&mut b, &model, &p, &Bring::default(), None, None)?; *say = Some(format!("{} taken in: {}{}{}", if n.len() == 1 { "One movement".into() } else { format!("{} movements", n.len()) }, n.join(", "), if g.turns { ". The body has other proportions, so only turns were kept" } else { "" }, if g.unknown.is_empty() { String::new() } else { format!(". Not a bone here: {}", g.unknown.iter().take(5).cloned().collect::<Vec<_>>().join(", ")) })); app.motions.now = motion::read(&b, &n[0]).ok(); app.motions.on = true; Some(b.bytes) }
            Do::Out => { if let Some(p) = rfd::FileDialog::new().add_filter("glTF", &["glb"]).set_file_name(path.rsplit('/').next().unwrap_or(&path).replace(".brres", ".glb")).save_file() { crate::vfs::write_safely(&p, &crate::reshape::to_glb(&raw)?)?; *say = Some(format!("Saved {} with all its movements", p.display())); } None }
            Do::Sit(v) => { let i = app.motions.bone.ok_or("No bone is chosen.")?; let n = app.motions.still.as_ref().ok_or("The model can't be read.")?.bones[i].name.clone(); sit(&mut b, &model, &n, v, app.motions.stay)?; Some(b.bytes) }
        }) };
        match go(self, &mut say) { Ok(Some(b)) => { self.change_part(ctx, &path, b); self.motions_ready(); } Ok(None) => {} Err(e) => { self.motions.now = self.motions.was.clone(); self.motions_show(); say = Some(e); } } if let Some(s) = say { self.say(ctx, s); }
    }
    /// Shows one movement, stopped at a moment, with a bone chosen: how many movements and bones there are.
    pub fn motions_at(&mut self, ctx: &egui::Context, name: &str, bone: &str, frame: f32) -> (usize, usize) { self.motions_ready(); self.motions_do(ctx, Do::Pick(Some(name.into()))); let m = &mut self.motions; let l = m.still.as_ref().map_or(0, |s| s.bones.len()); m.bone = m.still.as_ref().and_then(|s| s.bones.iter().position(|b| b.name == bone)); (m.show, m.play, m.frame) = (true, false, frame); (m.names.len(), l) }
    /// The list at the side.
    pub fn motions_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        self.motions_ready(); if self.motions.of.is_none() { return; } let mut todo = None; let m = &mut self.motions;
        egui::CollapsingHeader::new(RichText::new(format!("Movements and bones   {}", m.names.len())).font(bold(14.))).show(ui, |ui| {
            if let Some(e) = &m.error { return note(ui, e.clone()); }
            ui.horizontal_wrapped(|ui| { if ui.button(format!("{}  Take in", ic::DOWNLOAD_SIMPLE)).on_hover_text("Every animation of a .glb from Blender, or the movements of another game file (.brres, .szs). One with the same name takes the old one's place").clicked() { todo = Some(Do::In); } if ui.button(format!("{}  Save for Blender", ic::EXPORT)).on_hover_text("The model with its bones and every movement as one .glb").clicked() { todo = Some(Do::Out); } });
            let now = m.now.as_ref().map(|x| x.name.clone()); egui::ScrollArea::vertical().id_salt("moves").max_height(170.).show(ui, |ui| { if ui.selectable_label(m.on && now.is_none(), format!("{}  At rest", ic::PERSON)).clicked() { todo = Some(Do::Pick(None)); } for n in &m.names { if ui.selectable_label(m.on && now.as_ref() == Some(n), format!("{}  {n}", ic::PERSON_SIMPLE_RUN)).clicked() { todo = Some(Do::Pick(Some(n.clone()))); } } });
            if m.on && let Some(x) = &mut m.now {
                ui.add_space(4.); let was = m.was.clone().unwrap_or(x.clone()); value(ui, "Length", format!("{} pictures, {:.2} s", x.frames, x.frames as f32 / 60.)); value(ui, "Bones that move", x.tracks.len().to_string()); let old = was.name.clone();
                switch(ui, "Goes round and round", &mut x.repeats); if x.repeats != was.repeats { todo = Some(Do::Put(Some(old.clone()), Some(x.clone()))); }
                row(ui, "Pictures long", |ui| { let mut n = x.frames; let r = ui.add(egui::DragValue::new(&mut n).range(1..=36000)); if r.changed() { x.stretch(n); } if r.drag_stopped() || r.lost_focus() { if x.frames != was.frames { let mut y = was.clone(); y.stretch(x.frames); todo = Some(Do::Put(Some(old.clone()), Some(y))); } } });
                row(ui, "Name", |ui| if ui.add(egui::TextEdit::singleline(&mut m.name).desired_width(170.)).on_hover_text("The game asks for movements by name, so a new name is only for copies").lost_focus() && m.name != old && !m.name.trim().is_empty() { x.name = m.name.trim().into(); todo = Some(Do::Put(Some(old.clone()), Some(x.clone()))); });
                ui.horizontal_wrapped(|ui| { if ui.small_button("Backwards").clicked() { x.turn_round(); todo = Some(Do::Put(Some(old.clone()), Some(x.clone()))); } if ui.small_button("Copy").clicked() { let mut y = x.clone(); y.name = (2..).map(|i| format!("{old}{i}")).find(|n| !m.names.contains(n)).unwrap(); todo = Some(Do::Put(None, Some(y))); } if ui.small_button(format!("{}  Delete", ic::TRASH)).on_hover_text("The game may stop if it needs this movement").clicked() { todo = Some(Do::Put(Some(old.clone()), None)); } });
            }
            ui.add_space(6.); let mut show = m.show; switch(ui, "Show the bones", &mut show); if show != m.show { m.show = show; m.on = true; } let Some(still) = m.still.clone() else { return };
            if m.show { egui::ScrollArea::vertical().id_salt("bones").max_height(200.).show(ui, |ui| for (i, b) in still.bones.iter().enumerate() { let mut deep = 0; let mut up = b.parent; while let Some(u) = up { deep += 1; up = still.bones.get(u).and_then(|b| b.parent); if deep > 30 { break; } } ui.horizontal(|ui| { ui.add_space(deep as f32 * 9.); let moving = m.now.as_ref().is_some_and(|x| x.tracks.iter().any(|t| t.bone == b.name)); if ui.selectable_label(m.bone == Some(i), RichText::new(&b.name).color(if moving { p().text } else { p().dim })).clicked() { m.bone = if m.bone == Some(i) { None } else { Some(i) }; m.value = None; } }); }); }
            let Some(i) = m.bone.filter(|i| m.show && *i < still.bones.len()) else { return }; let b = &still.bones[i]; head(ui, &b.name);
            if m.now.is_some() { ui.horizontal(|ui| { ui.selectable_value(&mut m.rest, false, "At this moment"); ui.selectable_value(&mut m.rest, true, "At rest"); }); } else { m.rest = true; }
            let rest = [b.scale, b.rot, b.trans]; let base = if m.rest { rest } else { let p = &m.now.as_ref().unwrap().pose(&still.bones, m.frame)[i]; [p.scale, p.rot, p.trans] }; let mut v = m.value.unwrap_or(base); let (mut held, mut moved) = (false, false);
            for g in [2, 1, 0] { row(ui, PARTS[g], |ui| for k in 0..3 { let r = ui.add(egui::DragValue::new(&mut v[g][k]).speed([0.01, 0.5, 0.2][g]).max_decimals(3).prefix(format!("{} ", AXES[k]))); held |= r.dragged() || r.has_focus(); moved |= r.changed(); }); }
            if m.rest { switch(ui, "The body stays where it is", &mut m.stay); }
            if moved { m.value = Some(v); }
            if let Some(v) = m.value { if m.rest { if !held { m.value = None; if v != rest { todo = Some(Do::Sit(v)); } } } else { let at = m.frame.round(); let x = m.now.as_mut().unwrap(); let mut y = m.was.clone().unwrap_or(x.clone()); for g in 0..3 { for k in 0..3 { if (v[g][k] - base[g][k]).abs() > 1e-5 || (v[g][k] - y.pose(&still.bones, at)[i].vec(g)[k]).abs() > 1e-4 { y.set(b, g, k, at, v[g][k]); } } } if !held { m.value = None; todo = Some(Do::Put(Some(y.name.clone()), Some(y))); } else { *x = y; m.play = false; } } }
        });
        if self.motions.value.is_some() { self.motions_show(); } if let Some(d) = todo { self.motions_do(ctx, d); }
    }
    /// Time line below the model.
    pub fn motions_line(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        if !self.motions.on || self.motions.now.is_none() { return; } let mut put = None; let q = p();
        egui::Panel::bottom("moves line").show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(10)).show(ui, |ui| {
            let m = &mut self.motions; let x = m.now.as_ref().unwrap(); let n = x.frames.max(1) as f32; let bone = m.bone.and_then(|i| Some(m.still.as_ref()?.bones.get(i)?.name.clone()));
            ui.horizontal(|ui| {
                if ui.button(if m.play { ic::PAUSE } else { ic::PLAY }).clicked() { m.play = !m.play; } if ui.button(ic::SKIP_BACK).clicked() { m.frame = 0.; } let mut f = m.frame.round(); if ui.add(egui::DragValue::new(&mut f).range(0.0..=n)).changed() { m.frame = f; m.play = false; } ui.label(dim(format!("of {n}")));
                if let Some(b) = &bone { let mut all: Vec<f32> = x.tracks.iter().filter(|t| t.bone == *b).flat_map(|t| t.curves.iter().flatten().flatten()).flat_map(|c| match c { Curve::Keys(k) => k.iter().map(|k| k.at).collect(), _ => vec![] }).collect(); all.sort_by(f32::total_cmp); all.dedup(); let at = m.frame;
                    if ui.button(ic::CARET_LEFT).on_hover_text("Point before").clicked() && let Some(k) = all.iter().rev().find(|k| **k < at - 0.5) { m.frame = *k; m.play = false; } if ui.button(ic::CARET_RIGHT).on_hover_text("Next point").clicked() && let Some(k) = all.iter().find(|k| **k > at + 0.5) { m.frame = *k; m.play = false; }
                    if ui.button(ic::TRASH).on_hover_text("Take away this bone's points at this moment").clicked() { let mut y = x.clone(); for g in 0..3 { for k in 0..3 { y.unset(b, g, k, m.frame.round()); } } put = Some(y); } ui.label(dim(format!("{b}: {} points", all.len()))); } else { ui.label(dim("Show the bones and pick one to change it")); }
            });
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if bone.is_some() { 96. } else { 26. }), Sense::click_and_drag()); let g = ui.painter_at(r); g.rect_filled(r, 6., q.back); let x_of = |f: f32| r.left() + 8. + (r.width() - 16.) * f / n; if let Some(p) = resp.interact_pointer_pos() { m.frame = ((p.x - r.left() - 8.) / (r.width() - 16.) * n).clamp(0., n).round(); m.play = false; }
            for s in 0..=(n / 60.) as usize { let f = s as f32 * 60.; g.line_segment([pos2(x_of(f), r.top()), pos2(x_of(f), r.bottom())], (1., fade(q.dim, 0.25))); g.text(pos2(x_of(f) + 3., r.bottom() - 2.), Align2::LEFT_BOTTOM, format!("{s} s"), body(10.), q.dim); }
            if let Some(t) = bone.and_then(|b| x.tracks.iter().find(|t| t.bone == b)) { let cols = [Color32::from_rgb(235, 90, 80), Color32::from_rgb(110, 200, 90), Color32::from_rgb(90, 150, 245)]; for (gi, c) in t.curves.iter().enumerate() { let Some(c) = c else { continue }; for (k, c) in c.iter().enumerate() { let Curve::Keys(l) = c else { continue }; let v: Vec<f32> = (0..=120).map(|i| c.at(i as f32 / 120. * n)).collect(); let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(*v), a.1.max(*v))); let y = |v: f32| r.bottom() - 14. - (v - lo) / (hi - lo).max(1e-6) * (r.height() - 24.); let col = fade(cols[k], [0.4, 1., 0.7][gi]); g.line(v.iter().enumerate().map(|(i, v)| pos2(x_of(i as f32 / 120. * n), y(*v))).collect(), (1.5, col)); if l.len() < 80 { for p in l { g.circle_filled(pos2(x_of(p.at), y(p.value)), 2.5, col); } } } } }
            let f = x_of(m.frame.min(n)); g.line_segment([pos2(f, r.top()), pos2(f, r.bottom())], (2., q.accent));
        });
        if let Some(y) = put { self.motions_do(ctx, Do::Put(Some(y.name.clone()), Some(y))); }
    }
    /// The bones over the model, and picking one with a click.
    pub fn motions_over(&mut self, ui: &Ui, r: Rect, clip: Mat4, click: Option<egui::Pos2>) {
        let q = p(); let m = &mut self.motions; if !m.on || !m.show { return; } let Some(still) = &m.still else { return }; let l = m.now.as_ref().map_or(still.bones.clone(), |x| x.pose(&still.bones, m.frame)); let w = pose(&l); let at = |v: Vec3| { let c = clip * v.extend(1.); (c.w > 1e-4).then(|| pos2(r.center().x + c.x / c.w * r.width() / 2., r.center().y - c.y / c.w * r.height() / 2.)) }; let g = ui.painter_at(r);
        for (i, b) in l.iter().enumerate() { let Some(a) = at(w[i].w_axis.truncate()) else { continue }; let on = m.bone == Some(i); if let Some(p) = b.parent.and_then(|p| at(w[p].w_axis.truncate())) { g.line_segment([p, a], (if on { 3. } else { 1.5 }, if on { q.accent } else { fade(Color32::WHITE, 0.75) })); } g.circle_filled(a, if on { 5. } else { 3. }, if on { q.accent } else { Color32::WHITE }); if on { let big = (still.max - still.min).length() * 0.08; let (_, turn, o) = w[i].to_scale_rotation_translation(); for (d, c) in [(Vec3::X, Color32::from_rgb(235, 90, 80)), (Vec3::Y, Color32::from_rgb(110, 200, 90)), (Vec3::Z, Color32::from_rgb(90, 150, 245))] { if let Some(e) = at(o + turn * d * big) { g.line_segment([a, e], (2.5, c)); } } g.text(a + vec2(8., -8.), Align2::LEFT_BOTTOM, &b.name, body(12.5), Color32::WHITE); } }
        if let Some(c) = click { let near = (0..l.len()).filter_map(|i| Some((at(w[i].w_axis.truncate())?.distance(c), i))).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 < 14.); m.bone = near.map(|x| x.1); m.value = None; }
    }
}
trait Three { fn vec(&self, g: usize) -> Vec3; }
impl Three for Bone { fn vec(&self, g: usize) -> Vec3 { [self.scale, self.rot, self.trans][g] } }
/// Packs a changed archive again.
pub fn packed(a: &Archive) -> Vec<u8> { yaz0_pack(&a.write(), 32) }
