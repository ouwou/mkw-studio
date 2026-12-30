//! Tracks as a whole: finding, making, opening, looking, checking, saving.
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use ab_glyph::{Font as _, FontRef, ScaleFont};
use egui::Color32;
use glam::{Mat4, Vec3, vec3};
use mkw_formats::{kcl, kmp::{self, get_f32, get_u16, get_vec}, lap, objects};
use mkw_models::render::{Flat, Item};
use serde_json::{Value, json};

use super::{A, Desk, Out, Res, Tool, fits, part, pic, place, rgb, round, vec3 as v3};
use crate::{course::{Course, Pick, obj_name, turn}, library, maker::{self, Order, Plan}, play::{self, SLOTS}, view::{Over, fade, solid_ground, surface_color, tag_color}};

pub const TOOLS: &[Tool] = &[
    Tool { name: "status", about: "What is set up, which track, distribution and game are open, and what else there is to work with. Call this first.", args: &[], reads: true, run: status },
    Tool { name: "setup", about: "Sets the folders the studio works with, and keeps them. Give only what should change.", args: &[("disc", "string", "A disc image of the American version (RMCE01; .wbfs, .iso, .rvz and the like). It's unpacked with Dolphin's own tool, which takes 2.6 GB"), ("unpack_to", "string", "For disc: a new folder for the game, if not the usual one"), ("game", "string", "Or the folder of a game that's already unpacked: the one that holds \"files\" and \"sys\""), ("dolphin", "string", "Full path of Dolphin.exe. Without it the studio looks for it"), ("library", "string", "Folder for tracks, music and distributions"), ("output", "string", "Folder where finished distributions go"), ("sources", "texts", "More folders with tracks and packs to look in"), ("window", "object", "The studio's window, seen when it's opened next: {light: true, ui_scale: 1, volume: 0 to 1, look_speed: 1, invert_look: false}")], reads: false, run: setup },
    Tool { name: "guide", about: "The studio's knowledge base in plain words: how races, laps, objects, surfaces, items, vehicles, menus and distributions work, and why things break. Search it before guessing.", args: &[("find", "string", "Words to search for"), ("page", "string", "Title of the page to read")], reads: true, run: guide },
    Tool { name: "library_find", about: "Finds tracks in the library, in every pack folder and among the game's own courses.", args: &[("find", "string", "Words in the name, author or folder"), ("tag", "string", "Only tracks with this tag"), ("from", "integer", "Where to go on in a long list"), ("count", "integer", "How many, 40 if left out")], reads: true, run: find },
    Tool { name: "library_tag", about: "Puts your own tags on tracks, to find them again by library_find. Without tracks: every tag and how often it is used.", args: &[("tracks", "texts", "Names or paths"), ("add", "texts", "Tags to add"), ("remove", "texts", "Tags to take off")], reads: false, run: tag },
    Tool { name: "library_import", about: "Copies finished tracks (.szs, .wu8 and the like) into the library, after checking that they can be read.", args: &[("files", "texts!", "Full paths")], reads: false, run: import },
    Tool { name: "model_about", about: "Looks at a 3D model file (.glb, .gltf, .obj, or the game's .brres/.szs): its size, materials, the surface the studio would guess for each, and named points. Use it before track_new, shape_add or object_model.", args: &[("model", "string!", "Full path"), ("scale", "number", "Game units for each unit of the model. 100 for a model in metres")], reads: true, run: model_about },
    Tool { name: "track_new", about: "Makes a complete, drivable track from nothing, saves it in the library and opens it. Either from a plan, a closed ring of points the road goes through (the studio builds road, land, scenery, sky, checkpoints, CPU paths, item boxes and cameras), or from a 3D model of the whole track. Points should be 3,000 to 15,000 apart, and height changes gentle (below 1 in 5).",
        args: &[("name", "string!", "Name of the track"), ("plan", "object", "stops: list of {at: [x, y, z], width (0 is usual), bank (degrees), road (asphalt, concrete, dirt, sand, ice, snow, wood, metal, rainbow, tiles; holds until the next stop), gap (a jump: boost ramp, then 2,500 units without road, so the next stop must be further away), boost, items, rails}. The first stop is where the race starts. Also: width (2400), theme (meadow, desert, beach, snow, volcano, city, forest, space), hills (0 to 1), scenery (0 to 1), rails (everywhere), seed, laps (1 to 9)"),
            ("model", "string", "Full path of a .glb, .gltf or .obj instead of a plan"), ("order", "object", "For a model: scale (100 for metres), surfaces {material name: surface number, -1 for none, -2 to guess}, start [x, y, z] and heading (degrees) in the model's own units, reverse, lap (points of the way round, in the model's units; found by itself if left out), item_boxes, light (work out shade), sky {\"colours\": {top: [r,g,b], bottom: [r,g,b], stars: false}} or {\"course\": number} or \"none\", detail (largest picture side), laps"),
            ("replace", "boolean", "Overwrite the track of the same name instead of adding a number")], reads: false, run: new },
    Tool { name: "track_open", about: "Opens a track to look at or change: a full path, a name from the library, or one of the game's own courses. Unsaved changes to the track before it are lost unless saved.", args: &[("track", "string!", "Path or name")], reads: false, run: open },
    Tool { name: "track_save", about: "Saves the open track. The game's own courses are never overwritten: those need a new name.", args: &[("name", "string", "New name in the library"), ("path", "string", "Or a full path for the .szs file")], reads: false, run: save },
    Tool { name: "track_about", about: "Facts about the open track: size, lap length, number of everything in it, files, surfaces, what was changed, and the plan it was made from. Change that plan and give it to track_new with replace to build it again.", args: &[], reads: true, run: about },
    Tool { name: "track_check", about: "Looks for what would break the open track: missing files, broken paths and checkpoints, objects in the wrong place, holes under paths, too much memory.", args: &[], reads: true, run: check },
    Tool { name: "track_history", about: "Every saved version of the open track: list them, keep the track as it is now under a name, see what differs between two versions (moved, new, gone and changed things, ground and files), or bring a version or a part of it back.", args: &[("do", "list|keep|compare|restore|forget", "list if left out"), ("version", "integer", "For compare, restore and forget: its number"), ("with", "integer", "For compare: another version; the track as it is now if left out"), ("name", "string", "For keep"), ("only", "string", "For restore: just one file of the track (course.kcl is the ground), or a section like GOBJ or CKPT")], reads: false, run: history },
    Tool { name: "track_opening", about: "The flight over the track before the race, as moments on a timeline: the camera flies from one to the next in a smooth curve, or jumps where a moment says so. Give moments to write a new flight; without anything it tells the one there is. Look at it with view at.", args: &[("moments", "objects", "List of {seconds, camera: [x, y, z], looks_at: [x, y, z], zoom: degrees up and down (50 if left out), jump: true to cut there}. The first is at 0"), ("rest", "number", "Seconds the last picture stays"), ("straight", "boolean", "Straight lines instead of curves"), ("make", "boolean", "Make a flight of three shots along the lap"), ("view", "number", "Take a picture of what the game shows at this second")], reads: false, run: opening },
    Tool { name: "track_undo", about: "Takes back the last changes of the open track, or brings them again.", args: &[("steps", "integer", "How many, 1 if left out"), ("redo", "boolean", "Forward instead of back")], reads: false, run: undo },
    Tool { name: "track_look", about: "Takes a picture of the open track, drawn like the game draws it. Markers can be shown with their row numbers, the same that data_list and data_edit use.",
        args: &[("view", "tour|start|top|lap|at|row", "tour: six pictures in one. start: the grid. top: from above, +X to the right and -Z up. lap: as a driver sees it at lap_at. at: from eye to target. row: one row of the race data"), ("lap_at", "number", "Where on the lap, 0 to 1"), ("eye", "vec", "Where the camera stands"), ("target", "vec", "Where it looks. For top: the middle of the picture"), ("size", "number", "For top: how many units wide the picture is"), ("section", "string", "For row: which section, like Objects"), ("row", "integer", "For row: its number"),
            ("show", "texts", "Markers: race (start, checkpoints, respawns, CPU path), items (item path), objects, routes, areas, cameras, lap, ground (what karts really touch, in the surfaces' colours)"), ("width", "integer", "Width of the picture, 960 if left out"), ("save_to", "string", "Also save it as this .png or .jpg")], reads: true, run: look },
    Tool { name: "lap_make", about: "Makes all race data new from the ground or from a line: start, CPU and item paths, checkpoints, key checkpoints, respawns, cameras. Use it after changing the shape of the road. Objects stay.", args: &[("line", "vecs", "Points all the way round in driving direction, starting at the start line. Without it the studio finds the way from the present start"), ("reverse", "boolean", "Drive the other way round"), ("laps", "integer", "1 to 9, 3 if left out"), ("item_boxes", "boolean", "Also place rows of item boxes anew")], reads: false, run: lap_make },
    Tool { name: "track_files", about: "The files packed inside the open track: list, save one to disk, put one in (also replaces), remove one.", args: &[("do", "list|save|put|remove", "list if left out"), ("file", "string", "Path inside the track, like course_model.brres"), ("path", "string", "Full path on disk to save to or read from")], reads: false, run: files },
    Tool { name: "app_open", about: "Opens the studio's window for the person at the computer, with the open track in it (saved first if it was changed).", args: &[], reads: false, run: app },
];
fn status(d: &mut Desk, _: A) -> Res<Out> {
    let s = &d.set; let dolphin = if s.dolphin.is_file() { Some(s.dolphin.clone()) } else { play::find_dolphin() }; let dists: Vec<String> = game_dists(d);
    let track = d.c.as_ref().map(|c| json!({"name": c.name, "path": c.path, "saved": c.saved})); let s = &d.set;
    Ok(json!({"game": if s.game_ok() { json!(s.game) } else { json!("not set: use setup") }, "dolphin": dolphin.map_or(json!("not found: use setup"), |p| json!(p)), "library": s.library, "output": s.output, "sources": s.sources, "open_track": track,
        "open_distribution": d.dist.as_ref().map(|(p, x)| json!({"name": x.name, "tracks": x.count(), "file": p})), "distributions": dists, "test_game": if d.drive.as_ref().is_some_and(|d| d.running()) { "running" } else { "off" }, "version": env!("CARGO_PKG_VERSION")}).into())
}
pub fn game_dists(d: &Desk) -> Vec<String> { let mut l: Vec<String> = std::fs::read_dir(d.set.library.join("distributions")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).map(|p| library::label(&p)).collect(); l.sort(); l }
fn setup(d: &mut Desk, a: A) -> Res<Out> {
    if a.has("dolphin") { let p = a.path("dolphin")?; if !p.is_file() { return Err(format!("There's no {}.", p.display())); } d.set.dolphin = p; } else if !d.set.dolphin.is_file() && let Some(p) = play::find_dolphin() { d.set.dolphin = p; }
    let mut warn = None; if a.has("disc") {
        let (disc, to) = (a.path("disc")?, if a.has("unpack_to") { a.path("unpack_to")? } else { crate::setup::home().join("Game") }); let at = crate::setup::Progress::default(); let dol = d.set.dolphin.clone(); if !dol.is_file() { return Err("Dolphin wasn't found, and it's what unpacks the disc. Give its place with \"dolphin\".".into()); }
        d.set.game = std::thread::scope(|s| { let h = s.spawn(|| crate::setup::unpack(&dol, &disc, &to, &at)); while !h.is_finished() { std::thread::sleep(std::time::Duration::from_millis(300)); d.tell(at.done.load(std::sync::atomic::Ordering::Relaxed) as f32 / 100., "Unpacking the game"); } h.join().unwrap_or_else(|_| Err("Unpacking went wrong inside the studio.".into())) })?; warn = crate::setup::check(&d.set.game)?.1;
    } else if a.has("game") { let (p, w) = crate::setup::check(&a.path("game")?)?; d.set.game = p; warn = w; }
    if a.has("library") { d.set.library = a.path("library")?; } if a.has("output") { d.set.output = a.path("output")?; }
    if a.has("sources") { for p in a.words("sources") { if !Path::new(p).is_dir() { return Err(format!("There's no folder {p}.")); } } d.set.sources = a.words("sources").iter().map(PathBuf::from).collect(); }
    if let Some(w) = a.get("window").and_then(Value::as_object) { let mut v = serde_json::to_value(&d.set).map_err(|e| e.to_string())?; for (k, x) in w { if !["light", "ui_scale", "volume", "look_speed", "invert_look"].contains(&k.as_str()) { return Err(format!("The window has no \"{k}\".")); } v[k] = x.clone(); } d.set = serde_json::from_value(v).map_err(|e| format!("\"window\": {e}"))?; d.set.ui_scale = d.set.ui_scale.clamp(0.5, 2.5); d.set.volume = d.set.volume.clamp(0., 1.); }
    d.set.save()?; mkw_formats::archive::set_originals(d.set.original_folders()); crate::course::set_common(&d.set.files()); d.parts = None; let mut o = status(d, a)?; if let Some(w) = warn { o.say["warning"] = w.into(); } Ok(o)
}
fn guide(_: &mut Desk, a: A) -> Res<Out> {
    let l = crate::guide::articles();
    if let Some(p) = a.text("page") { let x = l.iter().find(|x| x.title.eq_ignore_ascii_case(p)).or_else(|| l.iter().find(|x| x.title.to_lowercase().contains(&p.to_lowercase()))).ok_or_else(|| format!("There's no page called {p}. Search with \"find\"."))?; return Ok(format!("# {}\n({})\n{}", x.title, x.kind(), x.body).into()); }
    let Some(f) = a.text("find") else { let mut by: Vec<(&str, Vec<&str>)> = vec![]; for x in &l { match by.iter_mut().find(|b| b.0 == x.kind()) { Some(b) => b.1.push(&x.title), None => by.push((x.kind(), vec![&x.title])) } } return Ok(json!(by.iter().map(|(k, t)| json!({"about": k, "pages": if t.len() > 45 { json!(format!("{} pages: use find", t.len())) } else { json!(t) }})).collect::<Vec<_>>()).into()); };
    let f = f.to_lowercase(); let w: Vec<&str> = f.split_whitespace().collect();
    let mut hit: Vec<_> = l.iter().filter(|x| w.iter().all(|w| x.has(w))).collect(); if hit.is_empty() { hit = l.iter().filter(|x| w.iter().any(|w| x.has(w))).collect(); }
    hit.sort_by_key(|x| (!x.title.to_lowercase().contains(&f), !w.iter().any(|w| x.title.to_lowercase().contains(w)))); let n = hit.len();
    Ok(json!({"found": n, "pages": hit.iter().take(12).map(|x| json!({"title": x.title, "about": x.kind(), "text": x.body.chars().take(260).collect::<String>()})).collect::<Vec<_>>()}).into())
}
pub fn all_tracks(d: &Desk) -> Vec<(String, String, String, PathBuf)> {
    let mut l: Vec<_> = SLOTS.iter().map(|s| (s.0.to_owned(), "Nintendo".to_owned(), "the game".to_owned(), d.set.files().join(format!("Race/Course/{}.szs", s.1)))).collect();
    for (i, p) in std::iter::once(d.set.library.join("tracks")).chain(d.set.sources.iter().cloned()).enumerate() { let from = if i == 0 { "library".to_owned() } else { library::pack_name(&p) }; l.extend(crate::packs::read(&p, i).into_iter().map(|t| (t.name, t.by, from.clone(), t.path))); } l
}
fn find(d: &mut Desk, a: A) -> Res<Out> {
    let n = library::Notes::load(&d.set.library); let none = std::collections::BTreeSet::new(); let tags = |t: &str| n.tags.get(t).unwrap_or(&none);
    let l: Vec<Value> = all_tracks(d).into_iter().filter(|t| fits(a.text("find"), &format!("{} {} {}", t.0, t.1, t.2)) && a.text("tag").is_none_or(|k| tags(&t.0).iter().any(|x| x.eq_ignore_ascii_case(k)))).map(|t| { let mut v = json!({"name": t.0, "by": t.1, "from": t.2, "path": t.3}); if !tags(&t.0).is_empty() { v["tags"] = json!(tags(&t.0)); } v }).collect();
    let (l, more) = part(l, a, 40); Ok(json!({"tracks": l, "list": more}).into())
}
fn tag(d: &mut Desk, a: A) -> Res<Out> {
    let mut n = library::Notes::load(&d.set.library); let all: std::collections::HashSet<String> = all_tracks(d).into_iter().map(|t| t.0).collect();
    for t in a.words("tracks") { let ((name, _), _) = if all.contains(t) { ((t.to_owned(), String::new()), PathBuf::new()) } else { named(d, t)? }; let e = n.tags.entry(name).or_default(); for x in a.words("add") { if !x.trim().is_empty() { e.insert(x.trim().into()); } } for x in a.words("remove") { e.remove(x); } }
    n.tags.retain(|_, t| !t.is_empty()); if !a.words("tracks").is_empty() { n.save(&d.set.library)?; } let mut by = std::collections::BTreeMap::<&str, usize>::new(); for t in n.tags.values().flatten() { *by.entry(t).or_default() += 1; } Ok(json!({"tags": by}).into())
}
fn import(d: &mut Desk, a: A) -> Res<Out> {
    let dir = d.set.library.join("tracks"); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?; let mut l = vec![];
    for f in a.words("files") { let f = Path::new(f); l.push(match Course::open(f).and_then(|_| { let to = dir.join(f.file_name().unwrap_or_default()); if to.exists() { return Err("already in the library".into()); } std::fs::copy(f, &to).map_err(|e| e.to_string())?; Ok(to) }) { Ok(p) => json!({"added": p}), Err(e) => json!({"left_out": f, "why": e}) }); }
    Ok(json!(l).into())
}
fn model_about(_: &mut Desk, a: A) -> Res<Out> {
    let s = maker::open_model(&a.path("model")?)?; let (lo, hi) = s.bounds(); let k = a.num("scale", 100.);
    let mats: Vec<Value> = s.mats.iter().enumerate().map(|(i, m)| json!({"name": m.name, "faces": s.parts.iter().filter(|p| p.mat == i).map(|p| p.tris.len()).sum::<usize>(), "picture": m.pic.and_then(|p| s.pics.get(p)).map(|p| format!("{} ({} x {})", p.0, p.1.w, p.1.h)), "guessed_surface": maker::surface_name(maker::guess(&m.name))})).collect();
    let size = hi - lo; let mut parts: Vec<&str> = s.parts.iter().map(|p| p.name.as_str()).collect(); parts.dedup(); parts.truncate(60);
    Ok(json!({"faces": s.tris(), "low": place(lo), "high": place(hi), "size_in_game_at_scale": {"scale": k, "size": place(size * k)}, "materials": mats, "parts": parts, "named_points": s.spots.iter().map(|x| json!({"name": x.0, "at": place(x.1.w_axis.truncate()), "becomes": maker::object_named(&x.0).map(obj_name)})).collect::<Vec<_>>(), "lines": s.lines.iter().map(|l| json!({"name": l.0, "points": l.1.len()})).collect::<Vec<_>>()}).into())
}
fn new(d: &mut Desk, a: A) -> Res<Out> {
    d.game_ready()?; let name = a.str("name")?; let game = d.set.files(); d.tell(0.1, "Building the track");
    let plan: Option<Plan> = a.of("plan")?;
    let (z, rep) = match (&plan, a.has("model")) {
        (Some(p), _) => { if p.stops.len() < 3 { return Err("The plan needs at least three stops, each like {\"at\": [0, 0, 14000]}.".into()); } if !maker::THEMES.iter().any(|t| t.name == p.theme) { return Err(format!("There's no theme \"{}\". Use one of: {}.", p.theme, maker::THEMES.iter().map(|t| t.name).collect::<Vec<_>>().join(", "))); } maker::make_drawn(p, &game)? }
        (None, true) => maker::make(maker::open_model(&a.path("model")?)?, &a.of::<Order>("order")?.unwrap_or_default(), &game)?, _ => return Err("Give a plan or a model.".into()),
    };
    let dir = d.set.library.join("tracks"); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?; let mut to = maker::free_name(&dir, name);
    if a.on("replace", false) { let own = dir.join(format!("{}.szs", library::label(&to).trim_end_matches(|c: char| c.is_ascii_digit()).trim_end())); if own.is_file() && library::label(&own) == name { to = own; } }
    let c = Course::from_file(&library::label(&to), &to, z)?; crate::vfs::write_safely(&to, &c.bytes())?;
    if let Some(p) = &plan { let f = crate::create::drawing_of(&d.set.library, &to); std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?; crate::vfs::write_safely(&f, &serde_json::to_vec_pretty(p).map_err(|e| e.to_string())?)?; }
    d.c = Some(c); let mut o = tour(d, &[], 960)?; o.say = json!({"track": to, "lap_length": round(rep.lap), "seconds_a_lap_at_150cc": round(rep.seconds), "faces": rep.triangles, "ground_faces": rep.ground, "megabytes": round(rep.bytes as f32 / 1048576.), "moved": place(rep.moved), "notes": rep.notes, "problems": problems(d.c.as_ref().unwrap()), "picture": SHEET}); Ok(o)
}
/// A track by its path or its name: that and its maker, and where it is.
pub fn named(d: &mut Desk, n: &str) -> Res<((String, String), PathBuf)> {
    let p = PathBuf::from(n); if p.is_file() { return Ok(((library::label(&p), String::new()), p)); } let l = all_tracks(d); let low = n.to_lowercase();
    l.iter().find(|t| t.0.to_lowercase() == low || library::label(&t.3).to_lowercase() == low).or_else(|| l.iter().find(|t| fits(Some(n), &format!("{} {}", t.0, library::label(&t.3))))).map(|t| ((t.0.clone(), t.1.clone()), t.3.clone())).ok_or_else(|| format!("There's no track called {n}. Search with library_find."))
}
fn open(d: &mut Desk, a: A) -> Res<Out> {
    let p = named(d, a.str("track")?)?.1;
    let mut c = Course::open(&p)?; if let Some(s) = SLOTS.iter().find(|s| s.1 == c.name) { c.name = s.0.into(); } d.c = Some(c); about(d, a)
}
pub fn inside(p: &Path, d: &Path) -> bool { let n = |p: &Path| std::path::absolute(p).unwrap_or(p.into()).to_string_lossy().to_lowercase().replace('/', "\\"); !d.as_os_str().is_empty() && n(p).starts_with(&format!("{}\\", n(d).trim_end_matches('\\'))) }
fn opening(d: &mut Desk, a: A) -> Res<Out> {
    use crate::intro::{self, Eye, Intro, Moment, RATE}; let c = d.course()?; let new = if a.on("make", false) { if c.lap.len() < 20 { return Err("This track has no lap to fly along.".into()); } Some(intro::made(&c.lap)) } else if a.has("moments") {
        let mut l = vec![]; for (n, m) in a.list("moments").iter().enumerate() { let m = A(m); let v = |k: &str| m.vec(k)?.ok_or_else(|| format!("Moment {n} needs \"{k}\".")); l.push(Moment { t: (m.num("seconds", 0.) * RATE).round().max(0.) as u32, eye: Eye { at: v("camera")?, look: v("looks_at")?, fov: m.num("zoom", 50.).clamp(5., 140.) }, cut: n == 0 || m.on("jump", false) }); }
        if l.windows(2).any(|w| w[1].t < w[0].t + 2) { return Err("The moments must be in order, with some time between them.".into()); } if l.first().is_some_and(|m| m.t != 0) { return Err("The first moment must be at 0 seconds.".into()); } Some(Intro { moments: l, rest: (a.num("rest", 0.) * RATE).max(0.) as u32, straight: a.on("straight", false) }) } else { None };
    if let Some(o) = &new { super::data::step(c, "make the opening flight", |c| intro::write(c, o))?; }
    let k = &c.doc.kmp; let o = intro::read(k); let say = json!({"seconds": round(intro::length(k) / RATE), "cameras_in_the_game": intro::chain(k).len(), "smooth": !o.straight, "moments": o.moments.iter().map(|m| json!({"seconds": round(m.t as f32 / RATE), "camera": place(m.eye.at), "looks_at": place(m.eye.look), "zoom": round(m.eye.fov), "jump": m.cut})).collect::<Vec<_>>(), "rest": round(o.rest as f32 / RATE), "notes": intro::faults(k)});
    if a.has("view") { let (e, _) = intro::seen(k, a.num("view", 0.) * RATE).ok_or("This track has no opening flight.")?; let w = a.count("width", 960).clamp(240, 1920) as u32 / 2 * 2; let i = shoot(d, &[Shot { eye: e.at, dir: e.look - e.at, wide: e.fov.to_radians(), w, h: w * 9 / 16, sky: true }], &[])?.remove(0); return pic(say, i); } Ok(say.into())
}
fn history(d: &mut Desk, a: A) -> Res<Out> {
    use crate::history::{self as h, How, What}; let lib = d.set.library.clone(); let c = d.course()?; let at = c.path.clone(); let n = a.int("version").map(|n| n as u32).ok_or("\"version\" is needed: a number from the list.".to_string());
    match a.text("do").unwrap_or("list") {
        "list" => Ok(json!({"versions": h::list(&lib, &at).iter().rev().map(|v| json!({"version": v.n, "when": h::ago(v.when), "name": v.note, "kept_for_good": v.keep, "bytes": v.size})).collect::<Vec<_>>()}).into()),
        "keep" => { h::keep(&lib, &at, &c.whole(), a.text("name").unwrap_or("Kept"), true)?; Ok(json!({"kept": h::list(&lib, &at).last().map(|v| v.n)}).into()) }
        "forget" => { h::forget(&lib, &at, n?)?; Ok("Forgotten.".into()) }
        "restore" => { let old = h::fetch(&lib, &at, n?)?; let w = match a.text("only") { None => What::All, Some(s) => match super::data::section(s) { Ok(t) => What::Section(t), Err(_) => What::File(s.into()) } }; h::restore(c, &old, w)?; Ok("Brought back; not saved yet. track_undo takes it back.".into()) }
        "compare" => {
            let old = h::fetch(&lib, &at, n?)?; let new = match a.int("with") { Some(m) => h::fetch(&lib, &at, m as u32)?, None => c.whole() }; let x = h::compare(&old, &new)?; let w = |h: How| match h { How::Added => "new", How::Removed => "gone", How::Moved => "moved", How::Changed => "changed" };
            let mid = |l: &[[Vec3; 3]]| l.first().map(|t| place((t[0] + t[1] + t[2]) / 3.)); let (rows, more) = super::part(x.rows, a, 150);
            Ok(json!({"differences": rows.iter().map(|r| json!({"what": w(r.how), "section": String::from_utf8_lossy(&r.tag), "row_before": r.old, "row_now": r.new, "from": r.from.map(place), "to": r.to.map(place), "values": r.what})).collect::<Vec<_>>(), "part": more, "faces_built": x.built.len(), "faces_gone": x.gone.len(), "faces_that_feel_different": x.felt.len(), "near": mid(&x.built).or(mid(&x.gone)).or(mid(&x.felt)), "files": x.files.iter().map(|(f, h)| json!({"file": f, "is": w(*h)})).collect::<Vec<_>>()}).into())
        }
        x => Err(format!("\"do\" can't be {x}.")),
    }
}
fn save(d: &mut Desk, a: A) -> Res<Out> {
    let lib = d.set.library.clone(); let dir = d.set.library.join("tracks"); let game = d.set.game.clone(); let c = d.course()?;
    let to = if a.has("path") { a.path("path")?.with_extension("szs") } else if let Some(n) = a.text("name") { maker::free_name(&dir, n) } else { c.path.clone() };
    if inside(&to, &game) { return Err("The game's own files are never changed. Give the track a new name.".into()); }
    let (before, what) = (std::fs::read(&to).ok(), c.doings()); std::fs::create_dir_all(to.parent().ok_or("That isn't a file.")?).map_err(|e| e.to_string())?; crate::vfs::write_safely(&to, &c.bytes())?; crate::history::saved(&lib, &to, before.as_deref(), &c.whole(), &what); c.now_saved(); c.name = library::label(&to); c.path = to.clone(); Ok(json!({"saved": to}).into())
}
fn problems(c: &Course) -> Vec<Value> { c.problems().into_iter().map(|p| json!({"breaks_the_race": p.bad, "what": p.title, "why": p.why, "where": p.at.map(|(t, i)| format!("{}, row {i}", kmp::about(&t).0))})).collect() }
fn about(d: &mut Desk, _: A) -> Res<Out> {
    d.course()?; let c = d.c.as_ref().unwrap(); let k = &c.doc.kmp; let (lo, hi) = c.tris.iter().flatten().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    let mut n = [0; 32]; c.flags.iter().for_each(|f| n[(f & 31) as usize] += 1); let mut by = std::collections::BTreeMap::<&str, u32>::new(); for r in k.rows(b"GOBJ") { *by.entry(obj_name(get_u16(r, 0))).or_default() += 1; }
    let long: f32 = c.lap.windows(2).map(|w| w[0].distance(w[1])).sum();
    Ok(json!({"name": c.name, "path": c.path, "saved": c.saved, "changes": c.undo.iter().rev().take(8).map(|u| &u.0).collect::<Vec<_>>(), "low": place(lo), "high": place(hi), "lap_length": round(long), "laps": k.rows(b"STGI").first().map(|r| r[0]), "start": k.rows(b"KTPT").first().map(|r| place(get_vec(r, 0))),
        "race_data": k.sections.iter().map(|s| (kmp::about(&s.tag).0.to_owned(), json!(s.rows.len()))).collect::<serde_json::Map<_, _>>(), "objects": by, "ground_faces": c.tris.len(), "surfaces": n.iter().enumerate().filter(|x| *x.1 > 0).map(|(i, n)| (kcl::SURFACES[i].0.to_owned(), json!(n))).collect::<serde_json::Map<_, _>>(),
        "models": c.models.iter().filter(|m| c.doc.files.get(m.0).is_some()).map(|(n, m)| json!({"file": n, "materials": m.materials.len(), "faces": m.index.len() / 3})).collect::<Vec<_>>(), "plan": std::fs::read(crate::create::drawing_of(&d.set.library, &c.path)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()), "special_objects_need_slot": SLOTS[crate::dist::slot_for(k) as usize].0}).into())
}
/// Height of the ground below a point.
pub fn below(c: &Course, p: Vec3) -> Option<(f32, usize)> { use rayon::prelude::*; c.tris.par_iter().enumerate().filter(|(i, _)| solid_ground(c.flags[*i])).filter_map(|(i, t)| Some((crate::view::hit(p, Vec3::NEG_Y, *t)?, i))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(t, i)| (p.y - t, i)) }
fn check(d: &mut Desk, _: A) -> Res<Out> {
    let c = d.course()?; let mut l = problems(c); let mut warn = |what: String, why: &str, at: String| l.push(json!({"breaks_the_race": false, "what": what, "why": why, "where": at}));
    let k = &c.doc.kmp; let slot = crate::dist::slot_for(k);
    for (t, n) in [(b"KTPT", "The start"), (b"JGPT", "A respawn point")] { for (i, r) in k.rows(t).iter().enumerate() { let p = Vec3::from(get_vec(r, 0)); match below(c, p + Vec3::Y * 150.) { None => warn(format!("{n} has no ground below it"), "Karts placed there fall.", format!("{}, row {i}", kmp::about(t).0)), Some((y, _)) if p.y - y > 1500. => warn(format!("{n} is {:.0} units above the ground", p.y - y), "Karts drop for a long time.", format!("{}, row {i}", kmp::about(t).0)), _ => {} } } }
    let long = c.lap.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>(); if long > 1. && long < 60_000. { warn(format!("The lap is short: about {:.0} seconds", long / 4800.), "The game's own laps take 25 to 60 seconds.", "CPU path points".into()); }
    let gaps: Vec<_> = c.lap.iter().map(|p| below(c, *p + Vec3::Y * 400.).is_none_or(|h| p.y - h.0 > 1500.)).collect(); let mut i = 0;
    while i < gaps.len() { let n = gaps[i..].iter().take_while(|g| **g).count(); if n >= 9 { warn(format!("About {} units of the CPU path have no road below", n * 300), "Karts can only cross about 2,500 units in the air, unless a cannon carries them.", format!("near {}", place(c.lap[i]))); } i += n.max(1); }
    let mut size = c.doc.files.write().len() as f32 / 1048576.; size = (size * 10.).round() / 10.; if size > 9. { warn(format!("The track takes {size} MB of memory"), "Above about 9 MB the game may not start it.", "track_files".into()); }
    let faces: usize = c.models.get("course_model.brres").map_or(0, |m| m.index.len() / 3); if faces > 60_000 { warn(format!("The course model has {faces} faces"), "The game's own have 10,000 to 40,000. It may run slowly.", "course_model.brres".into()); }
    for b in &c.broken { warn("A model can't be read".into(), b, "track_files".into()); }
    for f in ["map_model.brres", "vrcorn_model.brres"] { if c.doc.files.get(f).is_none() { warn(format!("{f} is missing"), if f.starts_with("map") { "The small map stays empty. shape_change can draw it: do = map." } else { "There's no sky." }, "track_files".into()); } }
    for (i, r) in k.rows(b"GOBJ").iter().enumerate() { let id = get_u16(r, 0); if let Some(w) = crate::guide::bound(id) && !w.contains(SLOTS[slot as usize].0) { warn(format!("{}: {w}", obj_name(id)), "Objects like this only work if the track stands in for the right course.", format!("Objects, row {i}")); } }
    let bad = l.iter().filter(|x| x["breaks_the_race"] == true).count(); l.truncate(80);
    Ok(json!({"verdict": if bad > 0 { "This would break the race" } else if l.is_empty() { "Nothing wrong found" } else { "Playable, with things worth a look" }, "found": l, "megabytes": round(size), "stands_in_for": SLOTS[slot as usize].0, "next": "play_start and play_test show how it really drives"}).into())
}
fn undo(d: &mut Desk, a: A) -> Res<Out> { let c = d.course()?; let mut l = vec![]; for _ in 0..a.count("steps", 1).max(1) { match c.step(!a.on("redo", false)) { Some(n) => l.push(n), None => break } } c.lap = c.walk_lap(); Ok(if l.is_empty() { "There's nothing to take back.".into() } else { json!({if a.on("redo", false) { "done_again" } else { "taken_back" }: l, "can_go_back": c.undo.len(), "can_go_forward": c.redo.len()}).into() }) }

