// Isolated, offline full-model diagnostic. Never borrows the editor's media.
use super::*;
use std::time::Instant;
#[cfg(windows)]
fn peak_mib() -> Option<usize> {
    use windows_sys::Win32::System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let mut info = PROCESS_MEMORY_COUNTERS::default();
    info.cb = std::mem::size_of_val(&info) as u32;
    let size = info.cb;
    // The pseudo handle is process-owned and the counters live through this call.
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut info, size) };
    (ok != 0).then_some(info.PeakWorkingSetSize / 1048576)
}
#[cfg(not(windows))]
fn peak_mib() -> Option<usize> {
    std::fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find(|l| l.starts_with("VmHWM:"))?
        .split_whitespace()
        .nth(1)?
        .parse::<usize>()
        .ok()
        .map(|n| n / 1024)
}
pub(super) fn fixture() -> (Frame, Region) {
    let mut image = vec![74u8; 640 * 512 * 3];
    for y in 240..272 {
        image[(640 * y + 298) * 3..(640 * y + 342) * 3].fill(228);
    }
    let region = Region {
        bounds: [294, 236, 52, 40],
        pixels: None,
        motion: Default::default(),
        treatment: Some(selection::Treatment {
            ai: true,
            white: true,
            rgb: None,
            fill: false,
            opacity: 30,
            feather: 0,
        }),
    };
    (Frame(640, 512, Arc::new(image)), region)
}
fn validate(original: &Frame, output: &Frame) -> Result<f64, String> {
    let mut error = 0usize;
    if original.2.len() != output.2.len() {
        return Err("Benchmark dimensions changed".into());
    }
    for (k, (&src, &dst)) in original.2.iter().zip(output.2.iter()).enumerate() {
        let (x, y) = (k / 3 % 640, k / 3 / 640);
        if (298..342).contains(&x) && (240..272).contains(&y) {
            error += dst.abs_diff(74) as usize
        } else if (!(294..346).contains(&x) || !(236..276).contains(&y)) && src != dst {
            return Err("Unexpected edit outside the test mask".into());
        }
    }
    let mae = error as f64 / (44. * 32. * 3.);
    if mae >= 77. {
        return Err(format!(
            "Full model did not restore the test mark (MAE {mae:.1})"
        ));
    }
    Ok(mae)
}
pub(crate) fn run(
    path: &Path,
    request: bool,
    stop: &AtomicBool,
    tx: &models::Channel,
) -> Result<String, String> {
    if stop.load(Ordering::Relaxed) {
        return Err("Cancelled".into());
    }
    let mut lane = SESSION
        .try_lock()
        .map_err(|_| "AI is busy. Retry after export.")?;
    *lane = None;
    let threads = media::FILTER_THREADS
        .load(Ordering::Relaxed)
        .max(1)
        .min(std::thread::available_parallelism().map_or(1, usize::from));
    let start = Instant::now();
    let _ = tx.try_send(models::Update::Progress(
        "Checking and loading LaMa".into(),
        0.05,
    ));
    let (mut session, gpu) = load_session(path, threads, stop, request)?;
    let setup = start.elapsed().as_secs_f64();
    if request && !gpu {
        return Err("DirectML could not start LaMa. Run the CPU benchmark separately.".into());
    }
    let backend = if gpu { "DirectML session" } else { "CPU" };
    let side = session
        .inputs
        .first()
        .and_then(|v| v.input_type.tensor_shape())
        .and_then(|s| s.get(2))
        .copied();
    let (original, r) = fixture();
    let mut times = [0.; 2];
    let mut worst = 0f64;
    for (i, time) in times.iter_mut().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let _ = tx.try_send(models::Update::Progress(
            format!("{backend} • repair {} of 2", i + 1),
            0.2 + 0.4 * i as f32,
        ));
        let mut frame = original.clone();
        let timer = Instant::now();
        match side {
            Some(512) => region::<512>(&mut session, &mut frame, &r, stop)?,
            Some(1024) => region::<1024>(&mut session, &mut frame, &r, stop)?,
            _ => return Err("Unexpected model dimensions".into()),
        }
        *time = timer.elapsed().as_secs_f64();
        worst = worst.max(validate(&original, &frame)?);
    }
    if stop.load(Ordering::Relaxed) {
        return Err("Cancelled".into());
    }
    let peak = peak_mib()
        .map(|v| format!(" • app peak {v} MiB"))
        .unwrap_or_default();
    Ok(format!("{backend} • {} px • {threads} threads • setup {setup:.2}s • first {:.2}s • warm {:.2}s • MAE {worst:.2}{peak}",side.unwrap(),times[0],times[1]))
}
#[test]
fn benchmark_detects_bad_repairs() {
    let (src, _) = fixture();
    let mut good = Frame(640, 512, Arc::new(vec![74; 640 * 512 * 3]));
    assert_eq!(validate(&src, &good).unwrap(), 0.);
    assert!(validate(&src, &src).is_err());
    Arc::make_mut(&mut good.2)[0] = 0;
    assert!(validate(&src, &good).is_err());
}
#[test]
#[ignore = "Full offline benchmark requires PIXELVOID_LAMA and matching ONNX Runtime"]
fn real_benchmark() {
    let (tx, _rx) = sync_channel(4);
    let p = std::env::var_os("PIXELVOID_LAMA").unwrap();
    println!(
        "{}",
        run(Path::new(&p), false, &AtomicBool::new(false), &tx).unwrap()
    );
}
