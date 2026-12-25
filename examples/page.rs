//! Makes the landing page's song from the demo: six looping stems as WAVs, plus `docs/data.js`.
//! `cargo run --release --example page -- target/page`, then encode the WAVs into `docs/audio`.

use blockhaus::engine::Source;
use blockhaus::model::{BAR, Clip};
use blockhaus::presets::{Cat, PRESETS};
use blockhaus::{groove, io};
use std::fmt::Write;
use std::sync::{Arc, atomic::AtomicU32};

const RATE: u32 = 44_100;
const BARS: u32 = 4;
/// Spare seconds either side of the loop, so encoder padding never lands inside it.
const LEAD: f32 = 0.1;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "target/page".into());
    std::fs::create_dir_all(&dir).unwrap();
    let demo = groove::demo();
    let find = |n: &str| demo.patterns.iter().position(|p| p.name == n).unwrap();
    let mut js = format!("// Made by examples/page.rs.\nconst BPM = {}, LEAD = {LEAD};\nconst LANES = [\n", demo.bpm);
    for name in ["Drums", "Bass", "Chords", "Arp", "Strings", "Hook"] {
        // What each of the four bars plays: pattern, and how far into it.
        let bars: Vec<(usize, u32)> = (0..BARS)
            .map(|b| match name {
                "Drums" => (find(if b == 3 { "Fill" } else { "Beat" }), 0),
                n => (find(n), b * BAR),
            })
            .collect();
        let mut p = demo.clone();
        p.clips.clear();
        p.master.glue = 0.0;
        for round in 0..3 {
            let at = round * BARS * BAR;
            if name == "Drums" {
                p.clips.push(Clip { pattern: find("Beat"), track: 0, start: at, len: 3 * BAR });
                p.clips.push(Clip { pattern: find("Fill"), track: 0, start: at + 3 * BAR, len: BAR });
            } else {
                p.clips.push(Clip { pattern: find(name), track: 0, start: at, len: BARS * BAR });
            }
        }
        let all = io::render(Arc::new(p), Source::Song, RATE, 1.0, &AtomicU32::new(0));
        let round = (BARS as f32 * 4.0 * 60.0 / demo.bpm * RATE as f32) as usize;
        let lead = (LEAD * RATE as f32) as usize;
        // The second time round already carries the first one's reverb, so it loops cleanly.
        let mut ring = all[round..round * 2].to_vec();
        let fade = RATE as usize / 50;
        for i in 0..fade {
            let t = i as f32 / fade as f32;
            for side in 0..2 {
                let (a, b) = (ring[round - fade + i][side], all[round - fade + i][side]);
                ring[round - fade + i][side] = a + (b - a) * t;
            }
        }
        let out: Vec<_> = (0..round + lead * 2).map(|i| ring[(i + round - lead) % round]).collect();
        io::write_wav(format!("{dir}/{}.wav", name.to_lowercase()).as_ref(), &out, RATE).unwrap();

        let color = demo.patterns[bars[0].0].color;
        let _ = writeln!(js, "  {{ name: \"{name}\", color: {color}, bars: [");
        for (pat, from) in bars {
            let notes = demo.patterns[pat].notes.iter().filter(|n| (from..from + BAR).contains(&n.start));
            let _ = write!(js, "    [");
            for n in notes {
                let row = if name == "Drums" { 60 - n.ch as u32 } else { n.pitch as u32 };
                let step = |t: u32| (t as f32 * 16.0 / BAR as f32 * 100.0).round() / 100.0;
                let _ = write!(js, "[{},{},{row}],", step(n.start - from), step(n.len));
            }
            js.push_str("],\n");
        }
        js.push_str("  ] },\n");
    }
    js.push_str("];\nconst SOUNDS = [\n");
    for c in Cat::ALL.into_iter().filter(|c| *c != Cat::Sampler) {
        let names: Vec<_> = PRESETS.iter().filter(|p| p.cat == c).map(|p| p.name).collect();
        let _ = writeln!(js, "  [\"{}\", {}, {names:?}],", c.name(), c.color());
    }
    js.push_str("];\n");
    std::fs::write("docs/data.js", js).unwrap();
}
