mod eco;
mod media;
mod profile;
mod selection;
mod tracking;
use media::*;
use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, mpsc::sync_channel, Arc},
};
fn main() {
    for arg in std::env::args().skip(1) {
        let index = FrameIndex::default();
        let Event::Loaded(m, frame) = load(PathBuf::from(&arg)).unwrap() else {
            panic!()
        };
        if arg.ends_with("clock-test.mp4") {
            pause_clock(m);
            continue;
        }
        if arg.ends_with("rgb-test.mp4") {
            let fix = Fix {
                area: area([80, 40, 80, 60], &m),
                opacity: 25,
                white: true,
                fill: false,
                mask: None,
                motion: Default::default(),
                rgb: None,
            };
            let (tx, _rx) = sync_channel(100);
            let Event::Saved(path) = encode(
                Some((0., 0.5)),
                m.clone(),
                fix.into(),
                Options {
                    codec: 3,
                    ..Default::default()
                },
                tx,
                Default::default(),
                Default::default(),
            )
            .unwrap() else {
                panic!()
            };
            let decode = |p: &std::path::Path| {
                let out = std::process::Command::new("ffmpeg")
                    .args(["-v", "error", "-i"])
                    .arg(p)
                    .args([
                        "-frames:v",
                        "12",
                        "-pix_fmt",
                        "rgb24",
                        "-f",
                        "rawvideo",
                        "-",
                    ])
                    .output()
                    .unwrap();
                assert!(out.status.success());
                assert_eq!(out.stdout.len(), 320 * 180 * 3 * 12);
                out.stdout
            };
            let a = decode(&m.path);
            let b = decode(&path);
            let mut changes = 0;
            for (i, (before, after)) in a.chunks_exact(3).zip(b.chunks_exact(3)).enumerate() {
                if (80..160).contains(&(i % 320)) && (40..100).contains(&(i / 320 % 180)) {
                    changes += usize::from(before != after)
                } else {
                    assert_eq!(before, after);
                }
            }
            assert!(changes > 1000);
            println!("RGB lossless preserves every outside pixel across 12 trimmed frames");
            continue;
        }
        if arg.ends_with("spin.mkv") {
            let region = selection::Region {
                bounds: [40, 40, 40, 32],
                pixels: None,
                motion: Default::default(),
                treatment: Some(selection::Treatment {
                    white: true,
                    fill: false,
                    ai: true,
                    opacity: 30,
                    feather: 0,
                    rgb: None,
                }),
            };
            let (tx, _rx) = sync_channel(16);
            let Event::Tracked(path, why) =
                tracking::track_mode(m, region, 0., tx, Default::default(), true).unwrap()
            else {
                panic!()
            };
            println!("{} {:?} {:?}", why, path.keys, path.poses);
            assert_eq!(path.end, Some(1900));
            for n in 0..19u32 {
                let [x, y, _, _] = path.position(n * 100, [40, 40, 40, 32]);
                let [scale, angle] = path.pose(n * 100);
                assert!(x.abs_diff(40 + 3 * n) <= 1 && y.abs_diff(40 + n) <= 1);
                assert!(
                    scale.abs_diff(100 + n.min(5) * 5) <= 5
                        && angle.abs_diff(90 + n.min(14) * 5) <= 5
                );
            }
            println!("Translation, rotation, zoom and cut passed");
            continue;
        }
        if arg.ends_with("dense.mkv") {
            let stop = AtomicBool::new(false);
            let mut t = 90000.010;
            for i in 11..22 {
                let next = index.step(&m, t, true, &stop).unwrap();
                assert!(
                    (next - 90000. - i as f64 / 1000.).abs() < 1e-7,
                    "{i} -> {next}"
                );
                assert_eq!(index.step(&m, next, false, &stop).unwrap(), t);
                let (tx, rx) = sync_channel(2);
                preview_at(m.clone(), None, next, false, 1., tx, Default::default()).unwrap();
                let Event::Frame(f, shown) = rx.recv().unwrap() else {
                    panic!()
                };
                assert_eq!(shown, next);
                let want = ((40 + 6 * i - 16) * 255 / 219) as u8;
                assert!(
                    f.2[0].abs_diff(want) <= 2,
                    "{next} got {} want {want}",
                    f.2[0]
                );
                t = next;
            }
            let fix = Fix {
                area: area([24, 16, 12, 12], &m),
                motion: Default::default(),
                rgb: None,
                mask: None,
                fill: true,
                white: true,
                opacity: 25,
            };
            let (tx, _rx) = sync_channel(128);
            let Event::Saved(dest) =
                export(Some((90000.011, 90000.111)), m, fix, tx, Default::default()).unwrap()
            else {
                panic!()
            };
            let stats = std::process::Command::new("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "stream=duration,nb_frames",
                    "-of",
                    "csv=p=0",
                ])
                .arg(&dest)
                .output()
                .unwrap();
            assert_eq!(
                String::from_utf8_lossy(&stats.stdout).trim(),
                "0.100000,100"
            );
            let pixels = ff()
                .arg("-i")
                .arg(&dest)
                .args(["-pix_fmt", "gray", "-f", "rawvideo", "-"])
                .output()
                .unwrap();
            assert_eq!(pixels.stdout.len(), 100 * 64 * 48);
            for i in 0..100usize {
                let expected = (((40 + 6 * ((i + 11) % 25) - 16) * 255) / 219) as u8;
                assert!(
                    pixels.stdout[i * 3072].abs_diff(expected) <= 5,
                    "frame {i} got {} want {expected}",
                    pixels.stdout[i * 3072]
                );
            }
            println!("25-hour 1000 fps MKV step, 100-frame export and pixel checks passed");
            continue;
        }
        if arg.ends_with("review-size.mp4") {
            for (edge, expected) in [(720, (720, 405)), (1280, (1280, 720)), (1920, (1600, 900))] {
                let (tx, rx) = sync_channel(15);
                review(
                    m.clone(),
                    None,
                    0.,
                    true,
                    2.,
                    24,
                    edge,
                    tx,
                    Default::default(),
                )
                .unwrap();
                let frames: Vec<_> = rx.iter().collect();
                assert_eq!(frames.len(), 6);
                for e in frames {
                    let Event::Frame(f, _) = e else { panic!() };
                    assert_eq!((f.0, f.1), expected);
                }
            }
            let (tx, rx) = sync_channel(2);
            review(
                m.clone(),
                None,
                0.,
                false,
                1.,
                30,
                720,
                tx,
                Default::default(),
            )
            .unwrap();
            let Event::Frame(f, _) = rx.recv().unwrap() else {
                panic!()
            };
            assert_eq!((f.0, f.1), (1600, 900));
            println!("Playback limits, no upscaling and full resolution pause passed");
            continue;
        }
        if arg.ends_with("review-boundary.mp4") {
            boundary_review(&m);
            continue;
        }
        if arg.ends_with("switch.mp4") || arg.ends_with("mixed.mp4") {
            switch_check(&m);
            continue;
        }
        if arg.ends_with("ink-ramp.mp4") {
            let mut r = selection::Region {
                bounds: [80, 40, 80, 80],
                motion: Default::default(),
                pixels: None,
                treatment: Some(selection::Treatment {
                    ai: false,
                    white: false,
                    fill: false,
                    rgb: None,
                    opacity: 30,
                    feather: 0,
                }),
            };
            let stop = AtomicBool::new(false);
            let Event::Fades(keys) = fade::scan(&m, &r, &stop, None).unwrap() else {
                panic!()
            };
            println!("Compressed dark fade {keys:?}");
            r.motion.levels = Arc::new(keys);
            let mut max_error = 0;
            for t in (0u32..3000).step_by(40) {
                let expected = ((t as f64 - 400.).min(2600. - t as f64) / 8.)
                    .clamp(0., 100.)
                    .round() as u32;
                max_error = max_error.max(r.motion.level(t).abs_diff(expected));
            }
            println!("Dark fade worst level error {max_error} percentage points");
            assert!(max_error <= 8);
            continue;
        }
        if arg.ends_with("fade.mp4") {
            fade_check(&m);
            continue;
        }
        if arg.ends_with("slant.mp4")
            || arg.ends_with("tilt.mp4")
            || arg.ends_with("pan.mp4")
            || arg.ends_with("zoom.mp4")
            || arg.ends_with("out.mp4")
        {
            pan_check(&m);
            continue;
        }
        if arg.ends_with("plate.mp4") {
            plate_check(&m);
            continue;
        }
        if arg.ends_with("settings.mp4") {
            export_checks(&m);
            continue;
        }
        if arg.ends_with("pulse.mp4") {
            flicker_check(&m);
            continue;
        }
        if arg.ends_with("motion.mp4") {
            motion_check(&m);
            continue;
        }
        if arg.ends_with("gradient.png") {
            let r = selection::Region {
                motion: Default::default(),
                bounds: [60, 32, 200, 116],
                pixels: None,
                treatment: Some(selection::Treatment {
                    ai: false,
                    rgb: None,
                    white: true,
                    opacity: 25,
                    feather: 0,
                    fill: false,
                }),
            };
            let Event::Estimated(e) = eco::estimate(
                &m,
                r,
                eco::Mode::Single,
                true,
                &AtomicBool::new(false),
                None,
            )
            .unwrap() else {
                panic!()
            };
            let t = e.region.treatment.unwrap();
            println!("Gradient RGB {:?} at {}%", t.color(), t.opacity);
            for (value, expected) in t.color().into_iter().zip([40, 200, 80]) {
                assert!(value.abs_diff(expected) < 10)
            }
            assert!(t.opacity.abs_diff(30) < 4);
            continue;
        }
        if arg.ends_with("duo.mp4") || arg.ends_with("outline.mp4") {
            pair_check(&m);
            continue;
        }
        if arg.ends_with("eco.mp4") {
            eco_check(&m, &frame);
            continue;
        }
        if arg.ends_with("gap-21.mp4") || arg.ends_with("gap-36000.mp4") {
            let delta = if arg.ends_with("gap-21.mp4") {
                21.
            } else {
                36000.
            };
            let stop = AtomicBool::new(false);
            if delta == 21. {
                let next = index.adjacent(&m, 0.36, true, &stop).unwrap();
                assert!((next - 21.4).abs() < 1e-6, "next {next}");
                let prev = FrameIndex::default()
                    .adjacent(&m, 21.4, false, &stop)
                    .unwrap();
                assert!((prev - 0.36).abs() < 1e-6, "previous {prev}");
            }
            let mut at = (delta + 0.4) as f32;
            for k in 11..22 {
                let expected = delta + k as f64 / 25.;
                let next = index.adjacent(&m, at, true, &stop).unwrap();
                assert!((next - expected).abs() < 1e-6, "{next} vs {expected}");
                assert_eq!(index.exact(next as f32), next);
                let back = index.adjacent(&m, next as f32, false, &stop).unwrap();
                assert!((back - expected + 0.04).abs() < 1e-6, "back {back}");
                let (tx, rx) = sync_channel(2);
                preview_at(m.clone(), None, next, false, 1., tx, Default::default()).unwrap();
                let Event::Frame(f, _) = rx.recv().unwrap() else {
                    panic!()
                };
                let wanted = ((40 + 6 * k - 16) * 255 / 219) as u8;
                assert!(
                    f.2[0].abs_diff(wanted) <= 2,
                    "frame {k} decoded {} vs {wanted}",
                    f.2[0]
                );
                at = next as f32;
            }
            assert!(index
                .adjacent(&m, at, true, &AtomicBool::new(true))
                .is_err());
            println!("Source times and decoded pixels passed at {delta} s");
            continue;
        }
        if arg.ends_with("vfr.mp4") {
            let mut m = m;
            let stop = AtomicBool::new(false);
            let mut at = 0.;
            for expected in [0.04, 0.16, 0.2, 0.4, 0.6, 0.8] {
                let next = index.adjacent(&m, at, true, &stop).unwrap() as f32;
                assert!((next - expected).abs() < 0.0003, "{next} vs {expected}");
                let back = index.adjacent(&m, next, false, &stop).unwrap() as f32;
                assert!((back - at).abs() < 0.0003, "back {back} vs {at}");
                at = next;
                index.extend_duration(&mut m);
            }
            assert!(m.duration > 0.8);
            let fix = Fix {
                area: area([140, 60, 32, 24], &m),
                motion: Default::default(),
                rgb: None,
                mask: None,
                fill: true,
                white: true,
                opacity: 25,
            };
            let (tx, _rx) = sync_channel(64);
            let Event::Saved(dest) =
                export(Some((0.16, 0.8)), m.clone(), fix, tx, Default::default()).unwrap()
            else {
                panic!()
            };
            let probe = std::process::Command::new("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-select_streams",
                    "v:0",
                    "-show_entries",
                    "frame=pts_time",
                    "-of",
                    "csv=p=0",
                ])
                .arg(dest)
                .output()
                .unwrap();
            assert!(probe.status.success());
            let pts: Vec<f64> = String::from_utf8_lossy(&probe.stdout)
                .lines()
                .filter_map(|line| line.split(',').next()?.parse().ok())
                .collect();
            assert_eq!(pts.len(), 4, "{pts:?}");
            for (got, want) in pts.iter().zip([0., 0.04, 0.24, 0.44]) {
                assert!((got - want).abs() < 0.0001, "{pts:?}");
            }
            println!("Variable source intervals and trimmed timestamps OK {pts:?}");
            continue;
        }
        if arg.ends_with("test.png") {
            eco_check(&m, &frame);
            check_regions(&m, &frame);
        }
        println!("{}x{} duration {}", m.w, m.h, m.duration);
        let pixels = thumbnail(&m.path, !m.still, &AtomicBool::new(false)).unwrap();
        assert_eq!(pixels.len(), (TILE_W * TILE_H * 4) as usize);
        assert!(pixels.chunks_exact(4).any(|p| p[0] > 30 && p[3] == 255));
        assert!(thumbnail(&m.path, false, &AtomicBool::new(true)).is_none());
        if arg.ends_with("clip.mp4") {
            let stop = AtomicBool::new(false);
            for n in [0, 1, 10, 16, 22] {
                let t = n as f32 / 24.;
                let f = index.adjacent(&m, t, true, &stop).unwrap() as f32;
                assert!((f - t - 1. / 24.).abs() < 0.0002, "next {t} -> {f}");
                let prev = index.adjacent(&m, f, false, &stop).unwrap() as f32;
                assert!((prev - t).abs() < 0.0002, "prev {f} -> {prev}");
            }
            let (tx, rx) = sync_channel(6);
            timeline(m.clone(), tx, Default::default());
            assert_eq!(
                rx.iter().filter(|(_, f)| f.0 == 144 && f.1 == 82).count(),
                6
            );
            let audio = pcm(&m, 0., 1.).output().unwrap();
            assert!(audio.status.success() && audio.stdout.len() > 170000);
            assert!(audio.stdout.iter().any(|v| *v != 0));
            let sped = pcm(&m, 0., 2.).output().unwrap();
            assert!(sped.stdout.len() < audio.stdout.len() * 6 / 10);
            println!("Frame stepping, timeline and PCM speed OK");

            let r = selection::Region::draw(&[[55., 60.], [105., 90.]], 5, m.w, m.h).unwrap();
            for fill in [true, false] {
                let plan = Plan {
                    regions: vec![r.clone()],
                    base: Fix {
                        motion: Default::default(),
                        rgb: None,
                        area: area(r.bounds, &m),
                        opacity: 25,
                        mask: None,
                        white: true,
                        fill,
                    },
                    compare: true,
                    feather: 2,
                };
                let (tx, rx) = sync_channel(32);
                let stop = Arc::new(AtomicBool::new(false));
                preview(
                    m.clone(),
                    Some(plan.clone()),
                    0.,
                    true,
                    1.0,
                    tx.clone(),
                    stop.clone(),
                )
                .unwrap();
                let frames: Vec<_> = rx.try_iter().collect();
                assert!(frames.len() == 15, "{}", frames.len());
                assert!(frames.iter().all(|f| matches!(f, Event::Pair(..))));
                let Event::Saved(path) = export(None, m.clone(), plan, tx, stop).unwrap() else {
                    panic!()
                };
                let Event::Loaded(out, _) = load(path).unwrap() else {
                    panic!()
                };
                assert!((out.duration - m.duration).abs() < 0.08);
                println!(
                    "paired video {} frames and masked export OK (fill={fill})",
                    frames.len()
                );
            }
            let fix = Fix {
                motion: Default::default(),
                rgb: None,
                mask: None,
                area: [0.25, 0.25, 0.75, 0.75],
                opacity: 25,
                white: true,
                fill: false,
            };
            let (tx, _rx) = sync_channel(10);
            let Event::Saved(path) = export(
                Some((0.2, 0.7)),
                m.clone(),
                fix,
                tx,
                Arc::new(AtomicBool::new(false)),
            )
            .unwrap() else {
                panic!()
            };
            let Event::Loaded(clip, _) = load(path).unwrap() else {
                panic!()
            };
            assert!((clip.duration - 0.5).abs() < 0.08);
            println!("Trimmed duration {}", clip.duration);
        }
        if arg.ends_with("shape.mp4") {
            let mut f = Fix {
                motion: Default::default(),
                rgb: None,
                area: [0.25, 0.25, 0.75, 0.75],
                opacity: 25,
                white: true,
                fill: false,
                mask: None,
            };
            let stop = Arc::new(AtomicBool::new(false));
            let Event::Learned(mask) = learn(m.clone(), f.clone(), stop.clone()).unwrap() else {
                panic!()
            };
            f.mask = Some(mask);
            let (tx, rx) = sync_channel(32);
            preview(
                m.clone(),
                Some(f.clone().into()),
                0.,
                false,
                1.0,
                tx.clone(),
                stop.clone(),
            )
            .unwrap();
            let Event::Frame(p, _) = rx.recv().unwrap() else {
                panic!()
            };
            let index = (90 * 320 + 160) * 3;
            println!(
                "Center before {} after {} reference {}",
                frame.2[index], p.2[index], frame.2[0]
            );
            assert!(p.2[index].abs_diff(frame.2[0]) < 6);
            assert_eq!(p.2[(90 * 320 + 100) * 3], frame.2[(90 * 320 + 100) * 3]);
            let Event::Saved(path) = export(None, m.clone(), f, tx, stop).unwrap() else {
                panic!()
            };
            let Event::Loaded(out, _) = load(path).unwrap() else {
                panic!()
            };
            assert!((out.duration - m.duration).abs() < 0.1);
            continue;
        }
        for fill in [false, true] {
            let f = Fix {
                motion: Default::default(),
                rgb: None,
                mask: None,
                area: [0.25, 0.25, 0.75, 0.75],
                opacity: 25,
                white: true,
                fill,
            };
            let (tx, rx) = sync_channel(4);
            let stop = Arc::new(AtomicBool::new(false));
            preview(
                m.clone(),
                Some(f.clone().into()),
                0.,
                false,
                1.0,
                tx.clone(),
                stop.clone(),
            )
            .unwrap();
            let Event::Frame(p, _) = rx.recv().unwrap() else {
                panic!()
            };
            assert_eq!((p.0, p.1), (frame.0, frame.1));
            let Event::Saved(path) = export(None, m.clone(), f, tx, stop).unwrap() else {
                panic!()
            };
            let Event::Loaded(out, z) = load(path.clone()).unwrap() else {
                panic!()
            };
            assert_eq!((out.w, out.h), (m.w, m.h));
            if m.still && !fill {
                assert_eq!(p.2, z.2);
                assert_eq!(&p.2[..3], &frame.2[..3]);
                let idx = ((m.h / 2 * m.w + m.w / 2) * 3) as usize;
                assert!(p.2[idx].abs_diff(frame.2[0]) <= 2);
            }
            println!("{} ok", path.display());
        }
    }
}

