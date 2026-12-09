use super::*;

pub const WIDTHS: [i32; 7] = [350, 160, 140, 96, 160, 244, 152];
const DEFAULT: usize = 0b1111;
static VISIBLE: AtomicUsize = AtomicUsize::new(DEFAULT);

fn file() -> PathBuf { locations::state_file("explorer-columns.txt") }

pub fn init() {
    if let Ok(value) = fs::read_to_string(file()) && let Ok(mask) = value.trim().parse::<usize>() {
        VISIBLE.store(mask | 1, Relaxed);
    }
}

pub fn enabled(index: usize) -> bool { VISIBLE.load(Relaxed) & (1 << index) != 0 }

pub fn toggle(index: usize) {
    if index == 0 || index >= WIDTHS.len() { return; }
    let mask = VISIBLE.fetch_xor(1 << index, Relaxed) ^ (1 << index);
    let file = file();
    if let Some(parent) = file.parent() { let _ = fs::create_dir_all(parent); }
    let _ = fs::write(file, mask.to_string());
    let list = ST.with_borrow(|s| s.list);
    put(list, LVM_SETCOLUMNWIDTH, index, if enabled(index) { ui::sc(WIDTHS[index]) as isize } else { 0 });
    unsafe { ui::fit_columns(list); InvalidateRect(list, ptr::null(), 0); }
}

pub fn label(col: usize) -> &'static str {
    match col {
        0 => t!("Имя", "Name", ja: "名前", pt: "Nome", zh: "名称"),
        1 => t!("Дата изменения", "Date modified", ja: "更新日時", pt: "Data de modificação", zh: "修改日期"),
        2 => t!("Тип", "Type", ja: "種類", pt: "Tipo", zh: "类型"),
        3 => t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小"),
        4 => t!("Дата создания", "Date created", ja: "作成日時", pt: "Data de criação", zh: "创建日期"),
        5 => t!("Расположение", "Location", ja: "場所", pt: "Local", zh: "位置"),
        _ => t!("Доступность", "Availability", ja: "可用性", pt: "Disponibilidade", zh: "可用性"),
    }
}

pub fn value(folder: &Path, row: &Row, col: usize) -> String {
    match col {
        0 => views::display_name(&row.name, row.dir, desk()),
        1 => date_text(row.time),
        2 => type_text(&row.name, row.dir),
        3 if row.dir && row.size == 0 => String::new(),
        3 => size_text(row.size),
        4 => date_text(row.created),
        5 => locations::row_path(folder, &row.name).parent().map_or_else(String::new, |p| p.to_string_lossy().into_owned()),
        _ => locations::cloud_status(&locations::row_path(folder, &row.name), row.attrs).unwrap_or_default().into(),
    }
}
