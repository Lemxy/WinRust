//! topbar: modern two-column settings window (zero-flicker in-place updates, animated switches,
//! draggable sliders, visual theme cards, live mini-bar & clock previews, tray icon manager,
//! custom-named/shareable saved looks, and full defaults reset).
use super::*;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use windows_sys::Win32::UI::Controls::Dialogs::{CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW};

const WIN_W: i32 = 812;
const WIN_H: i32 = 564;
const SIDE_W: i32 = 208;
const TOP_H: i32 = 62;
const PAD_X: i32 = 24;
const SB_W: i32 = 6;
const TIMER_ANIM: usize = 1;
const TIMER_CLOCK: usize = 2;
const CS_DROPSHADOW_FLAG: u32 = 0x0002_0000;

static SANDBOX: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Appearance,
    Looks,
    Layout,
    Buttons,
    ClockTray,
    Monitors,
}

const TABS: [Tab; 6] = [Tab::Appearance, Tab::Looks, Tab::Layout, Tab::Buttons, Tab::ClockTray, Tab::Monitors];

#[derive(Clone, Copy, PartialEq, Eq)]
enum SliderKind {
    Opacity,
    BarHeight,
    IconSize,
    FontPct,
    HideDelay,
}

#[derive(Clone, PartialEq, Eq)]
enum Hit {
    Close,
    Tab(Tab),
    ResetAsk,
    ResetConfirm,
    ResetCancel,
    Theme(usize),
    Slider(SliderKind),
    SliderReset(SliderKind),
    ColorPick(usize),
    ColorReset(usize),
    ColorsResetAll,
    Lang(usize),
    OptToggle(u8, bool), // (Opt as u8, invert: true means 0 is ON)
    OptSet(u8, u32),
    Autohide,
    AlignLeft(bool),
    StartLeft(bool),
    Side(u8),
    BarPreset(u8),
    PowerShown,
    Stick,
    TileNow,
    SecondEnabled,
    AltTabMon,
    TrayPin(String),
    LookInput,
    LookSave,
    LookImport,
    LookApply(usize),
    LookRenameStart(usize),
    LookRenameInput,
    LookRenameSave(usize),
    LookRenameCancel,
    LookExport(usize),
    LookDelete(usize),
    Scrollbar,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditFocus {
    None,
    NewLook,
    Rename(usize),
}

struct State {
    hwnd: HWND,
    tab: Tab,
    scroll: i32,
    content_h: i32,
    view_h: i32,
    hover: Option<Hit>,
    hits: Vec<(RECT, Hit, bool)>, // (window-space rect, action, scrollable)
    slider_drag: Option<(SliderKind, RECT)>,
    sb_drag: Option<(i32, i32)>, // (start_y, start_scroll)
    win_drag: Option<(POINT, RECT)>,
    reset_confirm: bool,
    new_name: String,
    rename_buf: String,
    focus: EditFocus,
    sel_all: bool,
    toast: Option<(String, u64)>,
    anims: HashMap<u32, (f32, bool, u64)>,
    fonts: ([HFONT; 6], u64), // [body, small, bold, title, glyph, mono]
    sb_rect: RECT,
    sb_thumb: RECT,
}

impl Default for State {
    fn default() -> Self {
        Self {
            hwnd: null_mut(),
            tab: Tab::Appearance,
            scroll: 0,
            content_h: 0,
            view_h: 1,
            hover: None,
            hits: Vec::new(),
            slider_drag: None,
            sb_drag: None,
            win_drag: None,
            reset_confirm: false,
            new_name: String::new(),
            rename_buf: String::new(),
            focus: EditFocus::None,
            sel_all: false,
            toast: None,
            anims: HashMap::new(),
            fonts: ([null_mut(); 6], 0),
            sb_rect: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            sb_thumb: RECT { left: 0, top: 0, right: 0, bottom: 0 },
        }
    }
}

thread_local! {
    static ST: RefCell<State> = RefCell::new(State::default());
    static LAST_OPACITY_PCT: Cell<u8> = const { Cell::new(0) };
}

/// Copies the user's existing WinRust / topbar settings into a temporary directory and points
/// `ProgramData` and `APPDATA` there so `--preview settings --sandbox` never modifies the live install.
pub(crate) unsafe fn enable_sandbox() {
    let base = std::env::temp_dir().join(format!("winrust-settings-preview-{}", std::process::id()));
    let pd = base.join("ProgramData");
    let ad = base.join("AppData");
    let _ = std::fs::create_dir_all(pd.join("WinRust"));
    let _ = std::fs::create_dir_all(&ad);
    if let Some(orig_pd) = std::env::var_os("ProgramData") {
        let src = PathBuf::from(orig_pd).join("WinRust");
        if let Ok(rd) = std::fs::read_dir(src) {
            for e in rd.flatten() {
                if e.file_type().is_ok_and(|t| t.is_file()) {
                    let _ = std::fs::copy(e.path(), pd.join("WinRust").join(e.file_name()));
                }
            }
        }
    }
    if let Some(orig_ad) = std::env::var_os("APPDATA") {
        if let Ok(rd) = std::fs::read_dir(orig_ad) {
            for e in rd.flatten() {
                let name = e.file_name();
                if name.to_string_lossy().starts_with("topbar-") && e.file_type().is_ok_and(|t| t.is_file()) {
                    let _ = std::fs::copy(e.path(), ad.join(name));
                }
            }
        }
    }
    // Called single-threaded at process startup before any threads or WinRust config reads.
    unsafe {
        std::env::set_var("ProgramData", &pd);
        std::env::set_var("APPDATA", &ad);
    }
    SANDBOX.store(true, Relaxed);
    i18n::style::reload();
}

pub(crate) fn is_window(hwnd: HWND) -> bool {
    !hwnd.is_null() && ST.with_borrow(|s| s.hwnd == hwnd)
}

pub(crate) unsafe fn close_window_if_open() {
    let h = ST.with_borrow(|s| s.hwnd);
    if !h.is_null() && IsWindow(h) != 0 {
        DestroyWindow(h);
    }
}

/// Opens (or brings to front) the dedicated two-column taskbar settings window.
pub(crate) unsafe fn style_menu() {
    fly::close_now();
    let existing = ST.with_borrow(|s| s.hwnd);
    if !existing.is_null() && IsWindow(existing) != 0 {
        if IsWindowVisible(existing) == 0 {
            ShowWindow(existing, SW_SHOW);
        }
        SetForegroundWindow(existing);
        InvalidateRect(existing, null(), 0);
        return;
    }
    let hi = GetModuleHandleW(null());
    let cls = wide("topbar_settings_v2");
    RegisterClassW(&WNDCLASSW {
        style: CS_DROPSHADOW_FLAG,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hi,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpszClassName: cls.as_ptr(),
        ..zeroed()
    });
    let mut wa: RECT = zeroed();
    if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as *mut _, 0) == 0 {
        wa = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) };
    }
    let w = sc(WIN_W).min((wa.right - wa.left - sc(24)).max(sc(520)));
    let h = sc(WIN_H).min((wa.bottom - wa.top - sc(24)).max(sc(380)));
    let x = wa.left + ((wa.right - wa.left - w) / 2).max(0);
    let y = wa.top + ((wa.bottom - wa.top - h) / 2).max(0);
    let title = wide(t!("Настройки панели WinRust", "WinRust Bar Settings", ja: "WinRust バー設定", pt: "Configurações da Barra WinRust", zh: "WinRust 任务栏设置"));
    let ex = if BAR.load(Relaxed) == 0 { WS_EX_APPWINDOW } else { WS_EX_TOPMOST | WS_EX_TOOLWINDOW };
    let hw = CreateWindowExW(ex, cls.as_ptr(), title.as_ptr(), WS_POPUP | WS_CLIPCHILDREN, x, y, w, h, null_mut(), null_mut(), hi, null());
    if hw.is_null() {
        return;
    }
    SetWindowRgn(hw, CreateRoundRectRgn(0, 0, w + 1, h + 1, rr(16), rr(16)), 1);
    ST.with_borrow_mut(|s| {
        s.hwnd = hw;
        s.scroll = 0;
        s.reset_confirm = false;
        s.focus = EditFocus::None;
        s.sel_all = false;
        s.hover = None;
        s.slider_drag = None;
        s.sb_drag = None;
        s.win_drag = None;
    });
    SetTimer(hw, TIMER_CLOCK, 1000, None);
    ShowWindow(hw, SW_SHOW);
    SetForegroundWindow(hw);
    InvalidateRect(hw, null(), 0);
}

pub(crate) fn style_name(s: i18n::style::Style) -> &'static str {
    use i18n::style::Style::*;
    match s {
        Normal => t!("Обычный", "Normal", ja: "通常", pt: "Normal", zh: "默认石墨"),
        Terminal => t!("Терминал", "Terminal", ja: "ターミナル", pt: "Terminal", zh: "终端"),
        Dock => t!("Плавающий док", "Floating dock", ja: "フローティング ドック", pt: "Dock flutuante", zh: "悬浮停靠"),
        Tiling => t!("Тайлинг", "Tiling", ja: "タイル表示", pt: "Lado a lado", zh: "平铺"),
        Road => t!("Белая дорога", "White road", ja: "白い道", pt: "Estrada branca", zh: "白色道路"),
        Ruby => t!("Рубин", "Ruby", ja: "ルビー", pt: "Rubi", zh: "红宝石"),
        Win98 => "Windows 98",
        Win7 => "Windows 7",
    }
}

pub(crate) fn side_name(s: i18n::style::Side) -> &'static str {
    use i18n::style::Side::*;
    match s {
        Bottom => t!("Снизу", "Bottom", ja: "下", pt: "Embaixo", zh: "底部"),
        Top => t!("Сверху", "Top", ja: "上", pt: "Em cima", zh: "顶部"),
        Left => t!("Слева", "Left", ja: "左", pt: "Esquerda", zh: "左侧"),
        Right => t!("Справа", "Right", ja: "右", pt: "Direita", zh: "右侧"),
    }
}

/// Effective bar opacity percentage (raises to 100 % when `DynamicOpaque` is active and a window is maximized).
pub(crate) unsafe fn effective_opacity_pct() -> u8 {
    if crate::opt(Opt::DynamicOpaque) != 0 && crate::has_maximized_window() {
        100
    } else {
        i18n::style::bar_opacity()
    }
}

/// Bar transparency (the window is layered; 100 % = opaque).
pub(crate) unsafe fn apply_opacity(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    let pct = effective_opacity_pct();
    LAST_OPACITY_PCT.set(pct);
    SetLayeredWindowAttributes(hwnd, 0, (255 * pct as u32 / 100) as u8, LWA_ALPHA);
}

/// Updates bar & secondary bars only when `DynamicOpaque` flips the effective opacity percentage.
pub(crate) unsafe fn sync_dynamic_opacity(bar: HWND) {
    if bar.is_null() {
        return;
    }
    let pct = effective_opacity_pct();
    if LAST_OPACITY_PCT.get() != pct {
        apply_opacity(bar);
        second::invalidate();
    }
}

/// Repaints the bar (when running) and the settings window in the new look; `moved` = edge or size changed.
pub(crate) unsafe fn relook(moved: bool) {
    let bar = BAR.load(Relaxed) as HWND;
    if !bar.is_null() && IsWindow(bar) != 0 {
        place(bar);
        if moved {
            bar_anim(bar);
        }
        apply_opacity(bar);
        second::invalidate();
        InvalidateRect(bar, null(), 0);
    }
    let sh = ST.with_borrow(|s| s.hwnd);
    if !sh.is_null() && IsWindow(sh) != 0 {
        let mut cr: RECT = zeroed();
        GetClientRect(sh, &mut cr);
        SetWindowRgn(sh, CreateRoundRectRgn(0, 0, cr.right + 1, cr.bottom + 1, rr(16), rr(16)), 1);
        InvalidateRect(sh, null(), 0);
    }
}

/// Resets *every* taskbar setting back to defaults (preserving saved looks).
/// Fixes the earlier gap where `power_shown`, `stick`, `second::enabled`, and pinned tray apps were skipped.
pub(crate) unsafe fn reset_everything() {
    i18n::style::reset_all();
    crate::OPTS.iter().for_each(|o| crate::set_opt(o.0, 0));
    crate::set_power_shown(true);
    crate::set_stick(false);
    second::set_enabled(true);
    tray::clear_shown();
    if BAR.load(Relaxed) != 0 {
        reload_icons();
    }
    relook(true);
}

/// Serializes a `Theme` to a portable one-line string (`name\tstyle\topacity\tbg=RRGGBB;...`).
pub(crate) fn encode_theme(th: &i18n::style::Theme) -> String {
    let mut cols = String::new();
    for (i, &v) in th.colors.iter().enumerate() {
        if v != u32::MAX {
            cols.push_str(&format!("{}={:02X}{:02X}{:02X};", i18n::style::COLOR_NAMES[i], v & 255, (v >> 8) & 255, (v >> 16) & 255));
        }
    }
    format!("{}\t{}\t{}\t{}", th.name.replace(['\t', '\r', '\n'], " "), th.style.name(), th.opacity.clamp(30, 100), cols)
}

/// Parses a one-line exported theme string (either tab-separated or `|`-separated).
pub(crate) fn decode_theme(raw: &str) -> Option<i18n::style::Theme> {
    let line = raw.lines().map(str::trim).find(|l| !l.is_empty())?;
    let sep = if line.contains('\t') { '\t' } else { '|' };
    let mut parts = line.splitn(4, sep);
    let name = parts.next()?.trim();
    if name.is_empty() {
        return None;
    }
    let style_str = parts.next()?.trim();
    let style = i18n::style::ALL.into_iter().find(|s| s.name().eq_ignore_ascii_case(style_str))?;
    let opacity = parts.next()?.trim().parse::<u8>().ok()?.clamp(30, 100);
    let mut colors = [u32::MAX; 7];
    if let Some(rest) = parts.next() {
        for pair in rest.split([';', ',']) {
            if let Some((k, v)) = pair.split_once('=') {
                let hex = v.trim().trim_start_matches('#');
                if let (Some(idx), Ok(val)) = (i18n::style::COLOR_NAMES.iter().position(|n| *n == k.trim()), u32::from_str_radix(hex, 16)) {
                    if val <= 0xFFFFFF {
                        colors[idx] = winrust_common::style::rgb((val >> 16) as u8, (val >> 8) as u8, val as u8);
                    }
                }
            }
        }
    }
    Some(i18n::style::Theme { name: name.chars().take(40).collect(), style, colors, opacity })
}

fn hex_of(c: u32) -> String {
    format!("#{:02X}{:02X}{:02X}", c & 255, (c >> 8) & 255, (c >> 16) & 255)
}

fn set_toast(s: &mut State, msg: impl Into<String>) {
    s.toast = Some((msg.into(), unsafe { now_ms() }));
}

