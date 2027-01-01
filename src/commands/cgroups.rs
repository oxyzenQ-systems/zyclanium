// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! `list-available-cgroups`: the cgroup v2 tree this host runs,
//! read from the cgroupfs walk (id, path, process count) - the
//! listing `show-cgroup <ID>` ids come from. Filesystem reads only:
//! no root, no oQs-ZADC, works in a dormant build.
//!
//! THE ID. The oQs-ZADC attributes by `bpf_get_current_cgroup_id()`.
//! The kernel numbers a cgroup with its kernfs node id, and on a
//! 64-bit-inode architecture (x86_64, this crate's only target)
//! that id IS the cgroup directory's inode number. So the listing
//! reads the id as `stat(<cgroup dir>).ino` - no BPF call, no
//! privilege. The witness battery proves it live on every matrix
//! kernel: every cgroup id the attached oQs-ZADC's page-alloc map holds
//! must appear in this listing's ids.
//!
//! THE TREE. The v2 hierarchy's root is the `cgroup2` mount of
//! /proc/self/mountinfo. A host with no v2 mount (cgroup v1, or a
//! hybrid layout where /sys/fs/cgroup is a v1 controller tree) is
//! refused by name: there is no v2 tree to list, and a v1
//! controller's inode is NOT the id the oQs-ZADC reports.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::cli::Cli;
use crate::error::{Error, Result};
use crate::jobj;
use crate::json::Json;

/// One cgroup of the v2 tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cgroup {
    /// The kernel's cgroup id (the directory's inode number).
    pub id: u64,
    /// The path under the v2 root, `/` for the root itself.
    pub path: String,
    /// The processes in this cgroup itself (`cgroup.procs` lines).
    pub procs: usize,
}

/// The v2 hierarchy's mount point: the `cgroup2` mount of this
/// process's mount table. Unmounted = None (the refusal).
pub(crate) fn unified_root() -> Option<PathBuf> {
    let table = std::fs::read_to_string("/proc/self/mountinfo").ok()?;
    parse_mountinfo(&table).map(PathBuf::from)
}

/// The mount-table reader, pure: the first `cgroup2` mount point.
/// Octal escapes in the mount point (`\040` for a space) decode.
pub(crate) fn parse_mountinfo(table: &str) -> Option<String> {
    table.lines().find_map(|line| {
        let (left, right) = line.split_once(" - ")?;
        let fstype = right.split_whitespace().next()?;
        if fstype != "cgroup2" {
            return None;
        }
        let mount = left.split_whitespace().nth(4)?;
        Some(
            mount
                .replace("\\040", " ")
                .replace("\\011", "\t")
                .replace("\\134", "\\"),
        )
    })
}

/// The process count of one cgroup: the lines of its
/// `cgroup.procs`. An unreadable file is 0 (an empty cgroup
/// carries an empty file; a cgroup we may not read says 0 - the
/// listing never fails on permissions).
fn count_procs(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("cgroup.procs"))
        .map(|text| text.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0)
}

/// Walk the tree under `root` (inclusive), sorted by path. Only
/// directories are followed; a directory that vanishes mid-walk
/// (a cgroup removed under us) is skipped - the estate is live.
pub(crate) fn walk(root: &Path) -> std::io::Result<Vec<Cgroup>> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let meta = match std::fs::metadata(&dir) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if !meta.is_dir() {
            continue;
        }
        let rel = dir
            .strip_prefix(root)
            .unwrap_or(Path::new(""))
            .to_string_lossy()
            .replace('\\', "/");
        let path = if rel.is_empty() {
            "/".to_string()
        } else {
            format!("/{rel}")
        };
        out.push(Cgroup {
            id: meta.ino(),
            path,
            procs: count_procs(&dir),
        });
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                // Symlinks are not cgroups (and cannot loop).
                match entry.file_type() {
                    Ok(t) if t.is_dir() => stack.push(entry.path()),
                    _ => {}
                }
            }
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

/// The tree with its root, or the named refusal.
pub(crate) fn tree() -> Result<(PathBuf, Vec<Cgroup>)> {
    let root = unified_root().ok_or_else(|| {
        Error::runtime(
            "list-available-cgroups refused: no cgroup v2 hierarchy is mounted on this host \
             (the mount table carries no cgroup2 mount; a cgroup v1 controller tree is a \
             different layout and its inodes are not the ids the oQs-ZADC reports)",
        )
    })?;
    let rows = walk(&root).map_err(|e| {
        Error::runtime(format!(
            "list-available-cgroups refused: the walk under {} failed: {e}",
            root.display()
        ))
    })?;
    Ok((root, rows))
}

/// The path of one cgroup id, when the id is live in the tree.
pub(crate) fn path_of(id: u64) -> Option<String> {
    let (_, rows) = tree().ok()?;
    rows.into_iter().find(|c| c.id == id).map(|c| c.path)
}

