// Sparse long-range matches guide the dense matcher. All coordinates are
// relative to a transformed selection, never the full video frame.
use super::flow_match;
type Shift = (i32, i32);
const STEP: usize = 16;
const RANGE: usize = 24;

pub(super) struct Field {
    cols: usize,
    shifts: Vec<Option<Shift>>,
}

impl Field {
    pub(super) fn build(a: &[u8], b: &[u8], mask: &[u8], w: usize, learned: bool) -> Self {
        let h = mask.len() / w;
        let cols = w.div_ceil(STEP);
        let rows = h.div_ceil(STEP);
        // Bound the number of expensive searches independently of crop size.
        let mut stride = 1;
        while cols.div_ceil(stride) * rows.div_ceil(stride) > 128 {
            stride += 1
        }
        let mut seeds = vec![None; cols * rows];
        for (i, slot) in seeds.iter_mut().enumerate() {
            let x = i % cols * STEP + STEP / 2;
            let y = i / cols * STEP + STEP / 2;
            if x + 2 >= w || y + 2 >= h {
                continue;
            }
            let n = y * w + x;
            if mask[n] != 255 {
                continue;
            }
            let radius = if learned && (i % cols) % stride == 0 && (i / cols) % stride == 0 {
                64
            } else {
                RANGE
            };
            let Some(q) = flow_match(a, b, mask, w, n, radius) else {
                continue;
            };
            if q == n || flow_match(b, a, mask, w, q, radius) != Some(n) {
                continue;
            }
            *slot = Some(((q % w) as i32 - x as i32, (q / w) as i32 - y as i32));
        }
        // Require a local majority, including at least two independent
        // anchors. Never fill gaps by propagating another inferred vector.
        let mut shifts = vec![None; seeds.len()];
        for (i, slot) in shifts.iter_mut().enumerate() {
            let (x, y) = (i % cols, i / cols);
            let mut votes = [(0, 0); 9];
            let mut count = 0;
            for v in y.saturating_sub(1)..=(y + 1).min(rows - 1) {
                for u in x.saturating_sub(1)..=(x + 1).min(cols - 1) {
                    if let Some(d) = seeds[v * cols + u] {
                        votes[count] = d;
                        count += 1;
                    }
                }
            }
            if count < 2 {
                continue;
            }
            let votes = &votes[..count];
            *slot = votes.iter().copied().find(|d| {
                seeds[i].is_none_or(|s| s == *d)
                    && votes.iter().filter(|s| *s == d).count() * 2 > count
            });
        }
        if learned {
            // Fill cells between compatible independent measurements. Interpolate
            // across at most four cells per side and never cross a mask hole.
            for (i, slot) in shifts.iter_mut().enumerate() {
                if slot.is_some() {
                    continue;
                }
                let x = i % cols * STEP + STEP / 2;
                let y = i / cols * STEP + STEP / 2;
                if x >= w || y >= h || mask[y * w + x] != 255 {
                    continue;
                }
                let mut proposals = [None; 4];
                for (k, (dx, dy)) in [(1, 0), (0, 1), (1, 1), (1, -1)].into_iter().enumerate() {
                    let scan = |sign: i32| -> Option<(Shift, i32)> {
                        for step in 1..=4 {
                            let xx = (i % cols) as i32 + dx * step * sign;
                            let yy = (i / cols) as i32 + dy * step * sign;
                            if xx < 0 || yy < 0 || xx >= cols as i32 || yy >= rows as i32 {
                                return None;
                            }
                            for m in 1..=STEP as i32 {
                                let d = sign * ((step - 1) * STEP as i32 + m);
                                let u = (x as i32 + dx * d) as usize;
                                let v = (y as i32 + dy * d) as usize;
                                if u >= w || v >= h || mask[v * w + u] != 255 {
                                    return None;
                                }
                            }
                            if let Some(q) = seeds[yy as usize * cols + xx as usize] {
                                return Some((q, step));
                            }
                        }
                        None
                    };
                    if let (Some((l, j)), Some((r, k2))) = (scan(-1), scan(1)) {
                        if l.0.abs_diff(r.0) <= 3 && l.1.abs_diff(r.1) <= 3 {
                            let avg = |a: i32, b: i32| {
                                ((a * k2 + b * j) as f32 / (j + k2) as f32).round() as i32
                            };
                            proposals[k] = Some((avg(l.0, r.0), avg(l.1, r.1)));
                        }
                    }
                }
                let Some(&first) = proposals.iter().flatten().next() else {
                    continue;
                };
                let agrees = |q: &Shift| q.0.abs_diff(first.0) <= 1 && q.1.abs_diff(first.1) <= 1;
                if proposals.iter().flatten().all(agrees) && seeds[i].as_ref().is_none_or(agrees) {
                    *slot = Some(seeds[i].unwrap_or(first));
                }
            }
        }
        Self { cols, shifts }
    }

    pub(super) fn project(
        &self,
        a: &[u8],
        b: &[u8],
        mask: &[u8],
        w: usize,
        n: usize,
    ) -> Option<usize> {
        let (x, y) = (n % w, n / w);
        let (dx, dy) = self.shifts[(y / STEP) * self.cols + x / STEP]?;
        let u = x.checked_add_signed(dx as isize)?;
        let v = y.checked_add_signed(dy as isize)?;
        let h = mask.len() / w;
        if x == 0 || y == 0 || u == 0 || v == 0 || x.max(u) + 1 >= w || y.max(v) + 1 >= h {
            return None;
        }
        let q = v * w + u;
        let mut same = 0u32;
        let mut moved = 0u32;
        for j in [n - w, n, n + w] {
            for i in j - 1..=j + 1 {
                let k = i + q - n;
                if mask[i] != 255 || mask[k] != 255 {
                    return None;
                }
                for c in 0..3 {
                    let val = a[3 * i + c];
                    moved += val.abs_diff(b[3 * k + c]) as u32;
                    same += val.abs_diff(b[3 * i + c]) as u32;
                }
                if moved > 216 {
                    return None;
                }
            }
        }
        if moved * 2 + 27 >= same {
            return None;
        }
        let steps = u.abs_diff(x).max(v.abs_diff(y));
        for s in 1..steps {
            let xx = (x * (steps - s) + u * s + steps / 2) / steps;
            let yy = (y * (steps - s) + v * s + steps / 2) / steps;
            if mask[yy * w + xx] != 255 {
                return None;
            }
        }
        Some(q)
    }
}
