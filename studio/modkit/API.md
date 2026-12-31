# Everything in `mkw`

Made from the sources by `cargo test -p mkw-modkit`; don't edit. `use mkw::prelude::*;` brings nearly all of it into scope.

## The Mod trait: what a mod can react to and decide

- `trait Mod: Default + 'static` – A mod. Write only the functions it needs.
- `fn load(&mut self)` – The mod's code has just been put into the game, maybe in the middle of a race.
- `fn unload(&mut self)` – Before the code is taken out or replaced: undo what would be left behind.
- `fn frame(&mut self)` – Every frame, in menus and while paused too.
- `fn racing(&mut self)` – Every frame of the race itself: from the start signal on, and not while the game is paused.
- `fn draw(&mut self)` – Draw with [`draw`](crate::draw), every frame. In a race it lies over the world and under the game's own display and its pause menu.
- `fn overlay(&mut self)` – Draw over everything, also the game's own display and menus. Nothing here is hidden by what stands in the world.
- `fn race_start(&mut self)` – A race or battle has been loaded (or the mod was loaded into one).
- `fn go(&mut self)` – The start signal (or the mod was loaded into a race under way, right after `race_start`).
- `fn race_end(&mut self)` – The race was left.
- `fn lap(&mut self, who: Racer, lap: u32)` – A racer begins lap `lap` (2 and up).
- `fn checkpoint(&mut self, who: Racer, checkpoint: usize)` – A racer passed a checkpoint.
- `fn finish(&mut self, who: Racer)` – A racer crossed the line for the last time.
- `fn place_changed(&mut self, who: Racer, from: u32, to: u32)` – A racer is in another place now.
- `fn item(&mut self, who: Racer, item: Item, count: u32)` – A racer got an item, or how many it has went up.
- `fn item_used(&mut self, who: Racer, item: Item)` – A racer used or lost one of its items.
- `fn effect(&mut self, which: Effect, who: Racer, from: Racer, value: i32)` – One of a distribution's new items has an effect of a mod's own: its name there is `which`, it's meant for `who`, and `from` used the item. Called once for each racer it's meant for.
- `fn hit(&mut self, who: Racer, hit: Hit)` – A racer was just hit: by what, and by whose if it was someone's item.
- `fn boost(&mut self, who: Racer)` – A racer started boosting.
- `fn trick(&mut self, who: Racer)` – A racer started a trick.
- `fn land(&mut self, who: Racer, air: f32)` – A racer is back on the ground after so many seconds in the air. Short hops aren't told.
- `fn fall(&mut self, who: Racer)` – A racer fell off the track, and is about to be put back.
- `fn allow_hit(&mut self, who: Racer, hit: Hit) -> bool` – Someone is about to be hit. Answer `false` and it doesn't happen. Not asked about what this mod itself does with [`Racer::hurt`].
- `fn choose_item(&mut self, who: Racer, item: Item) -> Item` – A racer is about to get `item` in hand, from an item box for example. Answer with what it gets instead.
- `fn controls(&mut self, who: Racer, input: &mut Input)` – What a racer presses in this frame, before the kart follows it. Change it to steer for it: `input.x = -input.x`. Computer drivers are asked for too.
- `struct Hit` – How someone was hit.
- `Hit.how: Damage`
- `Hit.by: Option<Racer>` – Whose item it was, as far as the game says. Nothing for things of the track and for explosions.
- `struct Effect(pub u32)` – The name of an effect as the studio's page of new items has it. Capitals and spaces around it don't matter.
- `const fn Effect::named(name: &str) -> Self`
- `const fn Effect::is(self, name: &str) -> bool` – `if which.is("Black hole") { … }`
- `trait Keep: Copy + 'static` – Plain values that can be kept across a swap of the code and [saved](crate::save). Made with [`keep!`](crate::keep).

## Macros

- `log!` – Writes a line to the studio's log, like `println!`.
- `text!` – Words with values in them, for [`draw::text`](crate::draw::text) and [`draw::label`](crate::draw::label): `text!("lap {lap}")`.
- `watch!` – Shows values on the screen and in the studio for this frame, with what you wrote as their name: `watch!(me.speed(), self.score)`. Can be called from anywhere, also outside `draw`.
- `announce!` – Big words in the middle of the screen for two and a half seconds: `announce!("{who} is out!")`. Newer ones take the place of older ones. Can be called from anywhere, also outside `draw`.
- `keep!` – A struct whose values stay when the mod's code is swapped while the game runs, and that [`save`] can write down. Only plain values: it has to be `Copy`. Fields may have a value to start with: `keep! { struct Laps { seen: u32, power: f32 = 1.5 } }`.
- `tune!` – Numbers to turn while the game runs: the studio shows a slider for each, and what you set there works at once, without compiling. The name, its type, the value to start with, and how far it goes; read it with `.get()`.
- `sound!` – Any sound of the game by its name there: `sound!("SE_RC_LAP").play()`. The studio's sounds page lists them. A name there is none of doesn't compile.
- `picture!` – A picture of your own: `picture!("coin")` is `pictures/coin.png` in the mod's folder. The studio turns it into what the console draws when it builds the mod.
- `export!` – Names the mod of this crate: `export!(Laps);`. A type made with [`keep!`] keeps its values when the code is swapped; any other starts fresh then.

## race

- `enum Mode { GrandPrix, Versus, TimeTrial, Battle, Mission, Online, OnlineBattle, Other }` – What kind of race it is.
- `enum Class { Cc50, Cc100, Cc150 }` – How fast the karts are.
- `fn active() -> bool` – Whether a race or a battle is loaded, from the countdown to leaving it.
- `fn started() -> bool` – Whether the start signal has been given.
- `fn paused() -> bool` – Whether the game is paused.
- `fn frames() -> u32` – Frames since the race was loaded. The start signal is at frame 240.
- `fn time() -> f32` – Seconds since the start signal; below zero during the countdown.
- `fn laps() -> u32` – How many laps the race has.
- `fn set_laps(laps: u32)` – Sets how many laps the race has. Call from `race_start`.
- `fn course() -> Course` – The course or arena. A track of your own has the number of the course it stands in for.
- `fn class() -> Class`
- `fn mirrored() -> bool` – Whether left and right are swapped.
- `fn mode() -> Mode`

## racer: the karts and bikes

