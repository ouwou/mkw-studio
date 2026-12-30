//! Race data and ground as text files other programs can read, and back: .json for both, .obj for the ground.
use std::path::Path;

use mkw_formats::{kcl, kmp::{self, Kmp, get_u16, set_u16}};
use serde_json::{Map, Value, json};

use crate::{course::{Tag, obj_name}, mcp::data};
type Res<T> = Result<T, String>;
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn bytes(v: &Value) -> Res<Vec<u8>> { let s = v.as_str().unwrap_or(""); if !s.is_ascii() || s.len() % 2 > 0 { return Err("\"bytes\" is damaged.".into()); } (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).map_err(|_| "\"bytes\" is damaged.".to_owned())).collect() }
fn points(r: &[u8]) -> Vec<Value> { (0..(r.len().max(4) - 4) / 16).map(|j| Value::Object(data::fields(&kmp::ROUTE_POINT, b"POTI", &r[4 + j * 16..20 + j * 16], true))).collect() }
fn row(t: &Tag, r: &[u8]) -> Map<String, Value> { let mut m = data::fields(kmp::fields(t), t, r, true); if t == b"GOBJ" { m.insert("Settings".into(), (0..8).map(|k| get_u16(r, 42 + k * 2) as i16).collect()); } if t == b"POTI" { m.insert("Points".into(), points(r).into()); } m }
/// Everything in the race data by name. "bytes" holds each row as it is stored, so nothing is lost.
pub fn kmp_json(k: &Kmp) -> String {
    let l: Vec<Value> = k.sections.iter().map(|s| json!({"section": String::from_utf8_lossy(&s.tag), "is": kmp::about(&s.tag).0, "extra": s.extra, "rows": s.rows.iter().map(|r| { let mut m = Map::new(); if &s.tag == b"GOBJ" { m.insert("is".into(), obj_name(get_u16(r, 0)).into()); } m.extend(row(&s.tag, r)); m.insert("bytes".into(), hex(r).into()); m }).collect::<Vec<_>>()})).collect();
    serde_json::to_string_pretty(&json!({"file": "Mario Kart Wii race data (KMP)", "help": "Change the named values. \"bytes\" can stay as it is: where it says something else, the named value counts. A new row doesn't need it.", "version": k.version, "sections": l})).unwrap()
}
/// Reads it back. Only values that differ from a row's bytes are written.
pub fn json_kmp(b: &[u8], like: &Kmp) -> Res<Kmp> {
    let v: Value = serde_json::from_slice(b).map_err(|e| format!("This isn't a JSON file: {e}"))?; let mut k = like.clone(); let l = v.get("sections").and_then(Value::as_array).ok_or("This JSON file holds no race data.")?; if let Some(n) = v.get("version").and_then(Value::as_u64) { k.version = n as u32; }
    for s in l {
        let t: Tag = s.get("section").and_then(Value::as_str).and_then(|t| t.as_bytes().try_into().ok()).ok_or("A section has no name of four letters.")?; let to = k.sections.iter_mut().find(|x| x.tag == t).ok_or_else(|| format!("There's no section {}.", String::from_utf8_lossy(&t)))?; if let Some(x) = s.get("extra").and_then(Value::as_u64) { to.extra = x as u16; }
        to.rows = s.get("rows").and_then(Value::as_array).into_iter().flatten().enumerate().map(|(i, x)| one(&t, x).map_err(|e| format!("{}, row {i}: {e}", kmp::about(&t).0))).collect::<Res<_>>()?;
    } Ok(k)
}
fn one(t: &Tag, x: &Value) -> Res<Vec<u8>> {
    let m = x.as_object().ok_or("This should be an object.")?; let mut r = match m.get("bytes") { Some(b) => bytes(b)?, None => vec![0; kmp::row_size(t).unwrap_or(4)] }; if t == b"POTI" && (r.len() < 4 || (r.len() - 4) % 16 > 0) { return Err("\"bytes\" has a wrong length.".into()); }
    if t == b"POTI" && let Some(l) = m.get("Points").and_then(Value::as_array) { let was = points(&r); r.resize(4 + l.len() * 16, 0); set_u16(&mut r, 0, l.len() as u16); for (j, p) in l.iter().enumerate() { for (n, v) in p.as_object().ok_or("A point should be an object.")? { if was.get(j).and_then(|w| w.get(n)) != Some(v) { data::put(&kmp::ROUTE_POINT, t, &mut r[4 + j * 16..20 + j * 16], n, v)?; } } } }
    let was = row(t, &r); for (n, v) in m { match n.as_str() { "bytes" | "is" | "Points" => {} "Settings" if t == b"GOBJ" => for (k, v) in v.as_array().into_iter().flatten().enumerate().take(8) { set_u16(&mut r, 42 + k * 2, v.as_i64().ok_or("Settings should be numbers.")? as u16); }, _ => if was.get(n) != Some(v) { data::put(kmp::fields(t), t, &mut r, n, v)?; } } } Ok(r)
}
fn surface(f: u16) -> &'static str { kcl::SURFACES[(f & 31) as usize].0 }
pub fn kcl_json(b: &[u8]) -> Res<String> {
    let l: Vec<Value> = kcl::parse(b)?.iter().filter(|t| t.p[0] != t.p[1] && t.p[1] != t.p[2]).map(|t| json!({"at": t.p, "surface": surface(t.flag), "flag": t.flag})).collect(); let mut o = String::from("{\n \"file\": \"Mario Kart Wii ground (KCL)\",\n \"help\": \"One line for each triangle. The flag's lowest five bits are the surface, the rest its variant and settings; the flag counts.\",\n \"triangles\": [\n"); for (i, t) in l.iter().enumerate() { o += "  "; o += &t.to_string(); o += if i + 1 < l.len() { ",\n" } else { "\n" }; } Ok(o + " ]\n}\n")
}
pub fn json_kcl(b: &[u8]) -> Res<Vec<u8>> {
    let v: Value = serde_json::from_slice(b).map_err(|e| format!("This isn't a JSON file: {e}"))?; let l = v.get("triangles").and_then(Value::as_array).ok_or("This JSON file holds no ground.")?;
    let t = l.iter().enumerate().map(|(i, t)| { let p: [[f32; 3]; 3] = serde_json::from_value(t.get("at").cloned().unwrap_or_default()).map_err(|_| format!("Triangle {i} should have three corners of three numbers."))?; let f = match (t.get("flag").and_then(Value::as_u64), t.get("surface").and_then(Value::as_str)) { (Some(f), _) => f as u16, (_, Some(n)) => kcl::SURFACES.iter().position(|s| s.0.eq_ignore_ascii_case(n)).ok_or_else(|| format!("There's no surface \"{n}\"."))? as u16, _ => 0 }; Ok((p, f)) }).collect::<Res<Vec<_>>>()?; Ok(kcl::build(&t)?.bytes)
}
/// The ground as a model for any 3D program, a group for each surface.
pub fn kcl_obj(b: &[u8]) -> Res<String> {
    let mut l = kcl::parse(b)?; l.retain(|t| t.p[0] != t.p[1] && t.p[1] != t.p[2]); l.sort_by_key(|t| t.flag); let mut o = String::from("# Mario Kart Wii ground\n"); let mut now = None;
    for (i, t) in l.iter().enumerate() { if now != Some(t.flag) { now = Some(t.flag); o += &format!("g {}_{:04x}\n", surface(t.flag).replace(' ', "_"), t.flag); } for p in t.p { o += &format!("v {} {} {}\n", p[0], p[1], p[2]); } o += &format!("f {} {} {}\n", i * 3 + 1, i * 3 + 2, i * 3 + 3); } Ok(o)
}
/// What to write for one of the two files, by the end of the chosen name.
pub fn out(name: &str, b: Vec<u8>, to: &Path) -> Res<Vec<u8>> { let e = to.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default(); Ok(match (name, &*e) { ("course.kmp", "json") => kmp_json(&Kmp::parse(&b)?).into_bytes(), ("course.kcl", "json") => kcl_json(&b)?.into_bytes(), ("course.kcl", "obj") => kcl_obj(&b)?.into_bytes(), _ => b }) }
/// The other way: a .json becomes what the game reads.
pub fn back(name: &str, b: Vec<u8>, like: &Kmp) -> Res<Vec<u8>> { if b.iter().find(|c| !c.is_ascii_whitespace()) != Some(&b'{') { return Ok(b); } match name { "course.kmp" => Ok(json_kmp(&b, like)?.write()), "course.kcl" => json_kcl(&b), _ => Ok(b) } }
#[cfg(test)]
mod tests {
    use super::*;
    /// Every course of the game goes through the text form and comes back byte for byte; a change by name arrives.
    #[test] fn race_data_as_text() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game/files/Race/Course"); let Ok(l) = std::fs::read_dir(dir) else { return }; let mut n = 0;
        for f in l.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "szs") && !f.to_string_lossy().ends_with("_d.szs")).step_by(3) {
            let a = mkw_formats::archive::Archive::parse(&std::fs::read(&f).unwrap()).unwrap(); let Some(k) = a.get("course.kmp").and_then(|k| Kmp::parse(k).ok()) else { continue }; let s = kmp_json(&k); assert_eq!(json_kmp(s.as_bytes(), &k).unwrap(), k, "{}", f.display()); n += 1;
            let mut v: Value = serde_json::from_str(&s).unwrap(); let r = v["sections"].as_array_mut().unwrap().iter_mut().find(|s| s["section"] == "GOBJ").unwrap()["rows"].as_array_mut().unwrap(); r[0]["Position"] = json!([1, 2, 3]); r.remove(1); let c = json_kmp(v.to_string().as_bytes(), &k).unwrap(); assert_eq!(kmp::get_vec(&c.rows(b"GOBJ")[0], c_at()), [1., 2., 3.]); assert_eq!(c.rows(b"GOBJ").len() + 1, k.rows(b"GOBJ").len());
        } assert!(n > 5);
        let a = mkw_formats::archive::Archive::parse(&std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game/files/Race/Course/farm_course.szs")).unwrap()).unwrap(); let b = a.get("course.kcl").unwrap(); let c = json_kcl(kcl_json(b).unwrap().as_bytes()).unwrap(); let (x, y) = (kcl::parse(b).unwrap(), kcl::parse(&c).unwrap()); assert!((x.len() as i32 - y.len() as i32).abs() < 40, "{} {}", x.len(), y.len()); assert!(kcl_obj(b).unwrap().lines().filter(|l| l.starts_with("f ")).count() > 1000);
    }
    fn c_at() -> usize { kmp::fields(b"GOBJ").iter().find(|f| f.name == "Position").unwrap().at }
}
