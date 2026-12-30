// Estimate the time-varying strength of an existing Unblend treatment.
use super::{coordinate, ff, install_graph, Event, Media};
use crate::selection::{ms, Bitmap, Key, Region, Treatment};
use std::{
    io::Read,
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
    },
};

fn measure(frame: &[u8], mask: &Bitmap, style: Treatment) -> Option<u32> {
    let (w, h) = (mask.w as usize, mask.h as usize);
    let stride = (w + 4) * 3;
    let pixel = |x: usize, y: usize, k: usize| frame[y * stride + x * 3 + k] as f64;
    let rgb = style.color();
    let step = ((w * h) as f64 / 16384.).sqrt().ceil().max(1.) as usize;
    let mut votes = [0usize; 101];
    let mut useful = 0usize;
    let mut accepted = 0usize;
    for y in (0..h).step_by(step) {
        let v = (y as f64 + 1.5) / (h as f64 + 2.);
        for x in (0..w).step_by(step) {
            let peak = style.opacity as f64 * mask.data[y * w + x] as f64 / 25500.;
            if peak < 0.025 {
                continue;
            }
            let u = (x as f64 + 1.5) / (w as f64 + 2.);
            // Project the observed RGB change onto the predicted change at full strength.
            let (mut dot, mut energy, mut signal) = (0., 0., 0.);
            for (k, &c) in rgb.iter().enumerate() {
                let b = ((1. - u) * (pixel(0, y + 2, k) + pixel(1, y + 2, k))
                    + u * (pixel(w + 2, y + 2, k) + pixel(w + 3, y + 2, k))
                    + (1. - v) * (pixel(x + 2, 0, k) + pixel(x + 2, 1, k))
                    + v * (pixel(x + 2, h + 2, k) + pixel(x + 2, h + 3, k)))
                    * 0.25;
                let full = peak * (c as f64 - b);
                let observed = pixel(x + 2, y + 2, k) - b;
                energy += full * full;
                dot += full * observed;
                signal += observed * observed;
            }
            if energy < 3. * 10. * 10. {
                continue;
            }
            useful += 1;
            let f = dot / energy;
            if !(-0.12..=1.18).contains(&f) || signal - dot * f > 3. * 36. + signal * 0.04 {
                continue;
            }
            votes[(100. * f.clamp(0., 1.)).round() as usize] += 1;
            accepted += 1;
        }
    }
    if accepted < 16 || accepted * 4 < useful * 3 {
        return None;
    }
    let mut total = 0;
    let mid = votes.iter().position(|n| {
        total += n;
        total > accepted / 2
    })?;
    let support: usize = votes[mid.saturating_sub(10)..=(mid + 10).min(100)]
        .iter()
        .sum();
    if support * 3 < useful * 2 {
        return None;
    }
    Some(match mid {
        0..=3 => 0,
        97..=100 => 100,
        _ => mid as u32,
    })
}

fn curve(mut samples: Vec<Key>) -> Result<Event, String> {
    let low = samples.iter().map(|k| k[1]).min().unwrap_or(100);
    let high = samples.iter().map(|k| k[1]).max().unwrap_or(0);
    if samples.len() < 5 || high.saturating_sub(low) < 20 {
        return Err("No clear fade found. Keep constant opacity or set manual keys.".into());
    }
    if samples
        .windows(2)
        .any(|p| p[1][0] - p[0][0] == 100 && p[0][1].abs_diff(p[1][1]) > 55)
    {
        return Err("Abrupt visibility change. Use In, Out or manual opacity keys.".into());
    }
    crate::tracking::simplify(&mut samples, 2.);
    // The editor holds endpoint values. Keep the corners rather than duplicate plateau keys.
    if samples.len() > 2 && samples[0][1] == samples[1][1] {
        samples.remove(0);
    }
    let n = samples.len();
    if n > 2 && samples[n - 1][1] == samples[n - 2][1] {
        samples.pop();
    }
    if samples.len() > 128 {
        return Err("Too many opacity changes. Shorten the range.".into());
    }
    Ok(Event::Fades(samples))
}