fn tab_meta(tab: Tab) -> (&'static str, &'static str, &'static str) {
    match tab {
        Tab::Appearance => (
            "\u{E790}",
            t!("Внешний вид", "Appearance", ja: "外観", pt: "Aparência", zh: "外观与主题"),
            t!("Тема, цвета, прозрачность и язык", "Theme, colors, opacity and language", ja: "テーマ、色、透明度、言語", pt: "Tema, cores, opacidade e idioma", zh: "主题预设、透明度、自定义颜色与界面语言"),
        ),
        Tab::Looks => (
            "\u{E8F1}",
            t!("Сохранённые виды", "Saved looks", ja: "保存した外観", pt: "Aparências salvas", zh: "已保存的外观"),
            t!("Сохраняйте, переименовывайте и делитесь наборами", "Save, rename, export and import presets", ja: "外観の保存・名前変更・共有", pt: "Salve, renomeie e compartilhe conjuntos", zh: "自定义命名、重命名及剪贴板导入导出"),
        ),
        Tab::Layout => (
            "\u{E740}",
            t!("Позиция и размер", "Layout & Size", ja: "位置とサイズ", pt: "Posição e tamanho", zh: "位置与尺寸"),
            t!("Край экрана, высота, масштаб и автоскрытие", "Screen edge, height, scaling and auto-hide", ja: "配置、高さ、拡大率、自動非表示", pt: "Borda da tela, altura, escala e ocultar", zh: "停靠边缘、精确高度、缩放与智能隐藏"),
        ),
        Tab::Buttons => (
            "\u{E8A9}",
            t!("Кнопки и действия", "Buttons & Actions", ja: "ボタンと動作", pt: "Botões e ações", zh: "按钮与交互"),
            t!("Выравнивание, системные кнопки, мышь и превью", "Alignment, visible buttons, mouse and previews", ja: "配置、表示ボタン、マウス操作、プレビュー", pt: "Alinhamento, botões, mouse e miniaturas", zh: "对齐方式、按钮显隐、鼠标手势与缩略图"),
        ),
        Tab::ClockTray => (
            "\u{E823}",
            t!("Часы и трей", "Clock & Tray", ja: "時計とトレイ", pt: "Relógio e bandeja", zh: "时钟与托盘"),
            t!("Формат времени, системные индикаторы и значки", "Time format, status items and tray icons", ja: "時刻形式、システム領域、トレイアイコン", pt: "Formato de hora, status e ícones da bandeja", zh: "时间日期格式、状态栏元素与托盘图标管理"),
        ),
        Tab::Monitors => (
            "\u{E7F4}",
            t!("Окна и мониторы", "Windows & Monitors", ja: "ウィンドウと画面", pt: "Janelas e monitores", zh: "窗口与显示器"),
            t!("Прилипание, второй экран, Alt+Tab и уведомления", "Snapping, secondary bars, Alt+Tab and toasts", ja: "吸着、マルチモニター、Alt+Tab、通知", pt: "Ajuste, vários monitores, Alt+Tab e avisos", zh: "窗口吸附、副屏任务栏过滤、Alt+Tab 与通知"),
        ),
    }
}

unsafe fn win_fonts(s: &mut State) -> [HFONT; 6] {
    let key = key_of((SCALE.get().to_bits(), ui_face(), winrust_common::style::icon_face()));
    if s.fonts.1 == key && !s.fonts.0[0].is_null() {
        return s.fonts.0;
    }
    for f in s.fonts.0 {
        if !f.is_null() {
            DeleteObject(f);
        }
    }
    let face = wide(ui_face());
    let gface = wide(winrust_common::style::icon_face());
    let mono = wide("Consolas");
    let mk = |f: &[u16], px: i32, wt: i32| CreateFontW(-sc(px), 0, 0, 0, wt, 0, 0, 0, 1, 0, 0, 5, 0, f.as_ptr());
    let fs = [
        mk(&face, 13, 400),  // 0 body
        mk(&face, 11, 400),  // 1 small
        mk(&face, 13, 600),  // 2 bold
        mk(&face, 18, 600),  // 3 title
        mk(&gface, 15, 400), // 4 glyph
        mk(&mono, 11, 400),  // 5 mono
    ];
    s.fonts = (fs, key);
    fs
}

unsafe fn anim_val(s: &mut State, key: u32, target: bool, busy: &mut bool) -> f32 {
    let now = now_ms();
    let goal = if target { 1.0 } else { 0.0 };
    let e = s.anims.entry(key).or_insert((goal, target, now));
    if e.1 != target {
        e.1 = target;
        e.2 = now;
    }
    let dt = (now.saturating_sub(e.2) as f32 / 150.0).min(1.0);
    if (e.0 - goal).abs() < 0.005 {
        e.0 = goal;
    } else {
        e.0 += (goal - e.0) * (dt * 0.55 + 0.25).min(1.0);
        if (e.0 - goal).abs() >= 0.005 {
            *busy = true;
        } else {
            e.0 = goal;
        }
    }
    e.0
}

fn luma(c: u32) -> u32 {
    let (r, g, b) = (c & 255, (c >> 8) & 255, (c >> 16) & 255);
    (r * 299 + g * 587 + b * 114) / 1000
}

fn is_light_surface() -> bool {
    luma(pal().bg) > 140
}

fn fg_on(bg: u32) -> u32 {
    if luma(bg) > 165 { rgb(20, 20, 24) } else { rgb(255, 255, 255) }
}

unsafe fn draw_check(dc: HDC, cx: i32, cy: i32, r: i32, col: u32) {
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let argb = 0xFF00_0000 | (col & 255) << 16 | (col & 0xFF00) | (col >> 16 & 255);
    let mut pen: *mut GpPen = null_mut();
    let w = (sc(18) as f32 / 10.0).max(1.5);
    if GdipCreatePen1(argb, w, UnitPixel, &mut pen) == 0 && !pen.is_null() {
        GdipSetPenStartCap(pen, LineCapRound);
        GdipSetPenEndCap(pen, LineCapRound);
        let (x, y, s) = (cx as f32, cy as f32, r as f32);
        GdipDrawLine(g, pen, x - s * 0.42, y + s * 0.02, x - s * 0.10, y + s * 0.34);
        GdipDrawLine(g, pen, x - s * 0.10, y + s * 0.34, x + s * 0.44, y - s * 0.30);
        GdipDeletePen(pen);
    }
    GdipDeleteGraphics(g);
}

unsafe fn draw_surface(dc: HDC, rc: RECT, base: u32, rad: i32) {
    let light = is_light_surface();
    if light {
        fill(dc, RECT { left: rc.left, top: rc.top + sc(1), right: rc.right, bottom: rc.bottom + sc(2) }, mix(pal().bg, pal().dim, 0.14), rad);
    }
    let border = if light { mix(pal().bg, pal().line, 0.92) } else { mix(base, pal().text, 0.08) };
    fill(dc, rc, border, rad);
    fill(dc, RECT { left: rc.left + 1, top: rc.top + 1, right: rc.right - 1, bottom: rc.bottom - 1 }, base, (rad - 2).max(0));
}

unsafe fn draw_switch(dc: HDC, rc: RECT, t: f32) {
    let h = rc.bottom - rc.top;
    let off_col = if is_light_surface() { mix(pal().bg, pal().dim, 0.42) } else { mix(card(), pal().text, 0.18) };
    fill(dc, rc, mix(off_col, pal().accent, t), h);
    let kr = (h / 2 - sc(3)).max(sc(4));
    let kx = rc.left + h / 2 + ((rc.right - rc.left - h) as f32 * t) as i32;
    let ky = (rc.top + rc.bottom) / 2;
    fill(dc, RECT { left: kx - kr - 1, top: ky - kr, right: kx + kr + 1, bottom: ky + kr + sc(2) }, mix(off_col, rgb(0, 0, 0), 0.18), 2 * kr + 2);
    fill(dc, RECT { left: kx - kr, top: ky - kr, right: kx + kr, bottom: ky + kr }, rgb(255, 255, 255), 2 * kr);
}

unsafe fn draw_slider(dc: HDC, rc: RECT, frac: f32, active: bool) {
    let pad = sc(10);
    let (l, r, m, th) = (rc.left + pad, rc.right - pad, (rc.top + rc.bottom) / 2, sc(3));
    if r <= l {
        return;
    }
    let track_bg = if is_light_surface() { mix(pal().bg, pal().dim, 0.30) } else { mix(card(), pal().text, 0.15) };
    fill(dc, RECT { left: l, top: m - th, right: r, bottom: m + th }, track_bg, 2 * th);
    let x = l + ((r - l) as f32 * frac.clamp(0.0, 1.0)) as i32;
    fill(dc, RECT { left: l, top: m - th, right: x.max(l + 2 * th), bottom: m + th }, pal().accent, 2 * th);
    let kr = sc(if active { 9 } else { 8 });
    let ring = if is_light_surface() { mix(pal().dim, rgb(0, 0, 0), 0.16) } else { rgb(0, 0, 0) };
    fill(dc, RECT { left: x - kr - 1, top: m - kr - 1, right: x + kr + 1, bottom: m + kr + sc(2) }, mix(card(), ring, 0.32), 2 * kr + 2);
    fill(dc, RECT { left: x - kr, top: m - kr, right: x + kr, bottom: m + kr }, rgb(255, 255, 255), 2 * kr);
    let ir = sc(if active { 4 } else { 3 });
    fill(dc, RECT { left: x - ir, top: m - ir, right: x + ir, bottom: m + ir }, pal().accent, 2 * ir);
}

unsafe fn draw_mini_bar(dc: HDC, rc: RECT, fonts: [HFONT; 6]) {
    let p = pal();
    let light = is_light_surface();
    // Stylized miniature wallpaper area behind the mini taskbar (contrasts clearly against both light & dark bars)
    let wall = if light { mix(rgb(214, 224, 240), p.accent, 0.24) } else { mix(rgb(14, 18, 30), p.accent, 0.18) };
    draw_surface(dc, rc, wall, sc(12));
    // Soft decorative accent orbs inside the miniature wallpaper so opacity feels tangible
    let cx1 = rc.left + (rc.right - rc.left) / 4;
    let cy1 = rc.top + (rc.bottom - rc.top) / 2;
    fill(dc, RECT { left: cx1 - sc(44), top: cy1 - sc(24), right: cx1 + sc(44), bottom: cy1 + sc(24) }, mix(wall, p.accent, if light { 0.24 } else { 0.30 }), sc(48));
    let cx2 = rc.right - (rc.right - rc.left) / 4;
    fill(dc, RECT { left: cx2 - sc(36), top: cy1 - sc(18), right: cx2 + sc(36), bottom: cy1 + sc(18) }, mix(wall, GOOD, if light { 0.18 } else { 0.20 }), sc(36));

    // Tiny high-contrast caption top-left
    SelectObject(dc, fonts[1]);
    let op = i18n::style::bar_opacity();
    let tag = if opt(Opt::DynamicOpaque) != 0 && op < 100 {
        tf!("Предпросмотр · {}% (макс. 100%)", "Live preview · {}% (100% max)", ja: "プレビュー · {}%", pt: "Prévia · {}%", zh: "实时预览 · {}%（最大化时 100%）", op)
    } else {
        tf!("Предпросмотр · {} · {}%", "Live preview · {} · {}%", ja: "プレビュー · {} · {}%", pt: "Prévia · {} · {}%", zh: "实时预览 · {} · {}%", style_name(style()), op)
    };
    let cap_col = mix(fg_on(wall), wall, 0.18);
    text(dc, &tag, RECT { left: rc.left + sc(14), top: rc.top + sc(8), right: rc.right - sc(14), bottom: rc.top + sc(24) }, cap_col, DT_LEFT);

    // Miniature taskbar itself (blended against `wall` using `bar_opacity`)
    let bar_col = mix(wall, p.bg, op as f32 / 100.0);
    let is_dock = style() == Style::Dock;
    let is_top = at_top();
    let bh = sc(28);
    let inset_x = if is_dock { sc(42) } else { sc(8) };
    let br = if is_top {
        RECT { left: rc.left + inset_x, top: rc.top + sc(28), right: rc.right - inset_x, bottom: rc.top + sc(28) + bh }
    } else {
        RECT { left: rc.left + inset_x, top: rc.bottom - bh - sc(if is_dock { 10 } else { 6 }), right: rc.right - inset_x, bottom: rc.bottom - sc(if is_dock { 10 } else { 6 }) }
    };
    let brad = if is_dock { bh } else { rr(6) };
    fill(dc, br, p.line, brad);
    fill(dc, RECT { left: br.left + 1, top: br.top + 1, right: br.right - 1, bottom: br.bottom - 1 }, bar_col, (brad - 2).max(0));

    let mid = (br.top + br.bottom) / 2;
    let left_align = i18n::style::align_left();
    let start_corner = i18n::style::start_left();
    let mut lx = br.left + sc(8);
    if start_corner {
        fill(dc, RECT { left: lx, top: mid - sc(5), right: lx + sc(10), bottom: mid + sc(5) }, p.accent, sc(2));
        lx += sc(14);
    }
    if opt(Opt::NoGear) == 0 {
        fill(dc, RECT { left: lx, top: mid - sc(3), right: lx + sc(6), bottom: mid + sc(3) }, p.dim, sc(6));
        lx += sc(11);
    }

    // Mini center/left button cluster
    let search_w = if opt(Opt::NoSearch) != 0 { 0 } else if opt(Opt::SearchPill) != 0 { sc(40) } else { sc(12) };
    let tv_w = if opt(Opt::NoTaskView) != 0 { 0 } else { sc(12) };
    let start_w = if start_corner { 0 } else { sc(12) };
    let apps = 4;
    let gap = sc(4);
    let cluster_w = start_w + search_w + tv_w + apps * sc(16) + sc(18);
    let mut bx = if left_align { lx + sc(4) } else { ((br.left + br.right - cluster_w) / 2).max(lx + sc(4)) };

    let draw_start = |x: i32| {
        fill(dc, RECT { left: x + sc(1), top: mid - sc(5), right: x + sc(11), bottom: mid + sc(5) }, p.accent, sc(2));
    };
    let draw_search = |x: i32| {
        if opt(Opt::SearchPill) != 0 {
            fill(dc, RECT { left: x, top: mid - sc(6), right: x + sc(38), bottom: mid + sc(6) }, mix(bar_col, p.text, 0.1), sc(12));
        } else {
            fill(dc, RECT { left: x + sc(2), top: mid - sc(4), right: x + sc(10), bottom: mid + sc(4) }, p.dim, sc(8));
        }
    };
    if !start_corner && opt(Opt::StartFirst) != 0 {
        draw_start(bx);
        bx += start_w + gap;
    }
    if search_w > 0 {
        draw_search(bx);
        bx += search_w + gap;
    }
    if tv_w > 0 {
        fill(dc, RECT { left: bx + sc(1), top: mid - sc(4), right: bx + sc(11), bottom: mid + sc(4) }, mix(bar_col, p.text, 0.28), sc(2));
        bx += tv_w + gap;
    }
    if !start_corner && opt(Opt::StartFirst) == 0 {
        draw_start(bx);
        bx += start_w + gap;
    }

    let app_cols = [p.accent, rgb(88, 180, 120), rgb(235, 168, 60), rgb(175, 125, 240)];
    for (k, col) in app_cols.into_iter().enumerate() {
        let ar = RECT { left: bx, top: br.top + sc(3), right: bx + sc(16), bottom: br.bottom - sc(3) };
        if k == 0 {
            fill(dc, ar, mix(p.active, p.accent, 0.16), sc(4));
        }
        fill(dc, RECT { left: bx + sc(4), top: mid - sc(5), right: bx + sc(12), bottom: mid + sc(3) }, col, sc(3));
        if k <= 1 {
            let ic = if k == 0 { p.accent } else { p.dim };
            match opt(Opt::Indicator) {
                1 => fill(dc, RECT { left: bx + sc(2), top: br.bottom - sc(3), right: bx + sc(14), bottom: br.bottom - sc(1) }, ic, sc(1)),
                2 => fill(dc, RECT { left: bx + sc(6), top: br.bottom - sc(5), right: bx + sc(10), bottom: br.bottom - sc(1) }, ic, sc(4)),
                _ => {
                    let pw = if k == 0 { sc(10) } else { sc(5) };
                    fill(dc, RECT { left: bx + (sc(16) - pw) / 2, top: br.bottom - sc(4), right: bx + (sc(16) + pw) / 2, bottom: br.bottom - sc(2) }, ic, sc(2));
                }
            }
        }
        bx += sc(16) + gap;
    }

    // Mini right group: clock + status dots
    let (tm, _) = clock_texts();
    let rx = br.right - sc(if opt(Opt::NoShowDesk) != 0 { 6 } else { 10 });
    SelectObject(dc, fonts[1]);
    text(dc, &tm, RECT { left: rx - sc(62), top: br.top, right: rx, bottom: br.bottom }, p.text, DT_RIGHT);
    let mut sx = rx - sc(66);
    if power_shown() {
        fill(dc, RECT { left: sx - sc(12), top: mid - sc(3), right: sx - sc(6), bottom: mid + sc(3) }, p.dim, sc(6));
        sx -= sc(14);
    }
    fill(dc, RECT { left: sx - sc(18), top: mid - sc(3), right: sx - sc(2), bottom: mid + sc(3) }, mix(bar_col, p.text, 0.25), sc(6));
    if opt(Opt::NoLang) == 0 {
        sx -= sc(22);
        fill(dc, RECT { left: sx - sc(12), top: mid - sc(3), right: sx, bottom: mid + sc(3) }, p.dim, sc(3));
    }
}

