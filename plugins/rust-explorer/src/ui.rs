//! The look of the file manager window, in the same palette as topbar: the top part (tabs, back / forward / up / reload,
//! address pill, settings gear) and the status line are painted by hand (double buffered, eased hover, click flash);
//! the file list is the native list themed dark with custom-drawn Details and Tiles views. Everything scales by system DPI.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use crate::cfg::{self, Col, ViewMode};
use std::{
    cell::Cell,
    collections::HashMap,
    path::Path,
    sync::{
        Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed},
    },
};
use windows_sys::Win32::{
    Graphics::{
        Dwm::{DwmFlush, DwmSetWindowAttribute},
        Gdi::*,
    },
    System::{
        LibraryLoader::{GetProcAddress, LoadLibraryW},
        SystemInformation::GetTickCount64,
    },
    UI::Input::KeyboardAndMouse::{GetFocus, GetKeyState, TRACKMOUSEEVENT, TME_LEAVE, TrackMouseEvent},
};

// The colours come from the WinRust style the topbar gear picks (normal, terminal, dock, tiling): the same palette as the bar.
pub use winrust_common::style::{pal, ui_face};
use winrust_common::{Lang, lang, t, tf};

// Embedded Inter font (SIL OFL 1.1) with dynamic system-font fallback when any glyph is missing.
static INTER_TTF: &[u8] = include_bytes!("../assets/Inter.ttf");
static INTER_LOADED: AtomicBool = AtomicBool::new(false);

pub fn init_fonts() {
    let mut count = 0u32;
    let h = unsafe { AddFontMemResourceEx(INTER_TTF.as_ptr() as *const _, INTER_TTF.len() as u32, ptr::null_mut(), &mut count) };
    if !h.is_null() {
        INTER_LOADED.store(true, Relaxed);
    }
}

/// Active UI typeface: `"Inter"` when enabled in Settings and loaded, otherwise the classic system UI font.
pub fn active_face() -> &'static str {
    if cfg::use_inter() && INTER_LOADED.load(Relaxed) { "Inter" } else { ui_face() }
}

// sunk surfaces: darker than the window on the dark styles, white on the light one
pub fn listbg() -> u32 { if winrust_common::style::style().light() { winrust_common::style::card() } else { mix(pal().bg, 0, 0.22) } }
pub fn pill() -> u32 { if winrust_common::style::style().light() { mix(pal().bg, pal().text, 0.06) } else { mix(pal().bg, 0, 0.35) } }
pub fn off() -> u32 { mix(pal().dim, pal().bg, 0.45) }

pub const CHROME_H: i32 = 88;
pub const STATUS_H: i32 = 26;
pub const WM_UI: u32 = WM_APP + 4; // chrome / list -> window: wp = action, lp = arg
const WM_SMOOTH_TICK: u32 = WM_APP + 14; // DWM VSync pacer -> list
const WM_MOUSELEAVE: u32 = 0x02A3; // not exported under the enabled features

// what the pointer is over / what a click does
const NONE: i32 = -1;
const BACK: i32 = 1;
const FWD: i32 = 2;
const UP: i32 = 3;
const RELOAD: i32 = 4;
const SEARCH: i32 = 5;
const VIEW: i32 = 6;
const PLUS: i32 = 7;
const SETTINGS_BTN: i32 = 8;
const CMD: i32 = 10; // + 0..5: cut, copy, paste, rename, delete (Windows 11 command buttons)
const CMD_GLYPHS: [&str; 5] = ["\u{E8C6}", "\u{E8C8}", "\u{E77F}", "\u{E8AC}", "\u{E74D}"];
const TAB: i32 = 100; // + index
const CLOSE: i32 = 200; // + index
const CRUMB: i32 = 400; // + index: a part of the path in the address pill

thread_local! {
    static CRUMBS: RefCell<Vec<(RECT, PathBuf)>> = const { RefCell::new(Vec::new()) }; // where each path part was painted
    static SEARCHING: RefCell<Option<String>> = const { RefCell::new(None) }; // the list shows hits for this query
}

/// The list shows search hits for `q` (None: a folder again); the pill says so instead of showing the path.
pub fn set_search(q: Option<String>) { SEARCHING.set(q); }

/// Folder of the path part `i` of the address pill.
pub fn crumb_path(i: usize) -> Option<PathBuf> { CRUMBS.with_borrow(|c| c.get(i).map(|x| x.1.clone())) }

fn crumb_at(x: i32, y: i32) -> Option<usize> { CRUMBS.with_borrow(|c| c.iter().position(|(r, _)| inside(r, x, y))) }

/// Path parts with the folder each one opens: C:\Users\me -> [("C:", C:\), ("Users", C:\Users), ("me", C:\Users\me)].
fn crumbs_of(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut acc = PathBuf::new();
    dir.components().filter_map(|c| {
        acc.push(c.as_os_str());
        match c {
            std::path::Component::RootDir => None, // folded into the drive part
            std::path::Component::Prefix(p) => { acc.push("\\"); Some((p.as_os_str().to_string_lossy().into_owned(), acc.clone())) }
            _ => Some((c.as_os_str().to_string_lossy().into_owned(), acc.clone())),
        }
    }).collect()
}

thread_local! {
    static SCALE: Cell<f32> = const { Cell::new(1.0) };
    static HV: RefCell<HashMap<i32, (f32, u64)>> = RefCell::new(HashMap::new()); // eased hover per element: (0..1, last update)
    static BUSY: Cell<bool> = const { Cell::new(false) }; // something is still easing: paint another frame
    static HOT: Cell<i32> = const { Cell::new(NONE) };
    static PRESS: Cell<(i32, u64)> = const { Cell::new((i32::MIN, 0)) };
    static BRUSH: Cell<isize> = const { Cell::new(0) }; // address box background
    static LIST_FONT: Cell<isize> = const { Cell::new(0) }; // owned SysListView32 HFONT (deleted on restyle)
    static SMOOTH: RefCell<SmoothScroll> = RefCell::new(SmoothScroll::default()); // list pixel-by-pixel spring scroller
    static SCROLL_Y: Cell<f32> = const { Cell::new(0.0) }; // independent exact-pixel viewport offset for smooth Details view
    static ANCHOR_ROW: Cell<isize> = const { Cell::new(-1) }; // Shift-click anchor row in smooth Details mode
    static DRAG_ORIGIN: Cell<Option<(i32, i32)>> = const { Cell::new(None) }; // pending drag origin before threshold
    static PRESS_ROW: Cell<Option<usize>> = const { Cell::new(None) }; // already-selected row pressed without modifiers
    static LIST_BACKBUF: Cell<(isize, isize, isize, i32, i32)> = const { Cell::new((0, 0, 0, 0, 0)) }; // (hdc, hbmp, old_bmp, w, h)
    static LAST_SB_POS: Cell<i32> = const { Cell::new(i32::MIN) }; // avoids redundant SetScrollInfo calls on identical ticks
    static LAST_SB_TICK: Cell<u64> = const { Cell::new(0) }; // throttles non-client scrollbar repaints during smooth scroll
    static FOLDER_ANIM_T0: Cell<u64> = const { Cell::new(0) }; // folder-open transition start tick
    static CLOSING_TAB: Cell<Option<(usize, u64)>> = const { Cell::new(None) }; // tab index collapsing smoothly
}

static SMOOTH_LOCK: OnceLock<(Mutex<bool>, Condvar)> = OnceLock::new();
static SMOOTH_HWND: AtomicIsize = AtomicIsize::new(0);
static SMOOTH_PENDING: AtomicBool = AtomicBool::new(false);

fn smooth_pacer_state() -> &'static (Mutex<bool>, Condvar) {
    SMOOTH_LOCK.get_or_init(|| {
        let pair = (Mutex::new(false), Condvar::new());
        std::thread::spawn(|| {
            let (lock, cvar) = smooth_pacer_state();
            loop {
                {
                    let mut running = lock.lock().unwrap_or_else(|e| e.into_inner());
                    while !*running {
                        running = cvar.wait(running).unwrap_or_else(|e| e.into_inner());
                    }
                }
                if unsafe { DwmFlush() } != 0 {
                    std::thread::sleep(std::time::Duration::from_millis(8));
                }
                let running = lock.lock().map(|g| *g).unwrap_or(false);
                if !running {
                    continue;
                }
                let hwnd = SMOOTH_HWND.load(Relaxed) as HWND;
                if !hwnd.is_null() && !SMOOTH_PENDING.swap(true, Relaxed) {
                    unsafe { PostMessageW(hwnd, WM_SMOOTH_TICK, 0, 0) };
                }
            }
        });
        pair
    })
}

fn start_smooth_pacer(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    SMOOTH_HWND.store(hwnd as isize, Relaxed);
    let (lock, cvar) = smooth_pacer_state();
    if let Ok(mut running) = lock.lock() && !*running {
        SMOOTH_PENDING.store(false, Relaxed);
        *running = true;
        cvar.notify_all();
    }
}

fn stop_smooth_pacer() {
    SMOOTH_PENDING.store(false, Relaxed);
    if let Some((lock, _)) = SMOOTH_LOCK.get() && let Ok(mut running) = lock.lock() {
        *running = false;
    }
}

/// Critically-damped spring scroller with wheel-speed acceleration for 120fps silky-smooth gliding.
#[derive(Default, Clone, Debug)]
pub(crate) struct SmoothScroll {
    pub active: bool,
    pub pos: f32,
    pub target: f32,
    pub vel: f32,
    pub last_tick: Option<std::time::Instant>,
    pub last_wheel: Option<std::time::Instant>,
    pub accel: f32,
    pub last_dir: i8,
    pub carry: f32,
}

impl SmoothScroll {
    /// Applies a mouse-wheel impulse (`dir` = +1 down/right, -1 up/left) ramping acceleration on rapid spins.
    pub(crate) fn impulse(
        &mut self,
        cur_pos: f32,
        max_pos: f32,
        base_px: f32,
        dir: i8,
        snap_step: Option<f32>,
        now: std::time::Instant,
    ) {
        if dir == 0 || max_pos <= 0.0 {
            return;
        }
        if !self.active {
            self.pos = cur_pos.clamp(0.0, max_pos);
            self.target = self.pos;
            self.vel = 0.0;
            self.last_tick = Some(now);
            self.carry = 0.0;
        }
        if dir == self.last_dir
            && self.last_wheel.is_some_and(|t| now.duration_since(t).as_millis() < 220)
        {
            self.accel = (self.accel.max(1.0) * 1.32).min(3.0);
        } else {
            self.accel = 1.0;
        }
        if self.last_dir != 0 && dir != self.last_dir {
            self.target = self.pos;
            self.vel = 0.0;
            self.accel = 1.0;
        }
        self.last_dir = dir;
        self.last_wheel = Some(now);
        self.active = true;

        let mut next = (self.target + (dir as f32) * base_px * self.accel).clamp(0.0, max_pos);
        if let Some(step) = snap_step && step > 1.0 {
            next = (next / step).round().mul_add(step, 0.0).clamp(0.0, max_pos);
        }
        self.target = next;
    }

    /// Advances smooth scroll via instant-response exponential ease-out (`RATE = 18.0`), settling cleanly at `target`.
    pub(crate) fn step(&mut self, now: std::time::Instant, max_pos: f32) -> f32 {
        const RATE: f32 = 18.0;
        let max_pos = max_pos.max(0.0);
        self.target = self.target.clamp(0.0, max_pos);
        let dt = self
            .last_tick
            .map_or(0.008, |t| now.duration_since(t).as_secs_f32())
            .clamp(0.001, 0.05);
        self.last_tick = Some(now);

        let alpha = 1.0 - (-RATE * dt).exp();
        let diff = self.target - self.pos;
        self.pos = (self.pos + diff * alpha).clamp(0.0, max_pos);

        if (self.target - self.pos).abs() < 0.35 {
            self.pos = self.target;
            self.vel = 0.0;
            self.active = false;
            self.carry = 0.0;
        }
        self.pos
    }

    pub(crate) fn reset(&mut self) {
        self.active = false;
        self.vel = 0.0;
        self.carry = 0.0;
        self.accel = 1.0;
        self.last_dir = 0;
        self.last_tick = None;
    }
}

pub fn init_scale() {
    unsafe {
        let dc = GetDC(ptr::null_mut());
        SCALE.set(GetDeviceCaps(dc, LOGPIXELSX as i32) as f32 / 96.0);
        ReleaseDC(ptr::null_mut(), dc);
    }
}

pub fn sc(v: i32) -> i32 { (v as f32 * SCALE.get()).round() as i32 }

fn now() -> u64 { unsafe { GetTickCount64() } }

fn ease(t: f32) -> f32 { t * t * (3.0 - 2.0 * t) }

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        (x + (y - x) * t) as u32
    };
    ch(0) | ch(8) << 8 | ch(16) << 16
}

/// Eased 0..1 hover value of one element; keeps the painter running while it moves.
fn hv(key: i32, on: bool) -> f32 {
    let t = now();
    let target = if on { 1.0 } else { 0.0 };
    let v = HV.with_borrow_mut(|m| {
        let e = m.entry(key).or_insert((0.0, t));
        let dt = t.saturating_sub(e.1).min(50) as f32;
        e.1 = t;
        e.0 = if e.0 < target { (e.0 + dt / 120.0).min(target) } else { (e.0 - dt / 200.0).max(target) };
        e.0
    });
    if v != target { BUSY.set(true); }
    ease(v)
}

/// 1.0 right after a click, easing to 0 over 320 ms.
fn press_t(key: i32) -> f32 {
    let (k, t0) = PRESS.get();
    let t = now().saturating_sub(t0) as f32 / 320.0;
    if k != key || t >= 1.0 { return 0.0; }
    BUSY.set(true);
    (1.0 - t) * (1.0 - t)
}

pub fn font(px: i32, weight: i32, face: &str) -> isize {
    unsafe { CreateFontW(-sc(px), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, w(face).as_ptr()) as isize }
}

pub fn start_tab_close(tab_hwnd: HWND, idx: usize) {
    if tab_hwnd.is_null() || CLOSING_TAB.get().is_some() {
        return;
    }
    CLOSING_TAB.set(Some((idx, now())));
    unsafe {
        SetTimer(tab_hwnd, 4, 16, None);
        InvalidateRect(tab_hwnd, ptr::null(), 0);
    }
}

pub fn cancel_smooth_scroll(_list: HWND) {
    SMOOTH.with_borrow_mut(|s| s.reset());
    stop_smooth_pacer();
}

pub fn reset_smooth_scroll(list: HWND) {
    SCROLL_Y.set(0.0);
    LAST_SB_POS.set(i32::MIN);
    ANCHOR_ROW.set(-1);
    DRAG_ORIGIN.set(None);
    PRESS_ROW.set(None);
    cancel_smooth_scroll(list);
    if !list.is_null() {
        unsafe { sync_smooth_scroll(list); }
    }
}

unsafe fn ensure_backbuf(wdc: HDC, w: i32, h: i32) -> HDC {
    let (dc, bmp, _old, cw, ch) = LIST_BACKBUF.get();
    if dc != 0 && bmp != 0 && cw == w && ch == h {
        return dc as HDC;
    }
    free_backbuf();
    let ndc = CreateCompatibleDC(wdc);
    let nbmp = CreateCompatibleBitmap(wdc, w, h);
    let nold = SelectObject(ndc, nbmp);
    LIST_BACKBUF.set((ndc as isize, nbmp as isize, nold as isize, w, h));
    ndc
}

