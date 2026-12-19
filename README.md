# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-19T23:30:06Z, commit [a9e1a56](https://github.com/nokola/storvald/commit/a9e1a565999f533c07348744cc0ed271b7ddf3a3), rustc 1.100.1, machine `github-ubuntu26`. 352 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,234,393 | +0.0 % | 3,322 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 785,496 | +0.0 % | 248 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 179,657 | +0.0 % | 69 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,090,793 | +0.0 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,802,653 | -0.0 % | 2,563 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 16,949,411 | +0.0 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,792,368 | -0.0 % | 2,557 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,148,893 | +0.0 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,674,376 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,218 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 116,483 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,319,195 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 62,153 | +0.0 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,582,058 | +0.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,431,376 | +0.0 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 535,408 | +0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,202,487 | +0.0 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 67,497 | +0.0 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 121,657,168 | -0.1 % | 842 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 821,140 | -0.0 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 1,461,657 | -0.0 % | 50 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 196,102,307 | -0.0 % | 109 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 2,837,162,831 | +0.0 % | 3,020 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,228,347 | -0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 92,045,884 | +0.1 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 2,849 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 109,044 | +0.0 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-19T22:38:28Z | [5d47c1c](https://github.com/nokola/storvald/commit/5d47c1c07f89a32eec8a5d7085274188babc465e) | `compile_controls_page` | instructions | 3,246,160 | 3,233,978 | -0.4 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `slide_frame` | instructions | 2,839 | 2,849 | +0.4 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `still_frame` | instructions | 2,208 | 2,218 | +0.5 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `first_frame_of_list_page_again` | instructions | 8,187,690 | 8,148,893 | -0.5 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `open_list_page_again` | instructions | 1,782,420 | 1,789,922 | +0.4 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `open_list_page` | instructions | 1,793,579 | 1,800,202 | +0.4 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `open_controls_page` | instructions | 178,540 | 179,694 | +0.6 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `compile_controls_page` | instructions | 3,148,716 | 3,246,186 | +3.1 % |  |
| 2026-12-19T21:14:33Z | [75ec0a9](https://github.com/nokola/storvald/commit/75ec0a9b6af6c97bb7917eee04b912ddb049b6c6) | `compile_controls_page` | allocations | 3,293 | 3,322 | +0.9 % |  |
| 2026-12-19T20:08:02Z | [a1105bd](https://github.com/nokola/storvald/commit/a1105bdaa39708822ef392adeef1a6745d542069) | `leave_and_come_back` | instructions | 109,446 | 109,026 | -0.4 % |  |
| 2026-12-19T20:08:02Z | [a1105bd](https://github.com/nokola/storvald/commit/a1105bdaa39708822ef392adeef1a6745d542069) | `slide_frame` | instructions | 2,885 | 2,839 | -1.6 % |  |
| 2026-12-19T20:08:02Z | [a1105bd](https://github.com/nokola/storvald/commit/a1105bdaa39708822ef392adeef1a6745d542069) | `color_code` | instructions | 92,172,382 | 91,944,498 | -0.2 % |  |
| 2026-12-19T20:08:02Z | [a1105bd](https://github.com/nokola/storvald/commit/a1105bdaa39708822ef392adeef1a6745d542069) | `open_code_page` | instructions | 120,986,894 | 121,809,506 | +0.7 % |  |
| 2026-12-19T20:08:02Z | [a1105bd](https://github.com/nokola/storvald/commit/a1105bdaa39708822ef392adeef1a6745d542069) | `dock_drop` | instructions | 2,203,060 | 2,208,591 | +0.3 % |  |
| 2026-12-19T20:08:02Z | [a1105bd](https://github.com/nokola/storvald/commit/a1105bdaa39708822ef392adeef1a6745d542069) | `slider_drag_step` | instructions | 62,287 | 62,080 | -0.3 % |  |
| 2026-12-19T20:08:02Z | [a1105bd](https://github.com/nokola/storvald/commit/a1105bdaa39708822ef392adeef1a6745d542069) | `still_frame` | instructions | 2,254 | 2,208 | -2.0 % |  |
| 2026-12-19T20:08:02Z | [a1105bd](https://github.com/nokola/storvald/commit/a1105bdaa39708822ef392adeef1a6745d542069) | `first_frame_of_list_page_again` | instructions | 8,142,982 | 8,187,690 | +0.5 % |  |
| 2026-12-19T18:23:25Z | [0d104a8](https://github.com/nokola/storvald/commit/0d104a8e90d7bca4878e4ab8c2c37563277cb917) | `leave_and_come_back` | instructions | 108,217 | 109,446 | +1.1 % |  |
| 2026-12-19T18:23:25Z | [0d104a8](https://github.com/nokola/storvald/commit/0d104a8e90d7bca4878e4ab8c2c37563277cb917) | `slide_frame` | instructions | 2,777 | 2,885 | +3.9 % |  |
| 2026-12-19T18:23:25Z | [0d104a8](https://github.com/nokola/storvald/commit/0d104a8e90d7bca4878e4ab8c2c37563277cb917) | `color_code` | instructions | 91,979,282 | 92,172,382 | +0.2 % |  |
| 2026-12-19T18:23:25Z | [0d104a8](https://github.com/nokola/storvald/commit/0d104a8e90d7bca4878e4ab8c2c37563277cb917) | `line_typed` | instructions | 1,464,930 | 1,459,825 | -0.3 % |  |
| 2026-12-19T18:23:25Z | [0d104a8](https://github.com/nokola/storvald/commit/0d104a8e90d7bca4878e4ab8c2c37563277cb917) | `letter_typed` | instructions | 824,626 | 819,531 | -0.6 % |  |
| 2026-12-19T18:23:25Z | [0d104a8](https://github.com/nokola/storvald/commit/0d104a8e90d7bca4878e4ab8c2c37563277cb917) | `dock_drop` | instructions | 2,208,828 | 2,203,060 | -0.3 % |  |
| 2026-12-19T18:23:25Z | [0d104a8](https://github.com/nokola/storvald/commit/0d104a8e90d7bca4878e4ab8c2c37563277cb917) | `slider_drag_step` | instructions | 62,094 | 62,287 | +0.3 % |  |
| 2026-12-19T18:23:25Z | [0d104a8](https://github.com/nokola/storvald/commit/0d104a8e90d7bca4878e4ab8c2c37563277cb917) | `still_frame` | instructions | 2,146 | 2,254 | +5.0 % |  |
| 2026-12-19T18:23:25Z | [0d104a8](https://github.com/nokola/storvald/commit/0d104a8e90d7bca4878e4ab8c2c37563277cb917) | `open_list_page_again` | instructions | 1,785,657 | 1,781,424 | -0.2 % |  |
| 2026-12-19T18:00:21Z | [d456725](https://github.com/nokola/storvald/commit/d456725282a7b556b571c61a872e48be88d30d2e) | `leave_and_come_back` | instructions | 109,044 | 108,217 | -0.8 % |  |
| 2026-12-19T18:00:21Z | [d456725](https://github.com/nokola/storvald/commit/d456725282a7b556b571c61a872e48be88d30d2e) | `slide_frame` | instructions | 2,846 | 2,777 | -2.4 % |  |
| 2026-12-19T18:00:21Z | [d456725](https://github.com/nokola/storvald/commit/d456725282a7b556b571c61a872e48be88d30d2e) | `line_typed` | instructions | 1,459,138 | 1,464,930 | +0.4 % |  |
| 2026-12-19T18:00:21Z | [d456725](https://github.com/nokola/storvald/commit/d456725282a7b556b571c61a872e48be88d30d2e) | `letter_typed` | instructions | 821,305 | 824,626 | +0.4 % |  |
| 2026-12-19T18:00:21Z | [d456725](https://github.com/nokola/storvald/commit/d456725282a7b556b571c61a872e48be88d30d2e) | `open_code_page` | instructions | 197,487,713 | 121,065,812 | -38.7 % |  |
| 2026-12-19T18:00:21Z | [d456725](https://github.com/nokola/storvald/commit/d456725282a7b556b571c61a872e48be88d30d2e) | `still_frame` | instructions | 2,208 | 2,146 | -2.8 % |  |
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
