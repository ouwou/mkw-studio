//! The game around the tracks: distributions, files, characters, sound, texts, rules, menus, letters, videos.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU32;

use mkw_audio::Sound;
use mkw_formats::{archive::{Archive, yaz0_pack}, bmg::plain};
use mkw_models::{brres::Brres, font::Font, import, layout::{Anim, Control, Layout, PLACE, Pane}, thp::Movie, tpl};
use serde_json::{Value, json};

use super::{A, Desk, Out, Res, Tool, colour, fits, hex, part, pic, round, seen, track::inside};
use crate::{actors::{self, Who}, dist::{self, Cup, Dist, Entry, Mod, Progress, Start}, effects, files, film, letters, library, maker, menus::{self, FONTS, Look, Menu}, play::{CHARACTERS, SLOTS, VEHICLES}, rules::{self, ITEMS, STATS, WHO}, screens, songs, texts};

/// Files of a menu as they were and as they became.
pub type Change = Vec<(String, Option<Vec<u8>>, Vec<u8>)>;
pub const TOOLS: &[Tool] = &[
    Tool { name: "dist_open", about: "Opens a distribution, or makes one. A distribution is your own version of the game: cups of tracks plus every changed menu, text, song, rule, character and video.", args: &[("name", "string!", "Its name"), ("create", "boolean", "Make it if it isn't there")], reads: false, run: dist_open },
    Tool { name: "dist_show", about: "Everything in the open distribution: cups, tracks, mods, changed files, songs, sounds, texts and rules.", args: &[], reads: true, run: dist_show },
    Tool { name: "dist_edit", about: "Changes the open distribution: its cups and tracks, what it starts with, and folders of mods.",
        args: &[("changes", "objects!", "List of: {do: cup_add, name, at} | {do: cup_set, cup, name} | {do: cup_move, cup, to} | {do: cup_delete, cup} | {do: track_add, cup, track (path or library name), name, by, tags, laps, music (path), slot (course it stands in for), at} | {do: track_set, cup, track (number), name, by, tags, laps, music, slot} | {do: track_move, cup, track, to_cup, to} | {do: track_delete, cup, track} | {do: set, name, about, start (Browser, Title, or a track's number over all cups), steady (own songs keep their speed in the last lap)} | {do: mod_add, folder, name} | {do: mod_set, mod, off} | {do: mod_delete, mod}. Cups, tracks and mods are counted from 0")], reads: false, run: dist_edit },
    Tool { name: "dist_build", about: "Builds the open distribution into a folder that Dolphin can start (its start.json). Only what changed is built again.", args: &[("folder", "string", "Full path; the usual output folder if left out")], reads: false, run: dist_build },
    Tool { name: "game_find", about: "Finds files of the game's disc by plain name: karts and characters, menus, courses, videos, sounds.", args: &[("find", "string", "Words, like \"Funky Kong Mach Bike\" or \"kinoko\""), ("changed", "boolean", "Only files the open distribution changes"), ("from", "integer", "Where to go on"), ("count", "integer", "How many, 40 if left out")], reads: true, run: game_find },
    Tool { name: "game_file", about: "Works with one file of the game, or with any archive on disk: what's inside, taking parts out, putting parts in, showing and replacing pictures, saving models as .glb. Changes go into the open distribution; the game itself stays untouched.",
        args: &[("file", "string!", "Path on the disc, like Race/Common.szs, or the full path of an archive on this PC"), ("do", "list|save|put|picture|model|reset", "list what's inside (default); save it or one part to disk; put a file from disk in; picture shows or replaces one; model saves a .brres as .glb; reset goes back to the game's own"), ("inside", "string", "Part inside the archive, like itembox.brres"), ("picture", "string", "Name of a picture in a .brres, or number in a .tpl"), ("from", "string", "For picture: a PNG or JPG to put in"), ("paint", "string", "For picture: a painted one, see look_picture"), ("tint", "any", "For picture: multiply with this colour"), ("path", "string", "Full path on disk to save to or read from")], reads: false, run: game_file },
    Tool { name: "character_model", about: "Saves a character or vehicle as a .glb with its bones, or replaces it by your own 3D model everywhere it appears: every vehicle, split screen, menus. A model without bones gets them worked out, best in a T-pose looking along +Z.", args: &[("who", "string!", "Like Mario, Funky Kong or Mach Bike"), ("model", "string", "Full path of a .glb, .gltf or .obj"), ("detail", "integer", "Largest picture side, 128 if left out"), ("save_to", "string", "Or: full path of a .glb to write")], reads: false, run: character },
    Tool { name: "song_find", about: "Songs of the game, of the library and of every pack.", args: &[("find", "string", "Words in the name"), ("from", "integer", "Where to go on"), ("count", "integer", "How many, 40 if left out")], reads: true, run: song_find },
    Tool { name: "song_import", about: "Turns any sound file (mp3, ogg, flac, wav, m4a) into a song for the game and keeps it in the library.", args: &[("file", "string!", "Full path"), ("name", "string", "Its name"), ("loop_start", "number", "Seconds where it goes on after the end; 0 if left out")], reads: false, run: song_import },
    Tool { name: "song_set", about: "Lets another song play instead of one of the game's, in the open distribution. For the song of one own track use dist_edit with music.", args: &[("song", "string!", "File name of the game's song, like n_Circuit32_n.brstm, or its name"), ("with", "string", "Full path of the new song; leave it out to go back")], reads: false, run: song_set },
    Tool { name: "sound_find", about: "Sound effects and voices of the game: items, engines, menus, what characters shout.", args: &[("find", "string", "Words, like \"Mario hits\" or \"boost\""), ("from", "integer", "Where to go on"), ("count", "integer", "How many, 40 if left out")], reads: true, run: sound_find },
    Tool { name: "sound_set", about: "Replaces recordings of a sound effect or voice in the open distribution, or saves one as .wav. The new one gets the old one's loudness and has to be about as short.", args: &[("recording", "string!", "Number from sound_find, like \"12/3\""), ("with", "string", "Full path of a sound file; leave it out to go back"), ("save_to", "string", "Or: full path of a .wav to write")], reads: false, run: sound_set },
    Tool { name: "text_find", about: "Finds words the game shows: names, menus, messages.", args: &[("find", "string!", "Words to look for"), ("from", "integer", "Where to go on"), ("count", "integer", "How many, 40 if left out")], reads: true, run: text_find },
    Tool { name: "text_set", about: "Changes texts in the open distribution. Codes in { } are colours, sizes and values: keep those that matter.", args: &[("texts", "objects!", "List of {id: from text_find, like \"Common/2454\", text: new text, or null to go back}")], reads: false, run: text_set },
    Tool { name: "rules", about: "How vehicles and characters drive and which items come up in which place: shows the numbers and changes them in the open distribution.", args: &[("vehicle", "string", "Its name"), ("character", "string", "Its name: its numbers are added to the vehicle's"), ("items", "string", "players or computer: item odds for each place"), ("values", "object", "New numbers. Vehicles and characters: {\"Top speed\": 90}. Items: {\"Star\": [12 numbers for places 1 to 12], or one number for all, \"Everything else\": 0}; these are shares: the studio scales each place to the total of 200 the game wants. null goes back to the game's own"), ("speed_of_all", "number", "Makes everything faster or slower: 1 is normal, 1.3 is a lot")], reads: false, run: rules_ },
    Tool { name: "menu_open", about: "Opens a menu file and lists its screens (buttons, bars, displays in a race) and its layouts.", args: &[("menu", "string!", "MenuSingle, MenuMulti, MenuOther, Race, Title, Award, Event, Globe, Present or Channel"), ("find", "string", "Words in the names")], reads: true, run: menu_open },
    Tool { name: "menu_look", about: "Draws one screen or layout of the open menu file like the game does, and lists what's on it with places and values.", args: &[("part", "string!", "Path from menu_open, ending in .brctr (screen) or .brlyt (layout)"), ("wide", "boolean", "16:9, true if left out"), ("around", "boolean", "With the background and bars around it"), ("chosen", "integer", "Show this button as if it were chosen"), ("movement", "string", "For layouts: path of a .brlan to show"), ("time", "number", "Moment: seconds for screens, frame for movements")], reads: true, run: menu_look },
    Tool { name: "menu_edit", about: "Changes a screen or layout of the open menu file. The same part is changed in every other menu file that has it. Goes into the open distribution.",
        args: &[("part", "string!", "Path ending in .brctr, .brlyt or .brlan"), ("changes", "objects!", "Screens: {variant: number or name, place: {x, y, z, stretch_x, stretch_y}, screen: \"wide\"|\"4:3\"|both if left out, delay, word: {pane, text id number}}. Layouts: {pane: name, x, y, z, turn, stretch_x, stretch_y, width, height, alpha (0 to 255), shown, text, colour (or four corners as list), picture (path of a PNG or JPG)} | {do: add_picture, into: pane, picture: path, x, y, width, height} | {do: add_text, into, text, x, y, width, height} | {do: copy, pane} | {do: delete, pane} | {do: order, pane, by: steps to the front}. Movements: {length: frames, repeats: true}"), ("only_here", "boolean", "Leave the other menu files as they are")], reads: false, run: menu_edit },
    Tool { name: "menu_undo", about: "Takes back the last menu_edit.", args: &[], reads: false, run: menu_undo },
    Tool { name: "letters", about: "The letters the game writes with: shows a font, draws it anew from any typeface, or puts a picture in place of one sign. Goes into the open distribution.", args: &[("font", "string", "Part of its name: kanji (nearly all words), rodan, blue, red, extension, indicator"), ("typeface", "string", "Full path of a .ttf or .otf"), ("more", "string", "Extra signs to add from that typeface"), ("style", "object", "size (1), lift, spacing, fill [r,g,b], fill_low, edge, edge_width"), ("sign", "string", "One sign to replace"), ("picture", "string", "Full path of the picture for it")], reads: false, run: letters_ },
    Tool { name: "video", about: "The game's videos (title screen, cups, endings): lists them, shows a moment, saves one as .mp4, or makes a new one from any video, picture or folder of pictures. Goes into the open distribution.", args: &[("video", "string", "Its name or path; without it all are listed"), ("at", "number", "Second to show"), ("with", "string", "Full path of what replaces it"), ("cut", "object", "from (seconds), seconds (0 keeps the original's length), quality (1 to 100), fill (cut the sides off instead of bars), sound (path)"), ("save_to", "string", "Full path of an .mp4 to write")], reads: false, run: video },
];

