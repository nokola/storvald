# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-23T01:20:51Z, commit [eaddff6](https://github.com/nokola/storvald/commit/eaddff66449ac6b17e4b1e1c4278d17fc49072d4), rustc 1.100.1, machine `github-ubuntu26`. 447 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,274,896 | +0.1 % | 3,323 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 792,269 | -0.0 % | 249 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 184,032 | -0.0 % | 69 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,142,238 | +0.0 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,809,532 | -0.1 % | 2,563 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,168,230 | -0.0 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,798,770 | -0.1 % | 2,557 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,363,740 | +0.0 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,711,117 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,223 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 117,433 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,364,630 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 61,666 | +0.0 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,763,111 | +0.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,628,595 | -0.0 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 539,967 | +0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,235,406 | +0.4 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 67,143 | +0.0 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 120,988,887 | -11.1 % | 883 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 825,409 | -59.9 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 1,141,583 | -52.0 % | 50 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 196,073,569 | -5.8 % | 100 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 3,357,310,258 | -27.5 % | 3,581 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,229,181 | -0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 92,026,562 | +0.1 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 2,853 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 109,894 | +0.0 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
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
| 2026-12-22T23:09:58Z | [6dd59f1](https://github.com/nokola/storvald/commit/6dd59f16954f01abb3c9492ce816d52df2a749b1) | `still_frame` | instructions | 2,277 | 2,283 | +0.3 % |  |
| 2026-12-22T22:31:00Z | [85b13bd](https://github.com/nokola/storvald/commit/85b13bd2b827cffc5314093e94026e0ced5dfa73) | `start_program` | allocations | 248 | 249 | +0.4 % |  |
| 2026-12-22T21:54:36Z | [6f1f618](https://github.com/nokola/storvald/commit/6f1f618af206c1ba316c837f393befe398421d8f) | `slide_frame` | instructions | 2,919 | 2,912 | -0.2 % |  |
| 2026-12-22T21:54:36Z | [6f1f618](https://github.com/nokola/storvald/commit/6f1f618af206c1ba316c837f393befe398421d8f) | `color_code` | instructions | 92,453,760 | 92,181,718 | -0.3 % |  |
| 2026-12-22T21:54:36Z | [6f1f618](https://github.com/nokola/storvald/commit/6f1f618af206c1ba316c837f393befe398421d8f) | `dock_bar_step` | instructions | 8,630,584 | 8,682,323 | +0.6 % |  |
| 2026-12-22T21:54:36Z | [6f1f618](https://github.com/nokola/storvald/commit/6f1f618af206c1ba316c837f393befe398421d8f) | `splitter_drag_step` | instructions | 7,764,968 | 7,806,184 | +0.5 % |  |
| 2026-12-22T17:54:07Z | [393a7dd](https://github.com/nokola/storvald/commit/393a7ddde7f353f78cfc3940aafcbcb3c976e8ed) | `slide_frame` | instructions | 2,912 | 2,919 | +0.2 % |  |
| 2026-12-22T17:54:07Z | [393a7dd](https://github.com/nokola/storvald/commit/393a7ddde7f353f78cfc3940aafcbcb3c976e8ed) | `color_code` | instructions | 91,892,375 | 92,453,760 | +0.6 % |  |
| 2026-12-22T17:54:07Z | [393a7dd](https://github.com/nokola/storvald/commit/393a7ddde7f353f78cfc3940aafcbcb3c976e8ed) | `dock_bar_step` | instructions | 8,682,802 | 8,630,596 | -0.6 % |  |
| 2026-12-22T17:54:07Z | [393a7dd](https://github.com/nokola/storvald/commit/393a7ddde7f353f78cfc3940aafcbcb3c976e8ed) | `splitter_drag_step` | instructions | 7,806,574 | 7,764,968 | -0.5 % |  |
| 2026-12-22T17:36:06Z | [d58f12d](https://github.com/nokola/storvald/commit/d58f12d9dd01e40d7749710afd2d6ac3a9317851) | `leave_and_come_back` | instructions | 109,541 | 110,663 | +1.0 % |  |
| 2026-12-22T17:36:06Z | [d58f12d](https://github.com/nokola/storvald/commit/d58f12d9dd01e40d7749710afd2d6ac3a9317851) | `slide_frame` | instructions | 2,843 | 2,912 | +2.4 % |  |
| 2026-12-22T17:36:06Z | [d58f12d](https://github.com/nokola/storvald/commit/d58f12d9dd01e40d7749710afd2d6ac3a9317851) | `color_code` | instructions | 92,391,905 | 91,892,375 | -0.5 % |  |
| 2026-12-22T17:36:06Z | [d58f12d](https://github.com/nokola/storvald/commit/d58f12d9dd01e40d7749710afd2d6ac3a9317851) | `text_change` | instructions | 66,986 | 67,169 | +0.3 % |  |
| 2026-12-22T17:36:06Z | [d58f12d](https://github.com/nokola/storvald/commit/d58f12d9dd01e40d7749710afd2d6ac3a9317851) | `dock_drag_step` | instructions | 538,750 | 540,027 | +0.2 % |  |
| 2026-12-22T17:36:06Z | [d58f12d](https://github.com/nokola/storvald/commit/d58f12d9dd01e40d7749710afd2d6ac3a9317851) | `slider_drag_step` | instructions | 61,497 | 61,722 | +0.4 % |  |
| 2026-12-22T17:36:06Z | [d58f12d](https://github.com/nokola/storvald/commit/d58f12d9dd01e40d7749710afd2d6ac3a9317851) | `scroll_step` | instructions | 3,357,925 | 3,365,113 | +0.2 % |  |
| 2026-12-22T17:36:06Z | [d58f12d](https://github.com/nokola/storvald/commit/d58f12d9dd01e40d7749710afd2d6ac3a9317851) | `still_frame` | instructions | 2,215 | 2,277 | +2.8 % |  |
| 2026-12-22T17:36:06Z | [d58f12d](https://github.com/nokola/storvald/commit/d58f12d9dd01e40d7749710afd2d6ac3a9317851) | `draw_list_of_list_page` | instructions | 2,704,012 | 2,711,530 | +0.3 % |  |
| 2026-12-22T16:38:46Z | [c2ec857](https://github.com/nokola/storvald/commit/c2ec857a161b54c0fc688a27f0d31c2d300f599f) | `leave_and_come_back` | instructions | 110,514 | 109,541 | -0.9 % |  |
| 2026-12-22T16:38:46Z | [c2ec857](https://github.com/nokola/storvald/commit/c2ec857a161b54c0fc688a27f0d31c2d300f599f) | `slide_frame` | instructions | 2,912 | 2,843 | -2.4 % |  |
| 2026-12-22T16:38:46Z | [c2ec857](https://github.com/nokola/storvald/commit/c2ec857a161b54c0fc688a27f0d31c2d300f599f) | `color_code` | instructions | 91,991,841 | 92,391,905 | +0.4 % |  |
| 2026-12-22T16:38:46Z | [c2ec857](https://github.com/nokola/storvald/commit/c2ec857a161b54c0fc688a27f0d31c2d300f599f) | `text_change` | instructions | 67,367 | 66,986 | -0.6 % |  |
| 2026-12-22T16:38:46Z | [c2ec857](https://github.com/nokola/storvald/commit/c2ec857a161b54c0fc688a27f0d31c2d300f599f) | `splitter_drag_step` | instructions | 7,823,585 | 7,799,132 | -0.3 % |  |
| 2026-12-22T16:38:46Z | [c2ec857](https://github.com/nokola/storvald/commit/c2ec857a161b54c0fc688a27f0d31c2d300f599f) | `slider_drag_step` | instructions | 61,626 | 61,497 | -0.2 % |  |
| 2026-12-22T16:38:46Z | [c2ec857](https://github.com/nokola/storvald/commit/c2ec857a161b54c0fc688a27f0d31c2d300f599f) | `scroll_step` | instructions | 3,421,616 | 3,357,925 | -1.9 % |  |
