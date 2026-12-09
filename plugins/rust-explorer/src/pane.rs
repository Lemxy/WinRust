//! Docked file information and preview. Expensive reads run off the UI thread.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::cell::Cell;
use std::sync::atomic::AtomicUsize;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;

const WM_RESULT: u32 = WM_APP + 21;
const UPDATE_TIMER: usize = 1;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode { Hidden, Details, Preview }

enum Body {
    Hint(&'static str),
    Text(String),
    Bitmap(isize),
}

impl Drop for Body {
    fn drop(&mut self) {
        if let Self::Bitmap(bmp) = self { unsafe { DeleteObject(*bmp as _) }; }
    }
}

struct Pane {
    mode: Mode,
    hwnd: HWND,
    edit: HWND,
    font: isize,
    brush: Option<(isize, u32)>,
    heading: String,
    body: Body,
}

static REQUEST: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static PANE: RefCell<Option<Pane>> = const { RefCell::new(None) };
    static SHOWN: Cell<bool> = const { Cell::new(false) };
}

fn mode_file() -> PathBuf { locations::state_file("explorer-pane.txt") }

pub fn details_label() -> &'static str {
    t!("Область сведений", "Details pane", ja: "詳細ウィンドウ", pt: "Painel de detalhes", zh: "详细信息窗格")
}

pub fn preview_label() -> &'static str {
    t!("Область просмотра", "Preview pane", ja: "プレビュー ウィンドウ", pt: "Painel de visualização", zh: "预览窗格")
}

pub fn mode() -> Mode {
    PANE.with_borrow(|p| p.as_ref().map_or(Mode::Hidden, |p| p.mode))
}

pub unsafe fn init(parent: HWND, inst: HINSTANCE) {
    let class = w("RxInfoPane");
    let mut wc: WNDCLASSW = std::mem::zeroed();
    wc.lpfnWndProc = Some(proc);
    wc.hInstance = inst;
    wc.hCursor = LoadCursorW(ptr::null_mut(), IDC_ARROW);
    wc.lpszClassName = class.as_ptr();
    RegisterClassW(&wc);
    let hwnd = CreateWindowExW(0, class.as_ptr(), ptr::null(), WS_CHILD | WS_CLIPCHILDREN,
        0, 0, 0, 0, parent, ptr::null_mut(), inst, ptr::null());
    if hwnd.is_null() { return; }
    let style = WS_CHILD | WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY) as u32;
    let edit = CreateWindowExW(0, w("EDIT").as_ptr(), ptr::null(), style,
        0, 0, 0, 0, hwnd, ptr::null_mut(), inst, ptr::null());
    let font = ui::font(13, 400, ui::ui_face());
    put(edit, WM_SETFONT, font as usize, 0);
    let mode = match fs::read_to_string(mode_file()).ok().as_deref() {
        Some("details") => Mode::Details,
        Some("preview") => Mode::Preview,
        _ => Mode::Hidden,
    };
    PANE.replace(Some(Pane { mode, hwnd, edit, font, brush: None, heading: String::new(), body: Body::Hint("") }));
}

pub fn toggle(parent: HWND, requested: Mode) {
    let value = PANE.with_borrow_mut(|p| {
        let pane = p.as_mut()?;
        pane.mode = if pane.mode == requested { Mode::Hidden } else { requested };
        Some(match pane.mode { Mode::Details => "details", Mode::Preview => "preview", Mode::Hidden => "hidden" })
    });
    if let Some(value) = value {
        let file = mode_file();
        if let Some(dir) = file.parent() { let _ = fs::create_dir_all(dir); }
        let _ = fs::write(file, value);
        unsafe {
            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(parent, &mut rect);
            ui::layout_children(rect.right, rect.bottom);
        }
        changed();
    }
}

pub fn width(client: i32) -> i32 {
    if mode() == Mode::Hidden { 0 } else { (client / 3).clamp(ui::sc(174), ui::sc(294)) }
}

