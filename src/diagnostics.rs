use super::*;
use std::{
    fs::File,
    io::{self, Write},
    path::Path,
};

fn reserve(dir: &Path) -> io::Result<File> {
    for n in 1..=999 {
        match File::create_new(dir.join(format!("PixelVoid-Diagnostics-{n}.txt"))) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            other => return other,
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}
pub fn run() -> io::Result<()> {
    let mut out = reserve(Path::new("."))?;
    writeln!(
        out,
        "PixelVoid {}   {} {}\nOffline diagnostics. No user footage used.",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )?;
    let prefs = settings::Prefs::read(&settings::home().join("settings.json"));
    if prefs.is_err() {
        writeln!(
            out,
            "Settings unreadable. Checking the default model folder."
        )?;
    }
    let dir = models::folder(&prefs.unwrap_or_default().folder);
    let (tx, _rx) = sync_channel(32);
    let stop = AtomicBool::new(false);
    use models::Work::*;
    for (label, task) in [
        ("FFmpeg encoders", Probe),
        ("Inference providers", Backend),
        ("Model checksum", Check),
        ("CPU LaMa", Benchmark(false)),
        ("DirectML LaMa", Benchmark(true)),
    ] {
        writeln!(out, "\n{label}")?;
        if matches!(task, Benchmark(_)) && !models::path(&dir).is_file() {
            writeln!(out, "Skipped. Model missing.")?;
            continue;
        }
        match models::run(task, dir.clone(), PathBuf::new(), &tx, &stop) {
            Ok(info) => writeln!(out, "{info}")?,
            Err(e) => writeln!(out, "Unavailable or failed. {e}")?,
        }
    }
    writeln!(out, "\nChecks finished. Review each result separately.")
}
#[test]
fn diagnostics_preserves_existing_reports() {
    let dir = std::env::temp_dir().join(format!("pv-report-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    writeln!(reserve(&dir).unwrap(), "first").unwrap();
    writeln!(reserve(&dir).unwrap(), "second").unwrap();
    for (i, s) in [(1, "first"), (2, "second")] {
        let p = dir.join(format!("PixelVoid-Diagnostics-{i}.txt"));
        assert_eq!(std::fs::read_to_string(&p).unwrap().trim(), s);
        std::fs::remove_file(p).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}