unsafe fn free_backbuf() {
    let (dc, bmp, old, _, _) = LIST_BACKBUF.replace((0, 0, 0, 0, 0));
    if dc != 0 {
        if old != 0 {
            SelectObject(dc as HDC, old as HGDIOBJ);
        }
        if bmp != 0 {
            DeleteObject(bmp as HGDIOBJ);
        }
        DeleteDC(dc as HDC);
    }
}

unsafe fn fill_fast(dc: HDC, r: RECT, c: u32, rad: i32) {
    if r.right <= r.left || r.bottom <= r.top {
        return;
    }
    let rad = if winrust_common::style::style().square() { 0 } else { rad };
    let old_c = SetDCBrushColor(dc, c);
    let br = GetStockObject(DC_BRUSH);
    if rad <= 0 {
        FillRect(dc, &r, br as HBRUSH);
    } else {
        let ob = SelectObject(dc, br);
        let op = SelectObject(dc, GetStockObject(NULL_PEN));
        RoundRect(dc, r.left, r.top, r.right + 1, r.bottom + 1, rad, rad);
        SelectObject(dc, ob);
        SelectObject(dc, op);
    }
    SetDCBrushColor(dc, old_c);
}

/// True when `Details` view uses our independent pixel-exact double-buffered viewport instead of Win32 row-snapped scrolling.
pub fn smooth_details_on() -> bool {
    cfg::get().smooth_scroll
        && ST.with(|c| c.try_borrow().map_or(false, |s| s.view == ViewMode::Details))
}

unsafe fn smooth_details_bounds(list: HWND) -> (i32, i32, i32, i32, f32) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let hdr_bot = header_height(list);
    let view_h = (cr.bottom - hdr_bot).max(1);
    let rh = sc(row_h()).max(1);
    let count = SendMessageW(list, LVM_GETITEMCOUNT, 0, 0).max(0) as i32;
    let total_h = count.saturating_mul(rh);
    let max_pos = (total_h - view_h).max(0) as f32;
    (hdr_bot, view_h, rh, count, max_pos)
}

unsafe fn update_vert_sb_pos_throttled(list: HWND, pos: i32, force: bool) {
    if LAST_SB_POS.get() == pos {
        return;
    }
    let t = now();
    if !force && t.saturating_sub(LAST_SB_TICK.get()) < 16 {
        return;
    }
    LAST_SB_TICK.set(t);
    LAST_SB_POS.set(pos);
    let mut si: SCROLLINFO = std::mem::zeroed();
    si.cbSize = size_of::<SCROLLINFO>() as u32;
    si.fMask = SIF_POS;
    si.nPos = pos;
    SetScrollInfo(list, SB_VERT as i32, &si, 1);
}

unsafe fn update_vert_sb_pos(list: HWND, pos: i32) {
    update_vert_sb_pos_throttled(list, pos, true);
}

/// Clamps `SCROLL_Y` to current content bounds and synchronizes the Win32 vertical scrollbar (`SB_VERT`) in pixels.
pub unsafe fn sync_smooth_scroll(list: HWND) {
    if list.is_null() || !smooth_details_on() {
        return;
    }
    let (_, view_h, rh, count, max_pos) = smooth_details_bounds(list);
    let total_h = count.saturating_mul(rh);
    let y = SCROLL_Y.get().clamp(0.0, max_pos);
    SCROLL_Y.set(y);
    let pos_i = y.round() as i32;
    LAST_SB_POS.set(pos_i);
    let mut si: SCROLLINFO = std::mem::zeroed();
    si.cbSize = size_of::<SCROLLINFO>() as u32;
    si.fMask = SIF_RANGE | SIF_PAGE | SIF_POS;
    if total_h > view_h {
        si.nMin = 0;
        si.nMax = total_h - 1;
        si.nPage = view_h as u32;
        si.nPos = pos_i;
    }
    SetScrollInfo(list, SB_VERT as i32, &si, 1);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    InvalidateRect(list, &rc(0, header_height(list), cr.right, cr.bottom), 0);
}

/// Centers `idx` vertically in the viewport when `smooth_details_on()` is active. Returns `false` if list is not sized yet.
pub unsafe fn center_row_smooth(list: HWND, idx: isize) -> bool {
    let (_, view_h, rh, count, max_pos) = smooth_details_bounds(list);
    if idx < 0 || idx >= count as isize || view_h <= rh {
        return false;
    }
    let next = ((idx as i32 * rh) - (view_h - rh) / 2).clamp(0, max_pos as i32) as f32;
    SCROLL_Y.set(next);
    update_vert_sb_pos(list, next.round() as i32);
    invalidate_body(list);
    true
}

unsafe fn smooth_row_at(list: HWND, client_y: i32) -> isize {
    let (hdr_bot, _, rh, count, _) = smooth_details_bounds(list);
    if client_y < hdr_bot {
        return -1;
    }
    let idx = ((client_y - hdr_bot + SCROLL_Y.get().round() as i32) / rh) as isize;
    if idx >= 0 && idx < count as isize { idx } else { -1 }
}

/// Hit-tests a list client coordinate, respecting `SCROLL_Y` when smooth `Details` mode is active.
pub unsafe fn hit_row(list: HWND, pt: POINT) -> isize {
    if smooth_details_on() {
        return smooth_row_at(list, pt.y);
    }
    let mut ht: LVHITTESTINFO = std::mem::zeroed();
    ht.pt = pt;
    SendMessageW(list, LVM_HITTEST, 0, &mut ht as *mut _ as isize)
}

/// Client-space edit placement in smooth `Details` mode (used to align `LVM_GETEDITCONTROL` with `SCROLL_Y`).
pub unsafe fn position_smooth_edit(list: HWND, edit: HWND, idx: usize) {
    if !smooth_details_on() || edit.is_null() {
        return;
    }
    ensure_row_visible_smooth(list, idx as isize);
    let (hdr_bot, _, rh, _, _) = smooth_details_bounds(list);
    let y = hdr_bot + idx as i32 * rh - SCROLL_Y.get().round() as i32;
    let col0_w = (SendMessageW(list, LVM_GETCOLUMNWIDTH, 0, 0) as i32).max(sc(180));
    let left = -(GetScrollPos(list, SB_HORZ as i32)) + sc(42);
    let width = (col0_w - sc(48)).max(sc(100));
    MoveWindow(edit, left, y + sc(4), width, (rh - sc(8)).max(sc(18)), 1);
    invalidate_body(list);
}

pub unsafe fn ensure_row_visible_smooth(list: HWND, idx: isize) {
    if idx < 0 || !smooth_details_on() {
        return;
    }
    let (_, view_h, rh, _, max_pos) = smooth_details_bounds(list);
    let top_px = idx as i32 * rh;
    let bot_px = top_px + rh;
    let cur = SCROLL_Y.get();
    let mut next = cur;
    if (top_px as f32) < cur {
        next = top_px as f32;
    } else if (bot_px as f32) > cur + view_h as f32 {
        next = (bot_px - view_h).max(0) as f32;
    }
    let next = next.clamp(0.0, max_pos);
    if (next - cur).abs() > 0.1 {
        SCROLL_Y.set(next);
        update_vert_sb_pos(list, next.round() as i32);
    }
}

pub fn start_folder_anim(list: HWND) {
    if !cfg::get().anim_folder || list.is_null() {
        FOLDER_ANIM_T0.set(0);
        return;
    }
    FOLDER_ANIM_T0.set(now());
    unsafe {
        SetTimer(list, 12, 16, None);
        InvalidateRect(list, ptr::null(), 0);
    }
}

// ---------- window frame ----------

/// Dark title bar in the bar's colours, rounded corners.
pub fn dark_title(h: HWND) {
    unsafe {
        let set = |attr: u32, v: i32| { DwmSetWindowAttribute(h, attr, &v as *const _ as _, 4); };
        set(20, !winrust_common::style::style().light() as i32); // immersive dark mode, except on the light style
        set(33, if winrust_common::style::style().square() { 1 } else { 2 }); // round corners, square in the terminal and tiling styles
        set(35, pal().bg as i32); // caption
        set(36, pal().text as i32); // caption text
        set(34, pal().line as i32); // border
    }
}

/// Dark context menus / scrollbars for the whole process (uxtheme's unnamed exports 135 and 136). Missing = stays light.
pub fn dark_mode() {
    unsafe {
        let m = LoadLibraryW(w("uxtheme.dll").as_ptr());
        if m.is_null() { return; }
        if let Some(f) = GetProcAddress(m, 135usize as *const u8) { std::mem::transmute::<_, extern "system" fn(i32) -> i32>(f)(2); } // SetPreferredAppMode(ForceDark)
        if let Some(f) = GetProcAddress(m, 136usize as *const u8) { std::mem::transmute::<_, extern "system" fn()>(f)(); } // FlushMenuThemes
    }
}

/// The WinRust style or font settings changed: lists/edits take the new colours and font, everything repaints.
pub unsafe fn restyle(h: HWND) {
    unsafe extern "system" fn each(c: HWND, _: LPARAM) -> i32 {
        let mut cls = [0u16; 32];
        let n = GetClassNameW(c, cls.as_mut_ptr(), 32).max(0) as usize;
        if String::from_utf16_lossy(&cls[..n]) == "SysListView32" {
            style_list(c);
        }
        1
    }
    EnumChildWindows(h, Some(each), 0);
    let edit = ST.with(|c| c.try_borrow().map_or(ptr::null_mut(), |s| s.edit));
    if !edit.is_null() {
        let prev = SendMessageW(edit, WM_GETFONT, 0, 0);
        let nf = font(14, 400, active_face());
        SendMessageW(edit, WM_SETFONT, nf as usize, 1);
        if prev != 0 && prev != nf {
            DeleteObject(prev as _);
        }
    }
    let old_br = BRUSH.replace(0);
    if old_br != 0 {
        DeleteObject(old_br as HGDIOBJ);
    }
    let (a, b) = FONTS.replace((0, 0));
    for f in [a, b].into_iter().filter(|&f| f != 0) {
        DeleteObject(f as HGDIOBJ);
    }
    dark_title(h);
    let old = SetClassLongPtrW(h, GCLP_HBRBACKGROUND, CreateSolidBrush(pal().bg) as isize);
    if old != 0 {
        DeleteObject(old as HGDIOBJ);
    }
    RedrawWindow(h, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME);
}

/// Dark list: themed scrollbars and header, own colours and font, configured row height.
pub fn style_list(list: HWND) {
    unsafe {
        SetWindowTheme(list, w("DarkMode_Explorer").as_ptr(), ptr::null());
        let hdr = SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND;
        SetWindowTheme(hdr, w("DarkMode_ItemsView").as_ptr(), ptr::null());
        for (m, c) in [(LVM_SETBKCOLOR, listbg()), (LVM_SETTEXTBKCOLOR, listbg()), (LVM_SETTEXTCOLOR, pal().text)] { SendMessageW(list, m, 0, c as isize); }
        let nf = font(14, 400, active_face());
        SendMessageW(list, WM_SETFONT, nf as usize, 1);
        let old_f = LIST_FONT.replace(nf);
        if old_f != 0 && old_f != nf {
            DeleteObject(old_f as HGDIOBJ);
        }
        let use_rh = ST.with(|c| c.try_borrow().map_or(true, |s| s.view == ViewMode::Details));
        row_height(list, use_rh);
        SetWindowSubclass(list, Some(list_sub), 1, 0); // paints the column header & handles Ctrl+Scroll / smooth scroll
    }
}

pub fn row_h() -> i32 { cfg::get().density.row_h() }

/// Details rows get `row_h()` tall through an empty 1 px wide state image list.
/// Off for non-Details views so a state image never takes room next to thumbnails/icons.
pub fn row_height(list: HWND, on: bool) {
    unsafe {
        let il = if on { ImageList_Create(1, sc(row_h()), ILC_COLOR32, 1, 1) as isize } else { 0 };
        let old = SendMessageW(list, LVM_SETIMAGELIST, LVSIL_STATE as usize, il);
        if old != 0 { ImageList_Destroy(old as _); }
    }
}

thread_local! {
    static ROWHOT: Cell<isize> = const { Cell::new(-1) }; // list row under the pointer
    static FONTS: Cell<(isize, isize)> = const { Cell::new((0, 0)) }; // (name, details) fonts of the list rows
}

fn today_yest_ymd() -> (String, String) {
    let mut now: windows_sys::Win32::Foundation::FILETIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime(&mut now) };
    let now = (now.dwHighDateTime as u64) << 32 | now.dwLowDateTime as u64;
    (date_text(now), date_text(now.saturating_sub(864_000_000_000))) // 24 h in 100 ns ticks
}

pub(crate) fn friendly_date_with_days(ft: u64, today: &str, yest: &str) -> String {
    if ft == 0 {
        return String::new();
    }
    let s = date_text(ft);
    match s.get(..10) {
        Some(d) if s.len() >= 16 && today.get(..10) == Some(d) => tf!("Сегодня, {}", "Today, {}", ja: "今日 {}", pt: "Hoje, {}", zh: "今天 {}", es: "Hoy, {}", &s[11..]),
        Some(d) if s.len() >= 16 && yest.get(..10) == Some(d) => tf!("Вчера, {}", "Yesterday, {}", ja: "昨日 {}", pt: "Ontem, {}", zh: "昨天 {}", es: "Ayer, {}", &s[11..]),
        _ => s,
    }
}

/// "Today, 09:48" / "Yesterday, 21:50" for recent files, the plain date otherwise.
pub(crate) fn friendly_date(ft: u64) -> String {
    if ft == 0 {
        return String::new();
    }
    let (today, yest) = today_yest_ymd();
    friendly_date_with_days(ft, &today, &yest)
}

/// "3 items" with the right plural: the status line counts rows and the selection.
fn items_text(k: usize) -> String {
    match lang!() {
        Lang::Ru => match (k % 10, k % 100) {
            (1, x) if x != 11 => format!("{k} объект"),
            (2..=4, x) if !(12..=14).contains(&x) => format!("{k} объекта"),
            _ => format!("{k} объектов"),
        },
        Lang::Ja => format!("{k} 個の項目"),
        Lang::Pt => format!("{k} ite{}", if k == 1 { "m" } else { "ns" }),
        Lang::Zh => format!("{k} 个项目"),
        Lang::Es => format!("{k} elemento{}", if k == 1 { "" } else { "s" }),
        Lang::En => format!("{k} item{}", if k == 1 { "" } else { "s" }),
    }
}

struct DetailsFrame {
    cols: Vec<Col>,
    cw: Vec<i32>,
    x_base: Vec<i32>,
    himl: isize,
    iw: i32,
    ih: i32,
    focus: bool,
    bg: u32,
    text_c: u32,
    dim_c: u32,
    accent_c: u32,
    line_c: u32,
    today_ymd: String,
    yest_ymd: String,
    need_meta: bool,
    clear_bg: bool,
}

