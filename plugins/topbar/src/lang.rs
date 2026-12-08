//! topbar: lang (split out of main.rs; shares its items through `super::*`).
use super::*;
use std::sync::mpsc;
use windows_sys::Win32::{System::{SystemServices::LANG_CHINESE, Threading::GetCurrentThreadId}, UI::Input::Ime::{IME_CMODE_NATIVE, ImmGetDefaultIMEWnd}};

/// Next keyboard layout for the app window. Posted to its focused control (that is where Chrome, Office... look for it);
/// timer 7 checks it took and otherwise presses Win+Space, the system switcher (games, terminals ignore the message).
/// The installed keyboard layouts and the one the app in front uses.
pub(crate) unsafe fn layouts() -> (Vec<HKL>, HKL) {
    let mut l: [HKL; 32] = [null_mut(); 32];
    let n = GetKeyboardLayoutList(32, l.as_mut_ptr()).clamp(0, 32) as usize;
    (l[..n].to_vec(), GetKeyboardLayout(GetWindowThreadProcessId(app_window(), null_mut())))
}

/// A layout's language as Windows names it in the user's language ("Русский (Россия)"), and its short code ("RUS").
pub(crate) unsafe fn layout_names(k: HKL) -> (String, String) {
    let id = k as usize as u32 & 0xffff;
    let get = |what: u32| {
        let mut b = [0u16; 96];
        let n = GetLocaleInfoW(id, what, b.as_mut_ptr(), 96).max(1) as usize - 1;
        String::from_utf16_lossy(&b[..n])
    };
    let short = get(3).to_uppercase(); // LOCALE_SABBREVLANGNAME
    (get(2), if short == "ENU" { "ENG".into() } else { short }) // LOCALE_SLOCALIZEDDISPLAYNAME
}

/// The input language picker above the language button.
pub(crate) unsafe fn lang_menu(bar: HWND) {
    let (list, cur) = layouts();
    let mut items: Vec<fly::MItem> = list.iter().map(|&k| {
        let (name, short) = layout_names(k);
        fly::MItem::new(name).on(k == cur).hint(short)
    }).collect();
    items.push(fly::MItem::new(t!("Языковые параметры", "Language settings", ja: "言語設定", pt: "Configurações de idioma", zh: "语言设置")).sep());
    let head = (null_mut(), "\u{E775}", t!("Язык ввода", "Input language", ja: "入力言語", pt: "Idioma de entrada", zh: "输入语言").to_string(), t!("Win+Пробел — следующий", "Win+Space — next one", ja: "Win+Space — 次の言語", pt: "Win+Espaço — o próximo", zh: "Win+Space — 下一个").to_string());
    fly::menu(tip_cx(&bar_layout(bar), LANG), Some(head), items, move |i| match list.get(i) {
        Some(&k) => set_lang(bar, k),
        None if winrust_common::settings::explorer_shell() => open(&wide("ms-settings:regionlanguage")),
        // without Explorer the page needs the shell borrowed and could open a file window instead (#328): the classic
        // input languages dialog needs no shell
        None => { let _ = Command::new("rundll32.exe").args(["shell32.dll,Control_RunDLL", "input.dll,,{C07337D3-DB2C-4D0B-9A93-B722A6C106E2}"]).spawn(); }
    });
}

/// The window in front is one of the bar's own (Start, a flyout).
pub(crate) unsafe fn own_foreground() -> bool {
    let mut pid = 0u32;
    GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
    pid == std::process::id()
}

/// The next layout (or the previous one with `back`, Win+Shift+Space) for the app in front.
pub(crate) unsafe fn next_lang(bar: HWND, back: bool) {
    let own = own_foreground(); // our Start in front: switch this thread (app_window() is the app behind it)
    let (l, cur) = if own { (layouts().0, GetKeyboardLayout(0)) } else { layouts() };
    if l.len() < 2 {
        return; // one layout: nothing to switch to
    }
    let i = l.iter().position(|&k| k == cur);
    let n = l.len();
    let next = l[match (i, back) { (Some(i), false) => (i + 1) % n, (Some(i), true) => (i + n - 1) % n, (None, _) => 0 }];
    if own {
        ActivateKeyboardLayout(next, 0);
        refresh_lang();
    } else {
        set_lang(bar, next);
    }
}

unsafe fn focused_window(tid: u32, fallback: HWND) -> HWND {
    let mut gi: GUITHREADINFO = zeroed();
    gi.cbSize = size_of::<GUITHREADINFO>() as u32;
    if GetGUIThreadInfo(tid, &mut gi) != 0 && !gi.hwndFocus.is_null() { gi.hwndFocus } else { fallback }
}

unsafe fn lang_target() -> HWND {
    let app = app_window();
    let mut pid = 0;
    let thread = GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
    // The native Run dialog has its own thread; menus on the bar thread keep the app's input state.
    let tid = if pid != std::process::id() || thread != GetCurrentThreadId() || fly::has_text_input() { 0 } else { GetWindowThreadProcessId(app, null_mut()) };
    focused_window(tid, app)
}

fn update_language_label(result: &(isize, isize, Option<String>)) -> bool {
    let source = (result.0, result.1);
    match &result.2 {
        Some(label) => {
            LANG_SOURCE.set(Some(source));
            if LANG_LABEL.with_borrow(|shown| shown == label) {
                return false;
            }
            LANG_LABEL.set(label.clone());
            true
        }
        None if LANG_SOURCE.get() == Some(source) => false,
        None => {
            LANG_SOURCE.set(None);
            if LANG_LABEL.with_borrow(|shown| shown == "—") {
                return false;
            }
            LANG_LABEL.set("—".into());
            true
        }
    }
}

