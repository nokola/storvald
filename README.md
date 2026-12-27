# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-27T05:42:56Z, commit [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3), rustc 1.101.0, machine `github-ubuntu26`. 593 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,222,275 | -1.9 % | 3,207 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 814,921 | +0.2 % | 249 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 140,261 | -24.3 % | 48 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,149,349 | +0.1 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,789,668 | -0.7 % | 2,545 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,190,280 | +0.0 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,779,817 | -0.6 % | 2,539 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,366,056 | +0.2 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,708,621 | +0.1 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,412 | +1.2 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 117,511 | +0.3 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,368,041 | +0.2 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 61,552 | +0.2 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,766,207 | +0.1 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,629,844 | +0.1 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 547,108 | +0.9 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,088,308 | -6.3 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 67,151 | +0.2 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 126,662,999 | +1.0 % | 884 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 652,668 | +0.0 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 521,049 | +0.0 % | 52 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 198,094,373 | +0.0 % | 100 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 3,373,580,927 | +0.0 % | 3,581 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,255,223 | -0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 91,982,343 | +0.2 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 2,935 | -4.3 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 110,302 | -2.9 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `leave_and_come_back` | instructions | 113,548 | 110,302 | -2.9 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `slide_frame` | instructions | 3,066 | 2,935 | -4.3 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `color_code` | instructions | 91,779,321 | 91,982,343 | +0.2 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `open_code_page` | instructions | 125,460,428 | 126,662,999 | +1.0 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `dock_drop` | instructions | 2,228,084 | 2,088,308 | -6.3 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `dock_drag_step` | instructions | 542,039 | 547,108 | +0.9 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `scroll_step` | instructions | 3,361,207 | 3,368,041 | +0.2 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `mouse_move` | instructions | 117,143 | 117,511 | +0.3 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `still_frame` | instructions | 2,383 | 2,412 | +1.2 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `first_frame_of_list_page_again` | instructions | 8,347,622 | 8,366,056 | +0.2 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `open_list_page_again` | instructions | 1,790,469 | 1,779,817 | -0.6 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `open_list_page_again` | allocations | 2,557 | 2,539 | -0.7 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `open_list_page` | instructions | 1,802,005 | 1,789,668 | -0.7 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `open_list_page` | allocations | 2,563 | 2,545 | -0.7 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `open_controls_page` | instructions | 185,166 | 140,261 | -24.3 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `open_controls_page` | allocations | 69 | 48 | -30.4 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `start_program` | allocations | 250 | 249 | -0.4 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `compile_controls_page` | instructions | 3,284,065 | 3,222,275 | -1.9 % |  |
| 2026-12-27T05:42:56Z | [525c69a](https://github.com/nokola/storvald/commit/525c69aa8e5880a4858aa7bd8b140d7c5e3040a3) | `compile_controls_page` | allocations | 3,322 | 3,207 | -3.5 % |  |
| 2026-12-27T04:15:54Z | [f5a862f](https://github.com/nokola/storvald/commit/f5a862f3fbd9323186eaf74c17056e580070d4d7) | `dock_drop` | instructions | 2,222,586 | 2,228,084 | +0.2 % |  |
| 2026-12-27T04:15:54Z | [f5a862f](https://github.com/nokola/storvald/commit/f5a862f3fbd9323186eaf74c17056e580070d4d7) | `dock_drag_step` | instructions | 546,744 | 542,039 | -0.9 % |  |
| 2026-12-27T03:40:27Z | [e19992e](https://github.com/nokola/storvald/commit/e19992eedf8575e8cfb2f7bc3190fd2df2c83711) | `slide_frame` | instructions | 3,059 | 3,066 | +0.2 % |  |
| 2026-12-27T03:40:27Z | [e19992e](https://github.com/nokola/storvald/commit/e19992eedf8575e8cfb2f7bc3190fd2df2c83711) | `field_letter_typed` | instructions | 7,231,900 | 7,255,184 | +0.3 % |  |
| 2026-12-27T03:40:27Z | [e19992e](https://github.com/nokola/storvald/commit/e19992eedf8575e8cfb2f7bc3190fd2df2c83711) | `many_carets_down` | instructions | 3,363,622,189 | 3,373,502,221 | +0.3 % |  |
| 2026-12-27T03:40:27Z | [e19992e](https://github.com/nokola/storvald/commit/e19992eedf8575e8cfb2f7bc3190fd2df2c83711) | `line_typed` | instructions | 520,254 | 521,301 | +0.2 % |  |
| 2026-12-27T03:40:27Z | [e19992e](https://github.com/nokola/storvald/commit/e19992eedf8575e8cfb2f7bc3190fd2df2c83711) | `letter_typed` | instructions | 651,554 | 652,953 | +0.2 % |  |
| 2026-12-27T03:40:27Z | [e19992e](https://github.com/nokola/storvald/commit/e19992eedf8575e8cfb2f7bc3190fd2df2c83711) | `dock_drop` | instructions | 2,230,836 | 2,222,586 | -0.4 % |  |
| 2026-12-27T03:40:27Z | [e19992e](https://github.com/nokola/storvald/commit/e19992eedf8575e8cfb2f7bc3190fd2df2c83711) | `dock_drag_step` | instructions | 541,928 | 546,744 | +0.9 % |  |
| 2026-12-27T03:40:27Z | [e19992e](https://github.com/nokola/storvald/commit/e19992eedf8575e8cfb2f7bc3190fd2df2c83711) | `first_frame_of_list_page` | instructions | 17,139,863 | 17,186,115 | +0.3 % |  |
| 2026-12-27T03:40:27Z | [e19992e](https://github.com/nokola/storvald/commit/e19992eedf8575e8cfb2f7bc3190fd2df2c83711) | `first_frame_of_controls_page` | instructions | 4,134,948 | 4,145,164 | +0.2 % |  |
| 2026-12-27T03:40:27Z | [e19992e](https://github.com/nokola/storvald/commit/e19992eedf8575e8cfb2f7bc3190fd2df2c83711) | `start_program` | instructions | 812,005 | 813,670 | +0.2 % |  |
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
