package net.itak.phoneagent;

/**
 * The transport choice inside the one privilege module
 * (0.36.59), mirroring transport.rs in
 * core/29-privilege-bridge. There is one control stack;
 * it picks a transport per call:
 *
 *   OWN_SERVER        Alpha83's own privileged server,
 *                     first in AUTO.
 *   SHIZUKU_FALLBACK  the external fallback, reached
 *                     through the existing guarded
 *                     ShizukuShim, second in AUTO. A
 *                     transport inside this module,
 *                     never a second stack.
 *   NONE              nothing can run the call now.
 *
 * The pick is the named privilege_transport setting in
 * core/01-config (AUTO, OWN_SERVER, SHIZUKU_FALLBACK),
 * mirrored here as the stored word the shell reads from
 * its own preferences file "privilege-bridge", key
 * "transport", default AUTO. At landing this joins the
 * NG35 install-method setting from release 0.36.37: the
 * exact join points are recorded in DRIFT-0.36.59.
 */
public enum PrivilegeTransport {
    OWN_SERVER,
    SHIZUKU_FALLBACK,
    NONE;

    static final String PREFS_FILE = "privilege-bridge";
    static final String KEY_TRANSPORT = "transport";

    /** The stored pick word, AUTO when nothing valid is
     *  stored. */
    public static String pick(android.content.Context ctx) {
        try {
            String stored = ctx.getSharedPreferences(
                    PREFS_FILE, android.content.Context.MODE_PRIVATE)
                .getString(KEY_TRANSPORT, "AUTO");
            if ("OWN_SERVER".equals(stored)
                    || "SHIZUKU_FALLBACK".equals(stored)
                    || "AUTO".equals(stored)) {
                return stored;
            }
        } catch (Throwable ignored) {}
        return "AUTO";
    }

    /**
     * Chooses the transport for one call from measured
     * facts. ownReady means the own server measured at a
     * privileged level with permission granted;
     * fallbackReady means the external fallback is
     * installed, running, and already granted.
     */
    public static PrivilegeTransport choose(String pick,
                                            boolean ownReady,
                                            boolean fallbackReady) {
        if ("OWN_SERVER".equals(pick)) {
            return ownReady ? OWN_SERVER : NONE;
        }
        if ("SHIZUKU_FALLBACK".equals(pick)) {
            return fallbackReady ? SHIZUKU_FALLBACK : NONE;
        }
        if (ownReady) return OWN_SERVER;
        if (fallbackReady) return SHIZUKU_FALLBACK;
        return NONE;
    }

    /** Chooses from live facts measured on the spot. */
    public static PrivilegeTransport chooseLive(
            android.content.Context ctx) {
        boolean ownReady = false;
        try {
            int uid = Alpha83PrivilegeClient.serverUid(ctx);
            ownReady = uid >= 0
                && PrivilegeLevel.fromUid(uid).isPrivileged()
                && Alpha83PrivilegeClient.checkPermission(ctx);
        } catch (Throwable ignored) {}
        boolean fallbackReady = false;
        try {
            fallbackReady = ShizukuShim.isReady();
        } catch (Throwable ignored) {}
        PrivilegeTransport chosen =
            choose(pick(ctx), ownReady, fallbackReady);
        try {
            Core.nativeDiag("privilege bridge: transport "
                + chosen.name() + " (own ready " + ownReady
                + ", fallback ready " + fallbackReady + ")");
            Core.nativePulse("privilege_transport_chosen");
        } catch (Throwable ignored) {}
        return chosen;
    }
}
