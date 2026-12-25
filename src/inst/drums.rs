//! Synthesised drums. Skins and shells are tuned oscillators with pitch drop, metal is a cloud
//! of inharmonic partials, everything else is shaped noise.

use super::{Ctx, NoteOn, ParamDef, lin, pct, pick};
use crate::dsp::*;

pub const DRUM_NAMES: &[&str] = &[
    "Kick", "Snare", "Clap", "Closed hat", "Open hat", "Low tom", "High tom", "Rim", "Cowbell", "Shaker", "Crash", "Ride",
    "Conga", "Snap", "Tambourine",
];
const STYLES: &[&str] = &["Studio", "808", "909", "Dusty"];

pub const PARAMS: &[ParamDef] = &[
    pick("Drum", DRUM_NAMES, 0.0),
    pick("Style", STYLES, 0.0),
    lin("Tune", -12.0, 12.0, 0.0, "st"),
    lin("Decay", 0.15, 4.0, 1.0, "x"),
    pct("Tone", 0.5),
    pct("Snap", 0.5),
    pct("Drive", 0.15),
    pct("Width", 0.5),
];

pub const KIT_PARAMS: &[ParamDef] = &[
    pick("Kit", STYLES, 0.0),
    lin("Tune", -12.0, 12.0, 0.0, "st"),
    lin("Decay", 0.15, 4.0, 1.0, "x"),
    pct("Tone", 0.5),
    pct("Snap", 0.5),
    pct("Drive", 0.15),
    pct("Width", 0.5),
];

/// General MIDI key to drum index, so kits play standard MIDI drum parts.
pub fn gm_drum(key: i32) -> usize {
    match key {
        ..=36 => 0,
        37 => 7,
        38 | 40 => 1,
        39 => 2,
        41 | 43 | 45 => 5,
        42 | 44 => 3,
        46 => 4,
        47 | 48 | 50 => 6,
        49 | 52 | 55 | 57 => 10,
        51 | 53 | 59 => 11,
        54 => 14,
        56 => 8,
        60..=64 => 12,
        69 | 70 | 82 => 9,
        _ => 13,
    }
}

/// One swept oscillator: a drum head or shell mode.
#[derive(Clone, Copy, Default)]
struct Skin {
    ph: f32,
    hz: f32,
    sweep: f32,
    sweep_k: f32,
    amp: f32,
    k: f32,
}

pub struct Drum {
    pub kind: usize,
    skins: [Skin; 5],
    metal: Bank,
    has_metal: bool,
    rng: Rng,
    /// Two noise layers: (level, multiplier)
    n1: (f32, f32),
    n2: (f32, f32),
    f1: [Svf; 2],
    f2: [Svf; 2],
    hp: [Svf; 2],
    lp: [Svf; 2],
    burst: i32,
    burst_gap: i32,
    count: i32,
    pre: f32,
    gain: f32,
    pan: [f32; 2],
    hold: f32,
    hold_k: f32,
    square: [f32; 6],
    square_dt: [f32; 6],
    square_g: f32,
    square_k: f32,
    crush: f32,
    held: [f32; 2],
    crush_ph: f32,
    width: f32,
}

impl Drum {
    pub fn from_kit(n: NoteOn, cx: &Ctx) -> Self {
        let kind = gm_drum(n.pitch.round() as i32);
        let p = [kind as f32, cx.p(0), cx.p(1), cx.p(2), cx.p(3), cx.p(4), cx.p(5), cx.p(6)];
        let mut d = Drum::new(NoteOn { pitch: 60.0, ..n }, &Ctx { p: &p, ..*cx });
        let pan = match kind {
            3 | 4 => 0.3,
            5 => 0.35,
            6 => -0.25,
            10 => -0.4,
            11 => 0.45,
            9 | 14 => -0.35,
            _ => 0.0,
        };
        d.pan = pan_gains(pan * cx.p(6));
        d
    }

