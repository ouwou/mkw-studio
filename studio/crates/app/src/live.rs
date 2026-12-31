//! The Live page: the real game, running where nobody sees it, shown inside the studio. Walk through its menus, jump to
//! any of them, and click whatever is on the screen to change it.
use std::path::PathBuf;
use std::time::Instant;

use egui::{Align2, Color32, Key, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use windows::Win32::UI::Input::XboxController::XINPUT_GAMEPAD;

use crate::dist::{self, Dist};
use crate::drive::{BUTTONS, Drive, Shown};
use crate::jobs::{Job, finished};
use crate::theme::{icon as ic, *};
use crate::race::{Hud, Pads, Race, mapped};
use crate::{App, Page, play};

type Res<T> = Result<T, String>;
/// A screen that can be gone to: its number, and which one to start from with which buttons when the game can't show it right away. A dot among the buttons only waits, and Go asks for the same screen again, which opens the track browser over the title.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Screen { pub id: u32, pub from: u32, pub keys: &'static str, pub group: &'static str, pub name: &'static str }
const fn screen(id: u32, group: &'static str, name: &'static str) -> Screen { Screen { id, from: id, keys: "", group, name } }
const fn way(id: u32, from: u32, keys: &'static str, group: &'static str, name: &'static str) -> Screen { Screen { id, from, keys, group, name } }
pub const SCREENS: [Screen; 29] = [
    way(0x3F, 0x3F, "Go", "Start", "Track browser"), screen(0x40, "Start", "License choice"), screen(0x41, "Start", "Main menu"), screen(0x47, "Start", "License settings"), screen(0x8C, "Start", "Options"),
    screen(0x48, "Playing", "Single player"), way(0x48, 0x48, "A", "Playing", "Engine classes"), way(0x48, 0x48, "A A", "Playing", "Characters"), way(0x48, 0x48, "A A A", "Playing", "Vehicles"), way(0x48, 0x48, "A A A . A", "Playing", "Drift"), way(0x48, 0x48, "A A A . A . A", "Playing", "Cups"), way(0x48, 0x48, "Down Down A", "Playing", "VS settings"), way(0x48, 0x48, "Down Down Down A", "Playing", "Battle settings"), screen(0x54, "Playing", "Multiplayer: controllers"), screen(0x49, "Playing", "Time trial: character"), screen(0x4A, "Playing", "Time trial: course"), screen(0x4B, "Playing", "VS: next course"), screen(0x4C, "Playing", "Battle: next arena"),
    screen(0x7D, "Channel and records", "Time trial records"), screen(0x7A, "Channel and records", "Mario Kart Channel"), screen(0x83, "Channel and records", "Friends"),
    screen(0x3D, "Endings and prizes", "Congratulations"), screen(0x3E, "Endings and prizes", "Congratulations, all done"), screen(0x90, "Endings and prizes", "Unlocked, orange"), screen(0x92, "Endings and prizes", "Unlocked, blue"), screen(0x93, "Endings and prizes", "Unlocked, yellow"),
    screen(0x10, "Messages", "New save file"), screen(0x11, "Messages", "Damaged save file"), screen(0x13, "Messages", "Can't save"),
];
fn bits(n: &str) -> [u8; 2] { let mut on = [0; 2]; if let Some(b) = BUTTONS.iter().find(|b| b.0 == n) { on[b.1] = b.2; } on }
/// On the way to a screen: chooses the license like a player would, asks the game for the screen, and presses what is needed from there.
pub struct Trip { pub to: Screen, asked: Option<Instant>, there: Option<Instant>, tries: u32, pressed: Option<Instant>, presses: u32, seen: Option<Instant> }
impl Trip {
    pub fn new(to: Screen) -> Self { Self { to, asked: None, there: None, tries: 0, pressed: None, presses: 0, seen: None } }
    /// The buttons to hold now, and once it's over whether it got there.
    pub fn step(&mut self, d: &mut Drive) -> ([u8; 2], Option<bool>) {
        const NOT_YET: ([u8; 2], Option<bool>) = ([0; 2], None); let ago = |t: &Option<Instant>| t.map_or(f32::MAX, |t| t.elapsed().as_secs_f32());
        let Some(s) = d.section() else { return NOT_YET }; if d.age() < 3. { return NOT_YET; }
        // the title's pages let go of the license again, however they were come to
        let title = (TITLE..=0x43).contains(&s); if self.asked.is_none() && self.presses == 0 && title && d.licensed { d.licensed = d.shown().iter().any(|x| x.layout == MAIN_MENU); }
        if !d.licensed {
            // B leaves the track browser, then A until the main menu is there
            let t = ago(&self.pressed); if t < 0.12 { return (bits(if self.presses == 1 { "B" } else { "A" }), None); } if t < 1.2 { return NOT_YET; }
            if !title || self.presses > 1 && d.shown().iter().any(|x| x.layout == MAIN_MENU) || self.presses >= 7 { d.licensed = true; } else if t > 1.8 { self.presses += 1; self.pressed = Some(Instant::now()); } return NOT_YET;
        }
        let Some(there) = self.there else {
            if ago(&self.asked) > 0.6 && self.asked.is_some() && s == self.to.from { self.there = Some(Instant::now()); }
            else if ago(&self.asked) > 5. { if self.tries >= 2 { return ([0; 2], Some(false)); } if d.go(self.to.from) { self.asked = Some(Instant::now()); self.tries += 1; } } return NOT_YET;
        };
        // the game says it has changed long before anything can be seen
        if self.seen.is_none() { if !d.shown().is_empty() { self.seen = Some(Instant::now()); } else if there.elapsed().as_secs_f32() > 9. { return ([0; 2], Some(false)); } return NOT_YET; }
        let t = ago(&self.seen) - 1.; if t < 0. { return NOT_YET; } let keys: Vec<&str> = self.to.keys.split_whitespace().collect(); match keys.get((t / 1.6) as usize) { Some(&"Go") if t % 1.6 < 0.15 => { d.go(s); NOT_YET } Some(k) if t % 1.6 < 0.15 => (bits(k), None), Some(_) => NOT_YET, None => ([0; 2], Some(s == self.to.id)) }
    }
}
/// The entry of the list for what is on screen.
fn here(section: u32, place: &str) -> Option<Screen> { SCREENS.into_iter().find(|s| s.id == section && s.name == place).or_else(|| SCREENS.into_iter().find(|s| s.id == section)) }
const TITLE: u32 = 0x3F;
const MAIN_MENU: &str = "common_w072_title_large_1parts";
/// The menu file a screen is made of, as far as it's known; the others are looked through after it.
pub fn file_of(section: u32) -> &'static str { match section { 0x19..=0x34 | 0x68..=0x77 => "Race", 0x35..=0x3E => "Award", 0x3F..=0x44 => "Title", 0x48..=0x53 => "MenuSingle", 0x54 => "MenuMulti", 0x55..=0x67 => "Globe", 0x7A..=0x84 => "Channel", 0x85..=0x8B => "Event", _ => "MenuOther" } }
/// Which menu file holds a layout, and its path in there.
pub fn find_layout(source: &dyn Fn(&str) -> PathBuf, section: u32, layout: &str) -> Option<(String, String)> {
    let end = format!("/blyt/{layout}.brlyt"); let first = file_of(section);
    std::iter::once(first).chain(crate::menus::FILES.into_iter().filter(|f| *f != first)).find_map(|f| { let at = format!("Scene/UI/{f}.szs"); let a = mkw_formats::archive::Archive::parse(&std::fs::read(source(&at)).ok()?).ok()?; let p = a.entries.iter().find(|e| e.path.ends_with(&end))?.path.clone(); Some((at, p)) })
}
/// The smallest pane under a place, in the units of the screen.
pub fn under(l: &[Shown], at: [f32; 2]) -> Option<(usize, usize)> {
    let inside = |c: &[[f32; 2]; 4]| { let s: Vec<f32> = (0..4).map(|i| { let (a, b) = (c[i], c[(i + 1) % 4]); (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0]) }).collect(); s.iter().all(|v| *v >= 0.) || s.iter().all(|v| *v <= 0.) };
    let size = |c: &[[f32; 2]; 4]| ((c[1][0] - c[0][0]).hypot(c[1][1] - c[0][1])) * ((c[2][0] - c[1][0]).hypot(c[2][1] - c[1][1]));
    l.iter().enumerate().flat_map(|(i, s)| s.panes.iter().enumerate().map(move |(k, p)| (i, k, &p.1))).filter(|x| inside(x.2)).min_by(|a, b| size(a.2).total_cmp(&size(b.2))).map(|x| (x.0, x.1))
}
#[derive(Default, Clone, Copy, PartialEq)]
pub enum Tab { #[default] Race, Menus, Ghosts }
#[derive(Default)]
pub struct Live {
    pub drive: Option<Drive>, job: Option<Job<Res<PathBuf>>>, at: std::sync::Arc<dist::Progress>, tex: Option<egui::TextureHandle>, pub shown: Vec<Shown>, looked: f64, picking: bool, narrow: bool, quiet: bool,
    pub trip: Option<Trip>, pub section: Option<u32>, pub seen: bool, pub chosen: Option<(String, String)>, since: Option<Instant>, saved: bool, pub fps: f32, /** The way there failed once, and the game was started anew for it. */ again: bool, /** The entry of the list gone to last; several share a number. */ place: &'static str,
    pub race: Option<Race>, pub hud: Hud, pub pads: Pads, /** Who drives is being chosen over the running game. */ pub garage: bool, /** The list on the left. */ pub tab: Tab, pub find: String, pub full: bool, pub was_full: bool, /** Since when another page is open, and whether the race has to be paused for it. */ left: Option<(Instant, bool)>,
}
impl Live { pub fn job_idle(&self) -> bool { self.job.is_none() } }
/// A folder of its own for the game's settings and saves, with a copy of the player's save so that everything they unlocked is there.
pub fn home(set: &crate::settings::Settings) -> PathBuf {
    let u = std::path::absolute(crate::settings::crash_file().with_file_name("Live game")).unwrap_or_default().join("User"); let end = &format!("Wii/{}", play::save_end()); let to = u.join(end);
    if !to.is_file() && let Some(from) = [play::save_file(&set.dolphin), crate::settings::crash_file().with_file_name("Test game").join("User").join(end)].iter().find(|p| p.is_file()) { _ = std::fs::create_dir_all(to.parent().unwrap()); _ = std::fs::copy(from, &to); } u
}
/// What the keyboard and an Xbox controller hold down.
fn held(ctx: &egui::Context, keys: bool, g: Option<XINPUT_GAMEPAD>, gas: bool) -> ([u8; 2], [f32; 2]) {
    let (mut on, mut stick) = ([0u8; 2], [0f32; 2]); let mut press = |n: &str| { let b = BUTTONS.iter().find(|b| b.0 == n).unwrap(); on[b.1] |= b.2; };
    if keys { ctx.input(|i| {
        for (k, n) in [(Key::Enter, "A"), (Key::X, "A"), (Key::Backspace, "B"), (Key::Z, "B"), (Key::Space, "L"), (Key::C, "X"), (Key::P, "Start"), (Key::ArrowUp, "Up"), (Key::ArrowDown, "Down"), (Key::ArrowLeft, "Left"), (Key::ArrowRight, "Right")] { if i.key_down(k) { press(n); } }
        if i.modifiers.shift { press("R"); }
        for (k, a, v) in [(Key::ArrowLeft, 0, -1.), (Key::ArrowRight, 0, 1.), (Key::ArrowUp, 1, 1.), (Key::ArrowDown, 1, -1.)] { if i.key_down(k) { stick[a] += v; } }
    }); }
    if let Some(g) = g { let (o, st) = mapped(&g, gas); for k in 0..2 { on[k] |= o[k]; if st[k] != 0. { stick[k] = st[k]; } } }
    (on, stick)
}
impl App {
    pub fn live_busy(&self) -> bool { self.live.job.is_some() }
    /// Builds what is open and starts the game with it, unseen.
    pub fn live_start(&mut self, ctx: &egui::Context) {
        if self.live.job.is_some() || !self.dolphin_ready(ctx) { return; }
        self.keep_shared(ctx); if self.cups.open.is_none() { self.look_for_dists(); }
        let d = self.cups.open.as_ref().map(|o| o.1.clone()).unwrap_or_else(|| Dist { name: "Live".into(), ..Default::default() });
        let mut d = d; let race = self.live.race.is_some(); if race { for n in &self.set.play.code { if !d.code_mods.contains(n) { d.code_mods.push(n.clone()); } } match self.race_entry() { Ok(e) => { let n = d.cups.iter().map(|c| c.tracks.len()).sum::<usize>(); d.cups.push(dist::Cup { name: "Live".into(), tracks: vec![e] }); d.start = dist::Start::Track(n as u32); } Err(e) => { self.live.race = None; return self.say(ctx, e); } } }
        let l = &mut self.live; l.drive = None; l.seen = false; l.garage = false; l.hud = Default::default(); l.shown.clear(); if race { l.trip = None; } else if l.trip.is_none() { l.trip = l.section.and_then(|s| here(s, l.place)).map(Trip::new); } else if let Some(t) = &l.trip { l.trip = Some(Trip::new(t.to)); } l.section = None; l.at = Default::default(); let at = l.at.clone();
        let (game, pics) = (self.set.game.clone(), self.set.library.join("previews")); let out = std::path::absolute(self.set.output.join(dist::folder(&d.name))).unwrap_or_default();
        let o = play::Options { pad: play::Pad::GameCube, live: true, race, cpus: if race && self.live.race.as_ref().is_some_and(|r| r.at.is_some()) { 0 } else { self.set.play.cpus }, lot: self.lot, ..self.set.play.clone() }; let mut o = o; if let Some(r) = &self.live.race { (o.way, o.ghost) = (r.way, r.ghost.clone()); if r.way == play::Way::Watch && let Some(g) = &self.ghosts.watched { (o.character, o.vehicle) = (g.character().min(23), g.vehicle().min(35)); } self.ghosts.kept = false; }
        self.live.job = Some(Job::start(ctx, "Getting the game ready", move || dist::build(&d, &game, &pics, &out, &o, &at).map(|b| b.start)));
    }
    pub fn live_stop(&mut self) { let l = &mut self.live; l.drive = None; l.hud = Default::default(); l.garage = false; l.section = None; l.seen = false; l.shown.clear(); l.trip = None; }
    /// From a race the way to a menu begins with a new start: no license was chosen in it.
    pub fn live_go(&mut self, to: Screen) { if self.live.race.take().is_some() { self.live.drive = None; } self.live.trip = Some(Trip::new(to)); self.live.again = false; self.live.chosen = None; }
    pub fn poll_live(&mut self, ctx: &egui::Context) {
        if let Some(r) = finished(&mut self.live.job) {
            let user = home(&self.set); self.live.saved = user.join("Wii").join(play::save_end()).is_file();
            let sound = if self.live.quiet || std::env::var_os("MKW_STUDIO_MUTE").is_some() { 0 } else { (self.set.volume * 100.) as u32 };
            match r.and_then(|f| Drive::start(&self.set.dolphin, &f, &user, Some(sound))) { Ok(d) => { self.live.drive = Some(d); self.live.since = Some(Instant::now()); } Err(e) => self.say(ctx, e) }
        }
        let Some(d) = &mut self.live.drive else { return };
        if !d.running() { self.live_stop(); let s = if self.live.race.is_some() { "The game stopped by itself. This track or something it uses may be the cause: Problems on the track's page may say more" } else { "The game stopped by itself. A change in this distribution may be the cause" }; return self.say(ctx, s); }
        // away from the page a race waits, and nobody holds the buttons
        if matches!(self.page, Page::Live | Page::Code) { if self.live.left.take().is_some() { self.live.hud.back = Some(Instant::now()); } return; } let laps = self.live.race.as_ref().map_or(0, |r| r.laps); let on = self.live.hud.driving(laps); let (t, pause) = *self.live.left.get_or_insert((Instant::now(), on));
        let push = pause && t.elapsed().as_millis() < 150; if push { ctx.request_repaint(); } d.pad(if push { bits("Start") } else { [0; 2] }, [0.; 2]);
    }
    /// Takes the newest picture, passes on the buttons and goes where it was asked to.
    fn live_tick(&mut self, ctx: &egui::Context, keys: bool) {
        let now = ctx.input(|i| i.time); let (mut stuck, mut anew) = (false, false); let l = &mut self.live; let Some(d) = &mut l.drive else { return }; ctx.request_repaint();
        if let Some(b) = d.frame() {
            if !l.seen && b.chunks_exact(400).any(|p| p[0] > 60 || p[1] > 60 || p[2] > 60) { l.seen = true; }
            let i = egui::ColorImage::from_rgba_unmultiplied([608, 456], &b); match &mut l.tex { Some(t) => t.set_partial([0, 0], i, egui::TextureOptions::LINEAR), None => l.tex = Some(ctx.load_texture("live", i, egui::TextureOptions::LINEAR)) }
        }
        l.fps = l.fps * 0.95 + 0.05 / ctx.input(|i| i.stable_dt).max(0.001);
        let laps = l.race.as_ref().map_or(0, |r| r.laps); if l.race.is_some() { l.hud.take(&d.state()); } let over = l.race.as_ref().is_some_and(|r| r.way != play::Way::Race && l.hud.lap > r.laps as u16);
        let front = ctx.input(|i| i.focused); let mut g = l.pads.read().filter(|_| l.pads.fake.is_some() || front);
        // split screen: everyone has a controller, or the first player has the keyboard
        let n = if l.race.as_ref().is_some_and(|r| r.way == play::Way::Race) { self.set.play.players.clamp(1, 4) as usize } else { 1 };
        if n > 1 { let mut all: Vec<_> = l.pads.more(n - 1).into_iter().filter(|_| front).collect(); if all.len() < n - 1 && let Some(first) = g.take() { all.insert(0, first); } for i in 1..n { let (on, stick) = all.get(i - 1).map_or_else(Default::default, |g| crate::race::mapped(g, self.set.triggers && l.hud.driving(laps))); d.pad_as(i, on, stick); } }
        l.pads.note(g); let again = l.race.is_some() && l.pads.now & 0x20 > 0; let gas = self.set.triggers && l.hud.driving(laps); let (mut on, mut stick) = if l.garage { ([0; 2], [0.; 2]) } else { held(ctx, keys, g, gas) }; let up = l.since.map_or(0., |s| s.elapsed().as_secs_f32());
        // the very first start makes a save file, which wants to be agreed to
        if !l.saved { if up < 45. && (up * 2.) as u32 % 3 == 0 { on[1] |= 0x40; } let f = home(&self.set).join("Wii").join(play::save_end()); anew = std::fs::metadata(f).is_ok_and(|m| m.len() >= 0x2B_C000 && m.modified().is_ok_and(|w| w.elapsed().is_ok_and(|e| e.as_secs() >= 3))); }
        // the flight over the track is skipped
        if l.race.is_some() && !l.hud.begun && l.section.is_some() { (on, stick) = (if up % 0.8 < 0.12 { bits("A") } else { [0; 2] }, [0.; 2]); for i in 1..n { d.pad_as(i, on, stick); } }
        let late = l.race.is_some() && l.hud.late(up); let lost = l.hud.again.is_some_and(|t| t.elapsed().as_secs() > 15); if l.saved && let Some(t) = &mut l.trip { let (b, end) = t.step(d); on = b; match end { Some(true) => { l.place = t.to.name; l.trip = None; } Some(false) => if l.again { l.trip = None; l.again = false; stuck = true; } else { l.again = true; anew = true; }, None => {} } }
        d.pad(on, stick);
        // some screens leave the game in a state it doesn't come out of; a new start takes three seconds
        if anew || lost { return self.live_start(ctx); } if again { return self.race_again(ctx); } if late { return self.say(ctx, "The race hasn't begun after 45 seconds. This track may be more than the game can take"); } if stuck { return self.say(ctx, "The game doesn't open this screen just now"); }
        if now - l.looked < 0.12 { return; } l.looked = now; l.section = d.section();
        l.shown = d.shown(); if over && !self.ghosts.kept { self.keep_run(ctx); }
    }
    /// Opens the part of the menu that was clicked in the editor.
    pub fn live_edit(&mut self, layout: &str, pane: &str) -> bool {
        let g = |a: &str| self.file_source(a).0; let Some((at, path)) = find_layout(&g, self.live.section.unwrap_or(0), layout) else { return false };
        self.files_kind(2); self.open_file(&at); self.menu.off = false; self.show_screen(&path); if self.menu.layout.as_ref().is_some_and(|l| l.root.find(pane).is_some()) { self.menu.sel = Some(pane.into()); } self.page = Page::Files; true
    }
    pub fn live_page(&mut self, ui: &mut Ui) {
        let q = p(); let ctx = ui.ctx().clone(); let mut go = None;
        egui::Panel::left("live screens").default_size(270.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
            ui.horizontal(|ui| for (k, n) in [(Tab::Race, "Race"), (Tab::Ghosts, "Ghosts"), (Tab::Menus, "Menus")] { if ui.selectable_label(self.live.tab == k, egui::RichText::new(n).font(bold(16.))).clicked() { self.live.tab = k; } }); ui.add_space(6.);
            match self.live.tab { Tab::Race => return self.race_list(ui), Tab::Ghosts => return self.ghost_list(ui), Tab::Menus => {} } note(ui, "Pick a screen to go straight there."); ui.add_space(4.);
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| { let mut group = ""; for s in SCREENS { if s.group != group { group = s.group; head(ui, group); } if item(ui, ic::MONITOR_PLAY, q.accent, s.name, if self.live.trip.as_ref().is_some_and(|t| t.to == s) { "..." } else { "" }, self.live.section.and_then(|n| here(n, self.live.place)) == Some(s)).clicked() { go = Some(s); } } });
        });
        if let Some(n) = go { self.live_go(n); if self.live.drive.is_none() { self.live_start(&ctx); } }
        egui::Panel::right("live side").default_size(300.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| if self.ghost_shown() { self.ghost_side(ui, &ctx) } else { self.live_side(ui, &ctx) });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back).inner_margin(14)).show(ui, |ui| self.live_view(ui, &ctx));
    }
    fn live_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        if self.live.tab == Tab::Ghosts && self.ghosts.open.is_some() && wide(ui, &format!("{}  Back to the ghost", ic::GHOST)).clicked() { self.ghosts.game = false; }
        title(ui, "The game"); let name = self.cups.open.as_ref().map(|o| o.1.name.clone());
        note(ui, match &name { Some(n) => format!("Mario Kart Wii with {n}, as it really is. Nobody sees it but you, and it closes with the studio."), None => "Mario Kart Wii as it came. Open a distribution to see yours.".into() }); ui.add_space(6.);
        if self.live.drive.is_none() {}
        else {
            if !self.live.garage && self.driver_cards(ui) { self.live.garage = true; }
            if wide(ui, &format!("{}  Full screen   F11", ic::CORNERS_OUT)).clicked() { self.live.full = true; }
            if self.live.race.is_some() { self.race_side(ui, ctx); } else if wide(ui, &format!("{}  Show my changes   F5", ic::ARROWS_CLOCKWISE)).on_hover_text("Starts the game again with everything you changed, and comes back to this screen").clicked() { self.live_start(ctx); }
            if wide(ui, &format!("{}  Stop", ic::STOP)).clicked() { self.live_stop(); }
        }
        let mut loud = !self.live.quiet; if ui.checkbox(&mut loud, "Sound").on_hover_text("From the next start").changed() { self.live.quiet = !loud; }
        let mut wide_ = !self.live.narrow; if ui.checkbox(&mut wide_, "Widescreen").changed() { self.live.narrow = !wide_; }
        head(ui, "Controller"); note(ui, if self.live.pads.here() { "Your Xbox controller is connected." } else { "No Xbox controller found. Plug one in any time." });
        if ui.checkbox(&mut self.set.triggers, "Triggers are gas and brake").on_hover_text("While racing: right trigger drives, left brakes, A or the right shoulder drifts, B or the left shoulder uses the item. Off: A drives, B brakes, right trigger drifts, left trigger uses the item").changed() { _ = self.set.save(); }
        note(ui, if self.set.triggers { "RT gas, LT brake, A drift, B item, X look back, cross for tricks, View races again" } else { "A gas, B brake, RT drift, LT item, X look back, cross for tricks, View races again" });
        head(ui, "Change what you see"); ui.checkbox(&mut self.live.picking, "Click parts to change them").on_hover_text("Hold Ctrl for the same without this switch");
        if let Some((l, n)) = self.live.chosen.clone() { note(ui, format!("{}: {n}", crate::menus::words(&l))); if wide(ui, &format!("{}  Change this part", ic::PENCIL_SIMPLE)).clicked() && !self.live_edit(&l, &n) { self.say(ctx, "This part isn't in any menu file the studio knows"); } }
        head(ui, "Keys"); for (k, t) in [("Arrows", "Choose, steer"), ("Enter, X", "OK, drive"), ("Backspace, Z", "Back, brake"), ("Shift", "Drift"), ("Space", "Item"), ("C", "Look back"), ("P", "Pause")] { ui.horizontal(|ui| { key(ui, k); ui.label(dim(t)); }); }
        if self.live.drive.is_some() { note(ui, format!("{:.0} pictures a second", self.live.fps)); }
    }
    /// Nothing but the game.
    pub fn live_full(&mut self, ui: &mut Ui, ctx: &egui::Context) { self.live_view(ui, ctx); if ctx.input(|i| i.pointer.time_since_last_movement()) > 2. { ctx.set_cursor_icon(egui::CursorIcon::None); } else { ui.painter().text(ui.max_rect().right_top() + vec2(-16., 14.), Align2::RIGHT_TOP, "Esc leaves the full screen", body(14.), Color32::WHITE); } }
    /// The game alone, for another page.
    pub fn live_small(&mut self, ui: &mut Ui, ctx: &egui::Context) { self.live.garage = false; self.live_view(ui, ctx); }
    fn live_view(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        if self.ghost_shown() { if self.live.drive.is_some() { let d = self.live.hud.driving(self.live.race.as_ref().map_or(0, |r| r.laps)); if d { if let Some(g) = &self.live.drive { g.pad(bits("Start"), [0.; 2]); } } else { self.live_tick(ctx, false); } } return self.ghost_view(ui, ctx); }
        if self.live.job.is_none() && (self.live.drive.is_none() || self.live.garage) {
            if self.live.drive.is_some() { self.live_tick(ctx, false); } else { let l = &mut self.live; let g = l.pads.read().filter(|_| l.pads.fake.is_some() || ctx.input(|i| i.focused)); l.pads.note(g); ctx.request_repaint_after(std::time::Duration::from_millis(30)); }
            let b = self.live.pads.now; if b > 0 { self.cast_pad(b); } return self.garage_page(ui);
        }
        let q = p(); let all = ui.available_rect_before_wrap(); let shape = if self.live.narrow { 4. / 3. } else { 16. / 9. }; let size = if all.width() / all.height() > shape { vec2(all.height() * shape, all.height()) } else { vec2(all.width(), all.width() / shape) };
        let r = Rect::from_center_size(all.center(), size); let resp = ui.allocate_rect(r, Sense::click()); if resp.clicked() { resp.request_focus(); } if resp.has_focus() { ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: false })); } let typing = ctx.text_edit_focused();
        ui.painter().rect_filled(r, 10., Color32::BLACK); let say = |ui: &Ui, s: String, y: f32| ui.painter().text(r.center() + vec2(0., y), Align2::CENTER_CENTER, s, body(17.), Color32::from_gray(200));
        if self.live.job.is_some() { let a = &self.live.at; let s = a.what.lock().unwrap().clone(); say(ui, format!("Building your version. {s}"), 0.); ctx.request_repaint_after(std::time::Duration::from_millis(100)); return; }
        if self.live.drive.is_none() { return; }
        self.live_tick(ctx, !typing);
        if !self.live.seen { say(ui, "The game is starting".into(), 0.); return; }
        if let Some(t) = &self.live.tex { ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE); }
        if self.live.trip.is_some() { ui.painter().text(r.center_bottom() - vec2(0., 16.), Align2::CENTER_BOTTOM, "Going there", bold(15.), Color32::WHITE); }
        // parts under the mouse
        if !(self.live.picking || ctx.input(|i| i.modifiers.ctrl)) { return; }
        let units = crate::menus::screen_size(!self.live.narrow); let to = |c: [f32; 2]| -> Pos2 { r.center() + vec2(c[0] * r.width() / units.x, -c[1] * r.height() / units.y) };
        if let Some(m) = resp.hover_pos() {
            let at = [(m.x - r.center().x) * units.x / r.width(), -(m.y - r.center().y) * units.y / r.height()];
            if let Some((i, k)) = under(&self.live.shown, at) {
                let s = &self.live.shown[i]; let (n, c) = &s.panes[k]; ui.painter().add(Shape::closed_line(c.iter().map(|c| to(*c)).collect(), Stroke::new(2., q.accent)));
                let tip = format!("{}: {n}", crate::menus::words(&s.layout)); let g = ui.painter().layout_no_wrap(tip, bold(13.), Color32::WHITE); let b = Rect::from_min_size(m + vec2(14., 14.), g.size() + vec2(14., 8.)); ui.painter().rect_filled(b, 6., Color32::from_black_alpha(210)); ui.painter().galley(b.min + vec2(7., 4.), g, Color32::WHITE);
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand); if resp.clicked() { let (l, n) = (s.layout.clone(), n.clone()); self.live.chosen = Some((l.clone(), n.clone())); if !self.live_edit(&l, &n) { self.say(ctx, "This part isn't in any menu file the studio knows"); } }
            }
        }
    }
}
#[cfg(test)]
mod tests { use super::*; #[test] fn the_smallest_part_is_found() { let sq = |s: f32| [[-s, s], [s, s], [s, -s], [-s, -s]]; let l = vec![Shown { layout: "a".into(), panes: vec![("big".into(), sq(50.)), ("small".into(), sq(5.))] }]; assert_eq!(under(&l, [1., 1.]), Some((0, 1))); assert_eq!(under(&l, [20., 1.]), Some((0, 0))); assert_eq!(under(&l, [80., 1.]), None); } }
