# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-16T04:40:47Z, commit [376867a](https://github.com/nokola/storvald/commit/376867a24e3102a05cf738efa5df7d387614e12f), rustc 1.100.1, machine `github-ubuntu26`. 277 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,161,023 | +0.2 % | 3,290 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 743,743 | -0.0 % | 248 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 174,992 | -0.0 % | 69 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,315,979 | -0.0 % | 386 | 115 | 253 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,790,001 | +0.1 % | 2,563 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 16,911,107 | -0.0 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,782,271 | +0.1 % | 2,557 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,104,477 | -0.0 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,675,938 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,071 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 116,048 | -0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,320,216 | -0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 61,811 | +0.0 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,577,685 | -0.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,439,531 | -0.0 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 534,769 | +0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,202,807 | +0.1 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 67,190 | -0.0 % | 3 | 0 | 2 |
| `slide_frame` | frame while the controls page slides in | 2,707 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 106,469 | -0.1 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-16T03:23:53Z | [682de70](https://github.com/nokola/storvald/commit/682de7067e1bf00f2827e3d846ff1c4296a7e7d6) | `leave_and_come_back` | instructions | 105,883 | 106,600 | +0.7 % |  |
| 2026-12-16T03:23:53Z | [682de70](https://github.com/nokola/storvald/commit/682de7067e1bf00f2827e3d846ff1c4296a7e7d6) | `slide_frame` | instructions | 2,659 | 2,707 | +1.8 % |  |
| 2026-12-16T03:23:53Z | [682de70](https://github.com/nokola/storvald/commit/682de7067e1bf00f2827e3d846ff1c4296a7e7d6) | `still_frame` | instructions | 2,023 | 2,071 | +2.4 % |  |
| 2026-12-16T02:53:41Z | [7e221b0](https://github.com/nokola/storvald/commit/7e221b07d9bcc0a1331822cfa0ebcc8b5f2e968c) | `leave_and_come_back` | instructions | 107,474 | 105,883 | -1.5 % |  |
| 2026-12-16T02:53:41Z | [7e221b0](https://github.com/nokola/storvald/commit/7e221b07d9bcc0a1331822cfa0ebcc8b5f2e968c) | `slide_frame` | instructions | 2,780 | 2,659 | -4.4 % |  |
| 2026-12-16T02:53:41Z | [7e221b0](https://github.com/nokola/storvald/commit/7e221b07d9bcc0a1331822cfa0ebcc8b5f2e968c) | `splitter_drag_step` | instructions | 7,498,629 | 7,577,750 | +1.1 % |  |
| 2026-12-16T02:53:41Z | [7e221b0](https://github.com/nokola/storvald/commit/7e221b07d9bcc0a1331822cfa0ebcc8b5f2e968c) | `still_frame` | instructions | 2,137 | 2,023 | -5.3 % |  |
| 2026-12-16T02:53:41Z | [7e221b0](https://github.com/nokola/storvald/commit/7e221b07d9bcc0a1331822cfa0ebcc8b5f2e968c) | `first_frame_of_list_page_again` | instructions | 8,079,056 | 8,102,611 | +0.3 % |  |
| 2026-12-16T02:53:41Z | [7e221b0](https://github.com/nokola/storvald/commit/7e221b07d9bcc0a1331822cfa0ebcc8b5f2e968c) | `first_frame_of_list_page` | instructions | 16,874,463 | 16,910,077 | +0.2 % |  |
| 2026-12-16T02:53:41Z | [7e221b0](https://github.com/nokola/storvald/commit/7e221b07d9bcc0a1331822cfa0ebcc8b5f2e968c) | `open_list_page` | instructions | 1,787,671 | 1,791,297 | +0.2 % |  |
| 2026-12-16T02:53:41Z | [7e221b0](https://github.com/nokola/storvald/commit/7e221b07d9bcc0a1331822cfa0ebcc8b5f2e968c) | `first_frame_of_controls_page` | instructions | 4,303,445 | 4,316,977 | +0.3 % |  |
| 2026-12-16T02:53:41Z | [7e221b0](https://github.com/nokola/storvald/commit/7e221b07d9bcc0a1331822cfa0ebcc8b5f2e968c) | `open_controls_page` | instructions | 172,837 | 174,972 | +1.2 % |  |
| 2026-12-16T02:53:41Z | [7e221b0](https://github.com/nokola/storvald/commit/7e221b07d9bcc0a1331822cfa0ebcc8b5f2e968c) | `start_program` | instructions | 742,013 | 743,524 | +0.2 % |  |
| 2026-12-16T02:53:41Z | [7e221b0](https://github.com/nokola/storvald/commit/7e221b07d9bcc0a1331822cfa0ebcc8b5f2e968c) | `compile_controls_page` | instructions | 3,149,298 | 3,157,010 | +0.2 % |  |
| 2026-12-16T01:55:55Z | [09b7bbb](https://github.com/nokola/storvald/commit/09b7bbb9438105c9712544b7c6adb61e9539e214) | `leave_and_come_back` | instructions | 105,598 | 107,474 | +1.8 % |  |
| 2026-12-16T01:55:55Z | [09b7bbb](https://github.com/nokola/storvald/commit/09b7bbb9438105c9712544b7c6adb61e9539e214) | `slide_frame` | instructions | 2,652 | 2,780 | +4.8 % |  |
| 2026-12-16T01:55:55Z | [09b7bbb](https://github.com/nokola/storvald/commit/09b7bbb9438105c9712544b7c6adb61e9539e214) | `text_change` | instructions | 67,071 | 67,218 | +0.2 % |  |
| 2026-12-16T01:55:55Z | [09b7bbb](https://github.com/nokola/storvald/commit/09b7bbb9438105c9712544b7c6adb61e9539e214) | `slider_drag_step` | instructions | 61,573 | 61,791 | +0.4 % |  |
| 2026-12-16T01:55:55Z | [09b7bbb](https://github.com/nokola/storvald/commit/09b7bbb9438105c9712544b7c6adb61e9539e214) | `mouse_move` | instructions | 115,842 | 116,086 | +0.2 % |  |
| 2026-12-16T01:55:55Z | [09b7bbb](https://github.com/nokola/storvald/commit/09b7bbb9438105c9712544b7c6adb61e9539e214) | `still_frame` | instructions | 1,999 | 2,137 | +6.9 % |  |
| 2026-12-16T01:55:55Z | [09b7bbb](https://github.com/nokola/storvald/commit/09b7bbb9438105c9712544b7c6adb61e9539e214) | `open_controls_page` | instructions | 171,534 | 172,837 | +0.8 % |  |
| 2026-12-16T01:55:55Z | [09b7bbb](https://github.com/nokola/storvald/commit/09b7bbb9438105c9712544b7c6adb61e9539e214) | `compile_controls_page` | instructions | 3,059,234 | 3,149,298 | +2.9 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `leave_and_come_back` | instructions | 104,151 | 105,598 | +1.4 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `slide_frame` | instructions | 2,559 | 2,652 | +3.6 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `scroll_step` | instructions | 3,330,032 | 3,320,086 | -0.3 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `mouse_move` | instructions | 112,582 | 115,842 | +2.9 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `still_frame` | instructions | 1,901 | 1,999 | +5.2 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `draw_list_of_list_page` | instructions | 2,690,579 | 2,675,938 | -0.5 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `first_frame_of_list_page_again` | instructions | 8,724,625 | 8,072,128 | -7.5 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `first_frame_of_list_page_again` | nodes_measured | 910 | 710 | -22.0 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `open_list_page_again` | instructions | 1,773,390 | 1,778,833 | +0.3 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `first_frame_of_list_page` | instructions | 17,520,342 | 16,864,374 | -3.7 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `first_frame_of_list_page` | nodes_measured | 910 | 710 | -22.0 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `open_list_page` | instructions | 1,781,630 | 1,786,093 | +0.3 % |  |
| 2026-12-16T01:13:53Z | [8adbd0f](https://github.com/nokola/storvald/commit/8adbd0f0fd1a9ca7022227d0e4d33ad3f36b6050) | `open_controls_page` | instructions | 166,664 | 171,534 | +2.9 % |  |
| 2026-12-16T00:23:27Z | [647c6d9](https://github.com/nokola/storvald/commit/647c6d9adb0017e9cab2e126a44a0a8a123ab15d) | `leave_and_come_back` | instructions | 103,933 | 104,151 | +0.2 % |  |
| 2026-12-15T23:14:14Z | [a54bfe2](https://github.com/nokola/storvald/commit/a54bfe2db77d12579c6ca65a7b8da0614114d545) | `still_frame` | instructions | 1,894 | 1,901 | +0.4 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `leave_and_come_back` | instructions | 100,338 | 104,121 | +3.8 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `slide_frame` | instructions | 2,310 | 2,556 | +10.6 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `text_change` | instructions | 66,748 | 67,186 | +0.7 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `slider_drag_step` | instructions | 61,099 | 61,678 | +0.9 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `mouse_move` | instructions | 112,124 | 112,572 | +0.4 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `still_frame` | instructions | 1,655 | 1,894 | +14.4 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `open_list_page_again` | instructions | 1,744,649 | 1,771,740 | +1.6 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `open_list_page_again` | allocations | 2,556 | 2,557 | +0.0 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `open_list_page` | instructions | 1,735,455 | 1,779,111 | +2.5 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `open_list_page` | allocations | 2,561 | 2,563 | +0.1 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `open_controls_page` | instructions | 134,896 | 166,671 | +23.6 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `open_controls_page` | allocations | 68 | 69 | +1.5 % |  |
| 2026-12-15T21:39:29Z | [fca352b](https://github.com/nokola/storvald/commit/fca352b8650b05f69fbd006b671d22a869c101c8) | `start_program` | instructions | 717,081 | 740,503 | +3.3 % |  |
| 2026-12-15T18:31:29Z | [ecfa994](https://github.com/nokola/storvald/commit/ecfa9942b1daa32e0fc741ecedf1489b915879ab) | `leave_and_come_back` | instructions | 100,561 | 100,338 | -0.2 % |  |
| 2026-12-15T18:31:29Z | [ecfa994](https://github.com/nokola/storvald/commit/ecfa9942b1daa32e0fc741ecedf1489b915879ab) | `still_frame` | instructions | 1,659 | 1,655 | -0.2 % |  |
| 2026-12-15T18:31:29Z | [ecfa994](https://github.com/nokola/storvald/commit/ecfa9942b1daa32e0fc741ecedf1489b915879ab) | `open_controls_page` | instructions | 133,217 | 134,896 | +1.3 % |  |
| 2026-12-15T11:23:22Z | [37a3837](https://github.com/nokola/storvald/commit/37a38370785beafa9a4b657933f472e6d968f8a5) | `leave_and_come_back` | instructions | 100,113 | 100,561 | +0.4 % |  |
| 2026-12-15T11:23:22Z | [37a3837](https://github.com/nokola/storvald/commit/37a38370785beafa9a4b657933f472e6d968f8a5) | `slide_frame` | instructions | 2,299 | 2,307 | +0.3 % |  |
| 2026-12-15T11:23:22Z | [37a3837](https://github.com/nokola/storvald/commit/37a38370785beafa9a4b657933f472e6d968f8a5) | `still_frame` | instructions | 1,651 | 1,659 | +0.5 % |  |
| 2026-12-15T11:23:22Z | [37a3837](https://github.com/nokola/storvald/commit/37a38370785beafa9a4b657933f472e6d968f8a5) | `first_frame_of_list_page_again` | instructions | 8,684,114 | 8,716,576 | +0.4 % |  |
| 2026-12-15T11:23:22Z | [37a3837](https://github.com/nokola/storvald/commit/37a38370785beafa9a4b657933f472e6d968f8a5) | `first_frame_of_list_page` | instructions | 17,469,580 | 17,512,821 | +0.2 % |  |
| 2026-12-15T11:23:22Z | [37a3837](https://github.com/nokola/storvald/commit/37a38370785beafa9a4b657933f472e6d968f8a5) | `open_controls_page` | instructions | 132,890 | 133,217 | +0.2 % |  |
| 2026-12-15T10:30:47Z | [ccb4a93](https://github.com/nokola/storvald/commit/ccb4a93e3ca2dee9818646ed52a196b9e30c2dee) | `leave_and_come_back` | instructions | 100,543 | 100,113 | -0.4 % |  |
