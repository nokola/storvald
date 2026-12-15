# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-15T09:28:06Z, commit [ce385a4](https://github.com/nokola/storvald/commit/ce385a44459e5e84fdeeb348161db06f548ff2b0), rustc 1.100.1, machine `github-ubuntu26`. 261 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,054,342 | +0.0 % | 3,290 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 716,307 | +0.1 % | 248 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 132,127 | +0.4 % | 68 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,292,217 | +0.0 % | 386 | 115 | 253 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,734,968 | -0.0 % | 2,561 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,469,407 | +0.0 % | 1,009 | 413 | 910 |
| `open_list_page_again` | same tap, at page's second open | 1,742,299 | -0.0 % | 2,556 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,681,564 | +0.1 % | 599 | 413 | 910 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,689,245 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 1,653 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 112,122 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,327,134 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 60,883 | +0.0 % | 0 | 0 | 0 |
| `text_change` | code writes a new text to one label, and the frame after | 66,695 | +0.0 % | 3 | 0 | 2 |
| `slide_frame` | frame while the controls page slides in | 2,305 | +0.3 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 100,361 | +0.4 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-15T09:28:06Z | [ce385a4](https://github.com/nokola/storvald/commit/ce385a44459e5e84fdeeb348161db06f548ff2b0) | `leave_and_come_back` | instructions | 99,945 | 100,361 | +0.4 % |  |
| 2026-12-15T09:28:06Z | [ce385a4](https://github.com/nokola/storvald/commit/ce385a44459e5e84fdeeb348161db06f548ff2b0) | `slide_frame` | instructions | 2,298 | 2,305 | +0.3 % |  |
| 2026-12-15T09:28:06Z | [ce385a4](https://github.com/nokola/storvald/commit/ce385a44459e5e84fdeeb348161db06f548ff2b0) | `open_controls_page` | instructions | 131,540 | 132,127 | +0.4 % |  |
| 2026-12-15T09:11:00Z | [adea2e6](https://github.com/nokola/storvald/commit/adea2e6389b7763d7b47bbce90d073c36e98c533) | `slide_frame` | instructions | 2,305 | 2,298 | -0.3 % |  |
| 2026-12-15T09:11:00Z | [adea2e6](https://github.com/nokola/storvald/commit/adea2e6389b7763d7b47bbce90d073c36e98c533) | `first_frame_of_list_page_again` | instructions | 8,648,582 | 8,669,806 | +0.2 % |  |
| 2026-12-15T04:27:59Z | [b08fa6c](https://github.com/nokola/storvald/commit/b08fa6ca41bb16c32af0f8e7328e08ea9df1ecbc) | `slide_frame` | instructions | 2,298 | 2,305 | +0.3 % |  |
| 2026-12-14T23:18:40Z | [0ab0a28](https://github.com/nokola/storvald/commit/0ab0a2884a50db687eb446098c64fe32a3e4a0cd) | `leave_and_come_back` | instructions | 100,572 | 99,922 | -0.6 % |  |
| 2026-12-14T23:18:40Z | [0ab0a28](https://github.com/nokola/storvald/commit/0ab0a2884a50db687eb446098c64fe32a3e4a0cd) | `slide_frame` | instructions | 2,305 | 2,298 | -0.3 % |  |
| 2026-12-14T23:18:40Z | [0ab0a28](https://github.com/nokola/storvald/commit/0ab0a2884a50db687eb446098c64fe32a3e4a0cd) | `compile_controls_page` | instructions | 3,009,760 | 3,054,455 | +1.5 % |  |
| 2026-12-14T21:56:12Z | [de832aa](https://github.com/nokola/storvald/commit/de832aab0c83111d6535b58d580a2155613842f4) | `leave_and_come_back` | instructions | 100,362 | 100,572 | +0.2 % |  |
| 2026-12-14T09:59:06Z | [db0db9a](https://github.com/nokola/storvald/commit/db0db9a88b2aa9b6f3651f1a4a7203e5843dc341) | `leave_and_come_back` | instructions | 100,127 | 100,362 | +0.2 % |  |
| 2026-12-14T09:59:06Z | [db0db9a](https://github.com/nokola/storvald/commit/db0db9a88b2aa9b6f3651f1a4a7203e5843dc341) | `slide_frame` | instructions | 2,290 | 2,305 | +0.7 % |  |
| 2026-12-14T09:59:06Z | [db0db9a](https://github.com/nokola/storvald/commit/db0db9a88b2aa9b6f3651f1a4a7203e5843dc341) | `still_frame` | instructions | 1,647 | 1,653 | +0.4 % |  |
| 2026-12-14T07:50:31Z | [54a3826](https://github.com/nokola/storvald/commit/54a3826fe40f13294e715ceca78d6b7e86e24a0d) | `text_change` | instructions | 67,658 | 66,627 | -1.5 % |  |
| 2026-12-14T07:50:31Z | [54a3826](https://github.com/nokola/storvald/commit/54a3826fe40f13294e715ceca78d6b7e86e24a0d) | `slider_drag_step` | instructions | 61,938 | 60,912 | -1.7 % |  |
| 2026-12-14T07:50:31Z | [54a3826](https://github.com/nokola/storvald/commit/54a3826fe40f13294e715ceca78d6b7e86e24a0d) | `mouse_move` | instructions | 113,079 | 112,074 | -0.9 % |  |
| 2026-12-14T07:50:31Z | [54a3826](https://github.com/nokola/storvald/commit/54a3826fe40f13294e715ceca78d6b7e86e24a0d) | `first_frame_of_list_page_again` | instructions | 8,678,649 | 8,643,218 | -0.4 % |  |
| 2026-12-14T07:50:31Z | [54a3826](https://github.com/nokola/storvald/commit/54a3826fe40f13294e715ceca78d6b7e86e24a0d) | `first_frame_of_list_page` | instructions | 17,481,847 | 17,444,016 | -0.2 % |  |
| 2026-12-14T07:09:46Z | [7bd5b7c](https://github.com/nokola/storvald/commit/7bd5b7ccd6dcf87825abc480f0231e813a9cffbe) | `first_frame_of_list_page_again` | instructions | 8,644,134 | 8,678,649 | +0.4 % |  |
| 2026-12-14T05:55:57Z | [c4a2e5a](https://github.com/nokola/storvald/commit/c4a2e5a9c1f6a0b7cafb155e5869c15ced94a1aa) | `leave_and_come_back` | instructions | 99,969 | 100,264 | +0.3 % |  |
| 2026-12-14T05:55:57Z | [c4a2e5a](https://github.com/nokola/storvald/commit/c4a2e5a9c1f6a0b7cafb155e5869c15ced94a1aa) | `text_change` | instructions | 67,515 | 67,651 | +0.2 % |  |
| 2026-12-14T05:55:57Z | [c4a2e5a](https://github.com/nokola/storvald/commit/c4a2e5a9c1f6a0b7cafb155e5869c15ced94a1aa) | `first_frame_of_controls_page` | instructions | 4,272,966 | 4,284,906 | +0.3 % |  |
| 2026-12-14T05:55:57Z | [c4a2e5a](https://github.com/nokola/storvald/commit/c4a2e5a9c1f6a0b7cafb155e5869c15ced94a1aa) | `open_controls_page` | instructions | 130,076 | 131,535 | +1.1 % |  |
| 2026-12-14T05:55:57Z | [c4a2e5a](https://github.com/nokola/storvald/commit/c4a2e5a9c1f6a0b7cafb155e5869c15ced94a1aa) | `compile_controls_page` | instructions | 2,990,825 | 3,011,088 | +0.7 % |  |
| 2026-12-14T05:55:57Z | [c4a2e5a](https://github.com/nokola/storvald/commit/c4a2e5a9c1f6a0b7cafb155e5869c15ced94a1aa) | `compile_controls_page` | allocations | 3,267 | 3,290 | +0.7 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `leave_and_come_back` | instructions | 100,265 | 99,969 | -0.3 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `slide_frame` | instructions | 2,304 | 2,290 | -0.6 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `text_change` | instructions | 66,832 | 67,515 | +1.0 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `slider_drag_step` | instructions | 61,250 | 61,827 | +0.9 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `first_frame_of_list_page_again` | instructions | 8,706,590 | 8,632,951 | -0.8 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `first_frame_of_list_page_again` | nodes_placed | 414 | 413 | -0.2 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `open_list_page_again` | instructions | 1,748,007 | 1,740,207 | -0.4 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `open_list_page_again` | allocations | 2,558 | 2,556 | -0.1 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `first_frame_of_list_page` | instructions | 17,475,071 | 17,413,372 | -0.4 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `first_frame_of_list_page` | nodes_placed | 414 | 413 | -0.2 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `open_list_page` | instructions | 1,740,950 | 1,732,493 | -0.5 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `open_list_page` | allocations | 2,563 | 2,561 | -0.1 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `first_frame_of_controls_page` | instructions | 4,288,203 | 4,273,766 | -0.3 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `first_frame_of_controls_page` | nodes_placed | 116 | 115 | -0.9 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `open_controls_page` | instructions | 131,351 | 130,076 | -1.0 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `open_controls_page` | allocations | 70 | 68 | -2.9 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `start_program` | instructions | 717,230 | 714,115 | -0.4 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `start_program` | nodes_placed | 7 | 6 | -14.3 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `start_program` | allocations | 250 | 248 | -0.8 % |  |
| 2026-12-14T00:15:57Z | [1b7f47a](https://github.com/nokola/storvald/commit/1b7f47a9d4ab046c68caba051c98ff59d81b0be7) | `compile_controls_page` | allocations | 3,266 | 3,267 | +0.0 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `leave_and_come_back` | instructions | 99,316 | 100,265 | +1.0 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `slide_frame` | instructions | 2,290 | 2,304 | +0.6 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `text_change` | instructions | 67,481 | 66,832 | -1.0 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `slider_drag_step` | instructions | 61,876 | 61,250 | -1.0 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `draw_list_of_list_page` | instructions | 2,683,882 | 2,690,216 | +0.2 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `first_frame_of_list_page_again` | instructions | 8,652,586 | 8,706,590 | +0.6 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `first_frame_of_list_page_again` | nodes_placed | 413 | 414 | +0.2 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `open_list_page_again` | instructions | 1,742,532 | 1,748,007 | +0.3 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `open_list_page_again` | allocations | 2,556 | 2,558 | +0.1 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `first_frame_of_list_page` | instructions | 17,424,288 | 17,473,471 | +0.3 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `first_frame_of_list_page` | nodes_placed | 413 | 414 | +0.2 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `open_list_page` | instructions | 1,733,196 | 1,740,902 | +0.4 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `open_list_page` | allocations | 2,561 | 2,563 | +0.1 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `first_frame_of_controls_page` | instructions | 4,265,363 | 4,287,747 | +0.5 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `first_frame_of_controls_page` | nodes_placed | 115 | 116 | +0.9 % |  |
