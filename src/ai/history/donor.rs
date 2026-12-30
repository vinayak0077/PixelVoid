// A previous source crop can reveal background now hidden by the mark.
// Only transfer pixels from outside the entire old box. Never borrow
// from a prior model output or change feathering around the new hole.
use super::*;
type Point = [i32; 2];
struct View<'a> {
    data: &'a [u8],
    crop: Bounds,
    hole: Bounds,
}
impl View<'_> {
    fn index(&self, [x, y]: Point, pad: i32) -> Option<usize> {
        let [l, t, w, h] = self.crop.map(|v| v as i32);
        if x < l + pad || y < t + pad || x + pad >= l + w || y + pad >= t + h {
            return None;
        }
        let [a, b, c, d] = self.hole.map(|v| v as i32);
        if x + pad >= a - 2 && x - pad < a + c + 2 && y + pad >= b - 2 && y - pad < b + d + 2 {
            return None;
        }
        Some(((y - t) * w + x - l) as usize * 3)
    }
    fn locate(&self, other: &View<'_>, p: Point, range: i32) -> Option<Point> {
        let stride = self.crop[2] as usize * 3;
        let dst = other.crop[2] as usize * 3;
        let start = self.index(p, 2)? - 2 * stride - 6;
        let mut best = (u32::MAX, p);
        let mut second = u32::MAX;
        for y in p[1] - range..=p[1] + range {
            for x in p[0] - range..=p[0] + range {
                let Some(q) = other.index([x, y], 2) else {
                    continue;
                };
                let j = q - 2 * dst - 6;
                let mut score = 0;
                for k in 0..5 {
                    let a = start + k * stride;
                    let b = j + k * dst;
                    for c in 0..15 {
                        score += self.data[a + c].abs_diff(other.data[b + c]) as u32;
                    }
                    if score > second.min(600) {
                        break;
                    }
                }
                if score < best.0 {
                    second = best.0;
                    best = (score, [x, y]);
                } else {
                    second = second.min(score)
                }
            }
        }
        (best.0 <= 375 && second > best.0 + 150).then_some(best.1)
    }
}
// Fit a continuous flow field to reciprocal 5x5 matches around a hole.
// Small rotations and changes of scale can give different displacements
// on opposite sides, even though both describe the same background.
#[derive(Clone, Copy)]
struct Match {
    p: Point,
    d: Point,
    side: usize,
}
#[derive(Clone, Copy)]
struct Flow {
    origin: Point,
    shift: Point,
    slopes: [[f32; 2]; 2],
}
impl Flow {
    fn predict(&self, p: Point) -> [f32; 2] {
        std::array::from_fn(|k| {
            self.shift[k] as f32
                + self.slopes[k][0] * (p[0] - self.origin[0]) as f32
                + self.slopes[k][1] * (p[1] - self.origin[1]) as f32
        })
    }
    fn agrees(&self, m: Match) -> bool {
        let d = self.predict(m.p);
        (0..2).all(|k| (d[k] - m.d[k] as f32).abs() <= 0.85)
    }
    fn fit(a: Match, b: Match, c: Match) -> Option<Self> {
        let dx = b.p[0] - a.p[0];
        let dy = b.p[1] - a.p[1];
        let ex = c.p[0] - a.p[0];
        let ey = c.p[1] - a.p[1];
        let det = dx * ey - dy * ex;
        if det.abs() < 128 {
            return None;
        }
        let slopes = std::array::from_fn(|k| {
            let u = b.d[k] - a.d[k];
            let v = c.d[k] - a.d[k];
            [
                (u * ey - v * dy) as f32 / det as f32,
                (v * dx - u * ex) as f32 / det as f32,
            ]
        });
        if slopes.iter().flatten().any(|v| v.abs() > 0.18) {
            return None;
        }
        Some(Self {
            origin: a.p,
            shift: a.d,
            slopes,
        })
    }
}
struct Guide<'a> {
    view: View<'a>,
    flow: Flow,
    support: Vec<Point>,
}
impl<'a> Guide<'a> {
    fn build(now: &View<'_>, entry: &'a Entry, learned: bool) -> Option<Self> {
        if entry.context[2] == 0 {
            return None;
        }
        let view = View {
            data: &entry.source,
            crop: entry.context,
            hole: entry.bounds,
        };
        let [x, y, w, h] = now.hole.map(|v| v as i32);
        let mut matches = Vec::<Match>::with_capacity(32);
        let range = if learned { 48 } else { 16 };
        for k in 0..8 {
            let u = x + (2 * k + 1) * w / 16;
            let v = y + (2 * k + 1) * h / 16;
            for (side, p) in [[u, y - 7], [u, y + h + 6], [x - 7, v], [x + w + 6, v]]
                .into_iter()
                .enumerate()
            {
                if matches.iter().any(|m| m.p == p) {
                    continue;
                }
                let Some(q) = now.locate(&view, p, range) else {
                    continue;
                };
                if view.locate(now, q, range) == Some(p) {
                    matches.push(Match {
                        p,
                        d: [q[0] - p[0], q[1] - p[1]],
                        side,
                    });
                }
            }
        }
        if matches.len() < 6 {
            return None;
        }
        let mut best = None;
        let mut count = 0;
        let mut consider = |flow: Flow| {
            let n = matches.iter().filter(|m| flow.agrees(**m)).count();
            if n > count {
                count = n;
                best = Some(flow)
            }
            n == matches.len()
        };
        for m in &matches {
            if consider(Flow {
                origin: m.p,
                shift: m.d,
                slopes: [[0.; 2]; 2],
            }) {
                break;
            }
        }
        if learned && matches.len() >= 8 {
            'fits: for i in 0..matches.len() - 2 {
                for j in i + 1..matches.len() - 1 {
                    for k in j + 1..matches.len() {
                        if let Some(fit) = Flow::fit(matches[i], matches[j], matches[k]) {
                            if consider(fit) {
                                break 'fits;
                            }
                        }
                    }
                }
            }
        }
        if count * 4 < matches.len() * 3 || count < 6 {
            return None;
        }
        let flow = best?;
        matches.retain(|m| flow.agrees(*m));
        if matches.iter().all(|m| m.side == matches[0].side) {
            return None;
        }
        if flow.slopes == [[0.; 2]; 2]
            && x + flow.shift[0] == entry.bounds[0] as i32
            && y + flow.shift[1] == entry.bounds[1] as i32
        {
            return None;
        }
        Some(Self {
            view,
            flow,
            support: matches.into_iter().map(|m| m.p).collect(),
        })
    }
    fn pixel(&self, p: Point) -> Option<[u8; 3]> {
        let d = self.flow.predict(p);
        if d.iter().any(|v| v.abs() > 48.) {
            return None;
        }
        let pt = [p[0] + d[0].round() as i32, p[1] + d[1].round() as i32];
        let offset = self.view.index(pt, 0)?;
        if self
            .support
            .iter()
            .filter(|a| a[0].abs_diff(p[0]) <= 48 && a[1].abs_diff(p[1]) <= 48)
            .take(2)
            .count()
            < 2
        {
            return None;
        }
        Some(std::array::from_fn(|c| self.view.data[offset + c]))
    }
}
pub(super) fn prepare(
    confirmed_motion: &mut bool,
    f: &mut Frame,
    r: &Region,
    ctx: Bounds,
    source: &[u8],
    past: Option<&Entry>,
    future: Option<&Entry>,
) -> Option<Region> {
    if ctx[2] == 0 || r.treatment?.feather != 0 || (past.is_none() && future.is_none()) {
        return None;
    }
    let now = View {
        data: source,
        crop: ctx,
        hole: r.bounds,
    };
    let before = past.and_then(|p| Guide::build(&now, p, r.motion.fusion));
    *confirmed_motion = before.as_ref().is_some_and(|g| g.support.len() >= 10);
    let after = future.and_then(|p| Guide::build(&now, p, true));
    if before.is_none() && after.is_none() {
        return None;
    }
    let mut mask = r.bitmap();
    let [x, y, w, _] = r.bounds;
    let mut changed = false;
    let data = Arc::make_mut(&mut f.2);
    for (n, val) in mask.data.iter_mut().enumerate() {
        if *val != 255 {
            continue;
        }
        let u = x + n as u32 % w;
        let v = y + n as u32 / w;
        let p = [u as i32, v as i32];
        let color = match (
            before.as_ref().and_then(|g| g.pixel(p)),
            after.as_ref().and_then(|g| g.pixel(p)),
        ) {
            (Some(a), Some(b)) => {
                // Reject inconsistent visibility rather than preferring whichever frame arrived first.
                if (0..3).any(|i| a[i].abs_diff(b[i]) > 12) {
                    continue;
                }
                std::array::from_fn(|i| ((a[i] as u16 + b[i] as u16 + 1) / 2) as u8)
            }
            (Some(c), None) | (None, Some(c)) => c,
            _ => continue,
        };
        let i = (v as usize * f.0 as usize + u as usize) * 3;
        data[i..i + 3].copy_from_slice(&color);
        *val = 0;
        changed = true;
    }
    changed.then(|| Region {
        pixels: Some(Arc::new(mask)),
        ..r.clone()
    })
}
