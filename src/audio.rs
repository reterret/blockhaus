//! Sound card, microphone and MIDI keyboards.

use crate::engine::{AudioEngine, Cmd, Shared, Trash};
use crate::inst::Sample;
use crate::model::Project;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex};

pub struct Output {
    pub tx: Sender<Cmd>,
    /// Snapshots the audio thread is done with; draining this frees them off the audio thread.
    pub trash: Receiver<Trash>,
    pub name: String,
    pub lost: Arc<AtomicBool>,
    _stream: cpal::Stream,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn open_output(p: Arc<Project>, shared: Arc<Shared>) -> Result<Output, String> {
    let dev = cpal::default_host().default_output_device().ok_or("No speakers or headphones were found.")?;
    let cfg = dev.default_output_config().map_err(err)?;
    let name = dev.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "Default output".into());
    let (tx, rx) = channel();
    let (trash_tx, trash) = sync_channel(256);
    let mut engine = AudioEngine::new(cfg.sample_rate() as f32, p, shared.clone());
    engine.connect(rx, trash_tx);
    let lost = Arc::new(AtomicBool::new(false));
    let fmt = cfg.sample_format();
    let mut sc: cpal::StreamConfig = cfg.into();
    // Small enough to play live, large enough to survive a busy desktop.
    let open = |sc: cpal::StreamConfig, engine: AudioEngine| match fmt {
        SampleFormat::F32 => run::<f32>(&dev, sc, engine, &shared, &lost),
        SampleFormat::I32 => run::<i32>(&dev, sc, engine, &shared, &lost),
        SampleFormat::I16 => run::<i16>(&dev, sc, engine, &shared, &lost),
        SampleFormat::U16 => run::<u16>(&dev, sc, engine, &shared, &lost),
        f => Err(format!("Your sound card uses an unsupported format ({f}).")),
    };
    sc.buffer_size = cpal::BufferSize::Default;
    let stream = open(sc, engine)?;
    stream.play().map_err(err)?;
    Ok(Output { tx, trash, name, lost, _stream: stream })
}

fn run<T: SizedSample + FromSample<f32>>(
    dev: &cpal::Device,
    cfg: cpal::StreamConfig,
    mut engine: AudioEngine,
    shared: &Arc<Shared>,
    lost: &Arc<AtomicBool>,
) -> Result<cpal::Stream, String> {
    let ch = cfg.channels as usize;
    let sr = cfg.sample_rate as f32;
    let shared = shared.clone();
    let lost = lost.clone();
    let mut load = 0.0f32;
    dev.build_output_stream(
        cfg,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            let t = std::time::Instant::now();
            let mut tmp = [[0.0f32; 2]; 256];
            for part in data.chunks_mut(256 * ch) {
                let n = part.len() / ch;
                engine.fill(&mut tmp[..n]);
                for (f, x) in part.chunks_mut(ch).zip(&tmp) {
                    if ch == 1 {
                        f[0] = T::from_sample((x[0] + x[1]) * 0.5);
                    } else {
                        for (i, s) in f.iter_mut().enumerate() {
                            *s = T::from_sample(if i < 2 { x[i] } else { 0.0 });
                        }
                    }
                }
            }
            let budget = (data.len() / ch) as f32 / sr;
            load += (t.elapsed().as_secs_f32() / budget.max(1e-6) - load) * 0.1;
            shared.load.store(load.to_bits(), Relaxed);
        },
        move |e| {
            use cpal::ErrorKind::*;
            if matches!(e.kind(), DeviceNotAvailable | StreamInvalidated) {
                lost.store(true, Relaxed);
            }
        },
        None,
    )
    .map_err(err)
}

/// Records the default microphone until dropped or finished.
pub struct Recorder {
    buf: Arc<Mutex<Vec<[f32; 2]>>>,
    rate: f32,
    _stream: cpal::Stream,
}

const MAX_RECORDING_SECS: f32 = 120.0;

