---
name: read-github-jobs-after-a-push
description: "After a push to main, read both GitHub jobs (test and perf): Linux and macOS are built nowhere else; how to read why one failed without signing in"
metadata:
  type: project
---

A push to `main` is checked on GitHub by two workflows: `test` (Windows,
Linux, macOS, and the crates' packages) and `perf` (instruction counts).
Read both when they are over, in the background: nothing waits for
them (`.claude/rules/ai/github-jobs-checked-async.md`).

**Why:** the work is done on one Windows PC. From `f494446` to `2818bb4`
(2026-12-18, 16 pushes) `test` was red and nobody looked: three tests
called `turbodot::debug_cpu_picture`, which exists on Windows alone, so
no test at all was built for Linux and macOS.

**How to apply:** the logs need a sign-in, the reasons do not:

- `https://api.github.com/repos/nokola/storvald/actions/runs?head_sha=<sha>`
  gives the runs, `actions/runs/<run id>/jobs` their jobs;
- `check-runs/<job id>/annotations` says why a job failed: the build's
  errors, or the failing tests by name.

A push that changes only files in `paths-ignore` of `test.yml` and
`perf.yml` (`docs/todo-*.md`, the website's pages) gets no run: the list
of runs for its commit is empty. Wait for nothing then.

60 calls an hour without a sign-in: ask every two minutes, not faster.
The `test` workflow takes about 20 minutes. What `perf` says is in
[perf-regression-suite](perf-regression-suite.md).

A test that draws with the CPU gets `#[cfg(target_os = "windows")]`, its
helpers too.
