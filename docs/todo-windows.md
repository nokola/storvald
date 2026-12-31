# Windows — a program with more than one window, Storvald's Settings first (2026-12-28), refreshed 2026-12-29

Why this file exists: the user, 2026-12-28: "Make storvald settings appear
in different always-on-top for the storvald window ... goal is to make it
possible to edit settings and see them appear on another tap", and "let's
chat design first. goals are performance, easy to
understand/use/read/write/maintain, rust-y ergonomics". Every point is
PROPOSED by Claude until a line says the user decided it.

How it was produced: on 2026-12-28 by reading TurboDot's source
(`crates/turbodot/src/start.rs`, `program.rs`, `page.rs`, `title_bar.rs`,
`window_place.rs`) and Storvald's shell (`crates/storvald/ui/shell_page.gogo`,
`src/shell_page.rs`). NOT run: no example below was built and nothing was
timed. Examples are in `text` fences for that reason; a word marked NEW does
not exist today. NOT read: how macOS and Linux keep one window over another.

Sources of truth: [todo-dock.md](todo-dock.md) DK14 (a pane in a window of
its own, LATER), [todo-zoom.md](todo-zoom.md) (a setting followed by every
page).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## Overview

| Title | Pri | Status | Class | If left as-is (what the user hits) |
|---|---|---|---|---|
| WN1: Settings in a window of its own, over Storvald's window | P1 | <span style='color:deepskyblue'>DECIDED</span> 2026-12-28 (the user) | DESIGN | Settings covers Home's tab: no setting can be watched as it changes another tab |
| WN2: What a window is: a place a back stack of pages shows | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-28 | DESIGN | a TurboDot program has one window |
| WN3: How code opens a window | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-28 | DESIGN | — |
| WN4: A title bar written in gogo, with no code | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-29 | DESIGN | each page that draws a title bar repeats three handlers and a const |
| WN5: What a second window costs | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-29, timed | DESIGN | two windows that both move could draw at half the speed |
| WN6: macOS and Linux | P2 | <span style='color:orange'>LATER</span> read 2026-12-29: winit has no call for it there | DESIGN | the Settings window there may go behind Storvald's window |
| WN7: The order to build it in | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-29 | DESIGN | — |
| WN8: The gogo words for a title bar are not built | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-29; three points are Claude's call, for the user to confirm | DESIGN | a page that draws a title bar still writes a const and handlers in Rust |
| WN9: A window but the first is drawn again in every frame | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-29 | SILENT-DROP | with Settings open, each frame of Storvald's window costs a second picture |
| WN10: About covers the Settings window's title bar | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-29, another way than proposed | DESIGN | with About open in the Settings window, no close button shows |
| WN11: A field in one window loses the keyboard to the other window's | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-29 | SILENT-DROP | the caret of a field is gone after a field of the other window was pressed |
| WN12: No recipe and no tour page for a second window | DOC | <span style='color:lightgreen'>DONE</span> 2026-12-29 | STALE-DOC | `Nav::show_window` is found only in the code's own comments |
| WN14: Where one window alone shows, Settings' close button asks to close Storvald | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-29 | SILENT-DROP | on a PC whose GPU is refused, a press on the X of Settings closes Storvald |
| WN15: The new kinds made nearly every count of the perf job rise | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-29, every count back | SILENT-DROP | nothing to see; a page with many texts took 1 % longer to draw |
| WN13: A frame of a program with one window costs 16 instructions more | P2 | <span style='color:orange'>LATER</span> 9 of the 16 are back; 7 left | SILENT-DROP | nothing to see; GitHub's perf job was red once, at `47b59bf` |
| WN26: The compiler builds the look compare longer since the pane window's title bar | P2 | <span style='color:orange'>LATER</span> | SILENT-DROP | nothing to see; one step of a tab's drag runs 1.3 % more instructions, and GitHub's perf job stayed green for it |
| WN25: Every Dock carries the lines of a pane window's title bar | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-29 | SILENT-DROP | nothing to see; a pane dropped in a Dock costs 2.3 % more instructions, and GitHub's perf job was red once, at `84d7b86` |
| WN24: The count `color_code` moves with every change of the program | P2 | <span style='color:orange'>LATER</span> | SILENT-DROP | nothing to see; GitHub's perf job is red at a push that made nothing slower (`4280b4e`) |
| WN20: A page's compile costs 0.2 % more since the word `pane_windows=` | P2 | <span style='color:orange'>LATER</span> | SILENT-DROP | nothing to see; GitHub's perf job was red once, at `a66c7c1` |
| WN16: Storvald closes at a click on Settings | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-29, the user tried it | SILENT-DROP | a click on Settings ends Storvald on Windows, with no message and no `crash.txt` |
| WN17: A window's title bar is written in each page it shows | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-29 | DESIGN | with About open, the Settings window's bar is another one: it says "About" |
| WN18: Storvald closes when a page of a window is saved with no title bar | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-29 | SILENT-DROP | Storvald ends at a save of `settings_page.gogo` while its window is open, with "a live page" in `crash.txt` |
| WN21: A project whose tab was closed opens as new | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-29 (the user: "go with: Recommended") | DESIGN | close a project's tab and open the project again: its open files, its pane sizes and its pane windows are gone |
| WN23: A tab closed in a window of tabs closes its project | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-29 (the user) | DESIGN | the cross on a project's tab in a second window closes the project, while that window's own cross puts its tabs back |
| WN22: Panes of two projects in one place | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-30: every pane moves between projects, each tab says its project, Ctrl+P finds files of all; whole projects side by side: WN27 | DESIGN | a file or a chat of PaintTest1 cannot lie beside Storvald's files; two projects side by side need two windows |
| WN27: Projects side by side in one window | P2 | <span style='color:orange'>PENDING</span> - the user's try; built 2026-12-30 | DESIGN | one window shows one project: to see two whole projects at once, a person needs two windows |
| WN28: Tabs as slanted sheets | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30 | DESIGN | tabs were flat plates; the picked one differed by a shade |
| WN29: What gogo lacks for shapes and themes | P3 | <span style='color:red'>TODO</span> proposed 2026-12-30; the user decides | DESIGN | a tab's shape takes two pictures and six boxes, and a theme cannot change it |
| WN30: A tab says that it can be pressed, and is picked as the button goes down | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30 | DESIGN | over a tab the mouse pointer stays an arrow, and the page changes only as the button is let go |
| WN31: A project's tab has an icon of its own | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30 | DESIGN | the projects' tabs in the title bar are words alone, and told apart by reading |
| WN32: A new chat or terminal takes a way through the tree | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30 | DESIGN | a new chat or terminal starts from the project's tree alone, however far the group of tabs is that it should open in |
| WN33: A project's tab does not say that Claude works in it | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-31 | DESIGN | with Claude at work in a project whose tab is not picked, nothing in the title bar says so |
| WN34: Colors and tab styles in Settings | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-31 | DESIGN | the background under text is lighter than before, and nothing sets it back; both kinds of tabs have one look each |
| WN35: Where "Publish", a project's settings and the keys go | P2 | <span style='color:red'>TODO</span> asked 2026-12-31 - a question; the user decides | DESIGN | nobody knows where to look for them |
| WN36: A terminal's cursor goes a line down each time its tab is picked again | P1 | <span style='color:orange'>PENDING</span> - the user's try; built 2026-12-31 | SILENT-DROP | pick a file's tab and the terminal's again: the cursor stands one line under the prompt, and Enter adds an empty line |
| WN37: "Folder names in tabs" shows only after another project was picked | P2 | <span style='color:orange'>PENDING</span> - the user's try; built 2026-12-31 | SILENT-DROP | the switch in Settings seems to do nothing |
| WN38: Zoom: "Reset", and a level typed in | P2 | <span style='color:orange'>PENDING</span> - the user's try; built 2026-12-31 | DESIGN | an exact level takes many presses on − and +, and nothing says that a press on the number sets it back |
| WN39: Tab styles called "Light" and "Accent" | P3 | <span style='color:orange'>PENDING</span> - the user's try; built 2026-12-31 | DESIGN | "Blue edge" names a color that can be another one (WN40) |
| WN40: Accent colors to pick from | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-31 | DESIGN | Storvald is blue, whatever the person likes |
| WN41: The projects' tabs 8 % larger | P3 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-31 | DESIGN | the tabs in the title bar look better at a zoom of 108 % |
| WN19: A tab torn out into a window of its own | P1 | <span style='color:red'>TODO</span> decided 2026-12-29 (the user: "build it"); in work | DESIGN | a tab or a pane cannot go to a second monitor |

## P1 — the design

- P1 · <span style='color:deepskyblue'>DECIDED</span> · **WN1: Settings in a window of its own, over Storvald's window.**
  Today Settings is a page of Home's tab (`home_page.rs`:
  `host.nav.go(SettingsPage::default())`), and a TurboDot program has one
  window (`start.rs`, `open_window`).
  USER SEES: with Settings open, no other tab shows.
  Claude gave four ways (a real second window; a panel floating in the
  window; a side pane; a second process) and recommended the first.
  - DECIDED 2026-12-28 (the user): "let's go with option 1: 1. code opens
    the window 2. stays over - I just means that it shows on top and owned.
    3. one settings window 4. draw own title bar. let's add good ergonomic
    support in gogo. eventually will support tear out tabs to second monitor
    5. yes 6. yes". 5: the window's place is kept between runs. 6: closing
    Storvald's window closes it, and Esc in it closes it.

- P1 · <span style='color:lightgreen'>DONE</span> · **WN2: What a window is: a place a back stack of pages shows.**
  Today `Program` holds, once: the pages, the back stack, the layers, the
  backdrop, the size, the pixels an epx, where the mouse is and what holds
  it. `Loop` holds, once: the winit window, its surface, the cursor, the text
  input, the screen reader, the kept place.
  PROPOSED: what belongs to a window goes into a struct of its own, in both.
  A program has a list of them; the first is the one there is today. Every
  window's pages are in the one `Program`: one app state, one `with_page`,
  one set of fonts and pictures, one GPU device.
  A window has its own back stack, so `go` and `back` in it leave the other
  windows alone, and its own scale, so a monitor of another scale is no
  special case: a page is in one window at a time.
  For a tab torn off later: Storvald's project tabs are child pages
  (`Nav::show_child_page`), and a page can move to a window. A `Pane` written
  in a Dock's file cannot by this alone (todo-dock.md DK14, step 2).
  Check: a `Program` with no window opens a second window, and a touch in it
  reaches its page only.
  DESIGN, confidence medium.
  - DECIDED 2026-12-28 (the user): "yes, all looks good. build it". Asked were: the model, the
    API, the gogo words, and a Settings window with a close button only,
    that can be resized.
  - SHIPPED (2026-12-28): `WindowPages` (`crates/turbodot/src/program/window_pages.rs`)
    holds what is one window's; `Program::window` is the window whose turn it
    is, the others wait in `Program::windows` (`program/windows.rs`,
    `turn_to`, `in_window`). A page's host reads its own window whichever
    has the turn (`DeviceRef::page`), and what it asks of `Nav` is carried
    out in its window. The loop has the same split (`start/loop_window.rs`,
    `start/more_windows.rs`).
    Checks: `program::windows_test` (6 tests, each seen red), and
    `start::more_windows::tests::a_second_window_opens_gets_pictures_and_closes`
    (two real windows; passed on Vulkan and on Direct3D 12).
    Not built: a touch screen's fingers and the edit bar in another window
    than the first; a page that takes the keyboard takes it from the other
    window's field too.

- P1 · <span style='color:lightgreen'>DONE</span> · **WN3: How code opens a window.**
  PROPOSED, a sketch, no name exists:
  ```text
  pub const SETTINGS_WINDOW: WindowName = WindowName::new("settings");

  host.nav.show_window(SETTINGS_WINDOW, WindowOptions { title, size, stays_over: StaysOver::Opener, remembers_place: true }, SettingsPage::default);
  ```
  - `show_window` opens the window, or brings the open one to the front and
    makes no page: the shape of `Nav::show_child_page`.
  - A name and no handle: the kept place needs a name that is the same at
    the next start, and "one Settings window" needs nobody to keep a handle.
  - A page's calls mean its own window: `host.nav.go`, `host.nav.back`,
    `host.platform.close_window()`, `host.device.is_window_maximized()`. A
    page's code is the same in every window.
  - Back or Esc on a window's first page closes that window; the first
    window stays as today.
  - Closing the first window asks every window's pages (`Page::may_close`),
    then closes all.
  Check: a second `show_window` makes no second page.
  DESIGN, confidence medium.
  - DECIDED 2026-12-28 (the user): "yes, all looks good. build it".
  - SHIPPED (2026-12-28): `Nav::show_window`, `Nav::close_window`,
    `WindowName`, `WindowOptions`, `StaysOver::{Opener, Nothing}`, as
    proposed. For a host and a test: `Program::in_window`, `window_named`,
    `frame_window_pages`, `take_windows_ask`, `may_close_window`,
    `close_window`. The place is kept in `window-<name>.json` in the
    program's data folder.

- P1 · <span style='color:lightgreen'>DONE</span> · **WN4: A title bar written in gogo, with no code.**
  Today a page that draws its title bar writes a `Row` and three `Button`s in
  its file, and in Rust `const TITLE_BAR` (three box names), three handlers
  (`host.platform.minimize_window()` and so on) and the swap of two signs in
  `screen_changed` (`shell_page.rs`). Windows only: elsewhere the system's
  title bar stays and the page's buttons are gone.
  PROPOSED: two NEW kinds, one NEW word, one NEW state.
  ```text
  TitleBar bar width=fill, height=hug, background=$back {
      Label text="Settings", width=fill, font_size=13, font_color=$ink, valign=center, padding_left=14
      WindowButton close .WindowClose, action=close, accessibility_name="Close" {
          Image source="res://assets/icons/window-close.svg", width=16, height=16, halign=center, valign=center
      }
  }
  ```
  - `TitleBar` (NEW kind): a Row whose free room moves the window.
  - `WindowButton` (NEW kind) with `action=minimize|maximize|close` (NEW
    word, required): a Button that does it to its page's window. Gone where
    the system draws the title bar.
  - `when maximized` (NEW state) on `action=maximize`: its two signs.
  - `action=close` asks the pages first (`Page::may_close`).
  Words checked 2026-12-28: `action` is no gogo word; `maximized` is no
  arrangement in docs, examples or Storvald's pages; `window=` is taken (an
  Image's part of its texture). NOT checked: FanRust's pages.
  Check: Storvald's shell with no `const TITLE_BAR` and no handler moves,
  minimizes, maximizes and closes its window.
  DESIGN, confidence medium.
  - DECIDED 2026-12-28 (the user): "yes, all looks good. build it".
  - SHIPPED (2026-12-29): see WN8.

- P1 · <span style='color:lightgreen'>DONE</span> · **WN5: What a second window costs.**
  PROPOSED, as goals; nothing timed:
  - A program that opens no second window pays nothing: no second surface,
    no list walked a frame.
  - One GPU device, one renderer, one store of letters and pictures.
  - A window draws only when its own picture changed. A setting changed in
    one window shows in the other in the same frame.
  - RISK: two windows that each wait for their monitor's next picture, on
    one thread, can halve the speed while both move. To measure first.
  Check: frame times of Storvald's window with the Settings window open and
  still, against today's.
  DESIGN, confidence low until measured.
  - BUILT 2026-12-28, not measured: a window but the first asks for no wait
    for its screen where the GPU offers that (`PresentMode::Mailbox`), so
    one wait a frame is left. Remaining: time it; and each other window is
    drawn again in every frame of the first, also when nothing in it
    changed.
  - TIMED (2026-12-29, this PC, 120 frames each, a window of 480 by 360
    and one of 400 by 500): a frame of the first window takes 16.66 ms
    alone, 16.67 ms with a second window that rests (0 pictures of it, see
    WN9) and 16.67 ms with one whose page changes in every frame (120
    pictures of it); the same on Direct3D 12 (16.67, 16.67, 16.68). So two
    windows that both move draw at the screen's own speed. The check:
    `start::more_windows::tests::two_windows_draw_as_fast_as_one`
    (ignored: it opens windows; it prints the three numbers).
    Not timed: a GPU that offers no `PresentMode::Mailbox`, where a second
    window waits for its screen too; the work of the CPU a frame.

- P1 · <span style='color:lightgreen'>DONE</span> · **WN7: The order to build it in.**
  1. TurboDot: what belongs to a window, in a struct of its own. Nothing a
     person sees changes; today's tests prove it.
  2. `show_window`, owned by the window that opened it, its place kept.
  3. gogo's `TitleBar` and `WindowButton`; Storvald's shell moves to them.
  4. Settings in its window.
  DESIGN, confidence medium.
  - DECIDED 2026-12-28 (the user): "yes, all looks good. build it".
  - BUILT 2026-12-28: steps 1 and 2, and step 4 with the title bar the system
    draws: Storvald's Settings is in a window (`SettingsPage::show_in_window`,
    `SETTINGS_WINDOW`), from Home and from a project. Its page still has its
    Back button and its title, which the own title bar replaces.
    Remaining: step 3 (WN4), then the Settings window's own title bar.
  - BUILT 2026-12-29: the Settings window draws its own title bar, with what
    the first window uses today (`Page::TITLE_BAR`): "Settings" and a close
    button, no Back button. On Windows the code for a page's title bar keeps
    its place a window (`title_bar/on_windows.rs`, `PLACES`). Where the
    system draws the title bar, the page's own bar is gone.
    Check: `start::more_windows::tests::a_second_window_opens_gets_pictures_and_closes`
    opens a window whose page draws its title bar.
    Remaining: step 3 (WN8).
  - SHIPPED (2026-12-29): step 3, see WN8.

