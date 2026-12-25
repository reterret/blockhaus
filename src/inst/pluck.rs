//! Plucked strings: a digital waveguide with two polarisations per string.

use super::{Ctx, NoteOn, ParamDef, lin, pct, pick};
use crate::dsp::*;

pub const BODIES: &[&str] = &["Steel", "Nylon", "Harp", "Upright", "Electric", "Bass DI"];

pub const PARAMS: &[ParamDef] = &[
    pick("Body", BODIES, 0.0),
    pct("Pick position", 0.25),
    pct("Brightness", 0.6),
    lin("Sustain", 0.05, 3.0, 1.0, "x"),
    pct("Palm mute", 0.0),
    pct("Attack noise", 0.3),
    pct("Second string", 0.0),
    lin("String tune", -12.0, 12.0, 0.0, "st"),
    pct("Amp drive", 0.0),
    pct("Cabinet", 0.0),
    pct("Width", 0.4),
    lin("Release", 0.02, 1.5, 0.12, "s"),
];

const MAX_LEN: usize = 4096;

struct Loop {
    buf: [f32; MAX_LEN],
    len: usize,
    i: usize,
    /// First-order allpass state for fractional tuning.
    ap_c: f32,
    ap_x: f32,
    ap_y: f32,
    lp: f32,
    lp_k: f32,
    g: f32,
}

impl Loop {
    fn new(f: f32, t: f32, damp: f32, sr: f32) -> Self {
        let lp_k = damp.clamp(0.0, 0.95);
        let w = std::f32::consts::TAU * f / sr;
        // Phase delay of y = (1-k)x + k*y1 at the fundamental, so the loop stays in tune.
        let lp_delay = (lp_k * w.sin()).atan2(1.0 - lp_k * w.cos()) / w;
        let period = (sr / f - lp_delay).clamp(4.0, (MAX_LEN - 2) as f32);
        let mut len = period as usize;
        let mut frac = period - len as f32;
        if frac < 0.3 {
            len -= 1;
            frac += 1.0;
        }
        // Compensate the filter's loss at the fundamental so `t` really is the decay time.
        let lp_gain = (1.0 - lp_k) / (1.0 - 2.0 * lp_k * w.cos() + lp_k * lp_k).sqrt();
        let g = (t60(t, sr).powf(sr / f) / lp_gain).min(0.99996);
        Loop {
            buf: [0.0; MAX_LEN],
            len,
            i: 0,
            ap_c: (1.0 - frac) / (1.0 + frac),
            ap_x: 0.0,
            ap_y: 0.0,
            lp: 0.0,
            lp_k,
            g,
        }
    }
    #[inline(always)]
    fn tick(&mut self, input: f32) -> f32 {
        let x = self.buf[self.i];
        let y = self.ap_c * (x - self.ap_y) + self.ap_x;
        self.ap_x = x;
        self.ap_y = y;
        self.lp = y + (self.lp - y) * self.lp_k;
        self.buf[self.i] = self.lp * self.g + input;
        self.i += 1;
        if self.i >= self.len {
            self.i = 0;
        }
        y
    }
}

pub struct Pluck {
    a: Loop,
    b: Loop,
    exc: usize,
    exc_len: usize,
    exc_b: usize,
    comb: Ring2,
    comb_d: usize,
    shape: Svf,
    noise: f32,
    noise_k: f32,
    noise_f: Svf,
    rng: Rng,
    gain: f32,
    mix_b: f32,
    pan: [[f32; 2]; 2],
    level: f32,
    released: bool,
    out_g: f32,
    out_k: f32,
}

/// Short inline delay used to notch harmonics at the picking point.
struct Ring2 {
    b: [f32; 1024],
    i: usize,
}

