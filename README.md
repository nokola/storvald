# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-29T10:14:22Z, commit [a9095d8](https://github.com/nokola/storvald/commit/a9095d834972303b80da8c67f5200a2df39ac08e), rustc 1.101.0, machine `github-ubuntu26`. 670 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,333,760 | +0.1 % | 3,210 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 812,977 | -0.2 % | 249 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 146,508 | -0.1 % | 48 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,174,787 | -0.5 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,801,303 | +0.1 % | 2,545 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,272,271 | -0.6 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,785,443 | -0.0 % | 2,539 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,461,039 | -1.0 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,741,138 | -1.2 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,512 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 119,248 | -0.8 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,404,578 | -1.1 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 62,589 | -0.7 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,838,821 | -1.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,700,000 | -0.9 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 545,652 | -0.8 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,106,063 | -0.6 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 68,423 | -0.7 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 127,438,083 | -0.0 % | 884 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 652,953 | -0.0 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 521,360 | -0.0 % | 52 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 198,098,145 | -0.0 % | 100 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 3,373,524,817 | -0.0 % | 3,581 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,256,656 | +0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 92,025,350 | +0.4 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 3,066 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 113,547 | -0.3 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 % (1 % for `color_code` and `open_code_page`), an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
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
| 2026-12-29T09:09:19Z | [877be0c](https://github.com/nokola/storvald/commit/877be0cc7edf0b8acc771592afc930193f2e8e52) | `slide_frame` | instructions | 3,068 | 3,059 | -0.3 % |  |
| 2026-12-29T09:09:19Z | [877be0c](https://github.com/nokola/storvald/commit/877be0cc7edf0b8acc771592afc930193f2e8e52) | `still_frame` | instructions | 2,513 | 2,504 | -0.4 % |  |
| 2026-12-29T08:03:03Z | [47b59bf](https://github.com/nokola/storvald/commit/47b59bf97ac91802b67431005f20761e7c822bbb) | `leave_and_come_back` | instructions | 113,260 | 113,598 | +0.3 % |  |
| 2026-12-29T08:03:03Z | [47b59bf](https://github.com/nokola/storvald/commit/47b59bf97ac91802b67431005f20761e7c822bbb) | `slide_frame` | instructions | 3,051 | 3,068 | +0.6 % |  |
| 2026-12-29T08:03:03Z | [47b59bf](https://github.com/nokola/storvald/commit/47b59bf97ac91802b67431005f20761e7c822bbb) | `still_frame` | instructions | 2,497 | 2,513 | +0.6 % |  |
| 2026-12-28T17:31:57Z | [2f652e0](https://github.com/nokola/storvald/commit/2f652e0d473632725f9d9f6ed87b73c059de87f8) | `start_program` | instructions | 820,302 | 811,722 | -1.0 % |  |
| 2026-12-28T02:59:20Z | [9c28729](https://github.com/nokola/storvald/commit/9c28729f172eb1ad4e18b79b9840410f5969ec9e) | `open_controls_page` | instructions | 148,453 | 146,634 | -1.2 % |  |
| 2026-12-28T02:31:11Z | [feb874f](https://github.com/nokola/storvald/commit/feb874f24813083d56de083eb4609a1c9be0e75c) | `text_change` | instructions | 69,650 | 68,403 | -1.8 % |  |
| 2026-12-28T02:31:11Z | [feb874f](https://github.com/nokola/storvald/commit/feb874f24813083d56de083eb4609a1c9be0e75c) | `dock_drop` | instructions | 2,111,015 | 2,105,810 | -0.2 % |  |
| 2026-12-28T02:31:11Z | [feb874f](https://github.com/nokola/storvald/commit/feb874f24813083d56de083eb4609a1c9be0e75c) | `dock_bar_step` | instructions | 8,805,862 | 8,702,291 | -1.2 % |  |
| 2026-12-28T02:31:11Z | [feb874f](https://github.com/nokola/storvald/commit/feb874f24813083d56de083eb4609a1c9be0e75c) | `splitter_drag_step` | instructions | 7,938,152 | 7,840,059 | -1.2 % |  |
| 2026-12-28T02:31:11Z | [feb874f](https://github.com/nokola/storvald/commit/feb874f24813083d56de083eb4609a1c9be0e75c) | `slider_drag_step` | instructions | 63,793 | 62,581 | -1.9 % |  |
| 2026-12-28T02:31:11Z | [feb874f](https://github.com/nokola/storvald/commit/feb874f24813083d56de083eb4609a1c9be0e75c) | `scroll_step` | instructions | 3,505,163 | 3,407,463 | -2.8 % |  |
| 2026-12-28T02:31:11Z | [feb874f](https://github.com/nokola/storvald/commit/feb874f24813083d56de083eb4609a1c9be0e75c) | `mouse_move` | instructions | 120,933 | 119,303 | -1.3 % |  |
| 2026-12-28T02:31:11Z | [feb874f](https://github.com/nokola/storvald/commit/feb874f24813083d56de083eb4609a1c9be0e75c) | `draw_list_of_list_page` | instructions | 2,839,851 | 2,741,136 | -3.5 % |  |
| 2026-12-28T02:31:11Z | [feb874f](https://github.com/nokola/storvald/commit/feb874f24813083d56de083eb4609a1c9be0e75c) | `first_frame_of_list_page_again` | instructions | 8,583,249 | 8,485,549 | -1.1 % |  |
| 2026-12-28T02:31:11Z | [feb874f](https://github.com/nokola/storvald/commit/feb874f24813083d56de083eb4609a1c9be0e75c) | `first_frame_of_list_page` | instructions | 17,372,527 | 17,274,827 | -0.6 % |  |
| 2026-12-28T02:31:11Z | [feb874f](https://github.com/nokola/storvald/commit/feb874f24813083d56de083eb4609a1c9be0e75c) | `first_frame_of_controls_page` | instructions | 4,202,385 | 4,174,895 | -0.7 % |  |
| 2026-12-28T02:31:11Z | [feb874f](https://github.com/nokola/storvald/commit/feb874f24813083d56de083eb4609a1c9be0e75c) | `open_controls_page` | instructions | 147,175 | 148,453 | +0.9 % |  |
| 2026-12-28T02:01:17Z | [6a70e59](https://github.com/nokola/storvald/commit/6a70e59bc777c776243cdf8f528959339790d67a) | `text_change` | instructions | 68,327 | 69,650 | +1.9 % |  |
| 2026-12-28T02:01:17Z | [6a70e59](https://github.com/nokola/storvald/commit/6a70e59bc777c776243cdf8f528959339790d67a) | `dock_drop` | instructions | 2,104,962 | 2,111,015 | +0.3 % |  |
| 2026-12-28T02:01:17Z | [6a70e59](https://github.com/nokola/storvald/commit/6a70e59bc777c776243cdf8f528959339790d67a) | `dock_bar_step` | instructions | 8,697,189 | 8,805,862 | +1.2 % |  |
| 2026-12-28T02:01:17Z | [6a70e59](https://github.com/nokola/storvald/commit/6a70e59bc777c776243cdf8f528959339790d67a) | `splitter_drag_step` | instructions | 7,835,257 | 7,938,152 | +1.3 % |  |
| 2026-12-28T02:01:17Z | [6a70e59](https://github.com/nokola/storvald/commit/6a70e59bc777c776243cdf8f528959339790d67a) | `slider_drag_step` | instructions | 62,553 | 63,793 | +2.0 % |  |
| 2026-12-28T02:01:17Z | [6a70e59](https://github.com/nokola/storvald/commit/6a70e59bc777c776243cdf8f528959339790d67a) | `scroll_step` | instructions | 3,402,561 | 3,505,163 | +3.0 % |  |
| 2026-12-28T02:01:17Z | [6a70e59](https://github.com/nokola/storvald/commit/6a70e59bc777c776243cdf8f528959339790d67a) | `mouse_move` | instructions | 119,207 | 120,933 | +1.4 % |  |
| 2026-12-28T02:01:17Z | [6a70e59](https://github.com/nokola/storvald/commit/6a70e59bc777c776243cdf8f528959339790d67a) | `draw_list_of_list_page` | instructions | 2,736,848 | 2,839,851 | +3.8 % |  |
| 2026-12-28T02:01:17Z | [6a70e59](https://github.com/nokola/storvald/commit/6a70e59bc777c776243cdf8f528959339790d67a) | `first_frame_of_list_page_again` | instructions | 8,480,754 | 8,583,249 | +1.2 % |  |
