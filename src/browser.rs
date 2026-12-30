use std::path::Path;

pub fn visible(path: &Path, folder: bool, filter: u8, needle: &str) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if !needle.is_empty() && !name.to_lowercase().contains(needle) {
        return false;
    }
    if folder {
        return true;
    }
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    if ext == "pvoid" {
        return filter == 3 || filter == 0;
    }
    if filter == 3 {
        return false;
    }
    match ext.as_str() {
        "mov" | "mp4" | "mkv" | "avi" | "webm" | "m4v" => filter != 2,
        "png" | "jpg" | "jpeg" | "tif" | "tiff" | "bmp" | "webp" => filter != 1,
        _ => false,
    }
}
pub fn nudge([l, t, r, b]: [f32; 4], w: u32, h: u32, x: i32, y: i32) -> [f32; 4] {
    let dx = (x as f32 / w.max(1) as f32).clamp(-l, 1.0 - r);
    let dy = (y as f32 / h.max(1) as f32).clamp(-t, 1.0 - b);
    [
        (l + dx).max(0.0),
        (t + dy).max(0.0),
        (r + dx).min(1.0),
        (b + dy).min(1.0),
    ]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_cases() {
        assert!(visible(Path::new("Show Reel.MP4"), false, 1, "reel"));
        assert!(!visible(Path::new("Show Reel.MP4"), false, 2, ""));
        assert!(visible(Path::new("Summer.JPEG"), false, 2, "summer"));
        assert!(!visible(Path::new("IMG.TXT"), false, 0, ""));
        assert!(!visible(Path::new("Film.mov"), false, 1, "camera"));
        assert!(visible(Path::new("Videos"), true, 2, ""));
    }
    #[test]
    fn one_pixel() {
        let r = [0., 0., 0.5, 0.5];
        assert_eq!(nudge(r, 8, 16, -1, -1), r);
        assert_eq!(nudge(r, 8, 16, 1, 1), [0.125, 0.0625, 0.625, 0.5625]);
        let q = [0.5, 0.5, 1., 1.];
        assert_eq!(nudge(q, 8, 16, 1, 1), q);
    }
}
