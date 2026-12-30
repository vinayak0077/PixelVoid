// Fixed-scale block tracking on a reduced grayscale review stream.
// Match against the original template to avoid accumulating template drift.
use crate::{
    media::{ff, Event, Media},
    selection::{ms, Key, Region, MAX_KEYS},
};
use std::{
    io::Read,
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
        Arc,
    },
};

struct Template {
    offsets: Vec<(usize, i32)>,
    mean: i32,
    contrast: i32,
}
impl Template {
    fn new(
        data: &[u8],
        stride: usize,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
    ) -> Result<Self, String> {
        let mut offsets = vec![];
        let step = ((w * h) as f64 / 576.).sqrt().ceil().max(1.) as usize;
        for j in (0..h).step_by(step) {
            for i in (0..w).step_by(step) {
                let k = j * stride + i;
                offsets.push((k, data[y * stride + x + k] as i32))
            }
        }
        let mean = offsets.iter().map(|p| p.1).sum::<i32>() / offsets.len() as i32;
        let contrast =
            offsets.iter().map(|p| (p.1 - mean).abs()).sum::<i32>() / offsets.len() as i32;
        if contrast < 5 {
            return Err("Too little detail. Include the logo edges in the box.".into());
        }
        Ok(Self {
            offsets,
            mean,
            contrast,
        })
    }
    // One Lucas-Kanade translation step around the integer match.
    fn refine(&self, frame: &[u8], start: usize, stride: usize) -> (f32, f32) {
        let bias = self
            .offsets
            .iter()
            .map(|&(i, v)| frame[start + i] as f32 - v as f32)
            .sum::<f32>()
            / self.offsets.len() as f32;
        let (mut xx, mut xy, mut yy, mut xt, mut yt) = (0., 0., 0., 0., 0.);
        for &(i, v) in &self.offsets {
            let q = start + i;
            if q < stride
                || q + stride >= frame.len()
                || q % stride == 0
                || q % stride == stride - 1
            {
                continue;
            }
            let gx = (frame[q + 1] as f32 - frame[q - 1] as f32) * 0.5;
            let gy = (frame[q + stride] as f32 - frame[q - stride] as f32) * 0.5;
            let d = v as f32 + bias - frame[q] as f32;
            xx += gx * gx;
            xy += gx * gy;
            yy += gy * gy;
            xt += gx * d;
            yt += gy * d;
        }
        let det = xx * yy - xy * xy;
        if det <= 0.001 * (xx + yy).powi(2) {
            return (0., 0.);
        }
        (
            ((yy * xt - xy * yt) / det).clamp(-0.5, 0.5),
            ((xx * yt - xy * xt) / det).clamp(-0.5, 0.5),
        )
    }
    fn score(&self, data: &[u8], start: usize) -> i32 {
        let n = self.offsets.len() as i32;
        let shift = self
            .offsets
            .iter()
            .map(|p| data[start + p.0] as i32)
            .sum::<i32>()
            / n
            - self.mean;
        let error = self
            .offsets
            .iter()
            .map(|&(i, v)| (data[start + i] as i32 - v - shift).abs())
            .sum::<i32>();
        error * 16 / n + shift.abs() * 2
    }
}
// Use a dispersed subset of the original template to shortlist wide jumps.
// Full-resolution scoring and a second observation are both required.
fn jump_candidates(
    t: &Template,
    frame: &[u8],
    sw: usize,
    limit: [usize; 2],
    pos: [usize; 2],
    stop: &AtomicBool,
) -> Vec<(i32, usize, usize)> {
    let mut heap = std::collections::BinaryHeap::new();
    let samples: Vec<_> = (0..24)
        .map(|k| t.offsets[k * t.offsets.len() / 24])
        .collect();
    let [x, y] = pos;
    for j in y.saturating_sub(72)..=(y + 72).min(limit[1]) {
        if stop.load(Ordering::Relaxed) {
            return vec![];
        }
        for i in x.saturating_sub(72)..=(x + 72).min(limit[0]) {
            if x.abs_diff(i) <= 20 && y.abs_diff(j) <= 20 {
                continue;
            }
            let start = j * sw + i;
            let delta = |&(k, v): &(usize, i32)| frame[start + k] as i32 - v;
            let bias = samples.iter().map(delta).sum::<i32>() / 24;
            let score =
                samples.iter().map(|a| (delta(a) - bias).abs()).sum::<i32>() + bias.abs() * 3;
            let item = (score, i, j);
            if heap.len() < 64 {
                heap.push(item)
            } else if heap.peek().is_some_and(|p| item < *p) {
                heap.pop();
                heap.push(item)
            }
        }
    }
    heap.into_iter()
        .map(|(_, x, y)| (t.score(frame, y * sw + x), x, y))
        .collect()
}
fn cut(a: &[u8], b: &[u8]) -> bool {
    let mut total = 0;
    let mut large = 0;
    let mut n = 0;
    for (&p, &q) in a.iter().zip(b).step_by((a.len() / 2048).max(1)) {
        let d = p.abs_diff(q) as usize;
        total += d;
        large += usize::from(d > 42);
        n += 1;
    }
    total > n * 52 && large * 10 > n * 6
}
fn stabilize(keys: &mut Vec<Key>) {
    // Suppress one-sample, one-pixel reversals. Keep deliberate corners.
    let raw = keys.clone();
    for i in 1..keys.len() - 1 {
        for axis in 1..=2 {
            let a = raw[i - 1][axis];
            let b = raw[i + 1][axis];
            if a == b && raw[i][axis].abs_diff(a) <= 1 {
                keys[i][axis] = a
            }
        }
    }
    let mut out: Vec<Key> = vec![];
    for &k in keys.iter() {
        if out.len() >= 2 {
            let a = out[out.len() - 2];
            let b = out[out.len() - 1];
            if (1..=2).all(|i| {
                (b[i] as i64 - a[i] as i64) * (k[0] - a[0]) as i64
                    == (k[i] as i64 - a[i] as i64) * (b[0] - a[0]) as i64
            }) {
                out.pop();
            }
        }
        out.push(k);
    }
    *keys = out;
}
// Extrapolate only from repeated, consistent translations. An extended
// search still uses the original template and stops immediately at a cut.
fn steady(keys: &[Key]) -> bool {
    if keys.len() < 5 {
        return false;
    }
    let tail = &keys[keys.len() - 5..];
    (1..=2).all(|axis| {
        let last = tail[4][axis] as i64 - tail[3][axis] as i64;
        tail.windows(2).all(|p| {
            p[1][0].saturating_sub(p[0][0]) == 100
                && (p[1][axis] as i64 - p[0][axis] as i64 - last).abs() <= 1
        })
    })
}

