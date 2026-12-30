//! Effects and voices on the Sound page: hear every sound of the game and swap it for another.
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, LazyLock};

use egui::{Sense, Ui, vec2};
use mkw_audio::Sound;
use mkw_formats::brsar::{Brsar, Effect, Id, Kind, VALUES};

use crate::files::CODES;
use crate::jobs::{Job, finished};
use crate::play::CHARACTERS;
use crate::theme::{icon as ic, *};
use crate::{App, Page};

pub struct Fx { pub name: String, pub group: usize, pub plays: Vec<(Id, f32)>, pub raw: String, pub own: Effect }
pub type Values = BTreeMap<String, BTreeMap<String, f32>>;
#[derive(Default)]
pub struct Effects {
    pub on: bool, load: Option<Job<Result<(Brsar, Vec<Fx>), String>>>, pub ar: Option<Arc<Brsar>>, pub all: Vec<Fx>,
    users: BTreeMap<Id, Vec<usize>>, find: String, group: usize, pub sel: Option<usize>, bad: Option<String>,
    was: Option<(usize, String, usize)>, list: Vec<usize>,
}
pub const GROUPS: [&str; 7] = ["All", "Items", "Vehicles", "Objects and enemies", "Courses", "Race and menus", "Voices"];
const COURSES: [(&str, &str); 38] = [("LGC", "Luigi Circuit"), ("MMC", "Moo Moo Meadows"), ("KNK", "Mushroom Gorge"), ("FCT", "Toad's Factory"), ("MRC", "Mario Circuit"), ("SHP", "Coconut Mall"), ("BDX", "DK Summit"), ("TRK", "Wario's Gold Mine"), ("WTR", "Koopa Cape"), ("DSC", "Daisy Circuit"), ("SBK", "Dry Dry Ruins"), ("VLC", "Grumble Volcano"), ("TGE", "Moonview Highway"), ("TRE", "Maple Treeway"), ("KPC", "Bowser's Castle"), ("RBW", "Rainbow Road"), ("BRK", "Block Plaza"), ("VNC", "Delfino Pier"), ("SKT", "Funky Stadium"), ("RYS", "Thwomp Desert"), ("CSN", "Chain Chomp Wheel"),
    ("GBH", "GBA Shy Guy Beach"), ("GBK", "GBA Bowser Castle 3"), ("SFO", "SNES Ghost Valley 2"), ("SFM", "SNES Mario Circuit 3"), ("64S", "N64 Sherbet Land"), ("64M", "N64 Mario Raceway"), ("64D", "N64 DK's Jungle Parkway"), ("64K", "N64 Bowser's Castle"), ("GCP", "GCN Peach Beach"), ("GCM", "GCN Mario Circuit"), ("GCW", "GCN Waluigi Stadium"), ("GCD", "GCN DK Mountain"), ("DSY", "DS Yoshi Falls"), ("DSS", "DS Desert Hills"), ("DSM", "DS Delfino Square"), ("DSP", "DS Peach Gardens"), ("BRM", "Mission arena")];
/// What a character shouts about.
const VOICE: [(&str, &str); 38] = [("NPC_ATK", "hits someone"), ("ATK", "hits someone"), ("DSH", "boost"), ("JP_ACT", "trick"), ("JP_S", "small jump"), ("JP_M", "medium jump"), ("JP_L", "big jump"), ("LND_S", "soft landing"), ("LND_L", "hard landing"), ("WLE_FAIL", "wheelie goes wrong"), ("WLE", "wheelie"), ("OVTAK", "overtakes"), ("DMG_SPN", "spins out"), ("DMG_FRE", "frozen"), ("DMG_S", "hurt a little"), ("DMG_M", "hurt"), ("DMG_L", "hurt badly"), ("FAL_W", "falls into water"), ("FAL", "falls"), ("RET_W", "back on the track, wet"), ("RET", "back on the track"), ("ITM_PUT", "drops an item"), ("ITM_TRW", "throws an item"), ("ITM_SCES", "an item hits"), ("ITM_PWUP", "power-up"), ("CAN", "flies out of a cannon"), ("GOL_TA_TOP", "new record"), ("GOL_TA_GOD", "good time"), ("GOL_TA_BAD", "bad time"), ("GOL_TOP", "wins"), ("GOL_GOD", "good place"), ("GOL_BAD", "bad place"), ("STRM", "slipstream"), ("STR_FAIL", "start boost goes wrong"), ("SELECT_CHAR", "chosen in the menu"), ("SELECT_KART", "vehicle chosen"), ("SELECT_TEAM_BLUE", "chosen, blue team"), ("SELECT_TEAM_RED", "chosen, red team")];
static WORDS: LazyLock<BTreeMap<&str, &str>> = LazyLock::new(|| include_str!("../data/sounds.txt").lines().filter_map(|l| l.split_once('=')).collect());

fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }
/// The longest known runs of words first; what's unknown stays as it is.
fn words(raw: &str) -> String {
    let p: Vec<&str> = raw.split('_').filter(|x| !x.is_empty()).collect();
    let (mut out, mut i) = (vec![], 0);
    while i < p.len() {
        if let Some((n, w)) = (1..=(p.len() - i).min(5)).rev().find_map(|n| WORDS.get(p[i..i + n].join("_").as_str()).map(|w| (n, *w))) { out.push(w.to_owned()); i += n; continue; }
        // a number stuck to a known word
        let base = p[i].trim_end_matches(|c: char| c.is_ascii_digit());
        out.push(match WORDS.get(base) { Some(w) if base.len() < p[i].len() && !base.is_empty() => format!("{w} {}", &p[i][base.len()..]), _ => p[i].to_lowercase() });
        i += 1;
    }
    out.join(" ")
}
/// The group and the plain name of a sound; none for the empty ones.
fn plain(n: &str) -> Option<(usize, String)> {
    if n.contains("DUMMY") || n.ends_with("_NONE") { return None; }
    if let Some(r) = n.strip_prefix("VO_TITLE_") { return Some((6, format!("Title screen: {}", r.replace('_', " ")))); }
    if let Some(r) = n.strip_prefix("VO_") {
        let (who, mut r) = r.split_once('_')?;
        let low = who.to_lowercase();
        let mut name = CODES.iter().position(|c| *c == low).map(|i| CHARACTERS[i].0.to_owned());
        if name.is_none() && let [s @ (b'M' | b'F'), k] = who.as_bytes() { let (size, rest) = r.split_once('_')?; r = rest; name = Some(format!("{} Mii {}, voice {}", match size { "L" => "Light", "H" => "Heavy", _ => "Medium" }, if *s == b'M' { "man" } else { "woman" }, *k as char)); }
        let (cpu, r) = r.strip_prefix("NPC_").map_or((false, r), |r| (true, r));
        let (end, r) = r.strip_suffix("_END").map_or((false, r), |r| (true, r));
        let base = r.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('_');
        let digits = r[base.len()..].trim_matches('_').trim_start_matches('0');
        let what = VOICE.iter().find(|v| v.0 == base).map_or_else(|| words(base), |v| v.1.into());
        return Some((6, format!("{}: {what}{}{}", name.unwrap_or_else(|| who.into()), if cpu { ", as an opponent" } else { "" }, if end { ", last version".into() } else if digits.is_empty() || digits == "1" { String::new() } else { format!(", version {digits}") })));
    }
    let r = n.strip_prefix("SE_").unwrap_or(n);
    let (kind, rest) = r.split_once('_').unwrap_or((r, ""));
    Some(match kind {
        "ITM" => (1, capital(&words(rest))),
        "VCL" => (2, capital(&words(rest))),
        "CC" => (3, capital(&words(rest))),
        "CN" | "CR" | "CB" | "CM" => { let (c, w) = rest.split_once('_').unwrap_or((rest, "")); (4, format!("{}: {}", COURSES.iter().find(|x| x.0 == c).map_or(c, |x| x.1), words(w))) }
        "O" | "SEQ" => (5, format!("Menu tune: {}", words(rest.trim_start_matches("O_")))),
        "UI" | "RSLT" => (5, format!("{}: {}", if kind == "UI" { "Menu" } else { "Results" }, words(rest))),
        "JUGEM" => (5, capital(&words(r))),
        _ => (5, capital(&words(rest))),
    })
}
pub fn read(p: &Path) -> Result<(Brsar, Vec<Fx>), String> {
    let b = Brsar::parse(std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?)?;
    let mut all: Vec<Fx> = b.effects.clone().into_iter().filter(|e| e.kind != Kind::Song && !e.plays.is_empty()).filter_map(|e| { let (group, name) = plain(&e.name)?; Some(Fx { group, name, plays: e.plays.clone(), raw: e.name.clone(), own: e }) }).collect();
    all.sort_by(|a, b| (a.group, &a.name).cmp(&(b.group, &b.name)));
    Ok((b, all))
}
pub fn key(id: Id) -> String { format!("{}/{}", id.0, id.1) }
/// Puts every chosen sound into the game's archive. Longer ones are stored less finely, and only cut when that isn't enough.
pub fn apply(b: Vec<u8>, swaps: &BTreeMap<String, std::path::PathBuf>, values: &Values) -> Result<Vec<u8>, String> {
    let mut a = Brsar::parse(b)?;
    let mut have = BTreeMap::<&Path, Sound>::new();
    for (k, p) in swaps {
        let Some(id) = k.split_once('/').and_then(|(f, w)| Some((f.parse().ok()?, w.parse().ok()?))) else { continue };
        if !have.contains_key(p.as_path()) { have.insert(p, Sound::open(p)?); }
        let (rate, data) = fit(&a, id, &have[p.as_path()])?;
        a.replace(id, rate, &data)?;
    }
    let l = std::mem::take(&mut a.effects); for e in &l { for (k, x) in values.get(&e.name).into_iter().flatten() { a.set_value(e, k, *x)?; } }
    Ok(a.data)
}
/// The sounds of the archive that play one of the game's songs.
pub fn songs_of<'a>(a: &'a Brsar, file: &str) -> Vec<&'a Effect> { a.effects.iter().filter(|e| e.kind == Kind::Song && e.file.rsplit('/').next().is_some_and(|f| f.eq_ignore_ascii_case(file))).collect() }
/// Keeps a new number, or forgets it when it's the game's own.
pub fn keep(d: &mut Values, a: &Brsar, e: &Effect, key: &str, x: Option<f32>) { let own = a.value(e, key); let m = d.entry(e.name.clone()).or_default(); match x.filter(|x| own.is_some_and(|o| (o - x).abs() > 1e-4)) { Some(x) => { m.insert(key.into(), x); } None => { m.remove(key); } } if m.is_empty() { d.remove(&e.name); } }
/// Sliders for how sounds are played. True when something changed that should be saved.
pub fn value_rows(ui: &mut Ui, a: &Brsar, l: &[&Effect], only: &[&str], d: &mut Values) -> bool {
    let mut save = false; let Some(e) = l.first() else { return false };
    for v in VALUES.iter().filter(|v| only.is_empty() || only.contains(&v.key)) { let Some(own) = a.value(e, v.key) else { continue }; let now = d.get(&e.name).and_then(|m| m.get(v.key)).copied(); let mut x = now.unwrap_or(own);
        ui.horizontal(|ui| { let r = ui.scope(|ui| { ui.set_width((ui.available_width() - 40.).clamp(100., 520.)); slide(ui, v.name, &mut x, v.lo..=v.hi, if v.key == "pitch" { "x" } else { "#" }) }).inner.on_hover_text(v.help); if v.key != "pitch" { x = x.round(); } if r.changed() { for e in l { keep(d, a, e, v.key, Some(x)); } } save |= r.drag_stopped() || r.lost_focus() || r.changed() && !r.dragged(); if now.is_some() && ui.small_button(ic::ARROW_COUNTER_CLOCKWISE).on_hover_text(format!("Back to the game's own, {own}")).clicked() { for e in l { keep(d, a, e, v.key, None); } save = true; } });
    } save
}
/// The sound as it will be in the game: short enough for the place, and as loud as the original.
pub fn fit(a: &Brsar, id: Id, s: &Sound) -> Result<(u32, Vec<[i16; 2]>), String> {
    let (_, old) = a.decode(id)?;
    let room = a.fits(id)?;
    let rate = (s.rate.min(32000) as f64).min(room as f64 / s.seconds() as f64).max(8000.) as u32;
    let mut data = s.at_rate(rate).data;
    data.truncate(room);
    let power = |d: &[[i16; 2]]| { let l: Vec<f64> = d.chunks(400).map(|c| c.iter().map(|x| (x[0] as f64).powi(2) + (x[1] as f64).powi(2)).sum::<f64>() / c.len() as f64).collect(); let top = l.iter().copied().fold(0., f64::max); let loud: Vec<f64> = l.into_iter().filter(|v| *v > top / 30.).collect(); (loud.iter().sum::<f64>() / loud.len().max(1) as f64).sqrt() };
    let peak = data.iter().flatten().map(|x| x.unsigned_abs()).max().unwrap_or(1).max(1) as f64;
    let k = (power(&old) / power(&data).max(1.)).min(32000. / peak);
    for x in data.iter_mut().flatten() { *x = (*x as f64 * k) as i16; }
    Ok((rate, data))
}

