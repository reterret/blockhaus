//! Instruments. Every engine describes its knobs with `ParamDef`s, spawns `Voice`s and may
//! colour the summed channel in `Post` (speaker cabinets, soundboards, rotary speakers).

mod drums;
mod ensemble;
mod keys;
mod mallet;
mod pluck;
mod post;
mod sampler;
mod synth;

pub use drums::{DRUM_NAMES, gm_drum};
pub use post::Post;
pub use sampler::Sample;
pub use synth::MONO_PARAM as MONO;

use serde::{Deserialize, Serialize};

pub const MAX_PARAMS: usize = 28;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Engine {
    Piano,
    EPiano,
    Organ,
    Strings,
    Mallet,
    Ensemble,
    Synth,
    Fm,
    Drum,
    Kit,
    Sampler,
}

#[derive(Clone, Copy)]
pub enum Scale {
    Lin,
    Exp,
    Pick(&'static [&'static str]),
}

pub struct ParamDef {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub def: f32,
    pub scale: Scale,
    pub unit: &'static str,
}

impl ParamDef {
    pub fn to_unit(&self, v: f32) -> f32 {
        match self.scale {
            Scale::Exp => (v.max(self.min) / self.min).ln() / (self.max / self.min).ln(),
            _ => (v - self.min) / (self.max - self.min),
        }
        .clamp(0.0, 1.0)
    }
    pub fn from_unit(&self, u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        match self.scale {
            Scale::Exp => self.min * (self.max / self.min).powf(u),
            Scale::Lin => self.min + (self.max - self.min) * u,
            Scale::Pick(_) => (self.min + (self.max - self.min) * u).round(),
        }
    }
    pub fn show(&self, v: f32) -> String {
        match self.scale {
            Scale::Pick(names) => names[(v.max(0.0) as usize).min(names.len() - 1)].to_string(),
            _ => match self.unit {
                "%" => format!("{:.0}%", v * 100.0),
                "s" if v < 1.0 => format!("{:.0} ms", v * 1000.0),
                "s" => format!("{v:.2} s"),
                "Hz" if v >= 1000.0 => format!("{:.1} kHz", v / 1000.0),
                "Hz" if v < 20.0 => format!("{v:.1} Hz"),
                "Hz" => format!("{v:.0} Hz"),
                "st" => format!("{v:+.1} st"),
                "ct" => format!("{v:.0} ct"),
                "" => format!("{v:.2}"),
                u => format!("{v:.1} {u}"),
            },
        }
    }
}

const fn pct(name: &'static str, def: f32) -> ParamDef {
    ParamDef { name, min: 0.0, max: 1.0, def, scale: Scale::Lin, unit: "%" }
}
const fn lin(name: &'static str, min: f32, max: f32, def: f32, unit: &'static str) -> ParamDef {
    ParamDef { name, min, max, def, scale: Scale::Lin, unit }
}
const fn exp(name: &'static str, min: f32, max: f32, def: f32, unit: &'static str) -> ParamDef {
    ParamDef { name, min, max, def, scale: Scale::Exp, unit }
}
const fn pick(name: &'static str, names: &'static [&'static str], def: f32) -> ParamDef {
    let max = (names.len() - 1) as f32;
    ParamDef { name, min: 0.0, max, def, scale: Scale::Pick(names), unit: "" }
}

impl Engine {
    pub fn params(self) -> &'static [ParamDef] {
        match self {
            Engine::Piano => keys::PIANO,
            Engine::EPiano => keys::EPIANO,
            Engine::Organ => keys::ORGAN,
            Engine::Strings => pluck::PARAMS,
            Engine::Mallet => mallet::PARAMS,
            Engine::Ensemble => ensemble::PARAMS,
            Engine::Synth => synth::PARAMS,
            Engine::Fm => synth::FM_PARAMS,
            Engine::Drum => drums::PARAMS,
            Engine::Kit => drums::KIT_PARAMS,
            Engine::Sampler => sampler::PARAMS,
        }
    }
    pub fn defaults(self) -> Vec<f32> {
        self.params().iter().map(|p| p.def).collect()
    }
    pub fn label(self) -> &'static str {
        match self {
            Engine::Piano => "Modelled piano",
            Engine::EPiano => "Tine piano",
            Engine::Organ => "Drawbar organ",
            Engine::Strings => "Plucked string",
            Engine::Mallet => "Struck bar",
            Engine::Ensemble => "Section",
            Engine::Synth => "Analog synth",
            Engine::Fm => "FM synth",
            Engine::Drum => "Drum",
            Engine::Kit => "Drum kit",
            Engine::Sampler => "Sampler",
        }
    }
    pub fn is_drum(self) -> bool {
        matches!(self, Engine::Drum | Engine::Kit)
    }
}