// Reproject the original samples, never the last match. Coordinates are
// relative to the translated box so pose changes cannot accumulate blur.
struct Pattern {
    offsets: Vec<(i32, i32, i32)>,
    minx: i32,
    maxx: i32,
    miny: i32,
    maxy: i32,
    mean: i32,
}
impl Pattern {
    fn new(template: &Template, stride: usize, w: usize, h: usize, pose: [u32; 2]) -> Self {
        let [a, b] = crate::selection::similarity(pose);
        let (cx, cy) = ((w - 1) as f32 / 2., (h - 1) as f32 / 2.);
        let mut p = Self {
            offsets: Vec::with_capacity(template.offsets.len()),
            minx: 0,
            maxx: 0,
            miny: 0,
            maxy: 0,
            mean: template.mean,
        };
        for &(k, val) in &template.offsets {
            let (u, v) = ((k % stride) as f32 - cx, (k / stride) as f32 - cy);
            let x = (cx + a * u - b * v).round() as i32;
            let y = (cy + b * u + a * v).round() as i32;
            p.minx = p.minx.min(x);
            p.maxx = p.maxx.max(x);
            p.miny = p.miny.min(y);
            p.maxy = p.maxy.max(y);
            p.offsets.push((x, y, val));
        }
        p
    }
    fn score(&self, frame: &[u8], sw: usize, x: usize, y: usize) -> i32 {
        let (x, y) = (x as i32, y as i32);
        if x + self.minx < 0
            || y + self.miny < 0
            || x + self.maxx >= sw as i32
            || y + self.maxy >= (frame.len() / sw) as i32
        {
            return 100000;
        }
        let sample = |u: i32, v: i32| frame[(y + v) as usize * sw + (x + u) as usize] as i32;
        let n = self.offsets.len() as i32;
        let bias = self
            .offsets
            .iter()
            .map(|&(u, v, _)| sample(u, v))
            .sum::<i32>()
            / n
            - self.mean;
        let e = self
            .offsets
            .iter()
            .map(|&(u, v, c)| (sample(u, v) - c - bias).abs())
            .sum::<i32>();
        16 * e / n + 2 * bias.abs()
    }
}
fn refine_pose(
    template: &Template,
    frame: &[u8],
    sw: usize,
    tw: usize,
    th: usize,
    pose: [u32; 2],
    seed: (i32, usize, usize),
) -> ((i32, usize, usize), [u32; 2]) {
    let mut best = seed;
    let mut result = pose;
    for scale in [pose[0] - 5, pose[0], pose[0] + 5] {
        for angle in [pose[1].saturating_sub(5), pose[1], pose[1] + 5] {
            if !(70..=130).contains(&scale) || angle > 180 || [scale, angle] == pose {
                continue;
            }
            let pattern = Pattern::new(template, sw, tw, th, [scale, angle]);
            for y in seed.2.saturating_sub(3)..=(seed.2 + 3).min(frame.len() / sw - th) {
                for x in seed.1.saturating_sub(3)..=(seed.1 + 3).min(sw - tw) {
                    let score = pattern.score(frame, sw, x, y);
                    if score + if result == pose { 10 } else { 0 } < best.0 {
                        best = (score, x, y);
                        result = [scale, angle];
                    }
                }
            }
        }
    }
    (best, result)
}

