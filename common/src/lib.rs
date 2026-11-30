//! Code shared by the WinRust programs: the language switch (`t!`, `tf!`, `lang!`, `en!`), the NTFS MFT reader, Win+D.
//! Use it with `#[macro_use] extern crate winrust_common;` at the crate root.
//!
//! The language of %ProgramData%\WinRust\lang.txt (en/ru/ja/pt/zh/vi), written by the language pickers.
//! This VN distribution defaults to Vietnamese until a choice is saved.
//! Every program follows a switch live: the file is read again at most once a second, and the switch broadcasts the
//! "style changed" message (`style::msg()`, which makes windows repaint and re-read it at once).
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed},
};

pub mod desktop;
pub mod eco;
pub mod fg;
pub mod journal;
pub mod launch;
pub mod mem;
pub mod mft;
pub mod mods;
pub mod power;
pub mod proc;
pub mod reg;
pub mod search;
pub mod settings;
pub mod style;
pub mod svc;
pub mod wallpaper;

/// Console programs print the UI language, and Rust writes UTF-8: a console decodes those bytes with its output code page,
/// which is 936 on a Chinese Windows, so every non-ASCII line would come out as noise. Switch this window's output code
/// page to UTF-8. A pipe or a file is left alone: another program reads those bytes as UTF-8 anyway (rtaskmgr reads rs-du).
pub fn utf8_console() {
    use windows_sys::Win32::System::Console::{GetConsoleMode, GetStdHandle, SetConsoleOutputCP, STD_OUTPUT_HANDLE};
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0u32;
        if !h.is_null() && h != windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE && GetConsoleMode(h, &mut mode) != 0 {
            SetConsoleOutputCP(65001);
        }
    }
}

/// "Show in folder": opens `path`'s folder with the file selected in the installed rust-explorer, else in Windows Explorer.
pub fn reveal(path: &str) {
    use std::{os::windows::process::CommandExt, process::Command};
    let rx = std::env::var_os("ProgramFiles").map(|pf| PathBuf::from(pf).join(r"rust-explorer\rust-explorer.exe")).filter(|p| p.is_file());
    let _ = match rx {
        Some(rx) => Command::new(rx).raw_arg(format!("/select,\"{path}\"")).spawn(),
        None => Command::new("explorer.exe").raw_arg(format!("/select,\"{path}\"")).spawn(),
    };
}

/// The UI languages. Append new variants to preserve the cached numeric IDs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Ru,
    Ja,
    Pt,
    Zh,
    Vi,
}

impl Lang {
    pub const ALL: [Lang; 6] = [Lang::En, Lang::Ru, Lang::Ja, Lang::Pt, Lang::Zh, Lang::Vi];