/// What a voice can see while rendering. `p` holds live knob values.
#[derive(Clone, Copy)]
pub struct Ctx<'a> {
    pub sr: f32,
    pub bpm: f32,
    /// Song position in beats, for tempo-synced modulation.
    pub beat: f64,
    pub p: &'a [f32],
    pub sample: Option<&'a Sample>,
}

impl Ctx<'_> {
    #[inline]
    pub fn p(&self, i: usize) -> f32 {
        self.p.get(i).copied().unwrap_or(0.0)
    }
}

#[derive(Clone, Copy)]
pub struct NoteOn {
    pub pitch: f32,
    pub vel: f32,
    /// Pitch of the previous note, for glide.
    pub from: Option<f32>,
    pub seed: u32,
}

/// Voices live inline in a preallocated pool, so starting a note never allocates.
#[allow(clippy::large_enum_variant)]
pub enum Voice {
    Piano(keys::Piano),
    EPiano(keys::EPiano),
    Organ(keys::Organ),
    Pluck(pluck::Pluck),
    Mallet(mallet::Mallet),
    Ensemble(ensemble::Ensemble),
    Synth(synth::Synth),
    Fm(synth::Fm),
    Drum(drums::Drum),
    Sampler(sampler::Player),
}

macro_rules! each {
    ($s:expr, $v:ident => $e:expr) => {
        match $s {
            Voice::Piano($v) => $e,
            Voice::EPiano($v) => $e,
            Voice::Organ($v) => $e,
            Voice::Pluck($v) => $e,
            Voice::Mallet($v) => $e,
            Voice::Ensemble($v) => $e,
            Voice::Synth($v) => $e,
            Voice::Fm($v) => $e,
            Voice::Drum($v) => $e,
            Voice::Sampler($v) => $e,
        }
    };
}

impl Voice {
    pub fn new(engine: Engine, n: NoteOn, cx: &Ctx) -> Voice {
        match engine {
            Engine::Piano => Voice::Piano(keys::Piano::new(n, cx)),
            Engine::EPiano => Voice::EPiano(keys::EPiano::new(n, cx)),
            Engine::Organ => Voice::Organ(keys::Organ::new(n, cx)),
            Engine::Strings => Voice::Pluck(pluck::Pluck::new(n, cx)),
            Engine::Mallet => Voice::Mallet(mallet::Mallet::new(n, cx)),
            Engine::Ensemble => Voice::Ensemble(ensemble::Ensemble::new(n, cx)),
            Engine::Synth => Voice::Synth(synth::Synth::new(n, cx)),
            Engine::Fm => Voice::Fm(synth::Fm::new(n, cx)),
            Engine::Drum => Voice::Drum(drums::Drum::new(n, cx)),
            Engine::Kit => Voice::Drum(drums::Drum::from_kit(n, cx)),
            Engine::Sampler => Voice::Sampler(sampler::Player::new(n, cx)),
        }
    }
    /// Adds this voice to `out`.
    pub fn render(&mut self, out: &mut [[f32; 2]], cx: &Ctx) {
        each!(self, v => v.render(out, cx))
    }
    pub fn release(&mut self, cx: &Ctx) {
        each!(self, v => v.release(cx))
    }
    pub fn alive(&self) -> bool {
        each!(self, v => v.alive())
    }
    /// Legato: moves a sounding mono synth voice to a new pitch.
    pub fn glide_to(&mut self, pitch: f32) -> bool {
        if let Voice::Synth(s) = self {
            s.glide_to(pitch);
            return true;
        }
        false
    }
}
