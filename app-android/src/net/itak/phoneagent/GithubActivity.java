package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.content.SharedPreferences;
import android.os.Bundle;
import android.text.InputType;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONObject;

import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * The GitHub connector screen. Signed out, it says in plain
 * words what connecting does, names the scopes in plain words,
 * carries the honesty line about the one repo scope verbatim,
 * and offers Connect, which opens GithubSignInSheet. Signed
 * in, it shows the account login, the scopes granted, the
 * last health check result with its time, a Check now button,
 * and Disconnect.
 *
 * The access token and the refresh token live only in
 * KeyVault, under the record ids "github" and
 * "github_refresh". The login, the granted scopes, and the
 * last health check result are not secrets, so they live in
 * ordinary app preferences. The token is never logged, never
 * put in a diagnostic line, and never shown.
 */
public class GithubActivity extends Activity {

    public static final String TOKEN_RECORD = "github";
    public static final String REFRESH_RECORD = "github_refresh";

    public static final String PREFS_FILE = "github_connector";
    public static final String PREF_LOGIN = "login";
    public static final String PREF_SCOPES = "scopes";
    public static final String PREF_HEALTH_OK = "health_ok";
    public static final String PREF_HEALTH_DETAIL = "health_detail";
    public static final String PREF_HEALTH_MS = "health_ms";
    public static final String PREF_OAUTH = "oauth";
    public static final String PREF_EXPIRES_MS = "expires_ms";
    public static final String PREF_REFRESH_EXPIRES_MS = "refresh_expires_ms";
    public static final String PREF_REFRESH_FAILED_MS = "refresh_failed_ms";

    /** Fallback copies of the github_refresh_before_expiry_seconds
     *  and github_refresh_failure_throttle_seconds settings
     *  defaults (60 seconds each), used by the shell's refresh
     *  due and throttle checks. The Rust refresh module owns
     *  the rule; these mirror its default values. */
    static final long REFRESH_SKEW_MS = 60_000L;
    static final long REFRESH_THROTTLE_MS = 60_000L;

    public static final String PAT_INTRO_TEXT =
        "Or use a personal access token: paste one from "
            + "github.com/settings/tokens. The token is checked "
            + "with GitHub before anything is stored, and it is "
            + "stored only in this phone's key vault.";
    public static final String PAT_HINT = "Paste your personal access token";
    public static final String PAT_BUTTON = "Connect with token";

    public static final String HONESTY_LINE =
        "GitHub grants one repo scope that covers reading and writing. "
            + "This app builds no writing tools, and writing stays "
            + "locked until the approvals stage.";

    public static final String INTRO_TEXT =
        "Connecting signs this phone in to your GitHub account. "
            + "The app can then read your repositories, issues, and "
            + "pull requests through GitHub's own sign-in, and the "
            + "agent can use those read tools in a run when you "
            + "mention GitHub. Nothing is connected until you "
            + "finish the sign-in on GitHub's page.";

    public static final String SCOPES_TEXT =
        "Scopes requested, in plain words: repo means the app can "
            + "read your repositories, including private ones. "
            + "workflow means the app can read and update GitHub "
            + "Actions workflow files. offline access means GitHub "
            + "may hand back a refresh token, so the sign-in can be "
            + "renewed without asking you to sign in again; GitHub "
            + "only sends one when this app's registration allows "
            + "expiring tokens. No other scopes are requested.";

    public static final String DISCONNECT_NOTE =
        "Disconnecting deletes the copy of the sign-in stored on "
            + "this phone. The authorization itself is removed at "
            + "github.com/settings/applications, because revoking "
            + "it from here would need a secret this app "
            + "deliberately does not hold.";

    private LinearLayout content;

    // ---- Saved state (ordinary preferences, never secrets) -------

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

    public static String savedScopes(Context ctx) {
        return prefs(ctx).getString(PREF_SCOPES, "");
    }

    /** Saves the login and scopes after a sign-in or a health
     *  check. Never call this with a token: tokens go to
     *  KeyVault only. */
    static void saveIdentity(Context ctx, String login, String scopes) {
        SharedPreferences.Editor e = prefs(ctx).edit();
        if (login != null) e.putString(PREF_LOGIN, login);
        if (scopes != null) e.putString(PREF_SCOPES, scopes);
        e.apply();
    }

