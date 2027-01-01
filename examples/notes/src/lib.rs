//! Small notes program on TurboDot, in the shape every client has: one
//! line builds pages (`build.rs`), one declares them, `program` makes the
//! program, plus a struct and a `.gogo` file per page. `run_in_window` shows
//! it in a window on a PC; `android_main` makes it an Android app
//! (`cargo turbodot android apk --variant dev -p turbodot-example-notes`).
//!
//! - `home_page`: the notes. Opens the other two pages.
//! - `edit_page`: a new note. Asks once before back drops it.
//! - `settings_page`: cached page. Later open shows same view.
//! - `clear_page`: overlay page. Home page stays in view under it.
//! - `dropped_page`: overlay page that takes the clear page's place.
//! - `paper_page`: page with a GPU picture of its own under its nodes.
//! - `footer_page`: child page of the home page and of the edit page.
//! - `toast_page`: layer above every page, shows a line for a moment.
//!
//! Run it with `cargo run --example notes`. Esc is back.

mod clear_page;
mod dropped_page;
mod edit_page;
mod footer_page;
mod home_page;
mod paper_page;
mod settings_page;
mod toast_page;

turbodot::built_pages!();

use home_page::HomePage;
use turbodot::Program;
use turbodot::gogo::Epx;

/// Program-wide state. Every page reaches it as `host.app`.
#[derive(Default)]
pub struct AppState {
    pub notes: Vec<String>,
    /// True when device has too little memory to cache pages.
    pub is_memory_short: bool,
    /// Count of frames paper page did its GPU drawing for. A test reads
    /// it: engine skips that drawing while another page covers the page.
    pub paper_frames_drawn: u32,
    /// How far left of its place paper page draws its margin line, in
    /// epx. Who changes it tells the page that its margin Surface is out
    /// of date (`PageUi::surface_changed`).
    pub paper_margin_shift_epx: Epx,
    /// What pages wrote when they arrived, when they left and when back
    /// closed a menu of theirs, in order. A test reads it.
    pub page_log: Vec<&'static str>,
}

/// What program's state does itself, whichever page shows.
impl turbodot::App for AppState {
    /// A device short of memory: pages are cached no longer. Home page
    /// reads it at its next show.
    fn memory_low(host: &mut turbodot::AppHost<'_, AppState>) {
        host.app.is_memory_short = true;
    }
}

/// The notes program on its home page. Debug build: pages follow their
/// `.gogo` files.
///
/// Returns why the pages could not show.
pub fn program() -> Result<Program<AppState>, String> {
    let mut program: Program<AppState> = Program::new(&ui::BUILT, AppState::default(), HomePage)?;
    program.follow_page_files();
    // Pages that come back after a phone's OS ended the program.
    program.restorable::<edit_page::EditPage, _>();
    program.restorable::<settings_page::SettingsPage, _>();
    Ok(program)
}

/// Opens the program in a window on a PC, stays until the window is closed.
///
/// Needed so `src/main.rs` and `examples/notes.rs` open one and the same
/// program.
///
/// Returns why the pages or the window could not show.
pub fn run_in_window() -> Result<(), String> {
    turbodot::start(turbodot::StartOptions::window("Notes", turbodot::gogo::SizeEpx::new(960.0, 640.0)), program()?)
}

/// Opens the program as an Android app, from TurboDot's activity.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: turbodot::android::AndroidApp) {
    // The title tags the program's lines in the phone's log.
    let options: turbodot::StartOptions = turbodot::StartOptions { title: "Notes".to_string(), ..turbodot::StartOptions::default() };
    turbodot::start_on_android(app, options, program().expect("the pages can be shown"));
}

#[cfg(test)]
mod tests {
    use turbodot::Program;
    use turbodot::prelude::*;
    use turbodot::gogo::{Buttons, EventKind, Mods, Phase, PxPerDp, RectEpx, Visibility};
    use turbodot::orientation::DeviceOrientation;
    use turbodot::screen::{EdgesEpx, Screen, SizeEpx};

    use super::*;
    use crate::clear_page::ClearPage;
    use crate::dropped_page::DroppedPage;
    use crate::edit_page::EditPage;
    use crate::footer_page::FooterPage;
    use crate::toast_page::{TOAST_SEC, ToastPage};
    use crate::paper_page::{LINE, LINE_EVERY_TEXELS, PAPER, PAPER_SIDE_TEXELS, PaperPage};
    use crate::settings_page::{MADE_PICTURE_COLOR, MADE_PICTURE_SIDE_PX, SettingsPage};
    use crate::ui::{answer_part, asking_page, clear_page, dropped_page, edit_page, footer_page, home_page, settings_page, sheet_layer, stacked_page, tags_page, toast_page, waiting_page};

    const HOME: home_page::Names = home_page::NAMES;
    const CLEAR: clear_page::Names = clear_page::NAMES;
    const DROPPED: dropped_page::Names = dropped_page::NAMES;
    const EDIT: edit_page::Names = edit_page::NAMES;
    const SETTINGS: settings_page::Names = settings_page::NAMES;
    const FOOTER: footer_page::Names = footer_page::NAMES;
    const TOAST: toast_page::Names = toast_page::NAMES;
    const STACKED: stacked_page::Names = stacked_page::NAMES;
    const ASKING: asking_page::Names = asking_page::NAMES;
    const ANSWER: answer_part::Names = answer_part::NAMES;

    /// Counts the test binary's heap allocations
    /// (`a_signal_and_a_call_into_a_child_page_allocate_nothing`).
    #[global_allocator]
    static ALLOC: turbodot::alloc_count::CountingAlloc = turbodot::alloc_count::CountingAlloc;

    /// Size tests lay pages out for, in epx.
    const SIZE_EPX: SizeEpx = SizeEpx::new(480.0, 640.0);

    /// One frame, `dt` seconds after last.
    fn frame(program: &mut Program<AppState>, dt: f32) {
        program.frame(SIZE_EPX, dt);
    }

    /// Frames until no page is on its way in or out any more.
    fn let_the_slides_end(program: &mut Program<AppState>) {
        for _ in 0..60 {
            frame(program, 0.016);
            if !program.is_page_arriving_or_leaving() {
                return;
            }
        }
        panic!("a page is still on its way after a second");
    }

    /// Program after its first frame.
    fn started(app: AppState) -> Program<AppState> {
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, app, HomePage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        program
    }

    /// Opens settings page from home page, waits for its slide.
    fn open_settings(program: &mut Program<AppState>, t: f64) {
        program.tap(HOME.open_settings, t);
        assert!(program.page::<SettingsPage>().is_some(), "the settings page is on screen");
        let_the_slides_end(program);
    }

    /// One frame of `program` as a window draws it, without its pass:
    /// the drawn pages' pictures uploaded, then their texts shaped.
    fn prepare_frame(program: &mut Program<AppState>, renderer: &mut gogo_wgpu::UiRenderer, gpu: &turbodot::Gpu) {
        program.gpu_draw(renderer, gpu);
        let px_per_epx: PxPerEpx = program.px_per_epx();
        let size_px: WholeSizePx = (program.size() * px_per_epx).to_whole();
        renderer.prepare_pages(&gpu.device, &gpu.queue, &*program, px_per_epx, size_px, &mut program.assets().text.borrow_mut(), program.assets().locale.as_deref());
    }

    /// Warms until no piece is left, as a loop does while the user
    /// rests.
    ///
    /// Returns how many pieces had more left after them.
    fn warm_until_done(program: &mut Program<AppState>, renderer: &mut gogo_wgpu::UiRenderer, gpu: &turbodot::Gpu) -> u32 {
        let deadline: std::time::Instant = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut pieces: u32 = 0;
        while program.warm_piece(renderer, gpu) {
            pieces += 1;
            assert!(std::time::Instant::now() < deadline, "warming never ended");
            std::thread::yield_now();
        }
        pieces
    }

    /// Text work and picture uploads of the settings page's first open:
    /// its first frame, drawn right after the tap.
    fn first_open_of_settings(program: &mut Program<AppState>, renderer: &mut gogo_wgpu::UiRenderer, gpu: &turbodot::Gpu) -> (gogo_text::TextWork, usize) {
        let _ = program.assets().text.borrow_mut().take_work();
        let to_decode_before: usize = program.assets().images.pending_count();
        program.tap(HOME.open_settings, 1.0);
        frame(program, 0.016);
        prepare_frame(program, renderer, gpu);
        let work: gogo_text::TextWork = program.assets().text.borrow_mut().take_work();
        (work, to_decode_before - program.assets().images.pending_count())
    }

    /// A cached page made ahead and marked `HINT_PRELOAD` is warmed
    /// while the user rests: at its first open its frame shapes only
    /// the text its `show` wrote, and decodes no picture. The same open
    /// with no warming shapes every text of the page and has its banner
    /// still to decode.
    ///
    /// Needed because a page made ahead is laid out, but nothing asks
    /// for its text or its pictures before it is drawn: its first open
    /// had a slow frame all the same.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_marked_page_made_ahead_is_warm_at_its_first_open() {
        use turbodot::wgpu;
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");

        // No warming: what the open costs.
        let mut cold: Program<AppState> = started(AppState::default());
        let mut cold_renderer: gogo_wgpu::UiRenderer = gogo_wgpu::UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
        frame(&mut cold, 0.016);
        prepare_frame(&mut cold, &mut cold_renderer, &gpu);
        let banner = cold.assets().images.get("res://assets/banner.jpg").expect("the jpeg");
        let (cold_work, _) = first_open_of_settings(&mut cold, &mut cold_renderer, &gpu);
        assert!(cold_work.shapes_to_draw >= 4 && cold_work.letters_drawn > 0, "the precondition: the page has texts and letters the home page has not: {cold_work:?}");
        assert!(cold.assets().images.pending_bytes(banner).is_some(), "the precondition: its banner is still to decode after its first frame");

        // The same, after the user rested.
        let mut program: Program<AppState> = started(AppState::default());
        let mut renderer: gogo_wgpu::UiRenderer = gogo_wgpu::UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
        frame(&mut program, 0.016);
        prepare_frame(&mut program, &mut renderer, &gpu);
        assert!(program.assets().images.pending_bytes(banner).is_some() && !program.is_loading_pictures(), "a frame asks for no picture of a page that is not drawn");
        let _ = program.assets().text.borrow_mut().take_work();
        warm_until_done(&mut program, &mut renderer, &gpu);
        let warmed: gogo_text::TextWork = program.assets().text.borrow_mut().take_work();
        assert!(warmed.shapes_to_draw >= 3 && warmed.letters_drawn > 0, "the page's texts are shaped and their letters drawn while it waits: {warmed:?}");
        assert!(program.assets().images.pending_bytes(banner).is_none() && renderer.has_image(banner), "its banner is decoded and with the renderer");
        assert!(!program.warm_piece(&mut renderer, &gpu), "a warm page has no piece left");
        assert_eq!(program.assets().text.borrow_mut().take_work(), gogo_text::TextWork::default(), "and a piece does no text work");