impl Recorder {
    pub fn start() -> Result<Self, String> {
        let dev = cpal::default_host().default_input_device().ok_or("No microphone was found.")?;
        let cfg = dev.default_input_config().map_err(err)?;
        let rate = cfg.sample_rate() as f32;
        let cap = (rate * MAX_RECORDING_SECS) as usize;
        let buf = Arc::new(Mutex::new(Vec::with_capacity(cap)));
        let fmt = cfg.sample_format();
        let sc: cpal::StreamConfig = cfg.into();
        fn go<T: SizedSample>(
            dev: &cpal::Device,
            sc: cpal::StreamConfig,
            buf: Arc<Mutex<Vec<[f32; 2]>>>,
            cap: usize,
        ) -> Result<cpal::Stream, String>
        where
            f32: FromSample<T>,
        {
            let ch = sc.channels as usize;
            dev.build_input_stream(
                sc,
                move |d: &[T], _: &cpal::InputCallbackInfo| {
                    let Ok(mut b) = buf.lock() else { return };
                    for f in d.chunks_exact(ch) {
                        if b.len() < cap {
                            let l = <f32 as FromSample<T>>::from_sample_(f[0]);
                            let r = if ch > 1 { <f32 as FromSample<T>>::from_sample_(f[1]) } else { l };
                            b.push([l, r]);
                        }
                    }
                },
                |_| {},
                None,
            )
            .map_err(err)
        }
        let stream = match fmt {
            SampleFormat::F32 => go::<f32>(&dev, sc, buf.clone(), cap),
            SampleFormat::I32 => go::<i32>(&dev, sc, buf.clone(), cap),
            SampleFormat::I16 => go::<i16>(&dev, sc, buf.clone(), cap),
            SampleFormat::U16 => go::<u16>(&dev, sc, buf.clone(), cap),
            f => Err(format!("Your microphone uses an unsupported format ({f}).")),
        }?;
        stream.play().map_err(err)?;
        Ok(Recorder { buf, rate, _stream: stream })
    }
    pub fn secs(&self) -> f32 {
        self.buf.lock().map_or(0.0, |b| b.len() as f32) / self.rate
    }
    /// Stops recording and trims silence from both ends.
    pub fn finish(self) -> Option<Sample> {
        let data = std::mem::take(&mut *self.buf.lock().ok()?);
        let loud = |x: &[f32; 2]| x[0].abs().max(x[1].abs()) > 0.01;
        let a = data.iter().position(loud)?.saturating_sub((self.rate * 0.005) as usize);
        let b = (data.iter().rposition(loud)? + (self.rate * 0.1) as usize).min(data.len());
        Some(Sample { name: "Recording".into(), rate: self.rate, data: data[a..b].to_vec() })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MidiNote {
    pub on: bool,
    pub pitch: u8,
    pub vel: f32,
    /// Song position when the key moved, so recordings keep their timing.
    pub at: f64,
}

/// Every connected MIDI input. Notes go straight to the audio thread and are echoed to the UI.
pub struct Midi {
    pub names: Vec<String>,
    _ports: Vec<midir::MidiInputConnection<()>>,
}

impl Midi {
    pub fn none() -> Self {
        Midi { names: vec![], _ports: vec![] }
    }
}

pub fn open_midi(tx: &Sender<Cmd>, target: &Arc<AtomicU8>, shared: &Arc<Shared>, ui: &SyncSender<MidiNote>, wake: impl Fn() + Clone + Send + 'static) -> Midi {
    let mut midi = Midi::none();
    let Ok(probe) = midir::MidiInput::new("Blockhaus") else { return midi };
    for port in probe.ports() {
        let Ok(input) = midir::MidiInput::new("Blockhaus") else { continue };
        let name = probe.port_name(&port).unwrap_or_else(|_| "MIDI keyboard".into());
        let (tx, target, shared, ui, wake) = (tx.clone(), target.clone(), shared.clone(), ui.clone(), wake.clone());
        let conn = input.connect(
            &port,
            "blockhaus-in",
            move |_, m, _| {
                if m.len() < 3 || !matches!(m[0] & 0xF0, 0x80 | 0x90) {
                    return;
                }
                let on = m[0] & 0xF0 == 0x90 && m[2] > 0;
                let (slot, pitch) = (target.load(Relaxed), m[1] & 0x7F);
                let vel = (m[2] & 0x7F) as f32 / 127.0;
                let _ = tx.send(if on { Cmd::NoteOn { slot, pitch, vel } } else { Cmd::NoteOff { slot, pitch } });
                let _ = ui.try_send(MidiNote { on, pitch, vel, at: shared.pos() });
                wake();
            },
            (),
        );
        if let Ok(c) = conn {
            midi.names.push(name);
            midi._ports.push(c);
        }
    }
    midi
}