// ---- distributions
pub fn source(d: &Desk, at: &str) -> PathBuf { files::source(&d.set, d.dist.as_ref().map(|x| &x.1), at).0 }
/// The open distribution as it is on disk now, as the studio's window may have changed it.
fn open(d: &mut Desk) -> Res<&mut (PathBuf, Dist)> {
    if let Some((p, x)) = &mut d.dist { if p.is_file() { *x = Dist::load(p)?; } } else { let dir = d.set.library.join("distributions"); let p = dir.join("My Distribution.json"); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?; let x = if p.is_file() { Dist::load(&p)? } else { fresh("My Distribution") }; x.save(&p)?; d.dist = Some((p, x)); }
    Ok(d.dist.as_mut().unwrap())
}
fn fresh(n: &str) -> Dist { Dist { name: n.into(), cups: vec![Cup { name: "First Cup".into(), tracks: vec![] }], ..Default::default() } }
/// Puts changed files of the game into the distribution, and says which one.
pub fn keep(d: &mut Desk, l: &[(String, Vec<u8>)]) -> Res<String> { let (p, x) = open(d)?; actors::put_all(p, x, l)?; Ok(x.name.clone()) }
fn dist_open(d: &mut Desk, a: A) -> Res<Out> {
    let n = a.str("name")?; let dir = d.set.library.join("distributions"); let p = dir.join(format!("{}.json", dist::folder(n)));
    let x = if p.is_file() { Dist::load(&p)? } else if a.on("create", false) { std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?; let x = fresh(n); x.save(&p)?; x } else { let l = super::track::game_dists(d); return Err(format!("There's no distribution {n}. {} Use create to make it.", if l.is_empty() { "There are none yet.".into() } else { format!("There are: {}.", l.join(", ")) })) };
    d.dist = Some((p, x)); d.menu = None; dist_show(d, a)
}
fn dist_show(d: &mut Desk, _: A) -> Res<Out> {
    if d.dist.is_none() { return Err("No distribution is open. Use dist_open.".into()); } let (p, x) = open(d)?.clone(); let disc = dist::disc_files(&d.set.game); let own = if x.own.as_os_str().is_empty() { vec![] } else { dist::mod_files(&x.own, &disc).into_iter().map(|f| f.0).collect() }; let many = x.count() > 150;
    Ok(json!({"name": x.name, "about": x.about, "file": p, "start": x.start, "steady": x.steady, "cups": x.cups.iter().enumerate().map(|(i, c)| json!({"cup": i, "name": c.name, "tracks": if many { json!(c.tracks.len()) } else { c.tracks.iter().enumerate().map(|(k, t)| json!({"track": k, "name": t.name, "by": t.by, "file": t.file, "slot": dist::slot_name(t.slot), "laps": t.laps, "music": t.music, "tags": t.tags})).collect() }})).collect::<Vec<_>>(), "mods": x.mods, "changed_files": own, "songs": x.songs, "sounds": x.effects, "texts": x.words, "rules_changed": x.rules.len()}).into())
}
fn slot(v: &Value) -> Res<u8> { if let Some(n) = v.as_u64() { return Ok(n.min(255) as u8); } let n = v.as_str().unwrap_or(""); if n.eq_ignore_ascii_case("automatic") { return Ok(dist::AUTO); } SLOTS.iter().position(|s| s.0.eq_ignore_ascii_case(n)).map(|i| i as u8).ok_or_else(|| format!("There's no course \"{n}\". Use Automatic or one of: {}.", SLOTS.map(|s| s.0).join(", "))) }
fn track_values(t: &mut Entry, a: A) -> Res<()> { if let Some(n) = a.text("name") { t.name = n.into(); } if let Some(n) = a.text("by") { t.by = n.into(); } if a.has("tags") { t.tags = a.words("tags").iter().map(|s| (*s).into()).collect(); } if a.has("laps") { t.laps = a.count("laps", 0).min(9) as u8; } if let Some(v) = a.get("slot") { t.slot = slot(v)?; } if let Some(m) = a.text("music") { t.music = if m.is_empty() { None } else { if !Path::new(m).is_file() { return Err(format!("There's no {m}.")); } Some(m.into()) }; } Ok(()) }
fn dist_edit(d: &mut Desk, a: A) -> Res<Out> {
    if d.dist.is_none() { return Err("No distribution is open. Use dist_open.".into()); } let (p, mut x) = open(d)?.clone();
    for (n, c) in a.list("changes").iter().enumerate() {
        let c = A(c); let mut go = || -> Res<()> {
            let at = |k: &str, n: usize| -> Res<usize> { let i = c.int(k).ok_or_else(|| format!("\"{k}\" is needed, as a number."))? as usize; if i < n { Ok(i) } else { Err(format!("There's no {k} {i}.")) } }; let cups = x.cups.len();
            match c.str("do")? {
                "cup_add" => { let i = c.count("at", cups).min(cups); x.cups.insert(i, Cup { name: c.text("name").unwrap_or("New Cup").into(), tracks: vec![] }); } "cup_set" => x.cups[at("cup", cups)?].name = c.str("name")?.into(), "cup_move" => { let i = at("cup", cups)?; let to = at("to", cups)?; let v = x.cups.remove(i); x.cups.insert(to, v); } "cup_delete" => _ = x.cups.remove(at("cup", cups)?),
                "track_add" => {
                    let i = at("cup", cups)?; let n = c.str("track")?; let ((name, by), file) = super::track::named(d, n)?; let mut e = Entry { slot: SLOTS.iter().position(|s| file.file_stem().is_some_and(|f| f == s.1)).map_or(dist::AUTO, |i| i as u8), name: crate::cups::without_version(&name).join(" "), by, file, ..Default::default() };
                    track_values(&mut e, c)?; let l = &mut x.cups[i].tracks; let to = c.count("at", l.len()).min(l.len()); l.insert(to, e);
                }
                "track_set" => { let i = at("cup", cups)?; let k = at("track", x.cups[i].tracks.len())?; track_values(&mut x.cups[i].tracks[k], c)?; } "track_delete" => { let i = at("cup", cups)?; let k = at("track", x.cups[i].tracks.len())?; x.cups[i].tracks.remove(k); }
                "track_move" => { let i = at("cup", cups)?; let k = at("track", x.cups[i].tracks.len())?; let j = if c.has("to_cup") { at("to_cup", cups)? } else { i }; let t = x.cups[i].tracks.remove(k); let l = &mut x.cups[j].tracks; let to = c.count("to", l.len()).min(l.len()); l.insert(to, t); }
                "set" => { if let Some(n) = c.text("name") { x.name = n.into(); } if let Some(n) = c.text("about") { x.about = n.into(); } x.steady = c.on("steady", x.steady); match c.get("start") { Some(Value::Number(n)) => x.start = Start::Track(n.as_u64().unwrap_or(0) as u32), Some(Value::String(s)) => x.start = if s.eq_ignore_ascii_case("title") { Start::Title } else { Start::Browser }, _ => {} } }
                "mod_add" => { let f = c.path("folder")?; if !f.is_dir() { return Err(format!("There's no folder {}.", f.display())); } x.mods.push(Mod { name: c.text("name").map_or_else(|| library::pack_name(&f), Into::into), folder: f, off: false }); } "mod_set" => { let i = at("mod", x.mods.len())?; x.mods[i].off = c.on("off", x.mods[i].off); } "mod_delete" => { let i = at("mod", x.mods.len())?; x.mods.remove(i); }
                w => return Err(format!("There's no \"{w}\".")),
            } Ok(())
        }; go().map_err(|e| format!("Change {n}: {e} Nothing was changed."))?;
    }
    x.save(&p)?; d.dist = Some((p, x)); dist_show(d, a)
}
/// Builds a distribution while telling how far it is.
pub fn build(d: &mut Desk, x: &Dist, out: &Path, o: &crate::play::Options) -> Res<dist::Built> {
    d.game_ready()?; let at = Progress::default(); let (game, prev) = (d.set.game.clone(), d.set.library.join("previews")); let d: &Desk = d; let token = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| { let h = s.spawn(|| { let r = dist::build(x, &game, &prev, out, o, &at); token.store(true, std::sync::atomic::Ordering::Relaxed); r }); let mut n = 0; while !token.load(std::sync::atomic::Ordering::Relaxed) && !h.is_finished() { std::thread::sleep(std::time::Duration::from_millis(50)); n += 1; if n % 20 == 0 { let (a, b) = (at.done.load(std::sync::atomic::Ordering::Relaxed), at.all.load(std::sync::atomic::Ordering::Relaxed)); tell(d, a as f32 / b.max(1) as f32, &at.what.lock().unwrap().clone()); } } h.join().unwrap_or_else(|_| Err("Building went wrong inside the studio.".into())) })
}
fn tell(d: &Desk, k: f32, s: &str) { d.tell(k, s); }
fn dist_build(d: &mut Desk, a: A) -> Res<Out> {
    if d.dist.is_none() { return Err("No distribution is open. Use dist_open.".into()); } let x = open(d)?.1.clone(); let out = if a.has("folder") { a.path("folder")? } else { d.set.output.join(dist::folder(&x.name)) }; let o = d.set.play.clone(); let b = build(d, &x, &out, &o)?;
    Ok(json!({"folder": out, "start_with": b.start, "tracks": b.tracks, "left_out": b.left_out, "how": "In Dolphin: File, Open, and choose start.json. play_start tests it here."}).into())
}

