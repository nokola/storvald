# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-27T15:44:40Z, commit [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857), rustc 1.101.0, machine `github-ubuntu26`. 607 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,302,523 | +0.4 % | 3,210 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 820,906 | +0.5 % | 249 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 142,201 | +0.2 % | 48 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,207,000 | +1.4 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,797,684 | +0.2 % | 2,545 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,475,344 | +1.7 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,789,086 | +0.7 % | 2,539 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,677,010 | +3.8 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,816,734 | +4.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,449 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 120,590 | +2.4 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,592,700 | +6.8 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 64,236 | +3.9 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,994,918 | +3.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,871,282 | +2.9 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 670,822 | +24.3 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,231,450 | +6.8 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 69,691 | +3.3 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 126,879,069 | -0.1 % | 884 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 653,927 | +0.1 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 522,341 | +0.1 % | 52 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 198,084,170 | -0.1 % | 100 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 3,382,060,583 | +0.0 % | 3,581 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,256,710 | +0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 91,892,743 | -0.1 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 3,009 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 112,395 | -0.1 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `text_change` | instructions | 67,436 | 69,691 | +3.3 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `dock_drop` | instructions | 2,088,959 | 2,231,450 | +6.8 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `dock_drag_step` | instructions | 539,619 | 670,822 | +24.3 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `dock_bar_step` | instructions | 8,623,083 | 8,871,282 | +2.9 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `splitter_drag_step` | instructions | 7,763,987 | 7,994,918 | +3.0 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `slider_drag_step` | instructions | 61,830 | 64,236 | +3.9 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `scroll_step` | instructions | 3,364,493 | 3,592,700 | +6.8 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `mouse_move` | instructions | 117,810 | 120,590 | +2.4 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `draw_list_of_list_page` | instructions | 2,708,761 | 2,816,734 | +4.0 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `first_frame_of_list_page_again` | instructions | 8,363,340 | 8,677,010 | +3.8 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `open_list_page_again` | instructions | 1,777,309 | 1,789,086 | +0.7 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `first_frame_of_list_page` | instructions | 17,182,692 | 17,475,344 | +1.7 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `open_list_page` | instructions | 1,793,579 | 1,797,684 | +0.2 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `first_frame_of_controls_page` | instructions | 4,149,787 | 4,207,000 | +1.4 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `open_controls_page` | instructions | 141,874 | 142,201 | +0.2 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `start_program` | instructions | 816,827 | 820,906 | +0.5 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `compile_controls_page` | instructions | 3,289,520 | 3,302,523 | +0.4 % |  |
| 2026-12-27T15:14:55Z | [50aa14c](https://github.com/nokola/storvald/commit/50aa14c93d74d718876e4b403e93d76d8e368be0) | `color_code` | instructions | 91,724,960 | 91,991,579 | +0.3 % |  |
| 2026-12-27T15:14:55Z | [50aa14c](https://github.com/nokola/storvald/commit/50aa14c93d74d718876e4b403e93d76d8e368be0) | `many_carets_down` | instructions | 3,373,453,099 | 3,382,010,333 | +0.3 % |  |
| 2026-12-27T15:14:55Z | [50aa14c](https://github.com/nokola/storvald/commit/50aa14c93d74d718876e4b403e93d76d8e368be0) | `dock_drag_step` | instructions | 536,494 | 539,619 | +0.6 % |  |
| 2026-12-27T15:14:55Z | [50aa14c](https://github.com/nokola/storvald/commit/50aa14c93d74d718876e4b403e93d76d8e368be0) | `compile_controls_page` | instructions | 3,222,331 | 3,289,520 | +2.1 % |  |
| 2026-12-27T13:45:43Z | [ab2d133](https://github.com/nokola/storvald/commit/ab2d133c5e5021047f7261e4f7d78d5526cd7fc5) | `leave_and_come_back` | instructions | 111,356 | 112,290 | +0.8 % |  |
| 2026-12-27T13:45:43Z | [ab2d133](https://github.com/nokola/storvald/commit/ab2d133c5e5021047f7261e4f7d78d5526cd7fc5) | `slide_frame` | instructions | 2,972 | 3,009 | +1.2 % |  |
| 2026-12-27T13:45:43Z | [ab2d133](https://github.com/nokola/storvald/commit/ab2d133c5e5021047f7261e4f7d78d5526cd7fc5) | `open_code_page` | instructions | 127,483,080 | 126,762,416 | -0.6 % |  |
| 2026-12-27T13:45:43Z | [ab2d133](https://github.com/nokola/storvald/commit/ab2d133c5e5021047f7261e4f7d78d5526cd7fc5) | `dock_drag_step` | instructions | 539,681 | 536,494 | -0.6 % |  |
| 2026-12-27T13:45:43Z | [ab2d133](https://github.com/nokola/storvald/commit/ab2d133c5e5021047f7261e4f7d78d5526cd7fc5) | `still_frame` | instructions | 2,421 | 2,449 | +1.2 % |  |
| 2026-12-27T13:45:43Z | [ab2d133](https://github.com/nokola/storvald/commit/ab2d133c5e5021047f7261e4f7d78d5526cd7fc5) | `compile_controls_page` | allocations | 3,207 | 3,210 | +0.1 % |  |
| 2026-12-27T11:24:42Z | [9ddcf52](https://github.com/nokola/storvald/commit/9ddcf529b1fc7bfec467a30cb1d505a77b2a6ae7) | `color_code` | instructions | 92,387,039 | 91,640,826 | -0.8 % |  |
| 2026-12-27T11:24:42Z | [9ddcf52](https://github.com/nokola/storvald/commit/9ddcf529b1fc7bfec467a30cb1d505a77b2a6ae7) | `open_code_page` | instructions | 126,969,054 | 127,408,172 | +0.3 % |  |
| 2026-12-27T11:24:42Z | [9ddcf52](https://github.com/nokola/storvald/commit/9ddcf529b1fc7bfec467a30cb1d505a77b2a6ae7) | `dock_drag_step` | instructions | 547,432 | 539,681 | -1.4 % |  |
| 2026-12-27T11:24:42Z | [9ddcf52](https://github.com/nokola/storvald/commit/9ddcf529b1fc7bfec467a30cb1d505a77b2a6ae7) | `scroll_step` | instructions | 3,371,543 | 3,364,720 | -0.2 % |  |
| 2026-12-27T11:24:42Z | [9ddcf52](https://github.com/nokola/storvald/commit/9ddcf529b1fc7bfec467a30cb1d505a77b2a6ae7) | `open_controls_page` | instructions | 141,328 | 141,749 | +0.3 % |  |
| 2026-12-27T09:49:32Z | [d463371](https://github.com/nokola/storvald/commit/d4633719d862c6040becd4f3537901a169773415) | `color_code` | instructions | 91,646,329 | 92,387,039 | +0.8 % |  |
| 2026-12-27T07:10:24Z | [6acbf4f](https://github.com/nokola/storvald/commit/6acbf4f40a4626070b7cbbc6025aa02979aafc7b) | `leave_and_come_back` | instructions | 110,464 | 111,418 | +0.9 % |  |
| 2026-12-27T07:10:24Z | [6acbf4f](https://github.com/nokola/storvald/commit/6acbf4f40a4626070b7cbbc6025aa02979aafc7b) | `slide_frame` | instructions | 2,955 | 2,968 | +0.4 % |  |
| 2026-12-27T07:10:24Z | [6acbf4f](https://github.com/nokola/storvald/commit/6acbf4f40a4626070b7cbbc6025aa02979aafc7b) | `still_frame` | instructions | 2,412 | 2,421 | +0.4 % |  |
| 2026-12-27T07:10:24Z | [6acbf4f](https://github.com/nokola/storvald/commit/6acbf4f40a4626070b7cbbc6025aa02979aafc7b) | `open_controls_page` | instructions | 140,716 | 141,358 | +0.5 % |  |
| 2026-12-27T06:49:10Z | [c808c57](https://github.com/nokola/storvald/commit/c808c5702c7d27abd30b7029aea88f4f7c0fd8ba) | `leave_and_come_back` | instructions | 110,720 | 110,464 | -0.2 % |  |
| 2026-12-27T06:49:10Z | [c808c57](https://github.com/nokola/storvald/commit/c808c5702c7d27abd30b7029aea88f4f7c0fd8ba) | `slide_frame` | instructions | 2,938 | 2,955 | +0.6 % |  |
| 2026-12-27T06:49:10Z | [c808c57](https://github.com/nokola/storvald/commit/c808c5702c7d27abd30b7029aea88f4f7c0fd8ba) | `open_controls_page` | instructions | 140,399 | 140,716 | +0.2 % |  |
| 2026-12-27T06:28:28Z | [9ddd627](https://github.com/nokola/storvald/commit/9ddd627581eee7786dea5851d2324d29d096108b) | `leave_and_come_back` | instructions | 110,302 | 110,720 | +0.4 % |  |
| 2026-12-27T06:28:28Z | [9ddd627](https://github.com/nokola/storvald/commit/9ddd627581eee7786dea5851d2324d29d096108b) | `color_code` | instructions | 91,982,343 | 91,611,427 | -0.4 % |  |
| 2026-12-27T06:28:28Z | [9ddd627](https://github.com/nokola/storvald/commit/9ddd627581eee7786dea5851d2324d29d096108b) | `text_change` | instructions | 67,151 | 67,341 | +0.3 % |  |
| 2026-12-27T06:28:28Z | [9ddd627](https://github.com/nokola/storvald/commit/9ddd627581eee7786dea5851d2324d29d096108b) | `slider_drag_step` | instructions | 61,552 | 61,703 | +0.2 % |  |
| 2026-12-27T06:28:28Z | [9ddd627](https://github.com/nokola/storvald/commit/9ddd627581eee7786dea5851d2324d29d096108b) | `open_list_page_again` | instructions | 1,779,817 | 1,775,363 | -0.3 % |  |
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
