//! One instrument up close: pick a preset and shape it.

use super::library::Pick;
use super::*;
use crate::engine::SCOPE;
use crate::inst::Engine;

/// The controls that matter most for each instrument; the rest wait behind "More controls".
fn basics(e: Engine) -> &'static [usize] {
    match e {
        Engine::Synth => &[0, 9, 10, 15, 18, 4, 23],
        Engine::Fm => &[1, 4, 8, 9, 11],
        Engine::Piano => &[0, 1, 2, 5],
        Engine::EPiano => &[0, 1, 2, 4],
        Engine::Organ => &[0, 2, 3, 11, 12],
        Engine::Strings => &[1, 2, 3, 4, 8],
        Engine::Mallet => &[1, 2, 4],
        Engine::Ensemble => &[1, 2, 3, 4, 6],
        Engine::Drum => &[1, 2, 3, 4, 5, 6],
        Engine::Kit => &[0, 1, 2, 3, 4, 5],
        Engine::Sampler => &[0, 2, 3, 4, 5, 6, 7, 8],
    }
}
const BASIC_FX: [usize; 6] = [0, 2, 3, 4, 7, 8];

impl App {
    /// Column of channel bricks shared by the Notes and Sound views.
    pub(super) fn channel_list(&mut self, ui: &mut Ui, r: Rect) {
        let n = self.p.channels.len() as f32 + 1.0;
        let h = (r.height() / n).clamp(20.0, 36.0);
        for (i, id) in self.p.channels.iter().map(|c| c.id).collect::<Vec<_>>().into_iter().enumerate() {
            let c = self.p.channel(id).unwrap();
            let b = Rect::from_min_size(pos2(r.left(), r.top() + i as f32 * h), vec2(r.width(), h - 4.0));
            if b.bottom() > r.bottom() {
                break;
            }
            let lit = id == self.ch;
            let col = brick(c.color);
            let resp = button(ui, ("list", id), b, &c.name.clone(), if lit { col } else { mix(col, PLATE, 0.5) }, lit);
            if lit {
                frame(ui.painter(), b.expand(1.5), 2.5, CHALK);
            }
            if self.tab == Tab::Notes && self.pattern().channel(id).next().is_some() {
                // A small square marks the parts that play in this pattern.
                let at = Rect::from_center_size(pos2(b.right() - 9.0, b.center().y - 2.0), vec2(7.0, 7.0));
                fill(ui.painter(), at, CHALK);
            }
            if resp.clicked() {
                self.select_channel(id);
                let root = self.p.channel(id).map_or(60, |c| if c.engine == Engine::Kit { 36 } else { c.root });
                self.blip(id, root, 0.4);
            }
            self.channel_menu(&resp, id);
        }
        let b = Rect::from_min_size(pos2(r.left(), r.top() + (n - 1.0) * h), vec2(r.width(), h - 4.0));
        if b.bottom() <= r.bottom() + 1.0 && button(ui, "listadd", b, "Add a sound", GO, false).clicked() {
            self.adding = true;
        }
    }

