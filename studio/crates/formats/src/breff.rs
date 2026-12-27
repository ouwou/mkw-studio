//! Particle effects: `.breff` (how they behave) and `.breft` (their pictures), read and written, and played for the preview.
use crate::kmp::{Field, Kind::*, a, f, get_f32, get_u16, get_u32};

/// One emitter: a source of particles.
#[derive(Clone, PartialEq, Debug)]
pub struct Effect {
    pub name: String,
    /// How and where particles appear.
    pub head: Vec<u8>,
    /// What each particle looks like at first.
    pub look: Vec<u8>,
    /// What changes over a particle's life, then what changes over the emitter's life.
    pub tracks: [Tracks; 2],
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Tracks { init: u16, spare: Vec<u8>, pub list: Vec<Track> }
/// A value that changes over time, kept as the file has it.
#[derive(Clone, PartialEq, Debug)]
pub struct Track(pub Vec<u8>);
#[derive(Clone, PartialEq, Debug)]
pub struct Effects { start: Vec<u8>, pub name: String, pub list: Vec<Effect> }

const SHORT: &str = "This particle file is damaged.";
fn cut(b: &[u8], at: usize, n: usize) -> Result<&[u8], String> { at.checked_add(n).and_then(|e| b.get(at..e)).ok_or_else(|| SHORT.into()) }
fn u32_at(b: &[u8], at: usize) -> Result<usize, String> { Ok(u32::from_be_bytes(cut(b, at, 4)?.try_into().unwrap()) as usize) }
fn u16_at(b: &[u8], at: usize) -> Result<usize, String> { Ok(u16::from_be_bytes(cut(b, at, 2)?.try_into().unwrap()) as usize) }
/// The list both files start with: where it begins, then name, place and size of everything in it.
fn table(b: &[u8], magic: &[u8]) -> Result<(usize, Vec<(String, usize, usize)>), String> {
    if !b.starts_with(magic) { return Err("This isn't a particle file.".into()); }
    let t = 0x18 + u32_at(b, 0x18)?;
    let mut o = t + 8;
    let mut l = vec![];
    for _ in 0..u16_at(b, t + 4)? {
        let n = u16_at(b, o)?;
        let name = String::from_utf8_lossy(cut(b, o + 2, n)?).trim_end_matches('\0').to_owned();
        l.push((name, t + u32_at(b, o + 2 + n)?, u32_at(b, o + 6 + n)?));
        o += n + 10;
    }
    Ok((t, l))
}
/// Puts the pieces behind a new list, and the sizes into the header.
fn join(start: &[u8], items: &[(String, Vec<u8>)], align: usize) -> Vec<u8> {
    let mut size = 8 + items.iter().map(|i| i.0.len() + 11).sum::<usize>();
    size = size.next_multiple_of(4);
    let t = start.len();
    let first = (t + size).next_multiple_of(align) - t;
    let mut o = start.to_vec();
    o.extend((size as u32).to_be_bytes()); o.extend((items.len() as u16).to_be_bytes()); o.extend([0; 2]);
    let mut at = first;
    for (n, d) in items {
        o.extend((n.len() as u16 + 1).to_be_bytes()); o.extend(n.as_bytes()); o.push(0);
        o.extend((at as u32).to_be_bytes()); o.extend((d.len() as u32).to_be_bytes());
        at = (at + d.len()).next_multiple_of(align);
    }
    o.resize(t + first, 0);
    for (_, d) in items { o.resize((o.len()).next_multiple_of(align), 0); o.extend(d); }
    let n = o.len();
    o[8..12].copy_from_slice(&(n as u32).to_be_bytes());
    o[0x14..0x18].copy_from_slice(&(n as u32 - 0x18).to_be_bytes());
    o
}
fn title(b: &[u8]) -> Result<String, String> { let n = u16_at(b, 0x24)?; Ok(String::from_utf8_lossy(cut(b, 0x28, n)?).trim_end_matches('\0').to_owned()) }

impl Effects {
    pub fn parse(b: &[u8]) -> Result<Self, String> {
        let (t, l) = table(b, b"REFF")?;
        let mut list = vec![];
        for (name, at, size) in l {
            let e = cut(b, at, size)?;
            let n = u32_at(e, 4)?;
            let head = cut(e, 8, n)?.to_vec();
            let m = u32_at(e, 8 + n)?;
            let look = cut(e, 12 + n, m)?.to_vec();
            if head.len() < 332 || look.len() < 0x7C { return Err(SHORT.into()); }
            let mut o = 12 + n + m;
            // both lists of sizes come first, then the data of both
            let mut sizes = [vec![], vec![]];
            let mut tracks = [Tracks::default(), Tracks::default()];
            for g in 0..2 {
                let k = u16_at(e, o)?;
                tracks[g] = Tracks { init: u16_at(e, o + 2)? as u16, spare: cut(e, o + 4, k * 4)?.to_vec(), list: vec![] };
                sizes[g] = (0..k).map(|i| u32_at(e, o + 4 + k * 4 + i * 4)).collect::<Result<_, _>>()?;
                o += 4 + k * 8;
            }
            for g in 0..2 { for &z in &sizes[g] { if z < 32 { return Err(SHORT.into()); } tracks[g].list.push(Track(cut(e, o, z)?.to_vec())); o += z; } }
            list.push(Effect { name, head, look, tracks });
        }
        Ok(Self { start: cut(b, 0, t)?.to_vec(), name: title(b)?, list })
    }
    pub fn write(&self) -> Vec<u8> {
        let items: Vec<_> = self.list.iter().map(|e| {
            let mut o = vec![0; 4];
            o.extend((e.head.len() as u32).to_be_bytes()); o.extend(&e.head);
            o.extend((e.look.len() as u32).to_be_bytes()); o.extend(&e.look);
            for t in &e.tracks {
                o.extend((t.list.len() as u16).to_be_bytes()); o.extend(t.init.to_be_bytes());
                let mut s = t.spare.clone(); s.resize(t.list.len() * 4, 0); o.extend(s);
                for x in &t.list { o.extend((x.0.len() as u32).to_be_bytes()); }
            }
            for x in e.tracks.iter().flat_map(|t| &t.list) { o.extend(&x.0); }
            (e.name.clone(), o)
        }).collect();
        join(&self.start, &items, 4)
    }
    pub fn get(&self, name: &str) -> Option<usize> { self.list.iter().position(|e| e.name == name) }
}

/// The pictures of a `.breft`: name, width, height, format and pixels.
pub struct Picture { pub name: String, pub w: usize, pub h: usize, pub format: u32, pub data: std::ops::Range<usize>, pub colours: std::ops::Range<usize>, pub colour_format: u32 }
pub fn pictures(b: &[u8]) -> Result<Vec<Picture>, String> {
    table(b, b"REFT")?.1.into_iter().map(|(name, at, size)| {
        // the size in the list leaves out this picture's own header
        let e = cut(b, at, 32 + size)?;
        let (n, pal) = (u32_at(e, 8)?, u32_at(e, 16)?);
        cut(b, at + 32, n)?;
        Ok(Picture { name, w: u16_at(e, 4)?, h: u16_at(e, 6)?, format: e[12] as u32, data: at + 32..at + 32 + n, colours: at + 32 + n..(at + 32 + n + pal).min(b.len()), colour_format: e[13] as u32 })
    }).collect()
}

pub static WHERE: [Field; 10] = [
    f(7, Pick(&[(0, "A disc"), (1, "A line"), (5, "A box"), (7, "A cylinder"), (8, "A ball"), (9, "One point"), (10, "A ring")]), "They appear in", "The shape in which new particles appear."),
    f(28, F32, "Size", "Size of the shape: its radius, or its length along X."),
    f(32, F32, "Size 2", "Box: its length along Y. Round shapes: how much of the inside is filled, in percent. 100 is only the rim."),
    f(36, F32, "Size 3", "Box: its length along Z. Round shapes: the angle at which it begins, in radians."),
    f(40, F32, "Size 4", "Round shapes: the angle at which it ends, in radians. 6.28 is all the way round."),
    f(44, F32, "Size 5", "Disc: its radius along Z. Ball and cylinder: the height."),
    f(48, F32, "Size 6", "Ball and cylinder: radius along Z."),
    f(120, Vec3, "Offset", "Moves the source away from the place where the effect is."),
    a(108, Vec3, "Rotation", "Turns the whole source, in radians."),
    a(96, Vec3, "Size", "Size of the whole source."),
];
pub static MANY: [Field; 9] = [
    f(16, F32, "At once", "How many particles appear each time."),
    f(24, U16, "Pause", "Frames between two times; 60 are a second. 0 makes some every frame."),
    f(10, U16, "They live", "Frames until a particle is gone; 60 are a second."),
    f(12, U8, "Life varies", "By how many percent lives differ from each other."),
    f(8, U16, "Goes on for", "Frames the source keeps going. 65,535 is forever."),
    f(20, U16, "Starts after", "Frames before the first particle."),
    a(14, U8, "Pause varies", "In percent."),
    a(15, U8, "Number varies", "In percent."),
    a(52, U16, "Steps", "On discs and rings: into how many equal steps the circle is divided. 0 is anywhere."),
];
pub static MOVE: [Field; 9] = [
    f(56, F32, "Outwards", "Speed away from the middle, in units per frame."),
    f(60, F32, "Upwards", "Speed along the source's own up."),
    f(64, F32, "Any way", "Speed in a random direction."),
    f(68, F32, "Off the surface", "Speed straight off the shape."),
    f(76, F32, "One way", "Speed in the direction set under Advanced."),
    f(54, U8, "Speed varies", "By how many percent speeds differ from each other."),
    a(80, F32, "One way, spread", "How far it fans out, in radians."),
    a(84, Vec3, "One way, direction", "The turn of that direction, in radians."),
    a(72, F32, "Off the surface, spread", "How far it fans out, in radians."),
];
pub static LOOKS: [Field; 10] = [
    f(0, Rgb, "Bright parts", "Colour where the picture is bright."),
    f(4, Rgb, "Dark parts", "Colour where the picture is dark."),
    f(3, U8, "Visible", "255 is solid, 0 invisible."),
    f(16, F32, "Width", "In units. An item box is about 250 wide."),
    f(20, F32, "Height", "In units."),
    a(24, F32, "Stretch X", "Times the width."),
    a(28, F32, "Stretch Y", "Times the height."),
    a(32, Vec3, "Turned by", "In radians."),
    a(0x70, Vec3, "Random turn", "Every particle starts turned by up to this much, in radians."),
    a(7, U8, "Dark parts visible", "Only used by some special effects."),
];
pub static DRAW: [Field; 3] = [
    f(242, Pick(&[(5, "Over what's behind"), (1, "Adding light"), (0, "Solid")]), "Is drawn", "Adding light suits fire, sparks and flashes; the other suits smoke and dust."),
    f(320, Pick(&[(0, "Dots"), (1, "Lines"), (2, "Free in space"), (3, "Facing the camera"), (4, "Along their way"), (5, "A ribbon"), (6, "A smooth ribbon")]), "Particles are", "How the flat pictures stand."),
    a(328, F32, "Nearer by", "Draws them as if they were this much nearer to the camera, so the ground doesn't cut them."),
];

impl Track {
    pub fn baked(&self) -> bool { self.0[0] == 0xAB }
    pub fn kind(&self) -> u8 { self.0[2] }
    pub fn target(&self) -> u8 { self.0[1] }
    fn part(&self, k: usize) -> usize { get_u32(&self.0, 12 + k * 4) as usize }
    pub fn frames(&self) -> usize { get_u16(&self.0, 8) as usize }
    /// Which parts of the value it sets, e.g. red and green but not blue.
    pub fn parts(&self) -> Vec<usize> { (0..8).filter(|k| self.0[3] >> k & 1 == 1).collect() }
    fn unit(&self) -> usize { if self.kind() == 0 { 1 } else { 4 } }
    pub fn is_colour(&self) -> bool { self.kind() == 0 }
    /// Whether the editor can show it as a curve.
    pub fn curve(&self) -> bool { matches!(self.kind(), 0 | 3 | 6 | 11) }
    fn wide(&self) -> usize { let n = self.parts().len() * self.unit(); n.next_multiple_of(if self.kind() == 0 { 2 } else { 4 }) }
    pub fn plain(&self, group: usize) -> String {
        let colour = |n: &str| match self.0[3] { 1 if self.target() % 4 == 3 => format!("How visible {n}"), _ => format!("Colour of {n}") };
        match (self.kind(), self.target()) {
            _ if group == 1 => match self.target() { 8 => "How many appear", 0x2C => "Size of the source", 0x48 => "Speed", _ => "A setting of the source" }.into(),
            (0, 0) => colour("the bright parts"), (0, 3) => "Visible".into(), (0, 4) => colour("the dark parts"), (0, 7 | 0xB | 0xF) => "Visible, second part".into(), (0, _) => "Second pair of colours".into(),
            (3, 0x10) => "Size".into(), (3, 0x18) => "Stretch".into(), (3, 0x2C..=0x43) => "Size of the picture on it".into(), (3, 0x44..=0x4F) => "Turn of the picture on it".into(), (3, 0x50..=0x67) => "Slide of the picture on it".into(),
            (4, _) => "Which picture".into(), (5, _) => "Starts other sources".into(), (6, _) => "Turn".into(), (2, _) => "Bounces off the ground".into(),
            (7, 0) => "Pull, like gravity".into(), (7, 1) => "Speeds up or slows down".into(), (7, 2) => "Pull towards a point".into(), (7, 3) => "Pull towards a point, by distance".into(), (7, 4) => "Whirl".into(), (7, 6) => "Turning way".into(), (7, 7) => "Flutter".into(), (7, 8) => "Trailing".into(),
            _ => "Something else".into(),
        }
    }
    /// Settings that sit behind the times: gravity, slowing down and so on.
    pub fn force(&self) -> Option<(usize, &'static [Field])> {
        static PULL: [Field; 2] = [f(4, F32, "Strength", "Units per frame, gained each frame."), f(8, Vec3, "Direction", "The turn of up, in radians. 3.14 along X makes it down.")];
        static SLOW: [Field; 1] = [f(4, F32, "Speed kept", "Part of the speed left after each frame. Below 1 slows down, above 1 speeds up.")];
        static POINT: [Field; 2] = [f(4, F32, "Strength", "Units per frame, gained each frame."), f(8, Vec3, "Point", "Where it pulls to, from the middle of the source.")];
        static TURN: [Field; 2] = [f(4, F32, "Angle", "Radians each frame."), f(8, Vec3, "Around", "The turn of the axis, in radians.")];
        static FLUTTER: [Field; 3] = [f(3, U8, "Every", "Frames between two pushes."), f(4, F32, "Strength", "Units per frame."), f(8, F32, "Spread", "How far the way may change, in radians.")];
        let at = 32 + (0..4).map(|k| self.part(k)).sum::<usize>();
        if self.kind() != 7 || self.part(4) < 8 || at + self.part(4) > self.0.len() { return None; }
        Some((at, match self.target() { 0 => &PULL, 1 => &SLOW, 2 if self.part(4) >= 20 => &POINT, 6 if self.part(4) >= 20 => &TURN, 7 if self.part(4) >= 12 => &FLUTTER, _ => return None }))
    }
    /// The names at the end of tracks that pick a picture or start other sources.
    pub fn names(&self) -> Vec<String> {
        let at = 32 + (0..3).map(|k| self.part(k)).sum::<usize>();
        if self.part(3) < 4 || at + 4 > self.0.len() { return vec![]; }
        // a place for a pointer per name comes first
        let n = get_u16(&self.0, at);
        let mut o = at + 4 + n as usize * 4;
        (0..n).map_while(|_| { let n = u16_at(&self.0, o).ok()?; let s = cut(&self.0, o + 2, n).ok()?; o += n + 2; Some(String::from_utf8_lossy(s).trim_end_matches('\0').to_owned()) }).collect()
    }
    fn table(&self, k: usize) -> (usize, usize) { let at = 32 + (0..k).map(|k| self.part(k)).sum::<usize>(); if self.part(k) >= 4 && at + 4 <= self.0.len() { (at + 4, get_u16(&self.0, at) as usize) } else { (at, 0) } }
    fn read(&self, at: usize, i: usize) -> f32 { if self.unit() == 1 { self.0.get(at + i).copied().unwrap_or(0) as f32 } else if at + i * 4 + 4 <= self.0.len() { get_f32(&self.0, at + i * 4) } else { 0. } }
    /// Where the values of each time are, and the time itself.
    fn keys(&self) -> Vec<(f32, u8, usize)> {
        let (at, n) = self.table(0);
        let s = 12 + self.wide();
        (0..n).filter(|i| at + i * s + s <= self.0.len()).map(|i| { let o = at + i * s; (get_u16(&self.0, o) as f32, self.0[o + 2], o + 12) }).collect()
    }
    /// The value of a key, which can be a random one of a range or of a list.
    fn value(&self, key: (f32, u8, usize), i: usize, luck: f32) -> f32 {
        let at = key.2;
        if key.1 == 0 { return self.read(at, i); }
        let (t, n) = self.table(key.1 as usize);
        if n == 0 { return 0.; }
        let w = self.parts().len();
        if key.1 == 1 {
            let k = (get_u16(&self.0, at) as usize).min(n - 1);
            // every part has a value and how far it may go: for bytes to both sides, for others as a step per 65,536th
            let o = t + k * (2 * w * self.unit()).next_multiple_of(4);
            let (v, by) = (self.read(o, i * 2), self.read(o, i * 2 + 1));
            return if self.unit() == 1 { (v + by * (luck * 2. - 1.)).clamp(0., 255.) } else { v + by * 65536. * luck };
        }
        self.read(t + ((luck * n as f32) as usize).min(n - 1) * self.wide(), i)
    }
    /// Its values at a time, between 0 and `frames`.
    pub fn at(&self, z: f32, luck: f32) -> Vec<f32> {
        let w = self.parts().len();
        if self.baked() {
            let n = self.frames().max(1);
            let k = z.clamp(0., n as f32 - 1.);
            let (lo, hi) = (k as usize, (k as usize + 1).min(n - 1));
            return (0..w).map(|i| { let (x, y) = (self.read(32, lo * w + i), self.read(32, hi * w + i)); x + (y - x) * k.fract() }).collect();
        }
        let ks = self.keys();
        let Some(&first) = ks.first() else { return vec![0.; w] };
        let i = ks.iter().rposition(|k| k.0 <= z).unwrap_or(0);
        let Some(&next) = ks.get(i + 1) else { return (0..w).map(|p| self.value(*ks.last().unwrap_or(&first), p, luck)).collect() };
        let t = ((z - ks[i].0) / (next.0 - ks[i].0).max(1.)).clamp(0., 1.);
        (0..w).map(|p| { let (x, y) = (self.value(ks[i], p, luck), self.value(next, p, luck)); x + (y - x) * t }).collect()
    }
    /// The time inside the track for a particle of this age.
    pub fn time(&self, age: f32, life: f32) -> f32 {
        let (n, how) = (self.frames().max(1) as f32, self.0[4]);
        if how & 0x80 != 0 { age / life.max(1.) * (n - 1.) } else if how & 0x20 != 0 { age % n } else { age.min(n - 1.) }
    }
    /// The points of the curve as time and values, for editing. Random ones can't be moved.
    pub fn points(&self) -> Vec<(f32, Vec<f32>)> {
        let w = self.parts().len();
        if self.baked() { return (0..self.frames()).map(|z| (z as f32, (0..w).map(|i| self.read(32, z * w + i)).collect())).collect(); }
        self.keys().iter().map(|k| (k.0, (0..w).map(|i| self.value(*k, i, 0.5)).collect())).collect()
    }
    pub fn random(&self) -> bool { !self.baked() && self.keys().iter().any(|k| k.1 != 0) }
    /// Writes new points. A baked track becomes one with times, which the game reads just as well.
    pub fn set_points(&mut self, p: &[(f32, Vec<f32>)]) {
        let (unit, wide) = (self.unit(), self.wide());
        let mut t = vec![];
        t.extend((p.len() as u16).to_be_bytes()); t.extend([0; 2]);
        for (z, v) in p {
            t.extend((z.round() as u16).to_be_bytes()); t.extend([0; 10]);
            let s = t.len();
            for x in v { if unit == 1 { t.push(x.round().clamp(0., 255.) as u8); } else { t.extend(x.to_be_bytes()); } }
            t.resize(s + wide, 0);
        }
        t.resize(t.len().next_multiple_of(4), 0);
        let rest = if self.baked() { vec![] } else { self.0[(32 + self.part(0)).min(self.0.len())..].to_vec() };
        let mut o = self.0[..32].to_vec();
        o[0] = 0xAC;
        if self.baked() { o[12..32].fill(0); }
        let last = p.last().map_or(0., |x| x.0) as u16 + 1;
        let n = get_u16(&o, 8).max(last);
        o[8..10].copy_from_slice(&n.to_be_bytes());
        o[12..16].copy_from_slice(&(t.len() as u32).to_be_bytes());
        o.extend(t); o.extend(rest);
        self.0 = o;
    }
}
impl Effect {
    /// Names of the pictures particles wear: up to three on top of each other.
    pub fn textures(&self) -> Vec<String> {
        let mut o = 0x7C;
        let mut l = vec![];
        for _ in 0..3 { let Ok(n) = u16_at(&self.look, o) else { break }; let Ok(s) = cut(&self.look, o + 2, n) else { break }; l.push(String::from_utf8_lossy(s).trim_end_matches('\0').to_owned()); o += n + 2; }
        l
    }
    pub fn set_texture(&mut self, k: usize, name: &str) {
        let mut l = self.textures();
        l.resize(3, String::new());
        l[k] = name.into();
        self.look.truncate(0x7C);
        for s in l { self.look.extend((s.len() as u16 + 1).to_be_bytes()); self.look.extend(s.as_bytes()); self.look.push(0); }
        self.look.resize(self.look.len().next_multiple_of(4), 0);
    }
    /// Sources this one starts, by name.
    pub fn starts(&self) -> Vec<(f32, String)> {
        self.tracks[0].list.iter().chain(&self.tracks[1].list).filter(|t| t.kind() == 5).flat_map(|t| {
            let names = t.names();
            let (at, n) = t.table(0);
            (0..n).filter_map(|i| { let o = at + i * 24; let k = u16_at(&t.0, o + 22).ok()?; Some((u16_at(&t.0, o).ok()? as f32, names.get(k)?.clone())) }).collect::<Vec<_>>()
        }).collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn track(kind: u8, parts: u8) -> Track { let mut v = vec![0; 32]; (v[0], v[1], v[2], v[3]) = (0xAC, 0x18, kind, parts); v[9] = 1; Track(v) }
    #[test]
    fn points_come_back() {
        for (kind, parts) in [(3, 3), (3, 1), (0, 7), (0, 1), (0, 6), (6, 7)] {
            let mut t = track(kind, parts);
            let n = t.parts().len();
            let p: Vec<_> = [(0., 10.), (8., 200.), (30., 4.)].iter().map(|&(z, v)| (z, vec![v; n])).collect();
            t.set_points(&p);
            assert_eq!(t.points(), p);
            assert_eq!((t.frames(), t.at(4., 0.)), (31, vec![105.; n]));
        }
    }
    #[test]
    fn chance_stays_in_range() {
        let mut t = track(3, 3);
        (t.0[15], t.0[19]) = (24, 20);
        t.0.extend([0, 1, 0, 0, 0, 0, 1, 0]); t.0.extend([0; 16]);
        t.0.extend([0, 1, 0, 0]);
        for v in [62.5f32, -25. / 65536., 10., 5. / 65536.] { t.0.extend(v.to_be_bytes()); }
        assert!(t.random());
        assert_eq!((t.at(0., 0.), t.at(0., 1.)), (vec![62.5, 10.], vec![37.5, 15.]));
    }
    #[test]
    fn baked_becomes_points() {
        let mut t = track(0, 1);
        t.0[0] = 0xAB; t.0[9] = 4; t.0.extend([200, 150, 100, 50]);
        assert_eq!(t.at(1.5, 0.), [125.]);
        let p = t.points();
        t.set_points(&p);
        assert!(!t.baked());
        assert_eq!(t.at(1.5, 0.), [125.]);
    }
}
