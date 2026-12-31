//! Fog, glow and lights of the open track: the editor on the Look page, and what the 3D view shows of them.
use std::sync::Arc;

use egui::{RichText, Sense, Ui, pos2, vec2};
use glam::{EulerRot, Mat3, Vec3, vec3};
use mkw_formats::{archive::Archive, kmp::{Field, get_f32, get_u16, get_vec}, post::*};
use mkw_models::render::Scene;

use crate::panels::control;
use crate::theme::{icon as ic, *};
use crate::App;

/// What is open: the fog, the glow, or one of the lights.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Air { Fog, /** The first is everywhere, others inside areas that change the glow. */ Glow(usize), Light(usize) }
/// The glow files a track can have: the one for everywhere, then those with a number, and any other it brings.
pub fn glows(files: &Archive) -> Vec<String> { let mut l = vec![GLOW.to_owned()]; let mut more: Vec<String> = files.entries.iter().filter(|e| e.data.is_some() && e.path != GLOW && e.path.contains(".bblm")).map(|e| e.path.clone()).collect(); more.sort(); l.extend(more); l }
/// The next free one: `posteffect.bblm1` and on.
pub fn new_glow(files: &Archive) -> String { (1..).map(|n| format!("{GLOW}{n}")).find(|n| files.get(n).is_none()).unwrap() }
const FILES: [(&str, &str); 3] = [(FOG, "Fog"), (GLOW, "Glow"), (LIGHT, "Lights")];

/// Which fog a camera at this place sees: the one of the area around it, else the first.
fn fog_at(k: &mkw_formats::kmp::Kmp, eye: Vec3) -> usize {
    let mut best = (-1, 0);
    for r in k.rows(b"AREA").iter().filter(|r| r.get(1) == Some(&2)) {
        let t = Vec3::from(get_vec(r, 16)) * std::f32::consts::PI / 180.;
        let p = Mat3::from_euler(EulerRot::ZYX, t.z, t.y, t.x).transpose() * (eye - Vec3::from(get_vec(r, 4)));
        let s = Vec3::from(get_vec(r, 28)) * 10000.;
        let flat = vec2(p.x / s.x.max(1.), p.z / s.z.max(1.)) * 2.;
        let inside = p.y >= 0. && p.y <= s.y && if r[0] == 1 { flat.length() <= 1. } else { flat.x.abs() <= 1. && flat.y.abs() <= 1. };
        if inside && r[3] as i32 > best.0 { best = (r[3] as i32, get_u16(r, 40) as usize); }
    }
    best.1
}
fn colour(b: &[u8], at: usize) -> [f32; 4] { std::array::from_fn(|i| if i == 3 { 1. } else { b.get(at + i).copied().unwrap_or(0) as f32 / 255. }) }

