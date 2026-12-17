# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-17T00:08:12Z, commit [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4), rustc 1.100.1, machine `github-ubuntu26`. 289 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,158,812 | -0.0 % | 3,290 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 748,524 | -0.1 % | 248 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 176,900 | -0.0 % | 69 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,082,898 | -5.7 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,790,452 | +0.0 % | 2,563 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 16,929,325 | -0.3 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,781,518 | +0.0 % | 2,557 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,117,787 | -0.7 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,679,082 | -2.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,124 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 116,276 | +0.1 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,323,469 | -1.6 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 61,902 | +0.0 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,545,181 | -0.6 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,393,325 | -0.6 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 534,879 | +0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,201,366 | -0.3 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 67,289 | -0.4 % | 3 | 0 | 2 |
| `slide_frame` | frame while the controls page slides in | 2,757 | -0.3 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 107,525 | -0.2 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `leave_and_come_back` | instructions | 107,758 | 107,525 | -0.2 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `slide_frame` | instructions | 2,764 | 2,757 | -0.3 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `text_change` | instructions | 67,539 | 67,289 | -0.4 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `dock_drop` | instructions | 2,208,554 | 2,201,366 | -0.3 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `dock_bar_step` | instructions | 8,441,011 | 8,393,325 | -0.6 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `splitter_drag_step` | instructions | 7,591,906 | 7,545,181 | -0.6 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `scroll_step` | instructions | 3,379,003 | 3,323,469 | -1.6 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `draw_list_of_list_page` | instructions | 2,734,615 | 2,679,082 | -2.0 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `first_frame_of_list_page_again` | instructions | 8,173,327 | 8,117,787 | -0.7 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `first_frame_of_list_page` | instructions | 16,984,865 | 16,929,325 | -0.3 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `first_frame_of_controls_page` | instructions | 4,328,052 | 4,082,898 | -5.7 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `first_frame_of_controls_page` | nodes_measured | 253 | 192 | -24.1 % |  |
| 2026-12-16T23:23:40Z | [80e85b0](https://github.com/nokola/storvald/commit/80e85b0c6e6658fc3388f32aa678c4fad23d67ab) | `leave_and_come_back` | instructions | 107,525 | 107,758 | +0.2 % |  |
| 2026-12-16T23:23:40Z | [80e85b0](https://github.com/nokola/storvald/commit/80e85b0c6e6658fc3388f32aa678c4fad23d67ab) | `text_change` | instructions | 67,256 | 67,539 | +0.4 % |  |
| 2026-12-16T23:23:40Z | [80e85b0](https://github.com/nokola/storvald/commit/80e85b0c6e6658fc3388f32aa678c4fad23d67ab) | `dock_drop` | instructions | 2,199,041 | 2,208,554 | +0.4 % |  |
| 2026-12-16T23:23:40Z | [80e85b0](https://github.com/nokola/storvald/commit/80e85b0c6e6658fc3388f32aa678c4fad23d67ab) | `dock_bar_step` | instructions | 8,392,517 | 8,441,023 | +0.6 % |  |
| 2026-12-16T23:23:40Z | [80e85b0](https://github.com/nokola/storvald/commit/80e85b0c6e6658fc3388f32aa678c4fad23d67ab) | `splitter_drag_step` | instructions | 7,542,326 | 7,591,906 | +0.7 % |  |
| 2026-12-16T23:23:40Z | [80e85b0](https://github.com/nokola/storvald/commit/80e85b0c6e6658fc3388f32aa678c4fad23d67ab) | `scroll_step` | instructions | 3,320,326 | 3,379,003 | +1.8 % |  |
| 2026-12-16T23:23:40Z | [80e85b0](https://github.com/nokola/storvald/commit/80e85b0c6e6658fc3388f32aa678c4fad23d67ab) | `draw_list_of_list_page` | instructions | 2,675,938 | 2,734,615 | +2.2 % |  |
| 2026-12-16T23:23:40Z | [80e85b0](https://github.com/nokola/storvald/commit/80e85b0c6e6658fc3388f32aa678c4fad23d67ab) | `first_frame_of_list_page_again` | instructions | 8,123,789 | 8,173,327 | +0.6 % |  |
| 2026-12-16T23:23:40Z | [80e85b0](https://github.com/nokola/storvald/commit/80e85b0c6e6658fc3388f32aa678c4fad23d67ab) | `first_frame_of_list_page` | instructions | 16,935,327 | 16,983,281 | +0.3 % |  |
| 2026-12-16T23:23:40Z | [80e85b0](https://github.com/nokola/storvald/commit/80e85b0c6e6658fc3388f32aa678c4fad23d67ab) | `first_frame_of_controls_page` | instructions | 4,319,407 | 4,328,524 | +0.2 % |  |
| 2026-12-16T21:51:24Z | [8ade9d3](https://github.com/nokola/storvald/commit/8ade9d33791a713b8db5b8eec49abd95c8b81036) | `slide_frame` | instructions | 2,757 | 2,764 | +0.3 % |  |
| 2026-12-16T21:51:24Z | [8ade9d3](https://github.com/nokola/storvald/commit/8ade9d33791a713b8db5b8eec49abd95c8b81036) | `dock_drop` | instructions | 2,204,227 | 2,199,041 | -0.2 % |  |
| 2026-12-16T21:51:24Z | [8ade9d3](https://github.com/nokola/storvald/commit/8ade9d33791a713b8db5b8eec49abd95c8b81036) | `dock_bar_step` | instructions | 8,372,976 | 8,392,517 | +0.2 % |  |
| 2026-12-16T21:51:24Z | [8ade9d3](https://github.com/nokola/storvald/commit/8ade9d33791a713b8db5b8eec49abd95c8b81036) | `splitter_drag_step` | instructions | 7,524,963 | 7,542,326 | +0.2 % |  |
| 2026-12-16T21:51:24Z | [8ade9d3](https://github.com/nokola/storvald/commit/8ade9d33791a713b8db5b8eec49abd95c8b81036) | `first_frame_of_list_page_again` | instructions | 8,107,036 | 8,123,789 | +0.2 % |  |
| 2026-12-16T21:01:33Z | [dd9d2e0](https://github.com/nokola/storvald/commit/dd9d2e01cbfdd66ae617d124f03c2babfbe49586) | `leave_and_come_back` | instructions | 109,216 | 107,630 | -1.5 % |  |
| 2026-12-16T21:01:33Z | [dd9d2e0](https://github.com/nokola/storvald/commit/dd9d2e01cbfdd66ae617d124f03c2babfbe49586) | `slide_frame` | instructions | 2,860 | 2,757 | -3.6 % |  |
| 2026-12-16T21:01:33Z | [dd9d2e0](https://github.com/nokola/storvald/commit/dd9d2e01cbfdd66ae617d124f03c2babfbe49586) | `still_frame` | instructions | 2,227 | 2,124 | -4.6 % |  |
| 2026-12-16T21:01:33Z | [dd9d2e0](https://github.com/nokola/storvald/commit/dd9d2e01cbfdd66ae617d124f03c2babfbe49586) | `open_controls_page` | instructions | 177,578 | 176,940 | -0.4 % |  |
| 2026-12-16T20:16:52Z | [7f6bec0](https://github.com/nokola/storvald/commit/7f6bec091b5a8a79917177f0234fc98fc4c6a4b9) | `leave_and_come_back` | instructions | 108,488 | 109,216 | +0.7 % |  |
| 2026-12-16T20:16:52Z | [7f6bec0](https://github.com/nokola/storvald/commit/7f6bec091b5a8a79917177f0234fc98fc4c6a4b9) | `dock_drop` | instructions | 2,201,514 | 2,207,178 | +0.3 % |  |
| 2026-12-16T20:16:52Z | [7f6bec0](https://github.com/nokola/storvald/commit/7f6bec091b5a8a79917177f0234fc98fc4c6a4b9) | `open_list_page` | instructions | 1,787,435 | 1,791,130 | +0.2 % |  |
| 2026-12-16T20:16:52Z | [7f6bec0](https://github.com/nokola/storvald/commit/7f6bec091b5a8a79917177f0234fc98fc4c6a4b9) | `open_controls_page` | instructions | 176,736 | 177,578 | +0.5 % |  |
| 2026-12-16T18:09:01Z | [cbca9f0](https://github.com/nokola/storvald/commit/cbca9f0302861e61ca6f4dd55db98959353ae3e0) | `leave_and_come_back` | instructions | 106,809 | 108,488 | +1.6 % |  |
| 2026-12-16T18:09:01Z | [cbca9f0](https://github.com/nokola/storvald/commit/cbca9f0302861e61ca6f4dd55db98959353ae3e0) | `slide_frame` | instructions | 2,707 | 2,860 | +5.7 % |  |
| 2026-12-16T18:09:01Z | [cbca9f0](https://github.com/nokola/storvald/commit/cbca9f0302861e61ca6f4dd55db98959353ae3e0) | `text_change` | instructions | 67,199 | 67,343 | +0.2 % |  |
| 2026-12-16T18:09:01Z | [cbca9f0](https://github.com/nokola/storvald/commit/cbca9f0302861e61ca6f4dd55db98959353ae3e0) | `slider_drag_step` | instructions | 61,781 | 61,986 | +0.3 % |  |
| 2026-12-16T18:09:01Z | [cbca9f0](https://github.com/nokola/storvald/commit/cbca9f0302861e61ca6f4dd55db98959353ae3e0) | `still_frame` | instructions | 2,071 | 2,227 | +7.5 % |  |
| 2026-12-16T18:09:01Z | [cbca9f0](https://github.com/nokola/storvald/commit/cbca9f0302861e61ca6f4dd55db98959353ae3e0) | `open_controls_page` | instructions | 175,913 | 176,736 | +0.5 % |  |
| 2026-12-16T10:25:29Z | [d6dce78](https://github.com/nokola/storvald/commit/d6dce789b5fc0dafa0000cc549ee08babe5cdaf0) | `dock_drop` | instructions | 2,203,577 | 2,197,940 | -0.3 % |  |
| 2026-12-16T08:33:02Z | [c287eaf](https://github.com/nokola/storvald/commit/c287eafdb92ab82ff9002e80e0f4ccd60f2010c0) | `dock_drop` | instructions | 2,208,411 | 2,203,577 | -0.2 % |  |
| 2026-12-16T08:33:02Z | [c287eaf](https://github.com/nokola/storvald/commit/c287eafdb92ab82ff9002e80e0f4ccd60f2010c0) | `dock_bar_step` | instructions | 8,439,538 | 8,370,814 | -0.8 % |  |
| 2026-12-16T08:33:02Z | [c287eaf](https://github.com/nokola/storvald/commit/c287eafdb92ab82ff9002e80e0f4ccd60f2010c0) | `splitter_drag_step` | instructions | 7,577,671 | 7,522,965 | -0.7 % |  |
| 2026-12-16T08:33:02Z | [c287eaf](https://github.com/nokola/storvald/commit/c287eafdb92ab82ff9002e80e0f4ccd60f2010c0) | `open_controls_page` | instructions | 175,061 | 175,916 | +0.5 % |  |
| 2026-12-16T08:33:02Z | [c287eaf](https://github.com/nokola/storvald/commit/c287eafdb92ab82ff9002e80e0f4ccd60f2010c0) | `start_program` | instructions | 743,814 | 748,103 | +0.6 % |  |
| 2026-12-16T07:38:05Z | [6625e8a](https://github.com/nokola/storvald/commit/6625e8a3d69a58fab6c391ee893cc6b6d841c112) | `leave_and_come_back` | instructions | 106,469 | 106,809 | +0.3 % |  |
| 2026-12-16T07:38:05Z | [6625e8a](https://github.com/nokola/storvald/commit/6625e8a3d69a58fab6c391ee893cc6b6d841c112) | `dock_drop` | instructions | 2,202,807 | 2,208,411 | +0.3 % |  |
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
