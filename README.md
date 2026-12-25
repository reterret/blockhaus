<img src="docs/logo.svg" alt="Blockhaus" width="430">

A music studio made of blocks, written entirely in Rust. Every instrument is synthesised live; there are no sample packs to download.

[Download for Windows](https://github.com/reterret/blockhaus/releases/latest/download/Blockhaus-windows.zip) or [try a song in your browser](https://reterret.github.io/blockhaus/)

![The Song view, with patterns laid out as coloured bricks](docs/img/song.png)

To use the download, unpack the zip and open Blockhaus.exe. Windows may warn that it doesn't recognise the app, because it isn't signed; choose More info, then Run anyway.

To build it yourself you need [Rust](https://rustup.rs). It was built and tested on Windows 10, and hasn't been tried on Mac or Linux.

```powershell
git clone https://github.com/reterret/blockhaus
cd blockhaus
cargo run --release
```

It opens by asking what you want to make. Pick a style and you get a finished little song to change, or start empty, open a song, or try the demo. Then press Space.

Stuck? Rest the mouse on any control to see what it does, or press F1 for how the current view works.

| View | What it's for |
| --- | --- |
| Beats (F5–F9 switch views) | Step grid with one row per sound, and ready-made beats to drop in |
| Notes | Piano roll with scales, one-click chords, and ready-made chords, bass lines and melodies to drop in |
| Song | Lay patterns out as bricks; pull a brick's edge to repeat it, double-click it to edit it, or press Build it for me |
| Mixer | Fader, pan and ten effects per sound, plus shared room, echo and glue |
| Sound | 80+ presets, the controls that matter most (More controls shows the rest), and the sampler |

Useful keys: Space play, Ctrl+R record, Ctrl+M metronome, Ctrl+Z / Ctrl+Y undo and redo, Ctrl+S save. The letter rows play notes, and MIDI keyboards are picked up automatically.

Songs are saved as `.blockhaus` files, with any samples inside. Export gives you a WAV, one WAV per sound, or a MIDI file. To render without opening the window:

```powershell
cargo run --release -- --render out.wav song.blockhaus
```

## Working on it

- `src/inst` instruments, `src/fx.rs` effects, `src/engine.rs` sequencing and mixing, `src/ideas.rs` ready-made parts and songs, `src/ui` the interface
- `cargo test --release` checks the sound engine and drives the interface with a scripted mouse
- `cargo run --release --example audit` measures level and tuning of every preset
- `cargo run --release --example shots -- out` photographs every view
- `docs` is the landing page. `cargo run --release --example page -- target/page` renders its song again

## License

Blockhaus is in the public domain under the [Unlicense](LICENSE). Do anything you like with it.
