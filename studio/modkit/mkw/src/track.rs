//! The track being raced: files of its archive, and its checkpoints, routes, objects and starting places.
use crate::{math::Vec3, mem, places, race, raw};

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
/// The track file, read.
pub fn kmp() -> Option<Kmp> { Kmp::of(file("course.kmp")?) }

fn u16be(b: &[u8], i: usize) -> u16 { b.get(i..i + 2).map_or(0, |v| u16::from_be_bytes([v[0], v[1]])) }
fn u32be(b: &[u8], i: usize) -> u32 { (u16be(b, i) as u32) << 16 | u16be(b, i + 2) as u32 }
fn float(b: &[u8], i: usize) -> f32 { f32::from_bits(u32be(b, i)) }
fn vec(b: &[u8], i: usize) -> Vec3 { Vec3::new(float(b, i), float(b, i + 4), float(b, i + 8)) }

/// A checkpoint: a line across the road from `left` to `right`, heights aside.
#[derive(Clone, Copy, Debug)]
pub struct Checkpoint { pub left: Vec3, pub right: Vec3, /** Which respawn point belongs to it. */ pub respawn: u32, /** 0 is the lap line, 255 an ordinary one. */ pub kind: u8, /** The next one in its group; 255 at the group's end. */ pub next: u8 }
/// A place with a direction: a start or respawn point.
#[derive(Clone, Copy, Debug)]
pub struct Point { pub position: Vec3, /** In degrees, as in the file. */ pub rotation: Vec3 }
/// A row of the object list.
#[derive(Clone, Copy, Debug)]
pub struct Row { pub id: u16, pub position: Vec3, pub rotation: Vec3, pub scale: Vec3, pub route: u16, pub settings: [u16; 8], pub presence: u16 }

/// The parts of a track file.
#[derive(Clone, Copy)]
pub struct Kmp { bytes: &'static [u8] }
impl Kmp {
    fn of(bytes: &'static [u8]) -> Option<Kmp> { bytes.starts_with(b"RKMD").then_some(Kmp { bytes }) }
    /// The entries of the section called `name`, and how many there are.
    pub fn section(self, name: &[u8; 4]) -> (&'static [u8], usize) {
        let b = self.bytes;
        let head = u16be(b, 10) as usize;
        for i in 0..u16be(b, 8) as usize {
            let at = head + u32be(b, 16 + 4 * i) as usize;
            if b.get(at..at + 4) == Some(&name[..]) { return (b.get(at + 8..).unwrap_or(&[]), u16be(b, at + 4) as usize); }
        }
        (&[], 0)
    }
    fn entries(self, name: &[u8; 4], size: usize) -> impl Iterator<Item = &'static [u8]> {
        let (data, n) = self.section(name);
        data.chunks_exact(size).take(n)
    }
    pub fn checkpoints(self) -> impl Iterator<Item = Checkpoint> {
        self.entries(b"CKPT", 0x14).map(|e| Checkpoint { left: Vec3::new(float(e, 0), 0., float(e, 4)), right: Vec3::new(float(e, 8), 0., float(e, 12)), respawn: e[16] as u32, kind: e[17], next: e[19] })
    }
    /// The checkpoint that comes after number `n`; where the road forks, the first way.
    pub fn after(self, n: usize) -> usize {
        if self.checkpoints().nth(n).is_some_and(|c| c.next != 255) { return n + 1; }
        // the last of its group: the first of the group that follows it
        let group = |g: usize| self.section(b"CKPH").0.get(16 * g..16 * g + 16);
        let count = self.section(b"CKPH").1;
        let next = (0..count).filter_map(group).find(|g| (g[0] as usize..g[0] as usize + g[1] as usize).contains(&n)).map(|g| g[8] as usize);
        next.filter(|g| *g < count).and_then(group).map_or(0, |g| g[0] as usize)
    }
    pub fn starts(self) -> impl Iterator<Item = Point> { self.entries(b"KTPT", 0x1C).map(|e| Point { position: vec(e, 0), rotation: vec(e, 12) }) }
    pub fn respawns(self) -> impl Iterator<Item = Point> { self.entries(b"JGPT", 0x1C).map(|e| Point { position: vec(e, 0), rotation: vec(e, 12) }) }
    pub fn objects(self) -> impl Iterator<Item = Row> {
        self.entries(b"GOBJ", 0x3C).map(|e| Row { id: u16be(e, 0), position: vec(e, 4), rotation: vec(e, 16), scale: vec(e, 28), route: u16be(e, 40), settings: core::array::from_fn(|i| u16be(e, 42 + 2 * i)), presence: u16be(e, 58) })
    }
    /// The points of route `n` (the paths objects and cameras follow).
    pub fn route(self, n: usize) -> impl Iterator<Item = Vec3> {
        let (data, count) = self.section(b"POTI");
        let mut at = 0;
        for _ in 0..n.min(count) { at += 4 + 16 * u16be(data, at) as usize; }
        let points = if n < count { u16be(data, at) as usize } else { 0 };
        data.get(at + 4..).unwrap_or(&[]).chunks_exact(16).take(points).map(|e| vec(e, 0))
    }
}
