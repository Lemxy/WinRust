//! Archive formats serviced by the Windows copy of bsdtar.
use std::{env, fs, io::{self, Read}, os::windows::process::CommandExt, path::{Path, PathBuf},
    process::{Command, Stdio}, thread, time::Duration};

#[derive(Clone, Copy)]
pub enum Format { SevenZip, Tar, TarGzip }

impl Format {
    pub fn extension(self) -> &'static str {
        match self { Self::SevenZip => "7z", Self::Tar => "tar", Self::TarGzip => "tar.gz" }
    }
}

fn executable() -> Option<PathBuf> {
    let root = env::var_os("SystemRoot").map(PathBuf::from)?;
    let exe = root.join(r"System32\tar.exe");
    exe.is_file().then_some(exe)
}

pub fn available() -> bool { executable().is_some() }

pub fn handles(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    [".rar", ".tar", ".tgz", ".gz", ".tbz", ".tbz2", ".bz2", ".txz", ".xz", ".zst", ".tzst", ".lzh", ".cab"]
        .iter().any(|ext| name.ends_with(ext))
}

pub fn directory_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let lower = name.to_lowercase();
    for extension in [".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst"] {
        if lower.ends_with(extension) { return name[..name.len() - extension.len()].to_string(); }
    }
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

fn command() -> Result<Command, String> {
    let Some(exe) = executable() else {
        return Err("Windows tar.exe is unavailable.".into());
    };
    let mut command = Command::new(exe);
    command.creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    Ok(command)
}

fn run(mut command: Command, cancelled: impl Fn() -> bool) -> Result<(), String> {
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let Some(stderr) = child.stderr.take() else { return Err("Could not read archive diagnostics.".into()) };
    let diagnostics = thread::spawn(move || {
        let mut stderr = stderr;
        let mut bytes = Vec::new();
        let _ = stderr.by_ref().take(8192).read_to_end(&mut bytes);
        let _ = io::copy(&mut stderr, &mut io::sink());
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let result = loop {
        if cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            break Err("Archive operation cancelled.".to_string());
        }
        match child.try_wait() {
            Ok(Some(status)) => break if status.success() { Ok(()) } else { Err(format!("Archive tool exited with {status}")) },
            Ok(None) => thread::sleep(Duration::from_millis(45)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(e.to_string());
            }
        }
    };
    let stderr = diagnostics.join().unwrap_or_default();
    result.map_err(|e| if stderr.trim().is_empty() { e } else { stderr.trim().into() })
}

/// The destination is created exclusively by the caller. Leave bsdtar's secure path checks enabled.
pub fn extract(archive: &Path, out: &Path, cancelled: impl Fn() -> bool) -> Result<(), String> {
    let mut command = command()?;
    if fs::read_dir(out).map_err(|e| e.to_string())?.next().is_some() {
        return Err("The extraction directory must be empty.".into());
    }
    command.arg("-xf").arg(archive).arg("-C").arg(out).args(["--no-same-owner", "--no-same-permissions"]);
    run(command, cancelled)
}

pub fn create(paths: &[PathBuf], destination: &Path, format: Format, cancelled: impl Fn() -> bool) -> Result<(), String> {
    let Some(dir) = paths.first().and_then(|p| p.parent()) else { return Err("Select files or folders to compress.".into()) };
    let mut command = command()?;
    match format {
        Format::SevenZip => { command.arg("-cf").arg(destination).arg("--format=7zip"); }
        Format::Tar => { command.arg("-cf").arg(destination); }
        Format::TarGzip => { command.arg("-czf").arg(destination); }
    }
    command.arg("-C").arg(dir).arg("--");
    for path in paths {
        let name = path.file_name().filter(|_| path.parent() == Some(dir))
            .ok_or("To create this archive, select items from the same folder.")?;
        // A leading ./ prevents a filename from being read as a flag or an @archive operand.
        command.arg(Path::new(".").join(name));
    }
    run(command, cancelled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_archive_extensions_and_compound_names() {
        for name in ["photo.RAR", "report.TAR.GZ", "db.tar.xz", "logs.tzst", "driver.cab"] {
            assert!(handles(Path::new(name)));
        }
        assert!(!handles(Path::new("report.tar.gz.exe")));
        assert_eq!(directory_name(Path::new("Report.TAR.GZ")), "Report");
    }
}
