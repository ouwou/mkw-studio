//! Mods written in Rust: a page to write them, and the running game beside it that takes the new code while it runs.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

use egui::text::LayoutJob;
use egui::{Color32, Key, Modifiers, TextFormat, Ui, vec2};
use mkw_modkit::test::{Pad, Report, Run, Step};
use mkw_modkit::{AREA_SIZE, Builder, Built, Command, Kind, Layout, Link, Message, Status, Tune, names, project, toolchain};

use crate::drive::Drive;
use crate::jobs::{Job, finished};
use crate::theme::{icon as ic, *};
use crate::{App, Page, play};

type Res<T> = Result<T, String>;
pub const GUIDE: &str = include_str!("../../../modkit/README.md");
/// Where the player's mods are.
pub fn folder(library: &Path) -> PathBuf { library.join("code") }
/// What the last builds put into the game, by the file that starts it.
static PUT_IN: Mutex<BTreeMap<PathBuf, Arc<Built>>> = Mutex::new(BTreeMap::new());
pub fn of(start: &Path) -> Option<Arc<Built>> { PUT_IN.lock().unwrap_or_else(|e| e.into_inner()).get(start).cloned() }
pub fn remember(start: &Path, b: Option<Arc<Built>>) { let mut l = PUT_IN.lock().unwrap_or_else(|e| e.into_inner()); match b { Some(b) => { l.insert(start.into(), b); } None => { l.remove(start); } } }
/// Messages of the compiler with the errors first.
pub struct Trouble { pub text: String, pub messages: Vec<Message> }
impl Trouble { pub fn full(&self) -> String { let l: Vec<&str> = self.messages.iter().filter(|m| m.level == "error").map(|m| m.rendered.trim()).collect(); if l.is_empty() { self.text.clone() } else { format!("{}\n\n{}", self.text, l.join("\n\n")) } } }
pub fn compile(folder: &Path, names: &[String], layout: Layout) -> Result<Built, Trouble> {
    let mut b = Builder::new(folder).map_err(|m| Trouble { text: format!("{} {}", m.message, m.command), messages: vec![] })?; b.jobs = Some(std::thread::available_parallelism().map_or(2, |n| (n.get() as u32 / 2).max(1)));
    b.build(names, layout).map_err(|f| Trouble { text: f.message, messages: f.messages })
}
/// Compiles the mods of a build right under the studio's own names and code, `at`. Gives the place they begin and the lines for the list.
pub fn put_in(names: &[String], at: u32, game: &Path, out: &Path, live: &str) -> Res<(u32, String, Arc<Built>)> {
    let base = (at - AREA_SIZE) & !0xFFFF; let b = compile(&folder(&crate::settings::Settings::load().library), names, Layout { base }).map_err(|t| format!("The mods in Rust can't be built. {}", t.full()))?;
    let dol = std::fs::read(game.join("sys/main.dol")).map_err(|e| format!("Couldn't read the game's code: {e}"))?; crate::vfs::write_safely(&out.join(format!("mods{live}.bin")), &b.file)?;
    let l = format!("<file disc=\"/studio/mods.bin\" external=\"mods{live}.bin\" create=\"true\"/>\n{}", mkw_modkit::riivolution(&b.boot(&dol, play::REGIONS[play::region()].0, false)?)); Ok((base, l, Arc::new(b)))
}

