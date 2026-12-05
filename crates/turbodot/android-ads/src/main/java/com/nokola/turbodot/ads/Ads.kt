package com.nokola.turbodot.ads

import android.app.Activity
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import com.google.android.libraries.ads.mobile.sdk.MobileAds
import com.google.android.libraries.ads.mobile.sdk.banner.AdSize
import com.google.android.libraries.ads.mobile.sdk.banner.AdView
import com.google.android.libraries.ads.mobile.sdk.banner.BannerAd
import com.google.android.libraries.ads.mobile.sdk.banner.BannerAdRequest
import com.google.android.libraries.ads.mobile.sdk.common.AdLoadCallback
import com.google.android.libraries.ads.mobile.sdk.common.AdRequest
import com.google.android.libraries.ads.mobile.sdk.common.FullScreenContentError
import com.google.android.libraries.ads.mobile.sdk.common.LoadAdError
import com.google.android.libraries.ads.mobile.sdk.common.RequestConfiguration
import com.google.android.libraries.ads.mobile.sdk.initialization.InitializationConfig
import com.google.android.libraries.ads.mobile.sdk.interstitial.InterstitialAd
import com.google.android.libraries.ads.mobile.sdk.interstitial.InterstitialAdEventCallback
import com.google.android.ump.ConsentDebugSettings
import com.google.android.ump.ConsentInformation
import com.google.android.ump.ConsentRequestParameters
import com.google.android.ump.UserMessagingPlatform
import com.nokola.turbodot.PlatformServices

/**
 * An app's ads on Android: Google's consent form (UMP), the banner and the
 * full-screen ad, over Google Mobile Ads (the Next-Gen SDK). Rust calls it
 * by name (turbodot's `android::Ads`), and hears its answers as signals
 * (turbodot's `AdEvent::parse` reads them).
 *
 * Needed as a library of its own: an app's Android project holds it only
 * when the app turns TurboDot's `ads` feature on, so an app without ads
 * ships no ads SDK. TurboDot makes it at its first call
 * (PlatformServices.part).
 *
 * Rust calls from its frame thread. View and consent work moves to the UI
 * thread, and MobileAds.initialize runs on a thread of its own (the SDK
 * asks for that). Sizes and places are in dp; the density converts here.
 */
class Ads(private val services: PlatformServices) {
    companion object {
        private const val TAG = "TurboDotAds"

        // The manifest's names of the app's ad ids (the library's manifest
        // holds them). The app id's name is Google's: its consent form
        // reads it too.
        private const val APP_ID_KEY = "com.google.android.gms.ads.APPLICATION_ID"
        private const val BANNER_UNIT_KEY = "com.nokola.turbodot.ads.BANNER_UNIT"
        private const val FULL_SCREEN_UNIT_KEY = "com.nokola.turbodot.ads.FULL_SCREEN_UNIT"
    }

    private fun activity(): Activity = services.requireActivity()

    /**
     * The app's manifest entries, read once: each read is a call into
     * Android's package manager, and a banner loads again at every new
     * width.
     */
    private val manifestEntries: Bundle by lazy {
        val activity = activity()
        val packageManager = activity.packageManager
        val info = if (Build.VERSION.SDK_INT >= 33) {
            packageManager.getApplicationInfo(activity.packageName,
                PackageManager.ApplicationInfoFlags.of(PackageManager.GET_META_DATA.toLong()))
        } else {
            @Suppress("DEPRECATION")
            packageManager.getApplicationInfo(activity.packageName, PackageManager.GET_META_DATA)
        }
        info.metaData ?: Bundle.EMPTY
    }

    /**
     * The ad id named `key` in the app's manifest, "" when it has none.
     *
     * Needed because the ids belong to a variant of the app (a store
     * build's are its own), and one native library serves every variant:
     * the manifest is the variant's. The app's build writes them there
     * from its facts (cargo-turbodot, [package.metadata.turbodot.android.ads]).
     */
    private fun manifestId(key: String): String = manifestEntries.getString(key) ?: ""