    /** Saves the OAuth grant deadlines after a device flow
     *  sign-in or a refresh: which road signed in, when the
     *  access token expires, and when the refresh token
     *  expires, all in ordinary preferences (instants, never
     *  token values). A zero lifetime clears that deadline. */
    static void saveGrant(Context ctx, boolean oauth,
                          long expiresInSecs, long refreshExpiresInSecs) {
        long now = System.currentTimeMillis();
        prefs(ctx).edit()
            .putBoolean(PREF_OAUTH, oauth)
            .putLong(PREF_EXPIRES_MS,
                expiresInSecs > 0 ? now + expiresInSecs * 1000L : 0)
            .putLong(PREF_REFRESH_EXPIRES_MS,
                refreshExpiresInSecs > 0
                    ? now + refreshExpiresInSecs * 1000L : 0)
            .remove(PREF_REFRESH_FAILED_MS)
            .apply();
    }

    static void saveHealth(Context ctx, boolean ok, String detail) {
        prefs(ctx).edit()
            .putBoolean(PREF_HEALTH_OK, ok)
            .putString(PREF_HEALTH_DETAIL, detail == null ? "" : detail)
            .putLong(PREF_HEALTH_MS, System.currentTimeMillis())
            .apply();
    }

    /** Removes the tokens from KeyVault and the saved identity
     *  and health state from preferences. */
    static void clearSession(Context ctx) {
        KeyVault.remove(ctx, TOKEN_RECORD);
        KeyVault.remove(ctx, REFRESH_RECORD);
        prefs(ctx).edit().clear().apply();
    }

    static void pulse(String event) {
        try { Core.nativePulse(event); } catch (Throwable ignored) {}
    }

    static void diag(String msg) {
        try { Core.nativeDiag(msg); } catch (Throwable ignored) {}
    }

    // ---- Screen ---------------------------------------------------

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        diag("github connector opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this, "GitHub", UiTheme.COLOR_TEXT));

        content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        root.addView(content);
        refresh();

        setContentView(scroll);
    }

    @Override
    protected void onResume() {
        super.onResume();
        refreshIfNeeded();
        refresh();
    }

    /** Rebuilds the body for the current sign-in state. */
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
        content.addView(bodyText(HONESTY_LINE));

