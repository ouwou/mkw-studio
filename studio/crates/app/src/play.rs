//! Starts Dolphin straight in a race on the open track.
//!
//! Dolphin gets a small "game mod" description: the player's own game, the track in place of one course, and a few
//! changed instructions. Nothing in the game folder is written.
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use egui::{Key, RichText, Ui};
use mkw_formats::{archive::Archive, kmp::{Kmp, set_f32, set_vec}};
use serde::{Deserialize, Serialize};

use crate::theme::{icon as ic, *};
use crate::{App, vfs};

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Options { pub character: u32, pub vehicle: u32, pub cc: u32, pub cpus: u32, pub level: u32, pub items: u32, pub auto_drift: bool, pub slot: u32, /** In an arena: collect coins instead of popping balloons. */ pub coins: bool, /** Show the flight over the track first. */ pub opening: bool, pub pad: Pad, /** Taken from the track. */ #[serde(skip)] pub laps: u32, /** For the Live page: beside the ordinary build, for the studio's own controller. */ #[serde(skip)] pub live: bool, /** Of the live game: right into a race. */ #[serde(skip)] pub race: bool, /** Only for races in the studio's window. */ #[serde(skip)] pub way: Way, /** As the running game keeps it. */ #[serde(skip)] pub ghost: Vec<u8> }
/// Against the computer, alone against the clock, against a ghost, or only looking at one.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Way { #[default] Race, Trial, Against, Watch }
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub enum Pad { Auto, GameCube, WiiRemote }
impl Pad { pub fn wii_remote(self) -> bool { match self { Pad::Auto => uses_wii_remote(), p => p == Pad::WiiRemote } } }
impl Default for Options {
    fn default() -> Self { Self { character: 0, vehicle: 0x13, cc: 2, cpus: 11, level: 1, items: 0, auto_drift: false, slot: 8, coins: false, opening: false, pad: Pad::Auto, laps: 3, live: false, race: false, way: Way::Race, ghost: vec![] } }
}
/// Name and weight class: 0 light, 1 medium, 2 heavy.
pub const CHARACTERS: [(&str, u32); 24] = [("Mario", 1), ("Baby Peach", 0), ("Waluigi", 2), ("Bowser", 2), ("Baby Daisy", 0), ("Dry Bones", 0), ("Baby Mario", 0), ("Luigi", 1), ("Toad", 0), ("Donkey Kong", 2), ("Yoshi", 1), ("Wario", 2), ("Baby Luigi", 0), ("Toadette", 0), ("Koopa Troopa", 0), ("Daisy", 1), ("Peach", 1), ("Birdo", 1), ("Diddy Kong", 1), ("King Boo", 2), ("Bowser Jr.", 1), ("Dry Bowser", 2), ("Funky Kong", 2), ("Rosalina", 2)];
/// Three per kind: light, medium, heavy.
pub const VEHICLES: [&str; 36] = ["Standard Kart S", "Standard Kart M", "Standard Kart L", "Booster Seat", "Classic Dragster", "Offroader", "Mini Beast", "Wild Wing", "Flame Flyer", "Cheep Charger", "Super Blooper", "Piranha Prowler", "Tiny Titan", "Daytripper", "Jetsetter", "Blue Falcon", "Sprinter", "Honeycoupe", "Standard Bike S", "Standard Bike M", "Standard Bike L", "Bullet Bike", "Mach Bike", "Flame Runner", "Bit Bike", "Sugarscoot", "Wario Bike", "Quacker", "Zip Zip", "Shooting Star", "Magikruiser", "Sneakster", "Spear", "Jet Bubble", "Dolphin Dasher", "Phantom"];
pub const SLOTS: [(&str, &str); 32] = [("Mario Circuit", "castle_course"), ("Moo Moo Meadows", "farm_course"), ("Mushroom Gorge", "kinoko_course"), ("Grumble Volcano", "volcano_course"), ("Toad's Factory", "factory_course"), ("Coconut Mall", "shopping_course"), ("DK Summit", "boardcross_course"), ("Wario's Gold Mine", "truck_course"), ("Luigi Circuit", "beginner_course"), ("Daisy Circuit", "senior_course"), ("Moonview Highway", "ridgehighway_course"), ("Maple Treeway", "treehouse_course"), ("Bowser's Castle", "koopa_course"), ("Rainbow Road", "rainbow_course"), ("Dry Dry Ruins", "desert_course"), ("Koopa Cape", "water_course"), ("GCN Peach Beach", "old_peach_gc"), ("GCN Mario Circuit", "old_mario_gc"), ("GCN Waluigi Stadium", "old_waluigi_gc"), ("GCN DK Mountain", "old_donkey_gc"), ("DS Yoshi Falls", "old_falls_ds"), ("DS Desert Hills", "old_desert_ds"), ("DS Peach Gardens", "old_garden_ds"), ("DS Delfino Square", "old_town_ds"), ("SNES Mario Circuit 3", "old_mario_sfc"), ("SNES Ghost Valley 2", "old_obake_sfc"), ("N64 Mario Raceway", "old_mario_64"), ("N64 Sherbet Land", "old_sherbet_64"), ("N64 Bowser's Castle", "old_koopa_64"), ("N64 DK's Jungle Parkway", "old_donkey_64"), ("GBA Bowser Castle 3", "old_koopa_gba"), ("GBA Shy Guy Beach", "old_heyho_gba")];

/// The game's arenas follow its courses, in the game's own order: Delfino Pier is course 32.
pub const ARENAS: [(&str, &str); 10] = [("Delfino Pier", "venice_battle"), ("Block Plaza", "block_battle"), ("Chain Chomp Wheel", "casino_battle"), ("Funky Stadium", "skate_battle"), ("Thwomp Desert", "sand_battle"), ("GCN Cookie Land", "old_CookieLand_gc"), ("DS Twilight House", "old_House_ds"), ("SNES Battle Course 4", "old_battle4_sfc"), ("GBA Battle Course 3", "old_battle3_gba"), ("N64 Skyscraper", "old_matenro_64")];
/// Every course and arena by its number: name and file.
pub fn places() -> impl Iterator<Item = (u32, (&'static str, &'static str))> + Clone { (0..).zip(SLOTS.iter().chain(&ARENAS).copied()) }
/// A course or an arena by its name.
pub fn place_named(n: &str) -> Result<u32, String> { places().find(|p| p.1.0.eq_ignore_ascii_case(n)).map(|p| p.0).ok_or_else(|| format!("There's no course \"{n}\". There are: {}.", places().map(|p| p.1.0).collect::<Vec<_>>().join(", "))) }
/// Made for battles: many places to start and no checkpoints.
pub fn arena(k: &Kmp) -> bool { k.rows(b"KTPT").len() > 1 && k.rows(b"CKPT").is_empty() }

/// Unused memory below the game, clear of what the console sets up from 0x80003000.
pub const CODE: u32 = 0x8000_2A00;
/// The game's screens for one player's battle.
const BATTLE: u32 = 0x28;
pub const JOIN: u32 = CODE + 0x40;
const TABLE: u32 = CODE + 0x80;
#[path = "../../../engine/regions.rs"]
mod regions;
/// Discs the studio can race on: the letter in their name, and what people call them.
pub const REGIONS: [(char, &str); 3] = [('E', "American"), ('P', "European"), ('J', "Japanese")];
static REGION: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// The place in `REGIONS` of the game that's being worked with.
pub fn region() -> usize { REGION.load(std::sync::atomic::Ordering::Relaxed) }
pub fn set_region(n: usize) { REGION.store(n, std::sync::atomic::Ordering::Relaxed); }
/// Finds out which version of the game this is, from now on for everything.
pub fn look_region(game: &Path) { let c = std::fs::File::open(game.join("sys/boot.bin")).ok().and_then(|mut f| { let mut b = [0u8; 4]; std::io::Read::read_exact(&mut f, &mut b).ok()?; Some(b[3] as char) }); REGION.store(REGIONS.iter().position(|r| Some(r.0) == c).unwrap_or(0), std::sync::atomic::Ordering::Relaxed); }
/// Where this version of the game has what the American one has at `us`.
pub fn at(us: u32) -> u32 { regions::place(us, region()) }
/// The name of the disc.
pub fn disc() -> String { format!("RMC{}01", REGIONS[region()].0) }
/// The save file, inside Dolphin's folder for the Wii's memory.
pub fn save_end() -> String { format!("title/00010004/524d43{:02x}/data/rksys.dat", REGIONS[region()].0 as u32) }
/// Turns an address in the game's StaticR.rel into a place in the file, and back.
pub fn in_memory(i: usize) -> u32 { i as u32 + at(0x8050_BF60) }
pub fn in_file(a: u32) -> usize { a.wrapping_sub(at(0x8050_BF60)) as usize }
pub fn jump(from: u32, to: u32, link: bool) -> u32 { 0x4800_0000 | (to.wrapping_sub(from) & 0x3FF_FFFC) | link as u32 }

/// The race itself, as (offset into the game's race settings, value).
fn race(o: &Options) -> Vec<(u32, u32)> {
    let mut v = vec![(0xB48, o.slot), (0xB4C, o.cc.min(2)), (0xB50, if o.slot > 31 { 3 } else { 1 }), (0xB54, if o.opening { 5 } else { 0 }), (0xB58, (o.slot > 31 && o.coins) as u32), (0xB5C, o.level), (0xB60, o.items), (0xB64, 0x00FF_FFFF), (0xB6C, if (1..=9).contains(&o.laps) { o.laps << 16 } else { 3 << 16 }), (0xB70, (o.cc == 3) as u32)];
    let others = (0..24u32).filter(|c| *c != o.character);
    for (i, c) in std::iter::once(o.character).chain(others).take(12).enumerate() {
        let i = i as u32;
        let at = 8 + 0xF0 * i;
        let ride = if i == 0 { o.vehicle } else { CHARACTERS[c as usize].1 + if i % 2 == 1 { 18 } else { 0 } };
        // 0 drives with a controller, 1 is a CPU, 5 is nobody
        v.extend([(at + 8, ride), (at + 12, c), (at + 16, if i == 0 { 0 } else if i <= o.cpus { 1 } else { 5 }), (at + 0xCC, if o.slot > 31 { i % 2 } else { 2 })]);
    }
    v
}
/// Gives player 1 the first connected controller, as pressing A on the title screen would.
pub fn join(o: &Options) -> [u32; 15] {
    let all = 0x807E_0000 | at(0x809B_8F4C) & 0xFFFF;
    [
        0x801D_0000, 0x7C00_E379, 0x4082_0030, all, 0x3880_0000, 0x38A0_0000, jump(JOIN + 24, at(0x8051_FA48), true), 0x7C7A_1B79, 0x4182_0018,
        all, 0x8063_0008, 0x3800_0000 | o.auto_drift as u32, 0x9803_0051, jump(JOIN + 52, at(0x805E_B0C4), false), jump(JOIN + 56, at(0x805E_B2D8), false),
    ]
}
/// Our own code, and the table it copies from.
fn code(o: &Options) -> Vec<u8> {
    // copies the table into the race settings, then answers "first screen: race" where the game asks for the title
    let race_at = at(0x809B_8F68);
    let boot = [0x3C60_0000 | (race_at + 0x8000) >> 16, 0x8063_0000 | race_at & 0xFFFF, 0x2C03_0000, 0x4182_0028, 0x3C80_8000, 0x6084_0000 | TABLE & 0xFFFF, 0x80A4_0000, 0x2C05_0000, 0x4182_0014, 0x8004_0004, 0x7C03_292E, 0x3884_0008, 0x4BFF_FFE8, 0x3800_0000 | match (o.slot > 31, o.opening) { (true, false) => BATTLE, (true, true) => 0x1B, (false, true) => 0x1A, _ => 0x20 }, 0x4E80_0020];
    let join = join(o);
    let mut out = vec![];
    for part in [&boot[..], &join[..]] { out.extend(part.iter().flat_map(|w| w.to_be_bytes())); out.resize(out.len().next_multiple_of(0x40), 0); }
    // both the menu's copy and the live one
    for (at, v) in race(o).into_iter().flat_map(|(a, v)| [(0xC10 + a, v), (0x20 + a, v)]) { out.extend(at.to_be_bytes()); out.extend(v.to_be_bytes()); }
    out.extend([0; 8]);
    out
}
/// `first` is what replaces the instruction that picks the first screen.
pub fn patch_rel(rel: &mut [u8], wii_remote: bool, first: u32) -> Result<(), String> {
    // only the American game has a second start screen
    if region() == 0 { let i = in_file(0x8060_40A8); let w = rel.get_mut(i..i + 4).filter(|w| **w == 0x3800_0016u32.to_be_bytes()).ok_or("Racing needs an unchanged copy of the game.")?; w.copy_from_slice(&0x3800_FFFFu32.to_be_bytes()); }
    let mut put = |us: u32, was: u32, now: u32| -> Result<(), String> {
        let i = in_file(at(us)); let w = rel.get_mut(i..i.saturating_add(4)).filter(|w| **w == was.to_be_bytes()).ok_or_else(|| format!("Racing needs an unchanged copy of the game. The code of this one ({}) is different.", disc()))?;
        w.copy_from_slice(&now.to_be_bytes());
        Ok(())
    };
    put(0x8060_408C, 0x3800_003F, first)?;
    put(0x805E_AFF4, 0x4800_02E4, jump(at(0x805E_AFF4), JOIN, false))?;
    // the game keeps to 3 laps outside of tournaments; now it always asks the race settings
    for (at, was) in [(0x8052_DD68, 0x4182_001C), (0x8052_E4B4, 0x4182_0018), (0x8052_EB70, 0x4D82_0020), (0x8052_F808, 0x4182_001C), (0x8053_0074, 0x4182_001C), (0x8053_01AC, 0x4182_001C)] { put(at, was, 0x6000_0000)?; }
    // don't wait for the A button on the kind of controller in use
    if wii_remote { put(0x8051_FB2C, 0x4182_004C, 0x6000_0000) } else { put(0x8051_FC08, 0x4182_0048, 0x6000_0000) }
}
/// What Dolphin is set up for: a Wii Remote only when no GameCube controller is plugged in.
pub fn uses_wii_remote() -> bool {
    let dir = dolphin_user(&crate::settings::Settings::load().dolphin).join("Config");
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let value = |s: &str, k: &str| s.lines().find_map(|l| l.split_once('=').filter(|x| x.0.trim() == k).map(|x| x.1.trim().to_owned()));
    value(&read("Dolphin.ini"), "SIDevice0").is_some_and(|v| v == "0") && value(&read("WiimoteNew.ini"), "Source").is_some_and(|v| v != "0")
}
/// Where a Dolphin keeps its settings and saves: asked for in the order Dolphin itself does.
pub fn dolphin_user(exe: &Path) -> PathBuf {
    use windows::{Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW}, core::{HSTRING, w}};
    let own = exe.with_file_name("User"); if exe.with_file_name("portable.txt").is_file() { return own; }
    let told = |k: &str| { let mut b = [0u16; 1024]; let mut n = 2048u32; unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Dolphin Emulator"), &HSTRING::from(k), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) }.is_ok().then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])).filter(|s| !s.is_empty()) };
    if told("LocalUserConfig").as_deref() == Some("1") { return own; } if let Some(p) = told("UserConfigPath") { return p.into(); }
    let app = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Dolphin Emulator"); let old = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Documents/Dolphin Emulator");
    if !app.is_dir() && old.is_dir() { old } else { app }
}
/// The game's save. Without one the first start ends in the menu instead of the race.
pub fn save_file(exe: &Path) -> PathBuf {
    let user = std::env::var_os("MKW_STUDIO_DOLPHIN_USER").map(PathBuf::from).unwrap_or_else(|| dolphin_user(exe)); let ini = std::fs::read_to_string(user.join("Config/Dolphin.ini")).unwrap_or_default();
    let nand = ini.lines().filter_map(|l| l.split_once('=')).find(|x| x.0.trim() == "NANDRootPath").map(|x| PathBuf::from(x.1.trim())).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| user.join("Wii")); nand.join(save_end())
}
/// The newest Dolphin on this PC, by the date of the program itself.
pub fn find_dolphin() -> Option<PathBuf> {
    fn look(d: &Path, deep: usize, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { if deep > 0 && p.file_name().is_some_and(|n| !n.to_string_lossy().starts_with(['.', '$'])) && e.file_type().is_ok_and(|t| t.is_dir()) { look(&p, deep - 1, out); } } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Dolphin.exe")) { out.push(p); }
        }
    }
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut out = vec![];
    if let Some(h) = var("USERPROFILE") { for d in ["Downloads", "Desktop", "Documents"] { look(&h.join(d), 3, &mut out); } }
    for k in ["ProgramFiles", "ProgramFiles(x86)"] { if let Some(d) = var(k) { look(&d, 1, &mut out); } }
    if let Some(d) = var("LOCALAPPDATA") { look(&d.join("Programs"), 2, &mut out); }
    out.into_iter().max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}
