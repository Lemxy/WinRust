//! Folder and drive search. The UI owns the listing; workers return results for its current request.
use super::*;
use std::cell::Cell;
use std::collections::HashSet;
use std::time::{Duration, Instant};

pub const WM_RESULTS: u32 = WM_APP + 12;
const MAX_RESULTS: usize = 1000;
const MAX_READ: usize = 2 * 1024 * 1024;
const SEARCH_TIME: Duration = Duration::from_secs(12);
static REQUEST: AtomicUsize = AtomicUsize::new(0);
thread_local! { static ALL_DRIVES: Cell<bool> = const { Cell::new(false) }; }

pub fn all_drives() -> bool { ALL_DRIVES.get() }
pub fn set_all_drives(all: bool) { ALL_DRIVES.set(all); }
pub fn cancel() { REQUEST.fetch_add(1, Relaxed); }
pub fn current(number: usize) -> bool { REQUEST.load(Relaxed) == number }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind { File, Folder, Doc, Picture, Music, Video, Archive, App }

impl Kind {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "file" => Self::File, "folder" | "directory" => Self::Folder,
            "document" | "doc" => Self::Doc, "picture" | "image" => Self::Picture,
            "music" | "audio" => Self::Music, "video" => Self::Video,
            "archive" => Self::Archive, "application" | "program" => Self::App,
            _ => return None
        })
    }

    fn matches(self, path: &Path, dir: bool, ext: &str) -> bool {
        match self {
            Self::Folder => dir,
            Self::File => !dir,
            _ if dir => false,
            Self::Doc => matches!(ext, "txt" | "md" | "pdf" | "doc" | "docx" | "rtf" | "csv" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp" | "xps"),
            Self::Picture => is_pic(path) || matches!(ext, "svg" | "ico" | "raw"),
            Self::Music => matches!(ext, "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "wma" | "opus"),
            Self::Video => matches!(ext, "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "mpg" | "mpeg" | "m4v" | "ts"),
            Self::Archive => jobs::is_archive(path) || matches!(ext, "rar" | "tar" | "gz" | "bz2" | "xz" | "tgz" | "zst"),
            Self::App => matches!(ext, "exe" | "msi" | "msix" | "appx" | "bat" | "cmd"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Size { Less(u64), AtMost(u64), Equal(u64), AtLeast(u64), Greater(u64), Range(u64, u64) }

impl Size {
    fn matches(self, bytes: u64) -> bool {
        match self {
            Self::Less(n) => bytes < n, Self::AtMost(n) => bytes <= n, Self::Equal(n) => bytes == n,
            Self::AtLeast(n) => bytes >= n, Self::Greater(n) => bytes > n,
            Self::Range(a, b) => (a..=b).contains(&bytes),
        }
    }
}

fn bytes(text: &str) -> Option<u64> {
    let i = text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len());
    let (number, unit) = text.split_at(i);
    let n: f64 = number.parse().ok()?;
    let multiplier = match unit.trim() {
        "" | "b" => 1u64,
        "k" | "kb" | "kib" => 1 << 10,
        "m" | "mb" | "mib" => 1 << 20,
        "g" | "gb" | "gib" => 1 << 30,
        "t" | "tb" | "tib" => 1 << 40,
        _ => return None,
    };
    let bytes = n * multiplier as f64;
    (bytes.is_finite() && bytes >= 0.0 && bytes < u64::MAX as f64).then_some(bytes as u64)
}

fn size(text: &str) -> Option<Size> {
    if let Some((min, max)) = text.split_once("..") {
        let (min, max) = (bytes(min)?, bytes(max)?);
        return (min <= max).then_some(Size::Range(min, max));
    }
    for (sign, parse) in [(">=", Size::AtLeast as fn(u64) -> Size), ("<=", Size::AtMost),
        (">", Size::Greater), ("<", Size::Less), ("=", Size::Equal)] {
        if let Some(value) = text.strip_prefix(sign) { return bytes(value).map(parse); }
    }
    bytes(text).map(Size::Equal)
}

#[derive(Clone, Copy, Debug)]
enum Date { Bucket(i32), SinceDays(u64), On(u16, u16, u16) }

impl Date {
    fn parse(text: &str) -> Option<Self> {
        use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::SystemTimeToFileTime};
        match text {
            "today" => Some(Self::Bucket(0)), "yesterday" => Some(Self::Bucket(1)),
            "week" => Some(Self::SinceDays(7)), "month" => Some(Self::SinceDays(30)),
            _ => {
                let mut parts = text.split('-').map(str::parse::<u16>);
                let (year, month, day) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
                if parts.next().is_some() { return None; }
                let date = SYSTEMTIME { wYear: year, wMonth: month, wDay: day, ..unsafe { std::mem::zeroed() } };
                let mut ft: FILETIME = unsafe { std::mem::zeroed() };
                (unsafe { SystemTimeToFileTime(&date, &mut ft) } != 0).then_some(Self::On(year, month, day))
            }
        }
    }

    fn matches(self, time: u64, now: u64) -> bool {
        use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, Storage::FileSystem::FileTimeToLocalFileTime, System::Time::FileTimeToSystemTime};
        if time == 0 { return false; }
        match self {
            Self::SinceDays(days) => now.saturating_sub(time) < days * super::DAY as u64,
            _ => {
                let date_at = |time: u64| {
                    let ft = FILETIME { dwLowDateTime: time as u32, dwHighDateTime: (time >> 32) as u32 };
                    unsafe {
                        let mut local: FILETIME = std::mem::zeroed();
                        let mut date: SYSTEMTIME = std::mem::zeroed();
                        if FileTimeToLocalFileTime(&ft, &mut local) == 0 || FileTimeToSystemTime(&local, &mut date) == 0 { return None; }
                        Some((date.wYear, date.wMonth, date.wDay))
                    }
                };
                match self {
                    Self::On(y, m, d) => date_at(time) == Some((y, m, d)),
                    Self::Bucket(n) => date_at(time) == date_at(now.saturating_sub(n as u64 * super::DAY as u64)),
                    Self::SinceDays(_) => unreachable!(),
                }
            }
        }
    }
}

#[derive(Default)]
struct Query {
    names: Vec<String>,
    path: Vec<String>,
    extensions: Vec<String>,
    contents: Vec<String>,
    sizes: Vec<Size>,
    kinds: Vec<Kind>,
    dates: Vec<Date>,
    all: Option<bool>,
}

fn words(text: &str) -> Result<Vec<String>, &'static str> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for c in text.chars() {
        if c == '"' { quoted = !quoted; }
        else if c.is_whitespace() && !quoted {
            if !word.is_empty() { words.push(std::mem::take(&mut word)); }
        } else { word.push(c); }
    }
    if quoted { return Err(t!("Закройте кавычки в запросе", "Close the quote in the search box", ja: "検索語句の引用符を閉じてください", pt: "Feche as aspas na pesquisa", zh: "请闭合搜索框中的引号")); }
    if !word.is_empty() { words.push(word); }
    Ok(words)
}

impl Query {
    fn parse(text: &str) -> Result<Self, &'static str> {
        let mut q = Self::default();
        let invalid = t!("Проверьте значение фильтра", "Check the search filter value", ja: "検索フィルターの値を確認してください", pt: "Verifique o valor do filtro de pesquisa", zh: "请检查搜索筛选器的值");
        for word in words(text)? {
            let word = word.to_lowercase();
            match word.split_once(':') {
                Some(("name", v)) if !v.is_empty() => q.names.push(v.into()),
                Some(("path", v)) if !v.is_empty() => q.path.push(v.into()),
                Some(("ext", v)) if !v.trim_start_matches('.').is_empty() => q.extensions.push(v.trim_start_matches('.').into()),
                Some(("content" | "contents", v)) if !v.is_empty() => q.contents.push(v.into()),
                Some(("kind" | "type", v)) => q.kinds.push(Kind::parse(v).ok_or(invalid)?),
                Some(("size", v)) => q.sizes.push(size(v).ok_or(invalid)?),
                Some(("modified" | "datemodified", v)) => q.dates.push(Date::parse(v).ok_or(invalid)?),
                Some(("scope", "all")) => q.all = Some(true),
                Some(("scope", "folder")) => q.all = Some(false),
                Some(("name" | "path" | "ext" | "contents" | "content" | "scope", _)) => return Err(invalid),
                _ => q.names.push(word),
            }
        }
        Ok(q)
    }

    fn plain_names(&self) -> bool {
        self.path.is_empty() && self.extensions.is_empty() && self.contents.is_empty()
            && self.sizes.is_empty() && self.kinds.is_empty() && self.dates.is_empty() && !self.names.is_empty()
    }

    fn metadata_matches(&self, path: &Path, file: &Row, now: u64) -> bool {
        let ext = path.extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        (self.extensions.is_empty() || (!file.dir && self.extensions.contains(&ext)))
            && (self.kinds.is_empty() || self.kinds.iter().any(|kind| kind.matches(path, file.dir, &ext)))
            && (self.sizes.is_empty() || (!file.dir && self.sizes.iter().all(|size| size.matches(file.size))))
            && self.dates.iter().all(|date| date.matches(file.time, now))
            && (self.path.is_empty() || {
                let path = path.to_string_lossy().to_lowercase();
                self.path.iter().all(|term| path.contains(term))
            })
    }
}

