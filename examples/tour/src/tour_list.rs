//! Opens the tour (`lib.rs`) in a window on a PC, on a list with a button
//! per page, and stays until the window is closed. Run it with
//! `cargo run -p turbodot-example-tour`. Esc is back.
//!
//! Needed so a reader of the docs can see each recipe's page at work, not
//! only its code: no page of the tour opens the others. The docs and the
//! tests use none of this file.

use turbodot::prelude::*;
use turbodot::Program;

use turbodot_example_tour::AppState;
use turbodot_example_tour::card::CardPage;
use turbodot_example_tour::collage::CollagePage;
use turbodot_example_tour::counter::CounterPage;
use turbodot_example_tour::downloads::DownloadsPage;
use turbodot_example_tour::transitions::TransitionsPage;
use turbodot_example_tour::zoom::ZoomPage;
use turbodot_example_tour::drawer::DrawerPage;
use turbodot_example_tour::edit::EditPage;
use turbodot_example_tour::find::FindPage;
use turbodot_example_tour::fit::FitPage;
use turbodot_example_tour::gallery::GalleryPage;
use turbodot_example_tour::help::HelpPage;
use turbodot_example_tour::home::HomePage;
use turbodot_example_tour::screen_size::ScreenPage;
use turbodot_example_tour::settings::SettingsPage;
use turbodot_example_tour::shop::ShopPage;
use turbodot_example_tour::tabs::TabsPage;
use turbodot_example_tour::panes::PanesPage;
use turbodot_example_tour::benches::BenchesPage;
use turbodot_example_tour::desk::DeskPage;
use turbodot_example_tour::tree::TreePage;
use turbodot_example_tour::tree_counts::TreeCountsPage;
use turbodot_example_tour::text::TextPage;
use turbodot_example_tour::ui::tour_list_page::{Handler, PAGE};
use turbodot_example_tour::world::WorldPage;

/// List of the tour's pages, a button each (`ui/tour_list_page.gogo`).
struct TourListPage;

impl Page<AppState> for TourListPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::Home => host.nav.go(HomePage),
            Handler::Edit => host.nav.go(EditPage::new(host.app.notes.len())),
            Handler::Settings => host.nav.go(SettingsPage),
            Handler::Help => host.nav.go(HelpPage),
            Handler::Collage => host.nav.go(CollagePage::default()),
            Handler::Fit => host.nav.go(FitPage::default()),
            Handler::Screen => host.nav.go(ScreenPage::default()),
            Handler::Card => host.nav.go(CardPage::default()),
            Handler::Gallery => host.nav.go(GalleryPage::default()),
            Handler::Shop => host.nav.go(ShopPage::default()),
            Handler::World => host.nav.go(WorldPage::default()),
            Handler::Drawer => host.nav.go(DrawerPage::default()),
            Handler::Counter => host.nav.go(CounterPage::default()),
            Handler::Text => host.nav.go(TextPage::default()),
            Handler::Find => host.nav.go(FindPage::default()),
            Handler::Tabs => host.nav.go(TabsPage::new(&["Shopping", "Ideas", "Trip"])),
            Handler::Tree => host.nav.go(TreePage::default()),
            Handler::Panes => host.nav.go(PanesPage),
            Handler::Desk => host.nav.go(DeskPage::default()),
            Handler::Benches => host.nav.go(BenchesPage::default()),
            Handler::TreeCounts => host.nav.go(TreeCountsPage::default()),
            Handler::Downloads => host.nav.go(DownloadsPage::default()),
            Handler::Zoom => host.nav.go(ZoomPage::default()),
            Handler::Transitions => host.nav.go(TransitionsPage),
        }
    }

    /// Esc on the list: list stays.
    ///
    /// Needed because the home page under the list has no button that
    /// opens it again: the user would lose the list until the next start.
    fn back(&mut self, _host: &mut Host<'_, AppState>) -> Back {
        Back::Stay
    }
}

