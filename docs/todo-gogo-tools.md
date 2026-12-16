# gogo tools — what Storvald gives a person who works on a `.gogo` file (2026-12-15)

Why this file exists: the user, 2026-12-15: "look at Godot's
implementation […] for developer tool capabilities and quality of life for
.gogo - toolbars, code, etc. add useful stuff to tracker". gogo's first
home was an addon for the Godot editor, whose panel had a toolbar, a text
editor, a live preview and the docs beside them. This file keeps what is
worth having in Storvald, in the order it can be built.

How it was produced: the addon's editor code and the names of its panel
tests were read whole on 2026-12-15. Nothing was run. Places are in the
addon: "panel" is its `editor/gogo_editor_panel.gd`, "assist" its
`editor/gogo_assist.gd`. The order, and every row marked NEW (the addon had
no such thing), is Claude's proposal.

Sources of truth: [todo-storvald-masterplan.md](todo-storvald-masterplan.md)
MP8 (a file shows in a tab) and MP25 (the preview beside it).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## Words

- **Text**: the `.gogo` file in its tab.
- **Preview**: the page that file makes, drawn by gogo in a pane beside the
  text.

## 1. With the preview (MP25)

| id | What the person gets | Status |
|---|---|---|
| GT1 | **The last good page stays** when a save has a mistake, with a line over it that says so, and the error with its line (panel:2743) | <span style='color:red'>TODO</span> BUILT 2026-12-16 with MP25's first step (the master plan's MP25 says how); PENDING - the user's eyes on it |
| GT2 | **Click in the preview, land on its line**: a "Pick" button for one click, Alt+click at any time. The box under the mouse gets an outline first. A part a widget brings opens the widget's own file (panel:4595, 4874) | <span style='color:orange'>PENDING</span> - the user's eyes on it; Alt+click LATER. BUILT 2026-12-16 (Claude's choices, for review): a Pick tool on the preview's toolbar; while on, a cover over the page takes the mouse, the box under it has an orange outline (the nearest box around it a line wrote), a click selects that line in the text and scrolls it into view, and Pick turns off. A box a widget of another file brings opens that file (as a link does: a temporary tab) at its line. Alt+click is not built: a press in the page is the page's. gogo `Runtime::select_places`, `Compiled::file_of`; TurboDot `PageUi::box_at`, `set_marks`. Tests: `a_line_and_its_boxes_point_at_each_other`, `a_box_names_the_file_its_line_is_in`; ten red checks with GT3's went red. CHANGED 2026-12-16 (the user: "Pick - I want a manual on off toggle, not reset after each pick"): Pick stays on after a pick, until it is turned off; PENDING - the build. BUILT 2026-12-16: Pick stays on after a pick, one box after another, until its button turns it off; the box under the mouse that is also the box picked has one outline. Test `a_line_and_its_boxes_point_at_each_other` (Pick stays on, then turned off by hand); two red checks went red |
| GT3 | **Click a line, see its box**: the box that line makes gets an outline in the preview, and follows it as it moves. Off while the file has a mistake, for the lines no longer match (panel:3791) | <span style='color:orange'>PENDING</span> - the user's eyes on it. BUILT 2026-12-16 (Claude's choices, for review): a click, a drag or a key that moves the text's selection outlines, in the accent color, each box the line it starts on makes (a widget's box made from this file's own widget too), in the same frame; the outline is drawn from the layout of the frame that draws it, so it stays on a box that moves; none while the last save has a mistake. gogo: a Document's `on:select=` (a new event word) and `Runtime::selection_start`. Tests: `a_document_says_when_its_selection_changes`, `a_line_and_its_boxes_point_at_each_other`, GPU `a_lines_box_is_outlined_on_the_screen` |
| GT4 | **Sizes**: fill the pane, or a phone, a tablet, a window, scaled to fit. The size picks the file's `when screen.…` looks as on a device (panel:4624, 4696) | <span style='color:orange'>PENDING</span> - the user's eyes on it. BUILT 2026-12-16 (Claude's choices, for review): a Toolbar over the page with Fill, Phone (412 by 915), Tablet (800 by 1280) and Window (1280 by 800); the page laid out at that size as on that device (its `when screen.…`, no safe area), drawn smaller to fit in the pane's middle, never larger than it is; a press, the mouse and the wheel reach the box drawn under them; the pick lasts while the file's pane is open, not between runs; held upright only; a child page inside the page shown is not made smaller. TurboDot `PageUi::set_child_page_size`, `to_window`, `to_page`, `fit`, `PageFit`; gogo `Draw::scaled_about`. Tests: `a_preview_tries_its_page_on_a_phone`, GPU `a_page_tried_on_a_phone_is_drawn_smaller`, two unit tests; six red checks went red |
| GT5 | **Test data for lists**: 0, 3 or 10 made-up rows for each `repeat`, made from the `$item.…` words its row uses. Without it a list is empty, for its rows come from Rust (panel:4233) | <span style='color:orange'>PENDING</span> - the user's eyes on it. the user, 2026-12-16: build now, with MP25's second step; DECIDED 2026-12-16 (the user, "do gt7 8 9 5 10 as you proposed"). BUILT 2026-12-16 (Claude's choices, for review): a group on the preview's toolbar, "0 rows", "3 rows", "10 rows", shown when the page has a `repeat`; 3 at the start of each preview (not kept between runs); a save keeps the pick. Each made-up item has the fields its row reads, of the type the first property that reads it takes: `text=$item.title` reads "Title 1", "Title 2" …; colors, lengths and true or false come round; a `value=` sits between its control's `min=` and `max=`; a `type=` field names each type of row in turn. A Tree's rows are a folder, then a leaf under it, with its folders open; a counted repeat shows its first rows as its file writes them; 0 shows the `empty { }` content. A field no made-up item fits (one that `text=` and `value=` both read) leaves that repeat with no rows, and the preview says nothing. gogo `Runtime::show_sample_rows`, TurboDot `FileOnlyPage::with_sample_rows`. Tests `a_repeat_shows_made_up_rows_in_a_preview` and four in gogo's `sample_rows`; ten red checks went red |
| GT6 | **Arrangements**: a menu with the file's own, shown when it has any; a pick moves the page as `go()` does (panel:4719) | <span style='color:orange'>PENDING</span> - the user's eyes on it. BUILT 2026-12-16 (Claude's choices, for review): a group on the preview's toolbar, "base" then the file's arrangements, shown when the file declares any; the picked one is lit; a pick moves the page as `go()` does; a save keeps the pick from the new page's first frame, while the file still declares it. TurboDot `FileOnlyPage::in_arrangement`. Test `a_preview_tries_its_arrangements_and_theme_variants`; five red checks with GT10's went red |
| GT7 | **A save keeps what you did in the preview**: a slider's value, a typed text, a switch, the arrangement (panel:2668) | <span style='color:orange'>PENDING</span> - the user's eyes on it. the user, 2026-12-16: build now, with MP25's second step; DECIDED 2026-12-16 (the user, as proposed): kept when the new page has the same boxes, else a fresh page; PENDING - the user's eyes on it. BUILT 2026-12-16: each save's page takes the state of the page it replaces when both have the same boxes, as a hot reload carries it (values, typed texts, switches, scrolls, the arrangement); a save that adds, takes away or renames a box shows a new page. TurboDot `FileOnlyPage::keeping_state`. Test `a_save_keeps_what_was_done_in_the_page`; four red checks with GT8's went red |
| GT8 | **Entrance animations on or off**, kept between runs. On, each save plays them again, which is how one is tuned (panel:208) | <span style='color:orange'>PENDING</span> - the user's eyes on it. the user, 2026-12-16: build now, with MP25's second step; DECIDED 2026-12-16 (the user, as proposed). BUILT 2026-12-16 (Claude's choices, for review): an "Entrances" switch on the toolbar, on at a first start, kept in `settings.json` (`plays_preview_entrances`); on, a page plays its `on:show` entrances when it shows and at each save; off, every box is in place at once; turned on, the page is made again and they play at once. TurboDot `FileOnlyPage::without_entrances` |
| GT9 | NEW **Force a state**: show the picked box `hovered`, `held`, `focused`, `selected` or `disabled` with no mouse on it | <span style='color:orange'>PENDING</span> - the user's eyes on it. the user, 2026-12-16: build now, with MP25's second step; DECIDED 2026-12-16 (the user, as proposed): the box picked stays picked, and a group of states shows it in one; PENDING - the user's eyes on it. BUILT 2026-12-16 (Claude's choices, for review): the box picked with Pick keeps its orange outline, and a group on the toolbar shows it "at rest", "hovered", "held" (hovered and held, as a press under the mouse), "focused", "selected" or "disabled"; the mouse cannot take the state away; a save that keeps the page's boxes keeps the pick and its state, one of other boxes ends the pick. gogo `Runtime::force_states`. Tests `a_picked_box_is_shown_in_a_state`, `a_forced_state_stays_until_let_go`; five red checks went red |
| GT10 | NEW **Theme variant and language**: a menu for each when the project has more than one (light and dark; a long German text) | <span style='color:orange'>PENDING</span> - the user's eyes on it. PENDING - the language. Theme variants BUILT 2026-12-16 (Claude's choices, for review): a group on the toolbar, "default" then the variants the page's files declare (`theme dark { … }`), shown when there is any; a save keeps the pick (TurboDot `FileOnlyPage::with_theme_variant`). FOUND: a `$value` in a placement word (`height=$tall`) does not follow the variant, one in `font_size=` does; not fixed. The language: a file compiled alone has no project translation table, and a project's table is its host's own format; a made-up language that makes every text longer is the proposal. DECIDED 2026-12-16 (the user, as proposed): a made-up language, every text about 40% longer; PENDING - the build. The `$value` FOUND above: FIXED 2026-12-16 (the user asked for it): a `$value` in a placement word follows the variant (test `a_size_from_a_value_follows_the_theme_variant`). The language BUILT 2026-12-16 (Claude's choices, for review): a "Longer text" switch on the toolbar, off at the start of each preview, kept through saves; on, the file is compiled again and every text its page shows is about 40% longer, its vowels with marks over them (`Save` → `Sávésá`, `Open file` → `Öpénöp fíléfí`): each word stays one word, as a long German word is, so a box cannot wrap it, and a letter with a mark is taller than the capitals. What was done in the page stays (the same boxes). A `text=`, a placeholder, a `when`'s text, a page value (`$title = "…"`) and a sentence's words (its marks and names stay) are made longer; a path (`res://…`), a font, a link's address, a number and a page value a picture or a font reads stay. A text with or without a translation key alike: most gogo files have none. Not made longer: a text code writes (the made-up rows of GT5 are data, which no language changes) and a sentence Markdown reads. gogo `Page::lengthen_texts`. Tests `longer_text_shows_a_page_in_a_made_up_language`, `every_text_a_page_shows_is_longer`, `a_page_value_a_font_reads_stays` and two of gogo's own; eight red checks went red |
| GT29 | NEW **A file of widgets shows its widgets**, one under another, each with its name, where it said "This file has no View" (the user, 2026-12-16: "can we get the widget instead?") | <span style='color:orange'>PENDING</span> - the user's eyes on it. BUILT 2026-12-16 (Claude's choices, for review): the widgets the file declares itself, not those of a file it `uses`, by name order, each at its defaults under a small gray line with its name, in a list that scrolls; a widget that cannot show alone says so ("Chip cannot show alone: …"); a file of `$values` and styles alone says "No View or widget to show.". Tests: `a_file_of_widgets_shows_its_widgets`, two unit tests; two red checks went red |
| GT30 | NEW **A page compiled alone shows its own words in a program set to another language**. FOUND 2026-12-16 by reading, while building GT10 (no test yet): a page compiled while a program runs (`FileOnlyPage::with_files`) numbers its translation keys from 0, and the program's language table is read by those numbers, so in a program set to German each text of the page with a `/key` would show the German of another of the program's keys. Storvald sets no language, so no one sees it today. Proposal: `PageWithFiles` takes the keys off its page's texts, which then show as written, as REFERENCE already says they do | <span style='color:lightgreen'>DONE</span> PENDING - the user's call on the proposal. DECIDED 2026-12-16 (the user: "GT30 - fix per your proposal"); PENDING - the build. FIXED 2026-12-16: `PageWithFiles::read` takes the keys off its page's texts and sentences (gogo `Page::drop_translation_keys`), which show as written under any language table. Tests `a_page_with_its_keys_dropped_shows_its_own_words` (before the fix the page's "Hello" read the table's key 0) and `a_page_read_with_its_files_has_no_translation_keys`; three red checks went red |
| GT31 | NEW **A page's pictures and fonts found where its program reads them**. The user, 2026-12-16: the preview of `FanRust/crates/app/ui/effect_select.gogo` said "Not found: res://assets/Images/Effects/colorize.jpg"; the files are in `FanRust/assets`. The preview read `res://` from the nearest folder with a `Cargo.toml` (`crates/app`), and FanRust's build reads it from its workspace's (`crates/app/../..`, its `build.rs`): each program says where in its own build. Proposal (Claude's, built for review): each folder with a `Cargo.toml` from the file's up is tried, and the one where the most of the page's pictures and fonts are wins, the nearest when as many | <span style='color:orange'>PENDING</span> - the user's eyes on it. PENDING - the build. BUILT 2026-12-16 as proposed: for `effect_select.gogo` the folders are `FanRust/crates/app`, `FanRust` (which has `assets/Images/Effects/colorize.jpg`) and the project's; an `atlas` line's file is read from the first folder that has it. Test `a_pages_pictures_are_found_where_its_workspace_keeps_them`; two red checks went red (the crate's folder alone; the workspace's winning when both have the files) |

