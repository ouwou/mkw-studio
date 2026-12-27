//! The game's letters: look at every sign, replace or add some, or use a whole other typeface.
use ab_glyph::{Font as _, FontVec, ScaleFont};
use egui::{Align2, Color32, Rect, Sense, Ui, pos2, vec2};
use mkw_formats::archive::{Archive, yaz0_pack};
use mkw_models::{font::{Font, Glyph}, tex::Image};

use crate::App;
use crate::menus::FONTS;
use crate::theme::{icon as ic, *};
type Res<T> = Result<T, String>;
/// How signs are drawn from a typeface.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Style { /** Height of the letters against the original's, 1 is the same. */ pub size: f32, /** Up or down, in points. */ pub lift: f32, pub fill: [u8; 3], pub fill_low: [u8; 3], pub edge: [u8; 3], /** Width of the outline in points, 0 for none. */ pub edge_width: f32, pub spacing: f32 }
impl Default for Style { fn default() -> Self { Self { size: 1., lift: 0., fill: [255; 3], fill_low: [255; 3], edge: [0; 3], edge_width: 0., spacing: 0. } } }
pub const NAMES: [(&str, &str, &str); 6] = [
    ("tt_kart_font_rodan_ntlg_pro_b", "Numbers and signs", "Big plain signs"), ("kart_kanji_font", "Words", "Nearly all words in the game"), ("tt_kart_extension_font", "Buttons and marks", "Pictures of buttons inside texts"),
    ("indicator_font", "Icons", "Small pictures in texts"), ("mario_font_number_blue", "Race numbers, blue", "Points and results"), ("mario_font_number_red", "Race numbers, red", "Points and results")];