- `enum Damage { Banana = 0, Goomba = 1, /* A shell or a fake item box. */ Shell = 2, Star = 3, Chomp = 4, Car = 5, Bullet = 6, Explosion = 7, Cataquack = 8, Fire = 9, /* Lightning. */ Shock = 10, Pow = 11, Thwomp = 12, Mega = 13, CarSquash = 14, Zapper = 15, SquashRespawn = 16, ThunderCloud = 17 }` – What can happen to a kart.
- `enum Power { Mushroom, Star, Mega, /* Flying as a Bullet Bill. */ Bullet, /* Small, as after lightning. */ Small, Ink, /* The boost for a good start. */ StartBoost }` – What a kart can be under for a while: [`Racer::start`], [`Racer::has`], [`Racer::left`], [`Racer::stop`].
- `fn Racer::index(self) -> usize`
- `fn Racer::human(self) -> bool` – Whether a person drives it on this console.
- `fn Racer::character(self) -> Character`
- `fn Racer::vehicle(self) -> Vehicle`
- `fn Racer::is_bike(self) -> bool`
- `fn Racer::team(self) -> Option<u32>` – 0 red, 1 blue; nothing when there are no teams.
- `fn Racer::position(self) -> Vec3`
- `fn Racer::set_position(self, to: Vec3)` – Moves it somewhere else at once, going on as before. See [`Racer::teleport`] to put it down standing still.
- `fn Racer::teleport(self, to: Vec3, way: Vec3)` – Puts it down somewhere, facing along `way` and standing still.
- `fn Racer::velocity(self) -> Vec3` – How far it moved in the last frame.
- `fn Racer::push(self, by: Vec3)` – Pushes it: added to its movement, in units a frame. The push wears off, and gravity works against it.
- `fn Racer::launch(self, up: f32)` – Throws it upwards, as a ramp would.
- `fn Racer::forward(self) -> Vec3` – The way it's driving, 1 long.
- `fn Racer::right(self) -> Vec3` – To its right, 1 long.
- `fn Racer::up(self) -> Vec3` – Away from the ground it's on, 1 long.
- `fn Racer::speed(self) -> f32` – Speed along its own direction, in units a frame. About 80 is a kart at full speed in 150cc.
- `fn Racer::set_speed(self, v: f32)`
- `fn Racer::top_speed(self) -> f32` – The speed its kart is built for, in units a frame; the game works its other speeds out from this.
- `fn Racer::set_top_speed(self, v: f32)` – Makes the kart faster or slower until the race ends.
- `fn Racer::gravity(self, scale: f32)` – For this frame: how strongly it falls while in the air, 1 as usual, 0.3 floaty, 0 not at all.
- `fn Racer::ground(self) -> Option<Contact>` – What it stands on or what is within reach below it.
- `fn Racer::is_on(self, surface: Surface) -> bool` – Whether it's on ground of this kind.
- `fn Racer::on_ground(self) -> bool`
- `fn Racer::air_time(self) -> f32` – Seconds since it left the ground; 0 on it.
- `fn Racer::boosting(self) -> bool`
- `fn Racer::drifting(self) -> bool`
- `fn Racer::in_wheelie(self) -> bool`
- `fn Racer::in_trick(self) -> bool`
- `fn Racer::in_cannon(self) -> bool`
- `fn Racer::reeling(self) -> bool` – Reeling from a hit.
- `fn Racer::fallen(self) -> bool` – Off the track, waiting to be put back.
- `fn Racer::input(self) -> Input` – What it is pressing.
- `fn Racer::start(self, p: Power)` – Gives it a power, for as long as the game's own item would.
- `fn Racer::start_for(self, p: Power, seconds: f32)` – Gives it a power for so many seconds. A Bullet Bill flies as long as it always does.
- `fn Racer::has(self, p: Power) -> bool`
- `fn Racer::left(self, p: Power) -> f32` – Seconds until a power ends. 0 for a Bullet Bill, whose end depends on the road.
- `fn Racer::stop(self, p: Power)` – Ends a power now, the way it always ends. A Bullet Bill can't be stopped.
- `fn Racer::hurt(self, how: Damage) -> bool` – Hurts it: spins it out, throws it, squashes it. False when the game wouldn't (a star, already hit, ...).
- `fn Racer::hurt_by(self, how: Damage, by: Racer) -> bool` – The same as someone's doing, who is told as [`Hit::by`](crate::Hit).
- `fn Racer::respawn(self)` – Has Lakitu pick it up and put it back on the track.
- `fn Racer::resize(self, scale: f32)` – For this frame: how large it is, 1 as usual. How it drives stays the same.
- `fn Racer::item(self) -> Option<(Item, u32)>` – The item it holds and how many; nothing while empty-handed.
- `fn Racer::give(self, item: Item, count: u32)` – Puts an item in its hand.
- `fn Racer::take(self)` – Takes its item away.
- `fn Racer::drawing_item(self) -> bool` – Whether the items are spinning for it after an item box.
- `fn Racer::lap(self) -> u32` – The lap it's on, starting at 1.
- `fn Racer::set_lap(self, lap: u32)` – Makes the game count this lap as the one it's on.
- `fn Racer::place(self) -> u32` – Its place, 1 to 12.
- `fn Racer::ahead(self) -> Option<Racer>` – Who is one place ahead of it.
- `fn Racer::behind(self) -> Option<Racer>` – Who is one place behind it.
- `fn Racer::progress(self) -> f32` – How far through the race: 1.0 is the start of lap 1, 2.5 is halfway through lap 2.
- `fn Racer::checkpoint(self) -> usize` – The checkpoint it last passed.
- `fn Racer::wrong_way(self) -> bool` – Driving against the race.
- `fn Racer::finished(self) -> bool`
- `fn Racer::score(self) -> u32` – Its points in a battle.
- `fn Racer::set_score(self, points: u32)`
- `fn Racer::finish(self)` – Ends its race, as crossing the last line would, with the time the race has run.
- `fn Racer::road_ahead(self, distance: f32) -> Option<track::Point>` – A place on the road so many units ahead of it, along the checkpoints.
- `fn Racer::place_at_checkpoint(self, n: usize) -> bool` – Puts it on the road just past checkpoint `n`, facing along it and standing still, and has the game count it as having got there: checkpoint, lap, progress and respawn point. False outside a race or for a number the track doesn't have.
- `fn Racer::info(self) -> Option<u32>` – The game's record of how this racer is doing.
- `fn Racer::pointers(self) -> Option<u32>` – The game's table of pointers to the parts of this kart.
- `fn Racer::movement(self) -> Option<u32>` – The part that moves it around (speed, boosts, turning).
- `fn Racer::status(self) -> Option<u32>` – The part that knows what it's doing (in the air, boosting, hit).
- `fn Racer::physics(self) -> Option<u32>` – Its place in the physics world.

## items on the track

- `const Item::NONE: Item` – Empty hands.
- `const fn Item::new(index: u32) -> Item` – The first of a distribution's own new items is 0.
- `struct Thing(pub u32)` – One item on the track. Only good during the race it was found in.
- `fn Thing::item(self) -> Item`
- `fn Thing::owner(self) -> Option<Racer>` – Who used it.
- `fn Thing::position(self) -> Vec3`
- `fn Thing::set_position(self, to: Vec3)`
- `fn Thing::velocity(self) -> Vec3` – How far it moves in a frame.
- `fn Thing::set_velocity(self, to: Vec3)`
- `fn Thing::gone(self) -> bool` – Whether it has been used up or broken, or is just vanishing.
- `fn Thing::remove(self)` – Takes it off the track; it vanishes the way it does when there are too many.
- `fn count(item: Item) -> u32` – How many of a kind are out, held and trailing ones included.
- `fn of(item: Item) -> impl Iterator<Item = Thing>` – The ones of a kind that are out, held and trailing ones included.
- `fn all() -> impl Iterator<Item = Thing>` – Every item that's out.
- `fn spawn(item: Item, owner: Racer, at: Vec3) -> Option<Thing>` – Puts an item on the track at `at`, as if `owner` had let it go; bananas, bob-ombs and fake boxes are set on the ground under `at`. Nothing when there are too many already.

