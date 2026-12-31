//! Everything the studio can do, for assistants: a server for the Model Context Protocol over standard input and output (`mkw-studio --mcp`).
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use glam::Vec3;
use mkw_models::render::Renderer;
use serde_json::{Map, Value, json};

use crate::{course::{Course, set_common}, dist::Dist, drive::Drive, menus::Menu, settings::Settings};

pub mod data;
mod game;
mod ghosts;
mod own;
mod build;
mod code;
pub use shape::load as load_picture;
mod modcups;
mod mods;
mod motions;
mod play;
mod shape;
mod track;
pub type Res<T> = Result<T, String>;

/// What the server keeps in mind between two calls.
pub struct Desk {
    pub set: Settings, pub c: Option<Course>, pub gpu: Option<Renderer>, pub parts: Option<HashMap<String, PathBuf>>, pub dist: Option<(PathBuf, Dist)>,
    pub menu: Option<Menu>, pub menu_undo: Vec<game::Change>, pub drive: Option<Drive>, pub built: Option<(PathBuf, Dist)>, /** A finished mod whose cups are being changed. */ pub pack: Option<crate::modcups::Mod>, pub playing: Option<Course>, /** The track wasn't chosen here but in the game's menus, where the next race can be on another. */ pub guessed: bool, token: Option<Value>,
    /// Files of the distribution as they were before the present call changed them.
    pub kept: Files, /** A piece copied out of a track. */ pub held: Option<crate::shape::Held>, /** The running game can be sent to any menu. */ pub live: bool, pub dist_undo: Vec<Before>, pub dist_redo: Vec<Before>,
}
pub type Files = Vec<(PathBuf, Option<Vec<u8>>)>;
/// A distribution before a change.
pub struct Before { pub what: String, pub at: PathBuf, pub dist: Dist, pub files: Files }
/// An answer: facts, and pictures to look at.
#[derive(Default)]
pub struct Out { pub say: Value, pub pics: Vec<image::RgbImage> }
impl From<Value> for Out { fn from(say: Value) -> Self { Self { say, pics: vec![] } } }
impl From<String> for Out { fn from(s: String) -> Self { Self { say: s.into(), pics: vec![] } } }
impl From<&str> for Out { fn from(s: &str) -> Self { s.to_owned().into() } }
pub fn pic(say: Value, i: image::RgbImage) -> Res<Out> { Ok(Out { say, pics: vec![i] }) }
pub fn rgb(i: image::RgbaImage) -> image::RgbImage { image::DynamicImage::ImageRgba8(i).to_rgb8() }
/// A picture with holes, on a chequered ground so that the holes show.
pub fn seen(i: &mkw_models::tex::Image) -> image::RgbImage {
    let k = (256 / i.w.max(i.h).max(1)).clamp(1, 8);
    image::RgbImage::from_fn((i.w * k).max(1), (i.h * k).max(1), |x, y| { let at = ((y / k * i.w + x / k) * 4) as usize; let g = if (x / 8 + y / 8) % 2 == 0 { 90. } else { 130. }; let Some(p) = i.rgba.get(at..at + 4) else { return image::Rgb([0; 3]) }; let a = p[3] as f32 / 255.; image::Rgb([0, 1, 2].map(|c| (p[c] as f32 * a + g * (1. - a)) as u8)) })
}

