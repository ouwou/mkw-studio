//! Distributions: cups of any size, built into a folder that Dolphin or Riivolution can start.
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use ab_glyph::{Font, FontRef, FontVec, ScaleFont};
use mkw_formats::archive::Archive;
use mkw_formats::kmp::Kmp;
use mkw_models::{render::Renderer, tex};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::course::Course;
use crate::play::{self, CODE, JOIN, jump};
use crate::vfs::write_safely;

#[path = "../../../engine/words.rs"]
#[allow(dead_code)]
mod words;
/// The in-game browser, built from studio/engine.
const ENGINES: [&[u8]; 3] = [include_bytes!("../engine-E.bin"), include_bytes!("../engine-P.bin"), include_bytes!("../engine-J.bin")];
pub const ENGINE_AT: u32 = 0x935D_8000;
const MEMORY_END: u32 = 0x935E_0000;
const PIC: (u32, u32) = (320, 176);
const PICS: u32 = 8 * PIC.0 * PIC.1 / 2;
/// Loads the engine; its disc paths and scratch space follow the controller code.
const LOAD: u32 = CODE + 0x100;
const PATH: u32 = CODE + 0x1C0;
const INFO: u32 = CODE + 0x200;
const TOP: u32 = CODE + 0x260;

/// The studio picks the course slot from the track's objects.
pub const AUTO: u8 = 255;
/// Objects that only behave on one course, found by comparing the slots of 3,661 finished tracks.
pub fn slot_for(k: &Kmp) -> u8 {
    if crate::play::arena(k) { return 33; } let has = |l: &[u16]| k.rows(b"GOBJ").iter().any(|r| l.contains(&(mkw_formats::kmp::get_u16(r, 0) & 0xFFF)) && !mkw_formats::cond::is_question(r));
    [(&[23][..], 27), (&[316, 367, 368, 396, 399], 25), (&[206, 234], 31), (&[607], 6), (&[114, 324, 420], 21)].iter().find(|x| has(x.0)).map_or(if has(&[208]) && has(&[209]) { 10 } else { 8 }, |x| x.1)
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Entry {
    pub file: PathBuf, pub name: String, pub by: String, pub tags: Vec<String>,
    /// The course whose special rules and music it uses.
    pub slot: u8,
    /// 0 keeps what the track says.
    pub laps: u8,
    pub music: Option<PathBuf>,
    /// An arena for collecting coins instead of popping balloons.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub coins: bool,
}
impl Default for Entry { fn default() -> Self { Self { file: PathBuf::new(), name: String::new(), by: String::new(), tags: vec![], slot: AUTO, laps: 0, music: None, coins: false } } }
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Cup { pub name: String, pub tracks: Vec<Entry> }
#[derive(Clone, Copy, Default, Serialize, Deserialize, Debug, PartialEq)]
pub enum Start { #[default] Browser, Title, Track(u32) }
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Dist {
    pub name: String, pub about: String, pub cups: Vec<Cup>, pub start: Start,
    /// Folders whose files replace the game's.
    pub mods: Vec<Mod>,
    /// Mods in Rust from the library that run in it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub code_mods: Vec<String>,
    /// Where this distribution keeps its own changed copies of the game's files.
    pub own: PathBuf,
    /// The game's songs that play another file instead.
    pub songs: BTreeMap<String, PathBuf>,
    /// The game's effects and voices that play another file instead, by "file/recording".
    pub effects: BTreeMap<String, PathBuf>,
    /// How the game plays its sounds: new numbers by the sound's own name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sound_values: crate::effects::Values,
    /// Changed texts by "file/number".
    pub words: BTreeMap<String, String>,
    /// Changed numbers of vehicles, characters and item odds, as `rules.rs` names them.
    pub rules: BTreeMap<String, f32>,
    /// Items the game never had.
    pub items: Vec<crate::items::Item>,
    /// Changed words of the game's code, by address. The colours of players in menus are among them.
    pub code: BTreeMap<String, u32>,
    /// Own songs normally play faster on the last lap.
    pub steady: bool,
    /// Go straight to the race, without the flight over the track.
    pub no_opening: bool,
}
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Mod { pub name: String, pub folder: PathBuf, pub off: bool }
/// Every file of the game's disc, by lower-case path.
pub fn disc_files(game: &Path) -> BTreeMap<String, String> {
    fn walk(root: &Path, d: &Path, out: &mut BTreeMap<String, String>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { walk(root, &p, out); } else if let Ok(r) = p.strip_prefix(root) { let r = r.to_string_lossy().replace('\\', "/"); out.insert(r.to_lowercase(), r); }
        }
    }
    let mut out = BTreeMap::new();
    let root = game.join("files");
    walk(&root, &root, &mut out);
    out
}
/// Which of the game's files a mod's folder replaces: by the same path when it has one, else by the same name.
pub fn mod_files(folder: &Path, disc: &BTreeMap<String, String>) -> Vec<(String, PathBuf)> {
    let mut mine = BTreeMap::new();
    fn walk(d: &Path, deep: usize, out: &mut Vec<PathBuf>) { if deep > 8 || out.len() > 20000 { return; } for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, deep + 1, out); } else { out.push(p); } } }
    let mut all = vec![];
    walk(folder, 0, &mut all);
    for p in all {
        let Ok(r) = p.strip_prefix(folder) else { continue };
        let r = r.to_string_lossy().replace('\\', "/").to_lowercase();
        let parts: Vec<&str> = r.split('/').collect();
        let same: Vec<&String> = match (0..parts.len() - 1).find_map(|i| disc.get(&parts[i..].join("/"))) { Some(x) => vec![x], None => { let end = format!("/{}", parts[parts.len() - 1]); disc.iter().filter(|(k, _)| k.ends_with(&end) || k[..] == end[1..]).map(|(_, v)| v).collect() } };
        // the studio builds the game's code itself
        for d in same { if !d.starts_with("rel/") { mine.insert(d.clone(), p.clone()); } }
    }
    mine.into_iter().collect()
}
pub fn word_key(file: &str, id: u32) -> String { format!("{file}/{id:X}") }
/// The languages the game comes in, by the letter at the end of their files.
pub const TONGUES: [(char, &str); 11] = [('U', "English"), ('M', "Spanish"), ('Q', "French"), ('E', "English"), ('G', "German"), ('F', "French"), ('I', "Italian"), ('S', "Spanish"), ('N', "Dutch"), ('J', "Japanese"), ('K', "Korean")];
/// The language of a menu's file of words, out of its name.
pub fn tongue_of(at: &str) -> Option<char> { let l = at.to_lowercase(); let n = l.strip_prefix("scene/ui/")?.strip_suffix(".szs")?; let c = n.rsplit_once('_')?.1; let u = c.chars().next()?.to_ascii_uppercase(); (c.len() == 1 && TONGUES.iter().any(|t| t.0 == u)).then_some(u) }
/// The languages of this copy of the game, its main one first.
pub fn tongues(files: &Path) -> Vec<char> { TONGUES.iter().map(|t| t.0).filter(|c| files.join(format!("Scene/UI/Title_{c}.szs")).is_file()).collect() }
/// The letter of the main one: U on American discs, E, J or K on others.
pub fn tongue(files: &Path) -> char { static KNOWN: std::sync::Mutex<Option<(PathBuf, char)>> = std::sync::Mutex::new(None); let mut k = KNOWN.lock().unwrap(); if let Some(k) = &*k && k.0 == files { return k.1; } let c = tongues(files).first().copied(); if let Some(c) = c { *k = Some((files.into(), c)); } c.unwrap_or('U') }
/// A changed text's file, number and the only language it's for.
pub fn word_of(key: &str) -> Option<(&str, u32, Option<char>)> { let (f, n) = key.split_once('/')?; let (n, t) = n.split_once('@').map_or((n, None), |(n, t)| (n, t.chars().next())); Some((f, u32::from_str_radix(n, 16).ok()?, t)) }
/// What a text says in one language: its own words, or those for all.
pub fn word_in<'a>(l: &'a BTreeMap<String, String>, key: &str, tongue: char) -> Option<&'a String> { l.get(&format!("{key}@{tongue}")).or_else(|| l.get(key)) }
/// Mods, changed songs and changed texts as files in `x`; answers with the patch's lines, and the size the largest kart file has in memory.
/// What each file was made of is kept in `x.json`, so only what changed is written again.
fn changes(d: &Dist, game: &Path, out: &Path) -> Result<(String, u32), String> {
    let x = out.join("x"); let disc = disc_files(game);
    let mut from = BTreeMap::<String, PathBuf>::new();
    for m in d.mods.iter().filter(|m| !m.off) {
        if !m.folder.is_dir() { return Err(format!("The folder of the mod \"{}\" is gone: {}", m.name, m.folder.display())); }
        from.extend(mod_files(&m.folder, &disc));
    }
    if d.own.is_dir() { from.extend(mod_files(&d.own, &disc)); }
    let base = |at: &str| from.get(at).cloned().unwrap_or_else(|| game.join("files").join(at));
    let read = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display())); let recipe = |v: &dyn std::fmt::Debug| format!("{v:?}");
    // what each file is made of
    let mut want: BTreeMap<String, String> = from.iter().map(|(at, p)| (at.clone(), stamp(p))).collect(); let mut tunes = BTreeMap::new();
    for (name, p) in &d.songs { if let Some(at) = disc.get(&format!("sound/strm/{}", name.to_lowercase())) { want.insert(at.clone(), format!("song|{}", stamp(p))); tunes.insert(at.clone(), p); } }
    let common = disc.get("race/common.szs").filter(|_| !d.rules.is_empty() || !d.items.is_empty()); if let Some(at) = common { want.insert(at.clone(), format!("rules|{}|{}|{}", stamp(&base(at)), recipe(&d.rules), recipe(&d.items))); }
    let shelf = disc.get("scene/ui/race.szs").filter(|_| d.items.iter().any(|i| i.picture.is_some())); if let Some(at) = shelf { want.insert(at.clone(), format!("items|{}|{}", stamp(&base(at)), d.items.iter().map(|i| i.picture.as_ref().map(|p| stamp(p)).unwrap_or_default()).collect::<Vec<_>>().join("|"))); }
    let voices = disc.get("sound/revo_kart.brsar").filter(|_| !d.effects.is_empty() || !d.sound_values.is_empty()); if let Some(at) = voices { want.insert(at.clone(), format!("sounds|{}|{:?}|{}", stamp(&base(at)), d.sound_values, d.effects.iter().map(|(k, p)| format!("{k}={}", stamp(p))).collect::<Vec<_>>().join("|"))); }
    let ui: Vec<&String> = if d.words.is_empty() { vec![] } else { let every = d.words.keys().any(|k| !k.contains('@')); disc.iter().filter_map(|(k, v)| Some((v, tongue_of(k)?))).filter(|x| every || d.words.keys().any(|k| k.ends_with(&format!("@{}", x.1)))).map(|x| x.0).collect() }; let words_for = |c: char| { let mut l: Vec<(&str, u32, bool, &str)> = d.words.iter().filter_map(|(k, t)| { let (f, id, only) = word_of(k)?; only.is_none_or(|o| o == c).then_some((f, id, only.is_some(), t.as_str())) }).collect(); l.sort(); l }; for at in &ui { want.insert((*at).clone(), format!("words|{}|{}", stamp(&base(at)), recipe(&words_for(tongue_of(at).unwrap())))); }
    // files of a word change that turn out to have none of the words
    let list = out.join("x.json"); let have: BTreeMap<String, String> = std::fs::read(&list).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); const NONE: &str = "none|";
    let good = |at: &str, w: &str| have.get(at).is_some_and(|h| h == w && x.join(at).is_file() || h.strip_prefix(NONE) == Some(w) && !x.join(at).is_file());
    let e = |e: std::io::Error| format!("Couldn't write a changed file: {e}"); let put = |at: &str, b: &[u8]| -> Result<(), String> { let to = x.join(at); std::fs::create_dir_all(to.parent().unwrap()).map_err(e)?; write_safely(&to, b) };
    if have.is_empty() && x.exists() { std::fs::remove_dir_all(&x).map_err(|e| format!("Couldn't clear the old changes: {e}"))?; }
    for at in have.keys().filter(|a| !want.contains_key(*a)) { let p = x.join(at); if p.is_file() { std::fs::remove_file(p).map_err(e)?; } }
    // from here on the list isn't true until everything is written
    if list.is_file() { std::fs::write(&list, serde_json::to_vec(&have.iter().filter(|(a, w)| want.get(*a).is_some_and(|n| n == w.trim_start_matches(NONE))).collect::<BTreeMap<_, _>>()).unwrap()).map_err(e)?; }
    let made: Vec<Result<(String, String), String>> = want.par_iter().map(|(at, w)| {
        if good(at, w) { return Ok((at.clone(), have[at].clone())); }
        if let Some(p) = tunes.get(at) { put(at, &song(p)?)?; }
        else if Some(at) == common { let mut a = Archive::parse(&read(&base(at))?)?; crate::rules::apply(&mut a, &d.rules)?; if !d.items.is_empty() { crate::items::put_tables(&mut a, &d.items); } put(at, &mkw_formats::archive::yaz0_pack(&a.write(), 16))?; }
        else if Some(at) == shelf { let mut a = Archive::parse(&read(&base(at))?)?; crate::items::put_pictures(&mut a, &d.items)?; put(at, &mkw_formats::archive::yaz0_pack(&a.write(), 16))?; }
        else if Some(at) == voices { put(at, &crate::effects::apply(read(&base(at))?, &d.effects, &d.sound_values)?)?; }
        else if ui.contains(&at) {
            let mut a = Archive::parse(&read(&base(at))?)?; let mut hit = false;
            // a language's own words come after those for all
            let mut by = BTreeMap::<&str, Vec<(u32, &str)>>::new(); for (f, id, _, t) in words_for(tongue_of(at).unwrap()) { by.entry(f).or_default().push((id, t)); }
            for (f, l) in &by { let path = format!("message/{f}.bmg"); let Some(b) = a.get(&path) else { continue }; let mut m = mkw_formats::bmg::Bmg::parse(b)?; let mut now = false;
                for (id, t) in l { if m.get(*id).is_some_and(|x| x != *t) { m.set(*id, t); now = true; } } if now { a.set(&path, m.write()); hit = true; } }
            if hit { put(at, &mkw_formats::archive::yaz0_pack(&a.write(), 16))?; } else if let Some(p) = from.get(at) { put(at, &read(p)?)?; } else { let p = x.join(at); if p.is_file() { std::fs::remove_file(p).map_err(e)?; } return Ok((at.clone(), format!("{NONE}{w}"))); }
        } else { let to = x.join(at); std::fs::create_dir_all(to.parent().unwrap()).map_err(e)?; std::fs::copy(&from[at], to).map_err(e)?; }
        Ok((at.clone(), w.clone()))
    }).collect();
    let made = made.into_iter().collect::<Result<BTreeMap<_, _>, _>>()?; write_safely(&list, &serde_json::to_vec(&made).map_err(|e| e.to_string())?)?;
    let there: Vec<&String> = made.iter().filter(|m| !m.1.starts_with(NONE)).map(|m| m.0).collect(); let large = there.iter().filter(|a| a.to_lowercase().starts_with("race/kart/")).map(|a| unpacked(&x.join(a))).max().unwrap_or(0);
    let safe = |s: &str| s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    Ok((there.iter().map(|at| format!("<file disc=\"/{0}\" external=\"x/{0}\"/>\n", safe(at))).collect(), large))
}
/// How much memory a packed file needs, out of its first bytes.
pub fn unpacked(p: &Path) -> u32 { use std::io::Read; let mut b = [0u8; 8]; std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut b)).map_or(0, |()| if b.starts_with(b"Yaz0") { u32::from_be_bytes(b[4..].try_into().unwrap()) } else { p.metadata().map_or(0, |m| m.len() as u32) }) }

