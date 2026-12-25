#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use blockhaus::engine::Source;
use blockhaus::ui::App;
use blockhaus::{groove, io};
use eframe::egui;
use std::sync::{Arc, atomic::AtomicU32};

/// Three stacked bricks.
fn app_icon() -> egui::IconData {
    let mut rgba = vec![0u8; 64 * 64 * 4];
    let mut rect = |x0: usize, y0: usize, x1: usize, y1: usize, c: [u8; 3]| {
        for y in y0..y1 {
            for x in x0..x1 {
                rgba[(y * 64 + x) * 4..][..4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    };
    for (x, y, w, c) in [(18, 8, 28, [246, 193, 47]), (6, 26, 28, [226, 69, 60]), (36, 26, 24, [52, 134, 228]), (6, 44, 54, [67, 176, 73])] {
        rect(x, y, x + w, y + 16, c.map(|v: u8| (v as f32 * 0.62) as u8));
        rect(x, y, x + w, y + 11, c);
        for s in 0..w / 14 {
            rect(x + 4 + s * 14, y - 3, x + 11 + s * 14, y, c);
        }
    }
    egui::IconData { rgba, width: 64, height: 64 }
}

fn main() -> eframe::Result {
    let a: Vec<String> = std::env::args().collect();
    if a.len() >= 3 && a[1] == "--render" {
        let p = a.get(3).map_or_else(groove::demo, |f| io::load(f.as_ref()).expect("couldn't open the song"));
        let audio = io::render(Arc::new(p), Source::Song, 48_000, 4.0, &AtomicU32::new(0));
        io::write_wav(a[2].as_ref(), &audio, 48_000).expect("couldn't write the WAV");
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Blockhaus")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1120.0, 700.0])
            .with_icon(app_icon())
            .with_drag_and_drop(true),
        ..Default::default()
    };
    let song = a.get(1).cloned();
    eframe::run_native(
        "Blockhaus",
        options,
        Box::new(move |cc| {
            let mut app = App::new(&cc.egui_ctx, groove::demo(), true);
            if let Some(f) = song {
                app.open_file(f.into());
            } else {
                app.welcome();
            }
            Ok(Box::new(app))
        }),
    )
}
