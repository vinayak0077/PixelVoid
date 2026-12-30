use super::*;
use iced::advanced::{self as adv, image::Renderer as _, Renderer as _};
use selection::{Bounds, History, Pos, Region};
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Tool {
    #[default]
    Box,
    Brush,
    Erase,
    Polygon,
    Move,
    Pan,
}
#[derive(Debug, Clone)]
pub enum Edit {
    Imported(Region),
    #[cfg(windows)]
    Position(Bounds),
    Morph(bool),
    Shadow(i32, i32),
    Join,
    Split,
    Tool(Tool),
    Radius(u16),
    Opacity(u8),
    Feather(u8),
    Fit,
    Compare,
    Divider(f32),
    Delete,
    Next,
    Finish,
    Escape,
    Down(Pos, bool),
    Drag(Pos, Pos),
    Release(Pos),
    Up,
    Zoom(Pos, f32),
    StartPan,
    Redo,
    Peek(bool),
}
enum Gesture {
    Box(Pos, Pos),
    Stroke(Vec<Pos>),
    Move(usize, Pos, Bounds, Option<Pos>),
    Pan,
    Wipe,
}
pub struct Editor {
    pub hist: History,
    pub tool: Tool,
    pub radius: u16,
    pub feather: u8,
    pub opacity: u8,
    pub zoom: f32,
    pan: Pos,
    gesture: Option<Gesture>,
    polygon: Vec<Pos>,
    overlays: Vec<Option<(Arc<selection::Bitmap>, w::image::Handle)>>,
    pub compare: bool,
    pub split: bool,
    pub join: bool,
    pub divider: f32,
    pub original: Option<w::image::Handle>,
    pub peek: bool,
}
impl Default for Editor {
    fn default() -> Self {
        Self {
            hist: History::default(),
            tool: Tool::Box,
            radius: 12,
            feather: 0,
            opacity: 32,
            zoom: 1.,
            pan: [0.; 2],
            gesture: None,
            polygon: vec![],
            overlays: vec![],
            compare: false,
            split: false,
            join: false,
            divider: 0.5,
            original: None,
            peek: false,
        }
    }
}
// For small, high contrast marks, sample the light common to all
// channels. A dark, clean rim distinguishes the subject from its box.
// Ambiguous selections retain the ordinary rectangular Fill operation.
fn bright_mark(
    img: &w::image::Handle,
    m: &Media,
    [x, y, w, h]: Bounds,
) -> Option<(Arc<selection::Bitmap>, Option<u8>)> {
    let w::image::Handle::Rgba {
        width,
        height,
        pixels,
        ..
    } = img
    else {
        return None;
    };
    if (*width, *height) != (m.w, m.h)
        || w.min(h) < 12
        || w.max(h) > 1024
        || x + w > m.w
        || y + h > m.h
    {
        return None;
    }
    let mut light = Vec::with_capacity((w * h) as usize);
    let mut rim = 0u8;
    for j in 0..h {
        let start = 4 * ((y + j) * m.w + x) as usize;
        for (i, p) in pixels[start..start + 4 * w as usize]
            .chunks_exact(4)
            .enumerate()
        {
            let v = p[0].min(p[1]).min(p[2]);
            if j < 2 || j + 2 >= h || i < 2 || i + 2 >= w as usize {
                rim = rim.max(v);
            }
            light.push(v);
        }
    }
    let peak = *light.iter().max()?;
    if rim > 130 || peak.saturating_sub(rim) < 50 {
        return None;
    }
    let threshold = rim + (peak - rim) / 4;
    let size = light.len();
    let stride = w as usize;
    let mut data = vec![0u8; size];
    let mut count = 0;
    for (i, &v) in light.iter().enumerate() {
        if v <= threshold {
            continue;
        }
        count += 1;
        for row in [i - stride, i, i + stride] {
            data[row - 1..=row + 1].fill(255);
        }
    }
    if count < 12 || count * 200 < size || count * 2 > size {
        return None;
    }
    // Estimate transmission only for an isolated, nearly neutral light
    // overlay. Compare its interior with the local ring in each RGB channel.
    // A uniform alpha keeps the texture in the core. Edge coverage varies.
    let fallback = || {
        (
            Arc::new(selection::Bitmap {
                w,
                h,
                data: data.clone(),
            }),
            None,
        )
    };
    let mut core = [0f32; 3];
    let mut surround = [0f32; 3];
    let mut nc = 0;
    let mut ns = 0;
    let mut ring = data.clone();
    let rgb = |i: usize| {
        let start = 4 * ((y as usize + i / stride) * m.w as usize + x as usize + i % stride);
        [
            pixels[start] as f32,
            pixels[start + 1] as f32,
            pixels[start + 2] as f32,
        ]
    };
    for (i, &v) in data.iter().enumerate() {
        if v == 0 {
            continue;
        }
        let (a, b) = (i % stride, i / stride);
        let is_core = light[i] > threshold
            && [i - stride, i + stride, i - 1, i + 1]
                .iter()
                .all(|&j| light[j] > threshold);
        if is_core {
            nc += 1;
            let p = rgb(i);
            for c in 0..3 {
                core[c] += p[c];
            }
        }
        if [i - stride, i + stride, i - 1, i + 1]
            .iter()
            .any(|&j| data[j] == 0)
        {
            for row in b.saturating_sub(4)..=(b + 4).min(h as usize - 1) {
                let line = &mut ring[row * stride..(row + 1) * stride];
                line[a.saturating_sub(4)..=(a + 4).min(stride - 1)].fill(255);
            }
        }
    }
    for i in 0..size {
        if ring[i] != 0 && data[i] == 0 {
            ns += 1;
            let p = rgb(i);
            for c in 0..3 {
                surround[c] += p[c];
            }
        }
    }
    if nc < 24 || ns < 24 {
        return Some(fallback());
    }
    let back = surround.map(|v| v / ns as f32);
    let strength: [f32; 3] =
        std::array::from_fn(|c| (core[c] / nc as f32 - back[c]) / (255. - back[c]).max(1.));
    let alpha = strength.iter().sum::<f32>() / 3.;
    if !(0.15..=0.76).contains(&alpha) || strength.iter().any(|v| (v - alpha).abs() > 0.055) {
        return Some(fallback());
    }
    let opacity = (alpha * 100.).round() as u8;
    let mut coverage = vec![0u8; size];
    let mut uniform = 0;
    for (i, &v) in data.iter().enumerate() {
        if v == 0 {
            continue;
        }
        let p = rgb(i);
        let level = (0..3)
            .map(|c| (p[c] - back[c]) / (255. - back[c]).max(1.))
            .sum::<f32>()
            / 3.;
        if (level - alpha).abs() < 0.085 {
            uniform += 1;
        }
        if light[i] <= rim || level < 0.06 {
            continue;
        }
        let weight = if level >= alpha - 0.085 {
            1.
        } else {
            level / alpha
        };
        coverage[i] = (weight * 255.).round() as u8;
    }
    if uniform * 4 < count * 3 {
        return Some(fallback());
    }
    Some((
        Arc::new(selection::Bitmap {
            w,
            h,
            data: coverage,
        }),
        Some(opacity),
    ))
}

