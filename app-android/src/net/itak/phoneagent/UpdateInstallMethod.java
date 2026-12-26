package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

/**
 * The self-update install method (NG35): how a verified update
 * APK gets installed. Four values, in the original's
 * declaration order, with the original's labels:
 *
 *   AUTO    "Automatic"         try an already-authorized
 *                               privileged route; when none is
 *                               dispatched, use the system
 *                               installer.
 *   ROOT    "Root"              install silently through root.
 *   SHIZUKU "Shizuku"           install silently through
 *                               Shizuku.
 *   SYSTEM  "Android installer" the system installer, where
 *                               the user taps Install.
 *
 * The pick is persisted exactly where the original persists
 * it: SharedPreferences file "update-installation", key
 * "method", default AUTO, and an unparseable stored value
 * falls back to AUTO. The core's named setting
 * update_install_method (core/01-config settings) carries the
 * same default. A change is refused while a download or an
 * install is in flight, the way the original's setInstallMethod
 * is a no-op during Downloading or Installing: set() answers
 * false then and the stored value does not move.
 */
public enum UpdateInstallMethod {
    AUTO("Automatic"),
    ROOT("Root"),
    SHIZUKU("Shizuku"),
    SYSTEM("Android installer");

    /** The settings row header, verbatim from the original. */
    public static final String HEADER = "Installation method";

    /** The hint under the settings dropdown, verbatim. */
    public static final String HINT =
        "Automatic uses enabled, already-authorized device access. "
            + "If unavailable, it opens Android installer. "
            + "A dispatched install is never automatically retried.";

    /** The error shown when an explicitly picked privileged
     *  method has no route available, verbatim. */
    public static final String ERROR_UNAVAILABLE =
        "The selected install method is unavailable. Connect it in "
            + "device access settings, or choose Android installer.";

    /** The error shown when the system installer leg cannot run
     *  because installs from this source are not allowed,
     *  verbatim. */
    public static final String ERROR_NEED_INSTALL_PERMISSION =
        "Allow installs from this source to continue. Grant it, "
            + "then tap Update again.";

    /** The terminal error for a dispatched privileged install
     *  that did not confirm, verbatim. A dispatched install is
     *  never replayed and never falls back. */
    public static final String ERROR_NOT_CONFIRMED =
        "Installation was not confirmed. Check the app version "
            + "before retrying; the install was not replayed.";

    static final String PREFS_FILE = "update-installation";
    static final String KEY_METHOD = "method";

    public final String label;

    UpdateInstallMethod(String label) {
        this.label = label;
    }

    /** Parses a stored value; anything unparseable is AUTO. */
    public static UpdateInstallMethod parse(String stored) {
        if (stored != null) {
            for (UpdateInstallMethod m : values()) {
                if (m.name().equals(stored)) return m;
            }
        }
        return AUTO;
    }

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS_FILE,
            Context.MODE_PRIVATE);
    }

    /** The stored method, AUTO when nothing valid is stored. */
    public static UpdateInstallMethod get(Context ctx) {
        return parse(prefs(ctx).getString(KEY_METHOD, AUTO.name()));
    }

    /**
     * Stores a new method. Refused (false, nothing stored)
     * while an update download or install is in flight.
     */
    public static boolean set(Context ctx, UpdateInstallMethod method) {
        if (method == null) return false;
        if (Updater.isUpdateInFlight()) {
            Core.nativeDiag("update install method: change to "
                + method.name() + " refused while an update is "
                + "downloading or installing");
            return false;
        }
        prefs(ctx).edit().putString(KEY_METHOD, method.name()).apply();
        Core.nativeDiag("update install method: set to "
            + method.name());
        try {
            Core.nativePulse("update_install_method_set");
        } catch (Throwable ignored) {}
        return true;
    }
}
