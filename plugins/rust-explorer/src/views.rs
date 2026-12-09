use super::*;

const FOLDER_VIEWS: &str = r"HKCU\Software\WinRust\Explorer\Views";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    ExtraLarge, Large, Medium, Small, List, Details, Content, Compact,
}

impl View {
    pub const ALL: [Self; 8] = [Self::ExtraLarge, Self::Large, Self::Medium, Self::Small,
        Self::List, Self::Details, Self::Content, Self::Compact];

    fn id(self) -> &'static str {
        match self {
            Self::ExtraLarge => "extra-large", Self::Large => "large", Self::Medium => "medium", Self::Small => "small",
            Self::List => "list", Self::Details => "details", Self::Content => "content", Self::Compact => "compact",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ExtraLarge => t!("Огромные значки", "Extra large icons", ja: "特大アイコン", pt: "Ícones extra grandes", zh: "超大图标"),
            Self::Large => t!("Крупные значки", "Large icons", ja: "大アイコン", pt: "Ícones grandes", zh: "大图标"),
            Self::Medium => t!("Обычные значки", "Medium icons", ja: "中アイコン", pt: "Ícones médios", zh: "中等图标"),
            Self::Small => t!("Мелкие значки", "Small icons", ja: "小アイコン", pt: "Ícones pequenos", zh: "小图标"),
            Self::List => t!("Список", "List", ja: "一覧", pt: "Lista", zh: "列表"),
            Self::Details => t!("Таблица", "Details", ja: "詳細", pt: "Detalhes", zh: "详细信息"),
            Self::Content => t!("Содержимое", "Content", ja: "コンテンツ", pt: "Conteúdo", zh: "内容"),
            Self::Compact => t!("Компактная таблица", "Compact details", ja: "コンパクト詳細", pt: "Detalhes compactos", zh: "紧凑详细信息"),
        }
    }

    pub fn native(self) -> usize {
        match self {
            Self::ExtraLarge | Self::Large | Self::Medium => LV_VIEW_ICON as usize,
            Self::Small => LV_VIEW_SMALLICON as usize,
            Self::List => LV_VIEW_LIST as usize,
            Self::Details | Self::Content | Self::Compact => LV_VIEW_DETAILS as usize,
        }
    }

    pub fn thumbnail(self) -> Option<i32> {
        match self {
            Self::ExtraLarge => Some(160), Self::Large => Some(96), Self::Medium => Some(56),
            _ => None,
        }
    }

    pub fn row_height(self) -> Option<i32> {
        match self {
            Self::Details => Some(ui::ROW_H), Self::Content => Some(58), Self::Compact => Some(24),
            _ => None,
        }
    }

    pub fn shows_groups(self) -> bool { self.row_height().is_some() }

    pub fn stored(gallery: bool) -> Self {
        let value = fs::read_to_string(view_file(gallery)).ok();
        Self::ALL.into_iter().find(|v| value.as_deref() == Some(v.id()))
            .unwrap_or(if gallery { Self::Large } else { Self::Details })
    }

    pub fn save(self, gallery: bool) {
        let file = view_file(gallery);
        if let Some(parent) = file.parent() { let _ = fs::create_dir_all(parent); }
        let _ = fs::write(file, self.id());
    }

    pub fn for_folder(path: &Path) -> Option<Self> {
        let name = path.to_str()?;
        let value = winrust_common::reg::get_dword(FOLDER_VIEWS, name)?;
        Self::ALL.get(value as usize).copied()
    }

    pub fn save_for_folder(self, path: &Path) {
        if let Some(name) = path.to_str()
            && let Some(index) = Self::ALL.iter().position(|view| *view == self)
        {
            let _ = winrust_common::reg::set_dword(FOLDER_VIEWS, name, index as u32);
        }
    }
}

fn view_file(gallery: bool) -> PathBuf {
    locations::state_file(if gallery { "explorer-gallery-view.txt" } else { "explorer-view.txt" })
}

pub fn extensions_marker() -> PathBuf { locations::state_file("explorer-hide-extensions") }
pub fn system_marker() -> PathBuf { locations::state_file("explorer-show-system-items") }

pub fn hidden(attributes: u32) -> bool {
    let hidden = attributes & 2 != 0;
    let system = attributes & 4 != 0;
    if desk() { hidden } else {
        (hidden && !SHOW_HIDDEN.load(Relaxed)) || (system && !SHOW_SYSTEM.load(Relaxed))
    }
}

pub fn display_name(name: &str, folder: bool, desktop: bool) -> String {
    if desktop { return shown_name(name, true); }
    let path = Path::new(name);
    if let Some(label) = locations::name(path) { return label; }
    let name = path.file_name().map_or_else(|| name.to_string(), |value| value.to_string_lossy().into_owned());
    if folder || !HIDE_EXTENSIONS.load(Relaxed) { return name; }
    Path::new(&name).file_stem().map_or_else(|| name.clone(), |s| s.to_string_lossy().into_owned())
}
