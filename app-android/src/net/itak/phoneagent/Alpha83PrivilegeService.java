package net.itak.phoneagent;

import android.app.Service;
import android.content.Intent;
import android.os.IBinder;
import android.os.Process;

/**
 * The in-app carriage for Alpha83's privilege binder
 * (0.36.59). It runs in its own process
 * (:alpha83_privilege, see the manifest) and returns
 * the same Alpha83PrivilegeBinder the app_process server
 * returns. The difference is the level, and the level is
 * always reported honestly: bound this way the binder
 * runs at app level, and PrivilegeStatus says exactly
 * that. The privileged road is the app_process start in
 * Alpha83PrivilegeStarter; this service exists so the
 * binder seam, the level check, and the control path
 * can be exercised end to end wherever the app runs,
 * and so a future start flow has a local binder to bind
 * while the shell start is in flight.
 */
public final class Alpha83PrivilegeService extends Service {

    private Alpha83PrivilegeBinder binder;

    @Override
    public void onCreate() {
        super.onCreate();
        binder = new Alpha83PrivilegeBinder(Process.myUid(), "");
        // Hand the binder to the provider static too, so
        // the client can reach it without a bind round
        // trip when this service was started in-process.
        try {
            android.os.Bundle extras = new android.os.Bundle();
            extras.putBinder(
                Alpha83PrivilegeProvider.KEY_BINDER, binder);
            getContentResolver().call(
                android.net.Uri.parse("content://"
                    + IAlpha83Privilege.AUTHORITY),
                Alpha83PrivilegeProvider.METHOD_SET_BINDER,
                null, extras);
        } catch (Throwable t) {
            try {
                Core.nativeDiag("privilege bridge: the local"
                    + " binder handover failed ("
                    + t.getClass().getSimpleName() + ")");
            } catch (Throwable ignored) {}
        }
    }

    @Override
    public IBinder onBind(Intent intent) {
        return binder;
    }
}
