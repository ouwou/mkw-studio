//! Movement on the Look page: sliding pictures, picture sequences and changing colours of one material.
use egui::{Color32, DragValue, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use mkw_models::anim::*;
use mkw_models::brres::{Brres, Material, Model};
use std::sync::Arc;

use crate::App;
use crate::theme::{icon as ic, *};

#[derive(Default)]
pub struct Moves {
    /// The file being changed, what it had when the change began, and what to call the change.
    old: Option<(String, Anims, String)>,
    /// The speeds as asked for; the file holds the nearest that come out even.
    asked: Option<(String, usize, usize, [f32; 3])>,
    curve: Option<(usize, usize, usize)>,
    point: usize,
    stop: (usize, usize),
    /// Colour points as they were set; one that lies on the way between its neighbours can't be read back from the file.
    stops: Vec<((String, usize), Vec<(usize, [u8; 4])>)>,
    pics: Option<(String, Vec<(String, u32)>)>,
}
const CURVES: [(&str, &str); 5] = [("Width", "How many times it fits across"), ("Height", "How many times it fits up and down"), ("Turn", "Degrees"), ("Sideways", "Picture widths to the right"), ("Up", "Picture heights upwards")];
pub const TARGETS: [&str; 11] = ["Own colour", "Second own colour", "Shade colour", "Second shade colour", "Mixing colour 1", "Mixing colour 2", "Mixing colour 3", "Fixed colour 1", "Fixed colour 2", "Fixed colour 3", "Fixed colour 4"];

/// Colours that take part in how the material looks.
pub fn used(m: &Material) -> Vec<usize> {
    let mut hit = [false; 11];
    for s in 0..m.stages as usize {
        let (c, a, k) = (m.bp[0xC0 + s * 2], m.bp[0xC1 + s * 2], m.bp[0xF6 + s / 2] >> if s % 2 == 0 { 4 } else { 14 });
        let ci: Vec<u32> = (0..4).map(|i| c >> (i * 4) & 15).collect();
        let ai: Vec<u32> = (0..4).map(|i| a >> (4 + i * 3) & 7).collect();
        for r in 1..4u32 { if ci.iter().any(|x| *x == r * 2 || *x == r * 2 + 1) || ai.contains(&r) { hit[3 + r as usize] = true; } }
        for (on, sel) in [(ci.contains(&14), k & 31), (ai.contains(&6), k >> 5 & 31)] { if on && sel >= 12 { hit[7 + (sel & 3) as usize] = true; } }
        if (ci.contains(&10) || ci.contains(&11) || ai.contains(&5)) && m.chan[0].color & 1 == 0 { hit[0] = true; }
    }
    (0..11).filter(|i| hit[*i]).collect()
}
pub fn base(m: &Material, target: usize) -> [u8; 4] {
    let f = |c: [i16; 4]| c.map(|x| x.clamp(0, 255) as u8);
    match target { 0 | 1 => m.chan[target].mat, 2 | 3 => m.chan[target - 2].amb, 4..=6 => f(m.reg[target - 3]), _ => f(m.konst[target - 7]) }
}
fn speed(ui: &mut Ui, label: &str, tip: &str, v: &mut f32, most: f32, unit: &str) -> bool {
    let mut hit = false;
    row(ui, label, |ui| {
        let slow = (v.abs() * 0.01).max(0.002);
        hit |= ui.add_sized(vec2(78., 26.), DragValue::new(v).speed(slow).max_decimals(3).suffix(unit)).on_hover_text(tip).changed();
        ui.spacing_mut().slider_width = (ui.available_width() - 4.).clamp(40., 116.);
        let top = most.max(v.abs());
        hit |= ui.add(egui::Slider::new(v, -top..=top).logarithmic(true).smallest_positive(0.004).show_value(false)).on_hover_text(tip).changed();
    });
    hit
}
fn seconds(ui: &mut Ui, label: &str, tip: &str, frames: u16) -> Option<u16> {
    let mut s = frames as f32 / 60.;
    let mut hit = false;
    row(ui, label, |ui| hit = ui.add_sized(vec2(78., 26.), DragValue::new(&mut s).speed(0.02).range(0.05..=600.).max_decimals(2).suffix(" s")).on_hover_text(tip).changed());
    hit.then(|| (s * 60.).round().clamp(2., 36000.) as u16).filter(|n| *n != frames)
}

impl App {
    /// The picture as it moves on the track.
    pub fn live_picture(&mut self, ui: &mut Ui, ctx: &egui::Context, file: &str, m: &Model, mi: usize, li: usize) {
        let l = &m.materials[mi].layers[li];
        let name = m.wears(mi, li, self.time).filter(|n| m.images.contains_key(*n)).unwrap_or(&l.texture).to_owned();
        let (Some(t), Some(i)) = (self.picture(ctx, file, &name), m.images.get(&name)) else { return };
        let w = ui.available_width().min(240.);
        let (r, _) = ui.allocate_exact_size(vec2(w, w * i.h as f32 / i.w as f32), Sense::hover());
        let moves = l.map == 0 && m.anims.slides.iter().any(|s| s.tracks.iter().any(|t| t.layer == li && t.material == m.materials[mi].name));
        let k = if moves { m.layer_rows(mi, li, self.time) } else { [[1., 0., 0., 0.], [0., 1., 0., 0.]] };
        let mut mesh = egui::Mesh::with_texture(t.id());
        for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
            let uv = pos2(k[0][0] * u + k[0][1] * v + k[0][3], k[1][0] * u + k[1][1] * v + k[1][3]);
            mesh.vertices.push(egui::epaint::Vertex { pos: pos2(r.left() + u * r.width(), r.top() + v * r.height()), uv, color: Color32::WHITE });
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        ui.painter_at(r).add(mesh);
    }
    /// Changes the animations of a file on the screen; `keep_moves` writes them once the mouse is let go.
    fn move_it(&mut self, ctx: &egui::Context, file: &str, what: String, f: impl FnOnce(&mut Model) -> Result<(), String>) {
        let Some(m) = self.course.as_ref().and_then(|c| c.models.get(file)) else { return };
        let mut n = (**m).clone();
        let old = n.anims.clone();
        if let Err(e) = f(&mut n) { return self.say(ctx, e); }
        let n = Arc::new(n);
        if let Some(i) = self.ids.get(file) { self.gpu.swap_model(*i, n.clone()); }
        self.course.as_mut().unwrap().models.insert(file.into(), n);
        if self.moves.old.is_none() { self.moves.old = Some((file.into(), old, what)); }
    }
    pub fn keep_moves(&mut self, ctx: &egui::Context) {
        if self.moves.old.is_none() || ctx.input(|i| i.pointer.any_down()) { return; }
        let (file, old, what) = self.moves.old.take().unwrap();
        let Some(c) = &mut self.course else { return };
        let Some(m) = c.models.get(&file) else { return };
        if m.anims == old { return; }
        let go = || -> Result<Vec<u8>, String> { let mut b = Brres::parse(c.doc.files.get(&file).ok_or("This model belongs to the game, not to this track.")?)?; m.anims.save(&old, &mut b)?; Ok(b.bytes) };
        match go() { Ok(b) => { c.mark(what); Arc::make_mut(&mut c.doc.files).set(&file, b); } Err(e) => { self.files_changed(ctx); self.say(ctx, e); } }
    }
    pub fn forget_moves(&mut self) { self.moves = Moves::default(); }
    fn own_file(&self, file: &str) -> bool { self.course.as_ref().is_some_and(|c| c.doc.files.get(file).is_some()) }

    pub fn layer_moves(&mut self, ui: &mut Ui, ctx: &egui::Context, file: &str, mi: usize, li: usize) {
        let Some(m) = self.course.as_ref().and_then(|c| c.models.get(file)).cloned() else { return };
        let (own, mat, a) = (self.own_file(file), &m.materials[mi], &m.anims);
        let free = own && FREE.contains(&m.name.as_str());
        let track = a.slide_of(&mat.name).map(|i| &a.slides[i]).and_then(|s| Some((s, s.tracks.iter().find(|t| t.layer == li && t.material == mat.name)?)));
        ui.push_id(("moves", li), |ui| {
            ui.add_enabled_ui(own, |ui| {
                match track {
                    None if free || own && !a.slides.is_empty() => if ui.button(format!("{}  Make it move", ic::WIND)).on_hover_text("Let this picture slide, turn or grow").clicked() {
                        let s = mat.layers[li].srt;
                        let t = SlideTrack { material: mat.name.clone(), layer: li, curves: [s.scale.x, s.scale.y, s.rot, s.trans.x, s.trans.y].map(Curve::Fixed) };
                        self.set_flow(ctx, file, mi, li, [0., 0.2, 0.], Some(t));
                    },
                    None => {}
                    Some((s, t)) => self.slide_ui(ui, ctx, file, &m, mi, li, s, t),
                }
            });
            self.swap_ui(ui, ctx, file, &m, mi, li, free);
        });
    }
    /// Gives one layer an even movement; the others of the material keep theirs.
    fn set_flow(&mut self, ctx: &egui::Context, file: &str, mi: usize, li: usize, r: [f32; 3], new: Option<SlideTrack>) {
        self.moves.asked = Some((file.into(), mi, li, r));
        self.move_it(ctx, file, "change a movement".into(), |m| {
            let (name, mode, model) = (m.materials[mi].name.clone(), m.materials[mi].tex_mode, m.name.clone());
            let (mut tracks, frames) = m.anims.slide_of(&name).map_or((vec![], 60), |i| { let s = &m.anims.slides[i]; (s.tracks.iter().filter(|t| t.material == name).cloned().collect::<Vec<_>>(), s.frames) });
            tracks.extend(new);
            let flows: Vec<_> = tracks.iter().filter_map(|t| Some((t.layer, if t.layer == li { r } else { t.flow(frames)? }))).collect();
            // a shape made by hand gives way to an even movement
            if let Some(t) = tracks.iter_mut().find(|t| t.layer == li) { for i in 0..5 { t.curves[i] = Curve::Fixed(t.curves[i].at(0.)); } }
            m.anims.put_slide(&model, &name, if mode == 1 { 0 } else { mode }, tracks, &flows, None)
        });
    }
    #[expect(clippy::too_many_arguments)]
    fn slide_ui(&mut self, ui: &mut Ui, ctx: &egui::Context, file: &str, m: &Model, mi: usize, li: usize, s: &Slide, t: &SlideTrack) {
        let q = p();
        let name = &m.materials[mi].name;
        if let Some(is) = t.flow(s.frames) {
            let near = |a: [f32; 3]| a.iter().zip(is).all(|(a, b)| (a - b).abs() <= b.abs() * 0.05 + 0.002);
            let mut r = match &self.moves.asked { Some((f, a, b, r)) if f == file && (*a, *b) == (mi, li) && (near(*r) || self.moves.old.is_some()) => *r, _ => is };
            let mut hit = speed(ui, "Slides sideways", "Picture widths a second. More than 0 goes right, less goes left", &mut r[0], 4., " /s");
            hit |= speed(ui, "Slides up", "Picture heights a second. More than 0 goes up, less goes down", &mut r[1], 4., " /s");
            hit |= speed(ui, "Turns", "Rounds a second. Less than 0 turns the other way", &mut r[2], 2., " /s");
            if hit { self.set_flow(ctx, file, mi, li, r, None); }
            // size stays as it is while it moves
            let c = [t.curves[0].at(0.), t.curves[1].at(0.)];
            let mut n = c;
            row(ui, "Fits across, up", |ui| { for x in n.iter_mut().rev() { ui.add(DragValue::new(x).speed(0.01).range(0.01..=100.).max_decimals(2)).on_hover_text("How many times the picture fits. More makes it smaller"); } });
            if n != c { self.edit_track(ctx, file, mi, li, s.frames, |t| { t.curves[0] = Curve::Fixed(n[0]); t.curves[1] = Curve::Fixed(n[1]); }); }
        } else {
            note(ui, "This movement follows curves of its own. Drag the points, double-click for a new one.");
            // begin with one that does something
            let first = (0..5).find(|i| t.curves[*i].straight(s.frames as f32).is_none()).or_else(|| (0..5).find(|i| matches!(t.curves[*i], Curve::Keys(_)))).unwrap_or(4);
            let on = self.moves.curve.filter(|c| (c.0, c.1) == (mi, li)).map_or(first, |c| c.2);
            ui.horizontal_wrapped(|ui| for (i, (n, tip)) in CURVES.iter().enumerate() { if ui.selectable_label(on == i, *n).on_hover_text(*tip).clicked() { self.moves.curve = Some((mi, li, i)); self.moves.point = 0; } });
            let i = on;
            if let Some(c) = self.curve_ui(ui, &t.curves[i], s.frames) { self.edit_track(ctx, file, mi, li, s.frames, |t| t.curves[i] = c); }
            if let Some(n) = seconds(ui, "One round takes", "Everything in it runs slower or faster", s.frames) { self.edit_track(ctx, file, mi, li, n, |_| {}); }
        }
        ui.horizontal(|ui| {
            if t.flow(s.frames).is_some() { if ui.button(format!("{}  Shape it by hand", ic::BEZIER_CURVE)).on_hover_text("Draw how it moves: back and forth, in jerks, growing").clicked() {
                self.edit_track(ctx, file, mi, li, s.frames, |t| { let n = s.frames as f32; for (i, c) in t.curves.iter_mut().enumerate().skip(2) { let (a, b) = (c.at(0.), c.at(n)); let mid = (a + b) / 2. + if i == 4 { 0.1 } else { 0. }; if a != b || i == 4 { *c = Curve::through(&[(0., a), ((n / 2.).round(), mid), (n, b)]); } } });
                self.moves.curve = Some((mi, li, 4));
            } } else if ui.button(format!("{}  Move evenly", ic::ARROW_RIGHT)).clicked() { self.set_flow(ctx, file, mi, li, [0., 0.2, 0.], None); }
            if ui.button(RichText::new(format!("{}  Stop it", ic::STOP)).color(q.text)).clicked() {
                self.move_it(ctx, file, format!("stop {name}"), |m| {
                    let Some(i) = m.anims.slide_of(name) else { return Ok(()) };
                    let (n, mode) = (m.anims.slides[i].frames, m.anims.slides[i].mode);
                    let l: Vec<_> = m.anims.slides[i].tracks.iter().filter(|t| t.material == *name && t.layer != li).cloned().collect();
                    let model = m.name.clone();
                    m.anims.put_slide(&model, name, mode, l, &[], Some(n))
                });
            }
        });
    }
    /// Changes one layer's curves as they are, in a round of `frames`.
    fn edit_track(&mut self, ctx: &egui::Context, file: &str, mi: usize, li: usize, frames: u16, f: impl FnOnce(&mut SlideTrack)) {
        self.move_it(ctx, file, "change a movement".into(), |m| {
            let (name, model) = (m.materials[mi].name.clone(), m.name.clone());
            let Some(i) = m.anims.slide_of(&name) else { return Ok(()) };
            let mode = m.anims.slides[i].mode;
            let mut l: Vec<_> = m.anims.slides[i].tracks.iter().filter(|t| t.material == name).cloned().collect();
            if let Some(t) = l.iter_mut().find(|t| t.layer == li) { f(t); }
            m.anims.put_slide(&model, &name, mode, l, &[], Some(frames))
        });
    }
    fn curve_ui(&mut self, ui: &mut Ui, c: &Curve, frames: u16) -> Option<Curve> {
        let q = p();
        let end = frames.max(2) as f32;
        let keys = match c { Curve::Fixed(v) => vec![Key { at: 0., value: *v, slope: 0. }], Curve::Keys(k) => k.clone() };
        let mut pts: Vec<(f32, f32)> = keys.iter().map(|k| (k.at, k.value)).collect();
        let (mut lo, mut hi) = (0..=60).map(|i| c.at(i as f32 / 60. * end)).chain(pts.iter().map(|p| p.1)).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
        if hi - lo < 0.02 { lo -= 0.5; hi += 0.5; }
        let (b, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 110.), Sense::click_and_drag());
        // the scale stays put while a point is held
        let held = ui.scope_id().with("held");
        if resp.dragged() { if let Some(r) = ui.data(|d| d.get_temp::<(f32, f32)>(held)) { (lo, hi) = r; } } else { ui.data_mut(|d| d.insert_temp(held, (lo, hi))); }
        let pt = ui.painter_at(b);
        pt.rect_filled(b, 9., q.back);
        let r = b.shrink2(vec2(12., 14.));
        let to = |x: f32, y: f32| pos2(r.left() + x / end * r.width(), r.bottom() - (y - lo) / (hi - lo) * r.height());
        let line: Vec<_> = (0..=90).map(|i| { let x = i as f32 / 90. * end; to(x, c.at(x)) }).collect();
        pt.add(egui::Shape::line(line, Stroke::new(2., q.accent)));
        let now = to(frame(self.time, frames), lo).x;
        pt.line_segment([pos2(now, b.top()), pos2(now, b.bottom())], Stroke::new(1., q.dim));
        for (i, p) in pts.iter().enumerate() { let on = i == self.moves.point; pt.circle(to(p.0, p.1), if on { 7. } else { 5. }, q.accent, Stroke::new(1.5, q.text)); }
        self.moves.point = self.moves.point.min(pts.len() - 1);
        let mut hit = false;
        if let Some(m) = resp.interact_pointer_pos() {
            let near = (0..pts.len()).min_by(|a, b| to(pts[*a].0, pts[*a].1).distance(m).total_cmp(&to(pts[*b].0, pts[*b].1).distance(m))).filter(|i| to(pts[*i].0, pts[*i].1).distance(m) < 16.);
            let grab = held.with("grab");
            if resp.drag_started() || resp.clicked() { ui.data_mut(|d| d.insert_temp(grab, near)); if let Some(i) = near { self.moves.point = i; } }
            let at = ((m.x - r.left()) / r.width() * end).round().clamp(0., end);
            let v = lo + (r.bottom() - m.y) / r.height() * (hi - lo);
            if resp.dragged() && let Some(i) = ui.data(|d| d.get_temp::<Option<usize>>(grab)).flatten().filter(|i| *i < pts.len()) {
                if i > 0 && i + 1 < pts.len() { pts[i].0 = at.clamp(pts[i - 1].0 + 1., (pts[i + 1].0 - 1.).max(pts[i - 1].0 + 1.)); }
                pts[i].1 = v;
                hit = true;
            }
            if resp.double_clicked() && near.is_none() && pts.iter().all(|p| p.0 != at) {
                if pts.len() == 1 { pts.push((end, pts[0].1)); }
                let i = pts.partition_point(|p| p.0 < at);
                pts.insert(i, (at, v));
                self.moves.point = i;
                hit = true;
            }
        }
        ui.horizontal(|ui| {
            let i = self.moves.point.min(pts.len() - 1);
            ui.label(dim(format!("Point {} of {}", i + 1, pts.len())));
            hit |= ui.add(DragValue::new(&mut pts[i].1).speed(0.01).max_decimals(3)).changed();
            if pts.len() > 1 && ui.button(ic::TRASH).on_hover_text("Remove this point").clicked() { pts.remove(i); hit = true; }
        });
        hit.then(|| Curve::through(&pts))
    }
    #[expect(clippy::too_many_arguments)]
    fn swap_ui(&mut self, ui: &mut Ui, ctx: &egui::Context, file: &str, m: &Model, mi: usize, li: usize, free: bool) {
        let mat = &m.materials[mi];
        let own = self.own_file(file);
        let found = m.anims.swaps.iter().find_map(|s| Some((s, s.tracks.iter().find(|t| t.layer == li && t.material == mat.name)?)));
        let first = &mat.layers[li].texture;
        let Some((s, t)) = found else {
            if free && !first.is_empty() && ui.button(format!("{}  Change its picture over time", ic::FILM_STRIP)).on_hover_text("Shows one picture after another, like a sign or a screen").clicked() {
                self.set_steps(ctx, file, mi, li, vec![(30, first.clone()), (30, first.clone())]);
            }
            return;
        };
        let mut steps: Vec<(u16, String)> = t.steps.iter().enumerate().filter(|(_, x)| x.0 < s.frames as f32).map(|(i, x)| ((t.steps.get(i + 1).map_or(s.frames as f32, |n| n.0.min(s.frames as f32)) - x.0).round().max(1.) as u16, x.1.clone())).collect();
        ui.add_space(4.);
        ui.label(RichText::new("Pictures one after another").font(bold(13.)));
        if self.moves.pics.as_ref().is_none_or(|p| p.0 != file) {
            let l = self.course.as_ref().and_then(|c| c.doc.files.get(file)).and_then(|b| Brres::parse(b).ok()).map(|b| b.textures().into_iter().map(|t| (t.name, t.format)).collect()).unwrap_or_default();
            self.moves.pics = Some((file.into(), l));
        }
        let names: Vec<String> = self.moves.pics.as_ref().unwrap().1.iter().map(|x| x.0.clone()).collect();
        let now = m.wears(mi, li, self.time).map(str::to_owned);
        let (before, mut drop) = (steps.clone(), None);
        let count = steps.len();
        ui.add_enabled_ui(own, |ui| {
            egui::ScrollArea::vertical().id_salt("steps").max_height(260.).show(ui, |ui| for (i, x) in steps.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(34., 34.), Sense::hover());
                    if let Some(h) = self.picture(ctx, file, &x.1) { ui.painter().image(h.id(), r, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE); }
                    if now.as_deref() == Some(&x.1) { ui.painter().rect_stroke(r, 4., Stroke::new(2., p().accent), egui::StrokeKind::Outside); }
                    egui::ComboBox::from_id_salt(("pic", i)).width(110.).truncate().selected_text(&x.1).show_ui(ui, |ui| for n in &names { ui.selectable_value(&mut x.1, n.clone(), n); });
                    let mut sec = x.0 as f32 / 60.;
                    if ui.add(DragValue::new(&mut sec).speed(0.01).range(0.017..=60.).max_decimals(2).suffix(" s")).on_hover_text("How long it stays").changed() { x.0 = (sec * 60.).round().max(1.) as u16; }
                    if count > 1 && ui.button(ic::TRASH).on_hover_text("Take this one out").clicked() { drop = Some(i); }
                });
            });
            if let Some(i) = drop { steps.remove(i); }
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("{}  One more", ic::PLUS)).clicked() && let Some(l) = steps.last().cloned() { steps.push(l); }
                if ui.button(format!("{}  From this PC", ic::IMAGE)).on_hover_text("Adds a new picture to the track and shows it last").clicked() && let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "bmp"]).pick_file() {
                    match image::open(&p).map_err(|e| e.to_string()).and_then(|i| self.add_picture(ctx, file, first, &p.file_stem().unwrap_or_default().to_string_lossy(), &i)) { Ok(n) => steps.push((30, n)), Err(e) => self.say(ctx, format!("Couldn't add that picture: {e}")) }
                }
                if ui.button(format!("{}  One picture only", ic::STOP)).clicked() { steps.clear(); }
            });
        });
        if steps != before { self.set_steps(ctx, file, mi, li, steps); }
    }
    pub fn set_steps(&mut self, ctx: &egui::Context, file: &str, mi: usize, li: usize, steps: Vec<(u16, String)>) {
        // pictures the model hasn't worn so far have to be read first
        let b = self.course.as_ref().and_then(|c| c.doc.files.get(file)).and_then(|b| Brres::parse(b).ok());
        self.move_it(ctx, file, "change a picture sequence".into(), |m| {
            let (name, model) = (m.materials[mi].name.clone(), m.name.clone());
            let all = b.as_ref().map(|b| b.textures()).unwrap_or_default();
            for (_, n) in &steps { if !m.images.contains_key(n) && let (Some(b), Some(t)) = (&b, all.iter().find(|t| t.name == *n)) { m.images.insert(n.clone(), Arc::new(b.image(t, "")?)); } }
            let colours = |n: &str| if all.iter().any(|t| t.name == n && matches!(t.format, 8..=10)) { n.to_owned() } else { String::new() };
            let was = m.anims.swap_of(&name).map_or(1, |i| m.anims.swaps[i].frames);
            let total = steps.iter().map(|s| s.0 as u32).sum::<u32>().clamp(1, 36000) as u16;
            let frames = if steps.is_empty() { was } else { total };
            let mut l: Vec<SwapTrack> = m.anims.swaps.iter().flat_map(|s| &s.tracks).filter(|t| t.material == name && t.layer != li).cloned().collect();
            for t in &mut l { for s in &mut t.steps { s.0 = (s.0 * frames as f32 / was as f32).round(); } }
            if !steps.is_empty() {
                let mut at = 0.;
                let mut v: Vec<_> = steps.iter().map(|s| { let x = (at, s.1.clone(), colours(&s.1)); at += s.0 as f32; x }).collect();
                // the game's own files close the round with the first picture
                v.push((frames as f32, v[0].1.clone(), v[0].2.clone()));
                l.push(SwapTrack { material: name.clone(), layer: li, steps: v });
            }
            m.anims.put_swap(&model, &name, l, frames)
        });
    }
    /// Puts a new picture into a model file, in the size and format of the one it follows. Answers its name there.
    pub fn add_picture(&mut self, ctx: &egui::Context, file: &str, like: &str, name: &str, img: &image::DynamicImage) -> Result<String, String> {
        self.keep_moves(ctx);
        let c = self.course.as_mut().ok_or("No track is open")?;
        let mut b = Brres::parse(c.doc.files.get(file).ok_or("This model belongs to the game, not to this track.")?)?;
        let all = b.textures();
        let l = all.iter().find(|t| t.name == like).ok_or("The first picture isn't in this file.")?;
        let clean: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(24).collect();
        let n = (1..).map(|i| if i == 1 { clean.clone() } else { format!("{clean}_{i}") }).find(|n| all.iter().all(|t| t.name != *n)).unwrap();
        let i = img.resize_exact(l.w as u32, l.h as u32, image::imageops::FilterType::Lanczos3).to_rgba8();
        let made = new_picture(&n, &mkw_models::tex::Image { w: l.w as u32, h: l.h as u32, rgba: i.into_raw() }, if matches!(l.format, 8..=10) { 14 } else { l.format })?;
        b.put("Textures(NW4R)", &n, Some(&made))?;
        c.mark(format!("add picture {n}"));
        Arc::make_mut(&mut c.doc.files).set(file, b.bytes);
        self.moves.pics = None;
        Ok(n)
    }
    /// For the self-test: one of each kind on a material, written the way the panel does it.
    pub fn test_moves(&mut self, ctx: &egui::Context, file: &str, mi: usize) {
        let m = self.course.as_ref().unwrap().models[file].clone();
        let (l, name) = (&m.materials[mi].layers[0], m.materials[mi].name.clone());
        let s = l.srt;
        self.set_flow(ctx, file, mi, 0, [0.07, 0.25, 0.], Some(SlideTrack { material: name.clone(), layer: 0, curves: [s.scale.x, s.scale.y, s.rot, s.trans.x, s.trans.y].map(Curve::Fixed) }));
        self.keep_moves(ctx);
        let i = image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(64, 64, |x, y| image::Rgba(if (x / 16 + y / 16) % 2 == 0 { [255, 80, 200, 255] } else { [40, 40, 60, 255] })));
        match self.add_picture(ctx, file, &l.texture, "check er", &i) { Ok(n) => self.set_steps(ctx, file, mi, 0, vec![(30, l.texture.clone()), (30, n)]), Err(e) => self.say(ctx, e) }
        self.keep_moves(ctx);
        self.move_it(ctx, file, "change moving colours".into(), |m| {
            let mut k = TintTrack { material: name.clone(), target: used(&m.materials[mi]).first().copied().unwrap_or(0), mask: 0xFF, colours: vec![] };
            k.set_stops(&[(0, [255, 0, 0, 255]), (60, [0, 0, 255, 255]), (120, [255, 0, 0, 255])], 120);
            let model = m.name.clone();
            m.anims.put_tint(&model, &name, vec![k], 120)
        });
        self.keep_moves(ctx);
    }
    /// Colours of the material that change by themselves.
    pub fn colour_moves(&mut self, ui: &mut Ui, ctx: &egui::Context, file: &str, mi: usize) {
        let Some(m) = self.course.as_ref().and_then(|c| c.models.get(file)).cloned() else { return };
        let mat = &m.materials[mi];
        let own = self.own_file(file);
        let at = m.anims.tint_of(&mat.name);
        let (frames, old): (u16, Vec<TintTrack>) = at.map_or((120, vec![]), |i| (m.anims.tints[i].frames, m.anims.tints[i].tracks.iter().filter(|t| t.material == mat.name).cloned().collect()));
        let more: Vec<usize> = used(mat).into_iter().filter(|t| !old.iter().any(|o| o.target == *t)).collect();
        let free = own && (FREE.contains(&m.name.as_str()) || at.is_some());
        if old.is_empty() && (!free || more.is_empty()) { return; }
        head(ui, "Changing colours");
        let (mut l, mut n) = (old.clone(), frames);
        ui.push_id("tints", |ui| ui.add_enabled_ui(own, |ui| {
            let mut gone = None;
            for (i, t) in l.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    row(ui, TARGETS[t.target.min(10)], |ui| if ui.button(ic::TRASH).on_hover_text("Keep this colour still").clicked() { gone = Some(i); });
                    if let Some(s) = self.stops_ui(ui, i, t, frames, base(mat, t.target)) { t.set_stops(&s, frames); }
                });
            }
            if let Some(i) = gone { l.remove(i); }
            if !l.is_empty() && let Some(x) = seconds(ui, "One round takes", "How long until the colours start over", frames) {
                for t in &mut l { let s: Vec<_> = t.stops().into_iter().map(|s| (s.0 * x as usize / frames.max(1) as usize, s.1)).collect(); t.set_stops(&s, x); }
                n = x;
            }
            if free && !more.is_empty() { ui.menu_button(format!("{}  Make a colour change", ic::PALETTE), |ui| for t in more { if ui.button(TARGETS[t]).clicked() {
                let c = base(mat, t);
                let mut k = TintTrack { material: mat.name.clone(), target: t, mask: 0xFF, colours: vec![] };
                let other = if c[..3].iter().map(|x| *x as u32).sum::<u32>() > 380 { [c[0] / 3, c[1] / 3, c[2] / 3, c[3]] } else { [255, 255, 255, c[3]] };
                k.set_stops(&[(0, c), (n as usize / 2, other), (n as usize, c)], n);
                l.push(k);
                ui.close();
            } }); }
        }));
        if l != old { self.move_it(ctx, file, "change moving colours".into(), |m| { let (name, model) = (m.materials[mi].name.clone(), m.name.clone()); m.anims.put_tint(&model, &name, l, n) }); }
    }
    fn stops_ui(&mut self, ui: &mut Ui, i: usize, t: &TintTrack, frames: u16, still: [u8; 4]) -> Option<Vec<(usize, [u8; 4])>> {
        let q = p();
        let id = (t.material.clone(), t.target);
        let held = self.moves.stops.iter().find(|x| x.0 == id).filter(|x| { let mut n = t.clone(); n.set_stops(&x.1, frames); n.colours == t.colours }).map(|x| x.1.clone());
        let mut s = held.unwrap_or_else(|| t.stops());
        let keep = t.mask.to_be_bytes();
        let (rgb, alpha) = (keep[..3].iter().any(|k| *k == 0), keep[3] == 0);
        let shown = |c: [u8; 4]| { let c: [u8; 4] = std::array::from_fn(|k| if keep[k] == 0 { c[k] } else { still[k] }); if rgb { Color32::from_rgb(c[0], c[1], c[2]) } else { Color32::from_gray(c[3]) } };
        let (b, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click_and_drag());
        let r = b.shrink2(vec2(8., 4.));
        let pt = ui.painter_at(b);
        let end = frames.max(1) as f32;
        for k in 0..100 { let c = t.colours[(k * frames as usize / 100).min(t.colours.len() - 1)]; pt.rect_filled(Rect::from_min_size(pos2(r.left() + r.width() * k as f32 / 100., r.top()), vec2(r.width() / 100. + 1., r.height())), 0., shown(c.to_be_bytes())); }
        let x = |f: usize| r.left() + f as f32 / end * r.width();
        let now = r.left() + frame(self.time, frames) / end * r.width();
        pt.line_segment([pos2(now, b.top()), pos2(now, b.bottom())], Stroke::new(1., q.text));
        // a table with a colour of its own for every frame is only shown
        let many = s.len() > 24;
        let mut hit = false;
        let sel = if self.moves.stop.0 == i { self.moves.stop.1.min(s.len() - 1) } else { 0 };
        if !many {
            for (k, a) in s.iter().enumerate() { pt.circle(pos2(x(a.0), r.bottom() - 4.), if k == sel { 7. } else { 5. }, shown(a.1), Stroke::new(2., q.text)); }
            if let Some(m) = resp.interact_pointer_pos() {
                let near = (0..s.len()).min_by(|a, b| (x(s[*a].0) - m.x).abs().total_cmp(&(x(s[*b].0) - m.x).abs())).filter(|k| (x(s[*k].0) - m.x).abs() < 12.);
                if (resp.drag_started() || resp.clicked()) && let Some(k) = near { self.moves.stop = (i, k); }
                let at = ((m.x - r.left()) / r.width() * end).round().clamp(0., end) as usize;
                if resp.dragged() && self.moves.stop.0 == i && sel > 0 && sel + 1 < s.len() { let n = at.clamp(s[sel - 1].0 + 1, s[sel + 1].0.saturating_sub(1).max(s[sel - 1].0 + 1)); hit |= s[sel].0 != n; s[sel].0 = n; }
                if resp.double_clicked() && near.is_none() {
                    if s.len() == 1 { s.push((frames as usize, s[0].1)); }
                    let k = s.partition_point(|a| a.0 < at);
                    s.insert(k, (at, t.colours[at.min(t.colours.len() - 1)].to_be_bytes()));
                    self.moves.stop = (i, k);
                    hit = true;
                }
            }
        }
        if many { ui.horizontal(|ui| { ui.label(dim("Set for every frame.")); if ui.button("Make it easy to change").on_hover_text("Keeps nine colours of it").clicked() { s = (0..9).map(|k| { let f = k * frames as usize / 8; (f, t.colours[f.min(t.colours.len() - 1)].to_be_bytes()) }).collect(); hit = true; } }); }
        else { ui.horizontal(|ui| {
            let sel = sel.min(s.len() - 1);
            ui.label(dim(format!("Colour {} of {}", sel + 1, s.len())));
            if rgb { let mut c = [s[sel].1[0], s[sel].1[1], s[sel].1[2]]; if ui.color_edit_button_srgb(&mut c).changed() { s[sel].1[..3].copy_from_slice(&c); hit = true; } }
            if alpha { let mut v = s[sel].1[3] as f32 / 2.55; if ui.add(DragValue::new(&mut v).range(0.0..=100.).suffix(" %").fixed_decimals(0).speed(0.4)).on_hover_text("How strong. What it does depends on the material: often how see-through it is, or how much it glows").changed() { s[sel].1[3] = (v * 2.55).round() as u8; hit = true; } }
            if s.len() > 2 && ui.button(ic::TRASH).on_hover_text("Remove this colour").clicked() { s.remove(sel); hit = true; }
            ui.label(dim("Double-click the bar for another."));
        }); }
        if hit { self.moves.stops.retain(|x| x.0 != id); self.moves.stops.push((id, s.clone())); }
        hit.then_some(s)
    }
}
