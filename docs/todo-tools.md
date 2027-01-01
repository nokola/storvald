# Tools — makers of maps, textures, sounds and more, inside Storvald (2026-12-31)

Why this file exists: the user, 2026-12-31: "I'll start adding "Tools" to
storvald, things like Map maker, textures, models, video, audio, music makers
or other extensible tool points. all of these will have to be started
somehow - maybe as a "new tool" button or option, or maybe as "new file" or
when a file is opened its tool opens etc etc. from design point of view - what
are ways to approach the user experience so that it's easy, pleasant, and
clear most of all?" And, asked: "yes start a tracker". Every point is PROPOSED by
Claude until a line says the user decided it.

How it was produced: on 2026-12-31 from four answers to that question. Claude
wrote one first. Three agents then answered on their own, with no sight of it
or of each other: one walked through it as four people (a newcomer, a solo
developer in a hurry, one who comes back after three months, one who only talks
to Claude), one read how other programs do it, one tried hard cases. All four
are Claude, so where they agree is weaker proof than it looks. NOT done: no
real person tried anything, nothing was built or drawn. What people find
confusing in other programs comes from single forum threads.

Sources of truth: [todo-storvald-masterplan.md](todo-storvald-masterplan.md)
MP17 (the user's first note on tools, "maybe as wasm modules"),
[todo-dock.md](todo-dock.md) (tabs and panes), [todo-windows.md](todo-windows.md)
WN32 (the buttons for a new chat and a new terminal).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

Words: a **thing** is what a person makes (a map, a sound). Its **tool** is
what a tab shows to work on it (the map maker). A **result** is a file the game
loads that a tool wrote from another one (`theme.ogg` from `theme.song`).

## Overview

| Title | Pri | Status | Class | If left as-is (what the user hits) |
|---|---|---|---|---|
| TL1: A person starts a thing, never a tool | P1 | <span style='color:red'>TODO</span> - the user's call | DESIGN | nobody knows that Storvald can make a map, or where to begin |
| TL16: "+ Create" in the tree, and its tab | P1 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-31 | DESIGN | the tree offers a chat and a terminal, and says nothing of what else a person can make |
| TL17: Things for a game and for an app, both always in view | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01 | DESIGN | the things of the other kind are behind "Game" and "App", and nobody looks there |
| TL2: A file opens in its tool, in a tab | P1 | <span style='color:red'>TODO</span> - the user's call | DESIGN | a map in the tree opens as text, or not at all |
| TL3: A picture opens to look at, or to paint | P1 | <span style='color:red'>TODO</span> - the user's pick | DESIGN | a press meant to look starts to paint, or painting takes a press more each time |
| TL4: When a tool saves | P1 | <span style='color:red'>TODO</span> - the user's pick | DESIGN | work is lost, or a try the person did not want is in the file |
| TL5: The format of a map | P1 | <span style='color:red'>TODO</span> - the user's pick | DESIGN | a map made in Storvald cannot be read by a Godot or Unreal project |
| TL6: What is worked on and what the game loads | P1 | <span style='color:red'>TODO</span> - the user's pick | DESIGN | two files look alike, and a change of the wrong one is lost |
| TL7: Claude works on the same files | P2 | <span style='color:red'>TODO</span> - the user's call | DESIGN | Claude describes a place on the map in words, or cannot help at all |
| TL8: What has no file until it is done | P2 | <span style='color:red'>TODO</span> - the user's call | DESIGN | the tree fills with takes nobody wanted |
| TL9: "I made it, why isn't it in my game?" | P2 | <span style='color:red'>TODO</span> - the user's call | DESIGN | a finished map shows nowhere, and nothing says why |
| TL10: Finding again what was made | P3 | <span style='color:red'>TODO</span> - the user's call | DESIGN | the person remembers how a texture looks, and the tree has names alone |
| TL11: How a tool joins Storvald | P1 | <span style='color:red'>TODO</span> - the user's call | DESIGN | each new tool makes Storvald harder to use |
| TL12: The first tool: a map maker | P1 | <span style='color:red'>TODO</span> after TL1 to TL6 and TL11 | DESIGN | no tool at all |
| TL13: The second tool: a sound recorder | P2 | <span style='color:red'>TODO</span> after TL12 and TL8 | DESIGN | nobody knows whether the design fits a tool with no file at its start |
| TL14: Textures, models, video, audio, music | P2 | <span style='color:orange'>LATER</span>, each after TL13 | DESIGN | those are made in other programs |
| TL15: Tools by others | P2 | <span style='color:orange'>LATER</span>, after TL13 | DESIGN | a tool that is missing cannot be added |

## The ways to approach it

| Approach | Best at | Where it gets unclear |
|---|---|---|
| Tool first: a "New tool" button, a Tools menu | shows all Storvald can do | the tool opens empty and asks "which file?"; the person must know its name; "New tool" reads as building one |
| File first: a file opens in its tool | changing what is there | a first map needs a file ending nobody told the person |
| Thing first: "New", then Map, Sound | starting | names that look alike: Sound, Audio, Music |
| Ask Claude: "make a cave map" | no interface to learn | placing one tree by hand beats describing it |
| Rooms: a tool takes over the window (Blender, Godot) | deep work on one thing | twenty tools do not fit |

PROPOSED: thing first to start, file first to open again, and Claude on the
same files.

## P1 — before the first tool

- P1 · <span style='color:red'>TODO</span> · **TL1: A person starts a thing, never a tool.**
  One "New" list, named by what a person gets: Map, Picture, Sound. The word
  "tool" is on no button. The same list in four places: a `+` beside the
  buttons for a new chat and a new terminal; as large pictures in a group with
  no tab, which says only "Press a file to open it here." today; "New…" in the
  menu of a folder, which makes the thing there; Ctrl+P, where "map" also
  offers "New map". What this project uses comes first, and typing finds the
  rest. A press makes the thing and opens its tab at once, with a name to type
  over and no question before.
  USER SEES today: "New file" in the menu of a folder, which asks for a name
  with an ending.
  Not settled: whether a third button at the tabs is noticed; what the list
  shows first in a project that is no game.
  Check: from an empty project, a map is on the screen after two presses.

- P1 · <span style='color:orange'>PENDING</span> - the user's eyes on it · **TL16: "+ Create" in the tree, and its tab.**
  The user, 2026-12-31: "Add "+ Create" under new session that will open new
  Create tab with some pre-filled things e.g. some idea from the screenshot,
  but not really the same UI - it's just for example. thoughts?" The picture: a
  page "Create something" with a field "Describe what you want to create" and
  "Start with AI"; under it "Start with" and nine things (Main menu, Level,
  Character, Texture, Sound, Music, Animation, Interface, Code), each with an
  icon and two words; at the foot "Explore tools" with Map Maker, Texture Lab,
  Sound Studio and "Browse all".
  It is TL1's "New" list as a page of its own.
  PROPOSED 2026-12-31 (Claude), nothing decided:
  - The tab has one field, "What do you want to make?", and under it four to
    six things. What the person starts takes the tab's place: a chat, later a
    tool. No empty Create tab stays behind.
  - A press on a thing writes a sentence into the field, with the parts to
    change marked: "Make a level: a cave with three lakes, for 2 minutes of
    play". The person changes it and presses "Start with Claude". Not at once:
    "Make a level" alone tells Claude too little, and a turn is spent on a
    guess.
  - Once a thing has a tool, a second button stands beside "Start with Claude":
    "Draw it yourself". So a press always says what, and a button says how.
  - No "Explore tools": Map Maker and Level, Texture Lab and Texture are one
    thing under two names (TL1).
  - Only what works today. A game: Menu, Level, Character, Effect. An app:
    Screen, Icon, Animation. Sound, Music and Texture come with their tools.
  - Later, "From your todos": the next open items of the project's todo files,
    which Storvald reads already. It costs no turn of Claude's.
  - DECIDED 2026-12-31 (the user), on each point: the field and four to six
    things, "yes"; a press fills in the sentence, "fill and not start at once";
    no "Explore tools", "ok"; "only what works". Changed: "if a thing has a tool,
    change the Start with Claude to "Create with <tool>"", so one button, not
    two. And: "Have both "app" and "game" sections maybe as tabs?"
  - BUILT 2026-12-31 (`src/create_page.rs`, `ui/create_page.gogo`): "+ Create"
    stands under "+ New session" and opens one tab a project. Under the field
    "Game" and "App" say which things show; a project made with New App starts on
    "App", any other on "Game", and each keeps the last pick. A press on a thing
    writes its sentence with the example selected, so typing replaces it. Words
    the person wrote stay: only "Make a level:" before them changes. Enter or
    "Start with Claude" starts, Shift+Enter is a new line. The chat takes the
    tab's place, in another project's page too. Without Claude Code the tab stays
    and says so. The words are kept when the tab or Storvald closes.
    Built as it is today, with no word of a tool in the code: "Create with
    <tool>" comes with the first tool (TL12).
    Checks: `create::` (three tests, and one that draws
    `target/pictures/create*.png`),
    `a_thing_writes_its_sentence_and_keeps_the_persons_words`; four breaks each
    seen red. Not tried: a real `claude`.
  Not settled: what the things are in a project of another kind (Godot, a
  website); whether a third button stands beside those for a new chat and a new
  terminal.
  Check: from an open project, a chat that makes a level runs after three
  presses, and no Create tab is left.

- P2 · <span style='color:orange'>PENDING</span> - the user's eyes on it · **TL17: Things for a game and for an app, both always in view.**
  The user, 2027-01-01: "For the "Waht do you want to make?" Screen show both
  Game and App under each other, always visible. for game projects, game is on
  top, for app projects, app is on top - thoughts? concerns and pros/cons?"
  Today `create_page.gogo` has a choice "Game" / "App" over the tiles, and the
  project's kind picks the one it starts with.
  - GO 2027-01-01, the user: "build it. keep names "Game" and "App". the "for a
    game" is superfluous".
  - BUILT 2027-01-01: "Game" with its four things over "App" with its three, all
    in view in a window of 1100x720. An app that "New App" made has "App" on
    top. A folder that was opened says nothing of its kind, and has "Game" on
    top; one where "App" was picked before keeps "App" there. The order stays
    as it is, so a thing is always at the same place.
    Checks, each seen red: `a_thing_started_in_create_is_a_chat_in_its_place`,
    `without_the_template_nothing_is_made`.
- P1 · <span style='color:red'>TODO</span> · **TL2: A file opens in its tool, in a tab.**
  A press on a file always does the same, whatever is installed. The tab is one
  like any other: it splits, drags, goes into a window of its own, and is in
  italic while the file is only looked at. A file that two tools can open never
  asks: it opens in its usual one, and the line above it offers the others and
  "Text", with "Always use for .map files". A tool that was added never takes
  a kind of file by itself. Without its tool the file's tab says "This file
  needs Map maker" with a button to get it.
  USER SEES today: a text, a picture, or for any other file what it is and how
  large.
  Check: with two tools for one kind of file, a press on it opens the usual one
  and asks nothing.

- P1 · <span style='color:red'>TODO</span> · **TL3: A picture opens to look at, or to paint.**
  The answers differed. Look first: a picture shows, with "Paint" above it, as
  Markdown has "Edit" today; many open a picture only to see it. Paint at once:
  no press between seeing and changing; a drag of the mouse then moves the view
  until a brush is picked, so nothing is painted by accident.
  Claude recommends look first. A kind that only its tool can show, such as a
  map, opens ready to work on.
  Check: a press on a `.png` and a drag over it change no pixel.

- P1 · <span style='color:red'>TODO</span> · **TL4: When a tool saves.**
  The answers differed. As a text today: Ctrl+S saves, a dot on the tab says
  what is not saved. Or by itself: each stroke is saved, and there is no button.
  By itself loses nothing, but a try is in the file, and in the running game,
  before the person wants it.
  Claude recommends Ctrl+S and the dot, one rule for every tab. What was not
  saved comes back after a crash either way, as typed text does.
  Check: the same key saves a text, a map and a picture.

- P1 · <span style='color:red'>TODO</span> · **TL5: The format of a map.**
  Storvald's projects are TurboDot, Godot, Unreal and web ones. A map only
  TurboDot reads is a trap in the others. Ways: a format of our own and a
  result for each engine (TL6); a format many read (Tiled's); each engine's own.
  Whichever it is, it is text, so that Claude can read and change it and Git
  shows what changed.
  Not looked into: what Godot, Unreal and web engines read, and what each
  format cannot say.
  Check: one map shows in a TurboDot and in a Godot project.

- P1 · <span style='color:red'>TODO</span> · **TL6: What is worked on and what the game loads.**
  A picture with layers and its `.png`, a song and its `.ogg`: two files, one
  thing. One row in the tree, whose save writes both, and no "Export" to
  forget. The result opened by itself plays or shows, says "Made from
  theme.song" with a button to open that, and offers no change: a trim there is
  lost at the next save of the song. The results stay in the project, so the
  game builds on a PC without the tool.
  Not settled: how the row shows that it is two files, for Git's sake.
  Check: after a save of the song, `theme.ogg` plays the new one.

- P1 · <span style='color:red'>TODO</span> · **TL11: How a tool joins Storvald.**
  A tool says, in one place: what it makes (one plain word, an icon, a first
  file), which files it opens, the usual folder, its page, what it answers
  Claude (TL7). From that it is in the "New" list, above a file and in its own
  tab. It gets no button elsewhere in Storvald's window and cannot change what
  a press on a file does. Storvald's own tools go through the same.
  Costly to change later: every tool builds on it. The answers to Claude are in
  from the first tool, or each later one is done twice.
  Check: a tool made for a test shows in the list and opens its file, with no
  change of Storvald's own pages.

- P1 · <span style='color:red'>TODO</span> · **TL12: The first tool: a map maker.**
  Of many files: a map, its tile set, their pictures. The map is the one the
  person opens; it names the others, and one that is missing shows its name and
  "Find" in its place. An empty map brings a few tiles, so the first press
  paints.
  Check: a newcomer's first map shows in the running game.

## P2 — with the first two

- P2 · <span style='color:red'>TODO</span> · **TL7: Claude works on the same files.**
  "Make a forest map" in a chat makes the same file, and the chat shows it with
  a press to open. A change of Claude's shows in the open tab and is one step
  of Ctrl+Z. Claude writes a link to a spot on the map; it opens the tab with
  that spot marked, and never switches the person's tab by itself. A tool's tab
  has "Ask Claude", which tells the chat the file and what is selected.
  Not settled: the person and Claude change one picture at once. A text has a
  merge; a painting has none.
  Check: Claude moves a tile while the map is open, and the tab shows it.

- P2 · <span style='color:red'>TODO</span> · **TL8: What has no file until it is done.**
  A recording, a picture made from words. The tab holds the tries, after a
  restart too, and "Keep" asks for a name and makes the file.
  Not settled: whether "a file at once" for a map and "Keep" for a sound feels
  like one rule or two.
  Check: three recordings and one "Keep" leave one file in the project.

- P2 · <span style='color:red'>TODO</span> · **TL9: "I made it, why isn't it in my game?"**
  Above the file: "No code uses this map yet", with "Ask Claude to add it",
  which writes the message and leaves the sending to the person. Once a file of
  the project names the map, the line leads there.
  Gotcha: a name that code puts together at run time is not found.
  Check: the line goes as the map's name is written into the code.

- P2 · <span style='color:red'>TODO</span> · **TL13: The second tool: a sound recorder.**
  The opposite of the map maker: one file, and none until the end (TL8). If
  TL11 fits both, it is likely to fit the rest.
  Check: a sound is recorded, kept and heard in the game.

- P2 · <span style='color:orange'>LATER</span> · **TL14: Textures, models, video, audio, music.**
  The user's list: "Map maker, textures, models, video, audio, music makers".
  In the "New" list, one "Picture" with "texture, sprite, icon" under it, and
  no "Audio" beside "Sound" and "Music": words that look alike cost the person
  a guess. Each of those words finds the right line when typed.

- P2 · <span style='color:orange'>LATER</span> · **TL15: Tools by others.**
  "Get more" at the end of the "New" list. A tool of somebody else runs their
  code on the person's PC, so Storvald asks once, as it is added. The user, for
  MP17: "Potentially extensible through wasm/wasi modules or something like
  that". Which form it takes waits for TL11 to have held for two of our own.

## P3

- P3 · <span style='color:red'>TODO</span> · **TL10: Finding again what was made.**
  The newest things made, with small pictures, sounds that play from their row,
  in a list of the tree over Files, as sessions and terminals have one. Or
  small pictures in Ctrl+P.
  Not settled: its name. "Assets" says money to a newcomer.
  Check: a texture made last week is found without its name.

## How other programs do it

Read by one of the agents on 2026-12-31. The pages for VS Code, Godot, Unreal,
Blender and Roblox were read; GameMaker and part of Unity from search excerpts.

| Program | How a tool starts | What people find confusing |
|---|---|---|
| VS Code | a file's ending picks the editor ([custom editors](https://code.visualstudio.com/api/extension-guides/custom-editors)) | "Reopen Editor With" does not stay for the next file ([issue](https://github.com/microsoft/vscode/issues/113298)) |
| Unity | a menu of a folder, a double click, or the Window menu | three ways in for one thing |
| Godot | buttons on top, panels at the bottom, or a resource | a thing opens and the room stays another ([thread](https://forum.godotengine.org/t/editor-suggestion-asset-tabs/147292)) |
| Unreal | a right click or a double click in the Content Browser | the editor opens in a new window each time ([thread](https://forums.unrealengine.com/t/is-there-a-way-to-make-editors-open-in-a-new-tab-in-the-same-window/345051)) |
| Blender | a tab on top for each kind of work | a painted picture is lost unless saved apart ([issue](https://projects.blender.org/blender/blender/issues/91368)) |
| GameMaker | "Create Sprite" in a menu, or a double click | two steps: the sprite's page, then "Edit Image" |
| Roblox Studio | buttons in a Plugins tab | Roblox's own took the room of the person's ([thread](https://devforum.roblox.com/t/new-avatar-tab-in-studio/2050223)) |