/// Asks the app in front to switch to layout `next` (the bar's own thread cannot change another app's language).
pub(crate) unsafe fn set_lang(bar: HWND, next: HKL) {
    let w = app_window();
    let tid = GetWindowThreadProcessId(w, null_mut());
    let cur = GetKeyboardLayout(tid);
    let target = focused_window(tid, w);
    PostMessageW(target, WM_INPUTLANGCHANGEREQUEST, 0, next as isize);
    LANG_TRY.set((tid, cur as usize, next as usize));
    SetTimer(bar, 7, 250, None);
}

const IMC_GETCONVERSIONMODE: WPARAM = 1;
const IMC_GETOPENSTATUS: WPARAM = 5;

fn chinese_mode(query: impl Fn(WPARAM) -> Option<usize>) -> Option<&'static str> {
    if query(IMC_GETOPENSTATUS)? == 0 {
        return Some("英");
    }
    let conversion = query(IMC_GETCONVERSIONMODE)?;
    Some(if conversion & IME_CMODE_NATIVE as usize != 0 { "中" } else { "英" })
}

unsafe fn lang_name(target: HWND, layout: HKL) -> Option<String> {
    if layout as usize & 0x3ff == LANG_CHINESE as usize { // PRIMARYLANGID
        let ime = ImmGetDefaultIMEWnd(target);
        if !ime.is_null() && let Some(label) = chinese_mode(|command| {
            let mut reply = 0;
            (SendMessageTimeoutW(ime, WM_IME_CONTROL, command, 0, SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT, 50, &mut reply) != 0).then_some(reply)
        }) {
            return Some(label.into());
        }
        return None;
    }
    Some(layout_names(layout).1)
}

static LANG_WORK: Mutex<Option<mpsc::Sender<isize>>> = Mutex::new(None);
static LANG_RESULT: Mutex<Option<(isize, isize, Option<String>)>> = Mutex::new(None);
static LANG_BUSY: AtomicBool = AtomicBool::new(false);

pub(crate) unsafe fn init(bar: HWND) {
    let (tx, rx) = mpsc::channel();
    LANG_WORK.lock().unwrap().replace(tx);
    let bar = bar as isize;
    thread::spawn(move || {
        while let Ok(target) = rx.recv() {
            let target = target as HWND;
            let layout = GetKeyboardLayout(GetWindowThreadProcessId(target, null_mut()));
            let label = lang_name(target, layout);
            LANG_RESULT.lock().unwrap().replace((target as isize, layout as isize, label));
            if PostMessageW(bar as HWND, LANG_READY, 0, 0) == 0 {
                LANG_BUSY.store(false, Relaxed);
            }
        }
    });
}

pub(crate) unsafe fn stop() {
    LANG_WORK.lock().unwrap().take();
}

pub(crate) unsafe fn refresh_lang() {
    if LANG_BUSY.swap(true, Relaxed) {
        return;
    }
    if LANG_WORK.lock().unwrap().as_ref().is_none_or(|tx| tx.send(lang_target() as isize).is_err()) {
        LANG_BUSY.store(false, Relaxed);
    }
}

pub(crate) unsafe fn lang_ready(bar: HWND) {
    LANG_BUSY.store(false, Relaxed);
    let Some(result) = LANG_RESULT.lock().unwrap().take() else {
        refresh_lang();
        return;
    };
    let target = lang_target();
    let layout = GetKeyboardLayout(GetWindowThreadProcessId(target, null_mut()));
    let source = (result.0, result.1);
    if source != (target as isize, layout as isize) {
        refresh_lang();
        return;
    }
    if update_language_label(&result) {
        InvalidateRect(bar, null(), 0);
    }
}

thread_local! {
    pub(crate) static LANG_LABEL: RefCell<String> = const { RefCell::new(String::new()) };
    static LANG_SOURCE: Cell<Option<(isize, isize)>> = const { Cell::new(None) };
    pub(crate) static SIG: Cell<(u64, u32)> = const { Cell::new((0, 0)) }; // (hash of the last painted state, ticks since the last repaint)
}

#[test]
fn chinese_ime_mode_follows_conversion() {
    let label = |open, conversion| chinese_mode(|command| match command {
        IMC_GETOPENSTATUS => Some(open),
        IMC_GETCONVERSIONMODE => conversion,
        _ => unreachable!(),
    });
    assert_eq!(label(1, Some(0x401)), Some("中"));
    assert_eq!(label(1, Some(0x400)), Some("英"));
    assert_eq!(label(1, Some(0)), Some("英"));
    assert_eq!(label(0, None), Some("英"));
    assert_eq!(label(1, None), None);
}

#[test]
fn language_label_keeps_only_its_source_on_timeout() {
    assert!(update_language_label(&(1, 42, Some("中".into()))));
    assert_eq!(LANG_SOURCE.get(), Some((1, 42)));
    assert!(!update_language_label(&(1, 42, None)));
    assert_eq!(LANG_LABEL.with_borrow(|shown| shown.clone()), "中");
    assert!(update_language_label(&(2, 42, None)));
    assert_eq!(LANG_LABEL.with_borrow(|shown| shown.clone()), "—");
    assert_eq!(LANG_SOURCE.get(), None);
    assert!(!update_language_label(&(2, 42, None)));
    assert!(update_language_label(&(1, 43, Some("英".into()))));
    assert!(update_language_label(&(1, 42, None)));
    assert_eq!(LANG_LABEL.with_borrow(|shown| shown.clone()), "—");
}
