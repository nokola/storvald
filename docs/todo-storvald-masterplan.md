# Storvald master plan — what the Storvald program is to become, and in what order (2026-12-14)

This file exists because the user asked for one place that holds the
whole plan for the Storvald program (`crates/storvald`, the `storvald`
command): "put all of the above in todo-storvald-masterplan.md" (point
15 of the list below). It serves the rule that a design point goes into
a tracker the turn it is said.

How it was produced: from the user's list of 2026-12-14, kept word for
word below, and from a read of what exists today: `crates/storvald`
(its two pages, its four `.gogo` files), [TODO-main.md](TODO-main.md)
(the user's earlier notes on what Storvald holds),
[todo-ai-dev.md](todo-ai-dev.md) (rows AD1 to AD35), the Surface card,
TurboDot's `Program::following_page_files`. Nothing was run for it.
Every design here is PROPOSED by Claude and not agreed, unless a line
says the user decided it.

Sources of truth it sums up: the three control designs
([todo-tabcontrol.md](todo-tabcontrol.md),
[todo-splitter.md](todo-splitter.md), [todo-tree.md](todo-tree.md)),
[todo-perf.md](todo-perf.md) for the start's times,
[todo-richtext.md](todo-richtext.md) for the text a preview shows.

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## The user's list, as written (2026-12-14)

> Meanwhile update Starvald/Turbodot/Gogo as follows
> 1. Buttons - I'd like them to have hover/press/default state so they look responsive when clicked
> 2. Storvald. I want it to look like a game, and cool staggered button animation (cookbook has one afaik). main page (aka "Home" tab) has these parts:
> 2.1: on the left, this menu
>
> <Icon>Storvald  // title
> [New Game]
> [New App]
> [System Skills]
> Music on/off toggle, similar to FanRust's toggles for "paint brush/paint effect" in effects page
> Background is a starfield travelling in 3d with stars coming towards the camera. Maybe pixel shader or something else that is new part of turbodot?  Design it with pros/cons with goals of ergonomics, ease of use, rust-y, performant.
>
> 2.2: on the right, "Recent projects" which lists everything opened with "Open Existing" button.
>
> New Game, New App both do the same - browse and create a folder. Open Existing opens a folder
>
> 3. When project is open, it shows as tab on top. "Home" tab is leftmost. We'll need a tab control in gogo. Design it with pros/cons with goals of ergonomics, ease of use, rust-y, performant. put it in todo-tabcontrol.md
>
> Show folder list of files - flat list for now, clicking on a file opens preview to the right for supported files (md, rs, other text. images render)
>
> 4. Design new Splitter control todo-splitter.md. Design it with pros/cons with goals of ergonomics, ease of use, rust-y, performant.
>
> 5. Design tree view conrtol ("Tree") todo-tree.md. Design it with pros/cons with goals of ergonomics, ease of use, rust-y, performant.
>
> 6. interface will kind of feel like VS code, but under each .md file in the list/tree we'll show
>
> 7. I'd like to have ability to edit a couple .gogo files and test hot reload storvald.exe to update it and play with design. explain how and which file is the starting one.
>
> 8. I want Storvald to be single.exe, but also to eventually update it's system skills, and maybe contribute the online later. Also it will need to save settings/skills in multiple levels:
> 	a) storvald - top level shared for all project aka "system skills"
> 	b) per project. each project will have a list of Rules/facts/invariants updated in 2 sections - by human and AI.
> 	c) per AI session. Each project will have one or more claude AI session. Each session will have associated "Key rules and facts" or something like that - editable by AI and by human, 2 sections.
>
> 9. check unclear things with me.
>
> 10. Ideally we'll have each project run live either in new window or embedded window. We already have gogo hot reload, but we'll also have Rust hot reload through new rust interpreter called Rinko, which I'm working on in another session.
>
> 11. I'd like to have WASM "Gogo by example" eventually, similar to svelte.dev's repl. Maybe it will have the cookbook and ability to test out each example.
>
> 12. Storvald's goal is instant start, everything instant, polish and pleasant. "wow" effect.
>
> 13. There will be "tools" for development e.g. map maker for 2d games and maybe others. Potentially extensible through wasm/wasi modules or something like that.
>
> 14. Storvald.exe will need signing at some point so windows will not reject it.
>
> 15. put all of the above in todo-storvald-masterplan.md
>
> 16. design is undetermined. ability to execute quickly would be important and ability for me to iterate quickly on gogo files and rust code by hand or with AI to test out storvald. This will also work for apps.

## What exists today

The Storvald program is one window with two pages:

- The skills page (`ui/skills_page.gogo`, `src/skills_page.rs`), the
  first page: the system skills the program carries, in a List on the
  left; the picked skill's Markdown in a Document on the right; an
  "About" Button.
- The about page (`ui/about_page.gogo`): what this version is. It
  slides in (`ui/sliding_page.gogo`).
- `ui/look.gogo`: the font, the seven colors, and one Button style
  (`QuietButton`, with a hovered and a held background).

A debug build run from the repository follows the `.gogo` files in
`crates/storvald/ui/` (TurboDot's `hot-reload` feature,
`Program::following_page_files`). The program has no project, no tab,
no folder dialog, no sound, no setting it saves.

## Words

- **Home**: the first tab, the page with the menu and the recent
  projects. It cannot be closed.
- **Project**: a folder the user opened or made with Storvald.
- **Project tab**: the tab of one open project.
- **System skills**: the skills every project shares; today the four
  the program carries (`crates/storvald/system/skills/`).
- **Session**: one Claude session of a project.

## Overview

| id | scope | status |
|---|---|---|
| MP1 | Buttons show a default, a hovered and a pressed look | <span style='color:orange'>PENDING</span> - the user's eyes on Storvald's Buttons and tools (plates 2026-12-16); Storvald's own Buttons built 2026-12-14 (Claude); gogo's own Button stays as it is (Q1 DECIDED 2026-12-17, the user) |
| MP2 | Home: a game's look, a menu at the left whose buttons come in one after another, recent projects at the right | <span style='color:orange'>PENDING</span> - the three folder buttons do nothing but say so (MP5), the list has no row (MP6), the icon is a stand-in (Q11); the page built 2026-12-14 (Claude) |
| MP3 | Home's backdrop: stars flying at the camera | <span style='color:orange'>PENDING</span> - a shader node as its own design, and stars that stop when the window is not in front; way A (`Surface draw=commands`) built 2026-12-14 (Claude) |
| MP4 | A music switch, and sound in TurboDot | <span style='color:orange'>PENDING</span> - the user's ears on the real music; sounds that play once (a click) are not built; no sound on Android. Music built 2026-12-14: TurboDot's `host.sound` and its cargo feature `sound`, Storvald's switch plays and stops it |
| MP5 | "New Game", "New App" make a folder; "Open Existing" opens one | <span style='color:orange'>PENDING</span> - the user's eyes on the real dialog; a new project's folder gets its template since 2026-12-23 ([todo-ai-dev.md](todo-ai-dev.md) AD13). A project opened gets its tab since 2026-12-15 (MP7). Built 2026-12-14: TurboDot's `host.platform.pick_folder` and `pick_file`, its cargo feature `dialogs`, Home's three buttons |
| MP6 | Recent projects are kept between runs | <span style='color:orange'>PENDING</span> - a row cannot be taken off the list, and a folder that is gone is not dimmed (it says so when pressed). Built 2026-12-14: `settings.json`, read before the first frame |
| MP7 | An open project is a tab at the top; Home is the leftmost tab | <span style='color:orange'>PENDING</span> - the user's eyes on the real window; Q10 answered the small way by Claude (one tab a project, tabs do not come back at the next start), for the user to confirm. Built 2026-12-15, Storvald `ba70d1b` ([todo-tabcontrol.md](todo-tabcontrol.md) TB13 to TB17): gogo's `Tabs` kind, a box that keeps a page a tab, Storvald's window page. Was TODO, design there |
| MP8 | A project tab lists the folder's files; a click previews one at the right | <span style='color:orange'>PENDING</span> - the user's eyes on the real window. First step built 2026-12-16 |
| MP9 | A bar between the list and the preview that the mouse drags | <span style='color:orange'>PENDING</span> - the user's eyes on it in the window; built 2026-12-15, [todo-splitter.md](todo-splitter.md) |
| MP10 | A tree of folders and files, with rows under each `.md` file | <span style='color:orange'>PENDING</span> - the user's eyes on the real window. The tracker control is built 2026-12-15, as the `.md` file's own row (todo-tree.md TR25). Built 2026-12-15: a project's page shows its folders and files as a tree, a `.md` file a row like any file (the user: "md files appear as--is for now"). Was TODO, design in [todo-tree.md](todo-tree.md) |
| MP11 | The user edits Storvald's `.gogo` files and sees the running window change | <span style='color:red'>TODO</span> works today for looks and places; a node added or removed needs a new build |
| MP12 | One file to run; system skills that update; skills shared online | <span style='color:red'>TODO</span> one file is so today; the rest not designed |
| MP13 | Rules and facts kept at three levels, each with a part by the person and a part by the AI | <span style='color:orange'>PENDING</span> - "promote" (CL15) and a lock on the person's files (CL17); the three levels work since 2026-12-18 (`rules/human`, `rules/ai`, `memory/…` of `~/.claude` and of the project, `notes-human.md` and `notes-ai.md` of a session), the row said so on 2026-12-22 |
| MP14 | A project runs live, in a window of its own or inside Storvald; Rust reloads through Rinko | <span style='color:orange'>LATER</span> waits for Rinko (the user's other session) |
| MP15 | "Gogo by example" in a browser | <span style='color:orange'>LATER</span> |
| MP16 | Instant start, everything instant, polish | <span style='color:red'>TODO</span> a standing goal: each point above is measured against it |
| MP17 | Tools (a map maker for 2D games), maybe as wasm modules | <span style='color:orange'>LATER</span> |
| MP18 | `storvald.exe` is signed | <span style='color:orange'>LATER</span> the user's (a certificate is bought in a person's or a company's name) |
| MP19 | A short loop for trying a design, by hand or by an AI | <span style='color:red'>TODO</span> |
| MP20 | Idea: Storvald improves itself from feedback given inside it; a tool for capturing, building and expressing intent | <span style='color:orange'>LATER</span> an idea of the user's (2026-12-15), not designed |
| MP21 | Storvald opens as it was left: window, tabs, each tab's tree | <span style='color:orange'>PENDING</span> - the user's eyes on the real window. Built 2026-12-15 |
| MP22 | A folder's row says how much of the todo files in it is done | <span style='color:orange'>PENDING</span> - the user's eyes on the real window. Built 2026-12-15 |
| MP23 | Scroll bars as in VS Code: thicker, see-through, they come and go, and take no room | <span style='color:orange'>PENDING</span> - the user's eyes on the real window. Built 2026-12-15 |
| MP24 | Panes the user docks by dragging, with tabs, kept between runs | <span style='color:orange'>PENDING</span> - the user's eyes on it in the window; built 2026-12-15, [todo-dock.md](todo-dock.md) |
| MP26 | A Toolbar control in gogo | <span style='color:orange'>PENDING</span> - the user's review; built 2026-12-16 (Claude's design); asked 2026-12-16 ("add new Toolbar control in gogo - we'll likely need it for things"); the preview's tools are its first use. Tools that do not fit: DECIDED 2026-12-17 (the user), a "more" button or wrapped lines, written on every Toolbar; BUILT 2026-12-17 (Storvald `dbc784b`); the "…" button's look: DECIDED 2026-12-17 (the user: "b"), a `template More` line, written with every `overflow=more`; BUILT 2026-12-17, PENDING - the user's eyes on it |
| MP28 | Storvald draws its own title bar: the tabs and the window's buttons in one row | <span style='color:orange'>PENDING</span> - the user's eyes and mouse on the real window. Built 2026-12-20, Windows only; macOS and Linux keep the system's bar |
| MP25 | A `.gogo` file's page shows beside its text | <span style='color:red'>TODO</span> first step BUILT 2026-12-16 (Claude's choices, for the user's review; PENDING - the user's eyes, then GT2 to GT10); decided 2026-12-15, right after MP8's first step; its tools are in [todo-gogo-tools.md](todo-gogo-tools.md) |
| MP29 | A program Storvald needs and can't find: it says so where it's needed, with a way to get it | <span style='color:lightgreen'>DONE</span> 2026-12-20: a line in place with "Get" and "Check again" |
| MP30 | A page opened from under the title bar stays under it: Settings hides the tabs and the window's buttons today | <span style='color:lightgreen'>DONE</span> 2026-12-20, way A: `open_pages_inside=true` on a `ChildPage` box; an `on:reselect=` for Tabs PROPOSED (MP31) |
| MP31 | A `Tabs` says when the picked tab is pressed again (`on:reselect=`) | <span style='color:lightgreen'>DONE</span> 2026-12-20 |
| MP32 | Ctrl + wheel zooms what is under the mouse: text, the project tree, tabs, previews, terminals, chats, each kind at its own level | <span style='color:lightgreen'>DONE</span> 2026-12-22: [todo-zoom.md](todo-zoom.md) |
| MP33 | The scroll bar of a strip of tabs lies at its top | <span style='color:lightgreen'>DONE</span> 2026-12-22: `scrollbar_side=` |
| MP34 | A screen reader reads Storvald, and every program made with gogo | <span style='color:orange'>PENDING</span> - a person with VoiceOver on a Mac; Narrator "tried sounds good" (the user, 2026-12-22). Built 2026-12-22 for Windows and macOS; asked 2026-12-22 (the user: "build accessibility with accessKit https://github.com/AccessKit/accesskit in gogo"): [todo-accessibility.md](todo-accessibility.md) |

## The points

- <span style='color:red'>TODO</span> **MP1: Buttons show a default, a hovered and a pressed look.**
  The user: "Buttons - I'd like them to have hover/press/default state
  so they look responsive when clicked". Today a gogo Button draws its
  text and the `background=` its line or style writes; a look for the
  mouse over it (`when hovered`) and for a press (`when held`) is the
  style's to write. Storvald's one style (`QuietButton`) writes both.
  A Check, a Radio and a Toggle have a look gogo draws; a Button has
  none.
  PROPOSED for Storvald (built with MP2): each Button style of
  Storvald writes the three looks, with a short `transition`.
  Open (Q1): should a gogo Button with no look of its own get one from
  gogo (a plate, lighter under the mouse, darker when pressed)? It
  would change every app's Buttons that write no `background=`:
  FanRust has many, each an icon on a clear plate.
  - SHIPPED (2026-12-14, Claude), Storvald's own: `QuietButton` and the
    new `MenuButton` (`ui/look.gogo`) each write a hovered and a held
    look and a `transition` of 0.08 s between them. Check:
    `a_menu_button_looks_hovered_under_the_mouse_and_pressed_under_a_press`
    (`crates/storvald/tests/home.rs`).
  - 2026-12-16 (the user, after "Copy" beside a file's path read as plain
    text): "make it look like a button, not plain text. In general UI -
    everything that's clickable, should look clickable - buttons, links
    etc."
    SHIPPED 2026-12-16 (Claude): `ToolPick`, the style of the preview's
    toolbar tools, rests on a plate (`$rule`) and has a held look; "Copy"
    wears `QuietButton`. Audit of Storvald's pages: Home's menu
    (`MenuButton`), Back and About (`QuietButton`) had plates; Markdown
    links are the accent, underlined; list rows and the tree's rows
    light up under the mouse; a tab's "x" stays a sign. Q1 bears on it:
    a gogo Button with no look of its own still draws none.
    - DECIDED 2026-12-17 (the user): Q1 - gogo's Button stays as it is.

