//! Audio output for the emulator's [`Beeper`].
//!
//! [`create`] returns a beeper that plays a tone while it is on. On wasm, or
//! when no audio device can be opened, it returns a [`SilentBeeper`] instead,
//! so the emulator keeps running without sound.

use crate::emulator::beeper::{Beeper, SilentBeeper};

#[cfg(not(target_family = "wasm"))]
pub fn create() -> Box<dyn Beeper> {
    match native::AudioBeeper::new() {
        Some(beeper) => Box::new(beeper),
        None => Box::new(SilentBeeper::default()),
    }
}

#[cfg(target_family = "wasm")]
pub fn create() -> Box<dyn Beeper> {
    Box::new(SilentBeeper::default())
}

/// A 440 Hz square wave whose volume ramps towards a target, so switching it
/// on or off does not click.
#[cfg_attr(target_family = "wasm", allow(dead_code))]
struct Tone {
    phase: f32,
    phase_step: f32,
    gain: f32,
    gain_step: f32,
}

#[cfg_attr(target_family = "wasm", allow(dead_code))]
impl Tone {
    const FREQUENCY: f32 = 440.0;
    const VOLUME: f32 = 0.12;
    const RAMP_SECONDS: f32 = 0.005;

    fn new(sample_rate: f32) -> Self {
        Self {
            phase: 0.0,
            phase_step: Self::FREQUENCY / sample_rate,
            gain: 0.0,
            gain_step: Self::VOLUME / (Self::RAMP_SECONDS * sample_rate),
        }
    }

    fn next(&mut self, on: bool) -> f32 {
        let target = if on { Self::VOLUME } else { 0.0 };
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

    const LOG: &str = "gpui_starter::emulator::sound";

    /// Plays a tone on the default output device while it is on. The stream
    /// runs for the beeper's whole life and writes silence while it is off.
    pub struct AudioBeeper {
        on: Arc<AtomicBool>,
        _stream: Stream,
    }

    impl AudioBeeper {
        pub fn new() -> Option<Self> {
            let on = Arc::new(AtomicBool::new(false));
            match open(on.clone()) {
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

    fn open(on: Arc<AtomicBool>) -> Result<Stream, String> {
        let (host, device) = default_device().ok_or("no output device")?;
        let config = device
            .default_output_config()
            .map_err(|e| e.to_string())?;
        tracing::info!(target: LOG, host, ?config, "audio output opened");

        let stream = match config.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, config.into(), on),
            SampleFormat::I16 => build::<i16>(&device, config.into(), on),
            SampleFormat::U16 => build::<u16>(&device, config.into(), on),
            other => return Err(format!("unsupported sample format {other}")),
        }?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(stream)
    }

    fn build<T>(
        device: &Device,
        config: cpal::StreamConfig,
        on: Arc<AtomicBool>,
    ) -> Result<Stream, String>
    where
        T: SizedSample + FromSample<f32>,
    {
        let channels = config.channels as usize;
        let mut tone = Tone::new(config.sample_rate as f32);
        device
            .build_output_stream(
                config,
                move |data: &mut [T], _: &OutputCallbackInfo| {
                    let on = on.load(Ordering::Relaxed);
                    for frame in data.chunks_mut(channels) {
                        let value = T::from_sample(tone.next(on));
                        frame.fill(value);
                    }
                },
                |err| tracing::warn!(target: LOG, %err, "audio stream error"),
                None,
            )
            .map_err(|e| e.to_string())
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
    fn ramps_down_to_silence() {
        let mut tone = Tone::new(44_100.0);
        run(&mut tone, true, 2_000);
        let out = run(&mut tone, false, 2_000);
        assert!(out[1_000..].iter().all(|s| *s == 0.0));
    }
}