fn check_regions(m: &Media, src: &Frame) {
    use selection::Region;
    let brush = Region::draw(&[[95., 60.], [115., 80.]], 5, 320, 180).unwrap();
    let poly = Region::draw(&[[180., 50.], [235., 50.], [235., 120.]], 0, 320, 180).unwrap();
    let box1 = Region {
        motion: Default::default(),
        treatment: None,
        bounds: [120, 90, 36, 25],
        pixels: None,
    };
    let box2 = Region {
        motion: Default::default(),
        treatment: None,
        bounds: [134, 93, 30, 26],
        pixels: None,
    };
    let Event::Saved(path) = save_selection(m, &[brush.clone(), poly.clone()]).unwrap() else {
        panic!()
    };
    let Event::Imported(r) = read_selection(m, path).unwrap() else {
        panic!()
    };
    let b = r.bitmap();
    let [x, y, _, _] = r.bounds;
    assert_eq!(b.data[((65 - y) * b.w + 100 - x) as usize], 255);
    assert_eq!(b.data[((80 - y) * b.w + 95 - x) as usize], 0);
    assert_eq!(b.data[((60 - y) * b.w + 220 - x) as usize], 255);
    let larger = brush.morph(true, m.w, m.h).unwrap();
    assert_eq!(larger.bounds[2], brush.bounds[2] + 2);
    assert_eq!(larger.morph(false, m.w, m.h).unwrap().bounds, brush.bounds);
    println!("mask exchange and morphology OK");
    let mut white = box1.clone();
    let mut black = box2.clone();
    black.bounds = [190, 90, 30, 20];
    let style = selection::Treatment {
        ai: false,
        rgb: None,
        white: true,
        fill: false,
        opacity: 25,
        feather: 0,
    };
    white.treatment = Some(style);
    black.treatment = Some(selection::Treatment {
        white: false,
        opacity: 15,
        ..style
    });
    let mut plan = Plan {
        regions: vec![white, black],
        base: Fix {
            motion: Default::default(),
            rgb: None,
            area: [0.; 4],
            mask: None,
            white: true,
            opacity: 25,
            fill: false,
        },
        compare: false,
        feather: 0,
    };
    let (tx, rx) = sync_channel(4);
    preview(
        m.clone(),
        Some(plan.clone()),
        0.,
        false,
        1.,
        tx.clone(),
        Default::default(),
    )
    .unwrap();
    let Event::Frame(out, _) = rx.recv().unwrap() else {
        panic!()
    };
    assert!(out.2[(95 * 320 + 125) * 3] < src.2[(95 * 320 + 125) * 3]);
    assert!(out.2[(95 * 320 + 195) * 3] > src.2[(95 * 320 + 195) * 3]);
    let Event::Saved(path) = export(
        None,
        m.clone(),
        plan.clone(),
        tx.clone(),
        Default::default(),
    )
    .unwrap() else {
        panic!()
    };
    let Event::Loaded(_, z) = load(path).unwrap() else {
        panic!()
    };
    assert_eq!(out.2, z.2);
    plan.regions[1].bounds = box2.bounds;
    assert!(
        preview(m.clone(), Some(plan), 0., false, 1., tx, Default::default())
            .unwrap_err()
            .contains("overlap")
    );
    println!("Different region corrections and overlap guard OK");
    for fill in [false, true] {
        let plan = Plan {
            base: Fix {
                motion: Default::default(),
                rgb: None,
                area: [0., 0., 1., 1.],
                mask: None,
                white: true,
                opacity: 25,
                fill,
            },
            compare: true,
            feather: 0,
            regions: vec![brush.clone(), poly.clone(), box1.clone(), box2.clone()],
        };
        let (tx, rx) = sync_channel(8);
        let stop = Arc::new(AtomicBool::new(false));
        preview(
            m.clone(),
            Some(plan.clone()),
            0.,
            false,
            1.0,
            tx.clone(),
            stop.clone(),
        )
        .unwrap();
        let Event::Pair(a, b, _) = rx.recv().unwrap() else {
            panic!()
        };
        assert_eq!(a.2, src.2);
        let idx = |x: usize, y: usize| (320 * y + x) * 3;
        assert_eq!(&b.2[..60], &src.2[..60]);
        if !fill {
            for (x, y) in [(100, 65), (220, 60), (143, 99)] {
                assert!(
                    b.2[idx(x, y)].abs_diff(src.2[0]) <= 2,
                    "{x} {y} {}",
                    b.2[idx(x, y)]
                )
            }
            for (x, y) in [(95, 80), (185, 100), (0, 0)] {
                assert_eq!(b.2[idx(x, y)], src.2[idx(x, y)])
            }
        }
        let Event::Saved(path) = export(None, m.clone(), plan, tx, stop).unwrap() else {
            panic!()
        };
        let Event::Loaded(_, out) = load(path).unwrap() else {
            panic!()
        };
        assert_eq!(b.2, out.2);
        println!("multi-region comparison and export OK (fill={fill})");
    }
}

