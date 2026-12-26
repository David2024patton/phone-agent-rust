package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONObject;

/**
 * GitHub toolchain provisioning (NG29): the Java half of
 * module 29-github-provision.
 *
 * The signed-in GitHub token's master copy lives in
 * KeyVault. The workspace Bash and git flows cannot read
 * the vault, so on every app start and every sign-in state
 * change this class reads the token from KeyVault and
 * hands it across the Core seam to the Rust provisioning
 * module, which materializes the toolchain copies (the
 * 0600 token file, the gh hosts file, and the gitconfig
 * credential rewrite) under the toolchain prefix. With no
 * token stored, the same call removes the auth files:
 * sign-out deprovisions.
 *
 * The token is never logged, never put in a diagnostic
 * line, and never shown. Diagnostics and pulses here carry
 * the provisioning event name and counts only. A failure
 * never blocks app start or a sign-in: provisioning is
 * retried on the next start or state change.
 */
public final class GithubProvisioning {
    private GithubProvisioning() {}

    private static void diag(String msg) {
        try { Core.nativeDiag(msg); } catch (Throwable ignored) {}
    }

    private static void pulse(String event) {
        try { Core.nativePulse(event); } catch (Throwable ignored) {}
    }

    /**
     * Runs one provisioning pass on a background thread,
     * for app start and sign-in state changes. Never
     * throws and never blocks the caller.
     */
    public static void syncAsync(final Context ctx) {
        final Context app = ctx.getApplicationContext();
        new Thread(() -> sync(app), "github-provision").start();
    }

    /**
     * One provisioning pass, on the caller's thread: read
     * the vault token and hand it to the native module.
     * An absent token deprovisions.
     */
    static void sync(Context ctx) {
        String token = null;
        try {
            token = KeyVault.get(ctx, GithubActivity.TOKEN_RECORD);
        } catch (Throwable t) {
            diag("github provision: vault read failed: "
                + t.getClass().getSimpleName());
            return;
        }
        try {
            String out = Core.nativeGithubProvision(
                token == null ? "" : token);
            JSONObject o = new JSONObject(out == null ? "" : out);
            boolean ok = o.optBoolean("ok", false);
            String event = o.optString("event", "");
            if (!event.isEmpty()) pulse(event);
            diag("github provision: sync finished, ok " + ok
                + ", provisioned " + o.optBoolean("provisioned", false)
                + ", written " + o.optInt("written", 0)
                + ", removed " + o.optInt("removed", 0));
        } catch (Throwable t) {
            diag("github provision: sync failed: "
                + t.getClass().getSimpleName());
        }
    }
}
