package com.nokola.turbodot.billing

import android.util.Log
import com.android.billingclient.api.AcknowledgePurchaseParams
import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClientStateListener
import com.android.billingclient.api.BillingFlowParams
import com.android.billingclient.api.BillingResult
import com.android.billingclient.api.PendingPurchasesParams
import com.android.billingclient.api.ProductDetails
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.PurchasesUpdatedListener
import com.android.billingclient.api.QueryProductDetailsParams
import com.android.billingclient.api.QueryPurchasesParams
import com.nokola.turbodot.PlatformServices
import java.util.concurrent.ConcurrentHashMap

/**
 * An app's one-time purchases in Google Play (an ad-free version, a level
 * pack), over Play Billing. Rust calls it by name (turbodot's
 * `android::Billing`), and hears its answers as signals (turbodot's
 * `PurchaseEvent::parse` reads them).
 *
 * Needed as a library of its own: an app's Android project holds it only
 * when the app turns TurboDot's `billing` feature on. TurboDot makes it at
 * its first call (PlatformServices.part).
 *
 * The owned-purchases query at each connect IS the restore: a product the
 * user bought earlier, on this phone or another, is answered as purchased
 * with no user action. The store's callbacks come on its own threads.
 */
class Billing(private val services: PlatformServices) {
    companion object {
        private const val TAG = "TurboDotBilling"
    }

    @Volatile private var productIds: List<String> = emptyList()
    @Volatile private var billingClient: BillingClient? = null
    private val productDetails = ConcurrentHashMap<String, ProductDetails>()
    @Volatile private var isConnected = false

    private fun emitFailed(productId: String, reason: String, isCanceledByUser: Boolean) =
        services.emitSignal("billing_purchase_failed", productId, reason, isCanceledByUser)

    // The store answers a purchase flow here, with no product: the product
    // is the one the flow was started for.
    @Volatile private var productInFlow = ""

    private val purchasesUpdatedListener = PurchasesUpdatedListener { result, purchases ->
        when (result.responseCode) {
            BillingClient.BillingResponseCode.OK ->
                purchases?.forEach { handlePurchase(it) }
            BillingClient.BillingResponseCode.USER_CANCELED ->
                emitFailed(productInFlow, "UserCanceled", isCanceledByUser = true)
            BillingClient.BillingResponseCode.ITEM_ALREADY_OWNED ->
                // The store says the user owns it, and the app lost that (a
                // reinstall race): the owned query answers it as purchased,
                // as at a start, in place of an error for a paid product.
                queryOwnedPurchases()
            else ->
                emitFailed(productInFlow, reasonName(result.responseCode), isCanceledByUser = false)
        }
    }

    /**
     * Connects to the store once at the start, for the products
     * `productIdsCsv` (comma-separated ids as Play lists them). The store
     * connection comes back on its own when lost; each connect fetches the
     * products again and asks for the owned purchases, which also retries
     * a failed acknowledge.
     */
    fun connect(productIdsCsv: String) {
        productIds = productIdsCsv.split(',').map { it.trim() }.filter { it.isNotEmpty() }
        val client = BillingClient.newBuilder(services.requireActivity())
            .setListener(purchasesUpdatedListener)
            .enablePendingPurchases(
                PendingPurchasesParams.newBuilder().enableOneTimeProducts().build())
            .enableAutoServiceReconnection()
            .build()
        billingClient = client
        client.startConnection(object : BillingClientStateListener {
            override fun onBillingSetupFinished(result: BillingResult) {
                if (result.responseCode != BillingClient.BillingResponseCode.OK) {
                    Log.w(TAG, "setup failed: ${result.responseCode} ${result.debugMessage}")
                    return
                }
                Log.i(TAG, "connected")
                isConnected = true
                queryProducts()
                queryOwnedPurchases()
            }

            override fun onBillingServiceDisconnected() {
                isConnected = false // the automatic reconnection runs the setup again
            }
        })
    }

    /** True when the store is connected and has the product `productId` to sell. */
    fun isReady(productId: String): Boolean = isConnected && productDetails.containsKey(productId)

