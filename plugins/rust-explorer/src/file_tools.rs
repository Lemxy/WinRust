//! Commands backed by the Windows clipboard, shell links, and network dialogs.
use super::*;
use std::os::windows::ffi::OsStrExt;
use windows::{
    Win32::{System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile},
        UI::Shell::{IShellLinkW, ShellLink}},
    core::{Interface, PCWSTR},
};
use windows_sys::Win32::{
    NetworkManagement::WNet::{RESOURCETYPE_DISK, WNetConnectionDialog, WNetDisconnectDialog},
    Storage::FileSystem::MoveFileExW,
    System::{DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock}},
};

pub fn copy_path_label() -> &'static str {
    t!("Копировать как путь", "Copy as path", ja: "パスのコピー", pt: "Copiar como caminho", zh: "复制文件地址")
}

pub fn copy_paths(owner: HWND, paths: &[PathBuf]) -> std::io::Result<()> {
    if paths.is_empty() { return Ok(()); }
    let mut text: Vec<u16> = Vec::new();
    for path in paths {
        if !text.is_empty() { text.extend([13, 10]); }
        text.push(b'"' as u16);
        text.extend(path.as_os_str().encode_wide());
        text.push(b'"' as u16);
    }
    text.push(0);
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(text.as_slice()));
        if memory.is_null() { return Err(std::io::Error::last_os_error()); }
        let data = GlobalLock(memory).cast::<u16>();
        if data.is_null() {
            let error = std::io::Error::last_os_error();
            GlobalFree(memory);
            return Err(error);
        }
        ptr::copy_nonoverlapping(text.as_ptr(), data, text.len());
        GlobalUnlock(memory);
        if OpenClipboard(owner) == 0 {
            let error = std::io::Error::last_os_error();
            GlobalFree(memory);
            return Err(error);
        }
        let format = windows::Win32::System::Ole::CF_UNICODETEXT.0 as u32;
        let saved = EmptyClipboard() != 0 && !SetClipboardData(format, memory).is_null();
        let error = (!saved).then(std::io::Error::last_os_error);
        CloseClipboard();
        if let Some(error) = error { GlobalFree(memory); return Err(error); }
        Ok(())
    }
}

pub fn paste_shortcut_label() -> &'static str {
    t!("Вставить ярлык", "Paste shortcut", ja: "ショートカットの貼り付け", pt: "Colar atalho", zh: "粘贴快捷方式")
}

fn wide(path: &Path) -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() }

pub fn shortcuts(dir: &PathBuf, sources: &[PathBuf]) -> Result<(), String> {
    if locations::is_collection(dir) || sh::is_portable(dir) || zipx::split_zip(dir).is_some() { return Ok(()); }
    for path in sources.iter().filter(|p| p.is_absolute()) {
        write_shortcut(dir, path).map_err(|e| format!("{} — {e}", path.display()))?;
    }
    Ok(())
}

fn write_shortcut(dir: &PathBuf, path: &Path) -> windows::core::Result<()> {
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let name = path.file_name().map_or_else(|| path.to_string_lossy().replace([':', '\\'], ""), |name| name.to_string_lossy().into_owned());
    let name = tf!("{} — ярлык.lnk", "{} - Shortcut.lnk", ja: "{} - ショートカット.lnk", pt: "{} - Atalho.lnk", zh: "{} - 快捷方式.lnk", name);
    let temp = dir.join(format!(".winrust-link-{}-{}.lnk", std::process::id(), SEQ.fetch_add(1, Relaxed)));
    let saved = (|| unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(PCWSTR(wide(path).as_ptr()))?;
        link.cast::<IPersistFile>()?.Save(PCWSTR(wide(&temp).as_ptr()), true)
    })();
    let result = saved.and_then(|()| {
        for _ in 0..8 {
            let dest = jobs::free_name(dir, &name, false);
            if unsafe { MoveFileExW(wide(&temp).as_ptr(), wide(&dest).as_ptr(), 0) } != 0 { return Ok(()); }
            let error = windows::core::Error::from_thread();
            if !matches!(error.code().0 as u32, 0x80070050 | 0x800700b7) { return Err(error); }
        }
        Err(windows::core::HRESULT::from_win32(183).into())
    });
    if result.is_err() { let _ = fs::remove_file(&temp); }
    result
}

pub fn open_network() -> std::io::Result<()> {
    let windows = env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    std::process::Command::new(windows.join("explorer.exe")).arg("shell:NetworkPlacesFolder").spawn().map(drop)
}

pub fn map_drive(owner: HWND, connect: bool) -> std::io::Result<()> {
    let result = unsafe {
        if connect { WNetConnectionDialog(owner, RESOURCETYPE_DISK) }
        else { WNetDisconnectDialog(owner, RESOURCETYPE_DISK) }
    };
    match result {
        0 | 1223 | u32::MAX => Ok(()),
        e => Err(std::io::Error::from_raw_os_error(e as i32)),
    }
}
