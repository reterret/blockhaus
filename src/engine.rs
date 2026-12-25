//! Real-time audio engine: turns project snapshots and commands into sound.

use crate::dsp::flush_denormals;
use crate::fx::{Echo, MasterFx, Reverb, StripFx};
use crate::inst::{Ctx, Engine, MAX_PARAMS, NoteOn, Post, Voice};
use crate::model::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender};

const BLOCK: usize = 64;
const VOICES: usize = 20;
/// The slot after the last channel auditions presets from the sound library.
pub const PREVIEW: usize = MAX_CHANNELS;
const SLOTS: usize = MAX_CHANNELS + 1;
pub const SCOPE: usize = 1024;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    Pattern(usize),
    Song,
}

pub enum Cmd {
    Project(Arc<Project>),
    /// Replaces the instrument in the audition slot.
    Preview(Arc<Channel>),
    Play(Source),
    /// Switches what plays without stopping.
    Source(Source),
    Stop,
    Seek(u32),
    Loop(Option<(u32, u32)>),
    Metronome(bool),
    NoteOn { slot: u8, pitch: u8, vel: f32 },
    NoteOff { slot: u8, pitch: u8 },
    Panic,
}

/// Data dropped by the audio thread is handed back so it is freed elsewhere.
#[allow(dead_code)]
pub enum Trash {
    Project(Arc<Project>),
    Channel(Arc<Channel>),
}

/// Lock-free readouts for the UI.
pub struct Shared {
    pub playing: AtomicBool,
    pos: AtomicU64,
    pub peaks: [AtomicU32; SLOTS],
    pub master: [AtomicU32; 2],
    pub scope: Vec<AtomicU32>,
    pub scope_at: AtomicU32,
    pub load: AtomicU32,
}

impl Shared {
    pub fn new() -> Self {
        Shared {
            playing: AtomicBool::new(false),
            pos: AtomicU64::new(0),
            peaks: std::array::from_fn(|_| AtomicU32::new(0)),
            master: [AtomicU32::new(0), AtomicU32::new(0)],
            scope: (0..SCOPE).map(|_| AtomicU32::new(0)).collect(),
            scope_at: AtomicU32::new(0),
            load: AtomicU32::new(0),
        }
    }
    /// Playhead in ticks.
    pub fn pos(&self) -> f64 {
        f64::from_bits(self.pos.load(Relaxed))
    }
    /// Reads and resets a peak meter.
    pub fn take_peak(&self, slot: usize) -> f32 {
        f32::from_bits(self.peaks[slot].swap(0, Relaxed))
    }
    pub fn take_master(&self) -> [f32; 2] {
        [0, 1].map(|c| f32::from_bits(self.master[c].swap(0, Relaxed)))
    }
}

impl Default for Shared {
    fn default() -> Self {
        Self::new()
    }
}

fn raise(a: &AtomicU32, v: f32) {
    if v > f32::from_bits(a.load(Relaxed)) {
        a.store(v.to_bits(), Relaxed);
    }
}

struct Slot {
    voice: Voice,
    pitch: u8,
    /// Samples until the voice starts.
    wait: usize,
    /// Samples until note-off; `None` while a key is held.
    gate: Option<usize>,
    released: bool,
    age: u64,
}

struct Lane {
    slots: Vec<Option<Slot>>,
    post: Post,
    strip: StripFx,
    last_pitch: Option<f32>,
    engine: Option<Engine>,
    quiet: u32,
}

pub struct AudioEngine {
    sr: f32,
    project: Arc<Project>,
    preview: Option<Arc<Channel>>,
    lanes: Vec<Lane>,
    source: Source,
    playing: bool,
    pos: f64,
    looping: Option<(u32, u32)>,
    /// Song playback restarts at the end unless rendering to a file.
    pub wrap: bool,
    metronome: bool,
    click: (f32, f32, f32),
    duck: f32,
    reverb: Reverb,
    echo: Echo,
    master: MasterFx,
    age: u64,
    seed: u32,
    shared: Arc<Shared>,
    rx: Option<Receiver<Cmd>>,
    trash: Option<SyncSender<Trash>>,
    /// Finished audio not yet handed to the device.
    ready: [[f32; 2]; BLOCK],
    ready_at: usize,
}

