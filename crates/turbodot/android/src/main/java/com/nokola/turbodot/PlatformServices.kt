package com.nokola.turbodot

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ContentValues
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.ExifInterface
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.util.Log
import android.view.WindowManager
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import java.io.File
import java.io.IOException
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * The app's OS-side services, called from Rust over JNI by name: gallery
 * save via MediaStore, Save As, the photo picker and the camera, share, the
 * store page, links, permissions, the rotation lock, a picture shared in,
 * and a big photo read at a smaller size (a huge photo never reaches the
 * app's memory whole).
 *
 * All completion signals may fire from worker threads — RustBridge.emit
 * queues into the Rust frame loop. Empty path in a completion signal =
 * canceled/failed.
 *
 * Open, so an app can add calls of its own in a subclass
 * (TurboDotActivity.createPlatformServices). A part an app turns on (ads,
 * billing) is a library of its own, reached through [part].
 */
open class PlatformServices(private val activity: Activity) {

    companion object {
        private const val REQ_SAVE_DOCUMENT = 4103
        private const val REQ_PERMISSION = 4104

        // A gallery pick's and a camera shot's request codes. The photo goes
        // to the page that asked for it, which the Rust side knows, also
        // after Android ended the app while the gallery or the camera was
        // open (the pages come back then).
        private const val REQ_SELECT_IMAGE = 4200
        private const val REQ_CAPTURE_CAMERA = 4300
        /** `getSharedImageIfAny`'s answer when the shared image cannot be
         *  read (the Rust side reads the same word, keep in sync). */
        private const val SHARED_IMAGE_UNREADABLE = "unreadable"

        // PlatformResult values, keep in sync with the Rust side's PlatformResult.
        private const val RESULT_OK = 0
        private const val RESULT_CANCELED = 1
        private const val RESULT_FAILED = 2

        // Save As staging: the OS may kill the process while its document
        // picker is up, so the image bytes and the name/mime live as files
        // until the write completes.
        private const val SAVE_AS_DATA_FILE = "turbodot_save_as_data.img"
        private const val SAVE_AS_META_FILE = "turbodot_save_as_meta.txt"

        // Last completion (save/select/camera), kept on disk until the Rust
        // side acknowledges it — replayed on next boot when the process died
        // between the picker returning and Rust seeing the signal.
        private const val PENDING_COMPLETION_FILE = "turbodot_pending_completion.txt"

        // Where the camera app is writing its photo. On disk, not only in the
        // field below: the OS camera kills a big app's process while it is
        // open (S24, lmkd "camkillboostmode", 2026-10-31), the photo then lands
        // in a fresh process that had forgotten the path, and the user saw the
        // old image stay after pressing OK. Written before the camera starts,
        // read back and deleted when its result arrives.
        private const val CAMERA_PATH_FILE = "turbodot_camera_path.txt"

        private const val TAG = "TurboDot"
    }

    private var pendingCameraPath: String? = null

    // The signal names and argument shapes live in the Rust parser
    // (`PlatformEvent::parse`, a part's own parse) — the authoritative
    // list; args are stringified here and re-typed there. Public for the
    // parts' libraries ([part]).
    fun emitSignal(name: String, vararg args: Any) =
        RustBridge.emit(name, args.map { it.toString() }.toTypedArray())

    /** The parts' objects ([part]) by class name; null for a class the app does not have. */
    private val parts = HashMap<String, Any?>()

    /**
     * A part's object: the class [className] (`com.nokola.turbodot.ads.Ads`)
     * of a TurboDot library an app turns on, made at its first call with
     * these services.
     *
     * Needed so the engine reaches a part's Java with no line of the app's:
     * the part's library is in the app's Android project only when the app
     * turns the part on, and Rust calls the part's methods by name on the
     * object this returns.
     *
     * Returns null when the app's Android project does not have the part's
     * library (logged once).
     */
    @Synchronized
    fun part(className: String): Any? = parts.getOrPut(className) {
        try {
            Class.forName(className).getConstructor(PlatformServices::class.java).newInstance(this)
        } catch (e: ReflectiveOperationException) {
            Log.w(TAG, "no part $className in this app: $e")
            null
        }
    }

    private fun fileProviderUri(file: File): Uri {
        val activity = requireActivity()
        return FileProvider.getUriForFile(
            activity, activity.packageName + ".turbodot.fileprovider", file)
    }

    // The activity the services act on (TurboDotActivity makes them in
    // onCreate); never null. Public for the parts' libraries ([part]).
    fun requireActivity(): Activity = activity

    // ---- System ---------------------------------------------------------------

    fun getSdkInt(): Int = Build.VERSION.SDK_INT

    /**
     * The orientation the activity ASKED for (ActivityInfo.SCREEN_ORIENTATION_*):
     * the SET value, never the live rotation. Read once.
     */
    fun getRequestedOrientation(): Int = requireActivity().requestedOrientation

    /**
     * Whether the person asked Android for no animations: "Remove
     * animations" in the accessibility settings, which sets the animator
     * scale to 0.
     */
    fun isLessMotionAsked(): Boolean =
        android.provider.Settings.Global.getFloat(requireActivity().contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f

    // ---- Orientation lock -------------------------------------------------------

    // The requestedOrientation the activity had before a lock, so unlock restores
    // exactly what the manifest configured (fullSensor). Null = not locked.
    private var requestedOrientationBeforeLock: Int? = null

    /**
     * Freezes the screen in the rotation currently on screen, for example
     * while a finger draws.
     *
     * Needed because the lock must keep the EXACT current variant including
     * reverse-landscape: naming an orientation instead rotated the screen 180
     * degrees the moment a stroke started whenever the guessed variant was
     * the mirror of the real one (the orientation Android reports is the SET
     * one, so the live variant cannot be named). SCREEN_ORIENTATION_LOCKED
     * locks whatever rotation is live with no variant named at all.
     */
    fun lockOrientation(isLocked: Boolean) {
        // The idle block's rotation listener is pointless while locked (the
        // screen cannot rotate), and off it saves power.
        IdleWait.orientationLocked = isLocked
        val activity = requireActivity()
        activity.runOnUiThread {
            if (isLocked) {
                if (requestedOrientationBeforeLock == null) {
                    requestedOrientationBeforeLock = activity.requestedOrientation
                }
                activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_LOCKED
            } else {
                // FULL_USER, not FULL_SENSOR: the unlock fallback honors the
                // phone's rotation toggle, as fullUser in the manifest does —
                // FULL_SENSOR would ignore the user's auto-rotate setting
                // whenever the pre-lock value was unknown.
                activity.requestedOrientation = requestedOrientationBeforeLock
                    ?: ActivityInfo.SCREEN_ORIENTATION_FULL_USER
                requestedOrientationBeforeLock = null
            }
            // The crossfade is re-applied on every requestedOrientation write
            // while it is armed — the OS can reset window attributes on an
            // orientation request.
            if (disableRotationAnimation) {
                applyRotationAnimation(WindowManager.LayoutParams.ROTATION_ANIMATION_CROSSFADE)
            }
        }
    }

    // ---- Rotation animation (crossfade while image rotation is locked) ----------

    // The rotationAnimation the window had before the swap; -1 = not swapped.
    private var savedRotationAnimation = -1
    private var disableRotationAnimation = false

    /**
     * Swaps the OS rotate animation for ROTATION_ANIMATION_CROSSFADE while an
     * app keeps its picture glued to the device body (a rotate then keeps
     * every pixel where it was, and the OS's rotating animation would
     * visibly swing a picture that never moves), restoring the saved
     * animation on re-enable. Window attributes only change on the UI thread
     * (the view-owner rule), same as lockOrientation above.
     */
    fun setRotationCrossfade(isOn: Boolean) {
        val activity = requireActivity()
        activity.runOnUiThread {
            disableRotationAnimation = isOn
            if (!isOn) {
                if (savedRotationAnimation != -1) {
                    applyRotationAnimation(savedRotationAnimation)
                    savedRotationAnimation = -1
                }
            } else {
                if (savedRotationAnimation == -1) {
                    savedRotationAnimation = activity.window.attributes.rotationAnimation
                }
                applyRotationAnimation(WindowManager.LayoutParams.ROTATION_ANIMATION_CROSSFADE)
            }
        }
    }

    /** UI thread only (callers above are inside runOnUiThread). */
    private fun applyRotationAnimation(rotationAnimation: Int) {
        val win = requireActivity().window
        val params = win.attributes
        params.rotationAnimation = rotationAnimation
        win.setAttributes(params)
    }

    // ---- Gallery save (MediaStore) ---------------------------------------------

    /** Async; completion via save_image_completed. Saves under Pictures/<albumName>. */
    fun saveImageToGallery(displayName: String, mimeType: String, albumName: String, bytes: ByteArray) {
        Thread {
            try {
                val resolver = requireActivity().contentResolver
                val values = ContentValues().apply {
                    put(MediaStore.Images.Media.DISPLAY_NAME, displayName)
                    put(MediaStore.Images.Media.MIME_TYPE, mimeType)
                    if (Build.VERSION.SDK_INT >= 29) {
                        put(MediaStore.Images.Media.RELATIVE_PATH,
                            Environment.DIRECTORY_PICTURES + "/" + albumName)
                        put(MediaStore.Images.Media.IS_PENDING, 1)
                    }
                }
                val collection = MediaStore.Images.Media.EXTERNAL_CONTENT_URI
                val uri = resolver.insert(collection, values)
                    ?: throw IOException("MediaStore insert returned null")
                resolver.openOutputStream(uri)?.use { it.write(bytes) }
                    ?: throw IOException("cannot open MediaStore output stream")
                if (Build.VERSION.SDK_INT >= 29) {
                    values.clear()
                    values.put(MediaStore.Images.Media.IS_PENDING, 0)
                    resolver.update(uri, values, null, null)
                }
                // Insert IS the scan on the MediaStore path — no extra broadcast needed.
                completeSave(RESULT_OK, uri.toString(), "")
            } catch (e: Exception) {
                completeSave(RESULT_FAILED, "", e.message ?: e.javaClass.simpleName)
            }
        }.start()
    }

    /** Delete a MediaStore item this app inserted (its owner needs no permission).
     *  Used by the device selftest to remove its gallery round-trip image. */
    fun deleteMediaUri(uriString: String): Boolean = try {
        requireActivity().contentResolver.delete(Uri.parse(uriString), null, null) > 0
    } catch (e: Exception) {
        false
    }

    /** Read back the bytes of a MediaStore/SAF item (empty array on failure).
     *  Used by the device selftest to decode its gallery round-trip saves —
     *  a gallery save completes with a content uri, which Rust cannot open. */
    fun readMediaUri(uriString: String): ByteArray = try {
        requireActivity().contentResolver.openInputStream(Uri.parse(uriString))
            ?.use { it.readBytes() } ?: ByteArray(0)
    } catch (e: Exception) {
        ByteArray(0)
    }

    // ---- Save As (Storage Access Framework) --------------------------------------

    /**
     * "Choose where to save": Android's document picker, then the write.
     * Async; completion via save_image_completed with the document uri as the path.
     *
     * The bytes are staged to a file BEFORE the picker launches: the OS may kill
     * this process while the picker is up, and the redelivered activity result then
     * lands in a fresh process whose in-memory byte[] is gone — the staged file is
     * what gets written in that case.
     */
    fun saveImageToChosenPlace(displayName: String, mimeType: String, bytes: ByteArray) {
        val activity = requireActivity()
        try {
            File(activity.filesDir, SAVE_AS_DATA_FILE).writeBytes(bytes)
            File(activity.filesDir, SAVE_AS_META_FILE).writeText("$displayName\n$mimeType")
        } catch (e: Exception) {
            completeSave(RESULT_FAILED, "", e.message ?: "cannot stage image data")
            return
        }
        activity.runOnUiThread {
            try {
                val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = mimeType
                    putExtra(Intent.EXTRA_TITLE, displayName)
                    // Local targets only: writes to Google Drive half-failed,
                    // leaving 0-byte files.
                    putExtra(Intent.EXTRA_LOCAL_ONLY, true)
                }
                activity.startActivityForResult(intent, REQ_SAVE_DOCUMENT)
            } catch (e: Exception) {
                clearSaveAsStaging()
                completeSave(RESULT_FAILED, "", e.message ?: "no document picker")
            }
        }
    }

    private fun clearSaveAsStaging() {
        try {
            val activity = requireActivity()
            File(activity.filesDir, SAVE_AS_DATA_FILE).delete()
            File(activity.filesDir, SAVE_AS_META_FILE).delete()
        } catch (ignored: Exception) {
        }
    }

    // ---- Completion stash (kill recovery) ----------------------------------------
    // Every completion is written here BEFORE its signal fires and deleted when the
    // Rust side acknowledges. If the process died while an OS picker was up, the
    // fresh process finishes the flow, but its signal fires before Rust has
    // registered — the stash is how Rust learns about it on the next boot.

    private fun stashCompletion(kind: String, fields: List<String>) {
        try {
            val text = (listOf(kind) + fields).joinToString("\n") { it.replace('\n', ' ') }
            File(requireActivity().filesDir, PENDING_COMPLETION_FILE).writeText(text)
        } catch (ignored: Exception) {
        }
    }

    private fun completeSave(result: Int, path: String, error: String) {
        stashCompletion("SAVE", listOf(result.toString(), path, error))
        emitSignal("save_image_completed", result, path, error)
    }

    private fun completeSelect(path: String, exifDegrees: Int) {
        if (path != "") {
            stashCompletion("SELECT", listOf(path, exifDegrees.toString()))
        }
        emitSignal("select_image_completed", path, exifDegrees)
    }

    private fun completeCamera(path: String, exifDegrees: Int) {
        if (path != "") {
            stashCompletion("CAMERA", listOf(path, exifDegrees.toString()))
        }
        emitSignal("capture_camera_completed", path, exifDegrees)
    }

    /** Newline-separated "kind\nfields..." of the unacknowledged completion, "" if none. */
    fun getPendingCompletionIfAny(): String = try {
        val file = File(requireActivity().filesDir, PENDING_COMPLETION_FILE)
        if (file.exists()) file.readText() else ""
    } catch (e: Exception) {
        ""
    }

    fun acknowledgeCompletion() {
        try {
            File(requireActivity().filesDir, PENDING_COMPLETION_FILE).delete()
        } catch (ignored: Exception) {
        }
    }

    // ---- Pickers / camera -------------------------------------------------------

    /** True when Android made the activity again from its saved state: it
     *  ended the app in the background, and the user came back. The Rust
     *  side then brings back the pages the user left. */
    fun wasRecreated(): Boolean = (activity as? TurboDotActivity)?.wasRecreated() ?: false

    /** Photo picker (API 33+) or ACTION_GET_CONTENT; neither needs a runtime permission. */
    fun selectImage() {
        val activity = requireActivity()
        activity.runOnUiThread {
            try {
                val intent = if (Build.VERSION.SDK_INT >= 33) {
                    // Without a type the system photo picker lists videos next
                    // to the photos (the user saw them in "open photo"; a
                    // picked video then fails to decode and the pick does
                    // nothing). image/* keeps it to images, like the
                    // ACTION_GET_CONTENT branch below.
                    Intent(MediaStore.ACTION_PICK_IMAGES).apply {
                        type = "image/*"
                    }
                } else {
                    Intent(Intent.ACTION_GET_CONTENT).apply {
                        type = "image/*"
                        addCategory(Intent.CATEGORY_OPENABLE)
                    }
                }
                activity.startActivityForResult(intent, REQ_SELECT_IMAGE)
            } catch (e: Exception) {
                emitSignal("select_image_completed", "", 0)
            }
        }
    }

    /** OS camera intent writing into our cache via FileProvider; no CAMERA permission
     *  needed because the app manifest never declares it. */
    fun captureCamera() {
        val activity = requireActivity()
        activity.runOnUiThread {
            try {
                val dir = File(activity.cacheDir, "turbodot_capture").apply { mkdirs() }
                val file = File(dir, "capture_${System.currentTimeMillis()}.jpg")
                pendingCameraPath = file.absolutePath
                File(activity.filesDir, CAMERA_PATH_FILE).writeText(file.absolutePath)
                val intent = Intent(MediaStore.ACTION_IMAGE_CAPTURE)
                    .putExtra(MediaStore.EXTRA_OUTPUT, fileProviderUri(file))
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or
                        Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
                activity.startActivityForResult(intent, REQ_CAPTURE_CAMERA)
            } catch (e: Exception) { // incl. ActivityNotFound: no camera app
                takePendingCameraPath()
                emitSignal("capture_camera_completed", "", 0)
            }
        }
    }

    /** The path `captureCamera` chose — from memory, or from its file when the
     *  process was killed meanwhile; null if neither has one. Clears both. */
    private fun takePendingCameraPath(): String? {
        val file = File(requireActivity().filesDir, CAMERA_PATH_FILE)
        val path = pendingCameraPath ?: try {
            if (file.exists()) file.readText().trim().ifEmpty { null } else null
        } catch (e: Exception) {
            null
        }
        pendingCameraPath = null
        try {
            file.delete()
        } catch (ignored: Exception) {
        }
        return path
    }

    /** TurboDotActivity forwards its onActivityResult here. */
    fun onMainActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        when (requestCode) {
            REQ_SELECT_IMAGE -> {
                val uri = if (resultCode == Activity.RESULT_OK) data?.data else null
                if (uri == null) {
                    completeSelect("", 0)
                    return
                }
                // Content URIs are only readable while the grant lasts — copy to cache
                // so the app can (re)decode at leisure (and survive process death).
                Thread {
                    try {
                        val path = copyUriToCache(uri, "picked")
                        completeSelect(path, exifRotationDegrees(path))
                    } catch (e: Exception) {
                        completeSelect("", 0)
                    }
                }.start()
            }

            REQ_CAPTURE_CAMERA -> {
                val path = takePendingCameraPath()
                val ok = resultCode == Activity.RESULT_OK &&
                    path != null && File(path).length() > 0L
                if (ok) {
                    completeCamera(path!!, exifRotationDegrees(path))
                } else {
                    completeCamera("", 0)
                }
            }

            REQ_SAVE_DOCUMENT -> {
                val uri = if (resultCode == Activity.RESULT_OK) data?.data else null
                if (uri == null) {
                    clearSaveAsStaging()
                    completeSave(RESULT_CANCELED, "", "")
                    return
                }
                // The staged file, not an in-memory byte[] — this branch also runs in a
                // fresh process after a kill-during-picker, where only the file survives.
                Thread {
                    try {
                        val activity = requireActivity()
                        val dataFile = File(activity.filesDir, SAVE_AS_DATA_FILE)
                        if (!dataFile.exists()) throw IOException("staged image data is gone")
                        activity.contentResolver.openOutputStream(uri, "wt")?.use { out ->
                            dataFile.inputStream().use { it.copyTo(out) }
                        } ?: throw IOException("cannot open $uri")
                        clearSaveAsStaging()
                        completeSave(RESULT_OK, uri.toString(), "")
                    } catch (e: Exception) {
                        completeSave(RESULT_FAILED, "", e.message ?: e.javaClass.simpleName)
                    }
                }.start()
            }
        }
    }

    private fun copyUriToCache(uri: Uri, prefix: String): String {
        val activity = requireActivity()
        val dir = File(activity.cacheDir, "turbodot_pick").apply { mkdirs() }
        val file = File(dir, "${prefix}_${System.currentTimeMillis()}")
        activity.contentResolver.openInputStream(uri)?.use { input ->
            file.outputStream().use { input.copyTo(it) }
        } ?: throw IOException("cannot open $uri")
        return file.absolutePath
    }

    // ---- Share / market -----------------------------------------------------------

    fun shareImage(filePath: String, mimeType: String, subject: String, body: String) {
        val activity = requireActivity()
        activity.runOnUiThread {
            try {
                // A gallery save hands back a MediaStore content uri — already
                // shareable as-is; only real file paths need the FileProvider wrap.
                val uri = if (filePath.startsWith("content://")) Uri.parse(filePath)
                    else fileProviderUri(File(filePath))
                val intent = Intent(Intent.ACTION_SEND).apply {
                    type = mimeType
                    putExtra(Intent.EXTRA_STREAM, uri)
                    putExtra(Intent.EXTRA_SUBJECT, subject)
                    putExtra(Intent.EXTRA_TEXT, body)
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
                activity.startActivity(Intent.createChooser(intent, subject))
            } catch (ignored: Exception) {
            }
        }
    }

    /**
     * Problem-report mail to [to] with a fresh logcat dump attached, its
     * file named after the app's version. An app may read its OWN logcat
     * lines without READ_LOGS — ours are exactly what the report needs. The
     * ACTION_SENDTO mailto: selector opens the mail app directly; if
     * nothing resolves it, the plain chooser fallback still offers the
     * share sheet. Runs the intent on the UI thread like every share here;
     * the logcat exec is fire-and-forget (the file grows while the user
     * picks the mail app).
     *
     * Returns false when the log could not even be started.
     */
    fun mailLog(to: String, subject: String, body: String): Boolean {
        val activity = requireActivity()
        val version = try {
            activity.packageManager.getPackageInfo(activity.packageName, 0).versionName ?: ""
        } catch (e: Exception) {
            ""
        }
        val logFile = File(activity.cacheDir, "turbodot_log_build$version.txt")
        logFile.delete()
        try {
            Runtime.getRuntime().exec("logcat -v threadtime -f " + logFile.absolutePath)
        } catch (e: IOException) {
            e.printStackTrace()
            return false
        }

        activity.runOnUiThread {
            try {
                val intent = Intent(Intent.ACTION_SEND).apply {
                    putExtra(Intent.EXTRA_EMAIL, arrayOf(to))
                    putExtra(Intent.EXTRA_SUBJECT, subject)
                    putExtra(Intent.EXTRA_TEXT, body)
                    putExtra(Intent.EXTRA_STREAM, fileProviderUri(logFile))
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    selector = Intent(Intent.ACTION_SENDTO).apply { data = Uri.parse("mailto:") }
                }
                if (intent.resolveActivity(activity.packageManager) != null) {
                    activity.startActivity(intent) // straight into the default mail app
                } else {
                    intent.selector = null
                    intent.type = "message/rfc822" // filter share apps by a mail's type instead
                    activity.startActivity(Intent.createChooser(intent, "Share via"))
                }
            } catch (ignored: Exception) {
            }
        }
        return true
    }

    /**
     * Play listing id for [appId]; "" means this app's own package.
     * Needed because a `market://details?id=` with nothing after the `=`
     * made Play show "item not found" (seen on a store build, 2026-08-25).
     */
    private fun storeIdFor(appId: String): String =
        appId.ifEmpty { requireActivity().packageName }

    /** The exact store URI openStorePage would open — for a device test,
     *  which must not launch Play. */
    fun debugStorePageUri(appId: String): String =
        "market://details?id=" + storeIdFor(appId)

    /** Opens the app's page in Play's app, else on Play's web site. */
    fun openStorePage(appId: String) {
        val activity = requireActivity()
        val id = storeIdFor(appId)
        activity.runOnUiThread {
            try {
                activity.startActivity(Intent(Intent.ACTION_VIEW,
                    Uri.parse("market://details?id=$id")))
            } catch (e: ActivityNotFoundException) {
                activity.startActivity(Intent(Intent.ACTION_VIEW,
                    Uri.parse("https://play.google.com/store/apps/details?id=$id")))
            }
        }
    }

    fun moveToBackground() {
        val activity = requireActivity()
        activity.runOnUiThread { activity.moveTaskToBack(true) }
    }

    /**
     * Opens [url] in whatever the OS routes it to — a browser for https,
     * the mail app for mailto: (a privacy policy link, a plain feedback
     * mail without a log).
     */
    fun openUrl(url: String) {
        val activity = requireActivity()
        activity.runOnUiThread {
            try {
                activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
            } catch (ignored: Exception) {
            }
        }
    }

    // ---- Runtime permissions ------------------------------------------------------

    /** Whether [permission] (its full name) is granted right now. */
    fun hasPermission(permission: String): Boolean =
        ContextCompat.checkSelfPermission(requireActivity(), permission) == PackageManager.PERMISSION_GRANTED

    /**
     * Shows the OS grant dialog for [permission]; the answer comes back
     * through TurboDotActivity.onRequestPermissionsResult as the
     * `permission_result` signal.
     */
    fun requestPermission(permission: String) {
        val activity = requireActivity()
        activity.runOnUiThread {
            ActivityCompat.requestPermissions(activity, arrayOf(permission), REQ_PERMISSION)
        }
    }

    /** TurboDotActivity forwards its onRequestPermissionsResult here. */
    fun onMainRequestPermissionsResult(requestCode: Int, permissions: Array<String>, grantResults: IntArray) {
        if (requestCode != REQ_PERMISSION) return
        for (i in permissions.indices) {
            val granted = i < grantResults.size && grantResults[i] == PackageManager.PERMISSION_GRANTED
            emitSignal("permission_result", permissions[i], granted)
        }
    }

    // ---- Incoming SEND / VIEW / EDIT intents --------------------------------------

    // Identity of the last intent this plugin already handed to Rust — the
    // SAME activity intent is re-read on every resume, and without this
    // guard a shared image would re-open on each of them.
    private var consumedIntentIdentity = 0

    /**
     * The image shared/opened INTO the app, pulled by Rust on boot and resume.
     * Returns "path\nexifDegrees" once per intent, "unreadable" once when the
     * sender's content URI cannot be opened, "" otherwise (a plain string
     * keeps the JNI read one call).
     *
     * Relaunching from recents redelivers the ORIGINAL share intent —
     * FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY marks that case and must not re-open
     * the image (the user closed that session already).
     */
    fun getSharedImageIfAny(): String {
        try {
            val activity = requireActivity()
            val intent = activity.intent ?: return ""
            if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return ""
            if (System.identityHashCode(intent) == consumedIntentIdentity) return ""

            val uri: Uri? = when (intent.action) {
                Intent.ACTION_SEND ->
                    if (Build.VERSION.SDK_INT >= 33)
                        intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                    else
                        @Suppress("DEPRECATION")
                        intent.getParcelableExtra(Intent.EXTRA_STREAM)
                Intent.ACTION_VIEW, Intent.ACTION_EDIT -> intent.data
                else -> null
            }
            if (uri == null) return ""

            consumedIntentIdentity = System.identityHashCode(intent)
            return try {
                val path = copyUriToCache(uri, "shared")
                "$path\n${exifRotationDegrees(path)}"
            } catch (unreadable: Exception) {
                // The sender never granted its content URI: the user
                // tapped "open with" and must hear why nothing opened, so
                // this is a distinct answer, not "nothing shared".
                SHARED_IMAGE_UNREADABLE
            }
        } catch (ignored: Exception) {
            // No activity yet or a malformed intent: behave as "nothing shared".
        }
        return ""
    }

    // ---- OS-side downscaled decode ---------------------------------------------------

    /**
     * Decode a file downscaled so its long side is <= dimensionLimit (0 = no limit),
     * without ever materializing the full-size bitmap (BitmapFactory.inSampleSize),
     * for phones with little memory.
     *
     * Returns the RGBA pixels followed by a 12-byte little-endian trailer
     * (width, height, exif degrees as Int each); empty array on failure. The
     * trailer keeps the JNI read one array copy (the Rust unpacker reads the
     * same layout, keep in sync).
     */
    fun decodeImageDownscaled(path: String, dimensionLimit: Int): ByteArray {
        try {
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(path, bounds)
            if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return ByteArray(0)

            val opts = BitmapFactory.Options()
            if (dimensionLimit > 0) {
                var sample = 1
                var longSide = maxOf(bounds.outWidth, bounds.outHeight)
                while (longSide / 2 >= dimensionLimit) {
                    sample *= 2
                    longSide /= 2
                }
                opts.inSampleSize = sample
            }
            opts.inPreferredConfig = Bitmap.Config.ARGB_8888

            var bitmap = BitmapFactory.decodeFile(path, opts) ?: return ByteArray(0)

            // inSampleSize is power-of-two; finish with an exact scale if still over.
            if (dimensionLimit > 0 && maxOf(bitmap.width, bitmap.height) > dimensionLimit) {
                val scale = dimensionLimit.toFloat() / maxOf(bitmap.width, bitmap.height)
                val scaled = Bitmap.createScaledBitmap(bitmap,
                    maxOf(1, (bitmap.width * scale).toInt()),
                    maxOf(1, (bitmap.height * scale).toInt()), true)
                if (scaled !== bitmap) bitmap.recycle()
                bitmap = scaled
            }

            if (bitmap.config != Bitmap.Config.ARGB_8888) {
                val converted = bitmap.copy(Bitmap.Config.ARGB_8888, false)
                bitmap.recycle()
                bitmap = converted ?: return ByteArray(0)
            }

            // ARGB_8888 memory layout is R,G,B,A bytes — RGBA8, what Rust reads.
            // Pixels go FIRST, at position 0, and the 12-byte header (width,
            // height, exif degrees, little-endian) is a TRAILER. On Android 9
            // and older, copyPixelsToBuffer on a heap buffer at a non-zero
            // position hands the offset pointer back to
            // ReleasePrimitiveArrayCritical; ART takes it for a JNI copy,
            // shifts the array down and frees the offset address — every photo
            // pick aborted (customer Galaxy S8). Android 10 fixed it.
            val result = ByteArray(bitmap.width * bitmap.height * 4 + 12)
            val buffer = ByteBuffer.wrap(result).order(ByteOrder.LITTLE_ENDIAN)
            bitmap.copyPixelsToBuffer(buffer)
            buffer.putInt(bitmap.width)
            buffer.putInt(bitmap.height)
            buffer.putInt(exifRotationDegrees(path))
            bitmap.recycle()
            return result
        } catch (e: Exception) {
            return ByteArray(0)
        } catch (e: OutOfMemoryError) {
            return ByteArray(0)
        }
    }

    /** TurboDotActivity forwards its onResume here. */
    fun onMainResume() {
        // The idle block's rotation-quadrant baseline must follow the display
        // — and setUp is idempotent, so first resume doubles as creation on
        // the UI thread.
        val activity = requireActivity()
        IdleWait.setUp(activity)
        IdleWait.noteCurrentRotation(activity)
    }

    /**
     * Blocks the CALLING (engine) thread until user activity — the idle
     * frame-loop block (see IdleWait). Call only from the Rust side's idle gate:
     * nothing on screen may be able to change while blocked.
     */
    fun waitForUserActivity() {
        IdleWait.waitForUserActivityOrTimeout(-1)
    }

    /** Timed variant for the warm stage (background work between waits).
     * Returns whether user activity was detected (the flag is consumed). */
    fun waitForUserActivityOrTimeout(timeoutMs: Int): Boolean =
        IdleWait.waitForUserActivityOrTimeout(timeoutMs.toLong())

    /** Rust handled the rotation the sensor listener predicted — blocking is
     * allowed again (closes the expected-orientation window early). */
    fun confirmHandledOrientationChange() {
        IdleWait.confirmHandledOrientationChange(requireActivity())
    }

    /**
     * The memory the engine reads touch samples from after takeTouchSamples
     * (see TouchLog for a sample's bytes). The engine asks once and
     * keeps the buffer.
     */
    fun getTouchSampleBuffer(): java.nio.ByteBuffer = TouchLog.handedOverBuffer()

    /**
     * Moves every touch sample logged since the last call into the buffer of
     * getTouchSampleBuffer. The engine calls it once a frame, at the frame's
     * start. Returns how many samples the buffer holds.
     */
    fun takeTouchSamples(): Int = TouchLog.handOver()

    /**
     * Test instrument: pushes one synthetic touch event through the ACTIVITY's
     * dispatchTouchEvent — the same entry real fingers take — so the device suite
     * can certify the whole TurboDotActivity-override → TouchLog → drain
     * chain without a physical digitizer. action is a MotionEvent.ACTION_*
     * constant; x,y in window pixels. The event also reaches the normal input
     * path, so tests should end the sequence with ACTION_CANCEL to leave no
     * paint.
     */
    fun debugDispatchTouch(action: Int, x: Float, y: Float) {
        val activity = requireActivity()
        activity.runOnUiThread {
            val now = android.os.SystemClock.uptimeMillis()
            val event = android.view.MotionEvent.obtain(now, now, action, x, y, 0)
            activity.dispatchTouchEvent(event)
            event.recycle()
        }
    }

    /**
     * Test instrument: schedules a synthetic DOWN+CANCEL touch pair after
     * delayMs, via the OS Handler (alive regardless of the engine loop).
     * Needed because the idle gate parks the whole engine loop —
     * a parked-loop probe must arrange its wake-up call BEFORE parking.
     */
    fun debugWakeAfterMs(delayMs: Int) {
        val activity = requireActivity()
        android.os.Handler(activity.mainLooper).postDelayed({
            val now = android.os.SystemClock.uptimeMillis()
            val down = android.view.MotionEvent.obtain(
                now, now, android.view.MotionEvent.ACTION_DOWN, 1f, 1f, 0)
            activity.dispatchTouchEvent(down)
            down.recycle()
            val cancel = android.view.MotionEvent.obtain(
                now, now + 1, android.view.MotionEvent.ACTION_CANCEL, 1f, 1f, 0)
            activity.dispatchTouchEvent(cancel)
            cancel.recycle()
        }, delayMs.toLong())
    }

    private fun exifRotationDegrees(path: String): Int = try {
        when (ExifInterface(path).getAttributeInt(
            ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)) {
            ExifInterface.ORIENTATION_ROTATE_90 -> 90
            ExifInterface.ORIENTATION_ROTATE_180 -> 180
            ExifInterface.ORIENTATION_ROTATE_270 -> 270
            else -> 0
        }
    } catch (e: Exception) {
        0
    }
}