## objects of the track

- `struct Object(pub u32)` – An object of the race. Only good during the race it was found in: don't keep one across races.
- `fn all() -> impl Iterator<Item = Object>` – Every object of the race. Empty outside one.
- `fn of(kind: Kind) -> impl Iterator<Item = Object>` – The objects of one kind: `objects::of(Kind::ITEM_BOX)`.
- `fn row(row: usize) -> Option<Object>` – The object of row `row` of the track file's object list: the one of that row's kind standing closest to where the row puts it. Look it up in `race_start`, before it has moved.
- `fn nearest(at: Vec3) -> Option<(Object, f32)>` – The closest object to a place, and how far away.
- `fn count() -> usize` – How many there are.
- `fn Object::set_visible(self, on: bool)` – Shows or hides it. A hidden object can still be bumped into; see [`Object::set_solid`].
- `fn Object::set_solid(self, on: bool)` – Whether karts and items can bump into it.
- `fn Object::set_there(self, on: bool)` – Both at once: there, or gone for now.
- `fn Object::kind(self) -> Kind`
- `fn Object::position(self) -> Vec3`
- `fn Object::set_position(self, to: Vec3)` – Moves it. Objects that follow a route of their own go back to it in the next frame.
- `fn Object::scale(self) -> Vec3`
- `fn Object::set_scale(self, to: Vec3)`
- `fn Object::rotation(self) -> Vec3` – Turns around x, y and z.
- `fn Object::set_rotation(self, to: Vec3)`

## track: the way around it, and its files

- `fn file(name: &str) -> Option<&'static [u8]>` – A file of the track's archive, by its name in it ("course.kmp", "mymod/table.bin"). Only good during the race.
- `fn section(name: &[u8; 4]) -> (&'static [u8], usize)` – A section of the track file (KMP) as it is: its entries, and how many there are.
- `struct Point { pub position: Vec3, /* Turns around x, y and z. */ pub rotation: Vec3 }` – A place with a direction.
- `fn Point::direction(self) -> Vec3` – The way it faces on level ground, 1 long.
- `struct Checkpoint { pub left: Vec3, pub right: Vec3, /* Which respawn point belongs to it. */ pub respawn: usize, /* Its number among the ones that can't be left out for a lap to count; 0 is the lap line. */ pub key: Option<u8>, last: bool }` – A checkpoint: a line across the road from `left` to `right`. It has no height.
- `fn Checkpoint::middle(self) -> Vec3`
- `fn checkpoints() -> impl Iterator<Item = Checkpoint>`
- `fn after(n: usize) -> usize` – The checkpoint that comes after number `n`; where the road forks, the first way.
- `fn road(n: usize, part: f32) -> Option<Point>` – A place on the road: `part` of the way from checkpoint `n` to the next, facing along it. 0 is at the checkpoint.
- `fn ahead(from: Vec3, n: usize, mut distance: f32) -> Option<Point>` – A place on the road so many units on from `from`, which lies after checkpoint `n`.
- `fn starts() -> impl Iterator<Item = Point>` – Where the karts stand at the start.
- `fn respawns() -> impl Iterator<Item = Point>` – Where Lakitu puts karts back.
- `fn cannons() -> impl Iterator<Item = Point>` – Where the cannons shoot to.
- `fn driver_points() -> impl Iterator<Item = Vec3>` – The points computer drivers follow.
- `fn item_points() -> impl Iterator<Item = Vec3>` – The points red shells and Bullet Bills follow.
- `struct Row { pub kind: Kind, pub position: Vec3, pub rotation: Vec3, pub scale: Vec3, pub route: Option<usize>, pub settings: [u16; 8], pub presence: u16 }` – Something the track file places on the track. The thing itself, once it's there, is an [`Object`](crate::objects::Object).
- `fn objects() -> impl Iterator<Item = Row>`
- `fn route(n: usize) -> impl Iterator<Item = Vec3>` – The points of route `n` (the paths objects and cameras follow).
- `struct Area { pub round: bool, /* What it does, as the studio numbers it. */ pub kind: u8, pub position: Vec3, pub rotation: Vec3, pub scale: Vec3, pub settings: [u16; 2] }` – A part of the room of the track that does something: a box or a round pillar.
- `fn Area::contains(self, at: Vec3) -> bool` – Whether a place is inside.
- `fn areas() -> impl Iterator<Item = Area>`

## ground: what is solid

- `struct Contact` – Where something touches the track, and what it touches there.
- `Contact.surface: Surface`
- `Contact.at: Vec3` – For [`below`] the point on the ground; for the others where the ball or the line got to.
- `Contact.normal: Vec3` – Away from the surface, 1 long: straight up on level ground.
- `struct Surfaces(pub u32)` – Kinds of surface to look for.
- `const Surfaces::ALL: Surfaces`
- `const Surfaces::SOLID: Surfaces` – What a kart drives on or bumps into, without invisible triggers.
- `const fn Surfaces::only(s: Surface) -> Surfaces` – Only this one, or together with more: `Surfaces::only(Surface::ICE).and(Surface::ROAD)`.
- `const fn Surfaces::and(self, s: Surface) -> Surfaces`
- `const fn Surfaces::without(self, s: Surface) -> Surfaces`
- `fn touch(at: Vec3, radius: f32, surfaces: Surfaces) -> Option<Contact>` – Whether a ball of `radius` at `at` touches one of `surfaces`.
- `fn below(from: Vec3, reach: f32) -> Option<Contact>` – The first solid surface under `from`, looking no further than `reach` down.
- `fn between(a: Vec3, b: Vec3) -> Option<Contact>` – The first solid thing on the straight way from `a` to `b`. Finds what is thicker than about 40; long ways take time, so not many of them in one frame.
- `fn clear(a: Vec3, b: Vec3) -> bool` – Whether nothing solid is between two places: can one see the other?

## draw: words, pictures, shapes, things in the world

