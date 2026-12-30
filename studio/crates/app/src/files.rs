//! The Game files page: every character, vehicle, object and picture on the disc, and changing them for a distribution.
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use egui::{Align2, Color32, Rect, Sense, Ui, pos2, vec2};
use glam::{Mat4, Vec3, Vec4, vec3};
use mkw_formats::archive::{Archive, yaz0_pack};
use mkw_models::{brres::{Brres, Model}, render::{Inst, Item, Renderer, Style, View}, tex::Image, tpl};

use crate::dist;
use crate::play::{CHARACTERS, SLOTS, VEHICLES};
use crate::theme::{icon as ic, *};
use crate::{App, Page};

pub const CODES: [&str; 24] = ["mr", "bpc", "wl", "kp", "bds", "ka", "bmr", "lg", "ko", "dk", "ys", "wr", "blg", "kk", "nk", "ds", "pc", "ca", "dd", "kt", "jr", "bk", "fk", "rs"];
/// Stands for the open track instead of a file of the disc.
pub const TRACK: &str = "track:";
const KINDS: [(&str, &str); 8] = [("Karts and bikes", "Every character on every vehicle, as seen in races"), ("Characters in menus", "The models on the selection screens"), ("Menus and pictures", "Everything drawn on the screen: icons, buttons, course pictures"), ("Courses", "The game's own tracks"), ("Objects and items", "Shared by all races"), ("Ceremonies and rest", "Trophies, credits and other scenes"), ("Particles", "Drift sparks, boosts, dust, explosions and everything else all races share"), ("Videos", "The title, the menus' moving pictures and the endings")];
/// One file inside the open archive.
struct Part { path: String, model: Option<(usize, Arc<Model>)>, pics: Vec<(String, u32, u32)>, bad: Option<String>, hidden: bool }
struct Open { at: String, file: Archive, own: bool, parts: Vec<Part>, min: Vec3, max: Vec3 }
#[derive(Default)]
pub struct Files {
    disc: Vec<(usize, String, String)>, looked: bool,
    kind: usize, find: String, small: bool,
    open: Option<Open>, pub bad: Option<String>,
    gpu: Option<Renderer>, tex: Option<egui::TextureId>,
    yaw: f32, pitch: f32, zoom: f32, spin: bool,
    pics: HashMap<(String, String), egui::TextureHandle>,
    pick: Option<(usize, String)>,
    shift: [f32; 3],
}
impl Files {
    /// The model file that's looked at: the shown one with the most bones.
    pub fn seen(&self) -> Option<(&str, &str, &[u8])> { let o = self.open.as_ref()?; let x = o.parts.iter().filter(|p| p.path.ends_with(".brres")).filter_map(|p| Some((!p.hidden, p.model.as_ref()?.1.bones.len(), p))).filter(|x| x.1 > 0).max_by_key(|x| (x.0, x.1))?.2; Some((&o.at, &x.path, o.file.get(&x.path)?)) }
    /// Changes how a model of that file is drawn, not the file.
    pub fn wear(&mut self, model: &str, f: impl Fn(&Model) -> Model) { let Some(path) = self.seen().map(|x| x.1.to_owned()) else { return }; if let (Some(o), Some(g)) = (&mut self.open, &mut self.gpu) && let Some((i, m)) = o.parts.iter_mut().find(|p| p.path == path && p.model.as_ref().is_some_and(|m| m.1.name == model)).and_then(|p| p.model.as_mut()) { *m = Arc::new(f(m)); g.swap_model(*i, m.clone()); } }
    pub fn open_parts(&self) -> usize { self.open.as_ref().map_or(0, |o| o.parts.len()) }
    pub fn at(&self) -> Option<String> { self.open.as_ref().map(|o| o.at.clone()) } }
