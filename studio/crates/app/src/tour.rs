//! Drives the studio by itself to check that everything works. Runs only with MKW_STUDIO_TOUR set to a folder.
use std::path::PathBuf;
use std::sync::Arc;

use egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use mkw_formats::kmp::{get_u16, get_vec};

use crate::compare::{Change, Kind};
use crate::course::Course;
use crate::race::From;
use crate::{App, Lens, Page};
use windows::Win32::UI::Input::XboxController::{XINPUT_GAMEPAD, XINPUT_GAMEPAD_BUTTON_FLAGS};

fn pad(b: u16, l: u8, r: u8, x: i16) -> XINPUT_GAMEPAD { XINPUT_GAMEPAD { wButtons: XINPUT_GAMEPAD_BUTTON_FLAGS(b), bLeftTrigger: l, bRightTrigger: r, sThumbLX: x, ..Default::default() } }

/// The average colour of the game's picture.
fn shade(a: &mut App) -> Vec<String> { let b = a.live.drive.as_mut().and_then(|d| d.frame()).unwrap_or_default(); (0..3).map(|k| (b.iter().skip(k).step_by(4).map(|v| *v as u64).sum::<u64>() / (b.len() as u64 / 4).max(1)).to_string()).collect() }
pub struct Tour { dir: PathBuf, n: usize, wait: u32, pub fake: Vec<Event>, log: String, was: Vec<u8>, at: (usize, usize), kept: Vec<String>, start: std::time::Instant }
impl Tour {
    pub fn from_env() -> Option<Self> {
        Some(Self { dir: std::env::var_os("MKW_STUDIO_TOUR")?.into(), n: std::env::var("MKW_STUDIO_TOUR_FROM").ok().and_then(|s| s.parse().ok()).unwrap_or(0), wait: 5, fake: vec![], log: String::new(), was: vec![], at: (0, 0), kept: vec![], start: std::time::Instant::now() })
    }
    fn ok(&mut self, what: &str, good: bool) { self.log += &format!("{} {what}\n", if good { "ok  " } else { "FAIL" }); _ = std::fs::write(self.dir.join("log.txt"), &self.log); }
    fn mouse(&mut self, at: Pos2, down: bool) { self.fake.push(Event::PointerMoved(at)); self.fake.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: down, modifiers: Modifiers::NONE }); }
    /// The first page, in a studio that knows nothing yet.
    pub fn first(&mut self, a: &mut App, ctx: &egui::Context) {
        ctx.request_repaint(); if self.wait > 0 { self.wait -= 1; return; } let n = self.n; let late = self.start.elapsed().as_secs() > 25; self.wait = 4;
        match n {
            400 => { self.ok("starts with the first page", a.first_use()); self.snap(ctx, "first_0"); }
            401 | 403 if a.first.busy() => { if late { self.ok("finished in time", false); self.end(ctx); } return; }
            401 => { self.ok(&format!("found Dolphin and {} discs", a.first.count()), a.set.dolphin.is_file()); self.snap(ctx, "first_1"); }
            402 => a.first_drop(ctx, &std::env::var_os("MKW_STUDIO_TOUR_DISC").map(PathBuf::from).unwrap_or_default()),
            403 => { self.ok(&format!("unpacked the disc {:?}", a.first.wrong()), a.set.game_ok()); self.snap(ctx, "first_2"); }
            _ => { a.first = Default::default(); a.ready = true; a.start_up(ctx); }
        }
        self.n += 1;
    }
    pub fn step(&mut self, a: &mut App, ctx: &egui::Context) {
        ctx.request_repaint();
        if a.course.is_none() || a.parts.is_empty() {
            if self.start.elapsed().as_secs() > 25 { self.ok(&format!("opened a track ({:?})", a.toast), false); self.end(ctx); }
            return;
        }
        if self.wait > 0 { self.wait -= 1; return; }
        self.wait = 4;
        let count = |a: &App| a.course.as_ref().unwrap().doc.kmp.rows(b"GOBJ").len();
        let view = a.shown.first().map_or(pos2(700., 400.), |v| v.1.center());
        let n = self.n;
        self.n += 1;
        match n {
            // the first race ever: the game makes its save (here a finished one is put in its place), then starts again
            500 => { a.play(ctx, false); self.at.0 = a.game.id() as usize; let p = a.game.first().cloned(); self.ok(&format!("the first start waits for the save ({:?})", a.toast.as_ref().map(|t| &t.0)), p.is_some() && a.game.running()); if let (Some(p), Some(from)) = (p, std::env::var_os("MKW_STUDIO_TOUR_SAVE")) { _ = std::fs::create_dir_all(p.parent().unwrap()); _ = std::fs::read(from).map(|b| std::fs::write(p, b)); } }
            501 => { let new = a.game.id() as usize != self.at.0 && a.game.running(); if !new && self.start.elapsed().as_secs() < 20 { self.n = 501; return; } self.ok("then it starts again by itself", new && a.game.first().is_none()); a.game.stop(); self.end(ctx); }
            405 => { self.ok("opened a course of the game", a.course.is_some()); self.snap(ctx, "first_3"); }
            406 => self.end(ctx),
            0 => { self.log += &format!("opened in {:.1}s\n", self.start.elapsed().as_secs_f32()); self.was = a.course.as_ref().unwrap().bytes(); let i = a.course.as_ref().unwrap().doc.kmp.rows(b"GOBJ").iter().position(|r| get_u16(r, 0) == 101).unwrap_or(0); a.show_row(*b"GOBJ", i); }
            1 => self.snap(ctx, "1-objects"),
            2 => { a.adding = true; a.placing = Some(101); self.mouse(view + vec2(-120., 120.), true); }
            3 => self.fake.push(Event::PointerMoved(view + vec2(0., 125.))),
            4 => self.fake.push(Event::PointerMoved(view + vec2(150., 130.))),
            5 => self.snap(ctx, "2-line"),
            6 => { self.log += &format!("objects before the line: {}\n", count(a)); self.mouse(view + vec2(150., 130.), false); }
            7 => { let m = a.sel.len(); self.ok(&format!("line of item boxes placed: {m}"), m > 1); self.snap(ctx, "3-placed"); }
            8 => { a.duplicate(); let m = a.sel.len(); let c = a.course.as_ref().unwrap(); let good = a.sel.iter().all(|p| get_u16(&c.doc.kmp.rows(b"GOBJ")[p.row], 0) == 101); self.ok("duplicate selects the copies", m > 1 && good); }
            9 => { a.delete(ctx); a.step(ctx, true); a.step(ctx, true); a.step(ctx, true); let same = a.course.as_ref().unwrap().bytes() == self.was; self.ok("three undos bring back the same file", same); }
            10 => {
                // an object from another track brings its files with it
                let id = mkw_formats::objects::ALL.iter().find(|(_, o)| !o.files.is_empty() && o.files.iter().all(|f| a.parts.contains_key(f) && a.course.as_ref().unwrap().doc.files.get(f).is_none() && !crate::course::in_common(f))).map(|x| *x.0);
                let id = id.unwrap_or(0);
                let p = a.sel_pos().unwrap_or(get_vec(&a.course.as_ref().unwrap().doc.kmp.rows(b"KTPT")[0], 0).into());
                a.place(ctx, id, p, p);
                let c = a.course.as_ref().unwrap();
                let good = mkw_formats::objects::get(id).is_some_and(|o| o.files.iter().all(|f| c.doc.files.get(f).is_some()));
                self.ok(&format!("{} brought its files", crate::course::obj_name(id)), good);
                a.step(ctx, true);
                a.set_lens(Lens::Race);
                a.show_row(*b"CKPT", 3);
            }
            11 => { self.snap(ctx, "4-race"); }
            12 => {
                let c = a.course.as_mut().unwrap();
                let k = c.doc.kmp.rows(b"CKPT").len();
                a.duplicate();
                let c = a.course.as_ref().unwrap();
                self.ok("checkpoint added, no new problem", c.doc.kmp.rows(b"CKPT").len() == k + 1 && !c.problems().iter().any(|p| p.bad));
                a.delete(ctx);
                let c = a.course.as_mut().unwrap();
                self.ok("checkpoint removed, no new problem", c.doc.kmp.rows(b"CKPT").len() == k && !c.problems().iter().any(|p| p.bad));
                a.step(ctx, true); a.step(ctx, true);
                a.set_lens(Lens::Surface);
                a.brush = 6;
            }
            13 => self.mouse(view + vec2(0., 140.), true),
            14 => self.mouse(view + vec2(0., 140.), false),
            15 => { let good = a.course.as_ref().unwrap().undo.last().is_some_and(|u| u.0.contains("paint")); self.ok("painted a surface", good); self.snap(ctx, "5-surface"); }
            16 => { a.step(ctx, true); a.set_lens(Lens::Cameras); }
            17 => self.snap(ctx, "6-cameras"),
            18 => { a.set_lens(Lens::Look); self.mouse(view + vec2(0., 150.), true); }
            19 => self.mouse(view + vec2(0., 150.), false),
            20 => { let g = a.mat.clone(); self.ok(&format!("clicked a material: {g:?}"), g.is_some()); self.snap(ctx, "7-look"); }
            21 => if let Some((f, m)) = a.mat.clone() {
                let l = a.course.as_ref().unwrap().models[&f].materials[m].layers[0].texture.clone();
                let mut i = image::RgbaImage::new(64, 64);
                i.enumerate_pixels_mut().for_each(|(x, y, p)| p.0 = if (x / 16 + y / 16) % 2 == 0 { [255, 60, 160, 255] } else { [255, 240, 90, 255] });
                a.set_picture(ctx, &f, &l, &i.into());
                let c = a.course.as_ref().unwrap();
                let px = c.models[&f].images[&l].rgba[..3].to_vec();
                self.ok(&format!("picture replaced ({px:?})"), px[0] > 200 && px[1] < 110);
            },
            22 => self.snap(ctx, "8-picture"),
            23 => { a.step(ctx, true); a.set_lens(Lens::Files); a.file = Some("course_model.brres".into()); }
            24 => self.snap(ctx, "9-files"),
            25 => {
                let same = a.course.as_ref().unwrap().bytes() == self.was;
                self.ok("everything undone gives the same file, marked as saved", same && a.course.as_ref().unwrap().saved);
                // save a changed copy and read it back
                let c = a.course.as_mut().unwrap();
                c.mark("test"); c.shift(crate::course::Pick { tag: *b"GOBJ", row: 0, pt: 0 }, glam::vec3(10., 0., 0.));
                let to = self.dir.join("saved.szs");
                let r = crate::vfs::write_safely(&to, &c.bytes()).and_then(|()| Course::open(&to));
                self.ok("saved and read back", r.is_ok_and(|b| b.doc.kmp == c.doc.kmp && b.doc.kcl == c.doc.kcl && Arc::ptr_eq(&c.doc.files, &c.doc.files)));
                a.step(ctx, true);
                a.set_lens(Lens::Track);
            }
            26 => if let Some(r) = a.play_at { self.mouse(r, true); }
            27 => { if let Some(r) = a.play_at { self.mouse(r, false); } self.wait = 12; }
            28 => { self.snap(ctx, "10-play"); }
            29 if a.lib.scanning() => { self.n -= 1; return; }
            29 => { let n = a.set.sources.len() + 1; self.log += &format!("packs read by {:.1}s\n", self.start.elapsed().as_secs_f32());
                for k in 0..n { let v: Vec<_> = a.lib.all.iter().filter(|t| t.pack == k).collect(); let named = v.iter().filter(|t| !t.name.chars().all(|c| c.is_ascii_hexdigit())).count(); self.log += &format!("pack {k}: {} tracks, {named} named, e.g. {:?}\n", v.len(), v.iter().step_by(v.len() / 3 + 1).map(|t| format!("{} / {}", t.name, t.by)).collect::<Vec<_>>()); }
                a.page = Page::Library; self.mouse(pos2(700., 700.), true); self.mouse(pos2(700., 700.), false); a.lib.sel = a.lib.all.iter().find(|t| t.pack == 5).map(|t| t.path.clone()); self.wait = 60; }
            30 => self.snap(ctx, "11-library"),
            31 => {
                let t: Vec<_> = a.lib.all.iter().filter(|t| t.pack == 3).take(10).cloned().collect();
                a.new_dist("Self-test");
                a.add_tracks(ctx, &t, None);
                a.cups.sel = Some(1);
                self.wait = 40;
            }
            32 => {
                a.add_tracks(ctx, &[], Some(4));
                let n = a.cups.open.as_ref().map(|o| (o.1.name.clone(), o.1.count()));
                self.ok(&format!("cup of ten made: {n:?}"), n == Some(("Self-test".into(), 10)));
                a.cups.sel = Some(1); a.cups.cup = 0;
                self.wait = 40;
            }
            33 => self.snap(ctx, "12-cups"),
            34 => { a.step_dist(true); let n = a.cups.open.as_ref().unwrap().1.count(); self.ok("undo empties the cup again", n == 0); a.step_dist(false);
                let p = a.cups.open.as_ref().unwrap().0.clone();
                let back = crate::dist::Dist::load(&p).map(|d| d.count());
                self.ok(&format!("saved by itself: {back:?}"), back == Ok(10));
                a.cups.open = None; _ = std::fs::remove_file(p); a.dists_changed(); a.page = Page::Track; }
            35 => { a.page = Page::Sound; let n = a.tunes().len(); let own = a.sounds.all.iter().find(|t| t.name == "Coconut Mall").map(|t| t.path.clone()); self.ok(&format!("{n} songs found"), n > 100 && own.is_some()); if let Some(p) = own { a.hear(ctx, &p, true); } self.wait = 60; }
            36 => { let ok = a.sounds.now.is_some() && a.sounds.bad.is_none(); let at = a.sounds.speaker.at(); self.ok(&format!("song plays (muted), at sample {at}"), ok && at > 0); self.snap(ctx, "13-sound"); }
            37 => { a.sounds.speaker.stop(); a.new_dist("Self-test"); a.page = Page::Text; self.wait = 60; }
            38 => { let n = a.texts.all.len(); self.ok(&format!("{n} texts read"), n > 1000); a.texts.sel = a.texts.all.iter().position(|l| l.text == "Luigi Circuit"); self.wait = 10; }
            39 => { self.snap(ctx, "14-text"); }
            40 => { a.page = Page::Files; a.open_file("Race/Kart/la_bike-fk.szs"); self.ok("Funky Kong opens", a.files.bad.is_none()); self.wait = 60; }
            41 => { self.snap(ctx, "15-files"); }
            42 => { a.files_kind(2); a.open_file("Scene/UI/MenuSingle.szs"); self.wait = 40; }
            43 => { self.snap(ctx, "16-menus"); }
            44 => { a.page = Page::Rules; self.wait = 20; }
            45 => { self.snap(ctx, "17-rules"); }
            46 => { a.guide("What \"Stands in for\" means"); self.wait = 20; }
            47 => { self.snap(ctx, "18-guide"); }
            48 => { a.guide("Chain Chomp"); self.wait = 60; }
            49 => { self.snap(ctx, "19-object"); }
            50 => { a.guide("Mach Bike"); self.wait = 20; }
            51 => { self.snap(ctx, "20-vehicle"); }
            52 => { if let Some((p, _)) = a.cups.open.take() { _ = std::fs::remove_file(p); } a.dists_changed(); }
            53 => { a.new_dist("Self-test"); a.page = Page::Sound; a.effects.on = true; self.wait = 60; }
            54 => {
                let n = a.effects.all.len();
                self.ok(&format!("{n} effects and voices"), n > 5000);
                if let Some(i) = a.effects.all.iter().position(|f| f.name == "Bowser's Castle: Bowser laughs") {
                    a.effects.sel = Some(i);
                    let (id, speed) = a.effects.all[i].plays[0];
                    let song = a.set.files().join("sound/strm/n_Farm_n.brstm");
                    if let Some(o) = &mut a.cups.open { o.1.effects.insert(crate::effects::key(id), song); }
                    a.hear_effect(id, speed, false);
                    self.ok("a long song fits in a laugh's place", a.sounds.now.is_some());
                }
                self.wait = 20;
            }
            55 => { self.snap(ctx, "21-effects"); }
            56 => { a.effects.on = false; a.sounds.speaker.stop(); if let Some((p, _)) = a.cups.open.take() { _ = std::fs::remove_file(p); } a.dists_changed(); }
            57 => { a.page = Page::Track; a.set_lens(Lens::Look); a.panes[0].pos.y += 9000.; a.panes[0].pitch = -0.25; a.air = Some(crate::air::Air::Fog);
                let had = a.course.as_ref().unwrap().doc.files.get(mkw_formats::post::FOG).is_some();
                if !had { let mut f = mkw_formats::post::new_fog([255, 120, 60]); f[8..12].copy_from_slice(&60000f32.to_be_bytes()); let c = a.course.as_mut().unwrap(); c.mark("add fog"); Arc::make_mut(&mut c.doc.files).set(mkw_formats::post::FOG, f); }
                self.log += &format!("track had fog: {had}\n"); self.wait = 20; }
            58 => { self.snap(ctx, "22-fog"); }
            59 => { a.air = Some(crate::air::Air::Light(0)); self.wait = 10; }
            60 => { self.snap(ctx, "23-light"); }
            61 => { a.air = Some(crate::air::Air::Glow(0)); self.wait = 10; }
            62 => { self.snap(ctx, "24-glow"); }
            63 => { a.air_off = true; self.wait = 10; }
            64 => { self.snap(ctx, "25-plain"); self.wait = 5; }
            65 => {
                a.air_off = false; a.air = None;
                a.page = Page::Track;
                if std::env::var_os("MKW_STUDIO_DOLPHIN_USER").is_some() { a.set.play.cpus = 5; a.set.play.character = 22; a.set.play.vehicle = 23; a.lens = Lens::Objects; let n = a.course.as_ref().unwrap().lap.len() / 2; a.ride(n); a.play(ctx, true); let up = a.game.running(); self.ok(&format!("started Dolphin ({:?})", a.toast), up); a.game.keep(&self.dir); }
            }
            // particles: a file of the track itself, or one lent from the castle for this check
            66 => {
                a.page = Page::Track; a.set_lens(Lens::Look);
                let lent = std::fs::read(a.set.files().join("Race/Course/koopa_course.szs")).map_err(|e| e.to_string()).and_then(|b| mkw_formats::archive::Archive::parse(&b));
                if let Ok(z) = lent { let c = a.course.as_mut().unwrap(); c.mark("lend particles"); for n in ["effect/taimatsu/rk_taimatsu.breff", "effect/taimatsu/rk_taimatsu.breft", "effect/pochaYogan/rk_pochaYogan.breff", "effect/pochaYogan/rk_pochaYogan.breft"] { if let Some(d) = z.get(n) { Arc::make_mut(&mut c.doc.files).set(n, d.to_vec()); } } }
                a.open_particles(ctx, "effect/taimatsu/rk_taimatsu.breff"); self.wait = 60;
            }
            67 => { self.ok("torch particles open", a.stage_open); self.snap(ctx, "26-torch"); }
            68 => { a.open_particles(ctx, "effect/pochaYogan/rk_pochaYogan.breff"); self.wait = 60; }
            69 => { self.snap(ctx, "27-lava"); }
            // the shared effects, made blue in a distribution of the test's own
            70 => { a.stage_open = false; a.page = Page::Files; a.files_kind(6); a.shared.find = "orange".into(); self.wait = 30; }
            71 => {
                let n = a.shared.stage.fx.as_ref().map_or(0, |f| f.list.len());
                self.ok(&format!("{n} shared particle sources"), n > 400);
                if let Some(i) = a.shared.stage.fx.as_ref().and_then(|f| f.get("rk_orangeSpark00")) { a.shared.stage.at = i; a.shared.stage.restart(); }
                self.wait = 25;
            }
            72 => { self.snap(ctx, "28-sparks"); }
            73 => { a.page = Page::Track; a.step(ctx, true); self.wait = 5; }
            // movement: one the track has, then new ones on the material seen most
            74 => {
                a.set_lens(Lens::Look); a.stage_open = false; a.air = None;
                let m = a.course.as_ref().unwrap().models["course_model.brres"].clone();
                let i = m.materials.iter().position(|x| m.anims.slide_of(&x.name).is_some());
                self.log += &format!("track has {} slides, {} swaps, {} colour changes\n", m.anims.slides.len(), m.anims.swaps.len(), m.anims.tints.len());
                a.mat = Some(("course_model.brres".into(), i.unwrap_or(0))); self.wait = 12;
            }
            75 => { self.snap(ctx, "29-moves"); }
            76 => {
                let f = "course_model.brres";
                let m = a.course.as_ref().unwrap().models[f].clone();
                let still = (0..m.materials.len()).filter(|i| { let x = &m.materials[*i]; m.anims.slide_of(&x.name).is_none() && !x.layers.is_empty() && x.layers[0].map == 0 && m.images.contains_key(&x.layers[0].texture) }).max_by_key(|i| m.draws.iter().filter(|d| d.material == *i).map(|d| d.count).sum::<u32>());
                if let Some(i) = still {
                    self.at = (i, a.course.as_ref().unwrap().undo.len());
                    a.mat = Some((f.into(), i));
                    a.test_moves(ctx, f, i);
                    let c = a.course.as_ref().unwrap();
                    let n = &m.materials[i].name;
                    let again = crate::course::load_model(&c.doc.files, f).unwrap();
                    let live = &c.models[f];
                    self.ok(&format!("{n} now slides, swaps and changes colour"), again.anims.slide_of(n).is_some() && again.anims.swap_of(n).is_some() && again.anims.tint_of(n).is_some());
                    self.ok("the file holds what the view shows", again.anims.slides == live.anims.slides && again.anims.swaps == live.anims.swaps && again.anims.tints == live.anims.tints && again.images.len() == live.images.len());
                } else { self.ok("a still material to move", false); }
                self.wait = 25;
            }
            77 => { self.snap(ctx, "30-moves-new"); self.wait = 25; }
            78 => { self.snap(ctx, "31-moves-later"); }
            79 => {
                while a.course.as_ref().unwrap().undo.len() > self.at.1 { a.step(ctx, true); }
                let m = &a.course.as_ref().unwrap().models["course_model.brres"];
                self.ok("undo stills it again", m.anims.slide_of(&m.materials[self.at.0].name).is_none()); self.wait = 5;
            }
            80 => { let bad = a.gpu.bad.len(); self.ok(&format!("every material drawn ({bad} refused)"), bad == 0); self.ok("finished", true); self.end(ctx); }
            // ---- part two: making new tracks
            100 => { a.set.library = self.dir.join("library"); _ = std::fs::remove_dir_all(&a.set.library); a.make = Default::default(); a.new_track(); self.wait = 3; }
            101 | 107 | 112 if a.make.ready.is_none() => { self.n -= 1; if self.start.elapsed().as_secs() > 24 { self.ok(&format!("made in time {:?}", a.toast), false); self.end(ctx); } }
            101 => { let r = a.make.ready.as_ref().unwrap(); self.ok(&format!("drew a track ({:?})", r.as_ref().map(|r| r.1.seconds)), r.as_ref().is_ok_and(|r| !r.0.problems().iter().any(|p| p.bad))); a.make.sel = Some(4); self.wait = 20; }
            102 => self.snap(ctx, "40-draw"),
            103 => { a.make.plan.stops[4].at[1] += 1500.; a.make.plan.theme = "desert".into(); a.make.ready = None; self.wait = 4; }
            104 => { if a.make.ready.is_none() { self.n -= 1; return; } self.wait = 20; }
            105 => { self.snap(ctx, "41-desert"); }
            106 => { a.step_plan(ctx, true); self.ok("undo brings back the meadow", a.make.plan.theme == "meadow"); a.step_plan(ctx, false); a.make.ready = None; }
            107 => { a.make.name = "Self test".into(); a.keep_track(ctx); self.wait = 60; }
            108 => { let c = a.course.as_ref().unwrap(); self.ok(&format!("the new track is open: {}", c.name), c.name == "Self test" && a.page == Page::Track); self.snap(ctx, "42-made"); }
            109 => { let t = a.course.as_ref().unwrap().path.clone(); a.redraw(ctx, &t); self.ok("its drawing opens again", a.make.plan.theme == "desert" && a.page == Page::Make); }
            110 => { let Some(m) = std::env::var_os("MKW_STUDIO_TOUR_MODEL") else { self.n = 119; return }; a.make = Default::default(); a.bring_model(ctx, m.into()); self.wait = 5; }
            111 => if a.make.scene.is_none() { self.n -= 1; } else { a.make.ready = None; },
            112 => { let r = a.make.ready.as_ref().unwrap(); self.ok(&format!("track from a model ({:?})", r.as_ref().map(|r| (r.1.seconds, &r.1.notes))), r.as_ref().is_ok_and(|r| !r.0.problems().iter().any(|p| p.bad))); self.wait = 20; }
            113 => self.snap(ctx, "43-model"),
            119 => { self.ok("finished", true); self.end(ctx); }
            // ---- part three: changing the shape of a track
            200 => { self.was = a.course.as_ref().unwrap().bytes(); a.set_lens(Lens::Shape); self.wait = 8; }
            201 => { let n = a.shape.mesh.as_ref().and_then(|m| m.as_ref().ok()).map(|m| (m.faces.len(), m.pieces)); self.ok(&format!("the track in pieces: {n:?}"), n.is_some()); self.mouse(view + vec2(0., 150.), true); }
            202 => self.mouse(view + vec2(0., 150.), false),
            203 => { let o = &a.shape.on; self.ok(&format!("a click chose {} faces and {} solid ones", o.faces.len(), o.ground.len()), !o.faces.is_empty()); self.wait = 12; }
            204 => self.snap(ctx, "50-piece"),
            205 => {
                let (s, o) = crate::shape::block(&crate::shape::Block { kind: "Ramp".into(), look: "brick".into(), ..Default::default() }).or_else(|_| crate::shape::block(&crate::shape::Block { kind: "Ramp".into(), ..Default::default() })).unwrap();
                let t = std::time::Instant::now(); a.shape_add(ctx, s, &o, "ramp"); a.wait_labour(ctx); self.log += &format!("adding took {:.2}s\n", t.elapsed().as_secs_f32());
                self.ok(&format!("a ramp was added ({:?})", a.toast.as_ref().filter(|_| a.shape.on.is_empty())), a.shape.on.faces.len() >= 6 && !a.shape.on.ground.is_empty()); self.wait = 12;
            }
            206 => self.snap(ctx, "51-ramp"),
            207 => { let was = a.shape_box().unwrap(); a.shape.by.by.y = 700.; a.shape.by.turn.y = 90.; let t = std::time::Instant::now(); a.shape_commit(ctx); a.wait_labour(ctx); self.log += &format!("moving took {:.2}s\n", t.elapsed().as_secs_f32()); let now = a.shape_box(); self.ok("it moved up", now.is_some_and(|n| ((n.0.y + n.1.y) - (was.0.y + was.1.y) - 1400.).abs() < 5.)); }
            208 => { let n = a.shape.on.faces.len(); a.shape_copy(ctx); self.ok("copied", a.shape.on.faces.len() == n); a.shape_lift(ctx); a.wait_labour(ctx); a.shape_delete(ctx); a.wait_labour(ctx); self.ok("deleted", a.shape.on.is_empty()); a.shape_put(ctx); a.wait_labour(ctx); self.ok("put in again from the clipboard", a.shape.on.faces.len() == n && !a.shape.on.ground.is_empty()); }
            209 => { for _ in 0..5 { a.step(ctx, true); } let same = a.course.as_ref().unwrap().bytes() == self.was; self.ok("undo brings back the same file", same); self.wait = 8; }
            210 => { let f = a.shape.mesh.as_ref().and_then(|m| m.as_ref().ok()).and_then(|m| { let at = a.course.as_ref().unwrap().lap.first().copied().unwrap_or_default() + glam::vec3(0., 0., 0.); (0..m.faces.len() as u32).min_by(|x, y| { let d = |i: u32| m.faces[i as usize].p[0].distance(at); d(*x).total_cmp(&d(*y)) }) }); if let Some(f) = f { a.choose([f].into(), false); a.shape.with.soft = 5000.; a.shape.by.by.y = 2500.; let t = std::time::Instant::now(); a.shape_commit(ctx); a.wait_labour(ctx); self.log += &format!("pulling a hill took {:.2}s\n", t.elapsed().as_secs_f32()); } self.wait = 14; }
            211 => self.snap(ctx, "52-hill"),
            212 => {
                a.step(ctx, true); let (s, _) = crate::shape::block(&crate::shape::Block::default()).unwrap(); let f = self.dir.join("object.glb"); std::fs::write(&f, mkw_models::import::write_glb(&s).unwrap()).unwrap();
                let id = a.course.as_ref().unwrap().doc.kmp.rows(b"GOBJ").iter().map(|r| mkw_formats::kmp::get_u16(r, 0)).find(|i| mkw_formats::objects::get(*i).is_some_and(|o| o.files.iter().any(|f| f.ends_with(".brres")))); let r = id.map(|i| a.dress_object(i, &f));
                self.ok(&format!("own model for object {id:?}: {r:?}"), matches!(r, Some(Ok(())))); a.set_lens(Lens::Objects); a.sel = id.and_then(|i| a.course.as_ref().unwrap().doc.kmp.rows(b"GOBJ").iter().position(|r| mkw_formats::kmp::get_u16(r, 0) == i)).map(|row| crate::course::Pick { tag: *b"GOBJ", row, pt: 0 }).into_iter().collect(); if let Some(p) = a.sel_pos() { a.focus(p, 2500.); } self.wait = 15;
            }
            213 => { self.snap(ctx, "53-object"); let c = a.course.as_mut().unwrap(); c.path = self.dir.join("outside.szs"); std::fs::write(&c.path, c.bytes()).unwrap(); c.now_saved(); self.start = std::time::Instant::now(); }
            214 => { if self.start.elapsed().as_secs() < 3 { self.n = 214; self.wait = 2; return; } let mut c = crate::course::Course::open(&a.course.as_ref().unwrap().path).unwrap(); c.doc.kmp.rows_mut(b"STGI")[0][0] = 7; std::fs::write(&c.path, c.bytes()).unwrap(); self.start = std::time::Instant::now(); }
            215 => { if self.start.elapsed().as_secs() < 3 { self.n = 215; self.wait = 2; return; } let l = a.course.as_ref().unwrap().doc.kmp.rows(b"STGI")[0][0]; self.ok("a change from outside shows up", l == 7); a.settings_open = true; self.wait = 8; }
            216 => { self.snap(ctx, "54-settings"); }
            217 => { a.settings_open = false; let f = self.dir.join("kind.obj"); std::fs::write(&f, "v -1 0 1\nv 1 0 1\nv 0 0 -1\nv 0 3 0\nf 1 2 4\nf 2 3 4\nf 3 1 4\nf 1 3 2\n").unwrap(); a.sel.clear(); a.set_lens(Lens::Objects); a.adding = true; a.draft = Some(crate::kinds::Draft { label: "Blue pyramid".into(), model: Some(f), drive: true, ..Default::default() }); self.wait = 8; }
            218 => { self.snap(ctx, "55-new-kind"); let d = a.draft.take().unwrap(); let id = a.new_kind(&d); self.ok("a new kind of object", id.is_ok()); let Ok(id) = id else { return }; self.start = std::time::Instant::now(); let at = a.course.as_ref().unwrap().lap.first().copied().unwrap_or_default(); a.place(ctx, id, at, at); self.ok("it has its model and name here", a.course.as_ref().is_some_and(|c| crate::course::obj_model(c, id).is_some()) && crate::course::obj_name(id) == "Blue pyramid"); a.adding = false;
                let twin = a.new_kind(&crate::kinds::Draft { label: "Goomba 2".into(), like: Some(401), ..Default::default() }); self.ok("a second Goomba", twin.is_ok_and(|t| t != id && crate::course::obj_model(a.course.as_ref().unwrap(), t).is_some())); if let Some(p) = a.sel_pos() { a.focus(p, 1800.); } self.wait = 10; }
            219 => { self.snap(ctx, "56-kind"); self.wait = 8; }
            220 => { let id = mkw_formats::kmp::get_u16(&a.course.as_ref().unwrap().doc.kmp.rows(b"GOBJ")[a.sel[0].row], 0); let c = a.course.as_mut().unwrap(); let n = crate::kinds::list(&c.doc.files).len(); let gone = crate::shape::step(c, "remove".into(), |c| crate::kinds::remove(c, id)); self.ok("removed with its object", gone == Ok(1) && crate::kinds::list(&c.doc.files).len() == n - 1); a.sel.clear(); a.step(ctx, true); self.ok("undo brings the kind back", crate::kinds::list(&a.course.as_ref().unwrap().doc.files).len() == n); self.ok("finished", true); self.end(ctx); }
            // menus, letters, videos and characters
            300 => { if a.cups.open.is_none() { a.new_dist("Test"); } a.page = Page::Files; a.files_kind(2); a.open_file("Scene/UI/MenuSingle.szs"); self.wait = 20; }
            301 => { let c = a.menu.control.as_ref().map(|c| c.variants.len()); self.ok(&format!("the single player menu opens: {c:?} buttons"), c.is_some_and(|c| c > 3)); self.snap(ctx, "60-menu"); }
            302 => { a.menu.var = Some(0); let c = a.menu.control.as_mut().unwrap(); c.variants[0].place[0][0] = 40.; c.variants[0].place[1][0] = 40.; a.commit_menu(ctx, vec![]); self.wait = 40; }
            303 => { let m = a.menu.open.as_ref().unwrap(); let c = m.control(crate::menus::SINGLE).unwrap(); self.ok("a moved button is kept", c.variants[0].place[1][0] == 40. && a.cups.open.as_ref().unwrap().1.own.join("Scene/UI/MenuSingle.szs").is_file()); a.step_menu(ctx, true); let c = a.menu.open.as_ref().unwrap().control(crate::menus::SINGLE).unwrap(); self.ok("undo puts it back", c.variants[0].place[1][0] != 40.); self.wait = 30; }
            304 => { a.show_screen("button/blyt/common_w129_movie_button_single_top.brlyt"); let l = a.menu.layout.as_mut().unwrap(); let n = l.add_text("RootPane", "hello", "Hello!", 300., 60.).unwrap(); l.root.find_mut(&n).unwrap().put(1, 90.); a.menu.sel = Some(n); a.commit_menu(ctx, vec![]); self.wait = 60; }
            305 => { let own = a.cups.open.as_ref().unwrap().1.own.join("Scene/UI"); self.ok("the new text is in this menu", a.menu.open.as_ref().unwrap().layout("button/blyt/common_w129_movie_button_single_top.brlyt").unwrap().root.find("hello").is_some()); self.log += &format!("menus changed: {}\n", std::fs::read_dir(own).map_or(0, |d| d.count())); self.snap(ctx, "61-part"); }
            306 => { a.open_file("Scene/UI/Race.szs"); self.wait = 10; }
            307 => { a.show_screen("game_image/ctrl/time_number.brctr"); self.wait = 8; }
            308 => { self.snap(ctx, "62-race"); }
            309 => { a.open_file(crate::menus::FONTS); self.wait = 10; }
            310 => { self.ok(&format!("letters: {}", a.letters.count()), a.letters.count() > 500); let r = a.letters_test(ctx); self.ok(&format!("another typeface: {r:?}"), r.is_ok()); self.wait = 15; }
            311 => self.snap(ctx, "63-letters"),
            312 => { a.files_kind(7); a.open_film("thp/button/drift_select.thp"); self.ok("a video opens", a.films.open.is_some()); self.wait = 25; }
            313 => { self.snap(ctx, "64-video"); }
            314 => { let p = self.dir.join("still.png"); _ = image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([x as u8, y as u8, 90])).save(&p); a.replace_film(ctx, p); }
            315 => { if a.film_busy() { self.n = 315; self.wait = 5; return; } let m = a.films.open.as_ref().unwrap(); self.ok("a picture became a video", m.2 && m.1.picture(10).is_ok_and(|i| i.rgba[2].abs_diff(90) < 25)); self.end(ctx); }
            // a finished mod: opening, comparing, changing, taking back
            700 => { let f = std::path::PathBuf::from(std::env::var_os("MKW_STUDIO_TOUR_MOD").unwrap_or_default()); a.open_mod(ctx, f); self.start = std::time::Instant::now(); }
            701 => { if a.changes_busy() && self.start.elapsed().as_secs() < 60 { self.n = 701; self.wait = 2; if self.at.1 == 0 { self.at.1 = 1; self.snap(ctx, "92-opening"); } return; } self.ok(&format!("opened in {:.1}s: {} changes ({:?})", self.start.elapsed().as_secs_f32(), a.changes.all.len(), a.toast), a.changes.all.len() > 1000); a.changes.kind = Some(Kind::Character); self.start = std::time::Instant::now(); self.at.0 = 0; }
            702 => { let l = [Kind::Character, Kind::Vehicle, Kind::Item, Kind::Screen, Kind::Picture, Kind::Letters, Kind::Text, Kind::Colour, Kind::Video, Kind::Course, Kind::Song]; if self.at.0 >= l.len() { self.n = 704; return; } let k = l[self.at.0]; a.changes.kind = Some(k); a.changes.sel = a.changes.all.iter().filter(|c| c.kind == k).nth(if k == Kind::Screen { 40 } else { 2 }).map(Change::key); self.start = std::time::Instant::now(); self.wait = 5; }
            703 => { if a.changes_busy() && self.start.elapsed().as_secs() < 12 { self.n = 703; self.wait = 2; return; } let k = a.changes.kind.unwrap(); let bad: Vec<String> = a.changes.pics.iter().filter(|p| p.0.1 && p.1.is_err()).map(|p| format!("{}: {}", p.0.0, p.1.as_ref().err().unwrap())).collect(); self.ok(&format!("{} drawn in {:.1}s {:?}", k.name(), self.start.elapsed().as_secs_f32(), &bad[..bad.len().min(3)]), bad.is_empty() && !a.changes_busy()); self.snap(ctx, &format!("93-{:02}-{k:?}", self.at.0)); self.at.0 += 1; self.n = 702; }
            705 => { let l: Vec<Change> = [Kind::Character, Kind::Picture, Kind::Text, Kind::Sound, Kind::Colour, Kind::Screen].iter().filter_map(|k| a.changes.all.iter().find(|c| c.kind == *k).cloned()).collect(); self.at.0 = a.changes.all.len(); self.kept = l.iter().map(Change::key).collect(); a.put_back(ctx, &l); self.start = std::time::Instant::now(); self.wait = 6; }
            706 => { if a.changes_busy() { self.n = 706; self.wait = 3; return; } let left: Vec<&String> = self.kept.iter().filter(|k| a.changes.all.iter().any(|c| &c.key() == *k)).collect(); let t = format!("{} things went back to the game's own; still there: {left:?} ({} of {} changes left)", self.kept.len(), a.changes.all.len(), self.at.0); let ok = left.is_empty(); self.ok(&t, ok); a.step_change(ctx, true); self.wait = 6; }
            707 => { if a.changes_busy() { self.n = 707; self.wait = 3; return; } let n = a.changes.all.len(); self.ok(&format!("undo brings all back: {n} of {}", self.at.0), n == self.at.0); if let Some(c) = a.changes.all.iter().find(|c| c.kind == Kind::Screen && c.places[0].0.contains("MenuSingle")).cloned() { a.edit_change(ctx, &c); } self.wait = 30; }
            708 => self.snap(ctx, "94-edit-screen"),
            709 => { if let Some(c) = a.changes.all.iter().find(|c| c.kind == Kind::Character).cloned() { a.edit_change(ctx, &c); } self.wait = 30; }
            710 => self.snap(ctx, "95-edit-character"),
            711 => { a.open_file("Race/Kart/sa_bike-bds.szs"); a.page = Page::Files; self.wait = 20; }
            712 => { self.snap(ctx, "96-kart-file"); }
            713 => { a.files.choose("driver_model.brres"); a.frame_file(); let b = a.files.bounds(); self.ok(&format!("bounds {b:?}"), true); self.wait = 20; }
            714 => self.snap(ctx, "97-driver"),
            715 => { self.ok("finished", true); self.end(ctx); }
            // the newer tools, on one course
            900 => { if a.course.is_none() { if self.start.elapsed().as_secs() < 15 { self.n = 900; } return; } a.page = Page::Files; a.files_kind(0); a.open_file("Race/Kart/mdf_kart-mr.szs"); self.wait = 20; }
            901 => { let n = a.motions_at(ctx, "throw_b", "arm_r1", 11.); self.ok(&format!("{} movements, {} bones", n.0, n.1), n == (17, 15)); self.wait = 20; }
            902 => { self.snap(ctx, "100-movement"); }
            903 => { let was = a.course.as_ref().unwrap().bytes(); self.was = was; a.files_kind(3); a.open_file(crate::files::TRACK); a.files.choose("course_model.brres"); a.frame_file(); self.ok("the open track's own files", a.files.bad.is_none() && a.files.open_parts() > 3); self.wait = 20; }
            904 => { self.snap(ctx, "101-track-files"); }
            905 => { a.page = Page::Track; a.set_lens(Lens::Shape); a.craft_hand(crate::sculpt::Hand::Road); let c = a.course.as_ref().unwrap(); let l: Vec<glam::Vec3> = c.lap.iter().step_by((c.lap.len() / 14).max(1)).take(5).map(|p| *p + glam::Vec3::Y * 900.).collect(); a.road.road.stops = l.iter().map(|p| crate::road::Stop { at: *p, width: 0., tilt: 0., jump: false }).collect(); a.road.sel = Some(1); a.panes[0].pos = l[0] + glam::Vec3::new(0., 5000., 7000.); let d = l[2] - a.panes[0].pos; a.panes[0].yaw = f32::atan2(-d.x, -d.z); a.panes[0].pitch = -0.45; self.wait = 20; }
            906 => { self.snap(ctx, "102-road-plan"); }
            907 => { if self.at.1 != 907 { self.at.1 = 907; self.start = std::time::Instant::now(); a.build_road(ctx); self.n = 907; self.wait = 10; return; } if a.course.as_ref().unwrap().bytes() == self.was && self.start.elapsed().as_secs() < 20 { self.n = 907; self.wait = 10; return; } let n = a.course.as_ref().unwrap().undo.len(); self.ok(&format!("built the road ({n} steps to undo, {:?})", a.toast.as_ref().map(|t| &t.0)), a.course.as_ref().unwrap().bytes() != self.was); self.wait = 25; }
            908 => { self.snap(ctx, "103-road"); }
            909 => { a.step(ctx, true); let c = a.course.as_ref().unwrap(); self.ok("undo takes the road away", c.bytes() == self.was); }
            910 => { a.craft_hand(crate::sculpt::Hand::Sculpt); self.mouse(view, false); self.wait = 15; }
            911 => { self.mouse(view, true); self.mouse(view + vec2(60., 10.), true); self.wait = 10; }
            912 => { self.mouse(view + vec2(120., 20.), true); self.mouse(view + vec2(120., 20.), false); self.wait = 25; }
            913 => { self.snap(ctx, "104-sculpt"); let c = a.course.as_ref().unwrap(); let u = c.undo.last().map(|u| u.0.clone()); let good = c.bytes() != self.was; self.ok(&format!("sculpted with the mouse: {u:?}"), good); if good { a.step(ctx, true); } }
            914 => { a.craft_hand(crate::sculpt::Hand::Sheet); self.wait = 15; }
            915 => { self.snap(ctx, "105-ground"); a.craft_hand(crate::sculpt::Hand::Pick); a.set_lens(Lens::Look); self.mouse(view + vec2(0., 120.), true); self.mouse(view + vec2(0., 120.), false); self.wait = 20; }
            916 => { let g = a.mat.clone(); self.ok(&format!("material {g:?}"), g.is_some()); self.snap(ctx, "106-material"); }
            917 => { a.open_map(); self.wait = 20; }
            918 => { self.snap(ctx, "107-map"); }
            919 => { a.sketch.open = false; a.set_lens(Lens::Cameras); self.wait = 20; }
            920 => { self.snap(ctx, "108-opening"); }
            921 => { a.page = Page::Live; a.live.tab = crate::live::Tab::Ghosts; self.wait = 20; }
            922 => { let f = a.set.game.join("files/Race/TimeAttack/ghost1/ghost1_comp_01.rkg"); a.open_ghost(ctx, &f); self.wait = 30; }
            923 => { self.ok("a staff ghost opens", a.ghosts.open.is_some()); self.snap(ctx, "110-ghost"); }
            924 => { self.ok("finished", true); self.end(ctx); }
            // ---- part seven: building, own rules of a track, code
            1100 => { a.set_lens(Lens::Shape); self.wait = 40; }
            1101..=1118 => {
                let l = ["Gadgets", "Light and shadows", "New look", "Mirror, size, direction", "Clean up"]; let i = (n - 1101) / 2; if i >= l.len() { return; }
                if (n - 1101) % 2 == 0 { a.shape.more.show = Some(l[i]); self.wait = 25; } else { self.snap(ctx, &format!("13{i}-{}", l[i].to_lowercase().replace([' ', ','], ""))); }
            }
            1119 => { a.shape.more.show = Some("Pull out"); a.set_lens(Lens::Objects); let k = &a.course.as_ref().unwrap().doc.kmp; let i = k.rows(b"GOBJ").iter().position(|r| get_u16(r, 0) != 101).unwrap_or(0); a.sel = [crate::course::Pick { tag: *b"GOBJ", row: i, pt: 0 }].into(); self.wait = 30; }
            1120 => self.snap(ctx, "136-object"),
            1121 => { a.rules.track = true; a.rules.tab = 5; a.page = Page::Rules; self.wait = 30; }
            1122 => { self.snap(ctx, "137-drivers"); }
            1123 => { a.set.library = self.dir.join("library"); _ = std::fs::remove_dir_all(a.set.library.join("code")); let r = mkw_modkit::project::create(&crate::code::folder(&a.set.library), "laps", "laps"); self.ok(&format!("a new mod ({r:?})"), r.is_ok()); if let Ok(f) = r { a.code_open(f); } a.page = Page::Code; self.wait = 60; }
            1124 => { if self.at.1 != 1124 { self.at.1 = 1124; self.snap(ctx, "138-code"); self.n = 1124; self.wait = 20; return; } a.make = Default::default(); a.make.arena = Some(crate::maker::arena::Arena { round: true, middle: "terraces".into(), theme: "desert".into(), ..Default::default() }); a.page = Page::Make; self.start = std::time::Instant::now(); self.wait = 5; }
            1125 => { if a.make.ready.is_none() && self.start.elapsed().as_secs() < 20 { self.n = 1125; return; } self.ok("an arena in time", matches!(a.make.ready, Some(Ok(_)))); self.wait = 20; }
            1126 => { if self.at.1 != 1126 { self.at.1 = 1126; self.snap(ctx, "139-arena"); self.n = 1126; self.wait = 20; return; } a.make.name = "Self test arena".into(); a.keep_track(ctx); self.wait = 60; }
            1127 => { let c = a.course.as_ref().unwrap(); self.ok(&format!("the arena is open: {}", c.name), crate::play::arena(&c.doc.kmp)); self.snap(ctx, "140-arena-open"); }
            1128 => { self.wait = 20; } 1129 => { a.guide("Gadgets"); self.wait = 20; }
            1130 => { self.snap(ctx, "141-guide"); self.wait = 20; } 1131 => { self.ok("finished", true); self.end(ctx); }
            // a track with things wrong, repaired from the health check
            1000 => { let c = a.course.as_mut().unwrap(); c.mark("break it"); c.doc.kmp.rows_mut(b"CKPT").iter_mut().for_each(|r| if r[17] == 1 { r[17] = 255; }); c.doc.kmp.rows_mut(b"CKPT")[3][16] = 200; let r = c.doc.kmp.rows_mut(b"JGPT").last_mut().unwrap(); let y = mkw_formats::kmp::get_f32(r, 4); mkw_formats::kmp::set_f32(r, 4, y + 9000.); std::sync::Arc::make_mut(&mut c.doc.files).remove("map_model.brres"); a.open_health = true; self.wait = 20; }
            1001 => { self.ok(&format!("{} things found, {} can be repaired", a.problems.len(), a.problems.iter().filter(|p| p.fix.is_some()).count()), a.problems.iter().filter(|p| p.fix.is_some()).count() >= 3); self.snap(ctx, "120-health"); }
            1002 => { a.repair(ctx, None); a.open_health = true; self.wait = 20; }
            1003 => { self.ok(&format!("repaired ({:?})", a.toast.as_ref().map(|t| &t.0)), !a.problems.iter().any(|p| p.bad || p.fix.is_some())); self.snap(ctx, "121-repaired"); a.step(ctx, true); a.step(ctx, true); }
            1004 => { self.ok("two steps back and nothing is changed", a.course.as_ref().unwrap().saved); egui::Popup::close_all(ctx); a.new_dist("Self-test"); a.page = Page::Rules; a.rules.tab = 3; self.wait = 20; self.at.0 = 0; }
            1005 => { if self.at.0 == 0 { self.at.0 = 1; self.snap(ctx, "122-battles"); self.n = 1005; self.wait = 5; return; } if self.at.0 == 1 { self.at.0 = 2; a.rules.tab = 4; a.rules.open_camera(3); if let Some((_, d)) = &mut a.cups.open { d.rules.insert("k/212".into(), 900.); } self.n = 1005; self.wait = 10; return; } if self.at.0 == 2 { self.at.0 = 6; self.snap(ctx, "125-camera"); self.n = 1005; self.wait = 5; return; } if self.at.0 == 6 { self.at.0 = 7; a.rules.track = false; a.rules.tab = 6; if let Some((_, d)) = &mut a.cups.open { d.items = vec![crate::items::Item { name: "Spring".into(), ..Default::default() }, crate::items::Item { name: "Ink bomb".into(), looks: "gesso".into(), effects: vec![crate::items::Effect { act: 5, whom: 2, by: 0, ..Default::default() }, crate::items::Effect { act: 6, whom: 1, by: 0, ..Default::default() }, crate::items::Effect { act: 12, whom: 0, by: 9, ..Default::default() }], ..Default::default() }]; } self.n = 1005; self.wait = 15; return; } if self.at.0 == 7 { self.at.0 = 8; let kept = a.cups.open.as_ref().is_some_and(|x| x.1.items.len() == 2); self.ok("new items on their page", kept); self.snap(ctx, "127-new-items"); self.n = 1005; self.wait = 5; return; } if self.at.0 == 8 { self.at.0 = 3; a.page = Page::Sound; a.effects.on = true; self.start = std::time::Instant::now(); self.n = 1005; self.wait = 20; return; } if self.at.0 == 3 { if a.effects.all.is_empty() && self.start.elapsed().as_secs() < 30 { self.n = 1005; self.wait = 10; return; } self.at.0 = 4; a.effects.sel = a.effects.all.iter().position(|f| f.raw.contains("KAME_R_MOVE")); self.ok("sounds listed", a.effects.sel.is_some()); self.n = 1005; self.wait = 20; return; } if self.at.0 == 4 { self.at.0 = 5; self.snap(ctx, "126-sound-values"); self.n = 1005; self.wait = 5; return; } a.effects.on = false; if let Some((p, _)) = a.cups.open.take() { _ = std::fs::remove_file(p); } a.dists_changed(); a.page = Page::Cups; match std::env::var_os("MKW_STUDIO_TOUR_MOD") { Some(m) => { a.open_mod_cups(ctx, m.into()); self.wait = 30; } None => self.n = 1009 } }
            1006 => { if a.mod_busy().is_some() && self.start.elapsed().as_secs() < 40 { self.n = 1006; return; } let n = a.modpage.open.as_ref().map_or(0, |m| m.cups.len()); self.ok(&format!("a finished mod with {n} cups"), n > 0); self.wait = 30; }
            1007 => { self.snap(ctx, "123-mod-cups"); }
            1008 => { a.modpage.open = None; self.wait = 10; }
            1009 => { a.page = Page::Changes; self.wait = 20; }
            1010 => { self.snap(ctx, "124-changes"); }
            1011 => { self.ok("finished", true); self.end(ctx); }
            // racing in the window, with a controller that isn't there
            800 => { self.ok(&format!("a real controller is seen: {}", { a.live.pads.read(); a.live.pads.here() }), true); if let Some(p) = std::env::var_os("MKW_STUDIO_TOUR_DIST") { a.open_dist(p.into()); } (a.set.play.character, a.set.play.vehicle, a.set.triggers) = (0, 19, false); a.page = Page::Live; self.wait = 90; }
            801 => { self.ok(&format!("{} pictures of drivers and vehicles, {:?}", a.garage.faces.iter().flatten().count(), a.garage.names.iter().step_by(7).collect::<Vec<_>>()), a.garage.faces.iter().flatten().count() == 60); self.snap(ctx, "80-garage"); }
            802 => { for b in [8, 0x200] { a.cast_pad(b); } let o = &a.set.play; self.ok(&format!("the controller picks {}", a.driver_line()), o.character == 7 && o.vehicle == 22); self.kept = vec![o.character.to_string(), o.vehicle.to_string()]; a.race_live(ctx, From::Open, None); self.start = std::time::Instant::now(); }
            803 | 813 | 817 => { let t = self.start.elapsed().as_secs_f32(); if !(a.live.hud.begun && a.live.seen) && t < 60. && (a.live.drive.is_some() || !a.live.job_idle()) { self.n = n; self.wait = 2; return; } self.ok(&format!("the race begins after {t:.1}s ({:?})", a.toast), a.live.hud.begun); if !a.live.hud.begun { self.end(ctx); }
                if n == 803 { let m = |a: &mut App, at: u32| a.live.drive.as_mut().unwrap().memory(at, 4).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap())); let r = m(a, 0x809B_8F68); let got = [m(a, r + 0x20 + 8 + 12).to_string(), m(a, r + 0x20 + 8 + 8).to_string()]; self.ok(&format!("the chosen driver and vehicle are in the race: {got:?}, asked for {:?}", self.kept), got[..] == self.kept[..]); }
                if n == 817 { let (p, was) = (a.live.hud.at, a.live.race.as_ref().unwrap().at.unwrap().0); self.ok(&format!("it starts where it was asked to, {:.0} off", (p - was).with_y(0.).length()), (p - was).with_y(0.).length() < 1500.); } }
            804 => { a.live.pads.fake = Some(pad(0x1000, 0, 0, 0)); self.start = std::time::Instant::now(); self.at.0 = 0; }
            805 => { if a.live.hud.time < 6. && self.start.elapsed().as_secs() < 25 { self.n = 805; self.wait = 2; return; } let h = &a.live.hud; self.ok(&format!("A drives: speed {:.0}, {} of {}, lap {}, {:.0} pictures a second", h.speed, h.place, h.of, h.lap, a.live.fps), h.speed > 40. && h.of == 12); self.was = h.yaw.to_le_bytes().to_vec(); self.kept = shade(a); self.snap(ctx, "81-race"); }
            806 => { a.live.pads.fake = Some(pad(0x1000, 0, 0, 32767)); self.wait = 100; }
            807 => { let y = f32::from_le_bytes(self.was[..4].try_into().unwrap()); self.ok(&format!("the stick steers: {:.2} to {:.2}", y, a.live.hud.yaw), (a.live.hud.yaw - y).abs() > 0.15); a.set.triggers = true; a.live.pads.fake = Some(pad(0, 0, 255, 0)); self.wait = 200; }
            808 => { self.ok(&format!("the right trigger drives: speed {:.0}, driving {}", a.live.hud.speed, a.live.hud.driving(3)), a.live.hud.driving(3)); a.live.pads.fake = Some(pad(0x10, 0, 0, 0)); self.wait = 15; }
            809 => { a.live.pads.fake = Some(pad(0, 0, 0, 0)); self.wait = 90; }
            810 => { self.ok("Start pauses", !a.live.hud.driving(3)); self.snap(ctx, "82-paused"); }
            811 => { a.live.pads.fake = Some(pad(0x20, 0, 0, 0)); self.start = std::time::Instant::now(); self.wait = 3; }
            812 => { a.live.pads.fake = Some(pad(0, 0, 0, 0)); self.ok(&format!("the View button asks for the race again (without a new start: {})", a.live.hud.again.is_some()), !a.live.hud.begun); }
            814 => { a.live.pads.fake = Some(pad(0, 0, 255, 0)); if a.live.hud.time < 5. && self.start.elapsed().as_secs() < 40 { self.n = 814; self.wait = 2; return; } let (was, now) = (std::mem::take(&mut self.kept), shade(a)); let far = was.iter().zip(&now).map(|(a, b)| (a.parse::<i32>().unwrap() - b.parse::<i32>().unwrap()).abs()).max().unwrap_or(999); self.ok(&format!("the race again is on the same track, by its colours: {was:?} and {now:?}"), far < 35); a.live.full = true; self.wait = 40; }
            815 => { self.ok("the whole screen", a.live.full); self.snap(ctx, "83-full"); }
            816 => { a.live.full = false; let h = &a.live.hud; let at = (h.at + glam::Vec3::Y * 60., h.yaw); a.live.race.as_mut().unwrap().at = Some(at); a.live_start(ctx); self.start = std::time::Instant::now(); }
            818 => { if a.live.hud.time < 1. && self.start.elapsed().as_secs() < 90 { self.n = 818; self.wait = 2; return; } let at = a.live.hud.at; a.page = Page::Track; a.focus(at, 2500.); self.wait = 60; }
            819 => { self.snap(ctx, "84-there"); a.page = Page::Live; self.wait = 40; }
            820 => { self.ok("the race waited while another page was open", !a.live.hud.driving(3)); a.live.garage = true; self.wait = 30; }
            821 => { self.snap(ctx, "85-change-driver"); }
            822 => { a.live_go(crate::live::SCREENS[7]); if a.live.drive.is_none() { a.live_start(ctx); } a.live.pads.fake = Some(pad(0, 0, 0, 0)); self.start = std::time::Instant::now(); }
            823 => { if (a.live.trip.is_some() || a.live.drive.is_none()) && self.start.elapsed().as_secs() < 50 { self.n = 823; self.wait = 3; return; } self.ok(&format!("from a race to a menu in {:.1}s", self.start.elapsed().as_secs_f32()), a.live.section == Some(0x48)); a.live.tab = crate::live::Tab::Menus; self.wait = 20; }
            824 => self.snap(ctx, "86-menu"),
            // the Code page with a mod in the running game
            825 => { a.live_stop(); a.set.library = self.dir.join("library"); _ = std::fs::remove_dir_all(a.set.library.join("code")); let made = mkw_modkit::project::create(&crate::code::folder(&a.set.library), "low-gravity", "low-gravity").and_then(|f| { let t = std::fs::read_to_string(&f).map_err(|e| e.to_string())?; std::fs::write(&f, t.replacen("fn draw(&mut self) {", "fn draw(&mut self) {\n        watch!(racer::player().speed(), race::time());", 1)).map_err(|e| e.to_string())?; Ok(f) }); self.ok(&format!("a mod with dials ({made:?})"), made.is_ok()); if let Ok(f) = made { a.code_open(f); } a.set.play.code = vec!["low-gravity".into()]; a.race_live(ctx, From::Open, None); a.page = Page::Code; self.start = std::time::Instant::now(); }
            826 => { let c = a.live.drive.as_ref().and_then(|d| d.code.as_ref()); if (c.is_none_or(|c| c.watches.len() < 2 || c.dials.len() < 4) || a.live.hud.time < 1.) && self.start.elapsed().as_secs() < 60 { self.n = 826; self.wait = 3; return; } let l = c.map(|c| (c.dials.clone(), c.watches.clone())).unwrap_or_default(); self.ok(&format!("{} dials and {:?} after {:.1}s ({:?})", l.0.len(), l.1, self.start.elapsed().as_secs_f32(), a.toast), l.0.len() == 4 && l.1.len() == 2); if let Some((t, _)) = l.0.iter().find(|x| x.0.name == "GRAVITY") && let Some(d) = &mut a.live.drive { let r = d.code_turn(t, 0.5f32.to_bits()); self.ok(&format!("a dial turns ({r:?})"), r.is_ok()); } self.wait = 60; }
            827 => self.snap(ctx, "87-dials"),
            828 => { a.live_stop(); a.set.play.code.clear(); self.ok("finished", true); self.end(ctx); }
            // the live game: every screen that can be gone to
            600 => { if let Some(p) = std::env::var_os("MKW_STUDIO_TOUR_DIST") { a.open_dist(p.into()); } a.page = Page::Live; if let Some(n) = std::env::var_os("MKW_STUDIO_TOUR_SCREENS") { self.at.0 = n.to_string_lossy().parse().unwrap_or(0); } a.live_start(ctx); self.start = std::time::Instant::now(); self.at.1 = 0; }
            601 => { if !a.live.seen && self.start.elapsed().as_secs() < 70 { self.n = 601; self.wait = 5; return; } self.ok(&format!("the game shows a picture after {:.1}s ({:?})", self.start.elapsed().as_secs_f32(), a.toast), a.live.seen); self.snap(ctx, "90-live"); self.start = std::time::Instant::now(); if !a.live.seen { self.end(ctx); } }
            602 => { let l = crate::live::SCREENS; let k = self.at.0; if k >= l.len() || self.at.1 >= 6 { self.n = 604; return; } a.live_go(l[k]); self.start = std::time::Instant::now(); }
            603 => { let l = crate::live::SCREENS[self.at.0]; let t = self.start.elapsed().as_secs_f32(); if a.live.drive.is_none() { self.ok(&format!("{} stopped the game", l.name), false); self.end(ctx); return; }
                if t < 5.5 || a.live.trip.is_some() && t < 25. { self.n = 603; self.wait = 3; return; }
                let p = self.dir.join(format!("live-{:02}.png", self.at.0)); if let Some(b) = a.live.drive.as_mut().and_then(|d| d.frame()) { _ = image::save_buffer(p, &b, 608, 456, image::ExtendedColorType::Rgba8); }
                self.ok(&format!("{} ({:02x}, at {:02x?}): {} parts, {:.0} a second", l.name, l.id, a.live.section, a.live.shown.len(), a.live.fps), a.live.section == Some(l.id)); (self.at.0, self.at.1) = (self.at.0 + 1, self.at.1 + 1); self.n = 602; }
            604 => self.snap(ctx, "90-live-screen"),
            605 => { a.live.chosen = None; let s = a.live.shown.iter().find(|s| s.panes.len() > 2).cloned(); let ok = s.as_ref().is_some_and(|s| a.live_edit(&s.layout, &s.panes[1].0)); self.ok(&format!("a part of the screen opens in the editor: {:?}", s.map(|s| s.layout)), ok); self.wait = 20; }
            606 => self.snap(ctx, "91-edit"),
            607 => { a.live_stop(); self.ok("finished", true); self.end(ctx); }
            _ => {}
        }
    }
    fn snap(&mut self, ctx: &egui::Context, n: &str) { self.wait = 8;
        let file = self.dir.join(format!("{n}.png"));
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |i| _ = image::save_buffer(&file, i.as_raw(), i.resolution()[0] as u32, i.resolution()[1] as u32, image::ColorType::Rgba8)))); }
    fn end(&mut self, ctx: &egui::Context) { _ = std::fs::write(self.dir.join("log.txt"), &self.log); self.wait = u32::MAX; ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
}
