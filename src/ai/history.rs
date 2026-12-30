// One export owns this cache. Every entry refers to a fixed plan region.
// A local hit requires equality over all source bytes consumed by the model.
mod donor;
mod field;
mod fusion;
mod weights;
use super::*;
use selection::Bounds;
const CAP: usize = 12 * 1024 * 1024;
struct Entry {
    bounds: Bounds,
    pose: [u32; 2],
    conditioned: bool,
    isolated: bool,
    context: Bounds,
    source: Vec<u8>,
    result: Vec<u8>,
    // RGB from the previous raw repair, warped to this entry. Alpha marks validity.
    prior: Vec<[u8; 4]>,
    border: Vec<u8>,
    at: u32,
}
#[derive(Default)]
pub(super) struct History {
    slots: Vec<Option<Entry>>,
    future: Vec<Option<Entry>>,
    crowded: Vec<bool>,
    bytes: usize,
    #[cfg(test)]
    pub hits: usize,
}
fn capture(frame: &Frame, [x, y, w, h]: Bounds) -> Vec<u8> {
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for j in y..y + h {
        let off = ((j * frame.0 + x) * 3) as usize;
        data.extend_from_slice(&frame.2[off..off + 3 * w as usize]);
    }
    data
}
fn context([x, y, w, h]: Bounds, fw: u32, fh: u32, side: u32) -> Bounds {
    if !matches!(side, 512 | 1024) || w.max(h) > side * 3 / 4 {
        return [0; 4];
    }
    let offset = |v: u32, n: u32, len: u32| {
        v.saturating_sub((side - n) / 2)
            .min(len.saturating_sub(side))
    };
    [
        offset(x, w, fw),
        offset(y, h, fh),
        side.min(fw),
        side.min(fh),
    ]
}
fn border(f: &Frame, [x, y, w, h]: Bounds) -> Vec<u8> {
    let mut samples = Vec::with_capacity(192);
    let mut point = |u: u32, v: u32| {
        if u < f.0 && v < f.1 {
            let off = ((v * f.0 + u) * 3) as usize;
            samples.extend_from_slice(&f.2[off..off + 3]);
        }
    };
    for k in 0..16 {
        let i = x + w * k / 16;
        let j = y + h * k / 16;
        point(i, y.wrapping_sub(3));
        point(i, y + h + 2);
        point(x.wrapping_sub(3), j);
        point(x + w + 2, j);
    }
    samples
}
fn consistent(a: &[u8], b: &[u8]) -> bool {
    a.len() >= 48
        && a.len() == b.len()
        && a.iter()
            .zip(b)
            .map(|(&x, &y)| x.abs_diff(y) as usize)
            .sum::<usize>()
            <= a.len() * 8
}
// Dense integer block flow inside the hard ROI. A displaced match must
// also land back at the original pixel when the two frames are exchanged.
fn aligned(a: &[u8], b: &[u8], mask: &[u8], w: usize, n: usize) -> Option<usize> {
    let h = mask.len() / w;
    let x = n % w;
    let y = n / w;
    if x < 2 || x + 2 >= w || y < 2 || y + 2 >= h {
        return Some(n);
    }
    let radius = if mask.len() <= 131072 { 4 } else { 2 };
    let q = flow_match(a, b, mask, w, n, radius)?;
    if q != n && flow_match(b, a, mask, w, q, radius) != Some(n) {
        return None;
    }
    Some(q)
}
fn flow_match(a: &[u8], b: &[u8], mask: &[u8], w: usize, n: usize, r: usize) -> Option<usize> {
    let h = mask.len() / w;
    let (x, y) = (n % w, n / w);
    let patch = [
        n,
        n - 1,
        n + 1,
        n - w,
        n + w,
        n - w - 1,
        n - w + 1,
        n + w - 1,
        n + w + 1,
    ];
    if patch.iter().any(|&i| mask[i] != 255) {
        return Some(n);
    }
    let cost = |j: usize, cut: u32| {
        let mut sum = 0;
        for i in patch {
            let q = i + j - n;
            if mask[q] != 255 {
                return u32::MAX;
            }
            for c in 0..3 {
                sum += a[3 * i + c].abs_diff(b[3 * q + c]) as u32;
            }
            if sum > cut {
                return u32::MAX;
            }
        }
        sum
    };
    let base = cost(n, u32::MAX);
    if base <= 54 {
        return Some(n);
    }
    let mut best = (base, n);
    let mut second = u32::MAX;
    for v in y.saturating_sub(r).max(1)..=(y + r).min(h - 2) {
        for u in x.saturating_sub(r).max(1)..=(x + r).min(w - 2) {
            let j = v * w + u;
            if j == n {
                continue;
            }
            let d = cost(j, second.min(270));
            if d < best.0 {
                second = best.0;
                best = (d, j)
            } else {
                second = second.min(d)
            }
        }
    }
    if best.1 != n && best.0 <= 216 && best.0 + 54 < second && best.0 * 2 < base {
        let (u, v) = (best.1 % w, best.1 / w);
        let steps = u.abs_diff(x).max(v.abs_diff(y));
        for k in 1..steps {
            let xx = (x * (steps - k) + u * k + steps / 2) / steps;
            let yy = (y * (steps - k) + v * k + steps / 2) / steps;
            if mask[yy * w + xx] != 255 {
                return None;
            }
        }
        Some(best.1)
    } else if base <= 324 {
        Some(n)
    } else {
        None
    }
}
#[test]
fn flow_local_motion_and_holes() {
    let w = 40usize;
    let b: Vec<u8> = (0..w * w)
        .flat_map(|i| {
            [
                ((i * 139 + i * i * 57 + i / 17) % 251) as u8,
                ((i * 53 + i / 11) % 239) as u8,
                (i % 217) as u8,
            ]
        })
        .collect();
    let mut a = b.clone();
    let mut m = vec![255; w * w];
    for y in 5..35 {
        for x in 5..35 {
            let n = y * w + x;
            let q = if y < 20 { n + 4 } else { n - 3 };
            a[3 * n..3 * n + 3].copy_from_slice(&b[3 * q..3 * q + 3]);
        }
    }
    for y in [10, 26] {
        for x in 10..30 {
            let n = y * w + x;
            assert_eq!(
                aligned(&a, &b, &m, w, n),
                Some(if y < 20 { n + 4 } else { n - 3 })
            );
        }
    }
    let n = 10 * w + 15;
    m[n + 2] = 0;
    assert_ne!(aligned(&a, &b, &m, w, n), Some(n + 4));
}
#[test]
fn residual_motion_and_mask_boundaries() {
    let b: Vec<_> = (0..81usize)
        .flat_map(|i| [((i * i * 17 + i * 13) % 239) as u8; 3])
        .collect();
    let mut a = b.clone();
    a.copy_within(3.., 0);
    let mut mask = vec![255; 81];
    assert_eq!(aligned(&a, &b, &mask, 9, 40), Some(41));
    mask[42] = 0;
    assert_ne!(aligned(&a, &b, &mask, 9, 40), Some(41));
    assert_eq!(aligned(&vec![255; 243], &b, &mask, 9, 40), None);
}
impl Entry {
    fn cost(&self) -> usize {
        self.prior.len() * 4 + self.result.len() + self.source.len() + self.border.len()
    }
}
fn proximity(plan: &Plan, at: u32) -> Vec<bool> {
    let boxes: Vec<[i64; 4]> = plan
        .regions
        .iter()
        .map(|r| {
            let [x, y, w, h] = r.motion.position(at, r.bounds).map(i64::from);
            let extra = if r.motion.pose(at) == [100, 90] {
                0
            } else {
                w + h
            };
            [x - extra, y - extra, x + w + extra, y + h + extra]
        })
        .collect();
    boxes
        .iter()
        .enumerate()
        .map(|(i, a)| {
            boxes.iter().enumerate().any(|(j, b)| {
                i != j
                    && a[0] < b[2] + 64
                    && a[2] + 64 > b[0]
                    && a[1] < b[3] + 64
                    && a[3] + 64 > b[1]
            })
        })
        .collect()
}
impl History {
    #[cfg(test)]
    pub(super) fn future_count(&self) -> usize {
        self.future.iter().flatten().count()
    }
    pub(super) fn clear_future(&mut self) {
        self.future.clear()
    }
    // Neighbouring selections are never clean donor material. Include inactive
    // boxes as their contents may still be visible during a protected span.
    pub(super) fn layout(&mut self, plan: &Plan, at: u32) {
        self.crowded = proximity(plan, at);
    }
    pub(super) fn lookahead(&mut self, plan: &Plan, f: &Frame, at: u32, next: u32) {
        self.clear_future();
        if next <= at || next - at > 100 {
            return;
        }
        let blocked = proximity(plan, next);
        let mut remaining = 4 * 1024 * 1024usize;
        self.future.resize_with(plan.regions.len(), || None);
        for (i, src) in plan.regions.iter().enumerate() {
            if blocked[i]
                || !is_ai(src)
                || !src.motion.temporal
                || !src.motion.fusion
                || !src.treatment.is_some_and(|t| t.feather == 0)
                || !src.motion.active(at)
                || !src.motion.active(next)
                || src.motion.gaps.iter().any(|&[a, b]| a < next && b > at)
                || src.motion.pose(at) != src.motion.pose(next)
                || src.bounds[2].max(src.bounds[3]) > 768
            {
                continue;
            }
            let Ok(r) = src.transformed(next, f.0, f.1) else {
                continue;
            };
            let [x, y, w, h] = r.bounds;
            if w == 0
                || h == 0
                || w.max(h) > 768
                || x.saturating_add(w) > f.0
                || y.saturating_add(h) > f.1
            {
                continue;
            }
            let left = x.saturating_sub(64);
            let top = y.saturating_sub(64);
            let crop = [
                left,
                top,
                (x + w).saturating_add(64).min(f.0) - left,
                (y + h).saturating_add(64).min(f.1) - top,
            ];
            let bytes = (crop[2] * crop[3] * 3) as usize;
            if bytes > remaining {
                continue;
            }
            remaining -= bytes;
            self.future[i] = Some(Entry {
                bounds: r.bounds,
                pose: r.motion.pose(next),
                conditioned: false,
                isolated: true,
                context: crop,
                source: capture(f, crop),
                result: Vec::new(),
                prior: Vec::new(),
                border: Vec::new(),
                at: next,
            });
        }
    }
    pub fn forget(&mut self, i: usize) {
        if let Some(Some(old)) = self.slots.get_mut(i).map(Option::take) {
            self.bytes -= old.cost();
        }
    }
    pub fn repair(
        &mut self,
        i: usize,
        r: &Region,
        at: u32,
        side: u32,
        f: &mut Frame,
        run: impl FnOnce(&mut Frame, &Region) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.slots.len() <= i {
            self.slots.resize_with(i + 1, || None)
        }
        let old = self.slots[i].take();
        if let Some(v) = &old {
            self.bytes -= v.cost()
        }
        let [x, y, w, h] = r.bounds;
        if w == 0
            || h == 0
            || x.saturating_add(w) > f.0
            || y.saturating_add(h) > f.1
            || w as u64 * h as u64 > 1_048_576
        {
            return run(f, r);
        }
        let pose = r.motion.pose(at);
        let ctx = context(r.bounds, f.0, f.1, side);
        let temporal = r.motion.temporal;
        if ctx[2] == 0 && !temporal {
            return run(f, r);
        }

        let ring = if temporal {
            border(f, r.bounds)
        } else {
            vec![]
        };
        let prev = old.as_ref().filter(|v| {
            v.pose == pose
                && v.bounds[2..] == [w, h]
                && at > v.at
                && at - v.at <= 100
                && !r.motion.gaps.iter().any(|&[a, b]| a < at && b > v.at)
        });
        let isolated = !self.crowded.get(i).copied().unwrap_or(false);
        let future = self
            .future
            .get(i)
            .and_then(Option::as_ref)
            .filter(|_| isolated);
        let hit = prev.is_some_and(|v| {
            future.is_none()
                && !v.conditioned
                && ctx[2] > 0
                && v.bounds == r.bounds
                && v.context == ctx
                && (pose == [100, 90]
                    || r.motion.position(at, r.bounds) == r.motion.position(v.at, r.bounds))
                && v.source
                    .chunks_exact(ctx[2] as usize * 3)
                    .enumerate()
                    .all(|(j, row)| {
                        let off = 3 * ((ctx[1] as usize + j) * f.0 as usize + ctx[0] as usize);
                        row == &f.2[off..off + row.len()]
                    })
        });
        if hit {
            #[cfg(test)]
            {
                self.hits += 1;
            }
            let mut entry = old.unwrap();
            let data = Arc::make_mut(&mut f.2);
            for (j, row) in entry.result.chunks_exact(w as usize * 3).enumerate() {
                let off = 3 * ((y as usize + j) * f.0 as usize + x as usize);
                data[off..off + row.len()].copy_from_slice(row);
            }
            // An identical frame replaces the older motion link.
            entry.prior = Vec::new();
            entry.at = at;
            entry.isolated = isolated;
            self.bytes += entry.cost();
            self.slots[i] = Some(entry);
            return Ok(());
        }
        let source = capture(f, ctx);
        let mut confirmed_motion = false;
        let guided = donor::prepare(
            &mut confirmed_motion,
            f,
            r,
            ctx,
            &source,
            prev.filter(|p| temporal && isolated && p.isolated),
            future.filter(|p| {
                temporal && r.motion.fusion && p.bounds[2..] == [w, h] && p.pose == pose
            }),
        );
        run(f, guided.as_ref().unwrap_or(r))?;
        let result = capture(f, r.bounds);
        // Preserve only raw samples. Never feed blended output back.
        let mut prior = Vec::new();
        let stable = prev.filter(|p| {
            temporal
                && (pose == [100, 90]
                    || (x > 0
                        && y > 0
                        && x + w < f.0
                        && y + h < f.1
                        && p.bounds[0] > 0
                        && p.bounds[1] > 0
                        && p.bounds[0] + w < f.0
                        && p.bounds[1] + h < f.1))
                && ((p.bounds[0].abs_diff(x) <= 16
                    && p.bounds[1].abs_diff(y) <= 16
                    && consistent(&ring, &p.border))
                    || (r.motion.fusion
                        && confirmed_motion
                        && p.bounds[0].abs_diff(x) <= 72
                        && p.bounds[1].abs_diff(y) <= 72))
        });
        if let Some(p) = stable {
            let mut mask = guided.as_ref().unwrap_or(r).bitmap();
            mask.feather(r.treatment.unwrap().feather as u32);
            if let Some(m) = &r.pixels {
                for (i, value) in mask.data.iter_mut().enumerate() {
                    if m.sample(i as u32 % w, i as u32 / w, w, h) != 255 {
                        *value = 0
                    }
                }
            }
            let width = w as usize;
            let field = field::Field::build(&result, &p.result, &mask.data, width, r.motion.fusion);
            if self.bytes + source.len() + result.len() + ring.len() + mask.data.len() * 4 <= CAP {
                prior = vec![[0; 4]; mask.data.len()];
            }
            let data = Arc::make_mut(&mut f.2);
            for j in 0..h as usize {
                let base = (((y + j as u32) * f.0 + x) * 3) as usize;
                let row = &mut data[base..base + width * 3];
                for (u, px) in row.chunks_exact_mut(3).enumerate() {
                    let n = j * width + u;
                    if mask.data[n] != 255 {
                        continue;
                    }
                    let Some(q) = field
                        .project(&result, &p.result, &mask.data, width, n)
                        .or_else(|| aligned(&result, &p.result, &mask.data, width, n))
                    else {
                        continue;
                    };
                    let last = &p.result[3 * q..3 * q + 3];
                    if !px.iter().zip(last).all(|(&a, &b)| a.abs_diff(b) <= 18) {
                        continue;
                    }
                    if let Some(slot) = prior.get_mut(n) {
                        *slot = [last[0], last[1], last[2], 255];
                    }
                    let older = p.prior.get(q).filter(|sample| {
                        sample[3] == 255
                            && (0..3).all(|c| {
                                sample[c].abs_diff(px[c]) <= 18 && sample[c].abs_diff(last[c]) <= 12
                            })
                    });
                    if r.motion.fusion && older.is_some() {
                        if let Some(rgb) = fusion::pixel(&result, p, &mask.data, width, n, q) {
                            px.copy_from_slice(&rgb);
                            continue;
                        }
                    }
                    for c in 0..3 {
                        let a = px[c] as u16;
                        let b = last[c] as u16;
                        px[c] = match older {
                            Some(prev) => (5 * a + 2 * b + prev[c] as u16 + 4) / 8,
                            None => (3 * a + b + 2) / 4,
                        } as u8;
                    }
                }
            }
        }
        let item = Entry {
            bounds: r.bounds,
            conditioned: guided.is_some(),
            isolated,
            pose,
            context: ctx,
            source,
            result,
            prior,
            border: ring,
            at,
        };
        if self.bytes + item.cost() <= CAP {
            self.bytes += item.cost();
            self.slots[i] = Some(item)
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_reuse_and_invalidation() {
        let (mut f, mut r) = benchmark::fixture();
        let mut h = History::default();
        let repair = |f: &mut Frame, _: &Region| {
            Arc::make_mut(&mut f.2)[(255 * 640 + 312) * 3] = 74;
            Ok(())
        };
        let original = f.clone();
        h.repair(0, &r, 0, 512, &mut f, repair).unwrap();
        let ptr = h.slots[0].as_ref().unwrap().source.as_ptr();
        let cost = h.bytes;
        let mut next = original.clone();
        Arc::make_mut(&mut next.2)[0] = 22;
        h.repair(0, &r, 40, 512, &mut next, |_, _| {
            panic!("unnecessary inference")
        })
        .unwrap();
        assert_eq!(next.2[0], 22);
        assert_eq!(h.bytes, cost);
        assert_eq!(h.slots[0].as_ref().unwrap().source.as_ptr(), ptr);
        assert_eq!(next.2[(255 * 640 + 312) * 3], 74);
        let mut changed = original.clone();
        Arc::make_mut(&mut changed.2)[300] = 15;
        h.repair(0, &r, 80, 512, &mut changed, repair).unwrap();
        r.motion.protect(85, 99);
        let mut next = original.clone();
        Arc::make_mut(&mut next.2)[300] = 15;
        h.repair(0, &r, 120, 512, &mut next, repair).unwrap();
        assert_eq!(h.hits, 1);
    }
    #[test]
    fn temporal_tracks_and_rejects_changes() {
        let (mut f, mut r) = benchmark::fixture();
        r.motion.temporal = true;
        let mut b = r.bitmap();
        b.data[1] = 0;
        r.pixels = Some(Arc::new(b));
        let mut history = History::default();
        for (i, value, expected) in [(0, 70, 70), (1, 82, 79), (2, 145, 145), (3, 157, 157)] {
            r.bounds[0] = 294 + i;
            let off = ((236 * 640 + r.bounds[0]) * 3) as usize;
            Arc::make_mut(&mut f.2).fill(if i == 3 { 180 } else { 74 });
            history
                .repair(0, &r, i * 40, 512, &mut f, |f, _| {
                    Arc::make_mut(&mut f.2)[off] = value;
                    Ok(())
                })
                .unwrap();
            assert_eq!(f.2[off], expected);
            assert_eq!(f.2[off + 3], if i == 3 { 180 } else { 74 });
        }
    }
}

#[test]
fn bidirectional_exposed_background() {
    let (_, mut r) = benchmark::fixture();
    r.bounds = [88, 64, 32, 28];
    r.motion.temporal = true;
    r.motion.fusion = true;
    let mut seed = 9u32;
    let background: Vec<u8> = (0..240 * 156 * 3)
        .map(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 24) as u8
        })
        .collect();
    let context = [0, 0, 240, 156];
    let donor = |x: u32, different: bool| {
        let mut source = background.clone();
        if different {
            source[(78 * 240 + 104) * 3] ^= 128
        }
        Entry {
            source,
            bounds: [x, 64, 32, 28],
            context,
            pose: [100, 90],
            isolated: true,
            conditioned: false,
            at: 0,
            result: vec![],
            border: vec![],
            prior: vec![],
        }
    };
    let past = donor(48, false);
    let future = donor(128, true);
    let mut f = Frame(240, 156, Arc::new(background.clone()));
    for y in 64..92 {
        Arc::make_mut(&mut f.2)[(y * 240 + 88) * 3..(y * 240 + 120) * 3].fill(255)
    }
    let source = capture(&f, context);
    let mut ok = false;
    let mask = donor::prepare(
        &mut ok,
        &mut f,
        &r,
        context,
        &source,
        Some(&past),
        Some(&future),
    )
    .unwrap()
    .bitmap();
    assert!(ok);
    assert_eq!(mask.data[14 * 32 + 16], 255);
    assert_eq!(mask.data[14 * 32 + 15], 0);
    assert_eq!(mask.data.iter().filter(|&&x| x == 255).count(), 1);
    for i in 0..background.len() {
        if i / 3 != 78 * 240 + 104 {
            assert_eq!(f.2[i], background[i])
        }
    }
}
#[test]
fn learned_long_flow() {
    let w = 176;
    let mut seed = 308u32;
    let b: Vec<u8> = (0..w * 96 * 3)
        .map(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 24) as u8
        })
        .collect();
    let mut a = b.clone();
    a.copy_within(3 * 43.., 0);
    let mut mask = vec![255; w * 96];
    let n = 40 * w + 40;
    let f = field::Field::build(&a, &b, &mask, w, true);
    assert_eq!(f.project(&a, &b, &mask, w, n), Some(n + 43));
    mask[n + 16] = 0;
    assert_eq!(f.project(&a, &b, &mask, w, n), None);
}
