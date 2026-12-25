//! The Blockhaus window: state shared by every view, plus the frame around them.

mod beats;
mod files;
mod help;
pub mod kit;
mod library;
mod mixer;
mod notes;
mod piano;
mod song;
mod sound;
mod top;
mod welcome;

use crate::audio::{Midi, MidiNote, Output, Recorder, open_midi, open_output};
use crate::engine::{Cmd, PREVIEW, Shared, Source};
use crate::model::*;
use eframe::egui::*;
use files::{After, Job};
use kit::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Beats,
    Notes,
    Song,
    Mixer,
    Sound,
}

const TABS: [(Tab, &str, Key, &str); 5] = [
    (Tab::Beats, "Beats", Key::F5, "Lay a rhythm on a grid"),
    (Tab::Notes, "Notes", Key::F6, "Draw chords, bass lines and tunes"),
    (Tab::Song, "Song", Key::F7, "Put patterns in order to make a song"),
    (Tab::Mixer, "Mixer", Key::F8, "Set how loud everything is, and add effects"),
    (Tab::Sound, "Sound", Key::F9, "Choose and shape one sound"),
];

/// Something with a name the user can change.
#[derive(Clone, Copy, PartialEq)]
enum Named {
    Channel(u8),
    Pattern(usize),
    Track(usize),
}

struct Held {
    slot: u8,
    start: f64,
    vel: f32,
}

pub struct App {
    ctx: Context,
    pub p: Project,
    /// What the audio thread plays, the last undo step and the last saved state.
    live: Arc<Project>,
    commit: Arc<Project>,
    saved: Arc<Project>,
    undo: Vec<Arc<Project>>,
    redo: Vec<Arc<Project>>,
    path: Option<PathBuf>,

    shared: Arc<Shared>,
    out: Option<Output>,
    retry: Instant,
    midi: Midi,
    midi_tx: SyncSender<MidiNote>,
    midi_rx: Receiver<MidiNote>,
    /// Channel that MIDI keyboards play.
    target: Arc<AtomicU8>,

    pub tab: Tab,
    /// The view playback last lined up with.
    seen: Tab,
    pat: usize,
    ch: u8,
    song: bool,
    /// Where the song was before a pattern took over.
    song_pos: u32,
    looping: Option<(u32, u32)>,
    metronome: bool,
    rec: bool,
    keys_open: bool,
    octave: i32,
    held: HashMap<u8, Held>,
    typed: HashMap<Key, u8>,
    mouse_key: Option<u8>,
    /// Notes started by clicks, released when their time is up.
    offs: Vec<(Instant, u8, u8)>,
    taps: Vec<Instant>,

    levels: [f32; PREVIEW + 1],
    out_level: [f32; 2],
    toast: Option<(String, Instant)>,
    rename: Option<(Named, String)>,
    ask: Option<After>,
    quitting: bool,
    job: Option<Job>,

    beats: beats::View,
    notes: notes::View,
    songv: song::View,
    mixer_x: f32,
    lib: library::View,
    adding: bool,
    starting: bool,
    helping: bool,
    /// Clicks remove notes and bricks instead of drawing them.
    erasing: bool,
    /// The Sound view shows every control rather than the main ones.
    all: bool,
    /// Counts dropped-in ideas, so asking again gives a new one.
    ideas: u32,
    sound_y: f32,
    mic: Option<Recorder>,
    silent: bool,
}