/// Writes everything Dolphin needs and returns the file to start it with.
pub fn prepare(game: &Path, dir: &Path, track: &[u8], o: &Options) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let o = &Options { opening: o.opening && Archive::parse(track).ok().and_then(|a| Kmp::parse(a.get("course.kmp")?).ok()).is_some_and(|k| crate::intro::seen(&k, 0.).is_some()), ..o.clone() }; let laps = Archive::parse(track).ok().and_then(|a| Kmp::parse(a.get("course.kmp")?).ok()?.rows(b"STGI").first().map(|r| r[0])).unwrap_or(3); let o = &Options { laps: laps as u32, ..o.clone() };
    let kmp = Archive::parse(track).ok().and_then(|a| Kmp::parse(a.get("course.kmp")?).ok()); let o = &match (kmp.is_some_and(|k| arena(&k)), o.slot > 31) { (true, false) => Options { slot: 33, ..o.clone() }, (false, true) => Options { slot: 8, ..o.clone() }, _ => o.clone() };
    let mut rel = std::fs::read(game.join("files/rel/StaticR.rel")).map_err(|e| format!("Couldn't read the game's code: {e}"))?;
    patch_rel(&mut rel, o.pad.wii_remote(), jump(at(0x8060_408C), CODE, true))?;
    vfs::write_safely(&dir.join("StaticR.rel"), &rel)?;
    vfs::write_safely(&dir.join("track.szs"), track)?;
    let hex: String = code(o).iter().map(|b| format!("{b:02X}")).collect();
    let course = places().nth(o.slot as usize).map_or("beginner_course", |p| p.1.1);
    let xml = format!(r#"<wiidisc version="1"><id game="RMC"/><options><section name="MKW Studio"><option name="Play" default="1"><choice name="On"><patch id="play"/></choice></option></section></options>
<patch id="play"><file disc="/Race/Course/{course}.szs" external="track.szs"/><file disc="/rel/StaticR.rel" external="StaticR.rel"/><memory offset="0x{CODE:X}" value="{hex}"/><memory offset="0x80007B20" value="4800001C" original="4181001C"/></patch></wiidisc>"#);
    vfs::write_safely(&dir.join("play.xml"), xml.as_bytes())?;
    let slash = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let j = serde_json::json!({"type": "dolphin-game-mod-descriptor", "version": 1, "display-name": "Mario Kart Wii Studio", "base-file": slash(&game.join("sys/main.dol")),
        "riivolution": {"patches": [{"xml": slash(&dir.join("play.xml")), "root": slash(dir), "options": [{"section-name": "MKW Studio", "option-name": "Play", "choice": 1}]}]}});
    let to = dir.join("play.json");
    vfs::write_safely(&to, j.to_string().as_bytes())?;
    Ok(to)
}
#[derive(Default)]
pub struct Game(Option<Child>, /** What to start again once the game has made its save. */ Option<(PathBuf, PathBuf)>);
impl Game {
    pub fn running(&mut self) -> bool {
        if self.0.as_mut().is_some_and(|c| !matches!(c.try_wait(), Ok(None))) { self.0 = None; }
        self.0.is_some()
    }
    /// The game is making its first save.
    pub fn first(&self) -> Option<&PathBuf> { self.1.as_ref().map(|x| &x.0) }
    pub fn id(&self) -> u32 { self.0.as_ref().map_or(0, Child::id) }
    /// For the self-test: writes down the process and lets it go on.
    pub fn keep(&mut self, to: &Path) { if let Some(c) = self.0.take() { _ = std::fs::write(to.join("pid.txt"), c.id().to_string()); } }
    /// Only ever the Dolphin this studio started.
    pub fn stop(&mut self) { if let Some(mut c) = self.0.take() { _ = c.kill(); _ = c.wait(); } }
}
pub fn choose(ui: &mut Ui, label: &str, tip: &str, v: &mut u32, names: &mut dyn Iterator<Item = (u32, &str)>) {
    row(ui, label, |ui| {
        let all: Vec<_> = names.collect();
        let now = all.iter().find(|x| x.0 == *v).map_or("", |x| x.1);
        egui::ComboBox::from_id_salt(label).width(180.).height(360.).selected_text(now).show_ui(ui, |ui| for (k, n) in &all { ui.selectable_value(v, *k, *n); }).response.on_hover_text(tip);
    });
}
impl App {
    pub fn dolphin_ready(&mut self, ctx: &egui::Context) -> bool {
        if self.set.dolphin.is_file() { return true; }
        if let Some(d) = find_dolphin() { self.set.dolphin = d; _ = self.set.save(); return true; }
        self.settings_open = true;
        self.say(ctx, "Couldn't find Dolphin. Choose it under Settings");
        false
    }
    pub fn start_dolphin(&mut self, ctx: &egui::Context, file: &Path) {
        if !self.dolphin_ready(ctx) { return; }
        self.game.stop();
        let mut cmd = Command::new(&self.set.dolphin);
        if let Some(u) = std::env::var_os("MKW_STUDIO_DOLPHIN_USER") { cmd.arg("-u").arg(u); }
        match cmd.arg("-b").arg("-e").arg(file).spawn() { Ok(c) => { self.game.0 = Some(c); let save = save_file(&self.set.dolphin); self.game.1 = None; if !save.is_file() { self.game.1 = Some((save, file.into())); self.say(ctx, "The first time, the game makes a save file: press A when it asks. Then it starts again by itself, in the right place"); } } Err(e) => self.say(ctx, format!("Couldn't start Dolphin: {e}")) }
    }
    /// The very first start makes the save file and ends in a menu: once that's written, the race can begin.
    pub fn first_save(&mut self, ctx: &egui::Context) {
        if self.game.1.is_none() || !self.game.running() { self.game.1 = None; return; } let (save, file) = self.game.1.clone().unwrap();
        if std::fs::metadata(&save).is_ok_and(|m| m.len() >= 0x2B_C000 && m.modified().is_ok_and(|w| w.elapsed().is_ok_and(|e| e.as_secs() >= 3))) { self.game.1 = None; self.start_dolphin(ctx, &file); }
    }
    pub fn play(&mut self, ctx: &egui::Context, here: bool) {
        if self.page == crate::Page::Live { return self.live_start(ctx); }
        if self.page == crate::Page::Cups { return self.build_dist(ctx, true); }
        if self.course.is_none() || !self.dolphin_ready(ctx) { return; }
        let c = self.course.as_ref().unwrap();
        let bytes = if here {
            let e = if self.panes[self.active].proj == crate::view::Proj::Persp { self.active } else { 0 };
            let v = &self.panes[e];
            let Some(at) = self.below(v.pos + v.forward() * 700.) else { return self.say(ctx, "There's no ground under the camera to start on") };
            let mut d = c.doc.clone();
            if let Some(r) = d.kmp.rows_mut(b"KTPT").first_mut() { set_vec(r, 0, (at + glam::Vec3::Y * 100.).into()); set_vec(r, 12, [0.; 3]); set_f32(r, 16, v.yaw.to_degrees()); }
            c.bytes_of(&d)
        } else { c.bytes() };
        // always work on absolute paths: Dolphin runs from its own folder
        let dir = std::path::absolute(self.set.library.join("play")).unwrap_or_default();
        let mut o = self.set.play.clone(); if o.slot == 8 { o.slot = crate::modcups::slot_of(&c.path, &c.doc.kmp) as u32; }
        match prepare(&self.set.game, &dir, &bytes, &o) { Ok(j) => { self.say(ctx, "Starting the race in Dolphin"); self.start_dolphin(ctx, &j); } Err(e) => self.say(ctx, e) }
    }
    /// Engine, opponents, items and the like. True when the guide was opened.
    pub fn race_rules(&mut self, ui: &mut Ui) -> bool {
        let mut learn = false;
        let o = &mut self.set.play;
        let old = o.clone();
        choose(ui, "Engine", "How fast everyone is", &mut o.cc, &mut [(0, "50cc"), (1, "100cc"), (2, "150cc"), (3, "Mirror")].into_iter());
        let mut n = o.cpus as f32;
        slide(ui, "Opponents", &mut n, 0.0..=11.0, "#");
        o.cpus = n.round() as u32;
        choose(ui, "They drive", "How good the computer drivers are", &mut o.level, &mut [(0, "Easy"), (1, "Normal"), (2, "Hard")].into_iter());
        choose(ui, "Items", "What item boxes give", &mut o.items, &mut [(0, "Balanced"), (1, "Frantic"), (2, "Strategic"), (3, "None")].into_iter());
        choose(ui, "Stands in for", "The course this track replaces. It decides the music and a few special effects", &mut o.slot, &mut places().map(|(i, p)| (i, if i == 8 { "Automatic" } else { p.0 })));
        if more(ui, "What does this mean?") { learn = true; }
        switch(ui, "Automatic drift", &mut o.auto_drift);
        switch(ui, "Flight over the track first", &mut o.opening);
        if o.slot > 31 || self.course.as_ref().is_some_and(|c| arena(&c.doc.kmp)) { switch(ui, "Battle for coins", &mut o.coins); }
        if self.page != crate::Page::Live {
        let mut k = o.pad as u32;
        choose(ui, "Controller", "Automatic follows Dolphin's own settings", &mut k, &mut [(0, "Automatic"), (1, "GameCube"), (2, "Wii Remote")].into_iter());
        o.pad = [Pad::Auto, Pad::GameCube, Pad::WiiRemote][k as usize];
        }
        if *o != old { _ = self.set.save(); }
        if learn { self.guide("What \"Stands in for\" means"); } learn
    }
    pub fn play_button(&mut self, ui: &mut Ui) {
        let q = p();
        let ctx = ui.ctx().clone();
        let on = self.game.running();
        let b = ui.button(ic::CARET_DOWN).on_hover_text("Who you race as, engine size, opponents");
        self.play_at = Some(b.rect.center());
        let f = popup_frame(ui);
        egui::Popup::menu(&b).frame(f).width(330.).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            title(ui, "Race settings");
            self.cast_picker(ui, 330.); ui.add_space(6.);
            if self.race_rules(ui) { ui.close(); }
            ui.add_space(6.);
            if self.page == crate::Page::Track && wide(ui, &format!("{}  Start where the camera is   F6", ic::MAP_PIN)).clicked() { self.play(&ctx, true); ui.close(); }
        });
        let own = self.page == crate::Page::Cups; if ui.button(format!("{}  Live", ic::MONITOR_PLAY)).on_hover_text(if own { "Runs this distribution inside the studio's window" } else { "Races on this track inside the studio's window, unsaved changes included (F7). Shift F7 starts where the camera is" }).clicked() { if own { self.page = crate::Page::Live; self.live.race = None; self.live_start(&ctx); } else { self.race_live(&ctx, crate::race::From::Open, None); } }
        let text = RichText::new(if on { format!("{}  Stop", ic::STOP) } else { format!("{}  Play", ic::PLAY) }).font(bold(15.)).color(if is_light() { egui::Color32::WHITE } else { egui::Color32::from_rgb(6, 32, 16) });
        if ui.add_sized(size(90., 34.), egui::Button::new(text).fill(if on { q.bad } else { q.go }).corner_radius(9)).on_hover_text(if self.page == crate::Page::Cups { "Builds this distribution and opens it in Dolphin (F5)" } else { "Races on this track in Dolphin, unsaved changes included (F5)" }).clicked() { if on { self.game.stop(); } else { self.play(&ctx, false); } }
    }
    pub fn play_keys(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(Key::F5)) { self.play(ctx, false); }
        if ctx.input(|i| i.key_pressed(Key::F6)) { self.play(ctx, true); }
        self.race_keys(ctx);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn code_fits_and_pairs_match() {
        for c in 0..24 {
            let o = Options { character: c, vehicle: CHARACTERS[c as usize].1, ..Default::default() };
            assert!(CODE as usize + code(&o).len() < 0x8000_3000, "{:x}", code(&o).len());
            let r = race(&o);
            let get = |k: u32| r.iter().find(|x| x.0 == k).unwrap().1;
            for i in 0..12 { assert_eq!(get(8 + 0xF0 * i + 8) % 3, CHARACTERS[get(8 + 0xF0 * i + 12) as usize].1); }
        }
    }
}
