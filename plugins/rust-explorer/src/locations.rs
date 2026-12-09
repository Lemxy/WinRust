//! File manager locations that collect files and folders from several paths.
use super::*;
use std::collections::HashSet;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::HWND as ComHwnd,
    System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ, CoTaskMemFree},
    UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Libraries,
        FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Recent, FOLDERID_Videos, IShellLibrary,
        IShellItem, IShellItemArray, IShellLinkW, LFF_FORCEFILESYSTEM, LMD_DEFAULT,
        SHCreateItemFromParsingName, SHShowManageLibraryUI, SIGDN_FILESYSPATH, SLGP_RAWPATH,
        ShellLibrary, ShellLink},
};
use windows::core::{GUID, Interface, PCWSTR};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Home,
    Favorites,
    Recent,
    ThisPc,
    Gallery,
    Libraries,
    Library(u8),
}

const MAIN: [Place; 6] = [Place::Home, Place::Favorites, Place::Recent, Place::ThisPc, Place::Gallery, Place::Libraries];

impl Place {
    fn id(self) -> &'static str {
        match self {
            Self::Home => "winrust:home",
            Self::Favorites => "winrust:favorites",
            Self::Recent => "winrust:recent",
            Self::ThisPc => "winrust:computer",
            Self::Gallery => "winrust:gallery",
            Self::Libraries => "winrust:libraries",
            Self::Library(n) => ["winrust:documents", "winrust:music", "winrust:pictures", "winrust:videos"][n as usize],
        }
    }

    pub fn path(self) -> PathBuf { PathBuf::from(self.id()) }

    pub fn title(self) -> &'static str {
        match self {
            Self::Home => t!("Главная", "Home", ja: "ホーム", pt: "Início", zh: "主页"),
            Self::Favorites => t!("Избранное", "Favorites", ja: "お気に入り", pt: "Favoritos", zh: "收藏"),
            Self::Recent => t!("Недавние", "Recent files", ja: "最近使ったファイル", pt: "Arquivos recentes", zh: "最近使用的文件"),
            Self::ThisPc => t!("Этот компьютер", "This PC", ja: "PC", pt: "Este Computador", zh: "此电脑"),
            Self::Gallery => t!("Галерея", "Gallery", ja: "ギャラリー", pt: "Galeria", zh: "图库"),
            Self::Libraries => t!("Библиотеки", "Libraries", ja: "ライブラリ", pt: "Bibliotecas", zh: "库"),
            Self::Library(n) => known_labels()[n as usize],
        }
    }
}

pub fn place(path: &Path) -> Option<Place> {
    MAIN.into_iter().chain((0..4).map(Place::Library)).find(|p| path.as_os_str() == p.id())
}

pub fn from_address(value: &str) -> Option<PathBuf> {
    MAIN.into_iter().find(|p| value.eq_ignore_ascii_case(p.title()) || value.eq_ignore_ascii_case(p.id())).map(Place::path)
}

pub fn is_library(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("library-ms"))
}

pub fn is_collection(path: &Path) -> bool { place(path).is_some() || is_library(path) }

pub fn parent(path: &Path) -> Option<PathBuf> {
    match place(path) {
        Some(Place::Library(_)) => Some(Place::Libraries.path()),
        Some(Place::Home) => None,
        Some(_) => Some(Place::Home.path()),
        None if is_library(path) => Some(Place::Libraries.path()),
        None => path.parent().map(Path::to_path_buf).or_else(|| path.has_root().then(|| Place::ThisPc.path())),
    }
}

/// A row may hold an absolute path or a named location as well as a name relative to the current folder.
pub fn row_path(folder: &Path, name: &str) -> PathBuf {
    let path = Path::new(name);
    if place(path).is_some() { path.to_path_buf() } else { folder.join(path) }
}

pub fn name(path: &Path) -> Option<String> {
    if let Some(p) = place(path) { Some(p.title().into()) }
    else if is_library(path) { path.file_stem().map(|s| s.to_string_lossy().into_owned()) }
    else { None }
}

pub fn state_file(name: &str) -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").or_else(|| env::var_os("APPDATA")).unwrap_or_else(|| env::temp_dir().into()))
        .join("WinRust").join(name)
}

pub fn startup_marker() -> PathBuf { state_file("explorer-start-this-pc") }
pub fn recent_marker() -> PathBuf { state_file("explorer-hide-recent") }

pub fn startup() -> PathBuf {
    if startup_marker().exists() { Place::ThisPc.path() } else { Place::Home.path() }
}

