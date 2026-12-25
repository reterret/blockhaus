//! Sustained sections: strings, brass, choir and winds. Each "player" drifts on their own.

use super::{Ctx, NoteOn, ParamDef, exp, lin, pct, pick};
use crate::dsp::*;

pub const PARAMS: &[ParamDef] = &[
    pick("Section", &["Strings", "Solo string", "Brass", "Choir", "Flute", "Clarinet", "Sax"], 0.0),
    exp("Attack", 0.005, 2.0, 0.12, "s"),
    exp("Release", 0.03, 4.0, 0.35, "s"),
    pct("Brightness", 0.5),
    pct("Vibrato", 0.4),
    lin("Vibrato rate", 2.0, 8.0, 5.2, "Hz"),
    pct("Players", 0.7),
    lin("Spread", 0.0, 30.0, 11.0, "ct"),
    pct("Breath and bow", 0.3),
    pct("Vowel", 0.2),
    pct("Width", 0.8),
];

const PLAYERS: usize = 7;

/// Formant tables for ah, eh, ee, oh, oo: (Hz, gain) x4.
const VOWELS: [[(f32, f32); 4]; 5] = [
    [(720.0, 1.0), (1180.0, 0.55), (2700.0, 0.22), (3500.0, 0.12)],
    [(530.0, 1.0), (1750.0, 0.40), (2550.0, 0.24), (3500.0, 0.11)],
    [(300.0, 1.0), (2150.0, 0.30), (2950.0, 0.22), (3700.0, 0.12)],
    [(450.0, 1.0), (830.0, 0.50), (2650.0, 0.12), (3400.0, 0.07)],
    [(325.0, 1.0), (700.0, 0.28), (2550.0, 0.07), (3400.0, 0.04)],
];

pub struct Ensemble {
    kind: usize,
    n: usize,
    ph: [f32; PLAYERS],
    det: [f32; PLAYERS],
    drift: [f32; PLAYERS],
    vib_ph: [f32; PLAYERS],
    vib_r: [f32; PLAYERS],
    pan: [[f32; 2]; PLAYERS],
    late: [f32; PLAYERS],
    dt: f32,
    env: Env,
    f: [[Svf; 4]; 2],
    tone: [Svf; 2],
    noise: Svf,
    rng: Rng,
    vel: f32,
    t: f32,
    scoop: f32,
}

impl Ensemble {
    pub fn new(n: NoteOn, cx: &Ctx) -> Self {
        let sr = cx.sr;
        let kind = cx.p(0) as usize;
        let mut rng = Rng::new(n.seed);
        let solo = matches!(kind, 1 | 4 | 5 | 6);
        let players = if solo { 1 } else { (2.0 + cx.p(6) * (PLAYERS - 2) as f32).round() as usize };
        let mut e = Ensemble {
            kind,
            n: players,
            ph: [0.0; PLAYERS],
            det: [1.0; PLAYERS],
            drift: [0.0; PLAYERS],
            vib_ph: [0.0; PLAYERS],
            vib_r: [1.0; PLAYERS],
            pan: [[1.0; 2]; PLAYERS],
            late: [0.0; PLAYERS],
            dt: midi_hz(n.pitch) / sr,
            env: Env::new(cx.p(1) * lerp(1.4, 0.8, n.vel), 0.4, 0.92, cx.p(2), sr),
            f: [[Svf::default(); 4]; 2],
            tone: [Svf::default(); 2],
            noise: Svf::new((midi_hz(n.pitch) * 2.0).clamp(600.0, 5000.0), 1.4, sr),
            rng: Rng::new(n.seed ^ 77),
            vel: n.vel,
            t: 0.0,
            scoop: if kind == 2 { 0.35 } else if solo { 0.12 } else { 0.0 },
        };
        for i in 0..players {
            let spread = if players > 1 { i as f32 / (players - 1) as f32 * 2.0 - 1.0 } else { 0.0 };
            e.ph[i] = if solo { 0.0 } else { rng.uni() };
            e.det[i] = 2f32.powf(if solo { 0.0 } else { cx.p(7) * (spread * 0.7 + rng.bi() * 0.3) / 1200.0 });
            e.vib_ph[i] = rng.uni();
            e.vib_r[i] = 0.88 + 0.24 * rng.uni();
            e.pan[i] = pan_gains(spread * cx.p(10));
            e.late[i] = if solo { 0.0 } else { rng.uni() * 0.035 };
        }
        e
    }

