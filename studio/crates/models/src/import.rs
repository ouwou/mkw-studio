//! Reading and writing the files other 3D programs use: glTF (.glb, .gltf) and OBJ.
use std::collections::HashMap;
use std::path::Path;

use glam::{Mat4, Quat, Vec2, Vec3};
use serde_json::{Value, json};

use crate::anim::{Curve, Motion};
use crate::brres::Res;
use crate::mdl::Paint;
use crate::scene::*;
use crate::tex::Image;

/// What can be opened.
pub const KINDS: [&str; 3] = ["glb", "gltf", "obj"];

pub fn picture(b: &[u8]) -> Res<Image> {
    let i = image::load_from_memory(b).map_err(|e| format!("A picture can't be read: {e}"))?.to_rgba8();
    Ok(Image { w: i.width(), h: i.height(), rgba: i.into_raw() })
}
pub fn png(i: &Image) -> Res<Vec<u8>> {
    let mut o = std::io::Cursor::new(vec![]);
    image::RgbaImage::from_raw(i.w, i.h, i.rgba.clone()).ok_or("The picture is damaged.")?.write_to(&mut o, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(o.into_inner())
}
fn stem(s: &str) -> String { Path::new(s).file_stem().map_or(s.to_owned(), |x| x.to_string_lossy().into_owned()) }

pub fn open(p: &Path) -> Res<Scene> {
    let raw = std::fs::read(p).map_err(|e| format!("Couldn't open {}: {e}", p.display()))?;
    let dir = p.parent().unwrap_or(Path::new("."));
    let mut s = match p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("glb" | "gltf") => gltf(&raw, dir)?,
        Some("obj") => obj(&String::from_utf8_lossy(&raw), dir)?,
        Some("blend") => return Err("Blender's own files can't be read directly. In Blender choose File, Export, glTF 2.0, and open the .glb it saves.".into()),
        Some("fbx" | "dae" | "3ds" | "stl" | "ply") => return Err("This kind of 3D file isn't supported. Save it as glTF (.glb) or OBJ instead.".into()),
        _ => return Err("This isn't a 3D file the studio knows. Use glTF (.glb) or OBJ.".into()),
    };
    s.parts.retain(|p| !p.tris.is_empty());
    if s.parts.is_empty() && s.lines.is_empty() { return Err("There are no faces in this file.".into()); }
    if s.parts.iter().flat_map(|p| p.tris.iter().flatten()).any(|v| !v.pos.is_finite()) { return Err("Some points of this model aren't numbers. Clean it up in the program it came from.".into()); }
    Ok(s)
}

