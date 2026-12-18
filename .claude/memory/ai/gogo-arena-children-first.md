---
name: gogo-arena-children-first
description: "FanRust gogo Page arena: NO index range is a subtree (children-first placement over-reaches later siblings; repeat rows cloned at the arena's END are under-reached). Since 2026-09-14 (D41) the range cannot be spelled — walk Page::descendants / Page::is_under (declared) or Resolved::tree (placed)"
metadata: 
  node_type: memory
  type: project
  originSessionId: 06a5e03b-f6d6-457f-ad3e-b4b02c9b5a2a
  modified: 2026-09-14T10:17:18.813Z
---

The Rust gogo `Page.nodes` arena (`compile.rs place_children`) pushes ALL of a parent's children first (so `children: (first, count)` is one range), then recurses. Two faces of the same trap:

- **Over-reach:** `id+1..subtree_end` also holds every later sibling and its subtree.
- **Under-reach:** `Page::clone_subtree` appends a repeat's rows at the arena's END and no ancestor's mark ever grows, so after the first `set_items`/`set_count` every ancestor's range MISSES its rows.

**Why:** four bugs (2026-09-05 `behavior_at`, `list_rows`/`moved_rects`; 2026-09-06 the compiler's descendant-`when` scan; 2026-09-13 B37 the draw walk — the font strip's names stood still while the settings sheet slid, because the rows were past the sheet's range).

**State since D41 (2026-09-14):** `Node::subtree_end` is a `SubtreeEnd` newtype only page.rs reads; `Page::subtree_end`/`subtree_scan` and the public `NodeId::range` are gone; the crate has `#![deny(deprecated)]` as the fence. The walks: `Page::descendants(id)` (declared tree, pre-order, stackless) + `Page::is_under`; `Resolved::tree` (`PlacedTree` in `crates/gogo/src/tree.rs`: `children`/`paint_children`/`subtree`/`all_children`/`is_under`, no allocation). The draw walk carries an `Xform` down the placed tree instead of moving rects by range. `clone_subtree` returns `Cloned` (the one contiguous run that IS a subtree) — the compiler places a repeat's template LAST among its children and lays its body out FIRST so that run is exact (debug_assert in the clone).

**How to apply:** never ask "is X inside Y" by index; use the walks above. If a new walk needs the placed tree, read `res.tree`, never build child lists. A bare `page.is_under(`/`].parent` read needs a `declared on purpose` note on the line (lint `todo_bugs_seat_parent_walks.rs`). Related: [[gogo-ui-language]], [[fanrust-experiment]].
