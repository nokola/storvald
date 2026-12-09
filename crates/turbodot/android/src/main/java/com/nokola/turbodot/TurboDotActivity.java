package com.nokola.turbodot;

import android.content.Intent;
import android.content.res.Configuration;
import android.os.Bundle;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.SurfaceHolder;

import com.google.androidgamesdk.GameActivity;
import com.google.androidgamesdk.gametextinput.State;

/** TurboDot's activity: GameActivity loads the app's native library (the
 *  manifest's android.app.lib_name) and hands the window to android_main,
 *  and this class adds the rest the engine needs: the platform services'
 *  lifecycle, the full-rate touch log, the idle wait's wake sources, the
 *  keyboard's text, keys, insets, and the immersive window (no system bars,
 *  edge to edge under the cutout, re-applied on resume and focus).
 *
 *  Needed because GameActivity alone hands Rust the window and one
 *  position per touch event, with no time and no keyboard text.
 *
 *  An app's launcher activity extends this class, so the class name its
 *  home-screen icon opens stays the app's own. */
public class TurboDotActivity extends GameActivity {
	private PlatformServices plugin;
	private boolean wasRecreated;

	/** True once an activity of this process has started the native loop
	 *  (GameActivity.onCreate). */
	private static boolean hasStartedNativeLoop;

	/** True when Android made this activity again from its saved state:
	 *  it ended the app in the background, and the user came back.
	 *
	 *  Needed so the Rust side brings back the pages the user left
	 *  (PlatformServices.wasRecreated), and a start from the launcher
	 *  opens on the app's first page. */
	public boolean wasRecreated() {
		return wasRecreated;
	}

	@Override
	protected void onCreate(Bundle savedInstanceState) {
		// A second activity in a process whose native loop runs: the
		// process ends here, and Android starts this activity again in a
		// new process, because it was not shown yet.
		// Needed because GameActivity.onCreate first ends the native code
		// of the activity before, and waits for its loop to return, which
		// the winit loop never does: Android's main thread hung there and
		// the user got "isn't responding". Android makes a second activity
		// before the first one's onDestroy (which ends the process) at a
		// start that clears the task: Samsung's relaunch after an update
		// of the app, `am start --activity-clear-task`.
		// Before super, like the kill in onDestroy: super is the wait.
		if (hasStartedNativeLoop) {
			android.os.Process.killProcess(android.os.Process.myPid());
		}
		hasStartedNativeLoop = true;
		// Before super: super starts the native thread, which may ask.
		wasRecreated = savedInstanceState != null;
		// super first: it starts the native thread, and the plugin must not
		// receive calls before the activity is fully constructed anyway —
		// Rust reaches it through the bridge, which is set last.
		super.onCreate(savedInstanceState);
		applyImmersive();
		if (READS_VISIBLE_FRAME) {
			watchVisibleFrame();
		}
		plugin = createPlatformServices();
		RustBridge.setActivity(this);
		RustBridge.setPlugin(plugin);
	}

	/** Makes the platform services Rust calls through the bridge.
	 *
	 *  Needed so an app can add calls of its own: it overrides this and
	 *  hands in a subclass. */
	protected PlatformServices createPlatformServices() {
		return new PlatformServices(this);
	}