    /** Starts the store's purchase flow for `productId`. Answers `billing_purchased` or `billing_purchase_failed`. */
    fun startPurchase(productId: String) {
        val activity = services.requireActivity()
        val client = billingClient
        val details = productDetails[productId]
        if (client == null || !isConnected) {
            emitFailed(productId, "PurchasingUnavailable", isCanceledByUser = false)
            return
        }
        if (details == null) {
            emitFailed(productId, "ProductUnavailable", isCanceledByUser = false)
            return
        }

        productInFlow = productId
        activity.runOnUiThread {
            val params = BillingFlowParams.newBuilder()
                .setProductDetailsParamsList(listOf(
                    BillingFlowParams.ProductDetailsParams.newBuilder()
                        .setProductDetails(details)
                        .build()))
                .build()
            val result = client.launchBillingFlow(activity, params)
            if (result.responseCode != BillingClient.BillingResponseCode.OK) {
                emitFailed(productId, reasonName(result.responseCode), isCanceledByUser = false)
            }
        }
    }

    private fun queryProducts() {
        if (productIds.isEmpty()) {
            return
        }
        val params = QueryProductDetailsParams.newBuilder()
            .setProductList(productIds.map {
                QueryProductDetailsParams.Product.newBuilder()
                    .setProductId(it)
                    .setProductType(BillingClient.ProductType.INAPP)
                    .build()
            })
            .build()
        billingClient?.queryProductDetailsAsync(params) { result, detailsResult ->
            if (result.responseCode != BillingClient.BillingResponseCode.OK) {
                Log.w(TAG, "product query failed: ${result.debugMessage}")
                return@queryProductDetailsAsync
            }
            detailsResult.productDetailsList.forEach { productDetails[it.productId] = it }
            productIds.filter { !productDetails.containsKey(it) }
                .forEach { Log.w(TAG, "product not in the Play listing: $it") }
        }
    }

    private fun queryOwnedPurchases() {
        billingClient?.queryPurchasesAsync(
            QueryPurchasesParams.newBuilder()
                .setProductType(BillingClient.ProductType.INAPP)
                .build()) { result, purchases ->
            if (result.responseCode == BillingClient.BillingResponseCode.OK) {
                purchases.forEach { handlePurchase(it) }
            }
        }
    }

    private fun handlePurchase(purchase: Purchase) {
        val bought = purchase.products.filter { it in productIds }
        if (bought.isEmpty()) {
            return
        }

        when (purchase.purchaseState) {
            Purchase.PurchaseState.PURCHASED -> {
                // Granted before the acknowledge: Play refunds a purchase
                // left unacknowledged for 3 days, so a lost acknowledge
                // would take the user's paid product back. A failed
                // acknowledge retries at every connect, as the owned query
                // finds the purchase again.
                bought.forEach { services.emitSignal("billing_purchased", it) }
                if (!purchase.isAcknowledged) {
                    billingClient?.acknowledgePurchase(
                        AcknowledgePurchaseParams.newBuilder()
                            .setPurchaseToken(purchase.purchaseToken)
                            .build()) { ackResult ->
                        if (ackResult.responseCode != BillingClient.BillingResponseCode.OK) {
                            Log.w(TAG, "acknowledge failed (retries at the next connect): ${ackResult.debugMessage}")
                        }
                    }
                }
            }
            Purchase.PurchaseState.PENDING ->
                // A slow payment method: nothing granted yet. The listener
                // hears it again when it completes, or the next connect's
                // owned query finds it.
                Log.i(TAG, "purchase pending")
            else -> {}
        }
    }

    /** Short names for a failure's reason (an app shows "Reason: X"). */
    private fun reasonName(code: Int): String = when (code) {
        BillingClient.BillingResponseCode.SERVICE_DISCONNECTED -> "ServiceDisconnected"
        BillingClient.BillingResponseCode.SERVICE_UNAVAILABLE -> "ServiceUnavailable"
        BillingClient.BillingResponseCode.BILLING_UNAVAILABLE -> "BillingUnavailable"
        BillingClient.BillingResponseCode.ITEM_UNAVAILABLE -> "ItemUnavailable"
        BillingClient.BillingResponseCode.DEVELOPER_ERROR -> "DeveloperError"
        BillingClient.BillingResponseCode.ITEM_ALREADY_OWNED -> "ItemAlreadyOwned"
        BillingClient.BillingResponseCode.ITEM_NOT_OWNED -> "ItemNotOwned"
        BillingClient.BillingResponseCode.NETWORK_ERROR -> "NetworkError"
        BillingClient.BillingResponseCode.FEATURE_NOT_SUPPORTED -> "FeatureNotSupported"
        else -> "Error"
    }
}
