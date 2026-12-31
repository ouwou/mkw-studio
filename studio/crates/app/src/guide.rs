//! The Guide: everything about the game in plain words. Written pages come from `data/guide.md`; pages about courses,
//! objects, surfaces, items, vehicles and characters are made from the studio's own tables and the player's own game.
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use egui::{Color32, Rect, RichText, Sense, Ui, pos2, vec2};
use glam::{Mat4, Vec3, Vec4, vec3};
use mkw_formats::{archive::Archive, kcl::SURFACES, kmp::{self, Kind}, objects};
use mkw_models::{brres::{Brres, Model}, render::{Inst, Item, Renderer, Style, View}};
use serde::Deserialize;

use crate::play::{CHARACTERS, SLOTS, VEHICLES};
use crate::rules::{ITEMS, STATS, WHO};
use crate::theme::{icon as ic, *};
use crate::{App, Page};

#[derive(Deserialize)]
struct Use { game: Vec<String>, tracks: u32, slots: BTreeMap<u8, u32>, settings: BTreeMap<usize, BTreeMap<i16, u32>> }
/// How the game's courses and thousands of custom tracks use things, counted once with `--study`.
#[derive(Deserialize)]
struct Study { tracks: u32, objects: BTreeMap<u16, Use>, surfaces: BTreeMap<u16, (u32, BTreeMap<u16, u32>, Vec<String>)>, slots: BTreeMap<u8, u32> }
static STUDY: LazyLock<Study> = LazyLock::new(|| serde_json::from_str(include_str!("../data/usage.json")).expect("usage table"));

/// Courses by slot: cup, and what only works or sounds there.
const CUPS: [&str; 8] = ["Mushroom Cup", "Flower Cup", "Star Cup", "Special Cup", "Shell Cup", "Banana Cup", "Leaf Cup", "Lightning Cup"];
const ORDER: [u8; 32] = [8, 1, 2, 4, 0, 5, 6, 7, 9, 15, 11, 3, 14, 10, 12, 13, 16, 20, 25, 26, 27, 31, 23, 18, 21, 30, 29, 17, 24, 22, 19, 28];
const ARENAS: [(&str, &str); 10] = [("Block Plaza", "block_battle"), ("Delfino Pier", "venice_battle"), ("Funky Stadium", "skate_battle"), ("Chain Chomp Wheel", "casino_battle"), ("Thwomp Desert", "sand_battle"), ("SNES Battle Course 4", "old_battle4_sfc"), ("GBA Battle Course 3", "old_battle3_gba"), ("N64 Skyscraper", "old_matenro_64"), ("GCN Cookie Land", "old_CookieLand_gc"), ("DS Twilight House", "old_House_ds")];
/// Object, courses it needs, and what's missing elsewhere.
const BOUND: [(u16, &[u8], &str); 27] = [
    (316, &[25], "only a picture elsewhere: not solid, never falls"), (367, &[25], "only a picture elsewhere: not solid, never falls"), (368, &[25], "only a picture elsewhere: not solid, never falls"),
    (206, &[31], "does nothing elsewhere"), (234, &[31], "does nothing elsewhere, and needs the ship too"),
    (114, &[9, 10, 21, 31], "not reliable elsewhere"), (420, &[9, 10, 21, 31], "not reliable elsewhere"), (324, &[9, 10, 21, 31], "can't be knocked over elsewhere"),
    (356, &[10], "never opens for cars elsewhere"), (19, &[10], "no splash elsewhere"), (23, &[27], "nobody freezes elsewhere"),
    (5, &[15, 10, 20, 29], "silent elsewhere"), (14, &[15, 10, 20, 29], "silent elsewhere"), (6, &[15, 10, 29], "silent elsewhere"), (9, &[15, 10, 29], "silent elsewhere"),
    (8, &[5, 9, 16, 22], "silent elsewhere"), (11, &[5, 9, 16, 22], "silent elsewhere"), (10, &[16, 23], "silent elsewhere"), (12, &[19], "silent elsewhere"), (13, &[8, 4, 6, 9, 26], "silent elsewhere"), (21, &[8, 9], "silent elsewhere"),
    (507, &[4], "works, but silent elsewhere"), (214, &[3], "works, but silent elsewhere"), (508, &[3], "works, but silent elsewhere"),
    (215, &[27], "works, but silent elsewhere"), (408, &[19], "works, but silent elsewhere"), (407, &[16], "works, but without its splash sound elsewhere")];
