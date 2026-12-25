//! Small building blocks shared by every instrument and effect.

use std::f32::consts::{PI, TAU};

/// Sine of a phase given in cycles. Accurate to about 1e-4, much cheaper than `f32::sin`.
#[inline(always)]
pub fn fsin(phase: f32) -> f32 {
    let x = phase - phase.floor() - 0.5;
    let y = -x * (8.0 - 16.0 * x.abs());
    y * (0.775 + 0.225 * y.abs())
}

/// Smooth saturation that behaves like `tanh` in the audible range.
#[inline(always)]
pub fn sat(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

pub fn midi_hz(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}

pub fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Per-sample multiplier that decays by 60 dB in `secs`.
pub fn t60(secs: f32, sr: f32) -> f32 {
    (-6.9078 / (secs.max(0.0005) * sr)).exp()
}

/// One-pole smoothing coefficient for a time constant in seconds.
pub fn smooth_coef(secs: f32, sr: f32) -> f32 {
    1.0 - (-1.0 / (secs.max(1e-5) * sr)).exp()
}

/// Equal-power pan, `pan` in -1..=1.
pub fn pan_gains(pan: f32) -> [f32; 2] {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * PI * 0.25;
    [a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2]
}

#[derive(Clone, Copy)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9) ^ 0xA5A5_1234 | 1)
    }
    #[inline(always)]
    fn step(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// 0..1
    #[inline(always)]
    pub fn uni(&mut self) -> f32 {
        (self.step() >> 8) as f32 * (1.0 / 16_777_216.0)
    }
    /// -1..1
    #[inline(always)]
    pub fn bi(&mut self) -> f32 {
        self.uni() * 2.0 - 1.0
    }
}

#[inline(always)]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// Band-limited sawtooth. `p` is the phase in 0..1, `dt` the phase increment.
#[inline(always)]
pub fn saw(p: f32, dt: f32) -> f32 {
    2.0 * p - 1.0 - blep(p, dt)
}

/// Band-limited pulse with duty cycle `w`.
#[inline(always)]
pub fn pulse(p: f32, dt: f32, w: f32) -> f32 {
    let mut q = p + 1.0 - w;
    if q >= 1.0 {
        q -= 1.0;
    }
    (if p < w { 1.0 } else { -1.0 }) + blep(p, dt) - blep(q, dt)
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Attack,
    Decay,
    Release,
    Done,
}

/// ADSR with analogue-style exponential segments.
#[derive(Clone, Copy)]
pub struct Env {
    pub v: f32,
    stage: Stage,
    a: f32,
    d: f32,
    s: f32,
    r: f32,
}