/// The arguments of a call.
#[derive(Clone, Copy)]
pub struct A<'a>(pub &'a Value);
impl<'a> A<'a> {
    pub fn get(self, k: &str) -> Option<&'a Value> { self.0.get(k).filter(|v| !v.is_null()) }
    pub fn has(self, k: &str) -> bool { self.get(k).is_some() }
    pub fn text(self, k: &str) -> Option<&'a str> { self.get(k)?.as_str() }
    pub fn str(self, k: &str) -> Res<&'a str> { self.text(k).ok_or_else(|| format!("\"{k}\" is needed, as a text.")) }
    pub fn num(self, k: &str, or: f32) -> f32 { self.get(k).and_then(Value::as_f64).map_or(or, |v| v as f32) }
    pub fn int(self, k: &str) -> Option<i64> { let v = self.get(k)?; v.as_i64().or_else(|| v.as_f64().map(|f| f.round() as i64)) }
    pub fn count(self, k: &str, or: usize) -> usize { self.int(k).map_or(or, |v| v.max(0) as usize) }
    pub fn on(self, k: &str, or: bool) -> bool { self.get(k).and_then(Value::as_bool).unwrap_or(or) }
    pub fn vec(self, k: &str) -> Res<Option<Vec3>> { self.get(k).map(vec3).transpose() }
    pub fn list(self, k: &str) -> &'a [Value] { self.get(k).and_then(Value::as_array).map_or(&[], Vec::as_slice) }
    pub fn words(self, k: &str) -> Vec<&'a str> { match self.get(k) { Some(Value::String(s)) => vec![s], Some(Value::Array(l)) => l.iter().filter_map(Value::as_str).collect(), _ => vec![] } }
    pub fn path(self, k: &str) -> Res<PathBuf> { let p = PathBuf::from(self.str(k)?); if p.is_absolute() { Ok(p) } else { Err(format!("\"{k}\" must be a full path, like C:\\folder\\file.")) } }
    pub fn colour(self, k: &str) -> Res<Option<[u8; 3]>> { self.get(k).map(colour).transpose() }
    /// The whole object read into one of the studio's own types.
    pub fn of<T: serde::de::DeserializeOwned>(self, k: &str) -> Res<Option<T>> { self.get(k).map(|v| serde_json::from_value(v.clone()).map_err(|e| format!("\"{k}\": {e}"))).transpose() }
}
pub fn vec3(v: &Value) -> Res<Vec3> {
    let l: Vec<f32> = match v { Value::Array(l) => l.iter().filter_map(Value::as_f64).map(|x| x as f32).collect(), Value::Number(n) => vec![n.as_f64().unwrap_or(0.) as f32; 3], _ => vec![] };
    match l[..] { [x, y, z] if l.iter().all(|v| v.is_finite()) => Ok(Vec3::new(x, y, z)), _ => Err(format!("{v} should be three numbers, [x, y, z].")) }
}
pub fn colour(v: &Value) -> Res<[u8; 3]> {
    if let Some(s) = v.as_str() && let Ok(n) = u32::from_str_radix(s.trim_start_matches('#'), 16) && s.trim_start_matches('#').len() == 6 { return Ok([(n >> 16) as u8, (n >> 8) as u8, n as u8]); }
    let l: Vec<u8> = v.as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x.clamp(0., 255.) as u8).collect();
    <[u8; 3]>::try_from(&l[..l.len().min(3)]).map_err(|_| format!("{v} should be a colour, like \"#ff8800\" or [255, 136, 0]."))
}
pub fn hex(c: &[u8]) -> String { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }
/// Numbers without endless digits.
pub fn round(v: f32) -> Value { if v == v.round() && v.abs() < 1e9 { json!(v as i64) } else { json!((v as f64 * 1000.).round() / 1000.) } }
pub fn place(v: impl Into<[f32; 3]>) -> Value { Value::Array(v.into().iter().map(|x| if x.abs() > 100. { round(x.round()) } else { round(*x) }).collect()) }
/// The part of a list that was asked for.
pub fn part<T>(l: Vec<T>, a: A, most: usize) -> (Vec<T>, Value) { let (all, from, n) = (l.len(), a.count("from", 0), a.count("count", most).max(1)); let l: Vec<T> = l.into_iter().skip(from).take(n).collect(); let end = from + l.len(); (l, if end < all { json!({"found": all, "next_from": end}) } else { json!({"found": all}) }) }
/// True if every word of the search is somewhere in the text.
pub fn fits(find: Option<&str>, text: &str) -> bool { let t = text.to_lowercase(); find.is_none_or(|f| f.to_lowercase().split_whitespace().all(|w| t.contains(w))) }