impl DetailsFrame {
    unsafe fn build(list: HWND, cfg_now: &cfg::Config, clear_bg: bool) -> Self {
        let cols = ST.with(|c| c.try_borrow().map_or_else(|_| cfg_now.cols.clone(), |s| s.cols.clone()));
        let total_cols = 1 + cols.len();
        let cw: Vec<i32> = (0..total_cols).map(|k| SendMessageW(list, LVM_GETCOLUMNWIDTH, k, 0) as i32).collect();
        let mut x_base = Vec::with_capacity(total_cols);
        let mut acc = 0;
        for &w in &cw {
            x_base.push(acc);
            acc += w;
        }
        let himl = SendMessageW(list, LVM_GETIMAGELIST, LVSIL_SMALL as usize, 0);
        let (mut iw, mut ih) = (0, 0);
        if himl != 0 {
            ImageList_GetIconSize(himl as _, &mut iw, &mut ih);
        }
        let p = pal();
        let (today_ymd, yest_ymd) = today_yest_ymd();
        Self {
            need_meta: cols.contains(&Col::Dimensions) || cols.contains(&Col::Date),
            cols,
            cw,
            x_base,
            himl,
            iw,
            ih,
            focus: GetFocus() == list,
            bg: listbg(),
            text_c: p.text,
            dim_c: p.dim,
            accent_c: p.accent,
            line_c: p.line,
            today_ymd,
            yest_ymd,
            clear_bg,
        }
    }
}

fn col_cell_text(
    frame: &DetailsFrame,
    col: Col,
    name: &str,
    is_dir: bool,
    size: u64,
    time: u64,
    created: u64,
    accessed: u64,
    attrs: u32,
    dims: Option<(u32, u32)>,
    date_taken: u64,
) -> (String, u32) {
    let p = Path::new(name);
    let hit_of_search = p.is_absolute();
    match col {
        Col::Date => (friendly_date_with_days(if date_taken > 0 { date_taken } else { time }, &frame.today_ymd, &frame.yest_ymd), DT_LEFT),
        Col::DateCreated => (friendly_date_with_days(created, &frame.today_ymd, &frame.yest_ymd), DT_LEFT),
        Col::DateModified => (friendly_date_with_days(time, &frame.today_ymd, &frame.yest_ymd), DT_LEFT),
        Col::DateAccessed => (friendly_date_with_days(accessed, &frame.today_ymd, &frame.yest_ymd), DT_LEFT),
        Col::Type => {
            let kind = if hit_of_search {
                p.parent().map_or(String::new(), |d| d.to_string_lossy().into_owned())
            } else {
                type_text(name, is_dir)
            };
            (kind, DT_LEFT | DT_PATH_ELLIPSIS)
        }
        Col::Size => {
            let s = if !is_dir || size > 0 { size_text(size) } else { String::new() };
            (s, DT_RIGHT)
        }
        Col::Dimensions => (crate::meta::dims_text(dims), DT_RIGHT),
        Col::Attributes => (crate::meta::attrs_text(attrs), DT_LEFT),
        Col::Name => (String::new(), DT_LEFT),
    }
}

unsafe fn header_height(list: HWND) -> i32 {
    let hdr = SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND;
    if hdr.is_null() {
        return 0;
    }
    let mut hr: RECT = std::mem::zeroed();
    GetWindowRect(hdr, &mut hr);
    (hr.bottom - hr.top).max(0)
}

/// Renders a single row in `Details` view using precomputed frame metrics and fast GDI fills.
#[allow(clippy::too_many_arguments)]
unsafe fn draw_details_row(
    dc: HDC,
    list: HWND,
    cr: RECT,
    i: usize,
    r_left: i32,
    r_top: i32,
    r_bot: i32,
    anim_e: f32,
    cfg_now: &cfg::Config,
    frame: &DetailsFrame,
) {
    let row = ST.with(|c| {
        let mut st = c.try_borrow_mut().ok()?;
        let State { dir, rows, .. } = &mut *st;
        let r = rows.get_mut(i)?;
        if !r.hdr {
            if r.icon < 0 {
                r.icon = icon_of(&dir.join(&r.name), r.dir);
            }
            if !r.icon_asked && needs_custom_icon(&r.name, r.dir, r.attrs) {
                r.icon_asked = true;
                queue_custom_icon(i, dir.join(&r.name));
            }
            if frame.need_meta && !r.meta_asked && !r.dir && crate::meta::is_media_ext(&r.name) {
                r.meta_asked = true;
                queue_meta(i, dir.join(&r.name));
            }
        }
        Some((
            r.name.clone(), r.dir, r.size, r.time, r.created, r.accessed, r.attrs,
            r.dims, r.date_taken, r.icon, r.hdr,
        ))
    });
    let Some((name, is_dir, size, time, created, accessed, attrs, dims, date_taken, icon, hdr)) = row else {
        return;
    };
    if frame.clear_bg {
        fill_fast(dc, rc(0, r_top, cr.right, r_bot), frame.bg, 0);
    }
    let slide_x = ((1.0 - anim_e) * sc(16) as f32) as i32;
    if hdr {
        let x0 = r_left + slide_x;
        if FONTS.get().0 == 0 { FONTS.set((font(14, 400, active_face()), font(13, 400, active_face()))); }
        SetBkMode(dc, TRANSPARENT as i32);
        let of = SelectObject(dc, FONTS.get().0 as HFONT);
        text(dc, &name[1..], rc(x0 + sc(16), r_top + sc(8), cr.right, r_bot), mix(frame.bg, frame.accent_c, anim_e), DT_LEFT);
        fill_fast(dc, rc(sc(16), r_bot - 1, cr.right - sc(16), r_bot), frame.line_c, 0);
        SelectObject(dc, of);
        return;
    }
    let sel = SendMessageW(list, LVM_GETITEMSTATE, i, (LVIS_SELECTED | LVIS_DROPHILITED) as isize) as u32 & (LVIS_SELECTED | LVIS_DROPHILITED) != 0;
    let hot = ROWHOT.get() == i as isize;
    let pill = rc(sc(6), r_top + sc(2), cr.right - sc(6), r_bot - sc(2));
    let bg = match (sel, frame.focus) {
        (true, true) => mix(frame.bg, frame.accent_c, if hot { 0.26 } else { 0.20 }),
        (true, false) => mix(frame.bg, frame.text_c, 0.10),
        _ if hot => mix(frame.bg, frame.text_c, 0.055),
        _ if cfg_now.zebra && i % 2 == 1 => mix(frame.bg, frame.text_c, 0.028),
        _ => frame.bg,
    };
    if bg != frame.bg {
        if cfg_now.enhanced_hover && (sel || hot) {
            fill_fast(dc, pill, mix(frame.line_c, frame.accent_c, if sel { 0.6 } else { 0.32 }), sc(10));
            fill_fast(dc, rc(pill.left + 1, pill.top + 1, pill.right - 1, pill.bottom - 1), mix(frame.bg, bg, anim_e), sc(9));
        } else {
            fill_fast(dc, pill, mix(frame.bg, bg, anim_e), sc(10));
        }
    }
    if sel {
        fill_fast(dc, rc(pill.left, pill.top + sc(8), pill.left + sc(3), pill.bottom - sc(8)), if frame.focus { frame.accent_c } else { frame.dim_c }, sc(3));
    }
    let x0 = r_left + slide_x + frame.x_base[0];
    if icon >= 0 && frame.himl != 0 {
        ImageList_Draw(frame.himl as _, icon, dc, x0 + sc(16), (r_top + r_bot - frame.ih) / 2, ILD_TRANSPARENT);
    }
    if FONTS.get().0 == 0 { FONTS.set((font(14, 400, active_face()), font(13, 400, active_face()))); }
    let (f_name, f_det) = FONTS.get();
    SetBkMode(dc, TRANSPARENT as i32);
    let of = SelectObject(dc, f_name as HFONT);
    let p = Path::new(&name);
    let shown = if p.is_absolute() { p.file_name().map_or(name.as_str(), |n| n.to_str().unwrap_or(name.as_str())) } else { name.as_str() };
    let c0_right = frame.x_base.get(1).map_or(cr.right, |&xb| r_left + slide_x + xb) - sc(8);
    text(dc, shown, rc(x0 + sc(16) + frame.iw + sc(12), r_top, c0_right, r_bot), mix(frame.bg, frame.text_c, anim_e), DT_LEFT);
    SelectObject(dc, f_det as HFONT);
    let dim = mix(frame.bg, if sel { mix(frame.dim_c, frame.text_c, 0.45) } else { frame.dim_c }, anim_e);
    for (idx, &col) in frame.cols.iter().enumerate() {
        let ci = idx + 1;
        let (cell_txt, align) = col_cell_text(frame, col, &name, is_dir, size, time, created, accessed, attrs, dims, date_taken);
        if cell_txt.is_empty() { continue; }
        let xci = r_left + slide_x + frame.x_base[ci];
        let (left, right) = if align & DT_RIGHT != 0 {
            (xci, xci + frame.cw[ci] - sc(14))
        } else {
            (xci + sc(10), xci + frame.cw[ci] - sc(8))
        };
        if right > left {
            text(dc, &cell_txt, rc(left, r_top, right, r_bot), dim, align);
        }
    }
    SelectObject(dc, of);
}

fn folder_anim_e(cfg_now: &cfg::Config) -> f32 {
    if !cfg_now.anim_folder {
        return 1.0;
    }
    let t0 = FOLDER_ANIM_T0.get();
    if t0 == 0 {
        return 1.0;
    }
    let t = (now().saturating_sub(t0) as f32 / 140.0).clamp(0.0, 1.0);
    if t >= 1.0 {
        FOLDER_ANIM_T0.set(0);
    }
    1.0 - (1.0 - t).powi(3)
}

unsafe fn draw_empty_state(dc: HDC, w: i32, h: i32) {
    let (f_big, f_txt) = (font(40, 400, winrust_common::style::icon_face()) as HFONT, font(14, 400, active_face()) as HFONT);
    SetBkMode(dc, TRANSPARENT as i32);
    let mid = h / 3;
    let of = SelectObject(dc, f_big);
    text(dc, "\u{E8B7}", rc(0, mid - sc(40), w, mid + sc(10)), mix(listbg(), pal().dim, 0.5), DT_CENTER);
    SelectObject(dc, f_txt);
    let msg = if SEARCHING.with_borrow(|s| s.is_some()) {
        t!("Ничего не найдено", "Nothing found", ja: "何も見つかりません", pt: "Nada encontrado", zh: "未找到任何内容", es: "No se encontraron resultados")
    } else {
        t!("Эта папка пуста", "This folder is empty", ja: "このフォルダーは空です", pt: "Esta pasta está vazia", zh: "此文件夹为空", es: "Esta carpeta está vacía")
    };
    text(dc, msg, rc(0, mid + sc(14), w, mid + sc(40)), pal().dim, DT_CENTER);
    SelectObject(dc, of);
    DeleteObject(f_big);
    DeleteObject(f_txt);
}

