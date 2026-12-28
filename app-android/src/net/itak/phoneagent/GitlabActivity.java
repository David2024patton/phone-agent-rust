package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;
import android.os.Bundle;
import android.widget.EditText;
import android.widget.TextView;

import org.json.JSONObject;

/**
 * The GitLab connector screen, the GithubActivity pair
 * copied to GitLab. Signed out, it says in plain words what
 * connecting does, names the scopes read_api and read_user
 * once in plain words together with the honesty note (both
 * scopes are read-only at GitLab's side and this app builds
 * no writing tools), shows the base address (a shell preference seeded
 * from the config value gitlab_base_url, editable here so a
 * self-hosted GitLab works), and offers Connect, which opens
 * GitlabSignInSheet. Signed in, it shows the account login,
 * the last health check with its time, Check now, and
 * Disconnect.
 *
 * The access token and the refresh token live only in
 * KeyVault, under the record ids "gitlab" and
 * "gitlab_refresh". The grant deadlines (pref keys
 * expires_ms and refresh_expires_ms) and the refresh
 * failure stamp are instants, never secrets. The login (pref key gitlab_login), the
 * base address (pref key gitlab_base), and the last health
 * check are not secrets, so they live in ordinary app
 * preferences. The token is never logged and never shown.
 */
public class GitlabActivity extends ForgeBaseActivity {

    public static final String TOKEN_RECORD = "gitlab";
    public static final String REFRESH_RECORD = "gitlab_refresh";

    public static final String PREFS_FILE = "gitlab_connector";
    public static final String PREF_LOGIN = "gitlab_login";
    public static final String PREF_BASE = "gitlab_base";
    public static final String PREF_HEALTH_OK = "health_ok";
    public static final String PREF_HEALTH_DETAIL = "health_detail";
    public static final String PREF_HEALTH_MS = "health_ms";
    public static final String PREF_EXPIRES_MS = "expires_ms";
    public static final String PREF_REFRESH_EXPIRES_MS = "refresh_expires_ms";
    public static final String PREF_REFRESH_FAILED_MS = "refresh_failed_ms";

    /** Fallback copies of the
     *  gitlab_refresh_before_expiry_seconds and
     *  gitlab_refresh_failure_throttle_seconds settings
     *  defaults (60 seconds each), used by the shell's
     *  refresh due and throttle checks. The Rust refresh
     *  module owns the rule; these mirror its defaults. */
    static final long REFRESH_SKEW_MS = 60_000L;
    static final long REFRESH_THROTTLE_MS = 60_000L;

    public static final String CONFIG_BASE_KEY = "gitlab_base_url";
    public static final String DEFAULT_BASE = "https://gitlab.com";

    public static final String INTRO_TEXT =
        "Connecting signs this phone in to your GitLab "
            + "account. The app can then read your projects, "
            + "files, issues, merge requests, and pipelines "
            + "through GitLab's own sign-in, and the agent can "
            + "use those read tools in a run when you mention "
            + "GitLab. Nothing is connected until you finish "
            + "the sign-in on GitLab's page.";

    public static final String SCOPES_TEXT =
        "Scopes requested, in plain words: read_api means the "
            + "app can read your projects and their data "
            + "through the API, and read_user means the app can "
            + "read your account name and profile, so it can "
            + "show which account is connected. No other "
            + "scopes are requested. Both scopes are read-only "
            + "at GitLab's side. This app builds no writing "
            + "tools, and writing stays locked until the "
            + "approvals stage.";

    public static final String DISCONNECT_NOTE =
        "Disconnecting deletes the copy of the sign-in stored "
            + "on this phone. The authorization itself is "
            + "removed in your GitLab account settings, under "
            + "Applications, because revoking it from here "
            + "would need a secret this app deliberately does "
            + "not hold.";

