//! Items the game never had: their name, picture, chances and effects, kept in a distribution and packed for the engine (engine/items.rs).
use std::path::{Path, PathBuf};

use egui::{Ui, vec2};
use mkw_formats::archive::Archive;
use mkw_models::{layout::Layout, tex::Image, tpl};
use serde::{Deserialize, Serialize};

use crate::theme::{icon as ic, *};

type Res<T> = Result<T, String>;
/// The file for the engine, and where the game keeps the pictures of items.
const FILE: &str = "ownitems.bin";
const SHELF: &str = "game_image/blyt/item.brlyt";
/// So many rows the engine's table has room for behind the game's own, 256 in all.
pub const MOST: usize = 235;
/// The first one's number, for mods in Rust.
pub const FIRST: u32 = 21;
/// Effects: number, name, what they do, what the value is, its usual value and its limits.
pub type Act = (u8, &'static str, &'static str, &'static str, i16, i16, i16);
pub const ACTS: [Act; 13] = [
    (1, "Jump", "Shoots the kart up into the air", "Strength", 60, 5, 150), (2, "Mushroom", "The boost of a mushroom", "", 0, 0, 0), (3, "Star", "Fast and nothing can hurt it", "", 0, 0, 0), (4, "Mega Mushroom", "Giant for a while", "", 0, 0, 0),
    (5, "Ink", "Ink on the screen, as from a Blooper", "", 0, 0, 0), (6, "Hit", "Hurts the kart", "How", 0, 0, 17), (7, "Lakitu", "Picked up and put back on the road", "", 0, 0, 0), (8, "Start boost", "The boost of a good start", "Pictures long (60 a second)", 60, 1, 600),
    (9, "Speed", "Changes how fast it drives right now", "Percent of its speed", 200, 0, 1000), (10, "Lose the item", "Whatever it holds is gone", "", 0, 0, 0), (11, "Steal the item", "What it holds goes to the one who used this", "", 0, 0, 0), (12, "Get an item", "Another item, if the hands are empty", "Which", 4, 0, 18),
    (13, "From a mod", "An effect of your own, written in Rust: the mod hears its name, who it's for, who used the item, and the value", "Value", 0, -32768, 32767),
];
pub const WHOM: [&str; 8] = ["Whoever uses it", "The next one ahead", "Everyone ahead", "Everyone else", "The leader", "Everyone behind", "Everyone", "Someone else, by lot"];
pub const HITS: [&str; 18] = ["Banana spin", "Goomba bump", "Shell", "Star", "Chain Chomp", "Car", "Bullet Bill", "Explosion", "Cataquack", "Fire", "Lightning", "POW", "Thwomp", "Mega Mushroom", "Squashed by a car", "Zapper", "Squashed, back to a respawn", "Thunder Cloud"];
/// The game's pictures of items, a few of them for items that were never finished.
pub const PICTURES: [(&str, &str); 25] = [("kinoko", "Mushroom"), ("kinoko_2", "Two mushrooms"), ("kinoko_3", "Three mushrooms"), ("GoldenKinoko", "Golden mushroom"), ("kinoko_big", "Mega mushroom"), ("star", "Star"), ("thunder", "Lightning"), ("thunder_c", "Thunder cloud"), ("gesso", "Blooper"), ("pow", "POW block"), ("killer", "Bullet Bill"), ("bomb_hei", "Bob-omb"), ("dummybox", "Fake item box"), ("banana", "Banana"), ("banana_3", "Three bananas"), ("kame_green", "Green shell"), ("kame_green_3", "Three green shells"), ("kame_red", "Red shell"), ("kame_red_3", "Three red shells"), ("kame_wing", "Blue shell"), ("wanwan", "Chain Chomp (unused)"), ("hanachan", "Wiggler (unused)"), ("hone_ball", "Bone ball (unused)"), ("empty", "Nothing"), ("Picture_01", "New 1 (unused)")];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effect { pub act: u8, pub whom: u8, pub by: i16, /** Of an effect from a mod: what the mod calls it. */ pub name: String }
impl Default for Effect { fn default() -> Self { Self { act: 1, whom: 0, by: 60, name: String::new() } } }
/// The same number as `Effect::named` in the kit for mods.
fn number(name: &str) -> u32 { let h = name.trim().bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b.to_ascii_lowercase() as u32).wrapping_mul(0x0100_0193)); (h ^ h >> 24) & 0xFF_FFFF }
/// An effect as the engine has it; the name of a mod's follows in an entry of its own.
fn entries(e: &Effect) -> Vec<u8> { let [a, b] = e.by.to_be_bytes(); let mut o = vec![e.act, e.whom, a, b]; if e.act == 13 { o.extend(number(&e.name).to_be_bytes()); } o }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item { pub name: String, /** The game's picture it shows, by its name in the game. */ pub looks: String, /** Or a picture file. */ pub picture: Option<PathBuf>, /** How many at once. */ pub count: u8, /** For the computer's drivers too. */ pub computers: bool, /** Out of 1000 boxes, in each of the twelve places. */ pub chance: [u16; 12], pub effects: Vec<Effect> }
impl Default for Item { fn default() -> Self { Self { name: "New item".into(), looks: "wanwan".into(), picture: None, count: 1, computers: true, chance: [100; 12], effects: vec![Effect::default()] } } }