- <span style='color:red'>TODO</span> **MP2: Home looks like a game: a menu at the left, recent projects at the right.**
  The user's parts: at the left an icon and the title "Storvald", the
  buttons "New Game", "New App", "System Skills", and a music switch;
  at the right "Recent projects", which "lists everything opened with
  'Open Existing' button".
  PROPOSED: a new first page, `ui/home_page.gogo`. The menu's buttons
  come in one after another with the cookbook's recipe ("How do I
  stagger buttons into a menu?": `each .MenuButton stagger_by=0.1`).
  "System Skills" opens today's skills page. "Open Existing" is a
  fourth button: the list names it and the menu does not show it (Q2:
  in the menu, or over the recent projects?).
  - What comes first, and waits for nothing: the page, its looks, its
    animation, the switch, an empty list at the right, "System
    Skills". The three folder buttons wait for MP5.
  - SHIPPED (2026-12-14, Claude): `ui/home_page.gogo` and
    `src/home_page.rs`, the program's first page. "Open Existing" is
    the third of four menu buttons (DECIDED by Claude, for the user's
    review: Q2). "System Skills" opens the skills page, which slides
    in and has a Back button. The three folder buttons write one line
    under the menu: "Storvald cannot make or open a project's folder
    yet. That is its next step." The icon is two circles, a stand-in
    (Q11). Checks (`tests/home.rs`): the page opens with its menu;
    the buttons come in one after the other; "System Skills" and
    Back; the folder buttons' line; a picture test on a GPU
    (`target/pictures/home_page.png`).
  - FOUND while building: a staggered anim's last button ends at an
    opacity of 0.9999999, not 1 (read through `look().get`). Nothing a
    user sees; not looked into.
  - ASKED 2026-12-14 (the user): "I want extra touch/hover space
    around each button e.g. new game new app etc, so that they end up
    exactly next to each other in the menu, this will make them feel
    responsive as I move the mouse quickly over". Each menu
    button takes the mouse over half the gap above it and half the
    gap below it, so the mouse is always over one of them between the
    first's top and the last's bottom; the plates stay where they are.
    - SHIPPED (2026-12-14, Claude): a menu Button's box is 66 tall
      (`MenuButton` in `ui/look.gogo`) and shows a plate 52 tall in
      its middle (`widget MenuButtonLook for=Button` in
      `ui/home_page.gogo`); the four lie against each other in a
      `Column` of their own. Nothing a reader sees at rest moved:
      plates, words, title, switch and note are where they were. What
      changes: the 14 between two plates lights the nearer button,
      and a press there presses it; 7 above the first plate and 7
      under the last do too. Checks (`tests/home.rs`):
      `the_mouse_is_over_a_menu_button_all_the_way_down_the_menu`
      (red with the old 14 between the boxes),
      `a_menu_button_looks_hovered_under_the_mouse_and_pressed_under_a_press`
      (now also red without the blend).
    - ASKED 2026-12-14 (the user): "I think the hover is not instant
      but tweened in. I want it instant." It was: the look blended
      over 0.08 s (`transition duration=0.08`). Built the same day: a
      menu button's look has no `transition`; the frame after the
      mouse comes over it, leaves it or presses it shows the whole
      look. Check: `a_menu_button_looks_hovered_under_the_mouse_and_pressed_under_a_press`
      reads the look one frame after each (red with the `transition`
      back). Not changed, not asked: the recent projects' rows and the
      small buttons (`RecentRow`, `QuietButton`) still blend over
      0.08 s.
    - ASKED 2026-12-14 (the user): "I want all hovers to be instant,
      helps with perceived performance. revert the button change for
      extra reach, curious how it would feel now with instant hover".
      (1) No look of Storvald blends under the mouse or a
      press: `RecentRow` and `QuietButton` lose their `transition`
      too (the music switch's plate still slides: that is a move, not
      a hover); (2) the menu's buttons are four plain Buttons 52 tall
      and 14 apart again, with no room between them that takes the
      mouse, and the check for that room is taken out. The room can
      come back by this entry's SHIPPED line above, or by a word of
      gogo's own (SV165, proposed, not agreed).
      - SHIPPED (2026-12-14, Claude): both. `ui/look.gogo` and
        `ui/home_page.gogo` hold no `transition` beside a `when
        hovered` or a `when held`; `MenuButton` is the style it was,
        without its `transition`, and `MenuButtonLook` is gone.
        Checks (`tests/home.rs`):
        `a_menu_button_looks_hovered_under_the_mouse_and_pressed_under_a_press`
        and `no_look_blends_under_the_mouse_or_a_press` (a recent
        project's row, the skills page's "About"): each look is read
        one frame after the mouse came, pressed and left. Red with a
        `transition` back in `MenuButton`, `RecentRow` or
        `QuietButton`, each tried.
        `the_mouse_is_over_a_menu_button_all_the_way_down_the_menu`
        is taken out with the room it checked.
      - The user 2026-12-14, of the word proposed in SV165: "I like
        the reach idea, not sure of the word". The idea is liked; its
        word is open.
    - DECIDED 2026-12-14 (the user): "go with touch_margin, build
      it". gogo got the word `touch_margin=` (FanRust's
      `docs/todo-storvald.md`, SV165), and Storvald's menu takes it:
      `MenuButton` writes `touch_margin=7`, half the 14 between two
      buttons. The buttons are the four plain Buttons they were,
      where they were; the mouse is over one of them from 7 above the
      first to 7 under the last, and a press between two presses the
      nearer. The 7 is on every side, so a button also lights 7 left
      and 7 right of its plate (this takes the place of the line
      below, "no room at a button's left and right"). Check
      (`tests/home.rs`):
      `the_mouse_is_over_a_menu_button_all_the_way_down_the_menu`,
      red with the word taken out of `MenuButton`.
    - DECIDED by Claude 2026-12-14, for the user's review: no room
      at a button's left and right. The mouse that crosses the menu
      moves up and down; room at the sides would light a button from
      the window's edge and from the stars right of it.
    - FOUND while building: gogo has no word for "this box takes the
      mouse past what it draws"; the look had to move into a child and
      the gaps around the buttons changed. PROPOSED, not agreed, in
      FanRust's `docs/todo-storvald.md` (SV165). The recent projects'
      rows have the same room between them, 2 high (`List recentList
      spacing=2`); not changed, it was not asked.

- <span style='color:red'>TODO</span> **MP3: Home's backdrop is a field of stars flying at the camera.**
  The user: "Maybe pixel shader or something else that is new part of
  turbodot? Design it with pros/cons with goals of ergonomics, ease of
  use, rust-y, performant."
  gogo has the box for it today: a `Surface`, which the page's code
  draws. Three ways, measured against the four goals:

  | Way | What the writer writes | For | Against |
  |---|---|---|---|
  | A. `Surface stars draw=commands`: the page's code keeps a few hundred stars (x, y, depth), moves them each frame and writes one circle a star | one line in the file; about 40 lines of Rust in the page (`draw_surface`) | exists today; drawn by the CPU's first frame too, so it is there at the window's first picture; no shader to compile at a start; easy to read and change | a frame's work grows with the stars (some hundreds are cheap, tens of thousands are not); round dots only, no glow or streak without more commands |
  | B. `Surface stars draw=gpu`: the page's code owns a wgpu pipeline and a shader | one line in the file; a shader file and about 150 lines of wgpu code | exists today; any number of stars, glow, streaks, color, all in one draw call | wgpu code in the app, the least Rust-like to read; nothing shows until the GPU is up (the CPU's first frames show no stars); one more shader compiled at each start on Direct3D 12 ([todo-perf.md](todo-perf.md) PF6), which works against "instant" |
  | C. NEW in gogo: a node that runs a pixel shader the file names, such as `Shader stars source="res://shaders/stars.wgsl", time=true` | one line in the file and a shader file; no Rust | the least to write; every app gets backdrops and effects; a hot reload of the shader file is possible | new: a kind, a shader's inputs (time, size, the mouse, values of the page), errors of a shader shown as gogo's own; the same late first picture and start cost as B; a shader language in a UI file's world is a second language to learn |

  PROPOSED: A now, for Home. It is there at the first picture and
  costs a start nothing. C is the right long-term piece for games and
  for "wow", as its own design point after the controls (it needs its
  own file of pros and cons: which inputs, which language, how errors
  read). B stays what it is: the door for an app's own 3D.
  A page with stars asks for a frame all the time while it shows.
  PROPOSED: the stars stop when the window is not the one in front,
  and Home under a project tab draws none.
  Check for A: a test draws Home twice, a second apart, and the stars
  moved; a still frame of a project tab asks for no frame.
  - SHIPPED (2026-12-14, Claude), way A: 520 stars, each a dot the
    page's code writes (`HomePage::draw_surface`), the same at every
    start. They fly while Home is drawn and stand still under the
    skills page, which then asks for no frame (TurboDot runs no
    `frame` of a covered page). A frame of Home
    allocates nothing (`tests/allocations_home.rs`). Checks:
    `the_stars_fly_in_view_and_stand_still_under_another_page`, the
    picture test. Not built: stopping when the window is not in
    front. Not measured: what the stars add to the time of the first
    frame.

