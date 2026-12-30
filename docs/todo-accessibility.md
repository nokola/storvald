# Accessibility — a screen reader reads what gogo shows (2026-12-22, refreshed 2026-12-30)

This file exists because the user asked for it on 2026-12-22: "build
accessibility with accessKit https://github.com/AccessKit/accesskit in gogo".
It serves the rule that a design point goes into a tracker the turn it is said.

How it was produced: from a read of the code. No screen reader was run for it
yet; checks that need one say READER.

Sources of truth it sums up: [cards/_accessibility.md](cards/_accessibility.md)
(what works today and what is missing), the cookbook's "How do I make my UI
accessible?", and the checks of the Godot version named in
`crates/gogo-ui/tests/godot_scroll_input.rs`.

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## What it must hold to

- With no reader on: no work and no allocation in a frame, nothing at the
  start.
- A page's file says nothing new for what gogo knows by itself: a Button with
  words has a name, a Slider its value. `accessibility_name=` names what has no
  words.
- What a reader presses does what a click does: the same handlers hear it.

## Overview

| id | What the person gets | Status |
|---|---|---|
| AX1 | The design: roles, names, ids, what sends an update and when | <span style='color:lightgreen'>DONE</span> 2026-12-22 (Claude), below |
| AX2 | gogo says what a page holds: a tree of named controls with their states (`gogo_ui::access`) | <span style='color:lightgreen'>DONE</span> 2026-12-22, build step 1 |
| AX3 | What a reader asks is done as a key or a click does it | <span style='color:lightgreen'>DONE</span> 2026-12-22, build step 2 |
| AX4 | TurboDot joins the pages of a window, and says only what changed | <span style='color:lightgreen'>DONE</span> 2026-12-22, build step 3 |
| AX5 | A window answers a reader on Windows and on a Mac | <span style='color:orange'>PENDING</span> - a person with VoiceOver on a Mac; Narrator: "tried sounds good" (the user, 2026-12-22); built 2026-12-22, build step 4; READER |
| AX6 | Text: a field's caret and lines, a Document's headings and links; the docs | <span style='color:orange'>PENDING</span> - the same person's ears on a Mac; Narrator: "tried sounds good" (the user, 2026-12-22); built 2026-12-22, build step 5; READER |
| AX7 | Linux, Android, live announcements, layers that cover all | <span style='color:orange'>LATER</span> |
| AX8 | A link in a sentence (a `Run`) is reached by Tab and pressed by Enter: today only by a press or a reader | <span style='color:lightgreen'>DONE</span> 2026-12-22, found 2026-12-22, asked 2026-12-22 (the user: "build all these") |
| AX9 | A new reply in the chat is read out by itself, and so is any text a page marks as live | <span style='color:lightgreen'>DONE</span> 2026-12-22 (the user: "Narrator - tried sounds good"); built 2026-12-22, asked 2026-12-22 (the user, with AX8) |
| AX10 | A text that is only read (the chat, a Markdown file, the docs) scrolls with the arrows, Page Up, Page Down, Home and End; before, a person with the keyboard alone read its first lines only, and Tab never reached a link further down | <span style='color:lightgreen'>DONE</span> 2026-12-22, found 2026-12-22 (Claude, in a test of GT18) |
| AX11 | Japanese, Chinese and Korean are typed with an input method (IME) wherever text is typed: tried with a real one, and the steps under "Typing with an input method" built | <span style='color:red'>TODO</span>, asked 2026-12-30 (the user: "add IME support todo") |

## Built

- AX2 and AX3 (2026-12-22): `crates/gogo-ui/src/access.rs` (`read_page`),
  `crates/gogo-ui/src/input/access.rs` (`Input::carry_out_ask`), checks in
  `crates/gogo-ui/tests/access.rs`. An id is a hash of the row's key and the
  place in the row (`Runtime::lasting_id`), not the bits of part 4 below.
- AX4 (2026-12-22): `crates/turbodot/src/access.rs` (`pages_to_read`,
  `Program::access_outline`, `Program::carry_out_ask`). A page in any box is
  read, not only one in a `ChildPage`: Storvald's panes hold theirs in a
  `Layers`.
