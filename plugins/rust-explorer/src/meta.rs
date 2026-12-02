//! Fast header-only media metadata reader for Explorer columns (`Dimensions`, `Date` taken) and attribute formatting.
//! Never decodes images/videos and never reads full media payloads (HDD-safe).

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MediaMeta {
    pub dims: Option<(u32, u32)>,
    pub date_taken: u64, // Windows FILETIME 100 ns ticks; 0 = unavailable
}

const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"];
const VIDEO_EXTS: &[&str] = &["mp4", "mov", "m4v", "mkv", "avi"];

pub fn is_media_ext(name: &str) -> bool {
    let Some((_, ext)) = name.rsplit_once('.') else { return false };
    let e = ext.to_ascii_lowercase();
    IMAGE_EXTS.contains(&e.as_str()) || VIDEO_EXTS.contains(&e.as_str())
}

pub fn probe(path: &Path) -> MediaMeta {
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    let Ok(mut f) = File::open(path) else { return MediaMeta::default() };
    if matches!(ext.as_str(), "mp4" | "mov" | "m4v") {
        return MediaMeta { dims: probe_mp4(&mut f), date_taken: 0 };
    }
    let mut buf = vec![0u8; 64 * 1024];
    let n = f.read(&mut buf).unwrap_or(0);
    buf.truncate(n);
    parse_image(&ext, &buf)
}

pub fn parse_image(ext: &str, d: &[u8]) -> MediaMeta {
    match ext {
        "png" => MediaMeta { dims: parse_png(d), date_taken: 0 },
        "gif" => MediaMeta { dims: parse_gif(d), date_taken: 0 },
        "bmp" => MediaMeta { dims: parse_bmp(d), date_taken: 0 },
        "webp" => MediaMeta { dims: parse_webp(d), date_taken: 0 },
        "jpg" | "jpeg" => parse_jpeg(d),
        "tif" | "tiff" => {
            let (dims, dt) = parse_tiff(d);
            MediaMeta { dims, date_taken: dt }
        }
        _ => MediaMeta::default(),
    }
}

pub fn dims_text(d: Option<(u32, u32)>) -> String {
    match d {
        Some((w, h)) if w > 0 && h > 0 => format!("{w} \u{00D7} {h}"),
        _ => String::new(),
    }
}

pub fn attrs_text(attrs: u32) -> String {
    let mut s = String::with_capacity(6);
    for (bit, ch) in [
        (0x0001, 'R'), // FILE_ATTRIBUTE_READONLY
        (0x0002, 'H'), // FILE_ATTRIBUTE_HIDDEN
        (0x0004, 'S'), // FILE_ATTRIBUTE_SYSTEM
        (0x0020, 'A'), // FILE_ATTRIBUTE_ARCHIVE
        (0x0800, 'C'), // FILE_ATTRIBUTE_COMPRESSED
        (0x4000, 'E'), // FILE_ATTRIBUTE_ENCRYPTED
        (0x0400, 'L'), // FILE_ATTRIBUTE_REPARSE_POINT
    ] {
        if attrs & bit != 0 {
            s.push(ch);
        }
    }
    s
}

fn be16(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}
fn le16(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}
fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}
fn le32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

pub fn parse_png(d: &[u8]) -> Option<(u32, u32)> {
    if d.len() < 24 || &d[..8] != b"\x89PNG\r\n\x1a\n" || &d[12..16] != b"IHDR" {
        return None;
    }
    let (w, h) = (be32(&d[16..20]), be32(&d[20..24]));
    (w > 0 && h > 0).then_some((w, h))
}

pub fn parse_gif(d: &[u8]) -> Option<(u32, u32)> {
    if d.len() < 10 || (&d[..6] != b"GIF87a" && &d[..6] != b"GIF89a") {
        return None;
    }
    let (w, h) = (le16(&d[6..8]) as u32, le16(&d[8..10]) as u32);
    (w > 0 && h > 0).then_some((w, h))
}

pub fn parse_bmp(d: &[u8]) -> Option<(u32, u32)> {
    if d.len() < 26 || &d[..2] != b"BM" {
        return None;
    }
    let dib = le32(&d[14..18]);
    if dib == 12 && d.len() >= 22 {
        let (w, h) = (le16(&d[18..20]) as u32, le16(&d[20..22]) as u32);
        return (w > 0 && h > 0).then_some((w, h));
    }
    let w = i32::from_le_bytes([d[18], d[19], d[20], d[21]]);
    let h = i32::from_le_bytes([d[22], d[23], d[24], d[25]]);
    (w > 0 && h != 0).then_some((w as u32, h.unsigned_abs()))
}