/// What a file on the disc is, in words, and which group it belongs to.
pub fn describe(at: &str) -> Option<(usize, String)> {
    let (dir, file) = at.rsplit_once('/')?;
    if file.ends_with(".thp") { return Some((7, crate::film::name(at))); }
    let stem = file.strip_suffix(".szs")?;
    let who = |c: &str| CODES.iter().position(|x| *x == c).map(|i| CHARACTERS[i].0.to_owned()).or_else(|| c.contains("mii").then(|| format!("Mii ({})", if c.ends_with("_f") { "woman" } else { "man" })));
    let low = dir.to_lowercase();
    if low == "race/kart" {
        let (car, rest) = stem.split_once('-')?;
        let (code, kind) = car.split_once('_')?;
        let (kind, side) = kind.split_once('_').unwrap_or((kind, ""));
        let side = match side { "red" => ", red team", "blue" => ", blue team", _ => "" };
        let c = code.as_bytes();
        let n = if code.ends_with("df") { 0 } else { (c.get(1)?.checked_sub(b'a')? as usize + 1) * 3 } + match c[0] { b's' => 0, b'm' => 1, _ => 2 } + if kind == "bike" { 18 } else { 0 };
        let (rest, note) = if let Some(r) = rest.strip_suffix("_2") { (r, "  (two players)") } else if let Some(r) = rest.strip_suffix("_4") { (r, "  (split screen)") } else { (rest, "") };
        return Some((0, format!("{} in {}{side}{note}", who(rest).unwrap_or_else(|| rest.into()), VEHICLES.get(n).unwrap_or(&car))));
    }
    if low.starts_with("scene/model") {
        let name = match stem { "Driver" => "All characters".into(), "MiiBody" => "Mii bodies".into(), "BackModel" => "Balloons, flag, stopwatch, trophy".into(), "Earth" => "The globe".into(), _ => { let (c, t) = stem.split_once("-allkart").unwrap_or((stem, "")); format!("{}, all vehicles{}", who(c).unwrap_or_else(|| c.into()), if t == "_BT" { " (team colours)" } else { "" }) } };
        return Some((1, name));
    }
    if low.starts_with("scene/ui") { let (n, l) = stem.split_once('_').map_or((stem, ""), |x| x); return Some((2, format!("{}{}", match n { "MenuSingle" => "Single-player menus", "MenuMulti" => "Multiplayer menus", "MenuOther" => "Options and records", "Race" => "Race screen", "Title" => "Title screen", "Font" => "Letters", "Globe" => "Globe screens", "Award" => "Award ceremony", "Present" => "Ghost and mission previews", "Channel" => "Mario Kart Channel", "Event" => "Competitions", x => x }, if l.is_empty() { String::new() } else { format!("  ({l} texts)") }))); }
    if low == "race/course" { let two = stem.strip_suffix("_d"); let s = two.unwrap_or(stem); return Some((3, format!("{}{}", SLOTS.iter().find(|x| x.1 == s).map_or(s, |x| x.0), if two.is_some() { "  (split screen)" } else { "" }))); }
    if low == "race" { return Some((4, if stem == "Common" { "Items, shared objects and effects".into() } else { stem.replace('_', " ") })); }
    Some((if low.starts_with("race") { 4 } else { 5 }, stem.replace('_', " ")))
}
pub fn models(a: &Archive, b: &Brres, path: &str) -> Vec<Result<Model, String>> {
    let shared: BTreeMap<String, Arc<Image>> = if b.textures().is_empty() { a.entries.iter().filter(|e| e.path != path && e.path.ends_with(".brres")).filter_map(|e| Brres::parse(e.data.as_ref()?).ok()).flat_map(|o| o.textures().into_iter().filter_map(|t| Some((t.name.clone(), Arc::new(o.image(&t, "").ok()?)))).collect::<Vec<_>>()).collect() } else { BTreeMap::new() };
    b.list("3DModels(NW4R)").map(|f| Model::load(b, Some(&f.name), &|n| shared.get(n).cloned())).collect()
}
/// Turns the colours and makes them stronger or lighter.
pub fn recolour(i: &mut Image, [hue, sat, light]: [f32; 3]) {
    let (s, c) = (hue * std::f32::consts::TAU).sin_cos();
    for p in i.rgba.chunks_exact_mut(4) {
        let v = vec3(p[0] as f32, p[1] as f32, p[2] as f32);
        // a turn about the grey axis
        let k = Vec3::ONE / 3f32.sqrt();
        let t = v * c + k.cross(v) * s + k * k.dot(v) * (1. - c);
        let g = t.dot(vec3(0.3, 0.59, 0.11));
        let o = (Vec3::splat(g) + (t - Vec3::splat(g)) * (1. + sat)) * (1. + light);
        for n in 0..3 { p[n] = o[n].clamp(0., 255.) as u8; }
    }
}
impl Files {
    /// Nothing that was read stays, because the files have changed.
    pub fn forget(&mut self) { self.open = None; self.pics.clear(); }
    /// For the self-test: what is shown and how large it is.
    pub fn bounds(&self) -> Option<(Vec3, Vec3, Vec<String>)> { self.open.as_ref().map(|o| (o.min, o.max, o.parts.iter().filter(|p| p.model.is_some()).map(|p| format!("{}/{}{} {:?} {:?}", p.path, p.model.as_ref().unwrap().1.name, if p.hidden { " hidden" } else { "" }, p.model.as_ref().unwrap().1.min, p.model.as_ref().unwrap().1.max)).collect())) }
    /// Shows one part of the open file.
    pub fn choose(&mut self, part: &str) {
        let Some(o) = &mut self.open else { return }; let Some(i) = o.parts.iter().position(|p| p.path == part) else { return }; let hide = |m: &Option<(usize, Arc<Model>)>| m.as_ref().is_some_and(|m| m.1.name.contains("shadow") || m.1.name.contains("_lod"));
        if o.parts[i].model.is_some() && o.parts.iter().filter(|p| p.model.is_some()).count() > 4 { for p in &mut o.parts { if p.model.is_some() { p.hidden = p.path != part || hide(&p.model); } } } if let Some(n) = o.parts[i].pics.first().map(|p| p.0.clone()) { self.pick = Some((i, n)); }
    }
}
impl App {
    /// The changed copy in the distribution, else a mod's, else the game's own.
    pub fn file_source(&self, at: &str) -> (PathBuf, bool) { source(&self.set, self.cups.open.as_ref().map(|o| &o.1), at) }
    pub fn files_kind(&mut self, k: usize) { self.files.kind = k; }
    pub fn open_file(&mut self, at: &str) {
        let track = (at == TRACK).then(|| self.course.as_ref().map(|c| (*c.doc.files).clone())).flatten(); let (from, own) = self.file_source(at);
        let f = &mut self.files;
        f.pics.clear();
        f.bad = None;
        let file = match track.map_or_else(|| std::fs::read(&from).map_err(|e| e.to_string()).and_then(|b| Archive::parse(&b)), Ok) { Ok(a) => a, Err(e) => { f.bad = Some(e); f.open = None; return; } };
        if f.gpu.is_none() { f.gpu = Some(Renderer::new(&self.rs.device, &self.rs.queue)); }
        let g = f.gpu.as_mut().unwrap();
        g.clear();
        let mut parts = vec![];
        for e in &file.entries {
            let Some(d) = &e.data else { continue };
            let mut p = Part { path: e.path.clone(), model: None, pics: vec![], bad: None, hidden: false };
            if d.starts_with(b"bres") {
                match Brres::parse(d) {
                    Ok(b) => {
                        p.pics = b.textures().iter().map(|t| (t.name.clone(), t.w as u32, t.h as u32)).collect();
                        let l = models(&file, &b, &e.path);
                        let pics = std::mem::take(&mut p.pics);
                        for m in l { match m { Ok(m) => { let m = Arc::new(m); let id = g.add(m.clone()); parts.push(Part { path: e.path.clone(), hidden: m.name.contains("shadow") || m.name.contains("_lod"), model: Some((id, m)), pics: vec![], bad: None }); } Err(x) => p.bad = Some(x) } }
                        match parts.iter_mut().rev().take_while(|q| q.path == e.path).last() { Some(q) => q.pics = pics, None => { p.pics = pics; parts.push(p); } }
                    }
                    Err(x) => { p.bad = Some(x); parts.push(p); }
                }
            } else { for i in 0..tpl::count(d) { if let Ok(x) = tpl::get(d, i) { p.pics.push((i.to_string(), x.w, x.h)); } } parts.push(p); }
        }
        // an archive of separate characters shows one at a time
        let many = parts.iter().filter(|p| p.model.is_some()).count();
        if many > 4 { let mut first = true; for p in &mut parts { if p.model.is_some() { p.hidden = !first; first = false; } } }
        f.pick = None;
        f.open = Some(Open { at: at.into(), file, own, parts, min: Vec3::ZERO, max: Vec3::ZERO });
        self.frame_file();
    }
    pub fn frame_file(&mut self) {
        let Some(o) = &mut self.files.open else { return };
        let v: Vec<_> = o.parts.iter().filter(|p| !p.hidden).filter_map(|p| p.model.as_ref()).filter(|m| !m.1.verts.is_empty()).collect();
        (o.min, o.max) = v.iter().map(|m| m.1.room()).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |a, m| (a.0.min(m.0), a.1.max(m.1)));
        if v.is_empty() { (o.min, o.max) = (Vec3::ZERO, Vec3::ONE); }
        (self.files.zoom, self.files.yaw, self.files.pitch, self.files.spin) = (1., 0.7, 0.25, true);
    }
    fn part_pic(&mut self, ctx: &egui::Context, path: &str, name: &str) -> Option<egui::TextureHandle> {
        let key = (path.to_owned(), name.to_owned());
        if let Some(t) = self.files.pics.get(&key) { return Some(t.clone()); }
        let i = read_pic(&self.files.open.as_ref()?.file, path, name)?;
        let t = ctx.load_texture(format!("{path}/{name}"), egui::ColorImage::from_rgba_unmultiplied([i.w as usize, i.h as usize], &i.rgba), egui::TextureOptions::LINEAR);
        self.files.pics.insert(key, t.clone());
        Some(t)
    }
    /// Writes one changed part into the distribution's own copy of the archive.
    pub fn change_part(&mut self, ctx: &egui::Context, path: &str, data: Vec<u8>) {
        if self.files.at().as_deref() == Some(TRACK) { if self.course.is_some() { self.swap(ctx, path, data); let f = &self.files; let see = (f.yaw, f.pitch, f.zoom, f.spin, f.open.as_ref().map(|o| o.parts.iter().map(|p| p.hidden).collect::<Vec<_>>())); self.open_file(TRACK); let f = &mut self.files; (f.yaw, f.pitch, f.zoom, f.spin) = (see.0, see.1, see.2, see.3); if let (Some(o), Some(h)) = (&mut f.open, see.4) && h.len() == o.parts.len() { o.parts.iter_mut().zip(h).for_each(|(p, h)| p.hidden = h); } } return; }
        if self.cups.open.is_none() { self.look_for_dists(); }
        if self.cups.open.is_none() { self.new_dist("My Distribution"); }
        let Some(o) = &mut self.files.open else { return };
        let at = o.at.clone();
        o.file.set(path, data);
        let b = yaz0_pack(&o.file.write(), 32);
        self.keep_file(ctx, &at, b);
    }
    /// Puts a changed file into the open distribution.
    pub fn put_file(&mut self, ctx: &egui::Context, at: &str, b: &[u8]) {
        let Some((p, d)) = &mut self.cups.open else { return };
        if d.own.as_os_str().is_empty() { d.own = p.with_extension("files"); }
        // an older copy that's still open would undo this with its next change
        if self.files.open.as_ref().is_some_and(|o| o.at == at) { self.files.open = None; }
        let to = d.own.join(at);
        let name = d.name.clone();
        let r = std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string()).and_then(|()| crate::vfs::write_safely(&to, b)).and_then(|()| d.save(p));
        self.say(ctx, match r { Ok(()) => format!("Changed in {name}. The game's own files stay as they are"), Err(e) => e });
    }
    fn keep_file(&mut self, ctx: &egui::Context, at: &str, b: Vec<u8>) {
        self.shared.file = None;
        let Some((p, d)) = &mut self.cups.open else { return };
        if d.own.as_os_str().is_empty() { d.own = p.with_extension("files"); }
        let to = d.own.join(at);
        let name = d.name.clone();
        let r = std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string()).and_then(|()| crate::vfs::write_safely(&to, &b)).and_then(|()| d.save(p));
        let see = (self.files.yaw, self.files.pitch, self.files.zoom, self.files.spin, self.files.pick.clone(), self.files.open.as_ref().map(|o| o.parts.iter().map(|p| p.hidden).collect::<Vec<_>>()));
        self.open_file(at);
        (self.files.yaw, self.files.pitch, self.files.zoom, self.files.spin, self.files.pick) = (see.0, see.1, see.2, see.3, see.4);
        if let (Some(o), Some(h)) = (&mut self.files.open, see.5) && h.len() == o.parts.len() { o.parts.iter_mut().zip(h).for_each(|(p, h)| p.hidden = h); }
        self.say(ctx, match r { Ok(()) => format!("Changed in {name}. The game's own files stay as they are"), Err(e) => e });
    }
    pub fn set_part_pic(&mut self, ctx: &egui::Context, path: &str, name: &str, i: &Image) {
        let Some(o) = &self.files.open else { return };
        let go = || -> Result<Vec<u8>, String> {
            let d = o.file.get(path).ok_or("The file is gone.")?;
            if d.starts_with(b"bres") { let mut b = Brres::parse(d)?; b.set_image(name, i)?; Ok(b.bytes) } else { let mut d = d.to_vec(); tpl::set(&mut d, name.parse().unwrap_or(0), i)?; Ok(d) }
        };
        match go() { Ok(b) => self.change_part(ctx, path, b), Err(e) => self.say(ctx, e) }
    }
    pub fn files_page(&mut self, ui: &mut Ui) {
        let q = p();
        let ctx = ui.ctx().clone();
        if self.cups.open.is_none() { self.look_for_dists(); }
        if !self.files.looked {
            self.files.looked = true;
            self.files.disc = dist::disc_files(&self.set.game).into_values().filter_map(|at| { let (k, n) = describe(&at)?; Some((k, n, at)) }).collect();
            self.files.disc.sort();
        }
        if self.files.kind == 6 {
            egui::Panel::top("kinds").show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(10)).show(ui, |ui| ui.horizontal(|ui| for (i, k) in KINDS.iter().enumerate() { if ui.selectable_label(self.files.kind == i, k.0).on_hover_text(k.1).clicked() { self.files.kind = i; } }));
            self.shared_view(ui);
            return;
        }
        let mut go = None;
        egui::Panel::left("disc").default_size(360.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
            let f = &mut self.files;
            for (i, k) in KINDS.iter().enumerate() { if ui.selectable_label(f.kind == i, k.0).on_hover_text(k.1).clicked() { f.kind = i; } }
            ui.add_space(6.);
            ui.add(egui::TextEdit::singleline(&mut f.find).hint_text(format!("{}  Find", ic::MAGNIFYING_GLASS)).desired_width(f32::INFINITY));
            if matches!(f.kind, 0 | 3) { ui.checkbox(&mut f.small, "Split-screen versions too").on_hover_text("Simpler copies the game uses with several players. Change these as well if you play together"); }
            ui.add_space(4.);
            let own = self.cups.open.as_ref().map(|o| o.1.own.clone()).filter(|o| !o.as_os_str().is_empty());
            let words: Vec<String> = f.find.to_lowercase().split_whitespace().map(str::to_owned).collect();
            let l: Vec<&(usize, String, String)> = f.disc.iter().filter(|x| x.0 == f.kind && (f.small || !(x.1.contains("  (split") || x.1.contains("  (two"))) && { let n = x.1.to_lowercase(); words.iter().all(|w| n.contains(w)) }).collect();
            egui::ScrollArea::vertical().id_salt(f.kind).auto_shrink(false).show_rows(ui, 30., l.len(), |ui, rows| for i in rows {
                let (k, n, at) = l[i];
                let changed = own.as_ref().is_some_and(|o| o.join(at).is_file());
                if item(ui, [ic::CAR_PROFILE, ic::USER, ic::IMAGE, ic::FLAG_CHECKERED, ic::CUBE, ic::TROPHY, ic::CUBE, ic::FILM_STRIP][*k], if changed { q.accent } else { q.dim }, n, if changed { "changed" } else { "" }, f.open.as_ref().is_some_and(|o| o.at == *at)).on_hover_text(at).clicked() { go = Some(at.clone()); }
            });
        });
        if let Some(at) = go { if at.ends_with(".thp") { self.open_film(&at); } else { self.open_file(&at); } }
        let side = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| { egui::Panel::right("parts").default_size(380.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| add(ui)); };
        let mid = egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back));
        if self.files.kind == 7 { if self.films.open.is_some() { side(ui, &mut |ui| self.film_side(ui, &ctx)); } mid.show(ui, |ui| self.film_view(ui, &ctx)); return; }
        if self.files.at().as_deref() == Some(crate::menus::FONTS) { side(ui, &mut |ui| self.letters_side(ui, &ctx)); mid.show(ui, |ui| self.letters_view(ui)); return; }
        if self.files.kind == 2 && self.has_screens() {
            if !self.menu.off { side(ui, &mut |ui| self.menu_side(ui, &ctx)); mid.show(ui, |ui| self.menu_view(ui, &ctx)); if self.menu.off && let Some(at) = self.files.at() { self.open_file(&at); } return; }
            egui::Panel::top("menu way").show_separator_line(false).frame(egui::Frame::new().fill(q.back).inner_margin(10)).show(ui, |ui| ui.horizontal(|ui| { if ui.selectable_label(false, "Screens").on_hover_text("See and change the screens as the game draws them").clicked() { self.menu.off = false; self.menu.forget_font(); } _ = ui.selectable_label(true, "Pictures"); }));
        }
        if self.files.open.is_some() { egui::Panel::right("parts").default_size(380.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| self.parts_side(ui, &ctx)); self.motions_line(ui, &ctx); }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back)).show(ui, |ui| self.file_view(ui, &ctx));
    }
    fn file_view(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p();
        let r = ui.available_rect_before_wrap();
        if let Some(b) = &self.files.bad { ui.painter().text(r.center(), Align2::CENTER_CENTER, b, body(15.), q.bad); return; }
        let Some(o) = &self.files.open else { ui.painter().text(r.center(), Align2::CENTER_CENTER, "Pick a character, a vehicle or a menu on the left", body(16.), q.dim); return };
        let items: Vec<Item> = o.parts.iter().filter(|p| !p.hidden).filter_map(|p| p.model.as_ref()).map(|m| Item { model: m.0, at: vec![Inst { m: Mat4::IDENTITY, mark: [0.; 4] }], sky: false }).collect();
        if items.is_empty() {
            // a menu: all its pictures
            let l: Vec<(usize, String, String, u32, u32)> = o.parts.iter().enumerate().flat_map(|(i, p)| p.pics.iter().map(move |x| (i, p.path.clone(), x.0.clone(), x.1, x.2))).collect();
            if l.is_empty() { ui.painter().text(r.center(), Align2::CENTER_CENTER, "This file has no models or pictures", body(16.), q.dim); return; }
            let n = ((r.width() - 20.) / 132.).max(1.) as usize;
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 132., l.len().div_ceil(n), |ui, rows| for k in rows {
                ui.horizontal(|ui| for (i, path, name, w, h) in l.iter().skip(k * n).take(n) {
                    let (r, resp) = ui.allocate_exact_size(vec2(124., 124.), Sense::click());
                    let on = self.files.pick.as_ref().is_some_and(|x| x.0 == *i && x.1 == *name);
                    ui.painter().rect_filled(r, 8., if on || resp.hovered() { q.hover } else { q.panel });
                    if let Some(t) = self.part_pic(ctx, path, name) { let k = (104. / (*w).max(*h) as f32).min(3.); ui.painter().image(t.id(), Rect::from_center_size(r.center(), vec2(*w as f32 * k, *h as f32 * k)), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE); }
                    if on { outline(ui, r, 8., 2., q.accent); }
                    if resp.on_hover_text(format!("{path}\n{w} x {h}")).clicked() { self.files.pick = Some((*i, name.clone())); self.files.shift = [0.; 3]; }
                });
            });
            return;
        }
        let (low, high) = (o.min, o.max);
        let resp = ui.allocate_rect(r, Sense::click_and_drag());
        let moment = self.motions_time(ctx).unwrap_or(self.time); let f = &mut self.files;
        if resp.dragged() { let d = resp.drag_delta(); f.yaw -= d.x * 0.01; f.pitch = (f.pitch + d.y * 0.01).clamp(-1.5, 1.5); f.spin = false; }
        if resp.hovered() { f.zoom = (f.zoom * (1. - ctx.input(|i| i.smooth_scroll_delta.y) * 0.002)).clamp(0.1, 6.); }
        if resp.double_clicked() { f.spin = !f.spin; }
        if f.spin { f.yaw += ctx.input(|i| i.stable_dt).min(0.1) * 0.6; ctx.request_repaint(); }
        let (mid, big) = ((low + high) / 2., (high - low).length().max(1.));
        let back = vec3(f.yaw.sin() * f.pitch.cos(), f.pitch.sin(), f.yaw.cos() * f.pitch.cos());
        let eye = mid + back * big * 1.05 * f.zoom;
        let rt = (-back).cross(Vec3::Y).normalize_or(Vec3::X);
        let look = Mat4::from_cols(rt.extend(0.), rt.cross(-back).extend(0.), back.extend(0.), Vec4::W).transpose();
        let bg = if is_light() { [0.8, 0.82, 0.86, 1.] } else { [0.1, 0.11, 0.13, 1.] };
        let v = View { clip: Mat4::perspective_infinite_reverse_rh(0.75, r.width() / r.height().max(1.), big * 0.01) * Mat4::look_to_rh(eye, -back, Vec3::Y), look, eye, style: Style::Rendered, cut: 1e9, back: bg };
        let ppp = ctx.pixels_per_point();
        let (tex, fresh) = f.gpu.as_mut().unwrap().draw(0, [(r.width() * ppp) as u32, (r.height() * ppp) as u32], &v, &items, &[], &[], moment);
        if fresh || f.tex.is_none() {
            let tv = tex.create_view(&Default::default());
            let mut er = self.rs.renderer.write();
            match f.tex { Some(id) => er.update_egui_texture_from_wgpu_texture(&self.rs.device, &tv, wgpu::FilterMode::Linear, id), None => f.tex = Some(er.register_native_texture(&self.rs.device, &tv, wgpu::FilterMode::Linear)) }
        }
        ui.painter().image(f.tex.unwrap(), r, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE); let click = resp.clicked().then(|| resp.interact_pointer_pos()).flatten(); self.motions_over(ui, r, v.clip, click);
        ui.painter().text(r.left_bottom() + vec2(16., -16.), Align2::LEFT_BOTTOM, "Drag to turn, scroll to zoom, double-click to spin", body(12.5), q.dim);
    }
    fn parts_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let Some(o) = &mut self.files.open else { return };
        let at = o.at.clone();
        let (mut whole, mut reset, mut frame, mut swap, mut pick, mut alone, mut out) = (false, false, false, None, None, None, None);
        let track = at == TRACK; title(ui, &if track { self.course.as_ref().map_or("No track".into(), |c| c.name.clone()) } else { describe(&at).map_or(at.clone(), |x| x.1) });
        if track { note(ui, "The files of the open track. Changes go into it and can be undone there"); } else { note(ui, match &self.cups.open { Some((_, d)) => if o.own { format!("Changed in {}", d.name) } else { format!("Changes go into {}", d.name) }, None => "Your first change makes a distribution".into() }); ui.horizontal(|ui| {
            whole = ui.button(format!("{}  Replace all", ic::SWAP)).on_hover_text("Use a finished .szs made by someone else, such as a custom character").clicked();
            if o.own { reset = ui.button(format!("{}  Undo changes", ic::ARROW_COUNTER_CLOCKWISE)).on_hover_text("Goes back to the original of this file").clicked(); }
        }); }
        self.actor_ui(ui, ctx, &at); self.motions_side(ui, ctx);
        let Some(o) = &self.files.open else { return };
        let picked = self.files.pick.clone();
        let mut show = vec![];
        if let Some((i, name)) = &picked && let Some(x) = o.parts.get(*i) { show.push((x.path.clone(), name.clone(), x.pics.iter().find(|p| p.0 == *name).map_or((0, 0), |p| (p.1, p.2)))); }
        if let Some((path, name, size)) = show.pop() {
            ui.separator();
            head(ui, "Picture");
            if let Some(t) = self.part_pic(ctx, &path, &name) { let w = ui.available_width().min(260.); let k = (w / size.0.max(1) as f32).min(220. / size.1.max(1) as f32); ui.image((t.id(), vec2(size.0 as f32 * k, size.1 as f32 * k))); }
            note(ui, format!("{}   ·   {} x {}", if name.parse::<usize>().is_ok() { path.rsplit('/').next().unwrap_or(&path) } else { &name }, size.0, size.1));
            let img = self.files.open.as_ref().and_then(|o| read_pic(&o.file, &path, &name));
            let mut new = None;
            ui.horizontal(|ui| {
                if ui.button(format!("{}  Replace", ic::IMAGE)).on_hover_text("Any PNG or JPG. It's resized to fit").clicked() && let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "bmp"]).pick_file() {
                    match image::open(&p) { Ok(x) => new = Some(Image { w: size.0, h: size.1, rgba: x.resize_exact(size.0, size.1, image::imageops::FilterType::Lanczos3).to_rgba8().into_raw() }), Err(e) => self.say(ctx, format!("Couldn't read that picture: {e}")) }
                }
                if ui.button(format!("{}  Export", ic::EXPORT)).clicked() && let Some(i) = &img && let Some(p) = rfd::FileDialog::new().set_file_name(format!("{}.png", name)).save_file() { let r = image::save_buffer(&p, &i.rgba, i.w, i.h, image::ExtendedColorType::Rgba8); self.say(ctx, r.map_or_else(|e| e.to_string(), |()| "Exported".into())); }
            });
            head(ui, "Recolour");
            let s = &mut self.files.shift;
            slide(ui, "Hue", &mut s[0], 0.0..=1.0, "");
            slide(ui, "Colour", &mut s[1], -1.0..=1.0, "");
            slide(ui, "Brightness", &mut s[2], -0.9..=1.0, "");
            let s = *s;
            if s != [0.; 3] && let Some(mut i) = img {
                recolour(&mut i, s);
                let t = ctx.load_texture("recolour", egui::ColorImage::from_rgba_unmultiplied([i.w as usize, i.h as usize], &i.rgba), egui::TextureOptions::LINEAR);
                let k = (200. / size.0.max(1) as f32).min(140. / size.1.max(1) as f32);
                ui.image((t.id(), vec2(size.0 as f32 * k, size.1 as f32 * k)));
                if primary(ui, "Use these colours").clicked() { new = Some(i); self.files.shift = [0.; 3]; }
            }
            if let Some(i) = new { self.set_part_pic(ctx, &path, &name, &i); return; }
        }
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let n = self.files.open.as_ref().map_or(0, |o| o.parts.len());
            for i in 0..n {
                let (path, bad, model, pics) = { let x = &mut self.files.open.as_mut().unwrap().parts[i]; let mut on = !x.hidden;
                    if let Some((_, m)) = &x.model { ui.horizontal(|ui| { if ui.checkbox(&mut on, egui::RichText::new(crate::view_name(&m.name)).font(bold(14.))).on_hover_text("Show or hide it in the view").changed() { x.hidden = !on; frame = true; } if ui.small_button("Only this").clicked() { alone = Some(i); } ui.label(dim(format!("{} triangles", m.index.len() / 3))); }); }
                    (x.path.clone(), x.bad.clone(), x.model.is_some(), x.pics.clone()) };
                if let Some(b) = bad { ui.colored_label(p().bad, format!("{path}: {b}")); }
                if !model && pics.is_empty() { continue; }
                if model && path.ends_with(".brres") && !pics.is_empty() && ui.small_button(format!("{}  Replace {}", ic::SWAP, path)).on_hover_text("With another .brres that has the same models").clicked() { swap = Some(path.clone()); }
                if model && path.ends_with(".brres") && ui.small_button(format!("{}  Save as .glb", ic::EXPORT)).on_hover_text("For Blender and other 3D programs").clicked() { out = Some(path.clone()); }
                if !model { continue; }
                ui.horizontal_wrapped(|ui| for (name, w, h) in &pics {
                    let (r, resp) = ui.allocate_exact_size(vec2(64., 64.), Sense::click());
                    if let Some(t) = self.part_pic(ctx, &path, name) { ui.painter().image(t.id(), r.shrink(2.), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE); }
                    if picked.as_ref().is_some_and(|x| x.0 == i && x.1 == *name) || resp.hovered() { outline(ui, r, 4., 2., p().accent); }
                    if resp.on_hover_text(format!("{name}\n{w} x {h}")).clicked() { pick = Some((i, name.clone())); }
                });
            }
        });
        if let Some(x) = pick { self.files.pick = Some(x); self.files.shift = [0.; 3]; }
        if let Some(i) = alone && let Some(o) = &mut self.files.open { o.parts.iter_mut().enumerate().for_each(|(k, x)| x.hidden = k != i); frame = true; }
        if frame { let (y, z, s) = (self.files.yaw, self.files.pitch, self.files.spin); self.frame_file(); (self.files.yaw, self.files.pitch, self.files.spin) = (y, z, s); }
        if let Some(path) = out && let Some(p) = rfd::FileDialog::new().add_filter("glTF", &["glb"]).set_file_name(path.rsplit('/').next().unwrap_or(&path).replace(".brres", ".glb")).save_file() {
            let r = self.files.open.as_ref().map(|o| o.file.clone()).ok_or(String::new()).and_then(|a| crate::reshape::to_glb(a.get(&path).ok_or("It isn't there any more")?)).and_then(|b| crate::vfs::write_safely(&p, &b));
            self.say(ctx, r.map_or_else(|e| e, |()| format!("Saved {}", p.display())));
        }
        if let Some(path) = swap && let Some(p) = rfd::FileDialog::new().add_filter("Models", &["brres"]).pick_file() {
            match std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| Brres::parse(&b).map(|_| b)) { Ok(b) => self.change_part(ctx, &path, b), Err(e) => self.say(ctx, e) }
        }
        if whole && let Some(p) = rfd::FileDialog::new().add_filter("Wii archives", &["szs"]).pick_file() {
            if self.cups.open.is_none() { self.new_dist("My Distribution"); }
            match std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| Archive::parse(&b).map(|a| if b.starts_with(b"Yaz0") { b } else { yaz0_pack(&a.write(), 32) })) { Ok(b) => self.keep_file(ctx, &at, b), Err(e) => self.say(ctx, e) }
        }
        if reset && let Some((_, d)) = &self.cups.open { _ = std::fs::remove_file(d.own.join(&at)); self.open_file(&at); }
        if self.files.open.is_none() { self.page = Page::Files; }
    }
}
/// Where a game file comes from: the distribution's own copy, one of its mods, or the game. True if it's the distribution's own.
pub fn source(set: &crate::settings::Settings, d: Option<&dist::Dist>, at: &str) -> (PathBuf, bool) {
    if let Some(d) = d {
        let own = d.own.join(at);
        if !d.own.as_os_str().is_empty() && own.is_file() { return (own, true); }
        let disc = BTreeMap::from([(at.to_lowercase(), at.to_owned())]);
        if let Some(x) = d.mods.iter().rev().filter(|m| !m.off).find_map(|m| dist::mod_files(&m.folder, &disc).pop()) { return (x.1, false); }
    }
    (set.files().join(at), false)
}
pub fn read_pic(a: &Archive, path: &str, name: &str) -> Option<Image> {
    let d = a.get(path)?;
    if d.starts_with(b"bres") { let b = Brres::parse(d).ok()?; let t = b.textures().into_iter().find(|t| t.name == name)?; b.image(&t, "").ok() } else { tpl::get(d, name.parse().ok()?).ok() }
}
#[cfg(test)]
mod tests {
    #[test]
    fn files_have_names() {
        assert_eq!(super::describe("Race/Kart/la_bike-fk.szs").unwrap().1, "Funky Kong in Flame Runner");
        assert_eq!(super::describe("Race/Kart/mdf_kart-mr.szs").unwrap().1, "Mario in Standard Kart M");
        assert_eq!(super::describe("Race/Course/castle_course.szs").unwrap().1, "Mario Circuit");
    }
}
