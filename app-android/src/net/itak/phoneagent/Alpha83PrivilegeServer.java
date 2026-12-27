package net.itak.phoneagent;

import android.content.Context;
import android.content.pm.PackageManager;
import android.os.Binder;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Looper;
import android.os.Process;

import java.lang.reflect.Field;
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
 * Delivery: the binder travels in a Bundle through the
 * provider's call method, reached on the direct
 * IContentProvider binder road: the activity manager
 * service hands back the provider's own binder through
 * getContentProviderExternal, and the call is made on
 * that binder directly. The ContentResolver road from
 * the ActivityThread.systemMain system context is NOT
 * used: on the emulator proof (API 34) the system
 * context's resolver call was refused with a
 * SecurityException on every attempt, because the
 * resolver acquire path checks the system package
 * identity against this process's shell identity. The
 * direct provider binder road is the one the shell
 * identity is allowed, and it is the road the public
 * reference design uses. If delivery fails, the process
 * stays alive and retries on a cadence for a bounded
 * window, then exits; every step is written to the
 * process log (logcat tag alpha83_privilege), since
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

    /**
     * The provider holder from the last successful
     * acquire. Kept referenced for the life of this
     * process so the external provider connection the
     * activity manager opened for us stays alive.
     */
    private static Object providerHolder;

    /** This process's user id, 0 when it cannot be read. */
    private static int myUserId() {
        try {
            Class<?> uh = Class.forName("android.os.UserHandle");
            Method m = uh.getMethod("myUserId");
            Object v = m.invoke(null);
            return v instanceof Integer ? (Integer) v : 0;
        } catch (Throwable t) {
            return 0;
        }
    }

    /**
     * The provider's own IContentProvider binder proxy,
     * acquired from the activity manager service through
     * getContentProviderExternal, or null. This is the
     * direct binder road: no ContentResolver and no
     * system context identity check stands between this
     * shell-identity process and the provider.
     */
    private static Object acquireProvider() {
        try {
            Class<?> sm = Class.forName("android.os.ServiceManager");
            Method getService = sm.getMethod("getService", String.class);
            Object amBinder = getService.invoke(null, "activity");
            if (!(amBinder instanceof IBinder)) return null;
            Class<?> amStub = Class.forName(
                "android.app.IActivityManager$Stub");
            Method asInterface = amStub.getMethod(
                "asInterface", IBinder.class);
            Object am = asInterface.invoke(null, amBinder);
            if (am == null) return null;
            IBinder token = new Binder();
            Object holder = null;
            try {
                Method m = am.getClass().getMethod(
                    "getContentProviderExternal", String.class,
                    int.class, IBinder.class, String.class);
                holder = m.invoke(am, IAlpha83Privilege.AUTHORITY,
                    myUserId(), token, "*");
            } catch (NoSuchMethodException e) {
                Method m = am.getClass().getMethod(
                    "getContentProviderExternal", String.class,
                    int.class, IBinder.class);
                holder = m.invoke(am, IAlpha83Privilege.AUTHORITY,
                    myUserId(), token);
            }
            if (holder == null) return null;
            Field providerField = holder.getClass()
                .getField("provider");
            Object provider = providerField.get(holder);
            if (provider == null) return null;
            providerHolder = holder;
            return provider;
        } catch (Throwable t) {
            log("provider acquire failed ("
                + t.getClass().getSimpleName() + ": "
                + t.getMessage() + ")");
            return null;
        }
    }

    /**
     * Builds the AttributionSource the newer IContentProvider
     * call shape asks for, naming this process's own uid
     * and the shell package. Null when it cannot be built.
     */
    private static Object attributionSource() {
        try {
            Class<?> builderClass = Class.forName(
                "android.content.AttributionSource$Builder");
            Object builder = builderClass
                .getConstructor(int.class)
                .newInstance(Process.myUid());
            Method setPkg = builderClass.getMethod(
                "setPackageName", String.class);
            setPkg.invoke(builder, "com.android.shell");
            Method build = builderClass.getMethod("build");
            return build.invoke(builder);
        } catch (Throwable t) {
            return null;
        }
    }

    /**
     * Calls call() on the provider binder proxy, matching
     * whichever call shape this Android version declares:
     * the AttributionSource shape (API 33 and up in
     * practice), the calling-package plus authority shape,
     * or the oldest calling-package shape.
     */
    private static Bundle callProvider(Object provider,
                                       Bundle extras)
            throws Exception {
        Class<?> ipc = Class.forName("android.content.IContentProvider");
        // Two call overloads exist on current Android: the
        // legacy four argument one (calling package,
        // method, arg, extras), whose transport fills the
        // authority in as "unknown" and is then refused by
        // the provider's own authority check, and the five
        // argument AttributionSource one that carries the
        // authority properly. Prefer the AttributionSource
        // overload whenever it exists; fall back to the
        // widest other overload.
        Method call = null;
        for (Method m : ipc.getMethods()) {
            if (!m.getName().equals("call")) continue;
            Class<?>[] mp = m.getParameterTypes();
            if (mp.length > 0 && mp[0].getName().equals(
                    "android.content.AttributionSource")) {
                call = m;
                break;
            }
            if (call == null
                    || mp.length > call.getParameterTypes().length) {
                call = m;
            }
        }
        if (call == null) return null;
        Class<?>[] p = call.getParameterTypes();
        Object[] args = new Object[p.length];
        // String slots in order across the known shapes:
        // a leading calling package (only when there is no
        // AttributionSource), the authority (only in the
        // five argument shapes), the method, then the arg
        // (always null here). Filled by position below.
        boolean hasAttribution = p.length > 0 && p[0].getName()
            .equals("android.content.AttributionSource");
        int stringSlot = 0;
        for (int i = 0; i < p.length; i++) {
            if (p[i].getName().equals(
                    "android.content.AttributionSource")) {
                args[i] = attributionSource();
                if (args[i] == null) return null;
            } else if (p[i] == String.class) {
                int slot = stringSlot++;
                if (!hasAttribution && slot == 0) {
                    args[i] = "com.android.shell";
                } else if (p.length >= 5 && slot
                        == (hasAttribution ? 0 : 1)) {
                    args[i] = IAlpha83Privilege.AUTHORITY;
                } else if (slot == (hasAttribution ? 1
                        : (p.length >= 5 ? 2 : 1))) {
                    args[i] = Alpha83PrivilegeProvider
                        .METHOD_SET_BINDER;
                } else {
                    args[i] = null;
                }
            } else if (p[i] == Bundle.class) {
                args[i] = extras;
            } else {
                args[i] = null;
            }
        }
        Object out = call.invoke(provider, args);
        return out instanceof Bundle ? (Bundle) out : null;
    }

    /** Hands the binder to the app provider. */
    private static boolean deliver(Context ctx,
                                   Alpha83PrivilegeBinder binder) {
        Object provider = acquireProvider();
        if (provider == null) return false;
        try {
            Bundle extras = new Bundle();
            extras.putBinder(
                Alpha83PrivilegeProvider.KEY_BINDER, binder);
            Bundle out = callProvider(provider, extras);
            return out != null && out.getInt("accepted", 0) == 1;
        } catch (Throwable t) {
            Throwable cause = t.getCause() != null
                ? t.getCause() : t;
            log("delivery attempt failed ("
                + cause.getClass().getSimpleName() + ": "
                + cause.getMessage() + ")");
            return false;
        }
    }
}
