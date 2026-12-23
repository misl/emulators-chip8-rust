//! Audio output for the emulator's [`Beeper`].
//!
//! [`create`] returns a beeper that plays a tone while it is on. On wasm, or
//! when no audio device can be opened, it returns a [`SilentBeeper`] instead,
//! so the emulator keeps running without sound.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::emulator::beeper::{Beeper, SilentBeeper};

/// Turns the emulator's sound on or off without touching the beeper's own
/// state: a muted beeper still reports on and off as the program asks, it
/// just makes no noise.
#[derive(Clone)]
pub struct SoundSwitch(Arc<AtomicBool>);

impl SoundSwitch {
    fn new() -> Self {
        Self(Arc::new(AtomicBool::new(true)))
    }

    pub fn is_enabled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.0.store(enabled, Ordering::Relaxed);
    }
}

#[cfg(not(target_family = "wasm"))]
pub fn create() -> (Box<dyn Beeper>, SoundSwitch) {
    let switch = SoundSwitch::new();
    match native::AudioBeeper::new(switch.0.clone()) {
        Some(beeper) => (Box::new(beeper), switch),
        None => (Box::new(SilentBeeper::default()), switch),
    }
}

#[cfg(target_family = "wasm")]
pub fn create() -> (Box<dyn Beeper>, SoundSwitch) {
    (Box::new(SilentBeeper::default()), SoundSwitch::new())
}

/// A 440 Hz square wave whose volume ramps towards a target, so switching it
/// on or off does not click.
#[cfg_attr(target_family = "wasm", allow(dead_code))]
struct Tone {
    phase: f32,
    phase_step: f32,
    gain: f32,
    gain_step: f32,
    min_samples: u32,
    elapsed: u32,
    active: bool,
}

#[cfg_attr(target_family = "wasm", allow(dead_code))]
impl Tone {
    const FREQUENCY: f32 = 440.0;
    const VOLUME: f32 = 0.12;
    const RAMP_SECONDS: f32 = 0.005;
    /// Every beep sounds at least this long, so very short beeps stay audible.
    const MIN_SECONDS: f32 = 0.1;

    fn new(sample_rate: f32) -> Self {
        Self {
            phase: 0.0,
            phase_step: Self::FREQUENCY / sample_rate,
            gain: 0.0,
            gain_step: Self::VOLUME / (Self::RAMP_SECONDS * sample_rate),
            min_samples: (Self::MIN_SECONDS * sample_rate) as u32,
            elapsed: 0,
            active: false,
        }
    }

    fn next(&mut self, on: bool) -> f32 {
        let sounding = on || (self.active && self.elapsed < self.min_samples);
        if sounding {
            if !self.active {
                self.elapsed = 0;
            }
            self.elapsed = self.elapsed.saturating_add(1);
        }
        self.active = sounding;
        let target = if sounding { Self::VOLUME } else { 0.0 };
        if self.gain < target {
            self.gain = (self.gain + self.gain_step).min(target);
        } else if self.gain > target {
            self.gain = (self.gain - self.gain_step).max(target);
        }
        if self.gain == 0.0 {
            return 0.0;
        }
        self.phase = (self.phase + self.phase_step).fract();
        if self.phase < 0.5 { self.gain } else { -self.gain }
    }
}

#[cfg(not(target_family = "wasm"))]
mod native {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{Device, FromSample, OutputCallbackInfo, SampleFormat, SizedSample, Stream};

    use super::{Beeper, Tone};

    const BUFFER_FRAMES: u32 = 512;
    const LOG: &str = "gpui_starter::emulator::sound";

    /// Plays a tone on the default output device while it is on. The stream
    /// runs for the beeper's whole life and writes silence while it is off.
    pub struct AudioBeeper {
        on: Arc<AtomicBool>,
        _stream: Stream,
    }

    impl AudioBeeper {
        pub fn new(enabled: Arc<AtomicBool>) -> Option<Self> {
            let on = Arc::new(AtomicBool::new(false));
            match open(on.clone(), enabled) {
                Ok(stream) => Some(Self { on, _stream: stream }),
                Err(reason) => {
                    tracing::warn!(target: "gpui_starter::emulator::sound", %reason, "no audio output; running silent");
                    None
                }
            }
        }
    }

    impl Beeper for AudioBeeper {
        fn is_on(&self) -> bool {
            self.on.load(Ordering::Relaxed)
        }

        fn turn_on(&mut self) {
            self.on.store(true, Ordering::Relaxed);
        }

        fn turn_off(&mut self) {
            self.on.store(false, Ordering::Relaxed);
        }
    }