        TextView connect = UiTheme.primaryButton(this, "Connect");
        connect.setContentDescription("Connect");
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP + 6);
        connect.setLayoutParams(lp);
        connect.setOnClickListener(v ->
            GithubSignInSheet.show(this, this::refresh));
        content.addView(connect);

        content.addView(bodyText(PAT_INTRO_TEXT));
        final EditText patInput = patField();
        content.addView(patInput);
        final TextView patStatus = bodyText("");
        TextView patConnect = UiTheme.secondaryButton(this, PAT_BUTTON);
        patConnect.setContentDescription(PAT_BUTTON);
        LinearLayout.LayoutParams plp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        plp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        patConnect.setLayoutParams(plp);
        patConnect.setOnClickListener(v ->
            runPatConnect(patInput, patStatus));
        content.addView(patConnect);
        content.addView(patStatus);
    }

    /** The PAT form's token field, in the ProviderForm style:
     *  a masked single line field. The value is never logged. */
    private EditText patField() {
        EditText input = new EditText(this);
        input.setBackground(UiTheme.roundedEdge(this,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_INPUT, false));
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint(PAT_HINT);
        input.setSingleLine(true);
        input.setTextSize(UiTheme.TEXT_BODY);
        input.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        int h = UiTheme.dp(this, UiTheme.PAD_CARD);
        int v = UiTheme.dp(this, UiTheme.GAP);
        input.setPadding(h, v, h, v);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP + 6);
        input.setLayoutParams(lp);
        return input;
    }

    /** Validates the pasted token through the core, and on an
     *  ok answer stores it in KeyVault only, clears any OAuth
     *  refresh state (a PAT has no refresh road), saves the
     *  login, and rebuilds. On a refusal the plain detail
     *  shows under the form and nothing is stored. */
    private void runPatConnect(final EditText input,
                               final TextView status) {
        final String token = input.getText().toString();
        status.setText("Checking the token with GitHub...");
        new Thread(() -> {
            boolean ok = false;
            String detail = "";
            String login = "";
            try {
                String out = Core.nativeGithubConnectPat(token);
                JSONObject o = new JSONObject(out == null ? "" : out);
                ok = o.optBoolean("ok", false);
                detail = o.optString("detail", "");
                login = o.optString("login", "");
            } catch (Throwable t) {
                diag("github: PAT validation failed: "
                    + t.getClass().getSimpleName());
                detail = "The check could not run on this phone.";
            }
            if (ok) {
                KeyVault.put(GithubActivity.this, TOKEN_RECORD, token.trim());
                KeyVault.remove(GithubActivity.this, REFRESH_RECORD);
                saveIdentity(GithubActivity.this,
                    login.isEmpty() ? null : login, "");
                saveGrant(GithubActivity.this, false, 0, 0);
                saveHealth(GithubActivity.this, true, detail);
                pulse("github_pat_ok");
                diag("github: connected with a personal access token");
                runOnUiThread(this::refresh);
            } else {
                pulse("github_pat_fail");
                diag("github: PAT validation refused");
                final String shown = detail;
                runOnUiThread(() -> status.setText(shown));
            }
        }, "github-pat").start();
    }

    /** The refresh road (0.36.46, NG30): when the stored
     *  sign-in is an OAuth one whose access token expires
     *  inside the skew window and a refresh token is stored,
     *  redeem it and rotate the stored pair. A failure is
     *  throttled for the throttle window and never signs
     *  the user out by itself; the health check remains
     *  the surface that reports a dead sign-in. */
    private void refreshIfNeeded() {
        SharedPreferences p = prefs(this);
        if (!p.getBoolean(PREF_OAUTH, false)) return;
        long expires = p.getLong(PREF_EXPIRES_MS, 0);
        long now = System.currentTimeMillis();
        if (expires <= 0 || expires > now + REFRESH_SKEW_MS) return;
        long failed = p.getLong(PREF_REFRESH_FAILED_MS, 0);
        if (failed > 0 && now - failed < REFRESH_THROTTLE_MS) return;
        final String refresh = KeyVault.get(this, REFRESH_RECORD);
        if (refresh == null || refresh.isEmpty()) return;
        new Thread(() -> {
            boolean ok = false;
            try {
                String out = Core.nativeGithubRefresh(refresh);
                JSONObject o = new JSONObject(out == null ? "" : out);
                if ("done".equals(o.optString("status", ""))) {
                    String access = o.optString("access_token", "");
                    String rotated = o.optString("refresh_token", "");
                    if (!access.isEmpty()) {
                        KeyVault.put(GithubActivity.this,
                            TOKEN_RECORD, access);
                        if (!rotated.isEmpty()) {
                            KeyVault.put(GithubActivity.this,
                                REFRESH_RECORD, rotated);
                        }
                        String scope = o.optString("scope", "");
                        if (!scope.isEmpty()) {
                            saveIdentity(GithubActivity.this, null, scope);
                        }
                        saveGrant(GithubActivity.this, true,
                            o.optLong("expires_in", 0),
                            o.optLong("refresh_token_expires_in", 0));
                        ok = true;
                    }
                }
            } catch (Throwable t) {
                diag("github: refresh call failed: "
                    + t.getClass().getSimpleName());
            }
            if (ok) {
                pulse("github_refresh_ok");
                diag("github: refresh redeemed, tokens rotated");
                runOnUiThread(this::refresh);
            } else {
                prefs(GithubActivity.this).edit()
                    .putLong(PREF_REFRESH_FAILED_MS,
                        System.currentTimeMillis())
                    .apply();
                pulse("github_refresh_fail");
                diag("github: refresh failed, will retry after the throttle");
            }
        }, "github-refresh").start();
    }

    private void buildSignedIn() {
        String login = savedLogin(this);
        content.addView(bodyText(login == null || login.isEmpty()
            ? "Signed in to GitHub."
            : "Signed in as " + login + "."));

        String scopes = savedScopes(this);
        content.addView(bodyText(scopes == null || scopes.isEmpty()
            ? "Scopes granted: not recorded yet. Run Check now to "
                + "refresh the account details."
            : "Scopes granted: " + plainScopes(scopes)));

        content.addView(bodyText(healthLine()));

        TextView workspace = UiTheme.secondaryButton(this,
            "GitHub workspace");
        workspace.setContentDescription("GitHub workspace");
        LinearLayout.LayoutParams wlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        wlp.topMargin = UiTheme.dp(this, UiTheme.GAP + 6);
        workspace.setLayoutParams(wlp);
        workspace.setOnClickListener(v -> startActivity(
            new android.content.Intent(GithubActivity.this,
                GithubWorkspaceActivity.class)));
        content.addView(workspace);

        TextView check = UiTheme.secondaryButton(this, "Check now");
        check.setContentDescription("Check now");
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.topMargin = UiTheme.dp(this, UiTheme.GAP + 6);
        check.setLayoutParams(clp);
        check.setOnClickListener(v -> runHealthCheck());
        content.addView(check);

        TextView disconnect = UiTheme.secondaryButton(this, "Disconnect");
        disconnect.setContentDescription("Disconnect");
        LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        dlp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        disconnect.setLayoutParams(dlp);
        disconnect.setOnClickListener(v -> {
            clearSession(GithubActivity.this);
            // Sign-out deprovisions the toolchain files
            // (NG29): the token file and gh hosts file are
            // removed and the gitconfig rewrite is dropped.
            GithubProvisioning.syncAsync(GithubActivity.this);
            diag("github: disconnected, local copy deleted");
            pulse("github_disconnected");
            refresh();
        });
        content.addView(disconnect);

        content.addView(bodyText(DISCONNECT_NOTE));
    }

    /** The scopes string GitHub returns is a comma or space
     *  separated list; show it as a plain comma list. */
    static String plainScopes(String scopes) {
        return scopes.replace(',', ' ').trim().replaceAll("\\s+", ", ");
    }

    private String healthLine() {
        SharedPreferences p = prefs(this);
        long ms = p.getLong(PREF_HEALTH_MS, 0);
        if (ms <= 0) {
            return "Health check: not run yet on this screen.";
        }
        boolean ok = p.getBoolean(PREF_HEALTH_OK, false);
        String detail = p.getString(PREF_HEALTH_DETAIL, "");
        String when = new SimpleDateFormat("h:mm a, MMM d",
            Locale.US).format(new Date(ms));
        String line = "Last health check: " + (ok ? "ok" : "failed")
            + " at " + when + ".";
        if (detail != null && !detail.isEmpty()) line += " " + detail;
        return line;
    }

    /** Runs the health check off the UI thread, saves the
     *  result and its time, pulses the outcome, and rebuilds. */
    private void runHealthCheck() {
        final String token = KeyVault.get(this, TOKEN_RECORD);
        if (token == null) {
            diag("github: health check refused, no token stored");
            refresh();
            return;
        }
        new Thread(() -> {
            boolean ok = false;
            String detail = "";
            String login = null;
            try {
                String out = Core.nativeGithubHealth(token);
                JSONObject o = new JSONObject(out == null ? "" : out);
                ok = o.optBoolean("ok", false);
                detail = o.optString("detail", "");
                login = o.optString("login", "");
            } catch (Throwable t) {
                diag("github: health check failed: "
                    + t.getClass().getSimpleName());
                detail = "The check could not run on this phone.";
            }
            if (login != null && !login.isEmpty()) {
                saveIdentity(GithubActivity.this, login, null);
            }
            saveHealth(GithubActivity.this, ok, detail);
            pulse(ok ? "github_health_ok" : "github_health_fail");
            diag("github: health check " + (ok ? "ok" : "failed"));
            runOnUiThread(this::refresh);
        }, "github-health").start();
    }

    private TextView bodyText(String text) {
        TextView v = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        v.setText(text);
        v.setLineSpacing(0, 1.4f);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP + 6);
        v.setLayoutParams(lp);
        return v;
    }
}
