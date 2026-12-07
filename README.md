# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-07T04:43:19Z, commit [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303), rustc 1.100.1, machine `github-ubuntu26`. 118 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,213,524 | -0.0 % | 3,517 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 1,050,191 | -1.2 % | 246 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 127,483 | +0.4 % | 67 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,189,432 | -15.3 % | 386 | 115 | 229 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,828,507 | +0.2 % | 2,561 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,060,695 | -21.5 % | 1,009 | 413 | 910 |
| `open_list_page_again` | same tap, at page's second open | 1,833,682 | -0.3 % | 2,556 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,274,088 | -0.2 % | 599 | 413 | 910 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,706,929 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 3,522 | +1.3 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 114,537 | +0.1 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,354,171 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 63,752 | +0.3 % | 0 | 0 | 0 |
| `text_change` | code writes a new text to one label, and the frame after | 69,540 | +0.1 % | 3 | 0 | 2 |
| `slide_frame` | frame while the controls page slides in | 4,236 | +1.5 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 125,315 | +0.9 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `leave_and_come_back` | instructions | 124,232 | 125,315 | +0.9 % |  |
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `slide_frame` | instructions | 4,174 | 4,236 | +1.5 % |  |
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `slider_drag_step` | instructions | 63,590 | 63,752 | +0.3 % |  |
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `still_frame` | instructions | 3,477 | 3,522 | +1.3 % |  |
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `open_list_page_again` | instructions | 1,839,621 | 1,833,682 | -0.3 % |  |
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `first_frame_of_list_page` | instructions | 21,744,643 | 17,060,695 | -21.5 % |  |
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `first_frame_of_list_page` | allocations | 6,047 | 1,009 | -83.3 % |  |
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `open_list_page` | instructions | 1,824,093 | 1,828,507 | +0.2 % |  |
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `first_frame_of_controls_page` | instructions | 4,948,956 | 4,189,432 | -15.3 % |  |
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `first_frame_of_controls_page` | allocations | 1,664 | 386 | -76.8 % |  |
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `open_controls_page` | instructions | 126,998 | 127,483 | +0.4 % |  |
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `start_program` | instructions | 1,063,407 | 1,050,191 | -1.2 % |  |
| 2026-12-07T04:43:19Z | [f0178e4](https://github.com/nokola/storvald/commit/f0178e44f405f344dd4ffba010c762641b509303) | `start_program` | allocations | 341 | 246 | -27.9 % |  |
| 2026-12-05T07:57:37Z | [f59b311](https://github.com/nokola/storvald/commit/f59b311dfe02808994c3cd0d2eea70bc63ec9be5) | `slide_frame` | instructions | 4,164 | 4,174 | +0.2 % |  |
| 2026-12-05T07:43:28Z | [0baf431](https://github.com/nokola/storvald/commit/0baf431f825e1ef2ac13c70eaa6e287731c23386) | `compile_controls_page` | instructions | 3,203,843 | 3,212,819 | +0.3 % |  |
| 2026-12-04T13:46:14Z | [9940573](https://github.com/nokola/storvald/commit/994057370b7fa1717b804fb25d829d4d63c5ba21) | `open_list_page_again` | instructions | 1,845,158 | 1,841,197 | -0.2 % |  |
| 2026-12-04T13:46:14Z | [9940573](https://github.com/nokola/storvald/commit/994057370b7fa1717b804fb25d829d4d63c5ba21) | `open_list_page` | instructions | 1,828,954 | 1,825,272 | -0.2 % |  |
| 2026-12-04T02:48:11Z | [6aa0558](https://github.com/nokola/storvald/commit/6aa05588051f057a7abad0b8c61626bb01f32227) | `slide_frame` | instructions | 4,169 | 4,160 | -0.2 % |  |
| 2026-12-04T00:41:28Z | [50250e9](https://github.com/nokola/storvald/commit/50250e9ee219284191dbebb18e808cf0c424cefc) | `leave_and_come_back` | instructions | 123,853 | 124,102 | +0.2 % |  |
| 2026-12-04T00:41:28Z | [50250e9](https://github.com/nokola/storvald/commit/50250e9ee219284191dbebb18e808cf0c424cefc) | `slide_frame` | instructions | 4,146 | 4,169 | +0.6 % |  |
| 2026-12-04T00:41:28Z | [50250e9](https://github.com/nokola/storvald/commit/50250e9ee219284191dbebb18e808cf0c424cefc) | `still_frame` | instructions | 3,466 | 3,479 | +0.4 % |  |
| 2026-12-04T00:41:28Z | [50250e9](https://github.com/nokola/storvald/commit/50250e9ee219284191dbebb18e808cf0c424cefc) | `open_list_page` | instructions | 1,824,394 | 1,828,617 | +0.2 % |  |
| 2026-12-03T08:12:38Z | [aca58d5](https://github.com/nokola/storvald/commit/aca58d54970e0c57941a6f88d8b958c05ce4d154) | `slide_frame` | instructions | 4,123 | 4,149 | +0.6 % |  |
| 2026-12-03T08:12:38Z | [aca58d5](https://github.com/nokola/storvald/commit/aca58d54970e0c57941a6f88d8b958c05ce4d154) | `still_frame` | instructions | 3,451 | 3,469 | +0.5 % |  |
| 2026-12-03T08:12:38Z | [aca58d5](https://github.com/nokola/storvald/commit/aca58d54970e0c57941a6f88d8b958c05ce4d154) | `first_frame_of_list_page_again` | instructions | 8,312,143 | 8,290,062 | -0.3 % |  |
| 2026-12-03T08:12:38Z | [aca58d5](https://github.com/nokola/storvald/commit/aca58d54970e0c57941a6f88d8b958c05ce4d154) | `open_list_page_again` | instructions | 1,833,418 | 1,839,099 | +0.3 % |  |
| 2026-12-03T06:53:30Z | [6b3b56a](https://github.com/nokola/storvald/commit/6b3b56a67059a1eb9288f74376916d8123b44471) | `leave_and_come_back` | instructions | 122,439 | 123,721 | +1.0 % |  |
| 2026-12-03T06:53:30Z | [6b3b56a](https://github.com/nokola/storvald/commit/6b3b56a67059a1eb9288f74376916d8123b44471) | `slide_frame` | instructions | 4,048 | 4,123 | +1.9 % |  |
| 2026-12-03T06:53:30Z | [6b3b56a](https://github.com/nokola/storvald/commit/6b3b56a67059a1eb9288f74376916d8123b44471) | `still_frame` | instructions | 3,374 | 3,451 | +2.3 % |  |
| 2026-12-03T06:53:30Z | [6b3b56a](https://github.com/nokola/storvald/commit/6b3b56a67059a1eb9288f74376916d8123b44471) | `open_list_page_again` | instructions | 1,838,938 | 1,833,418 | -0.3 % |  |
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
