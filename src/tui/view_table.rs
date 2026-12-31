// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX16 table view: the default tabular process view (PID,
//! CGROUP, CPU%, RUNTIME(ms), WAIT(ms), RSS, STATE, COMM) painted
//! onto the diff grid through the display-width line layer. Every
//! column has an explicit cell width and a fixed landing column -
//! a wider value clips with a `>` marker and never overlaps the
//! next column, a shorter value pads with spaces, so a number
//! shrinking from `100.0` to `1.0` erases its own stale digits.
//! Top-N = the viewport's row budget (the terminal's height
//! decides, no hardcoded page size); the scroll window rides
//! TuiState's scroll; the sort is the sibling law (CPU% desc,
//! tie PID asc - ZX18's comparator, shared with the tree).
//! Unknown values (no cgroup v2 path, schedstats off, no RSS
//! read) render as `-` - the honesty law, never a fabricated 0.

use super::SortKey;
use super::TuiState;
use super::line::Line;
use super::render::DiffGrid;

/// One table row's data (the view's input; the caller maps the
/// tick's StatRow + friends into this shape).
#[derive(Debug, Clone, PartialEq)]
pub struct TableRow {
    pub pid: u32,
    /// The task's cgroup v2 path; empty = not known (rendered `-`).
    pub cgroup: String,
    /// CPU% over the interval (one core caps at 100.0).
    pub cpu_pct: f64,
    /// CPU time of the interval, ms.
    pub runtime_ms: u64,
    /// Runqueue wait of the interval, ms; None = not measured
    /// (schedstats off) - rendered `-`, never a fabricated 0.
    pub wait_ms: Option<u64>,
    /// Current RSS; None = not read.
    pub rss_bytes: Option<u64>,
    /// The scheduler state letter; ' ' = unknown.
    pub state: char,
    pub name: String,
}

/// The ZX18 comparator (shared law): CPU% descending, tie PID
/// ascending - the stable sibling order.
pub fn sibling_sort(rows: &mut [TableRow]) {
    sibling_sort_by(rows, SortKey::Cpu);
}

/// The ZX18 comparator in the session's metric (the `s` key's
/// cycle): the metric descending, the ties to a total order (PID
/// ascending). An unread RSS or an unmeasured wait sorts below the
/// measured rows - never as a fabricated zero beside real ones.
pub fn sibling_sort_by(rows: &mut [TableRow], key: SortKey) {
    use std::cmp::Ordering;
    rows.sort_by(|a, b| {
        let by_metric = match key {
            SortKey::Cpu => b.cpu_pct.partial_cmp(&a.cpu_pct).unwrap_or(Ordering::Equal),
            SortKey::Mem => match (b.rss_bytes, a.rss_bytes) {
                (Some(y), Some(x)) => y.cmp(&x),
                (Some(_), None) => Ordering::Greater,
                (None, Some(_)) => Ordering::Less,
                (None, None) => Ordering::Equal,
            },
            SortKey::Time => b.runtime_ms.cmp(&a.runtime_ms),
            SortKey::Wait => match (b.wait_ms, a.wait_ms) {
                (Some(y), Some(x)) => y.cmp(&x),
                (Some(_), None) => Ordering::Greater,
                (None, Some(_)) => Ordering::Less,
                (None, None) => Ordering::Equal,
            },
        };
        by_metric.then(a.pid.cmp(&b.pid))
    });
}

/// One body column: the title (also the header's label), the
/// display-cell width, the alignment. Widths are fixed so every
/// row lands its value at the same cell (the alignment law).
pub struct Column {
    pub title: &'static str,
    pub width: usize,
    pub right: bool,
}

/// The body's column set for a terminal `cols` cells wide. Tiers:
/// at 100 columns everything paints (CGROUP 20, RSS, STATE); at
/// 70 columns RUNTIME(ms) and WAIT(ms) join the PID/CPU% core;
/// COMM always takes the remaining width. The gaps are one space
/// each.
pub fn columns_for(cols: usize) -> Vec<Column> {
    let mut v = vec![Column {
        title: "PID",
        width: 7,
        right: true,
    }];
    if cols >= 100 {
        v.push(Column {
            title: "CGROUP",
            width: 20,
            right: false,
        });
    }
    v.push(Column {
        title: "CPU%",
        width: 6,
        right: true,
    });
    if cols >= 70 {
        v.push(Column {
            title: "RUNTIME(ms)",
            width: 11,
            right: true,
        });
        v.push(Column {
            title: "WAIT(ms)",
            width: 8,
            right: true,
        });
    }
    if cols >= 100 {
        v.push(Column {
            title: "RSS",
            width: 8,
            right: true,
        });
        v.push(Column {
            title: "STATE",
            width: 5,
            right: false,
        });
    }
    v.push(Column {
        title: "COMM",
        width: 0, // the remaining width
        right: false,
    });
    v
}

