// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The hand-rolled JSON value and writer: no serde, no serde_json
//! (the estate's supply-chain law). One value type, one renderer,
//! two laws.
//!
//! Deterministic bytes: object keys are written in sorted order
//! whatever order the caller inserted them (a BTreeMap, never a
//! hash), so the same facts always render the same bytes - a
//! script's golden file cannot flake on iteration order, and two
//! runs on a quiet machine diff to nothing.
//!
//! Nothing unguarded: arrays keep the caller's order (the caller
//! sorts rows before building - pid order for the focused views,
//! the table's own order for the snapshot), strings ride the
//! fuzz-pinned escaper, and numbers are u64 only - no float
//! formatting exists here, so no rounding or locale can leak into
//! the output.
//!
//! Build with the `jobj!` macro or the `From` impls; render with
//! [`Json::render`].

use std::collections::BTreeMap;

use super::escape;

/// One JSON value. Deliberately narrow: what the surfaces carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Json {
    /// An object; the map's order IS the written order (sorted).
    Object(BTreeMap<String, Json>),
    /// An array in the caller's order.
    Array(Vec<Json>),
    /// A string (escaped at render time).
    Str(String),
    /// An unsigned integer (every counter and id is one).
    U64(u64),
    /// A verdict flag.
    Bool(bool),
    /// An absent value (a read that has no answer). Dormant
    /// builds construct none: their reader is refused upstream.
    #[cfg_attr(not(feature = "ebpf"), allow(dead_code))]
    Null,
}

impl From<u64> for Json {
    fn from(v: u64) -> Self {
        Json::U64(v)
    }
}

impl From<u8> for Json {
    fn from(v: u8) -> Self {
        Json::U64(u64::from(v))
    }
}

impl From<u32> for Json {
    fn from(v: u32) -> Self {
        Json::U64(u64::from(v))
    }
}

impl From<usize> for Json {
    fn from(v: usize) -> Self {
        Json::U64(v as u64)
    }
}

impl From<bool> for Json {
    fn from(v: bool) -> Self {
        Json::Bool(v)
    }
}

impl From<&str> for Json {
    fn from(v: &str) -> Self {
        Json::Str(v.to_owned())
    }
}

impl From<String> for Json {
    fn from(v: String) -> Self {
        Json::Str(v)
    }
}

impl From<Vec<Json>> for Json {
    fn from(v: Vec<Json>) -> Self {
        Json::Array(v)
    }
}

/// Build an object: `jobj! { "pid" => 7u64, "comm" => "init" }`.
/// Each value converts through `From`; a later duplicate key
/// replaces the earlier one (the map's law - the last write wins,
/// and the written order stays sorted either way).
#[macro_export]
macro_rules! jobj {
    () => { $crate::json::Json::Object(std::collections::BTreeMap::new()) };
    ($($key:literal => $value:expr),* $(,)?) => {{
        let mut m = std::collections::BTreeMap::new();
        $( m.insert($key.to_string(), $crate::json::Json::from($value)); )*
        $crate::json::Json::Object(m)
    }};
}

/// Wrap one object in the surface's named envelope:
/// `envelope("status", inner)` -> `{"status":{...}}`.
pub fn envelope(name: &str, inner: Json) -> Json {
    let mut map = std::collections::BTreeMap::new();
    map.insert(name.to_string(), inner);
    Json::Object(map)
}

impl Json {
    /// The canonical rendering: sorted keys, `":"` and `","`
    /// without padding, one line, no trailing newline.
    pub fn render(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    /// Append this value's bytes to `out`.
    fn write(&self, out: &mut String) {
        match self {
            Json::Object(map) => {
                out.push('{');
                for (i, (key, value)) in map.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&escape(key));
                    out.push(':');
                    value.write(out);
                }
                out.push('}');
            }
            Json::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write(out);
                }
                out.push(']');
            }
            Json::Str(s) => out.push_str(&escape(s)),
            Json::U64(n) => out.push_str(&n.to_string()),
            Json::Bool(true) => out.push_str("true"),
            Json::Bool(false) => out.push_str("false"),
            Json::Null => out.push_str("null"),
        }
    }
}

