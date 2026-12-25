// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX16 table view: the default tabular process view (PID,
//! CGROUP, CPU%, WAIT, MEM, STATE, NAME) painted onto the diff
//! grid. Top-N = the viewport's row budget (the terminal's height
//! decides, no hardcoded page size); the scroll window rides
//! TuiState's scroll; the sort is the sibling law (CPU% desc,
//! tie PID asc - ZX18's comparator, shared with the tree).

use super::TuiState;
use super::render::DiffGrid;

/// One table row's data (the view's input; the caller maps the
/// tick's StatRow + friends into this shape).
#[derive(Debug, Clone, PartialEq)]
pub struct TableRow {
    pub pid: u32,
    pub cgroup: String,
    /// CPU% over the interval (0-100+, one decimal).
    pub cpu_pct: f64,
    /// Wait ms over the interval.
    pub wait_ms: u64,
    pub mem_bytes: u64,
    pub state: String,
    pub name: String,
}

/// The ZX18 comparator (shared law): CPU% descending, tie PID
/// ascending - the stable sibling order.
pub fn sibling_sort(rows: &mut [TableRow]) {
    rows.sort_by(|a, b| {
        b.cpu_pct
            .partial_cmp(&a.cpu_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.pid.cmp(&b.pid))
    });
}

/// The header the table paints (the locked column set).
pub const HEADER: &str = "  PID  CGROUP   CPU%   WAIT   MEM     STATE  NAME";

/// Paint the table view into the grid: the header on row 0, the
/// data window (top-N by the viewport height, scrolled by
/// TuiState.scroll) below it. The caller flushes.
pub fn paint_table(grid: &mut DiffGrid, state: &TuiState, rows: &[TableRow]) {
    // The viewport: row 0 is the header; the data budget is the
    // remaining rows (top-N = the terminal's height decides).
    let data_budget = state.rows.saturating_sub(1);
    // The scroll law: the window cannot start past the data.
    let max_start = rows.len().saturating_sub(data_budget);
    let start = state.scroll.min(max_start);
    let end = (start + data_budget).min(rows.len());

    grid.put_str(state.row_base, 0, HEADER, 0);
    for (i, row) in rows[start..end].iter().enumerate() {
        let line = format!(
            "{:>5}  {:<7}  {:>5.1}  {:>5}  {:>6}  {:<5}  {}",
            row.pid,
            row.cgroup,
            row.cpu_pct,
            row.wait_ms,
            fmt_mem(row.mem_bytes),
            row.state,
            row.name
        );
        grid.put_str(state.row_base + 1 + i, 0, &line, 0);
    }
}

/// The memory formatter: human units, 4 significant fields.
pub fn fmt_mem(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1}G", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1}M", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1}K", bytes as f64 / 1024.0)
    } else {
        format!("{bytes}B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pid: u32, cpu: f64) -> TableRow {
        TableRow {
            pid,
            cgroup: "0".into(),
            cpu_pct: cpu,
            wait_ms: 0,
            mem_bytes: 1024,
            state: "S".into(),
            name: "proc".into(),
        }
    }

    /// Top-N follows the terminal height: 80x24 shows 23 data
    /// rows, 300x100 shows 99, 1x1 shows none (header only).
    #[test]
    fn top_n_is_the_viewport_height() {
        let rows: Vec<TableRow> = (0..500).map(|i| row(i, 1.0)).collect();
        let mut grid = DiffGrid::new(24, 80);
        paint_table(&mut grid, &TuiState::new(24, 80), &rows);
        let _ = grid.flush();
        // 23 data rows painted: grid rows 1..=23 carry pids 0..=22.
        assert!(grid.painted_row(1).contains("0"), "pid 0 on data row 1");
        assert!(
            grid.painted_row(23).contains("22"),
            "pid 22 on the last data row"
        );

        let mut grid = DiffGrid::new(100, 300);
        paint_table(&mut grid, &TuiState::new(100, 300), &rows);
        let _ = grid.flush();
        assert!(
            grid.painted_row(99).contains("98"),
            "300x100 shows 99 data rows"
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
    /// rows, never past the end (row-jump assertions - the diff
    /// emitter's real shape).
    #[test]
    fn scroll_window_shows_the_tail() {
        let rows: Vec<TableRow> = (0..100).map(|i| row(i, 1.0)).collect();
        let mut state = TuiState::new(24, 80);
        state.scroll = 90; // clamps to 77 (100 rows - 23 budget)
        let mut grid = DiffGrid::new(24, 80);
        paint_table(&mut grid, &state, &rows);
        let _ = grid.flush();
        assert!(
            grid.painted_row(23).contains("99"),
            "the last data row shows pid 99: {:?}",
            grid.painted_row(23)
        );
        assert!(
            grid.painted_row(1).contains("77"),
            "the window starts at pid 77: {:?}",
            grid.painted_row(1)
        );
    }

    /// Resize does not crash: a 1x1 grid paints the header's
    /// first cell (a space - identical to the blank baseline, so
    /// the diff is empty: idle by the renderer's own law).
    #[test]
    fn resize_to_one_by_one_does_not_crash() {
        let rows = vec![row(1, 1.0)];
        let mut grid = DiffGrid::new(1, 1);
        paint_table(&mut grid, &TuiState::new(1, 1), &rows);
        let out = grid.flush();
        assert_eq!(
            out, "",
            "the header's first glyph is a space: clean vs blank = idle"
        );
    }

    /// The memory formatter's rungs.
    #[test]
    fn memory_formatter_rungs() {
        assert_eq!(fmt_mem(512), "512B");
        assert_eq!(fmt_mem(2048), "2.0K");
        assert_eq!(fmt_mem(5 * 1024 * 1024), "5.0M");
        assert_eq!(fmt_mem((3.0 * 1024.0 * 1024.0 * 1024.0) as u64), "3.0G");
    }
}
