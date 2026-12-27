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

## For assistants (MCP)

Everything the app does is also there for Claude and other assistants, over the Model Context Protocol: making a track from nothing, changing its shape, looks, objects and race data, menus, characters, sounds and rules, building distributions, and driving the result in a hidden Dolphin.

```
claude mcp add mkw-studio -- "C:\path\to\mkw-studio.exe" --mcp
```

For other programs, use the exe as the command and `--mcp` as its argument. In the app, **Settings** copies both for you. `mkw-studio --mcp-call status` runs a single tool. The code is in `studio/crates/app/src/mcp`; `studio/tools/mcp_client.py` is a small client for trying it.
