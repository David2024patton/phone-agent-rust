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

    /** The one child process this app ever holds a
     *  handle to: the root road's su invocation, alive
     *  only while startRoot waits on it (0.36.129). The
     *  wireless road, the launch road, starts the server
     *  detached over the ADB shell channel, so the
     *  server process is the shell identity's child, not
     *  ours, and no handle to it exists here. */
    private static volatile Process inFlightStarter;

    /**
     * The child-process step of the opening gate
     * watchdog's ladder (0.36.129): destroy the starter
     * process if one is in flight. Returns whether a
     * process was destroyed. On the launch road this is
     * expected to answer false: the handle exists only
     * for the root road's transient su process, and the
     * watchdog's record says so rather than pretending
     * the detached server was killed. The server itself
     * is never the target here: it is not what hangs,
     * and killing it would not clear a stuck call in
     * this process.
     */
    public static boolean destroyInFlightStarter() {
        Process proc = inFlightStarter;
        if (proc == null) return false;
        try {
            proc.destroy();
            return true;
        } catch (Throwable t) {
            return false;
        }
    }

    /** Start the server on the root road. */
    public static Result startRoot(Context ctx) {
        try {
            return startRootRoad(ctx);
        } finally {
            inFlightStarter = null;
        }
    }

    private static Result startRootRoad(Context ctx) {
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
            inFlightStarter = proc;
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

    /** How long the fixed-port switch verification
     *  polls for the target port to accept, and its
     *  step (the adb-auto-enable verify shape). */
    private static final long FIXED_PORT_VERIFY_MS = 5_000L;
    private static final long FIXED_PORT_POLL_MS = 500L;

    /**
     * The fixed-port switch (0.36.127, the
     * adb-auto-enable take; runs only when the named
     * setting privilege_fixed_port_enabled is on):
     * ask adbd, over the same authenticated session
     * the starter rides, to restart on the fixed TCP
     * port ("tcpip:NNNN"), then verify the fixed port
     * accepts a connection. The switch restarts adbd;
     * the detached server process survives it, as it
     * survives the starter's own disconnect. Returns
     * a plain word: "switched", "not_accepting", or
     * the connect road's reason word.
     */
    public static String switchToTcpip(PrivilegeAdbKey key,
                                       int connectPort,
                                       int fixedPort) {
        PrivilegeConnect.Result run = PrivilegeConnect.runService(
            key, connectPort, "tcpip:" + fixedPort, 10_000);
        if (!run.ok && !"ran".equals(run.reasonWord)) {
            // The restart commonly closes the stream
            // without a clean finish; the verify below
            // is the real test either way.
            try {
                Core.nativeDiag("privilege bridge: tcpip"
                    + " request ended " + run.reasonWord);
            } catch (Throwable ignored) {}
        }
        long deadline = System.currentTimeMillis()
            + FIXED_PORT_VERIFY_MS;
        while (System.currentTimeMillis() < deadline) {
            if (portAccepts(fixedPort)) return "switched";
            try { Thread.sleep(FIXED_PORT_POLL_MS); }
            catch (Throwable ignored) {}
        }
        return portAccepts(fixedPort)
            ? "switched" : "not_accepting";
    }

    /** One bare TCP connect test against 127.0.0.1. */
    public static boolean portAccepts(int port) {
        java.net.Socket socket = new java.net.Socket();
        try {
            socket.connect(
                new java.net.InetSocketAddress("127.0.0.1", port),
                500);
            return true;
        } catch (Throwable t) {
            return false;
        } finally {
            try { socket.close(); } catch (Throwable ignored) {}
        }
    }

    /**
     * The TCL AUTO_START app-op (0.36.127, from
     * adb-auto-enable's ensureTclAutoStart): on TCL
     * builds, an app the boot policy protects can
     * still be denied the AUTO_START op, which the
     * boot road needs. Through the same ADB shell
     * channel the starter rides, set the op for
     * Alpha83 and read it back. Returns a plain word:
     * "allowed", "not_allowed", or the connect road's
     * reason word. Runs only where the TCL policy
     * provider exists; the caller gates on that.
     */
    public static String ensureTclAutoStart(PrivilegeAdbKey key,
                                            int connectPort,
                                            String packageName) {
        PrivilegeConnect.Result set = PrivilegeConnect.runShell(
            key, connectPort,
            "appops set --uid " + packageName + " AUTO_START allow",
            10_000);
        if (!set.ok) return set.reasonWord;
        PrivilegeConnect.Result get = PrivilegeConnect.runShell(
            key, connectPort,
            "appops get --uid " + packageName + " AUTO_START",
            10_000);
        if (!get.ok) return get.reasonWord;
        return get.outputTail.contains("allow")
            ? "allowed" : "not_allowed";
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
