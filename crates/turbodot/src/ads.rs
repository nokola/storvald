//! Ad banners: an `AdBanner` box of a page's file holds the banner of the
//! program's ad service.
//!
//! A banner is drawn by the platform over the window, not by a page. The
//! program asks the ad service how tall a banner is for the box's width,
//! so the box keeps that room from its first layout; after each frame's
//! layout it tells the service where the box is, or that no box shows.
//! What the page's file writes inside the box shows while no ad is
//! loaded (`when ad_loaded` in the box's block hides it).
//!
//! The app implements [`AdService`] over its ad SDK and hands it to the
//! program once ([`Program::set_ad_service`]). On Android the SDK is
//! TurboDot's (`android::Ads`): Google's consent form, the banner and the
//! full-screen ad, with their answers as [`AdEvent`]s.
//!
//! Cargo feature `ads`. Without it this module is not built, and every
//! `AdBanner` box takes no room: the same pages build with and without
//! ads.

use std::cell::{Cell, RefCell};

use gogo_ui::layout::ad_banner_rect;
use gogo_ui::page::NO_NODE;
use gogo_ui::{Epx, NodeId, Px, PxPerEpx, RectEpx, SizeEpx, SizePx};

use crate::app::App;
use crate::Program;
use crate::pages::{PageId, PageUi};

/// Where on the window a banner goes: device pixels from window's top
/// left corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdBannerPlace {
    pub x_px: i32,
    pub y_px: i32,
    pub width_px: u32,
    pub height_px: u32,
}

/// What an app's ad SDK does for the `AdBanner` boxes of its pages.
///
/// Needed because the banner is a view of the platform's, which only the
/// app's ad SDK makes and moves. Sizes and places are in device pixels:
/// an SDK that counts in other units (Android's dp) converts.
pub trait AdService {
    /// Width in px of the standard banner: what a box with no width
    /// written holds (320 dp on a phone).
    fn standard_banner_width_px(&self) -> u32;

    /// Height in px of a banner `width_px` wide.
    ///
    /// Needed before any ad loads: the box keeps the banner's room from
    /// its first layout. Program keeps each answer, so one width is asked
    /// once.
    fn banner_height_px(&self, width_px: u32) -> u32;

    /// Shows the banner at `place`, `place.width_px` wide.
    ///
    /// Program calls it when the place changes, not every frame. Until an
    /// ad is loaded service shows nothing there: page's own content shows
    /// in the box.
    fn show_banner(&mut self, place: AdBannerPlace);

    /// Hides the banner: no box shows now.
    fn hide_banner(&mut self);

    /// True while an ad is loaded in the banner. Asked once a frame while
    /// program shows ads.
    ///
    /// WARNING: when the answer changes while no frame runs, app asks for
    /// a frame, or the box's `when ad_loaded` waits for the next one.
    fn is_banner_loaded(&self) -> bool;
}

/// Ad service of a program, and what program last told it.
pub(crate) struct Ads {
    service: RefCell<Option<Box<dyn AdService>>>,
    is_enabled: Cell<bool>,
    /// Banner heights the service answered: (width px, height px).
    heights: RefCell<Vec<(u32, u32)>>,
    /// Counts changes of who answers: part of the layout measure's
    /// identity, so kept sizes are not reused across one.
    generation: Cell<u64>,
    /// Place last handed to `AdService::show_banner`. `None`: hidden.
    shown: Cell<Option<AdBannerPlace>>,
}

impl Ads {
    pub(crate) fn new() -> Ads {
        Ads { service: RefCell::new(None), is_enabled: Cell::new(true), heights: RefCell::new(Vec::new()), generation: Cell::new(0), shown: Cell::new(None) }
    }

    /// True while program has an ad service and ads are on.
    pub(crate) fn shows_ads(&self) -> bool {
        self.is_enabled.get() && self.service.borrow().is_some()
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation.get()
    }

