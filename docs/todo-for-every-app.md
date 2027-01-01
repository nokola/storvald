# What Storvald has that every app could use — the move into TurboDot and gogo (2026-12-22)

Storvald grew parts that any app or game wants: it updates itself, keeps its
settings, finds words in a text. While they live in `crates/storvald`, the next
app writes them again. The user, 2026-12-22: "audit things like app auto-upadte
and others that can be part of gogo or turbodot if not already to enable similar
experiences for other apps, not just storvald and report".

Produced by reading every file of `crates/storvald/src` by its head, its types
and what it uses of `AppState`, and searching `crates/turbodot/src` and
`crates/gogo-ui/src` for the same thing. Nothing was run. Read by their heads
only: `chat.rs`, `agent.rs`, `claude_code.rs`, `sessions.rs`,
`conversations.rs`, `offer.rs`, `ai_files.rs`, most of `project_page.rs`.

Sources: the code, [todo-updates.md](todo-updates.md) (UP8, UP15),
[todo-storvald-masterplan.md](todo-storvald-masterplan.md).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

Every row is PROPOSED (Claude, 2026-12-22) but these, which the user picked the
same day: EA2, EA3, EA6 ("yes to small ones"), EA1 ("do this too: Auto-update,
with restart, "What changed" and going back"), and "Build EA11, EA12, EA13".
EA5 the same day, after "how does Tree work today for using? I assumed tree is in
gogo not in storvald": "yes, no uses like Tree, and go on with my picks".

| Title | Pri | Status | Size | If left as-is (what another app's user hits) |
|---|---|---|---|---|
| EA1: The app updates itself, restarts, says what changed, can go back | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-22 | medium | They look for a new version by hand |
| EA2: A crash or an error leaves a note, on a PC too | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-22 | small | The window is gone, and nothing says why. Storvald's too |
| EA3: Settings on the disk, whole or not at all | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-22 | small, then medium | A power cut leaves a half-written file, or each app writes this again |
| EA4: A second start brings the open window to the front | P2 | <span style='color:red'>TODO</span> | medium | Two windows write one settings file, and the last one closed wins. Storvald's too |
| EA5: Widgets that come with gogo: find bar, On/Off switch, progress bar | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-22 | medium, then small each | Each app copies the files, and a fix reaches none of them |
| EA6: Arrows and signs show as signs | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-22 | small | "→" is an empty box |
| EA7: `cargo turbodot check-pages` and `draw-page` | P2 | <span style='color:red'>TODO</span> | medium | Claude sees an app's pages only on a PC that has Storvald |
| EA8: The app builds itself while it is changed | P3 | <span style='color:red'>TODO</span> UP15 | medium, after EA1 | Its maker builds and starts it by hand |
| EA9: Pages and tabs come back at the next start, on a PC | P3 | <span style='color:red'>TODO</span> | medium | The app opens on its first page |
| EA10: A text file read and saved with its own line ends, and two changes to it merged | P3 | <span style='color:red'>TODO</span> | small | An app with an editor writes 500 lines of it again |
| EA11: Zoom levels that are kept and hold in every page | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-22 | medium | Ctrl and the wheel zoom one page until the app closes |
| EA12: Delete to the recycle bin | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-22 | small | A deleted file is gone |
| EA13: A page's own thread wakes the window | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-22 | small | News shows once the mouse moves, until the app's maker finds `Hooks` |
| EA14: A terminal box | P3 | <span style='color:orange'>LATER</span> | large | No terminal in another app: a crate of its own |
| EA15: `host.settings`: the app's own type, written a moment after its last change | P3 | <span style='color:red'>TODO</span> | medium | Each app reads, writes and times its settings file by hand |
| EA16: Storvald says at its next start that it crashed | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-22 | small | Storvald is gone, and opens as if nothing was: `crash.txt` is found by who knows of it |
| EA17: Zeroed memory costs a fill by hand in an app that counts its allocations | P3 | <span style='color:red'>TODO</span> proposal | small | A large buffer of zeros, such as a picture's, takes longer to make, and each of its pages is in memory at once |

## P1 — first

- P1 · <span style='color:lightgreen'>DONE</span> 2026-12-22 · **EA1: The app updates itself,
  restarts, says what changed, can go back.** `update.rs` (326 lines),
  `update_check.rs` (719), `unzip.rs` (78), `what_changed_page.rs` (34). Tied to
  Storvald by values: the build's number, the public key, the program's name,
  the repository, the rules and skills in the list. TurboDot has nothing of it;
  its web client is there (`web_pictures`). Designed in UP15: any web server.
  - DONE 2026-12-22: `host.updates`, `StartOptions::updates_from` and
    `cargo turbodot release`, the cargo feature `updates`; Storvald runs on the
    same parts. What was built and tried: UP15 in
    [todo-updates.md](todo-updates.md).
- P1 · <span style='color:lightgreen'>DONE</span> 2026-12-22 · **EA2: A crash or an error leaves a
  note, on a PC too.** TurboDot's `panic::install_panic_hook` writes
  `crash.txt`, and only `plain_start` on Android calls it. No PC program sets a
  logger either: each `log::warn!` of TurboDot and Storvald goes nowhere, and
  `mail_log` attaches nothing there (`device.rs`).
  PROPOSED: TurboDot's start does both on a PC, in the app's data folder, and
  the next start can ask for the note.
  Check: a program that panics leaves the note, and the next start reads it.
  - DONE 2026-12-22: `turbodot::start` on a PC writes `crash.txt` (when, the
    message, its place, the way there) and `log.txt` (the run's warnings, 1 MB
    at most, of the GPU's crates their errors alone) into the app's data folder;
    `turbodot::take_crash_note(folder)` hands the note over once. A logger that
    the app set first stays. Tests: `a_crash_leaves_its_note`,
    `warnings_go_into_a_file_of_the_run`. Storvald shows nothing of it yet: a
    line at the next start is EA16.
- P1 · <span style='color:lightgreen'>DONE</span> 2026-12-22 · **EA3: Settings on the disk, whole
  or not at all.** `settings::write_whole` has nothing of Storvald's in it, and
  TurboDot writes the same way in two private places (`restore.rs`,
  `window_place.rs`). First that function, public, for all three. Then
  `host.settings`, a type of the app's own, written a moment after the last
  change.
  Also: a settings file that cannot be read starts Storvald as new, and says
  nothing.
  - DONE 2026-12-22: `turbodot::write_whole(file, contents)`, for all three and
    for every file Storvald keeps. The call takes no longer than before: a
    thread then has the disk hold it (`flush_soon`), so a power cut leaves no
    file of zeros. A settings or tabs file that cannot be read is kept as
    `<its name>.unreadable`. `host.settings` is EA15.

## P2 — next

- P2 · <span style='color:red'>TODO</span> · **EA4: A second start brings the
  open window to the front.** Nothing looks for a running copy. An option of
  TurboDot's start, off for a program that wants two windows. A debug build
  beside the installed Storvald must stay possible.
- P2 · <span style='color:lightgreen'>DONE</span> 2026-12-22 · **EA5: Widgets that come with
  TurboDot.** `uses` takes a path from the file, so a widget cannot come from a
  crate: the tour example and the cookbook each have a copy of `ProgressBar`.
  A change of the language: `uses "turbodot:find_bar.gogo"`, and what colors
  they take is a question of its own (Storvald's use `look.gogo`). Then
  `find_bar.rs` with its file, `on_off_switch`, `progress_bar`, and the box
  "Close anyway?" (`shell_page.gogo`).
  - DECIDED 2026-12-22 (the user): gogo's own widgets are words of the language,
    as `Tree` is: `FindBar`, `OnOffSwitch`, `ProgressBar` need no `uses`. gogo
    reads one's text the first time a page writes its name; a widget of the same
    name in the app's own files is used instead. `uses "<crate>:<file>"` waits
    for the first widget of another crate, TurboDot's too.
  - DESIGN 2026-12-22 (Claude), in three steps:
    - **EA5.1, `ProgressBar` and `OnOffSwitch`**: `gogo-ui/src/own_widgets/`,
      a `.gogo` file each, compiled into gogo. Colors are the palette's words
      (`accent`, `text`, `border`, `panel`), so a program's `theme { accent = … }`
      reaches them, and `theme { ProgressBar .ThinBar }` restyles all of them.
      A switch's `value=1` is On, as a `Toggle`'s: Storvald's own counted Off as
      1, since "On" stands at the left. For that a slot may run from the right to
      the left, `automatic=position by $value in $max..$min`. `on:changed=`
      carries the side; code turns it with `ui.set_checked`.
      Their `<Widget>Names` are types of gogo's, the same in every program.
    - **EA5.2, `FindBar`**: one signal, `on:asked=Find`, and `turbodot::FindBar`
      does the work: `find.handle(host, NAMES.notes, &event)`, and a line each in
      `shortcut`, `back` and `after_layout`. Storvald's own bar becomes it.
    - **EA5.3, the tools**: the editor's list offers them, F1 and Home have
      their cards, and the three copies in Storvald, the tour and the cookbook go.
  - DONE 2026-12-22, all three. A screen reader and the arrow keys follow a
    switch with "On" at the left. A switch written `value=1` is `selected` from
    its first frame, and `set_value` keeps `selected` in step (each was the
    page's work). `Program::shortcut` passes a layer that takes no shortcut: in
    the tour a toast over the page kept Ctrl+F from it.
    Checks: `own_widgets.rs` in gogo's tests, `a_switch_may_have_its_on_at_the_left`,
    `an_on_off_switch_says_its_word`, `gogos_own_widgets_are_words_of_the_language`,
    the tour's `ctrl_f_finds_words_in_a_text`; Storvald's own as before.
    "Close anyway?" stays Storvald's: a `Popup` with two buttons is three lines.
- P2 · <span style='color:lightgreen'>DONE</span> 2026-12-22 · **EA6: Arrows and signs show as
  signs.** `symbol_font_files` in Storvald's `lib.rs` knows where Windows, macOS
  and Linux keep a font with them. TurboDot has the call that takes one
  (`add_fallback_font_file`) and could look by itself. The macOS and Linux
  places are untried.
  - DONE 2026-12-22: `turbodot::start` takes the font on every PC
    (`Program::add_symbol_font` for a program with no window). The places on
    macOS and Linux are untried as before.
- P2 · <span style='color:red'>TODO</span> · **EA7: `cargo turbodot check-pages`
  and `draw-page`.** `page_commands.rs` (300) and `preview_page/compiled.rs`
  (601), Storvald's commands since AD8 and AD9. They draw through Storvald's own
  program; `turbodot::Gpu::draw_program` and `FileOnlyPage` do the work. The
  skill `see-pages` then works in any project.
- P2 · <span style='color:lightgreen'>DONE</span> 2026-12-22 · **EA13: A page's own thread wakes
  the window.** Only `Hooks` gives a `Waker`; `Host` has none, so Storvald has
  `WindowHooks` to hand it on. `host.waker()` would do.
  - DONE 2026-12-22: `host.waker()` in a page and in the app's state,
    `program.waker()` before the window is there. Storvald uses it in place of
    a closure of its own, and `WindowHooks` hands on nothing. A `Waker` in a
    program with no window does nothing, so no `Option` around it.

## P3 — when an app asks

- P3 · <span style='color:red'>TODO</span> · **EA8: The app builds itself while
  it is changed.** `own_build.rs` (820). In UP15.
- P3 · <span style='color:red'>TODO</span> · **EA9: Pages and tabs come back at
  the next start, on a PC.** `Restorable` writes them as the window closes, and
  a normal start throws them away. An option to keep them. `open_tabs.rs` (217)
  is Storvald's in every field.
- P3 · <span style='color:red'>TODO</span> · **EA10: A text file read and
  saved.** `text_file.rs` (260) and `merge.rs` (229) use nothing of Storvald's.
  To `gogo-edit`, or a crate beside it.
- P3 · <span style='color:lightgreen'>DONE</span> 2026-12-22 · **EA11: Zoom levels that are
  kept.** `zoom_levels.rs` (261). gogo has the gesture, its steps and its glide;
  the levels, their file and one level for many pages are Storvald's. The parts
  become a type of the app's.
  - DONE 2026-12-22: `turbodot::{ZoomPart, ZoomLevels, ZoomFollower, WheelStep}`.
    A part is a constant, `ZoomPart::new("files")`, and the file has the parts
    that are not at 100 %, by name: Storvald's own file reads as before. Its
    parts are in `zoom_parts.rs`.
- P3 · <span style='color:lightgreen'>DONE</span> 2026-12-22 · **EA12: Delete to the recycle
  bin.** `put_in_bin` and `has_bin` in `file_names.rs`. To `host.platform`.
  - DONE 2026-12-22: `turbodot::recycle_bin::{keeps, put, NAME}`, a cargo feature
    that is on by default. Free functions and not `host.platform`: a thread
    calls them.
- P3 · <span style='color:orange'>LATER</span> · **EA14: A terminal box.** About
  2,500 lines, and the keeper that lets programs outlive a restart another
  1,000. UP15: the keeper stays Storvald's.

- P3 · <span style='color:red'>TODO</span> · **EA15: `host.settings`.** Out of
  EA3: a type of the app's own, read before the first page and written a moment
  after the last change, so no page thinks of the file.
- P3 · <span style='color:lightgreen'>DONE</span> 2026-12-22 · **EA16: Storvald says at its next
  start that it crashed.** `take_crash_note` has what to show. PROPOSED (Claude):
  one line under the title bar, "Storvald crashed last time" with **Show why**
  (the note, to copy) and a cross. For the user to say.
  - DECIDED 2026-12-22 (the user): "1 yes".
  - DONE 2026-12-22: the line (`shell_page.gogo`) and the note's page
    (`crash_page.gogo`), with **Copy**. Test
    `a_start_after_a_crash_says_so`; pictures `shell_crashed.png`,
    `shell_crash_note.png`. In TurboDot: a program that lost a thread and was
    then closed did not crash and says nothing; the panics of one run follow
    each other in the note, the first on top (they overwrote each other). Test
    `a_crash_leaves_its_note`.

- P3 · <span style='color:red'>TODO</span> proposal · **EA17: Zeroed memory costs a fill by hand in an app that counts its allocations.**
  `turbodot::alloc_count::CountingAlloc`, the allocator of Storvald and FanRust,
  has no `alloc_zeroed` of its own. Rust then takes plain memory and writes the
  zeros, for every `vec![0; n]`. The system hands out large memory that is zero
  already, and only counts a page once it is written.
  Found 2027-01-01 by reading, while FanRust's undo got another way to pack;
  nothing measured.
  USER SEES: nothing by name; a new 2 MB buffer costs a fill of 2 MB.
  Proposed: `alloc_zeroed` with the same counts that passes on to the system's.
  Check: time `vec![0; 2 MB]` before and after, on the PC and the OnePlus.

## In neither, for Storvald or anyone

- Notifications, an icon in the tray, macOS's own menu bar.
- "Save as" on a PC: `save_image_to_chosen_place` writes into a folder `SaveAs`
  and asks nobody.
- Sounds that play once: masterplan MP4.

## Verified: TurboDot or gogo has it

The window's size and place, its own title bar (Windows), folder and file
dialogs, the clipboard with pictures, dropped files, links, watched files, music
with a fade, an app's `.gogo` pages that change while it runs (UP8 has the
rest), screen readers, docks, tabs, trees, menus, toolbars, zoom.

## Stays Storvald's

The live preview with Pick, the project tree, the chat, rules and skills, the
first-run questions.
