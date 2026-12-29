# Windows — a program with more than one window, Storvald's Settings first (2026-12-28)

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
| WN2: What a window is: a place a back stack of pages shows | P1 | <span style='color:red'>TODO</span> DECIDED 2026-12-28 (the user), to build | DESIGN | a TurboDot program has one window |
| WN3: How code opens a window | P1 | <span style='color:red'>TODO</span> DECIDED 2026-12-28 (the user), to build | DESIGN | — |
| WN4: A title bar written in gogo, with no code | P1 | <span style='color:red'>TODO</span> DECIDED 2026-12-28 (the user), to build | DESIGN | each page that draws a title bar repeats three handlers and a const |
| WN5: What a second window costs | P1 | <span style='color:red'>TODO</span> PROPOSED, nothing timed | DESIGN | two windows that both move could draw at half the speed |
| WN6: macOS and Linux | P2 | <span style='color:red'>TODO</span> to read | DESIGN | the Settings window there may go behind Storvald's window |
| WN7: The order to build it in | P1 | <span style='color:red'>TODO</span> DECIDED 2026-12-28 (the user), to build | DESIGN | — |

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

- P1 · <span style='color:red'>TODO</span> · **WN2: What a window is: a place a back stack of pages shows.**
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

- P1 · <span style='color:red'>TODO</span> · **WN3: How code opens a window.**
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

- P1 · <span style='color:red'>TODO</span> · **WN4: A title bar written in gogo, with no code.**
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

- P1 · <span style='color:red'>TODO</span> · **WN5: What a second window costs.**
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

- P1 · <span style='color:red'>TODO</span> · **WN7: The order to build it in.**
  1. TurboDot: what belongs to a window, in a struct of its own. Nothing a
     person sees changes; today's tests prove it.
  2. `show_window`, owned by the window that opened it, its place kept.
  3. gogo's `TitleBar` and `WindowButton`; Storvald's shell moves to them.
  4. Settings in its window.
  DESIGN, confidence medium.
  - DECIDED 2026-12-28 (the user): "yes, all looks good. build it".

## P2

- P2 · <span style='color:red'>TODO</span> · **WN6: macOS and Linux.**
  On Windows a window can be owned by another: it stays over it and is
  minimized and closed with it. NOT read: what winit 0.30 gives for that on
  macOS, X11 and Wayland.
  USER SEES, where a system has no such thing: the Settings window can go
  behind Storvald's window.
  Check: read winit's docs, then try on each system.
  DESIGN, confidence low.