    pub(super) fn sound(&mut self, ui: &mut Ui, r: Rect) {
        fill(ui.painter(), r, PLATE);
        let mut r = r.shrink(12.0);
        let list = cut_left(&mut r, 150.0);
        self.channel_list(ui, list);
        cut_left(&mut r, 16.0);
        let Some(i) = self.p.channels.iter().position(|c| c.id == self.ch) else {
            label(ui.painter(), r, "Add a sound to start shaping it.", 18.0, CHALK_SOFT, Align2::CENTER_CENTER);
            return;
        };
        let w = (r.width() * 0.36).clamp(300.0, 400.0);
        let lib = cut_left(&mut r, w);
        cut_left(&mut r, 16.0);
        let now = self.p.channels[i].preset.clone();
        if self.lib.shown != Some(self.ch) {
            self.lib.shown = Some(self.ch);
            self.show_in_library(&now);
        }
        match self.library(ui, lib, Some(&now), false) {
            Some(Pick::Hear(p)) => self.hear(p),
            Some(Pick::Use(p)) => {
                // Keep the part's place in the mix; swap only the instrument.
                let old = &self.p.channels[i];
                let mut c = p.channel(old.id);
                if old.name != old.preset {
                    c.name = old.name.clone();
                }
                c.strip = Strip { chorus: c.strip.chorus, delay: c.strip.delay, reverb: c.strip.reverb, ..old.strip };
                (c.mute, c.solo, c.root) = (old.mute, old.solo, old.root);
                if p.engine == Engine::Sampler {
                    c.sample = old.sample.clone();
                }
                let root = if c.engine == Engine::Kit { 36 } else { c.root };
                self.p.channels[i] = c;
                self.blip(self.ch, root, 0.6);
            }
            None => {}
        }

        // Instrument panel on concrete, so the towers read as objects.
        let c = self.p.channels[i].clone();
        let color = brick(c.color);
        fill(ui.painter(), r, CONCRETE);
        let mut head = cut_top(&mut r, 52.0);
        fill(ui.painter(), head, color);
        studs(ui.painter(), head, color, 34.0, 6.0);
        head = head.shrink2(vec2(14.0, 0.0));
        let w = (head.width() * 0.4).min(260.0);
        let scope = cut_right(&mut head, w).shrink2(vec2(0.0, 8.0));
        label(ui.painter(), head, &c.name, 22.0, on(color), Align2::LEFT_CENTER);
        self.scope(ui.painter(), scope, color);

        let mut r = r.shrink(14.0);
        if c.engine == Engine::Sampler {
            let s = cut_top(&mut r, 150.0);
            self.sampler(ui, s, i);
            cut_top(&mut r, 10.0);
        }
        let mut line = cut_top(&mut r, 24.0);
        let w = (line.width() - 264.0).max(60.0);
        label(ui.painter(), cut_left(&mut line, w), c.engine.label(), 15.0, INK, Align2::LEFT_CENTER);
        let reset = button(ui, "reset", cut_right(&mut line, 116.0), "Reset sound", CONCRETE_HI, false);
        cut_right(&mut line, 8.0);
        if button(ui, "all", cut_right(&mut line, 124.0), if self.all { "Fewer controls" } else { "More controls" }, SUN, false).clicked() {
            self.all = !self.all;
            self.sound_y = 0.0;
        }
        if reset.clicked() {
            let fresh = crate::presets::find(&c.preset).channel(c.id);
            if fresh.engine == c.engine {
                self.p.channels[i].p = fresh.p;
            }
        }
        cut_top(&mut r, 10.0);

        let defs = c.engine.params();
        let fx = &super::mixer::EFFECTS;
        let main: Vec<usize> = if self.all { (0..defs.len()).collect() } else { basics(c.engine).to_vec() };
        let extra: Vec<usize> = if self.all { (0..fx.len()).collect() } else { BASIC_FX.to_vec() };
        let cols = ((r.width() + 10.0) / 79.0).floor().max(1.0) as usize;
        let cw = (r.width() + 10.0) / cols as f32;
        let cw = if main.len().max(extra.len()) < cols { cw.min(104.0) } else { cw };
        let (gap, head) = (12.0, 34.0);
        let rows = main.len().div_ceil(cols) + extra.len().div_ceil(cols);
        // Towers grow into spare height, and scroll when there is none.
        let th = ((r.height() - head) / rows as f32 - gap).clamp(132.0, 210.0);
        let total = rows as f32 * (th + gap) + head;
        if ui.rect_contains_pointer(r) {
            self.sound_y -= ui.input(|i| i.smooth_scroll_delta().y);
        }
        self.sound_y = self.sound_y.clamp(0.0, (total - gap - r.height()).max(0.0));
        let outer = ui.clip_rect();
        ui.set_clip_rect(r.expand2(vec2(2.0, 0.0)).intersect(outer));
        let top = r.top() - self.sound_y;
        let cell = |k: usize, top: f32| {
            Rect::from_min_size(pos2(r.left() + (k % cols) as f32 * cw, top + (k / cols) as f32 * (th + gap)), vec2(cw - 10.0, th))
        };
        for (at, &k) in main.iter().enumerate() {
            tower(ui, ("param", c.id, k), cell(at, top), &defs[k], &mut self.p.channels[i].p[k], color);
        }
        let top = top + main.len().div_ceil(cols) as f32 * (th + gap);
        label(ui.painter(), Rect::from_min_size(pos2(r.left(), top), vec2(200.0, head - 8.0)), "Effects", 15.0, INK, Align2::LEFT_CENTER);
        for (at, &k) in extra.iter().enumerate() {
            let (d, get) = &fx[k];
            tower(ui, ("sfx", c.id, k), cell(at, top + head), d, get(&mut self.p.channels[i].strip), color);
        }
        ui.set_clip_rect(outer);
    }

