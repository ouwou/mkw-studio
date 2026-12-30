//! The cups of finished Pulsar and LE-CODE mods, for assistants.
use std::{cell::RefCell, path::Path};

use mkw_formats::bmg::plain;
use mkw_models::{render::Renderer, tex::Image};
use serde_json::{Value, json};

use super::{A, Desk, Out, Res, Tool, play};
use crate::{course::Course, dist::{self, Dist}, drive::Drive, modcups::{self, Cup, Icon, Mod, Track}, play::SLOTS};

pub const TOOLS: &[Tool] = &[
    Tool { name: "modcups_open", about: "Opens a finished mod made with Pulsar or LE-CODE to change its cups right in its own files: names, order, tracks, authors, course slots, songs and cup pictures. Nothing is written before modcups_save. To take a mod apart into a distribution instead, use modcups_dist or mod_open.", args: &[("folder", "string!", "Full path of the mod's folder")], reads: false, run: open },
    Tool { name: "modcups_show", about: "The cups of the opened mod with their tracks.", args: &[("find", "string", "Only cups with these words in their name, a track's or an author's"), ("from", "integer", "First cup to show"), ("count", "integer", "How many, 12 if left out")], reads: true, run: show },
    Tool { name: "modcups_edit", about: "Changes the cups of the opened mod. Every cup must have exactly four tracks before saving.", args: &[("changes", "objects!", "List of: {do: cup_add, name, at, icon} | {do: cup_set, cup, name, icon} | {do: cup_move, cup, to} | {do: cup_delete, cup} | {do: track_add, cup, file, name, by, slot, music, song, at} | {do: track_set, cup, track, name, by, slot, music, song, file (puts another track in its place)} | {do: track_move, cup, track, to_cup, to} | {do: track_swap, cup, track, to_cup, to} | {do: track_delete, cup, track}. Cups and tracks are counted from 0. icon: path of a picture, or \"track\" for the first track's. slot and music: names of courses. song (Pulsar only): path of a sound file")], reads: false, run: edit },
    Tool { name: "modcups_save", about: "Writes the cups into the mod's own files. Everything that gets replaced is kept beside the mod's folder; modcups_undo brings it back.", args: &[], reads: false, run: save },
    Tool { name: "modcups_undo", about: "Takes back the last modcups_save: every file of the mod is what it was before.", args: &[], reads: false, run: undo },
    Tool { name: "modcups_start", about: "Starts the whole mod with its own menus in the hidden game. Then use play_do and play_look.", args: &[("wait", "number", "Seconds before the picture is taken, 25 if left out")], reads: false, run: start },
    Tool { name: "modcups_dist", about: "Makes a distribution of the studio with the opened mod's cups. The tracks are used where they are.", args: &[("name", "string", "Its name; the mod's if left out")], reads: false, run: dist_of },
];
fn the(d: &mut Desk) -> Res<&mut Mod> { d.pack.as_mut().ok_or_else(|| "No mod is open. Use modcups_open.".into()) }
fn told(m: &Mod, t: &Track) -> Value { let mut v = json!({"name": plain(&t.name), "slot": dist::slot_name(t.slot), "file": m.file(t)}); if !t.by.is_empty() { v["by"] = plain(&t.by).into(); } v["music"] = m.song(t).map_or_else(|| t.music.map_or("the mod's own".into(), |s| dist::slot_name(s).into()), |s| json!({"song": s})); let n = m.others(t); if n > 0 { v["others_by_chance"] = n.into(); } if t.file.is_some() || t.was.is_none() { v["new"] = true.into(); } v }
fn list(m: &Mod, l: &[usize]) -> Vec<Value> { l.iter().map(|i| { let c = &m.cups[*i]; json!({"cup": i, "name": plain(&c.name), "tracks": c.tracks.iter().map(|t| told(m, t)).collect::<Vec<_>>()}) }).collect() }
fn open(d: &mut Desk, a: A) -> Res<Out> { let m = Mod::open(&a.path("folder")?)?; let v = json!({"mod": m.name, "made_with": m.what(), "folder": m.root, "cups": m.cups.len(), "tracks": m.cups.iter().map(|c| c.tracks.len()).sum::<usize>(), "most_cups": m.most_cups(), "a_save_can_be_undone": m.can_go_back(), "first": list(&m, &(0..m.cups.len().min(3)).collect::<Vec<_>>())}); d.pack = Some(m); Ok(v.into()) }
fn show(d: &mut Desk, a: A) -> Res<Out> {
    let m = the(d)?; let f = a.text("find").unwrap_or("").to_lowercase(); let has = |s: &str| plain(s).to_lowercase().contains(&f); let hits: Vec<usize> = (0..m.cups.len()).filter(|i| f.is_empty() || has(&m.cups[*i].name) || m.cups[*i].tracks.iter().any(|t| has(&t.name) || has(&t.by))).collect();
    let l: Vec<usize> = hits.iter().copied().skip(a.count("from", 0)).take(a.count("count", 12).min(60)).collect(); Ok(json!({"cups_in_all": m.cups.len(), "found": hits.len(), "cups": list(m, &l), "to_fix_before_saving": m.wrong()}).into())
}
fn course(a: A, k: &str) -> Res<Option<u8>> { a.text(k).map(|n| SLOTS.iter().position(|s| s.0.eq_ignore_ascii_case(n)).map(|i| i as u8).ok_or_else(|| format!("There's no course \"{n}\". There are: {}.", SLOTS.map(|s| s.0).join(", ")))).transpose() }
fn icon(a: A) -> Res<Option<Icon>> { let Some(t) = a.text("icon") else { return Ok(None) }; if t.eq_ignore_ascii_case("track") { return Ok(Some(Icon::Made)); } let p = a.path("icon")?; if !p.is_file() { return Err(format!("{} doesn't exist.", p.display())); } Ok(Some(Icon::New(p))) }
fn set(a: A, t: &mut Track, authors: bool) -> Res<()> {
    for k in ["by", "song"] { if !authors && a.has(k) { return Err(format!("LE-CODE mods have no place for \"{k}\".")); } }
    if let Some(n) = a.text("name") { t.name = n.into(); } if let Some(n) = a.text("by") { t.by = n.into(); } if let Some(s) = course(a, "slot")? { t.slot = s; } if let Some(s) = course(a, "music")? { t.music = Some(s); }
    if a.has("song") { let p = a.path("song")?; if !p.is_file() { return Err(format!("{} doesn't exist.", p.display())); } t.song = Some(p); }
    if a.has("file") { let p = a.path("file")?; let c = Course::open(&p)?; if t.name.is_empty() { t.name = crate::library::label(&p); } if t.was.is_none() && t.file.is_none() { if !a.has("slot") { t.slot = modcups::slot_of(&p, &c.doc.kmp); if t.slot > 31 { return Err(format!("{} is a battle arena: those can't be in the cups for races.", p.display())); } } if !a.has("music") { t.music = Some(t.slot); } } t.file = Some(p); } Ok(())
}
fn edit(d: &mut Desk, a: A) -> Res<Out> {
    let m = the(d)?; let mut l = m.cups.clone(); let mut seen = vec![];
    for (n, c) in a.list("changes").iter().enumerate() {
        let c = A(c); let r = (|| -> Res<()> {
            let len = l.len(); let cup = |k: &str| -> Res<usize> { let i = c.get(k).and_then(Value::as_u64).ok_or_else(|| format!("\"{k}\" is missing"))? as usize; if i < len { Ok(i) } else { Err(format!("there's no cup {i}: they go from 0 to {}", len.saturating_sub(1))) } }; let at = |k: &str, l: &Cup| -> Res<usize> { let i = c.get(k).and_then(Value::as_u64).ok_or_else(|| format!("\"{k}\" is missing"))? as usize; if i < l.tracks.len() { Ok(i) } else { Err(format!("there's no track {i} in that cup")) } };
            match c.str("do")? {
                "cup_add" => { let i = c.count("at", len).min(len); l.insert(i, Cup { name: c.text("name").unwrap_or("New Cup").into(), icon: icon(c)?.unwrap_or_default(), tracks: vec![] }); seen.push(i); }
                "cup_set" => { let i = cup("cup")?; if let Some(x) = c.text("name") { l[i].name = x.into(); } if let Some(x) = icon(c)? { l[i].icon = x; } seen.push(i); }
                "cup_move" => { let i = cup("cup")?; let x = l.remove(i); let to = c.count("to", 0).min(l.len()); l.insert(to, x); seen.push(to); }
                "cup_delete" => { let i = cup("cup")?; l.remove(i); }
                "track_add" => { let i = cup("cup")?; if !c.has("file") { return Err("\"file\" is missing".into()); } let mut t = Track::default(); set(c, &mut t, m.has_authors())?; let k = c.count("at", 99).min(l[i].tracks.len()); l[i].tracks.insert(k, t); seen.push(i); }
                "track_set" => { let i = cup("cup")?; let k = at("track", &l[i])?; set(c, &mut l[i].tracks[k], m.has_authors())?; seen.push(i); }
                "track_move" => { let i = cup("cup")?; let k = at("track", &l[i])?; let j = if c.has("to_cup") { cup("to_cup")? } else { i }; let t = l[i].tracks.remove(k); let to = c.count("to", 99).min(l[j].tracks.len()); l[j].tracks.insert(to, t); seen.extend([i, j]); }
                "track_swap" => { let i = cup("cup")?; let k = at("track", &l[i])?; let j = if c.has("to_cup") { cup("to_cup")? } else { i }; let q = at("to", &l[j])?; let t = l[i].tracks[k].clone(); l[i].tracks[k] = std::mem::replace(&mut l[j].tracks[q], t); seen.extend([i, j]); }
                "track_delete" => { let i = cup("cup")?; let k = at("track", &l[i])?; l[i].tracks.remove(k); seen.push(i); }
                x => return Err(format!("there's no \"{x}\"")),
            } Ok(())
        })(); if let Err(e) = r { return Err(format!("Change {n}: {}. Nothing was changed.", e.trim_end_matches('.'))); }
    }
    m.cups = l; seen.retain(|i| *i < m.cups.len()); seen.sort(); seen.dedup(); seen.truncate(12); Ok(json!({"cups_in_all": m.cups.len(), "changed": list(m, &seen), "to_fix_before_saving": m.wrong(), "next": "modcups_save writes this into the mod."}).into())
}
fn save(d: &mut Desk, _: A) -> Res<Out> {
    let m = the(d)?.clone(); if let Some(e) = m.wrong() { return Err(e); } let mut gpu = d.gpu.take(); let root = d.set.library.clone(); d.drive = None;
    if m.cups.iter().any(|c| c.icon == Icon::Made) && gpu.is_none() { gpu = Renderer::headless().ok(); } let gpu = RefCell::new(gpu);
    let pics = |f: &Path| -> Option<Image> { if let Ok(i) = image::open(root.join("previews").join(crate::library::picture_name(f))) { let i = i.to_rgba8(); return Some(Image { w: i.width(), h: i.height(), rgba: i.into_raw() }); } let i = crate::library::picture(gpu.borrow_mut().as_mut()?, &Course::open(f).ok()?, 320, 180).ok()?; Some(Image { w: i.width(), h: i.height(), rgba: i.into_raw() }) };
    let r = m.save(&pics, &Default::default()); d.gpu = gpu.into_inner(); let r = r?; let (_, size) = modcups::kept_size(&m); d.pack = Some(Mod::open(&m.root)?); Ok(json!({"new_tracks": r.added, "files_moved": r.moved, "files_taken_out": r.removed, "earlier_files_in": r.kept_in, "earlier_files_megabytes": size >> 20, "notes": r.notes, "next": "modcups_start shows the mod in the game; modcups_undo takes this back."}).into())
}
fn undo(d: &mut Desk, _: A) -> Res<Out> { d.drive = None; let m = the(d)?; modcups::go_back(m)?; let r = m.root.clone(); d.pack = Some(Mod::open(&r)?); Ok("The mod's files are what they were before the last save.".into()) }
fn start(d: &mut Desk, a: A) -> Res<Out> {
    d.game_ready()?; let dol = play::dolphin(d)?; let game = d.set.game.clone(); let home = std::path::absolute(play::home()).map_err(|e| e.to_string())?; let f = home.join("mod.json"); std::fs::create_dir_all(&home).map_err(|e| e.to_string())?; the(d)?.starter(&game, &f)?; d.drive = None; d.playing = None;
    d.drive = Some(Drive::start(&dol, &f, &home.join("User"), None)?); let n = a.num("wait", 25.).clamp(3., 50.); for i in 0..(n * 4.) as u32 { std::thread::sleep(std::time::Duration::from_millis(250)); d.tell(i as f32 / (n * 4.), "The game is starting"); } play::look(d, A(&Value::Null))
}
fn dist_of(d: &mut Desk, a: A) -> Res<Out> {
    let mut x = the(d)?.as_dist(); if let Some(n) = a.text("name") { x.name = n.into(); } let p = d.set.library.join("distributions").join(format!("{}.json", dist::folder(&x.name))); if p.exists() { return Err(format!("There's already a distribution called {}. Give another name.", x.name)); } x.save(&p)?; let v = json!({"distribution": x.name, "cups": x.cups.len(), "tracks": x.count(), "file": p}); d.set.dist = Some(p.clone()); _ = d.set.save(); d.dist = Some((p.clone(), Dist::load(&p)?)); Ok(v.into())
}