pub fn track(
    m: Media,
    r: Region,
    at: f32,
    tx: SyncSender<Event>,
    stop: Arc<AtomicBool>,
) -> Result<Event, String> {
    track_mode(m, r, at, tx, stop, false)
}
pub fn track_mode(
    m: Media,
    r: Region,
    at: f32,
    tx: SyncSender<Event>,
    stop: Arc<AtomicBool>,
    adaptive: bool,
) -> Result<Event, String> {
    let start = ms(at);
    let end = r.motion.end.unwrap_or(ms(m.duration)).min(ms(m.duration));
    if start < r.motion.start || end <= start.saturating_add(100) {
        return Err("Start inside the region range with more than 0.1 s remaining.".into());
    }
    let [x, y, w, h] = r.at(at);
    let scale = (960. / m.w.max(m.h) as f32).min(1.);
    let sw = (m.w as f32 * scale).round() as usize;
    let sh = (m.h as f32 * scale).round() as usize;
    let sx = sw as f32 / m.w as f32;
    let sy = sh as f32 / m.h as f32;
    let tw = (w as f32 * sx).round() as usize;
    let th = (h as f32 * sy).round() as usize;
    if tw < 6 || th < 6 || tw > sw || th > sh {
        return Err("Track a larger mark (at least 6 × 6 review pixels).".into());
    }
    let mut px = ((x as f32 * sx).round() as usize).min(sw - tw);
    let mut py = ((y as f32 * sy).round() as usize).min(sh - th);
    if adaptive && (!r.treatment.is_some_and(|v| v.ai) || tw.min(th) < 12) {
        return Err("Use LaMa with at least 12 × 12 review pixels.".into());
    }
    let initial = (px, py);
    let mut motion = r.motion.clone();
    motion.clear_alignment();
    let mut keys: Vec<_> = motion
        .keys
        .iter()
        .copied()
        .filter(|k| k[0] < start)
        .collect();
    if keys.len() + 2 > MAX_KEYS {
        return Err("Track full. Remove keys first.".into());
    }
    if keys.is_empty() {
        motion.start = start
    }
    let mut child = ff()
        .args([
            "-v",
            "error",
            "-threads",
            "2",
            "-filter_threads",
            "1",
            "-ss",
            &at.to_string(),
            "-i",
        ])
        .arg(&m.path)
        .args([
            "-map",
            "0:v:0",
            "-an",
            "-vf",
            &format!("fps=10:round=up,scale={sw}:{sh}:flags=bilinear,format=gray"),
            "-t",
            &format!("{:.3}", (end - start).min(48000) as f32 / 1000.),
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut pipe = child.stdout.take().unwrap();
    let result = (|| {
        let mut last = vec![0; sw * sh];
        let mut frame = last.clone();
        pipe.read_exact(&mut last)
            .map_err(|_| "No frame to track at this time")?;
        let template = Template::new(&last, sw, px, py, tw, th)?;
        let mut points = vec![[start, x, y]];
        let mut pose = [100, 90];
        let mut poses = vec![[start, 100, 90]];
        motion.poses = Default::default();
        let mut reason = "End of range";
        let mut boundary = end;
        let mut candidates = Vec::with_capacity(49 * 49);
        let mut lost: Option<u32> = None;
        let mut jump: Option<(Key, usize, usize)> = None;
        let mut pending: Vec<(Key, usize, usize)> = Vec::with_capacity(3);
        let (mut vx, mut vy) = (0i32, 0i32);
        for n in 1..=480u32 {
            if stop.load(Ordering::Relaxed) {
                return Ok(Event::End);
            }
            let t = start.saturating_add(100 * n);
            if t >= end {
                break;
            }
            if n == 480 || points.len() + keys.len() >= MAX_KEYS {
                boundary = t;
                reason = "Tracking limit";
                break;
            }
            if pipe.read_exact(&mut frame).is_err() {
                boundary = t;
                reason = "End of stream";
                break;
            }
            if cut(&last, &frame) {
                boundary = t;
                reason = "Scene change";
                break;
            }
            // Predict only the centre of a bounded search. Never learn from an occluder.
            let elapsed = (t - points.last().unwrap()[0]) / 100;
            let extended = steady(&points);
            let timeout = if extended { 3300 } else { 700 };
            let long = lost.is_some_and(|first| t - first >= 700);
            let reach = if extended {
                160
            } else if lost.is_none() {
                72
            } else {
                48
            };
            let predict = |pos: usize, v: i32, max: usize| {
                (pos as i32 + (v * elapsed as i32).clamp(-reach, reach)).clamp(0, max as i32)
                    as usize
            };
            // After four consistent movements, include the next predicted
            // location while retaining the original search for sudden stops.
            let lead = (extended && (vx.abs() > 8 || vy.abs() > 8)) || vx.abs().max(vy.abs()) > 20;
            let trial_jump = jump.take();
            let (cx, cy) = if let Some((_, a, b)) = trial_jump {
                (
                    (2 * a).saturating_sub(px).min(sw - tw),
                    (2 * b).saturating_sub(py).min(sh - th),
                )
            } else if lost.is_some() || lead {
                (predict(px, vx, sw - tw), predict(py, vy, sh - th))
            } else {
                (px, py)
            };
            let radius = if lost.is_some() { 24 } else { 20 };
            candidates.clear();
            let range = |center: usize, old: usize, max: usize| {
                let include = if lead && lost.is_none() && trial_jump.is_none() {
                    old
                } else {
                    center
                };
                center.min(include).saturating_sub(radius)..=(center.max(include) + radius).min(max)
            };
            let pattern =
                (adaptive && pose != [100, 90]).then(|| Pattern::new(&template, sw, tw, th, pose));
            for j in range(cy, py, sh - th) {
                if stop.load(Ordering::Relaxed) {
                    return Ok(Event::End);
                }
                for i in range(cx, px, sw - tw) {
                    let score = if let Some(p) = &pattern {
                        p.score(&frame, sw, i, j)
                    } else {
                        template.score(&frame, j * sw + i)
                    };
                    candidates.push((score, i, j));
                }
            }
            let threshold = 16 * (template.contrast * 3 / 4).clamp(6, 35) + 20;
            let mut wide = false;
            if trial_jump.is_none()
                && lost.is_none()
                && pose == [100, 90]
                && template.contrast >= 10
                && candidates.iter().all(|v| v.0 > threshold)
            {
                let more =
                    jump_candidates(&template, &frame, sw, [sw - tw, sh - th], [px, py], &stop);
                if stop.load(Ordering::Relaxed) {
                    return Ok(Event::End);
                }
                if more.iter().any(|v| v.0 <= threshold / 2) {
                    candidates.extend(more);
                    wide = true;
                }
            }
            let &seed = candidates
                .iter()
                .min_by_key(|&&(c, i, j)| {
                    c + if wide {
                        0
                    } else {
                        (i.abs_diff(cx) + j.abs_diff(cy)) as i32
                    }
                })
                .unwrap();
            let ((score, bx, by), trial) = if adaptive {
                refine_pose(&template, &frame, sw, tw, th, pose, seed)
            } else {
                (seed, pose)
            };
            if trial != pose {
                let chosen = Pattern::new(&template, sw, tw, th, trial);
                for (c, i, j) in &mut candidates {
                    *c = chosen.score(&frame, sw, *i, *j)
                }
            }
            // Compare spatially separate peaks without the distance prior.
            let ambiguous = candidates.iter().any(|&(c, i, j)| {
                (i.abs_diff(bx) > 3 || j.abs_diff(by) > 3) && c <= score + 16 + score / 8
            });

            let reliable = !ambiguous
                && score
                    <= if long {
                        threshold / 2
                    } else if lost.is_some() {
                        threshold * 2 / 3
                    } else {
                        threshold
                    };
            std::mem::swap(&mut last, &mut frame);
            if n % 5 == 0 {
                let _ = tx.try_send(Event::Tracking(t));
            }
            if let Some((first, ix, iy)) = trial_jump {
                if !reliable
                    || score > threshold * 2 / 3
                    || bx.abs_diff(cx) > 8
                    || by.abs_diff(cy) > 8
                    || (bx as i32 + px as i32 - 2 * ix as i32).abs() > 8
                    || (by as i32 + py as i32 - 2 * iy as i32).abs() > 8
                    || points.len() + keys.len() + 2 > MAX_KEYS
                {
                    boundary = first[0];
                    reason = "Unconfirmed large movement";
                    break;
                }
                points.push(first);
                if adaptive {
                    poses.push([first[0], pose[0], pose[1]])
                }
                px = ix;
                py = iy;
            }
            if !reliable || lost.is_some() && (bx.abs_diff(cx) > 12 || by.abs_diff(cy) > 12) {
                pending.clear();
                let first = *lost.get_or_insert(t);
                if t - first >= timeout {
                    reason = "Lost or ambiguous match";
                    break;
                }
                continue;
            }

            let (fx, fy) = if scale < 1. && !adaptive {
                template.refine(&last, by * sw + bx, sw)
            } else {
                (0., 0.)
            };
            let dx = (bx as f32 + fx - initial.0 as f32) / sx;
            let dy = (by as f32 + fy - initial.1 as f32) / sy;
            let nx = (x as f32 + dx).round().clamp(0., (m.w - w) as f32) as u32;
            let ny = (y as f32 + dy).round().clamp(0., (m.h - h) as f32) as u32;
            let key = [t, nx, ny];
            if wide {
                if score > threshold / 2 || trial != pose {
                    lost = Some(t);
                } else {
                    jump = Some((key, bx, by));
                }
                continue;
            }
            if let Some(first) = lost {
                if t - first > timeout {
                    reason = "Tracking timeout";
                    break;
                }
                let prolonged = extended && t - first >= 1700;
                if let Some(&(_, ix, iy)) = pending.last() {
                    let tolerance = if prolonged {
                        2
                    } else if long {
                        3
                    } else {
                        5
                    };
                    if (bx as i32 - ix as i32 - vx).abs() > tolerance
                        || (by as i32 - iy as i32 - vy).abs() > tolerance
                    {
                        pending.clear();
                    }
                }
                let needed = if prolonged {
                    5
                } else if long && extended {
                    3
                } else {
                    2
                };
                if pending.len() + 1 < needed {
                    pending.push((key, bx, by));
                    continue;
                }
                if points.len() + keys.len() + pending.len() + 1 > MAX_KEYS
                    || !motion.protect(first, pending[0].0[0])
                {
                    reason = "Tracking limit";
                    break;
                }
                for (prev, ix, iy) in pending.drain(..) {
                    points.push(prev);
                    px = ix;
                    py = iy;
                }
                lost = None;
            }
            vx = bx as i32 - px as i32;
            vy = by as i32 - py as i32;
            px = bx;
            py = by;
            if adaptive {
                pose = trial;
                poses.push([t, pose[0], pose[1]]);
            }
            points.push(key);
        }
        if let Some((first, _, _)) = jump {
            boundary = first[0];
            reason = "Unconfirmed large movement";
        }
        if let Some(first) = lost {
            boundary = first;
            if reason == "End of range" {
                reason = "Unconfirmed match"
            }
        }
        if points.len() < 2 {
            return Err(format!("{reason} near the start. Try a clearer frame."));
        }
        if adaptive {
            motion.poses = Arc::new(poses);
        }
        stabilize(&mut points);
        keys.extend(points);
        motion.keys = Arc::new(keys);
        motion.end = Some(boundary);
        Ok(Event::Tracked(
            motion,
            format!("{reason} at {:.2} s", boundary as f32 / 1000.),
        ))
    })();
    drop(pipe);
    let _ = child.kill();
    let _ = child.wait();
    result
}

#[test]
fn fractional_translation() {
    let image = |dx: f32, dy: f32| -> Vec<u8> {
        (0..1024)
            .map(|i| {
                let x = (i % 32) as f32 - dx;
                let y = (i / 32) as f32 - dy;
                (128.
                    + 45. * (x * std::f32::consts::PI / 6.).sin()
                    + 40. * (y * std::f32::consts::PI / 6.).cos())
                .round() as u8
            })
            .collect()
    };
    let template = Template::new(&image(0., 0.), 32, 4, 4, 24, 24).unwrap();
    let (x, y) = template.refine(&image(0.3, -0.2), 132, 32);
    assert!((x - 0.3).abs() < 0.04 && (y + 0.2).abs() < 0.04);
}

// Estimate translation from visible surroundings only. The mark itself may
// move independently. Absolute reference matches prevent accumulated drift.
fn match_surroundings(
    frame: &[u8],
    reference: &[u8],
    size: [usize; 2],
    rect: [usize; 4],
    prior: [i32; 2],
    radius: i32,
) -> Result<[f32; 2], &'static str> {
    let [sw, sh] = size;
    let [x, y, w, h] = rect;
    let pad = 14;
    let left = x.saturating_sub(pad);
    let top = y.saturating_sub(pad);
    let right = (x + w + pad).min(sw);
    let bottom = (y + h + pad).min(sh);
    let rw = right - left;
    let rh = bottom - top;
    let mut template = Template {
        offsets: Vec::with_capacity(384),
        mean: 0,
        contrast: 0,
    };
    // Sample the visible ring only. The interior can contain arbitrary foreground.
    let step = ((((rw + rh) * pad * 2) as f64 / 384.).sqrt().ceil() as usize).max(1);
    for j in (top..bottom).step_by(step) {
        for i in (left..right).step_by(step) {
            if (x.saturating_sub(2)..x + w + 2).contains(&i)
                && (y.saturating_sub(2)..y + h + 2).contains(&j)
            {
                continue;
            }
            template
                .offsets
                .push(((j - top) * sw + i - left, frame[j * sw + i] as i32));
        }
    }
    let n = template.offsets.len() as i32;
    if n < 36 {
        return Err("Insufficient visible border");
    }
    template.mean = template.offsets.iter().map(|p| p.1).sum::<i32>() / n;
    template.contrast = template
        .offsets
        .iter()
        .map(|p| (p.1 - template.mean).abs())
        .sum::<i32>()
        / n;
    if template.contrast < 6 {
        return Err("Low background detail");
    }
    let mut best = (i32::MAX, 0, 0);
    let mut scores = Vec::with_capacity((2 * radius + 1).pow(2) as usize);
    for dy in (prior[1] - radius).max(-(top as i32))..=(prior[1] + radius).min((sh - bottom) as i32)
    {
        for dx in
            (prior[0] - radius).max(-(left as i32))..=(prior[0] + radius).min((sw - right) as i32)
        {
            let start = (top as i32 + dy) as usize * sw + (left as i32 + dx) as usize;
            let score = template.score(reference, start);
            scores.push((score, dx, dy));
            if score < best.0 {
                best = (score, dx, dy)
            }
        }
    }
    let (score, dx, dy) = best;
    if score > 16 * (template.contrast * 2 / 3).clamp(5, 25) {
        return Err("Background mismatch");
    }
    if scores
        .iter()
        .any(|&(s, i, j)| s <= score + 12 && (i.abs_diff(dx) > 2 || j.abs_diff(dy) > 2))
    {
        return Err("Ambiguous background");
    }
    let start = (top as i32 + dy) as usize * sw + (left as i32 + dx) as usize;
    let (fx, fy) = template.refine(reference, start, sw);
    Ok([dx as f32 + fx, dy as f32 + fy])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alignment {
    Translation,
    Similarity,
    Perspective,
}
pub fn align(
    m: Media,
    r: Region,
    tx: SyncSender<Event>,
    stop: Arc<AtomicBool>,
    mode: Alignment,
) -> Result<Event, String> {
    let warp = mode != Alignment::Translation;
    let projective = mode == Alignment::Perspective;
    let mut motion = r.motion.clone();
    let t = motion.reference.ok_or("Select a clean frame first")?;
    let start = motion.start;
    let end = motion.end.unwrap_or(ms(m.duration)).min(ms(m.duration));
    if end.saturating_sub(start) < 200 || end - start > 48000 {
        return Err("Set In and Out to a shot between 0.2 and 48 seconds.".into());
    }
    if stop.load(Ordering::Relaxed) {
        return Ok(Event::End);
    }
    let scale = (960. / m.w.max(m.h) as f32).min(1.);
    let sw = (m.w as f32 * scale).round().max(1.) as usize;
    let sh = (m.h as f32 * scale).round().max(1.) as usize;
    let sx = sw as f32 / m.w as f32;
    let sy = sh as f32 / m.h as f32;
    let decoder = |at: u32| {
        let mut c = ff();
        c.args([
            "-v",
            "error",
            "-threads",
            "2",
            "-filter_threads",
            "1",
            "-ss",
            &format!("{:.3}", at as f64 / 1000.),
            "-i",
        ])
        .arg(&m.path)
        .args(["-map", "0:v:0", "-an"]);
        c
    };
    let filter = format!("scale={sw}:{sh}:flags=bilinear,format=gray");
    let output = decoder(t)
        .args(["-vf", &filter, "-frames:v", "1", "-f", "rawvideo", "pipe:1"])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() || output.stdout.len() != sw * sh {
        return Err("Cannot read clean frame".into());
    }
    let mut child = decoder(start)
        .args([
            "-vf",
            &format!("fps=10:round=up,{filter}"),
            "-t",
            &format!("{:.3}", (end - start) as f64 / 1000.),
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut pipe = child.stdout.take().unwrap();
    let result = (|| {
        let mut frame = vec![0; sw * sh];
        let mut last = frame.clone();
        let mut prior = [0, 0];
        let mut matrices = vec![];
        let mut fit = [0., 0., 1., 0., 0., 0., 1., 0., 0.];
        let mut vertical = vec![];
        let mut perspective = vec![];
        let mut keys = vec![];
        let mut reason = "Aligned";
        let mut boundary = end;
        for time in (start..end).step_by(100) {
            if stop.load(Ordering::Relaxed) {
                return Ok(Event::End);
            }
            if pipe.read_exact(&mut frame).is_err() {
                reason = "End of stream";
                boundary = time;
                break;
            }
            if time != start && cut(&last, &frame) {
                reason = "Scene change";
                boundary = time;
                break;
            }
            let [x, y, w, h] = motion.position(time, r.bounds);
            let rect = [
                (x as f32 * sx).round() as usize,
                (y as f32 * sy).round() as usize,
                (w as f32 * sx).round() as usize,
                (h as f32 * sy).round() as usize,
            ];
            let shift = if warp && !keys.is_empty() {
                Ok([fit[0] as f32, fit[1] as f32])
            } else {
                match_surroundings(
                    &frame,
                    &output.stdout,
                    [sw, sh],
                    rect,
                    prior,
                    if time == start { 32 } else { 12 },
                )
            };
            let [mut dx, mut dy] = match shift {
                Ok(v) => v,
                Err(e) => {
                    reason = e;
                    boundary = time;
                    break;
                }
            };
            if warp {
                if keys.is_empty() {
                    fit[0] = dx as f64;
                    fit[1] = dy as f64;
                }
                match register_patch(&frame, &output.stdout, [sw, sh], rect, fit, projective) {
                    Ok(p) => {
                        fit = p;
                        dx = p[0] as f32;
                        dy = p[1] as f32;
                    }
                    Err(e) => {
                        reason = e;
                        boundary = time;
                        break;
                    }
                }
            }
            let u = x as f32 + dx / sx;
            let v = y as f32 + dy / sy;
            if u < 0. || v < 0. || u > (m.w - w) as f32 || v > (m.h - h) as f32 {
                reason = "Frame edge";
                boundary = time;
                break;
            }
            if warp {
                if projective {
                    vertical.push([
                        time,
                        ((1. + fit[5]) * 100000.).round() as u32,
                        (fit[6] * 100000.).round() as u32,
                    ]);
                    perspective.push([
                        time,
                        ((1. + fit[7]) * 100000.).round() as u32,
                        ((1. + fit[8]) * 100000.).round() as u32,
                    ]);
                }
                matrices.push([
                    time,
                    (fit[2] * 100000.).round() as u32,
                    ((1. + fit[3]) * 100000.).round() as u32,
                ]);
            }
            let unit = if warp { 256. } else { 1. };
            keys.push([time, (u * unit).round() as u32, (v * unit).round() as u32]);
            prior = [dx.round() as i32, dy.round() as i32];
            if keys.len() % 5 == 0 {
                let _ = tx.try_send(Event::Tracking(time));
            }
            std::mem::swap(&mut frame, &mut last);
        }
        if keys.len() < 2 {
            return Err(format!(
                "{reason}. Choose a closer clean frame with distinctive detail around the mark."
            ));
        }
        if warp {
            simplify(&mut keys, 10.);
            simplify(
                &mut matrices,
                (8000. / r.bounds[2].max(r.bounds[3]) as f64).max(1.),
            );
        } else {
            stabilize(&mut keys);
        }
        if projective {
            let tol = (6000. / r.bounds[2].max(r.bounds[3]) as f64).max(1.);
            simplify(&mut vertical, tol);
            simplify(&mut perspective, tol);
        }
        motion.vertical = Arc::new(vertical);
        motion.perspective = Arc::new(perspective);
        motion.warp = Arc::new(matrices);
        let [_, _, w, h] = r.bounds;
        motion.source_keys = Arc::new(keys);
        if !motion.fits_source(m.w, m.h, w, h) {
            return Err(
                "Insufficient space for alignment. Shorten the range or choose another reference."
                    .into(),
            );
        }
        if boundary < end {
            motion.end = Some(boundary)
        }
        Ok(Event::Tracked(
            motion,
            format!("{reason} at {:.2} s", boundary as f32 / 1000.),
        ))
    })();
    drop(pipe);
    let _ = child.kill();
    let _ = child.wait();
    result
}

#[test]
fn alignment_rejects_flat_and_periodic_borders() {
    let mut flat = vec![88; 96 * 80];
    for j in 30..50 {
        flat[j * 96 + 37..j * 96 + 59].fill(230)
    }
    let check =
        |data: &[u8]| match_surroundings(data, data, [96, 80], [36, 29, 24, 22], [0, 0], 12);
    assert!(check(&flat).is_err());
    let stripes: Vec<_> = (0..96 * 80)
        .map(|i| if i % 8 < 4 { 25 } else { 170 })
        .collect();
    assert_eq!(check(&stripes).unwrap_err(), "Ambiguous background");
}

#[test]
fn alignment_ignores_interior_and_recovers_translation() {
    let pixels: Vec<u8> = (0..128 * 96)
        .map(|i| ((i * 23 + i / 128 * 79 + i % 128 * (i / 128) * 3) % 189) as u8)
        .collect();
    let mut current = pixels.clone();
    for y in 10..85 {
        for x in 10..115 {
            current[y * 128 + x] = pixels[(y + 4) * 128 + x - 7]
        }
    }
    for j in 32..64 {
        current[j * 128 + 40..j * 128 + 88].fill(240)
    }
    let [dx, dy] =
        match_surroundings(&current, &pixels, [128, 96], [40, 32, 48, 32], [0, 0], 12).unwrap();
    assert!((dx + 7.).abs() < 0.1 && (dy - 4.).abs() < 0.1);
}

// Fit a similarity transform or planar homography to a band outside the mask. The fifth
// parameter absorbs brightness changes without altering the output colours.
fn register_patch(
    current: &[u8],
    reference: &[u8],
    [sw, sh]: [usize; 2],
    [x, y, w, h]: [usize; 4],
    mut p: [f64; 9],
    projective: bool,
) -> Result<[f64; 9], &'static str> {
    let dim = if projective { 9 } else { 5 };
    if projective && (w < 12 || h < 12) {
        return Err("Use a larger area for perspective matching");
    }
    let (rw, rh) = (w.max(1) as f64, h.max(1) as f64);
    let cx = x as f64 + (w as f64 - 1.) * 0.5;
    let cy = y as f64 + (h as f64 - 1.) * 0.5;
    let step = ((w + h) / 90 + 1).min(8);
    let sample = |u: f64, v: f64| {
        let i = v as usize * sw + u as usize;
        let a = u.fract();
        let b = v.fract();
        let line = |k: usize| reference[k] as f64 * (1. - a) + reference[k + 1] as f64 * a;
        line(i) * (1. - b) + line(i + sw) * b
    };
    let mut converged = false;
    for pass in 0..12 {
        let mut mat = [[0f64; 10]; 9];
        let mut quadrants = [0usize; 4];
        let mut err = 0.;
        let mut n = 0;
        for j in (y.saturating_sub(14)..(y + h + 14).min(sh)).step_by(step) {
            for i in (x.saturating_sub(14)..(x + w + 14).min(sw)).step_by(step) {
                if (x.saturating_sub(2)..x + w + 2).contains(&i)
                    && (y.saturating_sub(2)..y + h + 2).contains(&j)
                {
                    continue;
                }
                let (rx, ry) = (i as f64 - cx, j as f64 - cy);
                let den = 1. + p[7] * rx / rw + p[8] * ry / rh;
                if den < 0.45 {
                    continue;
                }
                let du = (p[2] * rx - p[3] * ry) / den;
                let dv = if projective {
                    (p[5] * rx + p[6] * ry) / den
                } else {
                    p[3] * rx + p[2] * ry
                };
                let u = cx + p[0] + du;
                let v = cy + p[1] + dv;
                if u < 1. || v < 1. || u >= sw as f64 - 2. || v >= sh as f64 - 2. {
                    continue;
                }
                let d = current[j * sw + i] as f64 - sample(u, v) - p[4];
                let gx = (sample(u + 1., v) - sample(u - 1., v)) * 0.5;
                let gy = (sample(u, v + 1.) - sample(u, v - 1.)) * 0.5;
                if gx.abs() + gy.abs() > 3. {
                    quadrants[(rx >= 0.) as usize + 2 * (ry >= 0.) as usize] += 1;
                }
                let mut q = [
                    gx,
                    gy,
                    gx * rx + gy * ry,
                    gy * rx - gx * ry,
                    1.,
                    0.,
                    0.,
                    0.,
                    0.,
                    0.,
                ];
                if projective {
                    q[2] = gx * rx / den;
                    q[3] = -gx * ry / den;
                    q[5] = gy * rx / den;
                    q[6] = gy * ry / den;
                    let slope = -(gx * du + gy * dv) / den;
                    q[7] = slope * rx / rw;
                    q[8] = slope * ry / rh;
                }
                q[dim] = d;
                let weight = 12. / d.abs().max(12.);
                for a in 0..dim {
                    for b in 0..=dim {
                        mat[a][b] += weight * q[a] * q[b]
                    }
                }
                err += d.abs();
                n += 1;
            }
        }
        if (projective && quadrants.iter().any(|&v| v < 8))
            || n < 64
            || mat[0][0] < n as f64
            || mat[1][1] < n as f64
        {
            return Err("Insufficient texture");
        }
        if pass == 11 || converged {
            if err / n as f64 > 10. || p[4].abs() > 32. {
                return Err("Background mismatch");
            }
            return Ok(p);
        }
        for k in 0..dim {
            let pivot = (k..dim)
                .max_by(|&i, &j| mat[i][k].abs().total_cmp(&mat[j][k].abs()))
                .unwrap();
            mat.swap(k, pivot);
            let div = mat[k][k];
            if div.abs() < 1e-6 {
                return Err("Ambiguous motion");
            }
            for j in k..=dim {
                mat[k][j] /= div
            }
            for i in 0..dim {
                if i != k {
                    let a = mat[i][k];
                    for j in k..=dim {
                        mat[i][j] -= a * mat[k][j]
                    }
                }
            }
        }
        // Verify residual once more after subpixel convergence.
        converged = (0..dim).all(|i| {
            mat[i][dim].abs()
                < match i {
                    0 | 1 => 0.001,
                    4 => 0.01,
                    _ => 0.001 / (rw + rh),
                }
        });
        for i in 0..dim {
            let limit = [3., 3., 0.04, 0.04, 10., 0.04, 0.04, 0.04, 0.04][i];
            p[i] += mat[i][dim].clamp(-limit, limit);
        }
        if p.iter().any(|v| !v.is_finite())
            || p[5].abs() > 0.25
            || (p[6] - 1.).abs() > 0.25
            || p[7].abs() > 0.25
            || p[8].abs() > 0.25
        {
            return Err("Perspective limit");
        }
        if !(0.75..=1.25).contains(&p[2]) || p[3].abs() > 0.25 {
            return Err("Zoom or rotation limit");
        }
    }
    unreachable!()
}

// Limit interpolation error in both axes while reducing FFmpeg expression size.
pub(crate) fn simplify(keys: &mut Vec<Key>, tolerance: f64) {
    if keys.len() < 3 {
        return;
    }
    let last = keys.len() - 1;
    let mut keep = vec![false; keys.len()];
    keep[0] = true;
    keep[last] = true;
    let mut segments = vec![(0, last)];
    while let Some((l, r)) = segments.pop() {
        let mut largest = tolerance;
        let mut split = None;
        for i in l + 1..r {
            let t = (keys[i][0] - keys[l][0]) as f64 / (keys[r][0] - keys[l][0]) as f64;
            for axis in 1..=2 {
                let e = (keys[i][axis] as f64
                    - ((1. - t) * keys[l][axis] as f64 + t * keys[r][axis] as f64))
                    .abs();
                if e > largest {
                    largest = e;
                    split = Some(i)
                }
            }
        }
        if let Some(i) = split {
            keep[i] = true;
            segments.extend([(l, i), (i, r)])
        }
    }
    let mut flags = keep.into_iter();
    keys.retain(|_| flags.next().unwrap());
}

#[test]
fn transform_simplification_preserves_turns() {
    let mut path = vec![
        [0, 100000, 100000],
        [100, 99000, 100999],
        [200, 98000, 102000],
        [300, 99000, 103000],
        [400, 100000, 104000],
    ];
    simplify(&mut path, 2.);
    assert_eq!(
        path,
        vec![
            [0, 100000, 100000],
            [200, 98000, 102000],
            [400, 100000, 104000]
        ]
    );
}
#[test]
fn warp_padding_and_reset() {
    let mut path = crate::selection::Motion {
        reference: Some(10),
        source_keys: Arc::new(vec![[0, 256 * 15, 256 * 20]]),
        warp: Arc::new(vec![[0, 110000, 110000]]),
        ..Default::default()
    };
    assert!(path.fits_source(320, 180, 60, 30));
    assert!(!path.fits_source(78, 180, 60, 30));
    assert_eq!(path.source_unit(), 256);
    path.put([500, 10, 20]);
    assert!(path.warp.is_empty() && path.source_keys.is_empty());
    assert_eq!(path.reference, Some(10));
    assert_eq!(path.source_unit(), 1);
}

#[test]
fn perspective_requires_surrounding_detail() {
    let initial = [0., 0., 1., 0., 0., 0., 1., 0., 0.];
    let mut gray = vec![128; 100 * 100];
    for y in 30..70 {
        gray[y * 100 + 30..y * 100 + 70].fill(235)
    }
    let fit = |rect| register_patch(&gray, &gray, [100, 100], rect, initial, true);
    assert_eq!(fit([30, 30, 40, 40]), Err("Insufficient texture"));
    assert!(fit([30, 30, 10, 10]).is_err());
}
#[test]
fn perspective_margins_and_invalidation() {
    let mut path = crate::selection::Motion {
        reference: Some(10),
        source_keys: Arc::new(vec![[0, 256 * 20, 256 * 20]]),
        warp: Arc::new(vec![[0, 100000, 100000]]),
        vertical: Arc::new(vec![[0, 100000, 100000]]),
        perspective: Arc::new(vec![[0, 120000, 90000]]),
        ..Default::default()
    };
    let [px, py] = path.padding(80, 40);
    assert!(px >= 9 && py >= 5);
    assert!(path.fits_source(128, 96, 80, 40));
    assert!(!path.fits_source(105, 96, 80, 40));
    path.put([10, 40, 20]);
    assert!(path.vertical.is_empty() && path.perspective.is_empty() && path.warp.is_empty());
}

#[test]
fn extended_recovery_needs_continuous_motion() {
    let mut keys = vec![
        [0, 12, 80],
        [100, 16, 78],
        [200, 20, 76],
        [300, 24, 74],
        [400, 28, 72],
    ];
    assert!(!steady(&keys[..4]));
    assert!(steady(&keys));
    keys[2][0] = 190;
    assert!(!steady(&keys));
    keys[2] = [200, 32, 76];
    assert!(!steady(&keys));
}
