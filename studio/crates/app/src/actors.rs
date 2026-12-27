//! Own characters and vehicles: one 3D model becomes every copy of it the game keeps.
use std::path::{Path, PathBuf};

use glam::{Mat4, Vec3};
use mkw_formats::archive::{Archive, yaz0_pack};
use mkw_models::{actor, brres::Brres, import, mdl::{MODELS, Mdl}, scene::Scene};
use rayon::prelude::*;

use crate::files::CODES;
use crate::jobs::Job;
use crate::play::{CHARACTERS, VEHICLES};
use crate::theme::{icon as ic, *};
use crate::{App, maker};

type Res<T> = Result<T, String>;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Who { Character(usize), Vehicle(usize) }
impl Who {
    pub fn name(self) -> &'static str { match self { Self::Character(i) => CHARACTERS[i].0, Self::Vehicle(i) => VEHICLES[i] } }
    /// Found by name, or by the short code in file names.
    pub fn find(n: &str) -> Option<Self> {
        let n = n.trim();
        CHARACTERS.iter().position(|c| c.0.eq_ignore_ascii_case(n)).or_else(|| CODES.iter().position(|c| *c == n)).map(Self::Character)
            .or_else(|| VEHICLES.iter().position(|v| v.eq_ignore_ascii_case(n)).or_else(|| (0..36).find(|i| car(*i) == n)).map(Self::Vehicle))
    }
}
/// The start of a vehicle's file names, such as `ma_kart`.
pub fn car(i: usize) -> String {
    let size = ["s", "m", "l"][i % 3]; let row = i % 18 / 3;
    format!("{size}{}_{}", if row == 0 { "df".into() } else { ((b'a' + row as u8 - 1) as char).to_string() }, if i >= 18 { "bike" } else { "kart" })
}
fn read(at: &Path) -> Res<Archive> { Archive::parse(&std::fs::read(at).map_err(|e| format!("{}: {e}", at.display()))?) }
fn bres(a: &Archive, n: &str) -> Res<Brres> { Brres::parse(a.get(n).ok_or_else(|| format!("{n} is missing."))?) }
fn names(b: &Brres) -> Vec<String> { b.list(MODELS).map(|f| f.name.clone()).collect() }
/// The first race file of a character or vehicle, the best copy there is.
fn first(who: Who) -> String { match who { Who::Character(i) => { let v = CHARACTERS[i].1 as usize; format!("Race/Kart/{}-{}.szs", car(v), CODES[i]) } Who::Vehicle(i) => { let c = CHARACTERS.iter().position(|c| c.1 as usize == i % 3).unwrap(); format!("Race/Kart/{}-{}.szs", car(i), CODES[c]) } } }
/// The game's model as a scene: a character on its bones, or a vehicle with one object for each part.
pub fn scene(source: &dyn Fn(&str) -> PathBuf, who: Who) -> Res<Scene> {
    let a = read(&source(&first(who)))?;
    match who {
        Who::Character(_) => Scene::from_brres(&bres(&a, "driver_model.brres")?, Some("model")),
        Who::Vehicle(_) => {
            let b = bres(&a, "kart_model.brres")?; let mut out = Scene::default();
            for n in names(&b).into_iter().filter(|n| n != "shadow") { let mut s = Scene::from_brres(&b, Some(&n))?; for p in &mut s.parts { p.name = n.clone(); for v in p.tris.iter_mut().flatten() { v.bones = Default::default(); } } s.joints.clear(); out.add(s); }
            Ok(out)
        }
    }
}
pub fn export(source: &dyn Fn(&str) -> PathBuf, who: Who) -> Res<Vec<u8>> { let mut s = scene(source, who)?; s.transform(Mat4::from_scale(Vec3::splat(0.01))); import::write_glb(&s) }
/// Objects called wheel or tyre become the game's turning wheels, as large as those: it puts them on the axles itself, and uses the front ones of a kart at the back too.
fn take_wheels(s: &mut Scene, old: &Brres, parts: &[String]) -> Res<Vec<(String, Scene)>> {
    let is = |n: &str| { let n = n.to_lowercase(); ["wheel", "tire", "tyre"].iter().any(|w| n.contains(w)) }; let tyres: Vec<&String> = parts.iter().filter(|p| p.starts_with("tire")).collect(); if tyres.is_empty() || s.parts.iter().any(|p| tyres.iter().any(|t| p.name.to_lowercase().starts_with(t.as_str()))) { return Ok(vec![]); }
    let (lo, hi) = s.bounds(); let mid = (lo + hi) / 2.; let mut names: Vec<String> = s.parts.iter().filter(|p| is(&p.name)).map(|p| p.name.clone()).collect(); names.sort(); names.dedup(); let kart = tyres.iter().any(|t| *t == "tire_fl"); let mut best: Vec<(String, Scene, f32)> = vec![];
    for n in names {
        let one = s.split(|_, p| p.name == n); if one.parts.is_empty() { continue; } let (a, b) = one.bounds(); let c = (a + b) / 2.;
        // all wheels in one piece can't turn, they stay with the body
        if b.x - a.x > (hi.x - lo.x) * 0.6 && kart || b.z - a.z > (hi.z - lo.z) * 0.7 { s.add(one); continue; }
        let to = if kart { if c.x >= mid.x { "tire_fl" } else { "tire_fr" } } else if c.z >= mid.z { "tire_f" } else { "tire_r" }; if !parts.iter().any(|p| p == to) { continue; }
        match best.iter_mut().find(|x| x.0 == to) { Some(x) if c.z > x.2 => (x.1, x.2) = (one, c.z), Some(_) => {} None => best.push((to.into(), one, c.z)) }
    }
    best.into_iter().map(|(n, mut w, _)| { let (a, b) = w.bounds(); let (oa, ob) = Scene::from_brres(old, Some(&n))?.bounds(); w.transform(Mat4::from_scale(Vec3::splat((ob.y - oa.y) / (b.y - a.y).max(1e-6))) * Mat4::from_translation(-(a + b) / 2.)); w.joints.clear(); for p in &mut w.parts { p.name = n.clone(); for v in p.tris.iter_mut().flatten() { v.bones = Default::default(); } } Ok((n, w)) }).collect()
}
pub struct Made { pub files: Vec<(String, Vec<u8>)>, pub notes: Vec<String> }
/// Works out every file that has to change.
pub fn replace(source: &(dyn Fn(&str) -> PathBuf + Sync), game: &Path, who: Who, s: Scene, detail: u32) -> Res<Made> {
    let all: Vec<String> = std::fs::read_dir(game.join("Race/Kart")).map_err(|e| e.to_string())?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".szs")).collect();
    let mut notes = vec![];
    let faces: usize = s.parts.iter().map(|p| p.tris.len()).sum();
    if faces > 12_000 { return Err(format!("This model has {faces} faces. The game manages about 12,000 for one of twelve racers; use Decimate in Blender first.")); }
    if faces > 5_000 { notes.push(format!("{faces} faces is a lot for one of twelve racers. If the game gets slow, aim for 3,000.")); }
    let pack = |a: Archive| yaz0_pack(&a.write(), 32);
    let mut files: Vec<(String, Vec<u8>)>;
    match who {
        Who::Character(i) => {
            let code = CODES[i];
            let main = read(&source(&first(who)))?; let b = bres(&main, "driver_model.brres")?;
            let old = Scene::from_brres(&b, Some("model"))?;
            let (body, own) = actor::fit(s, &old, false)?;
            notes.push(if own { "Your skeleton is used: it has the game's bones.".into() } else { "Hung on the game's skeleton by itself. For finer control save the original as a 3D model and use its bones.".into() });
            files = all.par_iter().filter(|n| { let r = n.trim_end_matches(".szs").split_once('-').map_or("", |x| x.1); r == code || r.strip_suffix("_2") == Some(code) || r.strip_suffix("_4") == Some(code) }).map(|n| -> Res<(String, Vec<u8>)> {
                let at = format!("Race/Kart/{n}"); let mut a = read(&source(&at))?; let mut b = bres(&a, "driver_model.brres")?;
                // copies that can't move show how the character sits on this very vehicle
                let car = n.split('-').next().unwrap_or(""); let mut seat = None;
                for m in names(&b) {
                    let still = Mdl::read(&b, Some(&m))?.bones.len() == 1;
                    if still && seat.is_none() { let z = read(&source(&format!("Race/Kart/{car}-{code}.szs")))?; let d = bres(&z, "driver_model.brres")?; let k = Mdl::read(&d, Some("model"))?; seat = Some(actor::bend(&body, &actor::pose(&k, &d, "drive")?)); }
                    actor::wear(&mut b, &m, if still { seat.as_ref().unwrap() } else { &body }, if still { detail / 2 } else { detail }, &|_| false)?;
                }
                a.set("driver_model.brres", b.bytes); Ok((at, pack(a)))
            }).collect::<Res<_>>()?;
            let at = "Scene/Model/Driver.szs"; let mut a = read(&source(at))?; let n = format!("{code}.brres");
            if let Ok(mut b) = bres(&a, &n) { for m in names(&b) { actor::wear(&mut b, &m, &body, detail * 2, &|_| false)?; } a.set(&n, b.bytes); files.push((at.into(), pack(a))); }
        }
        Who::Vehicle(i) => {
            let c = car(i); let main = read(&source(&first(who)))?; let b = bres(&main, "kart_model.brres")?; let parts = names(&b);
            // objects named like a part of the vehicle become that part, the rest is the body
            let part_of = |n: &str| { let n = n.split('.').next().unwrap_or(n).to_lowercase(); parts.iter().find(|p| **p == n || n.starts_with(&format!("{p}_")) || n.starts_with(&format!("{p}-"))).cloned().unwrap_or_else(|| "body".into()) };
            let mut s = s; let wheels = take_wheels(&mut s, &b, &parts)?; let (lo, hi) = s.bounds(); let old = Scene::from_brres(&b, Some("body"))?; let (a0, a1) = old.bounds();
            let named = s.parts.iter().any(|p| part_of(&p.name) != "body");
            // saved by the studio means metres; anything else is brought to the size of the old body
            let k = { let k = (a1.z - a0.z) / (hi.z - lo.z).max(1e-6); if named || (60.0..160.).contains(&k) { if (hi - lo).max_element() > 40. { 1. } else { 100. } } else { k } };
            s.transform(if k == 1. || k == 100. { Mat4::from_scale(Vec3::splat(k)) } else { Mat4::from_translation(((a0 + a1) / 2.).with_y(a0.y)) * Mat4::from_scale(Vec3::splat(k)) * Mat4::from_translation(-((lo + hi) / 2.).with_y(lo.y)) });
            s.joints.clear(); for v in s.parts.iter_mut().flat_map(|p| p.tris.iter_mut().flatten()) { v.bones = Default::default(); }
            let mut by: Vec<(String, Scene)> = vec![];
            for p in &parts { let one = s.split(|_, x| part_of(&x.name) == *p); if !one.parts.is_empty() { by.push((p.clone(), one)); } }
            by.extend(wheels);
            if by.is_empty() { return Err("This model has no faces.".into()); }
            notes.push(format!("New: {}. The rest of the vehicle stays as it was.", by.iter().map(|x| crate::view_name(&x.0).to_lowercase()).collect::<Vec<_>>().join(", ")));
            let body = by.iter().find(|x| x.0 == "body").map(|x| x.1.clone());
            // whole vehicles in one piece keep their old wheels, whose place only that piece knows
            let wheel = |n: &str| { let n = n.to_lowercase(); n.contains("tire") || n.contains("wheel") };
            let tints = [format!("{c}_red-"), format!("{c}_blue-")];
            files = all.par_iter().filter(|n| n.starts_with(&format!("{c}-")) || tints.iter().any(|t| n.starts_with(t))).map(|n| -> Res<(String, Vec<u8>)> {
                let at = format!("Race/Kart/{n}"); let mut a = read(&source(&at))?; let mut b = bres(&a, "kart_model.brres")?;
                for m in names(&b) { if let Some(x) = by.iter().find(|x| x.0 == m) { actor::wear(&mut b, &m, &x.1, detail, &|_| false)?; } else if m == "model_lod" && let Some(x) = &body { actor::wear(&mut b, &m, x, detail / 2, &wheel)?; } }
                a.set("kart_model.brres", b.bytes); Ok((at, pack(a)))
            }).collect::<Res<_>>()?;
            if let Some(x) = &body {
                let l: Vec<String> = std::fs::read_dir(game.join("Scene/Model/Kart")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".szs")).collect();
                let more: Vec<Option<(String, Vec<u8>)>> = l.par_iter().map(|n| -> Res<Option<_>> {
                    let at = format!("Scene/Model/Kart/{n}"); let mut a = read(&source(&at))?; let mut any = false;
                    for f in a.entries.iter().filter(|e| e.data.is_some() && e.path.rsplit('/').next().is_some_and(|p| p.strip_suffix(".brres").is_some_and(|p| p == c || p.strip_suffix("_red").or(p.strip_suffix("_blue")) == Some(&c)))).map(|e| e.path.clone()).collect::<Vec<_>>() { let mut b = bres(&a, &f)?; for m in names(&b) { actor::wear(&mut b, &m, x, detail, &wheel)?; } a.set(&f, b.bytes); any = true; }
                    Ok(any.then(|| (at, pack(a))))
                }).collect::<Res<_>>()?;
                files.extend(more.into_iter().flatten());
            }
        }
    }
    Ok(Made { files, notes })
}
#[derive(Default)]
pub struct Actors { pub job: Option<Job<Res<(Who, Made)>>>, pub notes: Vec<String> }
impl App {
    /// Who a file on the disc belongs to.
    pub fn who_is(at: &str, vehicle: bool) -> Option<Who> {
        let s = at.rsplit('/').next()?.strip_suffix(".szs")?; let (c, r) = s.split_once('-')?;
        if !at.to_lowercase().starts_with("race/kart") { return None; }
        if vehicle { let c = c.trim_end_matches("_red").trim_end_matches("_blue"); return (0..36).find(|i| car(*i) == c).map(Who::Vehicle); }
        let r = r.trim_end_matches("_2").trim_end_matches("_4"); CODES.iter().position(|x| *x == r).map(Who::Character)
    }
    pub fn give_model(&mut self, ctx: &egui::Context, who: Who, file: PathBuf, detail: u32) {
        if self.cups.open.is_none() { self.look_for_dists(); }
        if self.cups.open.is_none() { self.new_dist("My Distribution"); }
        let game = self.set.files(); let own = self.cups.open.as_ref().map(|o| o.1.own.clone()).filter(|o| !o.as_os_str().is_empty());
        self.actors.notes.clear();
        self.actors.job = Some(Job::start(ctx, format!("Putting the new {} everywhere", who.name()), move || {
            let s = maker::open_model(&file)?; let g = game.clone();
            // earlier changes of this distribution stay in
            let source = move |at: &str| -> PathBuf { if let Some(o) = &own { let p = o.join(at); if p.is_file() { return p; } } g.join(at) };
            replace(&source, &game, who, s, detail).map(|m| (who, m))
        }));
    }
    pub fn poll_actors(&mut self, ctx: &egui::Context) {
        let Some(r) = crate::jobs::finished(&mut self.actors.job) else { return };
        match r {
            Ok((who, m)) => match self.keep_files(&m.files) { Ok(name) => { self.actors.notes = m.notes; if let Some(at) = self.files.at() { self.open_file(&at); } self.say(ctx, format!("The new {} is in {name}: {} files changed", who.name(), m.files.len())); } Err(e) => self.say(ctx, e) },
            Err(e) => self.say(ctx, e),
        }
    }
    /// Puts many changed files into the open distribution at once.
    pub fn keep_files(&mut self, l: &[(String, Vec<u8>)]) -> Res<String> {
        let (p, d) = self.cups.open.as_mut().ok_or("Open a distribution first.")?;
        put_all(p, d, l)?; self.shared.file = None; Ok(d.name.clone())
    }
    /// The part of the Game files page about own models.
    pub fn actor_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, at: &str) {
        let l: Vec<Who> = [false, true].iter().filter_map(|v| Self::who_is(at, *v)).collect();
        if l.is_empty() { return; }
        head(ui, "Your own model");
        if let Some(j) = &self.actors.job { ui.horizontal(|ui| { ui.spinner(); ui.label(dim(&j.name)); }); return; }
        for w in l {
            ui.horizontal(|ui| {
                if ui.button(format!("{}  Replace {}", ic::CUBE, w.name())).on_hover_text("With a .glb, .gltf or .obj file. It goes everywhere: on every vehicle, in split screen and in the menus").clicked() && let Some(f) = rfd::FileDialog::new().add_filter("3D models", &["glb", "gltf", "obj"]).pick_file() { self.give_model(ctx, w, f, 128); }
                if ui.button(ic::EXPORT).on_hover_text(format!("Save {} as a 3D model for Blender, bones and all", w.name())).clicked() { let g = |a: &str| self.file_source(a).0; let r = export(&g, w); self.write_glb(ctx, r, &format!("{}.glb", w.name())); }
            });
        }
        for n in &self.actors.notes { note(ui, n); }
        if more(ui, "How own characters and vehicles work") { self.guide("Your own character or vehicle"); }
    }
}
pub fn put_all(p: &Path, d: &mut crate::dist::Dist, l: &[(String, Vec<u8>)]) -> Res<()> {
    if d.own.as_os_str().is_empty() { d.own = p.with_extension("files"); }
    for (at, b) in l { let to = d.own.join(at); std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?; crate::vfs::write_safely(&to, b)?; }
    d.save(p)
}
/// Puts a model in place of the ones in an object's file. Pictures and movements the game asks for by name stay.
pub fn dress_object(old: &[u8], s: &Scene) -> Res<Vec<u8>> {
    let mut b = Brres::parse(old)?; let l: Vec<String> = b.list("3DModels(NW4R)").map(|f| f.name.clone()).collect(); let size = |n: &String| Scene::from_brres(&b, Some(n)).map_or(0, |s| s.tris());
    let main = l.iter().max_by_key(|n| size(n)).ok_or("There's no model in this file.")?.clone();
    // copies for the distance look the same
    for n in l.iter().filter(|n| **n == main || (n.starts_with(&main) || main.starts_with(n.as_str())) && !n.contains("shadow")) { s.put(&mut b, n, 256)?; } Ok(b.bytes)
}
/// `--save-model <name> <out.glb>` and `--wear <name> <model> <folder for the changed files>`.
pub fn from_command_line(a: &[PathBuf]) -> Option<Res<String>> {
    let set = crate::settings::Settings::load(); let game = set.files(); let source = { let g = game.clone(); move |at: &str| g.join(at) };
    let who = |p: &PathBuf| Who::find(&p.to_string_lossy()).ok_or_else(|| format!("There's no character or vehicle called {}.", p.display()));
    match a { [k, w, out] if k == Path::new("--save-model") => Some(who(w).and_then(|w| export(&source, w)).and_then(|b| std::fs::write(out, b).map_err(|e| e.to_string())).map(|()| "saved".into())),
        [k, w, f, out] if k == Path::new("--wear") => Some(who(w).and_then(|w| replace(&source, &game, w, maker::open_model(f)?, 128)).and_then(|m| { for (at, b) in &m.files { let to = out.join(at); std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?; std::fs::write(&to, b).map_err(|e| e.to_string())?; } Ok(format!("{} files, {:?}", m.files.len(), m.notes)) })), _ => None }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_vehicles_match_their_files() { for (i, n) in [(0, "sdf_kart"), (2, "ldf_kart"), (3, "sa_kart"), (18, "sdf_bike"), (23, "la_bike"), (22, "ma_bike")] { assert_eq!(car(i), n); } assert_eq!(Who::find("Mach Bike"), Some(Who::Vehicle(22))); }
}

