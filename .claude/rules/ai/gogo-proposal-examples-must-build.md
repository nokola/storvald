---
name: gogo-proposal-examples-must-build
description: "Before proposing a gogo design with a .gogo line in it, check the line builds today (page::legal / a scratch compile)"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 39c9b67a-6942-42b6-bd70-5148b97707d8
  modified: 2026-12-14T05:54:21.037Z
---

Before showing the user a gogo design proposal that contains a `.gogo` line, check that the line builds today: read `page::legal` (`kind_row` in `crates/gogo-ui/src/page.rs`) for each word on each kind, or compile it in a scratch test.

**Why:** Claude's own lesson, 2026-12-13 (not the user's words). The RT19 proposal showed `style Tab { when selected bold=true }` and said "it is what happens today". No box took `bold=` then: it was a `Run`'s word and a text theme part's. The user agreed to a design whose example did not build, and the missing word (`bold=` on text boxes) had to be decided by Claude midway and flagged afterwards.

**How to apply:** for every proposal with file syntax, name which words are new on which kinds, as part of the proposal. A claim of "this is what happens today" needs a file that builds today. Related: [[gogo-kind-words-table]], [[surface-ergonomics-midstream]].
