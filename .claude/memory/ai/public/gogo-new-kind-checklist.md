---
name: gogo-new-kind-checklist
description: What a new gogo kind, word or host-raised state touches, and which tests name what is missing; open before adding one
metadata:
  type: project
---

A new gogo kind (`TitleBar`, `WindowButton`, Storvald `d7278b9`, 2026-12-29) builds after two exhaustive matches are fixed (`layout.rs` `content_min`, `reshape.rs` `is_held_by_code`). The rest is found by tests, not by the compiler. Run `python scripts/test-changed.py` and expect these:

- `completion::explained::tests::every_word_has_one_short_sentence`: a sentence of 85 letters at most for each kind and word (`completion/explained.rs`).
- `page::tests::every_prop_key_is_read`: a word only a host reads goes in `UNREAD_BY_DESIGN` (`page.rs`).
  The test looks for `PropKey::<Word>` in eight files only (`layout.rs`, `draw.rs`, `runtime.rs`, `input.rs`, `anim.rs`, `compile.rs`, `placement.rs`, `access.rs`): a read in another file (`tab_drag.rs`, `dock.rs`) does not count. Read the word in one of the eight, as `input.rs` reads `CanDragPaneToNewWindow` before it calls into `tab_drag.rs`.
- `docs_examples` `every_page_zooms`: the docs example of the new word runs at `zoom=2`, pressed and dragged. A size that a host tells in the page's epx and that gogo writes as a property is written divided by the zoom of the box it lies on (`Dock::write_looks`, a pane window's size), or it shows twice as large.
- GitHub's perf job: each new row of `page::WORDS` costs a page's compile about 7,000 instructions (`compile_controls_page` +0.22 %, past the job's 0.2 %): the compiler compares a word with every row. The job is red once and green at the next push. Parked in `docs/todo-windows.md`/WN20; say so in the report.
- `completion::every_line_offered_is_taken` (`tests/completion.rs`): a kind that needs a word or a place gets a row in `room_in` and `shortest`, and `completion/rows.rs` `push_kinds` must not offer it where it does not build.
- `vscode_grammar`: a word the grammar colors as a state must be refused as a widget's name: add it to the parser's list of reserved words (`parser.rs`).
- `docs_tables`: a `## G<code>` entry in `docs/gogo-errors.md` (then copy it to `crates/storvald/assets/gogo-errors.md`), and the kind-words block of `docs/gogo-design.md` (the test prints it).
- Storvald `gogo_docs::tests::every_page_is_reached_from_home`: each new card under `docs/cards` is listed in `docs/cards/_home.md`; then write `assets/gogo-docs.md` again (`STORVALD_WRITE_DOCS=1`, test `the_carried_docs_are_the_cards_and_the_cookbook` in `--test suite`).
- A new event word (`on:<word>=`): a card `docs/cards/event/<word>.md`, a line on `docs/cards/_home.md`, the events table and the control's part of `docs/REFERENCE.md`, `completion/explained.rs` and `completion/rows.rs`, and the two test printers that list every `EventKind` (`tests/godot_controls.rs`, `tests/pointers.rs`). Storvald's own tests name a missing card: `cargo test -p storvald --lib gogo_docs`. gogo's tests alone pass without it.
- `perf/expected_counts.txt`: a count that moves names a cost. Read it before writing the file again (`cargo run -p storvald-perf -- write-expected`): 2 more allocations in a page's compile were rows the new kind had been given in the theme's table of defaults, see below.
- A new field of `Page` also goes into `StaticPage`, `from_static`, `emit.rs`, `reshape.rs` (when it holds a node), `tests/reload_kit/mod.rs`, and TurboDot's checked-in test pages (`TURBODOT_WRITE_LOOP_PAGE=1 cargo test --test loop_page` in `crates/turbodot`).
- A `template <Word>` in a kind that had none (`template CodeBlock` in a Document): `reshape.rs` (`match_templates`, `check`) and `Runtime::remake_rows` decide what a save of that template does to a running page, or the save is refused or crashes the page; `completion/rows.rs` offers it; `access/text.rs` or `access.rs` reads its boxes to a screen reader. `Runtime::is_picture_played` counts a row with no item as unseen, and a template's rows have none: a picture with `is_playing=true` stood still in them until it knew (`template Bullet`). In `emit.rs` write an enum's type out (`TemplateOf::Bullet`): a page's code has all property keys by their short names, and only a built page shows the clash. Nothing but a test you write names these.
- Any change to what gogo writes for a built page (a field, a row of the theme's table, the order of words): write TurboDot's checked-in test pages again, same command. `cargo test -p turbodot --lib` does not run the test that compares them (`--test loop_page`, `built_test_pages_are_current`): run `cargo test -p turbodot` whole. Missed once, GitHub's test jobs were red on every system (Storvald `a9095d8`).

How to keep it cheap:

- A kind that lays out as another one: add it beside that kind in each match (`Kind::Row | Kind::Toolbar | Kind::TitleBar`). Do not map it in `layout::laying_kind`: that runs for every box of every layout.
- A kind that is a Button with one more thing: `Kind::is_button()` names every such kind once.
- A state that only a host raises on one kind is a declared state of that kind, as `ad_loaded` is an AdBanner's and `maximized` a WindowButton's (`Compiler::node` pushes it on `custom_state_stack`; the host calls `Runtime::set_custom`). It costs no state bit and none of the twenty places a built-in state is named.
- What a host must find on a page without a search goes into a field the build writes (`Page::title_bar`): a search of every node at each page's make shows in the perf job.
- New words go last in `PropKey` and `WORDS`, before `Other`.
- Give a new kind no rows in the theme's table of each kind's text defaults (`compile.rs`, the list `[Kind::Label, Kind::Button, …]`). `Page::kind_default` scans every row at every read: `WindowButton` in that list cost 0.3 to 1.2 % in 17 counts of GitHub's perf job (Storvald `d7278b9`). A kind with no rows takes the Label's (`Resolved::kind_default_of`).

Related: `gogo-kind-words-table.md`, `perf-regression-suite.md`.
