//! The Changes page: everything a distribution does to the game, before and after next to each other, and each one can be
//! changed further, replaced or put back right there.
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, atomic::Ordering::Relaxed};

use egui::{Align2, Color32, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use mkw_formats::archive::{Archive, yaz0_pack};
use mkw_models::{render::Renderer, tex::Image, tpl};
use rayon::prelude::*;

use crate::compare::{self, Change, Kind, Sides, Undone};
use crate::dist::{self, COLOUR_OF, Dist, Progress};
use crate::files::describe;
use crate::jobs::{Job, finished};
use crate::theme::{icon as ic, *};
use crate::{App, Page, share};

type Res<T> = Result<T, String>;
/// A picture somebody waits for: which change, which side, how large.
type Want = (String, bool, bool);
struct Order { want: Want, c: Change, s: Arc<Sides>, yaw: f32 }
/// Draws in the background with a few threads; what was asked for last comes first.
#[derive(Default)]
struct Painter { orders: Mutex<Vec<Order>>, bell: Condvar, done: Mutex<Vec<(Want, Res<image::RgbaImage>)>>, end: std::sync::atomic::AtomicBool }
#[derive(Default)]
pub struct Changes {
    pub all: Vec<Change>, job: Option<Job<Res<(Vec<Change>, Dist)>>>, at: Arc<compare::Progress>, sides: Option<Arc<Sides>>, /** What the list was made from. */ made: Option<Dist>, pub stale: bool,
    pub kind: Option<Kind>, find: String, pub sel: Option<String>, marks: HashSet<String>, wipe: f32, yaw: f32,
    painter: Option<Arc<Painter>>, pub pics: HashMap<Want, Res<egui::TextureHandle>>, waiting: HashSet<Want>, tint: [f32; 3], undo: Vec<Before>, redo: Vec<Before>, words: Option<(String, String)>, own: Option<[[[u8; 4]; 3]; 6]>,
    open: Option<Job<Res<share::Opened>>>, pack: Option<Job<Res<(PathBuf, String)>>>, card: Option<Job<Res<share::OnCard>>>, pub steps: Arc<Progress>, pub notes: Vec<String>, hold: bool,
}
struct Before { at: PathBuf, dist: Dist, files: Vec<(PathBuf, Option<Vec<u8>>)> }
impl Drop for Changes { fn drop(&mut self) { if let Some(p) = &self.painter { p.end.store(true, Relaxed); p.bell.notify_all(); } } }
fn painter(ctx: &egui::Context) -> Arc<Painter> {
    let p = Arc::new(Painter::default()); for _ in 0..3 { let (p, ctx) = (p.clone(), ctx.clone()); std::thread::spawn(move || {
        let mut gpu: Option<Renderer> = None; loop {
            let o = { let mut l = p.orders.lock().unwrap(); loop { if p.end.load(Relaxed) { return; } if let Some(o) = l.pop() { break o; } l = p.bell.wait(l).unwrap(); } };
            let (w, h) = if o.want.2 { (960, 720) } else { (280, 210) }; if gpu.is_none() { gpu = Renderer::headless().ok(); }
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let g = gpu.as_mut().ok_or("There's no graphics card to draw with.")?; compare::picture(&o.c, &o.s, o.want.1, g, w, h, o.yaw) })).unwrap_or_else(|_| Err("This couldn't be drawn.".into())); if r.is_err() { gpu = None; }
            p.done.lock().unwrap().push((o.want, r)); ctx.request_repaint();
        } }); } p
}
/// Changes the pictures of menus: all copies of each, and keeps their size and kind.
pub fn repaint(l: &[&Change], d: &Dist, game: &std::path::Path, f: &(dyn Fn(Image) -> Image + Sync)) -> Res<Undone> {
    let s = Sides::of(d, game); let mut by: HashMap<&String, BTreeSet<&String>> = HashMap::new(); for (at, p) in l.iter().filter(|c| c.kind == Kind::Picture).flat_map(|c| &c.places) { by.entry(at).or_default().insert(p); }
    by.into_par_iter().map(|(at, parts)| { let mut a = Archive::parse(&s.read(at, true)?)?; for p in parts { let Some(mut b) = a.get(p).map(<[u8]>::to_vec) else { continue }; for i in 0..tpl::count(&b) { let old = tpl::get(&b, i)?; let (w, h) = (old.w, old.h); let n = f(old); tpl::set(&mut b, i, &n.resized(w, h))?; } a.set(p, b); } Ok((at.clone(), Some(yaz0_pack(&a.write(), 32)))) }).collect()
}
impl App {
    pub fn poll_changes(&mut self, ctx: &egui::Context) {
        if let Some(r) = finished(&mut self.changes.job) { match r { Ok((l, d)) => { let c = &mut self.changes; c.sides = Some(Arc::new(Sides::of(&d, &self.set.game))); c.made = Some(d); c.all = l; if c.wipe == 0. { c.wipe = 0.5; } let keys: HashSet<String> = c.all.iter().map(Change::key).collect(); c.marks.retain(|k| keys.contains(k)); if c.sel.as_ref().is_some_and(|s| !keys.contains(s)) { c.sel = None; } } Err(e) => { self.changes.made = self.cups.open.as_ref().map(|o| o.1.clone()); self.say(ctx, e); } } }
        if let Some(r) = finished(&mut self.changes.open) { match r { Ok(o) => { self.changes.notes = o.notes; self.dists_changed(); self.look_for_dists(); self.open_dist(o.file); (self.changes.kind, self.changes.sel) = (None, None); self.changes.stale = true; self.page = Page::Changes; self.say(ctx, format!("Opened {}: {} tracks, {} changed files. Yours to change now", o.name, o.tracks, o.files)); } Err(e) => self.say(ctx, e) } }
        if let Some(r) = finished(&mut self.changes.pack) { match r { Ok((p, s)) => { self.say(ctx, format!("Packed. Version {s}")); _ = std::process::Command::new("explorer").arg("/select,").arg(p).spawn(); } Err(e) => self.say(ctx, e) } }
        if let Some(r) = finished(&mut self.changes.card) { match r { Ok(r) => self.say(ctx, format!("On the card: {} files copied, {} were there already. {}", r.copied, r.same, if r.riivolution { "In the Wii, start Riivolution and choose the mod" } else { "The card has no Riivolution yet: it belongs into apps/riivolution" })), Err(e) => self.say(ctx, e) } }
        let c = &mut self.changes; if let Some(p) = &c.painter { for (w, r) in std::mem::take(&mut *p.done.lock().unwrap()) { if !c.waiting.remove(&w) { continue; } let r = r.map(|i| ctx.load_texture(format!("{w:?}"), egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()), egui::TextureOptions::LINEAR)); c.pics.insert(w, r); } }
    }
    pub fn changes_busy(&self) -> bool { self.changes.job.is_some() || self.changes.open.is_some() || self.changes.pack.is_some() || self.changes.card.is_some() || !self.changes.waiting.is_empty() }
    /// Somebody's finished mod becomes a distribution of its own.
    pub fn open_mod(&mut self, ctx: &egui::Context, from: PathBuf) {
        if self.changes.open.is_some() { return; } let (lib, game) = (self.set.library.clone(), self.set.game.clone()); self.changes.steps = Default::default(); let at = self.changes.steps.clone(); self.page = Page::Changes;
        self.changes.open = Some(Job::start(ctx, "Opening the mod", move || share::open(&from, &lib, &game, &at)));
    }
    fn pack_mod(&mut self, ctx: &egui::Context) {
        self.keep_shared(ctx); let Some((_, d)) = self.cups.open.clone() else { return }; if self.changes.pack.is_some() { return; } let Some(to) = rfd::FileDialog::new().set_file_name(format!("{}.zip", dist::folder(&d.name))).add_filter("Package", &["zip"]).save_file() else { return };
        let (game, pics, o) = (self.set.game.clone(), self.set.library.join("previews"), self.set.play.clone()); let out = std::path::absolute(self.set.output.join(dist::folder(&d.name))).unwrap_or_default(); self.changes.steps = Default::default(); let at = self.changes.steps.clone();
        self.changes.pack = Some(Job::start(ctx, "Packing", move || { dist::build(&d, &game, &pics, &out, &o, &at)?; let s = share::pack(&d, &out, &to, &at)?; Ok((to, s)) }));
    }
    pub fn to_card(&mut self, ctx: &egui::Context, to: PathBuf) {
        self.keep_shared(ctx); let Some((_, d)) = self.cups.open.clone() else { return }; if self.changes.card.is_some() { return; } let (game, pics, o) = (self.set.game.clone(), self.set.library.join("previews"), self.set.play.clone()); let out = std::path::absolute(self.set.output.join(dist::folder(&d.name))).unwrap_or_default(); self.changes.steps = Default::default(); let at = self.changes.steps.clone();
        self.changes.card = Some(Job::start(ctx, "Putting it on the card", move || { dist::build(&d, &game, &pics, &out, &o, &at)?; share::to_card(&d, &out, &to, &at) }));
    }
    fn refresh_changes(&mut self, ctx: &egui::Context) {
        let c = &mut self.changes; let Some((_, d)) = &self.cups.open else { return }; if c.job.is_some() || !c.stale && c.made.as_ref() == Some(d) || ctx.input(|i| i.pointer.any_down()) { return; }
        if c.made.as_ref().is_none_or(|m| m.name != d.name) { c.all.clear(); c.sel = None; c.marks.clear(); } c.stale = false; c.at = Default::default(); let (d, game, at) = (d.clone(), self.set.game.clone(), c.at.clone());
        // drawn again only when it's looked at again
        c.pics.retain(|w, _| !w.1); c.waiting.clear(); if let Some(p) = &c.painter { p.orders.lock().unwrap().clear(); }
        c.job = Some(Job::start(ctx, "Comparing with the game", move || compare::all(&d, &game, &at).map(|l| (l, d))));
    }
    fn drawn(&mut self, ctx: &egui::Context, c: &Change, after: bool, big: bool) -> Option<Res<egui::TextureHandle>> {
        let w: Want = (c.key(), after, big); let x = &mut self.changes; if let Some(r) = x.pics.get(&w) { return Some(r.clone()); } let s = x.sides.clone()?; if x.waiting.insert(w.clone()) { let p = x.painter.get_or_insert_with(|| painter(ctx)); p.orders.lock().unwrap().push(Order { want: w, c: c.clone(), s, yaw: 0.5 + x.yaw }); p.bell.notify_one(); } None
    }
    /// Writes changed files and the changed distribution, so that it can be taken back.
    fn settle(&mut self, ctx: &egui::Context, l: Undone, d: Dist) {
        let Some((p, old)) = self.cups.open.clone() else { return }; let mut d = d; if d.own.as_os_str().is_empty() { d.own = p.with_extension("files"); }
        let files: Vec<(PathBuf, Option<Vec<u8>>)> = l.into_iter().map(|(at, b)| (d.own.join(at), b)).collect(); let was = files.iter().map(|f| (f.0.clone(), std::fs::read(&f.0).ok())).collect(); let b = Before { at: p, dist: d, files };
        if self.put_changes(ctx, &b) { let c = &mut self.changes; c.undo.push(Before { at: b.at, dist: old, files: was }); c.redo.clear(); while c.undo.iter().flat_map(|b| &b.files).map(|f| f.1.as_ref().map_or(0, Vec::len)).sum::<usize>() > 1 << 30 { c.undo.remove(0); } }
    }
    fn put_changes(&mut self, ctx: &egui::Context, b: &Before) -> bool {
        let r = (|| -> Res<()> { for (f, x) in &b.files { match x { Some(x) => { std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?; crate::vfs::write_safely(f, x)?; } None => if f.is_file() { std::fs::remove_file(f).map_err(|e| e.to_string())?; } } } b.dist.save(&b.at) })();
        self.cups.is_saved(b.dist.clone()); if let Some(o) = &mut self.cups.open { o.1 = b.dist.clone(); } self.forget_files(); if let Err(e) = r { self.say(ctx, e); return false; } true
    }
    /// What the other pages have read of the distribution's files isn't true any more.
    fn forget_files(&mut self) { self.files.forget(); self.shared = Default::default(); self.menu = Default::default(); self.films = Default::default(); self.letters = Default::default(); self.effects = Default::default(); self.changes.stale = true; }
    pub fn can_step_change(&self, back: bool) -> bool { let l = if back { &self.changes.undo } else { &self.changes.redo }; l.last().is_some_and(|b| self.cups.open.as_ref().is_some_and(|o| o.0 == b.at)) }
    pub fn step_change(&mut self, ctx: &egui::Context, back: bool) {
        if !self.can_step_change(back) { return; } let b = if back { self.changes.undo.pop() } else { self.changes.redo.pop() }.unwrap(); let now = Before { at: b.at.clone(), dist: self.cups.open.as_ref().unwrap().1.clone(), files: b.files.iter().map(|f| (f.0.clone(), std::fs::read(&f.0).ok())).collect() };
        if self.put_changes(ctx, &b) { if back { self.changes.redo.push(now) } else { self.changes.undo.push(now) } }
    }
    pub fn put_back(&mut self, ctx: &egui::Context, l: &[Change]) { let Some((_, d)) = &self.cups.open else { return }; let mut d = d.clone(); match compare::restore(l, &mut d, &self.set.game) { Ok(f) => { let n = l.len(); self.settle(ctx, f, d); self.say(ctx, if n == 1 { format!("{} is the game's own again", l[0].name) } else { format!("{n} things are the game's own again") }); } Err(e) => self.say(ctx, e) } }
    fn paint_all(&mut self, ctx: &egui::Context, l: &[Change], f: &(dyn Fn(Image) -> Image + Sync)) { let Some((_, d)) = &self.cups.open else { return }; let d = d.clone(); match repaint(&l.iter().collect::<Vec<_>>(), &d, &self.set.game, f) { Ok(f) => self.settle(ctx, f, d), Err(e) => self.say(ctx, e) } }
    /// Goes to where this can be changed.
    pub fn edit_change(&mut self, ctx: &egui::Context, c: &Change) {
        let (at, part) = c.places.first().cloned().unwrap_or_default(); match c.kind {
            Kind::Screen => { self.files_kind(2); self.open_file(&at); self.menu.off = false; self.show_screen(&part); self.page = Page::Files; }
            Kind::Text => { self.load_texts(ctx); if let Some((f, id)) = part.split_once('/') { self.texts.want = u32::from_str_radix(id, 16).ok().map(|i| (f.to_owned(), i)); } self.page = Page::Text; }
            Kind::Song => { self.effects.on = false; self.page = Page::Sound; } Kind::Sound => { self.effects.on = true; self.page = Page::Sound; } Kind::Rule => self.page = Page::Rules,
            Kind::Course => { let p = self.file_source(&at).0; self.open(ctx, &p); } Kind::Video => { self.files_kind(7); self.open_film(&at); self.page = Page::Files; }
            Kind::Colour | Kind::Code => {} _ => { if let Some((k, _)) = describe(&at) { self.files_kind(k); } self.open_file(&at); if c.kind == Kind::Picture { self.menu.off = true; } self.files.choose(&part); self.frame_file(); self.page = Page::Files; }
        }
    }
    fn use_another(&mut self, ctx: &egui::Context, c: &Change) {
        let (at, part) = c.places.first().cloned().unwrap_or_default(); match c.kind {
            Kind::Picture => { let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg"]).pick_file() else { return }; match image::open(&p) { Ok(i) => { let i = i.to_rgba8(); let i = Image { w: i.width(), h: i.height(), rgba: i.into_raw() }; self.paint_all(ctx, std::slice::from_ref(c), &|_| i.clone()); } Err(e) => self.say(ctx, format!("Couldn't read that picture: {e}")) } }
            Kind::Song | Kind::Sound => { let Some(p) = rfd::FileDialog::new().add_filter("Sound", &["brstm", "mp3", "ogg", "flac", "wav", "m4a"]).pick_file() else { return }; let Some((_, d)) = &self.cups.open else { return }; let mut d = d.clone(); if c.kind == Kind::Song { d.songs.retain(|k, _| !k.eq_ignore_ascii_case(at.rsplit('/').next().unwrap())); d.songs.insert(at.rsplit('/').next().unwrap().into(), p); } else { d.effects.insert(part, p); } self.settle(ctx, vec![], d); }
            _ => {} }
    }
    fn hear_change(&mut self, ctx: &egui::Context, c: &Change, after: bool) { let (Some(s), Some((_, d))) = (self.changes.sides.clone(), self.cups.open.clone()) else { return }; let c = c.clone(); self.hear_made(ctx, move || { let x = compare::sound(&c, &s, &d, after)?; let o = x.outline(500); Ok((PathBuf::from(c.key()).join(if after { "after" } else { "before" }), x, o)) }); }
    pub fn changes_page(&mut self, ui: &mut Ui) {
        let q = p(); let ctx = ui.ctx().clone(); self.look_for_dists(); self.refresh_changes(&ctx); let mut bring = None; let mut give = false; let mut onto = None;
        egui::Panel::left("change kinds").default_size(270.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
            let now = self.cups.open.as_ref().map(|o| o.1.name.clone()).unwrap_or_default(); let mut go = None;
            egui::ComboBox::from_id_salt("dists here").width(ui.available_width()).selected_text(RichText::new(if now.is_empty() { "No distribution yet" } else { &now }).font(bold(15.))).show_ui(ui, |ui| for p in &self.cups.list { if ui.selectable_label(self.cups.open.as_ref().is_some_and(|o| &o.0 == p), crate::library::label(p)).clicked() { go = Some(p.clone()); } });
            if let Some(p) = go { self.open_dist(p); self.forget_files(); }
            ui.add_space(4.); if wide(ui, &format!("{}  Open a finished mod", ic::FOLDER_OPEN)).on_hover_text("Somebody else's: a .zip, or a folder. Everything is copied, and then you can change it like your own. Dropping it on the window does the same").clicked() { bring = Some(true); }
            if self.cups.open.is_some() && wide(ui, &format!("{}  Pack for a friend", ic::PACKAGE)).on_hover_text("One .zip that starts with a double click. Your friend brings their own copy of the game").clicked() { give = true; }
            if self.cups.open.is_some() { let b = wide(ui, &format!("{}  Put on a Wii's memory card", ic::GAME_CONTROLLER)).on_hover_text("For a real Wii with the Homebrew Channel and Riivolution. The next time only what changed is copied"); egui::Popup::menu(&b).show(|ui| { let l = share::cards(); if l.is_empty() { note(ui, "No memory card is plugged in."); }
                for c in l { if ui.add_enabled(c.fits, egui::Button::new(format!("{}  {}   {} MB free{}", c.at.display(), c.name, c.free >> 20, if c.fits { "" } else { "   (a Wii needs FAT32)" }))).clicked() { onto = Some(c.at); ui.close(); } }
                if ui.button("Another folder…").on_hover_text("To copy it to the card yourself").clicked() { onto = rfd::FileDialog::new().pick_folder(); ui.close(); } }); }
            ui.add_space(8.); let c = &mut self.changes; let mut n: HashMap<Kind, usize> = HashMap::new(); for x in &c.all { *n.entry(x.kind).or_default() += 1; }
            if item(ui, ic::STACK, q.accent, "Everything", &c.all.len().to_string(), c.kind.is_none()).clicked() { c.kind = None; } for k in Kind::ALL { let m = n.get(&k).copied().unwrap_or(0); if (m > 0 || k == Kind::Colour) && item(ui, sign(k), q.accent, k.name(), &m.to_string(), c.kind == Some(k)).clicked() { c.kind = Some(k); c.sel = None; } }
            for n in &c.notes { ui.add_space(6.); note(ui, n.clone()); }
        });
        if let Some(zip) = bring { _ = zip; if let Some(f) = pick_mod() { self.open_mod(&ctx, f); } } if give { self.pack_mod(&ctx); } if let Some(to) = onto { self.to_card(&ctx, to); }
        egui::Panel::right("change side").default_size(430.).size_range(320.0..=900.0).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.change_side(ui, &ctx)));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back).inner_margin(14)).show(ui, |ui| self.change_list(ui, &ctx));
    }
    fn change_list(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p(); let busy = if let Some(j) = &self.changes.open { Some((j.name.clone(), true)) } else if let Some(j) = &self.changes.pack { Some((j.name.clone(), true)) } else if let Some(j) = &self.changes.card { Some((j.name.clone(), true)) } else if self.changes.job.is_some() && self.changes.all.is_empty() { Some(("Comparing with the game".into(), false)) } else { None };
        if let Some((n, steps)) = busy { ctx.request_repaint_after(std::time::Duration::from_millis(60)); let (a, b, w) = if steps { let s = &self.changes.steps; (s.done.load(Relaxed), s.all.load(Relaxed), s.what.lock().unwrap().clone()) } else { let s = &self.changes.at; (s.done.load(Relaxed), s.all.load(Relaxed), String::new()) };
            let r = ui.available_rect_before_wrap(); ui.painter().text(r.center() - vec2(0., 30.), Align2::CENTER_CENTER, if w.is_empty() { n } else { format!("{n}. {w}") }, bold(18.), q.text); let bar = Rect::from_center_size(r.center() + vec2(0., 6.), vec2(320., 8.)); ui.painter().rect_filled(bar, 4., q.raised); let k = if b == 0 { 0. } else { a as f32 / b as f32 }; ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(320. * k, 8.)), 4., q.accent); return; }
        if self.cups.open.is_none() || self.changes.all.is_empty() { let r = ui.available_rect_before_wrap(); ui.painter().text(r.center() - vec2(0., 14.), Align2::CENTER_CENTER, if self.cups.open.is_none() { "Open a finished mod, or make a distribution" } else { "Nothing is different from the game yet" }, bold(20.), q.text); ui.painter().text(r.center() + vec2(0., 14.), Align2::CENTER_CENTER, "Drop somebody's mod here (a .zip or a folder) to see everything it does", body(14.), q.dim); return; }
        let c = &mut self.changes; ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut c.find).hint_text(format!("{}  Find", ic::MAGNIFYING_GLASS)).desired_width(260.)); if c.job.is_some() { ui.spinner(); } if !c.marks.is_empty() { ui.label(dim(format!("{} chosen", c.marks.len()))); if ui.button("None").clicked() { c.marks.clear(); } } });
        ui.add_space(8.); let f = c.find.to_lowercase(); let l: Vec<usize> = c.all.iter().enumerate().filter(|(_, x)| c.kind.is_none_or(|k| k == x.kind) && (f.is_empty() || format!("{} {} {} {}", x.name, x.note, x.before, x.after).to_lowercase().contains(&f))).map(|x| x.0).collect();
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::A)) && !ctx.text_edit_focused() { c.marks = l.iter().map(|i| c.all[*i].key()).collect(); }
        if l.is_empty() { note(ui, "Nothing here."); return; } let cards = l.iter().any(|i| c.all[*i].kind.has_picture()); let (high, room) = if cards { (168., 330f32) } else { (58., f32::INFINITY) }; let cols = ((ui.available_width() / room) as usize).max(1); let wide_ = (ui.available_width() - 10. * (cols as f32 - 1.) - 12.) / cols as f32;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, high, l.len().div_ceil(cols), |ui, rows| for r in rows { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 10.; for i in l.iter().skip(r * cols).take(cols) { let x = self.changes.all[*i].clone(); self.card(ui, ctx, &x, vec2(wide_, high - 10.)); } }); });
    }
    fn card(&mut self, ui: &mut Ui, ctx: &egui::Context, c: &Change, size: egui::Vec2) {
        let q = p(); let (r, resp) = ui.allocate_exact_size(size, Sense::click()); if !ui.is_rect_visible(r) { return; } let key = c.key(); let on = self.changes.sel.as_ref() == Some(&key); let marked = self.changes.marks.contains(&key); let w = ui.painter().with_clip_rect(r);
        w.rect_filled(r, 10., if on || resp.hovered() { q.raised } else { q.panel }); let line = |s: &str, n: usize| { let s = s.replace('\n', " "); if s.chars().count() > n { format!("{}…", s.chars().take(n).collect::<String>()) } else { s } };
        if c.kind.has_picture() {
            let half = vec2((size.x - 18.) / 2., size.y - 48.); for after in [false, true] { let b = Rect::from_min_size(r.min + vec2(6. + if after { half.x + 6. } else { 0. }, 6.), half); ui.painter().rect_filled(b, 6., q.back);
                match self.drawn(ctx, c, after, false) { Some(Ok(t)) => { let k = (b.width() / t.resolution_vec2().x).min(b.height() / t.resolution_vec2().y); w.image(t.id(), Rect::from_center_size(b.center(), t.resolution_vec2() * k), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE); } Some(Err(_)) => { w.text(b.center(), Align2::CENTER_CENTER, if after { "gone" } else { "new" }, body(13.), q.dim); } None => { w.text(b.center(), Align2::CENTER_CENTER, "…", body(16.), q.dim); } } }
            w.text(r.left_bottom() + vec2(10., -32.), Align2::LEFT_TOP, line(&c.name, 40), bold(13.5), q.text); w.text(r.left_bottom() + vec2(10., -16.), Align2::LEFT_TOP, line(if c.note.is_empty() { c.kind.name() } else { &c.note }, 52), body(11.5), q.dim);
        } else {
            w.text(r.min + vec2(14., 8.), Align2::LEFT_TOP, line(&c.name, 90), bold(14.), q.text); let plain = mkw_formats::bmg::plain; let t = if c.before.is_empty() && c.after.is_empty() { if c.note.is_empty() { c.kind.name().into() } else { c.note.clone() } } else if c.kind == Kind::Colour { String::new() } else { format!("{}  →  {}", line(&plain(&c.before), 60), line(&plain(&c.after), 60)) }; w.text(r.min + vec2(14., 28.), Align2::LEFT_TOP, line(&t, 140), body(12.5), q.dim);
            if c.kind == Kind::Colour { for (k, s) in [&c.before, &c.after].into_iter().enumerate() { for (i, h) in s.split(' ').enumerate() { if let Ok(v) = Color32::from_hex(h) { w.rect_filled(Rect::from_min_size(r.min + vec2(14. + k as f32 * 90. + i as f32 * 24., 28.), vec2(20., 12.)), 3., v.to_opaque()); } } } }
        }
        if marked { w.rect_stroke(r.shrink(1.), 10., Stroke::new(2., q.accent), StrokeKind::Inside); w.text(r.right_top() + vec2(-10., 8.), Align2::RIGHT_TOP, ic::CHECK_CIRCLE, fill(18.), q.accent); } else if on { w.rect_stroke(r.shrink(1.), 10., Stroke::new(1.5, q.dim), StrokeKind::Inside); }
        if resp.double_clicked() { self.edit_change(ctx, c); } else if resp.clicked() { let x = &mut self.changes; if ctx.input(|i| i.modifiers.command || i.modifiers.shift) { if x.marks.is_empty() && let Some(s) = x.sel.clone() { x.marks.insert(s); } if !x.marks.remove(&key) { x.marks.insert(key.clone()); } } else { x.marks.clear(); } x.sel = Some(key); x.words = None; x.wipe = 0.5; }
        resp.on_hover_text("Double click to change it. Ctrl and click to choose several");
    }
    fn change_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p(); let marked: Vec<Change> = self.changes.all.iter().filter(|c| self.changes.marks.contains(&c.key())).cloned().collect();
        if marked.len() > 1 { title(ui, &format!("{} things", marked.len())); if wide(ui, &format!("{}  Back to the game's own", ic::ARROW_COUNTER_CLOCKWISE)).clicked() { return self.put_back(ctx, &marked); } if marked.iter().any(|c| c.kind == Kind::Picture) { self.tints(ui, ctx, &marked); } return; }
        let Some(c) = self.changes.sel.clone().and_then(|s| self.changes.all.iter().find(|c| c.key() == s).cloned()) else {
            if self.changes.kind == Some(Kind::Colour) { return self.colours(ui, ctx); } title(ui, "Nothing chosen"); note(ui, "Pick something to see it large, next to how the game has it. Hold Ctrl to pick several, Ctrl A for all that are shown."); return };
        title(ui, &c.name); note(ui, if c.note.is_empty() { c.kind.name().to_owned() } else { format!("{}, {}", c.kind.name(), c.note) }); ui.add_space(6.);
        if c.kind == Kind::Colour { return self.colours(ui, ctx); }
        if c.kind.has_picture() {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ui.available_width() * 0.75), Sense::click_and_drag()); ui.painter().rect_filled(r, 10., q.back); let (a, b) = (self.drawn(ctx, &c, false, true), self.drawn(ctx, &c, true, true)); let x = r.left() + r.width() * self.changes.wipe;
            // one picture over the other, with an edge that can be pulled
            for (t, clip, u) in [(&a, Rect::from_min_max(r.min, pos2(x, r.max.y)), (0., self.changes.wipe)), (&b, Rect::from_min_max(pos2(x, r.min.y), r.max), (self.changes.wipe, 1.))] { match t { Some(Ok(t)) => { ui.painter().image(t.id(), clip, Rect::from_min_max(pos2(u.0, 0.), pos2(u.1, 1.)), Color32::WHITE); } Some(Err(e)) => { ui.painter().with_clip_rect(clip).text(clip.center(), Align2::CENTER_CENTER, e, body(12.), q.dim); } None => { ui.painter().text(clip.center(), Align2::CENTER_CENTER, "Drawing", body(13.), q.dim); } } }
            ui.painter().vline(x, r.y_range(), Stroke::new(2., Color32::WHITE)); ui.painter().circle(pos2(x, r.center().y), 11., Color32::WHITE, Stroke::NONE); ui.painter().text(pos2(x, r.center().y), Align2::CENTER_CENTER, ic::ARROWS_HORIZONTAL, body(14.), Color32::BLACK); for (s, at, al) in [("Before", r.left_top() + vec2(10., 8.), Align2::LEFT_TOP), ("After", r.right_top() + vec2(-10., 8.), Align2::RIGHT_TOP)] { ui.painter().text(at, al, s, bold(12.5), Color32::WHITE); }
            if (resp.dragged() || resp.clicked()) && let Some(m) = resp.interact_pointer_pos() { self.changes.wipe = ((m.x - r.left()) / r.width()).clamp(0., 1.); }
            if matches!(c.kind, Kind::Character | Kind::Vehicle | Kind::Item) { let mut y = self.changes.yaw; let s = slide(ui, "Turn", &mut y, -3.14..=3.14, ""); self.changes.yaw = y; if s.drag_stopped() || s.lost_focus() || s.clicked() { let k = c.key(); self.changes.pics.retain(|w, _| !(w.0 == k && w.2)); self.changes.waiting.retain(|w| w.0 != k); } }
            ui.add_space(6.);
        }
        if c.kind == Kind::Text { let part = c.places[0].1.clone(); head(ui, "Before"); ui.label(mkw_formats::bmg::plain(&c.before)); head(ui, "After"); let w = self.changes.words.get_or_insert((part.clone(), c.after.clone())); let e = ui.add(egui::TextEdit::multiline(&mut w.1).desired_rows(3).desired_width(f32::INFINITY)); if e.lost_focus() && w.1 != c.after { let t = w.1.clone(); if let Some((_, d)) = &self.cups.open { let mut d = d.clone(); d.words.insert(part, t); self.settle(ctx, vec![], d); } } }
        else if !c.before.is_empty() || !c.after.is_empty() { value(ui, "Before", c.before.clone()); value(ui, "After", c.after.clone()); }
        let number = c.places[0].1.starts_with('=');
        if matches!(c.kind, Kind::Song | Kind::Sound) && !number || c.kind == Kind::Video && loud(&self.file_source(&c.places[0].0).0) { ui.horizontal(|ui| { for (i, w) in ["Hear the game's", "Hear yours"].into_iter().enumerate() { if ui.button(format!("{}  {w}", ic::PLAY)).clicked() { self.hear_change(ctx, &c, i == 1); } } if self.sounds.speaker.playing() && ui.button(ic::STOP).clicked() { self.sounds.speaker.stop(); } }); if let Some(e) = &self.sounds.bad { note(ui, e.clone()); } }
        ui.add_space(6.); if !matches!(c.kind, Kind::Code | Kind::Other) && primary(ui, &format!("{}  Change it", ic::PENCIL_SIMPLE)).clicked() { self.edit_change(ctx, &c); }
        if matches!(c.kind, Kind::Picture | Kind::Song | Kind::Sound) && !number && wide(ui, &format!("{}  Use another {}", ic::SWAP, if c.kind == Kind::Picture { "picture" } else { "sound" })).on_hover_text("Everywhere it's used").clicked() { self.use_another(ctx, &c); }
        if wide(ui, &format!("{}  Back to the game's own", ic::ARROW_COUNTER_CLOCKWISE)).clicked() { return self.put_back(ctx, std::slice::from_ref(&c)); }
        if c.kind == Kind::Picture { self.tints(ui, ctx, std::slice::from_ref(&c)); }
        egui::CollapsingHeader::new(format!("Where it is ({})", c.files())).id_salt("places").show(ui, |ui| { for (at, p) in c.places.iter().take(60) { note(ui, if p.is_empty() { at.clone() } else { format!("{at}: {p}") }); } if c.places.len() > 60 { note(ui, format!("and {} more", c.places.len() - 60)); } });
    }
    fn tints(&mut self, ui: &mut Ui, ctx: &egui::Context, l: &[Change]) {
        head(ui, if l.len() > 1 { "Colour all pictures at once" } else { "Colour" }); let t = &mut self.changes.tint; slide(ui, "Turn", &mut t[0], -0.5..=0.5, ""); slide(ui, "Strength", &mut t[1], -1.0..=1.0, ""); slide(ui, "Light", &mut t[2], -1.0..=1.0, ""); let t = *t;
        if ui.add_enabled(t != [0.; 3], egui::Button::new("Colour them")).clicked() { self.paint_all(ctx, l, &|mut i| { crate::files::recolour(&mut i, t); i }); self.changes.tint = [0.; 3]; }
    }
    /// The colours that mark players in menus.
    fn colours(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        title(ui, "Colours of players"); note(ui, "The game marks what each player has chosen with these: a shine that goes from the first colour to the second, and a glow around it."); let Some(own) = self.changes.own.or_else(|| dist::colours_of(&self.set.game)) else { note(ui, "The game's code couldn't be read."); return }; self.changes.own = Some(own); if self.cups.open.is_none() { self.new_dist("My Distribution"); } let Some((_, d)) = &mut self.cups.open else { return }; let mut now = d.colours(&own); let mut hit = false;
        for s in 0..6 { head(ui, COLOUR_OF[s]); ui.horizontal(|ui| { for i in 0..3 { let mut c = Color32::from_rgb(now[s][i][0], now[s][i][1], now[s][i][2]); if ui.color_edit_button_srgba(&mut c).on_hover_text(["First", "Second", "Glow"][i]).changed() { now[s][i] = [c.r(), c.g(), c.b(), now[s][i][3]]; d.set_colour(&own, s, i, now[s][i]); hit = true; } } if now[s] != own[s] && ui.button(ic::ARROW_COUNTER_CLOCKWISE).on_hover_text("The game's own").clicked() { for i in 0..3 { d.set_colour(&own, s, i, own[s][i]); } hit = true; } }); }
        self.changes.hold |= hit; if self.changes.hold && !ctx.input(|i| i.pointer.any_down()) { self.changes.hold = false; if let Some((p, d)) = &self.cups.open && let Err(e) = d.save(p) { self.say(ctx, e); } }
    }
}
/// A .zip, or any file of the folder a mod is in.
fn pick_mod() -> Option<PathBuf> { let f = rfd::FileDialog::new().set_title("A mod's .zip, or a file in its folder").add_filter("Mods", &["zip", "xml", "json", "bin"]).pick_file()?; if share::is_package(&f) { return Some(f); } f.ancestors().skip(1).take(2).find(|d| share::is_mod(d)).or(f.parent()).map(Into::into) }
/// Whether a video has sound: its head says how much of it there is.
fn loud(at: &std::path::Path) -> bool { let mut b = [0; 16]; std::fs::File::open(at).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b)).is_ok() && b[12..] != [0; 4] }
fn sign(k: Kind) -> &'static str { match k { Kind::Character => ic::USER, Kind::Vehicle => ic::MOTORCYCLE, Kind::Item => ic::CUBE, Kind::Course => ic::FLAG_CHECKERED, Kind::Screen => ic::BROWSERS, Kind::Picture => ic::IMAGE, Kind::Letters => ic::TEXT_AA, Kind::Text => ic::TEXT_T, Kind::Song => ic::MUSIC_NOTES, Kind::Sound => ic::SPEAKER_HIGH, Kind::Video => ic::FILM_STRIP, Kind::Rule => ic::SLIDERS_HORIZONTAL, Kind::Colour => ic::PALETTE, Kind::Code => ic::CODE, Kind::Other => ic::FILE } }
