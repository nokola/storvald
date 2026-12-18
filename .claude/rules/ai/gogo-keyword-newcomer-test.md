---
name: gogo-keyword-newcomer-test
description: "READ BEFORE PROPOSING a gogo keyword or control: a newcomer who reads no docs and no source must get it; nouns, not verbs; a kind that owns the behaviors, with looks written in the file"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 39c9b67a-6942-42b6-bd70-5148b97707d8
  modified: 2026-12-15T08:27:49.278Z
---

What the user said while designing tabs for gogo (2026-12-14 and 2026-12-15, Storvald `docs/todo-tabcontrol.md`, "Design E as agreed"):

- On a keyword: "`look` keyword - I don't like it. reads like a verb to me. imagine user comes to gogo without any outside knowledge. they won't read teh source either". They took `template` (a noun known from elsewhere) and `Tab`. They then asked for pros and cons of `for_layout=Row` against `layout=Row` and took `for_layout=`: a word that cannot be misread as something else the line might mean.
- On composing a control from general parts (Claude had proposed tabs as `choice` plus eight general behaviors): "things like scroll, keyboard interaction, middle mouse button etc. feels to me like `tabs` keyword would suite it better … because then folks won't have to write in behaviors". So: a dedicated kind owns the behaviors; the looks stay written in the file (a `template` block, rows as written lines).
- On a default: "maybe we require layout block? that would make it obvious how to have vertical tabs". A required line that shows the other way to write it won over a hidden default.
- On the family: "also think about Tree which will come shortly. would be good to consider it in the design so gogo feels cohesive".

**Why:** gogo's goals are easy to read, write and find ([[gogo-design-goals]]); the user measures a word by a reader with no background, not by what the docs or the code already call a thing.

**How to apply (my reading):**
- Test each proposed keyword: would someone who never saw gogo guess what it does? Is it a noun? Can it be read as another thing on that line? Offer a short table of candidates with how a newcomer reads each.
- When a control has behaviors of its own (keys, scroll, close), propose a kind that gives them with no page code, and keep its looks as lines the page writes. Do not lead with "compose it from general parts".
- When a default hides a choice a writer will want (a direction), propose requiring the line, with a build error that shows both forms.
- Design a new control together with its siblings (List, Tabs, Tree): the same words mean the same in each.
- My first proposals in that talk were the cheap step (a recipe), then a shipped widget, then `choice`; the user steered three times. Lead with the ideal end state ([[ideal-design-first-games-in-view]]).
