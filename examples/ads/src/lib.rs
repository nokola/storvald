//! An ad banner on TurboDot: an `AdBanner` box in a page's file holds the
//! banner of the app's ad service.
//!
//! - `home_page`: an `AdBanner` box on top. Inside it is the app's own
//!   plate, shown while no ad is loaded. Its button turns ads off.
//!   "No ad for now" keeps the box's room and shows nothing in it.
//! - `more_page`: fullscreen page with no ad.
//! - `help_page`: overlay page.
//!
//! A banner is a view the platform draws over the window, so the program
//! hides it while a page is on its way in or out, and while another page
//! is open above the box's page.
//!
//! `PretendAds` stands for an ad SDK: it keeps what the program told it
//! and loads no ad, so on a PC the plate stays. An app writes the same
//! five functions over its real SDK.
//!
//! Run it with `cargo run --example ads`.

mod help_page;
mod home_page;
mod more_page;

#[cfg(test)]
mod tests;

turbodot::built_pages!();

use std::cell::RefCell;
use std::rc::Rc;

use home_page::HomePage;
use turbodot::{AdBannerPlace, AdService, Program, StartOptions};
use turbodot::gogo::SizeEpx;

/// Program-wide state. A page reaches it as `host.app`.
#[derive(Default)]
pub struct AppState;

/// Program's state has no calls of its own: its pages do all the work.
impl turbodot::App for AppState {}

/// What `PretendAds` was told, and what it answers.
#[derive(Default)]
pub struct PretendAdsState {
    /// Where the banner shows now. `None`: hidden.
    pub place: Option<AdBannerPlace>,
    /// Count of `show_banner` calls.
    pub show_calls: u32,
    /// Count of `hide_banner` calls.
    pub hide_calls: u32,
    /// Count of `banner_height_px` calls.
    pub height_asks: u32,
    /// What `is_banner_loaded` answers.
    pub is_loaded: bool,
}

/// Ad service with no ad SDK behind it. A clone shares its state, so a
/// test keeps one and reads what the program told the other.
#[derive(Clone, Default)]
pub struct PretendAds(pub Rc<RefCell<PretendAdsState>>);

impl AdService for PretendAds {
    fn standard_banner_width_px(&self) -> u32 {
        320
    }

    /// 50 px up to 400 px of width, 90 px above.
    fn banner_height_px(&self, width_px: u32) -> u32 {
        self.0.borrow_mut().height_asks += 1;
        if width_px > 400 { 90 } else { 50 }
    }

    fn show_banner(&mut self, place: AdBannerPlace) {
        let mut state = self.0.borrow_mut();
        state.place = Some(place);
        state.show_calls += 1;
    }

    fn hide_banner(&mut self) {
        let mut state = self.0.borrow_mut();
        state.place = None;
        state.hide_calls += 1;
    }

    fn is_banner_loaded(&self) -> bool {
        self.0.borrow().is_loaded
    }
}

/// Opens window on the home page, stays until window is closed. Debug
/// build: the pages follow their `.gogo` files.
///
/// Needed so `src/main.rs` and `examples/ads.rs` open one and the same
/// program.
///
/// Returns why page or window could not show.
pub fn run_in_window() -> Result<(), String> {
    let mut program: Program<AppState> = Program::new(&ui::BUILT, AppState, HomePage)?;
    program.follow_page_files();
    program.set_ad_service(PretendAds::default());
    turbodot::start(StartOptions::window("Ads", SizeEpx::new(360.0, 640.0)), program)
}