/// The model file of an object: the track's own copy, or the game's.
pub fn object_file(c: &crate::course::Course, parts: &std::collections::HashMap<String, PathBuf>, common: &Path, id: u16) -> Res<(String, Vec<u8>)> {
    let o = mkw_formats::objects::get(id).ok_or("The studio doesn't know this object.")?; let f = o.files.iter().find(|f| f.ends_with(".brres")).ok_or_else(|| format!("{} has no model.", o.label))?;
    let b = match c.doc.files.get(f) { Some(b) => b.to_vec(), None => read(parts.get(f).map_or(common, |p| p))?.get(f).ok_or("The game's own model wasn't found.")?.to_vec() }; Ok((f.clone(), b))
}
/// Puts someone's own 3D model in the place of an object's: the file, how large it is and how many faces it has.
pub fn object_model(old: (String, Vec<u8>), model: &Path, scale: Option<f32>) -> Res<(String, Vec<u8>, Vec3, usize)> {
    let mut s = crate::maker::open_model(model)?; let k = scale.unwrap_or_else(|| crate::reshape::suits(&s)); s.transform(Mat4::from_scale(Vec3::splat(k))); let (lo, hi) = s.bounds(); Ok((old.0, dress_object(&old.1, &s)?, hi - lo, s.tris()))
}