pub struct Tool { pub name: &'static str, pub about: &'static str, /** Name, kind and help. A kind that ends in ! is needed. */ pub args: &'static [(&'static str, &'static str, &'static str)], pub reads: bool, pub run: fn(&mut Desk, A) -> Res<Out> }
fn all() -> impl Iterator<Item = &'static Tool> { track::TOOLS.iter().chain(data::TOOLS).chain(shape::TOOLS).chain(game::TOOLS).chain(mods::TOOLS).chain(motions::TOOLS).chain(play::TOOLS).chain(ghosts::TOOLS).chain(modcups::TOOLS).chain(own::TOOLS).chain(build::TOOLS).chain(code::TOOLS) }
fn schema(t: &Tool) -> Value {
    let mut p = Map::new(); let mut need = vec![];
    for (n, k, h) in t.args {
        if k.ends_with('!') { need.push(*n); }
        let mut v = match k.trim_end_matches('!') {
            "vec" => json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}), "vecs" => json!({"type": "array", "items": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}}),
            "texts" => json!({"type": "array", "items": {"type": "string"}}), "numbers_" => json!({"type": "array", "items": {"type": "number"}}), "numbers" | "integers" => json!({"type": "array", "items": {"type": "integer"}}), "objects" => json!({"type": "array", "items": {"type": "object"}}), "any" => json!({}), "list" => json!({"type": "array", "items": {}}),
            k if k.contains('|') => json!({"type": "string", "enum": k.split('|').collect::<Vec<_>>()}), k => json!({"type": k}),
        };
        v["description"] = (*h).into(); p.insert((*n).into(), v);
    }
    json!({"type": "object", "properties": p, "required": need, "additionalProperties": false})
}
const HOW: &str = "Mario Kart Wii Studio: make tracks from nothing, change every part of them and of the game, build distributions, and test it all in the real game on a hidden screen.
Start with `status`. If the game's folder isn't set, use `setup`.
A track from nothing: `track_new` with a plan (points of the road) or a 3D model; look at it with `track_look`; change it with `shape_*`, `object_*`, `data_*`, `look_*`; ask `track_check` what is wrong; `track_save`; then `play_start` and `play_test` drive it in the real game and say where karts fall, get stuck or finish.
Changes to the game itself (menus, texts, songs, sounds, rules, characters, videos) go into a distribution: `dist_open` one first. The game's own files are never touched. `dist_build` makes it playable.
Units: 100 are about one metre, a road is 1,500 to 3,000 wide, a lap 120,000 to 250,000 long. Y is up. Turns are degrees. A turn of [0, 0, 0] looks along +Z, [0, 90, 0] along +X. Every change can be taken back: `track_undo` for the track, `dist_undo` for the distribution.
`guide` explains everything in plain words: how laps are counted, what each object and surface does, why tracks break.
Look at the pictures you get before you call something finished.";