    // ---- Consent (UMP) --------------------------------------------------------

    /**
     * Asks for the user's consent where the law wants it: the consent form
     * shows only there. Answers `ads_consent_gathered`.
     *
     * debugGeography: "Disabled" for users; "Eea" / "RegulatedUsState" /
     * "Other" force that region's form on the listed test devices (hashed
     * ids, comma-separated) and forget the stored consent first, so the
     * form comes back at every start.
     */
    fun gatherConsent(debugGeography: String, testDeviceIds: String) {
        val activity = activity()
        activity.runOnUiThread {
            val consentInformation = UserMessagingPlatform.getConsentInformation(activity)
            val paramsBuilder = ConsentRequestParameters.Builder()
            val geography = when (debugGeography) {
                "Eea" -> ConsentDebugSettings.DebugGeography.DEBUG_GEOGRAPHY_EEA
                "RegulatedUsState" -> ConsentDebugSettings.DebugGeography.DEBUG_GEOGRAPHY_REGULATED_US_STATE
                "Other" -> ConsentDebugSettings.DebugGeography.DEBUG_GEOGRAPHY_OTHER
                else -> ConsentDebugSettings.DebugGeography.DEBUG_GEOGRAPHY_DISABLED
            }
            if (geography != ConsentDebugSettings.DebugGeography.DEBUG_GEOGRAPHY_DISABLED) {
                Log.w(TAG, "CONSENT DEBUG geography=$debugGeography: stored consent reset, form forced")
                consentInformation.reset()
                val debug = ConsentDebugSettings.Builder(activity).setDebugGeography(geography)
                testDeviceIds.split(',').map { it.trim() }.filter { it.isNotEmpty() }
                    .forEach { debug.addTestDeviceHashedId(it) }
                paramsBuilder.setConsentDebugSettings(debug.build())
            }
            val params = paramsBuilder.build()
            consentInformation.requestConsentInfoUpdate(
                activity,
                params,
                {
                    UserMessagingPlatform.loadAndShowConsentFormIfRequired(activity) { formError ->
                        completeConsent(consentInformation, formError?.message ?: "")
                    }
                },
                { requestError ->
                    // canRequestAds can still be true from an earlier start's
                    // stored consent: the answer says so, not only the error.
                    completeConsent(consentInformation, requestError.message)
                },
            )
        }
    }

    private fun completeConsent(consentInformation: ConsentInformation, errorIfAny: String) {
        services.emitSignal(
            "ads_consent_gathered",
            consentInformation.canRequestAds(),
            isPrivacyOptionsRequired(),
            errorIfAny,
        )
    }

    /** True where the user must be able to change their consent later (a settings row). */
    fun isPrivacyOptionsRequired(): Boolean =
        UserMessagingPlatform.getConsentInformation(activity()).privacyOptionsRequirementStatus ==
            ConsentInformation.PrivacyOptionsRequirementStatus.REQUIRED

    /** Shows the form where the user changes their consent. Answers `ads_privacy_options_closed`. */
    fun showPrivacyOptionsForm() {
        val activity = activity()
        activity.runOnUiThread {
            UserMessagingPlatform.showPrivacyOptionsForm(activity) { formError ->
                services.emitSignal("ads_privacy_options_closed", formError?.message ?: "")
            }
        }
    }

    // ---- SDK ------------------------------------------------------------------

    /** Starts the ads SDK with the app's AdMob id. Answers `ads_sdk_initialized`. */
    fun initializeSdk(testDeviceIdsCsv: String, isMuted: Boolean) {
        val activity = activity()
        val appId = manifestId(APP_ID_KEY)
        Thread {
            MobileAds.initialize(activity, InitializationConfig.Builder(appId).build()) {
                services.emitSignal("ads_sdk_initialized")
            }

            val testDeviceIds = testDeviceIdsCsv.split(',').filter { it.isNotBlank() }
            if (testDeviceIds.isNotEmpty()) {
                MobileAds.setRequestConfiguration(
                    RequestConfiguration.Builder().setTestDeviceIds(testDeviceIds).build())
            }
            if (isMuted) {
                MobileAds.setUserMutedApp(true)
            }
        }.start()
    }