// ---- files of the game
fn game_find(d: &mut Desk, a: A) -> Res<Out> {
    let disc = dist::disc_files(&d.set.game); let own = |at: &str| d.dist.as_ref().is_some_and(|x| !x.1.own.as_os_str().is_empty() && x.1.own.join(at).is_file());
    let l: Vec<Value> = disc.values().filter_map(|at| { let n = files::describe(at).map(|x| x.1).unwrap_or_default(); let o = own(at); (fits(a.text("find"), &format!("{n} {at}")) && (!a.on("changed", false) || o)).then(|| json!({"file": at, "is": n, "changed": o})) }).collect(); let (l, more) = part(l, a, 40); Ok(json!({"files": l, "list": more}).into())
}
fn game_file(d: &mut Desk, a: A) -> Res<Out> {
    let n = a.str("file")?; let loose = Path::new(n).is_absolute(); let at = if loose { n.to_owned() } else { dist::disc_files(&d.set.game).get(&n.to_lowercase().replace('\\', "/")).cloned().ok_or_else(|| format!("The disc has no {n}. Search with game_find."))? }; let what = a.text("do").unwrap_or("list");
    if what == "reset" { if loose { return Err("Only files of the game can go back.".into()); } let x = open(d)?; let p = x.1.own.join(&at); if x.1.own.as_os_str().is_empty() || !p.is_file() { return Ok("It's the game's own already.".into()); } std::fs::remove_file(&p).map_err(|e| e.to_string())?; d.menu = None; return Ok("Back to the game's own.".into()); }
    let from = if loose { PathBuf::from(n) } else { source(d, &at) }; let raw = std::fs::read(&from).map_err(|e| format!("{}: {e}", from.display()))?; let inner = a.text("inside"); let mut arc = Archive::parse(&raw); let get = |arc: &Res<Archive>| -> Res<Vec<u8>> { match inner { Some(i) => arc.as_ref().map_err(Clone::clone)?.get(i).map(<[u8]>::to_vec).ok_or_else(|| format!("There's no {i} in {at}.")), None => Ok(raw.clone()) } };
    let safe = |p: &Path, d: &Desk| if inside(p, &d.set.game) { Err("The game's own folder is never changed.".to_owned()) } else { Ok(()) };
    let new = match what {
        "list" => { if let Some(i) = inner { let b = get(&arc)?; if b.starts_with(b"bres") { let r = Brres::parse(&b)?; return Ok(json!({"models": r.list("3DModels(NW4R)").map(|f| &f.name).collect::<Vec<_>>(), "pictures": r.textures().iter().map(|t| json!({"name": t.name, "size": [t.w, t.h]})).collect::<Vec<_>>()}).into()); } return Ok(json!({"part": i, "bytes": b.len(), "pictures": tpl::count(&b)}).into()); }
            return Ok(match arc { Ok(x) => json!({"file": at, "from": from, "inside": x.entries.iter().filter_map(|e| Some(json!({"part": e.path, "bytes": e.data.as_ref()?.len()}))).collect::<Vec<_>>()}), Err(_) => json!({"file": at, "from": from, "bytes": raw.len(), "is": files::describe(&at).map(|x| x.1)}) }.into()); }
        "save" => { let p = a.path("path")?; safe(&p, d)?; let b = get(&arc)?; if let Some(x) = p.parent() { std::fs::create_dir_all(x).map_err(|e| e.to_string())?; } crate::vfs::write_safely(&p, &b)?; return Ok(json!({"saved": p, "bytes": b.len()}).into()); }
        "model" => { let p = a.path("path")?; safe(&p, d)?; let i = inner.map(str::to_owned).or_else(|| arc.as_ref().ok()?.entries.iter().find(|e| e.path.ends_with(".brres")).map(|e| e.path.clone())).ok_or("There's no model in this file.")?; let b = arc.as_ref().map_err(Clone::clone)?.get(&i).ok_or("There's no such part.")?; crate::vfs::write_safely(&p, &crate::reshape::to_glb(b)?)?; return Ok(json!({"saved": p, "model": i}).into()); }
        "picture" => {
            let mut b = get(&arc)?; let name = a.text("picture").map(str::to_owned).or_else(|| a.int("picture").map(|n| n.to_string())).unwrap_or("0".into()); let bres = b.starts_with(b"bres"); let mut r = if bres { Some(Brres::parse(&b)?) } else { None };
            let old = match &r { Some(r) => { let t = r.textures().into_iter().find(|t| t.name == name).ok_or_else(|| format!("There's no picture {name}."))?; r.image(&t, "")? } None => tpl::get(&b, name.parse().unwrap_or(0))? };
            let Some(i) = super::shape::wanted(a, Some(&old))? else { if a.has("path") { let p = a.path("path")?; safe(&p, d)?; crate::vfs::write_safely(&p, &import::png(&old)?)?; } return pic(json!({"picture": name, "size": [old.w, old.h]}), seen(&old)) };
            let i = i.resized(old.w, old.h); if let Some(r) = &mut r { r.set_image(&name, &i)?; b = std::mem::take(&mut r.bytes); } else { tpl::set(&mut b, name.parse().unwrap_or(0), &i)?; } b
        }
        _ => std::fs::read(a.path("path")?).map_err(|e| e.to_string())?,
    };
    let whole = match inner { Some(i) => { let x = arc.as_mut().map_err(|e| e.clone())?; x.set(i, new); yaz0_pack(&x.write(), 32) } None => new }; if at.contains("Scene/UI") { d.menu = None; }
    if loose { safe(&from, d)?; crate::vfs::write_safely(&from, &whole)?; Ok(json!({"changed": from}).into()) } else { let k = keep(d, &[(at.clone(), whole)])?; Ok(json!({"changed": at, "part": inner, "kept_in": k}).into()) }
}
fn character(d: &mut Desk, a: A) -> Res<Out> {
    let n = a.str("who")?; let who = Who::find(n).ok_or_else(|| format!("There's no \"{n}\". Characters: {}. Vehicles: {}.", CHARACTERS.map(|c| c.0).join(", "), VEHICLES.join(", ")))?; let (set, x) = (d.set.clone(), d.dist.as_ref().map(|x| x.1.clone())); let own = x.as_ref().map(|x| x.own.clone()).filter(|o| !o.as_os_str().is_empty()); let game = set.files();
    if a.has("save_to") { let p = a.path("save_to")?; let g = |at: &str| files::source(&set, x.as_ref(), at).0; crate::vfs::write_safely(&p, &actors::export(&g, who)?)?; return Ok(json!({"saved": p, "note": "In metres. Keep the bones' names to have your changes move like the original."}).into()); }
    let g2 = game.clone(); let src = move |at: &str| { if let Some(o) = &own { let p = o.join(at); if p.is_file() { return p; } } g2.join(at) }; d.tell(0.2, "Fitting the model"); let m = actors::replace(&src, &game, who, maker::open_model(&a.path("model")?)?, a.count("detail", 128) as u32)?; let k = keep(d, &m.files)?; Ok(json!({"replaced": who.name(), "files": m.files.len(), "notes": m.notes, "kept_in": k}).into())
}

