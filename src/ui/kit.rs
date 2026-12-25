//! The look: solid toy blocks on concrete, studded baseplates and a chunky pixel face for signage.

use crate::dsp::lerp;
use crate::inst::ParamDef;
use crate::inst::Scale as PScale;
use eframe::egui::{self, *};

pub const CONCRETE: Color32 = Color32::from_rgb(0xB9, 0xBF, 0xCC);
pub const CONCRETE_HI: Color32 = Color32::from_rgb(0xDC, 0xE0, 0xE9);
pub const CONCRETE_LO: Color32 = Color32::from_rgb(0x9A, 0xA1, 0xB2);
pub const INK: Color32 = Color32::from_rgb(0x1D, 0x1F, 0x33);
pub const INK_SOFT: Color32 = Color32::from_rgb(0x4C, 0x51, 0x6B);
pub const PLATE: Color32 = Color32::from_rgb(0x2B, 0x2F, 0x4E);
pub const PLATE_HI: Color32 = Color32::from_rgb(0x37, 0x3C, 0x61);
pub const PLATE_LO: Color32 = Color32::from_rgb(0x20, 0x23, 0x3D);
pub const CHALK: Color32 = Color32::from_rgb(0xF2, 0xF4, 0xFA);
pub const CHALK_SOFT: Color32 = Color32::from_rgb(0xA9, 0xB0, 0xCE);
pub const GO: Color32 = Color32::from_rgb(0x43, 0xB0, 0x49);
pub const HOT: Color32 = Color32::from_rgb(0xE2, 0x45, 0x3C);
pub const SUN: Color32 = Color32::from_rgb(0xF6, 0xC1, 0x2F);

/// Brick colours; index matches `presets::Cat`.
pub const BRICKS: [Color32; 8] = [
    HOT,
    Color32::from_rgb(0xF0, 0x82, 0x2C),
    SUN,
    Color32::from_rgb(0x52, 0xB0, 0x4B),
    Color32::from_rgb(0x1C, 0xA9, 0xA3),
    Color32::from_rgb(0x34, 0x86, 0xE4),
    Color32::from_rgb(0x91, 0x62, 0xDC),
    Color32::from_rgb(0xE9, 0x6B, 0xAA),
];

