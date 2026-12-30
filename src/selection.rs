// Coordinates remain in source pixels, independent of preview resolution.
use std::sync::Arc;
pub type Pos = [f32; 2];
pub type Bounds = [u32; 4]; // x,y,width,height
#[derive(Clone, Debug)]
pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}
impl Bitmap {
    pub fn sample(&self, x: u32, y: u32, w: u32, h: u32) -> u8 {
        self.data[((y * self.h / h) * self.w + x * self.w / w) as usize]
    }
    pub fn stroke(&mut self, origin: [u32; 2], points: &[Pos], radius: u32, value: u8) {
        let r = radius as f32;
        let mut stamp = |[x, y]: Pos| {
            let x = x - origin[0] as f32;
            let y = y - origin[1] as f32;
            for j in (y - r) as u32..((y + r).ceil() as u32).min(self.h) {
                let dy = j as f32 + 0.5 - y;
                if dy.abs() > r {
                    continue;
                }
                let dx = (r * r - dy * dy).sqrt();
                let l = ((x - dx - 0.5).ceil() as u32).min(self.w);
                let right = (((x + dx - 0.5).floor() + 1.) as u32).min(self.w);
                if l < right {
                    self.data[(j * self.w + l) as usize..(j * self.w + right) as usize].fill(value)
                }
            }
        };
        if let Some(&p) = points.first() {
            stamp(p)
        }
        for pair in points.windows(2) {
            let [x, y] = pair[0];
            let dx = pair[1][0] - x;
            let dy = pair[1][1] - y;
            let steps = (dx.hypot(dy) / (r * 0.25).max(0.5)).ceil() as usize;
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                stamp([x + t * dx, y + t * dy])
            }
        }
    }
    fn polygon(&mut self, x: u32, y: u32, p: &[Pos]) {
        let mut cuts = Vec::new();
        for row in 0..self.h {
            let cy = (y + row) as f32 + 0.5;
            cuts.clear();
            for (a, b) in p.iter().zip(p.iter().cycle().skip(1)) {
                if (a[1] > cy) != (b[1] > cy) {
                    let cx = a[0] + (cy - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
                    cuts.push((((cx - x as f32) - 0.5).ceil() as u32).min(self.w));
                }
            }
            cuts.sort_unstable();
            for c in cuts.chunks_exact(2) {
                self.data[(row * self.w + c[0]) as usize..(row * self.w + c[1]) as usize].fill(255)
            }
        }
    }
    // Separable running sums, treating pixels beyond the mask as transparent.
    pub fn feather(&mut self, r: u32) {
        if r == 0 {
            return;
        }
        let mut tmp = vec![0; self.data.len()];
        blur_transpose(self.w, self.h, &self.data, &mut tmp, r);
        blur_transpose(self.h, self.w, &tmp, &mut self.data, r);
    }
}
fn blur_transpose(w: u32, h: u32, src: &[u8], dst: &mut [u8], r: u32) {
    for j in 0..h {
        let row = &src[(j * w) as usize..((j + 1) * w) as usize];
        let mut sum: u32 = row.iter().take(r as usize).map(|v| *v as u32).sum();
        for i in 0..w {
            if i + r < w {
                sum += row[(i + r) as usize] as u32
            }
            if i > r {
                sum -= row[(i - r - 1) as usize] as u32
            }
            dst[(i * h + j) as usize] = ((sum + r) / (2 * r + 1)) as u8;
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Treatment {
    pub ai: bool,
    pub rgb: Option<[u8; 3]>,
    pub white: bool,
    pub fill: bool,
    pub opacity: u8,
    pub feather: u8,
}
#[derive(Clone, Debug)]
pub struct Region {
    pub motion: Motion,
    pub treatment: Option<Treatment>,
    pub bounds: Bounds,
    pub pixels: Option<Arc<Bitmap>>,
}
impl Region {
    pub fn bitmap(&self) -> Bitmap {
        let [_, _, w, h] = self.bounds;
        let mut b = Bitmap {
            w,
            h,
            data: vec![255; (w * h) as usize],
        };
        if let Some(src) = &self.pixels {
            for y in 0..h {
                for x in 0..w {
                    b.data[(y * w + x) as usize] = src.sample(x, y, w, h)
                }
            }
        }
        b
    }
    pub fn draw(p: &[Pos], r: u32, width: u32, height: u32) -> Option<Self> {
        if p.is_empty() || r == 0 && p.len() < 3 {
            return None;
        }
        let limits = |axis: usize, max: u32| {
            let a = p.iter().map(|v| v[axis]).fold(f32::INFINITY, f32::min);
            let b = p.iter().map(|v| v[axis]).fold(0., f32::max);
            let start = (a as u32).saturating_sub(r);
            let end = (b.ceil() as u32 + r).min(max);
            (start, end.saturating_sub(start))
        };
        let (x, w) = limits(0, width);
        let (y, h) = limits(1, height);
        if w * h == 0 || w * h > 8_000_000 {
            return None;
        }
        let mut b = Bitmap {
            w,
            h,
            data: vec![0; (w * h) as usize],
        };
        if r == 0 {
            b.polygon(x, y, p)
        } else {
            b.stroke([x, y], p, r, 255)
        }
        b.data.iter().any(|&v| v > 0).then(|| Self {
            motion: Default::default(),
            treatment: None,
            bounds: [x, y, w, h],
            pixels: Some(Arc::new(b)),
        })
    }
}
#[derive(Default, Clone, Debug)]
pub struct Scene {
    pub regions: Vec<Region>,
    pub active: usize,
}
#[derive(Default)]
pub struct History {
    pub now: Scene,
    past: Vec<Scene>,
    future: Vec<Scene>,
}
impl History {
    pub fn commit(&mut self, next: Scene) {
        self.future.clear();
        self.past.push(std::mem::replace(&mut self.now, next));
        // Account for unique bitmap storage shared by history snapshots.
        let mut seen = std::collections::HashSet::new();
        let mut bytes = 0;
        let mut keep = 0;
        for scene in self.past.iter().rev().take(64) {
            for b in scene.regions.iter().filter_map(|r| r.pixels.as_ref()) {
                if seen.insert(Arc::as_ptr(b)) {
                    bytes += b.data.len()
                }
            }
            if bytes > 48 * 1024 * 1024 {
                break;
            }
            keep += 1;
        }
        self.past.drain(..self.past.len() - keep);
    }
    pub fn travel(&mut self, redo: bool) -> bool {
        let (from, to) = if redo {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        if let Some(next) = from.pop() {
            to.push(std::mem::replace(&mut self.now, next));
            true
        } else {
            false
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brush_polygon_erase() {
        let a = Region::draw(&[[0., 0.], [19., 19.]], 2, 20, 20).unwrap();
        let mut b = a.bitmap();
        assert_eq!(b.data[210], 255);
        assert_eq!(b.data[19], 0);
        b.stroke([0, 0], &[[10., 10.]], 3, 0);
        assert_eq!(b.data[210], 0);
        let mut p = Region::draw(&[[0., 0.], [10., 0.], [0., 10.]], 0, 20, 20)
            .unwrap()
            .bitmap();
        assert_eq!(p.data[11], 255);
        assert_eq!(p.data[88], 0);
        p.feather(1);
        assert_eq!(p.data[0], 113);
        assert_eq!(p.data[88], 0)
    }
    #[test]
    fn branch() {
        let mut h = History::default();
        h.commit(Scene {
            regions: vec![],
            active: 1,
        });
        assert!(h.travel(false));
        assert!(h.travel(true));
        assert_eq!(h.now.active, 1);
        h.travel(false);
        h.commit(Scene::default());
        assert!(!h.travel(true))
    }
}

impl Region {
    pub fn trim(bitmap: Bitmap, ox: u32, oy: u32) -> Option<Self> {
        let (mut x, mut y, mut r, mut b) = (bitmap.w, bitmap.h, 0, 0);
        for (j, line) in bitmap.data.chunks_exact(bitmap.w as usize).enumerate() {
            if let Some(i) = line.iter().position(|&v| v > 0) {
                x = x.min(i as u32);
                r = r.max(line.iter().rposition(|&v| v > 0).unwrap() as u32 + 1);
                y = y.min(j as u32);
                b = j as u32 + 1
            }
        }
        if r <= x {
            return None;
        }
        let (w, h) = (r - x, b - y);
        let mut data = Vec::with_capacity((w * h) as usize);
        for j in y..b {
            data.extend_from_slice(
                &bitmap.data[(j * bitmap.w + x) as usize..(j * bitmap.w + r) as usize],
            )
        }
        let pixels = if data.iter().all(|&v| v == 255) {
            None
        } else {
            Some(Arc::new(Bitmap { w, h, data }))
        };
        Some(Self {
            motion: Default::default(),
            treatment: None,
            bounds: [ox + x, oy + y, w, h],
            pixels,
        })
    }
    pub fn morph(&self, grow: bool, width: u32, height: u32) -> Option<Self> {
        let [x, y, w, h] = self.bounds;
        let a = x.saturating_sub(1);
        let b = y.saturating_sub(1);
        let c = (x + w + 1).min(width) - a;
        let d = (y + h + 1).min(height) - b;
        if self.pixels.is_none() {
            let bounds = if grow {
                [a, b, c, d]
            } else if w > 2 && h > 2 {
                [x + 1, y + 1, w - 2, h - 2]
            } else {
                return None;
            };
            return Some(Self {
                motion: Default::default(),
                treatment: self.treatment,
                bounds,
                pixels: None,
            });
        }
        if c * d > 8_000_000 {
            return None;
        }
        let src = self.bitmap();
        let mut dst = Bitmap {
            w: c,
            h: d,
            data: vec![0; (c * d) as usize],
        };
        for j in 0..d {
            for i in 0..c {
                let mut v = if grow { 0 } else { 255 };
                for yy in j + b + 1..=j + b + 3 {
                    for xx in i + a + 1..=i + a + 3 {
                        let u = xx.wrapping_sub(x + 2);
                        let t = yy.wrapping_sub(y + 2);
                        let p = if u < w && t < h {
                            src.data[(t * w + u) as usize]
                        } else {
                            0
                        };
                        v = if grow { v.max(p) } else { v.min(p) }
                    }
                }
                dst.data[(j * c + i) as usize] = v;
            }
        }
        Self::trim(dst, a, b)
    }
}

impl Region {
    pub fn join(&self, other: &Region) -> Option<Self> {
        let [x, y, w, h] = self.bounds;
        let [a, b, c, d] = other.bounds;
        let l = x.min(a);
        let t = y.min(b);
        let w = (x + w).max(a + c) - l;
        let h = (y + h).max(b + d) - t;
        if w * h > 8_000_000 {
            return None;
        }
        let mut bitmap = Bitmap {
            w,
            h,
            data: vec![0; (w * h) as usize],
        };
        for r in [self, other] {
            let [x, y, c, d] = r.bounds;
            for j in 0..d {
                let k = ((j + y - t) * w + x - l) as usize;
                for (i, v) in bitmap.data[k..k + c as usize].iter_mut().enumerate() {
                    *v = (*v).max(
                        r.pixels
                            .as_ref()
                            .map_or(255, |p| p.sample(i as u32, j, c, d)),
                    )
                }
            }
        }
        Some(Self {
            motion: Default::default(),
            bounds: [l, t, w, h],
            pixels: Some(Arc::new(bitmap)),
            treatment: self.treatment,
        })
    }
}

impl Treatment {
    pub fn color(self) -> [u8; 3] {
        self.rgb
            .unwrap_or(if self.white { [255; 3] } else { [0; 3] })
    }
}

// Absolute source milliseconds and top-left source pixels. Regions keep a
// constant size, so the stored brush mask moves without resampling.
pub type Key = [u32; 3];
pub const MAX_KEYS: usize = 512;
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Motion {
    // Source milliseconds, percentage of peak opacity, reserved zero.
    pub levels: Arc<Vec<Key>>,
    pub gaps: Arc<Vec<[u32; 2]>>,
    pub keys: Arc<Vec<Key>>,
    pub poses: Arc<Vec<Key>>,
    pub start: u32,
    pub end: Option<u32>,
    pub temporal: bool,
    pub fusion: bool,
    pub reference: Option<u32>,
    pub source_keys: Arc<Vec<Key>>,
    pub warp: Arc<Vec<Key>>,
    pub vertical: Arc<Vec<Key>>,
    pub perspective: Arc<Vec<Key>>,
}
pub fn ms(t: f32) -> u32 {
    (t * 1000.).round() as u32
}
impl Motion {
    pub fn source_unit(&self) -> u32 {
        if self.warp.is_empty() {
            1
        } else {
            256
        }
    }
    pub fn fits_source(&self, width: u32, height: u32, w: u32, h: u32) -> bool {
        let unit = self.source_unit();
        let [px, py] = self.padding(w, h);
        self.source_keys.iter().all(|k| {
            k[1] / unit >= px
                && k[2] / unit >= py
                && k[1].div_ceil(unit).saturating_add(px) <= width - w
                && k[2].div_ceil(unit).saturating_add(py) <= height - h
        })
    }
    pub fn clear_alignment(&mut self) {
        self.source_keys = Default::default();
        self.warp = Default::default();
        self.vertical = Default::default();
        self.perspective = Default::default();
    }
    // Fixed point a and b form the reference sampling matrix [[a,-b],[b,a]].
    pub fn padding(&self, w: u32, h: u32) -> [u32; 2] {
        if self.warp.is_empty() {
            return [0, 0];
        }
        if !self.perspective.is_empty() {
            // Independent extrema give a conservative bound across interpolated keys.
            let peak = |keys: &[Key], i: usize, bias: f64| {
                keys.iter()
                    .map(|k| (k[i] as f64 / 100000. - bias).abs())
                    .fold(0., f64::max)
            };
            let den = 1. - 0.5 * (peak(&self.perspective, 1, 1.) + peak(&self.perspective, 2, 1.));
            let (w, h) = (w as f64, h as f64);
            let ew = (peak(&self.warp, 1, 0.) * w + peak(&self.warp, 2, 1.) * h) / den;
            let eh = (peak(&self.vertical, 1, 1.) * w + peak(&self.vertical, 2, 0.) * h) / den;
            return [
                ((ew - w) * 0.5).ceil() as u32 + 2,
                ((eh - h) * 0.5).ceil() as u32 + 2,
            ];
        }
        let mut px = 0.;
        let mut py = 0.;
        for [_, a, b] in self.warp.iter().copied() {
            let da = a as f64 / 100000. - 1.;
            let db = (b as f64 / 100000. - 1.).abs();
            px = f64::max(px, da * w as f64 + db * h as f64);
            py = f64::max(py, da * h as f64 + db * w as f64);
        }
        [(px * 0.5).ceil() as u32 + 2, (py * 0.5).ceil() as u32 + 2]
    }

    // Half-open source times. Merge touching spans to bound filter complexity.
    pub fn protect(&mut self, mut a: u32, mut b: u32) -> bool {
        if a >= b {
            return false;
        }
        let i = self.gaps.partition_point(|g| g[1] < a);
        let j = self.gaps.partition_point(|g| g[0] <= b);
        if i == j && self.gaps.len() >= 32 {
            return false;
        }
        if i < j {
            a = a.min(self.gaps[i][0]);
            b = b.max(self.gaps[j - 1][1]);
        }
        Arc::make_mut(&mut self.gaps).splice(i..j, [[a, b]]);
        true
    }
    // Subtract [a,b) from existing skips. A split at capacity must be atomic.
    pub fn unprotect(&mut self, a: u32, b: u32) -> bool {
        if a >= b {
            return false;
        }
        let mut next = Vec::with_capacity(self.gaps.len() + 1);
        for &[lo, hi] in self.gaps.iter() {
            if hi <= a || lo >= b {
                next.push([lo, hi]);
                continue;
            }
            if lo < a {
                next.push([lo, a]);
            }
            if hi > b {
                next.push([b, hi]);
            }
        }
        if next.len() > 32 {
            return false;
        }
        if next != *self.gaps {
            self.gaps = Arc::new(next);
        }
        true
    }
    pub fn level(&self, t: u32) -> u32 {
        if self.levels.is_empty() {
            return 100;
        }
        let i = self.levels.partition_point(|k| k[0] <= t);
        let [a, x, _] = self.levels[i.saturating_sub(1)];
        let [b, y, _] = self.levels[i.min(self.levels.len() - 1)];
        if a == b {
            return x;
        }
        (x as f64 + (y as f64 - x as f64) * (t - a) as f64 / (b - a) as f64).round() as u32
    }
    pub fn set_level(&mut self, t: u32, value: u32) -> bool {
        if value > 100 {
            return false;
        }
        let levels = Arc::make_mut(&mut self.levels);
        match levels.binary_search_by_key(&t, |k| k[0]) {
            Ok(i) => levels[i][1] = value,
            Err(i) if levels.len() < 128 => levels.insert(i, [t, value, 0]),
            _ => return false,
        }
        true
    }
    pub fn timed(&self) -> bool {
        !self.levels.is_empty()
            || !self.gaps.is_empty()
            || self.start != 0
            || self.end.is_some()
            || !self.keys.is_empty()
            || self.temporal
            || self.reference.is_some()
    }
    pub fn active(&self, t: u32) -> bool {
        t >= self.start
            && self.end.is_none_or(|e| t < e)
            && !self.gaps.iter().any(|&[a, b]| a <= t && t < b)
    }
    pub fn put(&mut self, key: Key) -> bool {
        self.clear_alignment();
        let keys = Arc::make_mut(&mut self.keys);
        match keys.binary_search_by_key(&key[0], |k| k[0]) {
            Ok(i) => keys[i] = key,
            Err(i) if keys.len() < MAX_KEYS => keys.insert(i, key),
            _ => return false,
        }
        true
    }
    pub fn position(&self, t: u32, mut b: Bounds) -> Bounds {
        if self.keys.is_empty() {
            return b;
        }
        let i = self.keys.partition_point(|k| k[0] <= t);
        let a = self.keys[i.saturating_sub(1)];
        let z = self.keys[i.min(self.keys.len() - 1)];
        let q = if z[0] > a[0] {
            (t - a[0]) as f64 / (z[0] - a[0]) as f64
        } else {
            0.
        };
        for j in 0..2 {
            b[j] = (a[j + 1] as f64 + (z[j + 1] as f64 - a[j + 1] as f64) * q).round() as u32
        }
        b
    }
}
impl Region {
    pub fn at(&self, time: f32) -> Bounds {
        self.motion.position(ms(time), self.bounds)
    }
    pub fn relocate(&mut self, time: f32, b: Bounds) -> bool {
        if self.motion.keys.is_empty() {
            self.motion.clear_alignment();
            self.bounds = b;
            true
        } else {
            b[2..] == self.bounds[2..] && self.motion.put([ms(time), b[0], b[1]])
        }
    }
}

#[cfg(test)]
mod skip_tests {
    use super::*;
    #[test]
    fn restore_subrange_and_multiple_skips() {
        let mut m = Motion::default();
        m.protect(100, 500);
        m.protect(600, 900);
        assert!(m.unprotect(200, 300));
        assert_eq!(&*m.gaps, &[[100, 200], [300, 500], [600, 900]]);
        assert!(m.active(200) && !m.active(300));
        assert!(m.unprotect(150, 700));
        assert_eq!(&*m.gaps, &[[100, 150], [700, 900]]);
        assert!(m.unprotect(0, 900));
        assert!(m.gaps.is_empty());
    }
    #[test]
    fn split_limit_is_atomic() {
        let mut m = Motion::default();
        for i in 0..32 {
            assert!(m.protect(i * 10, i * 10 + 8));
        }
        let before = m.clone();
        assert!(!m.unprotect(1, 3));
        assert!(!m.unprotect(7, 7));
        assert_eq!(m, before);
        assert!(m.unprotect(8, 10));
        assert!(Arc::ptr_eq(&m.gaps, &before.gaps));
        assert!(m.unprotect(0, 4));
        assert_eq!(m.gaps[0], [4, 8]);
    }
}
// Scale percent and clockwise angle in degrees, stored with a +90 offset.
impl Motion {
    pub fn pose(&self, t: u32) -> [u32; 2] {
        let keys = &self.poses;
        if keys.is_empty() || t < keys[0][0] {
            return [100, 90];
        }
        let i = keys.partition_point(|k| k[0] <= t);
        let a = keys[i - 1];
        let Some(b) = keys.get(i) else {
            return [a[1], a[2]];
        };
        let q = (t - a[0]) as f64 / (b[0] - a[0]) as f64;
        [1, 2].map(|j| (a[j] as f64 * (1. - q) + b[j] as f64 * q).round() as u32)
    }
}
pub fn similarity([percent, angle]: [u32; 2]) -> [f32; 2] {
    let (s, c) = (angle as f32 - 90.).to_radians().sin_cos();
    [c * percent as f32 / 100., s * percent as f32 / 100.]
}
impl Region {
    pub fn transformed(&self, t: u32, width: u32, height: u32) -> Result<Self, String> {
        let mut out = self.clone();
        out.bounds = self.motion.position(t, self.bounds);
        let pose = self.motion.pose(t);
        if pose == [100, 90] {
            return Ok(out);
        }
        let [a, b] = similarity(pose);
        let [x, y, w, h] = out.bounds;
        let (cx, cy) = (x as f32 + w as f32 / 2., y as f32 + h as f32 / 2.);
        let dx = (a.abs() * w as f32 + b.abs() * h as f32) / 2.;
        let dy = (a.abs() * h as f32 + b.abs() * w as f32) / 2.;
        let left = (cx - dx).floor() as u32;
        let top = (cy - dy).floor() as u32;
        let right = ((cx + dx).ceil() as u32).min(width);
        let bottom = ((cy + dy).ceil() as u32).min(height);
        let (nw, nh) = (right.saturating_sub(left), bottom.saturating_sub(top));
        if nw == 0 || nh == 0 || nw as u64 * nh as u64 > 16_000_000 {
            return Err("Transformed mask outside image or over 16 MP".into());
        }
        let mut data = Vec::with_capacity((nw * nh) as usize);
        let det = a * a + b * b;
        for j in top..bottom {
            let v = j as f32 + 0.5 - cy;
            for i in left..right {
                let u = i as f32 + 0.5 - cx;
                let sx = (a * u + b * v) / det + w as f32 / 2.;
                let sy = (a * v - b * u) / det + h as f32 / 2.;
                data.push(if sx >= 0. && sy >= 0. && sx < w as f32 && sy < h as f32 {
                    self.pixels
                        .as_ref()
                        .map_or(255, |p| p.sample(sx as u32, sy as u32, w, h))
                } else {
                    0
                });
            }
        }
        out.bounds = [left, top, nw, nh];
        out.pixels = Some(Arc::new(Bitmap { w: nw, h: nh, data }));
        Ok(out)
    }
}
#[test]
fn pose_interpolation_clips_and_preserves_holes() {
    let mut r = Region {
        motion: Default::default(),
        bounds: [0, 0, 11, 11],
        treatment: None,
        pixels: None,
    };
    let mut b = r.bitmap();
    b.data[60] = 0;
    r.pixels = Some(Arc::new(b));
    r.motion.poses = Arc::new(vec![[0, 100, 90], [1000, 130, 120]]);
    assert_eq!(r.motion.pose(500), [115, 105]);
    let o = r.transformed(1000, 16, 16).unwrap();
    assert_eq!(o.bounds, [0, 0, 16, 16]);
    let p = o.bitmap();
    assert_eq!(p.data[5 * 16 + 5], 0);
    assert_eq!(p.data[5 * 16 + 8], 255);
    assert_eq!(p.data[255], 0);
}

impl Region {
    // Sweep along one diagonal, preserving the original mask's soft coverage.
    pub fn shadow(&self, dx: i32, dy: i32, width: u32, height: u32) -> Option<Self> {
        let [x, y, w, h] = self.bounds;
        let steps = dx.abs().max(dy.abs());
        if steps == 0 || steps > 12 {
            return None;
        }
        let left = x.saturating_add_signed(dx.min(0));
        let top = y.saturating_add_signed(dy.min(0));
        let cols = (x + w + dx.max(0) as u32).min(width) - left;
        let rows = (y + h + dy.max(0) as u32).min(height) - top;
        if cols as u64 * rows as u64 > 8_000_000 {
            return None;
        }
        let mut mask = Bitmap {
            w: cols,
            h: rows,
            data: vec![0; (cols * rows) as usize],
        };
        for j in 0..h {
            for i in 0..w {
                let alpha = self.pixels.as_ref().map_or(255, |b| b.sample(i, j, w, h));
                if alpha == 0 {
                    continue;
                }
                for k in 0..=steps {
                    let u = (x - left + i) as i32 + dx * k / steps;
                    let v = (y - top + j) as i32 + dy * k / steps;
                    if (u as u32) < cols && (v as u32) < rows {
                        let p = &mut mask.data[(v as u32 * cols + u as u32) as usize];
                        *p = (*p).max(alpha);
                    }
                }
            }
        }
        Self::trim(mask, left, top)
    }
}
#[test]
fn shadow_clips_and_preserves_soft_pixels() {
    let r = Region {
        bounds: [1, 1, 2, 1],
        pixels: Some(Arc::new(Bitmap {
            w: 2,
            h: 1,
            data: vec![100, 255],
        })),
        motion: Default::default(),
        treatment: None,
    };
    let down = r.shadow(2, 2, 5, 4).unwrap();
    assert_eq!(down.bounds, [1, 1, 4, 3]);
    assert_eq!(
        down.bitmap().data,
        [100, 255, 0, 0, 0, 100, 255, 0, 0, 0, 100, 255]
    );
    let up = r.shadow(-2, -2, 5, 4).unwrap();
    assert_eq!(up.bounds, [0, 0, 3, 2]);
    assert_eq!(up.bitmap().data, [100, 255, 0, 0, 100, 255]);
}