/// The `list-available-cgroups` command.
pub fn list(cli: &Cli) -> Result<i32> {
    let started = std::time::Instant::now();
    let (root, rows) = tree()?;
    if cli.print_json {
        let items: Vec<Json> = rows
            .iter()
            .map(|c| {
                jobj! {
                    "cgroup_id" => c.id,
                    "path" => c.path.as_str(),
                    "procs" => c.procs,
                }
            })
            .collect();
        crate::outln!(
            "{}",
            crate::json::envelope(
                "cgroups",
                jobj! {
                    "root" => root.to_string_lossy().to_string(),
                    "count" => rows.len(),
                    "cgroups" => Json::Array(items),
                },
            )
            .render()
        );
    } else {
        crate::outln!("ID                 PROCS  PATH");
        for c in &rows {
            // The path is read from the cgroupfs, where a delegated
            // user names their own cgroups: it passes the terminal
            // gate here, at the one human-lane sink (night-oQs-1).
            crate::outln!(
                "{:<19} {:<6} {}",
                c.id,
                c.procs,
                crate::util::terminal_safe(&c.path)
            );
        }
    }
    // The verbose trace rides stderr only: stdout stays the table
    // (or the one JSON object) a script parses.
    if cli.verbose {
        eprintln!(
            "zyclanium: listed {} cgroups under {} in {}ms",
            rows.len(),
            root.display(),
            started.elapsed().as_millis()
        );
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mount table reader: the cgroup2 mount is found among v1
    /// controllers, escapes decode, and a v1-only table yields None.
    #[test]
    fn the_mount_table_names_the_v2_root() {
        let table = "25 1 0:22 / /sys/fs/cgroup/cpu,cpuacct ro - cgroup cgroup rw,cpu\n\
                     26 1 0:23 / /my\\040cgroups rw shared:5 - cgroup2 cgroup rw\n\
                     27 1 0:24 / /sys/fs/cgroup/memory ro - cgroup cgroup rw,memory\n";
        assert_eq!(parse_mountinfo(table).as_deref(), Some("/my cgroups"));
        assert_eq!(parse_mountinfo("1 0 0:1 / / ro - ext4 /dev/x rw\n"), None);
        assert_eq!(parse_mountinfo(""), None);
    }

    /// The walk, on a fixture tree (a temp dir standing in for the
    /// mount): every directory is a row, the id is the directory's
    /// inode, the count is the `cgroup.procs` line count, files
    /// and symlinks are not followed, and the order is by path.
    #[cfg(not(miri))]
    #[test]
    fn the_walk_lists_every_cgroup_with_id_and_count() {
        let base = std::env::temp_dir().join(format!("zyclanium-cgroups-{}", std::process::id()));
        let root = base.join("root");
        std::fs::create_dir_all(root.join("a/x")).unwrap();
        std::fs::create_dir_all(root.join("b")).unwrap();
        std::fs::write(root.join("cgroup.procs"), "1\n2\n3\n").unwrap();
        std::fs::write(root.join("a/cgroup.procs"), "10\n").unwrap();
        std::fs::write(root.join("b/cgroup.procs"), "").unwrap();
        std::fs::write(root.join("b/not-a-cgroup"), "x").unwrap();
        let outside = base.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("a/link")).unwrap();

        let rows = walk(&root).unwrap();
        let paths: Vec<&str> = rows.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(
            paths,
            ["/", "/a", "/a/x", "/b"],
            "path order, no link, no file"
        );
        let by = |p: &str| rows.iter().find(|c| c.path == p).unwrap();
        assert_eq!(by("/").procs, 3);
        assert_eq!(by("/a").procs, 1);
        assert_eq!(by("/b").procs, 0);
        assert_eq!(by("/a/x").procs, 0, "a missing cgroup.procs reads as 0");
        // The id IS the directory's inode number.
        let a_ino = std::fs::metadata(root.join("a")).unwrap().ino();
        assert_eq!(by("/a").id, a_ino);
        // Distinct directories carry distinct ids.
        let mut ids: Vec<u64> = rows.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), rows.len());

        std::fs::remove_dir_all(&base).unwrap();
    }

    /// A root that does not exist walks to nothing (never a panic).
    #[cfg(not(miri))]
    #[test]
    fn a_missing_root_walks_to_nothing() {
        assert!(
            walk(Path::new("/nonexistent/zyclanium-cgroups-test"))
                .unwrap()
                .is_empty()
        );
    }

    /// The id-to-path lookup: an id that is not live has no path.
    #[cfg(not(miri))]
    #[test]
    fn an_unknown_id_has_no_path() {
        assert_eq!(path_of(u64::MAX), None);
    }
}
