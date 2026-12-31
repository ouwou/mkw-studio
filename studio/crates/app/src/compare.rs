//! What a distribution changes, piece by piece: each character, vehicle, item, menu, picture, letter, text, song, sound,
//! video and number, next to the game's own.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering::Relaxed}};

use glam::{Mat4, Vec3, vec3};
use mkw_formats::{archive::{Archive, yaz0_pack}, bmg::Bmg, brsar::{Brsar, Id}};
use mkw_models::{brres::{Brres, Model}, font::Font, render::{Inst, Item, Renderer}, tex::Image, thp::Movie, tpl};
use rayon::prelude::*;

use crate::actors::car;
use crate::dist::{self, Dist};
use crate::files::{CODES, describe};
use crate::menus::{Look, Menu};
use crate::play::{CHARACTERS, VEHICLES};
use crate::rules::{ITEMS, STATS, battle_name, f32_at, i16_at, slots};
type Res<T> = Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Kind { Character, Vehicle, Item, Course, Screen, Picture, Letters, Text, Song, Sound, Video, Rule, Colour, Code, Other }
impl Kind {
    pub const ALL: [Self; 15] = [Self::Character, Self::Vehicle, Self::Item, Self::Course, Self::Screen, Self::Picture, Self::Letters, Self::Text, Self::Song, Self::Sound, Self::Video, Self::Rule, Self::Colour, Self::Code, Self::Other];
    pub fn name(self) -> &'static str { match self { Self::Character => "Characters", Self::Vehicle => "Vehicles", Self::Item => "Items and objects", Self::Course => "The game's courses", Self::Screen => "Menu screens", Self::Picture => "Menu pictures", Self::Letters => "Letters", Self::Text => "Texts", Self::Song => "Songs", Self::Sound => "Sounds and voices", Self::Video => "Videos", Self::Rule => "Rules", Self::Colour => "Colours", Self::Code => "Game code", Self::Other => "Other files" } }
    pub fn has_picture(self) -> bool { matches!(self, Self::Character | Self::Vehicle | Self::Item | Self::Course | Self::Screen | Self::Picture | Self::Letters | Self::Video) }
}
/// One thing that is different.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Change {
    pub kind: Kind, pub name: String, /** What about it, in a few words. */ pub note: String,
    /// Where it is, the clearest copy first: file on the disc, and the part inside an archive.
    pub places: Vec<(String, String)>,
    /// For what is words or numbers.
    pub before: String, pub after: String,
}
impl Change {
    fn new(kind: Kind, name: impl Into<String>, places: Vec<(String, String)>) -> Self { Self { kind, name: name.into(), note: String::new(), places, before: String::new(), after: String::new() } }
    /// Stays the same as long as it's the same thing.
    pub fn key(&self) -> String { let p = self.places.first().cloned().unwrap_or_default(); format!("{:?}|{}|{}|{}", self.kind, self.name, p.0, p.1) }
    pub fn files(&self) -> usize { self.places.iter().map(|p| &p.0).collect::<BTreeSet<_>>().len() }
}
/// Where the game's own file is, and the one the distribution uses. `None` where it uses the game's.
pub struct Sides { pub game: PathBuf, pub new: BTreeMap<String, PathBuf> }
impl Sides {
    fn tongue(&self) -> char { dist::tongue(&self.game) }
    pub fn of(d: &Dist, game: &Path) -> Self {
        let disc = dist::disc_files(game); let mut new = BTreeMap::new();
        for m in d.mods.iter().filter(|m| !m.off) { new.extend(dist::mod_files(&m.folder, &disc)); } if d.own.is_dir() { new.extend(dist::mod_files(&d.own, &disc)); }
        for (n, p) in &d.songs { if let Some(at) = disc.get(&format!("sound/strm/{}", n.to_lowercase())) { new.insert(at.clone(), p.clone()); } }
        Self { game: game.join("files"), new }
    }
    pub fn path(&self, at: &str, after: bool) -> PathBuf { match self.new.get(at) { Some(p) if after => p.clone(), _ => self.game.join(at) } }
    pub fn read(&self, at: &str, after: bool) -> Res<Vec<u8>> { let p = self.path(at, after); std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display())) }
    pub fn archive(&self, at: &str, after: bool) -> Res<Archive> { Archive::parse(&self.read(at, after)?) }
}
/// What was found out about a file, for as long as it stays the same.
#[derive(Clone, Debug)]
enum Seen { Same, Whole, Parts(Vec<Part>) }
#[derive(Clone, Debug)]
struct Part { path: String, new: bool, gone: bool, what: String }
static KNOWN: Mutex<Option<HashMap<(PathBuf, u64, Option<std::time::SystemTime>), Seen>>> = Mutex::new(None);
#[derive(Default)]
pub struct Progress { pub done: AtomicUsize, pub all: AtomicUsize }