fn typeface(b: Vec<u8>) -> Res<FontVec> { FontVec::try_from_vec(b.clone()).or_else(|_| FontVec::try_from_vec_and_index(b, 0)).map_err(|_| "That isn't a typeface the studio can read. Use a .ttf or .otf file.".into()) }
/// Where capitals begin and end, and how large to write.
fn measure(f: &Font, t: &FontVec, s: &Style) -> (f32, f32, f32) {
    // capitals as high as the original's
    let own = |c: char| { let g = f.glyph(c)?; f.signs.get(&(c as u16))?; let w = g.image.w as usize; let rows: Vec<usize> = (0..g.image.h as usize).filter(|y| (0..w).any(|x| g.image.rgba[(y * w + x) * 4 + 3] > 100)).collect(); Some((*rows.first()? as f32, *rows.last()? as f32 + 1.)) };
    let (top, foot, like) = ['H', 'A', '0', '8'].iter().find_map(|c| own(*c).map(|x| (x.0, x.1, *c))).unwrap_or((f.cell.1 as f32 * 0.15, f.cell.1 as f32 * 0.8, 'H'));
    let unit = t.outline_glyph(t.glyph_id(like).with_scale(100.)).map_or(70., |o| o.px_bounds().height()).max(1.); let em = (foot - top) * s.size / unit * 100.; (top, foot, em)
}
/// Makes room for the tails of g and y, which the game's letters have little of: a bit higher, then smaller.
fn with_tails(f: &Font, t: &FontVec, s: &Style) -> Style {
    let (_, foot, em) = measure(f, t, s); let tail = "gjpqy".chars().filter_map(|c| t.outline_glyph(t.glyph_id(c).with_scale(em))).map(|o| o.px_bounds().max.y).fold(0f32, f32::max) + s.edge_width;
    let over = foot + tail - s.lift - (f.cell.1 as f32 - 0.5); if over <= 0. || tail <= 0. { return s.clone(); } let up = over.min(2.); Style { lift: s.lift + up, size: s.size * ((tail - (over - up)) / tail).clamp(0.7, 1.), ..s.clone() }
}
/// One sign of a typeface as the game stores it. None if the typeface doesn't have it.
fn sign(f: &Font, t: &FontVec, c: char, s: &Style) -> Option<Glyph> {
    let id = t.glyph_id(c); if id.0 == 0 { return None; }
    let (top, foot, em) = measure(f, t, s);
    let (h, pad) = (f.cell.1 as usize, s.edge_width.ceil().max(0.) as i32 + 1); let step = t.as_scaled(em).h_advance(id) + s.spacing;
    let empty = || Glyph { image: Image::plain(1, h as u32, [255, 255, 255, 0]), left: 0, wide: 1, step: step.round().clamp(1., 127.) as i8 };
    let Some(o) = t.outline_glyph(id.with_scale(em)) else { return Some(empty()) }; let b = o.px_bounds();
    let w = (b.width().ceil() as i32 + pad * 2).clamp(1, 250) as usize; let mut cover = vec![0f32; w * h];
    let y0 = foot + b.min.y - s.lift; let (fy, iy) = (y0 - y0.floor(), y0.floor() as i32);
    o.draw(|x, y, v| { for (k, part) in [(0, 1. - fy), (1, fy)] { let (x, y) = (x as i32 + pad, y as i32 + iy + k); if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) { let c = &mut cover[y as usize * w + x as usize]; *c = (*c + v * part).min(1.); } } });
    let r = s.edge_width; let n = r.ceil() as i32;
    let rgba = (0..w * h).flat_map(|i| {
        let (x, y) = ((i % w) as i32, (i / w) as i32); let a = cover[i];
        let e = if r <= 0. { a } else { let mut m = a; for dy in -n..=n { for dx in -n..=n { let (q, p) = (x + dx, y + dy); if (0..w as i32).contains(&q) && (0..h as i32).contains(&p) { let d = ((dx * dx + dy * dy) as f32).sqrt(); m = m.max(cover[p as usize * w + q as usize] * (r + 0.5 - d).clamp(0., 1.)); } } } m };
        let k = ((y as f32 - top) / (foot - top).max(1.)).clamp(0., 1.); let c = [0, 1, 2].map(|n| { let f = s.fill[n] as f32 * (1. - k) + s.fill_low[n] as f32 * k; if e > 0. { (f * a + s.edge[n] as f32 * (e - a).max(0.)) / e } else { f } });
        [c[0] as u8, c[1] as u8, c[2] as u8, (e * 255.).round() as u8]
    }).collect();
    Some(Glyph { image: Image { w: w as u32, h: h as u32, rgba }, left: (b.min.x - pad as f32).round().clamp(-127., 127.) as i8, wide: w as u8, step: step.round().clamp(1., 127.) as i8 })
}
/// Draws every sign the typeface has again, and adds the ones in `more`. Returns how many changed and which it lacks.
pub fn retype(f: &mut Font, face: Vec<u8>, s: &Style, all: bool, more: &str) -> Res<(usize, String)> {
    let t = typeface(face)?; let mut l: Vec<char> = if all { f.signs.keys().filter_map(|c| char::from_u32(*c as u32)).filter(|c| !('\u{E000}'..='\u{F8FF}').contains(c)).collect() } else { vec![] };
    l.extend(more.chars().filter(|c| !c.is_control())); l.sort(); l.dedup(); let base = f.clone(); let s = &with_tails(f, &t, s); let (mut n, mut none) = (0, String::new());
    for c in l { match sign(&base, &t, c, s) { Some(g) => { f.put(c, g)?; n += 1; } None => none.push(c) } }
    if n == 0 { return Err("The typeface has none of these signs.".into()); } Ok((n, none))
}
/// Fits any picture into a sign.
pub fn from_picture(f: &Font, i: &Image) -> Glyph { let h = f.cell.1 as u32; let w = (i.w * h / i.h.max(1)).clamp(1, 250); let i = i.resized(w, h); Glyph { image: i, left: 0, wide: w as u8, step: w.min(127) as i8 } }
#[derive(Default)]
pub struct Letters { file: Option<(Archive, Vec<(String, Font)>)>, which: usize, sel: Option<u16>, tex: std::collections::HashMap<u16, egui::TextureHandle>, style: Style, more: String, undo: Vec<Vec<u8>>, pub bad: Option<String>, face: Option<(String, Vec<u8>)> }
impl Letters { pub fn forget(&mut self) { *self = Self { style: self.style.clone(), face: self.face.take(), ..Default::default() }; } pub fn count(&self) -> usize { self.file.as_ref().and_then(|f| f.1.get(self.which)).map_or(0, |f| f.1.signs.len()) } }
pub fn read(a: &Archive) -> Vec<(String, Font)> { a.entries.iter().filter_map(|e| Some((e.path.clone(), Font::parse(e.data.as_ref()?).ok()?))).collect() }
impl App {
    fn load_letters(&mut self) {
        if self.letters.file.is_some() || self.letters.bad.is_some() { return; }
        let from = self.file_source(FONTS).0;
        match std::fs::read(&from).map_err(|e| e.to_string()).and_then(|b| Archive::parse(&b)) { Ok(a) => { let l = read(&a); self.letters.which = l.iter().position(|x| x.0.contains("kanji")).unwrap_or(0); self.letters.file = Some((a, l)); } Err(e) => self.letters.bad = Some(e) }
    }
    fn keep_letters(&mut self, ctx: &egui::Context) {
        if self.cups.open.is_none() { self.look_for_dists(); } if self.cups.open.is_none() { self.new_dist("My Distribution"); }
        let l = &mut self.letters; let Some((a, f)) = &mut l.file else { return }; let (n, x) = &f[l.which];
        let b = match x.write() { Ok(b) => b, Err(e) => { self.say(ctx, e); return; } }; l.undo.push(a.get(n).unwrap_or_default().to_vec()); a.set(n, b); l.tex.clear();
        let packed = yaz0_pack(&a.write(), 32); let r = self.keep_files(&[(FONTS.into(), packed)]); self.menu.forget_font(); self.say(ctx, match r { Ok(n) => format!("The letters are changed in {n}"), Err(e) => e });
    }
    pub fn letters_view(&mut self, ui: &mut Ui) {
        self.load_letters(); let q = p(); let l = &mut self.letters; let r = ui.available_rect_before_wrap();
        if let Some(b) = &l.bad { ui.painter().text(r.center(), Align2::CENTER_CENTER, b, body(15.), q.bad); return; }
        let Some((_, fonts)) = &l.file else { return };
        egui::Frame::new().inner_margin(12).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| for (i, (n, _)) in fonts.iter().enumerate() { let s = n.rsplit('/').next().unwrap().trim_end_matches(".brfnt"); let x = NAMES.iter().find(|x| x.0 == s); if ui.selectable_label(l.which == i, x.map_or(s, |x| x.1)).on_hover_text(x.map_or("", |x| x.2)).clicked() { l.which = i; l.tex.clear(); l.sel = None; } });
            ui.add_space(6.); let (_, f) = &fonts[l.which]; let codes: Vec<u16> = f.signs.keys().copied().collect(); let n = ((ui.available_width()) / 58.).max(1.) as usize;
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 58., codes.len().div_ceil(n), |ui, rows| for k in rows { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 4.; for c in codes.iter().skip(k * n).take(n) {
                let (r, resp) = ui.allocate_exact_size(vec2(54., 54.), Sense::click()); let g = &f.glyphs[f.signs[c] as usize]; if l.sel == Some(*c) || resp.hovered() { ui.painter().rect_filled(r, 6., q.hover); } else { ui.painter().rect_filled(r, 6., Color32::from_gray(70)); }
                let t = l.tex.entry(*c).or_insert_with(|| ui.ctx().load_texture(format!("sign{c}"), if g.image.w * g.image.h == 0 { egui::ColorImage::filled([1, 1], Color32::TRANSPARENT) } else { egui::ColorImage::from_rgba_unmultiplied([g.image.w as usize, g.image.h as usize], &g.image.rgba) }, egui::TextureOptions::LINEAR));
                let z = (46. / g.image.w.max(g.image.h) as f32).min(1.5); ui.painter().image(t.id(), Rect::from_center_size(r.center(), vec2(g.image.w as f32, g.image.h as f32) * z), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
                if l.sel == Some(*c) { outline(ui, r, 6., 2., q.accent); } if resp.on_hover_text(format!("{}   U+{c:04X}", char::from_u32(*c as u32).unwrap_or(' '))).clicked() { l.sel = Some(*c); }
            } }); });
        });
    }
    pub fn letters_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        self.load_letters(); title(ui, "Letters"); note(ui, "Every sign the game can write. Changes go into your distribution."); let mut keep = false; let mut say = None;
        let l = &mut self.letters; let Some((a, fonts)) = &mut l.file else { return }; let (n, f) = &mut fonts[l.which];
        if !l.undo.is_empty() && ui.button(format!("{}  Undo the last change", ic::ARROW_COUNTER_CLOCKWISE)).clicked() && let Some(b) = l.undo.pop() && let Ok(x) = Font::parse(&b) { *f = x; a.set(n, b); keep = true; }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if let Some(c) = l.sel && let Some(i) = f.signs.get(&c).copied() {
                head(ui, &format!("Sign {}", char::from_u32(c as u32).filter(|c| !('\u{E000}'..='\u{F8FF}').contains(c)).map_or(format!("U+{c:04X}"), String::from)));
                if let Some(t) = l.tex.get(&c) { let g = &f.glyphs[i as usize].image; let z = (150. / g.h as f32).min(240. / g.w as f32); egui::Frame::new().fill(Color32::from_gray(70)).corner_radius(8).inner_margin(8).show(ui, |ui| ui.image((t.id(), vec2(g.w as f32, g.h as f32) * z))); }
                ui.horizontal(|ui| {
                    if ui.button(format!("{}  Replace", ic::IMAGE)).on_hover_text("With any PNG. Clear parts stay clear").clicked() && let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "bmp"]).pick_file() { match image::open(&p) { Ok(x) => { let x = x.to_rgba8(); let g = from_picture(f, &Image { w: x.width(), h: x.height(), rgba: x.into_raw() }); f.glyphs[i as usize] = g; keep = true; } Err(e) => say = Some(e.to_string()) } }
                    if ui.button(format!("{}  Export", ic::EXPORT)).clicked() && let Some(p) = rfd::FileDialog::new().set_file_name(format!("{c:04X}.png")).save_file() { let g = &f.glyphs[i as usize].image; say = Some(image::save_buffer(&p, &g.rgba, g.w, g.h, image::ExtendedColorType::Rgba8).map_or_else(|e| e.to_string(), |()| "Exported".into())); }
                });
                let g = &mut f.glyphs[i as usize]; let (mut a, mut b) = (g.left as f32, g.step as f32);
                let r = slide(ui, "Room before it", &mut a, -40.0..=40.0, "#") | slide(ui, "Room it takes", &mut b, 0.0..=127.0, "#"); (g.left, g.step) = (a as i8, b as i8); keep |= r.drag_stopped() || r.lost_focus();
            }
            head(ui, "Another typeface"); note(ui, "Draws the signs again from any .ttf or .otf. Words only need to fit where they stand, so narrow faces work best.");
            if wide(ui, &l.face.as_ref().map_or("Choose a typeface".into(), |x| x.0.clone())).clicked() && let Some(p) = rfd::FileDialog::new().add_filter("Typefaces", &["ttf", "otf", "ttc"]).pick_file() { match std::fs::read(&p) { Ok(b) => l.face = Some((p.file_stem().unwrap_or_default().to_string_lossy().into(), b)), Err(e) => say = Some(e.to_string()) } }
            let s = &mut l.style; slide(ui, "Size", &mut s.size, 0.5..=1.6, ""); slide(ui, "Up or down", &mut s.lift, -12.0..=12.0, ""); slide(ui, "Room between", &mut s.spacing, -6.0..=12.0, "");
            let colour = matches!(f.format, 4 | 5 | 6 | 14);
            if colour { row(ui, "Colour, top to foot", |ui| { ui.color_edit_button_srgb(&mut s.fill_low); ui.color_edit_button_srgb(&mut s.fill); }); slide(ui, "Outline", &mut s.edge_width, 0.0..=6.0, ""); if s.edge_width > 0. { row(ui, "Outline colour", |ui| _ = ui.color_edit_button_srgb(&mut s.edge)); } } else { note(ui, "The menus give these letters their colour themselves."); }
            if let Some((_, b)) = &l.face {
                let mut done = None; let style = if colour { l.style.clone() } else { Style { fill: [255; 3], fill_low: [255; 3], edge_width: 0., ..l.style.clone() } };
                if primary(ui, "Draw all signs again").clicked() { done = Some(retype(f, b.clone(), &style, true, "")); }
                ui.add_space(6.); ui.add(egui::TextEdit::singleline(&mut l.more).hint_text("Signs to add, such as ñ ø Ж").desired_width(f32::INFINITY));
                if wide(ui, "Add these signs").clicked() { done = Some(retype(f, b.clone(), &style, false, &l.more)); }
                match done { Some(Ok((n, none))) => { keep = true; say = Some(if none.is_empty() { format!("{n} signs drawn") } else { format!("{n} signs drawn. The typeface doesn't have: {}", none.chars().take(40).collect::<String>()) }); } Some(Err(e)) => say = Some(e), None => {} }
            }
        });
        if keep { self.keep_letters(ctx); } if let Some(s) = say { self.say(ctx, s); }
    }
    pub fn letters_test(&mut self, ctx: &egui::Context) -> Res<usize> { self.load_letters(); let l = &mut self.letters; let (_, f) = &mut l.file.as_mut().ok_or("no letters")?.1[l.which]; let r = retype(f, include_bytes!("../assets/Bold.ttf").to_vec(), &Style::default(), true, "Ж")?.0; self.keep_letters(ctx); Ok(r) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_typeface_goes_in() {
        let p = crate::settings::Settings::load().files().join(FONTS); let Ok(b) = std::fs::read(p) else { return }; let l = read(&Archive::parse(&b).unwrap()); let mut f = l.into_iter().find(|x| x.0.contains("kanji")).unwrap().1;
        let n = f.signs.len(); let (done, _) = retype(&mut f, include_bytes!("../assets/Bold.ttf").to_vec(), &Style::default(), true, "ĐđŽ").unwrap(); assert!(done > 90, "{done}"); let g = Font::parse(&f.write().unwrap()).unwrap(); assert!(g.signs.len() >= n); assert!(g.glyph('H').unwrap().image.rgba.iter().skip(3).step_by(4).any(|a| *a > 200));
    }
}
