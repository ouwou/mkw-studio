//! The Sound page: the game's songs, the packs' songs and your own, to hear, import and use.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{Rect, Sense, Ui, pos2, vec2};
use mkw_audio::{Sound, Speaker};

use crate::jobs::{Job, finished};
use crate::theme::{icon as ic, *};
use crate::{App, Page, settings::Settings};

#[derive(Clone, Debug)]
pub struct Tune { pub path: PathBuf, pub name: String, pub from: String, /// One of the game's own files.
    pub game: bool }
#[derive(Default)]
pub struct Sounds {
    pub all: Vec<Tune>, looked: bool, find: String, group: usize,
    pub sel: Option<PathBuf>,
    load: Option<Job<Result<(PathBuf, Sound, Vec<f32>), String>>>,
    pub now: Option<(PathBuf, Arc<Sound>, Vec<f32>)>,
    pub speaker: Speaker, volume: Option<f32>, play_when_loaded: bool,
    import: Option<Job<Result<PathBuf, String>>>,
    pub bad: Option<String>,
}
const NAMES: [(&str, &str); 45] = [("n_circuit32", "Luigi Circuit"), ("n_farm", "Moo Moo Meadows"), ("n_kinoko", "Mushroom Gorge"), ("strm_n_factory", "Toad's Factory"), ("n_shopping32", "Coconut Mall"), ("n_snowboard32", "DK Summit"), ("strm_n_truck", "Wario's Gold Mine"), ("n_daisy32", "Daisy Circuit"), ("strm_n_water", "Koopa Cape"), ("n_maple", "Maple Treeway"), ("n_volcano32", "Grumble Volcano"), ("strm_n_desert", "Dry Dry Ruins"), ("strm_n_ridgehighway", "Moonview Highway"), ("strm_n_koopa", "Bowser's Castle"), ("n_rainbow32", "Rainbow Road"),
    ("r_gc_beach32", "GCN Peach Beach"), ("r_ds_jungle32", "DS Yoshi Falls"), ("r_sfc_obake32", "SNES Ghost Valley 2"), ("r_64_circuit32", "N64 Mario Raceway"), ("r_64_sherbet32", "N64 Sherbet Land"), ("r_agb_beach32", "GBA Shy Guy Beach"), ("r_ds_town32", "DS Delfino Square"), ("r_gc_stadium32", "GCN Waluigi Stadium"), ("r_ds_desert32", "DS Desert Hills"), ("r_agb_kuppa32", "GBA Bowser Castle 3"), ("r_64_jungle32", "N64 DK's Jungle Parkway"), ("r_gc_circuit32", "GCN Mario Circuit"), ("r_sfc_circuit32", "SNES Mario Circuit 3"), ("r_ds_garden32", "DS Peach Gardens"), ("r_gc_mountain32", "GCN DK Mountain"), ("r_64_kuppa32", "N64 Bowser's Castle"),
    ("n_block", "Block Plaza"), ("n_venice", "Delfino Pier"), ("n_skate", "Funky Stadium"), ("n_casino", "Chain Chomp Wheel"), ("n_ryuusa", "Thwomp Desert"), ("r_sfc_battle", "SNES Battle Course 4"), ("r_agb_battle", "GBA Battle Course 3"), ("r_64_battle", "N64 Skyscraper"), ("r_gc_battle32", "GCN Cookie Land"), ("r_ds_battle", "DS Twilight House"),
    ("o_option_32", "Options menu"), ("o_wi-fi_waiting32", "Wi-Fi waiting room"), ("o_start32_fan", "Race start"), ("o_crs_in_fan", "Course introduction")];
