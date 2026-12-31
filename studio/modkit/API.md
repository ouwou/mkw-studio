# Everything in `mkw`

Made from the sources by `cargo test -p mkw-modkit`; don't edit.

## mkw

- `macro_rules! log` – Writes a line to the studio's log, like `println!`.
- `macro_rules! text` – Writes into a short text on the stack, for [`draw::text`](crate::draw::text): `text!("lap {}", 2).as_str()`.
- `macro_rules! keep` – A struct that a mod keeps when its code is swapped while the game runs. Only plain values: it has to be `Copy`.
- `macro_rules! export` – Names the mod of this crate. `export!(Laps)` starts it fresh each time; `export!(Laps, keep)` keeps its

## mkw: the Mod trait (events)

- `trait Mod: Default + 'static` – A mod. Give it only the events it needs. They're looked for once a frame, after the game has moved everything.
- `fn load(&mut self)` – The mod's code has just been put into the game, maybe in the middle of a race.
- `fn unload(&mut self)` – Before the code is taken out or replaced: undo what would be left behind.
- `fn frame(&mut self)` – Every frame, in menus too.
- `fn race_start(&mut self)` – A race or battle has been loaded (or the mod was loaded into one).
- `fn go(&mut self)` – The start signal.
- `fn race_end(&mut self)` – The race was left.
- `fn lap(&mut self, _who: Racer, _lap: u32)` – A racer begins lap `lap` (2 and up).
- `fn checkpoint(&mut self, _who: Racer, _checkpoint: u32)`
- `fn finish(&mut self, _who: Racer)`
- `fn place_changed(&mut self, _who: Racer, _from: u32, _to: u32)`
- `fn item(&mut self, _who: Racer, _kind: u32, _count: u32)` – A racer got an item, or how many it has went up.
- `fn item_used(&mut self, _who: Racer, _kind: u32)` – A racer used or lost one of its items.
- `fn effect(&mut self, _which: Effect, _who: Racer, _from: Racer, _value: i32)` – One of a distribution's new items has an effect of a mod's own: its name there is `which`, it's meant for `who`, and
- `fn hit(&mut self, _who: Racer)` – A racer was just hit by an item or a thing on the track.
- `fn boost(&mut self, _who: Racer)` – A racer started boosting.
- `fn draw(&mut self)` – Draw on the screen with [`draw`](crate::draw). Every frame, after everything else.
- `struct Effect(pub u32)` – The name of an effect as the studio's page of new items has it. Capitals and spaces around it don't matter.
- `const fn named(name: &str) -> Self`
- `const fn is(self, name: &str) -> bool` – `if which.is("Black hole") { … }`
- `trait Keep: Copy + Default + 'static` – A value that survives a hot reload. Made with [`keep!`](crate::keep).
- `struct Watch`
- `const fn new() -> Self`
- `fn look(&mut self, mut tell: impl FnMut(Event))`

## mkw::race

- `fn active() -> bool` – Whether a race or a battle is loaded, from the countdown to leaving it.
- `fn frames() -> u32` – Frames since the race was loaded. The start signal is at frame 240.
- `fn time() -> f32` – Seconds since the start signal; below zero during the countdown.
- `fn started() -> bool` – Whether the start signal has been given.
- `fn laps() -> u32` – How many laps the race has.
- `fn course() -> u32` – The course's number: 0 to 31 are the courses, 32 to 41 the arenas.
- `fn engine_class() -> u32` – 0 is 50cc, 1 is 100cc, 2 is 150cc and mirror.
- `fn mode() -> u32` – The game's number for the kind of race (1 versus race, 2 time trial, 3 battle, ...).
- `fn set_laps(laps: u32)` – Sets how many laps the race has. Call from `race_start`.

## mkw::racer