pub fn scan(
    m: &Media,
    r: &Region,
    stop: &AtomicBool,
    tx: Option<&SyncSender<Event>>,
) -> Result<Event, String> {
    if stop.load(Ordering::Relaxed) {
        return Ok(Event::End);
    }
    let (style, mask, start, end) = prepare(m, r)?;
    let path = &r.motion;
    let length = end - start;
    let [_, _, w, h] = r.bounds;
    let (x, y) = axes(r, &format!("(t*1000+{start})"));
    let graph = format!(
        "[0:v:0]fps=10:start_time=0:round=up,crop={}:{}:{}:{}:exact=1,format=rgb24[out]",
        w + 4,
        h + 4,
        x,
        y
    );
    let frames = length.div_ceil(100);
    let mut cmd = ff();
    cmd.args([
        "-v",
        "error",
        "-threads",
        "2",
        "-ss",
        &format!("{:.3}", start as f64 / 1000.),
        "-i",
    ])
    .arg(&m.path);
    let _script = install_graph(&mut cmd, &graph)?;
    let mut child = cmd
        .args([
            "-map",
            "[out]",
            "-an",
            "-frames:v",
            &frames.to_string(),
            "-f",
            "rawvideo",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(super::err)?;
    let mut pipe = child.stdout.take().unwrap();
    let result = (|| {
        let mut data = vec![0; ((w + 4) * (h + 4) * 3) as usize];
        let mut samples = Vec::new();
        for i in 0..frames {
            if stop.load(Ordering::Relaxed) {
                return Ok(Event::End);
            }
            pipe.read_exact(&mut data)
                .map_err(|_| "Could not read the full range. Try an earlier Out point.")?;
            let at = start + i * 100;
            if let Some(tx) = tx {
                let _ = tx.try_send(Event::Sampling(i as usize + 1, frames as usize));
            }
            if !path.active(at) {
                continue;
            }
            let level = measure(&data, &mask, style).ok_or_else(|| {
                format!(
                    "Uncertain fade at {:.2} s. Check the border, colour and peak opacity.",
                    at as f64 / 1000.
                )
            })?;
            samples.push([at, level, 0]);
        }
        if stop.load(Ordering::Relaxed) {
            return Ok(Event::End);
        }
        curve(samples)
    })();
    drop(pipe);
    let _ = child.kill();
    let _ = child.wait();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_or_abrupt_signals_do_not_generate_keys() {
        for levels in [[70, 71, 70, 69, 70], [0, 0, 100, 100, 100], [0, 0, 0, 0, 0]] {
            let samples = levels
                .iter()
                .enumerate()
                .map(|(i, &level)| [i as u32 * 100, level, 0])
                .collect();
            assert!(curve(samples).is_err());
        }
    }
    #[test]
    fn coloured_mark_and_outliers() {
        let mask = Bitmap {
            w: 12,
            h: 12,
            data: vec![255; 144],
        };
        let style = Treatment {
            opacity: 40,
            rgb: Some([220, 40, 160]),
            ai: false,
            fill: false,
            white: false,
            feather: 0,
        };
        let mut frame = vec![100; 16 * 16 * 3];
        for y in 2..14 {
            for x in 2..14 {
                let i = (y * 16 + x) * 3;
                frame[i..i + 3].copy_from_slice(if x == 2 {
                    &[0, 255, 0]
                } else {
                    &[124, 88, 112]
                });
            }
        }
        assert_eq!(measure(&frame, &mask, style), Some(50));
        for y in 2..14 {
            for x in 2..8 {
                let i = (y * 16 + x) * 3;
                frame[i..i + 3].copy_from_slice(&[0, 255, 0]);
            }
        }
        assert_eq!(measure(&frame, &mask, style), None);
        assert_eq!(
            measure(
                &[100; 768],
                &mask,
                Treatment {
                    rgb: Some([100; 3]),
                    ..style
                }
            ),
            None
        );
    }
}

fn prepare(m: &Media, r: &Region) -> Result<(Treatment, Bitmap, u32, u32), String> {
    let style = r.treatment.ok_or("Select a region first")?;
    let path = &r.motion;
    if m.still || style.fill || style.ai || path.reference.is_some() || !path.levels.is_empty() {
        return Err("Select a video Unblend region without opacity keys.".into());
    }
    let start = path.start;
    let end = path.end.unwrap_or(ms(m.duration)).min(ms(m.duration));
    let length = end.saturating_sub(start);
    if !(500..=48000).contains(&length) {
        return Err("Set In and Out between 0.5 and 48 seconds apart.".into());
    }
    let [_, _, w, h] = r.bounds;
    let fits = |x: u32, y: u32| x >= 2 && y >= 2 && x + w + 2 <= m.w && y + h + 2 <= m.h;
    let in_range = |t| {
        let [x, y, _, _] = path.position(t, r.bounds);
        fits(x, y)
    };
    if !(16..=2_000_000).contains(&(w as u64 * h as u64))
        || !in_range(start)
        || !in_range(end)
        || path
            .keys
            .iter()
            .any(|&[t, x, y]| (start..end).contains(&t) && !fits(x, y))
    {
        return Err("Use a 16 px to 2 MP region with a two-pixel border along the path.".into());
    }
    let mut mask = r.bitmap();
    mask.feather(style.feather as u32);
    Ok((style, mask, start, end))
}
fn axes(r: &Region, time: &str) -> (String, String) {
    let [x, y, _, _] = r.bounds;
    let path = &r.motion;
    let axis = |i, base: u32| {
        if path.keys.is_empty() {
            (base - 2).to_string()
        } else {
            format!("'round({})-2'", coordinate(&path.keys, i, time))
        }
    };
    (axis(1, x), axis(2, y))
}

// Preserve native PTS, including variable frame spacing. Use a bounded stream of
// pixel measurements and collect just the timestamps from the decoder log.
const MAX_FRAMES: usize = 3000;
pub fn switches(
    m: &Media,
    r: &Region,
    stop: &AtomicBool,
    tx: Option<&SyncSender<Event>>,
) -> Result<Event, String> {
    native_scan(m, r, stop, tx, false)
}
pub fn mixed(
    m: &Media,
    r: &Region,
    stop: &AtomicBool,
    tx: Option<&SyncSender<Event>>,
) -> Result<Event, String> {
    native_scan(m, r, stop, tx, true)
}
fn native_scan(
    m: &Media,
    r: &Region,
    stop: &AtomicBool,
    tx: Option<&SyncSender<Event>>,
    mixed: bool,
) -> Result<Event, String> {
    use std::io::{BufRead, BufReader};
    if stop.load(Ordering::Relaxed) {
        return Ok(Event::End);
    }
    let (style, mask, start, end) = prepare(m, r)?;
    let [_, _, w, h] = r.bounds;
    let (x, y) = axes(r, "(t*1000)");
    let graph=format!("[0:v:0]trim=start={:.3}:end={:.3},crop={}:{}:{}:{}:exact=1,format=rgb24,settb=AVTB,showinfo=checksum=0[out]",
        start as f64/1000.,end as f64/1000.,w+4,h+4,x,y);
    let mut cmd = ff();
    cmd.args([
        "-nostats",
        "-v",
        "info",
        "-threads",
        "2",
        "-copyts",
        "-start_at_zero",
        "-ss",
        &format!("{:.3}", start as f64 / 1000.),
        "-i",
    ])
    .arg(&m.path);
    let _script = install_graph(&mut cmd, &graph)?;
    let mut child = cmd
        .args([
            "-map",
            "[out]",
            "-an",
            "-fps_mode",
            "passthrough",
            "-frames:v",
            &(MAX_FRAMES + 1).to_string(),
            "-f",
            "rawvideo",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(super::err)?;
    let log = child.stderr.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut times = Vec::new();
        for line in BufReader::new(log).lines().map_while(Result::ok) {
            if times.len() <= MAX_FRAMES {
                if let Some(us) = super::seek::timestamp(&line) {
                    times.push(us);
                }
            }
        }
        times
    });
    let mut pipe = child.stdout.take().unwrap();
    let mut data = vec![0; ((w + 4) * (h + 4) * 3) as usize];
    let mut measurements = Vec::new();
    let mut truncated = false;
    while !stop.load(Ordering::Relaxed) && measurements.len() <= MAX_FRAMES {
        match pipe.read(&mut data[..1]) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => {
                truncated = true;
                break;
            }
        }
        if pipe.read_exact(&mut data[1..]).is_err() {
            truncated = true;
            break;
        }
        measurements.push(measure(&data, &mask, style));
        if measurements.len() % 10 == 0 {
            if let Some(tx) = tx {
                let _ = tx.try_send(Event::VisibilityProgress(measurements.len()));
            }
        }
    }
    drop(pipe);
    if truncated || stop.load(Ordering::Relaxed) || measurements.len() > MAX_FRAMES {
        let _ = child.kill();
    }
    let status = child.wait().map_err(super::err)?;
    let times = reader.join().map_err(|_| "Timestamp reader stopped")?;
    if stop.load(Ordering::Relaxed) {
        return Ok(Event::End);
    }
    if measurements.len() > MAX_FRAMES {
        return Err("Over 3000 source frames. Shorten In and Out.".into());
    }
    if truncated || !status.success() || times.len() != measurements.len() || times.len() < 3 {
        return Err("Could not verify every frame time. Choose a different range.".into());
    }
    let samples = times.into_iter().zip(measurements);
    if mixed {
        mixed_curve(r, start, end, samples)
    } else {
        hidden_ranges(r, start, end, samples)
    }
}

fn hidden_ranges(
    r: &Region,
    start: u32,
    end: u32,
    samples: impl Iterator<Item = (i64, Option<u32>)>,
) -> Result<Event, String> {
    let mut path = r.motion.clone();
    let mut previous = None;
    let mut hidden = None;
    let mut visible = 0;
    let mut present = false;
    for (us, level) in samples {
        let t = u32::try_from(us.div_euclid(1000)).map_err(|_| "Invalid frame timestamp")?;
        if t < start || t >= end || previous.is_some_and(|p| p >= t) {
            return Err("Frame timing is ambiguous. Choose a different range.".into());
        }
        let first = previous.is_none();
        previous = Some(t);
        if !r.motion.active(t) {
            continue;
        }
        match level {
            Some(0..=10) => {
                if visible == 1 {
                    return Err("Single-frame appearance. Verify manually.".into());
                }
                visible = 0;
                hidden.get_or_insert(if first { start } else { t });
            }
            Some(85..=100) => {
                visible += 1;
                present = true;
                if let Some(a) = hidden.take() {
                    if !path.protect(a, t) {
                        return Err("Too many skipped intervals. Shorten the range.".into());
                    }
                }
            }
            _ => {
                return Err(format!(
                    "Uncertain visibility at {:.3} s. Check the mark or use Detect fades.",
                    t as f64 / 1000.
                ))
            }
        }
    }
    if !present || visible == 1 {
        return Err("No sustained visible mark. Check the selection.".into());
    }
    if let Some(a) = hidden {
        if !path.protect(a, end) {
            return Err("Too many skipped intervals. Shorten the range.".into());
        }
    }
    if path.gaps == r.motion.gaps {
        return Err("No additional hidden intervals found.".into());
    }
    Ok(Event::Hidden(path.gaps))
}

#[cfg(test)]
mod visibility_tests {
    use super::*;
    fn region() -> Region {
        Region {
            bounds: [10, 10, 50, 50],
            motion: Default::default(),
            pixels: None,
            treatment: None,
        }
    }
    #[test]
    fn ambiguous_switches_leave_skips_unchanged() {
        let r = region();
        for values in [
            [0, 100, 0, 0],
            [0, 50, 100, 100],
            [0, 0, 0, 0],
            [100, 100, 100, 100],
        ] {
            assert!(hidden_ranges(
                &r,
                0,
                400,
                values
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| (i as i64 * 100000, Some(v)))
            )
            .is_err());
        }
        assert!(hidden_ranges(
            &r,
            0,
            400,
            [(0, Some(0)), (999, Some(100)), (300000, Some(100))].into_iter()
        )
        .is_err());
        assert!(r.motion.gaps.is_empty());
    }
    #[test]
    fn uncertain_pixels_in_protected_interval_are_ignored() {
        let mut r = region();
        r.motion.protect(100, 200);
        let Event::Hidden(gaps) = hidden_ranges(
            &r,
            0,
            500,
            [
                (0, Some(0)),
                (100000, None),
                (200000, Some(100)),
                (300000, Some(100)),
                (400000, Some(0)),
            ]
            .into_iter(),
        )
        .unwrap() else {
            panic!()
        };
        assert_eq!(gaps.as_slice(), &[[0, 200], [400, 500]]);
        assert_eq!(r.motion.gaps.as_slice(), &[[100, 200]]);
    }
}