## 2. Looking closer

| id | What the person gets | Status |
|---|---|---|
| GT11 | **What takes the mouse**: a tint over each box that takes input, so a dead button is seen at once (`gogo_input_overlay.gd`) | <span style='color:red'>TODO</span> |
| GT12 | **What each control holds**: a badge with its name, value and states, live: "volume · 0.42 · held" (`gogo_contract_overlay.gd`) | <span style='color:red'>TODO</span> |
| GT13 | **Why is it this size, here?** For the picked box: its size, what its parent gives it, which line or `when` says each property (panel:3778) | <span style='color:red'>TODO</span> |
| GT14 | **A notch**: a few cutout shapes, drawn as bars, that `padding=safe` makes room for (panel:4611) | <span style='color:red'>TODO</span> |

## 3. Reading the text, before it can be edited

| id | What the person gets | Status |
|---|---|---|
| GT15 | **Colored code** by what a word is: a kind, a keyword, a style, a property, a `$name`, a number. Any program's code: [todo-richtext.md](todo-richtext.md) RT12 (`editor/gogo_highlight.gd`) | <span style='color:red'>TODO</span> |
| GT16 | **A color's own color** beside it, for `#5B8CFF` and for `$accent` (panel:2107) | <span style='color:red'>TODO</span> |
| GT17 | **Ctrl+click goes to where it is written**: a `$name`, a `.Style`, a widget, a `uses` file, in another file too (assist:350) | <span style='color:red'>TODO</span> |
| GT18 | **The docs of the word you are on**, in a pane: gogo's cards (`docs/cards`), an example, and for an error its page of `docs/gogo-errors.md`. What you open by a link stays until you go back (panel:2777, 4374) | <span style='color:red'>TODO</span> |
| GT19 | **Find in the file** (Ctrl+F): how many, next, previous; the selected words are looked for first (panel:2025). For any text file | <span style='color:red'>TODO</span> |
| GT20 | **Open a file by a part of its name**, the last ones opened first (panel:2542). For any file | <span style='color:red'>TODO</span> |

