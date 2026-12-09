//! Bounded reads for preview and content search.
use std::{fs, io::Read, os::windows::{ffi::OsStrExt, fs::MetadataExt}, path::Path, sync::OnceLock};
use windows::{
    Win32::{Storage::IndexServer::{CHUNK_TEXT, FILTER_S_LAST_TEXT, IFilter,
        IFILTER_INIT_CANON_PARAGRAPHS, IFILTER_INIT_CANON_SPACES, IFILTER_INIT_DISABLE_EMBEDDED, STAT_CHUNK},
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize}},
    core::{HRESULT, IUnknown, Interface, PWSTR},
};
use windows_sys::Win32::{
    Storage::FileSystem::{FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN},
    System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
};

/// Check before opening a file for a preview or reading its contents as part of a scan.
pub fn available(metadata: &fs::Metadata) -> bool {
    const UNAVAILABLE: u32 = FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
    metadata.is_file() && metadata.file_attributes() & UNAVAILABLE == 0
}

/// The zone stream is optional. Files marked as coming from the Internet or a restricted site stay unopened by preview.
pub fn trusted(path: &Path) -> bool {
    let mut stream = path.as_os_str().to_os_string();
    stream.push(":Zone.Identifier");
    match fs::File::open(&stream) {
        Ok(stream) => {
            let mut data = String::new();
            if stream.take(4096).read_to_string(&mut data).is_err() { return false; }
            !data.lines().filter_map(|line| {
                let (key, value) = line.split_once('=')?;
                key.trim().eq_ignore_ascii_case("ZoneId").then(|| value.trim().parse::<u8>().ok()).flatten()
            }).any(|zone| zone >= 3)
        }
        Err(e) => e.kind() == std::io::ErrorKind::NotFound || matches!(e.raw_os_error(), Some(1 | 50 | 123)),
    }
}

fn decode(bytes: &[u8]) -> Option<String> {
    if let Some((big_endian, data)) = bytes.strip_prefix(&[0xff, 0xfe]).map(|b| (false, b))
        .or_else(|| bytes.strip_prefix(&[0xfe, 0xff]).map(|b| (true, b))) {
        let data: Vec<_> = data.chunks_exact(2).map(|v| {
            let pair = [v[0], v[1]];
            if big_endian { u16::from_be_bytes(pair) } else { u16::from_le_bytes(pair) }
        }).collect();
        return Some(String::from_utf16_lossy(&data));
    }
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    if bytes.iter().any(|b| *b < 0x20 && !matches!(b, 9 | 10 | 12 | 13)) { return None; }
    if let Ok(text) = std::str::from_utf8(bytes) { return Some(text.into()); }
    // A bounded read can stop partway through the last UTF-8 character.
    let e = std::str::from_utf8(bytes).unwrap_err();
    if e.error_len().is_none() {
        return std::str::from_utf8(&bytes[..e.valid_up_to()]).ok().map(str::to_owned);
    }
    None
}

fn text_file(path: &Path, limit: usize) -> Option<String> {
    let mut bytes = Vec::new();
    fs::File::open(path).ok()?.take(limit as u64).read_to_end(&mut bytes).ok()?;
    decode(&bytes)
}

pub fn text(path: &Path, limit: usize) -> Option<String> {
    if !fs::symlink_metadata(path).is_ok_and(|m| available(&m) && !m.file_type().is_symlink()) { return None; }
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let filter_document = matches!(extension.as_str(),
        "pdf" | "doc" | "docx" | "docm" | "xls" | "xlsx" | "ppt" | "pptx" | "rtf" | "odt" | "ods" | "odp" | "xps");
    if filter_document {
        return (super::locations::local_drive(path) && trusted(path)).then(|| filtered_text(path, limit)).flatten();
    }
    text_file(path, limit)
}

type LoadFilter = unsafe extern "system" fn(*const u16, *mut std::ffi::c_void, *mut *mut std::ffi::c_void) -> HRESULT;

fn load_filter() -> Option<LoadFilter> {
    static LOADER: OnceLock<Option<LoadFilter>> = OnceLock::new();
    *LOADER.get_or_init(|| unsafe {
        let library = LoadLibraryExW(super::w("query.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if library.is_null() { return None; }
        let function = GetProcAddress(library, c"LoadIFilter".as_ptr().cast())?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, LoadFilter>(function))
    })
}

fn filtered_text(path: &Path, limit: usize) -> Option<String> {
    let load = load_filter()?;
    let init = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if init.is_err() { return None; }
    let result = (|| unsafe {
        let file: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut unknown = std::ptr::null_mut();
        load(file.as_ptr(), std::ptr::null_mut(), &mut unknown).ok().ok()?;
        if unknown.is_null() { return None; }
        let filter = IUnknown::from_raw(unknown).cast::<IFilter>().ok()?;
        let flags = IFILTER_INIT_CANON_SPACES.0 | IFILTER_INIT_CANON_PARAGRAPHS.0 | IFILTER_INIT_DISABLE_EMBEDDED.0;
        let mut output_flags = 0;
        if filter.Init(flags as u32, &[], &mut output_flags) < 0 { return None; }
        let mut out = Vec::new();
        let mut chunk = STAT_CHUNK::default();
        for _ in 0..256 {
            if out.len() >= limit || filter.GetChunk(&mut chunk) < 0 { break; }
            if chunk.flags.0 & CHUNK_TEXT.0 == 0 { continue; }
            if !out.is_empty() { out.push(b'\n' as u16); }
            let mut buffer = [0u16; 1024];
            while out.len() < limit {
                let mut len = ((limit - out.len()).min(buffer.len())) as u32;
                let hr = filter.GetText(&mut len, PWSTR(buffer.as_mut_ptr()));
                if hr < 0 || len == 0 { break; }
                out.extend_from_slice(&buffer[..(len as usize).min(buffer.len())]);
                if hr == FILTER_S_LAST_TEXT.0 { break; }
            }
        }
        (!out.is_empty()).then(|| String::from_utf16_lossy(&out))
    })();
    unsafe { CoUninitialize() };
    result
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn text_preview_recognizes_utf8_and_utf16_and_rejects_binary() {
        assert_eq!(decode(b"\xef\xbb\xbfnotes\n").as_deref(), Some("notes\n"));
        assert_eq!(decode(b"\xff\xfef\0o\0o\0").as_deref(), Some("foo"));
        assert_eq!(decode(b"\xfe\xff\0A").as_deref(), Some("A"));
        assert_eq!(decode(b"caf\xc3").as_deref(), Some("caf"));
        assert!(decode(b"data\0\x16").is_none());
    }
}
