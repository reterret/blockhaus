//! The song: channels, patterns and the clips that arrange them.

use crate::inst::{Engine, Sample};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Ticks per sixteenth step.
pub const STEP: u32 = 24;
pub const BEAT: u32 = STEP * 4;
pub const BAR: u32 = BEAT * 4;
pub const MAX_CHANNELS: usize = 32;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Note {
    /// Channel id this note plays.
    pub ch: u8,
    pub start: u32,
    pub len: u32,
    pub pitch: u8,
    pub vel: f32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Pattern {
    pub name: String,
    pub color: u8,
    pub len: u32,
    pub notes: Vec<Note>,
}

impl Pattern {
    pub fn new(name: impl Into<String>, color: u8) -> Self {
        Pattern { name: name.into(), color, len: BAR, notes: vec![] }
    }
    pub fn channel(&self, ch: u8) -> impl Iterator<Item = &Note> {
        self.notes.iter().filter(move |n| n.ch == ch)
    }
    /// The note that starts inside a step, if any.
    pub fn step(&self, ch: u8, step: u32) -> Option<usize> {
        self.notes.iter().position(|n| n.ch == ch && n.start / STEP == step)
    }
    pub fn toggle_step(&mut self, ch: u8, step: u32, pitch: u8) -> bool {
        if self.step(ch, step).is_some() {
            self.notes.retain(|n| !(n.ch == ch && n.start / STEP == step));
            false
        } else {
            self.notes.push(Note { ch, start: step * STEP, len: STEP, pitch, vel: 0.8 });
            true
        }
    }
}

/// Mixer settings of a channel.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Strip {
    pub vol: f32,
    pub pan: f32,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    /// -1 closes a low-pass, +1 closes a high-pass, 0 is out of circuit.
    pub filter: f32,
    pub drive: f32,
    pub comp: f32,
    pub chorus: f32,
    pub delay: f32,
    pub reverb: f32,
    /// How far kicks push this channel down.
    pub pump: f32,
}

