//! Time trial ghosts: a shelf of them, their times and buttons on a timeline to change, two of them compared, and racing
//! against one or watching it drive in the real game. Own runs are kept here too.
use std::path::{Path, PathBuf};
use std::time::Instant;

use egui::{Align2, Color32, CornerRadius, Key, Modifiers, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use glam::Vec3;
use mkw_formats::ghost::{BRAKE, DRIFT, Frame, GAS, Ghost, ITEM, clock, from_clock};
use serde::{Deserialize, Serialize};

use crate::dist::Entry;
use crate::live::Tab;
use crate::play::{CHARACTERS, SLOTS, VEHICLES, Way};
use crate::race::{From, Race};
use crate::theme::{icon as ic, *};
use crate::view::{Over, fade};
use crate::{App, Page};

type Res<T> = Result<T, String>;
/// Pictures a second, and how many of them pass before the start signal.
pub const RATE: f32 = 59.94;
pub const LEAD: usize = 240;
pub fn second(f: f32) -> f32 { (f - LEAD as f32) / RATE }
pub fn frame_at(s: f32) -> f32 { s * RATE + LEAD as f32 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Row { Gas, Brake, Drift, Item, Steer, Lean, Trick }
pub const ROWS: [(Row, &str, &str); 7] = [(Row::Gas, "Gas", "A"), (Row::Brake, "Brake", "B: also hops and backs up"), (Row::Drift, "Drift", "Hop and drift; with gas on the start line, the boost"), (Row::Item, "Item", "Uses a mushroom"), (Row::Steer, "Steering", "Left is up, right is down"), (Row::Lean, "Lean", "The stick forward and back: wheelies on some controllers, flying in the glide"), (Row::Trick, "Tricks", "Up also starts a wheelie on a bike")];
pub const TRICKS: [&str; 5] = ["None", "Up", "Down", "Left", "Right"];
impl Row {
    fn bit(self) -> Option<u8> { Some(match self { Row::Gas => GAS, Row::Brake => BRAKE, Row::Drift => DRIFT, Row::Item => ITEM, _ => return None }) }
    pub fn most(self) -> u8 { match self { Row::Steer | Row::Lean => 14, Row::Trick => 4, _ => 1 } }
    pub fn of(self, f: &Frame) -> u8 { match self { Row::Steer => f.x, Row::Lean => f.y, Row::Trick => f.trick, r => (f.on & r.bit().unwrap() > 0) as u8 } }
    pub fn set(self, f: &mut Frame, v: u8) { let v = v.min(self.most()); match self { Row::Steer => f.x = v, Row::Lean => f.y = v, Row::Trick => f.trick = v, r => { let b = r.bit().unwrap(); if v > 0 { f.on |= b } else { f.on &= !b } } } }
    pub fn named(n: &str) -> Res<Self> { ROWS.iter().find(|r| r.1.eq_ignore_ascii_case(n)).map(|r| r.0).ok_or_else(|| format!("There's no row \"{n}\". There are: {}.", ROWS.map(|r| r.1).join(", "))) }
}
/// Sets a row between two moments, sliding from one value to the other. Both ends are included.
pub fn paint(g: &mut Ghost, r: Row, a: (usize, u8), b: (usize, u8)) {
    let (a, b) = if a.0 <= b.0 { (a, b) } else { (b, a) }; let n = (b.0 - a.0).max(1) as f32;
    for i in a.0..=b.0.min(g.frames.len().saturating_sub(1)) { let k = (i - a.0) as f32 / n; r.set(&mut g.frames[i], (a.1 as f32 + (b.1 as f32 - a.1 as f32) * k).round() as u8); }
}
/// Evens out the steering of a stretch. `n` pictures to each side count.
pub fn smooth(g: &mut Ghost, a: usize, b: usize, n: usize) {
    let was: Vec<f32> = g.frames.iter().map(|f| f.x as f32).collect(); let b = b.min(was.len());
    for i in a..b { let (l, h) = (i.saturating_sub(n), (i + n + 1).min(was.len())); g.frames[i].x = (was[l..h].iter().sum::<f32>() / (h - l) as f32).round() as u8; }
}
/// Every stretch in which a row stays the same: from, to (not included), value.
pub fn stretches(g: &Ghost, r: Row) -> Vec<(usize, usize, u8)> {
    let mut o: Vec<(usize, usize, u8)> = vec![]; for (i, f) in g.frames.iter().enumerate() { let v = r.of(f); match o.last_mut() { Some(l) if l.2 == v => l.1 = i + 1, _ => o.push((i, i + 1, v)) } } o
}
/// What the game or the rankings would mind.
pub fn faults(g: &Ghost) -> Vec<String> {
    let mut o = vec![]; let laps: u32 = g.laps().iter().sum(); if laps.abs_diff(g.time()) > 5 { o.push(format!("The laps add up to {}, but the whole time is {}.", clock(laps), clock(g.time()))); }
    let need = frame_at(g.time() as f32 / 1000.); if (g.frames.len() as f32) < need - 2. { o.push(format!("The buttons end after {:.1} seconds, before the time is up. The ghost would let go of everything there.", second(g.frames.len() as f32).max(0.))); }
    if CHARACTERS.get(g.character() as usize).is_none_or(|c| g.vehicle() > 35 || g.vehicle() % 3 != c.1) { o.push("This driver can't ride this vehicle. The game stops with such a pair.".into()); }
    if let Err(e) = g.plain() { o.push(e); } o
}
/// How two ghosts differ: thousandths of a second for each lap, the share of time in which they press the same, and where they part first.
pub struct Differ { pub laps: Vec<i32>, pub same: f32, pub first: Option<usize> }
pub fn compare(a: &Ghost, b: &Ghost) -> Differ {
    let n = a.frames.len().min(b.frames.len()); let same = a.frames.iter().zip(&b.frames).filter(|(x, y)| x == y).count();
    Differ { laps: a.laps().iter().zip(b.laps()).map(|(x, y)| *x as i32 - y as i32).collect(), same: same as f32 / n.max(1) as f32, first: a.frames.iter().zip(&b.frames).position(|(x, y)| x != y) }
}
/// The game's courses in the order of its cups, which is how its own ghosts are numbered.
pub const CUPS: [u32; 32] = [8, 1, 2, 4, 0, 5, 6, 7, 9, 15, 3, 11, 10, 14, 12, 13, 31, 25, 24, 30, 27, 26, 29, 28, 16, 17, 18, 19, 20, 21, 22, 23];
/// Where the game looks for the ghost of a course that comes with it. Set 0 has the slower ones.
pub fn staff_place(course: u32, set: usize) -> String { let n = CUPS.iter().position(|c| *c == course).unwrap_or(0); format!("Race/TimeAttack/ghost{0}/ghost{0}_comp_{n:02}.rkg", set + 1) }
/// A ghost as the game wants its own: for this course, and marked as one of its own.
pub fn as_staff(g: &Ghost, course: u32, set: usize) -> Vec<u8> { let mut g = g.clone(); g.set_course(course); g.set_kind(37 + set as u32); g.write() }
/// What else is known of a ghost: the track it was driven on, and the line it took.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Side { pub track: Option<PathBuf>, pub line: Vec<(f32, [f32; 3])> }
/// The same buttons and driver always have the same side file, wherever the ghost lies.
fn mark(g: &Ghost) -> String { let mut h = 0xCBF2_9CE4_8422_2325u64; let mut eat = |b: u8| h = (h ^ b as u64).wrapping_mul(0x100_0000_01B3); for f in &g.frames { for b in [f.on, f.x, f.y, f.trick] { eat(b); } } eat(g.character() as u8); eat(g.vehicle() as u8); format!("{h:016x}") }
pub fn home(lib: &Path) -> PathBuf { lib.join("ghosts") }
pub fn side(lib: &Path, g: &Ghost) -> Side { std::fs::read(home(lib).join("lines").join(mark(g) + ".json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
pub fn keep_side(lib: &Path, g: &Ghost, s: &Side) -> Res<()> { let d = home(lib).join("lines"); std::fs::create_dir_all(&d).map_err(|e| e.to_string())?; crate::vfs::write_safely(&d.join(mark(g) + ".json"), &serde_json::to_vec(s).map_err(|e| e.to_string())?) }
/// A place for a new ghost on the shelf.
pub fn free_place(lib: &Path, name: &str) -> PathBuf { let n: String = name.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '-' } else { c }).collect(); let d = home(lib); (1..).map(|k| d.join(if k == 1 { format!("{n}.rkg") } else { format!("{n} {k}.rkg") })).find(|p| !p.exists()).unwrap() }
pub fn read(p: &Path) -> Res<Ghost> { Ghost::parse(&std::fs::read(p).map_err(|e| format!("Couldn't read {}: {e}", p.display()))?) }
/// Where a line is at a time.
pub fn on_line(l: &[(f32, [f32; 3])], t: f32) -> Option<Vec3> { let i = l.partition_point(|x| x.0 <= t); let b = l.get(i).or(l.last())?; let a = l.get(i.saturating_sub(1))?; let k = if b.0 > a.0 { ((t - a.0) / (b.0 - a.0)).clamp(0., 1.) } else { 0. }; Some(Vec3::from(a.1).lerp(b.1.into(), k)) }

#[derive(Clone)]
pub struct Card { pub path: PathBuf, pub group: usize, pub title: String, pub time: u32, pub driver: (u32, u32), pub course: u32 }
const GROUPS: [&str; 3] = ["Yours", "The game's, normal", "The game's, expert"];
/// Yours first, then the 64 that come with the game.
pub fn shelf(lib: &Path, files: &Path) -> Vec<Card> {
    let mut o = vec![];
    for (k, d) in [home(lib), files.join("Race/TimeAttack/ghost1"), files.join("Race/TimeAttack/ghost2")].into_iter().enumerate() {
        let mut l: Vec<Card> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("rkg"))).filter_map(|p| { let g = read(&p).ok()?; let stem = p.file_stem()?.to_string_lossy().into_owned(); Some(Card { title: if k > 0 { SLOTS.get(g.course() as usize).map_or(stem, |s| s.0.into()) } else { stem }, group: k, time: g.time(), driver: (g.character(), g.vehicle()), course: g.course(), path: p }) }).collect();
        l.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())); o.extend(l);
    } o
}
pub struct Open { pub path: PathBuf, /** One of the game's, or from elsewhere: saving makes a copy on the shelf. */ pub guest: bool, pub name: String, pub ghost: Ghost, saved: Ghost, undo: Vec<Ghost>, redo: Vec<Ghost>, pub side: Side, times: Vec<String> }
impl Open {
    fn new(path: PathBuf, name: String, guest: bool, ghost: Ghost, side: Side) -> Self { Self { times: ghost.laps().into_iter().map(clock).collect(), path, guest, name, saved: ghost.clone(), ghost, undo: vec![], redo: vec![], side } }
    pub fn changed(&self) -> bool { self.ghost != self.saved }
    pub fn mark(&mut self) { self.redo.clear(); if self.undo.last() != Some(&self.ghost) { self.undo.push(self.ghost.clone()); } if self.undo.len() > 100 { self.undo.remove(0); } }
    pub fn step(&mut self, back: bool) { let (a, b) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) }; let Some(g) = a.pop() else { return }; b.push(std::mem::replace(&mut self.ghost, g)); self.times = self.ghost.laps().into_iter().map(clock).collect(); }
}
#[derive(Clone, Copy, PartialEq)]
enum Pull { Range(usize), Paint(Row, usize, u8), Slide(f32, f32), Cursor }
pub struct Ghosts {
    pub open: Option<Open>, pub other: Option<(String, Ghost, Side)>, pub shelf: Vec<Card>, looked: Option<Instant>, choosing: bool,
    from: f32, wide: f32, pub at: f32, pub playing: bool, pub range: Option<(usize, usize)>, clip: Vec<Frame>, pull: Option<Pull>, brush: u8,
    /** The line is drawn on the open track. */
    pub show: bool, /** The running game was asked for from here. */ pub game: bool, /** The run or the line of this race is safe. */ pub kept: bool, /** The ghost that's being watched. */ pub watched: Option<Ghost>,
}
impl Default for Ghosts { fn default() -> Self { Self { open: None, other: None, shelf: vec![], looked: None, choosing: false, from: 0., wide: 0., at: LEAD as f32, playing: false, range: None, clip: vec![], pull: None, brush: 1, show: false, game: false, kept: false, watched: None } } }