fn favorites_file() -> PathBuf { state_file("explorer-favorites.txt") }
fn recent_file() -> PathBuf { state_file("explorer-recent.txt") }
fn excluded_file() -> PathBuf { state_file("explorer-recent-excluded.txt") }

fn read_paths(file: &Path) -> Vec<PathBuf> {
    fs::read_to_string(file).unwrap_or_default().lines()
        .map(PathBuf::from).filter(|p| p.is_absolute()).collect()
}

fn key(path: &Path) -> String { path.as_os_str().to_string_lossy().to_lowercase() }

/// Serialize changes from multiple Explorer windows, then replace the file in one operation.
fn change_paths(file: &Path, edit: impl FnOnce(&mut Vec<PathBuf>)) -> io::Result<()> {
    if let Some(dir) = file.parent() { fs::create_dir_all(dir)?; }
    let _lock = fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(file.with_extension("lock"))?;
    _lock.lock()?;
    let mut paths = read_paths(file);
    edit(&mut paths);
    let text: Vec<_> = paths.iter().map(|p| p.as_os_str().to_string_lossy()).collect();
    let temp = file.with_extension("tmp");
    fs::write(&temp, text.join("\n"))?;
    fs::rename(temp, file)
}

pub fn favorites() -> Vec<PathBuf> { read_paths(&favorites_file()) }

pub fn toggle_favorite(path: &Path) -> io::Result<()> {
    let id = key(path);
    change_paths(&favorites_file(), |paths| {
        if let Some(i) = paths.iter().position(|p| key(p) == id) { paths.remove(i); }
        else { paths.insert(0, path.to_path_buf()); }
    })
}

pub fn record_opened(path: &Path) {
    if recent_marker().exists() || !path.is_absolute() || is_library(path) { return; }
    let id = key(path);
    let _ = change_paths(&recent_file(), |paths| {
        paths.retain(|p| key(p) != id);
        paths.insert(0, path.to_path_buf());
        paths.truncate(100);
    });
    if read_paths(&excluded_file()).iter().any(|p| key(p) == id) {
        let _ = change_paths(&excluded_file(), |paths| paths.retain(|p| key(p) != id));
    }
}

pub fn remove_recent(path: &Path) -> io::Result<()> {
    let id = key(path);
    change_paths(&recent_file(), |paths| paths.retain(|p| key(p) != id))?;
    change_paths(&excluded_file(), |paths| {
        paths.retain(|p| key(p) != id);
        paths.insert(0, path.to_path_buf());
        paths.truncate(300);
    })
}

pub fn clear_recent() -> io::Result<()> {
    let old = recent();
    change_paths(&recent_file(), Vec::clear)?;
    change_paths(&excluded_file(), |paths| {
        paths.splice(..0, old);
        let mut seen = HashSet::new();
        paths.retain(|p| seen.insert(key(p)));
        paths.truncate(300);
    })
}

fn wide(path: &Path) -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() }

fn recent_link_target(file: &Path) -> Option<PathBuf> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(PCWSTR(wide(file).as_ptr()), STGM_READ).ok()?;
        let mut target = vec![0u16; 32768];
        link.GetPath(&mut target, ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        let end = target.iter().position(|n| *n == 0)?;
        let path = PathBuf::from(std::ffi::OsString::from_wide(&target[..end]));
        path.is_absolute().then_some(path)
    }
}

fn recent() -> Vec<PathBuf> {
    let mut paths = read_paths(&recent_file());
    // Read the Windows Recent folder through its links. GetPath with RAWPATH does not resolve network targets.
    if let Some(folder) = sh::known_dir(&FOLDERID_Recent) {
        let mut links: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten()
            .filter(|e| e.path().extension().is_some_and(|ext| ext.eq_ignore_ascii_case("lnk")))
            .map(|e| (e.metadata().ok().map(|m| m.last_write_time()).unwrap_or(0), e.path()))
            .collect();
        links.sort_unstable_by_key(|(time, _)| std::cmp::Reverse(*time));
        paths.extend(links.into_iter().take(100).filter_map(|(_, p)| recent_link_target(&p)));
    }
    let mut seen: HashSet<_> = read_paths(&excluded_file()).iter().map(|p| key(p)).collect();
    paths.retain(|p| seen.insert(key(p)));
    paths
}

pub fn appears_in_recent(path: &Path) -> bool {
    let id = key(path);
    !recent_marker().exists() && recent().iter().any(|p| key(p) == id)
}

