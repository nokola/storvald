# Live run's pane — its tools, what they do and what they say (2026-12-28)

This file exists because the user decided a row of design points about the
pane of a program that runs live on 2026-12-28, in one long talk, and one of
them is still open. It serves the rule that a design point goes into a
tracker the turn it is said, so it survives a long conversation.

How it was produced: from that talk and a read of the code it changed
(`crates/storvald/src/live_page.rs`, `live_words.rs`, `live_run.rs`,
`crates/turbodot/src/inside/`, `crates/rinko/src/session/as_built.rs`). The
tests ran with a made-up Rinko and with the notes example. NOT run: a real
Rinko, a real update of Storvald, and nothing was seen in the user's own
window by Claude.

Sources of truth it sums up:
[live_page.rs](../crates/storvald/src/live_page.rs),
[live_page.gogo](../crates/storvald/ui/live_page.gogo),
[live_words.rs](../crates/storvald/src/live_words.rs),
[pick_tool.rs](../crates/storvald/src/pick_tool.rs),
[inside.rs](../crates/turbodot/src/inside.rs),
[as_built.rs](../crates/rinko/src/session/as_built.rs),
[program_file.rs](../crates/turbodot/src/updates/program_file.rs).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

PROPOSED in an entry: Claude's suggestion, which the user has not ruled on.

## Overview

| Title | Pri | Status | Class | If left as-is (what the user hits) |
|---|---|---|---|---|
| LP1: Ctrl+click picks nothing while hot reload is off, and the pane does not say why | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | "Debug keys" is lit, the person holds Ctrl over the app and clicks: no outline, no file opens, no word why |
| LP2: Pick for an app without hot reload whose pages follow their files | P2 | <span style='color:orange'>LATER</span> | DESIGN | Pick stays greyed out for every app that runs without hot reload |
| LP8: A greyed-out tool in the list behind "…" lets the words under it show through | P2 | <span style='color:lightgreen'>DONE</span> | DESIGN | Narrow pane, hot reload off, "…" pressed: "Debug keys" lies over the hint of the line under the tools, and both can be read at once |
| LP9: The list behind "…" takes the Toolbar's looks only from the words on its line | P2 | <span style='color:lightgreen'>DONE</span> | DESIGN | A Toolbar whose `background=` is in a style, or changes in a `when`: its row has the plate, its list has none or the old one |
| LP3: Storvald in front after an update was not seen in a real update | P3 | <span style='color:lightgreen'>DONE</span> | DECLARED-NO-CHECK | After "update", Storvald may still open behind another program's window |
| LP10: "Changes will show in a moment" gives no reason, over the app's lower edge | P2 | <span style='color:lightgreen'>DONE</span> | DESIGN | A box over the running app says a change will show in a moment; nothing says what the moment is for |
| LP4: The app's own window is the app as it runs alone | P4 | <span style='color:deepskyblue'>DECIDED</span> | DESIGN | Nothing: recorded so nobody adds Storvald's tools to that window |
| LP5: The line under the tools says of hot reload only what the switch does not | P4 | <span style='color:deepskyblue'>DECIDED</span> | DESIGN | Nothing: recorded |
| LP6: "Debug keys": what Ctrl and Ctrl+P do over the app | P4 | <span style='color:deepskyblue'>DECIDED</span> | DESIGN | Nothing: recorded |
| LP7: "Own window" is a switch, there before the app runs | P4 | <span style='color:deepskyblue'>DECIDED</span> | DESIGN | Nothing: recorded |

## P1 — the person sees it today

