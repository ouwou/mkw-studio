//! The Distributions page: cups of any size, their tracks, and what each track uses.
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use egui::{Align2, Rect, RichText, Sense, Ui, pos2, vec2};

use crate::dist::{self, Cup, Dist, Entry, Progress, Start};
use crate::jobs::{Job, finished};
use crate::library::picture_name;
use crate::packs::Track;
use crate::play::choose;
use crate::theme::{icon as ic, *};
use crate::{App, Page};

#[derive(Default)]
pub struct Cups {
    pub open: Option<(PathBuf, Dist)>,
    /// How it was at the last change, for undo and for knowing when to save.
    last: Dist,
    undo: Vec<Dist>, redo: Vec<Dist>,
    pub cup: usize,
    pub sel: Option<usize>,
    pub list: Vec<PathBuf>,
    looked: bool,
    per_cup: u32,
    new_tag: String,
    job: Option<Job<Result<dist::Built, String>>>,
    at: Arc<Progress>,
    launch: bool,
    left_out: Vec<String>,
    mod_files: std::collections::HashMap<PathBuf, usize>,
    disc: std::collections::BTreeMap<String, String>,
}
/// A remake of a course from another Mario Kart.
pub fn is_retro(n: &str) -> bool { ["SNES ", "N64 ", "GBA ", "GCN ", "DS ", "3DS ", "Wii U ", "MK8 ", "MK7 ", "MKT ", "Tour ", "GP ", "DX "].iter().any(|x| n.starts_with(x)) }
pub fn entry(t: &Track, tags: Vec<String>) -> Entry { Entry { file: t.path.clone(), name: without_version(&t.name).join(" "), by: t.by.clone(), tags, slot: t.slot.unwrap_or(dist::AUTO), ..Default::default() } }

