//! User configuration for `rust-explorer` (%APPDATA%\WinRust\rust-explorer.cfg).
//! Defaults preserve the sober stock appearance; visual embellishments, animations, Inter font, and extra columns
//! start disabled and are toggled from Settings.

use std::{
    env, fs,
    path::PathBuf,
    sync::{
        OnceLock, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};
use winrust_common::t;

/// All Windows Explorer view modes ordered from compact details up to 256 px jumbo icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ViewMode {
    Details = 0,
    List = 1,
    Tiles = 2,
    SmallIcons = 3,
    MediumIcons = 4,
    LargeIcons = 5,
    ExtraLargeIcons = 6,
    JumboIcons = 7,
}

impl ViewMode {
    pub const ALL: [ViewMode; 8] = [
        Self::Details,
        Self::List,
        Self::Tiles,
        Self::SmallIcons,
        Self::MediumIcons,
        Self::LargeIcons,
        Self::ExtraLargeIcons,
        Self::JumboIcons,
    ];

    pub fn step(self, delta: i32) -> Self {
        let idx = (self as i32 + delta).clamp(0, (Self::ALL.len() - 1) as i32) as usize;
        Self::ALL[idx]
    }

    pub fn icon_px(self) -> i32 {
        match self {
            Self::Details | Self::List => 16,
            Self::Tiles | Self::MediumIcons => 48,
            Self::SmallIcons => 32,
            Self::LargeIcons => 96,
            Self::ExtraLargeIcons => 160,
            Self::JumboIcons => 256,
        }
    }

    pub fn uses_thumbs(self) -> bool {
        matches!(
            self,
            Self::Tiles | Self::SmallIcons | Self::MediumIcons | Self::LargeIcons | Self::ExtraLargeIcons | Self::JumboIcons
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Details => t!("Таблица", "Details", ja: "詳細", pt: "Detalhes", zh: "详细信息", es: "Detalles"),
            Self::List => t!("Список", "List", ja: "一覧", pt: "Lista", zh: "列表", es: "Lista"),
            Self::Tiles => t!("Плитка", "Tiles", ja: "並べて表示", pt: "Blocos", zh: "平铺", es: "Mosaicos"),
            Self::SmallIcons => t!("Мелкие значки", "Small icons", ja: "小アイコン", pt: "Ícones pequenos", zh: "小图标", es: "Iconos pequeños"),
            Self::MediumIcons => t!("Обычные значки", "Medium icons", ja: "中アイコン", pt: "Ícones médios", zh: "中等图标", es: "Iconos medianos"),
            Self::LargeIcons => t!("Крупные значки", "Large icons", ja: "大アイコン", pt: "Ícones grandes", zh: "大图标", es: "Iconos grandes"),
            Self::ExtraLargeIcons => t!("Огромные значки", "Extra large icons", ja: "特大アイコン", pt: "Ícones extra grandes", zh: "超大图标", es: "Iconos muy grandes"),
            Self::JumboIcons => t!("Гигантские значки (256)", "Jumbo icons (256)", ja: "最大アイコン (256)", pt: "Ícones gigantes (256)", zh: "巨型图标 (256)", es: "Iconos gigantes (256)"),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Details => "details",
            Self::List => "list",
            Self::Tiles => "tiles",
            Self::SmallIcons => "small",
            Self::MediumIcons => "medium",
            Self::LargeIcons => "large",
            Self::ExtraLargeIcons => "extralarge",
            Self::JumboIcons => "jumbo",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "details" => Some(Self::Details),
            "list" => Some(Self::List),
            "tiles" => Some(Self::Tiles),
            "small" => Some(Self::SmallIcons),
            "medium" => Some(Self::MediumIcons),
            "large" => Some(Self::LargeIcons),
            "extralarge" | "extra_large" => Some(Self::ExtraLargeIcons),
            "jumbo" => Some(Self::JumboIcons),
            _ => None,
        }
    }
}