impl Pluck {
    pub fn new(n: NoteOn, cx: &Ctx) -> Self {
        let sr = cx.sr;
        let f = midi_hz(n.pitch).max(sr / (MAX_LEN - 8) as f32);
        let body = cx.p(0) as usize;
        let vel = n.vel;
        let mute = cx.p(4);
        // (sustain at C3, loop darkness, brightness scale, level)
        let (t, dark, hf, lvl) = match body {
            0 => (7.0, 0.16, 1.0, 1.0),
            1 => (4.0, 0.36, 0.55, 1.35),
            2 => (6.5, 0.22, 0.6, 1.2),
            3 => (2.6, 0.55, 0.28, 1.15),
            4 => (11.0, 0.14, 0.9, 1.0),
            _ => (8.0, 0.32, 0.42, 1.05),
        };
        let t = t * 2f32.powf(-(n.pitch - 48.0) / 22.0) * cx.p(3) * (1.0 - mute * 0.965);
        let bright = cx.p(2);
        let dark = (dark * (1.35 - bright * 0.8) + mute * 0.35).min(0.9) * (180.0 / (f + 120.0)).min(1.0).powf(0.25);
        let second = cx.p(6);
        let tune = cx.p(7);
        let fb = if second > 0.01 { f * 2f32.powf((tune + 0.05) / 12.0) } else { f * 1.0006 };
        let mut rng = Rng::new(n.seed);
        let a = Loop::new(f, t, dark, sr);
        let b = Loop::new(fb, t * if second > 0.01 { 0.9 } else { 0.45 }, dark, sr);
        let cut = (500.0 + 9000.0 * bright.powi(2) * hf) * (0.25 + 0.95 * vel) + f * 1.2;
        let exc_len = (sr / f) as usize;
        let w = cx.p(10);
        let side = (rng.uni() - 0.5) * 0.3 * w;
        Pluck {
            comb_d: ((sr / f * (0.04 + 0.46 * cx.p(1))) as usize).clamp(1, 1023),
            comb: Ring2 { b: [0.0; 1024], i: 0 },
            exc: 0,
            exc_len,
            exc_b: if second > 0.01 { (sr * 0.006 * rng.uni()) as usize } else { 0 },
            shape: Svf::new(cut * (1.0 - mute * 0.6), 0.6, sr),
            noise: cx.p(5) * vel,
            noise_k: t60(0.03, sr),
            noise_f: Svf::new(if body == 3 || body == 5 { 900.0 } else { 3200.0 }, 1.0, sr),
            gain: 0.36 * lvl * vel.powf(1.1),
            mix_b: if second > 0.01 { second } else { 0.4 },
            pan: [pan_gains(-0.55 * w + side), pan_gains(0.55 * w + side)],
            level: 1.0,
            released: false,
            out_g: 1.0,
            out_k: 1.0,
            a,
            b,
            rng,
        }
    }
    pub fn render(&mut self, out: &mut [[f32; 2]], _: &Ctx) {
        let mut peak = 0.0f32;
        let total = self.exc_len + self.exc_b;
        for o in out.iter_mut() {
            let mut ea = 0.0;
            let mut eb = 0.0;
            if self.exc < total + self.comb_d + 64 {
                let raw = if self.exc < self.exc_len {
                    // Triangle displacement plus finger noise.
                    let p = self.exc as f32 / self.exc_len as f32;
                    (1.0 - 2.0 * p) * 0.55 + self.rng.bi() * 0.75
                } else {
                    0.0
                };
                let c = &mut self.comb;
                c.b[c.i & 1023] = raw;
                let d = c.b[c.i.wrapping_sub(self.comb_d) & 1023];
                c.i = c.i.wrapping_add(1);
                let e = self.shape.lp(raw - d * 0.9);
                ea = e;
                eb = e;
                self.exc += 1;
            }
            let a = self.a.tick(ea);
            let b = self.b.tick(eb);
            self.noise *= self.noise_k;
            let nz = self.noise_f.bp(self.rng.bi()) * self.noise * 0.5;
            self.out_g *= self.out_k;
            let g = self.gain * self.out_g;
            let b = b * self.mix_b;
            peak = peak.max(a.abs()).max(b.abs());
            o[0] += (a * self.pan[0][0] + b * self.pan[1][0] + nz) * g;
            o[1] += (a * self.pan[0][1] + b * self.pan[1][1] + nz) * g;
        }
        self.level = lerp(self.level, peak, 0.2);
    }
    pub fn release(&mut self, cx: &Ctx) {
        if !self.released {
            self.released = true;
            self.out_k = t60(cx.p(11) * 2.0, cx.sr);
        }
    }
    pub fn alive(&self) -> bool {
        self.level * self.out_g > 2e-5
    }
}
