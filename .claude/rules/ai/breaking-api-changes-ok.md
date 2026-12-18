---
name: breaking-api-changes-ok
description: "TurboDot/gogo public API may break when the change improves ergonomics or perf; no need to ask per change"
metadata:
  type: feedback
---

The user, 2026-12-07, answering the proposal that TurboDot's `App::frame` stop returning a bool: "Yes. Ok to make breaking changes to public apis in general if it improves ergo or perf".

**Why:** the project builds for the long term ([[ideal-design-first-games-in-view]]); FanRust is the only app on TurboDot and gogo today, so a break costs one sweep.

**How to apply:** a break alone is no reason to hold back or to keep an old way beside the new one. Still: design changes go to the user first ([[gogo-design-goals]]); this only removes "it breaks the API" as an objection. List every break in the report, and move FanRust in the same pass ([[fanrust-on-turbodot]]).
