# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2027-01-02T17:31:11Z, commit [f0795a7](https://github.com/nokola/storvald/commit/f0795a799d09a8e9f7be3a88ab47c089bf72e399), rustc 1.101.0, machine `github-ubuntu26`. 809 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,364,191 | +0.0 % | 3,190 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 814,876 | +0.0 % | 249 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 149,022 | +0.0 % | 48 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,179,912 | +0.0 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,805,243 | +0.0 % | 2,545 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,295,276 | +0.0 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,791,388 | +0.0 % | 2,539 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,466,902 | +0.0 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,739,964 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,459 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 119,728 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,416,490 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 62,586 | +0.0 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,853,263 | +0.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,771,230 | +0.0 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 562,052 | +0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,119,332 | +0.0 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 68,480 | +0.0 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 128,013,674 | +0.0 % | 884 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 660,730 | +0.0 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 529,066 | +0.0 % | 52 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 176,797,122 | +0.0 % | 100 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 3,382,462,278 | +0.0 % | 3,581 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,256,035 | +0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 91,534,549 | +0.0 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 3,015 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 113,170 | +0.0 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 % (1 % for `color_code` and `open_code_page`), an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2027-01-02T17:26:55Z | [516a130](https://github.com/nokola/storvald/commit/516a130fc00d7cb88d30d73dcd04e8aa49616c9f) | `first_frame_of_list_page_again` | instructions | 8,487,647 | 8,466,902 | -0.2 % |  |
| 2027-01-02T15:23:34Z | [ca4b355](https://github.com/nokola/storvald/commit/ca4b355361e9416509be355654bca5c4f50f2299) | `long_line_letter_typed` | instructions | 204,138,093 | 176,761,765 | -13.4 % |  |
| 2027-01-02T14:36:40Z | [18fc654](https://github.com/nokola/storvald/commit/18fc654280be8864bdd78f7f53221438fbbbbdec) | `many_carets_down` | instructions | 3,373,435,118 | 3,382,184,318 | +0.3 % |  |
| 2027-01-02T14:36:40Z | [18fc654](https://github.com/nokola/storvald/commit/18fc654280be8864bdd78f7f53221438fbbbbdec) | `long_line_letter_typed` | instructions | 198,433,661 | 204,138,093 | +2.9 % |  |
| 2027-01-02T14:36:40Z | [18fc654](https://github.com/nokola/storvald/commit/18fc654280be8864bdd78f7f53221438fbbbbdec) | `line_typed` | instructions | 524,639 | 529,036 | +0.8 % |  |
| 2027-01-02T14:36:40Z | [18fc654](https://github.com/nokola/storvald/commit/18fc654280be8864bdd78f7f53221438fbbbbdec) | `letter_typed` | instructions | 656,492 | 660,722 | +0.6 % |  |
| 2027-01-02T14:36:40Z | [18fc654](https://github.com/nokola/storvald/commit/18fc654280be8864bdd78f7f53221438fbbbbdec) | `open_list_page_again` | instructions | 1,787,355 | 1,791,198 | +0.2 % |  |
| 2027-01-02T14:18:51Z | [7e6896c](https://github.com/nokola/storvald/commit/7e6896c6a1b71640594f7805c9ed41c4344debe6) | `open_controls_page` | instructions | 148,334 | 148,681 | +0.2 % |  |
| 2027-01-02T13:46:32Z | [85e2bd3](https://github.com/nokola/storvald/commit/85e2bd380c75c0bdcae0c4d716cce39759adc870) | `many_carets_down` | instructions | 3,382,048,774 | 3,373,634,332 | -0.2 % |  |
| 2027-01-02T08:01:27Z | [9c982b9](https://github.com/nokola/storvald/commit/9c982b9f00ceea5782066f6b60b05f845552dd63) | `many_carets_down` | instructions | 3,373,633,967 | 3,382,048,774 | +0.2 % |  |
| 2027-01-02T03:14:44Z | [6216b14](https://github.com/nokola/storvald/commit/6216b14cb52647cbe6a33c3211adf7c7555b35ae) | `leave_and_come_back` | instructions | 113,320 | 113,029 | -0.3 % |  |
| 2027-01-02T03:14:44Z | [6216b14](https://github.com/nokola/storvald/commit/6216b14cb52647cbe6a33c3211adf7c7555b35ae) | `text_change` | instructions | 68,709 | 68,521 | -0.3 % |  |
| 2027-01-02T03:14:44Z | [6216b14](https://github.com/nokola/storvald/commit/6216b14cb52647cbe6a33c3211adf7c7555b35ae) | `first_frame_of_list_page_again` | instructions | 8,470,754 | 8,497,071 | +0.3 % |  |
| 2027-01-02T03:14:44Z | [6216b14](https://github.com/nokola/storvald/commit/6216b14cb52647cbe6a33c3211adf7c7555b35ae) | `open_controls_page` | instructions | 149,146 | 148,286 | -0.6 % |  |
| 2027-01-02T02:45:02Z | [a4274a1](https://github.com/nokola/storvald/commit/a4274a15f614accbb2a7a49a55b9c0ee00386776) | `leave_and_come_back` | instructions | 113,032 | 113,320 | +0.3 % |  |
| 2027-01-02T02:45:02Z | [a4274a1](https://github.com/nokola/storvald/commit/a4274a15f614accbb2a7a49a55b9c0ee00386776) | `line_typed` | instructions | 523,645 | 524,939 | +0.2 % |  |
| 2027-01-02T02:45:02Z | [a4274a1](https://github.com/nokola/storvald/commit/a4274a15f614accbb2a7a49a55b9c0ee00386776) | `letter_typed` | instructions | 655,165 | 656,796 | +0.2 % |  |
| 2027-01-02T02:45:02Z | [a4274a1](https://github.com/nokola/storvald/commit/a4274a15f614accbb2a7a49a55b9c0ee00386776) | `text_change` | instructions | 68,503 | 68,709 | +0.3 % |  |
| 2027-01-02T02:45:02Z | [a4274a1](https://github.com/nokola/storvald/commit/a4274a15f614accbb2a7a49a55b9c0ee00386776) | `first_frame_of_list_page_again` | instructions | 8,494,890 | 8,470,754 | -0.3 % |  |
| 2027-01-02T02:45:02Z | [a4274a1](https://github.com/nokola/storvald/commit/a4274a15f614accbb2a7a49a55b9c0ee00386776) | `open_controls_page` | instructions | 148,314 | 149,146 | +0.6 % |  |
| 2027-01-01T20:06:14Z | [440fde2](https://github.com/nokola/storvald/commit/440fde2e73da909df3a5db008102d63e7d275582) | `first_frame_of_list_page_again` | instructions | 8,469,085 | 8,494,882 | +0.3 % |  |
| 2027-01-01T18:09:14Z | [9c2297a](https://github.com/nokola/storvald/commit/9c2297a42a073c92dff0d33cfaa4ac7b95ae92eb) | `compile_controls_page` | instructions | 3,367,904 | 3,357,805 | -0.3 % |  |
| 2027-01-01T18:09:14Z | [9c2297a](https://github.com/nokola/storvald/commit/9c2297a42a073c92dff0d33cfaa4ac7b95ae92eb) | `compile_controls_page` | allocations | 3,210 | 3,190 | -0.6 % |  |
| 2027-01-01T13:24:20Z | [2b17081](https://github.com/nokola/storvald/commit/2b17081380f2c04b674afeb11b72313633bd1d02) | `long_line_letter_typed` | instructions | 199,087,917 | 198,424,149 | -0.3 % |  |
| 2027-01-01T13:24:20Z | [2b17081](https://github.com/nokola/storvald/commit/2b17081380f2c04b674afeb11b72313633bd1d02) | `open_controls_page` | instructions | 147,918 | 148,257 | +0.2 % |  |
| 2027-01-01T09:34:59Z | [17f3520](https://github.com/nokola/storvald/commit/17f35203f98220fb2e267be40ffba55ed2e3e52d) | `leave_and_come_back` | instructions | 113,797 | 113,221 | -0.5 % |  |
| 2027-01-01T09:34:59Z | [17f3520](https://github.com/nokola/storvald/commit/17f35203f98220fb2e267be40ffba55ed2e3e52d) | `slide_frame` | instructions | 3,057 | 3,015 | -1.4 % |  |
| 2027-01-01T09:34:59Z | [17f3520](https://github.com/nokola/storvald/commit/17f35203f98220fb2e267be40ffba55ed2e3e52d) | `still_frame` | instructions | 2,501 | 2,459 | -1.7 % |  |
| 2027-01-01T08:45:51Z | [b4209bb](https://github.com/nokola/storvald/commit/b4209bb82ae33c863e76c870530935546d0e7809) | `leave_and_come_back` | instructions | 113,383 | 113,797 | +0.4 % |  |
| 2027-01-01T08:45:51Z | [b4209bb](https://github.com/nokola/storvald/commit/b4209bb82ae33c863e76c870530935546d0e7809) | `slide_frame` | instructions | 3,029 | 3,057 | +0.9 % |  |
| 2027-01-01T08:45:51Z | [b4209bb](https://github.com/nokola/storvald/commit/b4209bb82ae33c863e76c870530935546d0e7809) | `still_frame` | instructions | 2,473 | 2,501 | +1.1 % |  |
| 2027-01-01T08:45:51Z | [b4209bb](https://github.com/nokola/storvald/commit/b4209bb82ae33c863e76c870530935546d0e7809) | `first_frame_of_list_page_again` | instructions | 8,495,431 | 8,468,394 | -0.3 % |  |
| 2026-12-31T17:56:35Z | [42d7fba](https://github.com/nokola/storvald/commit/42d7fba34543e9d0f1867472799028f9c8c5669c) | `leave_and_come_back` | instructions | 113,631 | 113,371 | -0.2 % |  |
| 2026-12-31T17:56:35Z | [42d7fba](https://github.com/nokola/storvald/commit/42d7fba34543e9d0f1867472799028f9c8c5669c) | `mouse_move` | instructions | 119,462 | 119,703 | +0.2 % |  |
| 2026-12-31T07:18:29Z | [5988af7](https://github.com/nokola/storvald/commit/5988af7629ab323cc04bdf6fc68358fba9d6606b) | `draw_list_of_list_page` | instructions | 2,750,355 | 2,744,162 | -0.2 % |  |
| 2026-12-31T06:21:55Z | [863fbcb](https://github.com/nokola/storvald/commit/863fbcbed56b72daa7f26b5ef6cf9142e9acd4dd) | `dock_bar_step` | instructions | 8,757,309 | 8,783,429 | +0.3 % |  |
| 2026-12-31T06:21:55Z | [863fbcb](https://github.com/nokola/storvald/commit/863fbcbed56b72daa7f26b5ef6cf9142e9acd4dd) | `scroll_step` | instructions | 3,414,222 | 3,425,991 | +0.3 % |  |
| 2026-12-31T06:21:55Z | [863fbcb](https://github.com/nokola/storvald/commit/863fbcbed56b72daa7f26b5ef6cf9142e9acd4dd) | `mouse_move` | instructions | 119,430 | 119,680 | +0.2 % |  |
| 2026-12-31T06:21:55Z | [863fbcb](https://github.com/nokola/storvald/commit/863fbcbed56b72daa7f26b5ef6cf9142e9acd4dd) | `draw_list_of_list_page` | instructions | 2,741,138 | 2,750,355 | +0.3 % |  |
| 2026-12-31T00:32:39Z | [1adea41](https://github.com/nokola/storvald/commit/1adea418d95f9bb9c92f1fefa8e27f0d87da8001) | `leave_and_come_back` | instructions | 113,909 | 113,631 | -0.2 % |  |
| 2026-12-31T00:32:39Z | [1adea41](https://github.com/nokola/storvald/commit/1adea418d95f9bb9c92f1fefa8e27f0d87da8001) | `text_change` | instructions | 68,753 | 68,457 | -0.4 % |  |
| 2026-12-31T00:32:39Z | [1adea41](https://github.com/nokola/storvald/commit/1adea418d95f9bb9c92f1fefa8e27f0d87da8001) | `dock_drop` | instructions | 2,130,923 | 2,119,471 | -0.5 % |  |
| 2026-12-31T00:32:39Z | [1adea41](https://github.com/nokola/storvald/commit/1adea418d95f9bb9c92f1fefa8e27f0d87da8001) | `dock_drag_step` | instructions | 573,224 | 562,655 | -1.8 % |  |
| 2026-12-31T00:32:39Z | [1adea41](https://github.com/nokola/storvald/commit/1adea418d95f9bb9c92f1fefa8e27f0d87da8001) | `dock_bar_step` | instructions | 8,780,277 | 8,757,309 | -0.3 % |  |
| 2026-12-31T00:32:39Z | [1adea41](https://github.com/nokola/storvald/commit/1adea418d95f9bb9c92f1fefa8e27f0d87da8001) | `splitter_drag_step` | instructions | 7,872,162 | 7,851,131 | -0.3 % |  |
| 2026-12-31T00:32:39Z | [1adea41](https://github.com/nokola/storvald/commit/1adea418d95f9bb9c92f1fefa8e27f0d87da8001) | `slider_drag_step` | instructions | 62,929 | 62,601 | -0.5 % |  |
| 2026-12-31T00:32:39Z | [1adea41](https://github.com/nokola/storvald/commit/1adea418d95f9bb9c92f1fefa8e27f0d87da8001) | `scroll_step` | instructions | 3,435,143 | 3,414,222 | -0.6 % |  |
| 2026-12-31T00:32:39Z | [1adea41](https://github.com/nokola/storvald/commit/1adea418d95f9bb9c92f1fefa8e27f0d87da8001) | `mouse_move` | instructions | 119,736 | 119,430 | -0.3 % |  |
| 2026-12-31T00:32:39Z | [1adea41](https://github.com/nokola/storvald/commit/1adea418d95f9bb9c92f1fefa8e27f0d87da8001) | `draw_list_of_list_page` | instructions | 2,752,735 | 2,741,138 | -0.4 % |  |
| 2026-12-31T00:32:39Z | [1adea41](https://github.com/nokola/storvald/commit/1adea418d95f9bb9c92f1fefa8e27f0d87da8001) | `open_controls_page` | instructions | 147,065 | 147,559 | +0.3 % |  |
| 2026-12-31T00:06:29Z | [df0aaff](https://github.com/nokola/storvald/commit/df0aaff839e0548714fdc31c03944a1f29a209ac) | `leave_and_come_back` | instructions | 113,642 | 113,909 | +0.2 % |  |
| 2026-12-31T00:06:29Z | [df0aaff](https://github.com/nokola/storvald/commit/df0aaff839e0548714fdc31c03944a1f29a209ac) | `long_line_letter_typed` | instructions | 198,062,498 | 199,084,334 | +0.5 % |  |
| 2026-12-31T00:06:29Z | [df0aaff](https://github.com/nokola/storvald/commit/df0aaff839e0548714fdc31c03944a1f29a209ac) | `line_typed` | instructions | 521,659 | 523,052 | +0.3 % |  |
| 2026-12-31T00:06:29Z | [df0aaff](https://github.com/nokola/storvald/commit/df0aaff839e0548714fdc31c03944a1f29a209ac) | `dock_drop` | instructions | 2,120,148 | 2,130,923 | +0.5 % |  |
| 2026-12-31T00:06:29Z | [df0aaff](https://github.com/nokola/storvald/commit/df0aaff839e0548714fdc31c03944a1f29a209ac) | `dock_drag_step` | instructions | 562,649 | 573,224 | +1.9 % |  |
| 2026-12-31T00:06:29Z | [df0aaff](https://github.com/nokola/storvald/commit/df0aaff839e0548714fdc31c03944a1f29a209ac) | `slider_drag_step` | instructions | 62,758 | 62,929 | +0.3 % |  |
| 2026-12-31T00:06:29Z | [df0aaff](https://github.com/nokola/storvald/commit/df0aaff839e0548714fdc31c03944a1f29a209ac) | `scroll_step` | instructions | 3,425,840 | 3,435,143 | +0.3 % |  |
| 2026-12-30T23:50:55Z | [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14) | `leave_and_come_back` | instructions | 113,337 | 113,642 | +0.3 % |  |
| 2026-12-30T23:50:55Z | [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14) | `text_change` | instructions | 68,447 | 68,620 | +0.3 % |  |
| 2026-12-30T23:50:55Z | [9610929](https://github.com/nokola/storvald/commit/9610929d69de508eec3a731869b98a3f14628a14) | `slider_drag_step` | instructions | 62,580 | 62,758 | +0.3 % |  |
