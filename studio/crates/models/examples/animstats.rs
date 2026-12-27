//! Prints how the game's animations are laid out. `animstats <folder>`
use mkw_formats::archive::Archive;
use mkw_models::brres::*;
use std::collections::BTreeMap;
fn main() {
    let mut c = BTreeMap::<String, (usize, String)>::new();
    for p in std::fs::read_dir(std::env::args().nth(1).unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "szs")) {
        let Ok(z) = Archive::parse(&std::fs::read(&p).unwrap()) else { continue };
        for e in &z.entries {
            let Some(d) = &e.data else { continue };
            let Ok(b) = Brres::parse(d) else { continue };
            let r = B(d);
            let w = format!("{} in {}", e.path, p.file_name().unwrap().to_string_lossy());
            let mut add = |k: String, w: String| c.entry(k).or_insert((0, w)).0 += 1;
            for f in b.list("3DModels(NW4R)") {
                let Ok(m) = Model::load(&b, Some(&f.name), &|_| None) else { continue };
                let a = &m.anims;
                for x in &m.materials {
                    let n = |i: usize| i > 1;
                    if n(a.slides.iter().filter(|s| s.tracks.iter().any(|t| t.material == x.name)).count()) { add("material in two slides".into(), format!("{w} {}", x.name)); }
                    if n(a.swaps.iter().filter(|s| s.tracks.iter().any(|t| t.material == x.name)).count()) { add("material in two swaps".into(), format!("{w} {}", x.name)); }
                    if n(a.tints.iter().filter(|s| s.tracks.iter().any(|t| t.material == x.name)).count()) { add("material in two tints".into(), format!("{w} {}", x.name)); }
                    for s in &a.slides { for t in s.tracks.iter().filter(|t| t.material == x.name) {
                        let v: Vec<f32> = t.curves[2..].iter().map(|c| c.straight(s.frames as f32).map_or(9e9, |v| v.1 - v.0)).collect();
                        if v.iter().all(|v| *v < 1e9) { add(format!("mode {} straight, whole steps: {}", s.mode, (v[0] / 360. - (v[0] / 360.).round()).abs() < 0.01 && v[1..].iter().all(|v| (v - v.round()).abs() < 0.01)), format!("{w} {} {v:?} frames {}", x.name, s.frames)); }
                        if x.tex_mode != s.mode { add("other mode than the material".into(), format!("{w} {}", x.name)); }
                    } }
                    for t in a.tints.iter().flat_map(|s| &s.tracks).filter(|t| t.material == x.name) { add(format!("tint target {} mask {:08x} {}", t.target, t.mask, if t.colours.len() == 1 { "fixed" } else { "moving" }), format!("{w} {} own {:?} reg {:?}", x.name, x.chan[0].mat, x.reg)); }
                }
                for s in &a.swaps { for t in &s.tracks { let g: Vec<f32> = t.steps.windows(2).map(|w| w[1].0 - w[0].0).collect(); add(format!("swap: even steps {}", g.windows(2).all(|x| x[0] == x[1])), format!("{w} {} {} frames {} {:?}", t.material, t.layer, s.frames, t.steps)); } }
            }
            for f in b.list("AnmClr(NW4R)") {
                // tables: gaps between their starts against the number of frames
                let s = f.at + 0x20; let n = r.u16(s).unwrap();
                let mut o = vec![];
                for (_, e) in r.dict(f.at + r.u32(f.at + 0x10).unwrap() as usize).unwrap() { let bits = r.u32(e + 4).unwrap(); let mut q = e + 8; for t in 0..11 { let fl = bits >> (t * 2) & 3; if fl & 1 == 1 { if fl & 2 == 0 { o.push(r.rel(q + 4, q + 4).unwrap()); } q += 8; } } }
                o.push(f.at + f.len); o.sort(); o.dedup();
                for g in o.windows(2) { add(format!("tint table entries minus frames: {}", (g[1] - g[0]) as i64 / 4 - n as i64), format!("{w} {} frames {n} version {}", f.name, r.u32(f.at + 8).unwrap())); }
            }
        }
    }
    for (k, (n, w)) in c { println!("{n:5} {k}   e.g. {w}"); }
}
