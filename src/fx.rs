//! Mixer effects: channel strip, sends and the master bus.

use crate::dsp::*;
use crate::model::Strip;

pub struct StripFx {
    eq: [[Biquad; 3]; 2],
    eq_key: [f32; 3],
    filt: [Svf; 2],
    filt_pos: f32,
    comp_env: f32,
    ch_ring: [Ring; 2],
    ch_ph: f32,
    vol: f32,
    pan: f32,
    sr: f32,
}

impl StripFx {
    pub fn new(sr: f32) -> Self {
        StripFx {
            eq: [[Biquad::default(); 3]; 2],
            eq_key: [f32::NAN; 3],
            filt: [Svf::default(); 2],
            filt_pos: 0.0,
            comp_env: 0.0,
            ch_ring: [Ring::new((sr * 0.04) as usize), Ring::new((sr * 0.04) as usize)],
            ch_ph: 0.0,
            vol: 0.0,
            pan: 0.0,
            sr,
        }
    }

    pub fn run(&mut self, buf: &mut [[f32; 2]], s: &Strip, duck: &[f32], audible: bool) {
        let sr = self.sr;
        if s.drive > 0.005 {
            let pre = 1.0 + s.drive * s.drive * 14.0;
            let post = 1.0 / (1.0 + s.drive * 1.7);
            for x in buf.iter_mut() {
                *x = x.map(|v| sat(v * pre) * post);
            }
        }
        let key = [s.low, s.mid, s.high];
        if self.eq_key != key {
            self.eq_key = key;
            for ch in &mut self.eq {
                ch[0].shelf(160.0, s.low, false, sr);
                ch[1].peak(1100.0, 0.7, s.mid, sr);
                ch[2].shelf(5200.0, s.high, true, sr);
            }
        }
        if key.iter().any(|g| g.abs() > 0.05) {
            for x in buf.iter_mut() {
                for ch in 0..2 {
                    let mut v = x[ch];
                    for b in &mut self.eq[ch] {
                        v = b.run(v);
                    }
                    x[ch] = v;
                }
            }
        }
        self.filt_pos = lerp(self.filt_pos, s.filter, 0.15);
        let f = self.filt_pos;
        if f.abs() > 0.02 {
            let hz = if f < 0.0 { 19_000.0 * 0.006f32.powf(-f) } else { 25.0 * 320f32.powf(f) };
            for ch in 0..2 {
                self.filt[ch].set(hz, 1.0, sr);
            }
            for x in buf.iter_mut() {
                for ch in 0..2 {
                    let (l, _, h) = self.filt[ch].run(x[ch]);
                    x[ch] = if f < 0.0 { l } else { h };
                }
            }
        }
        if s.comp > 0.005 {
            let th = db(-8.0 - 22.0 * s.comp);
            let slope = 0.45 + 0.4 * s.comp;
            let makeup = db(s.comp * 9.0);
            let (a, r) = (smooth_coef(0.004, sr), smooth_coef(0.11, sr));
            for x in buf.iter_mut() {
                let p = x[0].abs().max(x[1].abs());
                self.comp_env += (p - self.comp_env) * if p > self.comp_env { a } else { r };
                let g = if self.comp_env > th { (th / self.comp_env).powf(slope) } else { 1.0 } * makeup;
                x[0] *= g;
                x[1] *= g;
            }
        }
        if s.chorus > 0.005 {
            for x in buf.iter_mut() {
                self.ch_ph = (self.ch_ph + 0.55 / sr).fract();
                self.ch_ring[0].push(x[0]);
                self.ch_ring[1].push(x[1]);
                let d = |o: f32| (0.011 + 0.0042 * fsin(self.ch_ph + o)) * sr;
                let l = self.ch_ring[0].read(d(0.0)) + self.ch_ring[1].read(d(0.5)) * 0.4;
                let r = self.ch_ring[1].read(d(0.25)) + self.ch_ring[0].read(d(0.75)) * 0.4;
                x[0] = x[0] * (1.0 - s.chorus * 0.3) + l * s.chorus * 0.6;
                x[1] = x[1] * (1.0 - s.chorus * 0.3) + r * s.chorus * 0.6;
            }
        }
        // Fader follows a square law and moves without zipper noise.
        let target = if audible { fader_gain(s.vol) } else { 0.0 };
        let k = smooth_coef(0.008, sr);
        for (x, d) in buf.iter_mut().zip(duck) {
            self.vol += (target - self.vol) * k;
            self.pan += (s.pan - self.pan) * k;
            let g = self.vol * (1.0 - s.pump * d);
            let (l, r) = (1.0 - self.pan.max(0.0), 1.0 + self.pan.min(0.0));
            x[0] *= g * l;
            x[1] *= g * r;
        }
    }
}

const LINES: usize = 8;

/// Eight-line feedback delay network with allpass diffusion and slow modulation.
pub struct Reverb {
    lines: [Ring; LINES],
    len: [f32; LINES],
    lp: [f32; LINES],
    diff: [[Ring; 4]; 2],
    diff_len: [[usize; 4]; 2],
    pre: [Ring; 2],
    hp: [Svf; 2],
    ph: f32,
    sr: f32,
}

