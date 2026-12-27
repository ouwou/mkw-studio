//! Playing: the real game on a hidden screen, with a controller, eyes and a look into the race.
use std::path::PathBuf;
use std::time::{Duration, Instant};

use glam::{Vec3, vec2};
use mkw_formats::kmp::{get_f32, set_f32, set_vec};
use serde_json::{Value, json};

use super::{A, Desk, Out, Res, Tool, game, pic, place, round, track::{below, write_on}};
use crate::{course::Course, dist::{self, Cup, Dist, Entry, Start}, drive::{BUTTONS, Drive, State}, play::{self, CHARACTERS, Options, Pad, SLOTS, VEHICLES}, settings::Settings};

pub const TOOLS: &[Tool] = &[
    Tool { name: "play_start", about: "Starts the real game in Dolphin on a hidden desktop, silent, and waits until the race is there. Nobody sees it and it takes no keyboard or mouse. By default it races the open track as it is now, saved or not.",
        args: &[("what", "track|distribution", "The open track, or the open distribution as a whole (menus, texts and all)"), ("with_distribution", "boolean", "For a track: also use the open distribution's changed characters, sounds, rules and so on"), ("start", "string", "For a distribution: Browser, Title, or a track's number"), ("character", "string", "Who drives, like Mario"), ("vehicle", "string", "Must suit the character's weight"), ("cc", "string", "50, 100, 150 or mirror"), ("cpus", "integer", "Computer drivers, 0 to 11"), ("level", "string", "easy, normal or hard"), ("items", "string", "balanced, aggressive, strategic or none"), ("auto_drift", "boolean", "Automatic drift"), ("slot", "string", "Course the track stands in for; chosen by its objects if left out"), ("at", "vec", "Start the race here instead of the start line"), ("turn", "number", "With at: the way it looks, in degrees")], reads: false, run: start },
    Tool { name: "play_test", about: "Watches the running race for a while and reports how it drives: progress and laps of everyone, where drivers fell or got stuck, and pictures. With drive the player follows the CPU path by itself, else it stands still. Call it again to go on watching.", args: &[("seconds", "number", "How long, 25 if left out, 50 at most"), ("drive", "boolean", "Let the player drive the lap. True if left out"), ("pictures", "integer", "How many pictures along the way, 2 if left out, 6 at most")], reads: false, run: test },
    Tool { name: "play_do", about: "Presses buttons in the running game, one step after another, then takes a picture. A: drive and choose. B: brake, back, drift. L: use an item. X: look back. Start: pause.", args: &[("steps", "objects!", "List of {press: button, seconds} | {hold: [buttons], stick: [x, y], seconds} | {wait: seconds}. Buttons: A, B, X, Y, L, R, Z, Start, Up, Down, Left, Right. Stick: x to the right, y up, -1 to 1"), ("picture", "boolean", "True if left out")], reads: false, run: act },
    Tool { name: "play_look", about: "A picture of the running game's screen, and where everyone is.", args: &[("save_to", "string", "Also save it as this .png")], reads: true, run: look },
    Tool { name: "play_memory", about: "Reads the running game's memory, for finding out how something works inside.", args: &[("address", "string!", "Like 0x809B8F70 (American version)"), ("bytes", "integer", "How many, 64 if left out, 4096 at most")], reads: true, run: memory },
    Tool { name: "play_stop", about: "Ends the hidden game.", args: &[], reads: false, run: stop },
    Tool { name: "play_show", about: "Starts the open track or distribution in Dolphin on the visible screen, for the person at the computer to play. Ask them first.", args: &[("what", "track|distribution", "track if left out")], reads: false, run: show },
];
fn index(l: &[&str], n: &str, what: &str) -> Res<u32> { l.iter().position(|x| x.eq_ignore_ascii_case(n)).map(|i| i as u32).ok_or_else(|| format!("There's no {what} \"{n}\". There are: {}.", l.join(", "))) }
fn options(d: &Desk, a: A) -> Res<Options> {
    let mut o = Options { pad: Pad::GameCube, ..d.set.play.clone() }; let who = a.has("character"); if let Some(n) = a.text("character") { o.character = index(&CHARACTERS.map(|c| c.0), n, "character")?; } let weight = CHARACTERS[o.character as usize].1;
    if let Some(n) = a.text("vehicle") { o.vehicle = index(&VEHICLES, n, "vehicle")?; if o.vehicle % 3 != weight { return Err(format!("{} can't ride that: it's for another weight. Suitable: {}.", CHARACTERS[o.character as usize].0, (0..36).filter(|v| v % 3 == weight).map(|v| VEHICLES[v as usize]).collect::<Vec<_>>().join(", "))); } } else if who { o.vehicle = weight; }
    if let Some(n) = a.get("cc") { o.cc = match n.as_str().map_or_else(|| n.to_string(), str::to_lowercase).trim_end_matches("cc") { "50" => 0, "100" => 1, "150" => 2, "mirror" => 3, x => return Err(format!("There's no class {x}.")) }; } if a.has("cpus") { o.cpus = a.count("cpus", 11).min(11) as u32; }
    if let Some(n) = a.text("level") { o.level = index(&["easy", "normal", "hard"], n, "level")?; } if let Some(n) = a.text("items") { o.items = index(&["balanced", "aggressive", "strategic", "none"], n, "kind of items")?; } o.auto_drift = a.on("auto_drift", o.auto_drift); Ok(o)
}
fn home() -> PathBuf { crate::settings::crash_file().with_file_name("Test game") }
fn dolphin(d: &Desk) -> Res<PathBuf> { if d.set.dolphin.is_file() { return Ok(d.set.dolphin.clone()); } play::find_dolphin().ok_or_else(|| "Dolphin wasn't found. Give its place with setup.".into()) }
/// Puts a tested distribution back to the player's own settings.
pub fn back_to_normal(set: &Settings, x: &(PathBuf, Dist)) { _ = dist::build(&x.1, &set.game, &set.library.join("previews"), &x.0, &set.play, &Default::default()); }
fn end(d: &mut Desk) { d.drive = None; d.playing = None; if let Some(x) = d.built.take() { back_to_normal(&d.set, &x); } }
fn start(d: &mut Desk, a: A) -> Res<Out> {
    d.game_ready()?; let dol = dolphin(d)?; let mut o = options(d, a)?; end(d); let home = std::path::absolute(home()).map_err(|e| e.to_string())?; let mut race = true;
    let file = if a.text("what") == Some("distribution") {
        let mut x = d.dist.as_ref().ok_or("No distribution is open.")?.1.clone(); if let Some(p) = d.dist.as_ref().map(|x| x.0.clone()).filter(|p| p.is_file()) { x = Dist::load(&p)?; } let plain = x.clone(); if let Some(s) = a.get("start") { x.start = match s.as_str() { Some(s) if s.eq_ignore_ascii_case("title") => Start::Title, Some(s) if s.parse::<u32>().is_err() => Start::Browser, s => Start::Track(s.and_then(|s| s.parse().ok()).or(a.int("start").map(|n| n as u32)).unwrap_or(0)) }; }
        race = matches!(x.start, Start::Track(_)); if let Start::Track(n) = x.start && let Some(t) = x.cups.iter().flat_map(|c| &c.tracks).nth(n as usize) { d.playing = Course::open(&t.file).ok(); } let out = d.set.output.join(dist::folder(&x.name)); let b = game::build(d, &x, &out, &o)?; d.built = Some((out, plain)); b.start
    } else {
        let at = a.vec("at")?; let turn = a.num("turn", 0.); let c = d.course()?; let bad: Vec<String> = c.problems().into_iter().filter(|p| p.bad).map(|p| p.title).collect(); let mut doc = c.doc.clone(); if let Some(p) = at { let y = below(c, p + Vec3::Y * 200.).ok_or("There's no ground at that place.")?.0; if let Some(r) = doc.kmp.rows_mut(b"KTPT").first_mut() { set_vec(r, 0, p.with_y(y + 100.).into()); set_vec(r, 12, [0.; 3]); set_f32(r, 16, turn); } }
        let slot = a.text("slot").map(|n| index(&SLOTS.map(|s| s.0), n, "course")).transpose()?.unwrap_or(dist::slot_for(&c.doc.kmp) as u32); let bytes = c.bytes_of(&doc); let play = Course::from_file(&c.name, &c.path, mkw_formats::archive::Archive::parse(&bytes)?)?; if !bad.is_empty() { d.tell(0., &format!("Known problems: {}", bad.join(", "))); } d.playing = Some(play); o.slot = slot; let dir = home.join("race");
        if a.on("with_distribution", false) { let mut x = d.dist.as_ref().ok_or("No distribution is open.")?.1.clone(); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?; let f = dir.join("tested.szs"); crate::vfs::write_safely(&f, &bytes)?; x.name = "Test".into(); x.start = Start::Track(0); x.cups = vec![Cup { name: "Test".into(), tracks: vec![Entry { file: f, name: "Test".into(), slot: slot as u8, ..Default::default() }] }]; game::build(d, &x, &home.join("build"), &o)?.start } else { play::prepare(&d.set.game, &dir, &bytes, &o)? }
    };
    d.drive = Some(Drive::start(&dol, &file, &home.join("User"))?); let t = Instant::now(); let mut there = false; let mut pushed = Instant::now();
    while t.elapsed().as_secs() < if race { 75 } else { 14 } { std::thread::sleep(Duration::from_millis(300)); d.tell((t.elapsed().as_secs_f32() / 30.).min(0.95), "The game is starting"); let g = d.drive.as_mut().unwrap(); if !g.running() { end(d); return Err("Dolphin closed by itself while starting. If this is a track, ask track_check; objects that need another course are a common cause.".into()); } if race { let s = g.state(); if s.race && s.time > -3.9 { there = true; break; } if s.race && pushed.elapsed().as_millis() > 900 { pushed = Instant::now(); _ = g.press("A", 0.12); } } }
    let mut o = look(d, A(&Value::Null))?; if race && !there { o.say = json!({"warning": "The race hasn't begun after 75 seconds. The track may crash the game: see the picture.", "state": o.say}); } Ok(o)
}
fn ready(d: &mut Desk) -> Res<&mut Drive> { let on = d.drive.as_ref().map(Drive::running); match on { Some(true) => Ok(d.drive.as_mut().unwrap()), Some(false) => { end(d); Err("The game has stopped by itself. That usually means it crashed.".into()) } None => Err("No game is running. Use play_start.".into()) } }
fn where_(c: Option<&Course>, p: Vec3) -> (Value, f32) { let Some(l) = c.map(|c| &c.lap).filter(|l| !l.is_empty()) else { return (Value::Null, 0.) }; let i = (0..l.len()).min_by(|a, b| l[*a].distance_squared(p).total_cmp(&l[*b].distance_squared(p))).unwrap(); (round(i as f32 / l.len() as f32), p.y - l[i].y) }
fn told(s: &State, c: Option<&Course>) -> Value { if !s.race { return json!({"race": false}); } json!({"race": true, "seconds": round(s.time), "racers": s.racers.iter().enumerate().map(|(i, r)| json!({"racer": i, "is": if i == 0 { "player" } else { "computer" }, "place": r.place, "lap": r.lap, "progress": round(r.progress), "at": place(r.at), "lap_at": where_(c, r.at.into()).0})).collect::<Vec<_>>()}) }
fn small(i: image::RgbImage) -> image::RgbImage { if i.width() > 960 { let h = i.height() * 960 / i.width(); image::imageops::resize(&i, 960, h, image::imageops::FilterType::Triangle) } else { i } }
fn look(d: &mut Desk, a: A) -> Res<Out> { let g = ready(d)?; let i = small(g.picture()?); let s = g.state(); if a.has("save_to") { i.save(a.path("save_to")?).map_err(|e| e.to_string())?; } pic(told(&s, d.playing.as_ref()), i) }
fn act(d: &mut Desk, a: A) -> Res<Out> {
    let g = ready(d)?; let t = Instant::now(); let clear = |g: &Drive| { for b in BUTTONS { _ = g.hold(b.0, false); } g.stick(0., 0.); };
    for (n, s) in a.list("steps").iter().enumerate() {
        let s = A(s); let long = s.num("seconds", if s.has("press") { 0.15 } else { 1. }).clamp(0.05, 30.); if t.elapsed().as_secs_f32() + long > 55. { clear(g); return Err(format!("Step {n} would take this call over 55 seconds. Go on in another call.")); }
        let r = if let Some(b) = s.text("press") { let r = g.press(b, long); std::thread::sleep(Duration::from_millis(250)); r } else if s.has("wait") { std::thread::sleep(Duration::from_secs_f32(s.num("wait", 1.).clamp(0., 30.))); Ok(()) } else { let st: Vec<f32> = s.list("stick").iter().filter_map(Value::as_f64).map(|v| v as f32).collect(); g.stick(st.first().copied().unwrap_or(0.), st.get(1).copied().unwrap_or(0.)); let r = s.words("hold").iter().try_for_each(|b| g.hold(b, true)); std::thread::sleep(Duration::from_secs_f32(long)); clear(g); r }; if let Err(e) = r { clear(g); return Err(format!("Step {n}: {e}")); }
    }
    if a.on("picture", true) { look(d, A(&Value::Null)) } else { let s = ready(d)?.state(); Ok(told(&s, d.playing.as_ref()).into()) }
}
#[derive(Clone, Default)]
struct Seen { first: f32, last: f32, down: bool, rest: Option<(Vec3, f32)>, stuck: bool, falls: usize, top: f32, end: Option<f32>, far: f32 }
fn test(d: &mut Desk, a: A) -> Res<Out> {
    let long = a.num("seconds", 25.).clamp(2., 50.); let steer = a.on("drive", true); let n = a.count("pictures", 2).min(6); let laps = d.playing.as_ref().and_then(|c| c.doc.kmp.rows(b"STGI").first().map(|r| r[0])).filter(|n| *n > 0).unwrap_or(3) as u16;
    ready(d)?; let c = d.playing.take(); let token = Instant::now(); let mut told_at = 0; let mut pics = vec![]; let mut asked = 0; let mut no_pics = None; let mut events: Vec<Value> = vec![]; let mut all: Vec<Seen> = vec![]; let (mut was, mut yaw, mut back) = (None::<Vec3>, None::<f32>, 0f32); let mut state = State { race: false, time: 0., racers: vec![] };
    while token.elapsed().as_secs_f32() < long {
        std::thread::sleep(Duration::from_millis(33)); let gone = token.elapsed().as_secs_f32(); if gone as u32 / 2 > told_at { told_at = gone as u32 / 2; d.tell(gone / long, "Watching the race"); } let g = match ready(d) { Ok(g) => g, Err(e) => { return Err(format!("{e} It happened {gone:.0} seconds into this test, at {:.0} seconds of the race. The last events: {}", state.time, json!(events))); } };
        let s = g.state(); if !s.race || s.time <= -3.95 { continue; } if all.is_empty() { all = s.racers.iter().map(|r| Seen { first: r.progress, ..Default::default() }).collect(); }
        for (i, (r, x)) in s.racers.iter().zip(&mut all).enumerate() {
            let p = Vec3::from(r.at); let (lap_at, high) = where_(c.as_ref(), p); x.last = r.progress; if r.speed < 60_000. { x.top = x.top.max(r.speed); } x.far = x.far.max(r.progress); if r.lap > laps && x.end.is_none() { x.end = Some(s.time); events.push(json!({"finished": i, "seconds": round(s.time)})); } let mut say = |what: &str| if events.len() < 40 { events.push(json!({"what": what, "racer": i, "at": place(p), "lap_at": lap_at, "seconds": round(s.time)})); };
            if high < -1800. && !x.down { x.down = true; x.falls += 1; say("fell"); } if high > -500. { x.down = false; }
            if s.time > 3. && x.end.is_none() && (i > 0 || steer) { match x.rest { Some((q, t)) if q.distance(p) < 350. => if s.time - t > 5. && !x.stuck { x.stuck = true; say("stuck"); }, _ => { x.rest = Some((p, s.time)); x.stuck = false; } } }
        }
        // ---- the player follows the lap
        if steer && let (Some(r), Some(l)) = (s.racers.first(), c.as_ref().map(|c| &c.lap).filter(|l| l.len() > 5)) {
            let p = Vec3::from(r.at); if let Some(w) = was { let v = (p - w).with_y(0.); if v.length() > 12. { yaw = Some(v.x.atan2(v.z)); was = Some(p); } } else { was = Some(p); }
            let i = (0..l.len()).min_by(|a, b| l[*a].distance_squared(p).total_cmp(&l[*b].distance_squared(p))).unwrap(); let to = l[(i + 6) % l.len()] - p; let want = vec2(to.x, to.z); let now = yaw.unwrap_or_else(|| c.as_ref().and_then(|c| c.doc.kmp.rows(b"KTPT").first()).map_or(0., |k| get_f32(k, 16).to_radians()));
            let e = (want.x.atan2(want.y) - now + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI; if all[0].stuck && back == 0. { back = s.time; } let away = back > 0. && s.time - back < 1.6; if back > 0. && s.time - back > 6. { back = 0.; all[0].rest = None; all[0].stuck = false; }
            // against a wall: back off, then try again
            _ = g.hold("A", !away && s.time > -1.2); _ = g.hold("B", away); g.stick(if away { 0. } else { (-e * 1.6).clamp(-1., 1.) }, if away { -1. } else { 0. });
        }
        if asked < n && gone > long * (asked as f32 + 0.7) / n as f32 { asked += 1; g.snap(); }
        if let Some(i) = g.developed() { match i { Ok(i) => { let mut i = small(i); write_on(&mut i, 12., 26., 20., &format!("{:.0} s", s.time), [255, 220, 90]); pics.push(i); } Err(e) => no_pics = Some(e) } } state = s;
    }
    if let Some(g) = &d.drive { for b in BUTTONS { _ = g.hold(b.0, false); } g.stick(0., 0.); }
    let moved: Vec<f32> = all.iter().map(|x| x.far - x.first).collect(); let ai = moved.get(1..).unwrap_or(&[]); let sum = if !state.race { "The race hasn't begun." } else if events.iter().any(|e| e["what"] == "stuck" && e["racer"] != 0) { "Computer drivers get stuck: look at the CPU path and the ground there." } else if all.iter().skip(1).filter(|x| x.falls > 0).count() > 1 { "Several computer drivers fall." } else if !ai.is_empty() && state.time > 10. && ai.iter().all(|m| *m < 0.02) { "Computer drivers don't get anywhere." } else { "Drives well so far." };
    let say = json!({"verdict": sum, "race_seconds": round(state.time), "laps_of_the_race": laps, "racers": state.racers.iter().zip(&all).enumerate().map(|(i, (r, x))| json!({"racer": i, "place": r.place, "lap": r.lap, "progress": round(r.progress), "gained": round(x.last - x.first), "falls": x.falls, "finished_at": x.end.map(round), "lap_at": where_(c.as_ref(), r.at.into()).0})).collect::<Vec<_>>(), "events": events, "no_pictures": no_pics, "note": "progress 1.5 is the middle of the first lap. Racer 0 is the player."}); d.playing = c; Ok(Out { say, pics })
}
fn memory(d: &mut Desk, a: A) -> Res<Out> { let t = a.str("address")?; let at = u32::from_str_radix(t.trim_start_matches("0x"), 16).map_err(|_| "\"address\" should look like 0x809B8F70.")?; let b = ready(d)?.memory(at, a.count("bytes", 64).clamp(1, 4096)).ok_or("There's nothing to read there.")?; Ok(b.chunks(16).enumerate().map(|(i, c)| format!("{:08X}  {}  {}", at as usize + i * 16, c.chunks(4).map(|w| w.iter().map(|b| format!("{b:02X}")).collect::<String>()).collect::<Vec<_>>().join(" "), c.iter().map(|b| if b.is_ascii_graphic() { *b as char } else { '.' }).collect::<String>())).collect::<Vec<_>>().join("\n").into()) }
fn stop(d: &mut Desk, _: A) -> Res<Out> { let on = d.drive.is_some(); end(d); Ok(if on { "The game is closed." } else { "No game was running." }.into()) }
fn show(d: &mut Desk, a: A) -> Res<Out> {
    d.game_ready()?; let dol = dolphin(d)?; let mut o = d.set.play.clone(); let f = if a.text("what") == Some("distribution") { let x = d.dist.as_ref().ok_or("No distribution is open.")?.1.clone(); let out = d.set.output.join(dist::folder(&x.name)); game::build(d, &x, &out, &o)?.start } else { let c = d.course()?; o.slot = dist::slot_for(&c.doc.kmp) as u32; let b = c.bytes(); play::prepare(&d.set.game, &std::path::absolute(d.set.library.join("play")).map_err(|e| e.to_string())?, &b, &o)? };
    std::process::Command::new(dol).arg("-b").arg("-e").arg(f).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|e| e.to_string())?; Ok("Dolphin is starting on the screen.".into())
}
