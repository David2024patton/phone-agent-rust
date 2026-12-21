package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;

/**
 * The per-session screen-seeing grant (Phase 8): the result
 * code and data intent from the system's media projection
 * consent prompt, kept in memory only. A process restart ends
 * the grant, which matches the per-session promise made to the
 * user: the go-ahead is given again each time the app starts
 * fresh. RESULT_CANCELED is the sentinel for "no grant".
 */
public final class ProjectionHolder {

    private static int resultCode = Activity.RESULT_CANCELED;
    private static Intent data;

    private ProjectionHolder() {}

    public static synchronized void set(int code, Intent intent) {
        resultCode = code;
        data = intent;
    }

    public static synchronized boolean hasGrant() {
        return resultCode == Activity.RESULT_OK && data != null;
    }

    public static synchronized void clear() {
        resultCode = Activity.RESULT_CANCELED;
        data = null;
    }

    static synchronized int resultCode() {
        return resultCode;
    }

    static synchronized Intent data() {
        return data;
    }
}
