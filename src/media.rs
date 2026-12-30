use crate::selection::{ms, Bitmap, Bounds, Key, Region};
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
        Arc,
    },
};
pub type Area = [f32; 4];
#[derive(Clone, Debug)]
pub struct Media {
    pub path: PathBuf,
    pub w: u32,
    pub h: u32,
    pub duration: f32,
    pub still: bool,
}
#[derive(Clone, Debug)]
pub struct Fix {
    pub motion: crate::selection::Motion,
    pub rgb: Option<[u8; 3]>,
    pub area: Area,
    pub opacity: u8,
    pub white: bool,
    pub fill: bool,
    pub mask: Option<Arc<Mask>>,
}
#[derive(Debug, Clone)]
pub enum Event {
    VisibilityProgress(usize),
    Hidden(Arc<Vec<[u32; 2]>>),
    Mixed(Arc<Vec<[u32; 2]>>, Vec<Key>),
    Fades(Vec<Key>),
    Tracking(u32),
    Tracked(crate::selection::Motion, String),
    Sampling(usize, usize),
    Estimated(crate::eco::Estimate),
    Profile(crate::selection::Scene),
    Imported(Region),
    Learned(Arc<Mask>),
    Loaded(Media, Frame),
    Frame(Frame, f64),
    Pair(Frame, Frame, f64),
    Progress(f32, u64, f32, f32),
    Paused(bool),
    Encoders(Vec<String>),
    Halo(Region, usize),
    Sampled(String),
    Saved(PathBuf),
    Error(String),
    End,
}
#[derive(Debug, Clone)]
pub struct Frame(pub u32, pub u32, pub Arc<Vec<u8>>);
pub static FILTER_THREADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(2);
pub(crate) fn ff() -> Command {
    let local = std::env::current_exe()
        .unwrap()
        .with_file_name(if cfg!(windows) {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        });
    let mut c = if local.exists() {
        Command::new(local)
    } else {
        Command::new("ffmpeg")
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c.args([
        "-hide_banner",
        "-nostdin",
        "-filter_complex_threads",
        &FILTER_THREADS.load(Ordering::Relaxed).to_string(),
    ]);
    c
}
fn err(e: std::io::Error) -> String {
    format!("Media tool error ({e}). Check ffmpeg and folder access.")
}
fn duration(s: &str) -> f32 {
    s.split("Duration: ")
        .nth(1)
        .and_then(|t| t.split(',').next())
        .unwrap_or("")
        .split(':')
        .fold(0., |v, x| v * 60. + x.parse::<f32>().unwrap_or(0.))
}
fn ppm_size(r: &mut impl BufRead) -> Result<(usize, usize), String> {
    let mut s = String::new();
    r.read_line(&mut s).map_err(err)?;
    if s.trim() != "P6" {
        return Err("No frame available at this position".into());
    }
    s.clear();
    r.read_line(&mut s).map_err(err)?;
    let d: Vec<usize> = s
        .split_whitespace()
        .filter_map(|v| v.parse().ok())
        .collect();
    if d.len() != 2 || d[0] > 16384 || d[1] > 16384 || d[0] * d[1] > 50000000 || d[0] * d[1] == 0 {
        return Err("Unsupported frame dimensions".into());
    }
    s.clear();
    r.read_line(&mut s).map_err(err)?;
    if s.trim() != "255" {
        return Err("Unsupported colour depth".into());
    }
    Ok((d[0], d[1]))
}
fn ppm(r: &mut impl BufRead) -> Result<Frame, String> {
    let (w, h) = ppm_size(r)?;
    let mut b = vec![0; w * h * 3];
    r.read_exact(&mut b).map_err(err)?;
    Ok(Frame(w as _, h as _, Arc::new(b)))
}
// Stream comparison rows straight into the two final frames.
fn read_review(r: &mut impl BufRead, pair: bool) -> Result<(Frame, Option<Frame>), String> {
    if !pair {
        return ppm(r).map(|f| (f, None));
    }
    let (width, h) = ppm_size(r)?;
    if width % 2 != 0 {
        return Err("Invalid comparison frame".into());
    }
    let w = width / 2;
    let mut a = vec![0; w * h * 3];
    let mut b = vec![0; a.len()];
    for (l, rhs) in a.chunks_exact_mut(w * 3).zip(b.chunks_exact_mut(w * 3)) {
        r.read_exact(l).map_err(err)?;
        r.read_exact(rhs).map_err(err)?;
    }
    Ok((
        Frame(w as _, h as _, Arc::new(a)),
        Some(Frame(w as _, h as _, Arc::new(b))),
    ))
}
#[test]
fn paired_rows_keep_original_and_output_separate() {
    let mut data = b"P6\n2 2\n255\nabcdefghijkl".as_slice();
    let (a, b) = read_review(&mut data, true).unwrap();
    assert_eq!(&**a.2, b"abcghi");
    assert_eq!(&**b.unwrap().2, b"defjkl");
    assert!(read_review(&mut b"P6\n2 1\n255\nabc".as_slice(), true).is_err());
}
pub fn load(path: PathBuf) -> Result<Event, String> {
    let o = ff()
        .arg("-i")
        .arg(&path)
        .args([
            "-map",
            "0:v:0",
            "-frames:v",
            "1",
            "-c:v",
            "ppm",
            "-f",
            "image2pipe",
            "-",
        ])
        .output()
        .map_err(err)?;
    let frame = ppm(&mut o.stdout.as_slice())
        .map_err(|_| "Could not open media. Try a PNG, JPEG or MP4.".to_string())?;
    let still = matches!(
        path.extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
            .as_str(),
        "jpg" | "jpeg" | "bmp" | "webp" | "png" | "tiff" | "tif"
    );
    Ok(Event::Loaded(
        Media {
            path,
            w: frame.0,
            h: frame.1,
            duration: if still {
                0.
            } else {
                duration(&String::from_utf8_lossy(&o.stderr))
            },
            still,
        },
        frame,
    ))
}
// A balanced expression avoids deep nesting for long tracks. Crop and
// overlay use the same quantization in absolute source time, including seeks.
fn coordinate(keys: &[Key], axis: usize, t: &str) -> String {
    if keys.len() == 1 || keys.iter().all(|p| p[axis] == keys[0][axis]) {
        return keys[0][axis].to_string();
    }
    if keys.len() == 2 {
        let [a, b] = [keys[0], keys[1]];
        return format!(
            "{}+({})*clip(({t}-{})/{},0,1)",
            a[axis],
            b[axis] as i64 - a[axis] as i64,
            a[0],
            b[0] - a[0]
        );
    }
    let mid = keys.len() / 2;
    format!(
        "if(lt({t},{}),{},{})",
        keys[mid][0],
        coordinate(&keys[..=mid], axis, t),
        coordinate(&keys[mid..], axis, t)
    )
}

// Check the swept boxes on each common linear segment. This conservative
// test rejects possible collisions before either correction can run twice.
fn conflict(a: &Region, b: &Region, duration: u32) -> bool {
    let start = a.motion.start.max(b.motion.start);
    let end = a
        .motion
        .end
        .unwrap_or(duration)
        .min(b.motion.end.unwrap_or(duration));
    if start >= end {
        return false;
    }
    let mut times = vec![start, end];
    times.extend(
        a.motion
            .keys
            .iter()
            .chain(b.motion.keys.iter())
            .map(|k| k[0])
            .filter(|&t| t > start && t < end),
    );
    times.sort_unstable();
    times.dedup();
    times.windows(2).any(|ts| {
        let relative = |time| {
            let aa = a.motion.position(time, a.bounds);
            let bb = b.motion.position(time, b.bounds);
            [aa[0] as i32 - bb[0] as i32, aa[1] as i32 - bb[1] as i32]
        };
        let p = relative(ts[0]);
        let q = relative(ts[1]);
        (0..2).all(|i| {
            p[i].min(q[i]) < b.bounds[i + 2] as i32 && p[i].max(q[i]) > -(a.bounds[i + 2] as i32)
        })
    })
}
impl Fix {
    pub fn bounds(&self, m: &Media) -> [u32; 4] {
        let [l, t, r, b] = self.area;
        let x = ((l * m.w as f32).round() as u32).min(m.w - 1);
        let y = ((t * m.h as f32).round() as u32).min(m.h - 1);
        [
            x,
            y,
            ((r * m.w as f32).round() as u32).clamp(x + 1, m.w) - x,
            ((b * m.h as f32).round() as u32).clamp(y + 1, m.h) - y,
        ]
    }
    fn sweep(&self, m: &Media) -> Bounds {
        let b = self.bounds(m);
        let keys = if self.motion.source_keys.is_empty() {
            &self.motion.keys
        } else {
            &self.motion.source_keys
        };
        let unit = self.motion.source_unit();
        let pos = |v: u32| (v + unit / 2) / unit;
        let origin = keys
            .first()
            .map_or(b, |k| [pos(k[1]), pos(k[2]), b[2], b[3]]);
        let [x, y, w, h] = keys.iter().fold(origin, |acc, k| {
            union(acc, [pos(k[1]), pos(k[2]), b[2], b[3]])
        });
        let [px, py] = self.motion.padding(b[2], b[3]);
        [
            x.saturating_sub(px),
            y.saturating_sub(py),
            w + 2 * px,
            h + 2 * py,
        ]
    }
    fn extract_plate(&self, m: &Media, t: u32) -> Result<Arc<Mask>, String> {
        let [x, y, w, h] = self.sweep(m);
        if m.still
            || t >= ms(m.duration)
            || x.saturating_add(w) > m.w
            || y.saturating_add(h) > m.h
            || u64::from(w) * u64::from(h) > 16_000_000
        {
            return Err(
                "Clean frame requires a valid video timestamp and a path within 16 MP".into(),
            );
        }
        let (file, guard) = temp_ppm()?;
        let result = ff()
            .args([
                "-v",
                "error",
                "-threads",
                "2",
                "-ss",
                &format!("{:.3}", t as f64 / 1000.),
                "-i",
            ])
            .arg(&m.path)
            .args([
                "-map",
                "0:v:0",
                "-vf",
                &format!("format=rgb24,crop={w}:{h}:{x}:{y}"),
                "-frames:v",
                "1",
                "-c:v",
                "ppm",
                "-f",
                "image2pipe",
                "-",
            ])
            .stdout(file)
            .output()
            .map_err(err)?;
        if !result.status.success()
            || guard.0.metadata().map_err(err)?.len() < u64::from(w) * u64::from(h) * 3
        {
            return Err("Cannot decode clean frame. Choose an earlier frame.".into());
        }
        Ok(guard)
    }
    fn graph(&self, m: &Media, at: f64) -> Result<String, String> {
        let [left, top, w, h] = self.bounds(m);
        let motion = &self.motion;
        let time = format!("(t*1000+{})", (at * 1000.).round() as u32);
        let axis = |index, base: u32| {
            if motion.keys.is_empty() {
                base.to_string()
            } else {
                format!("'round({})'", coordinate(&motion.keys, index, &time))
            }
        };
        let x = axis(1, left);
        let y = axis(2, top);
        let gate = if motion.start > 0 || motion.end.is_some() || !motion.gaps.is_empty() {
            let mut allowed = String::new();
            for [a, b] in motion.gaps.iter() {
                allowed += &format!("*not(gte({time},{a})*lt({time},{b}))");
            }
            format!(
                ":enable='gte({time},{})*lt({time},{}){allowed}'",
                motion.start,
                motion.end.unwrap_or(u32::MAX)
            )
        } else {
            String::new()
        };
        if motion.reference.is_some() {
            // Repeat the cropped plate on the source clock before evaluating the moving crop.
            let [sx, sy, sw, sh] = self.sweep(m);
            let source = |axis, default: &str| {
                if motion.source_keys.is_empty() {
                    default.to_owned()
                } else {
                    format!(
                        "'round(({})/{})'",
                        coordinate(&motion.source_keys, axis, &time),
                        motion.source_unit()
                    )
                }
            };
            let u = source(1, &x);
            let v = source(2, &y);
            let transform = if motion.warp.is_empty() {
                format!("crop={w}:{h}:{u}-{sx}:{v}-{sy}")
            } else {
                let [px, py] = motion.padding(w, h);
                let (cw, ch) = (w + 2 * px, h + 2 * py);
                let t = format!("(T*1000+{})", (at * 1000.).round() as u32);
                let fx = coordinate(&motion.source_keys, 1, &t);
                let fy = coordinate(&motion.source_keys, 2, &t);
                let a = coordinate(&motion.warp, 1, &t);
                let b = coordinate(&motion.warp, 2, &t);
                // Crop first so that resampling work is independent of the full frame size.
                let channel = |c: &str| {
                    if !motion.perspective.is_empty() {
                        let d = coordinate(&motion.vertical, 1, &t);
                        let e = coordinate(&motion.vertical, 2, &t);
                        let g = coordinate(&motion.perspective, 1, &t);
                        let hq = coordinate(&motion.perspective, 2, &t);
                        return format!("{c}='if(eq(X,0),st(0,({a})/100000);st(1,1-({b})/100000);st(4,({fx})/256);st(5,({fy})/256);st(6,({d})/100000-1);st(7,({e})/100000);st(8,(({g})/100000-1)/{w});st(9,(({hq})/100000-1)/{h}));st(2,X-(W-1)/2);st(3,Y-(H-1)/2);{c}((W-1)/2+ld(4)-round(ld(4))+(ld(0)*ld(2)+ld(1)*ld(3))/max(0.5,1+ld(8)*ld(2)+ld(9)*ld(3)),(H-1)/2+ld(5)-round(ld(5))+(ld(6)*ld(2)+ld(7)*ld(3))/max(0.5,1+ld(8)*ld(2)+ld(9)*ld(3)))'");
                    }

                    format!("{c}='if(eq(X,0),st(0,({a})/100000);st(1,({b})/100000-1);st(4,({fx})/256);st(5,({fy})/256));st(2,X-(W-1)/2);st(3,Y-(H-1)/2);{c}((W-1)/2+ld(4)-round(ld(4))+ld(0)*ld(2)-ld(1)*ld(3),(H-1)/2+ld(5)-round(ld(5))+ld(1)*ld(2)+ld(0)*ld(3))'")
                };
                format!("crop={cw}:{ch}:{u}-{}:{v}-{},format=gbrp,geq={}:{}:{}:interpolation=bilinear,crop={w}:{h}:{px}:{py},format=rgb24",sx+px,sy+py,channel("r"),channel("g"),channel("b"))
            };
            let mut g=format!("[0:v:0]format=rgb24,split[bg][src];[src]crop={sw}:{sh}:{sx}:{sy}[clock];[clock][plate_in]overlay=0:0:format=rgb:repeatlast=1,{transform}[clean];");
            if self.mask.is_some() {
                g+=&format!("[bg]split[base][raw];[raw]crop={w}:{h}:{x}:{y},format=gbrp[patch];[clean]format=gbrp[roi];[1:v:0]format=gbrp[mask];[patch][roi][mask]maskedmerge,format=rgb24[fixed];[base][fixed]overlay={x}:{y}:format=rgb{gate}[out]");
            } else {
                g += &format!("[bg][clean]overlay={x}:{y}:format=rgb{gate}[out]");
            }
            return Ok(g);
        }
        let temporal = if motion.temporal
            && (self.fill || (self.mask.is_none() && motion.levels.is_empty()))
        {
            ",format=gbrp,atadenoise=s=5:0a=0.04:1a=0.04:2a=0.04,format=rgb24"
        } else {
            ""
        };
        if self.fill {
            let edge = |x: u32, y: u32| x == 0 || y == 0 || x + w >= m.w || y + h >= m.h;
            // delogo needs one sample outside each side. Replicate missing
            // neighbours on the repair branch only. Keep the mask, overlay
            // and final output in the original (unpadded) coordinates.
            let context = if motion.keys.is_empty() && edge(left, top) {
                let l = u32::from(left == 0);
                let t = u32::from(top == 0);
                let r = u32::from(left + w == m.w);
                let b = u32::from(top + h == m.h);
                let (cw, ch, cx, cy) = (
                    w + 2 - l - r,
                    h + 2 - t - b,
                    left.saturating_sub(1),
                    top.saturating_sub(1),
                );
                format!("crop={cw}:{ch}:{cx}:{cy},format=yuv444p,pad={}:{}:{l}:{t},fillborders=left={l}:right={r}:top={t}:bottom={b}:mode=smear",w+2,h+2)
            } else if motion.keys.iter().any(|k| edge(k[1], k[2])) {
                // The moving crop can cross between interior and boundary
                // on any frame, so keep the coordinate offset constant.
                format!("format=yuv444p,pad=iw+2:ih+2:1:1,fillborders=left=1:right=1:top=1:bottom=1:mode=smear,crop={}:{}:{x}:{y}",w+2,h+2)
            } else {
                format!("crop={}:{}:{x}-1:{y}-1,format=yuv444p", w + 2, h + 2)
            };
            let crop = format!("{context},delogo=x=1:y=1:w={w}:h={h},crop={w}:{h}:1:1");
            if self.mask.is_some() {
                return Ok(format!("[0:v:0]format=rgb24,split[bg][src];[src]{crop}{temporal},format=gbrp[clean];[bg]split[base][raw];[raw]crop={w}:{h}:{x}:{y},format=gbrp[patch];[1:v:0]format=gbrp[mask];[patch][clean][mask]maskedmerge,format=rgb24[fixed];[base][fixed]overlay={x}:{y}:format=rgb{gate}[out]"));
            }
            return Ok(format!("[0:v:0]format=rgb24,split[bg][src];[src]{crop},format=rgb24{temporal}[roi];[bg][roi]overlay={x}:{y}:format=rgb{gate}[out]"));
        }
        let rgb = self
            .rgb
            .unwrap_or(if self.white { [255; 3] } else { [0; 3] });
        let a = self.opacity as u32;
        if self.mask.is_some() || !motion.levels.is_empty() {
            // FFmpeg gbrp stores the planes in green, blue, red order.
            let [r, g, b] =
                rgb.map(|k| format!("clip(round((x*25500-{k}*y*{a})/(25500-y*{a})),0,255)"));
            let inputs = if motion.levels.is_empty() {
                "format=gbrp[patch];[1:v:0]format=gbrp[mask]".to_owned()
            } else {
                // Repeat the PPM on the crop's clock. Scale the mask before
                // inversion, calculating the time-dependent factor once per row.
                let clock = format!("(T*1000+{})", (at * 1000.).round() as u32);
                let level = coordinate(&motion.levels, 1, &clock);
                let (mask, sample) = if self.mask.is_some() {
                    ("[clock][1:v:0]overlay=0:0:format=rgb:repeatlast=1,format=rgb24,extractplanes=g","lum(X,Y)")
                } else {
                    ("[clock]format=gray", "255")
                };
                format!("split[raw][clock];[raw]format=gbrp[patch];{mask},geq=lum='if(eq(X,0),st(0,({level})/100));round({sample}*ld(0))':interpolation=nearest,format=gbrp[mask]")
            };
            return Ok(format!("[0:v:0]format=rgb24,split[bg][src];[src]crop={w}:{h}:{x}:{y},{inputs};[patch][mask]lut2=c0='{g}':c1='{b}':c2='{r}',format=rgb24[roi];[bg][roi]overlay={x}:{y}:format=rgb{gate}[out]"));
        }
        let [r, g, b] = rgb.map(|k| format!("round((val*100-{})/{})", k as u32 * a, 100 - a));
        Ok(format!("[0:v:0]format=rgb24,split[bg][src];[src]crop={w}:{h}:{x}:{y},lutrgb=r='{r}':g='{g}':b='{b}'{temporal}[roi];[bg][roi]overlay={x}:{y}:format=rgb{gate}[out]"))
    }
}
#[derive(Clone)]
pub struct Plan {
    pub base: Fix,
    pub regions: Vec<Region>,
    pub feather: u32,
    pub compare: bool,
}
impl From<Fix> for Plan {
    fn from(base: Fix) -> Self {
        Self {
            base,
            regions: vec![],
            feather: 0,
            compare: false,
        }
    }
}
fn union([x, y, w, h]: Bounds, [a, b, c, d]: Bounds) -> Bounds {
    [
        x.min(a),
        y.min(b),
        (x + w).max(a + c) - x.min(a),
        (y + h).max(b + d) - y.min(b),
    ]
}
fn overlap([x, y, w, h]: Bounds, [a, b, c, d]: Bounds) -> bool {
    x < a + c && a < x + w && y < b + d && b < y + h
}
pub fn area([x, y, w, h]: Bounds, m: &Media) -> Area {
    [
        x as f32 / m.w as f32,
        y as f32 / m.h as f32,
        (x + w) as f32 / m.w as f32,
        (y + h) as f32 / m.h as f32,
    ]
}
impl Plan {
    // Only merge intersecting boxes. Disjoint marks retain independent crops.
    fn patches(&self, m: &Media) -> Result<Vec<Fix>, String> {
        if self.regions.is_empty() || self.base.mask.is_some() {
            return Ok(vec![self.base.clone()]);
        }
        let mut pending = self.regions.clone();
        if pending.iter().any(|r| r.treatment.is_some_and(|t| t.ai)) {
            return Err("LaMa requires image processing".into());
        }
        let fallback = crate::selection::Treatment {
            ai: false,
            rgb: self.base.rgb,
            white: self.base.white,
            fill: self.base.fill,
            opacity: self.base.opacity,
            feather: self.feather as u8,
        };
        for r in &mut pending {
            let style = r.treatment.get_or_insert(fallback);
            // Compare effective corrections, including pure white or black entered via RGB.
            if style.fill {
                style.opacity = 1;
                style.white = false;
                style.rgb = None
            } else {
                style.rgb = Some(style.color());
                style.white = false;
            }
        }
        for (i, a) in pending.iter().enumerate() {
            for (j, b) in pending.iter().enumerate().skip(i + 1) {
                let timed = a.motion.timed() || b.motion.timed();
                // Fixed unfeathered Unblend masks may share a box if their pixels are disjoint.
                let fixed = |r: &Region| {
                    r.motion.keys.is_empty()
                        && r.pixels.is_some()
                        && r.treatment.is_some_and(|t| !t.fill && t.feather == 0)
                };
                if timed
                    && !(fixed(a)
                        && fixed(b)
                        && (!a.motion.levels.is_empty()
                            || !b.motion.levels.is_empty()
                            || !a.motion.gaps.is_empty()
                            || !b.motion.gaps.is_empty()))
                {
                    if conflict(a, b, ms(m.duration)) {
                        return Err(format!(
                            "Paths {} and {} may overlap. Adjust their positions or times.",
                            i + 1,
                            j + 1
                        ));
                    }
                    continue;
                }
                if (a.treatment != b.treatment || timed)
                    && overlap(a.bounds, b.bounds)
                    && (!timed || conflict(a, b, ms(m.duration)))
                {
                    let [x, y, w, h] = a.bounds;
                    let [u, v, c, d] = b.bounds;
                    let covered = |r: &Region, i: u32, j: u32| {
                        let [x, y, w, h] = r.bounds;
                        r.pixels
                            .as_ref()
                            .is_none_or(|p| p.sample(i - x, j - y, w, h) > 0)
                    };
                    for row in y.max(v)..(y + h).min(v + d) {
                        for col in x.max(u)..(x + w).min(u + c) {
                            if (a.treatment.unwrap().feather > 0
                                || b.treatment.unwrap().feather > 0)
                                || (covered(a, col, row) && covered(b, col, row))
                            {
                                return Err(format!("Regions {} and {} overlap. Separate them or match their settings.",i+1,j+1));
                            }
                        }
                    }
                }
            }
        }

        let mut out = vec![];
        while let Some(seed) = pending.pop() {
            let motion = seed.motion.clone();
            let style = seed.treatment.unwrap();
            let mut bounds = seed.bounds;
            let mut group = vec![seed];
            while let Some(i) = pending.iter().position(|r| {
                !motion.timed()
                    && !r.motion.timed()
                    && r.treatment == Some(style)
                    && overlap(bounds, r.bounds)
            }) {
                let r = pending.swap_remove(i);
                bounds = union(bounds, r.bounds);
                group.push(r);
            }
            let mut f = self.base.clone();
            f.motion = motion;
            f.area = area(bounds, m);
            f.white = style.white;
            f.rgb = style.rgb;
            f.opacity = style.opacity;
            f.fill = style.fill;
            if style.feather > 0 || group.len() > 1 || group[0].pixels.is_some() {
                let [x, y, w, h] = bounds;
                if w * h > 16_000_000 {
                    return Err("Reduce the overlap or feathered area (16 MP limit).".into());
                }
                let mut mask = Bitmap {
                    w,
                    h,
                    data: vec![0; (w * h) as usize],
                };
                for r in group {
                    let [a, b, c, d] = r.bounds;
                    for j in 0..d {
                        let offset = ((j + b - y) * w + a - x) as usize;
                        let line = &mut mask.data[offset..offset + c as usize];
                        if let Some(src) = &r.pixels {
                            for (i, v) in line.iter_mut().enumerate() {
                                *v = (*v).max(src.sample(i as u32, j, c, d))
                            }
                        } else {
                            line.fill(255)
                        }
                    }
                }
                mask.feather(style.feather as u32);
                f.mask = Some(write_mask(&mask)?);
            }
            out.push(f)
        }
        Ok(out)
    }
}
fn temp_ppm() -> Result<(std::fs::File, Arc<Mask>), String> {
    static SERIAL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "PixelVoid-{}-{}-{}.ppm",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    let file = std::fs::File::create_new(&path).map_err(err)?;
    Ok((file, Arc::new(Mask(path))))
}
fn write_mask(b: &Bitmap) -> Result<Arc<Mask>, String> {
    use std::io::Write;
    let (file, mask) = temp_ppm()?;
    let mut file = std::io::BufWriter::new(file);
    writeln!(file, "P6\n{} {}\n255", b.w, b.h).map_err(err)?;
    let mut line = Vec::with_capacity(b.w as usize * 3);
    for row in b.data.chunks_exact(b.w as usize) {
        line.clear();
        for &v in row {
            line.extend_from_slice(&[v; 3])
        }
        file.write_all(&line).map_err(err)?
    }
    file.flush().map_err(err)?;
    Ok(mask)
}
pub(crate) fn input(
    m: &Media,
    plan: Option<&Plan>,
    at: f64,
    play: bool,
    finish: &str,
) -> Result<(Command, Vec<Fix>), String> {
    input_rate(m, plan, at, play, finish, 15)
}
fn input_rate(
    m: &Media,
    plan: Option<&Plan>,
    at: f64,
    play: bool,
    finish: &str,
    fps: u32,
) -> Result<(Command, Vec<Fix>), String> {
    let mut c = ff();
    c.args(["-v", "error"]);
    if at > 0. {
        c.args(["-ss", &format!("{at:.6}")]);
    }
    c.arg("-i").arg(&m.path);
    let Some(plan) = plan else {
        c.args(["-map", "0:v:0"]);
        if play {
            c.args(["-vf", &format!("fps={fps}")]);
        }
        return Ok((c, vec![]));
    };
    let mut patches = plan.patches(m)?;
    let mut graph = String::new();
    let mut input = "[0:v:0]".to_string();
    let mut index = 0;
    // A review timestamp may lie on the other side of a skip boundary from
    // the frame chosen by fps. Gate those repairs on the source clock first.
    // Apply keyframes, trims and fades at actual source times, too.
    let late_review = play && patches.iter().any(|f| f.motion.timed());
    if play && !late_review {
        graph.push_str(&format!("[0:v:0]fps={fps}[review];"));
        input = "[review]".into();
    }
    if plan.compare {
        graph.push_str(&format!("{input}format=rgb24,split[original][first];"));
        input = "[first]".into();
    }
    let mut plates = vec![];
    for (i, f) in patches.iter().enumerate() {
        if let Some(mask) = &f.mask {
            index += 1;
            c.arg("-i").arg(&mask.0);
        }
        let next = format!("[stage{i}]");
        let mut g = f
            .graph(m, at)?
            .replace("[1:v:0]", &format!("[{index}:v:0]"));
        if let Some(t) = f.motion.reference {
            let plate = f.extract_plate(m, t)?;
            index += 1;
            c.arg("-i").arg(&plate.0);
            g = g.replace("[plate_in]", &format!("[{index}:v:0]"));
            let mut guard = plan.base.clone();
            guard.mask = Some(plate);
            plates.push(guard);
        }
        for label in [
            "bg", "src", "patch", "mask", "roi", "clean", "raw", "base", "fixed", "clock",
        ] {
            g = g.replace(&format!("[{label}]"), &format!("[{label}{i}]"));
        }
        graph.push_str(&g.replace("[0:v:0]", &input).replace("[out]", &next));
        graph.push(';');
        input = next;
    }
    let rate = if late_review {
        format!(",fps={fps}")
    } else {
        String::new()
    };
    if plan.compare {
        graph.push_str(&format!(
            "{input}format=rgb24[processed];[original][processed]hstack=inputs=2{rate}[out]"
        ))
    } else {
        graph.push_str(&format!("{input}{finish}{rate}[out]"))
    }
    patches.extend(plates);
    if let Some(script) = install_graph(&mut c, &graph)? {
        let mut guard = plan.base.clone();
        guard.mask = Some(script);
        patches.push(guard);
    }
    c.args(["-map", "[out]"]);
    Ok((c, patches))
}
#[path = "fade.rs"]
pub mod fade;
fn install_graph(c: &mut Command, graph: &str) -> Result<Option<Arc<Mask>>, String> {
    if graph.len() > 16000 {
        // Avoid the Windows command length ceiling. The temporary graph must
        // outlive the child just like the per-patch PPM masks.
        let path = std::env::temp_dir().join(format!(
            "PixelVoid-{}-{}.ffgraph",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        use std::io::Write;
        let mut file = std::fs::File::create_new(&path).map_err(err)?;
        let script = Arc::new(Mask(path));
        file.write_all(graph.as_bytes()).map_err(err)?;
        c.arg("-filter_complex_script").arg(&script.0);
        Ok(Some(script))
    } else {
        c.args(["-filter_complex", graph]);
        Ok(None)
    }
}
pub fn preview(
    m: Media,
    fix: Option<Plan>,
    at: f32,
    play: bool,
    speed: f32,
    tx: SyncSender<Event>,
    stop: Arc<AtomicBool>,
) -> Result<Event, String> {
    preview_at(m, fix, at as f64, play, speed, tx, stop)
}
fn review_delay(
    clock: &mut Option<std::time::Instant>,
    now: std::time::Instant,
    n: u64,
    speed: f32,
    fps: u32,
) -> std::time::Duration {
    let origin = clock.get_or_insert(now);
    let target = std::time::Duration::from_secs_f64(n as f64 / (fps as f64 * speed as f64));
    let elapsed = now.duration_since(*origin);
    if elapsed > target + std::time::Duration::from_secs_f64(1. / (fps as f64 * speed as f64)) {
        *origin = now - target;
        std::time::Duration::ZERO
    } else {
        target.saturating_sub(elapsed)
    }
}
#[test]
fn review_clock_restarts_after_stalls() {
    use std::time::{Duration, Instant};
    for fps in [15, 24, 30] {
        for speed in [0.5, 1., 1.5, 2.] {
            let mut clock = None;
            let t = Instant::now() + Duration::from_secs(3);
            let step = Duration::from_secs_f64(1. / (fps as f64 * speed as f64));
            assert!(review_delay(&mut clock, t, 0, speed, fps).is_zero());
            assert_eq!(review_delay(&mut clock, t, 1, speed, fps), step);
            let late = t + Duration::from_secs(2);
            assert!(review_delay(&mut clock, late, 2, speed, fps).is_zero());
            assert!(
                review_delay(&mut clock, late, 3, speed, fps).abs_diff(step)
                    <= Duration::from_nanos(1)
            );
        }
    }
}
pub fn preview_at(
    m: Media,
    fix: Option<Plan>,
    at: f64,
    play: bool,
    speed: f32,
    tx: SyncSender<Event>,
    stop: Arc<AtomicBool>,
) -> Result<Event, String> {
    review(m, fix, at, play, speed, 15, 1280, tx, stop)
}
pub fn review(
    m: Media,
    fix: Option<Plan>,
    at: f64,
    play: bool,
    speed: f32,
    fps: u32,
    edge: u32,
    tx: SyncSender<Event>,
    stop: Arc<AtomicBool>,
) -> Result<Event, String> {
    if ![15, 24, 30].contains(&fps)
        || ![720, 1280, 1920].contains(&edge)
        || !(0.5..=2.).contains(&speed)
    {
        return Err("Invalid review settings".into());
    }
    let compare = fix.as_ref().is_some_and(|p| p.compare);
    if compare && (m.w > 8192 || m.w * m.h > 25_000_000) {
        return Err("Frame too large for side-by-side decoding. Use Preview.".into());
    }
    let (mut c, _masks) = input_rate(&m, fix.as_ref(), (at - 0.0001).max(0.), play, "null", fps)?;
    if !play {
        c.args(["-frames:v", "1"]);
    } else {
        if m.w.max(m.h) > edge {
            let scale = edge as f32 / m.w.max(m.h) as f32;
            c.args([
                "-s",
                &format!(
                    "{}x{}",
                    (m.w as f32 * scale).round().max(1.) * if compare { 2. } else { 1. },
                    (m.h as f32 * scale).round().max(1.)
                ),
            ]);
        }
    }
    let mut child = c
        .args(["-c:v", "ppm", "-f", "image2pipe", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(err)?;
    let mut r = BufReader::with_capacity(128 * 1024, child.stdout.take().unwrap());
    let mut n = 0;
    let mut clock = None;
    while !stop.load(Ordering::Relaxed) {
        let Ok((f, paired)) = read_review(&mut r, compare) else {
            break;
        };
        if play {
            // Start after decode. Rebase after a stall instead of bursting
            // through buffered frames, which also jumps the audio position.
            std::thread::sleep(review_delay(
                &mut clock,
                std::time::Instant::now(),
                n,
                speed,
                fps,
            ));
            if stop.load(Ordering::Relaxed) {
                break;
            }
        }
        let time = at + n as f64 / fps as f64;
        let event = if let Some(other) = paired {
            Event::Pair(f, other, time)
        } else {
            Event::Frame(f, time)
        };
        if tx.send(event).is_err() {
            break;
        }
        n += 1;
        if !play {
            break;
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    if n == 0 {
        return Err("Preview unavailable. Try another position or selection.".into());
    }
    Ok(Event::End)
}
fn output(p: &Path, still: bool) -> PathBuf {
    let ext = if still { "png" } else { "mp4" };
    for i in 1.. {
        let dest = p.with_file_name(format!(
            "{}-PixelVoid-{i}.{ext}",
            p.file_stem().unwrap_or_default().to_string_lossy()
        ));
        if !dest.exists() {
            return dest;
        }
    }
    unreachable!()
}
#[path = "encode.rs"]
mod encode;
#[allow(unused_imports)]
pub use encode::{encode, encode_pixels, encode_stream, Options};
#[allow(dead_code)]
pub fn export(
    clip: Option<(f64, f64)>,
    m: Media,
    f: impl Into<Plan>,
    tx: SyncSender<Event>,
    stop: Arc<AtomicBool>,
) -> Result<Event, String> {
    encode(
        clip,
        m,
        f.into(),
        Options::default(),
        tx,
        stop,
        Default::default(),
    )
}

#[derive(Debug)]
pub struct Mask(PathBuf);
impl Drop for Mask {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

// Estimate the stationary light component using each pixel's second-darkest
// observation. Invert luminance for dark logos. Normalize to a user-set peak.
pub fn learn(m: Media, f: Fix, stop: Arc<AtomicBool>) -> Result<Event, String> {
    use std::io::Write;
    if m.duration < 0.5 {
        return Err("Use a longer clip with changing backgrounds.".into());
    }
    let [x, y, w, h] = f.bounds(&m);
    let n = w as usize * h as usize;
    if !(32..=2000000).contains(&n) {
        return Err("Select a logo between 32 and 2 million pixels.".into());
    }
    let mut lows = vec![[255u8; 2]; n];
    let mut maxes = vec![0u8; n];
    let mut count = 0;
    for i in 0..12 {
        if stop.load(Ordering::Relaxed) {
            return Ok(Event::End);
        }
        let at = m.duration * (i as f32 + 0.4) / 12.;
        let data = ff()
            .args(["-v", "error", "-ss", &at.to_string(), "-i"])
            .arg(&m.path)
            .args([
                "-frames:v",
                "1",
                "-vf",
                &format!("crop={w}:{h}:{x}:{y}:exact=1,format=gray"),
                "-f",
                "rawvideo",
                "-",
            ])
            .output()
            .map_err(err)?
            .stdout;
        if data.len() != n {
            continue;
        }
        count += 1;
        for ((pair, max), val) in lows.iter_mut().zip(&mut maxes).zip(data) {
            let v = if f.white { val } else { 255 - val };
            *max = (*max).max(v);
            if v < pair[0] {
                pair[1] = pair[0];
                pair[0] = v
            } else {
                pair[1] = pair[1].min(v)
            }
        }
    }
    if count < 6 {
        return Err("Too few readable samples for this clip.".into());
    }
    let moving = lows
        .iter()
        .zip(maxes)
        .filter(|(p, m)| m.saturating_sub(p[1]) > 15)
        .count();
    if moving < n / 4 {
        return Err("Background is too static. Try Fill or manual opacity.".into());
    }
    let mut sorted: Vec<u8> = lows.iter().map(|p| p[1]).collect();
    sorted.sort_unstable();
    let floor = sorted[n / 3].saturating_add(6);
    let peak = sorted[n * 98 / 100];
    if peak.saturating_sub(floor) < 8 {
        return Err("No distinct overlay found. Try a different selection.".into());
    }
    let mut bytes = Vec::with_capacity(n * 3);
    for pair in lows {
        let weight =
            (255u32 * pair[1].saturating_sub(floor) as u32 / (peak - floor) as u32).min(255) as u8;
        bytes.extend_from_slice(&[weight; 3]);
    }
    let (mut file, mask) = temp_ppm()?;
    write!(file, "P6\n{w} {h}\n255\n").map_err(err)?;
    file.write_all(&bytes).map_err(err)?;
    Ok(Event::Learned(mask))
}

pub const TILE_W: u32 = 256;
pub const TILE_H: u32 = 144;
// Decode one small frame. Drain stdout concurrently so cancellation also works
// when the child is waiting for a slow input, or the pipe fills.
pub fn thumbnail(path: &Path, video: bool, stop: &AtomicBool) -> Option<Vec<u8>> {
    use std::io::Read;
    use std::time::{Duration, Instant};
    let bytes = (TILE_W * TILE_H * 4) as usize;
    let start = Instant::now();
    for seek in [true, false] {
        if seek && !video {
            continue;
        }
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let mut c = ff();
        c.args(["-v", "error", "-threads", "1", "-filter_threads", "1"]);
        if seek {
            c.args(["-ss", "0.8"]);
        }
        let mut child=c.arg("-i").arg(path).args(["-map","0:v:0","-frames:v","1","-an","-sn","-vf",
 "scale=256:144:force_original_aspect_ratio=decrease:flags=bilinear,pad=256:144:(ow-iw)/2:(oh-ih)/2:color=0x0c0c0e,format=rgba",
 "-threads","1","-f","rawvideo","pipe:1"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let pipe = child.stdout.take()?;
        let reader = std::thread::spawn(move || {
            let mut data = vec![0; bytes];
            let mut input = pipe;
            input.read_exact(&mut data).ok().map(|_| data)
        });
        let ok = loop {
            match child.try_wait() {
                Ok(Some(exit)) => break exit.success(),
                Ok(None)
                    if !stop.load(Ordering::Relaxed)
                        && start.elapsed() < Duration::from_secs(8) =>
                {
                    std::thread::sleep(Duration::from_millis(15))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = reader.join();
                    return None;
                }
            }
        };
        let result = reader.join().ok().flatten();
        if ok && result.is_some() {
            return result;
        }
    }
    None
}

// Exchange the editable selection, before feathering and learned opacity.
pub fn save_selection(m: &Media, regions: &[Region]) -> Result<Event, String> {
    use std::io::Write;
    let dest = output(
        &m.path.with_file_name(format!(
            "{}-mask.png",
            m.path.file_stem().unwrap_or_default().to_string_lossy()
        )),
        true,
    );
    let mut child = ff()
        .args([
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "gray",
            "-s",
            &format!("{}x{}", m.w, m.h),
            "-i",
            "pipe:0",
            "-frames:v",
            "1",
            "-c:v",
            "png",
            "-n",
        ])
        .arg(&dest)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(err)?;
    let mut pipe = child.stdin.take().unwrap();
    let mut row = vec![0; m.w as usize];
    for j in 0..m.h {
        row.fill(0);
        for r in regions {
            let [x, y, w, h] = r.bounds;
            if j < y || j >= y + h {
                continue;
            }
            let part = &mut row[x as usize..(x + w) as usize];
            if let Some(mask) = &r.pixels {
                for (i, v) in part.iter_mut().enumerate() {
                    *v = (*v).max(mask.sample(i as u32, j - y, w, h))
                }
            } else {
                part.fill(255)
            }
        }
        if pipe.write_all(&row).is_err() {
            break;
        }
    }
    drop(pipe);
    if !child.wait().map_err(err)?.success() {
        return Err("Could not write mask PNG".into());
    }
    Ok(Event::Saved(dest))
}
pub fn read_selection(m: &Media, path: PathBuf) -> Result<Event, String> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("png"))
    {
        return Err("Choose a grayscale PNG mask".into());
    }
    let Event::Loaded(info, frame) = load(path)? else {
        unreachable!()
    };
    if info.w != m.w || info.h != m.h {
        return Err(format!("Mask must be {} × {} px", m.w, m.h));
    }
    let data = frame
        .2
        .chunks_exact(3)
        .map(|p| ((77 * p[0] as u32 + 150 * p[1] as u32 + 29 * p[2] as u32 + 128) >> 8) as u8)
        .collect();
    let r = Region::trim(
        Bitmap {
            w: m.w,
            h: m.h,
            data,
        },
        0,
        0,
    )
    .ok_or("Empty mask")?;
    Ok(Event::Imported(r))
}

// Query a short timestamp window only when the user requests a source frame.
#[path = "seek.rs"]
mod seek;
pub use seek::FrameIndex;
pub fn timeline(m: Media, tx: SyncSender<(f32, Frame)>, stop: Arc<AtomicBool>) {
    for i in 0..6 {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let t = m.duration * i as f32 / 6.;
        let Ok(o)=ff().args(["-v","error","-threads","1","-ss",&t.to_string(),"-i"]).arg(&m.path).args(["-map","0:v:0","-an","-frames:v","1","-vf","scale=144:81:force_original_aspect_ratio=decrease,pad=144:82:(ow-iw)/2:(oh-ih)/2:color=black","-c:v","ppm","-f","image2pipe","-"]).output() else{break};
        if let Ok(f) = ppm(&mut o.stdout.as_slice()) {
            if tx.send((t, f)).is_err() {
                break;
            }
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn pcm(m: &Media, at: f64, speed: f32) -> Command {
    let mut c = ff();
    c.args(["-v", "error", "-ss", &at.to_string(), "-i"])
        .arg(&m.path)
        .args([
            "-map",
            "0:a:0",
            "-vn",
            "-af",
            &format!("atempo={speed}"),
            "-ac",
            "2",
            "-ar",
            "48000",
            "-f",
            "s16le",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    c
}
impl Mask {
    pub fn bitmap(&self) -> Result<Arc<Bitmap>, String> {
        let f = ppm(&mut BufReader::new(
            std::fs::File::open(&self.0).map_err(err)?,
        ))?;
        Ok(Arc::new(Bitmap {
            w: f.0,
            h: f.1,
            data: f.2.chunks_exact(3).map(|p| p[0]).collect(),
        }))
    }
}