- P1 · <span style='color:lightgreen'>DONE</span> · **LP1: Ctrl+click picks nothing while hot reload is off, and the pane does not say why.**
  The user, 2026-12-28: "when hot reload is off, the debug keys don't work -
  why? and let's discuss UI changes, if any, befoer implementing UI to better
  inform".
  Why: Pick asks the running app which box is at a place. The part of
  TurboDot that answers is in its cargo feature `live`
  (`crates/turbodot/src/live/ask.rs:506`, `boxes_text`), which only a
  program that Rinko runs with hot reload has. Without hot reload cargo
  builds the program, and Rinko answers for it "The program runs without
  hot reload, and answers nothing." (`crates/rinko/src/session/as_built.rs:32`).
  So `Look::can_pick` asks for the switch to be on
  (`crates/storvald/src/live_page.rs:124`).
  What the pane does with the switch off: "Pick" is greyed out
  (`live_page.rs:465`), "Tests" too (`:464`), and the hint at the right of
  the line under the tools drops "Ctrl+click pick" and says "Ctrl+P go to
  file" alone (`:477`). "Debug keys" stays lit. Ctrl+P has no such
  condition in the code; Claude did not try it in a run without hot reload.
  USER SEES: "Debug keys" lit, Ctrl held over the app, a click: no outline,
  no file opens. Nothing says that hot reload is what is missing.
  PROPOSED, for the talk: (a) the hint names the reason, such as "Ctrl+P go
  to file. Turn hot reload on to pick with Ctrl+click"; (b) gogo has no
  tooltip, so a greyed-out "Pick" or "Tests" cannot say why without a new
  gogo word; (c) LP2, so that it works.
  Check: a windowless test of the hint's words with the switch off.
  DESIGN, confidence high (cause), the fix is the user's call.
  - DECIDED 2026-12-28 (the user): "do 1, debug keys is unlit if only Ctrl+P
    works."
  - SHIPPED (2026-12-28): with the switch off the hint says "Ctrl+P go to
    file. Turn hot reload on to pick with Ctrl+click", and "Debug keys" is not
    lit and greyed out; its side is kept for when hot reload is on again.
    Ctrl+P is Storvald's as the button was left. Greyed out is Claude's
    choice: a press could not light it. Check:
    `an_app_runs_without_hot_reload_until_it_is_switched_on`
    (`crates/storvald/tests/live.rs`), which also presses Ctrl+P without hot
    reload. Owed: nothing; a tooltip on a greyed-out tool waits for gogo.
  - DECIDED 2026-12-28 (the user), on "Debug keys" greyed out while hot
    reload is off: "debug keys off with hot reload off - ok".

## P2 — narrower reach

- P2 · <span style='color:orange'>LATER</span> · **LP2: Pick for an app without hot reload whose pages follow their files.**
  PROPOSED. An app built with TurboDot's cargo feature `hot-reload`, whose
  pages follow their `.gogo` files, knows the line of each box: it is the
  app for which the pane says "Hot reloading for Gogo UI only" (LP5). It
  could answer "which box is here" over the connection it has with Storvald
  (`crates/turbodot/src/inside/message.rs`), with no Rinko between.
  Cost: the code that answers moves out of `live` into what every debug
  build with `hot-reload` carries; one or two new messages; an app without
  `hot-reload` still answers nothing.
  USER SEES today: "Pick" greyed out for every app that runs without hot
  reload.
  Check: the notes example started without hot reload, a click with Pick
  on, the file opens at the line.
  DESIGN, confidence medium: not designed in detail, nothing measured.
  - DECIDED 2026-12-28 (the user), after the proposal was explained: "mark
    later". Told then: the code that answers is written for the type Rinko
    runs (`Program<LiveApp>`), so the main work is to make it serve any app;
    Claude would move Pick to the direct connection with hot reload on too,
    so Storvald has one way to ask.

