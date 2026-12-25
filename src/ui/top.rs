//! Transport bar, view tabs and the pattern shelf.

use super::*;

impl App {
    pub(super) fn transport(&mut self, ui: &mut Ui, mut r: Rect) {
        // The name in toy letter blocks.
        let small = r.width() < 1260.0;
        let (step, px) = if small { (17.5, 2.0) } else { (23.5, 2.5) };
        let mut logo = cut_left(&mut r, step * 9.0);
        logo = Rect::from_center_size(logo.center(), vec2(logo.width(), 32.0));
        for (i, ch) in "blockhaus".chars().enumerate() {
            let c = [HOT, SUN, BRICKS[5], BRICKS[3], BRICKS[1], BRICKS[6], BRICKS[4], BRICKS[7], BRICKS[5]][i];
            let b = Rect::from_min_size(logo.min + vec2(i as f32 * step, 0.0), vec2(step - 1.0, 32.0));
            let face = block(ui.painter(), b, c, 5.0, false);
            pixels(ui.painter(), pos2(face.center().x - px * 2.5, face.center().y - px * 3.0), &ch.to_string(), px, on(c));
        }
        cut_left(&mut r, 14.0);

        let gap = 5.0;
        let mut next = |w: f32| {
            let b = cut_left(&mut r, w);
            cut_left(&mut r, gap);
            b.shrink2(vec2(0.0, 5.0))
        };
        let file = button(ui, "file", next(56.0), "File", CONCRETE_HI, false);
        let export = button(ui, "export", next(70.0), "Export", CONCRETE_HI, false);
        let undo = icon_button(ui, "undo", next(38.0), Icon::Undo, if self.undo.is_empty() { CONCRETE } else { CONCRETE_HI }, false, "Undo (Ctrl+Z)");
        let redo = icon_button(ui, "redo", next(38.0), Icon::Redo, if self.redo.is_empty() { CONCRETE } else { CONCRETE_HI }, false, "Redo (Ctrl+Y)");
        next(6.0);
        let playing = self.playing();
        let play = icon_button(ui, "play", next(58.0), Icon::Play, GO, playing, if playing { "Pause (Space)" } else { "Play (Space)" });
        let stop = icon_button(ui, "stop", next(46.0), Icon::Stop, CONCRETE_HI, false, "Stop and go back to the start");
        let rec = icon_button(ui, "rec", next(46.0), Icon::Record, HOT, self.rec, "Record what you play into the current pattern (Ctrl+R)");
        next(6.0);

        menu(&file, |ui| {
            if row(ui, "New song…") {
                self.guard(After::New);
            }
            if row(ui, "Open…") {
                self.guard(After::Open(None));
            }
            if row(ui, "Save") {
                self.save(false);
            }
            if row(ui, "Save as…") {
                self.save(true);
            }
            if row(ui, "Load the demo song") {
                self.guard(After::Demo);
            }
        });
        menu(&export, |ui| {
            if row(ui, "Song as WAV…") {
                self.export_wav();
            }
            if row(ui, "One WAV per sound…") {
                self.export_stems();
            }
            if row(ui, "Song as MIDI…") {
                self.export_midi();
            }
        });
        if undo.clicked() {
            self.step_history(true);
        }
        if redo.clicked() {
            self.step_history(false);
        }
        if play.clicked() {
            self.toggle_play();
        }
        if stop.clicked() {
            self.stop();
        }
        if rec.clicked() {
            self.toggle_rec();
        }

        // Right side, from the edge inwards.
        let mut prev = |w: f32| {
            let b = cut_right(&mut r, w);
            cut_right(&mut r, gap);
            b.shrink2(vec2(0.0, 5.0))
        };
        let ask = icon_button(ui, "help", prev(38.0), Icon::Help, CONCRETE_HI, false, "How this view works (F1)");
        if ask.clicked() {
            self.helping = true;
        }
        let keys = icon_button(ui, "keys", prev(46.0), Icon::Keys, if self.keys_open { SUN } else { CONCRETE_HI }, self.keys_open, "Show or hide the keyboard");
        if keys.clicked() {
            self.keys_open = !self.keys_open;
        }
        let m = prev(26.0);
        fill(ui.painter(), m, PLATE_LO);
        for c in 0..2 {
            let x = m.left() + 3.0 + c as f32 * 10.5;
            meter(ui.painter(), Rect::from_min_size(pos2(x, m.top() + 3.0), vec2(9.5, m.height() - 6.0)), self.out_level[c]);
        }
        let vol = prev(if small { 70.0 } else { 104.0 });
        self.master_slider(ui, vol);

        // The counter fills whatever is left.
        let lcd = Rect::from_min_max(pos2(r.left(), r.top() + 1.0), pos2(r.right() - 4.0, r.bottom() - 1.0));
        self.lcd(ui, lcd);
    }