pub fn brick(i: u8) -> Color32 {
    BRICKS[i as usize % BRICKS.len()]
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| lerp(x as f32, y as f32, t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
pub fn shade(c: Color32, t: f32) -> Color32 {
    mix(c, Color32::from_rgb(10, 8, 40), t)
}
pub fn tint(c: Color32, t: f32) -> Color32 {
    mix(c, Color32::WHITE, t)
}
/// Text colour that stays readable on a block.
pub fn on(c: Color32) -> Color32 {
    let l = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    if l > 138.0 { INK } else { Color32::WHITE }
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn setup(ctx: &Context) {
    // Bahnschrift is a sturdy square-shouldered face that ships with Windows.
    let faces = [
        "C:\\Windows\\Fonts\\bahnschrift.ttf",
        "/System/Library/Fonts/Supplemental/DIN Alternate Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
    ];
    if let Some(data) = faces.iter().find_map(|p| std::fs::read(p).ok()) {
        let mut fonts = FontDefinitions::default();
        let mut face = FontData::from_owned(data);
        face.tweak.y_offset_factor = 0.14;
        face.tweak.coords = epaint::text::VariationCoords::new([(b"wght", 640.0f32)]);
        fonts.font_data.insert("block".into(), std::sync::Arc::new(face));
        for fam in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(fam).or_default().insert(0, "block".into());
        }
        ctx.set_fonts(fonts);
    }
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|s| {
        s.interaction.selectable_labels = false;
        s.interaction.tooltip_delay = 0.45;
        for (_, f) in s.text_styles.iter_mut() {
            f.size = 14.0;
        }
        // Blocks snap; they don't fade.
        s.animation_time = 0.0;
        s.spacing.button_padding = vec2(10.0, 6.0);
        s.spacing.item_spacing = vec2(6.0, 4.0);
        let v = &mut s.visuals;
        *v = Visuals::light();
        v.window_corner_radius = CornerRadius::ZERO;
        v.menu_corner_radius = CornerRadius::ZERO;
        let hard = Shadow { offset: [0, 6], blur: 0, spread: 0, color: Color32::from_rgba_unmultiplied(16, 17, 34, 130) };
        v.window_shadow = hard;
        v.popup_shadow = hard;
        v.window_fill = CONCRETE_HI;
        v.panel_fill = CONCRETE;
        v.window_stroke = Stroke::new(3.0, INK);
        v.selection.bg_fill = SUN;
        v.selection.stroke = Stroke::new(1.0, INK);
        v.extreme_bg_color = Color32::WHITE;
        v.override_text_color = Some(INK);
        for (w, fill) in [
            (&mut v.widgets.noninteractive, CONCRETE_HI),
            (&mut v.widgets.inactive, CONCRETE),
            (&mut v.widgets.hovered, SUN),
            (&mut v.widgets.active, SUN),
            (&mut v.widgets.open, SUN),
        ] {
            w.corner_radius = CornerRadius::ZERO;
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::NONE;
            w.fg_stroke = Stroke::new(1.5, INK);
            w.expansion = 0.0;
        }
    });
}

pub fn fill(p: &Painter, r: Rect, c: Color32) {
    p.rect_filled(r, CornerRadius::ZERO, c);
}

pub fn frame(p: &Painter, r: Rect, w: f32, c: Color32) {
    p.rect_stroke(r, CornerRadius::ZERO, Stroke::new(w, c), StrokeKind::Inside);
}

/// A solid block seen slightly from above: lit top edge, front face, dark underside.
/// Returns the face, which is where labels go.
pub fn block(p: &Painter, r: Rect, c: Color32, depth: f32, down: bool) -> Rect {
    let sink = if down { (depth - 1.0).max(0.0) } else { 0.0 };
    let face = Rect::from_min_max(pos2(r.left(), r.top() + sink), pos2(r.right(), r.bottom() - depth + sink));
    fill(p, Rect::from_min_max(pos2(r.left(), face.bottom()), r.max), shade(c, 0.42));
    fill(p, face, c);
    let lip = (depth * 0.6).clamp(1.0, 3.0);
    fill(p, Rect::from_min_size(face.min, vec2(face.width(), lip)), tint(c, 0.32));
    face
}

/// Studs along the top of a brick, `pitch` apart.
pub fn studs(p: &Painter, r: Rect, c: Color32, pitch: f32, h: f32) {
    let w = (pitch * 0.5).min(14.0);
    let n = ((r.width() / pitch).floor() as i32).clamp(1, 400);
    let clip = p.clip_rect();
    for i in 0..n {
        let x = r.left() + (i as f32 + 0.5) * r.width() / n as f32 - w * 0.5;
        if x > clip.right() || x + w < clip.left() {
            continue;
        }
        let s = Rect::from_min_size(pos2(x, r.top() - h), vec2(w, h));
        fill(p, s, shade(c, 0.12));
        fill(p, Rect::from_min_size(s.min, vec2(w, 1.5)), tint(c, 0.38));
    }
}

pub fn label(p: &Painter, r: Rect, text: &str, size: f32, c: Color32, align: Align2) {
    let g = p.layout_no_wrap(text.to_string(), font(size), c);
    let g = if g.size().x > r.width() && r.width() > 4.0 {
        // Tight spots get smaller letters first, then an ellipsis.
        let size = (size * r.width() / g.size().x * 0.99).max((size * 0.78).max(11.0).min(size));
        let mut job = text::LayoutJob::single_section(text.to_string(), TextFormat::simple(font(size), c));
        job.wrap = text::TextWrapping::truncate_at_width(r.width());
        p.layout_job(job)
    } else {
        g
    };
    let at = align.align_size_within_rect(g.size(), r);
    p.galley(at.min, g, c);
}

/// Right-aligned help text that sheds sentences from the end when space is short.
pub fn hint_line(p: &Painter, r: Rect, text: &str) {
    let mut t = text;
    while !t.is_empty() {
        let g = p.layout_no_wrap(t.to_string(), font(13.0), CHALK_SOFT);
        if g.size().x <= r.width() {
            p.galley(Align2::RIGHT_CENTER.align_size_within_rect(g.size(), r).min, g, CHALK_SOFT);
            return;
        }
        t = t.trim_end_matches('.').rfind(". ").map_or("", |i| &t[..=i]);
    }
}

/// Block button. `lit` blocks sit pressed in.
pub fn button(ui: &Ui, key: impl std::hash::Hash + std::fmt::Debug, r: Rect, text: &str, c: Color32, lit: bool) -> Response {
    let (resp, face) = key_block(ui, key, r, c, lit);
    let size = (r.height() * 0.42).clamp(11.0, 15.0);
    label(ui.painter(), face.shrink2(vec2(5.0, 0.0)), text, size, on(c), Align2::CENTER_CENTER);
    resp
}

/// An empty clickable block; returns its face for custom artwork.
pub fn key_block(ui: &Ui, key: impl std::hash::Hash + std::fmt::Debug, r: Rect, c: Color32, lit: bool) -> (Response, Rect) {
    let resp = ui.interact(r, ui.scope_id().with(key), Sense::click());
    let c = if resp.hovered() && !lit { tint(c, 0.14) } else { c };
    let face = block(ui.painter(), r, c, 4.0, lit || resp.is_pointer_button_down_on());
    if resp.has_focus() {
        frame(ui.painter(), r.expand(2.0), 2.0, INK);
    }
    (resp, face)
}

#[derive(Clone, Copy)]
pub enum Icon {
    Play,
    Stop,
    Record,
    Metronome,
    Undo,
    Redo,
    Plus,
    Minus,
    Eraser,
    Help,
    Trash,
    Pencil,
    Keys,
    Up,
    Down,
    Copy,
    Loop,
}

/// Icons are 9x9 pixel art, so they share the block grid.
pub fn icon(p: &Painter, r: Rect, i: Icon, c: Color32) {
    let art: [&str; 9] = match i {
        Icon::Play => [".##......", ".####....", ".#####...", ".#######.", ".########", ".#######.", ".#####...", ".####....", ".##......"],
        Icon::Stop => [".........", ".#######.", ".#######.", ".#######.", ".#######.", ".#######.", ".#######.", ".#######.", "........."],
        Icon::Record => ["..#####..", ".#######.", "#########", "#########", "#########", "#########", "#########", ".#######.", "..#####.."],
        Icon::Metronome => ["...###...", "...#.#..#", "..##.#.#.", "..#..##..", "..#..##..", ".##.#.##.", ".#######.", "#########", "#########"],
        Icon::Undo => ["...#.....", "..##.....", ".#######.", "########.", ".##...###", "..#....##", ".......##", "..######.", "..#####.."],
        Icon::Redo => [".....#...", ".....##..", ".#######.", ".########", "###...##.", "##....#..", "##.......", ".######..", "..#####.."],
        Icon::Plus => ["...###...", "...###...", "...###...", "#########", "#########", "#########", "...###...", "...###...", "...###..."],
        Icon::Minus => [".........", ".........", ".........", "#########", "#########", "#########", ".........", ".........", "........."],
        Icon::Eraser => [".....##..", "....####.", "...######", "..#.####.", ".#...##..", "#.....#..", "##...#...", ".##.#....", "..###...."],
        Icon::Help => ["..#####..", ".##...##.", ".##...##.", ".....##..", "....##...", "....##...", ".........", "....##...", "....##..."],
        Icon::Trash => ["...###...", "#########", ".........", ".#######.", ".#.#.#.#.", ".#.#.#.#.", ".#.#.#.#.", ".#.#.#.#.", ".#######."],
        Icon::Pencil => ["......##.", ".....####", "....####.", "...####..", "..####...", ".####....", "####.....", "###......", "#........"],
        Icon::Keys => ["#########", "#.##.##.#", "#.##.##.#", "#.##.##.#", "#.##.##.#", "#..#..#.#", "#..#..#.#", "#..#..#.#", "#########"],
        Icon::Up => [".........", "....#....", "...###...", "..#####..", ".#######.", "#########", ".........", ".........", "........."],
        Icon::Down => [".........", ".........", ".........", "#########", ".#######.", "..#####..", "...###...", "....#....", "........."],
        Icon::Copy => ["######...", "#....#...", "#..######", "#..######", "#..######", "####.####", "...######", "...######", "...######"],
        Icon::Loop => ["......#..", "......##.", ".########", "##....##.", "#.....#.#", "#.#.....#", ".##....##", "########.", ".##......"],
    };
    let px = (r.width().min(r.height()) / 9.0 * 2.0).floor() / 2.0;
    let o = (r.center() - Vec2::splat(px * 4.5)).round();
    for (y, row) in art.iter().enumerate() {
        runs(p, o + vec2(0.0, y as f32 * px), row.bytes().map(|b| b == b'#'), px, c);
    }
}

pub fn icon_button(ui: &Ui, key: impl std::hash::Hash + std::fmt::Debug, r: Rect, i: Icon, c: Color32, lit: bool, tip: &str) -> Response {
    let (resp, face) = key_block(ui, key, r, c, lit);
    icon(ui.painter(), Rect::from_center_size(face.center(), Vec2::splat(face.height().min(face.width()) * 0.62)), i, on(c));
    resp.on_hover_text(tip)
}

/// Draws one row of pixels, merging neighbours into single rectangles.
fn runs(p: &Painter, at: Pos2, row: impl Iterator<Item = bool>, px: f32, c: Color32) {
    let mut start = None;
    for (x, bit) in row.chain([false]).enumerate() {
        match (bit, start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                fill(p, Rect::from_min_size(at + vec2(s as f32 * px, 0.0), vec2((x - s) as f32 * px, px)), c);
                start = None;
            }
            _ => {}
        }
    }
}

