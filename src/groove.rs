//! Ready-made drum grooves and the starter song.

use crate::inst::Engine;
use crate::model::*;
use crate::presets::find;

/// A groove is a set of (drum, preset to add if missing, steps). `X` accent, `x` hit, `o` ghost.
pub struct Groove {
    pub name: &'static str,
    pub bpm: f32,
    pub swing: f32,
    pub lanes: &'static [(usize, &'static str, &'static str)],
}

pub const GROOVES: &[Groove] = &[
    Groove {
        name: "House",
        bpm: 124.0,
        swing: 0.12,
        lanes: &[
            (0, "909 kick", "X...X...X...X..."),
            (2, "909 clap", "....X.......X..."),
            (3, "Closed hat", "x.o.x.o.x.o.x.oo"),
            (4, "909 open hat", "..x...x...x...x."),
        ],
    },
    Groove {
        name: "Hip-hop",
        bpm: 90.0,
        swing: 0.45,
        lanes: &[
            (0, "Dusty kick", "X..o..x...X..x.."),
            (1, "Dusty snare", "....X..o....X..o"),
            (3, "Closed hat", "x.x.x.x.x.x.x.xo"),
        ],
    },
    Groove {
        name: "Trap",
        bpm: 140.0,
        swing: 0.0,
        lanes: &[
            (0, "808 kick", "X.....x...x.....X..x......x....."),
            (2, "Clap", "........X...............X......."),
            (3, "808 hat", "x.x.x.x.x.xxx.x.x.x.x.x.x.ooxxXx"),
            (4, "Open hat", "..............x................."),
        ],
    },
    Groove {
        name: "Rock",
        bpm: 118.0,
        swing: 0.0,
        lanes: &[
            (0, "Studio kick", "X.....x.X.x....."),
            (1, "Studio snare", "....X.......X..o"),
            (3, "Closed hat", "X.x.X.x.X.x.X.x."),
        ],
    },
    Groove {
        name: "Drum and bass",
        bpm: 174.0,
        swing: 0.05,
        lanes: &[
            (0, "Studio kick", "X.........X....."),
            (1, "Studio snare", "....X..o.o..X..o"),
            (3, "Closed hat", "x.x.x.x.x.x.x.x."),
            (11, "Ride", "x...x...x...x..."),
        ],
    },
    Groove {
        name: "Reggaeton",
        bpm: 94.0,
        swing: 0.0,
        lanes: &[
            (0, "808 kick", "X...X...X...X..."),
            (1, "808 snare", "...x..x....x..x."),
            (3, "Closed hat", "x.x.x.x.x.x.x.x."),
            (12, "Conga", "......o...x...x."),
        ],
    },
    Groove {
        name: "Bossa",
        bpm: 128.0,
        swing: 0.0,
        lanes: &[
            (0, "Studio kick", "X..xX..xX..xX..x"),
            (7, "Rimshot", "x..x..x...x..x.."),
            (9, "Shaker", "xoxoxoxoxoxoxoxo"),
        ],
    },
    Groove {
        name: "Shuffle",
        bpm: 104.0,
        swing: 0.66,
        lanes: &[
            (0, "Studio kick", "X.....xoX......."),
            (1, "Studio snare", "..o.X..o.o..X..o"),
            (11, "Ride", "X..xX..xX..xX..x"),
        ],
    },
];

const GM: [u8; 15] = [36, 38, 39, 42, 46, 45, 50, 37, 56, 70, 49, 51, 63, 27, 54];

/// Writes a groove into a pattern. A drum kit channel gets the whole groove; otherwise each part
/// goes to a matching drum channel, which is added when missing. Returns false if slots ran out.
pub fn apply(p: &mut Project, pattern: usize, g: &Groove, kit: Option<u8>) -> bool {
    let len = p.patterns[pattern].len;
    let mut fits = true;
    for &(drum, preset, steps) in g.lanes {
        let (id, pitch) = match kit {
            Some(id) => (id, GM[drum]),
            None => {
                let hit = p.channels.iter().find(|c| c.engine == Engine::Drum && c.p[0] as usize == drum);
                match (hit.map(|c| c.id), p.free_id()) {
                    (Some(id), _) => (id, 60),
                    (None, Some(id)) => {
                        p.channels.push(find(preset).channel(id));
                        (id, 60)
                    }
                    _ => {
                        fits = false;
                        continue;
                    }
                }
            }
        };
        let notes = &mut p.patterns[pattern].notes;
        notes.retain(|n| !(n.ch == id && (kit.is_none() || n.pitch == pitch)));
        let steps = steps.as_bytes();
        for s in 0..len / STEP {
            let vel = match steps[s as usize % steps.len()] {
                b'X' => 1.0,
                b'x' => 0.78,
                b'o' => 0.4,
                _ => continue,
            };
            notes.push(Note { ch: id, start: s * STEP, len: STEP, pitch, vel });
        }
    }
    fits
}

