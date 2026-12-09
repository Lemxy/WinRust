//! topbar: lang (split out of main.rs; shares its items through `super::*`).
use super::*;

pub(crate) const LANG_SWITCH_TIMER: usize = 7;
const LANG_SWITCH_DELAY_MS: u32 = 250;

pub(crate) fn native_language_switcher_available(explorer_tray: bool) -> bool {
    explorer_tray || winrust_common::settings::explorer_shell()
}

unsafe fn layout_list() -> Vec<HKL> {
    let mut l: [HKL; 32] = [null_mut(); 32];
    let n = GetKeyboardLayoutList(32, l.as_mut_ptr()).clamp(0, 32) as usize;
    l[..n].to_vec()
}

/// The installed keyboard layouts and the one the app in front uses.
pub(crate) unsafe fn layouts() -> (Vec<HKL>, HKL) {
    (layout_list(), GetKeyboardLayout(GetWindowThreadProcessId(app_window(), null_mut())))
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
    let target = WindowThread::capture(app_window());
    let list = layout_list();
    let cur = target.map_or(null_mut(), |target| GetKeyboardLayout(target.thread));
    let mut items: Vec<fly::MItem> = list.iter().map(|&k| {
        let (name, short) = layout_names(k);
        fly::MItem::new(name).on(k == cur).hint(short)
    }).collect();
    items.push(fly::MItem::new(t!("Языковые параметры", "Language settings", ja: "言語設定", pt: "Configurações de idioma", zh: "语言设置")).sep());
    let head = (null_mut(), "\u{E775}", t!("Язык ввода", "Input language", ja: "入力言語", pt: "Idioma de entrada", zh: "输入语言").to_string(), t!("Win+Пробел — следующий", "Win+Space — next one", ja: "Win+Space — 次の言語", pt: "Win+Espaço — o próximo", zh: "Win+Space — 下一个").to_string());
    fly::menu(tip_cx(&bar_layout(bar), LANG), Some(head), items, move |i| match list.get(i) {
        Some(&k) => {
            // Give focus back before destroying the picker. Closing it can leave no foreground app.
            if let Some(app) = target.filter(|app| own_foreground() && WindowThread::capture(app.window) == Some(*app)) {
                SetForegroundWindow(app.window);
            }
            fly::close_now(); // dismiss the fading menu before checking the app's foreground window
            set_lang(bar, target, k);
        }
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
    cancel_switch(bar);
    let app = if own_foreground() {
        None // our Start in front: switch this thread
    } else {
        let Some(target) = WindowThread::capture(GetForegroundWindow()) else { return };
        let Some(input) = target.active_input() else { return };
        Some((target, input))
    };
    let l = layout_list();
    if l.len() < 2 {
        return; // one layout: nothing to switch to
    }
    let cur = GetKeyboardLayout(app.map_or(0, |(_, input)| input.thread));
    let i = l.iter().position(|&k| k == cur);
    let n = l.len();
    let next = l[match (i, back) { (Some(i), false) => (i + 1) % n, (Some(i), true) => (i + n - 1) % n, (None, _) => 0 }];
    if let Some((target, input)) = app {
        request_layout(bar, target, input, next);
    } else {
        ActivateKeyboardLayout(next, 0);
        InvalidateRect(bar, null(), 0);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct WindowThread {
    window: HWND,
    thread: u32,
}

impl WindowThread {
    unsafe fn capture(window: HWND) -> Option<Self> {
        let thread = GetWindowThreadProcessId(window, null_mut());
        (thread != 0).then_some(Self { window, thread })
    }

    unsafe fn active_input(self) -> Option<Self> {
        if Self::capture(GetForegroundWindow()) != Some(self) {
            return None;
        }
        let mut info: GUITHREADINFO = zeroed();
        info.cbSize = size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(self.thread, &mut info) == 0 || info.hwndFocus.is_null() {
            return Some(self);
        }
        if info.hwndFocus != self.window && IsChild(self.window, info.hwndFocus) == 0 {
            return None;
        }
        Self::capture(info.hwndFocus)
    }
}

#[derive(Clone, Copy)]
enum SwitchPhase {
    FocusedControl,
    AppWindow,
    Native,
}

#[derive(Debug, PartialEq, Eq)]
enum SwitchAction {
    AskAppWindow,
    CycleNative,
}

struct SwitchProgress {
    requested: usize,
    seen: Vec<usize>,
    remaining_cycles: usize,
    phase: SwitchPhase,
}

impl SwitchProgress {
    fn new(before: usize, requested: usize, remaining_cycles: usize, started_at_window: bool) -> Option<Self> {
        if before == 0 || requested == 0 || before == requested {
            return None;
        }
        let phase = if started_at_window { SwitchPhase::AppWindow } else { SwitchPhase::FocusedControl };
        Some(Self { requested, seen: vec![before], remaining_cycles, phase })
    }

    fn next(&mut self, observed: usize, same_focus: bool, native_available: bool) -> Option<SwitchAction> {
        if !same_focus || observed == 0 || observed == self.requested {
            return None;
        }
        match self.phase {
            SwitchPhase::Native if self.seen.contains(&observed) => return None, // no progress or full loop
            SwitchPhase::Native => self.seen.push(observed),
            _ if observed != self.seen[0] => return None, // the layout changed independently of our request
            SwitchPhase::FocusedControl => {
                self.phase = SwitchPhase::AppWindow;
                return Some(SwitchAction::AskAppWindow);
            }
            SwitchPhase::AppWindow => self.phase = SwitchPhase::Native,
        }
        if !native_available || self.remaining_cycles == 0 {
            return None;
        }
        self.remaining_cycles -= 1;
        Some(SwitchAction::CycleNative)
    }
}

struct PendingSwitch {
    target: WindowThread,
    input: WindowThread,
    progress: SwitchProgress,
}

enum PendingLanguage {
    AwaitFocus { target: WindowThread, requested: HKL },
    Switching(PendingSwitch),
}

unsafe fn cancel_switch(bar: HWND) {
    KillTimer(bar, LANG_SWITCH_TIMER);
    LANG_TRY.set(None);
}

unsafe fn schedule_switch_check(bar: HWND, pending: PendingLanguage) {
    let check_at = now_ms() + u64::from(LANG_SWITCH_DELAY_MS);
    if SetTimer(bar, LANG_SWITCH_TIMER, LANG_SWITCH_DELAY_MS, None) != 0 {
        LANG_TRY.set(Some((check_at, pending)));
    }
}

/// Ask the focused control first. Some applications only handle the request at the top-level window.
unsafe fn set_lang(bar: HWND, target: Option<WindowThread>, next: HKL) {
    cancel_switch(bar);
    let Some(target) = target else { return };
    if let Some(input) = target.active_input() {
        request_layout(bar, target, input, next);
    } else if GetForegroundWindow().is_null() || own_foreground() {
        // Destroying the picker can leave another bar window active briefly before the original app regains focus.
        schedule_switch_check(bar, PendingLanguage::AwaitFocus { target, requested: next });
    }
}

unsafe fn request_layout(bar: HWND, target: WindowThread, input: WindowThread, next: HKL) {
    let layouts = layout_list();
    if !layouts.contains(&next) {
        return;
    }
    let before = GetKeyboardLayout(input.thread) as usize;
    let Some(progress) = SwitchProgress::new(before, next as usize, layouts.len().saturating_sub(1), input == target) else { return };
    if target.active_input() != Some(input) {
        return;
    }
    PostMessageW(input.window, WM_INPUTLANGCHANGEREQUEST, 0, next as isize);
    schedule_switch_check(bar, PendingLanguage::Switching(PendingSwitch { target, input, progress }));
}

pub(crate) unsafe fn check_lang_switch(bar: HWND) {
    let Some((check_at, pending)) = LANG_TRY.take() else { return };
    if now_ms() < check_at {
        // A timer message for an older selection can already be queued when it is canceled.
        LANG_TRY.set(Some((check_at, pending)));
        return;
    }
    KillTimer(bar, LANG_SWITCH_TIMER);
    InvalidateRect(bar, null(), 0);
    let mut pending = match pending {
        PendingLanguage::Switching(pending) => pending,
        PendingLanguage::AwaitFocus { target, requested } => {
            if let Some(input) = target.active_input() {
                request_layout(bar, target, input, requested);
            }
            return;
        }
    };
    let same_focus = pending.target.active_input() == Some(pending.input);
    let observed = GetKeyboardLayout(pending.input.thread) as usize;
    let native_available = native_language_switcher_available(!find_other("Shell_TrayWnd").is_null());
    let Some(action) = pending.progress.next(observed, same_focus, native_available) else { return };
    // Recheck after reading the layout so a retry cannot deliberately target another foreground app.
    if pending.target.active_input() != Some(pending.input) {
        return;
    }
    match action {
        SwitchAction::AskAppWindow => {
            PostMessageW(pending.target.window, WM_INPUTLANGCHANGEREQUEST, 0, pending.progress.requested as isize);
        }
        SwitchAction::CycleNative => {
            if [VK_LWIN, VK_RWIN, VK_CONTROL, VK_SHIFT, VK_MENU].into_iter().any(|key| GetAsyncKeyState(key as i32) < 0) {
                return;
            }
            keys(&[VK_LWIN, VK_SPACE]);
        }
    }
    schedule_switch_check(bar, PendingLanguage::Switching(pending));
}

pub(crate) unsafe fn lang_name() -> String {
    let tid = GetWindowThreadProcessId(app_window(), null_mut());
    let id = GetKeyboardLayout(tid) as usize as u32 & 0xffff;
    let mut b = [0u16; 16];
    let n = GetLocaleInfoW(id, 3, b.as_mut_ptr(), 16).max(1) as usize - 1; // LOCALE_SABBREVLANGNAME
    let s = String::from_utf16_lossy(&b[..n]).to_uppercase();
    if s == "ENU" { "ENG".into() } else { s }
}

thread_local! {
    pub(crate) static SIG: Cell<(u64, u32)> = const { Cell::new((0, 0)) }; // (hash of the last painted state, ticks since the last repaint)
    static LANG_TRY: Cell<Option<(u64, PendingLanguage)>> = const { Cell::new(None) };
}

#[cfg(test)]
mod tests {
    use super::{SwitchAction, SwitchProgress};

    #[test]
    fn requests_exact_layout_before_cycling_to_third_layout() {
        let mut switch = SwitchProgress::new(1, 3, 2, false).unwrap();
        assert_eq!(switch.next(1, true, true), Some(SwitchAction::AskAppWindow));
        assert_eq!(switch.next(1, true, true), Some(SwitchAction::CycleNative));
        assert_eq!(switch.next(2, true, true), Some(SwitchAction::CycleNative));
        assert_eq!(switch.next(3, true, true), None);
    }

    #[test]
    fn does_not_request_the_active_layout() {
        assert!(SwitchProgress::new(1, 1, 2, false).is_none());
    }

    #[test]
    fn accepts_cooperative_request_without_native_input() {
        let mut switch = SwitchProgress::new(1, 3, 2, false).unwrap();
        assert_eq!(switch.next(1, true, false), Some(SwitchAction::AskAppWindow));
        assert_eq!(switch.next(3, true, false), None);
    }

    #[test]
    fn stops_without_a_native_switcher_if_both_requests_are_ignored() {
        let mut switch = SwitchProgress::new(1, 3, 2, false).unwrap();
        assert_eq!(switch.next(1, true, false), Some(SwitchAction::AskAppWindow));
        assert_eq!(switch.next(1, true, false), None);
    }

    #[test]
    fn cancels_retries_when_focus_moves() {
        let mut switch = SwitchProgress::new(1, 3, 2, false).unwrap();
        assert_eq!(switch.next(1, false, true), None);
        let mut switch = SwitchProgress::new(1, 3, 2, true).unwrap();
        assert_eq!(switch.next(1, true, true), Some(SwitchAction::CycleNative));
        assert_eq!(switch.next(2, false, true), None);
    }

    #[test]
    fn stops_after_native_repeats_or_runs_out_of_cycles() {
        let mut stuck = SwitchProgress::new(1, 3, 3, true).unwrap();
        assert_eq!(stuck.next(1, true, true), Some(SwitchAction::CycleNative));
        assert_eq!(stuck.next(1, true, true), None);

        let mut repeated = SwitchProgress::new(1, 3, 3, true).unwrap();
        assert_eq!(repeated.next(1, true, true), Some(SwitchAction::CycleNative));
        assert_eq!(repeated.next(2, true, true), Some(SwitchAction::CycleNative));
        assert_eq!(repeated.next(1, true, true), None);

        let mut bounded = SwitchProgress::new(1, 4, 2, true).unwrap();
        assert_eq!(bounded.next(1, true, true), Some(SwitchAction::CycleNative));
        assert_eq!(bounded.next(2, true, true), Some(SwitchAction::CycleNative));
        assert_eq!(bounded.next(3, true, true), None);
    }
}