/// How two model files differ, in words.
fn models_differ(a: &[u8], b: &[u8]) -> String {
    let (Ok(a), Ok(b)) = (Brres::parse(a), Brres::parse(b)) else { return String::new() }; let mut out = vec![];
    for (f, w) in [("3DModels(NW4R)", "shape"), ("Textures(NW4R)", "pictures"), ("AnmChr(NW4R)", "movements")] {
        let l = |x: &Brres| x.list(f).filter_map(|s| Some((s.name.clone(), x.bytes.get(s.at..s.at + s.len)?.to_vec()))).collect::<BTreeMap<_, _>>(); let (x, y) = (l(&a), l(&b)); let n = y.iter().filter(|(k, v)| x.get(*k) != Some(v)).count() + x.keys().filter(|k| !y.contains_key(*k)).count();
        if n > 0 { out.push(w); }
    }
    out.join(", ")
}
fn study(s: &Sides, at: &str, p: &Path) -> Res<Seen> {
    let m = p.metadata().map_err(|e| e.to_string())?; let key = (p.to_owned(), m.len(), m.modified().ok()); if let Some(x) = KNOWN.lock().unwrap().as_ref().and_then(|k| k.get(&key)) { return Ok(x.clone()); }
    let own = s.game.join(at); let go = || -> Res<Seen> {
        if own.metadata().is_ok_and(|o| o.len() == m.len()) && at.ends_with(".brsar") == false && std::fs::read(&own).ok() == std::fs::read(p).ok() { return Ok(Seen::Same); }
        if !at.ends_with(".szs") { return Ok(Seen::Whole); } let (Ok(a), Ok(b)) = (s.archive(at, false), s.archive(at, true)) else { return Ok(Seen::Whole) };
        let old: HashMap<String, &[u8]> = a.entries.iter().filter_map(|e| Some((e.path.to_lowercase(), e.data.as_deref()?))).collect(); let now: HashMap<String, ()> = b.entries.iter().filter(|e| e.data.is_some()).map(|e| (e.path.to_lowercase(), ())).collect(); let mut l = vec![];
        for e in &b.entries { let Some(d) = &e.data else { continue }; match old.get(&e.path.to_lowercase()) { Some(o) if *o == &d[..] => {} Some(o) => l.push(Part { path: e.path.clone(), new: false, gone: false, what: if d.starts_with(b"bres") { models_differ(o, d) } else { String::new() } }), None => l.push(Part { path: e.path.clone(), new: true, gone: false, what: String::new() }) } }
        for e in a.entries.iter().filter(|e| e.data.is_some() && !now.contains_key(&e.path.to_lowercase())) { l.push(Part { path: e.path.clone(), new: false, gone: true, what: String::new() }); }
        Ok(if l.is_empty() { Seen::Same } else { Seen::Parts(l) })
    };
    let r = go()?; KNOWN.lock().unwrap().get_or_insert_default().insert(key, r.clone()); Ok(r)
}
/// Who is on what in a race file: character and vehicle.
pub fn riders(at: &str) -> Option<(Option<usize>, Option<usize>)> { let s = at.strip_prefix("Race/Kart/")?.strip_suffix(".szs")?; let s = s.trim_end_matches("_2").trim_end_matches("_4"); let (c, w) = s.split_once('-')?; let c = c.trim_end_matches("_red").trim_end_matches("_blue"); Some((CODES.iter().position(|x| *x == w), (0..36).find(|i| car(*i) == c))) }
fn few(l: &BTreeSet<&str>) -> String { l.iter().filter(|x| !x.is_empty()).flat_map(|x| x.split(", ")).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", ") }
/// Everything that is different, the same thing in many files only once.
pub fn all(d: &Dist, game: &Path, p: &Progress) -> Res<Vec<Change>> {
    let s = Sides::of(d, game); p.all.store(s.new.len(), Relaxed); p.done.store(0, Relaxed);
    let l: Vec<(&String, Seen)> = s.new.par_iter().filter(|x| !x.0.starts_with("sound/strm")).map(|(at, f)| { let r = study(&s, at, f).unwrap_or(Seen::Whole); p.done.fetch_add(1, Relaxed); (at, r) }).collect();
    let mut voices = false; let mut out = vec![]; let mut people: BTreeMap<usize, (Vec<(String, String)>, BTreeSet<&str>)> = BTreeMap::new(); let mut cars: BTreeMap<usize, (Vec<(String, String)>, BTreeSet<&str>)> = BTreeMap::new(); let mut menus: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for (at, seen) in &l {
        let low = at.to_lowercase(); let at = (*at).clone();
        let parts = match seen { Seen::Same => continue, Seen::Whole if low.ends_with(".thp") => { out.push(Change::new(Kind::Video, crate::film::name(&at), vec![(at, String::new())])); continue; } Seen::Whole if low == "sound/revo_kart.brsar" => { out.extend(sounds(&s, &d.sound_values)?); voices = true; continue; }
            Seen::Whole => { out.push(Change::new(Kind::Other, describe(&at).map_or_else(|| at.rsplit('/').next().unwrap().to_owned(), |x| x.1), vec![(at, String::new())])); continue; } Seen::Parts(l) => l };
        if low.starts_with("race/course/") { let mut c = Change::new(Kind::Course, describe(&at).map_or(at.clone(), |x| x.1), vec![(at, String::new())]); c.note = format!("{} parts differ", parts.len()); out.push(c); continue; }
        if let Some((who, on)) = riders(&at) { for x in parts { let (m, i) = if x.path.contains("driver") { (&mut people, who) } else { (&mut cars, on) }; if let Some(i) = i { let e = m.entry(i).or_default(); e.0.push((at.clone(), x.path.clone())); e.1.insert(&x.what); } } continue; }
        if low.starts_with("scene/model/kart/") { let who = at.rsplit('/').next().and_then(|f| f.split_once("-allkart")).and_then(|x| CODES.iter().position(|c| *c == x.0)); for x in parts { match (0..36).find(|i| x.path.trim_end_matches(".brres") == car(*i)) { Some(i) => { let e = cars.entry(i).or_default(); e.0.push((at.clone(), x.path.clone())); e.1.insert(&x.what); } None => if let Some(i) = who { people.entry(i).or_default().0.push((at.clone(), x.path.clone())); } } } continue; }
        if low == "scene/model/driver.szs" { for x in parts { let stem = x.path.trim_end_matches(".brres").trim_end_matches("_menu"); match CODES.iter().position(|c| *c == stem) { Some(i) => { let e = people.entry(i).or_default(); e.0.insert(0, (at.clone(), x.path.clone())); e.1.insert(&x.what); } None => out.push(Change::new(Kind::Item, crate::view_name(stem), vec![(at.clone(), x.path.clone())])) } } continue; }
        if low.starts_with("scene/ui/") { for x in parts.iter().filter(|x| !x.gone) { menus.entry(x.path.clone()).or_default().push((at.clone(), x.path.clone())); } continue; }
        for x in parts.iter().filter(|x| !x.gone) { let f = x.path.rsplit('/').next().unwrap_or(&x.path); let (stem, end) = f.rsplit_once('.').unwrap_or((f, "")); let number = matches!(f, "kartParam.bin" | "driverParam.bin" | "ItemSlot.bin"); if number { continue; }
            let mut c = Change::new(if end == "brres" { Kind::Item } else { Kind::Other }, if end == "brres" { item_name(stem) } else { f.to_owned() }, vec![(at.clone(), x.path.clone())]); c.note = if x.new { "new".into() } else { x.what.clone() }; out.push(c); }
    }
    for (kind, m) in [(Kind::Character, people), (Kind::Vehicle, cars)] { for (i, (mut l, w)) in m { let n = if kind == Kind::Character { CHARACTERS[i].0 } else { VEHICLES[i] };
        // the most detailed copies first
        l.sort_by_key(|p| (p.0.contains("_2.szs") || p.0.contains("_4.szs") || p.0.contains("_red") || p.0.contains("_blue"), !p.0.starts_with("Race/Kart"))); let mut c = Change::new(kind, n, l); c.note = few(&w); out.push(c); } }
    out.extend(menu(&s, menus)?);
    // songs
    for (at, f) in s.new.iter().filter(|x| x.0.starts_with("sound/strm")) { if std::fs::metadata(f).ok().map(|m| m.len()) == std::fs::metadata(s.game.join(at)).ok().map(|m| m.len()) && std::fs::read(f).ok() == std::fs::read(s.game.join(at)).ok() { continue; } let stem = at.rsplit('/').next().unwrap().trim_end_matches(".brstm"); out.push(Change::new(Kind::Song, crate::songs::game_name(stem), vec![(at.clone(), String::new())])); }
    if !voices && !d.sound_values.is_empty() { out.extend(sounds(&s, &d.sound_values)?); }
    for (k, f) in &d.effects { if !out.iter().any(|c| c.kind == Kind::Sound && c.places[0].1 == *k) { let mut c = Change::new(Kind::Sound, crate::library::label(f), vec![("sound/revo_kart.brsar".into(), k.clone())]); c.note = "yours".into(); out.push(c); } }
    texts(d, &s, &mut out)?; rules(d, &s, &mut out)?;
    codes(d, game, &mut out);
    out.sort_by(|a, b| (a.kind, a.kind == Kind::Screen && a.name.starts_with("Layout"), &a.name).cmp(&(b.kind, b.kind == Kind::Screen && b.name.starts_with("Layout"), &b.name))); Ok(out)
}
fn codes(d: &Dist, game: &Path, out: &mut Vec<Change>) {
    if d.code.is_empty() { return; } let mut left = d.code.clone(); let css = |c: [[u8; 4]; 3]| c.iter().map(|c| format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])).collect::<Vec<_>>().join(" ");
    if let Some(own) = dist::colours_of(game) { let now = d.colours(&own); for s in 0..6 { let k: Vec<String> = (0..6).map(|w| dist::code_key(dist::COLOURS + (s * 24 + w * 4) as u32)).filter(|k| left.remove(k).is_some()).collect(); if k.is_empty() { continue; } let mut c = Change::new(Kind::Colour, format!("Menu colours: {}", dist::COLOUR_OF[s]), vec![("rel/StaticR.rel".into(), k.join(","))]); (c.before, c.after) = (css(own[s]), css(now[s])); out.push(c); } }
    let b = std::fs::read(game.join("files/rel/StaticR.rel")).unwrap_or_default();
    for (a, v) in left { let was = dist::code_at(&a).ok().flatten().and_then(|a| b.get(crate::play::in_file(a)..)?.first_chunk::<4>().map(|b| u32::from_be_bytes(*b))); let mut c = Change::new(Kind::Code, format!("Code at {a}"), vec![("rel/StaticR.rel".into(), a)]); (c.before, c.after) = (was.map_or(String::new(), |w| format!("{w:08X}")), format!("{v:08X}")); out.push(c); }
}
fn item_name(s: &str) -> String {
    let known = [("banana", "Banana"), ("big_kinoko", "Mega mushroom"), ("bomb", "Bob-omb"), ("gesso", "Blooper"), ("itemBoxNiseRtpa", "Fake item box"), ("itembox", "Item box"), ("item_killer", "Bullet Bill, item"), ("kart_killer", "Bullet Bill, ridden"), ("jugemu", "Lakitu"), ("jugemu_lap", "Lakitu's lap sign"), ("jugemu_lapf", "Lakitu's last lap sign"), ("jugemu_signal", "Lakitu's start signal"), ("jugem_battle", "Lakitu's battle sign"), ("jugem_flag", "Lakitu's flag"), ("jugem_lamp", "Lakitu's lamp"), ("jugem_reverse", "Lakitu's wrong way sign"), ("kinoko", "Mushroom"), ("kinoko_p", "Golden mushroom"), ("koura_green", "Green shell"), ("koura_red", "Red shell"), ("togezo_koura", "Blue shell"), ("kumo", "Thunder cloud"), ("pow_bloc", "POW block"), ("pow_bloc_plane", "POW block, warning"), ("rod", "Lakitu's rod"), ("star", "Star"), ("thunder", "Lightning")];
    known.iter().find(|k| k.0.eq_ignore_ascii_case(s)).map_or_else(|| crate::view_name(s), |k| k.1.into())
}
/// Screens, pictures, letters out of the menu files. The same part in many files is one change.
fn menu(s: &Sides, m: BTreeMap<String, Vec<(String, String)>>) -> Res<Vec<Change>> {
    let mut out = vec![]; // changed in this menu file, or in the one of its language
    let known = |f: &str, p: &str| m.get(p).is_some_and(|l| l.iter().any(|x| x.0 == f || x.0 == tongue(f, s.tongue()))); let order = |l: &[(String, String)]| { let mut l = l.to_vec(); l.sort_by_key(|p| crate::menus::FILES.iter().position(|f| p.0.contains(&format!("/{f}"))).unwrap_or(99)); l };
    // a screen has changed when its own file, its layout, a movement or a picture of the layout has
    let files: BTreeSet<&String> = m.values().flatten().map(|x| &x.0).filter(|f| dist::tongue_of(f).is_none() && !f.ends_with("Font.szs")).collect(); let mut screens: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new(); let mut used = BTreeSet::new();
    let found: Vec<(String, Vec<(String, String)>, Vec<String>)> = files.into_par_iter().filter_map(|f| {
        let a = s.archive(f, true).ok()?; let mut l = vec![]; let mut u = vec![];
        for e in a.entries.iter().filter(|e| e.path.ends_with(".brctr")) { let Some(c) = e.data.as_ref().and_then(|d| mkw_models::layout::Control::parse(d).ok()) else { continue }; let dir = e.path.split('/').next().unwrap_or(""); let lay = format!("{dir}/blyt/{}.brlyt", c.layout);
            let mut hit = known(f, &e.path) || known(f, &lay); let pics: Vec<String> = a.get(&lay).and_then(|b| mkw_models::layout::Layout::parse(b).ok()).map(|x| x.pics.iter().map(|p| format!("{dir}/timg/{p}")).collect()).unwrap_or_default();
            if pics.iter().any(|p| known(f, p)) { hit = true; } if hit { u.push(lay.clone()); l.push((e.path.clone(), lay)); } }
        Some((f.clone(), l, u))
    }).collect();
    // screens with the same layout can only go back together
    let mut same: BTreeMap<String, BTreeSet<String>> = BTreeMap::new(); let mut lays: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (f, l, u) in found { for (p, lay) in l { same.entry(lay.clone()).or_default().insert(p.clone()); lays.entry(p.clone()).or_default().insert(lay); screens.entry(p.clone()).or_default().push((f.clone(), p)); } used.extend(u); }
    for (p, l) in screens { let mut c = Change::new(Kind::Screen, crate::menus::words(p.rsplit('/').next().unwrap().trim_end_matches(".brctr")), order(&l)); c.note = c.places.iter().map(|x| describe(&x.0).map_or(String::new(), |d| d.1)).take(3).collect::<Vec<_>>().join(", "); let n = lays[&c.places[0].1].iter().flat_map(|l| &same[l]).collect::<BTreeSet<_>>().len() - 1; if n > 0 { c.note += &format!(". Shares its look with {n} other{}, which go back with it", if n == 1 { "" } else { "s" }); } out.push(c); }
    for (p, l) in &m { let l = order(l); let name = p.rsplit('/').next().unwrap(); let (stem, end) = name.rsplit_once('.').unwrap_or((name, ""));
        match end { "tpl" => { let mut c = Change::new(Kind::Picture, crate::menus::words(stem), l); c.note = if c.files() == 1 { "in one menu file".into() } else { format!("in {} menu files", c.files()) }; out.push(c); }
            "brlyt" if !used.contains(p) => { let mut c = Change::new(Kind::Screen, format!("Layout: {}", crate::menus::words(stem)), l); c.note = "used by no screen of its own".into(); out.push(c); }
            "brfnt" => out.push(Change::new(Kind::Letters, crate::view_name(stem), l)), "brlyt" | "brctr" | "brlan" | "bmg" => {} _ => out.push(Change::new(Kind::Other, name, l)) } }
    Ok(out)
}
/// The file of a menu's language, which holds words and pictures with words on them.
fn tongue(f: &str, c: char) -> String { f.replace(".szs", &format!("_{c}.szs")) }
fn wave_bytes(b: &Brsar, id: Id) -> Option<Vec<u8>> { b.stored(id).ok() }
/// Recordings that aren't the same, by the sound that plays them.
fn sounds(s: &Sides, own: &crate::effects::Values) -> Res<Vec<Change>> {
    let at = "sound/revo_kart.brsar"; let r = [false, true].par_iter().map(|a| crate::effects::read(&s.path(at, *a))).collect::<Res<Vec<_>>>()?; let [(old, names), (new, _)] = &r[..] else { return Ok(vec![]) }; let mut by: BTreeMap<Id, Vec<&str>> = BTreeMap::new(); for f in names { for (id, _) in &f.plays { by.entry(*id).or_default().push(&f.name); } }
    // how loud, how high and so on; the distribution's own numbers win
    let mut out: Vec<Change> = vec![]; let now: HashMap<&str, &mkw_formats::brsar::Effect> = new.effects.iter().map(|e| (e.name.as_str(), e)).collect(); let named: HashMap<&str, &str> = names.iter().map(|f| (f.raw.as_str(), f.name.as_str())).collect();
    for e in &old.effects { let Some(m) = now.get(e.name.as_str()) else { continue }; for v in &mkw_formats::brsar::VALUES { let own = own.get(&e.name).and_then(|o| o.get(v.key)).copied(); if let (Some(a), Some(b)) = (old.value(e, v.key), own.or_else(|| new.value(m, v.key))) && (a - b).abs() > 1e-4 { let mut c = Change::new(Kind::Sound, format!("{}: {}", named.get(e.name.as_str()).map_or_else(|| crate::songs::game_name(e.file.rsplit('/').next().unwrap_or(&e.file).trim_end_matches(".brstm")), |n| (*n).to_owned()), v.name.to_lowercase()), vec![(at.into(), format!("={}/{}", e.name, v.key))]); (c.before, c.after) = (round(a), round(b)); out.push(c); } } }
    let mut l: Vec<Change> = by.par_iter().filter(|(id, _)| wave_bytes(old, **id) != wave_bytes(new, **id)).map(|(id, l)| { let mut c = Change::new(Kind::Sound, l[0], vec![(at.into(), crate::effects::key(*id))]); if l.len() > 1 { c.note = format!("and {} more: {}", l.len() - 1, l[1..].iter().take(3).copied().collect::<Vec<_>>().join("; ")); } c }).collect(); l.append(&mut out); Ok(l)
}
/// Every message that says something else, as "file/number", old and new.
pub fn words_differ(old: &Bmg, new: &Bmg) -> Vec<(u32, Option<String>, Option<String>)> { let o: HashMap<u32, &Option<String>> = old.list.iter().map(|m| (m.id, &m.text)).collect(); new.list.iter().filter(|m| o.get(&m.id).is_none_or(|t| **t != m.text)).map(|m| (m.id, o.get(&m.id).and_then(|t| (*t).clone()), m.text.clone())).collect() }
fn texts(d: &Dist, s: &Sides, out: &mut Vec<Change>) -> Res<()> {
    let mut l: BTreeMap<String, (String, String, String)> = BTreeMap::new(); let main = s.tongue(); let mut files: Vec<(&String, char)> = s.new.keys().filter_map(|a| Some((a, dist::tongue_of(a)?))).collect(); files.sort_by_key(|x| x.1 != main);
    for (at, c) in files { let (Ok(a), Ok(b)) = (s.archive(at, false), s.archive(at, true)) else { continue }; for e in b.entries.iter().filter(|e| e.path.ends_with(".bmg")) { let (Some(n), Some(o)) = (&e.data, a.get(&e.path)) else { continue }; if n[..] == *o { continue; } let (Ok(o), Ok(n)) = (Bmg::parse(o), Bmg::parse(n)) else { continue }; let f = e.path.rsplit('/').next().unwrap().trim_end_matches(".bmg"); for (id, a, b) in words_differ(&o, &n) { let k = dist::word_key(f, id); let (a, b) = (a.unwrap_or_default(), b.unwrap_or_default()); if c == main { l.entry(k).or_insert((at.clone(), a, b)); } else if l.get(&k).is_none_or(|m| m.2 != b) { l.entry(format!("{k}@{c}")).or_insert((at.clone(), a, b)); } } } }
    if !d.words.is_empty() { let mut all: HashMap<char, HashMap<String, String>> = HashMap::new(); for (k, t) in &d.words { let (k0, c) = k.split_once('@').map_or((k.as_str(), main), |(k, c)| (k, c.chars().next().unwrap_or(main))); if !all.contains_key(&c) { all.insert(c, crate::texts::read(&s.game.join("Scene/UI"), c)?.into_iter().map(|t| (dist::word_key(&t.file, t.id), t.text)).collect()); } let k = &if c == main { k0.to_owned() } else { k.clone() }; let was = all[&c].get(k0).cloned().unwrap_or_default(); if was != *t { l.insert(k.clone(), ("Scene/UI".into(), was, t.clone())); } else { l.remove(k); } } }
    for (k, (at, a, b)) in l { let p = mkw_formats::bmg::plain(&b); let mut c = Change::new(Kind::Text, p.lines().next().unwrap_or("").chars().take(60).collect::<String>(), vec![(at, k)]); (c.before, c.after) = (a, b); out.push(c); } Ok(())
}
/// The three files of numbers in the shared archive, compared with what the distribution's own rules make of them.
fn rules(d: &Dist, s: &Sides, out: &mut Vec<Change>) -> Res<()> {
    for x in &d.items { let mut c = Change::new(Kind::Rule, format!("New item: {}", x.name), vec![("Race/Common.szs".into(), format!("own item/{}", x.name))]); (c.before, c.after) = ("not in the game".into(), x.effects.iter().filter_map(|e| crate::items::ACTS.iter().find(|a| a.0 == e.act)).map(|a| a.1).collect::<Vec<_>>().join(", ")); out.push(c); }
    let at = "Race/Common.szs"; if d.rules.is_empty() && !s.new.contains_key(at) { return Ok(()); } let a = s.archive(at, false)?; let mut b = s.archive(at, true)?; if !d.rules.is_empty() { crate::rules::apply(&mut b, &d.rules)?; }
    for (k, name, before, after) in numbers(&a, &b) { let mut c = Change::new(Kind::Rule, name, vec![(at.into(), k)]); (c.before, c.after) = (before, after); out.push(c); } Ok(())
}
fn round(v: f32) -> String { let s = format!("{v:.4}"); s.trim_end_matches('0').trim_end_matches('.').to_owned() }
/// Numbers that differ: the key as the rules name it, what it is, before, after.
fn numbers(a: &Archive, b: &Archive) -> Vec<(String, String, String, String)> {
    let mut out = vec![];
    for (f, t, names) in [("kartParam.bin", 'v', &VEHICLES[..]), ("driverParam.bin", 'c', &CHARACTERS.map(|c| c.0)[..])] { let (Some(x), Some(y)) = (a.get(f), b.get(f)) else { continue }; if x == y { continue; } for (i, n) in names.iter().enumerate() { for st in STATS { let (v, w) = (f32_at(x, i, st.0), f32_at(y, i, st.0)); if v != w { out.push((format!("{t}/{i}/{}", st.0), format!("{n}: {}", st.1), round(v), round(w))); } } } }
    if let (Some(x), Some(y)) = (a.get("kartCameraParam.bin"), b.get("kartCameraParam.bin")) && x != y { let l: Vec<usize> = (0..576.min(x.len()).min(y.len()) / 4 * 4).step_by(4).filter(|o| x[*o..*o + 4] != y[*o..*o + 4]).collect(); if l.len() > 24 { out.push(("k".into(), "Camera behind the kart".into(), "the game's own".into(), format!("{} numbers changed", l.len()))); } else { for o in l { out.push((format!("k/{o}"), crate::rules::camera_name(o).unwrap_or_default(), round(crate::rules::float_at(x, o)), round(crate::rules::float_at(y, o)))); } } }
    if let (Some(x), Some(y)) = (a.get("minigame.kmg"), b.get("minigame.kmg")) && x != y { let l: Vec<usize> = (0x10..x.len().min(y.len())).step_by(2).filter(|o| x[*o..*o + 2] != y[*o..*o + 2]).collect(); for t in crate::rules::BATTLE { let own: Vec<usize> = l.iter().copied().filter(|o| (t.0..t.0 + 220).contains(o)).collect(); let same = |b: &[u8]| own.iter().all(|o| i16_at(b, *o) == i16_at(b, own[0])); if own.len() == 110 && same(y) { out.push((format!("b/{}", t.0), t.1.into(), if same(x) { round(i16_at(x, t.0)) } else { "different for each arena".into() }, round(i16_at(y, t.0)))); } else { for o in own { out.push((format!("b/{o}"), battle_name(o).unwrap_or_default(), round(i16_at(x, o)), round(i16_at(y, o)))); } } } for p in crate::rules::POINTS { if l.contains(&p.0) { out.push((format!("b/{}", p.0), p.1.into(), round(i16_at(x, p.0)), round(i16_at(y, p.0)))); } } }
    if let (Some(x), Some(y)) = (a.get("ItemSlot.bin").and_then(slots), b.get("ItemSlot.bin").and_then(slots)) { for (t, (x, y)) in x.iter().zip(&y).enumerate() { for (i, (x, y)) in x.iter().zip(y).enumerate() { if x != y && let Some(n) = ITEMS.get(i) { let l = |v: &Vec<u8>| v.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" "); out.push((format!("i/{t}/{i}"), format!("{n}, {}", ["Grand Prix, players", "Grand Prix, computers", "VS, players", "VS, computers", "online"].get(t).unwrap_or(&"battle")), l(x), l(y))); } } } }
    out
}
/// Rules that make the same numbers out of the game's own, if there are any that do so exactly.
pub fn rules_back(a: &Archive, b: &Archive) -> Option<BTreeMap<String, f32>> {
    let mut r = BTreeMap::new(); for (f, t, n) in [("kartParam.bin", 'v', 36), ("driverParam.bin", 'c', 24)] { let (x, y) = (a.get(f)?, b.get(f)?); if x == y { continue; } for i in 0..n { for o in (0..0x18C).step_by(4) { let (v, w) = (f32_at(x, i, o), f32_at(y, i, o)); if v.to_bits() != w.to_bits() { r.insert(format!("{t}/{i}/{o}"), w); } } } }
    let (x, y) = (slots(a.get("ItemSlot.bin")?)?, slots(b.get("ItemSlot.bin")?)?); for (t, (x, y)) in x.iter().zip(&y).enumerate() { for (i, (x, y)) in x.iter().zip(y).enumerate() { for (k, (v, w)) in x.iter().zip(y).enumerate() { if v != w { r.insert(format!("i/{t}/{i}/{k}"), *w as f32); } } } }
    if let (Some(x), Some(y)) = (a.get("kartCameraParam.bin"), b.get("kartCameraParam.bin")) { for o in (0..576.min(x.len()).min(y.len()) / 4 * 4).step_by(4) { if x[o..o + 4] != y[o..o + 4] { r.insert(format!("k/{o}"), crate::rules::float_at(y, o)); } } }
    if let (Some(x), Some(y)) = (a.get("minigame.kmg"), b.get("minigame.kmg")) { for o in (0x10..x.len().min(y.len())).step_by(2) { if x[o..o + 2] != y[o..o + 2] && battle_name(o).is_some() { r.insert(format!("b/{o}"), i16_at(y, o)); } } }
    let mut c = a.clone(); crate::rules::apply(&mut c, &r).ok()?; ["kartParam.bin", "driverParam.bin", "ItemSlot.bin", "minigame.kmg", "kartCameraParam.bin"].iter().all(|f| c.get(f) == b.get(f)).then_some(r)
}