// A hidden interval is a hard boundary. Simplify each visible run independently
// so a straight line cannot pull the last visible sample toward a later fade.
fn append_run(run: &mut Vec<Key>, keys: &mut Vec<Key>) -> Result<(), String> {
    if run.is_empty() {
        return Ok(());
    }
    if run.len() == 1 {
        return Err("Isolated visible frame. Check the selection or use manual keys.".into());
    }
    crate::tracking::simplify(run, 2.);
    keys.append(run);
    if keys.len() > 128 {
        return Err("Too many opacity changes. Shorten the scan.".into());
    }
    Ok(())
}

fn mixed_curve(
    r: &Region,
    start: u32,
    end: u32,
    samples: impl Iterator<Item = (i64, Option<u32>)>,
) -> Result<Event, String> {
    let mut path = r.motion.clone();
    let mut keys = Vec::new();
    let mut run = Vec::new();
    let mut previous = None;
    let mut hidden = None;
    let (mut low, mut high) = (100u32, 0u32);
    for (us, level) in samples {
        let t = u32::try_from(us.div_euclid(1000)).map_err(|_| "Invalid source time")?;
        if t < start || t >= end || previous.is_some_and(|p| p >= t) {
            return Err("Ambiguous frame timestamps. Choose another range.".into());
        }
        let first = previous.is_none();
        previous = Some(t);
        if !r.motion.active(t) {
            append_run(&mut run, &mut keys)?;
            continue;
        }
        let v = level.ok_or_else(|| {
            format!(
                "Uncertain visibility at {:.3} s. Check the mask, border and peak opacity.",
                t as f64 / 1000.
            )
        })?;
        low = low.min(v);
        high = high.max(v);
        if v == 0 {
            append_run(&mut run, &mut keys)?;
            hidden.get_or_insert(if first { start } else { t });
        } else {
            if let Some(a) = hidden.take() {
                if !path.protect(a, t) {
                    return Err("Too many skipped intervals. Shorten the range.".into());
                }
            }
            run.push([t, v, 0]);
        }
    }
    append_run(&mut run, &mut keys)?;
    if let Some(a) = hidden {
        if !path.protect(a, end) {
            return Err("Too many skipped intervals. Shorten the range.".into());
        }
    }
    if keys.is_empty() || high.saturating_sub(low) < 20 {
        return Err("No clear visibility changes. Check peak opacity or use manual keys.".into());
    }
    if keys.iter().all(|k| k[1] == 100) {
        return Ok(Event::Hidden(path.gaps));
    }
    if path.gaps == r.motion.gaps {
        return Ok(Event::Fades(keys));
    }
    Ok(Event::Mixed(path.gaps, keys))
}

