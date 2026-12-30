//! The page for the cups of a finished Pulsar or LE-CODE mod.
use std::path::{Path, PathBuf};
use std::sync::{Arc, atomic::Ordering::Relaxed};

use egui::{Align2, Color32, Rect, RichText, Sense, Ui, pos2, vec2};
use mkw_formats::bmg::plain;
use mkw_models::tex::Image;

use crate::dist::{self, Progress};
use crate::jobs::{Job, finished};
use crate::library::picture_name;
use crate::modcups::{self, Cup, Done, Icon, Mod, Track};
use crate::play::choose;
use crate::theme::{icon as ic, *};
use crate::{App, Page};

#[derive(Default)]
pub struct ModPage {
    pub open: Option<Mod>,
    /// How it is on disk, and how it was at the last change.
    disk: Vec<Cup>, last: Vec<Cup>, undo: Vec<Vec<Cup>>, redo: Vec<Vec<Cup>>,
    pub cup: usize, pub sel: Option<usize>, find: String,
    icons: Vec<Option<egui::TextureHandle>>, new_icons: std::collections::HashMap<PathBuf, Option<egui::TextureHandle>>,
    loading: Option<Job<Result<(Mod, Vec<Option<Image>>), String>>>, job: Option<Job<Result<Done, String>>>, at: Arc<Progress>,
    kept: (PathBuf, u64), pub notes: Vec<String>, leave: bool,
}
fn picture(root: &Path, f: &Path) -> Option<Image> { let i = image::open(root.join("previews").join(picture_name(f))).ok()?.to_rgba8(); Some(Image { w: i.width(), h: i.height(), rgba: i.into_raw() }) }
fn texture(ctx: &egui::Context, i: &Image) -> egui::TextureHandle { ctx.load_texture("cup", egui::ColorImage::from_rgba_unmultiplied([i.w as usize, i.h as usize], &i.rgba), egui::TextureOptions::LINEAR) }