/// The details rows (and Tiles view), painted by hand (`NM_CUSTOMDRAW` of the list). Icon grid views use native rendering.
pub unsafe fn list_draw(lp: LPARAM) -> LRESULT {
    let cd = &*(lp as *const NMLVCUSTOMDRAW);
    let list = cd.nmcd.hdr.hwndFrom;
    let view = ST.with(|c| c.try_borrow().map_or(ViewMode::Details, |s| s.view));
    if !matches!(view, ViewMode::Details | ViewMode::Tiles) {
        return CDRF_DODEFAULT as isize;
    }
    let dc = cd.nmcd.hdc;
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let cfg_now = cfg::get();
    let anim_e = folder_anim_e(&cfg_now);
    match cd.nmcd.dwDrawStage {
        CDDS_PREPAINT => (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as isize,
        CDDS_POSTPAINT => {
            if SendMessageW(list, LVM_GETITEMCOUNT, 0, 0) <= 0 {
                draw_empty_state(dc, cr.right, cr.bottom);
            }
            CDRF_DODEFAULT as isize
        }
        CDDS_ITEMPREPAINT => {
            let i = cd.nmcd.dwItemSpec;
            if view == ViewMode::Tiles {
                let row = ST.with(|c| {
                    let mut st = c.try_borrow_mut().ok()?;
                    let State { dir, rows, himl, .. } = &mut *st;
                    let r = rows.get_mut(i)?;
                    if !r.hdr {
                        if r.icon < 0 {
                            r.icon = icon_of(&dir.join(&r.name), r.dir);
                        }
                        if !r.icon_asked && needs_custom_icon(&r.name, r.dir, r.attrs) {
                            r.icon_asked = true;
                            queue_custom_icon(i, dir.join(&r.name));
                        }
                        if r.thumb == -2 {
                            r.thumb = -1;
                            if let Some(tx) = TX.get() {
                                let _ = tx.send((GEN.load(Relaxed), i, dir.join(&r.name), sc(view.icon_px())));
                            }
                        }
                    }
                    Some((r.name.clone(), r.dir, r.size, r.icon, r.thumb, *himl))
                });
                let Some((name, is_dir, size, icon, thumb, normal_himl)) = row else {
                    return CDRF_DODEFAULT as isize;
                };
                let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
                SendMessageW(list, LVM_GETITEMRECT, i, &mut r as *mut _ as isize);
                let cell = rc(r.left, r.top, r.right.max(r.left + sc(258)), r.bottom.max(r.top + sc(74)));
                let b = CreateSolidBrush(listbg());
                FillRect(dc, &cell, b);
                DeleteObject(b);
                let sel = SendMessageW(list, LVM_GETITEMSTATE, i, (LVIS_SELECTED | LVIS_DROPHILITED) as isize) as u32 & (LVIS_SELECTED | LVIS_DROPHILITED) != 0;
                let hot = ROWHOT.get() == i as isize;
                let focus = GetFocus() == list;
                let card_r = rc(cell.left + sc(4), cell.top + sc(4), cell.left + sc(254), cell.top + sc(66));
                let bg = match (sel, focus) {
                    (true, true) => mix(listbg(), pal().accent, if hot { 0.28 } else { 0.20 }),
                    (true, false) => mix(listbg(), pal().text, 0.11),
                    _ if hot => mix(listbg(), pal().text, 0.065),
                    _ => mix(listbg(), pal().text, 0.025),
                };
                if cfg_now.enhanced_hover && (sel || hot) {
                    fill(dc, card_r, mix(pal().line, pal().accent, if sel { 0.6 } else { 0.35 }), sc(10));
                    fill(dc, rc(card_r.left + 1, card_r.top + 1, card_r.right - 1, card_r.bottom - 1), bg, sc(9));
                } else {
                    fill(dc, card_r, bg, sc(10));
                }
                if sel {
                    fill(dc, rc(card_r.left, card_r.top + sc(10), card_r.left + sc(3), card_r.bottom - sc(10)), if focus { pal().accent } else { pal().dim }, sc(3));
                }
                let px = sc(ViewMode::Tiles.icon_px());
                let ix = card_r.left + sc(10);
                let iy = (card_r.top + card_r.bottom - px) / 2;
                if thumb >= 0 && normal_himl != 0 {
                    ImageList_Draw(normal_himl as _, thumb, dc, ix, iy, ILD_TRANSPARENT);
                } else if icon >= 0 {
                    let himl = SendMessageW(list, LVM_GETIMAGELIST, LVSIL_SMALL as usize, 0);
                    let (mut iw, mut ih) = (0, 0);
                    ImageList_GetIconSize(himl as _, &mut iw, &mut ih);
                    ImageList_Draw(himl as _, icon, dc, ix + (px - iw) / 2, (card_r.top + card_r.bottom - ih) / 2, ILD_TRANSPARENT);
                }
                if FONTS.get().0 == 0 { FONTS.set((font(14, 400, active_face()), font(12, 400, active_face()))); }
                let (f_name, f_det) = FONTS.get();
                SetBkMode(dc, TRANSPARENT as i32);
                let of = SelectObject(dc, f_name as HFONT);
                let p = Path::new(&name);
                let shown = if p.is_absolute() { p.file_name().map_or(name.clone(), |n| n.to_string_lossy().into_owned()) } else { name.clone() };
                let tx = ix + px + sc(10);
                text(dc, &shown, rc(tx, card_r.top + sc(8), card_r.right - sc(10), card_r.top + sc(30)), pal().text, DT_LEFT);
                SelectObject(dc, f_det as HFONT);
                let kind = type_text(&name, is_dir);
                let sub = if !is_dir || size > 0 { format!("{kind}  \u{00B7}  {}", size_text(size)) } else { kind };
                text(dc, &sub, rc(tx, card_r.top + sc(30), card_r.right - sc(10), card_r.bottom - sc(6)), pal().dim, DT_LEFT);
                SelectObject(dc, of);
                return CDRF_SKIPDEFAULT as isize;
            }

            // Details view
            let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
            SendMessageW(list, LVM_GETITEMRECT, i, &mut r as *mut _ as isize);
            let frame = DetailsFrame::build(list, &cfg_now, true);
            draw_details_row(dc, list, cr, i, r.left, r.top, r.bottom, anim_e, &cfg_now, &frame);
            CDRF_SKIPDEFAULT as isize
        }
        _ => CDRF_DODEFAULT as isize,
    }
}

/// Flicker-free cached-backbuffer painter for independent pixel smooth `Details` scrolling (`SCROLL_Y`).
unsafe fn paint_smooth_details(list: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(list, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let (hdr_bot, view_h, rh, count, max_pos) = smooth_details_bounds(list);
    let sy = SCROLL_Y.get().clamp(0.0, max_pos);
    SCROLL_Y.set(sy);
    let sy_i = sy.round() as i32;

    let w = cr.right.max(1);
    let h = view_h.max(1);
    let dc = ensure_backbuf(wdc, w, h);

    let cfg_now = cfg::get();
    let anim_e = folder_anim_e(&cfg_now);
    let frame = DetailsFrame::build(list, &cfg_now, false);
    fill_fast(dc, rc(0, 0, w, h), frame.bg, 0);

    if count <= 0 {
        draw_empty_state(dc, w, h);
    } else {
        let h_left = -(GetScrollPos(list, SB_HORZ as i32));
        let off_cr = rc(0, 0, cr.right, h);
        let first = (sy_i / rh).max(0) as usize;
        let last = (((sy_i + h - 1) / rh).max(0) as usize).min(count.saturating_sub(1) as usize);
        for i in first..=last {
            let r_top = (i as i32) * rh - sy_i;
            draw_details_row(dc, list, off_cr, i, h_left, r_top, r_top + rh, anim_e, &cfg_now, &frame);
        }
    }

    BitBlt(wdc, 0, hdr_bot, cr.right, view_h, dc, 0, 0, SRCCOPY);
    EndPaint(list, &ps);

    let hdr = SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND;
    if !hdr.is_null() && ps.rcPaint.top < hdr_bot {
        UpdateWindow(hdr);
    }
    let edit = SendMessageW(list, LVM_GETEDITCONTROL, 0, 0) as HWND;
    if !edit.is_null() {
        UpdateWindow(edit);
    }
}

/// Name column takes what the remaining columns leave, so the list avoids a horizontal scrollbar.
pub unsafe fn fit_columns(list: HWND) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let hdr = SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND;
    let count = if hdr.is_null() { 0 } else { SendMessageW(hdr, 0x1200, 0, 0) as usize }; // HDM_GETITEMCOUNT
    if count == 0 {
        return;
    }
    let rest: i32 = (1..count).map(|k| SendMessageW(list, LVM_GETCOLUMNWIDTH, k, 0) as i32).sum();
    SendMessageW(list, LVM_SETCOLUMNWIDTH, 0, (cr.right - rest).max(sc(180)) as isize);
}

/// The list row under the pointer (-1: none), kept by the list's subclass.
pub fn row_hot() -> isize { ROWHOT.get() }

/// Repaints one row (hover moved on or off it).
unsafe fn redraw_row(list: HWND, i: isize) {
    if i < 0 { return; }
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    if smooth_details_on() {
        let (hdr_bot, _, rh, count, _) = smooth_details_bounds(list);
        if i < count as isize {
            let y0 = hdr_bot + (i as i32) * rh - SCROLL_Y.get().round() as i32;
            let y1 = (y0 + rh).min(cr.bottom);
            let y0 = y0.max(hdr_bot);
            if y1 > y0 {
                InvalidateRect(list, &rc(0, y0, cr.right, y1), 0);
            }
        }
        return;
    }
    let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
    if SendMessageW(list, LVM_GETITEMRECT, i as usize, &mut r as *mut _ as isize) != 0 {
        InvalidateRect(list, &rc(0, r.top, cr.right, r.bottom), 0);
    }
}

unsafe fn scroll_bounds(h: HWND, bar: i32) -> (f32, f32) {
    let mut si: SCROLLINFO = std::mem::zeroed();
    si.cbSize = size_of::<SCROLLINFO>() as u32;
    si.fMask = SIF_RANGE | SIF_PAGE | SIF_POS;
    if GetScrollInfo(h, bar, &mut si) == 0 {
        return (0.0, 0.0);
    }
    let max_pos = (si.nMax - (si.nPage as i32) + 1).max(0) as f32;
    ((si.nPos as f32).clamp(0.0, max_pos), max_pos)
}

unsafe fn set_row_state(list: HWND, idx: usize, mask: u32, state: u32) {
    let mut it: LVITEMW = std::mem::zeroed();
    it.stateMask = mask;
    it.state = state;
    SendMessageW(list, LVM_SETITEMSTATE, idx, &it as *const _ as isize);
}

unsafe fn is_row_selected(list: HWND, idx: usize) -> bool {
    SendMessageW(list, LVM_GETITEMSTATE, idx, LVIS_SELECTED as isize) as u32 & LVIS_SELECTED != 0
}

unsafe fn invalidate_body(list: HWND) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    InvalidateRect(list, &rc(0, header_height(list), cr.right, cr.bottom), 0);
}

unsafe fn apply_smooth_select(list: HWND, i: usize, ctrl: bool, shift: bool, count: usize) {
    let mask = LVIS_SELECTED | LVIS_FOCUSED;
    if shift {
        let anchor = ANCHOR_ROW.get().clamp(0, count.saturating_sub(1) as isize) as usize;
        set_row_state(list, usize::MAX, mask, 0);
        let (lo, hi) = if anchor <= i { (anchor, i) } else { (i, anchor) };
        for r in lo..=hi {
            set_row_state(list, r, LVIS_SELECTED, LVIS_SELECTED);
        }
        set_row_state(list, i, LVIS_FOCUSED, LVIS_FOCUSED);
    } else if ctrl {
        let was_sel = is_row_selected(list, i);
        set_row_state(list, i, mask, if was_sel { LVIS_FOCUSED } else { mask });
        ANCHOR_ROW.set(i as isize);
    } else {
        set_row_state(list, usize::MAX, mask, 0);
        set_row_state(list, i, mask, mask);
        ANCHOR_ROW.set(i as isize);
    }
}

