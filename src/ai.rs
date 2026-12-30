// LaMa. A single lane bounds model memory across playback and batch workers.
pub(crate) mod benchmark;
pub(crate) mod probe;
use super::*;
use crate::selection::Region;
use ort::{session::Session, value::TensorRef};
use std::{
    path::Path,
    sync::{Mutex, OnceLock},
};

static GPU: AtomicBool = AtomicBool::new(false);
static RESULT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn prefer_gpu(on: bool) {
    if GPU.swap(on, Ordering::Relaxed) != on {
        RESULT.store(0, Ordering::Relaxed);
        unload();
    }
}
pub fn backend() -> &'static str {
    match RESULT.load(Ordering::Relaxed) {
        1 => "Last run used a DirectML session. Some operations may use CPU.",
        2 => "DirectML unavailable or failed. Using CPU.",
        _ => "Tries Windows DirectML on the next LaMa job. CPU fallback is automatic.",
    }
}
struct Loaded {
    requested: bool,
    gpu: bool,
    path: PathBuf,
    modified: std::time::SystemTime,
    threads: usize,
    session: Option<Session>,
}
static SESSION: Mutex<Option<Loaded>> = Mutex::new(None);
static CONFIG: Mutex<(String, bool)> = Mutex::new((String::new(), false));
pub fn configure(folder: String, keep: bool) {
    *CONFIG.lock().unwrap() = (folder, keep);
    unload();
}
pub fn unload() {
    if let Ok(mut cache) = SESSION.try_lock() {
        *cache = None
    }
}
pub fn uses(plan: &Plan) -> bool {
    plan.regions.iter().any(is_ai)
}
fn is_ai(r: &Region) -> bool {
    r.treatment.is_some_and(|t| t.ai)
}
fn runtime() -> Result<(), String> {
    static INIT: OnceLock<Result<(), String>> = OnceLock::new();
    INIT.get_or_init(init_runtime).clone()
}
fn init_runtime() -> Result<(), String> {
    let name = if cfg!(windows) {
        "onnxruntime.dll"
    } else {
        "libonnxruntime.so"
    };
    let lib = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name(name);
    if !lib.is_file() {
        return Err(
            "Missing ONNX Runtime. Extract the complete update beside PixelVoid.exe and restart."
                .into(),
        );
    }
    #[cfg(windows)]
    {
        use sha2::{Digest, Sha256};
        for (file, expected) in [
            (
                lib.clone(),
                "95366724919f4e95ecc60010912ed538ad9804b6683fbd0aad389749102834b9",
            ),
            (
                lib.with_file_name("onnxruntime_providers_shared.dll"),
                "dea79756b1ef0deb317115aa5da45eca8946eafcf1be2dbd9fa3b309551faae5",
            ),
        ] {
            let mut f = std::fs::File::open(file)
                .map_err(|_| "Missing runtime DLL. Extract both DLLs and restart.")?;
            let mut digest = Sha256::new();
            std::io::copy(&mut f, &mut digest).map_err(|e| e.to_string())?;
            if format!("{:x}", digest.finalize()) != expected {
                return Err(
                    "Incorrect runtime DLL. Extract the complete update and restart.".into(),
                );
            }
        }
    }
    let path = lib.to_str().ok_or("Unsupported runtime path")?;
    std::panic::catch_unwind(|| ort::init_from(path).with_telemetry(false).commit())
        .map_err(|_| {
            "Cannot load ONNX Runtime. Check Microsoft Visual C++ x64 runtime and restart."
        })?
        .map_err(|e| e.to_string())?;
    Ok(())
}
fn load_session(
    p: &Path,
    threads: usize,
    stop: &AtomicBool,
    requested: bool,
) -> Result<(Session, bool), String> {
    runtime()?;
    let (tx, _rx) = sync_channel(1);
    models::verify(p, &tx, stop)?;
    if requested
        && cfg!(windows)
        && std::env::var_os("SystemRoot")
            .is_some_and(|root| PathBuf::from(root).join("System32/DirectML.dll").is_file())
    {
        let attempt = || -> ort::Result<Session> {
            Session::builder()?
                .with_intra_threads(threads)?
                .with_parallel_execution(false)?
                .with_memory_pattern(false)?
                .with_execution_providers([
                    ort::execution_providers::DirectMLExecutionProvider::default()
                        .build()
                        .error_on_failure(),
                ])?
                .commit_from_file(p)
        };
        if let Ok(session) = attempt() {
            return Ok((session, true));
        }
    }
    let build = || -> ort::Result<Session> {
        Session::builder()?
            .with_intra_threads(threads)?
            .with_inter_threads(1)?
            .with_config_entry("session.intra_op.allow_spinning", "0")?
            .commit_from_file(p)
    };
    build()
        .map(|s| (s, false))
        .map_err(|e| format!("LaMa initialization failed • {e}"))
}
fn mirror(i: i32, len: u32) -> usize {
    if len <= 1 {
        return 0;
    }
    let edge = len as i32 - 1;
    let j = i.rem_euclid(edge * 2);
    j.min(2 * edge - j) as usize
}
struct Crop {
    x: i32,
    y: i32,
    step: f32,
}
impl Crop {
    fn new<const N: usize>([x, y, w, h]: selection::Bounds, fw: u32, fh: u32) -> Self {
        // At native scale, allow one eighth of the input as context on each side. Larger
        // objects are reduced uniformly to leave the same model-space margin.
        let side = (N as u32).max(w.max(h).div_ceil(3) * 4);
        let axis = |v: u32, n: u32, len: u32| {
            let left = v as i32 + (n as i32 - side as i32) / 2;
            let end = len as i32 - side as i32;
            left.clamp(end.min(0), end.max(0))
        };
        Self {
            x: axis(x, w, fw),
            y: axis(y, h, fh),
            step: side as f32 / N as f32,
        }
    }
}
fn sample<const N: usize>(out: &[f32], x: f32, y: f32) -> f32 {
    let x = x.clamp(0., (N - 1) as f32);
    let y = y.clamp(0., (N - 1) as f32);
    let a = x as usize;
    let b = y as usize;
    let row =
        |j: usize| out[j * N + a] * (1. - x.fract()) + out[j * N + (a + 1).min(N - 1)] * x.fract();
    row(b) * (1. - y.fract()) + row((b + 1).min(N - 1)) * y.fract()
}
// Average the source footprint, bounded to 8 samples per axis for extreme aspect ratios.
// Only the input tensor uses this filter. Output writes still use the exact mask.
fn box_rgb(frame: &Frame, c: &Crop, i: usize, j: usize) -> [f32; 3] {
    let edge = |i: usize| (i as f32 * c.step).round() as i32;
    let mut total = [0u64; 3];
    let mut n = 0u64;
    let samples = |pos: usize| {
        let first = edge(pos);
        let span = edge(pos + 1) - first;
        let count = span.clamp(1, 8);
        (0..count).map(move |k| first + ((2 * k + 1) * span) / (2 * count))
    };
    for y in samples(j) {
        let row = mirror(c.y + y, frame.1) * frame.0 as usize;
        for x in samples(i) {
            let base = (row + mirror(c.x + x, frame.0)) * 3;
            for ch in 0..3 {
                total[ch] += frame.2[base + ch] as u64;
            }
            n += 1;
        }
    }
    total.map(|v| v as f32 / (n.max(1) as f32 * 255.))
}
#[test]
fn reduced_patch_averages_detail() {
    let f = Frame(
        2,
        2,
        Arc::new(vec![0, 10, 255, 255, 10, 0, 255, 10, 0, 0, 10, 255]),
    );
    let c = Crop {
        x: 0,
        y: 0,
        step: 2.,
    };
    assert_eq!(box_rgb(&f, &c, 0, 0), [0.5, 10. / 255., 0.5]);
    let c = Crop {
        x: -1,
        y: -1,
        step: 2.,
    };
    assert_eq!(box_rgb(&f, &c, 0, 0), [0.5, 10. / 255., 0.5]);
}
mod history;
mod tiles;
mod video;
fn infer<const N: usize>(
    session: &mut Session,
    frame: &Frame,
    r: &Region,
    coverage: &selection::Bitmap,
    c: &Crop,
    stop: &AtomicBool,
) -> Result<Option<Vec<f32>>, String> {
    let [x, y, w, h] = r.bounds;
    let plane = N * N;
    let mut rgb = vec![0f32; 3 * plane];
    let mut mask = vec![0f32; plane];
    for j in 0..N {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let sy = mirror(c.y + ((j as f32 + 0.5) * c.step) as i32, frame.1);
        for i in 0..N {
            let sx = mirror(c.x + ((i as f32 + 0.5) * c.step) as i32, frame.0);
            let k = j * N + i;
            let src = (sy * frame.0 as usize + sx) * 3;
            if (x..x + w).contains(&(sx as u32))
                && (y..y + h).contains(&(sy as u32))
                && coverage.data[(sy - y as usize) * w as usize + sx - x as usize] != 0
            {
                mask[k] = 1.;
            }
            let pixel = if c.step > 1. {
                box_rgb(frame, c, i, j)
            } else {
                std::array::from_fn(|ch| frame.2[src + ch] as f32 / 255.)
            };
            for ch in 0..3 {
                rgb[ch * plane + k] = pixel[ch];
            }
        }
    }
    // Forward project every marked pixel too, preserving thin strokes when shrinking.
    let project = |v: u32, origin: i32| (v as i32 - origin) as f32 / c.step;
    if c.step > 1. {
        for j in 0..h {
            for i in 0..w {
                if coverage.data[(j * w + i) as usize] != 0 {
                    mask[project(y + j, c.y) as usize * N + project(x + i, c.x) as usize] = 1.;
                }
            }
        }
    }
    if mask.iter().all(|&v| v == 0.) {
        return Ok(None);
    }
    if mask.iter().all(|&v| v != 0.) {
        return Err("Leave some clean background around the selection.".into());
    }
    if stop.load(Ordering::Relaxed) {
        return Err("Cancelled".into());
    }
    let image = TensorRef::from_array_view(([1, 3, N, N], &*rgb)).map_err(|e| e.to_string())?;
    let hole = TensorRef::from_array_view(([1, 1, N, N], &*mask)).map_err(|e| e.to_string())?;
    let options = ort::session::RunOptions::new().map_err(|e| e.to_string())?;
    // Only watch cancellation during an active native inference call.
    let outputs = std::thread::scope(|scope| {
        let (done, rx) = sync_channel::<()>(1);
        let flag = &options;
        scope.spawn(move || {
            while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
                rx.recv_timeout(Duration::from_millis(80))
            {
                if stop.load(Ordering::Relaxed) {
                    let _ = flag.terminate();
                    break;
                }
            }
        });
        let result = session.run_with_options(ort::inputs![image, hole], &options);
        drop(done);
        result
    })
    .map_err(|e| {
        if stop.load(Ordering::Relaxed) {
            "Cancelled".into()
        } else {
            format!("LaMa inference failed • {e}")
        }
    })?;
    let (shape, out) = outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| e.to_string())?;
    if &shape[..] != [1, 3, N as i64, N as i64] {
        return Err("Unexpected LaMa output dimensions".into());
    }
    Ok(Some(out.to_vec()))
}
use tiles::region;
fn engine<T>(stop: &Stop, run: impl FnOnce(&mut Loaded) -> Result<T, String>) -> Result<T, String> {
    let (folder, keep) = CONFIG.lock().unwrap().clone();
    let path = models::path(&models::folder(&folder));
    let mut guard = loop {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        match SESSION.try_lock() {
            Ok(g) => break g,
            Err(std::sync::TryLockError::WouldBlock) => {
                std::thread::sleep(Duration::from_millis(80))
            }
            Err(std::sync::TryLockError::Poisoned(e)) => break e.into_inner(),
        }
    };
    if stop.load(Ordering::Relaxed) {
        return Err("Cancelled".into());
    }
    let meta = path
        .metadata()
        .map_err(|_| "LaMa missing. Open Settings → AI models.")?;
    let modified = meta.modified().map_err(|e| e.to_string())?;
    let threads = media::FILTER_THREADS
        .load(Ordering::Relaxed)
        .min(std::thread::available_parallelism().map_or(1, usize::from));
    let requested = GPU.load(Ordering::Relaxed);
    if guard.as_ref().is_some_and(|v| {
        v.requested != requested
            || v.path != path
            || v.modified != modified
            || v.threads != threads
            || meta.len() != models::SIZE
    }) {
        *guard = None
    }
    let mut active = match guard.take() {
        Some(active) => active,
        None => {
            let (session, gpu) = load_session(&path, threads, &stop, requested)?;
            Loaded {
                session: Some(session),
                gpu,
                requested,
                path,
                modified,
                threads,
            }
        }
    };
    let answer = run(&mut active)?;
    if keep && GPU.load(Ordering::Relaxed) == requested && *CONFIG.lock().unwrap() == (folder, true)
    {
        *guard = Some(active)
    }
    Ok(answer)
}
fn apply(
    active: &mut Loaded,
    frame: &mut Frame,
    plan: &Plan,
    at: u32,
    stop: &AtomicBool,
) -> Result<(), String> {
    process_regions(active, frame, plan, at, stop, None)
}
fn process_regions(
    active: &mut Loaded,
    frame: &mut Frame,
    plan: &Plan,
    at: u32,
    stop: &AtomicBool,
    mut cache: Option<&mut history::History>,
) -> Result<(), String> {
    for (index, src) in plan.regions.iter().enumerate().filter(|(_, r)| is_ai(r)) {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        if !src.motion.active(at) {
            if let Some(history) = cache.as_deref_mut() {
                history.forget(index);
            }
            continue;
        }
        let r = src.transformed(at, frame.0, frame.1)?;
        if let Some(history) = cache.as_deref_mut() {
            let side = active
                .session
                .as_ref()
                .and_then(|s| s.inputs.first())
                .and_then(|i| i.input_type.tensor_shape())
                .and_then(|s| s.get(2))
                .copied()
                .unwrap_or(0) as u32;
            history.repair(index, &r, at, side, frame, |f, region| {
                repair_region(active, f, region, stop)
            })?;
        } else {
            repair_region(active, frame, &r, stop)?;
        }
    }
    Ok(())
}
fn repair_region(
    active: &mut Loaded,
    frame: &mut Frame,
    r: &Region,
    stop: &AtomicBool,
) -> Result<(), String> {
    loop {
        let session = active.session.as_mut().ok_or("Session closed")?;
        let result = match session
            .inputs
            .first()
            .and_then(|i| i.input_type.tensor_shape())
            .and_then(|s| s.get(2))
            .copied()
        {
            Some(512) => region::<512>(session, frame, r, stop),
            Some(1024) => region::<1024>(session, frame, r, stop),
            _ => return Err("Unsupported LaMa input size".into()),
        };
        if result.is_err() && active.gpu && !stop.load(Ordering::Relaxed) {
            drop(active.session.take());
            active.session = Some(load_session(&active.path, active.threads, stop, false)?.0);
            active.gpu = false;
            continue;
        }
        result?;
        if active.requested {
            RESULT.store(if active.gpu { 1 } else { 2 }, Ordering::Relaxed);
        }
        break;
    }
    Ok(())
}
fn restore(m: &Media, plan: &Plan, stop: Stop) -> Result<(Option<Frame>, Frame), String> {
    if !m.still {
        return Err("Choose a still image".into());
    }
    let mut standard = plan.clone();
    standard.regions.retain(|r| !is_ai(r));
    let (original, mut frame) = if standard.regions.is_empty() {
        let Event::Loaded(info, f) = media::load(m.path.clone())? else {
            return Err("Image unavailable".into());
        };
        if (info.w, info.h) != (m.w, m.h) {
            return Err("Source changed. Reopen image.".into());
        }
        (plan.compare.then(|| f.clone()), f)
    } else {
        let (tx, rx) = sync_channel(2);
        media::preview(m.clone(), Some(standard), 0., false, 1., tx, stop.clone())?;
        match rx.try_recv() {
            Ok(Event::Pair(a, b, _)) => (Some(a), b),
            Ok(Event::Frame(f, _)) => (None, f),
            _ => return Err("Could not render image".into()),
        }
    };
    if (frame.0, frame.1) != (m.w, m.h) {
        return Err("Image dimensions changed".into());
    }
    engine(&stop, |active| apply(active, &mut frame, plan, 0, &stop))?;
    Ok((original, frame))
}
pub(crate) use video::still_at;
pub fn preview(m: Media, plan: Plan, tx: Tx, stop: Stop) -> Result<Event, String> {
    let (a, b) = restore(&m, &plan, stop)?;
    let event = if let Some(a) = a {
        Event::Pair(a, b, 0.)
    } else {
        Event::Frame(b, 0.)
    };
    let _ = tx.send(event);
    Ok(Event::End)
}
pub fn export(
    clip: Option<(f64, f64)>,
    m: Media,
    mut plan: Plan,
    opt: Options,
    tx: Tx,
    stop: Stop,
    pause: Stop,
) -> Result<Event, String> {
    if !uses(&plan) {
        return media::encode(clip, m, plan, opt, tx, stop, pause);
    }
    plan.compare = false;
    if !m.still {
        return video::export(clip, m, plan, opt, tx, stop, pause);
    }
    let (_, pixels) = restore(&m, &plan, stop.clone())?;
    media::encode_pixels(clip, m, plan, opt, tx, stop, pause, Some(pixels))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roi_and_reflection() {
        assert_eq!(mirror(-1, 200), 1);
        assert_eq!(mirror(500, 1), 0);
        let c = Crop::new::<1024>([3220, 1800, 72, 54], 3840, 2160);
        assert_eq!(c.step, 1.);
        assert!(c.x > 2600 && c.y > 1000);
        assert!(Crop::new::<1024>([0, 0, 800, 500], 1000, 600).step > 1.);
    }
    #[test]
    #[ignore = "Set PIXELVOID_LAMA and put the CPU runtime beside the test executable"]
    fn real_inpainting() {
        let src = PathBuf::from(std::env::var_os("PIXELVOID_LAMA").unwrap());
        let root = std::env::temp_dir().join(format!(
            "lama-run-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let model = models::path(&root);
        std::fs::create_dir_all(model.parent().unwrap()).unwrap();
        std::fs::copy(src, &model).unwrap();
        configure(root.display().to_string(), true);
        #[cfg(not(windows))]
        prefer_gpu(true);
        let file = root.join("fixture.png");
        assert!(ff().args(["-v","error","-f","lavfi","-i","color=0x36749a:s=1280x720,format=rgb24,drawbox=x=812:y=335:w=44:h=28:color=white:t=fill","-frames:v","1"]).arg(&file).status().unwrap().success());
        let Event::Loaded(m, orig) = load(file).unwrap() else {
            panic!()
        };
        let mut app = App::default();
        app.m = Some(m.clone());
        app.edit(Edit::Down([808., 331.], false));
        app.edit(Edit::Drag([860., 367.], [0.; 2]));
        app.edit(Edit::Up);
        let mut t = app.treatment();
        t.ai = true;
        let r = &mut app.ed.hist.now.regions[0];
        r.treatment = Some(t);
        let mut bitmap = r.bitmap();
        bitmap.data[53] = 0;
        r.pixels = Some(Arc::new(bitmap));
        let Event::Saved(p) = profile::save(&m, &app.ed.hist.now).unwrap() else {
            panic!()
        };
        let Event::Profile(scene) = profile::load(&m, &p).unwrap() else {
            panic!()
        };
        assert!(scene.regions[0].treatment.unwrap().ai);
        app.ed.compare = true;
        let plan = app.plan().unwrap();
        let (tx, rx) = sync_channel(4);
        preview(m.clone(), plan.clone(), tx.clone(), Default::default()).unwrap();
        let Event::Pair(a, b, _) = rx.recv().unwrap() else {
            panic!()
        };
        assert!(SESSION.lock().unwrap().is_some());
        #[cfg(not(windows))]
        assert_eq!(RESULT.load(Ordering::Relaxed), 2);
        assert!(a.2 == orig.2);
        let mut before = 0u64;
        let mut after = 0u64;
        for (k, (p, q)) in a.2.chunks_exact(3).zip(b.2.chunks_exact(3)).enumerate() {
            let (x, y) = (k % 1280, k / 1280);
            if !(808..860).contains(&x) || !(331..367).contains(&y) || (x, y) == (809, 332) {
                assert_eq!(p, q)
            }
            if (812..856).contains(&x) && (335..363).contains(&y) {
                for i in 0..3 {
                    before += p[i].abs_diff(a.2[i]) as u64;
                    after += q[i].abs_diff(a.2[i]) as u64;
                }
            }
        }
        println!(
            "Masked mean absolute error {:.3} -> {:.3}",
            before as f64 / 3696.,
            after as f64 / 3696.
        );
        assert!(after * 3 < before);
        // Run a hybrid preview on a second, disjoint mathematical region.
        let mut mixed = plan.clone();
        let mut other = mixed.regions[0].clone();
        other.bounds = [12, 16, 32, 32];
        other.pixels = None;
        other.treatment.as_mut().unwrap().ai = false;
        mixed.regions.push(other);
        preview(m.clone(), mixed, tx.clone(), Default::default()).unwrap();
        let Event::Pair(original, hybrid, _) = rx.recv().unwrap() else {
            panic!()
        };
        let idx = (25 * 1280 + 20) * 3;
        assert!(original.2 == orig.2);
        assert_ne!(original.2[idx], hybrid.2[idx]);
        assert!(hybrid.2[(340 * 1280 + 820) * 3] < 150);
        // A large sparse mask forces downsampling without changing unmarked pixels.
        let mut large = plan.clone();
        let region = &mut large.regions[0];
        region.bounds = [320, 100, 800, 500];
        region.pixels = None;
        let mut mask = region.bitmap();
        mask.data.fill(0);
        for row in 231..267 {
            mask.data[row * 800 + 488..row * 800 + 540].fill(255);
        }
        region.pixels = Some(Arc::new(mask));
        let start = std::time::Instant::now();
        preview(m.clone(), large, tx.clone(), Default::default()).unwrap();
        let Event::Pair(source, restored, _) = rx.recv().unwrap() else {
            panic!()
        };
        println!("Large sparse preview {:?}", start.elapsed());
        for (k, (p, q)) in source
            .2
            .chunks_exact(3)
            .zip(restored.2.chunks_exact(3))
            .enumerate()
        {
            if !(808..860).contains(&(k % 1280)) || !(331..367).contains(&(k / 1280)) {
                assert_eq!(p, q);
            }
        }
        assert!(restored.2[(340 * 1280 + 820) * 3] < 150);
        CONFIG.lock().unwrap().1 = false;
        let Event::Saved(p) = export(
            None,
            m,
            plan,
            Options::default(),
            tx,
            Default::default(),
            Default::default(),
        )
        .unwrap() else {
            panic!()
        };
        assert!(SESSION.lock().unwrap().is_none());
        let Event::Loaded(_, out) = load(p).unwrap() else {
            panic!()
        };
        assert!(out.2 == b.2);
        std::fs::remove_dir_all(root).unwrap();
    }
}
