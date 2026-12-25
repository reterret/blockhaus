//! Per-channel stage that belongs to the instrument: soundboard, guitar body and amp,
//! rotary speaker and electric piano tremolo.

use super::{Ctx, Engine};
use crate::dsp::*;

pub struct Post {
    body: [[Biquad; 5]; 2],
    body_key: (usize, u32),
    board: [Ring; 4],
    board_lp: [f32; 4],
    amp_hp: [Svf; 2],
    cab: [[Svf; 3]; 2],
    cab_pk: [Biquad; 2],
    lfo: f32,
    horn: f32,
    drum: f32,
    horn_hz: f32,
    drum_hz: f32,
    split: Svf,
    horn_ring: Ring,
    drum_ring: Ring,
    dc: [Svf; 2],
    sr: f32,
}

impl Post {
    pub fn new(sr: f32) -> Self {
        let ring = |ms: f32| Ring::new((sr * ms / 1000.0) as usize + 8);
        let cab = [Svf::new(4300.0, 0.75, sr), Svf::new(4600.0, 0.6, sr), Svf::new(85.0, 0.8, sr)];
        let mut cab_pk = Biquad::default();
        cab_pk.peak(2300.0, 0.9, 5.0, sr);
        Post {
            body: [[Biquad::default(); 5]; 2],
            body_key: (usize::MAX, 0),
            board: [ring(40.0), ring(40.0), ring(50.0), ring(60.0)],
            board_lp: [0.0; 4],
            amp_hp: [Svf::new(110.0, 0.7, sr); 2],
            cab: [cab; 2],
            cab_pk: [cab_pk; 2],
            lfo: 0.0,
            horn: 0.0,
            drum: 0.0,
            horn_hz: 0.8,
            drum_hz: 0.7,
            split: Svf::new(800.0, 0.7, sr),
            horn_ring: ring(6.0),
            drum_ring: ring(6.0),
            dc: [Svf::new(18.0, 0.7, sr); 2],
            sr,
        }
    }

    pub fn reset(&mut self) {
        for r in self.board.iter_mut().chain([&mut self.horn_ring, &mut self.drum_ring]) {
            r.clear();
        }
        self.board_lp = [0.0; 4];
        self.body_key.0 = usize::MAX;
    }

    pub fn run(&mut self, engine: Engine, buf: &mut [[f32; 2]], cx: &Ctx) {
        match engine {
            Engine::Piano => self.soundboard(buf, cx.p(5) * 0.55),
            Engine::EPiano => {
                let depth = cx.p(4) * 0.75;
                let dt = cx.p(5) / self.sr;
                for x in buf.iter_mut() {
                    self.lfo = (self.lfo + dt).fract();
                    let m = fsin(self.lfo) * depth;
                    // Suitcase tremolo pans rather than ducks.
                    x[0] *= 1.0 - depth * 0.35 + m * 0.6;
                    x[1] *= 1.0 - depth * 0.35 - m * 0.6;
                }
            }
            Engine::Strings => self.guitar(buf, cx),
            Engine::Organ => self.rotary(buf, cx),
            Engine::Mallet if cx.p(4) > 0.001 => {
                let dt = cx.p(5) / self.sr;
                let d = cx.p(4) * 0.4;
                for x in buf.iter_mut() {
                    self.lfo = (self.lfo + dt).fract();
                    let g = 1.0 - d + fsin(self.lfo) * d;
                    x[0] *= g;
                    x[1] *= g;
                }
            }
            _ => {}
        }
        for x in buf.iter_mut() {
            for ch in 0..2 {
                x[ch] = self.dc[ch].hp(x[ch]);
            }
        }
    }

    /// Four short, damped, cross-coupled delays: the wooden bloom under a piano.
    fn soundboard(&mut self, buf: &mut [[f32; 2]], amt: f32) {
        if amt < 0.005 {
            return;
        }
        let d = [0.0113, 0.0177, 0.0239, 0.0311].map(|s| (s * self.sr) as usize);
        for x in buf {
            let r = [self.board[0].at(d[0]), self.board[1].at(d[1]), self.board[2].at(d[2]), self.board[3].at(d[3])];
            let half = (r[0] + r[1] + r[2] + r[3]) * 0.5;
            for i in 0..4 {
                let input = x[i & 1] * if i < 2 { 0.6 } else { -0.6 };
                let y = (r[i] - half) * 0.80;
                self.board_lp[i] += (y - self.board_lp[i]) * 0.28;
                self.board[i].push(input + self.board_lp[i]);
            }
            x[0] += (r[0] - r[3]) * amt;
            x[1] += (r[1] - r[2]) * amt;
        }
    }

