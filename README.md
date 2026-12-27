# MKW Studio

An all-in-one Mario Kart Wii modding app, written in Rust: track editor, library, distributions with an in-game track browser, game files, rules, sound, text and a guide to how it all works.

The app reads graphics and sound from your own extracted copy of the game. No game files are in this repository.

- `studio/crates/app`: the app
- `studio/crates/formats`: the game's file formats
- `studio/crates/models`: models, textures and the renderer
- `studio/crates/audio`: playing and converting songs
- `studio/engine`: the code that runs inside the game (`sh engine/build.sh`)
- `tools/testdrive`: scripts that test in Dolphin on a hidden desktop

Build with `cargo build --release` in `studio`.