impl Default for Strip {
    fn default() -> Self {
        Strip {
            vol: 0.75,
            pan: 0.0,
            low: 0.0,
            mid: 0.0,
            high: 0.0,
            filter: 0.0,
            drive: 0.0,
            comp: 0.0,
            chorus: 0.0,
            delay: 0.0,
            reverb: 0.0,
            pump: 0.0,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Channel {
    /// Stable slot in 0..MAX_CHANNELS; notes and audio voices refer to it.
    pub id: u8,
    pub name: String,
    pub color: u8,
    pub engine: Engine,
    pub preset: String,
    pub p: Vec<f32>,
    pub strip: Strip,
    pub mute: bool,
    pub solo: bool,
    /// Pitch used when a step is switched on.
    pub root: u8,
    #[serde(with = "crate::io::sample_serde", default)]
    pub sample: Option<Arc<Sample>>,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Clip {
    pub pattern: usize,
    pub track: usize,
    pub start: u32,
    pub len: u32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Track {
    pub name: String,
    pub mute: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Master {
    pub vol: f32,
    pub glue: f32,
    pub room: f32,
    pub damp: f32,
    /// Index into `DELAY_TIMES`.
    pub delay: usize,
    pub feedback: f32,
}

pub const DELAY_TIMES: [(&str, f32); 6] =
    [("1/16", 0.25), ("1/8 T", 1.0 / 3.0), ("1/8", 0.5), ("1/8 D", 0.75), ("1/4", 1.0), ("1/4 D", 1.5)];

impl Default for Master {
    fn default() -> Self {
        Master { vol: 0.8, glue: 0.3, room: 0.5, damp: 0.4, delay: 3, feedback: 0.35 }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub bpm: f32,
    pub swing: f32,
    pub channels: Vec<Channel>,
    pub patterns: Vec<Pattern>,
    pub tracks: Vec<Track>,
    pub clips: Vec<Clip>,
    pub master: Master,
    /// Root note 0..12 and index into the scale table, used by the note grid.
    pub key: u8,
    pub scale: usize,
    /// Index into `ideas::PROGRESSIONS`; bass lines and tunes follow it.
    #[serde(default)]
    pub progression: usize,
}

impl Default for Project {
    fn default() -> Self {
        Project {
            name: "Untitled".into(),
            bpm: 120.0,
            swing: 0.0,
            channels: vec![],
            patterns: vec![Pattern::new("Pattern 1", 0)],
            tracks: (1..=12).map(|i| Track { name: format!("Track {i}"), mute: false }).collect(),
            clips: vec![],
            master: Master::default(),
            key: 0,
            scale: 0,
            progression: 0,
        }
    }
}

pub const SCALES: [(&str, &[u8]); 9] = [
    ("Chromatic", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
    ("Major", &[0, 2, 4, 5, 7, 9, 11]),
    ("Minor", &[0, 2, 3, 5, 7, 8, 10]),
    ("Harmonic minor", &[0, 2, 3, 5, 7, 8, 11]),
    ("Dorian", &[0, 2, 3, 5, 7, 9, 10]),
    ("Mixolydian", &[0, 2, 4, 5, 7, 9, 10]),
    ("Major pentatonic", &[0, 2, 4, 7, 9]),
    ("Minor pentatonic", &[0, 3, 5, 7, 10]),
    ("Blues", &[0, 3, 5, 6, 7, 10]),
];

pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

pub fn note_name(p: u8) -> String {
    format!("{}{}", NOTE_NAMES[p as usize % 12], p as i32 / 12 - 1)
}

impl Project {
    pub fn channel(&self, id: u8) -> Option<&Channel> {
        self.channels.iter().find(|c| c.id == id)
    }
    pub fn free_id(&self) -> Option<u8> {
        (0..MAX_CHANNELS as u8).find(|i| self.channels.iter().all(|c| c.id != *i))
    }
    /// End of the last clip, rounded up to a bar.
    pub fn song_len(&self) -> u32 {
        let end = self.clips.iter().map(|c| c.start + c.len).max().unwrap_or(0);
        end.div_ceil(BAR).max(1) * BAR
    }
    pub fn in_scale(&self, pitch: u8) -> bool {
        SCALES[self.scale.min(SCALES.len() - 1)].1.contains(&((pitch + 12 - self.key) % 12))
    }
    /// Scale-correct chord of `size` stacked thirds starting at `pitch`.
    pub fn chord(&self, pitch: u8, size: usize) -> Vec<u8> {
        let scale = SCALES[self.scale.min(SCALES.len() - 1)].1;
        if scale.len() == 12 {
            return [0u8, 4, 7, 11, 14].iter().take(size).map(|i| pitch.saturating_add(*i).min(127)).collect();
        }
        let notes: Vec<u8> = (pitch..=pitch.saturating_add(36).min(127)).filter(|p| self.in_scale(*p)).collect();
        let skip = if scale.len() < 7 { 1 } else { 2 };
        let mut v: Vec<u8> = (0..size).filter_map(|i| notes.get(i * skip).copied()).collect();
        if v.first() != Some(&pitch) {
            v.insert(0, pitch);
            v.truncate(size);
        }
        v
    }
    pub fn remove_channel(&mut self, id: u8) {
        self.channels.retain(|c| c.id != id);
        for p in &mut self.patterns {
            p.notes.retain(|n| n.ch != id);
        }
    }
    pub fn remove_pattern(&mut self, i: usize) {
        if self.patterns.len() < 2 || i >= self.patterns.len() {
            return;
        }
        self.patterns.remove(i);
        self.clips.retain(|c| c.pattern != i);
        for c in &mut self.clips {
            if c.pattern > i {
                c.pattern -= 1;
            }
        }
    }
    /// Brings a loaded file into a state the engine and UI can rely on.
    pub fn repair(&mut self) {
        self.bpm = if self.bpm.is_finite() { self.bpm.clamp(40.0, 240.0) } else { 120.0 };
        self.swing = self.swing.clamp(0.0, 1.0);
        self.key %= 12;
        self.scale = self.scale.min(SCALES.len() - 1);
        self.progression = self.progression.min(crate::ideas::PROGRESSIONS.len() - 1);
        self.master.delay = self.master.delay.min(DELAY_TIMES.len() - 1);
        self.channels.truncate(MAX_CHANNELS);
        let mut seen = [false; MAX_CHANNELS];
        self.channels.retain(|c| {
            let ok = (c.id as usize) < MAX_CHANNELS && !seen[c.id as usize];
            if ok {
                seen[c.id as usize] = true;
            }
            ok
        });
        for c in &mut self.channels {
            let defs = c.engine.params();
            c.p.truncate(defs.len());
            for (i, d) in defs.iter().enumerate() {
                match c.p.get_mut(i) {
                    Some(v) => *v = if v.is_finite() { v.clamp(d.min, d.max) } else { d.def },
                    None => c.p.push(d.def),
                }
            }
            c.root = c.root.min(127);
        }
        if self.patterns.is_empty() {
            self.patterns.push(Pattern::new("Pattern 1", 0));
        }
        for p in &mut self.patterns {
            p.len = p.len.clamp(STEP, BAR * 64);
            p.notes.retain(|n| (n.ch as usize) < MAX_CHANNELS && seen[n.ch as usize] && n.len > 0 && n.pitch < 128);
        }
        while self.tracks.len() < 12 {
            self.tracks.push(Track { name: format!("Track {}", self.tracks.len() + 1), mute: false });
        }
        let (np, nt) = (self.patterns.len(), self.tracks.len());
        self.clips.retain(|c| c.pattern < np && c.track < nt && c.len > 0);
    }
}
