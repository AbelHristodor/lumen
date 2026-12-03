//! Sound output through rodio. `Sink::open` returns `None` when the box
//! has no output device, the player then runs on the wall clock, muted.
//!
//! The queue holds whole stereo frames, so a pause or a clear can never
//! split a frame and swap left and right. The clock counts only samples of
//! real audio. Silence from a dry queue or a pause does not move it. The
//! device starts pulling at `Sink::open`, before the first feed, and a
//! stall must not push the picture ahead of the sound for good.

use crate::clock::{Clock, SampleClock};
use rodio::Source;
use rodio::stream::{DeviceSinkBuilder, MixerDeviceSink};
use std::collections::VecDeque;
use std::num::NonZero;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

pub const RATE: u32 = 48_000;
pub const CHANNELS: u16 = 2;
/// Samples kept ready in the sink before the feeder waits. 300 ms.
pub const AHEAD: usize = (RATE as usize * 3 / 10) * CHANNELS as usize;

/// Shared between the feeder and the device callback. One entry is one
/// stereo frame, left then right.
#[derive(Default)]
struct Queue {
    frames: VecDeque<[f32; 2]>,
}

fn lock(queue: &Mutex<Queue>) -> std::sync::MutexGuard<'_, Queue> {
    queue.lock().unwrap_or_else(|e| e.into_inner())
}

/// Moves PCM from ffmpeg into the queue on its own thread, so the sound
/// plays on while no window draws and `tick` never runs. Dropping it
/// stops and joins the thread, which then drops the receiver.
pub struct Feeder {
    stop: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Feeder {
    fn start(queue: Arc<Mutex<Queue>>, rx: Receiver<Vec<f32>>) -> std::io::Result<Feeder> {
        let stop = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));
        let (s, d) = (stop.clone(), done.clone());
        let thread = std::thread::Builder::new()
            .name("audio feeder".into())
            .spawn(move || {
                let wait = Duration::from_millis(5);
                while !s.load(Ordering::Relaxed) {
                    if lock(&queue).frames.len() * CHANNELS as usize >= AHEAD {
                        std::thread::sleep(wait);
                        continue;
                    }
                    match rx.recv_timeout(wait) {
                        Ok(chunk) => lock(&queue)
                            .frames
                            .extend(chunk.as_chunks::<2>().0.iter().copied()),
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => {
                            d.store(true, Ordering::Relaxed);
                            break;
                        }
                    }
                }
            })?;
        Ok(Feeder {
            stop,
            done,
            thread: Some(thread),
        })
    }

    /// True once ffmpeg closed the stream and every chunk is queued.
    pub fn done(&self) -> bool {
        self.done.load(Ordering::Relaxed)
    }
}

impl Drop for Feeder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// A rodio source that plays whatever `feed` put in and silence when the
/// queue runs dry, so the stream never ends on its own. A frame is counted
/// on the clock when it is popped. The right sample then waits in
/// `pending` and plays next even if a pause comes in between. Silence is
/// never counted.
struct Pcm {
    queue: Arc<Mutex<Queue>>,
    clock: Arc<SampleClock>,
    pending: Option<f32>,
}

impl Iterator for Pcm {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.pending.take() {
            return Some(right);
        }
        if self.clock.paused() {
            return Some(0.0);
        }
        let frame = lock(&self.queue).frames.pop_front();
        let Some([left, right]) = frame else {
            return Some(0.0);
        };
        self.clock.advance(u64::from(CHANNELS));
        self.pending = Some(right);
        Some(left)
    }
}

impl Source for Pcm {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> NonZero<u16> {
        NonZero::new(CHANNELS).expect("two channels")
    }