const TAGS: [&[u8; 4]; 12] = [b"KTPT", b"CKPT", b"JGPT", b"ENPT", b"ITPT", b"CNPT", b"MSPT", b"CAME", b"AREA", b"POTI", b"GOBJ", b"STGI"];
const SECTIONS: [&str; 12] = ["Start position", "Checkpoints", "Respawn points", "CPU path points", "Item path points", "Cannon targets", "Battle finish points", "Cameras", "Areas", "Routes", "Objects", "Track settings"];
const MORE: [&str; 12] = [
    "All 12 karts line up behind this one point. Turn it so its arrow points down the road, and leave enough flat road behind it.",
    "A checkpoint is a line across the whole road. Make it wider than the road, so nobody can drive past its end. Neighbouring lines must not cross each other. [[How laps are counted]] explains key checkpoints.",
    "Place them a little above the road, facing the right way, before anything dangerous. Each checkpoint names one. The arrow is the direction you look when you come back.",
    "Put them where a good driver would drive, about every 1,000 to 3,000 units, closer in curves. Groups join into rings; a group can lead to several others for shortcuts.",
    "Usually a copy of the CPU path, kept in the middle of the road and a little above it. Red shells leave it only to hit someone.",
    "A cannon needs two things: a target here and a [[Cannon]] surface whose variant is the target's number.",
    "Where players stand after a battle. Races don't use it.",
    "The opening flight over the track is a chain of cameras: each names the next one. Replays switch cameras when karts drive through camera areas. A track without cameras plays, but its opening shows nothing useful.",
    "An area is an invisible box or cylinder. What it does depends on its kind: switch replay cameras, change the [[Fog]] or the [[Glow (bloom)]], move the road, or count as falling.",
    "A route is a line of points that something follows: a Goomba, a car, a camera, a moving road. The numbers at each point mean different things for different users: often the speed, or how long to wait.",
    "Everything that stands or moves on a track besides the road itself. Each object has up to eight settings of its own; find its page here to see what they do. Most objects need their model file inside the track; the studio copies it for you.",
    "Laps, starting side and the sun's glare."];
const ITEM_HELP: [&str; 19] = [
    "Flies straight and bounces off walls. Hold it behind you to block another shell.", "Follows the road and then the driver in front of you.", "Whoever drives over it spins out. Throw it forward or drop it.", "Looks like an item box, but knocks you over.",
    "A short burst of speed, also over grass.", "Three mushrooms, used one by one.", "Explodes after a while or on contact.", "Flies to the leader and explodes.", "Shrinks everyone else and makes them drop their items.", "Nothing can hurt you, you're faster, and you knock others over.",
    "As many mushrooms as you can press within a few seconds.", "Makes you huge: you flatten others.", "Ink on the screens of everyone in front of you.", "Shakes the ground: everyone in front who doesn't jump in time spins out.", "Speeds you up, then shrinks you, unless you pass it on by touching someone.",
    "Turns you into a bullet that flies along the road by itself.", "Three green shells that circle around you.", "Three red shells that circle around you.", "Three bananas trailing behind you."];
const CATS: [&str; 11] = ["Start here", "Making tracks", "How racing works", "The game's files", "Parts of a track", "Courses", "Objects", "Road surfaces", "Items", "Vehicles", "Characters"];
const ICONS: [&str; 11] = [ic::BOOK_OPEN, ic::PENCIL_SIMPLE, ic::FLAG_CHECKERED, ic::FILE, ic::MAP_PIN, ic::GLOBE, ic::CUBE, ic::ROAD_HORIZON, ic::GIFT, ic::MOTORCYCLE, ic::USER];

