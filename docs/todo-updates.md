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
| UP2: GitHub builds and publishes each green push | P1 | <span style='color:red'>TODO</span> SHIPPED 2026-12-20, `edge` published, each program in a zip; PENDING `stable` | DESIGN | a new version is built by hand and copied by hand |
| UP3: The new program takes the old one's place, and Storvald restarts as it was left | P1 | <span style='color:red'>TODO</span> SHIPPED 2026-12-20, PENDING in the entry | DESIGN | a build fails while Storvald runs: its file is in use |
| UP4: Look for an update after the first picture, a few times a day | P1 | <span style='color:red'>TODO</span> SHIPPED 2026-12-20, its setting with UP14; PENDING the start's time with a real look | DESIGN | nobody hears of a new version |
| UP5: Storvald builds itself, and restarts or opens beside | P1 | <span style='color:red'>TODO</span> SHIPPED 2026-12-20, a choice since UP14; "Open beside" removed 2026-12-21 (UP17) | DESIGN | close Storvald, build in another program, start it again |
| UP6: Terminals and Claude's sessions outlive the window | P1 | <span style='color:red'>TODO</span> SHIPPED 2026-12-20, PENDING in the entry | DESIGN | a restart ends the very Claude that made the change |
| UP7: Skills and rules update by themselves, while Storvald runs | P2 | <span style='color:red'>TODO</span> SHIPPED 2026-12-20, first set published; PENDING in the entry | DESIGN | a better skill waits for a new program |
| UP8: Every `.gogo` change shows live, in the released program too | P2 | <span style='color:red'>TODO</span> boxes added and removed SHIPPED 2026-12-21; PENDING: a list's row, a new picture | DESIGN | a button added to a page needs a build |
| UP9: Nobody else can send you an update, and a bad one can be undone | P1 | <span style='color:red'>TODO</span> SHIPPED 2026-12-20 (signed, Go back); certificate LATER | DESIGN | who takes over the download runs a program on every PC |
| UP10: Rust that changes with no restart: the ways, and why not now | P3 | <span style='color:orange'>LATER</span> PROPOSED | DESIGN | a change to Rust code costs the seconds of a build |
| UP11: The order to build it in | P1 | <span style='color:red'>TODO</span> PROPOSED | DESIGN | — |
| UP12: Questions for the user | P1 | <span style='color:red'>TODO</span> open | DESIGN | — |
| UP13: The user's two flows: Storvald changes itself live, others press "Update" | P1 | <span style='color:red'>TODO</span> asked 2026-12-20, answered PROPOSED | DESIGN | — |
| UP14: Where updates come from: one choice in Settings, and the title bar says "Local build" | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-20 | DESIGN | opening Storvald's sources to read them starts a 3-minute, 2.5 GB build |
| UP15: Any TurboDot program updates itself as Storvald does | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-22 | DESIGN | a TurboDot game or app is updated by hand, or needs an updater of its own |
| UP16: The rules and skills count 1, 2, 3, and only when one changes | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-20 | DESIGN | rules a person took back return at the next push, with the same text |
| UP17: Auto-build on or off, a Build button, and builds that wait for Claude | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-21 | DESIGN | Storvald builds itself while Claude's own tests run, and each `.gogo` save that shows already starts a build too |
| UP18: Claude publishes the crates, and the user approves each time | P2 | <span style='color:lightgreen'>DONE</span>. Built 2026-12-24 | DESIGN | each new version of TurboDot waits until the user has typed the commands |
| UP19: Windows Defender takes `storvald.exe` for a Trojan and deletes it while it runs | P1 | <span style='color:red'>TODO</span> | - | Storvald is gone from the folder, with everything that ran in it |
| UP20: The test that swaps a running program's file fails now and then | P3 | <span style='color:red'>TODO</span> | SUSPECT | nothing; a test run is red for no change of the code |
| UP22: No way back to the version before, and no `.old.exe` | P1 | <span style='color:orange'>PENDING</span> - the user's try; built 2026-12-31 | DESIGN | after each update a second program, `storvald.old.exe`, stays beside Storvald |
| UP21: Auto-build builds while a session works in the sources | P1 | <span style='color:orange'>PENDING</span> - the user's try; built 2026-12-31 | DESIGN | the user keeps Auto-build off: a build runs beside Claude's own builds and tests |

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
  - SHIPPED (2026-12-20): in `.github/workflows/test.yml`, not a workflow of
    its own: job `build` builds the three programs beside the tests on each
    push to main (`STORVALD_BUILD` = the run's number), and `publish` needs
    every test job, then runs `scripts/publish-release.sh edge <number>`:
    `latest.json` (version, build, commit, each program's size and SHA-256),
    signed, and the release `edge` made again at the push's commit. A build
    older than the one published is not published. `stable.yml`, started by
    hand, makes `edge` the `stable` release as it is. Programs, not zips:
    `storvald-windows-x64.exe`, `storvald-linux-x64`, `storvald-macos-arm64`.
    PENDING - the user adds the secret `STORVALD_UPDATE_KEY` (until then
    `publish` says so and publishes nothing); the first green push watched
    on GitHub.
  - DONE 2026-12-20: the user added the secret (a repository secret). The
    runs that had started before it did not get it, though their jobs ran
    after ("No STORVALD_UPDATE_KEY secret"); the first run started after
    it, `47d29ef`, published `edge` as build 419: the three programs,
    `latest.json`, `system.json` and both signatures, which Claude checked
    against the public half of the key. `stable` failed before it with
    "release not found"; it now says there is no `edge` yet
    (`stable.yml`). PENDING - the user runs `stable` again; a real update
    from `edge` on a PC (with Smart App Control on, Windows may refuse the
    unsigned program: UP9).
  - The user asked, 2026-12-20: "should we publish .zip files instead of
    .exe etc? and have storvald unzip them locally? thoughts and
    pros/cons?" PROPOSED (Claude): keep the program itself for a download by
    hand, and publish a gzip of it beside it for Storvald's own updates
    (`storvald-windows-x64.exe.gz`, its size and SHA-256 in `latest.json`
    too). Measured: 37.0 MB to 18.1 MB with `gzip -9` (48 %). gzip and not
    zip: `flate2` is in the program already (`ureq`'s `gzip`), so nothing
    new is compiled in, and one file needs no archive. The sum is checked
    before the file is unpacked. A zip, or a `.tar.gz`, for the download by
    hand only if a person's download is to keep the program runnable on
    Linux and macOS (a browser drops the right to run it). Asked: go or not.
  - The user asked, 2026-12-20: "if we do just gzip, we could name the file
    storvald.exe. right now it's named storvald-windows-x64.exe. thoughts?"
    PROPOSED (Claude): a gzip alone doesn't give `storvald.exe`. `gunzip`
    names what it unpacks after the `.gz` file, not after the name stored
    inside it, and File Explorer opens a `.zip` on every Windows but a plain
    `.gz` is not on the lists of what it opens. One release holds every
    platform, so its files need different names (Linux and macOS would both
    be `storvald`). An archive gives the plain name inside:
    `storvald-windows-x64.zip` holds `storvald.exe`,
    `storvald-linux-x64.tar.gz` and `storvald-macos-arm64.tar.gz` hold
    `storvald`, still runnable. Storvald's own updates keep a plain gzip,
    named so a person doesn't pick it by mistake: `update-windows-x64.gz`.
    Six program files a release instead of three. Storvald doesn't mind
    what its file is called: an update writes beside the running program
    under that program's name (`update.rs`, `beside`). Asked: go or not.
  - The user asked, 2026-12-20: "why do we need teh update-*.gz instead of
    using teh regular zips/gzips?" PROPOSED (Claude): no need. They only
    kept Storvald from reading a zip or a tar. Storvald unpacks the same
    archive a person downloads instead, after its SHA-256 matches
    `latest.json`: three program files a release. Reading the one file out
    of each is short, with `flate2` already in and no new crate: a zip's
    first entry, a `.tar.gz`'s first file. Change it before the first
    `stable`: an older `edge` build would take an archive for the program
    and refuse it at its start check. Asked: go or not.
  - SHIPPED (2026-12-20; the user: "build the archives now, before
    stable"): each release holds one zip a system, the program alone in it
    under its plain name, still runnable: `storvald.exe` in
    `storvald-windows-x64.zip`, `storvald` in `storvald-linux-x64.zip` and
    `storvald-macos-arm64.zip` (`scripts/zip-program.py`, from
    `scripts/publish-release.sh`). A zip on Linux and macOS too, not a
    `.tar.gz`: as Godot's downloads, and Storvald reads one kind. The list
    names `zips`; an update checks a zip's size and SHA-256, then takes the
    program out (`crates/storvald/src/unzip.rs`, with `flate2`, which `png`
    and `ureq` compiled in already). The program: 37.0 MB, its zip 18.1 MB.
    An `edge` build from before reads no `zips` in the list and takes no
    update: download it again. Checks:
    `unzip::tests::a_program_comes_out_of_its_zip`,
    `unzip::tests::only_a_zip_with_the_program_alone_is_read`,
    `update_check::tests::a_newer_build_is_downloaded_checked_and_waits`
    (serves zips the script made). PENDING - the first `edge` with zips,
    then `stable` (the user ran it on build 419, then deleted it).
  - Build 427 (2026-12-20): the first `edge` with zips, from `887f5149`.
    Checked by Claude from the release: both signatures, the Windows zip's
    size and SHA-256, the one file in it (`storvald.exe`, 36.9 MB, 18.1 MB
    zipped), `set_version` the same as `system.json`'s. Runs 425 and 426
    failed at `publish` after deleting `edge`, so for a while there was no
    release; the reason is in a log only a signed-in person reads, so
    `publish-release.sh` now says why a step failed on the run's page
    (`run`, `149f5b82`). PENDING - `stable`.
  - The user's run of `stable` at 02:14 UTC on 2026-12-21 failed: `gh release
    view edge` said no, and the message hid why. Build 435 published `edge`
    at 02:27. The workflow now says what `gh` said. PENDING - `stable`, run
    again.
  - RENAMED 2026-12-20: the release `edge` is `pre-release`, as Settings calls
    it (the user: "why do we have Prerelease and Edge? aren't those the
    same?"). In the code `UpdatesFrom` alone is left, `Channel` is gone. A
    program with "Early versions" on looks for `edge` still: download it
    again. PENDING - the user deletes the old `edge` release on GitHub once
    `pre-release` is there.
  - Build 437 (2026-12-20), from `c77a3345`: the first `pre-release`, all
    checks green. Checked by Claude from the release: the signature, the
    Windows zip's size and SHA-256, `storvald.exe` alone in it, the
    changelog's sum. PENDING - the old `edge` release deleted.
  - `stable` published for the first time: build 437, run by the user at 03:44
    UTC on 2026-12-21, green.
  - DECIDED 2026-12-22 (the user: "yes pre-release can go without mac"), and
    BUILT: GitHub cancelled the Mac jobs of three pushes in a row, for want of
    a Mac, and published nothing. The Mac's tests and build are jobs of their
    own now (`test-mac`, `build-mac`): cancelled, `publish` goes on without a
    program for macOS; failed, it does not. A Storvald on a Mac says nothing
    and waits for the next one. `stable` refuses a release that has not all
    three. The user deleted the old `edge` release.
  - Build 438 (`7280856e`) deleted `pre-release` and could not make it again
    ("Resource not accessible by integration"): GitHub refuses a workflow a
    release at a commit whose workflow files are not main's, and the next push
    had changed one by then. Runs 425 and 426 fit it too. Fixed 2026-12-20:
    `scripts/make-release.sh`, for `stable` as well, then makes the release at
    main's newest commit, with the same files. Tried with a stand-in for `gh`.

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
  - SHIPPED (2026-12-20): `crates/storvald/src/update.rs`. The new program
    waits as `storvald.new.exe`, checked with `storvald self-check` (named
    so, not `--check`: it makes the pages with no data, lays them out twice
    and prints `storvald <version> starts`; 0.6 s for the first build's
    program). `ReplaceFileW` swaps it in and keeps `storvald.old.exe`, while
    the old one runs; the new file keeps the time it was built. A press on
    **Update** closes the window as its X does (same question while Claude
    or a command is at work: "Update anyway?"), and `main` starts the new
    program once the window has written how it was left. Tests:
    `update::tests` (the OS's `PING.EXE` stands in for a running program;
    one that does not say it starts is refused), `tests/own_build.rs`.
    PENDING - a folder Storvald cannot write in; how long the window is
    gone between the two programs, measured. ("Go back": UP9.)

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
  - SHIPPED (2026-12-20): `crates/storvald/src/update_check.rs`, started at
    TurboDot's `first_frame_drawn` (the GPU's first frame), in a program
    GitHub built and that does not build itself. A thread reads
    `updates.json` (the last look's time) and looks when 6 h have passed,
    and at once after a settings change: `latest.json` and its signature
    from `<repository>/releases/download/<stable|edge>/`, then the program
    for this system, checked, written into the data folder and prepared
    beside the running one (`update`); the title bar shows **Update**. No
    network: it says nothing and looks again later. Settings: **Updates**
    (on) and **Early versions** (`edge`, off), two switches, not three
    choices: nothing installs before a press anyway, so "only tell me" and
    "install them" were the same to the person. Test:
    `update_check::tests::a_newer_build_is_downloaded_checked_and_waits`
    (a server on the test's own PC).
    PENDING - the start's time with a real look, once a release exists.
  - Timed 2026-12-20 (`start_lines`, 4 rounds of 8 starts, turn about), the
    version before the update work (`92f54e3`) against `8187652` with the
    keeper, the look for updates and the rules and skills of UP7: on screen
    with one file 64.0 against 64.3 ms, with five files 96.5 against 95.8,
    with the kept look 62.8 against 63.0 (round medians, averaged). Within
    the 2 ms the rounds spread: a start costs the same.
  - FIXED 2026-12-20 (asked by the user: "stop GitHub updates when own
    sources are open"): a program GitHub built also built itself once its
    sources were open, and both its download and its own build waited in
    `storvald.new.exe`, so Update could swap in the other one than its button
    named. Now the look stops when Storvald's sources open
    (`UpdateCheck::stop`), and does not start once they are. Check:
    `open_sources_stop_updates_from_github`, and the stopped look in
    `a_newer_build_is_downloaded_checked_and_waits`.
  - The user asked, 2026-12-20: "for checking if there's update, how does it
    work today and how to minimize the work?" Today a look downloads four
    files: `system.json` (29 KB) and `latest.json` (0.5 KB), each with its
    signature, each over two new connections: `ureq::get` makes a new client
    for each call, and GitHub sends a release's file from another address.
    30 KB and 8 connections every 6 h, on a thread of its own; nothing at a
    start. PROPOSED (Claude): `latest.json` also names the version of the
    rules and skills, so `system.json` comes only when it is newer
    (`system.yml` then writes and signs `latest.json` again, one at a time
    with `publish`); and one `ureq::Agent` for a look, so its downloads
    share connections. A look that finds nothing new: `latest.json` and its
    signature, 0.6 KB over 2 connections. With UP14, which changes
    `update_check.rs` anyway. Asked: go or not.
  - SHIPPED (2026-12-20; the user: "make the latest version check super
    small. just latest.json and shared connection"): `latest.json` names
    `set_version`, the version of the release's `system.json`. A look reads
    the list and stops there when it names no newer build and no set
    Storvald would take (`Sets::would_take`, which also passes over one the
    person took back); only then the list's signature, and what is newer.
    Read before its signature is checked, a list can only make a look find
    nothing, as one who stops the download can anyway. One `ureq::Agent`
    for the thread, so a look's downloads share connections. A look that
    finds nothing: `latest.json` alone, 0.5 KB, over GitHub's address and
    the one it sends the file from. After a set of its own, `system.yml`
    writes and signs `latest.json` again, in the `publish` group now.
    Check: `update_check::tests::a_newer_build_is_downloaded_checked_and_waits`
    (the files a look asks for, its connections, a list signed with no key
    of Storvald's); 5 red checks went red.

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
  - SHIPPED (2026-12-20): `crates/storvald/src/own_build.rs`, profile
    `release-incremental` in the workspace's `Cargo.toml`. No button to
    build: with Storvald's sources open as a project, a change under
    `crates/` or to the workspace's `Cargo.toml` or `Cargo.lock` is built 2 s
    after the last one, `cargo build --profile release-incremental -p
    storvald --target-dir target`, below normal priority. The profile's own
    folder in `target` keeps it from waiting for a build in a terminal. The
    title bar says "Building…", then **Open beside** and **Update: N changes
    built** (N: the files cargo lists for the program, written after the
    running one was), or **Build failed**, which opens the same build in a
    terminal, its errors with links. A first look at the folder builds only
    sources built before: the first build took 3 min and 2.5 GB.
    **Open beside**: the build in a window of its own, `storvald
    --data-folder <data>\beside\data`, on a copy of the settings and the tabs
    (no terminals); its title bar says "Test window", it never builds
    itself, and a second press ends the one before.
    PENDING - the build's time after a one-line change, measured in
    Storvald; Claude's own words that it built (UP13: "Claude builds
    Storvald").
  - FOUND 2026-12-20 (the user: "I started target/release/storvald.exe but I
    don't see update prompts"): the sources are followed only once their tab
    is picked. Their project's page asks for the watch of its folder, and a
    page is made at its tab's first pick. Storvald opened on Home, with the
    sources' tab beside it: 18 changed files, no "Building…", no **Update**.
    PROPOSED (Claude): once the first picture is drawn, a thread looks for
    Storvald's sources among the open tabs, and the window's own page
    watches them, whichever tab is picked. A start costs nothing. Asked: go
    or not.
  - FIXED 2026-12-20 (the user: "yes, build the fix"), as proposed:
    `AppState::look_for_own_sources` once the window shows and as a project
    opens or closes; the window's page watches the folder, and hears each
    change. Closing the sources' project ends it. Check:
    `the_sources_are_followed_from_home` (a start on Home: the change is
    built, Update shows there).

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
  - SHIPPED (2026-12-20): `crates/storvald/src/keeper.rs` (the keeper),
    `keeper_link.rs` (the window's `Programs`, `KeptPrograms`). The window and
    the keeper talk over a TCP connection on 127.0.0.1, which only a program
    that read the token in `keeper.json` (in the data folder) may use: std
    alone, the same on the three systems. Each program has a key
    (`terminal:<id>`, `chat:<project>|<session>`). The keeper keeps a
    terminal's last 1 MB of output, and a chat's lines since its turn began;
    the window tells it each line it took in (`Heard`), and a note of what the
    lines do not say (Claude at work, words waiting, questions answered). The
    next window hears those lines again (`FromProgram::Again`): what Claude
    does shows again, nothing is written twice, an answered question does not
    ask again, a reply's first words join the rest. A terminal reads its 1 MB
    again, with what the console asked in it left unanswered, then Windows'
    console draws its screen again at the pane's size. **Update** asks
    nothing while programs outlive the restart; the window's X still asks,
    and ends the keeper with every program. A keeper no window comes back to
    ends after 60 s (10 s with no program). A second update while the keeper
    runs from the old file renames that file aside (`storvald.old.1.exe`),
    deleted at a later start. Tests: `tests/keeper.rs` (a real keeper on a
    thread, real programs, two windows one after the other),
    `chat::tests::a_turn_goes_on_through_a_restart`, `update::tests`.
    PENDING - a keeper of another version (`PROTOCOL`) is not reached: its
    programs end 60 s after the update that changes it; two windows on one
    data folder take the keeper from each other; the restart tried by hand
    in the real program.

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
  - SHIPPED (2026-12-20): `scripts/system-set.py` packs `crates/storvald/system`
    into one file, `system.json`, whose version is the commit's time; it is
    signed with the program's key and published into `edge` by
    `.github/workflows/system.yml` at each push that changes it, with no build,
    and by every publish of the program, which keeps a newer set it finds on
    the release (`scripts/publish-system.sh`). `stable` gets it with its copy
    of `edge`. A program GitHub built carries the same number
    (`STORVALD_SET_VERSION`, `system_set::CARRIED_VERSION`); its look for
    updates downloads the set, checks the signature and takes a newer one
    (`system_set::Sets::take`), kept in the data folder's `system-set/` with
    the one before it. Every page reads the set in use (`SETS`): the side pane,
    a session's rules and plugin (a folder of each set, so a session that runs
    keeps its skills), "Offer to Storvald". Under "Skills & rules", System: a
    row "1 rule and 2 skills updated", whose page shows the lines that changed,
    with "Take the version before"; a set taken back never comes again, a newer
    one does. Checks: `a_newer_set_is_taken_kept_and_taken_back`,
    `newer_rules_and_skills_are_checked_and_taken`,
    `rules_taken_from_github_say_what_changed_and_can_be_taken_back`.
    PENDING: a first real publish, once `STORVALD_UPDATE_KEY` is a secret of
    the repository; the folders of old sets' plugins are never deleted (a few
    KB each); a program a person built takes no set, as it takes no program.
  - 2026-12-20: the first real publish is done: `edge` build 419 has
    `system.json` (version 1797811907, 3 rules, 4 skills) and its signature,
    checked. PENDING still: a set taken by a running Storvald from GitHub;
    the plugin folders of old sets.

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
  - SHIPPED (2026-12-20): the first point. With Storvald's sources open, any
    build follows their page files from then on, a release build too: a page
    shows what its file says there at once, and each save
    (`host.files.follow_page_files`, `Program::follow_page_files_in` in
    TurboDot). A start with no sources open reads no page file. Checks:
    `storvalds_page_files_show_as_saved_once_its_sources_are_open`,
    `a_program_follows_a_folder_it_is_handed_while_it_runs`; red checks went
    red. PENDING: a box added, removed or moved (the save is refused, and shows
    after the next Update); a new picture; a save that cannot be shown says why
    only in the console, which a release build has none of. A save of a page
    file also starts a build, since the pages are inside the program: Update
    then offers it, though it shows already.
  - PROPOSED 2026-12-20 (Claude), for the rest, asked of the user: code finds
    a box by its number in the page (`NAMES`), and a row of a list by the
    distance from the row's first box (`RepeatNames::at`); every record the
    runtime keeps of a box is by that number. A box added moves the numbers
    after it.
    - A: a save with boxes added or removed shows at once. gogo maps the
      code's numbers to the new page's by name, and carries every record of
      a box by name; a list's row whose boxes changed keeps the page as it
      was and says so. About a day in `gogo-ui`, in the core FanRust uses
      too; no cost to a page that was never so saved.
    - B: such a save shows after Update, as today, and Storvald says so
      where the person looks ("Box added: shows after Update"), and says why
      a save cannot show, which today goes to a console a release build has
      none of. Small.
    - Recommended: B now, A as its own step: A changes the part of gogo every
      page runs through, for a wait of 8 to 30 s it saves.
    - The user asked of A, 2026-12-20: "what's the implication, pros/cons and
      performance implications? ergonomics?" Answered (Claude): a call from
      code to a box costs one check more (compiled out without the cargo
      feature `hot-reload`, so in no store build), and one look-up in a
      table after such a save; a new button does nothing and a new box stays
      empty until Update; a list whose row changed shows after Update; every
      call of gogo that takes or gives a box goes through the table, so one
      that is missed lands on the wrong box, in a reloaded page alone.
      Storvald's preview of a `.gogo` file shows boxes added already, at
      once, with no data.
    - DECIDED 2026-12-20 (the user): "if it means adding anotehr control
      will require "Update", go with A". It does, so A: a box added,
      removed or moved shows at once in the running window, after UP14.
    - The plan for A, second version (Claude, 2026-12-20), in place of a map
      that every call from code goes through (about 200 of them, where one
      missed lands on the wrong box): **a box keeps its number for as long as
      the page lives.** The saved file is compiled, and each of its boxes gets
      the number the same box has on the page now; a box the page never had
      gets a number after all others, and one that is gone leaves its number
      unused. The names in the code, the rows on screen, a press under way and
      every record the runtime keeps then stay right as they are. It works
      because a page walks its boxes by their links and never by a range of
      numbers, with one exception: the direct children of a box lie side by
      side. On such a page they are a list instead (`Page::children`, and the
      two walks beside it).
      - The same box: by its name; one with no name by its place among the
        children of its parent, of the same kind.
      - Refused, the page stays and says why: a list's row whose boxes changed
        (`RepeatNames::at` adds offsets inside it); a Tab or a Radio written
        before others, which moves their places in the code's enum; a named box
        that has another kind now, or one with rows or picks that is gone (the
        code's calls on it would fail); a changed Dock layout.
      - A named box of another kind that is gone: the code's calls on it do
        nothing.
      - A handler the program has no code for: the box shows, its press does
        nothing until Update.
      - Costs nothing without the cargo feature `hot-reload`; with it one test
        where a box's children are read.
      - Checks: every page of gogo's own tests drawn with its boxes numbered
        in another order, the same picture; a box added before, after and
        around a named one, taken out, moved; what code wrote lands on the same
        box; rows on screen stay; FanRust's tests at the pin.
      - Says why a save cannot show where the person sees it (today a console
        a release build has none of): the title bar's note, B's half.
  - SHIPPED (2026-12-21): A, as planned (`gogo-ui/src/reshape.rs`). A box
    added, removed or moved shows at once and keeps its number; one that comes
    back gets its old number and what code wrote on it. Also allowed: a box of
    one plain kind turned into another (a Column into a Row), a new handler
    name (its press does nothing until Update), a new choice, Tabs or widget
    instance of the page's own. The page keeps the file's order for what reads
    it (`Page::node_in_order`): found by gogo's whole suite run with every
    page's boxes numbered in other orders, where the tools in a toolbar's "…"
    list came in number order, and by reading, where moves and scales of boxes
    inside each other add up in number order. Proved by about 2,900 random
    edits of Storvald's own pages, each shown as a new build of the file draws
    it, box for box and under the mouse. A page that shows a text's tasks now
    takes a save (its Checks used to refuse it). The title bar says why a save
    of Storvald's own page file cannot show: **Error in <file>** opens the file
    at its line; **<file> shows after Update** for a change that needs the
    build (`host.files.page_file_not_shown` in TurboDot). Checks:
    `tests/reshape.rs` (13), `storvalds_page_files_show_as_saved_once_its_sources_are_open`.
    PENDING - a box added to or taken from a list's row (refused: code finds
    a row's parts by their distance from its first box, so each row would need
    a second run of numbers for its new boxes); a new picture (the third point
    above). The preview of a `.gogo` file keeps state only when the boxes are
    the same, as before: it finds lines by box number.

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
  - SHIPPED (2026-12-20): ed25519. The key was made with `openssl` on the
    user's PC, outside every repository; the program carries its public
    half (`update_check::PUBLIC_KEY`), checked with `aws-lc-rs`, which
    rustls already builds. A list signed otherwise, or changed after, is
    refused (test with a list signed by that key, `tests/updates/`); a
    program is taken only with the list's size and SHA-256; only a build
    newer than the running one. **Go back to the version before** in
    Settings puts `storvald.old.exe` back and restarts; that file is kept
    until the next update, not a day (simpler, and always one step back).
    PENDING - a newer build than the one gone back to is offered again at
    the next look; a new key needs a release signed with the old one.
  - The user asked, 2026-12-20: "should we put the .sig signature in the
    .json directly? pros/cons?" PROPOSED (Claude): yes, before the first
    `stable`. The signature as the file's first line, the signed text after
    it: `latest.json` and `system.json` each one file. Every look then
    checks what it reads with one download, where today it reads the list
    unchecked to find nothing new; a list and its signature can't be
    uploaded out of step (`system.yml` uploads them one after the other);
    two files fewer on the release. Not a signature field inside the JSON:
    a signature over JSON needs the same bytes on both sides, which
    `serde_json` and `printf` don't promise. The files' `sed` reads still
    work: the first line holds no `"build"`. Cost: the program's read, both
    publish paths, the test lists signed again; builds 427 and after take
    no update from a release made so. Asked: go or not.
  - The user, 2026-12-20: "what about jsonl?" PROPOSED (Claude): yes,
    better than a bare first line. `latest.jsonl` and `system.jsonl`, two
    lines each: the signed text, then `{"signature":"<base64>"}` over the
    first line's exact bytes. Each line is JSON any tool reads, and the
    name says what the file is. A second signature line is room for a new
    key: a release signed with the old and the new one reaches programs
    that know either (UP9's PENDING). An older `edge` build asks for
    `latest.json`, finds none, and stays as it is. Asked: go or not.
  - The user, 2026-12-20: "let's design some more the json file and wait fo
    my go". PROPOSED (Claude), NOT to build before the go:
    - One signed file, `latest.jsonl`. Line 1 names everything else by its
      name, size and SHA-256: `version`, `build`, `commit`, `programs` (one
      zip a system; `zips` today), `system` (`version`, `name`, `size`,
      `sha256` of the rules and skills; `set_version` today). So the rules
      and skills need no signature of their own: plain JSON, and no
      `system.json.sig` nor `system.jsonl`.
    - Line 2: `{"signature":"<hex>"}` over line 1's bytes, with no line
      end. Hex as the sums are, not base64: nothing new to decode. A
      further line for a second key while a key changes: a program takes
      the list when any line fits its key.
    - The signature is checked before line 1 is read as JSON, at every look.
    - The rules' file is named by its version (`system-1797815792.json`): a
      new one lies beside the old, then the list is replaced, so no look
      sees a list whose file has changed.
    - Fields are only added, never renamed or given another meaning: an
      older program passes over what it doesn't know. A change that can't
      be made so gets a new file name.
    - No channel in it: `stable` copies `edge`'s file as signed, with no
      key. Names, not addresses, for the same reason.
    - Left out until something shows them: the time it was published, what
      changed, the difference from the build before. Each can be added.
    Size, from build 427's: 817 bytes, for 539 and 64 in two files today.
    Asked: one signed file; whether Update is to say what changed.
  - The user, 2026-12-20: "what if we merge the system json and latest.json
    into one? latest.jsonl / then have a separate latest.version.txt that
    has either a single number or two numbers for binary version and skills
    version", "and what changed - maybe can go in the jsonl? vs separate",
    "or what changed could be a page somewhere in the repo as markdown".
    PROPOSED (Claude), in place of the design above, NOT to build before
    the go: yes to the merge, the version file and the page.
    - `latest.version.txt`, all a look reads while nothing is newer, not
      signed: `program: 427` and `system: 1797815792`, a line each (32
      bytes). Names and not two bare numbers: they can't be swapped, and a
      program passes over a name it doesn't know. A forged one can hide an
      update, as one who stops the download can, or cost a download.
    - `latest.jsonl` (30 KB), only when a number is newer. Line 1:
      `version`, `build`, `commit`, `programs`. Line 2: `system`, the rules
      and skills themselves. Last: `signature`, hex, over every byte above
      it. No file named by its version, no sum for the rules. A program
      passes over a line it doesn't know.
    - Uploaded in that order: the list, then the version file. A look
      between the two finds nothing newer, and the next one does.
    - What changed: `CHANGELOG.md` in the repository, not in the list.
      Storvald downloads it at the list's `commit` when a person asks what
      changed, and shows it as it shows any Markdown page. No publishing
      step. Someone has to write it: a line with each change a person sees.
      After UP14.
    Measured, one look today: 539 bytes of list, 6,600 of answer headers,
    1,070 sent, over 2 connections and a redirect (TLS not counted). The
    version file saves about 0.5 KB of 8.2: the gain is one signed file and
    a list that can grow, not the download.
    Asked: go or not; `CHANGELOG.md` or not.
  - DECIDED 2026-12-20 (the user): "go, build both files and start
    CHANGELOG.md. I assume the latest.jsonl will contain link or hash for
    the changelog so it jumps directly to the section needed. and ideally
    changes also show up in github with the release, like typical software
    does."
  - SHIPPED (2026-12-20): `scripts/release-list.py` writes both files,
    `scripts/sign.sh` adds the signature as the last line. Line 1 has
    `changes` too: `CHANGELOG.md`, its size, its SHA-256 and `section`
    ("0.6.0"), the heading to jump to. The changelog is one of the release's
    files, not downloaded at the commit as proposed above: it is covered by
    the signature, and any web server can hold it (UP15). A release's text
    on GitHub is that section, with a link to the page at that heading. One
    section a version: a build's number is not known when its line is
    written. Checks:
    `update_check::tests::only_a_list_signed_with_storvalds_key_is_taken`
    (another key's, none, a changed byte, two signatures, a line below
    them), `the_newest_numbers_are_read_by_their_names`,
    `a_newer_build_is_downloaded_checked_and_waits` (the numbers alone while
    nothing is newer, numbers the list doesn't bear out),
    `newer_rules_and_skills_are_checked_and_taken`,
    `the_changelog_has_a_section_for_this_version`; 8 red checks. The
    scripts were tried with a stand-in for `gh`: a first release, an older
    build, rules alone, `stable`, no section, a key that signs nothing.
    An `edge` build from before asks for `latest.json`, finds none, and
    stays: download it again. PENDING - the first `edge` made so; a "What
    changed" button beside Update, with UP14.
  - Build 435 (2026-12-20): the first `edge` made so, from `ee88e3a0`.
    Checked by Claude from the release with the program's own reader: the
    signature, both numbers, three rules and four skills, the changelog's
    and the zip's size and SHA-256, one file in the zip. The button:
    SHIPPED with UP14.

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
  - 2026-12-20: steps 1 to 4 SHIPPED (`b57a3d1`, `e0410d6`, `8187652`), and
    UP8's first half (`a2b9d6d`). Next, as the user decided: UP14 (the
    Updates choice and its messages), then UP8's A (a box added shows at
    once). Both have their plan in their entry.
  - UP14 SHIPPED 2026-12-20. Next: UP8's A.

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
  - DECIDED 2026-12-20 (Claude's, a name, for review): it is the same
    **Update** button as for a version from GitHub, in the accent color, and
    says what it brings ("3 changes built"). One button, one place, one word.
  - The user, 2026-12-20, of `CONTRIBUTING.md`: "goal of contributing.md is
    for someone to follow the steps and end up with storvald.exe they can
    run, have a prompt in, and have it restart/update as AI makes changes
    with update button and gogo hot reload", then "describe the ideal
    end-state, we'll build it soon". Written so, with a note of what is
    still being built and how to work until then.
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

- P2 · <span style='color:lightgreen'>DONE</span> · **UP14: Where updates come from: one choice in Settings, and the title bar says "Local build".**
  Today a program builds itself as soon as Storvald's sources are open, and
  looks on GitHub otherwise; Settings has two switches, "Updates" and "Early
  versions". USER SEES: a person who opens Storvald's repository to read it
  gets a build of 3 minutes and 2.5 GB in the background, and nothing says
  where the next Update comes from.
  - DECIDED 2026-12-20 (the user), the title bar: "Local build: storvald"
    (the project's folder), where Update shows, while Storvald builds
    itself: "useful jargon since devs who want to contribute likely know
    what "local build" means".
  - The user, 2026-12-20: "In settings/updates - it's not Off, it's
    technically "Local: storvald folder". Maybe we make settings/updates an
    "Updates location: "Stable"/"Pre-release"/"Local" or something like
    that? a dropdown".
  - PROPOSED 2026-12-20 (Claude): one `DropDown`, "Updates", of four:
    "Stable", "Pre-release", "Local build", "Off", in place of the two
    switches. "Local build" is chosen, not taken by itself when the sources
    open: then reading Storvald's sources builds nothing. The first choice:
    "Stable" in a program GitHub built, "Local build" in one a person built.
    Under it, with "Local build": "Builds from storvald", or "Open Storvald's
    sources as a project" when none is open. The title bar's "Local build:
    storvald" shows only while one is open. A new choice works at once.
  DESIGN, confidence high.
  - DECIDED 2026-12-20 (the user): the dropdown as PROPOSED ("sounds good",
    "go with 1"), "Local build" chosen, not taken by itself ("sounds good").
    And: "if you open storvald's sources, let's show a message to ask to
    pick local build in the Project view, and when clicked navigate to
    Settings. Settings will have another message taht "Storvald sources are
    open, but updates are not local" or soemthing like taht. Goal is to make
    the storvald self-update loop easy to discover".
  - The plan, for the next session (Claude's; the words are Claude's to
    decide and list at the end):
    - `Settings`: `gets_updates` and `gets_early_versions` (both of today)
      give way to one `updates: Option<UpdatesFrom>` (`Stable`,
      `PreRelease`, `LocalBuild`, `Off`); `None`: never picked, so "Stable"
      in a program GitHub built (`update_check::BUILD`), "Local build" in
      one a person built. A person-built program that picks Stable takes
      GitHub's next build (its own build number counts as 0).
    - `update_check::Wanted` becomes the choice; the look runs for Stable
      and Pre-release only; a stopped look (`UpdateCheck::stop`) starts
      again as a new `UpdateCheck` when Stable or Pre-release is picked.
    - `AppState::follow_own_sources` keeps the folder of Storvald's sources
      always (a field of its own), and starts `OwnBuild` and
      `host.files.follow_page_files` only with Local build; picking Local
      build in Settings while they are open starts both at once; picking
      another drops the `OwnBuild`.
    - The project page of Storvald's sources, with another choice than
      Local build: a line in the accent color, underlined (a link), that
      opens Settings; gone once Local build is picked.
    - Settings, under the dropdown: with Local build, "Builds from
      <folder>" or "Open Storvald's sources as a project"; with another
      choice while the sources are open, a line that says they are open and
      updates do not come from them.
    - Title bar (`shell_page.gogo`, `ownBuild` row): "Local build:
      <folder>" in the dim color while Local build builds from an open
      project and nothing else shows there (Building…, Build failed, Open
      beside, Update take its place).
    - Tests: `tests/pages.rs` (`a_switch_keeps_its_side_for_the_next_start`
      loops over the switches: the two update ones go), `tests/own_build.rs`
      (`sources_open` must pick Local build;
      `open_sources_stop_updates_from_github`), `settings.rs` round trip,
      `update_check` tests (`Wanted`). Red checks in a copy, a full round,
      then FanRust's pin is not needed (Storvald alone).
  - SHIPPED (2026-12-20), as planned. **Settings**, **Updates** is a
    `DropDown` with the four; the words under the title say what the picked
    one does, and a line in the warning color says when the sources are open
    and not built. The project page of the sources says "These are Storvald's
    own sources. To run your changes, pick Local build in Settings.", its
    link opens Settings, and it is gone once Local build is picked. The
    title bar says "Local build: <project>" while nothing else shows there.
    A pick works at once: a look in a release starts whenever the last one
    was, and a build that runs while another place is picked has no program
    wait. Different from the plan: closing the sources' project stops their
    build too (`AppState::close_project`), so the title bar never names a
    project that is not open.
  - SHIPPED (2026-12-20), with it, "What changed" (asked in UP9): a button
    beside **Update** once a version from GitHub waits. It opens the
    release's `CHANGELOG.md`, checked against the signed list, from that
    version's heading on, under the title bar: tabs and the window's buttons
    stay in reach (MP30 in
    [todo-storvald-masterplan.md](todo-storvald-masterplan.md)). A changelog
    that doesn't come leaves the button out; the update waits all the same.
  - Kept between runs as one setting. The two switches of before are not
    read: who had "Early versions" on picks **Pre-release** once.
  - LATER: page files followed for Local build stay followed until the
    program ends, also when another place is picked: TurboDot has no call to
    stop (`Files::follow_page_files`).
  - Checks: `where_updates_come_from_is_kept_for_the_next_start`,
    `a_local_build_is_picked_in_settings`, `a_new_version_says_what_changed`
    (a release served on the test's own PC, in the whole window),
    `own_build::tests::a_stopped_build_has_nothing_wait`,
    `update_check::tests::the_changes_start_at_the_releases_version`,
    `a_newer_build_is_downloaded_checked_and_waits`; 13 red checks. The
    pages were looked at as pictures.

- P3 · <span style='color:lightgreen'>DONE</span> 2026-12-22 · **UP15: Any TurboDot program updates itself as Storvald does.**
  The user, 2026-12-20: "generalizing updates so that any turbodot app can
  use the cool/fast auto-update method".
  What is Storvald's own today, and where it could go:
  - The look (`update_check.rs`): after the first picture, `latest.json`
    alone while it names nothing newer, then its signature, the zip, its
    size and SHA-256, the program out of it (`unzip.rs`). Storvald's own in
    three values only: the repository, the public key, the build's number
    (`STORVALD_BUILD`). To TurboDot, behind a cargo feature of its own, the
    three given by the program.
  - The swap (`update.rs`): the new program waits beside the running one,
    checked that it starts (`storvald self-check`), then takes its place
    (`ReplaceFileW` on Windows, a rename elsewhere); the one before stays
    for Go back. To TurboDot: its start answers the check for any program
    (pages built, two frames drawn, one line printed), and `host.platform`
    asks for the swap and the restart.
  - Rules and skills (`system_set`): Storvald's own, but a look that takes
    other signed files is not: the list names each one's version
    (`set_version` today), and the program says what to do with newer
    bytes.
  - The keeper (`keeper.rs`): keeps terminals and Claude's sessions over a
    restart. Stays Storvald's; a TurboDot program keeps what its pages
    keep, as now.
  - The local build (`own_build.rs`): a program whose sources are open
    builds itself into `target/release-incremental`, counts the files
    changed since, and follows its `.gogo` files. To TurboDot, for a
    program that names its own crate.
  - Publishing (`scripts/publish-release.sh`, `scripts/zip-program.py`,
    `scripts/sign.sh`, the `publish` job, `stable.yml`): Storvald's name in
    a few places. A workflow another repository calls (`workflow_call`),
    given the program's name, and a script that makes its key.
  - The Update button and Settings' Updates: each program's own pages.
    TurboDot says what to show (the build that waits) and takes the
    presses.
  Not for phones: their stores update FanRust and any other Android
  program.
  PROPOSED (Claude): after UP14 and UP8, which change these same files.
  Storvald is then the first program to use TurboDot's, with no change
  for the person.
  - DECIDED 2026-12-20 (the user): "for apps using turbodot - I'd love to
    support similar update process, changelog potentially yes as well. but
    they don't have to use github. Will for sure use git though." So:
    - The program gives the address of a folder on the web, not a GitHub
      repository. The files in it are the same: `latest.version.txt`,
      `latest.jsonl`, the zips, `CHANGELOG.md`. They name each other by
      file name alone, so a GitHub release is one such folder and any web
      server another.
    - Publishing fills a folder; uploading it is a step of its own, with
      GitHub's as the first one written.
    - Git gives what GitHub gives today: the build's number (`git rev-list
      --count HEAD` for the run's number), the commit, and the version of
      the other signed parts (the commit's time).
  - DECIDED 2026-12-22 (the user): "do this too: Auto-update, with restart,
    "What changed" and going back". IN PROGRESS, in three steps:
    - **UP15.1, the parts, in `turbodot::updates`** (cargo feature `updates`,
      off by default): the look (`UpdateCheck`), the signed list, the zip, the
      swap, the restart, Go back. The program gives the folder's address, the
      public key and its build's number (`Release`). What else a release
      carries (Storvald's rules and skills) is a `ReleasePart` of the
      program's. Storvald uses these parts, its files and formats as they are:
      a Storvald out there must be able to take the next one.
    - **UP15.2, `host.updates`, for any program**: `StartOptions::updates_from`
      and the loop does the rest. A page asks `host.updates.ready()` for the
      new version and its changes, and says `install()` or `go_back()`; the
      window closes and opens again. As with files and music a test sees the
      ask, and swaps nothing. The program answers the check of a new version by
      itself (`self-check`). A page of the tour, and the recipe.
    - **UP15.3, `cargo turbodot release`**: makes the folder to upload (zips,
      numbers, signed list, changelog) and the key. No GitHub, no Python and no
      `openssl` needed.
    - Storvald stays on the parts under `host.updates`: its new versions come
      from its own build too, and one road for both is EA8's
      ([todo-for-every-app.md](todo-for-every-app.md)).
  - DONE 2026-12-22: all three. Recipe: COOKBOOK "How does my program update
    itself?", page `update_page` of the tour. The program answers `self-check`
    itself, and the release tool runs that check before it packs a program.
    Tried whole with a small program built twice and a web server on the PC:
    build 1 offered build 2 with its changes, started again as it, went back,
    and was offered it again. That run found two mistakes, repaired in
    Storvald's updates too:
    - What a page said in its first frame ("beta", "off", "look now") was undone
      by the look at the start (`a_pages_first_word_stays`).
    - A new version nobody took was offered again only six hours after the next
      start; now at the next start
      (`a_program_looks_a_few_times_a_day_and_when_asked`).
    Tests besides: `a_program_takes_the_release_that_is_made`,
    `a_mistake_makes_no_release`, `an_update_closes_the_window_once_it_is_in_place`,
    `a_page_picks_where_versions_come_from`, `a_new_version_is_offered`.
    What is not in it: the local build (EA8), and a workflow for GitHub that
    another repository calls. Both for when a program asks.
  USER SEES: a TurboDot game or app is updated by hand, or needs an
  updater of its own.
  DESIGN, confidence medium.

- P2 · <span style='color:lightgreen'>DONE</span> · **UP16: The rules and skills count 1, 2, 3, and only when one changes.**
  The user, 2026-12-20: "why is system 1797823346? rather than growing version
  say from 1 or some semver?" and "can we get the skill numbers to be either
  increasing number of semver? thoughts? pros/cons?"
  Today the number is the time of the commit being published
  (`scripts/publish-release.sh`, `publish-system.sh`), so each push gives a new
  one, also when no rule or skill changed. A running Storvald then takes the
  same texts as new (`SystemSets::take` compares the numbers alone).
  USER SEES: "Take the version before" gives the same text, as the set before
  was replaced by its twin; and rules the person took back return at the next
  push. Read from the code, not seen on a PC yet.
  PROPOSED (Claude): the count of commits on main that changed
  `crates/storvald/system` (`git rev-list --count --first-parent HEAD --
  crates/storvald/system`: 6 today). Both workflows get the same number from
  the same commit, nobody types it, and it stays when nothing changed. Needs
  the whole history in the workflow's checkout, and a floor to add if main's
  history is ever made anew. Not semver: a person has to raise it, a forgotten
  one reaches nobody, and nothing depends on "breaking" here. To do before the
  first `stable`: a Storvald that has the big number takes no small one, so
  numbers over a billion are dropped.
  Check: two pushes, the second with no change under `system`, give one number;
  a set taken back stays away.
  DESIGN, confidence high.
  - DECIDED 2026-12-20 (the user): "yes, build the skill numbers first".
  - SHIPPED 2026-12-20 (Claude): `scripts/system-version.sh` counts, for the
    program's build, its publish and the `system` workflow, each of which now
    gets every commit (`fetch-depth: 0`); it refuses a checkout with commits
    missing. A set with a time for a version gives way, in the release's list
    (`release-list.py`) and in what a Storvald kept (`FIRST_TIME`). Checks:
    `system_set::tests::a_set_kept_with_a_time_for_a_version_gives_way`; the
    script tried on a whole copy and a cut one, and the list on a release with
    a time, the same count, an older and a newer one.

- P1 · <span style='color:orange'>PENDING</span> - the user's try · **UP22: No way back to the version before, and no `.old.exe`.**
  The user, 2026-12-31: "remove ability to rollback the "Go back to the version
  before" - I don't want .old.exe files".
  - BUILT 2026-12-31: the button is gone, and so are TurboDot's
    `Updates::go_back`, `has_version_before`, `UpdatesAsk::GoBack`,
    `Program::set_has_version_before` and the two calls of `ProgramFile`.
    Windows deletes no program that runs, so an update still renames the
    running one to `storvald.old.exe`; the new one deletes it, and any
    `storvald.old.1.exe` from before, once it has ended.
    Gotcha: a terminal that an update left open is run by the version before,
    whose file stays until that terminal's keeper ends (UP6).
    Check: `a_program_that_runs_is_swapped_and_runs_on`, seen red.

- P1 · <span style='color:orange'>PENDING</span> - the user's try · **UP21: Auto-build builds while a session works in the sources.**
  The user, 2026-12-31: "for auto-build - do it only if there are no storvald
  sessions working accross the codebase - change this first so I can turn it on".
  UP17 has a build wait for the end of Claude's turn. Three ways around that
  were left: a build that runs goes on as Claude starts to work; a chat that
  waits for the person's answer is not `busy` to Claude Code; nor is one whose
  turn is over while its agents work.
  USER SEES: "Building..." beside a session that builds and tests itself.
  Check: each of the three in `crates/storvald/tests/own_build.rs`.
  - BUILT 2026-12-31: a build that started by itself ends within 5 s of a
    session's start of work in the sources, in a chat at once, and starts again
    when no session works there. A chat of Storvald's counts for as long as it
    works, asks the person something, or has agents at work; a session anywhere
    else (a terminal, VS Code) for as long as Claude Code calls it anything but
    `idle`. A build the person pressed for goes on. As before: a session at work
    in ANOTHER project has the sources rest for 30 s first (UP17); a command
    Claude left running in the background, such as a server, holds nothing back.
    Checks, seen red: `a_build_that_runs_gives_way_to_claude`,
    `a_build_waits_for_a_chat_that_asks`.

- P2 · <span style='color:lightgreen'>DONE</span> · **UP17: Auto-build on or off, a Build button, and builds that wait for Claude.**
  The user, 2026-12-21: "I'd like to have auto-build on/off in top right corner
  for local debugging, then if Off, a dedicated build button. Just to make sure
  storvald auto-build doesn't steal from other tasks." DECIDED 2026-12-21 (the
  user: "yes, go for all 3"), as proposed (Claude):
  - **The title bar**, in place of "Local build: storvald": a button
    **Auto-build: on** or **off**, last in the row, so it never moves under the
    mouse. Off, and a source changed: **Build 3 changes**; a press gives
    "Building…", then **Update**. Remembered between starts, on at first. Turned
    off, it ends a build that runs.
  - **A build waits for the end of Claude's turn** in the sources' project,
    whichever program Claude runs in (`claude agents --json` says `busy`).
    Meanwhile "Waiting for Claude…" and the Build button, for who can't wait.
    Claude at work in another project may change these sources from there: the
    sources then rest 30 s before a build, not 2.
  - **No build for a page file the window shows already** (UP8). One it can't
    show counts as a change.
  - No build for a crate's `tests`, `benches` and `examples` either: they are
    not in the program.
  USER SEES: today the PC builds Storvald every few seconds while Claude works.
  Check: each line above in `crates/storvald/tests/own_build.rs`.
  DESIGN, confidence high.
  - SHIPPED (2026-12-21): as decided (`own_build.rs`, the settings'
    `is_auto_build_on`). A failed build's changes stay, so Build tries again;
    what changed while Storvald was closed counts at the next start, and a
    start with nothing changed runs no cargo. With "Auto-build" off a page says
    "shows after a build". A page file that names a new icon or text key is no
    "Error in …" any more: it needs a build (`Refused::needs_build` in gogo).
    A real build with 15 compilers ended within 0.5 s of the switch, none left.
    Checks: `with_auto_build_off_a_press_builds`,
    `turning_auto_build_off_ends_the_build`,
    `a_build_waits_for_the_end_of_claudes_turn`; ten red checks went red.
    Gotcha: Claude at work in another project holds a build back 30 s, whether
    it changes these sources or not.
  - After the user's first look (2026-12-21), SHIPPED the same day. "I see some
    quick text flashing and it disappears": the program was older than its
    sources, and showed their newer page files, which had lost its label and
    left its "Building…" empty. A window whose Rust sources changed since it
    was built now keeps its own pages (`BuildLook::was_behind`), but for those
    saved while it is open. "Goal is to be a) clear storvald is on local code,
    b) clear about what happens", then, of a first answer with more words and
    buttons: "Too many buttons. Let's simplify". The title bar now has
    **Local build: <project>**, **Auto-build: On | Off** (`OnOffSwitch`, a
    small one; Home's music and "Folder names in tabs" have the same since, in
    place of a larger Off | On: "I like the small switch"), and before them ONE
    thing or nothing (`BuildStep` in `shell_page.rs`): "Building…" or
    "Building (waiting for Claude)…", **Build error**, **Build 3 changes** (with
    auto-build off, in the accent color), **Update: 3 changes built**. The newest
    change wins: with auto-build off, a change after a build shows Build, not
    the Update of before. A page file with a mistake is a Build error, and opens
    at its line; "shows after Update" is gone, as such a page is built like any
    other change. **Open beside** is removed altogether, with `--data-folder`,
    at the user's word.
    Check: `a_window_older_than_its_sources_keeps_its_own_pages`.
- P2 · <span style='color:lightgreen'>DONE</span> · **UP18: Claude publishes the crates, and the user approves each time.**
  The user, 2026-12-24: "How can we make it so you can publish crates? In a
  safe way ideally".
  - Claude's proposal: crates.io's Trusted Publishing. No key is kept anywhere:
    crates.io gives one job of one workflow of this repository a token for 30
    minutes.
    1. Claude raises the version in a push to `main`.
    2. GitHub runs all tests, then a new workflow `publish.yml` lists the crates
       whose version is not on crates.io, and waits.
    3. The user presses **Approve** on GitHub, on a phone too. Then
       `cargo publish` runs there, with the same files that were tested.
  - Needed as a stop, because a published version can't be deleted or changed,
    only marked as not to use (`cargo yank`), and a crate runs on the PC of all
    who build with it.
  - What the user sets up once: on GitHub an environment `crates-io` with
    themselves as its required reviewer and `main` as its only branch; on
    crates.io for each crate **Settings**, **Trusted Publishing** with this
    repository, `publish.yml` and `crates-io`.
  - The first version of a new crate needs a token, so `rinko-player` goes out
    by hand once.
  - After a first good run: **Trusted Publishing only** for each crate, and the
    token on the PC deleted. Nobody can publish from a PC then.
  - In place of it, less safe: a token on this PC that can only update these
    crates and ends after some weeks. No stop before a publish, and each program
    on the PC can read it.
  - Check: a run with nothing new publishes nothing; a version that is there
    already is passed over; a push that changes no version asks for nothing.
  - DECIDED 2026-12-24 (the user): "Yes."
  - BUILT 2026-12-24: `publish.yml`, `scripts/new-crates.py`,
    `scripts/wait-for-tests.sh`; `scripts/test-publish.sh` tries them. Before
    anyone is asked, it builds the crates as crates.io would, waits for the
    tests of that commit, and stops when the environment has no reviewer:
    GitHub makes one that is missing by itself, and then asks nobody.
  - Its first run: 0.7.1, after `rinko-player` 0.1.1 by hand.
  - DONE 2026-12-24: 0.7.1 of six crates and `rinko-player` 0.1.2 are on
    crates.io, by the first run of `publish.yml`: built, tested, approved by the
    user, published, and the two templates built with them, all green.
  - The user's choice, not needed: **Trusted Publishing only** on each crate's page,
    and the token on their PC deleted once `rinko` and `rinko-talk` are out.
  - The user, 2026-12-24: "What is the rinko-player crate? Why not just rinko
    name?" Answered: it is the part inside the app, small; `rinko` has
    rust-analyzer in it, and each app would build that.

- P3 · <span style='color:red'>TODO</span> · **UP20: The test that swaps a running program's file fails now and then.**
  `crates/turbodot/src/updates/program_file.rs`, test
  `a_program_that_runs_is_swapped_and_runs_on`, line 329: "a second update
  while the first one runs" stops with Windows' error 32, "The process
  cannot access the file because it is being used by another process".
  Seen 2026-12-28: once in a run of every test, and once in three runs of
  the test alone, with no change to that file. Not looked into: what holds
  the file for that moment.
  USER SEES: nothing in Storvald. A run of the tests is red for a change
  that did not touch updates.
  Check: the test run a hundred times in a row passes each time.
  SUSPECT, confidence low.

## Draft for the docs: how Storvald updates itself

Written 2026-12-20 for the docs of the day it is built; nothing of it is
built yet. The user, 2026-12-20, of a longer draft: "too complicated", with
a short version of their own; this is that version, with the Update button
named.

**How Storvald updates itself**

Storvald is one file, `storvald.exe`. You can download it from GitHub or
build your own from Storvald's sources. When a new version is ready, an
**Update** button appears at the top right. Press it, and Storvald restarts
as you left it, terminals and Claude sessions included. A Storvald you build
yourself doesn't show the button.

**Skills and rules update on their own**

Storvald's own skills and rules update in the background, with no restart.
A Claude session picks them up when it starts, never in the middle of one.
Under "Skills & rules" you can see what changed and go back to the previous
version.

## Draft for the docs of people who work on Storvald itself

Written 2026-12-20, moved out of the page above: what matters to someone who
changes Storvald (UP5, UP6, UP8). Nothing of it is built yet.

**Run your Storvald from a folder of its own**

Run your daily `storvald.exe` from a folder of its own, such as
`%LOCALAPPDATA%\Programs\Storvald`, not from `target\release`: while it runs
there, every release build fails, because its file is in use.

**Build Storvald from inside Storvald**

Open Storvald's repository as a project. Storvald recognizes its own
sources, and its title bar gets two buttons:

- **Build and restart** builds Storvald (8 to 26 seconds after a small
  change). It checks that the new program starts, swaps it in for the
  running one, and restarts.
- **Open beside** builds it too, but opens it in a second window with a copy
  of your data. The Storvald you work in stays as it is, so a change that
  breaks something never costs you your editor.

Storvald builds in a folder of its own, so the running program never blocks
a build in one of your terminals. If the build fails, you see its errors
with a link to each line, and nothing restarts.

You can also ask Claude: "change the tab's color, build it, show me". When
Claude has built a change, an **Update** button lights up in the title bar
("3 changes built"). Storvald restarts only when you press it, never in the
middle of your work.

**Change a page and see it at once**

With Storvald's repository open, save any `.gogo` file in
`crates/storvald/ui/`, yourself or through Claude. The running Storvald
shows the change at once, with no build. If the file has an error, Storvald
keeps the page as it was and shows you the error. A change to Rust code
needs **Build and restart**.

If a change leaves you no way to fix it from inside Storvald, for example
the title bar is gone, you can press a key to return to the pages built into
the program. Which key is still to be decided.

**Your terminals and Claude sessions survive a restart**

When you open your first terminal or Claude session, Storvald starts a small
second process, the keeper, which runs them. When Storvald restarts, the new
window reconnects to the keeper and carries on with every terminal, even
mid-line. When you close Storvald for good, it first asks if something is
still at work, and the keeper ends with it.

- P1 · <span style='color:red'>TODO</span> · **UP19: Windows Defender takes `storvald.exe` for a Trojan and deletes it while it runs.**
  The user, 2026-12-25, with `stable` 0.7.2 (build 592) from the website, minutes after
  its release: "storvald.exe just deleted itself while running".
  - What it was: Defender's `Trojan:Script/Wacatac.H!ml`. `!ml` is a guess of its machine
    learning, no known virus. It put the file into quarantine. The zip is flagged when
    nothing runs, too.
  - Why it is most likely a false alarm: the download is byte for byte what GitHub built
    and signed (SHA-256 `f96e5113…`), and the same scanner finds nothing in a build of
    this PC with the same crates at the same checksums, from five commits earlier: the
    icon, the version number and the website are all that lies between. The program is new,
    not signed with a certificate, starts other programs, and has a compiler in it.
  - An update would be hit in the same way, and then a person has no Storvald any more.
  - PROPOSED to the user 2026-12-25: 1. report it to Microsoft as a false alarm; 2. take
    `stable` down until it is cleared; 3. a certificate, which costs about 10 dollars a
    month, or nothing for open source under conditions (UP9); 4. `test.yml` has Defender
    look at the Windows program before it is published, and `stable` stops when it finds
    something. Not: change the program until Defender is quiet.
  - The user, 2026-12-26: reported to Microsoft, `stable` deleted, "yes, build the defender
    scan, test on github".
  - TRIED 2026-12-26 (`defender.yml`, `scripts/defender-scan.ps1`): GitHub's Defender works,
    asks Microsoft's servers and finds nothing in the same file, with the list 1.467.178.0.
    The PC still flags it, with 1.467.173.0, also a copy without the mark of a browser's
    download. So either the newer list clears it, or GitHub's says less. To see: the PC
    with the newer list. Then the scan goes into `stable.yml` and `test.yml`, or on the PC.
  - 2026-12-26: with the list 1.467.178.0 the PC finds nothing in the same file either, so
    both agree. Microsoft made that list on 2026-12-25 at 15:28, hours before the release:
    the report did not clear the file, a list one step newer than the PC's did. BUILT: `stable` scans the program first and stops when Defender takes it
    for a virus, unless "Publish even if" is ticked; a push says it as a note on the run.
  - The website's **Download for Windows** has no file now. The user, 2026-12-26: "maybe we
    keep the index html and change the "Get Storvald" on the bottom to specify the commands".
  - 2026-12-26, with `stable` running again: "yes, put the download button back now". It is
    at the top; the commands to build it stay at the bottom. Then: "change the very bottom
    section to have both Download for Windows and Build option". Both are there.
  - `stable` is out again with the SAME build 592 (`f96e5113…`): a PC whose Defender list is
    1.467.173.0 or older still flags it.
