package com.nokola.turbodot

import android.app.Activity
import android.hardware.SensorManager
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.view.OrientationEventListener
import android.view.Surface
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Idle frame-loop block.
 * Needed because the engine renders 120 Hz even while the user just looks at
 * the screen — an app often draws nothing new for seconds, and the
 * always-on loop burns battery. When the Rust side decides nothing on screen
 * can change, it calls waitForUserActivity and the ENGINE THREAD blocks here
 * until something a user can notice happens: touch, key,
 * focus/pause/resume, configuration change (all noted by TurboDotActivity's
 * overrides on the UI thread, which stays alive during the block), or a
 * signal for Rust such as a save's answer ([noteSignalQueued]).
 *
 * The block WAITS ON A LOCK, it does not poll. Needed because a polling
 * loop (SystemClock.sleep(1) until a flag turns) is not free: on a
 * OnePlus A0001 each 1 ms sleep costs about 0.19 ms of CPU, so a "parked"
 * app used 19 % of a core for as long as it showed the picture. Every
 * wake source goes through [wake], which sets the flag and notifies the
 * waiter under the same lock, so a wake between the waiter's check and its
 * wait cannot be lost.
 *
 * Rotation needs its own wake: a blocked engine thread can never receive the
 * configuration change, so an OrientationEventListener (enabled only WHILE
 * parked with no timeout, and only when orientation is unlocked) watches the
 * sensor cross into a new quadrant and wakes pre-emptively, refusing
 * re-blocks for up to EXPECTED_ORIENTATION_CHANGE_TIMEOUT_MS until the engine
 * confirms the rotation was handled (confirmHandledOrientationChange) or the
 * window times out.
 */
object IdleWait {
    private const val EXPECTED_ORIENTATION_CHANGE_TIMEOUT_MS = 1000L

    // Written and read under `lock` only (the waiter and [wake]).
    private var userActionDetected = true
    private val lock = Object()
    // How many UI-thread calls into the glue are blocked right now waiting
    // for the engine thread's answer (see beginBlockingGlueCall). Under
    // `lock`.
    private var glueCallsInFlight = 0
    @Volatile private var expectedOrientationChangeAtMs = 0L

    // Written by the plugin's lockOrientation: a locked orientation cannot
    // rotate, so listening would only wake the block for nothing (power).
    @Volatile var orientationLocked = false

    // Set once on the UI thread (setUp), read from the engine thread.
    @Volatile private var listener: OrientationEventListener? = null
    @Volatile private var sensorHandler: Handler? = null
    // The display's rotation the engine last laid out for; the listener
    // wakes only for a sensor quadrant that differs from it. Written on the
    // UI thread (resume, configuration change) and the engine thread
    // (confirmHandledOrientationChange), read on the UI thread.
    @Volatile private var lastKnownRotation = Surface.ROTATION_0

    // Whether a parked engine wants the listener on (see setListenerWanted).
    @Volatile private var listenerWanted = false
    private val isToggleQueued = AtomicBoolean(false)

    @JvmStatic
    fun noteUserAction() {
        wake()
    }

    /**
     * A signal for Rust was queued ([RustBridge.emit]): a save's answer, a
     * pick's, an insets pass.
     *
     * Needed because a parked engine reads its queue only when it wakes: an
     * answer that comes with no touch (a gallery save that ends on its own
     * thread) would wait for the user's next touch.
     */
    @JvmStatic
    fun noteSignalQueued() {
        wake()
    }

    /**
     * The window was laid out again (a rotation among others): the rotation
     * it now has becomes the listener's baseline. Needed because a baseline
     * left at the boot rotation made every sensor sample in landscape look
     * like a rotation on its way — the parked app woke about five times a
     * second and refused to park for a second each time (S24, 2026-09-28).
     */
    @JvmStatic
    fun noteConfigurationChanged(activity: Activity) {
        expectedOrientationChangeAtMs = 0
        noteCurrentRotation(activity)
        wake()
    }

    /**
     * Sets the activity flag and wakes a blocked engine thread. The ONE door
     * for every wake source: a source that only set the flag would leave the
     * engine thread blocked until another source happened to wake it.
     */
    private fun wake() {
        synchronized(lock) {
            userActionDetected = true
            lock.notifyAll()
        }
    }

    /**
     * The UI thread is about to call into GameActivity's glue and BLOCK
     * there until the engine thread has answered — surfaceCreated and
     * surfaceDestroyed (android_app_set_window), onStart/onResume/onPause/
     * onStop (android_app_set_activity_state) all wait on a condition the
     * engine signals after it reads the command from its event loop. A
     * parked engine never reads it. A plain wake is not enough: it buys the
     * engine one frame and a 50 ms grace, and the glue writes the command
     * only AFTER the wake, inside super — when a slow stop lands it later
     * than that, the engine has re-parked with no timeout and the two
     * threads wait on each other until "app isn't responding" (Play ANRs,
     * Honor X7b + vivo Y400, 2026-10-20: main in android_app_set_window
     * under surfaceDestroyed, android_main in waitForUserActivityOrTimeout).
     * So while a call is in flight the engine REFUSES to park (every wait
     * returns at once, as activity) and its loop pumps the command; the
     * matching [endBlockingGlueCall] after super lets it park again.
     */
    @JvmStatic
    fun beginBlockingGlueCall() {
        synchronized(lock) {
            glueCallsInFlight++
            userActionDetected = true
            lock.notifyAll()
        }
    }

