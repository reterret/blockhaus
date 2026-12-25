//! Step sequencer: one row of blocks per sound.

use super::top::swatches;
use super::*;
use crate::groove::GROOVES;
use crate::ideas;

#[derive(Default)]
pub(super) struct View {
    x: f32,
    y: f32,
    /// Whether the current drag lays blocks down or picks them up.
    paint: Option<bool>,
}

const LENGTHS: [(&str, u32); 8] =
    [("Half a bar", BAR / 2), ("1 bar", BAR), ("2 bars", BAR * 2), ("3 bars", BAR * 3), ("4 bars", BAR * 4), ("8 bars", BAR * 8), ("12 bars", BAR * 12), ("16 bars", BAR * 16)];

pub(super) fn length_name(len: u32) -> String {
    LENGTHS.iter().find(|l| l.1 == len).map_or(format!("{} steps", len / STEP), |l| l.0.into())
}

impl App {
    pub(super) fn length_menu(&mut self, resp: &Response) {
        menu(resp, |ui| {
            for (name, len) in LENGTHS {
                if row(ui, name) {
                    self.p.patterns[self.pat].resize(len);
                }
            }
        });
    }

    pub(super) fn beats(&mut self, ui: &mut Ui, r: Rect) {
        fill(ui.painter(), r, PLATE);
        let mut r = r.shrink(12.0);
        let mut bar = cut_top(&mut r, 34.0);
        cut_top(&mut r, 10.0);
        let add = button(ui, "add", cut_left(&mut bar, 116.0), "Add a sound", GO, false);
        if add.clicked() {
            self.adding = true;
        }
        cut_left(&mut bar, 8.0);
        let g = button(ui, "groove", cut_left(&mut bar, 124.0), "Drop in a beat", SUN, false);
        menu(&g, |ui| {
            self.groove_rows(ui);
        });
        cut_left(&mut bar, 8.0);
        let len = button(ui, "len", cut_left(&mut bar, 104.0), &length_name(self.pattern().len), CONCRETE_HI, false).on_hover_text("Pattern length");
        self.length_menu(&len);
        let hint = "Click or drag to lay blocks, click again to remove. Shift+drag up or down for loudness.";
        hint_line(ui.painter(), bar.shrink2(vec2(16.0, 0.0)), hint);

        if self.p.channels.is_empty() {
            label(ui.painter(), r, "No sounds yet. Add one, or drop in a beat to get going.", 18.0, CHALK_SOFT, Align2::CENTER_CENTER);
            return;
        }

        let row_h = 44.0;
        let head = 300.0;
        let steps = self.pattern().len.div_ceil(STEP);
        let grid_w = r.width() - head;
        let sw = (grid_w / steps as f32).clamp(24.0, 84.0);
        let total_h = self.p.channels.len() as f32 * row_h;
        if ui.rect_contains_pointer(r) {
            let d = ui.input(|i| i.smooth_scroll_delta());
            self.beats.y -= d.y;
            self.beats.x -= d.x;
        }
        let playing = self.playing() && !self.song;
        let now = (self.shared.pos() / STEP as f64) as u32;
        if playing && sw * steps as f32 > grid_w {
            // Follow the playhead a page at a time.
            let page = (grid_w / sw).floor().max(1.0);
            self.beats.x = (now as f32 / page).floor() * page * sw;
        }
        self.beats.y = self.beats.y.clamp(0.0, (total_h - r.height()).max(0.0));
        self.beats.x = self.beats.x.clamp(0.0, (sw * steps as f32 - grid_w).max(0.0));

        let outer = ui.clip_rect();
        let ids: Vec<u8> = self.p.channels.iter().map(|c| c.id).collect();
        for (n, id) in ids.into_iter().enumerate() {
            let row = Rect::from_min_size(pos2(r.left(), r.top() + n as f32 * row_h - self.beats.y), vec2(r.width(), row_h));
            if row.bottom() < r.top() || row.top() > r.bottom() {
                continue;
            }
            ui.set_clip_rect(r.intersect(outer));
            let mut a = row;
            let h = cut_left(&mut a, head);
            self.beat_head(ui, h.shrink2(vec2(0.0, 3.0)), id);
            if self.p.channel(id).is_none() {
                continue;
            }
            ui.set_clip_rect(a.intersect(r).intersect(outer));
            if self.is_steps(id) {
                self.step_row(ui, a, id, steps, sw, playing.then_some(now));
            } else {
                self.roll_row(ui, a, id, sw, playing);
            }
        }
        ui.set_clip_rect(outer);
        if !ui.input(|i| i.pointer.any_down()) {
            self.beats.paint = None;
        }
    }

