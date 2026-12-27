//! Menu screens without any window: open them, draw them as the game does, change them. The Menus page and outside tools both use this.
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use glam::{Mat4, Vec2, vec2, vec3};
use mkw_formats::{archive::{Archive, yaz0_pack}, bmg::{Bmg, plain}};
use mkw_models::{font::Font, layout::{Anim, Canvas, Control, Layout, Shelf, Spot}, tex::Image, tpl};

type Res<T> = Result<T, String>;
pub const SINGLE: &str = "button/ctrl/SingleTop.brctr";
pub const FONTS: &str = "Scene/UI/Font.szs";
/// The menu files that share parts with each other.
pub const FILES: [&str; 10] = ["MenuSingle", "MenuMulti", "MenuOther", "Race", "Title", "Award", "Event", "Globe", "Present", "Channel"];
/// A menu file together with the file of its language, which holds words and pictures with words on them.
pub struct Menu { pub at: String, base: (String, Archive, bool), lang: Option<(String, Archive, bool)>, fonts: HashMap<String, Arc<Font>>, words: HashMap<(String, u32), String>, pics: BTreeMap<String, Arc<Image>> }
/// One drawn copy of a control: which one, and its panes.
#[derive(Clone, Debug)]
pub struct Piece { pub control: String, pub variant: usize, pub spots: Vec<Spot>, pub mine: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look { pub wide: bool, pub time: f32, /** The rest of the screen around it: background, bars, the Back button. */ pub around: bool, /** Show it as if it were chosen. */ pub picked: Option<usize> }
impl Default for Look { fn default() -> Self { Self { wide: true, time: 0., around: true, picked: None } } }
pub fn screen_size(wide: bool) -> Vec2 { vec2(if wide { 832. } else { 608. }, 456.) }
fn stem(p: &str) -> &str { p.rsplit('/').next().unwrap_or(p).rsplit_once('.').map_or(p, |x| x.0) }
fn folder(p: &str) -> &str { p.split('/').next().unwrap_or("") }
/// Turns a name such as `MenuObiTitleText` into words.
pub fn words(n: &str) -> String {
    let mut o = String::new(); let mut low = false;
    for c in n.replace("common_", "").chars() { if c == '_' { o.push(' '); low = false; continue; } if c.is_uppercase() && low { o.push(' '); } low = c.is_lowercase() || c.is_ascii_digit(); o.push(if o.is_empty() { c.to_ascii_uppercase() } else { c }); }
    for (a, b) in [("Obi", "bar"), ("Dpd Pointer", "Hand pointer"), ("Pad ", "Controller "), ("VSSetting", "VS setting"), ("NULL", "(empty)")] { o = o.replace(a, b); } o
}
impl Menu {
    pub fn open(source: &dyn Fn(&str) -> PathBuf, at: &str) -> Res<Self> {
        let read = |at: &str| -> Res<Archive> { let p = source(at); Archive::parse(&std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?) };
        let (main, own) = match at.strip_suffix(".szs").and_then(|x| x.rsplit_once('_')).filter(|x| x.1.len() == 1) { Some((b, l)) => (format!("{b}.szs"), Some(l.to_owned())), None => (at.to_owned(), None) };
        let lang = own.iter().map(String::as_str).chain(["U", "E", "J", "K"]).find_map(|l| { let n = main.replace(".szs", &format!("_{l}.szs")); read(&n).ok().map(|a| (n, a, false)) });
        let mut s = Self { at: at.into(), base: (main.clone(), read(&main)?, false), lang, fonts: HashMap::new(), words: HashMap::new(), pics: BTreeMap::new() };
        if let Ok(f) = read(FONTS) { for e in &f.entries { if let Some(d) = &e.data && let Ok(x) = Font::parse(d) { s.fonts.insert(e.path.rsplit('/').next().unwrap().into(), Arc::new(x)); } } }
        if let Some(l) = s.lang.take() { s.read_words(&l.1); s.lang = Some(l); } let mut pics = BTreeMap::new();
        for e in s.all() { if e.0.ends_with(".tpl") && let Ok(i) = tpl::get(e.1, 0) { pics.insert(e.0.to_owned(), Arc::new(i)); } } s.pics = pics;
        Ok(s)
    }
    fn all(&self) -> impl Iterator<Item = (&str, &[u8])> { [Some(&self.base), self.lang.as_ref()].into_iter().flatten().flat_map(|f| f.1.entries.iter().filter_map(|e| Some((e.path.as_str(), e.data.as_deref()?)))) }
    pub fn get(&self, at: &str) -> Option<&[u8]> { self.lang.as_ref().and_then(|l| l.1.get(at)).or_else(|| self.base.1.get(at)) }
    fn read_words(&mut self, f: &Archive) { for e in &f.entries { if let (Some(d), Some(n)) = (&e.data, e.path.strip_suffix(".bmg")) && let Ok(b) = Bmg::parse(d) { for m in b.list { if let Some(t) = m.text { self.words.insert((n.rsplit('/').next().unwrap().into(), m.id), t.split('\n').map(plain).collect::<Vec<_>>().join("\n")); } } } } }
    /// Uses a distribution's own words where it has any. Keys are as in the distribution file: `Menu/7D1`.
    pub fn with_words(mut self, own: &BTreeMap<String, String>) -> Self { for (k, t) in own { if let Some((f, id)) = k.split_once('/') && let Ok(id) = u32::from_str_radix(id, 16) { self.words.insert((f.into(), id), plain(t)); } } self }
    pub fn word(&self, file: &str, id: u32) -> Option<&String> { self.words.get(&(file.to_owned(), id)).or_else(|| ["Common", "Menu", "Race"].iter().find_map(|f| self.words.get(&((*f).to_owned(), id)))) }
    fn list(&self, end: &str) -> Vec<String> { let mut l: Vec<String> = self.all().filter(|e| e.0.ends_with(end)).map(|e| e.0.to_owned()).collect(); l.sort(); l.dedup(); l }
    pub fn controls(&self) -> Vec<String> { self.list(".brctr") }
    pub fn layouts(&self) -> Vec<String> { self.list(".brlyt") }
    pub fn pictures(&self) -> Vec<(String, u32, u32)> { self.pics.iter().map(|(n, i)| (n.clone(), i.w, i.h)).collect() }
    pub fn picture(&self, at: &str) -> Option<&Arc<Image>> { self.pics.get(at) }
    pub fn font_names(&self) -> Vec<String> { let mut l: Vec<_> = self.fonts.keys().cloned().collect(); l.sort(); l }
    pub fn control(&self, at: &str) -> Res<Control> { Control::parse(self.get(at).ok_or_else(|| format!("There's no {at} in {}.", self.at))?) }
    pub fn layout(&self, at: &str) -> Res<Layout> { Layout::parse(self.get(at).ok_or_else(|| format!("There's no {at} in {}.", self.at))?) }
    pub fn anim(&self, at: &str) -> Res<Anim> { Anim::parse(self.get(at).ok_or_else(|| format!("There's no {at} in {}.", self.at))?) }
    pub fn layout_of(&self, control: &str, c: &Control) -> String { format!("{}/blyt/{}.brlyt", folder(control), c.layout) }
    /// The movements made for a layout: those its controls name and those named after it.
    pub fn anims_of(&self, layout: &str) -> Vec<String> { let n = format!("{}/anim/{}", folder(layout), stem(layout)); self.list(".brlan").into_iter().filter(|a| a.starts_with(&n)).collect() }
    /// The controls that show a layout.
    pub fn users(&self, layout: &str) -> Vec<String> { self.controls().into_iter().filter(|c| self.control(c).is_ok_and(|x| self.layout_of(c, &x) == layout)).collect() }
    pub fn shelf(&self, folder_: &str) -> Shelf {
        let mut s = Shelf { pics: HashMap::new(), fonts: self.fonts.clone() };
        for own in [false, true] { for (n, i) in &self.pics { if (folder(n) == folder_) == own { s.pics.insert(n.rsplit('/').next().unwrap().into(), i.clone()); } } } s
    }
    pub fn set(&mut self, at: &str, data: Vec<u8>) { if at.ends_with(".tpl") && let Ok(i) = tpl::get(&data, 0) { self.pics.insert(at.into(), Arc::new(i)); } let f = match &mut self.lang { Some(l) if l.1.get(at).is_some() => l, _ => &mut self.base }; f.1.set(at, data); f.2 = true; }
    pub fn set_font(&mut self, name: &str, f: Font) { self.fonts.insert(name.into(), Arc::new(f)); }
    /// The files that were changed since the last time, packed.
    pub fn pack(&mut self) -> Vec<(String, Vec<u8>)> { [Some(&mut self.base), self.lang.as_mut()].into_iter().flatten().filter(|f| f.2).map(|f| { f.2 = false; (f.0.clone(), yaz0_pack(&f.1.write(), 32)) }).collect() }
    pub fn files(&self) -> Vec<String> { [Some(&self.base), self.lang.as_ref()].into_iter().flatten().map(|f| f.0.clone()).collect() }
    /// Puts a picture into the file, new or in place of an old one. Big ones shrink to what the console takes.
    pub fn add_picture(&mut self, folder_: &str, name: &str, i: &Image) -> Res<String> {
        let clean: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).take(40).collect(); let file = format!("{clean}.tpl");
        let (w, h) = (i.w.clamp(4, 1024).next_multiple_of(4), i.h.clamp(4, 1024).next_multiple_of(4)); let i = if (w, h) == (i.w, i.h) { i.clone() } else { i.resized(w, h) };
        let soft = i.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0 && p[3] < 255);
        self.set(&format!("{folder_}/timg/{file}"), tpl::make(&i, if soft { 6 } else { 5 })?); Ok(file)
    }
    /// The state a layout is in on a screen: faded in, not chosen, its loops running.
    fn ready(&self, l: &mut Layout, control: &str, c: &Control, time: f32, picked: bool) {
        for g in &c.moves {
            let has = |f: &dyn Fn(&str) -> bool| g.list.iter().find(|m| f(&m.0.to_lowercase()));
            let (m, at) = if picked && let Some(m) = has(&|n| n == "select" || n == "selected") { (m, time) } else if let Some(m) = has(&|n| n == "free") { (m, time) } else if let Some(m) = has(&|n| n == "loop" || n.ends_with("loop")) { (m, time) } else if let Some(m) = has(&|n| n == "in" || n.ends_with("in")) { (m, 1e6) } else if let Some(m) = g.list.first() { (m, 0.) } else { continue };
            if let Ok(a) = self.anim(&format!("{}/anim/{}", folder(control), m.1)) { a.pose(l, at * if m.2 > 0. { m.2 } else { 1. }); }
        }
    }
    /// What stands around a control on a menu screen, behind and in front.
    fn around(&self, control: &str) -> (Vec<&'static str>, Vec<&'static str>) {
        if self.at.contains("Race") || self.at.contains("Title") || !["button", "control"].contains(&folder(control)) { return (vec![], vec![]); }
        let have = |l: &[&'static str]| l.iter().filter(|x| **x != control && self.get(x).is_some()).copied().collect();
        (have(&["bg/ctrl/MenuBG.brctr", "bg/ctrl/MenuObiTop.brctr", "bg/ctrl/MenuObiBottom.brctr"]), have(&["button/ctrl/Back.brctr"]))
    }
    /// Draws a control as it stands on the screen, every copy of it.
    pub fn draw_control(&self, control: &str, now: Option<&Control>, look: &Look, zoom: f32) -> Res<(Image, Vec<Piece>)> {
        let mut c = Canvas::new(screen_size(look.wide), zoom, [26, 32, 44, 255]); let mut out = vec![];
        let (behind, front) = if look.around { self.around(control) } else { (vec![], vec![]) };
        for (at, mine) in behind.into_iter().map(|x| (x, false)).chain([(control, true)]).chain(front.into_iter().map(|x| (x, false))) {
            let own; let k = match now { Some(n) if mine => n, _ => { own = match self.control(at) { Ok(x) => x, Err(e) if mine => return Err(e), _ => continue }; &own } };
            let path = self.layout_of(at, k); let base = match self.layout(&path) { Ok(l) => l, Err(e) if mine => return Err(e), _ => continue }; let shelf = self.shelf(folder(at));
            for (i, v) in k.variants.iter().enumerate() {
                if !mine && i > 0 { break; }
                let mut l = base.clone(); self.ready(&mut l, at, k, look.time, mine && look.picked == Some(i));
                for (pane, pic) in k.pics.iter().skip(v.pics.0).take(v.pics.1) { let m = l.root.find(pane).and_then(|p| p.material()); let t = l.picture(&format!("{pic}.tpl")); if let Some(m) = m.and_then(|m| l.mats.get_mut(m)) { m.set_picture(0, t); } }
                let say: Vec<(String, String)> = k.words.iter().skip(v.words.0).take(v.words.1).filter_map(|(p, id)| Some((p.clone(), self.word(&k.texts, *id)?.clone()))).collect();
                let [x, y, z, sx, sy] = v.place[look.wide as usize];
                let spots = c.draw(&l, &shelf, Mat4::from_translation(vec3(x, y, z)) * Mat4::from_scale(vec3(sx, sy, 1.)), 1., &|p| say.iter().find(|s| s.0 == p).or_else(|| say.iter().find(|s| s.0.is_empty())).map(|s| s.1.clone()));
                out.push(Piece { control: at.into(), variant: i, spots, mine });
            }
        }
        Ok((c.image, out))
    }
    /// Draws one layout by itself, perhaps at a moment of a movement, with the words its first control gives it.
    pub fn draw_layout(&self, at: &str, now: &Layout, anim: Option<(&Anim, f32)>, zoom: f32) -> (Image, Vec<Spot>) {
        let mut l = now.clone(); if let Some((a, t)) = anim { a.pose(&mut l, t); }
        let say: Vec<(String, String)> = self.users(at).first().and_then(|c| self.control(c).ok()).map(|k| { let v = k.variants.first().map_or((0, 0), |v| v.words); k.words.iter().skip(v.0).take(v.1).filter_map(|(p, id)| Some((p.clone(), self.word(&k.texts, *id)?.clone()))).collect() }).unwrap_or_default();
        let mut c = Canvas::new(l.size().max(vec2(64., 64.)), zoom, [26, 32, 44, 255]);
        let s = c.draw(&l, &self.shelf(folder(at)), Mat4::IDENTITY, 1., &|p| say.iter().find(|s| s.0 == p).or_else(|| say.iter().find(|s| s.0.is_empty())).map(|s| s.1.clone())); (c.image, s)
    }
}
/// Puts the same change into every other menu file that has the same part, as the game keeps many copies. Returns the packed files.
pub fn spread(source: &(dyn Fn(&str) -> PathBuf + Sync), from: &[String], parts: &[(String, Option<Vec<u8>>, Vec<u8>)]) -> Res<Vec<(String, Vec<u8>)>> {
    use rayon::prelude::*;
    let l: Vec<Res<Option<(String, Vec<u8>)>>> = FILES.par_iter().flat_map(|f| ["", "_U", "_M", "_Q", "_E", "_F", "_G", "_I", "_S", "_J", "_K"].par_iter().map(move |l| format!("{f}{l}"))).map(|f| {
        let at = format!("Scene/UI/{f}.szs"); let p = source(&at); if from.contains(&at) || !p.is_file() { return Ok(None); }
        let mut a = Archive::parse(&std::fs::read(&p).map_err(|e| e.to_string())?)?; let mut any = false;
        // a new picture only goes where the layout that uses it goes
        for (n, was, now) in parts { if let Some(w) = was && a.get(n) == Some(&w[..]) { a.set(n, now.clone()); any = true; } }
        if !any { return Ok(None); }
        for (n, was, now) in parts { if was.is_none() && a.get(n).is_none() { a.set(n, now.clone()); } }
        Ok(Some((at, yaz0_pack(&a.write(), 32))))
    }).collect();
    Ok(l.into_iter().collect::<Res<Vec<_>>>()?.into_iter().flatten().collect())
}
#[cfg(test)]
mod tests { #[test] fn names_become_words() { assert_eq!(super::words("MenuObiTitleText"), "Menu bar Title Text"); assert_eq!(super::words("common_w017_message"), "W017 message"); } }
