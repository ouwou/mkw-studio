//! Finished mods made with Pulsar or LE-CODE: their cups, tracks, names, songs and cup pictures, changed right in the mod's own files.
//! Whatever a save replaces is kept beside the mod's folder, and one step brings it all back.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use mkw_formats::{archive::{Archive, unpack}, bmg::{Bmg, plain}, lecode::{self, Lecode}, pulsar::{self, Config, crc32}};
use mkw_models::{tex::Image, tpl};
use rayon::prelude::*;

use crate::dist::Progress;
use crate::vfs::write_safely;

type Res<T> = Result<T, String>;
/// The number of every course's song in the game, in the order of the courses.
pub const SONGS: [u8; 32] = [0x7D, 0x77, 0x79, 0x8B, 0x7B, 0x7F, 0x81, 0x83, 0x75, 0x87, 0x8D, 0x8F, 0x91, 0x93, 0x89, 0x85, 0xA5, 0xA7, 0xA9, 0xAB, 0xAD, 0xB1, 0xB3, 0xAF, 0x99, 0x97, 0x9F, 0x9D, 0xA3, 0xA1, 0x9B, 0x95];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub name: String, pub by: String,
    /// The course whose rules it follows, and the one whose song it has. No song: one of the mod's own.
    pub slot: u8, pub music: Option<u8>,
    /// Another track file that takes its place, and another song.
    pub file: Option<PathBuf>, pub song: Option<PathBuf>,
    /// Which one it was in the mod.
    pub was: Option<usize>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Icon { /** The mod's own, by its cup's old place. */ Old(usize), New(PathBuf), /** The first track's picture. */ #[default] Made }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cup { pub name: String, pub icon: Icon, pub tracks: Vec<Track> }
#[derive(Clone)]
enum Kind { Pulsar(Config), Lecode { file: Lecode, all: Vec<PathBuf>, names: Vec<PathBuf> } }
#[derive(Clone)]
pub struct Mod { pub root: PathBuf, pub name: String, pub cups: Vec<Cup>, /** As they are in the files. */ old: Vec<Cup>, kind: Kind, courses: PathBuf }
pub struct Done { pub added: usize, pub moved: usize, pub removed: usize, pub kept_in: PathBuf, pub notes: Vec<String> }

fn why(p: &Path) -> impl Fn(std::io::Error) -> String + '_ { move |e| format!("{}: {e}", p.display()) }
fn files(d: &Path) -> Vec<PathBuf> { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect() }
fn file_name(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }
/// The first folder in or around this one with a mod's settings in it.
fn look(at: &Path) -> Option<(PathBuf, bool)> {
    fn walk(d: &Path, deep: usize) -> Option<(PathBuf, bool)> {
        if d.join("Binaries/Config.pul").is_file() { return Some((d.into(), true)); }
        if d.join("Race/Course").is_dir() && !lecodes(d).is_empty() { return Some((d.into(), false)); }
        if deep == 0 { return None; } std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).find_map(|p| walk(&p, deep - 1))
    }
    let at = if at.is_file() { at.parent()? } else { at }; walk(at, 2).or_else(|| at.ancestors().skip(1).take(3).find_map(|p| walk(p, 0)))
}
fn lecodes(d: &Path) -> Vec<PathBuf> {
    fn walk(d: &Path, deep: usize, out: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); let n = file_name(&p).to_lowercase(); if p.is_dir() { if deep > 0 { walk(&p, deep - 1, out); } } else if n.starts_with("lecode-") && n.ends_with(".bin") { out.push(p); } } }
    let mut l = files(d).into_iter().filter(|p| { let n = file_name(p).to_lowercase(); n.starts_with("lecode-") && n.ends_with(".bin") }).collect(); walk(&d.join("rel"), 3, &mut l); l.sort(); l
}
/// A mod of either kind in this folder?
pub fn is(at: &Path) -> bool { look(at).is_some() }
const TRACK: u32 = 0x7000; const CUP: u32 = 0x6800;