// ---- sound
fn song_find(d: &mut Desk, a: A) -> Res<Out> { let l: Vec<Value> = songs::all(&d.set).into_iter().filter(|t| fits(a.text("find"), &format!("{} {} {}", t.name, t.from, t.path.display()))).map(|t| json!({"name": t.name, "from": t.from, "path": t.path, "games_own": t.game})).collect(); let (l, more) = part(l, a, 40); Ok(json!({"songs": l, "list": more}).into()) }
fn song_import(d: &mut Desk, a: A) -> Res<Out> {
    let f = a.path("file")?; let mut s = Sound::open(&f)?; if a.has("loop_start") { s.loop_start = Some(((a.num("loop_start", 0.) * s.rate as f32) as u32).min(s.data.len() as u32 - 1)); } let dir = d.set.library.join("music"); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let n = dist::folder(a.text("name").unwrap_or(&library::label(&f))); let mut to = dir.join(format!("{n}.brstm")); let mut k = 2; while to.exists() { to = dir.join(format!("{n} {k}.brstm")); k += 1; } crate::vfs::write_safely(&to, &s.pack()?)?; Ok(json!({"song": to, "seconds": round(s.seconds())}).into())
}
fn song_set(d: &mut Desk, a: A) -> Res<Out> {
    let n = a.str("song")?; let l: Vec<_> = songs::all(&d.set).into_iter().filter(|t| t.game).collect(); let file = |t: &songs::Tune| t.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let t = l.iter().find(|t| file(t).eq_ignore_ascii_case(n) || library::label(&t.path).eq_ignore_ascii_case(n) || t.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("The game has no song {n}. Search with song_find."))?; let (key, name) = (file(t), t.name.clone());
    let with = if a.has("with") { let p = a.path("with")?; Sound::open(&p)?; Some(p) } else { None }; let (p, x) = open(d)?; match &with { Some(w) => { x.songs.insert(key.clone(), w.clone()); } None => { x.songs.remove(&key); } } x.save(p)?; Ok(json!({"song": name, "file": key, "plays": with, "note": "Most courses have a second song for the last lap: its name ends in \"last lap\"."}).into())
}
const SOUNDS: &str = "sound/revo_kart.brsar";
fn sound_find(d: &mut Desk, a: A) -> Res<Out> {
    let (b, l) = effects::read(&d.set.files().join(SOUNDS))?; let x = d.dist.as_ref().map(|x| &x.1); let l: Vec<_> = l.iter().filter(|f| fits(a.text("find"), &format!("{} {} {}", f.name, effects::GROUPS[f.group], f.raw))).collect(); let (l, more) = part(l, a, 40);
    Ok(json!({"sounds": l.iter().map(|f| json!({"name": f.name, "group": effects::GROUPS[f.group], "recordings": f.plays.iter().map(|p| { let k = effects::key(p.0); json!({"recording": k, "seconds": b.wave(p.0).ok().map(|w| round(w.room as f32 / 8. * 14. / w.rate.max(1) as f32)), "changed_to": x.and_then(|x| x.effects.get(&k))}) }).collect::<Vec<_>>()})).collect::<Vec<_>>(), "list": more}).into())
}
fn sound_set(d: &mut Desk, a: A) -> Res<Out> {
    let k = a.str("recording")?; let id = k.split_once('/').and_then(|(f, w)| Some((f.parse().ok()?, w.parse().ok()?))).ok_or("\"recording\" should look like 12/3.")?; let (b, _) = effects::read(&d.set.files().join(SOUNDS))?; let (w, s) = b.decode(id)?;
    if a.has("save_to") { let p = a.path("save_to")?; let s = Sound { rate: w.rate, loop_start: None, data: s }; crate::vfs::write_safely(&p, &s.wav())?; return Ok(json!({"saved": p, "seconds": round(s.seconds())}).into()); }
    let mut o = json!({"recording": k}); let with = if a.has("with") { let p = a.path("with")?; let s = Sound::open(&p)?; let (rate, data) = effects::fit(&b, id, &s)?; o["seconds"] = round(data.len() as f32 / rate as f32); o["cut_short"] = json!((data.len() as f32 / rate as f32) < s.seconds() - 0.05); Some(p) } else { None };
    let (p, x) = open(d)?; match &with { Some(w) => { x.effects.insert(k.into(), w.clone()); } None => { x.effects.remove(k); } } x.save(p)?; o["plays"] = json!(with); Ok(o.into())
}

