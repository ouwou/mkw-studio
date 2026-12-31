//! The Rules page: how vehicles and characters drive, and which items come up in each place.
use std::collections::BTreeMap;

use egui::{Align2, Color32, Rect, Sense, Ui, pos2, vec2};
use mkw_formats::archive::Archive;

use crate::play::{CHARACTERS, VEHICLES};
use crate::theme::{icon as ic, *};
use crate::{App, Page};

pub const ITEMS: [&str; 19] = ["Green shell", "Red shell", "Banana", "Fake item box", "Mushroom", "Triple mushrooms", "Bob-omb", "Blue shell", "Lightning", "Star", "Golden mushroom", "Mega mushroom", "Blooper", "POW block", "Thunder cloud", "Bullet Bill", "Triple green shells", "Triple red shells", "Triple bananas"];
pub const STATS: [(usize, &str, &str, f32, f32); 15] = [
    (0x18, "Top speed", "How fast it goes on the road", 60., 110.), (0x1C, "Speed in curves", "How much of the speed is left while steering", 0.9, 1.),
    (0x10, "Weight", "Who gets pushed away in a bump", 1., 10.),
    (0x24, "Acceleration from standing", "Push at the very start", 0.05, 2.), (0x28, "Acceleration, slow", "Push while still slow", 0.05, 2.), (0x2C, "Acceleration, medium", "Push at half speed", 0.05, 2.), (0x30, "Acceleration, fast", "Push close to top speed", 0.01, 0.5),
    (0x4C, "Steering", "How tightly it turns without drifting (manual drift)", 0.01, 0.05), (0x50, "Steering, automatic", "How tightly it turns with automatic drift", 0.01, 0.05), (0x58, "Drift", "How tightly it turns while drifting (manual)", 0.005, 0.05),
    (0x6C, "Mini-turbo", "How long the boost after a drift lasts, in sixtieths of a second", 5., 120.),
    (0x78, "On light off-road", "Share of its speed left on light off-road", 0., 1.), (0x7C, "On off-road", "Share of its speed left on off-road", 0., 1.), (0x80, "On heavy off-road", "Share of its speed left on heavy off-road", 0., 1.), (0x84, "On slippery ground", "Share of its speed left on slippery ground", 0., 1.)];
const SIZE: usize = 0x18C;
/// The arenas in the order of `minigame.kmg`, which has the rules of battles.
pub const ARENAS: [&str; 10] = ["Delfino Pier", "Block Plaza", "Chain Chomp Wheel", "Funky Stadium", "Thwomp Desert", "GCN Cookie Land", "DS Twilight House", "SNES Battle Course 4", "GBA Battle Course 3", "N64 Skyscraper"];
/// Tables of the battle rules, a number for each arena and each count of players from 2 to 12: where, name, help, lowest, highest.
pub const BATTLE: [(usize, &str, &str, f32, f32); 5] = [
    (0x10, "Time of a balloon battle", "Seconds until the battle is over", 10., 599.), (0x1DC, "Time of a coin battle", "Seconds until the battle is over", 10., 599.),
    (0x394, "Coins on the ground", "How many coins lie around at the same time", 1., 60.), (0x470, "Coins in all", "How many coins there are together, on the ground and with the players", 2., 100.), (0x54C, "Coins in one spot", "At most this many coins lie close together", 1., 20.)];
/// Single numbers of the battle rules.
pub const POINTS: [(usize, &str, &str, f32, f32); 9] = [
    (0x1C8, "Points for a hit", "What a player gets for hitting someone of the other team", -10., 10.), (0x1CE, "Points for being hit", "What the player who was hit gets", -10., 10.), (0x1CA, "Points for the last balloon", "What a player gets on top for taking someone's last balloon", -10., 10.), (0x1CC, "Points for losing the last balloon", "What the player without balloons gets", -10., 10.),
    (0x1D0, "Points for hitting a friend", "What a player gets for hitting someone of the own team", -10., 10.), (0x1D2, "Points for being hit by a friend", "What the player who was hit gets", -10., 10.),
    (0x716, "Coins lost in a crash", "Share of the player's coins that fall out, of 100", 0., 100.), (0x712, "Coins lost at least", "This many fall out even when the share is smaller", 0., 20.), (0x714, "Coins lost by a bump", "How many fall out when somebody is only knocked about, or are taken by another player", 0., 20.)];
