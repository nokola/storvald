# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-03T05:06:29Z, commit [4bba373](https://github.com/nokola/storvald/commit/4bba373c62e12b2aae0dd174b6711989404e8b52), rustc 1.100.1, machine `github-ubuntu26`. 87 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,203,238 | +0.0 % | 3,517 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 1,063,205 | +0.0 % | 341 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 126,507 | +0.0 % | 67 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,949,599 | +0.0 % | 1,664 | 115 | 229 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,824,981 | +0.0 % | 2,561 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 21,740,924 | -0.0 % | 6,047 | 413 | 910 |
| `open_list_page_again` | same tap, at page's second open | 1,838,938 | +0.0 % | 2,556 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,313,964 | -0.0 % | 599 | 413 | 910 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,706,929 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 3,374 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 114,339 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,353,979 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 63,435 | -0.0 % | 0 | 0 | 0 |
| `text_change` | code writes a new text to one label, and the frame after | 69,331 | +0.0 % | 3 | 0 | 2 |
| `slide_frame` | frame while the controls page slides in | 4,048 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 122,439 | +0.0 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-02T23:08:19Z | [4bba373](https://github.com/nokola/storvald/commit/4bba373c62e12b2aae0dd174b6711989404e8b52) | `still_frame` | instructions | 3,363 | 3,374 | +0.3 % |  |
| 2026-12-02T23:08:19Z | [4bba373](https://github.com/nokola/storvald/commit/4bba373c62e12b2aae0dd174b6711989404e8b52) | `open_list_page_again` | instructions | 1,834,194 | 1,838,938 | +0.3 % |  |
| 2026-12-02T18:20:58Z | [7249fc2](https://github.com/nokola/storvald/commit/7249fc2e72ec26a938628961e50c29a82328faa5) | `leave_and_come_back` | instructions | 121,797 | 122,201 | +0.3 % |  |
| 2026-12-01T23:36:37Z | [5efb569](https://github.com/nokola/storvald/commit/5efb569f8801ed4e4dd2017ec69e83166e1ad2fd) | `slide_frame` | instructions | 4,022 | 4,037 | +0.4 % |  |
| 2026-12-01T23:36:37Z | [5efb569](https://github.com/nokola/storvald/commit/5efb569f8801ed4e4dd2017ec69e83166e1ad2fd) | `slider_drag_step` | instructions | 63,250 | 63,431 | +0.3 % |  |
| 2026-12-01T23:36:37Z | [5efb569](https://github.com/nokola/storvald/commit/5efb569f8801ed4e4dd2017ec69e83166e1ad2fd) | `open_list_page_again` | instructions | 1,854,603 | 1,832,685 | -1.2 % |  |
| 2026-12-01T23:36:37Z | [5efb569](https://github.com/nokola/storvald/commit/5efb569f8801ed4e4dd2017ec69e83166e1ad2fd) | `open_list_page` | instructions | 1,841,035 | 1,823,207 | -1.0 % |  |
| 2026-12-01T09:06:50Z | [3ef4f77](https://github.com/nokola/storvald/commit/3ef4f7718acd85c484265390ff668379b43f8618) | `leave_and_come_back` | instructions | 120,679 | 121,932 | +1.0 % |  |
| 2026-12-01T09:06:50Z | [3ef4f77](https://github.com/nokola/storvald/commit/3ef4f7718acd85c484265390ff668379b43f8618) | `slide_frame` | instructions | 3,946 | 4,022 | +1.9 % |  |
| 2026-12-01T09:06:50Z | [3ef4f77](https://github.com/nokola/storvald/commit/3ef4f7718acd85c484265390ff668379b43f8618) | `slider_drag_step` | instructions | 63,092 | 63,250 | +0.3 % |  |
| 2026-12-01T09:06:50Z | [3ef4f77](https://github.com/nokola/storvald/commit/3ef4f7718acd85c484265390ff668379b43f8618) | `still_frame` | instructions | 3,309 | 3,356 | +1.4 % |  |
| 2026-12-01T09:06:50Z | [3ef4f77](https://github.com/nokola/storvald/commit/3ef4f7718acd85c484265390ff668379b43f8618) | `open_list_page_again` | instructions | 1,837,899 | 1,854,603 | +0.9 % |  |
| 2026-12-01T09:06:50Z | [3ef4f77](https://github.com/nokola/storvald/commit/3ef4f7718acd85c484265390ff668379b43f8618) | `open_list_page` | instructions | 1,824,153 | 1,841,035 | +0.9 % |  |
| 2026-11-30T23:02:28Z | [9605eb7](https://github.com/nokola/storvald/commit/9605eb75eb3f0f3bd7e0a6289251a7a00a53978b) | `leave_and_come_back` | instructions | 118,939 | 120,765 | +1.5 % |  |
| 2026-11-30T23:02:28Z | [9605eb7](https://github.com/nokola/storvald/commit/9605eb75eb3f0f3bd7e0a6289251a7a00a53978b) | `slide_frame` | instructions | 3,818 | 3,952 | +3.5 % |  |
| 2026-11-30T23:02:28Z | [9605eb7](https://github.com/nokola/storvald/commit/9605eb75eb3f0f3bd7e0a6289251a7a00a53978b) | `slider_drag_step` | instructions | 62,952 | 63,103 | +0.2 % |  |
| 2026-11-30T23:02:28Z | [9605eb7](https://github.com/nokola/storvald/commit/9605eb75eb3f0f3bd7e0a6289251a7a00a53978b) | `still_frame` | instructions | 3,171 | 3,308 | +4.3 % |  |
| 2026-11-30T23:02:28Z | [9605eb7](https://github.com/nokola/storvald/commit/9605eb75eb3f0f3bd7e0a6289251a7a00a53978b) | `first_frame_of_list_page_again` | instructions | 8,287,255 | 8,311,854 | +0.3 % |  |
| 2026-11-30T23:02:28Z | [9605eb7](https://github.com/nokola/storvald/commit/9605eb75eb3f0f3bd7e0a6289251a7a00a53978b) | `open_controls_page` | instructions | 125,666 | 126,255 | +0.5 % |  |
| 2026-11-30T19:15:25Z | [ae3ad2b](https://github.com/nokola/storvald/commit/ae3ad2b009d62148561b54e0a23e23f8ef31d93d) | `first_frame_of_list_page_again` | instructions | 8,259,606 | 8,287,255 | +0.3 % |  |
| 2026-11-30T19:15:25Z | [ae3ad2b](https://github.com/nokola/storvald/commit/ae3ad2b009d62148561b54e0a23e23f8ef31d93d) | `compile_controls_page` | instructions | 3,168,879 | 3,199,773 | +1.0 % |  |
| 2026-11-30T00:52:04Z | [5100a04](https://github.com/nokola/storvald/commit/5100a04efaaec721fecfaeb8d2d2bb353be12057) | `slide_frame` | instructions | 3,809 | 3,820 | +0.3 % |  |
| 2026-11-29T23:30:34Z | [c7f0ce3](https://github.com/nokola/storvald/commit/c7f0ce39517fd32c26c1aba24ead2b08368ee922) | `slide_frame` | instructions | 3,820 | 3,809 | -0.3 % |  |
| 2026-11-29T23:30:34Z | [c7f0ce3](https://github.com/nokola/storvald/commit/c7f0ce39517fd32c26c1aba24ead2b08368ee922) | `open_list_page_again` | instructions | 1,829,521 | 1,836,117 | +0.4 % |  |
| 2026-11-29T23:30:34Z | [c7f0ce3](https://github.com/nokola/storvald/commit/c7f0ce39517fd32c26c1aba24ead2b08368ee922) | `open_list_page` | instructions | 1,818,098 | 1,824,616 | +0.4 % |  |
| 2026-11-29T22:42:32Z | [ab6cd02](https://github.com/nokola/storvald/commit/ab6cd02bc799e9fabb6d33d834379e4346d30c6b) | `leave_and_come_back` | instructions | 118,490 | 118,823 | +0.3 % |  |
| 2026-11-29T22:42:32Z | [ab6cd02](https://github.com/nokola/storvald/commit/ab6cd02bc799e9fabb6d33d834379e4346d30c6b) | `open_list_page_again` | instructions | 1,836,581 | 1,829,521 | -0.4 % |  |
| 2026-11-29T19:43:40Z | [30c9f4f](https://github.com/nokola/storvald/commit/30c9f4f5c057d56d5598db3134807f5964c61816) | `open_list_page` | instructions | 1,825,669 | 1,821,728 | -0.2 % |  |
| 2026-11-29T17:59:55Z | [ffc088a](https://github.com/nokola/storvald/commit/ffc088ae47fde704db5f7e36deaf2e1184bb2fe4) | `slide_frame` | instructions | 3,811 | 3,820 | +0.2 % |  |
| 2026-11-29T17:59:55Z | [ffc088a](https://github.com/nokola/storvald/commit/ffc088ae47fde704db5f7e36deaf2e1184bb2fe4) | `open_list_page_again` | instructions | 1,833,006 | 1,839,838 | +0.4 % |  |
| 2026-11-29T17:59:55Z | [ffc088a](https://github.com/nokola/storvald/commit/ffc088ae47fde704db5f7e36deaf2e1184bb2fe4) | `open_list_page` | instructions | 1,819,287 | 1,825,669 | +0.4 % |  |
| 2026-11-28T22:29:13Z | [e33d4d9](https://github.com/nokola/storvald/commit/e33d4d9658b7e7479ae108c3564c2917e9ddefb8) | `slide_frame` | instructions | 3,809 | 3,819 | +0.3 % |  |
| 2026-11-28T22:00:03Z | [4cda2c5](https://github.com/nokola/storvald/commit/4cda2c56ac1f024bb670ebd39b325dd8559d997d) | `leave_and_come_back` | instructions | 118,935 | 118,438 | -0.4 % |  |
| 2026-11-28T22:00:03Z | [4cda2c5](https://github.com/nokola/storvald/commit/4cda2c56ac1f024bb670ebd39b325dd8559d997d) | `slide_frame` | instructions | 3,819 | 3,809 | -0.3 % |  |
| 2026-11-28T22:00:03Z | [4cda2c5](https://github.com/nokola/storvald/commit/4cda2c56ac1f024bb670ebd39b325dd8559d997d) | `open_list_page_again` | instructions | 1,831,217 | 1,836,079 | +0.3 % |  |
| 2026-11-28T18:03:11Z | [459a4e2](https://github.com/nokola/storvald/commit/459a4e2ecd8fae7f48a488f02fb10bb136742ae3) | `open_list_page_again` | instructions | 1,826,069 | 1,831,217 | +0.3 % |  |
| 2026-11-28T18:03:11Z | [459a4e2](https://github.com/nokola/storvald/commit/459a4e2ecd8fae7f48a488f02fb10bb136742ae3) | `open_list_page` | instructions | 1,815,297 | 1,819,137 | +0.2 % |  |
| 2026-11-28T18:03:11Z | [459a4e2](https://github.com/nokola/storvald/commit/459a4e2ecd8fae7f48a488f02fb10bb136742ae3) | `open_controls_page` | instructions | 121,232 | 125,369 | +3.4 % |  |
| 2026-11-28T17:41:30Z | [dde35db](https://github.com/nokola/storvald/commit/dde35db7ddf8c96b4ccda9a1d303610c69bbe803) | `slide_frame` | instructions | 3,816 | 3,826 | +0.3 % |  |
| 2026-11-27T02:15:38Z | [c521c0c](https://github.com/nokola/storvald/commit/c521c0c4d4c5de7c5b383d6884a186eb15c6a1d9) | `start_program` | instructions | 1,177,330 | 1,062,111 | -9.8 % |  |
| 2026-11-27T02:15:38Z | [c521c0c](https://github.com/nokola/storvald/commit/c521c0c4d4c5de7c5b383d6884a186eb15c6a1d9) | `start_program` | allocations | 343 | 341 | -0.6 % |  |
| 2026-11-26T22:01:14Z | [cf3dc54](https://github.com/nokola/storvald/commit/cf3dc5434b6c5189f0af76af7dc64c88e2ce02e9) | `first_frame_of_list_page` | instructions | 21,551,969 | 21,704,622 | +0.7 % |  |
| 2026-11-26T22:01:14Z | [cf3dc54](https://github.com/nokola/storvald/commit/cf3dc5434b6c5189f0af76af7dc64c88e2ce02e9) | `first_frame_of_controls_page` | instructions | 4,905,233 | 4,942,394 | +0.8 % |  |
| 2026-11-26T22:01:14Z | [cf3dc54](https://github.com/nokola/storvald/commit/cf3dc5434b6c5189f0af76af7dc64c88e2ce02e9) | `start_program` | instructions | 1,173,952 | 1,177,323 | +0.3 % |  |
| 2026-11-25T23:55:06Z | [a44cc70](https://github.com/nokola/storvald/commit/a44cc70e3422e9e45ecf394c4f8f66508e4952a4) | `leave_and_come_back` | instructions | 118,359 | 118,893 | +0.5 % |  |
| 2026-11-25T23:55:06Z | [a44cc70](https://github.com/nokola/storvald/commit/a44cc70e3422e9e45ecf394c4f8f66508e4952a4) | `slide_frame` | instructions | 3,805 | 3,820 | +0.4 % |  |
| 2026-11-25T23:55:06Z | [a44cc70](https://github.com/nokola/storvald/commit/a44cc70e3422e9e45ecf394c4f8f66508e4952a4) | `text_change` | instructions | 68,762 | 68,975 | +0.3 % |  |
| 2026-11-25T23:55:06Z | [a44cc70](https://github.com/nokola/storvald/commit/a44cc70e3422e9e45ecf394c4f8f66508e4952a4) | `slider_drag_step` | instructions | 62,701 | 62,928 | +0.4 % |  |
| 2026-11-25T23:55:06Z | [a44cc70](https://github.com/nokola/storvald/commit/a44cc70e3422e9e45ecf394c4f8f66508e4952a4) | `open_list_page_again` | instructions | 1,835,005 | 1,826,878 | -0.4 % |  |
| 2026-11-25T23:55:06Z | [a44cc70](https://github.com/nokola/storvald/commit/a44cc70e3422e9e45ecf394c4f8f66508e4952a4) | `open_list_page` | instructions | 1,820,684 | 1,813,445 | -0.4 % |  |
| 2026-11-25T18:13:38Z | [2e6144f](https://github.com/nokola/storvald/commit/2e6144f143345584c7a1feddf2c0468edf3fe383) | `open_list_page_again` | instructions | 1,830,203 | 1,834,238 | +0.2 % |  |
| 2026-11-25T07:28:10Z | [04d7382](https://github.com/nokola/storvald/commit/04d73820d21b5359de763aefbc5b47e6bfe5669b) | `slide_frame` | instructions | 3,819 | 3,804 | -0.4 % |  |
| 2026-11-25T07:28:10Z | [04d7382](https://github.com/nokola/storvald/commit/04d73820d21b5359de763aefbc5b47e6bfe5669b) | `open_list_page_again` | instructions | 1,826,415 | 1,830,203 | +0.2 % |  |
| 2026-11-25T07:28:10Z | [04d7382](https://github.com/nokola/storvald/commit/04d73820d21b5359de763aefbc5b47e6bfe5669b) | `open_list_page` | instructions | 1,813,840 | 1,818,801 | +0.3 % |  |
| 2026-11-25T04:57:50Z | [38ccb85](https://github.com/nokola/storvald/commit/38ccb856e36a4426111a6a674dc986d15677af86) | `leave_and_come_back` | instructions | 117,702 | 118,464 | +0.6 % |  |
| 2026-11-25T04:57:50Z | [38ccb85](https://github.com/nokola/storvald/commit/38ccb856e36a4426111a6a674dc986d15677af86) | `slide_frame` | instructions | 3,801 | 3,819 | +0.5 % |  |
| 2026-11-25T04:57:50Z | [38ccb85](https://github.com/nokola/storvald/commit/38ccb856e36a4426111a6a674dc986d15677af86) | `mouse_move` | instructions | 112,639 | 113,522 | +0.8 % |  |
| 2026-11-25T04:57:50Z | [38ccb85](https://github.com/nokola/storvald/commit/38ccb856e36a4426111a6a674dc986d15677af86) | `open_list_page_again` | instructions | 1,821,614 | 1,826,415 | +0.3 % |  |
| 2026-11-25T04:57:50Z | [38ccb85](https://github.com/nokola/storvald/commit/38ccb856e36a4426111a6a674dc986d15677af86) | `open_controls_page` | instructions | 120,775 | 121,083 | +0.3 % |  |
| 2026-11-25T04:57:50Z | [38ccb85](https://github.com/nokola/storvald/commit/38ccb856e36a4426111a6a674dc986d15677af86) | `compile_controls_page` | instructions | 3,152,327 | 3,164,384 | +0.4 % |  |
