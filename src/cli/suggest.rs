// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The near-miss helper: names the closest command when one is
//! close enough to be helpful (edit distance <= 2 on the command
//! set, hand-rolled - no suggestions crate). Split from the
//! parser file under the size-cap law (a pure move).

/// The near-miss helper: names the closest command/flag when one is
/// close enough to be helpful (edit distance <= 2 on the command
/// set, hand-rolled — no suggestions crate).
pub(super) fn near_miss(token: &str) -> String {
    let candidates = [
        "sig",
        "doctor",
        "status",
        "attach",
        "detach",
        "show-process",
        "show-cgroup",
        "list-available-cgroups",
        "--check-update",
    ];
    for candidate in candidates {
        if edit_distance(token, candidate) <= 2 {
            return format!(", did you mean '{candidate}'?");
        }
    }
    String::new()
}

/// Levenshtein distance, the classic DP, lowercase-compare.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + (*ca != *cb) as usize);
        }
        core::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()]
}