    fn guitar(&mut self, buf: &mut [[f32; 2]], cx: &Ctx) {
        let kind = cx.p(0) as usize;
        let key = (kind, self.sr as u32);
        if self.body_key != key {
            self.body_key = key;
            // Air and top-plate resonances of each body: (Hz, Q, dB)
            let set: [(f32, f32, f32); 5] = match kind {
                0 => [(104.0, 3.5, 5.0), (205.0, 4.0, 5.0), (410.0, 3.0, 2.5), (1400.0, 1.2, -2.5), (5200.0, 0.8, 3.0)],
                1 => [(98.0, 3.0, 5.0), (192.0, 3.5, 5.5), (380.0, 2.5, 3.0), (900.0, 1.4, 2.0), (4500.0, 0.7, -3.0)],
                2 => [(150.0, 2.0, 3.0), (310.0, 2.5, 3.0), (720.0, 2.0, 2.0), (2400.0, 1.0, -1.5), (6500.0, 0.7, 1.5)],
                3 => [(62.0, 2.0, 4.0), (110.0, 2.5, 4.5), (240.0, 2.0, 2.0), (750.0, 1.2, 3.0), (3500.0, 0.7, -4.0)],
                4 => [(90.0, 0.9, -2.0), (400.0, 0.8, -1.5), (1200.0, 1.0, 1.0), (3200.0, 1.3, 3.5), (6000.0, 0.8, -2.0)],
                _ => [(70.0, 1.0, 2.0), (250.0, 0.9, -2.5), (800.0, 1.1, 2.5), (2400.0, 1.2, 2.0), (5000.0, 0.8, -4.0)],
            };
            for ch in &mut self.body {
                for (b, (hz, q, g)) in ch.iter_mut().zip(set) {
                    b.peak(hz, q, g, self.sr);
                }
            }
        }
        let drive = cx.p(8);
        let cab = cx.p(9);
        let pre = 1.0 + drive * drive * 60.0;
        let post = 1.0 / (1.0 + drive * 3.2);
        for x in buf {
            if drive > 0.01 {
                // Pickups sum to mono in front of the amp.
                let m = (x[0] + x[1]) * 0.5;
                x[0] = lerp(x[0], m, 0.85);
                x[1] = lerp(x[1], m, 0.85);
            }
            for ch in 0..2 {
                let mut s = x[ch];
                for b in &mut self.body[ch] {
                    s = b.run(s);
                }
                if drive > 0.01 {
                    let t = self.amp_hp[ch].hp(s) * pre;
                    // Two asymmetric stages, like a preamp into a power amp.
                    let a = sat(t + 0.18) - 0.178;
                    s = sat(a * (1.0 + drive * 1.6)) * post * 1.25;
                }
                if cab > 0.01 {
                    let c = &mut self.cab[ch];
                    let mut y = self.cab_pk[ch].run(s);
                    y = c[0].lp(y);
                    y = c[1].lp(y);
                    y = c[2].hp(y);
                    s = lerp(s, y, cab);
                }
                x[ch] = s;
            }
        }
    }

    /// Leslie cabinet: horn and drum spin separately, each with doppler and directivity.
    fn rotary(&mut self, buf: &mut [[f32; 2]], cx: &Ctx) {
        let speed = cx.p(11);
        let drive = cx.p(12);
        let pre = 1.0 + drive * 5.0;
        let post = 1.0 / (1.0 + drive * 1.8);
        let sr = self.sr;
        let (ht, dt) = (lerp(0.8, 6.8, speed), lerp(0.66, 5.7, speed));
        let k = 1.0 - (-(buf.len() as f32) / (sr * 0.7)).exp();
        self.horn_hz += (ht - self.horn_hz) * k;
        self.drum_hz += (dt - self.drum_hz) * k * 0.4;
        for x in buf {
            let m = sat((x[0] + x[1]) * 0.5 * pre + 0.05) * post;
            let (lo, _, _) = self.split.run(m);
            self.horn_ring.push(m - lo);
            self.drum_ring.push(lo);
            self.horn = (self.horn + self.horn_hz / sr).fract();
            self.drum = (self.drum + self.drum_hz / sr).fract();
            for (ch, o) in x.iter_mut().enumerate() {
                let ofs = ch as f32 * 0.27;
                let a = fsin(self.horn + ofs);
                let b = fsin(self.drum + ofs);
                let h = self.horn_ring.read((0.0011 + 0.00042 * a) * sr);
                let d = self.drum_ring.read((0.0011 + 0.00022 * b) * sr);
                *o = h * (0.78 + 0.3 * a) * 1.15 + d * (0.88 + 0.14 * b) * 1.1;
            }
        }
    }
}