        let texels_sent: u64 = renderer.debug_atlas_texels_written();
        let (work, uploaded) = first_open_of_settings(&mut program, &mut renderer, &gpu);
        // `show` writes the count of notes at each open: that one text
        // is new, warm or not.
        assert_eq!(work.shapes_to_draw, 1, "only the text `show` wrote is shaped: {work:?}");
        assert!(work.letters_drawn < cold_work.letters_drawn, "{} letters drawn, {} with no warming", work.letters_drawn, cold_work.letters_drawn);
        assert_eq!(uploaded, 0, "no picture is decoded in the frame");
        assert!(renderer.debug_atlas_texels_written() - texels_sent < 64 * 64 * work.letters_drawn.max(1) as u64, "only the new letters go to the GPU");
    }

    /// A page that is not marked is not warmed, and neither is a marked
    /// page while it is drawn: with the settings page on screen the home
    /// page under it is alive, laid out and not drawn, and a piece does
    /// nothing.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn only_a_marked_page_that_is_not_drawn_is_warmed() {
        use turbodot::wgpu;
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut program: Program<AppState> = started(AppState::default());
        let mut renderer: gogo_wgpu::UiRenderer = gogo_wgpu::UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
        open_settings(&mut program, 1.0);
        prepare_frame(&mut program, &mut renderer, &gpu);
        assert!(program.is_drawn::<SettingsPage>() && !program.is_drawn::<HomePage>(), "the precondition: the marked page is drawn, the home page is not");
        let _ = program.assets().text.borrow_mut().take_work();
        assert!(!program.warm_piece(&mut renderer, &gpu), "no piece");
        assert_eq!(program.assets().text.borrow_mut().take_work(), gogo_text::TextWork::default());
    }

    /// A warm page that is laid out again is warmed again: here the
    /// window got narrower, so its wrapped text has other lines.
    ///
    /// Needed because a page's texts change while nobody sees it: the
    /// language, the screen, a write of its code.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_warm_page_laid_out_again_is_warmed_again() {
        use turbodot::wgpu;
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut program: Program<AppState> = started(AppState::default());
        let mut renderer: gogo_wgpu::UiRenderer = gogo_wgpu::UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
        frame(&mut program, 0.016);
        prepare_frame(&mut program, &mut renderer, &gpu);
        warm_until_done(&mut program, &mut renderer, &gpu);
        assert!(!program.warm_piece(&mut renderer, &gpu), "the precondition: warm");

        program.frame(SizeEpx { w: SIZE_EPX.w - Epx(100.0), h: SIZE_EPX.h }, 0.016);
        prepare_frame(&mut program, &mut renderer, &gpu);
        let _ = program.assets().text.borrow_mut().take_work();
        warm_until_done(&mut program, &mut renderer, &gpu);
        let again: gogo_text::TextWork = program.assets().text.borrow_mut().take_work();
        assert!(again.shapes_to_draw >= 1, "the long text is shaped at its new width: {again:?}");
        // What was kept costs a lookup: no letter is drawn twice.
        assert_eq!(again.letters_drawn, 0, "{again:?}");
    }

    /// A hover that changes a button's look lays out no text and shapes
    /// none: the frame after it draws the button's text from what the
    /// text engine kept.
    ///
    /// Needed for every `when hovered` look: red when a hover lays the
    /// page's texts out again or shapes them again.
    ///
    /// Runs on Windows only: the CPU drawing it compares
    /// (`turbodot::debug_cpu_picture`) is the one a window draws there
    /// while it waits for its GPU.
    #[cfg(target_os = "windows")]
    #[test]
    fn a_hover_lays_out_no_text() {
        let mut program: Program<AppState> = started(AppState::default());
        frame(&mut program, 0.016);
        let before: turbodot::Picture = turbodot::debug_cpu_picture(&mut program).expect("drawn on the CPU");
        let _ = program.assets().text.borrow_mut().take_work();
        let over_add_note: PointEpx = program.ui().layout().expect("laid out").rect(HOME.add_note).center();
        assert!(program.hover(over_add_note), "the precondition: the home page is under the mouse");
        frame(&mut program, 0.016);
        let hovered: turbodot::Picture = turbodot::debug_cpu_picture(&mut program).expect("drawn on the CPU");
        let work: gogo_text::TextWork = program.assets().text.borrow_mut().take_work();
        assert!(hovered.pixels.Bytes != before.pixels.Bytes, "the precondition: the button shows its hovered look");
        assert_eq!((work.texts_laid_out, work.lines_broken_again, work.shapes_to_draw, work.letters_drawn), (0, 0, 0, 0), "{work:?}");
    }

    /// The settings page's file as a part of the home page, marked to
    /// be warmed.
    struct WarmedPart;
    impl Page<AppState> for WarmedPart {
        const PAGE: &'static BuiltPage = &settings_page::PAGE;
        type Handler = settings_page::Handler;
        const HINT_PRELOAD: bool = true;
        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.ui.set_text(SETTINGS.body_text, "Words of a part nobody sees yet.");
        }
        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<settings_page::Handler>) {}
    }

    /// The home page's file with `WarmedPart` in its footer box, and
    /// that box not drawn: it keeps its room.
    struct HomeWithHiddenPart;
    impl Page<AppState> for HomeWithHiddenPart {
        const PAGE: &'static BuiltPage = &home_page::PAGE;
        type Handler = home_page::Handler;
        fn loaded(&mut self, host: &mut Host<AppState>) {
            let PageUi { page, runtime, .. } = &mut *host.ui;
            runtime.set_visibility(page, HOME.footer, Visibility::SpaceOnly);
            host.nav.set_child_page(HOME.footer.node(), WarmedPart);
        }
        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<home_page::Handler>) {}
    }

    /// A marked child page in a box that keeps its room and is not
    /// drawn (`visibility=space_only`) is warmed like a page made
    /// ahead: no frame asks for its pictures while it is not drawn, and
    /// the frame that first draws it shapes no text, draws no letter and
    /// decodes no picture.
    ///
    /// Needed for a dialog a page sets ahead and shows at a tap.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_marked_child_page_in_a_box_that_is_not_drawn_is_warm_when_its_box_shows() {
        use turbodot::wgpu;
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), HomeWithHiddenPart).expect("the pages can be shown");
        let mut renderer: gogo_wgpu::UiRenderer = gogo_wgpu::UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
        let banner = program.assets().images.get("res://assets/banner.jpg").expect("the jpeg");
        frame(&mut program, 0.0);
        for _ in 0..3 {
            frame(&mut program, 0.016);
            prepare_frame(&mut program, &mut renderer, &gpu);
        }
        assert!(program.assets().images.pending_bytes(banner).is_some() && !program.is_loading_pictures(), "a frame asks for no picture of a part that is not drawn");

        let _ = program.assets().text.borrow_mut().take_work();
        warm_until_done(&mut program, &mut renderer, &gpu);
        let warmed: gogo_text::TextWork = program.assets().text.borrow_mut().take_work();
        assert!(warmed.shapes_to_draw >= 3 && warmed.letters_drawn > 0, "the part's texts are shaped while it is not drawn: {warmed:?}");
        assert!(program.assets().images.pending_bytes(banner).is_none() && renderer.has_image(banner), "its banner is decoded and with the renderer");

        // The box shows.
        let texels_sent: u64 = renderer.debug_atlas_texels_written();
        let to_decode: usize = program.assets().images.pending_count();
        {
            let PageUi { page, runtime, .. } = program.ui_mut();
            runtime.set_visibility(page, HOME.footer, Visibility::Visible);
        }
        frame(&mut program, 0.016);
        prepare_frame(&mut program, &mut renderer, &gpu);
        let work: gogo_text::TextWork = program.assets().text.borrow_mut().take_work();
        assert_eq!((work.texts_laid_out, work.shapes_to_draw, work.letters_drawn), (0, 0, 0), "{work:?}");
        assert_eq!(program.assets().images.pending_count(), to_decode, "no picture is decoded in the frame");
        assert_eq!(renderer.debug_atlas_texels_written(), texels_sent, "no letter goes to the GPU");
        assert!(!program.ui().draws.is_empty() && renderer.quad_count() > 0);
    }

    /// Page made ahead of its first open plays its nodes' `on:show` at
    /// that open, once: not while it waits unseen, and not at a later
    /// open, which shows same view.
    ///
    /// Needed because an entrance played when page was made is over
    /// before anyone sees page.
    #[test]
    fn a_page_made_ahead_plays_its_entrances_at_its_first_open() {
        let is_count_coming_in = |program: &Program<AppState>| -> bool { program.ui().runtime.is_on_show_playing(&program.ui().page, SETTINGS.note_count) };
        let mut program: Program<AppState> = started(AppState::default());
        assert_eq!(program.cached_page_count(), 1, "the settings page is made ahead");
        frame(&mut program, 0.016);
        assert!(!program.frame(SIZE_EPX, 0.016), "nothing plays while it waits");

        program.tap(HOME.open_settings, 1.0);
        frame(&mut program, 0.016);
        assert!(is_count_coming_in(&program), "its first open: the count comes in");
        let_the_slides_end(&mut program);
        assert!(program.back());
        let_the_slides_end(&mut program);

        program.tap(HOME.open_settings, 2.0);
        frame(&mut program, 0.016);
        assert!(program.is_page_arriving_or_leaving() && !is_count_coming_in(&program), "a later open: page slides in, the count is as it was");
    }

    /// The home page's menu is a `Popup` its file shows while the "More"
    /// Check is checked. A back request closes it and leaves the page
    /// where it is; the next one is the page's. The page is told of the
    /// first (`Page::back_closed_popup`) and asked the second.
    #[test]
    fn back_closes_a_menu_before_it_leaves_the_page() {
        let is_menu_open = |program: &Program<AppState>| -> bool { !program.ui().kept.look().gone(&program.ui().page, HOME.more_menu) };
        let mut program: Program<AppState> = started(AppState::default());
        assert!(!is_menu_open(&program));
        program.tap(HOME.more, 1.0);
        frame(&mut program, 0.016);
        assert!(is_menu_open(&program) && program.ui().is_checked(HOME.more), "a tap on the Check opens its menu");
        let (check, about): (RectEpx, RectEpx) = (program.ui().layout().expect("laid out").rect(HOME.more), program.ui().layout().expect("laid out").rect(HOME.about_notes));
        assert!(about.bottom() <= check.y + Epx(0.5) && about.w > Epx(0.0), "above the Check: {about:?} over {check:?}");

        program.app_mut().page_log.clear();
        assert!(program.back(), "the menu takes the back request");
        assert_eq!(program.app().page_log, ["home menu closed by back"], "and the page is told, with the call");
        frame(&mut program, 0.016);
        assert!(!is_menu_open(&program) && !program.ui().is_checked(HOME.more), "closed, the Check unchecked");
        assert_eq!(program.depth(), 1, "the page stayed");
        assert!(!program.back(), "the next back request is the first page's: nothing is before it");
        assert_eq!(program.app().page_log, ["home menu closed by back"], "no menu closed: the page is asked, not told");
    }

    /// A Popup of a child page of page on screen takes a back request.
    /// The child page hears its Check's `on:change=`, then page on
    /// screen is told (`Page::back_closed_popup`). `back` of neither is
    /// asked. The next request is asked of page on screen.
    ///
    /// Needed so a page does one thing at every back request (a hint
    /// that goes away at first back) whichever part of it the menu
    /// belongs to.
    #[test]
    fn the_page_on_screen_is_told_when_back_closed_a_menu_of_a_child_page_of_it() {
        /// `home_page.gogo` as a part, its "More" menu open.
        struct MenuPart;
        impl Page<AppState> for MenuPart {
            const PAGE: &'static BuiltPage = &home_page::PAGE;
            type Handler = home_page::Handler;
            fn loaded(&mut self, host: &mut Host<AppState>) {
                host.ui.set_checked(HOME.more, true);
            }
            fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<home_page::Handler>) {
                if matches!(event.handler, home_page::Handler::More(false)) {
                    host.app.page_log.push("part: its Check changed");
                }
            }
            fn back(&mut self, host: &mut Host<AppState>) -> Back {
                host.app.page_log.push("part asked");
                Back::Stay
            }
            fn back_closed_popup(&mut self, host: &mut Host<AppState>) {
                host.app.page_log.push("part told");
            }
        }
        /// `edit_page.gogo` as a first page with the part in its footer.
        struct OuterPage;
        impl Page<AppState> for OuterPage {
            const PAGE: &'static BuiltPage = &edit_page::PAGE;
            type Handler = edit_page::Handler;
            fn loaded(&mut self, host: &mut Host<AppState>) {
                // By its plain node: the box's own name takes the footer page only.
                host.nav.set_child_page(EDIT.footer.node(), MenuPart);
            }
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
            fn back(&mut self, host: &mut Host<AppState>) -> Back {
                host.app.page_log.push("outer asked");
                Back::Stay
            }
            fn back_closed_popup(&mut self, host: &mut Host<AppState>) {
                host.app.page_log.push("outer told");
            }
        }
        let is_menu_open = |program: &Program<AppState>| -> bool {
            let part: &PageUi = program.child_page_ui(EDIT.footer).expect("the part is set");
            !part.kept.look().gone(&part.page, HOME.more_menu)
        };
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), OuterPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        frame(&mut program, 0.016);
        assert!(is_menu_open(&program), "the part's menu shows");

        assert!(program.back(), "the menu takes the back request");
        assert_eq!(program.app().page_log, ["part: its Check changed", "outer told"]);
        frame(&mut program, 0.016);
        assert!(!is_menu_open(&program), "closed");

        assert!(program.back(), "the next one is asked of page on screen, which stays");
        assert_eq!(program.app().page_log, ["part: its Check changed", "outer told", "outer asked"]);
    }

    /// A named Check with no `on:` line calls the handler of its name
    /// once a change, with its new side: a tap that checks it, a back
    /// request that unchecks it.
    ///
    /// Red when the name hears a tap's change and its press too: two
    /// calls a tap, and code that flips a bool in the handler flips it
    /// back.
    #[test]
    fn a_named_checks_handler_is_called_once_a_change_with_its_side() {
        /// `home_page.gogo`, writing down each call of its Check's name.
        struct CheckPage;
        impl Page<AppState> for CheckPage {
            const PAGE: &'static BuiltPage = &home_page::PAGE;
            type Handler = home_page::Handler;
            fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<home_page::Handler>) {
                match event.handler {
                    home_page::Handler::More(true) => host.app.page_log.push("more: checked"),
                    home_page::Handler::More(false) => host.app.page_log.push("more: unchecked"),
                    _ => {}
                }
            }
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), CheckPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        frame(&mut program, 0.016);
        program.tap(HOME.more, 1.0);
        assert_eq!(program.app().page_log, ["more: checked"], "one tap, one call");
        frame(&mut program, 0.016);
        assert!(program.back(), "the menu the Check shows takes the back request");
        assert_eq!(program.app().page_log, ["more: checked", "more: unchecked"]);
    }

    /// A tap on the menu's line reaches the page's code, which closes the
    /// menu by unchecking its Check.
    #[test]
    fn a_tap_on_a_menu_s_line_reaches_the_page() {
        let mut program: Program<AppState> = started(AppState::default());
        program.tap(HOME.more, 1.0);
        frame(&mut program, 0.016);
        program.tap(HOME.about_notes, 2.0);
        frame(&mut program, 0.016);
        assert!(!program.ui().is_checked(HOME.more), "the page unchecked the Check");
        assert!(program.ui().kept.look().gone(&program.ui().page, HOME.more_menu), "and the menu is closed");
        assert_eq!(program.layer_ui::<ToastPage>().expect("the toast").text_of(TOAST.message), Some("Notes, a TurboDot example"), "and told the toast what to say");
    }

    /// On a phone's screen, 360 epx wide, every button of the home page
    /// is whole inside the page's padding: the ones that do not fit
    /// the first line are on a second.
    ///
    /// Needed because the buttons were one Row, laid out for a PC's
    /// window: on a phone the menu's button was cut at the screen's
    /// right edge.
    #[test]
    fn the_home_pages_buttons_fit_a_phones_width() {
        const PHONE_EPX: SizeEpx = SizeEpx::new(360.0, 640.0);
        const PADDING_EPX: f32 = 16.0;
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), HomePage).expect("the pages can be shown");
        program.frame(PHONE_EPX, 0.0);
        let layout = program.ui().layout().expect("laid out");
        let buttons: [(&str, RectEpx); 5] = [
            ("Add note", layout.rect(HOME.add_note)),
            ("Settings", layout.rect(HOME.open_settings)),
            ("Drop all", layout.rect(HOME.clear_notes)),
            ("Paper", layout.rect(HOME.open_paper)),
            ("More", layout.rect(HOME.more)),
        ];
        for (name, rect) in buttons {
            assert!(rect.x.0 >= PADDING_EPX && rect.x.0 + rect.w.0 <= PHONE_EPX.w.0 - PADDING_EPX, "{name} is inside the page: {rect:?}");
            assert!(rect.y.0 + rect.h.0 <= PHONE_EPX.h.0 - PADDING_EPX, "{name} is above the page's bottom: {rect:?}");
        }
        assert!(buttons[4].1.y > buttons[0].1.y, "the menu's button is on a second line: {buttons:?}");
    }

    #[test]
    fn the_program_opens_on_the_notes_with_the_settings_page_made_ahead() {
        let program: Program<AppState> = started(AppState::default());
        assert_eq!(program.depth(), 1);
        assert!(program.page::<HomePage>().is_some());
        assert_eq!(program.ui().rows(HOME.notes).len(), 0);
        assert_eq!(program.cached_page_count(), 1, "the settings page is made ahead of its first open");
        assert_eq!(program.drawn_page_count(), 1, "a cached page is not drawn");
    }

    /// Save keeps note and goes back. Home page writes its list again
    /// when it comes back into view.
    #[test]
    fn a_saved_note_is_in_the_list_on_the_way_back() {
        let mut program: Program<AppState> = started(AppState::default());
        program.tap(HOME.add_note, 1.0);
        assert_eq!(program.depth(), 2);
        assert!(program.page::<EditPage>().is_some());
        assert_eq!(program.ui().text_of(EDIT.title), Some("Note 1"));
        let_the_slides_end(&mut program);

        program.tap(EDIT.save_note, 2.0);
        assert_eq!(program.depth(), 1);
        assert_eq!(program.app().notes, ["Note 1"]);
        assert_eq!(program.ui().rows(HOME.notes).len(), 1);
        let_the_slides_end(&mut program);
        assert_eq!(program.drawn_page_count(), 1, "the edit page is freed");
    }

    /// First back request on unsaved note stays and shows warning. Second
    /// one drops the note.
    #[test]
    fn back_on_a_note_that_is_not_saved_stays_once() {
        let mut program: Program<AppState> = started(AppState::default());
        program.tap(HOME.add_note, 1.0);
        let_the_slides_end(&mut program);
        let hidden: RectEpx = program.ui().layout().expect("laid out").rect(EDIT.unsaved);
        assert_eq!(hidden.h, Epx(0.0), "the warning takes no space before it is shown");

        assert!(program.back(), "the page used the request");
        assert_eq!(program.depth(), 2, "and stayed");
        frame(&mut program, 0.016);
        assert!(program.ui().layout().expect("laid out").rect(EDIT.unsaved).h > Epx(0.0), "the warning shows");

        assert!(program.back());
        assert_eq!(program.depth(), 1);
        assert!(program.app().notes.is_empty());
    }

    /// Cached page opened again shows same view: text scrolled to same
    /// place. Takes over opener's value.
    #[test]
    fn the_settings_page_is_shown_again_as_it_was_left() {
        let mut program: Program<AppState> = started(AppState::default());
        open_settings(&mut program, 1.0);
        assert_eq!((program.depth(), program.cached_page_count()), (2, 0));
        assert_eq!(program.ui().text_of(SETTINGS.note_count), Some("0 notes when this page was opened"));
        program.ui_mut().set_scroll(SETTINGS.body, PointEpx::new(0.0, 200.0));
        frame(&mut program, 0.016);
        assert_eq!(program.ui().scroll_of(SETTINGS.body), PointEpx::new(0.0, 200.0), "the text is long enough to scroll");

        program.tap(SETTINGS.go_back, 2.0);
        let_the_slides_end(&mut program);
        assert_eq!((program.depth(), program.cached_page_count()), (1, 1), "the page is cached, not freed");

        program.tap(HOME.add_note, 3.0);
        let_the_slides_end(&mut program);
        program.tap(EDIT.save_note, 4.0);
        let_the_slides_end(&mut program);

        open_settings(&mut program, 5.0);
        assert_eq!((program.depth(), program.cached_page_count()), (2, 0));
        assert_eq!(program.ui().scroll_of(SETTINGS.body), PointEpx::new(0.0, 200.0), "the same page: its text is where it was left");
        assert_eq!(program.page::<SettingsPage>().map(SettingsPage::note_count), Some(1), "`reopened` took the new count over");
        assert_eq!(program.ui().text_of(SETTINGS.note_count), Some("1 notes when this page was opened"));
    }

    /// Page cache off: nothing made ahead, cached page freed on back as
    /// any page.
    #[test]
    fn a_device_short_of_memory_caches_no_page() {
        let mut program: Program<AppState> = started(AppState { is_memory_short: true, ..AppState::default() });
        assert_eq!(program.cached_page_count(), 0, "nothing is made ahead");
        open_settings(&mut program, 1.0);
        program.ui_mut().set_scroll(SETTINGS.body, PointEpx::new(0.0, 200.0));
        frame(&mut program, 0.016);
        assert!(program.back());
        let_the_slides_end(&mut program);
        assert_eq!(program.cached_page_count(), 0, "the page is freed");

        open_settings(&mut program, 2.0);
        assert_eq!(program.ui().scroll_of(SETTINGS.body), PointEpx::new(0.0, 0.0), "a new page");
    }

    /// `free_cached_pages` frees cached page. Next open makes it again.
    #[test]
    fn free_cached_pages_frees_the_cached_page() {
        let mut program: Program<AppState> = started(AppState::default());
        assert_eq!(program.cached_page_count(), 1);
        program.free_cached_pages();
        assert_eq!(program.cached_page_count(), 0);
        open_settings(&mut program, 1.0);
        assert_eq!(program.depth(), 2);
        assert!(program.ui().text_of(SETTINGS.body_text).is_some_and(|text| text.starts_with("Line 1 ")), "`loaded` ran for the new page");
    }

    /// `free_cached_page` frees cached page of one type. Other cached
    /// pages stay; page on back stack is not freed.
    #[test]
    fn free_cached_page_frees_the_cached_page_of_that_type_alone() {
        /// `edit_page.gogo` as a second cached page.
        struct CachedEdit;
        impl CachedPage<AppState> for CachedEdit {
            const PAGE: &'static BuiltPage = &edit_page::PAGE;
            type Handler = edit_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
            fn reopened(&mut self, _fresh: CachedEdit) {}
        }
        let mut program: Program<AppState> = started(AppState::default());
        open_settings(&mut program, 1.0);
        assert!(!program.free_cached_page::<SettingsPage>(), "page on back stack is not freed");
        program.ui_mut().set_scroll(SETTINGS.body, PointEpx::new(0.0, 200.0));
        frame(&mut program, 0.016);
        assert!(program.back());
        let_the_slides_end(&mut program);
        program.go(CachedEdit);
        let_the_slides_end(&mut program);
        assert!(program.back());
        let_the_slides_end(&mut program);
        assert_eq!(program.cached_page_count(), 2, "both pages cached");

        assert!(program.free_cached_page::<CachedEdit>());
        assert_eq!(program.cached_page_count(), 1, "the settings page stays cached");
        assert!(!program.free_cached_page::<CachedEdit>(), "no page of that type is left");

        open_settings(&mut program, 2.0);
        assert_eq!(program.ui().scroll_of(SETTINGS.body), PointEpx::new(0.0, 200.0), "the same settings page");
    }

    /// Page reads device's facts from its host: fixed ones in a program
    /// with no loop, then the ones a test hands the program.
    #[test]
    fn a_page_reads_the_devices_facts_from_its_host() {
        use std::sync::Arc;
        use turbodot::{FixedDeviceFacts, LocalDate, Os};
        let mut program: Program<AppState> = started(AppState::default());
        let mut read: Option<(LocalDate, Option<String>, Os)> = None;
        assert!(program.with_page::<HomePage>(|_, host| read = Some((host.device.local_date(), host.device.system_language(), host.device.os()))));
        assert_eq!(read, Some((LocalDate { year: 1970, month: 1, day: 1 }, None, Os::current())), "no loop: the same every run");

        program.set_device(Arc::new(FixedDeviceFacts { local_date: LocalDate { year: 2031, month: 1, day: 2 }, system_language: Some("de".to_string()), os: Os::Android, ..FixedDeviceFacts::default() }));
        assert!(program.with_page::<HomePage>(|_, host| read = Some((host.device.local_date(), host.device.system_language(), host.device.os()))));
        assert_eq!(read, Some((LocalDate { year: 2031, month: 1, day: 2 }, Some("de".to_string()), Os::Android)));
    }

    /// Page switches program's language with `host.language.set`: pages
    /// show the texts app's function gives for the tag, every live page
    /// hears of it, a tag with no texts shows the files' own, and `None`
    /// follows the device.
    #[test]
    fn a_page_switches_the_programs_language_and_every_live_page_hears_it() {
        use std::sync::Arc;
        use turbodot::gogo::Locale;
        use turbodot::script_fonts::ScriptFont;
        use turbodot::FixedDeviceFacts;
        /// `edit_page.gogo` as a page that writes down each language
        /// change it hears.
        struct Listener;
        impl Page<AppState> for Listener {
            const PAGE: &'static BuiltPage = &edit_page::PAGE;
            type Handler = edit_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
            fn language_changed(&mut self, host: &mut Host<AppState>) {
                assert_eq!(host.language.shown().is_some(), host.ui.runtime.locale.is_some(), "`shown` names the language the nodes have");
                host.app.page_log.push(if host.ui.runtime.locale.is_some() { "heard a translation" } else { "heard the files' texts" });
            }
        }
        let heard = |program: &Program<AppState>, what: &str| -> usize { program.app().page_log.iter().filter(|line| **line == what).count() };
        let mut program: Program<AppState> = started(AppState::default());
        // App has texts for Bulgarian only.
        program.set_translations("en", |tag| (tag == "bg").then(|| Locale::english(crate::ui::KEYS)));
        program.go(Listener);
        let_the_slides_end(&mut program);
        assert!(program.shown_language().is_none() && program.ui().runtime.locale.is_none(), "nothing asked for, and the fixed device says no language");

        let mut seen: (Option<String>, Option<String>) = (None, None);
        assert!(program.with_page::<Listener>(|_, host| {
            host.language.set(Some("bg"));
            seen = (host.language.picked().map(str::to_string), host.language.shown().map(str::to_string));
        }));
        assert_eq!(seen, (None, None), "carried out once the page's function has returned");
        assert_eq!((program.language(), program.shown_language()), (Some("bg"), Some("bg")));
        assert!(program.ui().runtime.locale.is_some(), "the page has the texts before any frame");
        assert_eq!(heard(&program, "heard a translation"), 1, "its nodes had the texts when it heard");
        assert!(program.with_page::<Listener>(|_, host| seen = (host.language.picked().map(str::to_string), host.language.shown().map(str::to_string))));
        assert_eq!(seen, (Some("bg".to_string()), Some("bg".to_string())));

        // Same tag again: nothing is loaded, no page is told.
        program.set_language(Some("bg"));
        assert_eq!(heard(&program, "heard a translation"), 1);

        // A language app has no texts for: the files' own.
        assert!(program.with_page::<Listener>(|_, host| host.language.set(Some("sv"))));
        assert_eq!((program.language(), program.shown_language()), (Some("sv"), None));
        assert!(program.ui().runtime.locale.is_none());
        assert_eq!(heard(&program, "heard the files' texts"), 1);

        // No pick: the device's language, also one handed over later.
        program.set_language(None);
        assert_eq!((program.language(), program.shown_language()), (None, None), "the fixed device says none");
        program.set_device(Arc::new(FixedDeviceFacts { system_language: Some("bg".to_string()), ..FixedDeviceFacts::default() }));
        frame(&mut program, 0.016);
        assert_eq!((program.language(), program.shown_language()), (None, Some("bg")), "the new device's language, from the next frame");
        assert_eq!(heard(&program, "heard a translation"), 2);

        // A page loads the font of a script it writes itself: Spanish
        // needs none beyond the page fonts.
        let mut font: Option<ScriptFont> = None;
        assert!(program.with_page::<Listener>(|_, host| font = Some(host.fonts.load_script_font("es", false))));
        assert_eq!(font, Some(ScriptFont::Covered));
    }

    /// Cached page whose `stays_cached` says false is freed once it has
    /// left; other cached pages stay, and so does that page while its
    /// `stays_cached` says true.
    #[test]
    fn a_cached_page_that_does_not_stay_cached_is_freed_once_it_has_left() {
        /// `edit_page.gogo` as a cached page too big for a phone short
        /// of memory.
        struct BigEdit;
        impl CachedPage<AppState> for BigEdit {
            const PAGE: &'static BuiltPage = &edit_page::PAGE;
            type Handler = edit_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
            fn reopened(&mut self, _fresh: BigEdit) {}
            fn stays_cached(&self, app: &AppState) -> bool {
                !app.is_memory_short
            }
            fn left(&mut self, host: &mut Host<AppState>) {
                host.app.page_log.push("big edit left");
            }
        }
        let mut program: Program<AppState> = started(AppState::default());
        assert_eq!(program.cached_page_count(), 1, "the settings page, made ahead");
        program.go(BigEdit);
        let_the_slides_end(&mut program);
        assert!(program.back());
        let_the_slides_end(&mut program);
        assert_eq!(program.cached_page_count(), 2, "memory is not short: the big page is cached");

        program.app_mut().is_memory_short = true;
        program.app_mut().page_log.clear();
        program.go(BigEdit);
        let_the_slides_end(&mut program);
        assert_eq!(program.cached_page_count(), 1, "the cached big page is the one on screen");
        let live_with_big_page: usize = program.live_page_count();
        assert!(program.back());
        let_the_slides_end(&mut program);
        assert_eq!(program.app().page_log.first(), Some(&"big edit left"), "`left` ran before the page was freed");
        assert_eq!(program.live_page_count(), live_with_big_page - 1, "freed, not cached");
        assert_eq!(program.cached_page_count(), 1, "the settings page stays cached");
    }

    /// Cached page opened again while still sliding out is the same page:
    /// slide stops, page is neither cached nor made a second time.
    #[test]
    fn a_cached_page_opened_again_while_it_slides_out_is_the_same_page() {
        let mut program: Program<AppState> = started(AppState::default());
        open_settings(&mut program, 1.0);
        program.ui_mut().set_scroll(SETTINGS.body, PointEpx::new(0.0, 150.0));
        frame(&mut program, 0.016);

        assert!(program.back());
        frame(&mut program, 0.016);
        assert!(program.is_page_arriving_or_leaving(), "the settings page is on its way out");
        program.tap(HOME.open_settings, 2.0);
        assert_eq!((program.depth(), program.cached_page_count()), (2, 0));
        let_the_slides_end(&mut program);
        assert_eq!(program.ui().scroll_of(SETTINGS.body), PointEpx::new(0.0, 150.0), "the same page");
        assert_eq!((program.cached_page_count(), program.drawn_page_count()), (0, 1));
    }

    /// Home page stays drawn under an overlay page, also after overlay
    /// slid in. Under a fullscreen page it does not (tests above).
    #[test]
    fn the_page_under_an_overlay_stays_drawn() {
        let mut program: Program<AppState> = started(AppState { notes: vec!["Note 1".to_string()], ..AppState::default() });
        program.tap(HOME.clear_notes, 1.0);
        assert!(program.page::<ClearPage>().is_some());
        let_the_slides_end(&mut program);
        assert_eq!((program.depth(), program.drawn_page_count()), (2, 2), "home page shows under the overlay");

        program.tap(CLEAR.keep_notes, 2.0);
        let_the_slides_end(&mut program);
        assert_eq!((program.depth(), program.drawn_page_count()), (1, 1));
        assert_eq!(program.app().notes.len(), 1, "Keep drops nothing");

        program.tap(HOME.clear_notes, 3.0);
        let_the_slides_end(&mut program);
        program.tap(CLEAR.clear_all, 4.0);
        assert!(program.app().notes.is_empty());
        let_the_slides_end(&mut program);
        program.tap(DROPPED.got_it, 5.0);
        assert_eq!(program.ui().rows(HOME.notes).len(), 0, "home page wrote its list again");
    }

    /// A screen reader reads what a person sees: the page with its child page
    /// in place, and under a dialog the dialog alone. What it presses, the
    /// page hears as a tap.
    ///
    /// Red when a reader goes on reading the page a dialog covers.
    #[test]
    fn a_reader_reads_and_presses_what_shows() {
        use turbodot::gogo::access::AccessAsk;
        let press = |program: &mut Program<AppState>, words: &str| {
            let (page, node) = program.access_nodes().into_iter().find(|(_, node)| node.name == words).unwrap_or_else(|| panic!("{words:?} in\n{}", program.access_outline()));
            program.carry_out_ask(page, node.node, &AccessAsk::Press);
            let_the_slides_end(program);
        };
        let mut program: Program<AppState> = started(AppState { notes: vec!["Buy milk".to_string()], ..AppState::default() });
        // The last page is the toast's layer, which says nothing now.
        let home: &str = "Page\n  Text \"Notes\"\n  PickList\n    PickRow \"Buy milk\" 1 of 1\n  Button \"Add note\"\n  Button \"Settings\"\n  Button \"Drop all\"\n  Button \"Paper\"\n  Check \"More\" off\n  ChildPage\n    Page\n      Text \"1 notes\"\n      Button \"Add sample\"\nPage\n";
        assert_eq!(program.access_outline(), home);
        press(&mut program, "Drop all");
        assert_eq!(program.access_outline(), "Page\n  Text \"Drop every note?\"\n  Button \"Drop all\"\n  Button \"Keep\"\nPage\n");
        press(&mut program, "Keep");
        assert_eq!(program.access_outline(), home);
        press(&mut program, "Add sample");
        assert_eq!(program.app().notes.len(), 2);
    }

    /// Page opened in place of another: that one leaves unasked, and
    /// back from the new page shows the page under both.
    ///
    /// Needed for a dialog that leads to another: user closes one
    /// dialog, not a pile.
    #[test]
    fn a_page_opened_in_place_of_another_takes_its_place() {
        let mut program: Program<AppState> = started(AppState { notes: vec!["Note 1".to_string()], ..AppState::default() });
        let live_at_home: usize = program.live_page_count();
        program.tap(HOME.clear_notes, 1.0);
        let_the_slides_end(&mut program);

        program.tap(CLEAR.clear_all, 2.0);
        assert!(program.page::<DroppedPage>().is_some(), "the new page is on screen");
        assert_eq!(program.depth(), 2, "in the clear page's place, not over it");
        // The new page is in place at once, and the clear page's
        // `forward_exit` is empty: nothing to stay on screen for.
        assert!(!program.is_page_arriving_or_leaving() && !program.is_drawn::<ClearPage>(), "the clear page is off screen at once");
        assert_eq!(program.live_page_count(), live_at_home + 1, "the clear page is freed");
        assert_eq!(program.app().page_log.last(), Some(&"clear left"), "its `left` ran, with no back request asked of it");

        assert!(program.back());
        assert!(program.page::<HomePage>().is_some(), "back shows the page under both");
        assert_eq!(program.ui().rows(HOME.notes).len(), 0, "which the clear page told to write its list again");
    }

    /// Page is told when it arrived (in place, no page sliding) and when
    /// it left (off screen), with its child pages. Cached page too.
    ///
    /// Needed for what must wait for a slide's end: a native view shown
    /// at open is on screen before the page it belongs to.
    #[test]
    fn a_page_is_told_when_it_arrived_and_when_it_left() {
        let mut program: Program<AppState> = started(AppState::default());
        assert_eq!(program.app().page_log, ["home arrived", "footer arrived"], "first page arrives with no slide");

        program.app_mut().page_log.clear();
        program.tap(HOME.add_note, 1.0);
        frame(&mut program, 0.016);
        assert_eq!(program.app().page_log, [""; 0], "nothing while the edit page slides in");
        let_the_slides_end(&mut program);
        assert_eq!(program.app().page_log, ["edit arrived", "footer arrived"], "at its slide's end, with its own footer");

        program.app_mut().page_log.clear();
        program.back();
        program.back();
        frame(&mut program, 0.016);
        assert_eq!(program.app().page_log, [""; 0], "nothing while it slides out");
        let_the_slides_end(&mut program);
        assert_eq!(program.app().page_log, ["edit left", "home arrived", "footer arrived"], "page that left first, then page that shows");

        // Back before the slide in ended: page never arrived, and home
        // page arrives again.
        program.app_mut().page_log.clear();
        program.tap(HOME.add_note, 2.0);
        frame(&mut program, 0.016);
        program.back();
        program.back();
        let_the_slides_end(&mut program);
        assert_eq!(program.app().page_log, ["edit left", "home arrived", "footer arrived"]);

        // Cached page: `left` each time it slid out, and it stays cached.
        program.app_mut().page_log.clear();
        open_settings(&mut program, 3.0);
        program.back();
        let_the_slides_end(&mut program);
        assert_eq!(program.app().page_log, ["settings arrived", "settings left", "home arrived", "footer arrived"]);
        assert_eq!(program.cached_page_count(), 1);
    }

    /// Page on screen hears `covered` when a page opens over it, with its
    /// child pages, whoever opens it (`Nav::go`, `Program::go`); `show`
    /// when that page starts to leave; `arrived` once it is off screen. A
    /// page put in place of the one over it (`Nav::replace`) is no new
    /// cover. Cached page too.
    ///
    /// Needed for what belongs to a page alone and must not show under a
    /// page over it: a main screen's bars, its ad banner.
    #[test]
    fn a_page_hears_when_a_page_opens_over_it() {
        /// `home_page.gogo` with the part in its footer, telling its calls.
        /// Its "add note" opens the edit page.
        struct UnderPage;
        impl Page<AppState> for UnderPage {
            const PAGE: &'static BuiltPage = &home_page::PAGE;
            type Handler = home_page::Handler;
            fn loaded(&mut self, host: &mut Host<AppState>) {
                // By its plain node: the box's own name takes the footer page only.
                host.nav.set_child_page(HOME.footer.node(), PartPage);
            }
            fn show(&mut self, host: &mut Host<AppState>) {
                host.app.page_log.push("under shown");
            }
            fn covered(&mut self, host: &mut Host<AppState>) {
                host.app.page_log.push("under covered");
            }
            fn arrived(&mut self, host: &mut Host<AppState>) {
                host.app.page_log.push("under arrived");
            }
            fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<home_page::Handler>) {
                if matches!(event.handler, home_page::Handler::AddNote) {
                    host.nav.go(EditPage::new(0));
                }
            }
        }
        /// `footer_page.gogo` as the under page's child page, telling its
        /// calls.
        struct PartPage;
        impl Page<AppState> for PartPage {
            const PAGE: &'static BuiltPage = &footer_page::PAGE;
            type Handler = footer_page::Handler;
            fn show(&mut self, host: &mut Host<AppState>) {
                host.app.page_log.push("part shown");
            }
            fn covered(&mut self, host: &mut Host<AppState>) {
                host.app.page_log.push("part covered");
            }
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<footer_page::Handler>) {}
        }
        /// `settings_page.gogo` as a cached page, telling when it is
        /// covered.
        struct CachedUnderPage;
        impl CachedPage<AppState> for CachedUnderPage {
            const PAGE: &'static BuiltPage = &settings_page::PAGE;
            type Handler = settings_page::Handler;
            fn covered(&mut self, host: &mut Host<AppState>) {
                host.app.page_log.push("cached covered");
            }
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<settings_page::Handler>) {}
            fn reopened(&mut self, _fresh: CachedUnderPage) {}
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), UnderPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        program.app_mut().page_log.clear();

        program.tap(HOME.add_note, 1.0);
        assert!(program.page::<EditPage>().is_some(), "the page's own tap opened the edit page");
        assert_eq!(program.app().page_log, ["under covered", "part covered"], "as the page opens, before it is in place");
        let_the_slides_end(&mut program);
        assert_eq!(program.app().page_log, ["under covered", "part covered", "edit arrived", "footer arrived"], "once, then the edit page arrives");
        program.back();
        program.back();
        let_the_slides_end(&mut program);

        program.app_mut().page_log.clear();
        program.go(ClearPage);
        assert_eq!(program.app().page_log, ["under covered", "part covered"], "the host's open too");
        let_the_slides_end(&mut program);

        program.app_mut().page_log.clear();
        assert!(program.back());
        assert_eq!(program.app().page_log, ["under shown", "part shown"], "as the page over it starts to leave");
        let_the_slides_end(&mut program);
        assert_eq!(program.app().page_log, ["under shown", "part shown", "clear left", "under arrived"], "then once it is off screen");

        program.go(ClearPage);
        let_the_slides_end(&mut program);
        program.app_mut().page_log.clear();
        program.tap(CLEAR.clear_all, 2.0);
        assert!(program.page::<DroppedPage>().is_some(), "a page in place of the clear page");
        let_the_slides_end(&mut program);
        assert_eq!(program.app().page_log, ["clear left"], "still covered: no new call");
        program.back();
        let_the_slides_end(&mut program);

        program.go(CachedUnderPage);
        let_the_slides_end(&mut program);
        program.app_mut().page_log.clear();
        program.go(ClearPage);
        assert_eq!(program.app().page_log, ["cached covered"], "a cached page hears it too");
    }

    /// Program follows its pages' files in a folder its host names: a
    /// save there shows in the open page.
    ///
    /// Needed on a phone, where the files are not where build read
    /// them.
    #[test]
    fn a_program_follows_page_files_in_a_folder_its_host_names() {
        let folder = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/notes_pages_followed"));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder for the pages' files");
        for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/ui")).expect("the pages' folder") {
            let path = entry.expect("a file").path();
            std::fs::copy(&path, folder.join(path.file_name().expect("a file name"))).expect("the file is copied");
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), HomePage).expect("the pages can be shown");
        program.follow_page_files_in(&folder);
        frame(&mut program, 0.0);
        assert_eq!(program.ui().text_of(HOME.title), Some("Notes"));

        let file = folder.join("home_page.gogo");
        let saved: String = std::fs::read_to_string(&file).expect("the home page's file").replace("text=\"Notes\"", "text=\"My notes\"");
        std::fs::write(&file, saved).expect("the save");
        for _ in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(25));
            frame(&mut program, 0.016);
            if program.ui().text_of(HOME.title) == Some("My notes") {
                return;
            }
        }
        panic!("the save did not show within five seconds: the title reads {:?}", program.ui().text_of(HOME.title));
    }

    /// A program that followed no file, then follows a folder, then another
    /// (`Program::follow_page_files_in`): its open page shows what each
    /// folder's file says at the next frame, with no save.
    ///
    /// Needed by a program that finds its pages' files while it runs.
    #[test]
    fn a_program_follows_a_folder_it_is_handed_while_it_runs() {
        let copy = |name: &str, title: &str| -> std::path::PathBuf {
            let folder = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target")).join(name);
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).expect("a folder for the pages' files");
            for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/ui")).expect("the pages' folder") {
                let path = entry.expect("a file").path();
                std::fs::copy(&path, folder.join(path.file_name().expect("a file name"))).expect("the file is copied");
            }
            let file = folder.join("home_page.gogo");
            let text: String = std::fs::read_to_string(&file).expect("the home page's file").replace("text=\"Notes\"", &format!("text=\"{title}\""));
            std::fs::write(&file, text).expect("the change");
            folder
        };
        let (first, second) = (copy("notes_pages_handed_first", "First notes"), copy("notes_pages_handed_second", "Second notes"));
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), HomePage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        assert_eq!(program.ui().text_of(HOME.title), Some("Notes"));
        program.follow_page_files_in(&first);
        frame(&mut program, 0.016);
        assert_eq!(program.ui().text_of(HOME.title), Some("First notes"));
        program.follow_page_files_in(&second);
        frame(&mut program, 0.016);
        assert_eq!(program.ui().text_of(HOME.title), Some("Second notes"), "the second folder's file, though nothing was saved there");
    }

    /// Page whose file names no anim for its root is in place at once
    /// and gone at once, on back and when another page takes its place.
    /// Page under it does not move.
    ///
    /// Needed because how a page comes and goes is its file's to say:
    /// engine adds no motion of its own.
    #[test]
    fn a_page_whose_file_names_no_anim_comes_and_goes_at_once() {
        /// `dropped_page.gogo` as a dialog that leads to the clear page.
        struct SwapPage;
        impl Page<AppState> for SwapPage {
            const PAGE: &'static BuiltPage = &dropped_page::PAGE;
            type Handler = dropped_page::Handler;
            const KIND: PageKind = PageKind::Overlay;
            fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<dropped_page::Handler>) {
                match event.handler {
                    dropped_page::Handler::GotIt => host.nav.replace(ClearPage),
                }
            }
        }
        /// `stacked_page.gogo` as a fullscreen page over the home page: its
        /// file names no `page_transition`.
        struct BarePage;
        impl Page<AppState> for BarePage {
            const PAGE: &'static BuiltPage = &stacked_page::PAGE;
            type Handler = stacked_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<stacked_page::Handler>) {}
        }
        /// `home_page.gogo` as a fullscreen page over the home page: of
        /// its `page_transition` only `back_enter` moves anything.
        struct PlainPage;
        impl Page<AppState> for PlainPage {
            const PAGE: &'static BuiltPage = &home_page::PAGE;
            type Handler = home_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<home_page::Handler>) {}
        }
        let mut program: Program<AppState> = started(AppState::default());
        let live_at_home: usize = program.live_page_count();
        program.go(DroppedPage);
        assert!(program.page::<DroppedPage>().is_some());
        assert!(!program.is_page_arriving_or_leaving(), "in place at once");
        frame(&mut program, 0.016);
        assert_eq!(program.ui().drawn_pose(DROPPED.dropped_page), None, "where its file has it, solid");

        program.tap(DROPPED.got_it, 1.0);
        assert!(program.page::<HomePage>().is_some());
        assert!(!program.is_page_arriving_or_leaving(), "gone at once, and the page under it does not move");
        assert_eq!(program.live_page_count(), live_at_home, "freed at once");
        assert!(program.app().page_log.contains(&"dropped left"), "its `left` ran");

        // Fullscreen page with no `page_transition`: the home page under
        // it does not move for it.
        program.go(BarePage);
        frame(&mut program, 0.016);
        assert!(!program.is_page_arriving_or_leaving() && program.drawn_page_count() == 1, "in place at once, over the home page");
        assert!(program.back());
        frame(&mut program, 0.016);
        assert!(!program.is_page_arriving_or_leaving() && program.ui().drawn_pose(HOME.home_page).is_none(), "the home page is there at once, in place");

        // Fullscreen page whose `page_transition` has an empty
        // `back_exit`: it is gone at once, and the home page under it
        // comes back as its own `back_enter` says.
        program.go(PlainPage);
        frame(&mut program, 0.016);
        assert!(!program.is_page_arriving_or_leaving() && program.drawn_page_count() == 1, "in place at once, over the home page");
        assert!(program.back());
        frame(&mut program, 0.016);
        assert!(program.is_page_arriving_or_leaving() && program.ui().drawn_pose(HOME.home_page).is_some_and(|back| back.offset_x < Epx(0.0)), "the home page comes back from the left");
        let_the_slides_end(&mut program);

        program.go(SwapPage);
        frame(&mut program, 0.016);
        program.tap(DROPPED.got_it, 2.0);
        assert!(program.page::<ClearPage>().is_some(), "the clear page takes its place");
        assert!(program.is_page_arriving_or_leaving(), "the clear page comes in as its file says");
        assert_eq!(program.live_page_count(), live_at_home + 2, "the page it took the place of stays under it");
        let_the_slides_end(&mut program);
        assert_eq!(program.live_page_count(), live_at_home + 1, "and is freed once the clear page is in place");
    }

    /// Page comes and goes as its file says: its `forward_enter` plays
    /// as page opens, its `back_exit` as it leaves, and page under a
    /// leaving fullscreen page plays its `back_enter`. Page under stays
    /// drawn for as long as the page over it is on its way.
    #[test]
    fn a_page_comes_and_goes_as_its_file_says() {
        let mut program: Program<AppState> = started(AppState::default());
        program.tap(HOME.open_settings, 1.0);
        frame(&mut program, 0.016);
        let coming: turbodot::pages::PagePose = program.ui().drawn_pose(SETTINGS.settings_page).expect("the settings page is on its way in");
        assert!(coming.offset_x > Epx(40.0) && coming.offset_x < Epx(60.0) && coming.alpha > 0.0 && coming.alpha < 0.2, "from the right, still clear: {coming:?}");
        assert_eq!(program.drawn_page_count(), 2, "the home page shows under it");
        // Engine moves page's finished picture: page's own draw list
        // stays where page is laid out.
        assert!(matches!(program.ui().draws.first(), Some(turbodot::gogo::Draw::Quad { rect, color, .. }) if rect.x == Epx(0.0) && color.0[3] == 255), "the page's own picture is in place, solid: {:?}", program.ui().draws.first());
        let_the_slides_end(&mut program);
        assert_eq!(program.ui().drawn_pose(SETTINGS.settings_page), None, "in place, solid");
        assert_eq!(program.drawn_page_count(), 1, "and covers the home page");

        assert!(program.back());
        frame(&mut program, 0.1);
        assert!(program.is_drawn::<SettingsPage>() && program.is_page_arriving_or_leaving(), "the settings page is on its way out");
        let back: turbodot::pages::PagePose = program.ui().drawn_pose(HOME.home_page).expect("the home page comes back");
        assert!(back.offset_x < Epx(0.0) && back.offset_x > Epx(-30.0) && back.alpha > 0.0, "from the left: {back:?}");
        let_the_slides_end(&mut program);
        assert_eq!(program.ui().drawn_pose(HOME.home_page), None);
        assert_eq!((program.drawn_page_count(), program.cached_page_count()), (1, 1), "the settings page is cached");

        // Cached page comes in again the same way: what its way out
        // moved is not left standing.
        program.tap(HOME.open_settings, 2.0);
        frame(&mut program, 0.016);
        let again: turbodot::pages::PagePose = program.ui().drawn_pose(SETTINGS.settings_page).expect("on its way in again");
        assert!((again.offset_x - coming.offset_x).abs() < Epx(0.01) && (again.alpha - coming.alpha).abs() < 0.01, "{again:?} against {coming:?}");
        let_the_slides_end(&mut program);
        assert_eq!(program.ui().drawn_pose(SETTINGS.settings_page), None);
    }

    /// With page transitions off, a page that slides and fades by its
    /// file stays where it stands and plays the fade alone, for as long
    /// as its file says; no page waits for another. A program that
    /// follows the device does the same on a device whose OS asks for
    /// less motion.
    ///
    /// Red when the page still slides, when a fade no file writes plays,
    /// or a page that opens later (or one that was covered) never hears
    /// of the setting.
    #[test]
    fn a_page_plays_its_opacity_lines_alone_while_page_transitions_are_off() {
        use std::sync::Arc;
        use turbodot::{FixedDeviceFacts, MotionSetting, MotionSettings, OsMotion};
        /// `waiting_page.gogo`: both its exits say `wait_for_completion=true`.
        struct WaitingPage;
        impl Page<AppState> for WaitingPage {
            const PAGE: &'static BuiltPage = &waiting_page::PAGE;
            type Handler = waiting_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<waiting_page::Handler>) {}
        }
        /// `home_page.gogo` as a fullscreen page over the waiting page.
        struct OverPage;
        impl Page<AppState> for OverPage {
            const PAGE: &'static BuiltPage = &home_page::PAGE;
            type Handler = home_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<home_page::Handler>) {}
        }
        for follows_device in [false, true] {
            let mut program: Program<AppState> = started(AppState::default());
            if follows_device {
                program.set_motion_settings(MotionSettings { page_transitions: MotionSetting::OsPreferred, other_anims: MotionSetting::On });
                program.set_device(Arc::new(FixedDeviceFacts { os_motion: OsMotion::Less, ..FixedDeviceFacts::default() }));
            } else {
                program.set_motion_settings(MotionSettings { page_transitions: MotionSetting::Off, other_anims: MotionSetting::On });
            }
            program.tap(HOME.open_settings, 1.0);
            frame(&mut program, 0.016);
            let coming: turbodot::pages::PagePose = program.ui().drawn_pose(SETTINGS.settings_page).expect("the settings page fades in");
            assert!(coming.offset_x == Epx(0.0) && coming.alpha < 0.3, "in place, still clear: {coming:?}");
            assert_eq!(program.drawn_page_count(), 2, "the home page shows through it");
            frame(&mut program, 0.104);
            let half_way: turbodot::pages::PagePose = program.ui().drawn_pose(SETTINGS.settings_page).expect("the settings page still fades in");
            assert!(half_way.offset_x == Epx(0.0) && (half_way.alpha - 0.5).abs() < 0.08, "half way through its file's 0.24 s: {half_way:?}");
            let_the_slides_end(&mut program);
            assert_eq!(program.ui().drawn_pose(SETTINGS.settings_page), None, "in place, solid");

            // The home page was covered while the setting came: it fades
            // in by its file's `back_enter`, where it stands, as the
            // settings page fades out over it.
            assert!(program.back());
            frame(&mut program, 0.08);
            let home: turbodot::pages::PagePose = program.ui().drawn_pose(HOME.home_page).expect("the home page fades in");
            assert!(home.offset_x == Epx(0.0) && (home.alpha - 0.5).abs() < 0.11, "in place, half way through its file's 0.16 s: {home:?}");
            assert!(program.is_drawn::<SettingsPage>() && program.is_page_arriving_or_leaving(), "the settings page fades out");
            let_the_slides_end(&mut program);
            assert_eq!(program.drawn_page_count(), 1);

            // A page made after the setting came fades too, and no page
            // waits for another's exit.
            program.go(WaitingPage);
            frame(&mut program, 0.1);
            let made_later: turbodot::pages::PagePose = program.ui().drawn_pose(waiting_page::NAMES.waiting_page).expect("the waiting page fades in");
            assert!((made_later.alpha - 0.5).abs() < 0.09, "half way through its file's 0.2 s: {made_later:?}");
            let_the_slides_end(&mut program);
            program.go(OverPage);
            frame(&mut program, 0.016);
            assert!(program.is_drawn::<OverPage>(), "the page that opens does not wait for the exit of the one under it");
        }
    }

    /// A page whose exit says `wait_for_completion=true` holds the other
    /// page back: that one is not drawn until the exit is over, then
    /// comes in. A page that opens meanwhile takes both to their ends.
    ///
    /// Red when the other page shows at rest over the one that exits, or
    /// a page left half way keeps what its exit did to it.
    #[test]
    fn a_page_waits_for_the_exit_of_the_other() {
        /// `waiting_page.gogo`: both its exits say `wait_for_completion=true`.
        struct WaitingPage;
        impl Page<AppState> for WaitingPage {
            const PAGE: &'static BuiltPage = &waiting_page::PAGE;
            type Handler = waiting_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<waiting_page::Handler>) {}
        }
        /// `home_page.gogo` as a fullscreen page over the waiting page: in
        /// place at once, gone at once.
        struct OverPage;
        impl Page<AppState> for OverPage {
            const PAGE: &'static BuiltPage = &home_page::PAGE;
            type Handler = home_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<home_page::Handler>) {}
        }
        const WAITING: waiting_page::Names = waiting_page::NAMES;
        let mut program: Program<AppState> = started(AppState::default());
        let live_at_home: usize = program.live_page_count();
        program.go(WaitingPage);
        let_the_slides_end(&mut program);

        // Forward: the waiting page dims first. The home page under it
        // stays hidden, though the waiting page is half clear: nobody
        // went to it.
        program.go(OverPage);
        frame(&mut program, 0.1);
        assert!(program.is_page_arriving_or_leaving() && program.is_drawn::<WaitingPage>() && !program.is_drawn::<OverPage>(), "the page that opens is not drawn while the other exits");
        assert!(!program.is_drawn::<HomePage>() && program.covers_screen(), "the page under the two that move is not drawn");
        frame(&mut program, 0.15);
        frame(&mut program, 0.016);
        assert!(program.is_drawn::<OverPage>() && !program.is_drawn::<WaitingPage>() && !program.is_page_arriving_or_leaving(), "then it is in place, and covers the page under it");

        // Back: the waiting page comes back from where its exit left it.
        assert!(program.back());
        frame(&mut program, 0.1);
        let back: turbodot::pages::PagePose = program.ui().drawn_pose(WAITING.waiting_page).expect("the waiting page comes back");
        assert!(back.alpha > 0.5 && back.alpha < 1.0, "from half clear: {back:?}");
        assert!(!program.is_drawn::<HomePage>() && program.covers_screen(), "the page under it is not drawn while it comes back");
        let_the_slides_end(&mut program);
        assert_eq!(program.ui().drawn_pose(WAITING.waiting_page), None, "solid again: what its exit did is put back");

        // Back again: the home page waits for the exit.
        assert!(program.back());
        frame(&mut program, 0.1);
        assert!(program.is_drawn::<WaitingPage>() && !program.is_drawn::<HomePage>(), "the home page is not drawn while the waiting page exits");
        frame(&mut program, 0.15);
        frame(&mut program, 0.016);
        assert!(program.is_drawn::<HomePage>() && program.is_page_arriving_or_leaving() && program.ui().drawn_pose(HOME.home_page).is_some(), "then it comes back as its file says");
        let_the_slides_end(&mut program);
        assert_eq!(program.live_page_count(), live_at_home, "the waiting page is freed");

        // A page opened while one waits: both ways end at once.
        program.go(WaitingPage);
        let_the_slides_end(&mut program);
        assert!(program.back());
        frame(&mut program, 0.05);
        assert!(!program.is_drawn::<HomePage>(), "the home page waits");
        program.go(OverPage);
        assert!(!program.is_page_arriving_or_leaving() && program.is_drawn::<OverPage>(), "the page that opens is in place at once");
        assert_eq!(program.live_page_count(), live_at_home + 1, "the page that exited is freed, with no frame in between");
        assert!(program.back());
        let_the_slides_end(&mut program);
        assert_eq!(program.ui().drawn_pose(HOME.home_page), None, "and the home page is in place, solid");
    }

    /// A cached page opened again within its slide out is the same page,
    /// and it never left: it hears no `left`, and comes in from where its
    /// way in starts.
    ///
    /// Red when the program takes the leaving page to its end first: the
    /// page would hear `left` and be asked whether it stays cached, for a
    /// page that never left the screen.
    #[test]
    fn a_cached_page_opened_again_while_it_leaves_never_left() {
        let mut program: Program<AppState> = started(AppState::default());
        program.tap(HOME.open_settings, 1.0);
        let_the_slides_end(&mut program);
        let live: usize = program.live_page_count();
        assert!(program.back());
        frame(&mut program, 0.05);
        assert!(program.is_page_arriving_or_leaving() && program.is_drawn::<SettingsPage>(), "the settings page slides out");
        let logged: usize = program.app().page_log.len();

        program.tap(HOME.open_settings, 2.0);
        assert!(program.page::<SettingsPage>().is_some(), "on screen again");
        assert_eq!(program.live_page_count(), live, "the same page, not a new one");
        assert!(!program.app().page_log[logged..].contains(&"settings left"), "it never left: {:?}", &program.app().page_log[logged..]);
        frame(&mut program, 0.016);
        let coming: turbodot::pages::PagePose = program.ui().drawn_pose(SETTINGS.settings_page).expect("on its way in");
        assert!(coming.offset_x > Epx(40.0) && coming.alpha < 0.2, "from the right again, not from where it was: {coming:?}");
        let_the_slides_end(&mut program);
        assert_eq!(program.ui().drawn_pose(SETTINGS.settings_page), None, "in place, solid");
    }

    /// What a page writes when it is told it arrived is laid out in that
    /// same frame.
    ///
    /// Needed because the frame in which a page's way ends may be the
    /// last one a still program asks for: a write laid out a frame
    /// later would show only at next touch.
    #[test]
    fn what_a_page_writes_when_it_arrives_is_laid_out_in_that_frame() {
        /// `settings_page.gogo` as a page that writes a longer title once it is
        /// in place.
        struct ArrivingPage;
        impl Page<AppState> for ArrivingPage {
            const PAGE: &'static BuiltPage = &settings_page::PAGE;
            type Handler = settings_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<settings_page::Handler>) {}
            fn arrived(&mut self, host: &mut Host<AppState>) {
                host.ui.set_text(SETTINGS.title, "Settings, in place now");
            }
        }
        let mut program: Program<AppState> = started(AppState::default());
        program.go(ArrivingPage);
        frame(&mut program, 0.016);
        let short: Epx = program.ui().layout().expect("laid out").rect(SETTINGS.title).w;
        let_the_slides_end(&mut program);
        let long: Epx = program.ui().layout().expect("laid out").rect(SETTINGS.title).w;
        assert!(long > short * 2.0, "the frame its way ended laid the longer title out: {short} then {long}");
    }

    /// `tags_page.gogo` as a page that notes each tap on a tag of its
    /// strip, with the tag's name and the row's place.
    struct TagsPage {
        tapped: Vec<(String, usize)>,
    }
    impl Page<AppState> for TagsPage {
        const PAGE: &'static BuiltPage = &tags_page::PAGE;
        type Handler = tags_page::Handler;
        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<tags_page::Handler>) {
            match event.handler {
                // A keyed repeat: the row's key names the tag; the row's
                // place says which row the repeat made.
                tags_page::Handler::TagTapped(row) => {
                    if let Some(ItemKey::Str(name)) = host.ui.row_key(event.node) {
                        self.tapped.push((name.clone(), row));
                    }
                }
            }
        }
    }

    /// A tap on a row of a list inside a widget reaches the handler the
    /// line that places the widget names, with the row's place, for rows
    /// made after the page was made, and again for rows made in place of
    /// those.
    ///
    /// Needed because a row's nodes are named when the row is made
    /// (`strip/tags/1/tag`): a handler lookup that knows only the names
    /// the page had when it was made dropped the tap, and the user's
    /// pick from such a list did nothing.
    #[test]
    fn a_tap_on_a_row_made_later_inside_a_widget_reaches_the_page() {
        let strip: crate::ui::TagStripNames = tags_page::NAMES.strip;
        let tags = |names: &[&str]| -> Vec<Item> { names.iter().map(|name| Item::Record(vec![("name".to_string(), ItemValue::Str(name.to_string()))])).collect() };
        let mut program: Program<AppState> = started(AppState::default());
        program.go(TagsPage { tapped: Vec::new() });
        frame(&mut program, 0.016);
        program.ui_mut().set_items(strip.tags, &tags(&["red", "green", "blue"])).expect("three names, each once");
        frame(&mut program, 0.016);
        let rows: Vec<NodeId> = program.ui().rows(strip.tags);
        assert_eq!(rows.len(), 3);
        program.tap(rows[1], 2.0);
        assert_eq!(program.page::<TagsPage>().expect("the tags page is on screen").tapped, [("green".to_string(), 1)]);
        // Rows made in place of the first ones: new names again, in rows
        // the repeat had made.
        program.ui_mut().set_items(strip.tags, &tags(&["cyan", "magenta"])).expect("two names, each once");
        frame(&mut program, 0.016);
        let rows: Vec<NodeId> = program.ui().rows(strip.tags);
        let place: usize = program.ui().runtime.row_slots(strip.tags).iter().position(|slot| *slot == rows[0]).expect("a row the repeat made");
        program.tap(rows[0], 3.0);
        assert_eq!(program.page::<TagsPage>().expect("the tags page is on screen").tapped, [("green".to_string(), 1), ("cyan".to_string(), place)]);
    }

    /// Key `PickingPage` names its title's font by.
    const PICKED_FONT_KEY: &str = "picked://bold";

    /// `settings_page.gogo` as a page whose Back button shows the title
    /// in the font under `PICKED_FONT_KEY`. It adds that font first when
    /// `must_add_the_font` says so.
    struct PickingPage {
        must_add_the_font: bool,
    }
    impl Page<AppState> for PickingPage {
        const PAGE: &'static BuiltPage = &settings_page::PAGE;
        type Handler = settings_page::Handler;
        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<settings_page::Handler>) {
            match event.handler {
                settings_page::Handler::GoBack => {
                    let key: Option<FontKey> = if self.must_add_the_font {
                        let bytes: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Bold.ttf")).expect("the font file");
                        Some(host.fonts.add_face(PICKED_FONT_KEY, bytes).expect("the file holds a face"))
                    } else {
                        host.fonts.face_key(PICKED_FONT_KEY)
                    };
                    if let Some(key) = key {
                        host.ui.set_font(SETTINGS.title, &key);
                    }
                }
            }
        }
    }

    /// Page adds a font in the handler of a tap (`host.fonts`), and the
    /// text that names it is laid out in it in the frame of that tap. A
    /// key the page only names, with no face under it, changes nothing.
    ///
    /// Needed for a font the user picks from a list: with no way from a
    /// page to the program's fonts its host adds the font, a frame
    /// later, and the user sees the text change its font one frame
    /// after the rest of the page changed.
    #[test]
    fn a_font_a_page_adds_shows_in_the_frame_of_the_tap() {
        /// Width of the title before the tap on Back and in the frame
        /// of the tap, then whether the program has a face under
        /// `PICKED_FONT_KEY` after it.
        fn title_widths(must_add_the_font: bool) -> (Epx, Epx, bool, Epx) {
            let mut program: Program<AppState> = started(AppState::default());
            program.go(PickingPage { must_add_the_font });
            let_the_slides_end(&mut program);
            let before: Epx = program.ui().layout().expect("laid out").rect(SETTINGS.title).w;
            program.tap(SETTINGS.go_back, 2.0);
            frame(&mut program, 0.016);
            let mut has_face: bool = false;
            assert!(program.with_page::<PickingPage>(|_, host| has_face = host.fonts.face_key(PICKED_FONT_KEY).is_some()));
            let at_tap: Epx = program.ui().layout().expect("laid out").rect(SETTINGS.title).w;
            program.ui_mut().clear_font(SETTINGS.title);
            frame(&mut program, 0.016);
            (before, at_tap, has_face, program.ui().layout().expect("laid out").rect(SETTINGS.title).w)
        }
        let (regular, named_only, has_face, _) = title_widths(false);
        assert!(!has_face, "no page added a face under the key");
        assert_eq!(named_only, regular, "a key no face is under gives no `FontKey`: the title keeps the page's own font");
        let (regular, bold, has_face, cleared) = title_widths(true);
        assert!(has_face);
        assert_eq!(cleared, regular, "`clear_font` puts the title back in the font its file says");
        assert!(bold > regular + Epx(1.0), "the title is laid out in the bold face in the frame of the tap: {regular} then {bold}");
    }

    /// Page reads the device's fonts and puts one of them under a key
    /// (`host.fonts`). Nothing is read before a page asks.
    ///
    /// Needed for a list of the device's fonts in a page: the read
    /// costs hundreds of milliseconds on a phone, so it runs when the
    /// page that shows the list asks, not at start.
    #[test]
    fn a_page_adds_a_font_of_the_device() {
        const DEVICE_FONT_KEY: &str = "device://first";
        let mut program: Program<AppState> = started(AppState::default());
        assert!(program.with_page::<HomePage>(|_, host| {
            assert!(host.fonts.system_families().is_empty(), "nothing is read before a page asks");
            assert!(host.fonts.add_system_face(DEVICE_FONT_KEY, "no such family 0x1234").is_none());
            let family_count: usize = host.fonts.load_system_fonts();
            let families: Vec<String> = host.fonts.system_families();
            assert_eq!(families.len(), family_count);
            assert!(family_count > 0, "this machine has no font");
            assert!(host.fonts.add_system_face(DEVICE_FONT_KEY, "no such family 0x1234").is_none());
            assert!(host.fonts.face_key(DEVICE_FONT_KEY).is_none());
            let added: FontKey = host.fonts.add_system_face(DEVICE_FONT_KEY, &families[0]).unwrap_or_else(|| panic!("{}", families[0]));
            assert_eq!(host.fonts.face_key(DEVICE_FONT_KEY), Some(added), "the key asked for later is the key the add handed out");
        }));
    }

    /// `edit_page.gogo` as a page that makes its footer three times as
    /// tall as its title, from the title's rectangle of this frame, and
    /// notes each call.
    struct FittingPage;
    impl Page<AppState> for FittingPage {
        const PAGE: &'static BuiltPage = &edit_page::PAGE;
        type Handler = edit_page::Handler;
        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
        fn after_layout(&mut self, host: &mut Host<AppState>, layout: &Layout<'_>) {
            host.app.page_log.push("fitting page laid out");
            let title: RectEpx = layout.rect(EDIT.title);
            host.ui.runtime.set_prop(EDIT.footer, prop::HEIGHT, title.h * 3.0);
        }
    }

    /// Page is told once after each layout of it. A rectangle it reads
    /// there is this frame's, and what it writes there shows in this
    /// frame: no frame draws the page with its footer in the old size.
    /// A frame that lays the page out for nothing new makes no call.
    ///
    /// Needed for what a page places from a rectangle of its own layout:
    /// read in `Page::frame`, that rectangle is of the frame before.
    #[test]
    fn a_page_is_told_after_its_layout_and_what_it_writes_then_shows_in_that_frame() {
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), FittingPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        let title: RectEpx = program.ui().layout().expect("laid out").rect(EDIT.title);
        assert!(title.h > Epx(0.0));
        assert_eq!(program.ui().layout().expect("laid out").rect(EDIT.footer).h, title.h * 3.0, "the first frame shows the footer fitted to the title of that frame");
        assert_eq!(program.app().page_log, ["fitting page laid out"], "one call, though the page was laid out twice");

        let_the_slides_end(&mut program);
        let calls_at_rest: usize = program.app().page_log.len();
        frame(&mut program, 0.016);
        frame(&mut program, 0.016);
        assert_eq!(program.app().page_log.len(), calls_at_rest, "a frame that lays nothing out makes no call");

        // A taller title: the footer follows in the frame that lays the
        // title out.
        assert!(program.with_page::<FittingPage>(|_, host| host.ui.runtime.set_prop(EDIT.title, prop::FONT_SIZE, Epx(48.0))));
        frame(&mut program, 0.016);
        let taller: RectEpx = program.ui().layout().expect("laid out").rect(EDIT.title);
        assert!(taller.h > title.h * 1.5, "{} then {}", title.h, taller.h);
        assert_eq!(program.ui().layout().expect("laid out").rect(EDIT.footer).h, taller.h * 3.0);
        assert_eq!(program.app().page_log.len(), calls_at_rest + 1);
    }

    /// `edit_page.gogo` as a page that notes, in each of its calls,
    /// whether it has a layout to read.
    struct LayoutAskingPage;
    impl LayoutAskingPage {
        fn note(host: &mut Host<AppState>, with: &'static str, without: &'static str) {
            let has_layout: bool = host.ui.layout().is_some_and(|layout| layout.rect(EDIT.hint).w > Epx(0.0));
            host.app.page_log.push(if has_layout { with } else { without });
        }
    }
    impl Page<AppState> for LayoutAskingPage {
        const PAGE: &'static BuiltPage = &edit_page::PAGE;
        type Handler = edit_page::Handler;
        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
        fn loaded(&mut self, host: &mut Host<AppState>) {
            LayoutAskingPage::note(host, "loaded: a layout", "loaded: none");
        }
        fn show(&mut self, host: &mut Host<AppState>) {
            LayoutAskingPage::note(host, "show: a layout", "show: none");
        }
        fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
            LayoutAskingPage::note(host, "frame: a layout", "frame: none");
        }
        fn after_layout(&mut self, host: &mut Host<AppState>, layout: &Layout<'_>) {
            let hint: RectEpx = layout.rect(EDIT.hint);
            // The page writes itself while it reads the layout it got.
            host.ui.set_text(EDIT.typed_count, "laid out");
            let is_same_as_asked: bool = host.ui.layout().is_some_and(|asked| asked.rect(EDIT.hint) == hint);
            host.app.page_log.push(if hint.w > Epx(0.0) && is_same_as_asked { "after_layout: the hint has its room" } else { "after_layout: no room" });
        }
    }

    /// A page has no layout until it was laid out once. Before that
    /// (`loaded`, `show`, its first `frame`) `PageUi::layout` answers
    /// `None`; `after_layout` gets the layout of its frame; from then on
    /// every call reads the last one.
    ///
    /// Needed because a rectangle read before a page's first layout
    /// stopped the program with "index out of bounds": a page could not
    /// see from the call it was in whether it had rectangles.
    #[test]
    fn a_page_has_no_layout_to_read_until_it_was_laid_out_once() {
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), LayoutAskingPage).expect("the pages can be shown");
        assert!(program.ui().layout().is_none(), "no frame yet: a test reads none either");
        frame(&mut program, 0.0);
        assert_eq!(program.app().page_log, ["loaded: none", "show: none", "frame: none", "after_layout: the hint has its room"]);
        assert!(program.ui().layout().is_some());
        program.app_mut().page_log.clear();
        frame(&mut program, 0.016);
        assert_eq!(program.app().page_log.first(), Some(&"frame: a layout"), "the second frame reads the first one's layout");
    }

    /// Child page in a box that its parent page moves in `after_layout` is
    /// laid out in the node's new rectangle in that frame, before its
    /// own `after_layout`.
    ///
    /// Needed because a child page is laid out right after its parent page:
    /// by then its page has not written yet.
    #[test]
    fn a_child_page_follows_what_its_parent_page_writes_after_layout() {
        /// `FittingPage` with a child page in its footer.
        struct OuterPage;
        impl Page<AppState> for OuterPage {
            const PAGE: &'static BuiltPage = &edit_page::PAGE;
            type Handler = edit_page::Handler;
            fn loaded(&mut self, host: &mut Host<AppState>) {
                host.nav.set_child_page(EDIT.footer, PartPage);
            }
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
            fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
                host.app.page_log.push("outer");
                host.ui.runtime.set_prop(EDIT.footer, prop::HEIGHT, Epx(90.0));
            }
        }
        /// `footer_page.gogo` as a part that notes how tall it found
        /// itself.
        struct PartPage;
        impl Page<AppState> for PartPage {
            const PAGE: &'static BuiltPage = &footer_page::PAGE;
            type Handler = footer_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<footer_page::Handler>) {}
            fn after_layout(&mut self, host: &mut Host<AppState>, layout: &Layout<'_>) {
                let height: Epx = layout.rect(FOOTER.footer_page).h;
                host.app.page_log.push(if height == Epx(90.0) { "part, 90 tall" } else { "part, some other height" });
            }
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), OuterPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        assert_eq!(program.app().page_log, ["outer", "part, 90 tall"]);
        let place: RectEpx = program.ui().layout().expect("laid out").rect(EDIT.footer);
        let part: RectEpx = program.child_page_ui(EDIT.footer).expect("the part is set").layout().expect("laid out").rect(FOOTER.footer_page);
        assert_eq!((place.h, part.h, part.y), (Epx(90.0), Epx(90.0), place.y), "the part fills its place as the first frame draws it");
    }

    /// What a page tells another in `after_layout` is laid out in that
    /// frame, and the told page gets its own `after_layout` in it. Two
    /// pages that tell each other something at every call do not hold
    /// the frame for ever: it ends after a few rounds, and the calls go
    /// on at next frame.
    ///
    /// Needed for a part that follows the page it sits in: the page
    /// hands it what it found in its layout, and no frame shows the part
    /// a step behind.
    #[test]
    fn a_page_told_after_another_s_layout_is_laid_out_and_told_in_that_frame() {
        /// `edit_page.gogo` as a page that hands its part a longer text
        /// at every `after_layout`.
        struct PingPage;
        impl Page<AppState> for PingPage {
            const PAGE: &'static BuiltPage = &edit_page::PAGE;
            type Handler = edit_page::Handler;
            fn loaded(&mut self, host: &mut Host<AppState>) {
                host.nav.set_child_page(EDIT.footer, PongPage);
            }
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
            fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
                host.app.page_log.push("ping");
                let calls: usize = host.app.page_log.len();
                host.with_page::<PongPage>(move |_, part| part.ui.set_text(FOOTER.note_count, &"n".repeat(calls)));
            }
        }
        /// `footer_page.gogo` as a part that answers each of its layouts
        /// with a longer title for the page it sits in.
        struct PongPage;
        impl Page<AppState> for PongPage {
            const PAGE: &'static BuiltPage = &footer_page::PAGE;
            type Handler = footer_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<footer_page::Handler>) {}
            fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
                host.app.page_log.push("pong");
                let calls: usize = host.app.page_log.len();
                host.with_page::<PingPage>(move |_, page| page.ui.set_text(EDIT.title, &"t".repeat(calls)));
            }
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), PingPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        let log: Vec<&'static str> = program.app().page_log.clone();
        assert_eq!(&log[..4], ["ping", "pong", "ping", "pong"], "each was told again in the first frame, for what the other handed it");
        assert!(log.len() <= 8, "and the frame ended: {} calls", log.len());
        let told: &str = program.child_page_ui(EDIT.footer).expect("the part").text_of(FOOTER.note_count).expect("a text");
        assert!(told.len() >= 3, "the part shows what a later round handed it: `{told}`");
        frame(&mut program, 0.016);
        assert!(program.app().page_log.len() > log.len(), "the calls owed go on at next frame");
    }

    /// Page laid out while a fullscreen page covers it gets its
    /// `after_layout` in the first frame it is drawn again.
    ///
    /// Needed because a page is told only while it is drawn: without the
    /// later call it would keep what it placed from rectangles it no
    /// longer has.
    #[test]
    fn a_page_laid_out_under_another_is_told_when_it_shows_again() {
        /// `home_page.gogo` as a fullscreen page that comes and goes at
        /// once: no page is laid out in the frame after it left, so
        /// nothing but the change of draw order says a call is owed.
        struct PlainPage;
        impl Page<AppState> for PlainPage {
            const PAGE: &'static BuiltPage = &home_page::PAGE;
            type Handler = home_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<home_page::Handler>) {}
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), FittingPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        let_the_slides_end(&mut program);
        let title: RectEpx = program.ui().layout().expect("laid out").rect(EDIT.title);
        program.go(PlainPage);
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        assert!(!program.is_drawn::<FittingPage>(), "covered");
        let calls_before: usize = program.app().page_log.len();

        assert!(program.with_page::<FittingPage>(|_, host| host.ui.runtime.set_prop(EDIT.title, prop::FONT_SIZE, Epx(48.0))));
        frame(&mut program, 0.016);
        frame(&mut program, 0.016);
        assert_eq!(program.app().page_log.len(), calls_before, "not told while it is not drawn");

        program.back();
        frame(&mut program, 0.016);
        assert!(program.is_drawn::<FittingPage>());
        assert!(program.app().page_log.len() > calls_before, "told in the first frame it is drawn again");
        let taller: RectEpx = program.ui().layout().expect("laid out").rect(EDIT.title);
        assert!(taller.h > title.h * 1.5);
        assert_eq!(program.ui().layout().expect("laid out").rect(EDIT.footer).h, taller.h * 3.0, "and that frame shows the footer fitted");
    }

    /// `footer_page.gogo` as a page kept off screen: it notes its calls.
    struct ArtPage;
    impl Page<AppState> for ArtPage {
        const PAGE: &'static BuiltPage = &footer_page::PAGE;
        type Handler = footer_page::Handler;
        fn show(&mut self, host: &mut Host<AppState>) {
            host.ui.set_text(FOOTER.note_count, "kept");
        }
        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<footer_page::Handler>) {}
        fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
            host.app.page_log.push("art frame");
        }
        fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
            host.app.page_log.push("art laid out");
        }
    }

    /// Page kept off screen is a page like any other, laid out for the
    /// size its keeping page named at one pixel per epx, whatever the
    /// window's size and scale. Nothing draws it to the screen. It has
    /// its frames while its keeping page is drawn, and is freed with it.
    ///
    /// Needed for a picture made of nodes that no screen shows, drawn
    /// into a texture when its keeping page wants.
    #[test]
    fn a_page_kept_off_screen_is_laid_out_for_its_own_size_and_lives_with_its_page() {
        /// `edit_page.gogo` as a page that keeps `ArtPage`.
        struct KeeperPage {
            art: Option<OffScreenPage>,
            paper: Option<OffScreenPage>,
        }
        impl Page<AppState> for KeeperPage {
            const PAGE: &'static BuiltPage = &edit_page::PAGE;
            type Handler = edit_page::Handler;
            fn loaded(&mut self, host: &mut Host<AppState>) {
                self.art = Some(host.nav.keep_off_screen(ArtPage, SizeEpx::new(300.0, 80.0)));
                self.paper = Some(host.nav.keep_off_screen(PaperPage::default(), SizeEpx::new(400.0, 300.0)));
            }
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
        }
        /// `home_page.gogo` as a fullscreen page that comes and goes at
        /// once.
        struct PlainPage;
        impl Page<AppState> for PlainPage {
            const PAGE: &'static BuiltPage = &home_page::PAGE;
            type Handler = home_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<home_page::Handler>) {}
        }
        let frames_of_art = |program: &Program<AppState>| -> usize { program.app().page_log.iter().filter(|line| **line == "art frame").count() };
        let mut program: Program<AppState> = started(AppState::default());
        let live_at_home: usize = program.live_page_count();
        program.go(KeeperPage { art: None, paper: None });
        let art: OffScreenPage = program.page::<KeeperPage>().expect("the keeping page is on screen").art.expect("kept in `loaded`");
        let paper: OffScreenPage = program.page::<KeeperPage>().expect("the keeping page is on screen").paper.expect("kept in `loaded`");
        assert_eq!(program.live_page_count(), live_at_home + 3, "the page and the two pages it keeps");
        assert_eq!(program.off_screen_ui(art).expect("made when the call that kept it returned").text_of(FOOTER.note_count), Some("kept"), "its `show` ran");
        assert!(!program.is_drawn::<ArtPage>(), "no screen shows it");

        frame(&mut program, 0.016);
        let root: RectEpx = program.off_screen_ui(art).expect("kept").layout().expect("laid out").rect(FOOTER.footer_page);
        assert_eq!((root.x, root.y, root.w, root.h), (Epx(0.0), Epx(0.0), Epx(300.0), Epx(80.0)), "laid out for the size its keeping page named");
        assert_eq!(frames_of_art(&program), 1);
        assert!(program.app().page_log.contains(&"art laid out"), "told after its layout: {:?}", program.app().page_log);
        let button: RectEpx = program.off_screen_ui(art).expect("kept").layout().expect("laid out").rect(FOOTER.add_sample);
        // A `Surface draw=commands` of a kept page is written as on screen,
        // for the kept page's own size.
        {
            use crate::paper_page::{MARGIN, MARGIN_FROM_RIGHT_EPX, MARGIN_WIDTH_EPX};
            use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, Draw};
            let margin: NodeId = crate::ui::paper_page::NAMES.margin.node();
            let line: Draw = Draw::Quad { rect: RectEpx { x: Epx(400.0) - MARGIN_FROM_RIGHT_EPX, y: Epx(0.0), w: MARGIN_WIDTH_EPX, h: Epx(300.0) }, color: Color_Straight_Srgb_4xU8_RGBA(MARGIN), corner: Epx(0.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT };
            assert_eq!(program.off_screen_ui(paper).expect("kept").page.surface_commands(margin), [line]);
        }

        // Another window size and scale: its own layout stays.
        program.set_px_per_epx(PxPerEpx(2.0));
        program.frame(SizeEpx::new(900.0, 500.0), 0.016);
        let ui: &PageUi = program.off_screen_ui(art).expect("kept");
        assert_eq!((ui.layout().expect("laid out").rect(FOOTER.footer_page), ui.layout().expect("laid out").rect(FOOTER.add_sample)), (root, button), "one pixel per epx, whatever the window's scale");
        program.set_px_per_epx(PxPerEpx(1.0));

        // What another page tells it is laid out at next frame.
        assert!(program.with_page::<ArtPage>(|_, host| host.ui.set_text(FOOTER.note_count, "a much longer line than before")));
        frame(&mut program, 0.016);
        assert!(program.off_screen_ui(art).expect("kept").layout().expect("laid out").rect(FOOTER.add_sample).x > button.x + Epx(50.0), "the longer text pushed the button right");

        // Its keeping page covered: no frame of its own.
        let_the_slides_end(&mut program);
        program.go(PlainPage);
        frame(&mut program, 0.016);
        let frames_when_covered: usize = frames_of_art(&program);
        frame(&mut program, 0.016);
        frame(&mut program, 0.016);
        assert_eq!(frames_of_art(&program), frames_when_covered, "not while its keeping page is not drawn");
        program.back();
        frame(&mut program, 0.016);
        assert_eq!(frames_of_art(&program), frames_when_covered + 1, "again with its keeping page");

        program.back();
        let_the_slides_end(&mut program);
        assert_eq!(program.live_page_count(), live_at_home, "freed with the page that kept it");
        assert!(program.off_screen_ui(art).is_none());
    }

    /// Page draws a node of its own, and a node of a page it keeps off
    /// screen, into textures of the size and scale it names: the
    /// button's plate and its text are there, and nothing around the
    /// button's round corners.
    ///
    /// Needed for a piece of a page kept as a picture (a text burned
    /// into a painting), and for a picture made of nodes no screen
    /// shows.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_page_draws_its_own_node_and_a_node_of_a_page_it_keeps_into_textures() {
        use turbodot::{Tex_Tile_Premul_Srgb_4xU8_RGBA, wgpu};

        /// The `.Plain` buttons' plate (`look.gogo`): sRGB bytes, RGBA.
        const PLATE: [u8; 4] = [0x2C, 0x2F, 0x38, 0xFF];
        /// Texture pixels per epx the kept page's button is drawn at.
        const ART_PX_PER_EPX: PxPerEpx = PxPerEpx(2.0);

        /// `edit_page.gogo` as a page that draws its "Save" button and
        /// the button of the page it keeps, once.
        #[derive(Default)]
        struct DrawingPage {
            art: Option<OffScreenPage>,
            notes: Option<OffScreenPage>,
            own_tile: Option<Tex_Tile_Premul_Srgb_4xU8_RGBA>,
            art_tile: Option<Tex_Tile_Premul_Srgb_4xU8_RGBA>,
            icon_tile: Option<Tex_Tile_Premul_Srgb_4xU8_RGBA>,
        }
        /// `home_page.gogo` as a page kept off screen: it has a picture
        /// from a file.
        struct NotesArtPage;
        impl Page<AppState> for NotesArtPage {
            const PAGE: &'static BuiltPage = &home_page::PAGE;
            type Handler = home_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<home_page::Handler>) {}
        }
        impl Page<AppState> for DrawingPage {
            const PAGE: &'static BuiltPage = &edit_page::PAGE;
            type Handler = edit_page::Handler;
            fn loaded(&mut self, host: &mut Host<AppState>) {
                self.art = Some(host.nav.keep_off_screen(ArtPage, SizeEpx::new(300.0, 80.0)));
                self.notes = Some(host.nav.keep_off_screen(NotesArtPage, SizeEpx::new(400.0, 300.0)));
            }
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
            fn before_draw(&mut self, host: &mut Host<AppState>, gpu: &mut PageGpu) {
                if self.own_tile.is_some() {
                    return;
                }
                let own: RectEpx = host.ui.layout().expect("laid out").rect(EDIT.save_note);
                self.own_tile = Some(host.ui.draw_to_texture(gpu, EDIT.save_note, TexturePlacement { px_per_epx: PxPerEpx(1.0), origin_epx: own.origin(), size_px: (own.size() * PxPerEpx(1.0)).to_whole(), turn: None }));
                let art: OffScreenPage = self.art.expect("kept in `loaded`");
                let button: RectEpx = gpu.off_screen_ui(art).expect("laid out by the frame before this draw").layout().expect("laid out").rect(FOOTER.add_sample);
                let size_px: WholeSizePx = (button.size() * ART_PX_PER_EPX).to_whole();
                self.art_tile = gpu.draw_to_texture(art, FOOTER.add_sample, TexturePlacement { px_per_epx: ART_PX_PER_EPX, origin_epx: button.origin(), size_px, turn: None });
                let notes: OffScreenPage = self.notes.expect("kept in `loaded`");
                let icon: RectEpx = gpu.off_screen_ui(notes).expect("laid out").layout().expect("laid out").rect(HOME.note_icon);
                self.icon_tile = gpu.draw_to_texture(notes, HOME.note_icon, TexturePlacement { px_per_epx: PxPerEpx(1.0), origin_epx: icon.origin(), size_px: (icon.size() * PxPerEpx(1.0)).to_whole(), turn: None });
            }
        }
        /// Bytes of `texture`, row by row from the top, four a pixel.
        fn pixels_of(gpu: &turbodot::Gpu, texture: &wgpu::Texture) -> Vec<u8> {
            let (width, height): (u32, u32) = (texture.width(), texture.height());
            // The GPU copies rows at a fixed byte step, wider than the row.
            let row_step: u32 = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("a tile's pixels"), size: (row_step * height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row_step), rows_per_image: Some(height) } },
                wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            );
            gpu.queue.submit([encoder.finish()]);
            let slice = buffer.slice(..);
            slice.map_async(wgpu::MapMode::Read, |_| {});
            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(std::time::Duration::from_secs(10)) }).expect("the GPU answers");
            let data = slice.get_mapped_range().expect("the bytes can be read");
            (0..height as usize).flat_map(|y| data[y * row_step as usize..y * row_step as usize + (width * 4) as usize].to_vec()).collect()
        }
        /// What a tile of a `.Plain` button holds, drawn at `px_per_epx`.
        fn check_button_tile(gpu: &turbodot::Gpu, tile: &Tex_Tile_Premul_Srgb_4xU8_RGBA, button: RectEpx, px_per_epx: PxPerEpx, which: &str) {
            assert_eq!((tile.width(), tile.height()), ((button.w * px_per_epx).round().0 as u32, (button.h * px_per_epx).round().0 as u32), "{which}: the size its page named");
            let pixels: Vec<u8> = pixels_of(gpu, &tile.RGBA);
            let at = |x: u32, y: u32| -> [u8; 4] {
                let i: usize = ((y * tile.width() + x) * 4) as usize;
                [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
            };
            assert_eq!(at((Epx(4.0) * px_per_epx).0 as u32, tile.height() / 2), PLATE, "{which}: the plate, left of the text");
            assert_eq!(at(0, 0), [0, 0, 0, 0], "{which}: nothing outside the round corner");
            assert!(pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[0] > 0xC0 && pixel[3] == 0xFF), "{which}: the text's ink");
        }

        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), DrawingPage::default()).expect("the pages can be shown");
        frame(&mut program, 0.0);
        let_the_slides_end(&mut program);
        // Written after the last frame: the draw lays the kept page out
        // first, so the button is drawn where the longer text put it.
        let art: OffScreenPage = program.page::<DrawingPage>().expect("on screen").art.expect("kept");
        let button_before: RectEpx = program.off_screen_ui(art).expect("kept").layout().expect("laid out").rect(FOOTER.add_sample);
        assert!(program.with_page::<ArtPage>(|_, host| host.ui.set_text(FOOTER.note_count, "a much longer line than before")));
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        gpu.draw_program(&mut program).expect("the pages are drawn");
        let page: &DrawingPage = program.page::<DrawingPage>().expect("on screen");
        check_button_tile(&gpu, page.own_tile.as_ref().expect("drawn in `before_draw`"), program.ui().layout().expect("laid out").rect(EDIT.save_note), PxPerEpx(1.0), "its own button");
        let art_button: RectEpx = program.off_screen_ui(art).expect("kept").layout().expect("laid out").rect(FOOTER.add_sample);
        assert!(art_button.x > button_before.x + Epx(50.0), "laid out again before the draw: {} then {}", button_before.x, art_button.x);
        check_button_tile(&gpu, page.art_tile.as_ref().expect("the kept page was laid out, so it was drawn"), art_button, ART_PX_PER_EPX, "the kept page's button");
        // A picture from a file that only a kept page shows is uploaded
        // for it.
        let icon_tile: &Tex_Tile_Premul_Srgb_4xU8_RGBA = page.icon_tile.as_ref().expect("drawn");
        assert!(icon_tile.width() > 0 && pixels_of(&gpu, &icon_tile.RGBA).as_chunks::<4>().0.iter().any(|pixel| pixel[3] == 0xFF), "the note icon's pixels");
    }

    /// Child page is drawn where an anim has its box now,
    /// as see-through as it: it comes in with its parent page.
    #[test]
    fn a_child_page_moves_and_fades_with_its_box() {
        let mut program: Program<AppState> = started(AppState::default());
        assert_eq!(program.child_page_ui(HOME.footer).expect("the home page's footer").pose, None, "in place while nothing moves");
        program.tap(HOME.add_note, 1.0);
        frame(&mut program, 0.016);
        frame(&mut program, 0.016);
        let page: turbodot::pages::PagePose = program.ui().drawn_pose(EDIT.edit_page).expect("the edit page is on its way in");
        assert_eq!(program.child_page_ui(EDIT.footer).expect("the edit page's footer").pose, Some(page), "the footer is where its page is");
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        assert_eq!(program.child_page_ui(EDIT.footer).expect("the edit page's footer").pose, None, "and in place with it");
    }

    /// Child page whose own root names an anim plays it where it
    /// sits: engine moves its finished picture, as it does for a page
    /// of the back stack.
    #[test]
    fn a_child_page_plays_its_own_roots_anim() {
        /// `home_page.gogo` as a first page with the clear page as a child page,
        /// whose root slides in, where its footer goes.
        struct HolderPage;
        impl Page<AppState> for HolderPage {
            const PAGE: &'static BuiltPage = &home_page::PAGE;
            type Handler = home_page::Handler;
            fn loaded(&mut self, host: &mut Host<AppState>) {
                // By its plain node: the box's own name takes the footer page only.
                host.nav.set_child_page(HOME.footer.node(), ClearPage);
            }
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<home_page::Handler>) {}
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), HolderPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        frame(&mut program, 0.016);
        let coming: turbodot::pages::PagePose = program.child_page_ui(HOME.footer).expect("the child page").pose.expect("its `forward_enter` plays");
        assert!(coming.offset_x > Epx(40.0) && coming.alpha < 0.2, "from the right, still clear: {coming:?}");
        for _ in 0..25 {
            frame(&mut program, 0.016);
        }
        assert_eq!(program.child_page_ui(HOME.footer).expect("the child page").pose, None, "in place, solid");
    }

    /// Page under a leaving overlay stays where it is: it never left the
    /// screen. Page under a leaving fullscreen page comes back.
    #[test]
    fn the_page_under_a_leaving_overlay_does_not_move() {
        let mut program: Program<AppState> = started(AppState { notes: vec!["Note 1".to_string()], ..AppState::default() });
        program.tap(HOME.clear_notes, 1.0);
        let_the_slides_end(&mut program);
        program.tap(CLEAR.keep_notes, 2.0);
        frame(&mut program, 0.016);
        assert!(program.is_page_arriving_or_leaving(), "the overlay is on its way out");
        assert!(program.page::<HomePage>().is_some() && program.ui().drawn_pose(HOME.home_page).is_none(), "the home page under it stays in place");
        let_the_slides_end(&mut program);

        open_settings(&mut program, 3.0);
        assert!(program.back());
        frame(&mut program, 0.016);
        assert!(program.page::<HomePage>().is_some() && program.ui().drawn_pose(HOME.home_page).is_some(), "under a fullscreen page it comes back");
    }

    /// Mouse is one pointer with several buttons: its press starts with
    /// the first button and ends when the last one lifts. A button other
    /// than the left one presses no button of a page.
    #[test]
    fn a_button_of_a_page_takes_the_left_mouse_button_alone() {
        use turbodot::gogo::{Buttons, Mods};
        let mut program: Program<AppState> = started(AppState::default());
        let at: PointEpx = program.ui().layout().expect("laid out").rect(HOME.add_note).center();
        // Middle button alone: nothing.
        program.mouse_button(Buttons::MIDDLE, true, at, 1.0, Mods::NONE);
        program.mouse_button(Buttons::MIDDLE, false, at, 1.1, Mods::NONE);
        assert_eq!(program.depth(), 1, "the middle button opens no page");
        // Left, then middle too, then left lifts: the press goes on until
        // the last button lifts.
        program.mouse_button(Buttons::PRIMARY, true, at, 3.0, Mods::NONE);
        program.mouse_button(Buttons::MIDDLE, true, at, 3.1, Mods::NONE);
        program.mouse_button(Buttons::PRIMARY, false, at, 3.2, Mods::NONE);
        assert_eq!(program.depth(), 1, "one press, and it has not ended");
        program.mouse_button(Buttons::MIDDLE, false, at, 3.3, Mods::NONE);
        assert_eq!(program.depth(), 2, "it ends when the last button lifts");
        // A lift with no button down (it went down outside the window) is nothing.
        assert!(!program.mouse_button(Buttons::PRIMARY, false, at, 4.0, Mods::NONE));
    }

    /// Mouse move and wheel turn say whether a page took them, as a
    /// touch does.
    ///
    /// Needed by host with pages of its own under the program's: on
    /// false it hands them the move.
    #[test]
    fn the_mouse_says_whether_a_page_is_under_it() {
        let mut program: Program<AppState> = started(AppState::default());
        let at: PointEpx = program.ui().layout().expect("laid out").rect(HOME.title).center();
        assert!(program.hover(at), "a page that takes every touch is under the mouse everywhere");
        assert!(program.wheel(at, 1.0, turbodot::gogo::Mods::NONE));

        program.tap(HOME.open_paper, 2.0);
        let_the_slides_end(&mut program);
        let at: PointEpx = program.ui().layout().expect("laid out").rect(crate::ui::paper_page::NAMES.hint).center();
        assert!(!program.hover(at), "the mouse over the paper is the host's");
        assert!(!program.wheel(at, 1.0, turbodot::gogo::Mods::NONE));
        let at: PointEpx = program.ui().layout().expect("laid out").rect(crate::ui::paper_page::NAMES.go_back).center();
        assert!(program.hover(at), "over the page's button it is the page's");
        assert!(program.wheel(at, 1.0, turbodot::gogo::Mods::NONE));
    }

    /// Wheel turn goes to the page that has something for it under the
    /// mouse, and says so. Page that lets touches through takes a turn
    /// over its `Scroll`, plain text in it included, and no turn beside
    /// it: nothing moves then, and host hears false.
    ///
    /// Needed by host with something of its own under the program's
    /// pages: a turn that scrolled a list must not zoom a painting
    /// too.
    #[test]
    fn a_wheel_turn_moves_one_thing_and_says_whether_a_page_took_it() {
        /// `settings_page.gogo` as a first page that lets touches
        /// beside its nodes through.
        struct GlassSettingsPage;
        impl Page<AppState> for GlassSettingsPage {
            const PAGE: &'static BuiltPage = &settings_page::PAGE;
            type Handler = settings_page::Handler;
            const TAKES_EVERY_TOUCH: bool = false;
            fn loaded(&mut self, host: &mut Host<AppState>) {
                let body: String = (1..=80).map(|line| format!("Line {line} of a long text.\n")).collect();
                host.ui.set_text(SETTINGS.body_text, &body);
            }
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<settings_page::Handler>) {}
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), GlassSettingsPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        frame(&mut program, 0.016);
        let at: PointEpx = program.ui().layout().expect("laid out").rect(SETTINGS.body).center();
        assert!(program.wheel(at, -2.0, turbodot::gogo::Mods::NONE), "the turn over the text is the page's: its Scroll moves");
        frame(&mut program, 0.016);
        let scrolled: Epx = program.ui().scroll_of(SETTINGS.body).y;
        assert!(scrolled > Epx(0.0), "the text moved");

        let at: PointEpx = program.ui().layout().expect("laid out").rect(SETTINGS.title).center();
        assert!(!program.wheel(at, -2.0, turbodot::gogo::Mods::NONE), "over a label beside the Scroll the page has nothing for the turn");
        frame(&mut program, 0.016);
        assert_eq!(program.ui().scroll_of(SETTINGS.body).y, scrolled, "and nothing moved");

        // Page that takes every touch keeps a turn it has nothing for.
        let mut program: Program<AppState> = started(AppState::default());
        open_settings(&mut program, 1.0);
        let at: PointEpx = program.ui().layout().expect("laid out").rect(SETTINGS.title).center();
        assert!(program.wheel(at, -2.0, turbodot::gogo::Mods::NONE), "a turn over a dialog is the dialog's");
        frame(&mut program, 0.016);
        assert_eq!(program.ui().scroll_of(SETTINGS.body).y, Epx(0.0), "with nothing under the mouse to turn, nothing moves");
    }

    /// Program says when a fullscreen page is in place: nothing under
    /// its pages shows then.
    ///
    /// Needed by host that draws under the program: it skips that
    /// drawing meanwhile.
    #[test]
    fn a_program_says_when_it_covers_what_is_under_it() {
        /// `clear_page.gogo` as a see-through first page.
        struct GlassPage;
        impl Page<AppState> for GlassPage {
            const PAGE: &'static BuiltPage = &clear_page::PAGE;
            type Handler = clear_page::Handler;
            const KIND: PageKind = PageKind::Overlay;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<clear_page::Handler>) {}
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), GlassPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        assert!(!program.covers_screen(), "a see-through first page covers nothing");
        program.go(SettingsPage::new(0));
        assert!(!program.covers_screen(), "a page that slides in lets what is under it show");
        let_the_slides_end(&mut program);
        assert!(program.covers_screen(), "in place, it covers");
        assert!(program.back());
        assert!(!program.covers_screen(), "on its way out it covers no more");

        assert!(started(AppState::default()).covers_screen(), "a fullscreen first page covers");
    }

    /// First page answers a back request like any page: it may use the
    /// request itself. `Program::back` says false only when first page
    /// said it leaves: then host does its own step (a phone puts the
    /// program in background).
    #[test]
    fn the_first_page_can_use_a_back_request_before_the_host_does() {
        /// `clear_page.gogo` as a first page with a panel that back
        /// closes first.
        struct PanelPage {
            is_panel_open: bool,
        }
        impl Page<AppState> for PanelPage {
            const PAGE: &'static BuiltPage = &clear_page::PAGE;
            type Handler = clear_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<clear_page::Handler>) {}
            fn back(&mut self, _host: &mut Host<AppState>) -> Back {
                if !self.is_panel_open {
                    return Back::Leave;
                }
                self.is_panel_open = false;
                Back::Stay
            }
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), PanelPage { is_panel_open: true }).expect("the pages can be shown");
        frame(&mut program, 0.0);
        assert!(program.back(), "first page used the request: host does nothing");
        assert!(!program.page::<PanelPage>().expect("the first page").is_panel_open);
        assert!(!program.back(), "first page leaves: host's turn");
        assert!(!program.back(), "and again, each time");
        assert_eq!(program.depth(), 1, "first page stays");
        assert!(program.page::<PanelPage>().is_some());
    }

    /// Host of a program reads which field is being edited, feeds it an
    /// on-screen keyboard's text, cuts, copies and pastes, and reads
    /// where the edit bar belongs: all without the page's own code.
    ///
    /// Needed on a phone: keyboard, clipboard and edit bar are the
    /// host's, the field is a page's.
    #[test]
    fn a_host_reaches_the_field_a_user_edits() {
        let mut program: Program<AppState> = started(AppState::default());
        program.tap(HOME.add_note, 1.0);
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        assert_eq!((program.caret_holder(), program.has_focus(), program.ime_text()), (None, false, None), "no field is being edited");

        program.tap(EDIT.note_text, 2.0);
        let (page, field) = program.caret_holder().expect("the tapped field holds the caret");
        assert_eq!(field, EDIT.note_text);
        assert!(program.has_focus());
        assert_eq!(program.page_ui(page).expect("the edit page").layout().expect("laid out").rect(field), program.ui().layout().expect("laid out").rect(EDIT.note_text), "host reads the field's place");
        assert_eq!(program.ime_text(), Some((String::new(), 0, 0)));

        // On-screen keyboard sends whole text with its caret.
        program.ime_replace("milk and eggs", 13, 13);
        assert_eq!(program.ui().text_of(EDIT.note_text), Some("milk and eggs"));
        assert_eq!(program.ui().text_of(EDIT.typed_count), Some("13 characters"), "the page was handed the change");
        assert_eq!(program.ime_text(), Some(("milk and eggs".to_string(), 13, 13)));

        // Copy, cut, paste.
        assert_eq!(program.selected_text(), None);
        program.select_all();
        assert_eq!(program.selected_text().as_deref(), Some("milk and eggs"));
        assert_eq!(program.cut_selected_text().as_deref(), Some("milk and eggs"));
        assert_eq!(program.ui().text_of(EDIT.note_text), Some(""));
        assert_eq!(program.ui().text_of(EDIT.typed_count), Some("0 characters"));
        assert_eq!(program.cut_selected_text(), None, "nothing selected, nothing cut");
        program.paste("bread");
        assert_eq!(program.ui().text_of(EDIT.note_text), Some("bread"));
        assert_eq!(program.ui().text_of(EDIT.typed_count), Some("5 characters"));

        // Finger held still on the field raises the edit bar.
        frame(&mut program, 0.016);
        assert_eq!(program.edit_bar_raised(), None);
        let place: RectEpx = program.ui().layout().expect("laid out").rect(EDIT.note_text);
        let at: PointEpx = PointEpx { x: place.x + Epx(12.0), y: place.y + place.h / 2.0 };
        assert!(program.touch_finger(Phase::Down, at, 3.0, 7));
        for _ in 0..4 {
            frame(&mut program, 0.2);
        }
        assert_eq!(program.edit_bar_raised(), Some((page, EDIT.note_text)));
        program.touch_finger(Phase::Up, at, 3.8, 7);
        program.dismiss_edit_bar();
        assert_eq!(program.edit_bar_raised(), None);

        // Page covered by another lets go of the caret, so the keyboard
        // goes down. Back in view: no field holds it until a tap.
        program.go(SettingsPage::new(0));
        let_the_slides_end(&mut program);
        assert_eq!((program.caret_holder(), program.ime_text()), (None, None), "the edit page is covered");
        program.back();
        let_the_slides_end(&mut program);
        assert_eq!(program.caret_holder(), None, "back in view: no caret until a tap");
        program.tap(EDIT.note_text, 4.0);
        assert_eq!(program.caret_holder(), Some((page, EDIT.note_text)), "a tap gives it back");

        // What user typed is the note.
        program.tap(EDIT.save_note, 5.0);
        assert_eq!(program.app().notes, ["bread"]);
        let_the_slides_end(&mut program);
        assert_eq!(program.caret_holder(), None, "the freed page holds no caret");
    }

    /// A fullscreen page over an overlay covers both pages under it,
    /// and back shows the overlay with home page under it again.
    #[test]
    fn a_fullscreen_page_over_an_overlay_covers_what_is_under_it() {
        let mut program: Program<AppState> = started(AppState::default());
        program.tap(HOME.clear_notes, 1.0);
        let_the_slides_end(&mut program);
        program.go(EditPage::new(0));
        assert_eq!(program.drawn_page_count(), 3, "all three show while the edit page slides in");
        let_the_slides_end(&mut program);
        assert_eq!((program.depth(), program.drawn_page_count()), (3, 1));

        assert!(program.back(), "the unsaved note asks first");
        assert!(program.back());
        let_the_slides_end(&mut program);
        assert_eq!((program.depth(), program.drawn_page_count()), (2, 2));
    }

    /// Page with a see-through root that says nothing of its kind (so:
    /// fullscreen) stops a debug build with the reason.
    #[test]
    #[should_panic(expected = "page `clearPage` is `PageKind::Fullscreen`, but its root does not cover the window")]
    fn a_see_through_page_that_says_fullscreen_stops_a_debug_build() {
        /// `clear_page.gogo` with no `KIND` line.
        struct NoKindPage;
        impl Page<AppState> for NoKindPage {
            const PAGE: &'static BuiltPage = &clear_page::PAGE;
            type Handler = clear_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<clear_page::Handler>) {}
        }
        let mut program: Program<AppState> = started(AppState::default());
        program.go(NoKindPage);
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
    }

    /// Fullscreen page with a see-through root passes the debug check of
    /// its kind when it says it draws its own GPU picture, and covers the
    /// page under it.
    #[test]
    fn a_page_with_its_own_gpu_picture_covers_the_page_under_it() {
        let mut program: Program<AppState> = started(AppState::default());
        program.tap(HOME.open_paper, 1.0);
        assert!(program.page::<PaperPage>().is_some());
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        assert_eq!((program.depth(), program.drawn_page_count()), (2, 1));
        assert_eq!(program.app().paper_frames_drawn, 0, "no GPU, no GPU drawing");
    }

    /// Page writes the draw commands of its `Surface draw=commands` when
    /// the Surface first shows and when its size changes, with no GPU.
    /// In every other frame the engine keeps them and does not ask.
    ///
    /// Needed because such a page runs in a test like any other: what it
    /// draws is checked with no GPU.
    #[test]
    fn a_page_writes_its_surface_s_commands_with_no_gpu() {
        use crate::paper_page::{MARGIN, MARGIN_FROM_RIGHT_EPX, MARGIN_WIDTH_EPX};
        use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, Draw};
        let margin: NodeId = crate::ui::paper_page::NAMES.margin.node();
        let line = |width: Epx, height: Epx| Draw::Quad { rect: RectEpx { x: width - MARGIN_FROM_RIGHT_EPX, y: Epx(0.0), w: MARGIN_WIDTH_EPX, h: height }, color: Color_Straight_Srgb_4xU8_RGBA(MARGIN), corner: Epx(0.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT };

        let mut program: Program<AppState> = started(AppState::default());
        program.tap(HOME.open_paper, 1.0);
        let_the_slides_end(&mut program);
        let SizeEpx { w: width, h: height } = program.size();
        assert_eq!(program.ui().page.surface_commands(margin), [line(width, height)], "written when the Surface first showed");
        // The page's own list holds the Surface's place, not its commands.
        let whole: RectEpx = program.ui().layout().expect("laid out").rect(margin);
        assert_eq!(whole.size(), program.size());
        assert!(program.ui().draws.contains(&Draw::Surface { rect: whole, surface: margin, alpha: 1.0 }), "{:?}", program.ui().draws);

        // A window of another size: asked again, for that size.
        program.frame(SizeEpx { w: width - Epx(100.0), h: height + Epx(50.0) }, 0.016);
        assert_eq!(program.ui().page.surface_commands(margin), [line(width - Epx(100.0), height + Epx(50.0))]);

        // What the Surface shows changed, and the page was told: asked
        // again. A change nobody told the page of is not drawn.
        program.app_mut().paper_margin_shift_epx = Epx(30.0);
        program.frame(SizeEpx { w: width - Epx(100.0), h: height + Epx(50.0) }, 0.016);
        assert_eq!(program.ui().page.surface_commands(margin), [line(width - Epx(100.0), height + Epx(50.0))], "the engine keeps the commands until the page says they are out of date");
        program.ui_mut().surface_changed(crate::ui::paper_page::NAMES.margin);
        program.frame(SizeEpx { w: width - Epx(100.0), h: height + Epx(50.0) }, 0.016);
        assert_eq!(program.ui().page.surface_commands(margin), [line(width - Epx(130.0), height + Epx(50.0))]);
    }

    /// Page's own GPU picture comes in with its nodes: where an anim
    /// has page's root, and as see-through. So does what the page's
    /// code draws in a `draw=gpu` Surface.
    ///
    /// Needed because the picture is not a node: with no word from the
    /// engine it would sit in place, solid, while its page slides in
    /// over it.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_pages_own_gpu_picture_moves_and_fades_with_its_root() {
        let mut program: Program<AppState> = started(AppState::default());
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        program.go(PaperPage::default());
        frame(&mut program, 0.016);
        let pose: turbodot::pages::PagePose = program.ui().drawn_pose(crate::ui::paper_page::NAMES.paper_page).expect("the paper page is on its way in");
        assert!(pose.alpha < 0.2, "nearly clear on its first frame: {pose:?}");
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        // The paper is in this picture, the first with the page in it:
        // its texture was handed over while the picture was drawn.
        assert!(program.ui().draws.iter().any(|draw| matches!(draw, turbodot::gogo::Draw::Image { .. })), "{:?}", program.ui().draws);
        let row_px: u32 = picture.height / PAPER_SIDE_TEXELS;
        let between_lines: [u8; 4] = picture.at(picture.width - 10, (LINE_EVERY_TEXELS - 6) * row_px + row_px / 2);
        assert!((0..3).all(|c| between_lines[c].abs_diff(PAPER[c]) > 60), "the home page shows through the paper: {between_lines:?}");
        // The margin line is draw commands of the same page: it moves and
        // fades with the page too. Read half way in, where the line is
        // neither clear nor solid.
        let mut pose: turbodot::pages::PagePose = pose;
        while pose.alpha < 0.3 {
            frame(&mut program, 0.016);
            pose = program.ui().drawn_pose(crate::ui::paper_page::NAMES.paper_page).expect("the paper page is still on its way in");
        }
        assert!(pose.alpha < 0.8, "half way in: {pose:?}");
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        // One pixel per epx: an epx is a pixel of the picture.
        let margin_x: f32 = picture.width as f32 - crate::paper_page::MARGIN_FROM_RIGHT_EPX.0 + pose.offset_x.0;
        assert!(margin_x >= 8.0 && margin_x < picture.width as f32 - 2.0, "the margin line is inside the picture: {margin_x} of {}, {pose:?}", picture.width);
        let y: u32 = (LINE_EVERY_TEXELS - 6) * row_px + row_px / 2;
        let on_the_margin: [u8; 4] = picture.at(margin_x.round() as u32, y);
        let beside_it: [u8; 4] = picture.at(margin_x.round() as u32 - 6, y);
        assert!(on_the_margin[0].abs_diff(crate::paper_page::MARGIN[0]) > 15, "the home page shows through the margin line: {on_the_margin:?}");
        // The stamp is GPU draw calls of the page's own: it moves and
        // fades with the page too, as the paper and the line do. The
        // page's code draws it solid, and gogo fades its picture.
        let stamp: RectEpx = program.ui().layout().expect("laid out").rect(crate::ui::paper_page::NAMES.stamp);
        let stamp_middle: PointEpx = PointEpx { x: stamp.x + stamp.w / 2.0 + pose.offset_x, y: stamp.y + stamp.h / 2.0 + pose.offset_y };
        assert!(stamp_middle.x >= Epx(0.0) && stamp_middle.y >= Epx(0.0), "the stamp is inside the picture: {stamp_middle:?}, {pose:?}");
        let faded_stamp: [u8; 4] = picture.at(stamp_middle.x.0 as u32, stamp_middle.y.0 as u32);
        let beside_stamp: [u8; 4] = picture.at(stamp_middle.x.0 as u32, (stamp.y + pose.offset_y).0 as u32 - 4);
        assert!((0..3).any(|c| faded_stamp[c].abs_diff(crate::paper_page::STAMP[c]) > 15), "the home page shows through the stamp: {faded_stamp:?}");
        assert!((0..3).any(|c| faded_stamp[c].abs_diff(beside_stamp[c]) > 15), "the stamp shows where the page is now: {faded_stamp:?} beside {beside_stamp:?}");
        // The line is drawn over the paper, each as clear as the page:
        // redder than the paper beside it, and not yet its own red.
        assert!(on_the_margin[0] > beside_it[0] + 20, "the margin line shows where the page is now: {on_the_margin:?} beside {beside_it:?}");
        // In place, the stamp is as the code draws it.
        for _ in 0..240 {
            frame(&mut program, 0.016);
            if !program.is_page_arriving_or_leaving() {
                break;
            }
        }
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_eq!(picture.at((stamp.x + stamp.w / 2.0).0 as u32, (stamp.y + stamp.h / 2.0).0 as u32), crate::paper_page::STAMP, "the stamp at rest, solid");
    }

    /// Page's own picture shows under its nodes, and engine calls page's
    /// GPU drawing only while page is drawn: each frame while it is on
    /// screen or under an overlay, never under a fullscreen page.
    ///
    /// Ignored unless asked for: needs a GPU adapter (see the test above
    /// this file's last).
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_page_draws_its_own_gpu_picture_only_while_it_is_drawn() {
        let mut program: Program<AppState> = started(AppState::default());
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        program.go(PaperPage::default());
        let_the_slides_end(&mut program);

        // Paper texture is stretched over the window: each texel row is
        // this many pixels tall, read at its middle.
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        let row_px: u32 = picture.height / PAPER_SIDE_TEXELS;
        let far_right: u32 = picture.width - 10;
        // Smooth sampling blends a line's row a little with the paper row
        // beside it: the line's color, within 8 of 255 per channel.
        let line: [u8; 4] = picture.at(far_right, (LINE_EVERY_TEXELS - 1) * row_px + row_px / 2);
        assert!((0..4).all(|c| line[c].abs_diff(LINE[c]) <= 8), "a ruled line: {line:?}");
        assert_eq!(picture.at(far_right, (LINE_EVERY_TEXELS - 6) * row_px + row_px / 2), PAPER, "paper between two lines");
        // The margin line, draw commands of the page's second Surface:
        // over the paper, under the page's nodes, from top to bottom.
        let margin_x: u32 = picture.width - crate::paper_page::MARGIN_FROM_RIGHT_EPX.0 as u32;
        for y in [2, picture.height / 2, picture.height - 3] {
            assert_eq!(picture.at(margin_x, y), crate::paper_page::MARGIN, "the margin line at row {y}");
            assert_ne!(picture.at(margin_x - 2, y), crate::paper_page::MARGIN, "paper left of the margin line at row {y}");
        }
        // The stamp, GPU draw calls of the page's own: all of its
        // Surface and not a pixel beside it, over the paper.
        let stamp: RectEpx = program.ui().layout().expect("laid out").rect(crate::ui::paper_page::NAMES.stamp);
        let (left, top, right, bottom): (u32, u32, u32, u32) = (stamp.x.0 as u32, stamp.y.0 as u32, (stamp.x + stamp.w).0 as u32, (stamp.y + stamp.h).0 as u32);
        for (x, y) in [(left, top), (right - 1, top), (left, bottom - 1), (right - 1, bottom - 1), ((left + right) / 2, (top + bottom) / 2)] {
            assert_eq!(picture.at(x, y), crate::paper_page::STAMP, "the stamp at ({x}, {y})");
        }
        for (x, y) in [(left - 1, top), (right, top), (left, top - 1), (left, bottom)] {
            assert_ne!(picture.at(x, y), crate::paper_page::STAMP, "nothing of the stamp at ({x}, {y}), beside its Surface");
        }
        let title: RectEpx = program.ui().layout().expect("laid out").rect(crate::ui::paper_page::NAMES.title);
        let ink: usize = (title.y.0 as u32..(title.y + title.h).0 as u32).flat_map(|y| (title.x.0 as u32..(title.x + title.w).0 as u32).map(move |x| (x, y))).filter(|&(x, y)| picture.at(x, y) == [0x20, 0x20, 0x20, 0xFF]).count();
        assert!(ink > 20, "page's title is drawn over the paper: {ink} text-colored pixels");
        picture.save_png(&std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures/notes_paper_page.png"))).expect("the picture is saved");

        let on_screen: u32 = program.app().paper_frames_drawn;
        assert!(on_screen >= 1);
        // A second picture is drawn by a renderer made new: the page
        // handed its texture over once, and the new renderer gets it
        // again.
        let second: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_eq!(program.app().paper_frames_drawn, on_screen + 1, "each frame while page is on screen");
        assert_eq!(second.at(far_right, (LINE_EVERY_TEXELS - 6) * row_px + row_px / 2), PAPER, "the paper in the second picture of the page");

        program.go(SettingsPage::new(0));
        let_the_slides_end(&mut program);
        let covered: u32 = program.app().paper_frames_drawn;
        gpu.draw_program(&mut program).expect("the pages are drawn");
        gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_eq!(program.app().paper_frames_drawn, covered, "not while a fullscreen page covers it");

        assert!(program.back());
        let_the_slides_end(&mut program);
        program.go(ClearPage);
        let_the_slides_end(&mut program);
        let under_overlay: u32 = program.app().paper_frames_drawn;
        gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_eq!(program.app().paper_frames_drawn, under_overlay + 1, "each frame while page shows under an overlay");
    }

    /// Picture has its size in the first frame, read from its file's
    /// header, with no GPU and before a pixel is decoded.
    ///
    /// Needed because a page lays out around its pictures: without the
    /// size an Image is 0 wide until its pixels come, and user sees the
    /// page jump.
    #[test]
    fn a_picture_has_its_size_in_the_first_frame_with_no_gpu() {
        let mut program: Program<AppState> = started(AppState::default());
        let icon: RectEpx = program.ui().layout().expect("laid out").rect(HOME.note_icon);
        assert_eq!((icon.w, icon.h), (Epx(24.0), Epx(24.0)), "the png's size");
        let title: RectEpx = program.ui().layout().expect("laid out").rect(HOME.title);
        assert!(title.x >= icon.x + icon.w, "the title sits right of the picture: {title:?} {icon:?}");
        open_settings(&mut program, 1.0);
        let banner: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.banner);
        assert_eq!((banner.w, banner.h), (Epx(64.0), Epx(16.0)), "the jpeg's size");
    }

    /// Layer shows above every page when a page tells it to, takes no
    /// touch beside its nodes, counts its own time by its frame call,
    /// and asks for frames only while it shows.
    ///
    /// Needed for what any page may show over itself and what goes away
    /// with time: a toast.
    #[test]
    fn a_layer_shows_above_the_pages_for_a_while_and_takes_no_touch() {
        let mut program: Program<AppState> = started(AppState::default());
        frame(&mut program, 0.016);
        assert!(program.layer::<ToastPage>().is_some(), "the home page added the layer");
        let shows = |program: &Program<AppState>| -> bool { let plate: RectEpx = program.layer_ui::<ToastPage>().expect("the toast").layout().expect("laid out").rect(TOAST.plate); plate.w > Epx(0.0) && plate.h > Epx(0.0) };
        assert!(!shows(&program), "nothing to say yet");
        assert!(!program.frame(SIZE_EPX, 0.016), "a still program asks for no frame");

        program.tap(HOME.add_note, 1.0);
        let_the_slides_end(&mut program);
        program.tap(EDIT.save_note, 2.0);
        frame(&mut program, 0.016);
        assert!(shows(&program), "the edit page told the toast");
        assert_eq!(program.layer_ui::<ToastPage>().expect("the toast").text_of(TOAST.message), Some("Saved"));
        let_the_slides_end(&mut program);
        assert!(program.frame(SIZE_EPX, 0.016), "the toast asks for frames while it shows");

        // A tap on a home page's button goes through the layer.
        program.tap(HOME.open_settings, 3.0);
        assert!(program.page::<SettingsPage>().is_some(), "the layer took no touch");
        let_the_slides_end(&mut program);
        assert!(shows(&program), "the toast stays above the page opened under it");

        for _ in 0..((TOAST_SEC / 0.1) as usize + 2) {
            frame(&mut program, 0.1);
        }
        assert!(!shows(&program), "gone after its time");
        frame(&mut program, 0.016);
        assert!(!program.frame(SIZE_EPX, 0.016), "and asks for no more frames");
    }

    /// Layer is drawn above the page on screen: its plate shows where the
    /// page under it has its background.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_layer_is_drawn_above_the_pages() {
        // Toast's own color: no node of the home page has it.
        const PLATE: [u8; 4] = [0x2E, 0x5C, 0x3E, 0xFF];
        let mut program: Program<AppState> = started(AppState::default());
        program.tap(HOME.add_note, 1.0);
        let_the_slides_end(&mut program);
        program.tap(EDIT.save_note, 2.0);
        let_the_slides_end(&mut program);
        let plate: RectEpx = program.layer_ui::<ToastPage>().expect("the toast").layout().expect("laid out").rect(TOAST.plate);
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_eq!(picture.at((plate.x + Epx(3.0)).0 as u32, (plate.y + Epx(3.0)).0 as u32), PLATE, "the toast's plate, over the home page");
    }

    /// Child page is laid out in the box it was set
    /// in, takes a tap there and tells the page it sits in. It is freed
    /// with that page.
    ///
    /// Needed for a part with its own file and code that several pages
    /// show: a tool strip, a panel.
    #[test]
    fn a_child_page_lives_in_its_box_and_dies_with_its_parent_page() {
        let mut program: Program<AppState> = started(AppState::default());
        frame(&mut program, 0.016);
        let place: RectEpx = program.ui().layout().expect("laid out").rect(HOME.footer);
        let footer: &PageUi = program.child_page_ui(HOME.footer).expect("the footer page is set");
        assert!(program.child_page::<FooterPage>(HOME.footer).is_some());
        assert!(program.is_drawn::<FooterPage>());
        let button: RectEpx = footer.layout().expect("laid out").rect(FOOTER.add_sample);
        assert!(place.w > Epx(0.0) && place.contains(PointEpx { x: button.x, y: button.y }) && place.contains(PointEpx { x: button.x + button.w - Epx(0.5), y: button.y + button.h - Epx(0.5) }), "its button {button:?} sits inside the place {place:?}");
        assert_eq!(footer.text_of(FOOTER.note_count), Some("0 notes"), "its `show` ran");

        let at: PointEpx = button.center();
        assert!(program.touch_finger(Phase::Down, at, 1.0, 1), "the child page takes the finger");
        assert!(program.touch_finger(Phase::Up, at, 1.05, 1));
        frame(&mut program, 0.016);
        assert_eq!(program.app().notes.len(), 1, "its handler ran");
        assert_eq!(program.child_page_ui(HOME.footer).expect("the footer page").text_of(FOOTER.note_count), Some("1 notes"));
        assert_eq!(program.ui().rows(HOME.notes).len(), 1, "the page it sits in was told");

        // Settings page covers the home page: its child page is not
        // drawn either.
        open_settings(&mut program, 1.5);
        assert!(!program.is_drawn::<FooterPage>(), "covered with its page");
        program.back();
        let_the_slides_end(&mut program);
        assert!(program.is_drawn::<FooterPage>(), "back in view with its page");

        // The edit page has a footer of its own: two more pages while
        // it lives, none after.
        let live_before: usize = program.live_page_count();
        program.tap(HOME.add_note, 2.0);
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        assert_eq!(program.live_page_count(), live_before + 2);
        let place: RectEpx = program.ui().layout().expect("laid out").rect(EDIT.footer);
        let button: RectEpx = program.child_page_ui(EDIT.footer).expect("the edit page's footer").layout().expect("laid out").rect(FOOTER.add_sample);
        assert!(place.contains(PointEpx { x: button.x, y: button.y }), "{button:?} in {place:?}");
        program.back();
        program.back();
        let_the_slides_end(&mut program);
        assert_eq!(program.live_page_count(), live_before, "the child page was freed with its page");
        assert!(program.child_page_ui(HOME.footer).is_some(), "the home page's own footer stays");
    }

    /// Child page is drawn over the box it was set
    /// in, and not while its page is covered.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_child_page_is_drawn_with_its_parent_page() {
        const PLATE: [u8; 4] = [0x2C, 0x2F, 0x38, 0xFF];
        let mut program: Program<AppState> = started(AppState::default());
        frame(&mut program, 0.016);
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let button: RectEpx = program.child_page_ui(HOME.footer).expect("the footer page").layout().expect("laid out").rect(FOOTER.add_sample);
        let (x, y): (u32, u32) = ((button.x + Epx(3.0)).0 as u32, (button.y + button.h / 2.0).0 as u32);
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_eq!(picture.at(x, y), PLATE, "the child page's button, left of its text");

        open_settings(&mut program, 1.0);
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_ne!(picture.at(x, y), PLATE, "covered with its page by the settings page");
    }

    /// Touch says whether a page took it. Page takes one on its empty
    /// space, unless it says otherwise: the paper page lets it go on to
    /// the host, and still takes one on its button. Finger keeps its id
    /// from down to up.
    ///
    /// Needed for a painting under the pages: host hands it the fingers
    /// no page took.
    #[test]
    fn a_touch_says_whether_a_page_took_it() {
        let mut program: Program<AppState> = started(AppState::default());
        let at: PointEpx = program.ui().layout().expect("laid out").rect(HOME.title).center();
        assert!(program.touch_finger(Phase::Down, at, 1.0, 7), "a page takes a touch beside its buttons");
        assert!(program.touch_finger(Phase::Up, at, 1.05, 7));
        assert!(!program.touch_finger(Phase::Up, at, 1.1, 9), "a finger that never came down belongs to no page");

        program.tap(HOME.open_paper, 2.0);
        let_the_slides_end(&mut program);
        assert!(program.page::<PaperPage>().is_some());
        let at: PointEpx = program.ui().layout().expect("laid out").rect(crate::ui::paper_page::NAMES.hint).center();
        assert!(!program.touch_finger(Phase::Down, at, 3.0, 7), "a touch on the paper goes on to the host");
        assert!(!program.touch_finger(Phase::Up, at, 3.05, 7));
        let at: PointEpx = program.ui().layout().expect("laid out").rect(crate::ui::paper_page::NAMES.go_back).center();
        assert!(program.touch_finger(Phase::Down, at, 4.0, 3), "its button takes a finger");
        assert!(program.touch_finger(Phase::Up, at, 4.05, 3));
        let_the_slides_end(&mut program);
        assert!(program.page::<PaperPage>().is_none(), "and the button did its work");
    }

    /// Screen's facts and language a host hands a program reach every
    /// page, also one opened later, and stay: frame of another size does
    /// not put program's own guess back.
    ///
    /// Needed on a phone: with insets lost at a turn of the screen, page
    /// draws under the notch.
    #[test]
    fn the_hosts_screen_facts_and_language_reach_every_page_and_stay() {
        use std::sync::Arc;
        use turbodot::gogo::{Locale, Orientation, ScreenClass};
        const SAFE: EdgesEpx = EdgesEpx::new(0.0, 32.0, 0.0, 16.0);

        let mut program: Program<AppState> = started(AppState::default());
        assert_eq!(program.ui().runtime.safe, EdgesEpx::ZERO, "no insets until a host says some");
        assert!(program.ui().runtime.locale.is_none());
        program.set_screen_and_insets(SAFE, Orientation::Landscape, ScreenClass::LandscapeSmall);
        program.set_locale(Some(Arc::new(Locale::english(crate::ui::KEYS))), "bg");
        frame(&mut program, 0.016);
        assert_eq!(program.ui().runtime.safe, SAFE);
        assert!(program.ui().runtime.locale.is_some());

        // Tall frame: program's own guess would be an upright screen
        // with no insets.
        program.frame(SizeEpx::new(300.0, 900.0), 0.016);
        assert_eq!(program.ui().runtime.safe, SAFE, "host's insets stay");

        program.tap(HOME.add_note, 1.0);
        assert!(program.page::<EditPage>().is_some());
        assert!(program.ui().runtime.locale.is_some(), "a page has the language from the moment it is made: its `loaded` writes in it");
        assert_eq!(program.ui().runtime.safe, SAFE, "and the insets");
        program.frame(SizeEpx::new(300.0, 900.0), 0.016);
        assert_eq!(program.ui().runtime.safe, SAFE, "page opened later");
        assert!(program.ui().runtime.locale.is_some(), "page opened later");
    }

    /// Picture page's code makes shows in its Surface from the frame
    /// after it was made, with no GPU. The Surface keeps the size its
    /// file gives it: a second picture of another size moves nothing.
    ///
    /// Needed because such a page runs in a test like any other: its
    /// layout is checked with no GPU.
    #[test]
    fn a_picture_made_in_code_shows_in_its_surface_with_no_gpu() {
        let mut program: Program<AppState> = started(AppState::default());
        open_settings(&mut program, 1.0);
        // The file gives the Surface as many epx as the picture has pixels.
        let side: Epx = Epx(MADE_PICTURE_SIDE_PX as f32);
        let made: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.made_in_code);
        assert_eq!((made.w, made.h), (side, side), "the size the file says");
        let shows_a_picture = |program: &Program<AppState>| -> bool {
            let ui = program.ui();
            let rect: RectEpx = ui.layout().expect("laid out").rect(SETTINGS.made_in_code);
            ui.draws.iter().any(|draw| matches!(draw, turbodot::gogo::Draw::Image { rect: drawn, .. } if *drawn == rect))
        };
        assert!(shows_a_picture(&program), "the Surface draws the picture the page's code made");
        program.ui_mut().set_picture(SETTINGS.made_in_code, WholeSizePx::new(20, 6), vec![0xFF; 20 * 6 * 4]);
        frame(&mut program, 0.016);
        let made: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.made_in_code);
        assert_eq!((made.w, made.h), (side, side), "the second picture is fitted into the same Surface");
        assert!(shows_a_picture(&program));
    }

    /// Picture taken off its Surface (`PageUi::clear_picture`) is not
    /// drawn any more, and one set after shows again. No GPU needed.
    #[test]
    fn a_picture_taken_off_its_surface_is_not_drawn() {
        let mut program: Program<AppState> = started(AppState::default());
        open_settings(&mut program, 1.0);
        let shows_a_picture = |program: &Program<AppState>| -> bool {
            let ui = program.ui();
            let rect: RectEpx = ui.layout().expect("laid out").rect(SETTINGS.made_in_code);
            ui.draws.iter().any(|draw| matches!(draw, turbodot::gogo::Draw::Image { rect: drawn, .. } if *drawn == rect))
        };
        assert!(shows_a_picture(&program));
        program.ui_mut().clear_picture(SETTINGS.made_in_code);
        frame(&mut program, 0.016);
        assert!(!shows_a_picture(&program), "the Surface draws no picture");
        // The file gives the Surface as many epx as the picture has pixels.
        let side: Epx = Epx(MADE_PICTURE_SIDE_PX as f32);
        let made: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.made_in_code);
        assert_eq!((made.w, made.h), (side, side), "the Surface keeps the size its file gives it");
        program.ui_mut().set_picture(SETTINGS.made_in_code, WholeSizePx::new(4, 4), vec![0xFF; 4 * 4 * 4]);
        frame(&mut program, 0.016);
        assert!(shows_a_picture(&program), "a picture set after shows again");
    }

    /// Surface with `aspect=natural` takes the shape of the picture
    /// page's code hands it: as tall as its file says, as wide as the
    /// picture's shape makes it. A picture of another shape changes the
    /// width in the frame after. No GPU needed.
    ///
    /// Needed for a picture whose shape only code knows: a thumbnail of
    /// a user's photo.
    #[test]
    fn a_surface_takes_the_shape_of_a_picture_made_in_code() {
        let mut program: Program<AppState> = started(AppState::default());
        open_settings(&mut program, 1.0);
        let shaped: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.made_shaped);
        assert_eq!((shaped.w, shaped.h), (Epx(24.0), Epx(12.0)), "a 24 x 12 picture in a Surface 12 tall");
        program.ui_mut().set_picture(SETTINGS.made_shaped, WholeSizePx::new(6, 12), vec![0xFF; 6 * 12 * 4]);
        frame(&mut program, 0.016);
        let shaped: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.made_shaped);
        assert_eq!((shaped.w, shaped.h), (Epx(6.0), Epx(12.0)), "a 6 x 12 picture");
    }

    /// Surface with `aspect=natural` takes the shape of a texture page's
    /// code hands it, in the frame drawn with it.
    ///
    /// Needed for a picture page draws on the GPU whose shape only code
    /// knows.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_surface_takes_the_shape_of_a_texture_made_in_code() {
        use turbodot::wgpu;
        let mut program: Program<AppState> = started(AppState::default());
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut renderer: gogo_wgpu::UiRenderer = gogo_wgpu::UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
        open_settings(&mut program, 1.0);
        let size: wgpu::Extent3d = wgpu::Extent3d { width: 36, height: 12, depth_or_array_layers: 1 };
        let texture: wgpu::Texture = gpu.device.create_texture(&wgpu::TextureDescriptor { label: Some("shaped"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None });
        program.ui_mut().set_picture_texture(SETTINGS.made_shaped, turbodot::Tex_Image_Straight_Srgb_4xU8_RGBA::new(&texture), turbodot::Pixels::Changed);
        program.gpu_draw(&mut renderer, &gpu);
        let shaped: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.made_shaped);
        assert_eq!((shaped.w, shaped.h), (Epx(36.0), Epx(12.0)), "a 36 x 12 texture, in the frame drawn with it");
    }

    /// Surface handed one rectangle of a texture shows that rectangle:
    /// the draw shows the texture through it, and `aspect=natural` takes
    /// its shape. A whole texture after it takes the rectangle back.
    ///
    /// Needed for many small pictures a page draws into one texture in
    /// one pass (thumbnails), each shown by a Surface of its own.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_surface_shows_a_slice_of_a_texture() {
        use turbodot::wgpu;
        let mut program: Program<AppState> = started(AppState::default());
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut renderer: gogo_wgpu::UiRenderer = gogo_wgpu::UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
        open_settings(&mut program, 1.0);
        let size: wgpu::Extent3d = wgpu::Extent3d { width: 36, height: 12, depth_or_array_layers: 1 };
        let texture: wgpu::Texture = gpu.device.create_texture(&wgpu::TextureDescriptor { label: Some("sheet"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None });
        let whole: turbodot::Tex_Image_Straight_Srgb_4xU8_RGBA = turbodot::Tex_Image_Straight_Srgb_4xU8_RGBA::new(&texture);
        // The window the Surface's picture is drawn through, if it draws one.
        let drawn_window = |program: &Program<AppState>| -> Option<Option<[f32; 4]>> {
            let rect: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.made_shaped);
            program.ui().draws.iter().find_map(|draw| match draw {
                turbodot::gogo::Draw::Image { rect: drawn, window, .. } if *drawn == rect => Some(*window),
                _ => None,
            })
        };

        program.ui_mut().set_picture_texture(SETTINGS.made_shaped, whole.slice([30, 0, 6, 12]), turbodot::Pixels::Changed);
        program.gpu_draw(&mut renderer, &gpu);
        let shaped: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.made_shaped);
        assert_eq!((shaped.w, shaped.h), (Epx(6.0), Epx(12.0)), "the slice's 6 x 12, not the texture's 36 x 12");
        assert_eq!(drawn_window(&program), Some(Some([30.0, 0.0, 6.0, 12.0])));
        let values_after_first: usize = program.ui().page.values.len();

        program.ui_mut().set_picture_texture(SETTINGS.made_shaped, whole.slice([0, 0, 12, 12]), turbodot::Pixels::Changed);
        program.gpu_draw(&mut renderer, &gpu);
        let shaped: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.made_shaped);
        assert_eq!((shaped.w, shaped.h), (Epx(12.0), Epx(12.0)), "another slice of the same texture");
        assert_eq!(drawn_window(&program), Some(Some([0.0, 0.0, 12.0, 12.0])));

        program.ui_mut().set_picture_texture(SETTINGS.made_shaped, whole, turbodot::Pixels::Changed);
        program.gpu_draw(&mut renderer, &gpu);
        let shaped: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.made_shaped);
        assert_eq!((shaped.w, shaped.h), (Epx(36.0), Epx(12.0)), "the whole texture again");
        assert_eq!(drawn_window(&program), Some(None), "no window left behind");

        program.ui_mut().set_picture_texture(SETTINGS.made_shaped, whole.slice([30, 0, 6, 12]), turbodot::Pixels::Changed);
        program.gpu_draw(&mut renderer, &gpu);
        assert_eq!(drawn_window(&program), Some(Some([30.0, 0.0, 6.0, 12.0])));
        assert_eq!(program.ui().page.values.len(), values_after_first, "later slices reuse the Surface's numbers");

        // A slice taken off takes its rectangle along: pixels set after
        // show whole.
        program.ui_mut().clear_picture(SETTINGS.made_shaped);
        program.ui_mut().set_picture(SETTINGS.made_shaped, WholeSizePx::new(4, 12), vec![0xFF; 4 * 12 * 4]);
        frame(&mut program, 0.016);
        program.gpu_draw(&mut renderer, &gpu);
        let shaped: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.made_shaped);
        assert_eq!((shaped.w, shaped.h), (Epx(4.0), Epx(12.0)), "the 4 x 12 pixels' shape");
        assert_eq!(drawn_window(&program), Some(None), "no window left behind");
    }

    /// A slice outside its texture is a mistake in the page's code, and
    /// says which rectangle and which texture.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    #[should_panic(expected = "slice: [30, 0, 7, 12] is not a rectangle inside the texture's 36 x 12 pixels")]
    fn a_slice_past_its_texture_panics() {
        use turbodot::wgpu;
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let size: wgpu::Extent3d = wgpu::Extent3d { width: 36, height: 12, depth_or_array_layers: 1 };
        let texture: wgpu::Texture = gpu.device.create_texture(&wgpu::TextureDescriptor { label: Some("sheet"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: None });
        let _ = turbodot::Tex_Image_Straight_Srgb_4xU8_RGBA::new(&texture).slice([30, 0, 7, 12]);
    }

    /// Texture and pixels taken off their Surfaces leave the renderer at
    /// the next GPU frame, and the texture is freed once the page's code
    /// holds it no more; a texture set after shows again. A page freed
    /// right after it took its picture off leaves nothing behind.
    ///
    /// Needed for a page that lets go of a big picture before it is
    /// gone (a photo, while the page slides out): without the call the
    /// picture stays on the GPU until the page is freed.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_picture_taken_off_its_surface_leaves_the_gpu() {
        use turbodot::wgpu;
        let paper_surface = crate::ui::paper_page::NAMES.paper;
        let mut program: Program<AppState> = started(AppState::default());
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut renderer: gogo_wgpu::UiRenderer = gogo_wgpu::UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);

        // Pixels (`set_picture`): the settings page's picture.
        open_settings(&mut program, 1.0);
        let made: RectEpx = program.ui().layout().expect("laid out").rect(SETTINGS.made_in_code);
        let pixels_key = program.ui().draws.iter().find_map(|draw| match draw {
            turbodot::gogo::Draw::Image { image, rect, .. } if *rect == made => Some(*image),
            _ => None,
        });
        let pixels_key = pixels_key.expect("the Surface draws its picture");
        program.gpu_draw(&mut renderer, &gpu);
        assert!(renderer.has_image(pixels_key), "the pixels are with the renderer");
        program.ui_mut().clear_picture(SETTINGS.made_in_code);
        frame(&mut program, 0.016);
        program.gpu_draw(&mut renderer, &gpu);
        assert!(!renderer.has_image(pixels_key), "the pixels left the renderer");
        program.back();
        let_the_slides_end(&mut program);

        // A texture (`set_picture_texture`): the paper page's paper.
        program.go(PaperPage::default());
        let_the_slides_end(&mut program);
        let shows_the_paper = |program: &Program<AppState>| -> bool {
            let ui = program.ui();
            let rect: RectEpx = ui.layout().expect("laid out").rect(paper_surface);
            ui.draws.iter().any(|draw| matches!(draw, turbodot::gogo::Draw::Image { rect: drawn, .. } if *drawn == rect))
        };
        program.gpu_draw(&mut renderer, &gpu);
        assert_eq!(renderer.debug_held_external_count(), 1, "the paper's texture is with the renderer");
        assert!(shows_the_paper(&program));

        program.ui_mut().clear_picture(paper_surface);
        frame(&mut program, 0.016);
        assert!(!shows_the_paper(&program), "the Surface draws no picture");
        assert_eq!(renderer.debug_held_external_count(), 1, "the renderer lets go at its next frame, not before");
        program.gpu_draw(&mut renderer, &gpu);
        assert_eq!(renderer.debug_held_external_count(), 0, "the texture left the renderer");
        // The page holds it no more: a renderer made new asks every page
        // for its textures again (a picture of the program does that),
        // and gets none for this Surface.
        gpu.draw_program(&mut program).expect("the pages are drawn");
        program.gpu_draw(&mut renderer, &gpu);
        assert_eq!(renderer.debug_held_external_count(), 0, "the page hands the texture to no renderer again");
        assert!(!shows_the_paper(&program));

        // A texture set after shows again, under the Surface's own key.
        let size: wgpu::Extent3d = wgpu::Extent3d { width: 2, height: 2, depth_or_array_layers: 1 };
        let second: wgpu::Texture = gpu.device.create_texture(&wgpu::TextureDescriptor { label: Some("second paper"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None });
        program.ui_mut().set_picture_texture(paper_surface, turbodot::Tex_Image_Straight_Srgb_4xU8_RGBA::new(&second), turbodot::Pixels::Changed);
        program.gpu_draw(&mut renderer, &gpu);
        frame(&mut program, 0.016);
        assert!(shows_the_paper(&program), "the second texture shows");
        assert_eq!(renderer.debug_held_external_count(), 1);

        // Taken off and set again before a GPU frame came between: the
        // one set last is the one the renderer has.
        program.ui_mut().clear_picture(paper_surface);
        program.ui_mut().set_picture_texture(paper_surface, turbodot::Tex_Image_Straight_Srgb_4xU8_RGBA::new(&second), turbodot::Pixels::Changed);
        frame(&mut program, 0.016);
        program.gpu_draw(&mut renderer, &gpu);
        assert_eq!(renderer.debug_held_external_count(), 1, "set after the clear: still shown");

        // Taken off, and the page freed before a GPU frame came: the
        // renderer still lets go.
        program.ui_mut().clear_picture(paper_surface);
        program.back();
        let_the_slides_end(&mut program);
        program.free_cached_pages();
        program.gpu_draw(&mut renderer, &gpu);
        assert_eq!(renderer.debug_held_external_count(), 0, "nothing of the freed page is left with the renderer");
    }

    /// Texture a page draws into again, and says so (`Pixels::Changed`), is
    /// repainted where its Surface shows; one it hands over as it was, or not
    /// at all, is not.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn only_a_texture_that_was_drawn_into_is_repainted() {
        use gogo_wgpu::{ChangedParts, FrameCells, Parts, UiRenderer};
        use turbodot::{Pixels, Tex_Image_Straight_Srgb_4xU8_RGBA, wgpu};
        let nothing: ChangedParts = ChangedParts::Parts(Parts::default());
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut renderer: UiRenderer = UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
        let mut program: Program<AppState> = started(AppState::default());
        program.go(PaperPage::default());
        let_the_slides_end(&mut program);
        let mut next_frame = |program: &mut Program<AppState>| -> FrameCells {
            frame(program, 0.0);
            prepare_frame(program, &mut renderer, &gpu);
            program.ask_surface_changes(&mut renderer);
            let mut cells = FrameCells::default();
            renderer.fill_frame_cells(&mut cells);
            cells
        };
        let paper: turbodot::gogo::PictureSurface = ui::paper_page::NAMES.paper;
        let texture: wgpu::Texture = gpu.device.create_texture(&wgpu::TextureDescriptor { label: Some("paper of the test"), size: wgpu::Extent3d { width: 2, height: 2, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None });
        let picture = Tex_Image_Straight_Srgb_4xU8_RGBA::new(&texture);
        next_frame(&mut program);
        let before: FrameCells = next_frame(&mut program);
        assert_eq!(next_frame(&mut program).changed_since(&before), nothing, "no texture was handed over");
        program.ui_mut().set_picture_texture(paper, picture, Pixels::Same);
        let other: FrameCells = next_frame(&mut program);
        assert_ne!(other.changed_since(&before), nothing, "another texture, whatever is said of it");
        program.ui_mut().set_picture_texture(paper, picture, Pixels::Same);
        assert_eq!(next_frame(&mut program).changed_since(&other), nothing);
        program.ui_mut().set_picture_texture(paper, picture, Pixels::Changed);
        program.ui_mut().set_picture_texture(paper, picture, Pixels::Same);
        let drawn_into: FrameCells = next_frame(&mut program);
        assert_ne!(drawn_into.changed_since(&other), nothing, "drawn into, before it was handed over once more");
        assert_eq!(next_frame(&mut program).changed_since(&drawn_into), nothing);
    }

    /// Picture page's code makes shows its pixels where its Surface sits,
    /// in every picture of the page; a second one takes its place; page
    /// freed, then made again, shows it again.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_picture_made_in_code_shows_its_pixels() {
        const RED: [u8; 4] = [0xE0, 0x20, 0x20, 0xFF];
        let center = |rect: RectEpx| -> (u32, u32) { ((rect.x + rect.w / 2.0).0 as u32, (rect.y + rect.h / 2.0).0 as u32) };

        let mut program: Program<AppState> = started(AppState::default());
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        open_settings(&mut program, 1.0);
        let (x, y): (u32, u32) = center(program.ui().layout().expect("laid out").rect(SETTINGS.made_in_code));
        for round in 0..2 {
            let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
            assert_eq!(picture.at(x, y), MADE_PICTURE_COLOR, "the pixels the page made, picture {round} of the page");
        }

        let red: Vec<u8> = RED.repeat((MADE_PICTURE_SIDE_PX * MADE_PICTURE_SIDE_PX) as usize);
        program.ui_mut().set_picture(SETTINGS.made_in_code, WholeSizePx::new(MADE_PICTURE_SIDE_PX, MADE_PICTURE_SIDE_PX), red);
        frame(&mut program, 0.016);
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_eq!(picture.at(x, y), RED, "the second picture in the first one's place");

        // Page freed: its picture leaves the GPU. Made again: shows again.
        program.back();
        let_the_slides_end(&mut program);
        program.free_cached_pages();
        gpu.draw_program(&mut program).expect("the pages are drawn");
        open_settings(&mut program, 5.0);
        let (x, y): (u32, u32) = center(program.ui().layout().expect("laid out").rect(SETTINGS.made_in_code));
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_eq!(picture.at(x, y), MADE_PICTURE_COLOR, "the page made again shows its own picture");
    }

    /// Host tells a live page something from outside the pages, and
    /// hears when no such page is alive.
    #[test]
    fn a_host_tells_a_page_something() {
        let mut program: Program<AppState> = started(AppState::default());
        assert!(program.with_page::<ToastPage>(|toast, host| toast.say(host, "From the host")));
        frame(&mut program, 0.016);
        assert_eq!(program.layer_ui::<ToastPage>().expect("the toast layer").text_of(TOAST.message), Some("From the host"));
        assert!(!program.with_page::<EditPage>(|_, _| panic!("no edit page is alive")), "no such page: the host hears it");
    }

    /// Page closed and opened again within its slide out: the one that
    /// leaves is off screen at once, and a tell reaches the new one.
    #[test]
    fn a_tell_reaches_the_page_opened_while_one_of_its_type_was_leaving() {
        let mut program: Program<AppState> = started(AppState { notes: vec!["Note 1".to_string()], ..AppState::default() });
        let live_at_home: usize = program.live_page_count();
        program.tap(HOME.clear_notes, 1.0);
        let_the_slides_end(&mut program);
        assert!(program.back(), "the clear page uses the back request");
        assert!(program.is_page_arriving_or_leaving() && program.is_drawn::<ClearPage>(), "the clear page slides out");
        program.go(ClearPage);
        assert_eq!(program.live_page_count(), live_at_home + 1, "the one that was leaving is freed as the new one opens");
        assert!(program.with_page::<ClearPage>(|_, host| host.ui.set_text(CLEAR.clear_all, "told")));
        assert_eq!(program.ui().text_of(CLEAR.clear_all), Some("told"), "the page on screen was told");
        let_the_slides_end(&mut program);
        assert_eq!(program.live_page_count(), live_at_home + 1);
        assert_eq!(program.ui().text_of(CLEAR.clear_all), Some("told"), "and the page on screen keeps what it was told");
    }

    /// Host with a page of its own beside a program's pages, drawn by
    /// one renderer: the program's picture loader uploads what the
    /// host's page draws, keeps a `release=unused` picture that page
    /// names while a page of the program is freed, and frees it once
    /// the host says its page is gone. In a picture the host's page
    /// shows above the program's.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_hosts_own_page_gets_its_pictures_and_shows_above_the_programs() {
        use std::time::{Duration, Instant};
        use turbodot::gogo::{Orientation, ScreenClass};
        use turbodot::pages::{PageId, PagePlatform, PageStack};

        const BACK: [u8; 4] = [0x17, 0x18, 0x1C, 0xFF];
        /// `clear_page.gogo` as a first page: names no picture.
        struct PlainPage;
        impl Page<AppState> for PlainPage {
            const PAGE: &'static BuiltPage = &clear_page::PAGE;
            type Handler = clear_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<clear_page::Handler>) {}
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), PlainPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let banner = program.assets().images.get("res://assets/banner.jpg").expect("the jpeg");

        // Host's own page: the settings page's file, laid out with the
        // program's text engine and picture table.
        let mut host_pages: PageStack = PageStack::new();
        let settings: PageId = host_pages.add(PageUi::from_static(&settings_page::PAGE));
        let platform: PagePlatform = PagePlatform::new(EdgesEpx::ZERO, Orientation::from_view(SIZE_EPX), ScreenClass::from_view(SIZE_EPX), None);
        host_pages.frame(0.0, (SIZE_EPX * PxPerEpx(1.0)).to_whole(), PxPerEpx(1.0), &platform, program.assets());
        let place: RectEpx = host_pages.get(settings).layout().expect("laid out").rect(SETTINGS.banner);
        let (x, y): (u32, u32) = ((place.x + place.w / 2.0).0 as u32, (place.y + place.h / 2.0).0 as u32);

        // In a picture: the host's page above the program's, with its
        // picture.
        let alone: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_ne!(alone.at(2, 2), BACK, "the program's own page is see-through at its corner");
        let both: turbodot::Picture = gpu.draw_program_with_host_pages(&mut program, &host_pages).expect("the pages are drawn");
        assert_eq!(both.at(2, 2), BACK, "the host's page covers the program's");
        assert_ne!(both.at(x, y), BACK, "the host's page shows its picture");

        // Frame by frame, with a renderer of the host's own.
        let mut renderer: gogo_wgpu::UiRenderer = gogo_wgpu::UiRenderer::new(&gpu.device, turbodot::wgpu::TextureFormat::Rgba8Unorm, None);
        program.assets_mut().images.forget_uploads();
        program.gpu_draw(&mut renderer, &gpu);
        assert!(!program.is_loading_pictures() && program.assets().images.pending_bytes(banner).is_some(), "the program alone asks for no picture of the host's page");
        let deadline: Instant = Instant::now() + Duration::from_secs(5);
        while program.assets().images.pending_bytes(banner).is_some() {
            program.gpu_draw_beside(&mut renderer, &gpu, &host_pages);
            assert!(Instant::now() < deadline, "the host's picture was never uploaded");
            std::thread::yield_now();
        }

        // A page of the program is freed: the host's live page still
        // names the picture.
        program.go(ClearPage);
        let_the_slides_end(&mut program);
        program.back();
        let_the_slides_end(&mut program);
        program.gpu_draw_beside(&mut renderer, &gpu, &host_pages);
        assert!(program.assets().images.pending_bytes(banner).is_none(), "kept: a live page of the host names it");

        // The host's page is gone, and the host says so.
        host_pages.remove(settings);
        program.gpu_draw_beside(&mut renderer, &gpu, &host_pages);
        assert!(program.assets().images.pending_bytes(banner).is_none(), "nothing is freed until the host says a page is gone");
        program.host_freed_a_page();
        program.gpu_draw_beside(&mut renderer, &gpu, &host_pages);
        assert!(program.assets().images.pending_bytes(banner).is_some(), "freed: no live page names it");
    }

    /// Host reaches the text engine and the picture table the program's
    /// pages use, and adds a picture's key of its own there.
    ///
    /// Needed by a host with pages of its own beside the program's: one
    /// renderer draws both.
    #[test]
    fn a_host_reaches_the_programs_picture_table() {
        let mut program: Program<AppState> = started(AppState::default());
        assert!(program.assets().images.get("res://assets/note.png").is_some(), "a picture a page names");
        let before: usize = program.assets().images.len();
        let key = program.assets_mut().images.intern("host://its-own-picture");
        assert_eq!(program.assets().images.len(), before + 1);
        assert_eq!(program.assets().images.name(key), "host://its-own-picture");
    }

    /// Host changes program-wide state and adds a picture's key in one
    /// call, each through the half `app_and_assets_mut` hands out.
    ///
    /// Needed by host code that names a picture from something the
    /// state holds: `app_mut` and `assets_mut` each borrow the whole
    /// program.
    #[test]
    fn a_host_reaches_state_and_picture_table_at_once() {
        let mut program: Program<AppState> = started(AppState::default());
        let before: usize = program.assets().images.len();
        let (app, assets) = program.app_and_assets_mut();
        app.notes.push(String::from("a note"));
        let key = assets.images.intern(&format!("host://note/{}", app.notes.len()));
        assert_eq!(program.app().notes.len(), 1, "the state's half");
        assert_eq!(program.assets().images.len(), before + 1, "the picture table's half");
        assert_eq!(program.assets().images.name(key), "host://note/1");
    }

    /// Picture loads late only when every line that names it says
    /// `loading=lazy`: the jpeg does, the png is also named by a line
    /// without the mark.
    ///
    /// Needed because a page that shows a picture at once wants it in its
    /// first frame: decoded late, user sees an empty place first.
    #[test]
    fn a_picture_loads_late_only_when_every_line_says_so() {
        let table: turbodot::pages::ImageTable = turbodot::pictures::image_table(crate::ui::BUILT.tables, crate::ui::BUILT.release_unused);
        let (icon, banner) = (table.get("res://assets/note.png").expect("the png"), table.get("res://assets/banner.jpg").expect("the jpeg"));
        assert!(!table.is_lazy(icon), "the home page names the png with no mark");
        assert!(table.is_lazy(banner), "every line that names the jpeg says lazy");
        assert_eq!((table.size(icon), table.size(banner)), (Some(WholeSizePx::new(24, 24)), Some(WholeSizePx::new(64, 16))));
        assert_eq!(table.pending_count(), 2, "both still to decode");
    }

    /// Pictures show in a picture of the pages: a png, and a jpeg marked
    /// `loading=lazy`, each in its own colors where its Image sits. Second
    /// picture of same page shows them again.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn pictures_show_where_their_images_sit() {
        const ORANGE: [u8; 4] = [255, 136, 0, 255];
        const BLUE: [u8; 4] = [32, 96, 192, 255];
        let center = |rect: RectEpx| -> (u32, u32) { ((rect.x + rect.w / 2.0).0 as u32, (rect.y + rect.h / 2.0).0 as u32) };

        let mut program: Program<AppState> = started(AppState::default());
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let (x, y): (u32, u32) = center(program.ui().layout().expect("laid out").rect(HOME.note_icon));
        for round in 0..2 {
            let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
            assert_eq!(picture.at(x, y), ORANGE, "the png, picture {round} of the page");
        }

        open_settings(&mut program, 1.0);
        let (x, y): (u32, u32) = center(program.ui().layout().expect("laid out").rect(SETTINGS.banner));
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        let seen: [u8; 4] = picture.at(x, y);
        // A jpeg does not keep a color to the last digit.
        assert!((0..4).all(|i| seen[i].abs_diff(BLUE[i]) <= 3), "the lazy jpeg: {seen:?}");
    }
    /// Touch before first frame lands on nothing, and outline is empty.
    #[test]
    fn a_touch_before_the_first_frame_does_nothing() {
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), HomePage).expect("the pages can be shown");
        assert_eq!(program.ui().outline(), "");
        program.touch(Phase::Down, PointEpx::new(50.0, 600.0), 0.0);
        program.touch(Phase::Up, PointEpx::new(50.0, 600.0), 0.05);
        assert_eq!(program.depth(), 1);
        frame(&mut program, 0.0);
        assert!(program.ui().outline().starts_with("View homePage x=0 y=0 w=480 h=640"), "{}", program.ui().outline());
    }

    /// Second picture of one program shows its letters, as first does.
    ///
    /// Needed because `Gpu::draw_program` makes a renderer for each
    /// picture, and each renderer must upload the letters by itself: a
    /// second picture came out with every plate and no letters.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_second_picture_of_a_program_shows_its_letters() {
        const INK: [u8; 4] = [0xE8, 0xE8, 0xEC, 0xFF];
        let mut program: Program<AppState> = started(AppState::default());
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let title: RectEpx = program.ui().layout().expect("laid out").rect(HOME.title);
        let ink_in_title = |picture: &turbodot::Picture| -> usize { (title.y.0 as u32..(title.y + title.h).0 as u32).flat_map(|y| (title.x.0 as u32..(title.x + title.w).0 as u32).map(move |x| (x, y))).filter(|&(x, y)| picture.at(x, y) == INK).count() };

        let first: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        let first_ink: usize = ink_in_title(&first);
        assert!(first_ink > 20, "the precondition: first picture shows the title: {first_ink} ink-colored pixels");
        let second: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_eq!(ink_in_title(&second), first_ink, "second picture shows the title too");
        assert!(second == first, "and is the first, pixel for pixel");
    }

    /// Pages drawn on a real GPU at two device pixels per epx: twice the
    /// pixels, page's own colors where page says, same bytes in a PNG read
    /// back from disk.
    ///
    /// Ignored unless asked for: needs a GPU adapter, which a hosted test
    /// machine may not have, and a test that returned early there would
    /// count as passed without having run. On a machine with a GPU:
    ///
    ///     cargo test -p turbodot-example-notes -- --include-ignored
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn the_pages_are_drawn_to_a_picture_in_device_pixels() {
        const BACK: [u8; 4] = [0x17, 0x18, 0x1C, 0xFF];
        const PLATE: [u8; 4] = [0x2C, 0x2F, 0x38, 0xFF];

        let mut program: Program<AppState> = started(AppState::default());
        program.set_px_per_epx(PxPerEpx(2.0));
        frame(&mut program, 0.0);
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_eq!((picture.width, picture.height), (960, 1280));
        assert_eq!(picture.at(950, 20), BACK, "the page's background");
        let button: RectEpx = program.ui().layout().expect("laid out").rect(HOME.add_note);
        assert_eq!(picture.at(((button.x + Epx(3.0)) * PxPerEpx(2.0)).0 as u32, ((button.y + button.h / 2.0) * PxPerEpx(2.0)).0 as u32), PLATE, "the button's plate, left of its text");

        let file = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures/notes_home_page.png"));
        picture.save_png(&file).expect("the picture is saved");
        let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&file).expect("the saved file")));
        let mut reader = decoder.read_info().expect("a PNG");
        let mut bytes: Vec<u8> = vec![0; reader.output_buffer_size().expect("a size")];
        let info = reader.next_frame(&mut bytes).expect("the pixels");
        assert_eq!((info.width, info.height, info.color_type), (960, 1280, png::ColorType::Rgba));
        assert_eq!(&bytes[..info.buffer_size()], &picture.pixels.Bytes[..], "the file holds the picture's bytes");

        // Overlay: home page's button still shows through its dark sheet,
        // darker than before and not black.
        program.tap(HOME.clear_notes, 1.0);
        let_the_slides_end(&mut program);
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        let seen: [u8; 4] = picture.at(((button.x + Epx(3.0)) * PxPerEpx(2.0)).0 as u32, ((button.y + button.h / 2.0) * PxPerEpx(2.0)).0 as u32);
        assert!(seen[0] > 0 && seen[0] < PLATE[0] && seen[3] == 0xFF, "home page's button under the overlay's sheet: {seen:?}");
    }

    /// `stacked_page.gogo` with a child page in its box: a plate under
    /// the box, a button and a list over it.
    struct StackedPage;
    impl Page<AppState> for StackedPage {
        const PAGE: &'static BuiltPage = &stacked_page::PAGE;
        type Handler = stacked_page::Handler;
        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.nav.set_child_page(STACKED.child_box, SheetPart);
        }
        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<stacked_page::Handler>) {
            if event.handler == stacked_page::Handler::Over {
                host.app.page_log.push("over pressed");
            }
        }
    }

    /// `dropped_page.gogo` as a child page: a dark sheet over its whole
    /// box with one button in the middle. It takes every touch.
    struct SheetPart;
    impl Page<AppState> for SheetPart {
        const PAGE: &'static BuiltPage = &dropped_page::PAGE;
        type Handler = dropped_page::Handler;
        fn handle(&mut self, host: &mut Host<AppState>, _event: PageEvent<dropped_page::Handler>) {
            host.app.page_log.push("part pressed");
        }
        fn left(&mut self, host: &mut Host<AppState>) {
            host.app.page_log.push("part left");
        }
    }

    /// Program with `StackedPage` on screen, in place.
    fn stacked() -> Program<AppState> {
        let mut program: Program<AppState> = started(AppState::default());
        program.go(StackedPage);
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        program.app_mut().page_log.clear();
        program
    }

    /// Which page each draw list the renderer gets is of, bottom first,
    /// for the stacked page ("parent") and its child page ("child"), with
    /// the rectangles of that list's plates.
    fn stacked_lists(program: &Program<AppState>) -> Vec<(&'static str, Vec<RectEpx>)> {
        use gogo_wgpu::DrawLists;
        let parent: *const turbodot::gogo::Page = &program.ui().page;
        let child: Option<*const turbodot::gogo::Page> = program.child_page_ui(STACKED.child_box).map(|ui| &ui.page as *const turbodot::gogo::Page);
        let mut lists: Vec<(&'static str, Vec<RectEpx>)> = Vec::new();
        program.for_each_list(&mut |draws, page| {
            let of: *const turbodot::gogo::Page = page;
            let name: &'static str = if of == parent {
                "parent"
            } else if Some(of) == child {
                "child"
            } else {
                return;
            };
            let plates: Vec<RectEpx> = draws.iter().filter_map(|draw| if let turbodot::gogo::Draw::Quad { rect, .. } = draw { Some(*rect) } else { None }).collect();
            lists.push((name, plates));
        });
        lists
    }

    /// Child page is drawn at its box's place in its parent page's
    /// file: over what the file writes before the box, under what it
    /// writes after.
    ///
    /// Needed so a file's order says what is on top. Drawn after its
    /// whole parent, a dialog set in a box covered the toolbar the file
    /// wrote after that box.
    #[test]
    fn a_child_page_is_drawn_at_its_box_s_place_in_its_parent_s_file() {
        let program: Program<AppState> = stacked();
        let lists: Vec<(&'static str, Vec<RectEpx>)> = stacked_lists(&program);
        let names: Vec<&'static str> = lists.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["parent", "child", "parent"], "the parent's list is cut at the box, the child page's list between the parts");
        let (under, over): (RectEpx, RectEpx) = (program.ui().layout().expect("laid out").rect(STACKED.under), program.ui().layout().expect("laid out").rect(STACKED.over));
        assert!(lists[0].1.contains(&under) && !lists[0].1.contains(&over), "before the child page: the plate under it, not the button over it");
        assert_eq!(lists[2].1.first(), Some(&over), "after the child page: the button the file writes after the box comes first");
    }

    /// The same order, in pixels: the button written after the box shows
    /// its own plate, not darkened by the child page's sheet; beside the
    /// button the sheet darkens the plate written before the box.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_child_page_shows_under_what_its_parent_writes_after_its_box() {
        const PLATE: [u8; 4] = [0x2C, 0x2F, 0x38, 0xFF];
        const WARN: [u8; 4] = [0xE0, 0xA0, 0x40, 0xFF];
        let mut program: Program<AppState> = stacked();
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        let over: RectEpx = program.ui().layout().expect("laid out").rect(STACKED.over);
        assert_eq!(picture.at((over.x + Epx(3.0)).0 as u32, (over.y + over.h / 2.0).0 as u32), PLATE, "the button's own plate, over the child page's sheet");
        let seen: [u8; 4] = picture.at(20, 20);
        assert!(seen[0] < WARN[0] && seen[0] > 0 && seen[3] == 0xFF, "the plate under the box, darkened by the child page's sheet: {seen:?}");
    }

    /// A press follows the drawn order: on a button the file writes
    /// after the box it is the parent page's, on the child page's own
    /// button it is the child page's.
    ///
    /// Needed because the child page here takes every touch in its box:
    /// asked first, it would take the press on the button drawn over it.
    #[test]
    fn a_press_on_what_is_drawn_over_a_child_page_goes_to_the_parent_page() {
        let mut program: Program<AppState> = stacked();
        program.tap(STACKED.over, 1.0);
        assert_eq!(program.app().page_log, ["over pressed"], "the button over the child page took its own press");

        let button: RectEpx = program.child_page_ui(STACKED.child_box).expect("the child page").layout().expect("laid out").rect(dropped_page::NAMES.got_it);
        let at: PointEpx = button.center();
        assert!(program.touch_finger(Phase::Down, at, 2.0, 1));
        assert!(program.touch_finger(Phase::Up, at, 2.05, 1));
        assert_eq!(program.app().page_log, ["over pressed", "part pressed"], "the child page's button took its own press");
    }

    /// A wheel turn follows the drawn order too: over a list the file
    /// writes after the box, the list moves.
    ///
    /// Needed because a page that takes every touch keeps a turn it has
    /// nothing for: the child page would keep the turn and the list
    /// drawn over it would stand still.
    #[test]
    fn a_wheel_turn_over_what_is_drawn_over_a_child_page_goes_to_the_parent_page() {
        let mut program: Program<AppState> = stacked();
        let list: RectEpx = program.ui().layout().expect("laid out").rect(STACKED.list);
        assert!(program.wheel(PointEpx { x: list.x + list.w / 2.0, y: list.y + list.h / 2.0 }, -2.0, turbodot::gogo::Mods::NONE));
        frame(&mut program, 0.016);
        assert!(program.ui().scroll_of(STACKED.list).y > Epx(0.0), "the list over the child page moved");
    }

    /// A child page in a zoomed box is larger with it: laid out at the box's
    /// zoom, and a press lands on its button where it shows.
    ///
    /// Needed because the page in the box has a layout of its own, which knows
    /// nothing of the page around it.
    #[test]
    fn a_child_page_zooms_with_its_box() {
        let mut program: Program<AppState> = stacked();
        let button = |program: &Program<AppState>| program.child_page_ui(STACKED.child_box).expect("the child page").layout().expect("laid out").rect(dropped_page::NAMES.got_it);
        let was: RectEpx = button(&program);
        program.ui_mut().runtime.set_prop_instant(STACKED.child_box, prop::ZOOM, 2.0);
        frame(&mut program, 0.016);
        frame(&mut program, 0.016);
        let is: RectEpx = button(&program);
        // A pixel: the engine measures letters in whole ones.
        assert!((is.w - was.w * 2.0).abs() <= Epx(1.0) && (is.h - was.h * 2.0).abs() <= Epx(1.0), "{is:?}, {was:?}");
        assert!(program.touch_finger(Phase::Down, is.center(), 2.0, 1));
        assert!(program.touch_finger(Phase::Up, is.center(), 2.05, 1));
        assert_eq!(program.app().page_log, ["part pressed"]);
    }

    /// `ui/map_page.gogo`: a ground that pans both ways, with a child page on it.
    struct MapPage;
    impl Page<AppState> for MapPage {
        const PAGE: &'static BuiltPage = &crate::ui::map_page::PAGE;
        type Handler = crate::ui::map_page::Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.nav.set_child_page(crate::ui::map_page::NAMES.part_box, SheetPart);
        }

        fn handle(&mut self, host: &mut Host<AppState>, _event: PageEvent<Self::Handler>) {
            host.app.page_log.push("drawn on");
        }
    }

    /// The mouse's middle button moves a ground that is larger than the window,
    /// as a hand moves a map: also where a page in a box of it has a button. A
    /// box that takes every button of the mouse keeps this one. The wheel over
    /// that page's button moves the ground too: the page has no use for it.
    ///
    /// Red when a page in a box keeps the wheel to itself, or when a drag goes
    /// on after the button is let go.
    #[test]
    fn the_middle_button_and_the_wheel_move_a_map_under_a_page_on_it() {
        const MAP: crate::ui::map_page::Names = crate::ui::map_page::NAMES;
        let mut program: Program<AppState> = started(AppState::default());
        program.go(MapPage);
        let_the_slides_end(&mut program);
        let drag = |program: &mut Program<AppState>, from: PointEpx| -> PointEpx {
            let (before, to): (PointEpx, PointEpx) = (program.ui().scroll_of(MAP.map), from - PointEpx::new(40.0, 25.0));
            program.mouse_button(Buttons::MIDDLE, true, from, 2.0, Mods::NONE);
            program.mouse_moved(to, 2.1, Mods::NONE);
            program.mouse_button(Buttons::MIDDLE, false, to, 2.2, Mods::NONE);
            program.mouse_moved(from, 2.3, Mods::NONE);
            frame(program, 0.016);
            program.ui().scroll_of(MAP.map) - before
        };
        assert_eq!(drag(&mut program, PointEpx::new(60.0, 400.0)), PointEpx::new(40.0, 25.0));
        let button = |program: &Program<AppState>| program.child_page_ui(MAP.part_box).expect("the page on it").layout().expect("laid out").rect(dropped_page::NAMES.got_it).center();
        let at: PointEpx = button(&program);
        assert_eq!(drag(&mut program, at), PointEpx::new(40.0, 25.0), "over the page's button");
        let (at, before): (PointEpx, PointEpx) = (button(&program), program.ui().scroll_of(MAP.map));
        assert!(program.wheel(at, 0.5, Mods::NONE));
        frame(&mut program, 0.016);
        assert_eq!(program.ui().scroll_of(MAP.map) - before, PointEpx::new(0.0, -24.0), "the wheel");
        program.app_mut().page_log.clear();
        program.ui_mut().runtime.set_scroll(MAP.map, PointEpx::ZERO);
        frame(&mut program, 0.016);
        let drawing: PointEpx = program.ui().layout().expect("laid out").rect(MAP.drawing).center();
        assert_eq!(drag(&mut program, drawing), PointEpx::ZERO, "the box took the button");
        assert!(!program.app().page_log.is_empty());
    }

    /// `Nav::remove_child_page` takes a child page out of its box and frees
    /// it: the page hears `left`, is no longer alive or drawn, and a
    /// press where it was is its parent page's. A box with no child page:
    /// nothing happens. A page set in a box that holds one takes its
    /// place, and the one before hears `left`.
    ///
    /// Needed for a part a page shows once: a splash of the first run
    /// costs nothing after its tap.
    #[test]
    fn a_child_page_taken_out_of_its_box_is_freed() {
        let mut program: Program<AppState> = stacked();
        let live_before: usize = program.live_page_count();
        let button: RectEpx = program.child_page_ui(STACKED.child_box).expect("the child page").layout().expect("laid out").rect(dropped_page::NAMES.got_it);
        let at: PointEpx = button.center();

        assert!(program.with_page::<StackedPage>(|_, host| host.nav.remove_child_page(STACKED.child_box)));
        frame(&mut program, 0.016);
        assert_eq!(program.app().page_log, ["part left"], "the child page heard `left`");
        assert_eq!(program.live_page_count(), live_before - 1, "and is freed");
        assert!(program.child_page_ui(STACKED.child_box).is_none() && program.child_page::<SheetPart>(STACKED.child_box).is_none());
        assert_eq!(stacked_lists(&program).iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["parent"], "nothing of it is drawn");
        assert!(program.touch_finger(Phase::Down, at, 1.0, 1), "the parent page takes the press now");
        assert!(program.touch_finger(Phase::Up, at, 1.05, 1));
        assert_eq!(program.app().page_log, ["part left"], "no child page heard it");

        program.with_page::<StackedPage>(|_, host| host.nav.remove_child_page(STACKED.child_box));
        assert_eq!(program.live_page_count(), live_before - 1, "an empty box: nothing to take out");

        program.with_page::<StackedPage>(|_, host| host.nav.set_child_page(STACKED.child_box, SheetPart));
        program.with_page::<StackedPage>(|_, host| host.nav.set_child_page(STACKED.child_box, SheetPart));
        assert_eq!(program.live_page_count(), live_before, "one child page in the box, not two");
        assert_eq!(program.app().page_log, ["part left", "part left"], "the one set first heard `left` when the second took its box");
    }

    /// `edit_page.gogo` with no code of the edit page's: notes its
    /// field's commits, its `covered` and its `left`. A page of the back
    /// stack, or a child page.
    struct FieldPart;
    impl Page<AppState> for FieldPart {
        const PAGE: &'static BuiltPage = &edit_page::PAGE;
        type Handler = edit_page::Handler;
        fn covered(&mut self, host: &mut Host<AppState>) {
            host.app.page_log.push("field covered");
        }
        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<edit_page::Handler>) {
            if matches!(event.kind, EventKind::Change(_)) {
                host.app.page_log.push("field change");
            }
        }
        fn left(&mut self, host: &mut Host<AppState>) {
            host.app.page_log.push("field left");
        }
    }

    /// A page that another page opens over lets go of the caret, under
    /// a dialog (an overlay page) and under a fullscreen page alike: a
    /// field whose text the user changed commits first, and the page
    /// hears that `change` before its `covered`. No caret comes back
    /// when the page on top leaves.
    ///
    /// Needed because under a dialog the keyboard stayed up and typed
    /// into the field under it, and when a fullscreen page left the
    /// keyboard rose again with no tap.
    #[test]
    fn a_page_opened_over_a_field_takes_its_caret() {
        let mut program: Program<AppState> = started(AppState::default());
        program.go(FieldPart);
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        let field_log = |program: &Program<AppState>| -> Vec<&'static str> { program.app().page_log.iter().copied().filter(|line| line.starts_with("field")).collect() };

        program.tap(EDIT.note_text, 1.0);
        assert!(program.caret_holder().is_some());
        program.paste("milk");
        program.go(ClearPage);
        assert_eq!(program.caret_holder(), None, "under a dialog no field holds the caret");
        assert_eq!(field_log(&program), ["field change", "field covered"]);
        program.back();
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        assert_eq!(program.caret_holder(), None, "the dialog left: no caret came back");

        program.tap(EDIT.note_text, 2.0);
        program.paste(" and eggs");
        program.go(StackedPage);
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        program.back();
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        assert_eq!(program.caret_holder(), None, "the fullscreen page left: no caret came back");
        assert_eq!(field_log(&program), ["field change", "field covered", "field change", "field covered"]);
    }

    /// A child page taken out of its box while its field holds text
    /// typed since the field took the caret commits that text first: it
    /// hears the field's `change`, then its `left`, as a page that leaves
    /// does.
    ///
    /// Needed because a child page is freed at once: text the user typed
    /// would be lost with no word to the page's code.
    #[test]
    fn a_child_page_taken_out_of_its_box_commits_its_field_first() {
        let mut program: Program<AppState> = stacked();
        program.with_page::<StackedPage>(|_, host| host.nav.set_child_page(STACKED.child_box, FieldPart));
        frame(&mut program, 0.016);
        program.app_mut().page_log.clear();
        let at: PointEpx = program.child_page_ui(STACKED.child_box).expect("the child page").layout().expect("laid out").rect(EDIT.note_text).center();
        assert!(program.touch_finger(Phase::Down, at, 1.0, 1));
        assert!(program.touch_finger(Phase::Up, at, 1.05, 1));
        let (_, field) = program.caret_holder().expect("the child page's field took the caret");
        assert_eq!(field, EDIT.note_text);
        program.paste("milk");
        assert_eq!(program.app().page_log, Vec::<&str>::new(), "a paste commits nothing");
        program.with_page::<StackedPage>(|_, host| host.nav.remove_child_page(STACKED.child_box));
        assert_eq!(program.app().page_log, ["field change", "field left"]);
    }

    /// `sheet_layer.gogo` as a layer: a dark sheet that takes every
    /// touch, as a dialog's, gone until `show`.
    #[derive(Default)]
    struct SheetLayer;
    impl SheetLayer {
        fn show(&mut self, host: &mut Host<AppState>) {
            host.ui.set_visible(sheet_layer::NAMES.sheet, true);
        }
    }
    impl Page<AppState> for SheetLayer {
        const PAGE: &'static BuiltPage = &sheet_layer::PAGE;
        type Handler = sheet_layer::Handler;
        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<sheet_layer::Handler>) {}
    }

    /// A layer that shows a node taking touches over a field takes the
    /// field's caret, and the field commits; a toast that takes no touch
    /// there takes nothing.
    ///
    /// Needed because a layer never opens over a page: under its dialog
    /// the keyboard stayed up and typed into a field the user could no
    /// longer reach.
    #[test]
    fn a_layers_sheet_over_a_field_takes_its_caret() {
        let mut program: Program<AppState> = started(AppState::default());
        program.add_layer(SheetLayer);
        program.go(FieldPart);
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        program.tap(EDIT.note_text, 1.0);
        program.paste("milk");
        program.app_mut().page_log.clear();

        program.with_page::<ToastPage>(|toast, host| toast.say(host, "Saved"));
        frame(&mut program, 0.016);
        assert!(program.caret_holder().is_some(), "a toast takes no touch over the field: the caret stays");
        assert_eq!(program.app().page_log, Vec::<&str>::new(), "and nothing committed");

        program.with_page::<SheetLayer>(|sheet, host| sheet.show(host));
        frame(&mut program, 0.016);
        assert_eq!(program.caret_holder(), None, "the sheet took the caret");
        assert_eq!(program.app().page_log, ["field change"], "the field committed");
    }

    /// A page that another page opens over keeps a button's focus: when
    /// the page on top leaves, keys go on from the button that opened it.
    ///
    /// Needed so a keyboard user who opened a dialog with a button is
    /// back on that button when the dialog closes.
    #[test]
    fn a_page_opened_over_a_button_leaves_it_its_focus() {
        let mut program: Program<AppState> = started(AppState::default());
        program.go(FieldPart);
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        program.tap(EDIT.add_photo, 1.0);
        assert!(program.has_focus() && program.caret_holder().is_none(), "the tap parked focus on the button, with no caret");
        program.go(ClearPage);
        program.back();
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        let focused = program.ui().input.focused().expect("a node of the page has focus");
        assert_eq!(focused, EDIT.add_photo, "the button kept its focus");
    }

    /// Child pages of two boxes with nothing drawn between them have one
    /// place in the paint order: each is drawn once, the one set first
    /// under the one set later.
    #[test]
    fn child_pages_of_one_place_are_drawn_in_the_order_they_were_set() {
        use gogo_wgpu::DrawLists;
        let mut program: Program<AppState> = stacked();
        // The second box's child page is set after the first box's.
        program.with_page::<StackedPage>(|_, host| host.nav.set_child_page(STACKED.second_box, FooterPage));
        frame(&mut program, 0.016);
        let page_of = |ui: Option<&PageUi>| -> *const turbodot::gogo::Page { &ui.expect("a child page").page };
        let (parent, first, second): (*const turbodot::gogo::Page, *const turbodot::gogo::Page, *const turbodot::gogo::Page) = (&program.ui().page, page_of(program.child_page_ui(STACKED.child_box)), page_of(program.child_page_ui(STACKED.second_box)));
        let mut order: Vec<&'static str> = Vec::new();
        program.for_each_list(&mut |_, page| {
            let of: *const turbodot::gogo::Page = page;
            if of == parent {
                order.push("parent");
            } else if of == first {
                order.push("set first");
            } else if of == second {
                order.push("set second");
            }
        });
        assert_eq!(order, ["parent", "set first", "set second", "parent"]);
    }

    /// A child page whose box is gone is not drawn and takes no touch;
    /// it is back with its box.
    ///
    /// Needed because a child page shows and hides with its box: a page
    /// hides a dialog by hiding the box it sits in.
    #[test]
    fn a_child_page_shows_and_hides_with_its_box() {
        let mut program: Program<AppState> = stacked();
        let button: RectEpx = program.child_page_ui(STACKED.child_box).expect("the child page").layout().expect("laid out").rect(dropped_page::NAMES.got_it);
        let at: PointEpx = button.center();

        program.with_page::<StackedPage>(|_, host| host.ui.set_visible(STACKED.child_box, false));
        frame(&mut program, 0.016);
        assert_eq!(stacked_lists(&program).iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["parent"], "the child page of a box that is gone is not drawn");
        assert!(program.touch_finger(Phase::Down, at, 1.0, 1));
        assert!(program.touch_finger(Phase::Up, at, 1.05, 1));
        assert!(program.app().page_log.is_empty(), "and its button takes no press: {:?}", program.app().page_log);

        program.with_page::<StackedPage>(|_, host| host.ui.set_visible(STACKED.child_box, true));
        frame(&mut program, 0.016);
        assert_eq!(stacked_lists(&program).iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["parent", "child", "parent"], "back with its box");
        assert!(program.touch_finger(Phase::Down, at, 2.0, 1));
        assert!(program.touch_finger(Phase::Up, at, 2.05, 1));
        assert_eq!(program.app().page_log, ["part pressed"]);

        // A box that keeps its room and shows nothing (`space_only`):
        // its child page is laid out there, not drawn, and takes no
        // press.
        program.with_page::<StackedPage>(|_, host| host.ui.set_visibility(STACKED.child_box, Visibility::SpaceOnly));
        frame(&mut program, 0.016);
        assert_eq!(stacked_lists(&program).iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["parent"], "the child page of a box that shows nothing is not drawn");
        assert!(program.touch_finger(Phase::Down, at, 3.0, 1));
        assert!(program.touch_finger(Phase::Up, at, 3.05, 1));
        assert_eq!(program.app().page_log, ["part pressed"], "and its button takes no press");
    }

    /// `asking_page.gogo`: hears its child page (`AnswerPart`) through
    /// the signals its `ChildPage answer` line wires, and writes into it.
    #[derive(Default)]
    struct AskingPage {
        /// How many `counted` signals it heard.
        counted: u32,
    }
    impl Page<AppState> for AskingPage {
        const PAGE: &'static BuiltPage = &asking_page::PAGE;
        type Handler = asking_page::Handler;
        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.nav.set_child_page(ASKING.answer, AnswerPart::default());
        }
        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<asking_page::Handler>) {
            match event.handler {
                asking_page::Handler::AnswerPicked(number) => {
                    host.ui.set_text(ASKING.heard, &format!("picked {number}"));
                    host.app.page_log.push("asking: picked");
                    // The child page is free again: its parent writes into
                    // it before this handler returns.
                    let did_run: bool = host.with_child_page(ASKING.answer, |part: &mut AnswerPart, host| {
                        host.app.page_log.push("answer: asked again");
                        part.ask(host, "again?");
                        // Raised while its parent page answers `picked`.
                        host.emit(answer_part::Signal::Counted);
                        // The parent page's function is running: no call
                        // reaches it a second time.
                        if !host.with_page::<AskingPage>(|_, _| panic!("the asking page is called while its handler runs")) {
                            host.app.page_log.push("answer: its parent is busy");
                        }
                    });
                    host.app.page_log.push(if did_run { "asking: back from its child" } else { "asking: no child" });
                }
                asking_page::Handler::AnswerClosed => {
                    // A call into the child page first: what this page
                    // asks of `nav` after it is still this page's.
                    host.with_child_page(ASKING.answer, |part: &mut AnswerPart, _| part.told += 1);
                    host.nav.remove_child_page(ASKING.answer);
                }
                asking_page::Handler::AnswerCounted => {
                    self.counted += 1;
                    host.with_child_page(ASKING.answer, |part: &mut AnswerPart, _| part.told += 1);
                }
            }
        }
    }

    /// `answer_part.gogo`: says what was tapped on it. It names no page
    /// it sits in.
    #[derive(Default)]
    struct AnswerPart {
        /// How many times its parent page called into it for `counted`.
        told: u32,
        /// `Some(number)`: its next `after_layout` raises `picked` with it.
        pick_after_layout: Option<i32>,
        /// True: its `loaded` raises `counted`.
        counts_when_loaded: bool,
    }
    impl AnswerPart {
        fn ask(&mut self, host: &mut Host<AppState>, question: &str) {
            host.ui.set_text(ANSWER.question, question);
        }
    }
    impl Page<AppState> for AnswerPart {
        const PAGE: &'static BuiltPage = &answer_part::PAGE;
        type Handler = answer_part::Handler;
        fn loaded(&mut self, host: &mut Host<AppState>) {
            if self.counts_when_loaded {
                host.emit(answer_part::Signal::Counted);
            }
        }
        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<answer_part::Handler>) {
            match event.handler {
                answer_part::Handler::Yes => {
                    // Its own function is running: no call reaches it.
                    if !host.with_page::<AnswerPart>(|_, _| panic!("the answer part is called while its handler runs")) {
                        host.app.page_log.push("answer: it is busy itself");
                    }
                    host.emit(answer_part::Signal::Picked(7));
                    host.app.page_log.push("answer: raised picked");
                }
                answer_part::Handler::Close => host.emit(answer_part::Signal::Closed),
                answer_part::Handler::Quiet => host.emit(answer_part::Signal::Unheard),
            }
        }
        fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
            if let Some(number) = self.pick_after_layout.take() {
                host.emit(answer_part::Signal::Picked(number));
            }
        }
        fn left(&mut self, host: &mut Host<AppState>) {
            host.app.page_log.push("answer: left");
        }
    }

    /// Program with `AskingPage` on screen, in place, its child page set.
    fn asking() -> Program<AppState> {
        let mut program: Program<AppState> = started(AppState::default());
        program.go(AskingPage::default());
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        program.app_mut().page_log.clear();
        program
    }

    /// Taps the middle of `button`, a node of the asking page's child
    /// page, at time `t`.
    fn tap_answer(program: &mut Program<AppState>, button: NodeId, t: f64) {
        let rect: RectEpx = program.child_page_ui(ASKING.answer).expect("the answer part is set").layout().expect("laid out").rect(button);
        let at: PointEpx = rect.center();
        assert!(program.touch_finger(Phase::Down, at, t, 1), "the child page takes the finger");
        assert!(program.touch_finger(Phase::Up, at, t + 0.05, 1));
    }

    /// A child page tells its parent page what the user did with a
    /// signal: the parent's `ChildPage` line wires it to a handler, and
    /// the parent hears it once the child page's handler has returned,
    /// with the signal's value, before any frame. The parent then writes
    /// into its child page at once (`Host::with_child_page`).
    ///
    /// Needed so a child page names no page it sits in: the same part
    /// sits in any page, and each wires what it wants to hear.
    #[test]
    fn a_child_page_s_signal_reaches_the_handler_its_parent_s_line_wires() {
        let mut program: Program<AppState> = asking();
        tap_answer(&mut program, ANSWER.yes, 1.0);
        assert_eq!(program.ui().text_of(ASKING.heard), Some("picked 7"), "heard with its value, with no frame in between");
        assert_eq!(program.child_page_ui(ASKING.answer).expect("the answer part").text_of(ANSWER.question), Some("again?"), "and its parent wrote into it in that same handler");
        assert_eq!(
            program.app().page_log,
            ["answer: it is busy itself", "answer: raised picked", "asking: picked", "answer: asked again", "answer: its parent is busy", "asking: back from its child"],
            "the parent hears the signal after the child page's handler returned, and its call into the child page runs at once"
        );
        assert_eq!(program.page::<AskingPage>().expect("the asking page").counted, 1, "a signal the child page raised while its parent answered another is heard too");
    }

    /// A child page's signal raised in its `loaded` reaches its parent
    /// page once the function that set the child page has returned,
    /// before any frame, and the parent's call into it finds it.
    ///
    /// Needed for a child page made later than its parent page: it
    /// tells its parent it is made, and the parent then writes into it
    /// (opens a dialog whose button made it).
    #[test]
    fn a_child_page_s_signal_raised_in_its_loaded_reaches_its_parent_page() {
        let mut program: Program<AppState> = asking();
        let counted_before: u32 = program.page::<AskingPage>().expect("the asking page").counted;
        assert!(program.with_page::<AskingPage>(|_, host| host.nav.set_child_page(ASKING.answer, AnswerPart { counts_when_loaded: true, ..AnswerPart::default() })));
        assert_eq!(program.page::<AskingPage>().expect("the asking page").counted, counted_before + 1, "heard with no frame in between");
        assert_eq!(program.child_page::<AnswerPart>(ASKING.answer).expect("the new answer part").told, 1, "and the parent's call into its new child page ran");
    }

    /// A signal the parent page's line does not wire goes nowhere, and
    /// so does one of a page that is no child page.
    ///
    /// Needed so a part raises all it has to say and each page wires
    /// only what it uses, as with a widget's signals.
    #[test]
    fn a_signal_no_line_wires_goes_nowhere() {
        let mut program: Program<AppState> = asking();
        tap_answer(&mut program, ANSWER.quiet, 1.0);
        assert!(program.app().page_log.is_empty(), "{:?}", program.app().page_log);
        assert_eq!(program.ui().text_of(ASKING.heard), Some("nothing yet"));

        // The same page opened on its own: no parent page to hear it.
        let mut program: Program<AppState> = started(AppState::default());
        program.go(AnswerPart::default());
        let_the_slides_end(&mut program);
        program.tap(ANSWER.yes, 1.0);
        assert_eq!(program.app().page_log.iter().filter(|line| line.starts_with("asking")).count(), 0, "{:?}", program.app().page_log);
        assert!(program.app().page_log.contains(&"answer: raised picked"), "its own handler ran");
    }

    /// A parent page takes its child page out at that page's own signal:
    /// the child page hears `left` and is freed.
    ///
    /// Needed for a splash or a prompt that says "done": only the parent
    /// sets and removes, and the child page asks with a signal.
    #[test]
    fn a_parent_page_takes_its_child_page_out_at_its_signal() {
        let mut program: Program<AppState> = asking();
        let live_before: usize = program.live_page_count();
        tap_answer(&mut program, ANSWER.close, 1.0);
        assert_eq!(program.app().page_log, ["answer: left"]);
        assert!(program.child_page_ui(ASKING.answer).is_none(), "the box is empty again");
        assert_eq!(program.live_page_count(), live_before - 1, "and the child page is freed");
    }

    /// What a parent page writes at a signal its child page raised in
    /// `after_layout` is laid out in that same frame.
    ///
    /// Needed so no frame shows the parent a step behind its child page:
    /// a part that reports its size, and the page around it makes room.
    #[test]
    fn a_signal_raised_after_layout_is_heard_and_laid_out_in_that_frame() {
        let mut program: Program<AppState> = asking();
        let before: RectEpx = program.ui().layout().expect("laid out").rect(ASKING.tail);
        assert!(program.with_child_page(ASKING.answer, |part: &mut AnswerPart, host| {
            part.pick_after_layout = Some(123456);
            // A write, so the child page is laid out and told this frame.
            part.ask(host, "a longer question than before");
        }));
        frame(&mut program, 0.016);
        assert_eq!(program.ui().text_of(ASKING.heard), Some("picked 123456"), "heard in the frame it was raised in");
        let in_that_frame: RectEpx = program.ui().layout().expect("laid out").rect(ASKING.tail);
        assert!(in_that_frame.x > before.x, "and the longer line is laid out in it: what stands right of it is at {} against {}", in_that_frame.x, before.x);
        frame(&mut program, 0.016);
        assert_eq!(program.ui().layout().expect("laid out").rect(ASKING.tail), in_that_frame, "the next frame has nothing left to lay out");
    }

    /// `Program::with_child_page` reaches the child page in a box of the
    /// page on screen, and says when it reached none.
    #[test]
    fn a_host_calls_into_a_child_page_by_its_box() {
        let mut program: Program<AppState> = asking();
        assert!(program.with_child_page(ASKING.answer, |part: &mut AnswerPart, host| part.ask(host, "from the host")));
        assert_eq!(program.child_page_ui(ASKING.answer).expect("the answer part").text_of(ANSWER.question), Some("from the host"));
        assert!(!program.with_child_page(ASKING.answer, |_: &mut FooterPage, _| panic!("the box holds no footer page")), "a page of another type");
        assert!(!program.with_child_page(ASKING.heard, |_: &mut AnswerPart, _| panic!("a label holds no child page")), "a node with no child page");
    }

    /// A signal, the parent's handler for it and the parent's call into
    /// its child page allocate nothing.
    ///
    /// Needed for a part and its page that talk every frame: a game's
    /// board and its side panel.
    ///
    /// The count is of the whole process, and the other tests of this
    /// file run meanwhile, which only adds to it. So the test looks for
    /// one run that counts none, for as long as three seconds: code that
    /// allocates has no such run.
    #[test]
    fn a_signal_and_a_call_into_a_child_page_allocate_nothing() {
        const ROUNDS_A_RUN: u32 = 10;
        let mut program: Program<AppState> = asking();
        let round = |program: &mut Program<AppState>| {
            assert!(program.with_child_page(ASKING.answer, |_: &mut AnswerPart, host| host.emit(answer_part::Signal::Counted)));
        };
        // The first signals grow the room they wait in.
        for _ in 0..4 {
            round(&mut program);
        }
        let mut rounds: u32 = 4;
        let mut fewest: u64 = u64::MAX;
        let started: std::time::Instant = std::time::Instant::now();
        while fewest > 0 && started.elapsed().as_secs_f32() < 3.0 {
            let before: u64 = turbodot::alloc_count::allocations();
            for _ in 0..ROUNDS_A_RUN {
                round(&mut program);
            }
            fewest = fewest.min(turbodot::alloc_count::allocations() - before);
            rounds += ROUNDS_A_RUN;
        }
        assert_eq!(fewest, 0, "ten signals, each with its handler and a call into the child page");
        assert_eq!(program.page::<AskingPage>().expect("the asking page").counted, rounds, "each signal was heard once");
        assert_eq!(program.child_page::<AnswerPart>(ASKING.answer).expect("the answer part").told, rounds, "and each call into the child page ran");
    }

    /// Program as a start makes it on a phone: the pages that come back
    /// after the device ended it are listed (`Program::restorable`).
    fn started_with_pages_that_come_back(app: AppState) -> Program<AppState> {
        let mut program: Program<AppState> = started(app);
        program.restorable::<EditPage, _>();
        program.restorable::<SettingsPage, _>();
        program
    }

    /// Program made again at a start after the device ended it: the
    /// pages `saved` holds come back before its first frame.
    ///
    /// Returns the program after that frame, and the count of pages that
    /// came back.
    fn restored(app: AppState, saved: &turbodot::SavedPages) -> (Program<AppState>, usize) {
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, app, HomePage).expect("the pages can be shown");
        program.restorable::<EditPage, _>();
        program.restorable::<SettingsPage, _>();
        let count: usize = program.restore_pages(saved);
        frame(&mut program, 0.0);
        (program, count)
    }

    /// The edit page comes back after the device ended the program: on
    /// screen at the first frame, in place with no slide, with what the
    /// user typed and the warning back had shown.
    ///
    /// Needed because a phone's OS ends a program it does not show, and
    /// the user expects the screen they left.
    #[test]
    fn a_page_comes_back_in_place_after_the_program_ended() {
        let mut program: Program<AppState> = started_with_pages_that_come_back(AppState::default());
        program.tap(HOME.add_note, 1.0);
        let_the_slides_end(&mut program);
        program.tap(EDIT.note_text, 2.0);
        program.ime_replace("milk", 4, 4);
        assert!(program.back(), "the first back warns and stays");
        let saved: turbodot::SavedPages = program.save_pages();
        assert!(saved.as_json().contains(r#""typed":"milk""#), "a person can read what comes back: {}", saved.as_json());
        drop(program);

        let (mut program, count) = restored(AppState::default(), &saved);
        assert_eq!((count, program.depth()), (1, 2), "the home page, and the edit page over it");
        assert!(program.page::<EditPage>().is_some(), "the edit page is on screen");
        assert!(!program.is_page_arriving_or_leaving(), "in place at once: nothing slides");
        assert!(!program.is_drawn::<HomePage>(), "the home page under it is covered from the first frame");
        assert!(program.app().page_log.contains(&"edit arrived"), "the page on screen arrived: {:?}", program.app().page_log);
        assert_eq!(program.ui().text_of(EDIT.note_text), Some("milk"));
        assert!(program.back(), "the warning came back too: this back drops the note");
        let_the_slides_end(&mut program);
        assert_eq!(program.depth(), 1);
    }

    /// A cached page comes back in the page the program made ahead of
    /// its first open: no second one is made.
    #[test]
    fn a_cached_page_comes_back_in_the_page_made_ahead() {
        let app = || AppState { notes: vec!["bread".to_string()], ..AppState::default() };
        let mut program: Program<AppState> = started_with_pages_that_come_back(app());
        open_settings(&mut program, 1.0);
        let saved: turbodot::SavedPages = program.save_pages();

        let (program, count) = restored(app(), &saved);
        assert_eq!(count, 1);
        assert_eq!(program.page::<SettingsPage>().map(|page| page.note_count()), Some(1));
        assert_eq!(program.cached_page_count(), 0, "the page made ahead is the one on screen");
    }

    /// A cached page that came back with no page made ahead does not
    /// play its nodes' `on:show` at a later open: the user saw it, as
    /// after a first open.
    #[test]
    fn a_cached_page_that_came_back_plays_no_entrances_at_a_later_open() {
        let mut program: Program<AppState> = started_with_pages_that_come_back(AppState::default());
        open_settings(&mut program, 1.0);
        let saved: turbodot::SavedPages = program.save_pages();
        drop(program);

        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), HomePage).expect("the pages can be shown");
        program.restorable::<EditPage, _>();
        program.restorable::<SettingsPage, _>();
        assert!(program.free_cached_page::<SettingsPage>(), "the fixture: no settings page made ahead");
        assert_eq!(program.restore_pages(&saved), 1);
        frame(&mut program, 0.0);
        assert!(program.back());
        let_the_slides_end(&mut program);
        assert_eq!(program.cached_page_count(), 1, "the page that came back is kept");

        program.tap(HOME.open_settings, 2.0);
        frame(&mut program, 0.016);
        let is_count_coming_in: bool = program.ui().runtime.is_on_show_playing(&program.ui().page, SETTINGS.note_count);
        assert!(program.is_page_arriving_or_leaving() && !is_count_coming_in, "the page slides in, the count is as it was");
    }

    /// A page that is not listed does not come back, nor do the pages
    /// over it: the user comes back to the pages under it.
    #[test]
    fn a_page_not_listed_does_not_come_back_nor_the_pages_over_it() {
        let mut program: Program<AppState> = started_with_pages_that_come_back(AppState::default());
        program.tap(HOME.open_paper, 1.0);
        let_the_slides_end(&mut program);
        program.go(EditPage::new(0));
        let_the_slides_end(&mut program);
        assert_eq!(program.depth(), 3);
        let saved: turbodot::SavedPages = program.save_pages();

        let (program, count) = restored(AppState::default(), &saved);
        assert_eq!((count, program.depth()), (0, 1), "the paper page is not listed: the edit page over it stays away too");
    }

    /// A page whose `restore` says it cannot come back stops the pages
    /// over it.
    #[test]
    fn a_page_that_cannot_come_back_stops_the_pages_over_it() {
        let mut program: Program<AppState> = started_with_pages_that_come_back(AppState::default());
        program.tap(HOME.add_note, 1.0);
        let_the_slides_end(&mut program);
        program.go(SettingsPage::new(0));
        let_the_slides_end(&mut program);
        let saved: turbodot::SavedPages = program.save_pages();

        let (program, count) = restored(AppState { notes: vec!["added meanwhile".to_string()], ..AppState::default() }, &saved);
        assert_eq!((count, program.depth()), (0, 1), "the edit page's note number is taken: it stays away, and the settings page over it too");
        let (program, count) = restored(AppState::default(), &saved);
        assert_eq!((count, program.depth()), (2, 3), "with the notes as they were, both come back");
        assert!(program.page::<SettingsPage>().is_some());
    }

    /// The saved pages go to a file and come back from it, written whole:
    /// no file beside it stays.
    #[test]
    fn saved_pages_go_to_a_file_and_come_back_from_it() {
        let mut program: Program<AppState> = started_with_pages_that_come_back(AppState::default());
        program.tap(HOME.add_note, 1.0);
        let_the_slides_end(&mut program);
        let saved: turbodot::SavedPages = program.save_pages();
        let path: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_notes_pages_{}.json", std::process::id()));
        saved.write(&path).expect("the file is written");
        let read: turbodot::SavedPages = turbodot::SavedPages::read(&path).expect("the file is read");
        assert!(!path.with_extension("tmp").exists(), "the file beside it took its place");
        std::fs::remove_file(&path).expect("the test's file goes");
        assert_eq!(read, saved);
        assert_eq!(restored(AppState::default(), &read).1, 1);
    }

    /// The page that asks the device for a photo is the page that hears
    /// the answer; the host takes the ask once, and an answer no page
    /// waits for is dropped.
    #[test]
    fn a_photo_reaches_the_page_that_asked_for_it() {
        use turbodot::{PickedImage, PlatformAsk};
        let mut program: Program<AppState> = started_with_pages_that_come_back(AppState::default());
        program.tap(HOME.add_note, 1.0);
        let_the_slides_end(&mut program);
        assert_eq!(program.take_platform_ask(), None, "nothing asked yet");
        program.tap(EDIT.add_photo, 2.0);
        assert_eq!(program.take_platform_ask(), Some(PlatformAsk::SelectImage));
        assert_eq!(program.take_platform_ask(), None, "one ask, taken once");
        assert!(program.is_waiting_for_image());

        assert!(program.image_picked(Some(PickedImage { path: "pick_1.jpg".into(), rotation_degrees: 90 })));
        assert_eq!(program.page::<EditPage>().and_then(|page| page.photo()), Some(std::path::Path::new("pick_1.jpg")));
        assert_eq!(program.ui().text_of(EDIT.photo_path), Some("pick_1.jpg"));
        assert!(!program.is_waiting_for_image());
        assert!(!program.image_picked(None), "no page waits: the answer is dropped");
    }

    /// The device ends the program while its gallery is open: the page
    /// that asked comes back and hears the answer in the same way.
    ///
    /// Needed because a phone does this when memory is short (a big
    /// painting, a camera app): the answer then comes to a fresh program.
    #[test]
    fn a_photo_reaches_the_page_that_asked_after_the_program_ended() {
        use turbodot::PickedImage;
        let mut program: Program<AppState> = started_with_pages_that_come_back(AppState::default());
        program.tap(HOME.add_note, 1.0);
        let_the_slides_end(&mut program);
        program.tap(EDIT.add_photo, 2.0);
        assert!(program.take_platform_ask().is_some());
        let saved: turbodot::SavedPages = program.save_pages();
        drop(program);

        let (mut program, count) = restored(AppState::default(), &saved);
        assert_eq!(count, 1);
        assert!(program.is_waiting_for_image(), "the page that came back waits for the photo again");
        assert!(program.image_picked(Some(PickedImage { path: "pick_2.jpg".into(), rotation_degrees: 0 })));
        assert_eq!(program.page::<EditPage>().and_then(|page| page.photo()), Some(std::path::Path::new("pick_2.jpg")));
    }

    /// The page that asked left before the answer came: the answer is
    /// dropped, and never reaches a page opened later in its place.
    #[test]
    fn a_photo_for_a_page_that_left_reaches_no_other_page() {
        use turbodot::PickedImage;
        let mut program: Program<AppState> = started_with_pages_that_come_back(AppState::default());
        program.tap(HOME.add_note, 1.0);
        let_the_slides_end(&mut program);
        program.tap(EDIT.add_photo, 2.0);
        program.tap(EDIT.save_note, 3.0);
        let_the_slides_end(&mut program);
        program.tap(HOME.add_note, 4.0);
        let_the_slides_end(&mut program);
        assert!(program.page::<EditPage>().is_some(), "a new edit page");
        assert!(!program.image_picked(Some(PickedImage { path: "pick_3.jpg".into(), rotation_degrees: 0 })), "the page that asked is gone");
        assert_eq!(program.page::<EditPage>().and_then(|page| page.photo()), None, "the new page asked for nothing");
    }

    /// `edit_page.gogo` as a page whose "add photo" saves a picture and asks
    /// for a photo, and keeps the answers it hears.
    #[derive(Default)]
    struct SavingPage {
        saved: Option<Result<turbodot::SavedImage, turbodot::SaveFailure>>,
        photo: Option<Option<turbodot::PickedImage>>,
    }

    impl Page<AppState> for SavingPage {
        const PAGE: &'static BuiltPage = &edit_page::PAGE;
        type Handler = edit_page::Handler;
        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<edit_page::Handler>) {
            if matches!(event.handler, edit_page::Handler::AddPhoto) {
                host.platform.save_image("note.png", vec![1, 2, 3], turbodot::SavePlace::Gallery { album: "Notes".to_string() });
                host.platform.select_image();
            }
        }
        fn image_saved(&mut self, _host: &mut Host<AppState>, saved: Result<turbodot::SavedImage, turbodot::SaveFailure>) {
            self.saved = Some(saved);
        }
        fn image_picked(&mut self, _host: &mut Host<AppState>, image: Option<turbodot::PickedImage>) {
            self.photo = Some(image);
        }
    }

    impl turbodot::Restorable<AppState> for SavingPage {
        type Saved = ();
        fn save(&self, _host: &turbodot::SaveHost<AppState>) {}
        fn restore(_saved: (), _app: &mut AppState) -> Option<SavingPage> {
            Some(SavingPage::default())
        }
    }

    /// The page that saves a picture hears how it went, apart from a photo
    /// it asked for meanwhile: each answer reaches it once, and the host
    /// takes the save with its file's name, bytes and place.
    #[test]
    fn a_save_s_answer_reaches_the_page_that_asked_apart_from_a_photo() {
        use turbodot::{PlatformAsk, SaveFailure, SavePlace, SavedImage};
        let mut program: Program<AppState> = started(AppState::default());
        program.go(SavingPage::default());
        let_the_slides_end(&mut program);
        assert!(!program.is_waiting_for_answer());
        program.tap(EDIT.add_photo, 2.0);
        assert_eq!(program.take_platform_ask(), Some(PlatformAsk::SaveImage { file_name: "note.png".to_string(), bytes: vec![1, 2, 3], place: SavePlace::Gallery { album: "Notes".to_string() } }));
        assert_eq!(program.take_platform_ask(), Some(PlatformAsk::SelectImage));
        assert_eq!(program.take_platform_ask(), None);
        assert!(program.is_waiting_for_answer() && program.is_waiting_for_image());

        assert!(program.image_picked(None), "the photo's answer");
        assert!(program.is_waiting_for_answer(), "the save's answer has not come");
        assert!(program.image_saved(Ok(SavedImage { path: "content://media/1".to_string() })));
        assert!(!program.is_waiting_for_answer());
        let page: &SavingPage = program.page::<SavingPage>().expect("on screen");
        assert_eq!(page.saved, Some(Ok(SavedImage { path: "content://media/1".to_string() })));
        assert_eq!(page.photo, Some(None));
        assert!(!program.image_saved(Err(SaveFailure::Canceled)), "no page waits: the answer is dropped");
    }

    /// The device ends the program while its picker of a place is open:
    /// the page that saved comes back and hears how the save went.
    ///
    /// Needed because the answer then comes to a fresh program, and the
    /// user's file was written (or not) all the same.
    #[test]
    fn a_save_s_answer_reaches_the_page_that_asked_after_the_program_ended() {
        use turbodot::SaveFailure;
        let mut program: Program<AppState> = started_with_pages_that_come_back(AppState::default());
        program.restorable::<SavingPage, _>();
        program.go(SavingPage::default());
        let_the_slides_end(&mut program);
        program.tap(EDIT.add_photo, 2.0);
        while program.take_platform_ask().is_some() {}
        assert!(program.image_picked(None), "the photo came before the end");
        let saved: turbodot::SavedPages = program.save_pages();
        drop(program);

        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), HomePage).expect("the pages can be shown");
        program.restorable::<SavingPage, _>();
        assert_eq!(program.restore_pages(&saved), 1);
        frame(&mut program, 0.0);
        assert!(program.is_waiting_for_answer() && !program.is_waiting_for_image(), "the page waits for the save's answer again, and for no photo");
        assert!(program.image_saved(Err(SaveFailure::Failed { error: "disk full".to_string() })));
        assert_eq!(program.page::<SavingPage>().and_then(|page| page.saved.clone()), Some(Err(SaveFailure::Failed { error: "disk full".to_string() })));
    }

    /// `edit_page.gogo` as a page that reads the screen: each frame
    /// with its nodes held for writing, and at a save.
    #[derive(Default)]
    struct ScreenReadingPage {
        /// The screen's width in device pixels, as the last frame read it.
        width_seen_px: u32,
        /// The width the page kept at a save, once it came back.
        width_kept_px: Option<u32>,
    }

    impl Page<AppState> for ScreenReadingPage {
        const PAGE: &'static BuiltPage = &edit_page::PAGE;
        type Handler = edit_page::Handler;
        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
        fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
            let PageUi { page, runtime, .. } = &mut *host.ui;
            // `host.device` is a field apart from `host.ui`: read with
            // the page's nodes held.
            self.width_seen_px = host.device.screen().size_px.w;
            runtime.set_visible(page, EDIT.add_photo, self.width_seen_px > 0);
        }
    }

    impl turbodot::Restorable<AppState> for ScreenReadingPage {
        type Saved = u32;
        fn save(&self, host: &turbodot::SaveHost<AppState>) -> u32 {
            host.device.screen().size_px.w
        }
        fn restore(saved: u32, _app: &mut AppState) -> Option<ScreenReadingPage> {
            Some(ScreenReadingPage { width_seen_px: 0, width_kept_px: Some(saved) })
        }
    }

    /// A page reads the screen through `host.device` while it holds its
    /// nodes for writing, and its `save` reads the same screen.
    ///
    /// Needed because a page that keeps a size in device pixels (a crop
    /// rectangle) scales it by the screen when the program is sent away.
    #[test]
    fn a_page_reads_the_screen_with_its_nodes_held_and_at_a_save() {
        let mut program: Program<AppState> = started_with_pages_that_come_back(AppState::default());
        program.restorable::<ScreenReadingPage, _>();
        program.go(ScreenReadingPage::default());
        let_the_slides_end(&mut program);
        let width_px: u32 = program.screen().size_px.w;
        assert!(width_px > 0);
        assert_eq!(program.page::<ScreenReadingPage>().expect("on screen").width_seen_px, width_px);
        let saved: turbodot::SavedPages = program.save_pages();
        drop(program);

        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), HomePage).expect("the pages can be shown");
        program.restorable::<ScreenReadingPage, _>();
        assert_eq!(program.restore_pages(&saved), 1);
        assert_eq!(program.page::<ScreenReadingPage>().and_then(|page| page.width_kept_px), Some(width_px), "`save` read the screen");
    }

    /// A saved file written before saves had answers (its waiting page
    /// also names what it asked) still brings back the page that waits
    /// for a photo.
    #[test]
    fn a_file_from_before_saves_had_answers_brings_back_the_waiting_page() {
        let mut program: Program<AppState> = started_with_pages_that_come_back(AppState::default());
        program.tap(HOME.add_note, 1.0);
        let_the_slides_end(&mut program);
        program.tap(EDIT.add_photo, 2.0);
        let json: String = program.save_pages().as_json().replace(r#""waiting":{"place":1}"#, r#""waiting":{"place":1,"ask":"select_image"}"#);
        assert!(json.contains(r#""ask":"select_image""#), "the file as an older build wrote it: {json}");
        let (program, count) = restored(AppState::default(), &turbodot::SavedPages::from_json(json));
        assert_eq!(count, 1);
        assert!(program.is_waiting_for_image());
    }

    /// `edit_page.gogo` as a page that asks for a photo as it loads, and
    /// hears the answer.
    struct AskingAtLoad;

    impl Page<AppState> for AskingAtLoad {
        const PAGE: &'static BuiltPage = &edit_page::PAGE;
        type Handler = edit_page::Handler;
        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.platform.select_image();
        }
        fn image_picked(&mut self, _host: &mut Host<AppState>, _image: Option<turbodot::PickedImage>) {}
        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
    }

    /// Debug build: a page that asks for a photo and would not come back
    /// after the device ended the program stops it, in a program that
    /// lists pages that come back: that answer would be lost.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "list it among the pages that come back")]
    fn a_page_that_asks_and_would_not_come_back_stops_a_debug_build() {
        let mut program: Program<AppState> = started_with_pages_that_come_back(AppState::default());
        program.go(AskingAtLoad);
    }

    /// Debug build: a page that asks for a photo and has no
    /// `image_picked` stops it when the answer comes.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "has no `Page::image_picked`")]
    fn a_page_that_asks_and_hears_no_answer_stops_a_debug_build() {
        struct AskingWithNoEar;
        impl Page<AppState> for AskingWithNoEar {
            const PAGE: &'static BuiltPage = &edit_page::PAGE;
            type Handler = edit_page::Handler;
            fn loaded(&mut self, host: &mut Host<AppState>) {
                host.platform.select_image();
            }
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<edit_page::Handler>) {}
        }
        let mut program: Program<AppState> = started(AppState::default());
        program.go(AskingWithNoEar);
        program.image_picked(None);
    }

    /// State that writes down each call it gets (`turbodot::App`), for
    /// the tests of those calls.
    #[derive(Default)]
    struct Heard {
        /// Each call state and its pages got, in order.
        log: Vec<&'static str>,
        /// Frames state still asks for.
        frames_asked: u32,
        /// True when state's last frame was one it asked for.
        is_frame_asked: bool,
        /// True while `HearingPage` needs frames.
        does_page_need_frames: bool,
        /// Pieces of idle work state has left.
        idle_pieces_left: u32,
        /// Clock and time of last input, as state read them in its last
        /// frame.
        clock_read: (f64, f64),
        /// Screen and safe edges, as state read them in its last frame.
        screen_read: Option<(Screen, EdgesEpx)>,
        /// Screen, safe edges, clock and time of last input, as
        /// `HearingPage` read them in its last frame.
        page_read: Option<(Screen, EdgesEpx, f64, f64)>,
        /// True when state's call into `HearingPage` ran.
        did_reach_page: bool,
        /// True for one frame of `HearingPage`: page starts work of
        /// state's in it.
        does_page_start_work: bool,
        /// True while work a page started for state runs.
        is_work_running: bool,
    }

    impl turbodot::App for Heard {
        fn gpu_ready(host: &mut turbodot::AppHost<'_, Heard>, gpu: &turbodot::Gpu) {
            // A device handle, as state would keep one.
            let _device: turbodot::wgpu::Device = gpu.device.clone();
            host.app.log.push("state gpu_ready");
        }
        fn frame(host: &mut turbodot::AppHost<'_, Heard>, _dt_sec: f32) {
            host.app.log.push("state frame");
            host.app.clock_read = (host.device.now_secs(), host.device.last_input_secs());
            host.app.screen_read = Some((*host.device.screen(), host.device.safe()));
            host.app.is_frame_asked = host.app.frames_asked > 0;
            host.app.frames_asked = host.app.frames_asked.saturating_sub(1);
        }
        fn needs_frames(host: &turbodot::AppHost<'_, Heard>) -> bool {
            host.app.is_frame_asked || host.app.is_work_running
        }
        fn screen_changed(host: &mut turbodot::AppHost<'_, Heard>) {
            host.app.log.push("state screen_changed");
        }
        fn paused(host: &mut turbodot::AppHost<'_, Heard>) {
            host.app.log.push("state paused");
        }
        fn resumed(host: &mut turbodot::AppHost<'_, Heard>) {
            host.app.log.push("state resumed");
        }
        fn quitting(host: &mut turbodot::AppHost<'_, Heard>) {
            host.app.log.push("state quitting");
        }
        fn focus_lost(host: &mut turbodot::AppHost<'_, Heard>) {
            host.app.log.push("state focus_lost");
        }
        fn memory_low(host: &mut turbodot::AppHost<'_, Heard>) {
            host.app.log.push("state memory_low");
        }
        /// Writes into the page on screen, then opens a page over it.
        fn image_shared_in(host: &mut turbodot::AppHost<'_, Heard>, _image: turbodot::SharedImage) {
            host.app.log.push("state image_shared_in");
            host.app.did_reach_page = host.with_page::<HearingPage>(|page, page_host| {
                page.calls_from_state += 1;
                page_host.app.log.push("page called by state");
            });
            host.nav.go(HearingCachedPage);
        }
        fn idle_work(host: &mut turbodot::AppHost<'_, Heard>) -> bool {
            if host.app.idle_pieces_left == 0 {
                return false;
            }
            host.app.idle_pieces_left -= 1;
            host.app.log.push("state idle_work");
            true
        }
    }

    /// `edit_page.gogo` as a page that writes down each call about the
    /// whole program it hears.
    #[derive(Default)]
    struct HearingPage {
        calls_from_state: u32,
    }

    impl Page<Heard> for HearingPage {
        const PAGE: &'static BuiltPage = &edit_page::PAGE;
        type Handler = edit_page::Handler;
        fn handle(&mut self, _host: &mut Host<Heard>, _event: PageEvent<edit_page::Handler>) {}
        fn frame(&mut self, host: &mut Host<Heard>, _dt_sec: f32) {
            host.app.log.push("page frame");
            host.app.page_read = Some((*host.device.screen(), host.device.safe(), host.device.now_secs(), host.device.last_input_secs()));
            if host.app.does_page_start_work {
                host.app.does_page_start_work = false;
                host.app.is_work_running = true;
            }
        }
        fn needs_frames(&self, app: &Heard) -> bool {
            app.does_page_need_frames
        }
        fn screen_changed(&mut self, host: &mut Host<Heard>) {
            host.app.log.push("page screen_changed");
        }
        fn paused(&mut self, host: &mut Host<Heard>) {
            host.app.log.push("page paused");
        }
        fn resumed(&mut self, host: &mut Host<Heard>) {
            host.app.log.push("page resumed");
        }
        fn quitting(&mut self, host: &mut Host<Heard>) {
            host.app.log.push("page quitting");
        }
        fn focus_lost(&mut self, host: &mut Host<Heard>) {
            host.app.log.push("page focus_lost");
        }
        fn memory_low(&mut self, host: &mut Host<Heard>) {
            host.app.log.push("page memory_low");
        }
    }

    /// `settings_page.gogo` as a cached page that writes down each call
    /// about the whole program it hears.
    struct HearingCachedPage;

    impl CachedPage<Heard> for HearingCachedPage {
        const PAGE: &'static BuiltPage = &settings_page::PAGE;
        type Handler = settings_page::Handler;
        fn handle(&mut self, _host: &mut Host<Heard>, _event: PageEvent<settings_page::Handler>) {}
        fn reopened(&mut self, _fresh: HearingCachedPage) {}
        fn screen_changed(&mut self, host: &mut Host<Heard>) {
            host.app.log.push("cached page screen_changed");
        }
        fn paused(&mut self, host: &mut Host<Heard>) {
            host.app.log.push("cached page paused");
        }
        fn resumed(&mut self, host: &mut Host<Heard>) {
            host.app.log.push("cached page resumed");
        }
        fn quitting(&mut self, host: &mut Host<Heard>) {
            host.app.log.push("cached page quitting");
        }
        fn focus_lost(&mut self, host: &mut Host<Heard>) {
            host.app.log.push("cached page focus_lost");
        }
        fn memory_low(&mut self, host: &mut Host<Heard>) {
            host.app.log.push("cached page memory_low");
        }
    }

    /// Program of `Heard` on a `HearingPage`, after its first frame.
    fn hearing_program() -> Program<Heard> {
        let mut program: Program<Heard> = Program::new(&crate::ui::BUILT, Heard::default(), HearingPage::default()).expect("the pages can be shown");
        program.frame(SIZE_EPX, 0.0);
        program
    }

    /// Frames until no page of a `Heard` program is on its way.
    fn let_the_hearing_slides_end(program: &mut Program<Heard>) {
        for _ in 0..60 {
            program.frame(SIZE_EPX, 0.016);
            if !program.is_page_arriving_or_leaving() {
                return;
            }
        }
        panic!("a page is still on its way after a second");
    }

    /// What happens to the whole program goes to its state first, then
    /// to every live page, also a cached one that is not drawn. When the
    /// user left (a pause, a quit, a window that lost the keyboard) it
    /// goes the other way, pages first: the state saves there, and
    /// finds what each page ended or handed it in that same call (here,
    /// the pages' lines in its log). Low memory frees the cached pages
    /// once they heard of it.
    #[test]
    fn what_happens_to_the_program_reaches_its_state_then_every_live_page_and_the_pages_first_when_the_user_left() {
        let mut program: Program<Heard> = hearing_program();
        program.go(HearingCachedPage);
        let_the_hearing_slides_end(&mut program);
        assert!(program.back());
        let_the_hearing_slides_end(&mut program);
        assert_eq!(program.cached_page_count(), 1, "the second page waits for its next open");

        let heard = |program: &mut Program<Heard>, tell: fn(&mut Program<Heard>)| -> Vec<&'static str> {
            program.app_mut().log.clear();
            tell(program);
            program.app().log.clone()
        };
        assert_eq!(heard(&mut program, Program::screen_changed), ["state screen_changed", "page screen_changed", "cached page screen_changed"]);
        assert_eq!(heard(&mut program, Program::paused), ["page paused", "cached page paused", "state paused"], "the state saves last");
        assert_eq!(heard(&mut program, Program::resumed), ["state resumed", "page resumed", "cached page resumed"]);
        assert_eq!(heard(&mut program, Program::focus_lost), ["page focus_lost", "cached page focus_lost", "state focus_lost"], "the state saves last");
        assert_eq!(heard(&mut program, Program::quitting), ["page quitting", "cached page quitting", "state quitting"], "the state saves last");
        assert_eq!(heard(&mut program, Program::memory_low), ["state memory_low", "page memory_low", "cached page memory_low"]);
        assert_eq!(program.cached_page_count(), 0, "low memory freed the cached page, after it heard");
        assert_eq!(heard(&mut program, Program::paused), ["page paused", "state paused"], "a freed page hears nothing");
    }

    /// State's frame runs before every page's, and a program whose
    /// state asks for more frames says so, as it does for a page.
    #[test]
    fn the_programs_state_has_its_frame_before_the_pages_and_asks_for_more() {
        let mut program: Program<Heard> = hearing_program();
        let_the_hearing_slides_end(&mut program);
        program.app_mut().log.clear();
        assert!(!program.frame(SIZE_EPX, 0.016), "nothing moves and nobody asks");
        assert_eq!(program.app().log, ["state frame", "page frame"]);

        program.app_mut().frames_asked = 2;
        assert!(program.frame(SIZE_EPX, 0.016), "state asked");
        assert!(program.frame(SIZE_EPX, 0.016));
        assert!(!program.frame(SIZE_EPX, 0.016), "state asks no longer");
    }

    /// State calls into a live page and opens a page, from a call of
    /// its own: both are done when that call returns.
    #[test]
    fn the_programs_state_calls_into_a_page_and_opens_one() {
        let mut program: Program<Heard> = hearing_program();
        program.app_mut().log.clear();
        program.image_shared_in(turbodot::SharedImage::Unreadable);
        assert_eq!(program.app().log, ["state image_shared_in", "page called by state"]);
        assert!(program.app().did_reach_page);
        assert_eq!(program.depth(), 2, "the page state opened is on the back stack");
        assert!(program.page::<HearingCachedPage>().is_some(), "and is the page on screen");
        let mut calls_from_state: u32 = 0;
        assert!(program.with_page::<HearingPage>(|page, _| calls_from_state = page.calls_from_state));
        assert_eq!(calls_from_state, 1, "the page got state's call once");
    }

    /// Program's clock steps with each frame, state reads it and the
    /// time of the last input in its frame, and a host that sets the
    /// clock keeps it.
    #[test]
    fn the_programs_clock_steps_with_frames_and_marks_the_last_input() {
        let mut program: Program<Heard> = hearing_program();
        assert_eq!((program.now_secs(), program.last_input_secs()), (0.0, 0.0));
        program.frame(SIZE_EPX, 0.5);
        program.frame(SIZE_EPX, 0.5);
        assert_eq!(program.now_secs(), 1.0);
        assert_eq!(program.app().clock_read, (1.0, 0.0), "no input yet");

        program.touch(Phase::Down, PointEpx::new(10.0, 10.0), 7.0);
        program.touch(Phase::Up, PointEpx::new(10.0, 10.0), 7.1);
        assert_eq!(program.last_input_secs(), 1.0, "the program's clock, not the sample's time");
        program.frame(SIZE_EPX, 0.5);
        assert_eq!(program.app().clock_read, (1.5, 1.0));

        // A host with a clock of its own: frames leave it alone.
        program.set_now_secs(10.0);
        program.frame(SIZE_EPX, 0.5);
        assert_eq!(program.now_secs(), 10.0);
        assert_eq!(program.app().clock_read, (10.0, 1.0));
        program.back();
        assert_eq!(program.last_input_secs(), 10.0, "back is input too");
        program.set_now_secs(12.0);
        program.note_input();
        assert_eq!(program.last_input_secs(), 12.0, "and so is a key the host kept for itself");
    }

    /// The user's rest counts from the last input, and is 0 while a
    /// finger is down or a mouse button is held, also when the finger
    /// sends no sample for a long time.
    #[test]
    fn the_users_rest_is_zero_while_a_finger_or_a_mouse_button_is_down() {
        let mut program: Program<Heard> = hearing_program();
        program.frame(SIZE_EPX, 0.5);
        assert_eq!(program.rest_secs(), 0.5, "no input yet: from the program's start");

        let at: PointEpx = PointEpx::new(10.0, 10.0);
        program.touch_finger(Phase::Down, at, 7.0, 3);
        program.frame(SIZE_EPX, 2.0);
        program.frame(SIZE_EPX, 2.0);
        assert_eq!(program.rest_secs(), 0.0, "a finger held still for 4 s is no rest");
        // A second finger comes and goes: the first is still down.
        program.touch_finger(Phase::Down, at, 7.1, 4);
        program.touch_finger(Phase::Cancel, at, 7.2, 4);
        assert_eq!(program.rest_secs(), 0.0);
        program.touch_finger(Phase::Up, at, 7.3, 3);
        assert_eq!(program.rest_secs(), 0.0, "the lift is the last input");
        program.frame(SIZE_EPX, 0.25);
        assert_eq!(program.rest_secs(), 0.25);

        program.mouse_button(Buttons::PRIMARY, true, at, 8.0, Mods::NONE);
        program.frame(SIZE_EPX, 1.0);
        assert_eq!(program.rest_secs(), 0.0, "a held mouse button is no rest");
        program.mouse_button(Buttons::PRIMARY, false, at, 8.5, Mods::NONE);
        program.frame(SIZE_EPX, 0.5);
        assert_eq!(program.rest_secs(), 0.5);
    }

    /// With no screen of host's, state and a page read one made of the
    /// frame's size, in the frame that first has that size; a page
    /// reads the clock state reads.
    #[test]
    fn a_program_with_no_window_reads_a_screen_made_of_its_frames_size() {
        let mut program: Program<Heard> = hearing_program();
        let no_edges: EdgesEpx = EdgesEpx::default();
        let standing: Screen = Screen::of_view(SIZE_EPX, PxPerEpx(1.0), no_edges);
        assert_eq!(standing.orientation, DeviceOrientation::Portrait);
        assert_eq!(standing.size_px, WholeSizePx { w: 480, h: 640 });
        assert_eq!(program.app().screen_read, Some((standing, no_edges)), "state read it in the program's first frame");
        assert_eq!(program.app().page_read, Some((standing, no_edges, 0.0, 0.0)));
        assert_eq!((*program.screen(), program.safe()), (standing, no_edges));

        // A wider frame at two device pixels per epx: the same frame's
        // state and page read it.
        program.set_px_per_epx(PxPerEpx(2.0));
        program.touch(Phase::Down, PointEpx::new(10.0, 10.0), 0.0);
        program.touch(Phase::Up, PointEpx::new(10.0, 10.0), 0.1);
        program.frame(SizeEpx::new(800.0, 300.0), 0.5);
        let lying: Screen = Screen::of_view(SizeEpx { w: Epx(800.0), h: Epx(300.0) }, PxPerEpx(2.0), no_edges);
        assert_eq!(lying.orientation, DeviceOrientation::LandscapeLeft);
        assert_eq!((lying.size_px, lying.px_per_epx, lying.density), (WholeSizePx { w: 1600, h: 600 }, PxPerEpx(2.0), PxPerDp(2.0)));
        assert_eq!(program.app().screen_read, Some((lying, no_edges)));
        assert_eq!(program.app().page_read, Some((lying, no_edges, 0.5, 0.0)), "the page reads the clock, and the time of the tap before the frame");

        // Insets of host's, with no measured screen: the made screen has them.
        let safe: EdgesEpx = EdgesEpx::new(0.0, 24.0, 0.0, 0.0);
        program.set_screen_and_insets(safe, turbodot::gogo::Orientation::Landscape, turbodot::gogo::ScreenClass::LandscapeSmall);
        program.frame(SizeEpx::new(800.0, 300.0), 0.5);
        assert_eq!(program.app().screen_read, Some((Screen { safe_epx: safe, ..lying }, safe)));
    }

    /// A measured screen of host's is what state and pages read, and a
    /// frame's size no longer makes one.
    #[test]
    fn a_measured_screen_is_what_the_state_and_a_page_read() {
        let mut program: Program<Heard> = hearing_program();
        // A phone held with its top on the right: 1080 x 2400 px turned,
        // 3 px per dp, the view grown to 2.7 px per epx, a cutout on the
        // right, the keyboard up.
        let cutout = EdgesEpx { left: Epx(0.0), top: Epx(0.0), right: Epx(30.0), bottom: Epx(0.0) };
        let measured = Screen { size_px: WholeSizePx { w: 2400, h: 1080 }, density: PxPerDp(3.0), px_per_epx: PxPerEpx(2.7), view_epx: SizeEpx { w: Epx(2400.0 / 2.7), h: Epx(400.0) }, at_least_scale: 3.0 / 2.7, orientation: DeviceOrientation::LandscapeRight, safe_epx: cutout };
        let safe = EdgesEpx { bottom: Epx(180.0), ..cutout };
        program.set_screen(&measured, safe);
        assert_eq!(program.px_per_epx(), PxPerEpx(2.7), "pages are drawn at the screen's px per epx");
        program.app_mut().log.clear();
        program.screen_changed();
        assert_eq!(program.app().log, ["state screen_changed", "page screen_changed"]);
        program.frame(SizeEpx { w: measured.view_epx.w, h: measured.view_epx.h }, 0.016);
        assert_eq!(program.app().screen_read, Some((measured, safe)));
        assert_eq!(program.app().page_read.map(|read| (read.0, read.1)), Some((measured, safe)));

        // A frame of another size, an epx set by hand: the measured
        // screen stays until the host sets the next.
        program.set_px_per_epx(PxPerEpx(1.0));
        program.frame(SIZE_EPX, 0.016);
        assert_eq!(program.app().screen_read, Some((measured, safe)));
        assert_eq!((*program.screen(), program.safe()), (measured, safe));
    }

    /// Work a page starts for state in its frame keeps frames coming
    /// from that same frame: state is asked again at frame's end
    /// (`App::needs_frames`).
    ///
    /// Needed because state's `frame` runs before pages': its answer
    /// cannot hold what a page starts after it.
    #[test]
    fn work_a_page_starts_for_the_state_keeps_frames_coming_that_same_frame() {
        let mut program: Program<Heard> = hearing_program();
        // Page's way in ends.
        for _ in 0..4 {
            program.frame(SIZE_EPX, 0.5);
        }
        assert!(!program.frame(SIZE_EPX, 0.016), "nothing moves and nobody asks");
        program.app_mut().does_page_start_work = true;
        assert!(program.frame(SIZE_EPX, 0.016), "page started state's work after state's frame");
        assert!(program.frame(SIZE_EPX, 0.016), "the work still runs");
        program.app_mut().is_work_running = false;
        assert!(!program.frame(SIZE_EPX, 0.016));
    }

    /// A page that needs frames keeps them coming, and only while it
    /// says so: it is asked at each frame's end (`Page::needs_frames`).
    #[test]
    fn a_page_that_needs_frames_keeps_them_coming() {
        let mut program: Program<Heard> = hearing_program();
        // Page's way in ends.
        for _ in 0..4 {
            program.frame(SIZE_EPX, 0.5);
        }
        assert!(!program.frame(SIZE_EPX, 0.016), "nothing moves and nobody asks");
        program.app_mut().does_page_need_frames = true;
        assert!(program.frame(SIZE_EPX, 0.016), "page needs frames");
        assert!(program.frame(SIZE_EPX, 0.016), "and still does");
        program.app_mut().does_page_need_frames = false;
        assert!(!program.frame(SIZE_EPX, 0.016));
    }

    /// Idle work is done one piece a call until state says none is left.
    #[test]
    fn the_programs_state_does_its_idle_work_a_piece_at_a_time() {
        let mut program: Program<Heard> = hearing_program();
        assert!(!program.idle_work(), "none to do");
        program.app_mut().idle_pieces_left = 2;
        program.app_mut().log.clear();
        assert!(program.idle_work());
        assert!(program.idle_work());
        assert!(!program.idle_work(), "both pieces are done");
        assert_eq!(program.app().log, ["state idle_work", "state idle_work"]);
    }

    /// State hears that the GPU is there, with the device.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn the_programs_state_hears_that_the_gpu_is_there() {
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut program: Program<Heard> = hearing_program();
        program.app_mut().log.clear();
        program.gpu_ready(&gpu);
        assert_eq!(program.app().log, ["state gpu_ready"]);
    }

    /// The notes program's own state: a device short of memory stops
    /// the caching of pages, and the cached page is freed.
    #[test]
    fn low_memory_stops_the_notes_program_caching_pages() {
        let mut program: Program<AppState> = started(AppState::default());
        open_settings(&mut program, 1.0);
        assert!(program.back());
        let_the_slides_end(&mut program);
        assert_eq!(program.cached_page_count(), 1);
        program.memory_low();
        assert!(program.app().is_memory_short);
        assert_eq!(program.cached_page_count(), 0);
    }
}