fn eco_check(m: &Media, src: &Frame) {
    use selection::{Region, Scene, Treatment};
    let style = Treatment {
        ai: false,
        rgb: None,
        white: true,
        fill: false,
        opacity: 25,
        feather: 0,
    };
    let region = Region {
        motion: Default::default(),
        bounds: [64, 32, 192, 116],
        pixels: None,
        treatment: Some(style),
    };
    let Event::Estimated(e) = eco::estimate(
        m,
        region.clone(),
        if m.still {
            eco::Mode::Manual
        } else {
            eco::Mode::Single
        },
        true,
        &AtomicBool::new(false),
        None,
    )
    .unwrap() else {
        panic!()
    };
    let t = e.region.treatment.unwrap();
    let rgb = t.color();
    println!(
        "Eco fit {rgb:?}, {}%, {} samples, score {}",
        t.opacity, e.samples, e.score
    );
    if m.still {
        assert!(t.opacity.abs_diff(25) <= 2)
    } else {
        for (v, target) in rgb.iter().zip([210, 65, 130]) {
            assert!(v.abs_diff(target) < 16)
        }
        assert!(t.opacity.abs_diff(35) < 6);
        let mask = e.region.pixels.as_ref().unwrap();
        let sample =
            |x: usize| mask.data[(90 - 32) * 192 + x - 64] as f32 * t.opacity as f32 / 255.;
        assert!((sample(120) - 35.).abs() < 5.);
        assert!((sample(200) - 18.).abs() < 5.);
    }
    let scene = Scene {
        regions: vec![
            e.region.clone(),
            Region {
                motion: Default::default(),
                bounds: [8, 8, 20, 10],
                pixels: None,
                treatment: Some(style),
            },
        ],
        active: 0,
    };
    let Event::Saved(path) = profile::save(m, &scene).unwrap() else {
        panic!()
    };
    let Event::Profile(restored) = profile::load(m, &path).unwrap() else {
        panic!()
    };
    assert_eq!(restored.regions.len(), 2);
    assert_eq!(restored.regions[0].treatment, Some(t));
    assert_eq!(
        restored.regions[0].pixels.as_ref().unwrap().data,
        e.region.pixels.as_ref().unwrap().data
    );
    let mut wrong = m.clone();
    wrong.w += 1;
    assert!(profile::load(&wrong, &path).is_err());
    let mut data = std::fs::read(&path).unwrap();
    data.truncate(data.len() - 1);
    std::fs::write(&path, data).unwrap();
    assert!(profile::load(m, &path).is_err());
    let plan = Plan {
        regions: vec![restored.regions[0].clone()],
        base: Fix {
            motion: Default::default(),
            area: area(region.bounds, m),
            mask: None,
            opacity: 25,
            rgb: None,
            white: true,
            fill: false,
        },
        compare: false,
        feather: 0,
    };
    let (tx, rx) = sync_channel(8);
    preview(
        m.clone(),
        Some(plan.clone()),
        0.,
        false,
        1.,
        tx.clone(),
        Default::default(),
    )
    .unwrap();
    let Event::Frame(p, _) = rx.recv().unwrap() else {
        panic!()
    };
    let mae = |frame: &Frame| {
        let mut err = 0.;
        let mut n = 0;
        for y in 60..120 {
            for x in 92..228 {
                if !m.still && !(x < 144 || x >= 176) {
                    continue;
                }
                for c in 0..3 {
                    err += frame.2[(y * 320 + x) * 3 + c].abs_diff(src.2[c]) as f64;
                    n += 1
                }
            }
        }
        err / n as f64
    };
    println!("Interior MAE {:.2} -> {:.2}", mae(src), mae(&p));
    assert!(mae(&p) < mae(src) * 0.4);
    assert_eq!(&p.2[..60], &src.2[..60]);
    let Event::Saved(dest) = export(None, m.clone(), plan, tx, Default::default()).unwrap() else {
        panic!()
    };
    if !m.still {
        let raw = |p: &std::path::Path| {
            std::process::Command::new("ffmpeg")
                .args(["-v", "error", "-i"])
                .arg(p)
                .args(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
                .output()
                .unwrap()
                .stdout
        };
        let orig = raw(&m.path);
        let exported = raw(&dest);
        let size = 320 * 180 * 3;
        assert_eq!(orig.len(), 36 * size);
        assert_eq!(orig.len(), exported.len());
        let (mut before, mut after, mut count) = (0u64, 0u64, 0u64);
        for (a, b) in orig.chunks_exact(size).zip(exported.chunks_exact(size)) {
            for y in 60..120 {
                for x in (92..144).chain(176..228) {
                    for c in 0..3 {
                        let pos = (y * 320 + x) * 3 + c;
                        before += a[pos].abs_diff(a[c]) as u64;
                        after += b[pos].abs_diff(a[c]) as u64;
                        count += 1;
                    }
                }
            }
        }
        println!(
            "36-frame interior MAE {:.3} -> {:.3}",
            before as f64 / count as f64,
            after as f64 / count as f64
        );
        assert!(after * 3 < before);
    }
    let Event::Loaded(_, z) = load(dest).unwrap() else {
        panic!()
    };
    assert!(mae(&z) < mae(src) * 0.45);
    if m.still {
        assert_eq!(p.2, z.2)
    }
}

fn motion_check(m: &Media) {
    use selection::{Region, Scene, Treatment};
    let mut r = Region {
        bounds: [36, 46, 36, 26],
        motion: Default::default(),
        pixels: None,
        treatment: Some(Treatment {
            ai: false,
            opacity: 25,
            fill: true,
            white: true,
            feather: 0,
            rgb: None,
        }),
    };
    let (tx, rx) = sync_channel(100);
    let started = std::time::Instant::now();
    let Event::Tracked(path, reason) =
        tracking::track(m.clone(), r.clone(), 0., tx.clone(), Default::default()).unwrap()
    else {
        panic!()
    };
    println!("Tracked {:?} {reason}", path);
    println!("Scan including decode {:?}", started.elapsed());
    if m.path.ends_with("long-motion.mp4") {
        assert_eq!(&**path.gaps, &[[600, 3200]]);
        assert_eq!(path.end, Some(4100));
        for n in 32..41 {
            let [x, y, _, _] = path.position(n * 100, r.bounds);
            assert!(x.abs_diff(36 + n * 4) <= 1 && y.abs_diff(46 + n * 2) <= 1);
        }
        println!("Long occlusion and cut passed");
        return;
    }
    if m.path.ends_with("extended-motion.mp4") {
        assert_eq!(&**path.gaps, &[[600, 1900]]);
        assert_eq!(path.end, Some(2600));
        r.motion = path;
        for n in 19..26 {
            let [x, y, _, _] = r.at(n as f32 / 10.);
            assert!(x.abs_diff(36 + n * 4) <= 1 && y.abs_diff(46 + n * 2) <= 1);
        }
        println!("Extended occlusion and cut passed");
        return;
    }
    if m.path.ends_with("decoy-motion.mp4") || m.path.ends_with("brief-decoy-motion.mp4") {
        assert!(path.gaps.is_empty());
        assert_eq!(path.end, Some(600));
        println!("Brief decoy rejected");
        return;
    }
    if m.path.ends_with("sprint-motion.mp4") {
        assert!(path.gaps.is_empty());
        assert_eq!(path.end, Some(1500));
        r.motion = path;
        for n in 0..15u32 {
            let [x, y, _, _] = r.at(n as f32 / 10.);
            assert!(
                x.abs_diff(36 + 16 * n.min(4) + 28 * n.saturating_sub(4)) <= 1
                    && y.abs_diff(46 + 2 * n) <= 1
            );
        }
        println!("Velocity lead, acceleration and scene boundary passed");
        return;
    }
    let crossing = m.path.ends_with("crossing-motion.mp4");
    if m.path.ends_with("missing-motion.mp4") || m.path.ends_with("doubles-motion.mp4") {
        assert_eq!(path.end, Some(600));
        assert!(path.gaps.is_empty());
        return;
    }
    if crossing {
        assert_eq!(&**path.gaps, &[[600, 900]]);
        let Event::Tracked(seek, ..) =
            tracking::track(m.clone(), r.clone(), 0.2, tx.clone(), Default::default()).unwrap()
        else {
            panic!()
        };
        assert_eq!(&**seek.gaps, &[[600, 900]]);
    }
    assert!(reason.starts_with("Scene change"));
    assert_eq!(path.end, Some(1500));
    r.motion = path;
    for n in 0..15 {
        let [x, y, _, _] = r.at(n as f32 / 10.);
        assert!(x.abs_diff(36 + n * 4) <= 1 && y.abs_diff(46 + n * 2) <= 1)
    }
    r.motion.start = 300;
    let plan = |r: Region| Plan {
        base: Fix {
            motion: Default::default(),
            area: area(r.bounds, m),
            mask: None,
            fill: true,
            white: true,
            opacity: 25,
            rgb: None,
        },
        regions: vec![r],
        feather: 0,
        compare: true,
    };
    let Event::Saved(p) = profile::save(
        m,
        &Scene {
            regions: vec![r.clone()],
            active: 0,
        },
    )
    .unwrap() else {
        panic!()
    };
    let Event::Profile(s) = profile::load(m, &p).unwrap() else {
        panic!()
    };
    assert_eq!(s.regions[0].motion, r.motion);
    if crossing {
        let mut data = std::fs::read(&p).unwrap();
        assert_eq!(&data[..4], b"PV08");
        let offset = 14 + 24 + 13 + 20;
        for (i, v) in [(offset, 33u32), (offset + 8, 599), (offset + 8, 2001)] {
            let old = data.clone();
            data[i..i + 4].copy_from_slice(&v.to_le_bytes());
            std::fs::write(&p, &data).unwrap();
            assert!(profile::load(m, &p).is_err());
            data = old;
        }
        std::fs::write(&p, data).unwrap();
    }
    let pair = |r: Region, t: f32| {
        let (tx, rx) = sync_channel(3);
        preview(
            m.clone(),
            Some(plan(r)),
            t,
            false,
            1.,
            tx,
            Default::default(),
        )
        .unwrap();
        let Event::Pair(a, b, _) = rx.recv().unwrap() else {
            panic!()
        };
        (a, b)
    };
    let center = |n: usize| ((58 + n) * 320 + (53 + n * 2)) * 3;
    let mut errors = vec![];
    for n in [0, 5, 6, 10, 12, 13, 14, 15, 16, 17, 18, 20, 28, 30, 32] {
        let (a, b) = pair(r.clone(), n as f32 / 20.);
        if (6..30).contains(&n) && !(crossing && (12..18).contains(&n)) {
            for y in 50 + n..68 + n {
                for x in 40 + 2 * n..68 + 2 * n {
                    for ch in 0..3 {
                        errors.push(b.2[(y * 320 + x) * 3 + ch].abs_diff(a.2[ch]) as f64);
                    }
                }
            }
            assert!(
                a.2[center(n)].abs_diff(b.2[center(n)]) > 30,
                "unrestored frame {n}"
            );
            assert!(b.2[center(n)].abs_diff(a.2[0]) < 6, "missed {n}")
        } else {
            assert_eq!(a.2, b.2, "outside at {n}")
        }
    }
    let mae = errors.iter().sum::<f64>() / errors.len() as f64;
    println!("Restored mark channel MAE {mae:.3}");
    assert!(mae < 6.);
    // More than two keys exercises the piecewise expression.
    r.motion.put([800, 68, 62]);
    let Event::Saved(dest) = export(
        Some((0.2, 1.8)),
        m.clone(),
        plan(r.clone()),
        tx.clone(),
        Default::default(),
    )
    .unwrap() else {
        panic!()
    };
    let raw = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(&dest)
        .args(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
        .output()
        .unwrap()
        .stdout;
    let size = 320 * 180 * 3;
    assert_eq!(raw.len(), 32 * size);
    for (i, f) in raw.chunks_exact(size).enumerate() {
        let n = i + 4;
        let d = f[center(n)].abs_diff(f[0]);
        if crossing && (12..18).contains(&n) {
            assert!(d > 85, "foreground lost at {n}");
        } else if n < 6 {
            assert!(d > 30)
        } else {
            assert!(d < 8, "export frame {n}: {d}")
        }
    }
    println!("Motion interpolation, timing, profile and clip export OK");
    if crossing {
        return;
    }
    r.treatment.as_mut().unwrap().fill = false;
    r.motion.temporal = true;
    let (a, b) = pair(r.clone(), 0.8);
    assert!(a.2[center(16)].abs_diff(b.2[center(16)]) > 20);
    let Event::Saved(_) = export(
        None,
        m.clone(),
        plan(r.clone()),
        tx.clone(),
        Default::default(),
    )
    .unwrap() else {
        panic!()
    };
    r.motion.temporal = false;
    r.pixels = Some(Arc::new(r.bitmap()));
    let (a, b) = pair(r.clone(), 0.8);
    assert!(a.2[center(16)].abs_diff(b.2[center(16)]) > 20);
    r.treatment.as_mut().unwrap().fill = true;
    let (a, b) = pair(r.clone(), 0.8);
    assert!(a.2[center(16)].abs_diff(b.2[center(16)]) > 30);
    r.motion.temporal = true;
    r.treatment.as_mut().unwrap().feather = 2;
    let (a, b) = pair(r.clone(), 0.8);
    assert!(a.2[center(16)].abs_diff(b.2[center(16)]) > 30);
    assert_eq!(a.2[0], b.2[0]);
    r.motion.temporal = false;
    r.motion.keys = Default::default();
    for i in 0..512 {
        assert!(r.motion.put([i * 2, 36 + i % 10, 46 + i % 3]));
    }
    let _ = pair(r, 0.8);
    drop(rx);
    println!("Temporal and masked moving crops OK");
}
fn flicker_check(m: &Media) {
    use selection::{Region, Treatment};
    let mut results = vec![];
    for temporal in [false, true] {
        let r = Region {
            bounds: [80, 40, 160, 100],
            motion: selection::Motion {
                temporal,
                ..Default::default()
            },
            pixels: None,
            treatment: Some(Treatment {
                ai: false,
                opacity: 25,
                white: true,
                fill: false,
                rgb: None,
                feather: 0,
            }),
        };
        let plan = Plan {
            regions: vec![r.clone()],
            base: Fix {
                motion: Default::default(),
                area: area(r.bounds, m),
                mask: None,
                opacity: 25,
                white: true,
                rgb: None,
                fill: false,
            },
            feather: 0,
            compare: false,
        };
        let (tx, _) = sync_channel(4);
        let Event::Saved(p) = export(None, m.clone(), plan, tx, Default::default()).unwrap() else {
            panic!()
        };
        let raw = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(p)
            .args(["-pix_fmt", "gray", "-f", "rawvideo", "-"])
            .output()
            .unwrap()
            .stdout;
        let levels: Vec<_> = raw
            .chunks_exact(320 * 180)
            .map(|frame| frame[90 * 320 + 160])
            .collect();
        assert_eq!(levels.len(), 30);
        let change = levels[3..27]
            .windows(2)
            .map(|a| a[0].abs_diff(a[1]) as u32)
            .sum::<u32>() as f32
            / 23.;
        results.push(change);
    }
    println!("Mean absolute frame-to-frame center change: {results:?}");
    assert!(results[0] > 1. && results[1] < results[0] * 0.8);
}
fn export_checks(m: &Media) {
    use std::sync::atomic::Ordering;
    use std::time::Duration;
    let base = Fix {
        motion: Default::default(),
        rgb: None,
        mask: None,
        area: [0.25, 0.25, 0.75, 0.75],
        opacity: 25,
        white: true,
        fill: false,
    };
    let folder = m.path.parent().unwrap().join("saved clips");
    std::fs::create_dir(&folder).unwrap();
    let opts = Options {
        folder: folder.display().to_string(),
        name: "manual.mp4".into(),
        long: 160,
        fps: 30,
        audio: 1,
        metadata: false,
        ..Default::default()
    };
    let run = |opt: Options| {
        let (tx, _rx) = sync_channel(32);
        encode(
            None,
            m.clone(),
            base.clone().into(),
            opt,
            tx,
            Default::default(),
            Default::default(),
        )
    };
    for name in ["../escape", "NUL", "a:b", "CON.mp4"] {
        assert!(run(Options {
            name: name.into(),
            ..opts.clone()
        })
        .is_err())
    }
    for i in 0..2 {
        let m = m.clone();
        let plan = base.clone().into();
        let mut o = opts.clone();
        o.name = format!("pause{i}");
        let (tx, rx) = sync_channel(32);
        let pause = Arc::new(AtomicBool::new(true));
        let stop = Arc::new(AtomicBool::new(false));
        let p = pause.clone();
        let s = stop.clone();
        let job = std::thread::spawn(move || encode(None, m, plan, o, tx, s, p));
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(4)),
            Ok(Event::Paused(true))
        ));
        std::thread::sleep(Duration::from_millis(140));
        assert!(!job.is_finished());
        if i == 0 {
            stop.store(true, Ordering::Relaxed)
        } else {
            pause.store(false, Ordering::Relaxed)
        }
        let saved = job.join().unwrap();
        assert_eq!(saved.is_ok(), i == 1);
        assert_eq!(folder.join(format!("pause{i}.mp4")).exists(), i == 1);
    }
    let Event::Saved(dest) = run(opts.clone()).unwrap() else {
        panic!()
    };
    let data = std::fs::read(&dest).unwrap();
    assert!(run(opts.clone()).is_err());
    assert_eq!(std::fs::read(dest).unwrap(), data);
    for codec in [1, 2] {
        run(Options {
            codec,
            name: format!("mode{codec}"),
            audio: 2,
            metadata: true,
            bitrate: if codec == 1 { Some(600) } else { None },
            ..opts.clone()
        })
        .unwrap();
    }
    assert!(!folder
        .read_dir()
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with(".pixelvoid")));
    println!("Custom path, duplicate refusal, pause, resume, cancel and three CPU encoders OK");
}

