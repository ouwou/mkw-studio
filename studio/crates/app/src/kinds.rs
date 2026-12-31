//! New kinds of objects: a track brings rows of its own for the game's object tables, with a model, a solid shape and reactions that belong to nothing Nintendo made.
//! The name in a row decides which part of the game's code runs the object, the file in it how it looks. A name the game doesn't know gets its general object: it stands there, is solid and plays every movement that's named like it.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use egui::Ui;
use mkw_formats::{archive::Archive, kcl, kmp::{get_u16, set_u16}, objects::{self, Object}};
use mkw_models::{brres::Brres, scene::Scene};

use crate::App;
use crate::course::{Course, common, obj_name};
use crate::nature::{FLOW, TOUCH, flow_row, table, touch_row};
use crate::theme::{icon as ic, *};

type Res<T> = Result<T, String>;
/// So many numbers the game's tables have room for.
const IDS: u16 = 756;
const MODELS: &str = "3DModels(NW4R)";
/// These look for their model by a name that's written in the game's code, so a new kind that acts like them has to share their looks.
const FIXED: [&str; 62] = ["kinoko_ud", "kinoko_bend", "itembox", "wanwan", "Hwanwan", "choropu", "choropu2", "Psea", "TruckWagon", "VolcanoPiece", "VolcanoRock1", "heyho2", "truckChimSmk", "escalator", "kart_truck", "car_body", "K_bomb_car", "K_bomb_car1", "FlamePole", "FlamePole_v", "FlamePole_v_big", "sanbo", "w_itemboxline", "VolcanoBall1", "penguin_l", "penguin_m", "penguin_s", "w_woodbox", "w_itembox", "WLfirebarGC", "WLfireringGC", "escalator_group", "begoman_spike", "venice_nami", "venice_saku", "venice_hasi", "quicksand", "hanachan", "koopaFirebar", "bblock", "MiiStatueM1", "MiiStatueM2", "MiiStatueL1", "MiiStatueL2", "MiiStatueL3", "MiiStatueP1", "MiiStatueD1", "MiiStatueD2", "MiiStatueDK1", "MiiStatueBL1", "MiiStatueBD1", "woodbox", "MiiSphinxY1", "MiiSphinxY2", "karehayama", "FireSnake", "RM_ring1", "venice_gondola", "DKship64", "DKturibashiGCc", "honeBall", "sanbo_big"];
pub fn own_looks(like: u16) -> bool { objects::ALL.get(&like).is_none_or(|o| !FIXED.contains(&o.name.as_str())) }

/// One of the track's own kinds, as its table has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Kind { pub id: u16, pub label: String, /** What its files are called. */ pub file: String, /** The object of the game whose code runs it. */ pub like: Option<u16> }
/// What a new one is made of.
#[derive(Default)]
pub struct New { pub label: String, pub like: Option<u16>, /** Its model and what it's called in there, or none to share the looks of `like`. */ pub model: Option<(Vec<u8>, String)>, /** Ground karts can drive on. */ pub ground: Option<Vec<u8>>, pub size: Option<[i16; 3]> }