fn rect(a: Pos, b: Pos) -> Bounds {
    let [x, y] = a.map(|v| v.round() as u32);
    let [u, v] = b.map(|v| v.round() as u32);
    [x.min(u), y.min(v), x.abs_diff(u), y.abs_diff(v)]
}
fn corners([x, y, w, h]: Bounds) -> [Pos; 4] {
    [[x, y], [x + w, y], [x, y + h], [x + w, y + h]].map(|p| p.map(|v| v as f32))
}
fn reduce_alpha<const N: usize>(out: &mut [u8], row: &[u8]) {
    let (blocks, tail) = row.as_chunks::<N>();
    for (dst, block) in out.iter_mut().zip(blocks) {
        let mut peak = *dst;
        for &v in block {
            peak = peak.max(v);
        }
        *dst = peak;
    }
    if let Some(&v) = tail.iter().max() {
        out[blocks.len()] = out[blocks.len()].max(v);
    }
}
// Only the display copy is reduced. Max alpha keeps single-pixel strokes
// visible even when a very large mask is shown at low zoom.
fn overlay_pixels(b: &selection::Bitmap) -> (u32, u32, Vec<u8>) {
    const LIMIT: usize = 2_097_152;
    let (w, h) = (b.w as usize, b.h as usize);
    let mut step = 1;
    while w.div_ceil(step) * h.div_ceil(step) > LIMIT {
        step *= 2;
    }
    let (ow, oh) = (w.div_ceil(step), h.div_ceil(step));
    let mut rgba = Vec::with_capacity(ow * oh * 4);
    if step == 1 {
        for &v in &b.data {
            rgba.extend_from_slice(&[20, 184, 166, v]);
        }
    } else {
        let mut alpha = vec![0u8; ow];
        for band in b.data.chunks(w * step) {
            alpha.fill(0);
            for row in band.chunks_exact(w) {
                // Fixed-size inner loops let the compiler vectorize common
                // 4K and 8K reductions. Keep the rightmost partial block.
                match step {
                    2 => reduce_alpha::<2>(&mut alpha, row),
                    4 => reduce_alpha::<4>(&mut alpha, row),
                    8 => reduce_alpha::<8>(&mut alpha, row),
                    _ => {
                        for (out, block) in alpha.iter_mut().zip(row.chunks(step)) {
                            *out = (*out).max(*block.iter().max().unwrap());
                        }
                    }
                }
            }
            for &v in &alpha {
                rgba.extend_from_slice(&[20, 184, 166, v]);
            }
        }
    }
    (ow as u32, oh as u32, rgba)
}

