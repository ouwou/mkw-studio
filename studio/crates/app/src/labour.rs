//! Changes to the open track that may take a while: they work on a copy, off the window's own thread, and can be given up.
use std::time::Instant;

use crate::course::Course;
use crate::doctor::{self, Found};
use crate::jobs::{self, Job};
use crate::shape::{Chosen, Mesh};
use crate::theme::*;
use crate::App;

type Res<T> = Result<T, String>;
/// What comes back: the changed track, the chosen piece in it, and what to tell.
type Fruit = (Course, Option<(Mesh, Chosen)>, String);
pub struct Labour { job: Option<Job<Res<Fruit>>>, since: Instant, /** Drawing a road ends when it's built. */ road: bool }
#[derive(Default)]
pub struct Watch { health: Option<(Job<Res<Vec<Found>>>, (usize, usize))> }

impl App {
    /// Runs a change of the track. Quick ones are done before the next picture; for the others a note with a way out appears.
    pub fn labour(&mut self, ctx: &egui::Context, name: &str, work: impl FnOnce(&mut Course) -> Res<(Option<(Mesh, Chosen)>, String)> + Send + 'static) {
        if self.labour.is_some() { return; } let Some(c) = &self.course else { return }; let mut c = c.clone();
        let job = Job::start(ctx, name, move || { let (m, say) = work(&mut c)?; Ok((c, m, say)) });
        let mut l = Labour { job: Some(job), since: Instant::now(), road: self.road.on };
        while l.job.is_some() && l.since.elapsed().as_millis() < 120 { if let Some(r) = jobs::finished(&mut l.job) { return self.harvest(ctx, r, l.road); } std::thread::sleep(std::time::Duration::from_millis(2)); }
        self.labour = Some(l);
    }
    fn harvest(&mut self, ctx: &egui::Context, r: Res<Fruit>, road: bool) {
        match r {
            Ok((c, m, say)) => { self.course = Some(c); match m { Some(m) => self.shape_done(ctx, Ok(m)), None => { self.forget_shape(); self.upload(); } } if road { self.road.on = false; self.road.road.stops.clear(); self.road.sel = None; } if !say.is_empty() { self.say(ctx, say); } }
            Err(e) => { self.forget_shape(); self.say(ctx, e); }
        }
    }
    /// Looks after work that is still going on. Nothing else can be changed meanwhile.
    pub fn poll_labour(&mut self, ctx: &egui::Context) {
        if let Some((j, of)) = self.watch.health.take() { let mut j = Some(j); match jobs::finished(&mut j) { Some(r) => if let Ok(l) = r && self.checked == Some(of) { self.problems = l; self.looked = Some(of); }, None => self.watch.health = j.map(|j| (j, of)) } }
        let Some(l) = &mut self.labour else { return };
        if let Some(r) = jobs::finished(&mut l.job) { let road = l.road; self.labour = None; return self.harvest(ctx, r, road); }
        let name = l.job.as_ref().map_or(String::new(), |j| j.name.clone()); let t = l.since.elapsed().as_secs(); let mut stop = false;
        ctx.input_mut(|i| i.events.retain(|e| matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. } | egui::Event::PointerGone)));
        egui::Modal::new(egui::Id::unique("labour")).show(ctx, |ui| { ui.set_width(300.); ui.vertical_centered(|ui| { ui.add_space(6.); title(ui, &name); ui.add_space(4.); ui.add(egui::Spinner::new().size(30.)); note(ui, if t < 3 { String::new() } else { format!("{t} seconds so far") }); ui.add_space(4.); stop = ui.button("Cancel").on_hover_text("The track stays as it was").clicked(); }); });
        if stop { self.labour = None; self.forget_shape(); self.say(ctx, "Given up. Nothing was changed"); }
        ctx.request_repaint_after(std::time::Duration::from_millis(60));
    }
    /// Waits for work that is still going on, for the self-test.
    pub fn wait_labour(&mut self, ctx: &egui::Context) {
        while let Some(l) = &mut self.labour { if let Some(r) = jobs::finished(&mut l.job) { let road = l.road; self.labour = None; self.harvest(ctx, r, road); } else { std::thread::sleep(std::time::Duration::from_millis(5)); } }
    }
    /// The close look at a track, which can take seconds on large ones.
    pub fn look_closely(&mut self, ctx: &egui::Context) {
        let (Some(c), Some(of)) = (&self.course, self.checked) else { return }; if self.looked.is_some() || self.watch.health.as_ref().is_some_and(|h| h.1 == of) { return; }
        let c = c.clone(); self.watch.health = Some((Job::start(ctx, "Looking closely", move || Ok(doctor::all(&c))), of));
    }
    pub fn looking_closely(&self) -> bool { self.watch.health.is_some() }
}
