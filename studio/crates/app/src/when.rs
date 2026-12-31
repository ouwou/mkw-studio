//! When objects appear, and the settings a track brings along for itself: cannons, place display, own copies of the game's tables.
use egui::{DragValue, RichText, Ui, vec2};
use mkw_formats::cond::{self, CLASSES, READY, Situation, When, WHO};
use mkw_formats::kmp::get_u16;
use mkw_formats::lex::{CANNONS, Cannon, Lex, Place};

use crate::course::{Course, Pick};
use crate::theme::{icon as ic, *};
use crate::{App, vfs};

pub const LEX: &str = "course.lex";
const KINDS: [&str; 8] = ["Always", "A question", "Engine class", "By lot", "All of these", "Any of these", "Races and who drives", "Battles and races"];
fn kind(w: Option<&When>) -> usize { match w { None => 0, Some(When::Ready(_) | When::Other(_)) => 1, Some(When::Class(_)) => 2, Some(When::Lot(_)) => 3, Some(When::All(_)) => 4, Some(When::Any(_)) => 5, Some(When::Race(_)) => 6, Some(When::Battle(_)) => 7 } }
fn fresh(k: usize, old: Option<&When>) -> Option<When> {
    let part = old.filter(|w| w.number().is_some()).cloned().unwrap_or(When::Ready(0x101B));
    Some(match k { 0 => return None, 1 => When::Ready(0x101B), 2 => When::Class(8), 3 => When::Lot(1), 4 => When::All(vec![part]), 5 => When::Any(vec![part]), 6 => When::Race([0x3FFF; 2]), _ => When::Battle([0x3FFF; 4]) })
}
/// Bits to tick. `wide` for those with longer names.
fn bits(ui: &mut Ui, v: &mut u32, names: &[(u32, String)]) {
    ui.horizontal_wrapped(|ui| for (b, n) in names { let mut on = *v & b != 0; if ui.checkbox(&mut on, n).changed() { *v ^= b; } });
}
fn who(ui: &mut Ui, name: &str, v: &mut u16) {
    egui::CollapsingHeader::new(format!("{name}: {}", if *v & 0x3FFF == 0x3FFF { "always" } else if *v & 0x3FFF == 0 { "never" } else { "some" })).id_salt(name).show(ui, |ui| {
        ui.horizontal(|ui| { if ui.button("All").clicked() { *v |= 0x3FFF; } if ui.button("None").clicked() { *v &= !0x3FFF; } if ui.button("Offline").clicked() { *v = *v & !0x3FFF | 15; } if ui.button("Online").clicked() { *v = *v & !0x3FFF | 0x3FF0; } });
        let mut x = *v as u32; bits(ui, &mut x, &WHO.iter().take(15).map(|w| (w.0 as u32, format!("{}{}", w.1[..1].to_uppercase(), &w.1[1..]))).collect::<Vec<_>>()); *v = x as u16;
    });
}
/// The controls for one condition. `whole`: it may be made of several.
fn edit(ui: &mut Ui, id: egui::Id, w: &mut Option<When>, whole: bool) {
    let k = kind(w.as_ref()); let mut to = k;
    egui::ComboBox::from_id_salt(id.with("kind")).width(ui.available_width()).selected_text(KINDS[k]).show_ui(ui, |ui| for (i, n) in KINDS.iter().enumerate() { if whole || (1..4).contains(&i) { ui.selectable_value(&mut to, i, *n); } });
    if to != k { *w = fresh(to, w.as_ref()); }
    match w {
        None => {}
        Some(When::Ready(n) | When::Other(n)) => {
            let now = READY.iter().find(|x| x.0 == *n).map_or(format!("Unknown (0x{n:X})"), |x| x.1.into()); let mut to = *n;
            egui::ComboBox::from_id_salt(id.with("ask")).width(ui.available_width()).height(420.).selected_text(now).show_ui(ui, |ui| for (k, name) in READY { ui.selectable_value(&mut to, k, name); }); if to != *n { *w = Some(When::Ready(to)); }
        }
        Some(When::Class(b)) => { let mut x = *b as u32; bits(ui, &mut x, &CLASSES.map(|c| (c.0 as u32, c.1.to_string()))); *b = x as u8; }
        Some(When::Lot(b)) => { note(ui, "Before each race the game draws one of eight courses of events. Tick those in which it appears: objects with the same ticks come together, and others can take their place."); let mut x = *b as u32; bits(ui, &mut x, &std::array::from_fn::<_, 8, _>(|i| (1u32 << i, (i + 1).to_string()))); *b = x as u8; }
        Some(When::All(l) | When::Any(l)) => {
            let mut gone = None;
            for (i, w) in l.iter_mut().enumerate() { ui.separator(); let mut x = Some(w.clone()); edit(ui, id.with(i), &mut x, false); if let Some(x) = x { *w = x; } if ui.button(format!("{}  Take out", ic::X)).clicked() { gone = Some(i); } }
            if let Some(i) = gone { l.remove(i); } ui.add_space(4.); if l.len() < 8 && ui.button(format!("{}  Another", ic::PLUS)).on_hover_text("Eight fit into one condition").clicked() { l.push(When::Ready(0x1004)); }
        }
        Some(When::Race(m)) => for (n, v) in ["Versus races", "Item rain"].into_iter().zip(m) { who(ui, n, v); },
        Some(When::Battle(m)) => for (n, v) in ["Balloon battles", "Coin battles", "Versus races", "Item rain"].into_iter().zip(m) { who(ui, n, v); },
    }
}
pub fn lex(c: &Course) -> Result<Lex, String> { c.doc.files.get(LEX).map_or(Ok(Lex::default()), Lex::parse) }
pub fn put_lex(c: &mut Course, x: &Lex) { let f = std::sync::Arc::make_mut(&mut c.doc.files); if x.parts.is_empty() { f.remove(LEX); } else { f.set(LEX, x.write()); } }
/// Sets the condition of objects by their rows and answers with their places afterwards.
pub fn set(c: &mut Course, rows: &[usize], w: Option<&When>, plain: Option<bool>) -> Result<Vec<usize>, String> {
    let l = c.doc.kmp.rows_mut(b"GOBJ"); let mut at = rows.to_vec();
    for i in 0..at.len() { let n = l.len(); let was = at[i]; let now = cond::write(l, was, w)?; if l.len() < n { let gone = was - now; for x in &mut at { if gone > 0 && *x > now { *x -= 1; } } at[i] = now; } if let Some(p) = plain && w.is_some() { cond::set_in_plain(&mut l[at[i]], p); } } Ok(at)
}
/// The game's own tables a track can bring its own copy of: file, name, what for.
pub const TABLES: [(&str, &str, &str); 12] = [
    ("ItemSlot.bin", "Chances of items", "Which items boxes give, by place."),
    ("ObjFlow.bin", "What objects do", "Which model, sound, size and behaviour belongs to each kind of object."),
    ("GeoHitTableKart.bin", "Objects against karts", "What an object does to a kart that touches it."), ("GeoHitTableKartObj.bin", "Karts against objects", "What becomes of an object when a kart touches it."),
    ("GeoHitTableItem.bin", "Objects against items", "What an object does to an item that hits it."), ("GeoHitTableItemObj.bin", "Items against objects", "What becomes of an object when an item hits it."),
    ("kartAISpdParam.bin", "Speed of computer drivers", "How fast they are, by course, engine and difficulty."),
    ("kartAIActionParam.bin", "Skills of computer drivers", "How often they boost at the start, drift, do tricks and wheelies."),
    ("kartParam.bin", "Vehicles", "Speed, weight and handling of every vehicle."), ("driverParam.bin", "Characters", "What each character adds to its vehicle."),
    ("minigame.kmg", "Battles", "Times, points and coins of battles."), ("kartCameraParam.bin", "Camera", "Where the camera flies behind you."),
];
impl App {
    /// The condition of the chosen objects.
    pub fn when_ui(&mut self, ui: &mut Ui, sel: &[Pick]) {
        let Some(c) = self.course.as_ref() else { return }; let l = c.doc.kmp.rows(b"GOBJ"); let Some(r) = l.get(sel[0].row) else { return }; if cond::is_question(r) { return; }
        head(ui, "Appears when"); let old = cond::read(l, sel[0].row); let was = cond::in_plain(r); let (mut w, mut plain) = (old.clone(), was);
        edit(ui, egui::Id::unique("when"), &mut w, true);
        if let Some(w) = &w { note(ui, w.text()); switch(ui, "Also in the plain game", &mut plain); note(ui, "Conditions work in races and distributions of this studio and in LE-CODE mods. The plain game can't read them: there the switch decides."); }
        if (w != old || plain != was) && self.course.is_some() {
            let rows: Vec<usize> = sel.iter().map(|p| p.row).collect(); let key = "when".to_string(); let now = ui.input(|i| i.time);
            let c = self.course.as_mut().unwrap(); if self.editing.as_ref().is_none_or(|e| e.0 != key) { c.mark("change when it appears"); } self.editing = Some((key, now));
            match set(c, &rows, w.as_ref(), Some(plain)) { Ok(at) => for (p, i) in self.sel.iter_mut().zip(at) { p.row = i; }, Err(e) => self.say(&ui.ctx().clone(), e) }
        }
    }
    /// Which objects the views show: those of one race, or all.
    pub fn as_in_race(&mut self, ui: &mut Ui) {
        let any = self.course.as_ref().is_some_and(|c| c.doc.kmp.rows(b"GOBJ").iter().any(|r| get_u16(r, cond::FLAGS) & 7 != 7 || get_u16(r, cond::FLAGS) >> 12 == 1)); if !any && self.seen.is_none() { return; }
        let mut on = self.seen.is_some(); switch(ui, "Only what one race shows", &mut on); if on != self.seen.is_some() { self.seen = on.then(Situation::default); }
        let Some(s) = &mut self.seen else { return };
        let num = |ui: &mut Ui, n: &str, v: &mut u8, r: std::ops::RangeInclusive<u8>| row(ui, n, |ui| { ui.add_sized(vec2(90., 26.), DragValue::new(v).range(r).speed(0.05)); });
        num(ui, "Players here", &mut s.here, 1..=4); let mut k = s.lot + 1; num(ui, "Drawn by lot", &mut k, 1..=8); s.lot = k - 1; num(ui, "Racers", &mut s.racers, 1..=24);
        row(ui, "Engine", |ui| { egui::ComboBox::from_id_salt("race class").selected_text(CLASSES.iter().find(|c| c.0 == s.class).map_or("", |c| c.1)).show_ui(ui, |ui| for (b, n) in CLASSES.iter().take(6) { ui.selectable_value(&mut s.class, *b, *n); }); });
        ui.horizontal_wrapped(|ui| { ui.checkbox(&mut s.trial, "Time trial"); ui.checkbox(&mut s.online, "Online"); ui.checkbox(&mut s.rain, "Item rain"); let mut b = s.battle > 0; if ui.checkbox(&mut b, "Battle").changed() { s.battle = b as u8; } });
    }
    pub fn seen_row(&self, i: usize) -> bool { let Some(c) = &self.course else { return true }; let l = c.doc.kmp.rows(b"GOBJ"); l.get(i).is_some_and(|r| !cond::is_question(r)) && self.seen.is_none_or(|s| s.shows(l, i)) }
    /// More settings of the whole track, below those of its race data.
    pub fn own_rules(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let Some(c) = &self.course else { return }; let old = match lex(c) { Ok(x) => x, Err(e) => { note(ui, format!("Its course.lex can't be read: {e}")); return; } }; let mut x = old.clone();
        head(ui, "Cannons"); note(ui, "How each kind of cannon throws. A cannon target picks its kind by number; the first three are the game's own.");
        let own = x.cannons(); let mut l = if own.is_empty() { CANNONS.to_vec() } else { own.clone() }; let mut gone = None;
        for (i, k) in l.iter_mut().enumerate() {
            egui::CollapsingHeader::new(format!("{i}.  {}", if i < 3 { ["Straight", "Curved", "Curved, slow"][i] } else { "Own kind" })).id_salt(("cannon", i)).show(ui, |ui| {
                let num = |ui: &mut Ui, n: &str, tip: &str, v: &mut f32| row(ui, n, |ui| { ui.add_sized(vec2(90., 26.), DragValue::new(v).speed(5.).max_decimals(1)).on_hover_text(tip); });
                num(ui, "Speed", "How fast you fly. A kart at full speed does about 85", &mut k.speed); num(ui, "Height", "How high the arc rises in the middle of the way", &mut k.height); num(ui, "Slows down", "How far before the target flying gets slower", &mut k.slows);
                let mut slow = k.end >= 0.; switch(ui, "Lands at another speed", &mut slow); if slow != (k.end >= 0.) { k.end = if slow { 45. } else { -1. }; } if slow { num(ui, "Speed at the end", "The speed at the target", &mut k.end); }
                if i > 2 && ui.button(format!("{}  Delete", ic::TRASH)).clicked() { gone = Some(i); }
            });
        }
        if let Some(i) = gone { l.remove(i); }
        ui.horizontal(|ui| { if ui.button(format!("{}  Another kind", ic::PLUS)).clicked() { l.push(Cannon { speed: 500., height: 2000., slows: 6000., end: -1. }); } if !own.is_empty() && ui.button("Back to the game's").clicked() { l = CANNONS.to_vec(); } });
        if l != CANNONS || !own.is_empty() && l != own { x.set_cannons(&l); } if l == CANNONS && own != CANNONS.to_vec() { x.set_cannons(&[]); }
        head(ui, "The number of your place"); note(ui, "Where it's hidden, for parts of a track where places can't be told. The first rule that fits counts; without one it's shown. Read by LE-CODE.");
        let mut p = x.places(); let had = p.clone(); let mut gone = None;
        for (i, r) in p.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Checkpoints"); let mut a = r.from as i32 + 1; let mut b = r.to as i32 + 1; if ui.add(DragValue::new(&mut a).range(1..=256)).changed() { r.from = (a - 1) as u8; } ui.label("to"); if ui.add(DragValue::new(&mut b).range(1..=256)).changed() { r.to = (b - 1) as u8; }
                ui.checkbox(&mut r.show, "shown"); ui.checkbox(&mut r.offline, "offline"); ui.checkbox(&mut r.online, "online");
                let mut lap = r.lap as i32; ui.label("lap"); if ui.add(DragValue::new(&mut lap).range(-9..=99).custom_formatter(|v, _| match v as i32 { 99 => "every".into(), 0 => "start".into(), -1 => "last".into(), v if v < 0 => format!("{} before the last", -v - 1), v => v.to_string() }).custom_parser(|s| if s == "every" { Some(99.) } else { s.parse().ok() })).changed() { r.lap = lap as i8; }
                if ui.button(ic::TRASH).clicked() { gone = Some(i); }
            });
        }
        if let Some(i) = gone { p.remove(i); } if ui.button(format!("{}  Another rule", ic::PLUS)).clicked() { p.push(Place { offline: true, online: true, lap: 99, from: 0, to: 0, show: false }); } if p != had { x.set_places(&p); }
        head(ui, "Online"); let mut early = x.early(); switch(ui, "Items before the start are fine", &mut early); if early != x.early() { x.set_early(early); }
        let mut far = x.reach(); let was = far; row(ui, "Item range", |ui| for (v, a) in far.iter_mut().zip(["X ", "Y ", "Z "]) { ui.add(DragValue::new(v).range(1.0..=64.0).speed(0.01).prefix(a)).on_hover_text("Online, items further than 131,072 from the middle land in the wrong place. 2 doubles that and halves how exactly they are placed"); }); if far != was { x.set_reach(far); }
        let known: [&[u8; 4]; 3] = [b"SET1", b"CANN", b"HIPT"]; let more: Vec<String> = x.parts.iter().filter(|p| !known.contains(&&p.0)).map(|p| String::from_utf8_lossy(&p.0).into_owned()).collect(); if !more.is_empty() { note(ui, format!("It also has settings the studio keeps as they are: {}.", more.join(", "))); }
        if x != old { let now = ui.input(|i| i.time); let key = "lex".to_string(); let c = self.course.as_mut().unwrap(); if self.editing.as_ref().is_none_or(|e| e.0 != key) { c.mark("change the track's own rules"); } self.editing = Some((key, now)); put_lex(c, &x); }
        ui.add_space(8.); if wide(ui, &format!("{}  Items, vehicles, battles and camera of this track", ic::SLIDERS)).on_hover_text("Its own chances of items, its own driving and more, instead of the game's").clicked() { self.rules.track = true; self.page = crate::Page::Rules; }
        head(ui, "Own copies of the game's tables"); note(ui, "Numbers the game uses everywhere, brought along for this track alone. They work in races and distributions of this studio.");
        for (f, n, tip) in TABLES {
            let have = self.course.as_ref().is_some_and(|c| c.doc.files.get(f).is_some());
            ui.horizontal(|ui| {
                ui.label(RichText::new(n).font(if have { bold(14.) } else { body(14.) })).on_hover_text(format!("{tip}\n{f}"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if have && ui.button(ic::TRASH).on_hover_text("Use the game's again").clicked() { let c = self.course.as_mut().unwrap(); c.mark(format!("drop {f}")); std::sync::Arc::make_mut(&mut c.doc.files).remove(f); }
                    if ui.button(ic::EXPORT).on_hover_text("Save it as a file").clicked() && let Some(p) = rfd::FileDialog::new().set_file_name(f).save_file() { let own = self.course.as_ref().and_then(|c| c.doc.files.get(f).map(<[u8]>::to_vec)); let b = own.map_or_else(|| common(&self.set.files().join("Race/Common.szs"), f), Ok); let r = b.and_then(|b| vfs::write_safely(&p, &b)); self.say(ctx, r.map_or_else(|e| e, |()| format!("Saved {}", p.display()))); }
                    if ui.button(ic::DOWNLOAD_SIMPLE).on_hover_text("Bring in a changed one from a file").clicked() && let Some(p) = rfd::FileDialog::new().pick_file() { let r = self.own_table(f, &p); self.say(ctx, r.map_or_else(|e| e, |()| format!("The track has its own {f} now"))); }
                });
            });
        }
    }
    /// Gives the track its own copy of one of the game's tables.
    pub fn own_table(&mut self, f: &str, from: &std::path::Path) -> Result<(), String> { let b = std::fs::read(from).map_err(|e| e.to_string())?; let g = common(&self.set.files().join("Race/Common.szs"), f)?; fits(f, &b, &g)?; let c = self.course.as_mut().ok_or("No track is open.")?; c.mark(format!("own {f}")); std::sync::Arc::make_mut(&mut c.doc.files).set(f, b); Ok(()) }
}
/// The game trusts these files blindly, so one of another shape would crash it.
pub fn fits(f: &str, b: &[u8], game: &[u8]) -> Result<(), String> { if b.len() < game.len() || !f.starts_with("ObjFlow") && b.len() != game.len() { return Err(format!("This doesn't look like a {f}: it has {} bytes instead of {}.", b.len(), game.len())); } Ok(()) }
/// A file of the game's that every race shares.
pub fn common(at: &std::path::Path, f: &str) -> Result<Vec<u8>, String> { let b = std::fs::read(at).map_err(|e| format!("Couldn't read {}: {e}", at.display()))?; mkw_formats::archive::Archive::parse(&b)?.get(f).map(<[u8]>::to_vec).ok_or_else(|| format!("The game has no {f}.")) }