impl Desk {
    fn new() -> Self {
        let set = Settings::load(); mkw_formats::archive::set_originals(set.original_folders()); set_common(&set.files());
        let dist = set.dist.as_ref().and_then(|p| Some((p.clone(), Dist::load(p).ok()?)));
        Self { set, c: None, gpu: None, parts: None, dist, menu: None, menu_undo: vec![], drive: None, built: None, pack: None, playing: None, guessed: false, token: None, kept: vec![], held: None, live: false, dist_undo: vec![], dist_redo: vec![] }
    }
    pub fn course(&mut self) -> Res<&mut Course> { self.c.as_mut().ok_or_else(|| "No track is open. Use track_open or track_new first.".into()) }
    pub fn gpu(&mut self) -> Res<&mut Renderer> { if self.gpu.is_none() { self.gpu = Some(Renderer::headless()?); } Ok(self.gpu.as_mut().unwrap()) }
    /// Where every loose file of the game's tracks is.
    pub fn parts(&mut self) -> &HashMap<String, PathBuf> { if self.parts.is_none() { self.parts = Some(crate::course::scan_parts(&self.set.files())); } self.parts.as_ref().unwrap() }
    /// Tells the other side that a long job is going on.
    pub fn tell(&self, done: f32, what: &str) { if let Some(t) = &self.token { send(&json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": {"progressToken": t, "progress": done, "total": 1, "message": what}})); } }
    pub fn game_ready(&self) -> Res<()> { if self.set.game_ok() { Ok(()) } else { Err("The game's folder isn't set. Use setup with the folder of the extracted game: the one that holds \"files\" and \"sys\".".into()) } }
}
fn send(v: &Value) { let mut o = std::io::stdout().lock(); _ = writeln!(o, "{v}"); _ = o.flush(); }
pub fn base64(b: &[u8]) -> String {
    const L: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; [0, 1, 2, 3].map(|i| if i <= c.len() { L[(n >> (18 - i * 6) & 63) as usize] as char } else { '=' }) }).collect()
}
fn answer(o: Out) -> Value {
    let say = match o.say { Value::String(s) => s, v => v.to_string() };
    let mut l = if say.is_empty() || say == "null" { vec![] } else { vec![json!({"type": "text", "text": say})] };
    for i in o.pics { let mut b = vec![]; if image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 86).encode_image(&i).is_ok() { l.push(json!({"type": "image", "data": base64(&b), "mimeType": "image/jpeg"})); } }
    json!({"content": l})
}
fn call(d: &mut Desk, p: &Value) -> Result<Value, (i32, String)> {
    let name = p["name"].as_str().unwrap_or(""); let t = all().find(|t| t.name == name).ok_or((-32602, format!("There's no tool called {name}.")))?;
    let none = json!({}); let args = p.get("arguments").filter(|a| a.is_object()).unwrap_or(&none); d.token = p["_meta"].get("progressToken").cloned();
    let wrong = args.as_object().unwrap().keys().find(|k| !t.args.iter().any(|a| a.0 == *k)).map(|k| format!("{name} has no \"{k}\". It takes: {}.", t.args.iter().map(|a| a.0).collect::<Vec<_>>().join(", ")))
        .or_else(|| t.args.iter().find(|a| a.1.ends_with('!') && args.get(a.0).is_none_or(Value::is_null)).map(|a| format!("{name} needs \"{}\": {}", a.0, a.2)));
    crate::kinds::know(d.c.as_ref().map(|c| &c.doc.files)); d.kept.clear(); let before = d.dist.as_ref().filter(|_| !t.reads && !["dist_undo", "dist_open", "mod_open", "modcups_dist"].contains(&name)).map(|x| (x.0.clone(), Dist::load(&x.0).unwrap_or_else(|_| x.1.clone())));
    let r = match wrong { Some(w) => Err(w), None => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (t.run)(d, A(args)))).unwrap_or_else(|e| { d.gpu = None; let e = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_owned())).unwrap_or_default(); Err(format!("That went wrong inside the studio, which is a fault of the studio and not yours: {e}")) }) };
    let files = std::mem::take(&mut d.kept);
    if let Some((at, dist)) = before && d.dist.as_ref().is_some_and(|x| x.0 == at && (x.1 != dist || !files.is_empty())) {
        d.dist_redo.clear(); d.dist_undo.push(Before { what: name.into(), at, dist, files });
        // menus are large, so old steps go before the memory does
        let size = |b: &Before| b.files.iter().filter_map(|f| f.1.as_ref().map(Vec::len)).sum::<usize>();
        while d.dist_undo.len() > 1 && (d.dist_undo.len() > 60 || d.dist_undo.iter().map(size).sum::<usize>() > 400 << 20) { d.dist_undo.remove(0); }
    }
    Ok(match r { Ok(o) => answer(o), Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}) })
}
fn handle(d: &mut Desk, m: &Value) -> Result<Value, (i32, String)> {
    let p = &m["params"];
    Ok(match m["method"].as_str().unwrap_or("") {
        "initialize" => { let v = p["protocolVersion"].as_str().filter(|v| ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"].contains(v)).unwrap_or("2025-06-18"); json!({"protocolVersion": v, "capabilities": {"tools": {}, "resources": {}}, "serverInfo": {"name": "mkw-studio", "title": "Mario Kart Wii Studio", "version": env!("CARGO_PKG_VERSION")}, "instructions": HOW}) }
        "ping" => json!({}),
        "tools/list" => json!({"tools": all().map(|t| json!({"name": t.name, "description": t.about, "inputSchema": schema(t), "annotations": {"readOnlyHint": t.reads, "destructiveHint": false, "openWorldHint": false}})).collect::<Vec<_>>()}),
        "tools/call" => call(d, p)?,
        "resources/list" => json!({"resources": crate::guide::articles().iter().take(crate::guide::written().len()).enumerate().map(|(i, a)| json!({"uri": format!("guide://{i}"), "name": a.title, "description": a.kind(), "mimeType": "text/markdown"})).collect::<Vec<_>>()}),
        "resources/templates/list" => json!({"resourceTemplates": []}),
        "resources/read" => { let u = p["uri"].as_str().unwrap_or(""); let l = crate::guide::articles(); let x = u.strip_prefix("guide://").and_then(|n| l.get(n.parse::<usize>().ok()?)).ok_or((-32002, format!("There's no page {u}.")))?; json!({"contents": [{"uri": u, "mimeType": "text/markdown", "text": format!("# {}\n{}", x.title, x.body)}]}) }
        x => return Err((-32601, format!("There's no method {x}."))),
    })
}
/// `--mcp`: answers until the other side closes the line. `--mcp-call <tool> [arguments]` runs one tool and prints its answer.
pub fn from_command_line(a: &[PathBuf]) -> bool {
    if a.first().is_some_and(|f| f == Path::new("--mcp-call")) {
        let w = |i: usize| a.get(i).map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        let r = call(&mut Desk::new(), &json!({"name": w(1), "arguments": serde_json::from_str::<Value>(&w(2)).unwrap_or(json!({}))})); println!("{}", r.map_or_else(|e| e.1, |v| v.to_string())); return true;
    }
    if a.first().is_none_or(|f| f != Path::new("--mcp")) { return false; }
    let mut d = Desk::new();
    for l in std::io::stdin().lock().lines() {
        let Ok(l) = l else { break }; if l.trim().is_empty() { continue; }
        let m: Value = match serde_json::from_str(&l) { Ok(m) => m, Err(e) => { send(&json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}})); continue; } };
        // several at once, and notes that want no answer
        let one = |d: &mut Desk, m: &Value| -> Option<Value> { let id = m.get("id")?.clone(); m.get("method")?; Some(match handle(d, m) { Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}), Err((c, e)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": c, "message": e}}) }) };
        if let Some(l) = m.as_array() { let r: Vec<Value> = l.iter().filter_map(|m| one(&mut d, m)).collect(); if !r.is_empty() { send(&Value::Array(r)); } } else if let Some(r) = one(&mut d, &m) { send(&r); }
    }
    // the line is closed: a game that still runs goes with it
    d.drive = None; if let Some(b) = d.built.take() { play::back_to_normal(&d.set, &b); }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_tool_is_described() {
        let mut seen = std::collections::HashSet::new();
        for t in all() { assert!(seen.insert(t.name), "{} twice", t.name); assert!(t.about.len() > 20, "{}", t.name); assert!(t.name.len() < 40); let s = schema(t); for (_, v) in s["properties"].as_object().unwrap() { if let Some(k) = v["type"].as_str() { assert!(["string", "number", "integer", "boolean", "object", "array"].contains(&k), "{}: {k}", t.name); } } }
        assert_eq!(base64(b"any carnal pleas"), "YW55IGNhcm5hbCBwbGVhcw=="); assert_eq!(colour(&json!("#ff8800")).unwrap(), [255, 136, 0]);
    }
}