- `struct Color(pub u32)` – A colour as `0xRRGGBBAA`; AA is how solid it is.
- `const Color::WHITE: Color`
- `const Color::BLACK: Color`
- `const Color::GREY: Color`
- `const Color::RED: Color`
- `const Color::ORANGE: Color`
- `const Color::YELLOW: Color`
- `const Color::GREEN: Color`
- `const Color::CYAN: Color`
- `const Color::BLUE: Color`
- `const Color::PURPLE: Color`
- `const Color::PINK: Color`
- `const Color::SHADE: Color` – A see-through black, to put words on.
- `const Color::CLEAR: Color`
- `const fn Color::rgb(r: u8, g: u8, b: u8) -> Color`
- `const fn Color::rgba(r: u8, g: u8, b: u8, a: u8) -> Color`
- `fn Color::hue(h: f32) -> Color` – Around the rainbow: 0 red, a third green, two thirds blue, 1 red again.
- `fn Color::alpha(self) -> f32` – How solid it is, from 0 to 1.
- `fn Color::fade(self, by: f32) -> Color` – The same colour, more or less solid: 0.5 is half as solid as it was.
- `fn width() -> f32` – How wide the screen is: 854 or 640.
- `struct Picture` – A picture ready to draw. [`picture!`](crate::picture) makes one from a PNG file.
- `fn Picture::new(wide: u32, high: u32, dot: impl FnMut(u32, u32) -> Color) -> Picture` – A picture made while the game runs: `dot` is asked for the colour of every one of its dots. Best done once, in `load`; asking for the same picture again gives the one there is. One that moves is painted over with [`Picture::redraw`].
- `fn Picture::redraw(self, dot: impl FnMut(u32, u32) -> Color)` – Paints a picture made with [`Picture::new`] over, for one that moves. Pictures from files stay as they are.
- `fn Picture::width(self) -> f32`
- `fn Picture::height(self) -> f32`
- `fn shape<P: Into<Vec2> + Copy>(corners: &[P], c: Color)` – Any shape whose edge never bends inwards, corner after corner. At least three.
- `fn rect(x: f32, y: f32, w: f32, h: f32, c: Color)`
- `fn gradient(x: f32, y: f32, w: f32, h: f32, top: Color, bottom: Color)` – A rectangle that goes from one colour at the top to another at the bottom.
- `fn panel(x: f32, y: f32, w: f32, h: f32, round: f32, c: Color)` – A rectangle with round corners.
- `fn frame(x: f32, y: f32, w: f32, h: f32, thick: f32, c: Color)` – Only the edge of a rectangle.
- `fn bar(x: f32, y: f32, w: f32, h: f32, full: f32, c: Color)` – A bar that is full at 1 and empty at 0.
- `fn line(a: impl Into<Vec2>, b: impl Into<Vec2>, thick: f32, c: Color)` – A line of the given thickness.
- `fn circle(at: impl Into<Vec2>, radius: f32, c: Color)` – A filled circle.
- `fn pie(at: impl Into<Vec2>, radius: f32, full: f32, c: Color)` – The part `full` of a circle, clockwise from the top: 0.25 is a quarter.
- `fn ring(at: impl Into<Vec2>, radius: f32, thick: f32, full: f32, c: Color)` – The part `full` of a ring, clockwise from the top; `radius` is its outer edge.
- `struct Text` – Words about to be drawn: at the end of the line that made them, or when this is dropped.
- `fn text(x: f32, y: f32, what: impl Display) -> Text` – Words with their top left corner at `x`, `y`: `"Hello"`, a number, or [`text!`](crate::text)`("lap {lap}")`. A `\n` begins a new line.
- `fn label(at: Vec3, what: impl Display) -> Text` – Words at a place in the world, always the same size and readable through everything. In split screen everyone sees them.
- `fn Text::size(mut self, size: f32) -> Self` – How large the letters are; 20 if not said.
- `fn Text::color(mut self, c: Color) -> Self`
- `fn Text::center(mut self) -> Self` – `x` is the middle instead of the left end.
- `fn Text::right(mut self) -> Self` – `x` is the right end.
- `fn Text::middle(mut self) -> Self` – `y` is the middle instead of the top.
- `fn Text::plain(mut self) -> Self` – Without the dark edge.
- `fn Text::covered(mut self) -> Self` – Hidden by what is in front of it, for a [`label`].
- `fn Text::width(&self) -> f32` – How wide it will be.
- `fn Text::height(&self) -> f32`
- `struct Shown` – A picture about to be drawn: at the end of the line that made it, or when this is dropped.
- `fn picture(x: f32, y: f32, p: Picture) -> Shown` – A picture with its top left corner at `x`, `y`, as large as it is.
- `fn sprite(at: Vec3, high: f32, p: Picture) -> Shown` – A picture standing in the world, `high` units high, with its middle at `at`, turned to whoever looks. What is in front hides it.
- `fn Shown::size(mut self, w: f32, h: f32) -> Self`
- `fn Shown::scale(mut self, by: f32) -> Self` – So many times as large.
- `fn Shown::squeeze(mut self, by: f32) -> Self` – Narrower, down to 0; below zero from behind. With the cosine of an angle that goes up, it spins like a coin.
- `fn Shown::center(mut self) -> Self` – `x`, `y` is the middle.
- `fn Shown::color(mut self, c: Color) -> Self` – Coloured: white changes nothing, `Color::WHITE.fade(0.5)` makes it half see-through.
- `fn Shown::turn(mut self, angle: f32) -> Self` – Turned clockwise around its middle.
- `fn Shown::part(mut self, x: f32, y: f32, w: f32, h: f32) -> Self` – Only a part of it, for several pictures in one file: from the left and the top, how wide and high, each from 0 to 1.
- `fn Shown::on_top(mut self) -> Self` – Seen through everything, for a [`sprite`].
- `fn surface(corners: &[Vec3], c: Color)` – A flat shape in the world, corner after corner, seen from both sides. What is in front hides it.
- `fn path(points: &[Vec3], thick: f32, c: Color)` – A line from place to place in the world, `thick` units thick.
- `fn circle_on_ground(at: Vec3, radius: f32, thick: f32, c: Color)` – A ring lying in the world around `at`; `radius` is its outer edge.
- `fn beam(at: Vec3, wide: f32, high: f32, c: Color)` – A beam of light standing at a place in the world, fading out upwards, to mark it from afar.

## camera

- `fn look(from: Vec3, at: Vec3)` – For this frame: where player 1 looks from, and at what.
- `fn widen(angle: f32)` – For this frame: widens player 1's view by so many radians.
- `fn shake(units: f32)` – For this frame: shakes player 1's view, up to so many units; 20 is a good knock.
- `fn Racer::look(self, from: Vec3, at: Vec3)` – For this frame: where this player looks from, and at what.
- `fn Racer::widen_view(self, angle: f32)` – For this frame: widens this player's view by so many radians.
- `fn Racer::shake_view(self, units: f32)` – For this frame: shakes this player's view, up to so many units.
- `fn position() -> Vec3` – Where player 1's camera is now.
- `fn direction() -> Vec3` – The way it looks, 1 long.
- `struct Spot { pub x: f32, pub y: f32, /* How large something 1 unit long is there. */ pub scale: f32 }` – Where a place in the world is on the screen.
- `fn screen(at: Vec3) -> Option<Spot>` – Where a place in the world is on the screen of [`draw`](crate::draw), as player 1 sees it. Nothing when it's behind the camera.
- `struct View { pub number: u32, pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub matrix: [f32; 12], pub angle: f32, pub near: f32, pub far: f32, /* For a picture whose sides aren't those of its part of the screen. */ pub stretch: f32, from: Vec3 }` – What one player sees: a part of the screen, and the way the world gets there.
- `fn each_view(f: impl FnMut(&View))` – Calls `f` for the picture of each player who shares the screen: one, two, three or four.
- `fn View::position(&self) -> Vec3`
- `fn View::right(&self) -> Vec3`
- `fn View::up(&self) -> Vec3`
- `fn View::spot(&self, at: Vec3) -> Option<Spot>`

## light

- `fn fog(color: Color, start: f32, end: f32)` – For this frame: fog of this colour, starting `start` away from the camera and complete at `end`.
- `fn tint(color: Color)` – For this frame: colours every light of the scene. White changes nothing, orange gives an evening.

## sound