- P2 · <span style='color:lightgreen'>DONE</span> · **LP8: A greyed-out tool in the list behind "…" lets the words under it show through.**
  A Toolbar with `overflow=more` draws nothing of its own
  (`docs/cards/Toolbar.md`): the tools in its list lie over what is under
  them, each on its own plate. A greyed-out tool is its style at
  `opacity=0.4` (`crates/storvald/ui/look.gogo:68`, `ToolPick`), so what is
  under it shows through. Since 2026-12-28 the line under the pane's tools
  has a hint at its right, where the list opens, and "Debug keys" is greyed
  out while hot reload is off (LP1).
  USER SEES: in a narrow pane with hot reload off, "…" pressed: "Debug keys"
  lies over "Ctrl+P go to file. Turn hot reload on to pick with Ctrl+click",
  and both can be read at once (`target/pictures/live_without_more.png`,
  drawn by `pictures_of_a_run_without_hot_reload`). Before the hint, a
  greyed-out "Tests" in the list lay over the app's picture the same way.
  PROPOSED: the list gets a plate of its own, as a Menu has: a word of gogo's
  Toolbar, so a design round. Or `ToolPick` greys out with colors, not with
  `opacity=`: one line of Storvald's, and the list still has no edge.
  Check: the picture above, looked at.
  DESIGN, confidence high.
  - DECIDED 2026-12-28 (the user): "update the ... overflow to always have
    solid background under so it doesn't run into UI below".
  - SHIPPED (2026-12-28): gogo already gives the list the Toolbar's own
    `background=` (`crates/gogo-ui/src/compile/toolbar.rs`, `LIST_LOOKS`); the
    pane's Toolbar had none, its Row had it. `background=$side` is on the
    Toolbar's line now (`crates/storvald/ui/live_page.gogo`). The preview's
    Toolbar had it already; no other Toolbar of Storvald has a list. Check:
    `pictures_of_a_run_without_hot_reload` compares a drawn pixel of the list
    with one of the Toolbar. Owed, PROPOSED, the user has not ruled: gogo
    still builds a `Toolbar overflow=more` with no `background=`, whose list
    is see-through; a build warning that says so would make it "always".
  - CUT 2026-12-28 (the user): a build error for `overflow=more` with no
    `background=` on the Toolbar's own line was built (`d290f92d`) and taken
    out again the same day: "let's revert the error. it undoes what style
    does. Also if toolbar switches at runtime overflow property, then what?"
    A default plate was turned down before it, from "toolbar is behavior
    only". What is left is LP9.

- P2 · <span style='color:lightgreen'>DONE</span> · **LP9: The list behind "…" takes the Toolbar's looks only from the words on its line.**
  The build copies ten words of the Toolbar's line onto the list's Column
  (`crates/gogo-ui/src/compile/toolbar.rs`, `LIST_LOOKS`: `background`,
  `corner_radius`, the border, the paddings, `spacing`), once, as it builds.
  A `background=` from a style on the Toolbar is not copied; nor does the
  list follow a `when` of the Toolbar or code that sets the word while the
  page runs. `overflow=` itself is refused in a style and in a `when`
  (G7029), but `prop::OVERFLOW` is a word code can set
  (`crates/gogo-ui/src/prop.rs:700`): what a Toolbar built for one way does
  when code sets the other was not tried.
  USER SEES: a Toolbar styled `.Bar` with the background in the style: the
  row on its plate, the list behind "…" with none, so the page shows
  between its tools (as LP8 was).
  PROPOSED, the user has not ruled: (a) the list's Column takes the
  Toolbar's looks as they are resolved, each frame it shows, so a style, a
  `when` and code all reach it; (b) a `template` line for the list, as
  `template More` is for the button, which the writer styles; (c) leave it:
  a Toolbar with no `background=` on its line has a list with no plate.
  Check: a Toolbar with `background=` in a style, its list opened, the
  Column's background read.
  DESIGN, confidence high (read in the code), nothing drawn to show it.
  - DECIDED 2026-12-28 (the user): "do a. it does sound correct that toolbar
    overflow bg should be and behave similar to toolbar's bg. it's still a
    toolbar, just overflowed".
  - SHIPPED (2026-12-28): the list's column takes the Toolbar's ten looks
    (`crates/gogo-ui/src/toolbar.rs`, `is_list_look`) three ways. At rest:
    the Toolbar's built words, its line's and its styles'
    (`compile/toolbar.rs`, `give_list_the_toolbars_looks`). In a `when`: a
    copy on the column that watches what the Toolbar's `when` watches, for a
    `when` in its body, in a style or at the page's top
    (`toolbar_whens_for_lists`). From code: `set_prop`, `set_prop_instant`
    and `clear_prop` on the Toolbar go to the column too
    (`Runtime::toolbar_list_for`). A Toolbar with no `background=` still has
    a list with none: (c) for that case, as the user leaned. Check:
    `the_list_lies_on_the_toolbars_plate` (`crates/gogo-ui/tests/toolbar.rs`),
    seen red with each of the three taken out. The first push (`10a4d124`)
    lost the paddings: a built box holds them in its placement, not among
    its words, so the list's tools lay at its edge. The drawn-pixel check of
    Live run's list caught it; the test now reads the paddings from the
    placement. Owed: an `anim` or a
    `transition` of the Toolbar's look does not reach its list; what a
    Toolbar does when code sets `overflow` was not tried.