- <span style='color:red'>TODO</span> **MP4: A music switch, and sound in TurboDot.**
  The user: "Music on/off toggle, similar to FanRust's toggles for
  'paint brush/paint effect' in effects page". That FanRust control is
  a widget of FanRust's (`horizontal_switch.gogo`): two captions side
  by side and an accent plate that slides under the picked one.
  PROPOSED: a Storvald widget of the same shape, two sides ("on",
  "off"), on gogo's `behavior toggle`. Its side is saved (MP6's file).
  TurboDot plays no sound today. Open (Q3): which music, and from
  where (a file the program carries makes the one file bigger); and
  which crate plays it (a new dependency of TurboDot, behind a cargo
  feature as `ads` is).
  Until then the switch keeps its side and plays nothing.
  - SHIPPED (2026-12-14, Claude): `widget SideSwitch`
    (`ui/side_switch.gogo`), with no code of its own: a tap flips it,
    a drag settles on the nearer side, Enter and Space flip it. While
    it is on, Home says "Storvald has no music yet. The switch keeps
    its side."
  - DECIDED 2026-12-14 (the user): the music is
    `assets/music/Storvald - System Active GOOD.mp3`; "yes, sound
    crate ok - again as enabled feature flag. something good for
    games and apps and wasm ideally".
  - DECIDED by Claude 2026-12-14, for the user's review: the crate is
    `kira` 0.12.6. Weighed against the user's three wishes:

    | Crate | Games | Apps | wasm | Other |
    |---|---|---|---|---|
    | `kira` 0.12 | made for games: fades of any length, sounds started on a beat (clocks), mixer tracks with effects (a music track and an effects track, each with its volume), sound placed in a room | plays a file from memory a piece at a time, so a long file starts at once | runs, with limits its README states: no file read a piece at a time (a whole file is decoded first) | mp3, ogg Vorbis, wav, flac through `symphonia`; one maker; Android through `cpal`, not tried here |
    | `rodio` 0.23 | plays, fades and places sounds; no clocks, no mixer tracks | the simplest to call | runs (through `cpal`), a file decoded as it plays | the most used; fewer parts to grow into |
    | `firewheel` 0.15 | a graph of sound nodes, the engine Bevy is moving to | more to set up for one music file | its own Web Audio backend | young: its calls still change from version to version |
    | `cpal` alone | a mixer written here | the same | runs | the most work: decoding, mixing and fading are all ours |

    `kira`, because music, fades and a mixer are what a game asks
    first, and an app uses the same calls. Its weak point is wasm: a
    long music file there is decoded whole before it plays. That is
    met when the browser build is (MP15).
  - SHIPPED (2026-12-14, Claude), TurboDot: a page plays music with
    `host.sound.play_music(MUSIC)` and stops it with
    `host.sound.stop_music()`; music is a `static` with the file's
    bytes (`Music::new("Menu", include_bytes!(..))`, with
    `.with_volume(0.5)`). It plays again and again, fades in and out
    over half a second, and plays on a thread of its own, opened at
    the first ask: no start and no frame waits for the sound output.
    The cargo feature `sound`, on by default; without it, and on
    Android, the same code plays nothing. A test reads what plays
    with no sound output (`Program::music`, `Program::take_sound_ask`,
    `Music::check_playable`). Cookbook: "How do I play music?".
    Checks: `crates/turbodot/src/sound.rs` and `sound_player.rs`
    (one plays a second of silence on a real sound output and reads
    that it moves on: passed on the PC it was built on, ignored where
    there is none); the tour's `a_switch_plays_the_music_and_stops_it`.
  - SHIPPED (2026-12-14, Claude), Storvald: the music plays from the
    start while the switch is on, on every page, at half the file's
    amplitude; the switch stops and starts it and keeps its side
    (MP6). A first start has it ON (DECIDED by Claude, for the user's
    review: a program that looks like a game plays its music; the
    other way is one word in `Settings::default`). The file is copied
    to `crates/storvald/assets/music/`, as the fonts are: a crates.io
    package holds the crate's folder alone. Its license is not
    written down: the user's, before the crate is published. Checks
    (`tests/home.rs`):
    `the_music_switch_stops_and_starts_the_music_and_keeps_its_side`,
    `storvalds_music_is_a_file_turbodot_plays`.
    - DECIDED 2026-12-14 (user, "Music off by default."): a first
      start has the switch OFF and plays nothing; the music starts
      when the user turns the switch on, and a switch left on plays
      at the next start. Built the same day: `Settings::default`, and
      a `settings.json` with no music line reads as off too.
    - ANSWERED 2026-12-14 (user, "Mp3 - I own it"): the music is the
      user's own, so Storvald may hold it and play it. Written into
      `crates/storvald/assets/README.md`. Still open, before the crate
      is published: what OTHERS may do with the file. The crate's
      license line, `(MIT OR Apache-2.0) AND OFL-1.1`, names the
      code's licenses and the fonts' only; with nothing said, a
      reader takes the music as MIT or Apache too, free to put in a
      game of their own.
    - NOTED 2026-12-14 (user, "music - ok to put in their own game,
      with attribution to "Storvald" somehow"): what the user means
      to allow, once a license is written: others put the music in a
      game of their own and say it is Storvald's. This line grants
      nothing; it records the intent.
    - DECIDED 2026-12-14 (user, "don't put license yet for public for
      mp3"): no license is written for the music yet. The repository
      says only that the music is the user's own
      (`crates/storvald/assets/README.md`). Open until the user says:
      which license, and where it is written (it must be settled
      before the crate is published, since the crate's license line
      does not name the music).
  - FOUND while building: kira's `wav` feature reads the file's
    wrapping only; the samples inside need its `pcm` feature too. The
    check with a wav of silence went red until it was on.
  - On Linux, a build with `sound` needs ALSA's headers
    (`libasound2-dev`): the two GitHub jobs that build on Ubuntu
    install it (`.github/workflows/test.yml`).
  - Not built: sounds that play once (a button's click, a game's
    jump), volumes the user sets, music that goes quiet when the
    window is not in front, sound on Android. Not heard by anyone
    yet: the user's ears.

- <span style='color:red'>TODO</span> **MP5: "New Game" and "New App" make a folder; "Open Existing" opens one.**
  The user: "New Game, New App both do the same - browse and create a
  folder. Open Existing opens a folder".
  TurboDot asks the device for a picture (a `PlatformAsk`, answered
  in `Page::image_picked`) and has no call for a folder.
  PROPOSED: the same shape for a folder: a call that asks, an answer
  that comes to the page later (`folder_picked`), so the window never
  waits on a dialog. On Windows the system's own folder dialog. Open
  (Q4): through the `rfd` crate (one dependency, Windows, macOS and
  Linux at once) or through Windows' own calls written here (no
  dependency, Windows first).
  What a new project's folder gets (a template: `Cargo.toml`, a first
  page, the agent's instructions) is [todo-ai-dev.md](todo-ai-dev.md)
  AD13, not designed. Until it is, "New Game" and "New App" make an
  empty folder and open it (Q5: is an empty folder right for now?).
  - DECIDED 2026-12-14 (the user): "something that works
    cross-platform. turbodot will have ability to browse folder/file
    on any platform. new crate OK. enabled by default for now."
  - SHIPPED (2026-12-14, Claude), TurboDot: a page asks with
    `host.platform.pick_folder("title")` or
    `host.platform.pick_file("title", &["md", "txt"])` and hears the
    answer in `Page::folder_picked` or `Page::file_picked`, in a
    later frame. On Windows, macOS and Linux the OS's own dialog
    opens over the program's window (the `rfd` crate 0.18, cargo
    feature `dialogs`, on by default), on a thread of its own: the
    window goes on drawing, and the dialog's end wakes a sleeping
    loop. Without the feature, and on Android, the page hears "none"
    at once. A test answers the ask itself (`Program::folder_picked`).
    Cookbook: "How does a page ask for a folder or a file?". Checks:
    `crates/turbodot/src/device_asks.rs` (three), the tour's
    `a_page_gets_the_folder_it_asked_the_device_for`.
  - SHIPPED (2026-12-14, Claude), Storvald: "New Game", "New App" and
    "Open Existing" each open the folder dialog, with a title of its
    own. The folder picked is opened: it goes to the top of the
    recent projects (MP6), and a line under the menu says so and
    that Storvald cannot show a project yet. Checks
    (`tests/home.rs`): `each_folder_button_asks_the_device_for_a_folder`,
    `a_picked_folder_is_first_among_the_recent_projects_at_this_start_and_the_next`.
  - DECIDED by Claude 2026-12-14, for the user's review:
    1. "New Game" and "New App" open the same folder dialog as "Open
       Existing": the OS's dialog has a button that makes a new
       folder. A page of Storvald's own that asks for a name and a
       place is the better long-term step, with the template (AD13).
    2. Q5: nothing is put into the folder yet.
  - Not checked by anyone: the real dialog over the real window (the
    user's eyes). The checks answer the ask with no dialog.
  - Not built: the dialog on Android; a dialog that picks a place to
    save a file; a folder the dialog starts in.

- <span style='color:red'>TODO</span> **MP6: Recent projects are kept between runs.**
  PROPOSED: one file of Storvald's own settings in the user's folder
  for program data (on Windows `%APPDATA%\Storvald\settings.toml`):
  the recent projects, newest first, and the music switch's side. A
  project whose folder is gone shows dimmed and can be taken off the
  list. Read after the first frame, so a slow disk never holds the
  window back (MP16).
  - SHIPPED (2026-12-14, Claude): `settings.json` in the folder
    TurboDot keeps the program's files in (`%LOCALAPPDATA%\Storvald`
    on Windows; `turbodot::app_data_dir`, now public): the recent
    projects, the last one opened first, each once, at most 20; and
    the music switch's side. Written at each change, whole or not at
    all (a file beside it takes its place). A press on a recent
    project's row opens it again; a row whose folder is gone says so
    under the menu, and stays. Checks: `src/settings.rs` (three),
    `tests/home.rs`
    (`a_recent_project_s_row_opens_it_again_and_a_gone_folder_says_so`).
  - DECIDED by Claude 2026-12-14, for the user's review, each against
    what was PROPOSED above:
    1. JSON, not TOML: TurboDot's build already holds `serde_json`,
       so no crate is added.
    2. Read BEFORE the first page is made, not after the first
       frame: the list is there in the first frame, where a later
       read would make it pop in. Not measured: the read's time on a
       slow disk.
    3. `%LOCALAPPDATA%\Storvald`, not `%APPDATA%`: the folder
       TurboDot's `start` already keeps this program's files in.
  - Not built: taking a row off the list; a dimmed look for a folder
    that is gone.
  - FOUND while building, two things of gogo's, each written up as
    its own point in FanRust's `docs/todo-storvald.md`, PROPOSED by
    Claude, not agreed, nothing changed in gogo:
    1. SV163: the number a row's handler carries
       (`Handler::OpenRecent(usize)`) is the row's place in the order
       the rows were made, not its place in the list. After a project
       moved to the top it names another project. Home reads the
       row's key instead (`host.ui.row_key(event.node)`).
    2. SV164: a value code writes before a page's first frame glides
       in. A switch left on slides to that side as the window opens.

- <span style='color:orange'>PENDING</span> **MP7: An open project is a tab at the top; Home is the leftmost tab.**
  The user: "When project is open, it shows as tab on top. 'Home' tab
  is leftmost. We'll need a tab control in gogo."
  The control's design, with its ways weighed, is
  [todo-tabcontrol.md](todo-tabcontrol.md). Found there, and a must
  before Home sits under a project tab: a hidden child page's `frame`
  still runs every frame (TB4), so Home's stars would keep the
  program drawing.
  - BUILT (2026-12-15, Storvald `ba70d1b`; todo-tabcontrol.md TB17):
    the window opens on a page with a strip of tabs on top
    (`crates/storvald/ui/shell_page.gogo`): Home first, with no close
    button, then a tab for each open project with its folder's name
    and a close button. A project opened from Home gets a tab, picked,
    and its page shows under the strip (`ProjectPage`: the project's
    name and path; its files are MP8). Home under a project's tab is
    asleep: its stars stand still and the program draws nothing.
    Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+W, the mouse's middle button and
    the wheel over the strip work with no code of Storvald's.
    PENDING - the user's eyes on the real window, and Q10: Claude
    built one tab a project (opening an open project picks its tab)
    and tabs that do NOT come back at the next start.

- <span style='color:orange'>PENDING</span> **MP8: A project tab lists the folder's files; a click on one previews it at the right.**
  The user: "Show folder list of files - flat list for now, clicking
  on a file opens preview to the right for supported files (md, rs,
  other text. images render)".
  What gogo has for it today: a `List` for the files; a `Document` for
  Markdown and for a long text a few blocks at a time
  ([todo-richtext.md](todo-richtext.md) RT7); an `Image` for a
  picture.
  PROPOSED: `.md` in a Document as Markdown; `.rs` and other text in a
  Document in the monospace font, with no coloring of the code at
  first (coloring is [todo-richtext.md](todo-richtext.md) RT12); a
  picture in an Image, fitted. A file that is neither says what it is
  and how big. To check before building: how an Image shows a file
  the build did not hold, and what a Document does with a file of
  many megabytes.
  "Flat list": the files of the folder itself, or every file under it
  with its path (Q7)?
  - 2026-12-15: the list is the tree of MP10, built; a press on a
    file names it at the right of the page. The preview is not built.
  - DECIDED 2026-12-15 (the user said yes to each): the first step shows
    files and writes to none. What a file's tab shows:

    | Kind of file | What its tab shows |
    |---|---|
    | `.md` | Markdown with its pictures. A link to a file of the project opens that file in a tab. `<span style='color:red'>` shows its words in that color; other HTML stays as written |
    | `.rs`, `.gogo`, `.toml`, any other text | the text in the monospace font, a tab character going to the next tab stop, no coloring yet |
    | a picture | the picture, fitted to the pane |
    | anything else | what it is and how big |

    A file another program saves shows its new text in its tab, scrolled
    where it was. Files are read on a thread. A long line wraps for now:
    a `Document` does not scroll sideways.
  - DECIDED the same day (the user): one click opens a temporary tab, its
    title in italic as VS Code does, and the next click replaces it. A
    double click keeps it.
  - DECIDED the same day (the user): a click on a task's check box in a
    `.md` does not save to the file: "not yet".
  - The user, the same day: "make sure no regressions in app startup time
    until first paint (unless really useful for some reason - call it)".
    Check: `scripts/start-times.ps1`, the release exe of `376867a` against
    the new one.
  - LATER, each a step of its own: coloring of code
    ([todo-richtext.md](todo-richtext.md) RT12), sideways scroll and line
    numbers, search in a file, editing.
  - BUILT 2026-12-16 as decided (`src/file_page.rs`, `ui/file_page.gogo`):
    each open file is a page of its own in its pane, made and read when
    the pane first shows. A line over the file says where it lies and what
    a todo file's items say, as the empty pane did.
    Claude's choices, for the user's review:
    1. A file that a link opens is temporary too.
    2. A link opens files of the project, web pages and mails, and nothing
       else: the OS would run a program that a file from elsewhere links
       to. A link's place in a file (`#words`, `#L42`) is not gone to yet.
    3. Text of more than 8 MB and pictures of more than 64 MB say that they
       are too large. What is text is told by what the file holds, not by
       its name.
    4. Pictures: png and jpeg. webp, bmp, gif and svg do not show as
       pictures (svg shows as text).
    5. A tab goes to the next of the columns 4 letters apart.
    gogo got for it: `on:double_click=`, colored `<span>`s in Markdown, tab
    stops, a Document whose view stays still when lines come or go above
    it, `is_pane_shown`. TurboDot: `host.with_parent_page`,
    `pictures::decode_picture`.
    Start, from the process's making to the first picture on screen, the
    middle of 11 starts, old and new in turns: Home 50 and 48 ms; a project
    with no file open 54 and 52; with `docs/todo-richtext.md` (280 KB) open
    54 and 69; with `compile.rs` (1 MB) open 54 and 65; ten files open 55
    and 63. The 8 to 15 ms are the file's words, laid out and drawn in that
    first picture where an empty pane was; the disk takes less than 1 of
    them. The other way is a first picture as early as before with the pane
    empty in it, and the words a refresh later: the user's call.
    Both were built for the user to try (the same day). The middle of 11
    starts with `docs/todo-richtext.md` open: words in the first picture,
    70 and 74 ms in two rounds; words after it, 54 and 60 ms, and the words
    are handed to the page at 85 ms.
    Checks: five tests in `tests/project.rs`, from
    `an_open_file_shows_what_it_holds` on, and
    `a_text_changed_above_the_view_keeps_the_view_still` in gogo. Looked at
    in pictures a test drew (`files_are_drawn`), not in the window.
  - DECIDED 2026-12-16 (the user: "I agree no need for os"): Windows does
    not draw the first pictures' words. Its letters and line breaks would
    not be TurboDot's, so the text would jump when the GPU takes over, and
    the reading and laying out stay the same work. What takes the time is
    looked into instead ([todo-perf.md](todo-perf.md) PF18).
  - DECIDED 2026-12-16 (the user, after trying both builds): "I like the
    feel of text-in-first-paint. let's go with that." The file's words
    stay in the first picture, as built.
  - DECIDED 2026-12-16 (the user, to Claude's question whether TurboDot
    itself should open only web pages and mails, as Storvald does):
    "block by default". BUILT the same day: a pressed link, a `Run`'s
    `url=` too, opens by itself only an address that starts `https://`,
    `http://` or `mailto:` (`turbodot::is_web_or_mail`); any other a
    handler opens with `host.platform.open_url`. Storvald's own check
    went into TurboDot's. A BREAK for a program that let TurboDot open
    another kind of address: none in this repository or in FanRust.
  - The user, 2026-12-16: "if I select a file in tab, select it in the
    treeview". BUILT the same day: a tab picked by a click or a key, and
    the tab picked in a closed one's place, selects its file in the tree.
    Claude's choice, as VS Code does: the folders it lies in open, and the
    tree scrolls just enough to show its row. A start keeps the tree as
    it was left. Check: `a_picked_tab_selects_its_file_in_the_tree`.
  - The user, 2026-12-16 (a bug): "if I click on
    ic_launcher_background.png tab or inside the tab, tree does not
    select file on left", with two groups of tabs one over the other.
    PENDING - the fix, in the Dock: [todo-dock.md](todo-dock.md) DK16.
    - BUILT 2026-12-16 (DK16 says how). PENDING - the user's eyes on it.

- <span style='color:orange'>PENDING</span> **MP9: A bar between the list and the preview that the mouse drags.**
  The control's design is [todo-splitter.md](todo-splitter.md).
  - BUILT 2026-12-15: between the files (300 wide, 160 at least) and the
    right side (200 at least). Its place is kept a project, in
    `tabs.json` (`"layout":{"side":{"width":312.0}}`), at the moments the
    open folders are.