    /// Live output as a row of blocks, triggered on a rising edge so it holds still.
    fn scope(&self, p: &Painter, r: Rect, _c: Color32) {
        fill(p, r, INK);
        let at = self.shared.scope_at.load(Relaxed) as usize;
        let s = |i: usize| f32::from_bits(self.shared.scope[(at + i) % SCOPE].load(Relaxed));
        let start = (1..SCOPE / 2).find(|&i| s(i - 1) <= 0.0 && s(i) > 0.0).unwrap_or(0);
        let peak = (0..SCOPE).step_by(4).fold(0.0f32, |m, i| m.max(s(i).abs()));
        // Quiet sounds are magnified so their shape is visible.
        let gain = (0.95 / peak.max(1e-4)).clamp(1.0, 14.0);
        let n = (r.width() / 4.0) as usize;
        let mid = r.center().y;
        for i in 0..n {
            let v = s(start + i * (SCOPE / 2) / n.max(1)).mul_add(gain, 0.0).clamp(-1.0, 1.0);
            let h = (v.abs() * r.height() * 0.48 / 3.0).round() * 3.0 + 1.5;
            let x = r.left() + i as f32 * 4.0;
            let (a, b) = if v >= 0.0 { (mid - h, mid + 1.5) } else { (mid - 1.5, mid + h) };
            fill(p, Rect::from_min_max(pos2(x, a), pos2(x + 3.0, b)), GO);
        }
    }

    fn sampler(&mut self, ui: &mut Ui, mut r: Rect, i: usize) {
        let mut bar = cut_top(&mut r, 34.0);
        cut_top(&mut r, 8.0);
        let load = button(ui, "load", cut_left(&mut bar, 130.0), "Load a WAV…", CONCRETE_HI, false);
        if load.clicked()
            && !self.silent
            && let Some(f) = rfd::FileDialog::new().add_filter("WAV audio", &["wav"]).pick_file()
        {
            self.sample_from(&f, Some(self.ch));
        }
        cut_left(&mut bar, 8.0);
        let recording = self.mic.is_some();
        let text = match &self.mic {
            Some(m) => format!("Stop recording  {:.1}s", m.secs()),
            None => "Record the microphone".into(),
        };
        if button(ui, "mic", cut_left(&mut bar, 190.0), &text, HOT, recording).clicked() && !self.silent {
            match self.mic.take() {
                Some(m) => match m.finish() {
                    Some(s) => self.use_sample(s, Some(self.ch)),
                    None => self.say("Nothing was heard. Check that the right microphone is on."),
                },
                None => {
                    if self.playing() {
                        self.stop();
                    }
                    match Recorder::start() {
                        Ok(m) => self.mic = Some(m),
                        Err(e) => self.say(format!("Couldn't record. {e}")),
                    }
                }
            }
        }
        let p = ui.painter();
        fill(p, r, PLATE_LO);
        let color = brick(self.p.channels[i].color);
        match &self.p.channels[i].sample {
            Some(s) if !s.data.is_empty() => {
                let w = 4.0;
                let n = (r.width() / w) as usize;
                for k in 0..n {
                    let (a, b) = (k * s.data.len() / n, ((k + 1) * s.data.len() / n).max(k * s.data.len() / n + 1));
                    // A handful of probes per column is plenty at this size.
                    let step = ((b - a) / 48).max(1);
                    let v = s.data[a..b.min(s.data.len())].iter().step_by(step).fold(0.0f32, |m, x| m.max(x[0].abs()));
                    let h = (v.min(1.0) * r.height() * 0.46).max(1.0);
                    let x = r.left() + k as f32 * w;
                    fill(p, Rect::from_min_max(pos2(x, r.center().y - h), pos2(x + w - 1.0, r.center().y + h)), color);
                }
                let secs = s.data.len() as f32 / s.rate;
                label(p, r.shrink(8.0), &format!("{:.2}s", secs), 12.0, CHALK, Align2::RIGHT_TOP);
            }
            _ => label(p, r, "Load a WAV, drop one on the window, or record something.", 14.0, CHALK_SOFT, Align2::CENTER_CENTER),
        }
    }
}
