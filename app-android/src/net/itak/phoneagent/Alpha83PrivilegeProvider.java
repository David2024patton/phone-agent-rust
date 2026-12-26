package net.itak.phoneagent;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.net.Uri;
import android.os.Binder;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Process;

/**
 * The binder handover point for Alpha83's own privilege
 * server (0.36.59). The server process, started through
 * app_process at shell identity, calls this provider
 * with the binder in a Bundle; the provider (running in
 * the app's main process) holds it in a static, and the
 * app's binder client reads it from the same static or
 * by calling the provider.
 *
 * Handover rule: a binder is accepted only from a
 * caller whose uid is shell (2000), system (1000), root
 * (0), or the app itself. Any other caller's binder is
 * refused and the refusal is counted. Reads (get_binder)
 * are served only to the app itself and to the server
 * identities above.
 *
 * One ordering guard on top of that: while a live
 * binder delivered by a privileged caller (shell,
 * system, or root) is held, an app-uid handover does
 * not replace it. The local carriage service hands its
 * app-level binder over through this same call whenever
 * it starts, and it must never silently displace the
 * privileged server's binder that arrived before it;
 * the measured level would drop to app level with no
 * visible cause. A privileged handover always replaces
 * whatever is held, and an app-uid handover replaces a
 * held app-uid binder freely.
 *
 * This provider exports no rows: query, insert, update,
 * and delete all answer empty or zero.
 */
public final class Alpha83PrivilegeProvider
        extends ContentProvider {

    /** call() method: hand a binder to the app. */
    public static final String METHOD_SET_BINDER = "set_binder";
    /** call() method: read the held binder back. */
    public static final String METHOD_GET_BINDER = "get_binder";
    /** Bundle key carrying the binder. */
    public static final String KEY_BINDER = "alpha83_privilege_binder";

    private static volatile IBinder heldBinder;
    private static volatile int refusedCount;
    /** The caller uid that delivered the held binder. */
    private static volatile int heldFromUid = -1;

    /** The binder the server last handed over, or null. */
    public static IBinder heldBinder() {
        return heldBinder;
    }

    /** How many handovers were refused, for diag. */
    public static int refusedCount() {
        return refusedCount;
    }

    /** Clears a dead binder so clients stop calling it. */
    public static void clearIfDead() {
        IBinder b = heldBinder;
        if (b != null && !b.isBinderAlive()) {
            heldBinder = null;
            heldFromUid = -1;
        }
    }

    private static boolean identityAllowed(int uid, int ownUid) {
        return uid == 0 || uid == 1000 || uid == 2000
            || uid == ownUid;
    }

    /** True for the privileged server identities. */
    private static boolean identityPrivileged(int uid) {
        return uid == 0 || uid == 1000 || uid == 2000;
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public Bundle call(String method, String arg,
                       Bundle extras) {
        int calling = Binder.getCallingUid();
        int own = Process.myUid();
        if (METHOD_SET_BINDER.equals(method)) {
            Bundle out = new Bundle();
            if (!identityAllowed(calling, own) || extras == null) {
                refusedCount++;
                out.putInt("accepted", 0);
                return out;
            }
            IBinder binder = extras.getBinder(KEY_BINDER);
            if (binder == null || !binder.isBinderAlive()) {
                refusedCount++;
                out.putInt("accepted", 0);
                return out;
            }
            if (calling == own && heldBinder != null
                    && heldBinder.isBinderAlive()
                    && heldFromUid != own
                    && identityPrivileged(heldFromUid)) {
                // The local carriage must not displace a
                // live privileged server binder.
                out.putInt("accepted", 0);
                return out;
            }
            heldBinder = binder;
            heldFromUid = calling;
            out.putInt("accepted", 1);
            return out;
        }
        if (METHOD_GET_BINDER.equals(method)) {
            Bundle out = new Bundle();
            if (!identityAllowed(calling, own)) {
                refusedCount++;
                return out;
            }
            clearIfDead();
            if (heldBinder != null) {
                out.putBinder(KEY_BINDER, heldBinder);
            }
            return out;
        }
        return null;
    }

    @Override
    public Cursor query(Uri uri, String[] projection,
                        String selection, String[] args,
                        String sortOrder) {
        return null;
    }

    @Override
    public String getType(Uri uri) {
        return null;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String selection,
                      String[] args) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values,
                      String selection, String[] args) {
        return 0;
    }
}
