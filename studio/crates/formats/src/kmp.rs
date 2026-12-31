//! course.kmp: where everything in a race is. Rows stay raw bytes, and [`fields`] says what each byte means, so
//! nothing is lost and every value can be shown and edited.
use crate::archive::Result;

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub tag: [u8; 4],
    pub extra: u16,
    pub rows: Vec<Vec<u8>>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Kmp {
    pub version: u32,
    pub sections: Vec<Section>,
    tail: Vec<u8>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    U8,
    I8,
    U16,
    I16,
    F32,
    Vec3,
    /// x and z only
    Flat,
    Rgb,
    /// The top half of a 32-bit float.
    F16Top,
    /// Links to other rows of a section, 0xFF meaning none.
    Links(&'static str),
    Pick(&'static [(i32, &'static str)]),
    /// Any number of these, each with its bit. Bits that have no name stay as they are.
    Flags(&'static [(i32, &'static str)]),
}
use Kind::*;
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub at: usize,
    pub kind: Kind,
    pub name: &'static str,
    pub help: &'static str,
    /// Rarely needed: shown under "Advanced".
    pub advanced: bool,
}
pub(crate) const fn f(at: usize, kind: Kind, name: &'static str, help: &'static str) -> Field {
    Field { at, kind, name, help, advanced: false }
}
pub(crate) const fn a(at: usize, kind: Kind, name: &'static str, help: &'static str) -> Field {
    Field { at, kind, name, help, advanced: true }
}
const POS: Field = f(0, Vec3, "Position", "Where it is. Y is up.");
const TURN: Field = f(12, Vec3, "Rotation", "Degrees around each axis. The middle one (Y) turns it left and right.");
const NEXT: Field = f(8, Links("group"), "Leads to", "Groups that follow this one. More than one makes the path split.");
const PREV: Field = f(2, Links("group"), "Comes from", "Groups that lead into this one.");
const GROUP: [Field; 5] = [
    f(0, U8, "First point", "Number of the first point in this group."),
    f(1, U8, "Points", "How many points the group has."),
    PREV,
    NEXT,
    a(14, U16, "Last value", "Extra value at the end of the group. Used in battle arenas for enemy paths; 0 on race tracks."),
];