impl Mod {
    pub fn open(at: &Path) -> Res<Self> {
        let (root, pulsar) = look(at).ok_or_else(|| format!("{} has no mod made with Pulsar or LE-CODE in it: there's no Config.pul and no lecode file.", at.display()))?; let name = file_name(&root);
        if pulsar {
            let p = root.join("Binaries/Config.pul"); let c = Config::parse(&std::fs::read(&p).map_err(why(&p))?)?; let courses = root.join("Tracks");
            let cups: Vec<Cup> = c.cups.iter().enumerate().map(|(i, x)| Cup { name: x.name.clone(), icon: Icon::Old(i), tracks: x.tracks.iter().enumerate().map(|(k, t)| Track { name: t.name.clone(), by: t.by.clone(), slot: t.slot, music: Some(t.music), was: Some(i * 4 + k), ..Default::default() }).collect() }).collect();
            return Ok(Self { root, name, old: cups.clone(), cups, kind: Kind::Pulsar(c), courses });
        }
        let all = lecodes(&root); let f = &all[0]; let l = Lecode::parse(&std::fs::read(f).map_err(why(f))?)?; let courses = root.join("Race/Course");
        let names: Vec<PathBuf> = files(&root.join("Scene/UI")).into_iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("szs"))).collect();
        let names: Vec<(PathBuf, Bmg)> = names.into_par_iter().filter_map(|p| { let a = Archive::parse(&std::fs::read(&p).ok()?).ok()?; let b = Bmg::parse(a.get("message/Common.bmg")?).ok()?; b.list.iter().any(|m| (TRACK..TRACK + 0x1000).contains(&m.id)).then_some((p, b)) }).collect();
        let words = names.iter().min_by_key(|x| !file_name(&x.0).contains("_U")).map(|x| &x.1); let ids: HashMap<u32, &str> = words.iter().flat_map(|w| &w.list).filter_map(|m| Some((m.id, m.text.as_deref()?))).collect(); let word = |id: u32| ids.get(&id).map(|s| s.to_string());
        let cups: Vec<Cup> = l.cups().iter().enumerate().map(|(i, r)| Cup { name: word(CUP + i as u32).unwrap_or_else(|| format!("Cup {}", i + 1)), icon: Icon::Old(i), tracks: r.iter().map(|t| { let x = l.track(*t as usize); Track { name: word(TRACK + t).unwrap_or_else(|| format!("Track {t:03X}")), slot: x.slot, music: song_of(x.music), was: Some(*t as usize), ..Default::default() } }).collect() }).collect();
        Ok(Self { root, name, old: cups.clone(), cups, courses, kind: Kind::Lecode { file: l, all, names: names.into_iter().map(|x| x.0).collect() } })
    }
    pub fn what(&self) -> &'static str { if matches!(self.kind, Kind::Pulsar(_)) { "Pulsar" } else { "LE-CODE" } }
    /// Do its tracks name who made them, and can they have songs of their own?
    pub fn has_authors(&self) -> bool { matches!(self.kind, Kind::Pulsar(_)) }
    /// How many other versions of a track there are, one of which the game picks by chance.
    pub fn others(&self, t: &Track) -> usize { let Some(k) = t.was else { return 0 }; match &self.kind { Kind::Pulsar(c) => c.tracks().nth(k).map_or(0, |t| t.variants.len()), Kind::Lecode { file, .. } => file.others(k).len() } }
    /// Where a track's file is now.
    pub fn file(&self, t: &Track) -> Option<PathBuf> { if t.file.is_some() { return t.file.clone(); } let k = t.was?; let n = if self.has_authors() { k.to_string() } else { format!("{k:03x}") }; Some(["szs", "wbz", "wu8", "wlz"].iter().map(|e| self.courses.join(format!("{n}.{e}"))).find(|p| p.is_file()).unwrap_or_else(|| self.courses.join(format!("{n}.szs")))) }
    /// The song of its own that a track has: the one just chosen, or the one in the mod.
    pub fn song(&self, t: &Track) -> Option<PathBuf> { if t.song.is_some() { return t.song.clone(); } let Kind::Pulsar(c) = &self.kind else { return None }; let k = t.was?; let old = c.tracks().nth(k)?; let d = self.root.join("CTBRSTM"); [format!("{}_n.brstm", plain(&old.name)), format!("{k}_n.brstm")].iter().map(|n| d.join(n)).find(|p| p.is_file()) }
    pub fn most_cups(&self) -> usize { match &self.kind { Kind::Pulsar(_) => 0x400, Kind::Lecode { file, .. } => file.most_cups() } }
    pub fn icon(&self, i: &Icon) -> Option<Image> {
        match i {
            Icon::New(p) => from_file(p).ok(), Icon::Made => None,
            Icon::Old(k) => match &self.kind {
                Kind::Pulsar(_) => { let a = self.icons()?; tpl::get(a.get(&format!("button/timg/icon_{k:03}.tpl"))?, 0).ok() }
                Kind::Lecode { .. } => { let a = self.icons()?; let i = tpl::get(a.get("button/timg/ct_icons.tpl")?, 0).ok()?; let (w, at) = (i.w as usize, (*k + 2) * i.w as usize); Some(Image { w: i.w, h: i.w, rgba: i.rgba.get(at * w * 4..(at + w) * w * 4)?.to_vec() }) }
            }
        }
    }
    /// The pictures of all cups, for showing them.
    pub fn all_icons(&self) -> Vec<Option<Image>> {
        let n = self.cups.iter().filter_map(|c| if let Icon::Old(k) = c.icon { Some(k + 1) } else { None }).max().unwrap_or(0); let Some(a) = self.icons() else { return vec![None; n] };
        if self.has_authors() { return (0..n).into_par_iter().map(|k| tpl::get(a.get(&format!("button/timg/icon_{k:03}.tpl"))?, 0).ok()).collect(); }
        let Some(i) = a.get("button/timg/ct_icons.tpl").and_then(|b| tpl::get(b, 0).ok()) else { return vec![None; n] }; let one = (i.w * i.w * 4) as usize; (0..n).map(|k| Some(Image { w: i.w, h: i.w, rgba: i.rgba.get((k + 2) * one..(k + 3) * one)?.to_vec() })).collect()
    }
    /// The archive with the cups' pictures. Kept, because it's large and every cup asks.
    fn icons(&self) -> Option<std::sync::Arc<Archive>> {
        type Kept = Option<(PathBuf, std::time::SystemTime, std::sync::Arc<Archive>)>; static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(None);
        let p = self.root.join(if self.has_authors() { "Assets/UIAssets.szs" } else { "Scene/UI/MenuSingle.szs" }); let t = p.metadata().ok()?.modified().ok()?; let mut k = KEPT.lock().ok()?; if let Some(x) = k.as_ref().filter(|x| x.0 == p && x.1 == t) { return Some(x.2.clone()); } let a = std::sync::Arc::new(Archive::parse(&std::fs::read(&p).ok()?).ok()?); *k = Some((p, t, a.clone())); Some(a)
    }
    /// What keeps the cups from being saved, if anything.
    pub fn wrong(&self) -> Option<String> {
        if self.cups.is_empty() { return Some("The mod needs at least one cup.".into()); } if self.cups.len() > self.most_cups() { return Some(format!("This kind of mod can have {} cups at most.", self.most_cups())); }
        self.cups.iter().find(|c| c.tracks.len() != 4).map(|c| format!("{} has {} tracks. In this kind of mod every cup has exactly four.", plain(&c.name), c.tracks.len()))
    }
    /// Writes the cups into the mod. `pics` finds the picture of a track, for cups without a picture of their own.
    pub fn save(&self, pics: &dyn Fn(&Path) -> Option<Image>, p: &Progress) -> Res<Done> {
        if let Some(e) = self.wrong() { return Err(e); } let say = |s: &str| *p.what.lock().unwrap() = s.into(); say("Checking the new tracks");
        let new: HashMap<PathBuf, Vec<u8>> = self.cups.iter().flat_map(|c| &c.tracks).filter_map(|t| t.file.clone()).collect::<HashSet<_>>().into_par_iter().map(|f| { let b = std::fs::read(&f).map_err(why(&f))?; Archive::parse(&b).ok().filter(|a| a.get("course.kmp").is_some()).ok_or_else(|| format!("{} isn't a track.", f.display()))?; Ok((f, b)) }).collect::<Res<_>>()?;
        let songs: HashMap<PathBuf, Vec<u8>> = self.cups.iter().flat_map(|c| &c.tracks).filter_map(|t| t.song.clone()).collect::<HashSet<_>>().into_par_iter().map(|f| Ok((f.clone(), crate::dist::song(&f)?))).collect::<Res<_>>()?;
        let mut plan = Plan::default(); say("Working out what changes");
        match &self.kind { Kind::Pulsar(c) => self.plan_pulsar(c, new, songs, pics, &mut plan)?, Kind::Lecode { file, all, names } => self.plan_lecode(file, all, names, new, pics, &mut plan)? }
        say("Writing"); let kept_in = plan.run(&self.root)?; Ok(Done { added: plan.added, moved: plan.moves.len(), removed: plan.gone.len(), kept_in, notes: plan.notes })
    }
    fn plan_pulsar(&self, c: &Config, new: HashMap<PathBuf, Vec<u8>>, songs: HashMap<PathBuf, Vec<u8>>, pics: &dyn Fn(&Path) -> Option<Image>, plan: &mut Plan) -> Res<()> {
        let old: Vec<&pulsar::Track> = c.tracks().collect(); let now: Vec<&Track> = self.cups.iter().flat_map(|c| &c.tracks).collect(); let place: HashMap<usize, usize> = now.iter().enumerate().filter_map(|(k, t)| Some((t.was?, k))).collect(); let mut n = c.clone();
        for (dir, what) in [("Tracks", 0), ("CTBRSTM", 1), ("Ghosts/Experts", 2)] {
            for f in files(&self.root.join(dir)) {
                let name = file_name(&f); let digits = name.bytes().take_while(u8::is_ascii_digit).count(); let (num, rest) = name.split_at(digits); if digits == 0 || !rest.starts_with(['.', '_']) { continue; }
                let Some(k) = num.parse::<usize>().ok().filter(|k| *k < old.len()) else { continue }; let other = rest[1..].starts_with(|c: char| c.is_ascii_digit()) && what < 2;
                let stays = place.get(&k).filter(|t| match what { 0 | 2 => now[**t].file.is_none() || other, _ => now[**t].song.is_none() || other });
                match stays { Some(t) if *t == k => {} Some(t) => plan.moves.push((f, self.root.join(dir).join(format!("{t}{rest}")))), None => { if what == 2 && let Some(m) = ["_150.", "_200.", "_150F.", "_200F."].iter().position(|m| rest.starts_with(m)) { n.trophies[m] = n.trophies[m].saturating_sub(1); } plan.gone.push(f); } }
            }
        }
        // tracks that were edited in the mod's folder since: the game knows them by their sum
        let when = self.root.join("Binaries/Config.pul").metadata().and_then(|m| m.modified()).map_err(why(&self.root))?; let edited: HashMap<usize, u32> = now.par_iter().enumerate().filter(|(_, t)| t.file.is_none()).filter_map(|(k, t)| { let f = self.file(t)?; if f.metadata().ok()?.modified().ok()? <= when { return None; } let c = crc32(&std::fs::read(&f).ok()?); (c != old[t.was?].crc).then_some((k, c)) }).collect();
        // songs can also be named like their track; such a file keeps playing only as long as the name stays
        let song = |n: &str, e: &str| self.root.join("CTBRSTM").join(format!("{}{e}.brstm", plain(n))); let mut left: HashMap<String, usize> = HashMap::new(); for t in &now { if let Some(k) = t.was && t.song.is_none() && plain(&t.name) == plain(&old[k].name) { *left.entry(plain(&t.name)).or_default() += 1; } }
        let mut taken = HashSet::new();
        for (k, o) in old.iter().enumerate() {
            let t = place.get(&k); let same = t.is_some_and(|t| now[*t].song.is_none() && plain(&now[*t].name) == plain(&o.name)); if same { continue; } let others = left.contains_key(&plain(&o.name));
            for e in ["_n", "_f"] { let f = song(&o.name, e); if !f.is_file() || plain(&o.name).contains(['/', '\\', ':']) { continue; } match t.filter(|t| now[**t].song.is_none()) { Some(t) => { let to = self.root.join("CTBRSTM").join(format!("{t}{e}.brstm")); if let Some(i) = plan.moves.iter().position(|m| m.1 == to) { let m = plan.moves.remove(i); plan.gone.push(m.0); } if others || taken.contains(&f) { plan.write.push((to, std::fs::read(&f).map_err(why(&f))?)); } else { taken.insert(f.clone()); plan.moves.push((f, to)); } } None if !others && taken.insert(f.clone()) => plan.gone.push(f), _ => {} } }
        }
        let mut rows = now.iter().enumerate().map(|(k, t)| {
            let mut x = t.was.map(|w| old[w].clone()).unwrap_or_default(); (x.name, x.by, x.slot) = (t.name.clone(), t.by.clone(), t.slot); if let Some(m) = t.music { x.music = m; }
            if let Some(c) = edited.get(&k) { x.crc = *c; plan.folders.push(self.root.join(format!("Ghosts/{c:08x}"))); }
            if let Some(f) = &t.file { let b = &new[f]; let b = as_szs(b); x.crc = crc32(&b); x.line = format!("{}||||", f.file_stem().unwrap_or_default().to_string_lossy().replace('|', "")); plan.write.push((self.courses.join(format!("{k}.szs")), b)); plan.folders.push(self.root.join(format!("Ghosts/{:08x}", x.crc))); plan.added += 1; }
            if let Some(s) = &t.song { plan.write.push((self.root.join(format!("CTBRSTM/{k}_n.brstm")), songs[s].clone())); } x
        }).collect::<Vec<_>>().into_iter();
        n.cups = self.cups.iter().map(|x| pulsar::Cup { name: x.name.clone(), icon: match &x.icon { Icon::Old(i) => c.cups[*i].icon.clone(), Icon::New(p) => file_name(p), Icon::Made => String::new() }, tracks: rows.by_ref().take(4).collect() }).collect();
        // the cups' pictures, one file each
        let f = self.root.join("Assets/UIAssets.szs"); let same = self.cups.len() == c.cups.len() && self.cups.iter().enumerate().all(|(i, x)| x.icon == Icon::Old(i));
        if !same { if let Ok(b) = std::fs::read(&f) {
            let a = Archive::parse(&b)?; let at = |k: usize| format!("button/timg/icon_{k:03}.tpl"); let mut to = a.clone(); let sample = (0..c.cups.len()).find_map(|k| a.get(&at(k))).map(<[u8]>::to_vec); let mut count = 0;
            if let Some(s) = sample { for (k, x) in self.cups.iter().enumerate() { let b = match &x.icon { Icon::Old(o) => a.get(&at(*o)).map(<[u8]>::to_vec), i => Some(self.new_icon(i, x, &s, pics)?) }; to.set(&at(k), b.unwrap_or_else(|| s.clone())); count += 1; } for k in self.cups.len()..c.cups.len() { if a.get(&at(k)).is_some() { to.remove(&at(k)); } } n.set_icons(count); plan.write.push((f, to.write_szs())); } else { plan.notes.push("This mod uses Pulsar's own cup pictures, so they stay in their order.".into()); }
        } else { plan.notes.push("The file with the cups' pictures (Assets/UIAssets.szs) is missing, so they stay as they are.".into()); } }
        plan.write.push((self.root.join("Binaries/Config.pul"), n.write()?)); Ok(())
    }
    fn plan_lecode(&self, file: &Lecode, all: &[PathBuf], names: &[PathBuf], new: HashMap<PathBuf, Vec<u8>>, pics: &dyn Fn(&Path) -> Option<Image>, plan: &mut Plan) -> Res<()> {
        // every track keeps its number; new ones get the next free
        let mut next = file.track_count().max(0x44); let mut ids: Vec<usize> = vec![]; let mut used = HashSet::new();
        for t in self.cups.iter().flat_map(|c| &c.tracks) { ids.push(t.was.unwrap_or_else(|| { next += 1; next - 1 })); if let Some(w) = t.was { used.insert(w); } }
        if next > file.most_tracks() { return Err(format!("This mod has no room for more than {} tracks.", file.most_tracks())); }
        let belongs = |k: usize| -> Vec<PathBuf> { files(&self.courses).into_iter().filter(|f| { let n = file_name(f).to_lowercase(); n.strip_prefix(&format!("{k:03x}")).is_some_and(|r| r.starts_with(['.', '_'])) }).collect() };
        for (t, k) in self.cups.iter().flat_map(|c| &c.tracks).zip(&ids) { if let Some(f) = &t.file { plan.gone.extend(belongs(*k)); plan.write.push((self.courses.join(format!("{k:03x}.szs")), as_szs(&new[f]))); plan.added += 1; } }
        // what is in no cup any more goes, with the others picked by chance in its place
        let mut out: Vec<usize> = vec![]; for k in file.cups().into_iter().flatten().map(|k| k as usize).filter(|k| !used.contains(k)).collect::<std::collections::BTreeSet<_>>() { out.push(k); out.extend(file.others(k).into_iter().filter(|o| !used.contains(o))); } for k in &out { plan.gone.extend(belongs(*k)); }
        let rows: Vec<[u32; 4]> = ids.chunks(4).map(|c| std::array::from_fn(|i| c[i] as u32)).collect();
        for p in all {
            let mut l = Lecode::parse(&std::fs::read(p).map_err(why(p))?)?;
            for (t, k) in self.cups.iter().flat_map(|c| &c.tracks).zip(&ids) { let mut x = if t.was.is_some() { l.track(*k) } else { lecode::Track { slot: t.slot, music: SONGS[t.slot.min(31) as usize], flags: 0 } }; let o = self.old.iter().flat_map(|c| &c.tracks).find(|o| t.was.is_some() && o.was == t.was); if o.is_none_or(|o| o.slot != t.slot) { x.slot = t.slot; } if let Some(m) = t.music && o.is_none_or(|o| o.music != t.music) { x.music = SONGS[m.min(31) as usize]; } l.set_track(*k, x)?; }
            l.set_cups(&rows)?; for k in &out { let mut x = l.track(*k); x.flags = 0; l.set_track(*k, x)?; } plan.write.push((p.clone(), l.write()));
        }
        let mut words: BTreeMap<u32, String> = self.cups.iter().enumerate().map(|(i, c)| (CUP + i as u32, c.name.clone())).collect(); for (t, k) in self.cups.iter().flat_map(|c| &c.tracks).zip(&ids) { words.insert(TRACK + *k as u32, t.name.clone()); }
        // names that stay aren't touched: some menus leave a few out on purpose
        for (i, c) in self.old.iter().enumerate() { if words.get(&(CUP + i as u32)) == Some(&c.name) { words.remove(&(CUP + i as u32)); } for t in &c.tracks { let k = TRACK + t.was.unwrap_or(0) as u32; if words.get(&k) == Some(&t.name) { words.remove(&k); } } }
        let same = self.cups.len() == file.cup_count() && self.cups.iter().enumerate().all(|(i, x)| x.icon == Icon::Old(i));
        let pictures: Vec<PathBuf> = if same { vec![] } else { files(&self.root.join("Scene/UI")).into_iter().filter(|p| ["MenuSingle.szs", "MenuMulti.szs", "Channel.szs"].contains(&file_name(p).as_str())).collect() };
        let done: Vec<(PathBuf, Vec<u8>)> = names.par_iter().map(|p| { let mut a = Archive::parse(&std::fs::read(p).map_err(why(p))?)?; let mut b = Bmg::parse(a.get("message/Common.bmg").ok_or("Its texts are gone.")?)?; let before = b.clone(); for (k, v) in &words { b.set(*k, v); } if b == before { return Ok(None); } a.set("message/Common.bmg", b.write()); Ok(Some((p.clone(), a.write_szs()))) }).collect::<Res<Vec<_>>>()?.into_iter().flatten().collect(); plan.write.extend(done);
        for p in pictures {
            let mut a = Archive::parse(&std::fs::read(&p).map_err(why(&p))?)?; let mut any = false;
            for at in ["button/timg/ct_icons.tpl", "control/timg/ct_icons.tpl"] { let Some(b) = a.get(at).map(<[u8]>::to_vec) else { continue }; a.set(at, self.icon_strip(&b, pics)?); any = true; } if any { plan.write.push((p, a.write_szs())); }
        } Ok(())
    }
    /// One picture with all cups below each other. Two arrows come first.
    fn icon_strip(&self, b: &[u8], pics: &dyn Fn(&Path) -> Option<Image>) -> Res<Vec<u8>> {
        let n = |at: usize| b.get(at..at + 4).map(|x| u32::from_be_bytes(x.try_into().unwrap()) as usize).ok_or("The cups' pictures are damaged."); let h = n(n(8)?)?; let (tall, w, at) = (n(h)? >> 16, n(h)? & 0xFFFF, n(h + 8)?); let count = tall / w.max(1); if count < 3 || b.len() <= at { return Err("The cups' pictures are damaged.".into()); }
        let size = (b.len() - at) / count; let one = |k: usize| b.get(at + k * size..at + (k + 1) * size); let mut out = b[..at].to_vec(); let sample = tpl::make(&Image { w: w as u32, h: w as u32, rgba: vec![0; w * w * 4] }, n(h + 4)? as u32)?;
        out.extend(one(0).unwrap()); out.extend(one(1).unwrap()); for c in &self.cups { match &c.icon { Icon::Old(k) => out.extend(one(k + 2).or(one(2)).unwrap()), i => { let t = self.new_icon(i, c, &sample, pics)?; out.extend(t.get(0x40..0x40 + size).ok_or("The picture came out too small.")?); } } }
        let tall = (self.cups.len() + 2) * w; if tall > 0xFFFF { return Err("There are too many cups for the picture that shows them.".into()); } out[h..h + 2].copy_from_slice(&(tall as u16).to_be_bytes()); Ok(out)
    }
    /// A cup picture of the size and kind of the others.
    fn new_icon(&self, i: &Icon, c: &Cup, sample: &[u8], pics: &dyn Fn(&Path) -> Option<Image>) -> Res<Vec<u8>> {
        let s = tpl::get(sample, 0)?; let img = match i { Icon::New(p) => from_file(p)?, _ => badge(c.tracks.first().and_then(|t| self.file(t)).and_then(|f| pics(&f)), s.w) };
        let rgba = image::RgbaImage::from_raw(img.w, img.h, img.rgba).ok_or("The picture is damaged.")?; let k = (s.w as f32 / img.w as f32).min(s.h as f32 / img.h as f32); let (w, h) = (((img.w as f32 * k) as u32).max(1), ((img.h as f32 * k) as u32).max(1)); let small = image::imageops::resize(&rgba, w, h, image::imageops::FilterType::Lanczos3);
        let mut o = image::RgbaImage::new(s.w, s.h); image::imageops::overlay(&mut o, &small, ((s.w - w) / 2) as i64, ((s.h - h) / 2) as i64); tpl::make(&Image { w: s.w, h: s.h, rgba: o.into_raw() }, 14)
    }
    /// A distribution of the studio with the same cups. The tracks stay where they are.
    pub fn as_dist(&self) -> crate::dist::Dist {
        crate::dist::Dist { name: self.name.clone(), about: format!("Made from {}", self.name), cups: self.cups.iter().map(|c| crate::dist::Cup { name: plain(&c.name), tracks: c.tracks.iter().filter_map(|t| Some(crate::dist::Entry { file: self.file(t).filter(|f| f.is_file())?, name: plain(&t.name).trim_end_matches(" @").into(), by: plain(&t.by).lines().next().unwrap_or("").into(), slot: t.slot, music: self.song(t), ..Default::default() })).collect() }).filter(|c| !c.tracks.is_empty()).collect(), ..Default::default() }
    }
    /// A file for Dolphin that starts the mod itself, with the choices of its Riivolution list that bring it in.
    pub fn starter(&self, game: &Path, to: &Path) -> Res<()> {
        let card = self.root.parent().ok_or("The mod has no folder around it.")?; let own = format!("/{}/", self.name.to_lowercase());
        let lists: Vec<(usize, PathBuf, String)> = [card.join("riivolution"), card.join("Riivolution"), card.to_owned(), self.root.join("riivolution"), self.root.clone()].iter().flat_map(|d| files(d)).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml"))).filter_map(|p| { let s = std::fs::read_to_string(&p).ok()?; let n = s.to_lowercase().matches(&own).count(); (n > 0 && s.contains("<wiidisc")).then_some((n, p, s)) }).collect();
        let (_, xml, _) = lists.into_iter().max_by_key(|x| x.0).ok_or("There's no Riivolution list (.xml) for this mod beside its folder, so it can't be started from here.")?; list_starter(&xml, card, &self.name, game, to)
    }
    fn kept(&self) -> PathBuf { kept(&self.root) }
    /// Is there a save that can be taken back?
    pub fn can_go_back(&self) -> bool { last(&self.kept()).is_some() }
}
fn song_of(m: u8) -> Option<u8> { SONGS.iter().position(|s| *s == m).map(|i| i as u8) }
fn from_file(p: &Path) -> Res<Image> { let i = image::open(p).map_err(|e| format!("{}: {e}", p.display()))?.to_rgba8(); Ok(Image { w: i.width(), h: i.height(), rgba: i.into_raw() }) }
/// Pulsar and LE-CODE want plain tracks packed the usual way.
fn as_szs(b: &[u8]) -> Vec<u8> { if b.starts_with(b"Yaz0") && unpack(b).is_ok_and(|u| u.starts_with(&[0x55, 0xAA, 0x38, 0x2D])) { return b.to_vec(); } Archive::parse(b).map_or_else(|_| b.to_vec(), |a| a.write_szs()) }
/// A round picture with a gold rim.
fn badge(pic: Option<Image>, w: u32) -> Image {
    let n = w.max(8); let pic = pic.and_then(|i| image::RgbaImage::from_raw(i.w, i.h, i.rgba)).map(|i| { let s = i.width().min(i.height()); let c = image::imageops::crop_imm(&i, (i.width() - s) / 2, (i.height() - s) / 2, s, s).to_image(); image::imageops::resize(&c, n, n, image::imageops::FilterType::Triangle) });
    let r = n as f32 / 2.; let rgba = (0..n * n).flat_map(|i| { let (x, y) = ((i % n) as f32 + 0.5 - r, (i / n) as f32 + 0.5 - r); let d = (x * x + y * y).sqrt() / r; if d > 0.97 { [0; 4] } else if d > 0.84 { let k = (1. - (y / r) * 0.35).clamp(0., 1.35); [(222. * k).min(255.) as u8, (166. * k).min(255.) as u8, (46. * k) as u8, 255] } else { pic.as_ref().map_or([70, 110, 190, 255], |p| { let mut c = p.get_pixel(i % n, i / n).0; c[3] = 255; c }) } }).collect(); Image { w: n, h: n, rgba }
}
/// Which choice of each option of a Riivolution list to switch on: what loads the mod itself, and what the list has on by default.
/// What Dolphin needs to start a Riivolution list, with the folder that stands for the memory card.
pub fn list_starter(xml: &Path, card: &Path, name: &str, game: &Path, to: &Path) -> Res<()> {
    let s = std::fs::read_to_string(xml).map_err(|e| format!("{}: {e}", xml.display()))?; if !s.contains("<wiidisc") { return Err("This isn't a Riivolution list.".into()); } let abs = |p: &Path| std::path::absolute(p).unwrap_or(p.into()).to_string_lossy().replace('\\', "/");
    write_safely(to, serde_json::json!({"type": "dolphin-game-mod-descriptor", "version": 1, "display-name": name, "base-file": abs(&game.join("sys/main.dol")), "riivolution": {"patches": [{"xml": abs(xml), "root": abs(card), "options": choices(&s)}]}}).to_string().as_bytes())
}
fn choices(s: &str) -> Vec<serde_json::Value> {
    use crate::share::value; let mut out = vec![]; let (mut section, mut n) = (String::new(), 0u32); let mut ids: Vec<(usize, u32, String)> = vec![]; let mut opts: Vec<(String, String, u32)> = vec![];
    for t in s.split('<').skip(1).filter_map(|t| t.split('>').next()) { let t = t.trim_end_matches('/'); match t.split_whitespace().next().unwrap_or("") { "section" => section = value(t, "name").unwrap_or_default(), "option" => { n = 0; opts.push((section.clone(), value(t, "name").unwrap_or_default(), value(t, "default").and_then(|d| d.parse().ok()).unwrap_or(0))); } "choice" => n += 1, "patch" => if n > 0 && let Some(id) = value(t, "id") && !opts.is_empty() && !ids.iter().any(|x| x.2 == id && x.0 == opts.len() - 1) { ids.push((opts.len() - 1, n, id)); }, _ => {} } if t == "/options" { break; } }
    let weight = |id: &str| -> usize { let Some(i) = s.find(&format!("<patch id=\"{id}\"")).into_iter().chain(s.match_indices(&format!("id=\"{id}\"")).map(|x| x.0)).filter(|i| s[*i..].split('>').next().is_some_and(|t| !t.trim_end().ends_with('/'))).max() else { return 0 }; let b = &s[i..]; let b = &b[..b.find("</patch>").unwrap_or(b.len())]; b.matches("<folder").count() * 5 + b.matches("<file").count() + b.matches("<memory").count() * 3 + if b.contains("main.dol") || b.contains("Loader") || b.contains("loader") { 1000 } else { 0 } };
    let best = ids.iter().enumerate().max_by_key(|(i, x)| (weight(&x.2), usize::MAX - i)).map(|(_, x)| (x.0, x.1));
    for (i, (sec, name, on)) in opts.iter().enumerate() { let c = best.filter(|b| b.0 == i).map_or(*on, |b| b.1); if c > 0 { out.push(serde_json::json!({"section-name": sec, "option-name": name, "choice": c})); } } out
}

