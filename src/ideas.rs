//! Musical shortcuts: chords, bass lines, arpeggios and melodies that fit the song's key, a
//! starting point for every style, and a layout for the finished song.

use crate::dsp::Rng;
use crate::groove::{self, GROOVES};
use crate::inst::Engine;
use crate::model::*;
use crate::presets::find;

/// Four chords, one per bar, as steps of the major scale that shares the song's notes. That way
/// every progression fits every key, major or minor.
pub struct Progression {
    pub name: &'static str,
    steps: [usize; 4],
    size: usize,
}

const fn prog(name: &'static str, steps: [usize; 4], size: usize) -> Progression {
    Progression { name, steps, size }
}

pub const PROGRESSIONS: [Progression; 9] = [
    prog("Pop", [0, 4, 5, 3], 3),
    prog("Sad", [5, 3, 0, 4], 3),
    prog("Hopeful", [3, 4, 5, 2], 4),
    prog("Dreamy", [3, 0, 4, 5], 4),
    prog("Soulful", [1, 4, 0, 5], 4),
    prog("Lo-fi", [3, 2, 1, 0], 5),
    prog("Epic", [5, 4, 3, 4], 3),
    prog("Dark", [5, 1, 2, 5], 3),
    prog("Bluesy", [0, 3, 0, 4], 4),
];

const MAJOR: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const FOUR_BARS: u32 = BAR * 4;

impl Pattern {
    /// Makes the pattern `len` long. When it gets longer, what was there repeats to fill it.
    pub fn resize(&mut self, len: u32) {
        let old = self.len;
        if len > old && self.notes.iter().all(|n| n.start < old) {
            let base = std::mem::take(&mut self.notes);
            for r in 0..len.div_ceil(old) {
                self.notes.extend(base.iter().map(|n| Note { start: n.start + r * old, ..*n }).filter(|n| n.start < len));
            }
        }
        self.len = len;
    }
    /// Gives a pattern that still has its stock name a telling one.
    fn christen(&mut self, name: String) {
        if self.name.strip_prefix("Pattern ").is_some_and(|n| n.parse::<u32>().is_ok()) {
            self.name = name;
        }
    }
}

/// Pitch class of the major scale that has the same notes as the song's key.
fn home(p: &Project) -> u8 {
    let up = match p.scale {
        0 | 1 | 6 => 0,
        4 => 10,
        5 => 5,
        _ => 3,
    };
    (p.key + up) % 12
}

/// Pitch class of the bass note for a bar.
fn root(p: &Project, bar: u32) -> u8 {
    (home(p) + MAJOR[PROGRESSIONS[p.progression].steps[bar as usize % 4]]) % 12
}

/// The chord for a bar, packed into the octave above `low` so chords flow into each other.
fn voicing(p: &Project, bar: u32, low: u8) -> Vec<u8> {
    let g = &PROGRESSIONS[p.progression];
    let step = g.steps[bar as usize % 4];
    // Ninth chords leave the root to the bass.
    let from = (g.size == 5) as usize;
    let mut v: Vec<u8> = (from..g.size)
        .map(|i| {
            let pc = (home(p) + MAJOR[(step + i * 2) % 7]) % 12;
            low + (pc + 120 - low) % 12
        })
        .collect();
    v.sort_unstable();
    v
}

/// Empties one sound's part of a pattern that is at least four bars long, ready for a new idea.
fn clear(p: &mut Project, pat: usize, ch: u8) -> u32 {
    if p.scale == 0 {
        p.scale = 1;
    }
    let t = &mut p.patterns[pat];
    t.notes.retain(|n| n.ch != ch);
    if t.len < FOUR_BARS {
        t.resize(FOUR_BARS);
    }
    t.len / BAR
}

fn low_sound(p: &Project, ch: u8) -> bool {
    p.channel(ch).is_some_and(|c| c.root < 48)
}

/// Sounds that swell or hold get long chords; the rest get a rhythm.
fn holds(c: &Channel) -> bool {
    match c.engine {
        Engine::Ensemble | Engine::Organ => true,
        Engine::Synth => c.p[15] > 0.05,
        _ => false,
    }
}

pub fn chords(p: &mut Project, pat: usize, ch: u8, progression: usize) {
    p.progression = progression.min(PROGRESSIONS.len() - 1);
    let bars = clear(p, pat, ch);
    let low = if low_sound(p, ch) { 43 } else { 55 };
    let hits: &[(u32, u32, f32)] =
        if p.channel(ch).is_some_and(holds) { &[(0, BAR - 4, 0.62)] } else { &[(0, 132, 0.68), (6, 36, 0.5), (11, 96, 0.58)] };
    for b in 0..bars {
        for pitch in voicing(p, b, low) {
            for &(s, len, vel) in hits {
                p.patterns[pat].notes.push(Note { ch, start: b * BAR + s * STEP, len, pitch, vel });
            }
        }
    }
    p.patterns[pat].christen(format!("{} chords", PROGRESSIONS[p.progression].name));
}