- P2 · <span style='color:lightgreen'>DONE</span> · **LP10: "Changes will show in a moment" gives no reason, over the app's lower edge.**
  The user, 2026-12-28: "I see 'Changes will show in a moment' but I don't
  understand why. when does this text appear?"
  When: hot reload is on, the app runs, and Rinko is not ready to put the
  next save into it (`News::ChangesWait(Some(step))`). Three cases: right
  after a start from the build of last time, while Rinko reads the app's
  source (`crates/rinko/src/session/reading.rs`, `read_project`); a change
  that reaches a crate Rinko left out (`left_out.rs`, `wait_for_left_out`);
  cargo asked again after a change of the project's crates (`ask_cargo`).
  Rinko sends what it is at each time; Storvald showed one sentence for all
  but two (`crates/storvald/src/live_words.rs`, `what_waits`), in a box over
  the app's lower edge (`Label waits`).
  USER SEES: the box over the app, with no word of what Storvald waits for.
  PROPOSED: the sentence starts with Rinko's reason.
  Check: `what_a_change_waits_for_says_why_and_stands_apart`.
  DESIGN, confidence high.
  - DECIDED 2026-12-28 (the user): "yes, and show it in status line on top
    instead."
  - SHIPPED (2026-12-28): "Reading your app's source. Changes will show in a
    moment", and so for each step Rinko names; `Label waits` is the first
    thing in the line under the tools (`Row infoLine`), no box over the app.
    Claude's choices: "status line on top" read as that line; all five texts
    of `what_waits` moved, "App not responding. Changes paused until app
    responds" too; in `$ink` where the line's other words are dim; a program
    with no window says it there too, no longer over its output. Checks: the
    test above, and `a_program_shows_in_the_pane_and_hears_the_mouse_and_the_keys`
    for the place (picture `target/pictures/live_waits.png`). Owed: the
    website's picture `website/img/storvald-live.jpg` still shows the box
    over the app.
  - DECIDED 2026-12-28 (the user), on Claude's four choices: "yes, go" for
    the line under the tools, "ok, do it" for the other three. And for the
    crate Rinko left out: "Reading more of the crates your app uses. Changes
    will show in a moment" -> "Reading crates. Changes will show in a
    moment". Built the same day; `READS_LEFT_OUT` moved to `rinko-talk` so
    Storvald names the step by its constant.

## P3 — a check is owed

- P3 · <span style='color:lightgreen'>DONE</span> · **LP3: Storvald in front after an update was not seen in a real update.**
  The user, 2026-12-28: "after I click the self update, storvald restarts
  but does not come to foreground".
  Built: the version that closes starts the new one with the environment
  variable `TURBODOT_RESTART_FOR_UPDATE` (the user's name for it;
  `crates/turbodot/src/updates/program_file.rs:224`, `start_again`); the
  new one notes it, deletes it from its environment so no program it starts
  inherits it (`:253`), and calls `focus_window()` once its window shows
  (`crates/turbodot/src/start.rs`, `open_window`). Windows only.
  A flag on the command line was weighed and not taken: the user, "yes, I
  like the env var".
  USER SEES without it: the new Storvald opens behind the window of another
  program.
  Check owed: the user watches an update from a version that has this to a
  version that has it. By hand: `$env:TURBODOT_RESTART_FOR_UPDATE = 1`, then
  start Storvald and click another window while it starts.
  DECLARED-NO-CHECK: the test covers the mark, not which window is in front.
  - CHECKED 2026-12-28 (the user): "LP3 - works, I tried."