/// Details view columns matching Windows Explorer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Col {
    Name,
    Date,
    DateCreated,
    DateModified,
    DateAccessed,
    Type,
    Size,
    Dimensions,
    Attributes,
}

impl Col {
    /// All user-toggleable columns after `Name`, in display order.
    pub const OPTIONAL: [Col; 8] = [
        Self::Date,
        Self::DateCreated,
        Self::DateModified,
        Self::DateAccessed,
        Self::Type,
        Self::Size,
        Self::Dimensions,
        Self::Attributes,
    ];

    pub fn default_cols() -> Vec<Col> {
        vec![Self::DateModified, Self::Type, Self::Size]
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Name => t!("Имя", "Name", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre"),
            Self::Date => t!("Дата", "Date", ja: "日付", pt: "Data", zh: "日期", es: "Fecha"),
            Self::DateCreated => t!("Дата создания", "Date created", ja: "作成日時", pt: "Data de criação", zh: "创建日期", es: "Fecha de creación"),
            Self::DateModified => t!("Дата изменения", "Date modified", ja: "更新日時", pt: "Data de modificação", zh: "修改日期", es: "Fecha de modificación"),
            Self::DateAccessed => t!("Дата открытия", "Date accessed", ja: "アクセス日時", pt: "Data de acesso", zh: "访问日期", es: "Fecha de acceso"),
            Self::Type => t!("Тип", "Type", ja: "種類", pt: "Tipo", zh: "类型", es: "Tipo"),
            Self::Size => t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño"),
            Self::Dimensions => t!("Размеры", "Dimensions", ja: "大きさ", pt: "Dimensões", zh: "尺寸", es: "Dimensiones"),
            Self::Attributes => t!("Атрибуты", "Attributes", ja: "属性", pt: "Atributos", zh: "属性", es: "Atributos"),
        }
    }

    pub fn default_width(self) -> i32 {
        match self {
            Self::Name => 360,
            Self::Date | Self::DateCreated | Self::DateModified | Self::DateAccessed => 152,
            Self::Type => 140,
            Self::Size => 96,
            Self::Dimensions => 112,
            Self::Attributes => 84,
        }
    }

    pub fn right_aligned(self) -> bool {
        matches!(self, Self::Size | Self::Dimensions)
    }

    pub fn id(self) -> usize {
        match self {
            Self::Name => 0,
            Self::DateModified => 1,
            Self::Type => 2,
            Self::Size => 3,
            Self::Date => 4,
            Self::DateCreated => 5,
            Self::DateAccessed => 6,
            Self::Dimensions => 7,
            Self::Attributes => 8,
        }
    }