	// Immersive: no system bars, the display cutout is the only inset, and
	// the window draws edge to edge under the cutout. Sticky: a swipe from
	// an edge shows the bars for a moment and they hide again on their own;
	// the OS brings them back after a dialog or the keyboard, so this runs
	// again on resume and on focus. Hidden bars report ZERO insets, so the
	// Rust side sees the cutout alone (its notch) and the keyboard's bottom.
	private void applyImmersive() {
		android.view.Window window = getWindow();
		androidx.core.view.WindowCompat.setDecorFitsSystemWindows(window, false);
		if (android.os.Build.VERSION.SDK_INT >= 28) {
			android.view.WindowManager.LayoutParams attributes = window.getAttributes();
			attributes.layoutInDisplayCutoutMode = android.view.WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
			window.setAttributes(attributes);
		}
		androidx.core.view.WindowInsetsControllerCompat controller = androidx.core.view.WindowCompat.getInsetsController(window, window.getDecorView());
		controller.setSystemBarsBehavior(androidx.core.view.WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
		controller.hide(androidx.core.view.WindowInsetsCompat.Type.systemBars());
	}

	// The IME speaks WHOLE text states, not keys (GameTextInput): these
	// three Listener overrides forward every IME edit, the Done action and
	// keyboard visibility through the bridge, because the native reader
	// (android-activity 0.6.1 text_input_state) crashes on the empty
	// state's null text pointer — the Java push path never reads it.
	@Override
	public void stateChanged(State state, boolean dismissed) {
		super.stateChanged(state, dismissed);
		RustBridge.emit("ime_state", new String[] {
				state.text == null ? "" : state.text,
				String.valueOf(state.selectionStart),
				String.valueOf(state.selectionEnd),
				String.valueOf(dismissed) });
	}

	@Override
	public void onEditorAction(int action) {
		super.onEditorAction(action);
		RustBridge.emit("ime_action", new String[] { String.valueOf(action) });
	}

	@Override
	public void onSoftwareKeyboardVisibilityChanged(boolean visible) {
		super.onSoftwareKeyboardVisibilityChanged(visible);
		RustBridge.emit("ime_visibility", new String[] { String.valueOf(visible) });
	}

	// Every insets pass, whole, for the Rust side's safe area: the display
	// CUTOUT's four edges in px, the system BARS' four edges apart from it
	// (a side bar must not read as a cutout — S24 2026-09-05, the layout
	// mirrored in landscape), the keyboard's bottom (a bottom-anchored box
	// lifts above a risen keyboard), and the WINDOW's size at this pass —
	// the Rust side pairs that size with the current surface to catch a
	// stale pass mid-rotation. The window bounds, not the view's size: the
	// first passes arrive before the view is laid out (S24: view 0x0, the cutout
	// was lost until the next pass, which never came). GameActivity
	// registered ITSELF as the surface view's insets listener — riding its
	// override keeps GameTextInput's own insets handling intact.
	// Before API 30 the keyboard never reaches an insets pass: this window is
	// fullscreen with LAYOUT_STABLE, so its content insets stay at the stable
	// bars and the keyboard shows only in the VISIBLE frame, and a change of
	// the visible frame dispatches no insets (OnePlus A0001, Android 9,
	// 2026-09-13: keyboard up, content bottom 144, visible bottom 1098, no
	// pass; a bottom-anchored field typed blind). So on those SDKs a
	// global-layout listener reads the visible frame and re-emits the last
	// pass whenever its bottom changes. That bottom carries the keyboard and
	// the bar the OS shows back with it TOGETHER, which is exactly the lift
	// a field needs: the keyboard sits above that bar. SDK 30+ registers
	// nothing and pays nothing: the OS reports the IME per type on the pass.
	private static final boolean READS_VISIBLE_FRAME = android.os.Build.VERSION.SDK_INT < 30;
	private androidx.core.graphics.Insets lastCutout = androidx.core.graphics.Insets.NONE;
	private int lastVisibleBottom = 0;
	private final android.graphics.Rect visibleFrame = new android.graphics.Rect();

	private void watchVisibleFrame() {
		getWindow().getDecorView().getViewTreeObserver().addOnGlobalLayoutListener(() -> {
			int bottom = visibleFrameBottomInset();
			if (bottom != lastVisibleBottom) {
				lastVisibleBottom = bottom;
				emitInsets(lastCutout, androidx.core.graphics.Insets.NONE, bottom);
			}
		});
	}

	// The screen's height minus the visible frame's bottom: the keyboard
	// plus the bar the OS shows with it; 0 while nothing covers the bottom.
	// An EMPTY frame is the decor before its first layout (the boot passes
	// read 0..0 and would report the whole screen as keyboard): 0 then.
	private int visibleFrameBottomInset() {
		getWindow().getDecorView().getWindowVisibleDisplayFrame(visibleFrame);
		if (visibleFrame.isEmpty()) {
			return 0;
		}
		android.graphics.Point size = new android.graphics.Point();
		getWindowManager().getDefaultDisplay().getRealSize(size);
		return Math.max(0, size.y - visibleFrame.bottom);
	}

	@Override
	public androidx.core.view.WindowInsetsCompat onApplyWindowInsets(android.view.View view, androidx.core.view.WindowInsetsCompat insets) {
		androidx.core.graphics.Insets cutout = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.displayCutout());
		androidx.core.graphics.Insets bars;
		int ime;
		if (READS_VISIBLE_FRAME) {
			// The bars are dropped here: before API 30 the compat reading is
			// the window's CONTENT insets, which under LAYOUT_STABLE stay at
			// the worst case, so a HIDDEN navigation bar still reported its
			// 144 px and the app bar floated 48 epx above the screen bottom
			// (OnePlus, 2026-09-13). This activity keeps the bars hidden
			// (re-hidden on every resume and focus), so zero is the truthful
			// steady-state value; a bar the OS forces back with the keyboard
			// rides the visible frame's bottom instead.
			bars = androidx.core.graphics.Insets.NONE;
			lastCutout = cutout;
			lastVisibleBottom = visibleFrameBottomInset();
			ime = lastVisibleBottom;
		} else {
			bars = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.systemBars());
			ime = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.ime()).bottom;
		}
		emitInsets(cutout, bars, ime);
		return super.onApplyWindowInsets(view, insets);
	}

	private void emitInsets(androidx.core.graphics.Insets cutout, androidx.core.graphics.Insets bars, int ime) {
		int windowW;
		int windowH;
		if (android.os.Build.VERSION.SDK_INT >= 30) {
			android.graphics.Rect bounds = getWindowManager().getCurrentWindowMetrics().getBounds();
			windowW = bounds.width();
			windowH = bounds.height();
		} else {
			android.graphics.Point size = new android.graphics.Point();
			getWindowManager().getDefaultDisplay().getRealSize(size);
			windowW = size.x;
			windowH = size.y;
		}
		RustBridge.emit("insets", new String[] {
			String.valueOf(cutout.left), String.valueOf(cutout.top), String.valueOf(cutout.right), String.valueOf(cutout.bottom),
			String.valueOf(bars.left), String.valueOf(bars.top), String.valueOf(bars.right), String.valueOf(bars.bottom),
			String.valueOf(ime), String.valueOf(windowW), String.valueOf(windowH) });
	}

	@Override
	protected void onActivityResult(int requestCode, int resultCode, Intent data) {
		super.onActivityResult(requestCode, resultCode, data);
		// Picker, camera and save-document results go to the platform
		// services, which started those activities.
		if (plugin != null) {
			plugin.onMainActivityResult(requestCode, resultCode, data);
		}
	}

	// The OS grant dialog's answer (the photos permission on pre-29
	// devices): forwarded like the activity results.
	@Override
	public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
		super.onRequestPermissionsResult(requestCode, permissions, grantResults);
		if (plugin != null) {
			plugin.onMainRequestPermissionsResult(requestCode, permissions, grantResults);
		}
	}

	// onStart/onResume/onPause/onStop: the glue blocks the UI thread inside
	// super (android_app_set_activity_state) until the engine thread reads
	// the command — see the bracket's doc in IdleWait.
	@Override
	protected void onStart() {
		IdleWait.beginBlockingGlueCall();
		try {
			super.onStart();
		} finally {
			IdleWait.endBlockingGlueCall();
		}
	}

	@Override
	protected void onResume() {
		IdleWait.beginBlockingGlueCall();
		try {
			super.onResume();
		} finally {
			IdleWait.endBlockingGlueCall();
		}
		applyImmersive();
		if (plugin != null) {
			plugin.onMainResume();
		}
	}

	// The most pointers one of the glue's motion events can carry
	// (GameActivity's GAMEACTIVITY_MAX_NUM_POINTERS_IN_MOTION_EVENT; the
	// android-activity 0.6.1 ffi table has 8 rows).
	private static final int GLUE_MAX_POINTERS = 8;

	@Override
	public boolean dispatchTouchEvent(MotionEvent event) {
		// A 9th touch point's down or up is dropped here, before anything
		// sees it. Needed because the glue's event holds at most 8 pointers
		// but the action's pointer INDEX is not capped: a palm or a hand
		// resting on the phone sends POINTER_DOWN with index 8, winit asks
		// the 8-row table for row 8 and android-activity panics ("Pointer
		// index 8 is out of bounds" — Play crash, Moto e(7) power,
		// 2026-10-22). Pointers past the 8th never reached the engine anyway
		// (the glue cuts the table); its moves still flow, the glue walks the
		// capped table for those.
		final int action = event.getActionMasked();
		if ((action == MotionEvent.ACTION_POINTER_DOWN || action == MotionEvent.ACTION_POINTER_UP) && event.getActionIndex() >= GLUE_MAX_POINTERS) {
			return true;
		}
		// Needed because winit's input path forwards only each MotionEvent's
		// current position and no time — Android packs several move samples
		// into one event (getHistoricalX/Y) and dropping them makes fast
		// strokes polygonal. The Rust side takes the log once a frame, at
		// the frame's start, and hands every sample to the pages; it reads
		// no touch from winit on Android.
		TouchLog.accumulate(event);
		IdleWait.noteUserAction();
		return super.dispatchTouchEvent(event);
	}

	// The overrides below are the idle block's wake sources (see
	// IdleWait): while the engine thread sleeps between user actions,
	// these run on the still-alive UI thread and set the wake flag. Focus
	// change is what unblocks on a notification-shade pull;
	// the configuration override also closes the expected-rotation window.

	// Hardware/BT keys: winit under GameActivity delivers no key events,
	// so the activity forwards every DOWN (repeats included) with its meta
	// state and unicode char; the Rust side maps the codes. Back
	// stays the system's. A key an IME consumed (typed text, its Enter)
	// never reaches dispatch — the IME state pump carries those — so the
	// two doors never double-deliver one press.
	@Override
	public boolean dispatchKeyEvent(KeyEvent event) {
		IdleWait.noteUserAction();
		if (event.getAction() == KeyEvent.ACTION_DOWN && event.getKeyCode() != KeyEvent.KEYCODE_BACK) {
			RustBridge.emit("key", new String[] {
					String.valueOf(event.getKeyCode()),
					String.valueOf(event.getMetaState()),
					String.valueOf(event.getUnicodeChar()) });
		}
		return super.dispatchKeyEvent(event);
	}

	@Override
	public void onWindowFocusChanged(boolean hasFocus) {
		IdleWait.noteUserAction();
		super.onWindowFocusChanged(hasFocus);
		if (hasFocus) {
			applyImmersive();
		}
	}

	@Override
	public void onConfigurationChanged(Configuration newConfig) {
		IdleWait.noteConfigurationChanged(this);
		super.onConfigurationChanged(newConfig);
		// The density the OS now lays this window out at (the dpi bucket,
		// 160 = mdpi). Needed because the glue's copy of the configuration,
		// which Rust's dp_scale read, keeps the BOOT density: the app stayed
		// at 420 dpi after the display went to 240 and every control kept
		// its old pixel size (resizable emulator, tablet preset, 2026-09-16).
		// A fold to a panel of another density takes the same road. The
		// manifest handles `density` itself, so no restart re-reads it: this
		// forward is the only way the new density reaches Rust.
		RustBridge.emit("density", new String[] { String.valueOf(newConfig.densityDpi) });
	}

	@Override
	protected void onPause() {
		IdleWait.beginBlockingGlueCall();
		try {
			super.onPause();
		} finally {
			IdleWait.endBlockingGlueCall();
		}
	}

	@Override
	protected void onStop() {
		IdleWait.beginBlockingGlueCall();
		try {
			super.onStop();
		} finally {
			IdleWait.endBlockingGlueCall();
		}
	}

	// The OS's memory notice WITH its level. Needed because the glue's
	// onTrimMemory forwards EVERY level as one "low memory" command, and
	// level 20 (TRIM_MEMORY_UI_HIDDEN) arrives on every stop: an app that
	// frees its caches on it threw them away each time the user
	// backgrounded it and rebuilt them on the next open (customer log,
	// Galaxy S8, 2026-09-24). Rust reads the level (`PlatformEvent::TrimMemory`)
	// and ignores the glue's copy.
	@Override
	public void onTrimMemory(int level) {
		super.onTrimMemory(level);
		RustBridge.emit("trim_memory", new String[] { String.valueOf(level) });
	}

	// The older, level-less "memory is low NOW" callback: sent as the
	// foreground-critical level, so one Rust arm answers both.
	@Override
	public void onLowMemory() {
		super.onLowMemory();
		RustBridge.emit("trim_memory", new String[] { String.valueOf(TRIM_MEMORY_RUNNING_CRITICAL) });
	}

	// A new surface keeps the engine out of its park for as long as super
	// blocks: the glue waits inside surfaceCreated, with no timeout, until
	// the engine thread adopts the window — a parked engine never would, and
	// every other wake runs on this blocked UI thread: the user came back to
	// a frozen screen that ended in "app isn't responding" (store ANR,
	// Android 11 Mali phone, 2026-09-18). The engine can be parked here
	// because the resume's wake buys only a 50 ms grace and the surface
	// arrives a window relayout later. A wake alone was not enough: the glue
	// queues the command inside super, AFTER the wake, and a slow stop or
	// start could land it past the grace (Play ANRs, 2026-10-20) — hence the
	// bracket (IdleWait.beginBlockingGlueCall).
	@Override
	public void surfaceCreated(SurfaceHolder holder) {
		IdleWait.beginBlockingGlueCall();
		try {
			super.surfaceCreated(holder);
		} finally {
			IdleWait.endBlockingGlueCall();
		}
	}

	// The surface's new size is a wake of its own. Needed because a
	// rotation reaches a parked engine in two steps: the configuration
	// change wakes it, it draws once at the OLD size and re-parks within
	// its 50 ms grace, and the surface resize that follows was no wake at
	// all — the user saw the stale portrait frame fitted into the
	// landscape window until a touch (OnePlus, Android 9, 2026-09-13; a
	// fast phone hides it because the resize lands inside the sensor
	// pre-wake's 1 s window). super first: the glue queues the resize
	// command from inside it, so the woken engine finds it waiting.
	@Override
	public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
		super.surfaceChanged(holder, format, width, height);
		IdleWait.noteUserAction();
	}

	// The glue blocks the UI thread inside surfaceDestroyed until the engine
	// thread acknowledges the teardown, and a parked engine never would —
	// the app would hang. Pause covers the background case; this covers a
	// device that recreates the surface on rotation, and the stop path
	// (performStop tears the surface down before onStop). The bracket, not
	// a wake: the Honor X7b / vivo Y400 ANRs (2026-10-20) had the
	// engine re-parked when this command landed.
	@Override
	public void surfaceDestroyed(SurfaceHolder holder) {
		IdleWait.beginBlockingGlueCall();
		try {
			super.surfaceDestroyed(holder);
		} finally {
			IdleWait.endBlockingGlueCall();
		}
	}

	// Kills the process when the activity dies (Back-out, task replaced).
	// Needed because the native winit loop does not stop on activity
	// destroy: it spins against the dead GameActivity, and the next icon
	// tap attaches a NEW activity to that zombie process — the user sees
	// the app stuck on its loading screen (found on device 2026-09-02).
	// One activity = one process = one android_main. Rotation is exempt:
	// configChanges keeps rotation in-activity, so onDestroy fires only on
	// real teardown.
	@Override
	protected void onDestroy() {
		// The kill comes BEFORE super: GameActivity.onDestroy blocks
		// waiting for the native loop to acknowledge the destroy, which
		// it never does — a kill placed after super never ran (device,
		// 2026-09-02). The process is ending, so its cleanup is moot.
		android.os.Process.killProcess(android.os.Process.myPid());
	}

	@Override
	protected void onNewIntent(Intent intent) {
		super.onNewIntent(intent);
		// Needed so a share/edit intent arriving while the app is already
		// running reaches the plugin: it reads getIntent() on resume, which
		// still returns the LAUNCH intent unless the new one is set here.
		setIntent(intent);
	}
}