/// List subclass: row hover, custom header, Ctrl+Scroll zoom, 120fps spring smooth scroll, and independent pixel viewport for smooth Details.
unsafe extern "system" fn list_sub(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let smooth_det = smooth_details_on();

    if smooth_det {
        match m {
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                paint_smooth_details(h);
                return 0;
            }
            WM_SIZE => {
                let r = DefSubclassProc(h, m, wp, lp);
                sync_smooth_scroll(h);
                return r;
            }
            WM_VSCROLL => {
                let code = (wp & 0xFFFF) as u32;
                let (hdr_bot, view_h, rh, _, max_pos) = smooth_details_bounds(h);
                let cur = SCROLL_Y.get();
                match code {
                    5 /* SB_THUMBTRACK */ | 4 /* SB_THUMBPOSITION */ => {
                        let mut si: SCROLLINFO = std::mem::zeroed();
                        si.cbSize = size_of::<SCROLLINFO>() as u32;
                        si.fMask = SIF_ALL;
                        let pos = if GetScrollInfo(h, SB_VERT as i32, &mut si) != 0 { si.nTrackPos as f32 } else { cur };
                        cancel_smooth_scroll(h);
                        let next = pos.clamp(0.0, max_pos);
                        SCROLL_Y.set(next);
                        update_vert_sb_pos(h, next.round() as i32);
                        invalidate_body(h);
                    }
                    0 /* SB_LINEUP */ | 1 /* SB_LINEDOWN */ | 2 /* SB_PAGEUP */ | 3 /* SB_PAGEDOWN */ => {
                        let dir: i8 = if code == 0 || code == 2 { -1 } else { 1 };
                        let step = if code == 0 || code == 1 { rh as f32 * 2.0 } else { (view_h - rh).max(rh) as f32 };
                        if max_pos > 0.0 {
                            SMOOTH.with_borrow_mut(|s| s.impulse(cur, max_pos, step, dir, None, std::time::Instant::now()));
                            start_smooth_pacer(h);
                        }
                    }
                    6 /* SB_TOP */ | 7 /* SB_BOTTOM */ => {
                        cancel_smooth_scroll(h);
                        let next = if code == 6 { 0.0 } else { max_pos };
                        SCROLL_Y.set(next);
                        update_vert_sb_pos(h, next.round() as i32);
                        invalidate_body(h);
                    }
                    _ => {}
                }
                let _ = hdr_bot;
                return 0;
            }
            WM_LBUTTONDOWN => {
                let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
                let (hdr_bot, _, _, count, _) = smooth_details_bounds(h);
                if y < hdr_bot {
                    return DefSubclassProc(h, m, wp, lp);
                }
                cancel_smooth_scroll(h);
                SetFocus(h);
                let i = smooth_row_at(h, y);
                let ctrl = (wp & 0x0008) != 0;
                let shift = (wp & 0x0004) != 0;
                PRESS_ROW.set(None);
                DRAG_ORIGIN.set(None);
                if i >= 0 {
                    let iu = i as usize;
                    if !ctrl && !shift && is_row_selected(h, iu) {
                        PRESS_ROW.set(Some(iu));
                        DRAG_ORIGIN.set(Some((x, y)));
                    } else {
                        apply_smooth_select(h, iu, ctrl, shift, count.max(0) as usize);
                        if !ctrl && !shift {
                            DRAG_ORIGIN.set(Some((x, y)));
                        }
                    }
                } else if !ctrl && !shift {
                    set_row_state(h, usize::MAX, LVIS_SELECTED | LVIS_FOCUSED, 0);
                }
                invalidate_body(h);
                return 0;
            }
            WM_LBUTTONUP => {
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                DRAG_ORIGIN.set(None);
                let pr = PRESS_ROW.take();
                let (hdr_bot, _, _, count, _) = smooth_details_bounds(h);
                if y < hdr_bot {
                    return DefSubclassProc(h, m, wp, lp);
                }
                let i = smooth_row_at(h, y);
                let ctrl = (wp & 0x0008) != 0;
                let shift = (wp & 0x0004) != 0;
                if let Some(row) = pr && i == row as isize && !ctrl && !shift {
                    apply_smooth_select(h, row, false, false, count.max(0) as usize);
                    invalidate_body(h);
                }
                if single_click() && !ctrl && !shift {
                    PostMessageW(GetParent(h), WM_UI, 27, i);
                }
                return 0;
            }
            WM_LBUTTONDBLCLK => {
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                DRAG_ORIGIN.set(None);
                PRESS_ROW.set(None);
                let hdr_bot = header_height(h);
                if y < hdr_bot {
                    return DefSubclassProc(h, m, wp, lp);
                }
                if !single_click() {
                    let i = smooth_row_at(h, y);
                    PostMessageW(GetParent(h), WM_UI, 27, i);
                }
                return 0;
            }
            WM_RBUTTONDOWN => {
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                let (hdr_bot, _, _, count, _) = smooth_details_bounds(h);
                if y < hdr_bot {
                    return DefSubclassProc(h, m, wp, lp);
                }
                cancel_smooth_scroll(h);
                SetFocus(h);
                let i = smooth_row_at(h, y);
                if i >= 0 {
                    let iu = i as usize;
                    if !is_row_selected(h, iu) {
                        apply_smooth_select(h, iu, false, false, count.max(0) as usize);
                    }
                } else {
                    set_row_state(h, usize::MAX, LVIS_SELECTED | LVIS_FOCUSED, 0);
                }
                invalidate_body(h);
                return 0;
            }
            WM_RBUTTONUP => {
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                if y < header_height(h) {
                    return DefSubclassProc(h, m, wp, lp);
                }
                PostMessageW(GetParent(h), WM_UI, 28, 0);
                return 0;
            }
            WM_MBUTTONDOWN => {
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                if y >= header_height(h) {
                    let i = smooth_row_at(h, y);
                    if i >= 0 {
                        PostMessageW(GetParent(h), WM_UI, 29, i);
                    }
                    return 0;
                }
            }
            WM_KEYDOWN => {
                cancel_smooth_scroll(h);
                let vk = wp as u32;
                if matches!(vk, 0x21 | 0x22 | 0x23 | 0x24 | 0x26 | 0x28) {
                    let (_, view_h, rh, count, _) = smooth_details_bounds(h);
                    if count > 0 {
                        let cur = SendMessageW(h, LVM_GETNEXTITEM, usize::MAX, LVNI_FOCUSED as isize);
                        let page = (view_h / rh).max(1) as isize;
                        let max_i = count as isize - 1;
                        let next = match vk {
                            0x26 => if cur < 0 { 0 } else { (cur - 1).max(0) },
                            0x28 => if cur < 0 { 0 } else { (cur + 1).min(max_i) },
                            0x21 => if cur < 0 { 0 } else { (cur - page).max(0) },
                            0x22 => if cur < 0 { 0 } else { (cur + page).min(max_i) },
                            0x24 => 0,
                            _ => max_i,
                        };
                        let shift = GetKeyState(0x10) < 0;
                        apply_smooth_select(h, next as usize, false, shift, count as usize);
                        ensure_row_visible_smooth(h, next);
                        invalidate_body(h);
                    }
                    return 0;
                }
            }
            WM_CHAR | WM_KEYUP => {
                let r = DefSubclassProc(h, m, wp, lp);
                let foc = SendMessageW(h, LVM_GETNEXTITEM, usize::MAX, LVNI_FOCUSED as isize);
                if foc >= 0 {
                    ensure_row_visible_smooth(h, foc);
                    invalidate_body(h);
                }
                return r;
            }
            _ => {}
        }
    }

    if m == WM_MOUSEWHEEL {
        let keys = (wp & 0xFFFF) as u16;
        let delta = ((wp >> 16) as i16) as i32;
        if keys & 0x0008 != 0 {
            if delta != 0 {
                PostMessageW(GetParent(h), WM_UI, 23, if delta > 0 { 1 } else { -1 });
            }
            return 0;
        }
        if cfg::get().smooth_scroll && delta != 0 {
            let view = ST.with(|c| c.try_borrow().map_or(ViewMode::Details, |s| s.view));
            let now_inst = std::time::Instant::now();
            let dir: i8 = if delta > 0 { -1 } else { 1 };
            let ticks = (delta.abs() as f32 / 120.0).max(0.25);
            if smooth_det {
                let (hdr_bot, _, rh, _, max_pos) = smooth_details_bounds(h);
                if max_pos > 0.0 {
                    let first_pos = SMOOTH.with_borrow_mut(|s| {
                        let was_active = s.active;
                        s.impulse(SCROLL_Y.get(), max_pos, rh as f32 * 3.0 * ticks, dir, None, now_inst);
                        if !was_active {
                            s.last_tick = Some(now_inst - std::time::Duration::from_millis(6));
                            Some(s.step(now_inst, max_pos))
                        } else {
                            None
                        }
                    });
                    if let Some(p) = first_pos {
                        SCROLL_Y.set(p);
                        update_vert_sb_pos_throttled(h, p.round() as i32, false);
                        let mut cr: RECT = std::mem::zeroed();
                        GetClientRect(h, &mut cr);
                        InvalidateRect(h, &rc(0, hdr_bot, cr.right, cr.bottom), 0);
                    }
                    start_smooth_pacer(h);
                }
            } else if view == ViewMode::List {
                let (cur_pos, max_pos) = scroll_bounds(h, SB_HORZ as i32);
                if max_pos > 0.0 {
                    SMOOTH.with_borrow_mut(|s| s.impulse(cur_pos, max_pos, sc(160) as f32 * ticks, dir, None, now_inst));
                    start_smooth_pacer(h);
                }
            } else {
                let (cur_pos, max_pos) = scroll_bounds(h, SB_VERT as i32);
                if max_pos > 0.0 {
                    SMOOTH.with_borrow_mut(|s| s.impulse(cur_pos, max_pos, sc(120) as f32 * ticks, dir, None, now_inst));
                    start_smooth_pacer(h);
                }
            }
            return 0;
        }
    } else if m == WM_SMOOTH_TICK {
        let view = ST.with(|c| c.try_borrow().map_or(ViewMode::Details, |s| s.view));
        let now_inst = std::time::Instant::now();
        if smooth_det {
            let (hdr_bot, _, _, _, max_pos) = smooth_details_bounds(h);
            let (new_pos, active) = SMOOTH.with_borrow_mut(|s| {
                let p = s.step(now_inst, max_pos);
                (p, s.active)
            });
            SCROLL_Y.set(new_pos);
            update_vert_sb_pos_throttled(h, new_pos.round() as i32, !active);
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(h, &mut cr);
            InvalidateRect(h, &rc(0, hdr_bot, cr.right, cr.bottom), 0);
            if !active {
                stop_smooth_pacer();
            }
        } else {
            let bar = if view == ViewMode::List { SB_HORZ as i32 } else { SB_VERT as i32 };
            let (_, max_pos) = scroll_bounds(h, bar);
            let (step_i, active) = SMOOTH.with_borrow_mut(|s| {
                let prev = s.pos;
                let next = s.step(now_inst, max_pos);
                let delta = next - prev + s.carry;
                let step = delta.trunc() as isize;
                s.carry = delta - step as f32;
                (step, s.active)
            });
            if step_i != 0 {
                if view == ViewMode::List {
                    SendMessageW(h, LVM_SCROLL, step_i as usize, 0);
                } else {
                    SendMessageW(h, LVM_SCROLL, 0, step_i);
                }
            }
            if !active {
                stop_smooth_pacer();
            }
        }
        SMOOTH_PENDING.store(false, Relaxed);
        return 0;
    } else if m == WM_DESTROY {
        stop_smooth_pacer();
        free_backbuf();
    } else if matches!(m, WM_VSCROLL | WM_HSCROLL | WM_LBUTTONDOWN | WM_KEYDOWN) {
        cancel_smooth_scroll(h);
    } else if m == WM_TIMER && wp == 12 {
        InvalidateRect(h, ptr::null(), 0);
        if FOLDER_ANIM_T0.get() == 0 {
            KillTimer(h, 12);
        }
        return 0;
    } else if m == WM_CONTEXTMENU {
        let hdr = SendMessageW(h, LVM_GETHEADER, 0, 0) as HWND;
        if wp as HWND == hdr {
            PostMessageW(GetParent(h), WM_UI, 26, 0);
            return 0;
        }
    } else if m == WM_MOUSEMOVE {
        let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
        if (wp & 0x0001) == 0 {
            DRAG_ORIGIN.set(None);
            PRESS_ROW.set(None);
        } else if smooth_det && let Some((ox, oy)) = DRAG_ORIGIN.get() {
            let (dx, dy) = (GetSystemMetrics(SM_CXDRAG).max(6), GetSystemMetrics(SM_CYDRAG).max(6));
            if (x - ox).abs() > dx || (y - oy).abs() > dy {
                DRAG_ORIGIN.set(None);
                PRESS_ROW.set(None);
                PostMessageW(GetParent(h), WM_UI, 30, 0);
            }
        }
        let i = hit_row(h, POINT { x, y });
        let old = ROWHOT.replace(i);
        if old != i {
            redraw_row(h, old);
            redraw_row(h, i);
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
        }
    } else if m == WM_MOUSELEAVE {
        redraw_row(h, ROWHOT.replace(-1));
    } else if matches!(m, WM_KILLFOCUS | 0x0215 /* WM_CAPTURECHANGED */ | 0x001F /* WM_CANCELMODE */) {
        DRAG_ORIGIN.set(None);
        PRESS_ROW.set(None);
        InvalidateRect(h, ptr::null(), 0);
    } else if m == WM_SETFOCUS {
        InvalidateRect(h, ptr::null(), 0);
    }
    if m == WM_NOTIFY {
        let hdr = SendMessageW(h, LVM_GETHEADER, 0, 0) as HWND;
        let nh = &*(lp as *const NMHDR);
        if nh.hwndFrom == hdr && nh.code == NM_RCLICK {
            PostMessageW(GetParent(h), WM_UI, 26, 0);
            return 1;
        }
        if nh.hwndFrom == hdr && nh.code == NM_CUSTOMDRAW {
            let nm = &*(lp as *const NMCUSTOMDRAW);
            return match nm.dwDrawStage {
                CDDS_PREPAINT => {
                    let b = CreateSolidBrush(pal().bg);
                    FillRect(nm.hdc, &nm.rc, b);
                    DeleteObject(b);
                    CDRF_NOTIFYITEMDRAW as isize
                }
                CDDS_ITEMPREPAINT => {
                    let (dc, r, i) = (nm.hdc, nm.rc, nm.dwItemSpec);
                    let b = CreateSolidBrush(pal().bg);
                    FillRect(dc, &r, b);
                    DeleteObject(b);
                    fill(dc, rc(r.right - 1, r.top + sc(8), r.right, r.bottom - sc(8)), pal().line, 0);
                    let mut buf = [0u16; 128];
                    let mut it: HDITEMW = std::mem::zeroed();
                    it.mask = HDI_TEXT;
                    it.pszText = buf.as_mut_ptr();
                    it.cchTextMax = 128;
                    SendMessageW(hdr, HDM_GETITEMW, i, &mut it as *mut _ as isize);
                    let col = ST.with(|c| {
                        c.try_borrow().ok().map(|s| if i == 0 { Col::Name } else { *s.cols.get(i - 1).unwrap_or(&Col::Name) })
                    }).unwrap_or(Col::from_id(i));
                    let sorted = SORT_COL.load(Relaxed) == col.id();
                    let arrow = if !sorted { "" } else if SORT_ASC.load(Relaxed) { "  \u{2191}" } else { "  \u{2193}" };
                    let f = font(13, if sorted { 600 } else { 400 }, active_face()) as HFONT;
                    let of = SelectObject(dc, f);
                    SetBkMode(dc, TRANSPARENT as i32);
                    let align = if col.right_aligned() { DT_RIGHT } else { DT_LEFT };
                    text(dc, &format!("{}{arrow}", wstr(buf.as_ptr())), rc(r.left + sc(10), r.top, r.right - sc(12), r.bottom), if sorted { pal().text } else { pal().dim }, align);
                    SelectObject(dc, of);
                    DeleteObject(f);
                    CDRF_SKIPDEFAULT as isize
                }
                _ => 0,
            };
        }
    }
    DefSubclassProc(h, m, wp, lp)
}

// ---------- layout and hit testing ----------

struct Layout { tabs: Vec<RECT>, close: Vec<RECT>, plus: RECT, back: RECT, fwd: RECT, up: RECT, reload: RECT, pill: RECT, search: RECT, view: RECT, settings: RECT, cmds: Vec<RECT> }

fn rc(l: i32, t: i32, r: i32, b: i32) -> RECT { RECT { left: l, top: t, right: r, bottom: b } }

fn layout(cw: i32, n: usize) -> Layout {
    let (ty0, ty1) = (sc(8), sc(36));
    let settings = rc(cw - sc(12) - sc(28), ty0, cw - sc(12), ty1);
    let max_tabs_right = settings.left - sc(38);
    let avail_w = (max_tabs_right - sc(12)).max(sc(90));
    let tw = ((avail_w / n.max(1) as i32) - sc(4)).clamp(sc(72), sc(220));
    let mut tabs: Vec<RECT> = Vec::with_capacity(n);
    let closing = CLOSING_TAB.get();
    let mut x = sc(12);
    for i in 0..n {
        let mut w = tw;
        if let Some((ci, t0)) = closing && ci == i {
            let t = (now().saturating_sub(t0) as f32 / 140.0).clamp(0.0, 1.0);
            w = ((tw as f32) * (1.0 - ease(t))).round() as i32;
        }
        tabs.push(rc(x, ty0, x + w, ty1));
        x += w + if w > 0 { sc(4) } else { 0 };
    }
    let close = tabs.iter().map(|t| rc(t.right - sc(26), (t.top + t.bottom) / 2 - sc(10), t.right - sc(6), (t.top + t.bottom) / 2 + sc(10))).collect();
    let px = tabs.last().map_or(sc(12), |t| t.right + sc(4));
    let plus = rc(px, ty0 + sc(2), px + sc(26), ty1 - sc(2));
    let (by0, by1, bs) = (sc(44), sc(80), sc(36));
    let btn = |i: i32| rc(sc(12) + i * (bs + sc(4)), by0, sc(12) + i * (bs + sc(4)) + bs, by1);
    let view = rc(cw - sc(12) - bs, by0, cw - sc(12), by1);
    let search = rc(view.left - sc(4) - bs, by0, view.left - sc(4), by1);
    let reload = btn(3);
    let cmds: Vec<RECT> = if cw >= sc(900) { (4..9).map(btn).collect() } else { vec![] };
    let pill = rc(cmds.last().unwrap_or(&reload).right + sc(8), by0, search.left - sc(8), by1);
    Layout { tabs, close, plus, back: btn(0), fwd: btn(1), up: btn(2), reload, pill, search, view, settings, cmds }
}

fn inside(r: &RECT, x: i32, y: i32) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }

fn hit(l: &Layout, x: i32, y: i32) -> i32 {
    if inside(&l.settings, x, y) { return SETTINGS_BTN; }
    for (i, c) in l.close.iter().enumerate() {
        if l.tabs[i].right - l.tabs[i].left >= sc(36) && inside(c, x, y) && l.tabs.len() > 1 {
            return CLOSE + i as i32;
        }
    }
    for (i, t) in l.tabs.iter().enumerate() { if inside(t, x, y) { return TAB + i as i32; } }
    for (k, r) in [(BACK, &l.back), (FWD, &l.fwd), (UP, &l.up), (RELOAD, &l.reload), (SEARCH, &l.search), (VIEW, &l.view), (PLUS, &l.plus)] {
        if inside(r, x, y) { return k; }
    }
    for (i, r) in l.cmds.iter().enumerate() { if inside(r, x, y) { return CMD + i as i32; } }
    NONE
}

/// Puts the address box inside the pill.
pub fn place_edit(chrome: HWND) {
    unsafe {
        let edit = ST.with(|c| c.try_borrow().map_or(ptr::null_mut(), |s| s.edit));
        if edit.is_null() { return; }
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(chrome, &mut r);
        let p = layout(r.right, 1).pill;
        let eh = sc(20);
        MoveWindow(edit, p.left + sc(40), (p.top + p.bottom - eh) / 2, (p.right - p.left - sc(40) - sc(16)).max(0), eh, 1);
        if GetFocus() != edit { ShowWindow(edit, SW_HIDE); }
    }
}

// ---------- painting ----------

/// GDI+ for anti-aliased rounded shapes (started once in main); fill() falls back to plain GDI without it.
pub fn gdiplus_start() {
    use windows_sys::Win32::Graphics::GdiPlus::{GdiplusStartup, GdiplusStartupInput};
    unsafe {
        let (mut tok, mut inp): (usize, GdiplusStartupInput) = (0, std::mem::zeroed());
        inp.GdiplusVersion = 1;
        GdiplusStartup(&mut tok, &inp, ptr::null_mut());
    }
}

/// Fills `r` (right / bottom exclusive) in `c`; `rad` > 0 rounds the corners (rad = corner diameter), anti-aliased.
pub(crate) unsafe fn fill(dc: HDC, r: RECT, c: u32, rad: i32) {
    let rad = if winrust_common::style::style().square() { 0 } else { rad };
    use windows_sys::Win32::Graphics::GdiPlus::*;
    let (wd, ht) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    if wd <= 0.0 || ht <= 0.0 { return; }
    let mut g: *mut GpGraphics = ptr::null_mut();
    if rad <= 0 || GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
        let b = CreateSolidBrush(c);
        if rad <= 0 {
            FillRect(dc, &r, b);
        } else {
            let (ob, op) = (SelectObject(dc, b), SelectObject(dc, GetStockObject(NULL_PEN)));
            RoundRect(dc, r.left, r.top, r.right + 1, r.bottom + 1, rad, rad);
            SelectObject(dc, ob);
            SelectObject(dc, op);
        }
        DeleteObject(b);
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    let (x, y, d) = (r.left as f32, r.top as f32, (rad as f32).min(wd).min(ht));
    let mut path: *mut GpPath = ptr::null_mut();
    GdipCreatePath(FillModeAlternate, &mut path);
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + wd - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + wd - d, y + ht - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + ht - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
    let mut br: *mut GpSolidFill = ptr::null_mut();
    GdipCreateSolidFill(0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255), &mut br);
    GdipFillPath(g, br as *mut GpBrush, path);
    GdipDeleteBrush(br as *mut GpBrush);
    GdipDeletePath(path);
    GdipDeleteGraphics(g);
}