unsafe fn draw_theme_card(dc: HDC, rc: RECT, st: i18n::style::Style, pal_idx: usize, selected: bool, hot: bool, fonts: [HFONT; 6]) {
    let tp = &i18n::style::PALS[pal_idx];
    let rad = sc(10);
    let ring = if selected { pal().accent } else if hot { mix(pal().line, pal().text, 0.35) } else { pal().line };
    fill(dc, rc, ring, rad);
    let bw = if selected { sc(2) } else { 1 };
    let inner = RECT { left: rc.left + bw, top: rc.top + bw, right: rc.right - bw, bottom: rc.bottom - bw };
    fill(dc, inner, card(), (rad - bw).max(0));

    // Mini palette strip preview
    let pv = RECT { left: inner.left + sc(6), top: inner.top + sc(6), right: inner.right - sc(6), bottom: inner.top + sc(34) };
    let pv_rad = if st.square() { 0 } else { sc(6) };
    fill(dc, pv, tp.line, pv_rad);
    fill(dc, RECT { left: pv.left + 1, top: pv.top + 1, right: pv.right - 1, bottom: pv.bottom - 1 }, tp.bg, (pv_rad - 1).max(0));
    let bar_r = if st == Style::Dock {
        RECT { left: pv.left + sc(16), top: pv.bottom - sc(11), right: pv.right - sc(16), bottom: pv.bottom - sc(3) }
    } else if st == Style::Tiling {
        RECT { left: pv.left + sc(2), top: pv.top + sc(2), right: pv.right - sc(2), bottom: pv.top + sc(10) }
    } else {
        RECT { left: pv.left + sc(2), top: pv.bottom - sc(10), right: pv.right - sc(2), bottom: pv.bottom - sc(2) }
    };
    fill(dc, bar_r, mix(tp.bg, tp.text, 0.08), if st == Style::Dock { sc(8) } else { 0 });
    let mx = (bar_r.left + bar_r.right) / 2;
    let my = (bar_r.top + bar_r.bottom) / 2;
    fill(dc, RECT { left: mx - sc(12), top: my - sc(2), right: mx - sc(8), bottom: my + sc(2) }, tp.accent, if st.square() { 0 } else { sc(2) });
    fill(dc, RECT { left: mx - sc(5), top: my - sc(2), right: mx + sc(3), bottom: my + sc(2) }, tp.text, if st.square() { 0 } else { sc(2) });
    fill(dc, RECT { left: mx + sc(6), top: my - sc(2), right: mx + sc(10), bottom: my + sc(2) }, tp.dim, if st.square() { 0 } else { sc(2) });
    // Mini accent dot in wallpaper area
    fill(dc, RECT { left: pv.left + sc(8), top: pv.top + sc(7), right: pv.left + sc(26), bottom: pv.top + sc(11) }, tp.accent, sc(4));

    // Name & check/beta
    let foot = RECT { left: inner.left + sc(6), top: pv.bottom + sc(2), right: inner.right - sc(6), bottom: inner.bottom - sc(2) };
    let mut rx = foot.right;
    if selected {
        let d = sc(15);
        let cy = (foot.top + foot.bottom) / 2;
        fill(dc, RECT { left: rx - d, top: cy - d / 2, right: rx, bottom: cy + d / 2 }, pal().accent, d);
        draw_check(dc, rx - d / 2, cy, d / 2, fg_on(pal().accent));
        rx -= d + sc(4);
    }
    if st.beta() {
        let bw = sc(32);
        let cy = (foot.top + foot.bottom) / 2;
        let br = RECT { left: rx - bw, top: cy - sc(7), right: rx, bottom: cy + sc(7) };
        fill(dc, br, mix(card(), BAD, 0.16), sc(6));
        SelectObject(dc, fonts[1]);
        text(dc, "BETA", br, BAD, DT_CENTER);
        rx -= bw + sc(3);
    }
    SelectObject(dc, if selected { fonts[2] } else { fonts[1] });
    text(dc, style_name(st), RECT { right: rx, ..foot }, if selected { pal().accent } else { pal().text }, DT_LEFT);
}

unsafe fn draw_button_pill(dc: HDC, rc: RECT, label: &str, primary: bool, danger: bool, hot: bool, font: HFONT) {
    let base = if primary {
        if hot { mix(pal().accent, rgb(255, 255, 255), 0.12) } else { pal().accent }
    } else if danger {
        if hot { BAD } else { mix(card(), BAD, 0.14) }
    } else if hot {
        mix(card(), pal().text, 0.11)
    } else {
        mix(card(), pal().text, 0.05)
    };
    let fg = if primary {
        fg_on(pal().accent)
    } else if danger {
        if hot { rgb(255, 255, 255) } else { BAD }
    } else {
        pal().text
    };
    fill(dc, rc, base, sc(7));
    SelectObject(dc, font);
    text(dc, label, rc, fg, DT_CENTER);
}

unsafe fn draw_input_box(dc: HDC, rc: RECT, value: &str, placeholder: &str, focused: bool, sel_all: bool, font: HFONT, busy: &mut bool) {
    let border = if focused { pal().accent } else { pal().line };
    fill(dc, rc, border, sc(8));
    let inner = RECT { left: rc.left + sc(if focused { 2 } else { 1 }), top: rc.top + sc(if focused { 2 } else { 1 }), right: rc.right - sc(if focused { 2 } else { 1 }), bottom: rc.bottom - sc(if focused { 2 } else { 1 }) };
    fill(dc, inner, if is_light_surface() { rgb(255, 255, 255) } else { mix(pal().bg, card(), 0.5) }, sc(6));
    let tr = RECT { left: inner.left + sc(10), top: inner.top, right: inner.right - sc(10), bottom: inner.bottom };
    SelectObject(dc, font);
    if value.is_empty() {
        text(dc, placeholder, tr, pal().dim, DT_LEFT);
        if focused {
            if now_ms() / 530 % 2 == 0 {
                fill(dc, RECT { left: tr.left, top: tr.top + sc(6), right: tr.left + sc(2), bottom: tr.bottom - sc(6) }, pal().accent, 0);
            }
            *busy = true;
        }
    } else {
        let mut mr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let wv = wide(value);
        DrawTextW(dc, wv.as_ptr(), -1, &mut mr, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        let tw = (mr.right - mr.left).min(tr.right - tr.left);
        if focused && sel_all {
            fill(dc, RECT { left: tr.left - sc(1), top: tr.top + sc(5), right: tr.left + tw + sc(2), bottom: tr.bottom - sc(5) }, mix(pal().accent, card(), 0.45), sc(3));
        }
        text(dc, value, tr, pal().text, DT_LEFT);
        if focused {
            if !sel_all && now_ms() / 530 % 2 == 0 {
                let cx = (tr.left + tw + 1).min(tr.right - sc(2));
                fill(dc, RECT { left: cx, top: tr.top + sc(6), right: cx + sc(2), bottom: tr.bottom - sc(6) }, pal().accent, 0);
            }
            *busy = true;
        }
    }
}

struct Builder<'a> {
    dc: HDC,
    s: &'a mut State,
    fonts: [HFONT; 6],
    x: i32,
    w: i32,
    y: i32,
    busy: &'a mut bool,
    clip_top: i32,
    clip_bot: i32,
}

impl<'a> Builder<'a> {
    fn is_hot(&self, h: &Hit) -> bool {
        self.s.hover.as_ref() == Some(h)
    }
    fn push_hit(&mut self, rc: RECT, h: Hit) {
        if rc.bottom > self.clip_top && rc.top < self.clip_bot {
            let clamped = RECT { top: rc.top.max(self.clip_top), bottom: rc.bottom.min(self.clip_bot), ..rc };
            self.s.hits.push((clamped, h, true));
        }
    }
    unsafe fn section(&mut self, title: &str) {
        self.y += sc(14);
        SelectObject(self.dc, self.fonts[2]);
        text(self.dc, title, RECT { left: self.x + sc(2), top: self.y, right: self.x + self.w, bottom: self.y + sc(20) }, pal().dim, DT_LEFT);
        self.y += sc(24);
    }
    unsafe fn card_start(&mut self, h: i32) -> RECT {
        let rc = RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + h };
        draw_surface(self.dc, rc, card(), sc(12));
        rc
    }
    unsafe fn divider(&mut self, y: i32) {
        fill(self.dc, RECT { left: self.x + sc(16), top: y, right: self.x + self.w - sc(16), bottom: y + 1 }, mix(card(), pal().line, 0.85), 0);
    }
    unsafe fn switch_row(&mut self, ry: i32, rh: i32, label: &str, sub: Option<&str>, on: bool, anim_key: u32, hit: Hit, div: bool) {
        let row = RECT { left: self.x + 1, top: ry, right: self.x + self.w - 1, bottom: ry + rh };
        if self.is_hot(&hit) {
            fill(self.dc, RECT { left: row.left + sc(4), top: row.top + sc(2), right: row.right - sc(4), bottom: row.bottom - sc(2) }, mix(card(), pal().hover, 0.85), sc(8));
        }
        let sw_w = sc(40);
        let sw_h = sc(22);
        let sw = RECT { left: row.right - sc(16) - sw_w, top: (ry + ry + rh - sw_h) / 2, right: row.right - sc(16), bottom: (ry + ry + rh + sw_h) / 2 };
        let tr = RECT { left: row.left + sc(16), top: ry, right: sw.left - sc(12), bottom: ry + rh };
        if let Some(sub) = sub {
            let mid = (ry + ry + rh) / 2;
            SelectObject(self.dc, self.fonts[0]);
            text(self.dc, label, RECT { top: ry + sc(6), bottom: mid + sc(2), ..tr }, pal().text, DT_LEFT);
            SelectObject(self.dc, self.fonts[1]);
            text(self.dc, sub, RECT { top: mid - sc(1), bottom: ry + rh - sc(5), ..tr }, pal().dim, DT_LEFT);
        } else {
            SelectObject(self.dc, self.fonts[0]);
            text(self.dc, label, tr, pal().text, DT_LEFT);
        }
        let t = anim_val(self.s, anim_key, on, self.busy);
        draw_switch(self.dc, sw, t);
        if div {
            self.divider(ry + rh);
        }
        self.push_hit(row, hit);
    }
    unsafe fn segmented_row(&mut self, ry: i32, rh: i32, label: &str, opts: &[(&str, Hit)], active: usize, div: bool) {
        let row = RECT { left: self.x + sc(16), top: ry, right: self.x + self.w - sc(16), bottom: ry + rh };
        SelectObject(self.dc, self.fonts[0]);
        text(self.dc, label, RECT { top: ry + sc(8), bottom: ry + sc(26), ..row }, pal().text, DT_LEFT);
        let seg = RECT { left: row.left, top: ry + sc(30), right: row.right, bottom: ry + rh - sc(10) };
        let bg = if is_light_surface() { mix(pal().bg, pal().line, 0.55) } else { mix(pal().bg, card(), 0.35) };
        fill(self.dc, seg, bg, sc(8));
        let n = opts.len().max(1) as i32;
        let pad = sc(3);
        let inner_w = (seg.right - seg.left - 2 * pad).max(1);
        for (i, (text_lbl, hit)) in opts.iter().enumerate() {
            let l = seg.left + pad + inner_w * i as i32 / n;
            let r = seg.left + pad + inner_w * (i as i32 + 1) / n;
            let cell = RECT { left: l + 1, top: seg.top + pad, right: r - 1, bottom: seg.bottom - pad };
            let is_act = i == active;
            if is_act {
                fill(self.dc, cell, pal().accent, sc(6));
            } else if self.is_hot(hit) {
                fill(self.dc, cell, mix(bg, pal().text, 0.08), sc(6));
            }
            SelectObject(self.dc, if is_act { self.fonts[2] } else { self.fonts[1] });
            text(self.dc, text_lbl, cell, if is_act { fg_on(pal().accent) } else { pal().text }, DT_CENTER);
            self.push_hit(cell, hit.clone());
        }
        if div {
            self.divider(ry + rh);
        }
    }
    unsafe fn slider_row(&mut self, ry: i32, rh: i32, label: &str, readout: &str, frac: f32, kind: SliderKind, can_reset: bool, div: bool) {
        let left = self.x + sc(16);
        let right = self.x + self.w - sc(16);
        let mut rx = right;
        if can_reset {
            let br = RECT { left: rx - sc(24), top: ry + sc(8), right: rx, bottom: ry + sc(28) };
            let rhit = Hit::SliderReset(kind);
            if self.is_hot(&rhit) {
                fill(self.dc, br, mix(card(), pal().text, 0.12), sc(6));
            }
            SelectObject(self.dc, self.fonts[4]);
            text(self.dc, "\u{E7A7}", br, if self.is_hot(&rhit) { pal().accent } else { pal().dim }, DT_CENTER);
            self.push_hit(br, rhit);
            rx -= sc(28);
        }
        // Value readout badge
        let badge = RECT { left: rx - sc(66), top: ry + sc(9), right: rx, bottom: ry + sc(27) };
        fill(self.dc, badge, mix(card(), pal().accent, 0.13), sc(6));
        SelectObject(self.dc, self.fonts[5]);
        text(self.dc, readout, badge, pal().accent, DT_CENTER);
        SelectObject(self.dc, self.fonts[0]);
        text(self.dc, label, RECT { left, top: ry + sc(8), right: badge.left - sc(8), bottom: ry + sc(28) }, pal().text, DT_LEFT);

        let track_rc = RECT { left, top: ry + sc(32), right, bottom: ry + rh - sc(6) };
        let shit = Hit::Slider(kind);
        let active = self.is_hot(&shit) || self.s.slider_drag.is_some_and(|(k, _)| k == kind);
        draw_slider(self.dc, track_rc, frac, active);
        self.push_hit(track_rc, shit);
        if div {
            self.divider(ry + rh);
        }
    }
}

