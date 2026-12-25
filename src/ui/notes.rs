//! Note editor: pitch up, time across, one block per note.

use super::piano::is_black;
use super::*;
use crate::ideas;
use crate::inst::{DRUM_NAMES, Engine, gm_drum};
use std::collections::BTreeSet;

pub(super) struct View {
    /// Pixels per step and per semitone.
    zoom: f32,
    row: f32,
    x: f32,
    y: f32,
    /// Scroll to the notes the next time the view is drawn.
    pub center: bool,
    snap: u32,
    chord: usize,
    /// Length given to the next note.
    len: u32,
    /// Indices into the pattern's notes.
    pub sel: BTreeSet<usize>,
    drag: Option<Drag>,
    heard: Option<u8>,
}

impl Default for View {
    fn default() -> Self {
        View {
            zoom: 0.0,
            row: 17.0,
            x: 0.0,
            y: 0.0,
            center: true,
            snap: STEP,
            chord: 1,
            len: STEP * 2,
            sel: BTreeSet::new(),
            drag: None,
            heard: None,
        }
    }
}

enum Drag {
    /// Start tick and pitch under the pointer, plus the notes as they were.
    Move(i64, i32, Vec<(usize, Note)>),
    Size(i64, Vec<(usize, Note)>),
    Box(Pos2),
    Erase,
}

const SNAPS: [(&str, u32); 7] =
    [("1/4 note", BEAT), ("1/8 note", STEP * 2), ("1/8 triplet", 32), ("1/16 note", STEP), ("1/16 triplet", 16), ("1/32 note", STEP / 2), ("No snap", 1)];
const CHORDS: [(&str, usize); 4] = [("Single notes", 1), ("Three-note chords", 3), ("Seventh chords", 4), ("Ninth chords", 5)];
const KEYS: f32 = 74.0;
const VEL: f32 = 86.0;