// ---- texts and rules
fn text_find(d: &mut Desk, a: A) -> Res<Out> {
    let own = d.dist.as_ref().map(|x| x.1.words.clone()).unwrap_or_default(); let l: Vec<Value> = texts::read(&d.set.files().join("Scene/UI"))?.into_iter().filter_map(|t| { let k = dist::word_key(&t.file, t.id); let now = own.get(&k); fits(a.text("find"), &format!("{} {k} {}", t.low, now.map_or("", |s| s))).then(|| json!({"id": k, "text": t.text, "changed_to": now})) }).collect(); let (l, more) = part(l, a, 40); Ok(json!({"texts": l, "list": more}).into())
}
fn text_set(d: &mut Desk, a: A) -> Res<Out> {
    let all: BTreeMap<String, String> = texts::read(&d.set.files().join("Scene/UI"))?.into_iter().map(|t| (dist::word_key(&t.file, t.id), t.text)).collect(); let (p, x) = open(d)?; let mut n = 0;
    for t in a.list("texts") { let t = A(t); let k = t.str("id")?; if !all.contains_key(k) { return Err(format!("There's no text {k}. Nothing was changed.")); } match t.text("text") { Some(s) => { x.words.insert(k.into(), s.into()); } None => { x.words.remove(k); } } n += 1; } x.save(p)?; let k = x.name.clone(); d.menu = None; Ok(json!({"changed": n, "kept_in": k}).into())
}
fn rules_(d: &mut Desk, a: A) -> Res<Out> {
    let c = Archive::parse(&std::fs::read(source(d, "Race/Common.szs")).map_err(|e| e.to_string())?)?; let get = |n: &str| c.get(n).map(<[u8]>::to_vec).ok_or_else(|| format!("{n} is missing")); let (karts, people) = (get("kartParam.bin")?, get("driverParam.bin")?); let slots = rules::slots(&get("ItemSlot.bin")?).ok_or("ItemSlot.bin is damaged")?; let vals = a.get("values").and_then(Value::as_object); let mut set: Vec<(String, Option<f32>)> = vec![];
    if a.has("speed_of_all") { let v = a.num("speed_of_all", 1.).clamp(0.1, 5.); set.push(("all".into(), (v != 1.).then_some(v))); }
    let find = |l: &[&str], n: &str| l.iter().position(|x| x.eq_ignore_ascii_case(n)).ok_or_else(|| format!("There's no \"{n}\". There are: {}.", l.join(", "))); let who = if let Some(n) = a.text("vehicle") { Some(('v', find(&VEHICLES, n)?)) } else if let Some(n) = a.text("character") { Some(('c', find(&CHARACTERS.map(|c| c.0), n)?)) } else { None };
    let tables: &[usize] = match a.text("items") { Some(w) if w.to_lowercase().starts_with('c') => WHO[1].1, _ => WHO[0].1 };
    for (k, v) in vals.into_iter().flatten() {
        if let Some((t, i)) = who { let s = STATS.iter().find(|s| s.1.eq_ignore_ascii_case(k)).ok_or_else(|| format!("There's no \"{k}\". There are: {}.", STATS.map(|s| s.1).join(", ")))?; let v = if v.is_null() { None } else { Some(v.as_f64().ok_or("Numbers are needed.")? as f32) }; set.push((format!("{t}/{i}/{}", s.0), v)); }
        else if a.has("items") { let rest = k.eq_ignore_ascii_case("everything else"); let which: Vec<usize> = if rest { (0..ITEMS.len()).filter(|i| !vals.into_iter().flatten().any(|(k, _)| k.eq_ignore_ascii_case(ITEMS[*i]))).collect() } else { vec![find(&ITEMS, k)?] }; for i in which { for t in tables { for x in 0..slots[*t].first().map_or(0, Vec::len) { let v = match v { Value::Null => None, Value::Array(l) => l.get(x).and_then(Value::as_f64).map(|v| v as f32), v => v.as_f64().map(|v| v as f32) }; set.push((format!("i/{t}/{i}/{x}"), v)); } } } } else { return Err("Say which: vehicle, character or items.".into()); }
    }
    let changed = set.len(); if changed > 0 { let (p, x) = open(d)?; for (k, v) in set { match v { Some(v) => { x.rules.insert(k, v); } None => { x.rules.remove(&k); } } } x.save(p)?; } let none = BTreeMap::new(); let r = d.dist.as_ref().map_or(&none, |x| &x.1.rules);
    let show = if let Some((t, i)) = who { let b = if t == 'v' { &karts } else { &people }; STATS.iter().map(|s| { let own = rules::f32_at(b, i, s.0); let now = r.get(&format!("{t}/{i}/{}", s.0)); json!({"name": s.1, "now": round(*now.unwrap_or(&own)), "games_own": round(own), "help": s.2}) }).collect::<Value>() }
        else if a.has("items") { ITEMS.iter().enumerate().map(|(i, n)| { let t = tables[0]; let row = slots[t].get(i).cloned().unwrap_or_default(); json!({"item": n, "place_1_to_12": row.iter().enumerate().map(|(x, v)| round(*r.get(&format!("i/{t}/{i}/{x}")).unwrap_or(&(*v as f32)))).collect::<Vec<_>>()}) }).collect() } else { json!({"changed_numbers": r, "note": "Give vehicle, character or items to see their numbers."}) };
    Ok(json!({"rules": show, "changed": changed, "speed_of_all": round(*r.get("all").unwrap_or(&1.))}).into())
}

