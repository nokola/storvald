# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-24T01:25:36Z, commit [a2a2040](https://github.com/nokola/storvald/commit/a2a20403b6616737f0cc79989e4549d62132dfb8), rustc 1.100.1, machine `github-ubuntu26`. 470 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,269,839 | -0.0 % | 3,323 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 792,677 | +0.0 % | 249 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 184,397 | +0.0 % | 69 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,142,705 | +0.0 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,809,840 | +0.0 % | 2,563 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,173,148 | +0.0 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,799,144 | +0.0 % | 2,557 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,344,659 | -0.3 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,711,117 | -0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,283 | +2.7 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 117,499 | +0.1 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,364,724 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 61,783 | +0.1 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,764,313 | -0.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,629,798 | +0.0 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 539,916 | +0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,221,723 | +0.0 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 67,213 | +0.1 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 128,684,089 | +0.2 % | 884 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 652,315 | +0.0 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 520,756 | +0.0 % | 52 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 201,364,900 | -0.0 % | 100 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 3,360,581,147 | +0.0 % | 3,581 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,229,258 | +0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 91,762,639 | -0.0 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 2,913 | +1.6 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 110,968 | +0.8 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-24T01:25:36Z | [a2a2040](https://github.com/nokola/storvald/commit/a2a20403b6616737f0cc79989e4549d62132dfb8) | `leave_and_come_back` | instructions | 110,083 | 110,968 | +0.8 % |  |
| 2026-12-24T01:25:36Z | [a2a2040](https://github.com/nokola/storvald/commit/a2a20403b6616737f0cc79989e4549d62132dfb8) | `slide_frame` | instructions | 2,867 | 2,913 | +1.6 % |  |
| 2026-12-24T01:25:36Z | [a2a2040](https://github.com/nokola/storvald/commit/a2a20403b6616737f0cc79989e4549d62132dfb8) | `open_code_page` | instructions | 128,375,910 | 128,684,089 | +0.2 % |  |
| 2026-12-24T01:25:36Z | [a2a2040](https://github.com/nokola/storvald/commit/a2a20403b6616737f0cc79989e4549d62132dfb8) | `still_frame` | instructions | 2,223 | 2,283 | +2.7 % |  |
| 2026-12-24T01:25:36Z | [a2a2040](https://github.com/nokola/storvald/commit/a2a20403b6616737f0cc79989e4549d62132dfb8) | `first_frame_of_list_page_again` | instructions | 8,370,436 | 8,344,659 | -0.3 % |  |
| 2026-12-23T10:28:33Z | [5dec340](https://github.com/nokola/storvald/commit/5dec34083dc4960bcfe355f03a489491d39e33ee) | `slide_frame` | instructions | 2,853 | 2,867 | +0.5 % |  |
| 2026-12-23T10:28:33Z | [5dec340](https://github.com/nokola/storvald/commit/5dec34083dc4960bcfe355f03a489491d39e33ee) | `dock_drop` | instructions | 2,227,245 | 2,221,645 | -0.3 % |  |
| 2026-12-23T09:47:04Z | [f46124a](https://github.com/nokola/storvald/commit/f46124ae6938384874e678e67edae9cd639ef542) | `color_code` | instructions | 92,388,252 | 91,892,486 | -0.5 % |  |
| 2026-12-23T09:47:04Z | [f46124a](https://github.com/nokola/storvald/commit/f46124ae6938384874e678e67edae9cd639ef542) | `dock_drop` | instructions | 2,221,603 | 2,227,245 | +0.3 % |  |
| 2026-12-23T09:18:58Z | [5593e0d](https://github.com/nokola/storvald/commit/5593e0df8def2142825ea827e775ee6bfdf08d0a) | `leave_and_come_back` | instructions | 110,923 | 110,083 | -0.8 % |  |
| 2026-12-23T09:18:58Z | [5593e0d](https://github.com/nokola/storvald/commit/5593e0df8def2142825ea827e775ee6bfdf08d0a) | `slide_frame` | instructions | 2,913 | 2,853 | -2.1 % |  |
| 2026-12-23T09:18:58Z | [5593e0d](https://github.com/nokola/storvald/commit/5593e0df8def2142825ea827e775ee6bfdf08d0a) | `color_code` | instructions | 91,789,804 | 92,388,252 | +0.7 % |  |
| 2026-12-23T09:18:58Z | [5593e0d](https://github.com/nokola/storvald/commit/5593e0df8def2142825ea827e775ee6bfdf08d0a) | `long_line_letter_typed` | instructions | 210,477,380 | 201,400,022 | -4.3 % |  |
| 2026-12-23T09:18:58Z | [5593e0d](https://github.com/nokola/storvald/commit/5593e0df8def2142825ea827e775ee6bfdf08d0a) | `open_code_page` | instructions | 136,994,002 | 128,299,595 | -6.3 % |  |
| 2026-12-23T09:18:58Z | [5593e0d](https://github.com/nokola/storvald/commit/5593e0df8def2142825ea827e775ee6bfdf08d0a) | `still_frame` | instructions | 2,283 | 2,223 | -2.6 % |  |
| 2026-12-23T08:44:21Z | [56bf2a0](https://github.com/nokola/storvald/commit/56bf2a0f235159272b7d9908d154c90b14bb5f47) | `leave_and_come_back` | instructions | 109,894 | 110,923 | +0.9 % |  |
| 2026-12-23T08:44:21Z | [56bf2a0](https://github.com/nokola/storvald/commit/56bf2a0f235159272b7d9908d154c90b14bb5f47) | `slide_frame` | instructions | 2,853 | 2,913 | +2.1 % |  |
| 2026-12-23T08:44:21Z | [56bf2a0](https://github.com/nokola/storvald/commit/56bf2a0f235159272b7d9908d154c90b14bb5f47) | `color_code` | instructions | 92,026,562 | 91,789,804 | -0.3 % |  |
| 2026-12-23T08:44:21Z | [56bf2a0](https://github.com/nokola/storvald/commit/56bf2a0f235159272b7d9908d154c90b14bb5f47) | `long_line_letter_typed` | instructions | 196,073,569 | 210,477,380 | +7.3 % |  |
| 2026-12-23T08:44:21Z | [56bf2a0](https://github.com/nokola/storvald/commit/56bf2a0f235159272b7d9908d154c90b14bb5f47) | `line_typed` | instructions | 1,141,583 | 521,089 | -54.4 % |  |
| 2026-12-23T08:44:21Z | [56bf2a0](https://github.com/nokola/storvald/commit/56bf2a0f235159272b7d9908d154c90b14bb5f47) | `line_typed` | allocations | 50 | 52 | +4.0 % |  |
| 2026-12-23T08:44:21Z | [56bf2a0](https://github.com/nokola/storvald/commit/56bf2a0f235159272b7d9908d154c90b14bb5f47) | `letter_typed` | instructions | 825,409 | 652,626 | -20.9 % |  |
| 2026-12-23T08:44:21Z | [56bf2a0](https://github.com/nokola/storvald/commit/56bf2a0f235159272b7d9908d154c90b14bb5f47) | `open_code_page` | instructions | 120,988,887 | 136,994,002 | +13.2 % |  |
| 2026-12-23T08:44:21Z | [56bf2a0](https://github.com/nokola/storvald/commit/56bf2a0f235159272b7d9908d154c90b14bb5f47) | `open_code_page` | allocations | 883 | 884 | +0.1 % |  |
| 2026-12-23T08:44:21Z | [56bf2a0](https://github.com/nokola/storvald/commit/56bf2a0f235159272b7d9908d154c90b14bb5f47) | `dock_drop` | instructions | 2,235,406 | 2,221,691 | -0.6 % |  |
| 2026-12-23T08:44:21Z | [56bf2a0](https://github.com/nokola/storvald/commit/56bf2a0f235159272b7d9908d154c90b14bb5f47) | `still_frame` | instructions | 2,223 | 2,283 | +2.7 % |  |
| 2026-12-23T01:20:51Z | [eaddff6](https://github.com/nokola/storvald/commit/eaddff66449ac6b17e4b1e1c4278d17fc49072d4) | `many_carets_down` | instructions | 4,632,351,562 | 3,357,310,258 | -27.5 % |  |
| 2026-12-23T01:20:51Z | [eaddff6](https://github.com/nokola/storvald/commit/eaddff66449ac6b17e4b1e1c4278d17fc49072d4) | `many_carets_down` | allocations | 3,596 | 3,581 | -0.4 % |  |
| 2026-12-23T01:20:51Z | [eaddff6](https://github.com/nokola/storvald/commit/eaddff66449ac6b17e4b1e1c4278d17fc49072d4) | `long_line_letter_typed` | instructions | 208,197,578 | 196,073,569 | -5.8 % |  |
| 2026-12-23T01:20:51Z | [eaddff6](https://github.com/nokola/storvald/commit/eaddff66449ac6b17e4b1e1c4278d17fc49072d4) | `long_line_letter_typed` | allocations | 115 | 100 | -13.0 % |  |
| 2026-12-23T01:20:51Z | [eaddff6](https://github.com/nokola/storvald/commit/eaddff66449ac6b17e4b1e1c4278d17fc49072d4) | `line_typed` | instructions | 2,375,895 | 1,141,583 | -52.0 % |  |
| 2026-12-23T01:20:51Z | [eaddff6](https://github.com/nokola/storvald/commit/eaddff66449ac6b17e4b1e1c4278d17fc49072d4) | `line_typed` | allocations | 51 | 50 | -2.0 % |  |
| 2026-12-23T01:20:51Z | [eaddff6](https://github.com/nokola/storvald/commit/eaddff66449ac6b17e4b1e1c4278d17fc49072d4) | `letter_typed` | instructions | 2,059,616 | 825,409 | -59.9 % |  |
| 2026-12-23T01:20:51Z | [eaddff6](https://github.com/nokola/storvald/commit/eaddff66449ac6b17e4b1e1c4278d17fc49072d4) | `letter_typed` | allocations | 54 | 53 | -1.9 % |  |
| 2026-12-23T01:20:51Z | [eaddff6](https://github.com/nokola/storvald/commit/eaddff66449ac6b17e4b1e1c4278d17fc49072d4) | `open_code_page` | instructions | 136,127,583 | 120,988,887 | -11.1 % |  |
| 2026-12-23T01:20:51Z | [eaddff6](https://github.com/nokola/storvald/commit/eaddff66449ac6b17e4b1e1c4278d17fc49072d4) | `open_code_page` | allocations | 848 | 883 | +4.1 % |  |
| 2026-12-23T01:20:51Z | [eaddff6](https://github.com/nokola/storvald/commit/eaddff66449ac6b17e4b1e1c4278d17fc49072d4) | `dock_drop` | instructions | 2,226,985 | 2,235,406 | +0.4 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `leave_and_come_back` | instructions | 110,618 | 109,894 | -0.7 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `slide_frame` | instructions | 2,920 | 2,853 | -2.3 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `color_code` | instructions | 92,201,276 | 91,896,288 | -0.3 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `many_carets_down` | instructions | 2,837,582,730 | 4,632,351,562 | +63.2 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `many_carets_down` | allocations | 3,020 | 3,596 | +19.1 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `long_line_letter_typed` | instructions | 196,144,094 | 208,197,578 | +6.1 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `long_line_letter_typed` | allocations | 109 | 115 | +5.5 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `line_typed` | instructions | 1,464,733 | 2,375,895 | +62.2 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `line_typed` | allocations | 50 | 51 | +2.0 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `letter_typed` | instructions | 824,180 | 2,059,616 | +149.9 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `letter_typed` | allocations | 53 | 54 | +1.9 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `open_code_page` | instructions | 121,710,163 | 136,127,583 | +11.8 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `open_code_page` | allocations | 842 | 848 | +0.7 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `dock_drop` | instructions | 2,245,609 | 2,226,985 | -0.8 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `dock_bar_step` | instructions | 8,682,288 | 8,628,607 | -0.6 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `splitter_drag_step` | instructions | 7,806,221 | 7,763,104 | -0.6 % |  |
| 2026-12-23T00:54:53Z | [f10282e](https://github.com/nokola/storvald/commit/f10282e61ec871a22c6e78ad9484966d94af54e5) | `still_frame` | instructions | 2,283 | 2,223 | -2.6 % |  |
| 2026-12-23T00:46:42Z | [12d8271](https://github.com/nokola/storvald/commit/12d82715cab348d5f7094ca6327788a43fb23511) | `color_code` | instructions | 91,878,397 | 92,201,276 | +0.4 % |  |
| 2026-12-23T00:46:42Z | [12d8271](https://github.com/nokola/storvald/commit/12d82715cab348d5f7094ca6327788a43fb23511) | `dock_drop` | instructions | 2,225,834 | 2,245,609 | +0.9 % |  |
| 2026-12-22T23:34:35Z | [2511ed5](https://github.com/nokola/storvald/commit/2511ed51e4e7fb69a9b8ee74894bf30c68f561a4) | `slide_frame` | instructions | 2,913 | 2,920 | +0.2 % |  |
| 2026-12-22T23:34:35Z | [2511ed5](https://github.com/nokola/storvald/commit/2511ed51e4e7fb69a9b8ee74894bf30c68f561a4) | `color_code` | instructions | 92,174,900 | 91,878,397 | -0.3 % |  |
| 2026-12-22T23:34:35Z | [2511ed5](https://github.com/nokola/storvald/commit/2511ed51e4e7fb69a9b8ee74894bf30c68f561a4) | `compile_controls_page` | instructions | 3,255,039 | 3,273,441 | +0.6 % |  |
| 2026-12-22T23:09:58Z | [6dd59f1](https://github.com/nokola/storvald/commit/6dd59f16954f01abb3c9492ce816d52df2a749b1) | `leave_and_come_back` | instructions | 110,375 | 110,655 | +0.3 % |  |
