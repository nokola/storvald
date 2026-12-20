# Updates and hot reload — Storvald changes itself while you use it (2026-12-20)

Why this file exists: the user, 2026-12-20: "discuss auto-update use case.
goals : quick update, easy. No cost for me ideally (e.g. github .exe or .zip
storage). No startup cost - after first draw check and not every start. I'd
like to soon have a system where I run storvald.exe and use it to develop
itself, make updates, it gets auto-built or published on github, then I get the
update etc. Let's design befoer implementing. how does vs code/claude update
in-place? also auto-update for skills, perhaps while storvald is running." And:
"how can I run storvald.exe, have hot reload so I can test, auto-update as well
and stuff. note: anything goes, including things like developing a rust
interpreter and so on".

How it was produced: on 2026-12-20 by looking at how VS Code and Claude Code lie
on a Windows PC after their updates, reading GitHub's, Microsoft's, SignPath's
and `subsecond`'s docs, and trying on Windows what the swap in UP3 needs.
Nothing of Storvald's own was built. Every point is PROPOSED by Claude until a
line says the user decided it.

Sources of truth: [todo-storvald-masterplan.md](todo-storvald-masterplan.md)
MP11 (live `.gogo`), MP12 (one file, skills that update), MP14 (Rinko), MP17
(tools as wasm), MP18 (signing) and Q8; [todo-ai-dev.md](todo-ai-dev.md) AD26;
[TODO-main.md](TODO-main.md), "System skills".

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## The idea in short

Storvald starts in less than a tenth of a second and opens as it was left. So a
restart can feel like a hot reload, for every change to the Rust code, if two
things are added: the new program takes the old one's place by itself, and the
terminals and Claude's sessions outlive the window. One road then serves both
the person who changes Storvald and everyone who only gets its updates:

| What changed | How it gets into the running Storvald | How long |
|---|---|---|
| a `.gogo` file, an icon, a skill, a rule | it is read again, nothing restarts | at once |
| Rust code, on your own PC | Storvald builds itself and restarts | 8 to 26 s for the build (UP5), then 0.1 s |
| a new version from GitHub | it downloads in the background; a press on "Restart to update", or the next start | 0.1 s |

**What works today**, with nothing built: start your `storvald.exe`, open
Storvald's repository in it, and run `cargo run -p storvald` in one of its
terminals. A second Storvald opens, a debug build that follows the files in
`crates/storvald/ui/`: a saved color, size or place shows in it at once.
Two things to know: both read and write the same settings, so the one closed
last wins; and a box added to a page, or a change in Rust, needs the second one
started again.

## Overview

| Title | Pri | Status | Class | If left as-is (what the user hits) |
|---|---|---|---|---|
| UP1: How VS Code, Claude Code and Zed update in place | DOC | <span style='color:lightgreen'>DONE</span> read and looked at 2026-12-20 | DOC | — |
| UP2: GitHub builds and publishes each green push | P1 | <span style='color:red'>TODO</span> PROPOSED | DESIGN | a new version is built by hand and copied by hand |
| UP3: The new program takes the old one's place, and Storvald restarts as it was left | P1 | <span style='color:red'>TODO</span> PROPOSED | DESIGN | a build fails while Storvald runs: its file is in use |
| UP4: Look for an update after the first picture, a few times a day | P1 | <span style='color:red'>TODO</span> PROPOSED | DESIGN | nobody hears of a new version |
| UP5: Storvald builds itself, and restarts or opens beside | P1 | <span style='color:red'>TODO</span> PROPOSED | DESIGN | close Storvald, build in another program, start it again |
| UP6: Terminals and Claude's sessions outlive the window | P1 | <span style='color:red'>TODO</span> PROPOSED | DESIGN | a restart ends the very Claude that made the change |
| UP7: Skills and rules update by themselves, while Storvald runs | P2 | <span style='color:red'>TODO</span> PROPOSED | DESIGN | a better skill waits for a new program |
| UP8: Every `.gogo` change shows live, in the released program too | P2 | <span style='color:red'>TODO</span> PROPOSED | DESIGN | a button added to a page needs a build |
| UP9: Nobody else can send you an update, and a bad one can be undone | P1 | <span style='color:red'>TODO</span> PROPOSED | DESIGN | who takes over the download runs a program on every PC |
| UP10: Rust that changes with no restart: the ways, and why not now | P3 | <span style='color:orange'>LATER</span> PROPOSED | DESIGN | a change to Rust code costs the seconds of a build |
| UP11: The order to build it in | P1 | <span style='color:red'>TODO</span> PROPOSED | DESIGN | — |
| UP12: Questions for the user | P1 | <span style='color:red'>TODO</span> open | DESIGN | — |
| UP13: The user's two flows: Storvald changes itself live, others press "Update" | P1 | <span style='color:red'>TODO</span> asked 2026-12-20, answered PROPOSED | DESIGN | — |

