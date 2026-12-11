//! After taskkill, Windows or a scanner may still hold the executable for a few seconds.
use std::{fs, io, path::Path, thread, time::Duration};

fn retry_after_kill(mut op: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for _ in 0..30 {
        match op() {
            // ERROR_ACCESS_DENIED or ERROR_SHARING_VIOLATION
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) => thread::sleep(Duration::from_millis(200)),
            result => return result,
        }
    }
    op()
}

pub(crate) fn put(src: &Path, dst: &Path) -> Result<(), String> {
    retry_after_kill(|| fs::copy(src, dst).map(|_| ())).map_err(|e| format!("{}: {e}", dst.display()))
}

pub(crate) fn remove_tool_dir(dir: &Path) -> Result<(), String> {
    match retry_after_kill(|| fs::remove_dir_all(dir)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound && matches!(dir.try_exists(), Ok(false)) => Ok(()),
        Err(e) => Err(format!("{}: {e}", dir.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_only_handle_errors() {
        let mut errors = [5, 32, 87].into_iter();
        let result = retry_after_kill(|| Err(io::Error::from_raw_os_error(errors.next().unwrap())));
        assert_eq!(result.unwrap_err().raw_os_error(), Some(87));
    }

    #[cfg(windows)]
    #[test]
    fn removes_tool_after_handle_release_and_allows_repeat_removal() {
        use std::os::windows::fs::OpenOptionsExt;

        let dir = std::env::temp_dir().join(format!("winrust-remove-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let exe = dir.join("tool.exe");
        let src = dir.join("payload");
        fs::write(&src, b"test").unwrap();
        put(&src, &exe).unwrap();
        let handle = fs::OpenOptions::new().read(true).share_mode(0).open(&exe).unwrap();
        let release = thread::spawn(move || {
            thread::sleep(Duration::from_millis(450));
            drop(handle);
        });
        let result = remove_tool_dir(&dir);
        release.join().unwrap();
        result.unwrap();
        assert!(!dir.try_exists().unwrap());
        remove_tool_dir(&dir).unwrap();
    }
}