fn glyph(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [15, 16, 16, 16, 16, 16, 15],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [15, 16, 16, 19, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [31, 4, 4, 4, 4, 4, 31],
        'J' => [7, 1, 1, 1, 1, 17, 14],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 21, 19, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [30, 1, 1, 14, 16, 16, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [17, 17, 17, 31, 1, 1, 1],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 1, 2, 4, 4, 4],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        '.' => [0, 0, 0, 0, 0, 0, 16],
        ':' => [0, 16, 0, 0, 0, 16, 0],
        '-' => [0, 0, 0, 14, 0, 0, 0],
        '#' => [10, 31, 10, 10, 10, 31, 10],
        _ => [0; 7],
    }
}

/// Pixel lettering for the logo and the counters. `at` is the top-left corner.
pub fn pixels(p: &Painter, at: Pos2, text: &str, px: f32, c: Color32) -> f32 {
    let mut x = at.x;
    for ch in text.chars() {
        for (y, row) in glyph(ch).into_iter().enumerate() {
            runs(p, pos2(x, at.y + y as f32 * px), (0..5).map(|b| row >> (4 - b) & 1 == 1), px, c);
        }
        x += px * if ch == '.' || ch == ':' { 2.0 } else { 6.0 };
    }
    x - at.x - px
}

