//! Opening, saving, exporting, and the dialogs that go with them.

use super::*;
use crate::inst::{Engine, Sample};
use crate::io;
use std::path::Path;
use std::sync::atomic::AtomicU32;
use std::sync::mpsc::{Receiver, channel};

/// What to do once unsaved changes are dealt with.
#[derive(Clone, PartialEq)]
pub(super) enum After {
    New,
    Demo,
    Open(Option<PathBuf>),
    Quit,
}

/// An export running on its own thread.
pub(super) struct Job {
    label: String,
    progress: Arc<AtomicU32>,
    done: Receiver<Result<String, String>>,
}

const RATE: u32 = 48_000;

fn file_stem(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    if s.trim().is_empty() { "Untitled".into() } else { s.trim().into() }
}

impl App {
    /// Runs `next` now, or after asking about unsaved changes.
    pub(super) fn guard(&mut self, next: After) {
        self.commit();
        if self.dirty() { self.ask = Some(next) } else { self.go(next) }
    }

    pub fn open_file(&mut self, path: PathBuf) {
        self.go(After::Open(Some(path)));
    }

    /// Four drums and an empty grid.
    pub(super) fn blank(&mut self) {
        let mut p = Project::default();
        for (i, name) in ["808 kick", "909 clap", "Closed hat", "Open hat"].iter().enumerate() {
            p.channels.push(crate::presets::find(name).channel(i as u8));
        }
        self.replace(p, None, Tab::Beats);
    }