pub fn game_name(stem: &str) -> String {
    let s = stem.to_lowercase();
    let (base, last) = match s.strip_suffix("_f") { Some(b) => (b, ", last lap"), None => (s.strip_suffix("_n").unwrap_or(&s), "") };
    NAMES.iter().find(|n| n.0 == base).map_or_else(|| stem.trim_start_matches("o_").replace('_', " "), |n| format!("{}{last}", n.1))
}
/// Songs of the game, of every added pack and of the library.
pub fn all(set: &Settings) -> Vec<Tune> {
    fn walk(d: &Path, deep: usize, out: &mut Vec<PathBuf>) {
        if deep > 5 { return; }
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(t) = e.file_type() else { continue };
            let p = e.path();
            if t.is_dir() { walk(&p, deep + 1, out); } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("brstm")) { out.push(p); }
        }
    }
    let mut out = vec![];
    let mut add = |d: &Path, from: String, game: bool| {
        let mut l = vec![];
        walk(d, 0, &mut l);
        let mut l: Vec<Tune> = l.into_iter().map(|path| {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let own = game_name(&stem);
            let name = if game || NAMES.iter().any(|n| own.starts_with(n.1)) { own } else { let s = stem.trim_end_matches("_n").trim_end_matches('@').trim(); if let Some(s) = s.strip_suffix("_f") { format!("{s}, last lap") } else { s.to_owned() } };
            Tune { path, name, from: from.clone(), game }
        }).collect();
        l.sort_by_key(|t| t.name.to_lowercase());
        out.extend(l);
    };
    add(&set.library.join("music"), "My music".into(), false);
    add(&set.files().join("sound/strm"), "Mario Kart Wii".into(), true);
    for s in &set.sources { add(s, crate::library::pack_name(s), false); }
    out
}
/// The song that carries the track's name.
pub fn for_track(all: &[Tune], name: &str) -> Option<PathBuf> {
    let key = |n: &str| crate::cups::plain_name(n.strip_prefix("WII ").or(n.strip_prefix("Wii ")).unwrap_or(n));
    let k = key(name);
    if k.len() < 4 { return None; }
    all.iter().find(|t| !t.game && key(&t.name) == k).map(|t| t.path.clone())
}
fn time(s: f32) -> String { format!("{}:{:02}", s as u32 / 60, s as u32 % 60) }