// ---- pictures of both sides
/// A model as it looks from the front and a little above. What the game only fades in while racing is shown solid.
fn portrait(r: &mut Renderer, l: Vec<Model>, w: u32, h: u32, yaw: f32) -> Res<image::RgbaImage> {
    let solid = || { let mut l = l.clone(); for m in &mut l { for x in &mut m.materials { for c in x.reg.iter_mut().chain(&mut x.konst) { c[3] = 255; } } } l };
    let i = stand(r, l.clone(), w, h, yaw)?; if i.pixels().all(|p| p == i.get_pixel(0, 0)) { stand(r, solid(), w, h, yaw) } else { Ok(i) }
}
fn stand(r: &mut Renderer, l: Vec<Model>, w: u32, h: u32, yaw: f32) -> Res<image::RgbaImage> {
    let l: Vec<Arc<Model>> = l.into_iter().filter(|m| m.materials.iter().any(|x| !x.name.contains("shadow")) && !m.name.contains("shadow") && !m.name.contains("_lod") && !m.verts.is_empty()).map(|mut m| { m.hold(); Arc::new(m) }).collect(); if l.is_empty() { return Err("There's nothing to see in it.".into()); }
    let (lo, hi) = l.iter().map(|m| (m.min, m.max)).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |a, m| (a.0.min(m.0), a.1.max(m.1))); r.clear(); let items: Vec<Item> = l.into_iter().map(|m| Item { model: r.add(m), at: vec![Inst { m: Mat4::IDENTITY, mark: [0.; 4] }], sky: false }).collect();
    let dir = -vec3(yaw.sin(), 0.25, yaw.cos()).normalize(); let big = (hi - lo).length().max(1.); crate::library::look_on(r, &items, &[], &[], (lo + hi) / 2. - dir * big * 1.25, dir, 0.75, w, h, [0.16, 0.17, 0.2, 1.])
}
fn flat(i: &Image, w: u32, h: u32) -> image::RgbaImage {
    let i = image::RgbaImage::from_raw(i.w, i.h, i.rgba.clone()).unwrap_or_else(|| image::RgbaImage::new(1, 1)); let k = (w as f32 / i.width() as f32).min(h as f32 / i.height() as f32).min(4.); let (iw, ih) = (((i.width() as f32 * k) as u32).max(1), ((i.height() as f32 * k) as u32).max(1)); let i = image::imageops::resize(&i, iw, ih, if k > 1.5 { image::imageops::FilterType::Nearest } else { image::imageops::FilterType::Triangle });
    let mut o = image::RgbaImage::from_fn(w, h, |x, y| if (x / 12 + y / 12) % 2 == 0 { image::Rgba([44, 46, 51, 255]) } else { image::Rgba([56, 58, 64, 255]) }); image::imageops::overlay(&mut o, &i, ((w - iw) / 2) as i64, ((h - ih) / 2) as i64); o
}
/// Which part of a character's or vehicle's change shows it best.
fn best(c: &Change) -> (String, String) { if c.kind == Kind::Character && let Some(p) = c.places.iter().find(|p| p.0 == "Scene/Model/Driver.szs" && !p.1.contains("_menu")) { return p.clone(); } c.places.first().cloned().unwrap_or_default() }
/// How one side of a change looks. An error says why there's nothing to see.
pub fn picture(c: &Change, s: &Sides, after: bool, r: &mut Renderer, w: u32, h: u32, yaw: f32) -> Res<image::RgbaImage> {
    let (at, part) = best(c);
    match c.kind {
        Kind::Character | Kind::Vehicle | Kind::Item => { let a = s.archive(&at, after)?; let b = Brres::parse(a.get(&part).ok_or("It isn't in the game's own file: this is new.")?)?; portrait(r, crate::files::models(&a, &b, &part).into_iter().filter_map(Result::ok).collect(), w, h, yaw) }
        Kind::Course => { let c = crate::course::Course::open(&s.path(&at, after))?; crate::library::picture(r, &c, w, h) }
        Kind::Picture => { let a = s.archive(&at, after)?; Ok(flat(&tpl::get(a.get(&part).ok_or("The game has no such picture: this is new.")?, 0)?, w, h)) }
        Kind::Letters => { let a = s.archive(&at, after)?; let f = Font::parse(a.get(&part).ok_or("New letters")?)?; Ok(flat(&sample(&f), w, h)) }
        Kind::Screen => { let m = Menu::open(&|a: &str| s.path(a, after), &at)?; let i = if part.ends_with(".brctr") { m.draw_control(&part, None, &Look { around: false, ..Default::default() }, 1.)?.0 } else { m.draw_layout(&part, &m.layout(&part)?, None, 1.).0 }; Ok(flat(&i, w, h)) }
        Kind::Video => { let m = Movie::parse(s.read(&at, after)?)?; let i = m.picture(m.len() / 3)?; Ok(flat(&i, w, h)) }
        _ => Err("Nothing to see".into()),
    }
}
/// A few letters of a font side by side.
fn sample(f: &Font) -> Image {
    let l: Vec<_> = "ABCabc123!0456789".chars().filter_map(|c| f.glyph(c)).take(12).collect(); let (w, h) = (l.iter().map(|g| g.image.w + 4).sum::<u32>().max(8), l.iter().map(|g| g.image.h).max().unwrap_or(8).max(8)); let mut o = Image { w, h, rgba: vec![0; (w * h * 4) as usize] }; let mut x = 0;
    for g in l { for y in 0..g.image.h { for k in 0..g.image.w { let (a, b) = (((y * g.image.w + k) * 4) as usize, ((y * w + x + k) * 4) as usize); let p: [u8; 4] = g.image.rgba[a..a + 4].try_into().unwrap(); o.rgba[b..b + 4].copy_from_slice(&p); } } x += g.image.w + 4; } o
}
/// Both sides of a song, sound or video's sound.
pub fn sound(c: &Change, s: &Sides, d: &Dist, after: bool) -> Res<mkw_audio::Sound> {
    let (at, part) = c.places.first().ok_or("Nothing to hear")?; match c.kind {
        Kind::Song => mkw_audio::Sound::open(&s.path(at, after)),
        Kind::Sound if part.starts_with('=') => return Err("This change is a number, not a recording.".into()),
        Kind::Sound => { if after && let Some(p) = d.effects.get(part) { return mkw_audio::Sound::open(p); } let b = Brsar::parse(s.read(at, after)?)?; let id = part.split_once('/').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).ok_or("No such recording")?; let (w, data) = b.decode(id)?; Ok(mkw_audio::Sound { rate: w.rate, loop_start: w.loops, data }) }
        Kind::Video => { let m = Movie::parse(s.read(at, after)?)?; let data = m.sound(); if data.is_empty() { return Err("This video has no sound.".into()); } Ok(mkw_audio::Sound { rate: m.rate, loop_start: None, data }) }
        _ => Err("Nothing to hear".into()) }
}