    pub(super) fn go(&mut self, next: After) {
        match next {
            After::New => self.starting = true,
            After::Demo => self.replace(crate::groove::demo(), None, Tab::Song),
            After::Open(path) => {
                if path.is_none() && self.silent {
                    return;
                }
                let path = path.or_else(|| rfd::FileDialog::new().add_filter("Blockhaus song", &["blockhaus"]).pick_file());
                let Some(path) = path else { return };
                match io::load(&path) {
                    Ok(p) => {
                        let tab = if p.clips.is_empty() { Tab::Beats } else { Tab::Song };
                        self.replace(p, Some(path), tab)
                    }
                    Err(e) => self.say(format!("Couldn't open {}. {e}", path.display())),
                }
            }
            After::Quit => {
                self.quitting = true;
                self.ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    pub(super) fn replace(&mut self, p: Project, path: Option<PathBuf>, tab: Tab) {
        self.release_keys();
        self.stop();
        self.send(Cmd::Panic);
        self.song = tab == Tab::Song;
        self.song_pos = 0;
        self.starting = false;
        self.erasing = false;
        self.p = p;
        self.sync();
        self.commit = self.live.clone();
        self.saved = self.live.clone();
        self.undo.clear();
        self.redo.clear();
        self.path = path;
        self.pat = 0;
        self.ch = self.p.channels.first().map_or(0, |c| c.id);
        self.looping = None;
        self.send(Cmd::Loop(None));
        self.send(Cmd::Source(self.source()));
        self.send(Cmd::Seek(0));
        self.notes = Default::default();
        self.songv = Default::default();
        self.beats = Default::default();
        self.lib.shown = None;
        self.tab = tab;
        self.seen = tab;
        self.tidy();
    }

    /// Returns false if the user backed out or the disk refused.
    pub(super) fn save(&mut self, choose: bool) -> bool {
        let path = match &self.path {
            Some(p) if !choose => p.clone(),
            _ => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Blockhaus song", &["blockhaus"])
                    .set_file_name(format!("{}.blockhaus", file_stem(&self.p.name)))
                    .save_file();
                let Some(p) = picked else { return false };
                if let Some(s) = p.file_stem() {
                    self.p.name = s.to_string_lossy().into();
                }
                p
            }
        };
        self.commit();
        match io::save(&self.p, &path) {
            Ok(()) => {
                self.say(format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy()));
                self.path = Some(path);
                self.saved = self.live.clone();
                true
            }
            Err(e) => {
                self.say(format!("Couldn't save. {e}"));
                false
            }
        }
    }

    fn job(&mut self, label: &str, f: impl FnOnce(Arc<Project>, &AtomicU32) -> Result<String, String> + Send + 'static) {
        self.sync();
        let progress = Arc::new(AtomicU32::new(0));
        let (tx, done) = channel();
        let (p, pr) = (self.live.clone(), progress.clone());
        std::thread::spawn(move || {
            let _ = tx.send(f(p, &pr));
        });
        self.job = Some(Job { label: label.into(), progress, done });
    }

    pub(super) fn poll_job(&mut self) {
        let Some(j) = &self.job else { return };
        match j.done.try_recv() {
            Ok(Ok(s)) | Ok(Err(s)) => {
                self.job = None;
                self.say(s);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.job = None;
                self.say("The export stopped unexpectedly. Nothing was written.");
            }
            Err(_) => {}
        }
    }

    /// Writes the song, or the current pattern when the song has no clips yet.
    pub(super) fn export_wav(&mut self) {
        let src = if self.p.clips.is_empty() { Source::Pattern(self.pat) } else { Source::Song };
        let name = format!("{}.wav", file_stem(&self.p.name));
        let Some(path) = rfd::FileDialog::new().add_filter("WAV audio", &["wav"]).set_file_name(name).save_file() else { return };
        self.job("Exporting WAV", move |p, pr| {
            let audio = io::render(p, src, RATE, 4.0, pr);
            io::write_wav(&path, &audio, RATE).map_err(|e| format!("Couldn't export. {e}"))?;
            Ok(format!("Exported {}", path.display()))
        });
    }

    pub(super) fn export_stems(&mut self) {
        if self.p.clips.is_empty() {
            self.say("Place some patterns in the song first. Stems are cut from the song.");
            return;
        }
        let Some(dir) = rfd::FileDialog::new().set_title("Choose a folder for the stems").pick_folder() else { return };
        self.job("Exporting stems", move |p, pr| {
            let n = p.channels.len().max(1) as u32;
            let song = file_stem(&p.name);
            for (i, c) in p.channels.iter().enumerate() {
                let audio = io::render(Arc::new(io::isolate(&p, c.id)), Source::Song, RATE, 4.0, &AtomicU32::new(0));
                let path = dir.join(format!("{song} - {:02} {}.wav", i + 1, file_stem(&c.name)));
                io::write_wav(&path, &audio, RATE).map_err(|e| format!("Couldn't export. {e}"))?;
                pr.store((i as u32 + 1) * 1000 / n, Relaxed);
            }
            Ok(format!("Exported {n} stems to {}", dir.display()))
        });
    }

    pub(super) fn export_midi(&mut self) {
        let name = format!("{}.mid", file_stem(&self.p.name));
        let Some(path) = rfd::FileDialog::new().add_filter("MIDI file", &["mid"]).set_file_name(name).save_file() else { return };
        match io::write_midi(&self.p, &path) {
            Ok(()) => self.say(format!("Exported {}", path.display())),
            Err(e) => self.say(format!("Couldn't export. {e}")),
        }
    }

    /// Loads a WAV into sampler channel `into`, or into a new one.
    pub(super) fn sample_from(&mut self, path: &Path, into: Option<u8>) {
        match io::read_wav(path) {
            Ok(s) => self.use_sample(s, into),
            Err(e) => self.say(format!("Couldn't read {}. {e}", path.file_name().unwrap_or_default().to_string_lossy())),
        }
    }

    pub(super) fn use_sample(&mut self, s: Sample, into: Option<u8>) {
        let id = match into.or_else(|| self.p.free_id()) {
            Some(id) => id,
            None => {
                self.say("All 32 sound slots are in use. Remove one first.");
                return;
            }
        };
        if into.is_none() {
            self.p.channels.push(crate::presets::find("Your sample").channel(id));
        }
        if let Some(c) = self.p.channels.iter_mut().find(|c| c.id == id && c.engine == Engine::Sampler) {
            c.name = s.name.clone();
            c.sample = Some(Arc::new(s));
        }
        self.select_channel(id);
        self.tab = Tab::Sound;
        self.blip(id, 60, 1.2);
    }

    pub(super) fn overlays(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let screen = ui.max_rect();
        if self.adding {
            self.add_modal(&ctx);
        }
        if self.helping {
            self.help_modal(&ctx);
        }
        if self.starting {
            self.start_modal(&ctx);
        }
        if let Some(next) = self.ask.clone() {
            let m = modal(&ctx, "ask").show(&ctx, |ui| {
                ui.set_width(380.0);
                let (r, _) = ui.allocate_exact_size(vec2(380.0, 104.0), Sense::hover());
                let mut top = r;
                let title = cut_top(&mut top, 26.0);
                label(ui.painter(), title, "Save changes?", 19.0, INK, Align2::LEFT_CENTER);
                let body = format!("\"{}\" has changes that aren't saved yet.", self.p.name);
                label(ui.painter(), cut_top(&mut top, 28.0), &body, 14.0, INK_SOFT, Align2::LEFT_CENTER);
                let mut row = Rect::from_min_max(pos2(r.left(), r.bottom() - 38.0), r.max);
                let save = button(ui, "save", cut_left(&mut row, 120.0), "Save", GO, false).clicked();
                cut_left(&mut row, 8.0);
                let drop = button(ui, "drop", cut_left(&mut row, 130.0), "Don't save", HOT, false).clicked();
                let back = button(ui, "back", cut_right(&mut row, 100.0), "Cancel", CONCRETE, false).clicked();
                (save, drop, back)
            });
            let (save, drop, back) = m.inner;
            if drop || (save && self.save(false)) {
                self.ask = None;
                self.go(next);
            } else if back || m.should_close() {
                self.ask = None;
            }
        }
        if let Some((what, mut name)) = self.rename.take() {
            let m = modal(&ctx, "rename").show(&ctx, |ui| {
                ui.set_width(320.0);
                ui.label(RichText::new("Rename").size(19.0));
                ui.add_space(4.0);
                let edit = ui.add(TextEdit::singleline(&mut name).desired_width(310.0).font(font(16.0)).char_limit(40));
                if !edit.lost_focus() {
                    edit.request_focus();
                }
                ui.add_space(8.0);
                let (mut row, _) = ui.allocate_exact_size(vec2(320.0, 36.0), Sense::hover());
                let ok = button(ui, "ok", cut_left(&mut row, 120.0), "Rename", GO, false).clicked();
                let no = button(ui, "no", cut_right(&mut row, 100.0), "Cancel", CONCRETE, false).clicked();
                (ok || (edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))), no)
            });
            let (ok, no) = m.inner;
            if ok && !name.trim().is_empty() {
                let name = name.trim().to_string();
                match what {
                    Named::Channel(id) => self.p.channels.iter_mut().filter(|c| c.id == id).for_each(|c| c.name = name.clone()),
                    Named::Pattern(i) => self.p.patterns[i].name = name,
                    Named::Track(i) => self.p.tracks[i].name = name,
                }
            } else if !(no || m.should_close()) {
                self.rename = Some((what, name));
            }
        }