- `const fn Sound::named(name: &str) -> Option<Sound>` – Any sound by its name inside the game, like `SE_RC_LAP`; the studio's sounds page lists them. Nothing if there's none of that name. In code write [`sound!`](crate::sound!) instead, which notices a wrong name while compiling.
- `fn Sound::play(self)`
- `fn Sound::stop(self, fade: f32)` – Stops it, fading away over so many seconds.
- `fn Song::of(course: Course, fast: bool) -> Song` – The song of a course or arena; `fast` is how it sounds on the last lap.
- `fn play(sound: Sound)` – Plays a sound effect.
- `fn music(song: Song)` – Plays a song in place of what's playing: `sound::music(Song::of(Course::RAINBOW_ROAD, false))`.
- `fn stop_music()` – Stops the music.

## input

- `enum Button { Accelerate = 1, Brake = 2, Item = 4, Drift = 8, LookBack = 0x20 }` – The buttons that steer a kart, whatever the controller calls them.
- `enum Flick { #[default] None = 0, Up = 1, Down = 2, Left = 3, Right = 4 }` – A flick of a remote or a press of the cross, for tricks and wheelies.
- `struct Input` – One racer's controls in this frame.
- `Input.x: f32` – Sideways, -1 left to 1 right.
- `Input.y: f32` – -1 towards the player to 1 away from them.
- `Input.flick: Flick`
- `fn Input::held(self, b: Button) -> bool`
- `fn Input::pressed(self, b: Button) -> bool` – Went down in this frame.
- `fn Input::released(self, b: Button) -> bool` – Went up in this frame.
- `fn Input::set(&mut self, b: Button, down: bool)` – Holds a button down or lets go of it. For [`Mod::controls`](crate::Mod::controls).
- `fn Input::clear(&mut self)` – Lets go of everything.

## time

- `fn now() -> f32` – Seconds since the game started, without pauses.
- `struct Timer` – Runs out after a while, once or again and again.
- `fn Timer::seconds(s: f32) -> Self` – Rings once, so many seconds from now.
- `fn Timer::every(s: f32) -> Self` – Rings every so many seconds, the first time after that long.
- `fn Timer::rings(&mut self) -> bool` – True once each time it runs out. A timer that was never set doesn't ring.
- `fn Timer::running(self) -> bool` – Set and not run out yet.
- `fn Timer::left(self) -> f32` – Seconds until it rings.
- `fn Timer::stop(&mut self)`
- `enum Ease { #[default] Linear, Smooth, In, Out, Over, Bounce, Swing }` – How a [`Tween`] moves: evenly, starting and ending softly, only starting or ending softly, a little too far and back, falling and bouncing, or swinging there and back.
- `fn Ease::at(self, t: f32) -> f32` – Where the movement is at `t`, both from 0 to 1.
- `struct Tween` – Goes from 0 to 1 over a time that starts when it's made: `Tween::seconds(4.).ease(Ease::Swing).looping()`.
- `fn Tween::seconds(s: f32) -> Self`
- `fn Tween::ease(mut self, e: Ease) -> Self`
- `fn Tween::looping(mut self) -> Self` – Starts over when done.
- `fn Tween::value(self) -> f32` – How far it is now. One that was never set is done.
- `fn Tween::done(self) -> bool`
- `fn Tween::between<T: Lerp>(self, a: T, b: T) -> T` – Between two numbers, places or colours: `tween.between(from, to)`.

## task: things that take their time

- `struct Handle` – A task that was begun. Dropping this doesn't end it.
- `fn Handle::stop(self)` – Ends it where it is.
- `fn run(work: impl Future<Output = ()> + 'static) -> Handle` – Begins a task: `task::run(async move { … })`. Its first part runs in this frame, after the mod's own functions.
- `fn after(seconds: f32, f: impl FnOnce() + 'static) -> Handle` – Does something so many seconds from now.
- `fn every<R: Again>(seconds: f32, mut f: impl FnMut() -> R + 'static) -> Handle` – Does something every so many seconds, the first time after that long, until it answers `false`.
- `trait Again` – What [`every`] may be given back: nothing to go on for good, or whether to go on.

## tune: numbers to turn while the game runs

- `trait Tunable: Copy + 'static` – Types a slider or a switch can be made for: `f32`, `u32`, `i32`, `bool`, `Color`, `Item` and `Sound`.
- `fn Tune::get(&self) -> T` – What it is now.

## save

- `fn load<T: Keep>(what: &str) -> Option<T>` – What was stored under a name; nothing if there never was anything, or it had other fields then.
- `fn store<T: Keep>(what: &str, v: &T)` – Stores something under a name. What was there before is gone.
- `fn forget(what: &str)` – Forgets what was stored under a name.

## rng: chance

- `struct Rng` – A small random number generator. `Rng::default()` gives the same numbers every time; `Rng::new(rng::shared(1))` others in every race.
- `fn Rng::new(seed: u32) -> Self`
- `fn Rng::next(&mut self) -> u32`
- `fn Rng::below(&mut self, n: u32) -> u32` – From 0 up to but not including `n`.
- `fn Rng::float(&mut self) -> f32` – From 0 to 1.
- `fn Rng::between(&mut self, a: f32, b: f32) -> f32` – From `a` to `b`.
- `fn Rng::chance(&mut self, p: f32) -> bool` – True so often: 0.25 is one time in four.
- `fn Rng::pick<'a, T>(&mut self, list: &'a [T]) -> Option<&'a T>` – One of a list. Nothing only if the list is empty.
- `fn Rng::shuffle<T>(&mut self, list: &mut [T])`
- `fn shared(salt: u32) -> u32` – A number that is the same for every player at this frame of this race. `salt` tells uses apart.

## math