#[cfg(test)]
mod overlay_tests {
    use super::*;
    #[test]
    fn pooling_matches_reference() {
        fn verify<const N: usize>() {
            for len in 1..104 {
                let input: Vec<_> = (0..len).map(|x| ((x * 71 + len) % 256) as u8).collect();
                let mut out = vec![56; input.len().div_ceil(N)];
                reduce_alpha::<N>(&mut out, &input);
                assert_eq!(
                    out,
                    input
                        .chunks(N)
                        .map(|c| 56.max(*c.iter().max().unwrap()))
                        .collect::<Vec<_>>()
                );
            }
        }
        verify::<2>();
        verify::<4>();
        verify::<8>();
    }
    #[test]
    fn large_and_odd_masks_keep_corner_strokes() {
        for (w, h) in [
            (1, 1),
            (1920, 1080),
            (3840, 2160),
            (7680, 4320),
            (4097, 2161),
        ] {
            let mut b = selection::Bitmap {
                w,
                h,
                data: vec![0; (w * h) as usize],
            };
            *b.data.last_mut().unwrap() = 173;
            let now = std::time::Instant::now();
            let (x, y, p) = overlay_pixels(&b);
            eprintln!("Overlay {w}x{h}: {} bytes in {:?}", p.len(), now.elapsed());
            assert_eq!(p.len(), (x * y * 4) as usize);
            assert!(p.len() <= 8 * 1024 * 1024);
            assert_eq!(p.last(), Some(&173));
            assert_eq!(b.data.len(), (w * h) as usize);
            if w <= 1920 {
                assert_eq!((w, h), (x, y));
            }
            if w == 7680 {
                assert_eq!((x, y), (1920, 1080));
            }
        }
    }
}
impl Editor {
    pub fn current(&self) -> Option<&Region> {
        self.hist.now.regions.get(self.hist.now.active)
    }
    fn fit(&self, b: Rectangle, m: &Media) -> Rectangle {
        let scale = (b.width / m.w as f32).min(b.height / m.h as f32) * self.zoom;
        let width = m.w as f32 * scale;
        let height = m.h as f32 * scale;
        // Tiny-skia 0.13 truncates the image origin in texel coordinates.
        // Use the same origin for hit tests, image drawing and vector handles.
        let snap = |value: f32| {
            let n = (value / scale).round();
            (n + n.signum() * 0.0001) * scale
        };
        Rectangle {
            x: snap(b.center_x() - width * (0.5 + self.pan[0])),
            y: snap(b.center_y() - height * (0.5 + self.pan[1])),
            width,
            height,
        }
    }
    fn refresh(&mut self) {
        self.overlays = self
            .hist
            .now
            .regions
            .iter()
            .map(|r| {
                r.pixels.as_ref().map(|b| {
                    if let Some(old) = self
                        .overlays
                        .iter()
                        .flatten()
                        .find(|(src, _)| Arc::ptr_eq(src, b))
                    {
                        return old.clone();
                    }
                    let (w, h, rgba) = overlay_pixels(b);
                    (b.clone(), w::image::Handle::from_rgba(w, h, rgba))
                })
            })
            .collect()
    }
    fn clamp_pan(&mut self) {
        let d = (1. - 1. / self.zoom) * 0.5;
        for p in &mut self.pan {
            *p = p.clamp(-d, d)
        }
    }
    pub fn leave_window(&mut self) {
        self.gesture = None;
        self.peek = false;
    }
    pub fn abort(&mut self) {
        self.gesture = None;
        self.polygon.clear();
        self.peek = false
    }
}
impl App {
    pub fn edited(&mut self) {
        self.heat = false;
        self.confidence = None;
        self.ed.abort();
        self.ed.refresh();
        self.mask = None;
        self.cancel();
        if self.after {
            self.after = false;
            self.ed.compare = false;
            self.ed.original = None;
            self.render(false)
        } else {
            self.status = match self.ed.hist.now.regions.len() {
                0 => "Drag over the watermark to select it.".into(),
                1 => "1 region selected. Choose Remove to preview the repair.".into(),
                n => format!("{n} regions selected. Choose Remove to preview all repairs."),
            }
        }
    }
    pub fn edit(&mut self, msg: Edit) {
        use Edit::*;
        if let Release(p) = msg {
            self.edit(Drag(p, [0.; 2]));
            self.edit(Up);
            return;
        }
        let Some(m) = &self.m else { return };
        let (w, h) = (m.w, m.h);
        let mut treatment = self.treatment();
        let ed = &mut self.ed;
        let mut next = ed.hist.now.clone();
        let active = next.active;
        let mut add = None;
        if let Some(reg) = ed.current() {
            if (!reg.motion.keys.is_empty() || !reg.motion.source_keys.is_empty())
                && (matches!(msg, Morph(_) | Shadow(..))
                    || matches!(msg, Down(_, false))
                        && (ed.tool == crate::editor::Tool::Erase
                            || ed.tool == crate::editor::Tool::Brush && ed.join))
            {
                self.status = "Clear tracking and alignment before reshaping.".into();
                return;
            }
        }
        match msg {
            Join => {
                ed.join = !ed.join;
                return;
            }
            Split => {
                ed.split = !ed.split;
                return;
            }
            Compare => {
                if next.regions.is_empty() {
                    self.status = "Select a region first".into();
                    return;
                }
                ed.abort();
                ed.compare = true;
                ed.split = false;
                ed.original = None;
                ed.divider = 0.5;
                self.after = true;
                self.render(self.play);
                return;
            }
            Peek(on) => {
                ed.peek = on;
                return;
            }
            Divider(v) => {
                ed.divider = v.clamp(0., 1.);
                return;
            }
            Fit => {
                ed.zoom = 1.;
                ed.pan = [0.; 2];
                return;
            }
            Zoom(p, factor) => {
                let old = ed.zoom;
                ed.zoom = (old * factor).clamp(1., 24.);
                for i in 0..2 {
                    ed.pan[i] += (p[i] - 0.5 - ed.pan[i]) * (1. - old / ed.zoom)
                }
                ed.clamp_pan();
                return;
            }
            Radius(v) => {
                ed.radius = v;
                return;
            }
            Opacity(v) => {
                ed.opacity = v;
                return;
            }
            Feather(v) => {
                self.heat = false;
                self.confidence = None;
                ed.feather = v;
                if let Some(r) = ed.hist.now.regions.get_mut(active) {
                    if v > 0 && !treatment.fill && !treatment.ai {
                        r.motion.temporal = false;
                    }
                    r.treatment = Some(selection::Treatment {
                        feather: v,
                        ..treatment
                    });
                }
                self.mask = None;
                if self.learning {
                    self.cancel();
                }
                if self.after {
                    self.update(Msg::Show(false))
                }
                return;
            }
            Tool(t) => {
                ed.abort();
                ed.tool = t;
                if self.after {
                    self.update(Msg::Show(false))
                }
                return;
            }
            Escape => {
                ed.abort();
                return;
            }
            Next => {
                if !next.regions.is_empty() {
                    ed.hist.now.active = (active + 1) % next.regions.len()
                }
                return;
            }
            StartPan => {
                ed.gesture = Some(Gesture::Pan);
                return;
            }
            Down(p, wipe) => {
                if wipe {
                    ed.gesture = Some(Gesture::Wipe);
                    return;
                }
                if ed.tool == crate::editor::Tool::Pan {
                    ed.gesture = Some(Gesture::Pan);
                    return;
                }
                if self.after {
                    return;
                }
                use crate::editor::Tool as T;
                match ed.tool {
                    T::Box => ed.gesture = Some(Gesture::Box(p, p)),
                    T::Brush | T::Erase => ed.gesture = Some(Gesture::Stroke(vec![p])),
                    T::Polygon => {
                        ed.polygon.push(p);
                        self.status = "Enter to close polygon   /   Esc to discard".into()
                    }
                    T::Move => {
                        if let Some((i, r)) =
                            next.regions.iter().enumerate().rev().find(|(_, r)| {
                                let [x, y, a, b] = r.at(self.at).map(|v| v as f32);
                                let [u, v] =
                                    selection::similarity(r.motion.pose(selection::ms(self.at)));
                                let (dx, dy) = (p[0] - x - a / 2., p[1] - y - b / 2.);
                                let det = u * u + v * v;
                                (dx * u + dy * v).abs() <= a * det / 2.
                                    && (dy * u - dx * v).abs() <= b * det / 2.
                            })
                        {
                            ed.hist.now.active = i;
                            ed.gesture = Some(Gesture::Move(i, p, r.at(self.at), None))
                        }
                    }
                    T::Pan => {}
                }
                return;
            }
            Drag(p, delta) => {
                match ed.gesture.as_mut() {
                    Some(Gesture::Pan) => {
                        ed.pan[0] -= delta[0];
                        ed.pan[1] -= delta[1];
                        ed.clamp_pan()
                    }
                    Some(Gesture::Wipe) => ed.divider = (ed.divider + delta[0]).clamp(0., 1.),
                    Some(Gesture::Box(_, end)) => *end = p,
                    Some(Gesture::Stroke(v)) => {
                        if v.last() != Some(&p) {
                            v.push(p)
                        }
                    }
                    Some(Gesture::Move(_, start, bounds, anchor)) => {
                        let orig = ed.hist.now.regions[active].at(self.at);
                        if let Some(a) = anchor {
                            let b = rect(*a, p);
                            if b[2] * b[3] > 0 {
                                *bounds = b
                            }
                        } else {
                            for i in 0..2 {
                                bounds[i] = (orig[i] as f32 + p[i] - start[i])
                                    .round()
                                    .clamp(0., ([w, h][i] - orig[2 + i]) as f32)
                                    as u32
                            }
                        }
                    }
                    None => {}
                }
                return;
            }
            Release(_) => unreachable!(),
            Up => match ed.gesture.take() {
                Some(Gesture::Box(a, b)) => {
                    let bounds = rect(a, b);
                    if bounds[2] * bounds[3] == 0 {
                        return;
                    }
                    let mut pixels = None;
                    if m.still
                        && !treatment.ai
                        && self.auto_still
                        && !self.displayed_repair
                        && self.rx.is_none()
                    {
                        treatment.fill = true;
                        if let Some((mask, opacity)) = self
                            .img
                            .as_ref()
                            .and_then(|img| bright_mark(img, m, bounds))
                        {
                            pixels = Some(mask);
                            if let Some(opacity) = opacity {
                                treatment.fill = false;
                                treatment.rgb = None;
                                treatment.white = true;
                                treatment.opacity = opacity;
                            }
                        }
                    }
                    add = Some(Region {
                        motion: Default::default(),
                        treatment: None,
                        bounds,
                        pixels,
                    })
                }
                Some(Gesture::Move(i, _, b, _)) => {
                    if b == next.regions[i].at(self.at) {
                        return;
                    }
                    if !next.regions[i].relocate(self.at, b) {
                        self.status = "Keyframe limit reached".into();
                        return;
                    }
                }
                Some(Gesture::Stroke(p)) => {
                    if ed.tool == crate::editor::Tool::Erase {
                        let Some(r) = next.regions.get_mut(active) else {
                            return;
                        };
                        let [x, y, a, b] = r.bounds;
                        if a * b > 8_000_000 {
                            self.status = "Eraser limited to 8 MP regions".into();
                            return;
                        }
                        let mut bmp = r.bitmap();
                        bmp.stroke([x, y], &p, ed.radius as u32, 0);
                        if bmp.data.iter().all(|&v| v == 0) {
                            self.edit(Delete);
                            return;
                        }
                        let motion = r.motion.clone();
                        *r = Region::trim(bmp, x, y).unwrap();
                        r.motion = motion;
                        r.motion.temporal = false;
                        r.treatment = Some(treatment)
                    } else {
                        add = Region::draw(&p, ed.radius as u32, w, h);
                        if ed.join && !next.regions.is_empty() {
                            if let Some(joined) = add
                                .as_ref()
                                .and_then(|stroke| next.regions[active].join(stroke))
                            {
                                let motion = next.regions[active].motion.clone();
                                next.regions[active] = joined;
                                next.regions[active].motion = motion;
                                next.regions[active].motion.temporal = false;
                                add = None;
                            } else {
                                self.status = "Combined brush area exceeds 8 MP".into();
                                return;
                            }
                        } else if add.is_none() {
                            self.status = "Use a smaller stroke (8 MP maximum)".into();
                            return;
                        }
                    }
                }
                _ => return,
            },
            Finish => {
                add = Region::draw(&ed.polygon, 0, w, h);
                if add.is_none() {
                    self.status = "Select at least three corners within 8 MP".into();
                    return;
                }
            }
            Delete => {
                if active >= next.regions.len() {
                    return;
                }
                next.regions.remove(active);
                next.active = active.min(next.regions.len().saturating_sub(1))
            }
            Imported(r) => add = Some(r),
            #[cfg(windows)]
            Position(b) => {
                let Some(r) = next.regions.get_mut(active) else {
                    return;
                };
                if b[2..] != r.bounds[2..]
                    || b[0].saturating_add(b[2]) > w
                    || b[1].saturating_add(b[3]) > h
                    || r.at(self.at) == b
                {
                    return;
                }
                if !r.relocate(self.at, b) {
                    self.status = "Keyframe limit reached".into();
                    return;
                }
            }
            Shadow(dx, dy) => {
                let Some(r) = next.regions.get_mut(active) else {
                    return;
                };
                let Some(mut changed) = r.shadow(dx, dy, w, h) else {
                    self.status = "Shadow mask exceeds 8 MP or is empty.".into();
                    return;
                };
                changed.motion = r.motion.clone();
                changed.motion.temporal = false;
                changed.treatment = Some(treatment);
                *r = changed;
            }
            Morph(grow) => {
                let Some(r) = next.regions.get_mut(active) else {
                    return;
                };
                let Some(changed) = r.morph(grow, w, h) else {
                    self.status = "Mask would vanish or exceed 8 MP".into();
                    return;
                };
                let motion = r.motion.clone();
                *r = changed;
                r.motion = motion;
                if r.pixels.is_some() {
                    r.motion.temporal = false
                }
                r.treatment = Some(treatment);
            }
            Redo => {
                if ed.hist.travel(true) {
                    self.edited()
                }
                return;
            }
        }
        if let Some(mut r) = add {
            r.treatment = Some(treatment);
            if next.regions.len() >= 24 {
                self.status = "24 regions maximum per edit".into();
                return;
            }
            next.active = next.regions.len();
            next.regions.push(r)
        }
        if next
            .regions
            .iter()
            .filter_map(|r| r.pixels.as_ref())
            .map(|b| b.data.len())
            .sum::<usize>()
            > 16_000_000
        {
            self.status = "Mask budget exceeded (16 MP)".into();
            return;
        }
        ed.hist.commit(next);
        self.edited()
    }
}
pub struct Surface<'a>(pub &'a App, pub &'a Media);
impl Surface<'_> {
    fn box_at(&self, i: usize) -> Bounds {
        let e = &self.0.ed;
        if let Some(Gesture::Move(index, _, b, _)) = &e.gesture {
            if *index == i {
                return *b;
            }
        }
        let reg = &e.hist.now.regions[i];
        reg.motion.position(
            (self.0.cursor(self.0.at) * 1000.).round() as u32,
            reg.bounds,
        )
    }
}
fn place(v: Rectangle, m: &Media, p: Pos) -> Point {
    Point::new(
        v.x + p[0] * v.width / m.w as f32,
        v.y + p[1] * v.height / m.h as f32,
    )
}
impl adv::Widget<Msg, Theme, iced::Renderer> for Surface<'_> {
    fn size(&self) -> Size<iced::Length> {
        Size::new(Fill, Fill)
    }
    fn layout(
        &self,
        _: &mut adv::widget::Tree,
        _: &iced::Renderer,
        l: &adv::layout::Limits,
    ) -> adv::layout::Node {
        adv::layout::Node::new(l.max())
    }
    fn draw(
        &self,
        _: &adv::widget::Tree,
        r: &mut iced::Renderer,
        _: &Theme,
        _: &adv::renderer::Style,
        l: adv::Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
    ) {
        let b = l.bounds();
        let ed = &self.0.ed;
        if ed.compare && ed.split && !ed.peek {
            if let (Some(a), Some(z)) = (&ed.original, &self.0.img) {
                for (side, img) in [(0., a), (1., z)] {
                    let half = Rectangle {
                        x: b.x + side * (b.width + 2.) / 2.,
                        width: (b.width - 2.) / 2.,
                        ..b
                    };
                    r.with_layer(half, |r| {
                        r.draw_image(adv::image::Image::new(img.clone()), ed.fit(half, self.1))
                    });
                }
                return;
            }
        }
        let v = ed.fit(b, self.1);
        r.with_layer(b, |r| {
            if let Some(img) = &self.0.img {
                r.draw_image(adv::image::Image::new(img.clone()), v)
            }
            if ed.compare {
                if let Some(img) = &ed.original {
                    let width = if ed.peek {
                        b.width
                    } else {
                        b.width * ed.divider
                    };
                    if width > 0. {
                        r.with_layer(Rectangle { width, ..b }, |r| {
                            r.draw_image(adv::image::Image::new(img.clone()), v)
                        })
                    }
                }
            } else if !self.0.after {
                for (i, img) in ed.overlays.iter().enumerate() {
                    if !ed.hist.now.regions[i]
                        .motion
                        .active((self.0.cursor(self.0.at) * 1000.).round() as u32)
                    {
                        continue;
                    }
                    if self.0.heat && ed.hist.now.active == i {
                        if let Some((index, _, heat)) = &self.0.confidence {
                            if *index == i {
                                let pts = corners(self.box_at(i)).map(|p| place(v, self.1, p));
                                r.draw_image(
                                    adv::image::Image::new(heat.clone()),
                                    Rectangle::new(
                                        pts[0],
                                        Size::new(pts[3].x - pts[0].x, pts[3].y - pts[0].y),
                                    ),
                                );
                                continue;
                            }
                        }
                    }
                    if let Some((_, img)) = img {
                        let pts = corners(self.box_at(i)).map(|p| place(v, self.1, p));
                        let [zoom, angle] = ed.hist.now.regions[i]
                            .motion
                            .pose((self.0.cursor(self.0.at) * 1000.).round() as u32);
                        let size = Size::new(
                            (pts[3].x - pts[0].x) * zoom as f32 / 100.,
                            (pts[3].y - pts[0].y) * zoom as f32 / 100.,
                        );
                        let origin = Point::new(
                            (pts[0].x + pts[3].x - size.width) / 2.,
                            (pts[0].y + pts[3].y - size.height) / 2.,
                        );
                        r.draw_image(
                            adv::image::Image::new(img.clone())
                                .opacity(ed.opacity as f32 / 100.)
                                .rotation((angle as f32 - 90.).to_radians()),
                            Rectangle::new(origin, size),
                        )
                    }
                }
            }
        });
        // Keep the overlay in window coordinates, above the image. Translated
        // canvas paths get different damage bounds at fractional DPI.
        r.with_layer(b, |r| self.paint(r, b, cursor));
    }
}
#[derive(Default)]
pub struct Pointer {
    last: Option<Point>,
}
impl canvas::Program<Msg> for Surface<'_> {
    type State = Pointer;
    fn update(
        &self,
        s: &mut Pointer,
        event: canvas::Event,
        b: Rectangle,
        c: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Msg>) {
        use canvas::event::Status::*;
        use mouse::{Button::*, Event::*};
        let e = &self.0.ed;
        let m = self.1;
        let half = e.compare && e.split && !e.peek;
        let v = if half {
            let right = c.position().is_some_and(|p| p.x >= b.center_x());
            e.fit(
                Rectangle {
                    x: if right { b.center_x() + 1. } else { b.x },
                    width: (b.width - 2.) / 2.,
                    ..b
                },
                m,
            )
        } else {
            e.fit(b, m)
        };
        let send = |x| (Captured, Some(Msg::Edit(x)));
        let releasing = matches!(event, canvas::Event::Mouse(ButtonReleased(Left | Middle)))
            && s.last.take().is_some();
        let Some(q) = c.position() else {
            return if releasing {
                send(Edit::Up)
            } else {
                (Ignored, None)
            };
        };
        let uv = [(q.x - v.x) / v.width, (q.y - v.y) / v.height];
        let p = [
            uv[0].clamp(0., 1.) * m.w as f32,
            uv[1].clamp(0., 1.) * m.h as f32,
        ];
        if releasing {
            return send(Edit::Release(p));
        }
        match event {
            canvas::Event::Mouse(WheelScrolled { delta }) if c.is_over(b) => {
                let t = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => y,
                    mouse::ScrollDelta::Pixels { y, .. } => y / 60.,
                };
                send(Edit::Zoom(uv, 1.2f32.powf(t)))
            }
            canvas::Event::Mouse(ButtonPressed(Middle)) if c.is_over(b) => {
                s.last = Some(q);
                send(Edit::StartPan)
            }
            canvas::Event::Mouse(ButtonPressed(Left)) if c.is_over(b) => {
                s.last = Some(q);
                if e.compare && e.split {
                    return send(Edit::StartPan);
                }
                if e.compare {
                    return send(Edit::Down(p, true));
                }
                if !self.0.after && e.tool == Tool::Move {
                    if let Some(r) = e.current().filter(|r| r.motion.keys.is_empty()) {
                        let pts = corners(r.bounds);
                        for (i, pt) in pts.iter().enumerate() {
                            if place(v, m, *pt).distance(q) <= 9. {
                                return (Captured, Some(Msg::ResizeCorner(pts[3 - i])));
                            }
                        }
                    }
                }
                if v.contains(q) || e.tool == Tool::Pan {
                    send(Edit::Down(p, false))
                } else {
                    s.last = None;
                    (Ignored, None)
                }
            }
            canvas::Event::Mouse(CursorMoved { .. }) if s.last.is_some() => {
                let last = s.last.replace(q).unwrap();
                send(Edit::Drag(
                    p,
                    [
                        (q.x - last.x)
                            / if e.compare && matches!(e.gesture, Some(Gesture::Wipe)) {
                                b.width
                            } else {
                                v.width
                            },
                        (q.y - last.y) / v.height,
                    ],
                ))
            }
            _ => (Ignored, None),
        }
    }
    fn mouse_interaction(&self, _: &Pointer, b: Rectangle, c: mouse::Cursor) -> mouse::Interaction {
        if !c.is_over(b) {
            return Default::default();
        }
        if self.0.ed.compare && self.0.ed.split {
            mouse::Interaction::Grab
        } else if self.0.ed.compare {
            mouse::Interaction::ResizingHorizontally
        } else if self.0.ed.tool == Tool::Pan {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::Crosshair
        }
    }
    fn draw(
        &self,
        _: &Pointer,
        _: &iced::Renderer,
        _: &Theme,
        _: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        Vec::new()
    }
}
impl Surface<'_> {
    fn paint(&self, r: &mut iced::Renderer, b: Rectangle, c: mouse::Cursor) {
        use iced::advanced::graphics::geometry::Renderer as _;
        let e = &self.0.ed;
        let m = self.1;
        let mut f = canvas::Frame::new(r, Size::new(b.x + b.width, b.y + b.height));
        let v = e.fit(b, m);
        let pos = |p| place(v, m, p);
        if e.compare && !e.split && !e.peek && e.original.is_some() {
            let x = b.x + b.width * e.divider;
            // Draw the divider as window-space quads, like the selection.
            for (bounds, radius) in [
                (
                    Rectangle::new(Point::new(x - 1., b.y), Size::new(2., b.height)),
                    0.,
                ),
                (
                    Rectangle::new(Point::new(x - 7., b.center_y() - 7.), Size::new(14., 14.)),
                    7.,
                ),
            ] {
                r.fill_quad(
                    adv::renderer::Quad {
                        bounds,
                        border: iced::border::rounded(radius),
                        ..Default::default()
                    },
                    CYAN,
                );
            }
        } else if !self.0.after {
            let mut outline = |bounds, active: bool, solid: bool, pose: [u32; 2]| {
                let pts = corners(bounds).map(pos);
                let size = Size::new(pts[3].x - pts[0].x, pts[3].y - pts[0].y);
                if pose != [100, 90] {
                    let [a, d] = selection::similarity(pose);
                    let center =
                        Point::new(pts[0].x + size.width / 2., pts[0].y + size.height / 2.);
                    let corners = pts.map(|p| {
                        let diff = p - center;
                        Point::new(
                            center.x + a * diff.x - d * diff.y,
                            center.y + d * diff.x + a * diff.y,
                        )
                    });
                    let path = canvas::Path::new(|b| {
                        b.move_to(corners[0]);
                        for i in [1, 3, 2] {
                            b.line_to(corners[i]);
                        }
                        b.close();
                    });
                    if solid {
                        f.fill(
                            &path,
                            Color {
                                a: e.opacity as f32 / 100.,
                                ..CYAN
                            },
                        )
                    }
                    f.stroke(
                        &path,
                        canvas::Stroke::default()
                            .with_color(if active { CYAN } else { DIM })
                            .with_width(1.),
                    );
                    return;
                }
                if size.width <= 0. || size.height <= 0. {
                    return;
                }
                r.fill_quad(
                    adv::renderer::Quad {
                        bounds: Rectangle::new(pts[0], size),
                        border: iced::Border::default().width(1.).color(if active {
                            CYAN
                        } else {
                            DIM
                        }),
                        ..Default::default()
                    },
                    if solid {
                        Color {
                            a: e.opacity as f32 / 100.,
                            ..CYAN
                        }
                    } else {
                        Color::TRANSPARENT
                    },
                );
                if active
                    && e.tool == Tool::Move
                    && e.current().is_some_and(|r| r.motion.keys.is_empty())
                {
                    for p in pts {
                        r.fill_quad(
                            adv::renderer::Quad {
                                bounds: Rectangle::new(
                                    Point::new(p.x - 3., p.y - 3.),
                                    Size::new(6., 6.),
                                ),
                                ..Default::default()
                            },
                            CYAN,
                        )
                    }
                }
            };
            for (i, reg) in e.hist.now.regions.iter().enumerate() {
                let enabled = reg
                    .motion
                    .active((self.0.cursor(self.0.at) * 1000.).round() as u32);
                outline(
                    self.box_at(i),
                    enabled && i == e.hist.now.active,
                    enabled && reg.pixels.is_none(),
                    reg.motion
                        .pose((self.0.cursor(self.0.at) * 1000.).round() as u32),
                )
            }
            if let Some(Gesture::Box(a, b)) = &e.gesture {
                outline(rect(*a, *b), true, true, [100, 90])
            }
            let radius = e.radius as f32 * v.width / m.w as f32;
            let color = if e.tool == Tool::Erase {
                color!(0xef7979)
            } else {
                CYAN
            };
            let path = if let Some(Gesture::Stroke(p)) = &e.gesture {
                p
            } else {
                &e.polygon
            };
            if let Some(first) = path.first() {
                let line = canvas::Path::new(|builder| {
                    builder.move_to(pos(*first));
                    for &p in path.iter().skip(1) {
                        builder.line_to(pos(p))
                    }
                });
                f.stroke(
                    &line,
                    canvas::Stroke::default()
                        .with_color(Color { a: 0.65, ..color })
                        .with_width(if e.tool == Tool::Polygon {
                            1.5
                        } else {
                            radius * 2.
                        }),
                );
                f.fill(&canvas::Path::circle(pos(*first), 2.), color);
            }
            if matches!(e.tool, Tool::Brush | Tool::Erase) {
                if let Some(pt) = c.position_over(b) {
                    f.stroke(
                        &canvas::Path::circle(pt, radius),
                        canvas::Stroke::default().with_color(color),
                    )
                }
            }
        }
        r.draw_geometry(f.into_geometry());
    }
}
impl Editor {
    pub fn resize(&mut self, anchor: Pos) {
        if let Some(r) = self.current() {
            self.gesture = Some(Gesture::Move(
                self.hist.now.active,
                anchor,
                r.bounds,
                Some(anchor),
            ))
        }
    }
}
