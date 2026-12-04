//! One-time purchases (an ad-free version, a level pack): what the store
//! answers. On Android the store is Google Play, through TurboDot's
//! billing part (`android::Billing`).
//!
//! The answers are plain data, built with or without the Cargo feature
//! `billing`; the feature adds the Android part, and with it the billing
//! library in the app's Android project.

/// An answer of the store (`android::Billing`): a product bought, or a
/// purchase that did not go through.
///
/// The app hears each one at a frame (the loop's hooks). A purchase made
/// earlier, on this device or another, is answered as `Purchased` again
/// at each start, with no user action: that is the restore. An app grants
/// it each time, so a second answer for one product changes nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PurchaseEvent {
    /// The user owns `product_id`: a new purchase, or one found at a start.
    Purchased {
        /// The product's id, as the store lists it.
        product_id: String,
    },
    /// A purchase of `product_id` did not go through.
    PurchaseFailed {
        /// The product's id, as the store lists it.
        product_id: String,
        /// A short name of the store's reason (`ServiceUnavailable`), for
        /// a message the app shows.
        reason: String,
        /// True when the user backed out: an app says nothing then.
        is_canceled_by_user: bool,
    },
}

#[cfg(feature = "window")]
impl PurchaseEvent {
    /// The billing part's signal `name` (`Billing.kt`), its args re-typed.
    ///
    /// Returns `None` for a name the billing part does not send, or args
    /// not in its shape.
    pub fn parse(name: &str, args: &[String]) -> Option<PurchaseEvent> {
        let a = crate::android::SignalArgs(args);
        Some(match name {
            "billing_purchased" => PurchaseEvent::Purchased { product_id: a.string(0)? },
            "billing_purchase_failed" => PurchaseEvent::PurchaseFailed { product_id: a.string(0)?, reason: a.string(1)?, is_canceled_by_user: a.boolean(2)? },
            _ => return None,
        })
    }
}

#[cfg(all(test, feature = "window"))]
mod tests {
    use super::*;

    fn args(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn each_signal_of_the_billing_part_parses_and_a_bad_one_is_none() {
        assert_eq!(PurchaseEvent::parse("billing_purchased", &args(&["no_ads"])), Some(PurchaseEvent::Purchased { product_id: "no_ads".to_string() }));
        assert_eq!(PurchaseEvent::parse("billing_purchase_failed", &args(&["no_ads", "UserCanceled", "true"])), Some(PurchaseEvent::PurchaseFailed { product_id: "no_ads".to_string(), reason: "UserCanceled".to_string(), is_canceled_by_user: true }));
        assert_eq!(PurchaseEvent::parse("billing_purchase_failed", &args(&["no_ads", "UserCanceled"])), None, "a missing arg");
        assert_eq!(PurchaseEvent::parse("billing_purchased", &[]), None, "no product");
        assert_eq!(PurchaseEvent::parse("ads_banner_loaded", &[]), None, "an ad's name is not billing's");
    }
}
