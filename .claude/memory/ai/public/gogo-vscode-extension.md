---
name: gogo-vscode-extension
description: "gogo syntax highlighting for VS Code: published on the Marketplace as nikolamsft.gogo-language (Gogo UI); source is the vscode folder (FanRust/crates/gogo/vscode until the gogo repo graft, then vscode/ at the top of nokola/storvald); installed here from the Marketplace, NOT a junction; vscode_grammar test pins the kind list to KIND_WORDS"
metadata:
  node_type: memory
  type: project
  modified: 2026-11-10T06:36:37.501Z
---

The gogo VS Code extension is a TextMate grammar: package.json +
language-configuration.json + syntaxes/gogo.tmLanguage.json (+ README,
LICENSE). No language server.

Checked 2026-11-09:
- It is PUBLISHED on the VS Code Marketplace: id `nikolamsft.gogo-language`,
  display name "Gogo UI", publisher display "Nokola", version 0.2.1.
- On this PC it is installed from the Marketplace (folder
  `%USERPROFILE%\.vscode\extensions\nikolamsft.gogo-language-0.2.1`, a plain
  directory, installed 2026-10-18). The October junction named
  `gogo-language` into FanRust no longer exists, so a grammar edit in the
  repo does NOT show in the editor until a new version is published or a
  dev install is made again.
- The published 0.2.1 grammar and language configuration are byte-identical
  to the repo copy.
- Source of truth: `FanRust/crates/gogo/vscode` until the user runs the gogo
  graft; after it, `vscode/` at the top of
  nokola/storvald (outside the crate, so it stays out of the crates.io package).
  Publish from there. package.json has no `repository` field yet; add
  nokola/storvald at the next release.

PUBLISHED 0.2.3 by the user on 2026-11-09 (Marketplace lists 0.2.3,
0.2.2, 0.2.1; clone commit `f7af4d7`). To ask the Marketplace which
version is live: POST
`https://marketplace.visualstudio.com/_apis/public/gallery/extensionquery`
with header `Accept: application/json;api-version=3.0-preview.1` and body
`{"filters":[{"criteria":[{"filterType":7,"value":"nikolamsft.gogo-language"}]}],"flags":1}`.

Publish facts checked 2026-11-09, before that publish: the source is
`vscode/` in this repository. 0.2.2 differed from the published
0.2.1 in `package.json` alone (version, `repository`, `bugs`); grammar and
language configuration were byte-identical. The npm tool is
`@vscode/vsce` (`npx vsce` offers the old, retired package). Azure DevOps
"all organizations" tokens, the kind `vsce publish` needs, stop working on
2026-12-01, so the route with no token is: `npx @vscode/vsce package`,
then upload the `.vsix` at
marketplace.visualstudio.com/manage/publishers/nikolamsft. The extension's
README (the Marketplace page) has a typo "performace" and an unclosed
parenthesis in the keywords line.

**Why:** the user asked for gogo highlighting; a TextMate grammar is the only
mechanism VS Code supports without a language server.

**How to apply:** when a node kind is added to `page.rs` `KIND_WORDS`, the
`vscode_grammar` test fails with the alternation to paste into the grammar's
`builtin-type` rule (`cargo test -p gogo --test vscode_grammar` in FanRust,
`-p gogo-ui` in the gogo repo). Other keywords (`when`, `uses`, `atlas`, ...)
are hand lists in the `structure-keyword` / `control-keyword` rules. To check
a grammar change against every real page without the editor: a node script
with `vscode-textmate` + `vscode-oniguruma` tokenizing the app's `.gogo`
pages and listing tokens with no scope (2026-10-03: 9999 lines, none
uncovered). An LSP (diagnostics from `diag`, hover) would layer on top.
Related: [[fanrust-ui-hot-reload]].

The repo was named nokola/gogo until 2026-11-12 (the old address forwards).

PUBLISHED 0.2.8 by the user on 2026-12-16 (bumped in Storvald `7d01f00`; adds `Splitter`, `Pane`, `Dock`, `Toolbar` to the kinds). The route that worked: `npx @vscode/vsce package` in `vscode/`, then Update with the `.vsix` on the publisher page.

Index line before the index was compacted on 2026-11-22:
[gogo VS Code extension](gogo-vscode-extension.md) - PUBLISHED as nikolamsft.gogo-language 0.2.3 (user, 2026-11-09); source = vscode/ in the gogo repo; installed from Marketplace, NOT a junction; Marketplace version query recipe in file
