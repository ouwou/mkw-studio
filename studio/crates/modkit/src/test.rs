//! Driving a test: brings the running game into a situation, waits for things to happen and says how it went.
//! Nothing here blocks: [`Run::tick`] is called again and again until it answers.
use crate::{link::{Command, Effect, Link, Memory}, names};
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Debug, Default, Serialize)]
pub struct Racer {
    pub number: u32,
    /// Who drives what.
    pub who: String,
    pub at: [f32; 3],
    pub speed: f32,
    pub lap: u32,
    pub checkpoint: u32,
    pub place: u32,
    pub finished: bool,
    /// The item in hand (the game's number) and how many.
    pub item: Option<(u32, u32)>,
    pub item_name: Option<String>,
    pub on_ground: bool,
    pub boosting: bool,
    pub hit: bool,
    pub human: bool,
    pub progress: f32,
}
/// How the race stands.
#[derive(Clone, Debug, Default, Serialize)]
pub struct State {
    /// Frames since the mods' loader started.
    pub frames: u32,
    pub race: bool,
    pub paused: bool,
    /// Seconds since the start signal; below zero during the countdown.
    pub time: f32,
    pub laps: u32,
    pub course: u32,
    pub objects: u32,
    pub racers: Vec<Racer>,
}
const TELEMETRY: u32 = 0x1_6000;
const WORDS: usize = 8 + 12 * 16;
/// Nothing until the loader is running in the game.
pub fn state(link: &Link, m: &mut impl Memory) -> Option<State> {
    let b = m.read(link.layout.base + TELEMETRY, WORDS * 4)?;
    if b.len() < WORDS * 4 { return None; }
    let w = |i: usize| crate::elf::u32be(&b, 4 * i);
    if w(0) != 0x4D4B_544D { return None; }
    let f = |i| f32::from_bits(w(i));
    let race = w(2) != 0;
    let racers = (0..12).filter(|i| w(8 + 16 * i) != 0).map(|i| {
        let a = 8 + 16 * i;
        let item = (w(a + 10) > 0 && w(a + 9) != 20).then(|| (w(a + 9), w(a + 10)));
        let called = |of: &str, n: u32| names::name(of, n).map_or_else(|| format!("{of} {n}"), str::to_owned);
        Racer { number: i as u32, who: format!("{} on {}", called("Character", w(a + 13)), called("Vehicle", w(a + 14))), item_name: item.map(|i| called("Item", i.0)), at: [f(a + 1), f(a + 2), f(a + 3)], speed: f(a + 4), lap: w(a + 5), checkpoint: w(a + 6), place: w(a + 7), finished: w(a + 8) != 0,
            item, on_ground: w(a + 11) & 1 != 0, boosting: w(a + 11) & 2 != 0, hit: w(a + 11) & 4 != 0, human: w(a + 11) & 8 != 0, progress: f(a + 12) }
    }).collect();
    Some(State { frames: w(1), race, paused: w(7) != 0, time: if race { (w(3) as f32 - 240.) / 60. } else { 0. }, laps: w(4), course: w(5), objects: w(6), racers })
}

/// Player 1's controller, for scripted input. Buttons are named A, B, L, R, Z, Start, Up, Down, Left, Right.
pub trait Pad {
    fn hold(&mut self, button: &str, down: bool) -> Result<(), String>;
    fn stick(&mut self, x: f32, y: f32);
}