    /// Size of the banner a box holds, `width` wide or the standard one
    /// (`TextMeasure::ad_banner_size`).
    pub(crate) fn banner_size(&self, width: Option<Epx>, px_per_epx: PxPerEpx) -> Option<SizeEpx> {
        let service = self.service.borrow();
        let service: &dyn AdService = service.as_deref()?;
        let width_px: u32 = match width {
            Some(width) => (width * px_per_epx).round().max(Px::ZERO).0 as u32,
            None => service.standard_banner_width_px(),
        };
        let kept: Option<u32> = self.heights.borrow().iter().find(|(w, _)| *w == width_px).map(|(_, h)| *h);
        let height_px: u32 = match kept {
            Some(height_px) => height_px,
            None => {
                let height_px: u32 = service.banner_height_px(width_px);
                self.heights.borrow_mut().push((width_px, height_px));
                height_px
            }
        };
        Some(SizePx::new(width_px as f32, height_px as f32) / px_per_epx)
    }
}

impl<A: App> Program<A> {
    /// Hands program the app's ad service: `AdBanner` boxes take their
    /// banner's room from now on, and service is told where to show it.
    ///
    /// Call once, when program starts. Ads are on until
    /// `set_ads_enabled(false)`.
    pub fn set_ad_service(&mut self, service: impl AdService + 'static) {
        let ads: &Ads = &self.assets.ads;
        *ads.service.borrow_mut() = Some(Box::new(service));
        ads.heights.borrow_mut().clear();
        ads.generation.set(ads.generation.get() + 1);
        ads.shown.set(None);
        self.platform.shows_ads = ads.shows_ads();
    }

    /// Turns ads on or off for the whole program. Off: every `AdBanner`
    /// box takes no room, and service hides the banner.
    ///
    /// For what holds everywhere (user bought the ad-free version). A
    /// page that shows no ad for a while hides its own box.
    pub fn set_ads_enabled(&mut self, is_enabled: bool) {
        self.assets.ads.is_enabled.set(is_enabled);
        self.platform.shows_ads = self.assets.ads.shows_ads();
    }

    /// True while ads are on (`set_ads_enabled`). On with no ad service
    /// still shows none.
    pub fn are_ads_enabled(&self) -> bool {
        self.assets.ads.is_enabled.get()
    }

    /// Place last handed to the ad service, `None` while the banner is
    /// hidden. For a test.
    pub fn ad_banner_place(&self) -> Option<AdBannerPlace> {
        self.assets.ads.shown.get()
    }

    /// Tells each drawn `AdBanner` box whether an ad is loaded: its
    /// `ad_loaded` state. Before the frame's layout, so a box shows its
    /// own content, or stops, in the frame the answer changed.
    pub(crate) fn tell_ad_boxes_whether_loaded(&mut self) {
        if !self.platform.shows_ads {
            return;
        }
        let is_loaded: bool = self.assets.ads.service.borrow().as_deref().is_some_and(|service| service.is_banner_loaded());
        for i in 0..self.stack.order.len() {
            let id: PageId = self.stack.order[i];
            let PageUi { page, runtime, ad_banners, .. } = self.stack.get_mut(id);
            for node in ad_banners.iter() {
                runtime.set_ad_loaded(page, *node, is_loaded);
            }
        }
    }

    /// Tells the ad service where the banner goes now, when that changed
    /// since it was last told. After the frame's layout.
    pub(crate) fn place_ad_banner(&mut self) {
        let place: Option<AdBannerPlace> = if self.platform.shows_ads { self.find_ad_banner_place() } else { None };
        let ads: &Ads = &self.assets.ads;
        if place == ads.shown.get() {
            return;
        }
        ads.shown.set(place);
        if let Some(service) = ads.service.borrow_mut().as_mut() {
            match place {
                Some(place) => service.show_banner(place),
                None => service.hide_banner(),
            }
        }
    }

