---
name: gogo-no-action-at-a-distance
description: "gogo rules must not let one written word silently change another behavior; an explicit, visible cost (an empty match arm) beats action at a distance"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 39c9b67a-6942-42b6-bd70-5148b97707d8
  modified: 2026-12-17T22:01:16.938Z
---

When a gogo rule could be "simplified" so that writing one word turns off
an unrelated behavior, the user prefers the explicit, slightly noisier form.

2026-12-17, GT39 in Storvald's docs/todo-gogo-tools.md: a named Input with
`on:edit=` and `on:key=` still reports its `change` under its own name, so
Rust code needs an empty `Handler::FindText => {}` arm. Claude proposed
"any `on:` word turns off the name's handler". The user: "accept occasional
empty arm is better, otherwise we have action at distance" (adding
`on:hover=` to a Button would have silently stopped its press handler).

**Why:** a reader of a `.gogo` line must be able to predict what it does
from that line alone; a word that switches off something else breaks
"hidden semantics made visible" ([[gogo-design-goals]]).

**How to apply:** before proposing a gogo rule change, ask whether adding or
removing one word changes a behavior the line does not name. If yes, prefer
keeping the explicit form, and say so in the proposal. Related:
[[gogo-keyword-newcomer-test]], [[gogo-new-word-collision-checks]].
