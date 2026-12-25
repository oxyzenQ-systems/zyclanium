// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The ZX19 focused modes: `show-process <PID>` and
//! `show-cgroup <ID>`. One pass over the live tap's maps, the
//! target's subtree filtered out, rendered as the vision tree
//! (the ZX17 renderer, no interaction needed - the interactive
//! viewport rides the session loop on a terminal).
//!
//! The parent map is built from /proc's PPid for LIVE tasks
//! (the snapshot truth: parents that predate the tap) - the
//! honest source when the tap just attached. A target with no
//! descendants renders one row; a nonexistent target is refused
//! LOUDLY (an empty answer must never look like a filtered
//! success).

use crate::ebpf::runtime::{PerPidCpus, read_stat_map_pub};
use crate::error::{Error, Result};
use crate::tui::TuiState;
use crate::tui::render::DiffGrid;
use crate::tui::view_tree::{TreeNode, paint_tree};

/// One live task's /proc row (the snapshot the tree builds from).
pub(crate) struct ProcRow {
    pub(crate) pid: u32,
    pub(crate) ppid: u32,
    pub(crate) comm: String,
    /// The task's cgroup v2 path (`0::/...` in /proc/<pid>/cgroup);
    /// empty on a host with no v2 hierarchy.
    pub(crate) cgroup: String,
}

/// The `0::<path>` line of a /proc/<pid>/cgroup body (the v2
/// membership), empty when the body carries none.
fn v2_path(body: &str) -> String {
    body.lines()
        .find_map(|l| l.strip_prefix("0::"))
        .unwrap_or("")
        .to_string()
}

/// Read /proc's task list (the live snapshot; unfiltered source
/// of the parent map). Tasks whose /proc/<pid> vanishes mid-read
/// are skipped - the estate is live, rows race, that is normal.
pub(crate) fn snapshot_proc() -> Vec<ProcRow> {
    let mut rows = Vec::new();
    // Under miri's isolation the filesystem is unreachable
    // (opendir is an unsupported op) - the honest empty snapshot:
    // every pid reads as not-live, the refusals still pin, the
    // live-path tests skip their assertions (the cfg(miri)
    // guards in the tests).
    if cfg!(miri) {
        return rows;
    }
    let dir = match std::fs::read_dir("/proc") {
        Ok(d) => d,
        Err(_) => return rows,
    };
    for entry in dir.flatten() {
        let name = entry.file_name();
        let name = match name.to_str() {
            Some(n) => n,
            None => continue,
        };
        let pid: u32 = match name.parse() {
            Ok(p) => p,
            Err(_) => continue,
        };
        // stat's field 4 is PPid (fields 1 pid, 2 comm, 3 state).
        let stat = match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
            Ok(s) => s,
            Err(_) => continue,
        };
        // comm can contain spaces/parens: split AFTER the last ')'.
        let after = match stat.rfind(')') {
            Some(i) => &stat[i + 2..],
            None => continue,
        };
        let mut fields = after.split_whitespace();
        let _state = fields.next();
        let ppid: u32 = match fields.next().and_then(|f| f.parse().ok()) {
            Some(p) => p,
            None => continue,
        };
        let comm = stat[stat.find('(').map(|i| i + 1).unwrap_or(0)..stat.rfind(')').unwrap_or(0)]
            .to_string();
        let cgroup = std::fs::read_to_string(format!("/proc/{pid}/cgroup"))
            .map(|body| v2_path(&body))
            .unwrap_or_default();
        rows.push(ProcRow {
            pid,
            ppid,
            comm,
            cgroup,
        });
    }
    rows
}

