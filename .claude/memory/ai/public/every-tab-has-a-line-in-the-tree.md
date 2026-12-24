---
name: every-tab-has-a-line-in-the-tree
description: "Storvald's project page: each tab at the right has a line in the tree at the left, which says what it does now"
metadata:
  type: feedback
---

The user, 2026-12-24: "As general rule - every tab on the right has a line item in the tree on the left."

**Why:** the tree is where a person looks for what is open and at work. A tab with no line can only be found by reading the tabs, and nothing says that it builds, runs or waits while another tab shows.

**How to apply:** a new kind of pane (`crates/storvald/src/pane_kind.rs`) comes with a row in `side_rows.rs`: a press on the row shows the tab, picking the tab picks the row, and a tab that does something says what at the row's right (`building 12 of 287`). A test holds that each `PaneKind` has one.