pub unsafe fn resize(x: i32, y: i32, width: i32, height: i32) {
    let Some(hwnd) = PANE.with_borrow(|p| p.as_ref().map(|p| p.hwnd)) else { return };
    let visible = width > 0 && height > 0;
    let changed_visibility = SHOWN.replace(visible) != visible;
    if visible { MoveWindow(hwnd, x, y, width, height, 1); }
    if changed_visibility {
        ShowWindow(hwnd, if visible { SW_SHOWNA } else { SW_HIDE });
        if visible { changed(); } else { REQUEST.fetch_add(1, Relaxed); KillTimer(hwnd, UPDATE_TIMER); }
    }
}

pub fn changed() {
    if !SHOWN.get() { return; }
    REQUEST.fetch_add(1, Relaxed);
    if let Some(hwnd) = PANE.with_borrow(|p| p.as_ref().map(|p| p.hwnd)) {
        unsafe { SetTimer(hwnd, UPDATE_TIMER, 90, None); }
    }
}

pub fn focus() -> bool {
    let edit = PANE.with_borrow(|p| p.as_ref().map_or(ptr::null_mut(), |p| p.edit));
    if edit.is_null() || !SHOWN.get() || unsafe { IsWindowVisible(edit) } == 0 { return false; }
    unsafe { SetFocus(edit); }
    true
}

pub fn has_focus(focus: HWND) -> bool {
    PANE.with_borrow(|p| p.as_ref().is_some_and(|p| p.hwnd == focus || p.edit == focus))
}

struct Selection {
    name: String,
    path: PathBuf,
    folder: bool,
    bytes: u64,
    modified: u64,
}

