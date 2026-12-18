---
name: page-or-widget-rule
description: "READ BEFORE MOVING A PART: when a part is a page and when a widget (the user agreed 2026-11-30/12-01), and how a child page meets its parent since Storvald 3ef4f77: ChildPage box, page signals, with_page, with_child_page"
metadata:
  node_type: memory
  type: project
  originSessionId: 39c9b67a-6942-42b6-bd70-5148b97707d8
  modified: 2026-12-01T09:15:08.865Z
---

**The rule** (Claude's, discussed with the user 2026-11-30 and 2026-12-01, the user: "do all a..e"; written in Storvald's COOKBOOK, "Should a part be a page or a widget?"). A part is a widget unless one holds:

1. The user goes to it and leaves it by back.
2. Making it is heavy (pictures, GPU work, hundreds of nodes), or nothing of it may stay in memory.
3. Its code needs the program (`Host`: app state, nav, back key, GPU).

A widget with `visibility=gone` is cheap: gogo skips its layout, draw and touch; only its nodes are made with the page. So "not always shown" is no reason for a page. The user agreed widgets need no unloading for now (2026-12-01: "probably not at this point").

**How a child page meets its parent** (built 2026-12-01, D189; Storvald `3ef4f77`, FanRust `d1e07bcc4`):

- The parent's file: `ChildPage welcome page="welcome_dialog.gogo", on:start_pressed=WelcomeStartPressed`. `page=` types the box (`gogo_ui::ChildPageBox<…::Handler>`): setting another file's page does not build; `NAMES.x.node()` is the plain node that takes any page. Only a page's own file names a page (not a widget, not a repeat's row).
- The child's file: `page { signal start_pressed  View root { … } }`; its code raises `host.emit(ui::<file>::Signal::StartPressed)`. The parent's `handle` gets the wired handler after the child's function returned, before layout, with no allocation.
- Calls that run at once and allocate nothing: `host.with_page::<P>(…)`, `host.with_child_page(NAMES.box, |page: &mut P, host| …)`; the same two on `Program`. A page whose function is running is not reached (returns false).
- **`tell` is gone**: the user found `nav.tell` jargony (2026-12-01); `Program::tell` and `Nav::tell` are `with_page`. FanRust's own `Main::tell_toolbar` and `tell_layers` still carry the word (not renamed, not asked).
- `host.ui.set_visibility(node, Visibility::SpaceOnly)` writes the third visibility word.

**Why:** the user asked "when is something a page and when a widget? any potential for ergo improvements?" before part 3 of the main screen's step, which has to choose for the brush list and the stroke panel.

**How to apply:** at any move say for each part which of the three holds, with what it costs to make (part 3, D190: the stroke panel, the magnifier's spot and the brush list were all widgets by it; the user: "Go per your recommendation"). In FanRust B and C gain little while Main keeps the logic (a signal goes child page, parent page, `MainAsk`, Main). The line `let PageUi { page, runtime, .. } = &mut *host.ui;` stays where code takes page and runtime apart (Claude first told the user helpers would remove most of the 53; they remove a handful). Related: [[turbodot-backdrop-page]], [[fanrust-on-turbodot]], [[keywords-ask-before-implementing]].