fn pane(i: usize, x: &Item) -> String { if x.picture.is_some() { format!("own_item_{i}") } else { x.looks.clone() } }
/// What the engine reads.
pub fn pack(l: &[Item]) -> Vec<u8> {
    let mut o = b"OWNI".to_vec(); o.extend((l.len().min(MOST) as u32).to_be_bytes());
    let mut acts = o.len() + 48 * l.len().min(MOST); let lists: Vec<Vec<u8>> = l.iter().take(MOST).map(|x| x.effects.iter().flat_map(entries).collect()).collect();
    for (i, x) in l.iter().take(MOST).enumerate() {
        let at = o.len(); o.extend([x.count.max(1), x.computers as u8]); o.extend(((lists[i].len() / 4).min(u16::MAX as usize) as u16).to_be_bytes()); let n = pane(i, x); o.extend(n.bytes().take(15)); o.resize(at + 20, 0);
        for c in x.chance { o.extend(c.min(1000).to_be_bytes()); } o.extend((acts as u32).to_be_bytes()); acts += lists[i].len();
    }
    o.extend(lists.concat()); o
}
pub fn put_tables(common: &mut Archive, l: &[Item]) { common.set(FILE, pack(l)); }
/// A picture file as an icon: 64 by 64 with nothing stretched.
pub fn icon(p: &Path) -> Res<Image> {
    let i = image::open(p).map_err(|e| format!("{}: {e}", p.display()))?.resize(64, 64, image::imageops::FilterType::Lanczos3).to_rgba8(); let mut to = image::RgbaImage::new(64, 64); image::imageops::replace(&mut to, &i, (64 - i.width() as i64) / 2, (64 - i.height() as i64) / 2); Ok(Image { w: 64, h: 64, rgba: to.into_raw() })
}
/// Puts the pictures of new items onto the shelf the game takes item pictures from.
pub fn put_pictures(race: &mut Archive, l: &[Item]) -> Res<()> {
    let mut lay = Layout::parse(race.get(SHELF).ok_or("The game's item pictures weren't found.")?)?; let root = lay.root.name();
    for (i, x) in l.iter().take(MOST).enumerate() { let Some(p) = &x.picture else { continue }; let n = pane(i, x); if lay.root.find(&n).is_some() { lay.remove(&n)?; } race.set(&format!("game_image/timg/{n}.tpl"), tpl::make(&icon(p)?, 5)?); let got = lay.add_picture(&root, &n, &format!("{n}.tpl"), 64., 64.)?; if got != n { return Err(format!("The picture of {} couldn't be added.", x.name)); } }
    race.set(SHELF, lay.write()); Ok(())
}