/// One cell's text (the `-` where the truth is not known).
fn cell_text(row: &TableRow, col: &Column) -> String {
    match col.title {
        "PID" => row.pid.to_string(),
        "CGROUP" => {
            if row.cgroup.is_empty() {
                "-".to_string()
            } else {
                row.cgroup.clone()
            }
        }
        "CPU%" => format!("{:.1}", row.cpu_pct),
        "RUNTIME(ms)" => row.runtime_ms.to_string(),
        "WAIT(ms)" => row
            .wait_ms
            .map(|ms| ms.to_string())
            .unwrap_or_else(|| "-".to_string()),
        "RSS" => row
            .rss_bytes
            .map(crate::util::fmt_si_bytes)
            .unwrap_or_else(|| "-".to_string()),
        "STATE" => {
            if row.state == ' ' {
                "-".to_string()
            } else {
                row.state.to_string()
            }
        }
        _ => crate::util::comm_to_display(row.name.as_bytes()),
    }
}

/// One row as a full-width line (the caller pads to the grid's
/// width before landing it - the row-owned tail law).
pub fn table_line(row: &TableRow, cols: &[Column], total: usize) -> Line {
    let mut line = Line::new();
    let mut at = 0usize;
    for col in cols {
        if col.width == 0 {
            // COMM: whatever width is left, left-aligned.
            let rest = total.saturating_sub(at);
            if rest > 0 {
                line.set_column(at, &cell_text(row, col), rest, false, 0);
            }
            break;
        }
        line.set_column(at, &cell_text(row, col), col.width, col.right, 0);
        at += col.width + 1; // one space between columns
    }
    line
}

/// The column header as a full-width line; the title of the
/// column the session sorts by wears the accent style (the sort
/// marker - the tree view has no title row, the footer names the
/// metric there).
pub fn header_line(cols: &[Column], total: usize, sort: SortKey, accent_style: u8) -> Line {
    let mut line = Line::new();
    let mut at = 0usize;
    for col in cols {
        let style = if column_sort(col.title) == Some(sort) {
            accent_style
        } else {
            0
        };
        if col.width == 0 {
            let rest = total.saturating_sub(at);
            if rest > 0 {
                line.set_column(at, col.title, rest, false, style);
            }
            break;
        }
        line.set_column(at, col.title, col.width, col.right, style);
        at += col.width + 1;
    }
    line
}

/// The sort metric a column title carries (None: the column is not
/// a metric - PID, CGROUP, STATE).
fn column_sort(title: &str) -> Option<SortKey> {
    match title {
        "CPU%" => Some(SortKey::Cpu),
        "RSS" => Some(SortKey::Mem),
        "RUNTIME(ms)" => Some(SortKey::Time),
        "WAIT(ms)" => Some(SortKey::Wait),
        _ => None,
    }
}

