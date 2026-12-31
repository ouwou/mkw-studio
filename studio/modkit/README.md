# Mods in Rust

Write what the game should do in Rust. The studio compiles it, puts it into the game and swaps it while the game
runs. A mod that fails is stopped and says why on screen; the game goes on.

Nobody needs any of this to use the studio. Making mods needs [Rust](https://rustup.rs) 1.95 or newer and its
PowerPC part: `rustup target add powerpc-unknown-linux-gnu`. The studio never installs anything by itself.

## A mod

```rust
#![no_std]
use mkw::prelude::*;

tune! {
    /// How hard the kart is thrown up.
    JUMP: f32 = 60., 10. ..=150.;
}
keep! { struct Laps { seen: u32 } }

impl Mod for Laps {
    fn lap(&mut self, who: Racer, lap: u32) {
        self.seen += 1;
        who.launch(JUMP.get());
        announce!("{who} begins lap {lap}");
    }
    fn draw(&mut self) {
        draw::text(20., 20., text!("laps seen: {}", self.seen)).size(24.).color(Color::YELLOW);
    }
}
export!(Laps);
```

A mod is a type with the events it wants to hear about. Every event is optional, and every function and event is
listed in [API.md](API.md). One folder per mod, each a small Rust package. The studio makes them from a template:

| Template | What it shows |
|---|---|
| `template` | an empty mod |
| `laps`, `hud` | events, your own display, names over heads |
| `coin-hunt`, `elimination`, `mixed-up` | whole game modes: things to collect, a saved best score, everyone's steering |
| `rules`, `double-jump` | deciding what items give and who can be hurt; reading the buttons |
| `new-item`, `black-hole` | what an item does |
| `low-gravity`, `moving-obstacle`, `sunset` | zones on the road, objects, light, camera, music |

## The macros

| Macro | What it's for |
|---|---|
| `log!("{who} fell")` | a line in the studio's log |
| `watch!(me.speed(), self.score)` | values on the screen and in the studio, named after what you wrote |
| `announce!("Go!")` | big words in the middle of the screen |
| `tune! { NAME: f32 = 1., 0. ..=5.; }` | a dial in the studio, turned while the game runs, without compiling. Read it with `NAME.get()`. Also for `u32`, `i32`, `bool`, `Color`, `Item`, `Sound` |
| `keep! { struct Score { best: u32 = 10 } }` | a mod whose values stay when its code is swapped |
| `text!("lap {lap}")` | words with values in them, for `draw::text` and `draw::label` |
| `picture!("coin")` | `pictures/coin.png` (or `.jpg`, `.gif`) of the mod's folder, ready to draw |
| `sound!("SE_RC_LAP")` | any sound of the game by its name there; a wrong name doesn't compile |

## What there is

| Area | In `mkw` |
|---|---|
| Told | `load` `unload` `frame` `racing` `draw` `overlay` `race_start` `go` `race_end` `lap` `checkpoint` `finish` `place_changed` `item` `item_used` `effect` `hit` `boost` `trick` `land` `fall` |
| Asked | `allow_hit` (may this hit happen?), `choose_item` (what does the box give?), `controls` (what does this racer press?) |
| Karts | `racer::player()`, `players()`, `all()`, `by_place()`, `nearest(at)`; position, speed, gravity, size, ground, lap, place, team, score; `teleport`, `push`, `launch`, `start(Power::Star)`, `hurt(Damage::Shell)`, `give(Item::BANANA, 3)` |
| Items, objects | `items::spawn`, `items::of`; `objects::of(Kind::ITEM_BOX)`, `nearest`: move, turn, resize, hide, make solid |
| The track | `track::road(n, part)`, `racer.road_ahead(3000.)`, `starts`, `respawns`, `areas`, `route`, any file in its archive |
| Ground | `ground::below`, `touch`, `between`, `clear` |
| Screen | `draw::text`, `picture`, `rect`, `panel`, `bar`, `circle`, `ring`, `pie`, `line`, `gradient` |
| In the world | `draw::label`, `sprite`, `beam`, `path`, `circle_on_ground`, `surface`: hidden by what stands in front |
| View and light | `camera::look`, `widen`, `shake`, `screen(at)`; `light::fog`, `light::tint` |
| Sound | `Sound::…`, `sound!`, `Song::of(Course::RAINBOW_ROAD, false)`, `sound::music` |
| Time | `after(2., \|\| …)`, `every(1., \|\| …)`, `task::run(async { … task::wait(2.).await; … })`, `task::until`; `Timer`, `Tween`, `Ease`; `rng` |
| Between games | `save::store("best", &score)`, `save::load("best")` |
| Everything else | `raw::hook(at, \|r\| …)` on any instruction, `raw::function`, `raw::patch`, `mem::read` |

Good to know:

- A kart is about 100 long, full speed is about 80 units a frame, there are 60 frames a second, and y is up.
- Camera, fog, light, gravity and size last one frame: say them again every frame. When a mod stops, they're gone.
- `Color`, `Item`, `Kind`, `Course`, `Sound` and the like are names for the game's numbers. `Item(23)` works too.
- In a race `draw` lies over the world and under the game's own display and pause menu; `overlay` lies over everything.
- `watch!`, `announce!`, tasks and `time::now()` stand still while the game is paused; `frame` doesn't.
- The game loads its sounds and saves after the mods, so play and look things up from `race_start` on.

## Test drive

The studio drives the running game from a list of steps (`mkw_modkit::test`), for example:

```json
[{"do":"until","when":"race"}, {"do":"until","when":{"time":1}},
 {"do":"tune","name":"JUMP","value":120},
 {"do":"checkpoint","racer":0,"checkpoint":20}, {"do":"item","kind":"Blooper"},
 {"do":"hold","button":"A"}, {"do":"until","when":{"checkpoint":{"racer":0,"checkpoint":22}},"seconds":20},
 {"do":"expect","when":{"all":[{"logged":"banana rain"},{"not":{"airborne":{"racer":0}}}]}}]
```

Steps: `until`, `wait`, `expect`, `freeze`, `frames`, `slow`, `laps`, `lap`, `place`, `checkpoint`, `item`,
`effect`, `tune`, `hold`, `release`, `stick`. The answer says which steps passed, with the race state, the log and
whether the game crashed. `seconds` count game time. `{"watch":{"name":"self.score","is":"3"}}` asks for what a
`watch!` shows.

## For AI assistants

- Read [API.md](API.md) first: it is the whole library, one line each. Don't invent functions that aren't there.
- A mod is one `src/lib.rs` with `#![no_std]`, `use mkw::prelude::*;`, a type that is `Default` and implements
  `Mod`, and `export!(Type);`. No other crates, no `std`. `Vec`, `format!` and `String` come from the prelude.
- Put numbers worth trying out into `tune!` and turn them in the running game instead of building again.
- Don't keep an `Object` or a `Thing` from one race to the next.
- `watch!` and `log!` show what happens. Check with a test drive, then read the log and the crash record.
- Only reach for `raw` when nothing else does it; addresses differ per region (`raw::by_region`).

## Moving from 0.6

Untouched mods made from a template are renewed by themselves. In your own:

| Before | Now |
|---|---|
| `mkw = { path = … }` in `Cargo.toml` | also `version = "0.2"` |
| `export!(Laps, keep)` | `export!(Laps)`: a type of `keep!` is kept by itself |
| `draw::text(x, y, size, color, "…")` | `draw::text(x, y, "…").size(size).color(color)` |
| `text!("…").as_str()` | `text!("…")` |
| `me.mushroom()`, `me.star()`, `me.mega()`, `me.ink()` | `me.start(Power::Mushroom)` and so on, `start_for(…, seconds)`, `has`, `stop` |
| `me.damage(…)`, `me.hit()` | `me.hurt(Damage::…)`, `me.reeling()` |
| `fn hit(&mut self, who, how)` | `fn hit(&mut self, who, hit: Hit)`: `hit.how`, `hit.by` |
| `collision::…` | `ground::…` |
| `race::engine_class()` | `race::class()` |
| `raw::hook(at, function, user)` | `raw::hook(at, \|r\| …)`, or `raw::hook_with(at, \|me: &mut Laps, r\| …)` |
| `raw::read32(at)`, `raw::write32(at, v)` | `mem::read::<u32>(at)`, `mem::write(at, v)` |

## What happens when a mod goes wrong

| What | What you see |
|---|---|
| `panic!`, index out of range, overflow, `unwrap` of nothing, also in tasks and hooks | that mod stops, with message, file and line |
| A call taking over 100 ms (endless loop) | stopped |
| Recursion without end | stopped |
| Bad pointer in `unsafe` code | stopped (in Dolphin only with its MMU setting on, which the studio sets for its test game) |
| Running out of the mods' memory | stopped |
| The game's own code crashes | the console stops with a readout on screen, and a record the studio reads |

The other mods keep running, and a new swap starts everything again. What can't be caught:

- A mod that writes wrong values into the game can break it long after the mod is gone.
- Code that turns interrupts off and then loops can't be stopped.
- A mod stopped in the middle of one of the game's own functions may leave that function's work half done.

## Hot reload

The new code is compiled, written beside the running one and swapped between two frames. Hooks and tasks are taken
out first. A type made with `keep!` gets its values back if its fields haven't changed, and dials stay where they
were turned to. Changes to the game that a mod made itself (moved objects, `raw::patch`) stay: undo them in `unload`.

## How it works

- `mkw/` is the library, linked into the compiled mods. `runtime/` stays in the game: it swaps the mods and
  guards every call (own stack, saved registers, a time limit by the console's alarm, the console's error
  handlers, and a stack check the builder puts into every function). `stub/` loads both at the start of the game.
- They take 1.5 MB of the Wii's second memory, from 0x93440000 unless another place is asked for.
- The game is changed by three memory patches at its start (no file of the game is touched) and one extra file,
  `/studio/mods.bin`. `save` writes `mkwmods.bin` beside the game's own save.
- The desktop side is `../crates/modkit`.
- The loader and hooks sit in low memory, 0x80001800 to 0x80002A00, where Dolphin and some loaders put their own
  cheat-code handler: mods and cheat codes can't be on together.

## Verified

Run in Dolphin 2612 with the American game: every template, swapping during a race, tasks, saving over restarts, all
powers and their timers, refused hits, reversed steering, spawned items, hooks, dials, pictures, shapes in the world,
two players on one screen, and each failure in the table above. The European and Japanese code ran the library's test mods in a race, with the American
game's files around it.

Not tried: a real Wii; how a mod's sounds and music sound (they're started, but the tests are silent); online play.
