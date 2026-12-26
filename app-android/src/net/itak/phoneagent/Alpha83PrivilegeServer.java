package net.itak.phoneagent;

import android.content.Context;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
import android.os.Looper;
import android.os.Process;

import java.lang.reflect.Method;

/**
 * Alpha83's own privileged server entry (0.36.59): the
 * class the starter runs through app_process with shell
 * identity, following the public reference pattern. It
 * builds one Alpha83PrivilegeBinder, hands it to the app
 * through Alpha83PrivilegeProvider, and then loops for
 * as long as the process lives. When the phone restarts
 * this process is gone and the server must be started
 * again; there is no road around that, and the settings
 * surface says so plainly.
 *
 * Delivery: the system context is reached through
 * ActivityThread.systemMain by reflection (the standard
 * app_process road), and the binder travels in a Bundle
 * through the provider's call method. If delivery fails,
 * the process stays alive and retries on a cadence for
 * a bounded window, then exits; every step is written to
 * the process log (logcat tag alpha83_privilege), since
 * the Rust diag road is not loaded in this process.
 *
 * Arguments: one optional start token from the starter,
 * kept only for log correlation.
 */
public final class Alpha83PrivilegeServer {
    private Alpha83PrivilegeServer() {}

    private static final String TAG = "alpha83_privilege";
    /** Retries of the provider delivery before giving up. */
    private static final int DELIVERY_ATTEMPTS = 30;
    /** Pause between delivery attempts, in ms. */
    private static final long DELIVERY_PAUSE_MS = 2000L;

    private static void log(String msg) {
        try {
            Class<?> logClass = Class.forName("android.util.Log");
            Method i = logClass.getMethod("i",
                String.class, String.class);
            i.invoke(null, TAG, msg);
        } catch (Throwable ignored) {}
        System.out.println(TAG + ": " + msg);
    }

    public static void main(String[] args) {
        String token = args != null && args.length > 0
            ? args[0] : "";
        log("server starting, uid " + Process.myUid()
            + ", token " + token);
        try {
            Looper.prepareMainLooper();
        } catch (Throwable t) {
            log("main looper already prepared or unavailable ("
                + t.getClass().getSimpleName() + ")");
        }
        int appUid = -1;
        Context ctx = systemContext();
        if (ctx != null) {
            try {
                appUid = ctx.getPackageManager().getPackageUid(
                    IAlpha83Privilege.PACKAGE, 0);
            } catch (PackageManager.NameNotFoundException e) {
                log("app package uid could not be read");
            } catch (Throwable t) {
                log("app package uid read failed ("
                    + t.getClass().getSimpleName() + ")");
            }
        }
        Alpha83PrivilegeBinder binder =
            new Alpha83PrivilegeBinder(appUid, token);
        boolean delivered = false;
        for (int attempt = 1; attempt <= DELIVERY_ATTEMPTS
                && !delivered; attempt++) {
            if (ctx == null) ctx = systemContext();
            delivered = deliver(ctx, binder);
            if (!delivered) {
                try {
                    Thread.sleep(DELIVERY_PAUSE_MS);
                } catch (InterruptedException e) {
                    break;
                }
            }
        }
        log(delivered
            ? "binder delivered, uid " + Process.myUid()
                + ", level "
                + PrivilegeLevel.fromUid(Process.myUid()).name()
            : "binder delivery failed after "
                + DELIVERY_ATTEMPTS + " attempts, exiting");
        if (!delivered) return;
        try {
            Looper.loop();
        } catch (Throwable t) {
            log("looper exited ("
                + t.getClass().getSimpleName() + ")");
        }
    }

    /** The system context from ActivityThread, or null. */
    private static Context systemContext() {
        try {
            Class<?> at = Class.forName("android.app.ActivityThread");
            Object thread;
            try {
                Method systemMain = at.getMethod("systemMain");
                thread = systemMain.invoke(null);
            } catch (Throwable t) {
                Method current = at.getMethod("currentActivityThread");
                thread = current.invoke(null);
            }
            if (thread == null) return null;
            Method getCtx = at.getMethod("getSystemContext");
            Object ctx = getCtx.invoke(thread);
            return ctx instanceof Context ? (Context) ctx : null;
        } catch (Throwable t) {
            log("system context unavailable ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /** Hands the binder to the app provider. */
    private static boolean deliver(Context ctx,
                                   Alpha83PrivilegeBinder binder) {
        if (ctx == null) return false;
        try {
            Bundle extras = new Bundle();
            extras.putBinder(
                Alpha83PrivilegeProvider.KEY_BINDER, binder);
            Bundle out = ctx.getContentResolver().call(
                Uri.parse("content://"
                    + IAlpha83Privilege.AUTHORITY),
                Alpha83PrivilegeProvider.METHOD_SET_BINDER,
                null, extras);
            return out != null && out.getInt("accepted", 0) == 1;
        } catch (Throwable t) {
            log("delivery attempt failed ("
                + t.getClass().getSimpleName() + ")");
            return false;
        }
    }
}
