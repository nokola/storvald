# A marked page that is alive and not drawn is warmed ahead of its first open (2026-12-07)

Status: built, but for step 4, which no measure asked for (see "Order
of building"). Asked for by the user 2026-12-07 ("yes, write the design"), and ruled the
same day on its five open points: a piece of 2 ms ("1- yes"), only the
pages an app marks ("only marked"), every picture of such a page
decoded on the decode thread ("3- yes"), a dialog hidden by its box
("4 - ok"), and the boot's letters deleted if the start measures the
same ("5 - ok"). The names are Claude's.

## Why

On a phone of 2014 the first open of a page after an app's start has a
frame of 23 to 195 ms, where a frame has 16.6 ms. The page's slide
starts one to twelve frames late. Measured 2026-12-07 in an app of
some twenty pages, every page opened twice.

Two of that app's pages, by its own slow-frame lines:

| Page | Its first frame | Of it |
|---|---|---|
| a list of 60 tiles, made ahead (18 opens) | 40 to 63 ms | the renderer's prepare 21 to 33 ms: 79 texts shaped, 206 letters drawn for the first time, the letters' texture sent to the GPU; the GPU's submit 8 to 19 ms; the page's own frame 6 to 14 ms; then a second frame of 20 to 25 ms while its pictures arrive |
| a dialog set ahead as a child page (1 open) | 53 ms | the page's own frame 25 ms; pictures 10.5 ms; the renderer's prepare 12 ms, 7 of it for 94 letters drawn |

The list is slow although the app makes it ahead
(`Nav::preload_if_cache_enabled`). The dialog is slow although the app
sets it as a child page at the same moment.

## What TurboDot did with a page that is not drawn

Read in `crates/turbodot/src/program.rs` and `crates/gogo-wgpu/src/ui.rs`
at `1637057`:

- **It is laid out.** `Program::frame_pages` lays out every live page,
  drawn or not, and each layout fills the page's draw list
  (`PageUi::relayout`, `draws`). So a page made ahead has its
  rectangles and its draw list one frame after it was made.
- **Its text is not shaped and its letters are not drawn.** The
  renderer shapes the texts of the draw lists it is handed
  (`UiRenderer::prepare_pages`), and it is handed the drawn pages
  only. A text shaped once is kept by its words, font, size and width
  (`TextEngine::shape_into`, its cache), wherever it is drawn. A letter
  drawn once stays in the letters' texture.
- **Its pictures are not loaded.** The loader decodes and uploads what
  the drawn pages' draw lists name. A child page counts as drawn there
  as soon as its parent page is, so a child page in a box that is not
  drawn had its pictures decoded in a frame, on the loop's thread.
- **A child page in a box that is not drawn is not drawn.** When the
  box is `visibility=space_only` it keeps its rectangle, and the child
  page is laid out in it.

So the work a first open still did was the text, the letters, the
pictures, and whatever the page's own code does when it shows.

## The rule

> While nothing moves and the user does nothing, TurboDot warms every
> live page that is marked, laid out and not drawn: it shapes the
> texts of the page's draw list, draws their letters, sends them to
> the GPU, and loads the pictures the draw list names.

An app marks a page with one line in its `impl`:

```rust
const HINT_PRELOAD: bool = true;
```

The mark is on the page's type, in `Page` and in `CachedPage`. A page
that is not marked is never warmed, made ahead or not: the user ruled
that an app says which pages are worth the memory.

A marked page is "alive and not drawn" in the ways an app has had:

- a cached page made ahead: `host.nav.preload_if_cache_enabled(page)`;
- a cached page the user left, and a page under a fullscreen page.
  Both were drawn before, so warming them costs a walk that finds
  everything kept. It matters after the language changed or the phone
  was turned while they were not drawn;
- a child page in a box whose file or code says
  `visibility=space_only`.

## How the work is cut into pieces

The loop has a slot for work "when nothing moves and the user does
nothing": it calls `App::idle_work` a piece at a time, 5 ms apart
(`IDLE_PIECE_GAP`), and stops at an input. A touch waits for the piece
that runs.

Warming runs in that slot, before the app's own idle work
(`Program::warm_piece`). One piece:

- **Text.** It walks one page's draw list from where the last piece
  stopped and shapes its `Draw::Text` and `Draw::TextStretch` commands
  as the renderer would: the same words, font, size, width and
  language (`UiRenderer::warm_text`). It stops once it has spent 2 ms
  on the clock, read after each text, and at the list's end. One text
  is the smallest step. The letters it drew are written to their
  texture at the piece's end.
- **Pictures.** It sends every picture the page's draw list names that
  the renderer does not have to the decode thread, also one no line
  marks `loading=lazy` (`PictureLoader::request_ahead`). No decode runs
  on the loop's thread. A piece uploads the ones the thread has
  finished for its 2 ms, one at least
  (`PictureLoader::upload_decoded`). A drawn frame uploads none of
  them: it uploads only pictures its own draw commands name.
- **The GPU.** What the piece wrote is submitted at its end
  (`Queue::submit` of an empty list). No frame is drawn while the user
  rests, so without it the letters and pictures would reach the GPU in
  the frame of the user's next touch.

A page is warm when its draw list was walked to its end and its
pictures are uploaded. A warm page that is laid out again (its
language changed, the screen turned, its code wrote to it) is walked
again; what is kept costs a lookup.

A page that is opened before it is warm pays what is left in its
frame, never more than before.

While a marked child page is not drawn, a frame no longer asks for its
pictures: they come from warming.

## What it costs

- **Memory.** The pictures of marked pages that are not drawn stay on
  the GPU, and their letters take room in the letters' texture. An app
  can switch the page cache off for a phone with little memory
  (`Nav::set_page_cache_enabled(false)`): a cached page is then not
  made ahead, so it is not warmed. A marked child page is warmed on
  every phone. `App::memory_low` frees cached pages as before; a
  picture marked `release=unused` leaves the GPU with the last live
  page that names it, as before.
- **The letters' texture.** Warming never empties a page of it that a
  frame on screen uses. It stops for a page at the first text that
  emptied one of the texture's pages or made the texture grow past the
  pages it keeps (`Warmed::Full`); that page of the app is left as it
  is until its next layout.
- **CPU while idle.** A few pieces after the app's start and after a
  language change, then none: a warm program does no idle work for
  this, but one call that finds nothing to do.
- **A frame.** A page that is not marked costs one call a frame while
  it is in the draw order.

## What it does not cover

- **The page's own work when it shows.** A text its `show` writes is
  new at each open. Work a page does with the GPU at its open (a
  filter's first pass, a painting copied) is the page's own.
- **The GPU's submit, 8 to 19 ms in the list's first frame.** Claude
  reads it as the driver taking the new textures at their first draw.
  If a measure after this still shows it, step 4 draws a warmed page's
  textures once into a small target while idle. Not built before the
  measure.
- **Pages an app does not mark.**

## Names

- the word: **warm**, as TurboDot's boot says ("images warmed for the
  first frame");
- `Page::HINT_PRELOAD`, `CachedPage::HINT_PRELOAD`: the mark;
- `UiRenderer::warm_text(device, queue, draws, page, from, epx, text, locale, until) -> Warmed`:
  shapes a draw list's texts from command `from` until the time
  `until`; `Warmed::All`, `Warmed::UpTo(next)`, `Warmed::Full`;
- `TextEngine::work()`: the engine's work counters, left in place;
- `PictureLoader::request_ahead(..)`: pictures sent to the decode
  thread; `PictureLoader::upload_decoded(.., until)`: the finished ones
  uploaded until the time `until`, one at least;
- `Program::warm_piece(renderer, gpu) -> bool`: one piece, true while
  more is left; the loop calls it in `do_idle_piece` before
  `Program::idle_work`;
- no new function on `Nav` or `Host`.

## Order of building, each step with its check

1. **Text.** Built. Checks: `a_list_warmed_ahead_leaves_its_first_frame_no_text_work`,
   `a_warm_call_stops_at_its_time_and_goes_on_from_there`,
   `warming_stops_when_the_letters_texture_is_full`
   (`crates/gogo-wgpu/tests/draws_a_page.rs`);
   `a_marked_page_made_ahead_is_warm_at_its_first_open`,
   `only_a_marked_page_that_is_not_drawn_is_warmed`,
   `a_warm_page_laid_out_again_is_warmed_again`
   (`examples/notes/src/lib.rs`).
2. **Pictures.** Built. Checks: the first of the notes example's three
   above, and
   `a_marked_child_page_in_a_box_that_is_not_drawn_is_warm_when_its_box_shows`.
3. **An app's dialog hidden by its box.** The app's own change.
4. **Only if a measure shows it:** the GPU's first use of a warmed
   page's textures, drawn once into a small target while idle. Not
   built.
5. **TurboDot's boot warm of letters** (`start.rs`: an alphabet at
   five font sizes written in the engine) is deleted: the first page's
   own frame draws its letters, and the marked pages are warmed from
   their own lists. Done, after the measure the user asked for. On the
   phone of 2014 the alphabet was 374 letters drawn in 17 ms at every
   start; without it the first frame draws the 9 letters it shows, and
   the app's start reads the same or a little earlier (first frame at
   965 to 1040 ms in four starts, 990 to 1072 with the alphabet). What
   the alphabet saved later: 37 letters, about 2 ms, at the first open
   of one page that is not marked.

## What the measure showed

The same app on the same phone, each page's first open after a start,
before and after (2026-12-07):

| Page | Longest frame before | After |
|---|---|---|
| the list of 60 tiles, made ahead and marked | 44 and 56 ms, then two frames of 20 to 22 ms while its pictures arrive | 22 ms in one open (10 ms of it the GPU's submit), no frame over 20 ms in the other |
| the dialog set ahead as a child page, marked, hidden by its box | 50 ms | 27 ms: 23 ms of it the dialog's own work when it shows |

Each start warmed three marked pages in 9 to 21 pieces a page, done
about 1.5 s after the first frame. No frame is drawn while the app
sits still, as before. The frame that makes the pages ahead now also
lays out a dialog that was laid out at its first show before: its
pages' part reads 145 to 211 ms in six starts, against 142 and 167 ms
in two starts before.
