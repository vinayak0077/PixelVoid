// One page per open video, containing only source presentation times in microseconds.
use super::{err, ff, Media};
use std::{
    io::{BufRead, BufReader},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
const LIMIT: usize = 512;
#[derive(Clone, Default)]
pub struct FrameIndex(Arc<Mutex<Page>>);
#[derive(Default)]
struct Page {
    times: Vec<i64>,
    end: i64,
}

pub(super) fn timestamp(line: &str) -> Option<i64> {
    if !line.starts_with("[Parsed_showinfo_") {
        return None;
    }
    line.split_once(" pts:")?
        .1
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}
fn seconds(t: i64) -> f64 {
    t as f64 / 1_000_000.
}
fn neighbour(times: &[i64], at: f64, forward: bool) -> Option<i64> {
    // Compare in the same representation used by the playhead, but retain the
    // original integer timestamp for decoding and evaluating repair intervals.
    if forward {
        times
            .get(times.partition_point(|&p| seconds(p) <= at))
            .copied()
    } else {
        let i = times.partition_point(|&p| seconds(p) < at);
        i.checked_sub(1).map(|i| times[i])
    }
}

#[cfg(test)]
#[test]
fn repeated_timestamps_skip_equal_frames() {
    let times = [90000000000, 90000001000, 90000001000, 90000002000];
    assert_eq!(neighbour(&times, 90000.001, true), Some(times[3]));
    assert_eq!(neighbour(&times, 90000.001, false), Some(times[0]));
}
fn scan(m: &Media, start: f64, length: f64, stop: &AtomicBool) -> Result<Page, String> {
    let mut child = ff()
        .args([
            "-nostats",
            "-copyts",
            "-start_at_zero",
            "-ss",
            &format!("{start:.6}"),
            "-t",
            &format!("{length:.6}"),
            "-threads",
            "2",
            "-filter_threads",
            "1",
            "-i",
        ])
        .arg(&m.path)
        .args([
            "-map",
            "0:v:0",
            "-an",
            "-vf",
            "settb=AVTB,showinfo=checksum=0",
            "-frames:v",
            &LIMIT.to_string(),
            "-fps_mode",
            "passthrough",
            "-f",
            "null",
            "-",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(err)?;
    let log = child.stderr.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut page = Page::default();
        let times = &mut page.times;
        for line in BufReader::new(log).lines().map_while(Result::ok) {
            if let Some(t) = timestamp(&line) {
                if times.len() < LIMIT && t >= 0 && times.last().is_none_or(|&prev| t > prev) {
                    let duration = line
                        .split_once(" duration:")
                        .and_then(|(_, v)| v.split_whitespace().next()?.parse::<i64>().ok())
                        .unwrap_or(1000)
                        .max(1);
                    page.end = t.saturating_add(duration);
                    times.push(t)
                }
            }
        }
        page
    });
    while !reader.is_finished() && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(10));
    }
    if stop.load(Ordering::Relaxed) {
        let _ = child.kill();
    }
    let status = child.wait().map_err(err)?;
    let page = reader.join().map_err(|_| "Could not read frame times")?;
    if stop.load(Ordering::Relaxed) {
        return Err("Cancelled".into());
    }
    if !status.success() {
        return Err("FFmpeg could not decode source timestamps.".into());
    }
    Ok(page)
}

impl FrameIndex {
    // Some muxers report a duration shorter than the final presentation timestamp.
    pub fn extend_duration(&self, m: &mut Media) {
        let page = self.0.lock().unwrap();
        if page
            .times
            .last()
            .is_some_and(|&t| seconds(t) as f32 >= m.duration)
        {
            m.duration = m
                .duration
                .max(seconds(page.end) as f32)
                .max((seconds(*page.times.last().unwrap()) as f32).next_up());
        }
    }
    pub fn exact(&self, at: f32) -> f64 {
        let guard = self.0.lock().unwrap();
        let page = &guard.times;
        page.binary_search_by(|&p| (seconds(p) as f32).total_cmp(&at))
            .map(|i| seconds(page[i]))
            .unwrap_or_else(|_| at.to_string().parse().unwrap_or(at as f64))
    }
    #[allow(dead_code)]
    pub fn adjacent(
        &self,
        m: &Media,
        at: f32,
        forward: bool,
        stop: &AtomicBool,
    ) -> Result<f64, String> {
        self.step(m, self.exact(at), forward, stop)
    }
    pub fn step(
        &self,
        m: &Media,
        at: f64,
        forward: bool,
        stop: &AtomicBool,
    ) -> Result<f64, String> {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let at = (at * 1_000_000.).round() / 1_000_000.;
        {
            let guard = self.0.lock().unwrap();
            let page = &guard.times;
            if let (Some(&a), Some(&b)) = (page.first(), page.last()) {
                if at >= seconds(a) && at <= seconds(b) {
                    if let Some(t) = neighbour(page, at, forward) {
                        return Ok(seconds(t));
                    }
                }
            }
        }
        let cursor = at.max(0.);
        for span in [0.0625, 0.5, 3., 15., 120.] {
            if stop.load(Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            let start = (cursor - if forward && span > 0.5 { 0.05 } else { span }).max(0.);
            let end = cursor + if forward || span <= 0.5 { span } else { 0.05 };
            let page = scan(m, start, end - start, stop)?;
            if !forward && page.times.len() == LIMIT && seconds(page.times[LIMIT - 1]) < cursor {
                return Err("Too many frames in this seek window.".into());
            }
            if let Some(t) = neighbour(&page.times, at, forward) {
                *self.0.lock().unwrap() = page;
                return Ok(seconds(t));
            }
            if !forward && start == 0. {
                return Ok(0.);
            }
            if forward && m.duration > 0. && end >= m.duration as f64 {
                break;
            }
        }
        Err("No adjacent frame within 120 seconds.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cached_steps_do_not_launch_a_decoder() {
        let index = FrameIndex::default();
        index.0.lock().unwrap().times = vec![0, 41000, 172000];
        let m = Media {
            path: "nonexistent.mp4".into(),
            w: 64,
            h: 48,
            duration: 1.,
            still: false,
        };
        let stop = AtomicBool::new(false);
        assert_eq!(index.adjacent(&m, 0.041, true, &stop).unwrap(), 0.172);
        assert_eq!(index.adjacent(&m, 0.041, false, &stop).unwrap(), 0.);
    }
    #[test]
    fn adjacent_long_recording_frames_share_slider_value() {
        let a = 90_000_000_000i64;
        let times = [a, a + 1000, a + 2000, a + 3000];
        assert_eq!(seconds(a) as f32, seconds(a + 3000) as f32);
        assert_eq!(neighbour(&times, seconds(a + 1000), true), Some(a + 2000));
        assert_eq!(neighbour(&times, seconds(a + 1000), false), Some(a));
    }
    #[test]
    fn integer_pts_survive_rounded_log_times() {
        let p = timestamp("[Parsed_showinfo_1 @ a] n: 2 pts:90001526667 pts_time:90001.5").unwrap();
        assert_eq!(p, 90001526667);
        let page = [p - 33333, p, p + 33334];
        assert_eq!(neighbour(&page, seconds(p), true), Some(page[2]));
        assert_eq!(neighbour(&page, seconds(p), false), Some(page[0]));
        assert_eq!(timestamp("title: pts: 200"), None);
    }
}