impl AudioEngine {
    pub fn new(sr: f32, project: Arc<Project>, shared: Arc<Shared>) -> Self {
        let lane = |_| Lane {
            slots: (0..VOICES).map(|_| None).collect(),
            post: Post::new(sr),
            strip: StripFx::new(sr),
            last_pitch: None,
            engine: None,
            quiet: u32::MAX,
        };
        AudioEngine {
            sr,
            project,
            preview: None,
            lanes: (0..SLOTS).map(lane).collect(),
            source: Source::Pattern(0),
            playing: false,
            pos: 0.0,
            looping: None,
            wrap: true,
            metronome: false,
            click: (0.0, 0.0, 0.0),
            duck: 0.0,
            reverb: Reverb::new(sr),
            echo: Echo::new(sr),
            master: MasterFx::new(sr),
            age: 0,
            seed: 1,
            shared,
            rx: None,
            trash: None,
            ready: [[0.0; 2]; BLOCK],
            ready_at: BLOCK,
        }
    }

    pub fn connect(&mut self, rx: Receiver<Cmd>, trash: SyncSender<Trash>) {
        self.rx = Some(rx);
        self.trash = Some(trash);
    }

    fn discard(&self, t: Trash) {
        if let Some(tx) = &self.trash {
            let _ = tx.try_send(t);
        }
    }

