# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-20T10:53:05Z, commit [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737), rustc 1.100.1, machine `github-ubuntu26`. 368 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,253,750 | -0.0 % | 3,323 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 787,106 | -0.0 % | 248 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 180,253 | +0.0 % | 69 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,116,887 | -0.0 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,804,059 | +0.0 % | 2,563 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,064,052 | +0.0 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,792,889 | +0.0 % | 2,557 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,276,320 | +0.0 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,702,191 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,218 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 117,380 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,350,411 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 62,522 | +0.0 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,644,587 | +0.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,498,268 | +0.0 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 539,301 | +0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,225,042 | +0.0 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 67,943 | +0.0 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 121,520,011 | -0.0 % | 842 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 822,690 | -0.0 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 1,462,607 | +0.0 % | 50 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 196,055,300 | +0.0 % | 109 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 2,837,334,651 | +0.0 % | 3,020 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,228,735 | +0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 91,947,801 | +0.0 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 2,849 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 109,358 | +0.0 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `leave_and_come_back` | instructions | 108,806 | 109,358 | +0.5 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `color_code` | instructions | 92,374,198 | 91,947,801 | -0.5 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `text_change` | instructions | 67,487 | 67,943 | +0.7 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `dock_drop` | instructions | 2,205,373 | 2,225,042 | +0.9 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `dock_drag_step` | instructions | 535,409 | 539,301 | +0.7 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `dock_bar_step` | instructions | 8,431,442 | 8,498,256 | +0.8 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `splitter_drag_step` | instructions | 7,582,051 | 7,644,587 | +0.8 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `slider_drag_step` | instructions | 62,152 | 62,522 | +0.6 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `scroll_step` | instructions | 3,319,153 | 3,350,411 | +0.9 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `mouse_move` | instructions | 116,477 | 117,380 | +0.8 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `draw_list_of_list_page` | instructions | 2,674,376 | 2,702,191 | +1.0 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `first_frame_of_list_page_again` | instructions | 8,148,310 | 8,276,320 | +1.6 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `first_frame_of_list_page` | instructions | 16,950,111 | 17,064,052 | +0.7 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `first_frame_of_controls_page` | instructions | 4,090,349 | 4,117,343 | +0.7 % |  |
| 2026-12-20T10:25:25Z | [a74fb9a](https://github.com/nokola/storvald/commit/a74fb9abffbeed308b06b86cedc0bf0e514a3737) | `open_controls_page` | instructions | 179,808 | 180,253 | +0.2 % |  |
| 2026-12-20T08:48:29Z | [c6b3b37](https://github.com/nokola/storvald/commit/c6b3b372600bd99e6818016fb4ae9753a40bd0a1) | `leave_and_come_back` | instructions | 108,071 | 108,806 | +0.7 % |  |
| 2026-12-20T08:48:29Z | [c6b3b37](https://github.com/nokola/storvald/commit/c6b3b372600bd99e6818016fb4ae9753a40bd0a1) | `slide_frame` | instructions | 2,789 | 2,849 | +2.2 % |  |
| 2026-12-20T08:48:29Z | [c6b3b37](https://github.com/nokola/storvald/commit/c6b3b372600bd99e6818016fb4ae9753a40bd0a1) | `dock_drop` | instructions | 2,210,942 | 2,205,373 | -0.3 % |  |
| 2026-12-20T08:48:29Z | [c6b3b37](https://github.com/nokola/storvald/commit/c6b3b372600bd99e6818016fb4ae9753a40bd0a1) | `still_frame` | instructions | 2,158 | 2,218 | +2.8 % |  |
| 2026-12-20T07:45:26Z | [8db3e1d](https://github.com/nokola/storvald/commit/8db3e1d57d0d287aaeed373e8c27e71acf8f33a3) | `leave_and_come_back` | instructions | 108,700 | 108,071 | -0.6 % |  |
| 2026-12-20T07:45:26Z | [8db3e1d](https://github.com/nokola/storvald/commit/8db3e1d57d0d287aaeed373e8c27e71acf8f33a3) | `slide_frame` | instructions | 2,796 | 2,789 | -0.3 % |  |
| 2026-12-20T07:45:26Z | [8db3e1d](https://github.com/nokola/storvald/commit/8db3e1d57d0d287aaeed373e8c27e71acf8f33a3) | `color_code` | instructions | 91,797,312 | 92,255,542 | +0.5 % |  |
| 2026-12-20T07:45:26Z | [8db3e1d](https://github.com/nokola/storvald/commit/8db3e1d57d0d287aaeed373e8c27e71acf8f33a3) | `field_letter_typed` | instructions | 7,181,694 | 7,228,409 | +0.7 % |  |
| 2026-12-20T07:45:26Z | [8db3e1d](https://github.com/nokola/storvald/commit/8db3e1d57d0d287aaeed373e8c27e71acf8f33a3) | `many_carets_down` | instructions | 2,816,665,247 | 2,837,334,459 | +0.7 % |  |
| 2026-12-20T07:45:26Z | [8db3e1d](https://github.com/nokola/storvald/commit/8db3e1d57d0d287aaeed373e8c27e71acf8f33a3) | `letter_typed` | instructions | 819,717 | 822,188 | +0.3 % |  |
| 2026-12-20T07:45:26Z | [8db3e1d](https://github.com/nokola/storvald/commit/8db3e1d57d0d287aaeed373e8c27e71acf8f33a3) | `dock_drop` | instructions | 2,221,057 | 2,210,942 | -0.5 % |  |
| 2026-12-20T07:45:26Z | [8db3e1d](https://github.com/nokola/storvald/commit/8db3e1d57d0d287aaeed373e8c27e71acf8f33a3) | `dock_bar_step` | instructions | 8,497,909 | 8,431,336 | -0.8 % |  |
| 2026-12-20T07:45:26Z | [8db3e1d](https://github.com/nokola/storvald/commit/8db3e1d57d0d287aaeed373e8c27e71acf8f33a3) | `splitter_drag_step` | instructions | 7,634,842 | 7,581,951 | -0.7 % |  |
| 2026-12-20T07:45:26Z | [8db3e1d](https://github.com/nokola/storvald/commit/8db3e1d57d0d287aaeed373e8c27e71acf8f33a3) | `first_frame_of_list_page_again` | instructions | 8,184,845 | 8,148,280 | -0.4 % |  |
| 2026-12-20T07:45:26Z | [8db3e1d](https://github.com/nokola/storvald/commit/8db3e1d57d0d287aaeed373e8c27e71acf8f33a3) | `start_program` | instructions | 784,053 | 785,725 | +0.2 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `leave_and_come_back` | instructions | 109,438 | 108,700 | -0.7 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `slide_frame` | instructions | 2,849 | 2,796 | -1.9 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `field_letter_typed` | instructions | 7,228,627 | 7,181,698 | -0.6 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `many_carets_down` | instructions | 2,837,170,127 | 2,816,665,247 | -0.7 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `long_line_letter_typed` | instructions | 196,437,920 | 195,830,198 | -0.3 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `letter_typed` | instructions | 821,916 | 819,729 | -0.3 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `dock_drop` | instructions | 2,202,524 | 2,221,057 | +0.8 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `dock_bar_step` | instructions | 8,431,449 | 8,497,897 | +0.8 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `splitter_drag_step` | instructions | 7,582,085 | 7,634,842 | +0.7 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `still_frame` | instructions | 2,218 | 2,158 | -2.7 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `first_frame_of_list_page_again` | instructions | 8,147,341 | 8,184,845 | +0.5 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `start_program` | instructions | 785,661 | 784,061 | -0.2 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `compile_controls_page` | instructions | 3,239,894 | 3,253,460 | +0.4 % |  |
| 2026-12-20T06:56:16Z | [53b5be5](https://github.com/nokola/storvald/commit/53b5be5c58b3685021dc4eb7c86657c2abc3c5dc) | `compile_controls_page` | allocations | 3,322 | 3,323 | +0.0 % |  |
| 2026-12-20T05:49:03Z | [221b52a](https://github.com/nokola/storvald/commit/221b52aa585cd51c1d29c579274c34c1f1a39673) | `slide_frame` | instructions | 2,863 | 2,849 | -0.5 % |  |
| 2026-12-20T05:49:03Z | [221b52a](https://github.com/nokola/storvald/commit/221b52aa585cd51c1d29c579274c34c1f1a39673) | `open_code_page` | instructions | 121,993,013 | 121,654,055 | -0.3 % |  |
| 2026-12-20T05:49:03Z | [221b52a](https://github.com/nokola/storvald/commit/221b52aa585cd51c1d29c579274c34c1f1a39673) | `dock_drop` | instructions | 2,216,685 | 2,202,524 | -0.6 % |  |
| 2026-12-20T05:15:53Z | [a704017](https://github.com/nokola/storvald/commit/a704017cb2c060ed5dee4b112899b64792ddc593) | `leave_and_come_back` | instructions | 109,044 | 109,543 | +0.5 % |  |
| 2026-12-20T05:15:53Z | [a704017](https://github.com/nokola/storvald/commit/a704017cb2c060ed5dee4b112899b64792ddc593) | `slide_frame` | instructions | 2,856 | 2,863 | +0.2 % |  |
| 2026-12-20T05:15:53Z | [a704017](https://github.com/nokola/storvald/commit/a704017cb2c060ed5dee4b112899b64792ddc593) | `dock_drop` | instructions | 2,210,994 | 2,216,685 | +0.3 % |  |
| 2026-12-20T03:09:11Z | [3d1ed50](https://github.com/nokola/storvald/commit/3d1ed50ff66ea14bb51d1bcf8f9dd1e012251311) | `slide_frame` | instructions | 2,849 | 2,856 | +0.2 % |  |
| 2026-12-20T03:09:11Z | [3d1ed50](https://github.com/nokola/storvald/commit/3d1ed50ff66ea14bb51d1bcf8f9dd1e012251311) | `dock_drop` | instructions | 2,202,487 | 2,210,994 | +0.4 % |  |
| 2026-12-19T22:38:28Z | [5d47c1c](https://github.com/nokola/storvald/commit/5d47c1c07f89a32eec8a5d7085274188babc465e) | `compile_controls_page` | instructions | 3,246,160 | 3,233,978 | -0.4 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `slide_frame` | instructions | 2,839 | 2,849 | +0.4 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `still_frame` | instructions | 2,208 | 2,218 | +0.5 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `first_frame_of_list_page_again` | instructions | 8,187,690 | 8,148,893 | -0.5 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `open_list_page_again` | instructions | 1,782,420 | 1,789,922 | +0.4 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `open_list_page` | instructions | 1,793,579 | 1,800,202 | +0.4 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `open_controls_page` | instructions | 178,540 | 179,694 | +0.6 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `compile_controls_page` | instructions | 3,148,716 | 3,246,186 | +3.1 % |  |
