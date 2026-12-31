//! Every saved version of a track, what changed between any two of them, and how to get things back.
//!
//! A version is a list of the files in the track. Each different file is kept once, so a moved checkpoint costs a few
//! kilobytes and not another copy of the whole track.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use egui::{Color32, RichText, Ui};
use glam::Vec3;
use mkw_formats::{archive::{Archive, yaz0_pack, yaz0_unpack}, kcl, kmp::{Kind, Kmp, fields, get_f32, get_vec}};
use serde::{Deserialize, Serialize};

use crate::course::{Pick, Tag, at_of, group_of};
use crate::theme::{icon as ic, *};
use crate::view::{Over, fade};
use crate::{App, vfs};

type Res<T> = Result<T, String>;
/// More than this and the oldest that nobody marked to keep are dropped.
const MOST: usize = 200;
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Version { pub n: u32, /** Seconds since 1970. */ pub when: u64, pub note: String, /** Never dropped by itself. */ #[serde(default)] pub keep: bool, shape: String, files: Vec<(String, String)>, pub size: usize }
#[derive(Default, Serialize, Deserialize)]
struct Log { of: PathBuf, versions: Vec<Version> }
fn mark(b: &[u8]) -> String { let h = |s: u64| b.iter().fold(s, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01B3)); format!("{:016x}{:08x}", h(0xCBF2_9CE4_8422_2325), h(b.len() as u64 ^ 0x9E37_79B9) as u32) }
fn folder(lib: &Path, track: &Path) -> PathBuf { let full = std::path::absolute(track).unwrap_or(track.into()).to_string_lossy().to_lowercase(); let name: String = crate::library::label(track).chars().filter(|c| c.is_alphanumeric()).take(24).collect(); lib.join("history").join(format!("{name} {}", &mark(full.as_bytes())[..12])) }
fn log(dir: &Path) -> Log { std::fs::read(dir.join("versions.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn put(dir: &Path, l: &Log) -> Res<()> { vfs::write_safely(&dir.join("versions.json"), &serde_json::to_vec(l).map_err(|e| e.to_string())?) }
pub fn list(lib: &Path, track: &Path) -> Vec<Version> { log(&folder(lib, track)).versions }
/// Writes a version down. Nothing happens when the newest one is the same.
pub fn keep(lib: &Path, track: &Path, a: &Archive, note: &str, always: bool) -> Res<()> {
    let dir = folder(lib, track); let mut l = log(&dir); std::fs::create_dir_all(dir.join("files")).map_err(|e| format!("Couldn't keep this version: {e}"))?; l.of = track.into();
    let mut bare = a.clone(); for e in &mut bare.entries { if let Some(d) = &mut e.data { d.clear(); } }
    let one = |b: &[u8]| -> Res<String> { let m = mark(b); let f = dir.join("files").join(&m); if !f.is_file() { vfs::write_safely(&f, &yaz0_pack(b, 32))?; } Ok(m) };
    let shape = one(&bare.write())?; let files = a.entries.iter().filter_map(|e| Some((&e.path, e.data.as_ref()?))).map(|(p, d)| Ok((p.clone(), one(d)?))).collect::<Res<Vec<_>>>()?;
    if let Some(last) = l.versions.last_mut() && last.files == files { if always { last.keep = true; if !note.is_empty() { last.note = note.into(); } return put(&dir, &l); } return Ok(()); }
    let size = a.entries.iter().filter_map(|e| Some(e.data.as_ref()?.len())).sum(); let n = l.versions.last().map_or(1, |v| v.n + 1); let when = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    l.versions.push(Version { n, when, note: note.into(), keep: always, shape, files, size });
    while l.versions.len() > MOST { let Some(i) = l.versions.iter().position(|v| !v.keep) else { break }; l.versions.remove(i); } tidy(&dir, &l); put(&dir, &l)
}
/// Drops the files no version needs any more.
fn tidy(dir: &Path, l: &Log) { let used: HashSet<&str> = l.versions.iter().flat_map(|v| v.files.iter().map(|f| &*f.1).chain([&*v.shape])).collect(); for f in std::fs::read_dir(dir.join("files")).into_iter().flatten().flatten() { if f.file_name().to_str().is_some_and(|n| n.len() == 24 && !used.contains(n)) { _ = std::fs::remove_file(f.path()); } } }
pub fn change(lib: &Path, track: &Path, n: u32, f: impl FnOnce(&mut Version)) -> Res<()> { let dir = folder(lib, track); let mut l = log(&dir); f(l.versions.iter_mut().find(|v| v.n == n).ok_or("There's no such version.")?); put(&dir, &l) }
pub fn forget(lib: &Path, track: &Path, n: u32) -> Res<()> { let dir = folder(lib, track); let mut l = log(&dir); let had = l.versions.len(); l.versions.retain(|v| v.n != n); if l.versions.len() == had { return Err("There's no such version.".into()); } tidy(&dir, &l); put(&dir, &l) }
/// The track as it was.
pub fn fetch(lib: &Path, track: &Path, n: u32) -> Res<Archive> {
    let dir = folder(lib, track); let l = log(&dir); let v = l.versions.iter().find(|v| v.n == n).ok_or("There's no such version.")?; let one = |m: &str| yaz0_unpack(&std::fs::read(dir.join("files").join(m)).map_err(|e| format!("A part of this version is missing: {e}"))?);
    let mut a = Archive::parse(&one(&v.shape)?)?; for (p, m) in &v.files { let d = one(m)?; if mark(&d) != *m { return Err(format!("{p} in this version is damaged.")); } a.set(p, d); } Ok(a)
}
/// Called around every save: what was there before, if it isn't known yet, and what is there now.
pub fn saved(lib: &Path, track: &Path, before: Option<&[u8]>, now: &Archive, note: &str) { if let Some(a) = before.and_then(|b| Archive::parse(b).ok()) && list(lib, track).is_empty() { _ = keep(lib, track, &a, "Before the first change", true); } _ = keep(lib, track, now, note, false); }
/// "3 minutes ago"
pub fn ago(when: u64) -> String { let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()); let s = now.saturating_sub(when); let n = |v: u64, w: &str| format!("{v} {w}{} ago", if v == 1 { "" } else { "s" }); match s { 0..60 => "just now".into(), 60..3600 => n(s / 60, "minute"), 3600..86400 => n(s / 3600, "hour"), _ => n(s / 86400, "day") } }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How { Added, Removed, Moved, Changed }
/// One difference in what is placed on the track. The rows count in the old and the new version.
#[derive(Clone, Debug)]
pub struct Diff { pub how: How, pub tag: Tag, pub old: Option<usize>, pub new: Option<usize>, pub from: Option<Vec3>, pub to: Option<Vec3>, /** The names of the values that differ. */ pub what: Vec<&'static str> }
#[derive(Default)]
pub struct Diffs { pub rows: Vec<Diff>, /** Faces that are only in the new version, and only in the old one. */ pub built: Vec<[Vec3; 3]>, pub gone: Vec<[Vec3; 3]>, /** Faces that feel different now. */ pub felt: Vec<[Vec3; 3]>, pub files: Vec<(String, How)> }
impl Diffs { pub fn none(&self) -> bool { self.rows.is_empty() && self.built.is_empty() && self.gone.is_empty() && self.felt.is_empty() && self.files.is_empty() } }
fn place(k: &Kmp, tag: Tag, row: usize) -> Option<Vec3> { let r = k.rows(&tag).get(row)?; if &tag == b"CKPT" { let y = k.rows(b"JGPT").get(r[16] as usize).map_or(0., |j| get_f32(j, 4)); return Some(Vec3::new((get_f32(r, 0) + get_f32(r, 8)) / 2., y, (get_f32(r, 4) + get_f32(r, 12)) / 2.)); } let a = at_of(Pick { tag, row, pt: 0 })?; (r.len() >= a + 12).then(|| get_vec(r, a).into()) }
fn differing(tag: &Tag, a: &[u8], b: &[u8]) -> Vec<&'static str> {
    let wide = |k: &Kind| match k { Kind::U8 | Kind::I8 => 1, Kind::U16 | Kind::I16 | Kind::F16Top => 2, Kind::Vec3 => 12, Kind::Flat => 8, Kind::Rgb => 3, Kind::Links(_) => 6, _ => 4 };
    let mut l: Vec<&'static str> = fields(tag).iter().filter(|f| { let e = f.at + if matches!(f.kind, Kind::Pick(_) | Kind::Flags(_)) { f.width(tag) } else { wide(&f.kind) }; a.get(f.at..e) != b.get(f.at..e) }).map(|f| f.name).collect(); if l.is_empty() { l.push(if tag == b"GOBJ" { "Settings" } else if tag == b"POTI" { "Points" } else { "Values" }); } l.dedup(); l
}
pub fn compare(old: &Archive, new: &Archive) -> Res<Diffs> {
    let mut d = Diffs::default(); let kmp = |a: &Archive| Kmp::parse(a.get("course.kmp").ok_or("This version has no course.kmp.")?); let (a, b) = (kmp(old)?, kmp(new)?);
    let mut tags: Vec<Tag> = b.sections.iter().map(|s| s.tag).collect(); for s in &a.sections { if !tags.contains(&s.tag) { tags.push(s.tag); } }
    for tag in tags {
        let (x, y) = (a.rows(&tag), b.rows(&tag)); if x == y { continue; }
        // equal rows first, then the same number, then the nearest of the same kind
        let mut spare: HashMap<&Vec<u8>, Vec<usize>> = HashMap::new(); for (i, r) in x.iter().enumerate().rev() { spare.entry(r).or_default().push(i); }
        let mut left_new = vec![]; for (j, r) in y.iter().enumerate() { if spare.get_mut(r).and_then(Vec::pop).is_none() { left_new.push(j); } }
        let mut left_old: Vec<usize> = spare.into_values().flatten().collect(); left_old.sort();
        let same = |i: usize, j: usize| &tag != b"GOBJ" && &tag != b"CAME" || x[i].get(..2) == y[j].get(..2); let mut pairs = vec![];
        if x.len() == y.len() { left_new.retain(|j| if let Some(p) = left_old.iter().position(|i| i == j && same(*i, *j)) { pairs.push((left_old.remove(p), *j)); false } else { true }); }
        left_new.retain(|j| { let Some(at) = place(&b, tag, *j) else { return true }; let best = left_old.iter().enumerate().filter(|(_, i)| same(**i, *j)).filter_map(|(p, i)| Some((p, place(&a, tag, *i)?.distance(at)))).min_by(|a, b| a.1.total_cmp(&b.1)); match best { Some((p, _)) if x.len() == y.len() || y.len() < x.len() && left_old.len() > x.len() - y.len() || y.len() > x.len() && best.unwrap().1 < 4000. => { pairs.push((left_old.remove(p), *j)); false } _ => true } });
        for (i, j) in pairs { let (from, to) = (place(&a, tag, i), place(&b, tag, j)); let what = differing(&tag, &x[i], &y[j]); let moved = from.zip(to).is_some_and(|(p, q)| p.distance(q) > 0.5); d.rows.push(Diff { how: if moved { How::Moved } else { How::Changed }, tag, old: Some(i), new: Some(j), from, to, what }); }
        for j in left_new { d.rows.push(Diff { how: How::Added, tag, old: None, new: Some(j), from: None, to: place(&b, tag, j), what: vec![] }); }
        for i in left_old { d.rows.push(Diff { how: How::Removed, tag, old: Some(i), new: None, from: place(&a, tag, i), to: None, what: vec![] }); }
    }
    let (ka, kb) = (old.get("course.kcl").unwrap_or(&[]), new.get("course.kcl").unwrap_or(&[]));
    if ka != kb {
        // a corner is the same when it's within a unit: rebuilding the file shifts them by fractions
        let of = |t: &kcl::Tri| { let mut c = t.p.map(|p| p.map(|v| (v / 2.).round() as i32)); c.sort(); c }; let (ta, tb) = (kcl::parse(ka)?, kcl::parse(kb)?); let mut had: HashMap<_, Vec<u16>> = HashMap::new(); for t in &ta { had.entry(of(t)).or_default().push(t.flag); }
        for t in &tb { match had.get_mut(&of(t)).and_then(|l| if let Some(i) = l.iter().position(|f| *f == t.flag) { Some(l.remove(i)) } else { l.pop() }) { None => d.built.push(t.p.map(Vec3::from)), Some(f) if f != t.flag => d.felt.push(t.p.map(Vec3::from)), _ => {} } }
        for t in &ta { if let Some(l) = had.get_mut(&of(t)) && l.pop().is_some() { d.gone.push(t.p.map(Vec3::from)); } }
    }
    let names = |a: &Archive| -> BTreeMap<String, usize> { a.entries.iter().enumerate().filter(|(_, e)| e.data.is_some() && !e.path.eq_ignore_ascii_case("course.kmp") && !e.path.eq_ignore_ascii_case("course.kcl")).map(|(i, e)| (e.path.clone(), i)).collect() }; let (na, nb) = (names(old), names(new));
    for (p, j) in &nb { match na.get(p) { None => d.files.push((p.clone(), How::Added)), Some(i) if old.entries[*i].data != new.entries[*j].data => d.files.push((p.clone(), How::Changed)), _ => {} } } for p in na.keys() { if !nb.contains_key(p) { d.files.push((p.clone(), How::Removed)); } } Ok(d)
}
fn colour(h: How) -> Color32 { match h { How::Added => Color32::from_rgb(92, 214, 120), How::Removed => Color32::from_rgb(255, 104, 96), How::Moved => Color32::from_rgb(255, 204, 72), How::Changed => Color32::from_rgb(110, 180, 255) } }
fn word(h: How) -> &'static str { match h { How::Added => "new", How::Removed => "gone", How::Moved => "moved", How::Changed => "changed" } }
#[derive(Default)]
pub struct Past { of: PathBuf, looked: Option<SystemTime>, pub list: Vec<Version>, /** The version that is compared, and with what: none is the track as it is now. */ pub sel: Option<u32>, pub with: Option<u32>, note: String, key: Option<(u32, Option<u32>, usize, usize)>, old: Option<Archive>, pub diff: Option<Res<Diffs>> }
impl App {
    fn read_past(&mut self) {
        let Some(c) = &self.course else { return }; let at = folder(&self.set.library, &c.path).join("versions.json").metadata().and_then(|m| m.modified()).ok();
        if self.past.of != c.path { self.past = Past { of: c.path.clone(), ..Default::default() }; } else if self.past.looked == at { return; } self.past.looked = at; self.past.list = list(&self.set.library, &c.path); let l = &self.past.list; self.past.sel = self.past.sel.filter(|n| l.iter().any(|v| v.n == *n)); self.past.with = self.past.with.filter(|n| l.iter().any(|v| v.n == *n));
    }
    fn look_back(&mut self) {
        let Some(n) = self.past.sel else { (self.past.key, self.past.diff, self.past.old) = (None, None, None); return }; let c = self.course.as_ref().unwrap(); let key = Some((n, self.past.with, c.undo.len(), c.redo.len())); if self.past.key == key && self.past.diff.is_some() { return; }
        let (lib, at) = (self.set.library.clone(), c.path.clone()); if self.past.key.is_none_or(|k| k.0 != n) || self.past.old.is_none() { match fetch(&lib, &at, n) { Ok(a) => self.past.old = Some(a), Err(e) => { (self.past.key, self.past.old, self.past.diff) = (key, None, Some(Err(e))); return; } } }
        let new = match self.past.with { Some(m) => fetch(&lib, &at, m), None => Ok(self.course.as_ref().unwrap().whole()) }; self.past.diff = Some(new.and_then(|b| compare(self.past.old.as_ref().unwrap(), &b))); self.past.key = key;
    }
    pub fn history_left(&mut self, ui: &mut Ui) {
        self.read_past(); let ctx = ui.ctx().clone(); title(ui, "Versions"); let path = self.course.as_ref().unwrap().path.clone(); note(ui, "Every save is kept here. Pick one to see what is different now.");
        ui.horizontal(|ui| { let w = ui.available_width() - 74.; ui.add(egui::TextEdit::singleline(&mut self.past.note).hint_text("A name for this moment").desired_width(w)); if ui.button("Keep").on_hover_text("Keeps the track as it is now, saved or not. Named versions are never dropped").clicked() { let n = std::mem::take(&mut self.past.note); let r = keep(&self.set.library, &path, &self.course.as_ref().unwrap().whole(), if n.trim().is_empty() { "Kept by hand" } else { n.trim() }, true); self.say(&ctx, match r { Ok(()) => "This version is kept".into(), Err(e) => e }); self.past.looked = None; } }); ui.add_space(4.);
        let q = p(); let l = self.past.list.clone(); if l.is_empty() { note(ui, "None yet: the first one is made when you save."); } egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| for v in l.iter().rev() { ui.push_id(v.n, |ui| { let on = self.past.sel == Some(v.n); let r = item(ui, if v.keep { ic::PUSH_PIN } else { ic::CLOCK_COUNTER_CLOCKWISE }, if v.keep { q.accent } else { q.dim }, if v.note.is_empty() { "Saved" } else { &v.note }, &ago(v.when), on); if r.clicked() { self.past.sel = (!on).then_some(v.n); self.past.with = None; } r.context_menu(|ui| { let mut what = None; if ui.button(if v.keep { "Don't keep for good" } else { "Keep for good" }).clicked() { what = Some(change(&self.set.library, &path, v.n, |x| x.keep = !x.keep)); } if self.past.sel.is_some_and(|s| s != v.n) && ui.button("Compare the chosen one with this").clicked() { self.past.with = Some(v.n); ui.close(); } if ui.button("Forget this version").clicked() { what = Some(forget(&self.set.library, &path, v.n)); } if let Some(r) = what { if let Err(e) = r { self.say(&ctx, e); } self.past.looked = None; ui.close(); } }); }); });
    }
    pub fn history_right(&mut self, ui: &mut Ui) {
        self.read_past(); self.look_back(); let ctx = ui.ctx().clone(); let q = p(); title(ui, "What changed"); let Some(n) = self.past.sel else { return note(ui, "Pick a version at the left. What was added since then turns green on the track, what went away red, and what moved gets a yellow line from its old place to the new one."); };
        let Some(v) = self.past.list.iter().find(|v| v.n == n).cloned() else { return }; note(ui, format!("From \"{}\", {}, to {}.", if v.note.is_empty() { "Saved" } else { &v.note }, ago(v.when), match self.past.with { Some(m) => self.past.list.iter().find(|v| v.n == m).map_or(String::new(), |v| format!("\"{}\", {}", v.note, ago(v.when))), None => "the track as it is now".into() }));
        if self.past.with.is_some() && more(ui, "Compare with now instead") { self.past.with = None; } ui.add_space(4.);
        enum Do { All, Row(usize), File(String), Ground, Section(Tag), Go(Vec3) } let mut act = None; let now = self.past.with.is_none(); if primary(ui, &format!("{}  Go back to this version", ic::CLOCK_COUNTER_CLOCKWISE)).on_hover_text("Undo brings today's back").clicked() { act = Some(Do::All); }
        match &self.past.diff { None => {} Some(Err(e)) => note(ui, e.clone()), Some(Ok(d)) if d.none() => note(ui, "Nothing is different."), Some(Ok(d)) => {
            let ground = [(d.built.len(), "faces built", How::Added), (d.gone.len(), "faces gone", How::Removed), (d.felt.len(), "faces feel different", How::Changed)]; if ground.iter().any(|g| g.0 > 0) { head(ui, "Ground and walls"); for (k, t, h) in ground { if k > 0 { ui.label(RichText::new(format!("{k} {t}")).color(colour(h))); } } if let Some(t) = d.built.first().or(d.felt.first()).or(d.gone.first()) && more(ui, "Show where") { act = Some(Do::Go(t[0])); } if now && wide(ui, "Bring the old ground back").clicked() { act = Some(Do::Ground); } }
            let c = self.course.as_ref().unwrap(); let mut was: Option<Tag> = None; for (i, x) in d.rows.iter().enumerate().take(400) {
                if was != Some(x.tag) { was = Some(x.tag); head(ui, mkw_formats::kmp::about(&x.tag).0); if now && (group_of(x.tag).is_some() || matches!(&x.tag, b"ENPH" | b"ITPH" | b"CKPH")) && more(ui, "Bring all of these back") { act = Some(Do::Section(x.tag)); } }
                let name = match (x.new, x.old) { (Some(j), _) if now => crate::panels::row_name(c, &x.tag, j).0, (a, b) => { let i = a.or(b).unwrap_or(0); if &x.tag == b"GOBJ" { self.past.old.as_ref().and_then(|a| Kmp::parse(a.get("course.kmp")?).ok()).and_then(|k| Some(crate::course::obj_name(mkw_formats::kmp::get_u16(k.rows(&x.tag).get(b?)?, 0)).to_string())).unwrap_or("Object".into()) } else { format!("{} {}", { let n = crate::panels::noun(&x.tag); format!("{}{}", n[..1].to_uppercase(), &n[1..]) }, i + 1) } } };
                ui.push_id(i, |ui| { let r = item(ui, ic::CIRCLE, colour(x.how), &name, word(x.how), false); let r = if x.what.is_empty() { r } else { r.on_hover_text(x.what.join(", ")) }; if r.clicked() && let Some(p) = x.to.or(x.from) { act = Some(Do::Go(p)); } if now && group_of(x.tag).is_none() { r.context_menu(|ui| if ui.button(match x.how { How::Added => "Take this away again", How::Removed => "Bring this back", _ => "As it was before" }).clicked() { act = Some(Do::Row(i)); ui.close(); }); } });
            } if d.rows.len() > 400 { note(ui, format!("And {} more.", d.rows.len() - 400)); }
            if !d.files.is_empty() { head(ui, "Files"); for (f, h) in &d.files { ui.push_id(f, |ui| { let r = item(ui, ic::FILE, colour(*h), f, word(*h), false); if now { r.context_menu(|ui| if ui.button("As it was before").clicked() { act = Some(Do::File(f.clone())); ui.close(); }); } }); } } if now { ui.add_space(6.); ui.label(RichText::new("Right-click a line to bring only that back.").color(q.dim)); }
        } }
        let say = match act { None => return, Some(Do::Go(p)) => return self.focus(p, 3000.), Some(Do::All) => self.bring_back(What::All), Some(Do::Ground) => self.bring_back(What::File("course.kcl".into())), Some(Do::File(f)) => self.bring_back(What::File(f)), Some(Do::Section(t)) => self.bring_back(What::Section(t)), Some(Do::Row(i)) => { let Some(Ok(d)) = &self.past.diff else { return }; let x = d.rows[i].clone(); self.bring_back(What::Row(x)) } };
        self.say(&ctx, match say { Ok(()) => "Brought back. Ctrl+Z undoes it".into(), Err(e) => e });
    }
    fn bring_back(&mut self, w: What) -> Res<()> { let old = self.past.old.take().ok_or("Pick a version first.")?; let r = restore(self.course.as_mut().unwrap(), &old, w); self.past.old = Some(old); self.past.diff = None; r?; self.forget_shape(); self.sel.clear(); self.upload(); Ok(()) }
    /// The differences, on the track itself.
    pub fn history_over(&self, o: &mut Over) {
        let Some(Ok(d)) = &self.past.diff else { return }; for (l, h) in [(&d.built, How::Added), (&d.gone, How::Removed), (&d.felt, How::Changed)] { let c = colour(h); let lift = Vec3::Y * 6.; for t in l.iter().take(20_000) { o.tri(t.map(|p| p + lift), fade(c, 0.4)); if l.len() < 3000 { for (a, b) in [(0, 1), (1, 2), (2, 0)] { o.line(t[a] + lift, t[b] + lift, 1., c); } } } }
        for x in &d.rows { let c = colour(x.how); let post = |o: &mut Over, p: Vec3, c: Color32| { o.line(p, p + Vec3::Y * 700., 3., c); o.cube(glam::Mat4::from_translation(p + Vec3::Y * 60.) * glam::Mat4::from_scale(Vec3::splat(60.)), 2., c); }; if let Some(p) = x.from { post(o, p, if x.how == How::Moved { fade(c, 0.5) } else { c }); } if let Some(p) = x.to { post(o, p, c); } if let (How::Moved, Some(a), Some(b)) = (x.how, x.from, x.to) { o.line(a + Vec3::Y * 60., b + Vec3::Y * 60., 4., c); } }
    }
}
pub enum What { All, File(String), Section(Tag), Row(Diff) }
/// Takes something from an old version into the track, as one step that can be undone.
pub fn restore(c: &mut crate::course::Course, old: &Archive, w: What) -> Res<()> {
    let past = Kmp::parse(old.get("course.kmp").ok_or("This version has no course.kmp.")?)?; c.mark("bring back an old version"); let was = c.doc.clone();
    let r = (|| -> Res<()> { match w {
        What::All => { c.doc.kmp = past; c.doc.kcl = std::sync::Arc::new(old.get("course.kcl").ok_or("This version has no ground.")?.to_vec()); c.doc.files = std::sync::Arc::new(old.clone()); }
        What::File(f) if f == "course.kcl" => c.doc.kcl = std::sync::Arc::new(old.get(&f).ok_or("This version has no ground.")?.to_vec()),
        What::File(f) => { let a = std::sync::Arc::make_mut(&mut c.doc.files); match old.get(&f) { Some(d) => a.set(&f, d.to_vec()), None => a.entries.retain(|e| e.path != f) } }
        What::Section(t) => { let points = match &t { b"ENPH" => *b"ENPT", b"ITPH" => *b"ITPT", b"CKPH" => *b"CKPT", _ => t }; for t in [Some(points), group_of(points)].into_iter().flatten() { *c.doc.kmp.rows_mut(&t) = past.rows(&t).to_vec(); } }
        What::Row(d) => match (d.old, d.new) { (Some(i), Some(j)) => { let r = past.rows(&d.tag).get(i).ok_or("It isn't there any more.")?.clone(); *c.doc.kmp.rows_mut(&d.tag).get_mut(j).ok_or("It isn't there any more.")? = r; } (Some(i), None) => { let r = past.rows(&d.tag).get(i).ok_or("It isn't there any more.")?.clone(); c.doc.kmp.rows_mut(&d.tag).push(r); } (None, Some(j)) if j < c.doc.kmp.rows(&d.tag).len() => { c.doc.kmp.rows_mut(&d.tag).remove(j); c.renumber(d.tag, j, -1); } _ => {} },
    } Ok(()) })();
    let r = r.and_then(|()| c.collision()); if r.is_err() { c.doc = was; c.undo.pop(); _ = c.collision(); } c.reload_models(); c.lap = c.walk_lap(); r
}
#[cfg(test)]
mod tests {
    use super::*; use crate::course::Course;
    #[test]
    fn versions_come_back_and_differences_are_found() {
        let Ok(raw) = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game/files/Race/Course/beginner_course.szs")) else { return }; let lib = std::env::temp_dir().join(format!("mkw-history-{}", std::process::id())); let at = Path::new("C:/tracks/Some Track.szs"); _ = std::fs::remove_dir_all(&lib);
        let a = Archive::parse(&raw).unwrap(); let mut c = Course::from_file("x", at, a.clone()).unwrap(); let whole = |c: &Course| Archive::parse(&c.bytes()).unwrap();
        saved(&lib, at, Some(&raw), &whole(&c), "same"); assert_eq!(list(&lib, at).len(), 1, "nothing changed, nothing kept twice");
        c.shift(Pick { tag: *b"GOBJ", row: 3, pt: 0 }, Vec3::new(500., 0., 0.)); let n = c.doc.kmp.rows(b"GOBJ").len(); c.remove(&[Pick { tag: *b"GOBJ", row: n - 1, pt: 0 }]); std::sync::Arc::make_mut(&mut c.doc.files).set("extra.txt", b"hello".to_vec());
        keep(&lib, at, &whole(&c), "two changes", false).unwrap(); let l = list(&lib, at); assert_eq!(l.len(), 2); let first = fetch(&lib, at, l[0].n).unwrap(); assert_eq!(first.write(), a.write(), "the first version is exactly the original");
        let d = compare(&first, &fetch(&lib, at, l[1].n).unwrap()).unwrap(); assert_eq!(d.rows.iter().map(|x| x.how).collect::<Vec<_>>(), [How::Moved, How::Removed]); assert_eq!(d.rows[0].new, Some(3)); assert!(d.built.is_empty() && d.gone.is_empty()); assert_eq!(d.files, [("extra.txt".to_string(), How::Added)]);
        restore(&mut c, &first, What::Row(d.rows[1].clone())).unwrap(); assert_eq!(c.doc.kmp.rows(b"GOBJ").len(), n); restore(&mut c, &first, What::All).unwrap(); assert!(compare(&first, &whole(&c)).unwrap().none());
        let disk: u64 = std::fs::read_dir(folder(&lib, at).join("files")).unwrap().flatten().map(|f| f.metadata().unwrap().len()).sum(); assert!(disk < raw.len() as u64 * 3 / 2, "{disk} for a track of {}", raw.len()); forget(&lib, at, l[1].n).unwrap(); fetch(&lib, at, l[0].n).unwrap(); std::fs::remove_dir_all(&lib).unwrap();
    }
}
