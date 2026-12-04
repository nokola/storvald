package com.nokola.turbodot;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

/**
 * The idle park against a UI-thread call that blocks on the engine thread.
 * The Play ANRs of 2026-10-20 (Honor X7b, vivo Y400): the UI thread sat in
 * android_app_set_window under surfaceDestroyed waiting for the engine, the
 * engine sat parked in waitForUserActivityOrTimeout waiting for a wake that
 * the blocked UI thread could never send. A glue call in flight must END a
 * park and REFUSE the next one until the call returns.
 */
public class IdleWaitTest {
	private static final long WAIT_MS = 2000;
	private static final long PARK_PROOF_MS = 300;

	/** An engine thread parked with no timeout; `result` is the park's answer. */
	private static final class Parked extends Thread {
		volatile Boolean result;

		Parked() {
			setDaemon(true);
		}

		@Override
		public void run() {
			result = IdleWait.INSTANCE.waitForUserActivityOrTimeout(-1);
		}
	}

	private static Parked park() throws InterruptedException {
		// Consume whatever flag an earlier test left, so the park below really parks.
		IdleWait.INSTANCE.waitForUserActivityOrTimeout(0);
		Parked t = new Parked();
		t.start();
		t.join(PARK_PROOF_MS);
		assertTrue("the engine thread parks (no activity, no glue call)", t.isAlive());
		return t;
	}

	// timeout: without the bracket the in-flight park below blocks forever —
	// a hung test must fail, not hang the run.
	@Test(timeout = 5000)
	public void a_glue_call_in_flight_ends_the_park_and_refuses_the_next_one_until_it_returns() throws InterruptedException {
		Parked t = park();
		IdleWait.beginBlockingGlueCall();
		try {
			t.join(WAIT_MS);
			assertFalse("the park ends when the UI thread starts a blocking glue call", t.isAlive());
			assertTrue("it ends as activity, so the engine runs its loop and reads the glue's command", t.result);
			assertTrue("a park asked for while the call is in flight returns at once", IdleWait.INSTANCE.waitForUserActivityOrTimeout(-1));
			assertTrue("a timed wait too", IdleWait.INSTANCE.waitForUserActivityOrTimeout(50));
		} finally {
			IdleWait.endBlockingGlueCall();
		}
		// The call returned: the engine may park again, and a user action still wakes it.
		Parked again = park();
		IdleWait.noteUserAction();
		again.join(WAIT_MS);
		assertFalse("a user action wakes the park as before", again.isAlive());
		assertTrue(again.result);
	}

	@Test(timeout = 5000)
	public void nested_glue_calls_keep_the_engine_awake_until_the_last_returns() throws InterruptedException {
		IdleWait.beginBlockingGlueCall();
		IdleWait.beginBlockingGlueCall();
		IdleWait.endBlockingGlueCall();
		assertTrue("one call still in flight: no park", IdleWait.INSTANCE.waitForUserActivityOrTimeout(-1));
		IdleWait.endBlockingGlueCall();
		Parked t = park();
		IdleWait.noteUserAction();
		t.join(WAIT_MS);
		assertFalse(t.isAlive());
	}
}