- P1 · <span style='color:lightgreen'>DONE</span> · **WN8: The gogo words for a title bar are not built.**
  WN4 as decided: kinds `TitleBar` and `WindowButton`, the word `action=`,
  the state `maximized`. Today Storvald's two windows write
  `const TITLE_BAR` and their handlers in Rust (`shell_page.rs`,
  `settings_page.rs`).
  Read 2026-12-29: `TitleBar` is cheap, a kind that lays out as a `Row`
  (`layout.rs`, `laying_kind`, as `Toolbar` does). `WindowButton` is not:
  `Kind::Button` is named in about 40 places of `gogo-ui`. PROPOSED: one
  function `Kind::is_button`, used in those places, so that the next kind of
  button costs one line.
  OPEN, the user's call: on macOS and Linux the system draws the title bar.
  A `TitleBar` that holds tabs must stay there; one that holds a title and a
  close button alone says "Settings" twice. Today the page decides
  (`TitleBar::buttons` names what is gone).
  USER SEES: nothing new; a page's author writes less.
  Check: Storvald's shell with no `const TITLE_BAR` and no handler moves,
  minimizes, maximizes and closes its window.
  Before it is pushed: FanRust's build against the new kinds.
  DESIGN, confidence medium.
  - Read 2026-12-29, while explaining it to the user. Two more points, both
    OPEN:
    1. Storvald's `look.gogo` has a style named `WindowButton`. With the
       kind, a line reads `WindowButton minimize .WindowButton`. The style
       needs another name. Not checked: whether a style and a kind of one
       name build.
    2. The shell's close button runs code before it asks to close
       (`shell_page.rs`, `Handler::WindowClosed`: `is_update_asked = false`).
       USER SEES today: with "Update anyway?" in view, the title bar's X
       closes Storvald with no update, and Alt+F4 updates. A
       `WindowButton action=close` with no code does what Alt+F4 does.
       PROPOSED: a `WindowButton` may also write `on:activate=`; the page's
       handler runs first, then the action.
  - DECIDED 2026-12-29 (the user): "finish the remaining work, including
    WN13. I'll be off to bed. WN8 is as we discussed".
  - SHIPPED (2026-12-29): gogo kinds `TitleBar` (laid out as a `Row`) and
    `WindowButton` (`Kind::is_button`), the word `action=minimize|maximize|
    close`, the state `maximized` (a WindowButton's own, as `ad_loaded` is
    an AdBanner's: `Runtime::set_window_maximized`), `Page::title_bar`,
    `Page::window_buttons`, `Page::window_action`, error G7034. TurboDot
    reads them: `Page::TITLE_BAR` and the struct `TitleBar` are removed, and
    a press does the button's action after the page's handlers
    (`page.rs`, `do_window_action`). Storvald's shell and Settings write
    no const and no window handler.
    Checks: gogo `tests/title_bar.rs` (5), TurboDot `start::tests` (4:
    buttons gone under the system's bar, a bar that says `gone`, a press
    does its action, `maximized`), each seen red; Storvald's shell tests
    pass unchanged.
    Claude's calls, the three OPEN points, for the user to confirm:
    1. macOS and Linux: a NEW required word on every TitleBar,
       `under_system_title_bar=stays|gone` (G7034 without it). Required, as
       a Toolbar's `overflow=` is, so that an author on Windows meets the
       question. Its WindowButtons are gone there with both words.
       - DECIDED 2026-12-29 (the user): the word is
         `show_under_system_title_bar_macos_linux=true|false` ("I don't
         understand the name and behavior"; of Claude's
         `shows_under_system_title_bar`: "-> show_under_system_title_bar_macos_linux=true|false
         also make sure to have a card entry and cookbook highlighting
         the differences"). `true` is what `stays` was, `false` what
         `gone` was. Built the same day by the session of the page
         transitions: `PropKey::ShowUnderSystemTitleBarMacosLinux`, a
         bool; `Page::is_title_bar_shown_under_system`; the word enum
         `UnderSystemTitleBar` is deleted; a card of its own and a
         table of the three cases in the cookbook and on the card.
         `docs/cards/prop/under_system_title_bar.md` says where the
         word is now: PENDING - the user deletes that file.
    2. Storvald's style `WindowButton` is named `WindowControl`.
    3. A WindowButton takes `on:activate=`: that handler runs first, and
       `event.prevent_default()` keeps the window as it is (what a `Run`'s
       `url=` does already). Storvald's shell keeps its one line there.
    Also Claude's: a WindowButton stands in a TitleBar (G7034 out of one);
    its name is no handler; `action=` and `under_system_title_bar=` are
    refused in a style and in a `when`.
    FanRust, read 2026-12-29 and not built (its pin is 39 commits back, a
    build would test all of them): its sources name no `TITLE_BAR`, no
    `TitleBar`, no `action`, `maximized` or `under_system_title_bar` in a
    `.gogo` file, and match on no `Kind` in full.
    One count of the perf suite moved on purpose: `compile_controls_page`
    makes 3,212 allocations, 2 more (`perf/expected_counts.txt`); the
    build of a page, not a frame. Cause not looked for; two more words in
    gogo's tables is the likely one.
  - CORRECTED (2026-12-29): the 2 allocations were `WindowButton`'s rows in
    the theme's table of defaults (WN15). With the rows out the count is
    3,210 again.

- P1 · <span style='color:lightgreen'>DONE</span> · **WN16: Storvald closes at a click on Settings.**
  The user, 2026-12-29, with the release build of `12a57ba`: "tried it.
  storvald crashes when I click settings". Windows' record: exception
  `0xc000041d` in `user32.dll`, twice; no `crash.txt`, so no panic.
  `title_bar/on_windows.rs` keeps ONE procedure to hand a window's
  messages on to (`PROC_BEFORE`), for every window. The first window
  (`start.rs`, where the window is made) takes its title bar off first and
  gets its reader (`WindowReader::new`, AccessKit) after: reader's
  procedure, then title bar's, then winit's. `open_more_window`
  (`start/more_windows.rs`) made the reader first: title bar's, then
  reader's, then winit's, and `PROC_BEFORE` became the reader's
  procedure. From then on the first window's two procedures called each
  other without end, and Windows ended the program at the stack's end.
  Not caught: the real-window test opened a second window with a page's
  title bar over a first window with Windows' own, never two of them.
  USER SEES: on Windows, a click on Settings (or any second window whose
  page draws its title bar, from a window whose page draws its own) ends
  the program at once.
  Check: `start::more_windows::tests::two_windows_each_draw_their_title_bar`
  (ignored: real windows, a GPU).
  SILENT-DROP, confidence high.
  - BUILT 2026-12-29: `open_more_window` takes the title bar off first and
    makes the reader after, as the first window does. `take_title_bar_off`
    refuses a window that has another procedure than the one kept: that
    window keeps Windows' title bar, with a line in the log, where it
    ended the program before. The test, seen red twice: with the old
    order it ended the test run with a stack overflow, exit code
    `0xc000041d` as in Windows' record; with the old order and the
    refusal, its last assertion failed. Passed on Vulkan and on
    Direct3D 12, as did `a_second_window_opens_gets_pictures_and_closes`.
    Remaining: the user's click on Settings in a new build. Claude sends
    no input to the user's windows.
  - BUILT 2026-12-29 (the user: "do 1"): one function gives every new
    window its title bar's procedure, its reader and its color, in that
    order: `Loop::set_up_new_window_in_turn` (`start.rs`), called for the
    first window (`open_window`) and for each later one
    (`open_more_window`). The order can no longer differ between them.
    The three real-window tests pass, one at a time, and the new one on
    Direct3D 12 too.
  - TRIED 2026-12-29 (the user): "WN16 - no longer crashes, I tried it".

- P1 · <span style='color:lightgreen'>DONE</span> · **WN18: Storvald closes when a page of a window is saved with no title bar.**
  The user, 2026-12-29 09:47: "looks like storvald crashed?". `crash.txt`:
  `panicked at crates\turbodot\src\pages.rs:1993:35: a live page`
  (`PageStack::get` of a page that is gone).
  `title_bar.rs`, `Program::read_title_bar_place`: when no page in view
  has a title bar, it looks for one that a page covers, through every
  page the program ever made, and read each page (`self.stack.get(id)`)
  BEFORE it asked whether that page is alive. It also looked through the
  pages of every window, not only the one whose turn it is.
  How it was reached: Storvald follows its own page files. Claude saved
  `ui/settings_page.gogo` without its `TitleBar` (WN17's work) while the
  user's Storvald ran; the Settings window then had no bar in view, and a
  page had been closed before.
  USER SEES: Storvald ends at once. In an app: a window whose page loses
  its title bar at a save ends the app, once any page was closed.
  Check: `start::tests::a_window_with_no_title_bar_has_none_after_a_page_closed`.
  SILENT-DROP, confidence high.
  - SHIPPED (2026-12-29): the search asks first whether the page is alive,
    and looks only through the pages of the window whose turn it is. The
    check, seen red with the same panic at the same line before the
    change. The order of the two reads is from 2026-12-20 (`7280856`);
    no window reached it until a window's page could lose its bar.
    Until Storvald is built again, the running one has the defect: a save
    of a page's file with no title bar can end it.

- P1 · <span style='color:red'>TODO</span> · **WN19: A tab torn out into a window of its own.**
  The user, 2026-12-28: "eventually will support tear out tabs to second
  monitor". 2026-12-29: "then let's discuss the tab tearout. goals are
  like usual - perf/easy to use/read/write/manage/dev ergo/rust-y".
  Earlier note: `docs/todo-dock.md`, DK14 (two ways; the user: "later").
  Today: a window shows a stack of pages (`Nav::show_window`). What a tab
  shows is a child page in a box, with its own nodes, layout, scroll and
  caret: a project under Storvald's tabs (`Nav::show_child_page`, a key a
  project), and a file, a chat or a terminal in a `Pane` of a project's
  `Dock` (`ChildPage content` in the pane). A child page cannot change
  its box, its parent or its window, and a `Tabs` or a `Dock` does not
  say that a dragged tab left it.
  USER SEES: a tab dragged out of its strip stays in it.
  PROPOSED (Claude), not agreed:
  1. The page moves, alive: TurboDot gives the child page (its struct, its
     nodes, scroll, caret, its own child pages) to a box of a page in
     another window. Nothing is built again; the next frame lays it out at
     that window's scale. Not taken: one page drawn in two windows
     (DK14's first way), which needs a layout with two roots and two
     scales in gogo's core.
  2. gogo says when a dragged tab leaves: a new event word on `Tabs` and
     `Dock` (`on:tear_out=`, the word open), with the tab and where the
     pointer is. Without the word a drag stays inside, as today.
  3. Each window that holds tabs has a page with the title bar, the strip
     and the box (WN17's open point): in Storvald a second `ShellPage`
     with its own tabs.
  4. A command "Move into new window" in the tab's menu: the way with the
     keyboard, and the only one where the system tells no program where
     its windows are (Wayland).
  Order proposed: 1 with 4 for project tabs; then 2 (a drop outside opens
  the window at the pointer); then a drop on another window's strip, the
  last tab out closes the window, the windows kept between runs; then the
  panes of a `Dock`.
  Open, the user's: which tabs first (projects, panes, both); what closing
  a torn-out window does to its tabs; whether the window follows the
  pointer while dragged or opens at the drop.
  Check: none yet.
  DESIGN, confidence medium.
  - DECIDED 2026-12-29 (the user), on the three open points: "1. all tabs
    2. yes go back 3. yes, let's try. build it". So: project tabs and the
    panes of a `Dock` both; a torn-out window that closes gives its tabs
    back to the main window; the new window follows the pointer at once,
    by the system's own window move.
  - Steps, in the order built:
    - WN19.1 <span style='color:lightgreen'>DONE</span> 2026-12-29: a page
      moves, alive, from a box of one page into a box of another, in any
      window: `Nav::move_child_page_here(node, from, key)`, with
      `Host::child_page_box_id(node)` for `from` (`program/move_page.rs`).
      Check: `windows_test::a_child_page_moves_alive_into_a_box_of_another_window`,
      seen red.
    - WN19.2 <span style='color:lightgreen'>DONE</span> 2026-12-29: Storvald:
      a project's tab in a window of its own (`TabsWindowPage`); the window
      closed gives its tabs back; its last tab out closes it.
      `ShellPage::move_project_into_new_window` moves a tab out; nothing
      the person can press calls it yet (WN19.3). A moved page arrives
      kept and not shown, and its new box shows it (`show_child_page`);
      `Host::with_every_page` reaches the page of each window. Which window
      a tab is in: `OpenProject::window`, not kept between runs (WN19.5).
      Checks: `shell::a_projects_tab_moves_into_a_window_of_its_own_and_back`
      (the same page by its address; seen red with the move left out),
      `shell::a_window_of_tabs_closes_with_its_last_tab`,
      `shell::a_window_of_tabs_is_drawn` (GPU, ignored; picture looked at).
    - WN19.3 <span style='color:red'>TODO</span>: gogo says that a dragged
      tab left its strip (`on:tear_out=`); the new window opens under the
      pointer and follows it.
      - BUILT 2026-12-29; remaining: the user's try with a real mouse.
        gogo: `on:drag_out=` on a `Tabs` (the word is Claude's: the plain
        one for what the person does), `Handler::TabDraggedOut(Tab,
        PointEpx)`, once the pointer is 24 epx out of the strip, while it
        is down; the drag is over with it
        (check `tabs::a_tab_is_dragged_out_of_its_strip`, seen red).
        TurboDot: `WindowOptions::held_at`: the window opens with that
        point under the pointer, and the system moves it with the pointer
        (`Window::drag_window`), on Windows; what the pointer held in the
        window it came from is cancelled (check
        `windows_test::a_mouse_press_that_is_cancelled_is_over`, seen red).
        Storvald: both strips say `on:drag_out=TabDraggedOut` (check
        `shell::a_projects_tab_dragged_out_of_the_strip_gets_a_window`,
        seen red). The one tab of a window of tabs does not drag out: the
        title bar moves that window.
        Not run: the real window under a real pointer. A test cannot hold
        a mouse button down without input to the person's desktop.
    - WN19.4 <span style='color:red'>TODO</span>: a tab dropped on another
      window's strip.
      - BUILT 2026-12-29; remaining: the user's try with a real mouse.
        The window that follows the pointer since it opened (WN19.3), let
        go over another window's strip, joins it: its tabs go into the
        strip where the pointer is, the tab that showed in it shows there,
        and it closes. Let go anywhere else, it stays a window.
        TurboDot: `Page::window_dropped_here(host, window, at)`, a new call
        on each page drawn in the window under the pointer
        (`Program::window_dropped_here`; check
        `windows_test::a_window_let_go_over_another_is_told_to_the_pages_under_it`,
        seen red). The loop knows the system's move is over by the lift of
        the button winit posts after `drag_window`, and finds the window
        under the pointer (`window_place::window_under_pointer`): the first
        of the program's windows under the one let go.
        Storvald: `ShellPage` and `TabsWindowPage` take the tabs
        (`OpenTabs::move_all_into`; check
        `shell::a_window_of_tabs_dropped_on_a_strip_joins_it`, seen red).
        Not built: a window that was let go once joins a strip by the
        tab's menu alone ("Move back to main window"). A drag of its title
        bar is the system's own move, which must not merge windows that
        only overlap. To come: the one tab of such a window, dragged, takes
        the window along as held.
        Not run: the loop's part, which needs a real pointer.
    - WN19.5 <span style='color:lightgreen'>DONE</span> 2026-12-29: the
      windows and their tabs kept between runs. `tabs.json` says each
      tab's window (`OpenProject::window`) and each window's picked tab
      (`OpenTabs::picked_elsewhere`); a window's number is used again, so
      the places TurboDot keeps under `tabs-<number>` stay few. At a start
      `ShellPage::loaded` opens each (`TabsWindowPage::open_kept`).
      With it: `Page::window_closing`, a new call on each page of a window
      that closes, before any hears `left`: there a window of tabs gives
      its tabs back, also when the host could not make the window.
      `may_close` was the wrong place: every live page is asked that when
      the program itself closes. `DeviceRef::shows_one_window`: where one
      window alone shows, a tab stays in its strip, and the kept windows'
      tabs are in the first one. A window that opens under the pointer
      takes no kept place.
      Checks: `shell::a_window_of_tabs_opens_again_at_the_next_start` (seen
      red), `shell::where_one_window_shows_a_tab_stays_in_its_strip`.
    - WN19.6 <span style='color:red'>TODO</span>: the panes of a `Dock`.
      - DECIDED 2026-12-29 (the user): each window of a project has a
        `Dock` of its own, so panes lie side by side there too ("yes,
        assuming it means Storvald? or others"; "on calls - sounds good").
        With it: a pane's window belongs to its project and closes with the
        project's tab; every pane may leave but the side pane ("Project").
      - OPEN 2026-12-29, asked: who does the work. Today a pane is a row of
        `ProjectPage`'s `Dock` with a child page in its box; about 25 places
        in `project_page.rs` reach a pane through that `Dock`
        (`ProjectPage::box_of`, `pick_tab(NAMES.panes, …)`), and about 20
        places in the panes' pages call
        `host.with_parent_page(|project: &mut ProjectPage, …)`.
        (1) Storvald does it: a second page for a project's other window
        with the same `Dock`, rows and pages move between the two pages,
        those 45 places learn where a pane is. Every other program with a
        `Dock` writes the same again.
        (2) gogo and TurboDot do it: one `Dock` of one page shows a group
        of its panes in another window; no page code changes. Needs a page
        laid out, drawn and pressed in more than one window (a size and a
        scale a window, the child pages in a pane drawn there, menus
        there).
      - DECIDED 2026-12-29 (the user): "Do 2. I'll be out for a bit. At
        the end test fanrust startup perf and other perf on oneplus." gogo
        and TurboDot do it: one `Dock` of one page shows a group of its
        panes in another window.
      - HOW 2026-12-29 (Claude, the user away; as `docs/todo-dock.md`/DK14
        said it): a pane window is a rectangle far to the right of the
        page (`PANE_WINDOWS_APART_EPX`). The page's one layout fills it,
        the page's one draw list holds it, and the other window draws that
        list shifted to the rectangle's corner; a pointer there is shifted
        the other way. No node knows a window.
      - WN19.6.1 <span style='color:lightgreen'>DONE</span> 2026-12-29: gogo.
        A `Dock` has pane windows (`dock::PaneWindow`): groups and splits
        as in the Dock itself, on the page's first box as a Popup is, so
        no box around the Dock cuts them. `Runtime::move_pane_to_window`,
        `pane_windows`, `set_pane_window_place`, `close_pane_window`,
        `pane_window_at`, `take_pane_windows_news`, `seat_pane_windows`.
        A drag in a pane window joins, splits and leaves as in the Dock;
        its last pane out closes it. Checks:
        `dock::a_pane_moves_into_a_window_of_its_own` (seen red),
        `dock::panes_are_arranged_in_a_pane_window`.
      - WN19.6.2 <span style='color:lightgreen'>DONE</span>: TurboDot's program:
        a window of the program for each pane window of a page it draws;
        points and pictures shifted; with no window, for a test.
        - DONE 2026-12-29: after a layout that says a pane window came or
          went, the program asks the loop for a window
          (`WindowsAsk::OpenPaneWindow`) or to close one. Such a window has
          no pages: `Program::pane_window_view` says which window's page
          it shows and which rectangle, `pane_window_lists` gives that
          page's draw commands moved to the rectangle's corner,
          `set_pane_window_size` and `close_pane_window` are the loop's
          calls, `is_pane_window_shown` says when to hide it. A page in a
          pane's box is cut by no box of its parent there. A freed page
          closes its windows. A host with one window alone puts the pane
          back at once. Until WN19.6.3 the loop closes each at once.
          Checks (`program/pane_windows_test.rs`):
          `a_pane_window_gets_a_window_of_the_program` (seen red),
          `a_pane_windows_draw_commands_start_at_its_corner`,
          `a_freed_page_closes_its_pane_windows`, with a GPU
          `a_pane_window_is_drawn`.
      - WN19.6.3 <span style='color:lightgreen'>DONE</span>: TurboDot's loop: the
        real window.
        - DONE 2026-12-29: the loop opens a real window for
          `WindowsAsk::OpenPaneWindow` (`start/more_windows.rs`). In that
          window's turn the program's turn goes to the window of the page;
          the mouse's place is moved by the pane window's corner
          (`moved_for_pane_window`); the window's size goes to the page
          before the frame that draws it (`tell_pane_window_size`); pane
          windows draw after every window with pages, so none shows a
          frame late; `present_window_in_turn` is the one draw code of
          both kinds of window. The close button puts the panes back. The
          window is off the screen while its page is not drawn.
          Check: `a_pane_window_opens_takes_a_click_and_closes` (two real
          windows, seen red with the mouse's place not moved).
        - Limits, each a call of Claude's: the system's title bar, with
          the program's title (not the pane's); no screen reader in that
          window; a monitor of another scale draws the page's layout at
          the window's own scale.
      - WN19.6.4 <span style='color:lightgreen'>DONE</span>: gogo: a tab dragged
        out of its Dock gets a pane window, by a word on the Dock's line;
        a menu in a pane window opens inside it; the cards.
        - DONE 2026-12-29: the word is `pane_windows=true` (Claude's
          pick, the user away). A tab, or a strip by its empty room,
          dragged 24 epx out of the Dock and of each of its pane windows
          gets a pane window as large as the group it left, with the
          middle of its tab under the pointer
          (`Runtime::pane_window_of_dragged_out`); TurboDot opens the
          window at the system's pointer place and has it follow. A Popup,
          a Menu and a DropDown's list opened in a pane window stay in its
          rectangle (`popup::seat_popups`). A pane window of a zoomed page
          is as large as its window. Card `prop/pane_windows.md`, the
          Dock's card and its part of the reference.
          Checks: `dock::a_tab_dragged_out_of_its_dock_gets_a_pane_window`,
          `dock::a_list_opened_in_a_pane_window_stays_in_it` (both seen
          red), `dock::a_pane_window_of_a_zoomed_page_is_as_large_as_its_window`
          (red as `every_page_zooms` before the fix), TurboDot
          `a_tab_dragged_out_asks_for_a_window_under_the_pointer`.
        - Calls of Claude's: every pane the Dock itself shows cannot all
          leave it (the last one stays), nor the one pane of a pane
          window.
        - RENAMED 2026-12-29 (the user: "What is pane_windows?", then "Use
          can drag panes out"): the word is `can_drag_panes_out=true`,
          `PropKey::CanDragPanesOut`. A new gogo word that is true or
          false starts with a verb (`.claude/rules/ai/gogo-bool-words.md`).
        - RENAMED 2026-12-29, later that day (the user: "Maybe we rename
          `can_drag_pane_to_new_window`"): the word is
          `can_drag_pane_to_new_window=true`,
          `PropKey::CanDragPaneToNewWindow`. Every page that wrote the
          older word is changed; a page of another project that writes it
          gets the compiler's "unknown word" error.
        - TRIED (2026-12-29, the user, with a real mouse in Storvald): "tried it,
          looks good". Which of the gestures the try held is not said: a
          tab dragged out, the window let go over the Dock or over another
          pane window, the close button.
      - WN19.6.5 <span style='color:lightgreen'>DONE</span>: Storvald: the word on
        a project's Dock; pane windows kept between runs.
        - landed 2026-12-29: `Dock panes pane_windows=true` in
          `ui/project_page.gogo`; a pane's window is off the screen while
          another project's tab is picked. Check:
          `shell::a_projects_pane_gets_a_window_that_sleeps_with_its_project`
          (seen red). Remaining: pane windows kept between runs
          (`SavedLayout` has no part for them yet: a pane in a window is
          back in the Dock at the next start).
        - DONE 2026-12-29 (the user: "Let's keep pane window between runs
          and between open/close as well. And make sure all windows are
          visible on some screen in case of monitor changes etc."): a
          Dock's saved layout has each pane window after the Dock's own
          boxes, marked `window` with its size and its corner on the
          desktop (`SavedBox::window`, `SavedWindow`); `restore_layout`
          opens it again. The loop tells the page where the person moved
          the window (`Program::set_pane_window_desktop_place`) and opens
          it there through the check every kept place gets
          (`KeptWindowPlace::told`, `WindowPlace::on_screens`): a corner
          no screen shows any more is not taken. Storvald changed
          nothing: a project's layout is in `tabs.json` already.
          Checks: `dock::a_pane_window_is_saved_and_put_back`,
          `a_saved_layout_asks_for_its_pane_window_again`,
          `shell::a_projects_pane_window_opens_again_at_the_next_start`,
          and with a real window
          `a_pane_window_opens_at_its_saved_place_when_a_screen_shows_it`
          (each seen red).
          "Between open/close" of a project's tab is WN21.
      - WN19.6.7 <span style='color:red'>TODO</span>: what a pane window
        still lacks, found while building it. USER SEES each:
        - a tab cannot be dragged from one window to another: a pane goes
          back into the Dock only by its window's close button, and no
          second pane joins a pane window by the mouse (the loop would
          have to say where the pointer is in the other window's
          rectangle of the page);
          - landed 2026-12-29: a pane window let go, in the drag that made
            it, over the Dock or over another pane window lands there
            (`Runtime::drop_pane_window_at`, `Program::drop_pane_window`,
            the loop's `held_pane_window_let_go`, Windows). Checks:
            `dock::a_pane_window_let_go_over_the_dock_lands_there`,
            `a_pane_window_let_go_over_its_page_lands_in_the_dock` (both
            seen red). The loop's part, which asks the system where the
            pointer is, ran in no test. Remaining: a pane window that was
            let go once comes back only by its close button (to come: its
            one tab dragged moves the window again); no mark shows where a
            held window will land; a pane window with panes in several
            groups does not land.
          - landed 2026-12-29 (the user: "if I drag project pane I can't
            drop it in the main screen project. I can only close it"): the
            one tab of a pane window, or its strip, dragged 24 epx moves
            the window with the pointer again (`Dock::hold_window_again`,
            `WindowsAsk::FollowPointer`, Windows); let go over the Dock or
            over another pane window, it lands as before. Checks:
            `dock::a_tab_dragged_out_of_its_dock_gets_a_pane_window`,
            `a_pane_window_dragged_by_its_one_tab_follows_the_pointer`
            (both seen red). The loop's part ran in no test. Remaining: a
            window moved by the system's title bar lands nowhere; no mark
            shows where a held window will land; a pane window with panes
            in several groups does not land.
          - DECIDED 2026-12-29 (the user): on the title bar: "Use custom
            title bar and have it drag back"; on the mark: "show the mark,
            like VS code. If design needed lmk"; on the window with several
            groups: "explain". Proposed to the user the same day: where the
            page writes that title bar, and a held window that is seen
            through while it is over a Dock (it covers the mark
            otherwise).
          - DECIDED 2026-12-29 (the user): on the mark: "let's try the see
            through window first, but I'm thinking small picture might work
            too"; on a window with several groups landing whole: "yes"; on
            the title bar, a question: "will this simplify existing code as
            well? e.g. the one in settings and about?" (answered: no; no
            go yet).
          - landed 2026-12-29: while the system moves a held pane window,
            the loop asks where the pointer is at each move and the page's
            Dock shows its mark there (`Runtime::show_pane_window_landing`,
            `Program::show_pane_window_landing`, the loop's
            `held_pane_window_moved`); the held window is see-through
            while a mark shows (`window_place::set_see_through`, a layered
            window, 140 of 255, Windows). A pane window with several
            groups lands whole (`Dock::land_window`): beside a place or
            beside everything as its groups lie, behind a place's tabs as
            tabs. Checks:
            `dock::a_pane_window_with_two_groups_lands_whole_under_its_mark`,
            `a_pane_window_held_over_its_page_shows_where_it_lands`, and
            with a real window `a_pane_window_made_see_through_is_drawn_on`
            (Vulkan and Direct3D 12; each seen red). The loop's part that
            follows the pointer ran in no test: nobody but the person
            moves a real pointer. Remaining: the title bar (the user's
            go); "small picture" in place of the window, if the
            see-through window does not please.
          - DECIDED 2026-12-29 (the user), on the title bar, after the
            places it could be written were shown (a `template TitleBar`
            in the Dock; a block named for the window,
            `template PaneWindow { TitleBar { … } }`; no word at all, a
            plain bar gogo draws): "hmm, I see the connection between
            Dock and windows now. Maybe we rename
            `can_drag_pane_to_new_window` and then build option 3 and 2
            with template TitleBar."
          - landed 2026-12-29: every pane window has a title bar its Dock
            draws, with no new word: the name of the pane its first group
            shows, and buttons that minimize, maximize and close that
            window. On Windows the loop takes the system's title bar off
            the pane's window; the bar's free room moves it, and a window
            moved by it shows the mark, is see-through and lands as one
            dragged by its tab. Elsewhere the system's bar stays and the
            Dock's is gone (`Runtime::leave_pane_window_bar_to_system`).
            The bar is lines of gogo the build writes into each Dock
            (`compile::dock::PANE_WINDOW_LINES`, a fifth pool
            `DockPlan::windows`). Checks:
            `dock::a_pane_window_has_a_title_bar`,
            `a_pane_windows_title_bar_moves_and_closes_that_window`, and
            with a real window
            `a_pane_windows_real_window_has_its_docks_title_bar` (each
            seen red). The move by a real mouse ran in no test: Windows
            moves the window inside one call. Remaining: the template
            that lets a page write that bar (which of the two shapes: asked
            the user); a shared widget for Storvald's window buttons.
          - DECIDED 2026-12-29 (the user), asked which of the two shapes:
            "A. Do we need the title bar per window then or will you take
            that out of storvald since it can be replaced with template?"
            A is `template TitleBar` directly in the Dock. Answered: each
            of Storvald's own windows keeps the `TitleBar` in its page's
            file, since the template is for the windows a Dock opens; and
            gogo's plain bar stays for a Dock that writes no template.
          - landed 2026-12-29: `template TitleBar $params, <a Row's words>,
            show_under_system_title_bar_macos_linux=… { … }` in a Dock
            writes the title bar of its pane windows. Each `$param` is the
            word of that name on the line of the Pane the window shows: a
            written value, or a field of the pane's item. Mechanism: the
            template is a widget, the Dock's pool of pane windows is a
            `repeat` kept by the window's name, and the Dock writes each
            window's item as it shows another pane
            (`dock::Dock::window_item`, `Page::dock_bar_words`).
            Storvald's project page writes one: the pane's icon and name,
            and Storvald's three window buttons. Checks:
            `dock::a_docks_file_writes_its_pane_windows_title_bar`,
            `dock::the_build_refuses_a_title_bar_template_that_cannot_work`,
            `shell::a_projects_pane_window_has_storvalds_title_bar` (each
            seen red), and a picture of the pane's window that was looked
            at (`shell::a_projects_pane_window_is_drawn_with_storvalds_title_bar`).
            Remaining: a shared widget for the window buttons that
            Storvald's pages write four times now.
          - landed 2026-12-29 (the user: "Both"): Storvald's three window
            buttons are one widget, `WindowButtons`
            (`crates/storvald/ui/window_buttons.gogo`), in its first
            window, in a window of tabs and in the title bar of a pane's
            window. `$close_name=` is what a screen reader says for the
            close button; the signal `close_pressed` is heard before the
            window is asked to close. Settings keeps its one close button.
            Checks: Storvald's suite (282 passed), and pictures of the
            first window and of a pane's window that were looked at.
          - TRIED (2026-12-29, the user): "I can't test it. Moved Scribefu
            project out without dropping mouse, then moved back over tab
            but scribefu stayed solid window". A project's tab was dragged:
            its window is a window of tabs, which showed no mark and was
            never see-through; only a pane's window was.
          - landed 2026-12-29: a held window of tabs over a strip that
            takes it shows a line where its tab goes, and is see-through
            meanwhile. The pages under the pointer hear each move
            (`Page::window_held_here`, `Program::window_held_here`, the
            loop's `held_window_moved`), and Storvald's two strips show the
            line (`shell_page::show_place_of_drop`,
            `PageUi::show_drop_line`, `Runtime::show_drop_line`). Checks:
            `shell::a_window_of_tabs_held_over_a_strip_shows_where_its_tab_goes`,
            `a_window_held_over_another_is_told_to_the_pages_under_it`
            (both seen red). The loop's part ran in no test.
          - TRIED (2026-12-29, the user): "see through is ok". And an
            issue: "I dragged out scribefu and dropped in outside window.
            when trying to drag scribefu from that window, nothing
            happened. I expected scribe fu to drag out with the window".
          - landed 2026-12-29: the one tab of a window of tabs, dragged out
            of its strip, moves the whole window with the pointer
            (`Nav::move_window_with_pointer`, `WindowsAsk::FollowPointer`
            for a window with pages, Windows); let go over a strip, it
            joins as before. Check:
            `shell::a_projects_tab_dragged_out_of_the_strip_gets_a_window`
            (seen red). The loop's part ran in no test.
        - the window's title is the program's, not the pane's, and the
          system draws its title bar;
          - TRIED (2026-12-29, the user), with a file's pane in a window of
            its own: "window title on taskbar to be \"<file name> -
            Storvald\"".
          - TRIED (2026-12-29, the user), same message: "I expect when I
            drag out the tab to appeat in the window title". Claude read it
            as: the tabs sit in the title bar itself, in place of a bar
            that repeats the pane's name over the strip of tabs, and showed
            three ways: the tabs in the bar; the strip hidden while the
            window has one tab; as it is.
          - DECIDED 2026-12-29 (the user, in two dialogs): "Tabs in the bar
            (Recommended)", and for the word that says in
            `template TitleBar` where the tabs sit: "PaneTabs
            (Recommended)" (not `Tabs`, not `WindowTabs`). A window split
            into several groups keeps each group's tabs, and its bar holds
            the buttons; gogo's plain bar holds the tabs too.
          - landed 2026-12-29: `PaneTabs`, a line in a Dock's
            `template TitleBar`: the room the strip of a window's tabs is
            seated in while the window has one group
            (`dock::PaneWindow::strip_in_bar`, `DockPlan::has_tabs_in_bar`,
            `compile::dock::Compiler::dock_tabs_room`). The strip stands on
            the bar's lower edge; its free room moves the window as the
            bar's does (`PaneWindowBar::tabs`, `TitleBarPlace::read_bar_of`).
            A window split into groups, and a bar that is gone under the
            system's, keep each strip over its panes. gogo's plain bar has
            the room in place of its title. A window that opens under the
            pointer is sized and held by the bar's own height
            (`Dock::pane_window_bar_height`). Storvald's project page
            writes `PaneTabs` and `WindowButtons`. Completion offers the
            line; the card `docs/cards/PaneTabs.md`. Checks:
            `dock::a_pane_window_has_a_title_bar`,
            `dock::a_written_title_bar_says_where_the_windows_tabs_sit`,
            `dock::the_build_refuses_a_title_bar_template_that_cannot_work`,
            `a_pane_windows_title_bar_moves_and_closes_that_window`,
            `shell::a_projects_pane_window_has_storvalds_title_bar`, and a
            picture of Storvald's pane window that was looked at. Not done:
            the VS Code extension does not color `PaneTabs` as a kind.
          - TRIED (2026-12-29, the user, with the tabs in the bar): "I
            dragged file1 out into a window, then satrted dragging file2 to
            put it as a tab, but it didn't work - nothing happened", and
            "If I hold on a tab and drag, the drag operation starts once
            I'm out of the tab strip - sometimes 200+px away. I'd like it
            to start within default drag area".
          - DECIDED 2026-12-29 (the user, in a dialog of three ways):
            "Window once out of strip (Recommended)": along its strip a
            tab reorders; once the pointer is the default drag distance
            past the strip's edge the tab is a window that follows the
            pointer; the one tab of a pane window moves that window at
            once.
          - landed 2026-12-29: both. Found: a held window let go over tabs
            that sit in a title bar landed nowhere, since the search for
            the place began at the window's boxes under the bar
            (`Dock::landing_of` asks the strips first now), and a held
            window with one pane lands between two tabs, with a line
            (`landing_of_window`). The rule
            (`Runtime::pane_window_of_dragged_out`, `out_of_strip`): where
            the host's windows follow the pointer
            (`Input::set_can_windows_follow_pointer`,
            `Program::set_can_windows_follow_pointer`, the loop says it on
            Windows), a tab leaves 4 epx out of its strip, and a pane
            window's one tab holds its window at the first step of its
            drag; elsewhere the rule is as it was (24 epx out of the
            Dock). Checks:
            `dock::a_tab_dragged_out_of_its_strip_gets_a_window_that_follows_the_pointer`,
            `dock::a_pane_window_let_go_over_tabs_in_a_title_bar_lands_between_them`,
            `a_tab_dragged_out_of_its_strip_asks_for_a_window_where_windows_follow_the_pointer`
            (each seen red). The loop's part ran in no test. Not changed: a
            `Tabs` with `on:drag_out=` still leaves at 24 epx.
          - landed 2026-12-29: the loop titles a pane's window "<the pane's
            name> - <the program's title>" at each picture where the name
            is another (`title_pane_window_in_turn`,
            `title_of_pane_window`); the name is the words of the tab of
            the pane the window's first group shows
            (`Runtime::pane_window_name`, `Program::pane_window_name`).
            The title bar is the Dock's since `84d7b86`. Checks:
            `dock::a_pane_window_has_the_name_of_the_pane_it_shows` and,
            with a real window,
            `a_pane_windows_real_window_has_its_docks_title_bar` (both seen
            red), `a_pane_windows_title_names_the_pane_then_the_program`.
        - a pane window on a monitor of another scale draws the page's
          layout at its own scale: letters may sit a part of a pixel off;
        - no screen reader hears a pane window;
        - a Dock inside a zoomed box shows its pane windows at the zoom
          of the page's first box, and a zoom of that box changed later
          is not followed until the Dock's layout changes;
        - macOS and Linux: the new window opens where the system puts it
          and does not follow the pointer (`WindowOptions::held_at` is
          Windows only).
      - WN19.6.6 <span style='color:lightgreen'>DONE</span>: FanRust's start and
        frames on the OnePlus, before and after.
        - DONE 2026-12-29: FanRust pins `b2a6afe` with no change of its
          own; its tests pass (3694 passed, 0 failed, 54 ignored). On the
          OnePlus, the last build the phone had seen (Storvald `0069fa2`)
          against this one, in turns: app up 730 ms and 730 ms (middle of
          8 and 7 starts), first GPU frame 1010 and 1025 ms, a stroke's
          frame 3.88 and 3.905 ms (middle of four takes each), a slide's
          frame 4.19 and 4.10 ms, the picker's pan 4.55 and 4.67 ms,
          allocations a frame the same. No number moved past what runs
          of one build differ by. The library is 126 KB larger. The whole
          record: FanRust `docs/DECISIONS.md`/D376.
    - WN19.7 <span style='color:lightgreen'>DONE</span> 2026-12-29: a right
      click on a project's tab opens a menu: "Move into new window", and
      in a window of tabs also "Move back to main window" (the tab goes
      after the first window's tabs, its page as it is; the window left
      with no tab closes). Needed because a drag takes a mouse, and until
      WN19.4 nothing but closing the whole window brought a tab back.
      A window opened from the menu takes its kept place, not the
      pointer's. Handlers `TabMovedOut`, `TabMovedBack`
      (check `shell::a_tabs_menu_moves_it_into_a_window_and_back`, seen
      red).

## P2

- P2 · <span style='color:lightgreen'>DONE</span> · **WN9: A window but the first is drawn again in every frame.**
  `start/more_windows.rs`, `redraw_more_windows`: each frame of the first
  window frames and draws every other window, also one in which nothing
  changed. A program that rests draws no frame at all.
  USER SEES: nothing wrong; with Settings open, work in Storvald's window
  costs the GPU a second, small picture a frame.
  Check: a count of the pictures of a window that rests while the first one
  moves: none.
  SILENT-DROP, confidence high.
  - SHIPPED (2026-12-29): a window but the first gets a picture only when
    one is due (`start/more_windows.rs`, `is_picture_due_in_turn`): a page
    of it was laid out again or its pages are others
    (`Program::picture_stamp_of_turn`), something in it moves or just
    stopped, an event came for it, or its surface is new. Its pages' frame
    still runs in every frame of the program.
    Check: `a_second_window_opens_gets_pictures_and_closes` counts no
    picture of a resting window over frames of the first, and one after
    its page's text changed; seen red with the rule off; passed on Vulkan
    and Direct3D 12.

- P2 · <span style='color:lightgreen'>DONE</span> · **WN10: About covers the Settings window's title bar.**
  `settings_page.rs`: `Handler::OpenAbout => host.nav.go(AboutPage)` opens
  About over the whole Settings page, its title bar too. The strip still
  moves the window.
  USER SEES: with About open, the Settings window shows no close button;
  Back, Esc or Alt+F4 are the ways out.
  PROPOSED: About opens under the title bar, in a box of the Settings page.
  Check: the close button's place in the window with About open.
  DESIGN, confidence medium.
  - SHIPPED (2026-12-29), another way than proposed, Claude's call: About
    has a title bar of its own ("About" and a close button,
    `ui/about_page.gogo`), which is the window's while About covers the one
    of Settings. Not taken: About in a box under Settings' bar. That needs
    Settings split into a page with the bar and a page in a box under it,
    and each test of a setting reads that page as a child page.
    USER SEES: with About open, the Settings window says "About", moves by
    that bar and closes by its button; Back and Esc go back to Settings.
    Check: `shell::settings_opens_in_a_window_of_its_own` (About's bar moves
    the window, its button asks to close the Settings window).
    With it: a page that a stand-in page goes on to stands in for the same
    window (WN14), so About's close button in the one window goes back and
    closes nothing. Checks:
    `program::windows_test::a_page_that_stands_in_for_a_window_closes_by_a_step_back`
    and Storvald's `shell::where_one_window_shows_settings_closes_by_a_step_back`,
    both seen red.

- P2 · <span style='color:orange'>LATER</span> · **WN6: macOS and Linux.**
  On Windows a window can be owned by another: it stays over it and is
  minimized and closed with it. NOT read: what winit 0.30 gives for that on
  macOS, X11 and Wayland.
  USER SEES, where a system has no such thing: the Settings window can go
  behind Storvald's window.
  Check: read winit's docs, then try on each system.
  DESIGN, confidence low.
  - BUILT 2026-12-28 for Windows alone (`with_owner_window`). On macOS and
    Linux the window opens as any other window.
  - READ 2026-12-29, winit 0.30.12's docs (`WindowAttributes`, the
    `WindowAttributesExt` of Windows, macOS, X11 and Wayland,
    `WindowLevel`): only Windows has a window owned by another
    (`with_owner_window`). `with_parent_window` makes a window INSIDE its
    parent, and is unsupported on Wayland. `WindowLevel::AlwaysOnTop` keeps
    a window over every program's windows, not over one, and is
    unsupported on Wayland. So on macOS and Linux it takes the system's own
    calls past winit (macOS: a child window of an `NSWindow`; X11: the
    `WM_TRANSIENT_FOR` hint; Wayland: `xdg_toplevel.set_parent`). Not
    built: no macOS or Linux PC here to try it on. LATER until one is.

- P2 · <span style='color:lightgreen'>DONE</span> · **WN14: Where one window alone shows, Settings' close button asks to close Storvald.**
  `program/windows.rs`, `show_window`: where the host shows one window
  alone (a PC whose GPU is refused, a program shown inside another, a
  phone), the page opens over the page that asked (`Request::Go`). Its
  title bar's close button asks to close "its window", which is the
  program's first; a second `show_window` made the page again; and the
  page's bar took the place of the first window's title bar.
  USER SEES: on a PC whose GPU is refused, the X of Settings closes
  Storvald. In Storvald since `f28064a` (2026-12-29), in no release.
  Check: `program::windows_test::a_page_that_stands_in_for_a_window_closes_by_a_step_back`.
  SILENT-DROP, confidence high. Found while building WN8.
  - SHIPPED (2026-12-29): the program knows each page that stands in for a
    window (`Windows::stand_ins`). Such a page shows once; an ask to close
    its window, its own or by the window's name, is a step back from it;
    its `TitleBar` is no window's title bar. The check was seen red.

- P2 · <span style='color:lightgreen'>DONE</span> · **WN21: A project whose tab was closed opens as new.**
  The user, 2026-12-29: "Let's keep pane window between runs and between
  open/close as well."
  Today `AppState::close_project` (`crates/storvald/src/lib.rs`) takes the
  project out of `OpenTabs::projects`, and with it all `OpenProject` holds:
  the open files, the open folders of the tree, the layout
  (`OpenProject::layout`). `open_project` starts from `OpenProject::new`.
  Between runs all of it is kept (`tabs.json`).
  USER SEES: a project's tree dragged to a second monitor is back in the
  window after the project's tab was closed and the project opened again,
  and no file is open.
  PROPOSED (Claude): a closed project is kept as it was left, and opens as
  it does at a start of Storvald: files, tree, layout, pane windows. One
  way to put a project back, the one a restart has. The other way: keep
  the layout alone.
  Check: `shell::` test that closes a project's tab, opens the project,
  and finds its pane window asked for again.
  DESIGN, confidence medium: "open/close" may also mean Storvald's own.
  - DECIDED 2026-12-29 (the user): "go with: Recommended: a closed project
    comes back as you left it, the same way a restart brings it back."
  - SHIPPED (2026-12-29): `tabs.json` keeps the projects whose tabs were
    closed, each as its page was left (`OpenTabs::closed`, the last
    `CLOSED_PROJECT_LIMIT` = 20, as many as Home lists as recent).
    `OpenTabs::close` puts a project there, `OpenTabs::open` takes it
    back; the picked tab's page says how it is before its tab closes
    (`close_project_tab`). A closed project's terminals are not kept:
    those at rest end with the tab. Checks:
    `shell::a_project_closed_and_opened_again_is_as_it_was_left` (with a
    restart between the close and the open),
    `open_tabs::tests::a_closed_project_opens_as_it_was_left` (both seen
    red).

- P2 · <span style='color:lightgreen'>DONE</span> · **WN23: A tab closed in a window of tabs closes its project.**
  The user, 2026-12-29: "when closing Project tabs in separate window or
  in same window but not on top (once built later), return them to main
  window at the end of the top project tab".
  Before, `TabsWindowPage`'s `Handler::TabClosed` closed the project
  (`close_project_tab`), while the window's own close button gave its
  tabs back to the first window (`window_closing`).
  USER SEES: the cross on a project's tab in a second window closes the
  project.
  Check: `shell::a_window_of_tabs_closes_with_its_last_tab`.
  DESIGN, confidence medium: Claude read "Project tabs" as the tabs of
  projects, not as the pane named "Project", which has no close button.
  - SHIPPED (2026-12-29): a tab's cross, Ctrl+W and the middle button in
    a window of tabs do what "Move back to main window" in the tab's menu
    does: the tab goes to the first window, after the tabs there, with
    its page as it is, and the first window's picked tab stays picked. A
    project closes by its tab in the first window. The button's
    accessibility name says "Move back to main window". The check failed
    with the old words ("the project is closed") against the new code.
    "In same window but not on top": nothing puts a project's tab there
    yet.

- P2 · <span style='color:lightgreen'>DONE</span> · **WN22: Panes of two projects in one place.**
  The user, 2026-12-29: "I would like to also have storvald project open
  side-by-side with say PaintTest1, or even have PaintTest1 files dragged
  into Storvald pane etc. how would that design look like?"
  Today a project is one page (`ProjectPage`) under its tab, with one
  `Dock panes`; a pane's key is a path inside that project
  (`OpenProject::open_files`); a drag in gogo stays in its page. Two
  projects side by side: one of the two tabs dragged out of the strip
  into a window of tabs (WN19).
  USER SEES: no file, chat or terminal of one project can lie beside
  another project's panes.
  PROPOSED (Claude), for the user to decide: a pane knows its project, and
  a project's Dock takes panes of any open project. First by a tab's menu
  ("Move to" and the other open projects), then by a drag from one window
  to another.
  Check: none yet.
  DESIGN, confidence medium.
  - DECIDED 2026-12-29 (the user): on the tab's menu: "tab menu - no need
    to update, right-click there is not discoverable imo"; on the drag
    from one window to another: "sounsd good"; on the panes of a project
    whose tab closes: "hmm, maybe keep them, let's test it out".
  - Remaining: all of it. The engine's part (what a Dock is told when a
    pane of another page is let go over it) was proposed to the user
    2026-12-29, with the title bar and the mark of WN19.6.7.
  - DECIDED 2026-12-29 (the user), on the Dock's word: "on_pane_from_outside"
    (written `on:pane_from_outside=`, as every event word is).
  - Found 2026-12-29, before any of it was built, and asked of the user:
    what moves with a pane. A pane of a project shows a page of its own
    (`FilePage`, `ChatPage`, a terminal's, `LivePage`) in a `ChildPage`
    box, and that page reaches its project through its parent
    (`host.with_parent_page::<ProjectPage>`, 19 calls in 5 files). Moved
    as it is into another project's page, it would save, run and search
    in the wrong project. Two ways: (a) the page moves as it is, with
    what was typed, its caret and its scroll, and each page is told its
    project in place of asking its parent; (b) the other project's page
    makes a new page for the same file, chat or terminal, and what was
    typed is saved first. Claude recommends (a).
  - The steps, once that is answered:
    - WN22.1 <span style='color:lightgreen'>DONE</span>: gogo and TurboDot: a Dock
      with `on:pane_from_outside=` shows its mark under a pane window of
      another page and hears the drop; the page's code asks what came and
      puts its own pane at the marked place.
      - DECIDED 2026-12-29 (the user), on what moves with a pane: "(a)
        The page moves as it is (recommended). yes".
      - DONE 2026-12-29: the event word `pane_from_outside`, a Dock's
        alone (G0072 elsewhere), with a plain handler. gogo:
        `Runtime::show_outside_pane_landing`, `drop_outside_pane`,
        `land_panes_from_outside`, `pane_window_keys`. TurboDot: the loop
        offers a held pane window to the windows of other pages
        (`Program::show_outside_pane_landing`,
        `Program::drop_pane_window_outside`); in the handler the page's
        code calls `Host::with_page_of_outside_panes` and
        `PageUi::land_panes_from_outside`. Card
        `docs/cards/event/pane_from_outside.md`, the reference. Checks:
        `dock::a_pane_from_outside_lands_where_the_dock_showed_its_mark`,
        `a_pane_let_go_over_another_pages_dock_is_that_pages` (both seen
        red). The loop's part ran in no test.
      - Limits, each a call of Claude's: only a pane that is a row of a
        `repeat` comes from outside (not a project's tree, which the
        file writes by itself); panes of a window with several groups
        arrive as tabs, one behind the other; two pages in ONE window
        are not offered each other's panes by the loop yet.
    - WN22.5 <span style='color:lightgreen'>DONE</span>: the first step: a
      FILE of another project arrives as a file from outside the project.
      - DECIDED 2026-12-29 (the user): "yes do small step first".
      - DONE 2026-12-29: `Dock panes … on:pane_from_outside=PanesArrived`
        in `ui/project_page.gogo`. The page that hears it asks the page
        the panes are of (`ProjectPage::give_file_panes`), which takes
        each file out of its list and tells the file's page its new
        project and path (`FilePage::move_to_project`: what was typed and
        not saved is listed under the project that shows it). The page
        moves as it is (`Nav::move_child_page_here_as`, new in TurboDot:
        the box here keeps the page under another key), and its pane
        lands where the mark was (`ProjectPage::take_panes_from_outside`).
        A file in a folder of the taking project gets its path in that
        project; one that is open there already is saved and closed where
        it came from. Checks:
        `shell::a_file_let_go_over_another_projects_panes_is_open_there`,
        `a_child_page_moves_alive_into_a_box_of_another_window` (both seen
        red).
      - What it lacks, as agreed for the step: the tab does not say the
        project; "Run" and the build's marks are the host project's; a
        chat, a terminal, what runs live and a file Storvald carries stay
        in their window; the project's tree does not move.
    - TRIED (2026-12-29, the user, with files of two projects in windows
      of their own): "I can put oc1 file from opencode project into make1
      makepad project, but I cannot put oc1 and make1 in the same tab
      window. also, when switching project tabs I don't want tabs outside
      of project to disappear. every tab moved anywhere sounds good".
      Found: a pane's window is a part of its project's page. The loop
      offers a held one to the windows of other pages, and to no pane
      window of another page (`window_under_held(at, false)`); and it hides
      a pane's window while its page's box is hidden, as behind another
      tab (`Program::is_pane_window_shown`), which Claude built on purpose.
      Asked of the user the same day: whether a pane's window stays a part
      of its project, and what "every tab" covers.
    - DECIDED 2026-12-29 (the user, in a dialog): a pane's window "Stays
      with its project (Recommended)": it belongs to the project its first
      tab came from, stays open whatever project tab shows, and takes tabs
      of other projects; closing that project's tab closes the window, and
      tabs of other projects in it go back to their own project. Not
      taken: a window that belongs to no project. And which tabs move
      between projects and such windows: "Chats, Terminals, Live app and
      tree, Project tabs at 4 px" (the last: the strip of project tabs lets
      a tab go 4 epx out of it, as a file's tab).
    - The steps of that, each with what the person sees:
      - WN22.6 <span style='color:lightgreen'>DONE</span>: TurboDot: the windows
        of a page's panes stay open and run while the page's own box is
        hidden. USER SEES: a file in a window of its own stays on screen,
        and takes typing, when another project's tab is picked.
        - DONE 2026-12-29, for both ways a page leaves its box. A box that
          is not drawn (`visibility=gone`): a child page whose box lies in
          a pane window of such a page counts as seen
          (`Program::is_in_hidden_box`, `gogo_ui::Runtime::pane_window_of`),
          and hears neither `covered` nor `show` with the page
          (`tell_box_shown`, `follow_page_in_pane_window`). A box that
          shows another page (`Nav::show_child_page` with another key, as
          Storvald's project tabs): a page with pane windows is kept
          behind in place of put asleep (`put_behind`): laid out, with no
          `frame` call and no key, neither drawn nor pressed in its box;
          it falls asleep when its last pane window closes
          (`put_asleep_behind`). `Program::is_pane_window_shown` asks only
          whether the page is among its window's pages. Checks:
          `a_pane_window_stays_while_the_box_of_its_page_is_not_drawn`,
          `a_pane_window_stays_while_the_box_of_its_page_shows_another_page`,
          `shell::a_projects_pane_gets_a_window_that_stays_when_another_tab_is_picked`
          (each seen red). Limits: the project's own page gets no `frame`
          call behind another tab, only the pages in its floating panes;
          a project whose tab was never picked in this run has no page
          yet, so its floating panes open when its tab is picked first;
          typing in a floating pane behind another tab ran in no test.
      - WN22.7 <span style='color:lightgreen'>DONE</span>: the loop offers a held
        pane's window to the pane windows of other pages. USER SEES: a
        file of one project let go over the window of another project's
        file is a tab there.
        - DONE 2026-12-30. The loop asks for the topmost window of the
          program under the held one, pane windows too, and a hidden one
          never (`under_held_pane_window`): where that window shows the
          held pane's own page (`Program::is_page_of_pane_window_seen_in`:
          its window while its box is drawn, or another pane window of
          it), the pane lands as before; where the page takes nothing, the
          other pages there are asked. Over a pane window, the page asked
          is the one whose pane window it is, also while that page is
          behind another tab (`pages_under_outside_pane`); a point of
          `Program::show_outside_pane_landing` and
          `drop_pane_window_outside` may lie in a pane window, as
          `drop_pane_window`'s. gogo needed no change. With it, a held
          pane's window whose project is behind another tab no longer
          lands in that project's hidden panes, and two pages in ONE
          window are offered each other's panes. Checks:
          `a_pane_let_go_over_another_pages_pane_window_is_a_tab_there`,
          `shell::a_file_let_go_over_another_projects_file_window_is_a_tab_there`
          (the second seen red). The loop's part ran in no test: it needs
          a real pointer.
        - Found and fixed with it, in no test either: a window of tabs
          held over a window that shows a pane window was told to that
          pane's page as a point of the page's own window
          (`tell_window_held`, `held_window_let_go`), so a project's
          window held over the top of a floating file could show its line
          in the strip of project tabs behind, and land there. The point
          is one of the pane window now, where no strip of project tabs
          lies.
      - WN22.8 <span style='color:lightgreen'>DONE</span>: the strip of project
        tabs lets a tab go 4 epx out of it where windows follow the
        pointer.
        - DECIDED 2026-12-29 (the user), on which tabs move: "Except
          Storvald Home tab". Home's tab stays in its strip.
        - DONE 2026-12-30, in gogo, for every `Tabs` with `on:drag_out=`:
          where the host's windows follow the pointer, a tab leaves as far
          out of its strip as a press may shake (4 epx with a mouse), in
          place of 24 epx (`tab_drag::is_dragged_out`). Home's tab is
          written in the file, and such a tab never leaves. Check:
          `tabs::a_tab_is_dragged_out_of_its_strip` (seen red). The
          reference and the card of `drag_out` say it.
      - WN22.9 <span style='color:lightgreen'>DONE</span>: a project's tab closed:
        the tabs of other projects in its pane windows go back to their
        own project.
        - Landed 2026-12-30 for a terminal (WN22.11): `ProjectPage::left`
          sends each guest home. Remaining: a chat, what runs live, the
          tree.
        - Landed 2026-12-30 for what runs live. Remaining: a chat, the
          tree.
        - Landed 2026-12-30 for a chat. Remaining: the tree (WN22.12).
        - Landed 2026-12-30 for the tree (WN22.12) and for files
          (WN22.14).
    - WN22.2 <span style='color:lightgreen'>DONE</span>: Storvald: a pane's key
      names its project; the pages of panes are told their project.
      - Found 2026-12-29, and asked of the user before building: the
        pages of panes carry their project already (`FilePage::new(folder,
        path)`, `ChatPage::new(folder, session, ..)`, a terminal's page
        its terminal); their calls to the parent are asks to the page
        they lie in ("open this link beside me"). And a project's page
        already shows a file that lies outside the project, under its
        full path (`ProjectPage::open_elsewhere`). So a first step is
        small: a FILE of another project arrives as such a file, with its
        page as it is (what was typed, caret, scroll); it stays when its
        project's tab closes, and over a restart, with no more code. What
        that step lacks: the tab does not say the project, "Run" and the
        build's marks are the host project's, and chats and terminals do
        not move (a chat's key and title are its own project's; a
        terminal's number is the program's, so it is the easier of the
        two). The whole of it: each open pane's entry holds its project.
      - Found 2026-12-30, before a chat, a terminal or what runs live
        was moved, and asked of the user: each is tied to its project in
        three ways a file is not. (1) Its page asks the page it lies in
        for things of its OWN project, 7 calls in `chat_page.rs` and
        `live_page.rs` (`host.with_parent_page::<ProjectPage>`; a
        terminal's page has none): a link
        pressed in a chat opens "beside me" by a path in its project,
        "Run live" starts its project's app, a pick in the live app opens
        its `.gogo` file. In another project's page those would open,
        start and save in the wrong project. (2) Its project's tree lists
        it, names its tab (`ProjectPage::sessions`, `terminals`) and ends
        it: a terminal at rest ends with its pane
        (`ProjectPage::leave_terminal`), Claude ends its turn in a chat
        nobody sees (`free_page`). (3) `tabs.json` keeps it under its
        project (`OpenProject::open_files`). And the tree is no page of
        its own: it is the project's page itself (`Pane sidePane` written
        in `ui/project_page.gogo`, most of `project_page.rs`), and gogo
        takes only a row of a `repeat` from outside.
        PROPOSED (Claude): such a pane stays its own project's and is a
        guest where it shows: its row stays in its project's tree and a
        press there shows it where it is; its tab says its project; what
        its page asks goes to its own project's page; closing its tab
        does what it does at home. The tree: a step of its own, after it
        became a page.
      - DECIDED 2026-12-30 (the user, in a dialog). Whose such a pane is:
        "Guest, stays A's (Recommended)": its row stays in its project's
        tree, a press there shows it where it is, its tab says its
        project, links and Run live act in its own project, closing its
        tab does what it does at home. Its project's tab closed while it
        is a guest: "Closes with A (Recommended)", as today when a project
        closes; files moved to the other project stay. The tree: "Now,
        before the rest": the tree becomes a page of its own first, then
        all four kinds move.
      - The steps of that, in this order (Claude's plan, 2026-12-30):
        - WN22.10 <span style='color:lightgreen'>DONE</span>: the tree is a page of
          its own (`ProjectTreePage`, `ui/project_tree_page.gogo`) in a
          box of the pane "Project". The project's page keeps every
          list and rule; it writes into the tree's page, and what the
          person does in the tree comes to it at the start of the next
          frame (a page whose function runs cannot be called back, so the
          tree's page only notes what happened). USER SEES: nothing new.
          - Trap: the Storvald that runs from this folder follows
            `ui/project_page.gogo` with the code it was built from. So
            that file changes by ADDING lines only (the box for the
            tree's page) until the new build runs; the old tree's lines
            leave it in a last save of their own.
          - Landed 2026-12-30: the tree's lines are `ui/project_tree_page.gogo`,
            its page `ProjectTreePage` (`src/project_tree_page.rs`) in the
            box `tree` of the pane "Project". The project's page reaches it
            with `ProjectPage::in_tree`; the tree's page notes what the
            person does (`AppState::tree_notes`), and Storvald's state
            hands the notes on at the start of the next frame
            (`App::frame`, `hand_on_tree_notes`, `ProjectPage::take_tree_note`).
            The tree's page keeps its own zoom, which row or field takes
            the keyboard after its layout, and the question before a
            delete, which lies inside the pane now (a page larger than its
            box is drawn smaller). TurboDot: `AppHost::with_every_page`.
            Checks: Storvald's suite, 283 passed, and its 28 picture tests
            with a GPU; `hooks_order::a_programs_state_reaches_every_page_of_a_type_in_its_frame`
            (seen red). Pictures `file_menu_delete.png`, `file_menu_open.png`,
            `side_pane.png` looked at.
            Remaining: the old tree's lines in `ui/project_page.gogo`
            (`Column side`, hidden by the page's code) and their handler
            arms in `ProjectPage::handle` leave once the user runs a build
            with the tree's page.
          - Landed 2026-12-30, the remaining part (the user, of the build
            with the tree's page: "1. done"): the old tree's lines, the
            old question before a delete and their handler arms are out
            of `ui/project_page.gogo` and `ProjectPage::handle`, in one
            save of the file. Tried first with no window: a build from
            before this save refuses the file ("a changed node list needs
            a rebuild") and keeps its page, so the Storvald that runs
            shows no change until it is built again.
        - WN22.11 <span style='color:lightgreen'>DONE</span>: a terminal, a chat
          and what runs live are guests in another project's panes or
          floating window: the page moves as it is, its tab says its
          project, its row stays in its own tree and a press there shows
          it where it is, and it closes with its project. USER SEES: a
          chat of one project beside the files of another.
          - Landed 2026-12-30, a terminal: its pane's window, or a
            window of tabs with it, let go over another project's panes
            or pane window makes it a guest there (`ProjectPage::give_guest`,
            `take_panes_from_outside`). The pane's key there is
            `pane_kind::guest_path(project, path)` (`PaneKind::Guest`); the
            page moves as it is (`move_child_page_here_as`). Its own
            project keeps `shown_elsewhere`, lists its row, and hands the
            tab's title and icon to the other page (`GuestLook`,
            `tell_guest_looks`); the tab shows its project's name small
            beside the title. A press on its row shows it where it is
            (`show_guest`): the other project's tab is picked, unless the
            pane is in a window of its own. Its tab closed there does
            what it does at home (`guest_closed`: a shell at rest ends).
            Its own project's tab closed: the guest closes. The other
            project's tab closed: it has its pane at home again, with a
            new page on the same program (`take_guest_back`), which is
            WN22.9 for a terminal. Let go over its own project's panes,
            it is that project's pane again (`Given::Home`). At the next
            start it opens at home (`open_files_to_keep`) until WN22.13.
            Checks: `terminal::a_terminal_let_go_over_another_projects_panes_is_a_guest_there`
            (seen red), `terminal::a_guest_terminal_goes_home_and_closes_with_its_own_project`.
            Not built: a press on the row of a guest that is in a window
            of its own does not bring that window to the front. The
            guest's tab takes a new title when its own project's page
            next gets a frame (its tab picked).
            Remaining: a chat and what runs live. The chat waits for the
            other session's uncommitted work on `chat_page.rs`.
          - Landed 2026-12-30, the program that runs live: the same way
            (`give_guest` takes `PaneKind::Live`). Its page asks its own
            project to start it (`ProjectPage::with_project_page`, by
            `LiveRun::project`), and the page it is in for a file beside
            it: `go_beside_pane_of(of, pane, path)` opens the file of the
            program's project by its full path where the pane is a guest
            (a mistake's link, Pick). The line of the `.gogo` file in use
            is named from the program's project (`gogo_line_in_use_of`,
            `is_pane_in_use`). Its tab closed where it is a guest ends
            the run, as at home; the other project's tab closed: its pane
            is at home again, on the same run. Check:
            `a_program_that_runs_live_is_a_guest_in_another_projects_panes`
            in `tests/live.rs` (seen red).
            Not built: Ctrl+P over a program that is a guest opens no box
            (`open_go_to_beside_live`: the box lists the files of the
            project it shows in).
            Remaining: a chat.
          - Landed 2026-12-30, a chat: the same way (`give_guest` takes
            `PaneKind::Chat`). Its page asks its own project to keep its
            tab (`ChatPage::keep_open`, by `with_project_page`), and the
            page it is in to open a link's file: `open_link_of`,
            `open_at_of` open the file of the chat's project by its full
            path where the chat is a guest. Its tab closed where it is a
            guest does what it does at home (`leave_chat`, taken out of
            `free_page`): Claude's program is let go of once its turn
            ends, and a session in which nothing was said goes. A folder
            deleted in the tree closes the guests in it (`delete_asked`).
            Check: `chat::a_chat_let_go_over_another_projects_panes_is_a_guest_there`
            (seen red).
            Not built: "+ New session" does not show a chat in which
            nothing was said while that chat is a guest (`show_unused`
            asks the panes of its own page): it starts another.
          - Remaining, with all three kinds landed: the three parts under
            "Not built" above (a guest's own window to the front, Ctrl+P
            over a guest program, "+ New session" and a guest chat).
          - Landed 2026-12-30: "+ New session" shows the chat in which
            nothing was said where it is a guest, and starts no second
            session (`ProjectPage::unused_guest_chat`). Check:
            `chat::a_new_session_shows_the_unused_chat_that_is_a_guest`
            (seen red). Remaining: a guest's own window to the front (it
            needs a call in TurboDot that brings a pane's window to the
            front: `WindowsAsk::BringToFront` exists, no page can ask for
            it by a pane), Ctrl+P over a guest program.
          - DECIDED 2026-12-30 (the user, asked whether to add that call
            to TurboDot): "4. yes".
          - Landed 2026-12-30: `Nav::bring_pane_window_to_front(pane)` in
            TurboDot asks the loop for the window that shows that pane
            (`WindowsAsk::BringToFront`); nothing for a pane in its Dock.
            Storvald calls it where a file opens or is picked
            (`ProjectPage::open_file`) and where a guest is shown
            (`show_guest`). Checks:
            `a_page_brings_the_window_of_its_pane_to_the_front` (TurboDot,
            seen red),
            `terminal::a_press_on_a_row_brings_the_window_of_its_pane_to_the_front`
            (seen red). The reference and the card of
            `can_drag_pane_to_new_window` say it. Not run: a real window.
            Remaining: Ctrl+P over a guest program.
          - Landed 2026-12-30, the remaining part, with WN22.15.
        - WN22.12 <span style='color:lightgreen'>DONE</span>: the tree is a guest
          the same way. gogo offers a pane the file writes by itself to
          another page (today only a row of a `repeat`).
          - Found 2026-12-30, OPEN, the user decides before it is built:
            a press in a tree that is a guest opens something (a file, a
            session's chat, a terminal, Run live). Where does that show?
            (a) Where the tree is, Claude's recommendation: a file opens
            beside the tree as a file from outside that project, a chat,
            a terminal and Run live open there as guests. It is the rule
            a guest chat's links follow already. (b) In the tree's own
            project: its tab is picked, and its page shows without its
            tree, which is elsewhere.
          - DECIDED 2026-12-30 (the user): "2. a". What a press in a
            guest tree opens shows where the tree is.
          - Found 2026-12-30, and fixed as the first part: a project's
            page behind another project's tab gets no `frame`
            (`Program::put_behind`), and all it follows is followed
            there. USER SAW: with the pane "Project" in a window of its
            own and another project's tab picked, a terminal whose
            program had ended kept its row in that window, and the
            sessions said what they did when the tab was left. Now
            Storvald's state has such a page work on at each frame while
            a pane of it shows, in a window of its own or as a guest
            (`project_page::work_on_unseen`, `ProjectPage::work_on`,
            `shows_elsewhere`; gogo: `Runtime::has_pane_windows`). Check:
            `terminal::the_project_pane_in_its_own_window_follows_its_project_behind_another_tab`
            (red before the fix).
          - Engine part, Claude's to choose: the Dock tells the page that
            gives panes of a pane the file writes by itself (today
            `Host::with_page_of_outside_panes` hands over the keys of a
            `repeat`'s rows only), and that pane hides where its page
            left. The tree's page moves as the others do; its project's
            page reaches it wherever it is (`in_tree` by the tree's
            `home`, with `with_every_page`).
          - Landed 2026-12-30, the engine part: gogo's
            `Runtime::pane_window_panes` says each pane of a pane window
            as its page knows it (`dock::OutsidePane::Row(key)`,
            `Written(node)`), in place of `pane_window_keys`; TurboDot's
            `Host::with_page_of_outside_panes` hands those on, and a
            held window with a written pane alone shows the mark and
            lands. BREAKS: the third value of that call's closure was
            `&[ItemKey]`; `pane_window_keys` is gone. Storvald was the
            one caller; FanRust writes no Dock. Check:
            `dock::a_pane_window_says_its_panes_as_their_page_knows_them`
            (seen red). The reference and the card of `pane_from_outside`
            say it.
          - Landed 2026-12-30, Storvald: the pane "Project", let go in its
            window over another project's panes, is a tab there
            (`ProjectPage::give_tree`, key `guest_path(project, TREE_PATH)`,
            `PaneKind::Tree`): the tree's page moves as it is, its tab says
            "Project" and its project's name, and its own project's pane
            hides. Its project's page still writes its rows and hears it
            (`in_tree` finds it by its `home`), and works on though its
            tab is not picked (`work_on_unseen`). A press in it opens
            beside it, in another group of tabs or a new one
            (`open_where_tree_is`): a file by its full path
            (`open_beside`), a chat, a terminal and Run live as guests
            (`take_beside`). Its tab closed there, or that project's tab:
            the tree is in its own pane again, made anew with the same
            rows open (`take_tree_home`); let go over its own project's
            panes it moves back as it is. Check:
            `guests::a_projects_tree_let_go_over_another_projects_panes_is_a_guest_there`
            (seen red),
            `guests::a_guest_tree_let_go_over_its_own_projects_panes_is_its_pane_again`
            (seen red).
            Not built: a file that is open in its own project stays open
            there too when the guest tree opens it. At the next start the
            tree is at home (WN22.13).
            OPEN, the user decides: the pane "Project" in a window of its
            OWN project, with another project's tab picked: a press in it
            opens the file in its project's panes, behind that tab.
          - DECIDED and landed 2026-12-30 with WN22.14: the file opens in
            the tree's own window. A file that is open in its own project
            moves to where the guest tree opens it, with its page.
        - WN22.13 <span style='color:lightgreen'>DONE</span>: `tabs.json` keeps
          where each guest shows; the next start puts it back.
          - Found 2026-12-30, OPEN, the user decides before it is built:
            a project's page is made when its tab is first picked, and a
            guest needs the page of its own project (its terminals, its
            sessions, what runs live). (a) At the start Storvald also
            makes the page of each project that has a guest elsewhere,
            unseen: the guests are back at once, and the start reads one
            more project for each (Claude's recommendation, with the
            start's time measured before and after). (b) A guest comes
            back once its own project's tab is picked: the start costs
            nothing more, and until then the guest's place is empty.
            Until this is built a guest opens in its own project at the
            next start (`open_files_to_keep`).
          - 2026-12-30 (the user): "3. explain with example".
          - DECIDED 2026-12-30 (the user): "Yes, start should open all
            pages - project pages are not special anymore." Every open
            project's page is made at the start, with or without guests.
          - Landed 2026-12-30. The first window and each window of tabs make
            the page of every project of theirs, the picked one last
            (`shell_page::make_pages_behind`); the others sleep in their
            box. A page with a pane in a window of its own does not sleep:
            its windows open at the start (TurboDot
            `Program::has_pane_windows_of`). USER SAW before: the window of
            a project's file came back only once that project's tab was
            picked. A project's kept open files hold the guests of its page
            (`guest_path`), its layout their places; the project a pane is
            of finds it there (`OpenTabs::shown_elsewhere`). A pane behind
            another tab gets its page, and a terminal its program, when it
            shows (`ProjectPage::show_file_pages`), and a project nobody
            sees reads its folder then too (`start_first_read`).
            Measured, optimized build with no window, eight projects of 440
            files: first frame after 15.6 ms before, 15.8 ms now, 14.6 ms
            with one project; with all eight reading at once it was 22 ms.
            Checks, each seen red:
            `guests::panes_lie_among_another_projects_after_a_start`,
            `guests::a_files_window_is_there_after_a_start_on_another_tab`,
            `guests::a_guest_file_deleted_between_two_runs_is_closed`,
            `open_tabs::a_project_knows_its_panes_in_other_projects_until_it_closes`,
            TurboDot
            `a_page_behind_another_from_the_start_asks_for_its_panes_window`.
            Not run: a real window.
        - WN22.14 <span style='color:lightgreen'>DONE</span>: panes are not
          special. The user, 2026-12-30: "Lets simplify- panes are not
          special. Each pane e.g. file or the project pane carries a
          project. Opening file by clicking, opens it in tbe same group
          of tabs where I clicked. When we have files with mixed projects
          in tve same tab dock, we show the project name for each".
          USER SEES: a file moved into another project's panes is still
          its own project's file, and its tab says so.
          - DECIDED 2026-12-30 (the user, dialog), a file pressed in the
            tree: "Files' group, same window (Recommended)". The tree
            stays in view; a link in a file or a chat opens in that one's
            own group; a tree that shares a group with files opens there.
          - DECIDED 2026-12-30 (the user, dialog), project A closed while
            its file lies in B's panes: "Closes with A (Recommended)".
            What was typed is saved first. This replaces "files moved to
            B stay".
          - Landed 2026-12-30. A file is a guest like the other kinds
            (`pane_kind::guest_path`, `project_and_path`): `FilePage`
            keeps its own project's folder and path, unsaved typing stays
            listed under its own project, "Copy" and the line over the
            text say its path there, "Wrap" and "Preview" stay. With a
            guest in a page every tab there says its project
            (`ProjectPage::show_open_files`), and "project/folder" where
            two files of one project share a name. A press in the tree
            opens in the tree's window (gogo
            `Runtime::open_new_panes_near`, `ProjectPage::open_near_tree`),
            in a group of its own beside the tree when that window has no
            files. A project that closes saves and closes its panes
            wherever they lie. A rename or a delete at home reaches them
            too. Checks, each seen red: `crates/storvald/tests/guests.rs`,
            gogo `dock::a_new_pane_opens_near_the_pane_it_was_asked_for`.
            Files an earlier, unreleased version kept by their full path
            in another project stay so until they are closed. The tab of
            the pane "Project" in its own page: WN22.16.
          - Not as asked, the user may change it: a link in Run live (a
            mistake, Pick) opens the file BESIDE the app and not over it,
            so the app stays in view.
          - DECIDED 2026-12-30 (the user, with a picture: opencode's tree
            as a tab beside a chat, `flake.nix` in use in another group,
            Storvald's own tree at the right): "I want clicking on
            opencode project file to be no different than opening any
            other file - no special casing", "I expect it to open in the
            same place as if I open a fil from Storvald". This replaces
            "a tree that shares a group with files opens there": the file
            had opened over opencode's tree.
          - Landed 2026-12-30. One rule for each tree, and for Ctrl+P
            while the person is in a tree: in the tree's window, the group
            used last that shows no tree; with none, a group with files
            behind a tree; with none, a group of its own beside the tree
            (`ProjectPage::open_from_tree`, gogo
            `Runtime::open_new_panes_in_window_of`, which takes the place
            of `open_new_panes_near`). Checks, each seen red:
            `guests::a_file_opens_in_one_place_from_any_tree`, gogo
            `dock::a_new_pane_opens_in_the_window_it_was_asked_for`.
        - WN22.16 <span style='color:lightgreen'>DONE</span>: the tab of the pane "Project"
          in its own project's page says no project while the other tabs
          there do. Found 2026-12-30: a page's code cannot write into the
          tab of a `Pane` that the file writes by itself (gogo gives code
          no names for the parts of `template Tab`). The tree's own first
          line says the name. To decide with the user: a way in gogo to
          set such a pane's `$params` from code.
          - PROPOSED 2026-12-30, after the user's "maybe just a var?":
            nothing new in gogo. A page value reaches such a tab today
            (tried in a test that was not kept: the tab shows the written
            name from the next frame). In `ui/project_page.gogo`:
            `$projectName = ""` at the top, and `folder=$projectName,
            folder_shows=visible` on the line of `Pane sidePane`. In
            `ProjectPage::show_open_files`, beside what the other tabs get:
            `host.ui.set_theme_text(Theme::ProjectName, …)`, the project's
            name while panes of several projects lie in the page, else "".
            Cost: the tab is 6 epx wider while it says no project (the gap
            of its Row); the page is laid out whole when the name comes or
            goes, not in other frames. The user decides.
          - Landed 2026-12-30 as proposed (the user: "yes, build the design
            for project as you recommend"). Check:
            `guests::tabs_say_their_projects_while_panes_of_two_lie_together`,
            which counted one name fewer without it.
        - WN22.15 <span style='color:lightgreen'>DONE</span>: Ctrl+P over every
          open project, from anywhere. The user, 2026-12-30: "Ctrl+p -
          make it search in any project showing for each match it's
          project name and ctrl+p is always available anywhere. If Ctrl p
          in a file from a given project or that projects pane, show it's
          results first-ish in sort order". USER SEES: Ctrl+P on any tab
          or window lists files of all open projects, each with its
          project's name.
          - DECIDED 2026-12-30 (the user, dialog), Ctrl+P in a terminal
            and in an app that runs live: "Storvald, always
            (Recommended)".
          - Landed 2026-12-30. The box is a page of its own
            (`go_to_page.rs`, `ui/go_to_page.gogo`), shown by a project's
            page, by the window's own page while Home shows, and by the
            Settings window's page; in a pane's own window it lies over
            that window (`ProjectPage::lay_go_to_over`). Order: a file's
            own name with the letters side by side, its name with them in
            their order, then its path the same two ways; in each of the
            four, files of the project in use come first. Projects not
            seen in this run are looked through when the box asks.
            Checks, each seen red: `crates/storvald/tests/go_to.rs`, two in
            `go_to_page.rs`, and those of a terminal and of Run live.
            In no test: real windows with a real keyboard.
          - CHANGED 2026-12-30 (the user, with a picture: "I don't want the
            project name on the very right side of Ctrl+P. I want it as
            part of the folder e.g. storvald/perf/ui"): the name is the
            first of the folders beside a file's name.
          - Not as asked, the user may change it: the project's name shows
            only while more than one project is open; a file that is open
            shows where it is and does not move here; over an app that
            runs live the file opens beside the app; from the Settings
            window the file opens in Storvald's first window, and the
            keyboard stays in Settings.
    - WN22.3 <span style='color:lightgreen'>DONE</span>: Storvald: a project's
      page takes the pane, with its page as it is; its tab says the
      project it is of; `tabs.json` keeps it.
      - Landed 2026-12-30 with WN22.11 to WN22.14.
    - WN22.4 <span style='color:gray'>CUT</span>: the panes of a project
      whose tab closes stay where they are (the user: "maybe keep them,
      let's test it out").
      - CUT 2026-12-30 (the user, dialog): "Closes with A
        (Recommended)": a project that closes takes its panes along
        (WN22.14).

- P2 · <span style='color:orange'>PENDING</span> · **WN27: Projects side by side in one window.**
  The user, 2026-12-30: "I want to be able to put any project pane in any
  other pane. e.g. put Makepad on the right inside Scribefu or even
  side-by-side with scribe fu (more important) so that my top line in
  Storvald contains 2 or more groups of tabs", "my goal is to sometimes
  have 2 projects side-by-side so I can see output from 2 AIs, sometimes I
  may want to drag a project pane (the top level) just as any other tab
  around. The only difference between a top-level project tab and regular
  tab is that the top-level project tab never disappears until it's closed
  from the top (weird now that I said it). maybe I'm digging myself in
  with layout decisions".
  USER SEES: a window shows one project at a time.
  PROPOSED (Claude), for the user to decide. Two levels that never mix: the
  top line holds projects, a project's page holds panes.
  - The window's strip (`Tabs tabs` in `ui/shell_page.gogo`) and the one box
    under it become a `Dock` whose panes are the projects: each group has
    its own tabs in the top line and shows one project. A project's tab
    dragged to the side of the window makes a group there; into another
    group's tabs, it joins them. Side by side alone, not one over the
    other: the strips stay in the top line.
  - Not a project inside another project's page: the inner one has no tab
    in the top line, closing the outer one has to close or move it, and two
    projects could lie in each other.
  - Not one flat Dock with no project tabs: a press on one tab brings all
    panes of a project back today.
  - Issues. (1) gogo has no Dock whose strips are the window's title bar:
    room for the window's buttons in the last strip, free room that moves
    the window. New syntax, a design round of its own. (2) Storvald counts
    on one shown project a window (`OpenTabs::picked`, `is_picked`, the
    box `content` in `shell_page.rs` and `tabs_window_page.rs`): it becomes
    the projects that show, and the one in use, for Ctrl+P, Ctrl+Tab and
    the window's title. (3) Two trees and two sets of files need width: a
    key that hides the tree. (4) `tabs.json` gets the groups. (5) Two pages
    are laid out and drawn in a frame: to measure.
  - Tried 2026-12-30 in a test that was not kept: a Dock in a pane of a Dock
    is laid out and gets its frames, also while a pane of each is in a
    window of its own. Not tried: input there.
  - A window of tabs (`TabsWindowPage`) could then be a pane window of that
    Dock, which takes that page and its own drag code away.
  - DECIDED 2026-12-30 (the user): "for projects - go with your idea and
    design you recommend".
    1. Title bar: "What if we use the mockup tab styles from this
       screenshot? [...] also top is "Slaned Sheets" and files is "Slanted
       Sheets Accent Edge". Note the tabs have some free space to the side
       and top, which means there's always some window draggable area. If we
       implement these, let's check the html and try to make them exact (or
       better). if there are any potential things to add to gogo or controls
       - think better theming, gradients (already exist but are they good?)
       etc, please mention. At some point I'll have themes from storvald in
       settings pane too. Colors but maybe also control styles and shapes".
    2. Which project shows: "we'll always have one file selected so that
       would be the project I assume. I guess in few cases we may have 2 e.g.
       if I just open them without putting cursor in. in that case both
       projects are "main" for sorting purposes etc."
    3. Width: "yes add something to hide tree. I'd like it visible, not sure
       where best to show it".
    4. Speed: "yes" (measured before and after).
  - BUILT (2026-12-30):
    1. The window's page is a `Dock` over the whole window (`Dock top` in
       `ui/shell_page.gogo`): Home and each project are its panes, and each
       project's page still holds a Dock of its own. The title bar lies over
       the strips: its free room moves the window, a press on a tab goes
       through it to the tab. No new syntax for that. `TabsWindowPage` is
       gone: a project's own window is a pane window as a file's is.
    2. The project in use is the one pressed last: Ctrl+P, Ctrl+W, Ctrl+Tab
       and Esc are its. Two projects that show with neither pressed yet: Ctrl+P
       sorts the files of both alike.
    3. A button in the upper left corner of each project's page hides its
       tree and shows it again (`src/project_page/tree_button.rs`), in the
       same place with the tree and without; lit while the tree shows. A
       start has the tree as it was left.
    4. Words for a page file: `can_drag=false` on a `Pane` (Home stays the
       first tab), `on:reselect=` on a `Dock` (a press on the picked tab).
       Calls: `move_pane_to_tabs_of`, `open_new_panes_beside`,
       `strip_of_pane`, `Host::has_keyboard`.
    5. Differs from what was proposed: a project can lie under another too,
       where the mark shows that place. Its tabs are then in no title bar,
       and the X of such a tab puts the project back behind Home's tabs.
    A project that had a window of its own in an older Storvald is in the
    first window after the update, once.
  - SPEED (2026-12-30, one Windows PC, a release build, a window of 1900 x
    1000, two projects of 1,600 files each with a file of 3,000 lines open;
    median of 400 frames, three rounds, both versions in turn). Without the
    GPU's part, which was not measured.

    | One frame | Before, one project shows | Now, one shows | Now, two show |
    |---|---|---|---|
    | nothing changes | 3.6 µs | 5.5 µs | 4.9 µs |
    | the wheel scrolls a file | 21 µs | 23 µs | 23 µs |
    | the list for the renderer | 2.6 µs, 445 commands | 3.0 µs, 450 | 5.2 µs, 855 |

    At 144 frames a second a frame has 6,900 µs.
  - Not run: a real mouse, a real keyboard and real windows; Linux and macOS
    but for GitHub's tests.

- P2 · <span style='color:orange'>PENDING</span> · **WN28: Tabs as slanted sheets.**
  The user, 2026-12-30, with a mockup of theirs: "What if we use the mockup
  tab styles from this screenshot? [...] top is "Slaned Sheets" and files is
  "Slanted Sheets Accent Edge" [...] try to make them exact (or better)".
  USER SEES: sheets with leaning sides that overlap, the picked one on top
  with a shadow and running into its page; a file's picked tab has a blue
  upper edge.
  - BUILT (2026-12-30): widget `TabSheet` (`ui/tab_sheet.gogo`) under the
    words of every tab, its two ends as pictures (`assets/tabs`). Sizes,
    colors, gradients and the ends' curve are the mockup's; compared with
    the mockup drawn in a browser, enlarged four times. The pages took the
    mockup's colors too (`ui/look.gogo`): there a page is lighter than its
    strip, and the picked tab ends in the page's color.
    gogo: of two tabs that overlap, the one nearer to the picked tab lies
    over the other (`tree::tabs_are_drawn_over_those_farther_from_the_picked_one`,
    seen red), and a `Gradient` draws the theme's colors
    (`a_ref_stop_without_a_position_is_drawn`, seen red).
  - Differs from the mockup: the line at a strip's foot ends with the last
    tab in a project's strips (WN29, 4); in the title bar it runs on.

- P3 · <span style='color:red'>TODO</span> · **WN29: What gogo lacks for shapes and themes.**
  The user, 2026-12-30: "if there are any potential things to add to gogo or
  controls - think better theming, gradients (already exist but are they
  good?) etc, please mention. At some point I'll have themes from storvald in
  settings pane too. Colors but maybe also control styles and shapes".
  A theme's colors, sizes and the style of a kind can change while a program
  runs (`theme <name> { }`, `Runtime::set_theme_variant`). Shapes cannot.
  PROPOSED (Claude), none built, each a word on any box, so a style, a `when`
  and a theme can hold it:
  1. `background=[#363943, #26282E]`: a gradient as a background. Today it is
     a node of its own, so a look with three states changes the stops of a
     box that lies under everything else.
  2. `slant=16`: the two sides lean, with the border, the background and the
     press along them. Today: two pictures and three boxes a tab.
  3. `shadow_color=`, `shadow_size=`, `shadow_y=`: a soft shadow. gogo has
     none; the tab's is eight strokes in a picture.
  4. `line_color=` on a `Tabs` and a Dock's `template Tabs`: the line along
     the strip's foot, which the picked tab lies over.
  5. A stop with a place (`$top@0`) keeps its color from the build: a theme
     does not change it. One without a place follows the theme.
  With 1 to 4, `TabSheet` and its four pictures become one style.

- P2 · <span style='color:orange'>PENDING</span> · **WN30: A tab says that it can be pressed, and is picked as the button goes down.**
  The user, 2026-12-30: "for tabs - mouse cursor change it to hand when over
  the clickable area. and select the tab on press, not on release".
  USER SEES: an arrow over a tab; the tab's page shows once the button is let
  go.
  - BUILT (2026-12-30): in gogo, for every `Tabs` and `Dock`: Storvald's
    files, chats and projects, and other apps (FanRust once it moves its pin).
    The hand shows over the whole tab, its close button too. A finger picks as
    it lifts, for it may scroll the strip. Going back to a project's first page
    by a click on its picked tab stays at the lift: a drag of that tab does not
    do it.
    Found with it: a tab in the back that is dragged out is picked by the
    press, and its group then showed the neighbor of that tab, not what the
    person looked at. The group now goes back to what it showed before the
    press.
    Checks, each seen red: `the_mouse_picks_a_tab_as_its_button_goes_down`,
    `the_mouse_shows_a_hand_over_a_tab`,
    `a_group_shows_again_what_it_showed_before_a_drag`. Not run: a real mouse.

- P2 · <span style='color:orange'>PENDING</span> · **WN31: A project's tab has an icon of its own.**
  The user, 2026-12-30: "for icons in top-level project tabs - Draw a small
  rectangle with the first letter of the project, give it some pleasant color
  from project name hash e.g. [S] Storvald [S] Scribefu [M] Makepad etc."
  USER SEES: the projects' tabs are words alone; Home has Storvald's mark.
  - BUILT (2026-12-30): `src/project_mark.rs`, 16 wide, white on one of 12
    colors, none of them the orange of what Claude says. The color comes from
    the name alone, large and small letters alike: the same at each start and
    on each PC. Two projects can share one; the user's three examples do not
    (green, rose, amber). A name that begins with a dot shows its first
    letter. Fainter on a tab that is not picked, as Home's mark is. A screen
    reader says the name alone: `accessibility_name=""` now keeps a Label
    unsaid, as it does an Image.
    Checks, each seen red: `an_opened_project_has_a_tab_and_each_tab_shows_its_page`,
    `a_label_that_says_nothing_new_is_left_out`; and `a_project_keeps_its_color`.
    Looked at in the picture `shell_project.png`.

- P2 · <span style='color:orange'>PENDING</span> · **WN32: A new chat or terminal takes a way through the tree.**
  The user, 2026-12-30, with a picture of the free room beside the last tab:
  "Add a Claude and Terminal button to each tab group except for top-levl
  project tabs, next to the last tab. If tabs are overflowing - on the right
  side of the wnidow, offsetting tabs. Shown only when current tab group is
  selected, similar to VS code. Clicking it adds a new AI chat or terminal
  tab respectively".
  USER SEES: "+ New session" and "+ New terminal" are in the tree alone.
  Check: a press on each button opens the pane in that button's group; the
  buttons show in one group alone, that in use; with more tabs than fit they
  stay in view and the tabs scroll beside them.
  DESIGN, confidence high.
  - PROPOSED (2026-12-30), waits for a go: a Dock's `template Tabs` may hold
    boxes (today it holds nothing, G7028). They stand in every strip after
    its last tab, and at the strip's right end when the tabs do not fit;
    then the tabs scroll in what is left. `when selected` in that block:
    while the strip's group is that in use. No new word. A press on such a
    box puts its group in use first, so code that opens a pane needs no
    group: a new pane opens there as today.
    The other way, with no change of gogo: Storvald lays the buttons over
    the strip from code, as it does with the tree's button. Every layout
    then works out their place, in each pane's window too, and no other
    gogo program gets them.
  - DECIDED 2026-12-30 (the user, asked whether to build it with boxes allowed
    in the bar's template: "Yes on 1 and 2"): as proposed. The template is
    named `template TabBar` (docs/todo-gogo-tools.md, GT104).
  - In Storvald: icons `claude.svg` and `terminal.svg`, both of the project
    whose page the group is in. A chat in which nothing was said yet moves
    into the group; no second one is made, as "+ New session" does it.
  - BUILT (2026-12-30): `src/project_page/new_tab_buttons.rs`, the buttons in
    `template TabBar` of `ui/project_page.gogo`. In every group of a project:
    the tree's too, and those of a window of its own. With two projects side
    by side, the one in use alone shows them. They have a plate at rest, as
    the tree's button has. A file that was only looked at keeps its tab as
    one of them opens a new one.
    24 wide each, with little room around them: the tree's own window is 300
    wide, and its tab was cut at its start beside wider ones (found by
    `a_projects_pane_window_has_storvalds_title_bar`).
    Checks, each seen red: `a_new_chat_and_a_new_terminal_open_in_the_group_of_their_button`,
    `a_chat_nobody_wrote_in_moves_to_the_buttons_group`,
    `only_the_project_in_use_shows_the_buttons`; and
    `a_window_of_panes_has_the_buttons`. Looked at in the picture
    `projects_side_by_side.png`.
  - DECIDED 2026-12-31 (the user, once they had the buttons after the last
    tab): "actually - move the claude and terminal buttons to be
    right-aligned, like VS code". At the right end of each strip, however
    many tabs there are.
    BUILT the same day: `gap fill` before the buttons in `template TabBar`
    (docs/todo-gogo-tools.md, GT108). The free room between the tabs and the
    buttons still drags all the tabs of the group, and moves the window where
    the strip is in a title bar.

- P2 · <span style='color:orange'>PENDING</span> - the user's eyes on it · **WN34: Colors and tab styles in Settings.**
  The user, 2026-12-31: "can we have some theme settings in settings? e.g. for
  colors - I kind of liked the previous darker background for text colors. and a
  "Project Tabs" and "File Tabs" option to switch tab style - just between the
  two styles that the current app has".
  - BUILT 2026-12-31: three lists in Settings, each shows at once in every
    window and is kept. "Background": "Dark gray" (as today) or "Darker"
    (`#17181C`, the color before the new tabs of 2026-12-30; the strips behind
    the tabs are darker with it). "Project tabs" and "File tabs": "Light edge"
    (the title bar's today) or "Blue edge" (the files' today); each keeps its
    size. How: `theme storvald_darker` in `ui/look.gogo`, with pictures of its
    own for a tab's two ends, and an arrangement for the edge.
    Checks: `the_background_and_the_tabs_are_picked_in_settings`, seen red;
    `the_looks_are_drawn` (a picture of each).

- P2 · <span style='color:red'>TODO</span> · **WN35: Where "Publish", a project's settings and the keys go.**
  The user, 2026-12-31: "also curious where to put things like "Publish" and/or
  project settings, if any. e.g. keymaps etc etc."
  Today: "Run" stands beside the project's name, and its command is the
  project's own file (`.storvald/run.txt`). Settings is Storvald's, one for all
  projects, and has the folder of the signing keys. Claude makes a release when
  asked in a chat; no button says that Storvald can.
  PROPOSED 2026-12-31 (Claude), nothing decided: each goes to the one it belongs
  to.
  - Publish is something a person does to a project, as Run is: a button beside
    "Run". It opens a tab, as "+ Create" does, since a release takes minutes and
    can fail: where to, what is still missing (an icon, a version, a key), one
    button, and then how far it is. It lists only what works.
  - A project's settings (its name, icon, version, what Run types) belong to the
    project and go with it to another PC. So they stay in the project's own
    files, and a tab "Project settings" writes those files, with no second copy
    in Storvald. It opens from a gear beside the project's name. To build once
    there are four or five of them: today a person sets one, Run's command.
  - Keys belong to the person, not to a project: a page "Keys" in Storvald's
    Settings, with a field to search, each command with its key, and a press to
    change it. The keys of a game somebody makes are the game's own, in its
    files.
  Order: Publish first, then Keys, then Project settings.

- P1 · <span style='color:orange'>PENDING</span> - the user's try · **WN36: A terminal's cursor goes a line down each time its tab is picked again.**
  The user, 2026-12-31, with three pictures: "bug in terminal to fix: repro -
  open terminal and a file, click on the file then back on terminal. expected;
  all OK; actual: terminal cursor moves a line down. pressing Enter adds empty
  line."
  - BUILT 2026-12-31: behind another tab a pane has no room, and the terminal
    told its shell so: 2 letters wide and 1 line high, then its full size once
    the tab was picked again. The shell folded its prompt for the first and
    left the cursor a line lower after the second. A terminal with no room now
    keeps the size it has.
    Check: `a_terminal_behind_another_tab_keeps_its_size`, seen red. Not tried:
    a real PowerShell.

- P2 · <span style='color:orange'>PENDING</span> - the user's try · **WN37: "Folder names in tabs" shows only after another project was picked.**
  The user, 2026-12-31: "folder names in tabs doesn't seem to take effect
  immediately - fix".
  - BUILT 2026-12-31: every open project shows it as the switch turns.
    Check: `folder_names_show_as_the_switch_turns`, seen red.

- P2 · <span style='color:orange'>PENDING</span> - the user's try · **WN38: Zoom: "Reset", and a level typed in.**
  The user, 2026-12-31, with a picture of the rows of "Zoom" in Settings: "for
  zoom levels, add a "reset" and clicking on the number allows typing any level".
  - BUILT 2026-12-31: a click on a percent opens a field in its place with the
    percent selected. Enter or a press elsewhere takes what was typed, whole
    percents, no further than the part goes (50 % to 300 % for text). "Reset"
    stands beside "+", greyed out at 100 %. "Wheel step" has both too: its
    percent was a reset before, as the others were.
    Checks: `settings_sets_each_level`, seen red;
    `settings_sets_how_far_a_notch_goes`.

- P3 · <span style='color:orange'>PENDING</span> - the user's try · **WN39: Tab styles called "Light" and "Accent".**
  The user, 2026-12-31: "File Tabs - don't call it "Blue edge" just call them
  "Light" and "Accent"."
  - BUILT 2026-12-31, for "Project tabs" too. A settings file with the names of
    before is read as it was.

- P2 · <span style='color:orange'>PENDING</span> - the user's eyes on it · **WN40: Accent colors to pick from.**
  The user, 2026-12-31: "Have a list of accent colors to select from in
  settings".
  What stands in the way: Storvald's files say `$accent = accent`, and gogo's
  own word `accent`, which its switches and progress bars take, is fixed when a
  page is built (G6004 refuses `accent = $accent`). A page shows one theme at a
  time, and "Background" takes that: 2 backgrounds and 8 accents would be 16
  `theme` blocks, and the switches would stay blue.
  PROPOSED (Claude), not built; two additions to gogo and TurboDot, both for any
  app:
  1. Code writes a color of the theme for the whole program:
     `host.nav.set_theme_color("accent", color)`. Every page shows it, those
     made later too, over what the file and its `theme` blocks say. So an app
     has a dark switch and an accent each by itself, and the color can come from
     a list, a color picker or the OS. The sibling of `set_theme_text`.
  2. `theme { accent = $brand }` builds: gogo's own word follows a `$value`, so
     its switches, progress bars and marks follow too.
  In Storvald then: "Accent color" in Settings, a row of round swatches (Blue,
  Purple, Pink, Red, Orange, Green, Teal, Gray), each shows at once. What a
  press and a picked row are tinted with is made from the accent.
  - The user, 2026-12-31: "wait - doesn't gogo already have `accent`?" It does,
    and turns the word into its color as a page is built. PROPOSED in place of
    the two additions (Claude): gogo keeps `accent` as a name in the page that
    runs, as it does with `$brand`, and code writes it:
    `host.nav.set_accent(color)`. No `.gogo` file changes. Each use of `accent`
    is then looked up as a `$value` is: to be measured. Waits for the user's yes.
  - DECIDED 2026-12-31 (the user): "yes, build the `host.nav.set_accent(color);`".
  - BUILT 2026-12-31. gogo: `Runtime::set_accent`; TurboDot: `Nav::set_accent`,
    `Program::set_accent`, `PageUi::set_accent` for one page, `accent()` on the
    first two, `FileOnlyPage::with_accent`. `None` is the file's color. Two uses
    keep the file's: `accent@0.5` in a gradient, and another color name made of a
    faded accent. Storvald: "Accent color" in Settings; `$pick` and `$accentHover`
    are made from the accent, and a terminal's selection takes it too. A preview
    shows the person's page in that page's own accent. The tour's lab picks its
    accent this way. Found on the way: `alpha($color, 0.3)` in a widget lost its
    alpha when the color given was `surface`, `panel`, `border`, `text` or
    `text_muted`; fixed.
    Measured (release build, 1000 boxes recolored in one frame): 0.69 ms in
    `accent`, as in `border`; 0.66 ms in a fixed color. The perf suite's counts
    are unchanged.
    <span style='color:orange'>LATER</span> GitHub's instruction count for a mouse
    that moves onto another row rose by 241, from 119,462 to 119,703 (0.2 %, the
    limit the job fails at): each color now asks whether it is the accent. For the
    next round of speed work.
  - The user, 2026-12-31, with a picture of the purple disc in its ring:
    "thanks! one issue - the circle is not centered in its frame - see purple in
    screenshot". <span style='color:lightgreen'>DONE</span>
    SHIPPED (2026-12-31): at 150 % the ring is 45 pixels wide and the disc was 30:
    5 pixels of room on one side, 4 on the other. The disc is now a circle as
    large as the ring with a clear edge, as the dot of gogo's own Radio is, so
    both lie on the same pixels at every scaling.
    Then fixed in gogo itself (docs/todo-gogo-tools.md GT109), and the disc is a
    plain one of 20 in the middle again.

- P3 · <span style='color:orange'>PENDING</span> - the user's eyes on it · **WN41: The projects' tabs 8 % larger.**
  The user, 2026-12-31: "I'd like the top tabs at default size 108% of current -
  they look better that way".
  - BUILT 2026-12-31: the strip in the title bar shows at 108 % of what its file
    writes while the zoom of tabs is 100 %, and the title bar is as high (47.5 in
    place of 44). The tabs of files are as they were.
    FOUND on the way and fixed: with zoomed tabs a strip was as much too wide,
    so with many projects open the last tab lay under "Auto-build" and the
    window's buttons, and with the tree hidden a file's first tab lay under the
    button that brings the tree back.
    Checks: `the_tabs_of_the_window_and_of_files_zoom_together`;
    `the_title_bars_free_room_moves_the_window` and
    `a_button_hides_the_tree_and_shows_it_again`, both seen red.

- P2 · <span style='color:orange'>PENDING</span> - the user's eyes on it · **WN33: A project's tab does not say that Claude works in it.**
  The user, 2026-12-31: "please make top-level projects show the claude
  progress circle if anything in their view has a working claude e.g. if p is
  project and s is session: p1 tab contains s1, s2 from p2; p2 tab contains
  s3, s4 from p1; p1 shows loading if eitehr of s1 or s2 are working. s3 or s4
  don't matter, they are in p2 tab".
  USER SEES: a chat's own tab has the circle (CL86, docs/todo-claude.md), and
  the project's tab over it has none.
  Check: the user's example, with each of the four at work in turn.
  - BUILT 2026-12-31: a ring in Claude's orange turns around the project's
    letter. The tab stays as wide, and the letter stays (a ring in its place,
    as on a chat's tab, hid it for as long as Claude works). It turns for each
    pane that lies in the project's page, guests, panes behind other tabs and
    those in windows of their own too: a chat whose status is `busy`, and a
    session in a terminal whose program writes by itself, with no key, mouse
    or new size in the 300 ms before, for a second and with no rest of more
    than 3. While Claude waits for an answer there is none (a chat's own tab
    has the hand then), nor for a session outside Storvald.
    Checks: `a_projects_tab_says_that_claude_works_in_its_panes`,
    `a_projects_tab_says_that_claude_works_in_a_terminal`,
    `writing_with_nobody_at_the_keyboard_is_work`; four breaks each seen red.
    Not tried: a real `claude` in a terminal.
  - Cost: the window draws on for as long as a ring turns, also where nothing
    else in view moves.
  - DECIDED 2026-12-31 (the user): "while the ring is visible, I don't want the
    app icon to be visible". The ring takes the letter's place, as large as the
    letter's plate: as on a chat's tab. The tab stays as wide.

- P2 · <span style='color:lightgreen'>DONE</span> · **WN25: Every Dock carries the lines of a pane window's title bar.**
  GitHub's perf job at `84d7b86` (2026-12-29) was red, against `bc1f301`:
  `dock_drop` 2,117,450 to 2,165,257 instructions (+2.26 %),
  `dock_drag_step` 555,048 to 562,802 (+1.40 %), `dock_bar_step`
  8,749,805 to 8,771,372 (+0.25 %). The build writes a fifth pool into
  each Dock, the box of a pane window with its bar
  (`compile::dock::PANE_WINDOW_LINES`): 9 nodes that every full look of
  the page walks, whether a pane ever leaves the Dock or not
  (`dock_drop` places 463 nodes where it placed 454).
  USER SEES: nothing. The drop of a pane takes under a millisecond.
  PROPOSED, not tried: write the pool only into a Dock whose line says
  `can_drag_pane_to_new_window=true`. Code that moves a pane of another
  Dock into a window (`Runtime::move_pane_to_window`) then gets `None`:
  a change of what that call does, for the user to decide.
  Check: `dock_drop` on `perf-data` at or under 2,117,450 for a Dock
  that does not say the word.
  SILENT-DROP, confidence high.
  - DECIDED 2026-12-29 (the user), asked whether to build this and the
    shared window buttons: "Both".
  - SHIPPED (2026-12-29): the build writes the pool of pane windows only
    into a Dock whose line says `can_drag_pane_to_new_window=` (and not
    `false`); `DockPlan::windows` is `NO_NODE` for every other one.
    `Runtime::move_pane_to_window` gives `None` there, a saved layout
    with a pane window puts that pane in the Dock, and a
    `template TitleBar` in such a Dock does not build (G7028). Checks:
    `dock::a_tab_dragged_out_of_its_dock_gets_a_pane_window` (seen red),
    and `dock_drop` places 454 nodes again
    (`perf/expected_counts.txt`). Owed: the read of `dock_drop` on
    `perf-data` after the push.
  - GITHUB (`c78ae3f`, 2026-12-29): perf job green. `dock_drop`
    2,117,862 instructions: 412 over the check's 2,117,450 (+0.02 %).
    The 9 nodes are gone; the 412 are code the compiler moved between
    functions (`dock::write` is a function of its own now) and 110 in
    `PlacedTree::build`. `dock_bar_step` 8,753,412 (+0.04 % over
    `bc1f301`). `dock_drag_step` 562,456 (+1.33 %) did not come back:
    another cause, WN26.

- P2 · <span style='color:orange'>LATER</span> · **WN26: The compiler builds the look compare longer since the pane window's title bar.**
  GitHub's counts at `c78ae3f` (2026-12-29), against `bc1f301`:
  `dock_drag_step` 555,048 to 562,456 instructions (+1.33 %),
  `dock_bar_step` 8,749,805 to 8,753,412 (+0.04 %). The rise is in the
  own code of `gogo_ui::layout::LookCopy::diff`: 82,126 to 89,468 in
  `dock_drag_step`, 81,868 to 89,176 in `dock_bar_step`
  (`storvald-perf functions-moved` on `functions/<scenario>.txt` of
  `perf-data`). What `diff` calls counts the same in both runs (the
  sorts, `Value::eq`, the slice compare): `diff` compares the same nodes
  and runs more instructions for each. The rise came with `84d7b86`,
  which did not change `diff`; it changed `content_free` in the same
  file, `layout.rs`. The perf job was red at `84d7b86` for WN25's nodes
  too, and green after: it compares each run with the run before.
  USER SEES: nothing. One step of a tab's drag runs 7,400 instructions
  more.
  PROPOSED, not tried: read what the compiler puts inline into `diff` in
  both builds, on Linux with Valgrind's counts by line; then keep the
  rare branches (`mark_differing`, the compare of the code's writes) out
  of the loop with `#[cold] #[inline(never)]`.
  Check: `LookCopy::diff` in `functions/dock_drag_step.txt` on
  `perf-data` at or under 82,126.
  SILENT-DROP, confidence medium: what the compiler changed inside
  `diff` is not read.

- P2 · <span style='color:orange'>LATER</span> · **WN24: The count `color_code` moves with every change of the program.**
  GitHub's perf job at `4280b4e` (2026-12-29) was red for two counts,
  against `1c167d7`. `color_code`: 91,779,759 to 92,136,520 instructions
  (+0.389 %), all of it in glibc's `__memcmp_avx2_movbe` (+356,761); no
  function of gogo's or Storvald's moved, and the change touched none of
  `gogo-edit`. The same count moved at `49923c8` (+0.28 %), `587e628`
  and `1c167d7`, which did not touch it either: the words `memcmp`
  compares lie at other addresses in each build, and it takes another
  way through its code for them. `leave_and_come_back`: 113,724 to
  114,068 (+0.302 %), all of it in the allocator's `free`
  (`_int_free_merge_chunk` +266): a page's `Runtime` had one field
  more.
  USER SEES: nothing. The perf job is red at a push that made nothing
  slower.
  PROPOSED, not tried: count `color_code` without `memcmp` (compare the
  words in gogo's own code), or give that count a wider line.
  Check: `color_code` stays the same at a push that does not touch
  `gogo-edit`.
  SILENT-DROP, confidence medium.
  - 2026-12-29: the field is in the `Dock` now (`Dock::outside_drop`),
    so a page's `Runtime` is as large as before, and what TurboDot keeps
    while the handler runs is one pointer wide
    (`Nav::panes_from_outside`). Whether `leave_and_come_back` is back:
    read at the next perf job.
  - Read 2026-12-30, the perf job at `3da63a3`, green: `leave_and_come_back`
    is 113,724 again. `color_code` moved once more, to 92,290,342
    (+0.36 % against `daaff44`), at a push that touched none of its code.

- P2 · <span style='color:orange'>LATER</span> · **WN20: A page's compile costs 0.2 % more since the word `pane_windows=`.**
  GitHub's perf job at `a66c7c1` (2026-12-29), against the run before
  (`4739fd3`): `compile_controls_page` 3,331,697 to 3,339,072
  instructions (+0.221 %, the job's line is 0.2 %). No other count moved
  past 0.15 %, no allocation moved, and a frame costs what it did
  (`still_frame` 2,506, `slide_frame` 3,061). The job is green again at
  `b2a6afe`, which it compares with `a66c7c1`.
  Cause, from `functions/compile_controls_page.txt` on the branch
  `perf-data`: `memcmp` +7,340 instructions, every other function within
  200. gogo's compiler finds a property word by comparing it with each
  row of `page::WORDS` in turn; a word that is no property is compared
  with every row, and `pane_windows` is one row more.
  PROPOSED, not tried: find a word in `WORDS` with one lookup (a table
  sorted by word, or a `match` on the word), so a new word costs a
  page's compile nothing.
  USER SEES: nothing. A page is compiled when the program is built, and
  in a debug build when its file is saved.
  Check: `compile_controls_page` on `perf-data` at or under 3,331,697.
  SILENT-DROP, confidence high.
  - The word is `can_drag_panes_out=` since 2026-12-29 (WN19.6.4): a
    longer word, the same one row.
  - The word is `can_drag_pane_to_new_window=` since later that day: longer
    again, the same one row.

- P2 · <span style='color:orange'>LATER</span> · **WN13: A frame of a program with one window costs 16 instructions more.**
  GitHub's perf job at `47b59bf` (2026-12-29), against the run before:
  `still_frame` 2,497 to 2,513 (+0.6 %), `slide_frame` 3,051 to 3,068
  (+0.6 %), `leave_and_come_back` 113,260 to 113,598 (+0.3 %). No other
  count moved, and no allocation.
  Cause, from `functions/still_frame.txt` on the branch `perf-data`:
  `Program::frame_pages` 147 to 158, which asks of each page whether it is
  in the window whose turn it is (`ProgramFacts::is_in_turn`), and
  `Program::frame_body` 302 to 307, the frame's two parts.
  PROPOSED, not tried: ask once a frame whether the program has a second
  window, and of each page only then.
  USER SEES: nothing.
  Check: `still_frame` on `perf-data` back at 2,497.
  SILENT-DROP, confidence high.
  - BUILT 2026-12-29: a frame asks once whether the program ever had a
    second window (`ProgramFacts::has_one_window`), and of each page only
    then. Not looked for: the 5 instructions of `Program::frame_body`.
    Remaining: read `still_frame` from GitHub's perf job.
  - COUNTED (GitHub's perf job at `877be0c`, 2026-12-29, the job green):
    `still_frame` 2,513 to 2,504, `slide_frame` 3,068 to 3,059,
    `leave_and_come_back` 113,598 to 113,471. Of the 16, 9 are back.
    The 7 left, from `functions/still_frame.txt`: `Program::frame_body`
    +5 and `Program::frame_pages` +2. Read 2026-12-29: each call into a
    page writes the page's id two times more than before, for what the
    page reads of its own window and asks of it (`DeviceRef::page`,
    `Platform::caller`), beside `Nav::caller`. LATER: one copy of the id
    in a page's `Host` would win about 5; it changes every part of `Host`
    that names its page. The user's call whether it is worth it.

- P2 · <span style='color:lightgreen'>DONE</span> · **WN15: The new kinds made nearly every count of the perf job rise.**
  GitHub's perf job at `d7278b9` (2026-12-29), red, against `877be0c`: 17
  counts rose by 0.2 to 1.2 % (`draw_list_of_list_page` 2,741,375 to
  2,773,837, `scroll_step` 3,407,469 to 3,441,021, `splitter_drag_step`
  +1.0 %, `first_frame_of_list_page` +0.6 %, `still_frame` 2,504 to 2,512);
  `color_code` fell by 1.1 %. The pushes after it (`1bb4e37`, `5426ce8`)
  moved none.
  Cause, from `functions/` on `perf-data`: `Page::kind_default` +5.8 % in
  every scenario that reads a kind's default (+32,460 of the +32,462 of
  `draw_list_of_list_page`). Claude had given `WindowButton` rows of its
  own in the theme's table of each kind's text defaults (`compile.rs`),
  and a read scans every row. In a still frame: `carry_out_asked` and
  `tell_arrival` were no longer inlined (+5) and `frame_body` +3.
  USER SEES: nothing; a page that draws many texts takes 1 % longer.
  Check: the counts of the next push on `perf-data`.
  SILENT-DROP, confidence high for the first cause.
  - BUILT 2026-12-29: `WindowButton` has no rows of its own. Its text takes
    the theme's looks through the Label's rows, as every kind with none
    does (`Resolved::kind_default_of`); check
    `title_bar::a_window_buttons_text_takes_the_themes_looks`, seen red.
    `carry_out_asked` and `tell_arrival` say `#[inline]`.
    Remaining: read the counts of the push from GitHub's perf job.
  - COUNTED (GitHub's perf job at `a9095d8`, 2026-12-29, the job green):
    `draw_list_of_list_page` 2,773,837 to 2,741,138, `scroll_step`
    3,441,021 to 3,404,578, `mouse_move` 120,268 to 119,248,
    `first_frame_of_controls_page` 4,195,079 to 4,174,787,
    `compile_controls_page` 3,212 allocations to 3,210: each at or under
    its count at `877be0c`. `still_frame` stayed at 2,512: with plain
    `#[inline]` the compiler kept `carry_out_asked` and `tell_arrival` out
    of line.
    The same push failed GitHub's test jobs on Windows and Linux: the
    test `built_test_pages_are_current`. Claude had not written TurboDot's
    checked-in test pages again after the rows left the theme's table,
    and had run `cargo test -p turbodot --lib`, which leaves that test
    out.
  - SHIPPED (`40d750b`, 2026-12-29): the test pages written again; both
    functions say `#[inline(always)]`. GitHub: every job green on Windows,
    Linux and macOS; `still_frame` 2,512 to 2,504, `slide_frame` 3,066 to
    3,059, as at `877be0c`. What is left of a still frame's cost is WN13's
    7 instructions.

- P2 · <span style='color:lightgreen'>DONE</span> · **WN17: A window's title bar is written in each page it shows.**
  The user, 2026-12-29, on WN10's outcome ("About has a title bar of its
  own"): "I thought the structure would be \"window created, with buttons,
  pages hosted inside and page makes sure it doesn't run into the buttons
  either by having whoever made the window write the page underneath or
  the page take care of it if it needs UI in the title bar\" thoughts?"
  Today: Storvald's first window has that structure. `ui/shell_page.gogo`
  writes the `TitleBar` with the tabs and the buttons, and under it
  `ChildPage content open_pages_inside=true`: a page opened from inside
  shows in that box, under the bar. The Settings window has not:
  `ui/settings_page.gogo` and `ui/about_page.gogo` each write a `TitleBar`
  of their own, and About covers all of Settings.
  USER SEES: the Settings window's bar changes with the page ("Settings",
  then "About"); each further page of that window would need its own copy
  of the bar and the close button.
  PROPOSED (Claude), from words that build today: one page for such a
  window, with the `TitleBar` (title, close button) and a
  `ChildPage … open_pages_inside=true` under it. `show_window` opens that
  page, and it opens Settings in its box; About opens in the same box, as
  `Nav::go` from a page in a box already does. Settings and About lose
  their bars.
  Open: whether TurboDot makes that page for a window itself
  (`WindowOptions`), which tabs torn out into a window will want.
  Check: the close button's place and the bar's text with About open.
  DESIGN, confidence medium.
  - DECIDED 2026-12-29 (the user): "yes, do it. then let's discuss the tab
    tearout. goals are like usual - perf/easy to use/read/write/manage/dev
    ergo/rust-y".
  - SHIPPED (2026-12-29): `ui/settings_window_page.gogo` with
    `SettingsWindowPage` (`src/settings_window_page.rs`): the `TitleBar`
    ("Settings", the close button) and `ChildPage content
    open_pages_inside=true`. `SettingsPage::show_in_window` opens it, and
    it opens Settings in its box when it is loaded. Settings and About
    write no bar. About's `Back` button and Esc go back to Settings; Esc
    on Settings closes the window.
    USER SEES: the Settings window's bar says "Settings" and keeps its
    close button in place while About shows under it.
    Checks: `shell::settings_opens_in_a_window_of_its_own` (the bar, its
    title and its button keep their rectangles with About open; About is
    under the bar; the bar moves the window and its button asks to close
    it), seen red with Settings opened the old way;
    `shell::where_one_window_shows_settings_closes_by_a_step_back`;
    `pages::the_pages_are_drawn_as_their_files_say` draws the window's
    page with Settings under it (GPU, ignored), picture looked at.
    Still open: whether TurboDot makes such a page for a window itself;
    it goes into the design of tabs torn out into a window.

## P3

- P3 · <span style='color:lightgreen'>DONE</span> · **WN11: A field in one window loses the keyboard to the other window's.**
  `page.rs`, `Host::focus`: a page that takes the keyboard has every other
  page let go of it, the pages of other windows too.
  USER SEES: a field of Storvald's window has no caret after a field of the
  Settings window was pressed; a press on it gives the caret back.
  Check: two windows, a field pressed in each: both keep their caret, and the
  keys go to the window in front.
  SILENT-DROP, confidence medium.
  - CORRECTED (2026-12-29): a press does not do it
    (`Program::take_focus_from_the_rest` asks only pages in each other).
    Code does: `Host::focus`, as a find bar that Ctrl+F opens.
    USER SEES: Ctrl+F in a project took the caret out of a field of the
    Settings window.
  - SHIPPED (2026-12-29): `Host::focus` has only the pages of its own
    window let go. Check:
    `program::windows_test::a_field_focused_in_one_window_keeps_the_other_windows`,
    seen red. Not checked: which window's caret blinks while the other has
    the keyboard.

## STALE-DOC

- DOC · <span style='color:lightgreen'>DONE</span> · **WN12: No recipe and no tour page for a second window.**
  `Nav::show_window` is said in its own comment and in CHANGELOG.md. The
  COOKBOOK has no recipe, and `examples/tour` opens no window.
  USER SEES: an author who wants a second window finds no page that shows
  how.
  Check: the recipe's example is compiled with the docs' other examples.
  STALE-DOC, confidence high.
  - SHIPPED (2026-12-29): COOKBOOK "How do I open a second window?", its
    Rust lines cut from the tour (`examples/tour/src/lib.rs`, module
    `windows`; pages `ui/windows_page.gogo`, `ui/palette_page.gogo`; the
    list's "Windows" button). Check:
    `tests::a_page_opens_a_second_window_and_hears_its_page`, seen red.
    Not run: the tour's real window with its palette open.

## Verified clean

- One window alone (2026-12-29): a program that never calls
  `Nav::show_window` keeps no list of windows and allocates nothing for one
  (`ProgramFacts::window_of_page` stays empty). Every test from before the
  work passes unchanged but those of Settings as a page of a tab.
- Where no second window can open (a phone, a PC whose GPU is refused, a
  program shown inside another): the page opens over the page that asked
  (`Program::set_shows_one_window`, test `a_host_with_one_window_shows_the_page_in_it`).