- `struct Vec3 { pub x: f32, pub y: f32, pub z: f32 }` – A place or a direction. y is up. A kart is about 100 long.
- `struct Vec2 { pub x: f32, pub y: f32 }` – A place on the screen.
- `const fn vec3(x: f32, y: f32, z: f32) -> Vec3`
- `const fn vec2(x: f32, y: f32) -> Vec2`
- `const Vec3::ZERO: Vec3`
- `const Vec3::UP: Vec3`
- `const fn Vec3::new(x: f32, y: f32, z: f32) -> Self`
- `const fn Vec3::splat(v: f32) -> Self`
- `fn Vec3::facing(angle: f32) -> Self` – The level direction of an angle around y: 0 is along z.
- `fn Vec3::angle(self) -> f32` – The angle around y this direction has, as [`Vec3::facing`] takes it.
- `fn Vec3::dot(self, o: Self) -> f32`
- `fn Vec3::cross(self, o: Self) -> Self`
- `fn Vec3::length(self) -> f32`
- `fn Vec3::distance(self, o: Self) -> f32`
- `fn Vec3::normalize(self) -> Self` – The same direction with length 1; a zero vector stays one.
- `fn Vec3::at_most(self, length: f32) -> Self` – No longer than this.
- `fn Vec3::flat(self) -> Self` – Without its height.
- `fn Vec3::with_y(self, y: f32) -> Self` – The same with another height.
- `fn Vec3::rotate(self, axis: Self, angle: f32) -> Self` – Turned around `axis`, which is 1 long.
- `fn Vec3::approach(self, to: Self, step: f32) -> Self` – Moves towards `to`, `step` at most.
- `fn Vec3::is_finite(self) -> bool` – Whether it holds only real numbers. Anything else would spread through the game's physics.
- `const Vec2::ZERO: Vec2`
- `const fn Vec2::new(x: f32, y: f32) -> Self`
- `fn Vec2::facing(angle: f32) -> Self` – The direction of an angle: 0 is to the right, a quarter turn is down.
- `fn Vec2::angle(self) -> f32`
- `fn Vec2::length(self) -> f32`
- `fn Vec2::distance(self, o: Self) -> f32`
- `fn Vec2::normalize(self) -> Self`
- `trait Float: Copy` – What `f32` can do in ordinary Rust, and a few things more.
- `fn Float::sin(self) -> f32`
- `fn Float::cos(self) -> f32`
- `fn Float::sqrt(self) -> f32`
- `fn Float::floor(self) -> f32`
- `fn Float::ceil(self) -> f32`
- `fn Float::round(self) -> f32` – To the nearest whole number.
- `fn Float::fract(self) -> f32` – What is left after the whole number below it.
- `fn Float::trunc(self) -> f32` – Without what is behind the point.
- `fn Float::powi(self, n: i32) -> f32`
- `fn Float::powf(self, n: f32) -> f32`
- `fn Float::exp(self) -> f32`
- `fn Float::ln(self) -> f32`
- `fn Float::tan(self) -> f32`
- `fn Float::asin(self) -> f32`
- `fn Float::acos(self) -> f32`
- `fn Float::atan(self) -> f32`
- `fn Float::atan2(self, x: f32) -> f32` – The angle of the direction (x, self).
- `fn Float::sin_cos(self) -> (f32, f32)`
- `fn Float::hypot(self, other: f32) -> f32`
- `fn Float::rem_euclid(self, by: f32) -> f32` – What is left of it after taking away `by` as often as it goes, never below zero: for going round and round.
- `fn Float::approach(self, to: f32, step: f32) -> f32` – Moves towards `to`, `step` at most.
- `fn Float::wrap_angle(self) -> f32` – An angle between half a turn left and half a turn right.
- `const PI: f32`
- `fn sqrt(x: f32) -> f32`
- `fn sin(x: f32) -> f32` – Good to about 5 decimals.
- `fn cos(x: f32) -> f32`
- `fn atan2(y: f32, x: f32) -> f32` – The angle of the direction (x, y).

## raw and mem: anywhere in the game

- `fn by_region(american: u32, european: u32, japanese: u32) -> u32` – The address for the game that's running: `by_region(american, european, japanese)`.
- `fn region() -> char` – 'E', 'P' or 'J'.
- `unsafe fn function<F: Copy>(at: u32) -> F` – A function of the game: `let f: extern "C" fn(u32) -> u32 = raw::function(at);`
- `fn hook(at: u32, f: impl FnMut(&mut Regs) + 'static) -> bool` – Calls `f` each time the game reaches the instruction at `at`, before it runs. `f` sees and may change all registers:
- `fn hook_with<T: Mod>(at: u32, mut f: impl FnMut(&mut T, &mut Regs) + 'static) -> bool` – The same with the mod itself: `raw::hook_with(at, |me: &mut MyMod, r| me.calls += 1)`. Left out while the mod is in the middle of something else, such as when a function it calls leads here.
- `fn unhook(at: u32)` – Takes this mod's hooks at `at` out again.
- `unsafe fn patch(at: u32, instruction: u32)` – Changes one instruction of the game's code. Not undone by itself when the mod is swapped: undo it in `unload`, or use [`hook`].
- `fn Regs::arg(&self, n: usize) -> u32` – A whole number or an address given to the function, counted from 0. Only at its first instruction.
- `fn Regs::set_arg(&mut self, n: usize, v: u32)`
- `fn Regs::float(&self, n: usize) -> f32` – A number with a point given to the function, counted from 0 on its own.
- `fn Regs::set_float(&mut self, n: usize, v: f32)`
- `fn Regs::leave(&mut self, answer: u32)` – Leaves the function at once with this answer, without running it. Only at its first instruction.
- `fn valid(at: u32, len: u32) -> bool` – Whether `len` bytes at `at` are ordinary memory of the console.
- `fn read<T: Plain>(at: u32) -> Option<T>` – A number at `at`, or nothing if that isn't a sensible address for it.
- `unsafe fn write<T: Plain>(at: u32, v: T) -> bool` – Puts a number at `at`. False if the address isn't sensible.
- `fn pointer(at: u32) -> Option<u32>` – The word at `at` if it is a pointer to memory, so chains of pointers can be followed with `?`.
- `fn chain(at: u32, offsets: &[u32]) -> Option<u32>` – Follows a chain of pointers: reads at `at`, adds the next offset, and so on.
- `trait Plain: Copy` – Types that any bytes make a value of.

## Names

Each is a number of the game in a type of its own. `{}` writes its name, `.0` is the number, and `Item(23)` makes one that has no name here.

### Item

`GREEN_SHELL`, `RED_SHELL`, `BANANA`, `FAKE_ITEM_BOX`, `MUSHROOM`, `TRIPLE_MUSHROOM`, `BOB_OMB`, `BLUE_SHELL`, `LIGHTNING`, `STAR`, `GOLDEN_MUSHROOM`, `MEGA_MUSHROOM`, `BLOOPER`, `POW_BLOCK`, `THUNDER_CLOUD`, `BULLET_BILL`, `TRIPLE_GREEN_SHELL`, `TRIPLE_RED_SHELL`, `TRIPLE_BANANA`

### Character

`MARIO`, `BABY_PEACH`, `WALUIGI`, `BOWSER`, `BABY_DAISY`, `DRY_BONES`, `BABY_MARIO`, `LUIGI`, `TOAD`, `DONKEY_KONG`, `YOSHI`, `WARIO`, `BABY_LUIGI`, `TOADETTE`, `KOOPA_TROOPA`, `DAISY`, `PEACH`, `BIRDO`, `DIDDY_KONG`, `KING_BOO`, `BOWSER_JR`, `DRY_BOWSER`, `FUNKY_KONG`, `ROSALINA`

### Vehicle

`STANDARD_KART_S`, `STANDARD_KART_M`, `STANDARD_KART_L`, `BOOSTER_SEAT`, `CLASSIC_DRAGSTER`, `OFFROADER`, `MINI_BEAST`, `WILD_WING`, `FLAME_FLYER`, `CHEEP_CHARGER`, `SUPER_BLOOPER`, `PIRANHA_PROWLER`, `TINY_TITAN`, `DAYTRIPPER`, `JETSETTER`, `BLUE_FALCON`, `SPRINTER`, `HONEYCOUPE`, `STANDARD_BIKE_S`, `STANDARD_BIKE_M`, `STANDARD_BIKE_L`, `BULLET_BIKE`, `MACH_BIKE`, `FLAME_RUNNER`, `BIT_BIKE`, `SUGARSCOOT`, `WARIO_BIKE`, `QUACKER`, `ZIP_ZIP`, `SHOOTING_STAR`, `MAGIKRUISER`, `SNEAKSTER`, `SPEAR`, `JET_BUBBLE`, `DOLPHIN_DASHER`, `PHANTOM`

### Course

