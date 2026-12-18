---
name: gogo-kind-words-table
description: E8 2026-08-31 — one Kind × PropKey table in FanRust gogo (page::kind_row); unknown prop = error; any box has a plate; theme font_size= inside a block inherits
metadata: 
  node_type: memory
  type: project
  modified: 2026-08-31T09:50:25.258Z
---

E8 (user decisions 2026-08-31, FanRust gogo): per-kind property legality is ONE table,
`page::kind_row` / `legal` / `kind_words` in `crates/gogo-ui/src/page.rs`.
`Compiler::check_prop_kind` is the one gate (node lines, styles, theme kind defaults,
`when` responses incl. child-aimed ones checked at the move site, code controls).
An unknown word is G2001 (was G0042 until the GPAR61 renumber) as an ERROR with did-you-mean; a real word on the wrong kind is
G2002 naming the right word. User calls: `color=` on text refused (`font_color=`);
**any box has a plate** (background/corner/border legal + drawn on Label/Image/Layers/
stacks/code controls, covering the padding — reverses Godot's Panel-only fence);
code controls take the shared row only (own words = todo-gogo G13 LATER).
`theme font_size=/font_color=/font=` inside a block = subtree text defaults that INHERIT
(`Resolved::inherited`) — before E8 the page roots' `theme font_size=$fontNormal` was a
silent drop (labels drew at 15 instead of 14.29).

**Why:** silent drops (`Column value=3`, `Label cols=2`) and a hidden text-color fallback
violated "hidden semantics made visible"; a one-sentence plate rule beats exceptions.

**How to apply:** adding a PropKey = a `WORDS` row + a `kind_row` home (tests
`every_prop_key_is_read`, `kind_words_doc_is_current` regenerate gogo-design.md §8 —
paste the printed block). New other-dialect spellings go in `compile.rs::unknown_property`.
Related: [[gogo-design-goals]], [[gogo-placement-rule-flattened]], [[fanrust-experiment]].
