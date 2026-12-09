//! Watch the displayed local folder without tying up the window thread.
use super::*;
use windows_sys::Win32::{
    Storage::FileSystem::{FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_DIR_NAME,
        FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
        FindFirstChangeNotificationW, FindNextChangeNotification, FindCloseChangeNotification},
    System::Threading::WaitForSingleObject,
};

pub const WM_CHANGED: u32 = WM_APP + 13;
pub const TIMER: usize = 7;
static GENERATION: AtomicUsize = AtomicUsize::new(0);
thread_local! { static PATH: RefCell<Option<PathBuf>> = const { RefCell::new(None) }; }

pub fn stop() {
    PATH.replace(None);
    GENERATION.fetch_add(1, Relaxed);
}

pub fn current(generation: usize) -> bool { GENERATION.load(Relaxed) == generation }

pub fn follow(h: HWND, path: &Path) {
    let folder = (!locations::is_collection(path) && zipx::split_zip(path).is_none() && locations::local_drive(path)).then(|| path.to_path_buf());
    if PATH.with_borrow(|current| *current == folder) { return; }
    unsafe { KillTimer(h, TIMER); }
    let generation = GENERATION.fetch_add(1, Relaxed) + 1;
    PATH.replace(folder.clone());
    let Some(folder) = folder else { return };
    let hwnd = h as isize;
    std::thread::spawn(move || unsafe {
        let flags = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME |
            FILE_NOTIFY_CHANGE_ATTRIBUTES | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE;
        let notice = FindFirstChangeNotificationW(w(&folder.to_string_lossy()).as_ptr(), 0, flags);
        if notice == INVALID_HANDLE_VALUE { return; }
        while current(generation) {
            match WaitForSingleObject(notice, 300) {
                WAIT_OBJECT_0 => {
                    if !current(generation) || PostMessageW(hwnd as HWND, WM_CHANGED, generation, 0) == 0 { break; }
                    if FindNextChangeNotification(notice) == 0 { break; }
                }
                WAIT_TIMEOUT => {}
                _ => break,
            }
        }
        FindCloseChangeNotification(notice);
    });
}

pub unsafe fn refresh(h: HWND) {
    let (list, dir, selected) = selected();
    // KillTimer leaves timer messages that were already queued. Ignore one after leaving the watched folder.
    if !PATH.with_borrow(|watched| watched.as_deref() == Some(dir.as_path())) { return; }
    let focus = unsafe { GetFocus() };
    let entering_path_or_search = ST.with_borrow(|s| focus == s.edit || focus == s.search);
    if entering_path_or_search || put(list, LVM_GETEDITCONTROL, 0, 0) != 0 {
        unsafe { SetTimer(h, TIMER, 180, None); }
        return;
    }
    if jobs::busy() || ST.with_borrow(|s| s.query.is_some()) { return; }
    if !dir.is_dir() {
        if let Some(parent) = locations::parent(&dir) { load(h, parent); }
        return;
    }
    load(h, dir.clone());
    if selected.is_empty() { return; }
    let indices = ST.with_borrow(|s| {
        let selected: std::collections::HashSet<_> = selected.iter().collect();
        s.rows.iter().enumerate().filter_map(|(i, row)| {
            (!row.hdr && selected.contains(&locations::row_path(&dir, &row.name))).then_some(i)
        }).collect::<Vec<_>>()
    });
    let mut item: LVITEMW = unsafe { std::mem::zeroed() };
    item.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
    for (n, i) in indices.into_iter().enumerate() {
        item.state = LVIS_SELECTED | if n == 0 { LVIS_FOCUSED } else { 0 };
        put(list, LVM_SETITEMSTATE, i, &item as *const _ as isize);
    }
}
