//! Turns a material's own shading steps (the Wii's TEV unit) into a shader for the PC's graphics card.
use std::fmt::Write;

use crate::brres::Material;

const HEAD: &str = r#"
struct View { clip: mat4x4<f32>, look: mat4x4<f32>, eye: vec4<f32>, opt: vec4<f32>, fog: vec4<f32>, fogc: vec4<f32>, lamp: array<vec4<f32>, 16>, light: array<vec4<f32>, 16>, around: array<vec4<f32>, 16> };
struct Mat { reg: array<vec4<f32>, 4>, kon: array<vec4<f32>, 4>, mat: array<vec4<f32>, 2>, amb: array<vec4<f32>, 2>, tm: array<vec4<f32>, 24>, ind: array<vec4<f32>, 6>, misc: vec4<f32> };
@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var<storage, read> nodes: array<mat4x4<f32>>;
@group(2) @binding(0) var<uniform> m: Mat;
struct VIn { @location(0) pos: vec3<f32>, @location(1) node: u32, @location(2) nrm: vec3<f32>, @location(3) c0: vec4<f32>, @location(4) c1: vec4<f32>, @location(5) uv01: vec4<f32>, @location(6) uv23: vec4<f32>,
  @location(7) i0: vec4<f32>, @location(8) i1: vec4<f32>, @location(9) i2: vec4<f32>, @location(10) i3: vec4<f32>, @location(11) mark: vec4<f32> };