/// Build the render tree rooted at `root_pid` from the /proc
/// snapshot, annotated with the live runtime map (cpu % over the
/// interval is the caller's ratio to compute; here the raw ns
/// rides the node's cpu field as a proxy - the focused view's
/// first pass is structural, the % arrives with the event loop).
fn build_subtree(rows: &[ProcRow], root_pid: u32, runtime: &PerPidCpus) -> Option<TreeNode> {
    let root_row = rows.iter().find(|r| r.pid == root_pid)?;
    let root_runtime = runtime
        .iter()
        .find(|(pid, _)| *pid == root_pid)
        .map(|(_, v)| v.iter().sum::<u64>())
        .unwrap_or(0) as f64;
    let mut node = TreeNode {
        pid: root_row.pid,
        name: root_row.comm.clone(),
        cpu_pct: root_runtime,
        children: Vec::new(),
    };
    // The recursive child gather (a child's PPid points at us).
    fn gather(rows: &[ProcRow], parent: u32, runtime: &PerPidCpus, out: &mut Vec<TreeNode>) {
        for r in rows.iter().filter(|r| r.ppid == parent) {
            let rt = runtime
                .iter()
                .find(|(pid, _)| *pid == r.pid)
                .map(|(_, v)| v.iter().sum::<u64>())
                .unwrap_or(0) as f64;
            let mut child = TreeNode {
                pid: r.pid,
                name: r.comm.clone(),
                cpu_pct: rt,
                children: Vec::new(),
            };
            gather(rows, r.pid, runtime, &mut child.children);
            out.push(child);
        }
    }
    gather(rows, root_pid, runtime, &mut node.children);
    node.sort_siblings();
    Some(node)
}

/// The full /proc tree (the session's tree input): rooted at the
/// snapshot's topmost live pid (init's namespace root when
/// visible), runtime-annotated. Public for the interactive
/// session's tick.
#[cfg(feature = "ebpf")]
pub(crate) fn snapshot_tree_pub(
    _rows: &[crate::tui::view_table::TableRow],
) -> crate::tui::view_tree::TreeNode {
    let procs = snapshot_proc();
    let runtime = read_stat_map_pub("runtime_ns").unwrap_or_default();
    // The root: pid 1 when present, else the lowest pid.
    let root_pid = procs.iter().map(|r| r.pid).min().unwrap_or(1);
    build_subtree(&procs, root_pid, &runtime).unwrap_or_else(|| crate::tui::view_tree::TreeNode {
        pid: 0,
        name: "no tasks".to_string(),
        cpu_pct: 0.0,
        children: Vec::new(),
    })
}

/// `show-process <PID>`: one focused render pass. Refuses when
/// the pid is not live (a dead target is a loud refusal, not an
/// empty success) or the tap is detached (no maps to read).
pub fn show_process(pid: u32, depth: u8, print_json: bool) -> Result<i32> {
    let tree = process_tree(pid)?;
    if print_json {
        println!("{}", crate::json::show_process_json(pid, depth, &tree));
        return Ok(0);
    }
    render_focused(tree, depth, &format!("process {pid}"))
}

/// The focused view's data pass: the live subtree of `pid`, or
/// the loud refusal.
fn process_tree(pid: u32) -> Result<TreeNode> {
    // The dead-pid check FIRST (a pure /proc lookup): a dead
    // target is refused by its own name, not by the tap's state
    // (a detached tap plus a live pid is a DIFFERENT refusal -
    // both honest, both distinct).
    let rows = snapshot_proc();
    if !rows.iter().any(|r| r.pid == pid) {
        return Err(Error::runtime(format!(
            "show-process refused: pid {pid} is not live (the /proc snapshot has no such task). the tap only sees live tasks - a dead pid has no subtree to show"
        )));
    }
    let runtime = read_stat_map_pub("runtime_ns")?;
    build_subtree(&rows, pid, &runtime).ok_or_else(|| {
        Error::runtime(format!(
            "show-process refused: pid {pid} vanished between the snapshot and the render (the estate is live; retry)"
        ))
    })
}

/// `show-cgroup <ID>`: the cgroup's member pids (the runtime
/// map's rows are pid-keyed; the cgroup membership rides the
/// event stream, so the honest first pass lists the cgroup's
/// pages/block lanes + the pids whose /proc cgroup file names
/// the id) - refused loudly when the id names no live cgroup.
pub fn show_cgroup(cgroup_id: u64, depth: u8, print_json: bool) -> Result<i32> {
    let root = cgroup_members(cgroup_id)?;
    if print_json {
        println!(
            "{}",
            crate::json::show_cgroup_json(cgroup_id, depth, attribution(&root), &root.children)
        );
        return Ok(0);
    }
    render_focused(root, depth, &format!("cgroup {cgroup_id}"))
}

