# Mods in Rust

Write what the game should do in Rust. The studio compiles it, puts it into the game and swaps it while the game
runs. A mod that fails is stopped and says why on screen; the game goes on.

Nobody needs any of this to use the studio. Making mods needs [Rust](https://rustup.rs) 1.95 or newer and its
PowerPC part: `rustup target add powerpc-unknown-linux-gnu`. The studio never installs anything by itself.

## A mod

One folder per mod, each a small Rust package (made from a template by the studio):

```rust
#![no_std]
use mkw::prelude::*;

keep! { struct Laps { seen: u32 } }     // survives a code swap

impl Mod for Laps {
    fn lap(&mut self, who: Racer, lap: u32) {
        self.seen += 1;
        log!("racer {} begins lap {lap}", who.index());
    }
    fn draw(&mut self) {
        draw::text(20., 20., 16., Color::YELLOW, text!("LAPS SEEN {}", self.seen).as_str());
    }
}
export!(Laps, keep);                    // or export!(Laps) to start fresh after each swap
```

Every event is optional. All of them, and every function, are listed in [API.md](API.md).

The studio makes a mod from one of the templates in `examples/`: `template`, `laps`, `hud`, `low-gravity`,
`new-item`, `black-hole`, `moving-obstacle`, `coin-hunt`, `elimination`, `sunset`.

## What there is

| Area | In `mkw` |
|---|---|
| Events | `load`, `unload`, `frame`, `race_start`, `go`, `race_end`, `lap`, `checkpoint`, `finish`, `place_changed`, `item`, `item_used`, `effect`, `hit`, `boost`, `draw` |
| Karts (`racer`) | position, velocity, speed, top speed, gravity, lap, place, progress, on ground, drifting, hit; `mushroom`, `star`, `mega`, `ink`, `start_boost`, `launch`, `damage` (spin, throw, squash ...), `respawn`, `finish`, `input` |
| Items | `item`, `give`, `take` in hand; `items::of`, `items::spawn` on the track |
| Objects (`objects`) | by kind or row of the track file; move, turn, resize, show or hide, solid or not |
| Ground (`collision`) | the kind of surface under a racer or a point, anything in the way between two points |
| Screen | `draw::text`, `draw::rect`, `draw::picture` (your own pixels) |
| View | `camera::look`, `camera::widen`, `camera::screen` (where a place in the world is on the screen), `light::fog`, `light::tint` |
| Sound | `sound::play`, `sound::stop`, `sound::music`, `sound::stop_music` |
| Race | `race::time`, `set_laps`, `laps`, `course`, `mode`, `engine_class` |
| The track | `track::file` (any file in its archive, your own too), `track::kmp` (checkpoints, respawns, routes, objects) |
| Time | `time::Timer`, `time::Tween` |
| Everything else | `raw`: memory, the game's functions, hooks on its instructions |

Camera, fog, light and gravity last one frame: say them again every frame. When a mod stops, they're gone.

A mod's fields live on from race to race. `keep!` also carries them across a code swap. Nothing is saved when the
game closes.

There are no functions yet for new kinds of objects or items with their own models. Until then, put spare objects in
the track file and hide them, or change what an item of the game does. `raw` reaches everything the game itself uses.

## For AI assistants

- Read [API.md](API.md) first: it is the whole library, one line each. Don't invent functions that aren't there.
- A mod is one `src/lib.rs` with `#![no_std]`, `use mkw::prelude::*;`, a type that is `Default` and implements
  `Mod`, and `export!(Type);`. No other crates, no `std`. `Vec`, `format!` and `String` come from `mkw`.
- Units: a kart is about 100 long, full speed about 80 units a frame, 60 frames a second, y is up.
- Don't keep `Object` or `Thing` values from one race to the next.
- Use `log!` to see what happens, and the studio's test drive to check it: wait for the race, bring the kart to
  a checkpoint, give items, then `until` or `expect` something, and read the log and the crash record.
- Only reach for `raw` when nothing else does it; addresses differ per region (`raw::by_region`).

## Test drive

The studio drives the running game from a list of steps (`mkw_modkit::test`), for example:

```json
[{"do":"until","when":"race"}, {"do":"until","when":{"time":1}},
 {"do":"checkpoint","racer":0,"checkpoint":20}, {"do":"item","kind":12},
 {"do":"hold","button":"A"}, {"do":"until","when":{"checkpoint":{"racer":0,"checkpoint":22}},"seconds":20},
 {"do":"expect","when":{"logged":"banana rain"}}]
```

Steps: `until`, `wait`, `expect`, `freeze`, `frames`, `slow`, `laps`, `lap`, `place`, `checkpoint`, `item`,
`effect`, `hold`, `release`, `stick`. The answer says which steps passed, with the race state, the log and whether
the game crashed. `seconds` count game time. `checkpoint` puts the racer on the road past that checkpoint, and the
game's lap and checkpoint count follow.

## What happens when a mod goes wrong

| What | What you see |
|---|---|
| `panic!`, index out of range, overflow, `unwrap` of nothing | that mod stops, with message, file and line |
| A call taking over 100 ms (endless loop) | stopped |
| Recursion without end | stopped |
| Bad pointer in `unsafe` code | stopped (in Dolphin only with its MMU setting on; see below) |
| Running out of the mods' memory (256 KB for `Vec` and the like) | stopped |
| The game's own code crashes | the console stops with a readout on screen, and a record the studio reads |

The other mods keep running, and a new swap starts everything again. What can't be caught:

- A mod that writes wrong values into the game can break it long after the mod is gone.
- Code that turns interrupts off and then loops can't be stopped.
- A mod stopped in the middle of one of the game's own functions may leave that function's work half done.
- Dolphin doesn't notice bad addresses unless `MMU = True` is set (the studio should set it for test runs). The
  real console always does.

## Hot reload

The new code is compiled, written beside the running one and swapped between two frames (about 20 ms). Hooks
are taken out first. A mod exported with `keep` gets its struct back if its fields haven't changed. Changes to the
game that a mod made itself (moved objects, `raw::patch`) stay: undo them in `unload`.

## How it works

- `mkw/` is the library, linked into the compiled mods. `runtime/` stays in the game: it swaps the mods and
  guards every call (own stack, saved registers, a time limit by the console's alarm, the console's error
  handlers, and a stack check the builder puts into every function). `stub/` loads both at the start of the game.
- They take 1.5 MB of the Wii's second memory, from 0x93440000 unless another place is asked for.
- The game is changed by three memory patches at its start (no file of the game is touched) and one extra file,
  `/studio/mods.bin`.
- Mods are loaded once the game has loaded all of its code, about a second after it starts.
- The desktop side is `../crates/modkit`.

## Verified

In Dolphin, hidden, MMU on. "Seen" means checked in the running game, by a value read back, a logged event or a
picture.

American game, Luigi Circuit, with and without the studio's engine:

- loading, hot reload with kept values, `raw::hook` across a reload, the failures in the table, running out of the
  mods' memory, a crash of the game's own code as far as the record, freeze and step;
- events `load`, `unload`, `race_start`, `go`, `lap`, `checkpoint`, `item`, `item_used`, `hit`, `boost`, `place_changed`,
  `finish`, `race_end` (quitting from the pause menu);
- racers: speed, top speed, launch, gravity, mushroom, star, start boost, being hit, respawn, finish, the ground
  under them, buttons and stick; placing at a checkpoint (the game counts it: checkpoint, lap, respawn point; also
  from the countdown), laps and current lap;
- items: give, take, spawn a banana that lies on the road and hits whoever drives into it, move things;
- new items of a distribution: their numbers up to 255 given and used, `effect` with `is`, `camera::screen` (the black
  hole of its template stands where it should, eleven karts around it);
- collision rays, track files and `course.kmp`, moving item boxes, camera, fog, pictures and text, timers;
- test drive steps, slow motion, and the templates.

European and Japanese games (test copies: American files, their code), same track: loading, hooks, events,
placing, laps, respawn, star and giving items.

Not verified: a real Wii; the readout on screen after the game itself crashes; that sounds and music are heard (the
test game is muted); what mega and ink look like; `set_scale` and `set_rotation` on screen; spawning things other than bananas; objects other than item boxes; a disc's own European or Japanese
files; battles.

The loader and hooks sit in low memory, 0x80001800 to 0x80002A00, where Dolphin and some loaders put their own
cheat-code handler: mods and cheat codes can't be on together.
