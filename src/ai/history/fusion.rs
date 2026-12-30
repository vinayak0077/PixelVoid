// CPU inference for five samples from each of three aligned RGB repairs.
// Requires only stack space. No recursive input from previous blends.
use super::{weights::*, Entry};
fn difference(a: &[u8], b: &[u8]) -> f32 {
    (0..3).map(|i| a[i].abs_diff(b[i]) as f32).sum::<f32>() / 3.
}
fn predict(x: [f32; 9]) -> [f32; 3] {
    let mut h = BIAS;
    for (i, v) in x.iter().enumerate() {
        let z = v.min(48.) / 16.;
        for j in 0..12 {
            h[j] += z * INPUT[i * 12 + j]
        }
    }
    let mut score = OFFSET;
    for i in 0..12 {
        for j in 0..3 {
            score[j] += h[i].max(0.) * OUTPUT[i * 3 + j]
        }
    }
    let top = score[0].max(score[1]).max(score[2]);
    let p = score.map(|s| (s - top).exp());
    let mut mix = p.map(|v| 0.7 * v / (p[0] + p[1] + p[2]));
    mix[0] += 0.3;
    mix
}

pub(super) fn pixel(
    frame: &[u8],
    prev: &Entry,
    mask: &[u8],
    width: usize,
    n: usize,
    q: usize,
) -> Option<[u8; 3]> {
    let h = mask.len() / width;
    for t in [n, q] {
        if t % width == 0 || t % width + 1 >= width || t / width == 0 || t / width + 1 >= h {
            return None;
        }
    }
    let samples = |i: usize, j: usize| {
        [
            &frame[3 * i..3 * i + 3],
            &prev.result[3 * j..3 * j + 3],
            &prev.prior[j][..3],
        ]
    };
    let centre = samples(n, q);
    let pairs = [(0, 1), (0, 2), (1, 2)];
    let mut features = [0.; 9];
    for (k, (a, b)) in pairs.into_iter().enumerate() {
        features[2 * k] = difference(centre[a], centre[b]);
    }
    for (i, j) in [
        (n - 1, q - 1),
        (n + 1, q + 1),
        (n - width, q - width),
        (n + width, q + width),
    ] {
        if mask[i] != 255 || mask[j] != 255 || prev.prior[j][3] == 0 {
            return None;
        }
        let local = samples(i, j);
        for (k, (a, b)) in pairs.into_iter().enumerate() {
            features[2 * k + 1] += 0.25 * difference(local[a], local[b]);
            features[6 + k] += 0.25 * difference(local[k], centre[k]);
        }
    }
    let mix = predict(features);
    Some(std::array::from_fn(|c| {
        (0..3)
            .map(|j| centre[j][c] as f32 * mix[j])
            .sum::<f32>()
            .round() as u8
    }))
}