/// The camera behind the kart in `kartCameraParam.bin`: when, how big the vehicle is, how the screen is shared, its shape, and then four numbers.
pub const CAMERA: [(&str, &str, f32, f32); 4] = [("View angle", "How much fits in the picture, in degrees from top to bottom. A wide view makes everything feel faster", 10., 120.), ("Distance", "How far behind the vehicle", 50., 3000.), ("Height", "How high above the vehicle", -200., 3000.), ("Looks at", "Height of the point it looks at", -500., 1500.)];
/// How the computer's drivers are held together with the player, for each kind of race: Grand Prix by class, then VS by class and level.
pub const RACES: [&str; 13] = ["Grand Prix 50cc", "Grand Prix 100cc", "Grand Prix 150cc", "Grand Prix mirror", "VS 50cc easy", "VS 50cc normal", "VS 50cc hard", "VS 100cc easy", "VS 100cc normal", "VS 100cc hard", "VS 150cc easy", "VS 150cc normal", "VS 150cc hard"];
/// Two numbers of every kind of race, as what is added to the game's own, which differ a little from course to course.
pub const PACE: [(&str, &str, f32, f32); 2] = [("Speed", "Added to the speed the computer's drivers keep when nothing helps or slows them. The best player's kart goes about 85", -60., 120.), ("Catching up", "Added to how strongly they hurry when far behind and wait when far ahead. The game's own is about 1; -1 takes it away", -1., 4.)];
pub const LEVELS: [&str; 3] = ["Easy", "Normal", "Hard"];
/// What each driver manages, of 100 times, from the best to the last.
pub const SKILLS: [(&str, &str); 6] = [("Rocket start", "Boosts when the race begins"), ("Burnt start", "Presses too early and stands in smoke"), ("Drift", "Drifts through a bend"), ("Mini-turbo", "Drifts long enough for the boost"), ("Trick", "Does a trick on a ramp"), ("Wheelie", "Lifts the front wheel, on bikes")];
fn pace_at(race: usize, course: usize, k: usize) -> usize { 4 * (k + 3 * if race < 4 { course * 4 + race } else { let v = race - 4; 128 + v / 3 * 96 + course * 3 + v % 3 }) }
fn skill_at(level: usize, driver: usize, k: usize) -> usize { 4 * ((level * 12 + driver) * 8 + k) }
fn cent(v: f32) -> f32 { (v * 100.).round() / 100. }
/// A number of the computer's drivers by its key.
pub fn driver_name(key: &str) -> Option<String> { let p: Vec<&str> = key.split('/').collect(); let n = |i: usize| p.get(i)?.parse::<usize>().ok(); match p[0] { "g" => Some(format!("{}: {}", RACES.get(n(1)?)?, PACE.get(n(2)?)?.0)), "s" => Some(format!("{}, driver {}: {}", LEVELS.get(n(1)?)?, n(2).filter(|d| *d < 12)? + 1, SKILLS.get(n(3)?)?.0)), _ => None } }
pub fn driver_keys() -> Vec<String> { (0..13).flat_map(|r| (0..2).map(move |k| format!("g/{r}/{k}"))).chain((0..3).flat_map(|l| (0..12).flat_map(move |d| (0..6).map(move |k| format!("s/{l}/{d}/{k}"))))).collect() }
/// The game's own number for a key of [`driver_keys`].
pub fn driver_own(skills: &[u8], key: &str) -> f32 { let p: Vec<usize> = key.split('/').skip(1).filter_map(|x| x.parse().ok()).collect(); if key.starts_with("s/") && p.len() == 3 { float_at(skills, skill_at(p[0], p[1], p[2])) } else { 0. } }
pub const WHEN: [&str; 3] = ["Races", "Battles", "Missions"];
pub const SIZES: [&str; 3] = ["Light", "Medium", "Heavy"];
pub const VIEWS: [&str; 4] = ["4:3 screen", "Wide screen", "Two players, 4:3 screen", "Two players, wide screen"];
pub fn camera_name(o: usize) -> Option<String> { (o < 576 && o % 4 == 0).then(|| format!("Camera, {}, {}, {}: {}", WHEN[o / 192].to_lowercase(), SIZES[o / 64 % 3].to_lowercase(), VIEWS[o / 16 % 4].to_lowercase(), CAMERA[o / 4 % 4].0.to_lowercase())) }
pub fn float_at(b: &[u8], o: usize) -> f32 { b.get(o..o + 4).map_or(0., |x| f32::from_be_bytes(x.try_into().unwrap())) }
pub fn i16_at(b: &[u8], o: usize) -> f32 { b.get(o..o + 2).map_or(0., |x| i16::from_be_bytes([x[0], x[1]]) as f32) }
pub fn cell(table: usize, arena: usize, players: usize) -> usize { table + (arena * 11 + players) * 2 }
/// What a place in the battle rules is, in words.
pub fn battle_name(o: usize) -> Option<String> { if let Some(p) = POINTS.iter().find(|p| p.0 == o) { return Some(p.1.into()); } let t = BATTLE.iter().find(|t| (t.0..t.0 + 220).contains(&o) && o % 2 == t.0 % 2)?; let i = (o - t.0) / 2; Some(format!("{}, {}, {} players", t.1, ARENAS[i / 11], i % 11 + 2)) }
/// The game's own numbers.
pub struct Base { /** All that races share. */ pub files: Archive, pub battle: Vec<u8>, pub camera: Vec<u8>, pub karts: Vec<u8>, pub people: Vec<u8>, pub slots: Vec<Vec<Vec<u8>>> }
pub fn slots(b: &[u8]) -> Option<Vec<Vec<Vec<u8>>>> {
    let mut at = 1;
    let mut out = vec![];
    for _ in 0..*b.first()? { let (c, r) = (*b.get(at)? as usize, *b.get(at + 1)? as usize); at += 2; let mut t = vec![]; for _ in 0..r { t.push(b.get(at..at + c)?.to_vec()); at += c; } out.push(t); }
    Some(out)
}
pub fn f32_at(b: &[u8], row: usize, o: usize) -> f32 { let k = 4 + row * SIZE + o; b.get(k..k + 4).map_or(0., |x| { let x: [u8; 4] = x.try_into().unwrap(); if o == 0x6C { u32::from_be_bytes(x) as f32 } else { f32::from_be_bytes(x) } }) }
fn put(b: &mut [u8], row: usize, o: usize, v: f32) { let k = 4 + row * SIZE + o; if let Some(x) = b.get_mut(k..k + 4) { x.copy_from_slice(&if o == 0x6C { (v.max(0.).round() as u32).to_be_bytes() } else { v.to_be_bytes() }); } }
/// Puts a distribution's rules into the game's shared archive.
pub fn apply(a: &mut Archive, rules: &BTreeMap<String, f32>) -> Result<(), String> {
    let get = |a: &Archive, n: &str| a.get(n).map(<[u8]>::to_vec).ok_or(format!("{n} is missing from Race/Common.szs"));
    let (mut k, mut c, s) = (get(a, "kartParam.bin")?, get(a, "driverParam.bin")?, get(a, "ItemSlot.bin")?);
    let base = slots(&s).ok_or("ItemSlot.bin is damaged")?;
    let mut t: Vec<Vec<Vec<f32>>> = base.iter().map(|t| t.iter().map(|r| r.iter().map(|x| *x as f32).collect()).collect()).collect();
    for (key, v) in rules {
        let p: Vec<&str> = key.split('/').collect();
        let n = |i: usize| p.get(i).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX);
        match p[0] {
            "v" if n(1) < VEHICLES.len() => put(&mut k, n(1), n(2).min(SIZE), *v),
            "c" if n(1) < CHARACTERS.len() => put(&mut c, n(1), n(2).min(SIZE), *v),
            "i" => if let Some(x) = t.get_mut(n(1)).and_then(|t| t.get_mut(n(2))).and_then(|r| r.get_mut(n(3))) { *x = v.max(0.); },
            "b" if battle_name(n(1)).is_some() => { let mut b = get(a, "minigame.kmg")?; if let Some(x) = b.get_mut(n(1)..n(1).saturating_add(2)) { x.copy_from_slice(&(v.round().clamp(-999., 9999.) as i16).to_be_bytes()); a.set("minigame.kmg", b); } }
            "k" if camera_name(n(1)).is_some() && v.is_finite() => { let mut b = get(a, "kartCameraParam.bin")?; let l = CAMERA[n(1) / 4 % 4]; if let Some(x) = b.get_mut(n(1)..n(1) + 4) { x.copy_from_slice(&v.clamp(l.2, l.3).to_be_bytes()); a.set("kartCameraParam.bin", b); } }
            "g" if n(1) < 13 && n(2) < 2 && v.is_finite() => { let mut b = get(a, TABLES[5])?; for c in 0..32 { let o = pace_at(n(1), c, n(2)); let was = float_at(&b, o); if let Some(x) = b.get_mut(o..o + 4) { x.copy_from_slice(&cent(was + v).max(if n(2) == 1 { 0. } else { -69. }).to_be_bytes()); } } a.set(TABLES[5], b); }
            "s" if n(1) < 3 && n(2) < 12 && n(3) < 6 => { let mut b = get(a, TABLES[6])?; let o = skill_at(n(1), n(2), n(3)); if let Some(x) = b.get_mut(o..o + 4) { x.copy_from_slice(&v.clamp(0., 100.).round().to_be_bytes()); } a.set(TABLES[6], b); }
            _ => {}
        }
    }
    if let Some(all) = rules.get("all") { for i in 0..VEHICLES.len() { for o in [0x18, 0x24, 0x28, 0x2C, 0x30] { let v = f32_at(&k, i, o) * all; put(&mut k, i, o, v); } } }
    // the odds of one place always add up to what they did
    let mut out = vec![s[0]];
    for (new, old) in t.iter().zip(&base) {
        let cols = old.first().map_or(0, Vec::len);
        let mut done = old.clone();
        for x in 0..cols {
            let want: u32 = old.iter().map(|r| r[x] as u32).sum();
            let sum: f32 = new.iter().map(|r| r[x]).sum();
            if new.iter().zip(old).all(|(a, b)| a[x] == b[x] as f32) || sum <= 0. || want == 0 { continue; }
            let share: Vec<f32> = new.iter().map(|r| r[x] / sum * want as f32).collect();
            let mut left = want as i32 - share.iter().map(|v| *v as i32).sum::<i32>();
            let mut order: Vec<usize> = (0..share.len()).collect();
            order.sort_by(|a, b| share[*b].fract().total_cmp(&share[*a].fract()));
            for (y, v) in share.iter().enumerate() { done[y][x] = (*v as i32).min(255) as u8; }
            for y in order { if left <= 0 { break; } done[y][x] = done[y][x].saturating_add(1); left -= 1; }
        }
        out.extend([cols as u8, old.len() as u8]);
        for r in done { out.extend(r); }
    }
    out.extend(s.get(out.len()..).unwrap_or(&[]));
    a.set("kartParam.bin", k);
    a.set("driverParam.bin", c);
    a.set("ItemSlot.bin", out);
    Ok(())
}
#[derive(Default)]
pub struct Rules { /** The rules of the open track, not of the distribution. */ pub track: bool, own: Option<(usize, BTreeMap<String, f32>)>, pub base: Option<Result<Base, String>>, pub tab: usize, vehicle: usize, person: usize, who: usize, battle: usize, camera: usize, level: usize, new_item: usize }
impl Rules { pub fn open_camera(&mut self, i: usize) { self.camera = i; } }
/// Race odds: for the player in Grand Prix, VS and online, then for the computer's drivers.
pub const WHO: [(&str, &[usize]); 2] = [("Players", &[0, 2, 4]), ("Computer drivers", &[1, 3])];
pub type Odds = fn(usize, usize) -> f32;
pub const MODES: [(&str, &str, Odds); 8] = [
    ("Only shells", "Greens and reds in front, blue shells behind", |i, p| match i { 0 | 16 => 40., 1 | 17 => 40., 7 => if p > 5 { 10. } else { 0. }, _ => 0. }),
    ("Mushroom rush", "Nothing but speed", |i, p| match i { 4 => 60., 5 => 40., 10 => p as f32 * 6., _ => 0. }),
    ("Bananas", "A slippery race", |i, _| match i { 2 => 50., 18 => 50., 3 => 15., _ => 0. }),
    ("Explosions", "Bob-ombs and blue shells", |i, p| match i { 6 => 80., 7 => if p > 1 { 25. } else { 0. }, _ => 0. }),
    ("Chaos", "Any item in any place", |_, _| 10.),
    ("Strong items", "Stars, bullets and lightning for all", |i, _| match i { 8 => 10., 9 | 10 | 11 | 15 => 40., _ => 0. }),
    ("No blue shells", "Everything else as usual", |_, _| -1.), ("No lightning or thunder clouds", "Everything else as usual", |_, _| -2.)];