pub fn local_drive(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    let Some(Component::Prefix(p)) = path.components().next() else { return false };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = p.kind() else { return false };
    let root = [letter as u16, b':' as u16, b'\\' as u16, 0];
    matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3 | 5 | 6)
}

pub fn cloud_status(path: &Path, attributes: u32) -> Option<&'static str> {
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_PINNED,
        FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN};
    let path = key(path);
    let in_sync_root = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].iter().filter_map(env::var_os)
        .any(|root| Path::new(&path).starts_with(Path::new(&key(Path::new(&root)))));
    if !in_sync_root { return None; }
    Some(if attributes & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS) != 0 {
        t!("Только в Интернете", "Online-only", ja: "オンラインのみ", pt: "Somente online", zh: "仅联机")
    } else if attributes & FILE_ATTRIBUTE_PINNED != 0 {
        t!("Всегда доступен", "Always available", ja: "常に利用可能", pt: "Sempre disponível", zh: "始终可用")
    } else {
        t!("Доступен на устройстве", "Available on this device", ja: "このデバイスで利用可能", pt: "Disponível neste dispositivo", zh: "在此设备上可用")
    })
}

fn absolute_rows(paths: impl IntoIterator<Item = PathBuf>, folder_hint: bool) -> Vec<Row> {
    let mut seen = HashSet::new();
    paths.into_iter().filter(|p| p.is_absolute() && seen.insert(key(p))).filter_map(|p| {
        // Network paths can be opened on demand. Avoid probing disconnected servers while opening Home.
        if !local_drive(&p) {
            let mut r = row(p.to_string_lossy().into_owned(), None);
            r.dir = folder_hint;
            return Some(r);
        }
        let m = fs::metadata(&p).ok()?;
        Some(row(p.to_string_lossy().into_owned(), Some(&m)))
    }).collect()
}

fn header(label: &str) -> Row {
    let mut r = row(format!("\x01{label}"), None);
    r.hdr = true;
    r
}

fn section(rows: &mut Vec<Row>, title: &str, paths: Vec<Row>) {
    if !paths.is_empty() {
        if !THUMBS.load(Relaxed) { rows.push(header(title)); }
        rows.extend(paths);
    }
}

const KNOWN: [GUID; 4] = [FOLDERID_Documents, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos];

fn known_labels() -> [&'static str; 4] {
    [
        t!("Документы", "Documents", ja: "ドキュメント", pt: "Documentos", zh: "文档"),
        t!("Музыка", "Music", ja: "ミュージック", pt: "Música", zh: "音乐"),
        t!("Изображения", "Pictures", ja: "ピクチャ", pt: "Imagens", zh: "图片"),
        t!("Видео", "Videos", ja: "ビデオ", pt: "Vídeos", zh: "视频"),
    ]
}

fn library_item(path: &Path) -> windows::core::Result<IShellItem> {
    unsafe { SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None) }
}

fn library_folders(path: &Path) -> windows::core::Result<Vec<PathBuf>> {
    unsafe {
        let library: IShellLibrary = CoCreateInstance(&ShellLibrary, None, CLSCTX_INPROC_SERVER)?;
        library.LoadLibraryFromItem(&library_item(path)?, STGM_READ.0)?;
        let folders: IShellItemArray = library.GetFolders(LFF_FORCEFILESYSTEM)?;
        let mut roots = Vec::new();
        for i in 0..folders.GetCount()? {
            let item = folders.GetItemAt(i)?;
            let path = item.GetDisplayName(SIGDN_FILESYSPATH)?;
            let text = path.to_string();
            CoTaskMemFree(Some(path.0.cast()));
            roots.push(PathBuf::from(text?));
        }
        Ok(roots)
    }
}

pub fn manage_library(h: HWND, path: &Path) -> windows::core::Result<()> {
    unsafe { SHShowManageLibraryUI(&library_item(path)?, ComHwnd(h), PCWSTR::null(), PCWSTR::null(), LMD_DEFAULT) }
}