impl App {
    pub(super) fn notes(&mut self, ui: &mut Ui, r: Rect) {
        fill(ui.painter(), r, PLATE);
        let mut r = r.shrink(12.0);
        let list = cut_left(&mut r, 150.0);
        self.channel_list(ui, list);
        cut_left(&mut r, 14.0);
        let Some(c) = self.p.channel(self.ch).cloned() else {
            label(ui.painter(), r, "Add a sound, then draw its notes here.", 18.0, CHALK_SOFT, Align2::CENTER_CENTER);
            return;
        };
        let mut bar = cut_top(&mut r, 34.0);
        cut_top(&mut r, 8.0);
        self.notes_bar(ui, &mut bar);
        self.notes_keys(ui);

        let mut vel = cut_bottom(&mut r, VEL);
        cut_bottom(&mut r, 6.0);
        let vhead = cut_left(&mut vel, KEYS);
        label(ui.painter(), vhead.shrink2(vec2(0.0, 6.0)), "Loudness", 12.5, CHALK_SOFT, Align2::LEFT_TOP);
        let keys = cut_left(&mut r, KEYS);
        let grid = r;

        let len = self.pattern().len;
        let steps = len as f32 / STEP as f32;
        let fit = grid.width() / steps;
        let playing = self.playing() && !self.song;
        let pos = self.shared.pos();
        let v = &mut self.notes;
        if v.zoom == 0.0 {
            v.zoom = fit.max(16.0);
        }
        if ui.rect_contains_pointer(grid.union(keys)) {
            let (d, z, at) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.pointer.latest_pos()));
            if z != 1.0 {
                let x = at.map_or(0.0, |p| p.x - grid.left());
                let new = (v.zoom * z).clamp(6.0, 160.0);
                v.x = (v.x + x) * new / v.zoom - x;
                v.zoom = new;
            } else {
                v.x -= d.x;
                v.y -= d.y;
            }
        }
        v.zoom = v.zoom.max(fit);
        if std::mem::take(&mut v.center) {
            let (lo, hi) = self.p.patterns[self.pat].channel(c.id).fold((127, 0), |(l, h), n| (n.pitch.min(l), n.pitch.max(h)));
            let mid = if lo > hi { if c.engine == Engine::Kit { 44.0 } else { c.root as f32 + 5.0 } } else { (lo as f32 + hi as f32) * 0.5 };
            v.y = (127.5 - mid) * v.row - grid.height() * 0.5;
        }
        v.y = v.y.clamp(0.0, (128.0 * v.row - grid.height()).max(0.0));
        v.x = v.x.clamp(0.0, (steps * v.zoom - grid.width()).max(0.0));
        let ppt = v.zoom / STEP as f32;
        if playing && v.drag.is_none() {
            let x = pos as f32 * ppt - v.x;
            if x > grid.width() || x < 0.0 {
                v.x = (pos as f32 * ppt).min(steps * v.zoom - grid.width()).max(0.0);
            }
        }
        let geo = Geo { r: grid, ppt, row: v.row, x: v.x, y: v.y };

        let outer = ui.clip_rect();
        ui.set_clip_rect(keys.intersect(outer));
        self.key_column(ui, keys, &geo, &c);
        ui.set_clip_rect(grid.intersect(outer));
        self.grid(ui, &geo, &c);
        self.edit(ui, &geo, &c);
        if playing {
            fill(ui.painter(), Rect::from_min_size(pos2(geo.tx(pos as f32) - 1.0, grid.top()), vec2(3.0, grid.height())), CHALK);
        }
        ui.set_clip_rect(vel.intersect(outer));
        self.velocity(ui, vel, &geo, brick(c.color));
        ui.set_clip_rect(outer);
    }

    fn notes_bar(&mut self, ui: &mut Ui, bar: &mut Rect) {
        let b = button(ui, "ideas", cut_left(bar, 124.0), "Drop in notes", SUN, false).on_hover_text("Ready-made parts that fit the song. Pick the same one again for a new version.");
        menu(&b, |ui| self.idea_rows(ui));
        cut_left(bar, 6.0);
        self.eraser(ui, cut_left(bar, 38.0), "Eraser. Right-clicking a note removes it too.");
        cut_left(bar, 6.0);
        let name = SNAPS.iter().find(|s| s.1 == self.notes.snap).map_or("Snap", |s| s.0);
        let b = button(ui, "snap", cut_left(bar, 108.0), name, CONCRETE_HI, false).on_hover_text("Grid notes snap to");
        menu(&b, |ui| {
            for (n, s) in SNAPS {
                if row(ui, n) {
                    self.notes.snap = s;
                }
            }
        });
        cut_left(bar, 6.0);
        let name = CHORDS.iter().find(|s| s.1 == self.notes.chord).map_or("", |s| s.0);
        let b = button(ui, "chord", cut_left(bar, 146.0), name, if self.notes.chord > 1 { SUN } else { CONCRETE_HI }, false).on_hover_text("What one click draws");
        menu(&b, |ui| {
            for (n, s) in CHORDS {
                if row(ui, n) {
                    self.notes.chord = s;
                }
            }
        });
        cut_left(bar, 6.0);
        let text = if self.p.scale == 0 { "Any key".to_string() } else { format!("{} {}", NOTE_NAMES[self.p.key as usize], SCALES[self.p.scale].0.to_lowercase()) };
        let b = button(ui, "scale", cut_left(bar, 158.0), &text, CONCRETE_HI, false).on_hover_text("Song key. Notes in the key get lighter rows, and chords follow it.");
        menu(&b, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(208.0, 74.0), Sense::hover());
            for (i, n) in NOTE_NAMES.iter().enumerate() {
                let b = Rect::from_min_size(r.min + vec2((i % 6) as f32 * 34.0 + 2.0, (i / 6) as f32 * 35.0 + 2.0), vec2(31.0, 31.0));
                if button(ui, ("k", i), b, n, if self.p.key as usize == i { SUN } else { CONCRETE }, self.p.key as usize == i).clicked() {
                    self.p.key = i as u8;
                }
            }
            for (i, (n, _)) in SCALES.iter().enumerate() {
                if row(ui, n) {
                    self.p.scale = i;
                }
            }
        });
        cut_left(bar, 6.0);
        let name = super::beats::length_name(self.pattern().len);
        let b = button(ui, "len", cut_left(bar, 92.0), &name, CONCRETE_HI, false).on_hover_text("Pattern length");
        self.length_menu(&b);
        cut_left(bar, 6.0);
        if button(ui, "quant", cut_left(bar, 92.0), "Line up", CONCRETE_HI, false).on_hover_text("Move notes onto the nearest grid line").clicked() {
            let g = self.notes.snap.max(2);
            let len = self.pattern().len;
            self.each(|n| n.start = ((n.start + g / 2) / g * g).min(len.saturating_sub(1) / g * g));
        }
        let hint = if self.erasing {
            "Click or drag over notes to remove them. Press Esc to stop."
        } else {
            "Click to draw. Drag a note to move it. Ctrl+drag selects."
        };
        hint_line(ui.painter(), bar.shrink2(vec2(12.0, 0.0)), hint);
    }

    fn idea_rows(&mut self, ui: &mut Ui) {
        let (pat, ch) = (self.pat, self.ch);
        let Some(c) = self.p.channel(ch) else { return };
        if c.engine.is_drum() {
            heading(ui, "Beats");
            self.groove_rows(ui);
            return;
        }
        let mut what = None;
        heading(ui, "Chords");
        for (i, g) in ideas::PROGRESSIONS.iter().enumerate() {
            if row(ui, g.name) {
                ideas::chords(&mut self.p, pat, ch, i);
                what = Some(format!("{} chords", g.name));
            }
        }
        heading(ui, "To go with the chords");
        let n = self.ideas;
        if row(ui, "Bass line") {
            ideas::bass(&mut self.p, pat, ch, n as usize);
            what = Some("a bass line".into());
        }
        if row(ui, "Melody") {
            ideas::melody(&mut self.p, pat, ch, n);
            what = Some("a melody".into());
        }
        if row(ui, "Arpeggio") {
            ideas::arpeggio(&mut self.p, pat, ch, n as usize);
            what = Some("an arpeggio".into());
        }
        if let Some(what) = what {
            self.ideas += 1;
            self.notes.sel.clear();
            self.notes.center = true;
            self.notes.zoom = 0.0;
            if !self.playing() {
                self.say(format!("Dropped in {what}. Press Space to hear it."));
            }
        }
    }

    /// Applies an edit to the selection, or to the whole part when nothing is selected.
    fn each(&mut self, f: impl Fn(&mut Note)) {
        let (all, ch) = (self.notes.sel.is_empty(), self.ch);
        for (i, n) in self.p.patterns[self.pat].notes.iter_mut().enumerate() {
            if n.ch == ch && (all || self.notes.sel.contains(&i)) {
                f(n);
            }
        }
    }

    fn notes_keys(&mut self, ui: &Ui) {
        if ui.ctx().egui_wants_keyboard_input() || self.covered() {
            return;
        }
        let ch = self.ch;
        self.notes.sel.retain(|i| self.p.patterns[self.pat].notes.get(*i).is_some_and(|n| n.ch == ch));
        let (mut copy, mut cut, mut paste, mut del, mut all, mut dup) = (false, false, None, false, false, false);
        let (mut dp, mut dt) = (0i32, 0i32);
        ui.input_mut(|i| {
            for e in &i.events {
                match e {
                    Event::Copy => copy = true,
                    Event::Cut => cut = true,
                    Event::Paste(s) => paste = Some(s.clone()),
                    _ => {}
                }
            }
            del = i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace);
            all = i.consume_key(Modifiers::COMMAND, Key::A);
            dup = i.consume_key(Modifiers::COMMAND, Key::D);
            let oct = if i.modifiers.shift { 12 } else { 1 };
            dp = oct * (i.key_pressed(Key::ArrowUp) as i32 - i.key_pressed(Key::ArrowDown) as i32);
            dt = i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32;
        });
        let notes = &self.p.patterns[self.pat].notes;
        if all {
            self.notes.sel = (0..notes.len()).filter(|i| notes[*i].ch == ch).collect();
        }
        let picked: Vec<Note> = self.notes.sel.iter().map(|i| notes[*i]).collect();
        if (copy || cut) && !picked.is_empty() {
            // Notes travel as text, so they can go to another song too.
            if let Ok(s) = serde_json::to_string(&picked) {
                ui.ctx().copy_text(s);
            }
        }
        if (cut || del) && !picked.is_empty() {
            self.drop_selected();
        }
        if let Some(v) = paste.and_then(|s| serde_json::from_str::<Vec<Note>>(&s).ok()) {
            let first = v.iter().map(|n| n.start).min().unwrap_or(0);
            let at = if self.playing() { 0 } else { (self.shared.pos() as u32 / BEAT * BEAT) % self.pattern().len };
            self.insert(v.into_iter().map(|n| Note { ch, start: n.start - first + at, ..n }).collect());
        }
        if dup && !picked.is_empty() {
            let (a, b) = picked.iter().fold((u32::MAX, 0), |(a, b), n| (a.min(n.start), b.max(n.start + n.len)));
            let shift = (b - a).div_ceil(BEAT) * BEAT;
            self.insert(picked.into_iter().map(|n| Note { start: n.start + shift, ..n }).collect());
        }
        if !self.notes.sel.is_empty() && (dp != 0 || dt != 0) {
            let g = self.notes.snap.max(2) as i32;
            let len = self.pattern().len as i32;
            self.each(|n| {
                n.pitch = (n.pitch as i32 + dp).clamp(0, 127) as u8;
                n.start = (n.start as i32 + dt * g).clamp(0, len - 1) as u32;
            });
        }
    }

    /// Adds notes that fit the pattern and selects them.
    fn insert(&mut self, v: Vec<Note>) {
        let p = &mut self.p.patterns[self.pat];
        let from = p.notes.len();
        let len = p.len;
        p.notes.extend(v.into_iter().filter(|n| n.start < len && n.len > 0 && n.pitch < 128 && n.vel.is_finite()));
        self.notes.sel = (from..p.notes.len()).collect();
    }
    fn drop_selected(&mut self) {
        let sel = std::mem::take(&mut self.notes.sel);
        let mut i = 0;
        self.p.patterns[self.pat].notes.retain(|_| {
            i += 1;
            !sel.contains(&(i - 1))
        });
    }

    fn key_column(&mut self, ui: &mut Ui, r: Rect, g: &Geo, c: &Channel) {
        let resp = ui.interact(r, ui.scope_id().with("keycol"), Sense::click_and_drag());
        let p = ui.painter();
        let color = brick(c.color);
        for pitch in g.pitches() {
            let y = g.py(pitch);
            let b = Rect::from_min_size(pos2(r.left(), y), vec2(r.width() - 3.0, g.row - 1.0));
            let black = is_black(pitch);
            let base = if self.held.contains_key(&(pitch as u8)) { color } else if black { INK } else { CHALK };
            fill(p, b, base);
            let name = if c.engine == Engine::Kit {
                if !(35..=70).contains(&pitch) {
                    continue;
                }
                DRUM_NAMES[gm_drum(pitch)].to_string()
            } else if pitch % 12 == 0 || (self.p.scale > 0 && pitch % 12 == self.p.key as i32) {
                note_name(pitch as u8)
            } else {
                continue;
            };
            label(p, b.shrink2(vec2(6.0, 0.0)), &name, 11.5, on(base), if c.engine == Engine::Kit { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER });
        }
        let over = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on()).map(|q| g.pitch(q.y).clamp(0, 127) as u8);
        self.audition(over);
    }

    /// Keeps one audition note sounding under the pointer.
    fn audition(&mut self, pitch: Option<u8>) {
        if self.notes.heard == pitch {
            return;
        }
        self.notes.heard = pitch;
        if let Some(p) = pitch {
            self.blip(self.ch, p, 0.3);
        }
    }

    fn grid(&self, ui: &Ui, g: &Geo, c: &Channel) {
        let p = ui.painter();
        fill(p, g.r, PLATE_LO);
        for pitch in g.pitches() {
            let light = if self.p.scale > 0 { self.p.in_scale(pitch as u8) } else { !is_black(pitch) };
            if light {
                fill(p, Rect::from_min_size(pos2(g.r.left(), g.py(pitch)), vec2(g.r.width(), g.row - 1.0)), PLATE_HI);
            }
        }
        let len = self.pattern().len;
        let fine = if g.ppt * STEP as f32 > 14.0 { STEP } else { BEAT };
        for t in (0..=len).step_by(fine as usize) {
            let x = g.tx(t as f32);
            if !g.r.x_range().expand(2.0).contains(x) {
                continue;
            }
            let (w, col) = if t % BAR == 0 { (3.0, INK) } else if t % BEAT == 0 { (2.0, PLATE_LO) } else { (1.0, PLATE_LO) };
            fill(p, Rect::from_min_size(pos2(x - w * 0.5, g.r.top()), vec2(w, g.r.height())), col);
        }
        // Other parts show through faintly, for harmony at a glance.
        for n in self.pattern().notes.iter().filter(|n| n.ch != c.id) {
            let Some(o) = self.p.channel(n.ch).filter(|o| !o.engine.is_drum()) else { continue };
            fill(p, g.note(n).shrink2(vec2(0.0, 4.0)), mix(PLATE, brick(o.color), 0.35));
        }
    }

    fn edit(&mut self, ui: &mut Ui, g: &Geo, c: &Channel) {
        let resp = ui.interact(g.r, ui.scope_id().with("grid"), Sense::click_and_drag());
        let ptr = resp.interact_pointer_pos().or(resp.hover_pos());
        let edge = |n: &Note, q: Pos2| {
            let b = g.note(n);
            q.x > b.right() - (b.width() * 0.35).min(8.0)
        };
        let notes = &self.p.patterns[self.pat].notes;
        let under = ptr.and_then(|q| notes.iter().rposition(|n| n.ch == c.id && g.hit(n, q)));
        let color = brick(c.color);
        let p = ui.painter().clone();
        let playing = (self.playing() && !self.song).then(|| self.shared.pos());
        for (i, n) in notes.iter().enumerate().filter(|(_, n)| n.ch == c.id) {
            let b = g.note(n);
            if !b.intersects(g.r) {
                continue;
            }
            let sel = self.notes.sel.contains(&i);
            let live = playing.is_some_and(|t| t >= n.start as f64 && t < (n.start + n.len) as f64);
            let col = mix(PLATE_HI, color, 0.4 + 0.6 * n.vel);
            let col = if live { tint(col, 0.5) } else if under == Some(i) { if self.erasing { mix(col, HOT, 0.6) } else { tint(col, 0.15) } } else { col };
            let face = block(&p, b, col, 3.0, live);
            if sel {
                frame(&p, b.expand(0.5), 2.0, CHALK);
            }
            if b.width() > 34.0 && g.row >= 15.0 && c.engine != Engine::Kit {
                label(&p, face.shrink2(vec2(5.0, 0.0)), &note_name(n.pitch), 11.0, on(col), Align2::LEFT_CENTER);
            }
        }
        if notes.iter().all(|n| n.ch != c.id) {
            let at = Rect::from_center_size(g.r.center(), vec2(400.0, 38.0));
            fill(&p, at, INK);
            label(&p, at, "Click to draw a note, or drop some in", 16.0, CHALK, Align2::CENTER_CENTER);
        }
        let Some(q) = ptr else { return };
        if let Some(i) = under
            && self.notes.drag.is_none()
        {
            ui.set_cursor_icon(if self.erasing { CursorIcon::Crosshair } else if edge(&notes[i], q) { CursorIcon::ResizeHorizontal } else { CursorIcon::Grab });
        }

        let (t, pitch) = (g.tick(q.x), g.pitch(q.y).clamp(0, 127));
        let snap = self.notes.snap as i64;
        let len = self.pattern().len as i64;
        let (first, second, mods) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.secondary_pressed(), i.modifiers));
        let mine = resp.is_pointer_button_down_on();
        if mine && (second || (first && self.erasing)) {
            self.notes.drag = Some(Drag::Erase);
        } else if mine && first {
            if let Some(i) = under {
                if !self.notes.sel.contains(&i) {
                    if !mods.shift {
                        self.notes.sel.clear();
                    }
                    self.notes.sel.insert(i);
                }
                let orig = self.notes.sel.iter().map(|k| (*k, notes[*k])).collect();
                self.notes.len = notes[i].len;
                let resize = edge(&notes[i], q);
                self.notes.heard = None;
                self.audition(Some(self.p.patterns[self.pat].notes[i].pitch));
                self.notes.drag = Some(if resize { Drag::Size(t, orig) } else { Drag::Move(t, pitch, orig) });
            } else if mods.command {
                self.notes.drag = Some(Drag::Box(q));
            } else if t >= 0 && t < len {
                let start = (t / snap * snap) as u32;
                let nl = self.notes.len.min((len - start as i64) as u32).max(1);
                let pitches = if self.notes.chord > 1 && !c.engine.is_drum() { self.p.chord(pitch as u8, self.notes.chord) } else { vec![pitch as u8] };
                self.insert(pitches.iter().map(|&pitch| Note { ch: c.id, start, len: nl, pitch, vel: 0.8 }).collect());
                for &k in &pitches {
                    self.blip(c.id, k, 0.35);
                }
                self.notes.heard = Some(pitch as u8);
                let orig = self.notes.sel.iter().map(|k| (*k, self.p.patterns[self.pat].notes[*k])).collect();
                self.notes.drag = Some(Drag::Move(t, pitch, orig));
            }
        }
        match self.notes.drag.take() {
            Some(Drag::Erase) => {
                if let Some(i) = under {
                    self.p.patterns[self.pat].notes.remove(i);
                    self.notes.sel.clear();
                }
                self.notes.drag = Some(Drag::Erase);
            }
            Some(Drag::Move(t0, p0, orig)) => {
                // Move as a group: nobody leaves the pattern.
                let lo = orig.iter().map(|o| o.1.start as i64).min().unwrap_or(0);
                let hi = orig.iter().map(|o| o.1.start as i64).max().unwrap_or(0);
                let dt = ((t - t0) as f64 / snap as f64).round() as i64 * snap;
                let dt = dt.clamp(-lo, (len - 1 - hi).max(0) / snap * snap);
                for (i, o) in &orig {
                    if let Some(n) = self.p.patterns[self.pat].notes.get_mut(*i) {
                        n.start = (o.start as i64 + dt) as u32;
                        n.pitch = (o.pitch as i32 + pitch - p0).clamp(0, 127) as u8;
                    }
                }
                if self.notes.heard != Some(pitch as u8) && pitch != p0 {
                    self.audition(Some(pitch as u8));
                }
                ui.set_cursor_icon(CursorIcon::Grabbing);
                self.notes.drag = Some(Drag::Move(t0, p0, orig));
            }
            Some(Drag::Size(t0, orig)) => {
                for (i, o) in &orig {
                    let end = o.start as i64 + o.len as i64 + t - t0;
                    let end = (end as f64 / snap as f64).round() as i64 * snap;
                    if let Some(n) = self.p.patterns[self.pat].notes.get_mut(*i) {
                        n.len = (end - o.start as i64).max(snap.max(6)).min(len) as u32;
                        self.notes.len = n.len;
                    }
                }
                ui.set_cursor_icon(CursorIcon::ResizeHorizontal);
                self.notes.drag = Some(Drag::Size(t0, orig));
            }
            Some(Drag::Box(from)) => {
                let b = Rect::from_two_pos(from, q);
                fill(&p, b, Color32::from_rgba_unmultiplied(246, 193, 47, 40));
                frame(&p, b, 2.0, SUN);
                let notes = &self.p.patterns[self.pat].notes;
                self.notes.sel = (0..notes.len()).filter(|i| notes[*i].ch == c.id && g.note(&notes[*i]).intersects(b)).collect();
                self.notes.drag = Some(Drag::Box(from));
            }
            None => {}
        }
        if !ui.input(|i| i.pointer.any_down()) {
            self.notes.drag = None;
        }
    }

    fn velocity(&mut self, ui: &mut Ui, r: Rect, g: &Geo, color: Color32) {
        let resp = ui.interact(r, ui.scope_id().with("vel"), Sense::click_and_drag());
        let p = ui.painter();
        fill(p, r, PLATE_LO);
        let inner = r.shrink2(vec2(0.0, 5.0));
        let ch = self.ch;
        if let Some(q) = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on()) {
            let v = ((inner.bottom() - q.y) / inner.height()).clamp(0.05, 1.0);
            let sel = &self.notes.sel;
            let near = |n: &Note| (g.tx(n.start as f32) + 5.0 - q.x).abs() < 7.0;
            let notes = &mut self.p.patterns[self.pat].notes;
            // With a selection, only selected notes react, so chords can be shaped one voice at a time.
            let limited = notes.iter().enumerate().any(|(i, n)| n.ch == ch && near(n) && sel.contains(&i));
            for (i, n) in notes.iter_mut().enumerate() {
                if n.ch == ch && near(n) && (!limited || sel.contains(&i)) {
                    n.vel = v;
                }
            }
        }
        for (i, n) in self.pattern().notes.iter().enumerate().filter(|(_, n)| n.ch == ch) {
            let x = g.tx(n.start as f32);
            let c = if self.notes.sel.contains(&i) { tint(color, 0.45) } else { color };
            block(p, Rect::from_min_max(pos2(x + 1.0, inner.bottom() - inner.height() * n.vel), pos2(x + 10.0, inner.bottom())), c, 3.0, false);
        }
    }
}