/// Draws single-line text; when `Inter` is active and any glyph is missing in Inter, dynamically renders missing runs
/// using the classic system font (`winrust_common::style::sans_face()`).
pub(crate) unsafe fn text(dc: HDC, s: &str, mut r: RECT, c: u32, flags: u32) {
    SetTextColor(dc, c);
    let dt = flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
    if s.is_empty() || !cfg::use_inter() || !INTER_LOADED.load(Relaxed) || s.chars().all(|ch| (ch as u32) <= 0x024F) {
        let mut stack = [0u16; 128];
        let mut n = 0usize;
        for u in s.encode_utf16() {
            if n < stack.len() {
                stack[n] = u;
                n += 1;
            } else {
                n = usize::MAX;
                break;
            }
        }
        if n != usize::MAX {
            DrawTextW(dc, stack.as_ptr(), n as i32, &mut r, dt);
        } else {
            DrawTextW(dc, w(s).as_ptr(), -1, &mut r, dt);
        }
        return;
    }
    let mut face_buf = [0u16; 64];
    let flen = GetTextFaceW(dc, 64, face_buf.as_mut_ptr()).max(0) as usize;
    if !String::from_utf16_lossy(&face_buf[..flen]).eq_ignore_ascii_case("Inter") {
        DrawTextW(dc, w(s).as_ptr(), -1, &mut r, dt);
        return;
    }
    let u16s: Vec<u16> = s.encode_utf16().collect();
    let mut glyphs = vec![0u16; u16s.len()];
    let got = GetGlyphIndicesW(dc, u16s.as_ptr(), u16s.len() as i32, glyphs.as_mut_ptr(), 1); // GGI_MARK_NONEXISTING_GLYPHS
    if got == u32::MAX || !glyphs.iter().any(|&g| g == 0xFFFF) {
        DrawTextW(dc, w(s).as_ptr(), -1, &mut r, flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        return;
    }

    let h_inter = GetCurrentObject(dc, OBJ_FONT as u32) as HFONT;
    let mut lf: LOGFONTW = std::mem::zeroed();
    if GetObjectW(h_inter as _, size_of::<LOGFONTW>() as i32, &mut lf as *mut _ as _) == 0 {
        DrawTextW(dc, w(s).as_ptr(), -1, &mut r, flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        return;
    }
    let fb_name = w(winrust_common::style::sans_face());
    let copy_n = fb_name.len().min(lf.lfFaceName.len());
    lf.lfFaceName.fill(0);
    lf.lfFaceName[..copy_n].copy_from_slice(&fb_name[..copy_n]);
    let h_fb = CreateFontIndirectW(&lf);
    if h_fb.is_null() {
        DrawTextW(dc, w(s).as_ptr(), -1, &mut r, flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        return;
    }

    let avail = (r.right - r.left).max(0);
    if avail == 0 {
        DeleteObject(h_fb as _);
        return;
    }

    let measure_slice = |chars: &[u16], fb_flags: &[bool]| -> i32 {
        let mut total = 0i32;
        let mut idx = 0;
        while idx < chars.len() {
            let use_fb = fb_flags[idx];
            let start = idx;
            while idx < chars.len() && fb_flags[idx] == use_fb {
                idx += 1;
            }
            SelectObject(dc, if use_fb { h_fb } else { h_inter } as _);
            let mut sz: SIZE = std::mem::zeroed();
            GetTextExtentPoint32W(dc, chars[start..idx].as_ptr(), (idx - start) as i32, &mut sz);
            total += sz.cx;
        }
        total
    };

    // Per-UTF-16-unit fallback flag, keeping surrogate pairs together
    let mut is_fb = vec![false; u16s.len()];
    let mut k = 0;
    while k < u16s.len() {
        if (0xD800..=0xDBFF).contains(&u16s[k]) && k + 1 < u16s.len() {
            let fb = glyphs[k] == 0xFFFF || glyphs[k + 1] == 0xFFFF;
            is_fb[k] = fb;
            is_fb[k + 1] = fb;
            k += 2;
        } else {
            is_fb[k] = glyphs[k] == 0xFFFF;
            k += 1;
        }
    }

    let mut draw_u16 = u16s;
    let mut draw_fb = is_fb;
    let mut total_w = measure_slice(&draw_u16, &draw_fb);
    if total_w > avail && flags & DT_END_ELLIPSIS != 0 {
        let ell = [0x2026u16];
        let mut ell_sz: SIZE = std::mem::zeroed();
        SelectObject(dc, h_inter as _);
        GetTextExtentPoint32W(dc, ell.as_ptr(), 1, &mut ell_sz);
        while !draw_u16.is_empty() && measure_slice(&draw_u16, &draw_fb) + ell_sz.cx > avail {
            let pop = draw_u16.pop().unwrap_or(0);
            draw_fb.pop();
            if (0xDC00..=0xDFFF).contains(&pop) && draw_u16.last().is_some_and(|&h| (0xD800..=0xDBFF).contains(&h)) {
                draw_u16.pop();
                draw_fb.pop();
            }
        }
        draw_u16.push(0x2026);
        draw_fb.push(false);
        total_w = measure_slice(&draw_u16, &draw_fb);
    }

    SelectObject(dc, h_inter as _);
    let mut tm: TEXTMETRICW = std::mem::zeroed();
    GetTextMetricsW(dc, &mut tm);
    let y = r.top + ((r.bottom - r.top) - tm.tmHeight) / 2;
    let mut x = if flags & DT_CENTER != 0 {
        r.left + (avail - total_w).max(0) / 2
    } else if flags & DT_RIGHT != 0 {
        (r.right - total_w).max(r.left)
    } else {
        r.left
    };

    let mut idx = 0;
    while idx < draw_u16.len() {
        let use_fb = draw_fb[idx];
        let start = idx;
        while idx < draw_u16.len() && draw_fb[idx] == use_fb {
            idx += 1;
        }
        SelectObject(dc, if use_fb { h_fb } else { h_inter } as _);
        let seg = &draw_u16[start..idx];
        let mut sz: SIZE = std::mem::zeroed();
        GetTextExtentPoint32W(dc, seg.as_ptr(), seg.len() as i32, &mut sz);
        ExtTextOutW(dc, x, y, ETO_CLIPPED, &r, seg.as_ptr(), seg.len() as u32, ptr::null());
        x += sz.cx;
    }

    SelectObject(dc, h_inter as _);
    DeleteObject(h_fb as _);
}

/// A rounded highlight that eases in on hover and flashes in the accent colour on click; `base` is what it sits on.
unsafe fn glow(dc: HDC, key: i32, r: RECT, base: u32, to: u32, rad: i32, on: bool) {
    let (t, p) = (hv(key, on), press_t(key));
    if t > 0.01 || p > 0.0 { fill(dc, r, mix(mix(base, to, t), pal().accent, 0.45 * p), rad); }
}

unsafe fn paint_chrome(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(hwnd, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut cr);
    let snap = ST.with(|c| c.try_borrow().ok().map(|s| (s.tabs.iter().map(label).collect::<Vec<_>>(), s.active, s.hist.pos > 0, s.hist.pos + 1 < s.hist.v.len(), s.view, s.edit, s.dir.clone())));
    let Some((labels, active, can_back, can_fwd, view, edit, dir)) = snap else { EndPaint(hwnd, &ps); return };
    BUSY.set(false);
    let (dc, bmp) = (CreateCompatibleDC(wdc), CreateCompatibleBitmap(wdc, cr.right, cr.bottom));
    let old = SelectObject(dc, bmp);
    let bg = CreateSolidBrush(pal().bg);
    FillRect(dc, &cr, bg);
    DeleteObject(bg);
    winrust_common::style::backdrop(dc, cr, sc(100) as f32 / 100.0);
    SetBkMode(dc, TRANSPARENT as i32);
    let l = layout(cr.right, labels.len());
    let hot = HOT.get();
    let enhanced = cfg::get().enhanced_hover;
    let (f_txt, f_glyph, f_small) = (font(13, 400, active_face()) as HFONT, font(16, 400, winrust_common::style::icon_face()) as HFONT, font(12, 400, winrust_common::style::icon_face()) as HFONT);
    let of = SelectObject(dc, f_txt);

    // check tab-close animation progress
    let mut finish_close: Option<usize> = None;
    if let Some((ci, t0)) = CLOSING_TAB.get() {
        let elapsed = now().saturating_sub(t0);
        if elapsed >= 140 || ci >= labels.len() || labels.len() < 2 {
            CLOSING_TAB.set(None);
            finish_close = (ci < labels.len() && labels.len() >= 2).then_some(ci);
        } else {
            BUSY.set(true);
        }
    }

    // tabs
    for (i, t) in l.tabs.iter().enumerate() {
        if t.right - t.left < sc(8) { continue; }
        let on = i == active;
        let (th, ta) = (hv(TAB + i as i32, hot == TAB + i as i32 || hot == CLOSE + i as i32), hv(1000 + i as i32, on));
        let p = press_t(TAB + i as i32);
        let tfill = mix(mix(mix(pal().bg, pal().hover, th), pal().active, ta), pal().accent, 0.35 * p);
        if enhanced && on {
            fill(dc, *t, mix(pal().line, pal().accent, 0.5), sc(8));
            fill(dc, rc(t.left + 1, t.top + 1, t.right - 1, t.bottom - 1), tfill, sc(7));
        } else {
            fill(dc, *t, tfill, sc(8));
        }
        if ta > 0.01 && t.right - t.left >= sc(32) {
            fill(dc, rc(t.left + (t.right - t.left) / 2 - sc(12), t.bottom - sc(3), t.left + (t.right - t.left) / 2 + sc(12), t.bottom), mix(pal().active, pal().accent, ta), sc(3));
        }
        SelectObject(dc, f_txt);
        text(dc, &labels[i], rc(t.left + sc(14), t.top, t.right - sc(if labels.len() > 1 { 30 } else { 10 }), t.bottom), mix(pal().dim, pal().text, ta.max(th)), DT_LEFT);
        if labels.len() > 1 && t.right - t.left >= sc(44) && (on || th > 0.05) {
            let c = l.close[i];
            glow(dc, CLOSE + i as i32, c, mix(pal().bg, pal().active, ta), pal().hover, sc(6), hot == CLOSE + i as i32);
            SelectObject(dc, f_small);
            text(dc, "\u{E711}", c, mix(pal().dim, pal().text, if hot == CLOSE + i as i32 { 1.0 } else { 0.4 }), DT_CENTER);
        }
    }
    glow(dc, PLUS, l.plus, pal().bg, pal().hover, sc(6), hot == PLUS);
    SelectObject(dc, f_small);
    text(dc, "\u{E710}", l.plus, pal().dim, DT_CENTER);

    // Top-right settings gear button
    glow(dc, SETTINGS_BTN, l.settings, pal().bg, pal().hover, sc(8), hot == SETTINGS_BTN);
    SelectObject(dc, f_glyph);
    text(dc, "\u{E713}", l.settings, if hot == SETTINGS_BTN { pal().text } else { pal().dim }, DT_CENTER);

    // toolbar buttons
    SelectObject(dc, f_glyph);
    let view_glyph = match view {
        ViewMode::Details | ViewMode::List => "\u{E8FD}",
        _ => "\u{E80A}",
    };
    for (k, r, g, enabled) in [
        (BACK, l.back, "\u{E72B}", can_back),
        (FWD, l.fwd, "\u{E72A}", can_fwd),
        (UP, l.up, "\u{E74A}", true),
        (RELOAD, l.reload, "\u{E72C}", true),
        (SEARCH, l.search, "\u{E721}", true),
        (VIEW, l.view, view_glyph, true),
    ] {
        if enabled { glow(dc, k, r, pal().bg, pal().hover, sc(8), hot == k); }
        text(dc, g, r, if enabled { pal().text } else { off() }, DT_CENTER);
    }

    for (i, r) in l.cmds.iter().enumerate() {
        glow(dc, CMD + i as i32, *r, pal().bg, pal().hover, sc(8), hot == CMD + i as i32);
        text(dc, CMD_GLYPHS[i], *r, pal().text, DT_CENTER);
    }

    // address pill: accent outline while it is being edited
    let focused = !edit.is_null() && GetFocus() == edit;
    let f = hv(2000, focused);
    fill(dc, l.pill, mix(pal().line, pal().accent, f), sc(18));
    fill(dc, rc(l.pill.left + 1, l.pill.top + 1, l.pill.right - 1, l.pill.bottom - 1), pill(), sc(17));
    SelectObject(dc, f_glyph);
    let searching = SEARCHING.with_borrow(|s| s.clone());
    text(dc, if searching.is_some() { "\u{E721}" } else { "\u{E838}" }, rc(l.pill.left + sc(10), l.pill.top, l.pill.left + sc(38), l.pill.bottom), mix(pal().dim, pal().accent, f), DT_CENTER);
    let mut crumbs = vec![];
    if !focused {
        let (x0, x1) = (l.pill.left + sc(40), l.pill.right - sc(12));
        let (t, b) = (l.pill.top + sc(5), l.pill.bottom - sc(5));
        if let Some(q) = &searching {
            SelectObject(dc, f_txt);
            let res = tf!("Результаты для «{}»", "Results for \u{201C}{}\u{201D}", ja: "「{}」の検索結果", pt: "Resultados para \u{201C}{}\u{201D}", zh: "“{}”的搜索结果", es: "Resultados para \u{201C}{}\u{201D}", q);
            text(dc, &res, rc(x0 + sc(6), l.pill.top, x1, l.pill.bottom), pal().accent, DT_LEFT);
        } else {
            let parts = crumbs_of(&dir);
            let width = |s: &str| { let mut r = rc(0, 0, 0, 0); DrawTextW(dc, w(s).as_ptr(), -1, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX); r.right + sc(16) };
            let chev = sc(18);
            SelectObject(dc, f_txt);
            let ws: Vec<i32> = parts.iter().map(|p| width(&p.0)).collect();
            let mut first = 0;
            while first + 1 < parts.len() && ws[first..].iter().sum::<i32>() + chev * (parts.len() - first) as i32 + width("\u{2026}") > x1 - x0 { first += 1; }
            let mut shown: Vec<(String, PathBuf, i32)> = vec![];
            if first > 0 { shown.push(("\u{2026}".into(), parts[first - 1].1.clone(), width("\u{2026}"))); }
            shown.extend(parts[first..].iter().zip(&ws[first..]).map(|(p, &wd)| (p.0.clone(), p.1.clone(), wd)));
            let mut x = x0;
            let last = shown.len().saturating_sub(1);
            for (i, (label, path, wd)) in shown.into_iter().enumerate() {
                let r = rc(x, t, (x + wd).min(x1), b);
                glow(dc, CRUMB + i as i32, r, pill(), pal().hover, sc(8), hot == CRUMB + i as i32);
                SelectObject(dc, f_txt);
                text(dc, &label, r, if i == last { pal().text } else { mix(pal().dim, pal().text, if hot == CRUMB + i as i32 { 1.0 } else { 0.35 }) }, DT_CENTER);
                crumbs.push((r, path));
                x = r.right;
                if i < last {
                    SelectObject(dc, f_small);
                    text(dc, "\u{E76C}", rc(x, t, x + chev, b), mix(pal().dim, pill(), 0.3), DT_CENTER);
                    x += chev;
                }
            }
        }
    }
    CRUMBS.set(crumbs);

    fill(dc, rc(0, cr.bottom - 1, cr.right, cr.bottom), pal().line, 0);
    BitBlt(wdc, 0, 0, cr.right, cr.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, of);
    for f in [f_txt, f_glyph, f_small] { DeleteObject(f); }
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    if BUSY.get() { SetTimer(hwnd, 4, 16, None); } else { KillTimer(hwnd, 4); }
    EndPaint(hwnd, &ps);
    if let Some(ci) = finish_close {
        PostMessageW(GetParent(hwnd), WM_UI, 25, ci as isize);
    }
}

/// Item / selection counts, view mode, and sort order along the bottom edge.
pub unsafe fn paint_status(h: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(h, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    let strip = rc(0, cr.bottom - sc(STATUS_H), cr.right, cr.bottom);
    let bg = CreateSolidBrush(pal().bg);
    FillRect(dc, &strip, bg);
    DeleteObject(bg);
    winrust_common::style::backdrop(dc, strip, sc(100) as f32 / 100.0);
    fill(dc, rc(0, strip.top, cr.right, strip.top + 1), pal().line, 0);
    let snap = ST.with(|c| {
        c.try_borrow().ok().map(|s| {
            let (mut n, mut bytes, mut i) = (0usize, 0u64, -1isize);
            loop {
                i = SendMessageW(s.list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
                let Some(r) = usize::try_from(i).ok().and_then(|i| s.rows.get(i)) else { break };
                if r.hdr { continue; }
                n += 1;
                if !r.dir { bytes += r.size; }
            }
            (s.rows.iter().filter(|r| !r.hdr).count(), n, bytes, s.view)
        })
    });
    if let Some((n, sel, bytes, view)) = snap {
        let selected = |s: usize| tf!("выбрано: {}", "{} selected", ja: "{} 個選択", pt: "{} selecionado(s)", zh: "已选择 {} 项", es: "{} seleccionado(s)", s);
        let left = match (sel, bytes) {
            (0, _) => items_text(n),
            (s, 0) => format!("{}  \u{00B7}  {}", items_text(n), selected(s)),
            (s, b) => format!("{}  \u{00B7}  {}  \u{00B7}  {}", items_text(n), selected(s), size_text(b)),
        };
        let left = crate::jobs::status_text().unwrap_or(left);
        let by = Col::from_id(SORT_COL.load(Relaxed)).title();
        let sort_txt = format!("{by} {}", if SORT_ASC.load(Relaxed) { "\u{2191}" } else { "\u{2193}" });
        let right = if view == ViewMode::Details {
            sort_txt
        } else {
            format!("{}  \u{00B7}  {sort_txt}", view.label())
        };
        let f = font(12, 400, active_face()) as HFONT;
        let of = SelectObject(dc, f);
        SetBkMode(dc, TRANSPARENT as i32);
        text(dc, &left, rc(strip.left + sc(14), strip.top, strip.right / 2, strip.bottom), pal().dim, DT_LEFT);
        text(dc, &right, rc(strip.right / 2, strip.top, strip.right - sc(14), strip.bottom), pal().dim, DT_RIGHT);
        SelectObject(dc, of);
        DeleteObject(f);
    }
    EndPaint(h, &ps);
}

pub unsafe fn status_dirty(h: HWND) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    let strip = rc(0, cr.bottom - sc(STATUS_H), cr.right, cr.bottom);
    InvalidateRect(h, &strip, 0);
}

// ---------- chrome window ----------

pub unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
    let layout_now = || {
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(h, &mut r);
        layout(r.right, ST.with(|c| c.try_borrow().map_or(1, |s| s.tabs.len())))
    };
    match m {
        WM_PAINT => paint_chrome(h),
        WM_ERASEBKGND => return 1,
        WM_SIZE => { place_edit(h); InvalidateRect(h, ptr::null(), 0); }
        WM_TIMER if wp == 4 => { InvalidateRect(h, ptr::null(), 0); }
        WM_MOUSEMOVE => {
            let k = match hit(&layout_now(), x, y) { NONE => crumb_at(x, y).map_or(NONE, |i| CRUMB + i as i32), k => k };
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            if HOT.replace(k) != k { InvalidateRect(h, ptr::null(), 0); }
        }
        WM_MOUSELEAVE => {
            HOT.set(NONE);
            InvalidateRect(h, ptr::null(), 0);
        }
        WM_LBUTTONDOWN | WM_MBUTTONDOWN => {
            let l = layout_now();
            let k = hit(&l, x, y);
            if k == NONE {
                if let Some(i) = crumb_at(x, y) {
                    PRESS.set((CRUMB + i as i32, now()));
                    PostMessageW(GetParent(h), WM_UI, 21, i as isize);
                } else if inside(&l.pill, x, y) {
                    let edit = ST.with(|c| c.try_borrow().map_or(ptr::null_mut(), |s| s.edit));
                    SetFocus(edit);
                    SendMessageW(edit, EM_SETSEL, 0, -1);
                }
                InvalidateRect(h, ptr::null(), 0);
                return 0;
            }
            PRESS.set((k, now()));
            InvalidateRect(h, ptr::null(), 0);
            let (act, idx) = match k {
                k if (CMD..CMD + 5).contains(&k) => (k as usize - CMD as usize + 10, 0),
                BACK => (4, 0),
                FWD => (5, 0),
                UP => (6, 0),
                RELOAD => (7, 0),
                SEARCH => (9, 0),
                VIEW => (8, 0),
                PLUS => (3, 0),
                SETTINGS_BTN => (24, 0),
                k if k >= CLOSE => (2, (k - CLOSE) as isize),
                k => (if m == WM_MBUTTONDOWN { 2 } else { 1 }, (k - TAB) as isize),
            };
            PostMessageW(GetParent(h), WM_UI, act, idx);
        }
        WM_COMMAND if (wp >> 16) == 0x0100 || (wp >> 16) == 0x0200 => {
            ShowWindow(lp as HWND, if (wp >> 16) == 0x0100 { SW_SHOW } else { SW_HIDE });
            InvalidateRect(h, ptr::null(), 0);
        }
        WM_CTLCOLOREDIT => {
            let dc = wp as HDC;
            SetTextColor(dc, pal().text);
            SetBkColor(dc, pill());
            if BRUSH.get() == 0 { BRUSH.set(CreateSolidBrush(pill()) as isize); }
            return BRUSH.get();
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

// ---------- navigation pane (left): quick access folders and the drives, like Explorer's ----------

pub const NAV_W: i32 = 232;
const NAV_ROW: i32 = 34;
const NAV_HEAD: i32 = 32;

struct NavItem { title: String, path: PathBuf, glyph: &'static str, cap: Option<(u64, u64)>, icon_idx: i32 }

const NAV_DRIVE: i32 = 52;

fn nav_h(it: &NavItem) -> i32 {
    sc(if it.path.as_os_str().is_empty() { NAV_HEAD } else if it.cap.is_some() { NAV_DRIVE } else { NAV_ROW })
}

thread_local! {
    static NAV: RefCell<Vec<NavItem>> = const { RefCell::new(Vec::new()) };
    static NAVWND: Cell<isize> = const { Cell::new(0) };
    static NAVHOT: Cell<i32> = const { Cell::new(-1) };
    static NAV_SCROLL: Cell<i32> = const { Cell::new(0) };
    static NAV_SMOOTH: RefCell<SmoothScroll> = RefCell::new(SmoothScroll::default());
    static SYS_SMALL_IL: Cell<isize> = const { Cell::new(0) };
}

unsafe fn sys_small_il() -> isize {
    let cur = SYS_SMALL_IL.get();
    if cur != 0 {
        return cur;
    }
    let mut fi: SHFILEINFOW = std::mem::zeroed();
    let h = SHGetFileInfoW(w("C:\\").as_ptr(), 0x10, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_SMALLICON | SHGFI_USEFILEATTRIBUTES) as isize;
    if h != 0 {
        SYS_SMALL_IL.set(h);
    }
    h
}

/// Updates the resolved shell icon index for a pinned folder in the sidebar and repaints if changed.
pub fn set_nav_icon(path: &Path, icon_idx: i32) {
    let key = norm_pin_key(path);
    let changed = NAV.with_borrow_mut(|v| {
        let mut hit = false;
        for it in v.iter_mut() {
            if !it.path.as_os_str().is_empty() && norm_pin_key(&it.path) == key && it.icon_idx != icon_idx {
                it.icon_idx = icon_idx;
                hit = true;
            }
        }
        hit
    });
    if changed {
        nav_dirty();
    }
}

/// Folders the user pinned to Quick access: `%APPDATA%\WinRust\rust-explorer-pins.txt`, one path per line.
fn pins_file() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::FOLDERID_RoamingAppData;
    crate::sh::known_dir(&FOLDERID_RoamingAppData)
        .or_else(|| env::var_os("APPDATA").map(PathBuf::from))
        .map(|a| a.join("WinRust").join("rust-explorer-pins.txt"))
}

pub fn pins() -> Vec<PathBuf> {
    pins_file()
        .and_then(|f| fs::read_to_string(f).ok())
        .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).collect())
        .unwrap_or_default()
}

fn save_pins(v: &[PathBuf]) {
    if let Some(f) = pins_file() {
        if let Some(d) = f.parent() {
            let _ = fs::create_dir_all(d);
        }
        let _ = fs::write(f, v.iter().map(|x| x.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n"));
    }
}

fn norm_pin_key(p: &Path) -> String {
    let s = p.to_string_lossy().to_lowercase();
    let trimmed = s.trim_end_matches(['\\', '/']);
    if trimmed.ends_with(':') { format!("{trimmed}\\") } else { trimmed.to_string() }
}

/// Deduplicates `incoming` pins against `existing` pins and built-in sidebar entries. Returns `(merged, added)`.
pub fn merge_pins(existing: &[PathBuf], incoming: &[PathBuf], builtin: &[PathBuf]) -> (Vec<PathBuf>, usize) {
    let mut seen: std::collections::HashSet<String> = builtin.iter().map(|p| norm_pin_key(p)).collect();
    let mut out = Vec::with_capacity(existing.len() + incoming.len());
    for p in existing {
        let k = norm_pin_key(p);
        if seen.insert(k) {
            out.push(p.clone());
        }
    }
    let mut added = 0usize;
    for p in incoming {
        let k = norm_pin_key(p);
        if seen.insert(k) {
            out.push(p.clone());
            added += 1;
        }
    }
    (out, added)
}

/// Imports pinned folders from Windows Explorer Quick Access into `rust-explorer` without duplicates.
pub fn import_windows_pins() -> usize {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos};
    let incoming = crate::sh::windows_quick_access_pins();
    if incoming.is_empty() {
        return 0;
    }
    let mut builtin: Vec<PathBuf> = [&FOLDERID_Desktop, &FOLDERID_Downloads, &FOLDERID_Documents, &FOLDERID_Pictures, &FOLDERID_Music, &FOLDERID_Videos]
        .iter()
        .filter_map(|id| crate::sh::known_dir(id))
        .collect();
    if let Some(home) = env::var_os("USERPROFILE") {
        builtin.push(PathBuf::from(home));
    }
    let existing = pins();
    let (merged, added) = merge_pins(&existing, &incoming, &builtin);
    if added > 0 {
        save_pins(&merged);
        nav_refresh();
    }
    added
}

/// Pins `p` (or unpins it when already pinned) and rebuilds the left pane.
pub fn toggle_pin(p: &Path) {
    let mut v = pins();
    let k = norm_pin_key(p);
    if let Some(i) = v.iter().position(|x| norm_pin_key(x) == k) {
        v.remove(i);
    } else {
        v.push(p.to_path_buf());
    }
    save_pins(&v);
    let h = NAVWND.get() as HWND;
    if !h.is_null() { nav_init(h); nav_dirty(); }
}

/// Reads the drives again: one was plugged in or removed (#186).
pub fn nav_refresh() {
    let h = NAVWND.get() as HWND;
    if !h.is_null() { nav_init(h); nav_dirty(); }
}

pub fn nav_window() -> isize { NAVWND.get() }

/// The pane's item at height `y` and the folder it opens (for a drop onto it).
pub fn nav_at(y: i32) -> Option<(usize, PathBuf)> { nav_hit(y).and_then(|i| nav_path(i).map(|p| (i, p))) }

/// Lights the item a drag is over (-1: none).
pub fn nav_hot(i: i32) {
    if NAVHOT.replace(i) != i { nav_dirty(); }
}

pub fn nav_init(h: HWND) {
    NAVWND.set(h as isize);
    let home = PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default());
    let head = |lbl: &str| NavItem { title: lbl.into(), path: PathBuf::new(), glyph: "", cap: None, icon_idx: -1 };
    let mut v = vec![
        head(t!("Быстрый доступ", "Quick access", ja: "クイック アクセス", pt: "Acesso rápido", zh: "快速访问", es: "Acceso rápido")),
        NavItem { title: t!("Главная", "Home", ja: "ホーム", pt: "Início", zh: "主页", es: "Inicio").into(), path: home.clone(), glyph: "\u{E80F}", cap: None, icon_idx: -1 },
    ];
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos};
    let known = [
        (t!("Рабочий стол", "Desktop", ja: "デスクトップ", pt: "Área de Trabalho", zh: "桌面", es: "Escritorio"), &FOLDERID_Desktop, "\u{E7F4}"),
        (t!("Загрузки", "Downloads", ja: "ダウンロード", pt: "Downloads", zh: "下载", es: "Descargas"), &FOLDERID_Downloads, "\u{E896}"),
        (t!("Документы", "Documents", ja: "ドキュメント", pt: "Documentos", zh: "文档", es: "Documentos"), &FOLDERID_Documents, "\u{E8A5}"),
        (t!("Изображения", "Pictures", ja: "ピクチャ", pt: "Imagens", zh: "图片", es: "Imágenes"), &FOLDERID_Pictures, "\u{E91B}"),
        (t!("Музыка", "Music", ja: "ミュージック", pt: "Música", zh: "音乐", es: "Música"), &FOLDERID_Music, "\u{E8D6}"),
        (t!("Видео", "Videos", ja: "ビデオ", pt: "Vídeos", zh: "视频", es: "Vídeos"), &FOLDERID_Videos, "\u{E714}"),
    ];
    for (lbl, id, g) in known {
        let Some(p) = crate::sh::known_dir(id).filter(|p| p.is_dir()) else { continue };
        v.push(NavItem { title: lbl.into(), path: p, glyph: g, cap: None, icon_idx: -1 });
    }
    let cur_cfg = cfg::get();
    for p in pins() {
        if p.is_dir() {
            let icon_idx = if cur_cfg.pinned_folder_icons { crate::icon_of(&p, true) } else { -1 };
            if cur_cfg.pinned_folder_icons && cur_cfg.custom_icons {
                crate::queue_nav_icon(p.clone());
            }
            v.push(NavItem { title: p.file_name().map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned()), path: p, glyph: "\u{E718}", cap: None, icon_idx });
        }
    }
    v.push(head(t!("Этот компьютер", "This PC", ja: "PC", pt: "Este Computador", zh: "此电脑", es: "Este equipo")));
    unsafe {
        use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
        let mask = GetLogicalDrives();
        for i in 0..26u32 {
            if mask & (1 << i) == 0 { continue; }
            let letter = (b'A' + i as u8) as char;
            let root = format!("{letter}:\\");
            let ty = GetDriveTypeW(w(&root).as_ptr());
            if ty == 4 {
                v.push(NavItem { title: tf!("Сетевой диск ({}:)", "Network Drive ({}:)", ja: "ネットワーク ドライブ ({}:)", pt: "Unidade de rede ({}:)", zh: "网络驱动器（{}:）", es: "Unidad de red ({}:)", letter), path: PathBuf::from(root), glyph: "\u{E8CE}", cap: None, icon_idx: -1 });
                continue;
            }
            if !matches!(ty, 2 | 3) { continue; }
            let mut label = [0u16; 64];
            let ok = GetVolumeInformationW(w(&root).as_ptr(), label.as_mut_ptr(), 64, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), 0);
            let name = if ok != 0 { wstr(label.as_ptr()) } else { String::new() };
            let (mut free, mut total) = (0u64, 0u64);
            let cap = (GetDiskFreeSpaceExW(w(&root).as_ptr(), &mut free, &mut total, ptr::null_mut()) != 0 && total > 0).then_some((free, total));
            let base = if name.is_empty() { t!("Локальный диск", "Local Disk", ja: "ローカル ディスク", pt: "Disco local", zh: "本地磁盘", es: "Disco local") } else { &name };
            v.push(NavItem { title: format!("{base} ({letter}:)"), path: PathBuf::from(root), glyph: "\u{EDA2}", cap, icon_idx: -1 });
        }
    }
    if !crate::sh::portable_devices().is_empty() {
        v.push(NavItem { title: crate::sh::PORTABLE.into(), path: PathBuf::from(crate::sh::PORTABLE), glyph: "\u{E8EA}", cap: None, icon_idx: -1 });
    }
    NAV.with_borrow_mut(|n| *n = v);
    clamp_nav_scroll(h);
}

pub fn nav_wnd() -> HWND { NAVWND.get() as HWND }

pub fn nav_path(i: usize) -> Option<PathBuf> {
    NAV.with_borrow(|n| n.get(i).map(|x| x.path.clone()).filter(|p| !p.as_os_str().is_empty()))
}

pub fn nav_dirty() {
    let h = NAVWND.get() as HWND;
    if !h.is_null() { unsafe { InvalidateRect(h, ptr::null(), 0) }; }
}

/// Chrome on top, the pane on the left (hidden when the window is narrow), the list takes the rest.
pub unsafe fn layout_children(cw: i32, ch: i32) {
    let (chrome, list) = ST.with(|c| c.try_borrow().map_or((ptr::null_mut(), ptr::null_mut()), |s| (s.tab, s.list)));
    let nav = NAVWND.get() as HWND;
    let (top, status) = (sc(CHROME_H), sc(STATUS_H));
    let nw = if cw > sc(760) { sc(NAV_W) } else { 0 };
    let h = (ch - top - status).max(0);
    MoveWindow(chrome, 0, 0, cw, top, 1);
    MoveWindow(nav, 0, top, nw, h, 1);
    MoveWindow(list, nw, top, cw - nw, h, 1);
    clamp_nav_scroll(nav);
    fit_columns(list);
}

fn nav_total_h() -> i32 {
    NAV.with_borrow(|n| sc(8) + n.iter().map(nav_h).sum::<i32>() + sc(8))
}

fn clamp_nav_scroll(h: HWND) {
    if h.is_null() { return; }
    let mut cr: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(h, &mut cr); }
    let max_s = (nav_total_h() - cr.bottom.max(0)).max(0);
    if NAV_SCROLL.get() > max_s {
        NAV_SCROLL.set(max_s);
    }
}