    static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS_FILE,
            Context.MODE_PRIVATE);
    }

    public static boolean isSignedIn(Context ctx) {
        return KeyVault.get(ctx, TOKEN_RECORD) != null;
    }

    public static String savedLogin(Context ctx) {
        return prefs(ctx).getString(PREF_LOGIN, "");
    }

    /** The base address: the shell preference when one is
     *  saved, else the config value gitlab_base_url, else
     *  the gitlab.com default. Never carries a trailing
     *  slash. */
    public static String savedBase(Context ctx) {
        String saved = prefs(ctx).getString(PREF_BASE, "");
        if (saved != null && !saved.trim().isEmpty()) {
            return trimSlash(saved);
        }
        return trimSlash(configString(CONFIG_BASE_KEY, DEFAULT_BASE));
    }

    static void saveBase(Context ctx, String base) {
        prefs(ctx).edit().putString(PREF_BASE, trimSlash(base)).apply();
    }

    /** Saves the OAuth grant deadlines after a device
     *  flow sign-in or a refresh: when the access token
     *  expires and when the refresh token expires, in
     *  ordinary preferences (instants, never token
     *  values). A zero lifetime clears that deadline,
     *  and saving a grant clears the failure stamp. */
    static void saveGrant(Context ctx, long expiresInSecs,
                          long refreshExpiresInSecs) {
        long now = System.currentTimeMillis();
        prefs(ctx).edit()
            .putLong(PREF_EXPIRES_MS,
                expiresInSecs > 0 ? now + expiresInSecs * 1000L : 0)
            .putLong(PREF_REFRESH_EXPIRES_MS,
                refreshExpiresInSecs > 0
                    ? now + refreshExpiresInSecs * 1000L : 0)
            .remove(PREF_REFRESH_FAILED_MS)
            .apply();
    }

    static void saveIdentity(Context ctx, String login) {
        if (login != null) {
            prefs(ctx).edit().putString(PREF_LOGIN, login).apply();
        }
    }

    static void saveHealth(Context ctx, boolean ok, String detail) {
        saveHealth(prefs(ctx), PREF_HEALTH_OK, PREF_HEALTH_DETAIL,
            PREF_HEALTH_MS, ok, detail);
    }

    static void clearSession(Context ctx) {
        KeyVault.remove(ctx, TOKEN_RECORD);
        KeyVault.remove(ctx, REFRESH_RECORD);
        SharedPreferences p = prefs(ctx);
        String base = p.getString(PREF_BASE, "");
        p.edit().clear().apply();
        if (base != null && !base.isEmpty()) saveBase(ctx, base);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        buildChrome("GitLab");
        diag("gitlab connector opened");
        refresh();
    }

    @Override
    protected void onResume() {
        super.onResume();
        refreshIfNeeded();
        refresh();
    }

    /** The refresh road (0.36.105, U23): when the stored
     *  sign-in's access token expires inside the skew
     *  window and a refresh token is stored, redeem it
     *  and rotate the stored pair. A failure is throttled
     *  for the throttle window and never signs the user
     *  out by itself; the health check remains the
     *  surface that reports a dead sign-in. */
    private void refreshIfNeeded() {
        SharedPreferences p = prefs(this);
        long expires = p.getLong(PREF_EXPIRES_MS, 0);
        long now = System.currentTimeMillis();
        if (expires <= 0 || expires > now + REFRESH_SKEW_MS) return;
        long failed = p.getLong(PREF_REFRESH_FAILED_MS, 0);
        if (failed > 0 && now - failed < REFRESH_THROTTLE_MS) return;
        final String refresh = KeyVault.get(this, REFRESH_RECORD);
        if (refresh == null || refresh.isEmpty()) return;
        final String base = savedBase(this);
        new Thread(() -> {
            boolean ok = false;
            try {
                String out = Core.nativeGitlabRefresh(refresh, base);
                JSONObject o = new JSONObject(out == null ? "" : out);
                if ("done".equals(o.optString("status", ""))) {
                    String access = o.optString("access_token", "");
                    String rotated = o.optString("refresh_token", "");
                    if (!access.isEmpty()) {
                        KeyVault.put(GitlabActivity.this,
                            TOKEN_RECORD, access);
                        if (!rotated.isEmpty()) {
                            KeyVault.put(GitlabActivity.this,
                                REFRESH_RECORD, rotated);
                        }
                        saveGrant(GitlabActivity.this,
                            o.optLong("expires_in", 0),
                            o.optLong("refresh_token_expires_in", 0));
                        ok = true;
                    }
                }
            } catch (Throwable th) {
                diag("gitlab: refresh call failed: "
                    + th.getClass().getSimpleName());
            }
            if (ok) {
                pulse("gitlab_refresh_ok");
                diag("gitlab: refresh redeemed, tokens rotated");
                runOnUiThread(this::refresh);
            } else {
                prefs(GitlabActivity.this).edit()
                    .putLong(PREF_REFRESH_FAILED_MS,
                        System.currentTimeMillis())
                    .apply();
                pulse("gitlab_refresh_fail");
                diag("gitlab: refresh failed, will retry after the throttle");
            }
        }, "gitlab-refresh").start();
    }

    private void refresh() {
        if (content == null) return;
        content.removeAllViews();
        if (isSignedIn(this)) {
            buildSignedIn();
        } else {
            buildSignedOut();
        }
    }

    private void buildSignedOut() {
        content.addView(bodyText(INTRO_TEXT));
        content.addView(bodyText(SCOPES_TEXT));
        content.addView(bodyText(
            "Base address. Leave this as gitlab.com, or change "
                + "it to your own GitLab instance."));
        final EditText baseInput = field("GitLab base address", false);
        baseInput.setText(savedBase(this));
        content.addView(baseInput);
        TextView connect = primaryBtn("Connect");
        connect.setOnClickListener(v -> {
            String base = baseInput.getText().toString().trim();
            if (!base.isEmpty()) saveBase(GitlabActivity.this, base);
            GitlabSignInSheet.show(GitlabActivity.this, this::refresh);
        });
        content.addView(connect);
    }

    private void buildSignedIn() {
        String login = savedLogin(this);
        content.addView(bodyText(login == null || login.isEmpty()
            ? "Signed in to GitLab."
            : "Signed in as " + login + "."));
        content.addView(bodyText("Base address: " + savedBase(this) + "."));
        content.addView(bodyText(healthLine(prefs(this), PREF_HEALTH_OK,
            PREF_HEALTH_DETAIL, PREF_HEALTH_MS)));
        TextView check = secondaryBtn("Check now");
        check.setOnClickListener(v -> runHealthCheck());
        content.addView(check);
        TextView disconnect = secondaryBtn("Disconnect");
        disconnect.setOnClickListener(v -> {
            clearSession(GitlabActivity.this);
            diag("gitlab: disconnected, local copy deleted");
            pulse("gitlab_disconnected");
            refresh();
        });
        content.addView(disconnect);
        content.addView(bodyText(DISCONNECT_NOTE));
    }

    private void runHealthCheck() {
        final String token = KeyVault.get(this, TOKEN_RECORD);
        if (token == null) {
            refresh();
            return;
        }
        final String base = savedBase(this);
        new Thread(() -> {
            boolean ok = false;
            String detail = "";
            String login = "";
            try {
                String out = Core.nativeGitlabHealth(token, base);
                JSONObject o = new JSONObject(out == null ? "" : out);
                ok = o.optBoolean("ok", false);
                detail = o.optString("detail", "");
                login = o.optString("login", "");
            } catch (Throwable t) {
                diag("gitlab: health check failed: "
                    + t.getClass().getSimpleName());
                detail = "The check could not run on this phone.";
            }
            if (!login.isEmpty()) saveIdentity(GitlabActivity.this, login);
            saveHealth(GitlabActivity.this, ok, detail);
            pulse(ok ? "gitlab_health_ok" : "gitlab_health_fail");
            diag("gitlab: health check " + (ok ? "ok" : "failed"));
            runOnUiThread(this::refresh);
        }, "gitlab-health").start();
    }
}
