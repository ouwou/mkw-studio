//! Finds what is wrong with a track and repairs it on request.
use std::{collections::HashMap, path::PathBuf, sync::Arc};

use glam::Vec3;
use mkw_formats::{archive::Archive, kmp::*, lap::{self, Ground, Lap}, objects};

use crate::{course::{Course, Tag, in_common}, maker, shape};
use crate::play::arena;

type Res<T> = Result<T, String>;
/// What a click can put right.
#[derive(Clone, Debug, PartialEq)]
pub enum Fix { Finish, Keys, Checkpoints, Paths, Respawn(usize), Respawns, Route(Tag, usize), Link(Tag, usize), Files(Vec<String>), Down(Tag, usize), Map, Sky, /** Files the game never reads. */ Rest, /** The ways drivers take at an arena's crossings. */ Crossings }
impl Fix {
    pub fn name(&self) -> &'static str {
        match self {
            Fix::Finish => "Make the checkpoint at the start the finish line", Fix::Keys => "Number them again", Fix::Checkpoints => "Make checkpoints along the way", Fix::Paths => "Make paths along the checkpoints", Fix::Respawn(_) => "Use the nearest respawn", Fix::Respawns => "Make respawns along the way",
            Fix::Route(..) => "Let it stand still", Fix::Link(..) => "Take the link out", Fix::Files(_) => "Bring the files from the game", Fix::Down(..) => "Put it on the ground", Fix::Map => "Draw the small map", Fix::Sky => "Take the sky of Luigi Circuit", Fix::Rest => "Take them out", Fix::Crossings => "Put the ways right",
        }
    }
}
#[derive(Clone, Debug)]
pub struct Found { /** True: the race breaks. False: worth a look. */ pub bad: bool, pub title: String, pub why: String, pub at: Option<(Tag, usize)>, pub fix: Option<Fix> }
const GROUPS: [(&Tag, &Tag, &str); 3] = [(b"CKPT", b"CKPH", "Checkpoint group"), (b"ENPT", b"ENPH", "CPU path group"), (b"ITPT", b"ITPH", "Item path group")];
fn ground(c: &Course) -> Ground { Ground::new(shape::ground_of(c)) }
fn middle(r: &[u8]) -> glam::Vec2 { glam::vec2((get_f32(r, 0) + get_f32(r, 8)) / 2., (get_f32(r, 4) + get_f32(r, 12)) / 2.) }
/// Quick enough to run after every change.
pub fn quick(c: &Course) -> Vec<Found> {
    let k = &c.doc.kmp; let f = &c.doc.files; let has = |n: &str| f.get(n).is_some() || in_common(n); let fight = arena(k);
    let mut out: Vec<Found> = check(k, &has).into_iter().map(|p| {
        let fix = if p.title == "No finish line" { Some(Fix::Finish) } else if p.title == "No checkpoints" { (c.lap.len() > 10).then_some(Fix::Checkpoints) } else if p.title == "No CPU path" { (k.rows(b"CKPT").len() > 3).then_some(Fix::Paths) } else { match p.at { Some((t, i)) if &t == b"CKPT" => Some(if k.rows(b"JGPT").is_empty() { Fix::Respawns } else { Fix::Respawn(i) }), Some((t, i)) if &t == b"GOBJ" => if p.bad { Some(Fix::Route(t, i)) } else { need(c, get_u16(&k.rows(&t)[i], 0)).map(Fix::Files) }, _ => None } };
        Found { bad: p.bad, title: p.title, why: p.why, at: p.at, fix }
    }).collect();
    let mut say = |bad, title: String, why: &str, at, fix| out.push(Found { bad, title, why: why.into(), at, fix });
    let keys: std::collections::BTreeSet<i8> = k.rows(b"CKPT").iter().map(|r| r[17] as i8).filter(|v| *v >= 0).collect();
    if keys.len() == 1 && !fight { say(false, "Only the finish line must be crossed".into(), "Driving back and forth over it counts as laps. A few more checkpoints should have a number.", Some((*b"CKPT", 0)), Some(Fix::Keys)); }
    for (_, t, name) in GROUPS { let n = k.rows(t).len(); for (i, r) in k.rows(t).iter().enumerate() { if r.get(2..14).is_some_and(|l| l.iter().any(|x| *x != 255 && *x as usize >= n)) { say(true, format!("{name} {} leads to a missing one", i + 1), &format!("There are only {n}. The game reads whatever lies behind them and can crash."), Some((*t, i)), Some(Fix::Link(*t, i))); } } }
    let routes = k.rows(b"POTI").len(); for (t, o, name) in [(b"CAME", 3, "Camera"), (b"AREA", 44, "Area")] { for (i, r) in k.rows(t).iter().enumerate() { if r.get(o).is_some_and(|x| *x != 255 && *x as usize >= routes) && !(t == b"AREA" && r[1] != 3) { say(true, format!("{name} {} uses a missing route", i + 1), "The route number is higher than the number of routes.", Some((*t, i)), Some(Fix::Route(*t, i))); } } }
    if f.get("course_model.brres").is_none() { say(true, "There is no course model".into(), "Without course_model.brres the game crashes while it loads the track.", None, None); }
    if c.tris.is_empty() { say(true, "There is no ground".into(), "The collision (course.kcl) has nothing to stand on: everybody falls.", None, None); }
    for b in &c.broken { say(false, "A model can't be read".into(), b, None, None); }
    if f.get("map_model.brres").is_none() { say(false, "There is no small map".into(), "The corner of the screen stays empty.", None, (!c.tris.is_empty()).then_some(Fix::Map)); }
    if f.get("vrcorn_model.brres").is_none() { say(false, "There is no sky".into(), "Behind the track it stays black.", None, Some(Fix::Sky)); }
    out
}
/// Everything, also what takes a moment: where the ground is, how long the lap is, how large the files are.
pub fn all(c: &Course) -> Vec<Found> { look(c, &ground(c)) }
fn look(c: &Course, g: &Ground) -> Vec<Found> {
    let mut out = quick(c); let k = &c.doc.kmp; let fight = arena(k); let mut say = |title: String, why: &str, at, fix| out.push(Found { bad: false, title, why: why.into(), at, fix });
    let l = crossings(k); if let Some(f) = l.first() { say(format!("{} crossings send the computer's drivers the wrong way", l.len()), "In an arena every crossing notes which of its ways are entered from their far end. Here that doesn't fit, so drivers turn round or stop.", Some((*b"ENPH", f.0)), Some(Fix::Crossings)); }
    let rest = shape::track::leftovers(c).0; let size = rest.iter().map(|x| x.1).sum::<usize>(); if size > 20_000 { say(format!("{} KB of files the game never reads", size / 1000), &format!("They only make the track larger: {}.", rest.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", ")), None, Some(Fix::Rest)); }
    let far = shape::track::strays(c, None); if !far.points.is_empty() || far.on.ground.len() > 0 { say(format!("{} things lie far outside the track", far.points.len() + far.on.ground.len()), "They make the small map and the ground's grid coarser. Clean up on the Shape page removes them.", far.points.first().map(|p| (p.tag, p.row)), None); }
    for (t, n) in [(b"KTPT", "The start"), (b"JGPT", "Respawn")] { for (i, r) in k.rows(t).iter().enumerate() {
        let p = Vec3::from(get_vec(r, 0)); let name = if t == b"JGPT" || fight { format!("{} {}", if t == b"JGPT" { n } else { "Start" }, i + 1) } else { n.to_owned() }; let under = g.heights(p.x, p.z).into_iter().map(|h| h.0).filter(|y| *y < p.y + 150.).max_by(f32::total_cmp);
        match under { None => say(format!("{name} has no ground below it"), "Karts placed there fall.", Some((*t, i)), spot(c, g, p).map(|_| Fix::Down(*t, i))), Some(y) if p.y - y > 2500. => say(format!("{name} is {:.0} units above the ground", p.y - y), "Karts drop for a long time.", Some((*t, i)), Some(Fix::Down(*t, i))), _ => {} }
    } }
    if !fight {
        let long = c.lap.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>(); if long > 1. && long < 60_000. { say(format!("The lap is short: about {:.0} seconds", long / 4800.), "The game's own laps take 25 to 60 seconds.", None, None); }
        let gaps: Vec<_> = c.lap.iter().map(|p| !g.heights(p.x, p.z).iter().any(|h| h.0 < p.y + 400. && h.0 > p.y - 1500.)).collect(); let mut i = 0;
        let mut holes = vec![]; while i < gaps.len() { let n = gaps[i..].iter().take_while(|g| **g).count(); if n >= 9 { holes.push((n, i)); } i += n.max(1); }
        // every cannon carries karts over one of them, most likely a long one; moving objects can be road too
        holes.sort_by_key(|h| std::cmp::Reverse(h.0)); holes.drain(..k.rows(b"CNPT").len().min(holes.len()));
        if let Some((n, i)) = holes.first() { let p = c.lap[*i]; say(format!("The CPU path has no road below it for about {} units near {:.0}, {:.0}, {:.0}{}", n * 300, p.x, p.y, p.z, match holes.len() { 1 => String::new(), n => format!(", and in {} more place{}", n - 1, if n == 2 { "" } else { "s" }) }), "That's fine where an object carries the karts or they fall onto lower road. Otherwise they can cross about 2,500 units in the air.", None, None); }
    }
    let size = (c.doc.files.write().len() as f32 / 104857.6).round() / 10.; if size > 9. { say(format!("The track takes {size} MB of memory"), "Above about 9 MB the game may not start it.", None, None); }
    let faces: usize = c.models.get("course_model.brres").map_or(0, |m| m.index.len() / 3); if faces > 60_000 { say(format!("The course model has {faces} faces"), "The game's own have 10,000 to 40,000. It may run slowly.", None, None); }
    out
}
fn need(c: &Course, id: u16) -> Option<Vec<String>> { let l: Vec<String> = objects::get(id)?.files.iter().filter(|f| c.doc.files.get(f).is_none() && !in_common(f)).cloned().collect(); (!l.is_empty()).then_some(l) }
/// Firm ground for something that hangs in the air: right below, or else the closest place on the way round.
fn spot(c: &Course, g: &Ground, p: Vec3) -> Option<Vec3> {
    let down = |p: Vec3, up: f32| g.heights(p.x, p.z).into_iter().map(|h| h.0).filter(|y| *y < p.y + up).max_by(f32::total_cmp).map(|y| p.with_y(y));
    down(p, 150.).or_else(|| c.lap.iter().filter_map(|q| down(*q, 400.).filter(|r| q.y - r.y < 1500.)).min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p))))
}
/// The way round as the maker of tracks wants it, along points that are there.
fn round(g: &Ground, l: &[Vec3]) -> Lap { lap::along(g, &l.iter().map(|p| p.to_array()).collect::<Vec<_>>()) }
/// Repairs one thing, as one step that can be taken back. `parts` says which of the game's tracks has a file.
pub fn mend(c: &mut Course, fix: &Fix, parts: &HashMap<String, PathBuf>) -> Res<String> { let g = ground(c); put_right(c, fix, parts, &g) }
fn put_right(c: &mut Course, fix: &Fix, parts: &HashMap<String, PathBuf>, g: &Ground) -> Res<String> {
    let bring = |files: &mut Archive, n: &str| -> Res<()> { let b = parts.get(n).and_then(|p| std::fs::read(p).ok()).and_then(|b| Archive::parse(&b).ok()).and_then(|a| a.get(n).map(<[u8]>::to_vec)).ok_or(format!("None of the game's tracks has {n}."))?; files.set(n, b); Ok(()) };
    if *fix == Fix::Map { shape::redraw_map(c)?; return Ok("The small map is drawn".into()); }
    let old = c.doc.clone(); c.mark("repair"); let r = (|| -> Res<String> {
        Ok(match fix {
            Fix::Finish => { let s = c.doc.kmp.rows(b"KTPT").first().map(|r| Vec3::from(get_vec(r, 0))).ok_or("There's no start position.")?.xz_(); let rows = c.doc.kmp.rows_mut(b"CKPT"); let i = (0..rows.len()).min_by(|a, b| middle(&rows[*a]).distance_squared(s).total_cmp(&middle(&rows[*b]).distance_squared(s))).ok_or("There are no checkpoints.")?; rows[i][17] = 0; keys(c)?; format!("Checkpoint {} is the finish line now", i + 1) }
            Fix::Keys => { let n = keys(c)?; format!("{n} checkpoints must be crossed for a lap") }
            Fix::Checkpoints => { if c.lap.len() < 10 { return Err("There's no CPU path to go by.".into()); } let l = c.lap.clone(); let m = maker::race(&round(g, &l), 3, [230; 3]); let k = &mut c.doc.kmp; let none = k.rows(b"JGPT").is_empty(); for t in [b"CKPT", b"CKPH"] { *k.rows_mut(t) = m.rows(t).to_vec(); } if none { *k.rows_mut(b"JGPT") = m.rows(b"JGPT").to_vec(); } else { for i in 0..k.rows(b"CKPT").len() { nearest(k, i); } } format!("{} checkpoints are there now", c.doc.kmp.rows(b"CKPT").len()) }
            Fix::Paths => { let k = &c.doc.kmp; let mut y = k.rows(b"KTPT").first().map_or(0., |r| get_f32(r, 4)); let l: Vec<Vec3> = k.rows(b"CKPT").iter().map(|r| { let m = middle(r); if let Some(h) = g.heights(m.x, m.y).into_iter().map(|h| h.0).min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs())) { y = h; } Vec3::new(m.x, y, m.y) }).collect(); let m = maker::race(&round(g, &l), 3, [230; 3]); for t in [b"ENPT", b"ENPH"] { *c.doc.kmp.rows_mut(t) = m.rows(t).to_vec(); } if c.doc.kmp.rows(b"ITPT").is_empty() { for t in [b"ITPT", b"ITPH"] { *c.doc.kmp.rows_mut(t) = m.rows(t).to_vec(); } } format!("A path with {} points follows the checkpoints", c.doc.kmp.rows(b"ENPT").len()) }
            Fix::Respawn(i) => { nearest(&mut c.doc.kmp, *i); format!("Checkpoint {} uses the respawn next to it", i + 1) }
            Fix::Respawns => { let l = if c.lap.len() > 10 { c.lap.clone() } else { return Err("There's no CPU path to go by.".into()) }; let m = maker::race(&round(g, &l), 3, [230; 3]); let k = &mut c.doc.kmp; *k.rows_mut(b"JGPT") = m.rows(b"JGPT").to_vec(); for i in 0..k.rows(b"CKPT").len() { nearest(k, i); } format!("{} respawns are there now", k.rows(b"JGPT").len()) }
            Fix::Route(t, i) => { let r = c.doc.kmp.rows_mut(t).get_mut(*i).ok_or("It's gone.")?; match t { b"GOBJ" => set_u16(r, 40, 0xFFFF), b"CAME" => r[3] = 255, _ => r[44] = 255 } "It has no route any more".into() }
            Fix::Link(t, i) => { let k = &mut c.doc.kmp; let n = k.rows(t).len(); let r = k.rows_mut(t).get_mut(*i).ok_or("It's gone.")?; for side in [2..8, 8..14] { let mut l: Vec<u8> = r[side.clone()].iter().copied().filter(|x| (*x as usize) < n).collect(); l.resize(6, 255); r[side].copy_from_slice(&l); } "The missing group isn't asked for any more".into() }
            Fix::Files(l) => { let mut f = (*c.doc.files).clone(); for n in l { bring(&mut f, n)?; } c.doc.files = Arc::new(f); c.reload_models(); format!("{} from the game", l.join(", ")) }
            Fix::Sky => { let mut f = (*c.doc.files).clone(); let n = "vrcorn_model.brres"; bring(&mut f, n)?; c.doc.files = Arc::new(f); c.reload_models(); "There's a sky now".into() }
            Fix::Down(t, i) => { let r = c.doc.kmp.rows(t).get(*i).ok_or("It's gone.")?; let p = spot(c, g, get_vec(r, 0).into()).ok_or("There's no ground anywhere near.")?; let up = if t == b"JGPT" { 300. } else { 50. }; set_vec(&mut c.doc.kmp.rows_mut(t)[*i], 0, (p + Vec3::Y * up).into()); "It stands on the ground now".into() }
            Fix::Crossings => { let l = crossings(&c.doc.kmp); for (i, v) in &l { set_u16(&mut c.doc.kmp.rows_mut(b"ENPH")[*i], 14, *v); } format!("{} crossings lead the right way now", l.len()) }
            Fix::Rest => { let l = shape::track::leftovers(c).0; let f = Arc::make_mut(&mut c.doc.files); for (n, _) in &l { f.remove(n); } format!("{} files are gone", l.len()) }
            Fix::Map => unreachable!(),
        })
    })(); if r.is_err() { c.undo.pop(); c.doc = old; } else { c.lap = c.walk_lap(); if let Some(u) = c.undo.last_mut() { u.0 = format!("repair: {}", fix.name().to_lowercase()); } } r
}
trait Flat { fn xz_(self) -> glam::Vec2; } impl Flat for Vec3 { fn xz_(self) -> glam::Vec2 { glam::vec2(self.x, self.z) } }
/// Lets a checkpoint use the respawn closest to it.
fn nearest(k: &mut Kmp, i: usize) { let m = middle(&k.rows(b"CKPT")[i]); if let Some(j) = k.rows(b"JGPT").iter().enumerate().min_by(|a, b| { let d = |r: &Vec<u8>| Vec3::from(get_vec(r, 0)).xz_().distance_squared(m); d(a.1).total_cmp(&d(b.1)) }).map(|x| x.0) { k.rows_mut(b"CKPT")[i][16] = j.min(255) as u8; } }
/// Numbers the checkpoints that must be crossed in the order of driving. Too few of them get company on the main way.
fn keys(c: &mut Course) -> Res<usize> {
    let k = &mut c.doc.kmp; let groups: Vec<(usize, usize, Vec<usize>)> = k.rows(b"CKPH").iter().map(|r| (r[0] as usize, r[1] as usize, r[8..14].iter().filter(|x| **x != 255).map(|x| *x as usize).collect())).collect(); let rows = k.rows_mut(b"CKPT");
    let line = rows.iter().position(|r| r[17] == 0).ok_or("There's no finish line.")?; let home = groups.iter().position(|(f, n, _)| (*f..f + n).contains(&line)).ok_or("The checkpoint groups are damaged.")?;
    // steps from the finish: groups that are side by side start with the same number
    let mut far: HashMap<usize, usize> = HashMap::from([(home, 0)]); let mut list = vec![home]; let mut i = 0; while i < list.len() { let g = list[i]; i += 1; let end = far[&g] + groups[g].1; for n in &groups[g].2 { if *n < groups.len() && !far.contains_key(n) { far.insert(*n, end); list.push(*n); } } }
    let step = |j: usize| -> Option<usize> { let g = groups.iter().position(|(f, n, _)| (*f..f + n).contains(&j))?; Some(far.get(&g)? + j - groups[g].0) }; let all: usize = rows.len(); let from = step(line).unwrap_or(0);
    let mut marked: Vec<(usize, usize)> = (0..all).filter(|j| rows[*j][17] as i8 > 0).filter_map(|j| Some(((step(j)? + all - from) % all, j))).collect();
    if marked.len() < 3 { let main: Vec<usize> = (0..all).filter(|j| *j != line && step(*j).is_some_and(|s| (0..all).filter(|q| step(*q) == Some(s)).count() == 1)).collect(); let want = (all / 8).clamp(3, 8).min(main.len()); marked = (1..=want).filter_map(|q| main.get(q * main.len() / (want + 1)).map(|j| ((step(*j).unwrap() + all - from) % all, *j))).collect(); }
    marked.sort_unstable(); rows.iter_mut().for_each(|r| r[17] = 255); rows[line][17] = 0; let (mut n, mut last) = (0u8, None); for (s, j) in marked { if last != Some(s) { n += 1; last = Some(s); } rows[j][17] = n; } Ok(n as usize + 1)
}
/// Repairs everything that can be, over and over until nothing is left. What was done, and what is still open.
pub fn mend_all(c: &mut Course, parts: &HashMap<String, PathBuf>) -> (Vec<String>, Vec<Found>) {
    let mut done = vec![]; let mut failed: Vec<Fix> = vec![]; let first = c.undo.len();
    // no repair changes the ground, and most don't change what the others are about
    let g = ground(c);
    for _ in 0..20 {
        let list: Vec<Found> = look(c, &g).into_iter().filter(|f| f.fix.as_ref().is_some_and(|x| !failed.contains(x))).collect(); if list.is_empty() { break; }
        for f in list { let fix = f.fix.unwrap(); if failed.contains(&fix) { continue; } if let Ok(s) = put_right(c, &fix, parts, &g) { done.push(format!("{}: {s}", f.title)); } let all_new = matches!(fix, Fix::Finish | Fix::Keys | Fix::Checkpoints | Fix::Paths | Fix::Respawns); failed.push(fix); if all_new { break; } }
    }
    // one step back takes all of it back
    if c.undo.len() > first + 1 { c.undo.truncate(first + 1); } if c.undo.len() > first { c.undo[first].0 = "repair the track".into(); } (done, look(c, &g))
}
#[cfg(test)]
mod tests {
    use super::*;
    /// One of the game's own tracks, broken in every way that can be repaired.
    #[test]
    fn a_broken_track_is_repaired() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../backup"); let f = dir.join("beginner_course.szs"); if !f.is_file() { return; } let good = Course::open(&f).unwrap(); let bad = |c: &Course| all(c).into_iter().filter(|p| p.bad).map(|p| p.title).collect::<Vec<_>>(); assert!(bad(&good).is_empty(), "{:?}", bad(&good));
        let parts: HashMap<String, PathBuf> = good.doc.files.entries.iter().map(|e| (e.path.clone(), f.clone())).collect(); let test = |what: &str, f: &dyn Fn(&mut Course)| { let mut c = Course::open(&dir.join("beginner_course.szs")).unwrap(); f(&mut c); c.lap = c.walk_lap(); let n = all(&c).len(); let (done, left) = mend_all(&mut c, &parts); assert!(!done.is_empty(), "{what}: nothing was done"); assert!(!left.iter().any(|p| p.bad), "{what}: {left:?}"); assert!(left.len() < n, "{what}"); assert_eq!(c.undo.len(), 1, "{what}"); let k = Kmp::parse(&c.doc.kmp.write()).unwrap(); assert!(!k.rows(b"CKPT").is_empty()); c };
        test("no finish", &|c| c.doc.kmp.rows_mut(b"CKPT").iter_mut().for_each(|r| if r[17] == 0 { r[17] = 255; }));
        // the game's own N64 Mario Raceway leaves a number out, and its laps count
        let mut c = Course::open(&f).unwrap(); c.doc.kmp.rows_mut(b"CKPT").iter_mut().for_each(|r| if r[17] == 1 { r[17] = 255; }); assert!(bad(&c).is_empty(), "{:?}", bad(&c));
        let c = test("only the finish", &|c| c.doc.kmp.rows_mut(b"CKPT").iter_mut().for_each(|r| if r[17] != 0 { r[17] = 255; })); let k: Vec<i8> = c.doc.kmp.rows(b"CKPT").iter().map(|r| r[17] as i8).filter(|k| *k >= 0).collect(); assert!(k.len() > 3); assert_eq!(k, (0..k.len() as i8).collect::<Vec<_>>());
        test("no checkpoints", &|c| for t in [b"CKPT", b"CKPH", b"JGPT"] { c.doc.kmp.rows_mut(t).clear(); }); test("no paths", &|c| for t in [b"ENPT", b"ENPH", b"ITPT", b"ITPH"] { c.doc.kmp.rows_mut(t).clear(); });
        test("missing respawn", &|c| c.doc.kmp.rows_mut(b"CKPT")[5][16] = 200); test("missing links", &|c| { c.doc.kmp.rows_mut(b"ENPH")[0][9] = 77; set_u16(&mut c.doc.kmp.rows_mut(b"GOBJ")[0], 40, 900); c.doc.kmp.rows_mut(b"CAME")[0][3] = 99; });
        test("floating", &|c| { let r = c.doc.kmp.rows_mut(b"JGPT").last_mut().unwrap(); let p = get_vec(r, 0); set_vec(r, 0, [p[0], p[1] + 9000., p[2]]); }); test("files", &|c| { let f = Arc::make_mut(&mut c.doc.files); f.remove("map_model.brres"); f.remove("vrcorn_model.brres"); });
    }
}
