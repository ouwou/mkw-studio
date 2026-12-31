//! A running game, seen from outside: swapping the mods, reading what they say, giving commands.
use crate::build::{Built, IMAGE_SIZE, Layout, STAGE};
use crate::crash::{self, Crash};
use crate::tune::Tune;

/// How the game's memory is reached.
pub trait Memory {
    fn read(&mut self, at: u32, len: usize) -> Option<Vec<u8>>;
    fn write(&mut self, at: u32, bytes: &[u8]) -> bool;
}

const CONTROL: u32 = 0x1_0000;
const LOG: u32 = 0x1_1000;
const LOG_SIZE: u32 = 0x4000;
const CRASH: u32 = 0x1_5000;
const MAGIC_CONTROL: u32 = 0x4D4B_4354;
const ABI: u32 = 2;
const WATCHES: u32 = 0x1_8000;
const WATCHES_SIZE: usize = 0x4000;
// words of the control block, as `mkw::abi::ctl`
const COMMAND_SEQ: usize = 4;
const COMMAND_DONE: usize = 14;
const COMMAND_RESULT: usize = 15;
const LOAD_SEQ: usize = 16;
const BUDGET: u32 = 25;
const TABLE: usize = 0x100;
const ENTRY: usize = 64;

#[derive(Clone, Debug, serde::Serialize)]
pub struct ModState { pub name: String, /** It failed and isn't called any more. */ pub failed: bool }
#[derive(Clone, Debug, serde::Serialize)]
pub struct Status {
    /// Frames since the loader started; if it stops going up, the game hangs or is frozen.
    pub frames: u32,
    pub frozen: bool,
    pub mods: Vec<ModState>,
    /// The number of the last swap the game has done, and how it went.
    pub loaded: u32,
    pub load_result: u32,
    /// How many crash records have been written.
    pub crashes: u32,
    log_written: u32,
}
/// What the studio can ask of the game.
#[derive(Clone, Copy, Debug)]
pub enum Command {
    /// Stops the game between two frames, or lets it go on.
    Freeze(bool),
    /// Runs this many frames and freezes again.
    Step(u32),
    /// Waits this many sixtieths of a second extra for each frame.
    Slow(u32),
    Place { racer: u32, at: [f32; 3] },
    Item { racer: u32, kind: u32, count: u32 },
    /// How many laps the race has from now on.
    Laps(u32),
    /// Onto the respawn point of a checkpoint.
    PlaceAtCheckpoint { racer: u32, checkpoint: u32 },
    /// Makes the game count this lap as the one the racer is on.
    Lap { racer: u32, lap: u32 },
    Effect { racer: u32, effect: Effect },
}
/// Something done to a kart.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Effect { Mushroom, Star, Mega, Ink, Respawn, Finish, SpinOut, Knock, Throw, Squash, Shock }
impl Effect {
    fn number(self) -> u32 {
        match self { Effect::Mushroom => 0, Effect::Star => 1, Effect::Mega => 2, Effect::Ink => 3, Effect::Respawn => 4, Effect::Finish => 5,
            // 16 and up: the game's kinds of harm
            Effect::SpinOut => 16, Effect::Knock => 18, Effect::Throw => 23, Effect::Squash => 28, Effect::Shock => 26 }
    }
}
pub struct Link {
    pub layout: Layout,
    /// The numbers of the mods in the game that can be turned; see [`Link::knows`].
    pub tunes: Vec<Tune>,
    log_read: u32,
}
fn word(b: &[u8], i: usize) -> u32 { crate::elf::u32be(b, 4 * i) }
impl Link {
    pub fn new(layout: Layout) -> Self { Link { layout, tunes: vec![], log_read: 0 } }
    /// Says which mods the game has, so their numbers can be turned. [`Link::load`] does it by itself.
    pub fn knows(&mut self, built: &Built) { self.tunes = built.tunes.clone(); }
    fn control(&self) -> u32 { self.layout.base + CONTROL }
    /// Nothing until the loader is running in the game.
    pub fn status(&self, m: &mut impl Memory) -> Option<Status> {
        let b = m.read(self.control(), TABLE + 32 * ENTRY)?;
        if word(&b, 0) != MAGIC_CONTROL || word(&b, 1) != ABI { return None; }
        let mods = (0..word(&b, 22).min(32) as usize).map(|i| {
            let e = &b[TABLE + i * ENTRY..TABLE + (i + 1) * ENTRY];
            ModState { name: String::from_utf8_lossy(e[..48].split(|c| *c == 0).next().unwrap_or(&[])).into_owned(), failed: crate::elf::u32be(e, 48) != 0 }
        }).collect();
        Some(Status { frames: word(&b, 2), frozen: word(&b, 21) != 0, mods, loaded: word(&b, 19), load_result: word(&b, 20), crashes: word(&b, 24), log_written: word(&b, 23) })
    }
    fn put(&self, m: &mut impl Memory, index: usize, v: u32) -> Result<(), String> {
        if m.write(self.control() + 4 * index as u32, &v.to_be_bytes()) { Ok(()) } else { Err("Couldn't write into the game's memory.".into()) }
    }
    fn get(&self, m: &mut impl Memory, index: usize) -> Option<u32> { m.read(self.control() + 4 * index as u32, 4).map(|b| word(&b, 0)) }
    /// Hands new code to the running game, which swaps it in between two frames. Answers with the swap's number:
    /// it's done when [`Status::loaded`] reaches it.
    pub fn load(&mut self, m: &mut impl Memory, built: &Built) -> Result<u32, String> {
        if built.layout != self.layout { return Err("These mods were built for another place in memory.".into()); }
        let status = self.status(m).ok_or("The mod loader isn't running in the game.")?;
        if built.image.len() > IMAGE_SIZE as usize { return Err("The mods are too large.".into()); }
        let sum = built.image.iter().fold(0x811C_9DC5u32, |s, b| (s ^ *b as u32).wrapping_mul(0x0100_0193));
        if !m.write(self.layout.base + STAGE, &built.image) { return Err("Couldn't write into the game's memory.".into()); }
        let seq = self.get(m, LOAD_SEQ).ok_or("Couldn't read the game.")?.max(status.loaded).wrapping_add(1);
        self.put(m, 17, built.image.len() as u32)?;
        self.put(m, 18, sum)?;
        self.put(m, LOAD_SEQ, seq)?;
        self.knows(built);
        Ok(seq)
    }
    /// What a swap's result means.
    pub fn load_problem(result: u32) -> Option<&'static str> {
        match result { 0 => None, 1 => Some("The game didn't take the size of the mods."), 2 => Some("The mods arrived damaged."), 3 => Some("The mods were built for another version of the studio."), _ => Some("The mods failed while starting.") }
    }
    /// What has been logged since the last call.
    pub fn log(&mut self, m: &mut impl Memory) -> String {
        let Some(written) = self.status(m).map(|s| s.log_written) else { return String::new() };
        if written < self.log_read { self.log_read = 0; }
        let new = written - self.log_read;
        if new == 0 { return String::new(); }
        let Some(ring) = m.read(self.layout.base + LOG, LOG_SIZE as usize) else { return String::new() };
        let skip = new.saturating_sub(LOG_SIZE);
        let bytes: Vec<u8> = (self.log_read + skip..written).map(|i| ring[(i % LOG_SIZE) as usize]).collect();
        self.log_read = written;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        if skip > 0 { format!("(some lines were lost)\n{text}") } else { text }
    }
    /// Gives a command. It's done when [`Link::done`] answers for its number.
    pub fn command(&self, m: &mut impl Memory, command: Command) -> Result<u32, String> {
        self.status(m).ok_or("The mod loader isn't running in the game.")?;
        let (id, args): (u32, [u32; 4]) = match command {
            Command::Freeze(on) => (1, [on as u32, 0, 0, 0]),
            Command::Step(n) => (2, [n.max(1), 0, 0, 0]),
            Command::Slow(n) => (3, [n, 0, 0, 0]),
            Command::Place { racer, at } => (4, [racer, at[0].to_bits(), at[1].to_bits(), at[2].to_bits()]),
            Command::Item { racer, kind, count } => (5, [racer, kind, count, 0]),
            Command::Laps(n) => (6, [n, 0, 0, 0]),
            Command::PlaceAtCheckpoint { racer, checkpoint } => (7, [racer, checkpoint, 0, 0]),
            Command::Lap { racer, lap } => (8, [racer, lap, 0, 0]),
            Command::Effect { racer, effect } => (9, [racer, effect.number(), 0, 0]),
        };
        let seq = self.get(m, COMMAND_DONE).ok_or("Couldn't read the game.")?.wrapping_add(1);
        self.put(m, 5, id)?;
        for (i, a) in args.into_iter().enumerate() { self.put(m, 6 + i, a)?; }
        self.put(m, COMMAND_SEQ, seq)?;
        Ok(seq)
    }
    /// Whether a command has been carried out, and if it could be.
    pub fn done(&self, m: &mut impl Memory, seq: u32) -> Option<bool> {
        (self.get(m, COMMAND_DONE)? == seq).then(|| self.get(m, COMMAND_RESULT) == Some(0))
    }
    /// The bits a number of `tune!` has now.
    pub fn tune(&self, m: &mut impl Memory, t: &Tune) -> Option<u32> { m.read(t.at, 4).map(|b| word(&b, 0)) }
    /// Turns it. The mod sees it from the next frame on, and it stays when the code is swapped.
    pub fn turn(&self, m: &mut impl Memory, t: &Tune, bits: u32) -> Result<(), String> { if m.write(t.at, &bits.to_be_bytes()) { Ok(()) } else { Err("Couldn't write into the game's memory.".into()) } }
    /// The number of this name; `mod/NAME` when several mods have one.
    pub fn find_tune(&self, name: &str) -> Result<Tune, String> {
        let l: Vec<&Tune> = self.tunes.iter().filter(|t| t.name == name || format!("{}/{}", t.owner, t.name) == name).collect();
        match l[..] {
            [t] => Ok(t.clone()),
            [] => Err(format!("There's no tune! called {name}. There are: {}.", self.tunes.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", "))),
            _ => Err(format!("Several mods have a tune! called {name}: say {}.", l.iter().map(|t| format!("{}/{}", t.owner, t.name)).collect::<Vec<_>>().join(" or "))),
        }
    }
    /// What the mods show with `watch!` in this frame: name and value.
    pub fn watches(&self, m: &mut impl Memory) -> Vec<(String, String)> {
        let Some(b) = m.read(self.layout.base + WATCHES, WATCHES_SIZE) else { return vec![] };
        let n = (word(&b, 0) as usize).min(WATCHES_SIZE - 4);
        String::from_utf8_lossy(&b[4..4 + n]).lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.into(), b.into())).collect()
    }
    /// How long a mod may take in one call before it's stopped, in milliseconds (100 unless changed).
    pub fn set_budget(&self, m: &mut impl Memory, ms: u32) -> Result<(), String> { self.put(m, BUDGET as usize, ms) }
    /// The latest crash record, explained with the names and lines of `built`.
    pub fn crash(&self, m: &mut impl Memory, built: &Built) -> Option<Crash> {
        crash::read(&m.read(self.layout.base + CRASH, crash::SIZE)?, built)
    }
}
