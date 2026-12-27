package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.TimeUnit;

/**
 * The starter step's platform half: run the starter
 * command the core builds (Core.nativePrivilege-
 * StarterJson) on the chosen road.
 *
 * Two roads, one command shape:
 * - Wireless: the starter line runs on the ADB
 *   shell channel PrivilegeConnect opens, detached
 *   so the shell stream can close while the server
 *   stays resident, with a marker word the output
 *   must carry.
 * - Root: the same line under su, waited on with
 *   the starter timeout from the named settings.
 *
 * After either road, the start is only believed
 * when PrivilegeProbe says the server answers.
 * Results are a success flag plus a reason word;
 * command output is never logged here.
 */
public final class PrivilegeStarter {

    public static final class Result {
        public final boolean started;
        public final String reasonWord;
        Result(boolean started, String reasonWord) {
            this.started = started;
            this.reasonWord = reasonWord;
        }
    }

    private static final String MARKER = "alpha83-starter-ok";
    private static final String SERVER_LOG =
        "/data/local/tmp/alpha83-privilege-server.log";

    private PrivilegeStarter() {}

    /** The starter JSON for one road, from the
     *  core. Null when the core cannot answer. */
    private static JSONObject starterJson(Context ctx, String road) {
        try {
            String apkPath = ctx.getPackageCodePath();
            String token = newToken(ctx);
            String text = Core.nativePrivilegeStarterJson(
                road, apkPath, token);
            if (text == null) return null;
            return new JSONObject(text);
        } catch (Throwable t) {
            return null;
        }
    }

    /** One fresh start token for one start (the
     *  0.36.59 starter seam: the token the server
     *  start carries), persisted in the bridge
     *  prefs beside the launch seam's values. The
     *  token is a start nonce, not a credential and
     *  never the pairing code. */
    static String newToken(Context ctx) {
        byte[] random = new byte[16];
        new java.security.SecureRandom().nextBytes(random);
        StringBuilder sb = new StringBuilder();
        for (byte b : random) sb.append(String.format("%02x", b & 0xff));
        String token = sb.toString();
        try {
            ctx.getSharedPreferences(PrivilegeProbe.PREFS,
                    Context.MODE_PRIVATE)
                .edit().putString("start_token", token).apply();
        } catch (Throwable ignored) {}
        return token;
    }

    /** Start the server on the wireless road. */
    public static Result startWireless(Context ctx, PrivilegeAdbKey key,
                                       int connectPort) {
        JSONObject starter = starterJson(ctx, "wireless");
        if (starter == null) return new Result(false, "no_starter");
        String line = starter.optString("shell_line", "");
        int timeoutMs = starter.optInt("timeout_ms", 20000);
        if (line.isEmpty()) return new Result(false, "no_starter");
        String detached = line + " >" + SERVER_LOG + " 2>&1 & echo "
            + MARKER;
        PrivilegeConnect.Result run = PrivilegeConnect.runShell(
            key, connectPort, detached, timeoutMs);
        if (!run.ok) return new Result(false, run.reasonWord);
        if (!run.outputTail.contains(MARKER)) {
            return new Result(false, "starter_no_marker");
        }
        PrivilegeProbe.recordRoad(ctx, PrivilegeProbe.ROAD_WIRELESS);
        Alpha83PrivilegeAutoStart.recordServerStarted(ctx);
        return awaitServer(ctx);
    }

    /** Start the server on the root road. */
    public static Result startRoot(Context ctx) {
        JSONObject starter = starterJson(ctx, "root");
        if (starter == null) return new Result(false, "no_starter");
        JSONArray argvJson = starter.optJSONArray("argv");
        int timeoutMs = starter.optInt("timeout_ms", 20000);
        if (argvJson == null || argvJson.length() < 3) {
            return new Result(false, "no_starter");
        }
        try {
            String inner = argvJson.getString(2);
            String line = inner + " >" + SERVER_LOG + " 2>&1 & echo "
                + MARKER;
            Process proc = new ProcessBuilder("su", "-c", line)
                .redirectErrorStream(true)
                .start();
            StringBuilder out = new StringBuilder();
            BufferedReader reader = new BufferedReader(
                new InputStreamReader(proc.getInputStream(),
                    StandardCharsets.UTF_8));
            boolean done = proc.waitFor(timeoutMs,
                TimeUnit.MILLISECONDS);
            if (!done) {
                try { proc.destroy(); } catch (Throwable ignored) {}
                return new Result(false, "root_starter_timeout");
            }
            String row;
            while ((row = reader.readLine()) != null) {
                out.append(row);
            }
            if (out.toString().contains(MARKER)) {
                PrivilegeProbe.recordRoad(ctx,
                    PrivilegeProbe.ROAD_ROOT);
                Alpha83PrivilegeAutoStart.recordServerStarted(ctx);
                return awaitServer(ctx);
            }
            return new Result(false, "starter_no_marker");
        } catch (Throwable t) {
            return new Result(false,
                "root_failed_" + t.getClass().getSimpleName());
        }
    }

    /** True when a su binary exists on this phone,
     *  the root road's gate. */
    public static boolean rootAvailable() {
        String[] paths = {
            "/system/bin/su", "/system/xbin/su", "/sbin/su",
            "/system/sbin/su", "/vendor/bin/su",
        };
        for (String path : paths) {
            try {
                if (new java.io.File(path).exists()) return true;
            } catch (Throwable ignored) {}
        }
        return false;
    }

    /** Poll the probe briefly: the server needs a
     *  moment to come up after the starter runs. */
    private static Result awaitServer(Context ctx) {
        for (int i = 0; i < 10; i++) {
            if (PrivilegeProbe.serverAlive(ctx)) {
                return new Result(true, "server_answering");
            }
            try { Thread.sleep(500); } catch (Throwable ignored) {}
        }
        return new Result(false, "server_not_answering");
    }
}
