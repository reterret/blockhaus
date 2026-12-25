//! Subtractive synth with unison, ladder filter and synced LFO, plus a three-operator FM synth.

use super::{Ctx, NoteOn, ParamDef, exp, lin, pct, pick};
use crate::dsp::*;

const WAVES: &[&str] = &["Saw", "Square", "Pulse", "Triangle", "Sine"];
const LFO_RATES: &[&str] = &["Free 5 Hz", "4 bars", "1 bar", "1/2", "1/4", "1/4 T", "1/8", "1/8 T", "1/16"];
const LFO_BEATS: [f64; 9] = [0.0, 16.0, 4.0, 2.0, 1.0, 2.0 / 3.0, 0.5, 1.0 / 3.0, 0.25];

pub const PARAMS: &[ParamDef] = &[
    pick("Wave A", WAVES, 0.0),
    pick("Wave B", WAVES, 0.0),
    lin("B pitch", -24.0, 24.0, 0.0, "st"),
    pct("A / B mix", 0.0),
    lin("Unison", 1.0, 7.0, 1.0, "voices"),
    lin("Detune", 0.0, 60.0, 12.0, "ct"),
    pct("Sub", 0.0),
    pct("Noise", 0.0),
    pick("Filter", &["Low 24", "Low 12", "Band", "High 12"], 0.0),
    exp("Cutoff", 40.0, 18000.0, 3000.0, "Hz"),
    pct("Resonance", 0.15),
    lin("Env to cutoff", -4.0, 6.0, 2.0, "oct"),
    exp("Filter attack", 0.001, 4.0, 0.002, "s"),
    exp("Filter decay", 0.01, 6.0, 0.3, "s"),
    pct("Filter sustain", 0.3),
    exp("Attack", 0.001, 4.0, 0.003, "s"),
    exp("Decay", 0.01, 6.0, 0.4, "s"),
    pct("Sustain", 0.8),
    exp("Release", 0.005, 6.0, 0.15, "s"),
    pick("LFO rate", LFO_RATES, 0.0),
    lin("LFO to cutoff", 0.0, 5.0, 0.0, "oct"),
    lin("LFO to pitch", 0.0, 100.0, 0.0, "ct"),
    lin("Glide", 0.0, 0.6, 0.0, "s"),
    pct("Drive", 0.1),
    pick("Voices", &["Poly", "Mono"], 0.0),
    pct("Width", 0.7),
];

pub const MONO_PARAM: usize = 24;
const UNI: usize = 7;

pub struct Synth {
    ph_a: [f32; UNI],
    ph_b: [f32; UNI],
    sub: f32,
    pitch: f32,
    target: f32,
    amp: Env,
    fenv: Env,
    lad: [Ladder; 2],
    svf: [Svf; 2],
    rng: Rng,
    vel: f32,
    lfo: f32,
    cut: f32,
}

#[inline(always)]
fn wave(w: usize, p: f32, dt: f32) -> f32 {
    match w {
        0 => saw(p, dt),
        1 => pulse(p, dt, 0.5) * 0.8,
        2 => pulse(p, dt, 0.22) * 0.8,
        3 => 1.0 - 4.0 * (p - 0.5).abs(),
        _ => fsin(p),
    }
}