/// Tour's program with the list over its home page.
///
/// Returns why the pages could not show.
fn program_on_the_list() -> Result<Program<AppState>, String> {
    let mut program: Program<AppState> = turbodot_example_tour::program(None)?;
    program.go(TourListPage);
    Ok(program)
}

/// Returns why the pages or the window could not show.
fn main() -> Result<(), String> {
    turbodot::start(turbodot_example_tour::window_options(), program_on_the_list()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: turbodot_example_tour::ui::tour_list_page::Names = turbodot_example_tour::ui::tour_list_page::NAMES;

    /// Size the tests lay pages out for, in epx: the window's.
    const SIZE_EPX: SizeEpx = SizeEpx::new(960.0, 640.0);

    /// Frames until no page is on its way in or out.
    fn let_the_slides_end(program: &mut Program<AppState>) {
        for _ in 0..60 {
            program.frame(SIZE_EPX, 0.016);
            if !program.is_page_arriving_or_leaving() {
                return;
            }
        }
        panic!("a page is still on its way after a second");
    }

    /// The list's program after its first frame.
    fn started() -> Program<AppState> {
        let mut program: Program<AppState> = program_on_the_list().expect("the pages can be shown");
        let_the_slides_end(&mut program);
        program
    }

    /// Taps `button` at second `t`, checks that a `P` is on screen, then
    /// goes back and checks that the list is.
    fn assert_opens<P: 'static>(program: &mut Program<AppState>, button: NodeId, t: f64) {
        let name: &str = std::any::type_name::<P>();
        program.tap(button, t);
        let_the_slides_end(program);
        assert!(program.page::<P>().is_some(), "the list's button opens {name}");
        program.back();
        let_the_slides_end(program);
        assert!(program.page::<TourListPage>().is_some(), "back from {name} shows the list");
    }

    #[test]
    fn each_button_of_the_list_opens_its_page() {
        let mut program: Program<AppState> = started();
        assert_opens::<HomePage>(&mut program, LIST.home, 1.0);
        assert_opens::<EditPage>(&mut program, LIST.edit, 2.0);
        assert_opens::<SettingsPage>(&mut program, LIST.settings, 3.0);
        assert_opens::<HelpPage>(&mut program, LIST.help, 4.0);
        assert_opens::<CollagePage>(&mut program, LIST.collage, 5.0);
        assert_opens::<FitPage>(&mut program, LIST.fit, 6.0);
        assert_opens::<ScreenPage>(&mut program, LIST.screen, 7.0);
        assert_opens::<CardPage>(&mut program, LIST.card, 8.0);
        assert_opens::<GalleryPage>(&mut program, LIST.gallery, 9.0);
        assert_opens::<ShopPage>(&mut program, LIST.shop, 10.0);
        assert_opens::<WorldPage>(&mut program, LIST.world, 11.0);
        assert_opens::<DrawerPage>(&mut program, LIST.drawer, 12.0);
        assert_opens::<CounterPage>(&mut program, LIST.counter, 13.0);
        assert_opens::<TextPage>(&mut program, LIST.text, 14.0);
        assert_opens::<FindPage>(&mut program, LIST.find, 15.0);
        assert_opens::<TransitionsPage>(&mut program, LIST.transitions, 16.0);
    }

    #[test]
    fn esc_on_the_list_keeps_the_list() {
        let mut program: Program<AppState> = started();
        program.back();
        let_the_slides_end(&mut program);
        assert!(program.page::<TourListPage>().is_some());
    }

    /// A home page opened from the list and left again leaves no page
    /// behind.
    ///
    /// Needed because every home page made adds what its `loaded` adds:
    /// a layer added there would stay for the program's life, one more
    /// at each open.
    #[test]
    fn a_home_page_opened_from_the_list_leaves_no_page_behind() {
        let mut program: Program<AppState> = started();
        let live_before: usize = program.live_page_count();
        assert_opens::<HomePage>(&mut program, LIST.home, 1.0);
        assert_eq!(program.live_page_count(), live_before);
    }
}
