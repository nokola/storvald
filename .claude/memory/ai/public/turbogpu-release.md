---
name: turbogpu-release
description: "The wgpu fork (D92) is released as the crate family `turbodot-wgpu` (was `turbogpu`, SV104); the user pushes and publishes; the fork STAYS a GitHub fork of wgpu"
metadata:
  node_type: memory
  type: project
  modified: 2026-12-05T01:24:12.002Z
---

SV104 (FanRust docs/todo-storvald.md): FanRust's wgpu fork (a clone of github.com/nokola/wgpu, local branch `fanrust-30.0.1`) is published as `turbodot-wgpu`, `turbodot-wgpu-core`, `turbodot-wgpu-hal`, `turbodot-wgpu-core-deps-{windows-linux-android,apple,wasm,emscripten}` (version 30.0.1; libraries keep wgpu's names, so code writes `use wgpu::..`; naga/wgpu-types stay crates.io's). Renamed from `turbogpu` on the user's go 2026-12-04 ("ok to rename to turbodot-wgpu"). NO pull requests to gfx-rs/wgpu for now.

The user, 2026-12-04: "I'd like to keep the fork for wgpu though to make it easy to update and maintain turbodot-wgpu and in some future maybe contribute". So: github.com/nokola/wgpu stays a fork of gfx-rs/wgpu; each GL change stays ONE commit on top of the wgpu release (a later PR takes that commit); the commits that only publish (names, README, changes file) sit on top and never go upstream.

**Why:** a crate on crates.io cannot carry `[patch]`, so TurboDot apps got neither the 2 GL crash fixes nor the frame hold (`hold_current`).

**How to apply:** local commits `da69a95d0`, `f0928003a`, `2849ea4bb` (the turbodot-wgpu rename) are NOT pushed — Claude never pushes the fork or runs `cargo publish`; `git branch`/`git tag` are denied there too. After the user publishes: Storvald and FanRust name `turbodot-wgpu` (one wgpu in a program), FanRust drops its `[patch.crates-io]`, and the frame hold moves into TurboDot (SV62 part 4). Related: [[fanrust-on-turbodot]].

**Update road (the user 2026-12-05: "just take the changes from official wgpu ..., merge them in ours, keep our changes, republish"):** new branch `turbodot-wgpu-<ver>` from the last one, `git merge v<ver>` (the USER runs switch/merge; Claude resolves), non-our files = the tag's bytes, run the CHANGES file's "Re-check on a wgpu upgrade" items. 31.0.1 merged as `a7afc0cf3`; from 31 the family is 8 crates (`-core-deps-windows` + `-core-deps-linux-android-bsd` replace `-windows-linux-android`). The fork folder has a rustup override to stable (the user: use latest Rust, not wgpu's pinned 1.97.1); wgpu's rust-toolchain.toml stays untouched. Storvald and FanRust build on 31.0.1 since SV111 (D232, 2026-12-05; Storvald `f38ede6`, FanRust `9d516ac0f`). wgpu 31 checks a pipeline layout's immediates against its shader (wgpu #9711): code that passed on 30 can fail there.

**Tag or trunk, case by case (the user 2026-12-05, after merging gfx-rs `trunk` into `turbodot-wgpu-31.0.1` with GitHub's sync, `a57e00514`: "release tag or trunk is ok, depending on the changes. will be case by case basis going forward - analyzing the changes, pulling if safe, updating if needed"):** a merge from `trunk` is not a mistake to flag. Before building on or publishing from the fork: `git fetch`, read what came in (`git log HEAD..origin/<branch>`, `git diff --stat`), say whether it touches our 8 GL changes or the published crates, re-check if it does. The fork's branch may move on GitHub between sessions: pull with `--rebase` before pushing an unpushed commit (`35f98f05e` went up as `4d4f5f9fa` that way).

**Change 9 published as 31.0.2 (2026-12-09, D265):** `472fa0d9a` (map of a GL read buffer copies only its range, right pointer), `8961d5ce1` (the changes file), `863c5c47d` (version 31.0.2). The user pushed and published; Storvald `5ce9f6c` and FanRust `101a5ee04` build on it.

**A new version of ours on the same wgpu release:** crates.io refuses a version twice, so raise the ONE workspace `version` line and the 8 `package = "turbodot-wgpu..."` lines in the fork's root `Cargo.toml` (README rule: raise the last number), `cargo update -w --offline`, commit, then `cargo publish --dry-run -p` the 8 before handing the user the push + publish commands. The fork's unpublished crates (naga, wgpu-types) read the new number locally too: harmless.

**Trying a fork change in a FanRust phone build before it is published:** append `[patch.crates-io]` to FanRust's `Cargo.toml` (NOT `.cargo/config.toml`: that reaches the tool's own `--locked` build and stops it) with paths for `turbodot-wgpu-hal`, `naga`, `naga-types`, `wgpu-types`, `wgpu-naga-bridge`, `wgpu-sync` (hal alone pulls a second naga). Keep copies first; after the build put `Cargo.toml` back and `git show "HEAD:./Cargo.lock" > Cargo.lock`.

**Trying a fork change in a Storvald scratch build before it is published (2026-12-11, SV154):** build a scratch copy of Storvald (`git archive HEAD | tar -x`) with `--config 'patch.crates-io.<name>.path="…"'` for `turbodot-wgpu`, `turbodot-wgpu-core`, `turbodot-wgpu-hal`, `turbodot-wgpu-core-deps-windows`, `wgpu-types`, `naga`, `wgpu-naga-bridge`. When the fork's version was already raised (31.0.2 to 31.0.3), the copied `Cargo.lock` still pins the published version and the patch is NOT used, with no error: run `cargo update <those names>` with the same `--config` flags first, and check the build prints `Compiling turbodot-wgpu-hal v<new> (<fork path>)`.

**Change 10 published as 31.0.3 (2026-12-11, D280):** `5aade906f` (a window's own DX12 swapchain is made with `DXGI_SCALING_NONE`; the first change outside the GL backend), `920c053c8` (the changes file), `0ba998df0` (version 31.0.3). The user pushed and published all eight. A publish prints "package … in Cargo.lock is yanked" for the fork's own lock file: a warning, it stops nothing. Check what is really published per crate at `https://index.crates.io/tu/rb/<name>` (last line): `cargo search` lagged, and one of the eight was still at the old version after the user's first round.
