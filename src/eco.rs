// Stationary translucent overlays. All arrays are ROI-sized.
use crate::{
    media::{ff, Event, Media},
    selection::{Bitmap, Region},
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Manual,
    Single,
    Pair,
}

#[derive(Clone, Debug)]
pub struct Estimate {
    pub region: Region,
    pub second: Option<Region>,
    pub confidence: Vec<u8>,
    pub samples: usize,
    pub score: u8,
}

// D = observed - estimated background = alpha * (colour - background).
// The colour is constant over time. Centering removes it from the slope fit.
#[derive(Clone, Copy, Default)]
struct Moments {
    b: [f32; 3],
    d: [f32; 3],
    bb: f32,
    bd: f32,
    dd: f32,
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
impl Moments {
    fn add(&mut self, b: [f32; 3], p: &[u8]) {
        for k in 0..3 {
            let d = p[k] as f32 - b[k];
            self.b[k] += b[k];
            self.d[k] += d;
            self.bb += b[k] * b[k];
            self.bd += b[k] * d;
            self.dd += d * d
        }
    }
    fn candidate(&self, n: f32) -> Option<[u8; 3]> {
        let var = self.bb - dot(self.b, self.b) / n;
        if var < 3. * n * 14. * 14. {
            return None;
        }
        let a = (dot(self.b, self.d) / n - self.bd) / var;
        if !(0.06..=0.92).contains(&a) {
            return None;
        }
        let error = (self.dd - dot(self.d, self.d) / n - a * a * var).max(0.);
        if error > 3. * n * 36. + 0.08 * a * a * var {
            return None;
        }
        let mut color = [0; 3];
        for (k, v) in color.iter_mut().enumerate() {
            let c = (self.b[k] + self.d[k] / a) / n;
            if !(-24.0..=279.).contains(&c) {
                return None;
            }
            *v = c.round().clamp(0., 255.) as u8;
        }
        Some(color)
    }
    fn fit(&self, n: f32, color: [u8; 3], clean: bool) -> (u8, u8) {
        let c = color.map(f32::from);
        let energy = n * dot(c, c) - 2. * dot(self.b, c) + self.bb;
        if energy < 3. * n * 12. * 12. {
            return (0, 0);
        }
        let a = (dot(c, self.d) - self.bd) / energy;
        if !(0.012..=0.95).contains(&a) {
            return (0, 0);
        }
        let rms = ((self.dd - a * a * energy).max(0.) / (3. * n)).sqrt();
        let signal = a * (energy / (3. * n)).sqrt();
        let noise = if clean { 3.5 } else { 1.25 };
        if signal < noise || rms > 8. + signal * 0.35 {
            return (0, 0);
        }
        let score = (signal / (signal + rms + noise)).clamp(0., 1.);
        let gain = if clean {
            ((signal - noise) / 3.).clamp(0., 1.) * (((score - 0.3) * 3.).clamp(0., 1.))
        } else {
            1.
        };
        (
            (a * gain * 255.).round() as u8,
            (score * 255.).round() as u8,
        )
    }
}

fn accumulate(data: &[u8], w: usize, h: usize, stats: &mut [Moments]) {
    let stride = (w + 4) * 3;
    // Use two clean pixels on each side. Opposite edges predict a linear ramp.
    let at = |x: usize, y: usize, c: usize| data[y * stride + x * 3 + c] as f32;
    for y in 0..h {
        let v = (y as f32 + 1.5) / (h as f32 + 2.);
        for x in 0..w {
            let u = (x as f32 + 1.5) / (w as f32 + 2.);
            let mut b = [0.; 3];
            for (k, t) in b.iter_mut().enumerate() {
                let left = at(0, y + 2, k) + at(1, y + 2, k);
                let right = at(w + 2, y + 2, k) + at(w + 3, y + 2, k);
                let top = at(x + 2, 0, k) + at(x + 2, 1, k);
                let bottom = at(x + 2, h + 2, k) + at(x + 2, h + 3, k);
                *t = ((1. - u) * left + u * right + (1. - v) * top + v * bottom) * 0.25;
            }
            stats[y * w + x].add(b, &data[(y + 2) * stride + (x + 2) * 3..]);
        }
    }
}

pub fn estimate(
    m: &Media,
    r: Region,
    mode: Mode,
    clean: bool,
    stop: &AtomicBool,
    progress: Option<&std::sync::mpsc::SyncSender<Event>>,
) -> Result<Event, String> {
    let [x, y, w, h] = r.bounds;
    let len = (w * h) as usize;
    if !(16..=2_000_000).contains(&len) || x < 2 || y < 2 || x + w + 2 > m.w || y + h + 2 > m.h {
        return Err("Use a 16 px to 2 MP selection with a two-pixel margin on every side.".into());
    }
    if mode == Mode::Pair && (m.still || r.motion.timed()) {
        return Err("Two-colour estimation needs a stationary video selection.".into());
    }
    let detect = mode == Mode::Single;
    let style = r.treatment.ok_or("Select a region first")?;
    let mut stats = vec![Moments::default(); len];
    let samples = if m.still {
        1
    } else {
        ((m.duration * 2.).ceil() as usize).clamp(8, 18)
    };
    let mut count = 0;
    let filter = format!(
        "crop={}:{}:{}:{}:exact=1,format=rgb24",
        w + 4,
        h + 4,
        x - 2,
        y - 2
    );
    for i in 0..samples {
        if stop.load(Ordering::Relaxed) {
            return Ok(Event::End);
        }
        if let Some(tx) = progress {
            let _ = tx.try_send(Event::Sampling(i + 1, samples));
        }
        let mut cmd = ff();
        cmd.args(["-v", "error", "-threads", "2", "-filter_threads", "1"]);
        if !m.still {
            let t = m.duration * (i as f32 + 0.4) / samples as f32;
            cmd.args(["-ss", &t.to_string()]);
        }
        let data = cmd
            .arg("-i")
            .arg(&m.path)
            .args([
                "-map",
                "0:v:0",
                "-an",
                "-frames:v",
                "1",
                "-vf",
                &filter,
                "-f",
                "rawvideo",
                "-",
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if data.status.success() && data.stdout.len() == ((w + 4) * (h + 4) * 3) as usize {
            accumulate(&data.stdout, w as usize, h as usize, &mut stats);
            count += 1;
        }
    }
    if count < samples.min(6) {
        return Err("Too few usable samples for this selection.".into());
    }
    let n = count as f32;
    let allowed = |i: usize| {
        r.pixels
            .as_ref()
            .is_none_or(|p| p.sample(i as u32 % w, i as u32 / w, w, h) > 0)
    };
    let mut color = style.color();
    if detect && m.still {
        color = still_color(&stats, allowed)
            .ok_or("Colour ambiguous. Choose White, Black or RGB, then Estimate mask.")?;
    } else if detect {
        let mut hist = [[0usize; 256]; 3];
        let mut valid = 0;
        for (i, s) in stats.iter().enumerate() {
            if !allowed(i) {
                continue;
            }
            if let Some(rgb) = s.candidate(n) {
                valid += 1;
                for k in 0..3 {
                    hist[k][rgb[k] as usize] += 1
                }
            }
        }
        if valid < 8 {
            return Err(
                "Insufficient background variation. Pick a colour and use Estimate mask.".into(),
            );
        }
        for k in 0..3 {
            let mut sum = 0;
            for (v, &freq) in hist[k].iter().enumerate() {
                sum += freq;
                if sum > valid / 2 {
                    color[k] = v as u8;
                    break;
                }
            }
        }
        let agreement = stats
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                allowed(*i)
                    && s.candidate(n)
                        .is_some_and(|p| (0..3).all(|k| p[k].abs_diff(color[k]) <= 32))
            })
            .count();
        if agreement * 2 < valid {
            return Err("No consistent overlay colour found. Try a tighter box.".into());
        }
    }
    let mut confidence = vec![0; len];
    let mut first = vec![0; len];
    let mut second = None;
    if mode == Mode::Pair {
        let candidates: Vec<_> = stats
            .iter()
            .enumerate()
            .map(|(i, s)| if allowed(i) { s.candidate(n) } else { None })
            .collect();
        if stop.load(Ordering::Relaxed) {
            return Ok(Event::End);
        }
        let palette = two_colours(&candidates).ok_or(
            "Two distinct colours were not reliable. Try a smaller box or single-colour detection.",
        )?;
        color = palette[0];
        let mut other = vec![0; len];
        for (i, candidate) in candidates.into_iter().enumerate() {
            if i % 16384 == 0 && stop.load(Ordering::Relaxed) {
                return Ok(Event::End);
            }
            if let Some(group) = candidate.and_then(|c| classify(c, palette)) {
                let (alpha, score) = stats[i].fit(n, palette[group], clean);
                if group == 0 {
                    first[i] = alpha
                } else {
                    other[i] = alpha
                }
                confidence[i] = score;
            }
        }
        second = Some((palette[1], other));
    } else {
        for (i, s) in stats.iter().enumerate() {
            if allowed(i) {
                (first[i], confidence[i]) = s.fit(n, color, clean);
            }
        }
    }
    drop(stats);
    if stop.load(Ordering::Relaxed) {
        return Ok(Event::End);
    }
    let (region, mut total, mut used) = finish(r.clone(), color, first, &confidence, clean)?;
    let second = if let Some((other, opacity)) = second {
        let (extra, q, pixels) = finish(r, other, opacity, &confidence, clean)?;
        total += q;
        used += pixels;
        Some(extra)
    } else {
        None
    };
    if stop.load(Ordering::Relaxed) {
        return Ok(Event::End);
    }
    Ok(Event::Estimated(Estimate {
        region,
        second,
        confidence,
        score: (total * 100 / (used as u64 * 255)) as u8,
        samples: count,
    }))
}

type Colour = [u8; 3];
fn distance(a: Colour, b: Colour) -> u8 {
    (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap()
}
fn classify(c: Colour, palette: [Colour; 2]) -> Option<usize> {
    let [a, b] = palette.map(|p| distance(c, p));
    (a.min(b) <= 36 && a.abs_diff(b) >= 12).then_some(usize::from(b < a))
}

// Find two separated modes using a 16 x 16 x 16 histogram. Refine with
// channel medians and reject weak splits or a substantial third population.
fn two_colours(samples: &[Option<Colour>]) -> Option<[Colour; 2]> {
    let mut bins = vec![0u32; 4096];
    let mut valid = 0usize;
    for &[r, g, b] in samples.iter().flatten() {
        let index = ((r as usize >> 4) << 8) | ((g as usize >> 4) << 4) | (b as usize >> 4);
        bins[index] += 1;
        valid += 1;
    }
    let centre = |i: usize| [8, 4, 0].map(|shift| (((i >> shift) & 15) * 16 + 8) as u8);
    let mut palette = [[0; 3]; 2];
    for group in 0..2 {
        let i = (0..4096)
            .filter(|&i| bins[i] > 0 && (group == 0 || distance(centre(i), palette[0]) >= 80))
            .max_by_key(|&i| bins[i])?;
        palette[group] = centre(i);
    }
    for _ in 0..2 {
        let mut hist = [[[0usize; 256]; 3]; 2];
        let mut count = [0usize; 2];
        for &c in samples.iter().flatten() {
            if let Some(g) = classify(c, palette) {
                count[g] += 1;
                for k in 0..3 {
                    hist[g][k][c[k] as usize] += 1;
                }
            }
        }
        if count.iter().any(|&n| n < 16 || n * 20 < valid) || count[0] + count[1] < valid * 3 / 4 {
            return None;
        }
        for g in 0..2 {
            for k in 0..3 {
                let mut sum = 0;
                palette[g][k] = hist[g][k].iter().position(|v| {
                    sum += v;
                    sum > count[g] / 2
                })? as u8;
            }
        }
        if distance(palette[0], palette[1]) < 80 {
            return None;
        }
    }
    Some(palette)
}

fn finish(
    mut r: Region,
    color: Colour,
    mut opacity: Vec<u8>,
    confidence: &[u8],
    clean: bool,
) -> Result<(Region, u64, usize), String> {
    let [_, _, w, h] = r.bounds;
    let mut style = r.treatment.ok_or("Select a region first")?;
    style.ai = false;
    if clean {
        // Remove isolated weak responses without blurring through hard lettering.
        let raw = opacity.clone();
        let width = w as usize;
        for j in 1..h as usize - 1 {
            for i in 1..width - 1 {
                let p = j * width + i;
                let mut near = [
                    raw[p - 1],
                    raw[p + 1],
                    raw[p - width],
                    raw[p + width],
                    raw[p],
                ];
                near.sort_unstable();
                if raw[p] < 30 && near[2] == 0 && near[3] == 0 {
                    opacity[p] = 0
                } else if raw[p] > 0 && raw[p].abs_diff(near[2]) <= 5 {
                    opacity[p] = ((raw[p] as u16 + near[2] as u16 + 1) / 2) as u8
                }
            }
        }
    }
    let mut hist = [0usize; 256];
    let mut used = 0;
    let mut total = 0u64;
    for (&a, &q) in opacity.iter().zip(confidence) {
        if a > 0 {
            hist[a as usize] += 1;
            used += 1;
            total += q as u64
        }
    }
    if used < 4 {
        return Err("No reliable overlay. Check the colour or draw a tighter region.".into());
    }
    let mut sum = 0;
    let peak = (1..=255)
        .rev()
        .find(|&k| {
            sum += hist[k];
            sum > used / 50
        })
        .unwrap_or(1);
    style.opacity = ((peak as f32 * 100. / 255.).round() as u8).clamp(1, 90);
    style.rgb = Some(color);
    style.white = color == [255; 3];
    style.fill = false;
    style.feather = 0;
    let max = style.opacity as f32 * 2.55;
    for a in &mut opacity {
        *a = (*a as f32 * 255. / max).round().min(255.) as u8
    }
    r.treatment = Some(style);
    r.pixels = Some(Arc::new(Bitmap {
        w,
        h,
        data: opacity,
    }));
    Ok((r, total, used))
}

// With one exposure, candidate colours lie on rays starting at predicted
// backgrounds and passing through the observed pixels. Intersect the rays
// by weighted least squares, rejecting parallel and inconsistent samples.
fn still_color(stats: &[Moments], allowed: impl Fn(usize) -> bool) -> Option<[u8; 3]> {
    let mut matrix = [[0f64; 4]; 3];
    let mut count = 0;
    let mut total = 0.;
    for (i, s) in stats.iter().enumerate() {
        if !allowed(i) || s.dd < 144. {
            continue;
        }
        count += 1;
        let weight = s.dd.min(10000.) as f64;
        total += weight;
        for (j, row) in matrix.iter_mut().enumerate() {
            for k in 0..3 {
                let v =
                    weight * ((j == k) as u8 as f64 - s.d[j] as f64 * s.d[k] as f64 / s.dd as f64);
                row[k] += v;
                row[3] += v * s.b[k] as f64;
            }
        }
    }
    if count < 16 {
        return None;
    }
    for j in 0..3 {
        let pivot = matrix[j][j];
        if pivot < 0.015 * total {
            return None;
        }
        for v in &mut matrix[j] {
            *v /= pivot
        }
        let normalized = matrix[j];
        for (k, row) in matrix.iter_mut().enumerate() {
            if j == k {
                continue;
            }
            let factor = row[j];
            for i in 0..4 {
                row[i] -= factor * normalized[i]
            }
        }
    }
    if matrix.iter().any(|row| !(-12.0..=267.).contains(&row[3])) {
        return None;
    }
    let rgb = matrix.map(|row| row[3].round().clamp(0., 255.) as u8);
    let matched = stats
        .iter()
        .enumerate()
        .filter(|(i, s)| allowed(*i) && s.dd >= 144. && s.fit(1., rgb, false).1 > 160)
        .count();
    (matched * 4 >= count * 3).then_some(rgb)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn still_variation_required() {
        let mut stats = vec![Moments::default(); 100];
        for item in &mut stats {
            item.add([90.; 3], &[120; 3]);
        }
        assert_eq!(still_color(&stats, |_| true), None);
        for (i, item) in stats.iter_mut().enumerate() {
            *item = Moments::default();
            let b = [(i % 10) as f32 * 20., (i / 10) as f32 * 20., 90.];
            let mark = [40., 200., 80.];
            let sample: [u8; 3] =
                std::array::from_fn(|k| (b[k] * 0.7 + mark[k] * 0.3).round() as u8);
            item.add(b, &sample);
        }
        assert_eq!(still_color(&stats, |_| true), Some([40, 200, 80]));
    }
    #[test]
    fn reject_ambiguous_inks() {
        let mut samples = vec![Some([240, 30, 30]); 100];
        assert!(two_colours(&samples).is_none());
        samples.extend([Some([235, 39, 26]); 100]);
        assert!(two_colours(&samples).is_none());
        samples.extend([Some([15, 210, 120]); 8]);
        assert!(two_colours(&samples).is_none());
        samples.extend([Some([15, 210, 120]); 192]);
        assert!(two_colours(&samples).is_some());
        samples.extend([Some([40, 80, 250]); 200]);
        assert!(two_colours(&samples).is_none());
    }
    #[test]
    fn noisy_edges() {
        let mut stats = Moments::default();
        stats.add([90.; 3], &[93; 3]);
        assert_eq!(stats.fit(1., [255; 3], true).0, 0);
        assert!(stats.fit(1., [255; 3], false).0 > 0);
    }
}