/// The JSON lane's error object: when `--print-json` is on and a
/// command refuses, stdout still speaks JSON (a script's parser
/// never meets a prose line) and the exit code stays the error's
/// own. `{"error":{"exit_code":1,"message":"..."}}`.
pub fn error_json(exit_code: i32, message: &str) -> String {
    let code = u64::try_from(exit_code).unwrap_or(1);
    jobj! {
        "error" => jobj! {
            "exit_code" => code,
            "message" => message,
        },
    }
    .render()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The law: insertion order never reaches the bytes.
    #[test]
    fn keys_are_written_sorted_whatever_the_insertion_order() {
        let a = jobj! { "zebra" => 1u64, "apple" => 2u64, "mid" => 3u64 };
        let b = jobj! { "mid" => 3u64, "zebra" => 1u64, "apple" => 2u64 };
        assert_eq!(a.render(), r#"{"apple":2,"mid":3,"zebra":1}"#);
        assert_eq!(a.render(), b.render());
        // Nested objects obey the same law.
        let nested = jobj! { "outer" => a, "alpha" => true };
        assert_eq!(
            nested.render(),
            r#"{"alpha":true,"outer":{"apple":2,"mid":3,"zebra":1}}"#
        );
    }

    /// Every scalar kind renders its literal; empty containers
    /// stay tight.
    #[test]
    fn scalars_containers_and_envelopes() {
        assert_eq!(Json::U64(u64::MAX).render(), "18446744073709551615");
        assert_eq!(Json::Bool(true).render(), "true");
        assert_eq!(Json::Bool(false).render(), "false");
        assert_eq!(Json::Null.render(), "null");
        assert_eq!(jobj! {}.render(), "{}");
        assert_eq!(Json::Array(vec![]).render(), "[]");
        assert_eq!(
            Json::Array(vec![Json::from(1u32), Json::Null]).render(),
            "[1,null]"
        );
        assert_eq!(
            envelope("status", jobj! { "oqs_zadc" => "detached" }).render(),
            r#"{"status":{"oqs_zadc":"detached"}}"#
        );
    }

    /// The escape property, random-free: a deterministic
    /// generator (an LCG - no rand crate under the skinny diet)
    /// drives strings built from the hostile alphabet (the quote,
    /// the backslash, every C0 control, DEL, the C1 band, and
    /// multi-byte characters). Every output must be a quoted
    /// string whose interior holds no raw control byte and no
    /// unescaped quote or backslash, and must decode back to the
    /// input through the test's own strict unescaper.
    // NON_LATIN_FIXTURE: the alphabet must carry a CJK ideograph and an
    // astral scalar (U+1D11E) - the multi-byte and four-byte classes the
    // escaper has to round-trip; an emoji would do the same job and is
    // banned from the tree.
    #[test]
    fn escaped_strings_are_quoted_and_round_trip() {
        let alphabet: Vec<char> = "\"\\\n\r\t\u{8}\u{c}\u{0}\u{1f}\u{7f}\u{9f}\u{80}é中𝄞a Z/"
            .chars()
            .collect();
        let mut state: u64 = 0x2545_F491_4F6C_DD1D;
        let mut next = move || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as usize
        };
        for _ in 0..2000 {
            let len = next() % 24;
            let input: String = (0..len)
                .map(|_| alphabet[next() % alphabet.len()])
                .collect();
            let out = Json::Str(input.clone()).render();
            assert!(out.starts_with('"') && out.ends_with('"'), "{out}");
            assert!(
                !out.contains('\n'),
                "a raw newline never rides the value: {out:?}"
            );
            assert!(!out.contains('\r') && !out.contains('\t'));
            assert_eq!(unescape(&out), input, "round trip of {out:?}");
        }
    }

    /// The JSON lane's refusal object: sorted keys, the error's
    /// own exit code, the message escaped.
    #[test]
    fn the_error_object_carries_code_and_message() {
        let out = error_json(1, "show-process refused: pid 4000000 is not live");
        assert_eq!(
            out,
            r#"{"error":{"exit_code":1,"message":"show-process refused: pid 4000000 is not live"}}"#
        );
        assert!(error_json(-1, "x").contains("\"exit_code\":1"));
    }

    /// The strict test-side decoder for `escape`'s output (the
    /// inverse of the escaper's grammar; anything else panics).
    fn unescape(quoted: &str) -> String {
        let inner = &quoted[1..quoted.len() - 1];
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                assert!(c != '"' && (c as u32) >= 0x20, "raw {c:?}");
                out.push(c);
                continue;
            }
            match chars.next().expect("a byte after the backslash") {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = (0..4).map(|_| chars.next().expect("hex")).collect();
                    let code = u32::from_str_radix(&hex, 16).expect("hex digits");
                    out.push(char::from_u32(code).expect("a scalar"));
                }
                other => panic!("unknown escape \\{other}"),
            }
        }
        out
    }
}