pub fn parse_webp(d: &[u8]) -> Option<(u32, u32)> {
    if d.len() < 30 || &d[..4] != b"RIFF" || &d[8..12] != b"WEBP" {
        return None;
    }
    match &d[12..16] {
        b"VP8X" if d.len() >= 30 => {
            let w = 1 + (d[24] as u32 | (d[25] as u32) << 8 | (d[26] as u32) << 16);
            let h = 1 + (d[27] as u32 | (d[28] as u32) << 8 | (d[29] as u32) << 16);
            Some((w, h))
        }
        b"VP8L" if d.len() >= 25 && d[20] == 0x2F => {
            let b = le32(&d[21..25]);
            let w = 1 + (b & 0x3FFF);
            let h = 1 + ((b >> 14) & 0x3FFF);
            Some((w, h))
        }
        b"VP8 " if d.len() >= 30 && d[23..26] == [0x9D, 0x01, 0x2A] => {
            let w = (le16(&d[26..28]) & 0x3FFF) as u32;
            let h = (le16(&d[28..30]) & 0x3FFF) as u32;
            (w > 0 && h > 0).then_some((w, h))
        }
        _ => None,
    }
}

pub fn parse_jpeg(d: &[u8]) -> MediaMeta {
    let mut meta = MediaMeta::default();
    if d.len() < 4 || d[0] != 0xFF || d[1] != 0xD8 {
        return meta;
    }
    let mut i = 2;
    while i + 3 < d.len() {
        while i < d.len() && d[i] != 0xFF {
            i += 1;
        }
        while i < d.len() && d[i] == 0xFF {
            i += 1;
        }
        if i >= d.len() {
            break;
        }
        let m = d[i];
        i += 1;
        if matches!(m, 0x00 | 0x01 | 0xD0..=0xD9) {
            continue;
        }
        if m == 0xDA || i + 2 > d.len() {
            break; // SOS or truncated
        }
        let seg_len = be16(&d[i..i + 2]) as usize;
        if seg_len < 2 || i + seg_len > d.len() {
            break;
        }
        let seg = &d[i + 2..i + seg_len];
        if m == 0xE1 && seg.len() > 6 && &seg[..6] == b"Exif\0\0" && meta.date_taken == 0 {
            let (_, dt) = parse_tiff(&seg[6..]);
            meta.date_taken = dt;
        } else if matches!(m, 0xC0 | 0xC1 | 0xC2 | 0xC3) && seg.len() >= 5 && meta.dims.is_none() {
            let (h, w) = (be16(&seg[1..3]) as u32, be16(&seg[3..5]) as u32);
            if w > 0 && h > 0 {
                meta.dims = Some((w, h));
            }
        }
        if meta.dims.is_some() && meta.date_taken > 0 {
            break;
        }
        i += seg_len;
    }
    meta
}

/// Parses TIFF/EXIF header: returns (optional image dimensions from IFD0, EXIF DateTimeOriginal FILETIME).
pub fn parse_tiff(d: &[u8]) -> (Option<(u32, u32)>, u64) {
    if d.len() < 8 {
        return (None, 0);
    }
    let le = match &d[..4] {
        b"II\x2a\x00" => true,
        b"MM\x00\x2a" => false,
        _ => return (None, 0),
    };
    let u16_ = |off: usize| -> Option<u16> {
        let b = d.get(off..off + 2)?;
        Some(if le { le16(b) } else { be16(b) })
    };
    let u32_ = |off: usize| -> Option<u32> {
        let b = d.get(off..off + 4)?;
        Some(if le { le32(b) } else { be32(b) })
    };
    let Some(ifd0) = u32_(4).map(|x| x as usize) else { return (None, 0) };
    let (mut w, mut h, mut exif_ifd, mut dt_off) = (None, None, None, None);
    let read_ifd = |off: usize, cb: &mut dyn FnMut(u16, u16, u32, usize)| {
        let Some(cnt) = u16_(off).map(|x| x as usize) else { return };
        for k in 0..cnt.min(128) {
            let e = off + 2 + k * 12;
            let (Some(tag), Some(ty), Some(count), Some(val)) = (u16_(e), u16_(e + 2), u32_(e + 4), u32_(e + 8)) else { break };
            cb(tag, ty, count, if count <= 4 && ty == 3 { e + 8 } else { val as usize });
        }
    };
    let val_int = |ty: u16, e_val: usize| -> Option<u32> {
        match ty {
            3 => u16_(e_val).map(|x| x as u32),
            4 => u32_(e_val),
            _ => None,
        }
    };
    if let Some(cnt) = u16_(ifd0).map(|x| x as usize) {
        for k in 0..cnt.min(128) {
            let e = ifd0 + 2 + k * 12;
            let (Some(tag), Some(ty), Some(_cnt), Some(val)) = (u16_(e), u16_(e + 2), u32_(e + 4), u32_(e + 8)) else { break };
            match tag {
                0x0100 => w = val_int(ty, e + 8),
                0x0101 => h = val_int(ty, e + 8),
                0x8769 => exif_ifd = Some(val as usize),
                0x0132 if dt_off.is_none() => dt_off = Some(val as usize),
                _ => {}
            }
        }
    }
    if let Some(ex) = exif_ifd {
        read_ifd(ex, &mut |tag, _ty, _cnt, val| {
            if tag == 0x9003 {
                dt_off = Some(val);
            }
        });
    }
    let dt = dt_off
        .and_then(|o| d.get(o..o + 19))
        .and_then(|b| std::str::from_utf8(b).ok())
        .and_then(exif_date_to_filetime)
        .unwrap_or(0);
    (w.zip(h).filter(|&(w, h)| w > 0 && h > 0), dt)
}