    pub fn from_id(id: usize) -> Self {
        match id {
            1 => Self::DateModified,
            2 => Self::Type,
            3 => Self::Size,
            4 => Self::Date,
            5 => Self::DateCreated,
            6 => Self::DateAccessed,
            7 => Self::Dimensions,
            8 => Self::Attributes,
            _ => Self::Name,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Date => "date",
            Self::DateCreated => "created",
            Self::DateModified => "modified",
            Self::DateAccessed => "accessed",
            Self::Type => "type",
            Self::Size => "size",
            Self::Dimensions => "dimensions",
            Self::Attributes => "attributes",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "name" => Some(Self::Name),
            "date" => Some(Self::Date),
            "created" => Some(Self::DateCreated),
            "modified" => Some(Self::DateModified),
            "accessed" => Some(Self::DateAccessed),
            "type" => Some(Self::Type),
            "size" => Some(Self::Size),
            "dimensions" | "dims" => Some(Self::Dimensions),
            "attributes" | "attrs" => Some(Self::Attributes),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Density {
    Compact,
    Normal,
    Comfortable,
}

impl Density {
    pub fn row_h(self) -> i32 {
        match self {
            Self::Compact => 28,
            Self::Normal => 36,
            Self::Comfortable => 44,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => t!("Компактная", "Compact", ja: "コンパクト", pt: "Compacta", zh: "紧凑", es: "Compacta"),
            Self::Normal => t!("Обычная", "Normal", ja: "標準", pt: "Normal", zh: "标准", es: "Normal"),
            Self::Comfortable => t!("Просторная", "Comfortable", ja: "ゆったり", pt: "Confortável", zh: "宽松", es: "Amplia"),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Normal => "normal",
            Self::Comfortable => "comfortable",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "compact" => Some(Self::Compact),
            "normal" => Some(Self::Normal),
            "comfortable" => Some(Self::Comfortable),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub view: ViewMode,
    pub cols: Vec<Col>,
    pub use_inter: bool,
    pub smooth_scroll: bool,
    pub anim_folder: bool,
    pub anim_tab: bool,
    pub zebra: bool,
    pub enhanced_hover: bool,
    pub density: Density,
    pub custom_icons: bool,
    pub pinned_folder_icons: bool,
    pub folder_sizes_ssd: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            view: ViewMode::Details,
            cols: Col::default_cols(),
            use_inter: false,
            smooth_scroll: false,
            anim_folder: false,
            anim_tab: false,
            zebra: false,
            enhanced_hover: false,
            density: Density::Normal,
            custom_icons: true,
            pinned_folder_icons: true,
            folder_sizes_ssd: true,
        }
    }
}

impl Config {
    pub fn has_col(&self, c: Col) -> bool {
        self.cols.contains(&c)
    }

    /// Toggles `c` while keeping the canonical Windows Explorer column order (`Col::OPTIONAL`).
    pub fn toggle_col(&mut self, c: Col) {
        if c == Col::Name {
            return;
        }
        if let Some(i) = self.cols.iter().position(|&x| x == c) {
            self.cols.remove(i);
        } else {
            self.cols.push(c);
            self.cols.sort_by_key(|x| Col::OPTIONAL.iter().position(|o| o == x).unwrap_or(usize::MAX));
        }
    }
}

pub fn parse(s: &str) -> Config {
    let mut cfg = Config::default();
    let b = |v: &str| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on");
    for line in s.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "view" => {
                if let Some(m) = ViewMode::parse(v) {
                    cfg.view = m;
                }
            }
            "cols" => {
                let mut cols: Vec<Col> = v
                    .split(',')
                    .filter_map(Col::parse)
                    .filter(|&c| c != Col::Name)
                    .collect();
                cols.sort_by_key(|x| Col::OPTIONAL.iter().position(|o| o == x).unwrap_or(usize::MAX));
                cols.dedup();
                cfg.cols = cols;
            }
            "use_inter" => cfg.use_inter = b(v),
            "smooth_scroll" => cfg.smooth_scroll = b(v),
            "anim_folder" => cfg.anim_folder = b(v),
            "anim_tab" => cfg.anim_tab = b(v),
            "zebra" => cfg.zebra = b(v),
            "enhanced_hover" => cfg.enhanced_hover = b(v),
            "density" => {
                if let Some(d) = Density::parse(v) {
                    cfg.density = d;
                }
            }
            "custom_icons" => cfg.custom_icons = b(v),
            "pinned_folder_icons" => cfg.pinned_folder_icons = b(v),
            "folder_sizes_ssd" => cfg.folder_sizes_ssd = b(v),
            _ => {}
        }
    }
    cfg
}

pub fn format(cfg: &Config) -> String {
    let flag = |v: bool| if v { "1" } else { "0" };
    let cols = cfg.cols.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(",");
    format!(
        "view={}\ncols={cols}\nuse_inter={}\nsmooth_scroll={}\nanim_folder={}\nanim_tab={}\nzebra={}\nenhanced_hover={}\ndensity={}\ncustom_icons={}\npinned_folder_icons={}\nfolder_sizes_ssd={}\n",
        cfg.view.as_str(),
        flag(cfg.use_inter),
        flag(cfg.smooth_scroll),
        flag(cfg.anim_folder),
        flag(cfg.anim_tab),
        flag(cfg.zebra),
        flag(cfg.enhanced_hover),
        cfg.density.as_str(),
        flag(cfg.custom_icons),
        flag(cfg.pinned_folder_icons),
        flag(cfg.folder_sizes_ssd),
    )
}

fn cfg_file() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::FOLDERID_RoamingAppData;
    crate::sh::known_dir(&FOLDERID_RoamingAppData)
        .or_else(|| env::var_os("APPDATA").map(PathBuf::from))
        .map(|d| d.join("WinRust").join("rust-explorer.cfg"))
}

