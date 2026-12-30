//! Movements and bones of characters, vehicles, objects and track models.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::Vec3;
use mkw_formats::archive::Archive;
use mkw_models::{anim::{Curve, Motion}, brres::{Bone, Brres}, motion::{self, Bring}};
use serde_json::{Value, json};

use super::{A, Desk, Out, Res, Tool, data::step, game, round, track::inside, vec3};
use crate::{dist, files, motions};

const FILE: &str = "Path on the disc like Race/Kart/mdf_kart-mr.szs (changes go into the open distribution), or the full path of an archive or .brres on this PC. Left out: the open track";
pub const TOOLS: &[Tool] = &[
    Tool { name: "model_moves", about: "Movements of a model's bones (character animations, gates, animals): lists them, shows one, takes them in from Blender, saves them for Blender, draws them by keyframes, and copies, renames, deletes, stretches, cuts, reverses or loops them. The game asks for movements by name, so replace one under its own name.",
        args: &[("file", "string", FILE), ("inside", "string", "The .brres inside; the first with bones if left out. do=list without it names all"), ("do", "list|show|import|export|set|clear|copy|rename|delete|length|cut|backwards|loop", ""), ("name", "string", "The movement"), ("new_name", "string", "For copy, rename, and an import of one"), ("path", "string", "For import: .glb, .gltf, or another game file (.szs, .brres). For export: a .glb with the model and all its movements"), ("only", "string", "For import: just this animation of the file"), ("scale", "number", "For import: units per metre, found out by itself if left out"), ("only_turns", "boolean", "For import: no moved bones, good for a body with other proportions"), ("bone", "string", "For show, set, clear"), ("part", "size|turn|place", "For set and clear: what of the bone; turn is in degrees"), ("points", "list", "For set: list of [picture, [x, y, z]] (60 pictures a second). The bone goes smoothly through them; other points of it stay"), ("at", "number", "For clear: the picture whose points go; all if left out"), ("length", "integer", "For length: new number of pictures"), ("from", "integer", "For cut"), ("until", "integer", "For cut"), ("on", "boolean", "For loop")], reads: false, run: moves },
    Tool { name: "model_bones", about: "The skeleton of a model at rest: lists all bones with parent, size, turn and place, or changes one.", args: &[("file", "string", FILE), ("inside", "string", "The .brres inside"), ("bone", "string", "Change this one"), ("size", "vec", ""), ("turn", "vec", "In degrees"), ("place", "vec", "From its parent"), ("body_stays", "boolean", "Yes if left out: only the bone moves, so later movements turn round another point. No: what hangs on it moves along")], reads: false, run: skeleton },
];
/// Where a model file is, and how it's put back.
enum Home { Track(String), Disc(String, Archive, String), Archive(PathBuf, Archive, String), Plain(PathBuf) }
fn find(d: &mut Desk, a: A) -> Res<(Home, Vec<u8>)> {
    let choose = |x: &Archive| -> Res<(String, Vec<u8>)> { if let Some(i) = a.text("inside") { return x.get(i).map(|b| (i.to_owned(), b.to_vec())).ok_or_else(|| format!("There's no {i} inside. There are: {}.", models(x).join(", "))); } x.entries.iter().filter_map(|e| Some((e.path.clone(), e.data.as_ref().filter(|d| d.starts_with(b"bres"))?))).filter_map(|(n, b)| { let r = Brres::parse(b).ok()?; let k = motions::bones(&r, Some(&motions::main_model(&r).ok()?)).ok()?.len(); (k > 0).then(|| ((!motion::list(&r).is_empty(), k), n, b.clone())) }).max_by_key(|x| x.0).map(|x| (x.1, x.2)).ok_or("No model with bones is in this file.".into()) };
    let Some(n) = a.text("file") else { let x = d.course()?.doc.files.clone(); let (i, b) = choose(&x)?; return Ok((Home::Track(i), b)); };
    if Path::new(n).is_absolute() { let p = PathBuf::from(n); let raw = std::fs::read(&p).map_err(|e| format!("{n}: {e}"))?; if raw.starts_with(b"bres") { return Ok((Home::Plain(p), raw)); } let x = Archive::parse(&raw)?; let (i, b) = choose(&x)?; return Ok((Home::Archive(p, x, i), b)); }
    let at = dist::disc_files(&d.set.game).get(&n.to_lowercase().replace('\\', "/")).cloned().ok_or_else(|| format!("The disc has no {n}. Search with game_find."))?; let raw = std::fs::read(files::source(&d.set, d.dist.as_ref().map(|x| &x.1), &at).0).map_err(|e| e.to_string())?; let x = Archive::parse(&raw)?; let (i, b) = choose(&x)?; Ok((Home::Disc(at, x, i), b))
}
fn models(x: &Archive) -> Vec<&str> { x.entries.iter().filter(|e| e.data.as_ref().is_some_and(|d| d.starts_with(b"bres"))).map(|e| e.path.as_str()).collect() }
fn back(d: &mut Desk, h: Home, b: Vec<u8>, what: &str) -> Res<Value> {
    Ok(match h {
        Home::Track(i) => { step(d.course()?, what, |c| { Arc::make_mut(&mut c.doc.files).set(&i, b); c.reload_models(); if let Some(e) = c.broken.iter().find(|e| e.starts_with(&i)) { return Err(e.clone()); } Ok(()) })?; json!({"changed": i, "in": "the open track"}) }
        Home::Disc(at, mut x, i) => { x.set(&i, b); let k = game::keep(d, &[(at.clone(), motions::packed(&x))])?; json!({"changed": i, "in": at, "kept_in": k}) }
        Home::Archive(p, mut x, i) => { if inside(&p, &d.set.game) { return Err("The game's own folder is never changed.".into()); } x.set(&i, b); crate::vfs::write_safely(&p, &motions::packed(&x))?; json!({"changed": i, "in": p}) }
        Home::Plain(p) => { if inside(&p, &d.set.game) { return Err("The game's own folder is never changed.".into()); } crate::vfs::write_safely(&p, &b)?; json!({"changed": p}) }
    })
}
fn label(h: &Home) -> &str { match h { Home::Track(i) | Home::Disc(_, _, i) | Home::Archive(_, _, i) => i, Home::Plain(p) => p.file_name().and_then(|n| n.to_str()).unwrap_or("") } }
fn xyz(v: Vec3) -> Value { json!([round(v.x), round(v.y), round(v.z)]) }
fn short(m: &Motion) -> Value { json!({"name": m.name, "pictures": m.frames, "seconds": round(m.frames as f32 / 60.), "loops": m.repeats, "bones": m.tracks.len()}) }
fn bone<'a>(l: &'a [Bone], n: &str) -> Res<(usize, &'a Bone)> { l.iter().enumerate().find(|b| b.1.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("There's no bone {n}. There are: {}.", l.iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(", "))) }
fn moves(d: &mut Desk, a: A) -> Res<Out> {
    let (h, raw) = find(d, a)?; let mut b = Brres::parse(&raw)?; let model = motions::main_model(&b)?; let own = motions::bones(&b, Some(&model))?; let what = a.text("do").unwrap_or("list"); let names = motion::list(&b);
    let which = |b: &Brres| -> Res<Motion> { let n = a.str("name")?; let n = names.iter().find(|x| x.eq_ignore_ascii_case(n)).ok_or_else(|| format!("There's no movement {n}. There are: {}.", names.join(", ")))?; motion::read(b, n) };
    let part = || -> Res<usize> { super::ghosts::index(&motions::PARTS, a.str("part")?, "part").map(|i| i as usize) }; let mut said = json!({});
    let name = match what {
        "list" => { let all: Vec<String> = match &h { Home::Track(_) => { let x = d.course()?.doc.files.clone(); models(&x).into_iter().map(str::to_owned).collect() } Home::Disc(_, x, _) | Home::Archive(_, x, _) => models(x).into_iter().map(str::to_owned).collect(), Home::Plain(_) => vec![] }; return Ok(json!({"inside": label(&h), "model": model, "bones": own.len(), "movements": names.iter().filter_map(|n| motion::read(&b, n).ok()).map(|m| short(&m)).collect::<Vec<_>>(), "all_model_files": all}).into()); }
        "show" => { let m = which(&b)?; let mut o = short(&m); let show = |t: &mkw_models::anim::MoveTrack, full: bool| { let mut v = json!({"bone": t.bone}); for (g, c) in t.curves.iter().enumerate() { if let Some(c) = c { v[motions::PARTS[g].to_lowercase()] = json!(c.iter().map(|c| match c { Curve::Fixed(v) => json!(round(*v)), Curve::Keys(k) if full => json!(k.iter().map(|k| [round(k.at), round(k.value), round(k.slope)]).collect::<Vec<_>>()), Curve::Keys(k) => json!(format!("{} points", k.len())) }).collect::<Vec<_>>()); } } v };
            if let Some(n) = a.text("bone") { let (i, x) = bone(&own, n)?; o["bone"] = m.tracks.iter().find(|t| t.bone == x.name).map_or(json!("Doesn't move by itself"), |t| show(t, true)); o["poses"] = json!((0..=8).map(|k| m.frames as f32 * k as f32 / 8.).map(|f| { let p = &m.pose(&own, f)[i]; json!({"at": round(f), "size": xyz(p.scale), "turn": xyz(p.rot), "place": xyz(p.trans)}) }).collect::<Vec<_>>()); o["points_are"] = json!("[picture, value, slope]"); } else { o["moving"] = json!(m.tracks.iter().map(|t| show(t, false)).collect::<Vec<_>>()); } return Ok(o.into()); }
        "export" => { let p = a.path("path")?; if inside(&p, &d.set.game) { return Err("The game's own folder is never changed.".into()); } let g = crate::reshape::to_glb(&raw)?; crate::vfs::write_safely(&p, &g)?; return Ok(json!({"saved": p, "bytes": g.len(), "movements": names}).into()); }
        "import" => { let how = Bring { size: a.get("scale").and_then(Value::as_f64).map(|v| v as f32), turns: a.get("only_turns").and_then(Value::as_bool), ..Default::default() }; let (n, g) = motions::take_in(&mut b, &model, &a.path("path")?, &how, a.text("only"), a.text("new_name"))?; said = json!({"taken_in": n, "bones_found": g.bones, "units_per_metre": round(g.size), "only_turns": g.turns, "not_bones_here": g.unknown}); n[0].clone() }
        "set" => { let g = part()?; let (_, x) = bone(&own, a.str("bone")?)?; let mut m = which(&b)?; let l = a.list("points"); if l.is_empty() { return Err("\"points\" is needed: a list of [picture, [x, y, z]].".into()); } for p in l { let at = p.get(0).and_then(Value::as_f64).ok_or("Each point is [picture, [x, y, z]].")? as f32; if !(0.0..=m.frames as f32).contains(&at) { return Err(format!("{} has pictures 0 to {}.", m.name, m.frames)); } let v = vec3(p.get(1).ok_or("Each point is [picture, [x, y, z]].")?)?; for k in 0..3 { m.set(x, g, k, at, v[k]); } } let old = m.name.clone(); motion::put(&mut b, Some(&old), Some(&m))?; old }
        "clear" => { let g = part()?; let (_, x) = bone(&own, a.str("bone")?)?; let mut m = which(&b)?; if a.has("at") { for k in 0..3 { m.unset(&x.name, g, k, a.num("at", 0.)); } } else if let Some(t) = m.tracks.iter_mut().find(|t| t.bone == x.name) { t.curves[g] = None; } let old = m.name.clone(); motion::put(&mut b, Some(&old), Some(&m))?; old }
        "copy" | "rename" => { let mut m = which(&b)?; let old = m.name.clone(); m.name = a.str("new_name")?.into(); if names.contains(&m.name) { return Err(format!("There's a movement {} already.", m.name)); } motion::put(&mut b, (what == "rename").then_some(old.as_str()), Some(&m))?; m.name }
        "delete" => { let m = which(&b)?; motion::put(&mut b, Some(&m.name), None)?; let mut o = back(d, h, b.bytes, &format!("delete movement {}", m.name))?; o["deleted"] = json!(m.name); return Ok(o.into()); }
        _ => { let mut m = which(&b)?; match what { "length" => m.stretch(a.count("length", 0).clamp(1, 36000) as u16), "cut" => m.cut(a.count("from", 0) as u16, a.count("until", m.frames as usize) as u16), "backwards" => m.turn_round(), "loop" => m.repeats = a.on("on", true), _ => return Err(format!("There's no \"{what}\".")) } let old = m.name.clone(); motion::put(&mut b, Some(&old), Some(&m))?; old }
    };
    let now = short(&motion::read(&b, &name)?); let mut o = back(d, h, b.bytes, &format!("{what} movement {name}"))?; o["movement"] = now; if let (Some(o), Some(s)) = (o.as_object_mut(), said.as_object()) { o.extend(s.clone()); } Ok(o.into())
}
fn skeleton(d: &mut Desk, a: A) -> Res<Out> {
    let (h, raw) = find(d, a)?; let mut b = Brres::parse(&raw)?; let model = motions::main_model(&b)?; let own = motions::bones(&b, Some(&model))?;
    let show = |l: &[Bone], i: usize| { let x = &l[i]; json!({"bone": x.name, "parent": x.parent.map(|p| l[p].name.clone()), "size": xyz(x.scale), "turn": xyz(x.rot), "place": xyz(x.trans)}) };
    let Some(n) = a.text("bone") else { return Ok(json!({"inside": label(&h), "model": model, "bones": (0..own.len()).map(|i| show(&own, i)).collect::<Vec<_>>()}).into()) };
    let (i, x) = bone(&own, n)?; let (Some(s), Some(r), Some(t)) = (a.vec("size")?.or(Some(x.scale)), a.vec("turn")?.or(Some(x.rot)), a.vec("place")?.or(Some(x.trans))) else { unreachable!() }; if [s, r, t] == [x.scale, x.rot, x.trans] { return Ok(show(&own, i).into()); }
    motions::sit(&mut b, &model, &x.name, [s, r, t], a.on("body_stays", true))?; let now = motions::bones(&b, Some(&model))?; let say = show(&now, i); let mut o = back(d, h, b.bytes, &format!("bone {}", x.name))?; o["now"] = say; Ok(o.into())
}