// ---- going back
/// The files that bring the game's own back in place of these changes; `None` for a file that isn't needed any more. The second list are changes kept in the distribution itself.
pub type Undone = Vec<(String, Option<Vec<u8>>)>;
pub fn restore(l: &[Change], d: &mut Dist, game: &Path) -> Res<Undone> {
    let s = Sides::of(d, game); let mut by: BTreeMap<String, BTreeSet<String>> = BTreeMap::new(); let mut whole = BTreeSet::new();
    for c in l { for (at, part) in &c.places { match c.kind {
        Kind::Song => { let n = at.rsplit('/').next().unwrap(); d.songs.retain(|k, _| !k.eq_ignore_ascii_case(n)); whole.insert(at.clone()); } Kind::Sound => { d.effects.remove(part); if let Some((n, k)) = part.strip_prefix('=').and_then(|p| p.split_once('/')) && let Some(m) = d.sound_values.get_mut(n) { m.remove(k); if m.is_empty() { d.sound_values.remove(n); } } by.entry(at.clone()).or_default().insert(part.clone()); }
        Kind::Text => { let only = dist::word_of(part).and_then(|w| w.2); d.words.remove(part); if only.is_none() { d.words.remove(&format!("{part}@{}", s.tongue())); } for f in s.new.keys().filter(|f| dist::tongue_of(f).is_some_and(|c| only.is_none_or(|o| o == c))) { by.entry(f.clone()).or_default().insert(part.clone()); } }
        Kind::Rule if part.starts_with("own item/") => { let n = &part[9..]; d.items.retain(|i| i.name != n); }
        Kind::Rule => { let table = part.strip_prefix("b/").and_then(|o| o.parse::<usize>().ok()).filter(|o| (0..110).all(|i| d.rules.contains_key(&format!("b/{}", o + i * 2)))); d.rules.retain(|k, _| k != part && !k.starts_with(&format!("{part}/")) && !table.is_some_and(|t| k.strip_prefix("b/").and_then(|o| o.parse::<usize>().ok()).is_some_and(|o| (t..t + 220).contains(&o))) && !(k == "all" && part.starts_with('v'))); by.entry(at.clone()).or_default().insert(["kartParam.bin", "driverParam.bin", "ItemSlot.bin", "minigame.kmg", "kartCameraParam.bin"][match part.as_bytes().first() { Some(b'v') => 0, Some(b'c') => 1, Some(b'b') => 3, Some(b'k') => 4, _ => 2 }].into()); }
        Kind::Code | Kind::Colour => { for k in part.split(',') { d.code.remove(k); } } _ if part.is_empty() => { whole.insert(at.clone()); }
        Kind::Screen if part.ends_with(".brctr") => { by.entry(at.clone()).or_default().insert(part.clone()); if let Ok(a) = s.archive(at, true) && let Some(k) = a.get(part).and_then(|b| mkw_models::layout::Control::parse(b).ok()) { let dir = part.split('/').next().unwrap_or(""); let e = by.get_mut(at).unwrap(); let lay = format!("{dir}/blyt/{}.brlyt", k.layout); for g in &k.moves { for m in &g.list { e.insert(format!("{dir}/anim/{}", m.1)); } }
            // a layout that belongs to the game brings its pictures and movements along
            if let Some(x) = s.archive(at, false).ok().and_then(|a| mkw_models::layout::Layout::parse(a.get(&lay)?).ok()) { for p in &x.pics { e.insert(format!("{dir}/timg/{p}")); } } e.insert(lay); let e = e.clone(); if s.new.contains_key(&tongue(at, s.tongue())) { by.entry(tongue(at, s.tongue())).or_default().extend(e); } } }
        _ => { by.entry(at.clone()).or_default().insert(part.clone()); } } } }
    let mut out: Undone = whole.into_iter().filter(|w| s.new.contains_key(w)).map(|w| { let b = if from_mod(d, &s, &w) { std::fs::read(s.game.join(&w)).ok() } else { None }; (w, b) }).collect();
    let made: Vec<Res<Option<(String, Option<Vec<u8>>)>>> = by.into_par_iter().filter(|(at, _)| s.new.contains_key(at)).map(|(at, parts)| {
        if at.ends_with(".brsar") { let old = Brsar::parse(s.read(&at, false)?)?; let mut new = Brsar::parse(s.read(&at, true)?)?; for p in parts { if let Some((n, k)) = p.strip_prefix('=').and_then(|p| p.split_once('/')) { let f = |b: &Brsar| b.effects.iter().find(|e| e.name == n).cloned(); if let (Some(o), Some(e)) = (f(&old), f(&new)) && let Some(x) = old.value(&o, k) { new.set_value(&e, k, x)?; } } else if let Some((a, b)) = p.split_once('/') && let (Ok(a), Ok(b)) = (a.parse(), b.parse()) { new.copy_from(&old, (a, b))?; } } return Ok(Some((at, (new.data != old.data).then_some(new.data)))); }
        let old = s.archive(&at, false)?; let mut new = s.archive(&at, true)?;
        for p in parts { if let Some((f, id, _)) = dist::word_of(&p).filter(|_| dist::tongue_of(&at).is_some() && !p.contains('.')) { let path = format!("message/{f}.bmg"); if let (Some(o), Some(n)) = (old.get(&path).and_then(|b| Bmg::parse(b).ok()), new.get(&path).and_then(|b| Bmg::parse(b).ok())) { let mut n = n; if let Some(t) = o.get(id) { n.set(id, t); let same = words_differ(&o, &n).is_empty() && n.list.len() == o.list.len(); new.set(&path, if same { old.get(&path).unwrap().to_vec() } else { n.write() }); } } continue; }
            match old.get(&p) { Some(b) => { let b = b.to_vec(); new.set(&p, b); } None => new.entries.retain(|e| !e.path.eq_ignore_ascii_case(&p)) } }
        let same = { let l = |a: &Archive| a.entries.iter().filter_map(|e| Some((e.path.to_lowercase(), e.data.clone()?))).collect::<BTreeMap<_, _>>(); l(&old) == l(&new) };
        if same && !from_mod(d, &s, &at) { return Ok(Some((at, None))); } let b = if same { s.read(&at, false)? } else { yaz0_pack(&new.write(), 32) }; Ok(Some((at, Some(b))))
    }).collect();
    for m in made { if let Some(x) = m? { out.push(x); } } Ok(out)
}
fn from_mod(d: &Dist, s: &Sides, at: &str) -> bool { let disc = BTreeMap::from([(at.to_lowercase(), at.to_owned())]); _ = s; d.mods.iter().filter(|m| !m.off).any(|m| !dist::mod_files(&m.folder, &disc).is_empty()) }
#[cfg(test)]
mod tests {
    use super::*;
    /// A change of each kind, and the way back. Needs the game's own files.
    #[test] fn what_is_changed_is_found_and_can_be_put_back() {
        let game = crate::settings::Settings::load().game; if !game.join("files/Race/Common.szs").is_file() { return; } let own = std::env::temp_dir().join(format!("mkw-compare-{}", std::process::id())); let s = Sides { game: game.join("files"), new: BTreeMap::new() };
        let put = |at: &str, b: &[u8]| { let p = own.join(at); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, b).unwrap(); };
        let mut a = s.archive("Race/Common.szs", false).unwrap(); let banana = a.get("bomb.brres").unwrap().to_vec(); a.set("banana.brres", banana); put("Race/Common.szs", &yaz0_pack(&a.write(), 2));
        let at = "sound/revo_kart.brsar"; let mut b = Brsar::parse(s.read(at, false).unwrap()).unwrap(); let id = crate::effects::read(&s.path(at, false)).unwrap().1.iter().flat_map(|f| f.plays.clone()).find(|p| b.fits(p.0).is_ok_and(|n| n > 2000)).unwrap().0; b.replace(id, 16000, &[[900, 900]; 1000]).unwrap(); let e = b.effects.iter().find(|e| e.name == "SE_ITM_KAME_R_MOVE").unwrap().clone(); b.set_value(&e, "volume", 33.).unwrap(); put(at, &b.data);
        let mut d = Dist { own: own.clone(), rules: BTreeMap::from([(format!("v/3/{}", STATS[0].0), 77.)]), ..Default::default() }; d.words.insert("Common/7D1".into(), "Somebody".into()); d.sound_values.entry("STRM_O_OPTION".into()).or_default().insert("volume".into(), 11.); d.code.insert(dist::code_key(dist::COLOURS + 24), 0x0011_0022);
        let l = all(&d, &game, &Default::default()).unwrap(); let kinds: Vec<Kind> = l.iter().map(|c| c.kind).collect(); assert_eq!(kinds, [Kind::Item, Kind::Text, Kind::Sound, Kind::Sound, Kind::Sound, Kind::Rule, Kind::Colour], "{l:#?}");
        for (at, b) in restore(&l, &mut d, &game).unwrap() { assert!(b.is_none(), "{at} should not be needed any more"); std::fs::remove_file(own.join(at)).unwrap(); } assert!(all(&d, &game, &Default::default()).unwrap().is_empty()); std::fs::remove_dir_all(&own).unwrap();
    }
}
