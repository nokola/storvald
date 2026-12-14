# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-14T00:17:54Z, commit [2471723](https://github.com/nokola/storvald/commit/2471723801ed1a89c41e346fde2e0ed86765da4b), rustc 1.100.1, machine `github-ubuntu26`. 230 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 2,990,825 | +0.0 % | 3,267 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 714,055 | -0.0 % | 248 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 130,076 | +0.0 % | 68 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,272,966 | -0.0 % | 386 | 115 | 253 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,732,517 | +0.0 % | 2,561 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,413,380 | +0.0 % | 1,009 | 413 | 910 |
| `open_list_page_again` | same tap, at page's second open | 1,740,207 | +0.0 % | 2,556 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,632,951 | +0.0 % | 599 | 413 | 910 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,686,931 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 1,647 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 113,013 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,324,898 | -0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 61,827 | +0.0 % | 0 | 0 | 0 |
| `text_change` | code writes a new text to one label, and the frame after | 67,515 | +0.0 % | 3 | 0 | 2 |
| `slide_frame` | frame while the controls page slides in | 2,290 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 99,969 | +0.0 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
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
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `open_controls_page` | instructions | 129,808 | 131,351 | +1.2 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `open_controls_page` | allocations | 68 | 70 | +2.9 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `start_program` | instructions | 713,984 | 717,290 | +0.5 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `start_program` | nodes_placed | 6 | 7 | +16.7 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `start_program` | allocations | 248 | 250 | +0.8 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `compile_controls_page` | instructions | 2,983,635 | 2,992,987 | +0.3 % |  |
| 2026-12-13T23:23:02Z | [0cd4137](https://github.com/nokola/storvald/commit/0cd4137372e3b079baca51c398c7019222d6a6a8) | `compile_controls_page` | allocations | 3,263 | 3,266 | +0.1 % |  |
| 2026-12-13T22:08:19Z | [1fc477a](https://github.com/nokola/storvald/commit/1fc477a2978a22909b9d1979b57efc0c3ac42a65) | `leave_and_come_back` | instructions | 99,516 | 99,316 | -0.2 % |  |
| 2026-12-13T22:08:19Z | [1fc477a](https://github.com/nokola/storvald/commit/1fc477a2978a22909b9d1979b57efc0c3ac42a65) | `slide_frame` | instructions | 2,295 | 2,290 | -0.2 % |  |
| 2026-12-13T17:29:50Z | [907479d](https://github.com/nokola/storvald/commit/907479dad8fe342f421ecdc110fed4c16f7efd00) | `leave_and_come_back` | instructions | 99,073 | 99,516 | +0.4 % |  |
| 2026-12-13T17:29:50Z | [907479d](https://github.com/nokola/storvald/commit/907479dad8fe342f421ecdc110fed4c16f7efd00) | `slide_frame` | instructions | 2,288 | 2,295 | +0.3 % |  |
| 2026-12-13T16:33:13Z | [42825b3](https://github.com/nokola/storvald/commit/42825b362f981168cc549b46517f86bb43bd5811) | `leave_and_come_back` | instructions | 99,272 | 99,073 | -0.2 % |  |
| 2026-12-13T16:33:13Z | [42825b3](https://github.com/nokola/storvald/commit/42825b362f981168cc549b46517f86bb43bd5811) | `slide_frame` | instructions | 2,295 | 2,288 | -0.3 % |  |
| 2026-12-13T16:33:13Z | [42825b3](https://github.com/nokola/storvald/commit/42825b362f981168cc549b46517f86bb43bd5811) | `first_frame_of_list_page_again` | instructions | 8,096,170 | 8,652,170 | +6.9 % |  |
| 2026-12-13T16:33:13Z | [42825b3](https://github.com/nokola/storvald/commit/42825b362f981168cc549b46517f86bb43bd5811) | `first_frame_of_list_page` | instructions | 16,870,751 | 17,425,349 | +3.3 % |  |
| 2026-12-13T16:33:13Z | [42825b3](https://github.com/nokola/storvald/commit/42825b362f981168cc549b46517f86bb43bd5811) | `first_frame_of_controls_page` | instructions | 4,119,100 | 4,265,077 | +3.5 % |  |
| 2026-12-13T16:33:13Z | [42825b3](https://github.com/nokola/storvald/commit/42825b362f981168cc549b46517f86bb43bd5811) | `first_frame_of_controls_page` | nodes_measured | 229 | 253 | +10.5 % |  |
| 2026-12-13T15:51:12Z | [760c232](https://github.com/nokola/storvald/commit/760c2329b8601196975d3c3095b1b33a5e10b602) | `leave_and_come_back` | instructions | 99,486 | 99,272 | -0.2 % |  |
| 2026-12-13T13:45:24Z | [6c774b0](https://github.com/nokola/storvald/commit/6c774b0b5734f512416471a35cbff9e6036a27e6) | `leave_and_come_back` | instructions | 99,695 | 99,486 | -0.2 % |  |
| 2026-12-13T13:45:24Z | [6c774b0](https://github.com/nokola/storvald/commit/6c774b0b5734f512416471a35cbff9e6036a27e6) | `first_frame_of_list_page_again` | instructions | 8,128,459 | 8,083,424 | -0.6 % |  |
| 2026-12-13T13:45:24Z | [6c774b0](https://github.com/nokola/storvald/commit/6c774b0b5734f512416471a35cbff9e6036a27e6) | `compile_controls_page` | instructions | 2,980,194 | 2,986,460 | +0.2 % |  |
| 2026-12-13T12:41:53Z | [282c043](https://github.com/nokola/storvald/commit/282c043682fd6d56cfef56658294cb9eb4570c10) | `slide_frame` | instructions | 2,317 | 2,295 | -0.9 % |  |
| 2026-12-13T12:41:53Z | [282c043](https://github.com/nokola/storvald/commit/282c043682fd6d56cfef56658294cb9eb4570c10) | `still_frame` | instructions | 1,667 | 1,645 | -1.3 % |  |
| 2026-12-13T12:41:53Z | [282c043](https://github.com/nokola/storvald/commit/282c043682fd6d56cfef56658294cb9eb4570c10) | `first_frame_of_list_page_again` | instructions | 8,095,095 | 8,128,459 | +0.4 % |  |
| 2026-12-13T11:51:41Z | [46c75c2](https://github.com/nokola/storvald/commit/46c75c2b4bd1ddec645ac3bd9b484589b2cb28f4) | `leave_and_come_back` | instructions | 99,251 | 99,538 | +0.3 % |  |
