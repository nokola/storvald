package com.nokola.turbodot

/**
 * The bridge between Kotlin and Rust: signals out to Rust, and the objects
 * Rust calls.
 *
 * Outbound (Kotlin → Rust): [emit]. Signals travel as (name, stringified
 * args); the typed shapes live in the Rust parser (`PlatformEvent::parse`)
 * — keep the two in sync. Rust queues each signal into its frame loop, so
 * the call is safe from any thread.
 *
 * Inbound (Rust → Kotlin): Rust fetches [plugin] (set by TurboDotActivity
 * in onCreate) and calls the plugin's methods over JNI.
 *
 * A signal may fire before Rust has registered nativeEmit: the plugin
 * lives from onCreate, while registration runs a moment later on
 * android_main's own thread. Those early signals wait in [pending] until
 * Rust calls [onNativeReady] right after RegisterNatives.
 */
object RustBridge {
    /** The one plugin instance; null only before TurboDotActivity.onCreate. */
    @JvmStatic
    var plugin: PlatformServices? = null

    /** The activity, for the bridge's own calls (the clipboard); set by
     *  TurboDotActivity.onCreate next to [plugin]. */
    @JvmStatic
    var activity: android.app.Activity? = null

    /** Puts [text] on the system clipboard (a field's cut/copy). */
    @JvmStatic
    fun clipboardSet(text: String) {
        val a = activity ?: return
        val cm = a.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
        cm.setPrimaryClip(android.content.ClipData.newPlainText("text", text))
    }

    /** The system clipboard's text, "" when empty or non-text. Android
     *  10+ only lets the focused app read — a paste is a user action in
     *  the focused app, so that always holds here. */
    @JvmStatic
    fun clipboardGet(): String {
        val a = activity ?: return ""
        val cm = a.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
        val clip = cm.primaryClip ?: return ""
        if (clip.itemCount == 0) return ""
        return clip.getItemAt(0).coerceToText(a)?.toString() ?: ""
    }

    /** Paints one emoji cluster [text] at [px] pixels with Android's own
     *  text stack, so a text box shows exactly the keyboard's emoji on
     *  every Android version and phone maker (the Rust rasterizer reads
     *  no COLRv1 font, Android 13+'s format).
     *  Returns `[width, height, left, top, ARGB...]` — the ink box and
     *  where it sits against the pen (left of it, above the baseline),
     *  then the pixels straight (not premultiplied), row by row — or
     *  null when nothing draws. Called from Rust's frame thread once per
     *  new (cluster, size); the engine keeps the result in its atlas. */
    @JvmStatic
    fun renderEmoji(text: String, px: Float): IntArray? {
        if (text.isEmpty() || px <= 0f) return null
        val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG or android.graphics.Paint.SUBPIXEL_TEXT_FLAG)
        paint.textSize = px
        val bounds = android.graphics.Rect()
        paint.getTextBounds(text, 0, text.length, bounds)
        // One pixel of slack on every side: getTextBounds is the glyph's
        // outline box; antialiased edges and bitmap strikes hang out of it.
        bounds.inset(-1, -1)
        val w = bounds.width()
        val h = bounds.height()
        // Capped at the atlas's own largest side (the engine grows to 4096
        // and no further); a bake asks for sizes in the low hundreds.
        if (w <= 0 || h <= 0 || w > 2048 || h > 2048) return null
        val bitmap = android.graphics.Bitmap.createBitmap(w, h, android.graphics.Bitmap.Config.ARGB_8888)
        val canvas = android.graphics.Canvas(bitmap)
        canvas.drawText(text, -bounds.left.toFloat(), -bounds.top.toFloat(), paint)
        val out = IntArray(4 + w * h)
        out[0] = w
        out[1] = h
        out[2] = bounds.left
        out[3] = -bounds.top
        bitmap.getPixels(out, 4, w, 0, 0, w, h)
        bitmap.recycle()
        return out
    }

    private val pending = ArrayDeque<Pair<String, Array<String>>>()
    private var nativeReady = false

    @JvmStatic
    fun emit(name: String, args: Array<String>) {
        synchronized(pending) {
            if (!nativeReady) {
                pending.add(name to args)
                return
            }
        }
        nativeEmit(name, args)
        IdleWait.noteSignalQueued()
    }

    /** Called FROM Rust (over JNI) right after it registers [nativeEmit]:
     *  flushes every signal that fired during the registration window. */
    @JvmStatic
    fun onNativeReady() {
        val queued: List<Pair<String, Array<String>>>
        synchronized(pending) {
            nativeReady = true
            queued = pending.toList()
            pending.clear()
        }
        for ((name, args) in queued) nativeEmit(name, args)
    }

    /** Registered by Rust with RegisterNatives. */
    @JvmStatic
    private external fun nativeEmit(name: String, args: Array<String>)
}
