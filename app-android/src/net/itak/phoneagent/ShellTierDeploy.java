package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONObject;

import java.util.concurrent.atomic.AtomicBoolean;

/**
 * The shell-tier deploy drive (0.36.143, environment
 * series part C): the production flow that runs the
 * deployed-copy machinery part B built.
 *
 * The environment core stages the prefix and builds
 * three scripts (Core.nativeLinuxEnvDeployPlanJson);
 * this driver runs them through the privilege bridge
 * (PrivilegedControl, the app's own server transport)
 * in order: the check script (is the deployed copy
 * current?), the deploy script when it is stale
 * (replace the copy whole, stamp its tag last), and
 * the auth sync script (carry the app prefix's
 * provisioned gitconfig into the deployed copy, so
 * the shell tier's git uses the same credential
 * rewrite as the app tier).
 *
 * The scripts are never logged, never shown, and
 * never stored: the auth script carries a credential
 * by construction. Diagnostics carry the state word
 * and exit codes only. One drive runs at a time;
 * a second caller hears "busy" and the standing
 * drive finishes the job.
 */
public final class ShellTierDeploy {
    private ShellTierDeploy() {}

    /** How long one bridge exec may run: the check is
     *  quick; a deploy untars the whole prefix. */
    public static final long CHECK_TIMEOUT_MS = 30_000L;
    public static final long DEPLOY_TIMEOUT_MS = 600_000L;
    /** Cap on one bridge exec's captured output. */
    public static final int EXEC_MAX_OUTPUT_CHARS = 4096;

    // State words a drive can end in.
    public static final String STATE_CURRENT = "current";
    public static final String STATE_DEPLOYED = "deployed";
    public static final String STATE_NOT_INSTALLED = "not_installed";
    public static final String STATE_DISABLED = "disabled";
    public static final String STATE_BRIDGE_DOWN = "bridge_down";
    public static final String STATE_BUSY = "busy";
    public static final String STATE_FAILED = "failed";

    /** The drive's ending: a state word and a plain
     *  detail sentence safe to show. */
    public interface Callback {
        void onDone(String state, String detail);
    }

    private static final AtomicBoolean RUNNING =
        new AtomicBoolean(false);

    private static void diag(String msg) {
        try { Core.nativeDiag(msg); } catch (Throwable ignored) {}
    }

    private static void pulse(String event) {
        try { Core.nativePulse(event); } catch (Throwable ignored) {}
    }

    /**
     * Drive one deploy pass on a background thread:
     * stage and plan in the core, then check, deploy,
     * and auth-sync through the bridge. The callback
     * fires on the drive thread.
     */
    public static void ensureAsync(final Context ctx,
            final Callback callback) {
        if (!RUNNING.compareAndSet(false, true)) {
            if (callback != null) {
                callback.onDone(STATE_BUSY,
                    "A shell-tier deploy is already running.");
            }
            return;
        }
        final Context app = ctx.getApplicationContext();
        new Thread(() -> {
            try {
                runDrive(app, callback);
            } finally {
                RUNNING.set(false);
            }
        }, "shell-tier-deploy").start();
    }

