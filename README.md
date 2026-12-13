# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-13T00:36:47Z, commit [5176b98](https://github.com/nokola/storvald/commit/5176b98bb3ae917042c47c87def0900c8d76c87f), rustc 1.100.1, machine `github-ubuntu26`. 212 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 2,976,501 | +0.0 % | 3,263 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 713,428 | +0.0 % | 248 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 129,227 | +0.1 % | 68 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,128,786 | -0.0 % | 386 | 115 | 229 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,731,230 | -5.7 % | 2,561 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 16,906,885 | -0.0 % | 1,009 | 413 | 910 |
| `open_list_page_again` | same tap, at page's second open | 1,739,925 | -5.6 % | 2,556 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,127,051 | +0.0 % | 599 | 413 | 910 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,681,039 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 1,643 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 112,873 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,319,328 | -0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 61,901 | +0.1 % | 0 | 0 | 0 |
| `text_change` | code writes a new text to one label, and the frame after | 67,436 | +0.0 % | 3 | 0 | 2 |
| `slide_frame` | frame while the controls page slides in | 2,286 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 99,027 | +0.3 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-13T00:36:47Z | [5176b98](https://github.com/nokola/storvald/commit/5176b98bb3ae917042c47c87def0900c8d76c87f) | `leave_and_come_back` | instructions | 98,762 | 99,027 | +0.3 % |  |
| 2026-12-13T00:36:47Z | [5176b98](https://github.com/nokola/storvald/commit/5176b98bb3ae917042c47c87def0900c8d76c87f) | `open_list_page_again` | instructions | 1,843,035 | 1,739,925 | -5.6 % |  |
| 2026-12-13T00:36:47Z | [5176b98](https://github.com/nokola/storvald/commit/5176b98bb3ae917042c47c87def0900c8d76c87f) | `open_list_page` | instructions | 1,836,722 | 1,731,230 | -5.7 % |  |
| 2026-12-12T22:11:26Z | [0b76f48](https://github.com/nokola/storvald/commit/0b76f48aff6ebc64fc9b1365b4a43f62f430e9ea) | `open_list_page_again` | instructions | 1,834,209 | 1,843,035 | +0.5 % |  |
| 2026-12-12T22:11:26Z | [0b76f48](https://github.com/nokola/storvald/commit/0b76f48aff6ebc64fc9b1365b4a43f62f430e9ea) | `open_list_page` | instructions | 1,825,994 | 1,836,722 | +0.6 % |  |
| 2026-12-12T20:33:15Z | [48e6a0c](https://github.com/nokola/storvald/commit/48e6a0c3e890a1c7afbbfa1e4fd905cb36d68950) | `leave_and_come_back` | instructions | 99,036 | 98,768 | -0.3 % |  |
| 2026-12-12T20:33:15Z | [48e6a0c](https://github.com/nokola/storvald/commit/48e6a0c3e890a1c7afbbfa1e4fd905cb36d68950) | `slide_frame` | instructions | 2,293 | 2,286 | -0.3 % |  |
| 2026-12-12T20:33:15Z | [48e6a0c](https://github.com/nokola/storvald/commit/48e6a0c3e890a1c7afbbfa1e4fd905cb36d68950) | `open_list_page` | instructions | 1,829,736 | 1,825,994 | -0.2 % |  |
| 2026-12-12T20:33:15Z | [48e6a0c](https://github.com/nokola/storvald/commit/48e6a0c3e890a1c7afbbfa1e4fd905cb36d68950) | `compile_controls_page` | instructions | 2,974,478 | 2,980,484 | +0.2 % |  |
| 2026-12-12T19:53:28Z | [57d5d27](https://github.com/nokola/storvald/commit/57d5d2729afd3fa022f9c4768941a03f71fdc71e) | `leave_and_come_back` | instructions | 98,838 | 99,036 | +0.2 % |  |
| 2026-12-12T19:53:28Z | [57d5d27](https://github.com/nokola/storvald/commit/57d5d2729afd3fa022f9c4768941a03f71fdc71e) | `slide_frame` | instructions | 2,286 | 2,293 | +0.3 % |  |
| 2026-12-12T18:59:23Z | [732777c](https://github.com/nokola/storvald/commit/732777cd838d4e3f8ad8266a7c9dffc72381ab84) | `leave_and_come_back` | instructions | 99,506 | 98,811 | -0.7 % |  |
| 2026-12-12T18:59:23Z | [732777c](https://github.com/nokola/storvald/commit/732777cd838d4e3f8ad8266a7c9dffc72381ab84) | `slide_frame` | instructions | 2,293 | 2,286 | -0.3 % |  |
| 2026-12-12T18:59:23Z | [732777c](https://github.com/nokola/storvald/commit/732777cd838d4e3f8ad8266a7c9dffc72381ab84) | `open_list_page_again` | instructions | 1,844,369 | 1,836,052 | -0.5 % |  |
| 2026-12-12T18:59:23Z | [732777c](https://github.com/nokola/storvald/commit/732777cd838d4e3f8ad8266a7c9dffc72381ab84) | `open_list_page` | instructions | 1,833,454 | 1,826,289 | -0.4 % |  |
| 2026-12-12T14:08:30Z | [2480e57](https://github.com/nokola/storvald/commit/2480e578232313834b7e3ccc01d97c3173f3d7b9) | `leave_and_come_back` | instructions | 125,142 | 99,506 | -20.5 % |  |
| 2026-12-12T14:08:30Z | [2480e57](https://github.com/nokola/storvald/commit/2480e578232313834b7e3ccc01d97c3173f3d7b9) | `slide_frame` | instructions | 4,209 | 2,293 | -45.5 % |  |
| 2026-12-12T14:08:30Z | [2480e57](https://github.com/nokola/storvald/commit/2480e578232313834b7e3ccc01d97c3173f3d7b9) | `text_change` | instructions | 68,498 | 67,380 | -1.6 % |  |
| 2026-12-12T14:08:30Z | [2480e57](https://github.com/nokola/storvald/commit/2480e578232313834b7e3ccc01d97c3173f3d7b9) | `slider_drag_step` | instructions | 62,960 | 61,854 | -1.8 % |  |
| 2026-12-12T14:08:30Z | [2480e57](https://github.com/nokola/storvald/commit/2480e578232313834b7e3ccc01d97c3173f3d7b9) | `mouse_move` | instructions | 114,033 | 112,922 | -1.0 % |  |
| 2026-12-12T14:08:30Z | [2480e57](https://github.com/nokola/storvald/commit/2480e578232313834b7e3ccc01d97c3173f3d7b9) | `still_frame` | instructions | 3,569 | 1,643 | -54.0 % |  |
| 2026-12-12T14:08:30Z | [2480e57](https://github.com/nokola/storvald/commit/2480e578232313834b7e3ccc01d97c3173f3d7b9) | `open_list_page_again` | instructions | 1,837,200 | 1,844,369 | +0.4 % |  |
| 2026-12-12T14:08:30Z | [2480e57](https://github.com/nokola/storvald/commit/2480e578232313834b7e3ccc01d97c3173f3d7b9) | `open_list_page` | instructions | 1,826,316 | 1,833,454 | +0.4 % |  |
| 2026-12-12T12:49:42Z | [fd95f68](https://github.com/nokola/storvald/commit/fd95f68c0e271363c1feff903923dd6397a54052) | `leave_and_come_back` | instructions | 124,516 | 125,142 | +0.5 % |  |
| 2026-12-12T12:49:42Z | [fd95f68](https://github.com/nokola/storvald/commit/fd95f68c0e271363c1feff903923dd6397a54052) | `slide_frame` | instructions | 4,185 | 4,209 | +0.6 % |  |
| 2026-12-12T12:49:42Z | [fd95f68](https://github.com/nokola/storvald/commit/fd95f68c0e271363c1feff903923dd6397a54052) | `text_change` | instructions | 69,262 | 68,498 | -1.1 % |  |
| 2026-12-12T12:49:42Z | [fd95f68](https://github.com/nokola/storvald/commit/fd95f68c0e271363c1feff903923dd6397a54052) | `slider_drag_step` | instructions | 63,717 | 62,960 | -1.2 % |  |
| 2026-12-12T12:49:42Z | [fd95f68](https://github.com/nokola/storvald/commit/fd95f68c0e271363c1feff903923dd6397a54052) | `mouse_move` | instructions | 114,779 | 114,033 | -0.6 % |  |
| 2026-12-12T12:49:42Z | [fd95f68](https://github.com/nokola/storvald/commit/fd95f68c0e271363c1feff903923dd6397a54052) | `still_frame` | instructions | 3,545 | 3,569 | +0.7 % |  |
| 2026-12-12T12:49:42Z | [fd95f68](https://github.com/nokola/storvald/commit/fd95f68c0e271363c1feff903923dd6397a54052) | `compile_controls_page` | allocations | 3,255 | 3,263 | +0.2 % |  |
| 2026-12-12T12:13:48Z | [dcf016b](https://github.com/nokola/storvald/commit/dcf016b3fb5a41c4173d5ee1b643d7a4b93f142f) | `text_change` | instructions | 68,458 | 69,262 | +1.2 % |  |
| 2026-12-12T12:13:48Z | [dcf016b](https://github.com/nokola/storvald/commit/dcf016b3fb5a41c4173d5ee1b643d7a4b93f142f) | `slider_drag_step` | instructions | 62,912 | 63,717 | +1.3 % |  |
| 2026-12-12T12:13:48Z | [dcf016b](https://github.com/nokola/storvald/commit/dcf016b3fb5a41c4173d5ee1b643d7a4b93f142f) | `mouse_move` | instructions | 113,975 | 114,779 | +0.7 % |  |
| 2026-12-12T12:13:48Z | [dcf016b](https://github.com/nokola/storvald/commit/dcf016b3fb5a41c4173d5ee1b643d7a4b93f142f) | `compile_controls_page` | instructions | 3,237,511 | 2,974,194 | -8.1 % |  |
| 2026-12-12T12:13:48Z | [dcf016b](https://github.com/nokola/storvald/commit/dcf016b3fb5a41c4173d5ee1b643d7a4b93f142f) | `compile_controls_page` | allocations | 3,517 | 3,255 | -7.4 % |  |
| 2026-12-12T11:03:58Z | [958f2c5](https://github.com/nokola/storvald/commit/958f2c51f439421b0b55727b66ade54c8b9b573b) | `text_change` | instructions | 68,834 | 68,458 | -0.5 % |  |
| 2026-12-12T11:03:58Z | [958f2c5](https://github.com/nokola/storvald/commit/958f2c51f439421b0b55727b66ade54c8b9b573b) | `scroll_step` | instructions | 3,343,799 | 3,320,437 | -0.7 % |  |
| 2026-12-12T11:03:58Z | [958f2c5](https://github.com/nokola/storvald/commit/958f2c51f439421b0b55727b66ade54c8b9b573b) | `draw_list_of_list_page` | instructions | 2,704,080 | 2,680,719 | -0.9 % |  |
| 2026-12-12T11:03:58Z | [958f2c5](https://github.com/nokola/storvald/commit/958f2c51f439421b0b55727b66ade54c8b9b573b) | `first_frame_of_list_page_again` | instructions | 8,192,225 | 8,116,616 | -0.9 % |  |
| 2026-12-12T11:03:58Z | [958f2c5](https://github.com/nokola/storvald/commit/958f2c51f439421b0b55727b66ade54c8b9b573b) | `open_list_page_again` | instructions | 1,834,030 | 1,837,830 | +0.2 % |  |
| 2026-12-12T11:03:58Z | [958f2c5](https://github.com/nokola/storvald/commit/958f2c51f439421b0b55727b66ade54c8b9b573b) | `first_frame_of_list_page` | instructions | 16,968,336 | 16,890,723 | -0.5 % |  |
| 2026-12-12T11:03:58Z | [958f2c5](https://github.com/nokola/storvald/commit/958f2c51f439421b0b55727b66ade54c8b9b573b) | `first_frame_of_controls_page` | instructions | 4,148,359 | 4,123,615 | -0.6 % |  |
| 2026-12-12T11:03:58Z | [958f2c5](https://github.com/nokola/storvald/commit/958f2c51f439421b0b55727b66ade54c8b9b573b) | `compile_controls_page` | instructions | 3,218,394 | 3,237,511 | +0.6 % |  |
| 2026-12-12T10:37:23Z | [213f4da](https://github.com/nokola/storvald/commit/213f4dae6a82a8c50926c4fda06d979564bbc2a1) | `text_change` | instructions | 68,447 | 68,834 | +0.6 % |  |
| 2026-12-12T10:37:23Z | [213f4da](https://github.com/nokola/storvald/commit/213f4dae6a82a8c50926c4fda06d979564bbc2a1) | `scroll_step` | instructions | 3,319,858 | 3,343,799 | +0.7 % |  |
| 2026-12-12T10:37:23Z | [213f4da](https://github.com/nokola/storvald/commit/213f4dae6a82a8c50926c4fda06d979564bbc2a1) | `draw_list_of_list_page` | instructions | 2,680,116 | 2,704,080 | +0.9 % |  |
| 2026-12-12T10:37:23Z | [213f4da](https://github.com/nokola/storvald/commit/213f4dae6a82a8c50926c4fda06d979564bbc2a1) | `first_frame_of_list_page_again` | instructions | 8,116,134 | 8,192,225 | +0.9 % |  |
| 2026-12-12T10:37:23Z | [213f4da](https://github.com/nokola/storvald/commit/213f4dae6a82a8c50926c4fda06d979564bbc2a1) | `open_list_page_again` | instructions | 1,838,420 | 1,834,030 | -0.2 % |  |
| 2026-12-12T10:37:23Z | [213f4da](https://github.com/nokola/storvald/commit/213f4dae6a82a8c50926c4fda06d979564bbc2a1) | `first_frame_of_list_page` | instructions | 16,882,052 | 16,968,336 | +0.5 % |  |
| 2026-12-12T10:37:23Z | [213f4da](https://github.com/nokola/storvald/commit/213f4dae6a82a8c50926c4fda06d979564bbc2a1) | `first_frame_of_controls_page` | instructions | 4,119,828 | 4,148,359 | +0.7 % |  |
| 2026-12-12T10:37:23Z | [213f4da](https://github.com/nokola/storvald/commit/213f4dae6a82a8c50926c4fda06d979564bbc2a1) | `start_program` | instructions | 709,835 | 712,940 | +0.4 % |  |
| 2026-12-11T23:59:42Z | [6b206db](https://github.com/nokola/storvald/commit/6b206dbcf201eb5038e32a5b40ecc909d715c715) | `text_change` | instructions | 68,724 | 68,448 | -0.4 % |  |
| 2026-12-11T23:59:42Z | [6b206db](https://github.com/nokola/storvald/commit/6b206dbcf201eb5038e32a5b40ecc909d715c715) | `first_frame_of_list_page_again` | instructions | 8,180,700 | 8,116,516 | -0.8 % |  |
| 2026-12-11T23:59:42Z | [6b206db](https://github.com/nokola/storvald/commit/6b206dbcf201eb5038e32a5b40ecc909d715c715) | `first_frame_of_list_page` | instructions | 17,579,324 | 16,880,016 | -4.0 % |  |
| 2026-12-11T23:59:42Z | [6b206db](https://github.com/nokola/storvald/commit/6b206dbcf201eb5038e32a5b40ecc909d715c715) | `first_frame_of_controls_page` | instructions | 4,302,175 | 4,120,199 | -4.2 % |  |
| 2026-12-11T23:59:42Z | [6b206db](https://github.com/nokola/storvald/commit/6b206dbcf201eb5038e32a5b40ecc909d715c715) | `start_program` | instructions | 729,194 | 709,767 | -2.7 % |  |
| 2026-12-11T23:25:19Z | [2c51e17](https://github.com/nokola/storvald/commit/2c51e171e97c958db2d8737f86754ac6ed445a59) | `text_change` | instructions | 68,929 | 68,724 | -0.3 % |  |
| 2026-12-11T23:25:19Z | [2c51e17](https://github.com/nokola/storvald/commit/2c51e171e97c958db2d8737f86754ac6ed445a59) | `first_frame_of_list_page_again` | instructions | 8,221,565 | 8,180,700 | -0.5 % |  |
| 2026-12-11T23:25:19Z | [2c51e17](https://github.com/nokola/storvald/commit/2c51e171e97c958db2d8737f86754ac6ed445a59) | `first_frame_of_list_page` | instructions | 17,004,778 | 17,579,324 | +3.4 % |  |
| 2026-12-11T23:25:19Z | [2c51e17](https://github.com/nokola/storvald/commit/2c51e171e97c958db2d8737f86754ac6ed445a59) | `first_frame_of_controls_page` | instructions | 4,170,175 | 4,302,175 | +3.2 % |  |