impl Env {
    pub fn new(a: f32, d: f32, s: f32, r: f32, sr: f32) -> Self {
        let mut e = Env { v: 0.0, stage: Stage::Attack, a: 0.0, d: 0.0, s: 0.0, r: 0.0 };
        e.set(a, d, s, r, sr);
        e
    }
    pub fn set(&mut self, a: f32, d: f32, s: f32, r: f32, sr: f32) {
        // Attack aims at 1.3 so it reaches 1.0 after roughly `a` seconds.
        self.a = smooth_coef(a.max(0.0008) / 1.47, sr);
        self.d = smooth_coef(d / 4.0, sr);
        self.s = s;
        self.r = smooth_coef(r.max(0.004) / 4.0, sr);
    }
    #[inline(always)]
    pub fn tick(&mut self) -> f32 {
        match self.stage {
            Stage::Attack => {
                self.v += (1.3 - self.v) * self.a;
                if self.v >= 1.0 {
                    self.v = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => self.v += (self.s - self.v) * self.d,
            Stage::Release => {
                self.v -= self.v * self.r;
                if self.v < 1e-4 {
                    self.v = 0.0;
                    self.stage = Stage::Done;
                }
            }
            Stage::Done => {}
        }
        self.v
    }
    pub fn retrigger(&mut self) {
        self.stage = Stage::Attack;
    }
    pub fn release(&mut self) {
        if self.stage != Stage::Done {
            self.stage = Stage::Release;
        }
    }
    pub fn alive(&self) -> bool {
        self.stage != Stage::Done && !(self.stage == Stage::Decay && self.s < 1e-4 && self.v < 1e-4)
    }
}

/// Topology-preserving state variable filter (12 dB/oct).
#[derive(Clone, Copy, Default)]
pub struct Svf {
    g: f32,
    k: f32,
    a1: f32,
    s1: f32,
    s2: f32,
}

impl Svf {
    pub fn new(hz: f32, q: f32, sr: f32) -> Self {
        let mut f = Svf::default();
        f.set(hz, q, sr);
        f
    }
    pub fn set(&mut self, hz: f32, q: f32, sr: f32) {
        self.g = (PI * (hz.clamp(10.0, sr * 0.45)) / sr).tan();
        self.k = 1.0 / q.max(0.05);
        self.a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
    }
    /// Returns (low, band, high). The band output has unity gain at the centre when scaled by `k`.
    #[inline(always)]
    pub fn run(&mut self, x: f32) -> (f32, f32, f32) {
        let hp = (x - (self.g + self.k) * self.s1 - self.s2) * self.a1;
        let v1 = self.g * hp;
        let bp = v1 + self.s1;
        self.s1 = bp + v1;
        let v2 = self.g * bp;
        let lp = v2 + self.s2;
        self.s2 = lp + v2;
        (lp, bp, hp)
    }
    #[inline(always)]
    pub fn lp(&mut self, x: f32) -> f32 {
        self.run(x).0
    }
    #[inline(always)]
    pub fn hp(&mut self, x: f32) -> f32 {
        self.run(x).2
    }
    /// Band-pass with unity peak gain.
    #[inline(always)]
    pub fn bp(&mut self, x: f32) -> f32 {
        self.run(x).1 * self.k
    }
}

/// Four-pole ladder low-pass with a saturating input stage.
#[derive(Clone, Copy, Default)]
pub struct Ladder {
    s: [f32; 4],
    g: f32,
    res: f32,
}

impl Ladder {
    pub fn set(&mut self, hz: f32, res: f32, sr: f32) {
        let g = (PI * hz.clamp(16.0, sr * 0.45) / sr).tan();
        self.g = g / (1.0 + g);
        self.res = res * 4.05;
    }
    #[inline(always)]
    pub fn run(&mut self, x: f32) -> f32 {
        let g = self.g;
        let g1 = 1.0 - g;
        let sum = ((self.s[0] * g + self.s[1]) * g + self.s[2]) * g + self.s[3];
        let g4 = g * g * g * g;
        // Resolve the feedback loop linearly, then saturate what enters the ladder.
        let y = (g4 * x + sum * g1) / (1.0 + self.res * g4);
        let mut u = sat(x * (1.0 + self.res * 0.35) - self.res * sat(y));
        for s in &mut self.s {
            let v = (u - *s) * g;
            u = v + *s;
            *s = u + v;
        }
        u
    }
}

/// RBJ biquad, used for equaliser bands and instrument bodies.
#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    fn put(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        self.b = [b0 / a0, b1 / a0, b2 / a0];
        self.a = [a1 / a0, a2 / a0];
    }
    pub fn peak(&mut self, hz: f32, q: f32, gain_db: f32, sr: f32) {
        let a = 10f32.powf(gain_db / 40.0);
        let (s, c) = (TAU * hz.min(sr * 0.45) / sr).sin_cos();
        let al = s / (2.0 * q);
        self.put(1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a);
    }
    pub fn shelf(&mut self, hz: f32, gain_db: f32, high: bool, sr: f32) {
        let a = 10f32.powf(gain_db / 40.0);
        let (s, c) = (TAU * hz.min(sr * 0.45) / sr).sin_cos();
        let al = s * std::f32::consts::FRAC_1_SQRT_2;
        let r = 2.0 * a.sqrt() * al;
        let m = if high { -1.0 } else { 1.0 };
        self.put(
            a * ((a + 1.0) - m * (a - 1.0) * c + r),
            m * 2.0 * a * ((a - 1.0) - m * (a + 1.0) * c),
            a * ((a + 1.0) - m * (a - 1.0) * c - r),
            (a + 1.0) + m * (a - 1.0) * c + r,
            -m * 2.0 * ((a - 1.0) + m * (a + 1.0) * c),
            (a + 1.0) + m * (a - 1.0) * c - r,
        );
    }
    #[inline(always)]
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// Power-of-two ring buffer with fractional reads.
#[derive(Clone)]
pub struct Ring {
    buf: Vec<f32>,
    w: usize,
}

impl Ring {
    pub fn new(min_len: usize) -> Self {
        Ring { buf: vec![0.0; min_len.next_power_of_two()], w: 0 }
    }
    #[inline(always)]
    pub fn push(&mut self, x: f32) {
        self.w = (self.w + 1) & (self.buf.len() - 1);
        self.buf[self.w] = x;
    }
    /// Sample written `d` pushes ago (0 = newest).
    #[inline(always)]
    pub fn at(&self, d: usize) -> f32 {
        self.buf[self.w.wrapping_sub(d) & (self.buf.len() - 1)]
    }
    #[inline(always)]
    pub fn read(&self, d: f32) -> f32 {
        let i = d as usize;
        let f = d - i as f32;
        let a = self.at(i);
        a + (self.at(i + 1) - a) * f
    }
    pub fn clear(&mut self) {
        self.buf.fill(0.0);
    }
}

pub const BANK: usize = 96;
const L: usize = 8;

/// A bank of decaying sine oscillators, the heart of the piano, mallets and cymbals.
/// Every partial is a complex rotation whose radius is slightly below one.
#[derive(Clone, Copy)]
pub struct Bank {
    re: [f32; BANK],
    im: [f32; BANK],
    c: [f32; BANK],
    s: [f32; BANK],
    gl: [f32; BANK],
    gr: [f32; BANK],
    n: usize,
}

impl Bank {
    pub fn new() -> Self {
        let z = [0.0; BANK];
        Bank { re: z, im: z, c: z, s: z, gl: z, gr: z, n: 0 }
    }
    /// Adds a partial. `decay` is its 60 dB decay time in seconds.
    pub fn add(&mut self, hz: f32, amp: f32, decay: f32, pan: f32, sr: f32) {
        if self.n >= BANK || hz >= sr * 0.45 || hz <= 0.0 {
            return;
        }
        let i = self.n;
        let r = t60(decay, sr);
        let (s, c) = (TAU * hz / sr).sin_cos();
        let g = pan_gains(pan);
        self.re[i] = 1.0;
        self.im[i] = 0.0;
        self.c[i] = c * r;
        self.s[i] = s * r;
        self.gl[i] = amp * g[0];
        self.gr[i] = amp * g[1];
        self.n += 1;
    }
    /// Rotates every partial to a pseudo-random phase so dense clusters do not start as a click.
    pub fn scatter(&mut self, rng: &mut Rng) {
        for i in 0..self.n {
            let (s, c) = (rng.uni() * TAU).sin_cos();
            self.re[i] = c;
            self.im[i] = s;
        }
    }
    /// Shortens every partial so it additionally loses 60 dB in `secs`.
    pub fn damp(&mut self, secs: f32, sr: f32) {
        let r = t60(secs, sr);
        for i in 0..self.n {
            self.c[i] *= r;
            self.s[i] *= r;
        }
    }
    pub fn render(&mut self, out: &mut [[f32; 2]], gain: f32) {
        for g in 0..self.n.div_ceil(L) {
            let at = g * L;
            let take = |a: &[f32; BANK]| -> [f32; L] { a[at..at + L].try_into().unwrap() };
            let (mut re, mut im) = (take(&self.re), take(&self.im));
            let (c, s, gl, gr) = (take(&self.c), take(&self.s), take(&self.gl), take(&self.gr));
            for o in out.iter_mut() {
                let mut l = [0.0f32; L];
                let mut r = [0.0f32; L];
                for k in 0..L {
                    let nr = re[k] * c[k] - im[k] * s[k];
                    im[k] = re[k] * s[k] + im[k] * c[k];
                    re[k] = nr;
                    l[k] = im[k] * gl[k];
                    r[k] = im[k] * gr[k];
                }
                o[0] += (l[0] + l[1] + l[2] + l[3] + l[4] + l[5] + l[6] + l[7]) * gain;
                o[1] += (r[0] + r[1] + r[2] + r[3] + r[4] + r[5] + r[6] + r[7]) * gain;
            }
            self.re[at..at + L].copy_from_slice(&re);
            self.im[at..at + L].copy_from_slice(&im);
        }
    }
    pub fn alive(&self) -> bool {
        (0..self.n).any(|i| {
            let e = self.re[i] * self.re[i] + self.im[i] * self.im[i];
            let g = self.gl[i].abs() + self.gr[i].abs();
            e * g * g > 1e-10
        })
    }
}

impl Default for Bank {
    fn default() -> Self {
        Self::new()
    }
}

/// Makes the CPU round tiny values to zero so quiet tails do not get slow.
pub fn flush_denormals() {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let mut csr: u32 = 0;
        std::arch::asm!("stmxcsr [{}]", in(reg) &mut csr, options(nostack));
        csr |= 0x8040;
        std::arch::asm!("ldmxcsr [{}]", in(reg) &csr, options(nostack));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fsin_tracks_sin() {
        for i in 0..1000 {
            let p = i as f32 / 250.0 - 2.0;
            assert!((fsin(p) - (p * TAU).sin()).abs() < 2e-3, "{p}");
        }
    }

    #[test]
    fn ladder_is_stable_at_full_resonance() {
        let mut f = Ladder::default();
        let mut r = Rng::new(3);
        for i in 0..200_000 {
            f.set(20.0 + (i % 20_000) as f32, 1.0, 48_000.0);
            let y = f.run(r.bi() * 4.0);
            assert!(y.is_finite() && y.abs() < 8.0);
        }
    }

    #[test]
    fn shelf_and_peak_have_expected_gain() {
        let gain = |f: &mut Biquad, hz: f32| {
            let mut p = 0.0f32;
            for i in 0..48_000 {
                let y = f.run((TAU * hz * i as f32 / 48_000.0).sin());
                if i > 24_000 {
                    p = p.max(y.abs());
                }
            }
            20.0 * p.log10()
        };
        let mut b = Biquad::default();
        b.shelf(200.0, 6.0, false, 48_000.0);
        assert!((gain(&mut b, 30.0) - 6.0).abs() < 0.3);
        assert!(gain(&mut b, 5000.0).abs() < 0.3);
        b.shelf(4000.0, -9.0, true, 48_000.0);
        assert!((gain(&mut b, 15_000.0) + 9.0).abs() < 0.4);
        assert!(gain(&mut b, 200.0).abs() < 0.3);
        b.peak(1000.0, 1.0, 5.0, 48_000.0);
        assert!((gain(&mut b, 1000.0) - 5.0).abs() < 0.2);
    }
}