fn word(b: &[u8]) -> String { String::from_utf8_lossy(&b[..b.iter().position(|x| *x == 0).unwrap_or(b.len())]).into_owned() }
/// The kinds this track adds to the game's.
pub fn list(track: &Archive) -> Vec<Kind> {
    let Some(b) = track.get(FLOW).filter(|b| b.len() > 2) else { return vec![] };
    (0..get_u16(b, 0) as usize).filter_map(|i| b.get(2 + i * 0x74..2 + (i + 1) * 0x74)).filter(|r| !objects::ALL.contains_key(&get_u16(r, 0))).map(|r| {
        let (name, file) = (word(&r[2..0x22]), word(&r[0x22..0x62])); let behind = word(&r[(0x22 + file.len() + 1).min(0x62)..0x62]);
        Kind { id: get_u16(r, 0), label: if behind.is_empty() { name.clone() } else { behind }, like: objects::ALL.iter().find(|o| o.1.name == name).map(|o| *o.0), file }
    }).collect()
}
static KNOWN: Mutex<Weak<Archive>> = Mutex::new(Weak::new());
/// Tells the rest of the studio about the kinds of the track that's open. Costs nothing while its files stay the same.
pub fn know(track: Option<&Arc<Archive>>) {
    let mut k = KNOWN.lock().unwrap_or_else(|e| e.into_inner()); let Some(a) = track else { if k.strong_count() > 0 || k.ptr_eq(&Weak::new()) { return; } *k = Weak::new(); objects::set_own(vec![]); return; };
    let w = Arc::downgrade(a); if k.ptr_eq(&w) { return; } *k = w; objects::set_own(list(a).iter().map(|k| (k.id, object(k, a), k.like)).collect());
}
fn object(k: &Kind, track: &Archive) -> Object {
    let like = k.like.and_then(|i| objects::ALL.get(&i)); let from = k.like.and_then(|i| common().and_then(|g| resource(g, i))).unwrap_or_default(); let own = |f: &String| [".brres", ".kcl"].iter().any(|e| *f == format!("{from}{e}"));
    let mut files: Vec<String> = [".brres", ".kcl"].iter().map(|e| format!("{}{e}", k.file)).filter(|f| track.get(f).is_some()).collect(); files.extend(like.into_iter().flat_map(|o| &o.files).filter(|f| from == k.file || !own(f)).filter(|f| !files.contains(f)).cloned().collect::<Vec<_>>());
    Object { name: k.file.clone(), label: k.label.clone(), group: "Made for this track".into(), files, help: match like { Some(o) => format!("Made for this track. It acts like: {}. {}", o.label, o.help), None => "Made for this track. It stands where you put it, and plays the movements in its model that are named like it. A mod in Rust can move it by its number.".into() }, settings: like.map(|o| o.settings.clone()).unwrap_or_default() }
}
fn resource(a: &Archive, id: u16) -> Option<String> { let b = a.get(FLOW)?; let at = flow_row(b, id)?; Some(word(&b[at + 0x22..at + 0x62])) }

/// Adds or takes away a row in a table with rows of `size` from `head` on; the numbers behind it say which row an object has.
fn rows(b: &[u8], head: usize, size: usize, id: u16, row: Option<&[u8]>) -> Res<Vec<u8>> {
    let n = get_u16(b, 0) as usize; let end = head + n * size; let room = IDS as usize * 2; if b.len() < end + room || id >= IDS { return Err("The game's object tables look different than expected.".into()); }
    let mut o = b[..head].to_vec(); let mut kept = 0u16; for r in b[head..end].chunks(size).filter(|r| get_u16(r, 0) != id) { o.extend(r); kept += 1; } if let Some(r) = row { o.extend(r); kept += 1; }
    set_u16(&mut o, 0, kept); let start = o.len(); o.extend(vec![0xFF; room]); for i in 0..kept as usize { let k = get_u16(&o, head + i * size) as usize; if k < IDS as usize { set_u16(&mut o, start + 2 * k, i as u16); } } o.extend(&b[end + room..]); Ok(o)
}
/// A kind's rows in all five tables, to take it to another track.
#[derive(Clone, Debug, PartialEq)]
pub struct Packed { pub kind: Kind, flow: Vec<u8>, touch: Vec<Vec<u8>> }
pub fn pack(track: &Archive, id: u16) -> Option<Packed> {
    let kind = list(track).into_iter().find(|k| k.id == id)?; let game = common()?; let f = table(track, game, FLOW).ok()?; let at = flow_row(f, id)?;
    Some(Packed { kind, flow: f[at..at + 0x74].to_vec(), touch: TOUCH.iter().map(|n| { let t = table(track, game, n).ok()?; let (at, c) = touch_row(t, id)?; Some(t[at - 2..at + 2 * c].to_vec()) }).collect::<Option<_>>()? })
}
fn put_rows(files: &mut Archive, id: u16, p: Option<&Packed>) -> Res<()> {
    let game = common().ok_or("The game's files aren't there.")?; let as_id = |r: &[u8]| { let mut r = r.to_vec(); set_u16(&mut r, 0, id); r };
    let mut l = vec![(FLOW, rows(table(files, game, FLOW)?, 2, 0x74, id, p.map(|p| as_id(&p.flow)).as_deref())?)];
    for (k, n) in TOUCH.iter().enumerate() { let t = table(files, game, n)?; let c = get_u16(t, 2) as usize; let r = p.map(|p| as_id(&p.touch[k])); if r.as_ref().is_some_and(|r| r.len() != 2 + 2 * c) { return Err(format!("{n} has another form in this track.")); } l.push((n, rows(t, 4, 2 + 2 * c, id, r.as_deref())?)); }
    for (n, b) in l { if game.get(n) == Some(&b[..]) { files.remove(n); } else { files.set(n, b); } } Ok(())
}
/// Brings a kind of another track in; one that's here already is used. Answers its number here.
pub fn give(files: &mut Archive, p: &Packed) -> Res<u16> {
    let same = |a: &Packed| a.flow[2..] == p.flow[2..] && a.touch.iter().zip(&p.touch).all(|(a, b)| a[2..] == b[2..]);
    let l = list(files); if let Some(k) = l.iter().find(|k| pack(files, k.id).is_some_and(|a| same(&a))) { return Ok(k.id); }
    let id = if l.iter().any(|k| k.id == p.kind.id) { free(files)? } else { p.kind.id }; put_rows(files, id, Some(p))?; Ok(id)
}
fn free(files: &Archive) -> Res<u16> { let game = common().ok_or("The game's files aren't there.")?; let b = table(files, game, FLOW)?; (1..IDS).rev().find(|i| !objects::ALL.contains_key(i) && flow_row(b, *i).is_none()).ok_or("The game's tables have no number left for another kind.".into()) }