// ---- saving with a way back
fn kept(root: &Path) -> PathBuf { root.with_file_name(format!("{} - before changes", file_name(root))) }
fn last(d: &Path) -> Option<PathBuf> { std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()).filter(|p| p.join("list.json").is_file()).max_by_key(|p| file_name(p).parse::<u32>().unwrap_or(0)) }
#[derive(Default)]
struct Plan { moves: Vec<(PathBuf, PathBuf)>, gone: Vec<PathBuf>, write: Vec<(PathBuf, Vec<u8>)>, folders: Vec<PathBuf>, notes: Vec<String>, added: usize }
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Journal { moves: Vec<(String, String)>, kept: Vec<String>, new: Vec<String> }
impl Plan {
    /// Carries it out. If anything goes wrong on the way, everything is put back.
    fn run(&mut self, root: &Path) -> Res<PathBuf> {
        let rel = |p: &Path| p.strip_prefix(root).map(|r| r.to_string_lossy().replace('\\', "/")).map_err(|_| "A file would land outside the mod.".to_owned());
        self.write.retain(|(p, b)| std::fs::read(p).map_or(true, |old| old != *b)); self.gone.sort(); self.gone.dedup(); let leaves: HashSet<&PathBuf> = self.moves.iter().map(|m| &m.0).collect(); let gone: HashSet<&PathBuf> = self.gone.iter().collect(); let targets: Vec<&PathBuf> = self.moves.iter().map(|m| &m.1).chain(self.write.iter().map(|w| &w.0)).collect();
        if let Some(t) = { let mut seen = HashSet::new(); targets.iter().find(|t| !seen.insert(**t)) } { return Err(format!("Two files would have the same name: {}.", t.display())); }
        // what a new file lands on, unless that moves away itself
        let mut old: Vec<PathBuf> = self.gone.iter().filter(|g| !leaves.contains(g)).cloned().collect(); old.extend(targets.iter().filter(|t| t.is_file() && !leaves.contains(**t) && !gone.contains(**t)).map(|t| (*t).clone()));
        let j = Journal { moves: self.moves.iter().map(|(a, b)| Ok((rel(a)?, rel(b)?))).collect::<Res<_>>()?, kept: old.iter().map(|p| rel(p)).collect::<Res<_>>()?, new: self.write.iter().map(|w| rel(&w.0)).collect::<Res<_>>()? };
        let dir = kept(root).join((last(&kept(root)).and_then(|p| file_name(&p).parse::<u32>().ok()).unwrap_or(0) + 1).to_string()); std::fs::create_dir_all(dir.join("moving")).map_err(why(&dir))?; write_safely(&dir.join("list.json"), &serde_json::to_vec(&j).map_err(|e| e.to_string())?)?;
        let work = || -> Res<()> {
            let go = |a: &Path, b: &Path| -> Res<()> { if let Some(d) = b.parent() { std::fs::create_dir_all(d).map_err(why(d))?; } std::fs::rename(a, b).map_err(why(a)) };
            for (i, (a, _)) in j.moves.iter().enumerate() { go(&root.join(a), &dir.join(format!("moving/{i}")))?; } for k in &j.kept { go(&root.join(k), &dir.join("files").join(k))?; } std::fs::write(dir.join("half"), b"").map_err(why(&dir))?;
            for (i, (_, b)) in j.moves.iter().enumerate() { go(&dir.join(format!("moving/{i}")), &root.join(b))?; } for (p, b) in &self.write { write_safely(p, b)?; } for d in &self.folders { _ = std::fs::create_dir_all(d); } Ok(())
        };
        if let Err(e) = work() { back(root, &dir).map_err(|x| format!("{e} Putting the mod back failed as well: {x} What was replaced is in {}.", dir.display()))?; return Err(format!("{e} Nothing was changed.")); } Ok(dir)
    }
}
/// Undoes what a journal says, however far it got.
fn back(root: &Path, dir: &Path) -> Res<()> {
    let j: Journal = serde_json::from_slice(&std::fs::read(dir.join("list.json")).map_err(why(dir))?).map_err(|e| e.to_string())?; let go = |a: &Path, b: &Path| -> Res<()> { if let Some(d) = b.parent() { std::fs::create_dir_all(d).map_err(why(d))?; } std::fs::rename(a, b).map_err(why(a)) }; let mid = |i: usize| dir.join(format!("moving/{i}"));
    if dir.join("half").is_file() { for n in &j.new { let p = root.join(n); if p.is_file() { std::fs::remove_file(&p).map_err(why(&p))?; } } for (i, (_, b)) in j.moves.iter().enumerate() { if !mid(i).is_file() { go(&root.join(b), &mid(i))?; } } }
    for (i, (a, _)) in j.moves.iter().enumerate() { if mid(i).is_file() { go(&mid(i), &root.join(a))?; } } for k in &j.kept { let f = dir.join("files").join(k); if f.is_file() { go(&f, &root.join(k))?; } }
    std::fs::remove_dir_all(dir).map_err(why(dir))?; _ = std::fs::remove_dir(kept(root)); Ok(())
}
/// The course a new track stands for: its own for one of the game's, or else what its objects need.
pub fn slot_of(file: &Path, k: &mkw_formats::kmp::Kmp) -> u8 { let n = file.file_stem().unwrap_or_default().to_string_lossy(); crate::play::places().find(|s| s.1.1 == n).map_or_else(|| crate::dist::slot_for(k), |i| i.0 as u8) }
/// Takes back the last save into this mod.
pub fn go_back(m: &Mod) -> Res<()> { let d = last(&m.kept()).ok_or("Nothing was saved into this mod yet.")?; back(&m.root, &d) }
/// Where the files of all saves so far are kept, and how much room they take.
pub fn kept_size(m: &Mod) -> (PathBuf, u64) { fn all(d: &Path) -> u64 { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| if e.path().is_dir() { all(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) }).sum() } let k = m.kept(); let n = all(&k); (k, n) }

