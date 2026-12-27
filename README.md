# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-27T03:29:22Z, commit [9a56f5b](https://github.com/nokola/storvald/commit/9a56f5b0f93f8afd22e6c3014d6cf4f861c9d17b), rustc 1.101.0, machine `github-ubuntu26`. 590 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,278,198 | +0.1 % | 3,322 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 812,005 | -0.2 % | 250 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 185,035 | -0.0 % | 69 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,134,948 | -0.3 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,802,528 | +0.1 % | 2,563 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,139,863 | -0.3 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,788,789 | +0.1 % | 2,557 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,347,318 | +0.0 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,707,146 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,383 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 117,189 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,361,819 | -0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 61,476 | -0.0 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,760,089 | +0.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,618,599 | +0.0 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 541,928 | -0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,230,836 | +0.4 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 67,051 | +0.0 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 125,305,942 | +0.2 % | 884 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 651,554 | -0.2 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 520,254 | -0.2 % | 52 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 198,012,630 | -0.2 % | 100 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 3,363,622,189 | -0.3 % | 3,581 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,231,900 | -0.3 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 91,590,878 | -0.9 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 3,059 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 113,619 | +0.1 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-27T03:29:22Z | [9a56f5b](https://github.com/nokola/storvald/commit/9a56f5b0f93f8afd22e6c3014d6cf4f861c9d17b) | `color_code` | instructions | 92,439,904 | 91,590,878 | -0.9 % |  |
| 2026-12-27T03:29:22Z | [9a56f5b](https://github.com/nokola/storvald/commit/9a56f5b0f93f8afd22e6c3014d6cf4f861c9d17b) | `field_letter_typed` | instructions | 7,256,407 | 7,231,900 | -0.3 % |  |
| 2026-12-27T03:29:22Z | [9a56f5b](https://github.com/nokola/storvald/commit/9a56f5b0f93f8afd22e6c3014d6cf4f861c9d17b) | `many_carets_down` | instructions | 3,373,531,057 | 3,363,622,189 | -0.3 % |  |
| 2026-12-27T03:29:22Z | [9a56f5b](https://github.com/nokola/storvald/commit/9a56f5b0f93f8afd22e6c3014d6cf4f861c9d17b) | `long_line_letter_typed` | instructions | 198,452,305 | 198,012,630 | -0.2 % |  |
| 2026-12-27T03:29:22Z | [9a56f5b](https://github.com/nokola/storvald/commit/9a56f5b0f93f8afd22e6c3014d6cf4f861c9d17b) | `letter_typed` | instructions | 652,903 | 651,554 | -0.2 % |  |
| 2026-12-27T03:29:22Z | [9a56f5b](https://github.com/nokola/storvald/commit/9a56f5b0f93f8afd22e6c3014d6cf4f861c9d17b) | `open_code_page` | instructions | 125,045,106 | 125,305,942 | +0.2 % |  |
| 2026-12-27T03:29:22Z | [9a56f5b](https://github.com/nokola/storvald/commit/9a56f5b0f93f8afd22e6c3014d6cf4f861c9d17b) | `dock_drop` | instructions | 2,222,389 | 2,230,836 | +0.4 % |  |
| 2026-12-27T03:29:22Z | [9a56f5b](https://github.com/nokola/storvald/commit/9a56f5b0f93f8afd22e6c3014d6cf4f861c9d17b) | `first_frame_of_list_page` | instructions | 17,186,222 | 17,139,863 | -0.3 % |  |
| 2026-12-27T03:29:22Z | [9a56f5b](https://github.com/nokola/storvald/commit/9a56f5b0f93f8afd22e6c3014d6cf4f861c9d17b) | `first_frame_of_controls_page` | instructions | 4,146,021 | 4,134,948 | -0.3 % |  |
| 2026-12-27T02:46:04Z | [0e38201](https://github.com/nokola/storvald/commit/0e3820101f83942392a906261d945dea7900b4f1) | `leave_and_come_back` | instructions | 113,182 | 113,546 | +0.3 % |  |
| 2026-12-27T02:46:04Z | [0e38201](https://github.com/nokola/storvald/commit/0e3820101f83942392a906261d945dea7900b4f1) | `slide_frame` | instructions | 3,043 | 3,059 | +0.5 % |  |
| 2026-12-27T02:46:04Z | [0e38201](https://github.com/nokola/storvald/commit/0e3820101f83942392a906261d945dea7900b4f1) | `color_code` | instructions | 92,201,447 | 92,439,904 | +0.3 % |  |
| 2026-12-27T02:46:04Z | [0e38201](https://github.com/nokola/storvald/commit/0e3820101f83942392a906261d945dea7900b4f1) | `open_code_page` | instructions | 125,619,550 | 125,045,106 | -0.5 % |  |
| 2026-12-27T01:52:36Z | [012cb8a](https://github.com/nokola/storvald/commit/012cb8a534eb49feab494efb80ca1cec6e160b28) | `color_code` | instructions | 91,923,115 | 92,201,447 | +0.3 % |  |
| 2026-12-27T01:52:36Z | [012cb8a](https://github.com/nokola/storvald/commit/012cb8a534eb49feab494efb80ca1cec6e160b28) | `dock_drop` | instructions | 2,230,944 | 2,222,479 | -0.4 % |  |
| 2026-12-27T01:52:36Z | [012cb8a](https://github.com/nokola/storvald/commit/012cb8a534eb49feab494efb80ca1cec6e160b28) | `start_program` | instructions | 798,062 | 813,244 | +1.9 % |  |
| 2026-12-27T01:38:07Z | [f6f9247](https://github.com/nokola/storvald/commit/f6f9247314c6bda4f4b07029f9412b426bfb0300) | `field_letter_typed` | instructions | 7,238,787 | 7,256,023 | +0.2 % |  |
| 2026-12-27T01:38:07Z | [f6f9247](https://github.com/nokola/storvald/commit/f6f9247314c6bda4f4b07029f9412b426bfb0300) | `many_carets_down` | instructions | 3,364,890,283 | 3,373,695,360 | +0.3 % |  |
| 2026-12-27T00:58:42Z | [81f8f60](https://github.com/nokola/storvald/commit/81f8f601c8049c77f65bf656fe4f9c6977839ca5) | `many_carets_down` | instructions | 3,356,108,480 | 3,364,890,283 | +0.3 % |  |
| 2026-12-27T00:58:42Z | [81f8f60](https://github.com/nokola/storvald/commit/81f8f601c8049c77f65bf656fe4f9c6977839ca5) | `open_code_page` | instructions | 125,277,079 | 125,611,513 | +0.3 % |  |
| 2026-12-27T00:58:42Z | [81f8f60](https://github.com/nokola/storvald/commit/81f8f601c8049c77f65bf656fe4f9c6977839ca5) | `dock_drop` | instructions | 2,222,509 | 2,230,944 | +0.4 % |  |
| 2026-12-27T00:40:09Z | [b79ef60](https://github.com/nokola/storvald/commit/b79ef6032ae6afdd5e1a58a1a926693827915ae5) | `color_code` | instructions | 92,096,358 | 91,814,938 | -0.3 % |  |
| 2026-12-27T00:40:09Z | [b79ef60](https://github.com/nokola/storvald/commit/b79ef6032ae6afdd5e1a58a1a926693827915ae5) | `dock_drag_step` | instructions | 546,889 | 542,071 | -0.9 % |  |
| 2026-12-27T00:26:43Z | [2768dae](https://github.com/nokola/storvald/commit/2768dae2bd41df632769dc3a7f571719285b4d06) | `leave_and_come_back` | instructions | 111,784 | 113,404 | +1.4 % |  |
| 2026-12-27T00:26:43Z | [2768dae](https://github.com/nokola/storvald/commit/2768dae2bd41df632769dc3a7f571719285b4d06) | `slide_frame` | instructions | 2,992 | 3,043 | +1.7 % |  |
| 2026-12-27T00:26:43Z | [2768dae](https://github.com/nokola/storvald/commit/2768dae2bd41df632769dc3a7f571719285b4d06) | `color_code` | instructions | 91,632,571 | 92,096,358 | +0.5 % |  |
| 2026-12-27T00:26:43Z | [2768dae](https://github.com/nokola/storvald/commit/2768dae2bd41df632769dc3a7f571719285b4d06) | `still_frame` | instructions | 2,369 | 2,383 | +0.6 % |  |
| 2026-12-27T00:26:43Z | [2768dae](https://github.com/nokola/storvald/commit/2768dae2bd41df632769dc3a7f571719285b4d06) | `first_frame_of_list_page_again` | instructions | 8,360,464 | 8,340,289 | -0.2 % |  |
| 2026-12-27T00:26:43Z | [2768dae](https://github.com/nokola/storvald/commit/2768dae2bd41df632769dc3a7f571719285b4d06) | `open_controls_page` | instructions | 184,383 | 185,084 | +0.4 % |  |
| 2026-12-26T18:43:04Z | [82e770a](https://github.com/nokola/storvald/commit/82e770a0b9b86c7c95dbbf9b4499436a14d99a36) | `slide_frame` | instructions | 2,999 | 2,992 | -0.2 % |  |
| 2026-12-26T18:43:04Z | [82e770a](https://github.com/nokola/storvald/commit/82e770a0b9b86c7c95dbbf9b4499436a14d99a36) | `compile_controls_page` | allocations | 3,323 | 3,322 | -0.0 % |  |
| 2026-12-25T07:37:32Z | [a251d7a](https://github.com/nokola/storvald/commit/a251d7addc9f30839bf041d301c88f371c106a75) | `slide_frame` | instructions | 2,992 | 2,999 | +0.2 % |  |
| 2026-12-25T07:37:32Z | [a251d7a](https://github.com/nokola/storvald/commit/a251d7addc9f30839bf041d301c88f371c106a75) | `dock_drag_step` | instructions | 541,905 | 546,832 | +0.9 % |  |
| 2026-12-25T04:04:17Z | [8171feb](https://github.com/nokola/storvald/commit/8171febe7ac387ec80cd8e43e01ab2583aa1ec61) | `leave_and_come_back` | instructions | 111,954 | 111,634 | -0.3 % |  |
| 2026-12-25T04:04:17Z | [8171feb](https://github.com/nokola/storvald/commit/8171febe7ac387ec80cd8e43e01ab2583aa1ec61) | `slide_frame` | instructions | 2,999 | 2,992 | -0.2 % |  |
| 2026-12-25T04:04:17Z | [8171feb](https://github.com/nokola/storvald/commit/8171febe7ac387ec80cd8e43e01ab2583aa1ec61) | `color_code` | instructions | 91,547,492 | 91,823,754 | +0.3 % |  |
| 2026-12-25T04:04:17Z | [8171feb](https://github.com/nokola/storvald/commit/8171febe7ac387ec80cd8e43e01ab2583aa1ec61) | `open_code_page` | instructions | 125,660,974 | 125,278,534 | -0.3 % |  |
| 2026-12-25T04:04:17Z | [8171feb](https://github.com/nokola/storvald/commit/8171febe7ac387ec80cd8e43e01ab2583aa1ec61) | `dock_drag_step` | instructions | 546,719 | 541,905 | -0.9 % |  |
| 2026-12-25T04:04:17Z | [8171feb](https://github.com/nokola/storvald/commit/8171febe7ac387ec80cd8e43e01ab2583aa1ec61) | `open_list_page_again` | instructions | 1,784,782 | 1,789,847 | +0.3 % |  |
| 2026-12-24T23:49:16Z | [a878742](https://github.com/nokola/storvald/commit/a87874245e95cd8b5277611f7a6df2f6cbaa2b4a) | `leave_and_come_back` | instructions | 111,721 | 111,954 | +0.2 % |  |
| 2026-12-24T23:49:16Z | [a878742](https://github.com/nokola/storvald/commit/a87874245e95cd8b5277611f7a6df2f6cbaa2b4a) | `slide_frame` | instructions | 2,992 | 2,999 | +0.2 % |  |
| 2026-12-24T23:49:16Z | [a878742](https://github.com/nokola/storvald/commit/a87874245e95cd8b5277611f7a6df2f6cbaa2b4a) | `dock_drop` | instructions | 2,230,740 | 2,225,140 | -0.3 % |  |
| 2026-12-24T20:31:12Z | [3e17989](https://github.com/nokola/storvald/commit/3e17989ae28568fb99c1faadc0f5b87b865c2438) | `open_code_page` | instructions | 125,243,217 | 125,707,263 | +0.4 % |  |
| 2026-12-24T20:31:12Z | [3e17989](https://github.com/nokola/storvald/commit/3e17989ae28568fb99c1faadc0f5b87b865c2438) | `dock_drag_step` | instructions | 541,905 | 546,719 | +0.9 % |  |
| 2026-12-24T19:28:08Z | [a27a73a](https://github.com/nokola/storvald/commit/a27a73a7c580d2c37f3dc4f3c9d5a936378c9927) | `color_code` | instructions | 92,035,975 | 91,745,490 | -0.3 % |  |
| 2026-12-24T19:28:08Z | [a27a73a](https://github.com/nokola/storvald/commit/a27a73a7c580d2c37f3dc4f3c9d5a936378c9927) | `dock_drop` | instructions | 2,222,564 | 2,227,851 | +0.2 % |  |
| 2026-12-24T19:28:08Z | [a27a73a](https://github.com/nokola/storvald/commit/a27a73a7c580d2c37f3dc4f3c9d5a936378c9927) | `dock_drag_step` | instructions | 546,623 | 541,905 | -0.9 % |  |
| 2026-12-24T18:32:49Z | [1a8738d](https://github.com/nokola/storvald/commit/1a8738d97393da6197929aaa37b275dcd60de25c) | `slide_frame` | instructions | 3,001 | 2,992 | -0.3 % |  |
| 2026-12-24T18:32:49Z | [1a8738d](https://github.com/nokola/storvald/commit/1a8738d97393da6197929aaa37b275dcd60de25c) | `color_code` | instructions | 91,752,065 | 92,035,975 | +0.3 % |  |
| 2026-12-24T16:12:41Z | [e3087cb](https://github.com/nokola/storvald/commit/e3087cb39f1d60f83dcfd9b3b90f1e3829a72ceb) | `leave_and_come_back` | instructions | 112,030 | 111,674 | -0.3 % |  |
| 2026-12-24T16:12:41Z | [e3087cb](https://github.com/nokola/storvald/commit/e3087cb39f1d60f83dcfd9b3b90f1e3829a72ceb) | `dock_drop` | instructions | 2,239,408 | 2,222,472 | -0.8 % |  |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `leave_and_come_back` | instructions | 110,378 | 112,030 | +1.5 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `slide_frame` | instructions | 2,862 | 3,001 | +4.9 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `color_code` | instructions | 92,177,811 | 91,856,187 | -0.3 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `long_line_letter_typed` | instructions | 201,049,567 | 197,881,167 | -1.6 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `letter_typed` | instructions | 652,204 | 650,642 | -0.2 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `open_code_page` | instructions | 128,722,998 | 125,238,548 | -2.7 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `dock_drop` | instructions | 2,252,673 | 2,239,408 | -0.6 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `dock_drag_step` | instructions | 539,971 | 546,835 | +1.3 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `slider_drag_step` | instructions | 61,715 | 61,480 | -0.4 % | rustc 1.100.1 to 1.101.0 |
