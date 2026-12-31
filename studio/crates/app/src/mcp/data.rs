//! Race data and objects, by the names the studio shows.
use std::sync::Arc;

use glam::Vec3;
use mkw_formats::{archive::Archive, kmp::{self, Field, Kind, get_f32, get_u16, get_vec, set_f32, set_u16, set_vec}, objects};
use serde_json::{Map, Value, json};

use super::{A, Desk, Out, Res, Tool, colour, fits, hex, part, place, round, vec3 as v3};
use crate::{actors, course::{Course, Pick, Tag, group_of, in_common, obj_name}, maker};

const TAGS: [&Tag; 15] = [b"KTPT", b"ENPT", b"ENPH", b"ITPT", b"ITPH", b"CKPT", b"CKPH", b"GOBJ", b"POTI", b"AREA", b"CAME", b"JGPT", b"CNPT", b"MSPT", b"STGI"];
const SECTIONS: &str = "Start position, CPU path points, CPU path groups, Item path points, Item path groups, Checkpoints, Checkpoint groups, Objects, Routes, Areas, Cameras, Respawn points, Cannon targets, Battle finish points, Track settings (or the four-letter names)";
pub const TOOLS: &[Tool] = &[
    Tool { name: "data_about", about: "What the parts of the race data are and every value they have, with choices and help. Without a section: the list of sections.", args: &[("section", "string", SECTIONS)], reads: true, run: about },
    Tool { name: "data_list", about: "Rows of one section of the open track's race data, with their values by name.", args: &[("section", "string!", SECTIONS), ("find", "string", "For objects: only those with these words in their name"), ("all", "boolean", "Also show rarely needed values"), ("from", "integer", "Where to go on"), ("count", "integer", "How many, 40 if left out")], reads: true, run: list },
    Tool { name: "data_edit", about: "Changes race data, many rows at once, as one step that can be undone. Numbers that point at other rows (routes, respawns, groups) are kept right when rows are added or removed.",
        args: &[("changes", "objects!", "List of {do: set | add | move | delete, section, row, values}. set: changes the named values of a row; row can be a number, a list of numbers or \"all\". add: copies row (or the last one) right behind it and sets values. move: shifts by {by: [x, y, z]}. delete: removes rows. values: {\"Position\": [x, y, z], \"Route\": 2, \"Drifting\": \"Never drift\", ...} with the names from data_about; objects also take \"Setting 1\" to \"Setting 8\" or the settings' own names. Routes: add with {points: [[x, y, z], ...], speed, smooth, loops}, or set/add/delete one point with point: its number. Checkpoints: Left end and Right end are [x, z].")], reads: false, run: edit },
    Tool { name: "path_set", about: "Replaces a whole path with new groups: for shortcuts, splits and rejoins. Groups are chains of points; next names the groups each leads to (0 is the first; the last one leads back to 0). For an ordinary ring lap_make is easier.",
        args: &[("kind", "cpu|item|checkpoints!", "Which path"), ("groups", "objects!", "List of {next: [group numbers], points: [[x, y, z], ...] or [{\"Position\": [x, y, z], \"Width\": 20, ...}]}. Checkpoints: points are {\"Left end\": [x, z], \"Right end\": [x, z], \"Respawn point\": n, \"Must be crossed\": -1, 0 for the finish line, or 1, 2, 3 for key checkpoints}")], reads: false, run: path_set },
    Tool { name: "object_find", about: "Finds objects that can stand on a track: item boxes, enemies, traffic, trees, scenery, sounds. Says what each does, its settings, and where it only works.", args: &[("find", "string", "Words in its name or description"), ("group", "string", "Item boxes, Enemies, Traffic and hazards, Ramps and moving ground, Animals, Trees and plants, Crowds and Miis, Flags and signs, Scenery, Sky, weather and effects, or Sounds and hidden helpers"), ("id", "integer", "One object by its number, with every setting"), ("from", "integer", "Where to go on"), ("count", "integer", "How many, 30 if left out")], reads: true, run: object_find },
    Tool { name: "object_place", about: "Puts objects on the open track, and copies the model files they need out of the game. Things stand on the ground by themselves unless ground is false.",
        args: &[("object", "any!", "Its number or its name, from object_find"), ("at", "vecs!", "Places, [x, y, z] each"), ("turn", "vec", "Degrees; the middle number turns it left and right"), ("size", "vec", "1 is normal"), ("ground", "boolean", "Drop it onto the ground below. True if left out"), ("up", "number", "How far above that ground. Item boxes hang at 180 by themselves"), ("route", "vecs", "Points it moves along"), ("speed", "integer", "Speed on that route"), ("settings", "object", "Its own settings by name or number, like {\"Setting 1\": 3}")], reads: false, run: object_place },
    Tool { name: "object_model", about: "Gives an object of the open track your own 3D model, for every one of its kind, or saves its model as a .glb. What it does in the race, and what karts bump into, stays the object's.", args: &[("object", "any!", "Its number or name"), ("model", "string", "Full path of a .glb, .gltf or .obj to put in"), ("scale", "number", "Game units for each unit of the model, 100 for metres"), ("save_to", "string", "Or: full path of a .glb to write")], reads: false, run: object_model },
];
pub fn section(n: &str) -> Res<Tag> {
    let l = n.to_lowercase(); if let Some(t) = TAGS.iter().find(|t| t.eq_ignore_ascii_case(n.as_bytes())) { return Ok(**t); }
    let same = |t: &&&Tag| kmp::about(t).0.to_lowercase(); TAGS.iter().find(|t| same(t) == l).or_else(|| TAGS.iter().find(|t| same(t).trim_end_matches('s') == l.trim_end_matches('s'))).or_else(|| TAGS.iter().find(|t| same(t).starts_with(&l))).map(|t| **t).ok_or_else(|| format!("There's no section \"{n}\". There are: {SECTIONS}."))
}
fn kind(f: &Field) -> Value { match f.kind { Kind::U8 => json!("0 to 255"), Kind::I8 => json!("-128 to 127"), Kind::U16 => json!("0 to 65535"), Kind::I16 => json!("-32768 to 32767"), Kind::F32 | Kind::F16Top => json!("number"), Kind::Vec3 => json!("[x, y, z]"), Kind::Flat => json!("[x, z]"), Kind::Rgb => json!("colour, #rrggbb"), Kind::Links(_) => json!("list of numbers, up to 6"), Kind::Flags(l) => json!(format!("list of: {}", l.iter().map(|x| x.1).collect::<Vec<_>>().join(", "))), Kind::Pick(l) => Value::Object(l.iter().map(|(n, t)| (n.to_string(), json!(t))).collect()) } }
pub fn describe(l: &[Field]) -> Value { l.iter().map(|f| json!({"name": f.name, "value": kind(f), "help": f.help, "advanced": f.advanced})).collect() }
/// The value of a field as an assistant reads it.
pub fn read(f: &Field, tag: &Tag, r: &[u8]) -> Value {
    if f.at >= r.len() { return Value::Null; } match f.kind {
        Kind::F32 => round(get_f32(r, f.at)), Kind::F16Top => round(f32::from_bits((get_u16(r, f.at) as u32) << 16)), Kind::Vec3 => place(get_vec(r, f.at)), Kind::Flat => json!([round(get_f32(r, f.at)), round(get_f32(r, f.at + 4))]), Kind::Rgb => hex(&r[f.at..f.at + 3]).into(),
        Kind::Links(_) => r[f.at..f.at + 6].iter().filter(|x| **x != 255).map(|x| json!(x)).collect(), Kind::Flags(l) => { let v = f.int(tag, r); l.iter().filter(|x| x.0 & v != 0).map(|x| json!(x.1)).collect() } Kind::Pick(l) => { let v = f.int(tag, r); l.iter().find(|x| x.0 == v).map_or(json!(v), |x| json!(x.1)) } _ => json!(f.int(tag, r)),
    }
}
pub fn write(f: &Field, tag: &Tag, r: &mut [u8], v: &Value) -> Res<()> {
    if f.at + f.width(tag) > r.len() { return Err(format!("This row has no \"{}\".", f.name)); }
    let n = || v.as_f64().or_else(|| v.as_str()?.parse().ok()).or_else(|| v.as_bool().map(|b| b as u8 as f64)).ok_or_else(|| format!("\"{}\" should be a number, not {v}.", f.name));
    match f.kind {
        Kind::F32 => set_f32(r, f.at, n()? as f32), Kind::F16Top => set_u16(r, f.at, ((n()? as f32).to_bits() >> 16) as u16), Kind::Vec3 => set_vec(r, f.at, v3(v).map_err(|e| format!("\"{}\": {e}", f.name))?.into()),
        Kind::Flat => { let l: Vec<f32> = v.as_array().into_iter().flatten().filter_map(Value::as_f64).map(|x| x as f32).collect(); let (x, z) = match l[..] { [x, z] => (x, z), [x, _, z] => (x, z), _ => return Err(format!("\"{}\" should be [x, z].", f.name)) }; set_f32(r, f.at, x); set_f32(r, f.at + 4, z); }
        Kind::Rgb => r[f.at..f.at + 3].copy_from_slice(&colour(v)?), Kind::Links(_) => { let l: Vec<u8> = v.as_array().map(|l| l.iter().filter_map(Value::as_u64).map(|x| x as u8).collect()).or_else(|| Some(vec![v.as_u64()? as u8])).ok_or_else(|| format!("\"{}\" should be a list of numbers.", f.name))?; if l.len() > 6 { return Err(format!("\"{}\" takes six numbers at most.", f.name)); } r[f.at..f.at + 6].fill(255); r[f.at..f.at + l.len()].copy_from_slice(&l); }
        Kind::Flags(l) => {
            let all = l.iter().fold(0, |a, x| a | x.0); let old = f.int(tag, r); let one = |s: &str| match s.to_lowercase().as_str() { "always" | "all" => Ok(all), "never" | "none" => Ok(0), s => l.iter().find(|x| x.1.eq_ignore_ascii_case(s)).map(|x| x.0).ok_or_else(|| format!("\"{}\" can't be \"{s}\". Use a list of: {}.", f.name, l.iter().map(|x| x.1).collect::<Vec<_>>().join(", "))) };
            let x = match v { Value::Array(a) => { let mut n = old & !all; for s in a { n |= one(s.as_str().unwrap_or("?"))?; } n } Value::String(s) if s.parse::<i32>().is_err() => old & !all | one(s)?, _ => n()? as i32 }; f.set_int(tag, r, x);
        }
        Kind::Pick(l) => { let x = match v.as_str() { Some(s) if s.parse::<i32>().is_err() => l.iter().find(|x| x.1.eq_ignore_ascii_case(s)).map(|x| x.0).ok_or_else(|| format!("\"{}\" can't be \"{s}\". Use one of: {}.", f.name, l.iter().map(|x| x.1).collect::<Vec<_>>().join(", ")))?, _ => n()? as i32 }; f.set_int(tag, r, x); }
        _ => { let x = n()?; let (lo, hi) = match f.kind { Kind::U8 => (-1., 255.), Kind::I8 => (-128., 255.), Kind::U16 => (-1., 65535.), _ => (-32768., 65535.) }; if !(lo..=hi).contains(&x) { return Err(format!("\"{}\" goes from {lo} to {hi}.", f.name)); } f.set_int(tag, r, x as i32); }
    } Ok(())
}
/// Reads or sets values of a table by name.
pub fn fields(l: &[Field], tag: &Tag, r: &[u8], all: bool) -> Map<String, Value> { l.iter().filter(|f| all || !f.advanced).map(|f| (f.name.to_owned(), read(f, tag, r))).collect() }
pub fn put(l: &[Field], tag: &Tag, r: &mut [u8], name: &str, v: &Value) -> Res<()> { let f = l.iter().find(|f| f.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("There's no value \"{name}\" here. There are: {}.", l.iter().map(|f| f.name).collect::<Vec<_>>().join(", ")))?; write(f, tag, r, v) }
fn put_setting(r: &mut [u8], name: &str, v: &Value) -> Option<Res<()>> {
    let o = objects::get(get_u16(r, 0)); let k = name.to_lowercase().strip_prefix("setting ").and_then(|n| n.trim().parse::<usize>().ok()).or_else(|| name.parse().ok()).or_else(|| o?.settings.iter().find(|s| s.1.label.eq_ignore_ascii_case(name)).map(|s| *s.0 as usize)).filter(|k| (1..=8).contains(k))?;
    let n = v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).or_else(|| { let s = v.as_str()?; s.parse().ok().or_else(|| o?.settings.get(&(k as u8))?.choices.iter().find(|c| c.1.eq_ignore_ascii_case(s) || c.0 == s)?.0.parse().ok()) });
    Some(match n { Some(n) => { set_u16(r, 40 + k * 2, n as u16); Ok(()) } None => Err(format!("\"{name}\" can't be {v}.")) })
}
fn set(t: &Tag, r: &mut [u8], v: &Value) -> Res<()> { for (n, v) in v.as_object().into_iter().flatten() { if t == b"GOBJ" && !kmp::fields(t).iter().any(|f| f.name.eq_ignore_ascii_case(n)) && let Some(x) = put_setting(r, n, v) { x?; continue; } put(kmp::fields(t), t, r, n, v)?; } Ok(()) }
fn row(c: &Course, t: &Tag, i: usize, all: bool) -> Value {
    let r = &c.doc.kmp.rows(t)[i]; let mut m = Map::new(); m.insert("row".into(), json!(i)); if t == b"GOBJ" { m.insert("object".into(), json!(format!("{} ({})", obj_name(get_u16(r, 0)), get_u16(r, 0) & 0x3FF))); }
    m.extend(fields(kmp::fields(t), t, r, all)); if t == b"GOBJ" { let o = objects::get(get_u16(r, 0)); for k in 1..=8u8 { let v = get_u16(r, 40 + k as usize * 2) as i16; let s = o.and_then(|o| o.settings.get(&k)); if v != 0 || s.is_some() { m.insert(s.map_or_else(|| format!("Setting {k}"), |s| s.label.clone()), json!(v)); } } }
    if t == b"POTI" { m.insert("points".into(), (0..r.len() / 16).map(|j| { let p = &r[4 + j * 16..20 + j * 16]; json!({"at": place(get_vec(p, 0)), "speed": get_u16(p, 12), "setting": get_u16(p, 14)}) }).collect()); } Value::Object(m)
}
fn about(_: &mut Desk, a: A) -> Res<Out> {
    let Some(s) = a.text("section") else { return Ok(TAGS.iter().map(|t| json!({"section": kmp::about(t).0, "short": String::from_utf8_lossy(*t), "what": kmp::about(t).1})).collect::<Value>().into()) };
    let t = section(s)?; let mut o = json!({"section": kmp::about(&t).0, "what": kmp::about(&t).1, "values": describe(kmp::fields(&t))}); if &t == b"POTI" { o["values_of_each_point"] = describe(&kmp::ROUTE_POINT); } if &t == b"GOBJ" { o["settings"] = json!("Every kind of object has up to eight of its own: see object_find with its id."); } Ok(o.into())
}
fn list(d: &mut Desk, a: A) -> Res<Out> {
    let t = section(a.str("section")?)?; let c = d.course()?; let l: Vec<usize> = (0..c.doc.kmp.rows(&t).len()).filter(|i| &t != b"GOBJ" || fits(a.text("find"), obj_name(get_u16(&c.doc.kmp.rows(&t)[*i], 0)))).collect();
    let (l, more) = part(l, a, 40); Ok(json!({"section": kmp::about(&t).0, "rows": l.iter().map(|i| row(c, &t, *i, a.on("all", false))).collect::<Vec<_>>(), "list": more}).into())
}
/// Runs a change on the open track as one step; nothing stays of it if it fails.
pub fn step<T>(c: &mut Course, what: &str, f: impl FnOnce(&mut Course) -> Res<T>) -> Res<T> { c.mark(what); let r = f(c); if r.is_err() { c.step(true); c.redo.clear(); } c.lap = c.walk_lap(); r }
fn edit(d: &mut Desk, a: A) -> Res<Out> {
    let c = d.course()?; let l = a.list("changes"); let mut say = vec![];
    step(c, "change race data", |c| { for (n, x) in l.iter().enumerate() { say.push(one(c, A(x)).map_err(|e| format!("Change {n}: {e} Nothing was changed."))?); } Ok(()) })?; Ok(json!({"done": say}).into())
}
fn one(c: &mut Course, a: A) -> Res<Value> {
    let t = section(a.str("section")?)?; let n = c.doc.kmp.rows(&t).len(); let name = kmp::about(&t).0; let none = Value::Null; let v = a.get("values").unwrap_or(&none);
    let which: Vec<usize> = match a.get("row").or(a.get("rows")) { Some(Value::String(s)) if s == "all" => (0..n).collect(), Some(Value::Array(l)) => l.iter().filter_map(Value::as_u64).map(|x| x as usize).collect(), Some(v) => vec![v.as_u64().ok_or("\"row\" should be a number.")? as usize], None => vec![] };
    if let Some(i) = which.iter().find(|i| **i >= n) { return Err(format!("{name} has no row {i}; there are {n}.")); } let point = a.int("point").map(|p| p as usize);
    match a.str("do")? {
        "set" => { if which.is_empty() { return Err("\"row\" is needed.".into()); } for i in &which { let r = &mut c.doc.kmp.rows_mut(&t)[*i]; if &t == b"POTI" && let Some(p) = point { let r = r.get_mut(4 + p * 16..20 + p * 16).ok_or("The route has no such point.")?; for (n, v) in v.as_object().into_iter().flatten() { put(&kmp::ROUTE_POINT, &t, r, n, v)?; } } else { set(&t, r, v)?; } } Ok(json!({"changed": which.len(), "in": name})) }
        "add" if &t == b"POTI" && a.has("points") => { let p = a.list("points").iter().map(v3).collect::<Res<Vec<_>>>()?; if p.len() < 2 { return Err("A route needs two points or more.".into()); } let mut r = maker::route(&p, a.count("speed", 30) as u16, a.on("smooth", false)); r[3] = !a.on("loops", false) as u8; c.doc.kmp.rows_mut(&t).push(r); Ok(json!({"added": name, "row": n})) }
        "add" => {
            let i = if n == 0 { c.first(t, v.get("Position").and_then(|p| v3(p).ok()).unwrap_or(Vec3::ZERO).into()); 0 } else { let from = Pick { tag: t, row: which.first().copied().unwrap_or(n - 1), pt: point.unwrap_or(0) }; let p = c.insert_after(from, |_| {}).ok_or("That can't be copied.")?; if &t == b"POTI" && point.is_some() { let r = &mut c.doc.kmp.rows_mut(&t)[p.row][4 + p.pt * 16..20 + p.pt * 16]; for (n, v) in v.as_object().into_iter().flatten() { put(&kmp::ROUTE_POINT, &t, r, n, v)?; } return Ok(json!({"added": "point", "row": p.row, "point": p.pt})); } p.row };
            set(&t, &mut c.doc.kmp.rows_mut(&t)[i], v)?; Ok(json!({"added": name, "row": i}))
        }
        "move" => { let by = a.vec("by")?.ok_or("\"by\" is needed.")?; for i in &which { let pts = match &t { b"POTI" => point.map_or(0..c.doc.kmp.rows(&t)[*i].len() / 16, |p| p..p + 1), b"CKPT" => 2..3, b"CAME" => 0..if matches!(c.doc.kmp.rows(&t)[*i][0], 4 | 5) { 3 } else { 1 }, _ => 0..1 }; for pt in pts { c.shift(Pick { tag: t, row: *i, pt }, by); } } Ok(json!({"moved": which.len(), "in": name})) }
        "delete" => { let l: Vec<Pick> = which.iter().map(|i| Pick { tag: t, row: *i, pt: point.unwrap_or(0) }).collect(); if &t == b"POTI" && point.is_none() { for i in &which { let r = &mut c.doc.kmp.rows_mut(&t)[*i]; r.truncate(20); set_u16(r, 0, 1); } } c.remove(&l); Ok(json!({"deleted": which.len(), "from": name})) }
        x => Err(format!("\"do\" can't be \"{x}\". Use set, add, move or delete.")),
    }
}
fn path_set(d: &mut Desk, a: A) -> Res<Out> {
    let t: Tag = match a.str("kind")? { "cpu" => *b"ENPT", "item" => *b"ITPT", _ => *b"CKPT" }; let g = group_of(t).unwrap(); let c = d.course()?; let l = a.list("groups"); if l.is_empty() { return Err("There are no groups.".into()); }
    let (mut rows, mut groups) = (vec![], vec![]); let size = kmp::row_size(&t).unwrap();
    for (n, x) in l.iter().enumerate() {
        let from = rows.len(); let pts = A(x).list("points"); if pts.is_empty() { return Err(format!("Group {n} has no points.")); }
        for (i, p) in pts.iter().enumerate() { let mut r = vec![0u8; size]; match &t { b"CKPT" => { r[17] = 255; r[18] = if i == 0 { 255 } else { (from + i - 1) as u8 }; r[19] = if i + 1 == pts.len() { 255 } else { (from + i + 1) as u8 }; } _ => set_f32(&mut r, 12, 20.) } if p.is_array() { if &t == b"CKPT" { return Err("A checkpoint needs its two ends.".into()); } set_vec(&mut r, 0, v3(p)?.into()); } else { set(&t, &mut r, p)?; } rows.push(r); }
        let next: Vec<usize> = A(x).list("next").iter().filter_map(Value::as_u64).map(|v| v as usize).collect(); if next.len() > 6 || next.iter().any(|v| *v >= l.len()) { return Err(format!("Group {n} leads to a group that isn't there, or to more than six.")); }
        let next = if next.is_empty() && l.len() == 1 { vec![0] } else { next }; let mut r = vec![255u8; 16]; r[0] = from as u8; r[1] = pts.len() as u8; r[14..].fill(0); for (k, v) in next.iter().enumerate() { r[8 + k] = *v as u8; } groups.push((r, next));
    }
    if rows.len() > 254 { return Err(format!("{} points are too many: a path can have 254.", rows.len())); }
    let links: Vec<Vec<usize>> = groups.iter().map(|g| g.1.clone()).collect(); let mut out: Vec<Vec<u8>> = groups.into_iter().map(|g| g.0).collect(); for (i, l) in links.iter().enumerate() { for to in l { if let Some(k) = (2..8).find(|k| out[*to][*k] == 255) { out[*to][k] = i as u8; } } }
    let n = rows.len(); step(c, "draw a path", |c| { *c.doc.kmp.rows_mut(&t) = rows; *c.doc.kmp.rows_mut(&g) = out; Ok(()) })?; Ok(json!({"points": n, "groups": links.len(), "lap_length": round(c.lap.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>())}).into())
}