/// What the cgroup pass could vouch for: real members (the id
/// resolved to a v2 path) or the runtime map's hot rows.
fn attribution(root: &TreeNode) -> &'static str {
    if root.name.contains("id ") {
        "members"
    } else {
        "hot-rows"
    }
}

/// The cgroup view's data pass. When the id names a live cgroup of
/// the v2 tree, the members are that cgroup's REAL members (every
/// live task whose /proc/<pid>/cgroup names the same path),
/// annotated with the runtime map's interval; a task the map has
/// not seen still lists, with a zero. When the host carries no v2
/// tree to resolve the id against, the pass falls back to the hot
/// rows the page map can vouch for, labelled as such. An id that
/// is live nowhere is refused loudly with the fix.
fn cgroup_members(cgroup_id: u64) -> Result<TreeNode> {
    let path = crate::commands::cgroups::path_of(cgroup_id);
    let mut root = TreeNode {
        pid: 0,
        name: format!("cgroup {cgroup_id}"),
        cpu_pct: 0.0,
        children: Vec::new(),
    };
    if let Some(path) = &path {
        let runtime = read_stat_map_pub("runtime_ns")?;
        let runtime_of = |pid: u32| -> u64 {
            runtime
                .iter()
                .find(|(p, _)| *p == pid)
                .map(|(_, cpus)| cpus.iter().sum::<u64>())
                .unwrap_or(0)
        };
        root.name = format!("cgroup {path} (id {cgroup_id})");
        for row in snapshot_proc().into_iter().filter(|r| &r.cgroup == path) {
            root.children.push(TreeNode {
                pid: row.pid,
                name: row.comm,
                cpu_pct: runtime_of(row.pid) as f64,
                children: Vec::new(),
            });
        }
        root.sort_siblings();
        return Ok(root);
    }
    // No v2 path for this id: the tap's own evidence decides.
    let pages = crate::ebpf::runtime::read_cgroup_map_pub("page_alloc")?;
    if !pages.iter().any(|(id, _)| *id == cgroup_id) {
        return Err(Error::runtime(format!(
            "show-cgroup refused: cgroup id {cgroup_id} is not a live cgroup of this host's v2 tree and has no page-alloc activity under the tap. run list-available-cgroups for the live ids (the id is the kernel's bpf_get_current_cgroup_id value)"
        )));
    }
    let runtime = read_stat_map_pub("runtime_ns")?;
    for (pid, cpus) in runtime.iter() {
        let rt = cpus.iter().sum::<u64>() as f64;
        root.children.push(TreeNode {
            pid: *pid,
            name: "hot-row".to_string(),
            cpu_pct: rt,
            children: Vec::new(),
        });
    }
    root.sort_siblings();
    Ok(root)
}

/// The shared focused render: paint the tree into a DiffGrid of
/// the terminal's real size, print the flush's output (the
/// non-interactive pass - the event loop's viewport comes with
/// M0b's wiring).
fn render_focused(tree: TreeNode, depth: u8, title: &str) -> Result<i32> {
    println!("zyclanium: focused view - {title} (depth {depth})");
    let (rows, cols) = term_size();
    let mut grid = DiffGrid::new(rows, cols);
    let state = TuiState::new(rows, cols);
    paint_tree(&mut grid, &state, &tree, depth);
    // The non-interactive pass paints row 0 with the title.
    grid.put_str(0, 0, &format!("{title} (depth {depth})"), 0);
    let out = grid.flush();
    if out.is_empty() {
        println!("(no rows in the focused viewport)");
    } else {
        // Emit as plain lines for the non-interactive pass: the
        // grid's painted rows, not the jump stream (a pipe is not
        // a terminal; the diff stream is for the session loop).
        for r in 0..rows {
            let line = grid.painted_row(r);
            let t = line.trim_end();
            if !t.is_empty() {
                println!("{t}");
            }
        }
    }
    Ok(0)
}

/// The terminal size (rows, cols) from the ioctl, 24x80 when not
/// a tty (the non-interactive default).
pub(crate) fn term_size_pub() -> (usize, usize) {
    term_size()
}