// ---- pictures
fn font() -> &'static FontRef<'static> { static F: OnceLock<FontRef<'static>> = OnceLock::new(); F.get_or_init(|| FontRef::try_from_slice(include_bytes!("../../assets/Bold.ttf")).unwrap()) }
/// Writes on a picture, with a dark edge so it can be read anywhere.
pub fn write_on(i: &mut image::RgbImage, x: f32, y: f32, size: f32, t: &str, c: [u8; 3]) {
    let f = font().as_scaled(size); let mut put = |dx: f32, dy: f32, c: [u8; 3], k: f32| { let mut at = x + dx; for ch in t.chars() { let id = f.glyph_id(ch); if let Some(o) = font().outline_glyph(id.with_scale_and_position(size, ab_glyph::point(at, y + dy))) { let b = o.px_bounds(); o.draw(|gx, gy, v| { let (px, py) = (gx as f32 + b.min.x, gy as f32 + b.min.y); if px >= 0. && py >= 0. && (px as u32) < i.width() && (py as u32) < i.height() { let p = i.get_pixel_mut(px as u32, py as u32); for n in 0..3 { p.0[n] = (p.0[n] as f32 * (1. - v * k) + c[n] as f32 * v * k) as u8; } } }); } at += f.h_advance(id); } };
    for (dx, dy) in [(-1.5, 0.), (1.5, 0.), (0., -1.5), (0., 1.5)] { put(dx, dy, [0; 3], 0.8); } put(0., 0., c, 1.);
}
type Label = (Vec3, String, Color32);
fn marks(c: &Course, show: &[&str]) -> Res<(Over, Vec<Label>)> {
    let mut o = Over::default(); let mut l: Vec<Label> = vec![]; let k = &c.doc.kmp; let up = Vec3::Y; const KNOWN: [&str; 8] = ["race", "items", "objects", "routes", "areas", "cameras", "lap", "ground"];
    if let Some(s) = show.iter().find(|s| !KNOWN.contains(s)) { return Err(format!("There's no marker \"{s}\". Use: {}.", KNOWN.join(", "))); } let on = |n: &str| show.contains(&n);
    if on("race") {
        let col = tag_color(b"CKPT"); for (i, r) in k.rows(b"CKPT").iter().enumerate() { let e = |j| c.pos(Pick { tag: *b"CKPT", row: i, pt: j }).unwrap_or_default(); let (a, b, key) = (e(0), e(1), r[17] != 255); let col = if key { Color32::from_rgb(255, 200, 60) } else { col }; let h = up * if key { 900. } else { 550. }; o.quad(a, b, b + h, a + h, fade(col, 0.16)); for (x, y) in [(a, b), (a, a + h), (b, b + h)] { o.line(x, y, if key { 3. } else { 1.5 }, col); } if key || i % 4 == 0 { l.push(((a + b) / 2. + h, if key { format!("{i} key {}", r[17]) } else { i.to_string() }, col)); } }
        for t in [b"KTPT", b"JGPT", b"CNPT"] { let col = tag_color(t); for (i, r) in k.rows(t).iter().enumerate() { let p = Vec3::from(get_vec(r, 0)); let (z, x) = get_f32(r, 16).to_radians().sin_cos(); let (f, s) = (vec3(z, 0., x), vec3(x, 0., -z)); o.tri([p + f * 370., p - f * 180. + s * 230., p - f * 180. - s * 230.], fade(col, 0.85)); o.line(p, p + up * 700., 2., col); l.push((p + up * 700., format!("{} {i}", match t { b"KTPT" => "start", b"JGPT" => "respawn", _ => "cannon" }), col)); } }
    }
    for (n, t, g) in [("race", b"ENPT", b"ENPH"), ("items", b"ITPT", b"ITPH")] { if !on(n) { continue; } let paths = c.paths(*t, *g); let mut i = 0; for (pts, next) in &paths { let q: Vec<Vec3> = pts.iter().map(|p| *p + up * 60.).collect(); o.path(&q, 3., tag_color(t)); for p in &q { if i % 5 == 0 { l.push((*p, i.to_string(), tag_color(t))); } i += 1; } for n in next { if let (Some(a), Some(b)) = (q.last(), paths.get(*n).and_then(|x| x.0.first())) { o.line(*a, *b + up * 60., 2., fade(tag_color(t), 0.7)); } } } }
    if on("objects") { for (i, r) in k.rows(b"GOBJ").iter().enumerate() { let p = Vec3::from(get_vec(r, 4)); o.line(p, p + up * 500., 2., tag_color(b"GOBJ")); l.push((p + up * 500., format!("{i} {}", obj_name(get_u16(r, 0))), tag_color(b"GOBJ"))); } }
    if on("routes") { for (i, r) in k.rows(b"POTI").iter().enumerate() { let mut p: Vec<Vec3> = (0..r.len() / 16).map(|j| get_vec(r, 4 + j * 16).into()).collect(); if let Some(a) = p.first() { l.push((*a, format!("route {i}"), tag_color(b"POTI"))); } if r[3] == 0 && p.len() > 2 { p.push(p[0]); } o.path(&p, 2., tag_color(b"POTI")); } }
    if on("areas") { for (i, r) in k.rows(b"AREA").iter().enumerate() { let m = turn(get_vec(r, 4).into(), get_vec(r, 16).into(), get_vec(r, 28).into()) * Mat4::from_translation(up * 5000.) * Mat4::from_scale(Vec3::splat(5000.)); o.cube(m, 2., tag_color(b"AREA")); l.push((get_vec(r, 4).into(), format!("area {i}"), tag_color(b"AREA"))); } }
    if on("cameras") { for (i, r) in k.rows(b"CAME").iter().enumerate() { let v = |a| Vec3::from(get_vec(r, a)); let col = tag_color(b"CAME"); if matches!(r[0], 4 | 5) { o.line(v(12), v(44), 1.5, fade(col, 0.6)); o.line(v(44), v(56), 2.5, col); } l.push((v(12), format!("camera {i}"), col)); } }
    if on("lap") { let mut p: Vec<Vec3> = c.lap.iter().map(|p| *p + up * 80.).collect(); if let Some(a) = p.first().copied() { p.push(a); } o.path(&p, 4., Color32::from_rgb(255, 180, 40)); let n = c.lap.len(); for j in 0..10 { if let Some(p) = c.lap.get(n * j / 10) { l.push((*p + up * 200., format!("{:.1}", j as f32 / 10.), Color32::from_rgb(255, 180, 40))); } } }
    if on("ground") { for (t, f) in c.tris.iter().zip(&c.flags) { if solid_ground(*f) || matches!(f & 31, 12 | 13 | 16) { let q = surface_color(*f); let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or(up); let s = 0.65 + 0.35 * n.dot(vec3(0.3, 0.9, 0.2)).abs(); let q = Color32::from_rgb((q.r() as f32 * s) as u8, (q.g() as f32 * s) as u8, (q.b() as f32 * s) as u8); o.tri(t.map(|p| p + n * 12.), fade(q, 0.8)); } } }
    Ok((o, l))
}
struct Shot { eye: Vec3, dir: Vec3, wide: f32, w: u32, h: u32, sky: bool }
fn shoot(d: &mut Desk, shots: &[Shot], show: &[&str]) -> Res<Vec<image::RgbImage>> {
    d.gpu()?; let c = d.c.as_ref().ok_or("No track is open.")?; let gpu = d.gpu.as_mut().unwrap(); let (over, labels) = marks(c, show)?; let mut out = vec![];
    for s in shots {
        let mut items: Vec<Item> = library::stage(gpu, c); if !s.sky { items.retain(|i| !i.sky); } let unit = s.wide / s.h as f32;
        let mut lines: Vec<Flat> = over.tris.clone(); for &(a, b, w, col) in &over.lines { let side = |p: Vec3| (b - a).cross(s.eye - p).normalize_or_zero() * w * 0.6 * (p.distance(s.eye) * unit).max(0.02); let (x, y) = (side(a), side(b)); let col = col.to_srgba_unmultiplied(); lines.extend([a - x, a + x, b + y, a - x, b + y, b - y].map(|p| Flat { p, c: col })); }
        let mut i = rgb(library::look(gpu, &items, &[], &lines, s.eye, s.dir, s.wide, s.w, s.h)?);
        let dir = s.dir.normalize_or(Vec3::NEG_Z); let m = Mat4::perspective_infinite_reverse_rh(s.wide, s.w as f32 / s.h as f32, 20.) * Mat4::look_to_rh(s.eye, dir, if dir.y.abs() > 0.99 { Vec3::NEG_Z } else { Vec3::Y });
        let mut used: Vec<[f32; 4]> = vec![]; let mut near: Vec<&Label> = labels.iter().collect(); near.sort_by(|a, b| a.0.distance(s.eye).total_cmp(&b.0.distance(s.eye)));
        for (p, t, col) in near { let q = m * p.extend(1.); if q.w <= 0. { continue; } let (x, y) = ((q.x / q.w + 1.) / 2. * s.w as f32, (1. - q.y / q.w) / 2. * s.h as f32); let b = [x, y - 14., x + t.len() as f32 * 7.5, y + 2.]; if x < 0. || y < 14. || b[2] > s.w as f32 || y > s.h as f32 || used.len() > 120 || used.iter().any(|u| b[0] < u[2] && u[0] < b[2] && b[1] < u[3] && u[1] < b[3]) { continue; } used.push(b); write_on(&mut i, x, y, 15., t, [col.r(), col.g(), col.b()]); }
        out.push(i);
    }
    Ok(out)
}
fn driver(c: &Course, t: f32, back: f32, up: f32) -> Option<(Vec3, Vec3)> { let n = c.lap.len(); if n < 6 { return None; } let i = ((t.rem_euclid(1.)) * n as f32) as usize % n; let (a, b) = (c.lap[i], c.lap[(i + 5) % n]); let f = (b - a).normalize_or(Vec3::Z); Some((a - f * back + Vec3::Y * up, f - Vec3::Y * 0.12)) }
fn top(c: &Course, mid: Option<Vec3>, size: Option<f32>, shape: f32) -> (Vec3, f32) {
    let b = |l: &mut dyn Iterator<Item = Vec3>| l.fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(p), h.max(p))); let (lo, hi) = if c.lap.len() > 3 { b(&mut c.lap.iter().copied()) } else { b(&mut c.tris.iter().flatten().copied()) };
    let mid = mid.unwrap_or((lo + hi) / 2.).with_y(hi.y); let high = size.map_or(((hi.z - lo.z) + 6000.).max(((hi.x - lo.x) + 6000.) / shape), |s| s / shape); (mid, high)
}
const SHEET: &str = "Left to right: the grid, at 0.17 of the lap, 0.33; then 0.5, 0.75, and from above";
fn tour(d: &mut Desk, show: &[&str], width: u32) -> Res<Out> {
    let (w, h) = (width / 3, width / 3 * 9 / 16); let c = d.course()?; let (mid, high) = top(c, None, None, 16. / 9.); let start = c.doc.kmp.rows(b"KTPT").first().map_or((mid, Vec3::Z), |k| { let y = kmp::heading(get_vec(k, 12)).to_radians(); let f = vec3(y.sin(), 0., y.cos()); (Vec3::from(get_vec(k, 0)) - f * 700. + Vec3::Y * 620., f - Vec3::Y * 0.12) });
    let mut l = vec![Shot { eye: start.0, dir: start.1, wide: 1.05, w, h, sky: true }]; for t in [0.17, 0.33, 0.5, 0.75] { let (eye, dir) = driver(c, t, 500., 420.).unwrap_or(start); l.push(Shot { eye, dir, wide: 1.05, w, h, sky: true }); } l.push(Shot { eye: mid + Vec3::Y * high / (0.15f32.tan() * 2.), dir: Vec3::NEG_Y, wide: 0.3, w, h, sky: false });
    let p = shoot(d, &l, show)?; let mut o = image::RgbImage::new(w * 3, h * 2); for (i, p) in p.iter().enumerate() { image::imageops::replace(&mut o, p, (i as u32 % 3 * w) as i64, (i as u32 / 3 * h) as i64); } pic(SHEET.into(), o)
}
fn look(d: &mut Desk, a: A) -> Res<Out> {
    let w = a.count("width", 960).clamp(240, 1920) as u32 / 2 * 2; let h = w * 9 / 16; let show = a.words("show"); let kind = a.text("view").unwrap_or(if a.has("eye") { "at" } else if a.has("section") { "row" } else if a.has("lap_at") { "lap" } else { "tour" });
    let mut o = if kind == "tour" { tour(d, &show, w.max(960))? } else {
        let c = d.course()?; let s = match kind {
            "top" => { let (mid, high) = top(c, a.vec("target")?, a.get("size").and_then(Value::as_f64).map(|v| v as f32), 16. / 9.); (Shot { eye: mid + Vec3::Y * high / (0.15f32.tan() * 2.), dir: Vec3::NEG_Y, wide: 0.3, w, h, sky: false }, json!({"middle": place(mid), "units_wide": round(high * 16. / 9.), "units_high": round(high)})) }
            "at" => { let eye = a.vec("eye")?.ok_or("\"eye\" is needed.")?; let t = a.vec("target")?.ok_or("\"target\" is needed.")?; (Shot { eye, dir: t - eye, wide: 1.05, w, h, sky: true }, Value::Null) }
            "row" => { let t = super::data::section(a.str("section")?)?; let i = a.count("row", 0); let p = c.pos(Pick { tag: t, row: i, pt: if &t == b"CKPT" { 2 } else { 0 } }).ok_or("There's no such row, or it has no place.")?; let r = if &t == b"GOBJ" { crate::course::obj_model(c, get_u16(&c.doc.kmp.rows(&t)[i], 0)).map_or(300., |m| (m.1.max - m.1.min).length()) } else { 900. }.clamp(200., 12000.); let f = c.lap.iter().min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p))).map_or(Vec3::Z, |q| (*q - p).with_y(0.).normalize_or(Vec3::Z)); let eye = p + f * r * 1.5 + Vec3::Y * r * 0.7; (Shot { eye, dir: p + Vec3::Y * r * 0.15 - eye, wide: 1.05, w, h, sky: true }, json!({"at": place(p)})) }
            "lap" => { let t = a.num("lap_at", 0.); let (eye, dir) = driver(c, t, 500., 420.).ok_or("This track has no CPU path to follow.")?; (Shot { eye, dir, wide: 1.05, w, h, sky: true }, json!({"eye": place(eye)})) }
            _ => { let k = c.doc.kmp.rows(b"KTPT").first().ok_or("No start position")?; let y = kmp::heading(get_vec(k, 12)).to_radians(); let f = vec3(y.sin(), 0., y.cos()); (Shot { eye: Vec3::from(get_vec(k, 0)) - f * 700. + Vec3::Y * 620., dir: f - Vec3::Y * 0.12, wide: 1.05, w, h, sky: true }, Value::Null) }
        }; let i = shoot(d, &[s.0], &show)?.remove(0); Out { say: s.1, pics: vec![i] }
    };
    if a.has("save_to") { let p = a.path("save_to")?; o.pics[0].save(&p).map_err(|e| e.to_string())?; o.say = json!({"saved": p, "about": o.say}); } Ok(o)
}
fn lap_make(d: &mut Desk, a: A) -> Res<Out> {
    let line = a.list("line").iter().map(v3).collect::<Res<Vec<_>>>()?; let c = d.course()?; let g = lap::Ground::new(c.tris.iter().zip(&c.flags).filter(|t| solid_ground(*t.1)).map(|(t, f)| (t.map(|p| p.to_array()), *f))); if g.tris.is_empty() { return Err("There's no ground to drive on.".into()); }
    let weight = |f: u16| match f & 31 { 2 => 5., 3 => 7., 4 => 12., _ => 1. };
    let l = if line.len() > 2 { let mut l = line; if a.on("reverse", false) { l[1..].reverse(); } lap::along(&g, &l.iter().map(|p| p.to_array()).collect::<Vec<_>>()) } else {
        let (p, y) = match c.doc.kmp.rows(b"KTPT").first() { Some(k) => { let p = get_vec(k, 0); (g.at(p, 1500.).map_or(p, |h| [p[0], h.0, p[2]]), kmp::heading(get_vec(k, 12))) } None => lap::start(&g, &weight).ok_or("There's no straight piece of road long enough for the start.")? }; lap::find(&g, p, if a.on("reverse", false) { y + 180. } else { y }, &weight).map_err(|e| format!("{e} Give the way round as \"line\"."))? };
    if l.length < 12_000. { return Err(format!("The way round is only {:.0} units long.", l.length)); }
    let mut k = maker::race(&l, a.count("laps", c.doc.kmp.rows(b"STGI").first().map_or(3, |r| r[0] as usize)).clamp(1, 9) as u8, [230; 3]);
    // routes that objects use keep their numbers, so the new cameras' routes go behind them
    let old = &c.doc.kmp; let mut things = old.rows(b"GOBJ").to_vec(); let n = old.rows(b"POTI").len(); let mut ways = old.rows(b"POTI").to_vec(); ways.append(k.rows_mut(b"POTI")); if ways.len() < 255 { for r in k.rows_mut(b"CAME") { if r[3] != 255 { r[3] += n as u8; } } } *k.rows_mut(b"POTI") = ways;
    if a.on("item_boxes", false) { things.retain(|r| get_u16(r, 0) != 101); things.extend(maker::item_rows(&l, &maker::item_spots(&l))); } *k.rows_mut(b"GOBJ") = things; *k.rows_mut(b"CNPT") = old.rows(b"CNPT").to_vec(); let other: Vec<_> = old.rows(b"AREA").iter().filter(|r| r[1] != 0).cloned().collect(); k.rows_mut(b"AREA").extend(other);
    c.mark("make the race data new"); c.doc.kmp = k; c.lap = c.walk_lap(); let say = json!({"lap_length": round(l.length), "seconds_a_lap_at_150cc": round(l.length / 4800.), "in_the_air": round(l.air.iter().filter(|a| **a).count() as f32 / l.air.len() as f32), "problems": problems(c)});
    let c = d.course()?; let (mid, high) = top(c, None, None, 16. / 9.); let i = shoot(d, &[Shot { eye: mid + Vec3::Y * high / (0.15f32.tan() * 2.), dir: Vec3::NEG_Y, wide: 0.3, w: 960, h: 540, sky: false }], &["race"])?.remove(0); pic(say, i)
}
fn files(d: &mut Desk, a: A) -> Res<Out> {
    let game = d.set.game.clone(); let c = d.course()?; let what = a.text("do").unwrap_or("list"); if what == "list" { return Ok(json!(c.doc.files.entries.iter().filter_map(|e| Some(json!({"file": e.path, "bytes": e.data.as_ref()?.len()}))).collect::<Vec<_>>()).into()); }
    let f = a.str("file")?.to_owned(); let live = match f.as_str() { "course.kmp" => Some(c.doc.kmp.write()), "course.kcl" => Some((*c.doc.kcl).clone()), _ => None };
    match what {
        "save" => { let b = live.or_else(|| c.doc.files.get(&f).map(<[u8]>::to_vec)).ok_or_else(|| format!("There's no {f} in this track."))?; let p = a.path("path")?; if inside(&p, &game) { return Err("The game's own folder is never changed.".into()); } crate::vfs::write_safely(&p, &b)?; Ok(json!({"saved": p, "bytes": b.len()}).into()) }
        "put" => { let b = std::fs::read(a.path("path")?).map_err(|e| e.to_string())?; match f.as_str() { "course.kmp" => { let k = kmp::Kmp::parse(&b)?; c.mark("replace course.kmp"); c.doc.kmp = k; c.lap = c.walk_lap(); } "course.kcl" => { kcl::parse(&b)?; c.mark("replace course.kcl"); c.doc.kcl = Arc::new(b); c.collision()?; } _ => { c.mark(format!("put in {f}")); Arc::make_mut(&mut c.doc.files).set(&f, b); c.reload_models(); } } Ok(json!({"put_in": f, "unreadable": c.broken}).into()) }
        _ => { if live.is_some() { return Err("A track can't be without this file.".into()); } if c.doc.files.get(&f).is_none() { return Err(format!("There's no {f} in this track.")); } let users: Vec<&str> = objects::ALL.iter().filter(|o| o.1.files.contains(&f) && c.doc.kmp.rows(b"GOBJ").iter().any(|r| get_u16(r, 0) & 0x3FF == *o.0)).map(|o| o.1.label.as_str()).collect(); if !users.is_empty() { return Err(format!("{} needs this file.", users.join(", "))); } c.mark(format!("remove {f}")); Arc::make_mut(&mut c.doc.files).entries.retain(|e| e.path != f); c.reload_models(); Ok(json!({"removed": f}).into()) }
    }
}
fn app(d: &mut Desk, _: A) -> Res<Out> {
    let game = d.set.game.clone(); let mut p = None; if let Some(c) = &mut d.c { if !c.saved { if inside(&c.path, &game) { return Err("Save the track under a new name first.".into()); } crate::vfs::write_safely(&c.path, &c.bytes())?; c.now_saved(); } p = Some(c.path.clone()); }
    std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?).args(p).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|e| e.to_string())?; Ok("The studio is opening.".into())
}
