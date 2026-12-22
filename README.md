# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-22T21:54:36Z, commit [6f1f618](https://github.com/nokola/storvald/commit/6f1f618af206c1ba316c837f393befe398421d8f), rustc 1.100.1, machine `github-ubuntu26`. 439 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,254,601 | -0.0 % | 3,323 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 790,862 | +0.0 % | 248 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 184,185 | +0.1 % | 69 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,142,298 | -0.0 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,810,874 | +0.1 % | 2,563 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,169,117 | -0.0 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,799,466 | +0.1 % | 2,557 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,364,691 | -0.0 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,711,117 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,277 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 117,500 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,364,756 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 61,772 | -0.0 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,806,184 | +0.5 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,682,323 | +0.6 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 540,024 | -0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,223,129 | +0.1 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 67,201 | -0.0 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 121,569,445 | -0.1 % | 842 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 824,561 | +0.0 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 1,465,110 | +0.0 % | 50 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 196,144,029 | -0.0 % | 109 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 2,837,668,236 | +0.0 % | 3,020 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,229,491 | +0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 92,181,718 | -0.3 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 2,912 | -0.2 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 110,503 | -0.0 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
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
| 2026-12-22T16:38:46Z | [c2ec857](https://github.com/nokola/storvald/commit/c2ec857a161b54c0fc688a27f0d31c2d300f599f) | `still_frame` | instructions | 2,277 | 2,215 | -2.7 % |  |
| 2026-12-22T16:38:46Z | [c2ec857](https://github.com/nokola/storvald/commit/c2ec857a161b54c0fc688a27f0d31c2d300f599f) | `draw_list_of_list_page` | instructions | 2,766,600 | 2,704,012 | -2.3 % |  |
| 2026-12-22T16:38:46Z | [c2ec857](https://github.com/nokola/storvald/commit/c2ec857a161b54c0fc688a27f0d31c2d300f599f) | `first_frame_of_list_page_again` | instructions | 8,422,097 | 8,358,282 | -0.8 % |  |
| 2026-12-22T16:38:46Z | [c2ec857](https://github.com/nokola/storvald/commit/c2ec857a161b54c0fc688a27f0d31c2d300f599f) | `first_frame_of_list_page` | instructions | 17,225,466 | 17,163,259 | -0.4 % |  |
| 2026-12-22T16:38:46Z | [c2ec857](https://github.com/nokola/storvald/commit/c2ec857a161b54c0fc688a27f0d31c2d300f599f) | `first_frame_of_controls_page` | instructions | 4,154,599 | 4,140,171 | -0.3 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `leave_and_come_back` | instructions | 109,795 | 110,514 | +0.7 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `slide_frame` | instructions | 2,843 | 2,912 | +2.4 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `text_change` | instructions | 66,900 | 67,367 | +0.7 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `dock_drop` | instructions | 2,229,098 | 2,222,874 | -0.3 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `dock_bar_step` | instructions | 8,614,964 | 8,685,559 | +0.8 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `splitter_drag_step` | instructions | 7,754,311 | 7,823,585 | +0.9 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `scroll_step` | instructions | 3,352,537 | 3,421,616 | +2.1 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `still_frame` | instructions | 2,215 | 2,277 | +2.8 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `draw_list_of_list_page` | instructions | 2,697,572 | 2,766,600 | +2.6 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `first_frame_of_list_page_again` | instructions | 8,351,869 | 8,422,097 | +0.8 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `first_frame_of_list_page` | instructions | 17,156,063 | 17,225,466 | +0.4 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `first_frame_of_controls_page` | instructions | 4,137,902 | 4,154,599 | +0.4 % |  |
| 2026-12-22T16:14:13Z | [b85b15b](https://github.com/nokola/storvald/commit/b85b15be00c6b19032167f8e615acbcc5884f946) | `open_controls_page` | instructions | 183,652 | 184,026 | +0.2 % |  |
| 2026-12-22T16:01:55Z | [4d10a17](https://github.com/nokola/storvald/commit/4d10a172d9dbdf962c381c9fa562ef93f2661625) | `color_code` | instructions | 91,771,925 | 92,026,668 | +0.3 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `slide_frame` | instructions | 2,850 | 2,843 | -0.2 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `text_change` | instructions | 69,131 | 66,947 | -3.2 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `dock_bar_step` | instructions | 8,544,803 | 8,612,757 | +0.8 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `splitter_drag_step` | instructions | 7,690,219 | 7,752,154 | +0.8 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `slider_drag_step` | instructions | 63,684 | 61,508 | -3.4 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `scroll_step` | instructions | 3,359,339 | 3,351,448 | -0.2 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `mouse_move` | instructions | 119,524 | 117,254 | -1.9 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `draw_list_of_list_page` | instructions | 2,709,196 | 2,697,976 | -0.4 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `first_frame_of_list_page_again` | instructions | 8,293,679 | 8,351,712 | +0.7 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `first_frame_of_list_page` | instructions | 17,097,921 | 17,155,906 | +0.3 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `open_controls_page` | instructions | 182,919 | 183,639 | +0.4 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `leave_and_come_back` | instructions | 109,679 | 110,026 | +0.3 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `slide_frame` | instructions | 2,843 | 2,850 | +0.2 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `open_code_page` | instructions | 121,309,602 | 121,576,856 | +0.2 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `text_change` | instructions | 68,209 | 69,131 | +1.4 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `dock_drop` | instructions | 2,217,925 | 2,226,202 | +0.4 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `slider_drag_step` | instructions | 62,790 | 63,684 | +1.4 % |  |