    pub fn new(n: NoteOn, cx: &Ctx) -> Self {
        let sr = cx.sr;
        let (kind, style) = (cx.p(0) as usize, cx.p(1) as usize);
        let tune = 2f32.powf((cx.p(2) + n.pitch - 60.0) / 12.0);
        let dec = cx.p(3);
        let tone = cx.p(4);
        let snap = cx.p(5);
        let vel = n.vel;
        let mut rng = Rng::new(n.seed);
        let svf = |hz: f32, q: f32| [Svf::new(hz, q, sr); 2];
        let mut d = Drum {
            kind,
            skins: [Skin::default(); 5],
            metal: Bank::new(),
            has_metal: false,
            n1: (0.0, 1.0),
            n2: (0.0, 1.0),
            f1: svf(1000.0, 0.7),
            f2: svf(5000.0, 0.7),
            hp: svf(20.0, 0.7),
            lp: svf(19_000.0, 0.6),
            burst: 0,
            burst_gap: 1,
            count: 0,
            pre: 1.0 + cx.p(6) * 5.0,
            gain: 0.0,
            pan: [1.0; 2],
            hold: 1.0,
            hold_k: 1.0,
            square: [0.0; 6],
            square_dt: [0.0; 6],
            square_g: 0.0,
            square_k: 1.0,
            crush: if style == 3 { 15_000.0 / sr } else { 0.0 },
            held: [0.0; 2],
            crush_ph: 1.0,
            width: cx.p(7),
            rng,
        };
        let skin = |hz: f32, sweep: f32, sweep_t: f32, amp: f32, t: f32| Skin {
            ph: 0.0,
            hz: hz * tune / sr,
            sweep,
            sweep_k: t60(sweep_t, sr),
            amp,
            k: t60(t * dec, sr),
        };
        let level;
        match kind {
            0 => {
                let (hz, sw, st, t, click) = match style {
                    0 => (54.0, 2.6, 0.06, 0.42, 0.8),
                    1 => (46.0, 1.7, 0.05, 1.5, 0.25),
                    2 => (50.0, 4.6, 0.085, 0.55, 0.75),
                    _ => (58.0, 2.0, 0.07, 0.3, 0.5),
                };
                d.skins[0] = skin(hz, sw * (0.7 + 0.6 * snap), st, 1.0, t);
                d.skins[1] = skin(hz * 1.0, sw * 9.0, 0.02, 0.55 * snap * click, 0.05);
                if style == 0 || style == 3 {
                    d.skins[2] = skin(hz * 1.72, 0.7, 0.05, 0.22, 0.16);
                    d.skins[3] = skin(182.0, 0.2, 0.03, 0.1, 0.07);
                }
                d.n1 = (0.55 * snap * click * vel, t60(0.012, sr));
                d.f1 = svf(2200.0 + 3800.0 * tone, 0.7);
                d.n2 = (if style == 0 { 0.10 } else { 0.0 }, t60(0.09, sr));
                d.f2 = svf(420.0, 0.8);
                d.lp = svf(5000.0 + 13_000.0 * tone, 0.6);
                level = 1.05;
            }
            1 => {
                let (a, b, t, nt, nhz) = match style {
                    0 => (188.0, 331.0, 0.17, 0.24, 3600.0),
                    1 => (176.0, 332.0, 0.13, 0.20, 3000.0),
                    2 => (196.0, 288.0, 0.16, 0.30, 4200.0),
                    _ => (172.0, 300.0, 0.14, 0.16, 2400.0),
                };
                d.skins[0] = skin(a, 0.75, 0.035, 0.72, t);
                d.skins[1] = skin(b, 0.45, 0.03, 0.42, t * 0.7);
                if style == 0 || style == 3 {
                    // Upper circular-membrane modes give the head its ring.
                    d.skins[2] = skin(a * 2.14, 0.1, 0.02, 0.17, 0.13);
                    d.skins[3] = skin(a * 2.65, 0.1, 0.02, 0.11, 0.10);
                    d.skins[4] = skin(a * 3.6, 0.05, 0.02, 0.07, 0.07);
                }
                d.n1 = (0.85 * (0.35 + snap), t60(nt * dec, sr));
                d.f1 = svf(nhz * (0.6 + 0.8 * tone), 0.55);
                d.n2 = (0.65 * snap * vel, t60(0.035, sr));
                d.f2 = svf(7500.0, 0.6);
                d.lp = svf(7000.0 + 12_000.0 * tone * (0.4 + 0.6 * vel), 0.6);
                level = 1.05;
            }
            2 => {
                d.n1 = (1.7, t60(0.012, sr));
                d.burst = 3;
                d.burst_gap = (sr * if style == 0 { 0.0085 } else { 0.0105 }) as i32;
                d.n2 = (0.0, t60(if style == 2 { 0.32 } else { 0.22 } * dec, sr));
                d.f1 = svf(1150.0 * tune * (0.75 + 0.5 * tone), 1.1);
                d.f2 = svf(1500.0 * tune * (0.75 + 0.5 * tone), 0.7);
                d.hp = svf(480.0, 0.7);
                level = 0.95;
            }
            3 | 4 => {
                let t = if kind == 3 { 0.075 } else { 0.55 } * dec;
                match style {
                    0 | 3 => {
                        d.has_metal = true;
                        for _ in 0..80 {
                            let hz = 3100.0 * tune * (13_500.0f32 / 3100.0).powf(rng.uni());
                            d.metal.add(hz, 0.055, t * (0.5 + rng.uni()) * 1.5, rng.bi() * d.width, sr);
                        }
                        d.metal.scatter(&mut rng);
                        d.n1 = (0.42, t60(t * 0.9, sr));
                        d.f1 = svf(8800.0, 0.6);
                        d.hp = svf(4200.0 + 2500.0 * tone, 0.7);
                    }
                    _ => {
                        for (i, hz) in [205.3, 304.4, 369.6, 522.7, 540.0, 800.0].into_iter().enumerate() {
                            d.square_dt[i] = hz * tune * if style == 2 { 1.45 } else { 1.0 } / sr;
                        }
                        d.square_g = if style == 1 { 0.5 } else { 0.32 };
                        d.square_k = t60(t * 1.3, sr);
                        d.n1 = (if style == 2 { 0.5 } else { 0.12 }, t60(t * 1.2, sr));
                        d.f1 = svf(9500.0, 0.6);
                        d.hp = svf(6200.0 + 2400.0 * tone, 0.8);
                    }
                }
                d.n2 = (0.4 * snap * vel, t60(0.008, sr));
                d.f2 = svf(7000.0, 0.8);
                level = match style {
                    1 => 2.1,
                    2 => 1.35,
                    _ => 1.15,
                };
            }
            5 | 6 => {
                let hz = if kind == 5 { 92.0 } else { 158.0 };
                let t = if style == 1 { 0.75 } else { 0.5 };
                d.skins[0] = skin(hz, 0.55 + 0.5 * snap, 0.12, 0.9, t);
                d.skins[1] = skin(hz * 1.59, 0.35, 0.07, if style == 1 { 0.0 } else { 0.32 }, t * 0.42);
                d.skins[2] = skin(hz * 2.3, 0.2, 0.05, if style == 1 { 0.0 } else { 0.16 }, t * 0.25);
                d.n1 = (0.35 * snap, t60(0.05, sr));
                d.f1 = svf(900.0 + 2500.0 * tone, 0.8);
                level = 0.85;
            }
            7 => {
                d.skins[0] = skin(1720.0, 0.1, 0.01, 0.55, 0.045);
                d.skins[1] = skin(830.0, 0.1, 0.01, 0.5, 0.05);
                d.skins[2] = skin(480.0, 0.1, 0.01, 0.3 * tone, 0.06);
                d.n1 = (0.6 * snap, t60(0.012, sr));
                d.f1 = svf(3000.0, 0.9);
                level = 1.5;
            }
            8 => {
                d.square_dt[0] = 540.0 * tune / sr;
                d.square_dt[1] = 800.0 * tune / sr;
                d.square_g = 1.15;
                d.square_k = t60(0.42 * dec, sr);
                d.hp = svf(500.0, 0.8);
                d.lp = svf(2200.0 + 4000.0 * tone, 1.2);
                level = 0.75;
            }
            9 => {
                d.n1 = (0.0, t60(0.075 * dec, sr));
                d.f1 = svf(6800.0 * tune * (0.75 + 0.5 * tone), 1.3);
                d.hp = svf(3500.0, 0.7);
                level = 1.15;
            }
            10 | 11 => {
                d.has_metal = true;
                let ride = kind == 11;
                let t = if ride { 2.6 } else { 2.2 } * dec;
                for i in 0..BANK {
                    let u = (i as f32 + rng.uni()) / BANK as f32;
                    let hz = 290.0 * tune * (14_000.0f32 / 290.0).powf(u.powf(0.72));
                    let tilt = if ride { 0.05 } else { 0.05 * (hz / 3500.0).min(1.0).powf(0.5) };
                    let k = t * (0.35 + rng.uni()) / (1.0 + (hz / 6500.0).powi(2));
                    d.metal.add(hz, tilt * (0.5 + rng.uni()), k, rng.bi() * d.width, sr);
                }
                d.metal.scatter(&mut rng);
                if ride {
                    d.skins[0] = skin(2950.0, 0.0, 0.1, 0.10 + 0.12 * snap, 0.5);
                    d.skins[1] = skin(4630.0, 0.0, 0.1, 0.07, 0.4);
                    d.skins[2] = skin(620.0, 0.0, 0.1, 0.06, 0.9);
                    d.n1 = (0.10, t60(0.7 * dec, sr));
                } else {
                    d.n1 = (0.5, t60(1.15 * dec, sr));
                }
                d.n2 = (0.4 * snap, t60(0.05, sr));
                d.f1 = svf(6500.0 + 3000.0 * tone, 0.5);
                d.f2 = svf(4500.0, 0.6);
                d.hp = svf(if ride { 420.0 } else { 700.0 }, 0.7);
                level = if ride { 0.8 } else { 0.85 };
            }
            12 => {
                d.skins[0] = skin(238.0, 0.18, 0.04, 0.95, 0.24);
                d.skins[1] = skin(238.0 * 1.6, 0.1, 0.03, 0.32, 0.09);
                d.skins[2] = skin(238.0 * 2.9, 0.1, 0.02, 0.22 * snap, 0.04);
                d.n1 = (0.4 * snap, t60(0.018, sr));
                d.f1 = svf(1800.0 + 2000.0 * tone, 0.9);
                level = 0.85;
            }
            13 => {
                d.n1 = (1.3, t60(0.016, sr));
                d.burst = 1;
                d.burst_gap = (sr * 0.011) as i32;
                d.n2 = (0.0, t60(0.11 * dec, sr));
                d.f1 = svf(2100.0 * tune, 2.4);
                d.f2 = svf(2400.0 * tune * (0.8 + 0.4 * tone), 1.8);
                d.hp = svf(900.0, 0.7);
                level = 1.0;
            }
            _ => {
                d.has_metal = true;
                for _ in 0..40 {
                    let hz = 5200.0 * tune * 2.4f32.powf(rng.uni());
                    d.metal.add(hz, 0.09, 0.22 * dec * (0.4 + rng.uni()), rng.bi() * d.width, sr);
                }
                d.metal.scatter(&mut rng);
                d.n1 = (0.35, t60(0.12 * dec, sr));
                d.f1 = svf(8500.0, 0.8);
                d.hp = svf(4000.0, 0.7);
                level = 1.05;
            }
        }
        d.gain = level * (0.12 + 0.88 * vel.powf(1.4)) * 0.8 / (1.0 + cx.p(6) * 1.4);
        d.rng = rng;
        d
    }

