//! Settings window opened from the top-right gear button in `rust-explorer`.
//! Scrollable, DPI-scaled, double-buffered, and synchronized live with the parent window via `WM_CFG_CHANGED`.
#![allow(unsafe_op_in_unsafe_fn)]

use crate::{
    cfg::{self, Col, Density, ViewMode},
    ui::{self, active_face, fill, font, listbg, pal, sc, text},
    w,
};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent},
        WindowsAndMessaging::*,
    },
};
use winrust_common::{style::icon_face, t, tf};

const CLS: &str = "WinRustExplorerSettings";
const LOG_W: i32 = 560;
const LOG_H: i32 = 620;
const HEAD_H: i32 = 56;
const FOOT_H: i32 = 58;
const WM_MOUSELEAVE: u32 = 0x02A3;

const ID_IMPORT_PINS: usize = 1;
const ID_INTER: usize = 2;
const ID_SMOOTH_SCROLL: usize = 3;
const ID_ANIM_FOLDER: usize = 4;
const ID_ANIM_TAB: usize = 5;
const ID_ZEBRA: usize = 6;
const ID_ENHANCED_HOVER: usize = 7;
const ID_CUSTOM_ICONS: usize = 8;
const ID_FOLDER_SIZES: usize = 9;
const ID_RESET: usize = 10;
const ID_CLOSE: usize = 11;
const ID_PINNED_ICONS: usize = 12;
const ID_VIEW_BASE: usize = 100;
const ID_COL_BASE: usize = 200;
const ID_DENSITY_BASE: usize = 300;

thread_local! {
    static OWNER: Cell<isize> = const { Cell::new(0) };
    static WND: Cell<isize> = const { Cell::new(0) };
    static SCROLL: Cell<i32> = const { Cell::new(0) };
    static MAX_SCROLL: Cell<i32> = const { Cell::new(0) };
    static HOT: Cell<Option<usize>> = const { Cell::new(None) };
    static HITS: RefCell<Vec<(usize, RECT)>> = const { RefCell::new(Vec::new()) };
    static IMPORT_NOTE: RefCell<Option<(String, bool)>> = const { RefCell::new(None) };
    static REGISTERED: Cell<bool> = const { Cell::new(false) };
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        (x + (y - x) * t) as u32
    };
    ch(0) | ch(8) << 8 | ch(16) << 16
}

fn rc(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT { left: l, top: t, right: r, bottom: b }
}