// ---- menus
fn menu_ready(d: &mut Desk, at: Option<&str>) -> Res<()> {
    if let Some(n) = at { let n = n.trim_end_matches(".szs").rsplit('/').next().unwrap_or(n); if !menus::FILES.contains(&n.split('_').next().unwrap_or(n)) { return Err(format!("There's no menu file {n}. There are: {}.", menus::FILES.join(", "))); } let at = format!("Scene/UI/{n}.szs"); if d.dist.is_some() { open(d)?; } let (set, x) = (d.set.clone(), d.dist.as_ref().map(|x| x.1.clone())); let m = Menu::open(&|f: &str| files::source(&set, x.as_ref(), f).0, &at)?; if d.menu.as_ref().is_none_or(|m| m.at != at) { d.menu_undo.clear(); } d.menu = Some(match &x { Some(x) => m.with_words(&x.words), None => m }); }
    if d.menu.is_none() { return Err("No menu file is open. Use menu_open.".into()); } Ok(())
}
fn menu_open(d: &mut Desk, a: A) -> Res<Out> {
    menu_ready(d, Some(a.str("menu")?))?; let m = d.menu.as_ref().unwrap(); let say = |n: &str| menus::words(n.rsplit('/').next().unwrap_or(n).split('.').next().unwrap_or(n)); let ok = |n: &String| fits(a.text("find"), &format!("{n} {}", say(n)));
    Ok(json!({"menu": m.at, "screens": m.controls().into_iter().filter(&ok).map(|c| { let k = m.control(&c).ok(); json!({"part": c, "is": say(&c), "variants": k.as_ref().map(|k| k.variants.iter().take(12).map(|v| v.name.clone()).collect::<Vec<_>>()), "layout": k.map(|k| m.layout_of(&c, &k))}) }).collect::<Vec<_>>(), "layouts": m.layouts().into_iter().filter(&ok).collect::<Vec<_>>()}).into())
}
fn pane(l: &Layout, p: &Pane, deep: usize) -> Value {
    let kind = match &p.kind { b"pic1" => "picture", b"txt1" => "text", b"wnd1" => "window", b"bnd1" => "area", _ => "group" }; let mut v = json!({"pane": p.name(), "kind": kind, "depth": deep, "shown": p.shown(), "x": round(p.at(0)), "y": round(p.at(1)), "width": round(p.at(8)), "height": round(p.at(9))}); for (i, n, or) in [(5, "turn", 0.), (6, "stretch_x", 1.), (7, "stretch_y", 1.)] { if p.at(i) != or { v[n] = round(p.at(i)); } } if p.alpha() != 255 { v["alpha"] = json!(p.alpha()); }
    if let Some(t) = p.text() { v["text"] = json!(plain(&t)); } if let Some(m) = p.material().and_then(|m| l.mats.get(m)) && m.pictures() > 0 { v["picture"] = json!(l.pics.get(m.picture(0))); } if let Some(c) = p.corners() && c.iter().any(|c| *c != [255; 4]) { v["colour"] = json!(c.map(|c| hex(&c))); } v
}
fn menu_look(d: &mut Desk, a: A) -> Res<Out> {
    menu_ready(d, None)?; let m = d.menu.as_ref().unwrap(); let n = a.str("part")?; let see = |i: mkw_models::tex::Image| rgb8(&i);
    if n.ends_with(".brctr") { let c = m.control(n)?; let l = Look { wide: a.on("wide", true), time: a.num("time", 0.), around: a.on("around", false), picked: a.int("chosen").map(|x| x as usize) }; let (i, _) = m.draw_control(n, Some(&c), &l, 1.15)?;
        let v: Vec<Value> = c.variants.iter().enumerate().map(|(i, v)| { let p = |k: usize| json!({"x": round(v.place[k][0]), "y": round(v.place[k][1]), "stretch_x": round(v.place[k][3]), "stretch_y": round(v.place[k][4])}); json!({"variant": i, "name": v.name, "place_4_3": p(0), "place_wide": p(1), "delay": round(v.delay), "words": c.words.iter().skip(v.words.0).take(v.words.1).map(|(p, id)| json!({"pane": p, "id": dist::word_key(&c.texts, *id), "text": m.word(&c.texts, *id).map(|t| plain(t))})).collect::<Vec<_>>()}) }).collect(); return pic(json!({"layout": m.layout_of(n, &c), "variants": v}), see(i)); }
    let l = m.layout(n)?; let an = a.text("movement").map(|x| m.anim(x)).transpose()?; let (i, _) = m.draw_layout(n, &l, an.as_ref().map(|x| (x, a.num("time", 0.))), 1.); pic(json!({"size": [round(l.size().x), round(l.size().y)], "panes": l.panes().iter().map(|(p, k)| pane(&l, p, *k)).collect::<Vec<_>>(), "movements": m.anims_of(n).iter().map(|x| json!({"part": x, "frames": m.anim(x).map_or(0, |x| x.frames)})).collect::<Vec<_>>(), "used_by": m.users(n)}), see(i))
}
fn rgb8(i: &mkw_models::tex::Image) -> image::RgbImage { image::RgbImage::from_fn(i.w.max(1), i.h.max(1), |x, y| { let k = ((y * i.w + x) * 4) as usize; i.rgba.get(k..k + 3).map_or(image::Rgb([0; 3]), |p| image::Rgb([p[0], p[1], p[2]])) }) }
fn into_menu(d: &mut Desk, c: Change, spread: bool) -> Res<(String, usize)> {
    let m = d.menu.as_mut().ok_or("No menu file is open.")?; for (n, _, b) in &c { m.set(n, b.clone()); } let at = m.files(); let mut l = m.pack(); d.tell(0.4, "Changing the other menus too");
    if spread { let own = d.dist.as_ref().map(|x| x.1.own.clone()).filter(|o| !o.as_os_str().is_empty()); let game = d.set.files(); l.extend(menus::spread(&move |f: &str| { if let Some(o) = &own { let p = o.join(f); if p.is_file() { return p; } } game.join(f) }, &at, &c)?); } let n = l.len(); Ok((keep(d, &l)?, n))
}
fn menu_edit(d: &mut Desk, a: A) -> Res<Out> {
    menu_ready(d, None)?; open(d)?; let m = d.menu.as_ref().unwrap(); let n = a.str("part")?.to_owned(); let was = m.get(&n).map(<[u8]>::to_vec).ok_or_else(|| format!("There's no {n} in this menu file."))?; let l = a.list("changes"); let mut more: Change = vec![]; let mut names = vec![];
    let now = if n.ends_with(".brctr") { let mut c = m.control(&n)?; for x in l { control(&mut c, A(x))?; } c.write() }
        else if n.ends_with(".brlan") { let mut x = m.anim(&n)?; for c in l { let c = A(c); if c.has("length") { let k = c.count("length", x.frames).max(1); let f = k as f32 / x.frames.max(1) as f32; stretch(&mut x, f); x.frames = k; } x.repeats = c.on("repeats", x.repeats); } x.write() }
        else { let mut y = m.layout(&n)?; let dir = n.split('/').next().unwrap_or("").to_owned(); for x in l { if let Some(k) = layout(m, &dir, &mut y, A(x), &mut more)? { names.push(k); } } y.write() };
    let mut c: Change = vec![(n.clone(), Some(was), now)]; c.append(&mut more); let (k, files) = into_menu(d, c.clone(), !a.on("only_here", false))?; d.menu_undo.push(c);
    let mut o = menu_look(d, A(&json!({"part": if n.ends_with(".brlan") { json!(null) } else { json!(n) }}))).unwrap_or_default(); o.say = json!({"changed": n, "files_changed": files, "new_panes": names, "kept_in": k}); Ok(o)
}
fn stretch(x: &mut Anim, f: f32) { for k in x.tracks.iter_mut().flat_map(|t| &mut t.sets).flat_map(|s| &mut s.1).flat_map(|c| &mut c.keys) { k.at *= f; k.slope /= f; } }
fn control(c: &mut Control, a: A) -> Res<()> {
    let i = match a.get("variant") { Some(Value::String(s)) => c.variants.iter().position(|v| v.name.eq_ignore_ascii_case(s)), Some(v) => v.as_u64().map(|x| x as usize), None => Some(0) }.filter(|i| *i < c.variants.len()).ok_or("There's no such variant.")?;
    let on: &[usize] = match a.text("screen") { Some("wide") => &[1], Some("4:3") => &[0], _ => &[0, 1] }; if let Some(p) = a.get("place") { let p = A(p); for k in on { for (j, n) in ["x", "y", "z", "stretch_x", "stretch_y"].iter().enumerate() { let v = &mut c.variants[i].place[*k][j]; *v = p.num(n, *v); } } } let v = &mut c.variants[i]; v.delay = a.num("delay", v.delay);
    if let Some(w) = a.get("word") { let w = A(w); let r = v.words; let id = w.int("id").or_else(|| i64::from_str_radix(w.text("id")?.rsplit('/').next()?, 16).ok()).ok_or("\"word\" needs an id.")?; let p = w.text("pane"); let x = c.words.iter_mut().skip(r.0).take(r.1).find(|x| p.is_none_or(|p| x.0 == p)).ok_or("This variant has no such word.")?; x.1 = id as u32; } Ok(())
}
fn layout(m: &Menu, dir: &str, l: &mut Layout, a: A, more: &mut Change) -> Res<Option<String>> {
    let mut picture = |p: PathBuf| -> Res<(String, (f32, f32))> { let (f, b, s) = screens::own_picture(m, dir, &p)?; more.push((format!("{dir}/timg/{f}"), None, b)); Ok((f, s)) }; let root = l.root.name(); let into = a.text("into").unwrap_or(&root).to_owned();
    let mut made = None; let name = match a.text("do").unwrap_or("set") {
        "add_picture" => { let (f, s) = picture(a.path("picture")?)?; let k = l.add_picture(&into, "own_pic", &f, a.num("width", s.0), a.num("height", s.1))?; made = Some(k.clone()); k } "add_text" => { let k = l.add_text(&into, "own_text", a.str("text")?, a.num("width", 300.), a.num("height", 60.))?; made = Some(k.clone()); k }
        "copy" => { let k = l.copy(a.str("pane")?)?; made = Some(k.clone()); k } "delete" => { l.remove(a.str("pane")?)?; return Ok(None); } "order" => { l.order(a.str("pane")?, a.int("by").unwrap_or(1) as isize)?; return Ok(None); }
        "set" => { let k = a.str("pane")?.to_owned(); if a.has("picture") { let (f, _) = picture(a.path("picture")?)?; let t = l.picture(&f); let i = l.root.find(&k).and_then(Pane::material).ok_or_else(|| format!("{k} shows no picture."))?; l.mats[i].set_picture(0, t); } k } w => return Err(format!("There's no \"{w}\".")),
    };
    let p = l.root.find_mut(&name).ok_or_else(|| format!("There's nothing called {name} on this screen."))?; for (i, (n, _)) in PLACE.iter().enumerate() { if a.has(n) { p.put(i, a.num(n, 0.)); } } if a.has("alpha") { p.set_alpha(a.count("alpha", 255).min(255) as u8); } if a.has("shown") { p.show(a.on("shown", true)); } if made.is_none() && let Some(t) = a.text("text") { if p.text().is_none() { return Err(format!("{name} isn't a text.")); } p.set_text(t); }
    if let Some(v) = a.get("colour") { let l: Vec<[u8; 3]> = match v { Value::Array(l) if l.len() == 4 => l.iter().map(colour).collect::<Res<_>>()?, v => vec![colour(v)?; 4] }; if p.text().is_some() { for i in 0..2 { let k = p.ink(i)[3]; let c = l[i * 2]; p.set_ink(i, [c[0], c[1], c[2], k]); } } else if let Some(old) = p.corners() { for i in 0..4 { p.set_corner(i, [l[i][0], l[i][1], l[i][2], old[i][3]]); } } else { return Err(format!("{name} has no colour of its own.")); } } Ok(made)
}
fn menu_undo(d: &mut Desk, _: A) -> Res<Out> { menu_ready(d, None)?; let Some(c) = d.menu_undo.pop() else { return Ok("There's nothing to take back.".into()) }; let c: Change = c.into_iter().filter_map(|(n, w, b)| Some((n, Some(b), w?))).collect(); let n = c[0].0.clone(); into_menu(d, c, true)?; Ok(json!({"taken_back": n}).into()) }