- AX5 (2026-12-22): `crates/turbodot/src/access_kit.rs` behind the cargo
  feature `accessibility`; where AccessKit does not reach,
  `access_kit/none.rs`. AccessKit's own `accesskit_consumer` checks each tree in
  the tests. `scripts/access-check.ps1` reads a running example through
  Windows' UI Automation and presses, slides and picks: all well on
  2026-12-22, its tree there 10 to 24 ms after the first question.
  - Cost with nobody reading: 0.05 ms of a start, since a thread of its own
    loads Windows' part (3 ms before). No count of `perf/` changed.
  - Nothing asked by itself on this PC in the starts looked at: `asked` was in
    no log.
  - On macOS it builds and its tests pass on GitHub (2026-12-22, `250da37`);
    nobody has listened to it there.
- AX8 (2026-12-22): `crates/gogo-ui/src/input/links.rs`. The text has the
  focus and `Runtime::focused_link` says which of its links; a ring of the
  text's own color is around it. A Document is a stop itself, then each link
  in view: Tab through all links of a long chat would never reach the box
  under it. The arrows pass a sentence by. Checks:
  `crates/gogo-ui/tests/link_focus.rs`, TurboDot
  `a_reader_is_told_which_link_has_the_keyboard`.
- AX9 (2026-12-22): `host.platform.announce(words)`, a node that comes with
  Windows' and macOS' mark "say this". The chat announces each finished piece
  of a reply, what Claude asks with its choices, and why it stopped; not what
  tools did, nor a reply that still arrives. Nothing is built for it with no
  reader on. Checks: TurboDot `what_a_page_announces_is_said`, Storvald
  `what_claude_says_is_read_out`. Not heard yet by anyone.
- AX6 (2026-12-22): `crates/gogo-ui/src/access/text.rs`. A field: its lines
  and its caret, moved and typed at by the reader. A Document: its blocks in
  view, a task as its Check, links with their address. A Label's links.
  - Differs from part 7 below: a `Run` is told as a link too, and a reader
    presses it.
- A widget that is switched with a word on each side (`On | Off`) is told by
  the word it stands on: Storvald's stands at 0 for On, and a reader said
  "off".
