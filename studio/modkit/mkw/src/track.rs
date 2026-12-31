//! The track being raced: checkpoints, starting places, routes, areas, what is placed on it, and the files of its archive.
use crate::{Kind, math::{PI, Vec3}, mem, places, race, raw};

/// A file of the track's archive, by its name in it ("course.kmp", "mymod/table.bin"). Only good during the race.
pub fn file(name: &str) -> Option<&'static [u8]> {
    if !race::active() || name.len() > 127 { return None; }
    let manager = mem::pointer(places::archive_manager())?;
    let mut c = [0u8; 128];
    c[..name.len()].copy_from_slice(name.as_bytes());
    let mut size = 0u32;
    let f: extern "C" fn(u32, u32, *const u8, *mut u32) -> u32 = unsafe { raw::function(places::archive_get_file()) };
    let at = f(manager, 1, c.as_ptr(), &mut size);
    if size == 0 || !mem::valid(at, size) { return None; }
    Some(unsafe { core::slice::from_raw_parts(at as *const u8, size as usize) })
}
// the track file of this race, so it's looked for only once
static mut MAP: Option<&'static [u8]> = None;
pub(crate) fn forget() { unsafe { MAP = None } }
fn map() -> &'static [u8] {
    if !race::active() { return &[]; }
    unsafe {
        if MAP.is_none() { MAP = file("course.kmp").filter(|b| b.starts_with(b"RKMD")); }
        MAP.unwrap_or(&[])
    }
}
fn u16be(b: &[u8], i: usize) -> u16 { b.get(i..i + 2).map_or(0, |v| u16::from_be_bytes([v[0], v[1]])) }
fn u32be(b: &[u8], i: usize) -> u32 { (u16be(b, i) as u32) << 16 | u16be(b, i + 2) as u32 }
fn float(b: &[u8], i: usize) -> f32 { f32::from_bits(u32be(b, i)) }
fn vec(b: &[u8], i: usize) -> Vec3 { Vec3::new(float(b, i), float(b, i + 4), float(b, i + 8)) }
fn turn(b: &[u8], i: usize) -> Vec3 { vec(b, i) * (PI / 180.) }

/// A section of the track file (KMP) as it is: its entries, and how many there are.
pub fn section(name: &[u8; 4]) -> (&'static [u8], usize) {
    let b = map();
    let head = u16be(b, 10) as usize;
    for i in 0..u16be(b, 8) as usize {
        let at = head + u32be(b, 16 + 4 * i) as usize;
        if b.get(at..at + 4) == Some(&name[..]) { return (b.get(at + 8..).unwrap_or(&[]), u16be(b, at + 4) as usize); }
    }
    (&[], 0)
}
fn entries(name: &[u8; 4], size: usize) -> impl Iterator<Item = &'static [u8]> {
    let (data, n) = section(name);
    data.chunks_exact(size).take(n)
}

