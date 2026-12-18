---
name: gogo-written-overflow-clips-input
description: "gogo hit-testing: a node with a written size whose NON-overlay child overflows becomes a clipping box (GPAR37) and cuts input outside its rect — a rotated Image's un-turned layout box counts; mark such children overlay=true"
metadata: 
  node_type: memory
  type: project
  originSessionId: c3d99a55-e829-4c90-8e99-9f050033e4ce
  modified: 2026-09-05T18:04:46.103Z
---

In the FanRust gogo runtime `draw::clips()` treats a node with an exact/max width or height as clipping when any non-overlay, non-negative-margin child lays out past its box ("written-size overflow"). `hit_laid_at` then refuses hits outside that ancestor's rect, so a touch slop that hangs over the edge (the vert picker's −12 panelTouchTarget) dies even though the slop itself is `overlay=true`.

**Why:** 2026-09-05 the brush page's rotated strip `Image pickerImage 244x40 rotate=90` inside the 40x244 `colorPickerVert` made the control a clipping box; the canvas-side slop press hit `middlePanel` instead of the picker (shipped M12.1 vpHit pin).

**How to apply:** a child whose LAYOUT box is bigger than its visual (rotated images, hang-out decorations) goes `overlay=true` — it then neither sizes nor clips the parent. When a pin says a press landed on the wrong node, call `gogo::draw::hit(page,&res,&rects,x,y,false)` in the test and print the winner before guessing. Related: [[gogo-host-writes-and-children]], [[gogo-arena-children-first]].