    fn sample_rate(&self) -> NonZero<u32> {
        NonZero::new(RATE).expect("48 kHz")
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

pub struct Sink {
    _stream: MixerDeviceSink,
    player: rodio::Player,
    queue: Arc<Mutex<Queue>>,
    clock: Arc<SampleClock>,
}

impl Sink {
    /// Open the default output device and start a silent stream whose
    /// clock begins at `start`. `None` when there is no usable device.
    pub fn open(start: Duration) -> Option<Sink> {
        // Tests and headless boxes opt out, the player then runs on the
        // wall clock.
        if std::env::var_os("LUMEN_NO_AUDIO").is_some() {
            return None;
        }
        let stream = match DeviceSinkBuilder::open_default_sink() {
            Ok(s) => s,
            Err(e) => {
                log::warn!("no audio output: {e}");
                return None;
            }
        };
        let queue = Arc::new(Mutex::new(Queue::default()));
        let clock = Arc::new(SampleClock::new(start, RATE, CHANNELS));
        let player = rodio::Player::connect_new(stream.mixer());
        player.append(Pcm {
            queue: queue.clone(),
            clock: clock.clone(),
            pending: None,
        });
        Some(Sink {
            _stream: stream,
            player,
            queue,
            clock,
        })
    }

    /// Queue interleaved stereo samples. A trailing odd sample is dropped
    /// so frames stay whole.
    pub fn feed(&self, chunk: Vec<f32>) {
        lock(&self.queue)
            .frames
            .extend(chunk.as_chunks::<2>().0.iter().copied());
    }

    /// Feed from `rx` on a thread until it closes or the feeder drops.
    pub fn feeder(&self, rx: Receiver<Vec<f32>>) -> std::io::Result<Feeder> {
        Feeder::start(self.queue.clone(), rx)
    }

    /// Interleaved samples waiting to play. The feeder stops pulling from
    /// ffmpeg when this grows past a few hundred milliseconds.
    pub fn queued(&self) -> usize {
        lock(&self.queue).frames.len() * CHANNELS as usize
    }

    /// Drop every queued frame. A right sample already pending still plays.
    pub fn clear(&self) {
        lock(&self.queue).frames.clear();
    }

    pub fn set_volume(&self, v: f32) {
        self.player.set_volume(v.clamp(0.0, 1.0));
    }

    pub fn pause(&self) {
        self.clock.pause();
    }

    pub fn play(&self) {
        self.clock.resume();
    }

    pub fn clock(&self) -> Arc<SampleClock> {
        self.clock.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm(frames: &[[f32; 2]]) -> (Pcm, Arc<SampleClock>) {
        let queue = Arc::new(Mutex::new(Queue::default()));
        queue.lock().unwrap().frames.extend(frames.iter().copied());
        let clock = Arc::new(SampleClock::new(Duration::ZERO, RATE, CHANNELS));
        let pcm = Pcm {
            queue,
            clock: clock.clone(),
            pending: None,
        };
        (pcm, clock)
    }

    fn frames(n: u32) -> Duration {
        Duration::from_secs_f64(f64::from(n) / f64::from(RATE))
    }

    #[test]
    fn pcm_source_plays_whole_frames_and_counts_only_real_audio() {
        let (mut pcm, clock) = pcm(&[[0.5, -0.5]]);
        assert_eq!(pcm.next(), Some(0.5));
        assert_eq!(clock.now(), frames(1), "counted when popped");
        assert_eq!(pcm.next(), Some(-0.5));
        assert_eq!(pcm.next(), Some(0.0), "silence when dry");
        assert_eq!(pcm.next(), Some(0.0));
        assert_eq!(clock.now(), frames(1), "silence is not counted");
        clock.pause();
        assert_eq!(pcm.next(), Some(0.0));
        assert_eq!(clock.now(), frames(1));
    }

    #[test]
    fn pause_mid_frame_plays_the_pending_right_sample_first() {
        let (mut pcm, clock) = pcm(&[[0.1, 0.2], [0.3, 0.4]]);
        assert_eq!(pcm.next(), Some(0.1));
        clock.pause();
        assert_eq!(pcm.next(), Some(0.2), "the frame finishes");
        assert_eq!(clock.now(), frames(1), "the frame was already counted");
        assert_eq!(pcm.next(), Some(0.0), "then silence");
        assert_eq!(clock.now(), frames(1));
        clock.resume();
        assert_eq!(pcm.next(), Some(0.3), "left stays left after resume");
        assert_eq!(pcm.next(), Some(0.4));
        assert_eq!(clock.now(), frames(2));
    }

    #[test]
    fn the_feeder_fills_the_device_queue_without_tick() {
        let (mut pcm, _clock) = pcm(&[]);
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(4);
        let feeder = Feeder::start(pcm.queue.clone(), rx).unwrap();
        // More than AHEAD in total, so the feeder must wait for the device.
        let total = AHEAD * 2;
        // Never zero, so a sample is told apart from the silence of a dry queue.
        let sent: Vec<f32> = (1..=total).map(|i| i as f32).collect();
        let chunks: Vec<Vec<f32>> = sent.chunks(960).map(<[f32]>::to_vec).collect();
        let sender = std::thread::spawn(move || {
            for c in chunks {
                tx.send(c).unwrap();
            }
        });
        let mut got = Vec::with_capacity(total);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while got.len() < total && std::time::Instant::now() < deadline {
            match pcm.next().unwrap() {
                0.0 => std::thread::sleep(Duration::from_micros(50)),
                s => got.push(s),
            }
        }
        sender.join().unwrap();
        assert_eq!(got, sent, "every sample arrives in order");
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        while !feeder.done() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(feeder.done(), "done once the stream closed");
    }

    #[test]
    fn the_feeder_thread_exits_on_stop_and_lets_go_of_the_stream() {
        let (pcm, _clock) = pcm(&[]);
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(1);
        let feeder = Feeder::start(pcm.queue.clone(), rx).unwrap();
        tx.send(vec![0.5, 0.5]).unwrap();
        feeder.stop.store(true, Ordering::Relaxed);
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        let finished = || feeder.thread.as_ref().unwrap().is_finished();
        while !finished() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(
            finished(),
            "the thread exits while the stream is still open"
        );
        assert!(!feeder.done(), "a stop is not the end of the sound");
        drop(feeder);
        assert!(tx.send(vec![0.0, 0.0]).is_err(), "the receiver is gone");
    }

    #[test]
    fn a_stream_that_closes_with_no_chunk_ends_the_feeder() {
        let (pcm, _clock) = pcm(&[]);
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(1);
        drop(tx);
        let feeder = Feeder::start(pcm.queue.clone(), rx).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        while !feeder.done() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(feeder.done(), "an empty stream is the end of the sound");
        assert!(lock(&pcm.queue).frames.is_empty());
    }
}