    private static void runDrive(Context ctx, Callback callback) {
        JSONObject plan;
        try {
            String out = Core.nativeLinuxEnvDeployPlanJson();
            if (out == null || out.isEmpty()) {
                finish(callback, STATE_FAILED,
                    "The deploy plan could not be built.");
                return;
            }
            plan = new JSONObject(out);
        } catch (Throwable t) {
            diag("shell tier deploy: plan failed: "
                + t.getClass().getSimpleName());
            finish(callback, STATE_FAILED,
                "The deploy plan could not be built.");
            return;
        }
        String state = plan.optString("state", "");
        if (STATE_NOT_INSTALLED.equals(state)) {
            finish(callback, STATE_NOT_INSTALLED,
                "The Linux environment is not installed, "
                    + "so there is nothing to deploy.");
            return;
        }
        if (STATE_DISABLED.equals(state)) {
            finish(callback, STATE_DISABLED,
                "The Linux environment is turned off.");
            return;
        }
        if (!"deploy".equals(state)) {
            String detail = plan.optString("detail", "");
            finish(callback, STATE_FAILED, detail.isEmpty()
                ? "The deploy plan could not be built."
                : detail);
            return;
        }
        if (!PrivilegedControl.isReady()) {
            // isReady fires the bridge's silent auto
            // raise; the next drive (the environment
            // screen, a later start) retries once the
            // bridge is up.
            diag("shell tier deploy: the privilege bridge "
                + "is not up, deploy deferred");
            finish(callback, STATE_BRIDGE_DOWN,
                "The privilege bridge is not up yet, so "
                    + "the shell-tier copy was not deployed.");
            return;
        }
        String checkScript = plan.optString("check_script", "");
        String deployScript = plan.optString("deploy_script", "");
        String authScript = plan.optString("auth_script", "");
        if (checkScript.isEmpty() || deployScript.isEmpty()
                || authScript.isEmpty()) {
            finish(callback, STATE_FAILED,
                "The deploy plan was incomplete.");
            return;
        }
        if (runScript(checkScript, CHECK_TIMEOUT_MS, "current")) {
            diag("shell tier deploy: the deployed copy "
                + "is already current");
            finish(callback, STATE_CURRENT,
                "The shell-tier copy is current.");
            return;
        }
        if (!runScript(deployScript, DEPLOY_TIMEOUT_MS, null)) {
            pulse("linux_env.deploy_failed");
            finish(callback, STATE_FAILED,
                "The shell-tier deploy did not finish. "
                    + "The deployed copy was left as it was.");
            return;
        }
        if (!runScript(authScript, CHECK_TIMEOUT_MS, null)) {
            pulse("linux_env.deploy_failed");
            finish(callback, STATE_FAILED,
                "The shell-tier copy was deployed, but "
                    + "the auth sync did not finish, so "
                    + "git on the shell tier runs without "
                    + "the credential rewrite until the "
                    + "next deploy.");
            return;
        }
        boolean current = runScript(checkScript,
            CHECK_TIMEOUT_MS, "current");
        pulse(current ? "linux_env.deploy_finished"
            : "linux_env.deploy_failed");
        diag("shell tier deploy: deployed, check "
            + (current ? "current" : "not current"));
        finish(callback, current ? STATE_DEPLOYED : STATE_FAILED,
            current
                ? "The shell-tier copy was deployed and "
                    + "its auth was synced."
                : "The shell-tier deploy ran, but the "
                    + "copy does not read current.");
    }

    /**
     * Run one script through the bridge as sh -c.
     * When expectWord is non-null, success also needs
     * the trimmed output to equal it (the check
     * script's "current"). The script text and its
     * output never reach a diag line: the auth script
     * carries a credential, and the habit covers all
     * three.
     */
    private static boolean runScript(String script,
            long timeoutMs, String expectWord) {
        ShellRun run;
        try {
            run = PrivilegedControl.runPrivileged(
                new String[]{"sh", "-c", script},
                timeoutMs, EXEC_MAX_OUTPUT_CHARS);
        } catch (Throwable t) {
            diag("shell tier deploy: a bridge exec failed ("
                + t.getClass().getSimpleName() + ")");
            return false;
        }
        if (run == null) {
            diag("shell tier deploy: a bridge exec was "
                + "not dispatched");
            return false;
        }
        if (run.exit != 0) {
            diag("shell tier deploy: a bridge exec "
                + "returned exit " + run.exit);
            return false;
        }
        if (expectWord != null) {
            String out = run.output == null
                ? "" : run.output.trim();
            return expectWord.equals(out);
        }
        return true;
    }

    private static void finish(Callback callback, String state,
            String detail) {
        if (callback != null) callback.onDone(state, detail);
    }
}