/// A file name nothing else has.
fn file_name(files: &Archive, label: &str) -> String {
    let mut s: String = label.chars().filter(char::is_ascii_alphanumeric).take(16).collect::<String>().to_lowercase(); if s.is_empty() { s = "object".into(); } let taken = |n: &str| [".brres", ".kcl"].iter().any(|e| { let f = format!("{n}{e}"); files.get(&f).is_some() || crate::course::in_common(&f) || objects::ALL.values().any(|o| o.files.contains(&f)) }) || objects::ALL.values().any(|o| o.name.eq_ignore_ascii_case(n)) || list(files).iter().any(|k| k.file == n);
    if !taken(&s) { return s; } (2..).map(|i| format!("{s}{i}")).find(|n| !taken(n)).unwrap()
}
/// The first characters that fit into `n` bytes.
fn fit(s: &str, n: usize) -> &str { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1; } &s[..n] }
fn label_into(row: &mut [u8], file: &str, label: &str) { let f = &mut row[0x22..0x62]; f.fill(0); f[..file.len()].copy_from_slice(file.as_bytes()); let l = fit(label.trim(), 0x40 - file.len() - 2); f[file.len() + 1..file.len() + 1 + l.len()].copy_from_slice(l.as_bytes()); }
/// Gives a model file its new name: the model itself, its copies for the distance and its shadow, and the movements that play by themselves.
fn call(brres: &[u8], old: &str, new: &str) -> Res<Vec<u8>> {
    let mut b = Brres::parse(brres)?; let l: Vec<(String, String)> = b.files.iter().filter(|f| f.folder == MODELS || f.folder.starts_with("Anm")).filter(|f| f.name == old || f.name.strip_prefix(old).is_some_and(|r| r.starts_with('-'))).map(|f| (f.folder.clone(), f.name.clone())).collect();
    if !l.iter().any(|x| x.0 == MODELS && x.1 == old) { return Err(format!("There's no model \"{old}\" in this file.")); } for (f, n) in l { let to = format!("{new}{}", &n[old.len()..]); b.rename(&f, &n, &to)?; } Ok(b.bytes)
}
/// Adds a kind. Answers its number.
pub fn add(c: &mut Course, n: New) -> Res<u16> {
    let game = common().ok_or("The game's files aren't there.")?; let label = n.label.trim(); if label.is_empty() { return Err("Give it a name.".into()); }
    if n.model.is_none() && n.like.is_none() { return Err("It needs a model, or an object to look like.".into()); } if n.model.is_some() && let Some(o) = n.like.filter(|i| !own_looks(*i)).and_then(|i| objects::ALL.get(&i)) { return Err(format!("{} finds its model by a name in the game's own code, so a new kind that acts like it keeps its looks. Its reactions and size can still be different.", o.label)); }
    // with nothing to act like, the numbers of a tree are a good beginning
    let from = n.like.unwrap_or(322); let f = table(&c.doc.files, game, FLOW)?; let at = flow_row(f, from).ok_or("The game's tables don't know this object.")?; let mut flow = f[at..at + 0x74].to_vec();
    let file = if n.model.is_some() { file_name(&c.doc.files, label) } else { word(&flow[0x22..0x62]) }; label_into(&mut flow, &file, label);
    if n.like.is_none() { flow[2..0x22].fill(0); flow[2..2 + file.len()].copy_from_slice(file.as_bytes()); set_u16(&mut flow, 0x68, 15_000); }
    if n.ground.is_some() { set_u16(&mut flow, 0x6A, 4); } else if let Some(s) = n.size { if n.like.is_none() { set_u16(&mut flow, 0x6A, 2); } for (i, v) in s.iter().enumerate() { set_u16(&mut flow, 0x6C + 2 * i, *v as u16); } }
    let touch = TOUCH.iter().enumerate().map(|(k, n_)| { let t = table(&c.doc.files, game, n_)?; let (at, w) = touch_row(t, from).ok_or("The game's tables don't know this object.")?; let mut r = t[at - 2..at + 2 * w].to_vec(); if n.like.is_none() { let v = [24, 0, 1, 0][k]; for i in 0..w { set_u16(&mut r, 2 + 2 * i, v); } } Ok(r) }).collect::<Res<Vec<_>>>()?;
    let model = n.model.map(|(b, old)| call(&b, &old, &file)).transpose()?; let id = free(&c.doc.files)?; let files = Arc::make_mut(&mut c.doc.files);
    // ground of an object that has its own goes along under the new name
    let theirs = resource(game, from).filter(|_| n.like.is_some()).and_then(|r| files.get(&format!("{r}.kcl")).map(<[u8]>::to_vec));
    put_rows(files, id, Some(&Packed { kind: Kind { id, label: label.into(), file: file.clone(), like: n.like }, flow, touch }))?; if let Some(b) = &model { files.set(&format!("{file}.brres"), b.clone()); } if let Some(k) = n.ground.or(theirs.filter(|_| model.is_some())) { files.set(&format!("{file}.kcl"), k); }
    c.reload_models(); know(Some(&c.doc.files)); if let Some(e) = c.broken.iter().find(|b| b.starts_with(&format!("{file}."))) { return Err(e.clone()); } Ok(id)
}
/// Takes a kind away, with its objects and its files.
pub fn remove(c: &mut Course, id: u16) -> Res<usize> {
    let k = list(&c.doc.files).into_iter().find(|k| k.id == id).ok_or("Only kinds made for this track can go.")?; let l = c.doc.kmp.rows(b"GOBJ"); let on: Vec<usize> = (0..l.len()).filter(|i| !mkw_formats::cond::is_question(&l[*i]) && get_u16(&l[*i], 0) & 0x3FF == id).collect();
    let l = c.doc.kmp.rows_mut(b"GOBJ"); for i in on.iter().rev() { l.remove(*i); } let files = Arc::make_mut(&mut c.doc.files); put_rows(files, id, None)?;
    if !list(files).iter().any(|x| x.file == k.file) && !objects::ALL.values().any(|o| o.files.contains(&format!("{}.brres", k.file))) { for e in [".brres", ".kcl"] { files.remove(&format!("{}{e}", k.file)); } } c.reload_models(); know(Some(&c.doc.files)); Ok(on.len())
}
pub fn rename(c: &mut Course, id: u16, label: &str) -> Res<()> { if label.trim().is_empty() { return Err("Give it a name.".into()); } let mut p = pack(&c.doc.files, id).ok_or("Only kinds made for this track can get another name.")?; label_into(&mut p.flow, &p.kind.file.clone(), label); put_rows(Arc::make_mut(&mut c.doc.files), id, Some(&p))?; know(Some(&c.doc.files)); Ok(()) }

