//! Piano, electric piano and organ.

use super::{Ctx, NoteOn, ParamDef, lin, pct};
use crate::dsp::*;

pub const PIANO: &[ParamDef] = &[
    pct("Brightness", 0.5),
    pct("Hammer", 0.5),
    lin("Sustain", 0.2, 2.0, 1.0, "x"),
    lin("Detune", 0.0, 12.0, 1.2, "ct"),
    pct("Width", 0.6),
    pct("Soundboard", 0.4),
    pct("Key noise", 0.35),
    lin("Damper", 0.03, 1.5, 0.16, "s"),
];

pub struct Piano {
    bank: Bank,
    thump: Bank,
    rng: Rng,
    noise: f32,
    noise_k: f32,
    noise_f: Svf,
    ramp: f32,
    ramp_k: f32,
    gain: f32,
    undamped: bool,
    check: u8,
    live: bool,
}

impl Piano {
    pub fn new(n: NoteOn, cx: &Ctx) -> Self {
        let sr = cx.sr;
        let key = (n.pitch - 20.0).clamp(1.0, 95.0);
        let f0 = midi_hz(n.pitch);
        // Stiffness makes upper partials progressively sharp, most strongly at both keyboard ends.
        let b = (0.0926 * key - 13.2).exp() + (-0.0847 * key - 8.0).exp();
        let bright = cx.p(0);
        let hard = cx.p(1);
        let vel = n.vel.clamp(0.02, 1.0);
        // Felt hammers get harder with force, so loud notes reach much further up the spectrum.
        let fc = (450.0 + 3900.0 * vel.powf(1.5) * (0.4 + 1.2 * hard) + f0 * (0.9 + 1.4 * vel))
            * 2f32.powf((bright - 0.5) * 2.6);
        let mut rng = Rng::new(n.pitch as u32 * 7919 + 17);
        let sustain = cx.p(2).max(0.05);
        let r0 = 6.9 / (13.0 * 2f32.powf(-(n.pitch - 33.0) / 17.0) * sustain);
        let width = cx.p(4);
        let cents = cx.p(3);
        let mut bank = Bank::new();
        let norm = (1.0 + b).sqrt();
        let key_pan = ((n.pitch - 60.0) / 48.0).clamp(-1.0, 1.0) * 0.5 * width;
        for i in 1..=(BANK / 2) {
            let k = i as f32;
            let f = f0 * k * (1.0 + b * k * k).sqrt() / norm;
            if f > (sr * 0.45).min(14_000.0) {
                break;
            }
            // Hammer strikes at roughly one eighth of the string.
            let strike = (std::f32::consts::PI * k * 0.122).sin().abs() * 0.88 + 0.12;
            let tilt = k.powf(-0.62) * (-(f / fc).powf(1.05)).exp();
            let board = f * f / (f * f + 75.0 * 75.0) / (1.0 + (f / 5200.0).powi(2));
            let ripple = db(rng.bi() * 3.0);
            let amp = strike * tilt * board * ripple;
            let rate = r0 * (1.0 + 0.16 * (k - 1.0)) + 0.55 * (f / 1000.0).powf(1.5) / sustain.max(0.5);
            let pan = key_pan + rng.bi() * 0.7 * width;
            // Two string groups: one sheds energy into the bridge quickly, the other rings on.
            let det = 2f32.powf(cents * (0.6 + 0.4 * rng.uni()) / 1200.0);
            bank.add(f, amp * 0.74, 6.9 / (rate * 2.1), pan, sr);
            bank.add(f * det, amp * 0.36, 6.9 / (rate * 0.62), -pan * 0.8, sr);
        }
        let mut thump = Bank::new();
        for (f, d, a) in [(78.0, 0.11, 1.0), (127.0, 0.08, 0.8), (211.0, 0.06, 0.6), (430.0, 0.035, 0.35)] {
            thump.add(f * (0.96 + 0.08 * rng.uni()), a, d, rng.bi() * 0.4, sr);
        }
        // Even out loudness across the keyboard, then apply a natural dynamic curve.
        let gain = 0.36 * vel.powf(1.35) * 2f32.powf(-(n.pitch - 60.0) / 90.0);
        Piano {
            bank,
            thump,
            rng: Rng::new(n.seed),
            noise: 1.0,
            noise_k: t60(0.028, sr),
            noise_f: Svf::new((f0 * 3.0).clamp(900.0, 4200.0), 0.8, sr),
            ramp: 0.0,
            ramp_k: smooth_coef(lerp(0.0016, 0.0004, vel), sr),
            gain,
            undamped: n.pitch >= 90.0,
            check: 0,
            live: true,
        }
    }
    pub fn render(&mut self, out: &mut [[f32; 2]], cx: &Ctx) {
        let mut tmp = [[0.0f32; 2]; 64];
        let knock = cx.p(6);
        for chunk in out.chunks_mut(64) {
            let t = &mut tmp[..chunk.len()];
            t.fill([0.0; 2]);
            self.bank.render(t, 1.0);
            self.thump.render(t, knock * 0.32);
            for (o, x) in chunk.iter_mut().zip(t) {
                self.ramp += (1.0 - self.ramp) * self.ramp_k;
                self.noise *= self.noise_k;
                let nz = self.noise_f.bp(self.rng.bi() * self.noise) * knock * 0.55;
                let g = self.gain * self.ramp;
                o[0] += (x[0] + nz) * g;
                o[1] += (x[1] + nz) * g;
            }
        }
        self.check = self.check.wrapping_add(1);
        if self.check.is_multiple_of(16) {
            self.live = self.bank.alive();
        }
    }
    pub fn release(&mut self, cx: &Ctx) {
        if !self.undamped {
            self.bank.damp(cx.p(7) * 2.4, cx.sr);
        }
    }
    pub fn alive(&self) -> bool {
        self.live
    }
}

