//! Client of the rust-search service (rs.exe --serve): one named pipe per indexed drive. Shared by rs, rs-launcher and topbar,
//! so asking for files never needs a new process.
use std::{
    fs::OpenOptions,
    io::{self, Read, Write},
    os::windows::io::AsRawHandle,
};
use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;

pub fn pipe_name(d: char) -> String {
    format!("\\\\.\\pipe\\rs-search-{d}")
}

/// Letters of all mounted drives. Cheap: no volume is touched, so sleeping disks stay asleep.
pub fn drive_letters() -> Vec<char> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char).collect()
}

/// The SID string of a process's user token ("S-1-5-18" for SYSTEM); None when it cannot be read.
fn process_sid(pid: u32) -> Option<String> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, LocalFree},
        Security::{Authorization::ConvertSidToStringSidW, GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER},
        System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut tok = std::ptr::null_mut();
        let ok = OpenProcessToken(h, TOKEN_QUERY, &mut tok) != 0;
        CloseHandle(h);
        if !ok {
            return None;
        }
        let mut buf = [0u64; 64];
        let mut need = 0u32;
        let ok = GetTokenInformation(tok, TokenUser, buf.as_mut_ptr().cast(), size_of_val(&buf) as u32, &mut need) != 0;
        CloseHandle(tok);
        if !ok {
            return None;
        }
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut s = std::ptr::null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut s) == 0 {
            return None;
        }
        let mut n = 0usize;
        while *s.cast::<u16>().add(n) != 0 {
            n += 1;
        }
        let out = String::from_utf16_lossy(std::slice::from_raw_parts(s.cast::<u16>(), n));
        LocalFree(s as _);
        Some(out)
    }
}

/// The pipe server must be SYSTEM (the boot task) or us: the pipe name is first-come, and while it is held
/// by a pipe another user created first, the real service cannot start and its clients would hand their
/// search words to the squatter and take paths back from it. A same-user squatter gains nothing new (our
/// own rights); anyone else's pipe is refused and reads as "no service".
fn server_trusted(p: &std::fs::File) -> bool {
    use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
    let mut pid = 0u32;
    if unsafe { GetNamedPipeServerProcessId(p.as_raw_handle() as _, &mut pid) } == 0 {
        return false;
    }
    let Some(server) = process_sid(pid) else { return false };
    let Some(mine) = process_sid(std::process::id()) else { return false };
    server == "S-1-5-18" || server == mine
}

/// Asks drive `d`'s service. None = no service for that drive (pipe missing).
pub fn ask(d: char, q: &str) -> Option<io::Result<String>> {
    let mut p = match OpenOptions::new().read(true).write(true).open(pipe_name(d)) {
        Ok(p) => p,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
        Err(e) => return Some(Err(e)),
    };
    if !server_trusted(&p) {
        return None;
    }
    Some((|| {
        p.write_all(q.as_bytes())?;
        let (mut out, mut chunk) = (Vec::new(), [0u8; 1 << 16]);
        loop {
            match p.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => out.extend_from_slice(&chunk[..n]),
                // the server ends its reply by hanging up: BROKEN_PIPE (109) / NOT_CONNECTED (233) is EOF
                Err(e) if matches!(e.raw_os_error(), Some(109 | 233)) => break,
                Err(e) => return Err(e),
            }
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    })())
}

/// Result paths from every drive's service (the "... N more" line dropped). Empty when no service runs.
pub fn ask_all(q: &str) -> Vec<String> {
    drive_letters()
        .into_iter()
        .filter_map(|d| ask(d, q)?.ok())
        .flat_map(|s| s.lines().filter(|l| !l.is_empty() && !l.starts_with("... ")).map(String::from).collect::<Vec<_>>())
        .collect()
}
