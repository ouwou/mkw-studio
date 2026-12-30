//! The first start: finds Dolphin and the game's disc, unpacks the disc, and says in plain words what is wrong if something is.
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}};
use std::time::{Duration, Instant};

use egui::{Color32, Margin, RichText, Ui};

use crate::jobs::{self, Job};
use crate::theme::{icon as ic, *};
use crate::{App, play};

type Res<T> = Result<T, String>;
pub const DOLPHIN_PAGE: &str = "https://dolphin-emu.org/download/";
/// What an unpacked American disc takes, in megabytes, and what has to be free for it.
const SIZE: u64 = 2560;
const ROOM: u64 = SIZE + 500;

/// Where a new user's tracks and the unpacked game go.
pub fn home() -> PathBuf { std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("MKW Studio") }

/// The unpacked game in or around a folder someone chose, and what won't work with it, if anything.
pub fn check(at: &Path) -> Res<(PathBuf, Option<String>)> {
    let up = |n: usize| at.ancestors().nth(n).map(Path::to_path_buf);
    let root = [Some(at.to_path_buf()), Some(at.join("DATA")), up(1), up(2), up(3)].into_iter().flatten().find(|p| p.join("files/Race/Course").is_dir())
        .ok_or_else(|| format!("{} isn't an unpacked Mario Kart Wii: there's no files/Race/Course in it.", at.display()))?;
    let need = ["sys/main.dol", "sys/boot.bin", "files/rel/StaticR.rel", "files/Race/Common.szs", "files/Scene/UI/MenuSingle.szs"];
    if let Some(n) = need.iter().find(|n| !root.join(n).is_file()) { return Err(format!("This copy isn't complete: {n} is missing. The folder needs both \"files\" and \"sys\".")); }
    let id = std::fs::read(root.join("sys/boot.bin")).ok().and_then(|b| b.get(..6).map(|b| String::from_utf8_lossy(b).into_owned())).unwrap_or_default();
    let known = play::REGIONS.iter().any(|r| id == format!("RMC{}01", r.0)); let was = play::region(); if known { play::look_region(&root); }
    let bad = if !known { Some(format!("This is {}. Tracks can be made and changed with it, but racing on them and building distributions need the American, European or Japanese one.", version(&id))) }
        else if std::fs::read(root.join("files/rel/StaticR.rel")).map_err(|e| e.to_string()).and_then(|mut r| play::patch_rel(&mut r, false, 0)).is_err() { Some("The game's code in this copy was changed by a mod. Tracks can be made and changed with it, but racing on them and building distributions need an unchanged copy.".into()) } else { None }; play::set_region(was);
    Ok((root, bad))
}
fn version(id: &str) -> String {
    match id.as_bytes() { [b'R', b'M', b'C', r, b'0', b'1'] => format!("the {} version ({id})", match r { b'P' => "European", b'J' => "Japanese", b'K' => "Korean", b'E' => "American", _ => "unknown" }), [b'R', b'M', b'C', ..] => format!("a changed version ({id})"), _ => format!("another game ({})", if id.chars().all(|c| c.is_ascii_alphanumeric()) && !id.is_empty() { id } else { "no Wii disc" }) }
}
/// The program next to Dolphin that opens discs.
fn tool(dolphin: &Path) -> Res<PathBuf> {
    let t = dolphin.with_file_name("DolphinTool.exe");
    if t.is_file() { Ok(t) } else { Err(format!("This Dolphin has no DolphinTool.exe next to it, so it's an old one or not complete. Get the newest from {DOLPHIN_PAGE}, or unpack the disc yourself and choose the folder.")) }
}
fn quiet(t: &Path) -> Command {
    let mut c = Command::new(t); c.stdin(Stdio::null()).stderr(Stdio::piped()).stdout(Stdio::piped());
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); c
}
/// The six letters every disc begins with. Read straight from the image where its kind allows that.
fn disc_id(p: &Path) -> Option<String> {
    let mut f = std::fs::File::open(p).ok()?; let mut b = [0; 6]; f.read_exact(&mut b).ok()?;
    let at = match &b[..4] { b"WBFS" => 0x200, b"CISO" => 0x8000, b"WIA\x01" | b"RVZ\x01" => 0x58, [0x01, 0xC0, 0x0B, 0xB1] => return None, _ => 0 };
    f.seek(SeekFrom::Start(at)).ok()?; f.read_exact(&mut b).ok()?; Some(String::from_utf8_lossy(&b).into_owned())
}
const DISCS: [&str; 7] = ["iso", "wbfs", "rvz", "ciso", "gcz", "wia", "nkit"];
fn is_disc(p: &Path) -> bool { p.extension().is_some_and(|e| DISCS.iter().any(|d| e.eq_ignore_ascii_case(d))) }
#[derive(Clone)]
pub struct Disc { pub path: PathBuf, pub id: String }
/// Mario Kart Wii discs in Dolphin's game folders and the usual places, the American ones first.
fn find_discs(dolphin: &Path) -> Vec<Disc> {
    fn look(d: &Path, deep: usize, left: &mut usize, out: &mut Vec<Disc>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            if *left == 0 { return; } *left -= 1; let p = e.path(); let Ok(t) = e.file_type() else { continue };
            if t.is_dir() { if deep > 0 && !e.file_name().to_string_lossy().starts_with(['.', '$']) { look(&p, deep - 1, left, out); } }
            else if is_disc(&p) && let Some(id) = disc_id(&p).filter(|i| i.starts_with("RMC")) && !out.iter().any(|o| o.path == p) { out.push(Disc { path: p, id }); }
        }
    }
    let ini = std::fs::read_to_string(play::dolphin_user(dolphin).join("Config/Dolphin.ini")).unwrap_or_default();
    let mut l: Vec<PathBuf> = ini.lines().filter_map(|l| l.split_once('=')).filter(|x| x.0.starts_with("ISOPath") && !x.0.starts_with("ISOPaths")).map(|x| x.1.trim().into()).collect();
    if let Some(h) = std::env::var_os("USERPROFILE").map(PathBuf::from) { l.extend(["Downloads", "Desktop", "Documents"].map(|d| h.join(d))); }
    let mut out = vec![]; for d in l { look(&d, 3, &mut 20_000, &mut out); }
    out.sort_by_key(|d| play::REGIONS.iter().position(|r| d.id == format!("RMC{}01", r.0)).unwrap_or(9)); out
}
/// Free megabytes where a folder is, or will be.
fn free(at: &Path) -> Option<u64> {
    let d = at.ancestors().find(|p| p.is_dir())?; let mut n = 0u64; let w = windows::core::HSTRING::from(d.as_os_str());
    unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&w, Some(&mut n), None, None).ok()? }; Some(n >> 20)
}
fn weight(d: &Path) -> u64 { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| match e.metadata() { Ok(m) if m.is_dir() => weight(&e.path()), Ok(m) => m.len(), _ => 0 }).sum() }
#[derive(Default)]
pub struct Progress { pub done: AtomicU32, pub stop: AtomicBool }
/// Unpacks a disc into a folder that doesn't exist yet, or finds that it's there already.
pub fn unpack(dolphin: &Path, disc: &Path, to: &Path, at: &Progress) -> Res<PathBuf> {
    if to.join("files").is_dir() && let Ok((p, None)) = check(to) { return Ok(p); }
    if std::fs::read_dir(to).is_ok_and(|mut d| d.next().is_some()) { return Err(format!("{} already holds something else. Choose another folder for the game.", to.display())); }
    if !disc.is_file() { return Err(format!("There's no {}.", disc.display())); }
    if let Some(id) = disc_id(disc) && !id.starts_with("RMC") { return Err(format!("That isn't Mario Kart Wii but {}.", version(&id))); }
    let t = tool(dolphin)?;
    if let Some(n) = free(to) && n < ROOM { return Err(format!("There isn't enough room: the game needs {:.1} GB and only {:.1} GB are free there. Choose another folder.", ROOM as f32 / 1000., n as f32 / 1000.)); }
    // unpacked beside it first, so that a half unpacked game is never taken for a whole one
    let mut half = to.as_os_str().to_owned(); half.push(" (unpacking)"); let half = PathBuf::from(half);
    if half.is_dir() { std::fs::remove_dir_all(&half).map_err(|e| format!("{}: {e}", half.display()))?; }
    std::fs::create_dir_all(&half).map_err(|e| format!("{}: {e}", half.display()))?;
    let log = half.join("messages.txt"); let f = std::fs::File::create(&log).map_err(|e| e.to_string())?;
    let mut c = quiet(&t); c.arg("extract").arg("-i").arg(disc).arg("-o").arg(&half).args(["-g", "-q"]).stdout(f.try_clone().map_err(|e| e.to_string())?).stderr(f);
    let mut c = c.spawn().map_err(|e| format!("Couldn't start {}: {e}", t.display()))?; let mut seen = Instant::now();
    let end = loop {
        if at.stop.load(Relaxed) { _ = c.kill(); _ = c.wait(); _ = std::fs::remove_dir_all(&half); return Err("Stopped.".into()); }
        match c.try_wait() { Ok(Some(s)) => break s, Ok(None) => {} Err(e) => return Err(e.to_string()) }
        if seen.elapsed().as_millis() > 400 { at.done.store((weight(&half) * 100 / (SIZE << 20)).min(99) as u32, Relaxed); seen = Instant::now(); } std::thread::sleep(Duration::from_millis(80));
    };
    let said = std::fs::read_to_string(&log).unwrap_or_default(); let clean = |e: String| { _ = std::fs::remove_dir_all(&half); e };
    let from = if half.join("DATA").is_dir() { half.join("DATA") } else { half.clone() };
    if let Err(e) = check(&from) { let said = said.trim(); return Err(clean(if end.success() && said.is_empty() { format!("Dolphin unpacked the disc, but: {e}") } else { format!("Dolphin couldn't unpack this disc. The file may be broken. {}", said.chars().take(300).collect::<String>()) })); }
    if to.is_dir() { _ = std::fs::remove_dir(to); }
    // a virus scanner may still hold the new files for a moment
    let mut n = 0; while let Err(e) = std::fs::rename(&from, to) { n += 1; if n > 25 { return Err(format!("The game is unpacked in {}, but couldn't be moved to {}: {e}", from.display(), to.display())); } std::thread::sleep(Duration::from_millis(200)); }
    _ = std::fs::remove_dir_all(&half); at.done.store(100, Relaxed); check(to).map(|x| x.0)
}