impl App {
    pub fn open_mod_cups(&mut self, ctx: &egui::Context, at: PathBuf) {
        if self.modpage.job.is_some() || self.modpage.loading.is_some() { return; }
        self.page = Page::Cups; self.modpage.loading = Some(Job::start(ctx, "Opening the mod", move || { let m = Mod::open(&at)?; let i = m.all_icons(); Ok((m, i)) }));
    }
    pub fn mod_changed(&self) -> bool { self.modpage.open.as_ref().is_some_and(|m| m.cups != self.modpage.disk) }
    pub fn step_mod(&mut self, back: bool) {
        let s = &mut self.modpage; let Some(m) = &mut s.open else { return }; let (from, to) = if back { (&mut s.undo, &mut s.redo) } else { (&mut s.redo, &mut s.undo) };
        if let Some(x) = from.pop() { to.push(std::mem::replace(&mut m.cups, x.clone())); s.last = x; s.sel = None; s.cup = s.cup.min(m.cups.len().saturating_sub(1)); }
    }
    pub fn can_step_mod(&self, back: bool) -> bool { !if back { &self.modpage.undo } else { &self.modpage.redo }.is_empty() }
    pub fn save_mod(&mut self, ctx: &egui::Context) {
        let Some(m) = self.modpage.open.clone() else { return }; if self.modpage.job.is_some() { return; } if let Some(e) = m.wrong() { return self.say(ctx, e); }
        self.game.stop(); self.modpage.at = Default::default(); let (at, root) = (self.modpage.at.clone(), self.set.library.clone()); self.modpage.job = Some(Job::start(ctx, "Saving the mod", move || m.save(&|f| picture(&root, f), &at)));
    }
    pub fn mod_busy(&self) -> Option<String> { if self.modpage.loading.is_some() { return Some("Opening the mod".into()); } self.modpage.job.as_ref()?; let a = &self.modpage.at; let n = a.all.load(Relaxed); let w = a.what.lock().unwrap().clone(); Some(if n > 0 { format!("{w} {} / {n}", a.done.load(Relaxed)) } else { w }) }
    pub fn poll_mod(&mut self, ctx: &egui::Context) {
        if self.modpage.loading.is_some() || self.modpage.job.is_some() { ctx.request_repaint_after(std::time::Duration::from_millis(100)); }
        match finished(&mut self.modpage.loading) {
            Some(Ok((m, icons))) => {
                self.set.mods.retain(|p| *p != m.root); self.set.mods.insert(0, m.root.clone()); self.set.mods.truncate(12); _ = self.set.save(); let s = &mut self.modpage; let again = s.open.as_ref().is_some_and(|o| o.root == m.root);
                (s.disk, s.last) = (m.cups.clone(), m.cups.clone()); s.undo.clear(); s.redo.clear(); s.icons = icons.iter().map(|i| i.as_ref().map(|i| texture(ctx, i))).collect(); s.new_icons.clear(); s.kept = modcups::kept_size(&m); if !again { (s.cup, s.sel) = (0, None); s.find.clear(); s.notes.clear(); } s.cup = s.cup.min(m.cups.len().saturating_sub(1)); s.sel = s.sel.filter(|_| again); s.open = Some(m);
            }
            Some(Err(e)) => self.say(ctx, e), None => {}
        }
        match finished(&mut self.modpage.job) {
            Some(Ok(d)) => { self.modpage.notes = d.notes; let root = self.modpage.open.as_ref().map(|m| m.root.clone()); self.say(ctx, format!("Saved into the mod: {} new, {} moved, {} taken out", d.added, d.moved, d.removed)); if let Some(r) = root { self.open_mod_cups(ctx, r); } }
            Some(Err(e)) => self.say(ctx, e), None => {}
        }
    }
    /// A list of mods for the bottom of the distributions page.
    pub fn mods_list(&mut self, ui: &mut Ui) {
        let mut go = None; head(ui, "Finished mods");
        for m in self.set.mods.iter().take(4) { let r = item(ui, ic::PUZZLE_PIECE, p().accent, &m.file_name().unwrap_or_default().to_string_lossy(), "", false); if r.on_hover_text(format!("Change the cups of this mod itself\n{}", m.display())).clicked() { go = Some(m.clone()); } }
        if wide(ui, &format!("{}  Open a Pulsar or LE-CODE mod", ic::FOLDER_OPEN)).on_hover_text("Its cups, tracks, names, songs and cup pictures can be changed right in the mod's own folder").clicked() && let Some(f) = rfd::FileDialog::new().pick_folder() { go = Some(f); }
        if let Some(f) = go { let ctx = ui.ctx().clone(); self.open_mod_cups(&ctx, f); }
    }
    pub fn mod_page(&mut self, ui: &mut Ui) {
        let q = p(); let ctx = ui.ctx().clone(); let busy = self.modpage.job.is_some() || self.modpage.loading.is_some(); let mut leave = false;
        egui::Panel::left("mod cups").default_size(290.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| { ui.add_enabled_ui(!busy, |ui| {
            let changed = self.mod_changed(); let s = &mut self.modpage; let Some(m) = &mut s.open else { return };
            ui.horizontal(|ui| { if tool(ui, ic::ARROW_LEFT, false, "Back to your distributions").clicked() { if changed && !s.leave { s.leave = true; } else { leave = true; } } ui.label(RichText::new(&m.name).font(bold(15.))); });
            if s.leave { note(ui, "There are changes that aren't saved into the mod."); ui.horizontal(|ui| { if ui.button("Leave without them").clicked() { leave = true; } if ui.button("Stay").clicked() { s.leave = false; } }); }
            note(ui, format!("{} mod  ·  {} cups of four", m.what(), m.cups.len())); ui.add_space(6.);
            if wide(ui, &format!("{}  New cup", ic::PLUS)).clicked() { if m.cups.len() >= m.most_cups() { s.notes = vec![format!("This kind of mod can have {} cups at most.", m.most_cups())]; } else { m.cups.push(Cup { name: format!("Cup {}", m.cups.len() + 1), ..Default::default() }); s.cup = m.cups.len() - 1; s.sel = None; s.find.clear(); } }
            ui.add(egui::TextEdit::singleline(&mut s.find).desired_width(f32::INFINITY).hint_text("Find a cup or a track")); ui.add_space(6.);
            let f = s.find.to_lowercase(); let hits: Vec<usize> = (0..m.cups.len()).filter(|i| f.is_empty() || plain(&m.cups[*i].name).to_lowercase().contains(&f) || m.cups[*i].tracks.iter().any(|t| plain(&t.name).to_lowercase().contains(&f) || plain(&t.by).to_lowercase().contains(&f))).collect(); let (mut swap, mut put) = (None, None);
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 40., hits.len(), |ui, rows| for i in rows.map(|r| hits[r]) {
                let c = &m.cups[i]; let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 6., 38.), Sense::click_and_drag()); let on = i == s.cup; ui.painter().rect_filled(r, 8., if on { q.hover } else if resp.hovered() { q.hover.gamma_multiply(0.6) } else { Color32::TRANSPARENT });
                let pic = Rect::from_min_size(r.min + vec2(6., 4.), vec2(30., 30.)); match cup_icon(&ctx, &s.icons, &mut s.new_icons, &c.icon) { Some(t) => cover(ui, &t, pic, 4.), None => _ = ui.painter().text(pic.center(), Align2::CENTER_CENTER, ic::TROPHY, body(20.), q.accent) }
                ui.painter().with_clip_rect(r).text(pos2(pic.right() + 10., r.center().y), Align2::LEFT_CENTER, format!("{}  {}", i + 1, plain(&c.name)), if on { bold(14.) } else { body(14.) }, q.text); if c.tracks.len() != 4 { ui.painter().text(pos2(r.right() - 10., r.center().y), Align2::RIGHT_CENTER, format!("{} of 4", c.tracks.len()), bold(12.), q.bad); }
                if resp.clicked() { s.cup = i; s.sel = None; } resp.dnd_set_drag_payload(("mod cup", i)); if resp.dnd_hover_payload::<(&str, usize)>().is_some() { ui.painter().hline(r.x_range(), r.top(), egui::Stroke::new(2., q.accent)); }
                if let Some(from) = resp.dnd_release_payload::<(&str, usize)>() { if from.0 == "mod cup" { swap = Some((from.1, i)); } else if from.0 == "mod track" { put = Some((from.1, i)); } }
            });
            if let Some((a, b)) = swap { let c = m.cups.remove(a); m.cups.insert(b.min(m.cups.len()), c); s.cup = b; } if let Some((t, to)) = put && to != s.cup && t < m.cups[s.cup].tracks.len() { let x = m.cups[s.cup].tracks.remove(t); m.cups[to].tracks.push(x); s.sel = None; }
        }); });
        if leave { self.modpage = Default::default(); return; }
        egui::Panel::right("mod track").default_size(340.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| { ui.add_enabled_ui(!busy, |ui| egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.mod_side(ui, &ctx))); });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back).inner_margin(14)).show(ui, |ui| { ui.add_enabled_ui(!busy, |ui| self.mod_tracks(ui, &ctx)); });
        // every change is a step that can be taken back
        let s = &mut self.modpage; let Some(m) = &s.open else { return }; if ctx.input(|i| i.pointer.any_down()) || m.cups == s.last { return; } let shape = |c: &[Cup]| c.iter().map(|c| c.tracks.len()).collect::<Vec<_>>();
        let typing = ctx.text_edit_focused() && s.undo.last().is_some_and(|u| shape(u) == shape(&m.cups)); let old = std::mem::replace(&mut s.last, m.cups.clone()); if !typing { s.undo.push(old); } s.redo.clear(); if s.undo.len() > 100 { s.undo.remove(0); }
    }
    fn mod_tracks(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p(); let root = self.set.library.clone(); let picked: Vec<crate::packs::Track> = self.lib.all.iter().filter(|t| self.lib.picked.contains(&t.path)).cloned().collect(); let s = &mut self.modpage; let Some(m) = &mut s.open else { return }; if m.cups.is_empty() { return; } s.cup = s.cup.min(m.cups.len() - 1); let k = s.cup; let (mut gone, mut add) = (false, vec![]);
        ui.horizontal(|ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(56., 56.), Sense::click()); match cup_icon(ctx, &s.icons, &mut s.new_icons, &m.cups[k].icon) { Some(t) => cover(ui, &t, r, 6.), None => { ui.painter().rect_filled(r, 8., q.panel); ui.painter().text(r.center(), Align2::CENTER_CENTER, ic::TROPHY, body(30.), q.accent); } } if resp.hovered() { outline(ui, r, 8., 2., q.accent); }
            let resp = resp.on_hover_text("The cup's picture. Click to choose another, right-click for more"); if resp.clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "bmp"]).pick_file() { m.cups[k].icon = Icon::New(f); }
            resp.context_menu(|ui| { if ui.button("Make it from the first track's picture").clicked() { m.cups[k].icon = Icon::Made; ui.close(); } });
            ui.vertical(|ui| { ui.add(egui::TextEdit::singleline(&mut m.cups[k].name).font(black(20.)).desired_width(320.)).on_hover_text("The cup's name in the game"); note(ui, format!("Cup {} of {}", k + 1, m.cups.len())); });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                gone = tool(ui, ic::TRASH, false, "Take this cup and its tracks out of the mod").clicked();
                if m.cups[k].tracks.len() < 4 { if ui.button(format!("{}  Add track files", ic::PLUS)).clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Tracks", &["szs", "wbz", "wu8", "wlz"]).pick_files() { add.extend(f.into_iter().map(|f| crate::packs::Track { name: crate::library::label(&f), path: f, by: String::new(), pack: 0, slot: None })); } if !picked.is_empty() && ui.button(format!("{}  Add {} picked in the library", ic::BOOKS, picked.len())).clicked() { add = picked.clone(); } }
            });
        });
        if gone { m.cups.remove(k); s.sel = None; return; }
        // what doesn't fit into this cup goes into new ones
        for t in add { let slot = t.slot.unwrap_or_else(|| slot_of(&t.path)); let x = Track { name: t.name, by: t.by, slot, music: Some(slot), file: Some(t.path), ..Default::default() }; if m.cups[s.cup].tracks.len() >= 4 { if m.cups.len() >= m.most_cups() { break; } m.cups.insert(s.cup + 1, Cup { name: format!("Cup {}", m.cups.len() + 1), ..Default::default() }); s.cup += 1; } let c = s.cup; m.cups[c].tracks.push(x); } let k = s.cup;
        ui.add_space(8.); let mut moved = None;
        if m.cups[k].tracks.is_empty() { ui.add_space(60.); ui.vertical_centered(|ui| { title(ui, "This cup is empty"); note(ui, "Add track files, drag tracks here from another cup, or pick some in the library first. Every cup of this kind of mod has four."); }); }
        for i in 0..m.cups[k].tracks.len() {
            let t = m.cups[k].tracks[i].clone(); let file = m.file(&t); let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 6., 88.), Sense::click_and_drag()); let r = r.shrink2(vec2(0., 3.)); let on = s.sel == Some(i); ui.painter().rect_filled(r, 9., if on || resp.hovered() { q.hover } else { q.panel });
            let pic = Rect::from_min_size(r.min, vec2(r.height() * 16. / 9., r.height())); match file.as_ref().filter(|f| f.is_file()).and_then(|f| self.lib.pic(&root.join("previews").join(picture_name(f)), f)) { Some(x) => cover(ui, &x, pic, 9.), None => _ = ui.painter().text(pic.center(), Align2::CENTER_CENTER, ic::IMAGE, body(24.), q.dim) }
            let x = pic.right() + 14.; let by = plain(&t.by).replace('\n', "  "); let others = m.others(&t); let paint = ui.painter().with_clip_rect(r);
            paint.text(pos2(x, r.top() + 22.), Align2::LEFT_CENTER, format!("{}   {}", i + 1, plain(&t.name)), bold(15.), q.text); paint.text(pos2(x, r.top() + 44.), Align2::LEFT_CENTER, if by.is_empty() { format!("Rules of {}", dist::slot_name(t.slot)) } else { by }, body(13.), q.dim);
            let song = if m.song(&t).is_some() { "its own song".to_owned() } else { t.music.map_or("the mod's own song".into(), |s| format!("song of {}", dist::slot_name(s))) }; paint.text(pos2(x, r.top() + 64.), Align2::LEFT_CENTER, format!("{}   ·   {song}{}", dist::slot_name(t.slot), if others > 0 { format!("   ·   or one of {others} others by chance") } else { String::new() }), body(13.), q.dim);
            if t.was.is_none() || t.file.is_some() { ui.painter().text(pos2(r.right() - 14., r.top() + 22.), Align2::RIGHT_CENTER, "new", bold(12.), q.accent); } else if file.is_none_or(|f| !f.is_file()) { ui.painter().text(pos2(r.right() - 14., r.top() + 22.), Align2::RIGHT_CENTER, "file missing", bold(12.), q.bad); }
            if on { outline(ui, r, 9., 2., q.accent); } if resp.clicked() { s.sel = Some(i); } resp.dnd_set_drag_payload(("mod track", i)); if resp.dnd_hover_payload::<(&str, usize)>().is_some_and(|p| p.0 == "mod track") { ui.painter().hline(r.x_range(), r.top() - 3., egui::Stroke::new(2.5, q.accent)); } if let Some(p) = resp.dnd_release_payload::<(&str, usize)>() && p.0 == "mod track" { moved = Some((p.1, i)); }
        }
        if let Some((a, b)) = moved { let l = &mut m.cups[k].tracks; if a < l.len() { let t = l.remove(a); let b = if b > a { b - 1 } else { b }.min(l.len()); l.insert(b, t); s.sel = Some(b); } }
    }
    fn mod_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let changed = self.mod_changed(); let s = &mut self.modpage; let Some(m) = &mut s.open else { return }; let k = s.cup; let (mut open, mut race, mut hear, mut save, mut start, mut back, mut make) = (None, None, None, false, false, false, false);
        if let Some(i) = s.sel && let Some(mut t) = m.cups.get(k).and_then(|c| c.tracks.get(i)).cloned() {
            title(ui, "Track"); head(ui, "Name"); ui.add(egui::TextEdit::singleline(&mut t.name).desired_width(f32::INFINITY)).on_hover_text("Codes in { } are colours. Leave them, or take them out for plain letters"); if m.has_authors() { head(ui, "Made by"); ui.add(egui::TextEdit::multiline(&mut t.by).desired_width(f32::INFINITY).desired_rows(2)); }
            head(ui, "In the race"); let mut l = t.slot as u32; choose(ui, "Stands in for", "The course whose special rules this track follows. Some objects only work on certain courses", &mut l, &mut (0..32).map(|i| (i, dist::slot_name(i as u8)))); t.slot = l as u8;
            let mut l = t.music.map_or(99, |m| m as u32); choose(ui, "Music of", "The course whose song plays", &mut l, &mut t.music.is_none().then_some((99, "The mod's own")).into_iter().chain((0..32).map(|i| (i, dist::slot_name(i as u8))))); t.music = (l < 32).then_some(l as u8);
            if m.has_authors() { row(ui, "Own song", |ui| { if t.song.is_some() && ui.button(ic::X).on_hover_text("Leave the song as it was").clicked() { t.song = None; } let now = m.song(&t); if ui.button(now.as_ref().map_or("Choose".into(), |f| crate::library::label(f).chars().take(22).collect::<String>())).on_hover_text("mp3, ogg, flac, wav, m4a or brstm. The studio converts it").clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Sound", &["brstm", "mp3", "ogg", "flac", "wav", "m4a"]).pick_file() { t.song = Some(f); } }); if let Some(f) = m.song(&t) && wide(ui, &format!("{}  Hear the song", ic::PLAY)).clicked() { hear = Some(f); } }
            ui.add_space(8.); let file = m.file(&t); let there = file.as_ref().is_some_and(|f| f.is_file()); let n = m.others(&t); if n > 0 { note(ui, format!("The game picks this track or one of {n} others by chance. They stay with it.")); }
            if there && wide(ui, &format!("{}  Open in the editor", ic::PENCIL_SIMPLE)).on_hover_text("Changes you save there go straight into the mod").clicked() { open = file.clone(); }
            if there && wide(ui, &format!("{}  Race on it now", ic::MONITOR_PLAY)).on_hover_text("Inside the studio's window").clicked() { race = Some(dist::Entry { file: file.clone().unwrap(), name: plain(&t.name), by: plain(&t.by), slot: t.slot, music: m.song(&t), ..Default::default() }); }
            if wide(ui, &format!("{}  Put another track in its place", ic::ARROWS_LEFT_RIGHT)).clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Tracks", &["szs", "wbz", "wu8", "wlz"]).pick_file() { t.file = Some(f); }
            let out = wide(ui, &format!("{}  Take it out of the cup", ic::TRASH)).clicked(); if let Some(f) = file { note(ui, f.display().to_string()); } if m.cups[k].tracks[i] != t { m.cups[k].tracks[i] = t; } if out { m.cups[k].tracks.remove(i); s.sel = None; } ui.separator();
        }
        title(ui, "Mod"); match m.wrong() { Some(e) if changed => { ui.label(RichText::new(e).color(p().bad)); } _ => note(ui, if changed { "Changes wait here until you save them into the mod." } else { "Everything here is as it is in the mod." }) } for x in &s.notes { note(ui, x.clone()); } ui.add_space(6.);
        ui.add_enabled_ui(changed && m.wrong().is_none(), |ui| save = primary(ui, &format!("{}  Save into the mod", ic::FLOPPY_DISK)).on_hover_text("Tracks, names, songs and pictures in the mod's folder are changed. What was there before is kept beside it").clicked());
        ui.add_enabled_ui(!changed, |ui| start = wide(ui, &format!("{}  Start the mod in Dolphin", ic::PLAY)).on_hover_text("The whole mod with its own menus").clicked()); make = wide(ui, &format!("{}  Make a distribution of it", ic::TROPHY)).on_hover_text("The same cups as a distribution of the studio, with cups of any size. The mod stays as it is").clicked() || make;
        if m.can_go_back() { back = wide(ui, &format!("{}  Take back the last save", ic::CLOCK_COUNTER_CLOCKWISE)).on_hover_text("Puts every file of the mod back to what it was before").clicked(); note(ui, format!("Earlier files take {} MB in {}. Delete that folder when you're happy with the mod.", s.kept.1 >> 20, s.kept.0.display())); }
        if wide(ui, &format!("{}  Show its folder", ic::FOLDER_OPEN)).clicked() { _ = std::process::Command::new("explorer").arg(&m.root).spawn(); }
        if save { self.save_mod(ctx); }
        if back && let Some(m) = &self.modpage.open { let r = m.root.clone(); match modcups::go_back(m) { Ok(()) => { self.say(ctx, "The mod is as it was before the last save"); self.open_mod_cups(ctx, r); } Err(e) => self.say(ctx, e) } }
        if start && let Some(m) = &self.modpage.open { let f = std::path::absolute(crate::settings::crash_file().with_file_name("start mod.json")).unwrap_or_default(); match m.starter(&self.set.game, &f) { Ok(()) => self.start_dolphin(ctx, &f), Err(e) => self.say(ctx, e) } }
        if make && let Some(m) = &self.modpage.open { let d = m.as_dist(); let n = d.count(); self.new_dist(&d.name.clone()); if let Some((p, x)) = &mut self.cups.open { let name = x.name.clone(); *x = dist::Dist { name, ..d }; _ = x.save(p); } self.modpage = Default::default(); self.say(ctx, format!("Made a distribution with {n} tracks")); }
        if let Some(m) = hear { self.page = Page::Sound; self.hear(ctx, &m, true); } if let Some(e) = race { self.race_live(ctx, crate::race::From::Entry(e), None); } if let Some(f) = open { self.open(ctx, &f); }
    }
}
fn slot_of(f: &Path) -> u8 { std::fs::read(f).ok().and_then(|b| mkw_formats::archive::Archive::parse(&b).ok()).and_then(|a| mkw_formats::kmp::Kmp::parse(a.get("course.kmp")?).ok()).map_or(8, |k| crate::modcups::slot_of(f, &k)).min(31) }
fn cup_icon(ctx: &egui::Context, old: &[Option<egui::TextureHandle>], new: &mut std::collections::HashMap<PathBuf, Option<egui::TextureHandle>>, i: &Icon) -> Option<egui::TextureHandle> {
    match i { Icon::Old(k) => old.get(*k)?.clone(), Icon::Made => None, Icon::New(p) => new.entry(p.clone()).or_insert_with(|| { let i = image::open(p).ok()?.thumbnail(128, 128).to_rgba8(); Some(texture(ctx, &Image { w: i.width(), h: i.height(), rgba: i.into_raw() })) }).clone() }
}