impl Cups {
    /// This is what the file on disk says now.
    pub fn is_saved(&mut self, d: Dist) { self.last = d; }
}
impl App {
    fn dist_folder(&self) -> PathBuf { self.set.library.join("distributions") }
    pub fn dists_changed(&mut self) { self.cups.looked = false; }
    pub fn look_for_dists(&mut self) {
        if self.cups.looked { return; }
        self.cups.looked = true;
        self.cups.list = std::fs::read_dir(self.dist_folder()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
        self.cups.list.sort();
        if self.cups.open.is_none() && let Some(p) = self.set.dist.clone().filter(|p| self.cups.list.contains(p)).or(self.cups.list.first().cloned()) { self.open_dist(p); }
    }
    pub fn open_dist(&mut self, p: PathBuf) {
        match Dist::load(&p) {
            Ok(d) => { self.set.dist = Some(p.clone()); _ = self.set.save(); self.cups.last = d.clone(); self.cups.open = Some((p, d)); (self.cups.cup, self.cups.sel) = (0, None); self.cups.undo.clear(); self.cups.redo.clear(); }
            Err(e) => self.cups.left_out = vec![e],
        }
    }
    /// An assistant or another window saved the open distribution: takes that over, unless something here isn't saved yet.
    pub fn dist_from_outside(&mut self) -> bool {
        let Some((p, d)) = &self.cups.open else { return false }; if *d != self.cups.last { return false; }
        let Ok(new) = Dist::load(p) else { return false }; if new == *d { return false; }
        self.cups.undo.push(std::mem::replace(&mut self.cups.last, new.clone())); self.cups.open.as_mut().unwrap().1 = new; true
    }
    pub fn new_dist(&mut self, name: &str) {
        let mut n = name.to_owned();
        let mut i = 2;
        while self.dist_folder().join(format!("{}.json", dist::folder(&n))).exists() { n = format!("{name} {i}"); i += 1; }
        let p = self.dist_folder().join(format!("{}.json", dist::folder(&n)));
        let d = Dist { name: n, cups: vec![Cup { name: "First Cup".into(), tracks: vec![] }], ..Default::default() };
        if d.save(&p).is_ok() { self.dists_changed(); self.look_for_dists(); self.open_dist(p); }
    }
    /// Puts tracks from the library into the open cup, or into new cups of a set size.
    pub fn add_tracks(&mut self, ctx: &egui::Context, tracks: &[Track], per_cup: Option<usize>) {
        self.look_for_dists();
        if self.cups.open.is_none() { self.new_dist("My Distribution"); }
        self.tunes();
        let notes = &self.lib.notes.tags;
        let new: Vec<Entry> = tracks.iter().map(|t| Entry { music: crate::songs::for_track(&self.sounds.all, &t.name), ..entry(t, notes.get(&t.name).into_iter().flatten().cloned().collect()) }).collect();
        let n = new.len();
        let Some((_, d)) = &mut self.cups.open else { return };
        match per_cup {
            Some(k) => {
                d.cups.retain(|c| !c.tracks.is_empty());
                let from = d.cups.len();
                d.cups.extend(new.chunks(k.max(1)).enumerate().map(|(i, c)| Cup { name: format!("Cup {}", from + i + 1), tracks: c.to_vec() }));
                self.cups.cup = from;
            }
            None => {
                if d.cups.is_empty() { d.cups.push(Cup { name: "First Cup".into(), tracks: vec![] }); }
                let c = self.cups.cup.min(d.cups.len() - 1);
                d.cups[c].tracks.extend(new);
            }
        }
        self.cups.sel = None;
        self.page = Page::Cups;
        self.say(ctx, format!("Added {n} tracks"));
    }
    /// Saves by itself after each change, and remembers the step for undo.
    fn keep_dist(&mut self, ctx: &egui::Context) {
        let Some((p, d)) = &self.cups.open else { return };
        if ctx.input(|i| i.pointer.any_down()) || *d == self.cups.last { return; }
        if let Err(e) = d.save(p) { return self.say(ctx, e); }
        let d = d.clone();
        // typing a name is one step, not one per letter
        let typing = ctx.text_edit_focused() && self.cups.undo.last().is_some_and(|u| u.count() == d.count() && u.cups.len() == d.cups.len());
        let old = std::mem::replace(&mut self.cups.last, d);
        if !typing { self.cups.undo.push(old); }
        self.cups.redo.clear();
        if self.cups.undo.len() > 100 { self.cups.undo.remove(0); }
    }
    pub fn step_dist(&mut self, back: bool) {
        let Some((p, d)) = &mut self.cups.open else { return };
        let (from, to) = if back { (&mut self.cups.undo, &mut self.cups.redo) } else { (&mut self.cups.redo, &mut self.cups.undo) };
        if let Some(x) = from.pop() { to.push(std::mem::replace(d, x.clone())); self.cups.last = x; _ = d.save(p); self.cups.sel = None; }
    }
    pub fn can_step_dist(&self, back: bool) -> bool { !if back { &self.cups.undo } else { &self.cups.redo }.is_empty() }
    pub fn build_dist(&mut self, ctx: &egui::Context, launch: bool) {
        if self.cups.job.is_some() { return; }
        self.keep_shared(ctx);
        let Some((_, d)) = self.cups.open.clone() else { return self.say(ctx, "Make a distribution first") };
        let (game, pics, o) = (self.set.game.clone(), self.set.library.join("previews"), self.set.play.clone());
        let out = std::path::absolute(self.set.output.join(dist::folder(&d.name))).unwrap_or_default();
        self.game.stop();
        self.cups.at = Arc::new(Progress::default());
        self.cups.launch = launch;
        let at = self.cups.at.clone();
        self.cups.job = Some(Job::start(ctx, "Building", move || dist::build(&d, &game, &pics, &out, &o, &at)));
    }
    pub fn building(&self) -> Option<String> {
        self.cups.job.as_ref()?;
        let a = &self.cups.at;
        Some(format!("{} {} / {}", a.what.lock().unwrap(), a.done.load(Relaxed), a.all.load(Relaxed)))
    }
    pub fn poll_build(&mut self, ctx: &egui::Context) {
        if self.cups.job.is_some() { ctx.request_repaint_after(std::time::Duration::from_millis(100)); }
        let Some(r) = finished(&mut self.cups.job) else { return };
        match r {
            Ok(b) => {
                self.cups.left_out = b.left_out;
                let extra = if self.cups.left_out.is_empty() { String::new() } else { format!(". {} couldn't be used", self.cups.left_out.len()) };
                if self.cups.launch { self.start_dolphin(ctx, &b.start); self.say(ctx, format!("Starting {} tracks in Dolphin{extra}", b.tracks)); }
                else { self.say(ctx, format!("Built {} tracks in {}{extra}", b.tracks, b.start.parent().unwrap().display())); }
            }
            Err(e) => self.say(ctx, e),
        }
    }
    pub fn cups_page(&mut self, ui: &mut Ui) {
        let q = p();
        let ctx = ui.ctx().clone();
        self.look_for_dists();
        let mut go = None;
        egui::Panel::left("cups").default_size(290.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
            let now = self.cups.open.as_ref().map(|o| o.1.name.clone()).unwrap_or_default();
            let mut make = false;
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("dists").width(ui.available_width() - 44.).selected_text(RichText::new(if now.is_empty() { "No distribution yet" } else { &now }).font(bold(15.))).show_ui(ui, |ui| {
                    for p in &self.cups.list { if ui.selectable_label(self.cups.open.as_ref().is_some_and(|o| &o.0 == p), crate::library::label(p)).clicked() { go = Some(p.clone()); } }
                });
                make = tool(ui, ic::PLUS, false, "New distribution").clicked();
            });
            if make { self.new_dist("My Distribution"); }
            egui::Panel::bottom("finished mods").show_separator_line(false).frame(egui::Frame::new()).show(ui, |ui| self.mods_list(ui));
            let Some((_, d)) = &mut self.cups.open else { note(ui, "A distribution is your own version of the game: any number of tracks, in cups of any size."); return };
            note(ui, format!("{} tracks in {} cups", d.count(), d.cups.len()));
            ui.add_space(6.);
            if wide(ui, &format!("{}  New cup", ic::PLUS)).clicked() { d.cups.push(Cup { name: format!("Cup {}", d.cups.len() + 1), tracks: vec![] }); self.cups.cup = d.cups.len() - 1; self.cups.sel = None; }
            ui.add_space(6.);
            let (mut swap, mut gone) = (None, None);
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 30., d.cups.len(), |ui, rows| for i in rows {
                let c = &d.cups[i];
                let r = item(ui, ic::TROPHY, q.accent, &c.name, &c.tracks.len().to_string(), i == self.cups.cup);
                let r = r.interact(Sense::click_and_drag());
                if r.clicked() { self.cups.cup = i; self.cups.sel = None; }
                r.dnd_set_drag_payload(("cup", i));
                if let Some(from) = r.dnd_release_payload::<(&str, usize)>() {
                    if from.0 == "cup" { swap = Some((from.1, i)); } else { gone = Some((from.1, i)); }
                } else if r.dnd_hover_payload::<(&str, usize)>().is_some() { ui.painter().hline(r.rect.x_range(), r.rect.top(), egui::Stroke::new(2., q.accent)); }
                r.on_hover_text("Drag to change the order. Drop a track here to move it into this cup");
            });
            if let Some((a, b)) = swap { let c = d.cups.remove(a); d.cups.insert(b.min(d.cups.len()), c); self.cups.cup = b; }
            if let Some((t, to)) = gone { let cup = self.cups.cup; if to != cup && t < d.cups[cup].tracks.len() { let e = d.cups[cup].tracks.remove(t); d.cups[to].tracks.push(e); self.cups.sel = None; } }
        });
        if let Some(p) = go { self.open_dist(p); }
        egui::Panel::right("entry").default_size(340.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.cups_side(ui, &ctx));
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back).inner_margin(14)).show(ui, |ui| self.cup_tracks(ui));
        self.keep_dist(&ctx);
    }
    fn cup_tracks(&mut self, ui: &mut Ui) {
        let q = p();
        let root = self.set.library.clone();
        let Some((_, d)) = &mut self.cups.open else { ui.add_space(80.); ui.vertical_centered(|ui| { title(ui, "Make your own Mario Kart"); note(ui, "Press + to start a distribution, then add tracks from the library."); }); return };
        self.cups.cup = self.cups.cup.min(d.cups.len().saturating_sub(1));
        let k = self.cups.cup;
        if d.cups.is_empty() { return; }
        let mut library = false;
        let mut drop_cup = false;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut d.cups[k].name).font(black(20.)).desired_width(320.)).on_hover_text("The cup's name in the game");
            ui.label(dim(format!("{} tracks", d.cups[k].tracks.len())));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                drop_cup = tool(ui, ic::TRASH, false, "Remove this cup and its tracks from the distribution. The files stay").clicked();
                library = ui.button(format!("{}  Add tracks", ic::PLUS)).on_hover_text("Pick them in the library, then press Add to cup").clicked();
            });
        });
        ui.add_space(8.);
        if drop_cup { d.cups.remove(k); self.cups.sel = None; return; }
        if library { self.page = Page::Library; return; }
        if d.cups[k].tracks.is_empty() { ui.add_space(60.); ui.vertical_centered(|ui| { title(ui, "This cup is empty"); note(ui, "Add tracks from the library. A cup can hold as many as you like."); }); return; }
        let mut moved = None;
        egui::ScrollArea::vertical().id_salt(k).auto_shrink(false).show_rows(ui, 66., d.cups[k].tracks.len(), |ui, rows| for i in rows {
            let t = &d.cups[k].tracks[i];
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 6., 66.), Sense::click_and_drag());
            let r = r.shrink2(vec2(0., 3.));
            let on = self.cups.sel == Some(i);
            ui.painter().rect_filled(r, 9., if on || resp.hovered() { q.hover } else { q.panel });
            let pic = Rect::from_min_size(r.min, vec2(r.height() * 16. / 9., r.height()));
            match self.lib.pic(&root.join("previews").join(picture_name(&t.file)), &t.file) { Some(x) => cover(ui, &x, pic, 9.), None => _ = ui.painter().text(pic.center(), Align2::CENTER_CENTER, ic::IMAGE, body(22.), q.dim) }
            let x = pic.right() + 14.;
            ui.painter().text(pos2(x, r.top() + 19.), Align2::LEFT_CENTER, format!("{}   {}", i + 1, t.name), bold(15.), q.text);
            ui.painter().text(pos2(x, r.top() + 41.), Align2::LEFT_CENTER, if t.by.is_empty() { dist::slot_name(t.slot).to_owned() } else { format!("{}   ·   {}", t.by, dist::slot_name(t.slot)) }, body(13.), q.dim);
            ui.painter().text(pos2(r.right() - 14., r.center().y), Align2::RIGHT_CENTER, t.tags.join("  "), body(13.), q.accent);
            if on { outline(ui, r, 9., 2., q.accent); }
            if resp.clicked() { self.cups.sel = Some(i); }
            resp.dnd_set_drag_payload(("track", i));
            if resp.dnd_hover_payload::<(&str, usize)>().is_some_and(|p| p.0 == "track") { ui.painter().hline(r.x_range(), r.top() - 3., egui::Stroke::new(2.5, q.accent)); }
            if let Some(p) = resp.dnd_release_payload::<(&str, usize)>() && p.0 == "track" { moved = Some((p.1, i)); }
        });
        if let Some((a, b)) = moved { let t = d.cups[k].tracks.remove(a); let b = if b > a { b - 1 } else { b }; d.cups[k].tracks.insert(b, t); self.cups.sel = Some(b); }
    }
    fn cups_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let k = self.cups.cup;
        let sel = self.cups.sel;
        let mut open = None;
        let mut hear = None;
        let mut race = None;
        let mut learn = false;
        if self.cups.open.is_none() { return; }
        let Some((path, d)) = &mut self.cups.open else { return };
        let before: u32 = d.cups.iter().take(k).map(|c| c.tracks.len() as u32).sum();
        if let Some(i) = sel && let Some(t) = d.cups.get_mut(k).and_then(|c| c.tracks.get_mut(i)) {
            title(ui, "Track");
            head(ui, "Name");
            ui.add(egui::TextEdit::singleline(&mut t.name).desired_width(f32::INFINITY));
            head(ui, "Made by");
            ui.add(egui::TextEdit::singleline(&mut t.by).desired_width(f32::INFINITY).hint_text("Separate names with commas"));
            head(ui, "Tags");
            let mut gone = None;
            ui.horizontal_wrapped(|ui| for (n, x) in t.tags.iter().enumerate() { if ui.button(format!("{x}  {}", ic::X)).on_hover_text("Remove this tag").clicked() { gone = Some(n); } });
            if let Some(n) = gone { t.tags.remove(n); }
            let e = ui.add(egui::TextEdit::singleline(&mut self.cups.new_tag).hint_text("New tag, then Enter").desired_width(f32::INFINITY));
            if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.cups.new_tag.trim().is_empty() { let x = std::mem::take(&mut self.cups.new_tag).trim().to_owned(); if !t.tags.contains(&x) { t.tags.push(x); } }
            head(ui, "In the race");
            let mut s = t.slot as u32;
            choose(ui, "Stands in for", "The course whose special rules and default music this track uses. Some objects only work on certain courses", &mut s, &mut std::iter::once(dist::AUTO as u32).chain(0..42).map(|i| (i, dist::slot_name(i as u8))));
            t.slot = s as u8;
            if more(ui, "What does this mean?") { learn = true; }
            ui.add_space(6.);
            if t.slot > 31 { switch(ui, "Battle for coins", &mut t.coins); }
            let mut l = t.laps as u32;
            row(ui, "Laps", |ui| { ui.add_sized(vec2(90., 26.), egui::DragValue::new(&mut l).range(0..=127).speed(0.05).custom_formatter(|v, _| if v < 1. { "As made".into() } else { format!("{v}") }).custom_parser(|s| s.parse().ok())).on_hover_text("How many laps to drive"); });
            t.laps = l as u8;
            row(ui, "Music", |ui| {
                if t.music.is_some() && ui.button(ic::X).on_hover_text("Use the course's own music").clicked() { t.music = None; }
                if ui.button(t.music.as_ref().map_or("The course's own".into(), |m| crate::library::label(m).chars().take(22).collect::<String>())).on_hover_text("Choose a song: mp3, ogg, flac, wav, m4a or brstm. The studio converts it").clicked()
                    && let Some(f) = rfd::FileDialog::new().add_filter("Sound", &["brstm", "mp3", "ogg", "flac", "wav", "m4a"]).pick_file() { t.music = Some(f); }
            });
            if let Some(m) = &t.music && wide(ui, &format!("{}  Hear the song", ic::PLAY)).clicked() { hear = Some(m.clone()); }
            ui.add_space(8.);
            if wide(ui, &format!("{}  Open in the editor", ic::PENCIL_SIMPLE)).clicked() { open = Some(t.file.clone()); }
            if wide(ui, &format!("{}  Race on it now", ic::MONITOR_PLAY)).on_hover_text("Inside the studio's window").clicked() { race = Some(t.clone()); }
            if wide(ui, &format!("{}  Start the game here", ic::MAP_PIN)).on_hover_text("Play begins right on this track").clicked() { d.start = Start::Track(before + i as u32); }
            if wide(ui, &format!("{}  Remove from cup", ic::TRASH)).clicked() { d.cups[k].tracks.remove(i); self.cups.sel = None; }
            note(ui, d.cups.get(k).and_then(|c| c.tracks.get(i)).map(|t| t.file.display().to_string()).unwrap_or_default());
            ui.separator();
        }
        title(ui, "Distribution");
        head(ui, "Name");
        ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(f32::INFINITY));
        head(ui, "Notes");
        ui.add(egui::TextEdit::multiline(&mut d.about).desired_width(f32::INFINITY).desired_rows(2));
        let mut s = match d.start { Start::Browser => 0, Start::Title => 1, Start::Track(_) => 2 };
        let old = s;
        choose(ui, "Play starts at", "Where the game goes as soon as it opens", &mut s, &mut [(0, "Track browser"), (1, "Title screen"), (2, "One track")].into_iter());
        if s != old { d.start = match s { 0 => Start::Browser, 1 => Start::Title, _ => Start::Track(before + sel.unwrap_or(0) as u32) }; }
        if let Start::Track(n) = d.start { note(ui, format!("Starts on {}", d.cups.iter().flat_map(|c| &c.tracks).nth(n as usize).map_or("the last track", |t| &t.name))); }
        let mut fast = !d.steady;
        if ui.checkbox(&mut fast, "Own songs speed up on the last lap").changed() { d.steady = !fast; }
        let mut fly = !d.no_opening; if ui.checkbox(&mut fly, "Races start with the flight over the track").on_hover_text("A track without a flight goes straight to the race. In the game, A skips it").changed() { d.no_opening = !fly; }
        head(ui, "Mods");
        note(ui, "A mod is a folder with changed game files: characters, karts, textures, menus or sounds. Files are matched by name, and a lower mod wins over a higher one.");
        let (mut gone, mut up) = (None, None);
        for (i, m) in d.mods.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                let mut on = !m.off;
                if ui.checkbox(&mut on, "").on_hover_text("Use this mod").changed() { m.off = !on; }
                ui.add(egui::TextEdit::singleline(&mut m.name).desired_width(ui.available_width() - 76.));
                if i > 0 && tool(ui, ic::ARROW_UP, false, "Move up").clicked() { up = Some(i); }
                if tool(ui, ic::TRASH, false, "Take this mod out. Its folder stays").clicked() { gone = Some(i); }
            }).response.on_hover_text(m.folder.display().to_string());
            let n = *self.cups.mod_files.entry(m.folder.clone()).or_insert_with(|| { if self.cups.disc.is_empty() { self.cups.disc = dist::disc_files(&self.set.game); } dist::mod_files(&m.folder, &self.cups.disc).len() });
            note(ui, if n == 0 { "No file in this folder matches one of the game's".into() } else { format!("Changes {n} of the game's files") });
        }
        if let Some(i) = gone { d.mods.remove(i); }
        if let Some(i) = up { d.mods.swap(i, i - 1); }
        if wide(ui, &format!("{}  Add a mod folder", ic::PUZZLE_PIECE)).clicked() && let Some(f) = rfd::FileDialog::new().pick_folder() { d.mods.push(dist::Mod { name: f.file_name().unwrap_or_default().to_string_lossy().into(), folder: f, off: false }); }
        let (a, b, fx) = (d.words.len(), d.songs.len(), d.effects.len() + d.sound_values.len());
        if a > 0 && wide(ui, &format!("{}  {a} changed texts", ic::TEXT_T)).clicked() { self.page = Page::Text; }
        if b > 0 && wide(ui, &format!("{}  {b} replaced songs", ic::MUSIC_NOTES)).clicked() { self.effects.on = false; self.page = Page::Sound; }
        if fx > 0 && wide(ui, &format!("{}  {fx} changed effects and voices", ic::WAVEFORM)).clicked() { self.effects.on = true; self.page = Page::Sound; }
        head(ui, "Arrange");
        if self.cups.per_cup == 0 { self.cups.per_cup = 4; }
        let mut n = self.cups.per_cup as f32;
        slide(ui, "Tracks per cup", &mut n, 1.0..=64.0, "n");
        self.cups.per_cup = n as u32;
        if wide(ui, "Share out all tracks again").on_hover_text("Puts every track into new cups of this size, in the order they are now").clicked() {
            let all: Vec<Entry> = d.cups.drain(..).flat_map(|c| c.tracks).collect();
            d.cups = all.chunks(self.cups.per_cup as usize).enumerate().map(|(i, c)| Cup { name: format!("Cup {}", i + 1), tracks: c.to_vec() }).collect();
            (self.cups.cup, self.cups.sel) = (0, None);
        }
        if wide(ui, "Remove repeated tracks").on_hover_text("Keeps the first of every name").clicked() {
            let mut seen = std::collections::HashSet::new();
            d.cups.iter_mut().for_each(|c| c.tracks.retain(|t| seen.insert(plain_name(&t.name))));
            d.cups.retain(|c| !c.tracks.is_empty());
            self.cups.sel = None;
        }
        ui.add_space(10.);
        let folder = self.set.output.join(dist::folder(&d.name));
        let path = path.clone();
        if primary(ui, &format!("{}  Build", ic::PACKAGE)).on_hover_text("Makes a folder with everything Dolphin or Riivolution needs").clicked() { self.build_dist(ctx, false); }
        if folder.join("start.json").is_file() && wide(ui, &format!("{}  Show the built folder", ic::FOLDER_OPEN)).clicked() { _ = std::process::Command::new("explorer").arg(&folder).spawn(); }
        note(ui, format!("Saved as you go in {}", path.display()));
        if !self.cups.left_out.is_empty() {
            head(ui, "Left out of the last build");
            for x in &self.cups.left_out { note(ui, x.clone()); }
        }
        if learn { self.guide("What \"Stands in for\" means"); }
        if let Some(m) = hear { self.page = Page::Sound; self.hear(ctx, &m, true); }
        if let Some(e) = race { self.race_live(ctx, crate::race::From::Entry(e), None); }
        if let Some(f) = open { self.open(ctx, &f); }
    }
}
/// A name without its version, for spotting the same track twice.
pub fn plain_name(n: &str) -> String { without_version(n).concat().chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }
pub fn without_version(n: &str) -> Vec<&str> {
    let words: Vec<&str> = n.split_whitespace().collect();
    let version = |w: &str| { let w = w.to_lowercase(); let r = w.trim_start_matches("beta").trim_start_matches("alpha").trim_start_matches("rc").trim_start_matches('v'); r.len() < w.len() && r.starts_with(|c: char| c.is_ascii_digit()) };
    let keep = words.iter().skip(1).position(|w| version(w)).map_or(words.len(), |i| i + 1);
    words[..keep].to_vec()
}
#[cfg(test)]
mod tests {
    #[test]
    fn versions_dont_matter() {
        assert_eq!(super::plain_name("Aquadrom Stage v3.3.mkd"), super::plain_name("Aquadrom Stage"));
        assert_eq!(super::plain_name("Abandoned Pier RC1"), super::plain_name("Abandoned  Pier"));
        assert_ne!(super::plain_name("SNES Mario Circuit 1"), super::plain_name("SNES Mario Circuit 2"));
    }
}