/// Item under y (None over headings or empty space).
fn nav_hit(y: i32) -> Option<usize> {
    let mut top = sc(8) - NAV_SCROLL.get();
    NAV.with_borrow(|n| {
        for (i, it) in n.iter().enumerate() {
            let hgt = nav_h(it);
            if y >= top && y < top + hgt { return (!it.path.as_os_str().is_empty()).then_some(i); }
            top += hgt;
        }
        None
    })
}

unsafe fn paint_nav(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(hwnd, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut cr);
    BUSY.set(false);
    let (dc, bmp) = (CreateCompatibleDC(wdc), CreateCompatibleBitmap(wdc, cr.right.max(1), cr.bottom.max(1)));
    let old = SelectObject(dc, bmp);
    let bg = CreateSolidBrush(pal().bg);
    FillRect(dc, &cr, bg);
    DeleteObject(bg);
    winrust_common::style::backdrop(dc, cr, sc(100) as f32 / 100.0);
    SetBkMode(dc, TRANSPARENT as i32);
    let (f_txt, f_head, f_glyph, f_small) = (font(13, 400, active_face()) as HFONT, font(12, 600, active_face()) as HFONT, font(16, 400, winrust_common::style::icon_face()) as HFONT, font(11, 400, active_face()) as HFONT);
    let of = SelectObject(dc, f_txt);
    let cur = ST.with(|c| c.try_borrow().ok().map(|s| s.dir.to_string_lossy().to_lowercase())).unwrap_or_default();
    let hot = NAVHOT.get();
    NAV.with_borrow(|n| {
        let here = n.iter().enumerate().filter(|(_, it)| !it.path.as_os_str().is_empty() && cur.starts_with(&it.path.to_string_lossy().to_lowercase())).max_by_key(|(_, it)| it.path.as_os_str().len()).map(|(i, _)| i);
        let mut y = sc(8) - NAV_SCROLL.get();
        for (i, it) in n.iter().enumerate() {
            if it.path.as_os_str().is_empty() {
                SelectObject(dc, f_head);
                text(dc, &it.title.to_uppercase(), rc(sc(18), y + sc(6), cr.right - sc(8), y + sc(NAV_HEAD)), pal().dim, DT_LEFT);
                y += sc(NAV_HEAD);
                continue;
            }
            let hgt = nav_h(it);
            let r = rc(sc(8), y, cr.right - sc(8), y + hgt);
            let (th, ta) = (hv(5000 + i as i32, hot == i as i32), hv(6000 + i as i32, here == Some(i)));
            let p = press_t(5000 + i as i32);
            if th.max(ta) > 0.01 || p > 0.0 { fill(dc, r, mix(mix(mix(pal().bg, pal().hover, th), pal().active, ta), pal().accent, 0.3 * p), sc(10)); }
            if ta > 0.01 { fill(dc, rc(r.left, y + sc(10), r.left + sc(3), y + hgt - sc(10)), mix(pal().active, pal().accent, ta), sc(3)); }
            let line = rc(r.left, y, r.right, y + sc(NAV_ROW));
            let show_pinned_icons = cfg::get().pinned_folder_icons;
            let sys_il = if show_pinned_icons && it.icon_idx >= 0 { sys_small_il() } else { 0 };
            if sys_il != 0 {
                let (mut iw, mut ih) = (0, 0);
                ImageList_GetIconSize(sys_il as _, &mut iw, &mut ih);
                ImageList_Draw(sys_il as _, it.icon_idx, dc, r.left + sc(16), (line.top + line.bottom - ih) / 2, ILD_TRANSPARENT);
            } else {
                SelectObject(dc, f_glyph);
                text(dc, it.glyph, rc(r.left + sc(10), line.top, r.left + sc(40), line.bottom), mix(pal().dim, pal().accent, ta), DT_CENTER);
            }
            SelectObject(dc, f_txt);
            text(dc, &it.title, rc(r.left + sc(48), line.top, r.right - sc(8), line.bottom), mix(pal().dim, pal().text, ta.max(th)), DT_LEFT);
            if let Some((free, total)) = it.cap {
                let used = 1.0 - free as f32 / total as f32;
                let bar = rc(r.left + sc(48), y + sc(30), r.right - sc(14), y + sc(34));
                fill(dc, bar, mix(pal().bg, pal().text, 0.12), sc(4));
                let fw = ((bar.right - bar.left) as f32 * used) as i32;
                fill(dc, rc(bar.left, bar.top, bar.left + fw.max(sc(4)), bar.bottom), if used > 0.9 { winrust_common::style::BAD } else { pal().accent }, sc(4));
                SelectObject(dc, f_small);
                let gb = |b: u64| b as f64 / 1_073_741_824.0;
                let cap_txt = tf!("{:.0} ГБ свободно из {:.0} ГБ", "{:.0} GB free of {:.0} GB", ja: "{:.0} GB 空き / {:.0} GB", pt: "{:.0} GB livres de {:.0} GB", zh: "{:.0} GB 可用，共 {:.0} GB", es: "{:.0} GB disponibles de {:.0} GB", gb(free), gb(total));
                text(dc, &cap_txt, rc(bar.left, bar.bottom + sc(1), r.right - sc(8), y + hgt - sc(2)), pal().dim, DT_LEFT);
            }
            y += hgt;
        }
    });
    fill(dc, rc(cr.right - 1, 0, cr.right, cr.bottom), pal().line, 0);
    BitBlt(wdc, 0, 0, cr.right, cr.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, of);
    for f in [f_txt, f_head, f_glyph, f_small] { DeleteObject(f); }
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    if BUSY.get() { SetTimer(hwnd, 4, 16, None); } else { KillTimer(hwnd, 4); }
    EndPaint(hwnd, &ps);
}