pub struct Article { pub title: String, cat: usize, group: &'static str, low: String, pub body: String, object: Option<u16> }
impl Article { pub fn kind(&self) -> &'static str { CATS[self.cat] } pub fn has(&self, w: &str) -> bool { self.low.contains(w) } }
/// Every page of the guide, in the order it's shown.
pub fn articles() -> Vec<Article> { let mut all = written(); all.extend(made()); for a in &mut all { a.low = format!("{}\n{}\n{}", a.title, a.low, a.body.replace("[[", "").replace("]]", "").replace("**", "")).to_lowercase(); } all }
#[derive(Default)]
pub struct Guide {
    all: Vec<Article>, find: String, at: usize, past: Vec<usize>, looked: bool, top: bool,
    gpu: Option<Renderer>, tex: Option<egui::TextureId>, shown: Option<u16>, model: Option<(usize, Vec3, Vec3)>, yaw: f32,
}
fn course_of(file: &str) -> Option<&'static str> { SLOTS.iter().find(|s| s.1 == file).map(|s| s.0).or_else(|| ARENAS.iter().find(|a| a.1 == file).map(|a| a.0)) }
/// The game's object and course names, tidied for a list of links.
fn course_links(files: &[String]) -> String {
    let mut out: Vec<String> = files.iter().filter_map(|f| course_of(f).or_else(|| course_of(f.trim_end_matches("_b")))).map(|n| format!("[[{n}]]")).collect();
    out.dedup();
    out.join(", ")
}
fn obj_title(id: u16) -> String {
    let l = &objects::get(id).map_or_else(|| format!("Object {id}"), |o| o.label.clone());
    if objects::ALL.iter().filter(|o| o.1.label == *l).count() > 1 { format!("{l} ({id})") } else { l.clone() }
}
/// The page about a part of the layout file.
pub fn section(tag: &[u8; 4]) -> Option<&'static str> { TAGS.iter().position(|t| *t == tag).map(|i| SECTIONS[i]) }
/// The rule for an object that only works on some courses, in words.
pub fn bound(id: u16) -> Option<String> {
    let b = BOUND.iter().find(|b| b.0 == objects::base(id))?;
    Some(format!("Works fully only when the track stands in for {}: {}.", b.1.iter().map(|s| format!("[[{}]]", SLOTS[*s as usize].0)).collect::<Vec<_>>().join(", "), b.2))
}
fn percent(n: u32) -> String { let p = n as f32 / STUDY.tracks as f32 * 100.; if p >= 1. { format!("{p:.0}%") } else if n > 0 { "less than 1%".into() } else { "none".into() } }

pub fn written() -> Vec<Article> {
    let (mut out, mut cat) = (Vec::<Article>::new(), 0);
    let mut bounds = String::new();
    for b in BOUND { bounds += &format!("- [[{}]]: {}; {}\n", obj_title(b.0), b.1.iter().map(|s| format!("[[{}]]", SLOTS[*s as usize].0)).collect::<Vec<_>>().join(", "), b.2); }
    for l in include_str!("../data/guide.md").lines() {
        if let Some(t) = l.strip_prefix("## ") {
            let (t, words) = t.split_once(" | ").unwrap_or((t, ""));
            out.push(Article { title: t.into(), cat, group: "", low: words.into(), body: String::new(), object: None });
        } else if let Some(c) = l.strip_prefix("# ") { cat = CATS.iter().position(|x| *x == c).expect("guide category"); }
        else if let Some(a) = out.last_mut() { if l == "@BOUND@" { a.body += &bounds; } else { a.body += &l.replace("@TRACKS@", &thousands(STUDY.tracks)); a.body.push('\n'); } }
    }
    out
}
fn thousands(n: u32) -> String { if n > 999 { format!("{},{:03}", n / 1000, n % 1000) } else { n.to_string() } }
fn made() -> Vec<Article> {
    let mut out = vec![];
    let mut add = |title: String, cat, group, words: &str, body: String, object| out.push(Article { title, cat, group, low: words.into(), body, object });
    for (i, tag) in TAGS.iter().enumerate() {
        let mut s = format!("{}\n{}\n", kmp::about(tag).1, MORE[i]);
        for (adv, h) in [(false, "### Settings"), (true, "### Advanced")] {
            let l: Vec<_> = kmp::fields(tag).iter().filter(|f| f.advanced == adv).collect();
            if l.is_empty() { continue; }
            s += h; s.push('\n');
            for f in l { s += &format!("- **{}**: {}\n", f.name, f.help); if let Kind::Pick(p) | Kind::Flags(p) = f.kind && p.len() > 2 { for x in p { s += &format!("-- {}\n", x.1); } } }
        }
        if *tag == b"POTI" { s += "### At each point\n"; for f in &kmp::ROUTE_POINT { s += &format!("- **{}**: {}\n", f.name, f.help); } }
        add(SECTIONS[i].into(), 4, "", std::str::from_utf8(*tag).unwrap(), s, None);
    }
    for (k, slot) in ORDER.iter().enumerate() {
        let (name, file) = SLOTS[*slot as usize];
        let mut s = format!("The {} course of the {}.\n", ["first", "second", "third", "fourth"][k % 4], CUPS[k / 4]);
        s += &format!("= Slot | {}.{}\n= File | Race/Course/{file}.szs\n", k / 4 + 1, k % 4 + 1);
        s += "### When a track stands in for it\nThe track plays this course's song, unless it has its own.\n";
        let l: Vec<_> = BOUND.iter().filter(|b| b.1.contains(slot)).collect();
        if l.is_empty() { s += "None of the special objects needs this course. For other tracks it's as good as [[Luigi Circuit]].\n"; }
        else { s += "These objects work here, but not everywhere:\n"; for b in l { s += &format!("- [[{}]]\n", obj_title(b.0)); } }
        s += "See [[What \"Stands in for\" means]].\n";
        if let Some(n) = STUDY.slots.get(slot) { s += &format!("{} of the custom tracks whose makers name a course ask for this one.\n", thousands(*n)); }
        s += &objects_of(file);
        add(name.into(), 5, if k < 16 { "New courses" } else { "Retro courses" }, &format!("{} {file} slot {}.{}", CUPS[k / 4], k / 4 + 1, k % 4 + 1), s, None);
    }
    for (n, f) in ARENAS { add(n.into(), 5, "Battle arenas", f, format!("One of the ten [[Battle arenas|battle arenas]].\n= File | Race/Course/{f}.szs\n{}", objects_of(f)), None); }
    for (id, o) in objects::ALL.iter() {
        let u = STUDY.objects.get(id);
        let mut s = format!("{}\n", o.help);
        if let Some(b) = bound(*id) { s += &format!("! {b}\n"); }
        if let Some(u) = u {
            s += "### Where it's used\n";
            let c = course_links(&u.game);
            s += &format!("= In the game | {}\n", if c.is_empty() { if u.game.is_empty() { "in no course".into() } else { "only in films or missions".into() } } else { c });
            s += &format!("= In custom tracks | {} of {} ({})\n", thousands(u.tracks), thousands(STUDY.tracks), percent(u.tracks));
            let mut l: Vec<_> = u.slots.iter().collect(); l.sort_by_key(|x| std::cmp::Reverse(x.1));
            let sum: u32 = u.slots.values().sum();
            if sum >= 10 && bound(*id).is_none() && let Some((s0, n)) = l.first() && **n * 2 > sum { s += &format!("Most tracks with it ask for the slot of [[{}]].\n", SLOTS[**s0 as usize].0); }
        } else { s += "Neither the game's courses nor any of the custom tracks we counted use it.\n"; }
        s += "### Its settings\n";
        let mut any = false;
        for k in 1..=8usize {
            let known = o.settings.get(&(k as u8));
            let seen = u.and_then(|u| u.settings.get(&k));
            if known.is_none() && seen.is_none() { continue; }
            any = true;
            match known { Some(k) => { s += &format!("- **{}**: {}\n", k.label, k.help); for c in k.choices.values() { s += &format!("-- {c}\n"); } } None => s += &format!("- **Setting {k}**: does something here, but nobody has written down what. Try the usual values.\n") }
            if let Some(v) = seen { let mut l: Vec<_> = v.iter().collect(); l.sort_by_key(|x| std::cmp::Reverse(x.1)); s += &format!("-- Usual values: {}\n", l.iter().map(|x| known.and_then(|k| k.choices.get(&x.0.to_string())).cloned().unwrap_or(x.0.to_string())).collect::<Vec<_>>().join(", ")); }
        }
        if !any { s += "It has none of its own: no maker sets any.\n"; }
        s += "### Technical\n";
        s += &format!("= Number | {id}\n= The game's name | {}\n", o.name);
        s += &format!("= Files | {}\n", if o.files.is_empty() { "none of its own".into() } else { o.files.join(", ") });
        add(obj_title(*id), 6, objects::GROUPS[objects::group(*id)], &format!("{} {id}", o.name), s, Some(*id));
    }
    for (i, (name, help, col)) in SURFACES.iter().enumerate() {
        let mut s = format!("# {col}\n{help}\n");
        if let Some(x) = objects::SURFACES.get(&(i as u16)) && x.help != *help { s += &format!("{}\n", x.help); }
        if let Some((n, v, game)) = STUDY.surfaces.get(&(i as u16)) {
            s += &format!("### Where it's used\n= In custom tracks | up to {}\n", percent(*n));
            if !game.is_empty() { s += &format!("= In the game | {}\n", if game.len() > 24 { "nearly every course".into() } else { course_links(game) }); }
            s += "### Variants\nThe same surface comes in up to eight variants, which change its look of dust, its sound or how strong it is.\n";
            for (k, n) in v { s += &format!("~ Variant {k} | {} | {}\n", *n as f32 / v.values().copied().max().unwrap_or(1) as f32, percent(*n)); }
        }
        s += "Paint surfaces in the editor under **Surface**.\n";
        add((*name).into(), 7, "", &format!("collision kcl {i:02x}"), s, None);
    }
    for (i, n) in ITEMS.iter().enumerate() { add((*n).into(), 8, "", "", format!("{}\n@ITEM {i}\nChange this under **Rules**. See [[How items are chosen]].\n", ITEM_HELP[i]), None); }
    for (i, n) in VEHICLES.iter().enumerate() {
        let size = ["small", "medium", "large"][i % 3];
        let bike = i >= 18;
        add((*n).into(), 9, if bike { "Bikes" } else { "Karts" }, size, format!("A {} for {size} characters.\n{}\n### How it drives\nThe bars compare it with the best of all vehicles.\n@STATS v {i}\nChange this under **Rules**.\n", if bike { "bike" } else { "kart" }, if bike { "Bikes can do wheelies, but have no orange mini-turbo. See [[Drifting and mini-turbos]]." } else { "Karts can charge the longer, orange mini-turbo. See [[Drifting and mini-turbos]]." }), None);
    }
    for (i, c) in CHARACTERS.iter().enumerate() { add(c.0.into(), 10, "", "", format!("### What the character adds\nThese are added to the vehicle's own values, so they are small numbers.\n@STATS c {i}\nChange this under **Rules**.\n"), None); }
    out
}
fn objects_of(file: &str) -> String {
    let l: Vec<String> = STUDY.objects.iter().filter(|o| o.1.game.iter().any(|g| g == file)).map(|o| format!("[[{}]]", obj_title(*o.0))).collect();
    if l.is_empty() { String::new() } else { format!("### Objects on this course\n{}\n", l.join(", ")) }
}

/// Text with **bold** words and [[links]]. Returns the link that was clicked.
fn rich(ui: &mut Ui, s: &str, small: bool) -> Option<String> {
    let q = p();
    let mut go = None;
    let size = if small { 14. } else { 15.5 };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(0., 5.);
        let mut rest = s;
        while !rest.is_empty() {
            let at = [rest.find("**"), rest.find("[[")].into_iter().flatten().min().unwrap_or(rest.len());
            if at > 0 { ui.label(RichText::new(&rest[..at]).font(body(size)).color(q.text)); rest = &rest[at..]; continue; }
            let (end, link) = if rest.starts_with("**") { ("**", false) } else { ("]]", true) };
            let Some(n) = rest[2..].find(end) else { ui.label(rest); break };
            let inner = &rest[2..2 + n];
            if link {
                let (to, name) = inner.split_once('|').unwrap_or((inner, inner));
                if ui.add(egui::Label::new(RichText::new(name).font(body(size)).color(q.accent)).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { go = Some(to.to_owned()); }
            } else { ui.label(RichText::new(inner).font(bold(size)).color(q.text)); }
            rest = &rest[n + 4..];
        }
    });
    go
}
fn bar(ui: &mut Ui, label: &str, part: f32, text: &str, tip: &str) {
    let q = p();
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(620.), 26.), Sense::hover());
    ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, label, body(14.), q.dim);
    let b = Rect::from_min_max(pos2(r.left() + 220., r.center().y - 5.), pos2(r.right() - 90., r.center().y + 5.));
    ui.painter().rect_filled(b, 5., q.raised);
    ui.painter().rect_filled(Rect::from_min_size(b.min, vec2(b.width() * part.clamp(0., 1.), b.height())), 5., q.accent);
    ui.painter().text(r.right_center(), egui::Align2::RIGHT_CENTER, text, body(14.), q.text);
    if !tip.is_empty() { resp.on_hover_text(tip); }
}

