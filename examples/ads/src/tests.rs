//! The ad's box, driven with no window: the room it takes, what the ad
//! service is told, and when.

use turbodot::gogo::RectEpx;
use turbodot::prelude::*;
use turbodot::{AdBannerPlace, Program};

use crate::help_page::HelpPage;
use crate::home_page::HomePage;
use crate::more_page::MorePage;
use crate::{AppState, PretendAds};

const HOME: crate::ui::home_page::Names = crate::ui::home_page::NAMES;
const MORE: crate::ui::more_page::Names = crate::ui::more_page::NAMES;
const HELP: crate::ui::help_page::Names = crate::ui::help_page::NAMES;

/// Size tests lay the pages out for, in epx. One device pixel per epx.
const SIZE_EPX: SizeEpx = SizeEpx::new(360.0, 640.0);
/// The banner `PretendAds` names for a 360 px wide box.
const BANNER: AdBannerPlace = AdBannerPlace { x_px: 0, y_px: 0, width_px: 360, height_px: 50 };

/// One frame, a sixtieth of a second after the last.
fn frame(program: &mut Program<AppState>) {
    program.frame(SIZE_EPX, 1.0 / 60.0);
}

/// Frames until no page is on its way in or out any more.
fn let_the_slides_end(program: &mut Program<AppState>) {
    for _ in 0..120 {
        frame(program);
        if !program.is_page_arriving_or_leaving() {
            return;
        }
    }
    panic!("a page is still on its way after two seconds");
}

/// Program on its home page with an ad service, after its first frame,
/// and the service's state.
fn started() -> (Program<AppState>, PretendAds) {
    let ads: PretendAds = PretendAds::default();
    let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState, HomePage).expect("the pages can be shown");
    program.set_ad_service(ads.clone());
    program.frame(SIZE_EPX, 0.0);
    (program, ads)
}

/// True when the home page's own plate is drawn in the ad's box.
fn is_plate_shown(program: &Program<AppState>) -> bool {
    let ui: &PageUi = program.ui();
    !ui.kept.look().gone(&ui.page, HOME.plate)
}

#[test]
fn the_box_has_its_banners_room_from_the_first_frame() {
    let (mut program, ads) = started();
    assert_eq!(program.ui().layout().expect("laid out").rect(HOME.ad_row), RectEpx::new(0.0, 0.0, 360.0, 50.0), "the height the ad service names for this width");
    assert_eq!(program.ui().layout().expect("laid out").rect(HOME.title).y, Epx(50.0 + 16.0), "what is under the box starts under the banner");
    assert_eq!(ads.0.borrow().place, Some(BANNER), "the service was told where, in the first frame");
    assert_eq!(program.ad_banner_place(), Some(BANNER));
    for _ in 0..5 {
        frame(&mut program);
    }
    assert_eq!((ads.0.borrow().show_calls, ads.0.borrow().hide_calls), (1, 0), "told once, not every frame");
    assert_eq!(ads.0.borrow().height_asks, 1, "one width is asked once");
}

#[test]
fn the_pages_own_plate_shows_until_an_ad_is_loaded() {
    let (mut program, ads) = started();
    assert!(is_plate_shown(&program), "no ad yet: the plate says why the row is there");
    ads.0.borrow_mut().is_loaded = true;
    frame(&mut program);
    assert!(!is_plate_shown(&program), "the plate goes in the frame the ad is there");
    assert_eq!(program.ui().layout().expect("laid out").rect(HOME.ad_row), RectEpx::new(0.0, 0.0, 360.0, 50.0), "the box keeps its room");
    ads.0.borrow_mut().is_loaded = false;
    frame(&mut program);
    assert!(is_plate_shown(&program), "the ad failed: the plate is back");
    assert_eq!(ads.0.borrow().height_asks, 1, "three layouts, one width: asked once");
}

#[test]
fn the_banner_hides_while_a_page_is_on_its_way_and_under_another_page() {
    let (mut program, ads) = started();
    program.tap(HOME.more, 1.0);
    frame(&mut program);
    assert!(program.is_page_arriving_or_leaving());
    assert_eq!(ads.0.borrow().place, None, "a banner does not slide with a page: hidden from the first frame of the way");
    let_the_slides_end(&mut program);
    assert!(program.page::<MorePage>().is_some());
    assert_eq!(ads.0.borrow().place, None, "the page on screen has no ad box");

    program.tap(MORE.done, 2.0);
    frame(&mut program);
    assert_eq!(ads.0.borrow().place, None, "still hidden while the page leaves");
    let_the_slides_end(&mut program);
    assert!(program.page::<HomePage>().is_some());
    assert_eq!(ads.0.borrow().place, Some(BANNER), "back on the box once its page is at rest");
    assert_eq!((ads.0.borrow().show_calls, ads.0.borrow().hide_calls), (2, 1));
}

