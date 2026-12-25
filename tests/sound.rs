//! Checks the engine by listening to it.

use blockhaus::engine::{AudioEngine, Cmd, PREVIEW, Shared, Source};
use blockhaus::groove;
use blockhaus::inst::Engine;
use blockhaus::model::*;
use blockhaus::presets::{Cat, PRESETS, find};
use std::sync::{Arc, atomic::AtomicU32};

fn engine(p: Project, sr: f32) -> AudioEngine {
    AudioEngine::new(sr, Arc::new(p), Arc::new(Shared::new()))
}

fn secs(e: &mut AudioEngine, s: f32, sr: f32) -> Vec<[f32; 2]> {
    let mut v = vec![[0.0; 2]; (s * sr) as usize];
    e.fill(&mut v);
    v
}

fn peak(v: &[[f32; 2]]) -> f32 {
    v.iter().flatten().fold(0.0, |m, x| m.max(x.abs()))
}

fn onsets(v: &[[f32; 2]], floor: f32, gap: usize) -> Vec<usize> {
    let mut out: Vec<usize> = vec![];
    let mut last = usize::MAX;
    for (i, x) in v.iter().enumerate() {
        if x[0].abs() > floor {
            if last == usize::MAX || i - last > gap {
                out.push(i);
            }
            last = i;
        }
    }
    out
}

/// A dry, short click-like channel for timing tests.
fn ticker(id: u8) -> Channel {
    let mut c = find("Rimshot").channel(id);
    c.strip.reverb = 0.0;
    c
}

fn grid(steps: &[u32], len: u32) -> Project {
    let mut p = Project { channels: vec![ticker(0)], ..Project::default() };
    p.patterns[0].len = len;
    for s in steps {
        p.patterns[0].toggle_step(0, *s, 60);
    }
    p
}

#[test]
fn every_preset_sounds_across_its_range_and_then_stops() {
    let sr = 44_100.0;
    std::thread::scope(|s| {
        for chunk in PRESETS.chunks(PRESETS.len().div_ceil(6)) {
            s.spawn(move || {
                for p in chunk.iter().filter(|p| p.cat != Cat::Sampler) {
                    for (pitch, vel) in [(24u8, 1.0f32), (60, 0.5), (96, 1.0), (127, 0.05)] {
                        let mut ch = p.channel(0);
                        ch.strip.reverb = 0.0;
                        ch.strip.delay = 0.0;
                        let mut e = engine(Project::default(), sr);
                        e.handle(Cmd::Preview(Arc::new(ch)));
                        e.handle(Cmd::NoteOn { slot: PREVIEW as u8, pitch, vel });
                        let a = secs(&mut e, 0.6, sr);
                        assert!(a.iter().flatten().all(|x| x.is_finite()), "{} {pitch}", p.name);
                        if pitch <= 96 {
                            assert!(peak(&a) > 0.004, "{} is silent at {pitch}: {}", p.name, peak(&a));
                        }
                        e.handle(Cmd::NoteOff { slot: PREVIEW as u8, pitch });
                        secs(&mut e, 14.0, sr);
                        assert!(peak(&secs(&mut e, 0.1, sr)) < 1e-3, "{} never stops at {pitch}", p.name);
                    }
                }
            });
        }
    });
}

#[test]
fn extreme_knob_settings_stay_finite() {
    let sr = 48_000.0;
    for eng in [
        Engine::Piano, Engine::EPiano, Engine::Organ, Engine::Strings, Engine::Mallet, Engine::Ensemble, Engine::Synth, Engine::Fm,
        Engine::Drum, Engine::Kit,
    ] {
        for corner in 0..8u32 {
            let mut ch = find("Studio kit").channel(0);
            ch.engine = eng;
            ch.p = eng
                .params()
                .iter()
                .enumerate()
                .map(|(i, d)| match corner {
                    0 => d.min,
                    1 => d.max,
                    c => d.from_unit(((i as u32 * 2_654_435_761u32).rotate_left(c * 4) >> 8) as f32 / 16_777_216.0),
                })
                .collect();
            ch.strip = Strip { vol: 1.0, drive: 1.0, comp: 1.0, chorus: 1.0, delay: 1.0, reverb: 1.0, low: 15.0, high: 15.0, mid: 15.0, ..ch.strip };
            let mut e = engine(Project { master: Master { room: 1.0, feedback: 1.0, glue: 1.0, vol: 1.0, ..Master::default() }, ..Project::default() }, sr);
            e.handle(Cmd::Preview(Arc::new(ch)));
            for k in 0..30u8 {
                e.handle(Cmd::NoteOn { slot: PREVIEW as u8, pitch: 20 + k * 3, vel: 1.0 });
            }
            let a = secs(&mut e, 0.5, sr);
            assert!(a.iter().flatten().all(|x| x.is_finite() && x.abs() <= 1.0), "{eng:?} corner {corner}");
        }
    }
}

#[test]
fn steps_land_on_the_grid_and_loops_are_seamless() {
    let sr = 48_000.0;
    let mut e = engine(grid(&[0, 4, 8, 12], BAR), sr);
    e.handle(Cmd::Play(Source::Pattern(0)));
    let hits = onsets(&secs(&mut e, 4.0, sr), 0.01, 6000);
    // 120 bpm: a beat every 24 000 samples, for two bars.
    assert_eq!(hits.len(), 8, "{hits:?}");
    for (i, h) in hits.iter().enumerate() {
        let off = *h as i64 - hits[0] as i64 - i as i64 * 24_000;
        assert!(off.abs() <= 12, "hit {i} is off by {off}");
    }
}