## P4 — decided, recorded

- P4 · <span style='color:deepskyblue'>DECIDED</span> · **LP4: The app's own window is the app as it runs alone.**
  In the pane the app draws into pictures it shares with Storvald and keeps
  Storvald's pace; in its own window it draws to its window at its own pace
  and hears the mouse and the keys from the OS (`crates/turbodot/src/inside.rs`).
  The user, 2026-12-28, on Ctrl+click there: "no need for Ctrl+click in own
  window"; on the window's title, which said "Hot reload: On" for a few
  hours: "remove title change".
  So: no Pick, no outline and no word of Storvald's in that window. To pick,
  turn "Own window" off.
  USER SEES: the app's own title, and every click goes to the app.

- P4 · <span style='color:deepskyblue'>DECIDED</span> · **LP5: The line under the tools says of hot reload only what the switch does not.**
  The user, 2026-12-28: "no need to repeat it in the status line actually.
  It's only useful when it differs from expectations", and for the own
  window: "let's change the message 'Own window: Hot reloading for Gogo UI
  and code' etc etc. no need for Own Window: off".
  Built (`crates/storvald/src/live_words.rs:166`, `hot_reload_note`): in the
  pane, "Hot reloading for Gogo UI only" when the switch is off and the app
  says its pages follow their files (`FromGuest::FollowsPageFiles`); in its
  own window, "Own window: Hot reloading for Gogo UI and code" or "Own
  window: Hot reloading for Gogo UI only"; nothing in every other case.
  The two texts with "only" are Claude's words, from the user's "etc etc".
  Beside the tools, a running app with the switch off says "App is
  running", no longer "Hot reload is off".
  USER SEES: a note at the left of the line, only where it tells something.

- P4 · <span style='color:deepskyblue'>DECIDED</span> · **LP6: "Debug keys": what Ctrl and Ctrl+P do over the app.**
  The user, 2026-12-28: "debug keys toggle in live view ... On the
  right-most side of it with debug on, show 'Ctrl+click pick, Ctrl+P go to
  file' and make them work in that mode. debug keys is on by default."
  On: Ctrl over the app is Pick, also while the app has the keyboard; Ctrl+P
  opens the box to go to a file, and the file opens beside the app. Off: the
  app hears both, and Ctrl never picks.
  The user on the wait after Ctrl: "I want instant." Pick is on in the frame
  after Ctrl goes down, but for 0.2 s after a key typed in a file or in the
  app with the mouse lying where it lay then (`pick_tool.rs`,
  `PICK_AFTER_CTRL_SECS`; `live_page.rs:314`): Ctrl+S outlines nothing.
  USER SEES: the hint at the right of the line under the tools.

- P4 · <span style='color:deepskyblue'>DECIDED</span> · **LP7: "Own window" is a switch, there before the app runs.**
  The user, 2026-12-28: "own window - make it a toggle, not a 'bring back'
  text. Have it always available even if app off so I can choose what to do
  before it starts".
  Built: `LiveLook::runs_in_own_window`, kept between runs, one for every
  project; an app started with it on opens in its own window
  (`LiveRun::start_with`).
  USER SEES: "Own window" lit while on, never greyed out.

## Verified clean

- Ctrl+P while the app has the keyboard and "Debug keys" is on: test
  `debug_keys_hand_ctrl_p_to_storvald` (`crates/storvald/tests/live.rs`),
  with hot reload on.
- The hot reload note's eight cases: `a_program_without_hot_reload_waits_for_a_press`
  (`crates/storvald/src/live_words.rs`), and with the notes example
  `pictures_of_a_run_without_hot_reload`.
- An app started with "Own window" on: `an_app_started_with_own_window_on_opens_there`.