pub fn roots(path: &Path) -> Vec<PathBuf> {
    match place(path) {
        Some(Place::Library(n)) => sh::known_dir(&KNOWN[n as usize]).into_iter().collect(),
        Some(Place::Gallery) => {
            let mut roots: Vec<_> = sh::known_dir(&FOLDERID_Pictures).into_iter().collect();
            for key in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
                if let Some(root) = env::var_os(key).map(|p| PathBuf::from(p).join("Pictures")) {
                    if !roots.contains(&root) && local_drive(&root) { roots.push(root); }
                }
            }
            roots
        }
        Some(Place::ThisPc) => drives().into_iter().filter(|p| local_drive(p)).collect(),
        Some(Place::Home) => env::var_os("USERPROFILE").map(PathBuf::from).into_iter().collect(),
        None if is_library(path) => library_folders(path).unwrap_or_default(),
        None => vec![path.to_path_buf()],
        _ => Vec::new(),
    }
}

pub fn drives() -> Vec<PathBuf> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26).filter(|i| mask & (1 << i) != 0).map(|i| PathBuf::from(format!("{}:\\", (b'A' + i as u8) as char))).collect()
}

fn libraries() -> Vec<Row> {
    let mut rows = Vec::new();
    if let Some(folder) = sh::known_dir(&FOLDERID_Libraries) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten().filter(|e| is_library(&e.path())) {
            let mut r = row(entry.path().to_string_lossy().into_owned(), entry.metadata().ok().as_ref());
            r.dir = true;
            rows.push(r);
        }
    }
    if rows.is_empty() {
        rows.extend((0..4).map(|n| {
            let mut r = row(Place::Library(n).id().into(), None);
            r.dir = true;
            r
        }));
    }
    rows
}

fn files_in_folders(roots: Vec<PathBuf>) -> Vec<Row> {
    let mut paths = Vec::new();
    for folder in roots {
        // Libraries may intentionally include network folders. The folder is listed by its real path.
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let m = entry.metadata().ok();
            if !SHOW_HIDDEN.load(Relaxed) && m.as_ref().is_some_and(|m| m.file_attributes() & 2 != 0) { continue; }
            paths.push(row(entry.path().to_string_lossy().into_owned(), m.as_ref()));
        }
    }
    let mut seen = HashSet::new();
    paths.retain(|p| seen.insert(key(Path::new(&p.name))));
    paths
}

fn gallery() -> Vec<Row> {
    let mut pending = roots(&Place::Gallery.path());
    let until = Instant::now() + Duration::from_millis(350);
    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    'folders: while let Some(path) = pending.pop() {
        if !seen.insert(key(&path)) { continue; }
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            if rows.len() >= 2000 || Instant::now() >= until { break 'folders; }
            let Ok(m) = entry.metadata() else { continue };
            if !SHOW_HIDDEN.load(Relaxed) && m.file_attributes() & 2 != 0 { continue; }
            let path = entry.path();
            if m.is_dir() && m.file_attributes() & 0x400 == 0 { pending.push(path); }
            else if m.is_file() && is_pic(&path) { rows.push(row(path.to_string_lossy().into_owned(), Some(&m))); }
        }
    }
    rows.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.name.cmp(&b.name)));
    rows
}

pub fn rows(path: &Path) -> Option<Vec<Row>> {
    let recent_rows = || if recent_marker().exists() { Vec::new() } else { absolute_rows(recent(), false) };
    let mut rows = match place(path) {
        Some(Place::Home) => {
            let mut rows = Vec::new();
            let folders = ui::pins().into_iter().chain([FOLDERID_Desktop, FOLDERID_Downloads].iter().chain(KNOWN.iter()).filter_map(sh::known_dir)).collect::<Vec<_>>();
            section(&mut rows, t!("Быстрый доступ", "Quick access", ja: "クイック アクセス", pt: "Acesso rápido", zh: "快速访问"), absolute_rows(folders, true));
            section(&mut rows, Place::Favorites.title(), absolute_rows(favorites(), false));
            section(&mut rows, Place::Recent.title(), recent_rows());
            return Some(rows);
        }
        Some(Place::Favorites) => absolute_rows(favorites(), false),
        Some(Place::Recent) => return Some(recent_rows()),
        Some(Place::ThisPc) => return Some(drives().into_iter().map(|p| {
            let mut r = row(p.to_string_lossy().into_owned(), None);
            r.dir = true;
            r
        }).collect()),
        Some(Place::Gallery) => return Some(gallery()),
        Some(Place::Libraries) => libraries(),
        Some(Place::Library(_)) => files_in_folders(roots(path)),
        None if is_library(path) => files_in_folders(library_folders(path).ok()?),
        None => return None,
    };
    sort_rows(&mut rows, SORT_COL.load(Relaxed), SORT_ASC.load(Relaxed));
    add_headers(&mut rows);
    Some(rows)
}