/// Someone's own 3D model as the looks of a new kind: the file, how large it is, and its shape as ground if karts should drive on it.
pub fn from_model(p: &Path, scale: Option<f32>, drive: bool) -> Res<((Vec<u8>, String), [i16; 3], Option<Vec<u8>>, glam::Vec3)> {
    // a model file of the game goes in as it is, with its movements
    if scale.is_none() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("brres")) { let b = std::fs::read(p).map_err(|e| e.to_string())?; let x = Brres::parse(&b)?; let size = |n: &str| Scene::from_brres(&x, Some(n)).map_or(0, |s| s.tris()); let n = x.list(MODELS).map(|f| f.name.clone()).max_by_key(|n| size(n)).ok_or("There's no model in this file.")?; let (_, s, g, all) = from_scene(&Scene::from_brres(&x, Some(&n))?, drive)?; return Ok(((b, n), s, g, all)); }
    let mut s = crate::maker::open_model(p)?; let k = scale.unwrap_or_else(|| crate::reshape::suits(&s)); s.transform(glam::Mat4::from_scale(glam::Vec3::splat(k))); from_scene(&s, drive)
}
pub fn from_scene(s: &Scene, drive: bool) -> Res<((Vec<u8>, String), [i16; 3], Option<Vec<u8>>, glam::Vec3)> {
    let mut b = Brres::empty(); s.put(&mut b, "new", 256)?; let (lo, hi) = s.bounds(); let wide = lo.x.abs().max(hi.x).max(lo.z.abs()).max(hi.z); let ground = if drive { Some(kcl::build(&crate::maker::solid(s, &Default::default()).0)?.bytes) } else { None };
    Ok(((b.bytes, "new".into()), [wide.clamp(1., 32767.) as i16, hi.y.clamp(1., 32767.) as i16, 0], ground, hi - lo))
}
/// The looks of an object of the game, to begin a new kind with.
pub fn looks_of(c: &Course, parts: &std::collections::HashMap<String, PathBuf>, game: &Path, id: u16) -> Res<(Vec<u8>, String)> {
    let b = crate::actors::object_file(c, parts, &game.join("Race/Common.szs"), id)?.1; let own = common().and_then(|g| resource(&c.doc.files, id).or_else(|| resource(g, id))).unwrap_or_default(); let x = Brres::parse(&b)?; let l: Vec<&str> = x.list(MODELS).map(|f| f.name.as_str()).collect(); let n = l.iter().find(|n| **n == own).or(l.first()).ok_or("There's no model in this object's file.")?.to_string(); Ok((b, n))
}
/// Someone's own model for a kind that acts like an object of the game. It goes into a copy of that object's file: its code asks for the movements in there by name and waits forever if they're gone.
pub fn dressed(c: &Course, parts: &std::collections::HashMap<String, PathBuf>, game: &Path, id: u16, p: &Path, scale: Option<f32>) -> Res<((Vec<u8>, String), glam::Vec3)> { let (b, n) = looks_of(c, parts, game, id)?; let (n, b, size, _) = crate::actors::object_model((n, b), p, scale)?; Ok(((b, n), size)) }
/// The page of a kind before it's made.
#[derive(Clone, Default)]
pub struct Draft { pub label: String, pub like: Option<u16>, pub model: Option<PathBuf>, pub drive: bool, pub find: String }