/// What a section is called and what it does.
pub fn about(tag: &[u8; 4]) -> (&'static str, &'static str) {
    match tag {
        b"KTPT" => ("Start position", "Where the starting grid begins. The 12 karts line up behind it."),
        b"ENPT" => ("CPU path points", "The line computer drivers follow."),
        b"ENPH" => ("CPU path groups", "How the CPU path points join up, including shortcuts and splits."),
        b"ITPT" => ("Item path points", "The line red shells, blue shells and Bullet Bills follow."),
        b"ITPH" => ("Item path groups", "How the item path points join up."),
        b"CKPT" => ("Checkpoints", "Lines karts cross. They decide race position, laps and where you come back after a fall."),
        b"CKPH" => ("Checkpoint groups", "How the checkpoints join up."),
        b"GOBJ" => ("Objects", "Item boxes, obstacles, scenery, sounds: everything placed on the track."),
        b"POTI" => ("Routes", "Lines that objects and cameras move along."),
        b"AREA" => ("Areas", "Invisible boxes or cylinders that switch cameras, effects or gravity while you're inside."),
        b"CAME" => ("Cameras", "Opening flyover shots, replay cameras and the goal camera."),
        b"JGPT" => ("Respawn points", "Where Lakitu puts you down after a fall."),
        b"CNPT" => ("Cannon targets", "Where cannons throw you."),
        b"MSPT" => ("Battle finish points", "Where players are placed at the end of a battle or tournament mission."),
        b"STGI" => ("Track settings", "Laps, start side, sun glare and speed for the whole track."),
        _ => ("Unknown section", "Not used by the game as far as anyone knows."),
    }
}
/// Bytes per row, for new rows.
pub fn row_size(tag: &[u8; 4]) -> Option<usize> {
    Some(match tag {
        b"KTPT" | b"JGPT" | b"CNPT" | b"MSPT" => 0x1C,
        b"ENPT" | b"ITPT" | b"CKPT" => 0x14,
        b"ENPH" | b"ITPH" | b"CKPH" => 0x10,
        b"GOBJ" => 0x3C,
        b"AREA" => 0x30,
        b"CAME" => 0x48,
        b"STGI" => 0xC,
        _ => return None,
    })
}
const YES: &[(i32, &str)] = &[(0, "No"), (1, "Yes")];
pub fn fields(tag: &[u8; 4]) -> &'static [Field] {
    match tag {
        b"KTPT" => &const { [POS, TURN, f(24, I16, "Player", "Which player this is for. -1 means everyone, which is right for races. Battle arenas use one per player.")] },
        b"ENPT" => &const { [
            POS,
            f(12, F32, "Width", "How far CPU drivers may stray from the line. Typical: 10 to 50."),
            f(16, Pick(&[(0, "Nothing special"), (1, "Needs a mushroom"), (2, "Use a mushroom"), (3, "Allow a wheelie"), (4, "End a wheelie"), (5, "Don't drop below speed 70")]), "CPU action", "What computer drivers do here. \"Needs a mushroom\" keeps them off a shortcut unless they hold one. The last one was made for a tournament in Bowser's Castle."),
            f(18, Pick(&[(0, "As they like"), (1, "End the drift"), (2, "Never drift"), (3, "Keep drifting")]), "Drifting", "Whether computer drivers drift here."),
            a(19, U8, "Path flag", "Low-level path finding value. Normally 0."),
        ] },
        b"ITPT" => &const { [
            POS,
            f(12, F32, "Width", "How far a Bullet Bill may stray from the line."),
            f(16, Pick(&[(0, "Follow the ground"), (1, "Keep the height"), (2, "Drop down"), (3, "Sink towards the next point")]), "Gravity", "How Bullet Bills handle height here. Turn gravity off over jumps and gaps."),
            f(18, Pick(&[(0, "Normal"), (1, "Bullet Bill can't end"), (10, "Shells pass over it"), (11, "Both")]), "Rules", "Keep Bullet Bills from ending over a gap, or keep homing shells from joining the path here, as in the dead end of a shortcut."),
        ] },
        b"ENPH" | b"ITPH" | b"CKPH" => &const { GROUP },
        b"CKPT" => &const { [
            f(0, Flat, "Left end", "Left end of the line, seen in driving direction."),
            f(8, Flat, "Right end", "Right end of the line, seen in driving direction."),
            f(16, U8, "Respawn point", "Which respawn point is used after a fall while this is your latest checkpoint."),
            f(17, I8, "Must be crossed", "-1 is an ordinary checkpoint. 0 is the finish line. 1, 2, 3... are key checkpoints that must be crossed in order for the lap to count."),
            a(18, U8, "Previous checkpoint", "255 at the start of a group."),
            a(19, U8, "Next checkpoint", "255 at the end of a group."),
        ] },
        b"GOBJ" => &const { [
            f(4, Vec3, "Position", "Where it is. Y is up."),
            f(16, Vec3, "Rotation", "Degrees around each axis. The middle one (Y) turns it left and right."),
            f(28, Vec3, "Size", "1 is normal. Collision doesn't grow with every object."),
            f(40, I16, "Route", "The route it moves along, or -1 for none."),
            a(0, U16, "Object number", "The game's number for this kind of object."),
            a(2, U16, "Extension", "The number of the object's condition. Easier to set under \"Appears when\"."),
            f(58, Flags(&[(1, "1 player"), (2, "2 players"), (4, "3 or 4 players")]), "Appears with", "Which split-screen sizes show this object. Hiding decoration in 3 and 4 player games keeps them smooth."),
        ] },
        b"AREA" => &const { [
            f(4, Vec3, "Position", "Middle of the bottom of the area."),
            f(16, Vec3, "Rotation", "Degrees around each axis."),
            f(28, Vec3, "Size", "1 is 10,000 units wide."),
            f(0, Pick(&[(0, "Box"), (1, "Cylinder")]), "Shape", "Shape of the area."),
            f(1, Pick(&[(0, "Replay camera"), (1, "Environment effect"), (2, "Fog"), (3, "Moving road"), (4, "Force CPU recalculation"), (5, "Minimap control"), (6, "Bloom and light"), (7, "Boo group"), (8, "Object group"), (9, "Object group, off"), (10, "Fall boundary"), (11, "Unknown, only in mods")]), "Does what", "What happens while a kart or camera is inside."),
            f(2, I8, "Camera", "Camera switched on here, for replay camera areas. -1 for none."),
            f(3, U8, "Priority", "Where areas overlap, the higher number wins."),
            f(40, U16, "Setting 1", "Depends on what the area does: fog entry, bloom entry, moving road speed, group number or effect kind."),
            f(42, U16, "Setting 2", "Depends on what the area does: for example the second object group number."),
            f(44, I8, "Route", "Route for a moving road. -1 for none."),
            f(45, I8, "CPU point", "CPU path point to use, for recalculation areas. -1 for none."),
        ] },
        b"CAME" => &const { [
            f(0, Pick(&[(0, "Goal camera"), (1, "Replay, still, looks at kart"), (2, "Replay, along a route"), (3, "Replay, follows kart"), (4, "Opening, still"), (5, "Opening, along a route"), (6, "Replay, along a route, looks at kart"), (7, "Mission success"), (8, "Mission, unknown"), (9, "Mission, unknown 2")]), "Kind", "When and how this camera is used."),
            f(12, Vec3, "Position", "Where it is, or how far from the kart for cameras that follow it."),
            f(24, Vec3, "Rotation", "Not used by most cameras, which look at a point instead."),
            f(36, F32, "Zoom at start", "Field of view in degrees. Smaller is closer. Typical: 30 to 70."),
            f(40, F32, "Zoom at end", "Field of view the camera moves to."),
            f(44, Vec3, "Look at, start", "The point it looks at when the shot starts."),
            f(56, Vec3, "Look at, end", "The point it looks at when the shot ends."),
            f(68, F32, "Length", "How long the shot lasts, in 60ths of a second."),
            f(1, I8, "Next camera", "The shot that follows this one. -1 ends the sequence."),
            f(3, I8, "Route", "Route it moves along. -1 for none."),
            f(4, U16, "Move speed", "How fast it goes along its route."),
            f(6, U16, "Zoom speed", "How fast the zoom changes."),
            f(8, U16, "Look speed", "How fast the point it looks at moves."),
            a(2, U8, "Shake", "Not used by the game as far as anyone knows."),
            a(10, U8, "Start flag", "Normally 0."),
            a(11, U8, "Movie flag", "Normally 0."),
        ] },
        b"JGPT" => &const { [
            POS,
            f(12, Vec3, "Rotation", "Degrees. The middle one (Y) is the way you face when you come back."),
            a(24, U16, "Number", "Should match its place in the list."),
            f(26, I16, "Extra distance", "Adds to which part of the point's area counts, for tracks with several respawns side by side. -1 or 0 normally."),
        ] },
        b"CNPT" => &const { [
            POS,
            f(12, Vec3, "Rotation", "The way you fly and land."),
            a(24, U16, "Number", "Matches the variant of the cannon surface that uses it."),
            f(26, Pick(&[(-1, "Straight"), (0, "Straight, slow"), (1, "Curved"), (2, "Curved, slow")]), "Flight", "The path through the air."),
        ] },
        b"MSPT" => &const { [POS, TURN, a(24, U16, "Number", "Should match its place in the list."), a(26, U16, "Extra", "Normally 0.")] },
        b"STGI" => &const { [
            f(0, U8, "Laps", "1 to 127, the most the game can count. Races and distributions of this studio use it. The plain game always runs 3."),
            f(1, Pick(&[(0, "Left"), (1, "Right")]), "First place starts", "Side of the grid where the leader starts."),
            f(2, Pick(&[(0, "Normal"), (1, "Closer together")]), "Starting gap", "How far apart karts line up."),
            f(3, Pick(YES), "Lens flare flashes", "Whether the sun's glare flickers."),
            f(5, Rgb, "Lens flare colour", "Colour of the sun's glare."),
            f(8, U8, "Lens flare strength", "0 is invisible, 75 is normal, 255 is full."),
            f(10, F16Top, "Speed", "How fast everyone is on this track: 1.5 is half as fast again, 0 or 1 is normal. Races and distributions of this studio use it, and so do LE-CODE and Pulsar. The plain game doesn't."),
            a(4, U8, "Unused", "Normally 0."),
            a(9, U8, "Unused 2", "Normally 0."),
        ] },
        b"POTI" => &const { [f(2, Pick(&[(0, "Sharp"), (1, "Smooth")]), "Corners", "Smooth needs at least 3 points."), f(3, Pick(&[(0, "Loop"), (1, "Back and forth")]), "At the end", "Start over, or turn round and go back.")] },
        _ => &[],
    }
}
pub const ROUTE_POINT: [Field; 3] = [POS, f(12, U16, "Speed", "Depends on the object: often its speed on the way to the next point."), f(14, U16, "Setting", "Depends on the object: often how long it waits here.")];
/// Bytes 42 to 57 of an object: eight settings whose meaning depends on the object.
pub const SETTINGS_AT: usize = 42;