    // ---- Banner ---------------------------------------------------------------

    // A window-sized layer holding the one AdView. A bare ViewGroup takes no
    // touches itself, so a touch outside the ad reaches the app.
    private var bannerContainer: FrameLayout? = null
    private var adView: AdView? = null
    private var bannerXDp = 0f
    private var bannerYDp = 0f
    private var isBannerVisible = false
    // Written from Rust's frame thread once the GPU driver is known, read on
    // the UI thread when a banner view is made or the flag changes.
    @Volatile private var isBannerSoftwareDraw = false

    private fun densityOf(activity: Activity): Float = activity.resources.displayMetrics.density

    /** Height in dp of an anchored banner `widthDp` wide, in the screen's current turn. */
    fun bannerHeightDp(widthDp: Float): Float {
        val adSize = AdSize.getCurrentOrientationAnchoredAdaptiveBannerAdSize(
            activity(), widthDp.toInt())
        return adSize.height.toFloat()
    }

    /**
     * Loads a banner `widthDp` wide from the app's banner unit. Answers
     * `ads_banner_loaded` or `ads_banner_load_failed`.
     */
    fun loadBanner(widthDp: Float) {
        val activity = activity()
        val adUnitId = manifestId(BANNER_UNIT_KEY)
        if (adUnitId.isEmpty()) {
            Log.w(TAG, "no banner unit in the app's manifest ($BANNER_UNIT_KEY)")
            services.emitSignal("ads_banner_load_failed", "no banner unit in the app's manifest ($BANNER_UNIT_KEY)")
            return
        }
        activity.runOnUiThread {
            destroyBannerOnUiThread() // an adaptive size is per request: a new width needs a new view

            var container = bannerContainer
            if (container == null) {
                container = FrameLayout(activity)
                activity.addContentView(container, ViewGroup.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
                bannerContainer = container
            }

            val view = AdView(activity)
            adView = view
            applyBannerDrawModeOnUiThread(view)
            container.addView(view, bannerLayoutParams(activity))
            applyBannerVisibilityOnUiThread()

            val adSize = AdSize.getCurrentOrientationAnchoredAdaptiveBannerAdSize(
                activity, widthDp.toInt())
            view.loadAd(
                BannerAdRequest.Builder(adUnitId, adSize).build(),
                object : AdLoadCallback<BannerAd> {
                    override fun onAdLoaded(ad: BannerAd) {
                        Log.d(TAG, "banner loaded")
                        services.emitSignal("ads_banner_loaded")
                    }

                    override fun onAdFailedToLoad(adError: LoadAdError) {
                        Log.w(TAG, "banner failed to load: $adError")
                        services.emitSignal("ads_banner_load_failed", adError.toString())
                    }
                },
            )
        }
    }

    private fun bannerLayoutParams(activity: Activity): FrameLayout.LayoutParams {
        val density = densityOf(activity)
        val lp = FrameLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT)
        lp.leftMargin = (bannerXDp * density).toInt()
        lp.topMargin = (bannerYDp * density).toInt()
        return lp
    }

    /** Puts the banner's top left corner at (`xDp`, `yDp`) from the window's. */
    fun setBannerPositionDp(xDp: Float, yDp: Float) {
        bannerXDp = xDp
        bannerYDp = yDp
        val activity = activity()
        activity.runOnUiThread {
            val view = adView ?: return@runOnUiThread
            view.layoutParams = bannerLayoutParams(activity)
        }
    }

    fun showBanner() {
        isBannerVisible = true
        activity().runOnUiThread { applyBannerVisibilityOnUiThread() }
    }

    fun hideBanner() {
        isBannerVisible = false
        activity().runOnUiThread { applyBannerVisibilityOnUiThread() }
    }

