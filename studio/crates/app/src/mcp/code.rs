//! Mods in Rust for assistants: write, build, swap into the running game, and see what they say.
use std::sync::Arc;

use mkw_modkit::{Command, Layout, Message, project, toolchain};
use serde_json::{Value, json};

use super::{A, Desk, Out, Res, Tool};
use crate::code::{self, compile};

pub const TOOLS: &[Tool] = &[
    Tool { name: "code_mods", about: "Mods written in Rust that run inside the game: new rules, objects, items, screens, anything. Lists them and whether Rust is on this computer, makes new ones, and chooses which go into test races (play_start) and into the open distribution. Read guide and api before writing one. Only needed for things the other tools can't do.",
        args: &[("new", "string", "Makes one with this name, like moon-gravity"), ("template", "string", "For new; see templates in the answer"), ("tests", "texts", "Exactly these are in test races from now on"), ("distribution", "texts", "Exactly these are in the open distribution"), ("guide", "boolean", "How mods work and what happens when one fails"), ("api", "boolean", "Every function and event"), ("find", "string", "With guide or api: only lines with this")], reads: false, run: mods },
    Tool { name: "code_file", about: "Reads or writes a file of a mod in Rust. Without text or change: its text and the mod's files.", args: &[("mod", "string!", "Its name"), ("file", "string", "src/lib.rs if left out"), ("text", "string", "The whole new text"), ("from", "string", "Copies this file of the computer there instead, such as a PNG to pictures/coin.png, which the code calls picture!(\"coin\")"), ("change", "objects", "List of {old, new}: each old stands there exactly once")], reads: false, run: file },
    Tool { name: "code_build", about: "Compiles mods and gives the compiler's messages. When a game started with mods is running, it gets the new code at once and goes on with it.", args: &[("mods", "texts", "The ones in test races and the distribution if left out")], reads: false, run: build },
    Tool { name: "code_game", about: "The mods in the running game: what they logged since the last call, which ones failed, and why with file and line. What watch! shows and what tune! numbers there are is in the answer too. Can also turn those, hold the game still, step, slow it down, put racers somewhere and hand out items.",
        args: &[("freeze", "boolean", ""), ("step", "integer", "Runs so many frames, then holds still"), ("slow", "integer", "Waits so many sixtieths of a second more each frame, 0 is full speed"), ("place", "object", "{racer, at: [x, y, z]}"), ("item", "object", "{racer, item (name or number in the game), count}"), ("tune", "object", "{NAME: value}: turns numbers the mods declared with tune!, at once and without building. Colours as \"RRGGBBAA\", items and sounds by name"), ("keep", "boolean", "Writes every turned number into the source"), ("wait", "number", "Seconds before looking")], reads: false, run: game },
    Tool { name: "code_test", about: "Drives the running game by a list of steps and reports which passed, with every racer's state, the log and any crash. Start the game with play_start first. Steps, each {do: ...}: until {when, seconds} waits for something, expect {when} checks it now, wait {seconds}, checkpoint {racer, checkpoint}, place {racer, at}, lap {racer, lap}, laps {count}, item {racer (all if left out), kind (name or number), count}, tune {name, value}, effect {racer, effect}, hold / release {button: A, B, L, R, Z, Start, Up, Down, Left, Right}, stick {x, y}, freeze {on}, frames {count}, slow {by}. when is \"race\" or one of {time: s}, {checkpoint: {racer, checkpoint}}, {lap: {racer, lap}}, {finished: {racer}}, {item: {racer, kind}}, {hit: {racer}}, {boosting: {racer}}, {airborne: {racer}}, {place: {racer, place}}, {near: {racer, at, within}}, {faster: {racer, than}}, {logged: text}, {watch: {name, is}} for what a watch! shows, {not: when}, {all: [when]}, {any: [when]}. Racer 0 is the player.",
        args: &[("steps", "objects", "The steps; the mod's own test.json if left out"), ("mod", "string", "Whose test.json; with steps, they are saved there")], reads: false, run: test },
];
fn test(d: &mut Desk, a: A) -> Res<Out> {
    let f = a.text("mod").map(|m| known(d, vec![m])).transpose()?.map(|m| code::folder(&d.set.library).join(&m[0]).join(code::DRIVE)); let t = match (a.get("steps"), &f) { (Some(s), _) => serde_json::to_string_pretty(s).map_err(|e| e.to_string())?, (None, Some(f)) => std::fs::read_to_string(f).map_err(|_| "This mod has no test drive yet. Give steps.")?, _ => return Err("Give steps, or a mod that has a test drive.".into()) };
    let l = code::steps(&t)?; if a.has("steps") && let Some(f) = &f { crate::vfs::write_safely(f, t.as_bytes())?; } let g = d.drive.as_mut().filter(|g| g.running()).ok_or("No game is running. Use play_start.")?;
    let mut r = mkw_modkit::test::Run::new(l); let t = std::time::Instant::now(); loop { if let Some(r) = g.code_drive(&mut r, t.elapsed().as_secs_f64())? { return Ok(serde_json::to_value(&r).map_err(|e| e.to_string())?.into()); } if t.elapsed().as_secs() > 280 { return Err(format!("Still at step {} after 280 seconds.", r.step() + 1)); } std::thread::sleep(std::time::Duration::from_millis(30)); }
}
fn told(l: &[Message]) -> Value { l.iter().map(|m| json!({"level": m.level, "file": m.file, "line": m.line, "message": m.rendered.trim()})).collect() }
fn lines(s: &str, a: A) -> String { match a.text("find") { Some(f) => { let f = f.to_lowercase(); s.lines().filter(|l| l.to_lowercase().contains(&f)).collect::<Vec<_>>().join("\n") } None => s.into() } }
fn known(d: &Desk, l: Vec<&str>) -> Res<Vec<String>> { let all = project::list(&code::folder(&d.set.library)); l.into_iter().map(|n| if all.iter().any(|a| a == n) { Ok(n.to_owned()) } else { Err(format!("There's no mod \"{n}\". There are: {}.", all.join(", "))) }).collect() }
fn names(d: &Desk) -> Vec<String> { let mut l = d.set.play.code.clone(); for n in d.dist.iter().flat_map(|x| &x.1.code_mods) { if !l.contains(n) { l.push(n.clone()); } } l }
fn mods(d: &mut Desk, a: A) -> Res<Out> {
    if a.on("guide", false) { return Ok(lines(code::GUIDE, a).into()); } if a.on("api", false) { return Ok(lines(&mkw_modkit::api_list(), a).into()); } let dir = code::folder(&d.set.library); let mut new = None;
    if let Some(n) = a.text("new") { let f = project::create(&dir, n, a.text("template").unwrap_or(project::TEMPLATES[0].0))?; d.set.play.code.push(n.into()); d.set.save()?; new = Some(f); }
    if a.has("tests") { d.set.play.code = known(d, a.words("tests"))?; d.set.save()?; } if a.has("distribution") { let l = known(d, a.words("distribution"))?; let (p, x) = d.dist.as_mut().ok_or("No distribution is open.")?; x.code_mods = l; x.save(p)?; }
    let rust = match toolchain::find() { Ok(t) => json!(t.version), Err(m) => json!({"missing": m.message, "get_it_with": m.command, "note": "Tell the person; don't install it without asking."}) };
    Ok(json!({"mods": project::list(&dir), "folder": dir, "made": new, "in_test_races": d.set.play.code, "in_the_distribution": d.dist.as_ref().map(|x| &x.1.code_mods), "rust": rust, "templates": project::TEMPLATES.iter().map(|t| json!({"name": t.0, "about": t.1})).collect::<Vec<_>>()}).into())
}
fn file(d: &mut Desk, a: A) -> Res<Out> {
    let m = known(d, vec![a.str("mod")?])?.remove(0); let home = code::folder(&d.set.library).join(&m); let n = a.text("file").unwrap_or("src/lib.rs"); let at = std::path::Path::new(n); if at.components().any(|c| !matches!(c, std::path::Component::Normal(_))) { return Err("\"file\" is a place inside the mod, like src/lib.rs.".into()); } let f = home.join(at);
    if let Some(from) = a.text("from") { if let Some(p) = f.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; } std::fs::copy(from, &f).map_err(|e| format!("{from}: {e}"))?; return Ok(json!({"written": f, "next": "code_build"}).into()); }
    let now = std::fs::read_to_string(&f).map(|s| s.replace("\r\n", "\n")); let mut t = match a.text("text") { Some(t) => t.to_owned(), None => now.as_ref().map_err(|e| format!("{n}: {e}"))?.clone() };
    for c in a.list("change") { let c = A(c); let old = c.str("old")?; let k = t.matches(old).count(); if k != 1 { return Err(format!("This stands there {k} times, not once: {old}")); } t = t.replacen(old, c.get("new").and_then(Value::as_str).unwrap_or(""), 1); }
    if now.ok().as_ref() == Some(&t) { return Ok(json!({"text": t, "files": code::files(&home).iter().filter_map(|f| f.strip_prefix(&home).ok()).map(|f| f.to_string_lossy().replace('\\', "/")).collect::<Vec<_>>(), "pictures": project::pictures(&code::folder(&d.set.library), &m).iter().map(|p| p.0.clone()).collect::<Vec<_>>()}).into()); }
    if let Some(p) = f.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; } crate::vfs::write_safely(&f, t.as_bytes())?; Ok(json!({"written": f, "next": "code_build"}).into())
}
fn build(d: &mut Desk, a: A) -> Res<Out> {
    let l = if a.has("mods") { known(d, a.words("mods"))? } else { names(d) }; if l.is_empty() { return Err("No mod is chosen. Give mods, or choose some with code_mods.".into()); } let at = d.drive.as_ref().filter(|g| g.running()).and_then(|g| g.code.as_ref()).map(|c| c.built.layout);
    match compile(&code::folder(&d.set.library), &l, at.unwrap_or(Layout::default())) {
        Ok(b) => { let say = told(&b.warnings); let b = Arc::new(b); let t = std::time::Instant::now(); let game = if at.is_some() { d.drive.as_mut().unwrap().code_swap(b)?; json!({"has_it_after_ms": t.elapsed().as_millis() as u64}) } else { json!("not running with mods; play_start starts it") }; Ok(json!({"built": l, "messages": say, "game": game}).into()) }
        Err(t) => Ok(json!({"failed": t.text, "messages": told(&t.messages)}).into()) }
}
fn game(d: &mut Desk, a: A) -> Res<Out> {
    let g = d.drive.as_mut().filter(|g| g.running()).ok_or("No game is running. Use play_start.")?; let mut did = vec![]; let mut ask = |g: &mut crate::drive::Drive, n: &str, c: Command| -> Res<()> { if g.code_ask(c)? { did.push(n.to_owned()); Ok(()) } else { Err(format!("The game couldn't do this: {n}.")) } };
    if let Some(v) = a.get("place") { let v = A(v); ask(g, "place", Command::Place { racer: v.count("racer", 0) as u32, at: v.vec("at")?.ok_or("\"at\" is missing.")?.into() })?; }
    if let Some(v) = a.get("item") { let v = A(v); ask(g, "item", Command::Item { racer: v.count("racer", 0) as u32, kind: match v.get("item") { Some(Value::String(s)) => mkw_modkit::names::number("Item", s).ok_or_else(|| format!("There's no item called {s}."))?, _ => v.count("item", 0) as u32 }, count: v.count("count", 1) as u32 })?; }
    if a.has("slow") { ask(g, "slow", Command::Slow(a.count("slow", 0) as u32))?; } if a.has("freeze") { ask(g, "freeze", Command::Freeze(a.on("freeze", true)))?; } if a.has("step") { ask(g, "step", Command::Step(a.count("step", 1) as u32))?; }
    if let Some(Value::Object(l)) = a.get("tune") { for (n, v) in l { g.code_tune(n, v)?; did.push(format!("{n} = {v}")); } }
    std::thread::sleep(std::time::Duration::from_secs_f32(a.num("wait", 0.).clamp(0., 50.))); g.code_look(); let c = g.code.as_mut().ok_or("This game was started without mods in Rust. Choose some with code_mods, then play_start.")?;
    if a.on("keep", false) { for (t, b) in c.dials.iter().filter(|x| x.1 != x.0.start) { code::keep_tune(&code::folder(&d.set.library), t, *b)?; did.push(format!("{} = {} in the source", t.name, t.code(*b))); } }
    let dials: Vec<_> = c.dials.iter().map(|(t, b)| json!({"mod": t.owner, "name": t.name, "about": t.about, "now": t.code(*b), "starts_with": t.code(t.start), "range": t.range.map(|r| [t.code(r.0), t.code(r.1)])})).collect();
    Ok(json!({"did": did, "status": c.status, "log": std::mem::take(&mut c.log), "crash": c.crash, "watch": c.watches.iter().cloned().collect::<std::collections::BTreeMap<_, _>>(), "tune": dials}).into())
}
