---
name: ideal-design-first-games-in-view
description: "For TurboDot/gogo design forks the user picks the ideal long-term design over the quick road, rejects \"one frame late\", and wants games (3D world UI, VR HUD) kept in view"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 39c9b67a-6942-42b6-bd70-5148b97707d8
  modified: 2026-11-26T00:00:01.841Z
---

User, 2026-11-25, during the collage move's design (FanRust DECISIONS.md
D157). Their words: "I don't like one frame late", "what's the ideal
design decision going forward?", "build item 2 first, let's discuss
design", "when designing, keep in mind games that might make use of
world-view gogo UI (e.g. showing damage in 3d world as enemies are hit
or hud-s in VR)", "investigate potential other designs too and pros/cons.
easy to read/write/understand/maintain/ergonomic/performant are goals".

**Why:** offered a staged path (scaffolding now, final shape later), they
chose to build the engine feature first so the page lands in its final
shape once. Offered a small read-only call ("P") against a general one
("Q", a page kept off screen), they chose the one that also serves games.

**How to apply (my reading):**
- At a design fork, lead with what the ideal end state is and say what
  it needs; do not lead with the cheapest step. Offer the staged path as
  the alternative, not the default.
- Treat "shows a frame late" as a defect to design out, not a cost to
  accept. If my wording could be read as "this will be a frame late",
  say plainly whether it is.
- For an engine API, survey other designs with pros and cons against:
  easy to read, write, understand, maintain; ergonomic; performant;
  reusable. Name the game cases it must not shut out (panels in a 3D
  world, VR HUD, many labels over enemies).
- A function name should say WHEN or WHAT plainly (`after_layout`,
  `before_draw` won over `laid_out`, `gpu_prepare`); the user asks
  "what exactly is laid out?" when a name hides its subject.
- Discoverability is a design goal: types that lead to the right call,
  doc cross-links, a cookbook recipe named for the task.

2026-12-04, made general (SV62's rest, Q9): "we're going for ideal long
term in general, for everything. steps towards are OK". So EVERY
choice (not only design forks: test layout, build scripts, names) aims
at the ideal end state; a step toward it is fine when it is said to be
a step. Also: "I don't want random code execution for folks" (no
build script in a crate Storvald publishes).

Related: [[gogo-design-goals]], [[surface-ergonomics-midstream]],
[[turbodot-move-no-loss]], [[fanrust-on-turbodot]].
