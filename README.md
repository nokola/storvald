# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-30T23:50:55Z, commit [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14), rustc 1.101.0, machine `github-ubuntu26`. 730 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,362,404 | +0.9 % | 3,210 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 813,655 | +0.0 % | 249 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 147,053 | +0.2 % | 48 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,179,827 | +0.1 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,797,591 | -0.1 % | 2,545 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,291,498 | +0.1 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,784,061 | -0.1 % | 2,539 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,501,483 | +0.3 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,752,735 | +0.4 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,469 | -0.2 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 119,665 | +0.3 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,425,840 | +0.3 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 62,758 | +0.3 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,861,321 | +0.1 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,768,099 | +0.2 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 562,649 | +0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,120,148 | +0.1 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 68,620 | +0.3 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 127,176,640 | -0.2 % | 884 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 653,554 | +0.1 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 521,659 | +0.0 % | 52 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 198,062,498 | -0.0 % | 100 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 3,373,659,932 | +0.0 % | 3,581 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,256,484 | -0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 91,992,630 | +0.0 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 3,030 | -0.1 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 113,642 | +0.3 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 % (1 % for `color_code` and `open_code_page`), an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-30T23:50:55Z | [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14) | `leave_and_come_back` | instructions | 113,337 | 113,642 | +0.3 % |  |
| 2026-12-30T23:50:55Z | [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14) | `text_change` | instructions | 68,447 | 68,620 | +0.3 % |  |
| 2026-12-30T23:50:55Z | [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14) | `slider_drag_step` | instructions | 62,580 | 62,758 | +0.3 % |  |
| 2026-12-30T23:50:55Z | [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14) | `scroll_step` | instructions | 3,414,277 | 3,425,840 | +0.3 % |  |
| 2026-12-30T23:50:55Z | [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14) | `mouse_move` | instructions | 119,271 | 119,665 | +0.3 % |  |
| 2026-12-30T23:50:55Z | [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14) | `draw_list_of_list_page` | instructions | 2,741,138 | 2,752,735 | +0.4 % |  |
| 2026-12-30T23:50:55Z | [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14) | `first_frame_of_list_page_again` | instructions | 8,477,291 | 8,501,483 | +0.3 % |  |
| 2026-12-30T23:50:55Z | [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14) | `open_controls_page` | instructions | 146,702 | 147,053 | +0.2 % |  |
| 2026-12-30T23:50:55Z | [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14) | `compile_controls_page` | instructions | 3,333,444 | 3,362,404 | +0.9 % |  |
| 2026-12-30T07:54:10Z | [a7e86b9](https://github.com/nokola/storvald/commit/a7e86b91d7d8aad1eea0d5be34c7569ec113d44d) | `leave_and_come_back` | instructions | 113,739 | 113,405 | -0.3 % |  |
| 2026-12-30T07:54:10Z | [a7e86b9](https://github.com/nokola/storvald/commit/a7e86b91d7d8aad1eea0d5be34c7569ec113d44d) | `slide_frame` | instructions | 3,061 | 3,036 | -0.8 % |  |
| 2026-12-30T07:54:10Z | [a7e86b9](https://github.com/nokola/storvald/commit/a7e86b91d7d8aad1eea0d5be34c7569ec113d44d) | `still_frame` | instructions | 2,506 | 2,475 | -1.2 % |  |
| 2026-12-30T04:45:57Z | [c78ae3f](https://github.com/nokola/storvald/commit/c78ae3f5ba5984df15b8ca3ce52d3b2f070aa893) | `dock_drop` | instructions | 2,167,647 | 2,117,862 | -2.3 % |  |
| 2026-12-30T04:45:57Z | [c78ae3f](https://github.com/nokola/storvald/commit/c78ae3f5ba5984df15b8ca3ce52d3b2f070aa893) | `dock_drop` | nodes_placed | 463 | 454 | -1.9 % |  |
| 2026-12-30T04:45:57Z | [c78ae3f](https://github.com/nokola/storvald/commit/c78ae3f5ba5984df15b8ca3ce52d3b2f070aa893) | `dock_bar_step` | instructions | 8,771,335 | 8,753,412 | -0.2 % |  |
| 2026-12-30T03:35:33Z | [84d7b86](https://github.com/nokola/storvald/commit/84d7b868b56db40bce963887aabaae0fe47c1b45) | `dock_drop` | instructions | 2,117,450 | 2,165,257 | +2.3 % |  |
| 2026-12-30T03:35:33Z | [84d7b86](https://github.com/nokola/storvald/commit/84d7b868b56db40bce963887aabaae0fe47c1b45) | `dock_drop` | nodes_placed | 454 | 463 | +2.0 % |  |
| 2026-12-30T03:35:33Z | [84d7b86](https://github.com/nokola/storvald/commit/84d7b868b56db40bce963887aabaae0fe47c1b45) | `dock_drag_step` | instructions | 555,048 | 562,802 | +1.4 % |  |
| 2026-12-30T03:35:33Z | [84d7b86](https://github.com/nokola/storvald/commit/84d7b868b56db40bce963887aabaae0fe47c1b45) | `dock_bar_step` | instructions | 8,749,805 | 8,771,372 | +0.2 % |  |
| 2026-12-30T02:19:10Z | [3da63a3](https://github.com/nokola/storvald/commit/3da63a32175db28ab6b3582f245cc1ffd037cf3a) | `leave_and_come_back` | instructions | 114,068 | 113,724 | -0.3 % |  |
| 2026-12-30T01:39:18Z | [4280b4e](https://github.com/nokola/storvald/commit/4280b4ed7e65529fff6539cff90b1f47b3b85dd9) | `leave_and_come_back` | instructions | 113,724 | 114,068 | +0.3 % |  |
| 2026-12-30T00:07:19Z | [49923c8](https://github.com/nokola/storvald/commit/49923c83c1765f789c6f2137c674448db44292aa) | `compile_controls_page` | instructions | 3,339,747 | 3,330,894 | -0.3 % |  |
| 2026-12-29T20:43:45Z | [a66c7c1](https://github.com/nokola/storvald/commit/a66c7c1fc9e629acc6da1063b1f0a5eb0b92392d) | `compile_controls_page` | instructions | 3,331,697 | 3,339,072 | +0.2 % |  |
| 2026-12-29T20:03:01Z | [456b926](https://github.com/nokola/storvald/commit/456b926258a3f46b3885fdefd9812ea84c974944) | `dock_drop` | instructions | 2,106,047 | 2,117,477 | +0.5 % |  |
| 2026-12-29T20:03:01Z | [456b926](https://github.com/nokola/storvald/commit/456b926258a3f46b3885fdefd9812ea84c974944) | `dock_drag_step` | instructions | 545,645 | 554,769 | +1.7 % |  |
| 2026-12-29T20:03:01Z | [456b926](https://github.com/nokola/storvald/commit/456b926258a3f46b3885fdefd9812ea84c974944) | `dock_bar_step` | instructions | 8,700,009 | 8,750,326 | +0.6 % |  |
| 2026-12-29T10:42:09Z | [40d750b](https://github.com/nokola/storvald/commit/40d750bcebf0c605f362f7262037c876fb5a8a81) | `slide_frame` | instructions | 3,066 | 3,059 | -0.2 % |  |
| 2026-12-29T10:42:09Z | [40d750b](https://github.com/nokola/storvald/commit/40d750bcebf0c605f362f7262037c876fb5a8a81) | `still_frame` | instructions | 2,512 | 2,504 | -0.3 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `leave_and_come_back` | instructions | 113,835 | 113,547 | -0.3 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `text_change` | instructions | 68,918 | 68,423 | -0.7 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `dock_drop` | instructions | 2,119,740 | 2,106,063 | -0.6 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `dock_drag_step` | instructions | 550,222 | 545,652 | -0.8 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `dock_bar_step` | instructions | 8,782,482 | 8,700,000 | -0.9 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `splitter_drag_step` | instructions | 7,916,054 | 7,838,821 | -1.0 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `slider_drag_step` | instructions | 63,019 | 62,589 | -0.7 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `scroll_step` | instructions | 3,441,021 | 3,404,578 | -1.1 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `mouse_move` | instructions | 120,268 | 119,248 | -0.8 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `draw_list_of_list_page` | instructions | 2,773,837 | 2,741,138 | -1.2 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `first_frame_of_list_page_again` | instructions | 8,545,484 | 8,461,039 | -1.0 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `first_frame_of_list_page` | instructions | 17,373,113 | 17,272,271 | -0.6 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `first_frame_of_controls_page` | instructions | 4,195,079 | 4,174,787 | -0.5 % |  |
| 2026-12-29T10:14:22Z | [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e) | `compile_controls_page` | allocations | 3,212 | 3,210 | -0.1 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `leave_and_come_back` | instructions | 113,471 | 113,835 | +0.3 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `slide_frame` | instructions | 3,059 | 3,066 | +0.2 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `color_code` | instructions | 92,505,101 | 91,530,116 | -1.1 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `text_change` | instructions | 68,410 | 68,918 | +0.7 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `dock_drop` | instructions | 2,106,050 | 2,119,740 | +0.7 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `dock_drag_step` | instructions | 548,737 | 550,222 | +0.3 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `dock_bar_step` | instructions | 8,704,776 | 8,782,482 | +0.9 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `splitter_drag_step` | instructions | 7,838,401 | 7,916,054 | +1.0 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `slider_drag_step` | instructions | 62,614 | 63,019 | +0.6 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `scroll_step` | instructions | 3,407,469 | 3,441,021 | +1.0 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `mouse_move` | instructions | 119,324 | 120,268 | +0.8 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `still_frame` | instructions | 2,504 | 2,512 | +0.3 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `draw_list_of_list_page` | instructions | 2,741,375 | 2,773,837 | +1.2 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `first_frame_of_list_page_again` | instructions | 8,487,830 | 8,545,484 | +0.7 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `first_frame_of_list_page` | instructions | 17,273,339 | 17,373,113 | +0.6 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `first_frame_of_controls_page` | instructions | 4,175,071 | 4,195,079 | +0.5 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `compile_controls_page` | instructions | 3,306,205 | 3,334,423 | +0.9 % |  |
| 2026-12-29T09:43:38Z | [d7278b9](https://github.com/nokola/storvald/commit/d7278b97880463521222e7886416eccc6ec4b1be) | `compile_controls_page` | allocations | 3,210 | 3,212 | +0.1 % |  |