impl App {
    /// `sound` false leaves the sound card alone, for tests.
    pub fn new(ctx: &Context, p: Project, sound: bool) -> Self {
        kit::setup(ctx);
        let live = Arc::new(p.clone());
        let shared = Arc::new(Shared::new());
        let target = Arc::new(AtomicU8::new(0));
        let (midi_tx, midi_rx) = sync_channel(256);
        let ch = p.channels.first().map_or(0, |c| c.id);
        let mut app = App {
            ctx: ctx.clone(),
            commit: live.clone(),
            saved: live.clone(),
            live,
            song: true,
            song_pos: 0,
            p,
            undo: vec![],
            redo: vec![],
            path: None,
            shared,
            out: None,
            retry: Instant::now(),
            midi: Midi::none(),
            midi_tx,
            midi_rx,
            target,
            tab: Tab::Song,
            seen: Tab::Song,
            pat: 0,
            ch,
            looping: None,
            metronome: false,
            rec: false,
            keys_open: true,
            octave: 4,
            held: HashMap::new(),
            typed: HashMap::new(),
            mouse_key: None,
            offs: vec![],
            taps: vec![],
            levels: [0.0; PREVIEW + 1],
            out_level: [0.0; 2],
            toast: None,
            rename: None,
            ask: None,
            quitting: false,
            job: None,
            beats: Default::default(),
            notes: Default::default(),
            songv: Default::default(),
            mixer_x: 0.0,
            lib: Default::default(),
            adding: false,
            starting: false,
            helping: false,
            erasing: false,
            all: false,
            ideas: 0,
            sound_y: 0.0,
            mic: None,
            silent: !sound,
        };
        if sound {
            app.connect_audio();
        }
        app
    }

    fn connect_audio(&mut self) {
        self.out = None;
        match open_output(self.live.clone(), self.shared.clone()) {
            Ok(out) => {
                let _ = out.tx.send(Cmd::Metronome(self.metronome));
                let _ = out.tx.send(Cmd::Loop(self.looping));
                let _ = out.tx.send(Cmd::Source(self.source()));
                let ctx = self.ctx.clone();
                self.midi = open_midi(&out.tx, &self.target, &self.shared, &self.midi_tx, move || ctx.request_repaint());
                self.out = Some(out);
            }
            Err(e) => self.say(format!("No sound output. {e}")),
        }
        self.retry = Instant::now() + Duration::from_secs(3);
    }