unsafe fn paint_tab(b: &mut Builder<'_>) {
    use i18n::style as st;
    match b.s.tab {
        Tab::Appearance => {
            let pvh = sc(84);
            let pv = RECT { left: b.x, top: b.y + sc(8), right: b.x + b.w, bottom: b.y + sc(8) + pvh };
            draw_mini_bar(b.dc, pv, b.fonts);
            b.y = pv.bottom;

            b.section(t!("Тема оформления", "Theme", ja: "テーマ", pt: "Tema", zh: "预设主题"));
            let cols = 4;
            let gap = sc(8);
            let cw = (b.w - gap * (cols - 1)) / cols;
            let ch = sc(64);
            let cur_style = style();
            for (k, &s) in st::ALL.iter().enumerate() {
                let col = k as i32 % cols;
                let row = k as i32 / cols;
                let rc = RECT { left: b.x + col * (cw + gap), top: b.y + row * (ch + gap), right: b.x + col * (cw + gap) + cw, bottom: b.y + row * (ch + gap) + ch };
                let hit = Hit::Theme(k);
                draw_theme_card(b.dc, rc, s, k, s == cur_style, b.is_hot(&hit), b.fonts);
                b.push_hit(rc, hit);
            }
            b.y += 2 * ch + gap;

            b.section(t!("Прозрачность и индикатор", "Opacity & Indicator", ja: "透明度とインジケーター", pt: "Opacidade e indicador", zh: "透明度与活动指示条"));
            let (sh, th, gh) = (sc(62), sc(56), sc(68));
            let c = b.card_start(sh + th + gh);
            let op = st::bar_opacity();
            b.slider_row(c.top, sh, t!("Непрозрачность панели", "Bar opacity", ja: "バーの不透明度", pt: "Opacidade da barra", zh: "任务栏不透明度"), &format!("{op} %"), (op as f32 - 30.0) / 70.0, SliderKind::Opacity, op != 100, true);
            b.switch_row(
                c.top + sh,
                th,
                t!("Непрозрачна при развёрнутом окне", "Solid when a window is maximized", ja: "最大化ウィンドウ時は不透明", pt: "Opaca com janela maximizada", zh: "最大化窗口时自动不透明"),
                Some(t!("На рабочем столе остаётся выбранная прозрачность", "Keeps your transparency on the desktop", ja: "デスクトップ上では透明度を維持", pt: "Mantém a transparência na área de trabalho", zh: "桌面空闲时保持半透明，应用最大化时切换为 100% 实色")),
                opt(Opt::DynamicOpaque) != 0,
                101,
                Hit::OptToggle(Opt::DynamicOpaque as u8, false),
                true,
            );
            let ind = opt(Opt::Indicator) as usize;
            b.segmented_row(
                c.top + sh + th,
                gh,
                t!("Стиль индикатора открытого окна", "Running window indicator", ja: "実行中インジケーター", pt: "Indicador de janela ativa", zh: "运行中窗口指示条样式"),
                &[
                    (t!("Капсула", "Pill", ja: "ピル", pt: "Pílula", zh: "胶囊条"), Hit::OptSet(Opt::Indicator as u8, 0)),
                    (t!("Линия", "Underline", ja: "下線", pt: "Linha", zh: "宽下划线"), Hit::OptSet(Opt::Indicator as u8, 1)),
                    (t!("Точка", "Dot", ja: "ドット", pt: "Ponto", zh: "极简圆点"), Hit::OptSet(Opt::Indicator as u8, 2)),
                ],
                ind.min(2),
                false,
            );
            b.y = c.bottom;

            b.section(t!("Пользовательские цвета", "Custom colors", ja: "カスタムカラー", pt: "Cores personalizadas", zh: "自定义颜色（点击色行拾色，点 ↺ 单项还原）"));
            let names = [
                t!("Фон", "Background", ja: "背景", pt: "Fundo", zh: "背景"),
                t!("Линии и рамки", "Lines and borders", ja: "線と枠", pt: "Linhas e bordas", zh: "线条与边框"),
                t!("Наведение", "Hover", ja: "ホバー", pt: "Passar o mouse", zh: "悬停"),
                t!("Нажатие и выбранное", "Pressed and selected", ja: "押下と選択", pt: "Pressionado e selecionado", zh: "按下与选中"),
                t!("Акцент", "Accent", ja: "アクセント", pt: "Destaque", zh: "强调色"),
                t!("Текст", "Text", ja: "テキスト", pt: "Texto", zh: "主文本"),
                t!("Второстепенный текст", "Secondary text", ja: "補助テキスト", pt: "Texto secundário", zh: "次要文本"),
            ];
            let cur = st::custom_colors().unwrap_or([u32::MAX; 7]);
            let p = pal();
            let now = [p.bg, p.line, p.hover, p.active, p.accent, p.text, p.dim];
            let rh = sc(40);
            let any_custom = cur.iter().any(|&v| v != u32::MAX) || op != 100;
            let foot_h = if any_custom { sc(44) } else { 0 };
            let cc = b.card_start(rh * 7 + foot_h);
            for (i, &nm) in names.iter().enumerate() {
                let ry = cc.top + i as i32 * rh;
                let changed = cur[i] != u32::MAX;
                let phit = Hit::ColorPick(i);
                let rhit = Hit::ColorReset(i);
                let reset_w = if changed { sc(30) } else { 0 };
                let row = RECT { left: cc.left + sc(4), top: ry + sc(2), right: cc.right - sc(4) - reset_w, bottom: ry + rh - sc(2) };
                if b.is_hot(&phit) {
                    fill(b.dc, row, mix(card(), pal().hover, 0.85), sc(8));
                }
                let cy = ry + rh / 2;
                let sd = sc(18);
                let sx = cc.left + sc(16);
                fill(b.dc, RECT { left: sx, top: cy - sd / 2, right: sx + sd, bottom: cy + sd / 2 }, pal().line, sd);
                fill(b.dc, RECT { left: sx + 1, top: cy - sd / 2 + 1, right: sx + sd - 1, bottom: cy + sd / 2 - 1 }, now[i], sd - 2);
                let mut rx = cc.right - sc(16);
                if changed {
                    let br = RECT { left: rx - sc(24), top: cy - sc(12), right: rx, bottom: cy + sc(12) };
                    if b.is_hot(&rhit) {
                        fill(b.dc, br, mix(card(), BAD, 0.16), sc(6));
                    }
                    SelectObject(b.dc, b.fonts[4]);
                    text(b.dc, "\u{E7A7}", br, if b.is_hot(&rhit) { BAD } else { pal().dim }, DT_CENTER);
                    b.push_hit(br, rhit);
                    rx -= sc(30);
                }
                let hx = RECT { left: rx - sc(68), top: cy - sc(10), right: rx, bottom: cy + sc(10) };
                fill(b.dc, hx, if changed { mix(card(), pal().accent, 0.14) } else { mix(card(), pal().text, 0.06) }, sc(5));
                SelectObject(b.dc, b.fonts[5]);
                text(b.dc, &hex_of(now[i]), hx, if changed { pal().accent } else { pal().dim }, DT_CENTER);
                SelectObject(b.dc, b.fonts[0]);
                text(b.dc, nm, RECT { left: sx + sd + sc(12), top: ry, right: hx.left - sc(8), bottom: ry + rh }, pal().text, DT_LEFT);
                b.push_hit(row, phit);
                if i < 6 || any_custom {
                    b.divider(ry + rh);
                }
            }
            if any_custom {
                let fy = cc.top + rh * 7;
                let btn = RECT { left: cc.left + sc(16), top: fy + sc(8), right: cc.right - sc(16), bottom: fy + foot_h - sc(8) };
                let hit = Hit::ColorsResetAll;
                draw_button_pill(b.dc, btn, t!("Вернуть цвета и прозрачность темы", "Reset colors & opacity to theme defaults", ja: "テーマの色と透明度に戻す", pt: "Restaurar cores do tema", zh: "全部恢复为当前主题默认颜色与透明度"), false, true, b.is_hot(&hit), b.fonts[1]);
                b.push_hit(btn, hit);
            }
            b.y = cc.bottom;

            b.section(t!("Язык интерфейса", "Language", ja: "表示言語", pt: "Idioma", zh: "界面语言（实时切换所有 WinRust 程序）"));
            let lc = b.card_start(sc(58));
            let langs = [i18n::Lang::En, i18n::Lang::Ru, i18n::Lang::Ja, i18n::Lang::Pt, i18n::Lang::Zh];
            let active = langs.iter().position(|&l| l == i18n::lang()).unwrap_or(0);
            let seg = RECT { left: lc.left + sc(12), top: lc.top + sc(11), right: lc.right - sc(12), bottom: lc.bottom - sc(11) };
            let bg = if is_light_surface() { mix(pal().bg, pal().line, 0.55) } else { mix(pal().bg, card(), 0.35) };
            fill(b.dc, seg, bg, sc(8));
            let pad = sc(3);
            let iw = (seg.right - seg.left - 2 * pad).max(1);
            for (i, l) in langs.into_iter().enumerate() {
                let cell = RECT { left: seg.left + pad + iw * i as i32 / 5 + 1, top: seg.top + pad, right: seg.left + pad + iw * (i as i32 + 1) / 5 - 1, bottom: seg.bottom - pad };
                let hit = Hit::Lang(i);
                if i == active {
                    fill(b.dc, cell, pal().accent, sc(6));
                } else if b.is_hot(&hit) {
                    fill(b.dc, cell, mix(bg, pal().text, 0.08), sc(6));
                }
                SelectObject(b.dc, if i == active { b.fonts[2] } else { b.fonts[1] });
                text(b.dc, l.name(), cell, if i == active { fg_on(pal().accent) } else { pal().text }, DT_CENTER);
                b.push_hit(cell, hit);
            }
            b.y = lc.bottom;
        }
        Tab::Looks => {
            b.section(t!("Сохранить текущее оформление", "Save current look", ja: "現在の外観を保存", pt: "Salvar aparência atual", zh: "保存当前外观"));
            let scard = b.card_start(sc(98));
            let inp = RECT { left: scard.left + sc(16), top: scard.top + sc(14), right: scard.right - sc(108), bottom: scard.top + sc(48) };
            let new_name = b.s.new_name.clone();
            let focused = b.s.focus == EditFocus::NewLook;
            let sel_all = b.s.sel_all;
            draw_input_box(b.dc, inp, &new_name, t!("Название (пусто = авто)…", "Name (blank = auto)…", ja: "名前 (空欄で自動)…", pt: "Nome (vazio = auto)…", zh: "输入自定义名称（留空自动编号）…"), focused, sel_all, b.fonts[0], b.busy);
            b.push_hit(inp, Hit::LookInput);
            let save_btn = RECT { left: inp.right + sc(8), top: inp.top, right: scard.right - sc(16), bottom: inp.bottom };
            draw_button_pill(b.dc, save_btn, t!("Сохранить", "Save", ja: "保存", pt: "Salvar", zh: "保存当前"), true, false, b.is_hot(&Hit::LookSave), b.fonts[2]);
            b.push_hit(save_btn, Hit::LookSave);

            let imp_btn = RECT { left: scard.left + sc(16), top: scard.top + sc(58), right: scard.right - sc(16), bottom: scard.top + sc(86) };
            draw_button_pill(b.dc, imp_btn, t!("Импортировать из буфера обмена", "Import look from clipboard", ja: "クリップボードからインポート", pt: "Importar da área de transferência", zh: "从剪贴板导入外观配置"), false, false, b.is_hot(&Hit::LookImport), b.fonts[1]);
            b.push_hit(imp_btn, Hit::LookImport);
            b.y = scard.bottom;

            let list = st::themes();
            let now = st::Theme::current("");
            b.section(t!("Мои сохранённые виды", "My saved looks", ja: "保存済みの外観", pt: "Minhas aparências", zh: "我的外观列表"));
            if list.is_empty() {
                let ec = b.card_start(sc(92));
                SelectObject(b.dc, b.fonts[4]);
                text(b.dc, "\u{E8F1}", RECT { left: ec.left, top: ec.top + sc(16), right: ec.right, bottom: ec.top + sc(44) }, pal().dim, DT_CENTER);
                SelectObject(b.dc, b.fonts[0]);
                text(b.dc, t!("Пока пусто — настройте тему и сохраните выше", "No saved looks yet — pick a theme and save it above", ja: "まだありません。上から現在の外観を保存できます", pt: "Nenhuma aparência salva ainda", zh: "暂无已保存的外观，先在上方输入名称保存一套吧"), RECT { left: ec.left + sc(20), top: ec.top + sc(44), right: ec.right - sc(20), bottom: ec.bottom - sc(14) }, pal().dim, DT_CENTER);
                b.y = ec.bottom;
            } else {
                for (i, th) in list.iter().enumerate() {
                    let base = &st::PALS[st::ALL.iter().position(|&s| s == th.style).unwrap_or(0)];
                    let c_bg = if th.colors[0] != u32::MAX { th.colors[0] } else { base.bg };
                    let c_ac = if th.colors[4] != u32::MAX { th.colors[4] } else { base.accent };
                    let c_tx = if th.colors[5] != u32::MAX { th.colors[5] } else { base.text };
                    let same = (th.style, th.colors, th.opacity) == (now.style, now.colors, now.opacity);
                    let renaming = b.s.focus == EditFocus::Rename(i);
                    let ch = sc(if renaming { 94 } else { 64 });
                    let rc = b.card_start(ch);
                    // Three overlapping color swatches
                    let sy = rc.top + sc(22);
                    for (k, col) in [c_bg, c_ac, c_tx].into_iter().enumerate() {
                        let sx = rc.left + sc(14) + k as i32 * sc(12);
                        fill(b.dc, RECT { left: sx, top: sy, right: sx + sc(18), bottom: sy + sc(18) }, pal().line, sc(18));
                        fill(b.dc, RECT { left: sx + 1, top: sy + 1, right: sx + sc(17), bottom: sy + sc(17) }, col, sc(16));
                    }
                    let tx = rc.left + sc(66);
                    if renaming {
                        let inp = RECT { left: tx, top: rc.top + sc(12), right: rc.right - sc(16), bottom: rc.top + sc(44) };
                        let buf = b.s.rename_buf.clone();
                        let sel_all = b.s.sel_all;
                        draw_input_box(b.dc, inp, &buf, "", true, sel_all, b.fonts[0], b.busy);
                        b.push_hit(inp, Hit::LookRenameInput);
                        let ok = RECT { left: rc.right - sc(148), top: rc.top + sc(54), right: rc.right - sc(86), bottom: rc.top + sc(82) };
                        let cn = RECT { left: rc.right - sc(78), top: rc.top + sc(54), right: rc.right - sc(16), bottom: rc.top + sc(82) };
                        draw_button_pill(b.dc, ok, t!("Ок", "Save", ja: "決定", pt: "OK", zh: "确定"), true, false, b.is_hot(&Hit::LookRenameSave(i)), b.fonts[1]);
                        draw_button_pill(b.dc, cn, t!("Отмена", "Cancel", ja: "中止", pt: "Cancelar", zh: "取消"), false, false, b.is_hot(&Hit::LookRenameCancel), b.fonts[1]);
                        b.push_hit(ok, Hit::LookRenameSave(i));
                        b.push_hit(cn, Hit::LookRenameCancel);
                    } else {
                        let bw_del = sc(28);
                        let bw_exp = sc(28);
                        let bw_ren = sc(28);
                        let bw_app = sc(54);
                        let by = rc.top + sc(18);
                        let bh = sc(28);
                        let mut rx = rc.right - sc(12);
                        let r_del = RECT { left: rx - bw_del, top: by, right: rx, bottom: by + bh };
                        rx -= bw_del + sc(5);
                        let r_exp = RECT { left: rx - bw_exp, top: by, right: rx, bottom: by + bh };
                        rx -= bw_exp + sc(5);
                        let r_ren = RECT { left: rx - bw_ren, top: by, right: rx, bottom: by + bh };
                        rx -= bw_ren + sc(6);
                        let r_app = RECT { left: rx - bw_app, top: by, right: rx, bottom: by + bh };
                        draw_button_pill(b.dc, r_app, if same { t!("Актив.", "Active", ja: "適用中", pt: "Ativo", zh: "当前") } else { t!("Прим.", "Apply", ja: "適用", pt: "Usar", zh: "应用") }, same, false, b.is_hot(&Hit::LookApply(i)), b.fonts[1]);
                        draw_button_pill(b.dc, r_ren, "\u{E8AC}", false, false, b.is_hot(&Hit::LookRenameStart(i)), b.fonts[4]);
                        draw_button_pill(b.dc, r_exp, "\u{E8C8}", false, false, b.is_hot(&Hit::LookExport(i)), b.fonts[4]);
                        draw_button_pill(b.dc, r_del, "\u{E74D}", false, true, b.is_hot(&Hit::LookDelete(i)), b.fonts[4]);
                        b.push_hit(r_app, Hit::LookApply(i));
                        b.push_hit(r_ren, Hit::LookRenameStart(i));
                        b.push_hit(r_exp, Hit::LookExport(i));
                        b.push_hit(r_del, Hit::LookDelete(i));

                        SelectObject(b.dc, b.fonts[2]);
                        text(b.dc, &th.name, RECT { left: tx, top: rc.top + sc(10), right: r_app.left - sc(10), bottom: rc.top + sc(32) }, if same { pal().accent } else { pal().text }, DT_LEFT);
                        SelectObject(b.dc, b.fonts[1]);
                        let sub = format!("{} · {} %", style_name(th.style), th.opacity);
                        text(b.dc, &sub, RECT { left: tx, top: rc.top + sc(32), right: r_app.left - sc(10), bottom: rc.bottom - sc(8) }, pal().dim, DT_LEFT);
                    }
                    b.y = rc.bottom + sc(8);
                }
            }
        }
        Tab::Layout => {
            b.section(t!("Расположение на экране", "Screen edge", ja: "画面の位置", pt: "Posição na tela", zh: "停靠边缘"));
            let c1 = b.card_start(sc(68));
            let s_idx = match st::side() {
                st::Side::Bottom => 0,
                st::Side::Top => 1,
                st::Side::Left => 2,
                st::Side::Right => 3,
            };
            b.segmented_row(
                c1.top,
                sc(68),
                t!("Где расположена панель", "Where the bar sits", ja: "バーを置く辺", pt: "Borda da barra", zh: "任务栏位置"),
                &[
                    (side_name(st::Side::Bottom), Hit::Side(0)),
                    (side_name(st::Side::Top), Hit::Side(1)),
                    (side_name(st::Side::Left), Hit::Side(2)),
                    (side_name(st::Side::Right), Hit::Side(3)),
                ],
                s_idx,
                false,
            );
            b.y = c1.bottom;

            b.section(t!("Высота и масштаб", "Height & Scaling", ja: "高さと拡大率", pt: "Altura e escala", zh: "尺寸与缩放"));
            let (ph, sh) = (sc(68), sc(62));
            let c2 = b.card_start(ph + sh * 3);
            let custom_h = opt(Opt::BarHeight) as i32;
            let preset_act = if custom_h == 0 { st::bar_size() as usize } else { 99 };
            b.segmented_row(
                c2.top,
                ph,
                t!("Быстрый размер панели", "Quick height preset", ja: "高さプリセット", pt: "Tamanho rápido", zh: "快速高度预设"),
                &[
                    (t!("Маленькая (34)", "Small (34)", ja: "小 (34)", pt: "Pequena (34)", zh: "小 (34px)"), Hit::BarPreset(0)),
                    (t!("Обычная (40)", "Normal (40)", ja: "標準 (40)", pt: "Normal (40)", zh: "正常 (40px)"), Hit::BarPreset(1)),
                    (t!("Большая (48)", "Large (48)", ja: "大 (48)", pt: "Grande (48)", zh: "大 (48px)"), Hit::BarPreset(2)),
                ],
                preset_act,
                true,
            );
            let h_val = if custom_h > 0 { custom_h.clamp(32, 64) } else { [34, 40, 48][st::bar_size() as usize % 3] };
            b.slider_row(c2.top + ph, sh, t!("Точная высота панели", "Exact bar height", ja: "バーの高さ", pt: "Altura exata", zh: "精确任务栏高度"), &format!("{h_val} px"), (h_val as f32 - 32.0) / 32.0, SliderKind::BarHeight, custom_h != 0, true);
            let ic = st::icon_size();
            b.slider_row(c2.top + ph + sh, sh, t!("Размер значков", "Icon scale", ja: "アイコンサイズ", pt: "Tamanho dos ícones", zh: "图标缩放"), &format!("{ic} %"), (ic as f32 - 50.0) / 50.0, SliderKind::IconSize, ic != 60, true);
            let fp = match opt(Opt::FontPct) { 0 => 100, v => v.clamp(80, 135) };
            b.slider_row(c2.top + ph + sh * 2, sh, t!("Размер текста", "Text scale", ja: "文字サイズ", pt: "Tamanho do texto", zh: "文字缩放"), &format!("{fp} %"), (fp as f32 - 80.0) / 55.0, SliderKind::FontPct, fp != 100, false);
            b.y = c2.bottom;

            b.section(t!("Автоматическое скрытие", "Auto-hide", ja: "自動的に隠す", pt: "Ocultar automaticamente", zh: "自动隐藏"));
            let (rh1, rh2) = (sc(48), sc(56));
            let c3 = b.card_start(rh1 + rh2 + sh);
            b.switch_row(c3.top, rh1, t!("Прятать панель, пока она не нужна", "Auto-hide the bar", ja: "タスクバーを自動的に隠す", pt: "Ocultar barra automaticamente", zh: "不用时自动隐藏任务栏"), None, st::autohide(), 201, Hit::Autohide, true);
            b.switch_row(
                c3.top + rh1,
                rh2,
                t!("Умное скрытие (только при перекрытии)", "Smart hide (only when overlapped)", ja: "スマート非表示 (重なった時のみ)", pt: "Ocultação inteligente", zh: "智能隐藏（仅窗口遮挡或最大化时）"),
                Some(t!("На пустом рабочем столе панель остаётся на виду", "Stays visible on an empty desktop when auto-hide is on", ja: "デスクトップが空の時は表示を維持", pt: "Permanece visível na área de trabalho vazia", zh: "开启自动隐藏后，桌面空闲时依然保持常驻")),
                opt(Opt::SmartHide) != 0,
                202,
                Hit::OptToggle(Opt::SmartHide as u8, false),
                true,
            );
            let ms = match opt(Opt::HideDelay) { 0 => 2000, v => v.clamp(200, 5000) };
            b.slider_row(c3.top + rh1 + rh2, sh, t!("Задержка перед скрытием", "Hide delay", ja: "隠すまでの遅延", pt: "Atraso para ocultar", zh: "鼠标移开后的隐藏延迟"), &format!("{:.1} s", ms as f32 / 1000.0), (ms as f32 - 200.0) / 4800.0, SliderKind::HideDelay, opt(Opt::HideDelay) != 0, false);
            b.y = c3.bottom;
        }
        Tab::Buttons => {
            b.section(t!("Выравнивание и Пуск", "Alignment & Start", ja: "配置とスタート", pt: "Alinhamento e Iniciar", zh: "对齐与开始按钮"));
            let (gh, rh) = (sc(68), sc(48));
            let c1 = b.card_start(gh * 2 + rh);
            b.segmented_row(
                c1.top,
                gh,
                t!("Кнопки приложений", "App buttons", ja: "アプリボタン", pt: "Botões de aplicativos", zh: "应用按钮对齐"),
                &[
                    (t!("По центру (Win 11)", "Centered (Win 11)", ja: "中央 (Win 11)", pt: "Centro (Win 11)", zh: "居中 (Win 11)"), Hit::AlignLeft(false)),
                    (t!("Слева (Win 10)", "Left (Win 10)", ja: "左寄せ (Win 10)", pt: "Esquerda (Win 10)", zh: "靠左 (Win 10)"), Hit::AlignLeft(true)),
                ],
                usize::from(st::align_left()),
                true,
            );
            b.segmented_row(
                c1.top + gh,
                gh,
                t!("Кнопка Пуск", "Start button", ja: "スタートボタン", pt: "Botão Iniciar", zh: "开始按钮位置"),
                &[
                    (t!("С приложениями", "With app buttons", ja: "アプリと一緒", pt: "Com os apps", zh: "跟随应用按钮"), Hit::StartLeft(false)),
                    (t!("В углу экрана", "Pinned to corner", ja: "画面の隅に固定", pt: "No canto", zh: "单独固定在角落"), Hit::StartLeft(true)),
                ],
                usize::from(st::start_left()),
                true,
            );
            b.switch_row(c1.top + gh * 2, rh, t!("Пуск перед поиском и задачами", "Start before Search and Task View", ja: "検索とタスクビューの前に配置", pt: "Iniciar antes da Pesquisa", zh: "开始按钮排在搜索和任务视图之前"), None, opt(Opt::StartFirst) != 0, 301, Hit::OptToggle(Opt::StartFirst as u8, false), false);
            b.y = c1.bottom;

            b.section(t!("Видимые кнопки", "Visible buttons", ja: "表示するボタン", pt: "Botões visíveis", zh: "任务栏系统按钮"));
            let rsub = sc(56);
            let c2 = b.card_start(rh * 5 + rsub);
            b.switch_row(c2.top, rh, t!("Поиск", "Search button", ja: "検索ボタン", pt: "Pesquisa", zh: "搜索按钮"), None, opt(Opt::NoSearch) == 0, 302, Hit::OptToggle(Opt::NoSearch as u8, true), true);
            b.switch_row(c2.top + rh, rh, t!("Широкое поле поиска", "Wide search pill", ja: "幅広の検索ボックス", pt: "Campo de pesquisa largo", zh: "宽搜索框（胶囊样式）"), None, opt(Opt::SearchPill) != 0, 303, Hit::OptToggle(Opt::SearchPill as u8, false), true);
            b.switch_row(c2.top + rh * 2, rh, t!("Представление задач", "Task View", ja: "タスクビュー", pt: "Visão de Tarefas", zh: "任务视图按钮"), None, opt(Opt::NoTaskView) == 0, 304, Hit::OptToggle(Opt::NoTaskView as u8, true), true);
            b.switch_row(
                c2.top + rh * 3,
                rsub,
                t!("Кнопка настроек (шестерёнка)", "Settings gear button", ja: "設定の歯車ボタン", pt: "Botão de engrenagem", zh: "设置齿轮按钮"),
                Some(t!("После скрытия настройки остаются в меню по ПКМ", "Still available from right-click on the bar", ja: "非表示でも右クリックメニューから開けます", pt: "Ainda acessível pelo botão direito", zh: "隐藏后仍可在任务栏空白处右键打开设置")),
                opt(Opt::NoGear) == 0,
                305,
                Hit::OptToggle(Opt::NoGear as u8, true),
                true,
            );
            b.switch_row(c2.top + rh * 3 + rsub, rh, t!("Сенсорная клавиатура", "Touch keyboard", ja: "タッチキーボード", pt: "Teclado virtual", zh: "触摸键盘按钮"), None, opt(Opt::Keyboard) != 0, 306, Hit::OptToggle(Opt::Keyboard as u8, false), true);
            b.switch_row(c2.top + rh * 4 + rsub, rh, t!("Кнопки перезагрузки и выключения", "Restart & shut down buttons", ja: "再起動・シャットダウンボタン", pt: "Botões de reiniciar e desligar", zh: "重启与关机快捷按钮"), None, power_shown(), 307, Hit::PowerShown, false);
            b.y = c2.bottom;

            b.section(t!("Мышь и превью окон", "Mouse & Previews", ja: "マウスとプレビュー", pt: "Mouse e miniaturas", zh: "鼠标交互与缩略图预览"));
            let c3 = b.card_start(rh * 2 + gh * 2);
            b.switch_row(c3.top, rh, t!("Колесо мыши на панели меняет громкость", "Scroll wheel on bar adjusts volume", ja: "バー上のホイールで音量調整", pt: "Roda do mouse ajusta o volume", zh: "在任务栏滚动滚轮调节系统音量"), None, opt(Opt::NoWheelVol) == 0, 308, Hit::OptToggle(Opt::NoWheelVol as u8, true), true);
            b.segmented_row(
                c3.top + rh,
                gh,
                t!("Средняя кнопка мыши по значку", "Middle-click an app button", ja: "中クリックの動作", pt: "Clique do meio em um app", zh: "中键点击运行中的应用按钮"),
                &[
                    (t!("Закрыть окно", "Close window", ja: "ウィンドウを閉じる", pt: "Fechar janela", zh: "关闭窗口"), Hit::OptSet(Opt::MidNew as u8, 0)),
                    (t!("Новое окно", "Open new instance", ja: "新しいウィンドウ", pt: "Nova instância", zh: "打开新实例"), Hit::OptSet(Opt::MidNew as u8, 1)),
                ],
                usize::from(opt(Opt::MidNew) != 0),
                true,
            );
            b.switch_row(c3.top + rh + gh, rh, t!("Живые миниатюры при наведении", "Live thumbnail previews on hover", ja: "ホバーでライブプレビュー表示", pt: "Miniaturas ao passar o mouse", zh: "悬停显示窗口实时缩略图"), None, opt(Opt::NoThumbs) == 0, 309, Hit::OptToggle(Opt::NoThumbs as u8, true), true);
            b.segmented_row(
                c3.top + rh * 2 + gh,
                gh,
                t!("Размер карточек превью", "Preview card size", ja: "プレビューのサイズ", pt: "Tamanho das miniaturas", zh: "缩略图卡片尺寸"),
                &[
                    (t!("Компактный", "Compact", ja: "コンパクト", pt: "Compacto", zh: "紧凑"), Hit::OptSet(Opt::ThumbSize as u8, 1)),
                    (t!("Обычный", "Standard", ja: "標準", pt: "Padrão", zh: "标准"), Hit::OptSet(Opt::ThumbSize as u8, 0)),
                    (t!("Крупный", "Large", ja: "大", pt: "Grande", zh: "大号"), Hit::OptSet(Opt::ThumbSize as u8, 2)),
                ],
                match opt(Opt::ThumbSize) { 1 => 0, 2 => 2, _ => 1 },
                false,
            );
            b.y = c3.bottom;
        }
        Tab::ClockTray => {
            // Live formatted clock preview card
            let (tm, dt) = clock_texts();
            let pv_h = sc(68);
            let pv = RECT { left: b.x, top: b.y + sc(8), right: b.x + b.w, bottom: b.y + sc(8) + pv_h };
            draw_surface(b.dc, pv, mix(card(), pal().accent, 0.08), sc(12));
            let pill = RECT { left: (pv.left + pv.right) / 2 - sc(110), top: pv.top + sc(10), right: (pv.left + pv.right) / 2 + sc(110), bottom: pv.bottom - sc(10) };
            fill(b.dc, pill, pal().bg, sc(10));
            SelectObject(b.dc, b.fonts[3]);
            if dt.is_empty() {
                text(b.dc, &tm, pill, pal().text, DT_CENTER);
            } else {
                let pm = (pill.top + pill.bottom) / 2;
                text(b.dc, &tm, RECT { top: pill.top + sc(2), bottom: pm + sc(4), ..pill }, pal().text, DT_CENTER);
                SelectObject(b.dc, b.fonts[1]);
                text(b.dc, &dt, RECT { top: pm + sc(2), bottom: pill.bottom - sc(2), ..pill }, mix(pal().dim, pal().text, 0.35), DT_CENTER);
            }
            b.y = pv.bottom;

            b.section(t!("Часы и дата", "Clock & Date", ja: "時計と日付", pt: "Relógio e data", zh: "时钟与日期格式"));
            let (rh, gh) = (sc(48), sc(68));
            let c1 = b.card_start(rh * 3 + gh);
            b.switch_row(c1.top, rh, t!("Показывать секунды", "Show seconds", ja: "秒を表示", pt: "Mostrar segundos", zh: "显示秒数"), None, opt(Opt::ClockSec) != 0, 401, Hit::OptToggle(Opt::ClockSec as u8, false), true);
            b.segmented_row(
                c1.top + rh,
                gh,
                t!("Формат времени", "Time format", ja: "時刻形式", pt: "Formato da hora", zh: "时间制式"),
                &[
                    (t!("Системный", "System", ja: "システム", pt: "Sistema", zh: "跟随系统"), Hit::OptSet(Opt::ClockFmt as u8, 0)),
                    (t!("24 часа", "24-hour", ja: "24時間", pt: "24 horas", zh: "24 小时制"), Hit::OptSet(Opt::ClockFmt as u8, 1)),
                    (t!("12 часов", "12-hour", ja: "12時間", pt: "12 horas", zh: "12 小时制"), Hit::OptSet(Opt::ClockFmt as u8, 2)),
                ],
                (opt(Opt::ClockFmt) as usize).min(2),
                true,
            );
            b.switch_row(c1.top + rh + gh, rh, t!("Показывать день недели", "Show day of week", ja: "曜日を表示", pt: "Mostrar dia da semana", zh: "显示星期"), None, opt(Opt::ClockWeekday) != 0, 402, Hit::OptToggle(Opt::ClockWeekday as u8, false), true);
            b.switch_row(c1.top + rh * 2 + gh, rh, t!("Показывать дату", "Show date", ja: "日付を表示", pt: "Mostrar data", zh: "显示日期"), None, opt(Opt::ClockNoDate) == 0, 403, Hit::OptToggle(Opt::ClockNoDate as u8, true), false);
            b.y = c1.bottom;

            b.section(t!("Системная область", "Status area", ja: "システム領域", pt: "Área de status", zh: "系统状态区"));
            let c2 = b.card_start(rh * 3);
            b.switch_row(c2.top, rh, t!("Индикатор раскладки (ENG / RUS)", "Input language indicator", ja: "入力言語インジケーター", pt: "Indicador de idioma", zh: "输入法语言指示器 (ENG / 中)"), None, opt(Opt::NoLang) == 0, 404, Hit::OptToggle(Opt::NoLang as u8, true), true);
            b.switch_row(c2.top + rh, rh, t!("Процент заряда батареи", "Battery percentage label", ja: "バッテリー残量 (%)", pt: "Porcentagem da bateria", zh: "电池百分比文字"), None, opt(Opt::NoBatPct) == 0, 405, Hit::OptToggle(Opt::NoBatPct as u8, true), true);
            b.switch_row(c2.top + rh * 2, rh, t!("Полоска «Показать рабочий стол» справа", "Show desktop strip at far edge", ja: "右端のデスクトップ表示", pt: "Faixa Mostrar área de trabalho", zh: "最右侧“显示桌面”细条"), None, opt(Opt::NoShowDesk) == 0, 406, Hit::OptToggle(Opt::NoShowDesk as u8, true), false);
            b.y = c2.bottom;

            b.section(t!("Значки в трее", "System tray icons", ja: "トレイアイコン", pt: "Ícones da bandeja", zh: "系统托盘图标管理"));
            let entries = tray::tray_entries();
            let show_all = opt(Opt::TrayShowAll) != 0;
            let list_h = if entries.is_empty() { sc(54) } else { entries.len() as i32 * sc(44) };
            let c3 = b.card_start(rh + list_h);
            b.switch_row(c3.top, rh, t!("Всегда показывать все значки на панели", "Always show all tray icons on the bar", ja: "すべてのアイコンを常に表示", pt: "Sempre mostrar todos os ícones", zh: "始终在任务栏展开全部托盘图标"), None, show_all, 407, Hit::OptToggle(Opt::TrayShowAll as u8, false), true);
            if entries.is_empty() {
                SelectObject(b.dc, b.fonts[1]);
                let msg = if BAR.load(Relaxed) == 0 {
                    t!("В режиме предпросмотра список трея пуст (появится при запуске панели)", "Tray list is empty in preview mode (populated when running as the active bar)", ja: "プレビューモードではトレイ一覧は空です", pt: "Lista vazia no modo de prévia", zh: "独立预览模式下暂无实时托盘图标（作为任务栏运行时会自动列出）")
                } else {
                    t!("Нет зарегистрированных значков. СКМ по значку тоже закрепляет его.", "No tray icons registered yet. Middle-click any icon to pin or unpin it.", ja: "登録済みのトレイアイコンはありません", pt: "Nenhum ícone registrado na bandeja", zh: "当前没有已注册的托盘图标（平时中键托盘图标也可快速固定/折叠）")
                };
                text(b.dc, msg, RECT { left: c3.left + sc(16), top: c3.top + rh, right: c3.right - sc(16), bottom: c3.bottom }, pal().dim, DT_CENTER);
            } else {
                let n_entries = entries.len();
                for (i, (key, tip, icon, pinned)) in entries.into_iter().enumerate() {
                    let ry = c3.top + rh + i as i32 * sc(44);
                    let row = RECT { left: c3.left + 1, top: ry, right: c3.right - 1, bottom: ry + sc(44) };
                    let hit = Hit::TrayPin(key.clone());
                    if b.is_hot(&hit) && !show_all {
                        fill(b.dc, RECT { left: row.left + sc(4), top: row.top + sc(2), right: row.right - sc(4), bottom: row.bottom - sc(2) }, mix(card(), pal().hover, 0.85), sc(8));
                    }
                    let ix = c3.left + sc(16);
                    let cy = ry + sc(22);
                    if !icon.is_null() {
                        DrawIconEx(b.dc, ix, cy - sc(8), icon, sc(16), sc(16), 0, null_mut(), DI_NORMAL);
                    } else {
                        fill(b.dc, RECT { left: ix, top: cy - sc(8), right: ix + sc(16), bottom: cy + sc(8) }, pal().line, sc(4));
                    }
                    let sw_w = sc(40);
                    let sw_h = sc(22);
                    let sw = RECT { left: row.right - sc(16) - sw_w, top: cy - sw_h / 2, right: row.right - sc(16), bottom: cy + sw_h / 2 };
                    let title = if tip.trim().is_empty() { key.clone() } else { format!("{}  ({})", tip.lines().next().unwrap_or(&key).trim(), key) };
                    SelectObject(b.dc, b.fonts[0]);
                    text(b.dc, &title, RECT { left: ix + sc(26), top: ry, right: sw.left - sc(12), bottom: ry + sc(44) }, if show_all { pal().dim } else { pal().text }, DT_LEFT);
                    let t = anim_val(b.s, 450 + i as u32, show_all || pinned, b.busy);
                    draw_switch(b.dc, sw, t);
                    if !show_all {
                        b.push_hit(row, hit);
                    }
                    if i + 1 < n_entries {
                        b.divider(ry + sc(44));
                    }
                }
            }
            b.y = c3.bottom;
        }
        Tab::Monitors => {
            b.section(t!("Окна и Alt+Tab", "Windows & Alt+Tab", ja: "ウィンドウと Alt+Tab", pt: "Janelas e Alt+Tab", zh: "窗口管理与 Alt+Tab"));
            let (rh, rsub, gh) = (sc(48), sc(56), sc(68));
            let c1 = b.card_start(rsub + rh * 2);
            b.switch_row(
                c1.top,
                rsub,
                t!("Магнитное прилипание окон", "Window snapping magnet", ja: "ウィンドウの吸着", pt: "Ímã de ajuste de janelas", zh: "窗口边缘磁吸对齐"),
                Some(t!("Окна прилипают к краям экрана и друг к другу", "Dragged windows stick to screen edges and each other", ja: "画面端や他のウィンドウに吸い付きます", pt: "Grudam nas bordas da tela e entre si", zh: "拖动窗口时自动吸附到屏幕边缘和其他窗口")),
                stick(),
                501,
                Hit::Stick,
                true,
            );
            // Tile windows action row
            let ty = c1.top + rsub;
            SelectObject(b.dc, b.fonts[0]);
            text(b.dc, t!("Разложить открытые окна плиткой", "Tile open windows side by side", ja: "開いているウィンドウを並べて表示", pt: "Organizar janelas lado a lado", zh: "平铺当前打开的窗口"), RECT { left: c1.left + sc(16), top: ty, right: c1.right - sc(170), bottom: ty + rh }, pal().text, DT_LEFT);
            SelectObject(b.dc, b.fonts[5]);
            text(b.dc, "Ctrl+Alt+T", RECT { left: c1.right - sc(170), top: ty, right: c1.right - sc(92), bottom: ty + rh }, pal().dim, DT_RIGHT);
            let tbtn = RECT { left: c1.right - sc(82), top: ty + sc(10), right: c1.right - sc(16), bottom: ty + rh - sc(10) };
            draw_button_pill(b.dc, tbtn, t!("Плитка", "Tile", ja: "並べる", pt: "Lado", zh: "立即平铺"), false, false, b.is_hot(&Hit::TileNow), b.fonts[1]);
            b.push_hit(tbtn, Hit::TileNow);
            b.divider(ty + rh);
            b.switch_row(ty + rh, rh, t!("Крупные карточки Alt+Tab", "Large Alt+Tab preview cards", ja: "Alt+Tab のカードを大きく", pt: "Cartões grandes no Alt+Tab", zh: "大号 Alt+Tab 预览卡片"), None, opt(Opt::BigAltTab) != 0, 502, Hit::OptToggle(Opt::BigAltTab as u8, false), false);
            b.y = c1.bottom;

            b.section(t!("Несколько мониторов", "Multiple monitors", ja: "マルチモニター", pt: "Vários monitores", zh: "多显示器"));
            let c2 = b.card_start(rh * 3 + gh);
            b.switch_row(c2.top, rh, t!("Панель на каждом мониторе", "Show bar on every monitor", ja: "すべてのモニターにバーを表示", pt: "Barra em cada monitor", zh: "在每个显示器上显示任务栏"), None, second::enabled(), 503, Hit::SecondEnabled, true);
            b.segmented_row(
                c2.top + rh,
                gh,
                t!("Окна на дополнительных мониторах", "Buttons on secondary monitors", ja: "サブモニターに表示するウィンドウ", pt: "Janelas nos monitores extras", zh: "副屏任务栏显示的窗口"),
                &[
                    (t!("Все окна", "All windows", ja: "すべて", pt: "Todas", zh: "全部窗口"), Hit::OptSet(Opt::SecondMonOnly as u8, 0)),
                    (t!("Только своего экрана", "This monitor only", ja: "その画面のみ", pt: "Só deste monitor", zh: "仅本显示器窗口"), Hit::OptSet(Opt::SecondMonOnly as u8, 1)),
                ],
                usize::from(opt(Opt::SecondMonOnly) != 0),
                true,
            );
            b.switch_row(c2.top + rh + gh, rh, t!("Показывать часы на других мониторах", "Show clock on secondary monitors", ja: "サブモニターにも時計を表示", pt: "Mostrar relógio nos extras", zh: "在副屏任务栏显示时钟"), None, opt(Opt::SecondNoClock) == 0, 504, Hit::OptToggle(Opt::SecondNoClock as u8, true), true);
            b.switch_row(c2.top + rh * 2 + gh, rh, t!("Alt+Tab только для текущего монитора", "Alt+Tab shows active monitor only", ja: "Alt+Tab は現在の画面のみ", pt: "Alt+Tab só do monitor atual", zh: "Alt+Tab 仅显示当前显示器上的窗口"), None, st::alttab_per_monitor(), 505, Hit::AltTabMon, false);
            b.y = c2.bottom;

            b.section(t!("Уведомления", "Notifications", ja: "通知", pt: "Notificações", zh: "通知"));
            let c3 = b.card_start(rsub);
            b.switch_row(
                c3.top,
                rsub,
                t!("Всплывающие уведомления у часов", "Pop-up notifications by the clock", ja: "時計のそばに通知を表示", pt: "Notificações perto do relógio", zh: "在时钟旁弹出通知气泡"),
                Some(t!("Используется, когда Проводник не является оболочкой", "Shown when Explorer is not running as the shell", ja: "エクスプローラー非稼働時に使用", pt: "Quando o Explorer não é o shell", zh: "脱离 Windows 资源管理器作为 Shell 时生效")),
                opt(Opt::NoToasts) == 0,
                506,
                Hit::OptToggle(Opt::NoToasts as u8, true),
                false,
            );
            b.y = c3.bottom;
        }
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let wdc = BeginPaint(hwnd, &mut ps);
    let mut cr: RECT = zeroed();
    GetClientRect(hwnd, &mut cr);
    let (w, h) = (cr.right, cr.bottom);
    if w <= 0 || h <= 0 {
        EndPaint(hwnd, &mut ps);
        return;
    }
    let (dc, bmp) = (CreateCompatibleDC(wdc), CreateCompatibleBitmap(wdc, w, h));
    let old = SelectObject(dc, bmp);
    SetBkMode(dc, TRANSPARENT as i32);

    let mut busy = false;
    ST.with_borrow_mut(|s| {
        s.hits.clear();
        let fonts = win_fonts(s);
        let p = pal();
        let light = is_light_surface();
        let rad = rr(16);

        // Outer border + window background
        fill(dc, cr, if light { mix(p.bg, p.dim, 0.34) } else { mix(p.bg, p.text, 0.14) }, rad);
        let inner = RECT { left: 1, top: 1, right: w - 1, bottom: h - 1 };
        fill(dc, inner, p.bg, (rad - 2).max(0));
        winrust_common::style::backdrop(dc, inner, sc(100) as f32 / 100.0);

        // Left sidebar surface
        let sw = sc(SIDE_W).min(w / 3);
        let side_bg = if light { mix(p.bg, p.line, 0.25) } else { mix(p.bg, p.text, 0.028) };
        fill(dc, RECT { left: 1, top: 1, right: sw, bottom: h - 1 }, side_bg, 0);
        fill(dc, RECT { left: sw, top: 1, right: sw + 1, bottom: h - 1 }, p.line, 0);

        // Sidebar brand header
        let badge = RECT { left: sc(16), top: sc(16), right: sc(50), bottom: sc(50) };
        fill(dc, badge, mix(side_bg, p.accent, 0.18), sc(10));
        SelectObject(dc, fonts[4]);
        text(dc, "\u{E713}", badge, p.accent, DT_CENTER);
        SelectObject(dc, fonts[2]);
        text(dc, t!("Панель WinRust", "Bar Settings", ja: "バー設定", pt: "Barra WinRust", zh: "任务栏设置"), RECT { left: sc(58), top: sc(15), right: sw - sc(10), bottom: sc(34) }, p.text, DT_LEFT);
        SelectObject(dc, fonts[1]);
        text(dc, "WinRust · topbar", RECT { left: sc(58), top: sc(33), right: sw - sc(10), bottom: sc(49) }, p.dim, DT_LEFT);

        let mut ty = sc(66);
        if SANDBOX.load(Relaxed) {
            let pill = RECT { left: sc(14), top: ty - sc(4), right: sw - sc(14), bottom: ty + sc(18) };
            let warn_fg = if light { rgb(154, 96, 0) } else { WARN };
            fill(dc, pill, mix(side_bg, WARN, if light { 0.24 } else { 0.16 }), sc(6));
            SelectObject(dc, fonts[1]);
            text(dc, t!("Песочница (безопасно)", "Sandbox preview", ja: "サンドボックス", pt: "Modo sandbox", zh: "沙盒预览 · 不改原配置"), pill, warn_fg, DT_CENTER);
            ty += sc(28);
        }

        // Sidebar tab items
        for tab in TABS {
            let (glyph, name, _) = tab_meta(tab);
            let tr = RECT { left: sc(10), top: ty, right: sw - sc(10), bottom: ty + sc(38) };
            let hit = Hit::Tab(tab);
            let active = s.tab == tab;
            if active {
                fill(dc, tr, mix(side_bg, p.accent, if light { 0.14 } else { 0.18 }), sc(9));
                fill(dc, RECT { left: tr.left + sc(2), top: tr.top + sc(9), right: tr.left + sc(5), bottom: tr.bottom - sc(9) }, p.accent, sc(3));
            } else if s.hover.as_ref() == Some(&hit) {
                fill(dc, tr, mix(side_bg, p.text, 0.06), sc(9));
            }
            SelectObject(dc, fonts[4]);
            text(dc, glyph, RECT { left: tr.left + sc(12), top: tr.top, right: tr.left + sc(34), bottom: tr.bottom }, if active { p.accent } else { p.dim }, DT_CENTER);
            SelectObject(dc, if active { fonts[2] } else { fonts[0] });
            text(dc, name, RECT { left: tr.left + sc(40), top: tr.top, right: tr.right - sc(8), bottom: tr.bottom }, if active { p.accent } else { p.text }, DT_LEFT);
            s.hits.push((tr, hit, false));
            ty += sc(42);
        }

        // Sidebar footer: Reset all defaults (2-step inline confirmation)
        fill(dc, RECT { left: sc(14), top: h - sc(74), right: sw - sc(14), bottom: h - sc(73) }, p.line, 0);
        if s.reset_confirm {
            SelectObject(dc, fonts[1]);
            text(dc, t!("Сбросить всё? Виды останутся", "Reset all? Looks stay", ja: "外観は残ります", pt: "Aparências ficam", zh: "确认重置？（保留已保存外观）"), RECT { left: sc(12), top: h - sc(66), right: sw - sc(12), bottom: h - sc(48) }, BAD, DT_CENTER);
            let mid = sw / 2;
            let r_yes = RECT { left: sc(12), top: h - sc(44), right: mid - sc(3), bottom: h - sc(14) };
            let r_no = RECT { left: mid + sc(3), top: h - sc(44), right: sw - sc(12), bottom: h - sc(14) };
            draw_button_pill(dc, r_yes, t!("Сбросить", "Reset", ja: "実行", pt: "Sim", zh: "确认重置"), false, true, s.hover.as_ref() == Some(&Hit::ResetConfirm), fonts[1]);
            draw_button_pill(dc, r_no, t!("Отмена", "Cancel", ja: "中止", pt: "Não", zh: "取消"), false, false, s.hover.as_ref() == Some(&Hit::ResetCancel), fonts[1]);
            s.hits.push((r_yes, Hit::ResetConfirm, false));
            s.hits.push((r_no, Hit::ResetCancel, false));
        } else {
            let r_btn = RECT { left: sc(12), top: h - sc(54), right: sw - sc(12), bottom: h - sc(20) };
            let hot = s.hover.as_ref() == Some(&Hit::ResetAsk);
            draw_button_pill(dc, r_btn, t!("Сбросить всё…", "Reset defaults…", ja: "初期設定に戻す…", pt: "Restaurar padrão…", zh: "恢复全部默认…"), false, true, hot, fonts[1]);
            s.hits.push((r_btn, Hit::ResetAsk, false));
        }

        // Right page header (draggable title bar)
        let top_h = sc(TOP_H);
        let (_, title, sub) = tab_meta(s.tab);
        SelectObject(dc, fonts[3]);
        text(dc, title, RECT { left: sw + sc(PAD_X), top: sc(11), right: w - sc(56), bottom: sc(35) }, p.text, DT_LEFT);
        SelectObject(dc, fonts[1]);
        text(dc, sub, RECT { left: sw + sc(PAD_X), top: sc(36), right: w - sc(56), bottom: sc(53) }, p.dim, DT_LEFT);
        // Close button
        let close_rc = RECT { left: w - sc(44), top: sc(16), right: w - sc(14), bottom: sc(46) };
        let chot = s.hover.as_ref() == Some(&Hit::Close);
        if chot {
            fill(dc, close_rc, BAD, sc(8));
        }
        SelectObject(dc, fonts[4]);
        text(dc, "\u{E8BB}", close_rc, if chot { rgb(255, 255, 255) } else { p.dim }, DT_CENTER);
        s.hits.push((close_rc, Hit::Close, false));
        if s.scroll > 0 {
            fill(dc, RECT { left: sw + 1, top: top_h, right: w - 1, bottom: top_h + 1 }, p.line, 0);
        }

        // Scrollable content viewport
        let view_top = top_h + 1;
        let view_bot = h - sc(4);
        let view_h = (view_bot - view_top).max(1);
        s.view_h = view_h;

        let saved_dc = SaveDC(dc);
        IntersectClipRect(dc, sw + 1, view_top, w - 1, view_bot);
        let content_x = sw + sc(PAD_X);
        let content_w = (w - sw - sc(PAD_X * 2) - sc(6)).max(sc(200));
        let start_y = view_top - s.scroll;
        let mut builder = Builder { dc, s, fonts, x: content_x, w: content_w, y: start_y, busy: &mut busy, clip_top: view_top, clip_bot: view_bot };
        paint_tab(&mut builder);
        let end_y = builder.y + sc(26);
        let content_h = (end_y - start_y).max(0);
        RestoreDC(dc, saved_dc);

        s.content_h = content_h;
        let max_scroll = (content_h - view_h).max(0);
        if s.scroll > max_scroll {
            s.scroll = max_scroll;
            busy = true;
        }

        // Thin rounded scrollbar when needed
        if max_scroll > 0 {
            let track = RECT { left: w - sc(11), top: view_top + sc(6), right: w - sc(11) + sc(SB_W), bottom: view_bot - sc(6) };
            let track_h = (track.bottom - track.top).max(1);
            let thumb_h = ((track_h as f32 * view_h as f32 / content_h as f32) as i32).clamp(sc(28), track_h);
            let thumb_y = track.top + ((track_h - thumb_h) as f32 * s.scroll as f32 / max_scroll as f32) as i32;
            let thumb = RECT { left: track.left, top: thumb_y, right: track.right, bottom: thumb_y + thumb_h };
            let shot = s.hover.as_ref() == Some(&Hit::Scrollbar) || s.sb_drag.is_some();
            fill(dc, track, mix(p.bg, p.text, 0.04), sc(SB_W));
            fill(dc, thumb, mix(p.dim, p.accent, if shot { 0.65 } else { 0.0 }), sc(SB_W));
            s.sb_rect = RECT { left: track.left - sc(4), top: track.top, right: track.right + sc(4), bottom: track.bottom };
            s.sb_thumb = thumb;
            s.hits.push((s.sb_rect, Hit::Scrollbar, false));
        } else {
            s.sb_rect = zeroed();
            s.sb_thumb = zeroed();
        }

        // Floating toast notification at bottom center of content pane
        if let Some((msg, t0)) = s.toast.clone() {
            let age = now_ms().saturating_sub(t0);
            if age >= 2400 {
                s.toast = None;
            } else {
                let mut tr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                SelectObject(dc, fonts[1]);
                let wm = wide(&msg);
                DrawTextW(dc, wm.as_ptr(), -1, &mut tr, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
                let tw = (tr.right - tr.left + sc(28)).min(w - sw - sc(40));
                let cx = sw + (w - sw) / 2;
                let pill = RECT { left: cx - tw / 2, top: h - sc(46), right: cx + tw / 2, bottom: h - sc(18) };
                fill(dc, pill, mix(p.bg, p.accent, 0.92), sc(14));
                text(dc, &msg, pill, fg_on(p.accent), DT_CENTER);
                busy = true;
            }
        }
    });

    BitBlt(wdc, 0, 0, w, h, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    if busy {
        SetTimer(hwnd, TIMER_ANIM, 16, None);
    } else {
        KillTimer(hwnd, TIMER_ANIM);
    }
    EndPaint(hwnd, &ps);
}

unsafe fn apply_slider(kind: SliderKind, x: i32, rc: RECT) {
    let pad = sc(9);
    let (l, r) = (rc.left + pad, rc.right - pad);
    if r <= l {
        return;
    }
    let frac = ((x - l) as f32 / (r - l) as f32).clamp(0.0, 1.0);
    match kind {
        SliderKind::Opacity => {
            let v = (30.0 + frac * 70.0).round() as u8;
            if i18n::style::bar_opacity() != v {
                i18n::style::set_bar_opacity(v);
                relook(false);
            }
        }
        SliderKind::BarHeight => {
            let v = (32.0 + frac * 32.0).round() as u32;
            if opt(Opt::BarHeight) != v {
                set_opt(Opt::BarHeight, v);
                relook(true);
            }
        }
        SliderKind::IconSize => {
            let v = ((50.0 + frac * 50.0) / 10.0).round() as u8 * 10;
            let v = v.clamp(50, 100);
            if i18n::style::icon_size() != v {
                i18n::style::set_icon_size(v);
                if BAR.load(Relaxed) != 0 {
                    reload_icons();
                }
                relook(false);
            }
        }
        SliderKind::FontPct => {
            let v = (((80.0 + frac * 55.0) / 5.0).round() as u32 * 5).clamp(80, 135);
            let store = if v == 100 { 0 } else { v };
            if opt(Opt::FontPct) != store {
                set_opt(Opt::FontPct, store);
                relook(false);
            }
        }
        SliderKind::HideDelay => {
            let ms = (((200.0 + frac * 4800.0) / 200.0).round() as u32 * 200).clamp(200, 5000);
            let store = if ms == 2000 { 0 } else { ms };
            if opt(Opt::HideDelay) != store {
                set_opt(Opt::HideDelay, store);
            }
        }
    }
}

fn opt_by_index(idx: u8) -> Option<Opt> {
    crate::OPTS.get(idx as usize).map(|o| o.0)
}

unsafe fn save_new_look(hwnd: HWND) {
    let mut list = i18n::style::themes();
    let typed = ST.with_borrow_mut(|s| {
        s.focus = EditFocus::None;
        s.sel_all = false;
        std::mem::take(&mut s.new_name)
    });
    let trimmed = typed.trim();
    let name = if trimmed.is_empty() {
        let mk_name = |n: usize| tf!("Шаблон {}", "Look {}", ja: "外観 {}", pt: "Aparência {}", zh: "外观 {}", n);
        let n = (1..).find(|&n| !list.iter().any(|t| t.name == mk_name(n))).unwrap_or(1);
        mk_name(n)
    } else {
        trimmed.chars().take(40).collect()
    };
    list.push(i18n::style::Theme::current(&name));
    i18n::style::save_themes(&list);
    ST.with_borrow_mut(|s| set_toast(s, tf!("Сохранено: {}", "Saved: {}", ja: "保存しました: {}", pt: "Salvo: {}", zh: "已保存外观：{}", name)));
    InvalidateRect(hwnd, null(), 0);
}

unsafe fn commit_rename(hwnd: HWND, idx: usize) {
    let buf = ST.with_borrow_mut(|s| {
        s.focus = EditFocus::None;
        s.sel_all = false;
        std::mem::take(&mut s.rename_buf)
    });
    let trimmed = buf.trim();
    if !trimmed.is_empty() {
        let mut list = i18n::style::themes();
        if let Some(th) = list.get_mut(idx) {
            th.name = trimmed.chars().take(40).collect();
            i18n::style::save_themes(&list);
            ST.with_borrow_mut(|s| set_toast(s, t!("Переименовано", "Renamed", ja: "名前を変更しました", pt: "Renomeado", zh: "已重命名")));
        }
    }
    InvalidateRect(hwnd, null(), 0);
}

unsafe fn pick_hit(hwnd: HWND, rc: RECT, hit: Hit, x: i32, y: i32) {
    use i18n::style as st;
    if !matches!(hit, Hit::LookInput | Hit::LookRenameInput) {
        ST.with_borrow_mut(|s| {
            if !matches!(hit, Hit::LookSave | Hit::LookRenameSave(_)) {
                s.focus = EditFocus::None;
                s.sel_all = false;
            }
            if !matches!(hit, Hit::ResetAsk | Hit::ResetConfirm) {
                s.reset_confirm = false;
            }
        });
    }
    match hit {
        Hit::Close => {
            DestroyWindow(hwnd);
            return;
        }
        Hit::Tab(tab) => {
            ST.with_borrow_mut(|s| {
                if s.tab != tab {
                    s.tab = tab;
                    s.scroll = 0;
                    s.hover = None;
                }
            });
        }
        Hit::ResetAsk => ST.with_borrow_mut(|s| s.reset_confirm = true),
        Hit::ResetCancel => ST.with_borrow_mut(|s| s.reset_confirm = false),
        Hit::ResetConfirm => {
            reset_everything();
            ST.with_borrow_mut(|s| {
                s.reset_confirm = false;
                set_toast(s, t!("Все настройки сброшены", "All settings reset to defaults", ja: "すべての設定を初期化しました", pt: "Tudo restaurado ao padrão", zh: "已恢复全部默认设置"));
            });
        }
        Hit::Theme(k) => {
            if let Some(&s) = st::ALL.get(k) {
                st::set_style(s);
                relook(true);
            }
        }
        Hit::Slider(kind) => {
            ST.with_borrow_mut(|s| s.slider_drag = Some((kind, rc)));
            SetCapture(hwnd);
            apply_slider(kind, x, rc);
        }
        Hit::SliderReset(kind) => match kind {
            SliderKind::Opacity => {
                st::set_bar_opacity(100);
                relook(false);
            }
            SliderKind::BarHeight => {
                set_opt(Opt::BarHeight, 0);
                relook(true);
            }
            SliderKind::IconSize => {
                st::set_icon_size(60);
                if BAR.load(Relaxed) != 0 {
                    reload_icons();
                }
                relook(false);
            }
            SliderKind::FontPct => {
                set_opt(Opt::FontPct, 0);
                relook(false);
            }
            SliderKind::HideDelay => set_opt(Opt::HideDelay, 0),
        },
        Hit::ColorPick(i) => {
            let p = pal();
            let now = [p.bg, p.line, p.hover, p.active, p.accent, p.text, p.dim];
            static CUST: std::sync::Mutex<[u32; 16]> = std::sync::Mutex::new([0xFFFFFF; 16]);
            let mut cust = CUST.lock().unwrap();
            let mut cc: CHOOSECOLORW = zeroed();
            cc.lStructSize = size_of::<CHOOSECOLORW>() as u32;
            cc.hwndOwner = hwnd;
            cc.rgbResult = now[i];
            cc.lpCustColors = cust.as_mut_ptr();
            cc.Flags = CC_RGBINIT | CC_FULLOPEN;
            if ChooseColorW(&mut cc) != 0 {
                st::set_custom_color(i, Some(cc.rgbResult));
                relook(false);
            }
        }
        Hit::ColorReset(i) => {
            st::set_custom_color(i, None);
            relook(false);
        }
        Hit::ColorsResetAll => {
            st::reset_custom();
            relook(false);
            ST.with_borrow_mut(|s| set_toast(s, t!("Цвета темы восстановлены", "Theme colors restored", ja: "テーマの色に戻しました", pt: "Cores do tema restauradas", zh: "已恢复主题默认颜色")));
        }
        Hit::Lang(i) => {
            let langs = [i18n::Lang::En, i18n::Lang::Ru, i18n::Lang::Ja, i18n::Lang::Pt, i18n::Lang::Zh];
            if let Some(&l) = langs.get(i) {
                i18n::set_lang(l);
                relook(false);
            }
        }
        Hit::OptToggle(idx, _inv) => {
            if let Some(o) = opt_by_index(idx) {
                set_opt(o, (opt(o) == 0) as u32);
                relook(matches!(o, Opt::NoSearch | Opt::NoTaskView | Opt::NoGear | Opt::StartFirst | Opt::Keyboard | Opt::SearchPill | Opt::NoLang | Opt::NoBatPct | Opt::NoShowDesk | Opt::TrayShowAll | Opt::ClockSec | Opt::ClockWeekday | Opt::ClockNoDate | Opt::SecondNoClock | Opt::SecondMonOnly));
            }
        }
        Hit::OptSet(idx, val) => {
            if let Some(o) = opt_by_index(idx) {
                set_opt(o, val);
                relook(matches!(o, Opt::ClockFmt | Opt::SecondMonOnly | Opt::Indicator));
            }
        }
        Hit::Autohide => {
            st::set_autohide(!st::autohide());
            relook(true);
        }
        Hit::AlignLeft(v) => {
            st::set_align_left(v);
            relook(true);
        }
        Hit::StartLeft(v) => {
            st::set_start_left(v);
            relook(true);
        }
        Hit::Side(s) => {
            let side = match s { 1 => st::Side::Top, 2 => st::Side::Left, 3 => st::Side::Right, _ => st::Side::Bottom };
            st::set_side(side);
            relook(true);
        }
        Hit::BarPreset(n) => {
            set_opt(Opt::BarHeight, 0);
            st::set_bar_size(n);
            relook(true);
        }
        Hit::PowerShown => {
            set_power_shown(!power_shown());
            relook(true);
        }
        Hit::Stick => set_stick(!stick()),
        Hit::TileNow => {
            if BAR.load(Relaxed) != 0 {
                tile_windows();
            } else {
                ST.with_borrow_mut(|s| set_toast(s, t!("Доступно при запущенной панели", "Available when running the live bar", ja: "バー稼働時に利用可能", pt: "Disponível com a barra ativa", zh: "独立预览模式不调整系统窗口")));
            }
        }
        Hit::SecondEnabled => {
            second::set_enabled(!second::enabled());
            relook(true);
        }
        Hit::AltTabMon => st::set_alttab_per_monitor(!st::alttab_per_monitor()),
        Hit::TrayPin(key) => {
            tray::toggle_shown(&key);
            relook(false);
        }
        Hit::LookInput => ST.with_borrow_mut(|s| {
            s.focus = EditFocus::NewLook;
            s.sel_all = false;
        }),
        Hit::LookSave => save_new_look(hwnd),
        Hit::LookImport => {
            let text = hist::get_text(hwnd).unwrap_or_default();
            if let Some(th) = decode_theme(&text) {
                let mut list = st::themes();
                let nm = th.name.clone();
                list.push(th);
                st::save_themes(&list);
                ST.with_borrow_mut(|s| set_toast(s, tf!("Импортировано: {}", "Imported: {}", ja: "インポート完了: {}", pt: "Importado: {}", zh: "已导入外观：{}", nm)));
            } else {
                ST.with_borrow_mut(|s| set_toast(s, t!("В буфере нет корректной строки темы", "Clipboard does not contain a valid look", ja: "有効な外観データがありません", pt: "Texto inválido na área de transferência", zh: "剪贴板中没有有效的外观配置")));
            }
        }
        Hit::LookApply(i) => {
            let list = st::themes();
            if let Some(th) = list.get(i) {
                th.apply();
                relook(true);
                ST.with_borrow_mut(|s| set_toast(s, tf!("Применено: {}", "Applied: {}", ja: "適用: {}", pt: "Aplicado: {}", zh: "已应用：{}", th.name)));
            }
        }
        Hit::LookRenameStart(i) => {
            let list = st::themes();
            if let Some(th) = list.get(i) {
                ST.with_borrow_mut(|s| {
                    s.focus = EditFocus::Rename(i);
                    s.rename_buf = th.name.clone();
                    s.sel_all = true;
                });
            }
        }
        Hit::LookRenameInput => ST.with_borrow_mut(|s| s.sel_all = false),
        Hit::LookRenameSave(i) => commit_rename(hwnd, i),
        Hit::LookRenameCancel => ST.with_borrow_mut(|s| {
            s.focus = EditFocus::None;
            s.sel_all = false;
        }),
        Hit::LookExport(i) => {
            let list = st::themes();
            if let Some(th) = list.get(i) {
                let ok = hist::set_text(hwnd, &encode_theme(th));
                ST.with_borrow_mut(|s| set_toast(s, if ok {
                    t!("Скопировано в буфер обмена", "Copied look to clipboard", ja: "クリップボードにコピーしました", pt: "Copiado para a área de transferência", zh: "已复制外观配置到剪贴板")
                } else {
                    t!("Не удалось скопировать", "Could not access clipboard", ja: "コピーに失敗しました", pt: "Falha ao copiar", zh: "复制失败")
                }));
            }
        }
        Hit::LookDelete(i) => {
            let mut list = st::themes();
            if i < list.len() {
                let removed = list.remove(i);
                st::save_themes(&list);
                ST.with_borrow_mut(|s| set_toast(s, tf!("Удалено: {}", "Deleted: {}", ja: "削除: {}", pt: "Excluído: {}", zh: "已删除：{}", removed.name)));
            }
        }
        Hit::Scrollbar => {
            ST.with_borrow_mut(|s| {
                let max_s = (s.content_h - s.view_h).max(1);
                if y < s.sb_thumb.top || y > s.sb_thumb.bottom {
                    let th = (s.sb_thumb.bottom - s.sb_thumb.top).max(1);
                    let span = (s.sb_rect.bottom - s.sb_rect.top - th).max(1);
                    let frac = ((y - s.sb_rect.top - th / 2) as f32 / span as f32).clamp(0.0, 1.0);
                    s.scroll = (frac * max_s as f32) as i32;
                }
                s.sb_drag = Some((y, s.scroll));
            });
            SetCapture(hwnd);
        }
    }
    InvalidateRect(hwnd, null(), 0);
}

fn hit_at(x: i32, y: i32) -> Option<(RECT, Hit)> {
    ST.with_borrow(|s| {
        s.hits.iter().rev().find(|(r, _, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|(r, h, _)| (*r, h.clone()))
    })
}

fn scroll_by(delta: i32) {
    ST.with_borrow_mut(|s| {
        let max_s = (s.content_h - s.view_h).max(0);
        s.scroll = (s.scroll + delta).clamp(0, max_s);
    });
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let x = (lp & 0xffff) as i16 as i32;
    let y = ((lp >> 16) & 0xffff) as i16 as i32;
    if msg == i18n::style::msg() {
        i18n::style::reload();
        InvalidateRect(hwnd, null(), 0);
        return 0;
    }
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint(hwnd),
        WM_TIMER if wp == TIMER_ANIM => {
            InvalidateRect(hwnd, null(), 0);
        }
        WM_TIMER if wp == TIMER_CLOCK => {
            let need = ST.with_borrow(|s| matches!(s.tab, Tab::Appearance | Tab::ClockTray));
            if need {
                InvalidateRect(hwnd, null(), 0);
            }
        }
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            if let Some((start_pt, start_rc)) = ST.with_borrow(|s| s.win_drag) {
                let mut pt: POINT = zeroed();
                GetCursorPos(&mut pt);
                SetWindowPos(hwnd, null_mut(), start_rc.left + pt.x - start_pt.x, start_rc.top + pt.y - start_pt.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                return 0;
            }
            if let Some((kind, rc)) = ST.with_borrow(|s| s.slider_drag) {
                apply_slider(kind, x, rc);
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
            if let Some((sy, ss)) = ST.with_borrow(|s| s.sb_drag) {
                ST.with_borrow_mut(|s| {
                    let th = (s.sb_thumb.bottom - s.sb_thumb.top).max(1);
                    let span = (s.sb_rect.bottom - s.sb_rect.top - th).max(1);
                    let max_s = (s.content_h - s.view_h).max(0);
                    s.scroll = (ss + ((y - sy) as f32 * max_s as f32 / span as f32) as i32).clamp(0, max_s);
                });
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
            let h = hit_at(x, y).map(|(_, h)| h);
            let changed = ST.with_borrow_mut(|s| {
                if s.hover != h {
                    s.hover = h;
                    true
                } else {
                    false
                }
            });
            if changed {
                InvalidateRect(hwnd, null(), 0);
            }
        }
        WM_MOUSELEAVE => {
            ST.with_borrow_mut(|s| s.hover = None);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_LBUTTONDOWN => {
            if let Some((rc, h)) = hit_at(x, y) {
                pick_hit(hwnd, rc, h, x, y);
            } else if y < sc(TOP_H) || x < sc(SIDE_W) {
                // Drag the frameless window by its header or empty sidebar area
                let mut pt: POINT = zeroed();
                let mut wr: RECT = zeroed();
                GetCursorPos(&mut pt);
                GetWindowRect(hwnd, &mut wr);
                ST.with_borrow_mut(|s| {
                    s.focus = EditFocus::None;
                    s.sel_all = false;
                    s.win_drag = Some((pt, wr));
                });
                SetCapture(hwnd);
                InvalidateRect(hwnd, null(), 0);
            } else {
                ST.with_borrow_mut(|s| {
                    s.focus = EditFocus::None;
                    s.sel_all = false;
                    s.reset_confirm = false;
                });
                InvalidateRect(hwnd, null(), 0);
            }
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            let had = ST.with_borrow_mut(|s| s.slider_drag.take().is_some() || s.sb_drag.take().is_some() || s.win_drag.take().is_some());
            if had && msg == WM_LBUTTONUP {
                ReleaseCapture();
            }
            if had {
                InvalidateRect(hwnd, null(), 0);
            }
        }
        WM_MOUSEWHEEL => {
            let delta = (wp >> 16) as i16 as i32;
            scroll_by(-delta * sc(48) / 120);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_KEYDOWN => {
            let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
            let editing = ST.with_borrow(|s| s.focus != EditFocus::None);
            if ctrl && (b'1' as usize..=b'6' as usize).contains(&wp) {
                ST.with_borrow_mut(|s| {
                    s.tab = TABS[wp - b'1' as usize];
                    s.scroll = 0;
                    s.focus = EditFocus::None;
                });
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
            if !editing {
                match wp as u16 {
                    VK_DOWN => scroll_by(sc(48)),
                    VK_UP => scroll_by(-sc(48)),
                    VK_NEXT => scroll_by(sc(220)),
                    VK_PRIOR => scroll_by(-sc(220)),
                    _ => return 0,
                }
                InvalidateRect(hwnd, null(), 0);
            }
        }
        WM_CHAR => {
            let c = wp as u32;
            let focus = ST.with_borrow(|s| s.focus);
            if c == 27 {
                if focus != EditFocus::None {
                    ST.with_borrow_mut(|s| {
                        s.focus = EditFocus::None;
                        s.sel_all = false;
                    });
                    InvalidateRect(hwnd, null(), 0);
                } else if ST.with_borrow(|s| s.reset_confirm) {
                    ST.with_borrow_mut(|s| s.reset_confirm = false);
                    InvalidateRect(hwnd, null(), 0);
                } else {
                    DestroyWindow(hwnd);
                }
                return 0;
            }
            if focus == EditFocus::None {
                return 0;
            }
            if c == 13 {
                match focus {
                    EditFocus::NewLook => save_new_look(hwnd),
                    EditFocus::Rename(i) => commit_rename(hwnd, i),
                    EditFocus::None => {}
                }
                return 0;
            }
            let paste = if c == 22 { hist::get_text(hwnd) } else { None };
            ST.with_borrow_mut(|s| {
                let buf = match focus {
                    EditFocus::NewLook => &mut s.new_name,
                    EditFocus::Rename(_) => &mut s.rename_buf,
                    EditFocus::None => return,
                };
                if c == 1 {
                    s.sel_all = !buf.is_empty();
                } else if c == 8 {
                    if std::mem::take(&mut s.sel_all) {
                        buf.clear();
                    } else {
                        buf.pop();
                    }
                } else if c == 22 {
                    if let Some(txt) = paste {
                        if std::mem::take(&mut s.sel_all) {
                            buf.clear();
                        }
                        let clean: String = txt.chars().filter(|ch| !ch.is_control()).collect();
                        buf.push_str(&clean);
                        *buf = buf.chars().take(40).collect();
                    }
                } else if let Some(ch) = char::from_u32(c).filter(|_| c >= 32) {
                    if std::mem::take(&mut s.sel_all) {
                        buf.clear();
                    }
                    if buf.chars().count() < 40 {
                        buf.push(ch);
                    }
                }
            });
            InvalidateRect(hwnd, null(), 0);
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_ANIM);
            KillTimer(hwnd, TIMER_CLOCK);
            ST.with_borrow_mut(|s| {
                s.hwnd = null_mut();
                for f in &mut s.fonts.0 {
                    if !f.is_null() {
                        DeleteObject(*f);
                        *f = null_mut();
                    }
                }
                s.fonts.1 = 0;
            });
            if BAR.load(Relaxed) == 0 {
                PostQuitMessage(0);
            }
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use i18n::style::{Style, Theme, rgb};

    #[test]
    fn theme_export_import_round_trip() {
        let mut colors = [u32::MAX; 7];
        colors[0] = rgb(18, 22, 30);
        colors[4] = rgb(255, 110, 40);
        let orig = Theme { name: "Ocean Dark".into(), style: Style::Dock, colors, opacity: 82 };
        let line = encode_theme(&orig);
        let parsed = decode_theme(&line).expect("should parse encoded theme");
        assert_eq!(parsed, orig);
    }

    #[test]
    fn theme_import_accepts_pipes_and_rejects_junk() {
        let parsed = decode_theme("My Ruby | ruby | 15 | bg=#112233,accent=FF00AA").expect("pipe format");
        assert_eq!(parsed.name, "My Ruby");
        assert_eq!(parsed.style, Style::Ruby);
        assert_eq!(parsed.opacity, 30); // clamped
        assert_eq!(parsed.colors[0], rgb(0x11, 0x22, 0x33));
        assert_eq!(parsed.colors[4], rgb(0xFF, 0x00, 0xAA));

        assert!(decode_theme("").is_none());
        assert!(decode_theme("NoStyle | nonexistent | 80").is_none());
        assert!(decode_theme("BadOpacity | normal | abc").is_none());
    }

    #[test]
    fn preview_card_dims_cover_all_modes() {
        assert_eq!(thumbs::preview_card_dims(0), (thumbs::CARD_W, thumbs::CARD_H));
        assert!(thumbs::preview_card_dims(1).0 < thumbs::CARD_W);
        assert!(thumbs::preview_card_dims(2).0 > thumbs::CARD_W);
    }

    #[test]
    fn clock_texts_with_options_formats_cleanly() {
        unsafe {
            let (t_no_sec, d_both) = clock_texts_with(0x0409, false, 1, true, false);
            let (t_sec, d_day_only) = clock_texts_with(0x0409, true, 1, true, true);
            let (t_12, d_empty) = clock_texts_with(0x0409, false, 2, false, true);
            assert_eq!(t_no_sec.matches(':').count(), 1, "{t_no_sec}");
            assert_eq!(t_sec.matches(':').count(), 2, "{t_sec}");
            assert!(!d_both.is_empty() && d_both.contains(' '), "{d_both}");
            assert!(!d_day_only.is_empty() && !d_day_only.contains('/'), "{d_day_only}");
            assert!(d_empty.is_empty(), "{d_empty}");
            assert!(t_12.contains("AM") || t_12.contains("PM"), "{t_12}");
        }
    }
}