pub struct ResultList {
    pub rows: Vec<Row>,
    pub all: bool,
    pub limited: bool,
    pub flipped: bool,
}

struct Scan {
    id: usize,
    all: bool,
    deadline: Instant,
    now: u64,
    query: Query,
    flipped: Vec<String>,
    seen: HashSet<String>,
    rows: Vec<Row>,
    alternatives: Vec<Row>,
}

impl Scan {
    fn new(id: usize, all: bool, query: Query) -> Self {
        let flipped = if query.plain_names() {
            let flipped: Vec<_> = query.names.iter().map(|name| flip_layout(name)).collect();
            if flipped == query.names { Vec::new() } else { flipped }
        } else { Vec::new() };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let now = 116_444_736_000_000_000 + now.as_secs().saturating_mul(10_000_000);
        Self { id, all, deadline: Instant::now() + SEARCH_TIME, now, query, flipped,
            seen: HashSet::new(), rows: Vec::new(), alternatives: Vec::new() }
    }

    fn stopped(&self) -> bool {
        !current(self.id) || Instant::now() >= self.deadline || self.rows.len() >= MAX_RESULTS
    }

    fn add(&mut self, mut item: Row, path: &Path, real_file: bool) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let matches = self.query.names.iter().all(|q| name.contains(q));
        let alternative = !matches && !self.flipped.is_empty() && self.alternatives.len() < MAX_RESULTS
            && self.flipped.iter().all(|q| name.contains(q));
        if (!matches && !alternative) || !self.query.metadata_matches(path, &item, self.now) { return; }
        if !self.query.contents.is_empty() {
            if item.dir || !real_file { return; }
            let Some(text) = contents::text(path, MAX_READ) else { return };
            let text = text.to_lowercase();
            if !self.query.contents.iter().all(|q| text.contains(q)) { return; }
        }
        let display = path.to_string_lossy().into_owned();
        if !self.seen.insert(display.to_lowercase()) { return; }
        item.name = display;
        if matches { self.rows.push(item); } else { self.alternatives.push(item); }
    }

    fn walk(&mut self, mut folders: Vec<PathBuf>, show_hidden: bool) -> bool {
        let mut visited = HashSet::new();
        folders.reverse();
        while let Some(folder) = folders.pop() {
            if self.stopped() { return true; }
            if !visited.insert(folder.to_string_lossy().to_lowercase()) { continue; }
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                if self.stopped() { return true; }
                let Ok(m) = entry.metadata() else { continue };
                let attributes = m.file_attributes();
                if !show_hidden && attributes & 2 != 0 { continue; }
                let path = entry.path();
                if m.is_dir() && attributes & 0x400 == 0 { folders.push(path.clone()); }
                self.add(row(String::new(), Some(&m)), &path, true);
            }
        }
        false
    }

    fn finish(self, limited: bool) -> ResultList {
        let flipped = self.rows.is_empty() && !self.alternatives.is_empty();
        let rows = if flipped { self.alternatives } else { self.rows };
        ResultList { rows, all: self.all, limited, flipped }
    }
}

