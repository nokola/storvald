# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-27T23:23:52Z, commit [c78ebb9](https://github.com/nokola/storvald/commit/c78ebb9ae8ebe75d1b56e15e7ded6884f90fad31), rustc 1.101.0, machine `github-ubuntu26`. 616 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,293,127 | -0.0 % | 3,210 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 820,080 | +0.0 % | 249 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 146,698 | -0.0 % | 48 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,171,892 | +0.0 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,798,818 | +0.0 % | 2,545 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,277,891 | +0.0 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,785,047 | +0.0 % | 2,539 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,476,801 | +0.0 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,736,848 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,501 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 119,166 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,399,611 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 62,478 | +0.0 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,829,282 | -0.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,690,220 | +0.0 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 544,984 | +0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,104,903 | +0.0 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 68,297 | +0.0 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 127,126,505 | -0.0 % | 884 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 652,471 | +0.0 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 520,881 | +0.0 % | 52 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 198,005,403 | -0.0 % | 100 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 3,369,086,233 | +0.0 % | 3,581 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,256,567 | -0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 91,557,626 | -0.0 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 3,058 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 113,260 | +0.0 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-27T22:58:14Z | [22031d3](https://github.com/nokola/storvald/commit/22031d3ffea967636d863dd42dca118b8cf9bb45) | `leave_and_come_back` | instructions | 112,998 | 113,254 | +0.2 % |  |
| 2026-12-27T22:58:14Z | [22031d3](https://github.com/nokola/storvald/commit/22031d3ffea967636d863dd42dca118b8cf9bb45) | `dock_drag_step` | instructions | 548,079 | 544,982 | -0.6 % |  |
| 2026-12-27T22:58:14Z | [22031d3](https://github.com/nokola/storvald/commit/22031d3ffea967636d863dd42dca118b8cf9bb45) | `compile_controls_page` | instructions | 3,304,692 | 3,294,502 | -0.3 % |  |
| 2026-12-27T22:29:12Z | [0cd87b7](https://github.com/nokola/storvald/commit/0cd87b745ebbeb7e7f0f60396a5396e18221c672) | `dock_drag_step` | instructions | 544,977 | 548,079 | +0.6 % |  |
| 2026-12-27T20:26:19Z | [bbf6317](https://github.com/nokola/storvald/commit/bbf63179d84902d4deccdcff67887b2e130376cb) | `text_change` | instructions | 69,155 | 68,289 | -1.3 % |  |
| 2026-12-27T20:26:19Z | [bbf6317](https://github.com/nokola/storvald/commit/bbf63179d84902d4deccdcff67887b2e130376cb) | `dock_drop` | instructions | 2,109,963 | 2,104,859 | -0.2 % |  |
| 2026-12-27T20:26:19Z | [bbf6317](https://github.com/nokola/storvald/commit/bbf63179d84902d4deccdcff67887b2e130376cb) | `dock_drag_step` | instructions | 547,430 | 544,977 | -0.4 % |  |
| 2026-12-27T20:26:19Z | [bbf6317](https://github.com/nokola/storvald/commit/bbf63179d84902d4deccdcff67887b2e130376cb) | `dock_bar_step` | instructions | 8,870,257 | 8,689,034 | -2.0 % |  |
| 2026-12-27T20:26:19Z | [bbf6317](https://github.com/nokola/storvald/commit/bbf63179d84902d4deccdcff67887b2e130376cb) | `splitter_drag_step` | instructions | 8,006,472 | 7,828,118 | -2.2 % |  |
| 2026-12-27T20:26:19Z | [bbf6317](https://github.com/nokola/storvald/commit/bbf63179d84902d4deccdcff67887b2e130376cb) | `scroll_step` | instructions | 3,459,209 | 3,399,251 | -1.7 % |  |
| 2026-12-27T20:26:19Z | [bbf6317](https://github.com/nokola/storvald/commit/bbf63179d84902d4deccdcff67887b2e130376cb) | `draw_list_of_list_page` | instructions | 2,794,115 | 2,736,444 | -2.1 % |  |
| 2026-12-27T20:26:19Z | [bbf6317](https://github.com/nokola/storvald/commit/bbf63179d84902d4deccdcff67887b2e130376cb) | `first_frame_of_list_page_again` | instructions | 8,648,424 | 8,474,266 | -2.0 % |  |
| 2026-12-27T20:26:19Z | [bbf6317](https://github.com/nokola/storvald/commit/bbf63179d84902d4deccdcff67887b2e130376cb) | `first_frame_of_list_page` | instructions | 17,451,644 | 17,276,658 | -1.0 % |  |
| 2026-12-27T20:26:19Z | [bbf6317](https://github.com/nokola/storvald/commit/bbf63179d84902d4deccdcff67887b2e130376cb) | `first_frame_of_controls_page` | instructions | 4,210,153 | 4,171,520 | -0.9 % |  |
| 2026-12-27T20:26:19Z | [bbf6317](https://github.com/nokola/storvald/commit/bbf63179d84902d4deccdcff67887b2e130376cb) | `open_controls_page` | instructions | 145,566 | 146,799 | +0.8 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `slide_frame` | instructions | 3,039 | 3,058 | +0.6 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `color_code` | instructions | 92,569,609 | 91,489,597 | -1.2 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `text_change` | instructions | 68,066 | 69,155 | +1.6 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `dock_drop` | instructions | 2,102,485 | 2,109,963 | +0.4 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `dock_bar_step` | instructions | 8,657,351 | 8,870,257 | +2.5 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `splitter_drag_step` | instructions | 7,795,838 | 8,006,472 | +2.7 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `scroll_step` | instructions | 3,395,167 | 3,459,209 | +1.9 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `still_frame` | instructions | 2,479 | 2,501 | +0.9 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `draw_list_of_list_page` | instructions | 2,730,089 | 2,794,115 | +2.3 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `first_frame_of_list_page_again` | instructions | 8,427,875 | 8,648,424 | +2.6 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `first_frame_of_list_page` | instructions | 17,239,379 | 17,451,644 | +1.2 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `first_frame_of_controls_page` | instructions | 4,160,020 | 4,210,153 | +1.2 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `open_controls_page` | instructions | 144,734 | 145,566 | +0.6 % |  |
| 2026-12-27T19:58:33Z | [8075db1](https://github.com/nokola/storvald/commit/8075db1e1d927320365de7752d9ba1ef901b1540) | `start_program` | instructions | 818,894 | 820,937 | +0.2 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `text_change` | instructions | 70,000 | 68,066 | -2.8 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `dock_drop` | instructions | 2,232,976 | 2,102,485 | -5.8 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `dock_drag_step` | instructions | 670,863 | 547,405 | -18.4 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `dock_bar_step` | instructions | 8,885,616 | 8,657,351 | -2.6 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `splitter_drag_step` | instructions | 8,008,362 | 7,795,838 | -2.7 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `slider_drag_step` | instructions | 64,567 | 62,473 | -3.2 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `scroll_step` | instructions | 3,605,326 | 3,395,167 | -5.8 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `mouse_move` | instructions | 120,900 | 119,145 | -1.5 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `draw_list_of_list_page` | instructions | 2,828,420 | 2,730,089 | -3.5 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `first_frame_of_list_page_again` | instructions | 8,676,553 | 8,427,875 | -2.9 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `first_frame_of_list_page` | instructions | 17,488,057 | 17,239,379 | -1.4 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `first_frame_of_controls_page` | instructions | 4,211,486 | 4,160,020 | -1.2 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `open_controls_page` | instructions | 143,473 | 144,734 | +0.9 % |  |
| 2026-12-27T16:27:48Z | [b2510fe](https://github.com/nokola/storvald/commit/b2510fe2ec97e5c1264630d9019a4633c5392237) | `start_program` | instructions | 822,043 | 818,894 | -0.4 % |  |
| 2026-12-27T16:11:11Z | [e70d7a3](https://github.com/nokola/storvald/commit/e70d7a3ebe88c87b203e786192d8e1ab18ce6eff) | `leave_and_come_back` | instructions | 112,395 | 113,057 | +0.6 % |  |
| 2026-12-27T16:11:11Z | [e70d7a3](https://github.com/nokola/storvald/commit/e70d7a3ebe88c87b203e786192d8e1ab18ce6eff) | `slide_frame` | instructions | 3,009 | 3,039 | +1.0 % |  |
| 2026-12-27T16:11:11Z | [e70d7a3](https://github.com/nokola/storvald/commit/e70d7a3ebe88c87b203e786192d8e1ab18ce6eff) | `color_code` | instructions | 91,892,743 | 92,750,297 | +0.9 % |  |
| 2026-12-27T16:11:11Z | [e70d7a3](https://github.com/nokola/storvald/commit/e70d7a3ebe88c87b203e786192d8e1ab18ce6eff) | `many_carets_down` | instructions | 3,382,060,583 | 3,373,691,772 | -0.2 % |  |
| 2026-12-27T16:11:11Z | [e70d7a3](https://github.com/nokola/storvald/commit/e70d7a3ebe88c87b203e786192d8e1ab18ce6eff) | `text_change` | instructions | 69,691 | 70,000 | +0.4 % |  |
| 2026-12-27T16:11:11Z | [e70d7a3](https://github.com/nokola/storvald/commit/e70d7a3ebe88c87b203e786192d8e1ab18ce6eff) | `slider_drag_step` | instructions | 64,236 | 64,567 | +0.5 % |  |
| 2026-12-27T16:11:11Z | [e70d7a3](https://github.com/nokola/storvald/commit/e70d7a3ebe88c87b203e786192d8e1ab18ce6eff) | `scroll_step` | instructions | 3,592,700 | 3,605,326 | +0.4 % |  |
| 2026-12-27T16:11:11Z | [e70d7a3](https://github.com/nokola/storvald/commit/e70d7a3ebe88c87b203e786192d8e1ab18ce6eff) | `mouse_move` | instructions | 120,590 | 120,900 | +0.3 % |  |
| 2026-12-27T16:11:11Z | [e70d7a3](https://github.com/nokola/storvald/commit/e70d7a3ebe88c87b203e786192d8e1ab18ce6eff) | `still_frame` | instructions | 2,449 | 2,479 | +1.2 % |  |
| 2026-12-27T16:11:11Z | [e70d7a3](https://github.com/nokola/storvald/commit/e70d7a3ebe88c87b203e786192d8e1ab18ce6eff) | `draw_list_of_list_page` | instructions | 2,816,734 | 2,828,420 | +0.4 % |  |
| 2026-12-27T16:11:11Z | [e70d7a3](https://github.com/nokola/storvald/commit/e70d7a3ebe88c87b203e786192d8e1ab18ce6eff) | `open_list_page_again` | instructions | 1,789,086 | 1,785,361 | -0.2 % |  |
| 2026-12-27T16:11:11Z | [e70d7a3](https://github.com/nokola/storvald/commit/e70d7a3ebe88c87b203e786192d8e1ab18ce6eff) | `open_controls_page` | instructions | 142,201 | 143,473 | +0.9 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `text_change` | instructions | 67,436 | 69,691 | +3.3 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `dock_drop` | instructions | 2,088,959 | 2,231,450 | +6.8 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `dock_drag_step` | instructions | 539,619 | 670,822 | +24.3 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `dock_bar_step` | instructions | 8,623,083 | 8,871,282 | +2.9 % |  |
| 2026-12-27T15:44:40Z | [75b249a](https://github.com/nokola/storvald/commit/75b249aa1e6a2f90eb0e007155c9e2f3baf9a857) | `splitter_drag_step` | instructions | 7,763,987 | 7,994,918 | +3.0 % |  |
