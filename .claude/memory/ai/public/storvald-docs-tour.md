---
name: storvald-docs-tour
description: "Storvald docs: a Rust example of a TurboDot program is cut from examples/tour/src/lib.rs (compiled, a test a recipe); gogo-with-own-host examples from docs/examples/host_tour.rs"
metadata:
  type: project
---

Since 2026-12-07 (SV121 point 5; the user: "Move to tour file") Storvald has `examples/tour` (package `turbodot-example-tour`, not published): one program, a module a COOKBOOK recipe, its pages in `ui/`, and a test for each recipe at the end of `src/lib.rs` (the GPU one is `#[ignore]`d; run it with `WGPU_BACKEND=vulkan cargo test -p turbodot-example-tour -- --include-ignored`). `crates/gogo-ui/tests/docs_examples.rs` accepts a block tagged `rust` when it is a run of lines (indent and blank lines ignored, comment lines count) of `docs/examples/host_tour.rs` or of `examples/tour/src/lib.rs`.

**Why:** 34 of 68 Rust examples were `rust partial`, which nothing checks. Written as a program, the tour found two things the docs had wrong or left out on its first day: `host.language.shown()` named the old language inside `language_changed`, and a `draw=gpu` page with no depth needs the depth format once any page of the program says `depth=true`.

**How to apply:** a new Rust example of TurboDot in Storvald's docs goes into the tour first, with a test, then is cut line for line; reshape the tour so the lines the doc shows sit together. `rust partial` is for code a build generates or a part an app writes itself (5 left since 2026-12-07: 4 in the COOKBOOK, 1 in the REFERENCE; the docs test prints "65 cut from the tours, 5 unchecked" after SV124, when the COOKBOOK's `handler_name` function block was deleted for the call `page.handler_name(&ev)`; the six that call by names a build writes are cut from the tour's module `built_names`, which has a small host of its own, and from `custom_stepper_with_int32`). One program has one depth choice: the tour's world page says `depth=true`, so every pipeline in it names the depth format. Related: [[name-the-referent-in-docs]].
