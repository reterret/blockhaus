//! The sound library, used by the Sound view and the "Add a sound" window.

use super::*;
use crate::inst::Engine;
use crate::presets::{Cat, PRESETS, Preset};

pub(super) struct View {
    pub cat: Cat,
    y: f32,
    /// Sound whose place in the library was last shown.
    pub shown: Option<u8>,
    /// Sound picked, but not yet added, in the "Add a sound" window.
    picked: Option<&'static str>,
}

impl Default for View {
    fn default() -> Self {
        View { cat: Cat::Drums, y: 0.0, shown: None, picked: None }
    }
}

const ROW: f32 = 32.0;

pub(super) enum Pick {
    Use(&'static Preset),
    Hear(&'static Preset),
}

impl App {
    /// Turns the library to the page a sound is on.
    pub(super) fn show_in_library(&mut self, name: &str) {
        let p = crate::presets::find(name);
        self.lib.cat = p.cat;
        let at = PRESETS.iter().filter(|x| x.cat == p.cat).position(|x| x.name == p.name).unwrap_or(0);
        // A few rows down, so it's clear there is more above.
        self.lib.y = (at as f32 - 8.0).max(0.0) * ROW;
    }

    /// Category bricks on the left, sounds on the right. `now` marks the sound in use. With
    /// `adding`, a click plays a sound and a second step adds it; otherwise a click uses it.
    pub(super) fn library(&mut self, ui: &mut Ui, r: Rect, now: Option<&str>, adding: bool) -> Option<Pick> {
        let mut r = r;
        let mut cats = cut_left(&mut r, 104.0);
        cut_left(&mut r, 8.0);
        let h = (cats.height() / 8.0).min(44.0);
        for cat in Cat::ALL {
            let b = cut_top(&mut cats, h);
            let lit = self.lib.cat == cat;
            let c = brick(cat.color());
            let resp = button(ui, ("cat", cat.name()), Rect::from_min_max(b.min, b.max - vec2(0.0, 4.0)), cat.name(), if lit { c } else { mix(c, PLATE, 0.55) }, lit);
            if resp.clicked() {
                self.lib.cat = cat;
                self.lib.y = 0.0;
            }
        }
        fill(ui.painter(), r, PLATE_LO);
        let r = r.shrink(6.0);
        let list: Vec<&'static Preset> = PRESETS.iter().filter(|p| p.cat == self.lib.cat).collect();
        let rh = ROW;
        if ui.rect_contains_pointer(r) {
            self.lib.y -= ui.input(|i| i.smooth_scroll_delta().y);
        }
        let total = list.len() as f32 * rh;
        self.lib.y = self.lib.y.clamp(0.0, (total - r.height()).max(0.0));
        let outer = ui.clip_rect();
        ui.set_clip_rect(r.intersect(outer));
        let mut pick = None;
        for (i, p) in list.into_iter().enumerate() {
            let b = Rect::from_min_size(pos2(r.left(), r.top() + i as f32 * rh - self.lib.y), vec2(r.width() - 8.0, rh - 3.0));
            if b.bottom() < r.top() || b.top() > r.bottom() {
                continue;
            }
            let mut a = b;
            let lit = now == Some(p.name);
            let hear = cut_right(&mut a, if adding && lit { 76.0 } else { 32.0 });
            let c = brick(p.cat.color());
            let resp = ui.interact(a, ui.scope_id().with(("preset", p.name)), Sense::click());
            let bg = if lit { c } else if resp.hovered() { PLATE_HI } else { PLATE };
            fill(ui.painter(), a, bg);
            fill(ui.painter(), Rect::from_min_size(a.min, vec2(5.0, a.height())), c);
            label(ui.painter(), a.shrink2(vec2(14.0, 0.0)), p.name, 14.0, if lit { on(c) } else { CHALK }, Align2::LEFT_CENTER);
            if resp.clicked() {
                pick = Some(if adding && !resp.double_clicked() { Pick::Hear(p) } else { Pick::Use(p) });
            }
            if adding {
                fill(ui.painter(), hear, bg);
                if lit {
                    if button(ui, "use", hear.shrink(2.0), "Add", GO, false).clicked() {
                        pick = Some(Pick::Use(p));
                    }
                } else if p.engine != Engine::Sampler {
                    icon(ui.painter(), Rect::from_center_size(hear.center(), Vec2::splat(14.0)), Icon::Play, CHALK_SOFT);
                }
            } else if p.engine != Engine::Sampler {
                let resp = ui.interact(hear, ui.scope_id().with(("hear", p.name)), Sense::click()).on_hover_text("Listen first");
                fill(ui.painter(), hear, if resp.hovered() { SUN } else { bg });
                let ic = if resp.hovered() { INK } else if lit { on(c) } else { CHALK_SOFT };
                icon(ui.painter(), Rect::from_center_size(hear.center(), Vec2::splat(14.0)), Icon::Play, ic);
                if resp.clicked() {
                    pick = Some(Pick::Hear(p));
                }
            } else {
                fill(ui.painter(), hear, bg);
            }
        }
        if total > r.height() {
            let h = r.height() * r.height() / total;
            let y = r.top() + self.lib.y / total * r.height();
            fill(ui.painter(), Rect::from_min_size(pos2(r.right() - 5.0, y), vec2(5.0, h)), CHALK_SOFT);
        }
        ui.set_clip_rect(outer);
        pick
    }

    pub(super) fn hear(&mut self, p: &Preset) {
        self.send(Cmd::Preview(Arc::new(p.channel(0))));
        let slot = PREVIEW as u8;
        let root = if p.cat == Cat::Bass { 36 } else { 60 };
        match p.engine {
            Engine::Drum => self.blip(slot, 60, 0.3),
            Engine::Kit => self.blip(slot, 36, 0.3),
            _ if p.cat == Cat::Bass => self.blip(slot, root, 0.8),
            // A chord tells more about a sound than one note does.
            _ => {
                for k in [0, 4, 7] {
                    self.blip(slot, root + k, 1.1);
                }
            }
        }
    }

    pub(super) fn add_sound(&mut self, p: &Preset) {
        let Some(id) = self.p.free_id() else {
            self.say("All 32 sound slots are in use. Remove one first.");
            return;
        };
        self.p.channels.push(p.channel(id));
        self.select_channel(id);
        let kit = p.engine == Engine::Kit;
        if p.engine != Engine::Sampler {
            self.blip(id, if kit { 36 } else { self.p.channel(id).map_or(60, |c| c.root) }, 0.6);
        }
    }

    pub(super) fn add_modal(&mut self, ctx: &Context) {
        let m = modal(ctx, "add").show(ctx, |ui| {
            let size = vec2(560.0, 470.0);
            ui.set_width(size.x);
            let (mut r, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut head = cut_top(&mut r, 40.0);
            let close = button(ui, "close", cut_right(&mut head, 84.0).shrink2(vec2(0.0, 3.0)), "Close", CONCRETE, false).clicked();
            label(ui.painter(), cut_left(&mut head, 130.0), "Add a sound", 19.0, INK, Align2::LEFT_CENTER);
            label(ui.painter(), head, "Click one to hear it, then press Add.", 14.0, INK_SOFT, Align2::LEFT_CENTER);
            cut_top(&mut r, 6.0);
            fill(ui.painter(), r, PLATE);
            let picked = self.lib.picked;
            let mut pick = self.library(ui, r.shrink(10.0), picked, true);
            if pick.is_none() && ui.input(|i| i.key_pressed(Key::Enter)) {
                pick = picked.map(|n| Pick::Use(crate::presets::find(n)));
            }
            (pick, close)
        });
        let shut = m.should_close();
        let (pick, close) = m.inner;
        match pick {
            Some(Pick::Hear(p)) => {
                self.lib.picked = Some(p.name);
                if p.engine != Engine::Sampler {
                    self.hear(p);
                }
            }
            Some(Pick::Use(p)) => {
                self.lib.picked = None;
                self.add_sound(p);
                self.adding = false;
                if p.engine == Engine::Sampler {
                    self.tab = Tab::Sound;
                }
            }
            None if close || shut => {
                self.lib.picked = None;
                self.adding = false;
            }
            None => {}
        }
    }
}
