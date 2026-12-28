//! Finished mods: opening them, seeing what they change, putting single things back, sharing; and the game's real menus.

use std::time::{Duration, Instant};

use serde_json::json;

use super::{A, Desk, Out, Res, Tool, fits, game, hex, part, pic, rgb, track::write_on};
use crate::{compare::{self, Change, Kind, Sides}, dist::{self, COLOUR_OF}, drive::Drive, live::{self, SCREENS}, play::{Options, Pad}, share};

pub const TOOLS: &[Tool] = &[
    Tool { name: "mod_open", about: "Opens a finished mod of somebody else as a distribution that can be changed like any other: a build of this studio, anything made for Riivolution, a folder of changed game files, or a .zip of these. Everything is copied; the original stays as it is.", args: &[("from", "string!", "Full path of the folder or .zip")], reads: false, run: open },
    Tool { name: "mod_share", about: "Builds the open distribution and packs it as a .zip that a friend unpacks and starts with a double click. They bring their own copy of the game. Answers with a version sign: everyone who plays together online needs the same one.", args: &[("to", "string!", "Full path of the .zip to write")], reads: false, run: pack },
    Tool { name: "changes", about: "Everything the open distribution changes, compared with the game itself: characters, vehicles, items, menu screens and pictures, letters, texts, songs, sounds, videos, rules, colours, code. The same thing in many files is one change.", args: &[("kind", "string", "Only one kind, like Characters or \"Menu pictures\"; without it and without find you get how many there are of each"), ("find", "string", "Words in the name, texts or file"), ("from", "integer", "Where to go on"), ("count", "integer", "How many, 40 if left out")], reads: true, run: list },
    Tool { name: "change_look", about: "Shows a change: the game's own on the left, the distribution's on the right.", args: &[("change", "string!", "Its id from changes"), ("turn", "number", "For models: degrees to turn them, 30 if left out")], reads: true, run: look },
    Tool { name: "change_undo", about: "Puts the game's own back for some changes, and leaves all others. dist_undo takes this back.", args: &[("changes", "texts", "Ids from changes"), ("kind", "string", "Or everything of one kind")], reads: false, run: undo },
    Tool { name: "menu_colours", about: "The colours that mark players in menus (the glowing frame around a chosen button, and so on). Shows them, or changes them in the open distribution.", args: &[("who", "string", "all, 1, 2, 3, 4 or grey: shared by all players, one player, or what can't be chosen"), ("main", "string", "Colour like #ffff00"), ("second", "string", "The second colour of the shine"), ("glow", "string", "Colour of the glow around it"), ("reset", "boolean", "The game's own again")], reads: false, run: colours },
    Tool { name: "screen_go", about: "Runs the real game with the open distribution on a hidden screen, goes straight to one of its menus and takes a picture, with a list of the parts on it. menu_open and menu_look show the same parts for changing. Afterwards play_do and play_look work as usual.", args: &[("screen", "string", "Its name; leave it out for a list. Also a section number of the game, like 0x54"), ("fresh", "boolean", "Start the game again first, so that new changes show")], reads: false, run: screen },
];
fn kind(n: &str) -> Res<Kind> { Kind::ALL.into_iter().find(|k| k.name().eq_ignore_ascii_case(n) || format!("{k:?}").eq_ignore_ascii_case(n)).ok_or_else(|| format!("There's no kind \"{n}\". There are: {}.", Kind::ALL.map(Kind::name).join(", "))) }
fn found(d: &mut Desk) -> Res<Vec<Change>> { d.game_ready()?; let x = game::open(d)?.1.clone(); compare::all(&x, &d.set.game, &Default::default()) }
fn open(d: &mut Desk, a: A) -> Res<Out> {
    d.game_ready()?; let from = a.path("from")?; if !from.exists() { return Err(format!("{} doesn't exist.", from.display())); } let o = share::open(&from, &d.set.library, &d.set.game, &Default::default())?; let x = dist::Dist::load(&o.file)?;
    d.set.dist = Some(o.file.clone()); _ = d.set.save(); d.menu = None; d.dist = Some((o.file, x)); Ok(json!({"opened_as": o.name, "tracks": o.tracks, "changed_files": o.files, "notes": o.notes, "next": "changes lists what it does; change_look shows single ones."}).into())
}
fn pack(d: &mut Desk, a: A) -> Res<Out> {
    d.game_ready()?; let to = a.path("to")?; if !share::is_package(&to) { return Err("\"to\" should end in .zip.".into()); } let x = game::open(d)?.1.clone(); let out = d.set.output.join(dist::folder(&x.name)); let o = d.set.play.clone(); let b = game::build(d, &x, &out, &o)?; let s = share::pack(&x, &out, &to, &Default::default())?;
    Ok(json!({"file": to, "version_sign": s, "megabytes": to.metadata().map_or(0, |m| m.len() >> 20), "tracks": b.tracks, "left_out": b.left_out}).into())
}
fn list(d: &mut Desk, a: A) -> Res<Out> {
    let all = found(d)?; if !a.has("kind") && !a.has("find") { let n: serde_json::Map<_, _> = Kind::ALL.into_iter().filter_map(|k| { let n = all.iter().filter(|c| c.kind == k).count(); (n > 0).then(|| (k.name().to_owned(), n.into())) }).collect(); return Ok(json!({"changes": n}).into()); }
    let k = a.text("kind").map(kind).transpose()?; let l: Vec<&Change> = all.iter().filter(|c| k.is_none_or(|k| k == c.kind) && fits(a.text("find"), &format!("{} {} {} {} {}", c.name, c.note, c.before, c.after, c.places.first().map_or("", |p| &p.0)))).collect(); let (l, more) = part(l, a, 40);
    Ok(json!({"changes": l.iter().map(|c| { let mut v = json!({"id": c.key(), "name": c.name, "kind": c.kind.name(), "in_files": c.files()}); if !c.note.is_empty() { v["note"] = c.note.clone().into(); } if !c.before.is_empty() || !c.after.is_empty() { v["before"] = c.before.clone().into(); v["after"] = c.after.clone().into(); } v }).collect::<Vec<_>>(), "list": more}).into())
}
fn look(d: &mut Desk, a: A) -> Res<Out> {
    let id = a.str("change")?; let c = found(d)?.into_iter().find(|c| c.key() == id).ok_or("There's no such change (any more). Use changes for a list.")?; let s = Sides::of(&game::open(d)?.1.clone(), &d.set.game); let turn = a.num("turn", 30.).to_radians();
    let say = json!({"name": c.name, "kind": c.kind.name(), "note": c.note, "before": c.before, "after": c.after, "places": c.places.iter().take(12).collect::<Vec<_>>(), "all_places": c.places.len()}); if !c.kind.has_picture() { return Ok(say.into()); }
    let mut both = image::RgbImage::from_pixel(1290, 480, image::Rgb([24, 25, 29])); for (i, w) in ["The game's own", "Here"].into_iter().enumerate() { let x = i as i64 * 650; match compare::picture(&c, &s, i == 1, d.gpu()?, 640, 480, turn) { Ok(p) => image::imageops::overlay(&mut both, &rgb(p), x, 0), Err(e) => write_on(&mut both, x as f32 + 20., 240., 18., &e, [200, 200, 200]) } write_on(&mut both, x as f32 + 12., 26., 20., w, [255, 220, 90]); } pic(say, both)
}
fn undo(d: &mut Desk, a: A) -> Res<Out> {
    let ids: Vec<&str> = a.list("changes").iter().filter_map(|v| v.as_str()).collect(); let k = a.text("kind").map(kind).transpose()?; if ids.is_empty() && k.is_none() { return Err("Say which changes, or which kind.".into()); } let all = found(d)?; if let Some(x) = ids.iter().find(|i| !all.iter().any(|c| c.key() == **i)) { return Err(format!("There's no change {x} (any more).")); }
    let was: Vec<String> = all.iter().map(Change::key).collect(); let l: Vec<Change> = all.into_iter().filter(|c| k == Some(c.kind) || ids.contains(&c.key().as_str())).collect(); if l.is_empty() { return Err("There's nothing of that kind.".into()); } let game = d.set.game.clone(); let (_, x) = game::open(d)?; let files = compare::restore(&l, x, &game)?; game::settle(d, files)?;
    let left: std::collections::BTreeSet<String> = found(d)?.iter().map(Change::key).collect(); let asked: std::collections::BTreeSet<String> = l.iter().map(Change::key).collect(); let more: Vec<&String> = was.iter().filter(|k| !left.contains(*k) && !asked.contains(*k)).collect();
    Ok(json!({"put_back": l.iter().take(50).map(|c| &c.name).collect::<Vec<_>>(), "all": l.len(), "went_back_with_them": more.iter().take(50).collect::<Vec<_>>(), "all_that_went_back_with_them": more.len()}).into())
}
fn colours(d: &mut Desk, a: A) -> Res<Out> {
    d.game_ready()?; let own = dist::colours_of(&d.set.game).ok_or("The game's code couldn't be read.")?; let who = a.text("who").map(|w| ["all", "1", "2", "3", "4", "grey"].iter().position(|x| x.eq_ignore_ascii_case(w)).ok_or("\"who\" should be all, 1, 2, 3, 4 or grey.")).transpose()?;
    let new = [a.colour("main")?, a.colour("second")?, a.colour("glow")?]; let reset = a.on("reset", false); if reset || new.iter().any(Option::is_some) { let who: Vec<usize> = match who { Some(w) => vec![w], None if reset => (0..6).collect(), None => return Err("Say whose colours, with \"who\".".into()) }; let x = &mut game::open(d)?.1; let now = x.colours(&own); for w in who { for i in 0..3 { if reset { x.set_colour(&own, w, i, own[w][i]); } else if let Some(c) = new[i] { x.set_colour(&own, w, i, [c[0], c[1], c[2], now[w][i][3]]); } } } game::settle(d, vec![])?; }
    let now = game::open(d)?.1.colours(&own); Ok(json!((0..6).map(|i| json!({"who": COLOUR_OF[i], "main": hex(&now[i][0]), "second": hex(&now[i][1]), "glow": hex(&now[i][2]), "changed": now[i] != own[i]})).collect::<Vec<_>>()).into())
}
fn screen(d: &mut Desk, a: A) -> Res<Out> {
    let own; let Some(n) = a.text("screen") else { let mut g = serde_json::Map::new(); for s in SCREENS { g.entry(s.group).or_insert(json!([])).as_array_mut().unwrap().push(s.name.into()); } return Ok(json!({"screens": g}).into()) }; let number = n.strip_prefix("0x").and_then(|n| u32::from_str_radix(n.split(' ').next()?, 16).ok()); if let Some(id) = number { own = live::Screen { id, from: id, keys: "", group: "", name: "by number" }; } else { own = SCREENS[0]; } let s = SCREENS.iter().find(|s| s.name.eq_ignore_ascii_case(n)).or(number.map(|_| &own)).ok_or_else(|| format!("There's no screen \"{n}\". There are: {}.", SCREENS.iter().map(|s| s.name).collect::<Vec<_>>().join(", ")))?;
    d.game_ready()?; let there = d.live && d.drive.as_ref().is_some_and(Drive::running); if !there || a.on("fresh", false) {
        d.drive = None; d.playing = None; let x = game::open(d)?.1.clone(); let out = d.set.output.join(dist::folder(&x.name)); let o = Options { pad: Pad::GameCube, live: true, ..d.set.play.clone() }; let b = game::build(d, &x, &out, &o)?; let dol = super::play::dolphin(d)?; d.tell(0.3, "The game is starting"); d.drive = Some(Drive::start(&dol, &b.start, &live::home(&d.set), Some(0))?); d.live = true;
    }
    let g = d.drive.as_mut().unwrap(); let mut t = live::Trip::new(*s); let begun = Instant::now(); let done = loop { std::thread::sleep(Duration::from_millis(30)); if !g.running() { return Err("The game stopped by itself on the way there. A change in this distribution may be the cause.".into()); } let (on, end) = t.step(g); g.pad(on, [0.; 2]); if let Some(e) = end { break e; } if begun.elapsed().as_secs() > 50 { break false; } }; g.pad([0; 2], [0.; 2]); std::thread::sleep(Duration::from_millis(900));
    let i = g.frame().and_then(|b| image::RgbaImage::from_raw(608, 456, b)).ok_or("The game shows no picture yet.")?; let i = image::imageops::resize(&i, 854, 480, image::imageops::FilterType::Triangle); let mut parts: Vec<String> = g.shown().into_iter().map(|s| s.layout).collect(); parts.dedup();
    pic(json!({"screen": s.name, "arrived": done, "menu_file": live::file_of(g.section().unwrap_or(0)), "layouts_on_it": parts}), rgb(i))
}
