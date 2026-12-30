// A separate, bounded PCM stream keeps audio device calls out of the UI.
use super::*;
use std::sync::atomic::{AtomicU32, AtomicU8};
#[derive(Default)]
pub struct Monitor {
    pub volume: Arc<AtomicU8>,
    pub failed: Arc<AtomicBool>,
    pub position: Arc<AtomicU32>,
    pub started: bool,
    start: f64,
}
impl Monitor {
    pub fn frame(&mut self, m: &Media, at: f64, speed: f32, fps: u32, stop: Stop) {
        if !self.started {
            self.started = true;
            self.start = at;
            #[cfg(windows)]
            {
                let m = m.clone();
                let volume = self.volume.clone();
                let failed = self.failed.clone();
                let pos = self.position.clone();
                std::thread::spawn(move || {
                    if run(m, at, speed, fps, stop.clone(), volume, pos).is_err()
                        && !stop.load(Ordering::Relaxed)
                    {
                        failed.store(true, Ordering::Relaxed);
                    }
                });
            }
            #[cfg(not(windows))]
            {
                let _ = (m, stop, fps);
                self.failed.store(true, Ordering::Relaxed);
            }
        }
        self.position.store(
            ((at - self.start).max(0.) * 1000. / speed as f64) as u32,
            Ordering::Relaxed,
        );
    }
}
#[cfg(any(windows, test))]
fn timing(ms: u32, time: u32, speed: f32, fps: u32) -> std::cmp::Ordering {
    // Allow one displayed frame at the chosen rate plus a callback.
    if ms.abs_diff(time) <= (1000. / (fps as f32 * speed)).ceil() as u32 + 24 {
        std::cmp::Ordering::Equal
    } else {
        ms.cmp(&time)
    }
}
#[test]
fn audio_hold_resume_and_late_drop() {
    use std::cmp::Ordering::*;
    assert_eq!(timing(80, 0, 1., 30), Greater);
    assert_eq!(timing(80, 0, 1., 15), Equal);
    let timing = |m, t, s| self::timing(m, t, s, 15);
    assert_eq!(timing(120, 0, 1.), Greater);
    assert_eq!(timing(120, 0, 0.5), Equal);
    assert_eq!(timing(120, 0, 2.), Greater);
    assert_eq!(timing(120, 67, 1.), Equal);
    assert_eq!(timing(120, 320, 1.), Less);
    assert_eq!(timing(u32::MAX, u32::MAX - 4, 1.), Equal);
}
#[cfg(windows)]
fn run(
    m: Media,
    at: f64,
    speed: f32,
    fps: u32,
    stop: Stop,
    volume: Arc<AtomicU8>,
    pos: Arc<AtomicU32>,
) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Read;
    use tinyaudio::prelude::*;
    let mut child = pcm(&m, at, speed).spawn()?;
    let mut pipe = child.stdout.take().unwrap();
    let (tx, rx) = sync_channel::<(u32, [u8; 3840])>(6);
    std::thread::spawn(move || {
        let mut chunk = [0; 3840];
        let mut ms = 0u32;
        while pipe.read_exact(&mut chunk).is_ok() {
            if tx.send((ms, chunk)).is_err() {
                break;
            }
            ms = ms.saturating_add(20);
        }
    });
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let mut pending = Some(rx.recv_timeout(Duration::from_secs(3))?);
        let done = stop.clone();
        let _device = run_output_device(
            OutputDeviceParameters {
                channels_count: 2,
                sample_rate: 48000,
                channel_sample_count: 960,
            },
            move |out| {
                out.fill(0.);
                if done.load(Ordering::Relaxed) {
                    return;
                }
                let time = pos.load(Ordering::Relaxed);
                // Hold when video stalls. Discard late audio after a slow decode.
                loop {
                    let Some((ms, bytes)) = pending.take().or_else(|| rx.try_recv().ok()) else {
                        return;
                    };
                    if timing(ms, time, speed, fps) == std::cmp::Ordering::Greater {
                        pending = Some((ms, bytes));
                        return;
                    }
                    if timing(ms, time, speed, fps) == std::cmp::Ordering::Less {
                        continue;
                    }
                    let gain = volume.load(Ordering::Relaxed) as f32 / 3276800.;
                    for (s, p) in out.iter_mut().zip(bytes.chunks_exact(2)) {
                        *s = i16::from_le_bytes([p[0], p[1]]) as f32 * gain
                    }
                    break;
                }
            },
        )?;
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(30))
        }
        Ok(())
    })();
    let _ = child.kill();
    let _ = child.wait();
    result
}
