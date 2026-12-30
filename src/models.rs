// One immutable, opt-in artifact. Never run a downloaded file.
use super::*;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
};
const URL:&str="https://huggingface.co/Carve/LaMa-ONNX/resolve/c3c0c9e468934d62e79c329e35d82dd09ff8c444/lama_fp32.onnx";
const CURRENT: &str = "1faef5301d78db7dda502fe59966957ec4b79dd64e16f03ed96913c7a4eb68d6";
const HASH: &str = "4b187e02a5e1eeab97a21ae39a3e780bc9943d64dd90dbaa9ffd73da12da52f0";
pub const SIZE: u64 = 208044816;
const FILE: &str = "lama_fp32.onnx";
#[derive(Clone, Debug)]
pub enum Work {
    Check,
    Import,
    Download,
    Remove,
    Probe,
    Backend,
    Benchmark(bool),
}
pub enum Update {
    Progress(String, f32),
    Finished(Result<String, String>),
}
pub type Channel = SyncSender<Update>;
fn err(e: std::io::Error) -> String {
    e.to_string()
}
pub fn folder(s: &str) -> PathBuf {
    let s = s.trim().trim_matches('"');
    if s.is_empty() {
        super::settings::home().join("Models")
    } else {
        PathBuf::from(s)
    }
}
pub fn path(dir: &Path) -> PathBuf {
    dir.join("PixelVoid-LaMa").join(FILE)
}
pub fn partial(dir: &Path) -> u64 {
    path(dir)
        .with_extension("512.part")
        .metadata()
        .map(|m| m.len())
        .unwrap_or(0)
}
fn report(tx: &Channel, label: &str, n: u64) {
    let _ = tx.try_send(Update::Progress(
        label.into(),
        (n as f32 / SIZE as f32).min(1.),
    ));
}
pub fn verify(p: &Path, tx: &Channel, stop: &AtomicBool) -> Result<usize, String> {
    let mut f = File::open(p).map_err(err)?;
    if f.metadata().map_err(err)?.len() != SIZE {
        return Err("Incorrect file size. Use Repair or import the pinned FP32 model.".into());
    }
    let mut buf = vec![0u8; 256 * 1024];
    let mut n = 0;
    let mut sha = Sha256::new();
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err("Verification stopped".into());
        }
        let bytes = f.read(&mut buf).map_err(err)?;
        if bytes == 0 {
            break;
        }
        sha.update(&buf[..bytes]);
        n += bytes as u64;
        report(tx, "Verifying", n);
    }
    let hash = format!("{:x}", sha.finalize());
    if hash != HASH && hash != CURRENT {
        return Err("SHA-256 mismatch. Use Repair or import a fresh copy.".into());
    }
    Ok(if hash == CURRENT { 512 } else { 1024 })
}
fn download(p: &Path, tx: &Channel, stop: &AtomicBool) -> Result<(), String> {
    let n = p.metadata().map(|m| m.len()).unwrap_or(0);
    if n == SIZE {
        return Ok(());
    }
    if n > SIZE {
        return Err("Oversized partial download. Remove it before retrying.".into());
    }
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").ok_or("Missing Windows directory")?)
                .join("System32")
                .join("curl.exe"),
        );
        c.creation_flags(0x08000000);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = Command::new("curl");
    let mut child = cmd
        .args([
            "-q",
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "20",
            "--speed-time",
            "45",
            "--speed-limit",
            "256",
            "--max-filesize",
            &SIZE.to_string(),
            "-C",
            "-",
            "-o",
        ])
        .arg(p)
        .arg(URL)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "System curl unavailable. Use offline import.")?;
    loop {
        let size = p.metadata().map(|m| m.len()).unwrap_or(0);
        report(tx, "Downloading", size);
        if stop.load(Ordering::Relaxed) || size > SIZE {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Transfer stopped. Resume or remove the partial file.".into());
        }
        if let Some(s) = child.try_wait().map_err(err)? {
            if s.success() {
                return Ok(());
            }
            return Err(format!(
                "Download interrupted (curl {}). Resume or import offline.",
                s.code().unwrap_or(-1)
            ));
        }
        std::thread::sleep(Duration::from_millis(150))
    }
}
pub fn run(
    task: Work,
    dir: PathBuf,
    src: PathBuf,
    tx: &Channel,
    stop: &AtomicBool,
) -> Result<String, String> {
    if matches!(task, Work::Backend) {
        return ai::probe::run(stop);
    }
    if matches!(task, Work::Probe) {
        return probe(stop);
    }
    if !dir.is_absolute() {
        return Err("Choose an absolute model folder path.".into());
    }
    let dest = path(&dir);
    let root = dest.parent().unwrap();
    if matches!(task, Work::Check) && !dest.exists() {
        return Ok("Missing".into());
    }
    fs::create_dir_all(root).map_err(err)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join("manager.lock"))
        .map_err(err)?;
    lock.try_lock()
        .map_err(|_| "Another window is using this model folder")?;
    let part = dest.with_extension("512.part");
    if part.is_symlink() || dest.is_symlink() {
        return Err("Choose a model directory without linked files.".into());
    }
    match task {
        Work::Benchmark(gpu) => return ai::benchmark::run(&dest, gpu, stop, tx),
        Work::Remove => {
            let legacy = dest.with_extension("part");
            for p in [&part, &dest, &legacy] {
                if p.try_exists().map_err(err)? {
                    fs::remove_file(p).map_err(err)?
                }
            }
            return Ok("Removed managed files".into());
        }
        Work::Check => {
            let n = verify(&dest, tx, stop)?;
            return Ok(format!("Verified • LaMa FP32 • {n} × {n}"));
        }
        Work::Import => {
            if src == dest {
                verify(&dest, tx, stop)?;
            } else {
                let mut f = File::open(src).map_err(err)?;
                if f.metadata().map_err(err)?.len() != SIZE {
                    return Err("Expected the 208,044,816-byte LaMa FP32 file.".into());
                }
                let tmp = root.join(format!("import-{}.tmp", std::process::id()));
                let mut out = File::create_new(&tmp).map_err(err)?;
                let copy = (|| {
                    let mut buf = vec![0; 256 * 1024];
                    let mut n = 0;
                    while n < SIZE {
                        if stop.load(Ordering::Relaxed) {
                            return Err("Import cancelled".to_string());
                        }
                        let len = f.read(&mut buf).map_err(err)?;
                        if len == 0 {
                            break;
                        }
                        out.write_all(&buf[..len]).map_err(err)?;
                        n += len as u64;
                        report(tx, "Importing", n)
                    }
                    out.sync_all().map_err(err)?;
                    drop(out);
                    verify(&tmp, tx, stop)?;
                    fs::rename(&tmp, &dest).map_err(err)
                })();
                if copy.is_err() {
                    let _ = fs::remove_file(tmp);
                }
                copy?;
            }
        }
        Work::Download => {
            download(&part, tx, stop)?;
            if let Err(e) = verify(&part, tx, stop) {
                if !stop.load(Ordering::Relaxed) {
                    let _ = fs::remove_file(&part);
                }
                return Err(e);
            }
            fs::rename(&part, &dest).map_err(err)?;
        }
        Work::Probe | Work::Backend => unreachable!(),
    }
    Ok("Verified • SHA-256 matches LaMa FP32".into())
}
fn probe(stop: &AtomicBool) -> Result<String, String> {
    let mut found = vec![];
    for (label, encoder) in [
        ("NVIDIA", "h264_nvenc"),
        ("Intel", "h264_qsv"),
        ("AMD", "h264_amf"),
    ] {
        let mut child = ff()
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=size=640x360:duration=0.2",
                "-frames:v",
                "1",
                "-c:v",
                encoder,
                "-f",
                "null",
                "-",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(err)?;
        let start = std::time::Instant::now();
        loop {
            if let Some(s) = child.try_wait().map_err(err)? {
                if s.success() {
                    found.push(label)
                }
                break;
            }
            if stop.load(Ordering::Relaxed) || start.elapsed().as_secs() > 8 {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            std::thread::sleep(Duration::from_millis(80))
        }
        if stop.load(Ordering::Relaxed) {
            return Err("Probe stopped".into());
        }
    }
    Ok(if found.is_empty() {
        "No H.264 hardware encoder passed the test.".into()
    } else {
        format!("H.264 test passed • {}", found.join(", "))
    })
}
#[cfg(windows)]
pub fn resources(dir: &Path) -> String {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
    };
    let mut info = MEMORYSTATUSEX::default();
    info.dwLength = std::mem::size_of_val(&info) as u32;
    let mut free = 0u64;
    let mut label = String::new();
    // Both buffers are initialized and the directory is NUL terminated.
    unsafe {
        if GlobalMemoryStatusEx(&mut info) != 0 {
            label = format!("{:.1} GiB RAM   ", info.ullTotalPhys as f64 / 1073741824.)
        }
        if let Some(p) = dir.ancestors().find(|p| p.is_dir()) {
            let wide: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
            if GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            ) != 0
            {
                label += &format!("{:.1} GiB free on model drive", free as f64 / 1073741824.)
            }
        }
    }
    label
}
#[cfg(not(windows))]
pub fn resources(_: &Path) -> String {
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp() -> PathBuf {
        std::env::temp_dir().join(format!(
            "pv-model-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }
    #[test]
    fn encoder_probe() {
        let result = probe(&AtomicBool::new(false)).unwrap();
        assert!(result.contains("H.264"));
    }
    #[test]
    fn missing_and_failed_import() {
        let root = temp();
        let (tx, _rx) = sync_channel(4);
        let job = |w| {
            run(
                w,
                root.clone(),
                root.join("other.onnx"),
                &tx,
                &AtomicBool::new(false),
            )
        };
        assert_eq!(job(Work::Check).unwrap(), "Missing");
        let dest = path(&root);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::write(&dest, b"existing").unwrap();
        fs::write(root.join("other.onnx"), b"bad").unwrap();
        assert!(job(Work::Import).is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"existing");
        assert!(job(Work::Check).is_err());
        job(Work::Remove).unwrap();
        assert!(!dest.exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore = "Needs PIXELVOID_LAMA pointing to the pinned file and network for a range request"]
    fn real_model() {
        let root = temp();
        let (tx, _rx) = sync_channel(4);
        let source = PathBuf::from(std::env::var_os("PIXELVOID_LAMA").unwrap());
        let job = |w| {
            run(
                w,
                root.clone(),
                source.clone(),
                &tx,
                &AtomicBool::new(false),
            )
        };
        job(Work::Import).unwrap();
        job(Work::Check).unwrap();
        let dest = path(&root);
        File::options()
            .write(true)
            .open(&dest)
            .unwrap()
            .write_all(b"bad")
            .unwrap();
        assert!(job(Work::Check).unwrap_err().contains("SHA-256"));
        let part = dest.with_extension("512.part");
        fs::copy(&source, &part).unwrap();
        File::options()
            .write(true)
            .open(&part)
            .unwrap()
            .set_len(SIZE - 1048576)
            .unwrap();
        assert!(run(
            Work::Download,
            root.clone(),
            source.clone(),
            &tx,
            &AtomicBool::new(true)
        )
        .is_err());
        assert!(part.exists());
        job(Work::Download).unwrap();
        job(Work::Check).unwrap();
        job(Work::Remove).unwrap();
        assert!(!dest.exists() && source.exists());
        fs::remove_dir_all(root).unwrap();
    }
}