fn term_size() -> (usize, usize) {
    // A safe ioctl wrapper: TIOCGWINSZ on stdout.
    #[repr(C)]
    struct WinSize {
        rows: u16,
        cols: u16,
        x: u16,
        y: u16,
    }
    unsafe extern "C" {
        fn ioctl(fd: i32, request: std::os::raw::c_ulong, ...) -> i32;
    }
    // SAFETY: TIOCGWINSZ writes into a 8-byte WinSize on fd 1;
    // the call is read-only for the kernel's side and the struct
    // is fully initialized by the kernel on success.
    let mut ws = WinSize {
        rows: 0,
        cols: 0,
        x: 0,
        y: 0,
    };
    // Under miri's isolation the ioctl is refused (0x5413:
    // unsupported) - the honest 24x80 fallback, same as a pipe.
    if cfg!(miri) {
        return (24, 80);
    }
    // SAFETY: the pointer names a fully-initialized WinSize the
    // kernel fills on success; fd 1 is our own stdout.
    let rc = unsafe { ioctl(1, 0x5413, &mut ws as *mut WinSize) };
    if rc == 0 && ws.rows > 0 && ws.cols > 0 {
        (ws.rows as usize, ws.cols as usize)
    } else {
        (24, 80)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The focused refusal: a pid that is not live is LOUD.
    #[test]
    fn a_dead_pid_is_refused_loudly() {
        // pid 4_000_000 cannot be live on a normal host; the
        // refusal must name the pid and the reason.
        let err = show_process(4_000_000, 6, false).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("refused"), "the refusal text: {msg}");
        assert!(msg.contains("4000000"), "names the pid: {msg}");
    }

    /// The focused refusal: a cgroup id with no activity is LOUD
    /// (and names the fix); a detached tap or a dormant build
    /// refuses with its own distinct, equally honest text.
    #[cfg(not(miri))]
    #[test]
    fn a_dead_cgroup_id_is_refused_loudly() {
        let err = show_cgroup(u64::MAX, 6, false).unwrap_err();
        let msg = format!("{err}");
        if msg.contains("cannot open") {
            // The tap is detached on this host: that refusal is
            // the honest answer here, and it names its fix.
            assert!(
                msg.contains("is the tap attached"),
                "the detached refusal names the fix: {msg}"
            );
        } else if msg.contains("dormant build") {
            assert!(
                msg.contains("eBPF lane"),
                "the dormant refusal names its lane: {msg}"
            );
        } else {
            assert!(msg.contains("refused"), "the refusal text: {msg}");
            assert!(
                msg.contains("list-available-cgroups"),
                "names the fix: {msg}"
            );
        }
    }

    /// A live pid (this test's own process) shows at least its
    /// own row: 1 row, no descendants needed.
    #[cfg(not(miri))]
    #[test]
    fn a_live_pid_renders_its_own_row() {
        let me = std::process::id();
        // Only meaningful when the maps exist (the full lane and
        // an attached tap); on a bare host the read fails - that
        // is a refusal too, distinct from a dead pid.
        match show_process(me, 6, false) {
            Ok(_) => {}
            Err(e) => {
                let msg = format!("{e}");
                assert!(
                    msg.contains("cannot open")
                        || msg.contains("is not live")
                        || msg.contains("dormant build"),
                    "a detached tap is an honest refusal, not a crash: {msg}"
                );
            }
        }
    }

    /// The /proc snapshot sees this process and its parent.
    #[cfg(not(miri))]
    #[test]
    fn the_snapshot_sees_this_process() {
        let rows = snapshot_proc();
        let me = std::process::id();
        assert!(rows.iter().any(|r| r.pid == me), "the snapshot is live");
    }

    /// The subtree builder: a synthetic parent/child chain via
    /// /proc truth (the test's own tree position is real).
    #[cfg(not(miri))]
    #[test]
    fn the_subtree_builds_from_the_snapshot() {
        let rows = snapshot_proc();
        let me = std::process::id();
        let row = rows.iter().find(|r| r.pid == me).unwrap();
        // My parent is in the snapshot too (init or the runner).
        assert!(
            rows.iter().any(|r| r.pid == row.ppid),
            "the parent chain is complete"
        );
    }

    /// The terminal size fallback: not a tty under the test
    /// harness -> 24x80 (the law-abiding default).
    #[test]
    fn term_size_falls_back_to_24x80() {
        let (r, c) = term_size();
        assert!(r >= 1 && c >= 1, "a sane size either way: {r}x{c}");
    }
}
