//! Racing inside the studio's window: who drives what, on which track, and what a controller's buttons do.
use std::path::PathBuf;
use std::time::Instant;

use egui::{Color32, Key, RichText, Sense, Stroke, StrokeKind, Ui, vec2};
use glam::Vec3;
use mkw_formats::{archive::Archive, bmg::Bmg, kmp::{Kmp, set_f32, set_vec}};
use mkw_models::tpl;
use windows::Win32::UI::Input::XboxController::{XINPUT_GAMEPAD, XINPUT_STATE, XInputGetState};

use crate::dist::{self, Dist, Entry};
use crate::drive::{BUTTONS, State};
use crate::jobs::{Job, finished};
use crate::play::{CHARACTERS, VEHICLES, Way};
use crate::theme::{icon as ic, *};
use crate::{App, Page};

type Res<T> = Result<T, String>;
/// The file a changed track is raced from. It gets no picture in the library.
pub const TESTED: &str = "Live track.szs";
#[derive(Clone, PartialEq)]
pub enum From { /** The track that is open in the editor, unsaved changes included. */ Open, Entry(Entry) }
#[derive(Clone, PartialEq)]
pub struct Race { pub from: From, pub name: String, /** Starts here instead of on the line. */ pub at: Option<(Vec3, f32)>, pub laps: u8, pub way: Way, /** What the game gets of the ghost, for the ways that need one. */ pub ghost: Vec<u8> }
/// What is known of the race that's going on.
#[derive(Default)]
pub struct Hud { /** The countdown has begun. */ pub begun: bool, told: bool, pub time: f32, pub place: u8, pub of: usize, pub lap: u16, pub speed: f32, pub at: Vec3, pub yaw: f32, moved: Option<Instant>, /** Asked for the race again inside the running game. */ pub again: Option<Instant>, /** The old race is still there. */ old: bool, /** The page was just come back to: a held trigger shouldn't end the pause. */ pub back: Option<Instant> }
impl Hud {
    pub fn take(&mut self, s: &State) {
        let Some(r) = s.racers.first().filter(|_| s.race) else { self.moved = None; self.old = false; return }; if self.old { if s.time > -3.95 { return; } self.old = false; } let gone = s.time - self.time; if gone == 0. { return; }
        let at = Vec3::from(r.at); if gone > 0. && gone < 0.5 { let v = (at - self.at) / gone; if v.length() < 30_000. { self.speed += (v.length() / 60. - self.speed) * 0.4; if v.with_y(0.).length() > 300. { self.yaw = v.x.atan2(v.z); } } }
        if self.time != 0. || self.begun { self.moved = Some(Instant::now()); } (self.time, self.at, self.place, self.of, self.lap) = (s.time, at, r.place, s.racers.len(), r.lap); if s.time > -3.95 { self.begun = true; if s.time < 1. { self.again = None; } }
    }
    /// The race's clock runs: neither paused nor in a menu, and not over yet.
    pub fn driving(&self, laps: u8) -> bool { self.back.is_none_or(|t| t.elapsed().as_millis() > 500) && self.moved.is_some_and(|t| t.elapsed().as_millis() < 250) && self.begun && (laps == 0 || self.lap <= laps as u16) }
    /// Says once that the race doesn't come.
    pub fn late(&mut self, since: f32) -> bool { let l = !self.begun && !self.told && since > 45.; self.told |= l; l }
}
/// The game's buttons for a controller's. `gas`: the triggers drive, as in newer racing games, but only while racing.
pub fn mapped(g: &XINPUT_GAMEPAD, gas: bool) -> ([u8; 2], [f32; 2]) {
    let mut on = [0u8; 2]; let mut press = |n: &str| { let b = BUTTONS.iter().find(|b| b.0 == n).unwrap(); on[b.1] |= b.2; }; let (l, r) = (g.bLeftTrigger > 60, g.bRightTrigger > 60);
    let list = if gas { [(0x1000, "R"), (0x2000, "L"), (0x4000, "X"), (0x8000, "X"), (0x100, "L"), (0x200, "R")] } else { [(0x1000, "A"), (0x2000, "B"), (0x4000, "X"), (0x8000, "Y"), (0x100, "L"), (0x200, "R")] };
    for (bit, n) in list.into_iter().chain([(0x10, "Start"), (1, "Up"), (2, "Down"), (4, "Left"), (8, "Right")]) { if g.wButtons.0 & bit > 0 { press(n); } }
    if l { press(if gas { "B" } else { "L" }); } if r { press(if gas { "A" } else { "R" }); }
    // still around the middle, and all the way at the edge without having to push hard
    (on, [g.sThumbLX, g.sThumbLY].map(|v| { let v = v as f32 / 32767.; ((v.abs() - 0.16) / 0.78).clamp(0., 1.) * v.signum() }))
}
/// The first Xbox controller that is plugged in.
#[derive(Default)]
pub struct Pads { rest: Vec<u32>, searched: Option<Instant>, slot: Option<u32>, looked: Option<Instant>, was: u16, /** What went down just now. */ pub now: u16, /** For the self-test. */ pub fake: Option<XINPUT_GAMEPAD> }
impl Pads {
    pub fn here(&self) -> bool { self.slot.is_some() || self.fake.is_some() }
    pub fn read(&mut self) -> Option<XINPUT_GAMEPAD> {
        if self.fake.is_some() { return self.fake; } let get = |k: u32| { let mut s = XINPUT_STATE::default(); (unsafe { XInputGetState(k, &mut s) } == 0).then_some(s.Gamepad) };
        if let Some(k) = self.slot { let g = get(k); if g.is_none() { self.slot = None; } return g; }
        // asking for controllers that aren't there is slow
        if self.looked.is_some_and(|t| t.elapsed().as_secs() < 2) { return None; } self.looked = Some(Instant::now()); (0..4).find_map(|k| get(k).inspect(|_| self.slot = Some(k)))
    }
    /// The controllers after the first, for further players at the same screen.
    pub fn more(&mut self, n: usize) -> Vec<XINPUT_GAMEPAD> {
        let get = |k: u32| { let mut s = XINPUT_STATE::default(); (unsafe { XInputGetState(k, &mut s) } == 0).then_some(s.Gamepad) };
        if self.rest.len() < n && self.searched.is_none_or(|t| t.elapsed().as_secs() >= 2) { self.searched = Some(Instant::now()); self.rest = (0..4).filter(|k| Some(*k) != self.slot && get(*k).is_some()).collect(); }
        let l: Vec<_> = self.rest.iter().take(n).map_while(|k| get(*k)).collect(); if l.len() < self.rest.len().min(n) { self.rest.clear(); } l
    }
    /// Notes the buttons that went down since the last time.
    pub fn note(&mut self, g: Option<XINPUT_GAMEPAD>) { let b = g.map_or(0, |g| g.wButtons.0); self.now = b & !self.was; self.was = b; }
}
const ICONS: [&str; 24] = ["mario", "baby_peach", "waluigi", "koopa", "baby_daisy", "karon", "baby_mario", "luigi", "kinopio", "donky", "yoshi", "wario", "baby_luigi", "kinopico", "noko", "daisy", "peach", "catherine", "didy", "teresa", "koopa_jr", "hone_koopa", "funky", "roseta"];
/// Pictures and names of who can drive and in what, as the open distribution has them.
pub struct Cast { mark: String, faces: Vec<Option<egui::ColorImage>>, names: Vec<String> }
fn cast(set: &crate::settings::Settings, d: Option<&Dist>, had: &str) -> Res<Option<Cast>> {
    let at = |a: &str| crate::files::source(set, d, a).0; let (pics, words) = (at("Scene/UI/MenuSingle.szs"), at(&format!("Scene/UI/MenuSingle_{}.szs", dist::tongue(&set.files())))); let own = |i: usize| { let end = dist::word_key("", name_id(i)); d.and_then(|d| d.words.iter().find(|w| w.0.split('@').next().unwrap().ends_with(&end) && dist::word_of(w.0).is_some_and(|x| x.2.is_none_or(|t| t == dist::tongue(&set.files())))).map(|w| w.1)) };
    let mark = format!("{}{}{:?}", dist::stamp(&pics), dist::stamp(&words), (0..60).map(own).collect::<Vec<_>>()); if mark == had { return Ok(None); }
    let open = |p: &PathBuf| Archive::parse(&std::fs::read(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string()); let a = open(&pics)?; let w = open(&words).ok().and_then(|a| a.entries.iter().filter(|e| e.path.ends_with(".bmg")).filter_map(|e| Bmg::parse(e.data.as_ref()?).ok()).find(|b| b.get(name_id(0)).is_some()));
    let find = |n: String| a.entries.iter().find(|e| e.path.rsplit('/').next() == Some(&n)).and_then(|e| tpl::get(e.data.as_ref()?, 0).ok()).map(|i| egui::ColorImage::from_rgba_unmultiplied([i.w as usize, i.h as usize], &i.rgba));
    let faces = (0..60).map(|i| find(if i < 24 { format!("tt_{}_64x64.tpl", ICONS[i]) } else { format!("st_{}.tpl", crate::actors::car(i - 24)) })).collect();
    let names = (0..60).map(|i| { let (id, plain) = (name_id(i), if i < 24 { CHARACTERS[i].0 } else { VEHICLES[i - 24] }); own(i).map(String::as_str).or(w.as_ref().and_then(|w| w.get(id))).map(mkw_formats::bmg::plain).map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty()).unwrap_or(plain.into()) }).collect();
    Ok(Some(Cast { mark, faces, names }))
}
#[derive(Default)]
pub struct Garage { mark: String, pub faces: Vec<Option<egui::TextureHandle>>, pub names: Vec<String>, job: Option<Job<Res<Option<Cast>>>>, looked: Option<Instant> }
impl Garage {
    fn name(&self, i: usize) -> &str { self.names.get(i).map_or(if i < 24 { CHARACTERS[i].0 } else { VEHICLES[i - 24] }, |s| s) }
    /// One to click: its picture, and its name when there is room.
    fn card(&self, ui: &mut Ui, i: usize, on: bool, size: egui::Vec2) -> bool {
        let q = p(); let (r, resp) = ui.allocate_exact_size(size, Sense::click()); let named = size.y > 60.; ui.painter().rect_filled(r, 8., if resp.hovered() || on { q.raised } else { q.back }); if on { ui.painter().rect_stroke(r, 8., Stroke::new(2.5, q.accent), StrokeKind::Inside); }
        let pic = if named { egui::Rect::from_min_max(r.min, r.max - vec2(0., 18.)) } else { r }.shrink(4.);
        match self.faces.get(i).and_then(|f| f.as_ref()) { Some(t) => { let s = t.resolution_vec2(); let k = (pic.width() / s.x).min(pic.height() / s.y); ui.painter().image(t.id(), egui::Rect::from_center_size(pic.center(), s * k), egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)), Color32::WHITE); } None => { ui.painter().text(pic.center(), egui::Align2::CENTER_CENTER, self.name(i).chars().next().unwrap_or('?'), bold(18.), q.dim); } }
        if named { let mut job = egui::text::LayoutJob::simple_singleline(self.name(i).into(), body(12.), if on { q.text } else { q.dim }); job.wrap = egui::text::TextWrapping::truncate_at_width(size.x - 8.); let g = ui.painter().layout_job(job); ui.painter().galley(egui::pos2(r.center().x - g.size().x / 2., r.max.y - 19.), g, q.text); }
        resp.on_hover_text(self.name(i)).clicked()
    }
}
/// The vehicle of the same make that this character fits in. The game crashes on a wrong pair.
pub fn fit(o: &mut crate::play::Options) { let w = CHARACTERS[o.character as usize].1; if o.vehicle % 3 != w { o.vehicle = o.vehicle / 3 * 3 + w; } }
impl App {
    fn look_at_cast(&mut self, ctx: &egui::Context) {
        if let Some(r) = finished(&mut self.garage.job) && let Ok(Some(c)) = r { let g = &mut self.garage; g.mark = c.mark; g.names = c.names; g.faces = c.faces.into_iter().enumerate().map(|(i, f)| f.map(|f| ctx.load_texture(format!("cast{i}"), f, egui::TextureOptions::LINEAR))).collect(); }
        if self.garage.job.is_some() || self.garage.looked.is_some_and(|t| t.elapsed().as_secs() < 3) || !self.set.game_ok() { return; } self.garage.looked = Some(Instant::now());
        let (set, d, had) = (self.set.clone(), self.cups.open.as_ref().map(|o| o.1.clone()), self.garage.mark.clone()); self.garage.job = Some(Job::start(ctx, "", move || cast(&set, d.as_ref(), &had)));
    }
    /// Who drives and in what, as pictures to click. `wide` is the room there is.
    pub fn cast_picker(&mut self, ui: &mut Ui, room: f32) {
        self.look_at_cast(ui.ctx()); let o = &mut self.set.play; let g = &self.garage; let old = o.clone(); let big = room > 500.; let gap = 6.; ui.spacing_mut().item_spacing = vec2(gap, gap);
        let across = |n: usize, high: f32| vec2(((room - gap * (n - 1) as f32) / n as f32).floor(), high);
        // three rows, light to heavy
        let s = across(8, if big { 84. } else { 38. }); for w in 0..3 { if big { ui.label(dim(["Light", "Medium", "Heavy"][w as usize])); } ui.horizontal(|ui| for i in (0..24).filter(|i| CHARACTERS[*i].1 == w) { if g.card(ui, i, o.character == i as u32, s) { o.character = i as u32; } }); }
        fit(o); ui.add_space(6.); let w = CHARACTERS[o.character as usize].1; let s = across(6, if big { 84. } else { 38. });
        for (k, n) in ["Karts", "Bikes"].iter().enumerate() { if big { ui.label(dim(*n)); } ui.horizontal(|ui| for m in 0..6 { let v = (k as u32 * 6 + m) * 3 + w; if g.card(ui, 24 + v as usize, o.vehicle == v, s) { o.vehicle = v; } }); }
        if *o != old { _ = self.set.save(); }
    }
    pub fn driver_line(&self) -> String { let o = &self.set.play; format!("{}, {}", self.garage.name(o.character as usize), self.garage.name(24 + o.vehicle as usize)) }
    /// The driver and vehicle as two pictures. True when clicked.
    pub fn driver_cards(&mut self, ui: &mut Ui) -> bool { self.look_at_cast(ui.ctx()); let o = &self.set.play; let g = &self.garage; let s = vec2(((ui.available_width() - 6.) / 2.).floor(), 78.); ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.; let a = g.card(ui, o.character as usize, false, s); g.card(ui, 24 + o.vehicle as usize, false, s) || a }).inner }
    /// A controller goes through the cast too: left and right the character, the shoulder buttons the vehicle.
    pub fn cast_pad(&mut self, b: u16) {
        let o = &mut self.set.play; let old = o.clone(); let l: Vec<u32> = (0..3).flat_map(|w| (0..24u32).filter(move |i| CHARACTERS[*i as usize].1 == w)).collect(); let at = l.iter().position(|c| *c == o.character).unwrap_or(0); let by = |bit: u16| (b & bit > 0) as usize;
        o.character = l[(at + by(8) + 23 * by(4) + 8 * by(2) + 16 * by(1)) % 24]; o.vehicle = (o.vehicle + 3 * (by(0x200) + 11 * by(0x100)) as u32) % 36; fit(o); if *o != old { _ = self.set.save(); }
    }
    /// Where a race from the camera would start.
    pub fn camera_start(&self) -> Option<(Vec3, f32)> { let e = if self.panes[self.active].proj == crate::view::Proj::Persp { self.active } else { 0 }; let v = &self.panes[e]; self.below(v.pos + v.forward() * 700.).map(|a| (a + Vec3::Y * 100., v.yaw)) }
    /// Races in the studio's own window.
    pub fn race_live(&mut self, ctx: &egui::Context, from: From, at: Option<(Vec3, f32)>) {
        let name = match &from { From::Open => { let Some(c) = &self.course else { return self.say(ctx, "Open a track first") }; c.name.clone() } From::Entry(e) => e.name.clone() };
        self.page = Page::Live; self.ghosts.game = false; self.live.race = Some(Race { from, name, at, laps: 0, way: Way::Race, ghost: vec![] }); self.live.trip = None; self.live_start(ctx);
    }
    /// The track as the game gets it, written down when it isn't the file as it is.
    pub fn race_entry(&mut self) -> Res<Entry> {
        let auto = if self.set.play.slot == 8 { dist::AUTO } else { self.set.play.slot as u8 }; let r = self.live.race.as_mut().ok_or("No race was asked for.")?;
        let (raw, mut e) = match &r.from { From::Open => { let c = self.course.as_ref().ok_or("The track isn't open any more.")?; (c.bytes(), Entry { name: r.name.clone(), slot: auto, ..Default::default() }) } From::Entry(e) => (std::fs::read(&e.file).map_err(|x| format!("Couldn't read the track: {x}"))?, e.clone()) };
        let mut a = Archive::parse(&raw).map_err(|e| e.to_string())?; let mut k = Kmp::parse(a.get("course.kmp").ok_or("This isn't a track.")?).map_err(|e| e.to_string())?; let own = k.rows(b"STGI").first().map_or(3, |r| r[0]).clamp(1, 127); r.laps = if e.laps > 0 { e.laps } else { own };
        if r.from == From::Open || r.at.is_some() {
            if let Some((p, yaw)) = r.at && let Some(s) = k.rows_mut(b"KTPT").first_mut() { set_vec(s, 0, p.into()); set_vec(s, 12, [0.; 3]); set_f32(s, 16, yaw.to_degrees()); } a.set("course.kmp", k.write());
            e.file = std::path::absolute(crate::settings::crash_file().with_file_name("Live game")).unwrap_or_default().join(TESTED); std::fs::create_dir_all(e.file.parent().unwrap()).map_err(|e| e.to_string())?; crate::vfs::write_safely(&e.file, &a.write())?;
        } Ok(e)
    }
    /// The same race from the start, without starting the game anew when it can do so itself.
    pub fn race_again(&mut self, ctx: &egui::Context) { self.ghosts.kept = false; let l = &mut self.live; let Some(r) = &l.race else { return }; let to = match r.way { Way::Race => 0x20, Way::Watch => 0x33, _ => 0x1F }; let ok = l.hud.begun && l.drive.as_mut().is_some_and(|d| d.go(to)); if ok { l.hud = Hud { again: Some(Instant::now()), old: true, ..Default::default() }; } else { self.live_start(ctx); } }
    /// The tracks that can be raced on.
    pub fn race_list(&mut self, ui: &mut Ui) {
        let q = p(); let ctx = ui.ctx().clone(); let mut go: Option<(From, Option<(Vec3, f32)>)> = None; let find = &mut self.live.find; ui.add(egui::TextEdit::singleline(find).hint_text("Find a track").desired_width(f32::INFINITY)); let want = find.to_lowercase(); let fits = |n: &str| want.is_empty() || n.to_lowercase().contains(&want);
        let now = self.live.race.as_ref().map(|r| (r.from.clone(), r.name.clone(), r.at.is_some())); let is = |f: &From| now.as_ref().is_some_and(|n| n.0 == *f && !n.2);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if let Some(c) = &self.course && want.is_empty() { head(ui, "Open in the editor"); if item(ui, ic::FLAG_CHECKERED, q.accent, &c.name, "F7", is(&From::Open)).clicked() { go = Some((From::Open, None)); } if item(ui, ic::MAP_PIN, q.accent, "From where the camera is", "", now.as_ref().is_some_and(|n| n.0 == From::Open && n.2)).clicked() { match self.camera_start() { Some(a) => go = Some((From::Open, Some(a))), None => self.toast_later = Some("There's no ground under the camera to start on".into()) } } }
            let mut left = 0; if let Some((_, d)) = &self.cups.open { let l: Vec<&Entry> = d.cups.iter().flat_map(|c| &c.tracks).filter(|e| fits(&e.name)).collect(); if !l.is_empty() { head(ui, &d.name); left += l.len().saturating_sub(200); for (i, e) in l.into_iter().take(200).enumerate() { ui.push_id(("d", i), |ui| { let f = From::Entry(e.clone()); if item(ui, ic::TROPHY, q.accent, &e.name, "", is(&f)).clicked() { go = Some((f, None)); } }); } } }
            let l: Vec<_> = self.lib.all.iter().filter(|t| fits(&t.name)).collect(); if !l.is_empty() { head(ui, "Your library"); left += l.len().saturating_sub(200); for (i, t) in l.into_iter().take(200).enumerate() { ui.push_id(("l", i), |ui| { let f = From::Entry(Entry { file: t.path.clone(), name: t.name.clone(), by: t.by.clone(), slot: t.slot.unwrap_or(dist::AUTO), ..Default::default() }); if item(ui, ic::BOOKS, q.accent, &t.name, "", is(&f)).clicked() { go = Some((f, None)); } }); } }
            if left > 0 { note(ui, format!("{left} more. Type a name to find them.")); }
        });
        if let Some(s) = self.toast_later.take() { self.say(&ctx, s); } if let Some((f, a)) = go { self.race_live(&ctx, f, a); }
    }
    /// The page before the race, and over a running one when something else is wanted: who, what, and the rules.
    pub fn garage_page(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone(); let q = p(); let running = self.live.drive.is_some();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let room = ui.available_width().min(980.); let side = (ui.available_width() - room) / 2.; ui.horizontal(|ui| { ui.add_space(side.max(0.)); ui.vertical(|ui| { ui.set_width(room);
                ui.label(RichText::new("Who's driving?").font(black(24.))); self.cast_picker(ui, room); ui.add_space(8.);
                ui.horizontal(|ui| { ui.vertical(|ui| { ui.set_width(330.); self.race_rules(ui); }); ui.add_space(24.); ui.vertical(|ui| {
                    let (what, name) = match &self.live.race { Some(r) => (Some((r.from.clone(), r.at)), r.name.clone()), None => (self.course.is_some().then_some((From::Open, None)), self.course.as_ref().map(|c| c.name.clone()).unwrap_or_default()) };
                    ui.label(RichText::new(self.driver_line()).font(bold(17.))); if what.is_some() { ui.label(dim(format!("on {name}"))); } ui.add_space(6.);
                    let b = |t: String, c: Color32, w: Color32| egui::Button::new(RichText::new(t).font(bold(17.)).color(w)).fill(c).min_size(vec2(230., 46.)).corner_radius(10);
                    let pad = self.live.pads.now; if let Some((f, a)) = what && (ui.add(b(format!("{}  Race", ic::FLAG_CHECKERED), q.go, Color32::from_rgb(6, 32, 16))).clicked() || pad & 0x1000 > 0) { self.live.garage = false; self.race_live(&ctx, f, a); }
                    let trial = match &self.live.race { Some(r) if r.at.is_none() => Some(r.from.clone()), None if self.course.is_some() => Some(From::Open), _ => None }; if let Some(f) = trial && ui.add(b(format!("{}  Time trial", ic::TIMER), q.raised, q.text)).on_hover_text("Alone, with three mushrooms. The run is kept as a ghost when you finish").clicked() { self.live.garage = false; self.time_trial(&ctx, f); }
                    if running { if ui.add(b("Back to the game".into(), q.raised, q.text)).clicked() || pad & 0x2000 > 0 { self.live.garage = false; } } else if ui.add(b(format!("{}  Look through the menus", ic::MONITOR_PLAY), q.raised, q.text)).clicked() { self.live.race = None; self.live.garage = false; self.live_start(&ctx); }
                    ui.add_space(6.); note(ui, if self.live.pads.here() { "On the controller: the cross picks the character, the shoulder buttons the vehicle, A starts." } else { "Plug in an Xbox controller, or drive with the keys." });
                }); });
            }); });
        });
    }
    pub fn race_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let Some(r) = self.live.race.clone() else { return }; let h = &self.live.hud; head(ui, &r.name);
        if h.begun { value(ui, "Place", format!("{} of {}", h.place, h.of)); value(ui, "Lap", if h.lap > r.laps as u16 { "Finished".into() } else { format!("{} of {}", h.lap.max(1), r.laps) }); let t = h.time.max(0.); value(ui, "Time", format!("{}:{:06.3}", t as u32 / 60, t % 60.)); value(ui, "Speed", format!("{:.0}", h.speed)); } else { note(ui, "The race is loading"); }
        let (at, yaw, begun) = (h.at, h.yaw, h.begun); ui.add_space(4.);
        if wide(ui, &format!("{}  Race again", ic::ARROW_COUNTER_CLOCKWISE)).on_hover_text("The View button on the controller does this too").clicked() { self.race_again(ctx); }
        if wide(ui, &format!("{}  Start with my changes   F5", ic::ARROWS_CLOCKWISE)).on_hover_text("Starts the game again with everything as it is in the editor now").clicked() { self.live_start(ctx); }
        if begun && wide(ui, &format!("{}  Always start here", ic::MAP_PIN)).on_hover_text("Races begin at the place you're at now, without opponents, to try one corner over and over").clicked() { if let Some(r) = &mut self.live.race { r.at = Some((at + Vec3::Y * 60., yaw)); } self.live_start(ctx); }
        if matches!(r.way, Way::Trial | Way::Against) { note(ui, if self.ghosts.kept { "Your run is kept: see Ghosts." } else { "Finish, and your run is kept as a ghost." }); }
        if r.at.is_some() && wide(ui, &format!("{}  Start on the line again", ic::FLAG_CHECKERED)).clicked() { if let Some(r) = &mut self.live.race { r.at = None; } self.live_start(ctx); }
        if begun && r.from == From::Open && wide(ui, &format!("{}  Show this place in the editor", ic::CROSSHAIR)).clicked() { self.page = Page::Track; self.focus(at, 2500.); }
    }
    /// Keys for the live race, on every page.
    pub fn race_keys(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, Key::F7)) { if self.course.is_some() { match self.camera_start() { Some(a) => self.race_live(ctx, From::Open, Some(a)), None => self.say(ctx, "There's no ground under the camera to start on") } } }
        else if ctx.input(|i| i.key_pressed(Key::F7)) { self.race_live(ctx, From::Open, None); }
        let full = self.live.full; if self.page == Page::Live && ctx.input(|i| i.key_pressed(Key::F11)) { self.live.full = !full; } if full && (self.page != Page::Live || self.live.drive.is_none() && self.live.job_idle() || ctx.input(|i| i.key_pressed(Key::Escape))) { self.live.full = false; }
        if self.live.full != self.live.was_full { self.live.was_full = self.live.full; ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.live.full)); }
    }
}
/// The number of the message with a name: characters, karts, bikes.
fn name_id(i: usize) -> u32 { i as u32 + if i < 24 { 9000 } else if i < 42 { 9100 - 24 } else { 9132 - 24 } }
#[cfg(test)]
mod tests {
    use super::*; use windows::Win32::UI::Input::XboxController::XINPUT_GAMEPAD_BUTTON_FLAGS;
    fn pad(b: u16, l: u8, r: u8, x: i16) -> XINPUT_GAMEPAD { XINPUT_GAMEPAD { wButtons: XINPUT_GAMEPAD_BUTTON_FLAGS(b), bLeftTrigger: l, bRightTrigger: r, sThumbLX: x, ..Default::default() } }
    fn of(l: &[&str]) -> [u8; 2] { let mut o = [0; 2]; for n in l { let b = BUTTONS.iter().find(|b| b.0 == *n).unwrap(); o[b.1] |= b.2; } o }
    #[test] fn buttons_reach_the_game() {
        assert_eq!(mapped(&pad(0x1000, 0, 0, 0), false).0, of(&["A"])); assert_eq!(mapped(&pad(0x1000, 0, 255, 0), false).0, of(&["A", "R"])); assert_eq!(mapped(&pad(0x1000, 0, 255, 0), true).0, of(&["A", "R"])); assert_eq!(mapped(&pad(0, 255, 0, 0), true).0, of(&["B"])); assert_eq!(mapped(&pad(0x11, 0, 0, 0), true).0, of(&["Start", "Up"]));
        assert_eq!(mapped(&pad(0, 0, 0, 3000), false).1[0], 0.); assert_eq!(mapped(&pad(0, 0, 0, 32767), false).1[0], 1.); assert_eq!(mapped(&pad(0, 0, 0, -32768), false).1[0], -1.);
    }
    #[test] fn names_are_found() { assert_eq!([0, 23, 24, 41, 42, 59].map(name_id), [9000, 9023, 9100, 9117, 9150, 9167]); }
    #[test] fn everyone_has_a_vehicle_that_fits() { for c in 0..24 { for v in 0..36 { let mut o = crate::play::Options { character: c, vehicle: v, ..Default::default() }; fit(&mut o); assert_eq!(o.vehicle % 3, CHARACTERS[c as usize].1); assert_eq!(o.vehicle / 3, v / 3); } } }
}