impl Synth {
    pub fn new(n: NoteOn, cx: &Ctx) -> Self {
        let mut rng = Rng::new(n.seed);
        let uni = cx.p(4).round() as usize;
        let mut ph_a = [0.0; UNI];
        let mut ph_b = [0.0; UNI];
        for i in 0..UNI {
            // A single oscillator always starts at zero so basses hit consistently.
            ph_a[i] = if uni > 1 { rng.uni() } else { 0.5 };
            ph_b[i] = if uni > 1 { rng.uni() } else { 0.25 };
        }
        Synth {
            ph_a,
            ph_b,
            sub: 0.0,
            pitch: if cx.p(22) > 0.002 { n.from.unwrap_or(n.pitch) } else { n.pitch },
            target: n.pitch,
            amp: Env::new(cx.p(15), cx.p(16), cx.p(17), cx.p(18), cx.sr),
            fenv: Env::new(cx.p(12), cx.p(13), cx.p(14), cx.p(18), cx.sr),
            lad: [Ladder::default(); 2],
            svf: [Svf::default(); 2],
            rng,
            vel: n.vel,
            lfo: 0.0,
            cut: -1.0,
        }
    }
    pub fn glide_to(&mut self, pitch: f32) {
        self.target = pitch;
        self.amp.retrigger();
        self.fenv.retrigger();
    }
    pub fn render(&mut self, out: &mut [[f32; 2]], cx: &Ctx) {
        let sr = cx.sr;
        self.amp.set(cx.p(15), cx.p(16), cx.p(17), cx.p(18), sr);
        self.fenv.set(cx.p(12), cx.p(13), cx.p(14), cx.p(18), sr);
        let (wa, wb) = (cx.p(0) as usize, cx.p(1) as usize);
        let mix = cx.p(3);
        let uni = (cx.p(4).round() as usize).clamp(1, UNI);
        let (sub, noise) = (cx.p(6), cx.p(7));
        let ftype = cx.p(8) as usize;
        let drive = cx.p(23);
        let pre = 1.0 + drive * 5.0;
        let post = 1.0 / (1.0 + drive * 1.9);
        let glide = if cx.p(22) > 0.002 { cx.p(22) } else { 0.0 };
        let rate = LFO_BEATS[(cx.p(19) as usize).min(8)];
        let mut det = [1.0f32; UNI];
        let mut pan = [[1.0f32; 2]; UNI];
        for i in 0..uni {
            let s = if uni > 1 { i as f32 / (uni - 1) as f32 * 2.0 - 1.0 } else { 0.0 };
            // Slightly uneven spacing avoids audible beating patterns.
            let uneven = s * (0.75 + 0.25 * s * s) + if i % 2 == 1 { 0.04 } else { 0.0 };
            det[i] = 2f32.powf(uneven * cx.p(5) / 1200.0);
            pan[i] = pan_gains(s * cx.p(25) * if i % 2 == 0 { 1.0 } else { -1.0 });
        }
        let g = 0.42 / (uni as f32).sqrt();
        let b_ratio = 2f32.powf(cx.p(2) / 12.0) * if uni == 1 { 1.0015 } else { 1.0 };
        const STEP: usize = 16;
        for (ci, chunk) in out.chunks_mut(STEP).enumerate() {
            let len = chunk.len() as f32;
            self.lfo = if rate == 0.0 {
                (self.lfo + 5.0 * len / sr).fract()
            } else {
                let at = cx.beat + (ci * STEP) as f64 / sr as f64 * cx.bpm as f64 / 60.0;
                (at / rate).fract() as f32
            };
            let lfo = fsin(self.lfo);
            if glide > 0.0 {
                self.pitch += (self.target - self.pitch) * (1.0 - (-len / (sr * glide * 0.3)).exp());
            } else {
                self.pitch = self.target;
            }
            let dt = midi_hz(self.pitch + lfo * cx.p(21) / 100.0) / sr;
            let track = 2f32.powf((self.pitch - 60.0) / 36.0);
            let oct = self.fenv.v * cx.p(11) * (0.4 + 0.6 * self.vel) + (lfo * 0.5 - 0.5) * cx.p(20);
            let cut = (cx.p(9) * track * 2f32.powf(oct)).clamp(20.0, 19_000.0);
            self.cut = if self.cut < 0.0 { cut } else { lerp(self.cut, cut, 0.6) };
            for ch in 0..2 {
                if ftype == 0 {
                    self.lad[ch].set(self.cut, cx.p(10) * 0.98, sr);
                } else {
                    self.svf[ch].set(self.cut, 0.6 + cx.p(10) * cx.p(10) * 14.0, sr);
                }
            }
            for o in chunk {
                let mut x = [0.0f32; 2];
                for i in 0..uni {
                    let da = dt * det[i];
                    let db = da * b_ratio;
                    let mut s = 0.0;
                    if mix < 0.999 {
                        s += wave(wa, self.ph_a[i], da) * (1.0 - mix);
                    }
                    if mix > 0.001 {
                        s += wave(wb, self.ph_b[i], db) * mix;
                    }
                    self.ph_a[i] += da;
                    self.ph_a[i] -= self.ph_a[i].floor();
                    self.ph_b[i] += db;
                    self.ph_b[i] -= self.ph_b[i].floor();
                    x[0] += s * pan[i][0];
                    x[1] += s * pan[i][1];
                }
                self.sub += dt * 0.5;
                self.sub -= self.sub.floor();
                let low = fsin(self.sub) * sub * 1.3 / g * 0.42;
                self.fenv.tick();
                let a = self.amp.tick() * (0.3 + 0.7 * self.vel);
                for ch in 0..2 {
                    let nz = self.rng.bi() * noise * 0.8 / g * 0.42;
                    let s = (x[ch] + low + nz) * g * pre;
                    let y = match ftype {
                        0 => self.lad[ch].run(s),
                        1 => sat(self.svf[ch].lp(s)),
                        2 => sat(self.svf[ch].run(s).1),
                        _ => sat(self.svf[ch].hp(s)),
                    };
                    let y = lerp(y, sat(y * 1.6), drive);
                    o[ch] += y * post * a;
                }
            }
        }
    }
    pub fn release(&mut self, _: &Ctx) {
        self.amp.release();
        self.fenv.release();
    }
    pub fn alive(&self) -> bool {
        self.amp.alive()
    }
}

