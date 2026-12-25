// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The version grammar and the comparator behind `--check-update`
//! (split out of update/mod.rs at the 600-line cap). A version is
//! dotted digits with an optional pre-release label (`2.0.0-alpha.1`);
//! the comparator orders numeric cores first, then labels.

use std::cmp::Ordering;

use crate::error::Result;

use super::{Verdict, unreadable};

/// A version this lane reads: dotted digits, plus an optional
/// pre-release label after a hyphen (`2.0.0-alpha.1`).
pub(super) fn is_version(version: &str) -> bool {
    let (core, label) = split_version(version);
    dotted_digits(core)
        && label.is_none_or(|l| {
            !l.is_empty()
                && l.split('.')
                    .all(|p| !p.is_empty() && p.bytes().all(is_label_byte))
        })
}

fn dotted_digits(text: &str) -> bool {
    text.contains('.')
        && text
            .split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn is_label_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-'
}

fn split_version(version: &str) -> (&str, Option<&str>) {
    version
        .split_once('-')
        .map_or((version, None), |(core, label)| (core, Some(label)))
}

/// One pre-release label against another: numeric identifiers compare
/// as numbers, anything else as text, and the longer label is newer
/// (`alpha.1` after `alpha`). A label is lower than no label:
/// `2.0.0-alpha.1` sorts before `2.0.0`.
fn label_cmp(this: Option<&str>, latest: Option<&str>) -> Ordering {
    use std::cmp::Ordering;
    match (this, latest) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(a), Some(b)) => {
            let xs: Vec<&str> = a.split('.').collect();
            let ys: Vec<&str> = b.split('.').collect();
            for (x, y) in xs.iter().zip(ys.iter()) {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(i), Ok(j)) => i.cmp(&j),
                    _ => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
            xs.len().cmp(&ys.len())
        }
    }
}

/// The numeric core and the label of a version; `None` when the
/// text is not one.
fn core(version: &str) -> Option<(Vec<u64>, Option<&str>)> {
    if !is_version(version) {
        return None;
    }
    let (text, label) = split_version(version);
    Some((
        text.split('.')
            .map(|p| p.parse().ok())
            .collect::<Option<Vec<u64>>>()?,
        label,
    ))
}

/// This build against the latest release: the numeric core first,
/// then the pre-release label.
pub(super) fn compare(this: &str, latest: &str) -> Result<Verdict> {
    let Some((a, a_label)) = core(this) else {
        return Err(unreadable(this));
    };
    let Some((b, b_label)) = core(latest) else {
        return Err(unreadable(latest));
    };
    let newer = match b.cmp(&a) {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => label_cmp(a_label, b_label) == Ordering::Less,
    };
    Ok(match newer {
        true => Verdict::UpdateAvailable {
            latest: latest.to_string(),
        },
        false => Verdict::UpToDate {
            latest: latest.to_string(),
        },
    })
}
