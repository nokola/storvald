# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-19T12:49:50Z, commit [be32403](https://github.com/nokola/storvald/commit/be324034382cbe22dca55b6d02688e77a996abe9), rustc 1.100.1, machine `github-ubuntu26`. 342 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,142,526 | +0.1 % | 3,293 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 784,325 | +0.0 % | 248 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 178,278 | +0.0 % | 69 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,093,726 | +0.0 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,793,213 | -0.0 % | 2,563 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 16,960,172 | +0.0 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,784,968 | -0.0 % | 2,557 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,141,196 | +0.0 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,680,507 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,208 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 116,581 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,325,156 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 62,212 | -0.0 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,588,299 | -0.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,437,750 | -0.0 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 535,287 | +0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,205,695 | +0.1 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 67,550 | +0.0 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 197,487,713 | +0.1 % | 842 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 821,305 | +0.0 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 1,459,138 | +0.0 % | 50 | 0 | 2 |
| `slide_frame` | frame while the controls page slides in | 2,846 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 109,044 | +0.1 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-19T12:23:52Z | [ed845f7](https://github.com/nokola/storvald/commit/ed845f7a2e23de1a5c054667290137d5539cc427) | `leave_and_come_back` | instructions | 109,594 | 108,916 | -0.6 % |  |
| 2026-12-19T12:23:52Z | [ed845f7](https://github.com/nokola/storvald/commit/ed845f7a2e23de1a5c054667290137d5539cc427) | `slide_frame` | instructions | 2,885 | 2,846 | -1.4 % |  |
| 2026-12-19T12:23:52Z | [ed845f7](https://github.com/nokola/storvald/commit/ed845f7a2e23de1a5c054667290137d5539cc427) | `dock_bar_step` | instructions | 8,504,470 | 8,437,785 | -0.8 % |  |
| 2026-12-19T12:23:52Z | [ed845f7](https://github.com/nokola/storvald/commit/ed845f7a2e23de1a5c054667290137d5539cc427) | `splitter_drag_step` | instructions | 7,641,271 | 7,588,327 | -0.7 % |  |
| 2026-12-19T12:23:52Z | [ed845f7](https://github.com/nokola/storvald/commit/ed845f7a2e23de1a5c054667290137d5539cc427) | `still_frame` | instructions | 2,254 | 2,208 | -2.0 % |  |
| 2026-12-19T12:23:52Z | [ed845f7](https://github.com/nokola/storvald/commit/ed845f7a2e23de1a5c054667290137d5539cc427) | `open_controls_page` | instructions | 178,773 | 178,278 | -0.3 % |  |
| 2026-12-18T23:25:41Z | [2574111](https://github.com/nokola/storvald/commit/257411136d89f3960ff304ba88b960928c645f4c) | `dock_drop` | instructions | 2,218,643 | 2,204,571 | -0.6 % |  |
| 2026-12-18T22:01:02Z | [3dfbff1](https://github.com/nokola/storvald/commit/3dfbff123971165a9e7ec68204a9d49924d5a0ab) | `dock_drop` | instructions | 2,223,740 | 2,218,641 | -0.2 % |  |
| 2026-12-18T22:01:02Z | [3dfbff1](https://github.com/nokola/storvald/commit/3dfbff123971165a9e7ec68204a9d49924d5a0ab) | `dock_bar_step` | instructions | 8,480,112 | 8,503,316 | +0.3 % |  |
| 2026-12-18T22:01:02Z | [3dfbff1](https://github.com/nokola/storvald/commit/3dfbff123971165a9e7ec68204a9d49924d5a0ab) | `splitter_drag_step` | instructions | 7,617,026 | 7,640,121 | +0.3 % |  |
| 2026-12-18T22:01:02Z | [3dfbff1](https://github.com/nokola/storvald/commit/3dfbff123971165a9e7ec68204a9d49924d5a0ab) | `first_frame_of_list_page_again` | instructions | 8,128,358 | 8,151,546 | +0.3 % |  |
| 2026-12-18T19:05:20Z | [4851f69](https://github.com/nokola/storvald/commit/4851f69e3ac727a8f52d5d73b821fe06b793a9d2) | `dock_drop` | instructions | 2,215,189 | 2,223,740 | +0.4 % |  |
| 2026-12-18T15:39:55Z | [2818bb4](https://github.com/nokola/storvald/commit/2818bb47646cf073ed134992487698be870abcdd) | `leave_and_come_back` | instructions | 108,842 | 109,697 | +0.8 % |  |
| 2026-12-18T15:39:55Z | [2818bb4](https://github.com/nokola/storvald/commit/2818bb47646cf073ed134992487698be870abcdd) | `slide_frame` | instructions | 2,839 | 2,885 | +1.6 % |  |
| 2026-12-18T15:39:55Z | [2818bb4](https://github.com/nokola/storvald/commit/2818bb47646cf073ed134992487698be870abcdd) | `dock_drop` | instructions | 2,202,286 | 2,215,189 | +0.6 % |  |
| 2026-12-18T15:39:55Z | [2818bb4](https://github.com/nokola/storvald/commit/2818bb47646cf073ed134992487698be870abcdd) | `dock_bar_step` | instructions | 8,411,327 | 8,480,078 | +0.8 % |  |
| 2026-12-18T15:39:55Z | [2818bb4](https://github.com/nokola/storvald/commit/2818bb47646cf073ed134992487698be870abcdd) | `splitter_drag_step` | instructions | 7,562,123 | 7,616,968 | +0.7 % |  |
| 2026-12-18T15:39:55Z | [2818bb4](https://github.com/nokola/storvald/commit/2818bb47646cf073ed134992487698be870abcdd) | `still_frame` | instructions | 2,208 | 2,254 | +2.1 % |  |
| 2026-12-18T15:39:55Z | [2818bb4](https://github.com/nokola/storvald/commit/2818bb47646cf073ed134992487698be870abcdd) | `first_frame_of_list_page_again` | instructions | 8,145,815 | 8,128,358 | -0.2 % |  |
| 2026-12-18T15:39:55Z | [2818bb4](https://github.com/nokola/storvald/commit/2818bb47646cf073ed134992487698be870abcdd) | `open_controls_page` | instructions | 177,727 | 178,593 | +0.5 % |  |
| 2026-12-18T05:33:46Z | [991715a](https://github.com/nokola/storvald/commit/991715a3ff11e495dc9563c5039f410696d66fcd) | `leave_and_come_back` | instructions | 108,122 | 109,083 | +0.9 % |  |
| 2026-12-18T05:33:46Z | [991715a](https://github.com/nokola/storvald/commit/991715a3ff11e495dc9563c5039f410696d66fcd) | `slide_frame` | instructions | 2,781 | 2,843 | +2.2 % |  |
| 2026-12-18T05:33:46Z | [991715a](https://github.com/nokola/storvald/commit/991715a3ff11e495dc9563c5039f410696d66fcd) | `still_frame` | instructions | 2,142 | 2,204 | +2.9 % |  |
| 2026-12-18T04:01:21Z | [f494446](https://github.com/nokola/storvald/commit/f49444685f199bfc2c7f3ce67519c1d84fc49fa6) | `leave_and_come_back` | instructions | 107,738 | 108,122 | +0.4 % |  |
| 2026-12-18T04:01:21Z | [f494446](https://github.com/nokola/storvald/commit/f49444685f199bfc2c7f3ce67519c1d84fc49fa6) | `slide_frame` | instructions | 2,764 | 2,781 | +0.6 % |  |
| 2026-12-18T04:01:21Z | [f494446](https://github.com/nokola/storvald/commit/f49444685f199bfc2c7f3ce67519c1d84fc49fa6) | `dock_bar_step` | instructions | 8,481,016 | 8,411,169 | -0.8 % |  |
| 2026-12-18T04:01:21Z | [f494446](https://github.com/nokola/storvald/commit/f49444685f199bfc2c7f3ce67519c1d84fc49fa6) | `splitter_drag_step` | instructions | 7,617,875 | 7,562,080 | -0.7 % |  |
| 2026-12-18T04:01:21Z | [f494446](https://github.com/nokola/storvald/commit/f49444685f199bfc2c7f3ce67519c1d84fc49fa6) | `still_frame` | instructions | 2,124 | 2,142 | +0.8 % |  |
| 2026-12-18T04:01:21Z | [f494446](https://github.com/nokola/storvald/commit/f49444685f199bfc2c7f3ce67519c1d84fc49fa6) | `open_list_page` | instructions | 1,793,951 | 1,790,307 | -0.2 % |  |
| 2026-12-18T04:01:21Z | [f494446](https://github.com/nokola/storvald/commit/f49444685f199bfc2c7f3ce67519c1d84fc49fa6) | `start_program` | instructions | 749,703 | 784,010 | +4.6 % |  |
| 2026-12-18T04:01:21Z | [f494446](https://github.com/nokola/storvald/commit/f49444685f199bfc2c7f3ce67519c1d84fc49fa6) | `compile_controls_page` | instructions | 3,156,833 | 3,143,909 | -0.4 % |  |
| 2026-12-18T00:26:31Z | [38e0b67](https://github.com/nokola/storvald/commit/38e0b678f9ef2b30c3d4c5c992dae01d94d68fc9) | `slide_frame` | instructions | 2,771 | 2,764 | -0.3 % |  |
| 2026-12-18T00:26:31Z | [38e0b67](https://github.com/nokola/storvald/commit/38e0b678f9ef2b30c3d4c5c992dae01d94d68fc9) | `dock_bar_step` | instructions | 8,412,214 | 8,481,016 | +0.8 % |  |
| 2026-12-18T00:26:31Z | [38e0b67](https://github.com/nokola/storvald/commit/38e0b678f9ef2b30c3d4c5c992dae01d94d68fc9) | `splitter_drag_step` | instructions | 7,563,137 | 7,617,875 | +0.7 % |  |
| 2026-12-17T23:14:08Z | [24ffe10](https://github.com/nokola/storvald/commit/24ffe1062ff363d2cfc72a7f7ec710abdd6554c4) | `leave_and_come_back` | instructions | 108,304 | 107,869 | -0.4 % |  |
| 2026-12-17T23:14:08Z | [24ffe10](https://github.com/nokola/storvald/commit/24ffe1062ff363d2cfc72a7f7ec710abdd6554c4) | `slide_frame` | instructions | 2,757 | 2,771 | +0.5 % |  |
| 2026-12-17T23:14:08Z | [24ffe10](https://github.com/nokola/storvald/commit/24ffe1062ff363d2cfc72a7f7ec710abdd6554c4) | `dock_drop` | instructions | 2,238,797 | 2,205,085 | -1.5 % |  |
| 2026-12-17T22:32:40Z | [60e0a0e](https://github.com/nokola/storvald/commit/60e0a0ee24d581d52872a1dfbf02717012590653) | `leave_and_come_back` | instructions | 107,997 | 108,304 | +0.3 % |  |
| 2026-12-17T22:32:40Z | [60e0a0e](https://github.com/nokola/storvald/commit/60e0a0ee24d581d52872a1dfbf02717012590653) | `dock_drop` | instructions | 2,207,738 | 2,238,797 | +1.4 % |  |
| 2026-12-17T22:32:40Z | [60e0a0e](https://github.com/nokola/storvald/commit/60e0a0ee24d581d52872a1dfbf02717012590653) | `compile_controls_page` | allocations | 3,290 | 3,293 | +0.1 % |  |
| 2026-12-17T19:00:28Z | [8639309](https://github.com/nokola/storvald/commit/86393091ee10a9e2767da9e75e5b6f0466db439f) | `leave_and_come_back` | instructions | 107,722 | 107,997 | +0.3 % |  |
| 2026-12-17T10:43:01Z | [186904e](https://github.com/nokola/storvald/commit/186904e246e9fc975c12e0a9621710e237fd49ef) | `dock_bar_step` | instructions | 8,431,958 | 8,410,331 | -0.3 % |  |
| 2026-12-17T10:43:01Z | [186904e](https://github.com/nokola/storvald/commit/186904e246e9fc975c12e0a9621710e237fd49ef) | `splitter_drag_step` | instructions | 7,582,414 | 7,561,305 | -0.3 % |  |
| 2026-12-17T10:43:01Z | [186904e](https://github.com/nokola/storvald/commit/186904e246e9fc975c12e0a9621710e237fd49ef) | `first_frame_of_list_page_again` | instructions | 8,164,867 | 8,146,143 | -0.2 % |  |
| 2026-12-17T09:57:52Z | [fe9b965](https://github.com/nokola/storvald/commit/fe9b96532363fd149cc7a3a55d47a72bc48ee805) | `dock_drop` | instructions | 2,202,936 | 2,211,413 | +0.4 % |  |
| 2026-12-17T09:09:24Z | [dbc784b](https://github.com/nokola/storvald/commit/dbc784b39c849aabfd251f55738ed68ff5fc0705) | `dock_bar_step` | instructions | 8,393,311 | 8,431,972 | +0.5 % |  |
| 2026-12-17T09:09:24Z | [dbc784b](https://github.com/nokola/storvald/commit/dbc784b39c849aabfd251f55738ed68ff5fc0705) | `splitter_drag_step` | instructions | 7,545,186 | 7,582,414 | +0.5 % |  |
| 2026-12-17T09:09:24Z | [dbc784b](https://github.com/nokola/storvald/commit/dbc784b39c849aabfd251f55738ed68ff5fc0705) | `first_frame_of_list_page_again` | instructions | 8,108,397 | 8,164,867 | +0.7 % |  |
| 2026-12-17T09:09:24Z | [dbc784b](https://github.com/nokola/storvald/commit/dbc784b39c849aabfd251f55738ed68ff5fc0705) | `first_frame_of_controls_page` | instructions | 4,083,249 | 4,092,117 | +0.2 % |  |
| 2026-12-17T09:09:24Z | [dbc784b](https://github.com/nokola/storvald/commit/dbc784b39c849aabfd251f55738ed68ff5fc0705) | `open_controls_page` | instructions | 177,442 | 177,875 | +0.2 % |  |
| 2026-12-17T08:20:58Z | [daaa8f7](https://github.com/nokola/storvald/commit/daaa8f747498e2fddf7115612240f2d3806b5f5c) | `dock_drop` | instructions | 2,212,548 | 2,206,949 | -0.3 % |  |
| 2026-12-17T07:33:32Z | [54ffb62](https://github.com/nokola/storvald/commit/54ffb62faf4b5c973864f4d97e07d438a40a697d) | `leave_and_come_back` | instructions | 107,525 | 107,993 | +0.4 % |  |
| 2026-12-17T07:33:32Z | [54ffb62](https://github.com/nokola/storvald/commit/54ffb62faf4b5c973864f4d97e07d438a40a697d) | `dock_drop` | instructions | 2,201,366 | 2,212,548 | +0.5 % |  |
| 2026-12-17T07:33:32Z | [54ffb62](https://github.com/nokola/storvald/commit/54ffb62faf4b5c973864f4d97e07d438a40a697d) | `open_controls_page` | instructions | 176,900 | 177,396 | +0.3 % |  |
| 2026-12-17T07:33:32Z | [54ffb62](https://github.com/nokola/storvald/commit/54ffb62faf4b5c973864f4d97e07d438a40a697d) | `compile_controls_page` | instructions | 3,158,795 | 3,148,626 | -0.3 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `leave_and_come_back` | instructions | 107,758 | 107,525 | -0.2 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `slide_frame` | instructions | 2,764 | 2,757 | -0.3 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `text_change` | instructions | 67,539 | 67,289 | -0.4 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `dock_drop` | instructions | 2,208,554 | 2,201,366 | -0.3 % |  |
| 2026-12-17T00:08:12Z | [631a2ea](https://github.com/nokola/storvald/commit/631a2ea918aa3f8666a07766e6a6931444d26ac4) | `dock_bar_step` | instructions | 8,441,011 | 8,393,325 | -0.6 % |  |