`MARIO_CIRCUIT`, `MOO_MOO_MEADOWS`, `MUSHROOM_GORGE`, `GRUMBLE_VOLCANO`, `TOADS_FACTORY`, `COCONUT_MALL`, `DK_SUMMIT`, `WARIOS_GOLD_MINE`, `LUIGI_CIRCUIT`, `DAISY_CIRCUIT`, `MOONVIEW_HIGHWAY`, `MAPLE_TREEWAY`, `BOWSERS_CASTLE`, `RAINBOW_ROAD`, `DRY_DRY_RUINS`, `KOOPA_CAPE`, `GCN_PEACH_BEACH`, `GCN_MARIO_CIRCUIT`, `GCN_WALUIGI_STADIUM`, `GCN_DK_MOUNTAIN`, `DS_YOSHI_FALLS`, `DS_DESERT_HILLS`, `DS_PEACH_GARDENS`, `DS_DELFINO_SQUARE`, `SNES_MARIO_CIRCUIT_3`, `SNES_GHOST_VALLEY_2`, `N64_MARIO_RACEWAY`, `N64_SHERBET_LAND`, `N64_BOWSERS_CASTLE`, `N64_DKS_JUNGLE_PARKWAY`, `GBA_BOWSER_CASTLE_3`, `GBA_SHY_GUY_BEACH`, `DELFINO_PIER`, `BLOCK_PLAZA`, `CHAIN_CHOMP_WHEEL`, `FUNKY_STADIUM`, `THWOMP_DESERT`, `GCN_COOKIE_LAND`, `DS_TWILIGHT_HOUSE`, `SNES_BATTLE_COURSE_4`, `GBA_BATTLE_COURSE_3`, `N64_SKYSCRAPER`

### Surface

`ROAD`, `SLIPPERY_ROAD`, `LIGHT_OFF_ROAD`, `OFF_ROAD`, `HEAVY_OFF_ROAD`, `ICE`, `BOOST_PANEL`, `BOOST_RAMP`, `JUMP_PAD`, `ITEM_ROAD`, `SOLID_FALL`, `MOVING_WATER`, `WALL`, `INVISIBLE_WALL`, `ITEM_WALL`, `WALL_2`, `FALL_BOUNDARY`, `CANNON`, `RECALCULATE`, `HALF_PIPE_RAMP`, `PLAYER_WALL`, `MOVING_ROAD`, `STICKY_ROAD`, `ROAD_2`, `SOUND_TRIGGER`, `WEAK_WALL`, `EFFECT_TRIGGER`, `ITEM_SWITCH`, `HALF_PIPE_WALL`, `ROTATING_ROAD`, `SPECIAL_WALL`, `INVISIBLE_WALL_2`

### Sound

`PAGE_NEXT`, `PAGE_BACK`, `CHOOSE`, `MOVE`, `REJECT`, `COUNTDOWN`, `GO`, `LAP`, `GOAL`, `ROULETTE`, `ITEM`, `MISS`, `PLACE_UP`, `PLACE_DOWN`, `POINT_RED`, `POINT_BLUE`, `POINT_LOST`, `LAST_SECONDS`, `TIME_UP`, `ALARM`, `LIGHTNING`, `BULLET_BILL`, `POW`, `THUNDER_CLOUD`, `BLOOPER`, `INK`, `RESCUE`, `WRONG_WAY`

### Song

`RESULTS`, `BOSS`, `AWARDS`, `GALLERY`

### Kind