/// Leads into the next bar's root from one scale step below.
const LEAD: u8 = 100;
/// Step, length in steps, semitones above the root.
type Line = &'static [(u32, f32, u8)];
pub const BASS_LINES: [Line; 7] = [
    // Syncopated
    &[(0, 1.8, 0), (3, 0.9, 12), (6, 1.6, 0), (8, 0.8, 0), (10, 1.0, 12), (11, 0.8, 7), (14, 1.6, LEAD)],
    // Steady eighths
    &[(0, 1.7, 0), (2, 1.7, 0), (4, 1.7, 0), (6, 1.7, 0), (8, 1.7, 0), (10, 1.7, 0), (12, 1.7, 0), (14, 1.7, LEAD)],
    // Bouncing octaves
    &[(0, 1.4, 0), (2, 1.4, 12), (4, 1.4, 0), (6, 1.4, 12), (8, 1.4, 0), (10, 1.4, 12), (12, 1.4, 0), (14, 1.4, 12)],
    // Long and low
    &[(0, 9.5, 0), (10, 5.5, 0)],
    // Walking
    &[(0, 3.7, 0), (4, 3.7, 7), (8, 3.7, 12), (12, 3.7, LEAD)],
    // Rolling threes
    &[(0, 2.7, 0), (3, 2.7, 0), (6, 1.8, 7), (8, 2.7, 0), (11, 2.7, 0), (14, 1.8, LEAD)],
    // Root and fifth
    &[(0, 5.5, 0), (6, 1.8, 7), (8, 5.5, 7), (14, 1.8, 0)],
];

pub fn bass(p: &mut Project, pat: usize, ch: u8, line: usize) {
    let bars = clear(p, pat, ch);
    // E1 upwards for basses, an octave higher for anything else.
    let low = if low_sound(p, ch) { 28 } else { 40 };
    let at = |pc: u8| low + (pc + 120 - low) % 12;
    for b in 0..bars {
        let r = at(root(p, b));
        for &(s, len, up) in BASS_LINES[line % BASS_LINES.len()] {
            let pitch = if up == LEAD {
                let next = at(root(p, b + 1));
                (1..4).map(|d| next - d).find(|n| MAJOR.contains(&((n + 12 - home(p)) % 12))).unwrap_or(next)
            } else {
                r + up
            };
            let vel = if s == 0 { 0.92 } else if s % 4 == 0 { 0.8 } else { 0.68 };
            p.patterns[pat].notes.push(Note { ch, start: b * BAR + s * STEP, len: (len * STEP as f32) as u32, pitch, vel });
        }
    }
    p.patterns[pat].christen("Bass line".into());
}

pub fn arpeggio(p: &mut Project, pat: usize, ch: u8, kind: usize) {
    let bars = clear(p, pat, ch);
    let low = if low_sound(p, ch) { 43 } else { 62 };
    let (every, order): (u32, &[usize]) = [
        (1u32, &[0usize, 2, 1, 3, 2, 0, 3, 1][..]),
        (2, &[0, 1, 2, 3, 4, 3, 2, 1]),
        (1, &[0, 1, 2, 3]),
        (1, &[4, 3, 2, 1, 0, 1, 2, 3]),
        (2, &[0, 2, 1, 2, 3, 2, 1, 2]),
    ][kind % 5];
    for b in 0..bars {
        let v = voicing(p, b, low);
        for k in 0..16 / every {
            let i = order[k as usize % order.len()];
            let pitch = v[i % v.len()] + 12 * (i / v.len()) as u8;
            let vel = if k * every % 4 == 0 { 0.78 } else { 0.54 };
            p.patterns[pat].notes.push(Note { ch, start: b * BAR + k * every * STEP, len: every * STEP - 4, pitch, vel });
        }
    }
    p.patterns[pat].christen("Arpeggio".into());
}

