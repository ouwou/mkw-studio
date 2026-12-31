//! The list at the left, the settings at the right, and the lap at the bottom.
use egui::{Align2, Color32, DragValue, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use glam::Vec3;
use mkw_formats::kmp::{self, *};
use mkw_formats::{kcl, objects};
use mkw_models::brres::Brres;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::course::{Course, Pick, Tag, in_common, obj_model, obj_name};
use crate::theme::{icon as ic, *};
use crate::view::{fade, surface_color, tag_color};
use crate::{App, Lens};

pub fn noun(t: &Tag) -> &'static str {
    match t { b"KTPT" => "start position", b"CKPT" => "checkpoint", b"JGPT" => "respawn point", b"ENPT" => "CPU path point", b"ITPT" => "item path point", b"CNPT" => "cannon target", b"MSPT" => "battle finish point", b"CAME" => "camera", b"AREA" => "area", b"POTI" => "route point", b"ENPH" => "CPU path group", b"ITPH" => "item path group", b"CKPH" => "checkpoint group", b"STGI" => "track settings", _ => "object" }
}
pub fn row_name(c: &Course, t: &Tag, i: usize) -> (String, String) {
    let Some(r) = c.doc.kmp.rows(t).get(i) else { return Default::default() };
    match t {
        b"GOBJ" => (obj_name(get_u16(r, 0)).into(), String::new()),
        b"CKPT" => (format!("Checkpoint {}", i + 1), if r[17] == 0 { "finish".into() } else if r[17] != 255 { format!("key {}", r[17]) } else { String::new() }),
        b"CAME" | b"AREA" => {
            let f = kmp::fields(t).iter().find(|f| f.at == if t == b"CAME" { 0 } else { 1 }).unwrap();
            let k = if let Kind::Pick(p) = f.kind { p.iter().find(|x| x.0 == f.int(t, r)).map_or("", |x| x.1) } else { "" };
            (format!("{}. {k}", i + 1), String::new())
        }
        b"POTI" => (format!("Route {}", i + 1), format!("{} points", r.len() / 16)),
        _ => { let n = noun(t); (format!("{}{} {}", n[..1].to_uppercase(), &n[1..], i + 1), String::new()) }
    }
}
/// One setting as a control. The name, the explanation and the limits all come from the format table.
pub fn control(ui: &mut Ui, t: &Tag, f: &Field, r: &mut [u8], base: usize) {
    let q = p();
    let g = Field { at: f.at + base, ..*f };
    let tip = |x: egui::Response| { if !f.help.is_empty() { x.on_hover_text(f.help); } };
    let name = |ui: &mut Ui| tip(ui.add(egui::Label::new(dim(f.name)).sense(Sense::hover())));
    match f.kind {
        Kind::Vec3 | Kind::Flat => {
            name(ui);
            let n = if matches!(f.kind, Kind::Vec3) { 3 } else { 2 };
            ui.columns(n, |c| for k in 0..n {
                let mut v = get_f32(r, g.at + 4 * k);
                let ax = if n == 2 { k * 2 } else { k };
                let size = f.name == "Size";
                let d = DragValue::new(&mut v).speed(if size { 0.01 } else if f.name == "Rotation" { 0.5 } else { 10. }).max_decimals(if size { 3 } else { 1 }).prefix(["X  ", "Y  ", "Z  "][ax]);
                let resp = c[k].add_sized(vec2(c[k].available_width(), 26.), d);
                if resp.changed() { set_f32(r, g.at + 4 * k, v); }
                tip(resp);
            });
            ui.add_space(4.);
        }
        Kind::Rgb => row(ui, f.name, |ui| {
            let mut c = [r[g.at], r[g.at + 1], r[g.at + 2]];
            let x = ui.color_edit_button_srgb(&mut c);
            if x.changed() { r[g.at..g.at + 3].copy_from_slice(&c); }
            tip(x);
        }),
        Kind::F32 | Kind::F16Top => {
            let mut v = if matches!(f.kind, Kind::F32) { get_f32(r, g.at) } else { f32::from_bits((get_u16(r, g.at) as u32) << 16) };
            let slow = (v.abs() * 0.01).max(0.002);
            row(ui, f.name, |ui| {
                let x = ui.add_sized(vec2(90., 26.), DragValue::new(&mut v).speed(if matches!(f.kind, Kind::F16Top) { 0.01 } else if t == b"POST" { slow } else { 0.5 }).max_decimals(if t == b"POST" { 3 } else { 2 }));
                if x.changed() { if matches!(f.kind, Kind::F32) { set_f32(r, g.at, v) } else { set_u16(r, g.at, (v.to_bits() >> 16) as u16) } }
                tip(x);
            });
        }
        Kind::Links(_) => {
            name(ui);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                for k in 0..6 {
                    let Some(b) = r.get_mut(g.at + k) else { break };
                    let mut v = if *b == 255 { 0 } else { *b as i32 + 1 };
                    let x = ui.add(DragValue::new(&mut v).range(0..=255).custom_formatter(|v, _| if v < 1. { "none".into() } else { format!("{v}") }).custom_parser(|s| if s == "none" { Some(0.) } else { s.parse().ok() }));
                    if x.changed() { *b = if v < 1 { 255 } else { (v - 1) as u8 }; }
                    tip(x);
                }
            });
        }
        Kind::Flags(list) => {
            let mut v = g.int(t, r) as u32;
            name(ui);
            ui.horizontal_wrapped(|ui| for (bit, n) in list {
                let mut on = v & *bit as u32 != 0;
                let x = ui.checkbox(&mut on, *n);
                if x.changed() { v ^= *bit as u32; g.set_int(t, r, v as i32); }
                tip(x);
            });
            ui.add_space(4.);
        }
        Kind::Pick(list) => {
            let v = g.int(t, r);
            let now = list.iter().find(|x| x.0 == v).map_or(format!("Other ({v})"), |x| x.1.into());
            name(ui);
            let x = egui::ComboBox::from_id_salt((f.name, g.at)).selected_text(now).width(ui.available_width()).show_ui(ui, |ui| for (k, n) in list { if ui.selectable_label(*k == v, *n).clicked() { g.set_int(t, r, *k); } });
            tip(x.response);
            ui.add_space(4.);
        }
        _ => {
            let mut v = g.int(t, r);
            let (lo, hi) = match (f.kind, g.width(t)) { (Kind::I8, _) => (-1, 127), (Kind::I16, _) => (-1, 32767), (_, 2) => (0, 65535), _ => (0, 255) };
            row(ui, f.name, |ui| {
                let x = ui.add_sized(vec2(90., 26.), DragValue::new(&mut v).range(lo..=hi).speed(0.1));
                if x.changed() { g.set_int(t, r, v); }
                tip(x);
            });
        }
    }
    _ = q;
}
fn setting(ui: &mut Ui, id: u16, k: usize, r: &mut [u8]) {
    let at = SETTINGS_AT + k * 2;
    let v = get_u16(r, at) as i16;
    let s = objects::get(id).and_then(|o| o.settings.get(&(k as u8 + 1)));
    let (name, help) = s.map_or((format!("Setting {}", k + 1), "What this does isn't known yet. The guide shows the values other makers use."), |s| (s.label.clone(), &s.help));
    if let Some(s) = s.filter(|s| !s.choices.is_empty()) {
        ui.label(dim(name)).on_hover_text(help);
        egui::ComboBox::from_id_salt(("set", k)).width(ui.available_width()).selected_text(s.choices.get(&v.to_string()).cloned().unwrap_or(format!("Other ({v})"))).show_ui(ui, |ui| for (x, n) in &s.choices { if ui.selectable_label(*x == v.to_string(), n).clicked() && let Ok(x) = x.parse::<i16>() { set_u16(r, at, x as u16); } }).response.on_hover_text(help);
        return;
    }
    let mut n = v as i32;
    row(ui, &name, |ui| { let x = ui.add_sized(vec2(90., 26.), DragValue::new(&mut n).range(-32768..=32767).speed(0.2)); if x.changed() { set_u16(r, at, n as i16 as u16); } x.on_hover_text(help); });
}