- `enum Damage` – What can happen to a kart.
- `struct Racer(pub usize)` – One of the twelve places in a race.
- `fn all() -> impl Iterator<Item = Racer>` – The racers of the race that's going on.
- `fn get(index: usize) -> Option<Racer>` – Racer number `index`, if there is one.
- `fn player() -> Racer` – The first player.
- `fn index(self) -> usize`
- `fn info(self) -> Option<u32>` – The game's record of how this racer is doing.
- `fn pointers(self) -> Option<u32>` – The game's table of pointers to the parts of this kart.
- `fn movement(self) -> Option<u32>` – The part that moves it around (speed, boosts, turning).
- `fn status(self) -> Option<u32>` – The part that knows what it's doing (in the air, boosting, hit).
- `fn physics(self) -> Option<u32>` – Its place in the physics world.
- `fn position(self) -> Vec3`
- `fn set_position(self, to: Vec3)` – Moves it somewhere else, at once.
- `fn velocity(self) -> Vec3` – How far it moved in the last frame.
- `fn forward(self) -> Vec3` – The way it's driving.
- `fn speed(self) -> f32` – Speed along its own direction, in units a frame. About 80 is a kart at full speed in 150cc.
- `fn set_speed(self, v: f32)`
- `fn launch(self, up: f32)` – Pushes it upwards, as a ramp would.
- `fn lap(self) -> u32` – The lap it's on, starting at 1.
- `fn place(self) -> u32` – Its place, 1 to 12.
- `fn progress(self) -> f32` – How far through the race: 1.0 is the start of lap 1, 2.5 is halfway through lap 2.
- `fn checkpoint(self) -> u32` – The checkpoint it last passed.
- `fn finished(self) -> bool`
- `fn on_ground(self) -> bool`
- `fn boosting(self) -> bool`
- `fn drifting(self) -> bool`
- `fn wheelie(self) -> bool`
- `fn hit(self) -> bool` – Reeling from a hit.
- `fn human(self) -> bool` – Whether a person drives it on this console.
- `fn character(self) -> u32` – The game's number for who is driving.
- `fn vehicle(self) -> u32` – The game's number for the kart or bike.
- `fn item(self) -> Option<(u32, u32)>` – The item it holds (the game's number) and how many; nothing while empty-handed.
- `fn give(self, kind: u32, count: u32)` – Puts an item in its hand. See [`item`](crate::racer::item) for the numbers.
- `fn take(self)` – Takes its item away.
- `fn mushroom(self)` – The boost of a mushroom.
- `fn star(self)` – Makes it invincible and fast, as a star does.
- `fn mega(self)` – Makes it giant, as a mega mushroom does.
- `fn ink(self)` – Sprays ink on it, as a blooper does.
- `fn start_boost(self, frames: u32)` – The boost for holding the throttle at the right moment of the countdown, for `frames` frames.
- `fn damage(self, kind: Damage) -> bool` – Hurts it: spins it out, throws it, squashes it. False when the game wouldn't (a star, already hit, ...).
- `fn respawn(self)` – Has Lakitu pick it up and put it back on the track.
- `fn finish(self)` – Ends its race, as crossing the last line would, with the time the race has run.
- `fn top_speed(self) -> f32` – The speed its kart is built for, in units a frame; the game works its other speeds out from this.
- `fn set_top_speed(self, v: f32)` – Makes the kart faster or slower until the race ends.
- `fn gravity(self, scale: f32)` – Call every frame: how strongly it falls while in the air, 1 as usual, 0.3 floaty, 0 not at all.
- `fn ground(self) -> Option<crate::collision::Hit>` – The kind of ground under it, if there is any within reach. See [`collision`](crate::collision).
- `fn place_at_checkpoint(self, n: usize) -> bool` – Puts it on the road just past checkpoint `n`, facing along it and standing still, and has the game count it as
- `fn input(self) -> crate::input::Input` – What it is pressing.
- `const FIRST_NEW: u32`
- `const GREEN_SHELL: u32`
- `const RED_SHELL: u32`
- `const BANANA: u32`
- `const FAKE_ITEM_BOX: u32`
- `const MUSHROOM: u32`
- `const TRIPLE_MUSHROOM: u32`
- `const BOB_OMB: u32`
- `const BLUE_SHELL: u32`
- `const LIGHTNING: u32`
- `const STAR: u32`
- `const GOLDEN_MUSHROOM: u32`
- `const MEGA_MUSHROOM: u32`
- `const BLOOPER: u32`
- `const POW_BLOCK: u32`
- `const THUNDER_CLOUD: u32`
- `const BULLET_BILL: u32`
- `const TRIPLE_GREEN_SHELL: u32`
- `const TRIPLE_RED_SHELL: u32`
- `const TRIPLE_BANANA: u32`

## mkw::camera

- `fn look(from: Vec3, at: Vec3)` – Where the camera is and where it looks, for this frame.
- `fn widen(degrees: f32)` – Widens the view by this many degrees, for this frame.
- `fn position() -> Vec3` – Where the camera is now.
- `fn screen(at: Vec3) -> Option<(f32, f32, f32)>` – Where a place in the world is on the screen of [`draw`](crate::draw), and how large something 1 long is there. Nothing

## mkw::collision

- `struct Hit` – What was found: the kind of surface (0 road, 1 slippery road, 6 boost panel, 8 off-road of the course file's
- `const ALL: u32` – Every kind of surface.
- `const SOLID: u32` – The kinds a kart drives on or bumps into, without invisible triggers.
- `fn touch(at: Vec3, radius: f32, kinds: u32) -> Option<Hit>` – Whether a ball of `radius` at `at` touches a surface whose kind is in `kinds` (bit n for kind n).
- `fn below(from: Vec3, reach: f32) -> Option<Hit>` – The first surface under `from`, looking no further than `reach` down. [`Hit::at`] is the point on the ground.
- `fn blocked(a: Vec3, b: Vec3, step: f32) -> Option<Hit>` – Whether the straight way from `a` to `b` runs into something solid. Looks every `step` units.

## mkw::items

- `const GREEN_SHELL: u32`
- `const RED_SHELL: u32`
- `const BANANA: u32`
- `const MUSHROOM: u32`
- `const STAR: u32`
- `const BLUE_SHELL: u32`
- `const LIGHTNING: u32`
- `const FAKE_ITEM_BOX: u32`
- `const MEGA_MUSHROOM: u32`
- `const BOB_OMB: u32`
- `const BLOOPER: u32`
- `const POW_BLOCK: u32`
- `const GOLDEN_MUSHROOM: u32`
- `const BULLET_BILL: u32`
- `const THUNDER_CLOUD: u32`
- `struct Thing(pub u32)` – One thing on the track. Only good during the race it was found in.
- `fn position(self) -> Vec3`
- `fn set_position(self, to: Vec3)`
- `fn velocity(self) -> Vec3`
- `fn set_velocity(self, to: Vec3)`
- `fn count(kind: u32) -> u32` – How many of a kind are out, held and trailing ones included.
- `fn of(kind: u32) -> impl Iterator<Item = Thing>` – The things of a kind that are out.
- `fn spawn(kind: u32, racer: usize, at: Vec3) -> Option<Thing>` – Puts a new thing on the track at `at`, as if `racer` had let it go; bananas, bob-ombs and fake boxes are set on

## mkw::light

- `fn fog(color: Color, start: f32, end: f32)` – Fog of this colour, starting `start` away from the camera and complete at `end`.
- `fn tint(color: Color)` – Colours every light of the scene: white changes nothing, orange gives an evening.

## mkw::sound

- `fn play(id: u32)` – Plays a sound effect.
- `fn stop(id: u32, frames: u32)` – Stops it, fading over `frames` frames.
- `fn music(id: u32)` – Plays a piece of music in place of what's playing.
- `fn stop_music()` – Stops the music.
- `const BACK: u32`
- `const FINAL_LAP: u32`
- `const GOOD_FINISH: u32`
- `const STAR: u32`

## mkw::time

- `struct Timer` – Counts down. Call [`Timer::tick`] once a frame.
- `fn seconds(s: f32) -> Self`
- `fn tick(&mut self) -> bool` – True on the one frame it runs out.
- `fn running(self) -> bool`
- `fn left(self) -> f32`
- `enum Ease` – How a tween moves: evenly, starting and ending softly, or swinging there and back.
- `struct Tween` – Goes from 0 to 1 over a time.
- `fn seconds(s: f32) -> Self`
- `fn ease(mut self, e: Ease) -> Self`
- `fn looping(mut self) -> Self` – Starts over when done.
- `fn tick(&mut self) -> f32` – Moves on a frame and gives how far it is.
- `fn value(self) -> f32`
- `fn done(self) -> bool`
- `fn between(self, a: Vec3, b: Vec3) -> Vec3`

## mkw::track

- `fn file(name: &str) -> Option<&'static [u8]>` – A file of the track's archive, by its name in it ("course.kmp", "mymod/table.bin"). Only good during the race.
- `fn kmp() -> Option<Kmp>` – The track file, read.
- `struct Checkpoint` – A checkpoint: a line across the road from `left` to `right`, heights aside.
- `struct Point` – A place with a direction: a start or respawn point.
- `struct Row` – A row of the object list.
- `struct Kmp` – The parts of a track file.
- `fn section(self, name: &[u8; 4]) -> (&'static [u8], usize)` – The entries of the section called `name`, and how many there are.
- `fn checkpoints(self) -> impl Iterator<Item = Checkpoint>`
- `fn after(self, n: usize) -> usize` – The checkpoint that comes after number `n`; where the road forks, the first way.
- `fn starts(self) -> impl Iterator<Item = Point>`
- `fn respawns(self) -> impl Iterator<Item = Point>`
- `fn objects(self) -> impl Iterator<Item = Row>`
- `fn route(self, n: usize) -> impl Iterator<Item = Vec3>` – The points of route `n` (the paths objects and cameras follow).

## mkw::objects

- `struct Object(pub u32)` – An object of the race. Only good during the race it was found in: don't keep one across races.
- `fn all() -> impl Iterator<Item = Object>` – Every object of the race. Empty outside one.
- `fn of_kind(id: u32) -> impl Iterator<Item = Object>` – The objects of one kind, by their number in the track file (101 is an item box).
- `fn row(row: usize) -> Option<Object>` – The object of row `row` of the track file's object list: the one of that row's number standing closest to where
- `fn count() -> usize` – How many there are.
- `fn set_visible(self, on: bool)` – Shows or hides it. A hidden object can still be bumped into; see [`Object::set_solid`].
- `fn set_solid(self, on: bool)` – Whether karts and items can bump into it.
- `fn kind(self) -> u32` – Its number in the track file's object list.
- `fn position(self) -> Vec3`
- `fn set_position(self, to: Vec3)` – Moves it. Objects that follow a route of their own go back to it in the next frame.
- `fn scale(self) -> Vec3`
- `fn set_scale(self, to: Vec3)`
- `fn rotation(self) -> Vec3` – Turns around x, y and z, in radians.
- `fn set_rotation(self, to: Vec3)`

## mkw::draw

- `struct Color(pub u32)` – A colour as `0xRRGGBBAA`.
- `const WHITE: Color`
- `const BLACK: Color`
- `const RED: Color`
- `const GREEN: Color`
- `const BLUE: Color`
- `const YELLOW: Color`
- `const SHADE: Color`
- `const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color`
- `fn width() -> f32`
- `fn shape(p: [(f32, f32); 4], c: Color)` – Any four corners, going around.
- `fn rect(x: f32, y: f32, w: f32, h: f32, c: Color)`
- `fn line(a: (f32, f32), b: (f32, f32), thick: f32, c: Color)` – A line of the given thickness.
- `fn text_width(text: &str, size: f32) -> f32` – How wide `text` will be when written `size` high.
- `fn text(x: f32, y: f32, size: f32, c: Color, text: &str) -> f32` – Writes a line of text, `size` high, with a dark edge. Answers with where it ended.
- `fn picture(x: f32, y: f32, scale: f32, wide: usize, pixels: &[u32])` – A picture of your own: `pixels` are `0xRRGGBBAA`, row by row, `wide` to a row. Each pixel is drawn as a square

## mkw::input

- `enum Button` – The buttons that steer a kart, whatever the controller calls them.
- `struct Input` – One racer's controls in this frame.
- `fn held(self, b: Button) -> bool`
- `fn pressed(self, b: Button) -> bool` – Went down in this frame.
- `fn player() -> Input` – The first player's controls.

## mkw::rng

- `struct Rng(pub u32)` – A small random number generator.
- `fn new(seed: u32) -> Self`
- `fn next(&mut self) -> u32`
- `fn below(&mut self, n: u32) -> u32` – From 0 up to but not including `n`.
- `fn float(&mut self) -> f32` – From 0 to 1.
- `fn shared(salt: u32) -> u32` – A number that is the same for every player at this frame of this race. `salt` tells uses apart.

## mkw::math

- `struct Vec3` – A place or a direction. y is up. A kart is about 100 long.
- `const ZERO: Vec3`
- `const UP: Vec3`
- `const fn new(x: f32, y: f32, z: f32) -> Self`
- `const fn splat(v: f32) -> Self`
- `fn dot(self, o: Self) -> f32`
- `fn cross(self, o: Self) -> Self`
- `fn length(self) -> f32`
- `fn distance(self, o: Self) -> f32`
- `fn normalize(self) -> Self` – The same direction with length 1, or nothing moved for a zero vector.
- `fn lerp(self, o: Self, t: f32) -> Self`
- `fn is_finite(self) -> bool` – A number that isn't a number would spread through the game's physics.
- `const PI: f32`
- `fn abs(x: f32) -> f32`
- `fn sqrt(x: f32) -> f32`
- `fn floor(x: f32) -> f32`
- `fn sin(x: f32) -> f32` – Sine of an angle in radians, good to about 5 decimals.
- `fn cos(x: f32) -> f32`
- `fn atan2(y: f32, x: f32) -> f32` – The angle of the direction (x, y), in radians.

## mkw::mem

- `fn valid(at: u32, len: u32) -> bool` – Whether `len` bytes at `at` are ordinary memory of the console.
- `fn read<T: Plain>(at: u32) -> Option<T>` – A number at `at`, or nothing if that isn't a sensible address for it.
- `unsafe fn write<T: Plain>(at: u32, v: T) -> bool` – Puts a number at `at`. False if the address isn't sensible.
- `fn pointer(at: u32) -> Option<u32>` – The word at `at` if it is a pointer to memory, so chains of pointers can be followed with `?`.
- `fn chain(at: u32, offsets: &[u32]) -> Option<u32>` – Follows a chain of pointers: reads at `at`, adds the next offset, and so on.
- `trait Plain: Copy` – Types that any bytes make a value of.
- `macro_rules! plain`

## mkw::raw

- `fn by_region(american: u32, european: u32, japanese: u32) -> u32` – The address for the game that's running: `by_region(american, european, japanese)`.
- `fn region() -> char` – 'E', 'P' or 'J'.
- `fn read32(at: u32) -> u32` – Reads the word at an address. Panics, which ends only the mod, if it isn't an address.
- `unsafe fn write32(at: u32, v: u32)` – Writes a word.
- `unsafe fn patch(at: u32, instruction: u32)` – Changes one instruction of the game's code. Not undone by itself when the mod is swapped: prefer [`hook`].
- `unsafe fn function<F: Copy>(at: u32) -> F` – A function of the game: `let f: extern "C" fn(u32) -> u32 = raw::function(at);`
- `fn hook(at: u32, f: HookFn, user: u32) -> bool` – Calls `f` each time the game reaches the instruction at `at`, before it runs. The handler sees and may change
- `fn unhook(at: u32)` – Takes a hook out again.