    fn send(&self, c: Cmd) {
        if let Some(o) = &self.out {
            let _ = o.tx.send(c);
        }
    }
    fn say(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now() + Duration::from_secs(5)));
    }
    fn source(&self) -> Source {
        if self.song { Source::Song } else { Source::Pattern(self.pat) }
    }
    fn playing(&self) -> bool {
        self.shared.playing.load(Relaxed)
    }
    fn pattern(&self) -> &Pattern {
        &self.p.patterns[self.pat]
    }

    /// Hands the current project to the audio thread if it changed.
    fn sync(&mut self) {
        if *self.live != self.p {
            self.live = Arc::new(self.p.clone());
            self.send(Cmd::Project(self.live.clone()));
        }
    }
    /// Closes an undo step once the gesture that made it is over.
    fn commit(&mut self) {
        self.sync();
        if !Arc::ptr_eq(&self.live, &self.commit) && *self.live != *self.commit {
            self.undo.push(std::mem::replace(&mut self.commit, self.live.clone()));
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }
    fn step_history(&mut self, back: bool) {
        self.commit();
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some(p) = from.pop() else { return };
        to.push(std::mem::replace(&mut self.commit, p.clone()));
        self.p = (*p).clone();
        self.live = p;
        self.send(Cmd::Project(self.live.clone()));
        self.notes.sel.clear();
        self.tidy();
    }
    /// Keeps selections pointing at things that exist.
    fn tidy(&mut self) {
        self.pat = self.pat.min(self.p.patterns.len() - 1);
        if self.p.channel(self.ch).is_none() {
            self.ch = self.p.channels.first().map_or(0, |c| c.id);
        }
        self.target.store(self.ch, Relaxed);
    }
    fn dirty(&self) -> bool {
        !Arc::ptr_eq(&self.saved, &self.live) && *self.saved != self.p
    }

    fn select_channel(&mut self, id: u8) {
        if self.ch != id {
            self.release_keys();
            self.ch = id;
            self.notes.sel.clear();
            self.notes.center = true;
        }
        self.tidy();
    }
    fn select_pattern(&mut self, i: usize) {
        if self.pat != i {
            self.pat = i;
            self.notes.sel.clear();
            if !self.song {
                self.send(Cmd::Source(self.source()));
            }
        }
        if matches!(self.tab, Tab::Notes | Tab::Song) {
            self.find_part();
        }
    }
    /// Moves to a sound that plays in this pattern, if the current one doesn't.
    fn find_part(&mut self) {
        let t = self.pattern();
        let plays = |id: u8| t.channel(id).next().is_some();
        if plays(self.ch) {
            return;
        }
        let next = self.p.channels.iter().filter(|c| plays(c.id)).min_by_key(|c| c.engine.is_drum()).map(|c| c.id);
        if let Some(id) = next {
            self.select_channel(id);
        }
    }
    /// Opens the current pattern where it is easiest to change: beats on the grid, tunes as notes.
    fn open_pattern(&mut self) {
        let t = self.pattern();
        let tuned = |id: u8| t.channel(id).next().is_some() && !self.is_steps(id);
        let to = if tuned(self.ch) { Some(self.ch) } else { self.p.channels.iter().map(|c| c.id).find(|id| tuned(*id)) };
        self.tab = if to.is_some() { Tab::Notes } else { Tab::Beats };
        if let Some(id) = to {
            self.select_channel(id);
        }
    }
    fn set_song(&mut self, song: bool) {
        if self.song != song {
            if self.song {
                self.song_pos = self.shared.pos().max(0.0) as u32;
            }
            self.song = song;
            self.send(Cmd::Source(self.source()));
            if song {
                self.send(Cmd::Seek(self.song_pos));
            } else if !self.playing() {
                self.send(Cmd::Seek(0));
            }
        }
    }
    /// The play button plays what's on screen. A view change mid-song waits for the music to stop.
    fn follow_view(&mut self) {
        if self.tab != self.seen && !self.playing() {
            self.seen = self.tab;
            match self.tab {
                Tab::Song => self.set_song(true),
                Tab::Beats | Tab::Notes => self.set_song(false),
                Tab::Mixer | Tab::Sound => {}
            }
        }
    }
    /// True while a window is open over the views.
    fn covered(&self) -> bool {
        self.rename.is_some() || self.ask.is_some() || self.adding || self.starting || self.helping
    }

    fn play(&mut self) {
        if self.song && self.p.clips.is_empty() {
            self.say("The song is empty. Click a lane to place a pattern, or press Build it for me.");
            return;
        }
        if !self.song && self.pattern().notes.is_empty() && !self.rec {
            self.say("Nothing to hear yet. Lay some blocks, or drop some in.");
        }
        self.sync();
        self.send(Cmd::Play(self.source()));
    }
    pub fn play_from(&mut self, tick: u32) {
        self.send(Cmd::Seek(tick));
        self.play();
    }
    fn stop(&mut self) {
        self.send(Cmd::Stop);
        self.send(Cmd::Seek(0));
        self.rec = false;
    }
    fn toggle_play(&mut self) {
        if self.playing() {
            self.send(Cmd::Stop);
            self.rec = false;
        } else {
            self.play();
        }
    }
    fn toggle_rec(&mut self) {
        if self.p.channels.is_empty() {
            self.say("Add a sound first, then record it.");
            return;
        }
        self.rec = !self.rec;
        if self.rec {
            self.set_song(false);
            if self.tab == Tab::Song {
                // Show the notes as they land.
                self.tab = Tab::Notes;
            }
            if !self.playing() {
                self.send(Cmd::Seek(0));
                self.play();
            }
        }
    }

    /// Plays a short note, for feedback when something is clicked.
    fn blip(&mut self, slot: u8, pitch: u8, secs: f32) {
        self.sync();
        self.send(Cmd::NoteOn { slot, pitch, vel: 0.8 });
        self.offs.push((Instant::now() + Duration::from_secs_f32(secs), slot, pitch));
    }
    fn key_down(&mut self, pitch: u8, vel: f32) {
        if self.held.contains_key(&pitch) || self.p.channel(self.ch).is_none() {
            return;
        }
        self.sync();
        self.send(Cmd::NoteOn { slot: self.ch, pitch, vel });
        self.held.insert(pitch, Held { slot: self.ch, start: self.shared.pos(), vel });
    }
    fn key_up(&mut self, pitch: u8) {
        if let Some(h) = self.held.remove(&pitch) {
            self.send(Cmd::NoteOff { slot: h.slot, pitch });
            self.capture(pitch, h, self.shared.pos());
        }
    }
    fn release_keys(&mut self) {
        for p in self.held.keys().copied().collect::<Vec<_>>() {
            self.key_up(p);
        }
        self.typed.clear();
        self.mouse_key = None;
    }
    /// Writes a played note into the pattern while recording, tidied to the nearest sixteenth.
    fn capture(&mut self, pitch: u8, h: Held, end: f64) {
        if !self.rec || !self.playing() || self.song {
            return;
        }
        let len = self.pattern().len as f64;
        let held = (end - h.start).rem_euclid(len).max(6.0) as u32;
        let start = ((h.start / STEP as f64).round() as u32 * STEP) % self.pattern().len;
        let held = (held.div_ceil(STEP / 2) * STEP / 2).min(self.pattern().len - start);
        let notes = &mut self.p.patterns[self.pat].notes;
        notes.retain(|n| !(n.ch == h.slot && n.pitch == pitch && n.start == start));
        notes.push(Note { ch: h.slot, start, len: held, pitch, vel: h.vel });
    }

    fn housekeeping(&mut self) {
        if let Some(o) = &self.out {
            while o.trash.try_recv().is_ok() {}
        }
        let lost = self.out.as_ref().is_none_or(|o| o.lost.load(Relaxed));
        if lost && !self.silent && Instant::now() > self.retry {
            self.connect_audio();
        }
        while let Ok(m) = self.midi_rx.try_recv() {
            // The sound already went straight to the audio thread; this is for display and recording.
            if m.on {
                self.held.insert(m.pitch, Held { slot: self.ch, start: m.at, vel: m.vel });
            } else if let Some(h) = self.held.remove(&m.pitch) {
                self.capture(m.pitch, h, m.at);
            }
        }
        let now = Instant::now();
        let due: Vec<_> = self.offs.iter().filter(|o| o.0 <= now).map(|o| (o.1, o.2)).collect();
        self.offs.retain(|o| o.0 > now);
        for (slot, pitch) in due {
            self.send(Cmd::NoteOff { slot, pitch });
        }
        let fall = 0.0001f32.powf(self.ctx.input(|i| i.stable_dt).min(0.1) / 1.6);
        for (i, l) in self.levels.iter_mut().enumerate() {
            *l = (*l * fall).max(self.shared.take_peak(i));
        }
        let m = self.shared.take_master();
        for (l, m) in self.out_level.iter_mut().zip(m) {
            *l = (*l * fall).max(m);
        }
        let loud = self.out_level[0].max(self.out_level[1]) > 0.002;
        if self.playing() || loud || self.mic.is_some() || self.job.is_some() {
            self.ctx.request_repaint();
        } else if let Some(o) = self.offs.iter().map(|o| o.0).min() {
            self.ctx.request_repaint_after(o.saturating_duration_since(now));
        } else {
            self.ctx.request_repaint_after(Duration::from_millis(400));
        }
        self.poll_job();
    }

    fn shortcuts(&mut self) {
        let ctx = self.ctx.clone();
        let busy = ctx.egui_wants_keyboard_input() || self.covered();
        let focused = ctx.input(|i| i.focused);
        if busy || !focused {
            if !self.typed.is_empty() {
                self.release_keys();
            }
            return;
        }
        let cmd = |k| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        let cmd_shift = |k| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, k));
        if cmd_shift(Key::S) {
            self.save(true);
        }
        if cmd_shift(Key::Z) || cmd(Key::Y) {
            self.step_history(false);
        }
        if cmd(Key::Z) {
            self.step_history(true);
        }
        if cmd(Key::S) {
            self.save(false);
        }
        if cmd(Key::O) {
            self.guard(After::Open(None));
        }
        if cmd(Key::N) {
            self.guard(After::New);
        }
        if cmd(Key::R) {
            self.toggle_rec();
        }
        if cmd(Key::M) {
            self.toggle_metronome();
        }
        let plain = |k| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if plain(Key::Space) {
            self.toggle_play();
        }
        if plain(Key::Home) {
            self.send(Cmd::Seek(0));
        }
        for (t, _, k, _) in TABS {
            if plain(k) {
                self.tab = t;
            }
        }
        if plain(Key::F1) {
            Popup::close_all(&ctx);
            self.helping = true;
        }
        // Left unconsumed, so open menus see it too.
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.erasing = false;
        }
        if plain(Key::PageUp) {
            self.octave = (self.octave + 1).min(7);
        }
        if plain(Key::PageDown) {
            self.octave = (self.octave - 1).max(1);
        }
        self.typing_keys();
    }

    fn toggle_metronome(&mut self) {
        self.metronome = !self.metronome;
        self.send(Cmd::Metronome(self.metronome));
    }

    /// The two letter rows of a computer keyboard play like a piano.
    fn typing_keys(&mut self) {
        let base = (self.octave + 1) * 12;
        let (mut down, mut up) = (vec![], vec![]);
        self.ctx.input(|i| {
            for (n, (k, _)) in piano::TYPING.iter().enumerate() {
                let on = i.key_down(*k) && !i.modifiers.command && !i.modifiers.alt;
                match (on, self.typed.contains_key(k)) {
                    (true, false) if i.key_pressed(*k) => down.push((*k, (base + n as i32).clamp(0, 127) as u8)),
                    (false, true) => up.push(*k),
                    _ => {}
                }
            }
        });
        for k in up {
            if let Some(p) = self.typed.remove(&k) {
                self.key_up(p);
            }
        }
        for (k, p) in down {
            self.key_down(p, 0.8);
            self.typed.insert(k, p);
        }
    }

    fn drops(&mut self) {
        let files: Vec<PathBuf> = self.ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for f in files {
            match f.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref() {
                Some("wav") => self.sample_from(&f, None),
                Some("blockhaus") => self.guard(After::Open(Some(f))),
                _ => self.say("Drop a .wav to make a sampler, or a .blockhaus song to open it."),
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl App {
    pub fn draw(&mut self, ui: &mut Ui) {
        self.housekeeping();
        if self.ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            self.commit();
            if self.dirty() {
                self.ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.ask = Some(After::Quit);
            }
        }
        self.shortcuts();
        self.drops();
        self.tidy();
        self.follow_view();

        let mut r = ui.max_rect();
        ui.set_clip_rect(r);
        fill(ui.painter(), r, CONCRETE);
        let bar = cut_top(&mut r, 68.0);
        self.transport(ui, bar.shrink2(vec2(12.0, 9.0)));
        let shelf = cut_top(&mut r, 46.0);
        self.shelf(ui, shelf.shrink2(vec2(12.0, 0.0)));
        if self.keys_open {
            let k = cut_bottom(&mut r, 112.0);
            self.piano(ui, k.shrink2(vec2(12.0, 8.0)));
        }
        let main = Rect::from_min_max(pos2(r.left() + 12.0, r.top()), pos2(r.right() - 12.0, r.bottom() - if self.keys_open { 0.0 } else { 12.0 }));
        match self.tab {
            Tab::Beats => self.beats(ui, main),
            Tab::Notes => self.notes(ui, main),
            Tab::Song => self.song(ui, main),
            Tab::Mixer => self.mixer(ui, main),
            Tab::Sound => self.sound(ui, main),
        }
        self.overlays(ui);
        if self.ctx.input(|i| i.pointer.any_down()) || self.ctx.egui_wants_keyboard_input() || (self.rec && self.playing()) {
            self.sync();
        } else {
            self.commit();
        }
    }
}
