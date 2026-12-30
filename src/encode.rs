use super::*;
use std::{
    process::Child,
    thread,
    time::{Duration, Instant},
};

#[derive(Debug, Clone)]
pub struct Options {
    pub folder: String,
    pub name: String,
    pub long: u32,
    pub fps: u32,
    pub codec: usize,
    pub device: usize,
    pub crf: u8,
    pub bitrate: Option<u32>,
    pub audio: usize,
    pub metadata: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            folder: String::new(),
            name: String::new(),
            long: 0,
            fps: 0,
            codec: 0,
            device: 0,
            crf: 17,
            bitrate: None,
            audio: 0,
            metadata: true,
        }
    }
}
impl Options {
    pub fn size(&self, m: &Media) -> (u32, u32) {
        let l = m.w.max(m.h);
        if self.long == 0 || self.long >= l {
            return (m.w, m.h);
        }
        let scale =
            |v: u32| ((v as f64 * self.long as f64 / l as f64 / 2.).round() as u32).max(1) * 2;
        (scale(m.w), scale(m.h))
    }
    fn path(&self, m: &Media) -> Result<PathBuf, String> {
        let folder = if self.folder.trim().is_empty() {
            m.path.parent().unwrap_or(Path::new(".")).to_owned()
        } else {
            PathBuf::from(self.folder.trim().trim_matches('"'))
        };
        let folder = if folder.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            folder
        };
        if !folder.is_dir() {
            return Err("Choose an existing output folder.".into());
        }
        let ext = if m.still { "png" } else { "mp4" };
        let mut name = self.name.trim();
        if name.is_empty() {
            return Ok(output(
                &folder.join(m.path.file_name().ok_or("Invalid source")?),
                m.still,
            ));
        }
        if name.to_ascii_lowercase().ends_with(&format!(".{ext}")) {
            name = &name[..name.len() - 4]
        }
        let stem = name.split('.').next().unwrap().trim().to_ascii_uppercase();
        if name.is_empty()
            || name.ends_with(['.', ' '])
            || name
                .chars()
                .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
            || matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            || (stem.len() == 4
                && stem.ends_with(|c: char| c.is_ascii_digit())
                && (stem.starts_with("COM") || stem.starts_with("LPT")))
        {
            return Err("Use a valid filename without a folder or reserved characters.".into());
        }
        let p = folder.join(format!("{name}.{ext}"));
        if p.try_exists().map_err(err)? {
            return Err("That filename exists. Choose another or leave it blank.".into());
        }
        Ok(p)
    }
    fn video(&self, c: &mut Command, w: u32, h: u32, clip: bool) -> Result<(), String> {
        if self.audio == 1 && clip {
            return Err("Use AAC or mute for trimmed clips to keep audio aligned.".into());
        }
        match self.audio {
            0 => c.args(["-map", "0:a?", "-c:a", "aac", "-b:a", "192k"]),
            1 => c.args(["-map", "0:a?", "-c:a", "copy"]),
            _ => c.arg("-an"),
        };
        if self.codec == 3 {
            if self.device != 0 || self.bitrate.is_some() {
                return Err("Lossless RGB requires CPU encoding without a bitrate target.".into());
            }
            c.args([
                "-c:v",
                "libx264rgb",
                "-pix_fmt",
                "rgb24",
                "-preset",
                "veryfast",
                "-crf",
                "0",
                "-movflags",
                "+faststart",
            ]);
            if self.fps == 0 {
                c.args(["-fps_mode", "vfr"]);
            }
            return Ok(());
        }
        let codec = ["h264", "hevc", "av1"][self.codec];
        let odd = w % 2 + h % 2 != 0;
        if odd && self.device != 0 {
            return Err(
                "Hardware encoding needs even dimensions. Use CPU or a smaller size.".into(),
            );
        }
        let encoder = if self.device == 0 {
            ["libx264", "libx265", "libaom-av1"][self.codec].to_string()
        } else {
            format!("{}_{}", codec, ["", "nvenc", "qsv", "amf"][self.device])
        };
        c.args([
            "-c:v",
            &encoder,
            "-pix_fmt",
            if odd { "yuv444p" } else { "yuv420p" },
            "-movflags",
            "+faststart",
        ]);
        if self.codec == 1 {
            c.args(["-tag:v", "hvc1"]);
        }
        if self.device == 0 {
            if self.codec == 2 {
                c.args(["-cpu-used", "6", "-row-mt", "1", "-threads", "4"]);
            } else {
                c.args(["-preset", "veryfast"]);
            }
        }
        if let Some(k) = self.bitrate {
            c.args(["-b:v", &format!("{k}k")]);
        } else if self.device != 0 {
            return Err("Select a target bitrate for hardware encoding.".into());
        } else {
            c.args(["-crf", &self.crf.to_string()]);
            if self.codec == 2 {
                c.args(["-b:v", "0"]);
            }
        }
        if self.fps == 0 {
            c.args(["-fps_mode", "vfr"]);
        }
        Ok(())
    }
}

