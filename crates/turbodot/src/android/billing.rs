//! TurboDot's billing part on Android: the calls into its Java
//! (`Billing.kt` of `android-billing/`), a library of its own in the app's
//! Android project.

use std::sync::Arc;

use jni::{jni_sig, jni_str};

use super::{Android, JavaArg};

/// The billing part's Java class: what `PlatformServices.part` makes.
const PART: &str = "com.nokola.turbodot.billing.Billing";

/// One-time purchases in Google Play, over Play Billing. The answers come
/// as [`PurchaseEvent`](crate::PurchaseEvent)s, at a frame.
///
/// Needed by an app that sells something: the store is Java, and its
/// purchase sheet lies over the app.
///
/// Gotcha: when the app's Android project has no billing library, every
/// call does nothing and answers nothing (logged once).
pub struct Billing {
    android: Arc<Android>,
}

impl Billing {
    /// The billing part over `android`'s bridge. Its Java object is made
    /// at the first call.
    pub fn new(android: Arc<Android>) -> Billing {
        Billing { android }
    }

    /// Connects to the store, once at the start, for the products
    /// `product_ids` (as the store lists them). Then every product the
    /// user owns is answered as `PurchaseEvent::Purchased`: the restore.
    /// A lost connection comes back on its own.
    pub fn connect(&self, product_ids: &[&str]) {
        let ids: String = product_ids.join(",");
        self.android.call_part_void(PART, jni_str!("connect"), &jni_sig!("(Ljava/lang/String;)V"), &[JavaArg::Str(&ids)]);
    }

    /// True when the store is connected and has `product_id` to sell.
    pub fn is_ready(&self, product_id: &str) -> bool {
        self.android.call_part_bool(PART, jni_str!("isReady"), &jni_sig!("(Ljava/lang/String;)Z"), &[JavaArg::Str(product_id)]).unwrap_or(false)
    }

    /// Opens the store's purchase sheet for `product_id`. Answers
    /// `PurchaseEvent::Purchased` or `PurchaseEvent::PurchaseFailed`.
    pub fn start_purchase(&self, product_id: &str) {
        self.android.call_part_void(PART, jni_str!("startPurchase"), &jni_sig!("(Ljava/lang/String;)V"), &[JavaArg::Str(product_id)]);
    }
}