fn choice<T: PartialEq + Copy>(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, w: f32, v: &mut T, l: impl Iterator<Item = (T, &'static str, &'static str)> + Clone) { egui::ComboBox::from_id_salt(id).width(w).height(420.).selected_text(l.clone().find(|x| x.0 == *v).map_or("?", |x| x.1)).show_ui(ui, |ui| for (k, n, tip) in l { let r = ui.selectable_value(v, k, n); if !tip.is_empty() { r.on_hover_text(tip); } }); }
/// The list of new items at the side of the Rules page.
pub fn list_ui(ui: &mut Ui, l: &mut Vec<Item>, sel: &mut usize) {
    note(ui, "Items the game never had, besides its own. They work in races and battles of this distribution, not online.");
    for (i, x) in l.iter().enumerate() { if item(ui, ic::CUBE, p().accent, &x.name, "", *sel == i).clicked() { *sel = i; } }
    if l.len() < MOST && wide(ui, &format!("{}  New item", ic::PLUS)).clicked() { l.push(Item { name: format!("New item {}", l.len() + 1), ..Default::default() }); *sel = l.len() - 1; }
}
pub fn page_ui(ui: &mut Ui, l: &mut Vec<Item>, sel: &mut usize) {
    if l.is_empty() { title(ui, "New items"); note(ui, "Make an item of your own: give it a picture, say what it does and to whom, and how often it comes up."); return; } *sel = (*sel).min(l.len() - 1); let mut gone = false; let n = *sel; let x = &mut l[n];
    ui.set_max_width(760.); title(ui, &x.name);
    row(ui, "Name", |ui| { ui.add(egui::TextEdit::singleline(&mut x.name).desired_width(220.)); });
    row(ui, "Picture", |ui| { if x.picture.is_none() { egui::ComboBox::from_id_salt("item looks").width(190.).height(420.).selected_text(PICTURES.iter().find(|p| p.0 == x.looks).map_or("?", |p| p.1)).show_ui(ui, |ui| for (k, n) in PICTURES { if ui.selectable_label(x.looks == k, n).clicked() { x.looks = k.into(); } }); } else if let Some(f) = x.picture.as_ref().and_then(|p| p.file_name()) { ui.label(f.to_string_lossy()); }
        if ui.button(ic::IMAGE).on_hover_text("Your own picture. Square ones with a clear background look best").clicked() && let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "bmp", "gif"]).pick_file() { x.picture = Some(p); } if x.picture.is_some() && ui.button(ic::X).on_hover_text("One of the game's pictures").clicked() { x.picture = None; } });
    row(ui, "How many at once", |ui| { ui.add(egui::DragValue::new(&mut x.count).range(1..=255)); }); ui.checkbox(&mut x.computers, "The computer's drivers get it too");
    ui.add_space(12.); head(ui, "What it does"); let mut away = None;
    for (k, e) in x.effects.iter_mut().enumerate() { ui.horizontal(|ui| {
        let was = e.act; choice(ui, ("act", k), 150., &mut e.act, ACTS.iter().map(|a| (a.0, a.1, a.2))); let a = ACTS.iter().find(|a| a.0 == e.act).unwrap_or(&ACTS[0]); if was != e.act { e.by = a.4; } choice(ui, ("whom", k), 190., &mut e.whom, WHOM.iter().enumerate().map(|w| (w.0 as u8, *w.1, "")));
        match e.act { 6 => choice(ui, ("hit", k), 190., &mut e.by, HITS.iter().enumerate().map(|w| (w.0 as i16, *w.1, ""))), 12 => choice(ui, ("gets", k), 190., &mut e.by, crate::rules::ITEMS.iter().enumerate().map(|w| (w.0 as i16, *w.1, ""))), _ if !a.3.is_empty() => { ui.add(egui::DragValue::new(&mut e.by).range(a.5..=a.6)); ui.label(dim(a.3)); } _ => {} }
        if e.act == 13 { ui.add(egui::TextEdit::singleline(&mut e.name).hint_text("Its name in the mod").desired_width(150.)).on_hover_text("In the mod: fn effect(&mut self, which: Effect, who: Racer, from: Racer, value: i32), and there which.is(\"this name\")"); }
        if ui.button(ic::X).clicked() { away = Some(k); }
    }); }
    if let Some(k) = away { x.effects.remove(k); } if ui.button(format!("{}  Another effect", ic::PLUS)).clicked() { x.effects.push(Effect::default()); } if x.effects.is_empty() { note(ui, "Without effects it does nothing by itself, but a mod in Rust hears of it: item_used."); }
    note(ui, &format!("Mods in Rust know it as item number {}.", FIRST as usize + n));
    ui.add_space(12.); head(ui, "How often it comes up"); note(ui, "Out of 100 item boxes, for each place. The game's own items share the rest; if new items together come to more than 100, they share it.");
    ui.horizontal(|ui| { for (i, c) in x.chance.iter_mut().enumerate() { ui.vertical(|ui| { ui.label(dim(&(i + 1).to_string())); let mut v = *c as f32 / 10.; if ui.add_sized(vec2(48., 24.), egui::DragValue::new(&mut v).range(0.0..=100.0).speed(0.25).max_decimals(1)).changed() { *c = (v * 10.).round() as u16; } }); } });
    ui.horizontal(|ui| { for (n, f) in [("Never", (|_| 0) as fn(usize) -> u16), ("The same everywhere", |_| 100), ("For those behind", |i| i as u16 * 25), ("For those ahead", |i| (11 - i as u16) * 25), ("Always", |_| 1000)] { if ui.button(n).clicked() { x.chance = std::array::from_fn(f); } } });
    ui.add_space(16.); if ui.button(format!("{}  Remove this item", ic::TRASH)).clicked() { gone = true; } if gone { l.remove(n); *sel = n.saturating_sub(1); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_engine_gets_what_it_expects() {
        let l = [Item::default(), Item { count: 9, picture: Some("x.png".into()), computers: false, effects: vec![Effect { act: 6, whom: 3, by: 7, ..Default::default() }, Effect { act: 13, whom: 0, by: -2, name: " Black Hole".into() }], ..Default::default() }]; let b = pack(&l); assert_eq!((b.len(), &b[..8]), (8 + 96 + 16, &b"OWNI\0\0\0\x02"[..]));
        assert_eq!(b[8..12], [1, 1, 0, 1]); assert_eq!(&b[12..19], b"wanwan\0"); assert_eq!(b[28..30], [0, 100]); assert_eq!(b[52..56], [0, 0, 0, 104]); let s = &b[56..]; assert_eq!(s[..4], [9, 0, 0, 3]); assert_eq!(&s[4..15], b"own_item_1\0"); assert_eq!(s[44..48], [0, 0, 0, 108]); assert_eq!(b[104..116], [1, 0, 0, 60, 6, 3, 0, 7, 13, 0, 0xFF, 0xFE]); assert_eq!(b[116..], number("black hole").to_be_bytes());
        // names fit the sixteen bytes the game's layouts have for them
        assert!(PICTURES.iter().all(|p| p.0.len() < 16)); assert!(ACTS.iter().enumerate().all(|(i, a)| a.0 as usize == i + 1)); assert!(pane(MOST - 1, &l[1]).len() < 16);
    }
}
