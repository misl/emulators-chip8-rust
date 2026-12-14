//! CHIP-8 sound: a fixed-pitch square wave gated by the sound timer.

#[cfg(not(target_family = "wasm"))]
pub use native::Beeper;
#[cfg(target_family = "wasm")]
pub use silent::Beeper;

#[cfg(target_family = "wasm")]
mod silent {
    pub struct Beeper;

    impl Beeper {
        pub fn new() -> Self {
            Self
        }

        pub fn sound_frame(&self) {}

        pub fn silence(&self) {}
    }
}

#[cfg(not(target_family = "wasm"))]
mod native {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{Device, FromSample, OutputCallbackInfo, Sample, SampleFormat, SizedSample, Stream};

    const PITCH_HZ: f32 = 440.0;
    const VOLUME: f32 = 0.12;
    /// Time to fade in or out; a hard gate on a square wave clicks.
    const RAMP_SECONDS: f32 = 0.005;

    /// Device buffer in frames. The default is ~250 ms on PulseAudio, which
    /// would delay every beep by that much.
    const BUFFER_FRAMES: u32 = 1024;
    /// Most queued sound, in seconds; keeps a stalled device from replaying a backlog.
    const MAX_QUEUED_SECONDS: f32 = 0.25;
    const FRAMES_PER_SECOND: f32 = 60.0;

    /// Plays a tone for as long as it is fed. Without an audio device it stays silent.
    pub struct Beeper {
        /// Samples still to sound. The audio callback runs in chunks much longer
        /// than a beep, so it drains a budget instead of reading an on/off flag.
        queued: Arc<AtomicU32>,
        samples_per_frame: u32,
        max_queued: u32,
        _stream: Option<Stream>,
    }

    impl Beeper {
        pub fn new() -> Self {
            let queued = Arc::new(AtomicU32::new(0));
            let (stream, sample_rate) = match open_stream(Arc::clone(&queued)) {
                Ok((stream, sample_rate, description)) => {
                    tracing::info!(target: "gpui_starter::emulator::sound", %description, "audio output opened");
                    (Some(stream), sample_rate)
                }
                Err(reason) => {
                    tracing::warn!(target: "gpui_starter::emulator::sound", %reason, "no audio output; running silent");
                    (None, 0.0)
                }
            };
            Self {
                queued,
                samples_per_frame: (sample_rate / FRAMES_PER_SECOND) as u32,
                max_queued: (sample_rate * MAX_QUEUED_SECONDS) as u32,
                _stream: stream,
            }
        }

        /// Call once per 60 Hz frame in which the sound timer is running.
        pub fn sound_frame(&self) {
            let queued = self.queued.load(Ordering::Relaxed);
            if queued < self.max_queued {
                self.queued.fetch_add(self.samples_per_frame, Ordering::Relaxed);
            }
        }

        pub fn silence(&self) {
            self.queued.store(0, Ordering::Relaxed);
        }
    }

    fn open_stream(queued: Arc<AtomicU32>) -> Result<(Stream, f32, String), String> {
        let (host, device) = default_device().ok_or("no output device")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let sample_rate = config.sample_rate() as f32;
        let description = format!("{host:?} {config:?}");
        let stream = match config.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, config.into(), queued),
            SampleFormat::F64 => build::<f64>(&device, config.into(), queued),
            SampleFormat::I16 => build::<i16>(&device, config.into(), queued),
            SampleFormat::I32 => build::<i32>(&device, config.into(), queued),
            SampleFormat::U16 => build::<u16>(&device, config.into(), queued),
            other => Err(format!("unsupported sample format {other}")),
        }?;
        Ok((stream, sample_rate, description))
    }

    /// WSLg exposes PulseAudio but no ALSA hardware, so try Pulse first.
    fn default_device() -> Option<(cpal::HostId, Device)> {
        #[cfg(target_os = "linux")]
        if let Ok(host) = cpal::host_from_id(cpal::HostId::PulseAudio) {
            if let Some(device) = host.default_output_device() {
                return Some((cpal::HostId::PulseAudio, device));
            }
        }
        let host = cpal::default_host();
        host.default_output_device().map(|device| (host.id(), device))
    }

    fn build<T>(
        device: &Device,
        mut config: cpal::StreamConfig,
        queued: Arc<AtomicU32>,
    ) -> Result<Stream, String>
    where
        T: SizedSample + FromSample<f32>,
    {
        config.buffer_size = cpal::BufferSize::Fixed(BUFFER_FRAMES);
        let sample_rate = config.sample_rate as f32;
        let channels = config.channels as usize;
        let mut tone = Tone::new(sample_rate);

        let stream = device
            .build_output_stream(
                config,
                move |data: &mut [T], _: &OutputCallbackInfo| {
                    let mut budget = queued.swap(0, Ordering::Relaxed);
                    for frame in data.chunks_mut(channels) {
                        let target = if budget > 0 {
                            budget -= 1;
                            1.0
                        } else {
                            0.0
                        };
                        let value = T::from_sample(tone.next(target));
                        for sample in frame {
                            *sample = value;
                        }
                    }
                    queued.fetch_add(budget, Ordering::Relaxed);
                },
                |err| tracing::warn!(target: "gpui_starter::emulator::sound", %err, "audio stream error"),
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(stream)
    }

    /// Square-wave generator with a linear gain ramp toward the requested level.
    pub(super) struct Tone {
        phase: f32,
        phase_step: f32,
        gain: f32,
        gain_step: f32,
    }

    impl Tone {
        pub(super) fn new(sample_rate: f32) -> Self {
            Self {
                phase: 0.0,
                phase_step: PITCH_HZ / sample_rate,
                gain: 0.0,
                gain_step: 1.0 / (RAMP_SECONDS * sample_rate),
            }
        }

        /// Next sample; `target` is 1.0 for sounding, 0.0 for silent.
        pub(super) fn next(&mut self, target: f32) -> f32 {
            if self.gain < target {
                self.gain = (self.gain + self.gain_step).min(target);
            } else if self.gain > target {
                self.gain = (self.gain - self.gain_step).max(target);
            }
            if self.gain == 0.0 {
                self.phase = 0.0;
                return 0.0;
            }
            self.phase = (self.phase + self.phase_step).fract();
            let square = if self.phase < 0.5 { 1.0 } else { -1.0 };
            square * self.gain * VOLUME
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn silent_until_switched_on() {
            let mut tone = Tone::new(48_000.0);
            assert!((0..1000).all(|_| tone.next(0.0) == 0.0));
        }

        #[test]
        fn ramps_up_without_a_jump() {
            let mut tone = Tone::new(48_000.0);
            assert!(tone.next(1.0).abs() < VOLUME * 0.1);
            let peak = (0..2000).map(|_| tone.next(1.0).abs()).fold(0.0, f32::max);
            assert!((peak - VOLUME).abs() < 1e-6);
        }

        #[test]
        fn fades_back_to_silence() {
            let mut tone = Tone::new(48_000.0);
            (0..2000).for_each(|_| _ = tone.next(1.0));
            assert!((0..2000).map(|_| tone.next(0.0)).last() == Some(0.0));
        }
    }
}