/// The mods in a running game.
pub struct Running { pub built: Arc<Built>, link: Link, /** The numbers of `tune!` and what they are now. */ pub dials: Vec<(Tune, u32)>, /** What `watch!` shows. */ pub watches: Vec<(String, String)>, pub status: Option<Status>, pub log: String, pub crash: Option<String>, crashes: u32 }
impl Running { pub fn new(built: Arc<Built>) -> Self { let mut link = Link::new(built.layout); link.knows(&built); Self { link, dials: vec![], watches: vec![], built, status: None, log: String::new(), crash: None, crashes: 0 } } }
/// What a test drive wants from the controller, passed on after each look.
#[derive(Default)]
struct Hands { keys: Vec<(String, bool)>, stick: Option<(f32, f32)> }
impl Pad for Hands { fn hold(&mut self, b: &str, on: bool) -> Res<()> { self.keys.push((b.into(), on)); Ok(()) } fn stick(&mut self, x: f32, y: f32) { self.stick = Some((x, y)); } }
/// The file of a mod with the steps of its test drive.
pub const DRIVE: &str = "test.json";
const FIRST_DRIVE: &str = r#"[
  {"do": "until", "when": {"time": 1}},
  {"do": "checkpoint", "racer": 0, "checkpoint": 5},
  {"do": "item", "racer": 0, "kind": "Mushroom", "count": 3},
  {"do": "hold", "button": "A"},
  {"do": "until", "when": {"faster": {"racer": 0, "than": 40}}, "seconds": 10},
  {"do": "release", "button": "A"}
]
"#;
pub fn steps(s: &str) -> Res<Vec<Step>> { serde_json::from_str(s).map_err(|e| format!("The test drive can't be read: {e}")) }
impl Drive {
    /// Carries a test drive on. Gives the report when it's over.
    pub fn code_drive(&mut self, run: &mut Run, now: f64) -> Res<Option<Report>> {
        let mut h = Hands::default(); let r = self.code_with(|c, d| Ok(run.tick(&mut c.link, d, Some(&mut h), now)))?; for (b, on) in h.keys { self.hold(&b, on)?; } if let Some((x, y)) = h.stick { self.stick(x, y); }
        if let Some(r) = &r && let Some(c) = &mut self.code { c.log += &r.log; } Ok(r)
    }
    /// Reads what the mods said and whether one failed.
    pub fn code_look(&mut self) {
        let Some(mut c) = self.code.take() else { return }; if let Some(s) = c.link.status(self) { c.log += &c.link.log(self); if c.log.len() > 400_000 { let mut n = c.log.len() - 300_000; while !c.log.is_char_boundary(n) { n += 1; } c.log.drain(..n); } if s.crashes != c.crashes { c.crashes = s.crashes; c.crash = c.link.crash(self, &c.built).map(|x| x.text()); } c.status = Some(s); c.dials = c.link.tunes.iter().filter_map(|t| Some((t.clone(), c.link.tune(self, t)?))).collect(); c.watches = c.link.watches(self); } self.code = Some(c);
    }
    fn code_with<T>(&mut self, f: impl FnOnce(&mut Running, &mut Self) -> Res<T>) -> Res<T> { let mut c = self.code.take().ok_or("This game was started without mods in Rust.")?; let r = f(&mut c, self); self.code = Some(c); r }
    /// Turns a number of `tune!` in the running game.
    pub fn code_turn(&mut self, t: &Tune, bits: u32) -> Res<()> { self.code_with(|c, d| { c.link.turn(d, t, bits)?; if let Some(x) = c.dials.iter_mut().find(|x| x.0 == *t) { x.1 = bits; } Ok(()) }) }
    /// The same by its name, with a value as people write it.
    pub fn code_tune(&mut self, name: &str, v: &serde_json::Value) -> Res<()> { let t = self.code.as_ref().ok_or("This game was started without mods in Rust.")?.link.find_tune(name)?; let b = t.bits(v)?; self.code_turn(&t, b) }
    /// Puts new code into the running game, and waits a moment until it has it.
    pub fn code_swap(&mut self, b: Arc<Built>) -> Res<()> {
        self.code_with(|c, d| { let seq = c.link.load(d, &b)?; c.crash = None; c.built = b; let t = Instant::now(); while t.elapsed().as_millis() < 1500 { if let Some(s) = c.link.status(d) && s.loaded == seq { let r = s.load_result; c.status = Some(s); return Link::load_problem(r).map_or(Ok(()), |p| Err(p.into())); } std::thread::sleep(std::time::Duration::from_millis(4)); } Err("The game doesn't answer. If it hangs, start it again.".into()) })
    }
    /// True once it's done; false if the game couldn't do it.
    pub fn code_ask(&mut self, what: Command) -> Res<bool> { self.code_with(|c, d| { let n = c.link.command(d, what)?; let t = Instant::now(); while t.elapsed().as_millis() < 1500 { if let Some(r) = c.link.done(d, n) { return Ok(r); } std::thread::sleep(std::time::Duration::from_millis(4)); } Err("The game doesn't answer.".into()) }) }
}

