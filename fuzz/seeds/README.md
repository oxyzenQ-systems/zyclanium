<!--
  SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# fuzz seed anchors

Hand-built inputs the fuzz workflow copies into the working corpus
before every run - the tracked-definition law: a seed is a contract
(a shape the surface must survive from run one), a fuzzer discovery
is not (the grown corpus stays untracked, see fuzz/.gitignore).

- `comm_render/`: comm-buffer shapes a kernel tap can actually
  carry - NUL-padded names, escape sequences, DEL, all-NUL, and a
  full 16-byte buffer with no terminator.
- `json_escape/`: string shapes the writer must survive - quotes,
  backslashes, control bytes, newlines, and a valid UTF-8 multibyte
  string.
- `cli_parse/`: argv shapes (NUL-separated tokens) the parser must
  answer without panicking - help short-circuits, flag combos,
  out-of-range values, unknown tokens, empty flags.
