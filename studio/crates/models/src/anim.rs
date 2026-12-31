//! Animations of a BRRES: sliding textures (SRT0), picture swaps (PAT0), colours (CLR0) and moving bones (CHR0).
use glam::Vec3;

use crate::brres::{B, Bone, Brres, Res};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key { pub at: f32, pub value: f32, pub slope: f32 }
#[derive(Clone, Debug, PartialEq)]
pub enum Curve { Fixed(f32), Keys(Vec<Key>) }
impl Curve {
    pub fn at(&self, t: f32) -> f32 {
        let k = match self { Curve::Fixed(v) => return *v, Curve::Keys(k) => k };
        let i = k.partition_point(|x| x.at <= t);
        if i == 0 { return k.first().map_or(0., |x| x.value); }
        let Some(b) = k.get(i) else { return k[i - 1].value };
        let a = k[i - 1];
        let (d, s) = (b.at - a.at, t - a.at);
        let p = s / d;
        a.value + s * p * p * (a.slope + b.slope) - s * p * (2. * a.slope + b.slope) + s * a.slope + p * p * (3. - 2. * p) * (b.value - a.value)
    }
    /// A straight way from one value to another.
    pub fn line(from: f32, to: f32, frames: f32) -> Self { if from == to { return Self::Fixed(from); } let s = (to - from) / frames; Self::Keys(vec![Key { at: 0., value: from, slope: s }, Key { at: frames, value: to, slope: s }]) }
    /// Start and end, if it's a straight way or stands still.
    pub fn straight(&self, frames: f32) -> Option<(f32, f32)> {
        let (a, b) = (self.at(0.), self.at(frames));
        let big = (b - a).abs().max(0.01);
        (0..=8).all(|i| { let t = i as f32 / 8.; (self.at(t * frames) - a - (b - a) * t).abs() < big * 0.02 }).then_some((a, b))
    }
    /// Points through which it runs smoothly.
    pub fn through(p: &[(f32, f32)]) -> Self {
        if p.len() < 2 { return Self::Fixed(p.first().map_or(0., |x| x.1)); }
        let way = |a: usize, b: usize| (p[b].1 - p[a].1) / (p[b].0 - p[a].0).max(1.);
        Self::Keys((0..p.len()).map(|i| Key { at: p[i].0, value: p[i].1, slope: if i == 0 { way(0, 1) } else if i + 1 == p.len() { way(i - 1, i) } else { way(i - 1, i + 1) } }).collect())
    }
    pub fn stretch(&mut self, k: f32) { if let Curve::Keys(l) = self { for x in l { x.at = (x.at * k).round(); x.slope /= k; } } }
}
/// Scale x and y, turn, move x and y of one picture of a material. Layers from 8 on are the hidden ones that bend others.
#[derive(Clone, Debug, PartialEq)]
pub struct SlideTrack { pub material: String, pub layer: usize, pub curves: [Curve; 5] }
#[derive(Clone, Debug, PartialEq)]
pub struct Slide { pub name: String, pub frames: u16, pub repeats: bool, pub mode: u32, pub tracks: Vec<SlideTrack> }
#[derive(Clone, Debug, PartialEq)]
pub struct SwapTrack { pub material: String, pub layer: usize, pub steps: Vec<(f32, String, String)> }
#[derive(Clone, Debug, PartialEq)]
pub struct Swap { pub name: String, pub frames: u16, pub repeats: bool, pub tracks: Vec<SwapTrack> }
#[derive(Clone, Debug, PartialEq)]
pub struct TintTrack { pub material: String, pub target: usize, pub mask: u32, pub colours: Vec<u32> }
#[derive(Clone, Debug, PartialEq)]
pub struct Tint { pub name: String, pub frames: u16, pub repeats: bool, pub tracks: Vec<TintTrack> }
/// Curves of one bone: scale, turn, place. None keeps what the model has.
#[derive(Clone, Debug, PartialEq)]
pub struct MoveTrack { pub bone: String, pub curves: [Option<[Curve; 3]>; 3], /** How sizes pass on to other bones, as the file says it. */ pub rule: u32 }
#[derive(Clone, Debug, PartialEq)]
pub struct Motion { pub name: String, pub frames: u16, pub repeats: bool, pub rule: u32, pub tracks: Vec<MoveTrack> }

/// Where in its loop an animation is. One that runs once is shown again after a short rest.
pub fn frame(time: f32, frames: u16) -> f32 { (time * 60.) % (frames.max(1) as f32) }
impl SwapTrack { pub fn at(&self, f: f32) -> Option<&(f32, String, String)> { self.steps.iter().rev().find(|s| s.0 <= f).or(self.steps.first()) } }
impl Motion {
    pub fn pose(&self, bones: &[Bone], f: f32) -> Vec<Bone> {
        bones.iter().map(|b| {
            let mut b = b.clone();
            if let Some(t) = self.tracks.iter().find(|t| t.bone == b.name) {
                let v = |c: &[Curve; 3]| Vec3::new(c[0].at(f), c[1].at(f), c[2].at(f));
                if let Some(c) = &t.curves[0] { b.scale = v(c); }
                if let Some(c) = &t.curves[1] { b.rot = v(c); }
                if let Some(c) = &t.curves[2] { b.trans = v(c); }
            }
            b
        }).collect()
    }
}