    /// Where the banner shows: on the topmost `AdBanner` box that is
    /// drawn, in the page on screen (or a child page of it, or a layer),
    /// while no page is on its way in or out. `None` when no box is.
    ///
    /// Needed because the banner is a view over the window: it does not
    /// slide or fade with a page, and it would show over a page opened
    /// above the box's page.
    fn find_ad_banner_place(&self) -> Option<AdBannerPlace> {
        if self.is_page_arriving_or_leaving() {
            return None;
        }
        let top: PageId = self.top();
        for i in (0..self.stack.order.len()).rev() {
            let id: PageId = self.stack.order[i];
            let page_ui: &PageUi = self.stack.get(id);
            if page_ui.ad_banners.is_empty() || page_ui.pose.is_some() || !page_ui.kept.is_laid_out() {
                continue;
            }
            // Page the back stack knows: the one this page is a child page of.
            let mut holder: PageId = id;
            while let Some((parent, _)) = self.parent_of[holder.index()] {
                holder = parent;
            }
            if holder != top && !self.window.layers.contains(&holder) {
                continue;
            }
            for node in page_ui.ad_banners.iter() {
                if !is_node_shown(page_ui, *node) {
                    continue;
                }
                let look = page_ui.kept.look();
                let rect: RectEpx = ad_banner_rect(&page_ui.page, look, *node, page_ui.rect_at_last_layout(*node));
                let px_per_epx: PxPerEpx = self.px_per_epx();
                let (width_px, height_px): (u32, u32) = ((rect.w * px_per_epx).round().max(Px::ZERO).0 as u32, (rect.h * px_per_epx).round().max(Px::ZERO).0 as u32);
                if width_px == 0 || height_px == 0 {
                    continue;
                }
                return Some(AdBannerPlace { x_px: (rect.x * px_per_epx).round().0 as i32, y_px: (rect.y * px_per_epx).round().0 as i32, width_px, height_px });
            }
        }
        None
    }
}

/// True when `node` and every box it sits in are neither gone nor hidden.
fn is_node_shown(page_ui: &PageUi, node: NodeId) -> bool {
    let look = page_ui.kept.look();
    let mut at: NodeId = node;
    while at != NO_NODE {
        if look.gone(&page_ui.page, at) || look.hidden(&page_ui.page, at) {
            return false;
        }
        at = look.placed_parent(&page_ui.page, at);
    }
    true
}

/// Which region's consent form a test device sees, whatever its place:
/// `android::Ads::gather_consent`.
///
/// Needed to test the form where the law wants one (the EEA, some US
/// states) from a phone that is elsewhere. Any value but `Disabled` also
/// forgets the stored consent, so the form shows at every start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsentDebugGeography {
    /// The device's real place: what users get.
    Disabled,
    /// The European Economic Area.
    Eea,
    /// A US state with its own privacy law.
    RegulatedUsState,
    /// A place with no consent law.
    Other,
}

impl ConsentDebugGeography {
    /// The word the ads part's Java reads (`Ads.gatherConsent`).
    pub fn java_word(self) -> &'static str {
        match self {
            ConsentDebugGeography::Disabled => "Disabled",
            ConsentDebugGeography::Eea => "Eea",
            ConsentDebugGeography::RegulatedUsState => "RegulatedUsState",
            ConsentDebugGeography::Other => "Other",
        }
    }
}

