//! TurboDot's ads part on Android: the calls into its Java (`Ads.kt` of
//! `android-ads/`), a library of its own in the app's Android project.

use std::sync::Arc;

use gogo_ui::Dp;
use jni::{jni_sig, jni_str};

use super::{Android, JavaArg};
use crate::ads::ConsentDebugGeography;

/// The ads part's Java class: what `PlatformServices.part` makes.
const PART: &str = "com.nokola.turbodot.ads.Ads";

/// Google's consent form, the banner and the full-screen ad, over Google
/// Mobile Ads. The answers come as [`AdEvent`](crate::AdEvent)s, at a frame.
///
/// Needed by an app that shows ads: the SDK is Java, and its views lie over
/// the app's window. Sizes and places are in dp, as the SDK counts.
///
/// The ad ids (the AdMob app id, the banner's and the full-screen ad's
/// units) come from the app's manifest, where its build writes them from
/// its facts (cargo-turbodot, `[package.metadata.turbodot.android.ads]`):
/// each variant of the app has its own.
///
/// Gotcha: when the app's Android project has no ads library, every call
/// does nothing and answers nothing (logged once).
pub struct Ads {
    android: Arc<Android>,
}

impl Ads {
    /// The ads part over `android`'s bridge. Its Java object is made at the
    /// first call.
    pub fn new(android: Arc<Android>) -> Ads {
        Ads { android }
    }

    /// Asks for the user's consent where the law wants it: the form shows
    /// only there. Answers `AdEvent::ConsentGathered`.
    ///
    /// `debug_geography` other than `Disabled` forces that region's form
    /// on the test devices `test_device_ids` (hashed ids, as the SDK logs
    /// them).
    pub fn gather_consent(&self, debug_geography: ConsentDebugGeography, test_device_ids: &[&str]) {
        let ids: String = test_device_ids.join(",");
        self.android.call_part_void(PART, jni_str!("gatherConsent"), &jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"), &[JavaArg::Str(debug_geography.java_word()), JavaArg::Str(&ids)]);
    }

    /// True where the user must be able to change their consent later (a
    /// settings row that calls `show_privacy_options_form`).
    pub fn is_privacy_options_required(&self) -> bool {
        self.android.call_part_bool(PART, jni_str!("isPrivacyOptionsRequired"), &jni_sig!("()Z"), &[]).unwrap_or(false)
    }

    /// Shows the form where the user changes their consent. Answers
    /// `AdEvent::PrivacyOptionsClosed`.
    pub fn show_privacy_options_form(&self) {
        self.android.call_part_void(PART, jni_str!("showPrivacyOptionsForm"), &jni_sig!("()V"), &[]);
    }

    /// Starts the SDK with the app's AdMob id. Answers
    /// `AdEvent::SdkInitialized`. `test_device_ids` get test ads;
    /// `is_muted` tells the SDK the app plays no sound.
    pub fn initialize(&self, test_device_ids: &[&str], is_muted: bool) {
        let ids: String = test_device_ids.join(",");
        self.android.call_part_void(PART, jni_str!("initializeSdk"), &jni_sig!("(Ljava/lang/String;Z)V"), &[JavaArg::Str(&ids), JavaArg::Bool(is_muted)]);
    }

    /// Height of an anchored banner `width_dp` wide, in the screen's
    /// current turn. 0 when the app has no ads library.
    pub fn banner_height_dp(&self, width_dp: Dp) -> Dp {
        Dp(self.android.call_part_float(PART, jni_str!("bannerHeightDp"), &jni_sig!("(F)F"), &[JavaArg::Float(width_dp.0)]).unwrap_or(0.0))
    }

    /// Loads a banner `width_dp` wide from the app's banner unit, in place
    /// of the one before. Answers `AdEvent::BannerLoaded` or
    /// `AdEvent::BannerLoadFailed`.
    pub fn load_banner(&self, width_dp: Dp) {
        self.android.call_part_void(PART, jni_str!("loadBanner"), &jni_sig!("(F)V"), &[JavaArg::Float(width_dp.0)]);
    }

    /// Draws the banner in software (`is_software`), for a GPU driver
    /// whose present can hold Android's EGL lock while the banner's
    /// WebView needs it (the app stops answering). For the banner shown
    /// and every one after.
    pub fn set_banner_software_draw(&self, is_software: bool) {
        self.android.call_part_void(PART, jni_str!("setBannerSoftwareDraw"), &jni_sig!("(Z)V"), &[JavaArg::Bool(is_software)]);
    }

    /// Puts the banner's top left corner at (`x_dp`, `y_dp`) from the
    /// window's.
    pub fn set_banner_position_dp(&self, x_dp: Dp, y_dp: Dp) {
        self.android.call_part_void(PART, jni_str!("setBannerPositionDp"), &jni_sig!("(FF)V"), &[JavaArg::Float(x_dp.0), JavaArg::Float(y_dp.0)]);
    }

    pub fn show_banner(&self) {
        self.android.call_part_void(PART, jni_str!("showBanner"), &jni_sig!("()V"), &[]);
    }

    pub fn hide_banner(&self) {
        self.android.call_part_void(PART, jni_str!("hideBanner"), &jni_sig!("()V"), &[]);
    }

    /// Takes the banner away: its view is gone until the next
    /// `load_banner`.
    pub fn destroy_banner(&self) {
        self.android.call_part_void(PART, jni_str!("destroyBanner"), &jni_sig!("()V"), &[]);
    }

    /// Loads a full-screen ad from the app's full-screen unit. Answers
    /// `AdEvent::FullScreenAdLoaded` or `AdEvent::FullScreenAdLoadFailed`.
    pub fn load_full_screen_ad(&self) {
        self.android.call_part_void(PART, jni_str!("loadFullScreenAd"), &jni_sig!("()V"), &[]);
    }

    /// True while a loaded full-screen ad waits to show.
    pub fn is_full_screen_ad_loaded(&self) -> bool {
        self.android.call_part_bool(PART, jni_str!("isFullScreenAdLoaded"), &jni_sig!("()Z"), &[]).unwrap_or(false)
    }

    /// Shows the loaded full-screen ad. Answers
    /// `AdEvent::FullScreenAdClosed` once it is gone, also when it failed
    /// to show.
    pub fn show_full_screen_ad(&self) {
        self.android.call_part_void(PART, jni_str!("showFullScreenAd"), &jni_sig!("()V"), &[]);
    }
}