pub const FM_PARAMS: &[ParamDef] = &[
    lin("Ratio 1", 0.5, 16.0, 1.0, "x"),
    pct("Depth 1", 0.4),
    exp("Decay 1", 0.02, 8.0, 0.8, "s"),
    lin("Ratio 2", 0.5, 16.0, 14.0, "x"),
    pct("Depth 2", 0.15),
    exp("Decay 2", 0.02, 8.0, 0.2, "s"),
    pct("Feedback", 0.1),
    pct("Depth sustain", 0.2),
    exp("Attack", 0.001, 4.0, 0.002, "s"),
    exp("Decay", 0.02, 10.0, 1.5, "s"),
    pct("Sustain", 0.3),
    exp("Release", 0.01, 6.0, 0.3, "s"),
    lin("Spread", 0.0, 25.0, 5.0, "ct"),
    pct("Velocity depth", 0.6),
];

pub struct Fm {
    c: [f32; 2],
    m1: [f32; 2],
    m2: [f32; 2],
    fb: [f32; 2],
    dt: f32,
    amp: Env,
    e1: f32,
    e2: f32,
    k1: f32,
    k2: f32,
    vel: f32,
    key: f32,
}

impl Fm {
    pub fn new(n: NoteOn, cx: &Ctx) -> Self {
        Fm {
            c: [0.0; 2],
            m1: [0.0; 2],
            m2: [0.0; 2],
            fb: [0.0; 2],
            dt: midi_hz(n.pitch) / cx.sr,
            amp: Env::new(cx.p(8), cx.p(9) * 2f32.powf(-(n.pitch - 60.0) / 40.0), cx.p(10), cx.p(11), cx.sr),
            e1: 1.0,
            e2: 1.0,
            k1: t60(cx.p(2), cx.sr),
            k2: t60(cx.p(5), cx.sr),
            vel: n.vel,
            // Less modulation up high keeps the sidebands below Nyquist.
            key: 2f32.powf(-(n.pitch - 60.0) / 30.0).min(1.5),
        }
    }
    pub fn render(&mut self, out: &mut [[f32; 2]], cx: &Ctx) {
        let v = lerp(1.0, self.vel, cx.p(13));
        let d1 = cx.p(1).powi(2) * 1.6 * v * self.key;
        let d2 = cx.p(4).powi(2) * 1.2 * v * self.key;
        let floor = cx.p(7);
        let fb = cx.p(6) * 0.32;
        let det = [2f32.powf(cx.p(12) / 2400.0), 2f32.powf(-cx.p(12) / 2400.0)];
        // Fine ratio snapping keeps knob positions near integers harmonic.
        let snap = |r: f32| if (r - r.round()).abs() < 0.06 { r.round() } else { r };
        let (r1, r2) = (snap(cx.p(0)), snap(cx.p(3)));
        let g = 0.36 * (0.25 + 0.75 * self.vel);
        for o in out {
            self.e1 *= self.k1;
            self.e2 *= self.k2;
            let a = self.amp.tick() * g;
            let (i1, i2) = (d1 * lerp(self.e1, 1.0, floor), d2 * lerp(self.e2, 1.0, floor));
            for ch in 0..2 {
                let dt = self.dt * det[ch];
                let y1 = fsin(self.m1[ch] + self.fb[ch] * fb);
                self.fb[ch] = (self.fb[ch] + y1) * 0.5;
                let y2 = fsin(self.m2[ch]);
                o[ch] += fsin(self.c[ch] + y1 * i1 + y2 * i2) * a;
                self.c[ch] = (self.c[ch] + dt).fract();
                self.m1[ch] = (self.m1[ch] + dt * r1).fract();
                self.m2[ch] = (self.m2[ch] + dt * r2).fract();
            }
        }
    }
    pub fn release(&mut self, _: &Ctx) {
        self.amp.release();
    }
    pub fn alive(&self) -> bool {
        self.amp.alive()
    }
}
