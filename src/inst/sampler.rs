//! Plays back recorded or imported audio at any pitch.

use super::{Ctx, NoteOn, ParamDef, exp, lin, pct, pick};
use crate::dsp::*;

pub const PARAMS: &[ParamDef] = &[
    lin("Root key", 24.0, 96.0, 60.0, "key"),
    lin("Fine tune", -12.0, 12.0, 0.0, "st"),
    pct("Start", 0.0),
    pct("End", 1.0),
    pick("Play", &["Whole sample", "While held", "Loop"], 0.0),
    exp("Attack", 0.001, 2.0, 0.002, "s"),
    exp("Release", 0.005, 4.0, 0.05, "s"),
    exp("Tone", 200.0, 20000.0, 20000.0, "Hz"),
    pick("Direction", &["Forward", "Reverse"], 0.0),
];

/// Stereo audio at its original rate.
#[derive(Clone, Debug)]
pub struct Sample {
    pub name: String,
    pub rate: f32,
    pub data: Vec<[f32; 2]>,
}

/// Compared on every frame of the UI, so identical buffers must be cheap.
impl PartialEq for Sample {
    fn eq(&self, o: &Self) -> bool {
        std::ptr::eq(self, o) || (self.name == o.name && self.rate == o.rate && self.data == o.data)
    }
}

pub struct Player {
    pos: f64,
    step: f64,
    env: Env,
    f: [Svf; 2],
    vel: f32,
    done: bool,
}

impl Player {
    pub fn new(n: NoteOn, cx: &Ctx) -> Self {
        let rate = cx.sample.map_or(cx.sr, |s| s.rate);
        let len = cx.sample.map_or(0, |s| s.data.len()) as f64;
        let rev = cx.p(8) > 0.5;
        let step = (rate / cx.sr) as f64 * 2f64.powf(((n.pitch - cx.p(0).round() + cx.p(1)) / 12.0) as f64);
        Player {
            pos: len * if rev { cx.p(3) } else { cx.p(2) } as f64 - if rev { 1.0 } else { 0.0 },
            step: if rev { -step } else { step },
            env: Env::new(cx.p(5), 0.1, 1.0, cx.p(6), cx.sr),
            f: [Svf::new(cx.p(7), 0.7, cx.sr); 2],
            vel: n.vel,
            done: len < 4.0,
        }
    }
    pub fn render(&mut self, out: &mut [[f32; 2]], cx: &Ctx) {
        let Some(s) = cx.sample else {
            self.done = true;
            return;
        };
        let n = s.data.len() as f64;
        let (a, b) = (n * cx.p(2) as f64, (n * cx.p(3) as f64).max(n * cx.p(2) as f64 + 4.0).min(n));
        let looped = cx.p(4) as usize == 2;
        for o in out {
            if self.pos >= b || self.pos < a {
                if looped && b - a > 32.0 {
                    self.pos = a + (self.pos - a).rem_euclid(b - a);
                } else if self.pos < a && self.step > 0.0 {
                    self.pos = a;
                } else {
                    self.done = true;
                    return;
                }
            }
            let i = self.pos as isize;
            let t = (self.pos - i as f64) as f32;
            let at = |k: isize| s.data.get((i + k).max(0) as usize).copied().unwrap_or([0.0; 2]);
            let (p0, p1, p2, p3) = (at(-1), at(0), at(1), at(2));
            let g = self.env.tick() * self.vel;
            for ch in 0..2 {
                // Catmull-Rom interpolation keeps repitched audio clean.
                let c1 = 0.5 * (p2[ch] - p0[ch]);
                let c2 = p0[ch] - 2.5 * p1[ch] + 2.0 * p2[ch] - 0.5 * p3[ch];
                let c3 = 0.5 * (p3[ch] - p0[ch]) + 1.5 * (p1[ch] - p2[ch]);
                let y = ((c3 * t + c2) * t + c1) * t + p1[ch];
                o[ch] += self.f[ch].lp(y) * g;
            }
            self.pos += self.step;
        }
    }
    pub fn release(&mut self, cx: &Ctx) {
        if cx.p(4) as usize != 0 {
            self.env.release();
        }
    }
    pub fn alive(&self) -> bool {
        !self.done && self.env.alive()
    }
}
