// A single decoder feeds the encoder. Learned fusion can hold one future
// frame under the lookahead budget. Audio and metadata use the original input.
mod timing;
use super::*;
use std::{
    io::{Read, Write},
    process::{ChildStdin, Stdio},
};
fn conventional(plan: &Plan) -> Option<Plan> {
    let mut p = plan.clone();
    p.regions.retain(|r| !is_ai(r));
    (!p.regions.is_empty()).then_some(p)
}

pub(crate) fn still_at(m: Media, plan: Plan, t: f64, tx: Tx, stop: Stop) -> Result<Event, String> {
    if m.still {
        return super::preview(m, plan, tx, stop);
    }
    let (send, recv) = sync_channel(2);
    media::preview_at(m, conventional(&plan), t, false, 1., send, stop.clone())?;
    let (orig, mut frame) = match recv.try_recv() {
        Ok(Event::Pair(a, b, _)) => (Some(a), b),
        Ok(Event::Frame(f, _)) => (plan.compare.then(|| f.clone()), f),
        _ => return Err("Video frame unavailable".into()),
    };
    let at = (t * 1000.).round() as u32;
    if plan.regions.iter().any(|r| is_ai(r) && r.motion.active(at)) {
        engine(&stop, |active| apply(active, &mut frame, &plan, at, &stop))?;
    }
    if !stop.load(Ordering::Relaxed) {
        let _ = tx.send(if let Some(a) = orig {
            Event::Pair(a, frame, t)
        } else {
            Event::Frame(frame, t)
        });
    }
    Ok(Event::End)
}
fn positions(plan: &Plan, at: u32) -> Vec<(usize, selection::Bounds)> {
    plan.regions
        .iter()
        .enumerate()
        .filter(|(_, r)| is_ai(r) && r.motion.active(at))
        .map(|(i, r)| (i, r.motion.position(at, r.bounds)))
        .collect()
}
struct Previous {
    at: u32,
    input: Arc<Vec<u8>>,
    output: Arc<Vec<u8>>,
    regions: Vec<(usize, selection::Bounds)>,
}
fn process(
    m: &Media,
    plan: &Plan,
    start: f64,
    duration: f64,
    fps: u32,
    mut pipe: ChildStdin,
    progress: &std::sync::atomic::AtomicU32,
    stop: &Stop,
    pause: &Stop,
) -> Result<(), String> {
    let standard = conventional(plan);
    let native = fps == 0;
    let rate = if native {
        format!("trim=duration={duration:.6},settb=AVTB,showinfo=checksum=0")
    } else {
        format!("fps={fps}:start_time=0:round=up")
    };
    let (mut decoder, _guards) = media::input(m, standard.as_ref(), start, false, &rate)?;
    if standard.is_none() {
        decoder.args(["-vf", &rate]);
    }
    let size = m.w as usize * m.h as usize * 3;
    if native {
        if size > 32 * 1024 * 1024 {
            return Err(
                "Source timing supports RGB frames up to 32 MiB. Choose a fixed rate.".into(),
            );
        }
        decoder.args([
            "-v",
            "info",
            "-nostats",
            "-fps_mode",
            "passthrough",
            "-enc_time_base:v",
            "1:1000000",
            "-threads:v",
            "1",
        ]);
        timing::header(&mut pipe, m.w, m.h).map_err(|e| e.to_string())?;
    }
    let mut child = decoder
        .args([
            "-t",
            &duration.to_string(),
            "-an",
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(if native {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut stream = child.stdout.take().unwrap();
    let timestamps = child.stderr.take().map(timing::timestamps);
    let run = engine(stop, |active| {
        let mut previous: Option<Previous> = None;
        let mut history = history::History::default();
        let local = plan
            .regions
            .iter()
            .filter(|r| is_ai(r))
            .all(|r| r.bounds[2].max(r.bounds[3]) <= 384)
            || plan.regions.iter().any(|r| is_ai(r) && r.motion.temporal)
            || size > 6_291_456;
        let ahead = size <= 32 * 1024 * 1024
            && (native || fps >= 10)
            && plan.regions.iter().any(|r| {
                is_ai(r)
                    && r.motion.fusion
                    && r.motion.temporal
                    && r.treatment.is_some_and(|t| t.feather == 0)
                    && r.bounds[2].max(r.bounds[3]) <= 768
            });
        let mut spare = None;
        let mut queued: Option<(Vec<u8>, u64)> = None;
        let mut read_index = 0u64;
        let mut last_pts = None;
        let end_us = (duration * 1e6).round() as u64;
        let mut eof = false;
        let mut read_frame = |mut data: Vec<u8>| -> Result<Option<(Vec<u8>, u64)>, String> {
            if stream.read(&mut data[..1]).map_err(|e| e.to_string())? == 0 {
                return Ok(None);
            }
            stream
                .read_exact(&mut data[1..])
                .map_err(|_| "Truncated AI source frame")?;
            let pts = if let Some(times) = timestamps.as_ref() {
                let (index, t) = times.recv_timeout(Duration::from_secs(5)).map_err(|_| {
                    "FFmpeg did not supply frame timestamps. Choose a fixed frame rate."
                })?;
                if index != read_index || t < 0 || last_pts.is_some_and(|prev| t <= prev) {
                    return Err(
                        "Missing or non-increasing source timestamps. Choose a fixed rate.".into(),
                    );
                }
                last_pts = Some(t);
                t as u64
            } else {
                (read_index * 1_000_000 + fps as u64 / 2) / fps as u64
            };
            read_index += 1;
            Ok(Some((data, pts)))
        };
        let mut n = 0u64;

        loop {
            while pause.load(Ordering::Relaxed) && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(60));
            }
            if stop.load(Ordering::Relaxed) {
                return Err("Export cancelled".into());
            }
            if eof && queued.is_none() {
                break;
            }
            let (bytes, pts) = if let Some(data) = queued.take() {
                data
            } else {
                let Some(data) = read_frame(spare.take().unwrap_or_else(|| vec![0u8; size]))?
                else {
                    break;
                };
                data
            };
            let clock = |us: u64| ((start + us as f64 / 1e6) * 1000.).round() as u32;
            let at = clock(pts);
            if native || ahead {
                queued = read_frame(spare.take().unwrap_or_else(|| vec![0u8; size]))?;
                eof = queued.is_none();
                if ahead {
                    if let Some((next, next_pts)) = queued.take() {
                        let future = Frame(m.w, m.h, Arc::new(next));
                        history.lookahead(plan, &future, at, clock(next_pts));
                        queued = Some((
                            Arc::try_unwrap(future.2)
                                .map_err(|_| "Unexpected retained video buffer")?,
                            next_pts,
                        ));
                    }
                }
            }
            let end = queued.as_ref().map_or(end_us, |q| q.1).min(end_us);
            let regions = if local { vec![] } else { positions(plan, at) };
            let mut frame = Frame(m.w, m.h, Arc::new(bytes));
            if local {
                history.layout(plan, at);
                process_regions(active, &mut frame, plan, at, stop, Some(&mut history))?;
                history.clear_future();
            } else if regions.is_empty() {
                previous = None;
            } else if let Some(prev) = previous.as_ref().filter(|v| {
                v.regions == regions
                    && v.input == frame.2
                    && regions.iter().all(|(i, _)| {
                        let motion = &plan.regions[*i].motion;
                        motion.pose(v.at) == motion.pose(at)
                    })
            }) {
                frame.2 = prev.output.clone();
            } else {
                previous = None;
                let original = (size <= 6_291_456).then(|| frame.2.clone());
                apply(active, &mut frame, plan, at, stop)?;
                if let Some(input) = original {
                    previous = Some(Previous {
                        at,
                        input,
                        output: frame.2.clone(),
                        regions,
                    });
                }
            }
            if native {
                timing::frame(&mut pipe, pts, end.saturating_sub(pts), &frame.2)
            } else {
                pipe.write_all(&frame.2)
            }
            .map_err(|_| "Video encoder stopped during AI export")?;
            if local {
                spare = Arc::try_unwrap(frame.2).ok();
            }
            n += 1;
            let fraction = if native {
                end as f32 / end_us.max(1) as f32
            } else {
                n as f32 / (duration as f32 * fps as f32)
            }
            .min(0.99);
            progress.store(fraction.to_bits(), Ordering::Relaxed);
        }
        if n == 0 {
            return Err("No frames decoded for LaMa".into());
        }
        Ok(())
    });
    drop(stream);
    if run.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    run?;
    if !status.success() {
        return Err("AI video decode failed".into());
    }
    Ok(())
}
pub(super) fn export(
    clip: Option<(f64, f64)>,
    m: Media,
    plan: Plan,
    opt: Options,
    tx: Tx,
    stop: Stop,
    pause: Stop,
) -> Result<Event, String> {
    if opt.fps == 0 && (opt.device != 0 || opt.codec == 2) {
        return Err("Source timing for LaMa requires CPU H.264, H.265 or RGB lossless. Choose a fixed frame rate for this encoder.".into());
    }
    let (a, b) = clip.unwrap_or((0., m.duration as f64));
    if !a.is_finite() || !b.is_finite() || b <= a {
        return Err("Choose a valid video range.".into());
    }
    let (source, job, cancel, held, fps) = (
        m.clone(),
        plan.clone(),
        stop.clone(),
        pause.clone(),
        opt.fps,
    );
    let writer = Box::new(move |pipe, progress: Arc<std::sync::atomic::AtomicU32>| {
        process(
            &source,
            &job,
            a,
            b - a,
            fps,
            pipe,
            &progress,
            &cancel,
            &held,
        )
    });
    media::encode_stream(clip, m, plan, opt, tx, stop, pause, None, Some(writer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use selection::{Motion, Scene, Treatment};
    fn template() -> (Media, Plan) {
        let mut motion = Motion::default();
        for key in [[0, 96, 76], [167, 96, 76], [208, 116, 76], [1000, 116, 76]] {
            assert!(motion.put(key));
        }
        motion.protect(208, 292);
        let bounds = [96, 76, 48, 38];
        let r = Region {
            motion,
            bounds,
            pixels: None,
            treatment: Some(Treatment {
                ai: true,
                fill: false,
                white: true,
                rgb: None,
                opacity: 30,
                feather: 0,
            }),
        };
        let m = Media {
            w: 640,
            h: 360,
            duration: 1.,
            still: false,
            path: "clip.mp4".into(),
        };
        let p = Plan {
            base: Fix {
                motion: Motion::default(),
                area: area(bounds, &m),
                fill: false,
                mask: None,
                white: true,
                rgb: None,
                opacity: 30,
            },
            feather: 0,
            regions: vec![r],
            compare: true,
        };
        (m, p)
    }
    #[test]
    fn multi_region_lookahead() {
        let (_, mut p) = template();
        let mut r = p.regions[0].clone();
        r.motion = Motion {
            temporal: true,
            fusion: true,
            ..Default::default()
        };
        p.regions = vec![r.clone(), r.clone()];
        p.regions[1].bounds[0] = 400;
        let f = Frame(640, 360, Arc::new(vec![33; 640 * 360 * 3]));
        let mut cache = history::History::default();
        cache.lookahead(&p, &f, 0, 40);
        assert_eq!(cache.future_count(), 2);
        p.regions[1].bounds[0] = 125;
        cache.lookahead(&p, &f, 0, 40);
        assert_eq!(cache.future_count(), 0);
        p.regions[1].bounds[0] = 400;
        p.regions[0].motion.protect(10, 30);
        cache.lookahead(&p, &f, 0, 40);
        assert_eq!(cache.future_count(), 1);
    }
    #[test]
    fn pose_profile_round_trip() {
        let (mut m, mut p) = template();
        m.path = std::env::temp_dir().join(format!("pv-pose-{}.mp4", std::process::id()));
        p.regions[0].motion.temporal = true;
        for (angle, version) in [(110, b"PV11"), (0, b"PV12"), (180, b"PV12"), (97, b"PV13")] {
            p.regions[0].motion.fusion = version == b"PV13";
            p.regions[0].motion.poses = Arc::new(vec![[0, 100, 90], [250, 115, angle]]);
            let Event::Saved(file) = profile::save(
                &m,
                &Scene {
                    regions: p.regions.clone(),
                    active: 0,
                },
            )
            .unwrap() else {
                panic!()
            };
            assert_eq!(&std::fs::read(&file).unwrap()[..4], version);
            let Event::Profile(scene) = profile::load(&m, &file).unwrap() else {
                panic!()
            };
            assert_eq!(scene.regions[0].motion, p.regions[0].motion);
            std::fs::remove_file(file).unwrap();
        }
    }
    #[test]
    fn ai_video_profile_round_trip() {
        let (mut m, p) = template();
        m.path = std::env::temp_dir().join(format!("pv-video-profile-{}.mp4", std::process::id()));
        let Event::Saved(file) = profile::save(
            &m,
            &Scene {
                regions: p.regions.clone(),
                active: 0,
            },
        )
        .unwrap() else {
            panic!()
        };
        let Event::Profile(scene) = profile::load(&m, &file).unwrap() else {
            panic!()
        };
        assert!(is_ai(&scene.regions[0]));
        assert_eq!(scene.regions[0].motion, p.regions[0].motion);
        assert_eq!(positions(&p, 125), vec![(0, [96, 76, 48, 38])]);
        assert!(positions(&p, 208).is_empty());
        assert_eq!(positions(&p, 292), vec![(0, [116, 76, 48, 38])]);
        m.still = true;
        assert!(profile::load(&m, &file).is_err());
        std::fs::remove_file(file).unwrap();
    }
    #[test]
    #[ignore = "Requires pinned PIXELVOID_LAMA, ONNX Runtime and FFmpeg. Run alone."]
    fn real_video() {
        let (mut m, mut p) = template();
        p.regions[0].motion.poses = Arc::new(vec![[0, 100, 90], [167, 100, 90], [292, 125, 100]]);
        p.regions[0].motion.temporal = true;
        let root = std::env::temp_dir().join(format!(
            "pv-real-video-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = models::path(&root);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::copy(std::env::var_os("PIXELVOID_LAMA").unwrap(), &path).unwrap();
        configure(root.display().to_string(), true);
        m.path = root.join("ai.mp4");
        assert!(ff().args(["-v","error","-f","lavfi","-i","nullsrc=s=640x360:r=24:d=1,geq=lum='60+100*gte(X,560)*mod(N,2)+170*between(X,100+20*gte(N,5),139+20*gte(N,5))*between(Y,80,109)':cb=128:cr=128","-f","lavfi","-i","sine=frequency=440:duration=1","-c:v","libx264","-crf","0","-c:a","aac"]).arg(&m.path).status().unwrap().success());
        let (tx, rx) = sync_channel(100);
        still_at(m.clone(), p.clone(), 0.23, tx.clone(), Default::default()).unwrap();
        let Event::Pair(a, b, _) = rx.recv().unwrap() else {
            panic!()
        };
        assert!(a.2 == b.2);
        let Event::Saved(dest) = super::super::export(
            Some((0.125, 0.375)),
            m.clone(),
            p,
            Options::default(),
            tx,
            Default::default(),
            Default::default(),
        )
        .unwrap() else {
            panic!()
        };
        let decode = |args: &[&str]| {
            ff().args(["-v", "error", "-i"])
                .arg(&dest)
                .args(args)
                .output()
                .unwrap()
        };
        let frames = decode(&["-an", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"]);
        let bytes = 640 * 360 * 3;
        assert_eq!(frames.stdout.len(), bytes * 6);
        for (i, frame) in frames.stdout.chunks_exact(bytes).enumerate() {
            let v = frame[(95 * 640 + if i < 2 { 112 } else { 135 }) * 3];
            println!("AI output frame {i}, center {v}, reference {}", frame[0]);
            let outside = frame[(95 * 640 + 600) * 3];
            assert_eq!(
                outside > 125,
                i % 2 == 0,
                "outside ROI changed on frame {i}"
            );
            if (2..4).contains(&i) {
                assert!(v > 200);
            } else {
                assert!(v.abs_diff(frame[0]) < 35);
            }
        }
        let audio = decode(&["-vn", "-ac", "1", "-ar", "48000", "-f", "s16le", "-"]);
        assert!((22000..27000).contains(&audio.stdout.len()));
        assert!(audio.stdout.iter().any(|v| *v != 0));
        unload();
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn wide_jump_track() {
        let (mut m, p) = template();
        let mut r = p.regions[0].clone();
        r.motion = Default::default();
        r.bounds = [32, 70, 36, 32];
        m.path = std::env::temp_dir().join(format!("pv-jump-{}.mkv", std::process::id()));
        m.duration = 0.6;
        let mut cmd = ff()
            .args([
                "-v",
                "error",
                "-f",
                "rawvideo",
                "-s",
                "640x360",
                "-pix_fmt",
                "gray",
                "-framerate",
                "10",
                "-i",
                "pipe:0",
                "-c:v",
                "ffv1",
            ])
            .arg(&m.path)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stream = cmd.stdin.take().unwrap();
        for n in 0..6 {
            let mut data = vec![61u8; 640 * 360];
            for y in 0..32 {
                for x in 0..36 {
                    data[(70 + y) * 640 + 32 + n * 55 + x] =
                        ((x * 41 + y * 79 + x * y * 13) % 240 + 8) as u8;
                }
            }
            stream.write_all(&data).unwrap();
        }
        drop(stream);
        assert!(cmd.wait().unwrap().success());
        let (tx, _rx) = sync_channel(12);
        let result = tracking::track(m.clone(), r.clone(), 0., tx, Default::default());
        let _ = std::fs::remove_file(&m.path);
        let Event::Tracked(path, reason) = result.unwrap() else {
            panic!()
        };
        for n in 0..6 {
            assert_eq!(path.position(n * 100, r.bounds)[0], 32 + n * 55, "{reason}");
        }
    }
    #[test]
    #[ignore = "Requires PIXELVOID_LAMA, FFmpeg and FFprobe. Run separately."]
    fn source_video_clock() {
        let (mut m, mut plan) = template();
        let root = std::env::temp_dir().join(format!(
            "pv-variable-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = models::path(&root);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::copy(std::env::var_os("PIXELVOID_LAMA").unwrap(), path).unwrap();
        configure(root.display().to_string(), true);
        m.path = root.join("source.mp4");
        assert!(ff().args(["-v","error","-f","lavfi","-i","color=c=gray:s=640x360:r=25:d=1","-f","lavfi","-i","sine=frequency=440:duration=1","-vf","drawbox=x=100:y=80:w=40:h=30:color=white:t=fill,select='eq(n,0)+eq(n,1)+eq(n,4)+eq(n,5)+eq(n,10)+eq(n,15)+eq(n,20)+eq(n,24)'","-fps_mode","vfr","-c:v","libx264","-crf","0","-c:a","aac"]).arg(&m.path).status().unwrap().success());
        let region = &mut plan.regions[0];
        region.motion = Motion {
            temporal: true,
            fusion: true,
            ..Default::default()
        };
        region.motion.protect(155, 205);
        plan.compare = false;
        let (tx, _rx) = sync_channel(256);
        let Event::Saved(output) = super::super::export(
            None,
            m.clone(),
            plan,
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
        let pts = |path: &Path| {
            let out = std::process::Command::new("ffprobe")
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
                .arg(path)
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .filter_map(|l| l.split(',').next()?.parse::<f64>().ok())
                .collect::<Vec<_>>()
        };
        let orig = pts(&m.path);
        let saved = pts(&output);
        println!("Source {orig:?}, exported {saved:?}");
        assert_eq!(orig.len(), 8);
        assert_eq!(orig, saved);
        let data = ff()
            .args(["-v", "error", "-i"])
            .arg(&output)
            .args([
                "-an",
                "-fps_mode",
                "passthrough",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "pipe:1",
            ])
            .output()
            .unwrap()
            .stdout;
        assert_eq!(data.len(), 8 * 640 * 360 * 3);
        for (i, frame) in data.chunks_exact(640 * 360 * 3).enumerate() {
            let center = frame[(95 * 640 + 120) * 3];
            assert_eq!(
                center > 210,
                matches!(i, 2 | 3),
                "Frame {i}, value {center}"
            );
        }
        unload();
        std::fs::remove_dir_all(root).unwrap();
    }
}