`INVISIBLE_BARRIER`, `OCEAN_SURFACE`, `LENS_FLARE`, `CANAL_WAVES`, `RIVER_AMBIENCE`, `WATERFALL_AMBIENCE`, `WATER_SPLASH`, `LAKE_AMBIENCE`, `LARGE_WATERFALL_AMBIENCE`, `OCEAN_AMBIENCE`, `FOUNTAIN_AMBIENCE`, `VOLCANO_AMBIENCE`, `CROWD_AMBIENCE`, `WIDE_RIVER_AMBIENCE`, `FALLING_SAND_AMBIENCE`, `LIFT_AMBIENCE`, `LAVA_SPLASH`, `ATMOSPHERE_ENTRY`, `FOREST_SPLASH`, `CPU_PATH_SWITCH`, `SPECTATOR_VOICES`, `SPINNING_SPIKE_MANAGER`, `FREEZING_EFFECT`, `START_LINE_PICTURE`, `ITEM_BOX`, `MARKER_POLE`, `FLAG`, `BLENDED_FLAG`, `TEST_GROUND_BALL`, `TEST_GROUND_RAMP`, `TEST_GROUND_WAVE_1`, `TEST_GROUND_WAVE_2`, `TEST_GROUND_WAVE_3`, `TEST_GROUND_WAVE_4`, `SUN`, `WOODEN_CRATE`, `MOON`, `DESERT_SUN`, `COIN`, `METAL_CRATE`, `ITEM_GIVER`, `ITEM_BOX_ON_A_SLOPE`, `COIN_STACK`, `FLOATING_ITEM_BOX`, `MUSHROOM_BALLOON`, `STADIUM_WALL`, `CAR_A1`, `SWOOPER`, `SHY_GUY_SHIP`, `BOWSER_FIREBALL`, `TRUCK`, `TRAFFIC_CAR`, `AIRSHIP`, `MOVING_WOODEN_CRATE`, `MOVING_ITEM_BOX`, `MOVING_ITEM_BOX_ROW`, `VOLCANO_FIREBALL`, `PENGUIN_SMALL`, `PENGUIN_MEDIUM`, `PENGUIN_LARGE`, `HOT_AIR_BALLOON`, `MOVING_THWOMP`, `THWOMP_SHADOW_PART`, `PODOBOO`, `BOMB_CAR`, `BOMB_CAR_STAND_IN`, `TRAFFIC_CAR_STAND_IN`, `TRUCK_STAND_IN`, `WIGGLER`, `SEAGULL`, `MORAY_EEL`, `CRAB`, `SWOOPER_STAND_IN`, `CAR_A2`, `CAR_A3`, `CHAIN_CHOMP_ROUTE`, `SHY_GUY_CANNONBALL`, `CHAIN_CHOMP_TETHERED`, `PASSING_CRUISE_SHIP`, `BIRD`, `SWINGING_ITEM_BOX`, `CHAIN_CHOMP_UPPER`, `GIANT_WIGGLER`, `CASTLE_THWOMP`, `GIANT_WIGGLER_HEAD`, `BOMB_CAR_B`, `NOTHING`, `GREEN_PIPE`, `CASTLE_TREE`, `CASTLE_TREE_SOLID`, `CASTLE_TREE_B`, `CASTLE_FLOWER`, `CIRCUIT_TREE`, `CIRCUIT_TREE_SOLID`, `JUNGLE_TREE_A`, `JUNGLE_TREE_B`, `BEACH_TREE`, `BEACH_TREE_SOLID`, `TEST_MII_A`, `TEST_MII_B`, `TEST_MII_C`, `GHOST_VALLEY_BLOCK`, `STADIUM_ARROW`, `STADIUM_SCREEN`, `PIPE_WALUIGI_STADIUM`, `RACEWAY_SIGN`, `FOUNTAIN_PEACH_BEACH`, `MUSHROOM_TREE_A`, `MUSHROOM_TREE_B`, `TRAFFIC_CONE`, `PALM_TREE`, `BEACH_UMBRELLA`, `CRUISE_SHIP`, `LIFT_PLATFORM`, `SHY_GUY_SPECTATOR`, `SHY_GUY_TREE`, `BULLET_BILL_FACE`, `CHIMNEY_SMOKE`, `MII_SCENERY_1`, `MII_SCENERY_2`, `MII_SCENERY_3`, `GARDEN_TREE`, `GARDEN_TREE_SOLID`, `FLAG_A1`, `FLAG_A2`, `FLAG_B1`, `FLAG_B2`, `FLAG_A3`, `JUNGLE_TREE_A_N64`, `JUNGLE_TREE_A_SOLID`, `JUNGLE_TREE_B_N64`, `JUNGLE_TREE_B_SOLID`, `TOWN_TREE_SOLID`, `PISTON`, `OIL_SPILL`, `JUNGLE_LOG`, `JUNGLE_ROPE`, `MII_BALLOON`, `WINDMILL`, `THWOMP`, `TOWN_TREE`, `TOLL_GATE`, `PIANTA_SPECTATOR`, `MII_STATUE_MARIO`, `MII_SHOP_SIGN_1`, `MII_SHOP_SIGN_2`, `MII_SHOP_SIGN_3`, `FIREWORKS`, `MII_POSTER`, `DK_SUMMIT_MII_SIGN`, `LIGHTHOUSE`, `ROTATING_UMBRELLA`, `GHOST_VALLEY_BLOCK_B`, `GHOST_VALLEY_BLOCK_C`, `BOWSER_STATUE`, `CHEEP_CHEEP`, `MISSION_STAND_1`, `MISSION_STAND_2`, `BLOWING_LEAVES`, `LEAF_PILE`, `EARTH_RING`, `SPACE_SUN`, `BLACK_HOLE`, `STAR_RING`, `JUMP_SIGN`, `MII_STATUE_LUIGI`, `MII_STATUE_DAISY`, `MII_SPHINX_1`, `MII_SPHINX_2`, `FLAG_A5`, `CAR_B`, `FLAG_A4`, `STEAM`, `ALARM`, `PIANTA_CROWD`, `MII_STATUE_LUIGI_B`, `MII_STATUE_DAISY_B`, `MII_STATUE_PEACH`, `HANGING_LAUNDRY`, `VIDEO_SCREEN`, `BOWSER_FIGURE_N64`, `BOO`, `MII_STATUE_DONKEY_KONG`, `MII_BILLBOARD`, `BACKGROUND_GHOSTS`, `GOOMBA`, `MONTY_MOLE`, `COW`, `PIRANHA_PLANT`, `STADIUM_FIRE_BAR`, `CHAIN_CHOMP`, `CATAQUACK`, `ROLLING_BOULDER`, `POKEY`, `MONTY_MOLE_ALTERNATE`, `MINE_CART`, `SHY_GUY`, `CRUSHER`, `CRUSHER_BASE`, `POST`, `MOLE_TUNNEL`, `STADIUM_FIRE_RING`, `PIPE_PIRANHA_PLANT`, `SPINNING_SPIKE`, `FIRE_SNAKE`, `CASTLE_FIRE_BAR`, `PROPELLER`, `RUINS_PILLAR_BASE`, `FIRE_SNAKE_VOLCANO`, `BONE_BALL`, `SMALL_PIRANHA_PLANT`, `GIANT_POKEY`, `GIANT_POKEY_ALTERNATE`, `MOVING_MUSHROOM`, `BENDING_MUSHROOM`, `COLLAPSING_ROCK`, `BULLDOZER_LEFT`, `BULLDOZER_RIGHT`, `MUSHROOM_PLATFORM`, `CRANE`, `FALLING_ROAD_PIECE`, `LAVA_GEYSER`, `TWISTING_ROAD`, `TOWN_BRIDGE`, `JUNGLE_BOAT`, `MUSHROOM_STEM`, `SUSPENSION_BRIDGE`, `FLAME_EFFECT`, `AURORA`, `CANAL_FENCE`, `CASINO_WHEEL`, `BOSS_ARENA_FLOOR`, `FALLING_PILLAR`, `SAND_CONE`, `CANAL_BRIDGE`, `GONDOLA`, `QUICKSAND`, `BLOCK_PLAZA_BLOCK`, `NET`, `MISSION_JUMP_RAMP`, `MISSION_STAR_GATE`, `MISSION_RING`, `LAVA_GEYSER_TIMED`, `MISSION_JUMP_RAMP_SMALL`, `METEOR_A`, `METEOR_B`, `LAVA_GEYSER_BIG`, `SMALL_JUMP_RAMP`, `HALF_PIPE`, `MOVING_COLLISION`, `MISSION_JUMP_RAMP_SMALL_B`, `MISSION_JUMP_RAMP_B`, `JUNGLE_CANNON`, `CONVEYOR_BELT`, `CROSSING_CONVEYORS`, `CURVED_CONVEYOR_A`, `CURVED_CONVEYOR_B`, `ESCALATOR`, `MOUNTAIN_CANNON`, `ESCALATOR_GROUP`, `TREE_CANNON`, `CROWD_B`, `CROWD_C`, `TORCH`, `CHIMNEY_SMOKE_WHITE`, `MISSION_STAND`, `STADIUM_MONITOR`, `CROWD_A`, `FLAG_B3`, `SEARCHLIGHT`, `CROWD_D`, `FLAG_B4`, `CROWD_E`, `PIANTA_CROWD_LARGE`, `CROWD_F`, `WATERFALL_A`, `WATERFALL_B`, `WATERFALL_C`, `VOLCANO_SMOKE`, `MOONVIEW_MII_SIGN`, `CAMERA_FLASHES_L`, `CAMERA_FLASHES_DK_SUMMIT`, `CAMERA_FLASHES_WALUIGI_STADIUM`, `CAMERA_FLASHES_MARIO_RACEWAY`, `CAMERA_FLASHES_FUNKY_STADIUM`, `MII_SIGN_KOOPA`, `MORAY_EEL_PIPE`, `SPOTLIGHT`, `FILM_EFFECT`, `WATERFALL_MOONVIEW_HIGHWAY`, `WATERFALL_YOSHI_FALLS`, `OPENING_FLYOVER_REFEREE`, `CROWD_A_CEREMONY`, `PIANTA_CROWD_INTRO`, `LAVA_WATERFALL`, `MII_STATUE_MARIO_B`, `MOONVIEW_MII_BILLBOARD`, `MII_STATUE_LUIGI_C`, `MII_SIGN_WARIO`, `MII_STATUE_BABY_LUIGI`, `MII_STATUE_BABY_DAISY`, `CONFETTI`, `CRESCENT_MOON`, `MII_SIGN_TOAD`, `DAISY_CIRCUIT_MII_1`, `DAISY_CIRCUIT_MII_2`, `DAISY_CIRCUIT_MII_3`, `NOKI_SPECTATOR_A`, `NOKI_SPECTATOR_B`, `FALLING_LEAVES`, `FIRE_PARTICLES`, `FALLING_SNOW`, `MISSION_START_SIGN`, `RISING_LEAVES`, `MISSION_JUMP_SIGN_YELLOW`, `JUNGLE_WATERFALL`