- Rows are told in the order they show: their boxes are in the order they were
  made (found with Storvald's own tree).
- Storvald's controls each have a name; the check is
  `every_control_has_a_name` (`crates/storvald/tests/chat.rs`).

Not built, to say when somebody needs it:

- Where each letter is: a magnifier that follows the caret needs it.
- A terminal's text: it is one box named "Terminal".
- The rows and lines out of view, before a scroll.
- Closing a tab by the reader's own command; its "Close" button is there.

## Typing with an input method (AX11)

From a read of the code, 2026-12-30. Nobody typed with a real input method
yet (`docs/todo-richtext.md`, RT8.10: "Not tried with a real Japanese
keyboard").

Built today, on Windows, macOS and Linux:

- An `Input` and a Document that is typed in show letters being composed at
  the caret, with a line under them (`gogo_ui::Input::compose`,
  `Input::end_compose`).
- The list of choices shows beside the caret
  (`tell_where_letters_are_composed`, `crates/turbodot/src/start.rs`), in a
  pane's own window too (`start/more_windows.rs`).
- A program that shows inside another one gets them (`ToGuest::Composing`).
- Android differs: its keyboard hands whole texts (`Input::ime_replace`).

Steps:

- <span style='color:red'>TODO</span> **AX11.1 Try real input methods.**
  Japanese, Chinese (Pinyin), Korean and an accent typed before its letter,
  on Windows and on a Mac: in an `Input`, the chat's box, a Markdown file, a
  terminal, a pane in its own window. With Narrator on too: READER.
  USER SEES: not known. Each thing found becomes a step here.
- <span style='color:red'>TODO</span> **AX11.2 Letters being composed show in
  Storvald's terminal.** A terminal is a Surface: `Program::compose` returns
  false for it, so `App::input_method` hands it the decided letters alone.
  USER SEES: nothing in the terminal while they compose, and the list of
  choices where the caret of the last field was, since `Program::caret_box`
  is `None` for a Surface.
  Check: a test with no window composes "か" in a terminal and reads it at the
  terminal's caret.
- <span style='color:red'>TODO</span> **AX11.3 The word that is being chosen
  stands out.** winit's `Ime::Preedit` says which of the composed letters the
  list of choices is for; `App::input_method` drops it
  (`Ime::Preedit(composing, _)`).
  USER SEES: one line under a whole Japanese phrase, and no way to tell which
  word the list changes.
  Check: a page drawn to a picture shows that word's line thicker.
- <span style='color:red'>TODO</span> **AX11.4 Keys reach a control that is
  not typed in.** To check first: the window allows the input method always
  (`set_ime_allowed(true)`, `start.rs:3852`, `start/more_windows.rs:513`),
  also while a List or a Button has the keyboard.
  USER SEES, if so: with a Japanese keyboard on, a letter that is a shortcut
  starts composing, and does nothing until Enter.
  The repair then: allow it only while a field, a Document that is typed in or
  a terminal has the keyboard.

## The design (AX1)

Line numbers are those of commit `ad356db2`. AccessKit's code was read from its packages on crates.io.

### 1. Versions and hook-up

| Crate | Latest | Note |
|---|---|---|
| accesskit | 0.25.2 | plain data, depends only on `uuid` |
| accesskit_winit | 0.34.3 | wants winit ^0.30.5; the lock has 0.30.13, so **it fits** |
| accesskit_windows | 0.35.3 | `windows` 0.62, already in the lock |
| accesskit_macos | 0.27.3 | objc2 0.5, as winit uses |
| accesskit_unix | 0.24.2 | pulls in zbus and atspi, neither in the lock today |
| accesskit_android | 0.10.0 | jni 0.22.4, same as TurboDot |

**Dependency.** Use `accesskit_winit` with `default-features = false, features = ["rwh_06"]`. Windows and macOS then work, and Linux and Android get its empty adapter.

**Constructor.** `Adapter::with_direct_handlers(event_loop, &window, activation, action, deactivation)`. The proxy constructors need an event type that `EventLoop<()>` lacks. It panics if the window is already visible.

**Place: `crates/turbodot/src/start.rs`, after 3301-3303 (title bar) and before 3311 (`window_color::fill`).** The order matters because AccessKit subclasses the window too:
- `title_bar::take_title_bar_off` puts its procedure in first and leaves it. AccessKit goes over it and passes on everything but `WM_GETOBJECT`. No conflict.
- `window_color::put_procedure_in` comes from `redraw_cpu` (3320) and `cloak`. `stop_showing_pictures` (2605) later restores whatever was there before it. An adapter made after it would be silently removed.

**Rest of the hook-up:**
- Call `adapter.process_event(&window, &event)` first in `window_event` (3442). macOS and Linux need it.
- Make no adapter when `options.shot.is_some()`.

**Start cost (measured here, 4 warm runs from Python):** loading `uiautomationcore.dll` takes 1.0 ms and its first call 1.3 to 1.5 ms. Storvald is on screen at 42 to 43 ms (`docs/todo-assets.md:95`), so this counts.
- Make that first call (`UiaLookupId`) on a small thread spawned in `Loop::run`, at 1000. The adapter's own call is then about 5 µs.
- Run `scripts/start-times.ps1` before and after.
- If the load still shows, try `/DELAYLOAD:uiautomationcore.dll` plus `delayimp.lib`, printed beside `turbodot/src/build.rs:227`. I have not tested that with `windows`' raw-dylib imports.

### 2. Activation

- `request_initial_tree` runs inside the window procedure, possibly while `Loop` is borrowed. It must only set `Arc<AtomicBool> is_asked`, call `Waker::wake` (`hooks.rs:523`) and return `None`.
- AccessKit then shows a placeholder. The wake leads to `user_event`, a redraw, and the first full tree through `update_if_active`.
- `do_action` can come on another thread. It pushes to `Arc<Mutex<Vec<ActionRequest>>>` and wakes the loop.
- Until `is_asked`, a frame costs one check of a flag.
- **On Windows and macOS nothing ever says "off".** Once asked, it stays on until the program ends.

### 3. Mapping

**Name:** `accessibility_name`, else its own text, else the words of the Labels and named Images inside it. Words used as a name are then left out as nodes; controls inside stay. Read text with `look.prop(Text)` plus `locale::display`, as `layout.rs:1212` does. `Runtime::text_of` misses `when` writes.

**Every control:** `disabled` from `rt.disabled`, and the asks Focus (if `takes_keys`) and ScrollIntoView.

| Kind | Role | Value and state | Asks |
|---|---|---|---|
| View (page root) | GenericContainer; Dialog + modal for an overlay page with `is_modal` | | |
| Button | Button | toggled if `toggle_mode` | Click |
| Check | CheckBox | toggled | Click |
| Toggle | Switch | toggled (`toggle_on`, input.rs:2430) | Click |
| Radio | RadioButton | **toggled** (Windows ignores selected here), place | Click |
| Choice | RadioGroup | set size | |
| DropDown | ComboBox | value = picked words, expanded | Click, Expand, Collapse |
| its list / rows (`is_drop_row`) | ListBox / ListBoxOption | selected, place | Click |
| Slider | Slider | number, min, max, step | Increment, Decrement, SetValue |
| `page.behaviors` root | Slider (Number) or Switch (Bool) | from `live_behavior` | as those |
| Input | TextInput / MultilineTextInput | value, placeholder | SetValue, ReplaceSelectedText, SetTextSelection |
| List / ListItem | ListBox / ListBoxOption; List / ListItem with `select=off` | selected, multiselectable, place, set size | Click; scroll on the list |
| Tree / TreeItem | Tree / TreeItem | level (from 0), expanded unless `LEAF`, selected, place | Click, Expand, Collapse |
| Tabs / Tab | TabList / Tab | selected, place | Click |
| Pane | TabPanel | name = its tab's words | |
| Toolbar | Toolbar | | |
| Splitter | Splitter | | Increment, Decrement |
| Menu / MenuItem | Menu / MenuItem | keyboard_shortcut = `keys=` | Click |
| Label | Label | text goes in **value**, not label | |
| Run or code link that can be pressed | Link, child of its Label | url | Click |
| Document | section 7 | | |
| Image, Rectangle, Circle, Arc, Gradient | Image, **only if named** | | |
| Surface | Canvas, only if named or focusable | | |
| ChildPage | GenericContainer holding the child page's root | | |
| Scroll | ScrollView, clips | | scroll |
| Panel, Column, Row, Flow, Layers, Grid, GridRow, Tiles, Slot, Seat, Custom, Popup, Dock | Group if named or focusable; else left out, children move up | | |
| Repeat, Gap, Skip, Empty, Divider, plain Run, AdBanner | left out | | |

**Never in the tree:**
- nodes that are `gone`, `hidden` or `tree.is_off` (`is_out_of_sight`, input.rs:1793);
- rows of a plain List more than one view length away, except the focused one.

### 4. Node ids (u64)

- **Bits:** 63 = part of a text. 52-62 = page number. 28-51 = row number, or line/block number for a part. 0-27 = node index, or its offset inside the row. Page number 0 is the window's own; its root is id 1.
- **Page number:** from a small table keyed by `(owner, PageId, resolve_changes().serial >> 32)`. That serial block is unique per Runtime (`first_serial`, runtime.rs:93-102). A reused page slot therefore gets new ids, and so does a hot reload if it starts a new serial block (check this).
- **Row number:** windowed rows recycle nodes, so a node index is not stable. Keep `HashMap<(parent row, repeat, ItemKey), u32>` per page, only while a reader is on. The item comes from `window_row_around` (runtime.rs:3739) or `item_key`. Rows with no key use the slot.
- **Place and set size:** `WindowItem::place` and `RowWindow::shown.len()`. Only rows that are made become nodes.

### 5. Asks reach the existing input

New `crates/gogo-ui/src/input/access.rs`, an `impl Input` like `input/menu.rs`:

`pub fn carry_out_ask(&mut self, page: &mut Page, rt: &mut Runtime, f: Frame<'_>, measure: &dyn TextMeasure, node: NodeId, ask: AccessAsk) -> EventList`

It starts with `follow_runtime` and returns nothing for a disabled or out-of-sight node.

| Ask | Reuse (input.rs unless named) |
|---|---|
| Click | open menu line: `pick_menu_item`. Behavior: `run_key_action(Activate)`. Else `grant(by_key = true)` (3353), then `activate_focused` (3481). Run: push `Activate`. Code link: push `RunActivate`, which opens the url (page.rs:1755) |
| Focus | `grant(by_key = true)`; it also scrolls into view |
| Increment / Decrement | `grant`, then `key(Right / Left)`; for a Splitter that stacks up and down, `Down / Up` |
| SetValue, number | split the tail of `step_slider` (3446) into `commit_slider(v)`; for a behavior `Cx::set_value` + `land_behavior_write` |
| SetValue, text | `grant`, then `ime_replace(text, len, len)` (4040): keeps `max_length`, raises `edit` |
| ReplaceSelectedText / SetTextSelection | `paste` (3945) / `select_letters` (4563) |
| Expand / Collapse | Tree: `rt.write_opened` + `Open`, as the arrow keys do. DropDown: `open_drop_down` / `close_menu` |
| ScrollIntoView | `Input::scroll_into_view` (3406) |
| Scroll by a page | `rt.set_scroll`, as `PageUi::scroll_by_wheel` |
| ShowContextMenu | `grant`, then `key(Menu)` |

**TurboDot side:** `Program::carry_out_access_ask(id, node, ask)` does what `Program::key` (2857) does: set `last_input_secs`, run it, call `take_focus_from_the_rest(id)` (1954), then `hand_events` one event at a time. The loop drains the queue in `redraw` after line 2693, then calls `after_program_input` and `keep_frames_for(FRAMES_AFTER_INPUT_SECS)`.

Do not use `Program::tap`: it hits whatever lies on top at that point.

### 6. When to send

- **Where:** end of `frame_ui`, after `title_bar::note_place` (2356). CPU and GPU frames both pass there.
- **What changed:** compare a small list per drawn page: `(PageId, PageUi::layouts, pose, fit)`, plus window size, scale and focus. `layouts` (pages.rs) already counts every layout. Read only pages whose count moved, then compare node by node with what was sent and send the differences.
- **Pace:** at most every 50 ms while things move, focus changes at once. When one is held back, set `is_owed` and keep frames coming until it is sent.
- **Coordinates:** bounds stay in page epx. The window root carries `scale(px_per_epx)`; each page root carries pose and fit. A sliding page then changes one node.
- **Focus:** in an open menu its current item, else `stack.focused()` + `input.focused()`, else the root. The focus id must be in the tree, or AccessKit panics.
- **Covered pages:** walk `stack.order` from the top and stop after the first back-stack page with `is_modal`, the rule `Program::tabs_key` uses (2953). Skip pages asleep or in hidden boxes (`is_in_hidden_box`).

### 7. Text, first version

- **Input:** value plus one TextRun per hard line, letter lengths by `gogo_edit::letter_start` (an emoji is one letter), caret and selection from `rt.caret` / `rt.selection`. Cap at 10,000 letters.
- **Document, read only:** role Document. One child per block in `DocumentView::shown`: Heading with level, ListItem, or Label. Links from `view.taps`. Cap 4,000 letters a block.
- **Document, `editable=true`:** MultilineTextInput with one TextRun per **shown** line, and the caret when it is on one. Never the whole text.
- Reading on past the view needs a scroll. Say so in the docs.

### 8. Where it lives, cost, tests

**gogo-ui:** new `src/access.rs` with its own plain types (`AccessNode`, `AccessRole`, `AccessAsk`, `AccessId`, `AccessPage`, `AccessRows`) and `read_page(page, rt, input, frame, rows, out)`. Own types, as `Draw` is, because gogo-ui promises one outside dependency and AccessKit breaks its API every few months.

**turbodot:** new `src/access.rs`:
- the walk over pages, under feature `ui`;
- the map to AccessKit types, the comparison and the adapter, under a new default feature `accessibility = ["window", "dep:accesskit", "dep:accesskit_winit"]`.

**Size:** my estimate is 0.3 to 0.6 MB on a 37.5 MB `storvald.exe`. Measure it.
- Measured 2026-12-22: 38.1 MB, against 37.5 MB for a build two hours older
  that also lacks pasted pictures and Alt+Left.
- A start on a project, release, in turns, 16 each: the window with its page at
  56 ms (54 to 59) at `250da37`, 57 ms (53 to 61) at `03f3add`, before the
  zoom, the pictures and this.

**No window needed:** `Program::access_outline() -> String`, one line per node (`Button "Undo" disabled [press focus]`), beside `PageUi::outline` (page_ui.rs:888). Agents can use it too.

**Valid trees:** dev-dependency `accesskit_consumer`. Feed it the first tree and every update; it panics on a missing child, a duplicate, or a focus not in the tree.

**Real check on Windows:** a `scripts/access-check.ps1` using .NET's `UIAutomationClient`, which loads in this PC's pwsh 7.7.1.
1. Start `examples/widgets` with its own data folder and find the window by process id.
2. Poll until there is more than the placeholder.
3. Compare names and control types with a list.
4. Call `InvokePattern.Invoke()` and `ValuePattern.SetValue`, then read the result.

It sends no mouse or keys, but the window opens and takes the foreground.

### 9. Risks, later, build order

**Risks**
- **"Reader on" may be true with no reader.** Anything that queries the window turns it on. `UiaClientsAreListening` returned 1 here; I did not check what was running. Do not gate on Windows' screen-reader flag: Microsoft says Narrator does not set it. Keep updates cheap, log `TURBODOT_ACCESS asked`, and see whether it appears on this PC.
- **A wrong tree stops the program,** since AccessKit panics. Hence the consumer test on every kind.
- **Android:** AccessKit's built-in class loader needs Android 8 (API 26), and TurboDot's minSdk is 24. Make no adapter below 26. `Waker` does not end `park()`; a call to `IdleWait.noteSignalQueued` is needed. I did not confirm the `mSurfaceView` field in games-activity 4.4.0.
- **macOS** cannot be checked here.

**Later:** Linux (its own feature, zbus), Android, live announcements (needs a new word in gogo), what Storvald's terminal Surface says, dialogs drawn as a Panel inside one page, layers that cover all, closing a tab by ask, a build warning for a button with no words.

**Build order**
1. **gogo-ui tree.** `access.rs`, roles, names, states, ids. Remove `AccessibilityName` from `UNREAD_BY_DESIGN` (page.rs:3101) and add `access.rs` to the readers at page.rs:4673. Tests: new `tests/access.rs` in `suite.rs`, one page per kind; the skipped `a11y.role-mapped`, `row-roster` and `rows-not-internal` checks; ids stay the same as a 10,000-row list scrolls.
2. **Asks.** `input/access.rs`. Tests: each ask raises the same events as the key or tap; disabled does nothing; `a11y.click-activates`.
3. **Pages in TurboDot.** Walk, `access_outline`, comparison, `carry_out_access_ask`. Tests: stacked, modal and child pages; valid trees through the consumer; a still frame sends nothing; allocation and perf counts unchanged with no reader.
4. **Window.** Feature, adapter, warm-up thread, queue, pace. Tests: a `debug_redraw` loop with a queued ask; `access-check.ps1`; start times and exe size before and after; the title bar still drags, snaps and maximizes.
5. **Text and docs.** Section 7, with tests on a 50,000-line Document (node count stays near the view). Update `docs/cards/_accessibility.md`, `docs/cards/List.md:108`, `docs/COOKBOOK.md:337`, `docs/gogo-design.md:372` and `docs/todo-accessibility.md`. Leave a READER check with Narrator or NVDA for the user.

If the night runs short, 1 to 4 with an Input's plain value is already useful.