impl App {
    fn air_file(&self, name: &str) -> Option<&[u8]> { self.course.as_ref()?.doc.files.get(name) }
    pub fn scene(&self, eye: Vec3) -> Scene {
        let mut s = Scene::default();
        let Some(c) = &self.course else { return s };
        if self.air_off { return s; }
        if let Some(b) = self.air_file(FOG) {
            let r = b.get(fog_at(&c.doc.kmp, eye) * FOG_SIZE..).filter(|r| r.len() >= FOG_SIZE).unwrap_or(&[]);
            if !r.is_empty() { s.fog = [r[3] as f32, get_f32(r, 4), get_f32(r, 8), 0.]; s.fog_colour = colour(r, 12); }
        }
        if let Some(b) = self.air_file(GLOW).filter(|b| b.len() >= 0xA4) {
            let c = colour(b, 0x18);
            let on = get_u16(b, 0x1C);
            let part = |k: usize| [if on >> k & 1 == 1 || k == 2 { get_f32(b, 0x24 + k * 0x20) } else { 0. }, get_f32(b, 0x20 + k * 0x20)];
            let [a, d, e] = [part(0), part(1), part(2)];
            s.glow = Some([get_f32(b, 0x10), c[0], c[1], c[2], a[0], a[1], d[0], d[1], e[0], e[1]]);
        }
        if let Some(b) = self.air_file(LIGHT) && lights(b) > 0 {
            let mut l = [[[0f32; 4]; 16]; 3];
            for k in 0..lights(b).min(16) {
                let r = &b[LIGHT_AT + k * LIGHT_SIZE..];
                let (from, to) = (Vec3::from(get_vec(r, 0x18)), Vec3::from(get_vec(r, 0x24)));
                l[0][k] = if r[0x13] == 1 { (from - to).normalize_or(Vec3::Y).extend(1.) } else { from.extend(0.) }.into();
                let power = get_f32(r, 0x30);
                l[1][k] = colour(r, 0x34).map(|v| v * power);
                l[2][k] = colour(b, ambient_at(b, k));
                l[2][k][3] = if r[0x13] == 1 { 0. } else { get_f32(r, 0x40) };
            }
            s.lights = Some(l);
        }
        s
    }
    pub fn air_list(&mut self, ui: &mut Ui) {
        let q = p();
        // the files always hold sixteen, most of them spare
        let used: Vec<usize> = self.air_file(LIGHT).map_or(vec![], |b| (0..lights(b).min(16)).filter(|k| *k == 0 || b[LIGHT_AT + k * LIGHT_SIZE + 0x12] != 0).collect());
        let mut pick = None;
        for (i, (file, name)) in FILES.iter().enumerate() {
            let here = self.air_file(file).is_some();
            let on = matches!((self.air, i), (Some(Air::Fog), 0) | (Some(Air::Glow(0)), 1) | (Some(Air::Light(_)), 2));
            if item(ui, [ic::CLOUD_FOG, ic::SPARKLE, ic::SUN][i], if here { q.accent } else { q.dim }, name, if here { "" } else { "none" }, on).clicked() { pick = Some([Air::Fog, Air::Glow(0), Air::Light(0)][i]); }
            if i == 1 && here { let l = glows(&self.course.as_ref().unwrap().doc.files); ui.indent("glows", |ui| { for (k, n) in l.iter().enumerate().skip(1) { if item(ui, ic::SPARKLE, q.dim, n.rsplit('/').next().unwrap_or(n), "", self.air == Some(Air::Glow(k))).clicked() { pick = Some(Air::Glow(k)); } } if matches!(self.air, Some(Air::Glow(_))) && ui.small_button(format!("{}  Another glow", ic::PLUS)).on_hover_text("A copy with a number. An area that does \"Glow\" switches to it by that number").clicked() { let c = self.course.as_mut().unwrap(); c.mark("add a glow"); let n = new_glow(&c.doc.files); let b = c.doc.files.get(GLOW).unwrap().to_vec(); let f = Arc::make_mut(&mut c.doc.files); f.set(&n, b); pick = Some(Air::Glow(glows(f).iter().position(|x| *x == n).unwrap_or(0))); } }); }
        }
        if let Some(Air::Light(now)) = self.air {
            ui.indent("lights", |ui| for k in used { if item(ui, ic::SUN_DIM, q.dim, &format!("Light {}", k + 1), if k == 0 { "karts" } else { "" }, now == k).clicked() { pick = Some(Air::Light(k)); } });
        }
        if pick.is_some() { self.air = pick; self.mat = None; self.stage_open = false; }
        let mut show = !self.air_off;
        switch(ui, "Show them in the 3D view", &mut show);
        self.air_off = !show;
    }
    pub fn air_facts(&mut self, ui: &mut Ui, ctx: &egui::Context, air: Air) {
        let Some(c) = &self.course else { return }; let l = glows(&c.doc.files); let (file, name, page) = match air { Air::Fog => (FOG, "Fog".to_owned(), "Fog"), Air::Glow(k) => (l.get(k).map_or(GLOW, |x| x), if k == 0 { "Glow".into() } else { format!("Glow, {}", l.get(k).map_or("", |x| x.rsplit('/').next().unwrap_or(x))) }, "Glow (bloom)"), Air::Light(k) => (LIGHT, format!("Light {}", k + 1), "Lights") };
        title(ui, &name);
        note(ui, match air {
            Air::Fog => "Blends far things into one colour.",
            Air::Glow(0) => "Lets bright places shine over their edges.",
            Air::Glow(_) => "Only inside an area that switches to it: an area of the kind that changes the glow, with this file's number as its first setting.",
            Air::Light(0) => "This light falls on karts, characters, items and objects. The road usually has its light painted on.",
            Air::Light(_) => "Hardly any model asks for this light. Light 1 is the one that matters.",
        });
        if more(ui, "How this works") { self.guide(page); return; }
        let Some(old) = self.air_file(file).map(<[u8]>::to_vec) else {
            ui.add_space(8.);
            note(ui, match air { Air::Fog => "This track has no fog.", _ => "This track has no file for this, so the game uses its own values." });
            if primary(ui, &format!("{}  Add it", ic::PLUS)).clicked() {
                // the glow and the lights start as those of one of the game's own courses
                let made = if air == Air::Fog { Ok(new_fog([190, 215, 235])) } else { self.parts.get(file).ok_or("The game's own courses aren't read yet. Try again in a moment.".to_owned()).and_then(|p| std::fs::read(p).map_err(|e| e.to_string())).and_then(|b| Archive::parse(&b)).and_then(|a| a.get(file).map(<[u8]>::to_vec).ok_or("This file is missing from the game".into())) };
                match made { Ok(b) => { let c = self.course.as_mut().unwrap(); c.mark(format!("add {}", name.to_lowercase())); Arc::make_mut(&mut c.doc.files).set(file, b); } Err(e) => self.say(ctx, e) }
            }
            return;
        };
        let mut b = old.clone();
        ui.add_space(6.);
        let fields = |ui: &mut Ui, l: &[Field], b: &mut [u8], base: usize| {
            for f in l.iter().filter(|f| !f.advanced) { control(ui, b"POST", f, b, base); }
            ui.add_space(6.);
            egui::CollapsingHeader::new(RichText::new("Advanced").font(bold(14.))).show(ui, |ui| for f in l.iter().filter(|f| f.advanced) { control(ui, b"POST", f, b, base); });
        };
        match air {
            Air::Fog => {
                let n = (b.len() / FOG_SIZE).min(4);
                if n == 0 { return note(ui, "This fog file is damaged."); }
                self.fog_row = self.fog_row.min(n - 1);
                ui.horizontal_wrapped(|ui| for k in 0..n { if ui.selectable_label(self.fog_row == k, if k == 0 { "Everywhere".into() } else { format!("Fog {}", k + 1) }).on_hover_text("Fog 2 to 4 only appear inside an area that does \"Fog\", with 1 to 3 as its Setting 1").clicked() { self.fog_row = k; } });
                let at = self.fog_row * FOG_SIZE;
                self.fog_curve(ui, &b[at..at + FOG_SIZE]);
                fields(ui, &FOG_FIELDS, &mut b, at);
            }
            Air::Glow(_) => { if b.len() < 0xA4 { return note(ui, "This glow file is damaged."); } fields(ui, &GLOW_FIELDS, &mut b, 0) }
            Air::Light(k) => {
                if k >= lights(&b) { return note(ui, "This light file is damaged."); }
                let at = LIGHT_AT + k * LIGHT_SIZE;
                if b[at + 0x13] == 1 && !self.aim_light(ui, &mut b[at..]) { note(ui, "Drag the dot: the middle is straight from above, the edge from the horizon."); }
                let am = ambient_at(&b, k);
                if am + 8 <= b.len() { control(ui, b"POST", &AMBIENT, &mut b, am); }
                fields(ui, &LIGHT_FIELDS, &mut b, at);
            }
        }
        let now = ui.input(|i| i.time);
        let busy = ui.input(|i| i.pointer.any_down()) || ctx.text_edit_focused();
        if b != old {
            let key = format!("air {air:?}");
            let c = self.course.as_mut().unwrap();
            if self.editing.as_ref().is_none_or(|e| e.0 != key) { c.mark(format!("change {}", name.to_lowercase())); }
            self.editing = Some((key, now));
            Arc::make_mut(&mut c.doc.files).set(file, b);
        } else if !busy && self.editing.as_ref().is_some_and(|e| now - e.1 > 0.5) { self.editing = None; }
    }
    /// How the fog grows with distance, drawn in its own colour.
    fn fog_curve(&self, ui: &mut Ui, r: &[u8]) {
        let q = p();
        let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), 90.), Sense::hover());
        ui.painter().rect_filled(b, 9., q.back);
        let far = get_f32(r, 8).clamp(1000., 2_000_000.) * 1.15;
        let c = egui::Color32::from_rgb(r[12], r[13], r[14]);
        let n = 60;
        for i in 0..n {
            let t = i as f32 / n as f32;
            let k = thickness(r, t * far);
            let x = b.left() + t * b.width();
            ui.painter().rect_filled(egui::Rect::from_min_max(pos2(x, b.bottom() - 3. - k * (b.height() - 20.)), pos2(x + b.width() / n as f32 + 0.5, b.bottom())), 0., c);
        }
        ui.painter().text(b.left_top() + vec2(8., 9.), egui::Align2::LEFT_CENTER, "near", body(12.), q.dim);
        ui.painter().text(b.right_top() + vec2(-8., 9.), egui::Align2::RIGHT_CENTER, format!("{:.0} units away", far), body(12.), q.dim);
        ui.add_space(6.);
    }
    /// A small sky seen from below: the dot is where the light comes from. Answers whether it was moved.
    fn aim_light(&self, ui: &mut Ui, r: &mut [u8]) -> bool {
        let q = p();
        let (b, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 130.), Sense::click_and_drag());
        let mid = b.center();
        let big = 58.;
        ui.painter().circle_filled(mid, big, q.back);
        ui.painter().circle_stroke(mid, big, egui::Stroke::new(1., q.dim));
        ui.painter().circle_stroke(mid, big / 2., egui::Stroke::new(1., q.dim.gamma_multiply(0.4)));
        let (from, to) = (Vec3::from(get_vec(r, 0x18)), Vec3::from(get_vec(r, 0x24)));
        let far = (from - to).length().max(1000.);
        let mut d = (from - to).normalize_or(Vec3::Y);
        let moved = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked());
        if let Some(m) = moved {
            let v = (m - mid) / big;
            let l = v.length().min(1.);
            let (s, c) = (l * std::f32::consts::FRAC_PI_2).sin_cos();
            let v = if l > 0.001 { v.normalized() } else { vec2(0., 0.) };
            d = vec3(v.x * s, c, v.y * s);
            mkw_formats::kmp::set_vec(r, 0x18, (to + d * far).into());
        }
        let flat = vec2(d.x, d.z);
        let dot = mid + if flat.length() > 0.0001 { flat.normalized() * d.y.clamp(-1., 1.).acos().min(std::f32::consts::FRAC_PI_2) / std::f32::consts::FRAC_PI_2 * big } else { vec2(0., 0.) };
        ui.painter().circle_filled(dot, 8., egui::Color32::from_rgb(r[0x34], r[0x35], r[0x36]));
        ui.painter().circle_stroke(dot, 8., egui::Stroke::new(2., q.accent));
        moved.is_some()
    }
}