type Found = (Option<PathBuf>, Vec<Disc>);
#[derive(Default)]
pub struct First {
    /// Shown again from the settings.
    pub open: bool,
    look: Option<Job<Res<Found>>>,
    looked: bool,
    discs: Vec<Disc>,
    work: Option<(Job<Res<PathBuf>>, Arc<Progress>)>,
    to: Option<PathBuf>,
    /// A copy that works only partly, until the user says it will do.
    almost: Option<(PathBuf, String)>,
    wrong: Option<String>,
}
impl First {
    pub fn busy(&self) -> bool { self.look.is_some() || self.work.is_some() || !self.looked }
    pub fn count(&self) -> usize { self.discs.len() }
    pub fn wrong(&self) -> Option<&String> { self.wrong.as_ref() }
}
fn step(ui: &mut Ui, n: usize, done: bool, name: &str, add: impl FnOnce(&mut Ui)) {
    let q = p();
    egui::Frame::new().fill(q.panel).corner_radius(12).inner_margin(Margin::same(18)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(28., 28.), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 14., if done { q.go } else { q.raised });
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, if done { ic::CHECK.to_owned() } else { n.to_string() }, bold(14.), if done { Color32::from_rgb(6, 32, 16) } else { q.text });
            ui.label(RichText::new(name).font(bold(17.)));
        });
        ui.add_space(6.); add(ui);
    });
    ui.add_space(10.);
}
impl App {
    pub fn first_use(&self) -> bool { self.first.open || !self.set.game_ok() }
    /// Takes a folder of the unpacked game, or says why not.
    pub fn use_game(&mut self, ctx: &egui::Context, at: &Path, anyway: bool) {
        (self.first.wrong, self.first.almost) = (None, None);
        match check(at) { Ok((p, Some(why))) if !anyway => self.first.almost = Some((p, why)), Ok((p, _)) => { self.set.game = p; self.keep_setup(ctx); } Err(e) => self.first.wrong = Some(e) }
    }
    fn keep_setup(&mut self, ctx: &egui::Context) { if let Err(e) = self.set.save() { self.first.wrong = Some(format!("The settings couldn't be saved: {e}")); } ctx.request_repaint(); }
    fn unpack(&mut self, ctx: &egui::Context, disc: PathBuf) {
        let at = Arc::new(Progress::default()); let to = self.first.to.clone().unwrap_or_else(|| home().join("Game")); let (dol, a) = (self.set.dolphin.clone(), at.clone());
        (self.first.wrong, self.first.almost) = (None, None); self.first.work = Some((Job::start(ctx, "Unpacking the game", move || unpack(&dol, &disc, &to, &a)), at));
    }
    /// Whatever is dropped on the first page: a disc, Dolphin, or the game's folder.
    pub fn first_drop(&mut self, ctx: &egui::Context, f: &Path) {
        if f.is_dir() { self.use_game(ctx, f, false); } else if f.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Dolphin.exe")) { self.set.dolphin = f.into(); self.first.looked = false; self.keep_setup(ctx); }
        else if is_disc(f) { if self.set.dolphin.is_file() { self.unpack(ctx, f.into()); } else { self.first.wrong = Some("Choose Dolphin first: it unpacks the disc.".into()); } } else { self.first.wrong = Some(format!("{} is neither a disc image nor Dolphin.", f.display())); }
    }
    pub fn first_page(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone(); let q = p();
        if let Some(r) = jobs::finished(&mut self.first.look) { if let Ok((d, l)) = r { if !self.set.dolphin.is_file() && let Some(d) = d { self.set.dolphin = d; self.keep_setup(&ctx); } self.first.discs = l; } }
        if !self.first.looked { self.first.looked = true; let now = self.set.dolphin.clone(); self.first.look = Some(Job::start(&ctx, "Looking for Dolphin and the game", move || { let d = if now.is_file() { Some(now) } else { play::find_dolphin() }; let l = find_discs(d.as_deref().unwrap_or(Path::new(""))); Ok((d, l)) })); }
        if let Some((job, a)) = self.first.work.take() { let mut j = Some(job); match jobs::finished(&mut j) { Some(Ok(p)) => self.use_game(&ctx, &p, false), Some(Err(e)) => self.first.wrong = Some(e), None => { self.first.work = Some((j.unwrap(), a)); ctx.request_repaint_after(Duration::from_millis(200)); } } }
        let (dol, game, busy, looking) = (self.set.dolphin.is_file(), self.set.game_ok(), self.first.work.is_some(), self.first.look.is_some());
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| ui.vertical_centered(|ui| {
            ui.set_max_width(620.); ui.add_space((ui.available_height() * 0.07).max(16.));
            ui.label(RichText::new("Mario Kart Wii Studio").font(black(34.))); note(ui, "Two things are needed once: Dolphin, which plays the game, and your own copy of Mario Kart Wii."); ui.add_space(18.);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                step(ui, 1, dol, "Dolphin", |ui| {
                    if dol { note(ui, self.set.dolphin.display().to_string()); } else if looking { ui.horizontal(|ui| { ui.spinner(); ui.label(dim("Looking for it on this computer")); }); } else { note(ui, "It wasn't found on this computer. It's free: download it, unpack it anywhere, then look again."); }
                    ui.add_space(6.);
                    ui.horizontal_wrapped(|ui| {
                        if !dol && ui.button(format!("{}  Get Dolphin", ic::ARROW_SQUARE_OUT)).on_hover_text(DOLPHIN_PAGE).clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(DOLPHIN_PAGE)); }
                        if !dol && ui.add_enabled(!looking, egui::Button::new("Look again")).clicked() { self.first.looked = false; }
                        if ui.add_enabled(!busy, egui::Button::new(if dol { "Choose another" } else { "Choose Dolphin.exe" })).clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Dolphin", &["exe"]).pick_file() { self.set.dolphin = f; self.first.looked = false; self.keep_setup(&ctx); }
                    });
                });
                step(ui, 2, game && !busy, "Your copy of the game", |ui| {
                    if let Some((_, a)) = &self.first.work {
                        let n = a.done.load(Relaxed); note(ui, "Unpacking the disc. The disc image itself isn't changed."); ui.add_space(6.); ui.add(egui::ProgressBar::new(n as f32 / 100.).text(format!("{n}%")).fill(q.accent)); ui.add_space(6.); if ui.button("Stop").clicked() { a.stop.store(true, Relaxed); } return;
                    }
                    if game { note(ui, self.set.game.display().to_string()); } else {
                        note(ui, "A disc image of the American, European or Japanese version: .wbfs, .iso, .rvz and the like. It's unpacked once, so that its files can be read."); ui.add_space(4.);
                        if looking { ui.horizontal(|ui| { ui.spinner(); ui.label(dim("Looking for it on this computer")); }); }
                        for d in self.first.discs.clone().into_iter().take(6) {
                            let good = play::REGIONS.iter().any(|r| d.id == format!("RMC{}01", r.0)); let name = d.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                            if ui.add_enabled_ui(dol, |ui| item(ui, ic::DISC, if good { q.go } else { q.dim }, &name, if good { "Use this" } else { &d.id }, false)).inner.on_hover_text(format!("{}\n{}", d.path.display(), version(&d.id))).clicked() { self.unpack(&ctx, d.path); }
                        }
                    }
                    ui.add_space(6.);
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(dol, egui::Button::new(format!("{}  Choose a disc image", ic::DISC))).on_disabled_hover_text("Choose Dolphin first: it unpacks the disc").clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Wii disc", &DISCS).pick_file() { self.unpack(&ctx, f); }
                        if ui.button(format!("{}  I have it unpacked", ic::FOLDER_OPEN)).on_hover_text("Choose the folder that holds \"files\" and \"sys\"").clicked() && let Some(d) = rfd::FileDialog::new().pick_folder() { self.use_game(&ctx, &d, false); }
                    });
                    if !game { ui.add_space(4.); let to = self.first.to.clone().unwrap_or_else(|| home().join("Game")); ui.horizontal_wrapped(|ui| { ui.label(dim(format!("Unpacked to {} ({:.1} GB)", to.display(), SIZE as f32 / 1000.))); if ui.small_button("Change").clicked() && let Some(d) = rfd::FileDialog::new().pick_folder() { self.first.to = Some(d.join("Mario Kart Wii")); } }); }
                    if let Some((p, why)) = self.first.almost.clone() { ui.add_space(6.); ui.colored_label(q.bad, why); if ui.button("Use it anyway").clicked() { self.use_game(&ctx, &p, true); } }
                });
                step(ui, 3, true, "Your own things", |ui| {
                    note(ui, format!("Tracks, tags and distributions are kept in {}", self.set.library.display())); ui.add_space(6.);
                    if ui.add_enabled(!busy, egui::Button::new("Change")).clicked() && let Some(d) = rfd::FileDialog::new().pick_folder() { self.set.library = d.join("Library"); self.set.output = d.join("Built"); self.keep_setup(&ctx); }
                });
                if let Some(e) = &self.first.wrong { ui.colored_label(q.bad, format!("{}  {e}", ic::WARNING)); ui.add_space(8.); }
                ui.add_enabled_ui(game && !busy, |ui| if primary(ui, if dol { "Start" } else { "Start without Dolphin" }).clicked() { self.first = First { looked: true, ..Default::default() }; self.ready = true; self.start_up(&ctx); });
                ui.add_space(6.); note(ui, "The game and Dolphin's own settings are only read, never changed. All of this can be changed later under Settings."); ui.add_space(24.);
            });
        }));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discs_are_told_apart() {
        let d = std::env::temp_dir().join(format!("mkw-discs-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        for (n, start, at) in [("a.iso", &b""[..], 0), ("b.wbfs", b"WBFS", 0x200), ("c.rvz", b"RVZ\x01", 0x58), ("d.ciso", b"CISO", 0x8000)] { let mut b = vec![0; at + 32]; b[..start.len()].copy_from_slice(start); b[at..at + 6].copy_from_slice(b"RMCP01"); let p = d.join(n); std::fs::write(&p, b).unwrap(); assert_eq!(disc_id(&p).as_deref(), Some("RMCP01"), "{n}"); }
        assert!(version("RMCP01").contains("European")); assert!(version("GM4E01").contains("another game")); assert!(check(&d).is_err()); assert!(free(&d.join("not/there")).is_some()); std::fs::remove_dir_all(&d).unwrap();
    }
}