    /** The glue call returned: the engine answered. Pairs with [beginBlockingGlueCall]. */
    @JvmStatic
    fun endBlockingGlueCall() {
        synchronized(lock) {
            glueCallsInFlight--
        }
    }

    /**
     * The engine laid out the rotation the listener predicted. A 180-degree
     * flip brings no configuration change, so this is the only place its
     * new rotation becomes the baseline.
     */
    fun confirmHandledOrientationChange(activity: Activity) {
        noteCurrentRotation(activity)
        expectedOrientationChangeAtMs = 0
    }

    /** Must run once on the UI thread before the first wait. */
    fun setUp(activity: Activity) {
        if (listener != null) return
        val sensorThread = HandlerThread("TurboDotIdleSensor")
        sensorThread.start()
        sensorHandler = Handler(sensorThread.looper)
        lastKnownRotation = activity.windowManager.defaultDisplay.rotation
        listener = object : OrientationEventListener(activity, SensorManager.SENSOR_DELAY_NORMAL) {
            override fun onOrientationChanged(orientation: Int) {
                if (orientation == ORIENTATION_UNKNOWN) return
                val newRotation = rotationQuadrant(orientation)
                if (newRotation != -1 && newRotation != lastKnownRotation) {
                    expectedOrientationChangeAtMs =
                        System.currentTimeMillis() + EXPECTED_ORIENTATION_CHANGE_TIMEOUT_MS
                    wake()
                }
            }
        }
    }

    fun noteCurrentRotation(activity: Activity) {
        lastKnownRotation = activity.windowManager.defaultDisplay.rotation
    }

    /**
     * Blocks the CALLING (engine) thread until user activity, or timeoutMs
     * (-1 = no timeout). Returns whether activity was detected; the flag is
     * consumed either way.
     */
    fun waitForUserActivityOrTimeout(timeoutMs: Long): Boolean {
        if (System.currentTimeMillis() < expectedOrientationChangeAtMs) {
            // A rotation is expected any moment — refuse to block so the
            // engine can receive and lay out the configuration change.
            synchronized(lock) { userActionDetected = false }
            return true
        }

        // Only a park with no timeout listens. A timed wait (the warm
        // stage's 5 ms) ends long before a first sample at
        // SENSOR_DELAY_NORMAL (~200 ms), so listening there would only cost
        // sensor-service calls.
        val isParkWithoutTimeout = timeoutMs < 0
        if (isParkWithoutTimeout) {
            setListenerWanted(!orientationLocked)
        }
        val result: Boolean
        synchronized(lock) {
            try {
                // A glue call waiting on the engine ends every wait at once
                // (beginBlockingGlueCall) — the engine must keep looping.
                if (timeoutMs < 0) {
                    while (!userActionDetected && glueCallsInFlight == 0) {
                        lock.wait()
                    }
                } else {
                    // elapsedRealtime: a wall-clock jump must not stretch or cut the wait.
                    val target = SystemClock.elapsedRealtime() + timeoutMs
                    while (!userActionDetected && glueCallsInFlight == 0) {
                        val left = target - SystemClock.elapsedRealtime()
                        if (left <= 0) break
                        lock.wait(left)
                    }
                }
            } catch (e: InterruptedException) {
                // An interrupt is somebody asking this thread to move: treat it
                // as activity so the engine runs a frame and looks around.
                Thread.currentThread().interrupt()
                userActionDetected = true
            }
            result = userActionDetected || glueCallsInFlight > 0
            userActionDetected = false
        }
        if (isParkWithoutTimeout) {
            setListenerWanted(false)
        }
        return result
    }

    /**
     * Asks the sensor thread to turn the rotation listener on or off.
     *
     * Needed so a slow sensor service never stalls the UI thread: enable()
     * and disable() are binder calls into the system's sensor service, and a
     * slow one on the UI thread holds up touch dispatch until Android reports
     * "app isn't responding".
     *
     * At most ONE toggle waits in the sensor thread's queue at a time.
     * Sensor events still arrive on the UI thread: a listener registered
     * with no Handler gets them on the main looper.
     */
    private fun setListenerWanted(wanted: Boolean) {
        val handler = sensorHandler ?: return
        listenerWanted = wanted
        if (isToggleQueued.compareAndSet(false, true)) {
            handler.post(applyListenerWanted)
        }
    }

    // Clears the queued flag BEFORE reading the wanted state: a change made
    // after that read sees the flag clear and queues its own toggle.
    // enable()/disable() are no-ops when the listener is already in that
    // state, so a park that ended before this ran makes no sensor call.
    private val applyListenerWanted = Runnable {
        isToggleQueued.set(false)
        val l = listener ?: return@Runnable
        if (listenerWanted) l.enable() else l.disable()
    }

    private fun rotationQuadrant(orientation: Int): Int {
        // 30-degree arcs around each quadrant
        // (landscape constants deliberately reversed — see Display.getRotation docs).
        val halfArc = 30
        return when {
            orientation > 360 - halfArc || orientation < halfArc -> Surface.ROTATION_0
            orientation in (90 - halfArc + 1) until (90 + halfArc) -> Surface.ROTATION_270
            orientation in (180 - halfArc + 1) until (180 + halfArc) -> Surface.ROTATION_180
            orientation in (270 - halfArc + 1) until (270 + halfArc) -> Surface.ROTATION_90
            else -> -1
        }
    }
}
