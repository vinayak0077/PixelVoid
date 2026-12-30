// Detect compact, connected light or dark fringes outside a selected mark.
// A ray must terminate in a stable background and never cross another stroke.
use super::*;
use crate::selection::{Bitmap, Region};
pub fn scan(m: &Media, at: f64, r: Region, stop: Stop) -> Result<Event, String> {
    let [x, y, w, h] = r.bounds;
    let l = x.saturating_sub(10);
    let t = y.saturating_sub(10);
    let cols = (x + w + 10).min(m.w) - l;
    let rows = (y + h + 10).min(m.h) - t;
    if cols as u64 * rows as u64 > 2_000_000 {
        return Err("Select a smaller area for edge detection (2 MP maximum).".into());
    }
    let mut c = ff();
    c.args(["-v", "error", "-threads", "2", "-filter_threads", "1"]);
    if !m.still {
        c.args(["-ss", &at.to_string()]);
    }
    let output = c
        .arg("-i")
        .arg(&m.path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &format!("crop={cols}:{rows}:{l}:{t}:exact=1,format=gray"),
            "-f",
            "rawvideo",
            "-",
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() || output.stdout.len() != (cols * rows) as usize {
        return Err("Could not read the selected frame.".into());
    }
    let mut mask = Bitmap {
        w: cols,
        h: rows,
        data: vec![0; output.stdout.len()],
    };
    let base = r.bitmap();
    for j in 0..h {
        let start = ((y - t + j) * cols + x - l) as usize;
        mask.data[start..start + w as usize]
            .copy_from_slice(&base.data[(j * w) as usize..((j + 1) * w) as usize]);
    }
    let (b, n) = detect(&output.stdout, mask, &stop)?;
    let mut changed = Region::trim(b, l, t).ok_or("Empty mask")?;
    changed.treatment = r.treatment;
    changed.motion = r.motion;
    changed.motion.temporal = false;
    Ok(Event::Halo(changed, n))
}
fn detect(img: &[u8], mut mask: Bitmap, stop: &AtomicBool) -> Result<(Bitmap, usize), String> {
    let w = mask.w as i32;
    let h = mask.h as i32;
    let mut votes = vec![0u8; img.len()];
    for y in 0..h {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        for x in 0..w {
            let i = (y * w + x) as usize;
            if mask.data[i] < 128 {
                continue;
            }
            for (dx, dy) in [
                (1, 0),
                (-1, 0),
                (0, 1),
                (0, -1),
                (1, 1),
                (-1, 1),
                (1, -1),
                (-1, -1),
            ] {
                if !(0..w).contains(&(x + 10 * dx)) || !(0..h).contains(&(y + 10 * dy)) {
                    continue;
                }
                let at = |k: i32| (i as i32 + k * (dy * w + dx)) as usize;
                if (1..=10).any(|k| mask.data[at(k)] != 0) {
                    continue;
                }
                let bg = img[at(9)] as i32;
                let diff = |k| img[at(k)] as i32 - bg;
                if [7, 8, 10].iter().any(|&k| diff(k).abs() > 8) || diff(1).abs() < 17 {
                    continue;
                }
                let sign = diff(1).signum();
                let mut end = 0;
                for k in 1..=6 {
                    if diff(k) * sign < 10 {
                        break;
                    }
                    end = k;
                }
                if end == 0 || (end + 1..=7).any(|k| diff(k).abs() > 9) {
                    continue;
                }
                for k in 1..=end {
                    let v = &mut votes[at(k)];
                    *v = v.saturating_add(1);
                }
            }
        }
    }
    let mut count = 0;
    for (i, &v) in votes.iter().enumerate() {
        if v == 0 {
            continue;
        }
        let nearby = [
            i.wrapping_sub(1),
            i + 1,
            i.wrapping_sub(w as usize),
            i + w as usize,
        ]
        .iter()
        .filter(|&&j| {
            votes.get(j).is_some_and(|a| *a > 0) && (i % w as usize).abs_diff(j % w as usize) <= 1
        })
        .count();
        if nearby >= 2 || (nearby == 1 && v >= 2) {
            mask.data[i] = 255;
            count += 1;
        }
    }
    if count < 3 {
        return Err(
            "No clear shadow or outline found. Try a tighter mask or use the arrows.".into(),
        );
    }
    Ok((mask, count))
}
#[test]
fn halo_light_dark_and_ambiguity() {
    let mut b = Bitmap {
        w: 48,
        h: 48,
        data: vec![0; 48 * 48],
    };
    for y in 16..32 {
        b.data[y * 48 + 16..y * 48 + 32].fill(255);
    }
    for ink in [70, 190] {
        let mut img = vec![130; 48 * 48];
        for y in 16..32 {
            img[y * 48 + 32..y * 48 + 35].fill(ink);
        }
        img[12 * 48 + 11] = ink;
        let (out, n) = detect(&img, b.clone(), &AtomicBool::new(false)).unwrap();
        assert!(n >= 40 && n <= 48);
        assert_eq!(out.data[22 * 48 + 34], 255);
        assert_eq!(out.data[22 * 48 + 35], 0);
        assert_eq!(out.data[12 * 48 + 11], 0);
    }
    assert!(detect(&vec![130; 48 * 48], b.clone(), &AtomicBool::new(false)).is_err());
    assert!(detect(&vec![130; 48 * 48], b, &AtomicBool::new(true)).is_err());
}