// ---- the game's code
/// Where the game keeps the colours it marks things with in menus: for everyone, players 1 to 4, and grey. Three for each: main, second, glow.
pub const COLOURS: u32 = 0x8088_FD18;
pub const COLOUR_OF: [&str; 6] = ["Shared by all players", "Player 1", "Player 2", "Player 3", "Player 4", "Can't be chosen"];
/// The game takes the small place for a kart's file only when it surely fits. Bigger files need this number raised.
const ROOM: u32 = 0x8054_DEF8;
fn room_for(large: u32) -> Option<u32> { (large > 0x4_B000).then(|| 0x3FA0_0000 | (large + 0x5000).div_ceil(0x1_0000).min(0x7FFF)) }
pub fn code_key(at: u32) -> String { format!("{at:08X}") }
/// The name of a place in this version's code. The colours are called as on the American disc, so they fit every version; the rest only fits its own.
fn code_name(at: u32) -> String { let own = play::at(COLOURS); if (own..own + 0x90).contains(&at) { code_key(at - own + COLOURS) } else if play::region() == 0 { code_key(at) } else { format!("{at:08X}@{}", play::REGIONS[play::region()].0) } }
/// Where that is in this version of the game; nothing if it's for another one.
pub fn code_at(k: &str) -> Result<Option<u32>, String> { let (n, r) = k.split_once('@').map_or((k, 'E'), |(n, r)| (n, r.chars().next().unwrap_or('E'))); let at = u32::from_str_radix(n, 16).ok().filter(|a| a % 4 == 0 && *a >= 0x8050_0000).ok_or_else(|| format!("{k} isn't a place in the game's code"))?; if r == 'E' && (COLOURS..COLOURS + 0x90).contains(&at) { return Ok(Some(at - COLOURS + play::at(COLOURS))); } Ok((r == play::REGIONS[play::region()].0).then_some(at)) }
/// The words of one colour, as the game stores them.
fn colour_words(c: [u8; 4]) -> [u32; 2] { [(c[0] as u32) << 16 | c[1] as u32, (c[2] as u32) << 16 | c[3] as u32] }
/// The game's own colours of players in menus.
pub fn colours_of(game: &Path) -> Option<[[[u8; 4]; 3]; 6]> { let b = std::fs::read(game.join("files/rel/StaticR.rel")).ok()?; let at = play::in_file(play::at(COLOURS)); let b = b.get(at..at + 0x90)?; Some(std::array::from_fn(|s| std::array::from_fn(|c| std::array::from_fn(|k| b[s * 24 + c * 8 + k * 2 + 1])))) }
impl Dist {
    /// The colours of players in menus as this distribution has them.
    pub fn colours(&self, own: &[[[u8; 4]; 3]; 6]) -> [[[u8; 4]; 3]; 6] { std::array::from_fn(|s| std::array::from_fn(|c| { let w: [u32; 2] = std::array::from_fn(|i| self.code.get(&code_key(COLOURS + (s * 24 + c * 8 + i * 4) as u32)).copied().unwrap_or(colour_words(own[s][c])[i])); [(w[0] >> 16) as u8, w[0] as u8, (w[1] >> 16) as u8, w[1] as u8] })) }
    pub fn set_colour(&mut self, own: &[[[u8; 4]; 3]; 6], set: usize, which: usize, c: [u8; 4]) { let was = colour_words(own[set][which]); for (i, w) in colour_words(c).into_iter().enumerate() { let k = code_key(COLOURS + (set * 24 + which * 8 + i * 4) as u32); if w == was[i] { self.code.remove(&k); } else { self.code.insert(k, w); } } }
}
/// Which words of the game's code are different in a finished mod, leaving out those the studio changes in every build.
pub fn code_back(game: &Path, theirs: &[u8], large: u32) -> Result<BTreeMap<String, u32>, String> {
    let own = std::fs::read(game.join("files/rel/StaticR.rel")).map_err(|e| e.to_string())?; if own.len() != theirs.len() { return Err("Its game code was put together in another way, so changes to the code weren't taken over.".into()); }
    let mut ours = vec![]; for r in [false, true] { let mut b = own.clone(); play::patch_rel(&mut b, r, 0)?; ours.push(b); } let w = |b: &[u8], i: usize| u32::from_be_bytes(b[i..i + 4].try_into().unwrap());
    let l: BTreeMap<String, u32> = (0..own.len() / 4 * 4).step_by(4).filter(|i| w(&own, *i) != w(theirs, *i) && ours.iter().all(|o| w(o, *i) == w(&own, *i))).map(|i| (code_name(play::in_memory(i)), w(theirs, i))).filter(|(k, v)| *k != code_name(play::at(ROOM)) || room_for(large).is_none_or(|r| r > *v)).collect();
    if l.len() > 4000 { return Err("It has a game code of its own, so changes to the code weren't taken over.".into()); } Ok(l)
}
/// A song file as the game needs it; other kinds of sound are converted.
pub fn song(p: &Path) -> Result<Vec<u8>, String> {
    let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    if b.starts_with(b"RSTM") { mkw_formats::brstm::Song::parse(&b)?; return Ok(b); }
    mkw_audio::Sound::open(p)?.pack()
}
#[derive(Default)]
pub struct Progress { pub done: AtomicUsize, pub all: AtomicUsize, pub what: std::sync::Mutex<String> }

