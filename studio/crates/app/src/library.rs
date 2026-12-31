//! Every track the studio knows about: folders, search, tags and preview pictures.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use egui::{Align2, Rect, RichText, Sense, Ui, pos2, vec2};
use glam::{Mat4, Vec3, Vec4, vec3};
use mkw_formats::kmp::*;
use mkw_models::render::{Inst, Item, Renderer, Style, View};
use serde::{Deserialize, Serialize};

use crate::course::{Course, obj_model, turn};
use crate::theme::{icon as ic, *};
use crate::jobs::{Job, finished};
use crate::packs::{self, Track};
use crate::{App, Page, vfs};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes { pub tags: BTreeMap<String, BTreeSet<String>> }
impl Notes {
    pub fn load(root: &Path) -> Self { std::fs::read(root.join("tags.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn save(&self, root: &Path) -> Result<(), String> { vfs::write_safely(&root.join("tags.json"), &serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?) }
}
pub struct Library {
    pub all: Vec<Track>,
    /// Tracks picked with Ctrl or Shift, for adding to a distribution.
    pub picked: BTreeSet<PathBuf>,
    from: usize,
    /// Only this folder: 0 is the user's own library, then the added ones.
    pub pack: Option<usize>,
    scan: Option<Job<Result<Vec<Track>, String>>>,
    pub notes: Notes,
    pub find: String,
    pub tag: Option<String>,
    pub pics: HashMap<PathBuf, Option<egui::TextureHandle>>,
    ask: Sender<(PathBuf, PathBuf)>,
    got: Receiver<(PathBuf, Option<image::RgbaImage>)>,
    pub new_tag: String,
    pub sel: Option<PathBuf>,
}
pub const W: u32 = 480;
pub const H: u32 = 270;

pub fn label(p: &Path) -> String {
    let n = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    // the game's own courses have names of their own
    if p.parent().is_some_and(|d| d.ends_with("files/Race/Course")) && let Some(s) = crate::play::places().find(|s| s.1.1 == n) { return s.1.0.into(); }
    n
}
/// Everything of a track that can be drawn, put into the renderer.
pub fn stage(r: &mut Renderer, c: &Course) -> Vec<Item> {
    r.clear();
    let one = Inst { m: Mat4::IDENTITY, mark: [0.; 4] };
    let mut items = vec![];
    let mut ids = HashMap::new();
    for (n, sky) in [("vrcorn_model.brres", true), ("course_model.brres", false)] { if let Some(m) = c.models.get(n) { items.push(Item { model: r.add(m.clone()), at: vec![one], sky }); } }
    let mut by = BTreeMap::<usize, Vec<Inst>>::new();
    for g in c.doc.kmp.rows(b"GOBJ") {
        if let Some((n, m)) = obj_model(c, get_u16(g, 0)) {
            let id = *ids.entry(n.clone()).or_insert_with(|| r.add(m.clone()));
            by.entry(id).or_default().push(Inst { m: turn(get_vec(g, 4).into(), get_vec(g, 16).into(), get_vec(g, 28).into()), mark: [0.; 4] });
        }
    }
    items.extend(by.into_iter().map(|(model, at)| Item { model, at, sky: false }));
    items
}
/// One picture from anywhere, looking along `dir`. `wide` is the height of the view in radians.
pub fn look(r: &mut Renderer, items: &[Item], solid: &[mkw_models::render::Flat], over: &[mkw_models::render::Flat], eye: Vec3, dir: Vec3, wide: f32, w: u32, h: u32) -> Result<image::RgbaImage, String> { look_on(r, items, solid, over, eye, dir, wide, w, h, [0.32, 0.5, 0.72, 1.]) }
/// The same in front of a colour of choice.
#[allow(clippy::too_many_arguments)]
pub fn look_on(r: &mut Renderer, items: &[Item], solid: &[mkw_models::render::Flat], over: &[mkw_models::render::Flat], eye: Vec3, dir: Vec3, wide: f32, w: u32, h: u32, back: [f32; 4]) -> Result<image::RgbaImage, String> {
    let dir = dir.normalize_or(Vec3::NEG_Z);
    let up = if dir.y.abs() > 0.99 { Vec3::NEG_Z } else { Vec3::Y };
    let rt = dir.cross(up).normalize();
    let look = Mat4::from_cols(rt.extend(0.), rt.cross(dir).extend(0.), (-dir).extend(0.), Vec4::W).transpose();
    let v = View { clip: Mat4::perspective_infinite_reverse_rh(wide, w as f32 / h as f32, 20.) * Mat4::look_to_rh(eye, dir, up), look, eye, style: Style::Rendered, cut: 1e9, back };
    let (t, _) = r.draw(0, [w * 2, h * 2], &v, items, solid, over, 0.);
    let i = r.read(&t)?;
    let mut big = image::RgbaImage::from_raw(i.w, i.h, i.rgba).ok_or("picture")?;
    big.pixels_mut().for_each(|p| p.0[3] = 255);
    Ok(image::imageops::resize(&big, w, h, image::imageops::FilterType::Triangle))
}
/// What a player sees on the starting grid, from a little higher up.
pub fn picture(r: &mut Renderer, c: &Course, w: u32, h: u32) -> Result<image::RgbaImage, String> {
    let items = stage(r, c);
    let k = c.doc.kmp.rows(b"KTPT").first().ok_or("No start position")?;
    let yaw = heading(get_vec(k, 12)).to_radians();
    let f = vec3(yaw.sin(), 0., yaw.cos());
    let at = Vec3::from(get_vec(k, 0));
    let mut spots = vec![(at - f * 700. + Vec3::Y * 620., f), (at + Vec3::Y * 350., f)];
    for part in [4, 2] { let i = c.lap.len() / part; if let (Some(a), Some(b)) = (c.lap.get(i), c.lap.get(i + 4)) { let f = (*b - *a).normalize_or(f); spots.push((*a - f * 500. + Vec3::Y * 420., f)); } }
    let mut best: Option<(f32, image::RgbaImage)> = None;
    for (eye, f) in spots {
        let small = look(r, &items, &[], &[], eye, f - Vec3::Y * 0.12, 1.05, w, h)?;
        // a camera inside a wall sees nearly one colour
        let l: Vec<f32> = small.pixels().step_by(37).map(|p| p.0[0] as f32 * 0.3 + p.0[1] as f32 * 0.59 + p.0[2] as f32 * 0.11).collect();
        let mean = l.iter().sum::<f32>() / l.len() as f32;
        let spread = (l.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / l.len() as f32).sqrt();
        if best.as_ref().is_none_or(|b| spread > b.0) { best = Some((spread, small)); }
        if best.as_ref().is_some_and(|b| b.0 > 14.) { break; }
    }
    best.map(|b| b.1).ok_or("picture".into())
}
impl Library {
    pub fn new(ctx: &egui::Context) -> Self {
        let (ask, rx) = channel::<(PathBuf, PathBuf)>();
        let (tx, got) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut r = None;
            let mut todo: Vec<(PathBuf, PathBuf)> = vec![];
            loop {
                // the newest wish first: that's what is on screen
                if todo.is_empty() { let Ok(x) = rx.recv() else { return }; todo.push(x); }
                todo.extend(rx.try_iter());
                let (track, png) = todo.pop().unwrap();
                let fresh = crate::vfs::changed;
                let mut img = if fresh(&png) >= fresh(&track) { image::open(&png).ok().map(|i| i.to_rgba8()) } else { None };
                if img.is_none() {
                    if r.is_none() { r = Renderer::headless().ok(); }
                    img = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| picture(r.as_mut()?, &Course::open(&track).ok()?, W, H).ok())).ok().flatten();
                    if let Some(i) = &img { _ = std::fs::create_dir_all(png.parent().unwrap()); _ = i.save(&png); }
                }
                if tx.send((track, img)).is_err() { return; }
                ctx.request_repaint();
            }
        });
        Self { all: vec![], picked: BTreeSet::new(), from: 0, pack: None, scan: None, notes: Notes::default(), find: String::new(), tag: None, pics: HashMap::new(), ask, got, new_tag: String::new(), sel: None }
    }
    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok((p, i)) = self.got.try_recv() {
            let t = i.map(|i| ctx.load_texture(p.to_string_lossy(), egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i), egui::TextureOptions::LINEAR));
            self.pics.insert(p, t);
        }
        // pictures come back from disk quickly, so far-away ones needn't stay in memory
        if self.pics.len() > 700 { self.pics.clear(); }
         if let Some(Ok(v)) = finished(&mut self.scan) { self.all.retain(|t| t.pack == 0); self.all.extend(v); self.sort(); } }
    /// The picture of a track; asks for it the first time.
    pub fn pic(&mut self, png: &Path, track: &Path) -> Option<egui::TextureHandle> {
        if let Some(t) = self.pics.get(track) { return t.clone(); }
        self.pics.insert(track.into(), None);
        _ = self.ask.send((track.into(), png.into()));
        None
    }
    pub fn scanning(&self) -> bool { self.scan.is_some() }
    fn sort(&mut self) { self.all.sort_by_cached_key(|t| (t.name.to_lowercase(), t.pack)); }
    pub fn find(&self, p: &Path) -> Option<&Track> { self.all.iter().find(|t| t.path == p) }
    pub fn refresh(&mut self, ctx: &egui::Context, root: &Path, more: &[PathBuf]) {
        let own = packs::read(&root.join("tracks"), 0);
        self.all.retain(|t| t.pack != 0);
        self.all.extend(own);
        self.sort();
        let more = more.to_vec();
        self.scan = Some(Job::start(ctx, "Reading your packs", move || Ok(std::thread::scope(|s| {
            let all: Vec<_> = more.iter().enumerate().map(|(i, d)| s.spawn(move || packs::read(d, i + 1))).collect();
            all.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
        }))));
        self.notes = Notes::load(root);
    }
    /// Tags changed by an assistant show up here too.
    pub fn look_outside(&mut self, root: &Path) { let n = Notes::load(root); if n.tags != self.notes.tags { self.notes = n; } }
    fn keep(&self, root: &Path) -> Result<(), String> {
        self.notes.save(root)
    }
}
/// The file a track's picture is kept in.
pub fn picture_name(p: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    p.hash(&mut h);
    format!("{:016x}.png", h.finish())
}
/// "Midnightv1.4", or the pack around a folder that only says "Tracks".
pub fn pack_name(p: &Path) -> String {
    let n = |p: &Path| p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let own = n(p);
    if ["tracks", "streams", "course", "race", "wu8-files", "patch-dir"].contains(&own.to_lowercase().as_str()) && let Some(d) = p.parent() { return format!("{} ({own})", n(d)); }
    own
}
impl App {
    fn pick_bar(&mut self, ui: &mut Ui, hits: &[Track]) {
        ui.horizontal(|ui| {
            ui.label(dim(format!("{} tracks", hits.len())));
            if ui.button("Pick all of these").on_hover_text("Picks every track shown by the search, folder and tag").clicked() { self.lib.picked = hits.iter().map(|t| t.path.clone()).collect(); }
            if !self.lib.picked.is_empty() {
                ui.label(RichText::new(format!("{} picked", self.lib.picked.len())).color(p().accent).font(bold(13.)));
                if ui.button("Pick none").clicked() { self.lib.picked.clear(); }
                let to = self.cups.open.as_ref().map_or("a new distribution".into(), |o| o.1.name.clone());
                let got = |l: &Library| -> Vec<Track> { l.all.iter().filter(|t| l.picked.contains(&t.path)).cloned().collect() };
                let ctx = ui.ctx().clone();
                if ui.button(format!("{}  Add to cup", ic::PLUS)).on_hover_text(format!("Adds them to the open cup of {to}")).clicked() { let t = got(&self.lib); self.add_tracks(&ctx, &t, None); }
                if ui.button(format!("{}  Add as cups of 4", ic::TROPHY)).on_hover_text(format!("Makes new cups of four in {to}. You can change the size there")).clicked() { let t = got(&self.lib); self.add_tracks(&ctx, &t, Some(4)); }
            }
        });
        ui.add_space(6.);
    }
    pub fn library_page(&mut self, ui: &mut Ui) {
        let q = p();
        let ctx = ui.ctx().clone();
        let root = self.set.library.clone();
        egui::Panel::left("folders").default_size(270.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
            title(ui, "Library");
            note(ui, if self.lib.scan.is_some() { "Reading your packs…".into() } else { format!("{} tracks", self.lib.all.len()) });
            ui.add_space(6.);
            if primary(ui, &format!("{}  Import tracks", ic::PLUS)).on_hover_text("Copies track files into your library folder").clicked()
                && let Some(f) = rfd::FileDialog::new().add_filter("Mario Kart Wii tracks", &["szs", "wbz", "wlz", "wu8"]).pick_files() { self.import(&ctx, &f); }
            if wide(ui, &format!("{}  Add a folder or pack", ic::FOLDER_PLUS)).on_hover_text("Shows every track of a folder or a whole distribution, with its names. Nothing in it is copied or changed").clicked()
                && let Some(d) = rfd::FileDialog::new().pick_folder() { self.add_source(&ctx, d); }
            if wide(ui, &format!("{}  Add a zip", ic::FILE_ZIP)).on_hover_text("Shows the tracks in a zipped pack or mod. It stays zipped. Zips inside added folders are found by themselves").clicked()
                && let Some(l) = rfd::FileDialog::new().add_filter("Zipped packs", &["zip"]).pick_files() { for f in l { self.add_source(&ctx, f); } }
            head(ui, "Folders");
            let mut n = vec![0usize; self.set.sources.len() + 1];
            self.lib.all.iter().for_each(|t| if let Some(c) = n.get_mut(t.pack) { *c += 1; });
            if item(ui, ic::SQUARES_FOUR, q.text, "All folders", &self.lib.all.len().to_string(), self.lib.pack.is_none()).clicked() { self.lib.pack = None; }
            if item(ui, ic::BOOKS, q.accent, "My library", &n[0].to_string(), self.lib.pack == Some(0)).on_hover_text(root.display().to_string()).clicked() { self.lib.pack = Some(0); }
            let mut drop = None;
            for (i, s) in self.set.sources.iter().enumerate() {
                let r = item(ui, ic::FOLDER, q.dim, &pack_name(s), &n[i + 1].to_string(), self.lib.pack == Some(i + 1)).on_hover_text(format!("{}\nRight-click to stop showing it", s.display()));
                if r.clicked() { self.lib.pack = Some(i + 1); }
                r.context_menu(|ui| if ui.button("Stop showing this folder").clicked() { drop = Some(i); ui.close(); });
            }
            if let Some(i) = drop { self.set.sources.remove(i); self.lib.pack = None; _ = self.set.save(); self.lib.refresh(&ctx, &root, &self.set.sources); }
            head(ui, "Tags");
            if item(ui, ic::SQUARES_FOUR, q.text, "Everything", "", self.lib.tag.is_none()).clicked() { self.lib.tag = None; }
            let mut n = BTreeMap::<String, usize>::new();
            self.lib.notes.tags.values().flatten().for_each(|t| *n.entry(t.clone()).or_default() += 1);
            for (t, c) in n { if item(ui, ic::TAG, q.accent, &t, &c.to_string(), self.lib.tag.as_ref() == Some(&t)).clicked() { self.lib.tag = Some(t); } }
        });
        if let Some(s) = self.lib.sel.clone() {
            egui::Panel::right("about").default_size(330.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
                let t = self.lib.find(&s).cloned().unwrap_or(Track { name: label(&s), path: s.clone(), by: String::new(), pack: 0, slot: None });
                title(ui, &t.name);
                if !t.by.is_empty() { note(ui, format!("by {}", t.by)); }
                let r = ui.allocate_exact_size(vec2(ui.available_width(), ui.available_width() * 9. / 16.), Sense::hover()).0;
                if let Some(Some(t)) = self.lib.pics.get(&s) { cover(ui, t, r, 10.); }
                ui.add_space(6.);
                if primary(ui, &format!("{}  Open in the editor", ic::PENCIL_SIMPLE)).clicked() { self.open(&ctx, &s); }
                if crate::create::drawing_of(&self.set.library, &s).is_file() && ui.button(format!("{}  Edit the drawing", ic::PATH)).on_hover_text("Opens the line this track was made from. Building it again replaces changes made in the editor").clicked() { self.redraw(&ctx, &s); }
                value(ui, "Size", s.metadata().map(|m| format!("{:.1} MB", m.len() as f32 / 1048576.)).unwrap_or_default());
                note(ui, s.display().to_string());
                head(ui, "Tags");
                let key = t.name.clone();
                let mut gone = None;
                ui.horizontal_wrapped(|ui| for t in self.lib.notes.tags.get(&key).into_iter().flatten() { if ui.button(format!("{t}  {}", ic::X)).on_hover_text("Remove this tag").clicked() { gone = Some(t.clone()); } });
                let mut changed = gone.is_some();
                if let Some(t) = gone { let e = self.lib.notes.tags.get_mut(&key).unwrap(); e.remove(&t); if e.is_empty() { self.lib.notes.tags.remove(&key); } }
                let e = ui.add(egui::TextEdit::singleline(&mut self.lib.new_tag).hint_text("New tag, then Enter").desired_width(f32::INFINITY));
                if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.lib.new_tag.trim().is_empty() {
                    let t = std::mem::take(&mut self.lib.new_tag).trim().to_owned();
                    self.lib.notes.tags.entry(key).or_default().insert(t);
                    changed = true;
                }
                if changed && let Err(e) = self.lib.keep(&root) { self.say(&ctx, e); }
            });
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back).inner_margin(14)).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.lib.find).hint_text(format!("{}  Search names and authors", ic::MAGNIFYING_GLASS)).desired_width(360.));
            ui.add_space(8.);
            let f = self.lib.find.to_lowercase();
            let l = &self.lib;
            let hits: Vec<Track> = l.all.iter().filter(|p| l.pack.is_none_or(|k| k == p.pack) && (f.is_empty() || p.name.to_lowercase().contains(&f) || p.by.to_lowercase().contains(&f)) && l.tag.as_ref().is_none_or(|t| l.notes.tags.get(&p.name).is_some_and(|x| x.contains(t)))).cloned().collect();
            self.pick_bar(ui, &hits);
            if hits.is_empty() { ui.add_space(60.); ui.vertical_centered(|ui| { title(ui, "Nothing here yet"); note(ui, "Import tracks, or add a folder that has some."); }); return; }
            let cols = (ui.available_width() / 250.).floor().max(1.) as usize;
            let w = (ui.available_width() - 12. * (cols as f32 - 1.) - 10.) / cols as f32;
            let h = w * 9. / 16. + 34.;
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, h + 12., hits.len().div_ceil(cols), |ui, rows| for row in rows {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.;
                    for (i, t) in hits.iter().enumerate().skip(row * cols).take(cols) {
                        let p = &t.path;
                        let (r, resp) = ui.allocate_exact_size(vec2(w, h + 12.), Sense::click());
                        let r = Rect::from_min_size(r.min, vec2(w, h));
                        let on = self.lib.sel.as_ref() == Some(p) || self.lib.picked.contains(p);
                        ui.painter().rect_filled(r, 10., if resp.hovered() || on { q.hover } else { q.panel });
                        let pic = Rect::from_min_size(r.min, vec2(w, h - 34.));
                        match self.lib.pic(&root.join("previews").join(picture_name(p)), p) { Some(t) => cover(ui, &t, pic, 10.), None => _ = ui.painter().text(pic.center(), Align2::CENTER_CENTER, ic::IMAGE, body(30.), q.dim) }
                        ui.painter().with_clip_rect(r.shrink(6.)).text(pos2(r.left() + 10., r.bottom() - 17.), Align2::LEFT_CENTER, &t.name, bold(13.), q.text);
                        if self.lib.picked.contains(p) { ui.painter().text(pic.right_top() + vec2(-10., 10.), Align2::RIGHT_TOP, ic::CHECK_CIRCLE, body(24.), q.accent); }
                        if on { outline(ui, r, 10., 2., q.accent); }
                        if resp.clicked() {
                            let m = ui.input(|i| i.modifiers);
                            if m.shift { let (a, b) = (self.lib.from.min(i), self.lib.from.max(i)); self.lib.picked.extend(hits[a..=b.min(hits.len() - 1)].iter().map(|t| t.path.clone())); }
                            else if m.command { if !self.lib.picked.remove(p) { self.lib.picked.insert(p.clone()); } self.lib.from = i; }
                            else { self.lib.picked.clear(); self.lib.from = i; }
                            self.lib.sel = Some(p.clone());
                        }
                        if resp.double_clicked() { self.open(&ctx, p); }
                        resp.on_hover_text(format!("{}{}\nDouble-click to open. Ctrl or Shift+click picks several", t.name, if t.by.is_empty() { String::new() } else { format!("\nby {}", t.by) }));
                    }
                });
            });
        });
    }
    /// Shows the tracks of a folder or zip too.
    pub fn add_source(&mut self, ctx: &egui::Context, d: PathBuf) {
        if !self.set.sources.contains(&d) { self.set.sources.push(d); _ = self.set.save(); }
        self.lib.refresh(ctx, &self.set.library.clone(), &self.set.sources);
    }
    pub fn import(&mut self, ctx: &egui::Context, files: &[PathBuf]) {
        let dir = self.set.library.join("tracks");
        _ = std::fs::create_dir_all(&dir);
        let (mut n, mut bad) = (0, vec![]);
        for f in files {
            let to = dir.join(f.file_name().unwrap_or_default());
            if let Err(e) = Course::open(f) { bad.push(format!("{}: {e}", label(f))); continue; }
            if to.exists() { bad.push(format!("{} is already in your library", label(f))); continue; }
            match crate::vfs::read(f).and_then(|b| std::fs::write(&to, b)) { Ok(_) => n += 1, Err(e) => bad.push(format!("{}: {e}", label(f))) }
        }
        self.lib.refresh(ctx, &self.set.library.clone(), &self.set.sources);
        self.page = Page::Library;
        self.say(ctx, if bad.is_empty() { format!("Imported {n}") } else { format!("Imported {n}. {}", bad.join(". ")) });
    }
    /// Shown when nothing is open or set up yet.
    pub fn welcome(&mut self, ui: &mut Ui) {
        ui.add_space(ui.available_height() * 0.28);
        ui.vertical_centered(|ui| {
            ui.set_max_width(460.);
            ui.label(RichText::new("Mario Kart Wii Studio").font(black(34.)));
            note(ui, "Open a track from the library, or drop a .szs file on this window.");
            ui.add_space(12.);
            if primary(ui, "Open the library").clicked() { self.page = Page::Library; }
        });
    }
}