/// A place with a direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point { pub position: Vec3, /** Turns around x, y and z. */ pub rotation: Vec3 }
impl Point {
    /// The way it faces on level ground, 1 long.
    pub fn direction(self) -> Vec3 { Vec3::facing(self.rotation.y) }
}
/// A checkpoint: a line across the road from `left` to `right`. It has no height.
#[derive(Clone, Copy, Debug)]
pub struct Checkpoint { pub left: Vec3, pub right: Vec3, /** Which respawn point belongs to it. */ pub respawn: usize, /** Its number among the ones that can't be left out for a lap to count; 0 is the lap line. */ pub key: Option<u8>, last: bool }
impl Checkpoint {
    pub fn middle(self) -> Vec3 { (self.left + self.right) * 0.5 }
}
pub fn checkpoints() -> impl Iterator<Item = Checkpoint> {
    entries(b"CKPT", 0x14).map(|e| Checkpoint { left: Vec3::new(float(e, 0), 0., float(e, 4)), right: Vec3::new(float(e, 8), 0., float(e, 12)), respawn: e[16] as usize, key: (e[17] < 128).then_some(e[17]), last: e[19] == 255 })
}
/// The checkpoint that comes after number `n`; where the road forks, the first way.
pub fn after(n: usize) -> usize {
    if checkpoints().nth(n).is_some_and(|c| !c.last) { return n + 1; }
    // the last of its group: the first of the group that follows it
    let (data, count) = section(b"CKPH");
    let group = |g: usize| data.get(16 * g..16 * g + 16);
    let next = (0..count).filter_map(group).find(|g| (g[0] as usize..g[0] as usize + g[1] as usize).contains(&n)).map(|g| g[8] as usize);
    next.filter(|g| *g < count).and_then(group).map_or(0, |g| g[0] as usize)
}
/// A place on the road: `part` of the way from checkpoint `n` to the next, facing along it. 0 is at the checkpoint.
pub fn road(n: usize, part: f32) -> Option<Point> {
    let c = checkpoints().nth(n)?;
    let to = checkpoints().nth(after(n))?.middle();
    let spot = c.middle() + (to - c.middle()) * part;
    // checkpoints have no height; the road is looked for around that of the respawn point
    let near = respawns().nth(c.respawn).map(|p| p.position)?;
    let position = crate::ground::below(spot.with_y(near.y + 800.), 6000.).map_or(near, |g| g.at);
    Some(Point { position, rotation: Vec3::new(0., (to - c.middle()).angle(), 0.) })
}
/// A place on the road so many units on from `from`, which lies after checkpoint `n`.
pub fn ahead(from: Vec3, n: usize, mut distance: f32) -> Option<Point> {
    let mut n = n;
    let middle = |n: usize| checkpoints().nth(n).map(Checkpoint::middle);
    // how much of this stretch is behind already
    let (a, b) = (middle(n)?, middle(after(n))?);
    distance += (from.flat() - a).dot((b - a).normalize()).max(0.);
    for _ in 0..checkpoints().count().max(1) * 4 {
        let long = middle(n)?.distance(middle(after(n))?);
        if long > 0. && distance <= long { return road(n, distance / long); }
        distance -= long;
        n = after(n);
    }
    None
}
/// Where the karts stand at the start.
pub fn starts() -> impl Iterator<Item = Point> { points(b"KTPT") }
/// Where Lakitu puts karts back.
pub fn respawns() -> impl Iterator<Item = Point> { points(b"JGPT") }
/// Where the cannons shoot to.
pub fn cannons() -> impl Iterator<Item = Point> { points(b"CNPT") }
fn points(name: &[u8; 4]) -> impl Iterator<Item = Point> { entries(name, 0x1C).map(|e| Point { position: vec(e, 0), rotation: turn(e, 12) }) }
/// The points computer drivers follow.
pub fn driver_points() -> impl Iterator<Item = Vec3> { entries(b"ENPT", 0x14).map(|e| vec(e, 0)) }
/// The points red shells and Bullet Bills follow.
pub fn item_points() -> impl Iterator<Item = Vec3> { entries(b"ITPT", 0x14).map(|e| vec(e, 0)) }

/// Something the track file places on the track. The thing itself, once it's there, is an [`Object`](crate::objects::Object).
#[derive(Clone, Copy, Debug)]
pub struct Row { pub kind: Kind, pub position: Vec3, pub rotation: Vec3, pub scale: Vec3, pub route: Option<usize>, pub settings: [u16; 8], pub presence: u16 }
pub fn objects() -> impl Iterator<Item = Row> {
    entries(b"GOBJ", 0x3C).map(|e| Row { kind: Kind((u16be(e, 0) & 0x3FF) as u32), position: vec(e, 4), rotation: turn(e, 16), scale: vec(e, 28), route: (u16be(e, 40) != 0xFFFF).then_some(u16be(e, 40) as usize), settings: core::array::from_fn(|i| u16be(e, 42 + 2 * i)), presence: u16be(e, 58) })
}
/// The points of route `n` (the paths objects and cameras follow).
pub fn route(n: usize) -> impl Iterator<Item = Vec3> {
    let (data, count) = section(b"POTI");
    let mut at = 0;
    for _ in 0..n.min(count) { at += 4 + 16 * u16be(data, at) as usize; }
    let points = if n < count { u16be(data, at) as usize } else { 0 };
    data.get(at + 4..).unwrap_or(&[]).chunks_exact(16).take(points).map(|e| vec(e, 0))
}
/// A part of the room of the track that does something: a box or a round pillar.
#[derive(Clone, Copy, Debug)]
pub struct Area { pub round: bool, /** What it does, as the studio numbers it. */ pub kind: u8, pub position: Vec3, pub rotation: Vec3, pub scale: Vec3, pub settings: [u16; 2] }
impl Area {
    /// Whether a place is inside.
    pub fn contains(self, at: Vec3) -> bool {
        let p = (at - self.position).rotate(Vec3::new(0., 0., 1.), -self.rotation.z).rotate(Vec3::UP, -self.rotation.y).rotate(Vec3::new(1., 0., 0.), -self.rotation.x);
        let p = Vec3::new(p.x / (5000. * self.scale.x), p.y / (10_000. * self.scale.y), p.z / (5000. * self.scale.z));
        (0. ..=1.).contains(&p.y) && if self.round { p.x * p.x + p.z * p.z <= 1. } else { p.x.abs() <= 1. && p.z.abs() <= 1. }
    }
}
pub fn areas() -> impl Iterator<Item = Area> {
    entries(b"AREA", 0x30).map(|e| Area { round: e[0] == 1, kind: e[1], position: vec(e, 4), rotation: turn(e, 16), scale: vec(e, 28), settings: [u16be(e, 40), u16be(e, 42)] })
}