/// Tower control: a stack of bricks you drag up and down. The whole parameter reads at a glance.
pub fn tower(ui: &Ui, key: impl std::hash::Hash + std::fmt::Debug, r: Rect, d: &ParamDef, v: &mut f32, c: Color32) -> bool {
    let id = ui.scope_id().with(key);
    let title = Rect::from_min_size(r.min, vec2(r.width(), 16.0));
    let value = Rect::from_min_max(pos2(r.left(), r.bottom() - 16.0), r.max);
    let body = Rect::from_min_max(pos2(r.left(), title.bottom() + 1.0), pos2(r.right(), value.top() - 1.0));
    let resp = ui.interact(body, id, Sense::click_and_drag());
    let before = *v;
    // Drags accumulate in unfolded space so stepped parameters still move smoothly.
    if resp.drag_started() {
        ui.data_mut(|m| m.insert_temp(id, d.to_unit(*v)));
    }
    if resp.dragged() {
        let mut u: f32 = ui.data(|m| m.get_temp(id)).unwrap_or_else(|| d.to_unit(*v));
        let fine = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
        u = (u - resp.drag_delta().y / 150.0 * fine).clamp(0.0, 1.0);
        ui.data_mut(|m| m.insert_temp(id, u));
        *v = d.from_unit(u);
    } else if resp.double_clicked() {
        *v = d.def;
    } else if resp.clicked()
        && let PScale::Pick(names) = d.scale
    {
        *v = (*v + 1.0) % names.len() as f32;
    }
    if resp.hovered() {
        ui.set_cursor_icon(CursorIcon::ResizeVertical);
    }
    let p = ui.painter();
    label(p, title, d.name, 11.5, INK, Align2::CENTER_CENTER);
    fill(p, body, INK_SOFT);
    let inner = body.shrink(2.0);
    fill(p, inner, PLATE_LO);
    let live = resp.hovered() || resp.dragged();
    let c = if live { tint(c, 0.15) } else { c };
    if let PScale::Pick(names) = d.scale {
        // One brick per choice, the current one is lit.
        let n = names.len() as f32;
        let h = inner.height() / n;
        for i in 0..names.len() {
            let b = Rect::from_min_size(pos2(inner.left(), inner.bottom() - (i + 1) as f32 * h), vec2(inner.width(), h)).shrink(1.0);
            let lit = *v as usize == i;
            if lit {
                block(p, b, c, 2.0f32.min(h * 0.3), false);
            } else {
                fill(p, b, PLATE_HI);
            }
        }
    } else {
        const N: usize = 9;
        let h = inner.height() / N as f32;
        let u = d.to_unit(*v);
        let zero = if d.min < 0.0 { d.to_unit(0.0) } else { 0.0 };
        let (lo, hi) = (u.min(zero), u.max(zero));
        for i in 0..N {
            let (a, b) = (i as f32 / N as f32, (i + 1) as f32 / N as f32);
            let cell = Rect::from_min_max(
                pos2(inner.left() + 1.0, inner.bottom() - (i + 1) as f32 * h + 1.0),
                pos2(inner.right() - 1.0, inner.bottom() - i as f32 * h),
            );
            fill(p, cell, PLATE_HI);
            let (fa, fb) = ((lo.max(a) - a) * N as f32, (hi.min(b) - a) * N as f32);
            if fb > fa + 0.01 {
                let part = Rect::from_min_max(
                    pos2(cell.left(), cell.bottom() - cell.height() * fb),
                    pos2(cell.right(), cell.bottom() - cell.height() * fa),
                );
                fill(p, part, c);
                fill(p, Rect::from_min_size(part.min, vec2(part.width(), 1.5)), tint(c, 0.4));
            }
        }
        if d.min < 0.0 {
            let y = inner.bottom() - inner.height() * zero;
            fill(p, Rect::from_min_max(pos2(inner.left(), y - 0.75), pos2(inner.right(), y + 0.75)), CHALK);
        }
    }
    label(p, value, &d.show(*v), 11.5, INK_SOFT, Align2::CENTER_CENTER);
    const HOW: &str = "Drag up or down. Hold Shift for fine control. Double-click to reset.";
    match super::help::tip(d.name) {
        "" => resp.on_hover_text(HOW),
        what => resp.on_hover_text(format!("{what}\n{HOW}")),
    };
    *v != before
}

