//! What a track settles for itself, for assistants: when objects appear, cannons, and its own copies of the game's tables.
use serde_json::{Value, json};

use mkw_formats::{cond::{self, CLASSES, READY, Situation, When, WHO}, kmp::get_u16, lex::{CANNONS, Cannon, Place}};

use super::{A, Desk, Out, Res, Tool, data::step, round};
use crate::{course::obj_name, rules, when};

pub const TOOLS: &[Tool] = &[
    Tool { name: "object_when", about: "When objects of the open track appear: only in time trials, with so many players, in some engine classes, by lot (eight courses of events, one drawn before each race) and more. Shows or sets the condition, or lists what stands on the track in one kind of race. Works in races and distributions of this studio and in LE-CODE mods; the plain game shows the object or not, as \"plain\" says.",
        args: &[("rows", "integers", "Objects by their row, from data_list"), ("when", "any", "\"always\" takes the condition away. Else one of the questions by its words (see questions), {\"class\": [\"150cc\", \"Mirror\"]}, {\"lot\": [1, 2]}, {\"all\": [up to 8 of these]}, {\"any\": [...]}, {\"race\": {\"versus\": [who], \"rain\": [who]}} or {\"battle\": {\"balloons\", \"coins\", \"versus\", \"rain\"}}"),
            ("plain", "boolean", "Also stands there in the plain game, which knows no conditions"), ("questions", "boolean", "List every question there is"),
            ("race", "object", "Say what stands on the track in such a race: {here: 1, racers: 12, class: \"150cc\", lot: 1, trial, online, rain, battle: 0, 1 balloons, 2 coins}")], reads: false, run: when_ },
    Tool { name: "object_nature", about: "What a kind of object does on the open track: what happens to karts and items that touch it (trees that explode, cows that squash, walls of rubber), its solid shape and size, and how far it's seen. Without set you get what it is now and every choice. Counts for all objects of that kind on this track, in the studio's races and distributions and with LE-CODE.",
        args: &[("object", "any!", "Its number or name"), ("set", "object", "Any of: kart, to_it (what becomes of the object): one word for all, or {\"Any kart\", \"With a star\", \"As a giant\", \"As a bullet\"}; items {\"Green shell\": \"Breaks\", ...}; shape; size [numbers]; far, near"), ("reset", "boolean", "As the game has it")], reads: false, run: nature_ },
    Tool { name: "track_rules", about: "Settings the open track brings along for itself: its kinds of cannons, where the number of your place is hidden, reach of items online, and its own copies of the game's tables (item chances, vehicles, objects). For item chances, vehicles, battles and the camera by name use the tool rules with for=\"track\".",
        args: &[("cannons", "objects", "All kinds in order, the first three replace the game's: {speed, height, slows (distance before the end), end (speed there, -1 to keep)}. An empty list: the game's own"),
            ("places", "objects", "Rules in order, the first that fits counts: {from, to (checkpoints from 0), show, lap (0 before the start, -1 the last, 99 every), offline, online}"), ("reach", "vec", "How many times further than 131,072 units items may lie online, each 1 or more"), ("early_items", "boolean", "Items before the start are fine"),
            ("table", "string", "One of the game's tables by file name, like ObjFlow.bin"), ("from", "string", "Full path of a changed one to put in"), ("save_to", "string", "Full path to save the one in use"), ("remove", "boolean", "Go back to the game's")], reads: false, run: rules_ },
];
fn nature_(d: &mut Desk, a: A) -> Res<Out> {
    use crate::nature::{self as n, HITS, HOW, ITEM_DOES, ITEMS, SHAPES, TO_IT}; let id = super::data::which(a.get("object").unwrap())?; let game = mkw_formats::archive::Archive::parse(&std::fs::read(d.set.files().join("Race/Common.szs")).map_err(|e| e.to_string())?)?; let c = d.course()?; let mut x = n::read(&c.doc.files, &game, id)?;
    let shapes = SHAPES.map(|s| (s.0, s.1)); let find = |l: &[(u16, &str)], v: &Value| -> Res<u16> { if let Some(k) = v.as_u64() { return Ok(k as u16); } let s = v.as_str().ok_or("A word is needed.")?; l.iter().find(|x| x.1.eq_ignore_ascii_case(s)).map(|x| x.0).ok_or_else(|| format!("There's no \"{s}\". There are: {}.", l.iter().map(|x| x.1).collect::<Vec<_>>().join(", "))) };
    if a.on("reset", false) { x = n::read(&Default::default(), &game, id)?; }
    for (k, v) in a.get("set").and_then(Value::as_object).into_iter().flatten() {
        let fill = |to: &mut [u16], names: &[&str], l: &[(u16, &str)]| -> Res<()> { if let Some(o) = v.as_object() { for (n, v) in o { let i = names.iter().position(|x| x.eq_ignore_ascii_case(n)).ok_or_else(|| format!("There's no \"{n}\". There are: {}.", names.join(", ")))?; to[i] = find(l, v)?; } } else { to.fill(find(l, v)?); } Ok(()) }; let num = |v: &Value| v.as_f64().map(|v| v.clamp(0., 32767.) as i16).ok_or("A number is needed.");
        match k.as_str() { "kart" => fill(&mut x.kart, &HOW, &HITS)?, "to_it" => fill(&mut x.to_it, &HOW, &TO_IT)?, "items" => fill(&mut x.item, &ITEMS, &ITEM_DOES)?, "shape" => x.shape = find(&shapes, v)?, "size" => for (i, v) in v.as_array().into_iter().flatten().take(3).enumerate() { x.size[i] = num(v)?; }, "far" => x.far = num(v)?, "near" => x.near = num(v)?, k => return Err(format!("\"{k}\" can't be set.")) }
    }
    let changed = n::put(c, &game, id, &x)?; let word = |l: &[(u16, &str)], v: u16| l.iter().find(|x| x.0 == v).map_or(json!(v), |x| json!(x.1)); let all = |names: &[&str], v: &[u16], l: &[(u16, &str)]| -> Value { names.iter().zip(v).map(|(n, v)| ((*n).to_owned(), word(l, *v))).collect::<serde_json::Map<_, _>>().into() };
    let mut o = json!({"object": obj_name(id), "changed": changed, "kart": all(&HOW, &x.kart, &HITS), "to_it": all(&HOW, &x.to_it, &TO_IT), "items": all(&ITEMS, &x.item, &ITEM_DOES), "shape": word(&shapes, x.shape), "size": x.size, "far": x.far, "near": x.near});
    if !a.has("set") { let l = |l: &[(u16, &str)]| -> Value { l.iter().map(|x| json!(x.1)).collect() }; o["choices"] = json!({"kart": l(&HITS), "to_it": l(&TO_IT), "items": l(&ITEM_DOES), "shape": SHAPES.map(|s| format!("{}: {}", s.1, s.2))}); } Ok(o.into())
}
fn list(names: &[(u16, &str)], v: &Value) -> Res<u16> {
    if let Some(s) = v.as_str() { return match s { "always" => Ok(0x3FFF), "never" => Ok(0), "offline" => Ok(15), "online" => Ok(0x3FF0), _ => list(names, &json!([s])) }; }
    v.as_array().ok_or("A list is needed.")?.iter().try_fold(0, |a, x| { let s = x.as_str().unwrap_or(""); names.iter().find(|n| n.1.eq_ignore_ascii_case(s)).map(|n| a | n.0).ok_or_else(|| format!("There's no \"{s}\". There are: {}.", names.iter().map(|n| n.1).collect::<Vec<_>>().join(", "))) })
}
fn classes() -> Vec<(u16, &'static str)> { CLASSES.iter().map(|c| (c.0 as u16, c.1)).collect() }
fn read(v: &Value) -> Res<When> {
    if let Some(s) = v.as_str() { return READY.iter().find(|r| r.1.eq_ignore_ascii_case(s)).map(|r| When::Ready(r.0)).ok_or_else(|| format!("There's no question \"{s}\". Get them all with questions.")); }
    let who = |o: &Value, k: &str| o.get(k).map_or(Ok(0x3FFF), |v| list(&WHO, v)); let (k, x) = v.as_object().and_then(|m| m.iter().next()).ok_or("\"when\" should be a question or one of class, lot, all, any, race, battle.")?;
    Ok(match k.as_str() {
        "class" => When::Class(list(&classes(), x)? as u8), "lot" => When::Lot(x.as_array().into_iter().flatten().filter_map(Value::as_u64).filter(|n| (1..=8).contains(n)).fold(0, |a, n| a | 1 << (n - 1))),
        "all" | "any" => { let l = x.as_array().ok_or("A list is needed.")?.iter().map(read).collect::<Res<Vec<_>>>()?; if k == "all" { When::All(l) } else { When::Any(l) } }
        "race" => When::Race([who(x, "versus")?, who(x, "rain")?]), "battle" => When::Battle([who(x, "balloons")?, who(x, "coins")?, who(x, "versus")?, who(x, "rain")?]), k => return Err(format!("\"{k}\" isn't a kind of condition.")),
    })
}
fn when_(d: &mut Desk, a: A) -> Res<Out> {
    if a.on("questions", false) { return Ok(json!({"questions": READY.iter().map(|r| r.1).collect::<Vec<_>>(), "classes": CLASSES.map(|c| c.1), "who": WHO.map(|w| w.1)}).into()); }
    let c = d.course()?;
    if let Some(r) = a.get("race") {
        let r = A(r); let mut s = Situation::default(); s.here = r.count("here", 1).clamp(1, 4) as u8; s.racers = r.count("racers", 12).min(255) as u8; s.lot = r.count("lot", 1).clamp(1, 8) as u8 - 1; (s.trial, s.online, s.rain, s.battle) = (r.on("trial", false), r.on("online", false), r.on("rain", false), r.count("battle", 0).min(2) as u8); if let Some(n) = r.text("class") { s.class = list(&classes(), &json!([n]))? as u8; }
        let l = c.doc.kmp.rows(b"GOBJ"); let (mut on, mut off) = (vec![], vec![]); for i in (0..l.len()).filter(|i| !cond::is_question(&l[*i])) { if s.shows(l, i) { on.push(i); } else { off.push(json!({"row": i, "object": obj_name(get_u16(&l[i], 0)), "when": cond::read(l, i).map(|w| w.text())})); } } return Ok(json!({"stand_there": on.len(), "missing": off}).into());
    }
    let rows: Vec<usize> = a.list("rows").iter().filter_map(Value::as_u64).map(|n| n as usize).collect(); let n = c.doc.kmp.rows(b"GOBJ").len();
    if rows.is_empty() { let l = c.doc.kmp.rows(b"GOBJ"); return Ok((0..n).filter_map(|i| Some(json!({"row": i, "object": obj_name(get_u16(&l[i], 0)), "when": cond::read(l, i)?.text(), "plain": cond::in_plain(&l[i])}))).collect::<Value>().into()); }
    if let Some(i) = rows.iter().find(|i| **i >= n || cond::is_question(&c.doc.kmp.rows(b"GOBJ")[**i])) { return Err(format!("There's no object in row {i}.")); }
    let w = match a.get("when") { Some(v) if v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("always")) => Some(None), Some(v) => Some(Some(read(v)?)), None => None };
    let at = match w { Some(w) => step(c, "change when it appears", |c| when::set(c, &rows, w.as_ref(), a.has("plain").then(|| a.on("plain", true))))?, None => rows };
    let l = c.doc.kmp.rows(b"GOBJ"); Ok(at.iter().map(|i| json!({"row": i, "object": obj_name(get_u16(&l[*i], 0)), "when": cond::read(l, *i).map_or("Always".into(), |w| w.text()), "plain": cond::in_plain(&l[*i])})).collect::<Value>().into())
}
fn rules_(d: &mut Desk, a: A) -> Res<Out> {
    let game = d.set.files().join("Race/Common.szs"); let c = d.course()?; let mut x = when::lex(c)?; let old = x.clone();
    let num = |o: &Value, k: &str, n: f32| o.get(k).and_then(Value::as_f64).map_or(n, |v| v as f32);
    if a.has("cannons") { let l: Vec<Cannon> = a.list("cannons").iter().map(|o| Cannon { speed: num(o, "speed", 500.), height: num(o, "height", 0.), slows: num(o, "slows", 6000.), end: num(o, "end", -1.) }).collect(); x.set_cannons(&l); }
    if a.has("places") { let l: Vec<Place> = a.list("places").iter().map(|o| { let o = A(o); Place { offline: o.on("offline", true), online: o.on("online", true), lap: o.int("lap").unwrap_or(99).clamp(-128, 127) as i8, from: o.count("from", 0).min(255) as u8, to: o.count("to", 255).min(255) as u8, show: o.on("show", false) } }).collect(); x.set_places(&l); }
    if let Some(v) = a.vec("reach")? { x.set_reach(v.into()); } if a.has("early_items") { x.set_early(a.on("early_items", false)); }
    if x != old { step(c, "change the track's own rules", |c| { when::put_lex(c, &x); Ok(()) })?; }
    if let Some(f) = a.text("table") {
        let f = when::TABLES.iter().find(|t| t.0.eq_ignore_ascii_case(f)).ok_or_else(|| format!("There's no table \"{f}\". There are: {}.", when::TABLES.map(|t| t.0).join(", ")))?.0; let own = when::common(&game, f)?;
        if a.on("remove", false) { step(c, "use the game's table", |c| { std::sync::Arc::make_mut(&mut c.doc.files).remove(f); Ok(()) })?; }
        if a.has("from") { let b = std::fs::read(a.path("from")?).map_err(|e| e.to_string())?; when::fits(f, &b, &own)?; step(c, "own table", |c| { std::sync::Arc::make_mut(&mut c.doc.files).set(f, b); Ok(()) })?; }
        if a.has("save_to") { let p = a.path("save_to")?; crate::vfs::write_safely(&p, c.doc.files.get(f).unwrap_or(&own))?; }
    }
    let l = x.cannons(); let l = if l.is_empty() { CANNONS.to_vec() } else { l }; let base = mkw_formats::archive::Archive::parse(&std::fs::read(&game).map_err(|e| e.to_string())?)?;
    Ok(json!({"cannons": l.iter().map(|c| json!({"speed": round(c.speed), "height": round(c.height), "slows": round(c.slows), "end": round(c.end)})).collect::<Vec<_>>(), "places": x.places().iter().map(|p| json!({"from": p.from, "to": p.to, "show": p.show, "lap": p.lap, "offline": p.offline, "online": p.online})).collect::<Vec<_>>(), "reach": x.reach(), "early_items": x.early(),
        "own_tables": when::TABLES.iter().filter(|t| c.doc.files.get(t.0).is_some()).map(|t| t.0).collect::<Vec<_>>(), "tables": when::TABLES.iter().map(|t| json!({"file": t.0, "is": t.1, "what": t.2})).collect::<Vec<_>>(), "changed_numbers": rules::own(&c.doc.files, &base).len()}).into())
}
