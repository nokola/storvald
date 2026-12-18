---
name: gogo-new-word-collision-checks
description: "READ BEFORE ADDING a gogo state, event or prop word - four collisions that only show late (found building Tree, 2026-12-15)"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 39c9b67a-6942-42b6-bd70-5148b97707d8
  modified: 2026-12-15T11:22:25.254Z
---

Before naming a new gogo state word, event word or property key, check these four. Each one cost a rename while building the Tree (Storvald `127006a`, 2026-12-15). My own findings, not the user's words.

1. **A state word cannot be an arrangement name.** `expanded` and `open` are the arrangement names the docs' examples and FanRust's toolbar use (`arrangement expanded`). Grep `arrangement <word>` and `when <word>` in Storvald `docs/`, `examples/` and FanRust `crates/app/ui` first. The Tree's state became `opened`.
2. **An event word cannot be a signal name** (G0077). A word added to `EVENTS` in `compile.rs` stops every `signal <word>` from building. TB15's `close` and the Tree's `open` did this.
3. **Generated code glob-imports `Kind::*`, `PropKey::*`, `State::*`, `Value::*` …** A variant name used in two of those enums is ambiguous only in a BUILT page (the tour fails, gogo-ui's own tests pass). Name the key apart: `PropKey::SelectedProp`, `PropKey::LeafProp`.
4. **A value an item or code writes is over every `when`.** A part that a state must change (a row's arrow text) has to be written in the file, not bound to `$item.<field>`. To let a row's own fact change a look, make the fact a STATE (`leaf=` is a word and a state, as `selected=` is).

**Why:** each showed only after the feature was built and a docs test, the tour, or FanRust's pin check ran.

**How to apply:** run the greps and build the tour page before settling a word; see [[gogo-keyword-newcomer-test]] and [[gogo-proposal-examples-must-build]]. State bits are `u16` since the Tree (nine used: HELD … LEAF).