    /// Menu rows that drop a groove into the current pattern.
    pub(super) fn groove_rows(&mut self, ui: &mut Ui) {
        for (i, g) in GROOVES.iter().enumerate() {
            if row(ui, g.name) {
                let kit = self.p.channel(self.ch).filter(|c| c.engine == crate::inst::Engine::Kit).map(|c| c.id);
                if !ideas::beat(&mut self.p, self.pat, i, kit) {
                    self.say("Some parts were left out because all 32 sound slots are in use.");
                } else if !self.playing() {
                    self.say(format!("Dropped in a {} beat. Press Space to hear it.", g.name));
                }
                self.notes.sel.clear();
                self.notes.center = true;
            }
        }
    }

    /// Steps suit parts that only ever hit one pitch on the grid; anything else is a melody.
    pub(super) fn is_steps(&self, id: u8) -> bool {
        let Some(c) = self.p.channel(id) else { return true };
        self.pattern().channel(id).all(|n| n.pitch == c.root && n.start % STEP == 0 && n.len <= STEP * 2)
    }

    fn beat_head(&mut self, ui: &mut Ui, mut r: Rect, id: u8) {
        let i = self.p.channels.iter().position(|c| c.id == id).unwrap();
        let c = self.p.channels[i].clone();
        let sq = |r: &mut Rect| {
            let b = cut_left(r, 27.0);
            Rect::from_center_size(b.center(), vec2(25.0, 30.0))
        };
        let m = button(ui, ("mute", id), sq(&mut r), "M", if c.mute { HOT } else { PLATE_HI }, c.mute).on_hover_text("Mute");
        if m.clicked() {
            self.p.channels[i].mute ^= true;
        }
        let s = button(ui, ("solo", id), sq(&mut r), "S", if c.solo { SUN } else { PLATE_HI }, c.solo).on_hover_text("Hear only this. Ctrl+click for only this one.");
        if s.clicked() {
            let on = !c.solo;
            if ui.input(|i| i.modifiers.command) {
                self.p.channels.iter_mut().for_each(|c| c.solo = false);
            }
            self.p.channels[i].solo = on;
        }
        cut_left(&mut r, 4.0);
        cut_right(&mut r, 14.0);
        let vol = cut_right(&mut r, 62.0);
        cut_right(&mut r, 6.0);
        let lit = self.ch == id;
        let (resp, face) = key_block(ui, ("chan", id), r, brick(c.color), false);
        let glow = (self.levels[id as usize] * 1.6).min(1.0);
        if glow > 0.03 {
            let bar = Rect::from_min_size(pos2(face.left(), face.bottom() - 4.0), vec2(face.width() * glow, 4.0));
            fill(ui.painter(), bar, Color32::WHITE);
        }
        label(ui.painter(), face.shrink2(vec2(9.0, 0.0)), &c.name, 14.5, on(brick(c.color)), Align2::LEFT_CENTER);
        if lit {
            frame(ui.painter(), r.expand(1.5), 2.5, CHALK);
        }
        if resp.clicked() {
            self.select_channel(id);
            self.blip(id, c.root, 0.35);
        }
        if resp.double_clicked() {
            self.tab = Tab::Sound;
        }
        self.channel_menu(&resp, id);
        // That menu can move or delete this row.
        let Some(i) = self.p.channels.iter().position(|c| c.id == id) else { return };

        // Volume as a small staircase.
        let resp = ui.interact(vol, ui.scope_id().with(("vol", id)), Sense::click_and_drag()).on_hover_text("Volume");
        if resp.double_clicked() {
            self.p.channels[i].strip.vol = Strip::default().vol;
        } else if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
            self.p.channels[i].strip.vol = ((p.x - vol.left()) / vol.width()).clamp(0.0, 1.0);
        }
        let n = 7;
        let w = vol.width() / n as f32;
        for k in 0..n {
            let h = (vol.height() - 8.0) * (0.3 + 0.7 * (k + 1) as f32 / n as f32);
            let b = Rect::from_min_max(pos2(vol.left() + k as f32 * w, vol.bottom() - 4.0 - h), pos2(vol.left() + (k + 1) as f32 * w - 2.0, vol.bottom() - 4.0));
            let on = self.p.channels[i].strip.vol * n as f32 > k as f32 + 0.05;
            fill(ui.painter(), b, if on { CHALK_SOFT } else { PLATE_HI });
        }
    }

    pub(super) fn channel_menu(&mut self, resp: &Response, id: u8) {
        context(resp, |ui| {
            let Some(i) = self.p.channels.iter().position(|c| c.id == id) else { return };
            if row(ui, "Edit notes") {
                self.select_channel(id);
                self.tab = Tab::Notes;
            }
            if row(ui, "Change the sound") {
                self.select_channel(id);
                self.tab = Tab::Sound;
            }
            if row(ui, "Rename…") {
                self.rename = Some((Named::Channel(id), self.p.channels[i].name.clone()));
            }
            for (name, every) in [("Fill every 2 steps", 2), ("Fill every 4 steps", 4), ("Fill every 8 steps", 8)] {
                if row(ui, name) {
                    let pitch = self.p.channels[i].root;
                    let pat = &mut self.p.patterns[self.pat];
                    pat.notes.retain(|n| n.ch != id);
                    for s in (0..pat.len / STEP).step_by(every) {
                        pat.toggle_step(id, s, pitch);
                    }
                }
            }
            if row(ui, "Clear this row") {
                self.p.patterns[self.pat].notes.retain(|n| n.ch != id);
            }
            if row(ui, "Duplicate") {
                match self.p.free_id() {
                    Some(new) => {
                        let mut c = self.p.channels[i].clone();
                        c.id = new;
                        c.name = format!("{} copy", c.name);
                        self.p.channels.insert(i + 1, c);
                        for p in &mut self.p.patterns {
                            let more: Vec<Note> = p.channel(id).map(|n| Note { ch: new, ..*n }).collect();
                            p.notes.extend(more);
                        }
                    }
                    None => self.say("All 32 sound slots are in use. Remove one first."),
                }
            }
            if i > 0 && row(ui, "Move up") {
                self.p.channels.swap(i, i - 1);
            }
            if i + 1 < self.p.channels.len() && row(ui, "Move down") {
                self.p.channels.swap(i, i + 1);
            }
            if let Some(c) = swatches(ui, self.p.channels.iter().find(|c| c.id == id).map_or(0, |c| c.color)) {
                self.p.channels.iter_mut().filter(|c| c.id == id).for_each(|x| x.color = c);
            }
            if row(ui, "Delete") {
                self.say(format!("Deleted {}. Ctrl+Z brings it back.", self.p.channel(id).map_or("", |c| &c.name)));
                self.p.remove_channel(id);
                self.notes.sel.clear();
                self.tidy();
            }
        });
    }

    fn step_row(&mut self, ui: &mut Ui, r: Rect, id: u8, steps: u32, sw: f32, now: Option<u32>) {
        let c = self.p.channel(id).unwrap();
        let (color, root, dull) = (brick(c.color), c.root, c.mute);
        let resp = ui.interact(r, ui.scope_id().with(("steps", id)), Sense::click_and_drag());
        let scroll = self.beats.x;
        let at = |p: Pos2| ((p.x - r.left() + scroll) / sw).floor() as i64;
        let ptr = ui.input(|i| i.pointer.latest_pos());
        let (down, second, shift) = ui.input(|i| (i.pointer.primary_down(), i.pointer.secondary_down(), i.modifiers.shift));
        if let Some(pos) = ptr.filter(|p| resp.is_pointer_button_down_on() && r.x_range().contains(p.x)) {
            let s = at(pos);
            if (0..steps as i64).contains(&s) {
                let s = s as u32;
                let pat = &mut self.p.patterns[self.pat];
                if shift {
                    let y = ((r.bottom() - 6.0 - pos.y) / (r.height() - 12.0)).clamp(0.05, 1.0);
                    if let Some(k) = pat.step(id, s) {
                        pat.notes[k].vel = y;
                    }
                } else if second {
                    if pat.step(id, s).is_some() {
                        pat.toggle_step(id, s, root);
                    }
                } else if down {
                    let has = pat.step(id, s).is_some();
                    let lay = *self.beats.paint.get_or_insert(!has);
                    if lay != has {
                        pat.toggle_step(id, s, root);
                        if lay && !self.playing() {
                            self.blip(id, root, 0.2);
                        }
                    }
                }
            }
        }
        let hover = resp.hover_pos().map(at);
        let p = ui.painter();
        for s in 0..steps {
            let b = Rect::from_min_size(pos2(r.left() + s as f32 * sw - self.beats.x, r.top() + 3.0), vec2(sw - 3.0, r.height() - 6.0));
            if b.right() < r.left() || b.left() > r.right() {
                continue;
            }
            let here = now == Some(s);
            match self.pattern().step(id, s) {
                Some(k) => {
                    let vel = self.pattern().notes[k].vel;
                    let c = if dull { mix(color, PLATE, 0.6) } else if here { tint(color, 0.55) } else { color };
                    let face = block(p, b, c, 5.0, here);
                    // Softer hits leave the block part empty.
                    let cap = face.height() * (1.0 - vel) * 0.9;
                    if cap > 1.0 {
                        fill(p, Rect::from_min_size(face.min, vec2(face.width(), cap)), shade(c, 0.45));
                    }
                }
                None => {
                    let base = if s / 4 % 2 == 0 { PLATE_HI } else { mix(PLATE_HI, PLATE_LO, 0.55) };
                    let c = if here { mix(base, CHALK, 0.35) } else if hover == Some(s as i64) { tint(base, 0.18) } else { base };
                    fill(p, b, c);
                    let w = (sw * 0.34).min(14.0);
                    fill(p, Rect::from_center_size(b.center(), vec2(w, w)), shade(c, 0.22));
                }
            }
        }
    }

    /// Small picture of a melody; clicking it opens the note editor.
    fn roll_row(&mut self, ui: &mut Ui, r: Rect, id: u8, sw: f32, playing: bool) {
        let c = self.p.channel(id).unwrap();
        let color = if c.mute { mix(brick(c.color), PLATE, 0.6) } else { brick(c.color) };
        let resp = ui.interact(r, ui.scope_id().with(("roll", id)), Sense::click()).on_hover_text("Click to edit these notes");
        let w = self.pattern().len as f32 / STEP as f32 * sw - 3.0;
        let b = Rect::from_min_size(pos2(r.left() - self.beats.x, r.top() + 3.0), vec2(w, r.height() - 6.0));
        let p = ui.painter();
        fill(p, b, if resp.hovered() { tint(PLATE_HI, 0.12) } else { PLATE_HI });
        mini_notes(p, b.shrink2(vec2(0.0, 4.0)), self.pattern(), Some(id), 0, self.pattern().len, |_| color);
        if playing {
            let x = b.left() + (self.shared.pos() / STEP as f64) as f32 * sw;
            fill(p, Rect::from_min_size(pos2(x, b.top()), vec2(3.0, b.height())), CHALK);
        }
        if resp.clicked() {
            self.select_channel(id);
            self.tab = Tab::Notes;
        }
    }
}

