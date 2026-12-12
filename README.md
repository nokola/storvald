# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-12T12:13:48Z, commit [dcf016b](https://github.com/nokola/storvald/commit/dcf016b3fb5a41c4173d5ee1b643d7a4b93f142f), rustc 1.100.1, machine `github-ubuntu26`. 198 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 2,974,194 | -8.1 % | 3,255 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 712,689 | +0.1 % | 248 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 128,868 | +0.2 % | 68 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,125,203 | +0.0 % | 386 | 115 | 229 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,826,446 | -0.2 % | 2,561 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 16,898,005 | +0.0 % | 1,009 | 413 | 910 |
| `open_list_page_again` | same tap, at page's second open | 1,837,646 | -0.0 % | 2,556 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,120,525 | +0.0 % | 599 | 413 | 910 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,681,538 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 3,545 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 114,779 | +0.7 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,326,583 | +0.2 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 63,717 | +1.3 % | 0 | 0 | 0 |
| `text_change` | code writes a new text to one label, and the frame after | 69,262 | +1.2 % | 3 | 0 | 2 |
| `slide_frame` | frame while the controls page slides in | 4,185 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 124,516 | +0.1 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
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
| 2026-12-11T23:25:19Z | [2c51e17](https://github.com/nokola/storvald/commit/2c51e171e97c958db2d8737f86754ac6ed445a59) | `start_program` | instructions | 707,505 | 729,194 | +3.1 % |  |
| 2026-12-11T23:25:19Z | [2c51e17](https://github.com/nokola/storvald/commit/2c51e171e97c958db2d8737f86754ac6ed445a59) | `start_program` | allocations | 244 | 248 | +1.6 % |  |
| 2026-12-11T20:44:59Z | [c32c814](https://github.com/nokola/storvald/commit/c32c8146d7fd5937e30c7e4578cc06dd94e3d5aa) | `open_controls_page` | instructions | 129,038 | 128,719 | -0.2 % |  |
| 2026-12-11T20:20:32Z | [5ca2ac3](https://github.com/nokola/storvald/commit/5ca2ac30d630b0d7c6bfcc65f482789bcf1ae0b2) | `open_controls_page` | instructions | 128,674 | 129,038 | +0.3 % |  |
| 2026-12-11T20:04:06Z | [47dc499](https://github.com/nokola/storvald/commit/47dc4995dc21da49fe6b28ad785d256ba98b470a) | `open_list_page_again` | instructions | 1,839,264 | 1,835,205 | -0.2 % |  |
| 2026-12-11T20:04:06Z | [47dc499](https://github.com/nokola/storvald/commit/47dc4995dc21da49fe6b28ad785d256ba98b470a) | `open_list_page` | instructions | 1,830,741 | 1,826,586 | -0.2 % |  |
| 2026-12-10T22:27:13Z | [0bae873](https://github.com/nokola/storvald/commit/0bae873d11bce8fe2ffdd0d3634bdefb5ef91614) | `slider_drag_step` | instructions | 65,416 | 62,913 | -3.8 % |  |
| 2026-12-10T22:06:57Z | [34c2535](https://github.com/nokola/storvald/commit/34c2535993ed1230abdd7afb4c8008ca46951a77) | `slider_drag_step` | instructions | 62,902 | 65,416 | +4.0 % |  |
| 2026-12-10T22:06:57Z | [34c2535](https://github.com/nokola/storvald/commit/34c2535993ed1230abdd7afb4c8008ca46951a77) | `open_controls_page` | instructions | 127,547 | 128,671 | +0.9 % |  |
| 2026-12-09T22:32:00Z | [2ad49ce](https://github.com/nokola/storvald/commit/2ad49ceb3533bd373c62b59f99c6699160ff7631) | `first_frame_of_list_page` | instructions | 17,313,642 | 17,004,330 | -1.8 % |  |
| 2026-12-09T22:32:00Z | [2ad49ce](https://github.com/nokola/storvald/commit/2ad49ceb3533bd373c62b59f99c6699160ff7631) | `first_frame_of_controls_page` | instructions | 4,258,438 | 4,169,207 | -2.1 % |  |
| 2026-12-09T22:32:00Z | [2ad49ce](https://github.com/nokola/storvald/commit/2ad49ceb3533bd373c62b59f99c6699160ff7631) | `start_program` | instructions | 715,006 | 707,519 | -1.0 % |  |
| 2026-12-09T22:07:00Z | [1feda5a](https://github.com/nokola/storvald/commit/1feda5a3dafbe37249e89609421b66ff4bff925e) | `first_frame_of_list_page` | instructions | 17,010,394 | 17,313,642 | +1.8 % |  |
| 2026-12-09T22:07:00Z | [1feda5a](https://github.com/nokola/storvald/commit/1feda5a3dafbe37249e89609421b66ff4bff925e) | `first_frame_of_controls_page` | instructions | 4,171,763 | 4,258,438 | +2.1 % |  |
| 2026-12-09T22:07:00Z | [1feda5a](https://github.com/nokola/storvald/commit/1feda5a3dafbe37249e89609421b66ff4bff925e) | `start_program` | instructions | 707,699 | 715,006 | +1.0 % |  |
| 2026-12-09T07:19:29Z | [f0182e0](https://github.com/nokola/storvald/commit/f0182e0ddf971b03ca104975c79f187b60c3f15a) | `text_change` | instructions | 69,252 | 68,911 | -0.5 % |  |
| 2026-12-09T07:19:29Z | [f0182e0](https://github.com/nokola/storvald/commit/f0182e0ddf971b03ca104975c79f187b60c3f15a) | `first_frame_of_controls_page` | instructions | 4,185,892 | 4,171,770 | -0.3 % |  |
| 2026-12-09T07:05:13Z | [9e831b6](https://github.com/nokola/storvald/commit/9e831b67e1432dc0954fcbfbd33e8a6992abc89f) | `text_change` | instructions | 68,979 | 69,252 | +0.4 % |  |
| 2026-12-09T07:05:13Z | [9e831b6](https://github.com/nokola/storvald/commit/9e831b67e1432dc0954fcbfbd33e8a6992abc89f) | `first_frame_of_controls_page` | instructions | 4,173,657 | 4,185,892 | +0.3 % |  |
| 2026-12-09T01:02:32Z | [592b907](https://github.com/nokola/storvald/commit/592b907bb50965048cc07b6d2fca909c690af55e) | `slider_drag_step` | instructions | 63,085 | 62,943 | -0.2 % |  |
| 2026-12-09T01:02:32Z | [592b907](https://github.com/nokola/storvald/commit/592b907bb50965048cc07b6d2fca909c690af55e) | `scroll_step` | instructions | 3,335,031 | 3,323,400 | -0.3 % |  |
| 2026-12-09T01:02:32Z | [592b907](https://github.com/nokola/storvald/commit/592b907bb50965048cc07b6d2fca909c690af55e) | `mouse_move` | instructions | 114,372 | 113,836 | -0.5 % |  |
| 2026-12-09T01:02:32Z | [592b907](https://github.com/nokola/storvald/commit/592b907bb50965048cc07b6d2fca909c690af55e) | `draw_list_of_list_page` | instructions | 2,694,888 | 2,684,077 | -0.4 % |  |
| 2026-12-09T01:02:32Z | [592b907](https://github.com/nokola/storvald/commit/592b907bb50965048cc07b6d2fca909c690af55e) | `first_frame_of_list_page_again` | instructions | 8,256,348 | 8,223,858 | -0.4 % |  |
| 2026-12-09T00:54:20Z | [beabe49](https://github.com/nokola/storvald/commit/beabe4977cf6813bf73a02bce0199788bfce1e84) | `mouse_move` | instructions | 113,953 | 114,372 | +0.4 % |  |
| 2026-12-09T00:54:20Z | [beabe49](https://github.com/nokola/storvald/commit/beabe4977cf6813bf73a02bce0199788bfce1e84) | `first_frame_of_list_page_again` | instructions | 8,231,394 | 8,256,348 | +0.3 % |  |
| 2026-12-09T00:36:09Z | [2629e5e](https://github.com/nokola/storvald/commit/2629e5e05067b6ab7ca47291429559780f7ed2aa) | `text_change` | instructions | 69,564 | 69,013 | -0.8 % |  |
| 2026-12-09T00:36:09Z | [2629e5e](https://github.com/nokola/storvald/commit/2629e5e05067b6ab7ca47291429559780f7ed2aa) | `slider_drag_step` | instructions | 63,493 | 63,000 | -0.8 % |  |
| 2026-12-09T00:36:09Z | [2629e5e](https://github.com/nokola/storvald/commit/2629e5e05067b6ab7ca47291429559780f7ed2aa) | `mouse_move` | instructions | 114,536 | 113,953 | -0.5 % |  |
| 2026-12-09T00:36:09Z | [2629e5e](https://github.com/nokola/storvald/commit/2629e5e05067b6ab7ca47291429559780f7ed2aa) | `open_list_page_again` | instructions | 1,837,910 | 1,833,436 | -0.2 % |  |