static STATE: OnceLock<RwLock<Config>> = OnceLock::new();
static USE_INTER: AtomicBool = AtomicBool::new(false);

fn store() -> &'static RwLock<Config> {
    STATE.get_or_init(|| {
        let cfg = cfg_file()
            .and_then(|f| fs::read_to_string(f).ok())
            .map(|s| parse(&s))
            .unwrap_or_default();
        USE_INTER.store(cfg.use_inter, Ordering::Relaxed);
        RwLock::new(cfg)
    })
}

pub fn use_inter() -> bool {
    if STATE.get().is_none() {
        let _ = store();
    }
    USE_INTER.load(Ordering::Relaxed)
}

pub fn get() -> Config {
    store().read().map(|g| g.clone()).unwrap_or_default()
}

pub fn save(cfg: &Config) {
    if let Some(f) = cfg_file() {
        if let Some(d) = f.parent() {
            let _ = fs::create_dir_all(d);
        }
        let _ = fs::write(f, format(cfg));
    }
}

pub fn update(f: impl FnOnce(&mut Config)) -> Config {
    let mut g = store().write().unwrap_or_else(|e| e.into_inner());
    f(&mut g);
    USE_INTER.store(g.use_inter, Ordering::Relaxed);
    save(&g);
    g.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_strictly_sober() {
        let c = Config::default();
        assert_eq!(c.view, ViewMode::Details);
        assert_eq!(c.cols, vec![Col::DateModified, Col::Type, Col::Size]);
        assert!(!c.use_inter);
        assert!(!c.smooth_scroll);
        assert!(!c.anim_folder);
        assert!(!c.anim_tab);
        assert!(!c.zebra);
        assert!(!c.enhanced_hover);
        assert_eq!(c.density, Density::Normal);
        assert!(c.custom_icons);
        assert!(c.pinned_folder_icons);
        assert!(c.folder_sizes_ssd);
    }

    #[test]
    fn round_trip_preserves_every_setting() {
        let c = Config {
            view: ViewMode::JumboIcons,
            cols: vec![Col::Date, Col::DateCreated, Col::Dimensions, Col::Attributes],
            use_inter: true,
            smooth_scroll: true,
            anim_folder: true,
            anim_tab: true,
            zebra: true,
            enhanced_hover: true,
            density: Density::Comfortable,
            custom_icons: false,
            pinned_folder_icons: false,
            folder_sizes_ssd: false,
        };
        let s = format(&c);
        assert_eq!(parse(&s), c);
    }

    #[test]
    fn view_mode_steps_cleanly_across_all_sizes() {
        let mut v = ViewMode::Details;
        assert_eq!(v.step(-1), ViewMode::Details);
        for expected in [
            ViewMode::List,
            ViewMode::Tiles,
            ViewMode::SmallIcons,
            ViewMode::MediumIcons,
            ViewMode::LargeIcons,
            ViewMode::ExtraLargeIcons,
            ViewMode::JumboIcons,
            ViewMode::JumboIcons,
        ] {
            v = v.step(1);
            assert_eq!(v, expected);
        }
        assert_eq!(ViewMode::JumboIcons.icon_px(), 256);
    }

    #[test]
    fn toggling_columns_keeps_canonical_order() {
        let mut c = Config::default();
        c.toggle_col(Col::Date);
        c.toggle_col(Col::Dimensions);
        assert_eq!(c.cols, vec![Col::Date, Col::DateModified, Col::Type, Col::Size, Col::Dimensions]);
        c.toggle_col(Col::DateModified);
        assert_eq!(c.cols, vec![Col::Date, Col::Type, Col::Size, Col::Dimensions]);
    }
}
