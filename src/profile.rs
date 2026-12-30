// A .pvoid file contains only geometry, treatment settings and mask samples.
// No paths or media bytes. Integers are little endian, masks are row-major.
use crate::{
    media::{Event, Media},
    selection::{Bitmap, Region, Scene, Treatment},
};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    sync::Arc,
};
const BAD: &str = "Damaged or unsupported PixelVoid profile";
pub fn is_profile(p: &Path) -> bool {
    p.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pvoid"))
}
pub fn save(m: &Media, s: &Scene) -> Result<Event, String> {
    if s.regions.is_empty() || s.regions.len() > 24 {
        return Err("Select at least one region".into());
    }
    let mut dynamic = s.regions.iter().any(|r| r.motion.timed());
    let ai = s.regions.iter().any(|r| r.treatment.is_some_and(|t| t.ai));
    let video_ai = ai && !m.still;
    dynamic |= video_ai;
    if ai && m.still && dynamic {
        return Err("LaMa profiles require still images".into());
    }
    let levels = video_ai || s.regions.iter().any(|r| !r.motion.levels.is_empty());
    let gaps = levels || s.regions.iter().any(|r| !r.motion.gaps.is_empty());
    let plates = gaps || s.regions.iter().any(|r| r.motion.reference.is_some());
    let aligned = gaps || s.regions.iter().any(|r| !r.motion.source_keys.is_empty());
    let warped = gaps || s.regions.iter().any(|r| !r.motion.warp.is_empty());
    let projective = gaps || s.regions.iter().any(|r| !r.motion.perspective.is_empty());
    let fusion = video_ai
        && s.regions
            .iter()
            .any(|r| r.motion.temporal && r.motion.fusion && r.treatment.is_some_and(|t| t.ai));
    let posed = fusion || video_ai && s.regions.iter().any(|r| !r.motion.poses.is_empty());
    let wide = posed
        && s.regions
            .iter()
            .any(|r| r.motion.poses.iter().any(|k| !(45..=135).contains(&k[2])));
    let mut buf = if fusion {
        b"PV13".to_vec()
    } else if wide {
        b"PV12".to_vec()
    } else if posed {
        b"PV11".to_vec()
    } else if video_ai {
        b"PV10".to_vec()
    } else if levels {
        b"PV09".to_vec()
    } else if gaps {
        b"PV08".to_vec()
    } else if projective {
        b"PV07".to_vec()
    } else if warped {
        b"PV06".to_vec()
    } else if aligned {
        b"PV05".to_vec()
    } else if plates {
        b"PV04".to_vec()
    } else if ai {
        b"PV03".to_vec()
    } else if dynamic {
        b"PV02".to_vec()
    } else {
        b"PV01".to_vec()
    };
    for n in [m.w, m.h] {
        buf.extend_from_slice(&n.to_le_bytes())
    }
    buf.extend_from_slice(&[s.regions.len() as u8, s.active as u8]);
    for r in &s.regions {
        let t = r.treatment.ok_or(BAD)?;
        for n in r.bounds {
            buf.extend_from_slice(&n.to_le_bytes())
        }
        buf.extend_from_slice(&[
            if t.ai { 2 } else { t.fill as u8 },
            t.white as u8,
            t.opacity,
            t.feather,
            t.rgb.is_some() as u8,
        ]);
        buf.extend_from_slice(&t.color());
        if dynamic {
            let path = &r.motion;
            for v in [
                path.start,
                path.end.unwrap_or(u32::MAX),
                path.keys.len() as u32,
            ] {
                buf.extend_from_slice(&v.to_le_bytes())
            }
            buf.push(if fusion && t.ai && path.temporal && path.fusion {
                2
            } else {
                path.temporal as u8
            });
            if plates {
                buf.extend_from_slice(&path.reference.unwrap_or(u32::MAX).to_le_bytes());
            }
            if aligned {
                buf.extend_from_slice(&(path.source_keys.len() as u32).to_le_bytes());
            }
            if warped {
                buf.extend_from_slice(&(path.warp.len() as u32).to_le_bytes());
            }
            if projective {
                for count in [path.vertical.len(), path.perspective.len()] {
                    buf.extend_from_slice(&(count as u32).to_le_bytes());
                }
            }
            if gaps {
                buf.extend_from_slice(&(path.gaps.len() as u32).to_le_bytes());
                for n in path.gaps.iter().flatten() {
                    buf.extend_from_slice(&n.to_le_bytes());
                }
            }
            if levels {
                buf.extend_from_slice(&(path.levels.len() as u32).to_le_bytes());
                for &[at, value, _] in path.levels.iter() {
                    buf.extend_from_slice(&at.to_le_bytes());
                    buf.push(value as u8);
                }
            }
            if posed {
                let poses = if t.ai { path.poses.as_slice() } else { &[] };
                buf.extend_from_slice(&(poses.len() as u32).to_le_bytes());
                for v in poses.iter().flatten() {
                    buf.extend_from_slice(&v.to_le_bytes());
                }
            }
            for key in path
                .keys
                .iter()
                .chain(path.source_keys.iter())
                .chain(path.warp.iter())
                .chain(path.vertical.iter())
                .chain(path.perspective.iter())
            {
                for v in key {
                    buf.extend_from_slice(&v.to_le_bytes())
                }
            }
        }
        if let Some(p) = &r.pixels {
            for n in [p.w, p.h] {
                buf.extend_from_slice(&n.to_le_bytes())
            }
            buf.extend_from_slice(&p.data)
        } else {
            buf.extend_from_slice(&[0; 8])
        }
    }
    let stem = m.path.file_stem().unwrap_or_default().to_string_lossy();
    for n in 1..=9999 {
        let dest = m.path.with_file_name(format!("{stem}-Profile-{n}.pvoid"));
        match File::create_new(&dest) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(&buf).and_then(|_| f.sync_all()) {
                    drop(f);
                    let _ = std::fs::remove_file(dest);
                    return Err(e.to_string());
                }
                return Ok(Event::Saved(dest));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("No unused profile name".into())
}
fn bytes<const N: usize>(reader: &mut impl Read) -> Result<[u8; N], String> {
    let mut data = [0; N];
    reader.read_exact(&mut data).map_err(|_| BAD)?;
    Ok(data)
}
fn num(reader: &mut impl Read) -> Result<u32, String> {
    Ok(u32::from_le_bytes(bytes(reader)?))
}
pub fn load(m: &Media, path: &Path) -> Result<Event, String> {
    let mut f = File::open(path)
        .map_err(|e| e.to_string())?
        .take(16_760_000);
    let header = bytes::<4>(&mut f)?;
    let fusion = &header == b"PV13";
    let wide = fusion || &header == b"PV12";
    let posed = wide || &header == b"PV11";
    let video_ai = posed || &header == b"PV10";
    let levels = video_ai || &header == b"PV09";
    let gaps = levels || &header == b"PV08";
    let projective = gaps || &header == b"PV07";
    let warped = projective || &header == b"PV06";
    let aligned = warped || &header == b"PV05";
    let plates = aligned || &header == b"PV04";
    let dynamic = plates || &header == b"PV02";
    let ai = video_ai || &header == b"PV03";
    if ai && !video_ai && !m.still {
        return Err("LaMa profiles require still images".into());
    }
    if !ai && !dynamic && &header != b"PV01" {
        return Err(BAD.into());
    }
    if num(&mut f)? != m.w || num(&mut f)? != m.h {
        return Err("Choose a profile made at this resolution".into());
    }
    let [count, active] = bytes(&mut f)?;
    if count > 24 || active >= count {
        return Err(BAD.into());
    }
    let mut regions = vec![];
    let mut remaining = 16_000_000;
    for _ in 0..count {
        let [x, y, w, h] = [num(&mut f)?, num(&mut f)?, num(&mut f)?, num(&mut f)?];
        if w == 0 || h == 0 || w > m.w || h > m.h || x > m.w - w || y > m.h - h {
            return Err(BAD.into());
        }
        let [fill, white, opacity, feather, custom] = bytes(&mut f)?;
        if fill > 1 + ai as u8
            || white > 1
            || custom > 1
            || !(1..=90).contains(&opacity)
            || feather > 32
        {
            return Err(BAD.into());
        }
        let color = bytes(&mut f)?;
        let treatment = Some(Treatment {
            ai: fill == 2,
            fill: fill == 1,
            white: white != 0,
            opacity,
            feather,
            rgb: (custom != 0).then_some(color),
        });
        let mut motion = crate::selection::Motion::default();
        if dynamic {
            let duration = crate::selection::ms(m.duration);
            motion.start = num(&mut f)?;
            let end = num(&mut f)?;
            motion.end = (end != u32::MAX).then_some(end);
            let count = num(&mut f)? as usize;
            let [temporal] = bytes(&mut f)?;
            if count > crate::selection::MAX_KEYS
                || temporal > 1 + (fusion && fill == 2) as u8
                || motion.start >= end
            {
                return Err(BAD.into());
            }
            if m.still || motion.start >= duration || motion.end.is_some_and(|t| t > duration) {
                return Err("Profile timing exceeds the current video".into());
            }
            motion.temporal = temporal != 0;
            motion.fusion = temporal == 2;
            if plates {
                let t = num(&mut f)?;
                if t != u32::MAX {
                    if t >= duration || motion.temporal || fill != 1 {
                        return Err("Invalid clean frame for this video".into());
                    }
                    motion.reference = Some(t);
                }
            }
            let extra = if aligned { num(&mut f)? as usize } else { 0 };
            if extra > crate::selection::MAX_KEYS || (extra > 0 && motion.reference.is_none()) {
                return Err(BAD.into());
            }
            let matrices = if warped { num(&mut f)? as usize } else { 0 };
            if matrices > crate::selection::MAX_KEYS || (matrices > 0 && extra == 0) {
                return Err(BAD.into());
            }
            let (vertical, projection) = if projective {
                (num(&mut f)? as usize, num(&mut f)? as usize)
            } else {
                (0, 0)
            };
            if vertical > crate::selection::MAX_KEYS
                || projection > crate::selection::MAX_KEYS
                || (vertical == 0) != (projection == 0)
                || (projection > 0 && matrices == 0)
            {
                return Err(BAD.into());
            }
            if gaps {
                let n = num(&mut f)?;
                if n > 32 {
                    return Err(BAD.into());
                }
                for _ in 0..n {
                    let (a, b) = (num(&mut f)?, num(&mut f)?);
                    if b > duration
                        || motion.gaps.last().is_some_and(|g| g[1] >= a)
                        || !motion.protect(a, b)
                    {
                        return Err(BAD.into());
                    }
                }
            }
            if levels {
                let n = num(&mut f)?;
                if n > 128 {
                    return Err(BAD.into());
                }
                for _ in 0..n {
                    let at = num(&mut f)?;
                    let [value] = bytes(&mut f)?;
                    if at > duration
                        || motion.levels.last().is_some_and(|k| k[0] >= at)
                        || !motion.set_level(at, value as u32)
                    {
                        return Err(BAD.into());
                    }
                }
            }
            if posed {
                let n = num(&mut f)? as usize;
                if n > crate::selection::MAX_KEYS || n > 0 && (fill != 2 || count == 0) {
                    return Err(BAD.into());
                }
                for _ in 0..n {
                    let k = [num(&mut f)?, num(&mut f)?, num(&mut f)?];
                    if k[0] > duration
                        || !(70..=130).contains(&k[1])
                        || k[2] > 180
                        || (!wide && !(45..=135).contains(&k[2]))
                        || motion.poses.last().is_some_and(|p| p[0] >= k[0])
                    {
                        return Err(BAD.into());
                    }
                    Arc::make_mut(&mut motion.poses).push(k);
                }
            }
            for j in 0..count + extra {
                let keys = if j < count {
                    &mut motion.keys
                } else {
                    &mut motion.source_keys
                };
                let key = [num(&mut f)?, num(&mut f)?, num(&mut f)?];
                let unit = if j >= count && matrices > 0 { 256 } else { 1 };
                if key[0] > duration
                    || key[1] / unit > m.w - w
                    || key[2] / unit > m.h - h
                    || keys.last().is_some_and(|k| k[0] >= key[0])
                {
                    return Err(BAD.into());
                }
                Arc::make_mut(keys).push(key);
            }
            for (keys, n) in [
                (&mut motion.warp, matrices),
                (&mut motion.vertical, vertical),
                (&mut motion.perspective, projection),
            ] {
                for _ in 0..n {
                    let k = [num(&mut f)?, num(&mut f)?, num(&mut f)?];
                    if k[0] > duration
                        || keys.last().is_some_and(|p| p[0] >= k[0])
                        || !(75000..=125000).contains(&k[1])
                        || !(75000..=125000).contains(&k[2])
                    {
                        return Err(BAD.into());
                    }
                    Arc::make_mut(keys).push(k);
                }
            }
            if !motion.fits_source(m.w, m.h, w, h) {
                return Err(BAD.into());
            }
        }
        let (a, b) = (num(&mut f)?, num(&mut f)?);
        let pixels = if a == 0 && b == 0 {
            None
        } else {
            if a == 0 || b == 0 || a > m.w || b > m.h || a * b > remaining {
                return Err(BAD.into());
            }
            remaining -= a * b;
            let mut data = vec![0; (a * b) as usize];
            f.read_exact(&mut data).map_err(|_| BAD)?;
            if data.iter().all(|&x| x == 0) {
                return Err(BAD.into());
            }
            Some(Arc::new(Bitmap { w: a, h: b, data }))
        };
        regions.push(Region {
            motion,
            bounds: [x, y, w, h],
            treatment,
            pixels,
        })
    }
    if f.read(&mut [0]).map_err(|_| BAD)? != 0 {
        return Err(BAD.into());
    }
    Ok(Event::Profile(Scene {
        regions,
        active: active as usize,
    }))
}