fn cut(b: &[u8], at: usize, n: usize) -> Result<&[u8]> {
    b.get(at..at.saturating_add(n)).ok_or_else(|| "This course file ends too early.".into())
}
fn u16_at(b: &[u8], at: usize) -> Result<usize> {
    cut(b, at, 2).map(|x| u16::from_be_bytes([x[0], x[1]]) as usize)
}
pub fn get_f32(r: &[u8], at: usize) -> f32 {
    r.get(at..at + 4).map_or(0., |x| f32::from_be_bytes(x.try_into().unwrap()))
}
pub fn set_f32(r: &mut [u8], at: usize, v: f32) {
    if let Some(x) = r.get_mut(at..at + 4) {
        x.copy_from_slice(&v.to_be_bytes());
    }
}
pub fn get_vec(r: &[u8], at: usize) -> [f32; 3] {
    [0, 4, 8].map(|k| get_f32(r, at + k))
}
pub fn set_vec(r: &mut [u8], at: usize, v: [f32; 3]) {
    (0..3).for_each(|k| set_f32(r, at + 4 * k, v[k]));
}
/// Which way something looks, seen from above, however its turns are written.
pub fn heading(turn: [f32; 3]) -> f32 {
    let [x, y, z] = turn.map(f32::to_radians);
    // straight ahead is z, turned round x, then y, then z
    let (a, b) = (-x.sin(), x.cos());
    let (c, d) = (b * y.sin(), b * y.cos());
    (c * z.cos() - a * z.sin()).atan2(d).to_degrees()
}
pub fn get_u32(r: &[u8], at: usize) -> u32 { r.get(at..at + 4).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap())) }
pub fn get_u16(r: &[u8], at: usize) -> u16 {
    r.get(at..at + 2).map_or(0, |x| u16::from_be_bytes([x[0], x[1]]))
}
pub fn set_u16(r: &mut [u8], at: usize, v: u16) {
    if let Some(x) = r.get_mut(at..at + 2) {
        x.copy_from_slice(&v.to_be_bytes());
    }
}
impl Field {
    /// How many bytes the value takes in this section.
    pub fn width(&self, tag: &[u8; 4]) -> usize {
        match self.kind {
            U8 | I8 => 1,
            U16 | I16 | F16Top => 2,
            F32 => 4,
            Vec3 => 12,
            Flat => 8,
            Rgb => 3,
            Links(_) => 6,
            Pick(_) | Flags(_) => match (tag, self.at) {
                (b"ENPT", 16) | (b"ITPT", _) | (b"GOBJ", _) | (b"CNPT", _) => 2,
                _ => 1,
            },
        }
    }
    /// The value of a whole-number field.
    pub fn int(&self, tag: &[u8; 4], r: &[u8]) -> i32 {
        let one = r.get(self.at).copied().unwrap_or(0);
        match (self.kind, self.width(tag)) {
            (I8, _) => one as i8 as i32,
            (I16, _) | (Pick(_), 2) => get_u16(r, self.at) as i16 as i32,
            (_, 2) => get_u16(r, self.at) as i32,
            _ => one as i32,
        }
    }
    pub fn set_int(&self, tag: &[u8; 4], r: &mut [u8], v: i32) {
        if self.width(tag) == 2 { set_u16(r, self.at, v as u16) } else if let Some(x) = r.get_mut(self.at) { *x = v as u8 }
    }
}