/// Converts `"YYYY:MM:DD HH:MM:SS"` (local capture time stored in EXIF) to local-adjusted Windows FILETIME ticks.
pub fn exif_date_to_filetime(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b':' || b[7] != b':' || b[10] != b' ' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let num = |a, z| std::str::from_utf8(&b[a..z]).ok()?.parse::<u16>().ok();
    let (yr, mo, dy, hr, mn, sc) = (num(0, 4)?, num(5, 7)?, num(8, 10)?, num(11, 13)?, num(14, 16)?, num(17, 19)?);
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime}};
    let st = SYSTEMTIME { wYear: yr, wMonth: mo, wDayOfWeek: 0, wDay: dy, wHour: hr, wMinute: mn, wSecond: sc, wMilliseconds: 0 };
    let mut utc_st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    let mut ft: FILETIME = unsafe { std::mem::zeroed() };
    unsafe {
        let src_st = if TzSpecificLocalTimeToSystemTime(std::ptr::null(), &st, &mut utc_st) != 0 { &utc_st } else { &st };
        if SystemTimeToFileTime(src_st, &mut ft) == 0 {
            return None;
        }
    }
    Some((ft.dwHighDateTime as u64) << 32 | ft.dwLowDateTime as u64)
}

/// Seeks across top-level MP4/MOV boxes (skipping `mdat` without reading it) to find display track dimensions in `moov/trak/tkhd`.
pub fn probe_mp4(f: &mut File) -> Option<(u32, u32)> {
    let len = f.metadata().ok()?.len();
    let mut pos = 0u64;
    let mut hdr = [0u8; 16];
    let mut steps = 0;
    while pos + 8 <= len && steps < 64 {
        steps += 1;
        f.seek(SeekFrom::Start(pos)).ok()?;
        if f.read_exact(&mut hdr[..8]).is_err() {
            break;
        }
        let sz32 = be32(&hdr[..4]) as u64;
        let typ = [hdr[4], hdr[5], hdr[6], hdr[7]];
        let (box_size, hdr_len) = if sz32 == 1 {
            if pos + 16 > len || f.read_exact(&mut hdr[8..16]).is_err() {
                break;
            }
            (u64::from_be_bytes(hdr[8..16].try_into().ok()?), 16u64)
        } else if sz32 == 0 {
            (len - pos, 8u64)
        } else {
            (sz32, 8u64)
        };
        if box_size < hdr_len {
            break;
        }
        if &typ == b"moov" {
            let cap = (box_size - hdr_len).min(2 * 1024 * 1024) as usize;
            let mut moov = vec![0u8; cap];
            f.read_exact(&mut moov).ok()?;
            return parse_moov_dims(&moov);
        }
        pos = pos.saturating_add(box_size);
    }
    None
}