/// The song that opens on first launch.
pub fn demo() -> Project {
    let mut p = Project { name: "Loose bricks".into(), bpm: 116.0, swing: 0.16, key: 9, scale: 2, progression: 2, ..Project::default() };
    let names = [
        ("909 kick", 0.0),
        ("909 clap", 0.0),
        ("Closed hat", 0.3),
        ("909 open hat", 0.3),
        ("Shaker", -0.4),
        ("Funk bass", 0.0),
        ("Suitcase", 0.0),
        ("Pluck", 0.0),
        ("String section", 0.0),
        ("Vibraphone", -0.15),
        ("Nylon guitar", 0.25),
        ("Concert grand", 0.0),
        ("Crash", -0.2),
    ];
    for (i, (n, pan)) in names.into_iter().enumerate() {
        let mut c = find(n).channel(i as u8);
        c.strip.pan = pan;
        p.channels.push(c);
    }
    let pump = [(5, 0.55), (6, 0.35), (7, 0.45), (8, 0.55)];
    for (i, v) in pump {
        p.channels[i].strip.pump = v;
    }
    p.channels[1].strip.vol = 0.8;
    p.channels[2].strip.vol = 0.8;
    p.channels[3].strip.vol = 0.7;
    p.channels[4].strip.vol = 0.74;
    p.channels[6].strip.vol = 0.64;
    p.channels[6].strip.low = -4.0;
    p.channels[6].strip.high = 4.0;
    p.channels[7].strip.high = 4.0;
    p.channels[7].strip.vol = 0.74;
    p.channels[8].strip.vol = 0.6;
    p.channels[8].strip.low = -5.0;
    p.channels[9].strip.vol = 0.78;
    p.channels[9].strip.delay = 0.3;
    p.channels[10].strip.vol = 0.66;
    p.channels[12].strip.vol = 0.56;

    let mut pats = vec![];
    let mut pat = |name: &str, color: u8, bars: u32| {
        pats.push(Pattern { len: bars * BAR, ..Pattern::new(name, color) });
        pats.len() - 1
    };
    let (beat, fill, bass, chords, arp, strings, hook, piano, crash) = (
        pat("Beat", 0, 1),
        pat("Fill", 0, 1),
        pat("Bass", 1, 4),
        pat("Chords", 2, 4),
        pat("Arp", 6, 4),
        pat("Strings", 5, 4),
        pat("Hook", 4, 4),
        pat("Piano", 2, 4),
        pat("Crash", 7, 1),
    );
    let mut put = |pt: usize, ch: u8, step: u32, len: f32, pitch: u8, vel: f32| {
        pats[pt].notes.push(Note { ch, start: step * STEP, len: (len * STEP as f32) as u32, pitch, vel });
    };
    for (pt, rows) in [
        (beat, ["X...X...X...X...", "....X.......X...", "x.o.x.o.x.o.x.oo", "..x...x...x...x.", "oxoooxoooxoooxoo"]),
        (fill, ["X...X...X.....x.", "....X.......X.xX", "x.o.x.o.x.oox.xx", "..x...x...x.....", "oxoooxoooxoooxoo"]),
    ] {
        for (ch, row) in rows.iter().enumerate() {
            for (s, c) in row.bytes().enumerate() {
                let v = match c {
                    b'X' => 0.95,
                    b'x' => 0.7,
                    b'o' => 0.38,
                    _ => continue,
                };
                put(pt, ch as u8, s as u32, 1.0, 60, v);
            }
        }
    }
    put(crash, 12, 0, 16.0, 60, 0.75);
    // F  G  Am  Em, two rows of the scale's most reliable loop.
    let roots = [29u8, 31, 33, 28];
    let voicings: [[u8; 4]; 4] = [[57, 60, 64, 67], [59, 62, 67, 69], [60, 64, 67, 71], [59, 62, 64, 67]];
    for b in 0..4u32 {
        let r = roots[b as usize];
        let at = b * 16;
        for (s, l, o, v) in
            [(0, 1.8, 0, 0.95), (3, 0.9, 12, 0.7), (6, 1.6, 0, 0.85), (8, 0.8, 0, 0.6), (10, 1.0, 12, 0.8), (11, 0.8, 7, 0.55), (14, 1.6, 10, 0.75)]
        {
            put(bass, 5, at + s, l, r + o, v);
        }
        let v = voicings[b as usize];
        for (i, n) in v.into_iter().enumerate() {
            put(chords, 6, at, 5.5, n, 0.62 + i as f32 * 0.03);
            put(chords, 6, at + 6, 1.5, n, 0.48);
            put(chords, 6, at + 11, 4.0, n, 0.55);
            put(strings, 8, at, 15.8, n + 12, 0.6);
        }
        put(strings, 8, at, 15.8, v[0], 0.55);
        for s in 0..16u32 {
            let seq = [0usize, 2, 1, 3, 2, 0, 3, 1];
            let n = v[seq[s as usize % 8]] + if s % 4 == 3 { 24 } else { 12 };
            put(arp, 7, at + s, 0.8, n, if s % 4 == 0 { 0.8 } else { 0.5 });
        }
        put(piano, 11, at, 15.0, r + 12, 0.6);
        put(piano, 11, at, 15.0, r + 24, 0.5);
        for (i, n) in v.into_iter().enumerate() {
            put(piano, 11, at + 2 + i as u32 * 2, 12.0 - i as f32 * 2.0, n + 12, 0.5 + 0.05 * i as f32);
        }
        put(piano, 11, at + 11, 5.0, v[3] + 12, 0.62);
        put(piano, 11, at + 13, 3.0, v[2] + 12, 0.5);
    }
    for (s, l, n, v) in [
        (0, 3.0, 76, 0.85), (3, 2.0, 72, 0.7), (6, 2.0, 74, 0.75), (8, 5.0, 76, 0.85), (14, 2.0, 79, 0.75),
        (16, 3.0, 74, 0.8), (19, 2.0, 71, 0.65), (22, 6.0, 69, 0.8), (30, 2.0, 71, 0.65),
        (32, 3.0, 72, 0.8), (35, 2.0, 76, 0.75), (38, 2.0, 79, 0.8), (40, 4.0, 81, 0.9), (46, 2.0, 79, 0.7),
        (48, 3.0, 76, 0.8), (51, 2.0, 74, 0.7), (54, 9.0, 71, 0.78),
    ] {
        put(hook, 9, s, l, n, v);
        if s % 8 == 0 || s % 16 == 6 {
            put(hook, 10, s, l + 2.0, n - 12, v * 0.8);
        }
    }
    p.patterns = pats;
    let names = ["Drums", "Bass", "Chords", "Arp", "Strings", "Hook", "Piano", "Crash"];
    for (t, n) in p.tracks.iter_mut().zip(names) {
        t.name = n.into();
    }
    let mut clip = |pattern: usize, track: usize, bar: u32, bars: u32| {
        p.clips.push(Clip { pattern, track, start: bar * BAR, len: bars * BAR });
    };
    clip(chords, 2, 0, 20);
    clip(arp, 3, 4, 4);
    clip(beat, 0, 4, 3);
    clip(fill, 0, 7, 1);
    clip(beat, 0, 8, 7);
    clip(fill, 0, 15, 1);
    clip(beat, 0, 16, 3);
    clip(fill, 0, 19, 1);
    clip(bass, 1, 8, 12);
    clip(hook, 5, 12, 8);
    clip(strings, 4, 16, 8);
    clip(crash, 7, 8, 1);
    clip(crash, 7, 16, 1);
    clip(piano, 6, 20, 8);
    clip(beat, 0, 28, 7);
    clip(fill, 0, 35, 1);
    clip(crash, 7, 28, 1);
    clip(bass, 1, 28, 8);
    clip(chords, 2, 28, 12);
    clip(arp, 3, 24, 12);
    clip(strings, 4, 32, 8);
    clip(hook, 5, 28, 8);
    clip(crash, 7, 36, 1);
    clip(piano, 6, 36, 4);
    p
}
