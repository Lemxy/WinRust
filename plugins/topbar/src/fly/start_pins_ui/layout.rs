//! Start menu viewport geometry, pin grid layout, and scroll clamping.

use super::*;

pub(in crate::fly) fn start_vp_bottom() -> i32 {
    start_h() - foot()
}

pub(super) fn start_vp_h() -> i32 {
    (start_vp_bottom() - list_y()).max(1)
}

pub(in crate::fly) fn max_scroll_y(content_h: i32) -> i32 {
    (content_h - start_vp_h()).max(0)
}

pub(super) fn all_grid() -> bool {
    crate::opt(crate::Opt::StartGrid) != 0 && QUERY.with_borrow(|q| q.is_empty())
}

pub(in crate::fly) fn visible_pin_count(query_empty: bool) -> usize {
    let pin_count = if query_empty { lock_pins().items.len() } else { 0 };
    crate::start_pins::visible_pin_count_for(crate::opt(crate::Opt::NoStartPins), crate::opt(crate::Opt::StartPinnedOnly), query_empty, pin_count)
}

/// Apps listed under an expanded Start folder shift right by half a Start list icon, so the folder reads as their parent.
fn folder_indent() -> i32 {
    (START_LIST_ICON_PX / 2).max(1)
}

// Keep the six columns aligned with Pinned and the optional All grid, even for one shortcut.
fn recent_column(w: i32, idx: usize) -> (i32, i32) {
    let pad = (w / 4).clamp(0, 12);
    let span = (w - 2 * pad).max(0);
    let edge = |i| pad + span * i as i32 / GRID_COLS as i32;
    (edge(idx), edge(idx + 1))
}

pub(super) fn recent_horizontal(cur: usize, first: usize, size: usize, right: bool) -> usize {
    if right { (cur + 1).min(first + size - 1) } else { cur.saturating_sub(1).max(first) }
}

pub(super) struct StartLayoutInput<'a> {
    pub(super) w: i32,
    pub(super) query_empty: bool,
    pub(super) pinned_only: bool,
    pub(super) grid_all: bool,
    pub(super) pin_count: usize,
    pub(super) recent_count: usize,
    pub(super) horizontal_recent: bool,
    pub(super) app_count: usize,
    pub(super) indent: i32,
    pub(super) all_entries: &'a [all_list::AllListEntry<'a>],
}