    /// Cuts the sound short, used when a closed hat silences an open one.
    pub fn choke(&mut self, sr: f32) {
        self.hold_k = t60(0.05, sr);
    }

    pub fn render(&mut self, out: &mut [[f32; 2]], _: &Ctx) {
        let mut tmp = [[0.0f32; 2]; 64];
        let shaker = self.kind == 9;
        for chunk in out.chunks_mut(64) {
            let t = &mut tmp[..chunk.len()];
            t.fill([0.0; 2]);
            if self.has_metal {
                self.metal.render(t, 1.0);
            }
            for (o, m) in chunk.iter_mut().zip(t) {
                let mut x = 0.0;
                for s in &mut self.skins {
                    if s.amp > 1e-5 {
                        x += fsin(s.ph) * s.amp;
                        s.ph += s.hz * (1.0 + s.sweep);
                        s.ph -= s.ph.floor();
                        s.sweep *= s.sweep_k;
                        s.amp *= s.k;
                    }
                }
                if self.square_g > 1e-5 {
                    let mut q = 0.0;
                    for (p, dt) in self.square.iter_mut().zip(self.square_dt) {
                        if dt > 0.0 {
                            q += pulse(*p, dt, 0.5);
                            *p += dt;
                            *p -= p.floor();
                        }
                    }
                    x += q * self.square_g * 0.4;
                    self.square_g *= self.square_k;
                }
                self.count += 1;
                if self.burst > 0 && self.count % self.burst_gap == 0 {
                    self.burst -= 1;
                    self.n1.0 = 1.6;
                    if self.burst == 0 {
                        self.n2.0 = 1.15;
                    }
                }
                if shaker && self.count < 1400 {
                    // The beads swing forward before they hit.
                    self.n1.0 = (self.count as f32 / 1400.0).powi(2) * 1.3;
                }
                let mono = self.rng.bi();
                let mut y = [0.0f32; 2];
                for ch in 0..2 {
                    let nz = lerp(mono, self.rng.bi(), self.width);
                    let n = self.f1[ch].bp(nz) * self.n1.0 + self.f2[ch].bp(nz) * self.n2.0;
                    let s = self.hp[ch].hp(self.lp[ch].lp(x + n + m[ch]));
                    y[ch] = sat(s * self.pre);
                }
                self.n1.0 *= self.n1.1;
                self.n2.0 *= self.n2.1;
                if self.crush > 0.0 {
                    self.crush_ph += self.crush;
                    if self.crush_ph >= 1.0 {
                        self.crush_ph -= 1.0;
                        self.held = y.map(|v| (v * 90.0).round() / 90.0);
                    }
                    y = [lerp(y[0], self.held[0], 0.7), lerp(y[1], self.held[1], 0.7)];
                }
                self.hold *= self.hold_k;
                let g = self.gain * self.hold;
                o[0] += y[0] * g * self.pan[0];
                o[1] += y[1] * g * self.pan[1];
            }
        }
    }
    pub fn release(&mut self, _: &Ctx) {}
    pub fn alive(&self) -> bool {
        self.hold > 1e-4
            && (self.burst > 0
                || self.count < 1500
                || self.n1.0 > 1e-4
                || self.n2.0 > 1e-4
                || self.square_g > 1e-4
                || self.skins.iter().any(|s| s.amp > 1e-4)
                || (self.has_metal && self.metal.alive()))
    }
}
