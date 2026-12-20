---
name: github-jobs-checked-async
description: "Never wait for GitHub's jobs (perf, test, packages) after a Storvald push before going on; check them in the background and report when they land"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 39c9b67a-6942-42b6-bd70-5148b97707d8
  modified: 2026-12-11T17:25:47.397Z
---

The user, 2026-12-11: "no need to wait on github jobs - now or in the future. just keep going and check them async. helps move faster while still keeping perf in check".

Again, 2026-12-20: "why wait for github checks? do it async, faster to develop and if they fail we have the code to investigate".

**Why:** a GitHub run takes 10 to 20 minutes; holding the FanRust commit, the records or the next task for it slowed every round. The local gates (full tests of both repositories, the pin check both ways) are what a commit waits for.

**How to apply:** after a Storvald push, start the wait-and-compare (`scratchpad\sv123\gh.py <sha>`, then `warm\perf_cmp.py`) as a background task of its own, never chained in front of the pin check or anything else; move pins, commit FanRust and start the next task at once. When the run lands, read the perf job's conclusion, failed steps and counts as before ([[perf-regression-suite]]) and tell the user in the next message; a red perf job is still fixed at once (as SV143's was, D278). The pin check still gates the FanRust commit.