/// Draws the notes of `pat` from tick `from`, repeating the pattern to fill `len` ticks across `r`.
pub(super) fn mini_notes(p: &Painter, r: Rect, pat: &Pattern, only: Option<u8>, from: u32, len: u32, color: impl Fn(u8) -> Color32) {
    let notes = || pat.notes.iter().filter(|n| only.is_none_or(|id| n.ch == id) && n.start < pat.len);
    let (lo, hi) = notes().fold((127u8, 0u8), |(l, h), n| (l.min(n.pitch), h.max(n.pitch)));
    if lo > hi {
        return;
    }
    // Keep narrow ranges from turning into slabs.
    let span = (hi - lo) as f32 + 1.0;
    let (span, lo) = if span < 8.0 { (8.0, lo as f32 - (8.0 - span) / 2.0) } else { (span, lo as f32) };
    let h = r.height() / span;
    let px = r.width() / len as f32;
    let clip = p.clip_rect();
    let mut base = -((from % pat.len) as f32);
    while base < len as f32 {
        if r.left() + (base + pat.len as f32) * px >= clip.left() && r.left() + base * px <= clip.right() {
            for n in notes() {
                let a = (base + n.start as f32).max(0.0);
                let b = (base + (n.start + n.len).min(pat.len) as f32).min(len as f32);
                if b <= a {
                    continue;
                }
                let y = r.bottom() - (n.pitch as f32 - lo + 1.0) * h;
                let q = Rect::from_min_size(pos2(r.left() + a * px, y), vec2(((b - a) * px - 1.0).max(1.5), (h - 0.5).max(2.0)));
                fill(p, q, color(n.ch));
            }
        }
        base += pat.len as f32;
    }
}