fn plate_check(m: &Media) {
    use selection::{Region, Scene, Treatment};
    let mut r = Region {
        bounds: [36, 46, 36, 26],
        pixels: None,
        treatment: Some(Treatment {
            fill: true,
            white: true,
            opacity: 25,
            feather: 2,
            rgb: None,
            ai: false,
        }),
        motion: selection::Motion {
            reference: Some(50),
            start: 300,
            end: Some(1500),
            ..Default::default()
        },
    };
    r.motion.put([0, 36, 46]);
    r.motion.put([1500, 96, 76]);
    let plan = |r: Region| Plan {
        base: Fix {
            motion: Default::default(),
            area: area(r.bounds, m),
            mask: None,
            fill: true,
            white: true,
            opacity: 25,
            rgb: None,
        },
        regions: vec![r],
        feather: 0,
        compare: true,
    };
    let Event::Saved(p) = profile::save(
        m,
        &Scene {
            regions: vec![r.clone()],
            active: 0,
        },
    )
    .unwrap() else {
        panic!()
    };
    let Event::Profile(s) = profile::load(m, &p).unwrap() else {
        panic!()
    };
    assert_eq!(s.regions[0].motion, r.motion);
    let mut short = m.clone();
    short.duration = 0.04;
    assert!(profile::load(&short, &p).is_err());
    let (tx, rx) = sync_channel(100);
    let center = |n: usize| ((58 + n) * 320 + 53 + 2 * n) * 3;
    let mut expected = vec![];
    for n in [0, 5, 6, 12, 24, 30, 33] {
        preview(
            m.clone(),
            Some(plan(r.clone())),
            n as f32 / 20.,
            false,
            1.,
            tx.clone(),
            Default::default(),
        )
        .unwrap();
        let Event::Pair(a, b, _) = rx.recv().unwrap() else {
            panic!()
        };
        if n == 0 {
            expected = a.2.to_vec();
        }
        if (6..30).contains(&n) {
            assert!(a.2[center(n)] > 200);
            assert!(
                b.2[center(n)].abs_diff(expected[center(n)]) < 5,
                "preview {n}"
            );
            assert_eq!(a.2[0], b.2[0]);
        } else {
            assert_eq!(a.2, b.2)
        }
    }
    r.treatment.as_mut().unwrap().feather = 0;
    let Event::Saved(dest) =
        export(Some((0.2, 1.8)), m.clone(), plan(r), tx, Default::default()).unwrap()
    else {
        panic!()
    };
    let raw = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(dest)
        .args(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
        .output()
        .unwrap()
        .stdout;
    let size = 320 * 180 * 3;
    assert_eq!(raw.len(), 32 * size);
    for (i, f) in raw.chunks_exact(size).enumerate() {
        let n = i + 4;
        if (6..30).contains(&n) {
            assert!(
                f[center(n)].abs_diff(expected[center(n)]) < 12,
                "frame {n}: {} vs {}",
                f[center(n)],
                expected[center(n)]
            )
        } else if n >= 30 {
            assert!(f[center(n)] > 150)
        } else {
            assert!(f[center(n)] > 200)
        }
    }
    println!("Clean frame, feather, timed moving crop, clip, scene cut and PV04 passed");
}

fn pan_check(m: &Media) {
    use selection::{Region, Scene, Treatment};
    let reverse = m.path.ends_with("out.mp4");
    let slant = m.path.ends_with("slant.mp4");
    let tilt = slant || m.path.ends_with("tilt.mp4");
    let zoom = m.path.ends_with("zoom.mp4") || reverse || tilt;
    let mut r = Region {
        bounds: [90, 65, 40, 30],
        pixels: None,
        treatment: Some(Treatment {
            fill: true,
            white: true,
            opacity: 25,
            feather: 2,
            rgb: None,
            ai: false,
        }),
        motion: selection::Motion {
            reference: Some(0),
            start: 200,
            ..Default::default()
        },
    };
    r.motion.put([0, 90, 65]);
    r.motion.put([1500, 120, 80]);
    let (tx, _rx) = sync_channel(100);
    let Event::End = tracking::align(
        m.clone(),
        r.clone(),
        tx.clone(),
        Arc::new(AtomicBool::new(true)),
        tracking::Alignment::Translation,
    )
    .unwrap() else {
        panic!()
    };
    let Event::Tracked(path, reason) = tracking::align(
        m.clone(),
        r.clone(),
        tx.clone(),
        Default::default(),
        if tilt {
            tracking::Alignment::Perspective
        } else if zoom {
            tracking::Alignment::Similarity
        } else {
            tracking::Alignment::Translation
        },
    )
    .unwrap() else {
        panic!()
    };
    println!("Pan {path:?} {reason}");
    assert_eq!(path.end, Some(1500));
    assert_eq!(path.keys, r.motion.keys);
    if tilt {
        let k = path.perspective.last().unwrap();
        assert!(
            k[1].abs_diff(if slant { 88800 } else { 111200 }) < 1200
                && k[2].abs_diff(if slant { 106300 } else { 93700 }) < 1200,
            "{k:?}"
        );
    } else if zoom {
        let last = path.warp.last().unwrap();
        let (a, b) = if reverse {
            (111200, 87400)
        } else {
            (88800, 112600)
        };
        assert!(last[1].abs_diff(a) < 500 && last[2].abs_diff(b) < 500);
    }
    r.motion = path;
    let Event::Saved(p) = profile::save(
        m,
        &Scene {
            regions: vec![r.clone()],
            active: 0,
        },
    )
    .unwrap() else {
        panic!()
    };
    let Event::Profile(s) = profile::load(m, &p).unwrap() else {
        panic!()
    };
    assert_eq!(s.regions[0].motion, r.motion);
    if zoom {
        let mut bytes = std::fs::read(&p).unwrap();
        assert_eq!(&bytes[..4], if tilt { b"PV07" } else { b"PV06" });
        let len = bytes.len();
        // Last matrix coefficient immediately precedes two zero bitmap dimensions.
        bytes[len - 12..len - 8].fill(255);
        std::fs::write(&p, bytes).unwrap();
        assert!(profile::load(m, &p).is_err());
    }
    let plan = Plan {
        base: Fix {
            motion: Default::default(),
            area: area(r.bounds, m),
            mask: None,
            fill: true,
            white: true,
            opacity: 25,
            rgb: None,
        },
        regions: s.regions,
        feather: 0,
        compare: true,
    };
    let preview_at = |at| {
        let (tx, rx) = sync_channel(3);
        preview(
            m.clone(),
            Some(plan.clone()),
            at,
            false,
            1.,
            tx,
            Default::default(),
        )
        .unwrap();
        let Event::Pair(a, b, _) = rx.recv().unwrap() else {
            panic!()
        };
        (a, b)
    };
    let reference = preview_at(0.).0;
    let truth = if zoom {
        std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(m.path.with_file_name(if slant {
                "opposite.mp4"
            } else if tilt {
                "planar.mp4"
            } else if reverse {
                "reverse.mp4"
            } else {
                "truth.mp4"
            }))
            .args(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
            .output()
            .unwrap()
            .stdout
    } else {
        vec![]
    };
    let check = |frame: &[u8], n: usize| {
        let mut err = 0;
        for j in 72 + n..88 + n {
            for i in 98 + n * 2..122 + n * 2 {
                err += frame[(j * 320 + i) * 3].abs_diff(if zoom {
                    truth[(n * 320 * 180 + j * 320 + i) * 3]
                } else {
                    reference.2[((j - n) * 320 + i + 2 * n) * 3]
                }) as u32;
            }
        }
        if zoom {
            println!(
                "{} {n} MAE {:.3}",
                if tilt { "perspective" } else { "zoom" },
                err as f32 / 384.
            );
        }
        assert!(
            err < 24 * 16 * if zoom { 4 } else { 6 },
            "pan frame {n} total error {err}"
        );
    };
    for n in [2, 6, 10, 14, 16] {
        let (a, b) = preview_at(n as f32 / 10.);
        if n >= 15 {
            assert_eq!(a.2, b.2)
        } else {
            check(&b.2, n);
            assert_eq!(a.2[0], b.2[0])
        }
    }
    let Event::Saved(dest) =
        export(Some((0.3, 1.8)), m.clone(), plan, tx, Default::default()).unwrap()
    else {
        panic!()
    };
    let raw = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(dest)
        .args(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
        .output()
        .unwrap()
        .stdout;
    assert_eq!(raw.len(), 15 * 320 * 180 * 3);
    for (i, f) in raw.chunks_exact(320 * 180 * 3).enumerate() {
        if i < 12 {
            check(f, i + 3)
        } else {
            assert!(f[320 * 80 * 3 + 110 * 3] > 210)
        }
    }
    println!(
        "{} alignment, independent moving object, profile, cut and trimmed export passed",
        if tilt {
            "Perspective"
        } else if zoom {
            "Zoom/roll"
        } else {
            "Pan"
        }
    );
}

fn pair_check(m: &Media) {
    use selection::{Region, Scene, Treatment};
    let outline = m.path.ends_with("outline.mp4");
    let mut r = Region {
        bounds: [64, 32, 192, 116],
        motion: Default::default(),
        pixels: None,
        treatment: Some(Treatment {
            white: true,
            fill: false,
            feather: 0,
            opacity: 25,
            rgb: None,
            ai: false,
        }),
    };
    let mut mask = r.bitmap();
    for y in 78..86 {
        for x in 117..125 {
            mask.data[(y - 32) * 192 + x - 64] = 0;
        }
    }
    r.pixels = Some(Arc::new(mask));
    assert!(matches!(
        eco::estimate(
            m,
            r.clone(),
            eco::Mode::Pair,
            true,
            &AtomicBool::new(true),
            None
        ),
        Ok(Event::End)
    ));
    let Event::Estimated(e) = eco::estimate(
        m,
        r.clone(),
        eco::Mode::Pair,
        true,
        &AtomicBool::new(false),
        None,
    )
    .unwrap() else {
        panic!()
    };
    let scene = Scene {
        regions: vec![e.region, e.second.unwrap()],
        active: 0,
    };
    let layers = &scene.regions;
    for layer in layers {
        let t = layer.treatment.unwrap();
        println!("Ink {:?}, {}%", t.color(), t.opacity);
    }
    for (x, target, opacity) in if outline {
        [(92, [0, 0, 0], 30), (185, [255, 255, 255], 40)]
    } else {
        [(120, [210, 65, 130], 35), (200, [24, 200, 160], 25)]
    } {
        let layer = layers
            .iter()
            .find(|l| l.pixels.as_ref().unwrap().data[(90 - 32) * 192 + x - 64] > 100)
            .unwrap();
        let t = layer.treatment.unwrap();
        assert!(t.opacity.abs_diff(opacity) < 6);
        assert!(t
            .color()
            .into_iter()
            .zip(target)
            .all(|(a, b)| a.abs_diff(b) < 20));
    }
    for i in 0..192 * 116 {
        let a = layers[0].pixels.as_ref().unwrap().data[i];
        let b = layers[1].pixels.as_ref().unwrap().data[i];
        assert!(a == 0 || b == 0);
        if r.pixels.as_ref().unwrap().data[i] == 0 {
            assert_eq!(a | b, 0);
        }
    }
    let Event::Saved(path) = profile::save(m, &scene).unwrap() else {
        panic!()
    };
    let Event::Profile(loaded) = profile::load(m, &path).unwrap() else {
        panic!()
    };
    assert_eq!(loaded.regions.len(), 2);
    for (a, b) in loaded.regions.iter().zip(&scene.regions) {
        assert_eq!(a.treatment, b.treatment);
        assert_eq!(a.bounds, b.bounds);
        assert_eq!(a.bitmap().data, b.bitmap().data);
    }
    let plan = Plan {
        regions: loaded.regions,
        base: Fix {
            area: area(r.bounds, m),
            motion: Default::default(),
            mask: None,
            fill: false,
            white: true,
            opacity: 25,
            rgb: None,
        },
        compare: true,
        feather: 0,
    };
    let (tx, rx) = sync_channel(64);
    preview(
        m.clone(),
        Some(plan.clone()),
        1.,
        false,
        1.,
        tx.clone(),
        Default::default(),
    )
    .unwrap();
    let Event::Pair(a, b, _) = rx.recv().unwrap() else {
        panic!()
    };
    for y in 0..180 {
        for x in 0..320 {
            if !(64..256).contains(&x)
                || !(32..148).contains(&y)
                || ((117..125).contains(&x) && (78..86).contains(&y))
            {
                let i = (y * 320 + x) * 3;
                assert_eq!(a.2[i..i + 3], b.2[i..i + 3]);
            }
        }
    }
    // Two static colours share a box. Their disjoint masks can fade independently.
    let mut paired = plan.clone();
    for layer in &mut paired.regions {
        layer.motion.set_level(0, 0);
        layer.motion.set_level(1000, 100);
    }
    for time in [0., 1.] {
        preview(
            m.clone(),
            Some(paired.clone()),
            time,
            false,
            1.,
            tx.clone(),
            Default::default(),
        )
        .unwrap();
        let Event::Pair(raw, corrected, _) = rx.recv().unwrap() else {
            panic!()
        };
        if time == 0. {
            assert!(raw.2 == corrected.2)
        } else {
            assert!(b.2 == corrected.2)
        }
    }
    paired.regions[1] = paired.regions[0].clone();
    assert!(preview(
        m.clone(),
        Some(paired),
        0.,
        false,
        1.,
        tx.clone(),
        Default::default()
    )
    .is_err());
    let Event::Saved(dest) = export(None, m.clone(), plan, tx, Default::default()).unwrap() else {
        panic!()
    };
    let decode = |path: &std::path::Path| {
        ff().args(["-v", "error", "-i"])
            .arg(path)
            .args(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
            .output()
            .unwrap()
            .stdout
    };
    let original = decode(&m.path);
    let result = decode(&dest);
    let size = 320 * 180 * 3;
    assert_eq!(original.len(), 36 * size);
    assert_eq!(original.len(), result.len());
    for (left, right) in if outline {
        [(90, 96), (135, 215)]
    } else {
        [(92, 144), (176, 228)]
    } {
        let (mut before, mut after, mut n) = (0u64, 0u64, 0u64);
        for (src, out) in original.chunks_exact(size).zip(result.chunks_exact(size)) {
            for y in 68..110 {
                for x in left..right {
                    if (115..127).contains(&x) && (76..88).contains(&y) {
                        continue;
                    }
                    for c in 0..3 {
                        let i = (y * 320 + x) * 3 + c;
                        before += src[i].abs_diff(src[c]) as u64;
                        after += out[i].abs_diff(src[c]) as u64;
                        n += 1;
                    }
                }
            }
        }
        println!(
            "36-frame channel MAE {:.3} -> {:.3}",
            before as f64 / n as f64,
            after as f64 / n as f64
        );
        assert!(after * 3 < before);
    }
}

fn fade_check(m: &Media) {
    use selection::{Motion, Region, Scene, Treatment};
    let mut path = Motion::default();
    for (t, v) in [(200, 0), (700, 100), (1200, 100), (1700, 0)] {
        assert!(path.set_level(t, v));
    }
    path.put([0, 40, 50]);
    path.put([1950, 118, 50]);
    assert!(path.protect(900, 1000));
    let mut r = Region {
        bounds: [40, 50, 60, 60],
        motion: path,
        pixels: None,
        treatment: Some(Treatment {
            fill: false,
            ai: false,
            white: true,
            opacity: 40,
            feather: 0,
            rgb: None,
        }),
    };
    let mut mask = r.bitmap();
    mask.data[20 * 60..30 * 60].fill(0);
    mask.data[40 * 60..].fill(128);
    r.pixels = Some(Arc::new(mask));
    let stop = AtomicBool::new(false);
    assert!(
        fade::scan(m, &r, &stop, None).is_err(),
        "manual keys must survive"
    );
    let expected = r.motion.clone();
    r.motion.levels = Default::default();
    assert!(matches!(
        fade::scan(m, &r, &AtomicBool::new(true), None),
        Ok(Event::End)
    ));
    let mut weak = r.clone();
    weak.treatment.as_mut().unwrap().opacity = 5;
    assert!(fade::scan(m, &weak, &stop, None).is_err());
    for (start, end) in [(200, 1800), (0, 2000)] {
        let mut scan = r.clone();
        scan.motion.start = start;
        scan.motion.end = Some(end);
        let Event::Fades(keys) = fade::scan(m, &scan, &stop, None).unwrap() else {
            panic!()
        };
        println!("Detected {keys:?} over {start}..{end} ms");
        assert!(keys.len() <= 9);
        assert!(keys.iter().all(|k| scan.motion.active(k[0])));
        scan.motion.levels = Arc::new(keys);
        for t in (start..end).step_by(50) {
            assert!(
                scan.motion.level(t).abs_diff(expected.level(t)) <= 3,
                "level at {t}"
            );
        }
        if start == 0 {
            r.motion.levels = scan.motion.levels;
        }
    }
    let Event::Saved(file) = profile::save(
        m,
        &Scene {
            regions: vec![r.clone()],
            active: 0,
        },
    )
    .unwrap() else {
        panic!()
    };
    let Event::Profile(loaded) = profile::load(m, &file).unwrap() else {
        panic!()
    };
    assert_eq!(loaded.regions[0].motion, r.motion);
    let data = std::fs::read(&file).unwrap();
    assert_eq!(&data[..4], b"PV09");
    let offset = 14 + 24 + 13 + 20 + 4 + 8;
    for (idx, value) in [
        (offset, 129u32),
        (offset + 4, 2010),
        (offset + 9, r.motion.levels[0][0]),
        (offset + 8, 101),
    ] {
        let mut bad = data.clone();
        bad[idx..idx + 4].copy_from_slice(&value.to_le_bytes());
        std::fs::write(&file, bad).unwrap();
        assert!(profile::load(m, &file).is_err());
    }
    let mut plan = Plan {
        base: Fix {
            area: area(r.bounds, m),
            motion: Default::default(),
            rgb: None,
            white: true,
            fill: false,
            mask: None,
            opacity: 40,
        },
        regions: loaded.regions,
        compare: true,
        feather: 0,
    };
    let check = |plan: &Plan, n: usize| {
        let (tx, rx) = sync_channel(2);
        preview(
            m.clone(),
            Some(plan.clone()),
            n as f32 / 20.,
            false,
            1.,
            tx,
            Default::default(),
        )
        .unwrap();
        let Event::Pair(a, b, _) = rx.recv().unwrap() else {
            panic!()
        };
        if n <= 4 || n >= 34 || (18..20).contains(&n) {
            assert_eq!(&a.2[..], &b.2[..], "should skip {n}");
            return;
        }
        let x = 60 + 2 * n;
        let pos = |y: usize| (320 * y + x) * 3;
        assert!(
            b.2[pos(60)].abs_diff(a.2[0]) <= 4,
            "frame {n} {} -> {}, expected {}",
            a.2[pos(60)],
            b.2[pos(60)],
            a.2[0]
        );
        if plan.regions[0].pixels.is_some() {
            assert_eq!(b.2[pos(75)], a.2[pos(75)]);
            assert!(
                b.2[pos(96)].abs_diff(a.2[0]) <= 4,
                "half-mask {n}: {}",
                b.2[pos(96)]
            );
        }
    };
    for n in [0, 4, 5, 9, 14, 18, 19, 20, 29, 34, 39] {
        check(&plan, n)
    }
    let (tx, _rx) = sync_channel(80);
    let Event::Saved(dest) = export(
        Some((0.3, 1.9)),
        m.clone(),
        plan.clone(),
        tx,
        Default::default(),
    )
    .unwrap() else {
        panic!()
    };
    let out = ff()
        .args(["-v", "error", "-i"])
        .arg(dest)
        .args(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let size = 320 * 180 * 3;
    assert_eq!(out.stdout.len(), 32 * size);
    let mut error = 0u64;
    for (i, frame) in out.stdout.chunks_exact(size).enumerate() {
        let n = i + 6;
        for y in [60, 75, 96] {
            let d = frame[(320 * y + 60 + 2 * n) * 3].abs_diff(frame[0]);
            if (18..20).contains(&n) && y != 75 {
                assert!(d > 30)
            } else {
                assert!(d < 7, "trim {n} y={y}, error {d}");
                error += d as u64;
            }
        }
    }
    println!(
        "Fades: trimmed sample MAE {:.3} across 92 protected and restored points",
        error as f64 / 92.
    );
    plan.regions[0].pixels = None;
    for n in [4, 8, 15, 28, 36] {
        check(&plan, n)
    }
}

fn switch_check(m: &Media) {
    use selection::{Region, Scene, Treatment};
    let mixed = m.path.ends_with("mixed.mp4");
    let mut r = Region {
        bounds: [40, 50, 60, 60],
        pixels: None,
        motion: Default::default(),
        treatment: Some(Treatment {
            fill: false,
            white: true,
            opacity: 40,
            rgb: None,
            feather: 0,
            ai: false,
        }),
    };
    r.motion.put([0, 40, 50]);
    r.motion.put([1960, 138, 50]);
    r.motion.protect(400, 480);
    let stop = AtomicBool::new(false);
    assert!(matches!(
        fade::switches(m, &r, &AtomicBool::new(true), None),
        Ok(Event::End)
    ));
    for (start, end) in [(120, 1800), (0, 2000)] {
        let mut part = r.clone();
        part.motion.start = start;
        part.motion.end = Some(end);
        let gaps = if mixed {
            assert!(matches!(
                fade::mixed(m, &part, &AtomicBool::new(true), None),
                Ok(Event::End)
            ));
            let Event::Mixed(gaps, keys) = fade::mixed(m, &part, &stop, None).unwrap() else {
                panic!()
            };
            println!("Mixed keys {keys:?}");
            part.motion.levels = Arc::new(keys);
            for n in (7..=18u32)
                .chain(21..=38)
                .filter(|n| ![10, 11, 14, 24, 36].contains(n))
            {
                let expected = if n <= 18 {
                    ((n - 6) * 100 / 6).min(100)
                } else {
                    ((39 - n) * 100 / 8).min(100)
                };
                assert!(
                    part.motion.level(n * 40).abs_diff(expected) <= 4,
                    "level at {n}"
                );
            }
            if start == 0 {
                r.motion.levels = part.motion.levels;
            }
            gaps
        } else {
            let Event::Hidden(gaps) = fade::switches(m, &part, &stop, None).unwrap() else {
                panic!()
            };
            gaps
        };
        println!("On/off scan {start}..{end} ms: {gaps:?}");
        assert_eq!(
            gaps.as_slice(),
            &[[start, 280], [400, 480], [760, 840], [1560, end]]
        );
        if start == 0 {
            r.motion.gaps = gaps;
        }
    }
    let Event::Saved(path) = profile::save(
        m,
        &Scene {
            regions: vec![r.clone()],
            active: 0,
        },
    )
    .unwrap() else {
        panic!()
    };
    let Event::Profile(loaded) = profile::load(m, &path).unwrap() else {
        panic!()
    };
    assert_eq!(loaded.regions[0].motion, r.motion);
    let plan = Plan {
        regions: loaded.regions,
        base: Fix {
            motion: Default::default(),
            area: area(r.bounds, m),
            rgb: None,
            fill: false,
            white: true,
            opacity: 40,
            mask: None,
        },
        compare: true,
        feather: 0,
    };
    for n in [6, 7, 10, 11, 12, 18, 19, 20, 21, 38, 39] {
        let (tx, rx) = sync_channel(2);
        preview(
            m.clone(),
            Some(plan.clone()),
            n as f32 / 25.,
            false,
            1.,
            tx,
            Default::default(),
        )
        .unwrap();
        let Event::Pair(a, b, _) = rx.recv().unwrap() else {
            panic!()
        };
        if matches!(n, 7 | 12 | 18 | 21 | 38) {
            assert!(
                b.2[(80 * 320 + 60 + 2 * n) * 3].abs_diff(a.2[0]) < 4,
                "frame {n}"
            )
        } else {
            assert!(a.2 == b.2, "protected frame {n}")
        }
    }
    let (review, events) = sync_channel(48);
    preview(
        m.clone(),
        Some(plan.clone()),
        0.,
        true,
        2.,
        review,
        Default::default(),
    )
    .unwrap();
    let mut count = 0;
    for event in events {
        let Event::Pair(src, out, at) = event else {
            panic!()
        };
        if src.2.iter().all(|&c| c == src.2[0]) {
            assert!(
                src.2 == out.2,
                "repaired an absent mark at review time {at}"
            );
            count += 1;
        }
    }
    assert!(count >= 10);
    println!("Protected {count} hidden review frames");
    let (tx, _rx) = sync_channel(100);
    let Event::Saved(dest) =
        export(Some((0.12, 1.8)), m.clone(), plan, tx, Default::default()).unwrap()
    else {
        panic!()
    };
    let raw = ff()
        .args(["-v", "error", "-i"])
        .arg(dest)
        .args([
            "-fps_mode",
            "passthrough",
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
            "-",
        ])
        .output()
        .unwrap();
    let frame_size = 320 * 180 * 3;
    assert_eq!(raw.stdout.len(), 38 * frame_size);
    for (n, frame) in (3..45)
        .filter(|n| ![5, 14, 24, 36].contains(n))
        .zip(raw.stdout.chunks_exact(frame_size))
    {
        let d = frame[(80 * 320 + 60 + 2 * n) * 3].abs_diff(frame[0]);
        if n == 10 || n == 11 {
            assert!(d > if mixed { 35 } else { 60 })
        } else {
            assert!(d < 7, "trim frame {n}: {d}")
        }
    }
    println!("On/off profile, protected pixels and 38-frame trimmed VFR output passed");
}

// A 30 Hz source with alternating bright and dark backgrounds identifies
// which source frames were selected at each playback rate.
fn boundary_review(m: &Media) {
    let mut r = selection::Region {
        bounds: [40, 50, 60, 60],
        pixels: None,
        motion: Default::default(),
        treatment: Some(selection::Treatment {
            fill: false,
            ai: false,
            white: true,
            opacity: 40,
            feather: 0,
            rgb: None,
        }),
    };
    for n in 0..30 {
        assert!(r
            .motion
            .set_level((n * 1000 + 15) / 30, if n % 2 == 0 { 0 } else { 100 }));
    }
    let plan = Plan {
        regions: vec![r.clone()],
        base: Fix {
            area: area(r.bounds, m),
            motion: Default::default(),
            mask: None,
            fill: false,
            opacity: 40,
            white: true,
            rgb: None,
        },
        compare: true,
        feather: 0,
    };
    for fps in [15, 24, 30] {
        for speed in [0.5, 1., 1.5, 2.] {
            let (tx, rx) = sync_channel(40);
            review(
                m.clone(),
                Some(plan.clone()),
                0.,
                true,
                speed,
                fps,
                720,
                tx,
                Default::default(),
            )
            .unwrap();
            let mut count = 0;
            for event in rx {
                let Event::Pair(src, out, t) = event else {
                    panic!()
                };
                let index = (80 * 320 + 60) * 3;
                assert!(
                    out.2[index].abs_diff(src.2[0]) <= 5,
                    "time {t}: {} -> {} expected {}",
                    src.2[index],
                    out.2[index],
                    src.2[0]
                );
                assert!((t - count as f64 / fps as f64).abs() < 0.0001);
                count += 1;
            }
            assert_eq!(count, fps);
            println!("30 Hz source opacity keys matched all {fps} comparison frames at {speed}x");
        }
    }
}
fn pause_clock(m: Media) {
    use std::{
        io::Write,
        sync::atomic::Ordering,
        time::{Duration, Instant},
    };
    let fix = Fix {
        area: [0.25, 0.25, 0.75, 0.75],
        motion: Default::default(),
        fill: false,
        mask: None,
        white: true,
        rgb: None,
        opacity: 25,
    };
    let (tx, rx) = sync_channel(64);
    let pause = Arc::new(AtomicBool::new(false));
    let gate = pause.clone();
    let start = Instant::now();
    let job = std::thread::spawn(move || {
        let writer = Box::new(
            move |mut pipe: std::process::ChildStdin,
                  progress: Arc<std::sync::atomic::AtomicU32>| {
                let frame = vec![90; 320 * 180 * 3];
                for i in 1..=24 {
                    pipe.write_all(&frame).map_err(|e| e.to_string())?;
                    progress.store((i as f32 / 24.).to_bits(), Ordering::Relaxed);
                    std::thread::sleep(Duration::from_millis(80));
                }
                Ok(())
            },
        );
        encode_stream(
            None,
            m,
            fix.into(),
            Options {
                fps: 24,
                ..Default::default()
            },
            tx,
            Default::default(),
            gate,
            None,
            Some(writer),
        )
    });
    let mut held = false;
    let mut requested = false;
    let mut last = 0.;
    let mut excluded = 0.;
    for e in rx {
        match e {
            Event::Paused(true) => {
                held = true;
                std::thread::sleep(Duration::from_millis(850));
                pause.store(false, Ordering::Relaxed);
            }
            Event::Progress(p, _, active, length) => {
                assert_eq!(length, 1.);
                assert!(p >= last);
                last = p;
                if !requested {
                    requested = true;
                    pause.store(true, Ordering::Relaxed);
                }
                if held {
                    excluded = start.elapsed().as_secs_f32() - active;
                }
            }
            _ => {}
        }
    }
    assert!(matches!(job.join().unwrap().unwrap(), Event::Saved(_)));
    assert!(held && last > 0.6 && excluded >= 0.76);
    println!("Stream pause test passed, {excluded:.2} seconds excluded");
}