pub fn parse_moov_dims(moov: &[u8]) -> Option<(u32, u32)> {
    fn walk(d: &[u8]) -> Option<(u32, u32)> {
        let mut i = 0;
        while i + 8 <= d.len() {
            let sz32 = be32(&d[i..i + 4]) as usize;
            let typ = &d[i + 4..i + 8];
            let (sz, hl) = if sz32 == 1 && i + 16 <= d.len() {
                let s = u64::from_be_bytes(d[i + 8..i + 16].try_into().ok()?) as usize;
                (s, 16)
            } else if sz32 == 0 {
                (d.len() - i, 8)
            } else {
                (sz32, 8)
            };
            if sz < hl || i + sz > d.len() {
                break;
            }
            let body = &d[i + hl..i + sz];
            if typ == b"trak" {
                if let Some(dim) = walk(body) {
                    return Some(dim);
                }
            } else if typ == b"tkhd" && body.len() >= 8 {
                let ver = body[0];
                let off = if ver == 1 { 88 } else { 76 }; // 16.16 fixed-point width & height at end of tkhd
                if body.len() >= off + 8 {
                    let w = be32(&body[off..off + 4]) >> 16;
                    let h = be32(&body[off + 4..off + 8]) >> 16;
                    if w > 0 && h > 0 {
                        return Some((w, h));
                    }
                }
            }
            i += sz;
        }
        None
    }
    walk(moov)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_png_gif_bmp_and_webp() {
        let mut png = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&1920u32.to_be_bytes());
        png.extend_from_slice(&1080u32.to_be_bytes());
        assert_eq!(parse_png(&png), Some((1920, 1080)));

        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&640u16.to_le_bytes());
        gif.extend_from_slice(&480u16.to_le_bytes());
        assert_eq!(parse_gif(&gif), Some((640, 480)));

        let mut bmp = vec![0u8; 26];
        bmp[0..2].copy_from_slice(b"BM");
        bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
        bmp[18..22].copy_from_slice(&800i32.to_le_bytes());
        bmp[22..26].copy_from_slice(&(-600i32).to_le_bytes()); // top-down DIB height is negative
        assert_eq!(parse_bmp(&bmp), Some((800, 600)));

        let mut webp = vec![0u8; 30];
        webp[0..4].copy_from_slice(b"RIFF");
        webp[8..16].copy_from_slice(b"WEBPVP8X");
        // (1280 - 1) = 1279 = 0x04FF, (720 - 1) = 719 = 0x02CF
        webp[24..27].copy_from_slice(&[0xFF, 0x04, 0x00]);
        webp[27..30].copy_from_slice(&[0xCF, 0x02, 0x00]);
        assert_eq!(parse_webp(&webp), Some((1280, 720)));
    }

    #[test]
    fn parses_jpeg_sof_and_exif_date() {
        let mut tiff = b"II\x2a\x00".to_vec();
        tiff.extend_from_slice(&8u32.to_le_bytes()); // IFD0 offset = 8
        tiff.extend_from_slice(&1u16.to_le_bytes()); // 1 entry
        // Tag 0x0132 DateTime ASCII len 20 at offset 26
        tiff.extend_from_slice(&0x0132u16.to_le_bytes());
        tiff.extend_from_slice(&2u16.to_le_bytes());
        tiff.extend_from_slice(&20u32.to_le_bytes());
        tiff.extend_from_slice(&26u32.to_le_bytes());
        tiff.extend_from_slice(&0u32.to_le_bytes()); // next IFD
        tiff.extend_from_slice(b"2025:08:14 09:30:00\0");

        let mut jpg = vec![0xFF, 0xD8];
        jpg.extend_from_slice(&[0xFF, 0xE1]);
        jpg.extend_from_slice(&((2 + 6 + tiff.len()) as u16).to_be_bytes());
        jpg.extend_from_slice(b"Exif\0\0");
        jpg.extend_from_slice(&tiff);
        jpg.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 8]);
        jpg.extend_from_slice(&2160u16.to_be_bytes());
        jpg.extend_from_slice(&3840u16.to_be_bytes());
        jpg.extend_from_slice(&[3, 1, 0x11, 0]);
        let m = parse_jpeg(&jpg);
        assert_eq!(m.dims, Some((3840, 2160)));
        assert!(m.date_taken > 0);
    }

    #[test]
    fn parses_mp4_moov_track_dimensions() {
        let mut tkhd = vec![0u8; 84];
        tkhd[76..80].copy_from_slice(&(1280u32 << 16).to_be_bytes());
        tkhd[80..84].copy_from_slice(&(720u32 << 16).to_be_bytes());
        let mut trak = vec![];
        trak.extend_from_slice(&((8 + tkhd.len()) as u32).to_be_bytes());
        trak.extend_from_slice(b"trak");
        let mut box_tkhd = vec![];
        box_tkhd.extend_from_slice(&((8 + tkhd.len()) as u32).to_be_bytes());
        box_tkhd.extend_from_slice(b"tkhd");
        box_tkhd.extend_from_slice(&tkhd);
        // Wrap tkhd inside trak cleanly
        let mut trak_body = box_tkhd;
        let mut full = vec![];
        full.extend_from_slice(&((8 + trak_body.len()) as u32).to_be_bytes());
        full.extend_from_slice(b"trak");
        full.append(&mut trak_body);
        assert_eq!(parse_moov_dims(&full), Some((1280, 720)));
    }

    #[test]
    fn formats_dimensions_and_attributes() {
        assert_eq!(dims_text(None), "");
        assert_eq!(dims_text(Some((0, 100))), "");
        assert_eq!(dims_text(Some((1920, 1080))), "1920 \u{00D7} 1080");
        assert_eq!(attrs_text(0x01 | 0x02 | 0x20), "RHA");
        assert_eq!(attrs_text(0), "");
    }
}