impl Kmp {
    /// Race data with every section there and nothing in it.
    pub fn new() -> Self { Self { version: 2520, sections: [b"KTPT", b"ENPT", b"ENPH", b"ITPT", b"ITPH", b"CKPT", b"CKPH", b"GOBJ", b"POTI", b"AREA", b"CAME", b"JGPT", b"CNPT", b"MSPT", b"STGI"].map(|t| Section { tag: *t, extra: 0, rows: vec![] }).to_vec(), tail: vec![] } }
    pub fn parse(b: &[u8]) -> Result<Self> {
        if b.get(..4) != Some(b"RKMD") {
            return Err("This isn't a course data file (KMP).".into());
        }
        let (n, head) = (u16_at(b, 8)?, u16_at(b, 10)?);
        let version = u32::from_be_bytes(cut(b, 12, 4)?.try_into().unwrap());
        let mut starts = vec![];
        for i in 0..n {
            starts.push(head + u32::from_be_bytes(cut(b, 16 + i * 4, 4)?.try_into().unwrap()) as usize);
        }
        let mut sections = vec![];
        let mut end = head;
        for &s in &starts {
            let tag: [u8; 4] = cut(b, s, 4)?.try_into().unwrap();
            let (count, extra) = (u16_at(b, s + 4)?, u16_at(b, s + 6)? as u16);
            // some tools list the sections in another order than they lie in the file
            let stop = starts.iter().copied().filter(|x| *x > s).min().unwrap_or(b.len());
            let mut at = s + 8;
            // some tracks announce rows that aren't in the file
            let mut count = if at >= stop { 0 } else { count };
            let mut rows = vec![];
            // old files have shorter rows in some sections
            let mut size = row_size(&tag).unwrap_or(0);
            if count > 0 && size > 0 && at + size * count > stop {
                let room = stop.saturating_sub(at);
                // or they have one row less than they say
                if room % count == 0 || room < size { size = room / count; } else { count = room / size; }
            }
            for _ in 0..count {
                if &tag == b"POTI" {
                    size = 4 + u16_at(b, at)? * 16;
                } else if size == 0 {
                    return Err(format!("Section {} can't be read.", String::from_utf8_lossy(&tag)));
                }
                rows.push(cut(b, at, size)?.to_vec());
                at += size;
            }
            end = end.max(at);
            sections.push(Section { tag, extra, rows });
        }
        Ok(Self { version, sections, tail: b.get(end..).unwrap_or_default().to_vec() })
    }
    pub fn write(&self) -> Vec<u8> {
        let head = 16 + self.sections.len() * 4;
        let (mut index, mut body) = (vec![], vec![]);
        for s in &self.sections {
            index.extend_from_slice(&(body.len() as u32).to_be_bytes());
            body.extend_from_slice(&s.tag);
            body.extend_from_slice(&(s.rows.len() as u16).to_be_bytes());
            let extra = if &s.tag == b"POTI" { s.rows.iter().map(|r| r.len() / 16).sum::<usize>() as u16 } else { s.extra };
            body.extend_from_slice(&extra.to_be_bytes());
            s.rows.iter().for_each(|r| body.extend_from_slice(r));
        }
        body.extend_from_slice(&self.tail);
        let mut o = b"RKMD".to_vec();
        o.extend_from_slice(&((head + body.len()) as u32).to_be_bytes());
        o.extend_from_slice(&(self.sections.len() as u16).to_be_bytes());
        o.extend_from_slice(&(head as u16).to_be_bytes());
        o.extend_from_slice(&self.version.to_be_bytes());
        o.extend(index);
        o.extend(body);
        o
    }
    pub fn rows(&self, tag: &[u8; 4]) -> &[Vec<u8>] {
        self.sections.iter().find(|s| &s.tag == tag).map_or(&[], |s| &s.rows)
    }
    pub fn rows_mut(&mut self, tag: &[u8; 4]) -> &mut Vec<Vec<u8>> {
        let i = self.sections.iter().position(|s| &s.tag == tag).unwrap_or_else(|| {
            self.sections.push(Section { tag: *tag, extra: 0, rows: vec![] });
            self.sections.len() - 1
        });
        &mut self.sections[i].rows
    }
}