/// Animations a model plays: those with its name, with a number behind it, or the only ones there are.
fn mine<'a>(b: &'a Brres, folder: &'a str, model: &str) -> Vec<&'a crate::brres::Sub> {
    // the track and its sky play every animation in their file, whatever it's called
    if FREE.contains(&model) { return b.list(folder).collect(); }
    let base = model.trim_end_matches("-low");
    let l: Vec<_> = b.list(folder).filter(|f| f.name == model || f.name == base || f.name.strip_prefix(base).is_some_and(|r| !r.is_empty() && r.bytes().all(|c| c.is_ascii_digit()))).collect();
    // a model may have a plain version with its own animation
    let exact: Vec<_> = l.iter().copied().filter(|f| f.name != base || model == base).collect();
    if !exact.is_empty() { return exact; }
    if !l.is_empty() { return l; }
    let all: Vec<_> = b.list(folder).collect();
    if all.len() == 1 { all } else { vec![] }
}
fn curve(b: B, at: usize, fixed: bool) -> Res<Curve> {
    if fixed { return Ok(Curve::Fixed(b.f32(at)?)); }
    let d = b.rel(at, at)?;
    Ok(Curve::Keys((0..b.u16(d)?).map(|i| { let q = d + 8 + i * 12; Ok(Key { at: b.f32(q)?, value: b.f32(q + 4)?, slope: b.f32(q + 8)? }) }).collect::<Res<_>>()?))
}
pub fn slide(b: B, a: usize, name: &str) -> Res<Slide> {
    let s = if b.u32(a + 8)? >= 5 { 0x20 } else { 0x1C };
    let mut tracks = vec![];
    for (material, e) in b.dict(a + b.u32(a + 0x10)? as usize)? {
        let bits = b.u32(e + 4)? & 0xFF | (b.u32(e + 8)? & 7) << 8;
        let mut p = e + 12;
        for layer in (0..11).filter(|l| bits >> l & 1 == 1) {
            let t = e + b.u32(p)? as usize;
            p += 4;
            let fl = b.u32(t)?;
            let mut at = t + 4;
            let mut next = |fixed: bool| { let c = curve(b, at, fixed); at += 4; c };
            let mut c = [Curve::Fixed(1.), Curve::Fixed(1.), Curve::Fixed(0.), Curve::Fixed(0.), Curve::Fixed(0.)];
            if fl & 2 == 0 { c[0] = next(fl & 0x20 != 0)?; c[1] = if fl & 0x10 != 0 { c[0].clone() } else { next(fl & 0x40 != 0)? }; }
            if fl & 4 == 0 { c[2] = next(fl & 0x80 != 0)?; }
            if fl & 8 == 0 { c[3] = next(fl & 0x100 != 0)?; c[4] = next(fl & 0x200 != 0)?; }
            tracks.push(SlideTrack { material: material.clone(), layer, curves: c });
        }
    }
    Ok(Slide { name: name.into(), frames: b.u16(a + s)? as u16, mode: b.u32(a + s + 4)?, repeats: b.u32(a + s + 8)? != 0, tracks })
}
pub fn swap(b: B, a: usize, name: &str) -> Res<Swap> {
    let s = if b.u32(a + 8)? >= 4 { 0x30 } else { 0x2C };
    let texts = |at: usize, n: usize| -> Res<Vec<String>> { let t = a + b.u32(a + at)? as usize; (0..n).map(|i| Ok(b.text(t + b.u32(t + i * 4)? as usize))).collect() };
    let (pics, pals) = (texts(0x14, b.u16(a + s + 4)?)?, texts(0x18, b.u16(a + s + 6)?)?);
    let mut tracks = vec![];
    for (material, e) in b.dict(a + b.u32(a + 0x10)? as usize)? {
        let bits = b.u32(e + 4)?;
        let mut p = e + 8;
        for layer in 0..8 {
            let fl = bits >> (layer * 4) & 15;
            if fl & 1 == 0 { continue; }
            let one = |q: usize| -> Res<(String, String)> { Ok((if fl & 4 != 0 { pics.get(b.u16(q)?).cloned().unwrap_or_default() } else { String::new() }, if fl & 8 != 0 { pals.get(b.u16(q + 2)?).cloned().unwrap_or_default() } else { String::new() })) };
            let steps = if fl & 2 != 0 { let (x, y) = one(p)?; vec![(0., x, y)] } else {
                let t = e + b.u32(p)? as usize;
                (0..b.u16(t)?).map(|i| { let q = t + 8 + i * 8; let (x, y) = one(q + 4)?; Ok((b.f32(q)?, x, y)) }).collect::<Res<_>>()?
            };
            p += 4;
            tracks.push(SwapTrack { material: material.clone(), layer, steps });
        }
    }
    Ok(Swap { name: name.into(), frames: b.u16(a + s)? as u16, repeats: b.u32(a + s + 8)? != 0, tracks })
}
pub fn tint(b: B, a: usize, name: &str) -> Res<Tint> {
    let s = if b.u32(a + 8)? >= 4 { 0x20 } else { 0x1C };
    let frames = b.u16(a + s)? as u16;
    let mut tracks = vec![];
    for (material, e) in b.dict(a + b.u32(a + 0x10)? as usize)? {
        let bits = b.u32(e + 4)?;
        let mut p = e + 8;
        for target in 0..11 {
            let fl = bits >> (target * 2) & 3;
            if fl & 1 == 0 { continue; }
            let mask = b.u32(p)?;
            let colours = if fl & 2 != 0 { vec![b.u32(p + 4)?] } else { let t = b.rel(p + 4, p + 4)?; (0..=frames as usize).map_while(|i| b.u32(t + i * 4).ok()).collect() };
            p += 8;
            tracks.push(TintTrack { material: material.clone(), target, mask, colours });
        }
    }
    Ok(Tint { name: name.into(), frames, repeats: b.u32(a + s + 4)? != 0, tracks })
}
/// The packed kinds of curve bones use.
fn packed(b: B, d: usize, kind: u32, frames: usize) -> Res<Curve> {
    let keys = |f: &dyn Fn(usize) -> Res<Key>| -> Res<Curve> { Ok(Curve::Keys((0..b.u16(d)?).map(f).collect::<Res<_>>()?)) };
    match kind {
        1 | 2 => {
            let (step, base) = (b.f32(d + 8)?, b.f32(d + 12)?);
            keys(&|i| if kind == 1 {
                let v = b.u32(d + 16 + i * 4)?;
                Ok(Key { at: (v >> 24) as f32, value: base + (v >> 12 & 0xFFF) as f32 * step, slope: ((v << 20) as i32 >> 20) as f32 / 32. })
            } else { let q = d + 16 + i * 6; Ok(Key { at: b.u16(q)? as f32 / 32., value: base + b.u16(q + 2)? as f32 * step, slope: b.i16(q + 4)? as f32 / 256. }) })
        }
        3 => keys(&|i| { let q = d + 8 + i * 12; Ok(Key { at: b.f32(q)?, value: b.f32(q + 4)?, slope: b.f32(q + 8)? }) }),
        _ => {
            let v: Vec<f32> = (0..=frames).map_while(|i| match kind { 4 => Some(b.f32(d).ok()? * b.u8(d + 8 + i).ok()? as f32 + b.f32(d + 4).ok()?), 5 => Some(b.f32(d).ok()? * b.u16(d + 8 + i * 2).ok()? as f32 + b.f32(d + 4).ok()?), 6 => b.f32(d + i * 4).ok(), _ => None }).collect();
            if v.is_empty() { return Err("This movement is stored in a way the studio can't read.".into()); }
            // turns may jump from one side to the other between two frames
            let way = |i: usize| if i + 1 < v.len() { v[i + 1] - v[i] } else { 0. };
            Ok(Curve::Keys((0..v.len()).flat_map(|i| [Key { at: i as f32, value: v[i], slope: way(i) }]).collect()))
        }
    }
}
pub(crate) fn motion(b: B, a: usize, name: &str) -> Res<Motion> {
    let s = if b.u32(a + 8)? >= 5 { 0x20 } else { 0x1C };
    let frames = b.u16(a + s)? as u16;
    let mut tracks = vec![];
    for (bone, e) in b.dict(a + b.u32(a + 0x10)? as usize)? {
        let c = b.u32(e + 4)?;
        let mut p = e + 8;
        let mut part = |exists: u32, same: u32, fixed: u32, kind: u32| -> Res<Option<[Curve; 3]>> {
            if c >> exists & 1 == 0 { return Ok(None); }
            let mut l = vec![];
            for i in 0..if c >> same & 1 == 1 { 1 } else { 3 } {
                l.push(if c >> (fixed + i) & 1 == 1 { Curve::Fixed(b.f32(p)?) } else { packed(b, b.u32(p)? as usize + e, kind, frames as usize)? });
                p += 4;
            }
            if l.len() == 1 { l = vec![l[0].clone(), l[0].clone(), l[0].clone()]; }
            Ok(Some(l.try_into().unwrap()))
        };
        let curves = [part(22, 4, 13, c >> 25 & 3)?, part(23, 5, 16, c >> 27 & 7)?, part(24, 6, 19, c >> 30 & 3)?];
        // a part that's neither here nor the model's own is there as "nothing special"
        let rest = |i: usize, x: &Option<[Curve; 3]>| x.is_none() && c >> (7 + i) & 1 == 0;
        let plain = |v: f32| Some([Curve::Fixed(v), Curve::Fixed(v), Curve::Fixed(v)]);
        let [x, y, z] = curves;
        let (rx, ry, rz) = (rest(0, &x), rest(1, &y), rest(2, &z));
        tracks.push(MoveTrack { bone, curves: [if rx { plain(1.) } else { x }, if ry { plain(0.) } else { y }, if rz { plain(0.) } else { z }], rule: c & 0x1C00 });
    }
    Ok(Motion { name: name.into(), frames, repeats: b.u32(a + s + 4)? & 1 == 1, rule: b.u32(a + s + 8)?, tracks })
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Anims { pub slides: Vec<Slide>, pub swaps: Vec<Swap>, pub tints: Vec<Tint>, pub motion: Option<Motion> }
impl Anims {
    pub fn load(brres: &Brres, model: &str) -> Self {
        let b = B(&brres.bytes);
        let mut o = Self {
            slides: mine(brres, SLIDES, model).iter().filter_map(|f| slide(b, f.at, &f.name).ok()).collect(),
            swaps: mine(brres, SWAPS, model).iter().filter_map(|f| swap(b, f.at, &f.name).ok()).collect(),
            tints: mine(brres, TINTS, model).iter().filter_map(|f| tint(b, f.at, &f.name).ok()).collect(),
            motion: None,
        };
        // of several movements the one that goes on all the time says most
        let l = mine(brres, "AnmChr(NW4R)", model);
        let l = if l.is_empty() { brres.list("AnmChr(NW4R)").filter(|_| !model.contains("shadow")).collect() } else { l };
        let pick = ["move", "walk", "run", "swim", "fly", "wait"].iter().find_map(|w| l.iter().find(|f| f.name.starts_with(w))).or(l.first());
        o.motion = pick.and_then(|f| motion(b, f.at, &f.name).ok()).filter(|m| m.frames > 1);
        o
    }
}
/// Models whose animations the game plays without asking for them by name.
pub const FREE: [&str; 2] = ["course", "vrcorn"];
/// More than the busiest track of the game has of one kind.
const MOST: usize = 8;
pub const TINTS: &str = "AnmClr(NW4R)";
pub const SLIDES: &str = "AnmTexSrt(NW4R)";
pub const SWAPS: &str = "AnmTexPat(NW4R)";

// ---- writing
/// Bytes with strings that are put behind the data and pointed at from it.
pub(crate) struct Out { pub b: Vec<u8>, pub names: Vec<(usize, usize, String)> }
impl Out {
    pub fn u16(&mut self, v: usize) { self.b.extend((v as u16).to_be_bytes()); }
    pub fn u32(&mut self, v: usize) { self.b.extend((v as u32).to_be_bytes()); }
    pub fn f32(&mut self, v: f32) { self.b.extend(v.to_be_bytes()); }
    pub fn put(&mut self, at: usize, v: usize) { self.b[at..at + 4].copy_from_slice(&(v as u32).to_be_bytes()); }
    pub fn here(&self) -> usize { self.b.len() }
    /// A place for a pointer to a name, counted from `base`.
    pub fn name(&mut self, base: usize, s: &str) { self.names.push((self.b.len(), base, s.into())); self.u32(0); }
    /// The index with its search tree; answers where the data pointers are.
    pub fn dict(&mut self, names: &[String]) -> Vec<usize> {
        let g = self.here();
        self.u32(8 + 16 * (names.len() + 1)); self.u32(names.len());
        let mut r = vec![];
        for (i, t) in tree(names).into_iter().enumerate() {
            self.u16(t.0 as usize); self.u16(0); self.u16(t.1); self.u16(t.2);
            if i == 0 { self.u32(0); self.u32(0); } else { self.name(g, &names[i - 1]); r.push(self.here()); self.u32(g); }
        }
        r
    }
    /// Turns the place kept by `dict` into a pointer to here.
    pub fn land(&mut self, at: usize) { let g = u32::from_be_bytes(self.b[at..at + 4].try_into().unwrap()) as usize; let h = self.here(); self.put(at, h - g); }
}
/// The game looks names up bit by bit in this tree: which bit to look at, where to go for 0 and for 1.
pub fn tree(names: &[String]) -> Vec<(u16, usize, usize)> {
    let mut t = vec![(0xFFFFu16, 0usize, 0usize)];
    let name = |i: usize| if i == 0 { &[][..] } else { names[i - 1].as_bytes() };
    let bit = |s: &[u8], id: u16| s.get(id as usize >> 3).is_some_and(|c| c >> (id & 7) & 1 == 1);
    let top = |a: u8, b: u8| 7 - (a ^ b).leading_zeros().min(7) as u16;
    for n in 1..=names.len() {
        let s = name(n);
        let last = s.len().saturating_sub(1);
        let mut e = ((last as u16) << 3 | top(s.get(last).copied().unwrap_or(0), 0), n, n);
        let (mut prev, mut cur, mut right) = (0, t[0].1, false);
        while e.0 <= t[cur].0 && t[prev].0 > t[cur].0 {
            if e.0 == t[cur].0 {
                let o = name(cur);
                let k = (0..s.len()).rev().find(|&k| o.get(k) != Some(&s[k])).unwrap_or(0);
                e.0 = (k as u16) << 3 | top(s.get(k).copied().unwrap_or(0), o.get(k).copied().unwrap_or(0));
                (e.1, e.2) = if bit(o, e.0) { (n, cur) } else { (cur, n) };
            }
            right = bit(s, t[cur].0);
            prev = cur;
            cur = if right { t[cur].2 } else { t[cur].1 };
        }
        let o = name(cur);
        if o.len() == s.len() && bit(o, e.0) { e.2 = cur; } else { e.1 = cur; }
        if right { t[prev].2 = n } else { t[prev].1 = n }
        t.push(e);
    }
    t
}
pub(crate) fn begin(magic: &[u8; 4], version: usize) -> Out { let mut o = Out { b: magic.to_vec(), names: vec![] }; o.u32(0); o.u32(version); o.u32(0); o }
/// Data, then where its names go.
pub struct Made { data: Vec<u8>, names: Vec<(usize, usize, String)> }
impl Made { pub fn size(&self) -> usize { self.data.len() } }
pub(crate) fn done(mut o: Out) -> Made { while o.b.len() % 4 != 0 { o.b.push(0); } let n = o.here(); o.put(4, n); Made { data: o.b, names: o.names } }
fn groups<T>(l: &[T], name: impl Fn(&T) -> &String) -> Vec<String> { let mut v: Vec<String> = vec![]; for x in l { if !v.contains(name(x)) { v.push(name(x).clone()); } } v }
pub(crate) fn keys(o: &mut Out, k: &[Key]) {
    o.u16(k.len()); o.u16(0);
    let long = k.last().map_or(1., |x| x.at) - k.first().map_or(0., |x| x.at);
    o.f32(1. / long.max(1.));
    for x in k { o.f32(x.at); o.f32(x.value); o.f32(x.slope); }
}
impl Slide {
    /// Changes the length of the loop; everything in it runs slower or faster.
    pub fn stretch(&mut self, frames: u16) { let k = frames as f32 / self.frames.max(1) as f32; for c in self.tracks.iter_mut().flat_map(|t| &mut t.curves) { c.stretch(k); } self.frames = frames; }
    pub fn write(&self) -> Made {
        let names = groups(&self.tracks, |t| &t.material);
        let mut o = begin(b"SRT0", 5);
        o.u32(0x2C); o.u32(0); o.name(0, &self.name); o.u32(0);
        o.u16(self.frames as usize); o.u16(names.len()); o.u32(self.mode as usize); o.u32(self.repeats as usize);
        let spots = o.dict(&names);
        let mut later = vec![];
        for (n, spot) in names.iter().zip(spots) {
            o.land(spot);
            let e = o.here();
            let mut l: Vec<&SlideTrack> = self.tracks.iter().filter(|t| t.material == *n).collect();
            l.sort_by_key(|t| t.layer);
            o.name(e, n);
            let bits = l.iter().fold(0, |a, t| a | 1usize << t.layer);
            o.u32(bits & 0xFF); o.u32(bits >> 8);
            let table = o.here();
            for _ in &l { o.u32(0); }
            for (i, t) in l.iter().enumerate() {
                let h = o.here();
                o.put(table + i * 4, h - e);
                let c = &t.curves;
                let fixed = |i: usize| matches!(c[i], Curve::Fixed(_));
                let is = |i: usize, v: f32| c[i] == Curve::Fixed(v);
                let (one, still, stay, even) = (is(0, 1.) && is(1, 1.), is(2, 0.), is(3, 0.) && is(4, 0.), c[0] == c[1]);
                let mut fl = 1usize;
                for (b, on) in [(2, one), (4, still), (8, stay), (0x10, even), (0x20, fixed(0)), (0x40, fixed(1)), (0x80, fixed(2)), (0x100, fixed(3)), (0x200, fixed(4))] { if on { fl |= b; } }
                o.u32(fl);
                for (i, on) in [(0, !one), (1, !one && !even), (2, !still), (3, !stay), (4, !stay)] { if on { match &c[i] { Curve::Fixed(v) => o.f32(*v), Curve::Keys(k) => { later.push((o.here(), k)); o.u32(0); } } } }
            }
        }
        for (at, k) in later { let h = o.here(); o.put(at, h - at); keys(&mut o, k); }
        done(o)
    }
}
impl Swap {
    pub fn write(&self) -> Made {
        let names = groups(&self.tracks, |t| &t.material);
        let (mut pics, mut pals) = (vec![], vec![]);
        for s in self.tracks.iter().flat_map(|t| &t.steps) { if !s.1.is_empty() && !pics.contains(&s.1) { pics.push(s.1.clone()); } if !s.2.is_empty() && !pals.contains(&s.2) { pals.push(s.2.clone()); } }
        let find = |l: &[String], n: &String| l.iter().position(|x| x == n).unwrap_or(0);
        let mut o = begin(b"PAT0", 4);
        o.u32(0x3C);
        for _ in 0..4 { o.u32(0); }
        o.u32(0); o.name(0, &self.name); o.u32(0);
        o.u16(self.frames as usize); o.u16(names.len()); o.u16(pics.len()); o.u16(pals.len()); o.u32(self.repeats as usize);
        let spots = o.dict(&names);
        let mut later = vec![];
        for (n, spot) in names.iter().zip(spots) {
            o.land(spot);
            let e = o.here();
            let mut l: Vec<&SwapTrack> = self.tracks.iter().filter(|t| t.material == *n && !t.steps.is_empty()).collect();
            l.sort_by_key(|t| t.layer);
            o.name(e, n);
            o.u32(l.iter().fold(0, |a, t| { let s = &t.steps; a | (1 | if s.len() == 1 { 2 } else { 0 } | if s.iter().any(|x| !x.1.is_empty()) { 4 } else { 0 } | if s.iter().any(|x| !x.2.is_empty()) { 8 } else { 0 }) << (t.layer * 4) }));
            for t in l { if let [s] = &t.steps[..] { o.u16(find(&pics, &s.1)); o.u16(find(&pals, &s.2)); } else { later.push((o.here(), e, &t.steps)); o.u32(0); } }
        }
        for (at, e, s) in later {
            let h = o.here();
            o.put(at, h - e);
            o.u16(s.len()); o.u16(0); o.f32(1. / (s[s.len() - 1].0 - s[0].0).max(1.));
            for x in s { o.f32(x.0); o.u16(find(&pics, &x.1)); o.u16(find(&pals, &x.2)); }
        }
        for (k, l) in [(0x14, &pics), (0x18, &pals)] { let h = o.here(); o.put(k, h); for n in l { o.name(h, n); } }
        for (k, l) in [(0x1C, &pics), (0x20, &pals)] { let h = o.here(); o.put(k, h); for _ in l { o.u32(0); } }
        done(o)
    }
}
impl Tint {
    pub fn write(&self) -> Made {
        let names = groups(&self.tracks, |t| &t.material);
        let mut o = begin(b"CLR0", 4);
        o.u32(0x28); o.u32(0); o.name(0, &self.name); o.u32(0);
        o.u16(self.frames as usize); o.u16(names.len()); o.u32(self.repeats as usize);
        let spots = o.dict(&names);
        let mut later = vec![];
        for (n, spot) in names.iter().zip(spots) {
            o.land(spot);
            let e = o.here();
            let mut l: Vec<&TintTrack> = self.tracks.iter().filter(|t| t.material == *n && !t.colours.is_empty()).collect();
            l.sort_by_key(|t| t.target);
            o.name(e, n);
            o.u32(l.iter().fold(0, |a, t| a | if t.colours.len() == 1 { 3 } else { 1 } << (t.target * 2)));
            for t in l { o.u32(t.mask as usize); if let [c] = &t.colours[..] { o.u32(*c as usize); } else { later.push((o.here(), &t.colours)); o.u32(0); } }
        }
        for (at, c) in later { let h = o.here(); o.put(at, h - at); for i in 0..=self.frames as usize { o.u32(*c.get(i).unwrap_or(&c[c.len() - 1]) as usize); } }
        done(o)
    }
}
impl TintTrack {
    /// The few colours between which it blends evenly.
    pub fn stops(&self) -> Vec<(usize, [u8; 4])> {
        let c: Vec<[u8; 4]> = self.colours.iter().map(|c| c.to_be_bytes()).collect();
        let mut keep = vec![0];
        let mut a = 0;
        while a + 1 < c.len() {
            let fits = |b: usize| (a..=b).all(|i| (0..4).all(|k| { let t = (i - a) as f32 / (b - a) as f32; (c[a][k] as f32 + (c[b][k] as f32 - c[a][k] as f32) * t - c[i][k] as f32).abs() <= 2.5 }));
            let mut b = a + 1;
            while b + 1 < c.len() && fits(b + 1) { b += 1; }
            keep.push(b);
            a = b;
        }
        keep.into_iter().map(|i| (i, c[i])).collect()
    }
    pub fn set_stops(&mut self, s: &[(usize, [u8; 4])], frames: u16) {
        let n = !self.mask;
        self.colours = if s.len() < 2 { vec![u32::from_be_bytes(s.first().map_or([255; 4], |x| x.1)) & n] } else {
            (0..=frames as usize).map(|f| {
                let i = s.partition_point(|x| x.0 <= f).clamp(1, s.len() - 1);
                let (a, b) = (s[i - 1], s[i]);
                let t = ((f as f32 - a.0 as f32) / (b.0 as f32 - a.0 as f32).max(1.)).clamp(0., 1.);
                u32::from_be_bytes(std::array::from_fn(|k| (a.1[k] as f32 + (b.1[k] as f32 - a.1[k] as f32) * t).round() as u8)) & n
            }).collect()
        };
    }
}
/// The shortest loop in which every one of these speeds (whole rounds a second) comes out even, and how far off the worst one is.
pub fn even_loop(rates: &[f32]) -> u16 { (20..=3600u16).map(|n| (n, off(rates, n))).find(|x| x.1 < 0.01).or_else(|| (20..=3600).map(|n| (n, off(rates, n))).min_by(|a, b| a.1.total_cmp(&b.1))).map_or(60, |x| x.0) }
fn off(rates: &[f32], n: u16) -> f32 { rates.iter().filter(|r| **r != 0.).map(|r| { let t = r * n as f32 / 60.; let k = if t.round() == 0. { t.signum() } else { t.round() }; ((k - t) / t).abs() }).fold(0., f32::max) }
/// A copy of a list of files with room for one more; how to name it.
fn fresh(names: Vec<&str>, base: &str) -> String { if !names.contains(&base) { return base.into(); } (2..).map(|i| format!("{base}{i}")).find(|n| !names.contains(&n.as_str())).unwrap() }
impl SlideTrack {
    /// Pictures a second to the right and up, and rounds a second, if it moves evenly.
    pub fn flow(&self, frames: u16) -> Option<[f32; 3]> {
        let n = frames as f32;
        if self.curves[..2].iter().any(|c| c.straight(n).is_none_or(|v| (v.0 - v.1).abs() > 1e-3)) { return None; }
        let r = |i: usize, k: f32| self.curves[i].straight(n).map(|v| (v.1 - v.0) / k * 60. / n.max(1.));
        Some([r(3, 1.)?, r(4, 1.)?, r(2, 360.)?])
    }
    fn set_flow(&mut self, r: [f32; 3], frames: u16) {
        for (i, k, r) in [(3, 1., r[0]), (4, 1., r[1]), (2, 360., r[2])] {
            let a = self.curves[i].at(0.);
            let t = r * frames as f32 / 60.;
            let t = if r != 0. && t.round() == 0. { t.signum() } else { t.round() };
            self.curves[i] = Curve::line(a, a + t * k, frames as f32);
        }
    }
}
impl Anims {
    pub fn slide_of(&self, material: &str) -> Option<usize> { self.slides.iter().position(|s| s.tracks.iter().any(|t| t.material == material)) }
    pub fn swap_of(&self, material: &str) -> Option<usize> { self.swaps.iter().position(|s| s.tracks.iter().any(|t| t.material == material)) }
    pub fn tint_of(&self, material: &str) -> Option<usize> { self.tints.iter().position(|s| s.tracks.iter().any(|t| t.material == material)) }
    /// Gives a material these movements. `frames` asks for a length; without it the one that suits the speeds is taken.
    /// Everything in a file shares one length, so the material goes to a file that fits.
    pub fn put_slide(&mut self, model: &str, material: &str, mode: u32, mut tracks: Vec<SlideTrack>, flows: &[(usize, [f32; 3])], frames: Option<u16>) -> Result<(), String> {
        let was = self.slide_of(material);
        let (length, mode) = was.map_or((0, mode), |i| (self.slides[i].frames, self.slides[i].mode));
        // a new one is as long as asked for
        let length = if length > 0 { length } else { frames.unwrap_or(0) };
        for s in &mut self.slides { s.tracks.retain(|t| t.material != material); }
        let bent = tracks.iter().any(|t| !flows.iter().any(|f| f.0 == t.layer));
        let rates: Vec<f32> = flows.iter().flat_map(|f| f.1).collect();
        let free = FREE.contains(&model);
        let want = frames.unwrap_or(if bent { length } else { even_loop(&rates) }).max(1);
        if !tracks.is_empty() {
            let fits = |s: &Slide| s.mode == mode && (s.frames == want || frames.is_none() && !bent && off(&rates, s.frames) < 0.01);
            let empty = self.slides.iter().position(|s| s.tracks.is_empty());
            let i = match self.slides.iter().position(|s| !s.tracks.is_empty() && fits(s)) {
                Some(i) => i,
                None if empty.is_some() => { let i = empty.unwrap(); (self.slides[i].frames, self.slides[i].mode) = (want, mode); i }
                None if free && self.slides.len() < MOST => { let name = fresh(self.slides.iter().map(|s| s.name.as_str()).collect(), model); self.slides.push(Slide { name, frames: want, repeats: true, mode, tracks: vec![] }); self.slides.len() - 1 }
                None => (0..self.slides.len()).filter(|i| self.slides[*i].mode == mode).min_by(|a, b| { let w = |i: usize| if bent || frames.is_some() { (self.slides[i].frames as f32 - want as f32).abs() } else { off(&rates, self.slides[i].frames) }; w(*a).total_cmp(&w(*b)) }).ok_or(NONE)?,
            };
            let n = self.slides[i].frames;
            for t in &mut tracks {
                if let Some(f) = flows.iter().find(|f| f.0 == t.layer) { t.set_flow(f.1, n); } else if length > 0 && length != n { let k = n as f32 / length as f32; for c in &mut t.curves { c.stretch(k); } }
            }
            self.slides[i].tracks.append(&mut tracks);
        }
        self.slides.retain(|s| !s.tracks.is_empty());
        Ok(())
    }
    /// The same for changing pictures.
    pub fn put_swap(&mut self, model: &str, material: &str, tracks: Vec<SwapTrack>, frames: u16) -> Result<(), String> {
        for s in &mut self.swaps { s.tracks.retain(|t| t.material != material); }
        if !tracks.is_empty() {
            let i = match self.swaps.iter().position(|s| s.frames == frames && !s.tracks.is_empty()).or_else(|| self.swaps.iter().position(|s| s.tracks.is_empty())) {
                Some(i) => { self.swaps[i].frames = frames; i }
                None if FREE.contains(&model) && self.swaps.len() < MOST => { let name = fresh(self.swaps.iter().map(|s| s.name.as_str()).collect(), model); self.swaps.push(Swap { name, frames, repeats: true, tracks: vec![] }); self.swaps.len() - 1 }
                None => return Err(full(self.swaps.iter().map(|s| s.frames))),
            };
            self.swaps[i].tracks.extend(tracks);
        }
        self.swaps.retain(|s| !s.tracks.is_empty());
        Ok(())
    }
    /// The same for changing colours.
    pub fn put_tint(&mut self, model: &str, material: &str, tracks: Vec<TintTrack>, frames: u16) -> Result<(), String> {
        for s in &mut self.tints { s.tracks.retain(|t| t.material != material); }
        if !tracks.is_empty() {
            let i = match self.tints.iter().position(|s| s.frames == frames && !s.tracks.is_empty()).or_else(|| self.tints.iter().position(|s| s.tracks.is_empty())) {
                Some(i) => { self.tints[i].frames = frames; i }
                None if FREE.contains(&model) && self.tints.len() < MOST => { let name = fresh(self.tints.iter().map(|s| s.name.as_str()).collect(), model); self.tints.push(Tint { name, frames, repeats: true, tracks: vec![] }); self.tints.len() - 1 }
                None => return Err(full(self.tints.iter().map(|s| s.frames))),
            };
            self.tints[i].tracks.extend(tracks);
        }
        self.tints.retain(|s| !s.tracks.is_empty());
        Ok(())
    }
    /// All movements of one material, called `new` there.
    pub fn of(&self, material: &str, new: &str) -> Self {
        let name = String::new; let mut o = Self::default();
        for s in &self.slides { let tracks: Vec<_> = s.tracks.iter().filter(|t| t.material == material).map(|t| SlideTrack { material: new.into(), ..t.clone() }).collect(); if !tracks.is_empty() { o.slides.push(Slide { name: name(), tracks, ..*s }); } }
        for s in &self.swaps { let tracks: Vec<_> = s.tracks.iter().filter(|t| t.material == material).map(|t| SwapTrack { material: new.into(), ..t.clone() }).collect(); if !tracks.is_empty() { o.swaps.push(Swap { name: name(), tracks, ..*s }); } }
        for s in &self.tints { let tracks: Vec<_> = s.tracks.iter().filter(|t| t.material == material).map(|t| TintTrack { material: new.into(), ..t.clone() }).collect(); if !tracks.is_empty() { o.tints.push(Tint { name: name(), tracks, ..*s }); } }
        o
    }
    /// Takes in movements of a material from another file. Where the game allows no further length, they are made as long as the nearest one.
    /// False if something had to stay behind.
    pub fn take(&mut self, model: &str, material: &str, from: &Anims) -> bool {
        let near = |l: Vec<u16>, n: u16| l.into_iter().min_by_key(|x| x.abs_diff(n)); let mut all = true;
        for s in &from.slides { all &= self.put_slide(model, material, s.mode, s.tracks.clone(), &[], Some(s.frames)).is_ok(); }
        for s in &from.swaps { if self.put_swap(model, material, s.tracks.clone(), s.frames).is_err() {
            let Some(n) = near(self.swaps.iter().map(|s| s.frames).collect(), s.frames) else { all = false; continue }; let k = n as f32 / s.frames.max(1) as f32; let mut t = s.tracks.clone(); for x in t.iter_mut().flat_map(|t| &mut t.steps) { x.0 = (x.0 * k).round(); } all &= self.put_swap(model, material, t, n).is_ok();
        } }
        for s in &from.tints { if self.put_tint(model, material, s.tracks.clone(), s.frames).is_err() {
            let Some(n) = near(self.tints.iter().map(|s| s.frames).collect(), s.frames) else { all = false; continue }; let mut t = s.tracks.clone(); for t in t.iter_mut().filter(|t| t.colours.len() > 1) { let (old, more) = (t.colours.clone(), t.colours.len().saturating_sub(s.frames as usize)); let len = n as usize + more; t.colours = (0..len).map(|i| old[i * (old.len() - 1) / (len - 1).max(1)]).collect(); } all &= self.put_tint(model, material, t, n).is_ok();
        } }
        all
    }
    /// Writes what differs from `old` into the file.
    pub fn save(&self, old: &Anims, b: &mut Brres) -> Res<()> {
        renew(b, SLIDES, &old.slides, &self.slides, |s| &s.name, |s, n| Slide { name: n, ..s.clone() }.write())?;
        renew(b, SWAPS, &old.swaps, &self.swaps, |s| &s.name, |s, n| Swap { name: n, ..s.clone() }.write())?;
        renew(b, TINTS, &old.tints, &self.tints, |s| &s.name, |s, n| Tint { name: n, ..s.clone() }.write())?;
        Ok(())
    }
}
/// Writes the movements of one kind that changed. Some files hold several with the same name: those all get one of their own first.
fn renew<T: PartialEq>(b: &mut Brres, folder: &str, old: &[T], new: &[T], name: impl Fn(&T) -> &String, made: impl Fn(&T, String) -> Made) -> Res<()> {
    if old == new { return Ok(()); }
    let twice = |n: &String| old.iter().chain(new).any(|x| name(x) == n && (old.iter().filter(|y| name(y) == n).count() > 1 || new.iter().filter(|y| name(y) == n).count() > 1));
    for s in old.iter().filter(|s| twice(name(s)) || !new.iter().any(|x| name(x) == name(s))) { b.put(folder, name(s), None)?; }
    let mut taken: Vec<String> = new.iter().map(|s| name(s).clone()).collect(); let mut had: Vec<&String> = vec![];
    for s in new {
        let n = name(s); let again = had.contains(&n); had.push(n);
        if !twice(n) && old.contains(s) { continue; }
        let n = if again { let f = fresh(taken.iter().map(String::as_str).collect(), n); taken.push(f.clone()); f } else { n.clone() };
        b.put(folder, &n, Some(&made(s, n.clone())))?;
    }
    Ok(())
}
const NONE: &str = "The game plays only movements this object already has, so none can be added.";
fn full(l: impl Iterator<Item = u16>) -> String { let mut l: Vec<u16> = l.collect(); l.sort(); l.dedup(); format!("The game plays only the movements this object already has, so the new one must be as long as one of them: {} frames.", l.iter().map(u16::to_string).collect::<Vec<_>>().join(" or ")) }
/// A new picture as a file for a BRRES, in the given format.
pub fn new_picture(name: &str, i: &crate::tex::Image, format: u32) -> Res<Made> { new_picture_with(name, i, format, false) }
/// The same, with smaller versions for far away.
pub fn new_picture_with(name: &str, i: &crate::tex::Image, format: u32, small: bool) -> Res<Made> {
    let mut l = vec![i.clone()];
    while small && l.len() < 6 && l.last().is_some_and(|x| x.w > 8 && x.h > 8) { let n = l.last().unwrap().half(); l.push(n); }
    let mut o = begin(b"TEX0", 1);
    o.u32(0x40); o.name(0, name); o.u32(0);
    o.u16(i.w as usize); o.u16(i.h as usize); o.u32(format as usize); o.u32(l.len()); o.f32(0.); o.f32((l.len() - 1) as f32);
    o.b.resize(0x40, 0);
    for x in &l { o.b.extend(crate::tex::encode(format, x)?); }
    Ok(done(o))
}
const MARK: &[u8] = b"MKWS";
impl Brres {
    /// A picture or palette exactly as it is, to put into another file, there called `new`.
    pub fn as_it_is(&self, folder: &str, name: &str, new: &str) -> Option<Made> {
        let f = self.list(folder).find(|f| f.name == name)?; let n = B(&self.bytes).u32(f.at + 4).ok()? as usize; let mut data = self.bytes.get(f.at..f.at + n)?.to_vec(); if data.len() < 0x20 { return None; }
        // the way back to the file around it, which is a new one now
        data[12..16].fill(0); while data.len() % 4 != 0 { data.push(0); } Some(Made { data, names: vec![(0x14, 0, new.into())] })
    }
    /// Everything of a picture but its name.
    pub fn same_as(&self, folder: &str, name: &str, o: &Brres, other: &str) -> bool { let g = |b: &Brres, n: &str| Some(b.as_it_is(folder, n, "")?.data).map(|mut d| { d[0x14..0x18].fill(0); d }); let a = g(self, name); a.is_some() && a == g(o, other) }
    /// Adds a file or puts it in place of the one with this name. What's there already stays byte for byte.
    pub fn put(&mut self, folder: &str, name: &str, made: Option<&Made>) -> Res<()> { self.redo(folder, name, made, None) }
    /// Gives a file inside another name. All else about it stays.
    pub fn rename(&mut self, folder: &str, name: &str, new: &str) -> Res<()> {
        if name == new { return Ok(()); } if !self.list(folder).any(|f| f.name == name) { return Err(format!("There's no \"{name}\" in this file.")); } if self.list(folder).any(|f| f.name == new) { return Err(format!("There's a \"{new}\" in this file already.")); } self.redo(folder, name, None, Some(new))
    }
    fn redo(&mut self, folder: &str, name: &str, made: Option<&Made>, called: Option<&str>) -> Res<()> {
        let b = B(&self.bytes);
        let root = b.u16(12)?;
        let mut list: Vec<(String, usize, Vec<(String, usize, usize)>)> = vec![];
        for (n, at, d) in b.dict_at(root + 8)? { list.push((n, at, b.dict_at(d)?)); }
        // some files keep names right behind the list, or even inside its part, so all of that stays together
        let start = root + b.u32(root + 4)? as usize;
        let start = if list.iter().flat_map(|f| &f.2).any(|x| x.1 < start) { root } else { start };
        if list.iter().flat_map(|f| &f.2).any(|x| x.2 < start || x.1 < start) || start > self.bytes.len() { return Err("The model file's list is damaged.".into()); }
        let mut body = self.bytes[start..].to_vec();
        // files from an earlier change carry a mark and can go for good
        let (mut cut, mut spot) = (None, None);
        if called.is_none() && let Some(f) = list.iter_mut().find(|f| f.0 == folder) && let Some(i) = f.2.iter().position(|x| x.0 == name) {
            spot = Some(i);
            let at = f.2.remove(i).2;
            let end = at + b.u32(at + 4)? as usize;
            if self.bytes.get(end..end + 4) == Some(MARK) { cut = Some((at, b.u32(end + 4)? as usize)); }
        }
        if let Some((at, n)) = cut {
            body.drain(at - start..(at - start + n).min(body.len()));
            let back = |p: &mut usize| if *p > at { *p -= n; };
            for f in &mut list { for x in &mut f.2 { back(&mut x.1); back(&mut x.2); } }
        }
        while !(start + body.len()).is_multiple_of(32) { body.push(0); }
        if let Some(new) = called && let Some(x) = list.iter_mut().filter(|f| f.0 == folder).flat_map(|f| &mut f.2).find(|x| x.0 == name) {
            body.extend((new.len() as u32).to_be_bytes()); let word = start + body.len(); body.extend(new.as_bytes()); body.push(0); while !(start + body.len()).is_multiple_of(32) { body.push(0); } (x.0, x.1) = (new.into(), word);
            // a model tells its name itself too, behind the list of its parts
            let p = x.2; if self.bytes.get(p..p + 4) == Some(b"MDL0") { let at = p + if b.u32(p + 8)? >= 10 { 0x48 } else { 0x3C }; body[at - start..at - start + 4].copy_from_slice(&((word - p) as u32).to_be_bytes()); }
        }
        if let Some(made) = made {
            let at = start + body.len();
            let mut d = made.data.clone();
            d.extend(MARK); let size = d.len(); d.extend([0; 4]);
            let text = |d: &mut Vec<u8>, s: &str| { while d.len() % 4 != 0 { d.push(0); } d.extend((s.len() as u32).to_be_bytes()); let p = d.len(); d.extend(s.as_bytes()); d.push(0); p };
            let mut had: Vec<(String, usize)> = vec![];
            for (p, base, s) in &made.names {
                let to = match had.iter().find(|h| h.0 == *s) { Some(h) => h.1, None => { let t = text(&mut d, s); had.push((s.clone(), t)); t } };
                d[*p..p + 4].copy_from_slice(&((to - base) as u32).to_be_bytes());
            }
            let own = match had.iter().find(|h| h.0 == name) { Some(h) => h.1, None => text(&mut d, name) };
            let f = match list.iter().position(|f| f.0 == folder) { Some(i) => i, None => { list.push((folder.into(), 0, vec![])); list.len() - 1 } };
            let i = spot.unwrap_or(list[f].2.len());
            list[f].2.insert(i, (name.into(), at + own, at));
            while d.len() % 32 != 0 { d.push(0); }
            let n = d.len() as u32;
            d[size..size + 4].copy_from_slice(&n.to_be_bytes());
            body.extend(d);
        }
        list.retain(|f| !f.2.is_empty());
        // the list of files at the start grows, so everything behind it moves
        let size = 8 + list.iter().map(|f| 24 + 16 * f.2.len()).sum::<usize>() + 24 + 16 * list.len();
        // folder names stand right behind the list, so they never go away with a file
        let mut words = vec![];
        for f in &mut list { while words.len() % 4 != 0 { words.push(0); } words.extend((f.0.len() as u32).to_be_bytes()); f.1 = root + size + words.len(); words.extend(f.0.as_bytes()); words.push(0); }
        let new = (root + size + words.len()).next_multiple_of(32) + start % 32;
        let mut o = self.bytes[..root].to_vec();
        o.extend(b"root"); o.extend(((new - root) as u32).to_be_bytes());
        let mut group = |names: Vec<String>, spots: Vec<(usize, usize)>| {
            let g = o.len();
            o.extend((8 + 16 * (names.len() as u32 + 1)).to_be_bytes()); o.extend((names.len() as u32).to_be_bytes());
            for (i, t) in tree(&names).into_iter().enumerate() {
                for v in [t.0 as usize, 0, t.1, t.2] { o.extend((v as u16).to_be_bytes()); }
                let (n, d) = if i == 0 { (g, g) } else { spots[i - 1] };
                o.extend(((n - g) as u32).to_be_bytes()); o.extend(((d - g) as u32).to_be_bytes());
            }
        };
        let moved = |p: usize| p - start + new;
        let mut at = root + 8 + 24 + 16 * list.len();
        group(list.iter().map(|f| f.0.clone()).collect(), list.iter().map(|f| { let a = at; at += 24 + 16 * f.2.len(); (f.1, a) }).collect());
        for f in &list { group(f.2.iter().map(|x| x.0.clone()).collect(), f.2.iter().map(|x| (moved(x.1), moved(x.2))).collect()); }
        o.extend(words);
        o.resize(new, 0);
        o.extend(body);
        let mut count = 1u16;
        for f in &list { for x in &f.2 {
            count += 1;
            let p = moved(x.2);
            // every file knows the way back to the start
            o[p + 12..p + 16].copy_from_slice(&(-(p as i32)).to_be_bytes());
        } }
        let n = o.len() as u32;
        o[8..12].copy_from_slice(&n.to_be_bytes());
        o[14..16].copy_from_slice(&count.to_be_bytes());
        *self = Self::parse(&o)?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speeds_come_out_even() {
        for r in [0.05, 0.25, 1., 2.3, -0.7] { let n = even_loop(&[r]); assert!(off(&[r], n) < 0.01, "{r} in {n}"); }
        let n = even_loop(&[0.1, 0.25]);
        assert!(off(&[0.1, 0.25], n) < 0.01, "{n}");
    }
    #[test]
    fn a_material_moves_and_stops() {
        let mut a = Anims::default();
        let t = |m: &str| SlideTrack { material: m.into(), layer: 0, curves: [Curve::Fixed(1.), Curve::Fixed(1.), Curve::Fixed(0.), Curve::Fixed(0.), Curve::Fixed(0.)] };
        a.put_slide("course", "water", 0, vec![t("water")], &[(0, [0.5, 0., 0.])], None).unwrap();
        a.put_slide("course", "lava", 0, vec![t("lava")], &[(0, [0.07, -0.3, 0.])], None).unwrap();
        for (m, want) in [("water", [0.5, 0., 0.]), ("lava", [0.07, -0.3, 0.])] {
            let s = &a.slides[a.slide_of(m).unwrap()];
            let f = s.tracks.iter().find(|x| x.material == m).unwrap().flow(s.frames).unwrap();
            assert!(f.iter().zip(want).all(|(a, b)| (a - b).abs() <= b.abs() * 0.011), "{m} {f:?}");
        }
        a.put_slide("course", "water", 0, vec![], &[], None).unwrap();
        assert!(a.slide_of("water").is_none() && a.slide_of("lava").is_some());
        assert!(Anims::default().put_slide("coin", "gold", 0, vec![t("gold")], &[(0, [1., 0., 0.])], None).is_err());
    }
}
