// Self-contained ONNX Relu graph, float32 [1,1,2,2], IR 8, opset 13.
// Dynamic input prevents graph optimization from folding the calculation.
use super::*;
const GRAPH: &[u8] = &[
    8, 8, 58, 76, 10, 12, 10, 1, 120, 18, 1, 121, 34, 4, 82, 101, 108, 117, 18, 2, 80, 86, 90, 27,
    10, 1, 120, 18, 22, 10, 20, 8, 1, 18, 16, 10, 2, 8, 1, 10, 2, 8, 1, 10, 2, 8, 2, 10, 2, 8, 2,
    98, 27, 10, 1, 121, 18, 22, 10, 20, 8, 1, 18, 16, 10, 2, 8, 1, 10, 2, 8, 1, 10, 2, 8, 2, 10, 2,
    8, 2, 66, 2, 16, 13,
];

fn check(session: &mut Session) -> Result<(), String> {
    let values = [-2.0f32, 3.5, 0., 1.];
    let input =
        TensorRef::from_array_view(([1, 1, 2, 2], &values[..])).map_err(|e| e.to_string())?;
    let outputs = session
        .run(ort::inputs![input])
        .map_err(|e| e.to_string())?;
    let (shape, data) = outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| e.to_string())?;
    if shape[..] != [1, 1, 2, 2] || data != [0., 3.5, 0., 1.] {
        return Err("Unexpected runtime result".into());
    }
    Ok(())
}
fn session(gpu: bool) -> ort::Result<Session> {
    let mut b = Session::builder()?
        .with_intra_threads(1)?
        .with_parallel_execution(false)?
        .with_memory_pattern(false)?;
    if gpu {
        b = b
            .with_config_entry("session.disable_cpu_ep_fallback", "1")?
            .with_execution_providers([
                ort::execution_providers::DirectMLExecutionProvider::default()
                    .build()
                    .error_on_failure(),
            ])?;
    }
    b.commit_from_memory(GRAPH)
}
pub(crate) fn run(stop: &AtomicBool) -> Result<String, String> {
    let cancelled = || {
        if stop.load(Ordering::Relaxed) {
            Err("Test cancelled".to_string())
        } else {
            Ok(())
        }
    };
    cancelled()?;
    let _guard = SESSION
        .try_lock()
        .map_err(|_| "AI busy. Retry after the current job.")?;
    runtime()?;
    cancelled()?;
    let mut cpu = session(false).map_err(|e| format!("CPU setup failed • {e}"))?;
    check(&mut cpu).map_err(|e| format!("CPU test failed • {e}"))?;
    drop(cpu);
    cancelled()?;
    if !cfg!(windows) {
        return Ok("CPU passed. DirectML requires Windows.".into());
    }
    if !std::env::var_os("SystemRoot")
        .is_some_and(|r| PathBuf::from(r).join("System32/DirectML.dll").is_file())
    {
        return Ok("CPU passed. Windows DirectML.dll missing. Use CPU.".into());
    }
    let result = session(true)
        .map_err(|e| e.to_string())
        .and_then(|mut s| check(&mut s));
    cancelled()?;
    Ok(match result {
        Ok(()) => "CPU and DirectML passed. LaMa may still require CPU for some operations.".into(),
        Err(e) => format!(
            "CPU passed. DirectML test failed. Use CPU. {}",
            e.chars().take(150).collect::<String>()
        ),
    })
}
#[test]
fn cancelled_probe_is_offline() {
    assert_eq!(run(&AtomicBool::new(true)).unwrap_err(), "Test cancelled");
}
#[test]
#[ignore = "Requires the matching ONNX runtime library beside the test executable"]
fn real_backend() {
    let report = run(&AtomicBool::new(false)).unwrap();
    println!("{report}");
    assert!(report.starts_with("CPU "));
}