#[derive(Clone, Debug)]
pub struct Problem {
    /// True: the race breaks. False: worth a look.
    pub bad: bool,
    pub title: String,
    pub why: String,
    pub at: Option<([u8; 4], usize)>,
}
/// Only things that break a race, or very likely do.
pub fn check(k: &Kmp, has_file: &dyn Fn(&str) -> bool) -> Vec<Problem> {
    let mut out = vec![];
    let mut say = |bad, title: String, why: &str, at| out.push(Problem { bad, title, why: why.into(), at });
    if k.rows(b"KTPT").is_empty() {
        say(true, "No start position".into(), "Karts have nowhere to start, so the game crashes.", None);
    }
    let ck = k.rows(b"CKPT");
    let arena = k.rows(b"ITPT").is_empty() && k.rows(b"KTPT").len() > 1;
    let keys: Vec<i8> = ck.iter().map(|r| r[17] as i8).filter(|v| *v >= 0).collect();
    let mission = ck.is_empty() && k.rows(b"ENPT").is_empty();
    if !arena && !mission {
        if ck.is_empty() {
            say(true, "No checkpoints".into(), "Without checkpoints laps never count.", None);
        } else if !keys.contains(&0) {
            say(true, "No finish line".into(), "One checkpoint must have \"Must be crossed\" set to 0.", Some((*b"CKPT", 0)));
        }
        if k.rows(b"ENPT").is_empty() {
            say(true, "No CPU path".into(), "Races with computer drivers crash without it.", None);
        }
    }
    let respawns = k.rows(b"JGPT").len();
    for (i, r) in ck.iter().enumerate().filter(|(_, r)| r[16] as usize >= respawns) {
        say(true, format!("Checkpoint {} points at a missing respawn", i + 1), &format!("It uses respawn {}, but there are only {respawns}. Falling there can crash the game.", r[16] as usize + 1), Some((*b"CKPT", i)));
    }
    let routes = k.rows(b"POTI").len();
    for (i, r) in k.rows(b"GOBJ").iter().enumerate() {
        let (id, route) = (get_u16(r, 0) & 0x3FF, get_u16(r, 40));
        let o = crate::objects::get(id);
        let name = o.map_or("Object", |o| &o.label);
        if route != 0xFFFF && route as usize >= routes {
            say(true, format!("{name} uses a missing route"), "The route number is higher than the number of routes.", Some((*b"GOBJ", i)));
        }
        if let Some(f) = o.and_then(|o| o.files.iter().find(|f| f.ends_with(".brres") && !has_file(f))) {
            say(false, format!("{name} has no model here"), &format!("The track doesn't contain {f}, so the object may be invisible or crash the game."), Some((*b"GOBJ", i)));
        }
    }
    out
}
/// In an arena, computer drivers choose their way at crossings: groups of one point that nothing leads to. A crossing
/// has a bit for each of its ways, from bit 6 on, that says whether the way is entered from its far end. Without them
/// drivers go into those ways backwards and stop. Answers with the crossings whose bits don't fit, and what fits.
pub fn crossings(k: &Kmp) -> Vec<(usize, u16)> {
    let l = k.rows(b"ENPH"); if k.rows(b"KTPT").len() < 2 || !k.rows(b"CKPT").is_empty() { return vec![]; }
    l.iter().enumerate().filter(|(_, r)| r.len() == 16 && r[1] == 1 && r[2..8].iter().all(|x| *x == 255)).filter_map(|(i, r)| {
        let old = get_u16(r, 14); if old & 63 != 0 { return None; } let mut new = old;
        for (j, e) in r[8..14].iter().enumerate() { let Some(e) = l.get(*e as usize).filter(|e| e.len() == 16) else { continue }; let (start, end) = (e[2..8].contains(&(i as u8)), e[8..14].contains(&(i as u8))); if start != end { new = new & !(64 << j) | if end { 64 << j } else { 0 }; } }
        (new != old).then_some((i, new))
    }).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crossings_say_which_end_of_a_way_they_are_at() {
        let mut k = Kmp::new(); k.rows_mut(b"KTPT").extend([vec![0; 28], vec![0; 28]]); let row = |len: u8, from: &[u8], to: &[u8]| { let mut r = vec![255; 16]; r[0] = 0; r[1] = len; r[2..2 + from.len()].copy_from_slice(from); r[8..8 + to.len()].copy_from_slice(to); r[14] = 0; r[15] = 0; r };
        // two crossings joined by two ways, one each way round
        k.rows_mut(b"ENPH").extend([row(1, &[], &[2, 3]), row(1, &[], &[2, 3]), row(2, &[0], &[1]), row(2, &[1], &[0])]);
        assert_eq!(crossings(&k), [(0, 128), (1, 64)]); for (i, v) in crossings(&k) { set_u16(&mut k.rows_mut(b"ENPH")[i], 14, v); } assert!(crossings(&k).is_empty());
    }
    #[test]
    fn sections_are_found_in_any_order() {
        let mut k = Kmp::new(); k.rows_mut(b"KTPT").push(vec![7; 28]); k.rows_mut(b"GOBJ").push(vec![9; 60]); k.rows_mut(b"STGI").push(vec![3, 0, 0, 0, 0, 1, 2, 3, 4, 0, 0, 0]); k.sections.swap(0, 7); k.sections.swap(3, 12);
        let b = k.write(); let n = Kmp::parse(&b).unwrap(); for t in [b"KTPT", b"GOBJ", b"STGI"] { assert_eq!(n.rows(t), k.rows(t)); } assert_eq!(n.write(), b);
    }
}
