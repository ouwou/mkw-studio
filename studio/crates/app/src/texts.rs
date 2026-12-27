//! The Text page: every message of the game, changed per distribution.
use std::collections::BTreeMap;

use egui::{Sense, Ui, vec2};
use mkw_formats::{archive::Archive, bmg::{Bmg, plain}};

use crate::dist::word_key;
use crate::jobs::{Job, finished};
use crate::theme::{icon as ic, *};
use crate::{App, Page};

pub struct Line { pub file: String, pub id: u32, pub text: String, pub low: String }
#[derive(Default)]
pub struct Texts { pub all: Vec<Line>, load: Option<Job<Result<Vec<Line>, String>>>, find: String, group: usize, pub sel: Option<usize>, was: (usize, String), hits: Vec<usize>, edit: Option<(usize, String)>, pub want: Option<(String, u32)> }
const GROUPS: [(&str, &str, &str); 5] = [("All", "", ""), ("Names and common", "Common", "Characters, courses, vehicles and words used on every screen"), ("Menus", "Menu", "Everything the menus say"), ("Races", "Race", "What appears during a race"), ("Changed", "", "What you changed in this distribution")];

/// Every text of the menus and races.
pub fn read(ui: &std::path::Path) -> Result<Vec<Line>, String> {
            let mut seen = BTreeMap::new();
            for e in std::fs::read_dir(ui).map_err(|e| format!("{}: {e}", ui.display()))?.flatten() {
                if !e.file_name().to_string_lossy().ends_with("_U.szs") { continue; }
                let a = Archive::parse(&std::fs::read(e.path()).map_err(|e| e.to_string())?)?;
                for x in &a.entries {
                    let (Some(d), Some(f)) = (&x.data, x.path.strip_prefix("message/").and_then(|f| f.strip_suffix(".bmg"))) else { continue };
                    for m in Bmg::parse(d)?.list { if let Some(t) = m.text && !t.is_empty() { seen.entry((f.to_owned(), m.id)).or_insert(t); } }
                }
            }
            Ok(seen.into_iter().map(|((file, id), text)| Line { low: plain(&text).to_lowercase(), file, id, text }).collect())
}

impl App {
    pub fn load_texts(&mut self, ctx: &egui::Context) {
        if !self.texts.all.is_empty() || self.texts.load.is_some() { return; }
        let ui = self.set.files().join("Scene/UI");
        self.texts.load = Some(Job::start(ctx, "Reading the texts", move || read(&ui)));
    }
    pub fn poll_texts(&mut self, ctx: &egui::Context) { if let Some(r) = finished(&mut self.texts.load) { match r { Ok(l) => { self.texts.all = l; self.texts.was.0 = 99; } Err(e) => self.say(ctx, e) } } }
    pub fn text_page(&mut self, ui: &mut Ui) {
        let q = p();
        let ctx = ui.ctx().clone();
        self.load_texts(&ctx); self.poll_text_want();
        if self.cups.open.is_none() { self.look_for_dists(); }
        let Some((file, d)) = &mut self.cups.open else {
            ui.add_space(80.);
            ui.vertical_centered(|ui| { title(ui, "Texts belong to a distribution"); note(ui, "The game's own files are never changed. Make a distribution first, then change its words here."); if ui.button("Go to Distributions").clicked() { self.page = Page::Cups; } });
            return;
        };
        let t = &mut self.texts;
        let mut save = false;
        egui::Panel::right("text").default_size(460.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(18)).show(ui, |ui| {
            let Some(l) = t.sel.and_then(|i| t.all.get(i)) else { note(ui, "Pick a text to change it."); return };
            let i = t.sel.unwrap();
            let key = word_key(&l.file, l.id);
            if t.edit.as_ref().is_none_or(|e| e.0 != i) { t.edit = Some((i, d.words.get(&key).unwrap_or(&l.text).clone())); }
            let e = &mut t.edit.as_mut().unwrap().1;
            title(ui, "Text");
            head(ui, "In the game");
            ui.label(plain(&l.text));
            head(ui, "Yours");
            let r = ui.add(egui::TextEdit::multiline(e).desired_width(f32::INFINITY).desired_rows(6).font(body(16.)));
            if r.changed() { if *e == l.text { d.words.remove(&key); } else { d.words.insert(key.clone(), e.clone()); } }
            if r.lost_focus() { save = true; }
            if l.text.contains('{') { note(ui, "The parts in { } are the game's own marks for colours, button pictures and numbers that are filled in. Keep the ones you still need."); }
            if d.words.contains_key(&key) && wide(ui, &format!("{}  Use the original again", ic::ARROW_COUNTER_CLOCKWISE)).clicked() { d.words.remove(&key); t.edit = None; save = true; }
            egui::CollapsingHeader::new("Advanced").show(ui, |ui| { value(ui, "File", format!("{}.bmg", l.file)); value(ui, "Number", format!("0x{:X}", l.id)); });
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back).inner_margin(18)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut t.find).hint_text(format!("{}  Find a text", ic::MAGNIFYING_GLASS)).desired_width(320.));
                for (i, g) in GROUPS.iter().enumerate() { if ui.selectable_label(t.group == i, g.0).on_hover_text(g.2).clicked() { t.group = i; } }
                if t.load.is_some() { ui.spinner(); }
            });
            ui.add_space(8.);
            if t.was != (t.group, t.find.clone()) || t.group == 4 {
                t.was = (t.group, t.find.clone());
                let f = t.find.to_lowercase();
                t.hits = (0..t.all.len()).filter(|i| { let l = &t.all[*i]; let own = d.words.get(&word_key(&l.file, l.id)); (if t.group == 4 { own.is_some() } else { l.file.starts_with(GROUPS[t.group].1) }) && (l.low.contains(&f) || own.is_some_and(|o| o.to_lowercase().contains(&f))) }).collect();
            }
            note(ui, format!("{} texts in {}", t.hits.len(), d.name));
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 30., t.hits.len(), |ui, rows| for k in rows {
                let i = t.hits[k];
                let l = &t.all[i];
                let own = d.words.get(&word_key(&l.file, l.id));
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 6., 30.), Sense::click());
                if t.sel == Some(i) || resp.hovered() { ui.painter().rect_filled(r, 7., if t.sel == Some(i) { q.raised } else { q.hover }); }
                let s: String = plain(own.unwrap_or(&l.text)).replace('\n', "  ").chars().take(120).collect();
                ui.painter().with_clip_rect(r).text(r.left_center() + vec2(12., 0.), egui::Align2::LEFT_CENTER, s, body(14.), if own.is_some() { q.accent } else { q.text });
                if resp.clicked() { t.sel = Some(i); t.edit = None; }
            });
        });
        if save && let Err(e) = d.save(file) { self.say(&ctx, e); }
    }
}