## The points

- DOC · <span style='color:lightgreen'>DONE</span> · **UP1: How VS Code, Claude Code and Zed update in place.**
  All three do the slow part while you work, and the swap in a moment.
  - **VS Code** (seen on a PC): `Code.exe`, and beside it a folder named by
    the version's commit that holds nearly all the rest. An update is put in a
    folder of its own while the old version runs, and the restart starts that
    one. A press on "Restart to update" is what the person does.
  - **Claude Code** (seen on a PC): `claude.exe`, and a folder `versions` with
    the last three programs, whole. An update downloads a fourth, then puts a
    copy of it in the place of `claude.exe`. The sessions that run go on with
    the old one; the next start is the new one. Its users report the weak spot:
    the old file was renamed, the new one never came, and there was no `claude`
    any more ([54639](https://github.com/anthropics/claude-code/issues/54639)).
  - **Zed** on Windows: it downloads while it runs, and a second small program
    replaces the files once Zed has ended
    ([the commit](https://git.secluded.site/zed/commit/1d9915f88ac91bbfaf26f00efd8a8841d9cde44e)).
  What fits Storvald is Claude Code's way: Storvald is one file too. Its weak
  spot is closed by one call of Windows (UP3).

- P1 · <span style='color:red'>TODO</span> · **UP2: GitHub builds and publishes each green push.**
  A new workflow, `release.yml`. Once a push to main has passed its tests,
  GitHub builds `storvald.exe` (and the macOS and Linux programs), zips it
  (18 MB; the program is 36 MB), and puts it on the repository's releases page
  with a small file, `latest.json`: the version, the commit, what changed, and
  for each system the file's name, size, SHA-256 and signature.
  - **Two channels.** `edge`: every green push, for who develops Storvald.
    `stable`: when the user says so, for everyone else. Each channel is one
    address that never changes
    (`github.com/nokola/storvald/releases/download/edge/latest.json`).
  - **Cost: none.** GitHub's docs: "The use of standard GitHub-hosted runners is
    free: In public repositories", and of releases "There is no limit on the
    total size of a release, nor bandwidth usage", with each file under 2 GB.
  - **Its time**: the tests and the build run side by side, so an update is
    there when the last test has passed: 17 minutes after a push on 2026-12-20
    (Windows' tests; Linux' take 8). Too slow to try a change with: that is
    UP5's part. It is for your other PCs and other people.
  USER SEES: a push, and about 20 minutes later every Storvald can have it.
  Check: a push with a failing test publishes nothing.
  DESIGN, confidence high.

- P1 · <span style='color:red'>TODO</span> · **UP3: The new program takes the old one's place, and Storvald restarts as it was left.**
  One way to do it, whoever made the new program: GitHub (UP4) or your own
  build (UP5).
  1. The new program lies beside the old one, `storvald.new.exe`, checked
     against its SHA-256 and signature (a download) or just built.
  2. It is run once with `--check`: it opens its data, lays out its first page
     with no window, says its version and ends. A program that cannot start
     never takes the place of one that can.
  3. `ReplaceFileW` puts it in the place of `storvald.exe` and keeps the old
     one as `storvald.old.exe`, in one call. Tried on 2026-12-20: Windows
     refuses to write over a program that runs, and replaces it this way; the
     old one runs on, and its file can be deleted once it has ended. If it
     fails half way, which Windows says, the program that runs puts the old
     file back. macOS and Linux do it with a rename.
  4. "Restart to update" in the title bar, at the left of the window's buttons.
     A press starts the new program, which shows the same tabs, files, typed
     text and panes at the same place. Nothing restarts by itself. Who never
     presses gets the new version at the next start.
  5. The new program deletes `storvald.old.exe` a day after its first start. Until
     then Settings has "Go back to the version before".
  No installer, no helper program, no rights of an administrator. A folder
  Storvald may not write in: it says so, and offers to move itself to your own
  programs' folder.
  USER SEES: a small button; a press; the window is there again as it was.
  Check: with stand-in programs: the swap while one runs, a new program whose
  `--check` fails, a folder that cannot be written in.
  DESIGN, confidence high.

- P1 · <span style='color:red'>TODO</span> · **UP4: Look for an update after the first picture, a few times a day.**
  Nothing of it runs before the window is drawn and at rest: not even the file
  that says when Storvald looked last. Then, when six hours have passed since
  the last look, one small download (`latest.json`, under 2 KB), also in a
  window that stays open for days. A newer version is downloaded at once, on a
  thread, and swapped in (UP3).
  - It is a plain download, not GitHub's API, which allows 60 questions an hour
    from one address. With no network it stays silent and looks later.
  - No new crate: TurboDot has a web client already (`web_pictures`).
  - Settings: "Updates: install them / only tell me / off", and the channel.
  USER SEES: no difference at a start.
  Check: the start's time in turns, with and without (`scripts/start-times.ps1`);
  a test that nothing is read or sent before the first picture.
  DESIGN, confidence high.

- P1 · <span style='color:red'>TODO</span> · **UP5: Storvald builds itself, and restarts or opens beside.**
  With Storvald's own sources open as a project, Storvald knows them for its
  own, and its title bar has "Build and restart": `cargo build` into a target
  folder of its own, so it never meets the build of a terminal or an editor,
  then UP3's swap. An error shows as a link to its line. Claude can ask for it
  too, so "change it, build it, show me" is one message.
  - **"Open beside"** is the same build in a second window, on a copy of
    Storvald's data. The Storvald you work in stays as it is, so a change that
    breaks it never costs you your editor. Looks good? "Build and restart".
  - **How long the build takes** (measured 2026-12-20 on the user's PC: one
    line changed, the middle of three builds):

    | One line changed in | `--release`, as today | the same with `incremental = true` | a debug build |
    |---|---|---|---|
    | Storvald's own code | 21 s | 8 s | 8 s |
    | TurboDot | 25 s | 10 s | 10 s |
    | gogo | 49 s | 26 s | 14 s |

    So the button builds with a profile of its own, `release` with
    `incremental = true`: the fast program, in a debug build's time. About 3 of
    those seconds are the linking. GitHub goes on building with `--release`.
  A program built this way does not take GitHub's updates until you say so: they
  would replace your change.
  USER SEES: a press, the build's seconds, the window as it was with the change
  in it.
  DESIGN, confidence high.

- P1 · <span style='color:red'>TODO</span> · **UP6: Terminals and Claude's sessions outlive the window.**
  The gap in "Storvald develops itself": the Claude that changes Storvald runs
  inside it. Today a restart ends every terminal and every chat; their text
  comes back, the programs do not, and a build or a turn of Claude's is lost
  half way.
  PROPOSED: the programs run under a second, small process, the **keeper**: the
  same `storvald.exe`, started as `storvald --keeper` with the first terminal or
  chat. It holds the consoles and the `claude`s and their last output. The
  window talks to it over a pipe, as it talks to its own threads today. A window
  that closes for an update leaves the keeper; the new one finds it and goes on
  with the same terminals, in the middle of a line. A window closed for good
  ends the keeper too, after today's question. `tmux` works this way.
  - Its costs: one more process while a terminal or a chat is open (a few MB),
    and each letter through a pipe. A start with none open starts no keeper.
  - The keeper stays the old program until its last session ends, so what the
    two say to each other needs a version of its own.
  USER SEES: Claude says "built, restarting", the window blinks, and Claude goes
  on talking.
  Check: a program in a terminal that counts, a restart, no number missing.
  DESIGN, confidence medium: the largest piece here, and the one that makes the
  rest worth it.

- P2 · <span style='color:red'>TODO</span> · **UP7: Skills and rules update by themselves, while Storvald runs.**
  They are files, so they need no new program. `latest.json` names their own
  version; a change under `crates/storvald/system/` publishes them alone, with no
  build and no wait for the program's tests.
  - **Which one counts**: the person's own, else the updated one in Storvald's
    data folder, else the one in the program (MP12's order).
  - **When**: downloaded and shown at once; a Claude session gets them when it
    starts, not in its middle. That is the user's own rule: "Updates take effect
    at the start of a session, not in the middle of one."
  - **What the person sees**: "2 skills updated" under "Skills & rules", with the
    lines that changed, and "Take the version before". Also the user's: "A
    visible note of what changed", "One step back".
  - A skill tells an AI what to do on a person's PC. It is signed and checked as
    a program is (UP9).
  DESIGN, confidence high.

- P2 · <span style='color:red'>TODO</span> · **UP8: Every `.gogo` change shows live, in the released program too.**
  Today a debug build run from the repository follows its pages' files, and only
  a changed look or place: a box added or removed needs a build (MP11).
  PROPOSED:
  - the released program can follow them too, once "Build and restart"'s project
    is open, at no cost to a start that does not;
  - a box added, removed or moved shows at once; what its code does comes with
    the next build (UP5). A box the code names that is gone keeps the page as it
    was, and says which name is missing;
  - icons and colors the same way.
  With it nearly all of the work on how Storvald looks needs no build at all.
  DESIGN, confidence high.

- P1 · <span style='color:red'>TODO</span> · **UP9: Nobody else can send you an update, and a bad one can be undone.**
  - **Signed**: `latest.json` is signed with a key of Storvald's own, and the
    program carries the other half. A download that is not signed with it is
    thrown away. SHA-256 alone only tells a broken download from a whole one:
    who can replace the file can replace the sum beside it. The check needs no
    new crate.
  - **Never back**: a version older than the one that runs is refused, unless the
    person asks for it.
  - **Undone**: `--check` before the swap, the old program kept for a day (UP3),
    and a bad version taken off the channel, so nobody else gets it.
  - **Windows' own warnings**: "SmartScreen" asks at a file that a browser
    downloaded, so at the first download, not at an update. Smart App Control,
    on in some Windows 11 PCs, refuses programs it does not know. A certificate
    ends both in time (MP18). Read 2026-12-20: free for open source from the
    SignPath Foundation, whose name is then shown, with each release approved by
    hand, so for `stable` alone; or Microsoft's own, about $10 a month. Not
    needed to begin.
  DESIGN, confidence high.

- P3 · <span style='color:orange'>LATER</span> · **UP10: Rust that changes with no restart: the ways, and why not now.**

  | Way | What you get | What it cannot do | Verdict |
  |---|---|---|---|
  | Build and restart (UP5, UP6) | every change, the real program | the seconds of the build | first |
  | The code in a DLL that is loaded again | the same build's seconds, no restart | a struct that changed breaks the state in memory | no: it saves the 0.1 s alone |
  | `subsecond`, Dioxus' patcher | a changed function runs in the open window in about a second | debug builds only; "currently only patches the 'tip' crate", so nothing in gogo or TurboDot; no changed structs; people report trouble on Windows | a trial later, for trying out code in `crates/storvald` |
  | Parts as WebAssembly modules | loaded and replaced while Storvald runs, from anyone, fenced in | they reach Storvald through an interface alone | yes for tools people share (MP17), not for Storvald's own code |
  | A Rust interpreter (Rinko, MP14) | a change runs at once, with the types it brings | all of Rust is large: generics, traits and macros over the native crates it calls; slow code where a page needs fast | the best end, as its own project: it fits under a page, whose code reaches the rest through `Host` alone |
  | rustc's code through Cranelift | shorter builds, one day run in place | needs nightly Rust; its run-in-place mode is an experiment | try it for the build's speed alone |

  What decides it: the restart is 0.1 s already. All of these save the 8 to 26 s
  of the build and nothing else. A look changed in a `.gogo` file waits for no
  build at all (UP8).
  DESIGN, confidence medium.

- P1 · <span style='color:red'>TODO</span> · **UP11: The order to build it in.**
  1. UP3, the swap and the restart, with UP5, "Build and restart". From here on
     Storvald can be used to change itself.
  2. UP6, the keeper: a restart stops no Claude.
  3. UP2, UP4 and UP9: GitHub publishes, every Storvald gets it.
  4. UP7, the skills.
  5. UP8, boxes added and removed live.
  Each is useful by itself. UP8 can come first when the work is on looks.

- P1 · <span style='color:red'>TODO</span> · **UP12: Questions for the user.**
  - Q1: Publish by itself at each green push (`edge`), and `stable` when you say
    so? Recommended: yes. It makes GitHub releases in your name with no one
    asking each time.
  - Q2: Does Storvald restart only when you press? Recommended: yes, and the
    next start is the new version anyway.
  - Q3: A second process, the keeper, while a terminal or a chat is open?
    Recommended: yes.
  - Q4: Do other people get updates with no question, with a switch in Settings?
    Recommended: yes, from `stable`.
  - Q5: The order in UP11?
  - DECIDED 2026-12-20 (the user): "go with the keeper process and the restart
    button, and yes to the other questions for build/publish". So Q1 to Q5 are
    yes as recommended: GitHub publishes `edge` at each green push and
    `stable` on the user's word; Storvald restarts only on a press; the keeper
    (UP6); others get `stable` updates with no question, a switch in Settings;
    the order of UP11.

- P1 · <span style='color:red'>TODO</span> · **UP13: The user's two flows: Storvald changes itself live, others press "Update".**
  The user, 2026-12-20: "for the auto-update, I like this user flow: 1. for
  me: run storvald.exe from somewhere. Be able to edit it's gogo files and
  have the same storvald instant update. Possibly even after AI updates,
  storvald reloads 2. for others: get storvald.exe e.g. from github or by
  building rust locally in release. storvald.exe will show "update" button
  with accent color on top-right, similar to VS code etc with instant update
  when selected. do these sound reallistic or not really? issues/concerns?"
  Answered 2026-12-20 (Claude): both are realistic; nearly all of it is
  UP2 to UP9 already.
  - DECIDED 2026-12-20 (the user): the keeper (UP6), and a restart button that
    waits for a press after a build of Claude's, not a restart by itself.
  - **Flow 1, `.gogo` files.** A debug build already follows its pages'
    files (`Reloader`, on only with `debug_assertions`). A program knows the
    folder it was built from (`Built::folder`), so a release `storvald.exe`
    built on this PC can follow it too, from wherever it runs; a downloaded
    one has no such folder and follows nothing. An AI's save is a save: it
    shows at once. A box added or removed is UP8; a change to Rust still
    needs a build and a restart (UP5).
  - **Flow 1, Rust.** "Build and restart" (UP5): 8 to 26 s for the build,
    0.1 s for the restart. By itself after each change of the AI is
    PROPOSED against: a restart in the middle of a sentence. Rather: the
    button turns into "Restart: 3 changes built" and waits for a press, or
    for the AI's turn to end.
  - **Flow 2.** UP2 to UP4 and UP9, with the button in the title bar left
    of the window's buttons, in the accent color. "Instant": downloaded and
    checked beforehand, so the press costs the 0.1 s restart.
  - Concerns, PROPOSED:
    - A Claude that works inside Storvald ends with a restart: Storvald's
      programs end with it (a job object). Either the keeper (UP6), or the
      button asks first, as the window's X does (`at_work`).
    - Your daily `storvald.exe` should not run from `target\release`: while
      it runs, every release build fails there (the file is in use). It
      lives in a folder of its own (`%LOCALAPPDATA%\Programs\Storvald`),
      and "Build and restart" builds elsewhere and swaps it in (UP3).
    - A page that compiles but breaks the window (the title bar gone, an
      empty page) leaves no way to fix it from inside. A key that goes back
      to the pages the program carries, and "Open beside" (UP5) for trying.
    - A program built from source by someone else: GitHub's update would
      throw away their changes. Updates are offered to GitHub's own builds
      alone (a mark the workflow builds in); a build from source says
      nothing, or "newer commits on GitHub".
    - A newer version's files read by an older one, after "Go back": every
      file Storvald keeps is read as `last_look` is, forgetting what it does
      not know rather than losing the rest.
    - Not free everywhere: an unsigned program downloaded on Windows meets
      SmartScreen once, and Smart App Control refuses it on PCs where it is
      on; macOS refuses a downloaded program that Apple did not check, and
      that check costs a paid account (MP18).

## Draft for the docs: how Storvald updates itself

Written 2026-12-20 from the decisions in UP12 and UP13, for the docs of the
day it is built. Nothing of it is built yet.

Storvald is one file, `storvald.exe`. You can bring it up to date in three
ways: take a new version from GitHub, build your own from Storvald's
sources, or change one of its pages and see the change at once.

### Keep storvald.exe in a folder of its own

Put `storvald.exe` where you can write, such as
`%LOCALAPPDATA%\Programs\Storvald`. Storvald replaces its own file when it
updates. If it runs from a folder it cannot write to, it tells you so and
offers to move itself.

### Get the new version from GitHub

Each time a push to Storvald's `main` passes its tests, GitHub builds
Storvald and puts it on the repository's releases page. You can follow one
of two channels:

- **Stable**: the versions the maintainer marks as ready. This is the
  default.
- **Edge**: every push that passes its tests, about 20 minutes after it.

A few seconds after its window shows, at most once every six hours,
Storvald looks for a new version. It downloads one in the background and
checks its signature. Then an **Update** button shows in the title bar,
left of the window's buttons.

Press **Update** when it suits you. Storvald restarts in about a tenth of a
second and opens as you left it: your tabs, your files, what you typed and
did not save. Your terminals and your Claude sessions go on where they
were. If you never press it, your next start is the new version.

You can change this in Settings, under Updates:

- install updates, only tell you of them, or never look;
- Stable or Edge;
- go back to the version before, for a day after an update.

### Build Storvald yourself

Open Storvald's repository as a project. Storvald knows its own sources,
and its title bar gets two buttons:

- **Build and restart** builds Storvald (8 to 26 seconds after a small
  change), checks that the new program starts, puts it in the place of the
  one that runs, and restarts.
- **Open beside** builds it too, but opens it in a second window, on a copy
  of your data. The Storvald you work in stays as it is, so a change that
  breaks something never costs you your editor.

Storvald builds in a folder of its own, so a build in one of your
terminals is never blocked by the program that runs. If the build fails,
you see its errors with a link to each line, and nothing restarts.

You can ask Claude to do it too: "change the tab's color, build it, show
me". When Claude has built a change, the button says so ("Restart: 3
changes built"). Storvald restarts when you press it, never in the middle
of your work.

A Storvald you built yourself takes no updates from GitHub: they would
replace your changes.

### Change a page and see it at once

With Storvald's repository open, save any `.gogo` file in
`crates/storvald/ui/`, yourself or through Claude. The Storvald that runs
shows the change at once, with no build. If the file has an error, Storvald
keeps the page as it was and shows you the error.

A change to Rust code needs **Build and restart**.

If a change leaves you without a way to fix it (the title bar is gone, a
page is empty), press a key to go back to the pages built into the program.
(Which key: to be decided.)

### Your terminals and Claude sessions outlive a restart

With your first terminal or Claude session, Storvald starts a small second
process, the keeper. It holds your terminals and Claude's sessions. When
Storvald restarts, for an update or a build, the new window finds the keeper
and goes on with every terminal, in the middle of a line. When you close
Storvald for good, it asks first if something is at work, as it does today,
and the keeper ends with it.

### Skills and rules update on their own

Storvald's own skills and rules update in the background, with no restart.
A Claude session gets them when it starts, never in the middle of one. Under
"Skills & rules" you can see what changed, and take the version before.

### What you can do now

- Press **Update** to take a new version in a tenth of a second.
- Build your own Storvald, and try a change beside the one you work in.
- Change a page and see it at once, by hand or through Claude.
- Restart without losing a terminal or a conversation.