impl App {
    pub fn tunes(&mut self) -> &[Tune] {
        if !self.sounds.looked { self.sounds.looked = true; self.sounds.all = all(&self.set); }
        &self.sounds.all
    }
    pub fn hear(&mut self, ctx: &egui::Context, p: &Path, play: bool) {
        self.sounds.speaker.stop();
        self.sounds.sel = Some(p.into());
        self.sounds.play_when_loaded = play;
        self.sounds.bad = None;
        let p = p.to_owned();
        self.sounds.load = Some(Job::start(ctx, "Reading the song", move || { let s = Sound::open(&p)?; let o = s.outline(500); Ok((p, s, o)) }));
    }
    /// Plays something that has to be worked out first.
    pub fn hear_made(&mut self, ctx: &egui::Context, work: impl FnOnce() -> Result<(PathBuf, Sound, Vec<f32>), String> + Send + 'static) { self.sounds.speaker.stop(); self.sounds.play_when_loaded = true; self.sounds.bad = None; self.sounds.load = Some(Job::start(ctx, "Reading the sound", work)); }
    pub fn start_sound(&mut self, from: usize) {
        let Some((_, s, _)) = &self.sounds.now else { return };
        let v = if std::env::var_os("MKW_STUDIO_MUTE").is_some() { 0. } else { self.sounds.volume.unwrap_or(0.6) };
        self.sounds.speaker.volume(v * v);
        if let Err(e) = self.sounds.speaker.play(s.clone(), from) { self.sounds.bad = Some(e); }
    }
    pub fn poll_sound(&mut self, ctx: &egui::Context) {
        if let Some(r) = finished(&mut self.sounds.load) {
            match r {
                Ok((p, s, o)) => { self.sounds.now = Some((p, Arc::new(s), o)); if self.sounds.play_when_loaded { self.start_sound(0); } }
                Err(e) => { self.sounds.now = None; self.sounds.bad = Some(e); }
            }
        }
        if let Some(r) = finished(&mut self.sounds.import) {
            match r { Ok(p) => { self.sounds.looked = false; self.sounds.group = 1; self.hear(ctx, &p, false); self.say(ctx, "Song added to My music"); } Err(e) => self.say(ctx, e) }
        }
        if self.sounds.speaker.playing() { ctx.request_repaint_after(std::time::Duration::from_millis(33)); }
    }
    pub fn import_song(&mut self, ctx: &egui::Context, from: PathBuf) {
        let dir = self.set.library.join("music");
        self.sounds.import = Some(Job::start(ctx, "Converting", move || {
            let s = Sound::open(&from)?;
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let stem = from.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let mut to = dir.join(format!("{stem}.brstm"));
            let mut n = 2;
            while to.exists() { to = dir.join(format!("{stem} {n}.brstm")); n += 1; }
            crate::vfs::write_safely(&to, &s.pack()?)?;
            Ok(to)
        }));
    }
    pub fn sound_page(&mut self, ui: &mut Ui) {
        let q = p();
        let ctx = ui.ctx().clone();
        self.tunes();
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) && !ctx.text_edit_focused() && self.sounds.now.is_some() { self.toggle_sound(); }
        if !self.effects.on { for f in ctx.input(|i| i.raw.dropped_files.clone()) { self.import_song(&ctx, f.path().to_path_buf()); break; } }
        egui::Panel::left("songs").default_size(430.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
            ui.horizontal(|ui| for (on, n) in [(false, "Songs"), (true, "Effects and voices")] { if ui.selectable_label(self.effects.on == on, egui::RichText::new(n).font(bold(15.))).clicked() && self.effects.on != on { self.effects.on = on; self.sounds.speaker.stop(); self.sounds.now = None; self.sounds.sel = None; } });
            ui.add_space(6.);
            if self.effects.on { self.effects_list(ui); return; }
            ui.add(egui::TextEdit::singleline(&mut self.sounds.find).hint_text(format!("{}  Find a song", ic::MAGNIFYING_GLASS)).desired_width(f32::INFINITY));
            ui.add_space(4.);
            let mut names: Vec<String> = vec!["All".into(), "My music".into()];
            for t in &self.sounds.all { if !names.contains(&t.from) { names.push(t.from.clone()); } }
            ui.horizontal_wrapped(|ui| for (i, n) in names.iter().enumerate() { if ui.selectable_label(self.sounds.group == i, n).clicked() { self.sounds.group = i; } });
            ui.add_space(4.);
            let find = self.sounds.find.to_lowercase();
            let group = names.get(self.sounds.group).cloned().unwrap_or_default();
            let list: Vec<usize> = (0..self.sounds.all.len()).filter(|i| { let t = &self.sounds.all[*i]; (self.sounds.group == 0 || t.from == group) && t.name.to_lowercase().contains(&find) }).collect();
            let mut go = None;
            if list.is_empty() { note(ui, if self.sounds.group == 1 { "Nothing here yet. Add any song file: mp3, ogg, flac, wav, m4a or brstm. You can also drop one onto this page." } else { "No song has this name." }); }
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 30., list.len(), |ui, rows| for k in rows {
                let t = &self.sounds.all[list[k]];
                let on = self.sounds.sel.as_ref() == Some(&t.path);
                let swapped = t.game && self.cups.open.as_ref().is_some_and(|o| t.path.file_name().is_some_and(|f| o.1.songs.contains_key(&f.to_string_lossy().into_owned())));
                if item(ui, if on && self.sounds.speaker.playing() { ic::SPEAKER_HIGH } else { ic::MUSIC_NOTE }, if swapped { q.accent } else { q.dim }, &t.name, if swapped { "replaced" } else { "" }, on).on_hover_text(format!("{}\n{}", t.from, t.path.display())).clicked() { go = Some(t.path.clone()); }
            });
            if let Some(p) = go { self.hear(&ctx, &p, true); }
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back).inner_margin(24)).show(ui, |ui| egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| if self.effects.on { self.effect_view(ui, &ctx) } else { self.song_view(ui, &ctx) }));
    }
    fn toggle_sound(&mut self) { if self.sounds.speaker.playing() { self.sounds.speaker.stop(); } else { let at = self.sounds.speaker.at(); let n = self.sounds.now.as_ref().map_or(0, |n| n.1.data.len()); self.start_sound(if at < n { at } else { 0 }); } }
    fn song_view(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p();
        ui.horizontal(|ui| {
            title(ui, "Sound");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.sounds.import.is_some() { ui.spinner(); ui.label("Converting"); }
                else if ui.button(format!("{}  Add a song", ic::PLUS)).on_hover_text("Any mp3, ogg, flac, wav, m4a or brstm. The studio turns it into the game's own format").clicked()
                    && let Some(f) = rfd::FileDialog::new().add_filter("Sound", &["brstm", "mp3", "ogg", "flac", "wav", "m4a", "aac", "aif", "aiff"]).pick_file() { self.import_song(ctx, f); }
            });
        });
        if let Some(b) = &self.sounds.bad { ui.colored_label(q.bad, b); }
        self.load_effects(ctx);
        let Some((path, s, line)) = self.sounds.now.clone() else { note(ui, "Pick a song on the left to hear it."); return };
        let t = self.sounds.all.iter().find(|t| t.path == path).cloned();
        ui.add_space(12.);
        ui.label(egui::RichText::new(t.as_ref().map_or_else(|| crate::library::label(&path), |t| t.name.clone())).font(black(26.)));
        note(ui, format!("{}   ·   {}   ·   {} Hz", t.as_ref().map_or("", |t| &t.from), time(s.seconds()), s.rate));
        ui.add_space(12.);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 170.), Sense::click_and_drag());
        ui.painter().rect_filled(r, 12., q.panel);
        let inside = r.shrink2(vec2(14., 16.));
        let len = s.data.len().max(1);
        let x = |i: usize| inside.left() + inside.width() * i as f32 / len as f32;
        let at = self.sounds.speaker.at().min(len);
        let n = line.len().max(1);
        let w = inside.width() / n as f32;
        for (i, v) in line.iter().enumerate() {
            let a = inside.left() + i as f32 * w;
            let h = (v * inside.height() / 2.).max(1.);
            ui.painter().rect_filled(Rect::from_min_max(pos2(a, inside.center().y - h), pos2(a + (w - 0.6).max(0.6), inside.center().y + h)), 0., if a <= x(at) { q.accent } else { q.dim.gamma_multiply(0.55) });
        }
        if let Some(l) = s.loop_start {
            ui.painter().vline(x(l as usize), r.y_range(), egui::Stroke::new(2., q.go));
            ui.painter().text(pos2(x(l as usize) + 6., r.top() + 10.), egui::Align2::LEFT_CENTER, "repeats from here", body(12.), q.go);
        }
        ui.painter().vline(x(at), r.y_range(), egui::Stroke::new(2., q.text));
        if let Some(m) = resp.interact_pointer_pos() { let to = (((m.x - inside.left()) / inside.width()).clamp(0., 1.) * len as f32) as usize; if self.sounds.speaker.playing() { self.sounds.speaker.seek(to); } else if resp.clicked() { self.start_sound(to); } }
        ui.add_space(8.);
        ui.horizontal(|ui| {
            let on = self.sounds.speaker.playing();
            if ui.button(egui::RichText::new(format!("{}  {}", if on { ic::PAUSE } else { ic::PLAY }, if on { "Pause" } else { "Play" })).font(bold(15.))).on_hover_text("Space").clicked() { self.toggle_sound(); }
            ui.label(format!("{} / {}", time(at as f32 / s.rate as f32), time(s.seconds())));
            if s.loop_start.is_some() && ui.button("Hear the repeat").on_hover_text("Plays the last seconds and jumps back, to check that the loop sounds smooth").clicked() { self.start_sound(len.saturating_sub(s.rate as usize * 4)); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(ic::EXPORT).on_hover_text("Save as wav, flac, mp3, m4a or brstm").clicked() && let Some(to) = crate::film::ask_sound(&t.as_ref().map_or_else(|| crate::library::label(&path), |t| t.name.clone())) { let r = crate::film::save_sound(&s, &to); self.say(ctx, r.map_or_else(|e| e, |()| "Saved".into())); }
                let mut v = self.sounds.volume.unwrap_or(0.6);
                if ui.add(egui::Slider::new(&mut v, 0.0..=1.0).show_value(false)).on_hover_text("Volume in the studio").changed() { self.sounds.volume = Some(v); if std::env::var_os("MKW_STUDIO_MUTE").is_none() { self.sounds.speaker.volume(v * v); } }
                ui.label(ic::SPEAKER_HIGH);
            });
        });
        ui.add_space(12.);
        let mine = path.starts_with(self.set.library.join("music"));
        if mine {
            head(ui, "Repeat");
            note(ui, "When the song ends, the game jumps back to this moment. Put it after the introduction. The format allows a step about every third of a second.");
            let mut sec = s.loop_start.unwrap_or(0) as f32 / s.rate as f32;
            let r = slide(ui, "Repeat from", &mut sec, 0.0..=(s.seconds() - 1.).max(0.1), "s");
            if r.changed() { self.sounds.now = Some((path.clone(), Arc::new(Sound { rate: s.rate, loop_start: Some((sec * s.rate as f32) as u32 / 14336 * 14336), data: s.data.clone() }), line.clone())); }
            if r.drag_stopped() || r.lost_focus() { if let Some((_, s, _)) = &self.sounds.now { let r = s.pack().and_then(|b| crate::vfs::write_safely(&path, &b)); if let Err(e) = r { self.say(ctx, e); } } }
        }
        head(ui, "Use this song");
        let cup = self.cups.cup;
        let track = self.cups.sel.and_then(|i| self.cups.open.as_ref()?.1.cups.get(cup)?.tracks.get(i)).map(|t| t.name.clone());
        let mut done = None;
        if let Some((file, d)) = &mut self.cups.open {
            match &track {
                Some(n) => if wide(ui, &format!("{}  For the track {n}", ic::FLAG_CHECKERED)).clicked() { d.cups[cup].tracks[self.cups.sel.unwrap()].music = Some(path.clone()); done = Some(format!("{n} now plays this song")); },
                None => note(ui, "Select a track on the Distributions page to give it this song."),
            }
            if t.as_ref().is_some_and(|t| t.game) {
                let key = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                if let Some(o) = d.songs.get(&key).cloned() {
                    note(ui, format!("In {} this is replaced by {}.", d.name, crate::library::label(&o)));
                    if wide(ui, "Use the original again").clicked() { d.songs.remove(&key); done = Some("The original song is back".into()); }
                }
                if wide(ui, &format!("{}  Replace it in {}...", ic::SWAP, d.name)).on_hover_text("Pick another song that plays instead. The game's own files stay as they are").clicked()
                    && let Some(f) = rfd::FileDialog::new().add_filter("Sound", &["brstm", "mp3", "ogg", "flac", "wav", "m4a"]).pick_file() { d.songs.insert(key, f); done = Some("Replaced".into()); }
            }
            if t.as_ref().is_some_and(|t| t.game) && let Some(a) = self.effects.ar.clone() { let l = crate::effects::songs_of(&a, &path.file_name().unwrap_or_default().to_string_lossy()); if !l.is_empty() { head(ui, "In the game"); if crate::effects::value_rows(ui, &a, &l, &["volume"], &mut d.sound_values) && let Err(e) = d.save(file) { done = Some(e); } } }
            if done.is_some() && let Err(e) = d.save(file) { done = Some(e); }
        } else if wide(ui, "Open a distribution").clicked() { self.page = Page::Cups; }
        if let Some(s) = done { self.say(ctx, s); }
    }
}
