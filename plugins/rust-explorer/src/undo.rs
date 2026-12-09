//! Per-window history for renames and empty folders created in this window.
use std::{cell::RefCell, fs, io, os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle}, path::{Path, PathBuf}};
use windows_sys::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, GetFileInformationByHandle,
    MoveFileExW};

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Identity { volume: u32, index: u64 }

pub fn identity(path: &Path) -> io::Result<Identity> {
    let file = fs::OpenOptions::new().access_mode(0).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 { return Err(io::Error::last_os_error()); }
    let index = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
    if index == 0 { return Err(io::Error::other("This file system did not return a file identifier.")); }
    Ok(Identity { volume: info.dwVolumeSerialNumber, index })
}

#[derive(Clone)]
enum Edit {
    Rename { before: PathBuf, after: PathBuf, id: Identity },
    Folder { path: PathBuf, id: Identity },
}

#[derive(Default)]
struct History { undo: Vec<Edit>, redo: Vec<Edit> }

thread_local! {
    static HISTORY: RefCell<History> = RefCell::new(History::default());
}

fn record(edit: Edit) {
    HISTORY.with_borrow_mut(|h| {
        if h.undo.len() >= 32 { h.undo.remove(0); }
        h.undo.push(edit);
        h.redo.clear();
    });
}

pub fn renamed(before: PathBuf, after: PathBuf, id: Identity) {
    if identity(&after).is_ok_and(|current| current == id) { record(Edit::Rename { before, after, id }); }
}

pub fn folder_created(path: PathBuf) {
    if let Ok(id) = identity(&path) { record(Edit::Folder { path, id }); }
}

pub fn available(redo: bool) -> bool {
    HISTORY.with_borrow(|h| if redo { !h.redo.is_empty() } else { !h.undo.is_empty() })
}

fn require_same(path: &Path, id: Identity) -> io::Result<()> {
    if identity(path)? == id { Ok(()) }
    else { Err(io::Error::other(format!("{} now refers to a different item.", path.display()))) }
}

fn move_without_replacing(from: &Path, to: &Path) -> io::Result<()> {
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    if unsafe { MoveFileExW(wide(from).as_ptr(), wide(to).as_ptr(), 0) } != 0 { Ok(()) }
    else { Err(io::Error::last_os_error()) }
}

pub fn apply(redo: bool) -> io::Result<()> {
    let Some(mut edit) = HISTORY.with_borrow(|h| if redo { h.redo.last().cloned() } else { h.undo.last().cloned() }) else { return Ok(()) };
    let mut replacement = None;
    let mut recordable = true;
    match &mut edit {
        Edit::Rename { before, after, id } => {
            let (from, to) = if redo { (before, after) } else { (after, before) };
            require_same(from, *id)?;
            move_without_replacing(from, to)?;
        }
        Edit::Folder { path, id } => {
            if redo {
                fs::create_dir(&path)?;
                // Creating the folder again gives it a new identity.
                if let Ok(new) = identity(path) { replacement = Some((*id, new)); *id = new; }
                else { recordable = false; }
            } else {
                require_same(path, *id)?;
                fs::remove_dir(path)?; // fails if the folder has any children
            }
        }
    }
    HISTORY.with_borrow_mut(|h| {
        if redo { h.redo.pop(); if recordable { h.undo.push(edit); } }
        else { h.undo.pop(); h.redo.push(edit); }
        if let Some((old, new)) = replacement {
            for edit in h.redo.iter_mut().chain(h.undo.iter_mut()) {
                if let Edit::Rename { id, .. } = edit && *id == old { *id = new; }
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_never_replace_another_file_or_remove_a_nonempty_folder() {
        let dir = std::env::temp_dir().join(format!("wr-history-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let before = dir.join("before.txt");
        let after = dir.join("after.txt");
        fs::write(&before, "an original file").unwrap();
        let id = identity(&before).unwrap();
        fs::rename(&before, &after).unwrap();
        renamed(before.clone(), after.clone(), id);
        fs::write(&before, "different file").unwrap();
        assert!(apply(false).is_err());
        assert_eq!(fs::read_to_string(&before).unwrap(), "different file");
        fs::remove_file(&before).unwrap();
        apply(false).unwrap();
        assert!(!after.exists());
        apply(true).unwrap();
        assert_eq!(fs::read_to_string(&after).unwrap(), "an original file");

        let folder = dir.join("new");
        fs::create_dir(&folder).unwrap();
        folder_created(folder.clone());
        fs::write(folder.join("data"), "keep this").unwrap();
        assert!(apply(false).is_err());
        fs::remove_file(folder.join("data")).unwrap();
        apply(false).unwrap();
        assert!(!folder.exists());
        apply(true).unwrap();
        assert!(folder.exists());
        let _ = fs::remove_dir_all(dir);
    }
}
