//! Everything the "drop in" buttons write has to be in key, in time and playable.

use blockhaus::engine::Source;
use blockhaus::groove::GROOVES;
use blockhaus::ideas::*;
use blockhaus::io;
use blockhaus::model::*;
use blockhaus::presets::find;
use std::sync::{Arc, atomic::AtomicU32};

fn song(sound: &str, key: u8, scale: usize) -> Project {
    let mut p = Project { key, scale, ..Project::default() };
    p.channels.push(find(sound).channel(0));
    p
}

fn check(p: &Project, what: &str) {
    let t = &p.patterns[0];
    assert!(t.notes.len() > 4, "{what} is nearly empty");
    for n in &t.notes {
        assert!(n.start < t.len && n.start + n.len <= t.len, "{what} runs past its pattern");
        assert!(n.len > 0 && (20..100).contains(&n.pitch), "{what} has an odd note {n:?}");
    }
    let mut fixed = p.clone();
    fixed.repair();
    assert!(fixed == *p);
}

#[test]
fn ideas_stay_in_key() {
    for key in 0..12 {
        for scale in [0, 1, 2, 4, 5] {
            for k in 0..PROGRESSIONS.len() {
                for sound in ["Concert grand", "Finger bass", "Warm pad"] {
                    let mut p = song(sound, key, scale);
                    for i in 0..4 {
                        let what = match i {
                            0 => { chords(&mut p, 0, 0, k); "chords" }
                            1 => { bass(&mut p, 0, 0, k); "bass" }
                            2 => { arpeggio(&mut p, 0, 0, k); "arpeggio" }
                            _ => { melody(&mut p, 0, 0, k as u32 * 13 + key as u32); "melody" }
                        };
                        check(&p, what);
                        assert!(p.patterns[0].notes.iter().all(|n| p.in_scale(n.pitch)), "{what} left the key ({key}, {scale}, {k}, {sound})");
                    }
                }
            }
        }
    }
}

#[test]
fn melodies_differ_from_each_other() {
    let tunes: Vec<_> = (0..12)
        .map(|s| {
            let mut p = song("Flute", 0, 1);
            melody(&mut p, 0, 0, s);
            p.patterns.remove(0).notes
        })
        .collect();
    let same = (0..12).flat_map(|a| (0..a).map(move |b| (a, b))).filter(|(a, b)| tunes[*a] == tunes[*b]).count();
    assert_eq!(same, 0);
}

#[test]
fn longer_patterns_repeat_what_was_there() {
    let mut p = song("909 kick", 0, 0);
    p.patterns[0].toggle_step(0, 4, 60);
    p.patterns[0].resize(BAR * 3);
    let at: Vec<u32> = p.patterns[0].notes.iter().map(|n| n.start / STEP).collect();
    assert_eq!(at, [4, 20, 36]);
    p.patterns[0].resize(BAR);
    p.patterns[0].resize(BAR * 3);
    assert_eq!(p.patterns[0].notes.len(), 3, "shortening and lengthening again changes nothing");
}

#[test]
fn starters_are_whole_songs_at_a_healthy_level() {
    // Each style renders on its own thread, so this takes as long as the slowest one.
    let jobs: Vec<_> = (0..GROOVES.len())
        .map(|i| {
            std::thread::spawn(move || {
                let p = starter(i);
                let mut fixed = p.clone();
                fixed.repair();
                assert!(fixed == p);
                assert!(p.song_len() >= BAR * 32);
                let a = io::render(Arc::new(p), Source::Song, 44_100, 1.0, &AtomicU32::new(0));
                let peak = a.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()));
                let rms = (a.iter().flatten().map(|x| (x * x) as f64).sum::<f64>() / (a.len() * 2) as f64).sqrt();
                println!("{:14} peak {peak:.2} rms {:.1} dB", GROOVES[i].name, 20.0 * rms.log10());
                assert!(peak < 1.0 && peak > 0.3, "{} peaks at {peak}", GROOVES[i].name);
                assert!(rms > 0.03, "{} is too quiet: {rms}", GROOVES[i].name);
            })
        })
        .collect();
    jobs.into_iter().for_each(|j| j.join().unwrap());
}

#[test]
fn arranging_uses_every_pattern_and_leaves_no_holes() {
    let mut p = starter(0);
    for n in 0..5 {
        let mut t = p.patterns[n % 4].clone();
        t.name = format!("Extra {n}");
        p.patterns.push(t);
    }
    p.patterns.push(Pattern::new("Empty", 0));
    assert!(arrange(&mut p));
    for i in 0..9 {
        assert!(p.clips.iter().any(|c| c.pattern == i), "pattern {i} is missing");
    }
    assert!(p.clips.iter().all(|c| c.pattern != 9), "the empty pattern stays out");
    for bar in 0..p.song_len() / BAR {
        assert!(p.clips.iter().any(|c| c.start <= bar * BAR && c.start + c.len > bar * BAR), "bar {bar} is silent");
    }
    assert!(!arrange(&mut Project::default()));
}
