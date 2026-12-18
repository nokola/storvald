---
name: storvald-unit-tests-no-repo-files
description: A Storvald unit test in crates/*/src that reads ../../assets (fonts) fails the packages run: the published package has no repo files
metadata:
  type: project
---

Found 2026-12-11 (D287): a new unit test in `crates/gogo-text/src/parley_parts.rs` read `concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")`; the workspace run passed, the `packages` run (each crate's published package tested alone, `both_tests.ps1` and GitHub's `packages` job) failed with "path not found" after 29 tests.

**Why:** `cargo package` leaves out the repo's `assets/` and `tests/*.rs`; unit tests in `src/` ARE compiled and run from the package.

**How to apply:** a test that needs a repo font goes in `crates/<crate>/tests/` (not packaged), or is font-free (`include_str!` of a file inside `src/` is fine), or is `#[ignore]` like the Windows-font tests (then it runs only with `--include-ignored`, not in the full run). Related: [[perf-regression-suite]], [[green-only-counts-ran]].
