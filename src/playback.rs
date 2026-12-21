use crate::{
    game::{Game, Mode},
    sound::{Bus, Mixer, RATE},
};
use ndk::audio::{
    AudioCallbackResult, AudioFormat, AudioPerformanceMode, AudioStream, AudioStreamBuilder,
    AudioStreamState,
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

static INTERRUPTED: AtomicBool = AtomicBool::new(false);
pub fn interrupt() {
    INTERRUPTED.store(true, Ordering::Release)
}
pub fn regain() {
    INTERRUPTED.store(false, Ordering::Release)
}

pub struct Playback {
    bus: Arc<Bus>,
    stream: Option<AudioStream>,
    retry: Instant,
    underruns: i32,
}
impl Playback {
    pub fn new() -> Self {
        Self {
            bus: Arc::default(),
            stream: None,
            retry: Instant::now(),
            underruns: 0,
        }
    }
    fn open(&self) -> Option<AudioStream> {
        let bus = self.bus.clone();
        let mut mixer = Mixer::default();
        let stream = AudioStreamBuilder::new()
            .ok()?
            .format(AudioFormat::PCM_Float)
            .sample_rate(RATE as i32)
            .channel_count(2)
            .performance_mode(AudioPerformanceMode::LowLatency)
            .data_callback(Box::new(move |_, ptr, frames| {
                // SAFETY: AAudio supplies an exclusive writable buffer for the
                // requested two float channels for the duration of this call.
                let samples = unsafe {
                    std::slice::from_raw_parts_mut(ptr.cast::<f32>(), frames as usize * 2)
                };
                if INTERRUPTED.load(Ordering::Acquire) {
                    samples.fill(0.);
                } else {
                    bus.read(&mut mixer, samples);
                }
                AudioCallbackResult::Continue
            }))
            .open_stream()
            .ok()?;
        let burst = stream.frames_per_burst();
        let _ = stream.set_buffer_size_in_frames(2 * burst);
        log::info!(
            "Audio burst={burst} buffer={}",
            stream.buffer_size_in_frames()
        );
        stream.request_start().ok()?;
        Some(stream)
    }
    pub fn update(&mut self, g: &Game, active: bool) {
        if !active
            || g.settings.muted
            || matches!(g.mode, Mode::Pause | Mode::Confirm | Mode::Result(_))
        {
            self.bus.silence();
            self.stream = None;
            return;
        }
        if self
            .stream
            .as_ref()
            .is_some_and(|s| s.state() == AudioStreamState::Disconnected)
        {
            self.stream = None
        }
        if self.stream.is_none() && Instant::now() >= self.retry {
            self.stream = self.open();
            self.underruns = 0;
            if self.stream.is_none() {
                self.retry = Instant::now() + Duration::from_secs(2)
            }
        }
        if let Some(stream) = &self.stream {
            let misses = stream.x_run_count();
            if misses > self.underruns {
                let frames = stream.buffer_size_in_frames() + stream.frames_per_burst();
                let _ = stream.set_buffer_size_in_frames(frames);
                self.underruns = misses;
                log::warn!(
                    "Audio underruns={misses} buffer={}",
                    stream.buffer_size_in_frames()
                );
            }
            self.bus.publish(g)
        }
    }
}
