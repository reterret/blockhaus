//! The start screen: pick a style, get a song.

use super::*;
use crate::groove::{GROOVES, Groove};

enum Start {
    Style(usize),
    Empty,
    Open,
    Demo,
    Close,
}

impl App {
    /// Shows the start screen over whatever is open.
    pub fn welcome(&mut self) {
        self.starting = true;
    }

    pub(super) fn start_modal(&mut self, ctx: &Context) {
        let m = modal(ctx, "start").show(ctx, |ui| {
            let size = vec2(784.0, 412.0);
            ui.set_width(size.x);
            let (mut r, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut pick = None;
            label(ui.painter(), cut_top(&mut r, 32.0), "What do you want to make?", 24.0, INK, Align2::LEFT_CENTER);
            let sub = "Pick a style. You get a finished little song to play with, and everything in it can be changed.";
            label(ui.painter(), cut_top(&mut r, 24.0), sub, 14.0, INK_SOFT, Align2::LEFT_CENTER);
            cut_top(&mut r, 8.0);
            let mut foot = cut_bottom(&mut r, 38.0);
            cut_bottom(&mut r, 14.0);
            let (w, h) = (r.width() / 4.0, r.height() / 2.0);
            for (i, g) in GROOVES.iter().enumerate() {
                let b = Rect::from_min_size(r.min + vec2((i % 4) as f32 * w, (i / 4) as f32 * h + 8.0), vec2(w - 10.0, h - 14.0));
                if tile(ui, i, b, g).clicked() {
                    pick = Some(Start::Style(i));
                }
            }
            for (k, w, text, what) in [("empty", 130.0, "Empty song", Start::Empty), ("open", 136.0, "Open a song…", Start::Open), ("demo", 122.0, "Demo song", Start::Demo)] {
                if button(ui, k, cut_left(&mut foot, w), text, CONCRETE, false).clicked() {
                    pick = Some(what);
                }
                cut_left(&mut foot, 8.0);
            }
            foot.max.x -= 10.0;
            if button(ui, "shut", cut_right(&mut foot, 90.0), "Close", CONCRETE, false).clicked() {
                pick = Some(Start::Close);
            }
            pick
        });
        let shut = m.should_close();
        match m.inner {
            Some(Start::Style(i)) => {
                self.replace(crate::ideas::starter(i), None, Tab::Song);
                self.play();
                self.say("Press Space to hear it. Double-click a brick to change what's inside.");
            }
            Some(Start::Empty) => self.blank(),
            Some(Start::Open) => self.go(After::Open(None)),
            Some(Start::Demo) => self.go(After::Demo),
            Some(Start::Close) => self.starting = false,
            None if shut => self.starting = false,
            None => {}
        }
    }
}

/// A brick with the style's own beat drawn on it.
fn tile(ui: &Ui, i: usize, r: Rect, g: &Groove) -> Response {
    let c = BRICKS[i % BRICKS.len()];
    let resp = ui.interact(r, ui.scope_id().with(("style", i)), Sense::click());
    let c = if resp.hovered() { tint(c, 0.16) } else { c };
    let p = ui.painter();
    studs(p, r, c, 29.0, 7.0);
    let mut a = block(p, r, c, 7.0, resp.is_pointer_button_down_on()).shrink2(vec2(12.0, 9.0));
    if resp.has_focus() {
        frame(p, r.expand(3.0), 3.0, INK);
    }
    let mut top = cut_top(&mut a, 24.0);
    let bpm = cut_right(&mut top, 58.0);
    label(p, top, g.name, 18.0, on(c), Align2::LEFT_CENTER);
    label(p, bpm, &format!("{:.0} bpm", g.bpm), 12.0, on(c), Align2::RIGHT_CENTER);
    cut_top(&mut a, 6.0);
    let (w, h) = (a.width() / 16.0, a.height() / 4.0);
    for lane in 0..4 {
        let steps = g.lanes.get(lane).map(|l| l.2.as_bytes());
        for s in 0..16 {
            let b = Rect::from_min_size(a.min + vec2(s as f32 * w, lane as f32 * h), vec2(w - 2.0, h - 2.0));
            let col = match steps.map(|t| t[s]) {
                Some(b'X') => Color32::WHITE,
                Some(b'x') => tint(c, 0.72),
                Some(b'o') => tint(c, 0.4),
                _ => shade(c, 0.26),
            };
            fill(p, b, col);
        }
    }
    resp
}