pub const EPIANO: &[ParamDef] = &[
    pct("Tine", 0.45),
    pct("Bark", 0.4),
    lin("Decay", 0.3, 2.5, 1.0, "x"),
    pct("Tone", 0.7),
    pct("Tremolo", 0.35),
    lin("Trem rate", 0.5, 9.0, 4.6, "Hz"),
    pct("Pickup offset", 0.35),
    lin("Damper", 0.03, 1.0, 0.12, "s"),
];

pub struct EPiano {
    ph: [f32; 3],
    dt: [f32; 3],
    amp: [f32; 3],
    k: [f32; 3],
    vel: f32,
    rest: f32,
    ofs: f32,
    drive: f32,
    lp: Svf,
    hp: Svf,
    key: Rng,
    click: f32,
    ramp: f32,
    pan: [f32; 2],
}

impl EPiano {
    pub fn new(n: NoteOn, cx: &Ctx) -> Self {
        let sr = cx.sr;
        let f = midi_hz(n.pitch);
        let vel = n.vel;
        let long = 7.0 * 2f32.powf(-(n.pitch - 48.0) / 20.0) * cx.p(2);
        let tine = cx.p(0) * (0.25 + 0.75 * vel);
        let hi = |r: f32| if f * r < sr * 0.4 { 1.0 } else { 0.0 };
        let ofs = 0.12 + cx.p(6) * 0.9;
        let drive = 0.35 + cx.p(1) * 2.0 * (0.25 + 0.75 * vel * vel) * 2f32.powf(-(n.pitch - 60.0) / 60.0);
        EPiano {
            ph: [0.0; 3],
            dt: [f / sr, f * 6.27 / sr, f * 17.55 / sr],
            amp: [1.0, tine * 0.6 * hi(6.27), tine * 0.2 * hi(17.55)],
            k: [t60(long, sr), t60((long * 0.16).min(1.1), sr), t60(0.12, sr)],
            vel: vel.powf(1.2),
            rest: 1.0 / (1.0 + ofs * ofs),
            ofs,
            drive,
            lp: Svf::new((900.0 + 7000.0 * cx.p(3) * (0.4 + 0.6 * vel)).max(f * 1.5), 0.7, sr),
            hp: Svf::new(35.0, 0.7, sr),
            key: Rng::new(n.seed),
            click: 0.2 * vel,
            ramp: 0.0,
            pan: pan_gains((n.pitch - 60.0) / 90.0),
        }
    }
    pub fn render(&mut self, out: &mut [[f32; 2]], _: &Ctx) {
        for o in out {
            let mut x = 0.0;
            for i in 0..3 {
                x += fsin(self.ph[i]) * self.amp[i];
                self.amp[i] *= self.k[i];
                self.ph[i] += self.dt[i];
                self.ph[i] -= self.ph[i].floor();
            }
            self.ramp += (1.0 - self.ramp) * 0.02;
            // The tine swings past a magnetic pickup; its flux curve creates the bark.
            let d = x * self.drive - self.ofs;
            let flux = (1.0 / (1.0 + d * d) - self.rest) / self.drive.max(0.6);
            self.click *= 0.996;
            let y = self.hp.hp(self.lp.lp(flux * 1.5 + self.key.bi() * self.click * 0.12));
            let y = y * self.vel * self.ramp * 0.58;
            o[0] += y * self.pan[0];
            o[1] += y * self.pan[1];
        }
    }
    pub fn release(&mut self, cx: &Ctx) {
        let r = t60(cx.p(7) * 2.0, cx.sr);
        self.k = [r; 3];
    }
    pub fn alive(&self) -> bool {
        self.amp[0] > 1e-4
    }
}