fn selection() -> (usize, Option<Selection>) {
    let list = ST.with_borrow(|st| st.list);
    let count = put(list, LVM_GETSELECTEDCOUNT, 0, 0) as usize;
    let index = put(list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
    let selected = usize::try_from(index).ok().and_then(|i| ST.with_borrow(|st| {
        let r = st.rows.get(i).filter(|r| !r.hdr)?;
        Some(Selection {
            name: shown_name(&r.name, false),
            path: locations::row_path(&st.dir, &r.name),
            folder: r.dir,
            bytes: r.size,
            modified: r.time,
        })
    }));
    (count, selected)
}

fn details(s: &Selection) -> String {
    let mut lines = vec![
        t!("Тип", "Type", ja: "種類", pt: "Tipo", zh: "类型").to_string(),
        type_text(&s.name, s.folder),
        String::new(),
        t!("Расположение", "Location", ja: "場所", pt: "Local", zh: "位置").to_string(),
        s.path.parent().unwrap_or(&s.path).to_string_lossy().into_owned(),
    ];
    if !s.folder || s.bytes > 0 {
        lines.extend([String::new(), t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小").to_string(),
            format!("{}  ({} B)", size_text(s.bytes), s.bytes)]);
    }
    if s.modified != 0 {
        lines.extend([String::new(), t!("Изменён", "Date modified", ja: "更新日時", pt: "Data de modificação", zh: "修改日期").to_string(), date_text(s.modified)]);
    }
    if locations::local_drive(&s.path) && zipx::split_zip(&s.path).is_none()
        && let Ok(m) = fs::symlink_metadata(&s.path)
    {
        if m.creation_time() != 0 {
            lines.extend([String::new(), t!("Создан", "Date created", ja: "作成日時", pt: "Data de criação", zh: "创建日期").to_string(), date_text(m.creation_time())]);
        }
        if let Some(state) = locations::cloud_status(&s.path, m.file_attributes()) {
            lines.extend([String::new(), t!("Доступность", "Availability", ja: "可用性", pt: "Disponibilidade", zh: "可用性").to_string(), state.to_string()]);
        }
    }
    lines.join("\r\n")
}

fn preview(s: &Selection) -> Body {
    let unavailable = || Body::Hint(t!("Предпросмотр недоступен", "No preview available", ja: "プレビューはありません", pt: "Pré-visualização indisponível", zh: "无法预览"));
    if s.folder || !locations::local_drive(&s.path) { return unavailable(); }
    let Ok(metadata) = fs::symlink_metadata(&s.path) else { return unavailable() };
    if metadata.file_type().is_symlink() || !contents::trusted(&s.path) { return unavailable(); }
    if !contents::available(&metadata) {
        return Body::Hint(t!("Загрузите этот файл для предпросмотра", "Download this file to preview it", ja: "プレビューするにはダウンロードしてください", pt: "Baixe o arquivo para pré-visualizar", zh: "下载此文件以预览"));
    }
    if preview::is_media(&s.path) && let Some(bmp) = sh::image(&s.path, 540) { return Body::Bitmap(bmp); }
    if let Some(text) = contents::text(&s.path, 65536) {
        return Body::Text(text.replace("\r\n", "\n").replace('\n', "\r\n"));
    }
    sh::thumbnail(&s.path, 540).map_or_else(unavailable, Body::Bitmap)
}

unsafe fn present(hwnd: HWND, heading: String, body: Body) {
    let Some((edit, text)) = PANE.with_borrow_mut(|p| {
        let pane = p.as_mut()?;
        pane.heading = heading;
        pane.body = body;
        let text = match &pane.body { Body::Text(text) => Some(w(text)), _ => None };
        Some((pane.edit, text))
    }) else { return };
    ShowWindow(edit, if text.is_some() { SW_SHOWNA } else { SW_HIDE });
    SetWindowTextW(edit, text.as_ref().map_or([0u16].as_ptr(), |t| t.as_ptr()));
    InvalidateRect(hwnd, ptr::null(), 1);
}

unsafe fn update(hwnd: HWND) {
    let mode = mode();
    let generation = REQUEST.load(Relaxed);
    let (count, selected) = selection();
    let Some(s) = selected else {
        let hint = t!("Выберите элемент в списке", "Select an item", ja: "項目を選択してください", pt: "Selecione um item", zh: "请选择项目");
        present(hwnd, String::new(), Body::Hint(hint));
        return;
    };
    if count != 1 {
        let heading = tf!("Выбрано: {}", "{} selected", ja: "{} 個選択", pt: "{} selecionado(s)", zh: "已选择 {} 项", count);
        present(hwnd, heading, Body::Hint(""));
        return;
    }
    present(hwnd, s.name.clone(), Body::Hint(t!("Загрузка…", "Loading…", ja: "読み込み中…", pt: "Carregando…", zh: "正在加载…")));
    let hwnd = hwnd as isize;
    std::thread::spawn(move || {
        if generation != REQUEST.load(Relaxed) { return; }
        let body = match mode {
            Mode::Details => Body::Text(details(&s)),
            Mode::Preview => preview(&s),
            Mode::Hidden => return,
        };
        if generation != REQUEST.load(Relaxed) { return; }
        let body = Box::into_raw(Box::new((s.name, body)));
        unsafe {
            if PostMessageW(hwnd as HWND, WM_RESULT, generation, body as LPARAM) == 0 { drop(Box::from_raw(body)); }
        }
    });
}

unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut r);
    let bg = ui::pal().bg;
    ui::fill(dc, r, bg, 0);
    ui::fill(dc, RECT { right: r.left + 1, ..r }, ui::pal().line, 0);
    SetBkMode(dc, TRANSPARENT as i32);
    let heading = ui::font(15, 600, ui::ui_face()) as HFONT;
    let old = SelectObject(dc, heading);
    PANE.with_borrow(|p| {
        let Some(pane) = p.as_ref() else { return };
        let inset = ui::sc(12);
        let title = if pane.mode == Mode::Details { details_label() } else { preview_label() };
        ui::text(dc, title, RECT { left: inset, right: r.right - inset, top: 0, bottom: ui::sc(32) }, ui::pal().text, DT_LEFT);
        SelectObject(dc, pane.font as HFONT);
        let content = RECT { left: inset, right: r.right - inset, top: ui::sc(63), bottom: r.bottom - inset };
        ui::text(dc, &pane.heading, RECT { top: ui::sc(32), bottom: content.top - 1, ..content }, ui::pal().dim, DT_LEFT);
        match &pane.body {
            Body::Hint(hint) => ui::text(dc, hint, RECT { bottom: content.top + ui::sc(30), ..content }, ui::pal().dim, DT_LEFT),
            Body::Bitmap(bitmap) => {
                let mut bm: BITMAP = std::mem::zeroed();
                if GetObjectW(*bitmap as _, size_of::<BITMAP>() as i32, &mut bm as *mut _ as _) != 0
                    && bm.bmWidth > 0 && bm.bmHeight > 0 && content.right > content.left && content.bottom > content.top
                {
                    let scale = ((content.right - content.left) as f64 / bm.bmWidth as f64)
                        .min((content.bottom - content.top) as f64 / bm.bmHeight as f64).min(1.0);
                    let (w, h) = ((bm.bmWidth as f64 * scale) as i32, (bm.bmHeight as f64 * scale) as i32);
                    let source = CreateCompatibleDC(dc);
                    let bitmap = SelectObject(source, *bitmap as _);
                    SetStretchBltMode(dc, HALFTONE);
                    StretchBlt(dc, (r.right - w) / 2, content.top, w, h, source, 0, 0, bm.bmWidth, bm.bmHeight, SRCCOPY);
                    SelectObject(source, bitmap);
                    DeleteDC(source);
                }
            }
            Body::Text(_) => {}
        }
    });
    SelectObject(dc, old);
    DeleteObject(heading);
    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match message {
        WM_PAINT => { paint(hwnd); 0 }
        WM_ERASEBKGND => 1,
        WM_SIZE => {
            if let Some(edit) = PANE.with_borrow(|p| p.as_ref().map(|p| p.edit)) {
                let inset = ui::sc(12);
                let (w, h) = ((lp & 0xffff) as i32, ((lp >> 16) & 0xffff) as i32);
                MoveWindow(edit, inset, ui::sc(63), (w - 2 * inset).max(0), (h - ui::sc(75)).max(0), 1);
            }
            InvalidateRect(hwnd, ptr::null(), 1);
            0
        }
        WM_CTLCOLORSTATIC => {
            let bg = ui::pal().bg;
            SetTextColor(wp as HDC, ui::pal().text);
            SetBkColor(wp as HDC, bg);
            PANE.with_borrow_mut(|p| {
                let Some(pane) = p.as_mut() else { return 0 };
                if let Some((brush, color)) = pane.brush.take() {
                    if color == bg { pane.brush = Some((brush, color)); return brush; }
                    DeleteObject(brush as _);
                }
                let brush = CreateSolidBrush(bg) as isize;
                pane.brush = Some((brush, bg));
                brush
            })
        }
        WM_TIMER if wp == UPDATE_TIMER => { KillTimer(hwnd, UPDATE_TIMER); update(hwnd); 0 }
        WM_RESULT => {
            let (heading, body) = *Box::from_raw(lp as *mut (String, Body));
            if SHOWN.get() && wp == REQUEST.load(Relaxed) { present(hwnd, heading, body); }
            0
        }
        WM_DESTROY => {
            SHOWN.set(false);
            REQUEST.fetch_add(1, Relaxed);
            KillTimer(hwnd, UPDATE_TIMER);
            if let Some(pane) = PANE.take() {
                DeleteObject(pane.font as _);
                if let Some((brush, _)) = pane.brush { DeleteObject(brush as _); }
            }
            0
        }
        _ => DefWindowProcW(hwnd, message, wp, lp),
    }
}