#[test]
fn the_banner_hides_under_an_overlay_page() {
    let (mut program, ads) = started();
    program.tap(HOME.help, 1.0);
    frame(&mut program);
    assert!(program.page::<HelpPage>().is_some() && program.is_drawn::<HomePage>(), "the dialog shows the home page under it");
    assert_eq!(ads.0.borrow().place, None, "a banner would show over the dialog");

    program.tap(HELP.ok, 2.0);
    frame(&mut program);
    assert_eq!(ads.0.borrow().place, Some(BANNER));
}

#[test]
fn a_hidden_box_hides_the_banner() {
    let (mut program, ads) = started();
    program.with_page::<HomePage>(|_, host| host.ui.set_visible(HOME.ad_row, false));
    frame(&mut program);
    assert_eq!(ads.0.borrow().place, None);
    assert_eq!(program.ui().layout().expect("laid out").rect(HOME.title).y, Epx(16.0), "a box that is gone gives its room back");
    program.with_page::<HomePage>(|_, host| host.ui.set_visible(HOME.ad_row, true));
    frame(&mut program);
    assert_eq!(ads.0.borrow().place, Some(BANNER));

    // A box the ad's box sits in is hidden: the ad's box goes with it.
    program.with_page::<HomePage>(|_, host| host.ui.set_visible(HOME.top, false));
    frame(&mut program);
    assert_eq!(ads.0.borrow().place, None);
}

#[test]
fn a_box_that_only_keeps_its_room_hides_the_banner() {
    let (mut program, ads) = started();
    program.tap(HOME.pause, 1.0);
    frame(&mut program);
    assert_eq!(ads.0.borrow().place, None, "the page waits: no banner");
    assert_eq!(program.ui().layout().expect("laid out").rect(HOME.title).y, Epx(50.0 + 16.0), "the room is kept, so nothing moves when the ad comes");
    program.tap(HOME.pause, 2.0);
    frame(&mut program);
    assert_eq!(ads.0.borrow().place, Some(BANNER));
}

#[test]
fn ads_turned_off_take_the_box_and_the_banner_away() {
    let (mut program, ads) = started();
    program.tap(HOME.buy_ad_free, 1.0);
    frame(&mut program);
    assert!(!program.are_ads_enabled());
    assert_eq!(program.ui().layout().expect("laid out").rect(HOME.title).y, Epx(16.0), "no room for an ad");
    assert_eq!(ads.0.borrow().place, None, "the service hid the banner");
    assert_eq!(ads.0.borrow().hide_calls, 1);

    program.set_ads_enabled(true);
    frame(&mut program);
    assert_eq!(program.ui().layout().expect("laid out").rect(HOME.title).y, Epx(50.0 + 16.0));
    assert_eq!(ads.0.borrow().place, Some(BANNER));
}

#[test]
fn a_program_with_no_ad_service_shows_no_ad() {
    let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState, HomePage).expect("the pages can be shown");
    program.frame(SIZE_EPX, 0.0);
    assert_eq!(program.ui().layout().expect("laid out").rect(HOME.title).y, Epx(16.0), "the box takes no room");
    assert_eq!(program.ad_banner_place(), None);
}

#[test]
fn sizes_and_places_reach_the_service_in_device_pixels() {
    let ads: PretendAds = PretendAds::default();
    let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState, HomePage).expect("the pages can be shown");
    program.set_ad_service(ads.clone());
    program.set_px_per_epx(PxPerEpx(2.0));
    program.frame(SIZE_EPX, 0.0);
    assert_eq!(ads.0.borrow().place, Some(AdBannerPlace { x_px: 0, y_px: 0, width_px: 720, height_px: 90 }), "360 epx at two pixels per epx: the wider banner, 90 px tall");
    assert_eq!(program.ui().layout().expect("laid out").rect(HOME.ad_row), RectEpx::new(0.0, 0.0, 360.0, 45.0), "90 px is 45 epx of room");
}