/// Pure section/node builder for Start's scrollable page in logical px relative to `list_y()`.
/// Returns `(nodes, content_h, effective_recent_count, effective_app_count, all_cols)`.
pub(super) fn build_start_nodes(inp: &StartLayoutInput<'_>) -> (Vec<StartNode>, i32, usize, usize, usize) {
    let suppress_all = inp.query_empty && inp.pinned_only;
    let recent_count = if suppress_all { 0 } else { inp.recent_count };
    let app_count = if suppress_all { 0 } else { inp.app_count };
    let mut nodes = Vec::with_capacity(inp.pin_count + app_count + 32);
    let mut y = 0;

    if inp.query_empty && inp.pin_count > 0 {
        nodes.push(StartNode::SectionHeader {
            text: t!(
                "Закреплённые",
                "Pinned", ar: "المثبتة",
                ja: "ピン留め済み",
                pt: "Fixados",
                zh: "已固定",
                cs: "Připnuto",
                es: "Anclados",
                de: "Angeheftet",
                fr: "Épinglés",
                tr: "Sabitlenenler",
                tw: "已釘選",
                ko: "고정됨", uk: "Закріплені"
            ),
            top: y,
            bottom: y + START_HEADER_H,
        });
        y += START_HEADER_H;
        let cw = (inp.w - 24) / GRID_COLS as i32;
        for idx in 0..inp.pin_count {
            let (c, row) = ((idx % GRID_COLS) as i32, (idx / GRID_COLS) as i32);
            nodes.push(StartNode::PinTile {
                idx,
                left: 12 + c * cw,
                top: y + row * PIN_H,
                right: 12 + (c + 1) * cw,
                bottom: y + (row + 1) * PIN_H,
            });
        }
        let pin_rows = inp.pin_count.div_ceil(GRID_COLS) as i32;
        y += pin_rows * PIN_H;
        if !suppress_all {
            y += SECTION_GAP;
        }
    }

    if suppress_all {
        return (nodes, y, 0, 0, 0);
    }

    if recent_count > 0 {
        nodes.push(StartNode::SectionHeader {
            text: t!("Недавние", "Recent", ar: "الأخيرة", zh: "最近使用", es: "Recientes", tw: "最近使用", uk: "Нещодавні", fr: "Récentes", de: "Zuletzt verwendet", tr: "Son kullanılanlar"),
            top: y,
            bottom: y + START_HEADER_H,
        });
        y += START_HEADER_H;
        for idx in 0..recent_count {
            let (left, right, height) = if inp.horizontal_recent {
                let (left, right) = recent_column(inp.w, idx);
                (left, right, RECENT_H)
            } else {
                (12, inp.w - 12, LIST_H)
            };
            nodes.push(StartNode::AppRow { idx, left, top: y, right, bottom: y + height, tile: inp.horizontal_recent });
            if !inp.horizontal_recent {
                y += height;
            }
        }
        if inp.horizontal_recent {
            y += RECENT_H;
        }
        y += SECTION_GAP;
    }

    if inp.query_empty {
        nodes.push(StartNode::SectionHeader {
            text: t!(
                "Все",
                "All", ar: "الكل",
                ja: "すべて",
                pt: "Todos",
                zh: "全部",
                cs: "Vše",
                es: "Todo",
                de: "Alle",
                fr: "Tout",
                tr: "Tümü",
                tw: "全部",
                ko: "모두", uk: "Усі"
            ),
            top: y,
            bottom: y + START_HEADER_H,
        });
        y += START_HEADER_H;
    }

    let all_cols = if inp.grid_all {
        let cw = (inp.w - 24) / GRID_COLS as i32;
        for idx in recent_count..app_count {
            let i = idx - recent_count;
            let (c, row) = ((i % GRID_COLS) as i32, (i / GRID_COLS) as i32);
            nodes.push(StartNode::AppRow {
                idx,
                left: 12 + c * cw,
                top: y + row * GRID_H,
                right: 12 + (c + 1) * cw,
                bottom: y + (row + 1) * GRID_H,
                tile: true,
            });
        }
        y += (app_count - recent_count).div_ceil(GRID_COLS) as i32 * GRID_H;
        GRID_COLS
    } else if inp.query_empty {
        let (next_y, cols) = all_list::layout_all_list(inp.all_entries, inp.w, y, inp.indent, &mut nodes);
        y = next_y;
        cols
    } else {
        for idx in 0..app_count {
            nodes.push(StartNode::AppRow { idx, left: 12, top: y, right: inp.w - 12, bottom: y + LIST_H, tile: false });
            y += LIST_H;
        }
        1
    };

    (nodes, y, recent_count, app_count, all_cols)
}

/// Unified vertical layout for Start's single scrollable page in logical px relative to `list_y()`.
pub(in crate::fly) fn start_layout(w: i32) -> StartLayout {
    let query_empty = QUERY.with_borrow(|q| q.is_empty());
    let pinned_only = crate::start_pinned_only();
    let grid_all = all_grid();
    let pin_count = visible_pin_count(query_empty);
    let f = filtered();
    let recent_count = SEG.get().n;
    let horizontal_recent = crate::start_recent_layout() == crate::StartRecentLayout::Horizontal;
    let app_count = f.len();
    let indent = folder_indent();
    let apps = (!pinned_only && query_empty && !grid_all).then(lock_apps);
    let open_folder = if apps.is_some() { lock_open_group().clone() } else { String::new() };
    let entries: Vec<all_list::AllListEntry<'_>> = match &apps {
        Some(apps) => f
            .iter()
            .enumerate()
            .skip(recent_count)
            .map(|(idx, &ai)| {
                let (name, child) = apps
                    .get(ai)
                    .map_or(("", false), |app| (app.name.as_str(), is_open_folder_child(app, &open_folder)));
                all_list::AllListEntry { idx, name, is_open_folder_child: child }
            })
            .collect(),
        None => Vec::new(),
    };
    let (nodes, content_h, recent_count, app_count, all_cols) = build_start_nodes(&StartLayoutInput {
        w,
        query_empty,
        pinned_only,
        grid_all,
        pin_count,
        recent_count,
        horizontal_recent,
        app_count,
        indent,
        all_entries: &entries,
    });
    StartLayout { nodes, filtered: f, content_h, pin_count, recent_count, horizontal_recent, app_count, all_cols }
}