#[cfg(test)]
mod tests {
    use super::*;
    fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap().flatten() { let (a, b) = (e.path(), to.join(e.file_name())); if a.is_dir() { copy(&a, &b); } else { std::fs::copy(&a, &b).unwrap(); } } }
    fn all(d: &Path) -> BTreeMap<String, u32> { fn walk(d: &Path, r: &Path, o: &mut BTreeMap<String, u32>) { for e in std::fs::read_dir(d).unwrap().flatten() { let p = e.path(); if p.is_dir() { walk(&p, r, o); } else { o.insert(p.strip_prefix(r).unwrap().to_string_lossy().replace('\\', "/"), crc32(&std::fs::read(&p).unwrap())); } } } let mut o = BTreeMap::new(); walk(d, d, &mut o); o }
    /// With a real mod at hand (only its first few cups are copied by the caller): moving, adding, replacing and taking back.
    #[test]
    fn a_real_mod_is_changed_and_put_back() {
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game"); mkw_formats::archive::set_originals(vec![game.join("files/Race/Course"), game.with_file_name("backup")]);
        for var in ["MKW_PULSAR_COPY", "MKW_LECODE_COPY"] {
            let Some(from) = std::env::var_os(var) else { continue }; let d = std::env::temp_dir().join(format!("mkw-studio-cups-{}/Some Mod", std::process::id())); copy(Path::new(&from), &d); let before = all(&d); let mut m = Mod::open(&d).unwrap(); assert!(!m.can_go_back()); let n = m.cups.len();
            assert_eq!(m.save(&|_| None, &Default::default()).unwrap().added, 0); for (k, v) in &before { assert_eq!(all(&d)[k], *v, "{k} changed for nothing"); } go_back(&m).unwrap(); assert_eq!(all(&d), before);
            let (a, b) = (m.file(&m.cups[0].tracks[1]).unwrap(), m.file(&m.cups[1].tracks[0]).unwrap()); let (ca, cb) = (std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
            m.cups.swap(0, 1); let own = Track { name: "Brand New".into(), by: "Me".into(), slot: 4, music: Some(9), file: Some(a.clone()), ..Default::default() }; m.cups.push(Cup { name: "New Cup".into(), icon: Icon::Made, tracks: vec![own.clone(), own.clone(), own.clone(), own] }); m.cups[2].tracks[3].name = "Renamed".into();
            let r = m.save(&|_| None, &Default::default()).unwrap(); assert_eq!(r.added, 4); let k = Mod::open(&d).unwrap(); assert_eq!(k.cups.len(), n + 1); assert_eq!((k.cups[n].name.as_str(), k.cups[n].tracks[2].name.as_str(), k.cups[n].tracks[2].slot, k.cups[n].tracks[2].music), ("New Cup", "Brand New", 4, Some(9)));
            assert_eq!(k.cups[2].tracks[3].name, "Renamed"); assert_eq!(std::fs::read(k.file(&k.cups[1].tracks[1]).unwrap()).unwrap(), ca); assert_eq!(std::fs::read(k.file(&k.cups[0].tracks[0]).unwrap()).unwrap(), cb); assert!(Archive::parse(&std::fs::read(k.file(&k.cups[n].tracks[0]).unwrap()).unwrap()).unwrap() == Archive::parse(&ca).unwrap()); assert_eq!(k.cups[0].name, m.cups[0].name);
            if let (Some(x), Some(y)) = (k.icon(&Icon::Old(0)), m.icon(&Icon::Old(n))) { assert_eq!((x.w, y.w), (x.h, y.h)); }
            let mut k = k; k.cups.remove(1); k.save(&|_| None, &Default::default()).unwrap(); let g = Mod::open(&d).unwrap(); assert_eq!(g.cups.len(), n); assert!(g.cups.iter().flat_map(|c| &c.tracks).all(|t| g.file(t).unwrap().is_file() || !m.file(t).is_some_and(|f| f.is_file())), "{var}"); go_back(&g).unwrap(); go_back(&g).unwrap(); let end = all(&d); for (k, v) in &before { assert_eq!(end.get(k), Some(v), "{k}"); } assert_eq!(end.len(), before.len()); assert!(!g.can_go_back()); std::fs::remove_dir_all(d.parent().unwrap()).unwrap();
        }
    }
    #[test]
    fn the_right_choices_of_a_list_are_switched_on() {
        let s = r#"<wiidisc version="1"><options><section name="A Mod"><option name="Music"><choice name="On"><patch id="m"/></choice></option><option name="Pack" default="0"><choice name="On"><patch id="p"/></choice></option><option name="Fast" default="2"><choice name="a"><patch id="x"/></choice><choice name="b"><patch id="y"/></choice></option></section></options><patch id="m"><file disc="a" external="b"/></patch><patch id="p"><folder external="/A/Race" disc="/Race"/><memory offset="0x80004000" valuefile="/A/Loader.pul"/></patch><patch id="x"/><patch id="y"/></wiidisc>"#;
        let c = choices(s); assert_eq!(c.len(), 2); assert_eq!((c[0]["option-name"].as_str(), c[0]["choice"].as_u64(), c[1]["choice"].as_u64()), (Some("Pack"), Some(1), Some(2)));
    }
}
