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

Every row is PROPOSED (Claude, 2026-12-22): nothing moves before the user has
read this.

| Title | Pri | Status | Size | If left as-is (what another app's user hits) |
|---|---|---|---|---|
| EA1: The app updates itself, restarts, says what changed, can go back | P1 | <span style='color:red'>TODO</span> UP15 | medium | They look for a new version by hand |
| EA2: A crash or an error leaves a note, on a PC too | P1 | <span style='color:red'>TODO</span> | small | The window is gone, and nothing says why. Storvald's too |
| EA3: Settings on the disk, whole or not at all | P1 | <span style='color:red'>TODO</span> | small, then medium | A power cut leaves a half-written file, or each app writes this again |
| EA4: A second start brings the open window to the front | P2 | <span style='color:red'>TODO</span> | medium | Two windows write one settings file, and the last one closed wins. Storvald's too |
| EA5: Widgets that come with TurboDot: find bar, On/Off switch, progress bar | P2 | <span style='color:red'>TODO</span> | medium, then small each | Each app copies the files, and a fix reaches none of them |
| EA6: Arrows and signs show as signs | P2 | <span style='color:red'>TODO</span> | small | "→" is an empty box |
| EA7: `cargo turbodot check-pages` and `draw-page` | P2 | <span style='color:red'>TODO</span> | medium | Claude sees an app's pages only on a PC that has Storvald |
| EA8: The app builds itself while it is changed | P3 | <span style='color:red'>TODO</span> UP15 | medium, after EA1 | Its maker builds and starts it by hand |
| EA9: Pages and tabs come back at the next start, on a PC | P3 | <span style='color:red'>TODO</span> | medium | The app opens on its first page |
| EA10: A text file read and saved with its own line ends, and two changes to it merged | P3 | <span style='color:red'>TODO</span> | small | An app with an editor writes 500 lines of it again |
| EA11: Zoom levels that are kept and hold in every page | P3 | <span style='color:red'>TODO</span> | medium | Ctrl and the wheel zoom one page until the app closes |
| EA12: Delete to the recycle bin | P3 | <span style='color:red'>TODO</span> | small | A deleted file is gone |
| EA13: A page's own thread wakes the window | P2 | <span style='color:red'>TODO</span> | small | News shows once the mouse moves, until the app's maker finds `Hooks` |
| EA14: A terminal box | P3 | <span style='color:orange'>LATER</span> | large | No terminal in another app: a crate of its own |

## P1 — first

- P1 · <span style='color:red'>TODO</span> · **EA1: The app updates itself,
  restarts, says what changed, can go back.** `update.rs` (326 lines),
  `update_check.rs` (719), `unzip.rs` (78), `what_changed_page.rs` (34). Tied to
  Storvald by values: the build's number, the public key, the program's name,
  the repository, the rules and skills in the list. TurboDot has nothing of it;
  its web client is there (`web_pictures`). Designed in UP15: any web server.
- P1 · <span style='color:red'>TODO</span> · **EA2: A crash or an error leaves a
  note, on a PC too.** TurboDot's `panic::install_panic_hook` writes
  `crash.txt`, and only `plain_start` on Android calls it. No PC program sets a
  logger either: each `log::warn!` of TurboDot and Storvald goes nowhere, and
  `mail_log` attaches nothing there (`device.rs`).
  PROPOSED: TurboDot's start does both on a PC, in the app's data folder, and
  the next start can ask for the note.
  Check: a program that panics leaves the note, and the next start reads it.
- P1 · <span style='color:red'>TODO</span> · **EA3: Settings on the disk, whole
  or not at all.** `settings::write_whole` has nothing of Storvald's in it, and
  TurboDot writes the same way in two private places (`restore.rs`,
  `window_place.rs`). First that function, public, for all three. Then
  `host.settings`, a type of the app's own, written a moment after the last
  change.
  Also: a settings file that cannot be read starts Storvald as new, and says
  nothing.

## P2 — next

- P2 · <span style='color:red'>TODO</span> · **EA4: A second start brings the
  open window to the front.** Nothing looks for a running copy. An option of
  TurboDot's start, off for a program that wants two windows. A debug build
  beside the installed Storvald must stay possible.
- P2 · <span style='color:red'>TODO</span> · **EA5: Widgets that come with
  TurboDot.** `uses` takes a path from the file, so a widget cannot come from a
  crate: the tour example and the cookbook each have a copy of `ProgressBar`.
  A change of the language: `uses "turbodot:find_bar.gogo"`, and what colors
  they take is a question of its own (Storvald's use `look.gogo`). Then
  `find_bar.rs` with its file, `on_off_switch`, `progress_bar`, and the box
  "Close anyway?" (`shell_page.gogo`).
- P2 · <span style='color:red'>TODO</span> · **EA6: Arrows and signs show as
  signs.** `symbol_font_files` in Storvald's `lib.rs` knows where Windows, macOS
  and Linux keep a font with them. TurboDot has the call that takes one
  (`add_fallback_font_file`) and could look by itself. The macOS and Linux
  places are untried.
- P2 · <span style='color:red'>TODO</span> · **EA7: `cargo turbodot check-pages`
  and `draw-page`.** `page_commands.rs` (300) and `preview_page/compiled.rs`
  (601), Storvald's commands since AD8 and AD9. They draw through Storvald's own
  program; `turbodot::Gpu::draw_program` and `FileOnlyPage` do the work. The
  skill `see-pages` then works in any project.
- P2 · <span style='color:red'>TODO</span> · **EA13: A page's own thread wakes
  the window.** Only `Hooks` gives a `Waker`; `Host` has none, so Storvald has
  `WindowHooks` to hand it on. `host.waker()` would do.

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
- P3 · <span style='color:red'>TODO</span> · **EA11: Zoom levels that are
  kept.** `zoom_levels.rs` (261). gogo has the gesture, its steps and its glide;
  the levels, their file and one level for many pages are Storvald's. The parts
  become a type of the app's.
- P3 · <span style='color:red'>TODO</span> · **EA12: Delete to the recycle
  bin.** `put_in_bin` and `has_bin` in `file_names.rs`. To `host.platform`.
- P3 · <span style='color:orange'>LATER</span> · **EA14: A terminal box.** About
  2,500 lines, and the keeper that lets programs outlive a restart another
  1,000. UP15: the keeper stays Storvald's.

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
