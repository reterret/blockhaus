//! The sound library.

use crate::inst::Engine;
use crate::model::{Channel, Strip};

pub struct Preset {
    pub name: &'static str,
    pub cat: Cat,
    pub engine: Engine,
    /// Parameter overrides on top of the engine defaults, by index.
    p: &'static [(usize, f32)],
    /// Suggested mixer settings: volume, reverb, delay, chorus.
    mix: [f32; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cat {
    Drums,
    Bass,
    Keys,
    Guitars,
    Mallets,
    Orchestra,
    Synths,
    Sampler,
}

impl Cat {
    pub const ALL: [Cat; 8] =
        [Cat::Drums, Cat::Bass, Cat::Keys, Cat::Guitars, Cat::Mallets, Cat::Orchestra, Cat::Synths, Cat::Sampler];
    pub fn name(self) -> &'static str {
        match self {
            Cat::Drums => "Drums",
            Cat::Bass => "Bass",
            Cat::Keys => "Keys",
            Cat::Guitars => "Guitars",
            Cat::Mallets => "Mallets",
            Cat::Orchestra => "Orchestra",
            Cat::Synths => "Synths",
            Cat::Sampler => "Sampler",
        }
    }
    pub fn color(self) -> u8 {
        self as u8
    }
}

const fn pr(name: &'static str, cat: Cat, engine: Engine, mix: [f32; 4], p: &'static [(usize, f32)]) -> Preset {
    Preset { name, cat, engine, p, mix }
}

use Cat::*;
use Engine as E;

pub static PRESETS: &[Preset] = &[
    // Drums: 0 type, 1 style, 2 tune, 3 decay, 4 tone, 5 snap, 6 drive, 7 width
    pr("Studio kick", Drums, E::Drum, [0.84, 0.0, 0.0, 0.0], &[(0, 0.0)]),
    pr("808 kick", Drums, E::Drum, [0.84, 0.0, 0.0, 0.0], &[(0, 0.0), (1, 1.0), (4, 0.3), (6, 0.3)]),
    pr("909 kick", Drums, E::Drum, [0.84, 0.0, 0.0, 0.0], &[(0, 0.0), (1, 2.0), (4, 0.6), (5, 0.6), (6, 0.35)]),
    pr("Dusty kick", Drums, E::Drum, [0.82, 0.0, 0.0, 0.0], &[(0, 0.0), (1, 3.0), (4, 0.3), (6, 0.4)]),
    pr("Studio snare", Drums, E::Drum, [0.78, 0.28, 0.0, 0.0], &[(0, 1.0)]),
    pr("808 snare", Drums, E::Drum, [0.76, 0.2, 0.0, 0.0], &[(0, 1.0), (1, 1.0)]),
    pr("909 snare", Drums, E::Drum, [0.76, 0.22, 0.0, 0.0], &[(0, 1.0), (1, 2.0), (4, 0.6)]),
    pr("Dusty snare", Drums, E::Drum, [0.76, 0.2, 0.0, 0.0], &[(0, 1.0), (1, 3.0), (4, 0.35), (6, 0.35)]),
    pr("Clap", Drums, E::Drum, [0.74, 0.32, 0.0, 0.0], &[(0, 2.0)]),
    pr("909 clap", Drums, E::Drum, [0.74, 0.28, 0.0, 0.0], &[(0, 2.0), (1, 2.0), (4, 0.6)]),
    pr("Closed hat", Drums, E::Drum, [0.66, 0.08, 0.0, 0.0], &[(0, 3.0)]),
    pr("808 hat", Drums, E::Drum, [0.64, 0.05, 0.0, 0.0], &[(0, 3.0), (1, 1.0)]),
    pr("Open hat", Drums, E::Drum, [0.62, 0.12, 0.0, 0.0], &[(0, 4.0)]),
    pr("909 open hat", Drums, E::Drum, [0.62, 0.12, 0.0, 0.0], &[(0, 4.0), (1, 2.0), (3, 0.8)]),
    pr("Low tom", Drums, E::Drum, [0.76, 0.25, 0.0, 0.0], &[(0, 5.0)]),
    pr("High tom", Drums, E::Drum, [0.76, 0.25, 0.0, 0.0], &[(0, 6.0)]),
    pr("Rimshot", Drums, E::Drum, [0.70, 0.3, 0.0, 0.0], &[(0, 7.0)]),
    pr("Cowbell", Drums, E::Drum, [0.62, 0.1, 0.0, 0.0], &[(0, 8.0)]),
    pr("Shaker", Drums, E::Drum, [0.62, 0.12, 0.0, 0.0], &[(0, 9.0)]),
    pr("Crash", Drums, E::Drum, [0.68, 0.25, 0.0, 0.0], &[(0, 10.0), (7, 0.8)]),
    pr("Ride", Drums, E::Drum, [0.64, 0.15, 0.0, 0.0], &[(0, 11.0)]),
    pr("Conga", Drums, E::Drum, [0.72, 0.25, 0.0, 0.0], &[(0, 12.0)]),
    pr("Finger snap", Drums, E::Drum, [0.72, 0.38, 0.0, 0.0], &[(0, 13.0)]),
    pr("Tambourine", Drums, E::Drum, [0.62, 0.15, 0.0, 0.0], &[(0, 14.0)]),
    pr("Studio kit", Drums, E::Kit, [0.8, 0.2, 0.0, 0.0], &[]),
    pr("808 kit", Drums, E::Kit, [0.8, 0.12, 0.0, 0.0], &[(0, 1.0)]),
    pr("909 kit", Drums, E::Kit, [0.8, 0.14, 0.0, 0.0], &[(0, 2.0), (4, 0.6)]),
    pr("Dusty kit", Drums, E::Kit, [0.8, 0.14, 0.0, 0.0], &[(0, 3.0), (5, 0.35)]),
    // Plucked: 0 body, 1 pick pos, 2 bright, 3 sustain, 4 mute, 5 noise, 6 second, 7 tune, 8 drive, 9 cab, 10 width, 11 release
    pr("Finger bass", Bass, E::Strings, [0.82, 0.04, 0.0, 0.0], &[(0, 5.0), (1, 0.4), (2, 0.42), (10, 0.05), (11, 0.09)]),
    pr("Pick bass", Bass, E::Strings, [0.8, 0.04, 0.0, 0.0], &[(0, 5.0), (1, 0.12), (2, 0.85), (5, 0.6), (8, 0.18), (10, 0.05), (11, 0.08)]),
    pr("Upright bass", Bass, E::Strings, [0.84, 0.16, 0.0, 0.0], &[(0, 3.0), (1, 0.55), (2, 0.4), (5, 0.45), (10, 0.12), (11, 0.12)]),
    pr("Muted bass", Bass, E::Strings, [0.84, 0.04, 0.0, 0.0], &[(0, 5.0), (1, 0.35), (2, 0.5), (4, 0.72), (10, 0.05), (11, 0.08)]),
    // Synth: 0 A, 1 B, 2 Bpitch, 3 mix, 4 uni, 5 det, 6 sub, 7 noise, 8 filt, 9 cut, 10 res, 11 env, 12-14 fADS,
    //        15-18 ADSR, 19 lfo, 20 lfo>cut, 21 lfo>pitch, 22 glide, 23 drive, 24 mono, 25 width
    pr("808 bass", Bass, E::Synth, [0.84, 0.0, 0.0, 0.0], &[(0, 4.0), (9, 1800.0), (10, 0.0), (11, 1.0), (13, 0.08), (14, 0.0), (15, 0.002), (16, 2.6), (17, 0.0), (18, 0.18), (22, 0.09), (23, 0.55), (24, 1.0)]),
    pr("Sub bass", Bass, E::Synth, [0.82, 0.0, 0.0, 0.0], &[(0, 3.0), (6, 0.3), (9, 420.0), (10, 0.0), (11, 0.5), (15, 0.004), (17, 0.95), (18, 0.08), (23, 0.15), (24, 1.0)]),
    pr("Reese", Bass, E::Synth, [0.76, 0.05, 0.0, 0.1], &[(1, 0.0), (2, 0.12), (3, 0.5), (4, 3.0), (5, 24.0), (6, 0.5), (9, 620.0), (10, 0.2), (11, 0.6), (15, 0.01), (17, 1.0), (18, 0.15), (19, 2.0), (20, 1.0), (22, 0.06), (23, 0.4), (24, 1.0), (25, 0.35)]),
    pr("Acid line", Bass, E::Synth, [0.7, 0.12, 0.25, 0.0], &[(0, 0.0), (9, 240.0), (10, 0.86), (11, 3.6), (13, 0.22), (14, 0.05), (16, 0.5), (17, 0.5), (18, 0.06), (22, 0.08), (23, 0.45), (24, 1.0)]),
    pr("Wobble", Bass, E::Synth, [0.72, 0.04, 0.0, 0.0], &[(1, 1.0), (2, -12.0), (3, 0.4), (4, 3.0), (5, 18.0), (6, 0.45), (9, 2600.0), (10, 0.45), (11, 0.0), (17, 1.0), (18, 0.08), (19, 6.0), (20, 4.2), (23, 0.6), (24, 1.0), (25, 0.4)]),
    pr("Funk bass", Bass, E::Synth, [0.76, 0.04, 0.0, 0.0], &[(1, 1.0), (2, -12.0), (3, 0.4), (6, 0.25), (9, 260.0), (10, 0.42), (11, 3.2), (13, 0.18), (14, 0.1), (16, 0.4), (17, 0.6), (18, 0.07), (23, 0.25), (24, 1.0)]),
    pr("FM bass", Bass, E::Fm, [0.78, 0.04, 0.0, 0.0], &[(0, 1.0), (1, 0.62), (2, 0.35), (3, 3.0), (4, 0.25), (5, 0.1), (6, 0.35), (7, 0.12), (9, 1.4), (10, 0.35), (11, 0.09), (12, 2.0)]),
    // Piano: 0 bright, 1 hammer, 2 sustain, 3 detune, 4 width, 5 board, 6 noise, 7 damper
    pr("Concert grand", Keys, E::Piano, [0.8, 0.26, 0.0, 0.0], &[]),
    pr("Bright grand", Keys, E::Piano, [0.76, 0.2, 0.0, 0.0], &[(0, 0.75), (1, 0.75)]),
    pr("Felt piano", Keys, E::Piano, [0.84, 0.36, 0.0, 0.0], &[(0, 0.16), (1, 0.15), (2, 0.8), (3, 1.8), (5, 0.6), (6, 0.8), (7, 0.24)]),
    pr("Honky-tonk", Keys, E::Piano, [0.76, 0.18, 0.0, 0.0], &[(0, 0.62), (1, 0.7), (2, 0.7), (3, 9.0)]),
    // EPiano: 0 tine, 1 bark, 2 decay, 3 tone, 4 trem, 5 rate, 6 offset, 7 damper
    pr("Suitcase", Keys, E::EPiano, [0.78, 0.2, 0.0, 0.25], &[]),
    pr("Stage tines", Keys, E::EPiano, [0.76, 0.18, 0.12, 0.35], &[(0, 0.8), (1, 0.2), (3, 0.8), (4, 0.15), (6, 0.2)]),
    pr("Reed piano", Keys, E::EPiano, [0.76, 0.16, 0.0, 0.0], &[(0, 0.1), (1, 0.85), (2, 0.6), (3, 0.6), (4, 0.25), (5, 5.6), (6, 0.75)]),
    pr("Jazz organ", Keys, E::Organ, [0.7, 0.16, 0.0, 0.0], &[(9, 0.6)]),
    pr("Gospel organ", Keys, E::Organ, [0.66, 0.24, 0.0, 0.0], &[(3, 0.9), (4, 0.6), (5, 0.7), (6, 0.4), (7, 0.5), (8, 0.8), (9, 0.0), (11, 1.0), (12, 0.45)]),
    pr("Soft organ", Keys, E::Organ, [0.74, 0.3, 0.0, 0.0], &[(0, 0.5), (1, 0.0), (2, 1.0), (3, 0.5), (9, 0.0), (10, 0.08), (12, 0.0)]),
    pr("Digital tines", Keys, E::Fm, [0.76, 0.26, 0.1, 0.4], &[]),
    pr("Steel guitar", Guitars, E::Strings, [0.78, 0.2, 0.0, 0.0], &[]),
    pr("Nylon guitar", Guitars, E::Strings, [0.8, 0.24, 0.0, 0.0], &[(0, 1.0), (1, 0.4), (2, 0.55), (5, 0.4)]),
    pr("Twelve string", Guitars, E::Strings, [0.74, 0.24, 0.0, 0.2], &[(2, 0.7), (6, 0.6), (7, 12.0), (10, 0.7)]),
    pr("Clean electric", Guitars, E::Strings, [0.76, 0.24, 0.12, 0.45], &[(0, 4.0), (1, 0.3), (2, 0.6), (9, 0.55)]),
    pr("Crunch electric", Guitars, E::Strings, [0.6, 0.16, 0.0, 0.0], &[(0, 4.0), (1, 0.22), (2, 0.6), (8, 0.36), (9, 1.0)]),
    pr("Lead electric", Guitars, E::Strings, [0.66, 0.24, 0.3, 0.0], &[(0, 4.0), (1, 0.18), (2, 0.8), (3, 2.0), (8, 0.88), (9, 1.0)]),
    pr("Palm mute", Guitars, E::Strings, [0.7, 0.1, 0.0, 0.0], &[(0, 4.0), (1, 0.15), (2, 0.8), (4, 0.62), (8, 0.72), (9, 1.0), (11, 0.06)]),
    pr("Harp", Guitars, E::Strings, [0.8, 0.4, 0.0, 0.0], &[(0, 2.0), (1, 0.7), (2, 0.62), (5, 0.12), (10, 0.8), (11, 1.2)]),
    // Mallet: 0 bar, 1 mallet, 2 ring, 3 noise, 4 motor, 5 rate, 6 width, 7 damper
    pr("Marimba", Mallets, E::Mallet, [0.8, 0.28, 0.0, 0.0], &[]),
    pr("Vibraphone", Mallets, E::Mallet, [0.8, 0.3, 0.0, 0.0], &[(0, 1.0), (1, 0.4), (3, 0.12), (4, 0.45), (7, 0.9)]),
    pr("Glockenspiel", Mallets, E::Mallet, [0.72, 0.36, 0.0, 0.0], &[(0, 2.0), (1, 0.75), (3, 0.2), (7, 1.6)]),
    pr("Kalimba", Mallets, E::Mallet, [0.8, 0.26, 0.15, 0.0], &[(0, 3.0), (1, 0.5), (3, 0.45), (7, 1.2)]),
    pr("Tubular bells", Mallets, E::Mallet, [0.76, 0.44, 0.0, 0.0], &[(0, 4.0), (1, 0.6), (3, 0.2), (7, 3.0)]),
    pr("Music box", Mallets, E::Mallet, [0.74, 0.34, 0.12, 0.0], &[(0, 5.0), (1, 0.7), (3, 0.35), (7, 2.0)]),
    pr("Steel pan", Mallets, E::Mallet, [0.76, 0.28, 0.0, 0.0], &[(0, 6.0), (1, 0.55)]),
    pr("Glass bowls", Mallets, E::Mallet, [0.76, 0.46, 0.2, 0.0], &[(0, 7.0), (1, 0.35), (3, 0.05), (2, 1.6), (7, 2.5)]),
    // Ensemble: 0 section, 1 attack, 2 release, 3 bright, 4 vib, 5 rate, 6 players, 7 spread, 8 breath, 9 vowel, 10 width
    pr("String section", Orchestra, E::Ensemble, [0.76, 0.42, 0.0, 0.0], &[]),
    pr("Short strings", Orchestra, E::Ensemble, [0.78, 0.36, 0.0, 0.0], &[(1, 0.02), (2, 0.16), (3, 0.62), (4, 0.15), (8, 0.55)]),
    pr("Solo violin", Orchestra, E::Ensemble, [0.74, 0.4, 0.08, 0.0], &[(0, 1.0), (1, 0.07), (2, 0.16), (3, 0.6), (4, 0.6), (8, 0.35)]),
    pr("Brass section", Orchestra, E::Ensemble, [0.74, 0.3, 0.0, 0.0], &[(0, 2.0), (1, 0.05), (2, 0.14), (3, 0.6), (4, 0.15), (6, 0.4), (7, 8.0), (10, 0.5)]),
    pr("Soft horns", Orchestra, E::Ensemble, [0.8, 0.42, 0.0, 0.0], &[(0, 2.0), (1, 0.14), (2, 0.3), (3, 0.2), (4, 0.12), (6, 0.4), (7, 6.0), (10, 0.5)]),
    pr("Choir ahs", Orchestra, E::Ensemble, [0.78, 0.48, 0.0, 0.0], &[(0, 3.0), (1, 0.16), (2, 0.45), (4, 0.45), (6, 0.9), (7, 14.0), (9, 0.0)]),
    pr("Choir oohs", Orchestra, E::Ensemble, [0.84, 0.48, 0.0, 0.0], &[(0, 3.0), (1, 0.2), (2, 0.5), (3, 0.35), (4, 0.4), (6, 0.9), (7, 14.0), (9, 1.0)]),
    pr("Flute", Orchestra, E::Ensemble, [0.76, 0.36, 0.06, 0.0], &[(0, 4.0), (1, 0.06), (2, 0.12), (4, 0.45), (8, 0.4)]),
    pr("Clarinet", Orchestra, E::Ensemble, [0.76, 0.32, 0.0, 0.0], &[(0, 5.0), (1, 0.05), (2, 0.1), (3, 0.35), (4, 0.15), (8, 0.2)]),
    pr("Tenor sax", Orchestra, E::Ensemble, [0.76, 0.28, 0.06, 0.0], &[(0, 6.0), (1, 0.05), (2, 0.1), (3, 0.5), (4, 0.4), (8, 0.35)]),
    pr("Super saw", Synths, E::Synth, [0.7, 0.3, 0.2, 0.0], &[(4, 7.0), (5, 28.0), (9, 9000.0), (10, 0.05), (11, 0.8), (15, 0.004), (17, 0.85), (18, 0.3), (23, 0.05), (25, 0.9)]),
    pr("Warm pad", Synths, E::Synth, [0.76, 0.42, 0.0, 0.3], &[(1, 2.0), (2, 0.1), (3, 0.4), (4, 5.0), (5, 18.0), (6, 0.15), (9, 900.0), (10, 0.1), (11, 1.4), (12, 1.2), (13, 2.0), (14, 0.6), (15, 0.6), (17, 0.9), (18, 1.2), (19, 1.0), (20, 0.6), (25, 1.0)]),
    pr("Air pad", Synths, E::Synth, [0.72, 0.5, 0.2, 0.4], &[(0, 3.0), (1, 0.0), (2, 12.0), (3, 0.35), (4, 5.0), (5, 22.0), (7, 0.12), (8, 1.0), (9, 2600.0), (10, 0.2), (11, 0.8), (12, 1.6), (15, 0.9), (17, 1.0), (18, 1.8), (25, 1.0)]),
    pr("Pluck", Synths, E::Synth, [0.86, 0.3, 0.35, 0.0], &[(1, 1.0), (2, 0.08), (3, 0.35), (4, 3.0), (5, 12.0), (9, 700.0), (10, 0.22), (11, 3.8), (13, 0.22), (14, 0.0), (16, 0.42), (17, 0.0), (18, 0.2)]),
    pr("Square lead", Synths, E::Synth, [0.68, 0.22, 0.32, 0.0], &[(0, 1.0), (1, 0.0), (3, 0.25), (9, 3200.0), (10, 0.2), (11, 1.0), (15, 0.005), (17, 0.9), (18, 0.12), (21, 9.0), (22, 0.08), (23, 0.25), (24, 1.0)]),
    pr("Chip lead", Synths, E::Synth, [0.6, 0.0, 0.2, 0.0], &[(0, 2.0), (8, 1.0), (9, 18000.0), (10, 0.0), (11, 0.0), (15, 0.001), (17, 0.7), (18, 0.03), (21, 7.0), (23, 0.0)]),
    pr("Sync stab", Synths, E::Synth, [0.8, 0.28, 0.25, 0.0], &[(1, 0.0), (2, 7.0), (3, 0.45), (4, 5.0), (5, 16.0), (9, 1200.0), (10, 0.3), (11, 2.6), (13, 0.25), (14, 0.1), (16, 0.35), (17, 0.1), (18, 0.2), (23, 0.3)]),
    pr("Noise riser", Synths, E::Synth, [0.6, 0.4, 0.1, 0.0], &[(4, 7.0), (5, 50.0), (7, 0.9), (9, 200.0), (10, 0.4), (11, 6.0), (12, 4.0), (13, 6.0), (14, 1.0), (15, 2.5), (17, 1.0), (18, 0.4)]),
    pr("FM bell", Synths, E::Fm, [0.7, 0.42, 0.15, 0.0], &[(0, 3.5), (1, 0.6), (2, 1.8), (3, 1.41), (4, 0.3), (5, 1.0), (6, 0.0), (7, 0.05), (9, 3.5), (10, 0.0), (11, 1.4), (12, 6.0)]),
    pr("Glass pad", Synths, E::Fm, [0.72, 0.5, 0.15, 0.35], &[(0, 2.0), (1, 0.38), (2, 4.0), (3, 5.0), (4, 0.2), (5, 2.0), (7, 0.55), (8, 0.7), (9, 4.0), (10, 0.75), (11, 1.6), (12, 14.0), (13, 0.3)]),
    pr("Your sample", Sampler, E::Sampler, [0.8, 0.0, 0.0, 0.0], &[]),
];

impl Preset {
    pub fn channel(&self, id: u8) -> Channel {
        let mut p = self.engine.defaults();
        for &(i, v) in self.p {
            p[i] = v;
        }
        let [vol, reverb, delay, chorus] = self.mix;
        Channel {
            id,
            name: self.name.into(),
            color: self.cat.color(),
            engine: self.engine,
            preset: self.name.into(),
            p,
            strip: Strip { vol, reverb, delay, chorus, ..Strip::default() },
            mute: false,
            solo: false,
            root: if self.cat == Cat::Bass { 36 } else { 60 },
            sample: None,
        }
    }
}

pub fn find(name: &str) -> &'static Preset {
    PRESETS.iter().find(|p| p.name == name).unwrap_or(&PRESETS[0])
}