const COLOURS: [Color32; 4] = [Color32::from_rgb(0x3E, 0xC4, 0x6D), Color32::from_rgb(0xE8, 0x5D, 0x52), Color32::from_rgb(0x4F, 0x9D, 0xF2), Color32::from_rgb(0xD9, 0x6B, 0xE0)];
const LEFT: f32 = 78.;
impl App {
    pub fn open_ghost(&mut self, ctx: &egui::Context, p: &Path) {
        let guest = p.parent() != Some(&home(&self.set.library)); let staff = guest && p.starts_with(self.set.files());
        match read(p) { Ok(g) => { let name = if staff { format!("{} staff ghost", SLOTS.get(g.course() as usize).map_or("The", |s| s.0)) } else { p.file_stem().unwrap_or_default().to_string_lossy().into_owned() }; let s = side(&self.set.library, &g); let w = &mut self.ghosts; w.open = Some(Open::new(p.into(), name, guest, g, s)); (w.wide, w.at, w.range, w.playing, w.game) = (0., LEAD as f32, None, false, false); } Err(e) => self.say(ctx, e) }
    }
    pub fn save_ghost(&mut self, ctx: &egui::Context) {
        let lib = self.set.library.clone(); let Some(o) = &mut self.ghosts.open else { return }; let name = if o.name.trim().is_empty() { "Ghost" } else { o.name.trim() }; let same = !o.guest && o.path.file_stem().is_some_and(|s| s.to_string_lossy() == name);
        let to = if same { o.path.clone() } else { free_place(&lib, name) }; let r = std::fs::create_dir_all(home(&lib)).map_err(|e| e.to_string()).and_then(|()| crate::vfs::write_safely(&to, &o.ghost.write())).and_then(|()| keep_side(&lib, &o.ghost, &o.side));
        // a new name for one of yours moves it
        if r.is_ok() { if !same && !o.guest { _ = std::fs::remove_file(&o.path); } o.saved = o.ghost.clone(); o.guest = false; o.name = to.file_stem().unwrap_or_default().to_string_lossy().into_owned(); o.path = to; } self.ghosts.looked = None; self.say(ctx, match r { Ok(()) => "The ghost is on your shelf".into(), Err(e) => e });
    }
    /// The track a ghost belongs to: where it was driven, or the game's course it names.
    pub fn ghost_track(&self, o: &Open) -> From {
        let own = o.side.track.as_ref().filter(|p| p.is_file()); if let Some(p) = own { if self.course.as_ref().is_some_and(|c| &c.path == p) { return From::Open; } return From::Entry(self.lib.find(p).map_or_else(|| Entry { file: p.clone(), name: crate::library::label(p), ..Default::default() }, |t| Entry { file: t.path.clone(), name: t.name.clone(), slot: t.slot.unwrap_or(crate::dist::AUTO), ..Default::default() })); }
        let s = SLOTS[(o.ghost.course() as usize).min(31)]; From::Entry(Entry { file: self.set.files().join(format!("Race/Course/{}.szs", s.1)), name: s.0.into(), slot: o.ghost.course() as u8, ..Default::default() })
    }
    pub fn race_ghost(&mut self, ctx: &egui::Context, watch: bool, here: bool) {
        let Some(o) = &self.ghosts.open else { return }; let from = if here { From::Open } else { self.ghost_track(o) }; if let Some(f) = faults(&o.ghost).into_iter().find(|f| f.contains("can't ride") || f.contains("too many")) { return self.say(ctx, f); }
        let b = match o.ghost.plain() { Ok(b) => b, Err(e) => return self.say(ctx, e) }; let g = o.ghost.clone(); self.ghosts.watched = watch.then_some(g); self.ghosts.game = true; self.ghosts.playing = false;
        let name = match &from { From::Open => { let Some(c) = &self.course else { return self.say(ctx, "Open a track first") }; c.name.clone() } From::Entry(e) => e.name.clone() };
        self.page = Page::Live; self.live.race = Some(Race { from, name, at: None, laps: 0, way: if watch { Way::Watch } else { Way::Against }, ghost: b }); self.live.trip = None; self.ghosts.kept = false; self.live_start(ctx);
    }
    /// Keeps what a finished time trial left behind: the player's own run, or the line of the ghost that was watched.
    pub fn keep_run(&mut self, ctx: &egui::Context) {
        let Some(r) = self.live.race.as_ref().filter(|r| r.way != Way::Race && self.live.hud.begun && self.live.hud.lap > r.laps as u16) else { return }; if self.ghosts.kept || r.at.is_some() { return; } let Some(d) = &mut self.live.drive else { return };
        let track = match &r.from { From::Open => self.course.as_ref().map(|c| c.path.clone()), From::Entry(e) => Some(e.file.clone()) }; let mut s = Side { track, line: d.trail.iter().step_by(3).copied().collect() }; let (lib, name, way) = (self.set.library.clone(), r.name.clone(), r.way);
        if way == Way::Watch { self.ghosts.kept = true; let Some(g) = &self.ghosts.watched else { return }; s.line.retain(|p| p.0 <= g.time() as f32 / 1000. + 0.1); let e = keep_side(&lib, g, &s); if let Some(o) = self.ghosts.open.as_mut().filter(|o| o.ghost.frames == g.frames) { o.side = s; } return self.say(ctx, match e { Ok(()) => "The ghost's line is known now. Show it on the track from its page".into(), Err(e) => e }); }
        // the game writes the run down a moment after the finish
        let Some(g) = d.own_ghost() else { return }; self.ghosts.kept = true; s.line.retain(|p| p.0 <= g.time() as f32 / 1000. + 0.1); let t = clock(g.time()); let to = free_place(&lib, &format!("{name} {}", t.replace(':', "-")));
        let e = std::fs::create_dir_all(home(&lib)).map_err(|e| e.to_string()).and_then(|()| crate::vfs::write_safely(&to, &g.write())).and_then(|()| keep_side(&lib, &g, &s)); self.ghosts.looked = None; self.say(ctx, match e { Ok(()) => format!("Your run of {t} is kept among your ghosts"), Err(e) => e });
    }
    pub fn ghost_list(&mut self, ui: &mut Ui) {
        let q = p(); let ctx = ui.ctx().clone(); if self.ghosts.looked.is_none_or(|t| t.elapsed().as_secs() > 20) { self.ghosts.looked = Some(Instant::now()); self.ghosts.shelf = shelf(&self.set.library, &self.set.files()); }
        if wide(ui, &format!("{}  Open a ghost file", ic::FOLDER_OPEN)).clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Ghosts", &["rkg"]).pick_file() { self.pick_ghost(&ctx, &f); }
        if self.course.is_some() && wide(ui, &format!("{}  Time trial on the open track", ic::TIMER)).on_hover_text("Drive alone with three mushrooms. When you finish, the run is kept here").clicked() { self.time_trial(&ctx, From::Open); }
        ui.add(egui::TextEdit::singleline(&mut self.live.find).hint_text("Find").desired_width(f32::INFINITY)); let f = self.live.find.to_lowercase(); let mut go = None; if self.ghosts.choosing { note(ui, "Pick the ghost to compare with."); }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| { let mut group = 9; for (i, c) in self.ghosts.shelf.iter().enumerate().filter(|(_, c)| c.title.to_lowercase().contains(&f)) { if c.group != group { group = c.group; head(ui, GROUPS[group]); } ui.push_id(i, |ui| if item(ui, ic::GHOST, q.accent, &c.title, &clock(c.time), self.ghosts.open.as_ref().is_some_and(|o| o.path == c.path)).clicked() { go = Some(c.path.clone()); }); } if !self.ghosts.shelf.iter().any(|c| c.group == 0) { note(ui, "Finish a time trial and your run shows up here."); } });
        if let Some(g) = go { self.pick_ghost(&ctx, &g); }
    }
    fn pick_ghost(&mut self, ctx: &egui::Context, f: &Path) { if std::mem::take(&mut self.ghosts.choosing) { match read(f) { Ok(g) => { let s = side(&self.set.library, &g); self.ghosts.other = Some((f.file_stem().unwrap_or_default().to_string_lossy().into_owned(), g, s)); } Err(e) => self.say(ctx, e) } } else { self.open_ghost(ctx, f); } }
    pub fn time_trial(&mut self, ctx: &egui::Context, from: From) {
        let name = match &from { From::Open => { let Some(c) = &self.course else { return self.say(ctx, "Open a track first") }; c.name.clone() } From::Entry(e) => e.name.clone() }; self.page = Page::Live; self.ghosts.game = true; self.ghosts.kept = false;
        self.live.race = Some(Race { from, name, at: None, laps: 0, way: Way::Trial, ghost: vec![] }); self.live.trip = None; self.live_start(ctx);
    }
    /// Whether the middle of the page belongs to the open ghost.
    pub fn ghost_shown(&self) -> bool { self.live.tab == Tab::Ghosts && self.ghosts.open.is_some() && !self.ghosts.game }
    pub fn ghost_keys(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() { return; } let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k)); let (c, n) = (Modifiers::COMMAND, Modifiers::NONE);
        if hit(c, Key::S) { self.save_ghost(ctx); } let copy = ctx.input_mut(|i| { let had = i.events.iter().any(|e| matches!(e, egui::Event::Copy)); i.events.retain(|e| !matches!(e, egui::Event::Copy)); had }) || hit(c, Key::C); let put = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))) || hit(c, Key::V);
        let w = &mut self.ghosts; let Some(o) = &mut w.open else { return }; let end = o.ghost.frames.len(); if hit(c, Key::Z) { o.step(true); } if hit(c, Key::Y) || hit(c | Modifiers::SHIFT, Key::Z) { o.step(false); }
        if hit(n, Key::Space) { w.playing = !w.playing; if w.playing && w.at >= end as f32 - 1. { w.at = LEAD as f32; } } for (k, d) in [(Key::Comma, -1.), (Key::Period, 1.), (Key::ArrowLeft, -1.), (Key::ArrowRight, 1.)] { if hit(n, k) { w.at = (w.at.round() + d).clamp(0., end as f32); w.playing = false; } } if hit(n, Key::Home) { w.at = 0.; } if hit(n, Key::End) { w.at = end as f32; }
        if hit(c, Key::A) { w.range = Some((0, end)); } if hit(n, Key::Escape) { w.range = None; } if copy && let Some((a, b)) = w.range { w.clip = o.ghost.frames[a..b.min(end)].to_vec(); }
        if hit(n, Key::Delete) && let Some((a, b)) = w.range { o.mark(); for f in &mut o.ghost.frames[a..b.min(end)] { *f = Frame::default(); } }
        if put && !w.clip.is_empty() { o.mark(); let a = w.at.round() as usize; let need = (a + w.clip.len()).max(end); o.ghost.frames.resize(need, Frame::default()); o.ghost.frames[a..a + w.clip.len()].copy_from_slice(&w.clip); w.range = Some((a, a + w.clip.len())); }
    }
    pub fn ghost_view(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        self.ghost_keys(ctx); let q = p(); let playing = self.ghosts.playing; if playing { self.ghosts.at += ctx.input(|i| i.stable_dt).min(0.1) * RATE; ctx.request_repaint(); }
        let mut act = 0; let w = &mut self.ghosts; let Some(o) = &mut w.open else { return }; let end = o.ghost.frames.len(); if w.at >= end as f32 { w.at = end as f32; w.playing = false; }
        ui.horizontal(|ui| { ui.label(RichText::new(&o.name).font(black(24.))); ui.label(RichText::new(clock(o.ghost.time())).font(bold(20.)).color(q.accent)); if o.changed() { ui.label(dim("changed")); } if let Some((n, g, _)) = &w.other { let d = o.ghost.time() as i32 - g.time() as i32; ui.label(dim(format!("{}{:.3} s against {n}", if d < 0 { "-" } else { "+" }, d.abs() as f32 / 1000.))); } });
        ui.horizontal(|ui| {
            if tool(ui, if w.playing { ic::PAUSE } else { ic::PLAY }, w.playing, "Runs the buttons in real time (Space)").clicked() { w.playing = !w.playing; if w.playing && w.at >= end as f32 - 1. { w.at = LEAD as f32; } } ui.label(RichText::new(format!("{:.2} s", second(w.at))).font(bold(15.))); ui.add_space(10.);
            if tool(ui, ic::ARROW_U_UP_LEFT, false, "Undo (Ctrl+Z)").clicked() { act = 1; } if tool(ui, ic::ARROW_U_UP_RIGHT, false, "Redo (Ctrl+Y)").clicked() { act = 2; } ui.add_space(10.);
            let has = w.range.is_some(); let b = |ui: &mut Ui, on: bool, i: &str, t: &str, tip: &str| ui.add_enabled(on, egui::Button::new(format!("{i}  {t}"))).on_hover_text(tip).clicked();
            if b(ui, has, ic::COPY, "Copy", "Copies the chosen stretch (Ctrl+C)") && let Some((a, z)) = w.range { w.clip = o.ghost.frames[a..z.min(end)].to_vec(); } if b(ui, !w.clip.is_empty(), ic::CLIPBOARD, "Paste", "Puts the copied stretch at the line, over what's there (Ctrl+V)") { act = 3; } if b(ui, has, ic::ERASER, "Let go", "Nothing is pressed in the chosen stretch (Del)") { act = 4; }
            if b(ui, has, ic::SCISSORS, "Cut out", "Takes the stretch out, everything after it happens sooner") { act = 5; } if b(ui, true, ic::ARROWS_OUT_LINE_HORIZONTAL, "Make room", "Everything after the line happens later: by the chosen stretch, or a tenth of a second") { act = 6; } if b(ui, has, ic::WAVE_SINE, "Smooth", "Evens out the steering of the stretch") { act = 7; }
            ui.label(dim("Trick")); egui::ComboBox::from_id_salt("trick").width(80.).selected_text(TRICKS[w.brush as usize]).show_ui(ui, |ui| for (i, n) in TRICKS.iter().enumerate().skip(1) { ui.selectable_value(&mut w.brush, i as u8, *n); });
        });
        match act { 1 => o.step(true), 2 => o.step(false), _ => {} } if act > 2 { o.mark(); let (a, z) = w.range.unwrap_or((w.at.round() as usize, w.at.round() as usize)); let (a, z) = (a.min(end), z.min(end)); let f = &mut o.ghost.frames; match act {
            3 => { let a = w.at.round() as usize; let need = (a + w.clip.len()).max(end); f.resize(need, Frame::default()); f[a..a + w.clip.len()].copy_from_slice(&w.clip); w.range = Some((a, a + w.clip.len())); } 4 => f[a..z].fill(Frame::default()), 5 => { f.drain(a..z); w.range = None; w.at = a as f32; }
            6 => { let at = (w.at.round() as usize).min(end); let n = if z > a { z - a } else { 6 }; let hold = Frame { trick: 0, ..at.checked_sub(1).and_then(|i| f.get(i)).copied().unwrap_or_default() }; f.splice(at..at, std::iter::repeat_n(hold, n)); } _ => smooth(&mut o.ghost, a, z, 6) } }
        ui.add_space(4.); let all = ui.available_rect_before_wrap(); let low = (all.height() * 0.36).clamp(120., 320.); let r = Rect::from_min_max(all.min, pos2(all.right(), all.bottom() - low - 10.)); Self::ghost_rows(w, ui, ctx, r); self.ghost_low(ui, Rect::from_min_max(pos2(all.left(), all.bottom() - low), all.max));
    }
    fn ghost_rows(w: &mut Ghosts, ui: &mut Ui, ctx: &egui::Context, r: Rect) {
        let q = p(); let Some(o) = &mut w.open else { return }; let end = o.ghost.frames.len().max(60); let room = (r.width() - LEFT - 8.).max(50.); let fit = room / end as f32; if w.wide <= 0. { (w.wide, w.from) = (fit, 0.); }
        let resp = ui.interact(r, ui.scope_id().with("ghost rows"), Sense::click_and_drag()); let left = r.left() + LEFT;
        // the wheel makes it bigger around the mouse, sideways or with Shift it moves
        if let Some(m) = resp.hover_pos() { let (s, z) = ctx.input(|i| (i.smooth_scroll_delta(), i.zoom_delta())); let f = w.from + (m.x - left) / w.wide; let k = z * (s.y * 0.004).exp(); if k != 1. { w.wide = (w.wide * k).clamp(fit, 24.); w.from = f - (m.x - left) / w.wide; } w.from -= s.x / w.wide; }
        let span = room / w.wide; if w.playing && !(w.from..w.from + span * 0.9).contains(&w.at) { w.from = w.at - span * 0.1; } w.from = w.from.clamp(0., (end as f32 - span).max(0.)); let (from, wide_) = (w.from, w.wide);
        let x = |f: f32| left + (f - from) * wide_; let frame = |px: f32| (from + (px - left) / wide_).clamp(0., end as f32); let pt = ui.painter_at(r); pt.rect_filled(r, 8., q.back);
        let top = r.top() + 24.; let thin = ((r.height() - 24.) * 0.082).clamp(16., 30.); let rest = r.height() - 24. - thin * 5. - 6. * 4.; let high = |k: Row| match k { Row::Steer => rest * 0.68, Row::Lean => rest * 0.32, _ => thin }; let mut y = top; let rows: Vec<(Row, Rect)> = ROWS.iter().map(|(k, ..)| { let h = high(*k); let b = Rect::from_min_max(pos2(left, y), pos2(r.right() - 4., y + h)); y += h + 4.; (*k, b) }).collect();
        // seconds and laps
        let step = [0.1, 0.5, 1., 5., 10., 30., 60.].into_iter().find(|s| s * RATE * wide_ > 56.).unwrap_or(60.); let mut s = (second(from) / step).ceil() * step; let ends: Vec<f32> = o.ghost.laps().iter().scan(0, |t, l| { *t += l; Some(frame_at(*t as f32 / 1000.)) }).collect(); while frame_at(s) < from + span { let a = x(frame_at(s)); pt.line_segment([pos2(a, r.top()), pos2(a, r.bottom())], Stroke::new(1., fade(q.line, if s.abs() < 0.01 { 1. } else { 0.5 }))); if !ends.iter().any(|e| (a - 24. ..a + 74.).contains(&x(*e))) { pt.text(pos2(a + 4., r.top() + 4.), Align2::LEFT_TOP, if step < 1. { format!("{s:.1}") } else { format!("{s:.0}") }, body(12.), q.dim); } s += step; }
        if let Some((a, b)) = w.range { pt.rect_filled(Rect::from_min_max(pos2(x(a as f32), r.top()), pos2(x(b as f32), r.bottom())).intersect(Rect::from_min_max(pos2(left, r.top()), r.max)), 0., fade(q.accent, 0.13)); }
        let other = w.other.as_ref().map(|o| &o.1); let g = &o.ghost; let seen = |a: usize, b: usize| (b as f32) > from && (a as f32) < from + span; let clip = Rect::from_min_max(pos2(left, r.top()), pos2(r.right() - 4., r.bottom())); let pc = ui.painter_at(clip);
        for (n, (k, b)) in rows.iter().enumerate() {
            pt.rect_filled(*b, 5., fade(q.raised, 0.6)); pt.text(pos2(r.left() + 10., b.center().y), Align2::LEFT_CENTER, ROWS[n].1, bold(13.), q.dim);
            let val = |v: u8| b.bottom() - 5. - (b.height() - 10.) * v as f32 / 14.; let val = |v: u8| if *k == Row::Steer { b.top() + b.bottom() - val(v) } else { val(v) };
            for (g, mine) in other.map(|g| (g, false)).into_iter().chain([(g, true)]) { let l = stretches(g, *k); match k {
                Row::Steer | Row::Lean => { let c = if mine { q.accent } else { fade(q.text, 0.35) }; let mid = val(7); if mine { pc.line_segment([pos2(b.left(), mid), pos2(b.right(), mid)], Stroke::new(1., q.line)); } let mut line: Vec<Pos2> = vec![]; for (i, j, v) in l.into_iter().filter(|x| seen(x.0, x.1)) { let (a, z) = (x(i as f32), x(j as f32)); if mine { pc.rect_filled(Rect::from_two_pos(pos2(a, mid), pos2(z, val(v))), 0., fade(c, 0.25)); } line.extend([pos2(a, val(v)), pos2(z, val(v))]); } pc.line(line, Stroke::new(if mine { 1.8 } else { 1.4 }, c)); }
                _ => for (i, j, v) in l.into_iter().filter(|x| x.2 > 0 && seen(x.0, x.1)) { let c = if *k == Row::Trick { Color32::from_rgb(0xF2, 0xB1, 0x34) } else { COLOURS[n] }; let (a, z) = (x(i as f32), x(j as f32).max(x(i as f32) + 1.5)); let bar = if mine { Rect::from_min_max(pos2(a, b.top() + 2.), pos2(z, b.bottom() - if other.is_some() { 7. } else { 2. })) } else { Rect::from_min_max(pos2(a, b.bottom() - 5.), pos2(z, b.bottom() - 1.)) }; pc.rect_filled(bar, CornerRadius::same(if z - a > 6. { 3 } else { 0 }), if mine { c } else { fade(q.text, 0.45) }); if mine && *k == Row::Trick && z - a > 12. { pc.text(bar.center(), Align2::CENTER_CENTER, ["", ic::ARROW_UP, ic::ARROW_DOWN, ic::ARROW_LEFT, ic::ARROW_RIGHT][v as usize], body(12.), Color32::BLACK); } } } }
        }
        let mut t = 0; let laps = g.laps(); for (i, l) in laps.iter().enumerate() { t += l; let a = x(frame_at(t as f32 / 1000.)); pc.line_segment([pos2(a, r.top()), pos2(a, r.bottom())], Stroke::new(1.5, q.go)); pc.text(pos2(a - 5., r.top() + 3.), Align2::RIGHT_TOP, if i + 1 == laps.len() { "Finish".into() } else { format!("Lap {}", i + 2) }, bold(12.), q.go); }
        let h = x(w.at); pc.line_segment([pos2(h, r.top()), pos2(h, r.bottom())], Stroke::new(2., q.text));
        // the mouse
        let pick = |p: Pos2| rows.iter().find(|x| x.1.contains(p)).copied(); let worth = |k: Row, b: Rect, p: Pos2| { let v = ((b.bottom() - 5. - p.y) / (b.height() - 10.) * 14.).clamp(0., 14.); (if k == Row::Steer { 14. - v } else { v }).round() as u8 };
        if let Some(p) = resp.hover_pos() && w.pull.is_none() { if let Some((k, _)) = pick(p) && let Some(f) = g.frames.get(frame(p.x) as usize) { ctx.set_cursor_icon(egui::CursorIcon::Crosshair); let v = k.of(f); let s = match k { Row::Steer => match v { 7 => "Straight on".into(), v if v < 7 => format!("Left {}", 7 - v), v => format!("Right {}", v - 7) }, Row::Lean => format!("Lean {}", v as i32 - 7), Row::Trick => TRICKS[v.min(4) as usize].into(), _ => if v > 0 { "Held".into() } else { "Let go".into() } }; let tip = ROWS.iter().find(|r| r.0 == k).unwrap(); resp.clone().on_hover_text(format!("{:.2} s. {}: {s}\n{}. Drag to draw, right click to clear", second(frame(p.x)), tip.1, tip.2)); } }
        let (press, right, mid) = ctx.input(|i| (i.pointer.press_origin(), i.pointer.secondary_down(), i.pointer.middle_down())); let begin = resp.is_pointer_button_down_on() && w.pull.is_none(); if begin && let Some(m) = press {
            let f = (frame(m.x) as usize).min(end - 1); w.playing = false; w.pull = Some(if mid || ctx.input(|i| i.modifiers.alt) { Pull::Slide(m.x, from) } else if m.y < top - 2. { Pull::Range(frame(m.x).round() as usize) } else if let Some((k, b)) = pick(m) { let v = match k { Row::Steer | Row::Lean => if right { 7 } else { worth(k, b, m) }, _ if right => 0, Row::Trick => w.brush, _ => 1 - o.ghost.frames.get(f).map_or(0, |x| k.of(x)) }; o.mark(); paint(&mut o.ghost, k, (f, v), (f, v)); Pull::Paint(k, f, v) } else { Pull::Cursor });
        }
        if let (Some(k), Some(m)) = (w.pull, ctx.input(|i| i.pointer.latest_pos())) { match k {
            Pull::Slide(px, was) => w.from = was - (m.x - px) / wide_, Pull::Cursor => w.at = frame(m.x),
            Pull::Range(a) => { let b = frame(m.x).round() as usize; w.at = b as f32; w.range = (a.abs_diff(b) as f32 * wide_ > 4.).then(|| (a.min(b), a.max(b))); }
            Pull::Paint(k, a, v) => { let f = (frame(m.x) as usize).min(end - 1); let v2 = match k { Row::Steer | Row::Lean if !right => worth(k, rows.iter().find(|x| x.0 == k).unwrap().1, m), _ => v }; paint(&mut o.ghost, k, (a, v), (f, v2)); w.pull = Some(Pull::Paint(k, f, v2)); w.at = f as f32; }
        } }
        if !ctx.input(|i| i.pointer.any_down()) { w.pull = None; }
    }
    /// The controller as it's held at this moment, and the line on the ground from above.
    fn ghost_low(&mut self, ui: &mut Ui, r: Rect) {
        let q = p(); let w = &self.ghosts; let Some(o) = &w.open else { return }; let pt = ui.painter_at(r); let f = o.ghost.frames.get(w.at as usize).copied().unwrap_or_default(); let a = Rect::from_min_size(r.min, vec2((r.width() * 0.34).clamp(200., 330.), r.height())); pt.rect_filled(a, 10., q.back);
        let k = (a.height() / 230.).clamp(0.6, 1.2); let c = a.center() - vec2(a.width() * 0.2, 0.); pt.circle_filled(c, 52. * k, q.raised); pt.circle_stroke(c, 52. * k, Stroke::new(2., q.line)); let s = c + vec2((f.x as f32 - 7.) / 7., -(f.y as f32 - 7.) / 7.) * 34. * k; pt.circle_filled(s, 22. * k, q.accent);
        for (i, (n, at)) in [("Gas", vec2(0.24, 0.13)), ("Brake", vec2(0.08, 0.3)), ("Drift", vec2(0.24, -0.16)), ("Item", vec2(0.08, -0.33))].into_iter().enumerate() { let on = f.on & [GAS, BRAKE, DRIFT, ITEM][i] > 0; let c = a.center() + vec2(at.x * a.width() + 14., at.y * a.height()); pt.circle_filled(c, 21. * k, if on { COLOURS[i] } else { q.raised }); pt.text(c, Align2::CENTER_CENTER, n, bold(12. * k.max(0.8)), if on { Color32::BLACK } else { q.dim }); }
        if f.trick > 0 { pt.text(a.left_bottom() + vec2(12., -8.), Align2::LEFT_BOTTOM, format!("Trick: {}", TRICKS[f.trick.min(4) as usize]), bold(14.), q.accent); }
        let b = Rect::from_min_max(pos2(a.right() + 10., r.top()), r.max); pt.rect_filled(b, 10., q.back); let line = &o.side.line; if line.len() < 5 { pt.text(b.center(), Align2::CENTER_CENTER, "Watch it once in the game to see its line here and on the track", body(14.), q.dim); return; }
        let lap: Vec<Vec3> = self.course.as_ref().filter(|c| o.side.track.as_ref() == Some(&c.path)).map(|c| c.lap.clone()).unwrap_or_default(); let (lo, hi) = line.iter().map(|p| Vec3::from(p.1)).chain(lap.iter().copied()).fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p))); let size = (hi - lo).max(Vec3::splat(100.)); let turn = size.z > size.x; let (sx, sz) = if turn { (size.z, size.x) } else { (size.x, size.z) }; let k = ((b.width() - 30.) / sx).min((b.height() - 24.) / sz); let mid = (lo + hi) / 2.; let to = |p: Vec3| { let d = (p - mid) * k; b.center() + if turn { vec2(-d.z, d.x) } else { vec2(d.x, d.z) } };
        if !lap.is_empty() { pt.add(egui::Shape::closed_line(lap.iter().map(|p| to(*p)).collect(), Stroke::new(9., q.raised))); } let t = second(w.at).max(0.);
        for (l, c) in w.other.as_ref().map(|o| (&o.2.line, fade(q.text, 0.5))).into_iter().chain([(line, q.accent)]) { if l.len() < 5 { continue; } pt.line(l.iter().map(|p| to(p.1.into())).collect(), Stroke::new(1.6, c)); if let Some(p) = on_line(l, t) { pt.circle(to(p), 6., c, Stroke::new(2., q.text)); } }
    }
    pub fn ghost_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p(); let Some(o) = &mut self.ghosts.open else { title(ui, "Ghosts"); note(ui, "A ghost is a finished time trial: who drove, how long each lap took, and every button. Pick one on the left to race against it, watch it, or change it."); return };
        title(ui, "The ghost"); let mut act = 0; ui.add(egui::TextEdit::singleline(&mut o.name).desired_width(f32::INFINITY)); ui.add_space(4.);
        if primary(ui, &format!("{}  Race against it", ic::FLAG_CHECKERED)).clicked() { act = 1; } if wide(ui, &format!("{}  Watch it", ic::EYE)).on_hover_text("It drives in the real game and you look over its shoulder").clicked() { act = 2; }
        if self.course.is_some() && wide(ui, &format!("{}  Race it on the open track", ic::FLAG_CHECKERED)).on_hover_text("It presses the same buttons, wherever that leads. To see what a change of the track does to a known run").clicked() { act = 3; }
        let o = self.ghosts.open.as_mut().unwrap(); if ui.add_enabled(o.changed() || o.guest || o.path.file_stem().is_none_or(|s| s.to_string_lossy() != o.name), egui::Button::new(format!("{}  {}", ic::FLOPPY_DISK, if o.guest { "Keep on my shelf" } else { "Save" })).min_size(vec2(ui.available_width(), 32.))).clicked() { act = 4; }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for f in faults(&o.ghost) { ui.label(RichText::new(f).color(q.bad)); }
            head(ui, "Times"); let n = o.times.len(); let mut now = None; for i in 0..n { row(ui, &format!("Lap {}", i + 1), |ui| { let good = from_clock(&o.times[i]).is_some(); let r = ui.add(egui::TextEdit::singleline(&mut o.times[i]).desired_width(90.).text_color(if good { q.text } else { q.bad })); if r.lost_focus() { now = Some(i); } }); }
            if now.is_some() { let l: Vec<u32> = o.times.iter().zip(o.ghost.laps()).map(|(t, was)| from_clock(t).unwrap_or(was)).collect(); if l != o.ghost.laps() { o.mark(); o.ghost.set_laps(&l); } o.times = o.ghost.laps().into_iter().map(clock).collect(); } value(ui, "Together", clock(o.ghost.time()));
            row(ui, "Laps", |ui| { let mut k = n as u32; if ui.add(egui::DragValue::new(&mut k).range(1..=5)).changed() { o.mark(); let mut l = o.ghost.laps(); l.resize(k as usize, *l.last().unwrap_or(&60_000)); o.ghost.set_laps(&l); o.times = l.into_iter().map(clock).collect(); } });
            head(ui, "Who"); let old = (o.ghost.character(), o.ghost.vehicle()); let mut new = old; new.0 = new.0.min(23); crate::play::choose(ui, "Driver", "", &mut new.0, &mut CHARACTERS.iter().enumerate().map(|(i, c)| (i as u32, c.0))); let wt = CHARACTERS[new.0 as usize].1; if new.1 % 3 != wt { new.1 = (new.1 / 3 * 3 + wt).min(35); } crate::play::choose(ui, "Vehicle", "The buttons stay the same: another vehicle takes another way", &mut new.1, &mut (0..36u32).filter(|v| v % 3 == wt).map(|v| (v, VEHICLES[v as usize]))); if new != old && old.0 < 24 { o.mark(); o.ghost.set_driver(new.0 as u8, new.1 as u8); }
            let mut name = o.ghost.name(); row(ui, "Mii's name", |ui| if ui.add(egui::TextEdit::singleline(&mut name).char_limit(10).desired_width(120.)).changed() { o.mark(); o.ghost.set_name(&name); }); let mut c = o.ghost.course().min(31); let was = c; crate::play::choose(ui, "Course", "The course of the game it belongs to", &mut c, &mut (0..32).map(|i| (i, SLOTS[i as usize].0))); if c != was { o.mark(); o.ghost.set_course(c); }
            let mut d = o.ghost.auto_drift(); switch(ui, "Automatic drift", &mut d); if d != o.ghost.auto_drift() { o.mark(); o.ghost.set_auto_drift(d); } let (y, m, day) = o.ghost.date(); let mut t = [y, m, day]; row(ui, "Day", |ui| { let mut ch = false; for (i, r) in [(0, 2000..=2127), (1, 1..=12), (2, 1..=31)] { ch |= ui.add(egui::DragValue::new(&mut t[i]).range(r)).changed(); } if ch { o.mark(); o.ghost.set_date(t[0], t[1], t[2]); } }); value(ui, "Driven with", o.ghost.controller());
            head(ui, "Compare"); if wide(ui, &format!("{}  {}", ic::ARROWS_LEFT_RIGHT, if self.ghosts.choosing { "Pick one on the left" } else { "Compare with another" })).clicked() { act = 5; } if let Some((n, g, _)) = &self.ghosts.other { let d = compare(&o.ghost, g); note(ui, format!("{n}: {}", clock(g.time()))); for (i, l) in d.laps.iter().enumerate() { row(ui, &format!("Lap {}", i + 1), |ui| _ = ui.label(RichText::new(format!("{}{:.3} s", if *l <= 0 { "-" } else { "+" }, l.abs() as f32 / 1000.)).color(if *l <= 0 { q.go } else { q.bad }))); } value(ui, "The same buttons", format!("{:.0}% of the time", d.same * 100.)); if let Some(f) = d.first { value(ui, "They part at", format!("{:.2} s", second(f as f32))); } if wide(ui, "Stop comparing").clicked() { act = 6; } }
            head(ui, "On the track"); if o.side.line.is_empty() { note(ui, "Watch it once and the line it drives is kept."); } else { let known = o.side.track.as_ref().is_some_and(|p| p.is_file()); if known && wide(ui, &format!("{}  Show its line on the track", ic::PATH)).clicked() { act = 7; } }
            head(ui, "In your distribution"); if self.cups.open.is_none() { note(ui, "Open a distribution to put this ghost in place of one of the game's own."); } else { note(ui, format!("Puts it in place of the game's own ghost for {}.", SLOTS[o.ghost.course().min(31) as usize].0)); ui.horizontal(|ui| for (k, t) in [(0, "Normal ghost"), (1, "Expert ghost")] { if ui.button(t).clicked() { act = 8 + k; } }); }
            head(ui, "File"); if wide(ui, &format!("{}  Save a copy elsewhere", ic::EXPORT)).clicked() { act = 10; } if !o.guest && wide(ui, &format!("{}  Delete", ic::TRASH)).clicked() { act = 11; }
        });
        match act { 1 => self.race_ghost(ctx, false, false), 2 => self.race_ghost(ctx, true, false), 3 => self.race_ghost(ctx, false, true), 4 => self.save_ghost(ctx), 5 => self.ghosts.choosing = !self.ghosts.choosing, 6 => self.ghosts.other = None,
            7 => { let o = self.ghosts.open.as_ref().unwrap(); let (t, l) = (o.side.track.clone().unwrap(), o.side.line[0].1); self.ghosts.show = true; self.page = Page::Track; if self.course.as_ref().is_none_or(|c| c.path != t) { self.open(ctx, &t); } else { self.focus(l.into(), 6000.); } }
            8 | 9 => { let g = &self.ghosts.open.as_ref().unwrap().ghost; let c = g.course(); let b = as_staff(g, c, act - 8); self.put_file(ctx, &staff_place(c, act - 8), &b); }
            10 => { let o = self.ghosts.open.as_ref().unwrap(); if let Some(f) = rfd::FileDialog::new().set_file_name(format!("{}.rkg", o.name)).add_filter("Ghost", &["rkg"]).save_file() { let r = crate::vfs::write_safely(&f, &o.ghost.write()); self.say(ctx, match r { Ok(()) => format!("Saved as {}", f.display()), Err(e) => e }); } }
            11 => { let o = self.ghosts.open.take().unwrap(); self.ghosts.looked = None; let d = home(&self.set.library).join("deleted"); let to = free_place(&d, &o.name); let r = std::fs::create_dir_all(to.parent().unwrap()).and_then(|()| std::fs::rename(&o.path, &to)); self.say(ctx, match r { Ok(()) => format!("Moved to {}", to.display()), Err(e) => e.to_string() }); } _ => {} }
    }
    /// The line of the open ghost over the track, with a mark for every second and the ghost where it is now.
    pub fn ghost_over(&self, o: &mut Over) {
        let w = &self.ghosts; if !w.show { return; } let Some(g) = &w.open else { return }; if self.course.as_ref().map(|c| &c.path) != g.side.track.as_ref() { return; } let q = p(); let up = Vec3::Y * 40.;
        for (l, mine) in w.other.as_ref().map(|x| (&x.2.line, false)).into_iter().chain([(&g.side.line, true)]) { let top = l.windows(2).map(|p| Vec3::from(p[0].1).distance(p[1].1.into()) / (p[1].0 - p[0].0).max(0.001)).filter(|v| v.is_finite() && *v < 12_000.).fold(1000f32, f32::max); let mut sec = -1;
            for p in l.windows(2) { let (a, b) = (Vec3::from(p[0].1), Vec3::from(p[1].1)); if a.distance(b) > 3000. { continue; } let v = (a.distance(b) / (p[1].0 - p[0].0).max(0.001) / top).clamp(0., 1.); let c = if mine { Color32::from_rgb((255. * (1.6 - 1.6 * v).min(1.)) as u8, (230. * (v * 1.5).min(1.)) as u8, 60) } else { fade(q.text, 0.5) }; o.line(a + up, b + up, if mine { 4. } else { 2.5 }, c); if mine && p[0].0 as i32 != sec { sec = p[0].0 as i32; let s = (b - a).cross(Vec3::Y).normalize_or(Vec3::X) * 90.; o.line(a + up - s, a + up + s, 2., q.text); } } if let Some(p) = on_line(l, second(w.at).max(0.)) { o.cube(glam::Mat4::from_translation(p + Vec3::Y * 90.) * glam::Mat4::from_scale(Vec3::splat(90.)), 3., if mine { q.accent } else { q.text }); } }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ghost() -> Ghost { let mut g = Ghost::new(0, 1); g.frames = vec![Frame::default(); 600]; g.set_laps(&[2000; 3]); g }
    #[test]
    fn drawing_and_cutting() {
        let mut g = ghost(); paint(&mut g, Row::Gas, (100, 1), (199, 1)); assert_eq!(stretches(&g, Row::Gas), vec![(0, 100, 0), (100, 200, 1), (200, 600, 0)]); paint(&mut g, Row::Steer, (310, 14), (300, 4)); assert_eq!((g.frames[300].x, g.frames[305].x, g.frames[310].x, g.frames[311].x), (4, 9, 14, 7)); paint(&mut g, Row::Item, (590, 1), (900, 1)); assert_eq!(Row::Item.of(&g.frames[599]), 1);
        smooth(&mut g, 295, 316, 3); assert!(g.frames[300].x > 4); assert_eq!(g.frames[200].x, 7); let r = Ghost::parse(&g.write()).unwrap(); assert_eq!(r.frames, g.frames); assert!(faults(&g).is_empty(), "{:?}", faults(&g)); g.set_driver(0, 0); assert!(faults(&g)[0].contains("can't ride"));
    }
    #[test]
    fn two_are_compared() { let a = ghost(); let mut b = ghost(); b.set_laps(&[2100, 1900, 2000]); paint(&mut b, Row::Drift, (300, 1), (329, 1)); let d = compare(&a, &b); assert_eq!((d.laps, d.first), (vec![-100, 100, 0], Some(300))); assert!((d.same - 0.95).abs() < 0.001); }
    #[test]
    fn a_line_is_followed() { let l = [(0., [0., 0., 0.]), (1., [10., 0., 0.]), (2., [10., 0., 20.])]; assert_eq!(on_line(&l, 0.5), Some(Vec3::new(5., 0., 0.))); assert_eq!(on_line(&l, 1.5), Some(Vec3::new(10., 0., 10.))); assert_eq!(on_line(&l, 9.), Some(Vec3::new(10., 0., 20.))); assert_eq!(on_line(&[], 1.), None); }
    #[test]
    fn a_staff_ghost_is_marked() { let g = Ghost::parse(&as_staff(&ghost(), 9, 1)).unwrap(); assert_eq!((g.course(), g.kind(), staff_place(9, 1).as_str()), (9, 38, "Race/TimeAttack/ghost2/ghost2_comp_08.rkg")); }
    #[test]
    fn the_games_ghosts_are_where_they_should_be() { let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game/files"); if !d.is_dir() { return; } for c in 0..32 { for k in 0..2 { let g = read(&d.join(staff_place(c, k))).unwrap(); assert_eq!((g.course(), g.kind()), (c, 37 + k as u32)); assert!(faults(&g).is_empty(), "{:?}", faults(&g)); } } }
}