pub(in crate::fly) fn start_node_rect(left: i32, top: i32, right: i32, bottom: i32, scroll_y: i32) -> RECT {
    let dy = list_y() - scroll_y;
    r(left, top + dy, right, bottom + dy)
}

pub(in crate::fly) fn clip_to_vp(rc: RECT) -> Option<RECT> {
    let top = rc.top.max(sc(list_y()));
    let bottom = rc.bottom.min(sc(start_vp_bottom()));
    if bottom > top { Some(RECT { top, bottom, ..rc }) } else { None }
}

pub(super) fn pin_tile_rect(w: i32, idx: usize) -> Option<RECT> {
    let sy = SCROLL_Y.get();
    start_layout(w).nodes.into_iter().find_map(|n| match n {
        StartNode::PinTile { idx: i, left, top, right, bottom } if i == idx => Some(start_node_rect(left, top, right, bottom, sy)),
        _ => None,
    })
}

pub(in crate::fly) fn clamp_start_scroll(w: i32) {
    if crate::start_win7() {
        let (_, total) = win7_rows();
        SCROLL_Y.set(SCROLL_Y.get().clamp(0, win7_max_scroll()));
        SEL.set(SEL.get().min(total.saturating_sub(1)));
        return;
    }
    let layout = start_layout(w);
    let max_y = max_scroll_y(layout.content_h);
    SCROLL_Y.set(SCROLL_Y.get().clamp(0, max_y));
    let total = layout.pin_count + layout.app_count;
    SEL.set(SEL.get().min(total.saturating_sub(1)));
}


#[cfg(test)]
mod recent_tiles_tests {
    use super::*;

    #[test]
    fn six_columns_fill_one_row_without_overflow_at_normal_and_narrow_widths() {
        for w in [560, 320, 185, 80] {
            let cols = (0..GRID_COLS).map(|i| recent_column(w, i)).collect::<Vec<_>>();
            assert!(cols.iter().all(|&(left, right)| 0 <= left && left < right && right <= w));
            assert!(cols.windows(2).all(|a| a[0].1 == a[1].0));
            assert_eq!(cols[0].0, w - cols[GRID_COLS - 1].1);
        }
        const { assert!(RECENT_H < 2 * LIST_H) };
    }

    #[test]
    fn horizontal_recent_navigation_stays_in_the_row_after_pins() {
        assert_eq!(recent_horizontal(3, 3, 2, false), 3);
        assert_eq!(recent_horizontal(3, 3, 2, true), 4);
        assert_eq!(recent_horizontal(4, 3, 2, true), 4);
        assert_eq!(recent_horizontal(4, 3, 2, false), 3);
        assert_eq!(recent_horizontal(0, 0, 1, true), 0);
    }

