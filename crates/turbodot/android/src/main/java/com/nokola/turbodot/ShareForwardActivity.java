package com.nokola.turbodot;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;

/**
 * Receives the share/open/edit image intents and forwards them to the
 * app's launcher activity, then finishes. Needed because some senders
 * (Samsung Smart Capture's screenshot "open with") launch with
 * FLAG_ACTIVITY_CLEAR_TASK, which finishes every activity in the target
 * task before starting the new one — aimed straight at the engine activity
 * that destroys the running engine and starts a second one in the same
 * process, which the engine cannot run: the user saw the app come up as a
 * plain black screen (device, 2026-08-24). No launchMode can refuse
 * CLEAR_TASK, so this throwaway activity takes the hit instead: it lives in
 * its own task (taskAffinity=""), the flag clears only that empty task, and
 * the forward below reaches the untouched app task through its singleTask
 * routing (onNewIntent).
 */
public class ShareForwardActivity extends Activity {
	@Override
	protected void onCreate(Bundle savedInstanceState) {
		super.onCreate(savedInstanceState);
		// The app's launcher activity, from the package manager. Needed
		// because the forward must reach the activity the app runs in, and
		// that class is the app's own (an app extends TurboDotActivity).
		// An app with no launcher activity gets no forward.
		Intent launch = getPackageManager().getLaunchIntentForPackage(getPackageName());
		if (launch == null || launch.getComponent() == null) {
			android.util.Log.w("ShareForward", "no launcher activity, the shared item is dropped");
			finish();
			return;
		}
		Intent forward = new Intent(getIntent());
		forward.setComponent(launch.getComponent());
		// setFlags, not addFlags: the copied intent still carries the
		// sender's CLEAR_TASK, which must not reach the real task. The
		// read grant this activity received is per-app; passing the grant
		// flag on keeps it alive for the app activity's read of the content URI.
		forward.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK
				| Intent.FLAG_GRANT_READ_URI_PERMISSION);
		try {
			startActivity(forward);
		} catch (SecurityException e) {
			// The sender handed over a content URI it never granted us (a
			// file manager's "open with"; a gallery on Android 13+, where
			// this app holds no media permission). Passing the grant flag
			// on then asks the system whether WE may grant that URI, and it
			// refuses before the forward starts: the app crashed on the tap
			// (Play crash report, Redmi Pad Pro, Android 16). The system's
			// own check is the authority on what we may pass along, so the
			// retry only drops the flag. The app's activity still gets the
			// intent and tries the read: it works for URIs readable without
			// a grant, and otherwise the app hears the image is unreadable.
			forward.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
			startActivity(forward);
		}
		finish();
	}
}
