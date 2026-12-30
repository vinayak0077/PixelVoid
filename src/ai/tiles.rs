use super::*;

// Context extends beyond each tile's contribution. Origins may fall outside
// the source because infer() reflects both the RGB data and the hole mask.
fn grid<const N: usize>(r: &Region, b: &selection::Bitmap) -> Vec<Crop> {
    let [x, y, w, h] = r.bounds;
    let side = N as u32;
    let stride = side / 2;
    let cols = w.div_ceil(stride);
    let rows = h.div_ceil(stride);
    if w.max(h) <= side * 3 / 4 || w * h > 2_000_000 || cols * rows > 12 {
        return vec![];
    }
    let mut tiles = vec![];
    for j in 0..rows {
        for i in 0..cols {
            let left = i * stride;
            let top = j * stride;
            let mut marked = 0usize;
            for row in top..(top + stride).min(h) {
                let offset = (row * w) as usize;
                marked += b.data[offset + left as usize..offset + (left + stride).min(w) as usize]
                    .iter()
                    .filter(|&&v| v != 0)
                    .count();
            }
            // A nearly full interior tile has too little context. Prefer one
            // wider inference to hallucinating independent opaque sections.
            if marked * 4 > (stride * stride) as usize * 3 {
                return vec![];
            }
            tiles.push(Crop {
                x: (x + left) as i32 - (side / 4) as i32,
                y: (y + top) as i32 - (side / 4) as i32,
                step: 1.,
            });
        }
    }
    tiles
}
fn ramp(p: i32, n: i32) -> f32 {
    let edge = p.min(n - 1 - p);
    ((edge - n / 8) as f32 / (n / 8) as f32).clamp(0., 1.)
}
pub(super) fn region<const N: usize>(
    session: &mut Session,
    frame: &mut Frame,
    r: &Region,
    stop: &AtomicBool,
) -> Result<(), String> {
    let [x, y, w, h] = r.bounds;
    if w == 0
        || h == 0
        || w as u64 * h as u64 > 16_000_000
        || x.saturating_add(w) > frame.0
        || y.saturating_add(h) > frame.1
    {
        return Err("Keep the LaMa region inside the frame and below 16 MP.".into());
    }
    let mut coverage = r.bitmap();
    let grid = grid::<N>(r, &coverage);
    let mut accum = if grid.is_empty() {
        vec![]
    } else {
        vec![[0f32; 4]; (w * h) as usize]
    };
    let plane = N * N;
    let single = if grid.is_empty() {
        let crop = Crop::new::<N>(r.bounds, frame.0, frame.1);
        let Some(out) = infer::<N>(session, frame, r, &coverage, &crop, stop)? else {
            return Ok(());
        };
        Some((crop, out))
    } else {
        for c in grid {
            let left = (c.x + N as i32 / 8 - x as i32).max(0) as u32;
            let top = (c.y + N as i32 / 8 - y as i32).max(0) as u32;
            let right = ((c.x + 7 * N as i32 / 8 - x as i32) as u32).min(w);
            let bottom = ((c.y + 7 * N as i32 / 8 - y as i32) as u32).min(h);
            if !(top..bottom).any(|j| {
                coverage.data[(j * w + left) as usize..(j * w + right) as usize]
                    .iter()
                    .any(|&v| v != 0)
            }) {
                continue;
            }
            let Some(out) = infer::<N>(session, frame, r, &coverage, &c, stop)? else {
                continue;
            };
            for j in top..bottom {
                let v = (y + j) as i32 - c.y;
                for i in left..right {
                    let k = (j * w + i) as usize;
                    if coverage.data[k] == 0 {
                        continue;
                    }
                    let u = (x + i) as i32 - c.x;
                    let a = ramp(u, N as i32) * ramp(v, N as i32);
                    for ch in 0..3 {
                        accum[k][ch] += a * out[ch * plane + v as usize * N + u as usize];
                    }
                    accum[k][3] += a;
                }
            }
        }
        None
    };
    let feather = r.treatment.unwrap().feather as u32;
    let raw = (feather != 0).then(|| coverage.data.clone());
    coverage.feather(feather);
    let data = Arc::make_mut(&mut frame.2);
    for j in 0..h {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        for i in 0..w {
            let k = (j * w + i) as usize;
            let weight = raw
                .as_ref()
                .map_or(coverage.data[k], |v| coverage.data[k].min(v[k]))
                as f32
                / 255.;
            if weight == 0. {
                continue;
            }
            let dst = (((j + y) * frame.0 + x + i) * 3) as usize;
            for ch in 0..3 {
                let predicted = if let Some((c, out)) = &single {
                    let project = |p: u32, o: i32| ((p as i32 - o) as f32 + 0.5) / c.step - 0.5;
                    sample::<N>(&out[ch * plane..], project(x + i, c.x), project(y + j, c.y))
                } else {
                    accum[k][ch] / accum[k][3]
                };
                if !predicted.is_finite() {
                    return Err("Invalid LaMa pixels".into());
                }
                data[dst + ch] = (predicted * weight + data[dst + ch] as f32 * (1. - weight))
                    .round()
                    .clamp(0., 255.) as u8;
            }
        }
    }
    Ok(())
}
#[test]
fn overlap_covers_every_edge() {
    let r = Region {
        bounds: [5, 7, 747, 311],
        motion: Default::default(),
        pixels: None,
        treatment: None,
    };
    let mut b = r.bitmap();
    assert!(grid::<512>(&r, &b).is_empty());
    b.data.fill(0);
    let g = grid::<512>(&r, &b);
    assert_eq!(g.len(), 6);
    for j in 7..318 {
        for i in 5..752 {
            let total: f32 = g
                .iter()
                .map(|c| ramp(i - c.x, 512) * ramp(j - c.y, 512))
                .sum();
            assert!(total >= 1.);
        }
    }
}