pub fn start(h: HWND, dir: PathBuf, text: &str, candidates: Vec<Row>) -> Result<usize, &'static str> {
    let query = Query::parse(text)?;
    let all = query.all.unwrap_or(all_drives() || locations::place(&dir) == Some(locations::Place::ThisPc));
    let base_rows = if all { Vec::new() } else { candidates };
    let id = REQUEST.fetch_add(1, Relaxed) + 1;
    let hwnd = h as isize;
    let show_hidden = SHOW_HIDDEN.load(Relaxed);
    std::thread::spawn(move || {
        let service_terms = query.plain_names().then(|| query.names.join(" "));
        let mut scan = Scan::new(id, all, query);
        let in_archive = zipx::split_zip(&dir).is_some();
        let mut folders = if all { locations::roots(&locations::Place::ThisPc.path()) }
            else if in_archive || sh::is_portable(&dir) { Vec::new() }
            else { locations::roots(&dir) };

        for r in base_rows.into_iter().filter(|r| !r.hdr) {
            if scan.stopped() { break; }
            let p = locations::row_path(&dir, &r.name);
            if locations::place(&p).is_none() { scan.add(r, &p, !in_archive && !sh::is_portable(&p)); }
        }
        // The existing MFT service can answer a whole-drive name search instantly. Walk the
        // drives that have no service instead of treating an unavailable index as an empty drive.
        let mut limited = false;
        if all && let Some(terms) = service_terms {
            folders.retain(|root| {
                if scan.stopped() { return false; }
                let Some(letter) = root.to_string_lossy().chars().next() else { return true };
                let Some(reply) = ask(letter.to_ascii_uppercase(), &terms) else { return true };
                for line in reply.lines() {
                    if scan.stopped() { break; }
                    if line.starts_with("... ") { limited = true; continue; }
                    let path = Path::new(line);
                    if !path.is_absolute() { continue; }
                    let Ok(m) = fs::metadata(path) else { continue };
                    if show_hidden || m.file_attributes() & 2 == 0 { scan.add(row(String::new(), Some(&m)), path, true); }
                }
                false
            });
        }
        let limited = scan.walk(folders, show_hidden) || limited || scan.stopped();
        if !current(id) { return; }
        let result = Box::into_raw(Box::new(scan.finish(limited)));
        unsafe {
            if PostMessageW(hwnd as HWND, WM_RESULTS, id, result as LPARAM) == 0 { drop(Box::from_raw(result)); }
        }
    });
    Ok(id)
}

#[cfg(test)]
pub(crate) fn test_scan(folder: &Path, text: &str) -> ResultList {
    let mut scan = Scan::new(REQUEST.load(Relaxed), false, Query::parse(text).unwrap());
    let limited = scan.walk(vec![folder.to_path_buf()], false);
    scan.finish(limited)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_content_and_typed_filters_are_independent() {
        let query = Query::parse(r#"budget ext:PDF content:"Quarterly report" size:>=2MB kind:document scope:all"#).unwrap();
        assert_eq!(query.names, ["budget"]);
        assert_eq!(query.extensions, ["pdf"]);
        assert_eq!(query.contents, ["quarterly report"]);
        assert_eq!(query.all, Some(true));
        assert!(!query.sizes[0].matches(2_097_151));
        assert!(query.sizes[0].matches(2_097_152));
        assert!(query.kinds[0].matches(Path::new("report.pdf"), false, "pdf"));
    }

    #[test]
    fn invalid_search_filters_and_unclosed_quotes_are_reported() {
        for query in ["size:10QQ", "kind:invalid", "content:", "modified:2026-02-31", "scope:any", "name:\"report"] {
            assert!(Query::parse(query).is_err(), "{query}");
        }
    }
}
