//! Files: projects, WAV in and out, MIDI out and offline rendering.

use crate::engine::{AudioEngine, Cmd, Shared, Source};
use crate::inst::Sample;
use crate::model::*;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Samples travel inside the project file as base64 16-bit PCM.
pub mod sample_serde {
    use super::*;
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    #[derive(Serialize, Deserialize)]
    struct Packed {
        name: String,
        rate: f32,
        pcm: String,
    }

    pub fn serialize<S: Serializer>(s: &Option<Arc<Sample>>, ser: S) -> Result<S::Ok, S::Error> {
        s.as_ref()
            .map(|s| {
                let mut raw = Vec::with_capacity(s.data.len() * 4);
                for v in s.data.iter().flatten() {
                    raw.extend(((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
                }
                Packed { name: s.name.clone(), rate: s.rate, pcm: STANDARD.encode(raw) }
            })
            .serialize(ser)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(de: D) -> Result<Option<Arc<Sample>>, D::Error> {
        let Some(p) = Option::<Packed>::deserialize(de)? else { return Ok(None) };
        if !(1000.0..=768_000.0).contains(&p.rate) {
            return Err(D::Error::custom("sample rate out of range"));
        }
        let raw = STANDARD.decode(p.pcm).map_err(D::Error::custom)?;
        let v = |b: &[u8]| i16::from_le_bytes([b[0], b[1]]) as f32 / 32767.0;
        let data = raw.chunks_exact(4).map(|c| [v(&c[..2]), v(&c[2..])]).collect();
        Ok(Some(Arc::new(Sample { name: p.name, rate: p.rate, data })))
    }
}

pub fn save(p: &Project, path: &Path) -> io::Result<()> {
    // Write beside the target first so a crash never leaves a half-written song.
    let tmp = path.with_extension("blockhaus.tmp");
    std::fs::write(&tmp, serde_json::to_vec(p)?)?;
    std::fs::rename(&tmp, path)
}

pub fn load(path: &Path) -> io::Result<Project> {
    let mut p: Project = serde_json::from_slice(&std::fs::read(path)?)?;
    p.repair();
    Ok(p)
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

/// Reads PCM 8/16/24/32-bit and float WAV files.
pub fn read_wav(path: &Path) -> io::Result<Sample> {
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    parse_wav(&std::fs::read(path)?, name)
}

pub fn parse_wav(d: &[u8], name: String) -> io::Result<Sample> {
    if d.len() < 12 || &d[..4] != b"RIFF" || &d[8..12] != b"WAVE" {
        return Err(bad("This is not a WAV file."));
    }
    let u16at = |i: usize| u16::from_le_bytes([d[i], d[i + 1]]);
    let u32at = |i: usize| u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]);
    let (mut at, mut fmt, mut body) = (12, None, None);
    while at + 8 <= d.len() {
        let size = u32at(at + 4) as usize;
        let start = at + 8;
        let end = start.saturating_add(size).min(d.len());
        match &d[at..at + 4] {
            b"fmt " if end - start >= 16 => {
                let mut tag = u16at(start);
                if tag == 0xFFFE && end - start >= 26 {
                    tag = u16at(start + 24);
                }
                fmt = Some((tag, u16at(start + 2) as usize, u32at(start + 4) as f32, u16at(start + 14) as usize));
            }
            b"data" => body = Some(&d[start..end]),
            _ => {}
        }
        at = start.saturating_add(size).saturating_add(size & 1);
    }
    let (Some((tag, ch, rate, bits)), Some(body)) = (fmt, body) else {
        return Err(bad("The WAV file has no audio in it."));
    };
    if ch == 0 || !(1000.0..=768_000.0).contains(&rate) {
        return Err(bad("The WAV header is damaged."));
    }
    let conv: fn(&[u8]) -> f32 = match (tag, bits) {
        (1, 8) => |b| (b[0] as f32 - 128.0) / 128.0,
        (1, 16) => |b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
        (1, 24) => |b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
        (1, 32) => |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
        (3, 32) => |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        _ => return Err(bad("This WAV uses a compression Blockhaus can't read. Export it as PCM or float.")),
    };
    let w = bits / 8;
    let data: Vec<[f32; 2]> = body
        .chunks_exact(w * ch)
        .map(|f| {
            let l = conv(&f[..w]);
            [l, if ch > 1 { conv(&f[w..2 * w]) } else { l }].map(|v| if v.is_finite() { v } else { 0.0 })
        })
        .collect();
    if data.is_empty() {
        return Err(bad("The WAV file has no audio in it."));
    }
    Ok(Sample { name, rate, data })
}

pub fn write_wav(path: &Path, audio: &[[f32; 2]], rate: u32) -> io::Result<()> {
    let bytes = audio.len() * 6;
    let mut f = io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + bytes as u32).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * 6).to_le_bytes())?;
    f.write_all(&6u16.to_le_bytes())?;
    f.write_all(&24u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&(bytes as u32).to_le_bytes())?;
    for v in audio.iter().flatten() {
        let i = (v.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
        f.write_all(&i.to_le_bytes()[..3])?;
    }
    f.flush()
}

/// Renders a source from start to end plus a tail for reverb. `progress` runs 0..=1000.
pub fn render(p: Arc<Project>, source: Source, rate: u32, tail: f32, progress: &AtomicU32) -> Vec<[f32; 2]> {
    let ticks = match source {
        Source::Song => p.song_len(),
        Source::Pattern(i) => p.patterns.get(i).map_or(BAR, |p| p.len),
    };
    let secs = ticks as f64 * 60.0 / (p.bpm as f64 * BEAT as f64);
    let body = (secs * rate as f64) as usize;
    let total = body + (tail * rate as f32) as usize;
    let mut e = AudioEngine::new(rate as f32, p, Arc::new(Shared::new()));
    e.wrap = false;
    e.handle(Cmd::Play(source));
    let mut out = vec![[0.0; 2]; total];
    let mut stopped = false;
    for (i, c) in out.chunks_mut(64).enumerate() {
        if !stopped && i * 64 >= body {
            e.handle(Cmd::Stop);
            stopped = true;
        }
        e.fill(c);
        if i % 256 == 0 {
            progress.store((i as u64 * 64_000 / total as u64) as u32, Relaxed);
        }
    }
    progress.store(1000, Relaxed);
    out
}

/// Copy of the project where only one channel is heard.
pub fn isolate(p: &Project, id: u8) -> Project {
    let mut p = p.clone();
    for c in &mut p.channels {
        c.solo = c.id == id;
        c.mute = c.mute && c.id != id;
    }
    p
}

/// Writes the arrangement as a standard type-1 MIDI file, one track per channel.
pub fn write_midi(p: &Project, path: &Path) -> io::Result<()> {
    std::fs::write(path, midi_bytes(p))
}

pub fn midi_bytes(p: &Project) -> Vec<u8> {
    fn var(out: &mut Vec<u8>, mut v: u32) {
        let mut b = vec![(v & 0x7F) as u8];
        while v > 0x7F {
            v >>= 7;
            b.push((v & 0x7F) as u8 | 0x80);
        }
        out.extend(b.iter().rev());
    }
    fn chunk(out: &mut Vec<u8>, id: &[u8; 4], body: &[u8]) {
        out.extend(id);
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(body);
    }
    let mut out = vec![];
    let mut head = vec![0, 1];
    head.extend((p.channels.len() as u16 + 1).to_be_bytes());
    head.extend((BEAT as u16).to_be_bytes());
    chunk(&mut out, b"MThd", &head);
    let us = (60_000_000.0 / p.bpm) as u32;
    let mut t = vec![0, 0xFF, 0x51, 3];
    t.extend(&us.to_be_bytes()[1..]);
    t.extend([0, 0xFF, 0x2F, 0]);
    chunk(&mut out, b"MTrk", &t);
    let mut melodic = 0u8;
    for c in &p.channels {
        let midi_ch = if c.engine.is_drum() {
            9
        } else {
            let m = melodic % 15;
            melodic += 1;
            if m >= 9 { m + 1 } else { m }
        };
        let mut ev: Vec<(u32, u8, [u8; 3])> = vec![];
        for clip in p.clips.iter().filter(|c| !p.tracks[c.track].mute) {
            let pat = &p.patterns[clip.pattern];
            let mut base = 0;
            while base < clip.len {
                for n in pat.channel(c.id).filter(|n| n.start < pat.len && base + n.start < clip.len) {
                    let s = clip.start + base + n.start;
                    let e = (s + n.len).min(clip.start + clip.len);
                    let v = (n.vel * 127.0).clamp(1.0, 127.0) as u8;
                    ev.push((s, 1, [0x90 | midi_ch, n.pitch, v]));
                    ev.push((e.max(s + 1), 0, [0x80 | midi_ch, n.pitch, 0]));
                }
                base += pat.len;
            }
        }
        ev.sort();
        let mut t = vec![0, 0xFF, 0x03];
        var(&mut t, c.name.len() as u32);
        t.extend(c.name.bytes());
        let mut last = 0;
        for (at, _, b) in ev {
            var(&mut t, at - last);
            t.extend(b);
            last = at;
        }
        t.extend([0, 0xFF, 0x2F, 0]);
        chunk(&mut out, b"MTrk", &t);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_round_trip() {
        let path = std::env::temp_dir().join(format!("blockhaus-test-{}.wav", std::process::id()));
        let audio: Vec<[f32; 2]> = (0..1000).map(|i| [(i as f32 * 0.05).sin() * 0.8, -0.25]).collect();
        write_wav(&path, &audio, 48_000).unwrap();
        let s = read_wav(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!((s.rate, s.data.len()), (48_000.0, 1000));
        for (a, b) in s.data.iter().zip(&audio) {
            assert!((a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5);
        }
    }

    #[test]
    fn damaged_wavs_are_rejected_without_panicking() {
        assert!(parse_wav(b"hello", String::new()).is_err());
        let mut d = b"RIFF\0\0\0\0WAVEfmt \xff\xff\xff\xff".to_vec();
        assert!(parse_wav(&d, String::new()).is_err());
        d.extend([1; 40]);
        assert!(parse_wav(&d, String::new()).is_err());
    }
}