// ---- objects
pub fn which(v: &Value) -> Res<u16> {
    if let Some(n) = v.as_u64() { return if objects::get(n as u16).is_some() { Ok(n as u16) } else { Err(format!("There's no object {n}.")) }; } let n = v.as_str().ok_or("\"object\" should be a number or a name.")?; if let Ok(n) = n.parse::<u64>() { return which(&json!(n)); }
    let all = objects::all(); let mut l: Vec<&(u16, &objects::Object)> = all.iter().filter(|o| o.1.label.eq_ignore_ascii_case(n) || o.1.name.eq_ignore_ascii_case(n)).collect(); if l.is_empty() { l = all.iter().filter(|o| fits(Some(n), &o.1.label)).collect(); }
    match l[..] { [] => Err(format!("There's no object called \"{n}\". Search with object_find.")), [o] => Ok(o.0), _ => Err(format!("\"{n}\" could be: {}. Give the number.", l.iter().take(12).map(|o| format!("{} ({})", o.1.label, o.0)).collect::<Vec<_>>().join(", "))) }
}
fn object_find(d: &mut Desk, a: A) -> Res<Out> {
    let own = |id: u16| { let n = d.c.as_ref().map(|c| c.doc.kmp.rows(b"GOBJ").iter().filter(|r| get_u16(r, 0) & 0x3FF == id).count()); n.filter(|n| *n > 0) };
    if a.has("id") { let id = which(a.get("id").unwrap())?; let o = objects::get(id).unwrap(); return Ok(json!({"id": id, "name": o.label, "game_name": o.name, "group": objects::GROUPS[objects::group(id)], "help": o.help, "only_works_where": crate::guide::bound(id), "files": o.files, "settings": o.settings.iter().map(|(k, s)| json!({"number": k, "name": s.label, "help": s.help, "choices": s.choices})).collect::<Vec<_>>(), "on_this_track": own(id)}).into()); }
    let l: Vec<Value> = objects::all().iter().filter(|(id, o)| fits(a.text("find"), &format!("{} {} {}", o.label, o.name, o.help)) && a.text("group").is_none_or(|g| objects::GROUPS[objects::group(*id)].to_lowercase().contains(&g.to_lowercase()))).map(|(id, o)| json!({"id": id, "name": o.label, "group": objects::GROUPS[objects::group(*id)], "help": o.help.chars().take(160).collect::<String>(), "only_works_where": crate::guide::bound(*id), "on_this_track": own(*id)})).collect();
    let (l, more) = part(l, a, 30); Ok(json!({"objects": l, "list": more}).into())
}
/// Copies files an object needs out of the game's own tracks. Returns those that can't be found.
pub fn bring(d: &mut Desk, need: &[String]) -> Res<Vec<String>> {
    let miss: Vec<String> = { let c = d.course()?; need.iter().filter(|f| c.doc.files.get(f).is_none() && !in_common(f)).cloned().collect() }; let mut lost = vec![]; let mut any = false;
    for f in miss { let from = d.parts().get(&f).cloned(); match from.and_then(|p| std::fs::read(p).ok()).and_then(|b| Archive::parse(&b).ok()).and_then(|a| a.get(&f).map(<[u8]>::to_vec)) { Some(b) => { Arc::make_mut(&mut d.course()?.doc.files).set(&f, b); any = true; } None => lost.push(f) } } if any { d.course()?.reload_models(); } Ok(lost)
}
pub fn object_place(d: &mut Desk, a: A) -> Res<Out> {
    let id = which(a.get("object").unwrap())?; let at = a.list("at").iter().map(v3).collect::<Res<Vec<_>>>()?; if at.is_empty() { return Err("\"at\" is empty.".into()); } let o = objects::get(id).unwrap(); let turn = a.vec("turn")?.unwrap_or(Vec3::ZERO); let size = a.vec("size")?.unwrap_or(Vec3::ONE); let way = a.list("route").iter().map(v3).collect::<Res<Vec<_>>>()?;
    let up = a.num("up", if id == 101 { 180. } else { 0. }); let c = d.course()?; c.mark(format!("add {}", o.label.to_lowercase())); let first = c.doc.kmp.rows(b"GOBJ").len(); let mut lost_ground = 0; let mut out = vec![];
    let route = if way.len() > 1 { let n = c.doc.kmp.rows(b"POTI").len(); c.doc.kmp.rows_mut(b"POTI").push(maker::route(&way, a.count("speed", 30) as u16, false)); n as u16 } else { 0xFFFF };
    let like = c.doc.kmp.rows(b"GOBJ").iter().find(|r| get_u16(r, 0) & 0x3FF == id).cloned();
    for p in &at {
        let p = if a.on("ground", true) { match super::track::below(c, *p + Vec3::Y * 300.) { Some((y, _)) => p.with_y(y + up), None => { lost_ground += 1; *p } } } else { *p };
        let mut r = like.clone().unwrap_or_else(|| maker::object(id, p, turn)); set_vec(&mut r, 4, p.into()); set_vec(&mut r, 16, turn.into()); set_vec(&mut r, 28, size.into()); if route != 0xFFFF || like.is_none() { set_u16(&mut r, 40, route); }
        for (n, v) in a.get("settings").and_then(Value::as_object).into_iter().flatten() { match put_setting(&mut r, n, v) { Some(Ok(())) => {} e => { c.step(true); c.redo.clear(); return Err(e.and_then(Result::err).unwrap_or_else(|| format!("{} has no setting \"{n}\".", o.label))); } } } out.push(place(p)); c.doc.kmp.rows_mut(b"GOBJ").push(r);
    }
    let lost = bring(d, &o.files)?; let c = d.course()?; let slot = crate::dist::slot_for(&c.doc.kmp);
    Ok(json!({"added": o.label, "rows": [first, first + at.len() - 1], "at": out, "without_ground_below": lost_ground, "missing_files": lost, "only_works_where": crate::guide::bound(id), "track_stands_in_for": crate::dist::slot_name(slot as u8), "needs_a_route": (route == 0xFFFF && o.settings.values().any(|s| s.label.to_lowercase().contains("route"))).then_some("Maybe: see object_find")}).into())
}
fn object_model(d: &mut Desk, a: A) -> Res<Out> {
    let id = which(a.get("object").unwrap())?; let common = d.set.files().join("Race/Common.szs"); d.course()?; d.parts(); let c = d.c.as_ref().unwrap(); let label = objects::get(id).map_or("", |o| &o.label).to_lowercase(); let old = actors::object_file(c, d.parts.as_ref().unwrap(), &common, id)?;
    if a.has("save_to") { let p = a.path("save_to")?; crate::vfs::write_safely(&p, &crate::reshape::to_glb(&old.1)?)?; return Ok(json!({"saved": p}).into()); }
    let (f, new, size, faces) = actors::object_model(old, &a.path("model")?, a.has("scale").then(|| a.num("scale", 100.)))?;
    let c = d.course()?; step(c, &format!("own model for {label}"), |c| { Arc::make_mut(&mut c.doc.files).set(&f, new); c.reload_models(); if let Some(e) = c.broken.iter().find(|b| b.starts_with(&f)) { return Err(e.clone()); } Ok(()) })?;
    Ok(json!({"changed": f, "faces": faces, "size": place(size), "note": "Karts still bump into the shape of the original."}).into())
}