// ---- letters and videos
fn letters_(d: &mut Desk, a: A) -> Res<Out> {
    let mut arc = Archive::parse(&std::fs::read(source(d, FONTS)).map_err(|e| e.to_string())?)?; let l = letters::read(&arc); let w = a.text("font").unwrap_or("kanji").to_lowercase(); let (at, mut f) = l.iter().find(|x| x.0.contains(&w)).cloned().ok_or_else(|| format!("There's no font {w}. There are: {}.", l.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", ")))?; let mut say = json!({"font": at, "signs": f.signs.len()});
    if a.has("typeface") { let b = std::fs::read(a.path("typeface")?).map_err(|e| e.to_string())?; let (n, none) = letters::retype(&mut f, b, &a.of("style")?.unwrap_or_default(), true, a.text("more").unwrap_or(""))?; say["drawn_anew"] = json!(n); say["typeface_lacks"] = json!(none.chars().take(80).collect::<String>()); }
    if let Some(s) = a.text("sign") { let c = s.chars().next().ok_or("\"sign\" is empty.")?; let g = letters::from_picture(&f, &super::shape::load(&a.path("picture")?)?); f.put(c, g)?; say["replaced"] = json!(s); }
    let show = sheet(&f); if a.has("typeface") || a.has("sign") { arc.set(&at, f.write()?); say["kept_in"] = json!(keep(d, &[(FONTS.into(), yaz0_pack(&arc.write(), 32))])?); d.menu = None; } pic(say, show)
}
fn sheet(f: &Font) -> image::RgbImage { let (n, w, h) = (24u32, 40u32, f.cell.1 as u32 + 6); let l: Vec<char> = f.signs.keys().filter_map(|c| char::from_u32(*c as u32)).take(240).collect(); let mut o = image::RgbImage::from_pixel(n * w, (l.len() as u32).div_ceil(n).max(1) * h, image::Rgb([60, 64, 72])); for (i, c) in l.iter().enumerate() { let Some(g) = f.glyph(*c) else { continue }; let (x0, y0) = (i as u32 % n * w + 2, i as u32 / n * h + 3); for y in 0..g.image.h { for x in 0..g.image.w.min(w - 2) { let k = ((y * g.image.w + x) * 4) as usize; let Some(p) = g.image.rgba.get(k..k + 4) else { continue }; if x0 + x < o.width() && y0 + y < o.height() { let q = o.get_pixel_mut(x0 + x, y0 + y); for c in 0..3 { q.0[c] = ((p[c] as u32 * p[3] as u32 + q.0[c] as u32 * (255 - p[3] as u32)) / 255) as u8; } } } } } o }
fn video(d: &mut Desk, a: A) -> Res<Out> {
    let l: Vec<String> = dist::disc_files(&d.set.game).into_values().filter(|f| f.ends_with(".thp")).collect(); let Some(n) = a.text("video") else { return Ok(l.iter().map(|f| json!({"video": f, "is": film::name(f)})).collect::<Value>().into()) };
    let at = l.iter().find(|f| f.eq_ignore_ascii_case(n) || film::name(f).eq_ignore_ascii_case(n)).or_else(|| l.iter().find(|f| fits(Some(n), &format!("{f} {}", film::name(f))))).ok_or_else(|| format!("There's no video {n}."))?.clone(); let done = AtomicU32::new(0);
    if a.has("with") { let like = Movie::parse(std::fs::read(d.set.files().join(&at)).map_err(|e| e.to_string())?)?; d.tell(0.1, "Making the video"); let b = film::make(&like, &at, &a.path("with")?, &a.of("cut")?.unwrap_or_default(), &done)?; let m = Movie::parse(b.clone())?; let k = keep(d, &[(at.clone(), b)])?; return pic(json!({"replaced": at, "seconds": round(m.seconds()), "kept_in": k}), rgb8(&m.picture(m.len() / 2)?)); }
    let m = Movie::parse(std::fs::read(source(d, &at)).map_err(|e| e.to_string())?)?; let mut say = json!({"video": at, "is": film::name(&at), "size": [m.w, m.h], "seconds": round(m.seconds()), "pictures_a_second": round(m.fps), "sound": m.channels > 0}); if a.has("save_to") { let p = a.path("save_to")?; film::save_mp4(&m, &at, &p, &done)?; say["saved"] = json!(p); } let i = ((a.num("at", m.seconds() / 2.) * m.fps) as usize).min(m.len().saturating_sub(1)); pic(say, rgb8(&m.picture(i)?))
}