impl App {
    pub fn sel_name(&self) -> String {
        let Some(c) = &self.course else { return String::new() };
        match &self.sel[..] { [] => "nothing".into(), [p] => row_name(c, &p.tag, p.row).0, s if s.iter().all(|p| p.tag == s[0].tag) => format!("{} {}s", s.len(), noun(&s[0].tag)), s => format!("{} things", s.len()) }
    }
    pub fn left(&mut self, ui: &mut Ui) {
        match self.lens {
            Lens::Objects if self.adding => self.catalogue(ui),
            Lens::Objects => self.object_list(ui),
            Lens::Race => self.sections(ui, &[b"KTPT", b"CKPT", b"JGPT", b"ENPT", b"ITPT", b"CNPT", b"MSPT", b"CKPH", b"ENPH", b"ITPH"]),
            Lens::Cameras => self.sections(ui, &[b"CAME", b"AREA", b"POTI"]),
            Lens::Surface => self.surfaces(ui),
            Lens::Shape => self.shape_left(ui),
            Lens::Look => self.look_list(ui),
            Lens::Files => self.file_list(ui),
            Lens::History => self.history_left(ui),
            Lens::Track => { title(ui, "Health check"); egui::ScrollArea::vertical().show(ui, |ui| self.problem_list(ui)); }
        }
    }
    fn search(&mut self, ui: &mut Ui, hint: &str) -> String {
        ui.add(egui::TextEdit::singleline(&mut self.find).hint_text(format!("{}  {hint}", ic::MAGNIFYING_GLASS)).desired_width(f32::INFINITY));
        ui.add_space(4.);
        self.find.to_lowercase()
    }
    fn click(&mut self, ui: &Ui, p: Pick, r: &egui::Response) {
        if r.clicked() {
            if ui.input(|i| i.modifiers.shift || i.modifiers.command) { if let Some(i) = self.sel.iter().position(|x| *x == p) { self.sel.remove(i); } else { self.sel.push(p); } } else { self.sel = vec![p]; }
        }
        if r.double_clicked() && let Some(x) = self.course.as_ref().and_then(|c| c.pos(p)) { self.focus(x, 2500.); }
    }
    fn object_list(&mut self, ui: &mut Ui) {
        let q = p();
        title(ui, "Objects");
        if primary(ui, &format!("{}  Add an object", ic::PLUS)).clicked() { self.adding = true; self.find.clear(); return; }
        ui.add_space(4.);
        let f = self.search(ui, "Find in this track"); self.as_in_race(ui);
        let c = self.course.as_ref().unwrap();
        let mut by = BTreeMap::<&str, Vec<usize>>::new();
        for (i, r) in c.doc.kmp.rows(b"GOBJ").iter().enumerate().filter(|x| self.seen_row(x.0)) { let n = obj_name(get_u16(r, 0)); if n.to_lowercase().contains(&f) { by.entry(n).or_default().push(i); } }
        let mut act = vec![];
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| for (n, v) in by {
            let all = v.iter().all(|i| self.sel.iter().any(|p| p.row == *i));
            let r = item(ui, ic::CUBE, q.accent, n, &if v.len() > 1 { format!("{}", v.len()) } else { String::new() }, all).on_hover_text(if v.len() > 1 { "Click to select all of them, double-click to go there" } else { "Double-click to go there" });
            if r.clicked() { act = v.iter().map(|&row| Pick { tag: *b"GOBJ", row, pt: 0 }).collect(); }
            if r.double_clicked() { act = vec![Pick { tag: *b"GOBJ", row: v[0], pt: 9 }]; }
            if v.len() > 1 && all { for (k, i) in v.iter().enumerate() { let r = item(ui, ic::DOT_OUTLINE, q.dim, &format!("{n} {}", k + 1), "", false); if r.clicked() { act = vec![Pick { tag: *b"GOBJ", row: *i, pt: 9 }]; } } }
        });
        if let [one] = act[..] && one.pt == 9 { self.show_row(one.tag, one.row); } else if !act.is_empty() { self.sel = act; }
    }
    fn catalogue(&mut self, ui: &mut Ui) {
        let q = p();
        ui.horizontal(|ui| { if tool(ui, ic::ARROW_LEFT, false, "Back to this track's objects").clicked() { self.adding = false; self.placing = None; } title(ui, "Add an object"); });
        if self.draft.is_some() { self.draft_ui(ui); if self.draft.is_some() { return; } } else if ui.button(format!("{}  New kind of object", ic::PLUS)).on_hover_text("One of your own, with its own model and reactions, next to the game's").clicked() { self.draft = Some(Default::default()); }
        let f = self.search(ui, "Item box, tree, Goomba...");
        slide(ui, "Spacing in a line", &mut self.spacing, 100.0..=2000.0, "").on_hover_text("When you drag to place a row, how far apart they are. 400 suits item boxes");
        let c = self.course.as_ref().unwrap();
        let mut by = BTreeMap::<usize, Vec<(u16, &objects::Object)>>::new();
        let own: Vec<(u16, &objects::Object)> = objects::all().into_iter().filter(|(id, o)| objects::is_own(*id) && o.label.to_lowercase().contains(&f)).collect(); for (id, o) in objects::ALL.iter() { if o.label.to_lowercase().contains(&f) || o.name.to_lowercase().contains(&f) || objects::GROUPS[objects::group(*id)].to_lowercase().contains(&f) { by.entry(objects::group(*id)).or_default().push((*id, o)); } }
        let mut pick = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| { if !own.is_empty() { head(ui, "Made for this track"); for (id, o) in own { if item(ui, ic::CUBE, q.accent, &o.label, "", self.placing == Some(id)).on_hover_text(format!("{}\n\n(number {id})", o.help)).clicked() { pick = Some(id); } } } for (g, v) in by {
            egui::CollapsingHeader::new(RichText::new(format!("{}  ({})", objects::GROUPS[g], v.len())).font(bold(14.))).default_open(!f.is_empty() || g == 0).show(ui, |ui| for (id, o) in v {
                let here = o.files.iter().all(|x| c.doc.files.get(x).is_some() || in_common(x));
                let can = here || o.files.iter().all(|x| c.doc.files.get(x).is_some() || in_common(x) || self.parts.contains_key(x));
                let (i, col, d) = if here { (ic::CUBE, q.accent, "") } else if can { (ic::DOWNLOAD_SIMPLE, q.text, "adds file") } else { (ic::WARNING, q.dim, "no model") };
                let tip = format!("{}\n\n{}  (number {id}){}", if o.help.is_empty() { &o.label } else { &o.help }, o.name, if here { "" } else if can { "\nIts files are copied from one of the game's own tracks when you place it." } else { "\nNone of the game's tracks has all of its files, so you'd need to add them under Files." });
                if item(ui, i, col, &o.label, d, self.placing == Some(id)).on_hover_text(tip).clicked() { pick = Some(id); }
            });
        } });
        if pick.is_some() { self.placing = pick; }
    }
    /// Places one object, or a line of them, bringing along the files they need.
    pub fn place(&mut self, ctx: &egui::Context, id: u16, a: Vec3, b: Vec3) {
        let spots = self.row_of(id, a, b);
        let need: Vec<String> = objects::get(id).map(|o| o.files.clone()).unwrap_or_default();
        let c = self.course.as_mut().unwrap();
        c.mark(format!("add {}", obj_name(id).to_lowercase()));
        let (mut lost, mut added) = (vec![], false);
        for f in need {
            if c.doc.files.get(&f).is_some() || in_common(&f) { continue; }
            let data = self.parts.get(&f).and_then(|p| std::fs::read(p).ok()).and_then(|b| mkw_formats::archive::Archive::parse(&b).ok()).and_then(|a| a.get(&f).map(<[u8]>::to_vec));
            match data { Some(d) => { Arc::make_mut(&mut c.doc.files).set(&f, d); added = true; } None => lost.push(f) }
        }
        let rows = c.doc.kmp.rows_mut(b"GOBJ");
        let mut r = rows.iter().find(|r| get_u16(r, 0) == id).cloned().unwrap_or_else(|| { let mut r = vec![0; 60]; set_u16(&mut r, 0, id); set_u16(&mut r, 40, 0xFFFF); set_u16(&mut r, 58, 0x3F); r });
        set_vec(&mut r, 28, [1.; 3]);
        let from = rows.len();
        for (p, yaw) in &spots { set_vec(&mut r, 4, (*p).into()); set_vec(&mut r, 16, [0., *yaw, 0.]); rows.push(r.clone()); }
        self.sel = (0..spots.len()).map(|k| Pick { tag: *b"GOBJ", row: from + k, pt: 0 }).collect();
        if added { c.reload_models(); self.upload(); }
        self.say(ctx, if lost.is_empty() { if spots.len() == 1 { format!("Added: {}", obj_name(id)) } else { format!("Added {} x {}", spots.len(), obj_name(id)) } } else { format!("Added, but this track still needs {}", lost.join(", ")) });
    }
    fn sections(&mut self, ui: &mut Ui, tags: &[&Tag]) {
        let q = p();
        title(ui, self.lens.info().0);
        note(ui, self.lens.info().2);
        let mut act = None;
        let mut fresh = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| for t in tags {
            let n = self.course.as_ref().unwrap().doc.kmp.rows(t).len();
            let (name, help) = kmp::about(t);
            let mut on = self.show(t);
            let group = matches!(*t, b"CKPH" | b"ENPH" | b"ITPH");
            ui.add_space(4.);
            if group { item(ui, ic::GIT_BRANCH, q.dim, name, &n.to_string(), false).on_hover_text(help); } else {
                toggle(ui, name, tag_color(t), &mut on, &n.to_string()).on_hover_text(format!("{help}\nClick to show or hide"));
                if on { self.hidden.remove(*t); } else { self.hidden.insert(**t); }
            }
            ui.indent(("list", t), |ui| {
                egui::CollapsingHeader::new(dim("List")).id_salt(("open", t)).show(ui, |ui| for i in 0..n {
                    let (a, d) = row_name(self.course.as_ref().unwrap(), t, i);
                    let sel = self.sel.iter().any(|p| p.tag == **t && p.row == i);
                    let r = item(ui, ic::DOT_OUTLINE, tag_color(t), &a, &d, sel);
                    if r.clicked() || r.double_clicked() { act = Some((Pick { tag: **t, row: i, pt: if *t == b"CKPT" { 2 } else { 0 } }, r)); }
                });
                if n == 0 && !group && ui.button(format!("{}  Add the first {}", ic::PLUS, noun(t))).clicked() { fresh = Some(**t); }
            });
        });
        if let Some((p, r)) = act { self.click(ui, p, &r); }
        if let Some(t) = fresh { self.first(t); }
    }
    fn first(&mut self, t: Tag) {
        let k = self.eye_pane();
        let v = &self.panes[k];
        let at: [f32; 3] = (v.pos + v.forward() * 2500.).into();
        let c = self.course.as_mut().unwrap();
        c.mark(format!("add {}", noun(&t)));
        c.first(t, at);
        self.sel = vec![Pick { tag: t, row: 0, pt: if &t == b"CKPT" { 2 } else { 0 } }];
    }
    fn surfaces(&mut self, ui: &mut Ui) {
        title(ui, "Surface");
        note(ui, "What each part of the ground does to a kart. Pick one, then paint in any view.");
        let mut n = [0; 32];
        self.course.as_ref().unwrap().flags.iter().for_each(|f| n[(f & 31) as usize] += 1);
        slide(ui, "Brush size", &mut self.brush_size, 50.0..=5000.0, "");
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| for used in [true, false] {
            head(ui, if used { "In this track" } else { "Others" });
            for (i, (name, help, _)) in kcl::SURFACES.iter().enumerate().filter(|(i, _)| (n[*i] > 0) == used) {
                let off = self.hide_surface >> i & 1 == 1;
                let col = surface_color(i as u16);
                let r = item(ui, if off { ic::EYE_CLOSED } else { ic::SQUARE }, col, name, &if n[i] > 0 { n[i].to_string() } else { String::new() }, self.brush == i as u16).on_hover_text(format!("{help}\nRight-click to hide or show it"));
                if !off { ui.painter().rect_filled(Rect::from_center_size(pos2(r.rect.left() + 17., r.rect.center().y), vec2(15., 15.)), 4., col); }
                if r.clicked() { self.brush = i as u16; self.brush_variant = 0; }
                if r.secondary_clicked() { self.hide_surface ^= 1 << i; }
            }
        });
    }
    pub fn picture(&mut self, ctx: &egui::Context, file: &str, tex: &str) -> Option<egui::TextureHandle> {
        let k = (file.to_owned(), tex.to_owned());
        if !self.swatch.contains_key(&k) {
            let i = self.course.as_ref()?.models.get(file)?.images.get(tex)?.clone();
            let t = ctx.load_texture(format!("{file}/{tex}"), egui::ColorImage::from_rgba_unmultiplied([i.w as usize, i.h as usize], &i.rgba), egui::TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..egui::TextureOptions::LINEAR });
            self.swatch.insert(k.clone(), t);
        }
        self.swatch.get(&k).cloned()
    }
    fn look_list(&mut self, ui: &mut Ui) {
        let q = p();
        title(ui, "Look");
        self.air_list(ui);
        egui::ScrollArea::vertical().id_salt("particles").max_height(ui.available_height() * 0.45).show(ui, |ui| self.particle_list(ui));
        if wide(ui, &format!("{}  Draw the small map", ic::MAP_TRIFOLD)).on_hover_text("The map in the corner of a race").clicked() { self.stage_open = false; self.open_map(); }
        head(ui, "Materials");
        note(ui, "Click something in the 3D view, or pick a model and material here.");
        let f = self.search(ui, "Find a material");
        let c = self.course.as_ref().unwrap();
        let mut pick = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| for (n, m) in c.models.iter().filter(|(n, _)| c.doc.files.get(n).is_some()) {
            let open = self.mat.as_ref().is_some_and(|x| &x.0 == n);
            egui::CollapsingHeader::new(RichText::new(n).font(bold(14.))).id_salt(n).default_open(n == "course_model.brres").open((open && !f.is_empty()).then_some(true)).show(ui, |ui| for (i, x) in m.materials.iter().enumerate().filter(|(_, x)| x.name.to_lowercase().contains(&f)) {
                if item(ui, ic::PALETTE, q.accent, &x.name, if m.anims.slide_of(&x.name).is_some() || m.anims.swap_of(&x.name).is_some() || m.anims.tint_of(&x.name).is_some() { "moves" } else { "" }, self.mat == Some((n.clone(), i))).clicked() { pick = Some((n.clone(), i)); }
            });
        });
        if pick.is_some() { self.mat = pick; self.air = None; self.stage_open = false; if !self.sketch.open || self.sketch.saved { self.sketch.open = false; } }
    }
    fn file_list(&mut self, ui: &mut Ui) {
        let q = p();
        let ctx = ui.ctx().clone();
        title(ui, "Files");
        note(ui, "Everything packed inside this track.");
        if wide(ui, &format!("{}  Add files", ic::PLUS)).clicked() && let Some(v) = rfd::FileDialog::new().pick_files() {
            let c = self.course.as_mut().unwrap();
            c.mark("add files");
            for p in &v { if let (Some(n), Ok(b)) = (p.file_name(), std::fs::read(p)) { Arc::make_mut(&mut c.doc.files).set(&n.to_string_lossy(), b); } }
            self.files_changed(&ctx);
        }
        let f = self.search(ui, "Find a file");
        let c = self.course.as_ref().unwrap();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| for e in &c.doc.files.entries {
            let Some(d) = &e.data else { continue };
            if !e.path.to_lowercase().contains(&f) { continue; }
            let i = match e.path.rsplit('.').next().unwrap_or("") { "brres" => ic::CUBE, "kcl" => ic::PAINT_ROLLER, "kmp" => ic::FLAG_CHECKERED, "breff" | "breft" => ic::SPARKLE, _ => ic::FILE };
            if item(ui, i, q.accent, &e.path, &format!("{} KB", d.len().div_ceil(1024)), self.file.as_ref() == Some(&e.path)).clicked() { self.file = Some(e.path.clone()); }
        });
    }
    /// After any packed file was swapped: keep the open data and the models in step.
    pub fn files_changed(&mut self, ctx: &egui::Context) {
        let c = self.course.as_mut().unwrap();
        c.reload_models();
        let msg = c.broken.first().cloned();
        self.upload();
        if let Some(m) = msg { self.say(ctx, m); }
    }
    pub fn swap(&mut self, ctx: &egui::Context, name: &str, b: Vec<u8>) {
        let c = self.course.as_mut().unwrap();
        let b = match crate::plain::back(name, b, &c.doc.kmp) { Ok(b) => b, Err(e) => return self.say(ctx, e) };
        // course data and collision are open in the editor, so they go through their own readers
        let r = match name {
            "course.kmp" => Kmp::parse(&b).map(|k| { c.mark("replace course.kmp"); c.doc.kmp = k; }),
            "course.kcl" => kcl::parse(&b).map(|_| { c.mark("replace course.kcl"); c.doc.kcl = Arc::new(b.clone()); }).and_then(|()| c.collision()),
            _ => { c.mark(format!("replace {name}")); Ok(()) }
        };
        if let Err(e) = r { return self.say(ctx, format!("That file can't be used: {e}")); }
        Arc::make_mut(&mut c.doc.files).set(name, b);
        self.sel.clear();
        self.files_changed(ctx);
    }
    pub fn right(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.lens {
            Lens::Surface => {
                let (n, h, _) = kcl::SURFACES[self.brush as usize];
                title(ui, n);
                note(ui, h);
                if more(ui, "More about this surface") { self.guide(n); return; }
                ui.add_space(6.);
                let mut v = self.brush_variant as f32;
                slide(ui, "Variant", &mut v, 0.0..=7.0, "#").on_hover_text("Eight versions of each surface: other sounds and dust, a stronger boost, or the number of the cannon");
                self.brush_variant = v.round() as u16;
                switch(ui, "Tricks allowed", &mut self.brush_trick);
                head(ui, "Tips");
                note(ui, "Only faces that point the same way as the one under the pointer are painted, so walls stay walls. Right-click a surface in the list to hide it.");
            }
            Lens::Shape => self.shape_right(ui),
            Lens::Look => self.look_facts(ui, &ctx),
            Lens::Files => self.file_facts(ui, &ctx),
            Lens::History => self.history_right(ui),
            Lens::Track => { title(ui, "Track settings"); self.rows_ui(ui, vec![Pick { tag: *b"STGI", row: 0, pt: 0 }]); self.own_rules(ui, &ctx); }
            _ => self.facts(ui, &ctx),
        });
    }
    fn facts(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        if self.sel.is_empty() {
            if self.lens == Lens::Cameras { return self.moment_facts(ui); }
            title(ui, "Nothing selected");
            note(ui, "Click something in a view or in the list. All of its settings show up here; point at any of them for an explanation.");
            return;
        }
        title(ui, &self.sel_name());
        let first = self.sel[0];
        let c = self.course.as_ref().unwrap();
        if &first.tag == b"GOBJ" {
            let id = get_u16(&c.doc.kmp.rows(b"GOBJ")[first.row], 0);
            if let Some(o) = objects::get(id) { note(ui, if o.help.is_empty() { objects::GROUPS[objects::group(id)] } else { &o.help }); }
            if obj_model(c, id).is_none() { note(ui, "It has no model of its own here, so the views show a dot."); }
            if let Some(b) = crate::guide::bound(id) { note(ui, b.replace("[[", "").replace("]]", "")); }
            if more(ui, "More about this object") { self.guide_object(id); return; }
            if objects::get(id).is_some_and(|o| o.files.iter().any(|f| f.ends_with(".brres"))) { self.object_model_ui(ui, ctx, id); if self.sel.is_empty() { return; } }
        } else { note(ui, kmp::about(&first.tag).1); if let Some(t) = crate::guide::section(&first.tag) && more(ui, "How this works") { self.guide(t); return; } }
        ui.horizontal(|ui| {
            if ui.button(format!("{}  Go to", ic::CROSSHAIR)).clicked() && let Some(p) = self.sel_pos() { self.focus(p, 2500.); }
            if ui.button(ic::ARROW_LINE_DOWN).on_hover_text("Drop to the ground").clicked() { self.drop_down(); }
            if ui.button(ic::COPY).on_hover_text("Duplicate (Ctrl+D)").clicked() { self.duplicate(); }
            if ui.button(ic::TRASH).on_hover_text("Delete (Del)").clicked() { self.delete(ctx); }
        });
        ui.add_space(6.);
        if self.sel.is_empty() { return; }
        if self.sel.iter().any(|p| p.tag != self.sel[0].tag) { note(ui, "Select things of one kind to change their settings together."); return; }
        if self.sel.len() > 1 { note(ui, "What you change here changes on all of them."); }
        self.rows_ui(ui, self.sel.clone());
        if &self.sel[0].tag == b"GOBJ" { let l = self.sel.clone(); self.when_ui(ui, &l); let ctx = ui.ctx().clone(); self.repeat_objects(ui, &ctx); if let Some(id) = self.course.as_ref().and_then(|c| c.doc.kmp.rows(b"GOBJ").get(l[0].row)).filter(|r| !mkw_formats::cond::is_question(r)).map(|r| get_u16(r, 0) & 0x3FF) { self.nature_ui(ui, id); self.kind_ui(ui, id); } }
    }
    /// An object's looks: in with a model from Blender, or out to it.
    fn object_model_ui(&mut self, ui: &mut Ui, ctx: &egui::Context, id: u16) {
        let (mut own, mut out) = (false, false);
        ui.horizontal(|ui| {
            own = ui.button(format!("{}  Own model", ic::CUBE)).on_hover_text("Gives every object of this kind in the track your own 3D model (.glb, .gltf or .obj). Karts still bump into the original's shape").clicked();
            out = ui.button(ic::EXPORT).on_hover_text("Save its model as .glb, for Blender").clicked();
        });
        if own && let Some(p) = rfd::FileDialog::new().add_filter("3D models", &["glb", "gltf", "obj"]).pick_file() { let r = self.dress_object(id, &p); self.say(ctx, r.map_or_else(|e| e, |()| "Every one of its kind has the new model now".into())); }
        if out && let Some(p) = rfd::FileDialog::new().add_filter("glTF", &["glb"]).set_file_name(format!("{}.glb", obj_name(id))).save_file() {
            let r = self.object_file(id).and_then(|o| crate::reshape::to_glb(&o.1)).and_then(|b| crate::vfs::write_safely(&p, &b)); self.say(ctx, r.map_or_else(|e| e, |()| format!("Saved {}", p.display())));
        }
    }
    fn object_file(&self, id: u16) -> Result<(String, Vec<u8>), String> { crate::actors::object_file(self.course.as_ref().ok_or("No track is open")?, &self.parts, &self.set.files().join("Race/Common.szs"), id) }
    pub fn dress_object(&mut self, id: u16, model: &std::path::Path) -> Result<(), String> {
        let (f, new, ..) = crate::actors::object_model(self.object_file(id)?, model, None)?; let c = self.course.as_mut().unwrap();
        c.mark("own model for an object"); std::sync::Arc::make_mut(&mut c.doc.files).set(&f, new); c.reload_models(); self.upload(); Ok(())
    }
    /// Every setting of the chosen rows, built from the format tables.
    fn rows_ui(&mut self, ui: &mut Ui, sel: Vec<Pick>) {
        let t = sel[0].tag;
        let Some(old) = self.course.as_ref().unwrap().doc.kmp.rows(&t).get(sel[0].row).cloned() else { return note(ui, "This track has none.") };
        let mut r = old.clone();
        let base = 4 + sel[0].pt * 16;
        let fs = kmp::fields(&t);
        if &t == b"POTI" { head(ui, &format!("Point {}", sel[0].pt + 1)); for f in &ROUTE_POINT { control(ui, &t, f, &mut r, base); } head(ui, "Whole route"); }
        for f in fs.iter().filter(|f| !f.advanced) { control(ui, &t, f, &mut r, 0); }
        let id = get_u16(&r, 0);
        let known = |k: usize| objects::get(id).is_some_and(|o| o.settings.contains_key(&(k as u8 + 1)));
        if &t == b"GOBJ" && (0..8).any(known) { head(ui, "This object's own settings"); for k in (0..8).filter(|k| known(*k)) { setting(ui, id, k, &mut r); } }
        if &t == b"GOBJ" || fs.iter().any(|f| f.advanced) {
            ui.add_space(8.);
            egui::CollapsingHeader::new(RichText::new("Advanced").font(bold(14.))).show(ui, |ui| {
                for f in fs.iter().filter(|f| f.advanced) { control(ui, &t, f, &mut r, 0); }
                if &t == b"GOBJ" { for k in (0..8).filter(|k| !known(*k)) { setting(ui, id, k, &mut r); } }
            });
        }
        ui.add_space(20.);
        let now = ui.input(|i| i.time);
        let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().text_edit_focused();
        if r != old {
            let key = format!("{sel:?}");
            if self.editing.as_ref().is_none_or(|e| e.0 != key) { let w = if &t == b"STGI" { "track settings".into() } else { self.sel_name() }; self.course.as_mut().unwrap().mark(format!("change {w}")); }
            self.editing = Some((key, now));
            let rows = self.course.as_mut().unwrap().doc.kmp.rows_mut(&t);
            // only the bytes that changed travel to the others, moved to each one's own route point
            let changed: Vec<(usize, u8)> = (0..r.len()).filter(|&i| r[i] != old[i]).map(|i| (i, r[i])).collect();
            for p in &sel { if let Some(x) = rows.get_mut(p.row) { for &(i, b) in &changed { let i = if &t == b"POTI" && i >= 4 { i + p.pt * 16 - sel[0].pt * 16 } else { i }; if let Some(y) = x.get_mut(i) { *y = b; } } } }
        } else if !busy && self.editing.as_ref().is_some_and(|e| now - e.1 > 0.5) { self.editing = None; }
    }
    fn look_facts(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        if self.stage_open { return self.stage_facts(ui, ctx); }
        if self.sketch.open { return self.map_side(ui, ctx); }
        if let Some(a) = self.air { return self.air_facts(ui, ctx, a); }
        let Some((file, mi)) = self.mat.clone() else { title(ui, "Nothing picked"); note(ui, "Click any surface in the 3D view to see the pictures on it."); ui.add_space(8.); if wide(ui, "Models, movements and bones").on_hover_text("Every model file of this track by itself: play and change its movements, its skeleton and pictures").clicked() { self.files_kind(3); self.open_file(crate::files::TRACK); self.files.choose("course_model.brres"); self.frame_file(); self.page = crate::Page::Files; } return; };
        let Some(m) = self.course.as_ref().unwrap().models.get(&file).cloned() else { return };
        let Some(mat) = m.materials.get(mi) else { return };
        title(ui, &mat.name);
        note(ui, format!("Material in {file}. The pictures are blended the way the game blends them."));
        value(ui, "See-through", if mat.see_through { "yes" } else { "no" });
        value(ui, "Sides drawn", ["both", "back", "front", "none"][(mat.cull & 3) as usize]);
        for (li, l) in mat.layers.iter().enumerate() {
            head(ui, &l.texture);
            let Some(i) = m.images.get(&l.texture).cloned() else { note(ui, "This picture is missing from the file."); continue };
            self.live_picture(ui, ctx, &file, &m, mi, li);
            note(ui, format!("{} x {}", i.w, i.h));
            ui.horizontal(|ui| {
                if ui.button(format!("{}  Replace", ic::IMAGE)).on_hover_text("Any PNG or JPG. It's resized to fit").clicked() && let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "bmp"]).pick_file() {
                    match image::open(&p) { Ok(x) => self.set_picture(ctx, &file, &l.texture, &x), Err(e) => self.say(ctx, format!("Couldn't read that picture: {e}")) }
                }
                if ui.button(format!("{}  Export", ic::EXPORT)).clicked() && let Some(p) = rfd::FileDialog::new().set_file_name(format!("{}.png", l.texture)).save_file() {
                    let r = image::save_buffer(&p, &i.rgba, i.w, i.h, image::ExtendedColorType::Rgba8);
                    self.say(ctx, r.map_or_else(|e| e.to_string(), |()| "Exported".into()));
                }
            });
            self.store_ui(ui, ctx, &file, &mat.name, li, &l.texture);
            self.layer_moves(ui, ctx, &file, mi, li);
        }
        self.colour_moves(ui, ctx, &file, mi);
        self.matter_ui(ui, ctx, &file, &mat.name);
    }
    pub fn set_picture(&mut self, ctx: &egui::Context, file: &str, tex: &str, img: &image::DynamicImage) {
        let c = self.course.as_mut().unwrap();
        let go = || -> Result<Vec<u8>, String> {
            let mut b = Brres::parse(c.doc.files.get(file).ok_or("This model belongs to the game, not to this track.")?)?;
            let t = b.textures().into_iter().find(|t| t.name == tex).ok_or("That picture isn't in this file.")?;
            let i = img.resize_exact(t.w as u32, t.h as u32, image::imageops::FilterType::Lanczos3).to_rgba8();
            b.set_image(tex, &mkw_models::tex::Image { w: t.w as u32, h: t.h as u32, rgba: i.into_raw() })?;
            Ok(b.bytes)
        };
        match go() { Ok(b) => { c.mark(format!("replace {tex}")); Arc::make_mut(&mut c.doc.files).set(file, b); self.files_changed(ctx); } Err(e) => self.say(ctx, e) }
    }
    fn file_facts(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let Some(n) = self.file.clone() else { title(ui, "Nothing picked"); return note(ui, "Pick a file at the left to see what it's for.") };
        let c = self.course.as_ref().unwrap();
        let Some(d) = c.doc.files.get(&n).map(<[u8]>::to_vec) else { self.file = None; return };
        title(ui, &n);
        let used: Vec<&str> = objects::ALL.values().filter(|o| o.files.contains(&n)).map(|o| o.label.as_str()).collect();
        note(ui, match n.as_str() {
            "course.kmp" => "Where everything is: start, checkpoints, paths, objects, cameras. Edit it under Objects, Race and Cameras.".into(),
            "course.kcl" => "The invisible shape karts drive on. Edit it under Surface.".into(),
            "course_model.brres" => "The track you see.".into(), "vrcorn_model.brres" => "The sky around the track.".into(), "map_model.brres" => "The minimap.".into(),
            _ if !used.is_empty() => format!("Used by: {}", used.join(", ")),
            _ if n.contains("posteffect") => "Light, fog, bloom and other picture effects.".into(), _ if n.contains("effect") => "Particles: dust, splashes, leaves.".into(), _ => String::new(),
        });
        value(ui, "Size", format!("{} KB", d.len().div_ceil(1024)));
        if let Some(m) = c.models.get(&n) {
            value(ui, "Triangles", (m.index.len() / 3).to_string());
            value(ui, "Materials", m.materials.len().to_string());
            let names: Vec<String> = m.images.keys().cloned().collect();
            head(ui, "Pictures");
            ui.horizontal_wrapped(|ui| for t in names { if let Some(h) = self.picture(ctx, &n, &t) { ui.image((h.id(), vec2(64., 64.))).on_hover_text(t); } });
        }
        ui.add_space(10.);
        if n.ends_with(".brres") && self.course.as_ref().unwrap().models.contains_key(&n) && wide(ui, &format!("{}  Save as a 3D model", ic::CUBE)).on_hover_text("A .glb file for Blender").clicked() { self.save_glb(ctx, &n); }
        if wide(ui, &format!("{}  Replace", ic::SWAP)).clicked() && let Some(p) = rfd::FileDialog::new().pick_file() { match std::fs::read(&p) { Ok(b) => self.swap(ctx, &n, b), Err(e) => self.say(ctx, e.to_string()) } }
        if wide(ui, &format!("{}  Export", ic::EXPORT)).on_hover_text(match n.as_str() { "course.kmp" => "Also as .json, to read or change it in other programs. Replace takes it back", "course.kcl" => "Also as .json, which Replace takes back, or as .obj for 3D programs", _ => "As it is in the track" }).clicked() && let Some(p) = { let name = n.rsplit('/').next().unwrap_or(&n); let mut d = rfd::FileDialog::new().set_file_name(name); for (a, e) in match n.as_str() { "course.kmp" => &[("Race data", "kmp"), ("Text", "json")][..], "course.kcl" => &[("Ground", "kcl"), ("Text", "json"), ("3D model", "obj")], _ => &[] } { d = d.add_filter(*a, &[*e]); } d.save_file() } {
            let c = self.course.as_ref().unwrap();
            let b = match n.as_str() { "course.kmp" => c.doc.kmp.write(), "course.kcl" => (*c.doc.kcl).clone(), _ => d };
            let r = crate::plain::out(&n, b, &p).and_then(|b| crate::vfs::write_safely(&p, &b));
            self.say(ctx, r.map_or_else(|e| e, |()| "Exported".into()));
        }
        if !matches!(n.as_str(), "course.kmp" | "course.kcl" | "course_model.brres") && wide(ui, &format!("{}  Remove", ic::TRASH)).clicked() {
            let c = self.course.as_mut().unwrap();
            c.mark(format!("remove {n}"));
            Arc::make_mut(&mut c.doc.files).entries.retain(|e| e.path != n);
            self.file = None;
            self.files_changed(ctx);
        }
    }
    /// One lap from start to finish. Dragging along it rides the 3D camera round the track.
    pub fn lap_strip(&mut self, ui: &mut Ui) {
        let q = p();
        let c = self.course.as_ref().unwrap();
        ui.horizontal(|ui| { ui.label(RichText::new("One lap").font(bold(13.))); ui.label(dim("Drag to ride along the track. The curve is its height; the dots are item boxes, the lines are key checkpoints.")); });
        let r = ui.available_rect_before_wrap();
        let resp = ui.interact(r, ui.scope_id().with("lap"), Sense::click_and_drag());
        let pt = ui.painter_at(r);
        pt.rect_filled(r, 8., q.back);
        let l = &c.lap;
        if l.len() < 2 { pt.text(r.center(), Align2::CENTER_CENTER, "This track has no CPU path to follow", body(13.), q.dim); return; }
        let (lo, hi) = l.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.y), a.1.max(p.y)));
        let x = |i: usize| r.left() + r.width() * i as f32 / (l.len() - 1) as f32;
        let y = |v: f32| r.bottom() - 10. - (v - lo) / (hi - lo).max(500.) * (r.height() - 26.);
        for i in 1..l.len() {
            let (a, b) = (pos2(x(i - 1), y(l[i - 1].y)), pos2(x(i), y(l[i].y)));
            pt.add(egui::Shape::convex_polygon(vec![a, b, pos2(b.x, r.bottom()), pos2(a.x, r.bottom())], fade(q.accent, 0.12), Stroke::NONE));
            pt.line_segment([a, b], Stroke::new(2., q.accent));
        }
        let near = |p: Vec3| (0..l.len()).min_by(|a, b| (l[*a] - p).length_squared().total_cmp(&(l[*b] - p).length_squared())).unwrap();
        let k = &c.doc.kmp;
        for (i, _) in k.rows(b"CKPT").iter().enumerate().filter(|(_, r)| r[17] != 255) { if let Some(p) = c.pos(Pick { tag: *b"CKPT", row: i, pt: 2 }) { let j = near(p); pt.line_segment([pos2(x(j), r.top()), pos2(x(j), r.bottom())], Stroke::new(1., fade(Color32::from_rgb(255, 200, 60), 0.6))); } }
        for g in k.rows(b"GOBJ").iter().filter(|g| get_u16(g, 0) == 101) { let j = near(get_vec(g, 4).into()); pt.circle_filled(pos2(x(j), y(l[j].y)), 3.5, q.text); }
        pt.line_segment([pos2(x(self.lap_at), r.top()), pos2(x(self.lap_at), r.bottom())], Stroke::new(2.5, q.text));
        if (resp.dragged() || resp.clicked()) && let Some(m) = resp.interact_pointer_pos() {
            let i = (((m.x - r.left()) / r.width()).clamp(0., 1.) * (l.len() - 1) as f32) as usize;
            self.ride(i);
        }
    }
    /// Puts the 3D camera behind a point of the lap, looking along it.
    pub fn ride(&mut self, i: usize) {
        let l = &self.course.as_ref().unwrap().lap;
        let (a, b) = (l[i], l[(i + 4) % l.len()]);
        self.lap_at = i;
        let f = (b - a).normalize_or(Vec3::Z);
        let e = self.eye_pane();
        self.panes[e].look(a - f * 700. + Vec3::Y * 450., a + f * 1200. + Vec3::Y * 100.);
        self.panes.iter_mut().for_each(|v| v.center = a);
    }
    pub fn settings_ui(&mut self, ui: &mut Ui) {
        for (k, name, tip) in [(0, "Game folder", "Your extracted copy of the game. Only read, never changed"), (1, "Library folder", "Where imported tracks, tags and previews are kept")] {
            let now = if k == 0 { &self.set.game } else { &self.set.library }.display().to_string();
            row(ui, name, |ui| { if ui.button("Change").on_hover_text(tip).clicked() && let Some(d) = rfd::FileDialog::new().pick_folder() {
                if k == 0 { match crate::setup::check(&d) { Ok((p, why)) => { self.set.game = p; if let Some(w) = why { self.say(&ui.ctx().clone(), w); } } Err(e) => self.say(&ui.ctx().clone(), e) } } else { self.set.library = d; }
                self.lib.refresh(&ui.ctx().clone(), &self.set.library.clone(), &self.set.sources);
            } });
            note(ui, now);
        }
        row(ui, "Dolphin", |ui| {
            if ui.button("Change").clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Dolphin", &["exe"]).pick_file() { self.set.dolphin = f; }
            if ui.button("Find the newest").on_hover_text("Looks through Downloads, Desktop, Documents and Program Files").clicked() && let Some(f) = crate::play::find_dolphin() { self.set.dolphin = f; }
        });
        note(ui, if self.set.dolphin.as_os_str().is_empty() { "Found by itself the first time you press Play".into() } else { self.set.dolphin.display().to_string() });
        if ui.button("Set up again").on_hover_text("The first page: Dolphin, the disc, and where things are kept").clicked() { self.settings_open = false; self.first.open = true; }
        ui.separator();
        let mut light = self.set.light;
        switch(ui, "Light colours", &mut light);
        if light != self.set.light { self.set.light = light; set_light(ui.ctx(), light); }
        let s = slide(ui, "Interface size", &mut self.set.ui_scale, 0.7..=1.8, "");
        if s.drag_stopped() || s.lost_focus() { ui.ctx().set_zoom_factor(self.set.ui_scale); }
        slide(ui, "Look speed", &mut self.set.look_speed, 0.2..=3.0, "");
        switch(ui, "Flip up and down when flying", &mut self.set.invert_look);
        ui.separator();
        head(ui, "Assistants (MCP)");
        note(ui, "Claude and other assistants can use everything the studio does: make tracks, change the game, and drive it in a hidden Dolphin to see whether it works. What they save shows up here by itself.");
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            for (name, tip, text) in [("Copy for Claude Code", "One line for the terminal", format!("claude mcp add mkw-studio -- \"{exe}\" --mcp")), ("Copy for other programs", "The piece for the settings file of Claude Desktop, Cursor and others", serde_json::to_string_pretty(&serde_json::json!({"mcpServers": {"mkw-studio": {"command": exe, "args": ["--mcp"]}}})).unwrap_or_default())] {
                if ui.button(format!("{}  {name}", ic::COPY)).on_hover_text(format!("{tip}:\n\n{text}")).clicked() { ui.ctx().copy_text(text); let c = ui.ctx().clone(); self.say(&c, "Copied"); }
            }
            if ui.button("How it works").clicked() { self.settings_open = false; self.guide("Let an assistant do it (MCP)"); }
        });
    }
}
