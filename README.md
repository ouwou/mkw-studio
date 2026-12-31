# Mario Kart Wii Studio

All-in-one Mario Kart Wii modding for Windows, in Rust.

![Editor](docs/editor.jpg)

- **Tracks:** draw one, make an arena, bring a 3D model or copy pieces from other tracks, then edit its shape, surfaces, objects, paths, textures, light, fog and particles
- **Building without a 3D program:** pull, bend and copy pieces, ready-made jumps, cannons, conveyors, traffic and quiz gates, a new look for a whole track, mirror and reverse
- **Rules of one track:** speed, laps, items, computer drivers, what objects do, and objects that appear only in some races
- **New objects:** kinds the game never had, with a model of your own, that stand there, can be driven on, or act like any object of the game
- **New items:** up to 235 of your own next to the game's, with their own picture, chances and effects, or an effect written in Rust
- **Distributions:** your own cups with an in-game track browser, or the cups of a Pulsar or LE-CODE mod
- **The game itself:** menus, characters, karts, sounds, music, text, item odds, vehicle stats, battles and the race camera
- **Live:** the real game runs inside the window: pick a driver, race on your track with an Xbox controller, jump to any menu and click a part to change it
- **Changes:** open anybody's finished mod, see everything before and after, change or undo single things, pack it for a friend
- **Code:** mods in Rust that swap into the running game when you save, with dials to turn while you drive (optional, needs Rust; [how](studio/modkit/README.md))
- **Play:** one key puts you in a race in Dolphin, alone or with up to four players on one screen
- **Guide:** what every object, surface and setting does

| Draw it | Drive it |
|---|---|
| ![Drawing a track](docs/draw.jpg) | ![A drawn track in the game](docs/race.jpg) |

![The real game, live in the studio](docs/live.jpg)

## Use

Get `mkw-studio.exe` from [Releases](../../releases) and run it. The first page sets up the rest. You need:

- [Dolphin](https://dolphin-emu.org/download/), a current version
- your own copy of the game, American, European or Japanese, as a disc image or unpacked
- Windows 10 or 11, and about 3 GB of room

No game files are included.

## MCP

Claude and other assistants can do nearly everything the app does, and test tracks in a hidden Dolphin:

```
claude mcp add mkw-studio -- "C:\path\to\mkw-studio.exe" --mcp
```

## Build

[Rust](https://rustup.rs) 1.95+ with the Visual C++ build tools:

```
cd studio
cargo build --release
```

## License

[MIT](LICENSE). The typeface in `studio/crates/app/assets` has its own, the [Open Font License](studio/crates/app/assets/OFL.txt).
