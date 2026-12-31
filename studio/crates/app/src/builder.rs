//! The panels for building without another program: copies in rows, words, signs, pulling, bending, light, and the track as a whole.
use std::collections::BTreeSet;

use egui::Ui;
use glam::Vec3;
use mkw_models::art;

use crate::App;
use crate::course::Course;
use crate::shape::{self, kit::{self, KITS, Kind, Kit}, more::{self, Bake, FORMS, Form, Rows, Sign, WAYS, Way, Words}, track::{self, Dress, PARTS}};
use crate::theme::{icon as ic, *};

pub struct Builder {
    pub rows: Rows, pub words: Words, pub sign: Sign, pub kit: Kit, pub far: f32, pub keep: f32, pub each: bool, pub form: Form, pub much: f32, pub parts: usize, pub fine: f32, pub bake: Bake, pub dress: Dress, pub size: f32,
    /// What every material is thought to be, and the picture it would get.
    pub roles: Option<(std::sync::Arc<mkw_formats::archive::Archive>, Vec<(String, usize)>)>, pub show: Option<&'static str>,
}
impl Default for Builder { fn default() -> Self { Self { rows: Rows::default(), words: Words::default(), sign: Sign::default(), kit: Kit::default(), far: 1000., keep: 1., each: false, form: Form::Bend, much: 45., parts: 16, fine: 600., bake: Bake::default(), dress: Dress::default(), size: 1.25, roles: None, show: None } } }
/// A part of the panel that opens on a click, one at a time.
fn fold(ui: &mut Ui, open: &mut Option<&'static str>, name: &'static str, icon: &str, tip: &str) -> bool { let on = *open == Some(name); if item(ui, icon, if on { p().accent } else { p().dim }, name, "", on).on_hover_text(tip).clicked() { *open = if on { None } else { Some(name) }; } *open == Some(name) }
fn feel(ui: &mut Ui, id: &str, v: &mut i32) { row(ui, "Karts feel", |ui| _ = egui::ComboBox::from_id_salt(id).width(140.).height(400.).selected_text(crate::maker::surface_name(*v)).show_ui(ui, |ui| for x in std::iter::once(crate::maker::NOTHING).chain(0..32) { ui.selectable_value(v, x, crate::maker::surface_name(x)); })); }