fn inside(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub fn open(owner: HWND) {
    OWNER.set(owner as isize);
    IMPORT_NOTE.set(None);
    let existing = WND.get() as HWND;
    unsafe {
        if !existing.is_null() && IsWindow(existing) != 0 {
            if IsIconic(existing) != 0 {
                ShowWindow(existing, SW_RESTORE);
            }
            SetForegroundWindow(existing);
            InvalidateRect(existing, std::ptr::null(), 0);
            return;
        }
        let inst = GetModuleHandleW(std::ptr::null());
        let cls = w(CLS);
        if !REGISTERED.replace(true) {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: inst,
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                lpszClassName: cls.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
        }
        SCROLL.set(0);
        HOT.set(None);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let (ww, wh) = (sc(LOG_W), sc(LOG_H));
        let mut wr = rc(0, 0, ww, wh);
        AdjustWindowRect(&mut wr, style, 0);
        let mut or: RECT = std::mem::zeroed();
        GetWindowRect(owner, &mut or);
        let x = or.left + ((or.right - or.left) - (wr.right - wr.left)) / 2;
        let y = or.top + ((or.bottom - or.top) - (wr.bottom - wr.top)) / 2;
        let title = t!("Настройки rust-explorer", "rust-explorer settings", ja: "rust-explorer の設定", pt: "Configurações do rust-explorer", zh: "rust-explorer 设置", es: "Ajustes de rust-explorer");
        let h = CreateWindowExW(
            0,
            cls.as_ptr(),
            w(title).as_ptr(),
            style | WS_VISIBLE,
            x.max(0),
            y.max(0),
            wr.right - wr.left,
            wr.bottom - wr.top,
            owner,
            std::ptr::null_mut(),
            inst,
            std::ptr::null(),
        );
        WND.set(h as isize);
        ui::dark_title(h);
        InvalidateRect(h, std::ptr::null(), 0);
    }
}

pub fn notify_style(owner: HWND) {
    OWNER.set(owner as isize);
    let h = WND.get() as HWND;
    unsafe {
        if !h.is_null() && IsWindow(h) != 0 {
            ui::dark_title(h);
            InvalidateRect(h, std::ptr::null(), 0);
        }
    }
}

unsafe fn draw_switch(dc: HDC, r: RECT, on: bool) {
    let track = if on { pal().accent } else { mix(pal().bg, pal().text, 0.24) };
    let h = r.bottom - r.top;
    fill(dc, r, track, h);
    let pad = sc(2).max(1);
    let k = (h - pad * 2).max(sc(8));
    let x = if on { r.right - pad - k } else { r.left + pad };
    fill(dc, rc(x, r.top + pad, x + k, r.top + pad + k), 0x00FF_FFFF, k);
}

unsafe fn draw_check(dc: HDC, r: RECT, on: bool, f_icon: HFONT) {
    let fill_c = if on { pal().accent } else { mix(pal().bg, pal().text, 0.12) };
    fill(dc, r, fill_c, sc(4));
    if on {
        let prev = SelectObject(dc, f_icon as _);
        let dark_fg = mix(pal().bg, 0, 0.5);
        text(dc, "\u{E73E}", r, dark_fg, DT_CENTER);
        SelectObject(dc, prev);
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(hwnd, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut cr);
    let (cw, ch) = (cr.right.max(1), cr.bottom.max(1));
    let dc = CreateCompatibleDC(wdc);
    let bmp = CreateCompatibleBitmap(wdc, cw, ch);
    let old_bmp = SelectObject(dc, bmp as _);
    let bg_br = CreateSolidBrush(pal().bg);
    FillRect(dc, &cr, bg_br);
    DeleteObject(bg_br as _);
    SetBkMode(dc, TRANSPARENT as i32);

    let cfg = cfg::get();
    let hot = HOT.get();
    let mut hits: Vec<(usize, RECT)> = Vec::new();
    let card = listbg();
    let card_hot = mix(card, pal().text, 0.06);

    let f_title = font(17, 600, active_face()) as HFONT;
    let f_sec = font(12, 600, active_face()) as HFONT;
    let f_name = font(13, 600, active_face()) as HFONT;
    let f_sub = font(11, 400, active_face()) as HFONT;
    let f_btn = font(13, 600, active_face()) as HFONT;
    let f_icon = font(12, 700, icon_face()) as HFONT;
    let old_font = SelectObject(dc, f_title as _);

    let body_top = sc(HEAD_H);
    let body_bot = ch - sc(FOOT_H);
    let pad = sc(20);
    let content_w = cw - pad * 2 - sc(10); // reserve room for scrollbar indicator
    let scroll = SCROLL.get();

    // Scrollable region clipped cleanly between header and footer
    let saved_dc = SaveDC(dc);
    IntersectClipRect(dc, 0, body_top, cw, body_bot);

    let mut y = body_top + sc(14) - scroll;
    let sec_head = |dc: HDC, title: &str, y: &mut i32| {
        SelectObject(dc, f_sec as _);
        text(dc, &title.to_uppercase(), rc(pad, *y, pad + content_w, *y + sc(22)), pal().dim, DT_LEFT);
        *y += sc(24);
    };

    // 1. Quick Access import
    sec_head(dc, t!("Быстрый доступ", "Quick Access", ja: "クイック アクセス", pt: "Acesso rápido", zh: "快速访问", es: "Acceso rápido"), &mut y);
    let card_h = sc(60);
    let r_qa = rc(pad, y, pad + content_w, y + card_h);
    fill(dc, r_qa, card, sc(8));
    let bw = sc(168);
    let r_imp = rc(r_qa.right - bw - sc(12), r_qa.top + sc(13), r_qa.right - sc(12), r_qa.bottom - sc(13));
    let imp_bg = if hot == Some(ID_IMPORT_PINS) { mix(pal().accent, 0x00FF_FFFF, 0.14) } else { pal().accent };
    fill(dc, r_imp, imp_bg, sc(6));
    SelectObject(dc, f_btn as _);
    text(dc, t!("Импортировать", "Import pins", ja: "インポート", pt: "Importar", zh: "导入固定项", es: "Importar"), r_imp, mix(pal().bg, 0, 0.5), DT_CENTER);
    SelectObject(dc, f_name as _);
    text(dc, t!("Папки быстрого доступа Windows", "Windows Quick Access folders", ja: "Windows クイック アクセス フォルダー", pt: "Pastas do Acesso rápido do Windows", zh: "Windows 快速访问文件夹", es: "Carpetas de Acceso rápido de Windows"), rc(r_qa.left + sc(14), r_qa.top + sc(9), r_imp.left - sc(10), r_qa.top + sc(31)), pal().text, DT_LEFT);
    SelectObject(dc, f_sub as _);
    text(dc, t!("Копирует закреплённые в Проводнике папки без повторов", "Copies pinned Windows Explorer folders without duplicates", ja: "エクスプローラーのピン留めフォルダーを重複なしで追加", pt: "Copia as pastas fixadas no Explorer sem duplicatas", zh: "无重复复制资源管理器中固定的文件夹", es: "Copia las carpetas ancladas en Explorer sin duplicados"), rc(r_qa.left + sc(14), r_qa.top + sc(31), r_imp.left - sc(10), r_qa.bottom - sc(6)), pal().dim, DT_LEFT);
    hits.push((ID_IMPORT_PINS, r_imp));
    y += card_h + sc(6);
    IMPORT_NOTE.with_borrow(|note| {
        if let Some((msg, ok)) = note {
            SelectObject(dc, f_sub as _);
            text(dc, msg, rc(pad + sc(4), y, pad + content_w, y + sc(20)), if *ok { pal().accent } else { pal().dim }, DT_LEFT);
            y += sc(22);
        }
    });
    y += sc(8);

    // 2. View & Icon size (all Windows Explorer views)
    sec_head(dc, t!("Вид и размер значков (Ctrl + колесо мыши)", "View and icon size (Ctrl + Scroll)", ja: "表示とアイコン サイズ (Ctrl + スクロール)", pt: "Exibição e tamanho dos ícones (Ctrl + Roda)", zh: "视图与图标大小（Ctrl + 滚轮）", es: "Vista y tamaño de iconos (Ctrl + Rueda)"), &mut y);
    let gap = sc(8);
    let cell_w = (content_w - gap) / 2;
    let cell_h = sc(34);
    for (idx, vm) in ViewMode::ALL.iter().enumerate() {
        let (col_i, row_i) = (idx as i32 % 2, idx as i32 / 2);
        let x0 = pad + col_i * (cell_w + gap);
        let y0 = y + row_i * (cell_h + sc(6));
        let r = rc(x0, y0, x0 + cell_w, y0 + cell_h);
        let active = cfg.view == *vm;
        let is_hot = hot == Some(ID_VIEW_BASE + idx);
        let bg_c = if active { mix(card, pal().accent, 0.24) } else if is_hot { card_hot } else { card };
        fill(dc, r, bg_c, sc(6));
        if active {
            fill(dc, rc(r.left + sc(4), r.top + sc(8), r.left + sc(7), r.bottom - sc(8)), pal().accent, sc(3));
        }
        SelectObject(dc, f_name as _);
        text(dc, vm.label(), rc(r.left + sc(14), r.top, r.right - sc(10), r.bottom), if active { pal().text } else { pal().dim }, DT_LEFT);
        hits.push((ID_VIEW_BASE + idx, r));
    }
    y += 4 * (cell_h + sc(6)) + sc(10);

    // 3. Columns
    sec_head(dc, t!("Столбцы в таблице (или ПКМ по заголовку)", "Details columns (or right-click column header)", ja: "詳細表示の列（または列ヘッダーを右クリック）", pt: "Colunas na tabela (ou clique direito no cabeçalho)", zh: "详细信息列（或右键点击列标题）", es: "Columnas visibles (o clic derecho en la cabecera)"), &mut y);
    let col_h = sc(32);
    for (idx, &c) in Col::OPTIONAL.iter().enumerate() {
        let (col_i, row_i) = (idx as i32 % 2, idx as i32 / 2);
        let x0 = pad + col_i * (cell_w + gap);
        let y0 = y + row_i * (col_h + sc(6));
        let r = rc(x0, y0, x0 + cell_w, y0 + col_h);
        let on = cfg.has_col(c);
        let is_hot = hot == Some(ID_COL_BASE + idx);
        fill(dc, r, if is_hot { card_hot } else { card }, sc(6));
        let cb = rc(r.left + sc(10), r.top + sc(7), r.left + sc(28), r.top + sc(25));
        draw_check(dc, cb, on, f_icon);
        SelectObject(dc, f_name as _);
        text(dc, c.title(), rc(cb.right + sc(10), r.top, r.right - sc(8), r.bottom), if on { pal().text } else { pal().dim }, DT_LEFT);
        hits.push((ID_COL_BASE + idx, r));
    }
    y += ((Col::OPTIONAL.len() as i32 + 1) / 2) * (col_h + sc(6)) + sc(10);

    let draw_toggle = |id: usize, title: &str, desc: &str, on: bool, y: &mut i32, hits: &mut Vec<(usize, RECT)>| {
        let h = sc(56);
        let r = rc(pad, *y, pad + content_w, *y + h);
        fill(dc, r, if hot == Some(id) { card_hot } else { card }, sc(8));
        let sw = rc(r.right - sc(54), r.top + sc(16), r.right - sc(14), r.top + sc(40));
        SelectObject(dc, f_name as _);
        text(dc, title, rc(r.left + sc(14), r.top + sc(7), sw.left - sc(12), r.top + sc(28)), pal().text, DT_LEFT);
        SelectObject(dc, f_sub as _);
        text(dc, desc, rc(r.left + sc(14), r.top + sc(28), sw.left - sc(12), r.bottom - sc(6)), pal().dim, DT_LEFT);
        draw_switch(dc, sw, on);
        hits.push((id, r));
        *y += h + sc(6);
    };

    // 4. Typography
    sec_head(dc, t!("Шрифт", "Typography", ja: "タイポグラフィ", pt: "Tipografia", zh: "字体", es: "Tipografía"), &mut y);
    draw_toggle(
        ID_INTER,
        t!("Использовать шрифт Inter", "Use embedded Inter font", ja: "組み込み Inter フォントを使う", pt: "Usar fonte Inter incorporada", zh: "使用内置 Inter 字体", es: "Usar tipografía Inter incrustada"),
        t!("Если символ отсутствует в Inter, автоматически подставляется системный шрифт", "Falls back dynamically to the system font for missing glyphs or symbols", ja: "文字がない場合はシステム フォントへ動的にフォールバックします", pt: "Recorre dinamicamente à fonte do sistema quando faltam símbolos", zh: "缺少字符或符号时动态回退到系统字体", es: "Si algún símbolo o carácter falta en Inter, usa dinámicamente la fuente del sistema"),
        cfg.use_inter,
        &mut y,
        &mut hits,
    );
    y += sc(8);

    // 5. Animations
    sec_head(dc, t!("Анимации и плавность", "Animations and smoothness", ja: "アニメーションと滑らかさ", pt: "Animações e fluidez", zh: "动画与流畅度", es: "Animaciones y fluidez"), &mut y);
    draw_toggle(
        ID_SMOOTH_SCROLL,
        t!("Плавная прокрутка", "Smooth scrolling", ja: "スムーズ スクロール", pt: "Rolagem suave", zh: "平滑滚动", es: "Desplazamiento suave"),
        t!("Плавная интерполяция при прокрутке списка колесом мыши", "Interpolates mouse-wheel scrolling smoothly across rows", ja: "マウス ホイールのスクロールを滑らかに補間します", pt: "Suaviza a rolagem com a roda do mouse na lista", zh: "平滑插值处理鼠标滚轮滚动", es: "Interpola suavemente el desplazamiento con la rueda del ratón"),
        cfg.smooth_scroll,
        &mut y,
        &mut hits,
    );
    draw_toggle(
        ID_ANIM_FOLDER,
        t!("Анимация открытия папки", "Folder-open animation", ja: "フォルダーを開くアニメーション", pt: "Animação ao abrir pasta", zh: "打开文件夹动画", es: "Animación al abrir carpeta"),
        t!("Короткое плавное появление содержимого при переходе в папку", "Subtle slide and fade reveal when opening a folder", ja: "フォルダーを開いたときに内容を滑らかに表示します", pt: "Transição suave de deslize e aparição ao abrir pastas", zh: "打开文件夹时的轻柔滑入与渐显过渡", es: "Transición suave al entrar en una carpeta"),
        cfg.anim_folder,
        &mut y,
        &mut hits,
    );
    draw_toggle(
        ID_ANIM_TAB,
        t!("Анимация закрытия вкладки", "Tab-close animation", ja: "タブを閉じるアニメーション", pt: "Animação ao fechar aba", zh: "关闭标签页动画", es: "Animación al cerrar pestaña"),
        t!("Плавное сжатие вкладки перед её удалением", "Smoothly collapses closing tabs before removing them", ja: "タブを閉じるときに幅を滑らかに縮小します", pt: "Encolhe suavemente a aba antes de removê-la", zh: "关闭前平滑收缩标签页", es: "Contrae suavemente la pestaña antes de cerrarla"),
        cfg.anim_tab,
        &mut y,
        &mut hits,
    );
    y += sc(8);

    // 6. Visual Polish
    sec_head(dc, t!("Оформление", "Appearance", ja: "外観", pt: "Aparência", zh: "外观", es: "Apariencia"), &mut y);
    let dens_list = [Density::Compact, Density::Normal, Density::Comfortable];
    let dw = (content_w - gap * 2) / 3;
    let dh = sc(34);
    for (idx, d) in dens_list.iter().enumerate() {
        let x0 = pad + idx as i32 * (dw + gap);
        let r = rc(x0, y, x0 + dw, y + dh);
        let on = cfg.density == *d;
        fill(dc, r, if on { mix(card, pal().accent, 0.24) } else if hot == Some(ID_DENSITY_BASE + idx) { card_hot } else { card }, sc(6));
        SelectObject(dc, f_name as _);
        text(dc, d.label(), r, if on { pal().text } else { pal().dim }, DT_CENTER);
        hits.push((ID_DENSITY_BASE + idx, r));
    }
    y += dh + sc(8);
    draw_toggle(
        ID_ZEBRA,
        t!("Зебра-строки", "Alternating row shading", ja: "交互の行の背景色", pt: "Linhas alternadas (zebra)", zh: "斑马纹隔行底色", es: "Filas alternas (cebra)"),
        t!("Едва заметная подсветка чётных строк в табличном виде", "Subtle tint on alternating rows in Details view", ja: "詳細表示で偶数行にわずかな背景色をつけます", pt: "Destaque discreto em linhas alternadas no modo Detalhes", zh: "在详细信息视图中为隔行添加柔和底色", es: "Sombreado sutil alternado entre filas en vista Detalles"),
        cfg.zebra,
        &mut y,
        &mut hits,
    );
    draw_toggle(
        ID_ENHANCED_HOVER,
        t!("Усиленная обводка выделения", "Enhanced hover and selection border", ja: "ホバーと選択の強調表示", pt: "Destaque visual de seleção", zh: "增强悬停与选中边框", es: "Borde visual al pasar o seleccionar"),
        t!("Добавляет тонкий акцентный контур к выбранным элементам и активным вкладкам", "Adds a subtle accent outline around selected items and active tabs", ja: "選択項目やアクティブなタブに細いアクセント枠を追加します", pt: "Adiciona contorno sutil de destaque nos itens e abas ativas", zh: "为选中项和活动标签页添加细微强调边框", es: "Añade un contorno sutil con el color de acento en filas y pestañas activas"),
        cfg.enhanced_hover,
        &mut y,
        &mut hits,
    );
    y += sc(8);

    // 7. Icons & Performance
    sec_head(dc, t!("Значки и производительность", "Icons and performance", ja: "アイコンとパフォーマンス", pt: "Ícones e desempenho", zh: "图标与性能", es: "Iconos y rendimiento"), &mut y);
    draw_toggle(
        ID_CUSTOM_ICONS,
        t!("Особые значки папок и программ", "Custom icons for folders and programs", ja: "フォルダーとアプリのカスタム アイコン", pt: "Ícones personalizados de pastas e apps", zh: "文件夹与程序自定义图标", es: "Iconos personalizados de carpetas y programas"),
        t!("Загружает desktop.ini и значки .exe/.lnk в фоне без нагрузки на диски", "Loads desktop.ini and .exe/.lnk icons asynchronously without stalling drives", ja: "desktop.ini と .exe/.lnk のアイコンをバックグラウンドで読み込みます", pt: "Carrega ícones de desktop.ini e .exe/.lnk em segundo plano", zh: "在后台异步加载 desktop.ini 与 .exe/.lnk 图标", es: "Carga iconos de desktop.ini y .exe/.lnk en segundo plano sin frenar discos"),
        cfg.custom_icons,
        &mut y,
        &mut hits,
    );
    draw_toggle(
        ID_PINNED_ICONS,
        t!("Значки папок в быстром доступе", "Folder icons in Quick Access", ja: "クイック アクセスのフォルダー アイコン", pt: "Ícones de pasta no Acesso rápido", zh: "快速访问中的文件夹图标", es: "Iconos de carpeta en Acceso rápido"),
        t!("Показывает жёлтую папку Windows или особый значок desktop.ini в боковой панели", "Shows the Windows yellow folder or custom desktop.ini icon in the sidebar", ja: "サイドバーに黄色いフォルダーまたは desktop.ini アイコンを表示します", pt: "Mostra a pasta amarela do Windows ou ícone personalizado na barra lateral", zh: "在侧边栏中显示 Windows 黄色文件夹或自定义图标", es: "Muestra el icono de carpeta amarilla de Windows o su icono personalizado en la barra lateral"),
        cfg.pinned_folder_icons,
        &mut y,
        &mut hits,
    );
    draw_toggle(
        ID_FOLDER_SIZES,
        t!("Считать размер папок на SSD", "Calculate folder sizes on SSDs", ja: "SSD 上のフォルダー サイズを計算", pt: "Calcular tamanho das pastas em SSD", zh: "在 SSD 上计算文件夹大小", es: "Calcular tamaño de carpetas en SSD"),
        t!("Механические HDD всегда пропускаются для стабильной работы диска", "Spinning HDDs are always skipped to avoid disk disconnects or stalls", ja: "HDD は安定性のため常にスキップされます", pt: "Discos rígidos mecânicos (HDD) são sempre ignorados por estabilidade", zh: "为保证磁盘稳定，始终跳过机械硬盘 (HDD)", es: "Los discos mecánicos HDD siempre se omiten por estabilidad"),
        cfg.folder_sizes_ssd,
        &mut y,
        &mut hits,
    );

    let total_h = (y + scroll) - body_top + sc(12);
    let view_h = (body_bot - body_top).max(1);
    let max_s = (total_h - view_h).max(0);
    MAX_SCROLL.set(max_s);
    if scroll > max_s {
        SCROLL.set(max_s);
    }

    RestoreDC(dc, saved_dc);

    // Subtle scrollbar thumb when content overflows
    if max_s > 0 {
        let track_h = view_h - sc(12);
        let thumb_h = ((view_h as f32 / total_h as f32) * track_h as f32).max(sc(24) as f32) as i32;
        let thumb_y = body_top + sc(6) + ((SCROLL.get() as f32 / max_s as f32) * (track_h - thumb_h) as f32) as i32;
        fill(dc, rc(cw - sc(8), thumb_y, cw - sc(4), thumb_y + thumb_h), mix(pal().bg, pal().text, 0.25), sc(4));
    }

    // Header (fixed)
    fill(dc, rc(0, 0, cw, body_top), pal().bg, 0);
    fill(dc, rc(0, body_top - 1, cw, body_top), pal().line, 0);
    SelectObject(dc, f_title as _);
    text(dc, t!("Настройки", "Settings", ja: "設定", pt: "Configurações", zh: "设置", es: "Ajustes"), rc(pad, sc(12), cw - pad, body_top - sc(8)), pal().text, DT_LEFT);

    // Footer (fixed)
    fill(dc, rc(0, body_bot, cw, ch), pal().bg, 0);
    fill(dc, rc(0, body_bot, cw, body_bot + 1), pal().line, 0);
    let r_reset = rc(pad, body_bot + sc(12), pad + sc(170), ch - sc(12));
    fill(dc, r_reset, if hot == Some(ID_RESET) { card_hot } else { card }, sc(6));
    SelectObject(dc, f_btn as _);
    text(dc, t!("Сбросить всё", "Reset to defaults", ja: "既定値に戻す", pt: "Restaurar padrões", zh: "恢复默认", es: "Restaurar valores"), r_reset, pal().text, DT_CENTER);

    let r_close = rc(cw - pad - sc(110), body_bot + sc(12), cw - pad, ch - sc(12));
    fill(dc, r_close, if hot == Some(ID_CLOSE) { mix(pal().accent, 0x00FF_FFFF, 0.14) } else { pal().accent }, sc(6));
    text(dc, t!("Готово", "Done", ja: "完了", pt: "Concluído", zh: "完成", es: "Listo"), r_close, mix(pal().bg, 0, 0.5), DT_CENTER);

    // Keep footer hits visible (remove any scrollable hit that falls outside body clip)
    hits.retain(|(_, r)| r.bottom > body_top && r.top < body_bot);
    for hit in &mut hits {
        hit.1.top = hit.1.top.max(body_top);
        hit.1.bottom = hit.1.bottom.min(body_bot);
    }
    hits.push((ID_RESET, r_reset));
    hits.push((ID_CLOSE, r_close));
    HITS.set(hits);

    BitBlt(wdc, 0, 0, cw, ch, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old_font);
    for f in [f_title, f_sec, f_name, f_sub, f_btn, f_icon] {
        DeleteObject(f as _);
    }
    SelectObject(dc, old_bmp);
    DeleteObject(bmp as _);
    DeleteDC(dc);
    EndPaint(hwnd, &ps);
}

fn hit_at(x: i32, y: i32) -> Option<usize> {
    HITS.with_borrow(|v| v.iter().rev().find(|(_, r)| inside(r, x, y)).map(|(id, _)| *id))
}

unsafe fn handle_click(hwnd: HWND, id: usize) {
    let mut notify_parent = true;
    match id {
        ID_IMPORT_PINS => {
            notify_parent = false;
            let added = ui::import_windows_pins();
            let msg = if added > 0 {
                (
                    tf!(
                        "Импортировано папок: {}",
                        "Imported {} folder(s) from Windows Quick Access",
                        ja: "{} 個のフォルダーをインポートしました",
                        pt: "{} pasta(s) importada(s) do Acesso rápido",
                        zh: "已导入 {} 个快速访问文件夹",
                        es: "Se importaron {} carpeta(s) del Acceso rápido",
                        added
                    ),
                    true,
                )
            } else {
                (
                    t!(
                        "Новых папок не найдено — все уже добавлены",
                        "No new folders found — everything is already pinned",
                        ja: "新しいフォルダーはありませんでした",
                        pt: "Nenhuma pasta nova encontrada — tudo já está fixado",
                        zh: "未找到新文件夹——均已固定",
                        es: "No había carpetas nuevas: ya estaban todas ancladas"
                    )
                    .into(),
                    false,
                )
            };
            IMPORT_NOTE.set(Some(msg));
        }
        ID_INTER => {
            cfg::update(|c| c.use_inter = !c.use_inter);
        }
        ID_SMOOTH_SCROLL => {
            cfg::update(|c| c.smooth_scroll = !c.smooth_scroll);
        }
        ID_ANIM_FOLDER => {
            cfg::update(|c| c.anim_folder = !c.anim_folder);
        }
        ID_ANIM_TAB => {
            cfg::update(|c| c.anim_tab = !c.anim_tab);
        }
        ID_ZEBRA => {
            cfg::update(|c| c.zebra = !c.zebra);
        }
        ID_ENHANCED_HOVER => {
            cfg::update(|c| c.enhanced_hover = !c.enhanced_hover);
        }
        ID_CUSTOM_ICONS => {
            cfg::update(|c| c.custom_icons = !c.custom_icons);
        }
        ID_PINNED_ICONS => {
            cfg::update(|c| c.pinned_folder_icons = !c.pinned_folder_icons);
        }
        ID_FOLDER_SIZES => {
            cfg::update(|c| c.folder_sizes_ssd = !c.folder_sizes_ssd);
        }
        ID_RESET => {
            cfg::update(|c| *c = cfg::Config::default());
        }
        ID_CLOSE => {
            DestroyWindow(hwnd);
            return;
        }
        x if (ID_VIEW_BASE..ID_VIEW_BASE + ViewMode::ALL.len()).contains(&x) => {
            let vm = ViewMode::ALL[x - ID_VIEW_BASE];
            cfg::update(|c| c.view = vm);
        }
        x if (ID_COL_BASE..ID_COL_BASE + Col::OPTIONAL.len()).contains(&x) => {
            let col = Col::OPTIONAL[x - ID_COL_BASE];
            cfg::update(|c| c.toggle_col(col));
        }
        x if (ID_DENSITY_BASE..ID_DENSITY_BASE + 3).contains(&x) => {
            let d = [Density::Compact, Density::Normal, Density::Comfortable][x - ID_DENSITY_BASE];
            cfg::update(|c| c.density = d);
        }
        _ => notify_parent = false,
    }
    if notify_parent {
        let o = OWNER.get() as HWND;
        if !o.is_null() {
            PostMessageW(o, crate::WM_CFG_CHANGED, 0, 0);
        }
    }
    InvalidateRect(hwnd, std::ptr::null(), 0);
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
            let h = hit_at(x, y);
            if HOT.replace(h) != h {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            0
        }
        WM_MOUSELEAVE => {
            if HOT.replace(None).is_some() {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => {
            SetCursor(LoadCursorW(std::ptr::null_mut(), if HOT.get().is_some() { IDC_HAND } else { IDC_ARROW }));
            1
        }
        WM_LBUTTONUP => {
            let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
            if let Some(id) = hit_at(x, y) {
                handle_click(hwnd, id);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp >> 16) as i16) as i32;
            let step = -(delta as f32 / 120.0 * sc(44) as f32) as i32;
            let next = (SCROLL.get() + step).clamp(0, MAX_SCROLL.get());
            if SCROLL.replace(next) != next {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_KEYDOWN if wp as u16 == 0x1B => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            WND.set(0);
            HITS.with_borrow_mut(|v| v.clear());
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
