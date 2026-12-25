//! Mixer: a strip per sound, effects for the selected one, and the shared room and echo.

use super::*;
use crate::inst::{ParamDef, Scale as PScale};

const fn def(name: &'static str, min: f32, def: f32, unit: &'static str) -> ParamDef {
    ParamDef { name, min, max: if min < -1.0 { -min } else { 1.0 }, def, scale: PScale::Lin, unit }
}

pub(super) type Field = fn(&mut Strip) -> &mut f32;
pub(super) const EFFECTS: [(ParamDef, Field); 10] = [
    (def("Low", -15.0, 0.0, "dB"), |s| &mut s.low),
    (def("Mid", -15.0, 0.0, "dB"), |s| &mut s.mid),
    (def("High", -15.0, 0.0, "dB"), |s| &mut s.high),
    (def("Filter", -1.0, 0.0, "%"), |s| &mut s.filter),
    (def("Drive", 0.0, 0.0, "%"), |s| &mut s.drive),
    (def("Squash", 0.0, 0.0, "%"), |s| &mut s.comp),
    (def("Chorus", 0.0, 0.0, "%"), |s| &mut s.chorus),
    (def("Echo", 0.0, 0.0, "%"), |s| &mut s.delay),
    (def("Room", 0.0, 0.0, "%"), |s| &mut s.reverb),
    (def("Pump", 0.0, 0.0, "%"), |s| &mut s.pump),
];
const TIMES: [&str; 6] = ["1/16", "1/8 T", "1/8", "1/8 D", "1/4", "1/4 D"];
const ROOM: ParamDef = def("Room size", 0.0, 0.5, "%");
const DAMP: ParamDef = def("Softness", 0.0, 0.4, "%");
const TIME: ParamDef = ParamDef { name: "Echo time", min: 0.0, max: 5.0, def: 3.0, scale: PScale::Pick(&TIMES), unit: "" };
const FEED: ParamDef = def("Echo repeats", 0.0, 0.35, "%");
const GLUE: ParamDef = def("Glue", 0.0, 0.3, "%");

impl App {
    pub(super) fn mixer(&mut self, ui: &mut Ui, r: Rect) {
        fill(ui.painter(), r, PLATE);
        let mut r = r.shrink(12.0);
        let mut fx = cut_bottom(&mut r, 176.0);
        cut_bottom(&mut r, 12.0);

        // Strips.
        let n = self.p.channels.len();
        let w = (r.width() / n.max(1) as f32).clamp(74.0, 108.0);
        if ui.rect_contains_pointer(r) {
            let d = ui.input(|i| i.smooth_scroll_delta());
            self.mixer_x -= d.x + d.y;
        }
        self.mixer_x = self.mixer_x.clamp(0.0, (w * n as f32 - r.width()).max(0.0));
        let outer = ui.clip_rect();
        ui.set_clip_rect(r.expand(3.0).intersect(outer));
        for i in 0..n {
            let b = Rect::from_min_size(pos2(r.left() + i as f32 * w - self.mixer_x, r.top()), vec2(w - 8.0, r.height()));
            if b.right() > r.left() && b.left() < r.right() && i < self.p.channels.len() {
                self.strip(ui, b, i);
            }
        }
        ui.set_clip_rect(outer);
        if n == 0 {
            label(ui.painter(), r, "Every sound you add gets a strip here.", 18.0, CHALK_SOFT, Align2::CENTER_CENTER);
        }

        // Effects for the selected strip, then the shared effects.
        let w = (fx.width() * 0.34).max(390.0);
        let shared = cut_right(&mut fx, w);
        cut_right(&mut fx, 12.0);
        for panel in [fx, shared] {
            fill(ui.painter(), panel, CONCRETE);
        }
        if let Some(i) = self.p.channels.iter().position(|c| c.id == self.ch) {
            let c = brick(self.p.channels[i].color);
            let mut a = fx;
            let side = cut_left(&mut a, 118.0);
            fill(ui.painter(), side, c);
            label(ui.painter(), side.shrink(10.0), &self.p.channels[i].name.clone(), 17.0, on(c), Align2::LEFT_TOP);
            label(ui.painter(), side.shrink(10.0), "Effects", 13.0, on(c), Align2::LEFT_BOTTOM);
            let a = a.shrink2(vec2(10.0, 10.0));
            let cw = a.width() / EFFECTS.len() as f32;
            for (k, (d, get)) in EFFECTS.iter().enumerate() {
                let b = Rect::from_min_size(pos2(a.left() + k as f32 * cw, a.top()), vec2(cw - 7.0, a.height()));
                tower(ui, ("fx", k), b, d, get(&mut self.p.channels[i].strip), c);
            }
        }
        let mut a = shared;
        let side = cut_left(&mut a, 78.0);
        fill(ui.painter(), side, INK);
        label(ui.painter(), side.shrink(10.0), "Song", 17.0, CHALK, Align2::LEFT_TOP);
        label(ui.painter(), side.shrink(10.0), "Shared", 13.0, CHALK_SOFT, Align2::LEFT_BOTTOM);
        let a = a.shrink2(vec2(10.0, 10.0));
        let cw = a.width() / 5.0;
        let at = |k: usize| Rect::from_min_size(pos2(a.left() + k as f32 * cw, a.top()), vec2(cw - 7.0, a.height()));
        let m = &mut self.p.master;
        tower(ui, "room", at(0), &ROOM, &mut m.room, BRICKS[4]);
        tower(ui, "damp", at(1), &DAMP, &mut m.damp, BRICKS[4]);
        let mut t = m.delay as f32;
        tower(ui, "time", at(2), &TIME, &mut t, BRICKS[5]);
        m.delay = t as usize;
        tower(ui, "feed", at(3), &FEED, &mut m.feedback, BRICKS[5]);
        tower(ui, "glue", at(4), &GLUE, &mut m.glue, SUN);
    }

