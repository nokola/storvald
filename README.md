# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-25T05:48:03Z, commit [fec9a70](https://github.com/nokola/storvald/commit/fec9a70849123867404e801cabb74218683224b8), rustc 1.101.0, machine `github-ubuntu26`. 517 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,280,325 | -0.0 % | 3,323 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 794,910 | +0.0 % | 250 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 184,528 | +0.0 % | 69 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,142,524 | +0.0 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,801,006 | +0.0 % | 2,563 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,162,750 | +0.0 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,789,860 | +0.0 % | 2,557 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,355,745 | +0.0 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,706,777 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,369 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 117,089 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,361,183 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 61,458 | +0.0 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,759,065 | +0.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,617,425 | +0.0 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 541,905 | +0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,227,839 | +0.0 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 67,014 | +0.0 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 125,439,004 | +0.0 % | 884 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 650,654 | +0.0 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 519,964 | +0.0 % | 52 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 197,881,204 | +0.0 % | 100 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 3,356,015,962 | +0.0 % | 3,581 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,224,236 | +0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 91,754,061 | +0.0 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 2,992 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 111,634 | +0.0 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-25T04:04:17Z | [8171feb](https://github.com/nokola/storvald/commit/8171febe7ac387ec80cd8e43e01ab2583aa1ec61) | `leave_and_come_back` | instructions | 111,954 | 111,634 | -0.3 % |  |
| 2026-12-25T04:04:17Z | [8171feb](https://github.com/nokola/storvald/commit/8171febe7ac387ec80cd8e43e01ab2583aa1ec61) | `slide_frame` | instructions | 2,999 | 2,992 | -0.2 % |  |
| 2026-12-25T04:04:17Z | [8171feb](https://github.com/nokola/storvald/commit/8171febe7ac387ec80cd8e43e01ab2583aa1ec61) | `color_code` | instructions | 91,547,492 | 91,823,754 | +0.3 % |  |
| 2026-12-25T04:04:17Z | [8171feb](https://github.com/nokola/storvald/commit/8171febe7ac387ec80cd8e43e01ab2583aa1ec61) | `open_code_page` | instructions | 125,660,974 | 125,278,534 | -0.3 % |  |
| 2026-12-25T04:04:17Z | [8171feb](https://github.com/nokola/storvald/commit/8171febe7ac387ec80cd8e43e01ab2583aa1ec61) | `dock_drag_step` | instructions | 546,719 | 541,905 | -0.9 % |  |
| 2026-12-25T04:04:17Z | [8171feb](https://github.com/nokola/storvald/commit/8171febe7ac387ec80cd8e43e01ab2583aa1ec61) | `open_list_page_again` | instructions | 1,784,782 | 1,789,847 | +0.3 % |  |
| 2026-12-24T23:49:16Z | [a878742](https://github.com/nokola/storvald/commit/a87874245e95cd8b5277611f7a6df2f6cbaa2b4a) | `leave_and_come_back` | instructions | 111,721 | 111,954 | +0.2 % |  |
| 2026-12-24T23:49:16Z | [a878742](https://github.com/nokola/storvald/commit/a87874245e95cd8b5277611f7a6df2f6cbaa2b4a) | `slide_frame` | instructions | 2,992 | 2,999 | +0.2 % |  |
| 2026-12-24T23:49:16Z | [a878742](https://github.com/nokola/storvald/commit/a87874245e95cd8b5277611f7a6df2f6cbaa2b4a) | `dock_drop` | instructions | 2,230,740 | 2,225,140 | -0.3 % |  |
| 2026-12-24T20:31:12Z | [3e17989](https://github.com/nokola/storvald/commit/3e17989ae28568fb99c1faadc0f5b87b865c2438) | `open_code_page` | instructions | 125,243,217 | 125,707,263 | +0.4 % |  |
| 2026-12-24T20:31:12Z | [3e17989](https://github.com/nokola/storvald/commit/3e17989ae28568fb99c1faadc0f5b87b865c2438) | `dock_drag_step` | instructions | 541,905 | 546,719 | +0.9 % |  |
| 2026-12-24T19:28:08Z | [a27a73a](https://github.com/nokola/storvald/commit/a27a73a7c580d2c37f3dc4f3c9d5a936378c9927) | `color_code` | instructions | 92,035,975 | 91,745,490 | -0.3 % |  |
| 2026-12-24T19:28:08Z | [a27a73a](https://github.com/nokola/storvald/commit/a27a73a7c580d2c37f3dc4f3c9d5a936378c9927) | `dock_drop` | instructions | 2,222,564 | 2,227,851 | +0.2 % |  |
| 2026-12-24T19:28:08Z | [a27a73a](https://github.com/nokola/storvald/commit/a27a73a7c580d2c37f3dc4f3c9d5a936378c9927) | `dock_drag_step` | instructions | 546,623 | 541,905 | -0.9 % |  |
| 2026-12-24T18:32:49Z | [1a8738d](https://github.com/nokola/storvald/commit/1a8738d97393da6197929aaa37b275dcd60de25c) | `slide_frame` | instructions | 3,001 | 2,992 | -0.3 % |  |
| 2026-12-24T18:32:49Z | [1a8738d](https://github.com/nokola/storvald/commit/1a8738d97393da6197929aaa37b275dcd60de25c) | `color_code` | instructions | 91,752,065 | 92,035,975 | +0.3 % |  |
| 2026-12-24T16:12:41Z | [e3087cb](https://github.com/nokola/storvald/commit/e3087cb39f1d60f83dcfd9b3b90f1e3829a72ceb) | `leave_and_come_back` | instructions | 112,030 | 111,674 | -0.3 % |  |
| 2026-12-24T16:12:41Z | [e3087cb](https://github.com/nokola/storvald/commit/e3087cb39f1d60f83dcfd9b3b90f1e3829a72ceb) | `dock_drop` | instructions | 2,239,408 | 2,222,472 | -0.8 % |  |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `leave_and_come_back` | instructions | 110,378 | 112,030 | +1.5 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `slide_frame` | instructions | 2,862 | 3,001 | +4.9 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `color_code` | instructions | 92,177,811 | 91,856,187 | -0.3 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `long_line_letter_typed` | instructions | 201,049,567 | 197,881,167 | -1.6 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `letter_typed` | instructions | 652,204 | 650,642 | -0.2 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `open_code_page` | instructions | 128,722,998 | 125,238,548 | -2.7 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `dock_drop` | instructions | 2,252,673 | 2,239,408 | -0.6 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `dock_drag_step` | instructions | 539,971 | 546,835 | +1.3 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `slider_drag_step` | instructions | 61,715 | 61,480 | -0.4 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `mouse_move` | instructions | 117,444 | 117,181 | -0.2 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `still_frame` | instructions | 2,239 | 2,371 | +5.9 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `open_list_page_again` | instructions | 1,796,473 | 1,786,866 | -0.5 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `open_list_page` | instructions | 1,810,226 | 1,800,602 | -0.5 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T14:38:35Z | [83ddd18](https://github.com/nokola/storvald/commit/83ddd18a04296eb4fcfe216ad8b17c501d6d5334) | `start_program` | instructions | 793,105 | 794,990 | +0.2 % | rustc 1.100.1 to 1.101.0 |
| 2026-12-24T10:29:10Z | [b801a23](https://github.com/nokola/storvald/commit/b801a23ce0372d4963d762a1a39de7e73e555b04) | `leave_and_come_back` | instructions | 110,803 | 110,378 | -0.4 % |  |
| 2026-12-24T10:29:10Z | [b801a23](https://github.com/nokola/storvald/commit/b801a23ce0372d4963d762a1a39de7e73e555b04) | `slide_frame` | instructions | 2,915 | 2,862 | -1.8 % |  |
| 2026-12-24T10:29:10Z | [b801a23](https://github.com/nokola/storvald/commit/b801a23ce0372d4963d762a1a39de7e73e555b04) | `color_code` | instructions | 91,825,939 | 92,177,811 | +0.4 % |  |
| 2026-12-24T10:29:10Z | [b801a23](https://github.com/nokola/storvald/commit/b801a23ce0372d4963d762a1a39de7e73e555b04) | `dock_drop` | instructions | 2,227,538 | 2,252,673 | +1.1 % |  |
| 2026-12-24T10:29:10Z | [b801a23](https://github.com/nokola/storvald/commit/b801a23ce0372d4963d762a1a39de7e73e555b04) | `still_frame` | instructions | 2,285 | 2,239 | -2.0 % |  |
| 2026-12-24T06:58:56Z | [ae6e01e](https://github.com/nokola/storvald/commit/ae6e01e856cf789f3430ffa1d1e8b0a42b1b67bb) | `color_code` | instructions | 92,050,956 | 91,825,939 | -0.2 % |  |
| 2026-12-24T06:58:56Z | [ae6e01e](https://github.com/nokola/storvald/commit/ae6e01e856cf789f3430ffa1d1e8b0a42b1b67bb) | `dock_drop` | instructions | 2,221,720 | 2,227,538 | +0.3 % |  |
| 2026-12-24T03:20:09Z | [02a5be9](https://github.com/nokola/storvald/commit/02a5be91e4d455703129eefc319ca1e7c5632e79) | `slide_frame` | instructions | 2,908 | 2,915 | +0.2 % |  |
| 2026-12-24T03:20:09Z | [02a5be9](https://github.com/nokola/storvald/commit/02a5be91e4d455703129eefc319ca1e7c5632e79) | `color_code` | instructions | 91,842,034 | 92,050,956 | +0.2 % |  |
| 2026-12-24T03:20:09Z | [02a5be9](https://github.com/nokola/storvald/commit/02a5be91e4d455703129eefc319ca1e7c5632e79) | `dock_drop` | instructions | 2,227,332 | 2,221,720 | -0.3 % |  |
| 2026-12-24T01:31:46Z | [90c154e](https://github.com/nokola/storvald/commit/90c154eed8b1d486a346791fd635af5ef7250e8a) | `dock_drop` | instructions | 2,221,723 | 2,227,332 | +0.3 % |  |
| 2026-12-24T01:31:46Z | [90c154e](https://github.com/nokola/storvald/commit/90c154eed8b1d486a346791fd635af5ef7250e8a) | `start_program` | allocations | 249 | 250 | +0.4 % |  |
| 2026-12-24T01:25:36Z | [a2a2040](https://github.com/nokola/storvald/commit/a2a20403b6616737f0cc79989e4549d62132dfb8) | `leave_and_come_back` | instructions | 110,083 | 110,968 | +0.8 % |  |
| 2026-12-24T01:25:36Z | [a2a2040](https://github.com/nokola/storvald/commit/a2a20403b6616737f0cc79989e4549d62132dfb8) | `slide_frame` | instructions | 2,867 | 2,913 | +1.6 % |  |
| 2026-12-24T01:25:36Z | [a2a2040](https://github.com/nokola/storvald/commit/a2a20403b6616737f0cc79989e4549d62132dfb8) | `open_code_page` | instructions | 128,375,910 | 128,684,089 | +0.2 % |  |
| 2026-12-24T01:25:36Z | [a2a2040](https://github.com/nokola/storvald/commit/a2a20403b6616737f0cc79989e4549d62132dfb8) | `still_frame` | instructions | 2,223 | 2,283 | +2.7 % |  |
| 2026-12-24T01:25:36Z | [a2a2040](https://github.com/nokola/storvald/commit/a2a20403b6616737f0cc79989e4549d62132dfb8) | `first_frame_of_list_page_again` | instructions | 8,370,436 | 8,344,659 | -0.3 % |  |
| 2026-12-23T10:28:33Z | [5dec340](https://github.com/nokola/storvald/commit/5dec34083dc4960bcfe355f03a489491d39e33ee) | `slide_frame` | instructions | 2,853 | 2,867 | +0.5 % |  |
| 2026-12-23T10:28:33Z | [5dec340](https://github.com/nokola/storvald/commit/5dec34083dc4960bcfe355f03a489491d39e33ee) | `dock_drop` | instructions | 2,227,245 | 2,221,645 | -0.3 % |  |
| 2026-12-23T09:47:04Z | [f46124a](https://github.com/nokola/storvald/commit/f46124ae6938384874e678e67edae9cd639ef542) | `color_code` | instructions | 92,388,252 | 91,892,486 | -0.5 % |  |
| 2026-12-23T09:47:04Z | [f46124a](https://github.com/nokola/storvald/commit/f46124ae6938384874e678e67edae9cd639ef542) | `dock_drop` | instructions | 2,221,603 | 2,227,245 | +0.3 % |  |
| 2026-12-23T09:18:58Z | [5593e0d](https://github.com/nokola/storvald/commit/5593e0df8def2142825ea827e775ee6bfdf08d0a) | `leave_and_come_back` | instructions | 110,923 | 110,083 | -0.8 % |  |
| 2026-12-23T09:18:58Z | [5593e0d](https://github.com/nokola/storvald/commit/5593e0df8def2142825ea827e775ee6bfdf08d0a) | `slide_frame` | instructions | 2,913 | 2,853 | -2.1 % |  |
| 2026-12-23T09:18:58Z | [5593e0d](https://github.com/nokola/storvald/commit/5593e0df8def2142825ea827e775ee6bfdf08d0a) | `color_code` | instructions | 91,789,804 | 92,388,252 | +0.7 % |  |
| 2026-12-23T09:18:58Z | [5593e0d](https://github.com/nokola/storvald/commit/5593e0df8def2142825ea827e775ee6bfdf08d0a) | `long_line_letter_typed` | instructions | 210,477,380 | 201,400,022 | -4.3 % |  |
| 2026-12-23T09:18:58Z | [5593e0d](https://github.com/nokola/storvald/commit/5593e0df8def2142825ea827e775ee6bfdf08d0a) | `open_code_page` | instructions | 136,994,002 | 128,299,595 | -6.3 % |  |
| 2026-12-23T09:18:58Z | [5593e0d](https://github.com/nokola/storvald/commit/5593e0df8def2142825ea827e775ee6bfdf08d0a) | `still_frame` | instructions | 2,283 | 2,223 | -2.6 % |  |
| 2026-12-23T08:44:21Z | [56bf2a0](https://github.com/nokola/storvald/commit/56bf2a0f235159272b7d9908d154c90b14bb5f47) | `leave_and_come_back` | instructions | 109,894 | 110,923 | +0.9 % |  |
