//! Struck bars, bells and pans, built from their measured mode ratios.

use super::{Ctx, NoteOn, ParamDef, lin, pct, pick};
use crate::dsp::*;

pub const PARAMS: &[ParamDef] = &[
    pick("Bar", &["Marimba", "Vibraphone", "Glockenspiel", "Kalimba", "Tubular bell", "Music box", "Steel pan", "Glass"], 0.0),
    pct("Mallet", 0.45),
    lin("Ring", 0.1, 3.0, 1.0, "x"),
    pct("Strike noise", 0.3),
    pct("Motor", 0.0),
    lin("Motor rate", 0.5, 9.0, 5.0, "Hz"),
    pct("Width", 0.5),
    lin("Damper", 0.03, 3.0, 0.6, "s"),
];

/// (frequency ratio, amplitude, decay relative to the fundamental)
type Mode = (f32, f32, f32);

fn modes(kind: usize) -> (&'static [Mode], f32, f32) {
    // Second and third values: decay of middle C in seconds, output level.
    match kind {
        0 => (&[(1.0, 1.0, 1.0), (3.98, 0.28, 0.28), (9.2, 0.16, 0.1), (16.3, 0.05, 0.06), (1.003, 0.3, 0.8)], 1.5, 0.95),
        1 => (&[(1.0, 1.0, 1.0), (4.0, 0.22, 0.4), (10.0, 0.13, 0.14), (17.8, 0.04, 0.08), (1.0015, 0.35, 0.9)], 7.0, 0.62),
        2 => (&[(1.0, 1.0, 1.0), (2.756, 0.42, 0.6), (5.404, 0.26, 0.4), (8.933, 0.13, 0.25), (1.002, 0.3, 0.85)], 4.5, 0.5),
        3 => (&[(1.0, 1.0, 1.0), (2.01, 0.12, 0.5), (5.42, 0.3, 0.16), (6.31, 0.2, 0.13), (14.7, 0.08, 0.05), (0.998, 0.3, 0.8)], 2.4, 0.85),
        4 => (
            &[(0.5, 0.3, 1.2), (1.0, 0.85, 1.0), (1.19, 0.45, 0.8), (1.5, 0.5, 0.7), (2.0, 0.75, 0.75), (2.52, 0.3, 0.5), (3.01, 0.32, 0.45), (4.03, 0.28, 0.35), (5.4, 0.18, 0.25), (6.8, 0.1, 0.18), (2.004, 0.4, 0.7)],
            8.0,
            0.32,
        ),
        5 => (&[(1.0, 1.0, 1.0), (2.0, 0.2, 0.7), (6.27, 0.36, 0.3), (17.5, 0.12, 0.12), (1.0025, 0.35, 0.9), (3.01, 0.08, 0.5)], 3.0, 0.62),
        6 => (&[(1.0, 1.0, 1.0), (2.002, 0.7, 0.7), (3.01, 0.34, 0.5), (4.02, 0.26, 0.4), (5.1, 0.14, 0.3), (1.006, 0.35, 0.8), (6.2, 0.1, 0.2)], 1.6, 0.6),
        _ => (&[(1.0, 1.0, 1.0), (2.32, 0.3, 0.7), (4.25, 0.24, 0.5), (6.63, 0.16, 0.35), (9.38, 0.1, 0.25), (1.004, 0.5, 1.1)], 5.0, 0.55),
    }
}

pub struct Mallet {
    bank: Bank,
    noise: f32,
    noise_k: f32,
    f: Svf,
    rng: Rng,
    gain: f32,
    ramp: f32,
    check: u8,
    live: bool,
}

impl Mallet {
    pub fn new(n: NoteOn, cx: &Ctx) -> Self {
        let sr = cx.sr;
        let (m, ring, level) = modes(cx.p(0) as usize);
        let f0 = midi_hz(n.pitch);
        let mut rng = Rng::new(n.seed);
        let mut bank = Bank::new();
        let base = ring * cx.p(2) * 2f32.powf(-(n.pitch - 60.0) / 26.0);
        let fc = 500.0 + 9000.0 * cx.p(1) * (0.3 + 0.7 * n.vel) + f0 * 0.8;
        for &(r, a, d) in m {
            let f = f0 * r;
            let soft = (-(f / fc)).exp() / (-(f0 / fc)).exp();
            bank.add(f, a * soft, base * d, rng.bi() * cx.p(6), sr);
        }
        Mallet {
            bank,
            noise: cx.p(3) * n.vel,
            noise_k: t60(0.018, sr),
            f: Svf::new((f0 * 2.5).clamp(500.0, 6000.0), 1.2, sr),
            rng,
            gain: 0.5 * level * n.vel.powf(1.3),
            ramp: 0.0,
            check: 0,
            live: true,
        }
    }
    pub fn render(&mut self, out: &mut [[f32; 2]], _: &Ctx) {
        let mut tmp = [[0.0f32; 2]; 64];
        for chunk in out.chunks_mut(64) {
            let t = &mut tmp[..chunk.len()];
            t.fill([0.0; 2]);
            self.bank.render(t, 1.0);
            for (o, x) in chunk.iter_mut().zip(t) {
                self.ramp += (1.0 - self.ramp) * 0.05;
                self.noise *= self.noise_k;
                let nz = self.f.bp(self.rng.bi()) * self.noise;
                o[0] += (x[0] * self.ramp + nz) * self.gain;
                o[1] += (x[1] * self.ramp + nz) * self.gain;
            }
        }
        self.check = self.check.wrapping_add(1);
        if self.check.is_multiple_of(16) {
            self.live = self.bank.alive();
        }
    }
    pub fn release(&mut self, cx: &Ctx) {
        self.bank.damp(cx.p(7) * 2.0, cx.sr);
    }
    pub fn alive(&self) -> bool {
        self.live
    }
}
