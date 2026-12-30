//! Time trial ghosts for assistants: reading, comparing and changing them, and putting them into a distribution.
use std::path::{Path, PathBuf};

use mkw_formats::ghost::{Frame, Ghost, clock, from_clock};
use serde_json::{Value, json};

use super::{A, Desk, Out, Res, Tool, fits, game, place, round};
use crate::{ghosts::{self, ROWS, Row, TRICKS, frame_at, second}, play::{CHARACTERS, SLOTS, VEHICLES}};

pub const TOOLS: &[Tool] = &[
    Tool { name: "ghost_list", about: "Time trial ghosts (.rkg): the person's own runs and the 64 that come with the game.", args: &[("find", "string", "Words in the name")], reads: true, run: list },
    Tool { name: "ghost_look", about: "One ghost: who drove, the times, and every button. Time 0 is the start signal, buttons begin 4 seconds before. With other, how two ghosts differ.", args: &[("file", "string!", "A .rkg file, or the name of one from ghost_list"), ("other", "string", "Another ghost to compare with"), ("from", "number", "Buttons from this second"), ("to", "number", "Buttons until this second")], reads: true, run: look },
    Tool { name: "ghost_change", about: "Changes a ghost's times, driver, name or buttons and saves it as a new file, or makes one from nothing without file. See it drive with play_start, way watch.",
        args: &[("file", "string", "The ghost to start from; without it an empty one"), ("save_to", "string!", "A .rkg file. The game's own files are never written over"), ("laps", "texts", "Lap times like 0:31.234"), ("character", "string", ""), ("vehicle", "string", ""), ("mii", "string", "The Mii's name, 10 letters at most"), ("date", "string", "Like 2026-12-30"), ("course", "string", "The game's course it belongs to"), ("auto_drift", "boolean", ""),
            ("edits", "objects", "One after another: {row: Gas|Brake|Drift|Item|Steering|Lean|Tricks, from, to, value, slide_to} in seconds; value 1 or 0 for buttons, -7 (left, back) to 7 for Steering and Lean, None|Up|Down|Left|Right for Tricks | {cut: [from, to]} | {wait: at, seconds} | {smooth: [from, to]}")], reads: false, run: change },
    Tool { name: "ghost_put", about: "Puts a ghost into the open distribution in place of one of the game's own, which people race against in time trials.", args: &[("file", "string!", "The ghost"), ("course", "string", "For which course of the game; its own if left out"), ("which", "normal|expert", "normal if left out")], reads: false, run: put },
];
/// A ghost by path or by its name on the shelf.
pub fn find(d: &Desk, n: &str) -> Res<(PathBuf, Ghost)> {
    let p = PathBuf::from(n); if p.is_absolute() { let g = ghosts::read(&p)?; return Ok((p, g)); }
    let l = ghosts::shelf(&d.set.library, &d.set.files()); let hit = |c: &ghosts::Card| c.title.eq_ignore_ascii_case(n) || c.path.file_stem().is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(n)); let c = l.iter().find(|c| hit(c)).ok_or_else(|| format!("There's no ghost \"{n}\". See ghost_list."))?; Ok((c.path.clone(), ghosts::read(&c.path)?))
}
fn who(c: u32, v: u32) -> String { format!("{}, {}", CHARACTERS.get(c as usize).map_or("?", |c| c.0), VEHICLES.get(v as usize).copied().unwrap_or("?")) }
pub fn index(l: &[&str], n: &str, what: &str) -> Res<u32> { l.iter().position(|x| x.eq_ignore_ascii_case(n)).map(|i| i as u32).ok_or_else(|| format!("There's no {what} \"{n}\". There are: {}.", l.join(", "))) }
fn list(d: &mut Desk, a: A) -> Res<Out> { let l = ghosts::shelf(&d.set.library, &d.set.files()); Ok(Value::Array(l.iter().filter(|c| fits(a.text("find"), &c.title)).map(|c| json!({"name": if c.group == 0 { c.title.clone() } else { c.path.file_stem().unwrap_or_default().to_string_lossy().into_owned() }, "for": SLOTS.get(c.course as usize).map(|s| s.0), "kind": (["own", "game, normal", "game, expert"][c.group]), "time": clock(c.time), "driver": who(c.driver.0, c.driver.1), "file": c.path})).collect()).into()) }
fn told(r: Row, v: u8) -> Value { match r { Row::Steer | Row::Lean => json!(v as i32 - 7), Row::Trick => json!(TRICKS[v.min(4) as usize]), _ => json!(v) } }
fn about(d: &Desk, g: &Ghost) -> Value {
    let s = ghosts::side(&d.set.library, g); let (y, m, day) = g.date();
    json!({"time": clock(g.time()), "laps": g.laps().into_iter().map(clock).collect::<Vec<_>>(), "driver": who(g.character(), g.vehicle()), "mii": g.name(), "date": format!("{y}-{m:02}-{day:02}"), "course": SLOTS.get(g.course() as usize).map(|s| s.0), "controller": g.controller(), "auto_drift": g.auto_drift(), "buttons_end": round(second(g.frames.len() as f32)), "problems": ghosts::faults(g), "driven_on": s.track, "line_every_5_seconds": (0..).map(|k| k as f32 * 5.).take_while(|t| s.line.last().is_some_and(|l| l.0 >= *t)).filter_map(|t| ghosts::on_line(&s.line, t)).map(place).collect::<Vec<_>>()})
}
fn look(d: &mut Desk, a: A) -> Res<Out> {
    let (_, g) = find(d, a.str("file")?)?; let mut o = about(d, &g); let (from, to) = (frame_at(a.num("from", -4.)), frame_at(a.num("to", 1e4))); let many = a.has("from") || a.has("to");
    for (r, n, _) in ROWS { let l: Vec<_> = ghosts::stretches(&g, r).into_iter().filter(|x| x.1 as f32 > from && (x.0 as f32) < to && x.2 != if matches!(r, Row::Steer | Row::Lean) { 7 } else { 0 }).collect(); let most = if many { 400 } else { 25 }; o["buttons"][n] = json!({"stretches": l.len(), "from_to_value": l.iter().take(most).map(|x| json!([round(second(x.0 as f32)), round(second(x.1 as f32)), told(r, x.2)])).collect::<Vec<_>>()}); }
    if let Some(n) = a.text("other") { let (_, h) = find(d, n)?; let c = ghosts::compare(&g, &h); o["against"] = json!({"other": n, "time": clock(h.time()), "laps_seconds": c.laps.iter().map(|l| round(*l as f32 / 1000.)).collect::<Vec<_>>(), "same_buttons": round(c.same), "part_at": c.first.map(|f| round(second(f as f32)))}); } Ok(o.into())
}
fn change(d: &mut Desk, a: A) -> Res<Out> {
    let to = a.path("save_to")?; if to.starts_with(&d.set.game) { return Err("That's in the game's own folder. Save it somewhere else and use ghost_put.".into()); } if to.extension().is_none_or(|x| !x.eq_ignore_ascii_case("rkg")) { return Err("\"save_to\" should end in .rkg.".into()); }
    let mut g = if let Some(n) = a.text("file") { find(d, n)?.1 } else { let mut g = Ghost::new(0, 1); g.frames = vec![Frame::default(); frame_at(60.) as usize]; g };
    let laps = a.words("laps"); if !laps.is_empty() { if laps.len() > 5 { return Err("A ghost holds 5 laps at most.".into()); } let l = laps.iter().map(|t| from_clock(t).ok_or_else(|| format!("\"{t}\" isn't a time like 0:31.234."))).collect::<Res<Vec<_>>>()?; g.set_laps(&l); let need = frame_at(g.time() as f32 / 1000.).ceil() as usize; if a.text("file").is_none() && g.frames.len() < need { g.frames.resize(need, Frame::default()); } }
    let (mut c, mut v) = (g.character(), g.vehicle()); if let Some(n) = a.text("character") { c = index(&CHARACTERS.map(|c| c.0), n, "character")?; let w = CHARACTERS[c as usize].1; v = v / 3 * 3 + w; } if let Some(n) = a.text("vehicle") { v = index(&VEHICLES, n, "vehicle")?; } if CHARACTERS.get(c as usize).is_some_and(|x| x.1 != v % 3) { return Err(format!("{} can't ride {}: it's for another weight.", CHARACTERS[c as usize].0, VEHICLES[v as usize])); } g.set_driver(c as u8, v as u8);
    if let Some(n) = a.text("mii") { g.set_name(n); } if let Some(n) = a.text("course") { g.set_course(index(&SLOTS.map(|s| s.0), n, "course")?); } if a.has("auto_drift") { g.set_auto_drift(a.on("auto_drift", false)); }
    if let Some(t) = a.text("date") { let l: Vec<u32> = t.split('-').filter_map(|x| x.parse().ok()).collect(); let [y, m, dd] = l[..] else { return Err("\"date\" should look like 2026-12-30.".into()) }; if !(2000..2128).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&dd) { return Err("There's no such day.".into()); } g.set_date(y, m, dd); }
    let two = |v: &Value| -> Res<(usize, usize)> { let l: Vec<f32> = v.as_array().into_iter().flatten().filter_map(Value::as_f64).map(|x| x as f32).collect(); let [a, b] = l[..] else { return Err("Give two times in seconds, [from, to].".into()) }; if b < a { return Err("The stretch ends before it begins.".into()); } Ok((frame_at(a).round().max(0.) as usize, frame_at(b).round().max(0.) as usize)) };
    for (n, e) in a.list("edits").iter().enumerate() {
        let x = A(e); let r = (|| -> Res<()> { let end = g.frames.len();
            if let Some(v) = x.get("cut") { let (a, b) = two(v)?; g.frames.drain(a.min(end)..b.min(end)); } else if let Some(v) = x.get("smooth") { let (a, b) = two(v)?; ghosts::smooth(&mut g, a, b, 6); }
            else if x.has("wait") { let at = (frame_at(x.num("wait", 0.)).round().max(0.) as usize).min(end); let n = (x.num("seconds", 0.1).clamp(0., 300.) * ghosts::RATE).round() as usize; let hold = Frame { trick: 0, ..at.checked_sub(1).and_then(|i| g.frames.get(i)).copied().unwrap_or_default() }; g.frames.splice(at..at, std::iter::repeat_n(hold, n)); }
            else { let r = Row::named(x.str("row")?)?; let val = |k: &str| -> Res<u8> { let v = x.get(k).ok_or("\"value\" is needed.")?; Ok(match r { Row::Trick => index(&TRICKS, v.as_str().ok_or("A trick is None, Up, Down, Left or Right.")?, "trick")? as u8, Row::Steer | Row::Lean => (v.as_f64().ok_or("A number from -7 to 7 is needed.")?.round().clamp(-7., 7.) + 7.) as u8, _ => (v.as_f64().unwrap_or(0.) > 0. || v.as_bool() == Some(true)) as u8 }) }; let (a, b) = two(&json!([x.num("from", f32::NAN), x.num("to", f32::NAN)]))?; if b > a { if b > end { if b > 40_000 { return Err("That's longer than a ghost can be.".into()); } g.frames.resize(b, Frame::default()); } ghosts::paint(&mut g, r, (a, val("value")?), (b - 1, val(if x.has("slide_to") { "slide_to" } else { "value" })?)); } }
            Ok(()) })(); r.map_err(|e| format!("Edit {n}: {e}"))?;
    }
    std::fs::create_dir_all(to.parent().unwrap_or(Path::new(""))).map_err(|e| e.to_string())?; crate::vfs::write_safely(&to, &g.write())?; let mut o = about(d, &g); o["saved"] = json!(to); Ok(o.into())
}
fn put(d: &mut Desk, a: A) -> Res<Out> { let (_, g) = find(d, a.str("file")?)?; let c = match a.text("course") { Some(n) => index(&SLOTS.map(|s| s.0), n, "course")?, None => g.course() }; let k = (a.text("which") == Some("expert")) as usize; Ok(game::keep(d, &[(ghosts::staff_place(c, k), ghosts::as_staff(&g, c, k))])?.into()) }