/// A new tune for every `seed`: one rhythm and shape, stated, repeated and then answered.
pub fn melody(p: &mut Project, pat: usize, ch: u8, seed: u32) {
    const RHYTHMS: [&[(u32, u32)]; 7] = [
        &[(0, 3), (3, 3), (6, 2), (8, 6)],
        &[(0, 4), (4, 2), (6, 2), (8, 4), (12, 4)],
        &[(0, 2), (2, 2), (4, 4), (10, 2), (12, 4)],
        &[(0, 6), (6, 2), (8, 3), (11, 5)],
        &[(2, 2), (4, 2), (6, 4), (12, 2), (14, 2)],
        &[(0, 3), (3, 1), (4, 4), (8, 3), (11, 1), (12, 4)],
        &[(0, 8), (8, 2), (10, 2), (12, 4)],
    ];
    const ENDS: [&[(u32, u32)]; 3] = [&[(0, 3), (3, 3), (6, 10)], &[(0, 2), (2, 2), (4, 12)], &[(0, 4), (4, 2), (6, 9)]];
    let bars = clear(p, pat, ch);
    let mut rng = Rng::new(seed.wrapping_mul(7919).wrapping_add(17));
    for _ in 0..8 {
        rng.uni();
    }
    let mut roll = |n: usize| ((rng.uni() * n as f32) as usize).min(n - 1);
    let low = if low_sound(p, ch) { 43 } else { 66 };
    // Five-note scale: nothing in it clashes with any of the chords.
    let ladder: Vec<u8> = (low..low + 21).filter(|n| [0, 2, 4, 7, 9].contains(&((n + 12 - home(p)) % 12))).collect();
    let top = ladder.len() as i32 - 1;
    let theme = RHYTHMS[roll(RHYTHMS.len())];
    let end = ENDS[roll(ENDS.len())];
    let shape: Vec<i32> = (0..8).map(|_| [-2, -1, -1, 1, 1, 2][roll(6)]).collect();
    let mut i = top / 2;
    for b in 0..bars {
        let last = b % 4 == 3;
        let chord: Vec<u8> = voicing(p, b, 60).iter().map(|n| n % 12).collect();
        // Every bar starts on a note of its chord, close to where the tune already is.
        i = (0..=top).filter(|k| chord.contains(&(ladder[*k as usize] % 12))).min_by_key(|k| (k - i).abs()).unwrap_or(i);
        for (k, &(s, len)) in if last { end } else { theme }.iter().enumerate() {
            if k > 0 {
                let d = if last { -shape[k % 8].signum() } else { shape[k % 8] };
                i += if (0..=top).contains(&(i + d)) { d } else { -d };
                i = i.clamp(0, top);
            }
            let vel = if s % 8 == 0 { 0.84 } else if s % 4 == 0 { 0.74 } else { 0.64 };
            p.patterns[pat].notes.push(Note { ch, start: b * BAR + s * STEP, len: len * STEP - 6, pitch: ladder[i as usize], vel });
        }
    }
    p.patterns[pat].christen("Melody".into());
}

/// Drops a groove in, taking its tempo and feel along when the song is still empty.
pub fn beat(p: &mut Project, pat: usize, g: usize, kit: Option<u8>) -> bool {
    let g = &GROOVES[g];
    if p.patterns.iter().all(|t| t.notes.is_empty()) {
        (p.bpm, p.swing) = (g.bpm, g.swing);
    }
    let need = g.lanes.iter().map(|l| l.2.len() as u32).max().unwrap_or(16) * STEP;
    if p.patterns[pat].len < need {
        p.patterns[pat].resize(need);
    }
    p.patterns[pat].christen(format!("{} beat", g.name));
    groove::apply(p, pat, g, kit)
}