    fn default_device() -> Option<(String, Device)> {
        #[cfg(target_os = "linux")]
        if let Ok(host) = cpal::host_from_id(cpal::HostId::PulseAudio) {
            if let Some(device) = host.default_output_device() {
                return Some(("pulseaudio".into(), device));
            }
        }
        let host = cpal::default_host();
        host.default_output_device()
            .map(|device| (format!("{:?}", host.id()), device))
    }

    fn open(on: Arc<AtomicBool>, enabled: Arc<AtomicBool>) -> Result<Stream, String> {
        let (host, device) = default_device().ok_or("no output device")?;
        let config = device
            .default_output_config()
            .map_err(|e| e.to_string())?;
        tracing::info!(target: LOG, host, ?config, "audio output opened");

        let stream = match config.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, config.into(), on, enabled),
            SampleFormat::I16 => build::<i16>(&device, config.into(), on, enabled),
            SampleFormat::U16 => build::<u16>(&device, config.into(), on, enabled),
            other => return Err(format!("unsupported sample format {other}")),
        }?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(stream)
    }

    fn build<T>(
        device: &Device,
        config: cpal::StreamConfig,
        on: Arc<AtomicBool>,
        enabled: Arc<AtomicBool>,
    ) -> Result<Stream, String>
    where
        T: SizedSample + FromSample<f32>,
    {
        let channels = config.channels as usize;
        let sample_rate = config.sample_rate as f32;
        // A small buffer keeps the tone close to the emulator state; fall back
        // to the device default if it refuses.
        let mut small = config.clone();
        small.buffer_size = cpal::BufferSize::Fixed(BUFFER_FRAMES);
        let mut last = Some(small);
        loop {
            let (cfg, fallback) = match last.take() {
                Some(cfg) => (cfg, true),
                None => (config.clone(), false),
            };
            let on = on.clone();
            let enabled = enabled.clone();
            let mut tone = Tone::new(sample_rate);
            let mut reported = false;
            let result = device.build_output_stream(
                cfg,
                move |data: &mut [T], info: &OutputCallbackInfo| {
                    if !reported {
                        reported = true;
                        let ts = info.timestamp();
                        tracing::info!(target: LOG, frames = data.len() / channels, output_latency = ?ts.playback.duration_since(ts.callback), "first audio callback");
                    }
                    // Read the flag per frame so a change lands mid-buffer.
                    for frame in data.chunks_mut(channels) {
                        let value = T::from_sample(tone.next(on.load(Ordering::Relaxed) && enabled.load(Ordering::Relaxed)));
                        frame.fill(value);
                    }
                },
                |err| tracing::warn!(target: LOG, %err, "audio stream error"),
                None,
            );
            match result {
                Ok(stream) => return Ok(stream),
                Err(_) if fallback => continue,
                Err(e) => return Err(e.to_string()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(tone: &mut Tone, on: bool, samples: usize) -> Vec<f32> {
        (0..samples).map(|_| tone.next(on)).collect()
    }

    #[test]
    fn silent_while_off() {
        let mut tone = Tone::new(44_100.0);
        assert!(run(&mut tone, false, 1_000).iter().all(|s| *s == 0.0));
    }

    #[test]
    fn reaches_full_volume_when_on() {
        let mut tone = Tone::new(44_100.0);
        let out = run(&mut tone, true, 2_000);
        assert!(out[1_000..].iter().all(|s| s.abs() == Tone::VOLUME));
    }

    #[test]
    fn short_beep_sounds_for_minimum_length() {
        let rate = 44_100.0;
        let mut tone = Tone::new(rate);
        // The beeper is on for only 10 ms.
        run(&mut tone, true, 441);
        let out = run(&mut tone, false, 4_410);
        let audible = out.iter().filter(|s| **s != 0.0).count();
        let min = (Tone::MIN_SECONDS * rate) as usize;
        assert!(audible > min - 441 - 300, "audible {audible}");
        assert!(out.last() == Some(&0.0));
    }

    #[test]
    fn long_beep_is_not_extended() {
        let mut tone = Tone::new(44_100.0);
        run(&mut tone, true, 20_000);
        let out = run(&mut tone, false, 2_000);
        assert!(out[500..].iter().all(|s| *s == 0.0));
    }

    #[test]
    fn ramps_down_to_silence() {
        let mut tone = Tone::new(44_100.0);
        run(&mut tone, true, 5_000);
        let out = run(&mut tone, false, 2_000);
        assert!(out[1_000..].iter().all(|s| *s == 0.0));
    }
}