/// Where ticks and pitches land on screen.
struct Geo {
    r: Rect,
    ppt: f32,
    row: f32,
    x: f32,
    y: f32,
}

impl Geo {
    fn tx(&self, t: f32) -> f32 {
        self.r.left() + t * self.ppt - self.x
    }
    fn py(&self, p: i32) -> f32 {
        self.r.top() + (127 - p) as f32 * self.row - self.y
    }
    fn tick(&self, x: f32) -> i64 {
        ((x - self.r.left() + self.x) / self.ppt).floor() as i64
    }
    fn pitch(&self, y: f32) -> i32 {
        127 - ((y - self.r.top() + self.y) / self.row).floor() as i32
    }
    fn pitches(&self) -> std::ops::RangeInclusive<i32> {
        self.pitch(self.r.bottom()).max(0)..=self.pitch(self.r.top()).min(127)
    }
    /// Includes the hairline gap between rows, so no spot in a cell misses its note.
    fn hit(&self, n: &Note, q: Pos2) -> bool {
        self.pitch(q.y) == n.pitch as i32 && self.note(n).expand2(vec2(1.0, 1.0)).contains(q)
    }
    fn note(&self, n: &Note) -> Rect {
        Rect::from_min_size(pos2(self.tx(n.start as f32), self.py(n.pitch as i32)), vec2((n.len as f32 * self.ppt - 1.0).max(4.0), self.row - 1.0))
    }
}