/// Peak level as a stack of lights, 0..1 on a dB scale.
pub fn meter(p: &Painter, r: Rect, level: f32) {
    let u = ((20.0 * level.max(1e-5).log10() + 54.0) / 54.0).clamp(0.0, 1.0);
    let n = (r.height() / 7.0).floor().max(4.0) as usize;
    let h = r.height() / n as f32;
    for i in 0..n {
        let at = (i as f32 + 0.5) / n as f32;
        let c = if at > 0.92 { HOT } else if at > 0.76 { SUN } else { GO };
        let cell = Rect::from_min_size(pos2(r.left(), r.bottom() - (i + 1) as f32 * h + 1.0), vec2(r.width(), h - 1.5));
        fill(p, cell, if at < u { c } else { PLATE_HI });
    }
}

/// Small title inside a popup menu.
pub fn heading(ui: &mut Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    label(ui.painter(), r.shrink2(vec2(8.0, 0.0)), text, 12.5, INK_SOFT, Align2::LEFT_CENTER);
}

/// Popup menu row.
pub fn row(ui: &mut Ui, text: &str) -> bool {
    row_colored(ui, text, None)
}

pub fn row_colored(ui: &mut Ui, text: &str, swatch: Option<Color32>) -> bool {
    let w = ui.available_width().max(170.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
    if resp.hovered() || resp.has_focus() {
        fill(ui.painter(), r, SUN);
    }
    let mut x = r.left() + 8.0;
    if let Some(c) = swatch {
        block(ui.painter(), Rect::from_min_size(pos2(x, r.center().y - 8.0), vec2(16.0, 16.0)), c, 3.0, false);
        x += 24.0;
    }
    label(ui.painter(), Rect::from_min_max(pos2(x, r.top()), pos2(r.right() - 6.0, r.bottom())), text, 14.0, INK, Align2::LEFT_CENTER);
    let hit = resp.clicked();
    if hit {
        ui.close();
    }
    hit
}

pub fn menu(resp: &Response, content: impl FnOnce(&mut Ui)) {
    Popup::menu(resp).gap(4.0).show(|ui| {
        ui.set_width(204.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        content(ui)
    });
}

pub fn context(resp: &Response, content: impl FnOnce(&mut Ui)) {
    Popup::context_menu(resp).show(|ui| {
        ui.set_width(204.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        content(ui)
    });
}

/// Splits a strip off the left of `r`.
pub fn cut_left(r: &mut Rect, w: f32) -> Rect {
    let c = Rect::from_min_max(r.min, pos2((r.left() + w).min(r.right()), r.bottom()));
    r.min.x = c.right();
    c
}
pub fn cut_right(r: &mut Rect, w: f32) -> Rect {
    let c = Rect::from_min_max(pos2((r.right() - w).max(r.left()), r.top()), r.max);
    r.max.x = c.left();
    c
}
pub fn cut_top(r: &mut Rect, h: f32) -> Rect {
    let c = Rect::from_min_max(r.min, pos2(r.right(), (r.top() + h).min(r.bottom())));
    r.min.y = c.bottom();
    c
}
pub fn cut_bottom(r: &mut Rect, h: f32) -> Rect {
    let c = Rect::from_min_max(pos2(r.left(), (r.bottom() - h).max(r.top())), r.max);
    r.max.y = c.top();
    c
}

/// A window over everything else, with room around its contents.
pub fn modal(ctx: &Context, name: &str) -> Modal {
    Modal::new(Id::unique(name)).frame(Frame::popup(&ctx.global_style()).inner_margin(14.0))
}
