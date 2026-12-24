// SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The error type: every failure path names itself. The exit-code
//! contract is part of the CLI surface (USAGE.md documents it):
//!   0 — success
//!   1 — runtime failure (attach refused, kernel floor, read error)
//!   2 — usage error (unknown flag, bad value, missing argument)

use std::fmt;

/// zyclanium's one error type. The message is the complete,
/// self-naming diagnosis; the kind maps to the exit code.
#[derive(Debug, Clone)]
pub struct Error {
    message: String,
    kind: Kind,
}

/// The exit-code family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Runtime failure: exit 1.
    Runtime,
    /// Usage error: exit 2.
    Usage,
}

impl Error {
    /// A runtime failure with its self-naming message.
    pub fn runtime(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            kind: Kind::Runtime,
        }
    }

    /// A usage error with its self-naming message.
    pub fn usage(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            kind: Kind::Usage,
        }
    }

    /// The exit code this error maps to.
    pub fn exit_code(&self) -> i32 {
        match self.kind {
            Kind::Runtime => 1,
            Kind::Usage => 2,
        }
    }

    /// The message, for rendering.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// The result alias used across the crate.
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_are_pinned() {
        assert_eq!(Error::runtime("x").exit_code(), 1);
        assert_eq!(Error::usage("y").exit_code(), 2);
    }

    #[test]
    fn messages_survive_round_trip() {
        let e = Error::runtime("attach refused: kernel too old");
        assert_eq!(e.message(), "attach refused: kernel too old");
        assert_eq!(e.to_string(), "attach refused: kernel too old");
    }
}
