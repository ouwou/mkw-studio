//! The open track: its data, its models, and everything that can be done to it.
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use glam::{Mat4, Vec3};
use mkw_formats::{archive::Archive, kcl, kmp::*, objects};
use mkw_models::brres::{Brres, Model};

pub type Tag = [u8; 4];
/// One grabbable point: a row of a section, and which of its points.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Pick {
    pub tag: Tag,
    pub row: usize,
    pub pt: usize,
}
#[derive(Clone)]
pub struct Doc {
    pub kmp: Kmp,
    pub kcl: Arc<Vec<u8>>,
    pub files: Arc<Archive>,
}
#[derive(Clone)]
pub struct Course {
    pub name: String,
    pub path: PathBuf,
    pub doc: Doc,
    pub undo: Vec<(String, Doc)>,
    pub redo: Vec<(String, Doc)>,
    pub saved: bool,
    /// Length of the undo list when it was last saved, if that state can still be reached.
    saved_at: Option<usize>,
    pub tris: Vec<[Vec3; 3]>,
    pub flags: Vec<u16>,
    /// Every .brres in the track, ready to draw.
    pub models: BTreeMap<String, Arc<Model>>,
    pub broken: Vec<String>,
    pub lap: Vec<Vec3>,
    /// The file as it was opened, so that a track nobody changed is written as exactly the same file.
    pub raw: Option<Arc<(Vec<u8>, Doc)>>,
}
pub fn load_model(a: &Archive, n: &str) -> Result<Arc<Model>, String> {
    let b = Brres::parse(a.get(n).ok_or("missing")?)?;
    Model::load(&b, None, &|_| None).map(Arc::new)
}
impl Course {
    pub fn open(path: &Path) -> Result<Self, String> {
        let raw = crate::vfs::read(path).map_err(|e| format!("Couldn't open {}: {e}", path.display()))?;
        let mut c = Self::from_file(&crate::library::label(path), path, Archive::parse(&raw)?)?;
        if raw.starts_with(b"Yaz0") { c.raw = Some(Arc::new((raw, c.doc.clone()))); }
        Ok(c)
    }
    pub fn from_file(name: &str, path: &Path, files: Archive) -> Result<Self, String> {
        let kmp = Kmp::parse(files.get("course.kmp").ok_or("This archive has no course.kmp, so it isn't a track.")?)?;
        let kcl = files.get("course.kcl").ok_or("This track has no collision file (course.kcl).")?.to_vec();
        let mut c = Self {
            name: name.into(),
            path: path.into(), doc: Doc { kmp, kcl: Arc::new(kcl), files: Arc::new(files) },
            undo: vec![], redo: vec![], saved: true, saved_at: Some(0), tris: vec![], flags: vec![], models: BTreeMap::new(), broken: vec![], lap: vec![], raw: None,
        };
        c.collision()?;
        c.reload_models();
        c.lap = c.walk_lap();
        Ok(c)
    }
    pub fn collision(&mut self) -> Result<(), String> {
        let t = kcl::parse(&self.doc.kcl)?;
        self.tris = t.iter().map(|t| t.p.map(Vec3::from)).collect();
        self.flags = t.iter().map(|t| t.flag).collect();
        Ok(())
    }
    pub fn mark(&mut self, what: impl Into<String>) {
        if self.saved_at.is_some_and(|n| n > self.undo.len()) { self.saved_at = None; }
        self.undo.push((what.into(), self.doc.clone()));
        if self.undo.len() > 200 { self.undo.remove(0); self.saved_at = self.saved_at.and_then(|n| n.checked_sub(1)); }
        self.redo.clear();
        self.saved = false;
    }
    /// Everything in the track as it is now.
    pub fn whole(&self) -> Archive { let mut a = (*self.doc.files).clone(); a.set("course.kmp", self.doc.kmp.write()); a.set("course.kcl", (*self.doc.kcl).clone()); a }
    /// What was done since it was last saved, in a few words.
    pub fn doings(&self) -> String { let from = self.saved_at.unwrap_or(0).min(self.undo.len()); let mut l: Vec<&str> = vec![]; for (n, _) in self.undo[from..].iter().rev() { if !l.contains(&&**n) { l.push(n); } } let more = l.len().saturating_sub(3); let mut s = l.into_iter().take(3).collect::<Vec<_>>().join(", "); if more > 0 { s += &format!(" and {more} more"); } let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }
    pub fn now_saved(&mut self) { (self.saved, self.saved_at) = (true, Some(self.undo.len())); }
    pub fn step(&mut self, back: bool) -> Option<String> {
        let (a, b) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let (n, d) = a.pop()?;
        let old = std::mem::replace(&mut self.doc, d);
        let same = Arc::ptr_eq(&old.kcl, &self.doc.kcl);
        let files = Arc::ptr_eq(&old.files, &self.doc.files);
        b.push((n.clone(), old));
        if !same { _ = self.collision(); }
        if !files { self.reload_models(); }
        self.saved = self.saved_at == Some(self.undo.len());
        Some(n)
    }
    pub fn reload_models(&mut self) {
        (self.models, self.broken) = (BTreeMap::new(), vec![]);
        let none = Archive::default();
        // the track's own files win over the ones every track shares
        for (a, own) in [(COMMON.get().unwrap_or(&none), false), (&*self.doc.files, true)] {
            for e in a.entries.iter().filter(|e| e.data.is_some() && e.path.ends_with(".brres")) {
                match load_model(a, &e.path) {
                    Ok(m) => _ = self.models.insert(e.path.clone(), m),
                    Err(x) if own => self.broken.push(format!("{}: {x}", e.path)),
                    _ => {}
                }
            }
        }
    }
    pub fn bytes(&self) -> Vec<u8> { self.bytes_of(&self.doc) }
    pub fn bytes_of(&self, d: &Doc) -> Vec<u8> {
        if let Some(o) = &self.raw && Arc::ptr_eq(&o.1.files, &d.files) && (Arc::ptr_eq(&o.1.kcl, &d.kcl) || o.1.kcl == d.kcl) && o.1.kmp == d.kmp { return o.0.clone(); }
        let mut a = (*d.files).clone();
        // race data nobody changed stays as its maker wrote it
        if self.raw.as_ref().is_none_or(|o| o.1.kmp != d.kmp || a.get("course.kmp").is_none()) { a.set("course.kmp", d.kmp.write()); }
        a.set("course.kcl", (*d.kcl).clone());
        a.write_szs()
    }
    pub fn pos(&self, p: Pick) -> Option<Vec3> {
        let r = self.doc.kmp.rows(&p.tag).get(p.row)?;
        if &p.tag == b"CKPT" {
            let y = self.check_y(p.row);
            let e = |i: usize| Vec3::new(get_f32(r, i * 8), y, get_f32(r, i * 8 + 4));
            return Some(if p.pt < 2 { e(p.pt) } else { (e(0) + e(1)) / 2. });
        }
        Some(get_vec(r, at_of(p)?).into())
    }
    pub fn shift(&mut self, p: Pick, d: Vec3) {
        let Some(r) = self.doc.kmp.rows_mut(&p.tag).get_mut(p.row) else { return };
        if &p.tag == b"CKPT" {
            for i in 0..2 {
                if p.pt == i || p.pt > 1 { let (x, z) = (get_f32(r, i * 8) + d.x, get_f32(r, i * 8 + 4) + d.z); set_f32(r, i * 8, x); set_f32(r, i * 8 + 4, z); }
            }
        } else if let Some(a) = at_of(p) {
            let v = Vec3::from(get_vec(r, a)) + d;
            set_vec(r, a, v.into());
        }
    }
    /// Checkpoints have no height of their own; draw them at their respawn point's.
    pub fn check_y(&self, i: usize) -> f32 {
        let r = &self.doc.kmp.rows(b"CKPT")[i];
        self.doc.kmp.rows(b"JGPT").get(r[16] as usize).map_or(0., |j| get_f32(j, 4) - 300.)
    }
    /// Every grabbable point of a section.
    pub fn picks(&self, tag: Tag) -> Vec<Pick> {
        self.doc.kmp.rows(&tag).iter().enumerate().flat_map(|(row, r)| {
            let n = match &tag { b"POTI" => r.len() / 16, b"CKPT" => 3, b"CAME" if matches!(r[0], 4 | 5) => 3, _ => 1 };
            (0..n).map(move |pt| Pick { tag, row, pt })
        }).collect()
    }
    /// Points of a path section, group by group, with the groups each leads to.
    pub fn paths(&self, points: Tag, groups: Tag) -> Vec<(Vec<Vec3>, Vec<usize>)> {
        let p = self.doc.kmp.rows(&points);
        self.doc.kmp.rows(&groups).iter().map(|g| {
            let pts = (g[0] as usize..g[0] as usize + g[1] as usize).filter_map(|i| p.get(i)).map(|r| get_vec(r, 0).into()).collect();
            (pts, g[8..14].iter().filter(|x| **x != 255).map(|x| *x as usize).collect())
        }).collect()
    }
    /// The lap as CPU drivers go round it, one point about every 300 units.
    pub fn walk_lap(&self) -> Vec<Vec3> {
        let g = self.paths(*b"ENPT", *b"ENPH");
        let (mut i, mut seen, mut pts) = (0, vec![], Vec::<Vec3>::new());
        while i < g.len() && !seen.contains(&i) {
            seen.push(i);
            pts.extend(&g[i].0);
            let Some(n) = g[i].1.first() else { break };
            i = *n;
        }
        if pts.len() < 2 { return vec![]; }
        pts.push(pts[0]);
        pts.windows(2).flat_map(|w| { let n = ((w[1] - w[0]).length() / 300.).ceil().max(1.) as usize; let (a, b) = (w[0], w[1]); (0..n.min(200)).map(move |k| a.lerp(b, k as f32 / n as f32)) }).collect()
    }
    pub fn remove(&mut self, picks: &[Pick]) {
        let mut rows: Vec<Pick> = picks.to_vec();
        rows.sort_by_key(|p| std::cmp::Reverse((p.tag, p.row, p.pt)));
        rows.dedup_by_key(|p| (p.tag, p.row, if &p.tag == b"POTI" { p.pt } else { 0 }));
        for p in rows {
            let all = self.doc.kmp.rows_mut(&p.tag);
            if p.row >= all.len() { continue; }
            if &p.tag == b"POTI" && all[p.row].len() > 36 {
                let r = &mut all[p.row];
                r.drain(4 + p.pt * 16..20 + p.pt * 16);
                let n = (r.len() / 16) as u16;
                set_u16(r, 0, n);
                continue;
            }
            all.remove(p.row);
            self.renumber(p.tag, p.row, -1);
        }
    }
    /// A usable first row for a section that has none, at a place.
    pub fn first(&mut self, t: Tag, at: [f32; 3]) {
        let mut r = vec![0; if &t == b"POTI" { 36 } else { mkw_formats::kmp::row_size(&t).unwrap_or(0x48) }];
        match &t {
            b"POTI" => { set_u16(&mut r, 0, 2); set_vec(&mut r, 4, at); set_vec(&mut r, 20, [at[0] + 1000., at[1], at[2]]); set_u16(&mut r, 16, 30); set_u16(&mut r, 32, 30); }
            b"CAME" => { r[0] = 5; r[1] = 255; r[3] = 255; set_vec(&mut r, 12, at); set_f32(&mut r, 36, 50.); set_f32(&mut r, 40, 50.); set_vec(&mut r, 44, [at[0] + 2000., at[1], at[2]]); set_vec(&mut r, 56, [at[0] + 2000., at[1], at[2] + 2000.]); set_f32(&mut r, 68, 180.); }
            b"AREA" => { set_vec(&mut r, 4, at); set_vec(&mut r, 28, [0.3; 3]); r[2] = 255; r[44] = 255; r[45] = 255; }
            b"CKPT" => { for (k, v) in [(0, at[0] - 1000.), (4, at[2]), (8, at[0] + 1000.), (12, at[2])] { set_f32(&mut r, k, v); } r[17..20].fill(255); r[17] = 0; }
            _ => { set_vec(&mut r, 0, at); if matches!(&t, b"ENPT" | b"ITPT") { set_f32(&mut r, 12, 20.); } if matches!(&t, b"KTPT" | b"JGPT") { set_u16(&mut r, 24 + (&t == b"JGPT") as usize * 2, 0xFFFF); } }
        }
        self.doc.kmp.rows_mut(&t).push(r);
        if let Some(g) = group_of(t) && self.doc.kmp.rows(&g).is_empty() { let mut r = vec![255; 16]; r[..3].copy_from_slice(&[0, 1, 0]); r[8] = 0; r[14..].fill(0); self.doc.kmp.rows_mut(&g).push(r); }
    }
    /// Copies a row right after itself and returns the new one.
    pub fn insert_after(&mut self, p: Pick, change: impl FnOnce(&mut Vec<u8>)) -> Option<Pick> {
        let all = self.doc.kmp.rows_mut(&p.tag);
        if &p.tag == b"POTI" {
            let r = all.get_mut(p.row)?;
            let mut n = r.get(4 + p.pt * 16..20 + p.pt * 16)?.to_vec();
            change(&mut n);
            r.splice(20 + p.pt * 16..20 + p.pt * 16, n);
            let c = (r.len() / 16) as u16;
            set_u16(r, 0, c);
            return Some(Pick { pt: p.pt + 1, ..p });
        }
        let mut r = all.get(p.row)?.clone();
        change(&mut r);
        if &p.tag == b"CKPT" { r[17] = 255; }
        // object, area, camera and respawn numbers are referred to by others, so new ones go at the end
        let at = if group_of(p.tag).is_some() { p.row + 1 } else { all.len() };
        all.insert(at, r);
        self.renumber(p.tag, at, 1);
        Some(Pick { row: at, ..p })
    }
    /// Keeps every number that points at a row right after one was added or removed.
    pub fn renumber(&mut self, tag: Tag, at: usize, by: i32) {
        let fix = |v: i32| if v < 0 { v } else if by < 0 && v == at as i32 { -1 } else if v > at as i32 || (by > 0 && v == at as i32) { v + by } else { v };
        let k = &mut self.doc.kmp;
        let byte = |b: &mut u8, none: u8| if *b != 255 { let n = fix(*b as i32); *b = if n < 0 { none } else { n as u8 } };
        if let Some(g) = group_of(tag) {
            let mut start = 0;
            for r in k.rows_mut(&g) {
                let (f, n) = (r[0] as usize, r[1] as usize);
                if by < 0 && at >= f && at < f + n { r[1] -= 1 } else if by > 0 && at > f && at <= f + n { r[1] += 1 }
                r[0] = start as u8;
                start += r[1] as usize;
            }
        }
        match &tag {
            b"CKPT" => {
                let groups: Vec<_> = k.rows(b"CKPH").iter().map(|r| (r[0] as usize, r[1] as usize)).collect();
                for (i, r) in k.rows_mut(b"CKPT").iter_mut().enumerate() {
                    let (f, n) = groups.iter().copied().find(|(f, n)| i >= *f && i < f + n).unwrap_or((0, 0));
                    r[18] = if i == f { 255 } else { (i - 1) as u8 };
                    r[19] = if i + 1 == f + n { 255 } else { (i + 1) as u8 };
                }
            }
            b"JGPT" => {
                k.rows_mut(b"CKPT").iter_mut().for_each(|r| byte(&mut r[16], at.saturating_sub(1) as u8));
                k.rows_mut(b"JGPT").iter_mut().enumerate().for_each(|(i, r)| set_u16(r, 24, i as u16));
            }
            b"CNPT" | b"MSPT" => k.rows_mut(&tag).iter_mut().enumerate().for_each(|(i, r)| set_u16(r, 24, i as u16)),
            b"POTI" => {
                k.rows_mut(b"GOBJ").iter_mut().for_each(|r| { let v = fix(get_u16(r, 40) as i16 as i32); set_u16(r, 40, v as u16) });
                k.rows_mut(b"CAME").iter_mut().for_each(|r| byte(&mut r[3], 255));
                k.rows_mut(b"AREA").iter_mut().for_each(|r| if let Some(b) = r.get_mut(44) { byte(b, 255) });
            }
            b"CAME" => {
                k.rows_mut(b"CAME").iter_mut().for_each(|r| byte(&mut r[1], 255));
                k.rows_mut(b"AREA").iter_mut().for_each(|r| byte(&mut r[2], 255));
                // the first camera of the opening, and the one behind the course menu
                if by < 0 && let Some(s) = k.sections.iter_mut().find(|s| &s.tag == b"CAME") { let mut b = s.extra.to_be_bytes(); b.iter_mut().for_each(|x| byte(x, 0)); s.extra = u16::from_be_bytes(b); }
            }
            _ => {}
        }
    }
    pub fn problems(&self) -> Vec<crate::doctor::Found> { crate::doctor::quick(self) }
}
static COMMON: OnceLock<Archive> = OnceLock::new();
/// Files every track can use without having them.
pub fn set_common(game: &Path) {
    if let Some(a) = std::fs::read(game.join("Race/Common.szs")).ok().and_then(|b| Archive::parse(&b).ok()) { _ = COMMON.set(a); }
}
pub fn common() -> Option<&'static Archive> { COMMON.get() }
pub fn in_common(n: &str) -> bool {
    COMMON.get().is_some_and(|c| c.get(n).is_some())
}
pub fn group_of(t: Tag) -> Option<Tag> {
    match &t { b"ENPT" => Some(*b"ENPH"), b"ITPT" => Some(*b"ITPH"), b"CKPT" => Some(*b"CKPH"), _ => None }
}
pub fn at_of(p: Pick) -> Option<usize> {
    Some(match &p.tag { b"GOBJ" | b"AREA" => 4, b"POTI" => 4 + p.pt * 16, b"CAME" => [12, 44, 56][p.pt.min(2)], b"STGI" | b"CKPT" | b"ENPH" | b"ITPH" | b"CKPH" => return None, _ => 0 })
}
pub fn turn(p: Vec3, deg: Vec3, s: Vec3) -> Mat4 {
    Mat4::from_translation(p) * Mat4::from_rotation_z(deg.z.to_radians()) * Mat4::from_rotation_y(deg.y.to_radians()) * Mat4::from_rotation_x(deg.x.to_radians()) * Mat4::from_scale(s)
}
pub fn obj_name(id: u16) -> &'static str {
    objects::get(id).map_or(if matches!(id >> 12, 2 | 3 | 4 | 6) { "Condition for others" } else { "Unknown object" }, |o| &o.label)
}
/// Which of an object's files is its model in this track.
pub fn obj_model<'a>(c: &'a Course, id: u16) -> Option<(&'a String, &'a Arc<Model>)> {
    objects::get(id)?.files.iter().find_map(|f| c.models.get_key_value(f))
}
/// Every loose file in the game's own tracks and where to copy it from.
pub fn scan_parts(game: &Path) -> HashMap<String, PathBuf> {
    // the courses come first; ramps, gates and signs of missions lie elsewhere
    let all: Vec<PathBuf> = ["Race/Course", "Race/Competition/CommonObj", "Race/Course/Object", "Race/Competition", "Race/MissionRun"].iter().flat_map(|d| std::fs::read_dir(game.join(d)).into_iter().flatten().flatten()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "szs") && !p.to_string_lossy().ends_with("_d.szs")).collect();
    use rayon::prelude::*;
    let found: Vec<(PathBuf, Vec<String>)> = all.into_par_iter().filter_map(|p| { let a = Archive::parse(&std::fs::read(&p).ok()?).ok()?; Some((p, a.entries.into_iter().filter(|e| e.data.is_some()).map(|e| e.path).collect())) }).collect();
    let mut m = HashMap::new();
    for (p, names) in found { for n in names { m.entry(n).or_insert_with(|| p.clone()); } }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saving_without_a_change_keeps_every_byte() {
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game/files/Race/Course"); if !d.exists() { eprintln!("skipped: no game files here"); return; }
        let mut n = 0; let mut wrong = vec![];
        for p in std::fs::read_dir(&d).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "szs") && !p.to_string_lossy().ends_with("_d.szs")) {
            let Ok(c) = Course::open(&p) else { continue }; n += 1; if c.bytes() != std::fs::read(&p).unwrap() { wrong.push(p.file_name().unwrap().to_owned()); }
        }
        assert!(n > 30 && wrong.is_empty(), "{} of {n} differ: {wrong:?}", wrong.len());
    }
}