    fn strip(&mut self, ui: &mut Ui, r: Rect, i: usize) {
        let (id, name, color, mute, solo) = {
            let c = &self.p.channels[i];
            (c.id, c.name.clone(), brick(c.color), c.mute, c.solo)
        };
        let lit = self.ch == id;
        fill(ui.painter(), r, if lit { CONCRETE_HI } else { CONCRETE });
        let mut a = r.shrink(7.0);
        let head = cut_top(&mut a, 34.0);
        let resp = button(ui, ("strip", id), head, &name, color, lit);
        if resp.clicked() {
            self.select_channel(id);
        }
        self.channel_menu(&resp, id);
        // That menu can move or delete this strip.
        let Some(i) = self.p.channels.iter().position(|c| c.id == id) else { return };
        cut_top(&mut a, 6.0);

        // Pan is a sliding block.
        let pan = cut_top(&mut a, 18.0);
        let resp = ui.interact(pan, ui.scope_id().with(("pan", id)), Sense::click_and_drag()).on_hover_text("Left or right. Double-click to centre.");
        let s = &mut self.p.channels[i].strip;
        if resp.double_clicked() {
            s.pan = 0.0;
        } else if let Some(q) = resp.interact_pointer_pos().filter(|_| resp.dragged()) {
            let v = ((q.x - pan.left()) / pan.width() * 2.0 - 1.0).clamp(-1.0, 1.0);
            s.pan = if v.abs() < 0.06 { 0.0 } else { v };
        }
        let v = s.pan;
        let p = ui.painter();
        fill(p, Rect::from_center_size(pan.center(), vec2(pan.width(), 6.0)), INK_SOFT);
        fill(p, Rect::from_center_size(pan.center(), vec2(2.0, pan.height())), INK_SOFT);
        let x = pan.center().x + v * (pan.width() * 0.5 - 7.0);
        block(p, Rect::from_center_size(pos2(x, pan.center().y), vec2(14.0, 18.0)), color, 4.0, false);
        cut_top(&mut a, 6.0);

        let foot = cut_bottom(&mut a, 32.0);
        cut_bottom(&mut a, 4.0);
        let db = cut_bottom(&mut a, 18.0);
        cut_bottom(&mut a, 2.0);
        let half = foot.width() / 2.0;
        let mb = Rect::from_min_size(foot.min, vec2(half - 2.0, foot.height()));
        let sb = Rect::from_min_size(foot.min + vec2(half + 2.0, 0.0), vec2(half - 2.0, foot.height()));
        if button(ui, ("mm", id), mb, "M", if mute { HOT } else { CONCRETE_LO }, mute).on_hover_text("Mute").clicked() {
            self.p.channels[i].mute ^= true;
        }
        if button(ui, ("ms", id), sb, "S", if solo { SUN } else { CONCRETE_LO }, solo).on_hover_text("Hear only this").clicked() {
            self.p.channels[i].solo ^= true;
        }

        // Fader and meter share the rest.
        let mut lane = a;
        let met = cut_right(&mut lane, 16.0);
        cut_right(&mut lane, 6.0);
        let p = ui.painter();
        fill(p, met, PLATE_LO);
        meter(p, met.shrink(2.0), self.levels[id as usize]);
        let resp = ui.interact(lane, ui.scope_id().with(("fader", id)), Sense::click_and_drag());
        let hh = 26.0;
        let travel = lane.height() - hh;
        let s = &mut self.p.channels[i].strip;
        if resp.double_clicked() {
            s.vol = Strip::default().vol;
        } else if resp.dragged() {
            let k = if ui.input(|i| i.modifiers.shift) { 0.25 } else { 1.0 };
            s.vol = (s.vol - resp.drag_delta().y / travel * k).clamp(0.0, 1.0);
        }
        if resp.hovered() {
            ui.set_cursor_icon(CursorIcon::ResizeVertical);
        }
        let vol = s.vol;
        for k in 0..=10 {
            let y = lane.bottom() - hh * 0.5 - travel * k as f32 / 10.0;
            let w = if k % 5 == 0 { lane.width() } else { lane.width() * 0.5 };
            fill(p, Rect::from_center_size(pos2(lane.center().x, y), vec2(w, 2.0)), CONCRETE_LO);
        }
        fill(p, Rect::from_center_size(lane.center(), vec2(8.0, lane.height())), INK_SOFT);
        let y = lane.bottom() - hh * 0.5 - travel * vol;
        fill(p, Rect::from_min_max(pos2(lane.center().x - 4.0, y), pos2(lane.center().x + 4.0, lane.bottom())), color);
        let face = block(p, Rect::from_center_size(pos2(lane.center().x, y), vec2(lane.width(), hh)), color, 6.0, false);
        fill(p, Rect::from_center_size(face.center(), vec2(face.width() - 8.0, 2.0)), on(color));
        let gain = crate::fx::fader_gain(vol);
        let text = if gain < 1e-4 { "Silent".into() } else { format!("{:+.1} dB", 20.0 * gain.log10()) };
        label(p, db, &text, 12.0, INK_SOFT, Align2::CENTER_CENTER);
    }
}