impl App {
    pub fn new_kind(&mut self, d: &Draft) -> Res<u16> {
        let game = self.set.files(); let c = self.course.as_ref().ok_or("No track is open")?; let mut n = New { label: d.label.clone(), like: d.like, ..Default::default() };
        match (&d.model, d.like) { (Some(p), Some(i)) => n.model = Some(dressed(c, &self.parts, &game, i, p, None)?.0), (Some(p), None) => { let (m, size, ground, _) = from_model(p, None, d.drive)?; (n.model, n.ground, n.size) = (Some(m), ground, Some(size)); } (None, Some(i)) if own_looks(i) => n.model = Some(looks_of(c, &self.parts, &game, i)?), _ => {} }
        let id = crate::shape::step(self.course.as_mut().unwrap(), format!("new kind of object: {}", d.label.trim()), |c| add(c, n))?; self.upload(); Ok(id)
    }
    /// The form for a new kind, on the page for adding objects.
    pub fn draft_ui(&mut self, ui: &mut Ui) {
        let Some(mut d) = self.draft.take() else { return }; let ctx = ui.ctx().clone(); let (mut go, mut stop) = (false, false);
        title(ui, "A new kind of object"); note(ui, "It gets its own number, model and reactions, next to everything the game has. Works in the studio's test races and distributions, and with LE-CODE.");
        row(ui, "Name", |ui| { ui.add(egui::TextEdit::singleline(&mut d.label).desired_width(180.).hint_text("Crystal")); });
        row(ui, "Acts like", |ui| { egui::ComboBox::from_id_salt("acts like").width(180.).height(420.).selected_text(d.like.map_or("Nothing: it stands there", obj_name)).show_ui(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut d.find).hint_text("Search")); let f = d.find.to_lowercase(); if ui.selectable_label(d.like.is_none(), "Nothing: it stands there").clicked() { d.like = None; ui.close(); }
            for (id, o) in objects::ALL.iter().filter(|o| o.1.label.to_lowercase().contains(&f)) { if ui.selectable_label(d.like == Some(*id), &o.label).on_hover_text(&o.help).clicked() { d.like = Some(*id); ui.close(); } }
        }); });
        let own = d.like.is_none_or(own_looks);
        if own { row(ui, "Model", |ui| { let t = d.model.as_ref().and_then(|p| p.file_name()).map_or_else(|| if d.like.is_some() { "The same looks".into() } else { "Choose...".to_owned() }, |n| n.to_string_lossy().into_owned()); if ui.button(format!("{}  {t}", ic::CUBE)).on_hover_text("A 3D model: .glb, .gltf, .obj or .brres. Without one it starts with the looks of what it acts like").clicked() && let Some(p) = rfd::FileDialog::new().add_filter("3D models", &["glb", "gltf", "obj", "brres"]).pick_file() { d.model = Some(p); } }); }
        else { d.model = None; note(ui, "This one finds its model by a name in the game's own code, so the new kind shares its looks. Its reactions and size can be different."); }
        if d.like.is_none() { ui.checkbox(&mut d.drive, "Karts can drive on it").on_hover_text("Its whole shape becomes ground and walls. Otherwise it's solid like a pillar around the model, which you can change afterwards"); } else { d.drive = false; }
        let ready = !d.label.trim().is_empty() && (d.model.is_some() || d.like.is_some()); ui.horizontal(|ui| { go = ui.add_enabled(ready, egui::Button::new(format!("{}  Make it", ic::PLUS))).clicked(); stop = ui.button("Cancel").clicked(); }); ui.add_space(8.);
        if go { match self.new_kind(&d) { Ok(id) => { self.placing = Some(id); self.say(&ctx, format!("{} is ready. Click on the track to place it", d.label.trim())); return; } Err(e) => self.say(&ctx, e) } } if !stop { self.draft = Some(d); }
    }
    /// On the page of an object: its name and end if it's the track's own kind, or a new kind from it.
    pub fn kind_ui(&mut self, ui: &mut Ui, id: u16) {
        let ctx = ui.ctx().clone(); let Some(c) = &self.course else { return }; let Some(k) = list(&c.doc.files).into_iter().find(|k| k.id == id) else {
            if objects::ALL.contains_key(&id) && ui.button(format!("{}  New kind from it", ic::PLUS)).on_hover_text("Another object that acts like this one, with its own name, model and reactions. This one stays as it is").clicked() { self.draft = Some(Draft { label: format!("{} 2", obj_name(id)), like: Some(id), ..Default::default() }); (self.adding, self.sel) = (true, vec![]); } return };
        let mut name = ui.data(|d| d.get_temp::<String>(egui::Id::unique(("kind name", id)))).unwrap_or_else(|| k.label.clone()); let mut done = false; row(ui, "Its kind is called", |ui| { let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(160.)); done = r.lost_focus(); });
        if done { ui.data_mut(|d| d.remove_temp::<String>(egui::Id::unique(("kind name", id)))); if name.trim() != k.label { let r = crate::shape::step(self.course.as_mut().unwrap(), "name a kind of object".into(), |c| rename(c, id, &name)); if let Err(e) = r { self.say(&ctx, e); } } } else if name != k.label { ui.data_mut(|d| d.insert_temp(egui::Id::unique(("kind name", id)), name)); }
        if ui.button(format!("{}  Remove this kind", ic::TRASH)).on_hover_text("With all of its objects on this track, its model and its reactions. Undo brings it back").clicked() { let r = crate::shape::step(self.course.as_mut().unwrap(), format!("remove {}", k.label), |c| remove(c, id)); self.sel.clear(); self.upload(); self.say(&ctx, r.map_or_else(|e| e, |n| format!("Gone, with {n} of them on the track"))); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rows_come_and_go() {
        let mut b = vec![0, 2]; for id in [5u16, 401] { b.extend(id.to_be_bytes()); b.extend([7; 6]); } let mut ix = vec![0xFFu8; 1512]; ix[11] = 0; ix[10] = 0; ix[802] = 0; ix[803] = 1; b.extend(ix); b.extend([9, 9]);
        let new = rows(&b, 2, 8, 755, Some(&[0x02, 0xF3, 1, 2, 3, 4, 5, 6])).unwrap(); assert_eq!((get_u16(&new, 0), new.len()), (3, b.len() + 8)); let at = 2 + 24; assert_eq!([5, 401, 755, 754].map(|i| get_u16(&new, at + 2 * i)), [0, 1, 2, 0xFFFF]); assert_eq!(new[new.len() - 2..], [9, 9]);
        assert_eq!(rows(&new, 2, 8, 755, None).unwrap(), b); assert!(rows(&b, 2, 8, 756, None).is_err());
    }
    #[test]
    fn a_name_fits_behind_the_file() { let mut r = vec![0; 0x74]; label_into(&mut r, "crystal", &"Ä".repeat(60)); assert_eq!(word(&r[0x22..0x62]), "crystal"); assert_eq!(word(&r[0x2A..0x62]).chars().count(), 27); assert_eq!(r[0x61], 0); }
    #[test]
    fn a_model_gets_another_name() {
        let mut s = Scene::default(); let m = s.mat(mkw_models::scene::Mat::plain("m", [1.; 4])); s.quad("q", m, [glam::vec3(0., 0., 0.), glam::vec3(9., 0., 0.), glam::vec3(9., 9., 0.), glam::vec3(0., 9., 0.)], [glam::Vec2::ZERO; 4], [255; 4]);
        let mut b = Brres::empty(); for n in ["old", "old-lod", "older"] { s.put(&mut b, n, 64).unwrap(); } let new = call(&b.bytes, "old", "a_longer_name").unwrap(); let x = Brres::parse(&new).unwrap(); let mut l: Vec<_> = x.list(MODELS).map(|f| f.name.clone()).collect(); l.sort(); assert_eq!(l, ["a_longer_name", "a_longer_name-lod", "older"]);
        assert_eq!(mkw_models::mdl::Mdl::read(&x, Some("a_longer_name")).unwrap().name, "a_longer_name"); assert_eq!(Scene::from_brres(&x, Some("a_longer_name")).unwrap().tris(), 2); let f = x.list(MODELS).find(|f| f.name == "a_longer_name").unwrap(); let p = f.at + u32::from_be_bytes(x.bytes[f.at + 0x48..f.at + 0x4C].try_into().unwrap()) as usize; assert_eq!(&x.bytes[p..p + 13], b"a_longer_name");
        assert!(call(&b.bytes, "gone", "x").is_err());
    }
}