pub unsafe extern "system" fn nav_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
    match m {
        WM_PAINT => paint_nav(h),
        WM_ERASEBKGND => return 1,
        WM_TIMER if wp == 4 => { InvalidateRect(h, ptr::null(), 0); }
        WM_MOUSEWHEEL => {
            let delta = ((wp >> 16) as i16) as i32;
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(h, &mut cr);
            let max_s = (nav_total_h() - cr.bottom.max(0)).max(0);
            if cfg::get().smooth_scroll && delta != 0 && max_s > 0 {
                let dir: i8 = if delta > 0 { -1 } else { 1 };
                let ticks = (delta.abs() as f32 / 120.0).max(0.25);
                NAV_SMOOTH.with_borrow_mut(|s| {
                    s.impulse(NAV_SCROLL.get() as f32, max_s as f32, sc(NAV_ROW * 2) as f32 * ticks, dir, None, std::time::Instant::now());
                });
                SetTimer(h, 13, 8, None);
            } else {
                NAV_SMOOTH.with_borrow_mut(|s| s.reset());
                KillTimer(h, 13);
                let next = (NAV_SCROLL.get() - (delta as f32 / 120.0 * sc(NAV_ROW * 2) as f32) as i32).clamp(0, max_s);
                if NAV_SCROLL.replace(next) != next {
                    InvalidateRect(h, ptr::null(), 0);
                }
            }
        }
        WM_TIMER if wp == 13 => {
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(h, &mut cr);
            let max_s = (nav_total_h() - cr.bottom.max(0)).max(0);
            let (next, active) = NAV_SMOOTH.with_borrow_mut(|s| {
                let p = s.step(std::time::Instant::now(), max_s as f32);
                (p.round() as i32, s.active)
            });
            if NAV_SCROLL.replace(next) != next {
                InvalidateRect(h, ptr::null(), 0);
            }
            if !active {
                KillTimer(h, 13);
            }
        }
        WM_MOUSEMOVE => {
            let k = nav_hit(y).map_or(-1, |i| i as i32);
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            if NAVHOT.replace(k) != k { InvalidateRect(h, ptr::null(), 0); }
        }
        WM_MOUSELEAVE => { NAVHOT.set(-1); InvalidateRect(h, ptr::null(), 0); }
        WM_RBUTTONUP => {
            if let Some(i) = nav_hit(y) { PostMessageW(GetParent(h), WM_UI, 22, i as isize); }
        }
        WM_LBUTTONDOWN => {
            if let Some(i) = nav_hit(y) {
                PRESS.set((5000 + i as i32, now()));
                InvalidateRect(h, ptr::null(), 0);
                PostMessageW(GetParent(h), WM_UI, 20, i as isize);
            }
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merging_pins_deduplicates_and_filters_builtins() {
        let builtin = vec![PathBuf::from(r"C:\Users\alice\Downloads"), PathBuf::from(r"C:\Users\alice")];
        let existing = vec![PathBuf::from(r"D:\Projects"), PathBuf::from(r"E:\Media\")];
        let incoming = vec![
            PathBuf::from(r"c:\users\alice\downloads\"), // built-in duplicate
            PathBuf::from(r"d:\projects\"),             // existing duplicate (different case + trailing slash)
            PathBuf::from(r"D:\ISO"),
            PathBuf::from(r"D:\iso\"),                  // duplicate within incoming
        ];
        let (merged, added) = merge_pins(&existing, &incoming, &builtin);
        assert_eq!(added, 1);
        assert_eq!(merged, vec![PathBuf::from(r"D:\Projects"), PathBuf::from(r"E:\Media\"), PathBuf::from(r"D:\ISO")]);
    }

    #[test]
    fn smooth_scroll_spring_eases_accelerates_and_settles_without_overshoot() {
        use std::time::{Duration, Instant};
        let t0 = Instant::now();
        let mut s = SmoothScroll::default();
        s.impulse(0.0, 2000.0, 108.5, 1, None, t0);
        assert_eq!(s.target, 108.5);
        // Immediate exponential response on frame 1 (zero ramp-in lag), smoothly decelerating without overshoot
        let p1 = s.step(t0 + Duration::from_millis(8), 2000.0);
        let p2 = s.step(t0 + Duration::from_millis(16), 2000.0);
        assert!(p1 > 8.0, "instant frame-1 response expected, got p1={p1}");
        assert!(p2 - p1 < p1, "smooth exponential ease-out: d1={p1}, d2={}", p2 - p1);
        // Rapid consecutive wheel spins ramp acceleration up to 3x and stop at ANY pixel position (no block snap)
        s.impulse(s.pos, 2000.0, 100.0, 1, None, t0 + Duration::from_millis(30));
        assert!(s.accel > 1.2);
        s.impulse(s.pos, 2000.0, 100.0, 1, None, t0 + Duration::from_millis(60));
        s.impulse(s.pos, 2000.0, 100.0, 1, None, t0 + Duration::from_millis(90));
        s.impulse(s.pos, 2000.0, 100.0, 1, None, t0 + Duration::from_millis(120));
        assert!(s.accel <= 3.0);
        let target = s.target;
        assert!(target.fract().abs() > 0.01, "expected arbitrary non-block target={target}");
        let mut cur_t = t0 + Duration::from_millis(120);
        while s.active {
            cur_t += Duration::from_millis(8);
            let p = s.step(cur_t, 2000.0);
            assert!(p <= target + 0.05, "overshoot: p={p} > target={target}");
        }
        assert_eq!(s.pos, target);
        // Reversing direction immediately snaps target and resets acceleration cleanly
        s.impulse(s.pos, 2000.0, 108.0, -1, None, cur_t + Duration::from_millis(20));
        assert_eq!(s.accel, 1.0);
    }
}
