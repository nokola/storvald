# Storvald perf counts

What gogo and TurboDot cost in the measured program (`perf/` on `main`), counted on one of GitHub's Linux machines at every push to `main` and once a day.

- **Instructions**: counted by Valgrind while the step runs. Same code and same compiler give the same count within a small spread, on any machine.
- **Allocations, nodes placed, nodes measured**: exact. `perf/expected_counts.txt` on `main` holds them, and a test fails when one differs.
- Every run is rows in [history.csv](history.csv): date, commit, compiler, machine, scenario, metric, value.
- [functions/](functions) holds the last run's instructions by function, a scenario a file. The file's history has the runs before. After a rise, `storvald-perf functions-moved --before <file> --after <file>` names the functions that grew.

## Last run

2026-12-22T12:49:45Z, commit [4860dc5](https://github.com/nokola/storvald/commit/4860dc55021da093759b37e6527d21e5bcd4eb61), rustc 1.100.1, machine `github-ubuntu26`. 428 runs so far.

| Scenario | What is counted | Instructions | Against run before | Allocations | Nodes placed | Nodes measured |
|---|---|---:|---:|---:|---:|---:|
| `compile_controls_page` | gogo compiles the controls page's file | 3,254,694 | -0.0 % | 3,323 | 0 | 0 |
| `start_program` | program is made and runs its first frame | 790,448 | +0.0 % | 248 | 6 | 8 |
| `open_controls_page` | tap that opens the controls page: page is made | 183,639 | +0.0 % | 69 | 0 | 0 |
| `first_frame_of_controls_page` | first frame of the controls page: its first layout | 4,137,889 | -0.0 % | 386 | 115 | 192 |
| `open_list_page` | tap that opens the list page: page and its 100 rows are made | 1,809,502 | +0.0 % | 2,563 | 0 | 0 |
| `first_frame_of_list_page` | first frame of the list page: its first layout | 17,155,906 | +0.0 % | 1,009 | 413 | 710 |
| `open_list_page_again` | same tap, at page's second open | 1,799,339 | +0.0 % | 2,557 | 0 | 0 |
| `first_frame_of_list_page_again` | first frame of the list page at its second open | 8,351,712 | +0.0 % | 599 | 413 | 710 |
| `draw_list_of_list_page` | draw list of the list page, walked whole | 2,697,976 | +0.0 % | 7 | 0 | 0 |
| `still_frame` | frame of the controls page while nothing changes | 2,215 | +0.0 % | 0 | 0 | 0 |
| `mouse_move` | mouse moves onto another row of the controls page, and the frame after | 117,254 | +0.0 % | 0 | 0 | 0 |
| `scroll_step` | finger pans the list one step, and the frame after | 3,351,448 | +0.0 % | 0 | 0 | 0 |
| `slider_drag_step` | finger drags a slider one step, and the frame after | 61,508 | +0.0 % | 0 | 0 | 0 |
| `splitter_drag_step` | mouse drags the bar between 100 rows and a text one step, and the frame after | 7,752,154 | +0.0 % | 2 | 413 | 708 |
| `dock_bar_step` | mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after | 8,612,757 | -0.0 % | 2 | 436 | 718 |
| `dock_drag_step` | mouse drags a pane's tab one step over another group: the tint moves, and the frame after | 539,798 | +0.0 % | 0 | 0 | 0 |
| `dock_drop` | pane is dropped in another group of a Dock, and the frame after | 2,229,623 | +0.0 % | 7 | 454 | 40 |
| `text_change` | code writes a new text to one label, and the frame after | 66,947 | +0.0 % | 3 | 0 | 2 |
| `open_code_page` | page opens a megabyte of code to type in: it is read and colored, and its first frame | 121,546,690 | -0.0 % | 842 | 2 | 4 |
| `letter_typed` | letter is typed into the middle of that code, and the frame after | 823,532 | +0.0 % | 53 | 0 | 2 |
| `line_typed` | Enter is pressed there, and the frame after | 1,463,461 | +0.0 % | 50 | 0 | 2 |
| `long_line_letter_typed` | letter is typed into the middle of a megabyte of JSON that is one line, and the frame after | 196,056,527 | +0.0 % | 109 | 0 | 2 |
| `many_carets_down` | Down with a caret at each of 28,000 places of that line, and the frame after | 2,837,163,774 | +0.0 % | 3,020 | 0 | 0 |
| `field_letter_typed` | letter is typed into a field of 2 KB in many lines, and the frame after | 7,229,036 | +0.0 % | 117 | 0 | 2 |
| `color_code` | a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown | 91,771,925 | +0.0 % | 0 | 0 | 0 |
| `slide_frame` | frame while the controls page slides in | 2,843 | +0.0 % | 0 | 0 | 0 |
| `leave_and_come_back` | controls page leaves and first page comes back, to the end of both anims | 109,907 | +0.0 % | 0 | 0 | 0 |

## Numbers that moved

A number that differs from the run before: an instruction count by more than 0.2 %, an exact count at all. Newest first, at most 60. "Also changed" names what else differs between the two runs; empty means the code alone can have moved the number.

| Run | Commit | Scenario | Metric | Before | After | Change | Also changed |
|---|---|---|---|---:|---:|---:|---|
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `slide_frame` | instructions | 2,850 | 2,843 | -0.2 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `text_change` | instructions | 69,131 | 66,947 | -3.2 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `dock_bar_step` | instructions | 8,544,803 | 8,612,757 | +0.8 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `splitter_drag_step` | instructions | 7,690,219 | 7,752,154 | +0.8 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `slider_drag_step` | instructions | 63,684 | 61,508 | -3.4 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `scroll_step` | instructions | 3,359,339 | 3,351,448 | -0.2 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `mouse_move` | instructions | 119,524 | 117,254 | -1.9 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `draw_list_of_list_page` | instructions | 2,709,196 | 2,697,976 | -0.4 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `first_frame_of_list_page_again` | instructions | 8,293,679 | 8,351,712 | +0.7 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `first_frame_of_list_page` | instructions | 17,097,921 | 17,155,906 | +0.3 % |  |
| 2026-12-22T12:18:37Z | [250da37](https://github.com/nokola/storvald/commit/250da37bbc347aa843f793c42cbe61744f880179) | `open_controls_page` | instructions | 182,919 | 183,639 | +0.4 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `leave_and_come_back` | instructions | 109,679 | 110,026 | +0.3 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `slide_frame` | instructions | 2,843 | 2,850 | +0.2 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `open_code_page` | instructions | 121,309,602 | 121,576,856 | +0.2 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `text_change` | instructions | 68,209 | 69,131 | +1.4 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `dock_drop` | instructions | 2,217,925 | 2,226,202 | +0.4 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `slider_drag_step` | instructions | 62,790 | 63,684 | +1.4 % |  |
| 2026-12-22T11:53:12Z | [597a43d](https://github.com/nokola/storvald/commit/597a43d4118ba953389b048c1138e2f4dc4058ef) | `mouse_move` | instructions | 118,587 | 119,524 | +0.8 % |  |
| 2026-12-22T11:04:58Z | [e003d4a](https://github.com/nokola/storvald/commit/e003d4ab11e5f31fa353805bb65be92dababe743) | `slide_frame` | instructions | 2,850 | 2,843 | -0.2 % |  |
| 2026-12-22T10:21:58Z | [f6f72d6](https://github.com/nokola/storvald/commit/f6f72d680a9801ba393cfec5aa1d0502862edeba) | `open_code_page` | instructions | 121,337,550 | 121,593,596 | +0.2 % |  |
| 2026-12-22T10:08:28Z | [a2b01ba](https://github.com/nokola/storvald/commit/a2b01ba2cf184c279b416a570a5a17ccfe80c097) | `dock_drop` | instructions | 2,226,860 | 2,218,402 | -0.4 % |  |
| 2026-12-22T10:08:28Z | [a2b01ba](https://github.com/nokola/storvald/commit/a2b01ba2cf184c279b416a570a5a17ccfe80c097) | `compile_controls_page` | instructions | 3,251,032 | 3,258,053 | +0.2 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `slide_frame` | instructions | 2,843 | 2,850 | +0.2 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `text_change` | instructions | 68,715 | 68,257 | -0.7 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `dock_drop` | instructions | 2,244,179 | 2,226,860 | -0.8 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `dock_drag_step` | instructions | 551,187 | 539,687 | -2.1 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `dock_bar_step` | instructions | 8,611,712 | 8,558,902 | -0.6 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `splitter_drag_step` | instructions | 7,752,710 | 7,704,106 | -0.6 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `slider_drag_step` | instructions | 63,317 | 62,804 | -0.8 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `scroll_step` | instructions | 3,403,194 | 3,364,575 | -1.1 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `mouse_move` | instructions | 119,372 | 118,579 | -0.7 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `draw_list_of_list_page` | instructions | 2,741,474 | 2,712,944 | -1.0 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `first_frame_of_list_page_again` | instructions | 8,348,772 | 8,305,868 | -0.5 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `first_frame_of_list_page` | instructions | 17,154,631 | 17,110,062 | -0.3 % |  |
| 2026-12-22T09:50:47Z | [5f68ec1](https://github.com/nokola/storvald/commit/5f68ec1a7a2e8c93e7f3a7dd25b0f969bd159a91) | `first_frame_of_controls_page` | instructions | 4,144,012 | 4,132,707 | -0.3 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `slide_frame` | instructions | 2,868 | 2,843 | -0.9 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `color_code` | instructions | 92,611,820 | 91,804,911 | -0.9 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `text_change` | instructions | 67,913 | 68,715 | +1.2 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `dock_drop` | instructions | 2,217,170 | 2,244,179 | +1.2 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `dock_drag_step` | instructions | 539,213 | 551,187 | +2.2 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `dock_bar_step` | instructions | 8,500,307 | 8,611,712 | +1.3 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `splitter_drag_step` | instructions | 7,649,092 | 7,752,710 | +1.4 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `slider_drag_step` | instructions | 62,524 | 63,317 | +1.3 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `scroll_step` | instructions | 3,352,834 | 3,403,194 | +1.5 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `mouse_move` | instructions | 117,895 | 119,372 | +1.3 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `still_frame` | instructions | 2,231 | 2,215 | -0.7 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `draw_list_of_list_page` | instructions | 2,701,787 | 2,741,474 | +1.5 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `first_frame_of_list_page_again` | instructions | 8,259,141 | 8,348,772 | +1.1 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `first_frame_of_list_page` | instructions | 17,060,947 | 17,154,631 | +0.5 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `first_frame_of_controls_page` | instructions | 4,117,589 | 4,144,012 | +0.6 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `open_controls_page` | instructions | 180,858 | 183,168 | +1.3 % |  |
| 2026-12-22T09:15:16Z | [6cb7351](https://github.com/nokola/storvald/commit/6cb735181a064db31945886c38aad490c60f535a) | `start_program` | instructions | 788,374 | 790,317 | +0.2 % |  |
| 2026-12-22T08:18:34Z | [4199972](https://github.com/nokola/storvald/commit/4199972b2b20fd67e78c9fb2618faaa353607588) | `leave_and_come_back` | instructions | 108,845 | 109,753 | +0.8 % |  |
| 2026-12-22T08:18:34Z | [4199972](https://github.com/nokola/storvald/commit/4199972b2b20fd67e78c9fb2618faaa353607588) | `slide_frame` | instructions | 2,801 | 2,868 | +2.4 % |  |
| 2026-12-22T08:18:34Z | [4199972](https://github.com/nokola/storvald/commit/4199972b2b20fd67e78c9fb2618faaa353607588) | `color_code` | instructions | 91,934,611 | 92,611,820 | +0.7 % |  |
| 2026-12-22T08:18:34Z | [4199972](https://github.com/nokola/storvald/commit/4199972b2b20fd67e78c9fb2618faaa353607588) | `mouse_move` | instructions | 117,333 | 117,895 | +0.5 % |  |
| 2026-12-22T08:18:34Z | [4199972](https://github.com/nokola/storvald/commit/4199972b2b20fd67e78c9fb2618faaa353607588) | `still_frame` | instructions | 2,171 | 2,231 | +2.8 % |  |
| 2026-12-22T08:18:34Z | [4199972](https://github.com/nokola/storvald/commit/4199972b2b20fd67e78c9fb2618faaa353607588) | `open_list_page_again` | instructions | 1,795,093 | 1,799,138 | +0.2 % |  |
| 2026-12-22T08:18:34Z | [4199972](https://github.com/nokola/storvald/commit/4199972b2b20fd67e78c9fb2618faaa353607588) | `open_controls_page` | instructions | 180,432 | 180,858 | +0.2 % |  |
| 2026-12-22T05:33:22Z | [1795a44](https://github.com/nokola/storvald/commit/1795a44442fc25b416cee22fef3f08bcf878ce58) | `color_code` | instructions | 91,788,659 | 91,998,027 | +0.2 % |  |