    pub fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Project(p) => {
                let old = std::mem::replace(&mut self.project, p);
                self.discard(Trash::Project(old));
            }
            Cmd::Preview(c) => {
                if let Some(old) = self.preview.replace(c) {
                    self.discard(Trash::Channel(old));
                }
                self.lanes[PREVIEW].slots.iter_mut().for_each(|s| *s = None);
                self.lanes[PREVIEW].post.reset();
            }
            Cmd::Play(s) => {
                self.source = s;
                self.playing = true;
            }
            Cmd::Source(s) => {
                if self.source != s {
                    self.release_sequenced();
                    self.source = s;
                    self.pos = match s {
                        Source::Song => 0.0,
                        // Patterns swap in phase, so jamming stays on the beat.
                        Source::Pattern(i) => {
                            let len = self.project.patterns.get(i).map_or(BAR, |p| p.len) as f64;
                            self.pos % len
                        }
                    };
                }
            }
            Cmd::Stop => {
                self.playing = false;
                self.release_all();
            }
            Cmd::Seek(t) => {
                self.release_sequenced();
                self.pos = t as f64;
            }
            Cmd::Loop(l) => self.looping = l.filter(|(a, b)| b > a),
            Cmd::Metronome(on) => self.metronome = on,
            Cmd::NoteOn { slot, pitch, vel } => self.start(slot as usize, pitch, vel, 0, None),
            Cmd::NoteOff { slot, pitch } => {
                if let Some(l) = self.lanes.get_mut(slot as usize) {
                    for s in l.slots.iter_mut().flatten() {
                        if s.pitch == pitch && s.gate.is_none() {
                            s.gate = Some(0);
                        }
                    }
                }
            }
            Cmd::Panic => {
                for l in &mut self.lanes {
                    l.slots.iter_mut().for_each(|s| *s = None);
                    l.post.reset();
                }
            }
        }
    }

    fn release_all(&mut self) {
        for s in self.lanes.iter_mut().flat_map(|l| l.slots.iter_mut().flatten()) {
            s.gate = Some(0);
        }
    }

    fn release_sequenced(&mut self) {
        for s in self.lanes.iter_mut().flat_map(|l| l.slots.iter_mut().flatten()) {
            if s.gate.is_some() {
                s.gate = Some(0);
            }
        }
    }

    fn start(&mut self, slot: usize, pitch: u8, vel: f32, wait: usize, gate: Option<usize>) {
        let ch = if slot == PREVIEW { self.preview.as_deref() } else { self.project.channel(slot as u8) };
        let Some(ch) = ch else { return };
        let cx = Ctx {
            sr: self.sr,
            bpm: self.project.bpm,
            beat: self.pos / BEAT as f64,
            p: &ch.p,
            sample: ch.sample.as_deref(),
        };
        self.age += 1;
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let lane = &mut self.lanes[slot];
        if lane.engine != Some(ch.engine) {
            lane.slots.iter_mut().for_each(|s| *s = None);
            lane.post.reset();
            lane.engine = Some(ch.engine);
        }
        lane.quiet = 0;
        if ch.engine == Engine::Synth && cx.p(crate::inst::MONO) > 0.5 {
            // Mono lines overlap into one voice instead of stacking. A note landing within this
            // block takes the voice over at once; the error is below 1.4 ms.
            let live = lane.slots.iter_mut().flatten().find(|s| !s.released && s.gate != Some(0));
            if let Some(s) = live
                && s.voice.glide_to(pitch as f32)
            {
                s.pitch = pitch;
                s.gate = gate;
                s.age = self.age;
                lane.last_pitch = Some(pitch as f32);
                return;
            }
        }
        if ch.engine == Engine::Kit && crate::inst::gm_drum(pitch as i32) == 3 {
            for s in lane.slots.iter_mut().flatten() {
                if let Voice::Drum(d) = &mut s.voice
                    && d.kind == 4
                {
                    d.choke(self.sr);
                }
            }
        }
        let note = NoteOn { pitch: pitch as f32, vel, from: lane.last_pitch, seed: self.seed };
        lane.last_pitch = Some(pitch as f32);
        let voice = Voice::new(ch.engine, note, &cx);
        let pick = lane.slots.iter().position(|s| s.is_none()).unwrap_or_else(|| {
            // Steal the oldest voice, preferring ones already released.
            let key = |s: &Option<Slot>| s.as_ref().map_or((false, 0), |s| (!s.released, s.age));
            (0..VOICES).min_by_key(|i| key(&lane.slots[*i])).unwrap_or(0)
        });
        lane.slots[pick] = Some(Slot { voice, pitch, wait, gate, released: false, age: self.age });
    }

    /// Where a note really starts once swing is applied.
    fn swung(&self, start: u32) -> f64 {
        let odd = (start / STEP) % 2 == 1;
        start as f64 + if odd { self.project.swing as f64 * STEP as f64 * 0.5 } else { 0.0 }
    }

    /// Triggers every note whose start lies in `from..to` (ticks). `at` is the block offset.
    fn sequence(&mut self, from: f64, to: f64, at: usize, spt: f64) {
        let project = self.project.clone();
        let fire = |this: &mut Self, n: &Note, base: f64, limit: f64| {
            let t = base + this.swung(n.start);
            if t >= from && t < to && t < limit {
                let len = (n.len as f64).min(limit - t);
                let wait = at + ((t - from) * spt) as usize;
                this.start(n.ch as usize, n.pitch, n.vel, wait, Some((len * spt) as usize));
                let kick = project.channel(n.ch).is_some_and(|c| match c.engine {
                    Engine::Drum => c.p.first() == Some(&0.0),
                    Engine::Kit => n.pitch <= 36,
                    _ => false,
                });
                if kick {
                    this.duck = 1.0;
                }
            }
        };
        match self.source {
            Source::Pattern(i) => {
                if let Some(p) = project.patterns.get(i) {
                    for n in p.notes.iter().filter(|n| n.start < p.len) {
                        fire(self, n, 0.0, f64::MAX);
                    }
                }
            }
            Source::Song => {
                for c in &project.clips {
                    let end = (c.start + c.len) as f64;
                    if (c.start as f64) >= to || end <= from || project.tracks.get(c.track).is_none_or(|t| t.mute) {
                        continue;
                    }
                    let Some(p) = project.patterns.get(c.pattern) else { continue };
                    // Clips longer than their pattern repeat it. Swung notes may spill over one lap.
                    let lap = ((from - c.start as f64).max(0.0) / p.len as f64) as u32;
                    for l in [lap, lap + 1] {
                        let base = c.start as f64 + (l * p.len) as f64;
                        if base < to {
                            for n in p.notes.iter().filter(|n| n.start < p.len) {
                                fire(self, n, base, end);
                            }
                        }
                    }
                }
            }
        }
    }

    fn advance(&mut self) {
        let spt = self.sr as f64 * 60.0 / (self.project.bpm as f64 * BEAT as f64);
        let (lo, hi) = match self.source {
            Source::Pattern(i) => (0.0, self.project.patterns.get(i).map_or(BAR, |p| p.len) as f64),
            Source::Song => match self.looping {
                Some((a, b)) if self.wrap && self.pos < b as f64 => (a as f64, b as f64),
                _ => (0.0, if self.wrap { self.project.song_len() as f64 } else { f64::MAX }),
            },
        };
        let mut left = BLOCK as f64 / spt;
        let mut at = 0.0;
        while left > 1e-9 {
            if self.pos >= hi {
                self.pos = lo;
            }
            let step = left.min(hi - self.pos);
            let (a, b) = (self.pos, self.pos + step);
            self.sequence(a, b, at as usize, spt);
            if self.metronome {
                let beat = (a / BEAT as f64).ceil() * BEAT as f64;
                if beat < b {
                    let strong = (beat as u64).is_multiple_of(BAR as u64);
                    self.click = (0.0, 0.35, if strong { 1760.0 } else { 1175.0 });
                }
            }
            self.pos = b;
            at += step * spt;
            left -= step;
        }
    }

    fn block(&mut self) {
        if let Some(rx) = self.rx.take() {
            while let Ok(c) = rx.try_recv() {
                self.handle(c);
            }
            self.rx = Some(rx);
        }
        let duck_from = self.duck;
        if self.playing {
            self.advance();
        }
        let hit = self.duck > duck_from;
        let duck_k = crate::dsp::t60(0.42, self.sr);
        let mut duck = [0.0f32; BLOCK];
        for d in &mut duck {
            *d = self.duck * self.duck;
            self.duck *= duck_k;
        }
        if hit {
            // Ease into the dip over one block to avoid a click.
            for (i, d) in duck.iter_mut().enumerate() {
                *d *= (i as f32 / 24.0).min(1.0);
            }
        }

        let project = self.project.clone();
        let mut mix = [[0.0f32; 2]; BLOCK];
        let mut to_reverb = [[0.0f32; 2]; BLOCK];
        let mut to_echo = [[0.0f32; 2]; BLOCK];
        let any_solo = project.channels.iter().any(|c| c.solo);
        let preview = self.preview.clone();
        let list = project.channels.iter().map(|c| (c.id as usize, c));
        for (slot, ch) in list.chain(preview.as_deref().map(|c| (PREVIEW, c))) {
            let lane = &mut self.lanes[slot];
            let mut buf = [[0.0f32; 2]; BLOCK];
            debug_assert!(ch.p.len() <= MAX_PARAMS);
            let cx = Ctx {
                sr: self.sr,
                bpm: project.bpm,
                beat: self.pos / BEAT as f64,
                p: &ch.p,
                sample: ch.sample.as_deref(),
            };
            if lane.engine != Some(ch.engine) {
                lane.slots.iter_mut().for_each(|s| *s = None);
                lane.post.reset();
                lane.engine = Some(ch.engine);
            }
            let mut active = false;
            for s in &mut lane.slots {
                if let Some(v) = s
                    && !render_slot(v, &mut buf, &cx)
                {
                    *s = None;
                }
                active |= s.is_some();
            }
            // Skip silent channels once their effect tails have run out.
            lane.quiet = if active { 0 } else { lane.quiet.saturating_add(1) };
            if lane.quiet > (self.sr as u32 / BLOCK as u32) {
                continue;
            }
            lane.post.run(ch.engine, &mut buf, &cx);
            let audible = slot == PREVIEW || (!ch.mute && (!any_solo || ch.solo));
            lane.strip.run(&mut buf, &ch.strip, &duck, audible);
            let mut peak = 0.0f32;
            let (rv, dl) = (ch.strip.reverb * ch.strip.reverb, ch.strip.delay * ch.strip.delay);
            for i in 0..BLOCK {
                for c in 0..2 {
                    let x = buf[i][c];
                    peak = peak.max(x.abs());
                    mix[i][c] += x;
                    to_reverb[i][c] += x * rv;
                    to_echo[i][c] += x * dl;
                }
            }
            raise(&self.shared.peaks[slot], peak);
        }
        let m = &project.master;
        let mut wet = [[0.0f32; 2]; BLOCK];
        let secs = DELAY_TIMES[m.delay.min(5)].1 * 60.0 / project.bpm;
        self.echo.run(&to_echo, &mut wet, secs, m.feedback * 0.9);
        for i in 0..BLOCK {
            // Echoes get a little of the room too.
            to_reverb[i][0] += wet[i][0] * 0.15;
            to_reverb[i][1] += wet[i][1] * 0.15;
        }
        self.reverb.run(&to_reverb, &mut wet, m.room, m.damp);
        for i in 0..BLOCK {
            mix[i][0] += wet[i][0];
            mix[i][1] += wet[i][1];
        }
        self.master.run(&mut mix, m.vol, m.glue);
        if self.click.1 > 1e-4 {
            for x in &mut mix {
                self.click.0 += self.click.2 / self.sr;
                self.click.1 *= 0.9965;
                let y = crate::dsp::fsin(self.click.0) * self.click.1;
                x[0] = (x[0] + y).clamp(-1.0, 1.0);
                x[1] = (x[1] + y).clamp(-1.0, 1.0);
            }
        }
        let mut top = [0.0f32; 2];
        let mut at = self.shared.scope_at.load(Relaxed) as usize;
        for x in &mix {
            top = [top[0].max(x[0].abs()), top[1].max(x[1].abs())];
            self.shared.scope[at % SCOPE].store(((x[0] + x[1]) * 0.5).to_bits(), Relaxed);
            at += 1;
        }
        self.shared.scope_at.store((at % SCOPE) as u32, Relaxed);
        raise(&self.shared.master[0], top[0]);
        raise(&self.shared.master[1], top[1]);
        self.shared.pos.store(self.pos.to_bits(), Relaxed);
        self.shared.playing.store(self.playing, Relaxed);
        self.ready = mix;
        self.ready_at = 0;
        // The UI keeps its own copies, so these never free memory here.
        drop(project);
    }

    /// Fills `out` with stereo frames.
    pub fn fill(&mut self, out: &mut [[f32; 2]]) {
        flush_denormals();
        for o in out {
            if self.ready_at >= BLOCK {
                self.block();
            }
            *o = self.ready[self.ready_at];
            self.ready_at += 1;
        }
    }
}

/// Renders one block of a slot, honouring its start delay and note-off time.
fn render_slot(s: &mut Slot, buf: &mut [[f32; 2]], cx: &Ctx) -> bool {
    let mut at = 0;
    if s.wait > 0 {
        let skip = s.wait.min(buf.len());
        s.wait -= skip;
        at = skip;
        if at == buf.len() {
            return true;
        }
    }
    if let Some(g) = s.gate
        && !s.released
    {
        let n = g.min(buf.len() - at);
        if n > 0 {
            s.voice.render(&mut buf[at..at + n], cx);
            at += n;
            s.gate = Some(g - n);
        }
        if s.gate == Some(0) && at < buf.len() {
            s.voice.release(cx);
            s.released = true;
        }
    }
    if at < buf.len() {
        s.voice.render(&mut buf[at..], cx);
    }
    s.voice.alive()
}
