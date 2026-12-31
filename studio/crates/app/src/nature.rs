//! What a kind of object does on this track: its solid shape, how far it's seen, and what happens when karts and items touch it.
use std::sync::Arc;

use egui::Ui;
use mkw_formats::archive::Archive;
use mkw_formats::kmp::{get_u16, set_u16};
use serde::{Deserialize, Serialize};

use crate::App;
use crate::course::{Course, obj_name};
use crate::theme::{icon as ic, *};

type Res<T> = Result<T, String>;
pub const FLOW: &str = "ObjFlow.bin";
/// The tables of touches: what an object does to karts and items, and what they do to it.
pub const TOUCH: [&str; 4] = ["GeoHitTableKart.bin", "GeoHitTableKartObj.bin", "GeoHitTableItem.bin", "GeoHitTableItemObj.bin"];
pub const SHAPES: [(u16, &str, &str); 6] = [(0, "Nothing solid", "Karts and items pass through"), (1, "Ball", "One size: its radius"), (2, "Pillar", "Radius, then height"), (3, "Box", "Half its width, height and length"), (4, "Its own ground", "What karts touch is a ground file of the object"), (5, "Unseen wall", "As the invisible barrier has it")];
pub const HITS: [(u16, &str); 25] = [(0, "Nothing"), (8, "Stop as at a wall"), (9, "Spin at full speed"), (10, "Spin and slow down"), (11, "Burn and spin"), (12, "Slow down, drive through"), (13, "Small throw into the air"), (14, "Knocked back, lose items"), (15, "Thrown up spinning, lose items"), (16, "Bumped back, lose items"), (17, "Squashed for long, lose items"), (18, "Small bump"), (19, "Big bump"), (20, "Spin and shrink"), (21, "Thrown high, lose items"), (22, "Spin, keep some speed"), (23, "Weak wall"), (24, "Wall"), (25, "Thrown and spin"), (26, "Wall with sparks"), (27, "Rubber wall"), (28, "Wall 2"), (30, "Squashed for a moment, lose items"), (31, "Squashed, back to a respawn"), (32, "Explosion, lose items")];
pub const TO_IT: [(u16, &str); 4] = [(0, "Nothing"), (3, "Reacts to it"), (5, "Is knocked away"), (6, "Reacts in another way")];
pub const ITEM_DOES: [(u16, &str); 3] = [(0, "Passes through"), (1, "Bounces off"), (2, "Breaks")];
/// How the kart is when it touches the object.
pub const HOW: [&str; 4] = ["Any kart", "With a star", "As a giant", "As a bullet"];
pub const ITEMS: [&str; 15] = ["Green shell", "Red shell", "Banana", "Mushroom", "Star", "Blue shell", "Lightning", "Fake item box", "Mega Mushroom", "Bob-omb", "Blooper", "POW block", "Golden mushroom", "Bullet Bill", "Thunder cloud"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Nature { pub shape: u16, pub size: [i16; 3], /** When it's left out: the game's own way of deciding, 0 is never. */ pub hide: u16, pub near: i16, pub far: i16, pub kart: [u16; 4], pub to_it: [u16; 4], pub item: [u16; 15], pub item_to_it: [u16; 15] }

pub fn flow_row(b: &[u8], id: u16) -> Option<usize> { let n = get_u16(b, 0) as usize; (0..n).map(|i| 2 + i * 0x74).find(|at| b.len() >= at + 0x74 && get_u16(b, *at) == id) }
pub fn touch_row(b: &[u8], id: u16) -> Option<(usize, usize)> { if b.len() < 4 { return None; } let (n, c) = (get_u16(b, 0) as usize, get_u16(b, 2) as usize); (0..n).map(|i| 4 + i * (2 + 2 * c)).find(|at| b.len() >= at + 2 + 2 * c && get_u16(b, *at) == id).map(|at| (at + 2, c)) }
/// The track's own table, or else the game's.
pub fn table<'a>(track: &'a Archive, game: &'a Archive, n: &str) -> Res<&'a [u8]> { track.get(n).or_else(|| game.get(n)).ok_or_else(|| format!("{n} is missing")) }
pub fn read(track: &Archive, game: &Archive, id: u16) -> Res<Nature> {
    let none = || format!("The game's tables don't know object {id}."); let f = table(track, game, FLOW)?; let at = flow_row(f, id).ok_or_else(none)?; let w = |o: usize| get_u16(f, at + o);
    fn row<const N: usize>(b: &[u8], id: u16) -> Option<[u16; N]> { let (at, c) = touch_row(b, id)?; (c >= N).then(|| std::array::from_fn(|k| get_u16(b, at + 2 * k))) }
    let t = |k: usize| table(track, game, TOUCH[k]);
    Ok(Nature { shape: w(0x6A), size: [w(0x6C) as i16, w(0x6E) as i16, w(0x70) as i16], hide: w(0x64), near: w(0x66) as i16, far: w(0x68) as i16, kart: row(t(0)?, id).ok_or_else(none)?, to_it: row(t(1)?, id).ok_or_else(none)?, item: row(t(2)?, id).ok_or_else(none)?, item_to_it: row(t(3)?, id).ok_or_else(none)? })
}
/// The tables that change: with their new bytes, or none if the game's own will do again.
pub fn write(track: &Archive, game: &Archive, id: u16, x: &Nature) -> Res<Vec<(&'static str, Option<Vec<u8>>)>> {
    let was = read(track, game, id)?; let mut out = vec![];
    let mut keep = |n: &'static str, b: Vec<u8>| if track.get(n).or_else(|| game.get(n)) != Some(&b[..]) { out.push((n, (game.get(n) != Some(&b[..])).then_some(b))); };
    if (was.shape, was.size, was.hide, was.near, was.far) != (x.shape, x.size, x.hide, x.near, x.far) { let mut b = table(track, game, FLOW)?.to_vec(); let at = flow_row(&b, id).unwrap(); for (o, v) in [(0x64, x.hide), (0x66, x.near as u16), (0x68, x.far as u16), (0x6A, x.shape), (0x6C, x.size[0] as u16), (0x6E, x.size[1] as u16), (0x70, x.size[2] as u16)] { set_u16(&mut b, at + o, v); } keep(FLOW, b); }
    for (k, a, b) in [(0, &was.kart[..], &x.kart[..]), (1, &was.to_it, &x.to_it), (2, &was.item, &x.item), (3, &was.item_to_it, &x.item_to_it)] { if a != b { let mut t = table(track, game, TOUCH[k])?.to_vec(); let at = touch_row(&t, id).unwrap().0; for (i, v) in b.iter().enumerate() { set_u16(&mut t, at + 2 * i, *v); } keep(TOUCH[k], t); } }
    Ok(out)
}
pub fn put(c: &mut Course, game: &Archive, id: u16, x: &Nature) -> Res<bool> {
    let l = write(&c.doc.files, game, id, x)?; if l.is_empty() { return Ok(false); } c.mark(format!("change what {} does", obj_name(id).to_lowercase())); let f = Arc::make_mut(&mut c.doc.files); for (n, b) in l { match b { Some(b) => f.set(n, b), None => f.remove(n) } } Ok(true)
}
fn pick(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, v: &mut u16, l: &[(u16, &str)]) { egui::ComboBox::from_id_salt(id).width(170.).height(420.).selected_text(l.iter().find(|x| x.0 == *v).map_or(format!("Number {v}"), |x| x.1.into())).show_ui(ui, |ui| for x in l { ui.selectable_value(v, x.0, x.1); }); }

impl App {
    /// On the page of an object: what all of its kind do on this track.
    pub fn nature_ui(&mut self, ui: &mut Ui, id: u16) {
        let open = egui::CollapsingHeader::new(format!("{}  What it does on this track", ic::LIGHTNING)).id_salt("nature").show(ui, |ui| {
            self.load_rules(); let game = match &self.rules.base { Some(Ok(b)) => b.files.clone(), Some(Err(e)) => { note(ui, e); return; } None => return }; let Some(c) = &self.course else { return };
            let was = match read(&c.doc.files, &game, id) { Ok(x) => x, Err(e) => { note(ui, &e); return; } }; let held = self.nature.take().filter(|x| x.0 == id && x.2 == c.undo.len()).map(|x| x.1); let mut x = held.unwrap_or_else(|| was.clone());
            note(ui, &format!("For every {} here. Works in the studio's test races and distributions, and with LE-CODE.", obj_name(id).to_lowercase()));
            head(ui, "When a kart touches it"); for (k, n) in HOW.iter().enumerate() { row(ui, n, |ui| pick(ui, ("hit", k), &mut x.kart[k], &HITS)); }
            egui::CollapsingHeader::new("And what becomes of it").id_salt("to it").show(ui, |ui| { for (k, n) in HOW.iter().enumerate() { row(ui, n, |ui| pick(ui, ("to it", k), &mut x.to_it[k], &TO_IT)); } note(ui, "Not every object can be knocked away: that's part of the game's code for it."); });
            egui::CollapsingHeader::new("When an item hits it").id_salt("items").show(ui, |ui| for (k, n) in ITEMS.iter().enumerate().filter(|k| matches!(k.0, 0..=5 | 7 | 9)) { row(ui, n, |ui| { pick(ui, ("item", k), &mut x.item[k], &ITEM_DOES); }); });
            head(ui, "Solid shape"); row(ui, "Shape", |ui| pick(ui, "shape", &mut x.shape, &SHAPES.map(|s| (s.0, s.1)))); if let Some(s) = SHAPES.iter().find(|s| s.0 == x.shape) { note(ui, s.2); }
            let names: &[&str] = match x.shape { 1 => &["Radius"], 2 => &["Radius", "Height"], 3 => &["Half width", "Half height", "Half length"], _ => &[] }; for (k, n) in names.iter().enumerate() { let mut v = x.size[k] as f32; if slide(ui, n, &mut v, 0.0..=2000., "").changed() { x.size[k] = v.clamp(0., 32767.) as i16; } }
            head(ui, "How far it's seen"); for (n, v) in [("Ahead", &mut x.far), ("Behind", &mut x.near)] { let mut f = *v as f32; if slide(ui, n, &mut f, 0.0..=30_000., "").changed() { *v = f.clamp(0., 32767.) as i16; } }
            let back = game.get(FLOW).is_some() && { let own = read(&Archive::default(), &game, id).ok(); own.is_some() && own.as_ref() != Some(&x) && ui.button("As the game has it").clicked() && { x = own.unwrap(); true } };
            if x != was { if !back && ui.input(|i| i.pointer.any_down()) { self.nature = Some((id, x, c.undo.len())); } else { let r = put(self.course.as_mut().unwrap(), &game, id, &x); if let Err(e) = r { let ctx = ui.ctx().clone(); self.say(&ctx, e); } } }
        }); _ = open;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_object_changes_and_goes_back() {
        let put16 = |b: &mut Vec<u8>, l: &[u16]| for v in l { b.extend(v.to_be_bytes()); }; let mut game = Archive::default();
        let mut f = vec![]; put16(&mut f, &[2]); for id in [5u16, 401] { put16(&mut f, &[id]); f.extend([0; 0x60]); put16(&mut f, &[0, 1, 200, 2500, 2, 80, 100, 0, 0]); } game.set(FLOW, f);
        for (n, c) in TOUCH.iter().zip([4u16, 4, 15, 15]) { let mut t = vec![]; put16(&mut t, &[2, c]); for id in [5u16, 401] { put16(&mut t, &[id]); put16(&mut t, &vec![1; c as usize]); } game.set(n, t); }
        let mut track = Archive::default(); let own = read(&track, &game, 401).unwrap(); assert_eq!((own.shape, own.size, own.far, own.kart), (2, [80, 100, 0], 2500, [1; 4]));
        let mut x = own.clone(); x.kart[0] = 32; x.size[0] = 300; let l = write(&track, &game, 401, &x).unwrap(); assert_eq!(l.len(), 2); for (n, b) in l { track.set(n, b.unwrap()); }
        assert_eq!(read(&track, &game, 401).unwrap(), x); assert_eq!(read(&track, &game, 5).unwrap(), own);
        // what's as the game has it needs no file
        let l = write(&track, &game, 401, &own).unwrap(); assert!(l.len() == 2 && l.iter().all(|x| x.1.is_none())); assert!(read(&track, &game, 9).is_err());
    }
}