/// Something that can be waited for.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    /// A race is loaded.
    Race,
    /// The game is paused.
    Paused,
    /// Seconds since the start signal.
    Time(f32),
    Checkpoint { racer: u32, checkpoint: u32 },
    Lap { racer: u32, lap: u32 },
    Finished { racer: u32 },
    Item { racer: u32, #[serde(deserialize_with = "item")] kind: u32 },
    Hit { racer: u32 },
    Boosting { racer: u32 },
    /// In the air.
    Airborne { racer: u32 },
    Place { racer: u32, place: u32 },
    Near { racer: u32, at: [f32; 3], within: f32 },
    Faster { racer: u32, than: f32 },
    /// A line of the log contains this, since the run began.
    Logged(String),
    /// A `watch!` of this name shows this now.
    Watch { name: String, is: String },
    /// The opposite of something else.
    Not(Box<When>),
    /// All of these at once.
    All(Vec<When>),
    /// At least one of these.
    Any(Vec<When>),
}
impl When {
    pub fn met(&self, s: &State, log: &str, watches: &[(String, String)]) -> bool {
        let racer = |n: &u32, f: &dyn Fn(&Racer) -> bool| s.racers.iter().any(|r| r.number == *n && f(r));
        match self {
            When::Race => s.race,
            When::Paused => s.paused,
            When::Time(t) => s.race && s.time >= *t,
            When::Checkpoint { racer: n, checkpoint } => racer(n, &|r| r.checkpoint == *checkpoint),
            When::Lap { racer: n, lap } => racer(n, &|r| r.lap >= *lap),
            When::Finished { racer: n } => racer(n, &|r| r.finished),
            When::Item { racer: n, kind } => racer(n, &|r| r.item.is_some_and(|i| i.0 == *kind)),
            When::Hit { racer: n } => racer(n, &|r| r.hit),
            When::Boosting { racer: n } => racer(n, &|r| r.boosting),
            When::Near { racer: n, at, within } => racer(n, &|r| (0..3).map(|i| (r.at[i] - at[i]).powi(2)).sum::<f32>() <= within * within),
            When::Faster { racer: n, than } => racer(n, &|r| r.speed > *than),
            When::Airborne { racer: n } => racer(n, &|r| !r.on_ground),
            When::Place { racer: n, place } => racer(n, &|r| r.place == *place),
            When::Logged(text) => log.contains(text.as_str()),
            When::Watch { name, is } => watches.iter().any(|w| w.0 == *name && w.1 == *is),
            When::Not(w) => !w.met(s, log, watches),
            When::All(l) => l.iter().all(|w| w.met(s, log, watches)),
            When::Any(l) => l.iter().any(|w| w.met(s, log, watches)),
        }
    }
}
/// One thing a test does.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Step {
    /// Waits until it happens, at most `seconds` of the game.
    Until { when: When, #[serde(default = "half_a_minute")] seconds: f32 },
    /// Lets the game run this long.
    Wait { seconds: f32 },
    /// Fails unless it is so right now.
    Expect { when: When },
    Freeze { on: bool },
    /// Runs this many frames of a frozen game.
    Frames { count: u32 },
    /// Waits this many sixtieths of a second extra for each frame; 0 is full speed.
    Slow { by: u32 },
    Laps { count: u32 },
    Lap { racer: u32, lap: u32 },
    Place { racer: u32, at: [f32; 3] },
    Checkpoint { racer: u32, checkpoint: u32 },
    /// `racer` left out: everyone.
    Item { #[serde(default)] racer: Option<u32>, #[serde(deserialize_with = "item")] kind: u32, #[serde(default = "one")] count: u32 },
    Effect { racer: u32, effect: Effect },
    /// Turns a number of `tune!`: `NAME`, or `mod/NAME`.
    Tune { name: String, value: serde_json::Value },
    Hold { button: String },
    Release { button: String },
    Stick { x: f32, #[serde(default)] y: f32 },
}
fn half_a_minute() -> f32 { 30. }
fn one() -> u32 { 1 }
/// An item by its number or its name.
fn item<'a, D: Deserializer<'a>>(d: D) -> Result<u32, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    let n = v.as_u64().map(|n| n as u32).or_else(|| names::number("Item", v.as_str()?));
    n.ok_or_else(|| serde::de::Error::custom(format!("there's no item called {v}")))
}

#[derive(Clone, Debug, Serialize)]
pub struct Done { pub step: usize, pub ok: bool, /** Race time when it was done. */ pub time: f32, pub note: String }
#[derive(Clone, Debug, Serialize)]
pub struct Report { pub passed: bool, pub steps: Vec<Done>, pub state: State, pub log: String, /** What the game's crash record says, if one appeared during the run. */ pub crash: Option<String> }

pub struct Run {
    steps: Vec<Step>,
    next: usize,
    done: Vec<Done>,
    log: String,
    /// Commands of the current step still to be sent, and the one that's under way.
    queue: Vec<Command>,
    sent: Option<u32>,
    begun: Option<(u32, f64)>,
    crashes: Option<u32>,
    held: Vec<String>,
}
impl Run {
    pub fn new(steps: Vec<Step>) -> Self { Run { steps, next: 0, done: vec![], log: String::new(), queue: vec![], sent: None, begun: None, crashes: None, held: vec![] } }
    /// The step being worked on.
    pub fn step(&self) -> usize { self.next }
    fn commands(step: &Step, s: &State) -> Vec<Command> {
        match *step {
            Step::Freeze { on } => vec![Command::Freeze(on)],
            Step::Frames { count } => vec![Command::Step(count)],
            Step::Slow { by } => vec![Command::Slow(by)],
            Step::Laps { count } => vec![Command::Laps(count)],
            Step::Lap { racer, lap } => vec![Command::Lap { racer, lap }],
            Step::Place { racer, at } => vec![Command::Place { racer, at }],
            Step::Checkpoint { racer, checkpoint } => vec![Command::PlaceAtCheckpoint { racer, checkpoint }],
            Step::Item { racer: Some(racer), kind, count } => vec![Command::Item { racer, kind, count }],
            Step::Item { racer: None, kind, count } => s.racers.iter().map(|r| Command::Item { racer: r.number, kind, count }).collect(),
            Step::Effect { racer, effect } => vec![Command::Effect { racer, effect }],
            _ => vec![],
        }
    }
    /// Carries the test on. `now` is any clock in seconds; it only guards against a game that has stopped.
    /// Call it at least a few times a second until it answers with the report.
    pub fn tick(&mut self, link: &mut Link, m: &mut impl Memory, mut pad: Option<&mut dyn Pad>, now: f64) -> Option<Report> {
        let state = state(link, m);
        self.log += &link.log(m);
        let watches = link.watches(m);
        let status = link.status(m);
        if let Some(status) = &status { self.crashes.get_or_insert(status.crashes); }
        loop {
            let Some(step) = self.steps.get(self.next).cloned() else { return Some(self.report(link, m, pad, state)) };
            let time = state.as_ref().map_or(0., |s| s.time);
            let frames = state.as_ref().map_or(0, |s| s.frames);
            if self.begun.is_none() {
                self.begun = Some((frames, now));
                self.queue = state.as_ref().map(|s| Self::commands(&step, s)).unwrap_or_default();
                self.queue.reverse();
                self.sent = None;
            }
            let (from, since) = self.begun.unwrap_or_default();
            let game = frames.wrapping_sub(from) as f32 / 60.;
            // a game that stands still or hasn't started yet is only given so long
            let gave_up = |limit: f32| now - since > limit as f64 * 3. + 20.;
            let outcome: Option<Result<String, String>> = match (&state, &step) {
                (None, Step::Until { seconds, .. }) => gave_up(*seconds).then(|| Err("The game isn't answering.".into())),
                (None, _) => gave_up(10.).then(|| Err("The game isn't answering.".into())),
                (Some(s), Step::Until { when, seconds }) => if when.met(s, &self.log, &watches) { Some(Ok(format!("after {game:.1} s"))) }
                    else if game > *seconds && s.race || gave_up(*seconds) { Some(Err(format!("didn't happen within {seconds} s"))) } else { None },
                (Some(_), Step::Wait { seconds }) => if game >= *seconds { Some(Ok(String::new())) } else { gave_up(*seconds).then(|| Err("The game stands still.".into())) },
                (Some(s), Step::Expect { when }) => Some(if when.met(s, &self.log, &watches) { Ok(String::new()) } else { Err("isn't so".into()) }),
                (Some(_), Step::Hold { button } | Step::Release { button }) => {
                    let down = matches!(step, Step::Hold { .. });
                    Some(match pad.as_deref_mut() {
                        Some(p) => p.hold(button, down).map(|()| { self.held.retain(|b| b != button); if down { self.held.push(button.clone()); } String::new() }),
                        None => Err("There's no controller to press it with.".into()),
                    })
                }
                (Some(_), Step::Tune { name, value }) => Some(link.find_tune(name).and_then(|t| { let b = t.bits(value)?; link.turn(m, &t, b) }).map(|()| String::new())),
                (Some(_), Step::Stick { x, y }) => Some(match pad.as_deref_mut() { Some(p) => { p.stick(*x, *y); Ok(String::new()) } None => Err("There's no controller to steer with.".into()) }),
                (Some(_), _) => {
                    if let Some(seq) = self.sent {
                        match link.done(m, seq) {
                            Some(true) => { self.sent = None; if self.queue.is_empty() { Some(Ok(String::new())) } else { None } }
                            Some(false) => Some(Err("The game couldn't do that now.".into())),
                            None => gave_up(10.).then(|| Err("The game didn't take the command.".into())),
                        }
                    } else if let Some(c) = self.queue.pop() {
                        match link.command(m, c) { Ok(seq) => { self.sent = Some(seq); None } Err(e) => Some(Err(e)) }
                    } else {
                        Some(Err("There's nothing to do it to.".into()))
                    }
                }
            };
            let outcome = outcome?;
            let ok = outcome.is_ok();
            self.done.push(Done { step: self.next, ok, time, note: outcome.unwrap_or_else(|e| e) });
            self.begun = None;
            self.next += 1;
            if !ok { self.next = self.steps.len(); }
        }
    }
    fn report(&mut self, link: &mut Link, m: &mut impl Memory, pad: Option<&mut dyn Pad>, state: Option<State>) -> Report {
        // nothing stays pressed after a test
        if let Some(p) = pad {
            for b in self.held.drain(..) { _ = p.hold(&b, false); }
            p.stick(0., 0.);
        }
        let crashed = link.status(m).is_none_or(|s| self.crashes.is_some_and(|before| s.crashes > before));
        Report { passed: self.done.iter().all(|d| d.ok), steps: std::mem::take(&mut self.done), state: state.unwrap_or_default(), log: std::mem::take(&mut self.log), crash: crashed.then(|| "See the crash record (Link::crash).".to_owned()) }
    }
}