- <span style='color:orange'>PENDING</span> **MP10: A tree of folders and files, with rows under each `.md` file.**
  - 2026-12-15: the control is built (gogo's `Tree` and `TreeItem`,
    [todo-tree.md](todo-tree.md) "The build"; the tour has a page with
    one). Storvald's own tree of a project's files is not: it waits on
    what shows under a `.md` file (Q6) and on the splitter (MP9).
  - BUILT 2026-12-15 (the user: "do the storvald's own file tree, md
    files appear as--is for now"): a project's page shows the
    project's folders and files as a tree at its left
    (`crates/storvald/ui/project_page.gogo`, `src/project_page.rs`;
    checks `crates/storvald/tests/project.rs`). A folder is read from
    the disk when it opens. A `.md` file is a row like any file. A
    pressed file is named at the right, where its preview will show
    (MP8, not built). Claude's choices, for the user's review, are in
    [todo-tree.md](todo-tree.md) TR12.
    PENDING - the small tracker control under a `.md` file (below; not
    designed), the bar that sizes the tree (MP9), and the user's eyes
    on the real window.
  The control's design is [todo-tree.md](todo-tree.md). Found there:
  a `List` makes and measures a row for every item (TR1), which a
  folder of thousands of files will show.
  The user's point 6 ends in the middle: "under each .md file in the
  list/tree we'll show". What shows there is not said (Q6). A guess,
  not built on: the file's headings, or its todo items.
  - DECIDED 2026-12-14 (the user): under each `.md` file "a small
    control that tracks TODO/DONE/LATER/etc values in the markdown
    with % complete. Thus each .md file is immediately usable/visible
    as tracker in the ui". Not designed yet: which words count (this
    repository's trackers write TODO, DONE, DECIDED, LATER, CUT,
    PENDING as colored words, and tasks as `- [ ]`), and what
    "complete" is counted from.
  - DECIDED 2026-12-15 (the user): "Track everything- later, cut,
    decided, moved, done, todo, pending. Counting towards completed:
    cut, decided, moved, done."
  - BUILT 2026-12-15: the `.md` file's own row is the control, with no
    row under it: name, percent, what is left, a bar, counted again as
    the file is saved ([todo-tree.md](todo-tree.md) TR25). PENDING - the
    user's eyes on the real window.

- <span style='color:red'>TODO</span> **MP11: The user edits Storvald's `.gogo` files and sees the running window change.**
  The user: "I'd like to have ability to edit a couple .gogo files and
  test hot reload storvald.exe to update it and play with design.
  explain how and which file is the starting one."
  How, today: from `D:\repos\GitHub\storvald` run `cargo run -p
  storvald` (a debug build). Its window follows the files in
  `crates/storvald/ui/`: a save shows at once. The starting file is
  the first page's, `ui/home_page.gogo` (since MP2 was built;
  `ui/skills_page.gogo` before); `ui/look.gogo` holds the colors and
  the Button styles every page shares, `ui/side_switch.gogo` the
  music switch.
  The limit: a save can change how a node looks and where it is. A
  node added or taken away, or a new handler, needs the program built
  again (stop it, `cargo run -p storvald` again). A file with an
  error is refused and the window keeps the page it has.
  PROPOSED, to make "play with design" whole: a reload that takes a
  node added or removed, for a node code does not name. And one
  command that builds again by itself when a reload cannot take a
  save (MP19).
  The release `storvald.exe` reads no file: it carries its pages.
  - PROPOSED 2026-12-20: [todo-updates.md](todo-updates.md) UP8 (a box
    added or removed shows live, also in the released program) and UP5
    (Storvald builds itself).

- <span style='color:red'>TODO</span> **MP12: One file to run; system skills that update; skills shared online.**
  The user: "I want Storvald to be single.exe, but also to eventually
  update it's system skills, and maybe contribute the online later."
  One file is so today: the skills are read into the program when it
  is built ([todo-ai-dev.md](todo-ai-dev.md) AD22). Updating them is
  AD26, not designed.
  PROPOSED order of reading a skill: the user's own copy in the
  program-data folder if there is one, else the one the program
  carries. So an update is a file written there, the program file is
  never rewritten while it runs, and "give my copy back to the
  carried one" is deleting a file. Where updates come from, and how a
  person offers a skill to others, is open (Q8).
  - PROPOSED 2026-12-20: [todo-updates.md](todo-updates.md), the updates
    of the program (UP2 to UP4, UP9) and of the skills (UP7). There the
    program file does change while it runs: Windows lets a running
    program's file be replaced, not written over (UP3).

- <span style='color:orange'>PENDING</span> **MP13: Rules and facts at three levels, each with a part by the person and a part by the AI.**
  The design goes on in [todo-claude.md](todo-claude.md), rows CL9 to
  CL20 (2026-12-18); this entry keeps the user's words of 2026-12-14
  and 2026-12-15.
  The user's three levels: (a) Storvald, shared by every project, the
  "system skills"; (b) a project: "a list of Rules/facts/invariants
  updated in 2 sections - by human and AI"; (c) an AI session: "Key
  rules and facts", again in two parts. The user's earlier notes say
  the same of memory ([TODO-main.md](TODO-main.md): "project memory",
  "key info per session", "ability to extract to project-level").
  PROPOSED: plain Markdown files a person can read and edit with any
  editor, and Git can keep:
  - system: the program-data folder (MP12);
  - project: `<project>/.storvald/rules.md`;
  - session: `<project>/.storvald/sessions/<session>/rules.md`.
  Each file has two headings, one for the person's part and one for
  the AI's. Storvald shows the two parts side by side or one over the
  other, and the AI writes only under its own heading.
  Open (Q9): are a project's files checked into the project's Git, or
  kept out of it? How do they reach the Claude session (its
  `CLAUDE.md`, its memory folder, or a prompt Storvald adds)?
  - The user, 2026-12-15, more on the same point: "I'd like to have
    multiple "memory" hierarchies, effectifely a md file and skills,
    some set by human some by AI, collaboratively. Imagine .md file
    with human-only section (AI does not write) and AI+human section
    (mostly AI writes with occasional update from human)". "I don't
    want memory stored for claude project, but checked into repo of
    the storvald project instead". The levels, in the user's words:
    - "system -> storvald system skills + rules-system.md, somehow
      passed to underlying AIs. rules.md has the human/AI sections as
      any other rules file; memory-system.md"
    - "project -> per project skills + rules-project.md +
      memory-project.md"
    - "session -> memory/important stuff for current session, some
      parts can be "promoted" to project to system level"
    This answers the first half of Q9: a project's files are checked
    into the project's Git.
  - PROPOSED by Claude 2026-12-15, not agreed, nothing built. Claude
    Code's side was read in its docs that day, not tried:
    - Rules say what to do and are read whole at every start. Memory
      says what was learned: a short index is read at the start, each
      fact is a file of its own, read when needed.
    - The human-only part is a file of its own (`rules-project.md`),
      the shared part another (`rules-project-ai.md`), shown as one
      page in Storvald. Why: Claude Code can refuse an edit by file
      (a deny rule `Edit(path)`), not by section. The refusal does not
      cover every shell command, so Storvald also compares the
      human file and shows a change the person did not make.
    - Order when two disagree: the person's part wins over the AI's;
      then session over project over system.
    - System: what Storvald ships is read-only; the person's own
      rules and memory are a layer on top, in their data folder,
      never in the Storvald repository.
    - Session notes stay out of Git. "Promote" moves a line up a
      level; the AI may suggest it, the person presses it.
    - How each reaches Claude: system rules by
      `--append-system-prompt-file`; system skills by `--plugin-dir`
      (a skill is then called `/storvald:doc`); project rules by `@`
      lines in `CLAUDE.md`; project memory by the setting
      `autoMemoryDirectory` (an absolute path, so Storvald passes it
      with `--settings`; 200 lines or 25 KB of `MEMORY.md` are read at
      the start); session notes by a `SessionStart` hook, which runs
      again after a compaction (10,000 characters at most).
    - Risk: this repository is public, so a memory checked in is
      published. AI memory needs a look before a commit, and a place
      Git ignores for what is private.
  - <span style='color:deepskyblue'>DECIDED</span> 2026-12-15 (the user): "two files as one are ok. rules
    apply right away."
    - The person's rules and the shared rules are two files at each
      level (`rules-project.md`, `rules-project-ai.md`), and Storvald
      shows them as one page. This replaces the one file with two
      headings proposed first.
    - A rule the AI writes applies at once, with no accept step. As
      proposed with the question: each carries its date and the
      person's words it came from, so a passing remark that became a
      rule is easy to find and delete.
    - The other points above (the order when two disagree, session
      notes out of Git, the layer on top of the system rules, how each
      part reaches Claude) are still PROPOSED.

- <span style='color:orange'>LATER</span> **MP14: A project runs live; Rust reloads through Rinko.**
  The user: "Ideally we'll have each project run live either in new
  window or embedded window. We already have gogo hot reload, but
  we'll also have Rust hot reload through new rust interpreter called
  Rinko, which I'm working on in another session."
  Waits for Rinko. A window of its own is the project's own program
  started by Storvald. Inside Storvald it is one of: the project's
  pages run by Storvald's own TurboDot (needs the project's Rust in
  Storvald: Rinko), or the project's window placed inside Storvald's
  (a matter of the operating system, Windows first).
  - PROPOSED 2026-12-20: Rinko beside the other ways to change Rust code
    with no restart: [todo-updates.md](todo-updates.md) UP10.
  - PROPOSED 2026-12-23: Rinko's whole design, with what was measured for
    it: [todo-rinko.md](todo-rinko.md).

- <span style='color:orange'>LATER</span> **MP15: "Gogo by example" in a browser.**
  The user: "WASM 'Gogo by example' eventually, similar to
  svelte.dev's repl. Maybe it will have the cookbook and ability to
  test out each example."
  What it needs: gogo's compiler in the browser (`gogo-ui` is plain
  Rust with one dependency, so it should build for wasm: not tried);
  a renderer there (wgpu draws in a browser; `gogo-wgpu` there: not
  tried); the cookbook's examples as data. The docs' examples are
  already cut from files that build
  (`examples/tour`, `docs/examples`), so each can run.

- <span style='color:red'>TODO</span> **MP16: Instant start, everything instant, polish, "wow".**
  A standing goal, checked at every point: nothing above may add to
  the time to the window's first picture ([todo-perf.md](todo-perf.md)
  has the numbers and the script that times a start). What follows
  from it here: stars the CPU's first frame can draw (MP3), settings
  read after the first frame (MP6), a folder dialog that never blocks
  the window (MP5), no file read at a start that a project tab does
  not need yet.

- <span style='color:orange'>LATER</span> **MP17: Tools, such as a map maker for 2D games; maybe wasm modules.**
  The user: "Potentially extensible through wasm/wasi modules or
  something like that." Not designed. A first tool written inside
  Storvald shows what a tool needs before a module format is chosen.
  - DESIGN started 2026-12-31: [todo-tools.md](todo-tools.md).

- <span style='color:orange'>LATER</span> **MP18: `storvald.exe` is signed.**
  The user: "Storvald.exe will need signing at some point so windows
  will not reject it." The user's: a certificate is issued to a person
  or a company. It also ends the trouble Smart App Control makes for
  unsigned builds on this PC.

- <span style='color:red'>TODO</span> **MP19: A short loop for trying a design, by hand or by an AI.**
  The user: "design is undetermined. ability to execute quickly would
  be important and ability for me to iterate quickly on gogo files and
  rust code by hand or with AI to test out storvald. This will also
  work for apps."
  What there is: the reload of `.gogo` files (MP11); a page drawn to a
  picture with no window (`turbodot::Gpu`), which an AI reads to see
  its own change; tests that tap and read a page.
  PROPOSED: one command, `storvald dev` in a project's folder (and in
  this repository for Storvald itself): it runs the program, follows
  the `.gogo` files, and builds and starts again when the Rust
  changed or a reload could not take a save, with the window back
  where it was. Rust without a build is Rinko's (MP14).

- <span style='color:orange'>LATER</span> **MP20: Idea: Storvald improves itself from feedback given inside it; a tool for capturing, building and expressing intent.**
  The user, 2026-12-15: "idea: self-improvement based on in-app
  feedback; tool for capturing, building, and expressing intent". Two
  ideas in one line, kept as written. Not designed: what the feedback
  is given on, who acts on it (the person, the AI session), and what
  the intent tool holds are the user's to say.

- <span style='color:orange'>PENDING</span> **MP21: Storvald opens as it was left: window, tabs, each tab's tree.**
  The user, 2026-12-15: "remember open tabs, open folders and window
  size/place, active tab. remember open items in tree and position as
  well. Also I still want instant startup".
  Claude's design, for the user's review:
  1. The window's size, place and whether it is maximized: TurboDot's,
     for any program (`StartOptions::remembers_window`), in
     `window.json` in the program's data folder. A place no screen
     shows now is not used.
  2. The tabs, the picked one, and for each project its open folders,
     its picked file and where its tree was scrolled: Storvald's, in
     `tabs.json` beside `settings.json`. Written when a tab opens or
     closes, when the window loses the keyboard, and at the close.
  3. The scroll is kept as the first row in view, by its key, not as a
     distance: files may come and go between two runs.
  4. Instant: only the picked tab's project is read. Its folders are
     read and its trackers counted on a thread that starts before the
     window is made; the first frame takes what it has. The watcher of
     the folder starts on a thread too.
  Checks: a run closed and started again shows the same; the time to
  the window on screen, before and after (`scripts/start-times.ps1`).
  - BUILT 2026-12-15 as designed: `StartOptions::remembers_window`
    (TurboDot, `window_place.rs`), `tabs.json` (`open_tabs.rs`),
    `row_at_top` and `set_row_at_top` (gogo, `host.ui`), the reader
    (`project_files.rs`). The files in view are counted first, and the
    tree holds its place while the others get their bars.
    Times, from the process's making to the window on screen, the
    middle of 11 starts: 48 ms before; 49 ms on Home; 55 ms on the
    user's own PaintTest1 with `FanRust/docs` open, where the first
    frame waited 0 ms for the disk and has more to draw; 71 ms
    maximized on a 3840 wide screen, four times the pixels.
    A maximized start was looked at by its numbers on Windows alone: the
    first picture had the window's size, the window was in front, and
    the place it goes back to was kept. Not run on a Mac or Linux.
    Home's music starts with the window when its switch was left on,
    also when a project's tab shows.
    Checks: `the_window_opens_as_it_was_left`,
    `a_list_comes_back_to_its_row_at_top`,
    `a_kept_place_is_one_a_screen_shows`. PENDING - the user's eyes on
    the real window.
  - DECIDED 2026-12-15 (the user): a tab whose folder is gone says
    "Missing folder" (was "This folder is not there now."). Built the
    same day.

