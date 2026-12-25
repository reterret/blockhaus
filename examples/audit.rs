//! Prints level, brightness, tuning and tail length of every preset. `cargo run --release --example audit [dir]`
//! also writes each one to a WAV file when a directory is given.

use blockhaus::engine::{AudioEngine, Cmd, PREVIEW, Shared};
use blockhaus::model::Project;
use blockhaus::presets::{Cat, PRESETS};
use std::sync::Arc;

const SR: f32 = 48_000.0;

fn main() {
    let dir = std::env::args().nth(1);
    println!("{:<16}{:>7}{:>7}{:>9}{:>9}{:>8}{:>8}", "preset", "peak", "rms", "centroid", "cents", "tail s", "us/blk");
    for p in PRESETS.iter().filter(|p| p.cat != Cat::Sampler) {
        let ch = p.channel(0);
        let note = if p.cat == Cat::Bass { 36 } else { 60 };
        let mut e = AudioEngine::new(SR, Arc::new(Project::default()), Arc::new(Shared::new()));
        let mut dry = ch.clone();
        dry.strip.reverb = 0.0;
        dry.strip.delay = 0.0;
        e.handle(Cmd::Preview(Arc::new(dry)));
        e.handle(Cmd::NoteOn { slot: PREVIEW as u8, pitch: note, vel: 0.8 });
        let mut a = vec![[0.0f32; 2]; (SR * 1.5) as usize];
        let t = std::time::Instant::now();
        e.fill(&mut a);
        let us = t.elapsed().as_micros() as f32 / (a.len() as f32 / 64.0);
        e.handle(Cmd::NoteOff { slot: PREVIEW as u8, pitch: note });
        let mut b = vec![[0.0f32; 2]; (SR * 8.0) as usize];
        e.fill(&mut b);
        let m: Vec<f32> = a.iter().map(|x| (x[0] + x[1]) * 0.5).collect();
        let peak = a.iter().flatten().fold(0.0f32, |p, x| p.max(x.abs()));
        let n = (SR * 0.6) as usize;
        let rms = (m[..n].iter().map(|x| x * x).sum::<f32>() / n as f32).sqrt();
        let (mut num, mut den) = (0.0, 0.0);
        for k in 1..400 {
            let hz = 20.0 * 1000f32.powf(k as f32 / 400.0);
            let g = goertzel(&m[1000..17_000], hz) * hz.sqrt();
            num += g * hz.ln();
            den += g;
        }
        let tail = b.iter().rposition(|x| x[0].abs() > 0.001).unwrap_or(0) as f32 / SR;
        let cents = if p.engine.is_drum() { f32::NAN } else { tuning(&m[9_000..41_000], 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0)) };
        println!(
            "{:<16}{:>7.1}{:>7.1}{:>9.0}{:>9.1}{:>8.2}{:>8.1}",
            p.name,
            20.0 * peak.log10(),
            20.0 * rms.log10(),
            (num / den).exp(),
            cents,
            tail,
            us
        );
        if let Some(d) = &dir {
            a.extend(b);
            blockhaus::io::write_wav(format!("{d}/{}.wav", p.name).as_ref(), &a, SR as u32).unwrap();
        }
    }
}

fn goertzel(x: &[f32], hz: f32) -> f32 {
    let (mut re, mut im) = (0.0f64, 0.0f64);
    let w = std::f64::consts::TAU * hz as f64 / SR as f64;
    let n = x.len() as f64;
    let (ds, dc) = w.sin_cos();
    let (mut c, mut s) = (1.0f64, 0.0f64);
    for (i, v) in x.iter().enumerate() {
        let win = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n).cos();
        re += *v as f64 * win * c;
        im += *v as f64 * win * s;
        (c, s) = (c * dc - s * ds, s * dc + c * ds);
    }
    ((re * re + im * im).sqrt() / n) as f32
}

/// Strongest frequency within a semitone of the target, in cents. Checks the octaves too.
fn tuning(x: &[f32], f: f32) -> f32 {
    let mut best = (0.0, 0.0);
    for h in [1.0, 2.0] {
        for c in -60..=60 {
            let g = goertzel(x, f * h * 2f32.powf(c as f32 / 1200.0));
            if g > best.0 {
                best = (g, c as f32);
            }
        }
    }
    best.1
}
