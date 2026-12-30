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
pub struct Base { pub battle: Vec<u8>, pub camera: Vec<u8>, pub karts: Vec<u8>, pub people: Vec<u8>, pub slots: Vec<Vec<Vec<u8>>> }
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
pub struct Rules { pub base: Option<Result<Base, String>>, pub tab: usize, vehicle: usize, person: usize, who: usize, battle: usize, camera: usize }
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
        let go = || -> Result<Base, String> { let a = Archive::parse(&std::fs::read(self.set.files().join("Race/Common.szs")).map_err(|e| e.to_string())?)?; let g = |n: &str| a.get(n).map(<[u8]>::to_vec).ok_or(format!("{n} is missing")); Ok(Base { battle: g("minigame.kmg")?, camera: g("kartCameraParam.bin")?, karts: g("kartParam.bin")?, people: g("driverParam.bin")?, slots: slots(&g("ItemSlot.bin")?).ok_or("ItemSlot.bin is damaged")? }) };
        self.rules.base = Some(go());
    }
    pub fn rules_page(&mut self, ui: &mut Ui) {
        let q = p();
        let ctx = ui.ctx().clone();
        if self.cups.open.is_none() { self.look_for_dists(); }
        self.load_rules();
        let Some((file, d)) = &mut self.cups.open else {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(p().back)).show(ui, |ui| { ui.add_space(80.); ui.vertical_centered(|ui| { title(ui, "Rules belong to a distribution"); if ui.button("Go to Distributions").clicked() { self.page = Page::Cups; } }); });
            return;
        };
        let r = &mut self.rules;
        let b = match r.base.as_ref().unwrap() { Ok(b) => b, Err(e) => { ui.colored_label(q.bad, e); return; } };
        let before = d.rules.clone();
        egui::Panel::left("rules").default_size(290.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
            ui.horizontal(|ui| for (i, n) in ["Items", "Vehicles", "Characters", "Battles", "Camera"].iter().enumerate() { if ui.selectable_label(r.tab == i, *n).clicked() { r.tab = i; } });
            ui.add_space(8.);
            let mut all = d.rules.get("all").copied().unwrap_or(1.);
            if slide(ui, "Everyone's speed", &mut all, 0.5..=1.5, "x").on_hover_text("Makes every vehicle faster or slower. 1.45 feels like 200cc").changed() { if (all - 1.).abs() < 0.005 { d.rules.remove("all"); } else { d.rules.insert("all".into(), all); } }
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
            } else if r.tab == 4 {
                for i in 0..9 { if i % 3 == 0 { head(ui, WHEN[i / 3]); } let own = d.rules.keys().filter_map(|k| k.strip_prefix("k/")?.parse::<usize>().ok()).any(|o| o / 64 == i); if item(ui, ic::VIDEO_CAMERA, if own { q.accent } else { q.dim }, &format!("{} vehicles", SIZES[i % 3]), if own { "changed" } else { "" }, r.camera == i).clicked() { r.camera = i; } }
                ui.add_space(8.);
                if d.rules.keys().any(|k| k.starts_with("k/")) && wide(ui, &format!("{}  The game's own camera", ic::ARROW_COUNTER_CLOCKWISE)).clicked() { d.rules.retain(|k, _| !k.starts_with("k/")); }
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
            let val = |d: &crate::dist::Dist, i: usize, x: usize| d.rules.get(&format!("i/{t}/{i}/{x}")).copied().unwrap_or(b.slots[t][i][x] as f32);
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
        } else if r.tab == 4 {
            let own = |o: usize| float_at(&b.camera, o); let set = |d: &mut crate::dist::Dist, o: usize, v: f32| { let k = format!("k/{o}"); if (v - own(o)).abs() < 0.05 { d.rules.remove(&k); } else { d.rules.insert(k, v); } }; let now = |d: &crate::dist::Dist, o: usize| d.rules.get(&format!("k/{o}")).copied().unwrap_or(own(o));
            title(ui, &format!("Camera, {} vehicles in {}", SIZES[r.camera % 3].to_lowercase(), WHEN[r.camera / 3].to_lowercase())); note(ui, "Where the camera flies behind you."); ui.add_space(8.);
            head(ui, "Everywhere at once"); ui.scope(|ui| { ui.set_max_width(520.); for (f, n) in [(1, "All distances"), (0, "All view angles")] { let mut k = now(d, f * 4) / own(f * 4); if slide(ui, n, &mut k, 0.5..=if f == 1 { 3. } else { 1.6 }, "x").on_hover_text("For every vehicle, mode and screen").changed() { for o in (0..576).step_by(16) { set(d, o + f * 4, own(o + f * 4) * k); if f == 1 { set(d, o + 8, own(o + 8) * k.sqrt()); } } } } });
            for (v, n) in VIEWS.iter().enumerate() { ui.add_space(10.); head(ui, n); for (f, (n, tip, low, high)) in CAMERA.iter().enumerate() { let o = r.camera * 64 + v * 16 + f * 4; let mut x = now(d, o); let was = own(o); ui.horizontal(|ui| { ui.scope(|ui| { ui.set_width(520.); if slide(ui, n, &mut x, *low..=*high, "").on_hover_text(format!("{tip}. The game's own value is {was}")).changed() { set(d, o, x); } }); if (x - was).abs() > 0.05 && tool(ui, ic::ARROW_COUNTER_CLOCKWISE, false, "Back to the game's own value").clicked() { set(d, o, was); } }); } }
        } else if r.tab == 3 {
            let set = |d: &mut crate::dist::Dist, o: usize, v: f32| { let k = format!("b/{o}"); if v == i16_at(&b.battle, o) { d.rules.remove(&k); } else { d.rules.insert(k, v); } };
            let now = |d: &crate::dist::Dist, o: usize| d.rules.get(&format!("b/{o}")).copied().unwrap_or(i16_at(&b.battle, o));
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
        if d.rules != before { self.rules_dirty = true; }
        if self.rules_dirty && !ctx.input(|i| i.pointer.any_down()) { self.rules_dirty = false; if let Err(e) = d.save(file) { self.say(&ctx, e); } }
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
}
