// Streaming Matroska to FFmpeg stdin. One raw RGB block per cluster carries
// microsecond PTS and duration without writing an intermediate movie to disk.
use std::io::{self, BufRead, BufReader, Write};
use std::process::ChildStderr;
use std::sync::mpsc::{sync_channel, Receiver};
fn size(n: usize, out: &mut Vec<u8>) {
    let n = n as u64;
    let bytes = (1..=8).find(|k| n < (1u64 << (7 * k)) - 1).unwrap_or(8);
    out.extend_from_slice(&(n | (1u64 << (7 * bytes))).to_be_bytes()[8 - bytes..]);
}
fn tag(out: &mut Vec<u8>, id: &[u8], v: &[u8]) {
    out.extend_from_slice(id);
    size(v.len(), out);
    out.extend_from_slice(v);
}
fn uint(out: &mut Vec<u8>, id: &[u8], n: u64) {
    tag(
        out,
        id,
        &n.to_be_bytes()[((n.leading_zeros() / 8) as usize).min(7)..],
    );
}
pub(super) fn header(out: &mut impl Write, w: u32, h: u32) -> io::Result<()> {
    let mut bytes = Vec::new();
    let mut e = Vec::new();
    for (id, num) in [(0x86, 1), (0xf7, 1), (0xf2, 4), (0xf3, 8)] {
        uint(&mut e, &[0x42, id], num)
    }
    tag(&mut e, &[0x42, 0x82], b"matroska");
    uint(&mut e, &[0x42, 0x87], 4);
    uint(&mut e, &[0x42, 0x85], 2);
    tag(&mut bytes, &[0x1a, 0x45, 0xdf, 0xa3], &e);
    bytes.extend_from_slice(&[0x18, 0x53, 0x80, 0x67, 1, 255, 255, 255, 255, 255, 255, 255]);
    e.clear();
    uint(&mut e, &[0x2a, 0xd7, 0xb1], 1000);
    tag(&mut e, &[0x4d, 0x80], b"PixelVoid");
    tag(&mut e, &[0x57, 0x41], b"PixelVoid");
    tag(&mut bytes, &[0x15, 0x49, 0xa9, 0x66], &e);
    e.clear();
    uint(&mut e, &[0xd7], 1);
    uint(&mut e, &[0x73, 0xc5], 1);
    uint(&mut e, &[0x83], 1);
    uint(&mut e, &[0x9c], 0);
    tag(&mut e, &[0x86], b"V_UNCOMPRESSED");
    let mut video = Vec::new();
    uint(&mut video, &[0xb0], w.into());
    uint(&mut video, &[0xba], h.into());
    tag(&mut video, &[0x2e, 0xb5, 0x24], b"RGB\x18");
    tag(&mut e, &[0xe0], &video);
    let mut tracks = Vec::new();
    tag(&mut tracks, &[0xae], &e);
    tag(&mut bytes, &[0x16, 0x54, 0xae, 0x6b], &tracks);
    out.write_all(&bytes)
}
pub(super) fn frame(
    out: &mut impl Write,
    pts: u64,
    duration: u64,
    pixels: &[u8],
) -> io::Result<()> {
    let mut group = Vec::with_capacity(28);
    uint(&mut group, &[0x9b], duration.max(1));
    group.push(0xa1);
    size(4 + pixels.len(), &mut group);
    group.extend_from_slice(&[0x81, 0, 0, 0]);
    let mut cluster = Vec::with_capacity(44);
    uint(&mut cluster, &[0xe7], pts);
    cluster.push(0xa0);
    size(group.len() + pixels.len(), &mut cluster);
    cluster.extend_from_slice(&group);
    let mut prefix = vec![0x1f, 0x43, 0xb6, 0x75];
    size(cluster.len() + pixels.len(), &mut prefix);
    prefix.extend_from_slice(&cluster);
    out.write_all(&prefix)?;
    out.write_all(pixels)
}
pub(super) fn timestamps(stderr: ChildStderr) -> Receiver<(u64, i64)> {
    let (tx, rx) = sync_channel(128);
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line);
            let Some((_, tail)) = line.split_once("Parsed_showinfo_") else {
                continue;
            };
            let number = |key: &str| tail.split_once(key)?.1.split_whitespace().next();
            let Some(index) = number(" n:").and_then(|v| v.parse::<u64>().ok()) else {
                continue;
            };
            let Some(pts) = number(" pts:").and_then(|v| v.parse::<i64>().ok()) else {
                continue;
            };
            if tx.try_send((index, pts)).is_err() {
                break;
            }
        }
    });
    rx
}

#[cfg(test)]
#[test]
fn variable_pts_rgb_roundtrip() {
    use std::process::{Command, Stdio};
    let mut stream = Vec::new();
    header(&mut stream, 33, 22).unwrap();
    let mut expected = Vec::new();
    let stamps = [0, 40000, 120000, 160000, 400000];
    for pair in stamps.windows(2) {
        let rgb: Vec<_> = (0..33 * 22 * 3)
            .map(|i| ((i * 13 + pair[0] / 1000) % 251) as u8)
            .collect();
        frame(&mut stream, pair[0], pair[1] - pair[0], &rgb).unwrap();
        expected.extend(rgb);
    }
    let mut child = Command::new("ffmpeg")
        .args([
            "-nostats",
            "-v",
            "info",
            "-f",
            "matroska",
            "-i",
            "pipe:0",
            "-vf",
            "settb=AVTB,showinfo=checksum=0",
            "-fps_mode",
            "passthrough",
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let times = timestamps(child.stderr.take().unwrap());
    let mut pipe = child.stdin.take().unwrap();
    let send = std::thread::spawn(move || pipe.write_all(&stream));
    let decoded = child.wait_with_output().unwrap();
    send.join().unwrap().unwrap();
    assert!(decoded.status.success());
    assert_eq!(
        times.iter().map(|(_, t)| t as u64).collect::<Vec<_>>(),
        stamps[..4]
    );
    assert_eq!(decoded.stdout.len(), expected.len());
    assert!(decoded.stdout == expected);
}