/// Paint the table view into the grid: the column header on the
/// body's first row, the data window (top-N by the viewport
/// height, scrolled by TuiState.scroll) below it. The budget is
/// the body minus the table's OWN header line and the frame's
/// reserved footer row - the last data row never lands on the
/// footer (night-cosmic-engine). The caller flushes.
pub fn paint_table(grid: &mut DiffGrid, state: &TuiState, rows: &[TableRow], accent_style: u8) {
    let cols = columns_for(state.cols);
    let data_budget = state.rows.saturating_sub(2);
    let max_start = rows.len().saturating_sub(data_budget);
    let start = state.scroll.min(max_start);
    let end = (start + data_budget).min(rows.len());

    let mut header = header_line(&cols, state.cols, state.sort, accent_style);
    header.pad_to(state.cols, 0);
    grid.put_line(state.row_base, state.col_base, &header);
    for (i, row) in rows[start..end].iter().enumerate() {
        let mut line = table_line(row, &cols, state.cols);
        line.pad_to(state.cols, 0);
        grid.put_line(state.row_base + 1 + i, state.col_base, &line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // NON_LATIN_FIXTURE: a CJK comm proves the metric columns follow display width, not char count

    fn row(pid: u32, cpu: f64) -> TableRow {
        TableRow {
            pid,
            cgroup: String::new(),
            cpu_pct: cpu,
            runtime_ms: 0,
            wait_ms: None,
            rss_bytes: None,
            state: ' ',
            name: "proc".into(),
        }
    }

    /// Top-N follows the terminal height minus the table's own
    /// reservations (its header line, the frame's footer row):
    /// 80x24 shows 22 data rows, 300x100 shows 98, 1x1 shows none
    /// (header only).
    #[test]
    fn top_n_is_the_viewport_height() {
        let rows: Vec<TableRow> = (0..500).map(|i| row(i, 1.0)).collect();
        let mut grid = DiffGrid::new(24, 80);
        paint_table(&mut grid, &TuiState::new(24, 80), &rows, 0);
        let _ = grid.flush();
        // 22 data rows painted: grid rows 1..=22 carry pids 0..=21.
        assert!(grid.painted_row(1).contains("0"), "pid 0 on data row 1");
        assert!(
            grid.painted_row(22).contains("21"),
            "pid 21 on the last data row"
        );
        assert!(
            !grid.painted_row(23).contains("22"),
            "no data row rides past the reserved footer row"
        );

        let mut grid = DiffGrid::new(100, 300);
        paint_table(&mut grid, &TuiState::new(100, 300), &rows, 0);
        let _ = grid.flush();
        assert!(
            grid.painted_row(98).contains("97"),
            "300x100 shows 98 data rows"
        );
    }

    /// The ZX18 law: hot bubbles up, ties break by PID asc.
    #[test]
    fn sibling_sort_hot_first_ties_by_pid() {
        let mut rows = vec![row(3, 0.5), row(1, 9.0), row(2, 0.5), row(7, 42.0)];
        sibling_sort(&mut rows);
        let pids: Vec<u32> = rows.iter().map(|r| r.pid).collect();
        assert_eq!(
            pids,
            vec![7, 1, 2, 3],
            "42% first, then 9%, ties 2 before 3"
        );
    }

    /// The scroll window: scrolling to the bottom shows the last
    /// rows, never past the end.
    #[test]
    fn scroll_window_shows_the_tail() {
        let rows: Vec<TableRow> = (0..100).map(|i| row(i, 1.0)).collect();
        let mut state = TuiState::new(24, 80);
        state.scroll = 90; // clamps to 78 (100 rows - 22 budget)
        let mut grid = DiffGrid::new(24, 80);
        paint_table(&mut grid, &state, &rows, 0);
        let _ = grid.flush();
        assert!(
            grid.painted_row(22).contains("99"),
            "the last data row shows pid 99"
        );
    }

    /// A shrinking value erases its stale digits: the fixed
    /// column width means `100.0` -> `1.0` paints the pad spaces
    /// over the old cells (the ghosting fix).
    #[test]
    fn a_shrinking_value_erases_its_stale_digits() {
        let mut hot = row(1, 100.0);
        hot.cpu_pct = 100.0;
        let cool = row(1, 1.0);
        let cols = columns_for(80);
        let mut grid = DiffGrid::new(2, 80);
        let mut line = table_line(&hot, &cols, 80);
        line.pad_to(80, 0);
        grid.put_line(1, 0, &line);
        let _ = grid.flush();
        grid.clear_all();
        let mut line = table_line(&cool, &cols, 80);
        line.pad_to(80, 0);
        grid.put_line(1, 0, &line);
        let out = grid.flush();
        assert_eq!(
            out.matches('1').count(),
            2,
            "pid 1 and cpu 1.0, not 100.0's digits: {out:?}"
        );
        let cool_line = table_line(&cool, &cols, 80);
        let mut padded = cool_line.text();
        padded.push_str(&" ".repeat(80 - cool_line.width()));
        assert_eq!(grid.painted_row(1), padded);
    }

    /// A long comm clips with the `>` marker and the fixed
    /// columns of the NEXT row still land at the same cells (the
    /// two rows carry the same numbers, so their metric cells
    /// must be identical).
    #[test]
    fn a_long_comm_clips_and_the_columns_stay_aligned() {
        let mut wide = row(1, 12.3);
        wide.name =
            "a-very-long-task-name-that-must-clip-because-it-way-overflows-the-comm-column".into();
        let plain = row(2, 12.3);
        let cols = columns_for(120);
        // CPU% lands at PID(7) + 1 + CGROUP(20) + 1 = cell 29.
        let at = 29;
        let mut l1 = table_line(&wide, &cols, 120);
        l1.pad_to(120, 0);
        let mut l2 = table_line(&plain, &cols, 120);
        l2.pad_to(120, 0);
        assert_eq!(
            &l1.cells()[at..at + 6],
            &l2.cells()[at..at + 6],
            "the CPU% cells align across a clipped comm"
        );
        let comm = l1.text();
        assert!(comm.contains('>'), "the clip carries the marker");
        assert!(l1.width() <= 120, "the line never grows past the grid");
    }

    /// A wide comm does not shift the number columns: every
    /// row's metric cells land at the same indices (display
    /// width, not char count).
    #[test]
    fn a_wide_comm_does_not_shift_the_columns() {
        let mut cjk = row(1, 12.3);
        cjk.name = "中文程序".into();
        let ascii = row(2, 12.3);
        let cols = columns_for(120);
        let at = 29;
        let mut l1 = table_line(&cjk, &cols, 120);
        l1.pad_to(120, 0);
        let mut l2 = table_line(&ascii, &cols, 120);
        l2.pad_to(120, 0);
        assert_eq!(
            &l1.cells()[at..at + 6],
            &l2.cells()[at..at + 6],
            "CPU% lands at the same cells after a CJK comm"
        );
    }

    /// The unknowns render as `-`: no cgroup path, no wait
    /// measurement, no RSS, no state letter.
    #[test]
    fn unknowns_render_as_a_dash() {
        let r = row(3, 0.0);
        let cols = columns_for(120);
        let text = table_line(&r, &cols, 120).text();
        assert!(
            text.contains(" - "),
            "cgroup, wait, rss and state dash out: {text:?}"
        );
    }

    /// The sort law in the other metrics on the table: RSS with the
    /// unread value last, runtime, wait with the unmeasured last.
    #[test]
    fn sibling_sort_by_mem_time_and_wait() {
        let r = |pid: u32, cpu: f64, ms: u64, wait: Option<u64>, rss: Option<u64>| TableRow {
            pid,
            cgroup: String::new(),
            cpu_pct: cpu,
            runtime_ms: ms,
            wait_ms: wait,
            rss_bytes: rss,
            state: 'S',
            name: "p".into(),
        };
        let mut rows = vec![
            r(1, 9.0, 1, Some(1), Some(1)),
            r(2, 1.0, 2, None, None),
            r(3, 5.0, 3, Some(9), Some(9)),
        ];
        let pids = |rows: &[TableRow]| rows.iter().map(|r| r.pid).collect::<Vec<u32>>();
        sibling_sort_by(&mut rows, SortKey::Mem);
        assert_eq!(pids(&rows), vec![3, 1, 2], "mem, unread last");
        sibling_sort_by(&mut rows, SortKey::Time);
        assert_eq!(pids(&rows), vec![3, 2, 1], "runtime descending");
        sibling_sort_by(&mut rows, SortKey::Wait);
        assert_eq!(pids(&rows), vec![3, 1, 2], "wait, unmeasured last");
    }

    /// The sorted column's title wears the accent; every other
    /// title stays plain.
    #[test]
    fn the_sorted_column_title_wears_the_accent() {
        let cols = columns_for(120);
        let line = header_line(&cols, 120, SortKey::Mem, 7);
        let accented: String = line
            .cells()
            .iter()
            .filter(|(_, style)| *style == 7)
            .map(|(ch, _)| *ch)
            .collect();
        assert_eq!(accented, "RSS", "only the RSS title is accented");
        let line = header_line(&cols, 120, SortKey::Time, 7);
        let accented: String = line
            .cells()
            .iter()
            .filter(|(_, style)| *style == 7)
            .map(|(ch, _)| *ch)
            .collect();
        assert_eq!(accented, "RUNTIME(ms)", "time marks the runtime column");
    }
}