    pub fn render(&mut self, out: &mut [[f32; 2]], cx: &Ctx) {
        let sr = cx.sr;
        let kind = self.kind;
        let f0 = self.dt * sr;
        let bright = cx.p(3);
        let env_now = self.env.v;
        // Slow parameters are refreshed once per block.
        for ch in 0..2 {
            match kind {
                0 | 1 => {
                    let set = [(290.0, 2.0), (520.0, 1.8), (1150.0, 1.4), (2900.0, 1.2)];
                    for (f, (hz, q)) in self.f[ch].iter_mut().zip(set) {
                        f.set(hz, q, sr);
                    }
                    let cut = (900.0 + 6500.0 * bright + f0) * (0.45 + 0.55 * self.vel) * (0.55 + 0.45 * env_now);
                    self.tone[ch].set(cut, 0.6, sr);
                }
                3 => {
                    let v = cx.p(9) * 4.0;
                    let (a, t) = ((v as usize).min(3), v - (v as usize).min(3) as f32);
                    let shift = if f0 > 330.0 { 1.12 } else { 1.0 };
                    for (k, f) in self.f[ch].iter_mut().enumerate() {
                        let hz = lerp(VOWELS[a][k].0, VOWELS[a + 1][k].0, t) * shift;
                        f.set(if k == 0 { hz.max(f0) } else { hz }, 5.0 + 2.0 * k as f32, sr);
                    }
                    self.tone[ch].set(1200.0 + 9000.0 * bright, 0.6, sr);
                }
                2 => {
                    // Brass gets brighter as it gets louder.
                    let cut = f0 * 1.3 + (400.0 + 7000.0 * bright) * (env_now * self.vel).powf(1.6);
                    self.tone[ch].set(cut, 0.85, sr);
                    self.f[ch][0].set(1300.0, 1.2, sr);
                }
                5 => {
                    self.f[ch][0].set(1500.0, 1.5, sr);
                    self.tone[ch].set(f0 * 2.0 + 700.0 + 5000.0 * bright * self.vel, 0.6, sr);
                }
                6 => {
                    for (f, (hz, q)) in self.f[ch].iter_mut().zip([(560.0, 2.2), (1350.0, 2.2), (2500.0, 2.0), (3800.0, 1.6)]) {
                        f.set(hz, q, sr);
                    }
                    self.tone[ch].set(f0 * 1.5 + 900.0 + 6000.0 * bright * self.vel * (0.4 + 0.6 * env_now), 0.6, sr);
                }
                _ => {}
            }
        }
        let vib = cx.p(4) * 0.011;
        let vr = cx.p(5) / sr;
        let breath = cx.p(8);
        let norm = 1.0 / (self.n as f32).sqrt();
        let len = out.len() as f32;
        // Vibrato fades in like a player settling into the note.
        let vfade = ((self.t - 0.18) * 2.2).clamp(0.0, 1.0);
        let mut incs = [0.0; PLAYERS];
        for i in 0..self.n {
            self.drift[i] += (self.rng.bi() * 0.0035 - self.drift[i]) * 0.012;
            self.vib_ph[i] = (self.vib_ph[i] + vr * self.vib_r[i] * len).fract();
            let m = 1.0 + fsin(self.vib_ph[i]) * vib * vfade + self.drift[i];
            incs[i] = self.dt * self.det[i] * m * 2f32.powf(-self.scoop / 12.0);
        }
        self.scoop *= (-len / (sr * 0.045)).exp();
        let trem = 1.0 + fsin(self.vib_ph[0]) * cx.p(4) * 0.12 * vfade;
        for o in out {
            self.t += 1.0 / sr;
            let mut x = [0.0f32; 2];
            for i in 0..self.n {
                if self.t < self.late[i] {
                    continue;
                }
                let dt = incs[i];
                self.ph[i] += dt;
                if self.ph[i] >= 1.0 {
                    self.ph[i] -= 1.0;
                }
                let p = self.ph[i];
                let s = match kind {
                    0..=2 => saw(p, dt),
                    3 => {
                        // Rounded glottal pulse.
                        let s = saw(p, dt);
                        s * 0.55 + fsin(p) * 0.6
                    }
                    4 => {
                        let e = self.env.v;
                        fsin(p) + fsin(p * 2.0) * (0.16 + 0.34 * bright * e) + fsin(p * 3.0) * 0.16 * bright * e
                            + fsin(p * 4.0) * 0.05 * bright
                    }
                    5 => pulse(p, dt, 0.5) * 0.7,
                    _ => pulse(p, dt, 0.28) * 0.5 + saw(p, dt) * 0.55,
                };
                x[0] += s * self.pan[i][0];
                x[1] += s * self.pan[i][1];
            }
            let e = self.env.tick();
            let raw = self.rng.bi();
            let nz = self.noise.bp(raw) * breath;
            let g = norm * e * (0.35 + 0.65 * self.vel);
            for ch in 0..2 {
                let s = x[ch];
                let y = match kind {
                    0 | 1 => {
                        let s = self.tone[ch].lp(s + nz * 0.35);
                        let b = self.f[ch][0].bp(s) * 0.9 + self.f[ch][1].bp(s) * 0.55 + self.f[ch][2].bp(s) * 0.5
                            + self.f[ch][3].bp(s) * 0.7;
                        (s * 0.42 + b * 0.62) * 0.4
                    }
                    2 => {
                        let s = self.tone[ch].lp(s);
                        (s + self.f[ch][0].bp(s) * 0.5 + nz * 0.08) * 0.34
                    }
                    3 => {
                        let v = cx.p(9) * 4.0;
                        let (a, t) = ((v as usize).min(3), v - (v as usize).min(3) as f32);
                        let s = self.tone[ch].lp(s + raw * breath * 0.22);
                        let mut y = s * 0.05;
                        for k in 0..4 {
                            y += self.f[ch][k].bp(s) * lerp(VOWELS[a][k].1, VOWELS[a + 1][k].1, t);
                        }
                        y * 1.45
                    }
                    4 => (s + nz * 1.1 * (0.5 + 0.5 * e)) * 0.34 * trem,
                    5 => {
                        let s = self.tone[ch].lp(s);
                        (s + self.f[ch][0].bp(s) * 0.45 + nz * 0.12) * 0.36
                    }
                    _ => {
                        let s = self.tone[ch].lp(sat(s * 1.4) + nz * 0.35);
                        let b = self.f[ch][0].bp(s) * 0.9 + self.f[ch][1].bp(s) * 0.8 + self.f[ch][2].bp(s) * 0.5
                            + self.f[ch][3].bp(s) * 0.3;
                        (s * 0.3 + b * 0.6) * 0.8 * trem
                    }
                };
                o[ch] += y * g;
            }
        }
    }
    pub fn release(&mut self, _: &Ctx) {
        self.env.release();
    }
    pub fn alive(&self) -> bool {
        self.env.alive()
    }
}