fn base64(s: &str) -> Vec<u8> {
    let (mut o, mut acc, mut n) = (vec![], 0u32, 0);
    for c in s.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, _ => continue };
        acc = acc << 6 | v as u32; n += 6;
        if n >= 8 { n -= 8; o.push((acc >> n) as u8); }
    }
    o
}
fn unescape(s: &str) -> String {
    let (b, mut o, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() { if b[i] == b'%' && let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(v); i += 3; } else { o.push(b[i]); i += 1; } }
    String::from_utf8_lossy(&o).into_owned()
}
fn beside(uri: &str, dir: &Path) -> Res<Vec<u8>> {
    if let Some(d) = uri.strip_prefix("data:") { return Ok(base64(d.split_once(',').map_or("", |x| x.1))); }
    let p = dir.join(unescape(uri));
    std::fs::read(&p).map_err(|e| format!("The model needs {}, which can't be read: {e}", p.display()))
}
struct Gltf { j: Value, bufs: Vec<Vec<u8>> }
impl Gltf {
    fn open(raw: &[u8], dir: &Path) -> Res<Self> {
        let word = |at: usize| raw.get(at..at + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap()) as usize);
        let (mut text, mut own) = (raw, None);
        if raw.starts_with(b"glTF") {
            let n = word(12);
            text = raw.get(20..20 + n).ok_or("The 3D file is cut short.")?;
            let b = 20 + n;
            own = raw.get(b + 8..(b + 8 + word(b)).min(raw.len())).map(<[u8]>::to_vec);
        }
        let j: Value = serde_json::from_slice(text).map_err(|e| format!("This glTF file can't be read: {e}"))?;
        for e in j["extensionsRequired"].as_array().into_iter().flatten().filter_map(|e| e.as_str()) {
            if e.contains("draco") || e.contains("meshopt") { return Err("This file is packed with mesh compression. Export it again with compression switched off.".into()); }
        }
        let mut bufs = vec![];
        for b in j["buffers"].as_array().into_iter().flatten() { bufs.push(match b["uri"].as_str() { Some(u) => beside(u, dir)?, None => own.take().unwrap_or_default() }); }
        Ok(Self { j, bufs })
    }
    fn n(v: &Value) -> Option<usize> { v.as_u64().map(|x| x as usize) }
    fn view(&self, i: usize) -> Option<(&[u8], usize)> {
        let v = &self.j["bufferViews"][i];
        let at = Self::n(&v["byteOffset"]).unwrap_or(0);
        Some((self.bufs.get(Self::n(&v["buffer"])?)?.get(at..at.checked_add(Self::n(&v["byteLength"])?)?)?, Self::n(&v["byteStride"]).unwrap_or(0)))
    }
    /// All rows of an accessor. Whole numbers marked as normalised come out between 0 and 1.
    fn rows(&self, i: usize) -> Res<Vec<[f32; 16]>> {
        let a = &self.j["accessors"][i];
        let bad = || String::from("The 3D file is cut short.");
        let n = Self::n(&a["count"]).ok_or_else(bad)?;
        let w = match a["type"].as_str() { Some("SCALAR") => 1, Some("VEC2") => 2, Some("VEC3") => 3, Some("VEC4" | "MAT2") => 4, Some("MAT3") => 9, _ => 16 };
        let norm = a["normalized"].as_bool().unwrap_or(false);
        let get = |view: usize, off: usize, n: usize, w: usize, ty: u64| -> Res<Vec<[f32; 16]>> {
            let (b, st) = self.view(view).ok_or_else(bad)?;
            let sz = match ty { 5120 | 5121 => 1, 5122 | 5123 => 2, _ => 4 };
            let st = if st == 0 { sz * w } else { st };
            if n > 0 && off + (n - 1) * st + sz * w > b.len() { return Err(bad()); }
            Ok((0..n).map(|r| { let mut o = [0.; 16]; for (k, x) in o.iter_mut().enumerate().take(w) { let p = off + r * st + k * sz; let d = &b[p..p + sz]; *x = match ty { 5120 => { let v = d[0] as i8 as f32; if norm { (v / 127.).max(-1.) } else { v } } 5121 => if norm { d[0] as f32 / 255. } else { d[0] as f32 }, 5122 => { let v = i16::from_le_bytes([d[0], d[1]]) as f32; if norm { (v / 32767.).max(-1.) } else { v } } 5123 => { let v = u16::from_le_bytes([d[0], d[1]]) as f32; if norm { v / 65535. } else { v } } 5125 => u32::from_le_bytes(d.try_into().unwrap()) as f32, _ => f32::from_le_bytes(d.try_into().unwrap()) }; } o }).collect())
        };
        let mut o = match Self::n(&a["bufferView"]) { Some(v) => get(v, Self::n(&a["byteOffset"]).unwrap_or(0), n, w, a["componentType"].as_u64().unwrap_or(5126))?, None if n < 1 << 26 => vec![[0.; 16]; n], None => return Err(bad()) };
        let s = &a["sparse"];
        if let Some(c) = Self::n(&s["count"]) {
            let at = |v: &Value| Self::n(&v["bufferView"]).zip(Some(Self::n(&v["byteOffset"]).unwrap_or(0))).ok_or_else(bad);
            let (iv, vv) = (at(&s["indices"])?, at(&s["values"])?);
            let idx = get(iv.0, iv.1, c, 1, s["indices"]["componentType"].as_u64().unwrap_or(5123))?;
            for (i, v) in idx.iter().zip(get(vv.0, vv.1, c, w, a["componentType"].as_u64().unwrap_or(5126))?) { if let Some(x) = o.get_mut(i[0] as usize) { *x = v; } }
        }
        Ok(o)
    }
    /// Face numbers, exact even above the 16 million a float can count.
    fn index(&self, i: usize) -> Res<Vec<u32>> { Ok(self.rows(i)?.iter().map(|r| r[0] as u32).collect()) }
    fn place(node: &Value) -> Mat4 {
        let f = |v: &Value, d: &[f32]| -> Vec<f32> { v.as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.) as f32).collect::<Vec<_>>()).filter(|a| a.len() == d.len()).unwrap_or(d.to_vec()) };
        if node["matrix"].is_array() { return Mat4::from_cols_slice(&f(&node["matrix"], &Mat4::IDENTITY.to_cols_array())); }
        let (t, r, s) = (f(&node["translation"], &[0.; 3]), f(&node["rotation"], &[0., 0., 0., 1.]), f(&node["scale"], &[1.; 3]));
        Mat4::from_scale_rotation_translation(Vec3::from_slice(&s), Quat::from_slice(&r).normalize(), Vec3::from_slice(&t))
    }
}
/// One node of a file: where it sits, and where it sat when a body was hung on it.
pub struct Knot { pub name: String, pub parent: Option<usize>, pub rest: (Vec3, Quat, Vec3), pub bind: Option<Mat4> }
/// What happens to one node over time. `kind` 0 size, 1 turn, 2 place; `way` 0 straight, 1 jumps, 2 curves.
pub struct Go { pub node: usize, pub kind: usize, pub way: u8, pub times: Vec<f32>, pub values: Vec<[f32; 4]> }
pub struct Clip { pub name: String, pub length: f32, pub ways: Vec<Go> }
/// Every animation of a file.
pub struct Takes { pub nodes: Vec<Knot>, pub clips: Vec<Clip>, order: Vec<usize> }
impl Go {
    fn at(&self, t: f32) -> [f32; 4] {
        let n = self.times.len(); let v = |i: usize| if self.way == 2 { self.values[i * 3 + 1] } else { self.values[i] }; let i = self.times.partition_point(|x| *x <= t); if i == 0 { return v(0); } if i >= n { return v(n - 1); }
        let (a, b) = (i - 1, i); let d = self.times[b] - self.times[a]; let k = if d > 0. { (t - self.times[a]) / d } else { 0. }; let (x, y) = (v(a), v(b));
        match self.way { 1 => x, 2 => { let (m, o) = (self.values[a * 3 + 2], self.values[b * 3]); let (k2, k3) = (k * k, k * k * k); let r: [f32; 4] = std::array::from_fn(|i| (2. * k3 - 3. * k2 + 1.) * x[i] + d * (k3 - 2. * k2 + k) * m[i] + (3. * k2 - 2. * k3) * y[i] + d * (k3 - k2) * o[i]); r }
            _ if self.kind == 1 => Quat::from_array(x).normalize().slerp(Quat::from_array(y).normalize(), k).to_array(), _ => std::array::from_fn(|i| x[i] + (y[i] - x[i]) * k) }
    }
}
impl Takes {
    /// Where every node is at a moment of an animation, or at rest.
    pub fn world(&self, clip: Option<usize>, t: f32) -> Vec<Mat4> {
        let mut l: Vec<_> = self.nodes.iter().map(|n| n.rest).collect(); for g in clip.into_iter().flat_map(|c| &self.clips[c].ways) { let v = g.at(t); let r = &mut l[g.node]; match g.kind { 0 => r.0 = Vec3::new(v[0], v[1], v[2]), 1 => r.1 = Quat::from_array(v).normalize(), _ => r.2 = Vec3::new(v[0], v[1], v[2]) } }
        let mut w = vec![Mat4::IDENTITY; l.len()]; for i in &self.order { let (s, r, t) = l[*i]; let m = Mat4::from_scale_rotation_translation(s, r, t); w[*i] = self.nodes[*i].parent.map_or(m, |p| w[p] * m); } w
    }
}
/// Reads the animations of a .glb or .gltf file.
pub fn takes(raw: &[u8], dir: &Path) -> Res<Takes> {
    let g = Gltf::open(raw, dir)?; let j = &g.j; let l = j["nodes"].as_array().cloned().unwrap_or_default(); let mut nodes: Vec<Knot> = l.iter().enumerate().map(|(i, n)| { let (s, r, t) = Gltf::place(n).to_scale_rotation_translation(); Knot { name: n["name"].as_str().map_or(format!("node_{i}"), String::from), parent: None, rest: (s, r.normalize(), t), bind: None } }).collect();
    for (i, n) in l.iter().enumerate() { for c in n["children"].as_array().into_iter().flatten().filter_map(Gltf::n) { if c < nodes.len() && c != i { nodes[c].parent = Some(i); } } }
    let mut order = vec![]; let mut todo: Vec<usize> = (0..nodes.len()).filter(|i| nodes[*i].parent.is_none()).collect(); while let Some(i) = todo.pop() { order.push(i); todo.extend((0..nodes.len()).filter(|k| nodes[*k].parent == Some(i))); }
    for k in j["skins"].as_array().into_iter().flatten() { let Some(m) = Gltf::n(&k["inverseBindMatrices"]) else { continue }; for (n, m) in k["joints"].as_array().into_iter().flatten().filter_map(Gltf::n).zip(g.rows(m)?) { if let Some(n) = nodes.get_mut(n) { let m = Mat4::from_cols_array(&m); if m.determinant().abs() > 1e-20 { n.bind = Some(m.inverse()); } } } }
    let mut clips = vec![]; for (i, a) in j["animations"].as_array().into_iter().flatten().enumerate() {
        let mut ways = vec![]; for c in a["channels"].as_array().into_iter().flatten() {
            let Some(node) = Gltf::n(&c["target"]["node"]).filter(|n| *n < nodes.len()) else { continue }; let kind = match c["target"]["path"].as_str() { Some("scale") => 0, Some("rotation") => 1, Some("translation") => 2, _ => continue }; let Some(s) = Gltf::n(&c["sampler"]).map(|s| &a["samplers"][s]) else { continue }; let (Some(i), Some(o)) = (Gltf::n(&s["input"]), Gltf::n(&s["output"])) else { continue };
            let times: Vec<f32> = g.rows(i)?.iter().map(|r| r[0]).collect(); let values: Vec<[f32; 4]> = g.rows(o)?.iter().map(|r| [r[0], r[1], r[2], r[3]]).collect(); let way = match s["interpolation"].as_str() { Some("STEP") => 1, Some("CUBICSPLINE") => 2, _ => 0 }; if times.is_empty() || values.len() < times.len() * if way == 2 { 3 } else { 1 } { continue; } ways.push(Go { node, kind, way, times, values });
        }
        // some programs start later than zero
        let from = ways.iter().map(|w| w.times[0]).fold(f32::MAX, f32::min); if ways.is_empty() { continue; } for w in &mut ways { for t in &mut w.times { *t -= from; } } let length = ways.iter().map(|w| *w.times.last().unwrap()).fold(0., f32::max); clips.push(Clip { name: a["name"].as_str().map_or(format!("move{}", i + 1), String::from), length, ways });
    }
    Ok(Takes { nodes, clips, order })
}
pub fn gltf(raw: &[u8], dir: &Path) -> Res<Scene> {
    let g = Gltf::open(raw, dir)?;
    let j = &g.j;
    let mut s = Scene::default();
    let mut seen = std::collections::HashSet::new();
    for (i, p) in j["images"].as_array().into_iter().flatten().enumerate() {
        let b = match (p["uri"].as_str(), Gltf::n(&p["bufferView"])) { (Some(u), _) => beside(u, dir), (_, Some(v)) => g.view(v).map(|x| x.0.to_vec()).ok_or("The 3D file is cut short.".into()), _ => Err("no data".into()) };
        let base = p["name"].as_str().filter(|n| !n.is_empty()).or(p["uri"].as_str().filter(|u| !u.starts_with("data:"))).map_or(format!("picture_{i}"), |n| if n.contains('.') { stem(n) } else { n.into() });
        let mut name = clean(&unescape(&base), 32); let n = name.clone(); let mut k = 2;
        while !seen.insert(name.clone()) { name = format!("{n}_{k}"); k += 1; }
        // a picture nobody can read shouldn't cost the whole model
        s.pics.push((name, b.and_then(|b| picture(&b)).unwrap_or(Image::plain(8, 8, [255, 0, 255, 255]))));
    }
    let mut moves = vec![];
    for m in j["materials"].as_array().into_iter().flatten() {
        let p = &m["pbrMetallicRoughness"];
        let old = &m["extensions"]["KHR_materials_pbrSpecularGlossiness"];
        let t = [&p["baseColorTexture"], &old["diffuseTexture"], &m["emissiveTexture"]].into_iter().find(|t| t["index"].is_u64()).unwrap_or(&Value::Null);
        let tex = Gltf::n(&t["index"]).map(|i| &j["textures"][i]);
        let pic = tex.and_then(|t| Gltf::n(&t["source"]).or(Gltf::n(&t["extensions"]["EXT_texture_webp"]["source"])));
        let smp = tex.and_then(|t| Gltf::n(&t["sampler"])).map(|i| &j["samplers"][i]);
        let wrap = ["wrapS", "wrapT"].map(|k| match smp.and_then(|s| s[k].as_u64()) { Some(33071) => 0, Some(33648) => 2, _ => 1 });
        let c = p["baseColorFactor"].as_array().or(old["diffuseFactor"].as_array()).map_or([1.; 4], |a| std::array::from_fn(|i| a.get(i).and_then(|x| x.as_f64()).unwrap_or(1.) as f32));
        // colours in the file are linear, the game's aren't
        let c = [srgb(c[0]), srgb(c[1]), srgb(c[2]), c[3]];
        let clear = match m["alphaMode"].as_str() { Some("BLEND") => Some(2), Some("MASK") => Some(1), _ => Some(0) };
        let x = &t["extensions"]["KHR_texture_transform"];
        let v2 = |v: &Value, d: f32| Vec2::from(std::array::from_fn(|i| v[i].as_f64().map_or(d, |x| x as f32)));
        moves.push((Gltf::n(&x["texCoord"]).or(Gltf::n(&t["texCoord"])).unwrap_or(0), v2(&x["offset"], 0.), v2(&x["scale"], 1.), x["rotation"].as_f64().unwrap_or(0.) as f32));
        let n = s.mats.len();
        s.mats.push(Mat { name: m["name"].as_str().map_or(format!("material_{n}"), String::from), pic: pic.filter(|p| *p < s.pics.len()), colour: c, paint: Paint { both: m["doubleSided"].as_bool().unwrap_or(false), wrap, ..Default::default() }, clear });
    }
    // ---- places of everything
    let nodes = j["nodes"].as_array().cloned().unwrap_or_default();
    let mut parent = vec![None; nodes.len()];
    for (i, n) in nodes.iter().enumerate() { for c in n["children"].as_array().into_iter().flatten().filter_map(Gltf::n) { if c < nodes.len() && c != i { parent[c] = Some(i); } } }
    let world: Vec<Mat4> = (0..nodes.len()).map(|i| { let (mut m, mut p, mut k) = (Gltf::place(&nodes[i]), parent[i], 0); while let Some(q) = p { m = Gltf::place(&nodes[q]) * m; p = parent[q]; k += 1; if k > nodes.len() { break; } } m }).collect();
    let mut shown = vec![false; nodes.len()];
    let sc = &j["scenes"][Gltf::n(&j["scene"]).unwrap_or(0)]["nodes"];
    let mut todo: Vec<usize> = if sc.is_array() { sc.as_array().unwrap().iter().filter_map(Gltf::n).collect() } else { (0..nodes.len()).collect() };
    while let Some(i) = todo.pop() { if i < shown.len() && !shown[i] { shown[i] = true; todo.extend(nodes[i]["children"].as_array().into_iter().flatten().filter_map(Gltf::n)); } }
    let mut joint: HashMap<usize, usize> = HashMap::new();
    for k in j["skins"].as_array().into_iter().flatten() { for n in k["joints"].as_array().into_iter().flatten().filter_map(Gltf::n).filter(|n| *n < nodes.len()) { joint.entry(n).or_insert_with(|| { s.joints.push(Joint { name: nodes[n]["name"].as_str().unwrap_or("bone").into(), parent: None, world: world[n] }); s.joints.len() - 1 }); } }
    for (n, i) in &joint { let mut p = parent[*n]; while let Some(q) = p { if let Some(k) = joint.get(&q) { s.joints[*i].parent = Some(*k); break; } p = parent[q]; } }
    for (ni, node) in nodes.iter().enumerate().filter(|(i, _)| shown[*i]) {
        let name = node["name"].as_str().unwrap_or("part");
        let Some(mesh) = Gltf::n(&node["mesh"]).map(|m| &j["meshes"][m]) else { if !joint.contains_key(&ni) && !node["camera"].is_u64() { s.spots.push((name.into(), world[ni])); } continue };
        let skin = Gltf::n(&node["skin"]).map(|k| &j["skins"][k]);
        let bones: Vec<usize> = skin.and_then(|k| k["joints"].as_array()).into_iter().flatten().filter_map(Gltf::n).map(|n| joint.get(&n).copied().unwrap_or(0)).collect();
        let bind: Vec<Mat4> = match skin.and_then(|k| Gltf::n(&k["inverseBindMatrices"])) { Some(a) => g.rows(a)?.iter().map(Mat4::from_cols_array).collect(), None => vec![Mat4::IDENTITY; bones.len()] };
        let pull: Vec<Mat4> = bones.iter().zip(&bind).map(|(b, i)| s.joints[*b].world * *i).collect();
        for p in mesh["primitives"].as_array().into_iter().flatten() {
            let at = &p["attributes"];
            let get = |k: &str| Gltf::n(&at[k]).map(|i| g.rows(i)).transpose();
            let Some(pos) = get("POSITION")? else { continue };
            let mat = match Gltf::n(&p["material"]).filter(|m| *m < s.mats.len()) { Some(m) => m, None => { let m = s.mat(Mat { clear: Some(0), ..Mat::plain("no_material", [0.8, 0.8, 0.8, 1.]) }); while moves.len() < s.mats.len() { moves.push((0, Vec2::ZERO, Vec2::ONE, 0.)); } m } };
            let (set, off, size, turn) = moves[mat];
            let (nrm, uv, col, jo, we) = (get("NORMAL")?, get(&format!("TEXCOORD_{set}"))?, get("COLOR_0")?, get("JOINTS_0")?, get("WEIGHTS_0")?);
            let m = world[ni]; let nm = m.inverse().transpose();
            let pts: Vec<Point> = pos.iter().enumerate().map(|(i, v)| {
                let mut q = Point { pos: Vec3::new(v[0], v[1], v[2]), ..Default::default() };
                let n = nrm.as_ref().and_then(|n| n.get(i)).map_or(Vec3::ZERO, |n| Vec3::new(n[0], n[1], n[2]));
                if let (Some(a), Some(w)) = (jo.as_ref().and_then(|x| x.get(i)), we.as_ref().and_then(|x| x.get(i))) && !bones.is_empty() {
                    let sum: f32 = w[..4].iter().sum::<f32>().max(1e-6);
                    let mut all = Mat4::ZERO;
                    for k in 0..4 { let b = (a[k] as usize).min(bones.len() - 1); q.bones[k] = (bones[b] as u16, w[k] / sum); all += pull[b] * (w[k] / sum); }
                    q.pos = all.transform_point3(q.pos); q.nrm = all.transform_vector3(n).normalize_or(Vec3::ZERO);
                } else { q.pos = m.transform_point3(q.pos); q.nrm = nm.transform_vector3(n).normalize_or(Vec3::ZERO); }
                if let Some(u) = uv.as_ref().and_then(|u| u.get(i)) { let u = Vec2::new(u[0], u[1]) * size; let (sn, cs) = turn.sin_cos(); q.uv = Vec2::new(u.x * cs + u.y * sn, u.y * cs - u.x * sn) + off; }
                if let Some(c) = col.as_ref().and_then(|c| c.get(i)) { let three = j["accessors"][Gltf::n(&at["COLOR_0"]).unwrap()]["type"] == "VEC3"; q.col = std::array::from_fn(|k| if k == 3 { if three { 255 } else { (c[3].clamp(0., 1.) * 255. + 0.5) as u8 } } else { (srgb(c[k]) * 255. + 0.5) as u8 }); }
                q
            }).collect();
            let idx = match Gltf::n(&p["indices"]) { Some(i) => g.index(i)?, None => (0..pts.len() as u32).collect() };
            let mode = p["mode"].as_u64().unwrap_or(4);
            if mode < 4 { if mode > 0 { s.lines.push((name.into(), chain(&pts, &idx, mode))); } continue; }
            let mut tris = vec![];
            let mut t = |a: u32, b: u32, c: u32| { let v = [a, b, c].map(|i| pts.get(i as usize).copied()); if let [Some(a), Some(b), Some(c)] = v { let f = (b.pos - a.pos).cross(c.pos - a.pos); if f.length_squared() > 0. { let f = f.normalize_or(Vec3::Y); tris.push([a, b, c].map(|v| if v.nrm == Vec3::ZERO { Point { nrm: f, ..v } } else { v })); } } };
            match mode { 5 => (2..idx.len()).for_each(|i| if i % 2 == 0 { t(idx[i - 2], idx[i - 1], idx[i]) } else { t(idx[i - 1], idx[i - 2], idx[i]) }), 6 => (2..idx.len()).for_each(|i| t(idx[0], idx[i - 1], idx[i])), _ => idx.chunks_exact(3).for_each(|c| t(c[0], c[1], c[2])) }
            if m.determinant() < 0. { for t in &mut tris { t.swap(1, 2); } }
            s.parts.push(Part { name: name.into(), mat, tris });
        }
    }
    Ok(s)
}
/// Puts loose edges in order, end to end.
fn chain(p: &[Point], idx: &[u32], mode: u64) -> Vec<Vec3> {
    let at = |i: u32| p.get(i as usize).map_or(Vec3::ZERO, |p| p.pos);
    if mode != 1 { return idx.iter().map(|i| at(*i)).collect(); }
    let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
    for e in idx.chunks_exact(2) { next.entry(e[0]).or_default().push(e[1]); next.entry(e[1]).or_default().push(e[0]); }
    let Some(first) = idx.iter().copied().find(|i| next[i].len() == 1).or(idx.first().copied()) else { return vec![] };
    let (mut o, mut seen, mut now) = (vec![], std::collections::HashSet::new(), first);
    loop { o.push(at(now)); seen.insert(now); match next[&now].iter().find(|n| !seen.contains(n)) { Some(n) => now = *n, None => break } }
    o
}
fn kind(clear: u8) -> &'static str { ["OPAQUE", "MASK", "BLEND"][clear.min(2) as usize] }
fn srgb(c: f32) -> f32 { let c = c.clamp(0., 1.); if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1. / 2.4) - 0.055 } }
fn linear(c: f32) -> f32 { if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }

