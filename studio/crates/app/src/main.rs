#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod air;
mod course;
mod shape;
mod actors;
mod reshape;
mod road;
mod matter;
mod sculpt;
mod create;
mod files;
mod film;
mod letters;
mod menus;
mod minimap;
mod screens;
mod ghosts;
mod guide;
mod history;
mod intro;
mod jobs;
mod cups;
mod dist;
mod doctor;
mod drive;
mod effects;
mod changes;
mod compare;
mod library;
mod share;
mod live;
mod maker;
mod mcp;
mod modcups;
mod modpage;
mod motions;
mod moves;
mod packs;
mod panels;
mod particles;
mod plain;
mod play;
mod race;
mod rules;
mod settings;
mod setup;
mod songs;
mod texts;
mod theme;
mod tour;
mod vfs;
mod labour;
mod items;
mod kinds;
mod nature;
mod code;
mod builder;
mod when;
mod view;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use course::{Course, Pick, Tag};
use egui::{Align2, Key, Margin, Pos2, Rect, RichText, Sense, Ui, vec2};
use glam::Vec3;
use jobs::Job;
use mkw_formats::kmp::{get_f32, get_vec};
use mkw_models::render::Renderer;
use theme::{icon as ic, *};
use view::{Drag, GRIDS, Pane, Proj};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Lens { Objects, Race, Shape, Surface, Cameras, Look, Files, Track, History }
impl Lens {
    pub const ALL: [Self; 9] = [Self::Objects, Self::Race, Self::Shape, Self::Surface, Self::Cameras, Self::Look, Self::Files, Self::Track, Self::History];
    pub fn info(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Objects => ("Objects", ic::SHAPES, "Item boxes, hazards, crowds, scenery"),
            Self::Race => ("Race", ic::FLAG_CHECKERED, "Start, checkpoints, respawns, CPU and item paths, cannons"),
            Self::Shape => ("Shape", ic::CUBE, "Move, stretch, copy, delete and add pieces of the track"),
            Self::Surface => ("Surface", ic::PAINT_ROLLER, "Paint what karts feel: road, wall, boost, out of bounds"),
            Self::Cameras => ("Cameras", ic::VIDEO_CAMERA, "Intro and replay cameras, areas and routes"),
            Self::Look => ("Look", ic::PALETTE, "Pictures on the models"),
            Self::Files => ("Files", ic::FILES, "Everything packed inside this track"),
            Self::History => ("History", ic::CLOCK_COUNTER_CLOCKWISE, "Every saved version, and what changed since"),
            Self::Track => ("Track", ic::SLIDERS_HORIZONTAL, "Laps, speed, lens flare and a health check"),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page { Track, Make, Library, Cups, Changes, Live, Files, Rules, Sound, Text, Code, Guide }
type Task<T> = Option<Job<Result<T, String>>>;
pub struct App {
    pub set: settings::Settings,
    pub course: Option<Course>,
    pub modpage: modpage::ModPage,
    pub lib: library::Library,
    pub page: Page,
    pub lens: Lens,
    pub rs: eframe::egui_wgpu::RenderState,
    pub gpu: Renderer,
    pub ids: BTreeMap<String, usize>,
    pub swatch: HashMap<(String, String), egui::TextureHandle>,
    pub panes: Vec<Pane>,
    pub count: usize,
    pub stacked: bool,
    pub split: egui::Vec2,
    pub maxed: Option<usize>,
    pub shown: Vec<(usize, Rect)>,
    pub active: usize,
    pub hovered: Option<usize>,
    pub mouse: Option<Pos2>,
    pub fly: bool,
    pub sel: Vec<Pick>,
    /// The race whose objects the views show; none shows all.
    pub seen: Option<mkw_formats::cond::Situation>,
    pub drag: Option<Drag>,
    pub placing: Option<u16>,
    pub spacing: f32,
    pub snap: bool,
    pub grid: usize,
    pub hidden: BTreeSet<Tag>,
    pub brush: u16,
    pub brush_variant: u16,
    pub brush_trick: bool,
    pub brush_size: f32,
    pub hide_surface: u32,
    pub mat: Option<(String, usize)>,
    pub file: Option<String>,
    pub lap_at: usize,
    pub find: String,
    pub adding: bool,
    pub draft: Option<kinds::Draft>,
    pub editing: Option<(String, f64)>,
    pub problems: Vec<doctor::Found>,
    /// Opens the health check with the next picture.
    pub open_health: bool,
    /// The state of the track that was looked at closely, for the open health check.
    pub looked: Option<(usize, usize)>,
    pub checked: Option<(usize, usize)>,
    pub labour: Option<labour::Labour>,
    pub watch: labour::Watch,
    pub code: code::Code,
    /// Which lot test races draw, 0 by chance.
    pub lot: u32,
    /// An object's behaviour while a slider is held.
    pub nature: Option<(u16, nature::Nature, usize)>,
    pub parts: HashMap<String, PathBuf>,
    parts_job: Task<HashMap<String, PathBuf>>,
    open_job: Task<Course>,
    leave: Option<PathBuf>,
    /// When to look for changes from outside again, and the open file's date.
    outside: (f64, Option<(PathBuf, Option<std::time::SystemTime>)>),
    quit: bool,
    pub toast: Option<(String, f64)>,
    help: bool,
    pub settings_open: bool,
    pub time: f32,
    pub tour: Option<tour::Tour>,
    pub game: play::Game,
    pub first: setup::First,
    /// The first page was gone through, or wasn't needed.
    pub ready: bool,
    pub cups: cups::Cups,
    pub sounds: songs::Sounds,
    pub files: files::Files,
    pub rules: rules::Rules, pub guide: guide::Guide, pub effects: effects::Effects,
    /// The fog, glow or light that is open on the Look page.
    pub shared: particles::Shared, pub stage: particles::Stage, pub stage_open: bool,
    pub moves: moves::Moves,
    pub air: Option<air::Air>, pub air_off: bool, pub fog_row: usize,
    pub rules_dirty: bool,
    pub texts: texts::Texts,
    pub play_at: Option<Pos2>,
    pub make: create::Create, pub shape: reshape::Reshape, pub actors: actors::Actors, pub letters: letters::Letters, pub films: film::Films, pub menu: screens::Screens, pub live: live::Live, pub garage: race::Garage, pub toast_later: Option<String>, pub changes: changes::Changes, pub past: history::Past, pub flight: intro::Timeline, pub ghosts: ghosts::Ghosts, pub sketch: minimap::Sketch, pub road: road::Draft, pub craft: sculpt::Craft, pub matter: matter::Draft, pub motions: motions::Motions,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        fonts(&cc.egui_ctx);
        apply(&cc.egui_ctx);
        let set = settings::Settings::load();
        set_light(&cc.egui_ctx, set.light);
        cc.egui_ctx.set_zoom_factor(set.ui_scale);
        let rs = cc.wgpu_render_state.clone().expect("a graphics card");
        let mut s = Self {
            lib: library::Library::new(&cc.egui_ctx), course: None, modpage: Default::default(), page: Page::Track, lens: Lens::Objects, gpu: Renderer::new(&rs.device, &rs.queue), rs,
            ids: BTreeMap::new(), swatch: HashMap::new(), panes: [Proj::Persp, Proj::Top, Proj::Side, Proj::Front].map(Pane::new).to_vec(), count: 3, stacked: false, split: vec2(0.62, 0.55),
            draft: None, maxed: None, shown: vec![], active: 0, hovered: None, mouse: None, fly: false, sel: vec![], seen: None, labour: None, watch: Default::default(), code: Default::default(), lot: 0, nature: None, drag: None, placing: None, spacing: 400., snap: false, grid: 2, hidden: BTreeSet::new(),
            brush: 0, brush_variant: 0, brush_trick: false, brush_size: 600., hide_surface: 0, mat: None, file: None, lap_at: 0, find: String::new(), adding: false, editing: None, problems: vec![], open_health: false, looked: None, checked: None,
            parts: HashMap::new(), parts_job: None, open_job: None, leave: None, outside: Default::default(), quit: false, toast: None, help: false, settings_open: false, time: 0., tour: tour::Tour::from_env(), garage: Default::default(), toast_later: None, game: Default::default(), first: Default::default(), ready: false, cups: Default::default(), sounds: Default::default(), files: Default::default(), rules: Default::default(), guide: Default::default(), effects: Default::default(), shared: Default::default(), stage: Default::default(), stage_open: false, air: None, moves: Default::default(), air_off: false, fog_row: 0, rules_dirty: false, texts: Default::default(), make: Default::default(), shape: Default::default(), actors: Default::default(), letters: Default::default(), films: Default::default(), menu: Default::default(), live: Default::default(), changes: Default::default(), past: Default::default(), flight: Default::default(), ghosts: Default::default(), sketch: Default::default(), road: Default::default(), matter: Default::default(), motions: Default::default(), craft: Default::default(), play_at: None, set,
        };
        s.start_up(&cc.egui_ctx);
        s
    }
    pub fn start_up(&mut self, ctx: &egui::Context) {
        self.lib.refresh(ctx, &self.set.library.clone(), &self.set.sources);
        if !self.set.game_ok() { return; }
        self.ready = true;
        // some packs store tracks as changes to the game's own files
        mkw_formats::archive::set_originals(self.set.original_folders());
        let g = self.set.files();
        course::set_common(&g);
        self.parts_job = Some(Job::start(ctx, "Reading the game's objects", move || Ok(course::scan_parts(&g))));
        let arg = std::env::args_os().nth(1).map(PathBuf::from);
        let first = arg.or_else(|| self.set.recent.iter().find(|p| p.is_file()).cloned()).or_else(|| Some(self.set.files().join("Race/Course/beginner_course.szs")).filter(|p| p.is_file()));
        if let Some(p) = first { self.open(ctx, &p); }
    }
    pub fn say(&mut self, ctx: &egui::Context, s: impl Into<String>) {
        let s = s.into();
        self.toast = Some((s.clone(), ctx.input(|i| i.time) + 3. + s.len() as f64 / 40.));
    }
    pub fn open(&mut self, ctx: &egui::Context, p: &Path) {
        if self.course.as_ref().is_some_and(|c| !c.saved) && self.leave.is_none() { self.leave = Some(p.into()); return; }
        self.leave = None;
        let p = p.to_owned();
        self.open_job = Some(Job::start(ctx, format!("Opening {}", library::label(&p)), move || Course::open(&p)));
    }
    pub fn upload(&mut self) {
        self.gpu.clear();
        self.swatch.clear();
        self.forget_moves();
        self.ids = self.course.iter().flat_map(|c| &c.models).map(|(n, m)| (n.clone(), self.gpu.add(m.clone()))).collect();
    }
    /// Notices when an assistant (or anything else) saves the open track or distribution.
    fn look_outside(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(std::time::Duration::from_secs(2)); let now = ctx.input(|i| i.time); if now < self.outside.0 { return; } self.outside.0 = now + 2.;
        self.first_save(ctx);
        self.lib.look_outside(&self.set.library);
        if self.dist_from_outside() { self.dists_changed(); self.say(ctx, "The distribution was changed from outside"); }
        let Some(c) = &self.course else { return }; let at = c.path.metadata().and_then(|m| m.modified()).ok(); let last = std::mem::replace(&mut self.outside.1, Some((c.path.clone(), at)));
        let Some((p, was)) = last else { return }; if p != c.path || was == at || at.is_none() { return; }
        if crate::vfs::read(&c.path).is_ok_and(|b| b == c.bytes()) { return; }
        if !c.saved { return self.say(ctx, "This track was changed by another program. Saving here would replace that"); }
        match Course::open(&p) { Ok(n) => { self.course = Some(n); self.forget_shape(); (self.sel, self.placing, self.mat, self.file, self.checked) = (vec![], None, None, None, None); self.upload(); self.say(ctx, "The track was changed from outside, and is shown anew"); } Err(_) => self.outside.1 = Some((p, was)) }
    }
    fn opened(&mut self, ctx: &egui::Context, c: Course) {
        let start = c.doc.kmp.rows(b"KTPT").first().map(|r| (Vec3::from(get_vec(r, 0)), get_f32(r, 16).to_radians()));
        self.set.recent.retain(|p| p != &c.path);
        self.set.recent.insert(0, c.path.clone());
        self.set.recent.truncate(12);
        _ = self.set.save();
        if !c.broken.is_empty() { self.say(ctx, format!("Some models can't be shown: {}", c.broken.join("; "))); }
        self.course = Some(c); self.forget_shape();
        self.stage_open = false;
        (self.sel, self.placing, self.mat, self.file, self.lap_at, self.checked, self.page) = (vec![], None, None, None, 0, None, Page::Track);
        self.upload();
        if let Some((p, y)) = start {
            let f = glam::vec3(y.sin(), 0., y.cos());
            for v in &mut self.panes { if v.proj == Proj::Persp { v.look(p - f * 700. + Vec3::Y * 620., p + f * 3000. + Vec3::Y * 200.); } v.center = p; }
        }
    }
    pub fn save(&mut self, ctx: &egui::Context, ask: bool) {
        let game = self.set.files();
        let Some(c) = &mut self.course else { return };
        // the game's own files and other people's packs are never overwritten
        let theirs = |p: &Path| p.starts_with(&game) || vfs::inside(p).is_some() || self.set.sources.iter().any(|s| p.starts_with(s));
        let to = if ask || theirs(&c.path) || c.path.extension().is_none_or(|x| x != "szs") {
            let Some(p) = rfd::FileDialog::new().add_filter("Mario Kart Wii track", &["szs"]).set_directory(self.set.library.join("tracks")).set_file_name(format!("{}.szs", c.name)).save_file() else { return };
            p
        } else { c.path.clone() };
        if theirs(&to) { return self.say(ctx, "The game's folder and added packs are never changed. Save it in your library."); }
        // the first save keeps the file as it was
        let old = to.with_extension("szs.original");
        if to.is_file() && !old.exists() && let Err(e) = std::fs::copy(&to, &old) { return self.say(ctx, format!("Couldn't keep a copy of the original, so nothing was saved: {e}")); }
        let before = std::fs::read(&to).ok(); let what = c.doings();
        let msg = match vfs::write_safely(&to, &c.bytes()) { Ok(()) => { history::saved(&self.set.library, &to, before.as_deref(), &c.whole(), &what); c.now_saved(); c.name = library::label(&to); c.path = to; format!("Saved {}", c.name) } Err(e) => e };
        self.say(ctx, msg);
        self.lib.refresh(ctx, &self.set.library.clone(), &self.set.sources);
    }
    pub fn step(&mut self, ctx: &egui::Context, back: bool) {
        let Some(c) = &mut self.course else { return };
        let before = c.doc.files.clone();
        let Some(n) = c.step(back) else { return };
        self.shape.mesh = None; (self.shape.on, self.shape.by) = Default::default();
        if !std::sync::Arc::ptr_eq(&before, &c.doc.files) { self.upload(); }
        let c = self.course.as_ref().unwrap();
        self.sel.retain(|p| p.row < c.doc.kmp.rows(&p.tag).len() && (p.tag != *b"POTI" || c.pos(*p).is_some()));
        self.editing = None;
        self.say(ctx, format!("{} {n}", if back { "Undid:" } else { "Redid:" }));
    }
    pub fn set_lens(&mut self, l: Lens) {
        if self.lens == Lens::Cameras && l != self.lens { self.stop_following(); }
        (self.lens, self.placing, self.drag, self.adding) = (l, None, None, false);
        self.sel.clear();
        self.find.clear();
    }
    pub fn delete(&mut self, ctx: &egui::Context) {
        if self.lens == Lens::Shape { return self.shape_delete(ctx); }
        self.sel.retain(|p| !matches!(&p.tag, b"ENPH" | b"ITPH" | b"CKPH" | b"STGI"));
        if self.sel.is_empty() { return; }
        let w = self.sel_name();
        let s = std::mem::take(&mut self.sel);
        let c = self.course.as_mut().unwrap();
        c.mark(format!("delete {w}"));
        c.remove(&s);
        self.say(ctx, format!("Deleted {w}. Ctrl+Z brings it back"));
    }
    pub fn duplicate(&mut self) {
        if self.sel.is_empty() { return; }
        let w = self.sel_name();
        let mut s = self.sel.clone();
        s.sort_by_key(|p| std::cmp::Reverse((p.tag, p.row, p.pt)));
        s.dedup_by_key(|p| (p.tag, p.row, if &p.tag == b"POTI" { p.pt } else { 0 }));
        let c = self.course.as_mut().unwrap();
        c.mark(format!("duplicate {w}"));
        s.retain(|p| c.pos(*p).is_some());
        let made: Vec<Pick> = s.iter().filter_map(|p| c.insert_after(*p, |_| {})).collect();
        made.iter().for_each(|p| c.shift(if &p.tag == b"CKPT" { Pick { pt: 2, ..*p } } else { *p }, glam::vec3(300., 0., 300.)));
        // earlier rows were inserted later, which pushed these down
        let n = made.len();
        self.sel = made.into_iter().enumerate().map(|(i, p)| if course::group_of(p.tag).is_some() { Pick { row: p.row + (n - 1 - i), ..p } } else { p }).collect();
    }
    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::S)) { self.save(ctx, false); }
        self.play_keys(ctx);
        if self.page == Page::Cups && !ctx.text_edit_focused() {
            let hit = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k));
            let of_mod = self.modpage.open.is_some();
            if hit(Key::Z) { if of_mod { self.step_mod(true) } else { self.step_dist(true) } }
            if hit(Key::Y) { if of_mod { self.step_mod(false) } else { self.step_dist(false) } }
        }
        if self.page == Page::Changes && !ctx.text_edit_focused() { let hit = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k)); if hit(Key::Z) { self.step_change(ctx, true); } if hit(Key::Y) { self.step_change(ctx, false); } }
        if self.course.is_none() || self.page != Page::Track { return; }
        if self.fly { if ctx.input(|i| i.key_pressed(Key::Z) || i.key_pressed(Key::Escape)) { self.set_fly(ctx, false); } return; }
        if ctx.text_edit_focused() { return; }
        if self.lens == Lens::Shape { self.craft_keys(ctx); }
        let cmd = egui::Modifiers::COMMAND;
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if hit(cmd | egui::Modifiers::SHIFT, Key::Z) || hit(cmd, Key::Y) { self.step(ctx, false); }
        if hit(cmd, Key::Z) { self.step(ctx, true); }
        if self.lens == Lens::Shape { let (copy, put) = ctx.input(|i| (i.events.iter().any(|e| matches!(e, egui::Event::Copy)), i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))))); if copy { self.shape_lift(ctx); } if put { self.shape_put(ctx); } }
        if hit(cmd, Key::D) { if self.lens == Lens::Shape { self.shape_copy(ctx); } else { self.duplicate(); } }
        if self.lens == Lens::Shape { if hit(cmd, Key::A) && let Some(Ok(m)) = &self.shape.mesh { let l = (0..m.faces.len() as u32).collect(); self.choose(l, false); } }
        else if hit(cmd, Key::A) { let c = self.course.as_ref().unwrap(); self.sel = view::tags(self.lens).iter().filter(|t| self.show(t)).flat_map(|t| c.picks(*t)).filter(|p| &p.tag != b"CKPT" || p.pt == 2).collect(); }
        for (n, k) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4].into_iter().enumerate() { if hit(egui::Modifiers::ALT, k) { (self.count, self.maxed, self.active) = (n + 1, None, 0); } }
        if ctx.input(|i| i.modifiers.any()) { return; }
        let key = |k| ctx.input(|i| i.key_pressed(k));
        for (n, k) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9].into_iter().enumerate() { if key(k) { self.set_lens(Lens::ALL[n]); } }
        if key(Key::Z) { self.set_fly(ctx, true); }
        if key(Key::G) { self.snap = !self.snap; }
        if key(Key::OpenBracket) { self.grid = self.grid.saturating_sub(1); }
        if key(Key::CloseBracket) { self.grid = (self.grid + 1).min(GRIDS.len() - 1); }
        if self.lens == Lens::Cameras { self.flight_keys(ctx); } else if key(Key::Space) { self.maxed = if self.maxed.is_some() { None } else { self.hovered }; }
        if key(Key::F) && let Some(p) = self.sel_pos() { self.focus(p, 2500.); }
        if key(Key::Delete) && !(self.lens == Lens::Cameras && self.sel.is_empty() && self.drop_moment(ctx)) { self.delete(ctx); }
        if key(Key::Escape) { if self.placing.take().is_none() { if self.adding { self.adding = false } else { self.sel.clear(); self.shape.on = Default::default(); self.shape.by = Default::default(); } } self.drag = None; }
    }
    fn top(&mut self, ui: &mut Ui) {
        let q = p();
        let ctx = ui.ctx().clone();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            let name = self.course.as_ref().map_or("No track open".into(), |c| format!("{}{}", c.name, if c.saved { "" } else { "  •" }));
            let tabs = [(Page::Make, ic::PLUS_CIRCLE, "New track"), (Page::Library, ic::BOOKS, "Library"), (Page::Cups, ic::TROPHY, "Distributions"), (Page::Changes, ic::GIT_DIFF, "Changes"), (Page::Live, ic::MONITOR_PLAY, "Live"), (Page::Files, ic::CUBE, "Game files"), (Page::Rules, ic::SLIDERS_HORIZONTAL, "Rules"), (Page::Sound, ic::MUSIC_NOTES, "Sound"), (Page::Text, ic::TEXT_T, "Text"), (Page::Code, ic::CODE, "Code"), (Page::Guide, ic::BOOK_OPEN, "Guide")];
            // in a narrow window first the pictures go, then the words, and at last the end of the track's name
            let wide = |s: String| ui.painter().layout_no_wrap(s, body(14.), q.text).size().x + 26.; let room = ui.available_width() - if self.page == Page::Track { 560. } else { 250. };
            let style = (0..3).find(|k| tabs.iter().map(|t| wide(match k { 0 => format!("{}  {}", t.1, t.2), 1 => t.2.into(), _ => t.1.into() })).sum::<f32>() + wide(name.clone()).min(180.) < room).unwrap_or(2); let left = (room - tabs.iter().map(|t| wide(match style { 0 => format!("{}  {}", t.1, t.2), 1 => t.2.into(), _ => t.1.into() })).sum::<f32>()).max(80.);
            let mut name = name; while name.chars().count() > 4 && wide(name.clone()) > left { name = name.trim_end_matches("...").to_owned(); name.pop(); name = format!("{}...", name.trim_end()); }
            for (page, name, tip) in tabs.iter().map(|t| (t.0, match style { 0 => format!("{}  {}", t.1, t.2), 1 => t.2.into(), _ => t.1.into() }, t.2)).chain([(Page::Track, name, "The open track")]) {
                let on = self.page == page;
                let g = ui.painter().layout_no_wrap(name, if on { bold(14.) } else { body(14.) }, if on { q.text } else { q.dim });
                let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 20., 34.), Sense::click());
                if on || resp.hovered() { ui.painter().rect_filled(r, 9., q.raised); }
                ui.painter().galley(r.center() - g.size() / 2., g, q.text);
                if (if style == 2 { resp.on_hover_text(tip) } else { resp }).clicked() { self.page = page; }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                if tool(ui, ic::GEAR_SIX, self.settings_open, "Settings").clicked() { self.settings_open = !self.settings_open; }
                if tool(ui, ic::QUESTION, self.help, "Keys and mouse").clicked() { self.help = !self.help; }
                if self.page == Page::Changes { if ui.add_enabled_ui(self.can_step_change(false), |ui| tool(ui, ic::ARROW_CLOCKWISE, false, "Redo (Ctrl+Y)")).inner.clicked() { self.step_change(&ctx, false); } if ui.add_enabled_ui(self.can_step_change(true), |ui| tool(ui, ic::ARROW_COUNTER_CLOCKWISE, false, "Undo (Ctrl+Z)")).inner.clicked() { self.step_change(&ctx, true); } return; }
                if self.page == Page::Cups && let Some(s) = self.mod_busy() { ui.spinner(); ui.label(s); return; }
                if self.page == Page::Cups && self.modpage.open.is_some() { if ui.add_enabled_ui(self.can_step_mod(false), |ui| tool(ui, ic::ARROW_CLOCKWISE, false, "Redo (Ctrl+Y)")).inner.clicked() { self.step_mod(false); } if ui.add_enabled_ui(self.can_step_mod(true), |ui| tool(ui, ic::ARROW_COUNTER_CLOCKWISE, false, "Undo (Ctrl+Z)")).inner.clicked() { self.step_mod(true); } return; }
                if self.page == Page::Cups {
                    if let Some(s) = self.building() { ui.spinner(); ui.label(s); return; }
                    self.play_button(ui);
                    if ui.add_enabled_ui(self.can_step_dist(false), |ui| tool(ui, ic::ARROW_CLOCKWISE, false, "Redo (Ctrl+Y)")).inner.clicked() { self.step_dist(false); }
                    if ui.add_enabled_ui(self.can_step_dist(true), |ui| tool(ui, ic::ARROW_COUNTER_CLOCKWISE, false, "Undo (Ctrl+Z)")).inner.clicked() { self.step_dist(true); }
                    return;
                }
                if self.course.is_none() || self.page != Page::Track { return; }
                self.play_button(ui);
                let b = ui.button(ic::CARET_DOWN).on_hover_text("More ways to save");
                egui::Popup::menu(&b).show(|ui| {
                    if item(ui, ic::FLOPPY_DISK, q.text, "Save as...", "", false).clicked() { self.save(&ctx, true); ui.close(); }
                });
                let dirty = self.course.as_ref().is_some_and(|c| !c.saved);
                if ui.add_enabled(dirty, egui::Button::new(RichText::new(format!("{}  Save", ic::FLOPPY_DISK)).font(bold(14.)))).on_hover_text("Ctrl+S. The first save keeps a copy of the original next to it").clicked() { self.save(&ctx, false); }
                let c = self.course.as_ref().unwrap();
                let (u, r) = (c.undo.last().map(|x| x.0.clone()), c.redo.last().map(|x| x.0.clone()));
                if ui.add_enabled_ui(r.is_some(), |ui| tool(ui, ic::ARROW_CLOCKWISE, false, &format!("Redo {} (Ctrl+Y)", r.unwrap_or_default()))).inner.clicked() { self.step(&ctx, false); }
                if ui.add_enabled_ui(u.is_some(), |ui| tool(ui, ic::ARROW_COUNTER_CLOCKWISE, false, &format!("Undo {} (Ctrl+Z)", u.unwrap_or_default()))).inner.clicked() { self.step(&ctx, true); }
                self.problem_button(ui);
            });
        });
    }
    fn problem_button(&mut self, ui: &mut Ui) {
        let q = p();
        let bad = self.problems.iter().any(|x| x.bad);
        let n = self.problems.len();
        let (i, col, s) = if n == 0 { (ic::CHECK_CIRCLE, q.go, "All good".into()) } else if bad { (ic::WARNING, q.bad, format!("{n} to fix")) } else { (ic::INFO, q.dim, format!("{n} note{}", if n == 1 { "" } else { "s" })) };
        let b = ui.button(RichText::new(format!("{i}  {s}")).color(col).font(bold(14.))).on_hover_text("Health check of this track");
        if std::mem::take(&mut self.open_health) { egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&b)); }
        let f = popup_frame(ui);
        egui::Popup::menu(&b).frame(f).width(400.).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            self.look_closely(ui.ctx());
            title(ui, if bad { "This breaks the race" } else { "Nothing breaks the race" });
            if self.looking_closely() { ui.horizontal(|ui| { ui.spinner(); note(ui, "Looking closely"); }); }
            egui::ScrollArea::vertical().max_height(460.).show(ui, |ui| self.problem_list(ui));
        });
    }
    pub fn problem_list(&mut self, ui: &mut Ui) {
        let q = p();
        let (mut go, mut fix) = (None, None);
        if self.problems.iter().filter(|x| x.fix.is_some()).count() > 1 && ui.button(RichText::new(format!("{}  Repair everything", ic::WRENCH)).color(q.go).font(bold(14.))).on_hover_text("Puts right all that can be put right by itself. One step back takes it all back.").clicked() { fix = Some(None); }
        if self.problems.is_empty() { note(ui, "Laps count, every respawn, path and object is linked to something that exists, and the files objects need are there."); }
        for x in &self.problems {
            ui.add_space(8.);
            ui.label(RichText::new(format!("{}  {}", if x.bad { ic::X_CIRCLE } else { ic::INFO }, x.title)).color(if x.bad { q.bad } else { q.text }).font(bold(14.)));
            note(ui, &x.why);
            ui.horizontal_wrapped(|ui| {
                if let Some(f) = &x.fix && ui.button(RichText::new(format!("{}  {}", ic::WRENCH, f.name())).color(q.go)).clicked() { fix = Some(Some(f.clone())); }
                if let Some(a) = x.at && ui.button(format!("{}  Show me", ic::CROSSHAIR)).clicked() { go = Some(a); }
            });
        }
        if let Some(f) = fix { let ctx = ui.ctx().clone(); self.repair(&ctx, f); }
        if let Some((tag, row)) = go { self.show_row(tag, row); ui.close(); }
    }
    /// Repairs one thing, or with nothing named everything that can be repaired.
    pub fn repair(&mut self, ctx: &egui::Context, f: Option<doctor::Fix>) {
        let parts = self.parts.clone(); (self.checked, self.looked) = (None, None); self.sel.clear();
        self.labour(ctx, "Repairing", move |c| Ok((None, match f { Some(f) => doctor::mend(c, &f, &parts)?, None => { let (done, left) = doctor::mend_all(c, &parts); if done.is_empty() { "Nothing here can be repaired by itself.".into() } else { format!("{} repaired, {} left to look at", done.len(), left.len()) } } })));
    }
    pub fn show_row(&mut self, tag: Tag, row: usize) {
        self.page = Page::Track;
        let l = match &tag { b"GOBJ" => Lens::Objects, b"CAME" | b"AREA" | b"POTI" => Lens::Cameras, b"STGI" => Lens::Track, _ => Lens::Race };
        if l != self.lens { self.set_lens(l); }
        self.hidden.remove(&tag);
        self.sel = vec![Pick { tag, row, pt: if &tag == b"CKPT" { 2 } else { 0 } }];
        if let Some(p) = self.sel_pos() { self.focus(p, 2500.); }
    }
    fn rail(&mut self, ui: &mut Ui) {
        let q = p();
        ui.spacing_mut().item_spacing.y = 4.;
        for (k, l) in Lens::ALL.into_iter().enumerate() {
            let (name, icon, tip) = l.info();
            let (r, resp) = ui.allocate_exact_size(size(64., 56.), Sense::click());
            let on = self.lens == l;
            if on || resp.hovered() { ui.painter().rect_filled(r, 11., if on { q.accent } else { q.raised }); }
            let col = if on { q.on_accent } else { q.text };
            ui.painter().text(r.center() - vec2(0., 9.), Align2::CENTER_CENTER, icon, if on { fill(23.) } else { body(23.) }, col);
            ui.painter().text(r.center() + vec2(0., 15.), Align2::CENTER_CENTER, name, if on { bold(12.5) } else { body(12.5) }, if on { q.on_accent } else { q.dim });
            if resp.on_hover_text(format!("{tip}  ({})", k + 1)).clicked() { self.set_lens(l); }
        }
    }
    fn overlays(&mut self, ctx: &egui::Context) {
        let q = p();
        let now = ctx.input(|i| i.time);
        if let Some((s, until)) = &self.toast {
            egui::Area::new(egui::Id::unique("toast")).anchor(Align2::CENTER_BOTTOM, vec2(0., -150.)).order(egui::Order::Tooltip).interactable(false).show(ctx, |ui| {
                ui.set_opacity(((until - now) as f32 * 3.).clamp(0., 1.));
                egui::Frame::new().fill(q.text).corner_radius(10).inner_margin(Margin::symmetric(16, 9)).show(ui, |ui| ui.add(egui::Label::new(RichText::new(s).font(bold(14.)).color(q.panel)).extend()));
            });
            if now > *until { self.toast = None; } else { ctx.request_repaint(); }
        }
        let win = |t: &str| egui::Window::new(RichText::new(t).font(bold(15.))).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0., 0.)).frame(egui::Frame::window(&ctx.global_style()).inner_margin(Margin::same(18)));
        if self.help {
            let mut open = true;
            win("Keys and mouse").open(&mut open).show(ctx, |ui| egui::Grid::new("keys").num_columns(2).spacing(vec2(24., 8.)).show(ui, |ui| for (k, t) in [
                ("Z", "Fly through the 3D view. Z or Esc to stop"), ("W A S D", "While flying: move.  E / Q: up and down.  Shift: faster"), ("Wheel", "Flying: change speed.  Otherwise: zoom at the pointer"),
                ("Right drag", "3D: look around.  Flat views: slide"), ("Middle drag", "Slide any view"), ("Space", "Blow up the view under the pointer, and back"), ("Alt 1-4", "Number of views"), ("1-8", "Switch job"),
                ("[  ]  G", "Grid smaller, larger.  Snap on or off"), ("F", "Jump to the selection"), ("Ctrl A", "Select everything shown"), ("Ctrl D, Del", "Duplicate, delete"), ("Ctrl Z, Ctrl Y", "Undo, redo"), ("Ctrl S", "Save"), ("F5, F6", "Play from the start line, or where the camera is"), ("F7, Shift F7", "The same inside this window"), ("F11", "The live game on the whole screen"),
            ] { key(ui, k); ui.label(t); ui.end_row(); }));
            self.help = open;
        }
        if self.settings_open {
            let mut open = true;
            win("Settings").open(&mut open).show(ctx, |ui| { ui.set_width(460.); self.settings_ui(ui); });
            self.settings_open = open;
            if !open { _ = self.set.save(); }
        }
        if self.leave.is_some() || self.quit {
            win("Save your changes first?").show(ctx, |ui| {
                note(ui, format!("{} has changes that aren't saved.", self.course.as_ref().map_or("", |c| &c.name)));
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    let save = ui.button("Save").clicked();
                    let drop = ui.button("Don't save").clicked();
                    let stay = ui.button("Cancel").clicked();
                    if save { self.save(ctx, false); }
                    let ok = drop || (save && self.course.as_ref().is_some_and(|c| c.saved));
                    if ok {
                        if let Some(c) = &mut self.course { c.now_saved(); }
                        if self.quit { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                        if let Some(p) = self.leave.take() { self.open(ctx, &p); }
                    }
                    if stay || ok { (self.leave, self.quit) = (None, false); }
                });
            });
        }
    }
}
impl eframe::App for App {
    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(t) = &mut self.tour { raw.events.append(&mut t.fake); }
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let q = p(); kinds::know(self.course.as_ref().map(|c| &c.doc.files));
        if let Some(mut t) = self.tour.take() { t.step(self, &ctx); self.tour = Some(t); }
        // changed particles wait a moment before they are packed; not when the page or the program closes
        if self.shared.unsaved.is_some() && (self.page != Page::Files || ctx.input(|i| i.viewport().close_requested())) { self.keep_shared(&ctx); }
        if ctx.input(|i| i.viewport().close_requested()) && self.course.as_ref().is_some_and(|c| !c.saved) && self.tour.is_none() { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); self.quit = true; }
        self.lib.poll(&ctx); self.look_outside(&ctx);
        self.poll_build(&ctx); self.poll_mod(&ctx); self.poll_live(&ctx); self.poll_changes(&ctx); if self.page != Page::Changes { self.changes.stale = true; }
        self.poll_make(&ctx); self.poll_labour(&ctx); self.poll_code(&ctx);
        self.poll_films(&ctx); self.poll_menus(&ctx); self.poll_actors(&ctx);
        self.poll_sound(&ctx); self.poll_effects();
        self.poll_texts(&ctx);
        if let Some(r) = jobs::finished(&mut self.open_job) { match r { Ok(c) => self.opened(&ctx, c), Err(e) => self.say(&ctx, e) } }
        if let Some(Ok(m)) = jobs::finished(&mut self.parts_job) { self.parts = m; }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_owned()).collect());
        if self.first_use() || !self.ready { if let Some(f) = dropped.first() { self.first_drop(&ctx, f); } } else if let [one] = &dropped[..] { if one.extension().is_some_and(|e| ["glb", "gltf", "obj", "blend", "fbx", "dae"].contains(&e.to_string_lossy().to_lowercase().as_str())) { self.bring_model(&ctx, one.clone()); } else if one.is_dir() && modcups::is(one) { self.open_mod_cups(&ctx, one.clone()); } else if share::is_package(one) && !share::is_mod_package(one) { self.page = Page::Library; self.add_source(&ctx, one.clone()); } else if share::is_package(one) || share::is_mod(one) { self.open_mod(&ctx, one.clone()); } else { self.open(&ctx, one); } } else if !dropped.is_empty() { self.import(&ctx, &dropped); }
        if self.first_use() || !self.ready {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back)).show(ui, |ui| self.first_page(ui));
            if let Some(mut t) = self.tour.take() { t.first(self, &ctx); self.tour = Some(t); }
            return self.overlays(&ctx);
        }
        self.mouse = ctx.pointer_hover_pos();
        self.keys(&ctx);
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        self.time += dt;
        self.keep_moves(&ctx);
        self.tick(&ctx, dt);
        if let Some(c) = &self.course && self.drag.is_none() {
            let now = (c.undo.len(), c.redo.len());
            if self.checked != Some(now) || self.editing.is_some() { self.problems = c.problems(); self.checked = Some(now); self.looked = None; }
        }
        let side = |m| egui::Frame::new().fill(p().panel).inner_margin(m);
        if self.page == Page::Live && self.live.full { egui::CentralPanel::default().frame(egui::Frame::new().fill(egui::Color32::BLACK)).show(ui, |ui| self.live_full(ui, &ctx)); return self.overlays(&ctx); }
        egui::Panel::top("top").exact_size(52.).resizable(false).show_separator_line(false).frame(side(Margin::symmetric(10, 0))).show(ui, |ui| self.top(ui));
        if self.page == Page::Make { self.make_page(ui); } else if self.page == Page::Library { self.library_page(ui); } else if self.page == Page::Cups { if self.modpage.open.is_some() { self.mod_page(ui) } else { self.cups_page(ui) } } else if self.page == Page::Changes { self.changes_page(ui); } else if self.page == Page::Live { self.live_page(ui); } else if self.page == Page::Files { self.files_page(ui); } else if self.page == Page::Rules { self.rules_page(ui); } else if self.page == Page::Sound { self.sound_page(ui); } else if self.page == Page::Text { self.text_page(ui); } else if self.page == Page::Code { self.code_page(ui); } else if self.page == Page::Guide { self.guide_page(ui); } else if self.course.is_none() {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back)).show(ui, |ui| if let Some(j) = &self.open_job { ui.centered_and_justified(|ui| ui.label(dim(&j.name))); } else { self.welcome(ui) });
        } else {
            egui::Panel::bottom("lap").exact_size(104.).resizable(false).show_separator_line(false).frame(side(Margin::symmetric(12, 8))).show(ui, |ui| if self.lens == Lens::Cameras { self.flight_strip(ui) } else { self.lap_strip(ui) });
            egui::Panel::left("rail").exact_size(80.).resizable(false).show_separator_line(false).frame(side(Margin::symmetric(8, 6))).show(ui, |ui| self.rail(ui));
            egui::Panel::left("list").default_size(282.).size_range(220.0..=420.0).show_separator_line(false).frame(side(Margin { left: 6, right: 10, top: 6, bottom: 0 })).show(ui, |ui| self.left(ui));
            egui::Panel::right("facts").default_size(330.).size_range(270.0..=480.0).show_separator_line(false).frame(side(Margin { left: 14, right: 12, top: 6, bottom: 0 })).show(ui, |ui| self.right(ui));
            egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back)).show(ui, |ui| if self.stage_open && self.lens == Lens::Look { self.stage_view(ui) } else if self.sketch.open && self.lens == Lens::Look { self.sketch_view(ui) } else { self.views(ui) });
            // water and boost panels move
            if ctx.input(|i| i.focused) || self.tour.is_some() { ctx.request_repaint(); }
        }
        self.overlays(&ctx);
    }
}
fn main() -> eframe::Result {
    // what went wrong is written down, so that it can be found and fixed
    std::panic::set_hook(Box::new(|i| { eprintln!("{i}"); let to = std::env::var_os("MKW_STUDIO_TOUR").map(|d| PathBuf::from(d).join("crash.txt")).unwrap_or_else(settings::crash_file); _ = std::fs::write(&to, format!("{i}\n\n{}", std::backtrace::Backtrace::force_capture()));
        // a window that just vanishes tells nobody anything
        if std::thread::current().name() == Some("main") && std::env::args_os().len() < 3 && std::env::var_os("MKW_STUDIO_TOUR").is_none() { sorry(&format!("Something went wrong and the studio has to close.\n\n{i}\n\nThis is written down in {}", to.display())); }
    }));
    if mcp::from_command_line(&std::env::args_os().skip(1).map(PathBuf::from).collect::<Vec<_>>()) || dist::from_command_line() { return Ok(()); }
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_title("Mario Kart Wii Studio").with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("the icon")).with_inner_size([1680., 980.]).with_min_inner_size([1100., 680.]).with_drag_and_drop(true), renderer: eframe::Renderer::Wgpu, ..Default::default() };
    let r = eframe::run_native("mkw-studio", options, Box::new(|cc| Ok(Box::new(App::new(cc)))));
    if let Err(e) = &r { sorry(&format!("The window couldn't be opened. The studio needs a graphics card with DirectX 12 or Vulkan, and an up-to-date driver for it.\n\n{e}")); }
    r
}
fn sorry(s: &str) { rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Mario Kart Wii Studio").set_description(s).show(); }

/// A model's name in words.
pub fn view_name(n: &str) -> String { match n { "driver_model" | "model" | "body" => "Body".into(), "shadow" => "Shadow".into(), _ => { let s = n.replace('_', " "); let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) } } }
