# Claude in Storvald — how Storvald runs Claude Code, signs in, and gives it rules and memory (2026-12-18)

This file exists because the user asked for one: "create a todo-claude.md
in storvald, write all decisions and proposals so far" (2026-12-18). It
holds every point of the talk of 2026-12-15 on running Claude Code from
Storvald, so the points survive long sessions and compactions.

How it was produced: from that talk, the user's words quoted as written.
Claude Code's side was read on 2026-12-15 in its docs
(code.claude.com/docs/en, support.claude.com) and in `claude --help` of
version 2.1.347 on the user's PC. Nothing was tried, nothing built.
Claude Code changes often: re-read a fact before building on it. Every
point is PROPOSED by Claude and not agreed, unless it says DECIDED.

Sources of truth:

- [todo-storvald-masterplan.md](todo-storvald-masterplan.md): MP13 (rules
  and facts at three levels: the user's words and the decisions), MP20
  (the user's idea: self-improvement from feedback given inside
  Storvald), Q9.
- [todo-ai-dev.md](todo-ai-dev.md): AD27 (Storvald opens a folder and
  drives the Claude agent), AD4 (sell Storvald or not).
- [TODO-main.md](TODO-main.md): the user's notes on project memory and
  key info per session.

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## Words

- **Claude Code**: Anthropic's `claude` program. A person runs it in a
  terminal; another program can run it too.
- **`claude -p`**: Claude Code with no screen of its own. With
  `--input-format stream-json --output-format stream-json` it reads
  messages and writes replies as lines of JSON.
- **Subscription**: the user's Claude Pro or Max plan. `claude auth
  login` signs in to it.
- **API key**: pay per use, given to `claude` in `ANTHROPIC_API_KEY`.
- **ACP**: Agent Client Protocol, a published protocol from Zed between
  an editor and an AI agent.
- **Level**: system (every project), project (one folder), session (one
  Claude conversation in a project).
- **Rules**: what to do. Claude reads them whole at every start.
- **Memory**: what was learned. Claude reads a short index at the start,
  and each fact, a file of its own, when needed.

## Overview

| id | scope | status |
|---|---|---|
| CL1 | Storvald draws Claude's chat in gogo, fed by `claude -p` | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user): built with step 4 of CL26, PENDING - the user's own look |
| CL2 | Storvald talks to `claude` through one Rust trait, so ACP can take its place | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18: built as `agent::Agent` with step 4 of CL26 |
| CL3 | A terminal inside Storvald runs the interactive `claude` | <span style='color:lightgreen'>DONE</span> 2026-12-18 (the user) |
| CL4 | gogo controls the chat needs: a multi-line `Input`, a diff view | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user): `multiline=true`, `commit_on_enter=true`; diff colors in CL27 |
| CL5 | Claude through the user's subscription first, an API key optional | <span style='color:deepskyblue'>DECIDED</span> 2026-12-15 (the user) |
| CL6 | Storvald shows no sign-in of its own; it starts the user's own `claude` | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user) |
| CL7 | Storvald sets the environment of each `claude` it starts for the sign-in picked | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user) |
| CL8 | Ask Anthropic before Storvald is sold | <span style='color:orange'>LATER</span> waits for AD4 |
| CL9 | Rules and memory at three levels, checked into the project's Git | <span style='color:deepskyblue'>DECIDED</span> 2026-12-15 (the user) |
| CL10 | Two files at each level, the person's and a shared one, shown as one page | <span style='color:deepskyblue'>DECIDED</span> 2026-12-15 (the user) |
| CL11 | A rule the AI writes applies at once | <span style='color:deepskyblue'>DECIDED</span> 2026-12-15 (the user) |
| CL12 | Rules and memory kept apart | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user, Q7): Q3 answered by CL24 |
| CL13 | Which text wins when two disagree | <span style='color:red'>TODO</span> PROPOSED 2026-12-15 (Claude) |
| CL14 | System level: what Storvald ships is read-only; the person's own layer sits on top | <span style='color:red'>TODO</span> PROPOSED 2026-12-15 (Claude) |
| CL15 | Session notes stay out of Git; "promote" moves a line up a level | <span style='color:red'>TODO</span> promote is the user's idea; the rest PROPOSED 2026-12-15 (Claude) |
| CL16 | How each level's files reach Claude | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user, Q7): Q4 answered by CL24 |
| CL17 | Claude cannot change the person's file | <span style='color:red'>TODO</span> PROPOSED 2026-12-15 (Claude) |
| CL18 | Memory checked into a public repository | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user, Q5) |
| CL19 | A first trial in the Storvald repository, before any screen exists | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user, Q8 and the rules question) |
| CL20 | Other AIs read the same files | <span style='color:orange'>LATER</span> not designed |
| CL21 | The project page's side pane lists five things: Agents, Terminals, Todos, Skills & rules, Files | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user): the first list is named "Working on" |
| CL22 | The Agents list comes from `claude agents --json --cwd <project>` | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user) |
| CL23 | "New session" and "New terminal" first open a terminal window outside Storvald | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user, Q8); CL3 has taken its place |
| CL24 | Where each level's files lie on disk | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user, Q7) |
| CL25 | The chat's first cut: auto mode decides, nothing is asked | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user), with the asks in it |
| CL26 | The order of building | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user, Q8) |
| CL27 | The chat shows a conversation in one growing `Document` | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user) |
| CL28 | Storvald's copy of a chat: what it keeps, and how it opens fast | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user) |
| CL29 | Nothing of this slows Storvald's start | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user) |
| CL30 | A session's folder: date and time, then Claude's name | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user): a name asked at the start, may stay empty; never renamed |
| CL31 | Rules, memory and skills live in `.claude/`, one topic a file, in a folder by author | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user); changes CL24 |
| CL32 | The system set is saved, restored, and offered to a pool that each Storvald version carries | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user); the offer is built, PENDING - save and restore |
| CL33 | Storvald writes `.claude/settings.local.json` once per project | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user): asked once for a project that exists, at once for a new one |
| CL34 | A warning when a project has private memory or rules | <span style='color:lightgreen'>DONE</span> 2026-12-18 (the user asked for it): a count on the "Skills & rules" row, the sentence inside it |
| CL35 | A very long chat: each word that arrives reads all of it again | <span style='color:orange'>LATER</span> found 2026-12-18; no chat is that long yet |
| CL36 | A session of VS Code leaves the list when it ends, and a press on it while it runs only says no | <span style='color:deepskyblue'>DECIDED</span> 2026-12-18 (the user): as proposed |
| CL37 | A terminal session closed before anything was said stays in "Earlier" and cannot be opened | <span style='color:lightgreen'>DONE</span> 2026-12-18 (the user): as proposed |
| CL38 | A chat keeps the name Claude Code makes up (`painttest1-d9`) | <span style='color:lightgreen'>DONE</span> 2026-12-18 (the user): fix |
| CL39 | A folder that holds one closed folder opens with it, and so on down | <span style='color:lightgreen'>DONE</span> 2026-12-18 (the user) |
| CL40 | Claude's questions with choices as buttons in the chat | <span style='color:lightgreen'>DONE</span> 2026-12-18 |
| CL41 | Storvald answers as Claude Code's "IDE" | <span style='color:orange'>LATER</span> not designed |
| CL42 | Storvald's window closes over a program at work without a word | <span style='color:lightgreen'>DONE</span> 2026-12-18 |
| CL43 | A terminal shows no Japanese or Chinese, and none can be typed | <span style='color:orange'>LATER</span> found 2026-12-18 |
| CL44 | A web address in a terminal does not show that Ctrl and a click open it | <span style='color:orange'>LATER</span> PROPOSED 2026-12-18 (Claude) |
| CL45 | What a terminal or a chat says shows only when the mouse moves | <span style='color:lightgreen'>DONE</span> 2026-12-18 |
| CL46 | A double click in a terminal takes the letters beside the word | <span style='color:lightgreen'>DONE</span> 2026-12-18 |
| CL47 | The small words at the right of a row stand higher than its title | <span style='color:lightgreen'>DONE</span> 2026-12-18 |
| CL48 | The box for a new session's name shows far from the press, and says too much | <span style='color:lightgreen'>DONE</span> 2026-12-18 |
| CL49 | The words of an empty chat | <span style='color:lightgreen'>DONE</span> 2026-12-18 |
| CL50 | Two open files of one name have tabs that look the same, and a tab's close button is a small "x" | <span style='color:lightgreen'>DONE</span> 2026-12-18 |
| CL51 | The window's strip shows a project as picked that is not | <span style='color:lightgreen'>DONE</span> 2026-12-18 |
| CL52 | Nothing in Storvald can be set by the person | <span style='color:lightgreen'>DONE</span> 2026-12-18 |
| CL53 | The skills Storvald carries can be read nowhere in it | <span style='color:lightgreen'>DONE</span> 2026-12-18 |
| CL54 | What Storvald carries stands apart from the system level, and a person cannot change it and send it back | <span style='color:lightgreen'>DONE</span> 2026-12-19 |
| CL55 | Storvald updates a rule or a skill the person has changed, and says nothing | <span style='color:orange'>LATER</span>, before the second version that changes one |
| CL56 | A chat with Claude has an icon of Storvald's own | <span style='color:lightgreen'>DONE</span> 2026-12-19 |
| CL57 | A file opened in one group of tabs closes the one that was looked at in another | <span style='color:lightgreen'>DONE</span> 2026-12-19 |
| CL58 | A press on a session opens one more tab, where a file's is looked at first | <span style='color:lightgreen'>DONE</span> 2026-12-19 |
| CL59 | A todo file is "Done" by its name, not by how much of it is done | <span style='color:lightgreen'>DONE</span> 2026-12-19 |
| CL60 | A terminal's text moves up as its pane is resized | <span style='color:orange'>PENDING</span> - the user's eyes on it |
| CL61 | Terminals come back at the next start | <span style='color:orange'>PENDING</span> - the user's eyes on it |
| CL62 | A shell at rest can count as at work | <span style='color:lightgreen'>DONE</span> 2026-12-22 |
| CL63 | "Earlier" is gone while no session has ended | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-20 |
| CL64 | "Working on" fills in a moment after the window | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-20 |
| CL65 | A chat can open at its start, not its end | <span style='color:lightgreen'>DONE</span> 2026-12-20 |
| CL66 | A picture pasted into the message goes to Claude with it | <span style='color:lightgreen'>DONE</span> 2026-12-22, tried by the user ("tried 1-6, all look good"); built 2026-12-22, asked 2026-12-22 (the user: "Copy-paste image in claude message") |
| CL67 | Under the message box: which Claude answers, how hard it thinks, and how full its memory of the chat is | <span style='color:lightgreen'>DONE</span> 2026-12-22, tried by the user ("tried 1-6, all look good"); built 2026-12-22, asked 2026-12-22 (the user: "show context %, and AI e.g. Opus 5.6 Extra High on bottom of message window for AI") |
| CL68 | A new session starts at once and names itself: nothing to type first | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-22, asked 2026-12-22 (the user: "No need to name sessions anymore - new session just starts it and auto-names") |
| CL69 | A picture file copied in Explorer is pasted, one dropped on the chat goes with the message, a press on a picture shows it large | <span style='color:lightgreen'>DONE</span> 2026-12-22, tried by the user ("tried 1-6, all look good"); built 2026-12-22, asked 2026-12-22 (the user: "build all these") |
| CL70 | The line under the message: "Context 6%" at the left beside the model; Remote Control on or off; how many agents work in the background | <span style='color:lightgreen'>DONE</span> 2026-12-22, tried by the user ("tried 1-6, all look good"); built 2026-12-22, asked 2026-12-22 |
| CL71 | NEW The line under the message shows in a session at rest too: which Claude, how full its memory was | <span style='color:lightgreen'>DONE</span> 2026-12-22, tried by the user ("tried 1-6, all look good"); built 2026-12-22. The user, 2026-12-22: "chat: on idle sessions - I don't see the sattus line for model name etc." |
| CL72 | NEW That line is a toolbar: the model and the effort open a list, "Context" opens "Compact", "Agents" opens what they do | <span style='color:lightgreen'>DONE</span> 2026-12-22, tried by the user ("tried 1-6, all look good"); built 2026-12-22. The user, 2026-12-22: "Make the status line a toolbar clicking "Opus 5.6 Extra High" opens model/effort dropdown, clicking Context opens a small dropdown with one "Compact" button, "Agents: 0" opens more info" |
| CL73 | NEW "Stop" beside each agent and command that "Agents" lists | <span style='color:lightgreen'>DONE</span> 2026-12-22, tried by the user ("tried 1-6, all look good"); built 2026-12-22. Proposed 2026-12-22 (Claude); the user the same day: "Yes add stop button" |
| CL74 | NEW A message sent while Claude works says "Queued", with a button that takes it back. The user, 2026-12-22: "for queued messages say "queued" and have a remove button" | <span style='color:orange'>PENDING</span> - the user's hands on it; built 2026-12-22: over the box a row each, "Queued", the words in one line, "Remove"; pictures go with their message. Check `a_message_waits_for_the_turn_to_end`; picture `chat_queued.png` |
| CL75 | A chat with Remote Control on shows "disconnected" on the phone once Storvald is closed, and stays so after it opens again | <span style='color:orange'>PENDING</span> - the user's try; built 2026-12-25 |
| CL76 | NEW What is typed in a chat's box and not sent is there after an update or a restart. The user, 2026-12-28: "save what I am typing in claude chat before clicking Send so it keeps through updates and restarts" | <span style='color:orange'>PENDING</span> - the user's try; built 2026-12-28: the words are in `draft.md` of the session's folder a second after the last letter, at once when the window loses the keyboard, the chat's pane closes or Storvald quits; the chat's page puts them back into the box when it opens; Send deletes the file. The pictures of a message that is not sent are NOT kept: they are deleted with the page, as before. Check `words_not_sent_outlive_a_storvald_that_is_ended`, seen red twice |
| CL77 | NEW An animation plays under a chat while Claude works, with its own words while Claude thinks. The user, 2026-12-30: "Implement thinking animations + text for claude thinking", "\"Compacting\" group shows a single animation and repeats it, for Compacting only", "All the other groups are treated the same - they show for the thinking, switch at random: show min 6 sec. some svg-s are 1.2s for example; if <20 sec, show it twice, otherwise show it once" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30: `src/claude_anims.rs` holds the manifest written out (the user: "hardcode stuff from there into code ... No need to load the manifest at runtime"), 118 animations for work and 3 for compacting; the SVGs are in `crates/storvald/assets/claude_anim/`, where the user moved them that day (commit "move anims"), with the manifest. One picture shows for whole runs: two of a run under 20 s, one of a longer run, and as many of a short run as fill 6 s. The picture plays while Claude thinks, writes, uses a tool or stops; its words show while Claude thinks, and a tool's line, "Claude is writing…" and "Stopping…" stay as they were. The user, 2026-12-30, later: "I added needs-you.svg - use this one for \"claude asks a question\" UI, play it indefinitely until response. also no need for failed.svg and finished.svg": `needs-you.svg` plays beside the title of what Claude asks, again and again until the answer (`anim playNeedsYou for=needsYou, repeat=forever`). Claude's calls, not asked: while Claude compacts the line still says "Claude is compacting the conversation…", not the animation's words. The user, 2026-12-30, on where the line is: "I'd like the \"thinking\" progress to be under the last text, in the chat text area, not with the border background for the message": then, with a picture of Claude Code's own line right under the last words of a short chat: "more like this". The line (Row `doingLine`) is in the chat's text area, right under the last words, on the chat's background; in a chat longer than its pane it is at the pane's bottom and the words scroll over it. How: the Document `talk` is as tall as its words (`height=hug`), and `ChatPage::after_layout` writes its most height, the area's height less the line's, divided by the chat's zoom; the Column that holds the two is `overlay=true`, so a question or a longer message still takes of their room. A step: gogo has no word for "as tall as its words, up to the room that is left" (`max_height=fill` on a Column's child is refused, G1002), so page code writes that number, and a frame that changes the room lays the chat out twice. The user, 2026-12-30, after a look: "\"Claude is compacting the conversation…\" -> just \"Compacting...\" is ok and show seconds next to it e.g. 23s then 1m 23s", "Tool's line should not show the animation, neither will command. I'll have different ones for those", "make the color for thinking and anim claude orange and the \"<thinking..>...\" text larger". Built: the line says "Compacting… 23s", then "Compacting… 1m 23s", by the clock (`Doing::Compacting { since }`, `chat_text::time_spent`); a tool's line is words alone, as tall as the line with a picture, and the turn's animation goes on after it from where it was (its time stands while it is hidden); the animation and the words beside it are in `$claude` (#D97757, the logo's color) at 14, where a tool's line stays dim at 12 (Label `doingBesideAnim` beside Label `doing`). The user, 2026-12-30, next: "show the timer for commands, thinking and other as well as needed". Built: right after the line's words, grey at 12 (Label `doingTime`), from the first second on: a tool's line counts since the tool began, thinking, writing and "Stopping…" since Claude began on what the person said (`Look::turn_since`; since this window hears it, for a turn that began before a restart), compacting since it began; "Claude Code is starting…" says no time. A pane too narrow cuts the words and keeps the time. Beside a tool's line no animation keeps frames coming, so a thread wakes the window once a second (`seconds_ticker.rs`). The user, 2026-12-30, after a look: "I like the 12s to be same font size as what it's next to and same color - claude color or the command one". Built: beside the animation the time is in `$claude` at 14 (Label `doingBesideAnimTime`), after a tool's line dim at 12 (Label `doingTime`). Not built: animations for a tool's line and a command's, which the user will bring. Checks `an_animation_plays_beside_what_claude_does`, `an_animation_knocks_beside_what_claude_asks` (chat.rs) and five in `claude_anims.rs` |
| CL78 | NEW A message sent in the first moment of a start, before Claude's program runs, is lost when the person closes Storvald in that moment. USER SEES: the chat opens again without the message, and the box is empty. `Chat::say` holds it in memory (`State::queued`) until `say_queued` finds the program, and the draft's file is deleted at Enter. Found 2026-12-30 by a test that failed now and then (`chat::words_not_sent_outlive_a_storvald_that_is_ended`), which now waits for the message to be in the chat's file. Fix to make: while a message waits with no program, it is kept on the disk beside the draft | <span style='color:orange'>PENDING</span> - the user's try; built 2026-12-30 (the user: "Fix cl78"): messages no program has are in `queued.json` of the session's folder until Claude has them (`Chat::keep_queued`), and the next start puts them into the box, over what was typed after them; it does not send them. Found with it and fixed the same way: a message that waits for Claude's turn to end was lost when the window was closed for good. After an update nothing changes: such a message goes on in the keeper's note. Checks, each seen red: `a_message_sent_before_claude_started_outlives_a_storvald_that_is_ended`, `a_message_that_waits_for_claude_outlives_the_window`, `chat::tests::a_message_waits_in_one_place` |
| CL79 | NEW A queued message shows its pictures, and can be changed. The user, 2026-12-30: "for "queued" instead of "(1 picture)" show a small thumbnail that doesn't make the line larger that can be clicked to view. no need to remoev just the picture. and next to Remove add Edit button" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30: each picture at most 40 x 18 between "Queued" and the words, a press shows it large; "Edit" takes the message out of the queue and puts it into the box, before what is typed there, its pictures over the box, and Claude gets it at the next Send, after what is still queued. A screen reader hears "Edit" and "Remove" with the message's words and how many pictures it has. Check `a_queued_message_shows_its_pictures_and_can_be_edited`; picture `chat_queued_pictures.png` |
| CL80 | NEW Of two pictures dropped on a chat at once, one showed twice and the other was lost: `chat_pictures::keep` named a file by the millisecond, and a thread each wrote the same one. Found 2026-12-30 in the picture of CL79 | <span style='color:lightgreen'>DONE</span> 2026-12-30: a name that is taken gets a number. Check `pictures_kept_in_one_moment_are_all_there`, seen red |
| CL81 | NEW Esc stops Claude only when pressed twice. The user, 2026-12-30: "For claude chat, first Esc shows a "Press Esc again to stop, any other key to dismiss", and do a "stop" on double-esc to avoid accidental stops" | <span style='color:orange'>PENDING</span> - the user's try; built 2026-12-30: the words lie over the chat's bottom right corner, so nothing moves, and a screen reader hears them. Any other key takes them away and does what it does, and so does the end of the turn, "Stop", and another window that takes the keyboard. A click leaves them. A held Esc counts once (TurboDot: `Loop::key_down`). gogo's pages can hear every key for it (`PageUi::hear_every_key_first`). Checks, each seen red: `esc_twice_stops_claude`, TurboDot's `a_held_esc_goes_back_once` and `a_page_hears_every_key_first_when_it_asks`; picture `chat_stop_asked.png`. In Storvald run live inside Storvald a held Esc still counts more than once: the outer one hands the key on without saying that it repeats |
| CL82 | NEW Pictures of a message that is not sent are kept over a restart. The user, 2026-12-30: "I just restarted and lost my pending screenshots in the AI chat, text was preserved. keep the screenshots as well". CL76 had kept the words alone | <span style='color:orange'>PENDING</span> - the user's try; built 2026-12-30: `draft_pictures.json` beside `draft.md` in the session's folder lists them, written as each is added, taken out or sent, so also a forced end loses none. "Remove" still deletes the picture's file. Checks `a_pasted_picture_goes_with_the_message` and `a_picture_waits_until_it_is_sent_or_taken_out`, seen red |
| CL83 | NEW An arrow jumps to the end of a chat. The user, 2026-12-30: "for chats - add "jump to bottom' arrow", with a picture of a round dark button with a light rim, over the box | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30: it lies in the middle over the chat's last lines while the person has scrolled back, and moves nothing. A press goes to the end, where the chat stays as it grows, and the box has the keyboard. Check `an_arrow_jumps_to_the_end_of_a_chat`, seen red |
| CL84 | NEW The line beside the animation looks as what Claude says, and says which step it is. The user, 2026-12-30: "I'd like the text next to images to be regular color actually, the same as the AI responses color", "it feels like the text can go a bit lower to be better aligned with graphic and a bit to the side for breating room", "For the claude message, make sure it says "thinking..." e.g. "Juggling options...   Thinking 2s" same with "Juggling options... Writing 3s" etc. "Compacting..." stays as-is. Makes it easier to see what's happening" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30: the words, the step and the time are in `$ink`, 3 lower and 6 further right; the picture stays orange. While Claude writes, the words are the animation's too. The time counts since that step began (`Doing::since`): with "Thinking" before it, the time of the whole turn would read as minutes of thinking. Before, thinking, writing and stopping counted since the person's message. Check `an_animation_plays_beside_what_claude_does`, seen red; picture `chat_thinking.png` |
| CL85 | NEW The arrow to a chat's end is in the middle of its button. The user, 2026-12-30: "I found the icon for go to bottom was not centered", with a picture | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30: it was 1 too far right and down. The button is 32 wide, less a padding of 8 and a border of 1 on each side: room for 14, and the picture is 16. What gogo could do about it: GT97. Check in `an_arrow_jumps_to_the_end_of_a_chat` |
| CL86 | NEW A chat's tab shows what Claude does. The user, 2026-12-30, with two pictures of theirs: "When claude is busy (not stopped/finished), use tab-busy.svg for tab icon instead of claude's (it's a circle progress). when Claude requires user input - approval/question/etc, change the tab icon to animated tab-question.svg" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30: `ui/tab_icon.gogo`; the ring in Claude's orange, the hand in the yellow of what Claude asks. Busy too while only an agent of Claude's works, as the row in the tree says. A guest's tab in another project shows it as well. While the ring turns in view, the window draws at every frame of the screen, as it does for the animation in the chat; behind another project's tab it draws nothing. Found with it: GT96, and a chat of a project behind another tab kept the window drawing (fixed in TurboDot, `frame_pages`). Check `a_chats_tab_says_what_claude_does`, seen red |
| CL87 | NEW "Show in Explorer" in the menu of a file or a folder, and a new order. The user, 2026-12-30: "Add right-click Open in Explorer (or whatever it's called per OS) for files in the Project tab", "Show in Explorer / Copy path / _ / New file / New folder / _ / Rename / Delete" | <span style='color:lightgreen'>DONE</span> 2026-12-30, the user, with a real Explorer: "tried it, works well". Built 2026-12-30: "Show in Finder" on a Mac, "Show in file manager" on Linux (`src/show_in_folder.rs`). Files in Todos and Skills & rules have it too, those Storvald carries do not, and neither does the row "Files". A file that is gone is said in the side pane. Checks `the_file_manager_shows_a_file`, seen red, and `each_row_offers_what_can_be_done_with_it`. Not run: a real Finder or Linux desktop |
| CL88 | NEW The animation's own words are in Claude's orange again, the step stays as it is. The user, 2026-12-30, after a look at CL84: "Actually, I'd like the claude text that goes with animation Claude orange e.g. "Not looking back..." and the "Thinking 2s" keep the current color" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30: "Compacting…" and "Stopping…", which show at the same place, are orange as well, with their time in the regular color. Looked at in the picture `chat_thinking.png` |
| CL89 | NEW "Late one, Op…" shows late at night alone. The user, 2026-12-30: "Late one, Op -> animation shows up only late at night pls" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30: from 23:00 until 5:00 by the PC's clock (Claude's choice), one of 118 then, as before; by day never (`LATE_AT_NIGHT` in `src/claude_anims.rs`). Check `late_one_shows_late_at_night_alone`, seen red |
| CL90 | NEW What a tool said stands under its command, smaller. The user, 2026-12-30, with a picture of the output of a command (as wide as the chat and in letters as large as its words, "10 more lines." under the box): "for code views in AI chat, make them smaller font, offset under their command e.g. "Bash ..."", "put the "2 more lines" inside the code section but with its own font (not monospace)" | <span style='color:orange'>PENDING</span> - the user's eyes on it; asked 2026-12-30. Built 2026-12-30: smaller letters (12 where the words are 14) and what a tool said moved in under its line (`chat_text::in_item`, GT100). "N more lines" stands inside the plate, in the chat's own font, built with CL91 |
| CL91 | NEW A click on what a tool said shows all of it. The user, 2026-12-30: "when hovering over the code section, mouse becomes hand and click to expand/collapse it if less than say 20 lines. if more, show it in temporary window to the side - if there's a side pane show it there, otehrwise create side pane. this will be common action so make a reusable storvald function for it" | <span style='color:orange'>PENDING</span> - the user's eyes on it; asked and built 2026-12-30. PROPOSED to the user 2026-12-30, waits for a go: gogo cuts a block of code by a word on its fence, "```diff max_lines=12"; its text theme says how (`code_block font_size=12, more_text="$count more lines"`), the words on the plate in the Document's own font. The mouse shows a hand over the whole block and a click shows all of it or the first lines again; a drag still selects. `on:code_activate=` on the Document hears the click first and can keep the block as it is: Storvald opens one of more than 20 lines beside the chat, with one function for every page, in a tab the next such text takes over. A command's output shows 12 lines, a change 20 (60 until now), code in Claude's own words is never cut. No design needed: code in an item of a list moves in with the item, as on GitHub (CL90). GO 2026-12-30 (the user): "Build clickable code blocks as you suggest. Why do we need to keep the full always in memory? Can we get it on demand?" BUILT 2026-12-30, smaller than proposed: the chat holds the shown lines alone. All lines go into a file in the session's folder (`said/`) as the tool ends, and a press reads it. The block leads there by a link on its fence (GT101), so gogo needed no new word. `cut_text::show_rest` is the function for every page: a text of up to 20 lines unfolds in its place and folds at the next press ("Show less"); a longer one opens in a tab beside, which the next one takes over. A change shows 20 lines (60 until now), a command's output 12; what Claude asks about keeps 60, with no link. A chat written before this keeps its "N more lines.", which leads nowhere. Checks `a_press_on_what_a_command_wrote_shows_the_rest`, `a_short_text_unfolds_in_its_place`, `a_long_text_is_cut_and_leads_to_all_of_it`; the first two seen red |
| CL92 | NEW What Claude does now scrolls with the chat. The user, 2026-12-30, with a picture of another chat scrolled up, where no such line shows: "The "thinking " is supposed to be part of the conversation and flows with it - e.g. if I scroll up, it will scroll out of view." Today the line with the animation stays under the chat wherever the person has scrolled | <span style='color:orange'>PENDING</span> - the user's eyes on it; asked and built 2026-12-30. The words end higher by the line's height while Claude works (`arrangement working`), the line lies there, and `ChatPage::after_layout` moves it with the text, in the same frame. Check `what_claude_does_scrolls_with_the_chat`, seen red. Left as it is: the wheel over the round arrow button scrolls nothing, as the button lies beside the text and not in it |
| CL93 | NEW The picture beside what Claude asks starts where the words under it start. The user, 2026-12-30: "On the "claude asks to edit" animation - make sure it's well left aligned visually with the ui". Its file has empty room at its left, so its frame stands 12 to the right of the file's name and the buttons | <span style='color:orange'>PENDING</span> - the user's eyes on it; asked and built 2026-12-30: the file starts and ends at its frame (50 wide, 72 until now), so the words beside it moved 22 to the left too. Check `the_knocking_picture_has_no_room_at_its_left`, seen red |
| CL94 | NEW The rest of a text opens at the right of the chat. The user, 2026-12-30, with a picture of a chat at the left and the pane "Project" at the right: "when Project pane is selected and I click "23 more lines" in a claude chat (chat on left, Project on right), the new tab with chat opens below. I want it to open a new tab group to the right of the tab group hosting the current AI chat" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-30. A new group went under a pane that is higher than wide; beside a chat it is at the right now, whatever the chat's shape (`ProjectPage::move_beside`), also for the app of a new project that starts beside its chat. With files open in another group, the text opens in that one, as before. Beside another pane (a line picked in Run live, a file pressed in a tree that stands alone) the shape still decides. Check, seen red: `the_rest_of_a_text_opens_at_the_right_of_a_high_chat` |
| CL95 | NEW Terminals are in "Working on". The user, 2026-12-31: "For terminals - let's merge it into Working on instead of having separate TErminals tab. remove "New session in a terminal" and replace it with "New terminal"" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-31. The list Terminals is gone; the open terminals stand after the sessions that run, before "Earlier". A `claude` typed into a terminal's shell had a row beside its terminal's: now the session's row stands for both, picked as the terminal's was, and Storvald takes it for a session: the ring on the project's tab (WN33, docs/todo-windows.md), no question at the close while it waits for a message, and a closed tab ends it then. Lost against "+ New session in a terminal": Storvald's own skills, the notes in a folder of the session, and the leave to write the AI's own rules and memory with no question; a chat has them. A session begun in a terminal before still goes on in one, with all of that. Checks, seen red: `a_session_typed_into_a_shell_is_found_there`; `a_session_in_a_terminal_is_followed_and_gone_on_with`, `a_session_has_one_row` |
| CL96 | NEW A cut text opened from a chat picks no row in the project's tree. The user, 2026-12-31: "when we open temp files from .storvald/sessions by clicking on code in chat, don't select them in left Files pane" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-31. The tree opened four folders in Files, down to the text. For a file in a session's folder (`.storvald/sessions/…`: a long text of the chat, a picture in it, notes) the session's row is picked now, and Files stays as it is. A press on the file's own row in Files still picks that row. Check, seen red: `the_rest_of_a_text_picks_no_row_in_files` |
| CL97 | NEW Storvald starts when one conversation runs in two `claude` programs. The user, 2026-12-31: "storvald.exe crashes on startup - investigate". USER SEES: the window closes at every start, until the saved tabs are changed by hand | <span style='color:orange'>PENDING</span> - the user's start of the rebuilt Storvald; found 2026-12-31. `crash.txt`: "G9103: repeat `rows` refused items, duplicate key session/…". The tab file's `last_look.live` names one conversation twice, `work_rows` makes a row for each, and `set_items(..).expect(..)` in `ProjectPage::show_rows` panics. While the chat runs, its own row stands for both, so nothing shows; at a start no chat runs yet. Proposed: one row a conversation in `work_rows`, the program started last. Check: a saved look with one conversation twice opens GO 2026-12-31 (the user): "keep the repro, fix the source, and rebuild storvald.exe", "do all fixes you mentioned". BUILT 2026-12-31: `work_rows` keeps the first row of each key. The user's own tabs, with their folders replaced, open with no window, and crash the same without the change. Check, seen red: `a_conversation_two_programs_hold_has_one_row` |
| CL98 | NEW A line of Claude Code over 1 MB does not cut the window off from its keeper. Found with CL97. USER SEES: "Claude Code ended: Storvald's keeper of programs ended" in the chat as Claude reads a large picture | <span style='color:lightgreen'>DONE</span> 2026-12-31 - found 2026-12-31. `FromKeeper::Line` carries the line in the frame's header. `read_frame` refuses a header over 1 MB (`LONGEST_HEADER`), `write_frame` writes it all the same, and `Link::hear` takes the refusal for the keeper's end. The only three lines over 1 MB in that conversation came in the seconds of the two cuts on 2026-12-31; six cuts from 2026-12-28 to 2026-12-30 had no such line, their cause is not known. `ToKeeper::Say` has the same limit. Proposed: the line goes in the frame's body (64 MB), both ways, with a new `PROTOCOL`. Check: a line of 2 MB arrives, and the link stays GO 2026-12-31 (the user): "keep the repro, fix the source, and rebuild storvald.exe", "do all fixes you mentioned". BUILT 2026-12-31, simpler than proposed: `read_frame` takes a frame of any length, so a note or a message of the person's has no limit either, and `PROTOCOL` stays 1: an update still finds the chats that run. Before the token was said a connection may send 1 KB. Check, seen red: `a_line_as_long_as_a_picture_goes_through` |
| CL99 | NEW A window that lost its keeper goes on with the Claude that still runs, and starts no second one. Found with CL97. USER SEES: two Claudes work on one conversation and change the same files | <span style='color:lightgreen'>DONE</span> 2026-12-31 - found 2026-12-31. After a cut the chat starts a new `claude` under the same key. `Keeper::start_piped` puts it in the old one's place, which only closes the old one's input: the old one finished its turn beside the new one, for 12 minutes, and its lines went into the same chat. Proposed: the window connects again and attaches (`Chat::reattach`) before it starts anything, and the keeper ends a program whose place another takes. Check: cut the link in the middle of a turn, one program runs after it GO 2026-12-31 (the user): "keep the repro, fix the source, and rebuild storvald.exe", "do all fixes you mentioned". CORRECTED 2026-12-31: a start looks for a program that runs already (`Chat::start_program`). It found none, because the chat had let go of its Claude at the cut, and that sent `Close` over the same connection, which still worked in that direction. BUILT 2026-12-31: the window connects again by itself and each chat and terminal goes on where it stopped hearing (`Link::connect_again`, `Attach` with `heard`); a lost connection closes no program; the keeper starts no second program under a key, and the end of a closed one is not taken for the end of the one that has its key since. Left as it is: a connection that breaks within a second of the last is not made again, and the chat says that Claude ended; the next message goes on with the same Claude. Checks, seen red: `programs_go_on_after_a_connection_breaks`, `a_program_outlives_a_connection_that_is_not_made_again`, `one_program_runs_under_a_key` |
| CL100 | NEW A command in a chat is two lines: what it is for, and how it starts. The user, 2027-01-01, with a picture of three lines, each a green dot, `Bash` dim, the title bold, and "6 lines >" at the right end: "in the AI chat, show commands like the screenshot with few differences. two lines -first with title, if any. after the title show some characters from the command. If untitled, show just one line", "e.g. * Bash Save teh old exe beside the repro, check build settings / cp -p target/release/storvald.exe "…/storvald-before-fix.exe" && ls -la " [show 53 lines]" | <span style='color:lightgreen'>DONE</span> (the user, 2027-01-01: "the bash seems to be working in newer views"); built 2027-01-01: the first line has the tool and, bold, Claude's words for what the command is for; the second the command's first 80 letters, its line breaks as spaces, and the link `show 53 lines`. With no such words, one line: tool, command, link. A command that wrote nothing has no link; ": failed" and ": you said no" stand after the title. No line of the output shows at first, where 12 did. A press on the link: up to 20 lines open under the command, with `Hide` at their foot; more, or one line of a whole packed file, open beside the chat. Chats of before keep their blocks with "6 more lines". An edit still shows its change. Checks, each seen red: `a_command_shows_what_it_is_for_and_how_it_starts`, `a_link_alone_unfolds_under_its_line`, `a_press_on_the_lines_a_command_wrote_shows_them`. <br>Differs from the picture: the dot is as light as the words, not green, and the tool's name is not dim: gogo's text theme has no word for the color of a list's mark, or of a part of a line. PROPOSAL for the user: see CL101 |
| CL101 | NEW PROPOSAL: a green dot for a command that worked and a red one for one that failed, and the tool's name dim, as in the picture of CL100. gogo's `text_theme` cannot say either: its `list` has `bullet=` and `indent=`, no color, and no line of it is for a part of a sentence but code and links. **The dot.** (a) A word `list bullet_color=`: it colors the marks of all lists alike, Claude's own too, and cannot be red for one. (b) Recommended: a picture that starts an item takes the place of its mark, `- ![](res://assets/icons/worked.svg) Bash …`, as a task's Check does (`- [x]`): no new word, each item its own, and the same for any page's list. Breaks: a list that has a picture first in an item and wants the mark too; none is known. **The dim name.** Recommended: leave it. The bold title stands out without it, and a dim one needs a line for slanted words in `text_theme`, which dims Claude's own slanted words too | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01. Waited for the user's pick. The user, 2027-01-01: "explain - why do we need gogo change?"; then, to the picture that replaces a bullet: "is this deviation from regular markdown? any other options with pros/cons?". It is a deviation: GitHub shows the bullet and the picture, so a README whose items start with an icon would look different here. Four ways: (A) in every list, (B) only where a page's text theme says so, such as `list bullet=picture` (a new value), (C) the dot after the bullet, with no change in gogo, (D) no dot. Claude recommends B; waits for the user's pick. The user, 2027-01-01: "what if we allow any gogo control? or too much? also - is picture also svg, potentially animated? or not really? is there generalization here that is nicely rust-y ergonomic and pleasure to work with from dev perspective while still performant?" PROPOSED 2027-01-01 in answer, in place of A to D: a `template Bullet for_type=worked { … }` in the Document, with any control in it, as `template CodeBlock` has. An item that starts `- [worked] Bash …` gets it where a task has its Check; with no template of that name the text stays as it is, so a README looks as it does on GitHub. Code writes the word by a type the build makes (`Bullet::Worked`), so a wrong one does not build. A chat's command then has a ring that turns while it runs, and a green or a red dot after it. Boxes are made for the items in view alone. Waits for the user's go. The user, 2027-01-01: "build as you suggest. thanks". BUILT 2027-01-01: `template Bullet for_type=<name>` in a Document (G9023 has its rules), `enum Bullet` in the page's code, `BulletItem { bullet, text }` for a handler in it, `Runtime::bullet_row` for a test. In a chat each tool Claude uses has its line from its start on, with the ring of a busy tab (`tool_running`), then a green dot (`tool_worked`) or a red one (`tool_failed`: it failed, the person said no, or it was stopped). Names with `tool_` in them, so words of Claude's own such as `- [running]` stay words. Several at once keep their places as each ends. The line under the chat no longer repeats the command: it says how long it has run. The questions Claude asked, and chats of before, keep their plain bullet. A tool that ran as its program closed stays, as "stopped", where it vanished. New in gogo for it: `replace_markdown_end`, so a ring becomes a dot and what the person selected stays. Found and fixed: a picture with `is_playing=true` stood still in a Document's template. Checks, each seen red: `bullets::*` (11), `the_end_of_a_text_is_written_anew`, `a_page_with_boxes_for_bullets_takes_a_save`, `a_tool_has_a_ring_until_it_ended_then_a_dot`. The dim tool's name: left, as recommended. GitHub's count of work went red once for it: the first frame of a page with a long list, opened a second time, +0.30 % instructions, past the limit of 0.2 %. Only the copying of memory rose, no function of gogo's and no number of allocations: most likely a list that grows had to move in memory. Parked. A page with code opens 0.40 % cheaper |
| CL102 | NEW Copy and Run on a block of commands. The user, 2027-01-01, with a picture of a `sh` block of two commands: "for markdown shell - have [copy] [run] buttons in top-right corner of the markdown". The same message shows why Run needs to know its folder: `git push` of another repository's branch, run in this project's folder, failed with "src refspec does not match any". DECIDED 2027-01-01, the user: "yes" to all of this: (a) gogo: `template CodeBlock` in a Document, a part that lies over each block of code, with `for_type=` for the language after the three backticks, as `template ListItem` has for a type of row. The code wraps before that part, so no letter is under a button. A handler of a button in it gets the block first: its language and its text. Recommended over buttons that Storvald places by code over the chat: those would follow each scroll and each new line by hand, and no other app gets them. (b) Copy on every block, Run on `sh`, `bash`, `powershell` and `pwsh`. (c) Run types the lines into a terminal beside the chat, in the project's folder, one that Run opened before when nothing works in it. The next command starts only once the one before has worked. (d) Claude in a Storvald session is told that a block runs in the project's folder, so it starts one for another folder with `cd` | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01: Copy and Run in the corner of a block of commands, Copy alone over other code, none over what a command wrote. Copy says "Copied" for 1.5 s. Run joins the commands with `&&`, leaves the comments out, takes what follows `$ ` where a block shows prompts, and makes one line of a command over several (`src/run_code.rs`). PowerShell 5 has no `&&`: `a; if ($?) { b }`. A block with a loop or a text of several lines is typed as written: there a command that fails does not stop the next. The terminal is called "Chat commands", opens beside the chat and gets the keyboard. The next Run uses it again while nothing runs there: a line the person began goes (in PowerShell by Ctrl+C; in `bash`, `zsh` and the like by Ctrl+E Ctrl+U, since `bash` on GitHub's Linux lost the first letter of a command typed right after Ctrl+C: "Command 'cho' not found"), and `cd` to the project's folder comes first where the shell may be elsewhere. A second press within half a second counts as a double click. A chat that is a guest in another project's page opens the terminal there, in its own project's folder. Claude in a chat is told of Run, its shell and its folder (`--append-system-prompt`). Limits: Tab does not reach the buttons, as it does not reach the checks of a task list; a screen reader does. No `template CodeBlock` in a Document inside a `repeat`'s row, and no `when hovered` for the whole block (G9023 says so). Checks, each seen red: `tests/code_blocks.rs` in gogo-ui, `run_over_commands_types_them_into_a_terminal_beside`, `run_in_a_guest_chat_runs_in_the_chats_own_project`, and with this PC's own shell `the_shell_of_this_pc_runs_a_block_of_commands` |
| CL103 | NEW Ctrl+F in a chat. The user, 2027-01-01: "add Ctrl+F popping up "Find in session" wih up/down buttons - perhaps reuse the "Find in the file" UI and make it a common widget, if it isn't". USER SEES: Ctrl+F in a chat does nothing, and what was said is found by scrolling alone | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01: the bar is gogo's own `FindBar`, which a file's page and the docs beside it use already: it was a common widget. It lies over what was said. F3 and Shift+F3 go on too. Places are counted again as Claude goes on, and the view stays. The bar closes at the first Esc, the box to write in gets the keyboard, and Claude goes on. It finds what the chat shows: lines behind `show 53 lines` are not in it. Check, seen red by three breaks: `ctrl_f_finds_words_in_a_chat` |
| CL104 | NEW The animation under a chat starts where a command's `Bash` does, and the chat has more room at its end. The user, 2027-01-01: "align the orange animation with the start of "Bash ..." where I added green line and add some breathing room at the bottom of the chat that's part of the chat. note: keep the regular text "I'm writing the gogo..." aligned as-is. makes it easier to see it" (the picture with the green line did not arrive). USER SEES: animation, Claude's words and the person's start at one edge, so the animation does not stand out; the last line lies close to the box to write in | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01: the line starts 38 in, where `Bash` does, 22 further than Claude's words; a tool's line (`Bash: cargo test 3s`) does too. 40 of empty room under the last words, 36 under the animation; it scrolls with the chat. Check, seen red: `claudes_line_starts_under_the_words_of_a_command` |
| CL105 | NEW Copy and Run look a little high. The user, 2027-01-01, with a picture of both on a block of one line: "I'm not 100% sure but it feels vertical alignment for teh copy and run is off - investigate" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01: they were: on a block of one line, 33 high, the buttons were 22 high with 4 over them and 7 under. They are 23 now with 5 and 5. The letters are in the middle of the button, 7 pixels over and under them. Check in `run_over_commands_types_them_into_a_terminal_beside`. The user, 2027-01-01: "reason? any gogo fixes?". Claude's own numbers were wrong (22 high, 4 from the top), and gogo put them where the file said: nothing to fix there |
| CL106 | NEW The time of a running command stands alone under it. The user, 2027-01-01, with a picture of a command's two lines and a lone `34s` under them: "this looks broken - I expect the 34s to be somewhere else, not sure where yet - suggestions?". Since CL101 the line under the chat says the time alone while a command runs: its words went, as the command's own line says what runs. With several commands at once it is the time of the first one. Suggested: (1, recommended) dim after the title, `Bash **Run the tests** 34s`, each running command with its own, and it stays there once the command ended; (2) at the right edge of that line; (3) words before it again, `Running 34s`, in line with the ring | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01. GO 2027-01-01, the user: "Yes go with 1". Built: dim after the title, from one second on, and it stays once the command ended; a command with no title has it after the command, before "show 53 lines". Each running command has its own. A command the person is asked about counts from their yes. One that runs while Storvald restarts for an update goes on counting (the chat's note keeps when it began). The line under the chat says nothing while a command runs, and keeps its height. gogo: `replace_markdown_end` keeps what the reader selected in the rewritten bytes too, so a time that counts takes no selection away. Limit: lines from a conversation held in another program say no time. Checks, each seen red: `a_command_says_how_long_it_ran`, `a_line_says_how_long_its_tool_ran`, `a_command_runs_on_through_a_restart`, `the_end_of_a_text_is_written_anew`, `a_picture_plays_on_as_its_item_changes` |
| CL107 | NEW The rest of a chat shows as one block of code. The user, 2027-01-02, with a picture of it: "things started rendering as markdown in this chat view". Claude's message had gogo code whose text had a block of code of its own, further in. Storvald took the three backticks at that one's end for the end of the gogo code, so it thought that the message left a block open and closed it once more: that opened a new one, for all that came after | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02. Marks more than 3 spaces further in than the ones that started a block are a line of its code, as Markdown has it. One reader of a text's blocks for the chat, a tracker's count and the docs (`src/code_fences.rs`). Also fixed: a line of words that starts with code in three backticks counted as an open block, and a block left open in a list item got its end outside the list. An open chat is read again at the next start |
| CL108 | NEW **What Claude does stands in groups.** The user, 2027-01-02, with pictures of Claude Code on a phone: "Let's make another improvement to the AI chat to look more like Claude code on android: 1. Group tasks in groups e.g. "Running 3 commands... >", when clicked shows 5 completed 3 running tasks for example (maybe temporary float pane inside the chat so it doesn't reflow layout and change position?). Clicking each task shows it in a side pane or on top of the float pane. Esc or Close button goes back. I added several representative screenshots - not to use as exact example UI, but to use as example for grouping and displaying different things e.g. thinking vs commands vs tasks visible." And: "I'm off to bed. work on all, at the end summarize decisions. remember perf, ergo, ease of use and rusty-ness as goals". In the pictures: a run of commands is one dim line between two messages of Claude's ("Ran 5 commands", "Read a file, ran 30 commands"), the running one says what it does, "Thinking…" and "1 running task" are lines of their own, and a press opens a "Summary" sheet over the chat with one row a command | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02: one line for all steps between two messages, its steps in a sheet over the talk, one step in full, "2 running tasks" under the last words, and the tasks in the same sheet. The decisions: "Groups of steps" below. Checks: `crates/storvald/tests/chat_steps.rs` (seven, each seen red), `src/steps.rs` (three) |
| CL109 | NEW **The next window hears its programs, however late the one before it leaves.** Found 2027-01-02 by a test that was red on GitHub's Linux in two runs of three (`keeper::a_terminals_program_goes_on_in_the_next_window`, at two different lines). Each window has a thread of its own in the keeper, and "I leave" meant "the window that is connected now leaves": with the new window there a moment before that word was read, the keeper forgot the new one. USER SEES: after an update, chats and terminals in which a program runs on show nothing more | <span style='color:lightgreen'>DONE</span> 2027-01-02: the keeper knows which window leaves (`Keeper::window_left`). Check: `a_window_that_leaves_late_takes_no_other_with_it`, seen red |
| CL110 | NEW **Bold words in Storvald are drawn in Roboto's own bold letters.** The user, 2027-01-02: "do we use actual bold font for Storvald or do we still fake it from regular Roboto?" ANSWERED: faked. `look.gogo` names one file, `Roboto Regular.ttf`, and gogo draws its letters thicker, in the room of the regular ones. `assets/Fonts/Roboto Bold.ttf` is in the repository. Two steps: a `font_family` with both files in `look.gogo`, for titles and tabs (170 KB more in the program); and gogo's PT51.2.1 (`todo-page-transition.md`), without which `**bold**` in a chat or a `.md` file stays faked | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02. The user: "Do the robots bold." `look.gogo` has `$roboto = font_family { … }` with both files. Chats and `.md` files: PT51.2.1. Picked tabs push no neighbor: PT51.3. Bold words are a little wider: a line of a chat can end at another word. "Project" became 1 px too wide for the smallest window of panes: the two buttons at the end of its tabs are 4 from the edge, not 5 |
| CL111 | NEW **A preview of a page that names no font shows all its words bold.** The user, 2027-01-02, with a picture of the card of `theme`: "are the doc cards correct bold?" No: since CL110 each example in the docs and in chats, and each `.gogo` file with no `font=`, shows in Roboto Bold; before CL110 in Roboto Mono. Cause: gogo takes the first font by alphabet as the one for texts that name none (`BuildOptions::default_font` is `None`, `crates/gogo-ui/src/lib.rs`), and "Roboto Bold" is before "Roboto Mono" and "Roboto Regular". An app of a person's own with a bold file has the same. Proposed: that font is the one of the page's `theme { font = … }`, of a family its regular file; the alphabet only where no page names a theme font | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02, as proposed. The user: "do it". Of several themes the font most pages have counts (`crates/gogo-ui/src/lib.rs`, `Page::theme_font_file`); `default_font` still picks another. The card of `font` said that gogo has a font of its own for a page with none: a program with no font does not start, and the card says so now. Check: `a_text_with_no_font_is_in_the_regular_file_of_the_pages_theme` (`crates/gogo-ui/tests/embed_paths.rs`), seen red by name order alone |
| CL112 | NEW **Background tasks have their own name, and a list opens beside the line you press.** The user, 2027-01-02, with pictures of "Agents: 0 · Commands: 3" and "3 running tasks ›": "let's separate "Commands" from "Background tasks" in chat. if the "3 running tasks" means "background", then phrase teh button "3 background tasks >" also in status bar show "Agents: 0 Tasks: 3". When showing tasks, they show up on top of screen. Can we change so that they show up about centered compared to where we click - see screenshot with green click green rect and blue click blue rect location for tasks. The tasks pane will expand or reduce height automatically to fit the number of tasks, up to some window height. clicking on task still shows the large centered window since tasks tend to have a lot of text. Also don't show Run button next to Copy in the large task description window - unnecessary imo. any concerns design suggestions etc lmk". In the picture a press on "Ran 8 commands ›" (blue) and one on "Agents" under the message (green) each open the list in the right half of the chat, its middle about level with the press, no lower than the talk's end: the line pressed stays in view | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02. With agents at work the button counts both, in the words of the line under the message: "2 agents, 1 background task ›". A list is about half as wide as the chat (420 to 620), and as high as its rows, at most as the chat. It keeps its top as rows come, so no row moves under the mouse. One step in full is in the middle of the chat, with "Copy" alone. Check: `a_list_opens_beside_the_line_that_was_pressed` (`crates/storvald/tests/chat_steps.rs`), seen red two ways. A press on a background task: CL113 |
| CL113 | NEW **A press on a background task shows its command and what it wrote so far**, in the large window that shows a step in full. Its row opens nothing today, it has "Stop" alone. Proposed by Claude with CL112. The user, 2027-01-02: "sounds good, go" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02. Its last 400 lines show, the newest in view, and more come once a second while it runs; a link opens all of it in a tab beside the chat. Once it ended it stays open, with "Ended". An agent shows what it was asked: what it finds comes with its answer. A task that an older Storvald started says that its command was not kept. Checks: `a_press_on_a_background_task_shows_what_it_wrote_so_far`, `all_that_a_background_task_wrote_opens_beside_the_chat` (`crates/storvald/tests/chat_steps.rs`), seen red two ways |
| CL114 | NEW **A command that Claude sent to the background shows as done in the list of steps while it runs.** Claude Code answers such a call at once, so its row gets a green dot. Proposed by Claude: a ring and "in the background" until it ends. The user, 2027-01-02: "explain, I don't understand. try to explain with UI to see if I get it without reading text explanation first" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02. The row says "in the background · 2m 10s" beside its ring; once the command ended, its dot is green or red, and dim where Storvald did not hear how (after a restart, or when Claude Code told Claude within a turn). A press on it shows what CL113 shows. The line in the talk stays as it was: "Ran 2 commands", with a dot. Check: `a_command_in_the_background_turns_until_it_ends`, seen red two ways. Explained with two drawings 2027-01-02. The user: "2nd suggestion - sounds good" |
| CL115 | NEW **A background task says how long it has run.** The user, 2027-01-02: "in addition to "since x:yy" also show elapsed time e.g. "since 6:45 1h 2m 3s" or something liek that" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02: "Since 06:45 · 1h 2m 3s" in the list and over an open task, each second anew; once it ended, "Ended after 2m 10s". All times in a chat have hours now, `1h 2m 3s` in place of `62m 3s` |
| CL116 | NEW **Storvald hung and crashed as the person clicked around tasks.** The user, 2027-01-02: "storvald was hung as I was clicking around tasks and crashed just now 7:05 AM. investigate" | <span style='color:lightgreen'>DONE</span> 2027-01-02: no fault of Storvald's. It stopped in Rust's `rust_oom`: it asked for memory and got none. At that minute Claude ran two builds at once, which take 20 and 25 GB beside the 36 GB in use, and the PC can give 68. The compiler crashed in the same minute for the same reason. 400 presses at random around steps and tasks, while they came, wrote and ended, hung nothing (`clicking_around_steps_and_tasks_never_hangs`). Claude's rule is now one such build at a time (`.claude/rules/ai/test-runs-short.md`) |
| CL117 | NEW **Ctrl+F goes on to all files of the project.** The user, 2027-01-02: "For Ctrl+F - I'd like it to "escalate" from "find in <.current doc/session/etc..>" to "find in All <Project> files"; later maybe to"Find in any project" / first press - opens either the "find in" - in it we say in the placeholder e.g. "Find in session [Ctrl+F to find in All files in Storvald]". Clicking it again goes to storvald's Project tree which has a new Find box on top, always visible. That box has "Ctrl-F,F to find". When typing in it, we use some very fast search to find in files respecting .gitignore to limit search. when there is text typed, the tree below disappears and shows search results similar to VS code instead, with similar click to open UI. / a third Ctrl+F,F,F is fro later, keep in tracker as LATER. thoughts on approach, ui, pros/cons etc? perf, ergonomics, rust-y ease of use/modify/maintain etc are goals" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02. The user, 2027-01-02, to the design ("Find in all files" below): "yes, also when pressing Ctrl+F anywhere that doesn't popup a "find", show instead a small text where the find would be "Ctrl+F again to search all files"". "Find in any project" with a third F: <span style='color:orange'>LATER</span> |
| CL118 | NEW **Ctrl+F says its hint again after a click on a picture.** The user, 2027-01-02: "looks good. one issue - once I open png and press Ctrl+F,F, then click on the png again, jsut Ctrl+F gets me ot find all files. I'd like it to show the Ctrl+F,F hint again." | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02. A picture takes no keyboard, so the box kept it: a press on one now takes it from every control (`Host::unfocus`, new in TurboDot). Found with it: after a press on a file's row in the tree, Ctrl+F went to the box and not to the file that shows. Ctrl+F now looks in the pane used last, wherever the keyboard is but in the box |
| CL119 | NEW **The box that finds in all files looks like a field.** The user, 2027-01-02, with a picture of it: "I'd like the Find in all files to look like a field - e.g. with border. and just call it "find in files"" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02: a border and a background as the field of "Create" has, and "Find in files" in it |
| CL120 | NEW **Home shows each project as a box, and an X takes one away.** The user, 2027-01-02, with a picture of two boxes of "Create" (Menu, Character): "I'd like an "X" close button on Storvald's home page to remove each project from recent / Make the projects like boxes, with their icon, and similar format to the Create window (sample screenshot)" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02: two boxes side by side where they fit, each with the mark of the project's tab, its name and its path. The X is always there. It takes the project off the list, leaves its tab open and its folder as it is, and a line under the menu says that nothing was deleted |
| CL121 | NEW **The sessions in "Working on" show what they do by their icon.** The user, 2027-01-02, with a picture of two rows ("busy", "VS Code, idle"): "Also - animate the current busy session icon as appropriate in the Working on pane too / remove the "busy" and "idle" and instead use the animation. Make sure we have narrator support though for saying busy or active. Keep the "VS Code" part when needed" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02. A session's row takes the same moving pictures as a tab: the ring while Claude works, the hand while Claude waits for an answer, also for a session in a terminal or in VS Code (Claude Code's word `waiting`). "busy" and "idle" are gone, "VS Code" and "starting" stay, and "asks" stays beside the hand, as it needs the person. A screen reader says "Boss fight, VS Code, busy". Open: the ring and the hand on a TAB say nothing to a screen reader |
| CL122 | NEW **Home says shorter that a project is off the list, with Undo.** The user, 2027-01-02: ""storvald is off this list. Nothing was deleted: Open Existing brings it back." -> too long. Maybe "Removed from list. Undo" with Undo being a button. Maybe "Removed from list. [Undo] [Ok]"? not sure best way to disappear the hint" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02 - GO from the user, 2027-01-02: "build the Removed from list as you suggested". Proposed 2027-01-02: "Removed from list. [Undo]" at the right end of the line "Recent projects", over the boxes, where no box moves. No Ok. Gone after 10 s (not while the mouse or the keyboard is on Undo), and at once when a project opens, another X is pressed or Home is left. Undo puts the project back in its place |
| CL123 | NEW **The recent projects lie close together.** The user, 2027-01-02, with a picture of Home with two boxes beside each other and room at their right: "I like the arrangement more like this - with the items in a smaller compact space rather than having to scan full row" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02: two boxes side by side at most, at the left, in a window of any width |
| CL124 | NEW BUG **Tabs that fit again stay scrolled.** The user, 2027-01-02, with a picture of the project tabs: Home is out of view at the left, and there is room at the right: "also a bug - when I resize tabs to be smaller, then scroll to an item, then resize back - there's enough space but the items are scrolled now and I can't click the ones out of view - in this case the storvald home. fix" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02, in gogo: after each layout that gave a box another size, every scrolled box that shows is brought back into its range (`Runtime::bring_scrolled_into_range`). That holds for strips of tabs, Scrolls and Lists. Until now gogo did it only when a List's rows changed, so a box that grew kept empty room at its end. A box that is hidden keeps its place, and one under a finger is left to the finger |
| CL125 | NEW **The new animations play while Claude works.** The user, 2027-01-02: "I added the new anims and also to manifest.json. add them to the hardcoded sources. Note one of the new animations is for compacting only / committed them as 3a10874ddd220285fbfee20f406f8318b3c345ef" | <span style='color:orange'>PENDING</span> - the user's eyes on them; built 2027-01-02: 15 in `AT_WORK`, and `drink-me` in `COMPACTING`. `tests/claude_anims.rs` fails when the lists in `src/claude_anims.rs` and `manifest.json` differ |
| CL126 | NEW **Storvald starts darker and purple, and the tabs' two looks have clearer names.** The user, 2027-01-02: "small change: make Background "darker" option the default for Storvald (was Dark Gray), also the second purple color default / Project tabs - change options for Light and Accent to "No accent" and "Accent" or maybe "Subtle" and "Accent"? same for File tabs options" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02: "Darker" and the purple at a first start, and "Subtle" and "Accent" for both kinds of tabs (Claude's pick: "Subtle" says what one gets, "No accent" only what is missing). Settings written before keep the look written in them |
| CL127 | NEW **The X on a project of Home closes its tab too.** The user, 2027-01-02: "also - if I remove a project from home page, remove its tab if it's open" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02: the X does what the X on the tab does (what was typed is saved, a chat goes on until Claude's turn is over, a terminal at rest ends), also for a project in a window of its own. Undo opens the tab again with the files it had, right behind the tab of the project opened last, wherever that one was dragged: gogo opens the pane of an item beside that of the item before it in the list, and Storvald lists the project last. So it is in its old place by chance only. DECIDED 2027-01-02: it stays so. The user, offered that Undo lists the project behind the one whose tab was at its left, which puts the tab in its old place each time: "no need - ok as-is". A project with a file that cannot be saved stays, and shows that file |
| CL128 | NEW **A small effect plays at a command that runs, in place of the ring.** The user, 2027-01-02, with a page of 83 effects made of letters and signs (66 of 72x28, 17 of 232x28) and a list of titles for them: "those are claude anims for commands in progress. Can we add them to show for commands in progress, rewritten in rust/gogo? thoughts on approaches before we start, anything goes". Then, with a picture of a step's line in the chat: "to clarify - they would show instead of the circle bar in the chat pane" | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-02. DECIDED 2027-01-02 by the user ("I agree with all 4. go"): the title beside the effect, in orange; the ring for 2 seconds, then the effect; commands alone; gogo's `template Bullet` takes `width=`. Effects that show something untrue: "leave them out". The 232 wide ones: "small ones only". Found: each effect is a function of the time that says which sign is where, how bright and how large. Of their 88 signs beyond plain letters Roboto Mono has 4; `terminal_signs.rs` draws the lines, blocks and braille, which leaves 13 shapes and 35 Japanese letters. A `template Bullet` has the room of a bullet, and a larger one covers the words beside it, so gogo needs a bullet that moves its item's words. Built: `src/command_effects.rs`, one Rust function an effect, drawn into a `Surface draw=commands` at 25 pictures a second in Claude's orange. 63 of the 66 small ones: left out are Port scan (ports that nobody scanned), Trace closing in and Invisible ink (a line of code with a mistake). Ghost typing and DOS prompt say other words, for theirs were code and `make`. Rain falls in plain letters. Run timer says how long the command has run. An effect shows for whole runs, 20 seconds at least; the rare title comes once in twelve times. While a PC asks for less motion the ring stays. A frame took as long as with the ring: 7.9 ms and 8.1 ms in a test build. Not tried: a real window |
| CL129 | NEW **A file opens in more than one tab, and `Text \| Preview \| Split` over it.** The user, 2027-01-02: "I'd like to have ability to open a file in multiple tabs, like VS code. Let's discuss implementation. Use cases - open markdown and its preview in separate tabs, edit the markdown and preview updates. Also for .gogo files - would like to have a 3-way button "text\|preview\|split" (split is today's preview view) / for markdown Edit - similar Text\|preview\|split" | <span style='color:red'>TODO</span> - in design, waits for the user's go. Today: a pane's key is its file's path, so a file has one tab; its text, undo and what is not saved belong to that tab's page. A `.gogo` preview follows typing with no save (`TypedGogo`), Markdown as it reads does not: it is read again at "Done". Reading Markdown takes about 10 ms a MB (docs/todo-richtext.md). Proposed: one text a file, each tab a view of it with its own caret and scroll place; gogo gets a text that two Documents can show |

## How Storvald runs Claude Code

- <span style='color:deepskyblue'>DECIDED</span> **CL1: Storvald draws Claude's chat in gogo, fed by `claude -p`.**
  The user, 2026-12-15: "what would be a good way to run claude code in
  storvald with nice display? options?", naming a terminal, "some agent
  client server with gogo output (or html?)", a web view, and hosting VS
  Code extensions.
  PROPOSED: Storvald starts `claude -p --input-format stream-json
  --output-format stream-json --verbose --include-partial-messages` in
  the project's folder, reads its JSON lines, and draws the chat in gogo:
  - Claude's reply grows in a `Document` (`append_markdown`; the
    Document card names "an AI's reply that grows a few words at a
    time");
  - each tool call is a row; a permission ask shows Buttons.
  Why: best display, all of it gogo; Storvald stays one file to run, and
  the native `claude` needs no Node; `--session-id`, `--resume`,
  `--fork-session` and `--append-system-prompt-file` give each project
  its sessions and rules (CL16).
  Concerns:
  - The output side is documented: messages `system` (`init`),
    `assistant`, `user`, `stream_event` (words as they come), `result`,
    hook events. On the input side only user messages are documented.
    Permission answers, interrupt and a model change go through a
    control protocol the Python SDK's docs call "a low-level internal
    API. The interface may change in future releases." Official SDKs
    exist for TypeScript and Python only.
  - First cut, so: Storvald sends user messages only, and
    `--permission-mode` and allow rules settle permissions. Permission
    asks inside Storvald come after.
  - Screens only the terminal has (`/login`, `/config`, `/mcp`) stay
    out of reach until CL3.
  - Anthropic announced a meter of its own for `-p` and the Agent SDK on
    subscriptions, then paused it: "We've paused the
    previously-announced changes to Claude Agent SDK usage. For now,
    nothing has changed." If it returns, it applies to CL1 and to ACP
    (CL2). Claude's guess: it would leave the terminal (CL3) alone.
  - The six ways weighed are below, in "The six ways weighed".
  - BUILT 2026-12-18 with step 4 of CL26, Allow, Deny and Stop in it.

- <span style='color:deepskyblue'>DECIDED</span> **CL2: Storvald talks to `claude` through one Rust trait, so ACP can take its place.**
  PROPOSED: the code that starts `claude` and reads its lines sits
  behind one trait. If the internal input format of CL1 changes, an ACP
  client takes its place and the chat page does not change.
  Facts read 2026-12-15: the adapter is `@agentclientprotocol/claude-agent-acp`
  (Apache-2.0, in the agentclientprotocol GitHub organization, not
  Anthropic's), built on the Agent SDK. Its standalone programs need no
  Node; it needs `claude` 2.1.328 or newer. Anthropic's docs do not
  mention ACP, and `claude` has no ACP flag. ACP would also bring other
  agents.
  - BUILT 2026-12-18 with step 4 of CL26: `agent::Agent` in
    `crates/storvald/src/agent.rs`. The chat hears `AgentEvent`s and knows
    none of Claude Code's lines.

- <span style='color:lightgreen'>DONE</span> **CL3: A terminal inside Storvald runs the interactive `claude`.**
  PROPOSED as the second thing to build. It gives every Claude Code
  screen on day one, and is the fallback if `-p` gets a meter of its own
  (CL1). An IDE needs a terminal anyway, for cargo and shells. The
  JetBrains plugin works this way: it "runs the `claude` command in your
  IDE's integrated terminal".
  Facts read 2026-12-15:
  - Windows' ConPTY leaves bits of old output on screen in Claude Code's
    fullscreen mode; `CLAUDE_CODE_ALT_SCREEN_FULL_REPAINT=1` is the
    documented way around it.
  - Shift+Enter needs the kitty keyboard protocol; else Ctrl+J.
  - Fullscreen mode takes mouse events; Claude Code probes the terminal
    for synchronized output at its start.
  Add-on, PROPOSED: Storvald answers as Claude Code's "IDE" (a loopback
  MCP server named `ide`, found through `~/.claude/ide/<port>.lock`), so
  `claude` opens its diffs and reads the selection in Storvald. The docs
  call that connection internal and give other editors no guidance.
  - DECIDED 2026-12-18 (the user): "build the integrated terminal", and
    "any decisions you make list at end for review".
  - DESIGN 2026-12-18 (Claude), for the user to look at once built:
    - A terminal is a pane beside the files and chats. "+ New terminal" and
      "+ New session in a terminal" open one; the windows outside Storvald
      go, with the code for them (one way to do a thing).
    - Parts: `portable-pty` starts the program on a console of its own,
      `alacritty_terminal` reads what it writes into a grid of letters, and
      Storvald draws that grid with gogo's draw commands (`Surface
      draw=commands`). Set aside: `alacritty_terminal`'s own start of a
      program, which cannot leave a variable out (an `ANTHROPIC_API_KEY`,
      CL7).
    - gogo: a `Surface` with `on:key=` takes the keyboard at a press on it
      and hears EVERY key, Tab, Esc and F keys too, before any shortcut of
      a page; Ctrl+Tab alone still changes tabs. No new word: `on:key=`
      already gives an `Input`'s unused keys, and a Surface uses none.
      Set aside: `capture_keys=true`, as `capture_mouse=` is.
    - Copy and paste as in Windows Terminal: Ctrl+C copies when something is
      selected, else it stops the program; Ctrl+V pastes; the right button
      copies a selection or pastes.
    - Shift+Enter sends Esc and Enter, which Claude Code reads as a new
      line (its own `/terminal-setup` sets VS Code up that way).
    - A closed tab ends a terminal at rest. One at work goes on, with its
      row in the side pane, and a press on the row brings it back.
    - Lines, boxes and blocks are drawn, not written: the font has none of
      them, and another font's leave gaps between the lines.
  - BUILT 2026-12-18 (`terminal`, `terminal_draw`, `terminal_keys`,
    `terminal_signs`, `terminal_page`, `Programs::start_on_console`). Seen
    with a real `pwsh` and the real `claude` in it: its box, a second line
    with Shift+Enter, `/help`, `/exit`. Beside the design above:
    - Every terminal ends with Storvald, also after a crash of it. The
      windows outside went on (CL42).
    - A shell is at rest when nothing it started runs; a `claude` when
      Claude Code lists it as `idle`, or when nothing was said in it yet.
      While "Working on" is closed nobody asks, and it counts as at work.
      A closed project ends its terminals at rest too.
    - A program that ends plainly takes its pane with it. One that ends with
      trouble, or does not start, keeps its pane, which says why.
    - A `claude` typed by hand into a shell here has its row in "Working
      on", and a press shows that shell.
    - A program may put a text on the clipboard, and cannot read it.
    - 10,000 lines that scrolled away are kept. A terminal is not among the
      files a project opens with at the next start.
    - The command's window works in Storvald's own data folder, not in the
      one it was started from: Windows looks there for a library of the
      consoles, and deletes no folder a program works in.
    - TurboDot: a press in a page takes the keyboard from the pages in it
      and around it. Until now a chat's box kept it after a press in the
      side pane, and letters typed went there.
    - gogo: a look written straight into the body of a `template` did
      nothing, with no word; it is the error G0022 now, as elsewhere.
    Checks: `crates/storvald/tests/terminal.rs` (one runs a real shell),
    `tests/surface_keys.rs` of gogo,
    `a_surface_that_hears_every_key_gets_the_loops_own_too` of TurboDot.

- <span style='color:deepskyblue'>DECIDED</span> **CL4: gogo controls the chat needs: a multi-line `Input`, a diff view.**
  The prompt box needs more than one line; gogo's `Input` is one line
  today (its card). gogo has no diff view. Whether a `Document` colors
  code was not checked. Not designed.
  - 2026-12-18: Claude proposed `max_lines=` on `Input`. The user asked
    instead: "what about multiline=true and then the # of lines is based
    on the control's height? or is max_lines=auto better to support both
    a line # and height-based? discuss in text and wait for me". Under
    discussion. The diff half is CL27.
  - PROPOSED 2026-12-18 (Claude): `multiline=true`, sized by the words
    gogo has (`height=hug` by default, `max_height=`, `height=fill`, a
    number); no line count. Enter is its own word, `enter=`: `new_line`
    (the default of a multi-line field; Ctrl+Enter commits) or `commit`
    (Enter commits; Shift+Enter writes a new line). `enter` is used
    today only inside a widget's `keys` line. Waits for the user.
  - DECIDED 2026-12-18 (the user): "yes" to `multiline=true` and its
    sizing. Of `enter=` the user said: ""enter" can mean a verb too,
    and we're changing something about the control's behavior
    instead". Picked from four: `commit_on_enter=true`. False by
    default in a multi-line field (Enter writes a new line, Ctrl+Enter
    commits); true, Enter commits and Shift+Enter writes a new line. A
    one-line `Input` always commits on Enter, so the build refuses the
    word there. Set aside: `commit_key=enter`, `enter_key=commit`,
    `accepts_enter=false` (WPF's `AcceptsReturn`).
  - BUILT 2026-12-18 with step 4 of CL26 (`docs/REFERENCE.md`, "An Input
    of many lines"; the refused words are G2040). Not in it: a finger's
    drag scrolls nothing inside the field, Ctrl+Left and Ctrl+Right do not
    jump a word, no undo (no `Input` has one), and a phone's keyboard is
    set as for one line.

### The six ways weighed (2026-12-15)

| # | Way | Main pros | Main cons | Subscription |
|---|---|---|---|---|
| 1 | gogo chat over `claude -p` (CL1) | Best display, all gogo; one file to run, no Node; `Document.append_markdown` fits; sessions match MP13 | Permission answers and interrupt use an internal format; terminal-only screens out of reach; needs a multi-line `Input` and a diff view | Works today; exposed if the paused meter returns |
| 2 | gogo chat over ACP (CL2) | Same display as 1; a published protocol with tool calls, diffs and permission asks; other agents come along | A second program to carry or download; adapter not Anthropic's, trails Claude Code; no ACP in Anthropic's docs | Same as 1, built on the Agent SDK |
| 3 | Terminal inside Storvald (CL3) | Every Claude Code feature at once; also runs cargo, shells, other agents | Display stays a terminal: one font, no gogo look; large build; ConPTY needs the full repaint | Plain interactive use of the plan |
| 4 | Web view | Browser engine draws Markdown, code, diffs | A second UI toolkit; a child window gogo cannot draw over; slower start; still needs 1 or 2 for the data | As the way underneath; claude.ai sign-in inside Storvald's own web view unclear |
| 5 | Host the VS Code extension | Anthropic's own chat panel, kept current by Anthropic | Needs Node, part of the `vscode` API, a web view; breaks with any update; license for use outside VS Code not in the docs | Shares the CLI's login and plan limits |
| 6 | Storvald's own agent on the Messages API | Full control of the loop and the display | Loses skills, `CLAUDE.md`, hooks, MCP | Not possible: API key only |

PROPOSED: 1 first, 3 second, 2 kept open by CL2; 4, 5 and 6 set aside.
The user has not said (Q1).

## Sign-in and billing

- <span style='color:deepskyblue'>DECIDED</span> **CL5: Claude through the user's subscription first, an API key optional.**
  The user, 2026-12-15: "consider I want to use claude mainly through
  subscription, optionally through api".
  Facts read 2026-12-15:
  - A `claude` Storvald starts reads the same saved login as a terminal,
    with no extra step. Signed in with the plan, `-p` and the Agent SDK
    "still draw from your subscription limits".
  - The monthly API credits of Max, Ultra and Team plans cover `-p` only
    with an API key from the linked Console organization.
  - Each background session (`claude --bg`) "uses your subscription
    quota independently".
  - Of the six ways, only Storvald's own agent (way 6) cannot use the
    subscription.

- <span style='color:deepskyblue'>DECIDED</span> **CL6: Storvald shows no sign-in of its own; it starts the user's own `claude`.**
  Anthropic's legal page permits "an end user ... signing in to the
  unmodified Claude Code binary with their own Claude subscription". It
  forbids: "Anthropic does not permit third-party developers to offer
  Claude.ai login into their own applications, or to route requests
  through Free, Pro, Max, or Ultra plan credentials on behalf of their
  users. Moreover, developers may not collect, store, or intermediate
  Claude.ai credentials or session tokens".
  PROPOSED: Storvald runs `claude auth login` and `claude auth status`
  for the person, and never reads or keeps a token. Storvald's name
  never carries "Claude Code". That an app may run `claude auth login`
  is Claude's reading of the page, not a sentence in it.
  - DECIDED 2026-12-18 (the user): as proposed.

- <span style='color:deepskyblue'>DECIDED</span> **CL7: Storvald sets the environment of each `claude` it starts for the sign-in picked.**
  Facts read 2026-12-15: `ANTHROPIC_API_KEY` wins over the subscription
  login, and with `-p` "the key is always used when present". `--bare`
  never reads the subscription login, though the docs recommend it for
  scripted calls.
  PROPOSED: with the subscription picked, Storvald removes
  `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN` from the started
  process's environment; with the API key picked, it sets
  `ANTHROPIC_API_KEY`. Storvald never passes `--bare`.
  USER SEES without it: a key left set on the PC bills the API in
  silence while the person believes the plan pays.
  - DECIDED 2026-12-18 (the user): as proposed.

- <span style='color:orange'>LATER</span> **CL8: Ask Anthropic before Storvald is sold.**
  Whether Storvald is sold is open (AD4). The docs do not settle an app
  that starts the user's own signed-in `claude`, beyond CL6's quote.
  They also say: "Customers may not pay for, resell, or intermediate
  Claude usage on their end users' behalf", and send other questions to
  Anthropic's sales.

## Rules and memory

- <span style='color:deepskyblue'>DECIDED</span> **CL9: Rules and memory at three levels, checked into the project's Git.**
  The user, 2026-12-15: "I'd like to have multiple "memory" hierarchies,
  effectifely a md file and skills, some set by human some by AI,
  collaboratively." "I don't want memory stored for claude project, but
  checked into repo of the storvald project instead". The levels, in
  the user's words:
  - "system -> storvald system skills + rules-system.md, somehow passed
    to underlying AIs. rules.md has the human/AI sections as any other
    rules file; memory-system.md"
  - "project -> per project skills + rules-project.md +
    memory-project.md"
  - "session -> memory/important stuff for current session, some parts
    can be "promoted" to project to system level"
  Also in MP13 of the master plan.

- <span style='color:deepskyblue'>DECIDED</span> **CL10: Two files at each level, the person's and a shared one, shown as one page.**
  The user, 2026-12-15: "two files as one are ok."
  Why Claude proposed two files: Claude Code refuses an edit by file
  (CL17), not by a section inside one. The person's file is
  `rules-project.md` (the user's name); the shared one is
  `rules-project-ai.md` (Claude's name). The system and session levels
  follow the same pattern. Storvald shows each pair as one page.

- <span style='color:deepskyblue'>DECIDED</span> **CL11: A rule the AI writes applies at once.**
  The user, 2026-12-15: "rules apply right away." No accept step. Each
  rule the AI writes carries its date and the person's words it came
  from, so a passing remark that became a rule is easy to find and
  delete.

- <span style='color:deepskyblue'>DECIDED</span> **CL12: Rules and memory kept apart.**
  PROPOSED: rules are short and read whole at every start. Memory is a
  short index read at the start, with one small file per fact, read when
  needed.
  Why: the Fantasia project's Claude memory holds about 177 files
  (790 KB) today, and 17 of its 119 index lines say "READ": they are
  rules kept as memory.
  Open (Q3): Claude Code's own memory reads an index named `MEMORY.md`
  in its memory folder (the first 200 lines or 25 KB, at the start); the
  user named the file `memory-project.md`.
  - DECIDED 2026-12-18 (the user, Q7: "layout works"): Q3 is answered
    by the layout of CL24. The AI's project memory is Claude Code's own
    (`MEMORY.md` and a file a fact) in `.storvald/memory-project-ai/`,
    through `autoMemoryDirectory`; the person's is `memory-project.md`.

- <span style='color:red'>TODO</span> **CL13: Which text wins when two disagree.**
  PROPOSED: the person's file wins over the shared one; then session
  over project, and project over system.

- <span style='color:red'>TODO</span> **CL14: System level: what Storvald ships is read-only; the person's own layer sits on top.**
  PROPOSED: Storvald's system skills and its own system rules are
  read-only. The person's `rules-system.md` and `memory-system.md` sit
  on top, in the person's data folder, never in the Storvald
  repository, so an update of Storvald never overwrites them and they
  never ship to others. [TODO-main.md](TODO-main.md) has the same point:
  "System skills are read-only, with your own layer on top."

- <span style='color:red'>TODO</span> **CL15: Session notes stay out of Git; "promote" moves a line up a level.**
  Promote is the user's idea (CL9). PROPOSED: a session's notes live in
  `<project>/.storvald/sessions/<session>/`, which Git ignores.
  "Promote" moves a line up a level, so no second copy exists. The AI
  may suggest a promotion; the person presses it.

- <span style='color:deepskyblue'>DECIDED</span> **CL16: How each level's files reach Claude.**
  PROPOSED, from the docs read 2026-12-15:

  | Part | How | Limit |
  |---|---|---|
  | System rules | `--append-system-prompt-file` | An edit applies after a compaction or in a new conversation; `--resume` reuses the first one |
  | System skills | `--plugin-dir` | Skill names become `/storvald:doc`; an added folder (`--add-dir`) keeps plain names (Q4) |
  | Project rules | `@` lines in the project's `CLAUDE.md` | Four `@` hops at most; also works without Storvald |
  | Project skills | the project's `.claude/skills` | none known |
  | Project memory | setting `autoMemoryDirectory`, an absolute path, passed with `--settings` | Index named `MEMORY.md`; first 200 lines or 25 KB read at the start |
  | Session notes | a `SessionStart` hook; it runs again after a compaction | 10,000 characters |

  Why system rules go by the appended system prompt: Claude Code hands
  `CLAUDE.md` to Claude as a user message after the system prompt.
  - DECIDED 2026-12-18 (the user, Q7: "layout works"): as the table of
    the example of CL24 has it. Q4: the shipped skills are a plugin
    (`/storvald:doc`); the person's own system skills keep plain names
    through `--add-dir`.

- <span style='color:red'>TODO</span> **CL17: Claude cannot change the person's file.**
  PROPOSED: a deny rule `Edit(<path of the person's file>)` in the
  project's settings. Docs read 2026-12-15: `Edit(...)` rules also stop
  Write; with `-p`, a project's deny rules apply at once, even in a
  folder never trusted. They stop a shell command only when Claude Code
  can read the command (`cat`, `sed`, `tee`, a redirection). So Storvald
  also compares the person's file with the last version it saw, and
  shows a change the person did not make.
  USER SEES without it: a rule of theirs changed by the AI, found only
  when Claude acts against it.

- <span style='color:deepskyblue'>DECIDED</span> **CL18: Memory checked into a public repository.**
  The Storvald repository is public by Claude's notes (not checked on
  2026-12-15). A memory checked in is published, with quotes from the
  user and facts about their PC. PROPOSED: AI memory gets a look before
  each commit, and a folder Git ignores keeps private facts. Open (Q5):
  which facts are private.
  - DECIDED 2026-12-18 (the user, Q5): private, in a file ending
    `.private.md` that Git ignores: the person's name, email and quoted
    words, the paths, drives and devices of their PC, account and store
    ids. Public: facts about the code. Rules files carry the person's
    quoted words (CL11) and stay public.
  - CHANGED 2026-12-18 (the user): "I like the rule "Assume every repo is
    public" - it can switch anytime." Every repository is treated as
    public, private ones (Fantasia's) included; there is no check of a
    repository's visibility.
  - PROPOSED 2026-12-18 (Claude), after the user: "it's not obvious that
    the private stuff will be private" (of a split where the top of the
    memory folder is private): two named folders. `memory/ai/private/` is
    Claude Code's own memory (`autoMemoryDirectory`), with its own
    `MEMORY.md`, and Git ignores it: a fact Claude writes without
    thinking stays private, and private titles stay out of the public
    index. `memory/ai/public/` is committed, with a `MEMORY.md` loaded by
    an `@` line in `.claude/CLAUDE.md`; Claude moves a fact there on
    purpose. Storvald's saves (CL32) copy each project's `private/`, since
    Git keeps no copy. Set aside: `*.private.md` and a `private/` folder
    beside public files at the top, where a forgotten mark publishes.
    Waits for the user.
  - DECIDED 2026-12-18 (the user): "yes", in all three places: the
    Storvald repository, Fantasia's `PaintTest1/.claude/`, and the system
    level `~/.claude/memory/ai/` (both indexes loaded by `@` lines in
    `~/.claude/CLAUDE.md`). Sorted the same day: a file went public only
    when it held no path, no name or email, no account, store or device
    word, no word "user", and no quote after "said", "asked" or "wrote".
    Public: Storvald 4 of 19, Fantasia 9 of 98, system 1 of 43.
  - ADDED 2026-12-18 (the user): "Add a system rule for storvald to treat
    any repo as public". It is the first rule of the system set (CL32),
    `crates/storvald/system/rules/treat-repos-as-public.md`, and covers
    committed files, commit messages and pull requests, not memory alone.
  - REVIEWED 2026-12-18 (the user: "review each of the private
    memories/rules one by one", "also review all public stuff first"):
    Claude read all 146 private files and the public ones; the word scan
    above had kept too much private. 60 moved to `public/`: Fantasia 45,
    system 13, Storvald 2. A phone's model (OnePlus, S24) counts as
    public, since committed docs name the models; a serial number does
    not. 56 of the private rest would pass without a quote, a path or a
    serial number; they stay private until the user says so. An index
    file that lists both kinds is split in two, so no private title shows
    in `public/`.
  - CHANGED 2026-12-18 (the user): "user exact words are ok btw as long
    as they don't mention private info email etc - re-review with that in
    mind", and "update storvald system rule on how to determine
    private/public going forward. I'd like to make sure /public memory is
    very useful". Quoted words are public now; this replaces the "quoted
    words" of the first decision above. The system rule
    `treat-repos-as-public.md` holds the whole test: what stays out (new
    in it: other people, plans not made public, permissions the person
    gave), public as the normal place, with the private part left out,
    and how to write a public fact (for someone who has only the
    repository: what is true now, why, how to apply it). A graphics
    card's model counts as public, as a phone's does. The re-review: 83
    of 107 cuts undone, and 17 of the 28 files kept private pass too, 10
    of them after a cut. 72 private files are ready to move; they wait
    for the user's word.
  - MOVED 2026-12-18 (the user: "yes"): the 72 files are public. Three
    Storvald memories that are mostly about FanRust went to Fantasia's
    public folder. Links from a public file to a private or deleted one
    were removed. Public now: Fantasia 96, system 40, Storvald 12.
    Private: Fantasia 6, system 3, Storvald 4. Four of the private ones
    are long records; the facts that are still true could become short
    public files, PROPOSED (Claude), waits for the user.
  - DONE 2026-12-18 (the user: "yes"): Storvald has no private memory
    left. Its four files were records of finished work. Their layout
    traps were tried on today's code; what is still true went into
    `docs/REFERENCE.md`, `docs/gogo-spec.md`, the comment of
    `Page::frame`, and Fantasia's public memory.
  - CHANGED 2026-12-18 (the user): "I'd like to avoid private stuff,
    unless needed", "helps with reuse". The system rule says it now, and
    a doubtful part is left out of a public fact instead of keeping the
    whole fact private.
  - CHANGED 2026-12-18 (the user: "drop"): what the person allows ("you
    may push", "the test phone is free") is public too, written as a rule
    of the project. Fantasia's private folder is empty since.

- <span style='color:deepskyblue'>DECIDED</span> **CL19: A first trial in the Storvald repository, before any screen exists.**
  PROPOSED 2026-12-15: in the Storvald repository, the two project rules
  files (CL10), the `@` lines in `.claude/CLAUDE.md` that load them, the
  `Edit` deny rule on the person's file (CL17), and project memory in a
  folder Git ignores, through `autoMemoryDirectory` in
  `.claude/settings.local.json`. It shows whether Claude Code behaves
  as its docs say, and the user can use it at once. Only sessions opened
  in the Storvald folder change. Facts about Storvald in the Fantasia
  project's memory today need sorting by hand.
  Open with it: `.claude/CLAUDE.md` and `.claude/rules/*.md` exist today
  (AD28); which of them become the person's file?
  Asked 2026-12-15: "Want me to set up that trial in the Storvald repo";
  the user answered the two questions of the same message (CL10, CL11),
  not this one.
  - DECIDED 2026-12-18 (the user): the trial is step 1 of CL26 (Q8).
    `.claude/CLAUDE.md` and `.claude/rules/*.md` move word for word into
    `.storvald/rules-project.md`, the person's file, which Claude cannot
    edit; `.claude/CLAUDE.md` keeps only the `@` lines. A rule the person
    asks Claude to add goes into `rules-project-ai.md`.

- <span style='color:orange'>LATER</span> **CL20: Other AIs read the same files.**
  The user: rules "somehow passed to underlying AIs". The files are
  plain Markdown, so each agent needs only its own way of loading them.
  Facts read 2026-12-15: Claude Code reads `AGENTS.md` only when no
  `CLAUDE.md` exists (since 2.1.277); Codex reads `AGENTS.md`; Gemini
  CLI reads `GEMINI.md` unless told another name. Not designed.

## The side pane and the order of building (2026-12-18)

Facts read 2026-12-18 in `claude --help` of version 2.1.348 on the
user's PC:

- `claude agents --json` does "Print active sessions (interactive and
  background) as a JSON array and exit (for scripts; works without a
  terminal)". `--cwd <path>` keeps the ones started under a folder.
  Each has `pid`, `cwd`, `kind`, `startedAt`, `sessionId`, `name` and
  `status` (`idle` and `busy` seen). A session open in VS Code is in it.
  One call took 0.17 s.
- `--permission-prompts none` with `-p`: "anything that would prompt is
  denied automatically; the permission mode still decides everything
  else".
- `-n, --name <name>` names a session, as `/resume` and `claude agents`
  show it.

- <span style='color:deepskyblue'>DECIDED</span> **CL21: The project page's side pane lists five things: Agents, Terminals, Todos, Skills & rules, Files.**
  The user, 2026-12-18: "for the File pane I propose to have multiple
  roots - Intelligence - will track open sessions with claude code (and
  maybe other AIs in the future. Will also have option for "new
  session" - Skills/memory/system - showing the various skills etc. -
  TODO-s - a file view filtered down to todo*.md only - Terminals - for
  starting new terminal window - Files - the current files tree".
  PROPOSED (Claude):
  - One Tree; each list is a row at level 0 that opens like a folder.
    The order: Agents, Terminals, Todos, Skills & rules, Files. Files is
    last because it is the longest: opened deep, it would push the
    others out of view.
  - "Agents" for the user's "Intelligence": it says what the rows are,
    and matches `claude agents`. "Skills & rules" holds System and
    Project, each with Rules, Memory and Skills.
  - Todos lists every `todo*.md` with its progress; closed trackers
    (`todo-DONE-*.md`) sit in a "Done" row at its end. CHANGED 2026-12-19:
    those at 100 %, whatever their name (CL59).
  - "+ New session" and "+ New terminal" are rows, so the keyboard
    reaches them.
  - A row's key carries its list (`files/src/main.rs`,
    `agents/<session id>`): a todo file is in two lists.
  - The pane's tab title "Files" no longer fits; its new name and its
    icon (GT52 in todo-gogo-tools.md) are settled with this.
  Concern: an Agents row can still scroll out of view under a tall open
  Files list. If that bites, the Tree keeps an open list's own row at
  its top while its rows scroll (a gogo design, to the user first).
  Mock-up: `side-pane.txt` in the example of CL24.
  - DECIDED 2026-12-18 (the user, Q6): "keep Intelligence". The list
    of sessions is named Intelligence, not Agents, in CL22 too. The
    other points above stay PROPOSED.
  - DECIDED 2026-12-18 (the user): the other points as proposed. The
    first list is named "Working on" (the user's name, in place of
    "Intelligence"): its rows are pieces of work, each with an AI on
    it, and the name still fits when other AIs join. The pane's tab
    becomes "Project" with the folder icon (GT52 in
    todo-gogo-tools.md).

- <span style='color:deepskyblue'>DECIDED</span> **CL22: The Agents list comes from `claude agents --json --cwd <project>`.**
  PROPOSED: a thread runs it every 2 seconds while the project's page
  shows, and wakes the window only when the list changed. It lists
  sessions started anywhere: Storvald, a terminal, VS Code. A session
  running elsewhere shows read-only ("in VS Code, idle"): two programs
  typing into one conversation would mix it up. Past sessions sit in an
  "Earlier" row: those Storvald started, from its session folders
  (CL24). Claude Code keeps past sessions only in its own transcript
  files, whose format is not documented.
  - DECIDED 2026-12-18 (the user): as proposed, in the list named
    "Working on" (CL21).

- <span style='color:deepskyblue'>DECIDED</span> **CL23: "New session" and "New terminal" first open a terminal window outside Storvald.**
  PROPOSED: "New session" starts the interactive `claude` with `--name`,
  `--session-id` and the level files of CL16, in a new terminal window
  in the project's folder; it shows in Agents at once (CL22). "New
  terminal" starts `pwsh` there. Why first: every Claude Code screen
  works on day one, it is plain interactive use of the plan (CL1's
  concern about a meter for `-p`), and the Agents and Terminals lists
  are tried before the chat exists.
  Gotcha: once Windows Terminal hosts such a window, Storvald may fail
  to bring it to the front; a press on its row then shows nothing.
  Later: the chat in Storvald (CL1) takes over "New session"; a terminal
  inside Storvald (CL3) takes over "New terminal".
  - DECIDED 2026-12-18 (the user, Q8): "yes".

- <span style='color:deepskyblue'>DECIDED</span> **CL24: Where each level's files lie on disk.**
  PROPOSED, an example for review (made 2026-12-18 in Claude's
  scratchpad, not kept in this repository):

  ```text
  %LOCALAPPDATA%\Storvald\shipped\<version>\   storvald.exe writes it; read-only
      .claude-plugin\plugin.json               a plugin named "storvald" (Q4)
      rules-storvald.md                        where the AI writes what it learns
      skills\<name>\SKILL.md                   /storvald:doc and the others
  %APPDATA%\Storvald\                          the person's system level; no Git
      rules-system.md, rules-system-ai.md
      memory-system.md
      memory-system-ai\MEMORY.md               and one file a fact
      .claude\skills\<name>\SKILL.md           the person's own; plain names
  <project>\                                   in the project's Git
      CLAUDE.md                                @ lines to the three .storvald files
      .claude\settings.json                    Edit deny rules on the person's files
      .claude\skills\<name>\SKILL.md           project skills
      .storvald\rules-project.md, rules-project-ai.md
      .storvald\memory-project.md
      .storvald\memory-project-ai\MEMORY.md    and one file a fact; *.private.md ignored
      .storvald\sessions\<date>-<name>\        ignored by Git
          session.toml                         its Claude conversation ids
          memory-session.md, memory-session-ai.md
          chat.jsonl                           Storvald's copy of the stream
  %LOCALAPPDATA%\Storvald\run\<session id>\    made at each start of claude
      system.md                                --append-system-prompt-file
      settings.json                            --settings: memory folder, hook, denies
  ```

  Choices in it:
  - Q3: Claude Code's own memory, moved into the project by
    `autoMemoryDirectory`, so Claude Code keeps writing memory by itself.
  - Q4: a plugin, so `/storvald:doc`.
  - Rules and memory in `.storvald/`, a folder of no one AI (CL20).
    Skills in `.claude/skills/`, where Claude Code finds them in any
    terminal.
  - A session folder lists several conversations: one piece of work
    spans several (TODO-main.md: "Task as the unit, not session").
  - DECIDED 2026-12-18 (the user, Q7): "layout works".
  - CHANGED 2026-12-18 by CL31: rules, memory and skills move into
    `.claude/`, in folders by author; the system level moves to
    `~/.claude/`. Sessions stay in `.storvald/sessions/`.

- <span style='color:deepskyblue'>DECIDED</span> **CL25: The chat's first cut: auto mode decides, nothing is asked.**
  PROPOSED: the chat of CL1 starts `claude -p` with `--permission-mode
  auto --permission-prompts none`. Auto mode lets most work through;
  what it refuses is denied, and Claude says so in its reply. No
  internal format is used (CL1's concern). Asks with Buttons and an
  interrupt come next, through the control format, behind CL2's trait.
  Also PROPOSED for the chat:
  - A thread reads `claude`'s lines and wakes the window through
    TurboDot's `Waker` (`crates/turbodot/src/hooks.rs`), so a waiting
    chat draws no frames.
  - Storvald keeps every line in the session's `chat.jsonl` (CL24), so a
    resumed chat redraws without reading Claude Code's transcripts.
  - A Windows job object ends every `claude` Storvald started when
    Storvald ends, a crash included.
  - Tests replay a recorded stream through the same reader: no network,
    no use of the plan.
  - A code fence marked `diff` colors its lines in a `Document`: an
    edit shows before a diff view exists (CL4).
  - DECIDED 2026-12-18 (the user), with one change: "do the prompts
    too, if auto mode denied, show some UI to approve/reject. I can
    test that manually when back." So the first cut keeps
    `--permission-prompts host` (the default): Storvald answers each
    permission question of `claude` through the control format,
    behind CL2's trait, with Allow and Deny in a bar above the prompt
    box (CL27). Whether auto mode hands a refusal to the host as a
    question, or denies it outright, is seen in a real run; the user
    tries it by hand. The copy of the chat is CL28.

- <span style='color:deepskyblue'>DECIDED</span> **CL26: The order of building.**
  PROPOSED, each step usable on its own:
  1. The trial of CL19 in this repository: the project half of CL24.
  2. The side pane's lists that need no AI: Todos, Skills & rules, Files
     (CL21).
  3. Agents and Terminals with outside windows (CL22, CL23), and the
     level files reaching Claude (CL16).
  4. The chat in Storvald (CL1, CL2, CL25). It needs a multi-line
     `Input` (CL4): a gogo design, to the user first.
  5. Asks with Buttons, interrupt and resume (CL25).
  6. A terminal inside Storvald (CL3).
  - DECIDED 2026-12-18 (the user, Q8): "yes".
  - DECIDED 2026-12-18 (the user): steps 1 to 4 in the night of
    2026-12-18; the asks of step 5 move into step 4 (CL25). Real runs
    allowed for checks: `claude agents --json`, one real `claude`
    window opened from Storvald, at most 5 tiny `claude -p` runs
    ("reply OK") to record a real stream. Tests use a recorded stream.
  - DECIDED 2026-12-18 (the user), before the second night:
    - Stop, and going on with an old chat, move from step 5 into step 4
      ("yes").
    - Once the chat works, "+ New session" opens the chat, and "+ New
      session in a terminal" stays below it until the user has used the
      chat for a while ("do with your recommendation").
    - 6 to 10 more small real `claude` runs, beside the 3 of step 1:
      Allow, Deny, an edit, Stop, going on with a chat.
  - BUILT 2026-12-18: step 2. The pane "Project" holds one Tree with
    Todos, "Skills & rules" and Files; "Working on" and Terminals come
    over them with step 3. Claude's choices, for the user to look at:
    - A project opened the first time shows Files open, the others closed;
      after that each list is as it was left, its rows in the first frame.
    - In "Skills & rules" a folder says whose its files are: "Yours"
      (`human/`), "Claude's" (`ai/`), "Storvald's" (`storvald/`),
      "Public" and "Private" (`memory/ai/`). Any other folder keeps its
      name. A folder with nothing but an index is not listed, and a number
      at the right counts files without the index.
    - A picked tab selects its file in Files, or in another list that is
      open. A list the person closed stays closed.
    - The pane's name in the page is `sidePane` (was `fileTree`), so its
      width goes back to 300 once.
  - BUILT 2026-12-18: step 3. "Working on" and Terminals, the box for a
    session's name, the project's set-up (CL33), Storvald's rules and
    skills written where `claude` reads them (CL32, CL16), a session's
    notes told to Claude at its start. Claude's choices, for the user to
    look at:
    - The list is asked for every 2 seconds while "Working on" is open and
      the project's tab is picked, every 15 while the person is in another
      window, and not at all when it is closed: each look starts a program
      of 0.2 seconds.
    - A press on a session brings its terminal to the front, also one
      Storvald did not open. One in an editor has no window of its own:
      the side pane says so.
    - "Earlier" goes on with a session where it was left (`--resume`).
    - A session's file is `session.json`, not `.toml`: Storvald's other
      files are JSON. `.storvald/sessions/` holds a `.gitignore` of its
      own, so no file of the project changes for it.
    - "Yes" to the memory question also copies what Claude has learned of
      the project until now, or it would have forgotten it. The old files
      stay where they were.
    - Nothing is written into a project on a PC with no `claude`.
    - TurboDot got `start_with_hooks`: a program's own threads can wake its
      window, with no frame drawn meanwhile.
    Checked with the real `claude` (2.1.352): the list, one window opened
    and brought to the front, also inside Windows Terminal. Not seen: that
    window's session in the list. It had no line in Claude Code's own
    files either: most likely it waited for "Do you trust this folder?",
    which Claude Code keeps by the path's letters (`d:/games/…` is trusted
    on that PC, `D:/games/…` is not).
  - BUILT 2026-12-18: step 4, PENDING - the user's own look (the bar with
    Allow and Deny, the chat's look). "+ New session" opens a chat in a
    pane beside the files; "+ New session in a terminal" stays below it.
    Claude's choices, for the user to look at:
    - `claude` starts with a new session. A chat opened again only shows
      what was said; its `claude` starts with the next message
      (`--resume`).
    - Enter sends, Shift+Enter starts a line, Esc or "Stop" stops Claude.
    - What is said while Claude works waits in Storvald ("Goes when Claude
      is done: …") and goes once the turn is over. A row each since
      2026-12-22 (CL74).
    - A closed tab stops no work: Claude ends its turn, then its program
      ends. An open chat at rest keeps its program.
    - A chat that asks says `asks` in its row, in the color of a warning.
    - A tool is a line with a link to its file; a command shows the first
      12 lines it wrote, an edit the first 60 lines it changed.
    - The talk follows its newest words until the person scrolls back.
    - Claude's own form for questions with choices is turned off: nothing
      here draws it yet. Claude asks in its reply.
    - An empty name: Claude Code names a session in a terminal by itself,
      and a chat only when asked, so Storvald asks for it with the first
      message (`generate_session_title`, as Claude Code's own editor
      extension does; in no document). Until then the chat is called by
      its date. The name Claude Code's list makes up before that
      (`moon-lander-53`) is passed over, for a terminal's session too.
    - A chat that was going on in a terminal outside Storvald misses what
      was said there (CL28).
    - Claude Code deletes a conversation nobody used for a month. A message
      in such a chat says so in the talk, and starts a new conversation
      with that message.
    Checked with the real `claude` (2.1.352), 5 small runs on Haiku: a
    message, a file written, an edit, Allow, Deny, Stop, a message after
    it, going on with an old chat, the name, and that its `claude`
    ends when Storvald is killed. `claude agents --json` lists such a chat
    too. Not seen: a question in auto mode, which let every tool of these
    runs through. The tests replay one of the runs
    (`crates/storvald/tests/streams/`).
  - BUILT 2026-12-18: step 6 (CL3). The windows outside Storvald of step 3
    are gone.

- <span style='color:deepskyblue'>DECIDED</span> **CL27: The chat shows a conversation in one growing `Document`.**
  DECIDED 2026-12-18 (the user), as Claude proposed it: the whole
  conversation is Markdown in one `Document`, which grows as words
  arrive (`append_markdown`). The reader selects and copies across all
  of it; only what is in view is laid out. Each tool call is a line with
  a link to its file (`Edit src/boss.rs:88`). An edit shows as a code
  fence marked `diff`, its added lines green and its removed lines red:
  gogo's code colors gain a diff (`Syntax::Diff` beside `Syntax::Gogo`).
  Permission questions (step 5 of CL26) sit in a bar above the prompt
  box, not in the text.
  Set aside: a List with a row for each message and tool call, which
  needs rows of different heights in a List first.
  - BUILT 2026-12-18 with step 4 of CL26.

- <span style='color:deepskyblue'>DECIDED</span> **CL28: Storvald's copy of a chat: what it keeps, and how it opens fast.**
  The user, 2026-12-18: "talk about keeping chat.jsonl copy - pros/cons?
  and do we read it from the end for instant load?"
  PROPOSED (Claude):
  - One line of `chat.jsonl` per finished piece the chat shows (a
    message, a tool call's line, a diff), as Markdown with its time
    and its author. Not the raw stream: words still arriving are not
    kept, and a tool's long output keeps its first lines only.
  - Pros: a chat opens with no Claude Code transcript, whose format is
    not documented; the copy lies in the project's session folder, so
    `claude purge` leaves it; a reopened chat looks as it did.
  - Cons: a second copy on disk (kept small, as above); turns taken
    outside Storvald are missing (a line says "continued outside
    Storvald"); a crash can tear the last line (skipped on read).
  - Opening: a chat opens at its end. Measure first: read the whole
    copy on the Document's reader thread, with the largest real
    session written in this shape. If its last lines miss the next
    frame, read the last 64 KB first and the rest above it after,
    which needs a `prepend_markdown` in gogo. One line a piece keeps
    that possible.
  - DECIDED 2026-12-18 (the user): "yes".
  - BUILT 2026-12-18 with step 4 of CL26. Measured: a chat of 12,000
    pieces (2.2 MB) is on the screen 28 ms after Storvald shows its
    project, so all of it is read at once. Not built: the line "continued
    outside Storvald".

- <span style='color:deepskyblue'>DECIDED</span> **CL29: Nothing of this slows Storvald's start.**
  The user, 2026-12-18: "also startup perf is important".
  PROPOSED (Claude):
  - No `claude` starts with Storvald. A chat's `claude` starts on a
    thread when its tab opens, so the first message does not wait for
    it; a chat of an ended session starts none until a message is
    sent (`--resume`).
  - `claude agents --json` first runs on a thread after the first
    frame; until it answers, "Working on" shows the sessions known
    from the session folders.
  - The shipped skills are written to their folder once per version,
    on a thread, when the first session starts.
  - A chat tab open at start reads its copy on the Document's thread.
  - Start times (`scripts/start-times.ps1`) are measured before and
    after each step of CL26.
  - DECIDED 2026-12-18 (the user): "yes".
  - Measured 2026-12-18, this repository open in Storvald, 12 starts each,
    before step 2 and after step 4: the first frame 23 and 24 ms, the
    window 61 and 57 ms, the first frame the GPU drew 397 and 397 ms.

- <span style='color:deepskyblue'>DECIDED</span> **CL30: A session's folder: date and time, then Claude's name.**
  The user, 2026-12-18, asked whether "+ New session" should ask for a
  name first: "can we do date+time+claude's name? and start at once".
  So "+ New session" starts at once, in a folder named by date and
  time (`2026-12-18-2214`; `-2` added if that is taken). Claude Code
  names the session after its first message, as `claude agents` shows.
  Once the session has ended, Storvald adds that name to the folder's
  (`2026-12-18-2214-boss-fight`: small letters, a dash between words,
  at most 40 letters).
  Why only once it ended (Claude's detail, to be checked by the user):
  while it runs, Claude writes its session notes, and the
  `SessionStart` hook reads them, by the folder's path.
  - DECIDED 2026-12-18 (the user), in place of the above: "let's keep
    the folder name. and have a session name when we create new
    session, empty will mean claude auto-names and folder is just
    date+time." So "+ New session" asks for a name, which may stay
    empty. A folder is named once and never renamed: date and time,
    then the name typed (`2026-12-18-2214-boss-fight`), or date and
    time alone when none was typed (`2026-12-18-2214`), when Claude
    Code names the session itself. Set aside: renaming the folder once
    the session ends, at its first pause, or at once.
  - DECIDED 2026-12-18 (the user: "go with your recommendation"): the name
    is typed in a small box like the one of Ctrl+P: Enter starts the
    session, an empty name is fine, Esc closes the box.

- <span style='color:deepskyblue'>DECIDED</span> **CL31: Rules, memory and skills live in `.claude/`, one topic a file, in a folder by author.**
  The user, 2026-12-18, after step 1 put every rule in one file of 438
  lines: "I think rules/project/... is better now that I saw the git
  diff, otherwise we get huge files", and "goal is easy to
  use/read/write/maintain ... what happens if user runs claude outside
  of storvald?"
  Facts read 2026-12-18 in Claude Code's docs (memory, permissions,
  plugins and hooks pages):
  - Every `.md` under `.claude/rules/` loads at the start, "discovered
    recursively". A file with `paths:` at its top loads only when
    Claude reads or edits a matching file. `~/.claude/rules/` "apply to
    every project".
  - An `@` import names one file; no folder, no pattern.
  - A plugin cannot carry text that always loads: "put them in a
    skill".
  - `autoMemoryDirectory` is read from any settings file and must be
    absolute or start with `~/`.
  - A deny rule always beats an allow rule; `/x` in a project's
    settings is from the project's folder.
  So rules outside `.claude/` would need an `@` line kept for every
  file, and a `claude` started outside Storvald misses a file without
  one. Other AIs cannot take folders either: Storvald writes their file
  (`AGENTS.md`) from these folders, wherever they are.
  The shape, the same at the project and the system level:

  ```text
  rules/human/<topic>.md    the person's; Claude cannot edit them
  rules/ai/<topic>.md       Claude's; each line dated, with the person's words
  memory/human/             MEMORY.md and a file a fact, the person's
  memory/ai/                Claude Code's own memory: MEMORY.md and a file a fact
  skills/<name>/SKILL.md
  ```

  - The project level is the project's `.claude/`, with `CLAUDE.md`
    (who writes where, `@memory/human/MEMORY.md`), `settings.json` (deny
    `Edit` on `rules/human/**` and `memory/human/**`) and
    `settings.local.json` (this PC's `autoMemoryDirectory`, CL33).
    `.storvald/` keeps only `sessions/` (CL30), with `notes-human.md`
    and `notes-ai.md`.
  - The system level is `~/.claude/` (S1): every `claude` on the PC
    loads it, in Storvald or not. Set aside: `%APPDATA%\Storvald\`
    joined into each start by Storvald (S2), which `claude` outside
    Storvald never sees.
  - Folders by author, not `code.md` beside `code-ai.md`: a deny rule
    cannot say "all but `*-ai.md`".
  - To check in a real run: whether Claude Code guards writes inside
    `.claude/` (then `rules/ai/` and `memory/ai/` need an allow rule),
    and whether subfolders of `~/.claude/rules/` load.
  DECIDED 2026-12-18 (the user): "yes", with the names `human/` and
  `ai/` (the user's words in CL9: "some set by human some by AI").
  - CHECKED 2026-12-18 in this repository, three real `claude -p` runs
    (step 1 of CL26, commits e55d7d2, undone, then 113bbb7):
    - The deny rule `Edit(/.claude/rules/human/**)` refuses an edit:
      "File is in a directory that is denied by your permission settings".
    - A rule in `~/.claude/rules/human/` (a subfolder) loads: Claude
      quoted it with no tool.
    - `autoMemoryDirectory` in `.claude/settings.local.json` moves Claude
      Code's memory into `.claude/memory/ai/`; Claude writes there with no
      allow rule.
    - Claude Code guards `.claude/rules/`: a write to `rules/ai/` "counts
      as a sensitive file and needs approval". The allow rules in
      `.claude/settings.json` (`Edit(/.claude/rules/ai/**)`,
      `Edit(/.claude/memory/ai/**)`) apply only in a trusted folder: `-p`
      said "Ignoring 2 permissions.allow entries from .claude/settings.json:
      this workspace has not been trusted". The folder is trusted, stored as
      `d:/games/moon`; the run looked up
      `D:/games/moon`: the lookup minds capital letters.
    So Storvald starts `claude` in the folder's path as the disk spells
    it, and passes the allow rule for `rules/ai/` itself, so its sessions
    never depend on the trust lookup.

- <span style='color:deepskyblue'>DECIDED</span> **CL32: The system set is saved, restored, and offered to a pool that each Storvald version carries.**
  The user, 2026-12-18: "I also need the system ones to be able to be
  somehow saved/restored/contributed to a pool for inclusion for
  futuer storvald versions (each version will carry a set)".
  PROPOSED (Claude):
  - The pool is a folder of the Storvald repository,
    `crates/storvald/system/`, with `rules/` and `skills/`; today's
    `crates/storvald/skills/` moves into it. Every build carries the
    folder, so each version has its set; Git keeps the pool's history.
  - Storvald keeps each version's set it ran in
    `%LOCALAPPDATA%\Storvald\shipped\<version>\`. The current set's
    rules go into `~/.claude/rules/storvald/`, which Claude cannot
    edit, so they load in every `claude`; its skills stay the plugin
    `storvald` (`/storvald:doc`). "One step back" (TODO-main.md) picks
    the previous version's set.
  - Save: when the person's system folders changed
    (`~/.claude/rules/human`, `rules/ai`, `memory/`, `skills/`), Storvald
    saves a copy at its start and after each session, in
    `%LOCALAPPDATA%\Storvald\saves\<date>-<time>\`, the last 30 kept.
    Not Git in `~/.claude`: it also holds Claude Code's sign-in and
    history.
  - Restore: a save picked on the System list; the current state is
    saved first. Export and import: one zip file, for another PC.
  - Offer: each rules file, skill and fact of the person's gets "Offer
    to Storvald". Today Storvald copies it into the pool folder of the
    person's Storvald clone, a change they review and commit; they see
    the text first (the repository is public, and AI rules quote the
    person). For other people: a pull request, LATER, its own design.
    When a version ships something offered, Storvald offers to remove
    the person's copy of the same name, so nothing loads twice.
  Concern: `~/.claude/rules/storvald/` loads in every Claude Code
  session on the PC, work outside Storvald included.
  - DECIDED 2026-12-18 (the user): "yes".
  - ADDED 2026-12-18: the pool's first rule, `treat-repos-as-public.md`
    (CL18). No build carries `system/rules/` yet, so it was copied by
    hand to `~/.claude/rules/storvald/` on the user's PC. Step 3 (CL26)
    makes Storvald write that folder.
  - DECIDED 2026-12-18 (the user): "build the "offer to storvald", no
    need for save/restore yet."
  - BUILT 2026-12-18 (Claude): the offer, for the user to look at. Save,
    restore, export, import and "one step back" wait.
    - Over an open rule, fact or skill of the person's own (the System part
      of "Skills & rules"): "Offer to Storvald". A press says which file it
      becomes in which folder, that the repository is public, and the words
      that may be private, by line: an email address, a folder of one PC, a
      key, the person's names (their sign-in name, and the name and the email
      Git uses). "Copy it there" writes it; the person commits it.
    - The Storvald repository is the first of the person's open and recent
      projects that has `crates/storvald/system/`, or lies in it. None: the
      bar says to clone it and open it.
    - A fact goes in as a rule, without the lines between its two `---`,
      with the title its `MEMORY.md` gives it. Reason: the set has rules and
      skills alone. The cost: a rule is read in every session, a fact when
      Claude looks it up.
    - No button on a fact in `memory/ai/private/`: it moves to `public/`
      first.
    - `build.rs` lists what is in `system/`, so one file more is the whole
      change. The skills moved there, to `system/skills/`.
    - A file of the same name as one this version carries says "twice" on its
      row, and over its text whether the words are the same. "Remove mine"
      moves it to `removed/<date>-<time>/` in Storvald's own folder, a fact
      with its line of `MEMORY.md`.
    - Checks: `tests/offer.rs`, and in `src/offer.rs`
      `what_looks_private_is_found`, `what_is_removed_is_kept`,
      `the_set_holds_nothing_private`.

- <span style='color:deepskyblue'>DECIDED</span> **CL33: Storvald writes `.claude/settings.local.json` once per project.**
  PROPOSED (Claude): it holds `autoMemoryDirectory`, which must be an
  absolute path, so it cannot be checked in. Storvald's own sessions
  get the path when Storvald starts them; the file matters only for
  `claude` run outside Storvald, whose memory otherwise goes to Claude
  Code's own folder (`~/.claude/projects/<project>/memory/`). The user
  asked 2026-12-18: "why do we need thsi again?"; waits for the user.
  - DECIDED 2026-12-18 (the user): "I propose write it first time when
    opening existing, unless already the case. for new projects, do it
    automatically". So a project that exists: the first time Storvald
    opens it, unless the file already holds `autoMemoryDirectory`, one
    question: "Keep Claude's memory for this project inside the
    project?". A project Storvald makes: written at once. Storvald
    adds the file to the project's `.gitignore` if Git does not ignore
    it yet.
  - CHANGED 2026-12-18 (the user asked: "also .gitignore the settings
    local json - is it needed? afaik gitignore doesn't have it"): Storvald
    adds `.claude/settings.local.json` to the project's own `.gitignore`
    unless that file already names it. Ignored only by the person's own
    Git settings (as on this PC, through `~/.config/git/ignore`), another
    clone or contributor would commit one PC's path. The Storvald
    repository's `.gitignore` names it since 2026-12-18.
  - The user, 2026-12-18: "when opening existing project, storvald should
    add teh settings local json to gitignore, and add it for new project".
    So both: a project that exists gets the `.gitignore` line the first
    time Storvald opens it, unless its `.gitignore` already names the
    file; a project Storvald makes gets it at once.
  - DECIDED 2026-12-18 (the user): the question stands under the
    project's name in the side pane until it is answered, with two
    buttons: "Yes (recommended)" and "No".
  - CHANGED 2026-12-28 (the user, "yes" to Claude's proposal): the
    `.gitignore` line for `.claude/settings.local.json` comes with the
    memory: on "Yes", and at once in a project Storvald makes. Opening a
    project changes none of its files. The user had asked: "claude adds
    .claude/settings.local.json to gitignore even before selecting "keep
    claude memory..." - is this expected?": the line showed in
    `git status` before they answered. After "No", only a Git ignore list
    of the person's own covers the file (on this PC,
    `~/.config/git/ignore`).

- <span style='color:lightgreen'>DONE</span> **CL34: A warning when a project has private memory or rules.**
  The user, 2026-12-18: "Display warning when repo has private memory or
  rules "This project has private memory or rules, which will not be
  comitted"", and "I'd like to avoid private stuff, unless needed",
  "helps with reuse".
  USER SEES without it: Claude follows facts on this PC that another
  person, or the same person on another PC, does not get, and nothing
  says so.
  What counts: a file other than `MEMORY.md` in
  `.claude/memory/ai/private/`, and `CLAUDE.local.md`, Claude Code's file
  for a person's own rules. The folders of CL31 have no private rules.
  PROPOSED (Claude), waits for the user: the line stands at the top of
  the project's part of "Skills & rules" (CL21) while there is such a
  file, with the number of files, and a click opens the folder. It comes
  with step 2 of CL26. Words on screen: "This project has private memory
  or rules, which will not be committed."
  Check: a project folder with one private file shows the line, one with
  an empty `MEMORY.md` alone does not.
  - DECIDED 2026-12-18 (the user), in place of the line alone: "count on
    the row plus the sentence inside". "Skills & rules" is closed most of
    the time, so its own row says "2 private" at its right edge, where a
    todo file shows its percentage. Opened, the sentence is the first row
    of the project's part; a press on it opens the "Private" list. Both in
    the window's warning color (`$warn`), both gone with the last private
    file, and no button hides them. Private files of the System part do
    not count, and a project without Git shows neither: nothing there is
    committed.
    Set aside: a line under the project's name (two lines there for
    good, read by no one after a while), a message at opening, a mark on
    Home's card.
    Weak spot: the row scrolls out of view under long lists above it.
  - BUILT 2026-12-18 with step 2 of CL26 (`ai_files::AiFiles::private`,
    `side_rows::ai_rows`). Added (Claude), for the user to look at: when
    Git does not ignore such a file, "will not be committed" would be
    wrong, so the sentence then says "Git does not ignore this project's
    private memory or rules: a commit would take them." Check: test
    `private_memory_and_rules_are_warned_of`.

- <span style='color:orange'>LATER</span> **CL35: A very long chat: each word that arrives reads all of it again.**
  Found 2026-12-18 while step 4 of CL26 was measured: `append_markdown`
  reads the Document's whole text again in each frame that brings words.
  In a chat of 2.2 MB (12,000 pieces) that is 33 ms, so Claude's reply
  moves at 30 frames a second there; at 500 KB about 8 ms, and nothing
  while nobody writes. USER SEES: in a chat of many weeks, a scroll while
  Claude writes is not smooth. A way: read again only from the last
  paragraph that was whole.

- <span style='color:deepskyblue'>DECIDED</span> **CL36: A session of VS Code leaves the list when it ends, and a press on it while it runs only says no.**
  The user, 2026-12-18: "I'm geting "making gogo ui session" error but
  when I close VS code, the session disappears from storvald.exe".
  USER SEES: "... runs in another program: Storvald cannot show its
  window." on a press; with VS Code closed, no row at all, so work of days
  cannot be found in Storvald.
  Why: "Earlier" holds only the sessions Storvald started (CL22,
  `side_rows::work_rows`), and `Programs::show_window` looks for a window
  of `claude` itself. In VS Code that is a program two levels up.
  PROPOSED (Claude):
  - "Earlier" also lists the conversations Claude Code keeps of this
    project, the last used first: the files
    `~/.claude/projects/<project>/<session id>.jsonl`. The docs give that
    place ("Where transcripts are stored"), and say that what is in the
    files "is internal to Claude Code and changes between versions". So
    Storvald reads only a name there (the last `ai-title` line, in the last
    64 KB: there in 12 of 12 that have one, 2 ms for the largest), and
    says the date when it finds none. Left out: those begun by a program
    (`claude -p`) that is not Storvald, as Claude Code's own list does.
  - A press on one opens it as a chat in Storvald, at its end. What was
    said before comes from the end of that file, once, into the session's
    `chat.jsonl` (CL28); if it cannot be read, a line says that the talk
    until now is in Claude Code only. The next message goes on with it
    (`--resume`).
  - While it runs in VS Code its row says so ("VS Code, idle", as CL22
    has it), and a press brings VS Code's window to the front. Never a
    second program on one conversation: the docs say "messages from one of
    them can be missing".
  - To try: `vscode://anthropic.claude-code/open?session=<id>` opens the
    session's tab. The docs do not say what it does with one that is open
    already; with the wrong folder in front it starts a new conversation.
  Check: a project whose Claude Code folder holds two files and no session
  of Storvald's lists both, by name and by date; a press on one shows its
  last words; one that runs is not started a second time.
  - DECIDED 2026-12-18 (the user): "1 - yes".
  - BUILT 2026-12-18, PENDING - the user's own look (`conversations`,
    `Programs::show_window`, `AppState::claude_start`). Tried on the two
    real folders of that PC: 14 conversations, names for all but one that
    has none, 2 ms for a first look, 20 ms for the end of one of 2 GB.
    Claude's choices, for the user to look at:
    - "Earlier" stands by last use, Storvald's own sessions among the
      others.
    - The last 4 MB of a long conversation show, with a line that says the
      rest is in Claude Code.
    - A chat that went on in VS Code or a terminal shows what was said
      there at its next look: the con of CL28 is gone.
    - A message to a conversation that is open in another program is not
      sent: a line over the box names the program, and the words stay.
      Storvald asks `claude agents --json` at each start of an old chat for
      that, a fifth of a second.
    - A session in VS Code's own terminal says "VS Code" too. Known besides:
      VS Code Insiders, VSCodium, Cursor, Windsurf, Zed, RustRover,
      IntelliJ IDEA, Visual Studio.
    - Not listed once it has ended: one held in a folder under the project's.
    - Not tried: `vscode://anthropic.claude-code/open?session=<id>`. A press
      shows VS Code's window, the one with the project's folder in its title.

- <span style='color:lightgreen'>DONE</span> **CL37: A terminal session closed before anything was said stays in "Earlier" and cannot be opened.**
  The user, 2026-12-18: "I also started a terminal sesion, immediately
  closed it - I see it still in Earlier and when I click it I get "no
  session found" in claude".
  Why: Claude Code writes a conversation's file with its first message.
  Storvald keeps the session from its start, and asks for a conversation
  that was never written (`--resume`). The same happens once Claude Code
  has deleted one, after about a month: a chat handles that (step 4 of
  CL26), a terminal does not.
  PROPOSED (Claude):
  - One that ends with nothing said, and no notes of the person's or of
    the AI's in its folder, is not kept: no row, and its folder goes.
  - One whose conversation is gone starts a new one under its own name and
    notes, in place of the error.
  Check: both, with Claude Code's folder made by the test.
  - DECIDED 2026-12-18 (the user): "2 - fix".
  - BUILT 2026-12-18 (`Session::was_used`, `ProjectPage::drop_unused`). A
    chat closed with nothing said goes the same way. One left over from
    before stays until it is opened and closed again. Checks:
    `a_session_with_nothing_to_go_on_with_starts_anew_or_goes`,
    `a_chat_nothing_was_said_in_goes_with_its_tab`.

- <span style='color:lightgreen'>DONE</span> **CL38: A chat keeps the name Claude Code makes up (`painttest1-d9`).**
  Found 2026-12-18 in the user's picture of the side pane. Until a session
  has a name, Claude Code lists it as its folder's name and two letters or
  numbers. `claude_code::is_made_up` passes over numbers only
  (`moon-lander-53`); they are hexadecimal, so `d9` gets through, is kept,
  and the name Claude gives after the first message is thrown away.
  USER SEES: `painttest1-d9` in place of what the chat is about.
  Check: the test of `moon-lander-53` with `moon-lander-d9`.
  - DECIDED 2026-12-18 (the user): "3 - fix".
  - BUILT 2026-12-18. A name of that kind that was kept already counts as
    none, so such a chat gets Claude's name with its next message.

- <span style='color:lightgreen'>DONE</span> **CL39: A folder that holds one closed folder opens with it, and so on down.**
  The user, 2026-12-18: "if I click to expand a folder with just single
  collapsed folder in it, expand the collapsed folder and repeat for single
  descendants, if any."
  USER SEES without it: "Memory 99" opens to "Public 99" alone, and takes a
  second press to show a fact; a Java project takes four presses to its
  first file.
  Check: `a/b/c/x.rs` opens whole at one press on `a`; a folder with two
  folders in it opens alone.
  - BUILT 2026-12-18 for every row of the side pane that holds others: a
    folder, "Memory", a whole list. It stops at a folder that is open
    already. Check: `folders_alone_in_each_other_open_together`.

- <span style='color:lightgreen'>DONE</span> **CL40: Claude's questions with choices as buttons in the chat.**
  The user, 2026-12-18: "build the UI for multiple-choice". Until then
  Claude Code's tool for it, `AskUserQuestion`, was turned off in a chat
  (`--disallowedTools`, step 4 of CL26), and Claude asked in its reply.
  USER SEES without it: a question with four answers is a paragraph, and
  the answer is typed.
  Check: a recorded question shows its choices, a press answers with the
  choice's own words, and the talk keeps what was asked and answered.
  - DESIGN 2026-12-18 (Claude), for the user to look at once built. The docs
    of the SDK give the answer's form ("Handle approvals and user input"),
    and a real run took all three kinds (one run of Haiku,
    `tests/streams/claude-code-2.1.352-choices.jsonl`):
    - The questions show over the box, each with its choices as plates, and
      what a choice means in small letters under it.
    - One question with one choice to make: a press answers. Otherwise
      presses pick, and "Answer" sends; a question with nothing picked is
      told as passed over.
    - "Skip" passes all of them over: Claude goes on without an answer.
    - Words typed in the box while Claude asks are the answer, to each
      question with nothing picked.
    - The talk keeps a line for each: the question, and the answer in bold.
  - SHIPPED 2026-12-18: `agent::ToolCall::asked` reads the questions,
    `chat_page::Choices` holds what is picked, `Agent::answer` sends an
    `Answer`. Checks: `questions_with_choices_are_answered` plays the
    recorded talk and compares each line sent with the real one,
    `a_question_is_kept_with_its_answer`,
    `own_words_answer_what_is_not_picked`. With something picked for every
    question, typed words are told after the last answer.

- <span style='color:orange'>LATER</span> **CL41: Storvald answers as Claude Code's "IDE".**
  Was the add-on of CL3, where its facts are. USER SEES without it:
  `claude` in a terminal shows a change as text in the terminal, and does
  not know which lines are selected in Storvald.

- <span style='color:lightgreen'>DONE</span> **CL42: Storvald's window closes over a program at work without a word.**
  Found 2026-12-18 while building CL3: terminals and chats end with
  Storvald. USER SEES: a build, or Claude in the middle of its turn, is
  gone at a press on the window's X. The conversation is kept, and goes on
  from "Earlier".
  PROPOSED (Claude): the window asks once, "Claude is at work in 2
  sessions. Close anyway?", when a chat or a terminal is at work, and not
  at all when none is. Check: both, and that nothing is asked at rest.
  - DECIDED 2026-12-18 (the user): yes.
  - SHIPPED 2026-12-18 (Claude's choices, for review): a question over the
    whole window, "Claude is still working in 2 sessions, and a command is
    still running in a terminal." / "Close Storvald anyway? You can continue
    the conversation later.", with "Close anyway" and "Keep open". Enter, Esc
    and "Keep open" keep it and give the keyboard back; a second press on the
    X closes. Claude counts while its turn is not over, also while it asks
    the person something; a `claude` in a terminal counts when it wrote in
    the last 3 seconds and something was said to it; a shell when a command
    runs in it. A `claude` typed into a shell by hand counts as a command,
    also at rest. TurboDot: `Page::may_close`, `Platform::close_window`.
    Checks: `the_window_asks_before_it_closes_over_a_command`,
    `the_window_asks_before_it_closes_over_claude`, TurboDot's
    `a_page_keeps_the_window_open_to_ask`. Seen in the real window: it stays,
    asks, and ends at "Close anyway" with its tabs written.
  - ACCEPTED 2026-12-18 (the user: "choices 1-4 - yes"): the keys, Claude
    counted while it asks, the 3 seconds, a `claude` typed by hand; the
    names too.

- <span style='color:orange'>LATER</span> **CL43: A terminal shows no Japanese or Chinese, and none can be typed.**
  Storvald loads two fonts, and neither has those letters: they are blank,
  each as wide as it should be. The same holds for a chat and a file.
  Typing them needs the OS's window for choosing letters, which TurboDot
  opens for a text field alone.

- <span style='color:orange'>LATER</span> **CL44: A web address in a terminal does not show that Ctrl and a click open it.**
  A link a program wrote as one is underlined; an address among the letters
  is not. PROPOSED (Claude): underlined while the mouse is over it, as
  Windows Terminal and VS Code do.

- <span style='color:lightgreen'>DONE</span> **CL45: What a terminal or a chat says shows only when the mouse moves.**
  The user, 2026-12-18: "if I type anything in terminal and press Enter, it
  does not show up until I move the mouse. Maybe idle loop?" It was: the
  window at rest waits with no frame until a thread wakes it, and no thread
  could. `Hooks::started` runs before the loop does, where `Cx::waker` gave
  nothing, and Storvald took that for "no window". Chats and the list of
  sessions had the same fault.
  - SHIPPED 2026-12-18: `Cx::waker` always gives a waker, which wakes the
    loop from the moment it runs. Check:
    `a_waker_taken_before_the_loop_runs_wakes_it` (a real event loop, on
    Windows). Seen in the real window too: at rest for a second it drew no
    frame, and each of three commands brought its own, with no mouse.

- <span style='color:lightgreen'>DONE</span> **CL46: A double click in a terminal takes the letters beside the word.**
  The user, 2026-12-18: "double-click in terminal selects word incorrectly,
  one character to right, fix". The text engine cuts a font's size down to a
  whole pixel, so at 150 % letters of 13 epx are 19 pixels and not 19.5: the
  terminal counted each letter 2.6 % too wide, a letter off after 40. What a
  drag selects, the cursor and colors behind letters were off too.
  - SHIPPED 2026-12-18: the terminal counts a letter as wide as it is drawn
    on its screen (`letter_size`). Check:
    `letters_stand_in_their_places_at_every_scaling`, at seven scalings
    against the engine's own measure. The size that is cut down is GT55 of
    [todo-gogo-tools.md](todo-gogo-tools.md).

- <span style='color:lightgreen'>DONE</span> **CL47: The small words at the right of a row stand higher than its title.**
  The user, 2026-12-18: "text is not baseline aligned in tree view". A title
  of 13 epx and a status of 12 had one top, so the status ended a pixel
  higher, and gogo has no word that puts two texts on one baseline.
  - SHIPPED 2026-12-18 (Claude's choice, for review): the words of one line
    of a row have one font size, 13, and differ by color. No margin does it
    at every scaling: a pixel too much at one is a pixel too little at
    another. Check: `the_words_of_a_row_stand_on_one_line`. With
    `valign=baseline` (GT56 of [todo-gogo-tools.md](todo-gogo-tools.md)) they
    could be smaller again.
  - CHANGED 2026-12-18 (the user: yes to `valign=baseline`): the small words
    are 12 again, on one line with the title at every scaling. The project's
    name with its percentage, a file's folder in Ctrl+P, and the line over an
    open file (its path, "Copy", its items) stand so too.

- <span style='color:lightgreen'>DONE</span> **CL48: The box for a new session's name shows far from the press, and says too much.**
  The user, 2026-12-18: ""Enter starts it. Left empty, ..." -> remove / …
  "Session name (leave empty to auto-name)" / Move the window close to the
  "new session" text, make sure they don't overlap and window is in view /
  UI voice rule - system one - add it. Use active voice when appropriate,
  use first person voice, helps with agency, clarity and conciseness. e.g.
  "Enter starts" becomes "Press enter to start" / Remove redundant text e.g.
  "Claude works in this project's folder" is obvious since we opened the
  project."
  - SHIPPED 2026-12-18: the box shows right under the row that was pressed,
    over it where the window ends too soon, all of it in view; a name typed
    starts under the row's words. The second rule of the system set,
    `crates/storvald/system/rules/ui-text.md`. Check:
    `the_box_for_a_name_shows_beside_its_row`.

- <span style='color:lightgreen'>DONE</span> **CL49: The words of an empty chat.**
  The user, 2026-12-18: "Give me suggestions for UI text for the
  screenshotted UI". Today the page says "Say what to make or change. Claude
  works in this project's folder." in its middle and "Message Claude. Enter
  sends, Shift+Enter starts a line." in its box.
  PROPOSED 2026-12-18 (Claude): "What do you want to make or change?" in the
  middle, "Message Claude (Shift+Enter for a new line)" in the box. Then a
  pass over the other pages by the same rule.
  - SHIPPED 2026-12-18 (the user: yes): these two, and in Ctrl+P "Type part
    of a file name" for "Go to a file: letters of its name" and "No matching
    files" for "No file has these letters."

- <span style='color:lightgreen'>DONE</span> **CL50: Two open files of one name have tabs that look the same, and a tab's close button is a small "x".**
  The user, 2026-12-18, with a picture of VS Code's tabs: "add the folder
  name in small text next to file name, make the X larger (if you need svg
  icon lmk or make it up and put it next to the other svgs and X is visible
  only on hover or if tab is active."
  - SHIPPED 2026-12-18: a file's tab says the folder the file lies in, 11 epx
    and gray, on the name's baseline; a file at the project's top, a chat and
    a terminal say none. `assets/icons/close.svg` is a cross of 8 epx in 16,
    in a button of 22, on the window's strip too. It shows on the picked tab
    and on the one under the mouse; on the others its room is kept, so no tab
    moves, and a press there picks the tab. Check:
    `a_files_tab_says_its_folder_and_shows_its_cross_under_the_mouse`.
  - CHANGED 2026-12-18 (the user): the folder's name shows only when "Folder
    names in tabs" is on (CL52); the check is now
    `a_files_tab_shows_its_cross_under_the_mouse_and_its_folder_when_asked`.

- <span style='color:lightgreen'>DONE</span> **CL51: The window's strip shows a project as picked that is not.**
  The user, 2026-12-18: "the "storvald" looks active because same color as
  the pane below but it's actually PaintTest1. Switch the top project tab
  only colors to have the darker color mean "inactive tab" the other tabs
  stay as-is since darker active tab there matches the pane below usually".
  - SHIPPED 2026-12-18: the strip and its tabs are `$back`, the picked
    project's tab is `$side`, the color of the strips right under it. Claude's
    choices, for review: a tab under the mouse is between the two
    (`$tabHover`), so it never looks more picked than the picked one; Home
    stays in the color of its sky, which is what is under it. Check:
    `the_window_is_drawn_with_its_tabs` (needs a GPU).

- <span style='color:lightgreen'>DONE</span> **CL52: Nothing in Storvald can be set by the person.**
  The user, 2026-12-18: "make a new settings page, replacing teh System
  Skills page. add setting to turn on/off folder names in tabs, off by
  default. rename System Skills button to Settings."
  - SHIPPED 2026-12-18: Home's "Settings" opens the page
    (`ui/settings_page.gogo`); the System Skills page is deleted, its "About"
    button is on the new one. "Folder names in tabs" takes effect at once, on
    open tabs too, and is kept in `settings.json`
    (`shows_folder_names_in_tabs`). Checks:
    `a_switch_keeps_its_side_for_the_next_start`, the check of CL50,
    `every_skill_storvald_carries_is_read_to_its_end` (was the old page's).
  - PROPOSED (Claude): with it off, two open files of one name still say
    their folders, as VS Code does: only there the name is not enough.
  - DECIDED 2026-12-18 (the user): yes. SHIPPED the same day
    (`open_tabs::folder_beside`): each says as many of its folders as tell
    the two apart, `a/docs` beside `b/docs`, also with the setting on. A chat
    or a terminal is no file. Checks: the check of CL50,
    `a_tab_says_its_folder_when_the_name_is_not_enough`.

- <span style='color:lightgreen'>DONE</span> **CL53: The skills Storvald carries can be read nowhere in it.**
  Since CL52: the System Skills page was the one place that showed them.
  "Skills & rules" lists the project's and the person's own. USER SEES:
  Claude uses `/storvald:doc`, and nothing in Storvald says what that is.
  PROPOSED (Claude): a third part of "Skills & rules", "Storvald", with the
  rules and skills it carries, to read and not to change.
  - DECIDED 2026-12-18 (the user): "yes add storvald part".
  - SHIPPED 2026-12-18 (`system_set::carried_files`; Claude's choices, for
    review): the files come out of the program, so they show before the first
    session, and nobody can change them. Over one it says "Part of Storvald,
    read-only", and for a skill how to use it ("Type /storvald:doc to use it
    in a session."); a skill starts with what it is for and not with its
    head. The copies Storvald writes into `rules/storvald` of the person's own
    folder are no longer listed under "System": they were the same two rules
    a second time. "No rules, memory or skills yet." is gone: the list is
    never empty. A list with the project's part beside Storvald's alone still
    opens it at once (CL39). Checks:
    `storvalds_own_rules_and_skills_can_be_read`,
    `every_carried_file_has_a_text_to_read`,
    `files_are_listed_by_whose_they_are`.

- <span style='color:lightgreen'>DONE</span> **CL54: What Storvald carries stands apart from the system level, and a person cannot change it and send it back.**
  The user, 2026-12-18, of the part CL53 built: "why read only? It ships
  with storvald, but ideally can be updated and proposed "sent to storvald"
  back. What's the difference between these and system skills? Logically
  speaking in hierarchy they feel the same level as system skills". In CL9
  the user called Storvald's own "system" too.
  PROPOSED (Claude):
  - A: no part "Storvald". Its rules and skills go under "System", in a group
    "Storvald's" beside "Yours" and "Claude's", skills in groups too.
  - B: "Change it" over one of Storvald's: copies it into the person's own
    system folder, under the same name. That one counts from then on, and the
    sessions Storvald starts get the person's alone and not both. "Offer to
    Storvald" (CL32) sends it back; once a version carries it, "Remove mine"
    goes back to Storvald's. A copy and not the file itself, as the next
    version writes over its own files (CL14).
  - C: when a new version changed one the person has changed, it says so and
    shows both.
  - The line over a skill says that Claude uses it by itself.
  - The user, 2026-12-18, of A, B and the line: "yes".
  - SHIPPED (2026-12-19): "System" holds the person's own and Storvald's: its
    rules in "Yours", "Claude's" and "Storvald's", its skills in "Yours" and
    "Storvald's". "Change it" copies a rule into `rules/human` and a skill into
    `skills` of the person's `.claude` folder, and opens the copy
    (`system_set::copy_to_own`). A rule or a skill of the person's with the
    same name takes the place of Storvald's, also one they wrote by hand:
    Storvald's copy for Claude Code is not written then, and an earlier one is
    deleted, so Claude reads one of the two (`write_rules`, `write_plugin`).
    The rows say "yours is used" and "as Storvald's". "Remove mine" goes back,
    in the sessions of every editor at once. A fact in memory takes no rule's
    place: those two still say "twice".
    Checked by `one_of_storvalds_is_changed_in_a_copy`,
    `the_persons_own_rule_is_used_and_can_go`,
    `the_persons_own_takes_the_place_of_storvalds`; 8 red checks.
    "System" is in every project now, so "Project" no longer opens by itself
    with "Skills & rules" for a person with no files of their own.
  - Not built: a skill of the PROJECT's with the name of one of Storvald's
    (`.claude/skills/doc`) is listed beside `/storvald:doc`, and Claude gets
    both. One plugin folder serves every project, so leaving one out for one
    project needs a folder for each session.

- <span style='color:orange'>LATER</span> **CL55: Storvald updates a rule or a skill the person has changed, and says nothing.**
  CL54's C. The person's own goes on being used, and nobody tells them that the
  one they started from is another now.
  PROPOSED (Claude): "Change it" also keeps the text it copied. Once this
  version's text differs from the kept one, the row says "Storvald's changed"
  and the bar shows the two side by side.
  Needs: the kept text has to be there for copies made before this is built, so
  a copy made by "Change it" today has none: it counts as made from the version
  that runs when this ships.
- <span style='color:lightgreen'>DONE</span> **CL56: A chat with Claude has an icon of Storvald's own.**
  The user, 2026-12-19, with Claude's logo as an SVG: "update it to match the
  other svg-s if needed and use it for AI chat sessions. Storvald is
  claude-only for now."
  - SHIPPED 2026-12-19: `assets/icons/claude.svg`, the logo's outline on the
    icons' grid of 16 units, 14 of them wide, in its color `#D97757`; on a
    chat's tab. `chat.svg` is gone. `assets/README.md` says that the logo is
    Anthropic's. A Claude session in a terminal keeps the terminal's icon
    (Claude's choice, for review), and the rows of "Working on" have no icons.
    Check: `each_kind_of_file_has_its_icon`.
  - CHANGED 2026-12-19 (the user: "no claude icons in \"Working on\" list"):
    each session's row has it, where a file's icon stands, also one that runs
    in VS Code or in a terminal. A terminal's row has the terminal's icon
    (Claude's choice, for review). Check: `a_press_on_a_session_is_a_look`.
- <span style='color:lightgreen'>DONE</span> **CL57: A file opened in one group of tabs closes the one that was looked at in another.**
  The user, 2026-12-19: "if I have 2 islands with 2 tablists each, an issue: 1.
  open file1 (shows as preview in tab island 1) 2. click tab island 2. 3. open
  file2 expected: shows as second preview in island 2; actual: shows as second
  preview in island 2 as expected an bug: island 1 preview closes."
  - FIXED 2026-12-19: each group of tabs has a file of its own that was looked
    at, in italic, and the next file opened there takes its place, as in VS
    Code (`OpenProject::temporary_files`, gogo `is_new_pane_beside`). All of
    them come back as such at the next start. A tab dragged into a group that
    has one is kept from the next file on (Claude's choice, for review). Check:
    `each_group_of_tabs_has_a_file_that_is_looked_at`.
- <span style='color:lightgreen'>DONE</span> **CL58: A press on a session opens one more tab, where a file's is looked at first.**
  The user, 2026-12-19: "clicking a session in working on opens it right away
  instead of preview like the files."
  - BUILT 2026-12-19: a chat opened by a press on its row has its title in
    italic, and the next file or chat opened in its group of tabs takes its
    place. A letter typed in it, an answer, or a double press on its row or
    its tab keeps it (`ProjectPage::keep_file`). Claude's choices, for review:
    it takes the keyboard as before, so a person can press and type; a new
    session and everything in a terminal is kept from the start, for a program
    runs in it; and a conversation held in VS Code that was only looked at
    leaves nothing in the project: the session made for the look goes with its
    tab (`made_for_a_look`). Until it is kept, its row in "Earlier" stays the
    one it was (`Sessions::looks`), so the second press of a double press lands
    on the same row and keeps it. Check: `a_press_on_a_session_is_a_look`.
- <span style='color:lightgreen'>DONE</span> **CL59: A todo file is "Done" by its name, not by how much of it is done.**
  The user, 2026-12-19: "one more thing to change, and watch startup perf just
  in case: todo and done is based on % complete, not on file name". Today the
  row "Done" in Todos holds the files named `todo-DONE-*.md`
  (`side_rows.rs`, `is_closed_todo`), and a file at 100 % with another name
  stays among the open ones.
  - PROPOSED 2026-12-19 (Claude): "Done" holds the files at 100 %, whatever
    their name; one that tracks nothing stays among the open ones. Which files
    are at 100 % is kept for the next start beside `OpenProject::todo_files`,
    so the first frame has each row where it was and waits for no count; a
    file that reaches 100 % moves as soon as it is counted. Measure the start
    before and after (`scripts/start-times.ps1`, a project with 30 todo files).
  - DONE 2026-12-19: as proposed (`Progress::is_done`,
    `OpenProject::done_todo_files`). 100 % is what the row's bar says: nothing
    is TODO, PENDING or LATER in the file. Checks:
    `todo_files_with_nothing_left_sit_in_done`, `todos_lists_every_todo_file`,
    `what_is_done_is_known_in_the_first_frame`.
  - Start times, 2026-12-19, old and new in turns, 15 starts each: 57 todo
    files with Todos and "Done" open 59 ms and 59 ms, one small file 58 and
    57 ms, five files 90 and 88 ms.

- <span style='color:orange'>PENDING</span> **CL60: A terminal's text moves up as its pane is resized.**
  The user, 2026-12-20, of the same in the editor (RT8.17 in
  [todo-richtext.md](todo-richtext.md)): "similar issue with terminal I think".
  USER SEES: a pane made narrower, and the first lines of the terminal go up
  out of view, also with empty rows under the prompt; made wider again, they
  do not come back.
  - READ 2026-12-20, not run: `Terminal::fit` hands each new size to
    `alacritty_terminal` (`Term::resize`). Its grid folds the long lines
    (`grid/resize.rs`, `shrink_columns`), keeps the last rows of what comes
    out, the empty ones under the cursor counted, and so pushes the first ones
    into the history. Windows' console then draws its own screen again over
    that.
  - To do: a test with a prompt in the middle of a tall terminal and lines
    longer than the new width above it (narrower, then back), one with the
    screen full, and one scrolled back into the history. Then a rule of our
    own around the resize: the empty rows under the cursor are used up before
    a row goes into the history, and a view that is scrolled back keeps its
    first line. What the console writes after the resize has to fit it.
  - The user, 2026-12-20, with two pictures of an `ls`: "after size smaller
    and then larger again - top lines are lost. wondering if we can have some
    terminal history e.g. 2000 lines or something similar to VS code". 10,000
    lines were kept all along; the resize destroyed them.
  - FOUND 2026-12-20, read off a real console: Windows' keeps its screen
    alone. A higher one gets blank lines at its end, and after each new size
    it writes its whole screen again, from the top. `alacritty_terminal` had
    just filled the higher screen with the last lines of the history, which
    were written over. And while a pane is dragged, the screen for one size
    came after the next size was set, so lines were folded twice.
  - BUILT 2026-12-20 (`terminal_lines`): the screen goes as the console's
    does, so nothing is written over. A higher pane shows lines that scrolled
    away in place of the blank ones by being scrolled up, so it looks as it
    did before. Blank lines under the text are used up before one scrolls
    away; a view scrolled back keeps its first line; a cleared screen shows
    blank. The console gets the next size when it has shown its screen for the
    one before, or after 0.1 s. A width step over 10,000 lines takes 1.3 ms.
    Not so: a long line whose beginning the console has forgotten stays cut
    there, in the history. Tests in `terminal_lines`, one of them with random
    sizes; `no_line_is_lost_as_a_pane_is_dragged` (a real console),
    `a_console_gets_one_size_at_a_time`; 16 red checks went red.

- <span style='color:orange'>PENDING</span> **CL61: Terminals come back at the next start.**
  The user, 2026-12-20: "terminal windows are not restored - restore the
  tabs, possibly the text too (or at least some of it). restore in a way that
  keeps startup perf and first draw perf".
  USER SEES: the files of a project open again at the next start, and the
  terminals that stood beside them are gone.
  - BUILT 2026-12-20 (Claude's choices, for review), `kept_terminals`:
    - Each pane is where it was, with the last 1,000 lines and their colors,
      a line "I kept the lines above from 2026-12-19 23:40. The shell below
      is new.", and a new shell in the project's folder. The programs
      themselves end with Storvald, as before.
    - A terminal with `claude` in it goes on with the same conversation. Its
      old lines are not kept: Claude Code shows its talk again itself.
    - A terminal behind another tab starts nothing, and reads nothing, until
      its tab is picked. A session of one is under "Earlier" until then.
    - The lines are written as the window loses the keyboard and as it
      closes, into `terminals/` beside `tabs.json`, on this PC alone, and
      deleted when the terminal is closed. One the person typed nothing into
      writes none, so no shell's greeting is added at each start.
    - Every terminal now starts on a thread; letters typed before its program
      is there reach it.
  - START TIMES 2026-12-20, to the first picture: one file 59 ms; a terminal
    with 1,000 lines in view under it 62 ms; behind its tab 59 ms.
  - Not so: the folder a shell was in, and what was set in it, are not kept.
  - Tests `lines_of_an_earlier_run_come_back`,
    `terminals_come_back_at_the_next_start`,
    `a_terminal_nobody_used_comes_back_as_it_was`,
    `a_sessions_terminal_comes_back_on_its_conversation`,
    `a_terminal_closed_as_it_starts_leaves_no_program`, and
    `no_line_is_lost_as_a_pane_is_dragged` over a real shell; 22 red checks
    went red.

- <span style='color:lightgreen'>DONE</span> **CL62: A shell at rest can count as at work.**
  FOUND 2026-12-20: `a_shell_of_this_pc_runs_on_a_console` said so once in
  about fifty runs. READ, not proved: Windows gives the number of a program
  that has ended to a new one, and a program whose parent ended keeps that
  number as its parent's. So a new shell can get the number of some older
  program's dead parent, and `RunningPrograms::has_started_any` counts that
  program as the shell's.
  USER SEES: rarely, "A command is still running in a terminal" as the
  window closes, with none running.
  Fix: count a program only when it started after the shell
  (`GetProcessTimes`).
  - SHIPPED (2026-12-22): so built, asked only of a program that has the
    shell's number as its parent's, so a shell at rest costs nothing more. One
    whose start Windows does not say (run as administrator, another account's)
    counts for none: closing the window does not end it either. Checks:
    `a_program_older_than_the_shell_is_none_it_started`,
    `the_os_says_when_a_program_started`.

- <span style='color:orange'>PENDING</span> **CL63: "Earlier" is gone while no session has ended.**
  The user, 2026-12-20: "in Working on - always show the "earlier" session
  folder, if empty open as empty and show "no earlier sessions yet"".
  USER SEES: a project with no ended session has no "Earlier", so nothing
  says where an ended one will be.
  - BUILT 2026-12-20: "Earlier" is always there. Empty, it holds the line "No
    earlier sessions yet", and opens: as it becomes empty, and at a start
    where it is. From there on it is as the person leaves it, so the first
    session that ends shows in it. (`side_rows::work_rows`,
    `ProjectPage::open_empty_earlier`.) Tests:
    `a_session_with_nothing_to_go_on_with_starts_anew_or_goes`,
    `a_session_has_one_row`; three red checks went red (no line, no row,
    not opened).
  - PENDING - the user's eyes on it.

- <span style='color:orange'>PENDING</span> **CL64: "Working on" fills in a moment after the window.**
  The user, 2026-12-20: "when opening storvald, the "working on" sessions
  names show up after a bit. we could cache the session names and show them
  immediately (time first paint, no regressions), and update the view once the
  actual sessions come back. 99% of the time I expect there will be nothing to
  update".
  Why: the sessions that run and the conversations Claude Code keeps come
  from a look on a thread (`session_watch`), which starts a program: some
  200 ms after the first frame. Storvald's own sessions were there at once.
  USER SEES: the sessions held in VS Code, and those that run, come into the
  list after the window.
  - BUILT 2026-12-20: each project's tab keeps what the last look found
    (`OpenProject::last_look` in `tabs.json`: the sessions that ran, and the
    50 conversations used last). The next start shows it in its first frame;
    the first look of that start replaces it. A look written in another shape
    is forgotten, and costs no tab. Tests:
    `the_last_look_shows_at_the_next_start_before_claude_code_answers`,
    `a_look_in_another_shape_costs_no_tab`; three red checks went red.
  - Timed 2026-12-20, `b52b799` against this change, in turns, on TurboDot's
    own clock (the middle of 13 starts each, one small file open): with a
    kept look of 2 sessions that run and 12 conversations, the first picture
    is on screen at 30 ms, where it was at 28 without those 16 rows (208
    more letters to draw: layout 5.7 against 4.0 ms, drawing 7.6 against
    6.6). Before, those rows came some 200 ms later. With no kept look: 27
    and 28 ms. "Earlier" with its line, always there now (CL63): 29 more
    letters, about 1 ms. Five files side by side, with
    `scripts/start-times.ps1` in four rounds of 8: 91, 92, 92, 92 ms before,
    91, 92, 90, 93 after.
  - PENDING - the user's eyes on it.

- <span style='color:lightgreen'>DONE</span> **CL65: A chat can open at its start, not its end.**
  FOUND 2026-12-20 by GitHub's Windows tests, on a push that changed a
  tracker alone (run 432, `a_recorded_talk_shows_and_is_kept`); it stopped
  that build's publish.
  Why: a chat whose text is read a moment late is scrolled "past the end"
  before it is laid out, and the page kept that number as the place it had
  been at. The layout then puts the talk at its start, which looked like the
  person scrolling back, and the end was never shown.
  USER SEES: on a busy PC, a chat opened again shows its first words.
  - FIXED 2026-12-20: the page never keeps a place past the end
    (`chat_page::TalkEnd`). Tests: `a_talk_laid_out_late_shows_its_end`,
    `a_talk_scrolled_back_stays_where_it_is`; two red checks went red.
    The chat tests also looked for a message before the stand-in for Claude
    had it, and typed before the chat had read its file: they wait now.
    Under load, four at a time, 14 of 60 runs of `tests/chat.rs` failed
    before.

- <span style='color:orange'>PENDING</span> **CL66: A picture pasted into the message goes to Claude with it.**
  The user, 2026-12-22: "Copy-paste image in claude message", "I'd like these
  if practical".
  USER SEES: Ctrl+V with a screenshot on the clipboard does nothing.
  DESIGN 2026-12-22 (Claude), measured with one real run of 2.1.354: it takes a
  picture as a part of the message (`{"type":"image","source":{"type":"base64",
  "media_type":"image/png","data":…}}`), before the words.
  - TurboDot: Ctrl+V with no text on the clipboard asks for a picture
    (`Device::clipboard_picture`), and the page with the field hears
    `Page::picture_pasted`. For every program.
  - The picture is made 2,000 pixels long at most (the API refuses larger ones
    in a long chat), written as a PNG into the session's folder
    (`pictures/`), on a thread. Git ignores that folder.
  - It shows small above the box, with "Remove". It goes with the next message;
    a message may be pictures alone. In the talk it stands under the person's
    words, and is there again at the next start (`Piece::pictures`).
  - BUILT 2026-12-22 (Claude), as designed (`chat_pictures`). Enter pressed
    while the picture is still written waits for it. One taken out, or never
    sent, is deleted from the disk. A file larger than 3.7 MB is made smaller
    until Claude takes it. Checks: `a_pasted_picture_goes_with_the_message`,
    `a_picture_is_kept_as_large_as_claude_takes`, `what_is_not_sent_is_deleted`,
    TurboDot `a_pasted_picture_comes_to_the_page_of_the_field`. Not tried: a
    real clipboard, since a test would overwrite the person's.
  - Not built, for the user to say: a picture file copied in Explorer, one
    dropped on the chat, a click that opens a picture of the talk large.

- <span style='color:orange'>PENDING</span> **CL67: Under the message box: which Claude answers, how hard it thinks, and how full its memory of the chat is.**
  The user, 2026-12-22: "show context %, and AI e.g. Opus 5.6 Extra High on
  bottom of message window for AI".
  DESIGN 2026-12-22 (Claude), measured with real runs of 2.1.354: Claude Code
  says all three when asked, with no message sent and at no cost: the control
  requests `get_settings` (`applied.model`, `applied.effort`) in 0.3 s and
  `get_context_usage` (`totalTokens`, `maxTokens`, its own `percentage`) in
  0.8 s.
  - A line under the box: "Opus 5.6 · Extra High" at the left, "Context 6%" at
    the right. The room of the line is always there, so the box does not jump.
    From 80 % on the percentage has the warning's color.
  - Asked when the chat's `claude` starts, and after each turn: `/model` and
    `/effort` typed in the chat show at once. During a turn the percentage
    follows the tokens each reply says it read (`message.usage`).
  - A chat whose `claude` does not run says nothing there: no `claude` starts
    because a chat shows (CL29).
  - BUILT 2026-12-22 (Claude), as designed. Check:
    `a_line_says_who_answers_and_how_full_its_memory_is`.

- <span style='color:orange'>PENDING</span> **CL68: A new session starts at once and names itself.**
  The user, 2026-12-22: "No need to name sessions anymore - new session just
  starts it and auto-names".
  USER SEES: "+ New session" asks for a name first, which nobody needs: Claude
  Code names the session after the first message.
  - BUILT 2026-12-22 (Claude): "+ New session", its menu's rows and the pane's
    "+" start one at once. Its tab says "New session" until Claude names it.
    Pressed again while the new one is still empty, that one shows: a double
    click makes no second.
    Checks: `cargo test -p storvald --test sessions`.

- <span style='color:orange'>PENDING</span> **CL69: Picture files: pasted, dropped, and shown large.**
  The user, 2026-12-22, of what CL66 left out: "build all these: pasting
  picture files copied in Explorer, dropping pictures in, and pressing one to
  enlarge it".
  - BUILT 2026-12-22 (Claude): TurboDot tells a page of files dropped on it or
    pasted (`Page::files_given`); the chat takes the pictures among them and
    says which file is none. A picture of the message or of the talk opens
    over the chat at a press; a press, Esc or "Close" ends it. Checks:
    `picture_files_are_added_and_one_shows_large`,
    `a_file_that_is_no_picture_says_so`, `a_link_shows_no_file_outside_the_folder`,
    TurboDot `dropped_files_come_to_the_page_under_the_mouse`. Not tried: a
    real drag from Explorer and a real clipboard.
  - Not built, not asked: a file dropped on a terminal writes its path there,
    as Windows Terminal does; one dropped on the tabs opens it.

- <span style='color:orange'>PENDING</span> **CL70: The line under the message says the memory at the left, Remote Control, and the agents at work.**
  The user, 2026-12-22: ""Context x%" - move it to the left next to Opus 5.6
  Extra high. Also show if remote control is on/off and background agents count
  (see screenshot for one possible example)". Their picture is Claude Code's
  own line: "Remote Control" as a button with a blue edge, then a gray dot and
  "Agents".
  - DESIGN 2026-12-22 (Claude), measured with one real run of 2.1.354 and read
    in the types of its public SDK: `system/background_tasks_changed` lists
    what works in the background; the control request `remote_control` turns it
    on and answers with its page on claude.ai; `system/bridge_state` says when
    the connection comes and goes.
  - BUILT 2026-12-22 (Claude): "Opus 5.6 · Extra High · Context 6%", then
    "Remote Control" with an On | Off switch (on, its name opens the session's
    page), then a dot and "Agents: 2 · Commands: 1", there only while some
    work. A chat whose agents still work counts as busy: closing its tab lets
    them finish, and the turn Claude starts itself when one is done shows as
    any other. Checks: `agents_in_the_background_are_counted_and_not_cut_off`,
    `remote_control_is_turned_on_and_off`. Not tried: Remote Control for real,
    which puts a session into the person's claude.ai account.
- <span style='color:orange'>PENDING</span> **CL71: The line under the message shows in a session at rest too.**
  The user, 2026-12-22: "chat: on idle sessions - I don't see the sattus line
  for model name etc."
  - DESIGN 2026-12-22 (Claude): no `claude` starts because a chat shows, so the
    words come from what is on the disk. Who answered last and how many tokens
    it read stand in Claude Code's own file of the conversation
    (`conversations::last_answer_in`). How many tokens a model holds is in no
    file: Storvald keeps what a running chat hears of it, for every chat
    (`known_models`, `claude-models.json`). Until one did, the line says
    "Context 90K" in place of a percent.
  - BUILT 2026-12-22 (Claude): `a_session_at_rest_says_who_answered`. A new
    session keeps its line empty for its first second. After "Compact" with no
    answer since, "Context" is left out: Claude Code's file says a number that
    is too low.
- <span style='color:orange'>PENDING</span> **CL72: The line under the message is a toolbar.**
  The user, 2026-12-22: "Make the status line a toolbar clicking "Opus 5.6
  Extra High" opens model/effort dropdown, clicking Context opens a small
  dropdown with one "Compact" button, "Agents: 0" opens more info".
  - DESIGN 2026-12-22 (Claude), asked of 2.1.354 at no cost: `list_models` says
    the models and the efforts of each, `set_model` and
    `apply_flag_settings` pick, and `get_settings` says what answers once they
    are answered. A pick is the session's: `model.json` in its folder, passed
    as `--model` and `--effort` at each start. In a chat at rest it starts
    nothing, and waits for the next words. "Compact" says `/compact`, tried
    with one real run: 5 s, then a `compact_boundary` with the tokens before.
  - BUILT 2026-12-22 (Claude): the two lists are gogo Menus opened by their
    button (todo-gogo-tools.md GT83); Claude Code's older models show only
    while one of them answers. "Agents" opens a panel over the message with
    what each does, since when, and how many steps it took; it stays open while
    you write. Checks: `the_model_and_its_effort_are_picked_from_a_list`,
    `a_chat_is_compacted`, `agents_in_the_background_are_counted_and_not_cut_off`.
    Not built: a button that ends one of them (`stop_task`): CL73.
- <span style='color:orange'>PENDING</span> **CL73: "Stop" beside each agent and command that "Agents" lists.**
  The user, 2026-12-22: "Yes add stop button".
  - MEASURED 2026-12-22 with one real run of 2.1.354 (two agents and a command,
    one of each stopped): `stop_task` with the task's id ends either in 30 ms,
    and `background_tasks_changed` comes without it. After an agent Claude
    begins a short turn by itself: it was told that the person stopped it, and
    says that it starts none again. After a command it begins none, and hears of
    it with the next message. An id that is gone already is answered as a
    success.
  - BUILT 2026-12-22 (Claude): the row stays until Claude Code says that the
    task is gone. When it cannot (an older version), the line under the message
    says "Couldn't stop it" and why. A task from a Storvald before the tasks' ids
    has no button. Not built: "Stop all", and stopping what an agent runs itself.
    Check: `an_agent_in_the_background_is_stopped`.
- <span style='color:orange'>PENDING</span> **CL75: Remote Control stays as the
  person left it.**
  The user, 2026-12-25: "for some reason I have 2 sessions on my phone that I
  think I started in storvald that show "disconnected"". Both are Storvald's,
  of December 22 and 23, with Remote Control turned on in the chat.
  - Why: the chat's program runs on the PC and ends when Storvald is closed.
    Storvald then forgets that Remote Control was on (`State::let_go`), so the
    next start of that chat does not connect again.
  - Proposed: the chat keeps "on" in its note. As Storvald opens, a chat that had
    it on starts its program and connects again; the switch shows it. Not known:
    whether claude.ai shows it as the same session or a second one.
  - DECIDED 2026-12-25 (the user): "sounds good, build it, I'll check manually".
  - Built 2026-12-25: the chat's session folder has an empty file while it is on
    (`remote_control.rs`). After the window shows, chats of the open projects that
    have it start their program one after another and connect. A chat with it on
    keeps its program when its tab is closed, which ended it before. The switch
    off, and an end on the phone, take the file away.
  - PENDING - the user's try with a real `claude`:
    1. In the two chats that say "disconnected" turn **Remote Control** on once:
       Storvald did not remember it before.
    2. Close the tab of one: the phone stays connected. Write "hi" from the phone:
       its row under **Working on** says "busy", then "idle".
    3. Close Storvald, wait for "disconnected", open Storvald and no tab: each chat
       is connected again within seconds, one after another.
    4. On the phone: is it the same session with all that was said, or a second
       one beside it? Nobody could check that.
    5. Turn it off in one chat, close and open Storvald: that one stays off. End
       the other one on the phone: its switch in Storvald goes off.
  - Claude's decisions, for review: there is no limit, so ten chats with it on are
    ten `claude` programs while Storvald is open; a Storvald that runs live in
    Storvald never turns it on by itself; where a chat can't connect, the switch
    shows off and the next start tries again.

## Groups of steps (CL108, 2027-01-02)

The user gave the go and sleeps: "work on all, at the end summarize
decisions. remember perf, ergo, ease of use and rusty-ness as goals". So
Claude decided what follows.

What a person sees:

- **One line for all that Claude does between two messages**, in place of two
  lines for each command. While it goes on the line says what runs now, with
  its ring and its time: "Run the tests 34s", "Running 3 commands 34s". Once
  over: "Read boss.rs, ran 30 commands · 2 failed". One step alone keeps its
  own words: "Run the tests 34s", "Edited boss.rs +12 −3".
- **Its dot is how the last step ended.** A search that finds nothing counts
  as failed for Claude Code, so a dot that is red for one of thirty would be
  red nearly always. The words say how many failed.
- **A press opens its steps over the talk** (the steps' sheet), so nothing in
  the chat moves. Its title counts: "3 running · 5 done". A row a step: dot,
  what it was for, how the command starts, its time. The rows follow while
  Claude works.
- **A press on a row shows that step over the list**: the whole command with
  "Copy", then what it wrote. A text of more than 400 lines shows
  its first ones and a link that opens all of it in a pane beside the chat. A
  file that Claude read opens in its pane at once.
- **Esc or the arrow goes one step back, the cross or a press beside the
  sheet closes it.** Only then does Esc ask whether to stop Claude.
- **Thinking, steps and tasks are three things**: the animation with
  "Thinking 12s", the line of steps, and "3 background tasks" beside it for
  agents and commands in the background. That one, and "Agents" under the
  message, open the tasks in the same sheet: that list pushed the box up.
- **"Command" is what Claude waits for, "task" what runs in the background**
  (CL112), in the chat and under the message.
- **A list stands at the chat's right, level with the press** (CL112): the
  line that was pressed stays in view. One step in full has a long text, and
  is large, in the middle.
- **A task in the background opens as a step does** (CL113): its command and
  the last lines it wrote. Claude Code's answer to the tool names the task's
  number and the file it writes to (`TaskStart::of`), its list of tasks names
  neither.
- What Claude asks and what the person answered stays in the talk.

How it is built:

- The steps stay in `chat.jsonl` and are read at a press (`Chat::steps`): in
  the chats of this PC tools' lines are 86 % of all that is kept, and each was
  in memory twice and laid out. The chat keeps where a group starts and ends.
- `src/steps.rs` reads a step from the line kept of it, old ones too, so chats
  from before have groups at the next start. No second form in the file: new
  is `command`, all of a long command.
- What each tool wrote is in a file of `said/`, a change too: nothing unfolds
  in the talk any more, and that code is gone (`cut_text`).

Measured on the largest chat here (1,372 groups of 6,822 steps): its Markdown
went from 5.3 MB and 90,000 lines to 0.67 MB and 11,000. The longest group, 41
steps, is read in 2 ms (debug build).

Lost by it: Ctrl+F no longer finds a command's words, which are not in the
talk.

## Find in all files (CL117, design of 2027-01-02)

The user's idea: one key that looks wider with each press. Ctrl+F finds where
the person is, Ctrl+F again in all files of the project, a third time in any
open project (LATER).

Claude's proposal, where it says more than the idea:

- **First press**: the find bar as today, "Find in session". The way on is a
  button at its right, "All files  Ctrl+F", and not words in the placeholder:
  those go with the first letter typed, and a narrow pane cuts them.
  TurboDot's `FindBar` has the place for it (`say_more`).
- **Second press, the keyboard in the bar's field**: to the box over the
  project's tree, with the words typed so far. With the keyboard in the text,
  Ctrl+F leads back into the bar, as it does today.
- **The box** stands over the tree at all times: "Find in all files", with
  "Ctrl+F, F" at its right. Ctrl+Shift+F leads there at once, as in VS Code.
- **With words in it, what was found takes the tree's place**: a row for each
  file with its count, its lines under it, the words lit. A press opens the
  file at that place in the tab for a look, a double press keeps the tab. Down
  and Enter do it from the box. Esc empties the box, and the tree is back as
  it was, folds and scroll; Esc again leads back to where the person was.
- **How it searches**: no index. Measured here: 2,285 files with 47 MB in 0.1
  seconds. Threads read the files that `.gitignore` leaves in, the first places
  show as they come, the next letter stops the search before it. An index
  would have to be kept true at each save, and nothing here is slow enough.
- **Limits**: from two letters on, and at most 2,000 lines, with "and more"
  ("the" is in 112,000 lines here). Files with a byte 0 or over 5 MB are left
  out. Text typed and not saved is searched as it shows.
- **Big and small letters** are one, until a big one is typed. No regular
  expressions at first.
- **Code**: `find_in_files.rs` knows no page (folder and words in, places out),
  a page part of its own shows them. No new crate: `ignore` is in already. In
  TurboDot, `FindBar` says that Ctrl+F was pressed in its field.

Against it:

- Who presses Ctrl+F twice out of habit, to type other words, lands in the
  tree. Esc leads back.
- The box takes about 36 of the tree's height.
- Chats are not among the files: `.gitignore` leaves `.storvald/sessions` out.
  A part "Sessions" under the files could come later.

Built 2027-01-02. The user's addition: where no find bar opens, a small text
says "Ctrl+F again to search all files", for 4 seconds, where the bar would be.
Other than in the design above:

- Ctrl+F on one of the find bar's buttons goes on too, not in its field alone:
  who pressed "Down" is in the bar.
- From the first letter on, not from two: a search ends after 2,000 lines, so
  one letter takes no longer.
- The bar has its button only in a pane at least 580 wide. In a narrower one it
  would push the cross out of view; Ctrl+F works there all the same.
- Words selected in a file, a chat or a terminal go along with Ctrl+Shift+F.
- In a terminal Storvald takes Ctrl+F from the shell, but not from a program that
  fills the screen (an editor turns a page with it; Claude Code in its full-screen
  mode). An app that runs live keeps Ctrl+F too: it may have a find bar of its
  own. Ctrl+Shift+F is Storvald's in both.
- On Home and in Settings Ctrl+F does nothing: no project is there to look in.
- A file's first place on a line is lit and selected; a line with two has one
  row.
- In another project's page, a file's second Ctrl+F looks in the project whose
  tree is beside it, not in the one the file is of.

Files: `src/find_in_files.rs` looks, `src/project_page/find_all.rs` shows,
`src/find_key.rs` says which key asks what. TurboDot's `FindBar` got
`has_keyboard` and `words_in_use`.

## Questions for the user

- Q1 (CL1, CL3): the chat in gogo over `claude -p` first, a terminal
  second?
- Q2 (CL19): set up the trial in the Storvald repository?
  - Answered 2026-12-18 by Q8: yes, as step 1 of CL26.
- Q3 (CL12): the project memory's index: Claude Code's own name
  `MEMORY.md` in a memory folder, so Claude Code's memory writes there
  by itself? Or the user's `memory-project.md`, loaded by an `@` line,
  with Claude Code's own memory turned off (`autoMemoryEnabled: false`)
  and a rule that tells Claude where to write?
  - Answered 2026-12-18 by Q7: Claude Code's own `MEMORY.md`, in the
    project's `.storvald/memory-project-ai/` (CL12).
- Q4 (CL16): system skills named `/storvald:doc` (a plugin folder) or
  plain `/doc` (an added folder)?
  - Answered 2026-12-18 by Q7: a plugin, `/storvald:doc` (CL16).
- Q5 (CL18): which facts stay out of a public repository?
  - The user, 2026-12-18: the person, their PC, accounts (CL18).
- Q6 (CL21): the names Agents, Terminals, Todos, Skills & rules, Files,
  with "Agents" in place of "Intelligence"?
  - The user, 2026-12-18: "keep Intelligence".
- Q7 (CL24): the layout of the example?
  - The user, 2026-12-18: "layout works".
- Q8 (CL26): this order, with outside terminal windows first?
  - The user, 2026-12-18: "yes".