/// `HOW_FAR` as people read it.
fn words(s: &str) -> String { let s = s.replace('_', " ").to_lowercase(); let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }
type Checked = (Vec<Message>, String, Option<Arc<Built>>);
#[derive(Default)]
pub struct Code {
    /// The file that is open, its text, and when the disk had it last.
    pub open: Option<PathBuf>, pub text: String, saved: bool, stamp: Option<SystemTime>, tools: Option<Result<String, toolchain::Missing>>, look: Option<Job<Res<Result<String, toolchain::Missing>>>>, mods: Vec<String>, looked: Option<Instant>,
    glanced: Option<Instant>, run: Option<Run>, pub report: Option<Res<Report>>, /** Drive again after every new version. */ again: bool,
    job: Option<Job<Res<Checked>>>, pub messages: Vec<Message>, pub said: String, stamps: BTreeMap<PathBuf, SystemTime>, name: String, api: Option<String>, find: String, slow: u32, jump: Option<usize>, from_scratch: usize,
}
impl Code {
    fn start_drive(&mut self) -> Option<Run> {
        // the nearest folder up from the open file that has steps
        let f = self.open.as_ref()?.ancestors().skip(1).take(4).map(|d| d.join(DRIVE)).find(|f| f.is_file())?; match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|s| steps(&s)) { Ok(l) => { self.report = None; Some(Run::new(l)) } Err(e) => { self.report = Some(Err(e)); None } }
    }
}
fn stamp(p: &Path) -> Option<SystemTime> { p.metadata().and_then(|m| m.modified()).ok() }
/// The source files of a mod.
pub fn files(dir: &Path) -> Vec<PathBuf> { let mut o = vec![]; fn walk(d: &Path, o: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, o); } else { o.push(p); } } } walk(&dir.join("src"), &mut o); o.push(dir.join("Cargo.toml")); o.sort(); o }
fn watched(dir: &Path, name: &str) -> Vec<PathBuf> { let mut l = files(&dir.join(name)); l.extend(project::pictures(dir, name).into_iter().map(|p| p.1)); l }
const WORDS: [&str; 37] = ["as", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "async"];
/// Writes a turned number into the source of its mod, as the value it starts with from now on. Gives the file.
pub fn keep_tune(dir: &Path, t: &Tune, bits: u32) -> Res<PathBuf> {
    for f in files(&dir.join(&t.owner)).into_iter().filter(|f| f.extension().is_some_and(|e| e == "rs")) { let s = std::fs::read_to_string(&f).map_err(|e| e.to_string())?; if let Some(n) = t.write_into(&s, bits) { crate::vfs::write_safely(&f, n.as_bytes())?; return Ok(f); } } Err(format!("Couldn't find {} in the source of {}.", t.name, t.owner))
}
/// A slider, switch, colour or list for a number of `tune!`. Gives the new bits.
fn dial(ui: &mut Ui, t: &Tune, bits: u32) -> Option<u32> {
    let all = |of: &str, ui: &mut Ui| { let mut n = bits; let l = names::all(of); egui::ComboBox::from_id_salt((&t.owner, &t.name)).width(190.).selected_text(l.iter().find(|x| x.0 == bits).map_or(format!("{of} {bits}"), |x| x.2.to_owned())).show_ui(ui, |ui| for x in &l { ui.selectable_value(&mut n, x.0, x.2); }); n };
    let new = match t.kind {
        Kind::Float => { let mut v = f32::from_bits(bits); match t.range { Some((a, b)) => { let (a, b) = (f32::from_bits(a), f32::from_bits(b)); ui.add(egui::Slider::new(&mut v, a..=b).clamping(egui::SliderClamping::Never)); } None => { let speed = (v.abs() * 0.01).max(0.01); ui.add(egui::DragValue::new(&mut v).speed(speed)); } } v.to_bits() }
        Kind::Whole => { let mut v = bits; match t.range { Some((a, b)) => { ui.add(egui::Slider::new(&mut v, a..=b).clamping(egui::SliderClamping::Never)); } None => { ui.add(egui::DragValue::new(&mut v)); } } v }
        Kind::Signed => { let mut v = bits as i32; match t.range { Some((a, b)) => { ui.add(egui::Slider::new(&mut v, a as i32..=b as i32).clamping(egui::SliderClamping::Never)); } None => { ui.add(egui::DragValue::new(&mut v)); } } v as u32 }
        Kind::Switch => { let mut v = bits != 0; ui.checkbox(&mut v, ""); v as u32 }
        Kind::Color => { let mut c = bits.to_be_bytes(); if ui.color_edit_button_srgba_unmultiplied(&mut c).changed() { u32::from_be_bytes(c) } else { bits } }
        Kind::Item => all("Item", ui), Kind::Sound => all("Sound", ui),
    }; (new != bits).then_some(new)
}
/// Rust in colours.
fn colours(s: &str, size: f32) -> LayoutJob {
    let q = p(); let light = is_light(); let pick = |a: u32, b: u32| { let c = if light { b } else { a }; Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8) }; let (word, text, talk, number, name) = (pick(0xE78BD0, 0xA02A86), pick(0xA6D189, 0x3F7A1C), pick(0x7F8596, 0x77808F), pick(0xEFA06B, 0xAD5410), pick(0x7FC4E8, 0x1C6E9A));
    let mut j = LayoutJob::default(); let mut put = |t: &str, c: Color32| j.append(t, 0., TextFormat::simple(egui::FontId::monospace(size), c)); let b = s.as_bytes(); let mut i = 0;
    while i < b.len() {
        let from = i; let c = b[i];
        if s[i..].starts_with("//") { i += s[i..].find('\n').unwrap_or(s.len() - i); put(&s[from..i], talk); }
        else if s[i..].starts_with("/*") { i += s[i..].find("*/").map_or(s.len() - i, |n| n + 2); put(&s[from..i], talk); }
        else if c == b'"' { i += 1; while i < b.len() && b[i] != b'"' { i += if b[i] == b'\\' { 2 } else { 1 }; } i = (i + 1).min(b.len()); while !s.is_char_boundary(i) { i += 1; } put(&s[from..i], text); }
        else if c.is_ascii_digit() { while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) { i += 1; } put(&s[from..i], number); }
        else if c.is_ascii_alphabetic() || c == b'_' { while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; } let w = &s[from..i]; put(w, if WORDS.contains(&w) { word } else if b.get(i) == Some(&b'!') || c.is_ascii_uppercase() { name } else { q.text }); }
        else { i += 1; while i < b.len() && !b[i].is_ascii_alphanumeric() && b[i] != b'_' && b[i] != b'"' && b[i] != b'/' || !s.is_char_boundary(i) { i += 1; } put(&s[from..i], q.text); }
    } j
}
impl App {
    fn code_folder(&self) -> PathBuf { folder(&self.set.library) }
    /// The mods that go into the next test race or the running game.
    fn code_names(&self) -> Vec<String> { let d = self.cups.open.as_ref().map(|o| &o.1.code_mods); let mut l = self.set.play.code.clone(); for n in d.into_iter().flatten() { if !l.contains(n) { l.push(n.clone()); } } l }
    pub fn code_open(&mut self, f: PathBuf) { match std::fs::read_to_string(&f) { Ok(t) => { let c = &mut self.code; c.stamp = stamp(&f); c.text = t.replace("\r\n", "\n"); c.saved = true; c.open = Some(f); } Err(e) => self.code.said = format!("This file can't be read: {e}") } }
    fn code_save(&mut self) -> bool { let c = &mut self.code; let Some(f) = &c.open else { return true }; if c.saved { return true; } match crate::vfs::write_safely(f, c.text.as_bytes()) { Ok(()) => { c.saved = true; c.stamp = stamp(f); true } Err(e) => { c.said = e; false } } }
    /// Compiles what is chosen; a running game gets it at once.
    pub fn code_build(&mut self, ctx: &egui::Context) {
        if self.code.job.is_some() || !self.code_save() { return; } let mut names = self.code_names(); let dir = self.code_folder(); let layout = self.live.drive.as_ref().and_then(|d| d.code.as_ref()).map(|c| c.built.layout);
        if let Some(n) = self.code.open.as_ref().and_then(|f| f.strip_prefix(&dir).ok()).and_then(|p| p.iter().next()).map(|n| n.to_string_lossy().into_owned()) && layout.is_none() && !names.contains(&n) { names.push(n); } if names.is_empty() { self.code.said = "Turn on a mod first.".into(); return; }
        self.code.said = "Building".into(); for n in &names { for f in watched(&dir, n) { if let Some(t) = stamp(&f) { self.code.stamps.insert(f, t); } } }
        self.code.job = Some(Job::start(ctx, "Building the mods", move || Ok(match compile(&dir, &names, layout.unwrap_or_default()) { Ok(b) => (b.warnings.clone(), String::new(), Some(Arc::new(b))), Err(t) => (t.messages, t.text, None) })));
    }
    /// Takes finished builds, and builds again when a file was changed in another program.
    pub fn poll_code(&mut self, ctx: &egui::Context) {
        if let Some(r) = finished(&mut self.code.job) { match r {
            Ok((m, _, Some(b))) => { let t = Instant::now(); self.code.said = if let Some(d) = self.live.drive.as_mut().filter(|d| d.code.is_some()) { match d.code_swap(b) { Ok(()) => { if self.code.again { self.code.run = self.code.start_drive(); } format!("In the game, after {:.0} ms.", t.elapsed().as_secs_f32() * 1000.) } Err(e) => e } } else { "No mistakes.".into() }; self.code.messages = m; }
            Ok((m, t, None)) => { self.code.said = t; self.code.messages = m; } Err(e) => self.code.said = e } }
        if let Some(mut r) = self.code.run.take() { match self.live.drive.as_mut().ok_or("The game is closed.".to_owned()).and_then(|d| d.code_drive(&mut r, ctx.input(|i| i.time))) { Ok(None) => { self.code.run = Some(r); ctx.request_repaint_after(std::time::Duration::from_millis(50)); } Ok(Some(x)) => self.code.report = Some(Ok(x)), Err(e) => self.code.report = Some(Err(e)) } }
        if let Some(Ok(t)) = finished(&mut self.code.look) { self.code.tools = Some(t); } if self.page != Page::Code && self.live.drive.as_ref().is_none_or(|d| d.code.is_none()) { return; }
        // while someone looks, what the mods show follows closely
        if self.page == Page::Code && self.code.run.is_none() && self.code.glanced.is_none_or(|t| t.elapsed().as_millis() >= 150) && let Some(d) = self.live.drive.as_mut().filter(|d| d.code.is_some()) { self.code.glanced = Some(Instant::now()); d.code_look(); ctx.request_repaint_after(std::time::Duration::from_millis(160)); }
        if self.code.looked.is_some_and(|t| t.elapsed().as_millis() < 700) { return; } self.code.looked = Some(Instant::now()); let dir = self.code_folder(); self.code.mods = project::list(&dir); ctx.request_repaint_after(std::time::Duration::from_millis(750));
        if self.code.run.is_none() && let Some(d) = &mut self.live.drive { d.code_look(); }
        if let Some(f) = self.code.open.clone() && self.code.saved && stamp(&f).is_some() && stamp(&f) != self.code.stamp { self.code_open(f); }
        if self.code.job.is_none() && self.live.drive.as_ref().is_some_and(|d| d.code.is_some()) { let new = self.code_names().iter().flat_map(|n| watched(&dir, n)).any(|f| { let t = stamp(&f); t.is_some() && self.code.stamps.get(&f) != t.as_ref() }); if new { self.code_build(ctx); } }
    }
    pub fn code_page(&mut self, ui: &mut Ui) {
        let q = p(); let ctx = ui.ctx().clone(); let dir = self.code_folder();
        if self.code.tools.is_none() && self.code.look.is_none() { self.code.look = Some(Job::start(&ctx, "Looking for Rust", || Ok(toolchain::find().map(|t| t.version)))); }
        egui::Panel::left("code mods").default_size(290.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            title(ui, "Mods in Rust"); note(ui, "Your own rules, objects, items, screens, anything. Only for those who want to write code: nothing else in the studio needs this.");
            match self.code.tools.clone() { None => { ui.spinner(); } Some(Ok(v)) => note(ui, v), Some(Err(m)) => { ui.add_space(6.); ui.label(egui::RichText::new(&m.message).color(q.accent)); if m.command.starts_with("http") { ui.hyperlink(&m.command); } else { ui.horizontal(|ui| { ui.code(&m.command); if tool(ui, ic::COPY, false, "Copy").clicked() { ctx.copy_text(m.command.clone()); } }); note(ui, "Type this in a terminal."); } if wide(ui, "Look again").clicked() { self.code.tools = None; } } }
            head(ui, "Your mods"); let mods = self.code.mods.clone(); let mut open = None; let has = self.cups.open.as_ref().map(|o| o.1.name.clone()); let mut turned = false;
            for m in &mods {
                let here = self.code.open.as_ref().is_some_and(|f| f.starts_with(dir.join(m))); if item(ui, ic::CODE, if self.code_names().contains(m) { q.accent } else { q.dim }, m, "", here).clicked() { open = Some(dir.join(m).join("src/lib.rs")); }
                ui.horizontal(|ui| { ui.add_space(20.); let l = &mut self.set.play.code; let mut on = l.contains(m); if ui.checkbox(&mut on, "In test races").changed() { if on { l.push(m.clone()); } else { l.retain(|x| x != m); } turned = true; }
                    if let (Some(n), Some((file, x))) = (&has, self.cups.open.as_mut()) { let mut on = x.code_mods.contains(m); if ui.checkbox(&mut on, "In the distribution").on_hover_text(n).changed() { if on { x.code_mods.push(m.clone()); } else { x.code_mods.retain(|y| y != m); } if let Err(e) = x.save(file) { self.code.said = e; } turned = true; } } });
                if here { for (n, f) in project::pictures(&dir, m) { ui.horizontal(|ui| { ui.add_space(20.); if ui.selectable_label(false, format!("{}  {n}", ic::IMAGE)).on_hover_text(format!("picture!(\"{n}\")  Click to copy")).clicked() { ctx.copy_text(format!("picture!(\"{n}\")")); } if tool(ui, ic::FOLDER_OPEN, false, "Show the file").clicked() { _ = std::process::Command::new("explorer").arg("/select,").arg(&f).spawn(); } }); }
                    ui.horizontal(|ui| { ui.add_space(20.); if ui.button(format!("{}  Add a picture", ic::PLUS)).on_hover_text("Copied into the mod, for picture! in its code").clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "gif"]).pick_file() { let to = dir.join(m).join("pictures"); if let Err(e) = std::fs::create_dir_all(&to).and_then(|()| std::fs::copy(&f, to.join(f.file_name().unwrap_or_default()))) { self.code.said = e.to_string(); } } });
                    for f in files(&dir.join(m)) { let n = f.strip_prefix(dir.join(m)).unwrap_or(&f).to_string_lossy().replace('\\', "/"); ui.horizontal(|ui| { ui.add_space(20.); if ui.selectable_label(self.code.open.as_ref() == Some(&f), n).clicked() { open = Some(f.clone()); } }); } }
            }
            if turned { _ = self.set.save(); if self.live.drive.as_ref().is_some_and(|d| d.code.is_some()) { self.code_build(&ctx); } } if let Some(f) = open && self.code_save() { self.code_open(f); self.code.api = None; }
            head(ui, "New"); ui.add(egui::TextEdit::singleline(&mut self.code.name).hint_text("Name, like moon-gravity").desired_width(f32::INFINITY)); let t = project::TEMPLATES; self.code.from_scratch = self.code.from_scratch.min(t.len() - 1);
            egui::ComboBox::from_id_salt("template").width(ui.available_width() - 8.).selected_text(t[self.code.from_scratch].1).show_ui(ui, |ui| for (i, x) in t.iter().enumerate() { ui.selectable_value(&mut self.code.from_scratch, i, x.1); });
            if wide(ui, &format!("{}  Make it", ic::PLUS)).clicked() { match project::create(&dir, self.code.name.trim(), t[self.code.from_scratch].0) { Ok(f) => { self.set.play.code.push(self.code.name.trim().into()); _ = self.set.save(); self.code.name.clear(); self.code.looked = None; if self.code_save() { self.code_open(f); } } Err(e) => self.code.said = e } }
            ui.add_space(8.); if wide(ui, &format!("{}  Open the folder", ic::FOLDER_OPEN)).on_hover_text("Any editor will do. The studio notices when a file is saved").clicked() { _ = std::fs::create_dir_all(&dir); _ = std::process::Command::new("explorer").arg(&dir).spawn(); }
            if wide(ui, &format!("{}  How it works", ic::BOOK_OPEN)).clicked() { self.code.api = Some(GUIDE.into()); self.code.find.clear(); } if wide(ui, &format!("{}  Every function", ic::LIST_MAGNIFYING_GLASS)).clicked() { self.code.api = Some(mkw_modkit::api_list()); self.code.find.clear(); }
        }));
        egui::Panel::right("code game").default_size(430.).size_range(300.0..=900.0).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| self.code_game(ui, &ctx));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back).inner_margin(14)).show(ui, |ui| self.code_text(ui, &ctx));
    }
    /// The test drive of the mod that's open: a list of steps the studio does in the game by itself.
    fn code_drives(&mut self, ui: &mut Ui) {
        let Some(home) = self.code.open.as_ref().and_then(|f| Some(self.code_folder().join(f.strip_prefix(self.code_folder()).ok()?.components().next()?))) else { return }; let f = home.join(DRIVE); let q = p(); head(ui, "Test drive");
        if !f.is_file() { note(ui, "The studio can drive to a place by itself, hand out items and check what happens, again after every change."); if ui.button(format!("{}  Write one", ic::PLUS)).clicked() && self.code_save() { match std::fs::write(&f, FIRST_DRIVE) { Ok(()) => self.code_open(f), Err(e) => self.code.said = e.to_string() } } return; }
        ui.horizontal_wrapped(|ui| {
            if let Some(r) = &self.code.run { ui.spinner(); ui.label(format!("Step {}", r.step() + 1)); if ui.button("Stop").clicked() { self.code.run = None; if let Some(d) = &self.live.drive { for b in ["A", "B", "L", "R", "Z"] { _ = d.hold(b, false); } d.stick(0., 0.); } } }
            else if ui.button(format!("{}  Drive", ic::FLAG_CHECKERED)).clicked() && self.code_save() { self.code.report = None; self.code.run = self.code.start_drive(); }
            if ui.button("Edit the steps").clicked() && self.code_save() { self.code_open(f); } ui.checkbox(&mut self.code.again, "After every change");
        });
        match &self.code.report { Some(Ok(r)) => { ui.label(egui::RichText::new(if r.passed { format!("{}  All of it worked", ic::CHECK) } else { format!("{}  Something didn't work", ic::WARNING) }).color(if r.passed { q.accent } else { Color32::from_rgb(235, 90, 80) })); for d in r.steps.iter().filter(|d| !d.ok || !d.note.is_empty()) { ui.label(dim(format!("{}. {} at {:.1} s  {}", d.step + 1, if d.ok { "done" } else { "failed" }, d.time, d.note))); } } Some(Err(e)) => { ui.label(egui::RichText::new(e).color(Color32::from_rgb(235, 90, 80))); } None => {} }
    }
    /// The numbers of the mods in the game, to turn while it runs, and what they show.
    fn code_dials(&mut self, ui: &mut Ui) {
        let Some(c) = self.live.drive.as_ref().and_then(|d| d.code.as_ref()) else { return }; let (dials, watches) = (c.dials.clone(), c.watches.clone()); let several = dials.iter().any(|x| x.0.owner != dials[0].0.owner); let mut turn = None; let mut keep = None;
        if !dials.is_empty() { head(ui, "Dials"); }
        for (n, (t, bits)) in dials.iter().enumerate() {
            if several && (n == 0 || dials[n - 1].0.owner != t.owner) { ui.label(dim(&t.owner)); }
            ui.horizontal(|ui| {
                let r = ui.allocate_ui(vec2(120., 20.), |ui| { ui.set_min_width(120.); ui.add(egui::Label::new(words(&t.name)).truncate()) }).inner; if !t.about.is_empty() { r.on_hover_text(&t.about); } if let Some(b) = dial(ui, t, *bits) { turn = Some((t.clone(), b)); }
                if *bits != t.start { if tool(ui, ic::ARROW_COUNTER_CLOCKWISE, false, &format!("Back to {}", t.code(t.start))).clicked() { turn = Some((t.clone(), t.start)); } if tool(ui, ic::PENCIL_SIMPLE, false, "Write this into the code").clicked() { keep = Some((t.clone(), *bits)); } }
            });
        }
        if let Some((t, b)) = turn && let Some(d) = &mut self.live.drive && let Err(e) = d.code_turn(&t, b) { self.code.said = e; }
        // the changed file is noticed and built like one changed anywhere else
        if let Some((t, b)) = keep && self.code_save() { let was = self.code.open.clone(); match keep_tune(&self.code_folder(), &t, b) { Ok(f) => { self.code.said = format!("{} is {} in the code now.", t.name, t.code(b)); if was.as_ref() == Some(&f) { self.code_open(f); } } Err(e) => self.code.said = e } }
        if !watches.is_empty() { head(ui, "Watched"); egui::Grid::new("watched").num_columns(2).spacing([16., 4.]).show(ui, |ui| for (a, b) in &watches { ui.label(dim(a)); ui.label(egui::RichText::new(b).monospace()); ui.end_row(); }); }
    }
    fn code_game(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p(); let on = self.live.drive.is_some(); let busy = !self.live.job_idle();
        if on || busy { let w = ui.available_width(); ui.allocate_ui(vec2(w, w * 9. / 16.), |ui| { ui.set_min_size(vec2(w, w * 9. / 16.)); self.live_small(ui, ctx); }); note(ui, "Click the picture to drive. A controller works too."); }
        ui.horizontal_wrapped(|ui| {
            if ui.button(format!("{}  {}", ic::PLAY, if on { "Start again" } else { "Race with the mods" })).on_hover_text("The open track, here in this window").clicked() && !busy && self.code_save() { self.race_live(ctx, crate::race::From::Open, None); self.page = Page::Code; } if on && ui.button(format!("{}  Stop", ic::STOP)).clicked() { self.live_stop(); }
        });
        let Some(d) = &mut self.live.drive else { return }; let Some(c) = &d.code else { note(ui, "This game runs without mods. Turn one on and start again."); return }; let s = c.status.clone(); let crash = c.crash.clone(); let log = c.log.clone(); let mut ask = None;
        if let Some(s) = &s {
            ui.horizontal_wrapped(|ui| { if ui.selectable_label(s.frozen, format!("{}  Freeze", ic::PAUSE)).clicked() { ask = Some(Command::Freeze(!s.frozen)); } if s.frozen && ui.button("One frame").clicked() { ask = Some(Command::Step(1)); } let was = self.code.slow; for (n, t) in [(0, "Full speed"), (1, "Half"), (3, "Quarter")] { ui.selectable_value(&mut self.code.slow, n, t); } if was != self.code.slow { ask = Some(Command::Slow(self.code.slow)); } });
            for m in &s.mods { ui.horizontal(|ui| { ui.label(egui::RichText::new(if m.failed { ic::WARNING } else { ic::CHECK }).color(if m.failed { Color32::from_rgb(235, 90, 80) } else { q.accent })); ui.label(&m.name); if m.failed { ui.label(dim("stopped. It runs again after the next save")); } }); }
        } else { note(ui, "Waiting for the game to load its code."); }
        if let Some(a) = ask && let Err(e) = d.code_ask(a) { self.code.said = e; }
        self.code_dials(ui); self.code_drives(ui); let Some(d) = &mut self.live.drive else { return };
        if let Some(x) = crash { head(ui, "What went wrong"); egui::ScrollArea::vertical().id_salt("crash").max_height(220.).show(ui, |ui| ui.add(egui::Label::new(egui::RichText::new(x).monospace()).selectable(true))); }
        ui.horizontal(|ui| { head(ui, "What the mods say"); if !log.is_empty() && tool(ui, ic::TRASH, false, "Empty").clicked() && let Some(c) = d.code.as_mut() { c.log.clear(); } }); egui::ScrollArea::vertical().id_salt("log").stick_to_bottom(true).auto_shrink(false).show(ui, |ui| ui.add(egui::Label::new(egui::RichText::new(if log.is_empty() { "Nothing yet. log! writes here." } else { &log }).monospace()).selectable(true)));
    }
    fn code_text(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p();
        if let Some(t) = self.code.api.clone() {
            ui.horizontal(|ui| { if ui.button(format!("{}  Back to the code", ic::ARROW_LEFT)).clicked() { self.code.api = None; } ui.add(egui::TextEdit::singleline(&mut self.code.find).hint_text("Find").desired_width(260.)); }); ui.add_space(8.); let find = self.code.find.to_lowercase();
            let s: String = if find.is_empty() { t } else { t.lines().filter(|l| l.to_lowercase().contains(&find)).collect::<Vec<_>>().join("\n") }; egui::ScrollArea::both().id_salt("api").auto_shrink(false).show(ui, |ui| ui.add(egui::Label::new(egui::RichText::new(s).monospace()).selectable(true).extend())); return;
        }
        let Some(f) = self.code.open.clone() else { ui.centered_and_justified(|ui| ui.label(dim("Choose a mod on the left, or make a new one. What you save goes into the running game at once."))); return };
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) { self.code_build(ctx); }
        ui.horizontal(|ui| { let n = f.strip_prefix(self.code_folder()).unwrap_or(&f).to_string_lossy().replace('\\', "/"); ui.label(egui::RichText::new(format!("{n}{}", if self.code.saved { "" } else { "  •" })).font(bold(16.))); if ui.button(if self.live.drive.as_ref().is_some_and(|d| d.code.is_some()) { "Save and put into the game   Ctrl+S" } else { "Save and check   Ctrl+S" }).clicked() { self.code_build(ctx); } if self.code.job.is_some() { ui.spinner(); } ui.label(dim(self.code.said.lines().next().unwrap_or(""))); });
        let bad = self.code.messages.clone(); if !bad.is_empty() { egui::Panel::bottom("code messages").resizable(true).default_size(170.).show_separator_line(false).frame(egui::Frame::new().fill(q.back)).show(ui, |ui| egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| for m in &bad {
            let c = if m.level == "error" { Color32::from_rgb(235, 90, 80) } else { q.dim }; let at = m.file.as_ref().map_or(String::new(), |f| format!("{f}:{}  ", m.line)); let r = ui.add(egui::Label::new(egui::RichText::new(format!("{at}{}", m.text)).color(c)).sense(egui::Sense::click())).on_hover_text(egui::RichText::new(&m.rendered).monospace());
            if r.clicked() && let Some(x) = &m.file { let to = self.code_folder().join(x); if self.code.open.as_ref() != Some(&to) && to.is_file() && self.code_save() { self.code_open(to); } self.code.jump = Some(m.line.max(1) as usize - 1); }
        })); }
        let here: Vec<(usize, bool)> = bad.iter().filter(|m| m.file.as_ref().is_some_and(|x| self.code_folder().join(x) == f)).map(|m| (m.line as usize, m.level == "error")).collect(); let jump = self.code.jump.take();
        egui::ScrollArea::both().id_salt(("code", &f)).auto_shrink(false).show(ui, |ui| ui.horizontal_top(|ui| {
            let n = self.code.text.split('\n').count(); let mut j = LayoutJob::default(); for i in 1..=n { let c = here.iter().find(|h| h.0 == i).map_or(q.dim.gamma_multiply(0.6), |h| if h.1 { Color32::from_rgb(235, 90, 80) } else { q.accent }); j.append(&format!("{i:>4}\n"), 0., TextFormat::simple(egui::FontId::monospace(14.), c)); } ui.add_space(2.); ui.vertical(|ui| { ui.add_space(2.); ui.add(egui::Label::new(j).selectable(false)); });
            let mut lay = |ui: &Ui, t: &dyn egui::TextBuffer, _: f32| { let mut j = colours(t.as_str(), 14.); j.wrap.max_width = f32::INFINITY; ui.fonts_mut(|f| f.layout_job(j)) };
            let o = egui::TextEdit::multiline(&mut self.code.text).code_editor().frame(egui::Frame::NONE).desired_width(f32::INFINITY).desired_rows(30).layouter(&mut lay).show(ui); if o.response.changed() { self.code.saved = false; }
            if let Some(l) = jump { let at = self.code.text.split('\n').take(l).map(|s| s.chars().count() + 1).sum::<usize>(); let c = egui::text::CCursor::new(at); let r = o.galley.pos_from_cursor(c).translate(o.galley_pos.to_vec2()); ui.scroll_to_rect(r.expand(60.), Some(egui::Align::Center)); let mut s = o.state; s.cursor.set_char_range(Some(egui::text::CCursorRange::one(c))); s.store(ui.ctx(), o.response.id); o.response.request_focus(); }
        }));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_first_test_drive_can_be_read() { assert_eq!(steps(FIRST_DRIVE).unwrap().len(), 6); }
    #[test]
    fn colours_keep_every_letter() { for s in ["fn main() { let a = \"x\\\"y\"; } // done", "\"never ends", "/* é", "é\"ü", "1.5e3 'a' 0xFFu32..", "\"\\", ""] { let j = colours(s, 14.); assert_eq!(j.text, s); } }
}
