# A new gogo word that is true or false starts with a verb

The user, 2026-12-29, about `pane_windows=true`, the word Claude had picked
alone for a Dock: "What is pane_windows? Can we add a storvald system rule
for bools to start with verb?" Asked whether it holds for gogo's words too:
"Code and new gogo, except for cases where single common word might work
e.g. editable". The word became `can_drag_panes_out=true` ("Use can drag
panes out").

The user, 2026-12-29, once a Dock and its windows read as one thing: "Maybe
we rename `can_drag_pane_to_new_window`". The word is
`can_drag_pane_to_new_window=true` since then: it also says where the pane
goes.

- A new property word whose value is `true` or `false` leads with a verb:
  `can_drag_pane_to_new_window=`, `show_under_system_title_bar_macos_linux=`.
- One common word that already reads as yes or no may stand alone:
  `editable=`, `disabled=`, `multiline=`.
- The words gogo has stay as they are: a rename breaks every `.gogo` file,
  FanRust's too.
- The same for code is in `.claude/rules/human/code.md` (Names), and for
  every project in Storvald's own rule
  `crates/storvald/system/rules/bool-names.md`.

**Why (Claude's reading):** the user could not tell from `pane_windows=true`
what `true` does. A verb says it on the line.

**How to apply:** in the table of candidates for a new word
(`gogo-keyword-newcomer-test.md`), offer only verb-led names for a bool, or
one common word, and say which of the two each is.
