---
name: gogo-compiler-overflow-bisect
description: "A FanRust `app` build that dies with STATUS_STACK_OVERFLOW in build-script-build is a .gogo construct recursing in the gogo compiler (no diagnostic); bisect by compiling file VARIANTS through gogo::compile_file on a big-stack thread, one process per variant"
metadata:
  node_type: memory
  type: project
  originSessionId: bb3b94f6-2cc7-4d50-a137-7598aac47bff
  modified: 2026-10-03T07:50:27.793Z
---

When `cargo build -p app` fails with `process didn't exit successfully: build-script-build (exit code: 0xc00000fd, STATUS_STACK_OVERFLOW)`, the gogo compiler recursed forever on a construct in one `.gogo` page — there is no diagnostic, and a 512 MB stack still overflows (2026-10-03, D112: a nested widget passing a param on under its own name, `NameChip chip label=$label` inside a widget with `$label`; fixed in `compile.rs` `param_in_scope`).

**Why:** the overflow kills the process before any diag prints, so the usual "read the error" road is closed; guessing the construct cost several rounds.

**How to apply:** write variants of the page into `crates/app/ui/zz_variant_*.gogo` (they must sit in that folder so `uses` paths resolve; DELETE them before building `app` again — build.rs compiles every `.gogo` there), and a throwaway test in `crates/gogo/tests/` that reads `GOGO_SCRATCH_FILE`, calls `gogo::compile_file` on a `std::thread::Builder::new().stack_size(..)` thread and prints `c.diags`; run `cargo test -q -p gogo --test <scratch> -- --nocapture` ONCE PER VARIANT (an overflow ends the process, so variants cannot share a run). Start by confirming the committed page (`git show HEAD:./path`) compiles, then drop one new construct per variant. A variant that compiles with G0044 "name used twice" or similar is still a hit: the overflow is gone. Related: [[gogo-ui-language]], [[gogo-kind-words-table]].

Index line before the index was compacted on 2026-11-22:
[gogo compiler overflow bisect](gogo-compiler-overflow-bisect.md) - STATUS_STACK_OVERFLOW in app build-script = a .gogo construct recursing; variants + compile_file on a big-stack thread, one process each