## 4. Once a file can be edited

| id | What the person gets | Status |
|---|---|---|
| GT21 | **The preview follows the typing**, 0.15 s after a key, unsaved text of the files it `uses` too. An error waits for 1.5 s with no key, so the `But` of `Button` is no news; a text that is right again shows at once (panel:778) | <span style='color:orange'>LATER</span> |
| GT22 | **Completion** that knows the place: a kind's own properties first, then the rest; a property's words; the file's own styles, colors and animations; file names in `uses` (assist:555) | <span style='color:orange'>LATER</span> |
| GT23 | **A color picker** that writes into the text as the color was written: a name stays a name when its opacity alone changes, and a whole drag is one undo. The file's own colors are beside it (panel:2276) | <span style='color:orange'>LATER</span> |
| GT24 | **Format** moves the starts of lines only, at each save and paste. What was lined up by hand inside a line stays (`editor/gogo_format.gd`) | <span style='color:orange'>LATER</span> |
| GT25 | **Apply a fix** an error offers, as one undo (panel:4153) | <span style='color:orange'>LATER</span> |
| GT26 | **The file changed on disk** while it has unsaved changes: a bar asks which to keep. With none, the new text shows with no question (panel:1669). Needed most with an AI that writes the same files. For any text file | <span style='color:orange'>LATER</span> |
| GT27 | **Where a new line would land**: on an empty line, a mark in the preview between the two boxes around it (panel:3838) | <span style='color:orange'>LATER</span> |
| GT28 | **Put a card's example into the file** at the line you are on (panel:4333) | <span style='color:orange'>LATER</span> |

## Left out

- <span style='color:gray'>CUT</span> "Drag & Drop to Script View", the text
  kept the same in Godot's own editor tab, the import: Godot needed them.
- <span style='color:gray'>CUT</span> The panel in a window of its own: that
  is [todo-dock.md](todo-dock.md) DK14, for every pane.

## Learned there, kept here

Each was a report of the user's on the addon:
- The preview must look as the running program does: it takes none of the
  editor's own theme.
- A pane's width changes only when the person drags it.
- No warning sign that comes and goes with each key.
- A picker or a menu must not take the keyboard from the text.