    private fun applyBannerVisibilityOnUiThread() {
        adView?.visibility = if (isBannerVisible) View.VISIBLE else View.GONE
    }

    /**
     * Whether the banner draws in software: the view tree draws it into a
     * bitmap on the UI thread, so its WebView never runs GL on the render
     * thread. Applies to the banner on screen and to every one made after.
     *
     * Needed on a GPU driver that takes the window buffer inside
     * eglMakeCurrent (PowerVR on GL): there the app's present can hold
     * Android's EGL lock while the WebView's GPU thread needs it, the
     * render thread waits for that GPU thread, the UI thread waits for the
     * render thread, and the phone shows "app isn't responding" (seen on
     * a Galaxy A04e).
     */
    fun setBannerSoftwareDraw(isSoftware: Boolean) {
        isBannerSoftwareDraw = isSoftware
        activity().runOnUiThread { adView?.let { applyBannerDrawModeOnUiThread(it) } }
    }

    private fun applyBannerDrawModeOnUiThread(view: View) {
        view.setLayerType(if (isBannerSoftwareDraw) View.LAYER_TYPE_SOFTWARE else View.LAYER_TYPE_NONE, null)
    }

    fun destroyBanner() {
        activity().runOnUiThread { destroyBannerOnUiThread() }
    }

    private fun destroyBannerOnUiThread() {
        val view = adView ?: return
        adView = null
        view.destroy()
        bannerContainer?.removeView(view)
    }

    // ---- Full-screen ad (the SDK's interstitial) ------------------------------

    @Volatile private var fullScreenAd: InterstitialAd? = null

    /**
     * Loads a full-screen ad from the app's full-screen unit. Answers
     * `ads_full_screen_ad_loaded` or `ads_full_screen_ad_load_failed`.
     */
    fun loadFullScreenAd() {
        val adUnitId = manifestId(FULL_SCREEN_UNIT_KEY)
        if (adUnitId.isEmpty()) {
            Log.w(TAG, "no full-screen unit in the app's manifest ($FULL_SCREEN_UNIT_KEY)")
            services.emitSignal("ads_full_screen_ad_load_failed", "no full-screen unit in the app's manifest ($FULL_SCREEN_UNIT_KEY)")
            return
        }
        InterstitialAd.load(
            AdRequest.Builder(adUnitId).build(),
            object : AdLoadCallback<InterstitialAd> {
                override fun onAdLoaded(ad: InterstitialAd) {
                    Log.d(TAG, "full-screen ad loaded")
                    fullScreenAd = ad
                    services.emitSignal("ads_full_screen_ad_loaded")
                }

                override fun onAdFailedToLoad(adError: LoadAdError) {
                    Log.w(TAG, "full-screen ad failed to load: $adError")
                    fullScreenAd = null
                    services.emitSignal("ads_full_screen_ad_load_failed", adError.toString())
                }
            },
        )
    }

    fun isFullScreenAdLoaded(): Boolean = fullScreenAd != null

    /**
     * Shows the loaded full-screen ad. Answers `ads_full_screen_ad_closed`
     * once it is gone, also when it failed to show: whatever waits for it
     * (a share after a save) goes on either way.
     */
    fun showFullScreenAd() {
        val activity = activity()
        activity.runOnUiThread {
            val ad = fullScreenAd ?: return@runOnUiThread
            ad.adEventCallback = object : InterstitialAdEventCallback {
                override fun onAdDismissedFullScreenContent() {
                    // An ad shows once (the SDK's rule).
                    fullScreenAd = null
                    services.emitSignal("ads_full_screen_ad_closed")
                }

                override fun onAdFailedToShowFullScreenContent(
                    fullScreenContentError: FullScreenContentError
                ) {
                    Log.w(TAG, "full-screen ad failed to show: $fullScreenContentError")
                    fullScreenAd = null
                    services.emitSignal("ads_full_screen_ad_closed")
                }
            }
            ad.show(activity)
        }
    }
}
