package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;
import android.provider.Settings;

import org.json.JSONObject;

/**
 * The privilege bridge start flow's shell side: it
 * measures the facts, steps the core policy
 * (Core.nativePrivilegeStep), runs the platform
 * halves (PrivilegePairing, PrivilegeStarter), and
 * keeps the flow's small state in its own
 * SharedPreferences file: the state word, whether a
 * pairing is stored, and the boot count at pairing.
 *
 * The pairing code passes through pair() as a char
 * array on its way to PrivilegePairing and is wiped
 * there; it is never stored, never put in the
 * facts, and never crosses the Core seam (the core
 * policy has no field for it by design).
 *
 * Pairing persistence across a reboot lives here:
 * the paired flag and the ADB key survive, the boot
 * count does not match after a reboot, and that
 * mismatch is what steps the policy into the
 * StoppedByReboot state. The raise from there is
 * automatic at the next app start
 * (Alpha83PrivilegeAutoStart), with no tap and no
 * new pairing code; the manual roads in this class
 * are the recovery path when the raise fails.
 */
public final class PrivilegeFlow {

    public static final String KEY_STATE = "state_word";
    public static final String KEY_PAIRED = "pairing_stored";
    public static final String KEY_PAIRED_BOOT = "paired_boot_count";

    private PrivilegeFlow() {}

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PrivilegeProbe.PREFS,
            Context.MODE_PRIVATE);
    }

    /** The stored state word, defaulting to the
     *  unpaired state. */
    public static String stateWord(Context ctx) {
        try {
            return prefs(ctx).getString(KEY_STATE, "not_paired");
        } catch (Throwable t) {
            return "not_paired";
        }
    }

    /** Whether a pairing is stored for Alpha83. */
    public static boolean pairingStored(Context ctx) {
        try {
            return prefs(ctx).getBoolean(KEY_PAIRED, false);
        } catch (Throwable t) {
            return false;
        }
    }

    /** The facts JSON the policy steps on, measured
     *  now. No field can carry the pairing code. */
    public static JSONObject factsJson(Context ctx) {
        JSONObject facts = new JSONObject();
        try {
            SharedPreferences p = prefs(ctx);
            facts.put("server_alive", PrivilegeProbe.serverAlive(ctx));
            facts.put("pairing_stored",
                p.getBoolean(KEY_PAIRED, false));
            facts.put("boot_count", ShizukuShim.bootCount(ctx));
            if (p.contains(KEY_PAIRED_BOOT)) {
                facts.put("paired_boot_count",
                    p.getInt(KEY_PAIRED_BOOT, 0));
            }
            facts.put("root_available", PrivilegeStarter.rootAvailable());
            facts.put("reported_level",
                PrivilegeProbe.reportedLevelWord(ctx));
            facts.put("wireless_debugging_on", wirelessDebuggingOn(ctx));
            facts.put("reported_port", 0);
        } catch (Throwable ignored) {}
        return facts;
    }

    /** Wireless debugging's own switch, read from
     *  global settings where the system keeps it. */
    public static boolean wirelessDebuggingOn(Context ctx) {
        try {
            return Settings.Global.getInt(ctx.getContentResolver(),
                "adb_wifi_enabled", 0) == 1;
        } catch (Throwable t) {
            return false;
        }
    }

    /** Step the policy once with the measured facts,
     *  persist the state it lands in, send its
     *  telemetry event name through the one pulse
     *  road, and hand the step JSON back. */
    public static JSONObject step(Context ctx, String eventWord) {
        try {
            String text = Core.nativePrivilegeStep(stateWord(ctx),
                eventWord, factsJson(ctx).toString());
            if (text == null) return new JSONObject();
            JSONObject step = new JSONObject(text);
            String state = step.optString("state", "");
            if (!state.isEmpty()) {
                prefs(ctx).edit().putString(KEY_STATE, state).apply();
            }
            String eventName = step.optString("event_name", "");
            if (!eventName.isEmpty()) {
                try { Core.nativePulse(eventName); }
                catch (Throwable ignored) {}
            }
            String diag = step.optString("diag_line", "");
            if (!diag.isEmpty()) {
                try { Core.nativeDiag(diag); } catch (Throwable ignored) {}
            }
            return step;
        } catch (Throwable t) {
            return new JSONObject();
        }
    }

    /** On a surface opening: notice a reboot (the
     *  boot count moved past the paired boot count)
     *  and step the policy into its planned state. */
    public static JSONObject refresh(Context ctx) {
        try {
            SharedPreferences p = prefs(ctx);
            int boot = ShizukuShim.bootCount(ctx);
            int pairedBoot = p.getInt(KEY_PAIRED_BOOT, 0);
            if (p.getBoolean(KEY_PAIRED, false)
                    && pairedBoot > 0 && boot > pairedBoot
                    && !PrivilegeProbe.serverAlive(ctx)) {
                return step(ctx, "reboot_noticed");
            }
        } catch (Throwable ignored) {}
        return null;
    }

    /** The pairing road: step, run the exchange,
     *  record the pairing on success, step again.
     *  The code array is wiped by the pairing class
     *  before this returns. */
    public static JSONObject pair(Context ctx, int pairingPort,
                                  char[] code) {
        step(ctx, "pair_requested");
        PrivilegeAdbKey key = PrivilegeAdbKey.loadOrCreate(ctx);
        int timeoutMs = pairingTimeoutMs(ctx);
        PrivilegePairing.Result result =
            PrivilegePairing.pair(key, pairingPort, code, timeoutMs);
        if (result.paired) {
            SharedPreferences.Editor edit = prefs(ctx).edit();
            edit.putBoolean(KEY_PAIRED, true);
            int boot = ShizukuShim.bootCount(ctx);
            if (boot > 0) edit.putInt(KEY_PAIRED_BOOT, boot);
            edit.apply();
            return step(ctx, "pair_succeeded");
        }
        try {
            Core.nativeDiag("privilege bridge: pairing failed ("
                + result.reasonWord + ")");
        } catch (Throwable ignored) {}
        return step(ctx, "pair_failed");
    }

    /** The wireless start road: the recovery road
     *  by hand, and the same road the launch
     *  auto-start raises on (Alpha83Privilege-
     *  AutoStart calls the starter half of this
     *  shape after its own auto_start_requested
     *  step). The stored pairing means no code is
     *  involved either way. */
    public static JSONObject startWireless(Context ctx, int connectPort) {
        step(ctx, "start_requested");
        PrivilegeAdbKey key = PrivilegeAdbKey.loadOrCreate(ctx);
        PrivilegeStarter.Result result =
            PrivilegeStarter.startWireless(ctx, key, connectPort);
        if (result.started) {
            afterStart(ctx, key, connectPort);
            step(ctx, "connect_succeeded");
            return step(ctx, "starter_succeeded");
        }
        try {
            Core.nativeDiag("privilege bridge: start failed ("
                + result.reasonWord + ")");
        } catch (Throwable ignored) {}
        if ("connect_failed".equals(result.reasonWord)
                || result.reasonWord.startsWith("connect_failed")
                || "no_handshake".equals(result.reasonWord)
                || "auth_not_accepted".equals(result.reasonWord)) {
            return step(ctx, "connect_failed");
        }
        step(ctx, "connect_succeeded");
        return step(ctx, "starter_failed");
    }

    /**
     * The post-start chain (0.36.127, the
     * adb-auto-enable take): once the server is up,
     * everything the boot road needs is prepared
     * while the bridge is known to work, so no later
     * step needs a tap:
     * - Alpha83 grants itself
     *   android.permission.WRITE_SECURE_SETTINGS
     *   through the bridge (the self-grant; the boot
     *   receiver can then turn wireless debugging
     *   back on by itself after a reboot).
     * - On a TCL build, the boot policy protection
     *   and the AUTO_START app-op, so TCL's boot
     *   rules cannot silently kill the boot road.
     * - When the named fixed-port setting is on, the
     *   tcpip switch onto the fixed port.
     * Each piece reports on the diag channel and none
     * of them can fail the start; the server is up.
     */
    private static void afterStart(Context ctx, PrivilegeAdbKey key,
                                   int connectPort) {
        PrivilegeSelfGrant.ensureGranted(ctx);
        if (PrivilegeTclAutostart.providerPresent(ctx)) {
            PrivilegeTclAutostart.apply(ctx);
            String op = PrivilegeStarter.ensureTclAutoStart(
                key, connectPort, ctx.getPackageName());
            try {
                Core.nativeDiag("privilege bridge: TCL AUTO_START"
                    + " app-op " + op);
            } catch (Throwable ignored) {}
        }
        try {
            String text = Core.nativePrivilegeConfigJson();
            JSONObject cfg = text != null
                ? new JSONObject(text) : null;
            if (cfg != null
                    && cfg.optBoolean("fixed_port_enabled", false)) {
                int fixed = cfg.optInt("fixed_port", 5555);
                String switched = PrivilegeStarter.switchToTcpip(
                    key, connectPort, fixed);
                Core.nativeDiag("privilege bridge: fixed port"
                    + " switch " + switched + " for port " + fixed);
            }
        } catch (Throwable ignored) {}
    }

    /**
     * Forget the pairing (0.36.127, the port of the
     * reference's reset control): delete the stored
     * ADB keys and every pairing fact, so the bridge
     * is back to never paired. The next raise then
     * needs the one-time Android consent pairing
     * again, which is exactly what forgetting means.
     */
    public static void forgetPairing(Context ctx) {
        PrivilegeAdbKey.deleteStored(ctx);
        SharedPreferences.Editor edit = prefs(ctx).edit();
        edit.putBoolean(KEY_PAIRED, false);
        edit.remove(KEY_PAIRED_BOOT);
        edit.putString(KEY_STATE, "not_paired");
        edit.apply();
        Alpha83PrivilegeAutoStart.forgetStarted(ctx);
        try {
            Core.nativeDiag("privilege bridge: pairing forgotten");
        } catch (Throwable ignored) {}
    }

    /** The root road, where root exists. */
    public static JSONObject startRoot(Context ctx) {
        step(ctx, "root_start_requested");
        PrivilegeStarter.Result result = PrivilegeStarter.startRoot(ctx);
        if (result.started) {
            return step(ctx, "starter_succeeded");
        }
        try {
            Core.nativeDiag("privilege bridge: root start failed ("
                + result.reasonWord + ")");
        } catch (Throwable ignored) {}
        return step(ctx, "starter_failed");
    }

    private static int pairingTimeoutMs(Context ctx) {
        try {
            String text = Core.nativePrivilegeConfigJson();
            if (text != null) {
                return new JSONObject(text)
                    .optInt("pairing_timeout_ms", 120000);
            }
        } catch (Throwable ignored) {}
        return 120000;
    }
}