impl App {
    /// Words and signs, below the simple shapes.
    pub fn builder_left(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        self.kit_ui(ui, ctx); let b = &mut self.shape.more; let mut make = None;
        if fold(ui, &mut b.show, "Words", ic::TEXT_AA, "Letters that stand in the world: names, arrows, questions, jokes") {
            let w = &mut b.words; ui.add(egui::TextEdit::multiline(&mut w.text).desired_rows(2).desired_width(f32::INFINITY));
            slide(ui, "Letter height", &mut w.high, 100.0..=10_000., ""); slide(ui, "Thickness", &mut w.deep, 0.0..=3000., "").on_hover_text("0 makes flat letters, for writing on a wall or the road");
            row(ui, "Colours", |ui| { ui.color_edit_button_srgb(&mut w.colour).on_hover_text("Front"); ui.color_edit_button_srgb(&mut w.edge).on_hover_text("Sides"); });
            row(ui, "Font", |ui| { if ui.button(w.font.as_ref().and_then(|f| f.file_stem()).map_or("The studio's own".into(), |n| n.to_string_lossy().into_owned())).on_hover_text("Any .ttf or .otf file, such as those in C:\\Windows\\Fonts").clicked() { w.font = rfd::FileDialog::new().add_filter("Fonts", &["ttf", "otf"]).pick_file(); } });
            feel(ui, "words feel", &mut w.surface); if wide(ui, &format!("{}  Put the words in", ic::PLUS)).clicked() { make = Some(more::words(w).map(|(s, o)| (s, o, "words"))); }
        }
        if fold(ui, &mut b.show, "Picture sign", ic::IMAGE, "Any picture on a board, such as a billboard or a question") {
            let s = &mut b.sign; slide(ui, "Width", &mut s.wide, 200.0..=30_000., ""); slide(ui, "Legs", &mut s.legs, 0.0..=8000., "").on_hover_text("How high above the ground the board begins"); row(ui, "Frame", |ui| _ = ui.color_edit_button_srgb(&mut s.frame)); switch(ui, "Bright in fog", &mut s.bright); switch(ui, "Solid", &mut s.solid);
            if wide(ui, &format!("{}  Choose a picture", ic::PLUS)).clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "bmp"]).pick_file() { make = Some(crate::mcp::load_picture(&f).map(|i| { let n = f.file_stem().map_or("picture".into(), |n| n.to_string_lossy().to_lowercase()); let (a, o) = more::sign(&n, i, s); (a, o, "a sign") })); }
        }
        match make { Some(Ok((s, o, n))) => self.shape_add(ctx, s, &o, n), Some(Err(e)) => self.say(ctx, e), None => {} }
    }
    /// Gadgets that are ready to drive.
    fn kit_ui(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        if !fold(ui, &mut self.shape.more.show, "Gadgets", ic::PUZZLE_PIECE, "Jumps, conveyors, cannons, traffic, quiz gates: ready to drive, with everything they need") { return; }
        let mut put = false; let mut there = false; let k = &mut self.shape.more.kit;
        row(ui, "What", |ui| _ = egui::ComboBox::from_id_salt("kit").width(150.).height(400.).selected_text(KITS.iter().find(|x| x.0 == k.kind).unwrap().1).show_ui(ui, |ui| for (x, n, t) in KITS { if ui.selectable_label(k.kind == x, n).on_hover_text(t).clicked() { *k = Kit::new(x); } }));
        note(ui, KITS.iter().find(|x| x.0 == k.kind).unwrap().2); let own = matches!(k.kind, Kind::Traffic | Kind::Rails);
        if !own { slide(ui, "Width", &mut k.size.x, 200.0..=12_000., ""); if !matches!(k.kind, Kind::Boost | Kind::Spring | Kind::Current) { slide(ui, "Height", &mut k.size.y, 100.0..=8000., ""); } slide(ui, "Length", &mut k.size.z, 100.0..=30_000., "").on_hover_text("Along the road"); }
        let pic = |ui: &mut Ui, v: &mut String| row(ui, "Picture", |ui| _ = egui::ComboBox::from_id_salt("kit look").width(150.).height(400.).selected_text(v.as_str()).show_ui(ui, |ui| for x in art::KINDS { ui.selectable_value(v, x.into(), x); }));
        match k.kind {
            Kind::Boost | Kind::Jump | Kind::Spring => { pic(ui, &mut k.look); let mut v = k.variant as f32; if slide(ui, "Variant", &mut v, 0.0..=7., "#").on_hover_text("How strong or how high: the knowledge base has the values").changed() { k.variant = v as u16; } switch(ui, "Trick possible", &mut k.trick); }
            Kind::Current => { pic(ui, &mut k.look); slide(ui, "Strength", &mut k.speed, 0.0..=200., ""); slide(ui, "Runs", &mut k.turn, -180.0..=180., "°").on_hover_text("0 forward, 180 against the race, 90 sideways"); }
            Kind::Cannon => { pic(ui, &mut k.look); row(ui, "Lands at", |ui| { ui.label(if k.to == Vec3::ZERO { "nowhere yet".into() } else { format!("{:.0} {:.0} {:.0}", k.to.x, k.to.y, k.to.z) }); }); there = wide(ui, &format!("{}  Land where I look", ic::CROSSHAIR)).on_hover_text("Fly to the landing place first, look at the ground, then press this").clicked(); let mut v = k.variant as f32; if slide(ui, "How it throws", &mut v, 0.0..=2., "#").on_hover_text("0 straight, 1 curved, 2 curved and slow").changed() { k.variant = v as u16; } }
            Kind::Traffic => { row(ui, "What drives", |ui| for (v, n) in [("", "Both"), ("cars", "Cars"), ("trucks", "Trucks")] { if ui.selectable_label(k.look == v, n).clicked() { k.look = v.into(); } }); let mut n = k.count as f32; if slide(ui, "How many", &mut n, 1.0..=60., "n").changed() { k.count = n as usize; } slide(ui, "Speed", &mut k.speed, 1.0..=150., ""); slide(ui, "From the middle", &mut k.beside, 0.0..=3000., ""); switch(ui, "Against the race", &mut k.against); }
            Kind::Rails => { row(ui, "Kind", |ui| for e in crate::road::EDGES.iter().skip(2) { if ui.selectable_label(k.edge == e.0, e.1).on_hover_text(e.2).clicked() { k.edge = e.0; } }); pic(ui, &mut k.look); slide(ui, "From the middle", &mut k.beside, 200.0..=6000., ""); slide(ui, "Height", &mut k.size.y, 60.0..=3000., ""); }
            Kind::Quiz => { row(ui, "Question", |ui| _ = ui.text_edit_singleline(&mut k.text)); let mut gone = None; for (i, a) in k.answers.iter_mut().enumerate() { ui.horizontal(|ui| { ui.radio_value(&mut k.right, i, "").on_hover_text("This one is right"); ui.add(egui::TextEdit::singleline(a).desired_width(ui.available_width() - 34.)); if ui.small_button(ic::X).clicked() { gone = Some(i); } }); } if let Some(i) = gone && k.answers.len() > 2 { k.answers.remove(i); k.right = k.right.min(k.answers.len() - 1); } if ui.small_button(format!("{}  Another answer", ic::PLUS)).clicked() { k.answers.push(String::new()); } pic(ui, &mut k.look); row(ui, "Letters", |ui| _ = ui.color_edit_button_srgb(&mut k.colour)); }
            Kind::Gate => { row(ui, "Words", |ui| _ = ui.text_edit_singleline(&mut k.text)); pic(ui, &mut k.look); row(ui, "Letters", |ui| _ = ui.color_edit_button_srgb(&mut k.colour)); }
        }
        if own { slide(ui, "From", &mut k.from, 0.0..=1., "").on_hover_text("Part of the lap: 0 is the start, 1 the end"); slide(ui, "To", &mut k.until, 0.0..=1., ""); }
        if wide(ui, &format!("{}  {}", ic::PLUS, if own { "Put it along the road" } else { "Put it where I look" })).clicked() { put = true; }
        if there { let p = self.shape_spot(); self.shape.more.kit.to = p; }
        if put { let p = self.shape_spot(); let mut k = self.shape.more.kit.clone(); if !own { k.at = p; k.way = kit::heading(self.course.as_ref().unwrap(), p).unwrap_or(0.); } let (file, parts) = (self.shape.file.clone(), self.parts.clone()); self.labour(ctx, "Putting it in", move |c| { let (m, x) = kit::build(c, &file, &k, &parts)?; Ok((m, if x.notes.is_empty() { "It's there. Ctrl+Z takes it away again".into() } else { x.notes.join(" ") })) }); }
    }
    /// What can be done with the chosen piece, beyond moving it.
    pub fn builder_right(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let faces = !self.shape.on.faces.is_empty() || !self.shape.on.ground.is_empty(); if !faces { return; } head(ui, "Build on it"); let w = self.shape.with; let b = &mut self.shape.more; let mut go: Option<Box<dyn FnOnce(&mut Course, shape::Mesh, &shape::Chosen) -> Result<(shape::Mesh, shape::Chosen), String> + Send>> = None; let mut rows = false;
        if fold(ui, &mut b.show, "Pull out", ic::ARROW_FAT_LINES_UP, "Raises faces with new walls around: a house from a floor, a ledge from a wall. Choose single faces for windows and steps") {
            slide(ui, "How far", &mut b.far, -5000.0..=10_000., "").on_hover_text("Below 0 pushes in: pits, doorways"); slide(ui, "Size at the end", &mut b.keep, 0.0..=2., "x").on_hover_text("Below 1 it narrows, 0 ends in a point"); switch(ui, "Each face by itself", &mut b.each);
            if wide(ui, &format!("{}  Pull", ic::CHECK)).clicked() { let (f, k, e) = (b.far, b.keep, b.each); go = Some(Box::new(move |c, m, s| more::pull(c, m, s, f, k, e, &w))); }
        }
        if fold(ui, &mut b.show, "Bend and roughen", ic::WAVE_SINE, "Changes the form of the whole piece along its longer side") {
            ui.horizontal_wrapped(|ui| for (f, n, t, much, _) in FORMS { if ui.selectable_label(b.form == f, n).on_hover_text(t).clicked() { (b.form, b.much) = (f, much); } }); let x = FORMS.iter().find(|f| f.0 == b.form).unwrap(); note(ui, x.2); slide(ui, "How much", &mut b.much, x.4.0..=x.4.1, "");
            let mut n = b.parts as f32; if slide(ui, "Smoothness", &mut n, 2.0..=80., "n").on_hover_text("Into how many parts its length is cut. More is rounder and takes longer to draw").changed() { b.parts = n as usize; }
            if wide(ui, &format!("{}  {}", ic::CHECK, x.1)).clicked() { let (f, a, n) = (b.form, b.much, b.parts); go = Some(Box::new(move |c, m, s| more::form(c, m, s, f, a, n, &w))); }
        }
        if fold(ui, &mut b.show, "Cut finer", ic::GRID_FOUR, "Smaller faces, to pull single corners of them") { slide(ui, "Longest edge", &mut b.fine, 50.0..=5000., ""); if wide(ui, &format!("{}  Cut", ic::CHECK)).clicked() { let f = b.fine; go = Some(Box::new(move |c, m, s| more::split(c, m, s, f, &w))); } }
        if fold(ui, &mut b.show, "Many of it", ic::COPY_SIMPLE, "Copies in a line, a grid, a ring, along the road or scattered around. Objects standing on it come along") { rows = rows_ui(ui, &mut b.rows, true); }
        if rows { return self.shape_repeat(ctx, BTreeSet::new()); }
        if let Some(f) = go { let on = self.shape.on.clone(); let Some(m) = self.take_mesh() else { return }; self.labour(ctx, "Building", move |c| Ok((Some(f(c, m, &on)?), String::new()))); }
    }
    /// Copies of the chosen piece, or of objects.
    pub fn shape_repeat(&mut self, ctx: &egui::Context, things: BTreeSet<usize>) {
        let foot = match self.shape_box() { Some((a, b)) if things.is_empty() => ((a + b) / 2.).with_y(a.y), _ => { let c = self.course.as_ref().unwrap(); let l: Vec<Vec3> = things.iter().filter_map(|i| c.pos(crate::course::Pick { tag: *b"GOBJ", row: *i, pt: 0 })).collect(); if l.is_empty() { return; } l.iter().sum::<Vec3>() / l.len() as f32 } };
        let at = match self.shape.more.rows.places(self.course.as_ref().unwrap(), foot) { Ok(l) => l, Err(e) => return self.say(ctx, e) }; let c = self.course.as_mut().unwrap();
        if !things.is_empty() { let n = more::repeat_things(c, &things, &at); self.sel.clear(); self.upload(); return self.say(ctx, format!("{n} added")); }
        let (on, w) = (self.shape.on.clone(), self.shape.with); let Some(m) = self.take_mesh() else { return }; self.labour(ctx, "Making copies", move |c| { let (m, on, n) = more::repeat(c, m, &on, &things, &at, &w)?; Ok((Some((m, on)), format!("{} copies{}", at.len(), if n > 0 { format!(", with {n} objects") } else { String::new() }))) });
    }
    /// The same for objects, on their own page.
    pub fn repeat_objects(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let l: BTreeSet<usize> = self.sel.iter().filter(|p| &p.tag == b"GOBJ").map(|p| p.row).collect(); if l.is_empty() { return; }
        if fold(ui, &mut self.shape.more.show, "Many of it", ic::COPY_SIMPLE, "Copies in a line, a grid, a ring, along the road or scattered around") && rows_ui(ui, &mut self.shape.more.rows, false) { self.shape_repeat(ctx, l); }
    }
    /// What concerns the whole track: light, another look, mirroring, cleaning.
    pub fn whole_track(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        head(ui, "The whole track"); let file = self.shape.file.clone(); type Work = Box<dyn FnOnce(&mut Course) -> Result<String, String> + Send>; let mut done: Option<(&str, Work)> = None;
        if fold(ui, &mut self.shape.more.show, "Light and shadows", ic::SUN, "Works out sunlight, shadows and dark corners and paints them into the track, as Nintendo's own tracks have it") {
            let b = &mut self.shape.more.bake; slide(ui, "Sun from", &mut b.around, 0.0..=360., "°"); slide(ui, "Sun height", &mut b.above, 5.0..=90., "°"); row(ui, "Colours", |ui| { ui.color_edit_button_srgb(&mut b.sun).on_hover_text("In the sun"); ui.color_edit_button_srgb(&mut b.shade).on_hover_text("In the shade"); }); slide(ui, "Dark corners", &mut b.corners, 0.0..=1., "");
            slide(ui, "Sharpness", &mut b.fine, 0.0..=3000., "").on_hover_text("0 leaves the shape as it is. Otherwise faces are cut to this size, so shadows can end inside them. Smaller is sharper, but takes longer to draw: watch the number of faces"); switch(ui, "On top of the present colours", &mut b.keep);
            let k = *b; if wide(ui, &format!("{}  Light the track", ic::CHECK)).clicked() && let Some(m) = self.take_mesh() { done = Some(("Working out the light", Box::new(move |c| more::light(c, m, &k).map(|n| format!("{n} corners lit"))))); }
        }
        if fold(ui, &mut self.shape.more.show, "New look", ic::PAINT_BUCKET, "The same road in another world: new pictures for road, land and walls, another sky") {
            let fresh = self.shape.mesh.as_ref().and_then(|m| m.as_ref().ok()).zip(self.course.as_ref()); if let Some((m, c)) = fresh && !self.shape.more.roles.as_ref().is_some_and(|r| std::sync::Arc::ptr_eq(&r.0, &c.doc.files)) { let l = track::roles(c, m).into_iter().enumerate().map(|(i, r)| (m.mdl.mats[i].block.name.clone(), r)).collect(); self.shape.more.roles = Some((c.doc.files.clone(), l)); }
            let b = &mut self.shape.more; ui.horizontal_wrapped(|ui| for t in &crate::maker::THEMES { if ui.selectable_label(b.dress.theme == t.name, t.label).clicked() { b.dress.theme = t.name.into(); } });
            ui.horizontal_wrapped(|ui| { ui.checkbox(&mut b.dress.road, "Road"); ui.checkbox(&mut b.dress.land, "Land"); ui.checkbox(&mut b.dress.walls, "Walls"); ui.checkbox(&mut b.dress.sky, "Sky"); ui.checkbox(&mut b.dress.light, "Light").on_hover_text("Works out light and shadows anew, too"); }); slide(ui, "Picture size", &mut b.dress.tile, 100.0..=6000., "").on_hover_text("How large one repeat of a picture is");
            let mut own = None; if let Some((_, l)) = &mut b.roles { egui::CollapsingHeader::new("What is what").show(ui, |ui| { note(ui, "The studio's guess for every material. Pick one of the pictures to change just that material."); for (i, (n, r)) in l.iter().enumerate() { ui.horizontal(|ui| { ui.add(egui::Label::new(n.as_str()).truncate()).on_hover_text(n); egui::ComboBox::from_id_salt(("role", i)).width(120.).height(400.).selected_text(PARTS[*r]).show_ui(ui, |ui| for k in art::KINDS { if ui.selectable_label(false, k).clicked() { own = Some((i, k)); } }); }); } }); }
            let d = b.dress.clone(); if wide(ui, &format!("{}  Dress the track", ic::CHECK)).clicked() { let (d, file) = (d.clone(), file.clone()); done = Some(("Dressing the track", Box::new(move |c| track::dress_up(c, &file, &d).map(|n| format!("{n} materials look new"))))); }
            if let Some((i, k)) = own && let Some(m) = self.take_mesh() { done = Some(("Painting", Box::new(move |c| track::repaint(c, m, &[(i, k.into())], d.tile).map(|_| "Changed".into())))); }
        }
        if fold(ui, &mut self.shape.more.show, "Mirror, size, direction", ic::FLIP_HORIZONTAL, "Turns the whole track into another version of itself") {
            if wide(ui, "Mirror left and right").on_hover_text("Writing on pictures will be mirrored too").clicked() { done = Some(("Mirroring", Box::new(|c| track::whole(c, true, 1.).map(|()| "Mirrored".into())))); }
            slide(ui, "Size", &mut self.shape.more.size, 0.25..=4., "x"); let k = self.shape.more.size; if wide(ui, "Make it this big").on_hover_text("Road, land, race points and routes. Objects keep their size").clicked() { done = Some(("Changing the size", Box::new(move |c| track::whole(c, false, k).map(|()| format!("{k} times the size"))))); }
            if wide(ui, "Drive it the other way round").on_hover_text("Start, checkpoints, paths and respawns turn round. Cannons and boost ramps can't").clicked() { done = Some(("Turning it round", Box::new(|c| track::reverse(c).map(|l| if l.is_empty() { "The race goes the other way now".into() } else { l.join(" ") })))); }
        }
        if fold(ui, &mut self.shape.more.show, "Clean up", ic::BROOM, "Pieces far outside, and files the game never uses") {
            if wide(ui, "Remove far-off strays").on_hover_text("Pieces and objects so far away that they can't belong to the race. They keep tools from working and can crash the game").clicked() { let file = file.clone(); done = Some(("Cleaning up", Box::new(move |c| track::drop_strays(c, &file).map(|(a, b, c)| if (a, b, c) == (0, 0, 0) { "There are none".into() } else { format!("{a} faces, {b} solid ones and {c} objects removed") })))); }
            let (sure, maybe) = track::leftovers(self.course.as_ref().unwrap()); let mut gone: Vec<String> = vec![]; let size = |l: &[(String, usize)]| l.iter().map(|x| x.1).sum::<usize>() / 1024; let list = |l: &[(String, usize)]| l.iter().map(|x| format!("{} ({} KB)", x.0, x.1 / 1024)).collect::<Vec<_>>().join("\n");
            if sure.is_empty() && maybe.is_empty() { note(ui, "Every file in this track is of use."); }
            if !sure.is_empty() && wide(ui, &format!("Remove {} files the game can't read, {} KB", sure.len(), size(&sure))).on_hover_text(list(&sure)).clicked() { gone.extend(sure.iter().map(|x| x.0.clone())); }
            if !maybe.is_empty() && wide(ui, &format!("Remove models of {} objects that aren't here, {} KB", maybe.len(), size(&maybe))).on_hover_text(list(&maybe)).clicked() { gone.extend(maybe.iter().map(|x| x.0.clone())); }
            if !gone.is_empty() { done = Some(("Cleaning up", Box::new(move |c| { c.mark("remove leftovers"); let f = std::sync::Arc::make_mut(&mut c.doc.files); for n in &gone { f.remove(n); } c.reload_models(); Ok(format!("{} files removed. Ctrl+Z brings them back", gone.len())) }))); }
        }
        if let Some((n, f)) = done { self.labour(ctx, n, move |c| Ok((None, f(c)?))); }
    }
}
/// Settings for many copies. True when they should be made.
fn rows_ui(ui: &mut Ui, r: &mut Rows, piece: bool) -> bool {
    ui.horizontal_wrapped(|ui| for (w, n, t) in WAYS { if ui.selectable_label(r.way == w, n).on_hover_text(t).clicked() { r.way = w; if w == Way::Scatter { (r.land, r.wild, r.vary, r.count) = (true, 180., 0.25, r.count.max(20)); } if w == Way::Lap { r.land = true; } } });
    let mut n = r.count as f32; if r.way != Way::Lap && slide(ui, "Copies", &mut n, 1.0..=200., "n").changed() { r.count = n as usize; }
    match r.way {
        Way::Line | Way::Grid => { for (k, n) in [(0, "Right"), (1, "Up"), (2, "Back")] { slide(ui, n, &mut r.step[k], -10_000.0..=10_000., ""); } if r.way == Way::Grid { let mut c = r.columns as f32; if slide(ui, "In a row", &mut c, 1.0..=50., "n").changed() { r.columns = c as usize; } } else { slide(ui, "Turn each", &mut r.turn, -90.0..=90., "°").on_hover_text("The line itself bends with it, so spirals work too"); slide(ui, "Grow each", &mut r.grow, 0.5..=1.5, "x"); } }
        Way::Ring => { slide(ui, "Radius", &mut r.around, 200.0..=40_000., ""); switch(ui, "Look to the middle", &mut r.face); }
        Way::Lap => { slide(ui, "Every", &mut r.gap, 300.0..=30_000., ""); slide(ui, "Beside", &mut r.beside, 0.0..=10_000., "").on_hover_text("From the middle of the road"); ui.horizontal(|ui| for (i, n) in ["Left", "Right", "Both sides"].iter().enumerate() { ui.selectable_value(&mut r.side, i as u8, *n); }); slide(ui, "From", &mut r.from, 0.0..=1., "").on_hover_text("0 is the start line, 1 the end of the lap"); slide(ui, "To", &mut r.to, 0.0..=1., ""); switch(ui, "Turn along the road", &mut r.face); }
        Way::Scatter => { slide(ui, "Within", &mut r.around, 500.0..=80_000., ""); slide(ui, "Apart", &mut r.gap, 100.0..=10_000., ""); slide(ui, "Away from the road", &mut r.beside, 0.0..=10_000., ""); let mut s = r.seed as f32; if slide(ui, "Throw again", &mut s, 1.0..=100., "n").changed() { r.seed = s as u32; } }
    }
    slide(ui, "Random turn", &mut r.wild, 0.0..=180., "°"); slide(ui, "Random size", &mut r.vary, 0.0..=0.9, ""); switch(ui, "Stand on the ground", &mut r.land); _ = piece;
    wide(ui, &format!("{}  Make them", ic::CHECK)).clicked()
}
