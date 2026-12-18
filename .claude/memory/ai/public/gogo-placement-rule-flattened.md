---
name: gogo-placement-rule-flattened
description: "Gogo `when` pose ranking flattened 2026-08-31 (E2): more conditions win, equal count → later line in the file; G3005 kept; how to scan .gogo files for when-contests without missing spellings"
metadata: 
  node_type: memory
  type: project
  modified: 2026-08-31T08:03:51.704Z
---

Decided 2026-08-31 (user, E2 "specificity ladder you can hold in your head"):
one placement rule in both engines (FanRust gogo crate + FantasiaGodot addon) —
a `when` block needing MORE conditions wins a contested key (a composed pair
beats any single); at EQUAL count the LATER line in the file wins (CSS rule).
The old ladder (orientation < class < arrangement, three ranked pair classes,
Godot's activation-order tie-break) is gone from spec, REFERENCE, cards, G3005.md.
G3005 (class-`when` + orientation-`when` on one target = load error) was KEPT
on purpose: both always hold, file order alone would decide silently; its
justification text now says that instead of "a rank the file never states".

**Why:** the six-step ladder was unreadable six months later and the two
engines disagreed (GPAR47/GPAR49). Flattening fully (not keeping an
arrangement-beats-screen exception) was the user's call.

**How to apply:** an arrangement `when` and a screen `when` posing the same
key are settled by which block is LOWER in the file — a comment at such a
site must say so (see brush_options.gogo previewAbove seat, screen_view
fixture). When scanning `.gogo` files for contests, `when` has THREE
spellings: `when X {` multi-line, `when X { a.b=1 }` one-line, and brace-less
`when X a.b=1, c.d=2`; a grep for `{` misses the third (it hid the
screen_view fixture contest on the first pass). Pins: Rust
`equal_count_pairs_tie_to_the_later_line`,
`arrangement_and_screen_singles_tie_to_the_later_line`; Godot `_ladder_tests`.
Related: [[gogo-design-goals]], [[gogo-ui-language]], [[fanrust-experiment]].