fn lit(n: vec3<f32>, amb: vec4<f32>) -> vec4<f32> {
  let d = max(dot(n, normalize(vec3<f32>(0.35, 0.85, 0.4))), 0.0);
  return vec4<f32>(clamp(amb.rgb * 0.6 + vec3<f32>(0.42) + d * 0.5, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
fn lit_by(n: vec3<f32>, at: vec3<f32>, amb: vec4<f32>, k: u32) -> vec4<f32> {
  if (view.opt.z < 0.5) { return lit(n, amb); }
  let f = view.lamp[k];
  var to = f.xyz;
  var far = 1.0;
  if (f.w < 0.5) { let d = f.xyz - at; to = normalize(d); let r = view.around[k].w; if (r > 0.0) { far = 1.0 / (1.0 + length(d) / r); } }
  return vec4<f32>(clamp(amb.rgb * view.around[k].rgb + max(dot(n, to), 0.0) * view.light[k].rgb * far, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
fn fog(c: vec3<f32>, at: vec3<f32>) -> vec3<f32> {
  if (view.fog.x < 1.0) { return c; }
  let z = -(view.look * vec4<f32>(at - view.eye.xyz, 0.0)).z;
  let t = clamp((z - view.fog.y) / max(view.fog.z - view.fog.y, 1.0), 0.0, 1.0);
  var k = t;
  if (view.fog.x == 4.0) { k = 1.0 - exp2(-8.0 * t); } else if (view.fog.x == 5.0) { k = 1.0 - exp2(-8.0 * t * t); } else if (view.fog.x == 6.0) { k = exp2(-8.0 * (1.0 - t)); } else if (view.fog.x == 7.0) { k = exp2(-8.0 * (1.0 - t) * (1.0 - t)); }
  return mix(c, view.fogc.rgb, k);
}
fn u8c(v: vec4<f32>) -> vec4<f32> { return fract(v * (255.0 / 256.0) + 1.0 / 1024.0) * (256.0 / 255.0) - 256.0 / 255.0 / 1024.0; }
"#;
fn bits(v: u32, at: u32, n: u32) -> u32 {
    v >> at & ((1 << n) - 1)
}
fn cmp(op: u32, a: &str, b: &str) -> String {
    match op { 0 => "false".into(), 7 => "true".into(), o => format!("({a} {} {b})", ["", "<", "==", "<=", ">", "!=", ">="][o as usize]) }
}
pub fn wgsl(x: &Material) -> String {
    let mut s = String::from(HEAD);
    let bp = &x.bp;
    let layers = x.layers.len();
    for i in 0..layers { _ = writeln!(s, "@group(3) @binding({}) var t{i}: texture_2d<f32>;\n@group(3) @binding({}) var s{i}: sampler;", i * 2, i * 2 + 1); }
    let tg = x.texgens.max(1) as usize;
    s += "struct V { @builtin(position) clip: vec4<f32>, @location(0) c0: vec4<f32>, @location(1) c1: vec4<f32>, @location(2) @interpolate(flat) mark: vec4<f32>, @location(3) wp: vec3<f32>";
    for i in 0..tg { _ = write!(s, ", @location({}) q{i}: vec3<f32>", i + 4); }
    s += " };\n@vertex fn vs(v: VIn) -> V {\n var o: V;\n let node = mat4x4<f32>(v.i0, v.i1, v.i2, v.i3) * nodes[v.node];\n let w = node * vec4<f32>(v.pos, 1.0);\n let n = normalize((node * vec4<f32>(v.nrm, 0.0)).xyz + vec3<f32>(0.0, 1e-9, 0.0));\n let vn = (view.look * vec4<f32>(n, 0.0)).xyz;\n o.clip = view.clip * w; o.wp = w.xyz; o.mark = v.mark;\n";
    for c in 0..2 {
        if c >= x.channels as usize && c > 0 { _ = writeln!(s, " o.c1 = vec4<f32>(0.0);"); continue; }
        let ch = x.chan[c];
        let part = |ctl: u32| {
            let mat = if ctl & 1 == 1 { format!("v.c{c}") } else { format!("m.mat[{c}]") };
            let amb = if ctl >> 6 & 1 == 1 { format!("v.c{c}") } else { format!("m.amb[{c}]") };
            if ctl >> 1 & 1 == 1 { if (0..16).contains(&x.light_set) { format!("({mat} * lit_by(n, w.xyz, {amb}, {}u))", x.light_set) } else { format!("({mat} * lit(n, {amb}))") } } else { mat }
        };
        _ = writeln!(s, " o.c{c} = vec4<f32>({}.rgb, {}.a);", part(ch.color), if ch.alpha & 1 == 1 { format!("v.c{c}") } else { format!("m.mat[{c}]") });
    }
    for i in 0..tg {
        let g = x.texgen[i];
        let row = bits(g, 7, 5);
        let kind = bits(g, 4, 3);
        let map = x.layers.get(i).map_or(0, |l| l.map);
        let src = match (map, kind, row) {
            (1 | 3 | 4, ..) => "vec4<f32>(vn.x * 0.5 + 0.5, -vn.y * 0.5 + 0.5, 1.0, 1.0)".to_owned(),
            (2, ..) => "vec4<f32>(o.clip.x / o.clip.w * 0.5 + 0.5, -o.clip.y / o.clip.w * 0.5 + 0.5, 1.0, 1.0)".into(),
            (_, 2, _) => "vec4<f32>(o.c0.rg, 1.0, 1.0)".into(),
            (_, 3, _) => "vec4<f32>(o.c1.rg, 1.0, 1.0)".into(),
            (_, _, 0) => "vec4<f32>(v.pos, 1.0)".into(),
            (_, _, 1) => "vec4<f32>(v.nrm, 1.0)".into(),
            (_, _, r) => format!("vec4<f32>({}, 1.0, 1.0)", ["v.uv01.xy", "v.uv01.zw", "v.uv23.xy", "v.uv23.zw"][(r.saturating_sub(5) as usize).min(3)]),
        };
        _ = writeln!(s, " {{ let p = {src}; o.q{i} = vec3<f32>(dot(m.tm[{}], vec4<f32>(p.xy, 0.0, p.w)), dot(m.tm[{}], vec4<f32>(p.xy, 0.0, p.w)), 1.0); }}", i * 3, i * 3 + 1);
    }
    s += " return o;\n}\n@fragment fn fs(i: V) -> @location(0) vec4<f32> {\n";
    for i in 0..tg { _ = writeln!(s, " let u{i} = i.q{i}.xy;"); }
    // every texture is read up front with plain gradients; indirect steps move the coordinates
    let sample = |map: usize, uv: &str| if map < layers { format!("textureSample(t{map}, s{map}, {uv})") } else { "vec4<f32>(1.0)".into() };
    let iref = bp[0x27];
    for k in 0..x.indirect as u32 {
        let (map, co) = (bits(iref, k * 6, 3) as usize, bits(iref, k * 6 + 3, 3) as usize);
        let sc = bp[0x25 + (k / 2) as usize] >> ((k % 2) * 8);
        let (a, b) = (1 << bits(sc, 0, 4), 1 << bits(sc, 4, 4));
        _ = writeln!(s, " let n{k} = {}.abg * 255.0;", sample(map, &format!("(u{} / vec2<f32>({a}.0, {b}.0))", co.min(tg - 1))));
    }
    s += " var c = array<vec4<f32>, 4>(m.reg[0], m.reg[1], m.reg[2], m.reg[3]);\n var tc = vec2<f32>(0.0);\n";
    let swap = |t: u32| { let (a, b) = (bp[0xF6 + 2 * t as usize], bp[0xF7 + 2 * t as usize]); [a & 3, a >> 2 & 3, b & 3, b >> 2 & 3].iter().map(|c| ["r", "g", "b", "a"][*c as usize]).collect::<String>() };
    let konst = |k: u32, alpha: bool| -> String {
        let one = match k {
            0..=7 => format!("{}", (8 - k) as f32 / 8.),
            12..=15 if !alpha => return format!("m.kon[{}].rgb", k - 12),
            16..=31 => format!("m.kon[{}].{}", (k - 16) % 4, ["r", "g", "b", "a"][(k as usize - 16) / 4]),
            _ => "1.0".into(),
        };
        if alpha { format!("f32({one})") } else { format!("vec3<f32>({one})") }
    };
    for k in 0..x.stages as usize {
        let (tr, ce, ae, ks, ind) = (bp[0x28 + k / 2] >> (k % 2 * 12), bp[0xC0 + 2 * k], bp[0xC1 + 2 * k], bp[0xF6 + k / 2], bp[0x10 + k]);
        let (map, co, on, chan) = (bits(tr, 0, 3) as usize, bits(tr, 3, 3) as usize, bits(tr, 6, 1) == 1, bits(tr, 7, 3));
        let co = co.min(tg - 1);
        let (kc, ka) = if k % 2 == 0 { (bits(ks, 4, 5), bits(ks, 9, 5)) } else { (bits(ks, 14, 5), bits(ks, 19, 5)) };
        _ = writeln!(s, " {{");
        let im = bits(ind, 9, 4);
        let wrap = |w: u32, a: &str| match w { 6 => "0.0".to_owned(), 0 => a.into(), n => format!("(fract({a} * {0}.0) / {0}.0)", 1 << n.min(5)) };
        if x.indirect > 0 && (im != 0 || ind != 0) {
            let base = format!("vec2<f32>({}, {})", wrap(bits(ind, 13, 3), &format!("u{co}.x")), wrap(bits(ind, 16, 3), &format!("u{co}.y")));
            let off = if (1..=3).contains(&im) && bits(ind, 0, 2) < x.indirect as u32 {
                let bias = if bits(ind, 2, 2) == 0 { -128. } else { 1. };
                let bb = |b: u32| if bits(ind, 4, 3) >> b & 1 == 1 { bias } else { 0. };
                let scale = 256 >> bits(ind, 2, 2) as i32 * if bits(ind, 2, 2) == 0 { 0 } else { 1 };
                let _ = scale;
                format!("(vec2<f32>(dot(m.ind[{0}].xyz, vec3<f32>(n{2}) + vec3<f32>({3:?}, {4:?}, {5:?})), dot(m.ind[{1}].xyz, vec3<f32>(n{2}) + vec3<f32>({3:?}, {4:?}, {5:?}))) / vec2<f32>({6}))",
                    (im - 1) * 2, (im - 1) * 2 + 1, bits(ind, 0, 2), bb(0), bb(1), bb(2), if map < layers { format!("textureDimensions(t{map})") } else { "vec2<f32>(64.0)".into() })
            } else { "vec2<f32>(0.0)".into() };
            _ = writeln!(s, "  tc = {base} + {off}{};", if bits(ind, 20, 1) == 1 { " + tc" } else { "" });
        } else { _ = writeln!(s, "  tc = u{co};"); }
        let ras = match chan { 0 => "i.c0", 1 => "i.c1", _ => "vec4<f32>(0.0)" };
        _ = writeln!(s, "  let t = {}.{};\n  let r = {ras}.{};", if on { sample(map, "tc") } else { "vec4<f32>(1.0)".into() }, swap(bits(ae, 2, 2)), swap(bits(ae, 0, 2)));
        _ = writeln!(s, "  let kc = {}; let ka = {};", konst(kc, false), konst(ka, true));
        let ci = |v: u32| ["c[0].rgb", "vec3<f32>(c[0].a)", "c[1].rgb", "vec3<f32>(c[1].a)", "c[2].rgb", "vec3<f32>(c[2].a)", "c[3].rgb", "vec3<f32>(c[3].a)", "t.rgb", "vec3<f32>(t.a)", "r.rgb", "vec3<f32>(r.a)", "vec3<f32>(1.0)", "vec3<f32>(0.5)", "kc", "vec3<f32>(0.0)"][v as usize];
        let ai = |v: u32| ["c[0].a", "c[1].a", "c[2].a", "c[3].a", "t.a", "r.a", "ka", "0.0"][v as usize];
        let bias = |e: u32| ["", " + 0.5", " - 0.5", ""][bits(e, 16, 2) as usize];
        let scale = |e: u32| ["1.0", "2.0", "4.0", "0.5"][bits(e, 20, 2) as usize];
        let (a, b, cc, d) = (ci(bits(ce, 12, 4)), ci(bits(ce, 8, 4)), ci(bits(ce, 4, 4)), ci(bits(ce, 0, 4)));
        _ = writeln!(s, "  let a8 = vec4<f32>({a}, {}); let b8 = vec4<f32>({b}, {});\n  let ca = u8c(a8); let cb = u8c(b8);", ai(bits(ae, 13, 3)), ai(bits(ae, 10, 3)));
        let rel = |e: u32| if bits(e, 18, 1) == 1 { "==" } else { ">" };
        let wide = |e: u32, last: &str| { let n = bits(e, 20, 2); if n == 3 { return last.replace("OP", rel(e)); } let w = |v: &str| match n { 0 => format!("floor({v}.r * 255.0 + 0.5)"), 1 => format!("dot(floor({v}.rg * 255.0 + 0.5), vec2<f32>(1.0, 256.0))"), 2 => format!("dot(floor({v}.rgb * 255.0 + 0.5), vec3<f32>(1.0, 256.0, 65536.0))"), _ => unreachable!() }; format!("({} {} {})", w("ca"), rel(e), w("cb")) };
        if bits(ce, 16, 2) == 3 {
            _ = writeln!(s, "  var co = {d} + select(vec3<f32>(0.0), {cc}, {});", wide(ce, "(floor(ca.rgb * 255.0 + 0.5) OP floor(cb.rgb * 255.0 + 0.5))"));
        } else {
            _ = writeln!(s, "  var co = ({d} {} mix(ca.rgb, cb.rgb, u8c(vec4<f32>({cc}, 0.0)).rgb){}) * {};", if bits(ce, 18, 1) == 1 { "-" } else { "+" }, bias(ce), scale(ce));
        }
        if bits(ae, 16, 2) == 3 {
            _ = writeln!(s, "  var al = {} + select(0.0, {}, {});", ai(bits(ae, 4, 3)), ai(bits(ae, 7, 3)), wide(ae, "(floor(ca.a * 255.0 + 0.5) OP floor(cb.a * 255.0 + 0.5))"));
        } else {
            _ = writeln!(s, "  var al = ({} {} mix(ca.a, cb.a, u8c(vec4<f32>({})).a){}) * {};", ai(bits(ae, 4, 3)), if bits(ae, 18, 1) == 1 { "-" } else { "+" }, ai(bits(ae, 7, 3)), bias(ae), scale(ae));
        }
        let cl = |e: u32, v: &str, t: &str| if bits(e, 19, 1) == 1 { format!("clamp({v}, {t}(0.0), {t}(1.0))") } else { format!("clamp({v}, {t}(-4.0), {t}(4.0))") };
        _ = writeln!(s, "  c[{}] = vec4<f32>({}, c[{0}].a); c[{}].a = {};\n }}", bits(ce, 22, 2), cl(ce, "co", "vec3<f32>"), bits(ae, 22, 2), cl(ae, "al", "f32"));
    }
    let (lc, la) = if x.stages > 0 { let k = x.stages as usize - 1; (bits(bp[0xC0 + 2 * k], 22, 2), bits(bp[0xC1 + 2 * k], 22, 2)) } else { (0, 0) };
    _ = writeln!(s, " var o = u8c(vec4<f32>(c[{lc}].rgb, c[{la}].a));");
    let at = bp[0xF3];
    let t = |r: u32, op: u32| cmp(op, "floor(o.a * 255.0 + 0.5)", &format!("{}.0", r));
    let (p, q) = (t(bits(at, 0, 8), bits(at, 16, 3)), t(bits(at, 8, 8), bits(at, 19, 3)));
    let keep = match bits(at, 22, 2) { 0 => format!("({p} && {q})"), 1 => format!("({p} || {q})"), 2 => format!("({p} != {q})"), _ => format!("({p} == {q})") };
    _ = writeln!(s, " let keep = {keep};\n if (!keep || i.wp.y > view.opt.y) {{ discard; }}");
    if x.fog >= 0 { s += " o = vec4<f32>(fog(o.rgb, i.wp), o.a);\n"; }
    s += " if (view.opt.x > 0.5 && view.opt.x < 1.5) { let k = max(max(i.c0.r, i.c0.g), max(i.c0.b, 0.12)); o = vec4<f32>(o.rgb / k, o.a); }\n if (view.opt.x > 1.5) { o = vec4<f32>(vec3<f32>(i.c0.rgb), o.a); }\n return vec4<f32>(mix(o.rgb, i.mark.rgb, i.mark.a), o.a);\n}\n@fragment fn wire(i: V) -> @location(0) vec4<f32> { if (i.wp.y > view.opt.y) { discard; } return vec4<f32>(mix(vec3<f32>(0.35, 0.55, 0.75), i.mark.rgb, min(i.mark.a * 2.5, 1.0)), 1.0); }\n";
    s
}