#[cfg(test)]
mod mixed_tests {
    use super::*;
    fn analyse(levels: &[Option<u32>]) -> Result<Event, String> {
        let region = Region {
            bounds: [10, 10, 20, 20],
            pixels: None,
            motion: Default::default(),
            treatment: None,
        };
        mixed_curve(
            &region,
            0,
            levels.len() as u32 * 40,
            levels
                .iter()
                .enumerate()
                .map(|(i, &level)| (i as i64 * 40000, level)),
        )
    }
    #[test]
    fn reject_static_ambiguous_and_single_frame() {
        for levels in [
            [Some(60), Some(62), Some(60)],
            [Some(0), Some(100), Some(0)],
            [Some(0), Some(50), None],
        ] {
            assert!(analyse(&levels).is_err());
        }
    }
    #[test]
    fn hold_last_visible_value_at_each_cut() {
        let Event::Mixed(gaps, keys) =
            analyse(&[0, 20, 40, 60, 0, 100, 90, 80, 0].map(Some)).unwrap()
        else {
            panic!()
        };
        assert_eq!(gaps.as_slice(), &[[0, 40], [160, 200], [320, 360]]);
        assert_eq!(
            keys,
            vec![[40, 20, 0], [120, 60, 0], [200, 100, 0], [280, 80, 0]]
        );
        assert!(matches!(
            analyse(&[100, 100, 0, 0].map(Some)),
            Ok(Event::Hidden(_))
        ));
        assert!(matches!(
            analyse(&[20, 40, 60, 80].map(Some)),
            Ok(Event::Fades(_))
        ));
    }
}