impl App {
    pub fn load_effects(&mut self, ctx: &egui::Context) {
        if self.effects.ar.is_some() || self.effects.load.is_some() || self.effects.bad.is_some() { return; }
        let p = self.set.files().join("sound/revo_kart.brsar");
        self.effects.load = Some(Job::start(ctx, "Reading the sounds", move || read(&p)));
    }
    pub fn poll_effects(&mut self) {
        if let Some(r) = finished(&mut self.effects.load) { match r {
            Ok((a, all)) => { let e = &mut self.effects; e.users.clear(); for (i, f) in all.iter().enumerate() { for p in &f.plays { e.users.entry(p.0).or_default().push(i); } } e.all = all; e.ar = Some(Arc::new(a)); e.was = None; }
            Err(e) => self.effects.bad = Some(e),
        } }
    }
    /// One recording as you'll hear it in the open distribution, or the game's own.
    fn recording(&self, id: Id, original: bool) -> Result<Sound, String> {
        let a = self.effects.ar.as_ref().ok_or("The sounds aren't read yet")?;
        if !original && let Some(p) = self.cups.open.as_ref().and_then(|o| o.1.effects.get(&key(id))) { let (rate, data) = fit(a, id, &Sound::open(p)?)?; return Ok(Sound { rate, loop_start: a.wave(id)?.loops.map(|_| 0), data }); }
        let (w, data) = a.decode(id)?;
        Ok(Sound { rate: w.rate, loop_start: w.loops, data })
    }
    /// Plays it as fast as the game does.
    pub fn hear_effect(&mut self, id: Id, speed: f32, original: bool) {
        let r = self.recording(id, original).map(|s| Arc::new(Sound { rate: ((s.rate as f32 * speed) as u32).clamp(2000, 96000), ..s }));
        self.effects.bad = r.and_then(|s| { self.sounds.now = None; let o = s.outline(500); self.sounds.now = Some((Path::new("effect").join(key(id)), s, o)); self.start_sound(0); Ok(()) }).err();
    }
    pub fn effects_list(&mut self, ui: &mut Ui) {
        let q = p();
        let ctx = ui.ctx().clone();
        self.load_effects(&ctx);
        let e = &mut self.effects;
        ui.add(egui::TextEdit::singleline(&mut e.find).hint_text(format!("{}  Find a sound", ic::MAGNIFYING_GLASS)).desired_width(f32::INFINITY));
        ui.add_space(4.);
        let swaps = self.cups.open.as_ref().map(|o| &o.1.effects);
        ui.horizontal_wrapped(|ui| { for (i, n) in GROUPS.iter().enumerate() { if ui.selectable_label(e.group == i, *n).clicked() { e.group = i; } } if self.cups.open.as_ref().is_some_and(|o| !o.1.effects.is_empty() || !o.1.sound_values.is_empty()) && ui.selectable_label(e.group == 7, "Changed").clicked() { e.group = 7; } });
        ui.add_space(4.);
        if e.load.is_some() { ui.spinner(); }
        let values = self.cups.open.as_ref().map(|o| &o.1.sound_values); let changed = |f: &Fx| swaps.is_some_and(|s| f.plays.iter().any(|p| s.contains_key(&key(p.0)))) || values.is_some_and(|v| v.contains_key(&f.raw));
        let now = Some((e.group, e.find.clone(), swaps.map_or(0, |s| s.len()) + values.map_or(0, |v| v.len())));
        if e.was != now {
            e.was = now;
            let f = e.find.to_lowercase();
            e.list = (0..e.all.len()).filter(|i| { let x = &e.all[*i]; (e.group == 0 || x.group == e.group || e.group == 7 && changed(x)) && (x.name.to_lowercase().contains(&f) || x.raw.to_lowercase().contains(&f)) }).collect();
        }
        note(ui, format!("{} sounds", e.list.len()));
        let mut go = None;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 30., e.list.len(), |ui, rows| for k in rows {
            let i = e.list[k];
            let f = &e.all[i];
            let c = changed(f);
            if item(ui, if e.sel == Some(i) && self.sounds.speaker.playing() { ic::SPEAKER_HIGH } else { ic::WAVEFORM }, if c { q.accent } else { q.dim }, &f.name, if c { "changed" } else { "" }, e.sel == Some(i)).clicked() { go = Some((i, f.plays[0])); }
        });
        if let Some((i, (id, speed))) = go { self.effects.sel = Some(i); self.hear_effect(id, speed, false); }
    }
    pub fn effect_view(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p();
        title(ui, "Effects and voices");
        if let Some(b) = &self.effects.bad { ui.colored_label(q.bad, b); }
        let Some(f) = self.effects.sel.and_then(|i| self.effects.all.get(i)) else { note(ui, "Pick a sound on the left to hear it."); if more(ui, "How sounds are stored") { self.guide("Sound effects and voices"); } return };
        let Some(a) = self.effects.ar.clone() else { return };
        ui.add_space(12.);
        ui.label(egui::RichText::new(&f.name).font(black(26.)));
        let (mut plays, raw) = (f.plays.clone(), f.raw.clone());
        if let Some(x) = self.cups.open.as_ref().and_then(|o| o.1.sound_values.get(&raw)?.get("pitch")) { plays.iter_mut().for_each(|p| p.1 = *x); }
        note(ui, if plays.len() == 1 { "Made from one recording.".into() } else { format!("Made from {} recordings that the game picks from, mixes, or plays after each other.", plays.len()) });
        let (mut hear, mut swap, mut done) = (None, None, None);
        let has = self.cups.open.is_some();
        for (n, (id, speed)) in plays.iter().enumerate() {
            let Ok(w) = a.wave(*id) else { continue };
            let own = self.cups.open.as_ref().and_then(|o| o.1.effects.get(&key(*id))).cloned();
            let now = self.sounds.now.clone().filter(|s| s.0 == Path::new("effect").join(key(*id)));
            ui.add_space(10.);
            egui::Frame::new().fill(q.panel).corner_radius(12).inner_margin(14).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if ui.button(egui::RichText::new(ic::PLAY).font(body(17.))).on_hover_text("Hear it").clicked() { hear = Some((*id, *speed, false)); }
                    ui.label(egui::RichText::new(if plays.len() > 1 { format!("Recording {}", n + 1) } else { "The recording".into() }).font(bold(15.)));
                    ui.label(dim(format!("{:.2} seconds{}", w.samples as f32 / w.rate as f32 / speed, if w.loops.is_some() { ", repeats" } else { "" })));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if has && ui.button(format!("{}  Replace...", ic::SWAP)).on_hover_text("Pick any sound file. The game's own files stay as they are").clicked() { swap = Some(*id); }
                        if ui.button(ic::EXPORT).on_hover_text("Save the original as a file, to change it in another program").clicked() && let Some(to) = crate::film::ask_sound(&format!("{raw} {}", n + 1)) { done = Some(a.decode(*id).and_then(|(w, d)| crate::film::save_sound(&Sound { rate: w.rate, loop_start: w.loops, data: d }, &to)).map_or_else(|e| e, |()| "Saved".into())); }
                    });
                });
                if let Some((_, s, line)) = &now {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 70.), Sense::hover());
                    let k = self.sounds.speaker.at() as f32 / s.data.len().max(1) as f32;
                    let w = r.width() / line.len().max(1) as f32;
                    for (i, v) in line.iter().enumerate() { let h = (v * r.height() / 2.).max(1.); let x = r.left() + i as f32 * w; ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(x, r.center().y - h), egui::pos2(x + (w - 0.6).max(0.6), r.center().y + h)), 0., if i as f32 / line.len() as f32 <= k { q.accent } else { q.dim.gamma_multiply(0.55) }); }
                }
                if let Some(o) = &own {
                    ui.horizontal(|ui| {
                        ui.label(format!("Replaced by {}", crate::library::label(o)));
                        if ui.button("Hear the original").clicked() { hear = Some((*id, *speed, true)); }
                        if ui.button("Use the original again").clicked() && let Some((file, d)) = &mut self.cups.open { d.effects.remove(&key(*id)); done = Some(d.save(file).map_or_else(|e| e, |()| "The original is back".into())); }
                    });
                }
                let others: Vec<&str> = self.effects.users.get(id).into_iter().flatten().filter(|i| Some(**i) != self.effects.sel).map(|i| self.effects.all[*i].name.as_str()).collect();
                if !others.is_empty() { note(ui, format!("Also used by: {}{}", others.iter().take(6).copied().collect::<Vec<_>>().join("; "), if others.len() > 6 { format!(" and {} more", others.len() - 6) } else { String::new() })); }
            });
        }
        ui.add_space(12.);
        if has {
            note(ui, "A replacement gets the loudness of the original. One that is longer is stored less finely; what still doesn't fit is cut off.");
            let on: usize = plays.iter().filter(|p| self.cups.open.as_ref().is_some_and(|o| o.1.effects.contains_key(&key(p.0)))).count();
            if plays.len() > 1 && wide(ui, &format!("{}  Replace all {} recordings...", ic::SWAP, plays.len())).clicked() { swap = Some((u32::MAX, 0)); }
            if on > 0 { note(ui, "Press Play on the Distributions page to hear it in the game."); }
        } else { note(ui, "Replacements belong to a distribution."); if wide(ui, "Open a distribution").clicked() { self.page = Page::Cups; } }
        if let Some((file, d)) = &mut self.cups.open && let Some(f) = self.effects.sel.and_then(|i| self.effects.all.get(i)) { ui.add_space(8.); head(ui, "How it's played"); if value_rows(ui, &a, &[&f.own], &[], &mut d.sound_values) && let Err(e) = d.save(file) { done = Some(e); } }
        egui::CollapsingHeader::new("Advanced").show(ui, |ui| { value(ui, "The game's name", &raw); for (id, s) in &plays { value(ui, "File and recording", format!("{} / {}, speed {s:.2}", id.0, id.1)); } });
        if let Some(id) = swap && let Some(f) = rfd::FileDialog::new().add_filter("Sound", &["wav", "mp3", "ogg", "flac", "m4a", "brstm"]).pick_file() {
            done = Some(match Sound::open(&f) {
                Ok(s) => {
                    let ids: Vec<Id> = if id.0 == u32::MAX { plays.iter().map(|p| p.0).collect() } else { vec![id] };
                    let cut = ids.iter().filter(|i| a.fits(**i).is_ok_and(|n| s.seconds() * 8000. > n as f32)).count();
                    let (file, d) = self.cups.open.as_mut().unwrap();
                    for i in &ids { d.effects.insert(key(*i), f.clone()); }
                    let r = d.save(file).map_or_else(|e| e, |()| if cut > 0 { "Replaced. It's too long for its place, so the end is cut off".into() } else { "Replaced".into() });
                    hear = Some((ids[0], plays.iter().find(|p| p.0 == ids[0]).map_or(1., |p| p.1), false));
                    r
                }
                Err(e) => e,
            });
        }
        if let Some((id, s, o)) = hear { self.hear_effect(id, s, o); }
        if let Some(s) = done { self.say(ctx, s); }
    }
}
#[cfg(test)]
mod tests {
    use super::plain;
    #[test]
    fn names_read_well() {
        for (raw, want) in [("VO_YS_NPC_DMG_L2", "Yoshi: hurt badly, as an opponent, version 2"), ("SE_ITM_KAME_R_MOVE", "Red shell flying"), ("SE_CN_KPC_KOOPA_LAUGH", "Bowser's Castle: Bowser laughs"), ("VO_M1_L_WLE", "Light Mii man, voice 1: wheelie"), ("SE_VCL_SLIP_ICE", "Tyres sliding on ice")] { assert_eq!(plain(raw).unwrap().1, want); }
        assert!(plain("SE_DUMMY").is_none());
    }
}