// Only operate on the child we own. No PID lookup on Windows.
#[cfg(windows)]
fn suspend(child: &Child, pause: bool) -> bool {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    #[link(name = "ntdll")]
    extern "system" {
        fn NtSuspendProcess(h: *mut c_void) -> i32;
        fn NtResumeProcess(h: *mut c_void) -> i32;
    }
    // SAFETY: Child owns the live handle throughout this call.
    unsafe {
        let h = child.as_raw_handle();
        (if pause {
            NtSuspendProcess(h)
        } else {
            NtResumeProcess(h)
        }) >= 0
    }
}
#[cfg(not(windows))]
fn suspend(child: &Child, pause: bool) -> bool {
    Command::new("kill")
        .args([
            if pause { "-STOP" } else { "-CONT" },
            &child.id().to_string(),
        ])
        .status()
        .is_ok_and(|s| s.success())
}

pub fn encode(
    clip: Option<(f64, f64)>,
    m: Media,
    plan: Plan,
    opt: Options,
    tx: SyncSender<Event>,
    stop: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
) -> Result<Event, String> {
    encode_pixels(clip, m, plan, opt, tx, stop, pause, None)
}
pub fn encode_pixels(
    clip: Option<(f64, f64)>,
    m: Media,
    plan: Plan,
    opt: Options,
    tx: SyncSender<Event>,
    stop: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    pixels: Option<Frame>,
) -> Result<Event, String> {
    encode_stream(clip, m, plan, opt, tx, stop, pause, pixels, None)
}
type Producer = Box<
    dyn FnOnce(std::process::ChildStdin, Arc<std::sync::atomic::AtomicU32>) -> Result<(), String>
        + Send,