impl App {
    /// Opens the guide at the article with this name.
    pub fn guide(&mut self, title: &str) {
        self.load_guide();
        let low = title.to_lowercase();
        if let Some(i) = self.guide.all.iter().position(|a| a.title == title).or_else(|| self.guide.all.iter().position(|a| a.title.to_lowercase() == low)) {
            if self.page == Page::Guide { let at = self.guide.at; self.guide.past.push(at); }
            self.guide.at = i; self.guide.find.clear(); self.guide.looked = false; self.guide.top = true;
            self.page = Page::Guide;
        }
    }
    pub fn guide_object(&mut self, id: u16) { self.guide(&obj_title(id)); }
    pub fn load_guide(&mut self) {
        if !self.guide.all.is_empty() { return; }
        self.guide.all = articles();
    }
    pub fn guide_page(&mut self, ui: &mut Ui) {
        let q = p();
        let ctx = ui.ctx().clone();
        self.load_guide();
        self.load_rules();
        let mut go = None;
        let g = &mut self.guide;
        egui::Panel::left("guide").default_size(330.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut g.find).hint_text(format!("{}  Ask about anything", ic::MAGNIFYING_GLASS)).desired_width(f32::INFINITY));
            ui.add_space(6.);
            let f = g.find.trim().to_lowercase();
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let mut line = |ui: &mut Ui, i: usize| { let a = &g.all[i]; let r = item(ui, ICONS[a.cat], q.accent, &a.title, if f.is_empty() { "" } else { CATS[a.cat] }, g.at == i); if g.at == i && !g.looked { r.scroll_to_me(Some(egui::Align::Center)); } if r.clicked() { go = Some(a.title.clone()); } };
                if !f.is_empty() {
                    // the name counts more than the text, and every word has to be there
                    let words: Vec<&str> = f.split_whitespace().filter(|w| !["what", "is", "the", "a", "an", "how", "do", "does", "i", "of", "to"].contains(w)).collect();
                    let mut hits: Vec<(i32, usize)> = g.all.iter().enumerate().filter(|(_, a)| words.iter().all(|w| a.low.contains(w))).map(|(i, a)| { let t = a.title.to_lowercase(); (if t == f { 0 } else if t.starts_with(&f) { 1 } else if words.iter().all(|w| t.contains(w)) { 2 } else if a.cat < 5 { 3 } else { 4 }, i) }).collect();
                    hits.sort();
                    note(ui, format!("{} pages", hits.len()));
                    for (_, i) in hits.into_iter().take(150) { line(ui, i); }
                    return;
                }
                for (c, name) in CATS.iter().enumerate() {
                    let l: Vec<usize> = (0..g.all.len()).filter(|i| g.all[*i].cat == c).collect();
                    let here = g.all[g.at].cat == c;
                    let title = RichText::new(if c < 5 { (*name).into() } else { format!("{name}  ({})", l.len()) }).font(bold(14.));
                    egui::CollapsingHeader::new(title).id_salt(c).open((here && !g.looked).then_some(true)).default_open(c < 4).show(ui, |ui| {
                        let mut groups: Vec<&str> = vec![];
                        for i in &l { if !groups.contains(&g.all[*i].group) { groups.push(g.all[*i].group); } }
                        if c == 6 { groups.sort_by_key(|n| objects::GROUPS.iter().position(|x| x == n)); }
                        for n in groups {
                            let l = l.iter().copied().filter(|i| g.all[*i].group == n);
                            if n.is_empty() { for i in l { line(ui, i); } }
                            else { let on = g.all[g.at].group == n && here; egui::CollapsingHeader::new(n).open((on && !g.looked).then_some(true)).show(ui, |ui| for i in l { line(ui, i); }); }
                        }
                    });
                }
            });
            g.looked = true;
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back).inner_margin(egui::Margin::symmetric(36, 20))).show(ui, |ui| {
            let at = self.guide.at;
            let (name, cat, body_text, object) = { let a = &self.guide.all[at]; (a.title.clone(), a.cat, a.body.clone(), a.object) };
            ui.horizontal(|ui| {
                if ui.add_enabled_ui(!self.guide.past.is_empty(), |ui| tool(ui, ic::ARROW_LEFT, false, "Back")).inner.clicked() && let Some(i) = self.guide.past.pop() { self.guide.at = i; self.guide.looked = false; self.guide.top = true; }
                ui.label(dim(CATS[cat]));
            });
            let mut s = egui::ScrollArea::vertical().id_salt("article").auto_shrink(false);
            if std::mem::take(&mut self.guide.top) { s = s.vertical_scroll_offset(0.); }
            s.show(ui, |ui| {
                ui.set_max_width(820.);
                ui.label(RichText::new(&name).font(black(30.)));
                ui.add_space(8.);
                if let Some(id) = object { self.object_picture(ui, &ctx, id); }
                for l in body_text.lines() {
                    let mut to = None;
                    if l.is_empty() { ui.add_space(6.); }
                    else if let Some(h) = l.strip_prefix("### ") { ui.add_space(14.); ui.label(RichText::new(h).font(bold(18.))); ui.add_space(3.); }
                    else if let Some(c) = l.strip_prefix("# ") { let c: u32 = c.parse().unwrap_or(0); let (r, _) = ui.allocate_exact_size(vec2(120., 14.), Sense::hover()); ui.painter().rect_filled(r, 7., Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)); }
                    else if let Some(t) = l.strip_prefix("! ") { egui::Frame::new().fill(q.raised).corner_radius(9).inner_margin(12).show(ui, |ui| to = rich(ui, t, false)); }
                    else if let Some(t) = l.strip_prefix("= ") { let (k, v) = t.split_once(" | ").unwrap_or((t, "")); ui.horizontal_top(|ui| { ui.allocate_ui(vec2(190., 22.), |ui| { ui.set_min_width(190.); ui.label(dim(k)); }); ui.vertical(|ui| to = rich(ui, v, false)); }); }
                    else if let Some(t) = l.strip_prefix("~ ") { let v: Vec<&str> = t.split(" | ").collect(); if let [a, b, c] = v[..] { bar(ui, a, b.parse().unwrap_or(0.), c, ""); } }
                    else if let Some(t) = l.strip_prefix("@ITEM ") { self.item_odds(ui, t.parse().unwrap_or(0)); }
                    else if let Some(t) = l.strip_prefix("@STATS ") { self.stat_bars(ui, t); }
                    else {
                        let (t, n) = if let Some(t) = l.strip_prefix("-- ") { (t, 2) } else if let Some(t) = l.strip_prefix("- ") { (t, 1) } else { (l, 0) };
                        if n == 0 { to = rich(ui, t, false); ui.add_space(5.); } else { ui.horizontal_top(|ui| { ui.add_space(18. * n as f32 - 8.); ui.label(RichText::new("•").color(q.accent)); ui.vertical(|ui| to = rich(ui, t, n == 2)); }); }
                    }
                    if to.is_some() { go = to; }
                }
                ui.add_space(40.);
            });
        });
        if let Some(t) = go { self.guide(&t); }
    }
    fn item_odds(&self, ui: &mut Ui, i: usize) {
        let Some(Ok(b)) = &self.rules.base else { return };
        for (who, tables) in WHO {
            ui.add_space(10.);
            ui.label(RichText::new(format!("How often {} get it", who.to_lowercase())).font(bold(16.)));
            let Some(row) = b.slots.get(tables[0]).and_then(|t| t.get(i)) else { continue };
            for (n, v) in row.iter().enumerate() { bar(ui, &format!("Place {}", n + 1), *v as f32 / 100., &if *v == 0 { "never".into() } else { format!("{}%", *v as f32 / 2.) }, "Out of 100 item boxes driven through in this place"); }
        }
    }
    fn stat_bars(&self, ui: &mut Ui, t: &str) {
        let Some(Ok(b)) = &self.rules.base else { return };
        let Some((k, i)) = t.split_once(' ') else { return };
        let (data, n, i) = if k == "v" { (&b.karts, VEHICLES.len(), i) } else { (&b.people, CHARACTERS.len(), i) };
        let i: usize = i.parse().unwrap_or(0);
        let mut none = true;
        for (o, name, tip, ..) in STATS {
            let v = crate::rules::f32_at(data, i, o);
            let top = (0..n).map(|j| crate::rules::f32_at(data, j, o)).fold(0f32, f32::max);
            if k == "c" && v == 0. { continue; }
            none = false;
            bar(ui, name, if top > 0. { v / top } else { 0. }, &if o == 0x6C { format!("{:+.2} s", v / 60.).trim_start_matches(if k == "v" { "+" } else { "" }).to_owned() } else if v.abs() < 1. { format!("{v:.4}").trim_end_matches('0').trim_end_matches('.').to_owned() } else { format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').to_owned() }, tip);
        }
        if none { note(ui, "This character changes nothing: the vehicle drives with its own values."); }
    }
    /// The object's own model, slowly turning.
    fn object_picture(&mut self, ui: &mut Ui, ctx: &egui::Context, id: u16) {
        if self.guide.shown != Some(id) {
            self.guide.shown = Some(id);
            self.guide.model = None;
            let common = self.set.files().join("Race/Common.szs");
            // the model with the most in it is the thing itself; others are posts, chains and shadows
            let found = objects::get(id).into_iter().flat_map(|o| &o.files).filter(|f| f.ends_with(".brres")).filter_map(|f| {
                let from = self.parts.get(f).unwrap_or(&common);
                let a = Archive::parse(&crate::vfs::read(from).ok()?).ok()?;
                let b = Brres::parse(a.get(f)?).ok()?;
                b.list("3DModels(NW4R)").filter(|m| !m.name.contains("shadow") && !m.name.contains("_lod")).filter_map(|m| Model::load(&b, Some(&m.name), &|_| None).ok()).max_by_key(|m| m.index.len())
            }).max_by_key(|m| m.index.len());
            if let Some(m) = found {
                let r = self.guide.gpu.get_or_insert_with(|| Renderer::new(&self.rs.device, &self.rs.queue));
                r.clear();
                let (low, high) = (m.min, m.max);
                if (high - low).length() > 0.01 && (high - low).is_finite() { self.guide.model = Some((r.add(Arc::new(m)), low, high)); }
            }
        }
        let g = &mut self.guide;
        let Some((model, low, high)) = g.model else { return };
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(560.), 280.), Sense::drag());
        g.yaw += if resp.dragged() { -resp.drag_delta().x * 0.01 } else { ctx.input(|i| i.stable_dt).min(0.05) * 0.5 };
        if !ui.is_rect_visible(r) { return; }
        ctx.request_repaint();
        let (mid, big) = ((low + high) / 2., (high - low).length().max(1.));
        let back = vec3(g.yaw.sin() * 0.94, 0.33, g.yaw.cos() * 0.94).normalize();
        let eye = mid + back * big * 1.25;
        let rt = (-back).cross(Vec3::Y).normalize_or(Vec3::X);
        let look = Mat4::from_cols(rt.extend(0.), rt.cross(-back).extend(0.), back.extend(0.), Vec4::W).transpose();
        let bg = if is_light() { [0.8, 0.82, 0.86, 1.] } else { [0.1, 0.11, 0.13, 1.] };
        let v = View { clip: Mat4::perspective_infinite_reverse_rh(0.75, r.width() / r.height(), big * 0.01) * Mat4::look_to_rh(eye, -back, Vec3::Y), look, eye, style: Style::Rendered, cut: 1e9, back: bg };
        let ppp = ctx.pixels_per_point();
        let items = [Item { model, at: vec![Inst { m: Mat4::IDENTITY, mark: [0.; 4] }], sky: false }];
        let (tex, fresh) = g.gpu.as_mut().unwrap().draw(0, [(r.width() * ppp) as u32, (r.height() * ppp) as u32], &v, &items, &[], &[], self.time);
        if fresh || g.tex.is_none() {
            let tv = tex.create_view(&Default::default());
            let mut er = self.rs.renderer.write();
            match g.tex { Some(id) => er.update_egui_texture_from_wgpu_texture(&self.rs.device, &tv, wgpu::FilterMode::Linear, id), None => g.tex = Some(er.register_native_texture(&self.rs.device, &tv, wgpu::FilterMode::Linear)) }
        }
        ui.painter().add(egui::epaint::RectShape::filled(r, 12., Color32::WHITE).with_texture(g.tex.unwrap(), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.))));
        ui.add_space(12.);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    /// Every link leads somewhere, and no two pages share a name.
    #[test]
    fn links_work() {
        let mut all = written();
        all.extend(made());
        let mut names = HashMap::<String, usize>::new();
        for a in &all { *names.entry(a.title.to_lowercase()).or_default() += 1; }
        let twice: Vec<_> = names.iter().filter(|n| *n.1 > 1).collect();
        let mut bad = vec![];
        for a in &all { let mut r = a.body.as_str(); while let Some(i) = r.find("[[") { let e = r[i..].find("]]").unwrap() + i; let l = r[i + 2..e].split('|').next().unwrap(); if !names.contains_key(&l.to_lowercase()) { bad.push(format!("{} -> {l}", a.title)); } r = &r[e..]; } }
        bad.sort(); bad.dedup();
        assert!(bad.is_empty() && twice.is_empty(), "{bad:#?}\n{twice:?}");
        assert!(all.len() > 450);
    }
}