impl Reverb {
    pub fn new(sr: f32) -> Self {
        let ms = [43.7, 50.3, 58.9, 67.1, 76.3, 86.9, 97.7, 109.3];
        let d = [[4.77, 3.59, 12.73, 9.31], [5.13, 3.91, 11.87, 9.97]];
        let ring = |m: f32| Ring::new((sr * m / 1000.0) as usize + 64);
        Reverb {
            lines: std::array::from_fn(|i| ring(ms[i])),
            len: ms.map(|m| m * sr / 1000.0),
            lp: [0.0; LINES],
            diff: d.map(|c| c.map(ring)),
            diff_len: d.map(|c| c.map(|m| (m * sr / 1000.0) as usize)),
            pre: [ring(24.0), ring(24.0)],
            hp: [Svf::new(170.0, 0.7, sr); 2],
            ph: 0.0,
            sr,
        }
    }
    pub fn run(&mut self, send: &[[f32; 2]], out: &mut [[f32; 2]], room: f32, damp: f32) {
        let secs = 0.5 * 14f32.powf(room);
        let g: [f32; LINES] = std::array::from_fn(|i| 10f32.powf(-3.0 * self.len[i] / (self.sr * secs)));
        let k = lerp(0.75, 0.16, damp);
        let pre = (self.sr * 0.018) as usize;
        for (s, o) in send.iter().zip(out) {
            let mut x = [0.0f32; 2];
            for ch in 0..2 {
                self.pre[ch].push(self.hp[ch].hp(s[ch]));
                let mut v = self.pre[ch].at(pre);
                for (r, d) in self.diff[ch].iter_mut().zip(self.diff_len[ch]) {
                    let z = r.at(d);
                    let w = v - z * 0.62;
                    r.push(w);
                    v = z + w * 0.62;
                }
                x[ch] = v;
            }
            self.ph = (self.ph + 0.31 / self.sr).fract();
            let mut r = [0.0f32; LINES];
            let mut sum = 0.0;
            for i in 0..LINES {
                let m = fsin(self.ph + i as f32 * 0.137) * 7.0 + 8.0;
                let y = self.lines[i].read(self.len[i] - m) * g[i];
                self.lp[i] += (y - self.lp[i]) * k;
                r[i] = self.lp[i];
                sum += r[i];
            }
            sum *= 2.0 / LINES as f32;
            for i in 0..LINES {
                let sign = if i & 2 == 0 { 1.0 } else { -1.0 };
                self.lines[i].push(x[i & 1] * sign * 0.5 + r[i] - sum);
            }
            o[0] += (r[0] - r[2] + r[4] - r[6]) * 0.62;
            o[1] += (r[1] - r[3] + r[5] - r[7]) * 0.62;
        }
    }
}

/// Tempo-synced ping-pong delay with a darkening feedback path.
pub struct Echo {
    ring: [Ring; 2],
    lp: [f32; 2],
    hp: [Svf; 2],
    time: f32,
    sr: f32,
}

impl Echo {
    pub fn new(sr: f32) -> Self {
        let n = (sr * 2.4) as usize;
        Echo { ring: [Ring::new(n), Ring::new(n)], lp: [0.0; 2], hp: [Svf::new(140.0, 0.7, sr); 2], time: 0.0, sr }
    }
    pub fn run(&mut self, send: &[[f32; 2]], out: &mut [[f32; 2]], secs: f32, fb: f32) {
        let target = (secs * self.sr).min(self.sr * 2.3);
        if self.time == 0.0 {
            self.time = target;
        }
        for (s, o) in send.iter().zip(out) {
            self.time += (target - self.time) * 0.0002;
            let l = self.ring[0].read(self.time);
            let r = self.ring[1].read(self.time);
            for (ch, y) in [l, r].into_iter().enumerate() {
                self.lp[ch] += (self.hp[ch].hp(y) - self.lp[ch]) * 0.38;
            }
            let input = (s[0] + s[1]) * 0.5;
            self.ring[0].push(sat(input + self.lp[1] * fb));
            self.ring[1].push(self.lp[0] * (0.55 + 0.45 * fb));
            o[0] += self.lp[0];
            o[1] += self.lp[1];
        }
    }
}

/// Glue compressor followed by a look-ahead limiter.
pub struct MasterFx {
    env: f32,
    look: [Ring; 2],
    look_n: usize,
    peaks: Ring,
    gain: f32,
    sr: f32,
}

impl MasterFx {
    pub fn new(sr: f32) -> Self {
        let look_n = (sr * 0.002) as usize;
        MasterFx {
            env: 0.0,
            look: [Ring::new(look_n + 2), Ring::new(look_n + 2)],
            look_n,
            peaks: Ring::new(look_n + 2),
            gain: 1.0,
            sr,
        }
    }
    pub fn run(&mut self, buf: &mut [[f32; 2]], vol: f32, glue: f32) {
        let (a, r) = (smooth_coef(0.012, self.sr), smooth_coef(0.16, self.sr));
        let th = db(-6.0 - 12.0 * glue);
        let slope = 0.6 * glue;
        let makeup = db(5.0 * glue) * vol * vol * 1.4;
        let rel = smooth_coef(0.09, self.sr);
        let att = smooth_coef(0.0005, self.sr);
        for x in buf {
            let p = x[0].abs().max(x[1].abs());
            self.env += (p - self.env) * if p > self.env { a } else { r };
            let g = if self.env > th { (th / self.env).powf(slope) } else { 1.0 } * makeup;
            let y = [x[0] * g, x[1] * g];
            self.peaks.push(y[0].abs().max(y[1].abs()));
            let mut top = 0.0f32;
            for i in (0..=self.look_n).step_by(2) {
                top = top.max(self.peaks.at(i)).max(self.peaks.at(i + 1));
            }
            let want = if top > 0.94 { 0.94 / top } else { 1.0 };
            self.gain += (want - self.gain) * if want < self.gain { att } else { rel };
            for ch in 0..2 {
                self.look[ch].push(y[ch]);
                x[ch] = (self.look[ch].at(self.look_n) * self.gain).clamp(-0.985, 0.985);
            }
        }
    }
}

/// Gain of a channel fader at position 0..1; the default position is close to unity.
pub fn fader_gain(v: f32) -> f32 {
    v * v * 1.6
}