    fn master_slider(&mut self, ui: &Ui, r: Rect) {
        let resp = ui.interact(r, ui.scope_id().with("mvol"), Sense::click_and_drag()).on_hover_text("Song volume");
        if resp.double_clicked() {
            self.p.master.vol = Master::default().vol;
        } else if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
            self.p.master.vol = ((p.x - r.left() - 6.0) / (r.width() - 12.0)).clamp(0.0, 1.0);
        }
        let p = ui.painter();
        // Rising steps, so louder looks bigger.
        let n = 10;
        let w = r.width() / n as f32;
        for i in 0..n {
            let h = r.height() * (0.25 + 0.75 * (i + 1) as f32 / n as f32);
            let b = Rect::from_min_max(pos2(r.left() + i as f32 * w, r.bottom() - h), pos2(r.left() + (i + 1) as f32 * w - 2.0, r.bottom()));
            let lit = self.p.master.vol * n as f32 > i as f32 + 0.05;
            block(p, b, if lit { SUN } else { CONCRETE_LO }, 3.0, false);
        }
    }

    fn lcd(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        fill(&p, r, INK);
        fill(&p, r.shrink(3.0), PLATE_LO);
        let mut a = r.shrink2(vec2(12.0, 6.0));

        // Pattern or song.
        let sw = cut_left(&mut a, 78.0);
        let h = sw.height() / 2.0;
        for (i, (name, song)) in [("Pattern", false), ("Song", true)].into_iter().enumerate() {
            let b = Rect::from_min_size(pos2(sw.left(), sw.top() + i as f32 * h), vec2(sw.width(), h - 1.0));
            let resp = ui.interact(b, ui.scope_id().with(("src", i)), Sense::click());
            let lit = self.song == song;
            fill(&p, b, if lit { SUN } else if resp.hovered() { PLATE_HI } else { PLATE });
            label(&p, b, name, 13.0, if lit { INK } else { CHALK_SOFT }, Align2::CENTER_CENTER);
            if resp.on_hover_text("Choose what the play button plays").clicked() {
                self.set_song(song);
            }
        }
        cut_left(&mut a, 16.0);

        let pos = self.shared.pos().max(0.0) as u32;
        let text = format!("{:>3}.{}.{:02}", pos / BAR + 1, pos % BAR / BEAT + 1, pos % BEAT / STEP + 1);
        // Everything from here on shrinks together in a narrow window.
        let k = (a.width() / 292.0).clamp(0.6, 1.0);
        let cell = cut_left(&mut a, 158.0 * k);
        let px = (3.5 * k).min(cell.height() / 9.0);
        pixels(&p, pos2(cell.left(), cell.center().y - px * 3.5), &text, px, if self.rec { HOT } else { CHALK });
        ui.interact(cell, ui.scope_id().with("pos"), Sense::hover()).on_hover_text("Bar, beat, step");

        // Tempo: drag, or click to type.
        let cell = cut_left(&mut a, 98.0 * k);
        let resp = ui.interact(cell, ui.scope_id().with("bpm"), Sense::click_and_drag()).on_hover_text("Drag to change the tempo, click for more");
        if resp.dragged() {
            let k = if ui.input(|i| i.modifiers.shift) { 0.05 } else { 0.25 };
            self.p.bpm = (self.p.bpm - resp.drag_delta().y * k).clamp(40.0, 240.0);
        } else if resp.drag_stopped() {
            self.p.bpm = (self.p.bpm * 10.0).round() / 10.0;
        }
        if resp.hovered() {
            ui.set_cursor_icon(CursorIcon::ResizeVertical);
            fill(&p, cell.expand2(vec2(5.0, 0.0)), PLATE);
        }
        let bpm = self.p.bpm;
        let text = if (bpm - bpm.round()).abs() < 0.05 { format!("{bpm:.0}") } else { format!("{bpm:.1}") };
        let w = pixels(&p, pos2(cell.left(), cell.center().y - px * 3.5), &text, px, SUN);
        let unit = Rect::from_min_max(pos2(cell.left() + w + 6.0, cell.top()), cell.max);
        if unit.width() > 24.0 * k {
            label(&p, unit, "bpm", 13.0 * k, CHALK_SOFT, Align2::LEFT_CENTER);
        }
        menu(&resp, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            Grid::new("tempo").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
                ui.label("Tempo");
                ui.add(DragValue::new(&mut self.p.bpm).range(40.0..=240.0).speed(0.2).max_decimals(1));
                ui.end_row();
                ui.label("Swing");
                let mut s = self.p.swing * 100.0;
                if ui.add(DragValue::new(&mut s).range(0.0..=100.0).speed(0.5).max_decimals(0).suffix("%")).changed() {
                    self.p.swing = s / 100.0;
                }
                ui.end_row();
            });
            let (tap, _) = ui.allocate_exact_size(vec2(170.0, 40.0), Sense::hover());
            if button(ui, "tap", tap, "Tap the beat", SUN, false).clicked() {
                self.tap();
            }
        });

        let met = cut_left(&mut a, 36.0 * k);
        let resp = ui.interact(met, ui.scope_id().with("met"), Sense::click()).on_hover_text("Metronome (Ctrl+M)");
        let c = if self.metronome { SUN } else if resp.hovered() { CHALK } else { CHALK_SOFT };
        icon(&p, Rect::from_center_size(met.center(), Vec2::splat(20.0)), Icon::Metronome, c);
        if resp.clicked() {
            self.toggle_metronome();
        }

        if a.width() > 90.0 {
            cut_left(&mut a, 10.0);
            let star = if self.dirty() { "*" } else { "" };
            let top = cut_top(&mut a, h);
            label(&p, top, &format!("{}{star}", self.p.name), 13.0, CHALK, Align2::LEFT_CENTER);
            let load = f32::from_bits(self.shared.load.load(Relaxed)) * 100.0;
            let info = if self.out.is_none() { "No sound output".into() } else { format!("Audio load {load:.0}%") };
            label(&p, a, &info, 12.0, if load > 85.0 { HOT } else { CHALK_SOFT }, Align2::LEFT_CENTER);
            let tip = match &self.out {
                Some(o) if self.midi.names.is_empty() => format!("Playing through {}. No MIDI keyboard connected.", o.name),
                Some(o) => format!("Playing through {}. MIDI: {}", o.name, self.midi.names.join(", ")),
                None => "Plug in speakers or headphones; Blockhaus keeps looking.".into(),
            };
            ui.interact(top.union(a), ui.scope_id().with("info"), Sense::hover()).on_hover_text(tip);
        }
    }

    fn tap(&mut self) {
        let now = Instant::now();
        self.taps.retain(|t| now - *t < Duration::from_secs(4));
        if self.taps.last().is_some_and(|t| now - *t > Duration::from_secs(2)) {
            self.taps.clear();
        }
        self.taps.push(now);
        let n = self.taps.len();
        if n > 2 {
            let gap = (now - self.taps[0]).as_secs_f32() / (n - 1) as f32;
            self.p.bpm = (60.0 / gap).clamp(40.0, 240.0).round();
        }
    }

    /// View tabs on the left, the patterns on the right. Tabs stand on the canvas below.
    pub(super) fn shelf(&mut self, ui: &mut Ui, mut r: Rect) {
        for (t, name, key, what) in TABS {
            let b = cut_left(&mut r, 86.0);
            let resp = ui.interact(b, ui.scope_id().with(("tab", name)), Sense::click()).on_hover_text(format!("{what} ({key:?})"));
            let lit = self.tab == t;
            let b = Rect::from_min_max(pos2(b.left(), b.top() + if lit { 2.0 } else { 8.0 }), pos2(b.right() - 4.0, b.bottom()));
            let c = if lit { PLATE } else if resp.hovered() { CONCRETE_HI } else { CONCRETE_LO };
            fill(ui.painter(), b, c);
            fill(ui.painter(), Rect::from_min_size(b.min, vec2(b.width(), 3.0)), tint(c, 0.25));
            label(ui.painter(), b, name, 16.0, if lit { CHALK } else { INK }, Align2::CENTER_CENTER);
            if resp.clicked() {
                self.tab = t;
            }
        }
        cut_left(&mut r, 18.0);
        let mut r = Rect::from_min_max(pos2(r.left(), r.top() + 4.0), pos2(r.right(), r.bottom() - 8.0));
        let add = cut_right(&mut r, 38.0);
        cut_right(&mut r, 6.0);
        if icon_button(ui, "newpat", add, Icon::Plus, CONCRETE_HI, false, "New pattern").clicked() {
            let n = self.p.patterns.len();
            let mut p = Pattern::new(format!("Pattern {}", n + 1), (n % BRICKS.len()) as u8);
            p.len = self.pattern().len;
            self.p.patterns.push(p);
            self.select_pattern(n);
        }
        let n = self.p.patterns.len();
        let w = (r.width() / n as f32).clamp(56.0, 132.0);
        // Scroll the shelf so the current pattern stays in view when there are many.
        let per = (r.width() / w).floor().max(1.0) as usize;
        let first = if self.pat >= per { self.pat + 1 - per } else { 0 };
        for i in first..n.min(first + per) {
            // The menu below can delete patterns mid-loop.
            if i >= self.p.patterns.len() {
                break;
            }
            let b = Rect::from_min_size(pos2(r.left() + (i - first) as f32 * w, r.top()), vec2(w - 5.0, r.height()));
            let c = brick(self.p.patterns[i].color);
            let lit = i == self.pat;
            let resp = button(ui, ("pat", i), b, &self.p.patterns[i].name, if lit { c } else { mix(c, CONCRETE, 0.45) }, lit);
            if lit {
                frame(ui.painter(), b.expand(1.0), 3.0, INK);
            }
            if resp.clicked() || resp.secondary_clicked() {
                self.select_pattern(i);
            }
            context(&resp, |ui| self.pattern_menu(ui, i));
        }
    }

    fn pattern_menu(&mut self, ui: &mut Ui, i: usize) {
        if i >= self.p.patterns.len() {
            return;
        }
        if row(ui, "Rename…") {
            self.rename = Some((Named::Pattern(i), self.p.patterns[i].name.clone()));
        }
        if row(ui, "Duplicate") {
            let mut p = self.p.patterns[i].clone();
            p.name = format!("{} copy", p.name);
            self.p.patterns.push(p);
            self.select_pattern(self.p.patterns.len() - 1);
        }
        if let Some(c) = swatches(ui, self.p.patterns[i].color) {
            self.p.patterns[i].color = c;
        }
        if self.p.patterns.len() > 1 && row(ui, "Delete") {
            self.say(format!("Deleted {}. Ctrl+Z brings it back.", self.p.patterns[i].name));
            self.p.remove_pattern(i);
            self.notes.sel.clear();
            self.tidy();
            self.send(Cmd::Source(self.source()));
        }
    }
}

/// Row of brick colours to choose from.
pub(super) fn swatches(ui: &mut Ui, now: u8) -> Option<u8> {
    let (r, _) = ui.allocate_exact_size(vec2(200.0, 34.0), Sense::hover());
    let mut hit = None;
    for i in 0..BRICKS.len() {
        let b = Rect::from_min_size(r.min + vec2(6.0 + i as f32 * 24.0, 6.0), vec2(21.0, 21.0));
        if key_block(ui, ("sw", i), b, BRICKS[i], i as u8 == now).0.clicked() {
            hit = Some(i as u8);
        }
    }
    hit
}
