//! The keyboard along the bottom of the window.

use super::*;

/// Computer keys in pitch order, with the letter printed on the key.
pub(super) const TYPING: [(Key, &str); 29] = [
    (Key::Z, "Z"), (Key::S, "S"), (Key::X, "X"), (Key::D, "D"), (Key::C, "C"), (Key::V, "V"), (Key::G, "G"), (Key::B, "B"),
    (Key::H, "H"), (Key::N, "N"), (Key::J, "J"), (Key::M, "M"), (Key::Q, "Q"), (Key::Num2, "2"), (Key::W, "W"), (Key::Num3, "3"),
    (Key::E, "E"), (Key::R, "R"), (Key::Num5, "5"), (Key::T, "T"), (Key::Num6, "6"), (Key::Y, "Y"), (Key::Num7, "7"), (Key::U, "U"),
    (Key::I, "I"), (Key::Num9, "9"), (Key::O, "O"), (Key::Num0, "0"), (Key::P, "P"),
];

pub(super) fn is_black(p: i32) -> bool {
    matches!(p.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

impl App {
    pub(super) fn piano(&mut self, ui: &mut Ui, mut r: Rect) {
        let mut side = cut_left(&mut r, 150.0);
        cut_left(&mut r, 8.0);
        let Some(c) = self.p.channel(self.ch) else {
            label(ui.painter(), side.union(r), "Add a sound to play it here.", 15.0, INK_SOFT, Align2::CENTER_CENTER);
            return;
        };
        let (name, color) = (c.name.clone(), brick(c.color));
        let b = cut_top(&mut side, 46.0);
        let who = button(ui, "who", b, &name, color, false).on_hover_text("Change this sound");
        if who.clicked() {
            self.tab = Tab::Sound;
        }
        self.channel_menu(&who, self.ch);
        cut_top(&mut side, 6.0);
        if icon_button(ui, "octdn", cut_left(&mut side, 40.0), Icon::Down, CONCRETE_HI, false, "Lower octave (Page Down)").clicked() {
            self.release_keys();
            self.octave = (self.octave - 1).max(1);
        }
        if icon_button(ui, "octup", cut_right(&mut side, 40.0), Icon::Up, CONCRETE_HI, false, "Higher octave (Page Up)").clicked() {
            self.release_keys();
            self.octave = (self.octave + 1).min(7);
        }
        label(ui.painter(), side, &note_name((self.octave * 12 + 12) as u8), 15.0, INK, Align2::CENTER_CENTER);

        // White keys keep a comfortable width; wider windows get more of them.
        let base = self.octave * 12 + 12;
        let n = (r.width() / 44.0).floor().clamp(14.0, 40.0) as i32;
        let extra = ((n - 17).max(0) / 2 + 6) / 7;
        let mut start = base - extra * 12;
        start = start.max(12);
        let w = r.width() / n as f32;
        let mut whites = vec![];
        let mut p = start;
        while whites.len() < n as usize {
            if !is_black(p) {
                whites.push(p);
            }
            p += 1;
        }
        let white = |i: usize| Rect::from_min_size(pos2(r.left() + i as f32 * w, r.top()), vec2(w - 3.0, r.height()));
        let black = |i: usize| Rect::from_min_size(pos2(r.left() + (i + 1) as f32 * w - w * 0.3 - 1.5, r.top() - 1.0), vec2(w * 0.6, r.height() * 0.6));

        let resp = ui.interact(r, ui.scope_id().with("piano"), Sense::click_and_drag());
        let hit = |q: Pos2| {
            for (i, &p) in whites.iter().enumerate() {
                if is_black(p + 1) && black(i).contains(q) {
                    return Some((p + 1, (q.y - r.top()) / (r.height() * 0.6)));
                }
            }
            whites.iter().enumerate().find(|(i, _)| white(*i).expand2(vec2(1.5, 0.0)).contains(q)).map(|(_, &p)| (p, (q.y - r.top()) / r.height()))
        };
        let over = ui.input(|i| i.pointer.latest_pos()).filter(|_| resp.is_pointer_button_down_on()).and_then(hit).filter(|h| h.0 < 128);
        let want = over.map(|h| h.0 as u8);
        if want != self.mouse_key {
            if let Some(k) = self.mouse_key.take() {
                self.key_up(k);
            }
            if let Some((k, y)) = over {
                // Lower on the key plays louder.
                self.key_down(k as u8, 0.45 + 0.5 * y.clamp(0.0, 1.0));
                self.mouse_key = Some(k as u8);
            }
        }

        let paint = ui.painter();
        let letter = |p: i32| TYPING.get((p - base) as usize).filter(|_| p >= base).map(|t| t.1);
        for (i, &p) in whites.iter().enumerate() {
            if p > 127 {
                break;
            }
            let on_ = self.held.contains_key(&(p as u8));
            let face = block(paint, white(i), if on_ { color } else { CHALK }, 7.0, on_);
            if self.p.scale > 0 && self.p.in_scale(p as u8) {
                fill(paint, Rect::from_min_size(pos2(face.left(), face.bottom() - 5.0), vec2(face.width(), 5.0)), mix(color, CHALK, 0.35));
            }
            let low = Rect::from_min_max(pos2(face.left(), face.bottom() - 40.0), pos2(face.right(), face.bottom() - 6.0));
            if let Some(l) = letter(p) {
                label(paint, low, l, 13.0, INK_SOFT, Align2::CENTER_TOP);
            }
            if p % 12 == 0 {
                label(paint, low, &note_name(p as u8), 12.0, INK, Align2::CENTER_BOTTOM);
            }
        }
        for (i, &p) in whites.iter().enumerate() {
            if !is_black(p + 1) || p + 1 > 127 || i + 1 == whites.len() {
                continue;
            }
            let on_ = self.held.contains_key(&(p as u8 + 1));
            let face = block(paint, black(i), if on_ { color } else { INK }, 7.0, on_);
            if let Some(l) = letter(p + 1) {
                label(paint, face.shrink2(vec2(0.0, 5.0)), l, 12.0, CHALK_SOFT, Align2::CENTER_BOTTOM);
            }
        }
    }
}
