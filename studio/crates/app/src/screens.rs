//! The Menus editor: see a screen as the game draws it, drag its parts, change pictures, words, colours and movements.
use egui::{Align2, Color32, Pos2, Rect, Sense, Ui, pos2, vec2};
use glam::vec3;
use mkw_models::{layout::{Anim, Control, Key, Layout, Pane, Spot, target_name}, tex::Image, tpl};

use crate::jobs::{Job, finished};
use crate::menus::{Look, Menu, Piece, screen_size, spread, words};
use crate::theme::{icon as ic, *};
use crate::{App, Page};
type Change = Vec<(String, Option<Vec<u8>>, Vec<u8>)>;
#[derive(Default)]
pub struct Screens {
    pub off: bool, pub open: Option<Menu>, bad: Option<String>, parts: bool, which: String, find: String,
    pub layout: Option<Layout>, pub control: Option<Control>, pub sel: Option<String>, pub var: Option<usize>, anim: Option<(String, Anim)>, t: f32, still: bool,
    narrow: bool, alone: bool, one_shape: bool, here_only: bool, tex: Option<egui::TextureHandle>, drawn: Option<(String, u32, bool, bool)>, dirty: bool, pieces: Vec<Piece>, spots: Vec<Spot>,
    drag: Option<(Pos2, [f32; 2], [f32; 2])>, undo: Vec<Change>, redo: Vec<Change>, job: Option<Job<Result<Vec<(String, Vec<u8>)>, String>>>, hold: bool, kept: Option<egui::TextureHandle>,
}
impl Screens {
    /// Lets go of the file so that it's read again, with the place kept.
    pub fn forget_font(&mut self) { self.open = None; }
    fn show(&mut self, at: &str) {
        let Some(m) = &self.open else { return }; (self.sel, self.var, self.anim, self.t, self.dirty) = (None, None, None, 0., true); self.which = at.into(); self.parts = at.ends_with(".brlyt");
        self.layout = m.layout(at).ok(); self.control = m.control(at).ok();
    }
}
pub fn anchor_words(a: (u8, u8)) -> String { format!("{} {}", ["Top", "Middle", "Bottom"][a.1.min(2) as usize], ["left", "centre", "right"][a.0.min(2) as usize]) }
fn number(ui: &mut Ui, label: &str, v: &mut f32, speed: f32, hold: &mut bool, keep: &mut bool) { row(ui, label, |ui| { let r = ui.add_sized(vec2(86., 24.), egui::DragValue::new(v).speed(speed).max_decimals(2)); *hold |= r.changed(); *keep |= r.drag_stopped() || r.lost_focus(); }); }
fn colour(ui: &mut Ui, label: &str, c: &mut [u8; 4], hold: &mut bool) { row(ui, label, |ui| { let mut x = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]).to_srgba_unmultiplied(); if ui.color_edit_button_srgba_unmultiplied(&mut x).changed() { *c = x; *hold = true; } }); }
impl App {
    fn ready_menu(&mut self) -> bool {
        let Some(at) = self.files.at() else { return false };
        if self.menu.open.as_ref().is_none_or(|m| m.at != at) {
            let same = self.menu.open.is_none() && !self.menu.which.is_empty(); let g = |a: &str| self.file_source(a).0; let r = Menu::open(&g, &at); let s = &mut self.menu; s.bad = None;
            match r { Ok(m) => { let m = match &self.cups.open { Some((_, d)) => m.with_words(&d.words), None => m }; let was = s.which.clone(); let l = if s.parts { m.layouts() } else { m.controls() }; let first = l.iter().find(|x| same && **x == was).or_else(|| l.iter().find(|x| x.contains("button/ctrl/SingleTop") || x.contains("button/ctrl/PauseMenuGrandPrix."))).or(l.first()).cloned(); if !same { s.undo.clear(); s.redo.clear(); } s.open = Some(m); if let Some(f) = first { s.show(&f); } else { s.which.clear(); s.layout = None; s.control = None; } } Err(e) => { s.bad = Some(e); return false; } }
        }
        true
    }
    /// Whether the open file is one with screens in it.
    pub fn has_screens(&mut self) -> bool { self.ready_menu() && self.menu.open.as_ref().is_some_and(|m| !m.layouts().is_empty()) }
    pub fn show_screen(&mut self, at: &str) { if self.ready_menu() { self.menu.show(at); } }
    /// Writes a change into the distribution, and into the other menus that have the same part.
    fn keep_menu(&mut self, ctx: &egui::Context, c: Change, record: bool) {
        if c.iter().all(|x| x.1.as_deref() == Some(&x.2[..])) { return; }
        if self.cups.open.is_none() { self.look_for_dists(); } if self.cups.open.is_none() { self.new_dist("My Distribution"); }
        let s = &mut self.menu; let Some(m) = &mut s.open else { return }; for (n, _, d) in &c { m.set(n, d.clone()); }
        let (at, b) = (m.files(), m.pack()); s.dirty = true; if record { s.undo.push(c.clone()); s.redo.clear(); if s.undo.len() > 100 { s.undo.remove(0); } }
        let r = self.keep_files(&b); if let Err(e) = r { self.say(ctx, e); return; }
        if !self.menu.here_only { let own = self.cups.open.as_ref().map(|o| o.1.own.clone()); let game = self.set.files(); self.menu.job = Some(Job::start(ctx, "Changing the other menus too", move || spread(&move |a: &str| { if let Some(o) = &own { let p = o.join(a); if p.is_file() { return p; } } game.join(a) }, &at, &c))); }
    }
    pub fn poll_menus(&mut self, ctx: &egui::Context) { if let Some(r) = finished(&mut self.menu.job) { let e = match r { Ok(l) => { let l: Vec<_> = l.into_iter().filter(|x| self.menu.open.as_ref().is_none_or(|m| !m.files().contains(&x.0))).collect(); self.keep_files(&l).err() } Err(e) => Some(e) }; if let Some(e) = e { self.say(ctx, e); } } }
    /// Keeps what is open as it is now.
    pub fn commit_menu(&mut self, ctx: &egui::Context, mut more: Change) {
        let s = &mut self.menu; let Some(m) = &s.open else { return }; let at = s.which.clone(); let was = m.get(&at).map(<[u8]>::to_vec);
        let now = match (&s.layout, &s.control) { (Some(l), _) => l.write(), (_, Some(c)) => c.write(), _ => return }; s.hold = false;
        more.insert(0, (at, was, now)); if let Some((n, a)) = &s.anim { let (was, now) = (m.get(n).map(<[u8]>::to_vec), a.write()); if m.anim(n).as_ref() != Ok(a) { more.push((n.clone(), was, now)); } }
        self.keep_menu(ctx, more, true);
    }
    pub fn step_menu(&mut self, ctx: &egui::Context, back: bool) {
        let s = &mut self.menu; let Some(c) = (if back { s.undo.pop() } else { s.redo.pop() }) else { return };
        let c2: Change = if back { c.iter().filter_map(|(n, w, d)| Some((n.clone(), Some(d.clone()), w.clone()?))).collect() } else { c.clone() }; if back { s.redo.push(c); } else { s.undo.push(c); }
        self.keep_menu(ctx, c2, false); let s = &mut self.menu; let (w, sel, var) = (s.which.clone(), s.sel.clone(), s.var); s.show(&w); (s.sel, s.var) = (sel, var);
    }
    pub fn menu_view(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p(); let s = &mut self.menu; let whole = ui.available_rect_before_wrap();
        if let Some(b) = &s.bad { ui.painter().text(whole.center(), Align2::CENTER_CENTER, b, body(15.), q.bad); return; }
        let Some(m) = &s.open else { return };
        let mut anim = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(whole.min + vec2(14., 10.), vec2(whole.width() - 28., 32.))), |ui| ui.horizontal(|ui| {
            if ui.selectable_label(true, "Screens").clicked() {} if ui.selectable_label(false, "Pictures").on_hover_text("Every picture in this file").clicked() { s.off = true; }
            ui.separator();
            if !s.parts { let mut w = !s.narrow; if ui.checkbox(&mut w, "Widescreen").on_hover_text("The game keeps separate places for 16:9 and 4:3").changed() { s.narrow = !w; s.dirty = true; } let mut a = !s.alone; if ui.checkbox(&mut a, "Surroundings").on_hover_text("The background and bars this usually stands on").changed() { s.alone = !a; s.dirty = true; } }
            else { let l = m.anims_of(&s.which); let short = |n: &str| words(n.rsplit('/').next().unwrap().trim_end_matches(".brlan").trim_start_matches(s.which.rsplit('/').next().unwrap().trim_end_matches(".brlyt")).trim_start_matches('_')); egui::ComboBox::from_id_salt("movement").width(220.).selected_text(s.anim.as_ref().map_or("At rest".into(), |a| short(&a.0))).show_ui(ui, |ui| { if ui.selectable_label(s.anim.is_none(), "At rest").clicked() { anim = Some(String::new()); } for n in &l { if ui.selectable_label(s.anim.as_ref().is_some_and(|a| a.0 == *n), short(n)).clicked() { anim = Some(n.clone()); } } });
                if let Some((_, a)) = &s.anim { ui.spacing_mut().slider_width = 180.; if ui.add(egui::Slider::new(&mut s.t, 0.0..=a.frames.max(1) as f32).fixed_decimals(0)).on_hover_text("Moment, 60 a second").changed() { s.still = true; s.dirty = true; } } }
            if tool(ui, if s.still { ic::PLAY } else { ic::PAUSE }, false, "Let it move or hold it still").clicked() { s.still = !s.still; }
            if s.job.is_some() { ui.spinner(); }
        }));
        if let Some(n) = anim { s.anim = if n.is_empty() { None } else { m.anim(&n).ok().map(|a| (n, a)) }; (s.t, s.dirty) = (0., true); }
        let size = if s.parts { s.layout.as_ref().map_or(screen_size(false), |l| l.size()) } else { screen_size(!s.narrow) }; let r = whole.with_min_y(whole.top() + 52.).shrink(14.);
        let fit = (r.width() / size.x).min(r.height() / size.y); let at = Rect::from_center_size(r.center(), vec2(size.x, size.y) * fit); let zoom = (fit * ctx.pixels_per_point()).clamp(0.5, 2.5);
        let moving = !s.still && (s.anim.is_some() || s.control.as_ref().is_some_and(|c| c.moves.iter().any(|m| m.list.iter().any(|x| x.0.to_lowercase().contains("loop")))));
        if moving { s.t += ctx.input(|i| i.stable_dt).min(0.1) * 60.; if let Some((_, a)) = &s.anim && !a.repeats && s.t > a.frames as f32 + 30. { s.t = 0.; } ctx.request_repaint_after(std::time::Duration::from_millis(25)); }
        let key = (s.which.clone(), (zoom * 100.) as u32, s.narrow, s.alone);
        if s.dirty || moving || s.drawn.as_ref() != Some(&key) {
            let i = if let Some(l) = &s.layout { let (i, sp) = m.draw_layout(&s.which, l, s.anim.as_ref().map(|a| (&a.1, s.t)), zoom); s.spots = sp; Ok(i) } else { m.draw_control(&s.which, s.control.as_ref(), &Look { wide: !s.narrow, time: s.t, around: !s.alone, picked: s.var }, zoom).map(|(i, p)| { s.pieces = p; i }) };
            match i { Ok(i) => { let c = egui::ColorImage::from_rgba_unmultiplied([i.w as usize, i.h as usize], &i.rgba); match &mut s.tex { Some(t) => t.set(c, egui::TextureOptions::LINEAR), None => s.tex = Some(ctx.load_texture("screen", c, egui::TextureOptions::LINEAR)) } } Err(e) => { ui.painter().text(r.center(), Align2::CENTER_CENTER, e, body(14.), q.bad); return; } }
            s.drawn = Some(key); s.dirty = false;
        }
        let Some(t) = &s.tex else { return }; ui.painter().image(t.id(), at, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
        let k = zoom / fit; let on = |v: glam::Vec2| at.min + vec2(v.x, v.y) / k; let resp = ui.allocate_rect(at, Sense::click_and_drag());
        let inside = |sp: &Spot, p: Pos2| { let c = sp.at.map(on); let (x, y) = (c[1] - c[0], c[2] - c[0]); let d = x.x * y.y - x.y * y.x; if d.abs() < 1. { return false; } let v = p - c[0]; let (a, b) = ((v.x * y.y - v.y * y.x) / d, (x.x * v.y - x.y * v.x) / d); (0. ..=1.).contains(&a) && (0. ..=1.).contains(&b) };
        let mark = |sp: &Spot, col: Color32, w: f32| { let c = sp.at.map(on); ui.painter().add(egui::Shape::closed_line(vec![c[0], c[1], c[3], c[2]], egui::Stroke::new(w, col))); };
        let over = |p: Pos2, s: &Screens| -> Option<(Option<usize>, String)> { if s.parts { s.spots.iter().rev().find(|x| x.shown && matches!(&x.kind, b"pic1" | b"txt1" | b"wnd1") && inside(x, p)).map(|x| (None, x.name.clone())) } else { s.pieces.iter().rev().filter(|x| x.mine).find_map(|x| { let y = x.spots.iter().rev().find(|y| y.shown && y.kind != *b"pan1" && inside(y, p))?; Some((Some(x.variant), y.name.clone())) }) } };
        let hover = resp.hover_pos().and_then(|p| over(p, s)); let mut dive = None; let mut commit = false;
        if let Some((v, n)) = &hover { if let Some(x) = if s.parts { s.spots.iter().find(|x| x.name == *n) } else { s.pieces.iter().find(|x| x.mine && Some(x.variant) == *v).and_then(|x| x.spots.iter().find(|y| y.name == *n)) } { mark(x, q.text.gamma_multiply(0.5), 1.); } }
        if resp.clicked() || resp.drag_started() { let p = resp.interact_pointer_pos().unwrap_or_default(); let hit = over(p, s); if let Some((v, n)) = hit { if s.parts { if !(resp.drag_started() && s.sel.as_ref().is_some_and(|x| s.spots.iter().any(|y| y.name == *x && inside(y, p)))) { s.sel = Some(n); } } else { s.var = v; s.dirty = true; } } else if resp.clicked() { s.sel = None; s.var = None; s.dirty = true; } }
        if resp.double_clicked() && !s.parts && let Some((_, n)) = &hover { dive = Some(n.clone()); }
        if resp.drag_started() && let Some(p) = resp.interact_pointer_pos() { s.drag = if s.parts { s.sel.as_ref().and_then(|n| s.layout.as_ref()?.root.find(n)).map(|x| (p, [x.at(0), x.at(1)], [0.; 2])) } else { s.var.and_then(|v| s.control.as_ref()?.variants.get(v)).map(|v| (p, [v.place[0][0], v.place[0][1]], [v.place[1][0], v.place[1][1]])) }; }
        if resp.dragged() && let (Some((from, a, b)), Some(p)) = (s.drag, resp.interact_pointer_pos()) {
            let mut d = (p - from) / fit; if ctx.input(|i| i.modifiers.shift) { if d.x.abs() > d.y.abs() { d.y = 0.; } else { d.x = 0.; } }
            if s.parts { if let (Some(n), Some(l)) = (&s.sel, &mut s.layout) { let m = l.around(n).inverse(); let v = m.transform_vector3(vec3(d.x, -d.y, 0.)); if let Some(x) = l.root.find_mut(n) { x.put(0, (a[0] + v.x).round()); x.put(1, (a[1] + v.y).round()); } } }
            else if let (Some(v), Some(c)) = (s.var, &mut s.control) { for (i, o) in [a, b].iter().enumerate() { if !s.one_shape || i == !s.narrow as usize { c.variants[v].place[i][0] = (o[0] + d.x).round(); c.variants[v].place[i][1] = (o[1] - d.y).round(); } } }
            s.dirty = true; ctx.request_repaint();
        }
        if resp.drag_stopped() && s.drag.take().is_some() { commit = true; }
        // arrow keys move by one
        if !ctx.egui_wants_keyboard_input() { let d = ctx.input(|i| { let f = |k| i.key_pressed(k) as i32 as f32; let n = if i.modifiers.shift { 10. } else { 1. }; [(f(egui::Key::ArrowRight) - f(egui::Key::ArrowLeft)) * n, (f(egui::Key::ArrowUp) - f(egui::Key::ArrowDown)) * n] }); if d != [0.; 2] { if s.parts { if let (Some(n), Some(l)) = (&s.sel, &mut s.layout) && let Some(x) = l.root.find_mut(n) { x.put(0, x.at(0) + d[0]); x.put(1, x.at(1) + d[1]); commit = true; } } else if let (Some(v), Some(c)) = (s.var, &mut s.control) { for i in 0..2 { if !s.one_shape || i == !s.narrow as usize { c.variants[v].place[i][0] += d[0]; c.variants[v].place[i][1] += d[1]; } } commit = true; } s.dirty = true; } }
        if s.parts { if let Some(x) = s.sel.as_ref().and_then(|n| s.spots.iter().find(|x| x.name == *n)) { mark(x, q.accent, 2.); } } else if let Some(x) = s.pieces.iter().find(|x| x.mine && Some(x.variant) == s.var) { let mut b = Rect::NOTHING; for y in x.spots.iter().filter(|y| y.shown && y.kind != *b"pan1" && y.kind != *b"bnd1") { for c in y.at { b.extend_with(on(c)); } } if b.is_positive() { outline(ui, b.expand(2.), 4., 2., q.accent); } }
        ui.painter().text(whole.left_bottom() + vec2(16., -8.), Align2::LEFT_BOTTOM, if s.parts { "Drag to move, Shift keeps a straight line, arrow keys move by one" } else { "Drag to move, double-click to change how it looks" }, body(12.5), q.dim);
        if let Some(n) = dive { self.open_part(Some(&n)); } if commit { self.commit_menu(ctx, vec![]); }
        if !ctx.egui_wants_keyboard_input() { let (u, r) = ctx.input_mut(|i| (i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z), i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y))); if u { self.step_menu(ctx, true); } if r { self.step_menu(ctx, false); } }
    }
    /// From a control to the layout it shows.
    fn open_part(&mut self, pane: Option<&str>) { let s = &mut self.menu; let (Some(m), Some(c)) = (&s.open, &s.control) else { return }; let l = m.layout_of(&s.which, c); s.show(&l); s.sel = pane.map(str::to_owned); }
    pub fn menu_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p(); let s = &mut self.menu; let Some(file) = s.open.take() else { return }; let m = &file; let mut go = None; let mut step = None;
        ui.horizontal(|ui| { for (i, n) in ["Screens", "Parts"].iter().enumerate() { if ui.selectable_label(s.parts == (i == 1), *n).on_hover_text(["Buttons, lists and windows where they stand", "How each of them is put together"][i]).clicked() && s.parts != (i == 1) { let l = if i == 1 { m.layouts() } else { m.controls() }; go = if i == 1 { s.control.as_ref().map(|c| m.layout_of(&s.which, c)) } else { m.users(&s.which).first().cloned() }.or(l.first().cloned()); } }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.add_enabled_ui(!s.redo.is_empty(), |ui| tool(ui, ic::ARROW_CLOCKWISE, false, "Redo")).inner.clicked() { step = Some(false); } if ui.add_enabled_ui(!s.undo.is_empty(), |ui| tool(ui, ic::ARROW_COUNTER_CLOCKWISE, false, "Undo")).inner.clicked() { step = Some(true); } }); });
        ui.add(egui::TextEdit::singleline(&mut s.find).hint_text(format!("{}  Find", ic::MAGNIFYING_GLASS)).desired_width(f32::INFINITY));
        let f = s.find.to_lowercase(); let l: Vec<String> = if s.parts { m.layouts() } else { m.controls() }.into_iter().filter(|x| words(x).to_lowercase().contains(&f) || x.to_lowercase().contains(&f)).collect();
        egui::ScrollArea::vertical().id_salt("screens").max_height(210.).auto_shrink([false, true]).show_rows(ui, 30., l.len(), |ui, r| for x in &l[r] { let n = x.rsplit('/').next().unwrap().rsplit_once('.').unwrap().0; if item(ui, if s.parts { ic::STACK } else { ic::APP_WINDOW }, q.dim, &words(n), &words(x.split('/').next().unwrap()).to_lowercase(), s.which == *x).on_hover_text(x).clicked() { go = Some(x.clone()); } });
        ui.separator(); let mut keep = false; let mut more_parts: Change = vec![]; let mut part = false; let mut said: Option<String> = None; let mut text = None;
        egui::ScrollArea::vertical().id_salt("facts").auto_shrink(false).show(ui, |ui| {
            let folder = s.which.split('/').next().unwrap_or("").to_owned();
            if let Some(c) = &mut s.control {
                if primary(ui, "Change how it looks").on_hover_text("Its pictures, colours, sizes and movements").clicked() { part = true; }
                for (i, v) in c.variants.iter_mut().enumerate() {
                    let on = s.var == Some(i); let say: Vec<(u32, String)> = c.words.iter().skip(v.words.0).take(v.words.1).map(|(_, id)| (*id, m.word(&c.texts, *id).cloned().unwrap_or_default())).collect();
                    if item(ui, ic::CURSOR_CLICK, if on { q.accent } else { q.dim }, &say.first().map(|x| x.1.replace('\n', " ")).filter(|x| !x.is_empty()).unwrap_or_else(|| words(&v.name)), &v.name, on).clicked() { s.var = if on { None } else { Some(i) }; s.dirty = true; }
                    if !on { continue; }
                    ui.indent("v", |ui| { let w = !s.narrow as usize; let was = v.place;
                        for (k, n, sp) in [(0, "Across", 1.), (1, "Up", 1.), (3, "Stretch across", 0.01), (4, "Stretch up", 0.01)] { number(ui, n, &mut v.place[w][k], sp, &mut s.hold, &mut keep); }
                        if !s.one_shape { for k in 0..5 { v.place[1 - w][k] += v.place[w][k] - was[w][k]; } } let mut both = !s.one_shape; if ui.checkbox(&mut both, "Change 4:3 and widescreen together").changed() { s.one_shape = !both; }
                        number(ui, "Appears after", &mut v.delay, 0.5, &mut s.hold, &mut keep);
                        for (id, t) in &say { ui.horizontal(|ui| { ui.label(dim(t.replace('\n', " "))); if ui.small_button(ic::PENCIL_SIMPLE).on_hover_text("Change these words").clicked() { text = Some((c.texts.clone(), *id)); } }); } });
                }
            }
            if let Some(l) = &mut s.layout {
                ui.horizontal_wrapped(|ui| {
                    let into = s.sel.clone().filter(|n| l.root.find(n).is_some_and(|p| &p.kind == b"pan1")).unwrap_or_else(|| l.root.kids.first().map_or_else(|| l.root.name(), Pane::name)); let mut new = None;
                    if ui.button(format!("{}  Picture", ic::PLUS)).on_hover_text("Adds a picture from a file").clicked() && let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "bmp"]).pick_file() { match own_picture(m, &folder, &p) { Ok((n, b, i)) => { more_parts.push((format!("{folder}/timg/{n}"), None, b)); new = Some(l.add_picture(&into, n.trim_end_matches(".tpl"), &n, i.0, i.1)); } Err(e) => said = Some(e) } }
                    if ui.button(format!("{}  Text", ic::PLUS)).clicked() { new = Some(l.add_text(&into, "words", "New text", 300., 60.)); }
                    if let Some(n) = &s.sel { if ui.button("Copy").clicked() { new = Some(l.copy(n)); } if ui.button("To the front").clicked() { _ = l.order(n, 1000); keep = true; } if ui.button("To the back").clicked() { _ = l.order(n, -1000); keep = true; }
                        if ui.button(egui::RichText::new("Delete").color(q.bad)).on_hover_text("The game looks for its own panes by name. Hiding is safer for those").clicked() { match l.remove(n) { Ok(_) => { s.sel = None; keep = true; } Err(e) => said = Some(e) } } }
                    match new { Some(Ok(n)) => { s.sel = Some(n); keep = true; } Some(Err(e)) => said = Some(e), None => {} }
                });
                let tree: Vec<(String, usize, [u8; 4], bool)> = l.panes().iter().map(|(p, d)| (p.name(), *d, p.kind, p.shown())).collect();
                egui::ScrollArea::vertical().id_salt("tree").max_height(180.).auto_shrink([false, true]).show(ui, |ui| for (n, d, k, on) in &tree { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 2.; ui.add_space(*d as f32 * 10.);
                    if ui.add(egui::Button::new(egui::RichText::new(if *on { ic::EYE } else { ic::EYE_CLOSED }).color(q.dim)).frame(false)).clicked() && let Some(p) = l.root.find_mut(n) { p.show(!on); keep = true; }
                    if item(ui, match k { b"pic1" => ic::IMAGE, b"txt1" => ic::TEXT_T, b"wnd1" => ic::FRAME_CORNERS, _ => ic::FOLDER_SIMPLE }, if *on { q.text } else { q.dim }, n, "", s.sel.as_deref() == Some(n)).clicked() { s.sel = Some(n.clone()); } }); });
                if let Some(n) = s.sel.clone() && l.root.find(&n).is_some() {
                    head(ui, &n); let mat = l.root.find(&n).and_then(Pane::material);
                    let p = l.root.find_mut(&n).unwrap(); let mut v: [f32; 10] = std::array::from_fn(|i| p.at(i)); let was = v;
                    for (i, w, sp) in [(0, "Across", 1.), (1, "Up", 1.), (8, "Width", 1.), (9, "Height", 1.), (6, "Stretch across", 0.01), (7, "Stretch up", 0.01), (5, "Turn", 1.)] { number(ui, w, &mut v[i], sp, &mut s.hold, &mut keep); } for i in 0..10 { if v[i] != was[i] { p.put(i, v[i]); } }
                    let mut a = p.alpha() as f32; let r = slide(ui, "Clearness", &mut a, 0.0..=255.0, "#"); if r.changed() { p.set_alpha(a as u8); s.hold = true; } keep |= r.drag_stopped() || r.lost_focus();
                    if let Some(mut c) = p.corners() { let was = c; for (i, w) in ["Top left", "Top right", "Bottom left", "Bottom right"].iter().enumerate() { colour(ui, w, &mut c[i], &mut s.hold); } if c != was { for i in 0..4 { p.set_corner(i, c[i]); } } }
                    if let Some(mut t) = p.text() { let users = m.users(&s.which).len(); head(ui, "Words"); let r = ui.add(egui::TextEdit::multiline(&mut t).desired_rows(2).desired_width(f32::INFINITY)); if r.changed() { p.set_text(&t); s.hold = true; } keep |= r.lost_focus(); if users > 0 { note(ui, "The game may put its own words here. Those are on the Text page."); }
                        for (i, w) in ["Letter width", "Letter height", "Room between letters", "Room between lines"].iter().enumerate() { let mut x = p.letter(i); let y = x; number(ui, w, &mut x, 0.2, &mut s.hold, &mut keep); if x != y { p.set_letter(i, x); } }
                        for (i, w) in ["Colour at the top", "Colour at the foot"].iter().enumerate() { let mut c = p.ink(i); let y = c; colour(ui, w, &mut c, &mut s.hold); if c != y { p.set_ink(i, c); } }
                        row(ui, "Stand", |ui| { let a = p.words_at(); egui::ComboBox::from_id_salt("stand").selected_text(anchor_words((a.0 % 3, a.0 / 3))).show_ui(ui, |ui| for i in 0..9 { if ui.selectable_label(a.0 == i, anchor_words((i % 3, i / 3))).clicked() { p.set_words_at((i, a.1)); keep = true; } }); }); }
                    egui::CollapsingHeader::new("Advanced").id_salt("pane more").show(ui, |ui| {
                        let mut nm = n.clone(); row(ui, "Name", |ui| { let r = ui.text_edit_singleline(&mut nm); if r.changed() && nm.len() <= 16 && nm.is_ascii() && !nm.is_empty() && !tree.iter().any(|t| t.0 == nm) { p.rename(&nm); s.sel = Some(nm.clone()); s.hold = true; } keep |= r.lost_focus(); });
                        row(ui, "Its place means its", |ui| { let a = p.anchor(); egui::ComboBox::from_id_salt("anchor").selected_text(anchor_words(a)).show_ui(ui, |ui| for i in 0..9u8 { let b = (i % 3, i / 3); if ui.selectable_label(a == b, anchor_words(b)).clicked() { p.set_anchor(b); keep = true; } }); });
                        let mut c = p.passes(); if ui.checkbox(&mut c, "Clearness goes for everything inside too").changed() { p.set_passes(c); keep = true; } for (i, w) in [(2, "Depth"), (3, "Tip"), (4, "Swing")] { let mut x = p.at(i); let y = x; number(ui, w, &mut x, 1., &mut s.hold, &mut keep); if x != y { p.put(i, x); } }
                        let mut uv = p.uvs(); for (k, u) in uv.iter_mut().enumerate() { for (i, w) in ["Top left", "Top right", "Bottom left", "Bottom right"].iter().enumerate() { row(ui, &format!("Picture at {}", w.to_lowercase()), |ui| { let a = ui.add(egui::DragValue::new(&mut u[i].y).speed(0.01)) | ui.add(egui::DragValue::new(&mut u[i].x).speed(0.01)); if a.changed() { p.set_uv(k, i, u[i]); s.hold = true; } keep |= a.drag_stopped() || a.lost_focus(); }); } }
                    });
                    if let Some(mi) = mat && mi < l.mats.len() {
                        head(ui, "Drawn with"); let used = { let mut c = 0; l.root.walk(&mut |p, _| c += (p.material() == Some(mi)) as usize, 0); c }; if used > 1 { note(ui, format!("{used} panes share this look")); }
                        for k in 0..l.mats[mi].pictures() {
                            let now = l.mats[mi].picture(k); let file = l.pics.get(now).cloned().unwrap_or_default(); let at = format!("{folder}/timg/{file}"); let mut pick = None;
                            if let Some(i) = m.picture(&at) { let t = ctx.load_texture(&at, egui::ColorImage::from_rgba_unmultiplied([i.w as usize, i.h as usize], &i.rgba), egui::TextureOptions::LINEAR); let z = (100. / i.w.max(i.h) as f32).min(3.); let r = egui::Frame::new().fill(Color32::from_gray(70)).corner_radius(6).inner_margin(6).show(ui, |ui| ui.image((t.id(), vec2(i.w as f32, i.h as f32) * z))); r.inner.on_hover_text(format!("{file}\n{} x {}", i.w, i.h)); s.kept = Some(t); }
                            ui.horizontal(|ui| {
                                egui::ComboBox::from_id_salt(("pic", k)).width(170.).height(420.).selected_text(words(file.trim_end_matches(".tpl"))).show_ui(ui, |ui| for (n, w, h) in m.pictures().iter().filter(|x| x.0.starts_with(&format!("{folder}/"))) { let f = n.rsplit('/').next().unwrap(); if ui.selectable_label(f == file, words(f.trim_end_matches(".tpl"))).on_hover_text(format!("{w} x {h}")).clicked() { pick = Some(f.to_owned()); } });
                                if ui.button("Own picture").clicked() && let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "bmp"]).pick_file() { match own_picture(m, &folder, &p) { Ok((n, b, _)) => { more_parts.push((format!("{folder}/timg/{n}"), None, b)); pick = Some(n); } Err(e) => said = Some(e) } } });
                            if let Some(f) = pick { let i = l.picture(&f); l.mats[mi].set_picture(k, i); keep = true; }
                        }
                        let x = &mut l.mats[mi]; for (i, w, tip) in [(0, "Dark parts", "The colour where the picture is black"), (1, "Light parts", "The colour where the picture is white")] { let c = x.colour(i); let mut u = c.map(|v| v.clamp(0, 255) as u8); let y = u; colour(ui, w, &mut u, &mut s.hold); _ = tip; if u != y { x.set_colour(i, u.map(i16::from)); } }
                        egui::CollapsingHeader::new("Advanced").id_salt("mat more").show(ui, |ui| { let c = x.colour(2); let mut u = c.map(|v| v.clamp(0, 255) as u8); let y = u; colour(ui, "Third colour", &mut u, &mut s.hold); if u != y { x.set_colour(2, u.map(i16::from)); } for i in 0..4 { let mut u = x.fixed(i); let y = u; colour(ui, &format!("Fixed colour {}", i + 1), &mut u, &mut s.hold); if u != y { x.set_fixed(i, u); } }
                            for k in 0..x.moves() { let v = x.shift(k); for (i, w) in ["Picture across", "Picture down", "Picture turn", "Picture stretch across", "Picture stretch down"].iter().enumerate() { let mut u = v[i]; number(ui, w, &mut u, 0.01, &mut s.hold, &mut keep); if u != v[i] { x.set_shift(k, i, u); } } } });
                    }
                    if let Some((_, a)) = &mut s.anim { head(ui, "Movement"); let mat_name = mat.and_then(|i| l.mats.get(i)).map(|x| x.name()); let mut fr = a.frames as f32; number(ui, "Length", &mut fr, 1., &mut s.hold, &mut keep); a.frames = fr.clamp(1., 6000.) as usize; let mut any = false;
                        for t in a.tracks.iter_mut().filter(|t| if t.material { Some(&t.name) == mat_name.as_ref() } else { t.name == n }) { for (kind, cs) in &mut t.sets { for (ci, c) in cs.iter_mut().enumerate() { any = true; let kd = *kind; egui::CollapsingHeader::new(format!("{}  ({} moments)", target_name(&kd, c.target), c.keys.len())).id_salt((t.material, kd, ci)).show(ui, |ui| {
                            let mut del = None; for (i, k) in c.keys.iter_mut().enumerate() { ui.horizontal(|ui| { let mut r = ui.add(egui::DragValue::new(&mut k.at).speed(0.5).prefix("at ").max_decimals(1)); r |= ui.add(egui::DragValue::new(&mut k.value).speed(0.5).max_decimals(3)); if !c.step { r |= ui.add(egui::DragValue::new(&mut k.slope).speed(0.05).prefix("slope ").max_decimals(3)).on_hover_text("How steeply it goes through this moment. 0 is a soft stop"); } if ui.small_button(ic::TRASH).clicked() { del = Some(i); } s.hold |= r.changed(); keep |= r.drag_stopped() || r.lost_focus(); }); }
                            if let Some(i) = del && c.keys.len() > 1 { c.keys.remove(i); keep = true; } if ui.small_button(format!("{}  Moment here", ic::PLUS)).clicked() { let v = c.value(s.t); c.keys.push(Key { at: s.t.round(), value: v, slope: 0. }); keep = true; } if keep { c.keys.sort_by(|a, b| a.at.total_cmp(&b.at)); } }); } } }
                        if !any { note(ui, "This movement doesn't touch what you picked."); } }
                }
            }
            ui.add_space(8.); let mut all = !s.here_only; if ui.checkbox(&mut all, "Change the same part in other menus too").on_hover_text("The game keeps a copy of many parts in each menu file").changed() { s.here_only = !all; }
        });
        s.open = Some(file); if s.hold { s.dirty = true; }
        // colours have no moment of letting go, so they are kept once the mouse is up
        if s.hold && !keep && !ctx.input(|i| i.pointer.any_down()) && !ctx.egui_wants_keyboard_input() && !egui::Popup::is_any_open(ctx) { keep = true; }
        if let Some(e) = said { self.say(ctx, e); } if keep || !more_parts.is_empty() { self.commit_menu(ctx, more_parts); }
        if part { self.open_part(None); } if let Some(g) = go { self.menu.show(&g); } if let Some(b) = step { self.step_menu(ctx, b); }
        if let Some((f, id)) = text { self.load_texts(ctx); self.texts.want = Some((f, id)); self.page = Page::Text; }
    }
    pub fn poll_text_want(&mut self) { if let Some((f, id)) = self.texts.want.clone() && !self.texts.all.is_empty() { self.texts.want = None; self.texts.sel = self.texts.all.iter().position(|l| l.file == f && l.id == id).or_else(|| self.texts.all.iter().position(|l| l.id == id)); } }
}
/// Reads a picture and packs it as the file `<name>.tpl`, with its size in the game's units.
pub fn own_picture(m: &Menu, folder: &str, p: &std::path::Path) -> Result<(String, Vec<u8>, (f32, f32)), String> {
    let i = image::open(p).map_err(|e| format!("Couldn't read that picture: {e}"))?.to_rgba8(); let i = Image { w: i.width(), h: i.height(), rgba: i.into_raw() };
    let i = if i.w.max(i.h) > 1024 { let k = 1024. / i.w.max(i.h) as f32; i.resized((i.w as f32 * k) as u32, (i.h as f32 * k) as u32) } else { i }; let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    // never over a picture the game has already
    let mut name = stem.clone(); let mut k = 2; let clean = |n: &str| -> String { n.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).take(40).collect() }; while m.get(&format!("{folder}/timg/{}.tpl", clean(&name))).is_some() { name = format!("{stem}_{k}"); k += 1; }
    let (w, h) = (i.w.max(4).next_multiple_of(4), i.h.max(4).next_multiple_of(4)); let i = i.resized(w, h); let soft = i.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0 && p[3] < 255); let k = (400. / w.max(h) as f32).min(1.);
    Ok((format!("{}.tpl", clean(&name)), tpl::make(&i, if soft { 6 } else { 5 })?, (w as f32 * k, h as f32 * k)))
}