        let layer = LayerId::new(Order::Tooltip, Id::unique("toast"));
        let p = ctx.layer_painter(layer);
        let bottom = screen.bottom() - if self.keys_open { 124.0 } else { 24.0 };
        if let Some(j) = &self.job {
            let r = Rect::from_center_size(pos2(screen.center().x, bottom - 28.0), vec2(360.0, 56.0));
            let face = block(&p, r, INK, 6.0, false);
            let mut a = face.shrink2(vec2(14.0, 8.0));
            label(&p, cut_top(&mut a, 18.0), &j.label, 14.0, CHALK, Align2::LEFT_CENTER);
            let u = j.progress.load(Relaxed) as f32 / 1000.0;
            let n = 24;
            for i in 0..n {
                let w = a.width() / n as f32;
                let c = Rect::from_min_size(pos2(a.left() + i as f32 * w, a.top() + 4.0), vec2(w - 2.0, 10.0));
                fill(&p, c, if (i as f32) < u * n as f32 { GO } else { PLATE_HI });
            }
        } else if let Some((text, until)) = &self.toast {
            if *until < Instant::now() {
                self.toast = None;
            } else {
                let g = p.layout(text.clone(), font(14.0), CHALK, 620.0);
                let r = Rect::from_center_size(pos2(screen.center().x, bottom - g.size().y * 0.5 - 14.0), g.size() + vec2(32.0, 24.0));
                let face = block(&p, r, INK, 6.0, false);
                p.galley(face.center() - g.size() * 0.5, g, CHALK);
            }
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            fill(&p, screen, Color32::from_rgba_unmultiplied(20, 22, 40, 190));
            label(&p, screen, "Drop a WAV to make a sampler, or a song to open it", 24.0, CHALK, Align2::CENTER_CENTER);
        }
    }
}