    #[test]
    fn pinned_only_omits_all_recent_and_letter_headers_while_preserving_pin_order_and_search() {
        use super::all_list::{AllListEntry, NavDir, nav_items, next_start_sel, scroll_target_for_sel};
        let entries = [
            AllListEntry { idx: 2, name: "Alpha", is_open_folder_child: false },
            AllListEntry { idx: 3, name: "Bravo", is_open_folder_child: false },
            AllListEntry { idx: 4, name: "Zed", is_open_folder_child: false },
        ];

        // Baseline: pinned_only = false includes Pinned, Recent, All, LetterHeaders, and AppRows.
        let (normal_nodes, _, norm_recent, norm_apps, norm_cols) = build_start_nodes(&StartLayoutInput {
            w: 560,
            query_empty: true,
            pinned_only: false,
            grid_all: false,
            pin_count: 3,
            recent_count: 2,
            horizontal_recent: true,
            app_count: 5,
            indent: 12,
            all_entries: &entries,
        });
        assert_eq!((norm_recent, norm_apps, norm_cols), (2, 5, 2));
        assert!(normal_nodes.iter().any(|n| matches!(n, StartNode::LetterHeader { .. })));
        assert!(normal_nodes.iter().any(|n| matches!(n, StartNode::AppRow { .. })));
        assert_eq!(normal_nodes.iter().filter(|n| matches!(n, StartNode::SectionHeader { .. })).count(), 3);

        // Pinned-only ON with empty query: only Pinned section header + PinTiles 0..3 in exact order.
        for grid_all in [false, true] {
            let (po_nodes, po_h, po_recent, po_apps, po_cols) = build_start_nodes(&StartLayoutInput {
                w: 560,
                query_empty: true,
                pinned_only: true,
                grid_all,
                pin_count: 3,
                recent_count: 2,
                horizontal_recent: true,
                app_count: 5,
                indent: 12,
                all_entries: &entries,
            });
            assert_eq!((po_recent, po_apps, po_cols), (0, 0, 0));
            assert_eq!(po_h, START_HEADER_H + PIN_H);
            assert!(po_nodes.iter().all(|n| !matches!(n, StartNode::AppRow { .. } | StartNode::LetterHeader { .. })));
            assert_eq!(po_nodes.iter().filter(|n| matches!(n, StartNode::SectionHeader { .. })).count(), 1);
            let pin_indices: Vec<usize> = po_nodes.iter().filter_map(|n| match *n {
                StartNode::PinTile { idx, .. } => Some(idx),
                _ => None,
            }).collect();
            assert_eq!(pin_indices, vec![0, 1, 2]);
        }

        // Pinned-only ON with non-empty search query: search results still appear normally, pins stay hidden.
        let (search_nodes, search_h, s_recent, s_apps, s_cols) = build_start_nodes(&StartLayoutInput {
            w: 560,
            query_empty: false,
            pinned_only: true,
            grid_all: false,
            pin_count: 0,
            recent_count: 0,
            horizontal_recent: false,
            app_count: 3,
            indent: 12,
            all_entries: &[],
        });
        assert_eq!((s_recent, s_apps, s_cols), (0, 3, 1));
        assert_eq!(search_h, 3 * LIST_H);
        assert!(search_nodes.iter().all(|n| matches!(n, StartNode::AppRow { tile: false, .. })));
        assert_eq!(search_nodes.len(), 3);

        // Pinned-only ON with 0 pinned items: empty nodes, zero height, navigation and scrolling never panic.
        let (empty_nodes, empty_h, e_recent, e_apps, e_cols) = build_start_nodes(&StartLayoutInput {
            w: 560,
            query_empty: true,
            pinned_only: true,
            grid_all: false,
            pin_count: 0,
            recent_count: 2,
            horizontal_recent: false,
            app_count: 5,
            indent: 12,
            all_entries: &entries,
        });
        assert!(empty_nodes.is_empty());
        assert_eq!((empty_h, e_recent, e_apps, e_cols), (0, 0, 0, 0));
        let empty_nav = nav_items(&empty_nodes, 0);
        assert!(empty_nav.is_empty());
        for dir in [NavDir::Up, NavDir::Down, NavDir::Left, NavDir::Right] {
            assert_eq!(next_start_sel(&empty_nav, 0, dir, 0, 0, false, 0), None);
        }
        assert_eq!(scroll_target_for_sel(&empty_nodes, 0, 0, 0, 300, empty_h), 0);

        // Multi-row pinned-only navigation stays within pins and scrolls cleanly.
        let (multi_nodes, multi_h, _, _, _) = build_start_nodes(&StartLayoutInput {
            w: 560,
            query_empty: true,
            pinned_only: true,
            grid_all: false,
            pin_count: 8,
            recent_count: 0,
            horizontal_recent: false,
            app_count: 0,
            indent: 12,
            all_entries: &[],
        });
        assert_eq!(multi_h, START_HEADER_H + 2 * PIN_H);
        let nav = nav_items(&multi_nodes, 8);
        assert_eq!(nav.len(), 8);
        assert_eq!(next_start_sel(&nav, 0, NavDir::Right, 8, 0, false, 0), Some(1));
        assert_eq!(next_start_sel(&nav, 0, NavDir::Left, 8, 0, false, 0), Some(0));
        assert_eq!(next_start_sel(&nav, 1, NavDir::Down, 8, 0, false, 0), Some(7));
        assert_eq!(next_start_sel(&nav, 7, NavDir::Right, 8, 0, false, 0), Some(7));
        assert_eq!(next_start_sel(&nav, 7, NavDir::Down, 8, 0, false, 0), Some(7));
        assert_eq!(next_start_sel(&nav, 7, NavDir::Up, 8, 0, false, 0), Some(1));
        assert_eq!(scroll_target_for_sel(&multi_nodes, 8, 7, 0, 120, multi_h), multi_h - 120);
        assert_eq!(scroll_target_for_sel(&multi_nodes, 8, 0, multi_h - 120, 120, multi_h), 0);
    }
}