- <span style='color:orange'>PENDING</span> **MP22: A folder's row says how much of the todo files in it is done.**
  The user, 2026-12-15: "on every parent (ancestor as well) folder that
  has todo files, show the % completed total. That will make it obvious
  how to find the todos. No need for a bar on each folder, just x% on
  the right side".
  Claude's design, for the user's review: the percent is of all the
  items of all the trackers in the folder, at any depth, not the middle
  of the files' percents. A closed folder has it too, so the whole
  project is read, on a thread, after the first frame; what git ignores
  (`target`, `node_modules`) is passed. A saved file changes its folders
  with it.
  Checks: a tracker two folders down changes both folders' percents when
  it is saved, closed folders too; a tracker in an ignored folder
  changes none.
  - BUILT 2026-12-15 (crate `ignore`, ripgrep's). The project's own name
    at the top of the tree has its total too. All of PaintTest1 is read
    and counted in 0.16 s, on a thread, after the first frame. Check:
    `a_folder_says_how_much_of_the_todo_files_in_it_is_done`. PENDING -
    the user's eyes on the real window.
  - DECIDED 2026-12-15 (the user), of the choices listed to them: "other
    choices are ok, limits are fine too"; and "todo tracking - only do
    it for files starting with `todo*.md`". Built the same day
    (`is_todo_file`): the name starts with `todo` and ends in `.md`, with
    no notice of capitals, so `TODO-main.md` is one. Any other Markdown
    file is a row like any file, with no bar and in no folder's percent,
    whatever it holds. Checks: `a_todo_file_is_one_by_its_name`, the two
    above.

- <span style='color:orange'>PENDING</span> **MP23: Scroll bars as in VS Code.**
  The user, 2026-12-15: "scrollbars - in VS core they are thicker,
  semi-transparent, show up and disappear gradually, and don't take
  layout space so when they show/hide there's no layout shift. do
  similar in gogo".
  Read in VS Code's source the same day (`base/browser/ui/scrollbar`,
  `miscColors.ts`): 10 wide in lists (14 in the editor); shown while the
  mouse is over the box or it scrolls; fades in over 0.1 s, rests 0.5 s,
  fades out over 0.8 s; `#797979` at 40 % at rest, denser under the mouse
  and while held; never shorter than 20; a press beside the grabber takes
  it there. Today gogo's bar is 4 wide, solid, always there, takes its
  room from the content, and the mouse cannot drag it.
  Claude's design, for the user's review: `bars=auto` (and no word)
  becomes that, for a Scroll, a List, a Tree, a Tabs and a Document.
  `bars=always` and `bars=reserve` go on holding the bar's room, which is
  what each says. A finger gets a bar 4 wide that only shows where the
  box is, as on every phone: it drags the content, not the bar.
  - BUILT 2026-12-15 as designed (gogo, `scroll_bar.rs`). Three things
    settled while building: a box less than 80 across the bar (the tab
    strip) keeps the thin bar, or it would lie over the tabs' words; the
    row under a bar is not lit while the mouse is on the bar, and a press
    there picks no row and takes no keyboard from a field; a box whose
    content fits asks for no frame under the mouse. Storvald's tree has
    14 at its right, so the bar lies beside the percents, not over them.
    DIFFERENCE for FanRust: its three strips with `bars=auto` (the object
    page's buttons, the font list, the symbol list) showed their bar at
    all times; they now show it only while they move.
    Checks: `crates/gogo-ui/tests/scroll_bars.rs`,
    `the_trees_scroll_bar_is_dragged`. PENDING - the user's eyes on the
    real window.

- <span style='color:orange'>PENDING</span> **MP24: Panes the user docks by dragging.**
  The user, 2026-12-15: "splitter- what's the best ergo long term
  solution? also for docking panes, similar to VS code drag-drop docking
  with tabs, panes etc etc. and save/restore. what do other ui frameworks
  do, what are good ideas and pros/cons? performance, ergonomics, rusty
  is important". The design is [todo-dock.md](todo-dock.md).
  - 2026-12-15: a project's page is a Dock: its files at the left, each
    open file a pane with a tab beside them, the layout kept a project.
    Built: the bars, the tabs, saving. To build: the drag (DK6 there).
  - 2026-12-15: the drag is built, and project tabs drag along their strip.
    Left: the user's eyes on it.

- <span style='color:red'>TODO</span> **MP25: A `.gogo` file's page shows beside its text.**
  The user (2026-12-15): "let's think about previews e.g. for gogo files,
  maybe next to the gogo text or in some other way".
  PROPOSED: a "Preview" button on the file opens one preview pane at the
  right of the text. It is a pane of the Dock, so it can be dragged
  anywhere, and it follows the `.gogo` file being looked at. gogo draws the
  page itself, so hover, press and animations work. A save shows at once;
  a file with a mistake keeps the last good page up and names the error
  and its line. A click on something in the page goes to its line in the
  text. Sizes to pick: phone, tablet, window.
  Limits: what Rust fills in is missing (a list is empty, a button does
  nothing). A file of widgets or styles has no page; its widgets one under
  another would be a later step.
  Needs: a TurboDot page made while the program runs (today each page is
  from the build), and gogo's compiler in Storvald's release exe. To
  measure: the exe's size.
  The other way: a switch Text / Preview in the file's own tab. Less room,
  but never both at once.
  - DECIDED 2026-12-15 (the user, "yes" to both): one preview pane beside
    the text that follows the file being looked at; built right after
    MP8's first step, before code coloring.
  - The same day the user asked what the Godot addon's editor panel had:
    [todo-gogo-tools.md](todo-gogo-tools.md), GT1 to GT28. GT1 to GT10 go
    with the preview. GT5 takes away a limit named above: a list can show
    made-up rows.
  - The user, 2026-12-16, before a night away: "do the reader and gogo
    preview. keep things in trackers asap [...] mark down decisions you
    made then at the end summarize for review".
  - BUILT 2026-12-16, the first step (Claude's; every choice below is
    for the user's review). PENDING - the user's eyes on it in the
    window, and the next steps below.
    - **What it is**: a "Preview" button at the right of a `.gogo`
      file's path line, over its text. It shows the preview pane, at the
      right of the open files (480 wide, a Dock pane like the others:
      dragged anywhere, sized, its tab's x hides it). The pane shows the
      page the file makes, drawn by gogo: hover, press and animations
      work, and nothing reaches code.
    - **It follows** the `.gogo` file whose tab is picked while the
      pane shows; another file's tab leaves the last page up. A save of
      the file, or of a file it `uses`, shows the new page.
    - **A mistake** (GT1): the page the file made last stays, and a line
      over it says "Line 3: ... The page below is from before it."; a
      mistake in a file it `uses` names that file ("look.gogo, line 2:
      ..."). A file with no `View` says so.
    - **Pictures and words**: the file is compiled against Storvald's
      own build, as a hot reload is, so a picture Storvald was built with
      shows, and one it was not shows nothing, with a line over the page
      that says so (G2021); a translation key Storvald lacks shows its
      English (G8004). A page compiled alone would have shown Storvald's
      own pictures in the place of the file's.
    - **`uses`**: a file it names is looked for in the file's folder,
      then in each folder above it up to the project's.
    - **Comes back** at the next start with the file it followed; a
      closed preview stays closed and nothing is compiled for it.
    - **Speed**: the compile runs on a thread. The pane's first frame
      waits up to 30 ms for it (`WAIT_FOR_PAGE`); a save's compile is not
      waited for, the page before stays until it comes. A start with the
      preview open waits for it too (timed below).
    - **A change that changed nothing** keeps the page: the watch of the
      project's folder says "anything may have changed" a moment after
      each start, and the page compiled again from the same texts is
      dropped, not swapped in (it would play its animations again).
      Found by a probe in the timed exe: the page was made twice, 89 ms
      apart.
    - Timed 2026-12-16, `start_lines` of `9d317b3` against this build
      (the Markdown reader in it too), the middle of 11 starts in turns,
      ms to the first picture on screen: no file 54.0 and 54.4; the 280
      KB tracker 69.9 and 68.9; `compile.rs` 67.0 and 66.4; ten files
      63.7 and 65.4, then 63.7 and 63.7 in 21 starts; a `.gogo` file open
      65.6, and with its preview open as well 64.9. A probe showed the
      preview's page made before the first picture. Storvald's exe:
      29,867,008 bytes before, 29,930,496 after (+62 KB: gogo's
      compiler was in it already).
    - Checks 2026-12-16, round `preview1`: Storvald's workspace 2572
      passed, 1 failed (the Home test red since the user's `b4ef309`);
      its packages 2039 and 1 (the same); FanRust 3132 passed, 0 failed;
      the perf counts written, none moved; clippy exit 0, no warning in
      a touched file. New tests: `a_gogo_files_page_shows_in_the_preview`
      and `the_preview_comes_back_with_its_file` (Storvald),
      `a_file_compiled_for_a_build_has_the_builds_pictures` (gogo). Eleven
      red checks went red: the button does nothing, a save or a `uses`
      file's save not followed, a mistake takes the page away or says no
      line, a Markdown file has the button, a page compiled alone, the
      followed file not kept or not restored, the tab's x does not hide
      the pane, a change that changed nothing makes the page again. Not
      run: the user's eyes on the window.
    - Names: gogo `reload::compile_for_build`; TurboDot
      `FileOnlyPage::compiled`; Storvald `PreviewPage`
      (`preview_page.rs`, `ui/preview_page.gogo`), the Dock's
      `Pane preview`, `previewButton`, `PreviewPressed`,
      `OpenProject::preview_file`, `$warn` in `look.gogo`.
    - Breaks: none of a public API. TurboDot's own `PageObject::built`
      became `open_page` (crate-private).
    - Visible differences: the path line over an open file is 26 high
      in every pane, written (it took its height from its words and
      padding: the same 26); a `.gogo` file's has the button.
    - Not built yet, in the order proposed: a project's own pictures
      and fonts from its folder (today only Storvald's own show); GT4
      sizes; GT2 and GT3, a click in the page to its line and back (the
      text cannot select a line yet); GT5 made-up rows for a list; GT6
      to GT10.
  - The user, 2026-12-16, after trying nothing yet: "For the preview - I
    want split screen preview that always opens, in the same window as
    the .gogo text. Multiple gogo files will each show their own
    preview. No need for Preview button. build all the proposed next
    steps together: the project's own pictures and fonts, GT4 sizes,
    GT2 and GT3 (click in the page to its line and back), then GT5 to
    GT10. audit all text in the warnings for brevity [...] report in a
    table before/after text (or none if removed) e..g "a translation key
    Storvald does not have shows its English here" is obsolete warning,
    unless I'm missing something. for "widget ..." files we get "This
    file has no View, so it makes no page." - can we get the widget
    instead?"
    - DECIDED (the user): each `.gogo` file's own pane shows its text
      and its page side by side, always; the Preview button and the
      preview pane of the Dock go.
    - DECIDED (the user): build together the project's own pictures and
      fonts, GT4, GT2, GT3, GT5 to GT10; a file of widgets shows its
      widgets (GT29); every warning's words audited, before and after,
      in a table for the user.
    - PENDING - the build.
    - PLAN 2026-12-16 (Claude's, for review; nothing built yet):
      - The split: `file_page.gogo` holds the code Document in a Row
        `text` with a `Splitter split` and a `ChildPage preview` beside
        it, both `fill` (half and half; the bar trades them), shown for a
        `.gogo` file only. Each file's page makes its own `PreviewPage` at
        its first show. The project's page tells every open file's page
        of each change, so a page is compiled again when a file it
        `uses` is saved. The Dock's preview pane, the Preview button,
        `PreviewPressed` and `OpenProject::preview_file` go; the path line
        over a file is as it was before the button. The edit is written
        and not applied: the session's scratch `reader/s4.py`.
      - The project's own pictures and fonts: the file compiled alone
        (its own tables), not against Storvald's build, so G2021 and
        G8004 no longer come up in a preview. The compile's thread reads
        each `res://` picture and font of the page from the project's
        resource folder; TurboDot takes the bytes when it makes the page.
        How TurboDot takes them is being looked up.
      - The preview's tools (GT2 to GT10) sit on a toolbar over the page:
        the first use of MP26's Toolbar control.
    - BUILT 2026-12-16, the split (as planned above; not pushed yet).
      Each open `.gogo` file shows its text at the left and its page at
      the right, half and half, with a bar between them; a Markdown or
      other file has neither. The path line over the preview went: the
      file's own path line names it. Tests: `a_gogo_files_page_shows_
      beside_its_text` (two files, each with its own page; a Markdown
      file with none; saves, mistakes, `uses`, a change that changed
      nothing) and `a_gogo_file_comes_back_with_its_page`. Six red checks
      went red: no preview made, a Markdown file with one, a save not
      told to it, a change told only to the changed file's page, a
      mistake takes the page away, the page made again from the same
      texts. PENDING - the next steps of the plan.
    - BUILT 2026-12-16, the project's own pictures and fonts (Claude's
      choices, for review; not pushed yet). A `.gogo` file is compiled
      alone, its words in English, and the pictures and fonts it names
      are read from the folder `res://` means for it: the nearest one at
      or above the file that has a `Cargo.toml` (a TurboDot build reads
      its crate's), else the project's. A picture or font saved again
      shows at once. One that is not there shows nothing (a font: the
      default one), and the line over the page says "Not found:
      res://art/sun.png". G2021 and G8004 no longer come up in a preview.
      - gogo: `Page::map_pictures`, `Page::font_files`, `Page::map_fonts`
        (every place a page holds a picture key or a font file: a node's
        line, a `when`, an atlas's slices, a style, a `text_theme`, a
        scoped `theme`, a `$value`).
      - TurboDot: `PageWithFiles::read(compiled, &res_folder)` reads the
        files on the preview's thread; `FileOnlyPage::with_files(page)`
        shows the page, each picture added to the program's table
        (`ImageTable::add_file`, decoded on the decode thread, freed from
        the GPU when no page shows it) and each font to its text engine,
        both under the file's path and a hash of what it holds.
      - BREAKS: `reload::compile_for_build` and `FileOnlyPage::compiled`
        are gone (`FileOnlyPage::with_files` in their place);
        `ImageTable::new` takes `PictureFile`s (`PictureFile::Built`);
        `ImageTable::pending_bytes` gives `&[u8]` (not `'static`) and
        `take_pending` a `PictureFile`. FanRust's own tests of the table
        change with the next pin move.
      - Tests: `a_page_compiled_alone_takes_the_programs_pictures_and_fonts`
        (gogo), `a_gogo_files_page_shows_beside_its_text` (more checks),
        `a_previews_own_picture_is_drawn` (GPU: the picture's pixels on
        the screen). Eight red checks went red: a node's picture, a
        slice's picture, a `$value`'s font or a `text_theme`'s font not
        mapped; a preview's pictures or fonts not mapped; a picture never
        decoded; a picture saved again not followed.
    - BUILT 2026-12-16, the sizes (GT4; Claude's choices, for review; not
      pushed yet). A Toolbar over the page: Fill, Phone, Tablet, Window.
      A page on a phone is laid out at 412 by 915, as on that phone, and
      drawn smaller in the middle of its pane; a press reaches what is
      drawn under it. The row of [todo-gogo-tools.md](todo-gogo-tools.md)
      GT4 says the rest. Found on the way: Q12 (a Radio of a `choice`
      reports its press too).
    - PLAN 2026-12-16, GT2 and GT3 (Claude's, for review; being built):
      - A "Pick" tool on the preview's toolbar. While it is on, the box
        under the mouse has an outline, and a click lands on its line in
        the text: that line selected and scrolled into view. One pick
        turns the tool off. A box a widget of another file brings opens
        that file at its line. Alt+click at any time: LATER (a press in
        the page belongs to the page).
      - A click on a line of the text outlines each box that line makes
        in the page, and the outline follows a box that moves. None
        while the file has a mistake (its lines no longer match).
      - gogo: a Document says when its selection changes (`on:select=`,
        a new event word, in the same frame); `Runtime::select_places`
        selects a part of a Document's text and scrolls it into view;
        `Runtime::selection_start` says where a click put it;
        `Compiled::file_of(node)` says which `uses` file a box's line is
        in.
      - TurboDot: `PageUi::set_marks` outlines boxes of a page, drawn
        from the layout of the frame that draws them, so an outline
        never lags the box.
    - BUILT 2026-12-16, GT2 and GT3 as planned above (not pushed yet);
      the rows of [todo-gogo-tools.md](todo-gogo-tools.md) say the rest.
      Found on the way: Q12 holds for a toggle Button too (`Pick`
      reports its press beside its `on:change=`).
    - DONE 2026-12-16, the warnings' words (Claude's, for review): the
      two notes of a picture and a translation key Storvald was not
      built with are gone (a file compiled alone has its own); "This
      file has no View, so it makes no page." gave way to the file's
      widgets, or "No View or widget to show."; " The page below is
      from before it." is now " Showing the last good page."; "This
      file cannot be compiled now." is now "Cannot be compiled now.".
      The compiler's own words show as they are; G0049's list of events
      had fallen behind (no `run_activate`, `task_toggle`, `select`, …)
      and is now made from the list the compiler checks.
      - CHANGED 2026-12-17 (the user: "'Showing the last good page.'
        -> 'Showing last good page.'", "'Cannot be read:...' ->
        'Can't read file: ...'"): " Showing last good page."; "Can't
        read file: …" in the preview's line and in a file's pane. The
        user asked what "Chip cannot show alone: …" and "Cannot be
        compiled now." mean (GT29 has the first). Claude's proposals:
        when gogo's compiler crashes on a file (a gogo bug), its message
        shows ("gogo crashed while compiling this file: … Save the file
        to try again."), and a thread that cannot start says "Can't start
        compiling: …". PENDING - the user's call on them.
        - DECIDED 2026-12-17 (the user: "Make these both as 'Internal
          gogo error. Please contact the developers: <windows' error or
          crash message>'"): a crash of gogo's compiler and a compile
          thread that cannot start both say "Internal gogo error. Please
          contact the developers: …" with the crash's message or the
          system's error. PENDING - the build.
          - BUILT 2026-12-17 (FanRust D331): the compile thread catches
            a crash of the compile and brings its message; a thread the
            system does not give brings the system's error; a compile
            that ends with no answer says so. A stack overflow is no
            crash a thread can catch: it still ends the program. Test
            `a_crash_of_a_compile_says_so`; two red checks went red.
    - BUILT 2026-12-16, GT6 (arrangements) and GT10's theme variants
      (not pushed yet); the rows of
      [todo-gogo-tools.md](todo-gogo-tools.md) say the rest.
    - BUILT 2026-12-16, GT7 (a save keeps what was done), GT8
      (entrances on or off), GT9 (a picked box in a state), GT5
      (made-up rows: "0 rows", "3 rows", "10 rows") and GT10's language
      (a "Longer text" switch), not pushed yet; the rows of
      [todo-gogo-tools.md](todo-gogo-tools.md) say the rest.

- <span style='color:red'>TODO</span> **MP26: A Toolbar control in gogo.**
  The user, 2026-12-16: "also: add new Toolbar control in gogo - we'll
  likely need it for things". Its first use: the tools over a `.gogo`
  file's page (MP25: sizes, rows, arrangements, states, theme). The
  design is Claude's, written here before the build, for the user's
  review. PENDING - the design and the build.
  - DESIGN 2026-12-16 (Claude's, for review; built as written unless
    the user says otherwise):
    ```gogo
    Toolbar tools spacing=4, padding=4, background=$side {
        choice size value=fill {
            Radio fill text="Fill"
            Radio phone text="Phone"
        }
        Rectangle line width=1, height=20, color=$rule
        Button pick text="Pick", toggle=true, on:change=PickChanged
    }
    ```
    - **What it is**: a row of tools, as over a text editor or a painting.
      It lays its boxes out as a `Row` does, each one in the middle of
      its height, and takes a Row's words (`spacing`, `padding`,
      `background`, the corners and the border).
    - **What it does that a Row does not** (the kind owns it): the
      keyboard. The whole toolbar is one stop of Tab: Tab goes into it at
      the tool used last there (the first at the start), and the next Tab
      leaves it. Left and Right go from tool to tool inside it, Home and
      End to the first and the last; a tool that is off (`disabled`) is
      passed. Up and Down stay with the tool (a list that opens). As in
      Windows' and the web's toolbars (WAI-ARIA "toolbar").
    - **Looks**: none of its own. Its words say them, as for a Row.
    - **`orientation=vertical`**: one tool over another, as down the side
      of a painting program; Up and Down then go from tool to tool.
    - **Not now (LATER)**: tools that do not fit going into a "more"
      list at its end.
    - Newcomer test: "Toolbar" is the word every program uses for it; its
      tools are the controls gogo has (Button, `toggle=true`, Radio in a
      `choice`, Check, Slider, Input), so nothing new to learn inside it.
  - BUILT 2026-12-16 as designed above (not pushed yet), but for
    `orientation=vertical`, which is LATER with the "more" list.
    PENDING - the user's review, and its first use (the preview's tools).
    - A widget named `Toolbar` no longer builds (G5001: a built-in's
      name). FanRust's app bar is one: `widget Toolbar` in
      `crates/app/ui/widgets/toolbar.gogo`. DECIDED (Claude's, for
      review): FanRust's widget becomes `AppBar`, at the next pin move
      (Windows Phone's word for the bar at a page's bottom; its code
      struct keeps its name). The docs' example widget `Toolbar` became
      `EditBar`.
    - Tests: `a_toolbars_tools_lie_side_by_side_in_its_middle`,
      `the_keyboard_takes_a_toolbar_as_one_stop`,
      `a_toolbar_takes_a_rows_words`. Four red checks went red: tools at
      the toolbar's top, each tool a stop of Tab, the arrows leaving the
      toolbar, the tool used last forgotten.
    - Docs: REFERENCE (the kinds table, `### Toolbar`), gogo-spec, the
      kind-words block, `docs/cards/Toolbar.md`, the VS Code grammar.
  - 2026-12-17 (the user): "Toolbar - I'd like it to show some overflow
    button in case not enough space". Asked how; the user: "both built
    in ... option and wrap to second line option. required parameter to
    set for every toolbar, to make it discoverable. Also need to discuss
    ergo/discoverability for the ... button templating. also make sure
    toolbar buttons are full height (or at least full height
    touch_margin - easier to click)".
    DECIDED 2026-12-17 (the user): a Toolbar writes how it handles tools
    that do not fit, on every Toolbar (a build error without it), one of
    two ways: a "more" button (⋯) at its end that opens a Popup with
    those tools, or the tools wrapped onto more lines. PENDING - the
    build; the way a file restyles the ⋯ button, to discuss with the
    user first; tools that take a press over the toolbar's whole height.
    - BUILT 2026-12-17 (FanRust D328; Claude's choices, for review):
      `overflow=more|wrap` on every Toolbar's own line (G7029 without it,
      in a style, in a `when`, and for `more` beside `width=hug`). `more`:
      the build makes a "…" Button at the Toolbar's end (gogo's plain
      Button look until the look words are decided), a Popup it opens
      under the Toolbar, with a Column on the Toolbar's plate, and a box
      never shown; the layout cuts the row by each tool's own width, the
      tools past the cut move into the list by a seat (the same nodes),
      and a cut that moved is laid out again in the same frame. A line
      between tools is never last before the button nor a row of the
      list. The list closes after a tool in it is used, at a press
      beside it, at back and with its button. `wrap`: laid out as a Flow,
      each tool in the middle of its line. Every tool takes a press up
      and down the whole Toolbar (its line's, in `wrap`). The preview's
      toolbar is `overflow=more`. Tests: gogo
      `a_toolbar_says_what_it_does_with_tools_that_do_not_fit`,
      `tools_that_do_not_fit_wait_in_the_list_the_more_button_opens`,
      `a_toolbars_list_closes_after_a_pick_and_at_a_press_beside_it`,
      `a_tool_takes_a_press_over_its_toolbars_whole_height`,
      `a_wrapping_toolbar_puts_the_tools_that_do_not_fit_on_a_new_line`;
      Storvald `the_previews_tools_that_do_not_fit_wait_behind_a_more_button`.
      Seventeen red checks went red. PENDING - the user's eyes on it, and
      the "…" button's look words (to discuss); the arrows do not go
      into the list (not built).
    - FOUND 2026-12-17 (Claude): in a window of the size Storvald opens
      at (1100 wide), a `.gogo` file's preview keeps only Fill, Phone,
      Tablet and Window in its toolbar; Pick, Entrances and Longer text
      wait behind "…". Storvald's tests now frame at 2400 wide so that
      every tool shows. PENDING - the user's call: the tools' order
      (Pick first?) or the room the preview gets.
      - DECIDED 2026-12-17 (the user: "keep pick as-is, it's a good
        position"): the order stays.
    - DECIDED 2026-12-17 (the user: "1- b"): way B of the three Claude
      put (A: a `template More` line a Toolbar may write; B: the same
      line, written with every `overflow=more`; C: no words, the
      Toolbar's Button style): a Toolbar with `overflow=more` writes how
      its "…" button looks in its body, as Dock writes `template
      Splitter`. PENDING - the build.
      - BUILT 2026-12-17 (Claude's choices, for review): `template More`
        holds a Button's words, styles and `when` lines, and what it
        shows; its words come after the made `text="…"`, so a `text=` of
        its own wins. G7029 for a Toolbar `overflow=more` without it, a
        second one, another `template` name, a `$param`, `toggle=` (the
        button turns on with its list by itself), and `template More` in
        a Toolbar that wraps. The preview's toolbar writes `template More
        .ToolPick, font_size=12, font_color=$ink`. Test
        `a_toolbars_more_button_looks_as_its_template_more_says`; eight
        red checks went red. PENDING - the user's eyes on it.

- <span style='color:orange'>PENDING</span> **MP27: Copy a file's path.**
  The user, 2026-12-16: "next to FanRust/crates/app/... subtitle text
  add "copy" button". The line over a file's text names the file from
  the project's folder (`FanRust/crates/app/ui/effect_select.gogo`); a
  "Copy" button beside it puts that path on the clipboard. TurboDot
  pages had no way to the clipboard but a text field's Ctrl+C: a page
  asks the device (`Platform::copy_text`, an ask as `open_url` is).
  PENDING - the build.
  - BUILT 2026-12-16 (Claude's choices, for review): a "Copy" button
    BEFORE the path, in the path's small dim letters, lit when the
    mouse is on it; it copies the path as the line shows it, from the
    project's folder. TurboDot `Platform::copy_text` (and
    `AppPlatform::copy_text`), a new `PlatformAsk::CopyText`. Test
    `copy_puts_a_files_path_on_the_clipboard`; one red check went red.
  - FOUND 2026-12-16: "Copy" right AFTER the path needs a box as wide
    as its text but no wider than the room left in its Row, and gogo
    has none: `max_width=fill` on a Row's own axis is G1002, and a path
    as wide as its text would push a button after it out of view in a
    narrow pane. So it sits before the path. A gogo word for that box
    (a Row's text that gives way first) is a design for the user.
  - PENDING - the user's eyes on it.
  - DECIDED 2026-12-16 (the user: "Add width=fit"): a new gogo size
    word, `width=fit` (and `height=fit`), as CSS's fit-content: as wide
    as its content, at most the room its Row or Column leaves it; a
    text past that is cut (`clip_text=true`). "Copy" then sits right
    after the path. PENDING - the build.
  - BUILT 2026-12-16: gogo `width=fit` / `height=fit`, defined sugar for
    `width=hug, max_width=fill`, which a Row (a Column for the height)
    now takes on its own axis: natural size, and the first to give way,
    down to nothing, when the Row's room runs short; a `clip_text` text
    in it asks for its words' width (a plain `clip_text` text still asks
    for none). A Row's own minimum counts a fitting child as nothing, so
    a long path never pushes its pane wider. G1002 still refuses a room
    cap on a `fill` or an exact box there. The path line: the path with
    `width=fit`, "Copy" right after it, then the tracker's count at the
    end. Tests `a_fitting_label_is_as_wide_as_its_words_and_gives_way_at_the_rows_end`,
    `a_fitting_box_gives_way_down_a_column`,
    `fit_is_a_size_and_a_room_cap_on_a_fill_or_exact_box_is_refused`,
    `copy_puts_a_files_path_on_the_clipboard` (Copy right after the
    path); seven red checks went red. One old test changed its
    expectation: `stacking_axis_number_cap_binds_and_fill_cap_refuses`
    refused `height=hug, max_height=fill` in a Column, which is now
    `height=fit`; it refuses `height=40, max_height=fill` instead.
    Docs: REFERENCE (the size words, the cap rule), gogo-spec, COOKBOOK
    (a path with a button after it).
  - PROPOSED 2026-12-16 (Claude, after the user asked whether `fit` is
    `hug` and how to write the line with no `fit`): no form of today's
    gogo puts "Copy" right after the path and cuts a long path: a label
    is never narrower than its words, unless it has `clip_text=true`,
    and then a `hug` one asks for no width and shows nothing (0 wide),
    and a `fill` one takes all the room left. Ideal: the line needs no
    size word, `Label path clip_text=true` then `Button copy`:
    `clip_text=true` says "this label may be cut", so a hugging one is
    as wide as its words and the one to give way when its Row runs
    short. Then `fit` goes (one use, the path line). Every
    `clip_text=true` label today is `width=fill`, so no page changes.
    PENDING - the user's answer.
  - DECIDED 2026-12-16 (the user: "yes, go"), after a talk on how a path
    is cut. PROPOSED (Claude, on the user's `clip_method=path|plain` and
    `clip_text=false|path|plain`): `clip_text=none|end|path`. `end` cuts
    the end (today's `true`); `path` keeps the file name and drops
    folders from the middle, `FanRust/…/ui/effect_select.gogo`; `none`,
    the default, is written only to turn a cut off in a `when`. Open:
    whether `end` shows "…" (today it cuts through a letter, unmarked).
    PENDING - the user's answer, then the build.
  - DECIDED 2026-12-16 (the user: "cut at label's edge. go per this
    discussion"): `end` cuts at the box's edge, no "…".
  - BUILT 2026-12-16: `clip_text=none|end|path` is a word (G0057 for
    `true`: "want none/end/path"); `width=fit` and `height=fit` are gone
    (G0056), and `max_width=fill` on a Row's own axis is refused again
    for every box (G1002). A cut Label with no width word (or `hug`) in a
    Row is as wide as its words and the first to give way; a Row offered
    a width is no wider than it as far as its cut Labels can go; a Row
    that hugs in a Row gives way by its cut Labels; a `repeat` between
    counts as written there; anywhere else a cut Label asks for no width.
    FOUND in the build: `width=fit` in a Row that hugs (`halign=left`)
    was 0 wide, even a short path; the new rule shows it whole. `path`:
    the renderers (gogo-wgpu, TurboDot's CPU frame) shorten a too-long
    path with `gogo_ui::cut_path` before shaping it, its first folder
    and file name kept (`FanRust/…/ui/effect_select.gogo`); `Draw::Text`
    carries the Label's `clip`. The path line: `clip_text=path`, no width
    word. Tests `a_cut_path_keeps_its_file_name`, five in layout_rules
    (a filled Row, a hugging Row, a Row in a Row, a repeat, a Column),
    `fit_is_no_size_and_a_cap_on_a_rows_own_axis_is_refused`,
    `copy_puts_a_files_path_on_the_clipboard` (the path drawn as a
    path), gogo-wgpu's `a_path_cut_as_a_path_draws_its_file_name` (GPU:
    the same pixels as the shorter text written out); twelve red checks
    went red. TurboDot's CPU frame cuts a path the same way, with no test
    of its own. Docs: REFERENCE (a `clip_text=` row, the
    typed keys), gogo-spec, COOKBOOK (a file's path with a button).

- <span style='color:orange'>PENDING</span> **MP28: Storvald draws its own title bar: the tabs and the window's buttons in one row.**
  The user, 2026-12-20: "window titlebar custom painted similar to how
  other tools do it e.g. VS Code or Zed. make sure startup time is same
  or better".
  - BUILT 2026-12-20 (Claude's choices, for review). The window's first
    row holds the tabs, room to move the window by (48 wide at least,
    however many tabs), then minimize, maximize and close; the close
    button turns red under the mouse. Windows still does what it does
    for any window: a drag moves and snaps it, a double click makes it
    as large as its screen, a right click opens its menu, Windows 11
    shows its Snap Layouts over the maximize button, the edges resize
    it, the shadow and the animations stay.
  - Any TurboDot program can have one: `Page::TITLE_BAR` names three
    boxes of its page (`TitleBar { bar, buttons, maximize }`), and the
    buttons ask with `host.platform.minimize_window()`,
    `maximize_or_restore_window()` and `ask_to_close_window()`. No new
    word in gogo. How: COOKBOOK, "How do I draw the window's title bar
    myself?".
  - Mechanism: a window procedure before winit's gives the title bar's
    room to the page and tells Windows what lies under the mouse
    (`crates/turbodot/src/title_bar/on_windows.rs`). Not winit's "no
    decorations": such a window has no shadow and no edges outside of
    its page.
  - The question "Claude is at work, close?" lies over the page alone
    now. The title bar stays usable: a pick of a tab keeps the window
    open, the X pressed again closes it.
  - The start is no slower: [todo-perf.md](todo-perf.md) PF21.
  - Tests: `the_title_bars_free_room_moves_the_window` (0 to 15 more
    tabs), `the_windows_buttons_ask_for_what_they_show`,
    `the_window_asks_before_it_closes_over_a_command`,
    `a_pages_window_buttons_are_gone_under_the_systems_title_bar`,
    `a_pages_own_x_asks_the_pages`; nine red checks went red. In the
    real window, by messages: each place's answer, maximize, restore,
    minimize, close, a start as large as the screen, the window's place
    kept between runs.
  - PENDING - the user's mouse: a drag, a snap at a screen's edge, a
    double click, the right click's menu, the Snap Layouts, the plates
    under the mouse. Not tested: a taskbar that hides itself, a second
    screen of another scale, a finger or a pen.
  - LATER: the same on macOS (the page under the system's three round
    buttons) and Linux.
  - FOUND 2026-12-20 (the user: "right-clicking title and Move, then I move
    with arrow keys, window stops responding or animating on home page"):
    Windows drops a window's ask for a paint when a menu of the window
    closes, ours or its own (Alt+Space). TurboDot's loop then turned without
    rest, a CPU core 100 % busy, and drew nothing more. Not new with the
    title bar: Alt+Space did it before.
  - FIXED 2026-12-20: the loop asks again for a frame that did not come
    within 100 ms (`Loop::ask_again_for_a_lost_frame`), for every window; and
    a window with a page's title bar asks for a paint as its menu closes, so
    Home's stars go on moving while the window is moved with the keys. In
    the real window, by messages, through both menus: about 50 ms of CPU a
    second during and after the move, where it was 1,000. Test
    `a_frame_that_never_came_is_asked_for_again`; one red check went red.
  - BUILT 2026-12-20 (the user: "Home tab - add the storvald icon on the left
    of Home", "home page - add storvald icon there as well next to the
    storvald text"): Storvald's mark (`icon/storvald.svg`, white) at 16 left
    of "Home" on its tab, and at 44 left of "Storvald" on Home, in place of
    the two circles that stood there. PENDING - the user's eyes on them.

- <span style='color:lightgreen'>DONE</span> **MP29: A program Storvald needs and can't find: it says so where it's needed, with a way to get it.**
  The user, 2026-12-20: "if git, claude and other prereqs missing, when
  storvald needs them prompt. let's discuss when that happens".
  What Storvald needs from the PC, and for what:
  - Claude Code (`claude`): to start or go on with a session, in a chat or
    a terminal, and to list the sessions under "Working on". Found on the
    `PATH` or where its installer puts it (`claude_code::find_claude`).
    Today a press says `NO_CLAUDE_NOTE` ("Claude Code is not installed. Get
    it at https://claude.com/claude-code, then try again."), and "Working
    on" stays empty with no word why.
  - Git for Windows: Claude Code on Windows runs its commands in Git's
    `bash.exe`, and does not start without it ("Claude Code on Windows
    requires git-bash"; `CLAUDE_CODE_GIT_BASH_PATH` names another place).
    Git also gets Storvald's sources, and commits what "Offer to Storvald"
    copies into them. Storvald itself starts no `git`.
  - Rust (`cargo`, from rustup): for Local build (UP5, UP14 in
    [todo-updates.md](todo-updates.md)), found as `own_build::cargo` finds
    it. With it, each system's linker: Visual Studio's C++ Build Tools on
    Windows, Xcode's command line tools on macOS, a C compiler and
    `libasound2-dev` on Linux. Today the build fails: "Build failed" in the
    title bar, and with no linker only minutes in.
  PROPOSED (Claude), the moments:
  1. Nothing at a start: no lookup before the first picture.
  2. Where the need lives, once that place shows: "Working on" (Claude
     Code, and Git on Windows), Settings' Updates set to Local build, and
     the project page's link to Local build (Rust and the linker). A lookup
     is a few file checks, well under a millisecond, after the first
     picture; "Working on" knows already, from its list of sessions.
  3. In place of what can't work, not a dialog: one line saying what is
     missing and for what, "Get <program>" (accent, underlined) and "Check
     again". The rest of Storvald works on.
  4. "Get <program>" opens a terminal tab with the program's own install
     command typed, not run: the person reads it and presses Enter. Where
     there is no such command, the program's download page.
  5. "Check again" looks where the installers put programs too: on Windows
     a program keeps the `PATH` it started with, so Storvald doesn't see a
     program installed after it started on the `PATH`.
  - DECIDED 2026-12-20 (the user): "git is prerequisite for storvald use".
    So Git is needed on every system, not only for Claude Code on Windows.
    PROPOSED (Claude): a missing Git says so on Home, once the first
    picture is drawn: it stops all use, not one place.
  - The user, 2026-12-20, of moment 4: "Get git - isn't it better to give the
    command or link to git website? same for claude code or rust". Claude
    agrees, and PROPOSES the link alone in place of moment 4: "Get Git" opens
    the program's own page. A command built into Storvald goes stale and
    differs by system; the page has the right one.
  USER SEES: a press that fails with a line of text, or a list that stays
  empty with no word why.
  DESIGN, confidence medium. Asked 2026-12-20: the moments; a line in
  place or a dialog; the install command typed for them or only a link.
  - DECIDED 2026-12-20 (the user): "go for all", after the line with the link.
  - SHIPPED 2026-12-20 (Claude): `ui/needed_line.gogo` and `src/needed.rs`. A
    look runs on a thread once the window shows (under 6 ms on the user's PC).
    Home says that Git is missing; a project's page Git, else Claude Code, else
    Rust when it is Storvald's own sources with Local build picked; Settings
    Rust, under Updates. "Check again" follows the PC's `PATH` as Windows has
    it now, so a program installed meanwhile is found with no restart. A session
    list that comes takes away the line about Claude Code by itself. Local build
    starts with Rust, and waits for it. Checks: `tests/needed.rs` (three),
    `needed::tests` (two).
  - The linker Rust needs has no line of its own: rustup offers Visual Studio's
    Build Tools on Windows itself, and "Build failed" opens what `cargo` said.

- <span style='color:lightgreen'>DONE</span> **MP30: A page opened from under the title bar stays under it.**
  The user, 2026-12-20: "storvald settings page shows over the top window
  bar. what are best ways to improve the experience in a way that can be
  reused? since window frame is something for turbodot apps".
  What happens: `Nav::go` puts a page over the whole window. The title bar is
  a box of the page under it (`Page::TITLE_BAR`), so it is covered too. While
  Settings or About shows, nothing moves the window, and it has no buttons
  and no tabs. COOKBOOK warns of it ("A page that covers the whole window
  needs a title bar too"): every program with a title bar of its own meets it.
  PROPOSED (Claude):
  - **A, recommended: a `ChildPage` box can keep the pages opened from inside
    it.** The page with the title bar says so once, on its box under the bar
    (`ChildPage content keeps_pages=true`; the word is open). Then
    `host.nav.go(SettingsPage)` from a page in that box opens Settings in the
    box: it slides in under the bar, and Back and Esc go back inside the box.
    Each tab's page keeps its own list of opened pages: another tab picked
    and this one again, and Settings is there as it was. A press on the lit
    tab goes back to the tab's first page, as on phones. The pages' own code
    doesn't change, and with no such box `go` covers the window as today. It
    also fits a phone's bar at the bottom and a player's strip that stays. A
    page of the title bar itself opens one with a call that names the box.
  - With it, a safety net: where a page still covers a title bar, the place
    where the bar was still moves the window, but for what the page has to
    press there.
  - B: the engine keeps the title bar over every page and lays pages out
    under it. Less to build. But a tab stays pressable under a page that
    covers them all, and the engine can't know what that press is to do.
  - C: Settings is a tab of its own, as in VS Code. Works today, for that one
    page of that one program.
  "What changed" (UP14 in [todo-updates.md](todo-updates.md)) opens under the
  title bar already: the page with the tabs shows it in its own box, which
  has one page to go back from.
  - DECIDED 2026-12-20 (the user): "yes, build the fix, then the title bar":
    way A.
  - SHIPPED 2026-12-20 (Claude), the word is `open_pages_inside=true`. It
    counts for each page inside the box, however deep; an overlay
    (`PageKind::Overlay`) covers the window all the same. A page of the bar
    opens one with `Nav::open_inside`, and `Nav::back_to_first` goes back to
    the tab's first page. The page under an opened one is asleep once that one
    is in place. The safety net too (`Page::TITLE_BAR`). Storvald: Settings,
    About and What changed open in the tab they were opened from, and a
    project opened from Home shows itself. Settings open in two tabs agree.
    Recipe: COOKBOOK, "How do I keep a title bar or a tab bar in reach while
    pages open?". Checks: `crates/storvald/tests/shell.rs`
    (`settings_opens_under_the_title_bar`,
    `settings_open_in_two_tabs_agree`,
    `a_project_opened_again_shows_the_project`,
    `a_page_over_the_title_bar_leaves_the_window_movable`),
    `esc_answers_the_question_before_it_leaves_settings`
    (`tests/terminal.rs`), and six in `examples/tour/src/lib.rs`.

- <span style='color:lightgreen'>DONE</span> **MP31: A `Tabs` says when the picked tab is pressed again.**
  Found with MP30. `on:activate=` on a `Tabs` hears each press on a tab, also
  the one that picks it. A page that goes back to the tab's first page on a
  second press has to tell the two apart: a field set in the handler of
  `on:change=`, read in the one of `on:activate=`, and set back in
  `Page::frame` for a pick by Ctrl+Tab. The tour and Storvald both have those
  lines, and every program with tabs would copy them.
  PROPOSED (Claude): `on:reselect=TabReselected` on a `Tabs`, for a press on
  the tab that is picked already. The handler is then one line:
  `Handler::TabReselected(_) => host.nav.back_to_first(NAMES.content)`.
  - DECIDED 2026-12-20 (the user): "go for all".
  - SHIPPED 2026-12-20 (Claude): `on:reselect=` on a `Tabs` or a `Tab`, before
    `activate`; Enter on the picked tab counts, the second click of a double
    click that picked the tab does not. The tour and Storvald use it, their
    fields are gone. Check: `a_press_on_the_picked_tab_is_told_apart`
    (`crates/gogo-ui/tests/tabs.rs`).

- <span style='color:lightgreen'>DONE</span> **MP32: Ctrl + wheel zooms what is under the mouse.**
  Asked by the user 2026-12-21. The design, its order and what it needs of
  gogo: [todo-zoom.md](todo-zoom.md).
  - DECIDED 2026-12-22 (the user): "build both".
  - SHIPPED 2026-12-22 (Claude): all of ZM1 to ZM5.

- <span style='color:lightgreen'>DONE</span> **MP33: The scroll bar of a strip of tabs lies at its top.**
  The user, 2026-12-21: "I'd like scrollbar on top for the tab bar by
  default. new gogo property? what's the ideal ergo way?" Today it lies at
  the bottom, between a tab and its page. PROPOSED:
  - A `Tabs` has it at the top with no word written. `bar_side=bottom`
    puts it back, `bar_side=top` moves a `Scroll`'s or a `List`'s own
    sideways bar; `left` and `right` say it for the bar that goes down.
  - A word of its own, not `bars=top`: `bars=` says WHEN a bar shows
    (`auto`, `always`, `never`, `reserve`), and `bars=always` at the top
    needs both. `side=` is a Popup's, for the same four words.
  - The title bar's own tabs write `bar_side=bottom`. The upper 5 pixels of
    the window resize it (`TOP_EDGE`), and a strip's bar is 4 high: at the
    top nobody could drag it. In a window as large as its screen it would
    take the presses of a mouse thrown to the screen's upper edge, meant for
    a tab.
  - On a strip, a press on the bar with no drag picks the tab under it: the
    bar lies over the tab, 4 high.
  - Check: the bar's box in both strips; a press without a drag picks the
    tab; a drag scrolls.
  - DECIDED 2026-12-22 (the user): "build both, scrollbar_side=top|...". The
    word is `scrollbar_side=`, not `bar_side=`.
  - SHIPPED 2026-12-22 (Claude): `scrollbar_side=top|bottom|left|right` on a
    `Scroll`, `List`, `Tree`, `Tabs` and `Document`; the room `bars=reserve`
    holds is on the bar's side. A side the box never has a bar at does not
    build (G1023). The bar of a strip with no room of its own drags after 3
    epx; let go before that, it was a press on the tab. Found on the way and
    fixed: a `Scroll` with `allow=both` and room held for its bars stopped
    before the end of its content. Checks: five in
    `crates/gogo-ui/tests/scroll_bars.rs`, from `scrollbar_side_places_a_bar`
    on.

## Questions for the user

- Q1 (MP1): should a gogo Button with no look of its own get a default
  look with a hovered and a pressed state, for every app? Or is the
  wish for Storvald's own Buttons?
  - ANSWERED 2026-12-14 (the user), still open: "not sure yet. I
    assume default gogo button, but I don't want to change FanRust
    apart from having hover/press e.g. new behaviors. existing
    behaviors I'd like to stay". So: a default look may ADD a
    hovered and a pressed look to a Button that writes none, and may
    change nothing a Button shows at rest or already writes. Not
    built; the look itself is not designed.
  - DECIDED 2026-12-17 (the user, asked again with the rule that what
    can be clicked looks it): "Q1 - keep button as-is". A gogo Button
    with no look of its own stays as it is; each app's styles give its
    Buttons their looks.
- Q2 (MP2): where is "Open Existing": a fourth button in the menu, or
  a button over the recent projects?
- Q3 (MP4): which music, carried inside the one file or beside it?
  May TurboDot take a crate that plays sound?
  - ANSWERED 2026-12-14 (the user): the music is
    `assets/music/Storvald - System Active GOOD.mp3` of this
    repository (5.7 MB, not in Git yet). "yes, sound crate ok -
    again as enabled feature flag. something good for games and apps
    and wasm ideally".
- Q4 (MP5): the folder dialog through the `rfd` crate, or through
  Windows' own calls with no new dependency?
  - ANSWERED 2026-12-14 (the user): "something that works
    cross-platform. turbodot will have ability to browse folder/file
    on any platform. new crate OK. enabled by default for now.
    curious - should we start with minimal build and disabled by
    default, or enabled by default?" So: a crate, behind a cargo
    feature of TurboDot that is on by default, for a folder and for
    a file.
- Q5 (MP5): do "New Game" and "New App" make an empty folder for now?
  They "both do the same" today: will they differ later (a template
  each)?
- Q6 (MP10): point 6 ends at "under each .md file in the list/tree
  we'll show". Show what?
  - ANSWERED 2026-12-14 (the user): "we'll show a small control that
    tracks TODO/DONE/LATER/etc values in the markdown with %
    complete. Thus each .md file is immediately usable/visible as
    tracker in the ui".
- Q7 (MP8): "flat list": only the files of the project's own folder,
  or every file under it?
- Q8 (MP12): where do skill updates come from: a GitHub repository,
  storvald.dev, something else?
  - PROPOSED 2026-12-20: GitHub's releases page, as the program's own
    updates ([todo-updates.md](todo-updates.md) UP7).
- Q9 (MP13): are a project's rules files part of the project's Git?
  How should a Claude session get them?
  - ANSWERED 2026-12-15 (the user), the first half: yes, checked into
    the project's repository. The second half has a proposal in MP13.
- Q10 (MP7): can a project open twice (two tabs), and do open tabs
  come back at the next start?
- Q11 (MP2): which picture is Storvald's icon? Home shows two circles
  in its place.
- Q12 (MP25, found 2026-12-16 building the preview's size tools): a
  `Radio` in a `choice` needs a name (the name is its pick), and a
  named Radio also reports its own press. So this toolbar:
  ```gogo
  choice size value=fill, on:change=SizePicked {
      Radio fill .ToolPick { Label text="Fill" }
      Radio phone .ToolPick { Label text="Phone" }
  }
  ```
  makes the page's code take `Handler::SizePicked(Size)` AND
  `Handler::Fill`, `Handler::Phone`: one line per Radio that does
  nothing (`preview_page.rs` has it). Claude proposes: a Radio in a
  choice reports its press only when it writes `on:activate=`; the
  choice's change is its voice. FanRust's settings page uses those
  presses today (`btnSaveDefault`, `btnSaveCustom` save the place
  they name), and would take `Handler::SaveLocation(pick)` in their
  place. Not built: a change of the language, for the user's word.
  - ANSWERED 2026-12-16 (the user): "Do the radio fix and the $value
    fix". So: a Radio in a choice, and a toggle Button that writes
    `on:change=`, report their press only with `on:activate=`; FanRust's
    settings page takes `SaveLocation(pick)`. And a `$value` in a
    placement word (`height=$tall`) follows the theme variant, as one in
    `font_size=` does. PENDING - the build.
    - BUILT 2026-12-16 (not pushed yet): a Radio's name is never a press
      handler (every Radio is in a `choice`, G0069), nor is the name of
      a Button that writes `on:change=`; Storvald's preview, the tour and
      the widgets example lost their empty arms; FanRust's settings page
      saves the place on the choice's pick (a tap on the place already
      picked no longer saves it again). A size, a margin, a min or max
      length from a `$value` follows the theme variant (REFERENCE said it
      read the defaults only). Tests: `a_buttons_and_a_radios_change_
      names_no_handler`, `a_controls_change_handler_carries_its_value`,
      `a_size_from_a_value_follows_the_theme_variant`; four red checks
      went red.

## Order proposed

1. MP2 with MP1 and MP3's way A: Home, so there is a page to play
   with (MP11, MP19 as it is today).
2. MP5 and MP6: folders and recent projects.
3. The tab control (MP7), then the file list and preview (MP8) with a
   fixed split.
4. The splitter (MP9), then the tree (MP10).
5. MP13, MP12: rules files and skills that update.
6. The rest as their own designs: a shader node (MP3's way C), sound
   (MP4), MP14, MP15, MP17.

## The night of 2026-12-22, in this order

The user's answers before they went to bed: "do 1", "4. small bugs - fix",
"5. do it", "yes pre-release can go without mac", "yes" to FanRust on the
OnePlus, "rebuild the release at the end. going to bed now. If I'm not back,
also build accessibility". What they hold everything to: "performance, easy to
use/read/maintain/write/understand, rust-y ergonomics".

1. `pre-release` publishes without a Mac:
   [todo-updates.md](todo-updates.md) UP2.
   - DONE 2026-12-22.
2. Alt+Left and Alt+Right: [todo-gogo-tools.md](todo-gogo-tools.md) GT67.
   - DONE 2026-12-22.
3. Small bugs: GT57 (a cut text runs into its padding), CL62 (a shell at rest
   counts as at work), PF17 (what is left of the zoom's cost).
   - DONE 2026-12-22.
4. The chat: CL67 (which Claude, how full its memory is), CL66 (a picture
   pasted into a message).
   - PENDING - the user's eyes. Built 2026-12-22.
5. The docs of the word you are on, GT18: the design alone, for the user to
   read.
   - PENDING - the user's answers to GQ1 to GQ4. Written 2026-12-22.
6. Accessibility with AccessKit:
   [todo-accessibility.md](todo-accessibility.md).
   - PENDING - a person with a screen reader. Built 2026-12-22.
7. FanRust moves to this Storvald and goes on the OnePlus.
   - DONE 2026-12-22: at `597a43d` (FanRust's D354).
8. The release build of Storvald (the user closed theirs).
   - DONE 2026-12-22.

Not asked for: GT68 and GT69 (more Ctrl+click), and the fix of GT76 (the user
asked for the explanation).

## The day of 2026-12-22, in this order

The user, after reading the night's report: "yes to all four docs choices, and
fix the dropdown list bug", then five more.

1. A DropDown in the "…" list: [todo-gogo-tools.md](todo-gogo-tools.md) GT76.
2. The caret's line marked: GT78.
3. A new session starts at once: [todo-claude.md](todo-claude.md) CL68.
4. The line under the message: CL70.
5. Picture files pasted, dropped, shown large: CL69.
6. Tab reaches a link in a sentence, a new reply is read out:
   [todo-accessibility.md](todo-accessibility.md) AX8, AX9.
7. The docs of the word you are on: GT18.
   - PENDING - the user's eyes. Built 2026-12-22, with a "Docs" button that is
     on at first. A text that is only read scrolls with the keyboard now (AX10).

Then, the same day, from the user:

8. The older cards in plain words: GT80.
   - DONE 2026-12-22.
9. The right-click menu in a text, with "Go to definition": GT79.
   - PENDING - the user's hands on it. Built 2026-12-22.
10. No "starts a line" in the docs: GT82.
    - DONE 2026-12-22.
11. The line you come to is lit, not selected: GT81.
    - DONE 2026-12-22.
12. The line under the message in a session at rest: CL71.
    - PENDING - the user's hands on it. Built 2026-12-22.
13. That line as a toolbar: CL72.
    - PENDING - the user's hands on it. Built 2026-12-22.
14. The On | Off switch: only "On" in the accent color ("For the on/off switch
    controls - I want only the On state to be accent color, easier to scan"):
    UP2's switch, in the title bar, Home, Settings and the chat.
    - DONE 2026-12-22: on "Off" its plate is gray.
15. A home page for the docs, and pinning, as the Godot addon had them: GT84.
    - DONE 2026-12-22, tried by the user: "tried 1-6, all look good".
16. The docs' head says what a name is: "Pill widget", not "Pill of this
    project" ("For widgets, show e.g. "Pill widget" instead of "Pill of this
    project""): GT85.
    - DONE 2026-12-22.
17. "Stop" beside each agent under "Agents" ("Yes add stop button"): CL73.
    - DONE 2026-12-22, tried by the user: "tried 1-6, all look good".
18. Claude sees the `.gogo` pages it makes, only when asked for: "Do the
    ability to see gogo pages from claude. Lets make sure it's if requested
    not always on to potentially save tokens": todo-ai-dev.md AD8, AD9.
    - DONE 2026-12-22, tried by the user: "tried 1-6, all look good".
19. "Move fanrust to today's turbodot and install on oneplus": SV172.
    - DONE 2026-12-22: FanRust builds Storvald `5b4d556` (its D355); on the
      OnePlus frames, start and library size as before.
20. Ctrl+click on a handler goes to its Rust line ("3. Yes"): GT68.
    - DONE 2026-12-22, tried by the user: "tried 1-6, all look good".
21. "Narrator - tried sounds good": AX5, AX6, AX9, MP34 on Windows.
    - DONE 2026-12-22.
22. Rules and facts at three levels: "I thought that's working already?" It
    is: MP13.
    - DONE 2026-12-22: the row said otherwise.
23. "The how do I .. - I want on back to return to the same place that I left,
    not to top of old doc": todo-gogo-tools.md GT86.
    - PENDING - the user's hands on it. Built 2026-12-22.
24. "Also have Ctrl+F search in docs pane": GT87.
    - PENDING - the user's hands on it. Built 2026-12-22.
25. "Issue - clicking line X and then quicly clicking line Y registers it as
    double-click incorrectly. Is this gogo logic?": GT88. It was.
    - DONE 2026-12-22.
26. "audit things like app auto-upadte and others that can be part of gogo or
    turbodot if not already to enable similar experiences for other apps, not
    just storvald and report": the report first, nothing moved before the user
    has read it: [todo-for-every-app.md](todo-for-every-app.md).
    - DONE 2026-12-22: the report. The user's picks from it are 28 to 30.
27. "for queued messages say "queued" and have a remove button": the chat,
    todo-claude.md CL74.
    - PENDING - the user's hands on it. Built 2026-12-22.
28. "yes to small ones": EA2 (a note after a crash), EA3 (settings whole or
    not at all), EA6 (arrows and signs), and "Build EA11, EA12, EA13": zoom
    levels, the recycle bin, a page's own waker.
    - DONE 2026-12-22, each with what it became in
      [todo-for-every-app.md](todo-for-every-app.md).
29. "do this too: Auto-update, with restart, "What changed" and going back":
    EA1, UP15.
    - DONE 2026-12-22.
30. Ctrl+F in the docs looks in every page ("2. yes"): GT89.
    - PENDING - the user's hands on it. Built 2026-12-22.
31. gogo's own widgets with no `uses`, as `Tree` ("yes, no uses like Tree"):
    EA5.
    - DONE 2026-12-22.
32. "I think this gogo should compile but does not": a `Run` in a widget's text:
    todo-gogo-tools.md GT90.
    - DONE 2026-12-22.
33. Storvald says at its next start that it crashed ("1 yes"): EA16.
    - DONE 2026-12-22.
34. "Repeat the new game new app discussion so far": todo-ai-dev.md AD13, the
    proposal of 2026-12-22.
    - DONE 2026-12-23: the user's go ("build as described"). What is left is in
      AD13.
    - 2026-12-23: "1. yes", with a page for each, five choices and a recipe;
      and app updates "Part of new apps by default". AD13 has the words and the
      new proposal.
35. "FindHeard , ZoomFollower-> what is it? other names look OK".
    - Asked: the user's go on `FindBarEvent` (its `Went` becomes `Moved`)
      and `PageZoom` (its `follow` becomes `apply`). Proposed 2026-12-23.
    - The user, 2026-12-23: "rename the two names as you suggest".
    - DONE 2026-12-23.
36. New Game and New App after the user's first try: Storvald gets the template,
    the signing keys' folder is remembered, Escape in the folder dialog,
    its title, larger fields, Svelte + TypeScript: todo-ai-dev.md AD13.
    - PENDING - the user's hands on it. Built 2026-12-23.