    /// The name of the language in itself (for the switch button).
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Ru => "Русский",
            Lang::Ja => "日本語",
            Lang::Pt => "Português",
            Lang::Zh => "简体中文",
            Lang::Vi => "Tiếng Việt",
        }
    }
    /// The language after this one: the switch button goes round them.
    pub fn next(self) -> Lang {
        match self {
            Lang::En => Lang::Ru,
            Lang::Ru => Lang::Ja,
            Lang::Ja => Lang::Pt,
            Lang::Pt => Lang::Zh,
            Lang::Zh => Lang::Vi,
            Lang::Vi => Lang::En,
        }
    }
    fn code(self) -> &'static str {
        ["en", "ru", "ja", "pt", "zh", "vi"][self as usize]
    }
    /// The language of a code or a lang.txt line (`en`, `ru`, `ja`, `pt`, `zh`; `zh-CN` and `zh_CN` work too).
    pub fn parse(s: &str) -> Lang {
        let s = s.trim().to_ascii_lowercase();
        match s.get(..2) {
            Some("ru") => Lang::Ru,
            Some("ja") => Lang::Ja,
            Some("pt") => Lang::Pt,
            Some("zh") => Lang::Zh,
            Some("vi") => Lang::Vi,
            _ => Lang::En,
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(u8::MAX); // MAX = not read yet, else a `Lang`
static LANG_AT: AtomicU64 = AtomicU64::new(0); // when lang.txt was last read, ms since 1970

fn file() -> Option<PathBuf> {
    std::env::var_os("ProgramData").map(|p| PathBuf::from(p).join("WinRust").join("lang.txt"))
}

/// The current language at run time. In code that has unit tests use `lang!()` instead: it is always Russian under `cargo test`.
pub fn lang() -> Lang {
    if now_ms().saturating_sub(LANG_AT.load(Relaxed)) > 1000 {
        reload_lang(); // another WinRust program may have switched it
    }
    match LANG.load(Relaxed) {
        0 => Lang::En,
        1 => Lang::Ru,
        2 => Lang::Ja,
        3 => Lang::Pt,
        4 => Lang::Zh,
        5 => Lang::Vi,
        _ => {
            let l = saved_language(file().and_then(|f| std::fs::read_to_string(f).ok()).as_deref());
            LANG.store(l as u8, Relaxed);
            LANG_AT.store(now_ms(), Relaxed);
            l
        }
    }
}

/// Respect an existing choice; a fresh VN install uses Vietnamese on every Windows locale.
fn saved_language(saved: Option<&str>) -> Lang {
    saved.map(Lang::parse).unwrap_or(Lang::Vi)
}

/// The language of a Windows LANGID, by its primary language (the low 10 bits).
#[cfg(test)]
fn lang_of_langid(id: u16) -> Lang {
    match id & 0x3FF {
        0x19 => Lang::Ru,
        0x11 => Lang::Ja,
        0x16 => Lang::Pt,
        0x04 => Lang::Zh,
        0x2a => Lang::Vi,
        _ => Lang::En,
    }
}

#[test]
fn langid_maps_to_ui_language() {
    assert_eq!(lang_of_langid(0x0419), Lang::Ru); // ru-RU
    assert_eq!(lang_of_langid(0x0411), Lang::Ja);
    assert_eq!(lang_of_langid(0x0416), Lang::Pt); // pt-BR
    assert_eq!(lang_of_langid(0x0816), Lang::Pt); // pt-PT
    assert_eq!(lang_of_langid(0x0804), Lang::Zh); // zh-CN
    assert_eq!(lang_of_langid(0x0409), Lang::En);
    assert_eq!(lang_of_langid(0x0405), Lang::En); // cs-CZ: no translation yet
    assert_eq!(lang_of_langid(0x042a), Lang::Vi);
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Forgets the cached language: the next `lang()` reads lang.txt (on the broadcast, see `style::reload`).
pub fn reload_lang() {
    LANG.store(u8::MAX, Relaxed);
}

/// Switches this process, writes the choice and tells every WinRust window to repaint in it.
/// False: the file could not be written (an unelevated installer, a user without rights on %ProgramData%), so the
/// other programs keep their language; the caller can say so instead of promising a restart that changes nothing.
pub fn set_lang(l: Lang) -> bool {
    LANG.store(l as u8, Relaxed);
    LANG_AT.store(now_ms(), Relaxed);
    let ok = match file() {
        Some(f) => {
            let _ = std::fs::create_dir_all(f.parent().unwrap());
            std::fs::write(&f, l.code()).is_ok()
        }
        None => false,
    };
    if ok {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(windows_sys::Win32::UI::WindowsAndMessaging::HWND_BROADCAST, style::msg(), 0, 0) };
    }
    ok
}

/// `lang!()`: the current `Lang`. `cfg!(test)` is checked in the calling crate, so its unit tests keep their Russian expectations.
#[macro_export]
macro_rules! lang {
    () => {
        if cfg!(test) { $crate::Lang::Ru } else { $crate::lang() }
    };
}

/// `en!()`: true for English only.
#[macro_export]
macro_rules! en {
    () => {
        $crate::lang!() == $crate::Lang::En
    };
}

/// `dot!()`: true where the decimal separator is a dot; Russian, Portuguese and Vietnamese use a comma.
#[macro_export]
macro_rules! dot {
    () => {
        matches!($crate::lang!(), $crate::Lang::En | $crate::Lang::Ja | $crate::Lang::Zh)
    };
}

/// `t!("русский", "english", ja: "日本語", pt: "português", zh: "中文", vi: "tiếng Việt")`.
/// Legacy calls without a translation fall back to English; VN's coverage check requires vi: in application code.
#[macro_export]
macro_rules! t {
    ($ru:expr, $en:expr, $(ja: $ja:expr,)? $(pt: $pt:expr,)? $(zh: $zh:expr,)? vi: $vi:expr $(,)?) => {
        $crate::text_for!($crate::lang!(), $ru, $en, $(ja: $ja,)? $(pt: $pt,)? $(zh: $zh,)? vi: $vi)
    };
    ($ru:expr, $en:expr, ja: $ja:expr, pt: $pt:expr, zh: $zh:expr $(,)?) => {
        match $crate::lang!() {
            $crate::Lang::Ru => $ru,
            $crate::Lang::En => $en,
            $crate::Lang::Ja => $ja,
            $crate::Lang::Pt => $pt,
            $crate::Lang::Zh => $zh,
            $crate::Lang::Vi => $en,
        }
    };
    ($ru:expr, $en:expr, ja: $ja:expr, pt: $pt:expr $(,)?) => {
        match $crate::lang!() {
            $crate::Lang::Ru => $ru,
            $crate::Lang::En => $en,
            $crate::Lang::Ja => $ja,
            $crate::Lang::Pt => $pt,
            $crate::Lang::Zh => $en,
            $crate::Lang::Vi => $en,
        }
    };
    ($ru:expr, $en:expr, zh: $zh:expr $(,)?) => {
        match $crate::lang!() {
            $crate::Lang::Ru => $ru,
            $crate::Lang::Zh => $zh,
            _ => $en,
        }
    };
    ($ru:expr, $en:expr) => {
        if $crate::lang!() == $crate::Lang::Ru { $ru } else { $en }
    };
}

/// `tf!("русский {}", "english {}", vi: "tiếng Việt {}", args...)`: format! in the current language.
/// All supplied templates are checked at compile time, including Vietnamese.
#[macro_export]
macro_rules! tf {
    ($ru:literal, $en:literal, $(ja: $ja:literal,)? $(pt: $pt:literal,)? $(zh: $zh:literal,)? vi: $vi:literal $(, $a:expr)* $(,)?) => {
        $crate::format_for!($crate::lang!(), ($($a),*), $ru, $en,
            $(ja: $ja,)? $(pt: $pt,)? $(zh: $zh,)? vi: $vi)
    };
    ($ru:literal, $en:literal, ja: $ja:literal, pt: $pt:literal, zh: $zh:literal $(, $a:expr)* $(,)?) => {
        match $crate::lang!() {
            $crate::Lang::Ru => format!($ru $(, $a)*),
            $crate::Lang::En => format!($en $(, $a)*),
            $crate::Lang::Ja => format!($ja $(, $a)*),
            $crate::Lang::Pt => format!($pt $(, $a)*),
            $crate::Lang::Zh => format!($zh $(, $a)*),
            $crate::Lang::Vi => format!($en $(, $a)*),
        }
    };
    ($ru:literal, $en:literal, ja: $ja:literal, pt: $pt:literal $(, $a:expr)* $(,)?) => {
        match $crate::lang!() {
            $crate::Lang::Ru => format!($ru $(, $a)*),
            $crate::Lang::En => format!($en $(, $a)*),
            $crate::Lang::Ja => format!($ja $(, $a)*),
            $crate::Lang::Pt => format!($pt $(, $a)*),
            $crate::Lang::Zh => format!($en $(, $a)*),
            $crate::Lang::Vi => format!($en $(, $a)*),
        }
    };
    ($ru:literal, $en:literal, zh: $zh:literal $(, $a:expr)* $(,)?) => {
        match $crate::lang!() {
            $crate::Lang::Ru => format!($ru $(, $a)*),
            $crate::Lang::Zh => format!($zh $(, $a)*),
            _ => format!($en $(, $a)*),
        }
    };
    ($ru:literal, $en:literal $(, $a:expr)* $(,)?) => {
        if $crate::lang!() == $crate::Lang::Ru { format!($ru $(, $a)*) } else { format!($en $(, $a)*) }
    };
}

/// Explicit-language selector shared by the macros and deterministic tests.
#[doc(hidden)]
#[macro_export]
macro_rules! text_for {
    ($lang:expr, $ru:expr, $en:expr, $(ja: $ja:expr,)? $(pt: $pt:expr,)? $(zh: $zh:expr,)? vi: $vi:expr $(,)?) => {
        match $lang {
            $crate::Lang::Ru => $ru,
            $crate::Lang::Vi => $vi,
            $($crate::Lang::Ja => $ja,)?
            $($crate::Lang::Pt => $pt,)?
            $($crate::Lang::Zh => $zh,)?
            _ => $en,
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! format_text {
    ($text:literal, ($($arg:expr),*)) => { format!($text $(, $arg)*) };
}

#[doc(hidden)]
#[macro_export]
macro_rules! format_for {
    ($lang:expr, $args:tt, $ru:literal, $en:literal, $(ja: $ja:literal,)? $(pt: $pt:literal,)? $(zh: $zh:literal,)? vi: $vi:literal $(,)?) => {
        $crate::text_for!($lang, $crate::format_text!($ru, $args), $crate::format_text!($en, $args),
            $(ja: $crate::format_text!($ja, $args),)? $(pt: $crate::format_text!($pt, $args),)?
            $(zh: $crate::format_text!($zh, $args),)? vi: $crate::format_text!($vi, $args))
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn tests_run_in_russian() {
        assert_eq!(t!("да", "yes"), "да");
        assert_eq!(tf!("{} шт", "{} pcs", 3), "3 шт");
        assert_eq!(t!("да", "yes", ja: "はい", pt: "sim", zh: "是"), "да");
        assert_eq!(tf!("{} шт", "{} pcs", ja: "{} 個", pt: "{} un.", zh: "{} 个", 3), "3 шт");
    }

    #[test]
    fn lang_codes() {
        use super::Lang;
        assert_eq!(Lang::parse(" pt-BR "), Lang::Pt);
        assert_eq!(Lang::parse("ZH-cn"), Lang::Zh);
        assert_eq!(Lang::parse("zh_Hans"), Lang::Zh);
        assert_eq!(Lang::Zh.next(), Lang::Vi);
        assert_eq!(Lang::Vi.next(), Lang::En);
        assert_eq!(Lang::parse(" vi-VN "), Lang::Vi);
        assert_eq!(Lang::parse("VI_vn"), Lang::Vi);
        assert_eq!(Lang::parse("JA"), Lang::Ja);
        assert_eq!(Lang::parse("ru"), Lang::Ru);
        assert_eq!(Lang::parse("x"), Lang::En);
        assert_eq!(Lang::Pt.next(), Lang::Zh);
    }

    #[test]
    fn vietnamese_defaults_and_existing_choices() {
        use super::{Lang, saved_language};
        assert_eq!(saved_language(None), Lang::Vi);
        for l in Lang::ALL {
            assert_eq!(Lang::parse(l.code()), l);
            assert_eq!(saved_language(Some(l.code())), l);
        }
        let mut l = Lang::En;
        for expected in Lang::ALL { assert_eq!(l, expected); l = l.next(); }
        assert_eq!(l, Lang::En);
    }

    #[test]
    fn vietnamese_and_legacy_macros() {
        use super::Lang;
        assert_eq!(text_for!(Lang::Vi, "да", "yes", vi: "có"), "có");
        assert_eq!(text_for!(Lang::Vi, format!("{} шт", 3), format!("{} pcs", 3), vi: format!("{} mục", 3)), "3 mục");
        assert_eq!(text_for!(Lang::Ja, "да", "yes", vi: "có"), "yes");
        for (l, expected) in Lang::ALL.into_iter().zip(["yes", "да", "はい", "sim", "是", "có"]) {
            assert_eq!(text_for!(l, "да", "yes", ja: "はい", pt: "sim", zh: "是", vi: "có"), expected);
        }
        let count = 3;
        assert_eq!(format_for!(Lang::Vi, (count), "{} шт", "{} pcs", vi: "{} mục"), "3 mục");
        assert_eq!(format_for!(Lang::Vi, (), "{count} шт", "{count} pcs", vi: "{count} mục"), "3 mục");
        assert_eq!(t!("да", "yes", vi: "có"), "да");
        assert_eq!(tf!("{} шт", "{} pcs", vi: "{} mục", 3), "3 шт");
        assert_eq!(t!("да", "yes", ja: "はい", pt: "sim", zh: "是", vi: "có"), "да");
        assert_eq!(tf!("{} шт", "{} pcs", ja: "{} 個", pt: "{} un.", zh: "{} 个", vi: "{} mục", 3), "3 шт");
    }
}
