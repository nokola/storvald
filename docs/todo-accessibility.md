# Accessibility — a screen reader reads what gogo shows (2026-12-22)

This file exists because the user asked for it on 2026-12-22: "build
accessibility with accessKit https://github.com/AccessKit/accesskit in gogo".
It serves the rule that a design point goes into a tracker the turn it is said.

How it was produced: from a read of the code. No screen reader was run for it
yet; checks that need one say READER.

Sources of truth it sums up: [cards/_accessibility.md](cards/_accessibility.md)
(what works today and what is missing), the cookbook's "How do I make my UI
accessible?", and the checks of the Godot version named in
`crates/gogo-ui/tests/godot_scroll_input.rs`.

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## What it must hold to

- With no reader on: no work and no allocation in a frame, nothing at the
  start.
- A page's file says nothing new for what gogo knows by itself: a Button with
  words has a name, a Slider its value. `accessibility_name=` names what has no
  words.
- What a reader presses does what a click does: the same handlers hear it.

## Overview

| id | What the person gets | Status |
|---|---|---|
| AX1 | The design: roles, names, ids, what sends an update and when | <span style='color:red'>TODO</span> |
