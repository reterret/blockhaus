//! The song: pattern bricks on a studded baseplate.

use super::beats::mini_notes;
use super::*;

pub(super) struct View {
    /// Pixels per bar, and scroll offsets in pixels.
    zoom: f32,
    x: f32,
    y: f32,
    snap: u32,
    grab: Option<Grab>,
    /// When a brick was last placed, so a fast second click isn't taken as "open".
    placed: Option<Instant>,
}

impl Default for View {
    fn default() -> Self {
        View { zoom: 56.0, x: 0.0, y: 0.0, snap: BAR, grab: None, placed: None }
    }
}

#[derive(Clone, Copy)]
enum Grab {
    /// Clip index, and where inside the clip it was picked up.
    Move(usize, i64),
    Size(usize),
    Erase,
    Loop(u32),
}

const HEAD: f32 = 138.0;
const RULER: f32 = 26.0;
const LANE: f32 = 46.0;
const SNAPS: [(&str, u32); 4] = [("Snap to bar", BAR), ("Snap to half bar", BAR / 2), ("Snap to beat", BEAT), ("Snap to step", STEP)];

impl App {
    pub(super) fn song(&mut self, ui: &mut Ui, r: Rect) {
        fill(ui.painter(), r, PLATE);
        let mut r = r.shrink(12.0);
        let mut bar = cut_top(&mut r, 34.0);
        cut_top(&mut r, 8.0);
        self.song_bar(ui, &mut bar);

        let ruler = Rect::from_min_size(pos2(r.left() + HEAD, r.top()), vec2(r.width() - HEAD, RULER));
        let area = Rect::from_min_max(pos2(r.left() + HEAD, r.top() + RULER), r.max);
        let playing = self.playing() && self.song;
        let pos = if self.song { self.shared.pos() } else { 0.0 };
        let v = &mut self.songv;
        if ui.rect_contains_pointer(r) {
            let (d, z, at) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.pointer.latest_pos()));
            if z != 1.0 {
                let x = at.map_or(0.0, |p| p.x - area.left());
                let new = (v.zoom * z).clamp(12.0, 320.0);
                v.x = (v.x + x) * new / v.zoom - x;
                v.zoom = new;
            } else {
                v.x -= d.x;
                v.y -= d.y;
            }
        }
        let tracks = self.p.tracks.len();
        let end = self.p.song_len() + BAR * 16;
        v.y = v.y.clamp(0.0, (tracks as f32 * LANE + 40.0 - area.height()).max(0.0));
        v.x = v.x.clamp(0.0, (end as f32 / BAR as f32 * v.zoom - area.width() * 0.5).max(0.0));
        let ppt = v.zoom / BAR as f32;
        if playing && v.grab.is_none() {
            let x = pos as f32 * ppt - v.x;
            if x > area.width() * 0.96 || x < 0.0 {
                v.x = (pos as f32 * ppt - 20.0).max(0.0);
            }
        }
        let vx = v.x;
        let tick = |x: f32| ((x - area.left() + vx) / ppt) as i64;
        let x_of = |t: f32| area.left() + t * ppt - vx;

        self.ruler(ui, ruler, &tick, &x_of);
        let outer = ui.clip_rect();
        ui.set_clip_rect(Rect::from_min_max(pos2(r.left(), area.top()), area.max).intersect(outer));
        self.track_heads(ui, Rect::from_min_max(pos2(r.left(), area.top()), pos2(area.left() - 4.0, area.bottom())));
        ui.set_clip_rect(area.intersect(outer));
        self.clips(ui, area, &tick, &x_of);
        if self.p.clips.is_empty() && self.songv.grab.is_none() {
            self.empty_song(ui, area);
        }
        if self.song {
            let x = x_of(pos as f32);
            fill(ui.painter(), Rect::from_min_size(pos2(x - 1.5, area.top()), vec2(3.0, area.height())), CHALK);
        }
        ui.set_clip_rect(outer);
    }

    fn song_bar(&mut self, ui: &mut Ui, bar: &mut Rect) {
        let name = SNAPS.iter().find(|s| s.1 == self.songv.snap).map_or("Snap", |s| s.0);
        let snap = button(ui, "snap", cut_left(bar, 140.0), name, CONCRETE_HI, false);
        menu(&snap, |ui| {
            for (n, s) in SNAPS {
                if row(ui, n) {
                    self.songv.snap = s;
                }
            }
        });
        cut_left(bar, 8.0);
        if icon_button(ui, "zout", cut_left(bar, 36.0), Icon::Minus, CONCRETE_HI, false, "Zoom out (Ctrl+scroll)").clicked() {
            self.songv.zoom = (self.songv.zoom / 1.4).max(12.0);
        }
        cut_left(bar, 4.0);
        if icon_button(ui, "zin", cut_left(bar, 36.0), Icon::Plus, CONCRETE_HI, false, "Zoom in (Ctrl+scroll)").clicked() {
            self.songv.zoom = (self.songv.zoom * 1.4).min(320.0);
        }
        cut_left(bar, 8.0);
        self.eraser(ui, cut_left(bar, 38.0), "Eraser. Right-clicking a brick removes it too.");
        cut_left(bar, 8.0);
        let build = button(ui, "build", cut_left(bar, 124.0), "Build it for me", SUN, false).on_hover_text("Lays your patterns out as a whole song, with a start, a build-up and an ending");
        if build.clicked() {
            self.build();
        }
        cut_left(bar, 8.0);
        if self.looping.is_some() {
            if button(ui, "unloop", cut_left(bar, 104.0), "Stop looping", SUN, false).clicked() {
                self.looping = None;
                self.send(Cmd::Loop(None));
            }
            cut_left(bar, 8.0);
        }
        let hint = if self.erasing {
            "Click or drag over bricks to remove them. Press Esc to put the eraser away."
        } else {
            "Click a lane to place the selected pattern. Double-click a brick to edit it. Pull its right edge to repeat it."
        };
        hint_line(ui.painter(), bar.shrink2(vec2(16.0, 0.0)), hint);
    }

    /// Toggles between drawing and removing; shared by the Song and Notes views.
    pub(super) fn eraser(&mut self, ui: &Ui, r: Rect, tip: &str) {
        if icon_button(ui, "eraser", r, Icon::Eraser, if self.erasing { HOT } else { CONCRETE_HI }, self.erasing, tip).clicked() {
            self.erasing = !self.erasing;
        }
    }

    fn build(&mut self) {
        let had = !self.p.clips.is_empty();
        if !crate::ideas::arrange(&mut self.p) {
            self.say("There's nothing to build with yet. Put some notes in a pattern first.");
            return;
        }
        self.looping = None;
        self.send(Cmd::Loop(None));
        self.song_pos = 0;
        if !self.playing() {
            self.send(Cmd::Seek(0));
        }
        (self.songv.x, self.songv.y) = (0.0, 0.0);
        let bars = self.p.song_len() / BAR;
        self.say(if had { format!("Built {bars} bars. Ctrl+Z brings the old song back.") } else { format!("Built {bars} bars. Press Space to hear them.") });
    }

    /// What to do with an empty song, right where the bricks will go.
    fn empty_song(&mut self, ui: &Ui, r: Rect) {
        let ready = self.p.patterns.iter().any(|t| !t.notes.is_empty());
        let b = Rect::from_center_size(r.center(), vec2(430.0, if ready { 112.0 } else { 74.0 }));
        // Keeps presses on the card from landing on the lanes below.
        ui.interact(b, ui.scope_id().with("card"), Sense::click_and_drag());
        let mut a = block(ui.painter(), b, INK, 6.0, false).shrink2(vec2(18.0, 14.0));
        let text = if ready { "Click a lane to place a pattern, or" } else { "Lay a beat in Beats or draw notes in Notes first," };
        label(ui.painter(), cut_top(&mut a, 22.0), text, 16.0, CHALK, Align2::CENTER_CENTER);
        if ready {
            let go = Rect::from_center_size(pos2(a.center().x, a.bottom() - 21.0), vec2(170.0, 40.0));
            if button(ui, "build2", go, "Build it for me", SUN, false).clicked() {
                self.build();
            }
        } else {
            label(ui.painter(), a, "then arrange it into a song here.", 16.0, CHALK, Align2::CENTER_CENTER);
        }
    }

    fn ruler(&mut self, ui: &mut Ui, r: Rect, tick: &dyn Fn(f32) -> i64, x_of: &dyn Fn(f32) -> f32) {
        let p = ui.painter_at(r);
        fill(&p, r, PLATE_LO);
        let ppb = self.songv.zoom;
        let every = [1u32, 2, 4, 8, 16].into_iter().find(|e| *e as f32 * ppb > 34.0).unwrap_or(16);
        let first = (tick(r.left()).max(0) as u32 / BAR) / every * every;
        if let Some((a, b)) = self.looping {
            fill(&p, Rect::from_min_max(pos2(x_of(a as f32), r.top()), pos2(x_of(b as f32), r.bottom())), SUN);
        }
        let mut b = first;
        while x_of((b * BAR) as f32) < r.right() {
            let x = x_of((b * BAR) as f32);
            let inside = self.looping.is_some_and(|(a, e)| b * BAR >= a && b * BAR < e);
            let c = if inside { INK } else { CHALK_SOFT };
            fill(&p, Rect::from_min_size(pos2(x, r.top()), vec2(2.0, r.height())), if inside { INK } else { PLATE_HI });
            pixels(&p, pos2(x + 6.0, r.top() + 8.0), &(b + 1).to_string(), 1.5, c);
            b += every;
        }
        let resp = ui
            .interact(r, ui.scope_id().with("ruler"), Sense::click_and_drag())
            .on_hover_text("Click to jump here. Drag to loop a section, right-click to clear the loop.");
        if resp.secondary_clicked() {
            self.looping = None;
            self.send(Cmd::Loop(None));
        }
        let Some(at) = resp.interact_pointer_pos().map(|q| tick(q.x).max(0) as u32) else { return };
        if resp.drag_started_by(PointerButton::Primary) {
            self.songv.grab = Some(Grab::Loop(at / BAR * BAR));
        }
        if let Some(Grab::Loop(from)) = self.songv.grab {
            let to = at / BAR * BAR;
            self.looping = Some((from.min(to), from.max(to) + BAR));
            if resp.drag_stopped() {
                self.songv.grab = None;
                self.set_song(true);
                self.send(Cmd::Loop(self.looping));
            }
        } else if resp.clicked() {
            self.set_song(true);
            self.send(Cmd::Seek(at / BEAT * BEAT));
        }
    }

    fn track_heads(&mut self, ui: &mut Ui, r: Rect) {
        for i in 0..self.p.tracks.len() {
            let row_ = Rect::from_min_size(pos2(r.left(), r.top() + i as f32 * LANE - self.songv.y), vec2(r.width(), LANE - 3.0));
            if row_.top() > r.bottom() || row_.bottom() < r.top() {
                continue;
            }
            let t = &self.p.tracks[i];
            fill(ui.painter(), row_, PLATE_HI);
            let mut a = row_;
            let m = cut_right(&mut a, 34.0);
            let m = Rect::from_center_size(m.center(), vec2(24.0, 26.0));
            label(ui.painter(), a.shrink2(vec2(10.0, 0.0)), &t.name.clone(), 13.5, if t.mute { CHALK_SOFT } else { CHALK }, Align2::LEFT_CENTER);
            let mute = t.mute;
            if button(ui, ("tm", i), m, "M", if mute { HOT } else { INK_SOFT }, mute).on_hover_text("Mute").clicked() {
                self.p.tracks[i].mute ^= true;
            }
            let resp = ui.interact(a, ui.scope_id().with(("th", i)), Sense::click());
            if resp.double_clicked() {
                self.rename = Some((Named::Track(i), self.p.tracks[i].name.clone()));
            }
            context(&resp, |ui| {
                if row(ui, "Rename…") {
                    self.rename = Some((Named::Track(i), self.p.tracks[i].name.clone()));
                }
                if row(ui, "Clear this track") {
                    self.p.clips.retain(|c| c.track != i);
                }
            });
        }
        let y = r.top() + self.p.tracks.len() as f32 * LANE - self.songv.y;
        let add = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 32.0));
        if add.top() < r.bottom() && self.p.tracks.len() < 64 && button(ui, "addtrack", add, "Add a track", PLATE_HI, false).clicked() {
            let n = self.p.tracks.len() + 1;
            self.p.tracks.push(Track { name: format!("Track {n}"), mute: false });
        }
    }

    fn clips(&mut self, ui: &mut Ui, r: Rect, tick: &dyn Fn(f32) -> i64, x_of: &dyn Fn(f32) -> f32) {
        let p = ui.painter().clone();
        let n = self.p.tracks.len();
        let y_of = |t: usize| r.top() + t as f32 * LANE - self.songv.y;
        let plate = Rect::from_min_max(r.min, pos2(r.right(), y_of(n).min(r.bottom())));
        fill(&p, plate, PLATE_LO);

        // Studs: one per beat when there is room, otherwise one per bar.
        let zoom = self.songv.zoom;
        let grid = if zoom >= 72.0 { BEAT } else { BAR };
        let gpx = grid as f32 / BAR as f32 * zoom;
        let first = tick(r.left()).max(0) as u32 / grid;
        let last = tick(r.right()).max(0) as u32 / grid + 1;
        for t in 0..n {
            let y = y_of(t);
            if y > r.bottom() || y + LANE < r.top() {
                continue;
            }
            fill(&p, Rect::from_min_size(pos2(r.left(), y + LANE - 3.0), vec2(r.width(), 3.0)), PLATE);
            for g in first..=last {
                let x = x_of((g * grid) as f32);
                if g * grid % BAR == 0 {
                    let strong = g * grid % (BAR * 4) == 0;
                    fill(&p, Rect::from_min_size(pos2(x - 1.0, y), vec2(2.0, LANE - 3.0)), if strong { PLATE_HI } else { PLATE });
                }
                if gpx > 12.0 {
                    let w = (gpx * 0.34).min(15.0);
                    let c = pos2(x + gpx * 0.5, y + (LANE - 3.0) * 0.5);
                    fill(&p, Rect::from_center_size(c, vec2(w, w)), PLATE);
                    fill(&p, Rect::from_min_size(c - vec2(w * 0.5, w * 0.5), vec2(w, 2.0)), PLATE_HI);
                }
            }
        }

        let rect_of = |c: &Clip| {
            Rect::from_min_max(pos2(x_of(c.start as f32), y_of(c.track) + 7.0), pos2(x_of((c.start + c.len) as f32) - 1.5, y_of(c.track) + LANE - 4.0))
        };
        let resp = ui.interact(r, ui.scope_id().with("clips"), Sense::click_and_drag());
        let ptr = resp.interact_pointer_pos().or(resp.hover_pos());
        // Later clips are drawn on top, so look for them first.
        let under = ptr.and_then(|q| self.p.clips.iter().rposition(|c| rect_of(c).expand2(vec2(0.0, 6.0)).contains(q)));
        let edge = |i: usize, q: Pos2| {
            let b = rect_of(&self.p.clips[i]);
            q.x > b.right() - (b.width() * 0.3).min(9.0)
        };
        if let (Some(i), Some(q)) = (under, ptr)
            && self.songv.grab.is_none()
        {
            ui.set_cursor_icon(if self.erasing { CursorIcon::Crosshair } else if edge(i, q) { CursorIcon::ResizeHorizontal } else { CursorIcon::Grab });
        }

        for (i, c) in self.p.clips.iter().enumerate() {
            let b = rect_of(c);
            if b.right() < r.left() || b.left() > r.right() || b.top() > r.bottom() || b.bottom() < r.top() {
                continue;
            }
            let pat = &self.p.patterns[c.pattern];
            let mut col = brick(pat.color);
            if self.p.tracks[c.track].mute {
                col = mix(col, PLATE, 0.65);
            } else if under == Some(i) {
                col = if self.erasing { mix(col, HOT, 0.6) } else { tint(col, 0.12) };
            }
            studs(&p, b, col, (zoom / 4.0).clamp(9.0, 26.0), 5.0);
            let face = block(&p, b, col, 5.0, false);
            let q = p.with_clip_rect(face.intersect(p.clip_rect()));
            let ink = shade(col, 0.55);
            mini_notes(&q, Rect::from_min_max(face.min + vec2(0.0, 14.0), face.max - vec2(0.0, 2.0)), pat, None, 0, c.len, |_| ink);
            // Notches where the pattern starts over.
            let mut t = pat.len;
            while t < c.len {
                let x = x_of((c.start + t) as f32);
                fill(&q, Rect::from_min_size(pos2(x - 1.0, face.top()), vec2(2.0, 7.0)), ink);
                t += pat.len;
            }
            let left = face.left().max(r.left());
            if face.right() - left > 22.0 {
                label(&q, Rect::from_min_max(pos2(left + 6.0, face.top() + 2.0), pos2(face.right() - 3.0, face.top() + 16.0)), &pat.name, 12.5, on(col), Align2::LEFT_CENTER);
            }
        }

        let snap = self.songv.snap as i64;
        let Some(q) = ptr else { return };
        let t = tick(q.x).max(0);
        let track = ((q.y - r.top() + self.songv.y) / LANE).max(0.0) as usize;

        // Ghost of the brick a click would place.
        if under.is_none() && !self.erasing && resp.hovered() && self.songv.grab.is_none() && track < n {
            let g = Clip { pattern: self.pat, track, start: (t / snap * snap) as u32, len: self.pattern().len };
            let c = brick(self.pattern().color);
            fill(&p, rect_of(&g), Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 60));
            frame(&p, rect_of(&g), 2.0, c);
        }

        let press = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.secondary_pressed(), i.modifiers));
        let mine = resp.is_pointer_button_down_on();
        if mine && (press.1 || (press.0 && self.erasing)) {
            self.songv.grab = Some(Grab::Erase);
        } else if mine && press.0 {
            self.songv.grab = match under {
                Some(i) if edge(i, q) => Some(Grab::Size(i)),
                Some(i) => {
                    let mut i = i;
                    if press.2.shift {
                        self.p.clips.push(self.p.clips[i]);
                        i = self.p.clips.len() - 1;
                    }
                    self.select_pattern(self.p.clips[i].pattern);
                    Some(Grab::Move(i, t - self.p.clips[i].start as i64))
                }
                None if track < n => {
                    let start = (t / snap * snap) as u32;
                    self.p.clips.push(Clip { pattern: self.pat, track, start, len: self.pattern().len });
                    self.songv.placed = Some(Instant::now());
                    Some(Grab::Move(self.p.clips.len() - 1, t - start as i64))
                }
                None => None,
            };
        }
        if resp.double_clicked()
            && !self.erasing
            && self.songv.placed.is_none_or(|t| t.elapsed().as_secs_f32() > 0.7)
            && let Some(i) = under
        {
            self.songv.grab = None;
            self.select_pattern(self.p.clips[i].pattern);
            self.open_pattern();
            return;
        }
        match self.songv.grab {
            Some(Grab::Erase) => {
                if let Some(i) = under {
                    self.p.clips.remove(i);
                }
            }
            Some(Grab::Move(i, off)) if i < self.p.clips.len() => {
                let c = &mut self.p.clips[i];
                c.start = (((t - off) as f64 / snap as f64).round() as i64 * snap).max(0) as u32;
                c.track = track.min(n - 1);
                ui.set_cursor_icon(CursorIcon::Grabbing);
            }
            Some(Grab::Size(i)) if i < self.p.clips.len() => {
                let c = &mut self.p.clips[i];
                let end = ((t as f64 / snap as f64).round() as i64 * snap).max(c.start as i64 + snap.min(STEP as i64 * 4));
                c.len = (end - c.start as i64) as u32;
                ui.set_cursor_icon(CursorIcon::ResizeHorizontal);
            }
            _ => {}
        }
        if !ui.input(|i| i.pointer.any_down()) {
            self.songv.grab = None;
        }
    }
}
