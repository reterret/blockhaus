//! Opens the app, visits a list of scenes and writes a picture of each:
//! `cargo run --release --example shots -- out [width height]`.

use blockhaus::ui::{App, Tab};
use eframe::egui::*;
use std::sync::Arc;

/// Name, view, whether the song plays, and where to click first (negative x means right-click).
const SCENES: [(&str, Tab, bool, &[(f32, f32)]); 14] = [
    ("song", Tab::Song, true, &[]),
    ("mixer", Tab::Mixer, true, &[(609.0, 146.0)]),
    ("sound", Tab::Sound, true, &[(98.0, 392.0), (240.0, 406.0)]),
    ("notes", Tab::Notes, false, &[(816.0, 88.0), (98.0, 356.0)]),
    ("arp", Tab::Notes, false, &[(919.0, 88.0), (98.0, 392.0)]),
    ("beats", Tab::Beats, false, &[(509.0, 88.0), (698.0, 24.0), (500.0, 34.0)]),
    ("groove", Tab::Beats, false, &[(210.0, 141.0)]),
    ("channel", Tab::Beats, false, &[(5.0, 500.0), (-160.0, 277.0)]),
    ("add", Tab::Beats, false, &[(82.0, 141.0), (W * 0.5, 320.0)]),
    ("start", Tab::Song, false, &[]),
    ("starter", Tab::Song, false, &[(W * 0.5 - 100.0, H * 0.5 + 60.0)]),
    ("ideas", Tab::Notes, false, &[(250.0, 143.0)]),
    ("help", Tab::Notes, false, &[]),
    ("empty", Tab::Song, false, &[]),
];
/// Stand-ins for the window size in click positions.
const W: f32 = 100_000.0;
const H: f32 = 100_000.0;
const HOLD: usize = 36;

struct Shots {
    app: App,
    dir: String,
    frame: usize,
}

impl eframe::App for Shots {
    fn raw_input_hook(&mut self, _: &Context, raw: &mut RawInput) {
        let Some((name, _, _, clicks)) = SCENES.get(self.frame / HOLD) else { return };
        if *name == "help" && self.frame % HOLD == 2 {
            raw.events.push(Event::Key { key: Key::F1, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
        }
        // Close whatever this scene opened. "ideas" leaves its menu for "help" to replace.
        if *name != "ideas" && self.frame % HOLD == HOLD - 3 {
            raw.events.push(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
        }
        raw.focused = true;
        raw.events.retain(|e| !matches!(e, Event::PointerMoved(_) | Event::PointerGone | Event::PointerButton { .. }));
        let at = self.frame % HOLD;
        if let Some(&(x, y)) = clicks.get(at / 5) {
            let button = if x < 0.0 { PointerButton::Secondary } else { PointerButton::Primary };
            let size = raw.screen_rect.map_or(vec2(1440.0, 900.0), |r| r.size());
            let place = |v: f32, full: f32| if v > 20_000.0 { full * 0.5 + v - 50_000.0 } else { v };
            let pos = pos2(place(x.abs(), size.x), place(y, size.y));
            let ev = |pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
            match at % 5 {
                0 => raw.events.push(Event::PointerMoved(pos)),
                1 => raw.events.push(ev(true)),
                2 => raw.events.push(ev(false)),
                _ => {}
            }
        }
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let Some((name, tab, play, _)) = SCENES.get(self.frame / HOLD) else { std::process::exit(0) };
        let at = self.frame % HOLD;
        if at == 0 {
            self.app.tab = *tab;
            match *name {
                "start" | "starter" => self.app.welcome(),
                "empty" => self.app.p.clips.clear(),
                _ => {}
            }
            if *play && self.frame == 0 {
                self.app.play_from(blockhaus::model::BAR * 17);
            }
        }
        self.app.draw(ui);
        if at == HOLD - 8 {
            let path = format!("{}/{name}.ppm", self.dir);
            ui.ctx().send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |img: Arc<ColorImage>| {
                let mut out = format!("P6 {} {} 255\n", img.resolution()[0], img.resolution()[1]).into_bytes();
                out.extend(img.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]));
                let _ = std::fs::write(path, out);
            })));
        }
        self.frame += 1;
        ui.ctx().request_repaint();
    }
}

fn main() -> eframe::Result {
    let a: Vec<String> = std::env::args().collect();
    let dir = a.get(1).cloned().unwrap_or_else(|| "shots".into());
    std::fs::create_dir_all(&dir).unwrap();
    let num = |i: usize, d: f32| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_inner_size([num(2, 1440.0), num(3, 900.0)]),
        ..Default::default()
    };
    eframe::run_native(
        "Blockhaus shots",
        options,
        Box::new(move |cc| {
            let mut song = blockhaus::groove::demo();
            // Keep it quiet: this runs unattended.
            song.master.vol = 0.12;
            Ok(Box::new(Shots { app: App::new(&cc.egui_ctx, song, true), dir, frame: 0 }))
        }),
    )
}