/// What goes with each groove: key, scale, progression, bass line, and the sounds.
struct Band {
    key: u8,
    scale: usize,
    chords: usize,
    line: usize,
    seed: u32,
    /// Bass, chords, lead.
    sounds: [&'static str; 3],
}

const BANDS: [Band; 8] = [
    Band { key: 9, scale: 2, chords: 2, line: 2, seed: 3, sounds: ["Funk bass", "Suitcase", "Pluck"] },
    Band { key: 2, scale: 2, chords: 5, line: 6, seed: 5, sounds: ["Upright bass", "Felt piano", "Vibraphone"] },
    Band { key: 1, scale: 2, chords: 1, line: 3, seed: 2, sounds: ["808 bass", "Air pad", "Music box"] },
    Band { key: 7, scale: 1, chords: 0, line: 1, seed: 6, sounds: ["Pick bass", "Crunch electric", "Lead electric"] },
    Band { key: 5, scale: 2, chords: 6, line: 3, seed: 8, sounds: ["Reese", "Warm pad", "Digital tines"] },
    Band { key: 11, scale: 2, chords: 1, line: 5, seed: 4, sounds: ["808 bass", "Nylon guitar", "Steel pan"] },
    Band { key: 5, scale: 1, chords: 4, line: 6, seed: 7, sounds: ["Upright bass", "Nylon guitar", "Flute"] },
    Band { key: 0, scale: 1, chords: 8, line: 4, seed: 9, sounds: ["Finger bass", "Jazz organ", "Tenor sax"] },
];

/// A complete little song in the style of a groove, ready to be changed.
pub fn starter(style: usize) -> Project {
    let style = style % BANDS.len();
    let b = &BANDS[style];
    let mut p = Project { name: format!("My {} song", GROOVES[style].name.to_lowercase()), key: b.key, scale: b.scale, ..Project::default() };
    beat(&mut p, 0, style, None);
    p.patterns[0].name = "Beat".into();
    for (i, (name, color)) in [("Bass", 1), ("Chords", 2), ("Melody", 5)].into_iter().enumerate() {
        let id = p.free_id().unwrap_or(0);
        p.channels.push(find(b.sounds[i]).channel(id));
        p.patterns.push(Pattern::new(name, color));
        match i {
            0 => {
                p.progression = b.chords;
                bass(&mut p, 1, id, b.line);
            }
            1 => chords(&mut p, 2, id, b.chords),
            _ => melody(&mut p, 3, id, b.seed),
        }
    }
    let n = p.channels.len();
    // The tune sits on top; everything else makes a little room for it.
    p.channels[n - 2].strip.vol *= 0.85;
    p.channels[n - 1].strip.reverb = p.channels[n - 1].strip.reverb.max(0.25);
    p.channels[n - 1].strip.delay = p.channels[n - 1].strip.delay.max(0.18);
    arrange(&mut p);
    p
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    Drums,
    Bass,
    Chords,
    Melody,
}

/// What a pattern mostly does, or `None` if it is empty.
pub fn part(p: &Project, pat: usize) -> Option<Part> {
    let t = &p.patterns[pat];
    let notes: Vec<&Note> = t.notes.iter().filter(|n| n.start < t.len).collect();
    if notes.is_empty() {
        return None;
    }
    let drums = notes.iter().filter(|n| p.channel(n.ch).is_some_and(|c| c.engine.is_drum())).count();
    if drums * 2 > notes.len() {
        return Some(Part::Drums);
    }
    let mean = notes.iter().map(|n| n.pitch as usize).sum::<usize>() / notes.len();
    if mean < 48 {
        return Some(Part::Bass);
    }
    let mut starts: Vec<u32> = notes.iter().map(|n| n.start).collect();
    starts.sort_unstable();
    starts.dedup();
    Some(if notes.len() >= starts.len() * 2 { Part::Chords } else { Part::Melody })
}

/// Lays every pattern that has notes out as a song: it builds up, takes a breath and comes back
/// in full. Replaces the current layout. Returns false when there is nothing to lay out.
pub fn arrange(p: &mut Project) -> bool {
    use Part::*;
    // Which blocks of the song each part plays in, and the section each block belongs to.
    let plan = |part: Part| -> [bool; 8] {
        let s = match part {
            Chords => "xxxxxxxx",
            Drums => ".xxx.xx.",
            Bass => "..xx.xxx",
            Melody => "...xxxx.",
        };
        std::array::from_fn(|i| s.as_bytes()[i] == b'x')
    };
    const SECTION: [usize; 8] = [0, 0, 0, 0, 1, 1, 1, 2];
    let mut parts: Vec<(usize, Part)> = (0..p.patterns.len()).filter_map(|i| part(p, i).map(|k| (i, k))).collect();
    if parts.is_empty() {
        return false;
    }
    parts.sort_by_key(|(_, k)| *k as usize);
    let block = parts.iter().map(|(i, _)| p.patterns[*i].len).max().unwrap_or(BAR).max(FOUR_BARS).div_ceil(BAR) * BAR;
    let mut on: Vec<[bool; 8]> = parts
        .iter()
        .enumerate()
        .map(|(n, (_, k))| {
            // Several patterns for one part take turns, section by section.
            let peers = parts.iter().filter(|x| x.1 == *k).count().min(3);
            let me = parts[..n].iter().filter(|x| x.1 == *k).count() % peers;
            let row = plan(*k);
            std::array::from_fn(|b| row[b] && SECTION[b] % peers == me)
        })
        .collect();
    // A pattern whose turn never came joins in for the big finish, and no block stays silent.
    for row in &mut on {
        if row.iter().all(|x| !x) {
            row[6] = true;
        }
    }
    for b in 0..8 {
        if on.iter().all(|r| !r[b]) {
            on[0][b] = true;
        }
    }
    p.clips.clear();
    while p.tracks.len() < parts.len() {
        let n = p.tracks.len() + 1;
        p.tracks.push(Track { name: format!("Track {n}"), mute: false });
    }
    for (track, ((pattern, _), row)) in parts.iter().zip(&on).enumerate() {
        p.tracks[track] = Track { name: p.patterns[*pattern].name.clone(), mute: false };
        let mut b = 0;
        while b < 8 {
            let run = row[b..].iter().take_while(|x| **x).count();
            if run > 0 {
                p.clips.push(Clip { pattern: *pattern, track, start: b as u32 * block, len: run as u32 * block });
            }
            b += run.max(1);
        }
    }
    true
}