/// Sets the item odds of everyone to one of the ready-made ones.
pub fn ready_made(rules: &mut std::collections::BTreeMap<String, f32>, slots: &[Vec<Vec<u8>>], f: Odds) {
    rules.retain(|k, _| !k.starts_with("i/"));
    for t in WHO.iter().flat_map(|w| w.1) { for (i, row) in slots[*t].iter().enumerate() { for (x, was) in row.iter().enumerate() {
        let v = match f(i, x) { v if v >= 0. => v, v => if v == -1. && i == 7 || v == -2. && matches!(i, 8 | 14) { 0. } else { *was as f32 } };
        if v != *was as f32 { rules.insert(format!("i/{t}/{i}/{x}"), v); }
    } } }
}
impl App {
    pub fn load_rules(&mut self) {
        if self.rules.base.is_some() { return; }
        let go = || -> Result<Base, String> { let a = Archive::parse(&std::fs::read(self.set.files().join("Race/Common.szs")).map_err(|e| e.to_string())?)?; let g = |n: &str| a.get(n).map(<[u8]>::to_vec).ok_or(format!("{n} is missing")); Ok(Base { files: a.clone(), battle: g("minigame.kmg")?, camera: g("kartCameraParam.bin")?, karts: g("kartParam.bin")?, people: g("driverParam.bin")?, slots: slots(&g("ItemSlot.bin")?).ok_or("ItemSlot.bin is damaged")? }) };
        self.rules.base = Some(go());
    }
    pub fn rules_page(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if self.cups.open.is_none() { self.look_for_dists(); }
        self.load_rules();
        let has = (self.course.is_some(), self.cups.open.is_some());
        if !has.0 || !has.1 { self.rules.track = has.0; }
        if !has.0 && !has.1 {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(p().back)).show(ui, |ui| { ui.add_space(80.); ui.vertical_centered(|ui| { title(ui, "Rules belong to a track or a distribution"); if ui.button("Go to Distributions").clicked() { self.page = Page::Cups; } }); });
            return;
        }
        if let Some(Err(e)) = &self.rules.base { ui.colored_label(p().bad, e); return; }
        let mine = self.rules.track; let mut d = if mine { Sheet { rules: self.track_rules(), items: None } } else { let x = &mut self.cups.open.as_mut().unwrap().1; Sheet { rules: std::mem::take(&mut x.rules), items: Some(std::mem::take(&mut x.items)) } };
        let before = (d.rules.clone(), d.items.clone());
        self.rules.sheet(ui, &mut d, has);
        let changed = d.rules != before.0 || d.items != before.1; let held = ctx.input(|i| i.pointer.any_down());
        if mine { self.rules.own = Some((self.course.as_ref().map_or(0, |c| c.undo.len()), d.rules)); if changed { self.rules_dirty = true; } if self.rules_dirty && !held { self.rules_dirty = false; if let Err(e) = self.keep_track_rules() { self.say(&ctx, e); } } return; }
        let (file, x) = self.cups.open.as_mut().unwrap(); x.rules = d.rules; x.items = d.items.unwrap_or_default(); if changed { self.rules_dirty = true; }
        if self.rules_dirty && !held { self.rules_dirty = false; if let Err(e) = x.save(file) { self.say(&ctx, e); } }
    }
    /// The open track's own rules, read again when it changed.
    fn track_rules(&mut self) -> BTreeMap<String, f32> {
        let Some(c) = &self.course else { return Default::default() }; let at = c.undo.len();
        if let Some((n, r)) = &self.rules.own && (*n == at || self.rules_dirty) { return r.clone(); }
        match &self.rules.base { Some(Ok(b)) => own(&c.doc.files, &b.files), _ => Default::default() }
    }
    fn keep_track_rules(&mut self) -> Result<(), String> {
        let (Some(c), Some(Ok(b)), Some((_, r))) = (&mut self.course, &self.rules.base, &self.rules.own) else { return Ok(()) };
        let l = into_track(&c.doc.files, &b.files, r)?; if !l.is_empty() { c.mark("change the track's own rules"); let f = std::sync::Arc::make_mut(&mut c.doc.files); for (n, b) in l { match b { Some(b) => f.set(n, b), None => f.remove(n) } } } self.rules.own = None; Ok(())
    }
}
/// The numbers that differ from the game's own.
pub struct Sheet { pub rules: BTreeMap<String, f32>, /** New items, which only a distribution can have. */ pub items: Option<Vec<crate::items::Item>> }
/// The tables a track can bring along for itself.
pub const TABLES: [&str; 7] = ["ItemSlot.bin", "kartParam.bin", "driverParam.bin", "minigame.kmg", "kartCameraParam.bin", "kartAISpdParam.bin", "kartAIActionParam.bin"];
/// What a track's own tables change, as rules.
pub fn own(track: &Archive, game: &Archive) -> BTreeMap<String, f32> {
    let mut m = BTreeMap::new(); let both = |f: &str| Some((track.get(f)?, game.get(f)?)); let mut add = |k: String, a: f32, b: f32| if a != b && a.is_finite() { m.insert(k, a); };
    if let Some((a, b)) = both(TABLES[0]) && let (Some(a), Some(b)) = (slots(a), slots(b)) { for (t, x) in a.iter().zip(&b).enumerate() { for (i, y) in x.0.iter().zip(x.1).enumerate() { for (k, z) in y.0.iter().zip(y.1).enumerate() { add(format!("i/{t}/{i}/{k}"), *z.0 as f32, *z.1 as f32); } } } }
    for (f, key, n) in [(TABLES[1], "v", VEHICLES.len()), (TABLES[2], "c", CHARACTERS.len())] { if let Some((a, b)) = both(f) { for i in 0..n { for s in STATS { add(format!("{key}/{i}/{}", s.0), f32_at(a, i, s.0), f32_at(b, i, s.0)); } } } }
    if let Some((a, b)) = both(TABLES[3]) { for o in (0..a.len().min(b.len())).step_by(2).filter(|o| battle_name(*o).is_some()) { add(format!("b/{o}"), i16_at(a, o), i16_at(b, o)); } }
    if let Some((a, b)) = both(TABLES[4]) { for o in (0..a.len().min(b.len())).step_by(4) { add(format!("k/{o}"), float_at(a, o), float_at(b, o)); } }
    // the same step on every course is a rule; anything else stays as it is in the file
    if let Some((a, b)) = both(TABLES[5]) { for r in 0..13 { for k in 0..2 { let d = |c: usize| cent(float_at(a, pace_at(r, c, k)) - float_at(b, pace_at(r, c, k))); if (1..32).all(|c| d(c) == d(0)) { add(format!("g/{r}/{k}"), d(0), 0.); } } } }
    if let Some((a, b)) = both(TABLES[6]) { for l in 0..3 { for d in 0..12 { for k in 0..6 { let o = skill_at(l, d, k); add(format!("s/{l}/{d}/{k}"), float_at(a, o), float_at(b, o)); } } } }
    m
}
/// The tables of a track after a change of its rules: only those that become different. Numbers the rules don't know stay as they are.
pub fn into_track(track: &Archive, game: &Archive, rules: &BTreeMap<String, f32>) -> Result<Vec<(&'static str, Option<Vec<u8>>)>, String> {
    let (mut old, mut new) = (game.clone(), game.clone()); apply(&mut old, &own(track, game))?; apply(&mut new, rules)?; let mut out = vec![];
    for f in TABLES {
        let (Some(o), Some(n), Some(g)) = (old.get(f), new.get(f), game.get(f)) else { continue }; let have = track.get(f).filter(|h| h.len() == n.len());
        let b: Vec<u8> = match have { Some(h) => n.iter().enumerate().map(|(i, x)| if h[i] != o[i] { h[i] } else { *x }).collect(), None => n.to_vec() };
        if b == g { if have.is_some() { out.push((f, None)); } } else if have != Some(&b[..]) { out.push((f, Some(b))); }
    }
    Ok(out)
}
impl Rules {
    fn sheet(&mut self, ui: &mut Ui, d: &mut Sheet, has: (bool, bool)) {
        let q = p(); let r = self; let Some(Ok(b)) = r.base.take() else { return };
        egui::Panel::left("rules").default_size(290.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
            if has.0 && has.1 { ui.horizontal(|ui| { ui.selectable_value(&mut r.track, true, "This track").on_hover_text("Only on the open track"); ui.selectable_value(&mut r.track, false, "Distribution").on_hover_text("On every track of the open distribution"); }); ui.add_space(4.); }
            if d.items.is_none() && r.tab == 6 { r.tab = 0; } ui.horizontal_wrapped(|ui| for (i, n) in ["Items", "Vehicles", "Characters", "Battles", "Camera", "Drivers", "New items"].iter().enumerate().filter(|t| t.0 < 6 || d.items.is_some()) { if ui.selectable_label(r.tab == i, *n).clicked() { r.tab = i; } });
            ui.add_space(8.);
            if !r.track {
            let mut all = d.rules.get("all").copied().unwrap_or(1.);
            if slide(ui, "Everyone's speed", &mut all, 0.5..=1.5, "x").on_hover_text("Makes every vehicle faster or slower. 1.45 feels like 200cc").changed() { if (all - 1.).abs() < 0.005 { d.rules.remove("all"); } else { d.rules.insert("all".into(), all); } }
            } else { note(ui, "For this track alone. How fast everyone is stands in the track settings, as Speed."); }
            ui.add_space(8.);
            if r.tab == 0 {
                head(ui, "Ready-made");
                for (n, tip, f) in MODES {
                    if wide(ui, n).on_hover_text(tip).clicked() {
                        ready_made(&mut d.rules, &b.slots, f);
                    }
                }
                ui.add_space(8.);
                if d.rules.keys().any(|k| k.starts_with("i/")) && wide(ui, &format!("{}  The game's own odds", ic::ARROW_COUNTER_CLOCKWISE)).clicked() { d.rules.retain(|k, _| !k.starts_with("i/")); }
            } else if let (6, Some(l)) = (r.tab, &mut d.items) { crate::items::list_ui(ui, l, &mut r.new_item);
            } else if r.tab == 4 {
                for i in 0..9 { if i % 3 == 0 { head(ui, WHEN[i / 3]); } let own = d.rules.keys().filter_map(|k| k.strip_prefix("k/")?.parse::<usize>().ok()).any(|o| o / 64 == i); if item(ui, ic::VIDEO_CAMERA, if own { q.accent } else { q.dim }, &format!("{} vehicles", SIZES[i % 3]), if own { "changed" } else { "" }, r.camera == i).clicked() { r.camera = i; } }
                ui.add_space(8.);
                if d.rules.keys().any(|k| k.starts_with("k/")) && wide(ui, &format!("{}  The game's own camera", ic::ARROW_COUNTER_CLOCKWISE)).clicked() { d.rules.retain(|k, _| !k.starts_with("k/")); }
            } else if r.tab == 5 {
                note(ui, "The computer's drivers: how fast they are, and what they can do."); head(ui, "Ready-made"); let base = b.files.get(TABLES[6]).unwrap_or(&[]);
                for (n, tip, pace, pull, skill) in [("Gentle", "Slow, and they wait for you", -10f32, 0f32, 0.4f32), ("Strong", "A good fight for good players", 6., 0., 1.6), ("Merciless", "Fast, never wait, hardly a mistake", 14., 0.4, 9.), ("No catching up", "They drive their own race, wherever you are", 0., -1., 1.)] { if wide(ui, n).on_hover_text(tip).clicked() { d.rules.retain(|k, _| driver_name(k).is_none()); for k in driver_keys() { let own = driver_own(base, &k); let v = match k.rsplit_once('/') { Some((a, "0")) if a.starts_with("g/") => pace, Some((a, "1")) if a.starts_with("g/") => pull, _ if k.starts_with("s/") => if k.ends_with("/1") { if skill > 1. { 0. } else { own } } else { (own * skill + if skill > 2. { 60. } else { 0. }).min(100.).round() }, _ => own }; if v != own { d.rules.insert(k, v); } } } }
                ui.add_space(8.); if d.rules.keys().any(|k| driver_name(k).is_some()) && wide(ui, &format!("{}  The game's own drivers", ic::ARROW_COUNTER_CLOCKWISE)).clicked() { d.rules.retain(|k, _| driver_name(k).is_none()); }
            } else if r.tab == 3 {
                for (i, n) in BATTLE.iter().map(|b| b.1).chain(["Points and lost coins"]).enumerate() {
                    let own = d.rules.keys().filter_map(|k| k.strip_prefix("b/")?.parse::<usize>().ok()).any(|o| BATTLE.get(i).map_or(POINTS.iter().any(|p| p.0 == o), |t| (t.0..t.0 + 220).contains(&o)));
                    if item(ui, [ic::TIMER, ic::TIMER, ic::COINS, ic::COINS, ic::COINS, ic::TROPHY][i], if own { q.accent } else { q.dim }, n, if own { "changed" } else { "" }, r.battle == i).clicked() { r.battle = i; }
                }
                ui.add_space(8.);
                if d.rules.keys().any(|k| k.starts_with("b/")) && wide(ui, &format!("{}  The game's own battles", ic::ARROW_COUNTER_CLOCKWISE)).clicked() { d.rules.retain(|k, _| !k.starts_with("b/")); }
            } else {
                let (names, sel, key): (Vec<&str>, &mut usize, &str) = if r.tab == 1 { (VEHICLES.to_vec(), &mut r.vehicle, "v") } else { (CHARACTERS.iter().map(|c| c.0).collect(), &mut r.person, "c") };
                egui::ScrollArea::vertical().id_salt(key).auto_shrink(false).show(ui, |ui| for (i, n) in names.iter().enumerate() {
                    let own = d.rules.keys().any(|k| k.starts_with(&format!("{key}/{i}/")));
                    if item(ui, if key == "c" { ic::USER } else if i < 18 { ic::CAR_PROFILE } else { ic::MOTORCYCLE }, if own { q.accent } else { q.dim }, n, if own { "changed" } else { "" }, *sel == i).clicked() { *sel = i; }
                });
            }
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back).inner_margin(20)).show(ui, |ui| egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| if r.tab == 0 {
            ui.horizontal(|ui| { title(ui, "Items by place"); for (i, w) in WHO.iter().enumerate() { if ui.selectable_label(r.who == i, w.0).clicked() { r.who = i; } } });
            note(ui, "How often each item comes up. Drag a cell up or down; click with the right button to remove the item there. The studio keeps the total right.");
            ui.add_space(8.);
            let tables = WHO[r.who].1;
            let t = tables[0];
            let val = |d: &Sheet, i: usize, x: usize| d.rules.get(&format!("i/{t}/{i}/{x}")).copied().unwrap_or(b.slots[t][i][x] as f32);
            let sums: Vec<f32> = (0..12).map(|x| (0..19).map(|i| val(d, i, x)).sum::<f32>().max(1.)).collect();
            let w = ((ui.available_width() - 190.) / 12.).clamp(36., 90.);
            let (r0, _) = ui.allocate_exact_size(vec2(180. + 12. * w, 24.), Sense::hover());
            for x in 0..12 { ui.painter().text(pos2(r0.left() + 180. + (x as f32 + 0.5) * w, r0.center().y), Align2::CENTER_CENTER, ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th", "10th", "11th", "12th"][x], bold(13.), q.dim); }
            for (i, name) in ITEMS.iter().enumerate() {
                let (r, _) = ui.allocate_exact_size(vec2(180. + 12. * w, 27.), Sense::hover());
                ui.painter().text(r.left_center(), Align2::LEFT_CENTER, name, body(14.), q.text);
                for x in 0..12 {
                    let c = Rect::from_min_size(pos2(r.left() + 180. + x as f32 * w, r.top()), vec2(w, 27.)).shrink(1.5);
                    let resp = ui.interact(c, ui.scope_id().with((i, x)), Sense::click_and_drag());
                    let v = val(d, i, x);
                    let share = v / sums[x];
                    ui.painter().rect_filled(c, 4., q.panel);
                    if share > 0. { ui.painter().rect_filled(c, 4., q.accent.gamma_multiply((share * 2.2).clamp(0.14, 0.95))); }
                    if resp.hovered() || resp.dragged() { outline(ui, c, 4., 1.5, q.text); }
                    if share > 0.004 { ui.painter().text(c.center(), Align2::CENTER_CENTER, format!("{:.0}%", share * 100.), body(12.), if share > 0.3 { Color32::BLACK } else { q.text }); }
                    let mut new = v;
                    if resp.dragged() { new = (v - resp.drag_delta().y * 1.5).clamp(0., 400.); }
                    if resp.secondary_clicked() { new = 0.; }
                    if new != v { for t in tables { let k = format!("i/{t}/{i}/{x}"); if new == b.slots[*t][i][x] as f32 { d.rules.remove(&k); } else { d.rules.insert(k, new); } } }
                    resp.on_hover_text(format!("{name} in place {}: {:.0} of 100", x + 1, share * 100.));
                }
            }
        } else if let (6, Some(l)) = (r.tab, &mut d.items) { crate::items::page_ui(ui, l, &mut r.new_item);
        } else if r.tab == 5 {
            let base = b.files.get(TABLES[6]).unwrap_or(&[]); let set = |d: &mut Sheet, k: String, v: f32| { if (v - driver_own(base, &k)).abs() < 0.004 { d.rules.remove(&k); } else { d.rules.insert(k, v); } }; let now = |d: &Sheet, k: &str| d.rules.get(k).copied().unwrap_or(driver_own(base, k));
            title(ui, "The computer's drivers"); note(ui, "Speed and catching up are added to the game's own numbers, 0 changes nothing. Drag a number, or click it and type."); ui.add_space(8.);
            egui::Grid::new("pace").num_columns(3).min_col_width(110.).spacing(vec2(14., 6.)).show(ui, |ui| {
                ui.label(""); for (n, tip, ..) in PACE { ui.label(dim(n)).on_hover_text(tip); } ui.end_row();
                ui.label("All races"); for (k, (.., low, high)) in PACE.iter().enumerate() { let mut v = now(d, &format!("g/0/{k}")); if ui.add(egui::DragValue::new(&mut v).range(*low..=*high).speed(if k == 0 { 0.2 } else { 0.01 }).max_decimals(2)).changed() { for r in 0..13 { set(d, format!("g/{r}/{k}"), cent(v)); } } } ui.end_row();
                for (r, n) in RACES.iter().enumerate() { ui.label(*n); for (k, (.., low, high)) in PACE.iter().enumerate() { let key = format!("g/{r}/{k}"); let mut v = now(d, &key); ui.scope(|ui| { if v != 0. { ui.visuals_mut().override_text_color = Some(q.accent); } if ui.add(egui::DragValue::new(&mut v).range(*low..=*high).speed(if k == 0 { 0.2 } else { 0.01 }).max_decimals(2)).changed() { set(d, key, cent(v)); } }); } ui.end_row(); }
            });
            ui.add_space(14.); ui.horizontal(|ui| { title(ui, "What they can do"); for (i, n) in LEVELS.iter().enumerate() { if ui.selectable_label(r.level == i, *n).clicked() { r.level = i; } } }); note(ui, "Out of 100 times. Driver 1 is the best of the eleven."); ui.add_space(6.);
            egui::Grid::new("skills").num_columns(7).min_col_width(80.).spacing(vec2(10., 6.)).show(ui, |ui| {
                ui.label(""); for (n, tip) in SKILLS { ui.label(dim(n)).on_hover_text(tip); } ui.end_row();
                for x in 0..12 { ui.label(format!("Driver {}", x + 1)); for k in 0..6 { let key = format!("s/{}/{x}/{k}", r.level); let mut v = now(d, &key); let own = v != driver_own(base, &key); ui.scope(|ui| { if own { ui.visuals_mut().override_text_color = Some(q.accent); } if ui.add(egui::DragValue::new(&mut v).range(0.0..=100.).speed(0.5).fixed_decimals(0)).changed() { set(d, key, v.round()); } }); } ui.end_row(); }
            });
        } else if r.tab == 4 {
            let own = |o: usize| float_at(&b.camera, o); let set = |d: &mut Sheet, o: usize, v: f32| { let k = format!("k/{o}"); if (v - own(o)).abs() < 0.05 { d.rules.remove(&k); } else { d.rules.insert(k, v); } }; let now = |d: &Sheet, o: usize| d.rules.get(&format!("k/{o}")).copied().unwrap_or(own(o));
            title(ui, &format!("Camera, {} vehicles in {}", SIZES[r.camera % 3].to_lowercase(), WHEN[r.camera / 3].to_lowercase())); note(ui, "Where the camera flies behind you."); ui.add_space(8.);
            head(ui, "Everywhere at once"); ui.scope(|ui| { ui.set_max_width(520.); for (f, n) in [(1, "All distances"), (0, "All view angles")] { let mut k = now(d, f * 4) / own(f * 4); if slide(ui, n, &mut k, 0.5..=if f == 1 { 3. } else { 1.6 }, "x").on_hover_text("For every vehicle, mode and screen").changed() { for o in (0..576).step_by(16) { set(d, o + f * 4, own(o + f * 4) * k); if f == 1 { set(d, o + 8, own(o + 8) * k.sqrt()); } } } } });
            for (v, n) in VIEWS.iter().enumerate() { ui.add_space(10.); head(ui, n); for (f, (n, tip, low, high)) in CAMERA.iter().enumerate() { let o = r.camera * 64 + v * 16 + f * 4; let mut x = now(d, o); let was = own(o); ui.horizontal(|ui| { ui.scope(|ui| { ui.set_width(520.); if slide(ui, n, &mut x, *low..=*high, "").on_hover_text(format!("{tip}. The game's own value is {was}")).changed() { set(d, o, x); } }); if (x - was).abs() > 0.05 && tool(ui, ic::ARROW_COUNTER_CLOCKWISE, false, "Back to the game's own value").clicked() { set(d, o, was); } }); } }
        } else if r.tab == 3 {
            let set = |d: &mut Sheet, o: usize, v: f32| { let k = format!("b/{o}"); if v == i16_at(&b.battle, o) { d.rules.remove(&k); } else { d.rules.insert(k, v); } };
            let now = |d: &Sheet, o: usize| d.rules.get(&format!("b/{o}")).copied().unwrap_or(i16_at(&b.battle, o));
            if let Some((at, n, tip, low, high)) = BATTLE.get(r.battle).copied() {
                title(ui, n); note(ui, format!("{tip}. One number for each arena and count of players. Drag a number, or click it and type.")); ui.add_space(8.);
                let mut all = now(d, at); if ui.scope(|ui| { ui.set_max_width(520.); slide(ui, "The same everywhere", &mut all, low..=high, "#") }).inner.changed() { for i in 0..110 { set(d, at + i * 2, all.round()); } } ui.add_space(12.);
                egui::Grid::new(("battle", at)).num_columns(12).min_col_width(46.).spacing(vec2(6., 6.)).show(ui, |ui| {
                    ui.label(""); for c in 2..=12 { ui.add_sized(vec2(46., 20.), egui::Label::new(egui::RichText::new(c.to_string()).color(q.dim))).on_hover_text(format!("{c} players")); } ui.end_row();
                    for (i, a) in ARENAS.iter().enumerate() { ui.label(*a); for c in 0..11 { let o = cell(at, i, c); let mut v = now(d, o); let own = v != i16_at(&b.battle, o); ui.scope(|ui| { if own { ui.visuals_mut().override_text_color = Some(q.accent); } if ui.add_sized(vec2(46., 26.), egui::DragValue::new(&mut v).range(low..=high).fixed_decimals(0).speed(0.2)).changed() { set(d, o, v.round()); } }); } ui.end_row(); }
                });
            } else {
                ui.set_max_width(620.); title(ui, "Points and lost coins"); note(ui, "What a hit is worth in a balloon battle, and what it costs in a coin battle. The same for all arenas."); ui.add_space(8.);
                for (o, n, tip, low, high) in POINTS { let mut v = now(d, o); let was = i16_at(&b.battle, o); ui.horizontal(|ui| { ui.scope(|ui| { ui.set_width(520.); if slide(ui, n, &mut v, low..=high, "#").on_hover_text(format!("{tip}. The game's own value is {was}")).changed() { set(d, o, v.round()); } }); if v != was && tool(ui, ic::ARROW_COUNTER_CLOCKWISE, false, "Back to the game's own value").clicked() { set(d, o, was); } }); }
            }
        } else {
            let (key, i, data, name) = if r.tab == 1 { ("v", r.vehicle, &b.karts, VEHICLES[r.vehicle]) } else { ("c", r.person, &b.people, CHARACTERS[r.person].0) };
            ui.set_max_width(620.);
            title(ui, name);
            note(ui, if key == "v" { "These numbers are for the vehicle alone. The character on it adds a little of its own." } else { "What this character adds to every vehicle." });
            ui.add_space(8.);
            for (o, n, tip, low, high) in STATS {
                let was = f32_at(data, i, o);
                let k = format!("{key}/{i}/{o}");
                let mut v = d.rules.get(&k).copied().unwrap_or(was);
                let range = if key == "v" { low..=high } else if o == 0x6C { 0.0..=60. } else { 0.0..=(high - low) * 0.3 };
                // tiny numbers are shown as thousandths
                let f = if high < 0.6 { 1000. } else { 1. };
                let mut x = v * f;
                ui.horizontal(|ui| {
                    ui.scope(|ui| { ui.set_width(520.); if slide(ui, n, &mut x, range.start() * f..=range.end() * f, "").on_hover_text(format!("{tip}. The game's own value is {:.4}", was * f)).changed() { v = x / f; } });
                    if (v - was).abs() > 1e-6 && tool(ui, ic::ARROW_COUNTER_CLOCKWISE, false, "Back to the game's own value").clicked() { v = was; }
                });
                if (v - was).abs() < 1e-6 { d.rules.remove(&k); } else { d.rules.insert(k, v); }
            }
            if key == "v" && wide(ui, "Use these numbers for every vehicle").on_hover_text("Everyone drives the same, whatever they pick").clicked() {
                for j in 0..VEHICLES.len() { for (o, ..) in STATS { let v = d.rules.get(&format!("v/{i}/{o}")).copied().unwrap_or(f32_at(data, i, o)); if v == f32_at(data, j, o) { d.rules.remove(&format!("v/{j}/{o}")); } else { d.rules.insert(format!("v/{j}/{o}"), v); } } }
            }
        }));
        r.base = Some(Ok(b));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn odds_keep_their_total() {
        let mut row = vec![1u8, 2, 19];
        for i in 0..19 { row.extend(if i < 4 { [50, 50] } else { [0, 0] }); }
        let mut k = vec![0; 4 + 36 * SIZE];
        put(&mut k, 22, 0x18, 80.);
        let mut a = Archive::default();
        a.set("ItemSlot.bin", row); a.set("kartParam.bin", k); a.set("driverParam.bin", vec![0; 4 + 27 * SIZE]); a.set("minigame.kmg", vec![0; 0x718]); a.set("kartCameraParam.bin", vec![0; 576]);
        let r = BTreeMap::from([("i/0/7/1".to_owned(), 33.), ("v/22/108".into(), 60.), ("all".into(), 1.5), (format!("b/{}", cell(0x1DC, 9, 10)), 90.), ("b/5".into(), 7.), ("k/68".into(), 900.), ("k/570".into(), 9.)]);
        apply(&mut a, &r).unwrap();
        let t = slots(a.get("ItemSlot.bin").unwrap()).unwrap();
        assert_eq!(t[0].iter().map(|r| r[1] as u32).sum::<u32>(), 200);
        assert_eq!(t[0].iter().map(|r| r[0]).collect::<Vec<_>>()[..5], [50, 50, 50, 50, 0]);
        assert!(t[0][7][1] > 25);
        let m = a.get("kartCameraParam.bin").unwrap(); assert_eq!((float_at(m, 68), m.iter().filter(|x| **x != 0).count()), (900., 2)); assert_eq!(camera_name(68).unwrap(), "Camera, races, medium, 4:3 screen: distance");
        let m = a.get("minigame.kmg").unwrap(); assert_eq!((i16_at(m, 0x1DC + 218), m.iter().filter(|x| **x != 0).count()), (90., 1)); assert_eq!(battle_name(0x1DC + 218).unwrap(), "Time of a coin battle, N64 Skyscraper, 12 players");
        let k = a.get("kartParam.bin").unwrap();
        assert_eq!((f32_at(k, 22, 0x18), f32_at(k, 22, 0x6C)), (120., 60.));
    }
    #[test]
    fn drivers_change_and_are_read_again() {
        let mut g = Archive::default(); let f = |n: usize| (0..n).flat_map(|i| ((i % 7) as f32 - 3.).to_be_bytes()).collect::<Vec<u8>>(); g.set(TABLES[5], f(1248)); g.set(TABLES[6], f(288)); for (n, b) in [("kartParam.bin", vec![0; 4 + 36 * SIZE]), ("driverParam.bin", vec![0; 4 + 24 * SIZE]), ("ItemSlot.bin", vec![0])] { g.set(n, b); }
        let r: BTreeMap<String, f32> = [("g/2/0", 7.5), ("g/12/1", 3.25), ("s/2/11/4", 88.)].map(|(k, v)| (k.to_owned(), v)).into(); let mut a = g.clone(); apply(&mut a, &r).unwrap(); let mut t = Archive::default(); for f in [TABLES[5], TABLES[6]] { t.set(f, a.get(f).unwrap().to_vec()); assert_ne!(t.get(f), g.get(f)); }
        assert_eq!(own(&t, &g), r); assert_eq!(driver_keys().len(), 26 + 216); assert!(driver_keys().iter().all(|k| driver_name(k).is_some()));
    }
    #[test]
    fn a_track_keeps_its_own_tables() {
        let mut row = vec![1u8, 2, 19]; for i in 0..19 { row.extend(if i < 4 { [50, 50] } else { [0, 0] }); }
        let mut g = Archive::default(); g.set("ItemSlot.bin", row); g.set("kartParam.bin", vec![0; 4 + 36 * SIZE]); g.set("driverParam.bin", vec![0; 4 + 27 * SIZE]); g.set("minigame.kmg", vec![0; 0x718]); g.set("kartCameraParam.bin", vec![0; 576]);
        let mut t = Archive::default(); let put = |t: &mut Archive, r: &BTreeMap<String, f32>| for (n, b) in into_track(t, &g, r).unwrap() { match b { Some(b) => t.set(n, b), None => t.remove(n) } };
        let r = BTreeMap::from([("v/3/24".to_owned(), 90.), ("k/68".into(), 900.)]); put(&mut t, &r); assert_eq!((own(&t, &g), t.entries.iter().filter(|e| e.data.is_some()).count()), (r.clone(), 2));
        // a number no rule stands for survives changes, and nothing is left when all is as in the game
        let mut k = t.get("kartParam.bin").unwrap().to_vec(); k[4 + 5 * SIZE + 0x100] = 7; t.set("kartParam.bin", k); put(&mut t, &BTreeMap::new()); assert!(own(&t, &g).is_empty()); assert_eq!(t.get("kartParam.bin").unwrap()[4 + 5 * SIZE + 0x100], 7); assert!(t.get("kartCameraParam.bin").is_none());
    }
}