pub fn obj(text: &str, dir: &Path) -> Res<Scene> {
    let mut s = Scene::default();
    let (mut v, mut vt, mut vn): (Vec<(Vec3, [u8; 4])>, Vec<Vec2>, Vec<Vec3>) = Default::default();
    let (mut name, mut mat) = (String::from("part"), None::<usize>);
    let nums = |s: &str| -> Vec<f32> { s.split_whitespace().map_while(|x| x.parse().ok()).collect() };
    for line in text.replace("\\\n", " ").replace("\\\r\n", " ").lines() {
        let line = line.trim();
        let (k, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        match k {
            "v" => { let n = nums(rest); if n.len() < 3 { return Err("A point in this OBJ file can't be read.".into()); } let c = if n.len() >= 6 { [n[3], n[4], n[5], 1.].map(|x| (x.clamp(0., 1.) * 255. + 0.5) as u8) } else { [255; 4] }; v.push((Vec3::new(n[0], n[1], n[2]), c)); }
            "vt" => { let n = nums(rest); vt.push(Vec2::new(n.first().copied().unwrap_or(0.), 1. - n.get(1).copied().unwrap_or(0.))); }
            "vn" => { let n = nums(rest); vn.push(if n.len() > 2 { Vec3::new(n[0], n[1], n[2]).normalize_or(Vec3::Y) } else { Vec3::Y }); }
            "o" | "g" if !rest.is_empty() => name = rest.into(),
            "mtllib" => if let Ok(b) = std::fs::read(dir.join(rest)) { mtl(&String::from_utf8_lossy(&b), dir, &mut s); },
            "usemtl" => mat = Some(s.mat(Mat::plain(rest, [1.; 4]))),
            "f" => {
                let pick = |x: &str, n: usize| -> Option<usize> { let i: i64 = x.parse().ok()?; let i = if i < 0 { n as i64 + i } else { i - 1 }; (i >= 0 && (i as usize) < n).then_some(i as usize) };
                let mut c = vec![];
                for w in rest.split_whitespace() {
                    let mut p = w.split('/');
                    let i = p.next().and_then(|x| pick(x, v.len())).ok_or("A face in this OBJ file points at a point that isn't there.")?;
                    let u = p.next().and_then(|x| pick(x, vt.len()));
                    let n = p.next().and_then(|x| pick(x, vn.len()));
                    c.push(Point { pos: v[i].0, col: v[i].1, uv: u.map_or(Vec2::ZERO, |u| vt[u]), nrm: n.map_or(Vec3::ZERO, |n| vn[n]), ..Default::default() });
                }
                let m = match mat { Some(m) => m, None => s.mat(Mat::plain("no_material", [0.8, 0.8, 0.8, 1.])) };
                let i = s.part(&name, m);
                for k in 2..c.len() { let mut t = [c[0], c[k - 1], c[k]]; let f = (t[1].pos - t[0].pos).cross(t[2].pos - t[0].pos); if f.length_squared() > 0. { for x in &mut t { if x.nrm == Vec3::ZERO { x.nrm = f.normalize_or(Vec3::Y); } } s.parts[i].tris.push(t); } }
            }
            "l" => { let l: Vec<Vec3> = rest.split_whitespace().filter_map(|w| w.split('/').next()?.parse::<usize>().ok()).filter_map(|i| v.get(i.checked_sub(1)?).map(|x| x.0)).collect(); match s.lines.last_mut().filter(|x| x.0 == name && x.1.last() == l.first()) { Some(x) => x.1.extend(&l[1..]), None => s.lines.push((name.clone(), l)) } }
            _ => {}
        }
    }
    Ok(s)
}
fn mtl(text: &str, dir: &Path, s: &mut Scene) {
    let mut now = None;
    for line in text.lines() {
        let line = line.trim();
        let (k, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        if k == "newmtl" { now = Some(s.mat(Mat::plain(rest, [1.; 4]))); continue; }
        let Some(m) = now else { continue };
        let f = || rest.split_whitespace().filter_map(|x| x.parse::<f32>().ok()).collect::<Vec<_>>();
        match k {
            "Kd" => if let [r, g, b] = f()[..] { s.mats[m].colour[..3].copy_from_slice(&[r, g, b]); },
            "d" => if let Some(a) = f().first() { s.mats[m].colour[3] = *a; },
            "Tr" => if let Some(a) = f().first() { s.mats[m].colour[3] = 1. - a; },
            "map_Kd" => {
                // options come first, the name may hold spaces
                let tail = |n: usize| rest.splitn(n + 1, char::is_whitespace).last().unwrap_or("").trim();
                let file = (0..8).map(tail).find(|t| !t.starts_with('-') && dir.join(t.replace('\\', "/")).is_file());
                if let Some(t) = file && let Ok(i) = std::fs::read(dir.join(t.replace('\\', "/"))).map_err(|e| e.to_string()).and_then(|b| picture(&b)) { let n = clean(&stem(&t.replace('\\', "/")), 32); let p = s.pic(&n, i); s.mats[m].pic = Some(p); s.mats[m].colour[..3].fill(1.); }
            }
            _ => {}
        }
    }
}

// ---- writing
/// A .glb any 3D program opens: shapes, pictures, point colours and bones.
pub fn write_glb(s: &Scene) -> Res<Vec<u8>> { write_moving(s, &[], 1.) }
/// The same with movements. `size` is how much the scene was made smaller or bigger before.
pub fn write_moving(s: &Scene, moves: &[Motion], size: f32) -> Res<Vec<u8>> {
    let (mut bin, mut views, mut acc) = (Vec::<u8>::new(), vec![], vec![]);
    let mut store = |bin: &mut Vec<u8>, b: &[u8]| { while bin.len() % 4 != 0 { bin.push(0); } let at = bin.len(); bin.extend(b); views.push(json!({"buffer": 0, "byteOffset": at, "byteLength": b.len()})); views.len() - 1 };
    let mut images = vec![];
    for (n, i) in &s.pics { let v = store(&mut bin, &png(i)?); images.push(json!({"name": n, "mimeType": "image/png", "bufferView": v})); }
    let mats: Vec<Value> = s.mats.iter().map(|m| {
        let c = m.colour;
        let clear = m.clear.unwrap_or(m.pic.map_or(if c[3] < 0.98 { 2 } else { 0 }, |p| s.pics[p].1.clearness()));
        let mut p = json!({"baseColorFactor": [linear(c[0]), linear(c[1]), linear(c[2]), c[3]], "metallicFactor": 0, "roughnessFactor": 1});
        if let Some(i) = m.pic { p["baseColorTexture"] = json!({"index": i * 9 + (m.paint.wrap[0].min(2) * 3 + m.paint.wrap[1].min(2)) as usize}); }
        json!({"name": m.name, "pbrMetallicRoughness": p, "doubleSided": m.paint.both, "alphaMode": kind(clear)})
    }).collect();
    let mode = |w: usize| [33071, 10497, 33648][w];
    let samplers: Vec<Value> = (0..9).map(|k| json!({"wrapS": mode(k / 3), "wrapT": mode(k % 3)})).collect();
    let textures: Vec<Value> = (0..s.pics.len() * 9).map(|k| json!({"source": k / 9, "sampler": k % 9})).collect();
    let skinned = s.joints.len() > 1 && s.parts.iter().any(|p| p.tris.iter().flatten().any(|v| v.bones[0].1 > 0.));
    let (mut meshes, mut nodes) = (vec![], vec![]);
    let mut roots = vec![];
    if skinned {
        for (i, j) in s.joints.iter().enumerate() {
            let l = j.parent.map_or(j.world, |p| s.joints[p].world.inverse() * j.world);
            let (sc, r, t) = l.to_scale_rotation_translation();
            let kids: Vec<usize> = (0..s.joints.len()).filter(|k| s.joints[*k].parent == Some(i)).collect();
            let mut n = json!({"name": j.name, "translation": t.to_array(), "rotation": r.normalize().to_array(), "scale": sc.to_array()});
            if !kids.is_empty() { n["children"] = json!(kids); }
            if j.parent.is_none() { roots.push(i); }
            nodes.push(n);
        }
    }
    let flat = |l: &mut dyn Iterator<Item = f32>| -> Vec<u8> { l.flat_map(|x| x.to_le_bytes()).collect() };
    for p in s.parts.iter().filter(|p| !p.tris.is_empty()) {
        let (mut list, mut find, mut idx) = (vec![], HashMap::new(), Vec::<u32>::new());
        for v in p.tris.iter().flatten() {
            let k = (v.pos.to_array().map(f32::to_bits), v.nrm.to_array().map(f32::to_bits), v.uv.to_array().map(f32::to_bits), v.col, v.bones.map(|b| (b.0, b.1.to_bits())));
            idx.push(*find.entry(k).or_insert_with(|| { list.push(*v); list.len() as u32 - 1 }));
        }
        let (lo, hi) = list.iter().fold((Vec3::MAX, Vec3::MIN), |a, v| (a.0.min(v.pos), a.1.max(v.pos)));
        let mut add = |b: Vec<u8>, ty: u32, kind: &str, n: usize, norm: bool| { let v = store(&mut bin, &b); let mut a = json!({"bufferView": v, "componentType": ty, "type": kind, "count": n, "normalized": norm}); if acc.len() % 100_000 == 99_999 { a["name"] = json!(""); } acc.push(a); acc.len() - 1 };
        let n = list.len();
        let pos = add(flat(&mut list.iter().flat_map(|v| v.pos.to_array())), 5126, "VEC3", n, false);
        let mut at = json!({"POSITION": pos});
        at["NORMAL"] = json!(add(flat(&mut list.iter().flat_map(|v| v.nrm.normalize_or(Vec3::Y).to_array())), 5126, "VEC3", n, false));
        at["TEXCOORD_0"] = json!(add(flat(&mut list.iter().flat_map(|v| v.uv.to_array())), 5126, "VEC2", n, false));
        if list.iter().any(|v| v.col != [255; 4]) { at["COLOR_0"] = json!(add(flat(&mut list.iter().flat_map(|v| { let c = v.col.map(|x| x as f32 / 255.); [linear(c[0]), linear(c[1]), linear(c[2]), c[3]] })), 5126, "VEC4", n, false)); }
        if skinned {
            at["JOINTS_0"] = json!(add(list.iter().flat_map(|v| v.bones.iter().flat_map(|b| b.0.to_le_bytes()).collect::<Vec<_>>()).collect(), 5123, "VEC4", n, false));
            at["WEIGHTS_0"] = json!(add(flat(&mut list.iter().flat_map(|v| v.bones.map(|b| b.1))), 5126, "VEC4", n, false));
        }
        let ix = add(idx.iter().flat_map(|i| i.to_le_bytes()).collect(), 5125, "SCALAR", idx.len(), false);
        acc[pos]["min"] = json!(lo.to_array()); acc[pos]["max"] = json!(hi.to_array());
        meshes.push(json!({"name": p.name, "primitives": [{"attributes": at, "indices": ix, "material": p.mat}]}));
        let mut node = json!({"name": p.name, "mesh": meshes.len() - 1});
        if skinned { node["skin"] = json!(0); }
        roots.push(nodes.len()); nodes.push(node);
    }
    let mut j = json!({"asset": {"version": "2.0", "generator": "Mario Kart Wii Studio"}, "scene": 0, "scenes": [{"nodes": roots}], "nodes": nodes, "meshes": meshes, "materials": mats, "samplers": samplers, "accessors": acc});
    if skinned {
        let inv = store(&mut bin, &flat(&mut s.joints.iter().flat_map(|x| x.world.inverse().to_cols_array())));
        let a = j["accessors"].as_array_mut().unwrap(); a.push(json!({"bufferView": inv, "componentType": 5126, "type": "MAT4", "count": s.joints.len()}));
        let a = a.len() - 1;
        let mut all = vec![]; for m in moves {
            let n = m.frames as usize; let mut time = |bin: &mut Vec<u8>, j: &mut Value, t: Vec<f32>| { let v = store(bin, &flat(&mut t.iter().copied())); let a = j["accessors"].as_array_mut().unwrap(); a.push(json!({"bufferView": v, "componentType": 5126, "type": "SCALAR", "count": t.len(), "min": [t[0]], "max": [t[t.len() - 1]]})); a.len() - 1 };
            let (each, ends) = (time(&mut bin, &mut j, (0..=n).map(|f| f as f32 / 60.).collect()), time(&mut bin, &mut j, vec![0., n.max(1) as f32 / 60.])); let (mut ch, mut sm) = (vec![], vec![]);
            for t in &m.tracks { let Some(i) = s.joints.iter().position(|x| x.name == t.bone) else { continue }; for (g, c) in t.curves.iter().enumerate() { let Some(c) = c else { continue };
                let still = c.iter().all(|c| matches!(c, Curve::Fixed(_))); let at: Vec<f32> = if still { vec![0., n as f32] } else { (0..=n).map(|f| f as f32).collect() }; let mut was = Quat::IDENTITY;
                let v: Vec<f32> = at.iter().flat_map(|f| { let v = Vec3::new(c[0].at(*f), c[1].at(*f), c[2].at(*f)); match g { 1 => { let r = v * (std::f32::consts::PI / 180.); let mut q = Quat::from_euler(glam::EulerRot::ZYX, r.z, r.y, r.x); if q.dot(was) < 0. { q = -q; } was = q; q.to_array().to_vec() } 2 => (v * size).to_array().to_vec(), _ => v.to_array().to_vec() } }).collect();
                let o = store(&mut bin, &flat(&mut v.iter().copied())); let a = j["accessors"].as_array_mut().unwrap(); a.push(json!({"bufferView": o, "componentType": 5126, "type": if g == 1 { "VEC4" } else { "VEC3" }, "count": at.len()})); sm.push(json!({"input": if still { ends } else { each }, "output": a.len() - 1, "interpolation": "LINEAR"})); ch.push(json!({"sampler": sm.len() - 1, "target": {"node": i, "path": (["scale", "rotation", "translation"][g])}})); } }
            if !ch.is_empty() { all.push(json!({"name": m.name, "channels": ch, "samplers": sm})); }
        }
        if !all.is_empty() { j["animations"] = json!(all); }
        j["skins"] = json!([{"joints": (0..s.joints.len()).collect::<Vec<_>>(), "inverseBindMatrices": a}]);
    }
    if !images.is_empty() { j["images"] = json!(images); j["textures"] = json!(textures); }
    while bin.len() % 4 != 0 { bin.push(0); }
    j["bufferViews"] = json!(views); j["buffers"] = json!([{"byteLength": bin.len()}]);
    let mut t = serde_json::to_vec(&j).map_err(|e| e.to_string())?;
    while t.len() % 4 != 0 { t.push(b' '); }
    let mut o = b"glTF".to_vec();
    for v in [2, 28 + t.len() + bin.len(), t.len()] { o.extend((v as u32).to_le_bytes()); }
    o.extend(b"JSON"); o.extend(&t); o.extend((bin.len() as u32).to_le_bytes()); o.extend(b"BIN\0"); o.extend(&bin);
    Ok(o)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::brres::{Brres, Model};
    fn thing() -> Scene {
        let mut s = Scene::default();
        let p = s.pic("dots", Image { w: 16, h: 16, rgba: (0..256).flat_map(|i| [i as u8, 90, 200, 255]).collect() });
        let a = s.mat(Mat { pic: Some(p), ..Mat::plain("wood", [1.; 4]) });
        let b = s.mat(Mat::plain("red paint", [1., 0., 0., 1.]));
        s.cube("crate", a, Mat4::from_translation(Vec3::Y * 50.), Vec3::splat(100.), 50.);
        s.column("post", b, Mat4::IDENTITY, 20., 10., 300., 8, 100.);
        s
    }
    #[test]
    fn a_scene_goes_out_and_comes_back() {
        let s = thing();
        let t = gltf(&write_glb(&s).unwrap(), Path::new(".")).unwrap();
        assert_eq!((t.tris(), t.parts.len(), t.pics.len()), (s.tris(), 2, 1));
        assert_eq!(t.bounds(), s.bounds());
        assert_eq!(t.mats[1].name, "red paint");
        assert!((t.mats[1].colour[0] - 1.).abs() < 0.01 && t.pics[0].1.rgba == s.pics[0].1.rgba);
    }
    #[test]
    fn a_scene_becomes_a_game_model_and_back() {
        let s = thing();
        let b = Brres::parse(&s.brres("course", 512).unwrap()).unwrap();
        let m = Model::load(&b, None, &|_| None).unwrap();
        assert!(m.missing.is_empty() && m.index.len() == s.tris() * 3, "{:?} {} {}", m.missing, m.index.len(), s.tris() * 3);
        let t = Scene::from_brres(&b, None).unwrap();
        assert_eq!((t.tris(), t.bounds()), (s.tris(), s.bounds()));
        assert_eq!(t.parts[1].tris[0][0].col, [255, 0, 0, 255]);
    }
    #[test]
    fn obj_files_open() {
        let s = obj("o box\nv 0 0 0\nv 1 0 0\nv 1 0 -1\nv 0 0 -1\nvt 0 0\nvt 1 1\nusemtl grass\nf 1/1 2/1 3/2 4/2\nf -4 -3 -2\n", Path::new(".")).unwrap();
        assert_eq!((s.tris(), s.mats[0].name.as_str(), s.parts[0].tris[0][0].nrm), (3, "grass", Vec3::Y));
        assert!(obj("v 0 0 0\nf 1 2 3\n", Path::new(".")).is_err());
    }
}
