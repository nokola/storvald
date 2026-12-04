package com.nokola.turbodot

import android.os.Build
import android.view.MotionEvent
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Log of every touch sample the screen took, with the time it took each one.
 * TurboDotActivity.dispatchTouchEvent writes every MotionEvent in here; the
 * Rust side takes the samples once a frame, at the frame's start
 * (`take_touch_samples`), and hands each one to the pages.
 *
 * Needed because winit hands on only each MotionEvent's CURRENT position and
 * no time: Android packs several move samples into one MotionEvent
 * (getHistoricalX/Y), so without this log a fast stroke loses most of its
 * samples and its curves come out as polygons, and a list flicked after a slow
 * frame takes a wrong speed.
 *
 * One sample is SAMPLE_BYTES bytes in the phone's byte order:
 * - 0, long: time the screen took the sample, nanoseconds, the clock of
 *   MotionEvent.getEventTime (whole milliseconds before Android 14, which
 *   offers nothing finer)
 * - 8, int: pointer id
 * - 12, int: MotionEvent action (masked)
 * - 16, float: x, window px
 * - 20, float: y, window px
 * - 24, float: pressure, Android's number unchanged
 * - 28, int: MotionEvent tool type
 * - 32: unused
 * Keep in sync with the Rust reader.
 *
 * Order (the MotionEvent docs' "Batching" chapter): the history samples,
 * oldest first, then the current one. A move writes every pointer at each
 * step; a down or an up writes the one pointer that went down or up; a
 * cancel writes every pointer, because Android cancels the whole gesture.
 *
 * Holds MAX_SAMPLES samples: when Rust does not take them (a stalled
 * frame loop), the oldest go first, so the log loses a stroke's start and
 * never grows.
 */
object TouchLog {
    const val SAMPLE_BYTES = 40
    const val MAX_SAMPLES = 1000

    // Written under the lock by the UI thread.
    private val pending: ByteBuffer = ByteBuffer.allocateDirect(SAMPLE_BYTES * MAX_SAMPLES).order(ByteOrder.nativeOrder())

    // Written only inside handOver, which the engine thread calls: the engine
    // reads its memory after the call returns, with no lock.
    private val handedOver: ByteBuffer = ByteBuffer.allocateDirect(SAMPLE_BYTES * MAX_SAMPLES).order(ByteOrder.nativeOrder())

    @JvmStatic
    fun accumulate(event: MotionEvent) {
        val action = event.actionMasked
        synchronized(this) {
            when (action) {
                MotionEvent.ACTION_MOVE -> {
                    val pointerCount = event.pointerCount
                    for (h in 0 until event.historySize) {
                        val timeNanos = historicalTimeNanos(event, h)
                        for (p in 0 until pointerCount) {
                            add(timeNanos, event.getPointerId(p), action,
                                event.getHistoricalX(p, h), event.getHistoricalY(p, h),
                                event.getHistoricalPressure(p, h), event.getToolType(p))
                        }
                    }
                    val timeNanos = timeNanos(event)
                    for (p in 0 until pointerCount) {
                        add(timeNanos, event.getPointerId(p), action,
                            event.getX(p), event.getY(p), event.getPressure(p), event.getToolType(p))
                    }
                }
                MotionEvent.ACTION_CANCEL -> {
                    val timeNanos = timeNanos(event)
                    for (p in 0 until event.pointerCount) {
                        add(timeNanos, event.getPointerId(p), action,
                            event.getX(p), event.getY(p), event.getPressure(p), event.getToolType(p))
                    }
                }
                else -> {
                    val p = event.actionIndex
                    add(timeNanos(event), event.getPointerId(p), action,
                        event.getX(p), event.getY(p), event.getPressure(p), event.getToolType(p))
                }
            }
        }
    }

    /** The memory the engine reads the samples from after handOver. The same
     * buffer for the life of the process. */
    @JvmStatic
    fun handedOverBuffer(): ByteBuffer = handedOver

    /**
     * Moves every sample logged since the last call into the buffer of
     * handedOverBuffer, oldest first at its start, and empties the log.
     * Allocates nothing.
     *
     * Returns how many samples the buffer now holds.
     */
    @JvmStatic
    fun handOver(): Int = synchronized(this) {
        val count = pending.position() / SAMPLE_BYTES
        if (count == 0) return 0
        pending.flip()
        handedOver.clear()
        handedOver.put(pending)
        pending.clear()
        count
    }

    /** Writes one sample at the log's end; a full log drops its oldest sample
     * first. Called under the lock (a test calls it directly). */
    @JvmStatic
    fun add(timeNanos: Long, pointerId: Int, action: Int, x: Float, y: Float, pressure: Float, toolType: Int) {
        if (pending.remaining() < SAMPLE_BYTES) {
            pending.flip()
            pending.position(SAMPLE_BYTES)
            pending.compact()
        }
        pending.putLong(timeNanos)
        pending.putInt(pointerId)
        pending.putInt(action)
        pending.putFloat(x)
        pending.putFloat(y)
        pending.putFloat(pressure)
        pending.putInt(toolType)
        pending.putLong(0L)
    }

    private fun timeNanos(event: MotionEvent): Long =
        if (Build.VERSION.SDK_INT >= 34) event.eventTimeNanos else event.eventTime * 1_000_000L

    private fun historicalTimeNanos(event: MotionEvent, h: Int): Long =
        if (Build.VERSION.SDK_INT >= 34) event.getHistoricalEventTimeNanos(h) else event.getHistoricalEventTime(h) * 1_000_000L
}