impl Dist {
    pub fn load(p: &Path) -> Result<Self, String> { serde_json::from_slice(&std::fs::read(p).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", p.display())) }
    pub fn save(&self, p: &Path) -> Result<(), String> { write_safely(p, &serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?) }
    pub fn count(&self) -> usize { self.cups.iter().map(|c| c.tracks.len()).sum() }
}
/// A name that is safe as a folder.
pub fn folder(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || " -_.()".contains(c) { c } else { '_' }).collect();
    let s = s.trim().trim_end_matches('.').to_owned();
    if s.is_empty() { "Distribution".into() } else { s }
}
/// Letters as pictures: every character the names use, from the studio's font or else one of Windows'.
struct Letters { of: HashMap<char, u16>, rows: Vec<[u16; 8]>, pic: tex::Image }
const EM: f32 = 60.;
fn letters(all: impl Iterator<Item = char>) -> Letters {
    let own = FontRef::try_from_slice(include_bytes!("../assets/Bold.ttf")).unwrap();
    let more: Vec<FontVec> = ["segoeuib.ttf", "YuGothB.ttc", "malgunbd.ttf", "msyhbd.ttc", "seguisym.ttf"].iter().filter_map(|f| FontVec::try_from_vec(std::fs::read(Path::new("C:/Windows/Fonts").join(f)).ok()?).ok()).collect();
    let mut chars: Vec<char> = all.collect();
    chars.push('?');
    chars.sort();
    chars.dedup();
    let w = 1024usize;
    let mut a = vec![0u8; w * 1024];
    for y in 0..16 { a[y * w..y * w + 16].fill(255); }
    let (mut x, mut y, mut high) = (18usize, 1usize, 17usize);
    let (mut of, mut rows) = (HashMap::new(), vec![]);
    let base = own.as_scaled(EM).ascent();
    for c in chars {
        let k = more.iter().position(|f| f.glyph_id(c).0 != 0);
        let (step, o) = if own.glyph_id(c).0 != 0 { let f = own.as_scaled(EM); (f.h_advance(f.glyph_id(c)), own.outline_glyph(own.glyph_id(c).with_scale(EM))) }
            else if let Some(k) = k { let f = more[k].as_scaled(EM * 0.86); (f.h_advance(f.glyph_id(c)), more[k].outline_glyph(more[k].glyph_id(c).with_scale(EM * 0.86))) } else { continue };
        let unit = 64. / EM;
        let mut row = [0u16, 0, 0, 0, 0, 0, (step * unit).round() as u16, (unit * 256.) as u16];
        if let Some(o) = o {
            let b = o.px_bounds();
            let (gw, gh) = (b.width().ceil() as usize + 1, b.height().ceil() as usize + 1);
            if x + gw + 2 > w { x = 1; y += high + 2; high = 0; }
            if (y + gh + 2) * w > a.len() { a.resize(a.len() + w * 512, 0); }
            if y + gh < 1022 {
                o.draw(|i, j, v| { let p = &mut a[(y + j as usize) * w + x + i as usize]; *p = (*p).max((v * 255.) as u8); });
                row[..6].copy_from_slice(&[x as u16, y as u16, gw as u16, gh as u16, (b.min.x * unit).round() as i16 as u16, ((base + b.min.y) * unit).round() as i16 as u16]);
                x += gw + 2;
                high = high.max(gh);
            }
        }
        of.insert(c, rows.len() as u16);
        rows.push(row);
    }
    let h = (y + high + 2).next_multiple_of(8).min(1024);
    a.resize(w * h, 0);
    Letters { of, rows, pic: tex::Image { w: w as u32, h: h as u32, rgba: a.into_iter().flat_map(|v| [v; 4]).collect() } }
}
/// Which letter each picture in a finished table of tracks stands for, found by drawing the letters again.
/// Letters recognised by their shape: Latin, Greek and Cyrillic share many. A word is written in one of them.
pub fn one_script(t: &str) -> String {
    const SAME: [&str; 3] = ["ABEZHIKMNOPTYXCSJaeopcyxisj", "ΑΒΕΖΗΙΚΜΝΟΡΤΥΧϹ\u{0}Ϳα\u{0}ορϲ\u{0}χι\u{0}ϳ", "АВЕ\u{0}НІК\u{0}\u{0}ОРТУХСЅЈаеорсухіѕј"];
    let same: Vec<Vec<char>> = SAME.iter().map(|s| s.chars().collect()).collect(); let which = |c: char| match c { 'A'..='Z' | 'a'..='z' => Some(0), '\u{370}'..='\u{3FF}' => Some(1), '\u{400}'..='\u{52F}' => Some(2), _ => None };
    t.split_inclusive(|c: char| !c.is_alphanumeric()).map(|w| {
        // letters only one of them has tell which it is
        let mut own = [0; 3]; for c in w.chars() { if let Some(k) = which(c) && !same[k].contains(&c) { own[k] += 1; } } let Some(to) = (0..3).filter(|k| own[*k] > 0).max_by_key(|k| own[*k]) else { return w.to_owned() };
        w.chars().map(|c| which(c).and_then(|k| same[k].iter().position(|x| *x == c)).and_then(|i| same[to].get(i)).filter(|x| **x != '\0').copied().unwrap_or(c)).collect()
    }).collect()
}
pub fn signs_of(b: &[u8]) -> Result<Vec<char>, String> {
    let w = |i: usize| b.get(i * 4..i * 4 + 4).map(|x| u32::from_be_bytes(x.try_into().unwrap()) as usize).ok_or("The list of tracks is cut short"); let (n, at, font, fw, fh) = (w(4)?, w(9)?, w(10)?, w(11)?, w(12)?);
    let pic = tex::decode(0, fw, fh, b.get(font..).ok_or("The list of tracks is cut short")?, &[])?; let row = |i: usize| -> Option<[u16; 8]> { let r = b.get(at + i * 16..at + i * 16 + 16)?; Some(std::array::from_fn(|k| u16::from_be_bytes([r[k * 2], r[k * 2 + 1]]))) };
    let look = |r: &[u16; 8], p: &tex::Image| -> ([u16; 6], Vec<u8>) { ([r[2], r[3], r[4], r[5], r[6], r[7]], (0..r[3] as u32).flat_map(|y| (0..r[2] as u32).map(move |x| (r[0] as u32 + x, r[1] as u32 + y))).map(|(x, y)| p.rgba.get(((y * p.w + x) * 4) as usize).copied().unwrap_or(0) >> 4).collect()) };
    let mut known = HashMap::new(); let all: Vec<char> = (0x20..0x24Fu32).chain(0x370..0x530).chain(0x2010..0x2040).chain(0x20A0..0x20C0).chain(0x2100..0x2200).chain(0x2600..0x2670).chain(0x3000..0x3100).filter_map(char::from_u32).collect();
    // as it is stored: with 16 shades
    let made: Vec<_> = all.par_chunks(120).map(|c| { let l = letters(c.iter().copied()); let p = tex::encode(0, &l.pic).and_then(|e| tex::decode(0, l.pic.w as usize, l.pic.h as usize, &e, &[])); (l, p) }).collect(); for (l, p) in made { let p = p?; for (c, i) in &l.of { let k = look(&l.rows[*i as usize], &p); let e = known.entry(k).or_insert(*c); if *c < *e { *e = *c; } } }
    Ok((0..n).map(|i| row(i).and_then(|r| known.get(&look(&r, &pic)).copied()).unwrap_or('?')).collect())
}
#[cfg(test)]
pub fn pack_for_test(d: &Dist) -> Vec<u8> { let l: Vec<&Entry> = d.cups.iter().flat_map(|c| &c.tracks).collect(); let rows: Vec<Row> = l.iter().map(|e| Row { e, k: Kept { n: 0, laps: 3, slot: 0, pic: false, flight: Some(false) }, song: None }).collect(); pack(d, &rows, &play::Options::default()).unwrap().0 }
struct Row<'a> { e: &'a Entry, k: Kept, song: Option<u32> }
/// A finished track: the number of its files, its laps and course slot, and whether it has a picture.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Kept { n: u32, laps: u8, slot: u8, pic: bool, /** Has a flight for before the race. Builds from before don't know. */ #[serde(default)] flight: Option<bool> }
/// What a built folder holds, by the file each thing came from, so nothing is made twice.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Store { /** What tracks are looked at for has changed over time. */ made: u32, tracks: BTreeMap<String, Kept>, songs: BTreeMap<String, u32> }
pub fn stamp(p: &Path) -> String { if let Some((z, _)) = crate::vfs::inside(p) { return format!("{}|{:?}", p.display(), crate::vfs::changed(&z)); } p.metadata().map(|m| format!("{}|{}|{:?}", p.display(), m.len(), m.modified().ok())).unwrap_or_else(|_| p.display().to_string()) }
/// Numbers for the things that have none yet, never reusing one that is taken.
fn numbers<'a>(have: &std::collections::HashSet<u32>, want: impl Iterator<Item = &'a String>) -> BTreeMap<String, u32> {
    let mut free = (0..).filter(|n| !have.contains(n));
    want.map(|s| (s.clone(), free.next().unwrap())).collect()
}
/// The table the engine reads. The layout is described in engine/pack.rs.
fn pack(d: &Dist, rows: &[Row], o: &play::Options) -> Result<(Vec<u8>, String), String> {
    let tagged: Vec<String> = rows.iter().map(|r| r.e.tags.join(", ")).collect();
    let mut groups: Vec<(String, u32, Vec<u16>)> = vec![];
    let mut n = 0u16;
    for c in d.cups.iter().filter(|c| !c.tracks.is_empty()) { groups.push((c.name.clone(), 0, (n..n + c.tracks.len() as u16).collect())); n += c.tracks.len() as u16; }
    let (mut tags, mut makers, mut az) = (BTreeMap::<String, Vec<u16>>::new(), BTreeMap::<String, Vec<u16>>::new(), BTreeMap::<char, Vec<u16>>::new());
    for (i, r) in rows.iter().enumerate() {
        for t in &r.e.tags { tags.entry(t.clone()).or_default().push(i as u16); }
        for m in r.e.by.split(',').map(str::trim).filter(|m| m.chars().any(char::is_alphanumeric)) { makers.entry(m.into()).or_default().push(i as u16); }
        let c = r.e.name.chars().find(|c| c.is_alphanumeric()).unwrap_or('#').to_ascii_uppercase();
        az.entry(if c.is_ascii_alphabetic() { c } else { '#' }).or_default().push(i as u16);
    }
    let by_name = |v: &mut Vec<u16>| v.sort_by_key(|i| rows[*i as usize].e.name.to_lowercase());
    for (m, k) in [(tags, 1), (makers, 2), (az.into_iter().map(|(c, v)| (c.to_string(), v)).collect(), 3)] { for (t, mut v) in m { v.dedup(); if k != 2 || v.len() > 1 { by_name(&mut v); groups.push((t, k, v)); } } }

    let l = letters(rows.iter().flat_map(|r| r.e.name.chars().chain(r.e.by.chars())).chain(tagged.iter().flat_map(|t| t.chars())).chain(groups.iter().flat_map(|g| g.0.chars())).chain(words::WORDS.iter().flat_map(|w| w.chars())));
    let mut out = vec![0u8; 32 * 4];
    let put = |out: &mut Vec<u8>, i: usize, v: u32| out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    let mut seen = HashMap::<String, u32>::new();
    let mut text = |out: &mut Vec<u8>, s: &str| -> u32 {
        let s: String = s.chars().take(90).collect();
        *seen.entry(s.clone()).or_insert_with(|| {
            out.resize(out.len().next_multiple_of(2), 0);
            let at = out.len() as u32;
            let g: Vec<u16> = s.chars().filter_map(|c| l.of.get(&c).or(l.of.get(&'?')).copied()).collect();
            out.extend((g.len() as u16).to_be_bytes());
            out.extend(g.iter().flat_map(|x| x.to_be_bytes()));
            at
        })
    };
    let mut t = vec![];
    for (i, r) in rows.iter().enumerate() {
        for s in [&r.e.name, &r.e.by, &tagged[i]] { t.extend(text(&mut out, s).to_be_bytes()); }
        t.extend([if r.e.slot == AUTO { r.k.slot } else { r.e.slot.min(41) }, if r.e.laps > 0 { r.e.laps } else { r.k.laps }, if r.k.pic { 4 } else { 0 } | if r.song.is_some() { if d.steady { 1 } else { 3 } } else { 0 } | (r.e.coins as u8) << 3 | ((r.k.flight == Some(true) && !d.no_opening) as u8) << 4, 0]);
        for v in [r.k.n, r.song.unwrap_or(0)] { t.extend((v as u16).to_be_bytes()); }
        // the game marks its own signs with 0x1A, so a name must not hold one
        out.resize(out.len().next_multiple_of(2), 0); t.extend((out.len() as u32).to_be_bytes()); out.extend(r.e.name.encode_utf16().filter(|c| *c >= 32).take(60).chain([0]).flat_map(u16::to_be_bytes));
    }
    let (mut g, mut members) = (vec![], vec![]);
    for (name, kind, list) in &groups {
        for v in [text(&mut out, name), *kind, members.len() as u32 / 2, list.len() as u32] { g.extend(v.to_be_bytes()); }
        members.extend(list.iter().flat_map(|x| x.to_be_bytes()));
    }
    let w: Vec<u8> = words::WORDS.iter().flat_map(|s| text(&mut out, s).to_be_bytes()).collect();
    let glyphs = l.rows.iter().flatten().flat_map(|v| v.to_be_bytes()).collect();
    for (i, b) in [(5, t), (6, g), (7, members), (8, w), (9, glyphs), (10, tex::encode(0, &l.pic)?)] {
        out.resize(out.len().next_multiple_of(32), 0);
        let at = out.len() as u32;
        put(&mut out, i, at);
        out.extend(b);
    }
    out.resize(out.len().next_multiple_of(32), 0);
    let (screen, track) = match d.start { _ if rows.is_empty() || o.live && !o.race => (1, 0), Start::Browser => (0, 0), Start::Title => (1, 0), Start::Track(i) => (2 + o.opening as u32, i.min(rows.len() as u32 - 1)) };
    for (i, v) in [(0, 0x4D4B_5753), (1, 1), (2, rows.len() as u32), (3, groups.len() as u32), (4, l.rows.len() as u32), (11, l.pic.w), (12, l.pic.h), (13, screen), (14, track), (15, o.character), (16, o.vehicle), (17, o.cc), (18, o.cpus), (19, o.level), (20, o.items), (21, o.auto_drift as u32)] { put(&mut out, i, v); }
    let (ghost, size) = (out.len() as u32, o.ghost.len() as u32); out.extend(&o.ghost); out.resize(out.len().next_multiple_of(32), 0); for (i, v) in [(1, 2), (22, o.way as u32), (23, ghost), (24, size), (25, o.players.clamp(1, 4))] { put(&mut out, i, v); } for (i, f) in o.friends.iter().enumerate() { put(&mut out, 26 + 2 * i, f.0.min(23)); put(&mut out, 27 + 2 * i, f.1.min(35)); }
    let mut signs: Vec<_> = l.of.iter().collect(); signs.sort_by_key(|x| x.1); Ok((out, signs.into_iter().map(|x| *x.0).collect()))
}
/// The code below the game that loads the engine, and the cut in memory that makes room for it.
fn loader(o: &play::Options, engine: u32, below: u32) -> Vec<u8> {
    let (hi, lo) = (|a: u32| a >> 16, |a: u32| a & 0xFFFF);
    let set = |r: u32, a: u32| [0x3C00_0000 | r << 21 | hi(a), 0x6000_0000 | r << 21 | r << 16 | lo(a)];
    let mut c: Vec<u32> = vec![0x9421_FFE0, 0x7C08_02A6, 0x9001_0024];
    // where the console says its second memory ends: with less than expected there's no room for the engine
    c.extend([0x3D80_8000, 0x818C_3128, 0x3D60_0000 | hi(MEMORY_END), 0x7C0C_5840]); let small = c.len(); c.push(0);
    let call = |c: &mut Vec<u32>, to: u32| c.push(jump(LOAD + c.len() as u32 * 4, to, true));
    c.extend(set(3, PATH)); c.extend(set(4, INFO)); call(&mut c, play::at(0x8015_E21C));
    c.push(0x2C03_0000);
    let skip = c.len();
    c.push(0);
    c.extend(set(3, ENGINE_AT)); c.extend(set(4, engine)); call(&mut c, play::at(0x801A_1560));
    c.extend(set(3, INFO)); c.extend(set(4, ENGINE_AT)); c.extend(set(5, engine)); c.extend([0x38C0_0000, 0x38E0_0002]); call(&mut c, play::at(0x8015_E794));
    c.extend(set(3, ENGINE_AT)); c.extend(set(4, engine)); call(&mut c, play::at(0x801A_1670));
    // too far for a plain branch
    c.extend(set(12, ENGINE_AT + 32)); c.extend([0x7D89_03A6, 0x4E80_0421]);
    c.extend([0x7C60_1B78, 0x4800_0008]);
    c[skip] = 0x4182_0000 | (c.len() - skip) as u32 * 4; c[small] = 0x4180_0000 | (c.len() - small) as u32 * 4;
    // no engine: the title screen as usual
    c.extend([0x3800_003F, 0x8061_0024, 0x7C68_03A6, 0x3821_0020, 0x4E80_0020]);
    let mut out = vec![0u8; 0x280];
    let mut put = |at: u32, w: &[u32]| for (i, v) in w.iter().enumerate() { let k = (at - CODE) as usize + i * 4; out[k..k + 4].copy_from_slice(&v.to_be_bytes()); };
    put(JOIN, &play::join(o)); put(play::PRESS, &play::press(o.pad.wii_remote()));
    assert!(c.len() * 4 <= (PATH - LOAD) as usize);
    put(LOAD, &c);
    // the game asks where its second memory ends: a little lower than before
    let cut = (MEMORY_END - below).div_ceil(0x1_0000);
    put(TOP, &[0x806D_9CBC, 0x3D80_0000 | hi(MEMORY_END), 0x7C03_6040, 0x4D80_0020, 0x3C63_0000 | (0x1_0000 - cut), 0x4E80_0020]);
    out[(PATH - CODE) as usize..][..19].copy_from_slice(b"/studio/engine.bin\0");
    out
}
/// Where a finished build is and what had to be left out.
pub struct Built { pub start: PathBuf, pub left_out: Vec<String>, pub tracks: usize }
pub fn build(d: &Dist, game: &Path, previews: &Path, out: &Path, o: &play::Options, p: &Progress) -> Result<Built, String> {
    let all: Vec<&Entry> = d.cups.iter().flat_map(|c| &c.tracks).collect();
    if all.len() > 9999 { return Err("A distribution can hold 9,999 tracks.".into()); }
    if out.starts_with(game) { return Err("The game's own folder is never changed. Choose another place to build.".into()); }
    let e = |e: std::io::Error| format!("Couldn't write the distribution: {e}");
    for f in ["t", "p", "m"] { std::fs::create_dir_all(out.join(f)).map_err(e)?; }
    p.all.store(all.len(), Relaxed);
    *p.what.lock().unwrap() = "Adding tracks".into();
    let gpu = std::sync::Mutex::new(None::<Renderer>);
    let marks: Vec<String> = all.par_iter().map(|e| stamp(&e.file)).collect();
    let mut old: Store = std::fs::read(out.join("built.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if old.made < 2 { old.tracks.clear(); old.made = 2; }
    let wanted: BTreeMap<&String, &Entry> = marks.iter().zip(&all).map(|(m, e)| (m, *e)).collect();
    old.tracks.retain(|m, k| wanted.contains_key(m) && out.join(format!("t/{:04}.szs", k.n)).is_file() && (!k.pic || out.join(format!("p/{:04}.tex", k.n)).is_file()));
    old.tracks.par_iter_mut().filter(|(_, k)| k.flight.is_none()).for_each(|(m, k)| k.flight = Some(wanted.get(m).and_then(|e| Kmp::parse(Archive::parse(&crate::vfs::read(&e.file).ok()?).ok()?.get("course.kmp")?).ok()).is_some_and(|k| crate::intro::seen(&k, 0.).is_some())));
    let new: Vec<(&String, &Entry)> = wanted.iter().filter(|(m, _)| !old.tracks.contains_key(**m)).map(|(m, e)| (*m, *e)).collect();
    let n = numbers(&old.tracks.values().map(|k| k.n).collect(), new.iter().map(|x| x.0));
    p.all.store(new.len(), Relaxed);
    let done: Vec<(&String, Result<Kept, String>)> = new.par_iter().map(|(m, e)| {
        let n = n[*m];
        let work = || -> Result<Kept, String> {
            let raw = crate::vfs::read(&e.file).map_err(|x| x.to_string())?;
            let a = Archive::parse(&raw)?;
            let k = Kmp::parse(a.get("course.kmp").ok_or("it isn't a track")?)?;
            if k.rows(b"KTPT").is_empty() { return Err("it has no start position".into()); }
            // the game only reads its own compression
            let szs = out.join(format!("t/{n:04}.szs"));
            if raw.starts_with(b"Yaz0") { write_safely(&szs, &raw)?; } else { write_safely(&szs, &mkw_formats::archive::yaz0_pack(&a.write(), 16))?; }
            let img = if e.file.ends_with(crate::race::TESTED) { None } else { shot(&e.file, previews, &gpu) };
            if let Some(i) = &img {
                let s = image::imageops::resize(i, PIC.0, PIC.1, image::imageops::FilterType::Triangle);
                write_safely(&out.join(format!("p/{n:04}.tex")), &tex::encode(14, &tex::Image { w: PIC.0, h: PIC.1, rgba: s.into_raw() })?)?;
            }
            Ok(Kept { n, laps: k.rows(b"STGI").first().map_or(3, |r| r[0]).clamp(1, 127), slot: slot_for(&k), pic: img.is_some(), flight: Some(crate::intro::seen(&k, 0.).is_some()) })
        };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| Err("the studio couldn't read it".into()));
        p.done.fetch_add(1, Relaxed);
        (*m, r.map_err(|x| format!("{}: {x}", e.name)))
    }).collect();
    let mut left_out = vec![];
    for (m, r) in done { match r { Ok(k) => _ = old.tracks.insert(m.clone(), k), Err(x) => left_out.push(x) } }
    if old.tracks.is_empty() && !all.is_empty() { return Err(format!("None of the tracks could be used. {}", left_out[0])); }
    // songs
    *p.what.lock().unwrap() = "Adding music".into();
    let tunes: BTreeMap<String, &PathBuf> = all.iter().filter_map(|e| e.music.as_ref()).map(|m| (format!("{}|{}", stamp(m), d.steady), m)).collect();
    old.songs.retain(|m, n| tunes.contains_key(m) && out.join(format!("m/{n:04}.brstm")).is_file());
    let new: Vec<(&String, &PathBuf)> = tunes.iter().filter(|(m, _)| !old.songs.contains_key(*m)).map(|(m, p)| (m, *p)).collect();
    let n = numbers(&old.songs.values().copied().collect(), new.iter().map(|x| x.0));
    p.done.store(0, Relaxed);
    p.all.store(new.len(), Relaxed);
    let done: Vec<(&String, Result<u32, String>)> = new.par_iter().map(|(m, f)| {
        let n = n[*m];
        let r = (|| { let b = song(f)?; if !d.steady { write_safely(&out.join(format!("m/{n:04}_f.brstm")), &mkw_formats::brstm::faster(&b, 1.12)?)?; } write_safely(&out.join(format!("m/{n:04}.brstm")), &b)?; Ok(n) })();
        p.done.fetch_add(1, Relaxed);
        (*m, r.map_err(|x: String| format!("The song {}: {x}", crate::library::label(f))))
    }).collect();
    for (m, r) in done { match r { Ok(k) => _ = old.songs.insert(m.clone(), k), Err(x) => left_out.push(x) } }
    write_safely(&out.join("built.json"), &serde_json::to_vec(&old).map_err(|e| e.to_string())?)?;
    // numbered files of an earlier build that nothing uses any more
    let used = |v: Vec<u32>| v.into_iter().collect::<std::collections::HashSet<u32>>();
    for (dir, keep) in [("t", used(old.tracks.values().map(|k| k.n).collect())), ("p", used(old.tracks.values().map(|k| k.n).collect())), ("m", used(old.songs.values().copied().collect()))] {
        for f in std::fs::read_dir(out.join(dir)).into_iter().flatten().flatten() { if let Some(n) = f.file_name().to_str().filter(|n| n.is_ascii()).and_then(|n| n.get(..4)).and_then(|n| n.parse::<u32>().ok()) && !keep.contains(&n) { _ = std::fs::remove_file(f.path()); } }
    }
    *p.what.lock().unwrap() = "Writing menus".into();
    // cups without the tracks that couldn't be used; the start track keeps meaning the same one
    let mut good = d.clone();
    let mut i = 0;
    for c in &mut good.cups { c.tracks.retain(|_| { i += 1; old.tracks.contains_key(&marks[i - 1]) }); }
    if let Start::Track(n) = &mut good.start { *n = marks.iter().take(*n as usize).filter(|m| old.tracks.contains_key(*m)).count() as u32; }
    let d = &good;
    let rows: Vec<Row> = all.iter().zip(&marks).filter_map(|(e, m)| Some(Row { e, k: *old.tracks.get(m)?, song: e.music.as_ref().and_then(|s| old.songs.get(&format!("{}|{}", stamp(s), d.steady)).copied()) })).collect();
    let (more, large) = changes(d, game, out)?;
    let (table, signs) = pack(d, &rows, o)?;
    let at = (ENGINE_AT - table.len() as u32 - PICS) & !31;
    if MEMORY_END - at > 0x40_0000 { return Err("The track names need too much of the Wii's memory.".into()); }
    let live = if o.live { "-live" } else { "" };
    let code = if d.code_mods.is_empty() { _ = std::fs::remove_file(out.join(format!("mods{live}.bin"))); None } else { *p.what.lock().unwrap() = "Compiling the mods".into(); Some(crate::code::put_in(&d.code_mods, at, game, out, live)?) }; let below = code.as_ref().map_or(at, |c| c.0); let more = more + code.as_ref().map_or("", |c| &c.1);
    let mut engine = ENGINES[play::region()].to_vec();
    engine.resize(engine.len().next_multiple_of(32), 0);
    engine[4..8].copy_from_slice(&at.to_be_bytes());
    engine[8..12].copy_from_slice(&(table.len() as u32).to_be_bytes()); engine[16..20].copy_from_slice(&o.lot.to_be_bytes());
    write_safely(&out.join(format!("pack{live}.bin")), &table)?;
    write_safely(&out.join(format!("engine{live}.bin")), &engine)?; if !o.live { write_safely(&out.join("letters.txt"), signs.as_bytes())?; }
    let mut rel = std::fs::read(game.join("files/rel/StaticR.rel")).map_err(|e| format!("Couldn't read the game's code: {e}"))?;
    play::patch_rel(&mut rel, o.pad.wii_remote(), jump(play::at(0x8060_408C), LOAD, true))?;
    if let Some(w) = room_for(large) { rel[play::in_file(play::at(ROOM))..][..4].copy_from_slice(&w.to_be_bytes()); }
    for (k, v) in &d.code { let Some(at) = code_at(k)? else { continue }; let at = play::in_file(at); rel.get_mut(at..at + 4).ok_or_else(|| format!("{k} isn't a place in the game's code"))?.copy_from_slice(&v.to_be_bytes()); }
    write_safely(&out.join(format!("StaticR{live}.rel")), &rel)?;
    let hex: String = loader(o, engine.len() as u32, below).iter().map(|b| format!("{b:02X}")).collect();
    let title = d.name.replace(['&', '<', '>', '"'], " ");
    write_safely(&out.join(format!("mod{live}.xml")), format!(r#"<wiidisc version="1"><id game="RMC"/><options><section name="MKW Studio"><option name="{title}" default="1"><choice name="On"><patch id="studio"/></choice></option></section></options>
<patch id="studio">
<file disc="/rel/StaticR.rel" external="StaticR{live}.rel"/>
<file disc="/studio/engine.bin" external="engine{live}.bin" create="true"/><file disc="/studio/pack.bin" external="pack{live}.bin" create="true"/>
<folder disc="/studio/t" external="t" create="true"/><folder disc="/studio/p" external="p" create="true"/><folder disc="/studio/m" external="m" create="true"/>
{more}<memory offset="0x{CODE:X}" value="{hex}"/>
<memory offset="0x{:08X}" value="{:08X}" original="806D9CBC"/>
<memory offset="0x80007B20" value="4800001C" original="4181001C"/>
</patch></wiidisc>"#, play::at(0x801A_100C), jump(play::at(0x801A_100C), TOP, false)).as_bytes())?;
    let slash = |p: &Path| std::path::absolute(p).unwrap_or(p.into()).to_string_lossy().replace('\\', "/");
    let start = out.join(format!("start{live}.json"));
    write_safely(&start, serde_json::json!({"type": "dolphin-game-mod-descriptor", "version": 1, "display-name": d.name, "base-file": slash(&game.join("sys/main.dol")),
        "riivolution": {"patches": [{"xml": slash(&out.join(format!("mod{live}.xml"))), "root": slash(out), "options": [{"section-name": "MKW Studio", "option-name": title, "choice": 1}]}]}}).to_string().as_bytes())?;
    crate::code::remember(&start, code.map(|c| c.2));
    Ok(Built { start, left_out, tracks: rows.len() })
}
/// The library's picture of a track, made now if it isn't there yet.
fn shot(file: &Path, previews: &Path, gpu: &std::sync::Mutex<Option<Renderer>>) -> Option<image::RgbaImage> {
    let png = previews.join(crate::library::picture_name(file));
    let time = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    if time(&png) >= time(file) && let Ok(i) = image::open(&png) { return Some(i.to_rgba8()); }
    let c = Course::open(file).ok()?;
    let mut g = gpu.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() { *g = Renderer::headless().ok(); }
    let i = crate::library::picture(g.as_mut()?, &c, crate::library::W, crate::library::H).ok()?;
    drop(g);
    _ = std::fs::create_dir_all(previews);
    _ = i.save(&png);
    Some(i)
}
/// `mkw-studio --study <file>`: how the game's courses and all added packs use objects, surfaces and settings. The guide shows the result.
fn study(to: &Path) -> Result<usize, String> {
    use mkw_formats::kmp::get_u16;
    #[derive(Default, Serialize)]
    struct Use { game: Vec<String>, tracks: u32, slots: BTreeMap<u8, u32>, settings: BTreeMap<usize, BTreeMap<i16, u32>> }
    #[derive(Default, Serialize)]
    struct Study { tracks: usize, objects: BTreeMap<u16, Use>, surfaces: BTreeMap<u16, (u32, BTreeMap<u16, u32>, Vec<String>)>, slots: BTreeMap<u8, u32> }
    let set = crate::settings::Settings::load();
    mkw_formats::archive::set_originals(set.original_folders());
    let own: Vec<(PathBuf, Option<String>, Option<u8>)> = std::fs::read_dir(set.files().join("Race/Course")).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "szs") && !p.to_string_lossy().ends_with("_d.szs")).map(|p| { let n = crate::library::label(&p); (p, Some(n), None) }).collect();
    let mut seen = std::collections::HashSet::new();
    let packs: Vec<_> = set.sources.iter().enumerate().flat_map(|(i, d)| crate::packs::read(d, i)).filter(|t| seen.insert(crate::cups::plain_name(&t.name))).map(|t| (t.path, None, t.slot)).collect();
    let parts: Vec<_> = own.into_par_iter().chain(packs).filter_map(|(p, course, slot)| {
        let a = Archive::parse(&std::fs::read(p).ok()?).ok()?;
        let k = Kmp::parse(a.get("course.kmp")?).ok()?;
        let mut objects = BTreeMap::<u16, Vec<[i16; 8]>>::new();
        for r in k.rows(b"GOBJ") { objects.entry(get_u16(r, 0) & 0x3FF).or_default().push(std::array::from_fn(|i| get_u16(r, 0x2A + i * 2) as i16)); }
        let flags: std::collections::BTreeSet<u16> = a.get("course.kcl").and_then(|b| mkw_formats::kcl::parse(b).ok()).map(|t| t.iter().map(|x| x.flag & 0xFF).collect()).unwrap_or_default();
        Some((course, slot, objects, flags))
    }).collect();
    let mut s = Study { tracks: parts.iter().filter(|p| p.0.is_none()).count(), ..Default::default() };
    for (course, slot, objects, flags) in parts {
        if let Some(x) = slot { *s.slots.entry(x).or_default() += 1; }
        for (id, rows) in objects {
            let u = s.objects.entry(id).or_default();
            if let Some(c) = &course { u.game.push(c.clone()); } else { u.tracks += 1; if let Some(x) = slot { *u.slots.entry(x).or_default() += 1; } }
            let mut vals: Vec<(usize, i16)> = rows.iter().flat_map(|r| r.iter().copied().enumerate()).collect();
            vals.sort(); vals.dedup();
            for (i, v) in vals { *u.settings.entry(i + 1).or_default().entry(v).or_default() += 1; }
        }
        for f in flags { let u = s.surfaces.entry(f & 0x1F).or_default(); *u.1.entry(f >> 5).or_default() += 1; if f >> 5 < 8 { if let Some(c) = &course { if !u.2.contains(c) { u.2.push(c.clone()); } } } }
    }
    for u in s.surfaces.values_mut() { u.0 = u.1.values().copied().max().unwrap_or(0); }
    for u in s.objects.values_mut() {
        u.game.sort();
        // only what matters: the five usual values of settings that aren't always 0
        u.settings.retain(|_, v| v.keys().any(|x| *x != 0));
        for v in u.settings.values_mut() { let mut l: Vec<(i16, u32)> = v.iter().map(|x| (*x.0, *x.1)).collect(); l.sort_by_key(|x| std::cmp::Reverse(x.1)); l.truncate(5); *v = l.into_iter().collect(); }
    }
    write_safely(to, &serde_json::to_vec(&s).map_err(|e| e.to_string())?)?;
    Ok(s.tracks)
}
/// `mkw-studio --build <distribution file> <folder>`: builds without opening a window.
pub fn from_command_line() -> bool {
    let a: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if let Some(r) = crate::maker::from_command_line(&a).or_else(|| crate::actors::from_command_line(&a)) { match r { Ok(t) => println!("{t}"), Err(e) => { eprintln!("{e}"); std::process::exit(1) } } return true; }
    if let [flag, to] = &a[..] && flag.as_os_str() == "--study" { println!("{:?}", study(to)); return true; }
    if let [flag, name, packs, per] = &a[..] && flag.as_os_str() == "--collect" {
        // --collect <name> <pack numbers, best first> <tracks per cup>: every different track of those packs
        let set = crate::settings::Settings::load();
        let mut seen = std::collections::HashSet::new();
        let mut all: Vec<Entry> = vec![];
        for i in packs.to_string_lossy().split(',').filter_map(|x| x.parse::<usize>().ok()) {
            let from = if i == 0 { set.library.join("tracks") } else { set.sources[i - 1].clone() };
            let mut l = crate::packs::read(&from, i);
            l.sort_by_key(|t| t.name.to_lowercase());
            for t in l { if t.name.chars().any(char::is_alphabetic) && seen.insert(crate::cups::plain_name(&t.name)) { all.push(crate::cups::entry(&t, vec![if i == 0 { "My tracks".into() } else { crate::library::pack_name(&from) }, if crate::cups::is_retro(&t.name) { "Retro" } else { "Original" }.into()])); } }
        }
        let tunes = crate::songs::all(&set);
        for e in &mut all { e.music = crate::songs::for_track(&tunes, &e.name); }
        println!("{} have a song", all.iter().filter(|e| e.music.is_some()).count());
        let n: usize = per.to_string_lossy().parse().unwrap_or(4);
        let d = Dist { name: name.to_string_lossy().into(), cups: all.chunks(n).enumerate().map(|(i, c)| Cup { name: format!("Cup {}", i + 1), tracks: c.to_vec() }).collect(), ..Default::default() };
        let to = set.library.join("distributions").join(format!("{}.json", folder(&d.name)));
        println!("{} tracks, {} cups: {:?}", d.count(), d.cups.len(), d.save(&to).map(|_| to));
        return true;
    }
    let [flag, file, out] = &a[..] else { return false };
    if flag.as_os_str() != "--build" { return false; }
    let set = crate::settings::Settings::load();
    mkw_formats::archive::set_originals(set.original_folders());
    let t = std::time::Instant::now();
    match Dist::load(file).and_then(|d| build(&d, &set.game, &set.library.join("previews"), out, &set.play, &Progress::default())) {
        Ok(b) => { println!("{} tracks in {:.1}s, left out {:?}", b.tracks, t.elapsed().as_secs_f32(), b.left_out); }
        Err(e) => { eprintln!("{e}"); std::process::exit(1); }
    }
    true
}
pub fn slot_name(s: u8) -> &'static str { crate::play::places().nth(s as usize).map_or("Automatic", |x| x.1.0) }
#[cfg(test)]
mod script_tests {
    #[test] fn look_alike_letters_follow_their_word() { use super::one_script as f; assert_eq!(f("Κу\u{431}\u{3BF}к One"), "Кубок One"); assert_eq!(f("Midnight Zoo & Möwe"), "Midnight Zoo & Möwe"); assert_eq!(f("Rainbow Cup"), "Rainbow Cup"); assert_eq!(f("Oδός"), "Οδός"); }
}
#[cfg(test)]
mod tongue_tests {
    use super::*;
    #[test]
    fn words_reach_every_language_or_only_one() {
        assert_eq!(tongue_of("Scene/UI/Race_Q.szs"), Some('Q')); assert_eq!(tongue_of("Scene/UI/Race.szs"), None); assert_eq!(word_of("Common/7D1@M"), Some(("Common", 0x7D1, Some('M')))); assert_eq!(word_of("Common/7D1"), Some(("Common", 0x7D1, None)));
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game"); if !game.is_dir() { return; } let l = tongues(&game.join("files")); if l.len() < 2 { return; }
        let out = std::env::temp_dir().join(format!("mkw-tongues-{}", std::process::id())); std::fs::create_dir_all(&out).unwrap(); let id = crate::texts::read(&game.join("files/Scene/UI"), l[0]).unwrap().iter().find(|t| t.file == "Common" && t.text == "Luigi Circuit").unwrap().id; let key = word_key("Common", id);
        let mut d = Dist::default(); d.words.insert(key.clone(), "Everywhere".into()); d.words.insert(format!("{key}@{}", l[1]), "Only here".into()); changes(&d, &game, &out).unwrap();
        let says = |c: char| crate::texts::read(&out.join("x/Scene/UI"), c).unwrap().into_iter().find(|t| t.file == "Common" && t.id == id).map(|t| t.text); for c in &l { assert_eq!(says(*c).as_deref(), Some(if *c == l[1] { "Only here" } else { "Everywhere" }), "{c}"); }
        // one language alone leaves the others as they were
        d.words.remove(&key); changes(&d, &game, &out).unwrap(); assert_eq!(says(l[0]), None); assert_eq!(says(l[1]).as_deref(), Some("Only here")); std::fs::remove_dir_all(&out).unwrap();
    }
}
