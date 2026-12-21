package net.itak.phoneagent;

import android.app.Activity;

import java.lang.ref.WeakReference;

/**
 * The activity currently in front inside this app, tracked by
 * App's lifecycle callbacks (Phase 8). The self screenshot
 * (PixelCopy on the app's own window) needs a live window, and
 * this is the one place that knows which activity holds it.
 * Held weakly so a finished activity is never kept alive by
 * the tracker.
 */
public final class CurrentActivity {

    private static WeakReference<Activity> current =
        new WeakReference<Activity>(null);

    private CurrentActivity() {}

    public static synchronized void set(Activity activity) {
        current = new WeakReference<Activity>(activity);
    }

    /** Clears the tracker only when the paused activity is
     *  still the tracked one, so a fast hand-off between two
     *  activities does not blank the new one. */
    public static synchronized void clear(Activity activity) {
        if (current.get() == activity) {
            current = new WeakReference<Activity>(null);
        }
    }

    public static synchronized Activity get() {
        return current.get();
    }
}