#[test]
fn swing_delays_only_off_steps() {
    let sr = 48_000.0;
    for (step, expect) in [(1, 9_000i64), (2, 12_000), (3, 21_000)] {
        let mut p = grid(&[0, step], BAR);
        p.swing = 1.0;
        let mut e = engine(p, sr);
        e.handle(Cmd::Play(Source::Pattern(0)));
        let h = onsets(&secs(&mut e, 0.6, sr), 0.01, 2600);
        assert_eq!(h.len(), 2, "{h:?}");
        assert!(((h[1] - h[0]) as i64 - expect).abs() < 20, "{h:?}");
    }
}

#[test]
fn long_clips_repeat_their_pattern_and_muted_tracks_are_silent() {
    let mut p = grid(&[0], BAR / 2);
    p.clips.push(Clip { pattern: 0, track: 2, start: BAR, len: BAR });
    assert_eq!(p.song_len(), 2 * BAR);
    let a = blockhaus::io::render(Arc::new(p.clone()), Source::Song, 48_000, 0.5, &AtomicU32::new(0));
    let h = onsets(&a, 0.01, 6000);
    assert_eq!(h.len(), 2, "{h:?}");
    assert!((h[0] as i64 - 96_000).abs() < 300 && (h[1] as i64 - 144_000).abs() < 300, "{h:?}");
    p.tracks[2].mute = true;
    let a = blockhaus::io::render(Arc::new(p), Source::Song, 48_000, 0.5, &AtomicU32::new(0));
    assert_eq!(peak(&a), 0.0);
}

#[test]
fn mute_and_solo() {
    let run = |f: fn(&mut Project)| {
        let mut p = grid(&[0, 4], BAR);
        p.channels.push(ticker(1));
        f(&mut p);
        let mut e = engine(p, 48_000.0);
        e.handle(Cmd::Play(Source::Pattern(0)));
        peak(&secs(&mut e, 1.0, 48_000.0))
    };
    assert!(run(|_| ()) > 0.01);
    assert!(run(|p| p.channels[0].mute = true) < 1e-5);
    assert!(run(|p| p.channels[1].solo = true) < 1e-5);
    assert!(run(|p| p.channels[0].solo = true) > 0.01);
}

#[test]
fn demo_is_loud_enough_never_clips_and_survives_a_round_trip() {
    let p = groove::demo();
    let json = serde_json::to_vec(&p).unwrap();
    let mut q: Project = serde_json::from_slice(&json).unwrap();
    q.repair();
    assert!(p == q);
    let a = blockhaus::io::render(Arc::new(p), Source::Song, 32_000, 1.0, &AtomicU32::new(0));
    let rms = (a.iter().map(|x| x[0] * x[0]).sum::<f32>() / a.len() as f32).sqrt();
    assert!(peak(&a) <= 0.985 && rms > 0.1, "peak {} rms {rms}", peak(&a));
}

#[test]
fn samples_play_and_are_saved_with_the_song() {
    let mut c = find("Your sample").channel(0);
    let data: Vec<[f32; 2]> = (0..24_000).map(|i| [(i as f32 * 0.06).sin() * 0.5; 2]).collect();
    c.sample = Some(Arc::new(blockhaus::inst::Sample { name: "tone".into(), rate: 24_000.0, data }));
    let p = Project { channels: vec![c], ..Project::default() };
    let q: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    let mut e = engine(q, 48_000.0);
    e.handle(Cmd::NoteOn { slot: 0, pitch: 60, vel: 1.0 });
    assert!(peak(&secs(&mut e, 0.9, 48_000.0)) > 0.1);
    secs(&mut e, 0.5, 48_000.0);
    assert!(peak(&secs(&mut e, 0.1, 48_000.0)) < 1e-4);
}

#[test]
fn broken_projects_are_repaired() {
    let mut p = groove::demo();
    p.bpm = f32::NAN;
    p.clips.push(Clip { pattern: 99, track: 99, start: 0, len: 0 });
    p.channels[1].id = 0;
    p.channels[2].p = vec![f32::INFINITY; 60];
    p.patterns[0].notes.push(Note { ch: 200, start: 0, len: 0, pitch: 255, vel: 1.0 });
    p.repair();
    let a = blockhaus::io::render(Arc::new(p), Source::Pattern(0), 32_000, 0.1, &AtomicU32::new(0));
    assert!(a.iter().flatten().all(|x| x.is_finite()));
}

#[test]
fn grooves_fill_patterns_with_or_without_a_kit() {
    for g in groove::GROOVES {
        let mut p = Project::default();
        assert!(groove::apply(&mut p, 0, g, None));
        assert_eq!(p.channels.len(), g.lanes.len(), "{}", g.name);
        let n = p.patterns[0].notes.len();
        assert!(groove::apply(&mut p, 0, g, None));
        assert_eq!((p.channels.len(), p.patterns[0].notes.len()), (g.lanes.len(), n));
        let mut k = Project { channels: vec![find("Studio kit").channel(0)], ..Project::default() };
        assert!(groove::apply(&mut k, 0, g, Some(0)));
        assert_eq!((k.channels.len(), k.patterns[0].notes.len()), (1, n), "{}", g.name);
    }
}

#[test]
fn midi_file_is_well_formed() {
    let b = blockhaus::io::midi_bytes(&groove::demo());
    assert_eq!(&b[..4], b"MThd");
    let tracks = u16::from_be_bytes([b[10], b[11]]);
    let (mut at, mut seen) = (14, 0);
    while at < b.len() {
        assert_eq!(&b[at..at + 4], b"MTrk");
        at += 8 + u32::from_be_bytes(b[at + 4..at + 8].try_into().unwrap()) as usize;
        assert_eq!(&b[at - 3..at], &[0xFF, 0x2F, 0]);
        seen += 1;
    }
    assert_eq!((at, seen), (b.len(), tracks));
}