>;
pub fn encode_stream(
    clip: Option<(f64, f64)>,
    m: Media,
    mut plan: Plan,
    opt: Options,
    tx: SyncSender<Event>,
    stop: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    pixels: Option<Frame>,
    stream: Option<Producer>,
) -> Result<Event, String> {
    let dest = opt.path(&m)?;
    let (start, duration) = match clip {
        Some((a, b))
            if !m.still && a >= 0. && b <= m.duration as f64 + 0.0005 && b - a >= 0.1 - 1e-9 =>
        {
            (a, b - a)
        }
        Some(_) => return Err("Choose at least 0.1 seconds inside the video.".into()),
        None => (0., m.duration as f64),
    };
    plan.compare = false;
    let (w, h) = opt.size(&m);
    let mut finish = "null".to_string();
    if (w, h) != (m.w, m.h) {
        finish += &format!(",scale={w}:{h}:flags=lanczos,setsar=1");
    }
    if stream.is_none() && !m.still && opt.fps > 0 {
        finish += &format!(",fps={}", opt.fps);
    }
    let (mut c, _masks) = if stream.is_some() {
        if m.still || opt.fps > 60 {
            return Err("Select a video frame rate".into());
        }
        let mut c = ff();
        c.args(["-v", "error", "-ss", &start.to_string(), "-i"])
            .arg(&m.path);
        if opt.fps == 0 {
            c.args([
                "-f",
                "matroska",
                "-probesize",
                "32768",
                "-analyzeduration",
                "1",
            ]);
        } else {
            c.args([
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "-s",
                &format!("{}x{}", m.w, m.h),
                "-framerate",
                &opt.fps.to_string(),
            ]);
        }
        c.args(["-i", "pipe:0", "-map", "1:v:0", "-vf", &finish])
            .stdin(Stdio::piped());
        (c, vec![])
    } else if let Some(Frame(fw, fh, data)) = &pixels {
        if !m.still || (*fw, *fh) != (m.w, m.h) || data.len() != (m.w * m.h * 3) as usize {
            return Err("Invalid image buffer".into());
        }
        let mut c = ff();
        c.args([
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-s",
            &format!("{fw}x{fh}"),
            "-i",
            "pipe:0",
            "-vf",
            &finish,
        ])
        .stdin(Stdio::piped());
        (c, vec![])
    } else {
        input(&m, Some(&plan), start, false, &finish)?
    };
    if clip.is_some() {
        c.args(["-t", &duration.to_string()]);
    }
    if !opt.metadata {
        c.args([
            "-map_metadata",
            "-1",
            "-map_metadata:s",
            "-1",
            "-map_chapters",
            "-1",
        ]);
    }
    if m.still {
        c.args(["-frames:v", "1", "-c:v", "png", "-update", "1"]);
    } else {
        opt.video(&mut c, w, h, clip.is_some())?;
        // Average FPS can be unrelated to the source time base (e.g. a
        // Matroska timestamp gap). Keep VFR samples distinct. Bound the
        // final packet in presentation order even for a bad default duration.
        if opt.fps == 0 && opt.device == 0 && opt.codec != 2 {
            c.args(["-enc_time_base:v", "filter"]);
            if clip.is_some() {
                c.args([
                    "-bf:v",
                    "0",
                    "-bsf:v",
                    &format!(r"setts=duration=min(DURATION\,max(1\,round({duration:.6}/TB)-PTS))"),
                ]);
            }
        }
    }
    // Claim a private workspace before arming cleanup, even on a name collision.
    struct Staging(PathBuf);
    impl Drop for Staging {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir(&self.0);
        }
    }
    let dir = dest.with_file_name(format!(
        ".pixelvoid-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).map_err(err)?;
    let staging = Staging(dir);
    let temp = Mask(
        staging
            .0
            .join(if m.still { "output.png" } else { "output.mp4" }),
    );
    if stop.load(Ordering::Relaxed) {
        return Err("Export cancelled".into());
    }
    let mut child = c
        .args(["-progress", "pipe:1", "-n"])
        .arg(&temp.0)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(err)?;
    let ai_stream = stream.is_some();
    let produced = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let writer = if let Some(produce) = stream {
        let pipe = child.stdin.take().unwrap();
        let indicator = produced.clone();
        Some(thread::spawn(move || produce(pipe, indicator)))
    } else {
        pixels.map(|frame| {
            let mut pipe = child.stdin.take().unwrap();
            thread::spawn(move || {
                use std::io::Write;
                pipe.write_all(&frame.2).map_err(err)
            })
        })
    };
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let errors = thread::spawn(move || {
        let mut message = String::new();
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if message.len() < 300 {
                message.push_str(&line);
                message.push(' ')
            }
        }
        message
    });
    let (send, recv) = std::sync::mpsc::sync_channel(4);
    let reader = thread::spawn(move || {
        let mut bytes = 0;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(n) = line
                .strip_prefix("total_size=")
                .and_then(|v| v.parse::<u64>().ok())
            {
                bytes = n
            }
            if let Some(us) = line
                .strip_prefix("out_time_us=")
                .and_then(|v| v.parse::<f32>().ok())
            {
                let _ =
                    send.try_send(((us / 1e6 / duration.max(0.01) as f32).clamp(0., 1.), bytes));
            }
        }
    });
    let mut held = false;
    let mut active = Duration::ZERO;
    let mut sent = 0.;
    let mut progress = 0f32;
    let mut size = 0u64;
    let mut last = Instant::now();
    let mut issue = None;
    let result = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Err(e) => {
                issue = Some(err(e));
                break false;
            }
            _ => {}
        }
        if stop.load(Ordering::Relaxed) {
            break false;
        }
        if !held {
            active += last.elapsed();
        }
        last = Instant::now();
        let want = pause.load(Ordering::Relaxed);
        if held != want {
            if !suspend(&child, want) {
                issue = Some("Could not change the export pause state.".into());
                break false;
            }
            held = want;
            let _ = tx.try_send(Event::Paused(held));
        }
        for (p, bytes) in recv.try_iter() {
            if !ai_stream {
                progress = progress.max(p);
                size = bytes;
            }
        }
        if ai_stream {
            progress = f32::from_bits(produced.load(Ordering::Relaxed));
        }
        let elapsed = active.as_secs_f32();
        if !held
            && elapsed - sent >= 0.3
            && tx
                .try_send(Event::Progress(progress, size, elapsed, duration as f32))
                .is_ok()
        {
            sent = elapsed;
        }
        thread::sleep(Duration::from_millis(60));
    };
    if !result {
        if held {
            let _ = suspend(&child, false);
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    let write_error = writer.and_then(|w| {
        w.join()
            .unwrap_or_else(|_| Err("Frame worker stopped".into()))
            .err()
    });
    let _ = reader.join();
    let message = errors.join().unwrap_or_default();
    if stop.load(Ordering::Relaxed) {
        return Err("Export cancelled".into());
    }
    if let Some(e) = issue {
        return Err(e);
    }
    if let Some(e) = write_error {
        return Err(e);
    }
    if !result || !temp.0.metadata().is_ok_and(|v| v.len() > 0) {
        let advice = if opt.device != 0 {
            "Try CPU encoding."
        } else if opt.audio == 1 {
            "Try AAC."
        } else {
            "Check FFmpeg and available space."
        };
        return Err(format!(
            "Export failed. {advice} {}",
            message.chars().take(220).collect::<String>()
        ));
    }
    // Windows rename can replace an existing file. Publish via an exclusive
    // hard link, with an exclusive copy for exFAT and other linkless volumes.
    if std::fs::hard_link(&temp.0, &dest).is_err() {
        let mut src = std::fs::File::open(&temp.0).map_err(err)?;
        let mut dst = std::fs::File::create_new(&dest).map_err(err)?;
        let mut copy = || -> Result<(), String> {
            use std::io::{Read, Write};
            let mut buf = vec![0; 1024 * 1024];
            loop {
                if stop.load(Ordering::Relaxed) {
                    return Err("Export cancelled".into());
                }
                let n = src.read(&mut buf).map_err(err)?;
                if n == 0 {
                    break;
                }
                dst.write_all(&buf[..n]).map_err(err)?;
            }
            dst.sync_all().map_err(err)
        };
        if let Err(e) = copy() {
            drop(dst);
            let _ = std::fs::remove_file(&dest);
            return Err(e);
        }
    }
    Ok(Event::Saved(dest))
}