/// An answer of the ads SDK (`android::Ads`): consent gathered, a banner
/// or a full-screen ad loaded or not, a full-screen ad closed, and so on.
///
/// The app hears each one once, at a frame (the loop's hooks).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdEvent {
    /// Consent is gathered: the form showed and closed, or none was
    /// needed. `error` is the SDK's reason when it could not ask (empty
    /// when it could); `can_request_ads` may still be true then, from an
    /// earlier start's stored consent.
    ConsentGathered {
        /// True when ads may be asked for now.
        can_request_ads: bool,
        /// True when the user must be able to change their consent later
        /// (`android::Ads::show_privacy_options_form`, a settings row).
        is_privacy_options_required: bool,
        /// The SDK's reason when it could not ask; empty when it could.
        error: String,
    },
    /// The form where the user changes their consent closed.
    PrivacyOptionsClosed {
        /// The SDK's reason when the form failed; empty when it did not.
        error: String,
    },
    /// The SDK started (`android::Ads::initialize`): ads may load now.
    SdkInitialized,
    /// A banner loaded: it shows where the app placed it.
    BannerLoaded,
    /// A banner did not load.
    BannerLoadFailed {
        /// The SDK's reason.
        error: String,
    },
    /// A full-screen ad loaded: it can show now.
    FullScreenAdLoaded,
    /// A full-screen ad did not load.
    FullScreenAdLoadFailed {
        /// The SDK's reason.
        error: String,
    },
    /// A full-screen ad is gone: the user closed it, or it failed to
    /// show. What waits for it goes on either way.
    FullScreenAdClosed,
}

#[cfg(feature = "window")]
impl AdEvent {
    /// The ads part's signal `name` (`Ads.kt`), its args re-typed.
    ///
    /// Returns `None` for a name the ads part does not send, or args not
    /// in its shape.
    pub fn parse(name: &str, args: &[String]) -> Option<AdEvent> {
        let a = crate::android::SignalArgs(args);
        Some(match name {
            "ads_consent_gathered" => AdEvent::ConsentGathered { can_request_ads: a.boolean(0)?, is_privacy_options_required: a.boolean(1)?, error: a.string(2)? },
            "ads_privacy_options_closed" => AdEvent::PrivacyOptionsClosed { error: a.string(0)? },
            "ads_sdk_initialized" => AdEvent::SdkInitialized,
            "ads_banner_loaded" => AdEvent::BannerLoaded,
            "ads_banner_load_failed" => AdEvent::BannerLoadFailed { error: a.string(0)? },
            "ads_full_screen_ad_loaded" => AdEvent::FullScreenAdLoaded,
            "ads_full_screen_ad_load_failed" => AdEvent::FullScreenAdLoadFailed { error: a.string(0)? },
            "ads_full_screen_ad_closed" => AdEvent::FullScreenAdClosed,
            _ => return None,
        })
    }
}

#[cfg(all(test, feature = "window"))]
mod tests {
    use super::*;

    fn ad(name: &str, args: &[&str]) -> Option<AdEvent> {
        AdEvent::parse(name, &args.iter().map(|a| a.to_string()).collect::<Vec<String>>())
    }

    #[test]
    fn each_signal_of_the_ads_part_parses_and_a_bad_one_is_none() {
        assert_eq!(ad("ads_consent_gathered", &["true", "false", ""]), Some(AdEvent::ConsentGathered { can_request_ads: true, is_privacy_options_required: false, error: String::new() }));
        assert_eq!(ad("ads_privacy_options_closed", &["e"]), Some(AdEvent::PrivacyOptionsClosed { error: "e".to_string() }));
        assert_eq!(ad("ads_sdk_initialized", &[]), Some(AdEvent::SdkInitialized));
        assert_eq!(ad("ads_banner_loaded", &[]), Some(AdEvent::BannerLoaded));
        assert_eq!(ad("ads_banner_load_failed", &["no fill"]), Some(AdEvent::BannerLoadFailed { error: "no fill".to_string() }));
        assert_eq!(ad("ads_full_screen_ad_loaded", &[]), Some(AdEvent::FullScreenAdLoaded));
        assert_eq!(ad("ads_full_screen_ad_load_failed", &["x"]), Some(AdEvent::FullScreenAdLoadFailed { error: "x".to_string() }));
        assert_eq!(ad("ads_full_screen_ad_closed", &[]), Some(AdEvent::FullScreenAdClosed));
        assert_eq!(ad("ads_consent_gathered", &["yes", "false", ""]), None, "a flag that is no yes or no");
        assert_eq!(ad("ads_banner_load_failed", &[]), None, "a missing arg");
        assert_eq!(ad("billing_purchased", &["no_ads"]), None, "billing's name is not an ad's");
    }
}