pub const ORGAN: &[ParamDef] = &[
    pct("16'", 1.0),
    pct("5 1/3'", 1.0),
    pct("8'", 1.0),
    pct("4'", 0.0),
    pct("2 2/3'", 0.0),
    pct("2'", 0.0),
    pct("1 3/5'", 0.0),
    pct("1 1/3'", 0.0),
    pct("1'", 0.0),
    pct("Percussion", 0.4),
    pct("Key click", 0.3),
    pct("Rotor speed", 0.0),
    pct("Overdrive", 0.2),
];

const DRAWBARS: [f32; 9] = [0.5, 1.498, 1.0, 2.0, 2.997, 4.0, 5.04, 5.993, 8.0];

pub struct Organ {
    ph: [f32; 9],
    dt: [f32; 9],
    env: Env,
    perc: f32,
    perc_k: f32,
    perc_ph: f32,
    click: f32,
    rng: Rng,
    f: Svf,
}

impl Organ {
    pub fn new(n: NoteOn, cx: &Ctx) -> Self {
        let f = midi_hz(n.pitch);
        let mut rng = Rng::new(n.seed);
        let mut ph = [0.0; 9];
        let mut dt = [0.0; 9];
        for i in 0..9 {
            // Real tonewheels fold back once they run out of teeth.
            let mut h = f * DRAWBARS[i];
            while h > 6000.0 {
                h *= 0.5;
            }
            ph[i] = rng.uni();
            dt[i] = h / cx.sr;
        }
        Organ {
            ph,
            dt,
            env: Env::new(0.003, 0.1, 1.0, 0.012, cx.sr),
            perc: 1.0,
            perc_k: t60(0.55, cx.sr),
            perc_ph: 0.0,
            click: 1.0,
            rng,
            f: Svf::new(2600.0, 0.7, cx.sr),
        }
    }
    pub fn render(&mut self, out: &mut [[f32; 2]], cx: &Ctx) {
        let mut bars = [0.0; 9];
        let mut total = 0.35;
        for (i, b) in bars.iter_mut().enumerate() {
            *b = cx.p(i) * cx.p(i);
            total += *b;
        }
        let g = 0.26 / total.sqrt();
        let click_k = t60(0.012, cx.sr);
        for o in out {
            let mut x = 0.0;
            for i in 0..9 {
                x += fsin(self.ph[i]) * bars[i];
                self.ph[i] += self.dt[i];
                if self.ph[i] >= 1.0 {
                    self.ph[i] -= 1.0;
                }
            }
            self.perc *= self.perc_k;
            self.perc_ph += self.dt[4];
            self.perc_ph -= self.perc_ph.floor();
            x += fsin(self.perc_ph) * self.perc * cx.p(9) * 1.3;
            self.click *= click_k;
            x += self.f.bp(self.rng.bi()) * self.click * cx.p(10) * 2.0;
            let y = x * g * self.env.tick();
            o[0] += y;
            o[1] += y;
        }
    }
    pub fn release(&mut self, _: &Ctx) {
        self.click = 0.5;
        self.env.release();
    }
    pub fn alive(&self) -> bool {
        self.env.alive()
    }
}
