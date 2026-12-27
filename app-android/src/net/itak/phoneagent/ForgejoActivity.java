package net.itak.phoneagent;

import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.Uri;
import android.os.Bundle;
import android.util.Base64;
import android.widget.EditText;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONObject;

import java.security.SecureRandom;

/**
 * The Forgejo connector screen, serving the whole Forgejo,
 * Gitea, and Codeberg family (one API, one instance address
 * setting). Two sign-in doors:
 *
 * (a) Browser flow: OAuth authorization code with PKCE. It
 * is enabled only when a client ID is present, because each
 * instance's app registration differs. The shell generates
 * a PKCE verifier, asks the core for the S256 challenge,
 * opens the instance authorize page, and the redirect to
 * alphaaide://oauth lands on OauthCallbackActivity, which
 * stores the returned code and opens this screen, which
 * exchanges it through the core.
 *
 * (b) Paste a token: a field and a Connect button that
 * validates the token with the health check before storing.
 *
 * Tokens live only in KeyVault, under the records "forgejo"
 * and "forgejo_refresh". The instance (pref key
 * forgejo_instance, seeded from the config value
 * forgejo_instance_url, which ships empty because the
 * instance is the user's own), the client ID (pref key
 * forgejo_client_id, seeded from config), and the login are
 * plain preferences. The PKCE verifier sits in preferences
 * only between opening the browser and the exchange, and is
 * deleted at the exchange. No token is ever logged.
 */
public class ForgejoActivity extends ForgeBaseActivity {

    public static final String TOKEN_RECORD = "forgejo";
    public static final String REFRESH_RECORD = "forgejo_refresh";

    public static final String PREFS_FILE = "forgejo_connector";
    public static final String PREF_LOGIN = "forgejo_login";
    public static final String PREF_INSTANCE = "forgejo_instance";
    public static final String PREF_CLIENT_ID = "forgejo_client_id";
    public static final String PREF_HEALTH_OK = "health_ok";
    public static final String PREF_HEALTH_DETAIL = "health_detail";
    public static final String PREF_HEALTH_MS = "health_ms";
    public static final String PREF_VERIFIER = "forgejo_pkce_verifier";
    public static final String PREF_OAUTH_CODE = "forgejo_oauth_code";
    public static final String PREF_OAUTH_ERROR = "forgejo_oauth_error";

    public static final String CONFIG_INSTANCE_KEY = "forgejo_instance_url";
    public static final String CONFIG_CLIENT_ID_KEY = "forgejo_client_id";
    public static final String REDIRECT_URI = "alphaaide://oauth";

    public static final String REGISTRATION_TEXT =
        "To register the OAuth application: open your "
            + "instance, go to your account settings, then "
            + "Applications, and create a new OAuth2 "
            + "application with the redirect address "
            + REDIRECT_URI + ". Leave the confidential "
            + "client option off: this app signs in as a "
            + "public client with PKCE and holds no client "
            + "secret. Then paste the client ID the instance "
            + "shows into the Client ID field here.";

    public static final String HONESTY_LINE =
        "Forgejo, Gitea, and Codeberg have no OAuth scopes. "
            + "A token from them carries everything the "
            + "account can do. This app builds no writing "
            + "tools, and writing stays locked until the "
            + "approvals stage.";

    public static final String INTRO_TEXT =
        "Connecting signs this phone in to your account on "
            + "one Forgejo, Gitea, or Codeberg instance. The "
            + "app can then read your repositories, files, "
            + "issues, pull requests, and workflow runs, and "
            + "the agent can use those read tools in a run "
            + "when you mention Forgejo, Gitea, or Codeberg.";

    public static final String TOKEN_DOOR_TEXT =
        "Or paste a token. Make a token in your account "
            + "settings on the instance and paste it here. It "
            + "is checked before anything is stored as "
            + "connected.";

    public static final String DISCONNECT_NOTE =
        "Disconnecting deletes the copy of the sign-in stored "
            + "on this phone. The token itself is revoked at "
            + "the instance's settings page, under your "
            + "account's applications and tokens settings.";

    private String transientMessage = "";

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

    public static String savedInstance(Context ctx) {
        String saved = prefs(ctx).getString(PREF_INSTANCE, "");
        if (saved != null && !saved.trim().isEmpty()) {
            return trimSlash(saved);
        }
        String configured = configString(CONFIG_INSTANCE_KEY, "");
        return configured == null ? "" : trimSlash(configured);
    }

    public static String savedClientId(Context ctx) {
        String saved = prefs(ctx).getString(PREF_CLIENT_ID, "");
        if (saved != null && !saved.trim().isEmpty()) {
            return saved.trim();
        }
        return configString(CONFIG_CLIENT_ID_KEY, "");
    }

    static void saveSettings(Context ctx, String instance,
                             String clientId) {
        prefs(ctx).edit()
            .putString(PREF_INSTANCE, trimSlash(instance))
            .putString(PREF_CLIENT_ID,
                clientId == null ? "" : clientId.trim())
            .apply();
    }

    static void saveHealth(Context ctx, boolean ok, String detail) {
        saveHealth(prefs(ctx), PREF_HEALTH_OK, PREF_HEALTH_DETAIL,
            PREF_HEALTH_MS, ok, detail);
    }

    static void clearSession(Context ctx) {
        KeyVault.remove(ctx, TOKEN_RECORD);
        KeyVault.remove(ctx, REFRESH_RECORD);
        SharedPreferences p = prefs(ctx);
        String instance = p.getString(PREF_INSTANCE, "");
        String clientId = p.getString(PREF_CLIENT_ID, "");
        p.edit().clear().apply();
        SharedPreferences.Editor e = p.edit();
        if (instance != null && !instance.isEmpty()) {
            e.putString(PREF_INSTANCE, instance);
        }
        if (clientId != null && !clientId.isEmpty()) {
            e.putString(PREF_CLIENT_ID, clientId);
        }
        e.apply();
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        buildChrome("Forgejo");
        diag("forgejo connector opened");
        refresh();
    }

    @Override
    protected void onResume() {
        super.onResume();
        handleOauthReturn();
        refresh();
    }

    /** Picks up a code or an error the callback activity
     *  stored, and runs the exchange off the UI thread. */
    private void handleOauthReturn() {
        SharedPreferences p = prefs(this);
        String error = p.getString(PREF_OAUTH_ERROR, "");
        if (error != null && !error.isEmpty()) {
            p.edit().remove(PREF_OAUTH_ERROR)
                .remove(PREF_OAUTH_CODE)
                .remove(PREF_VERIFIER).apply();
            transientMessage = "The sign-in was declined or "
                + "came back without a code. Nothing was "
                + "connected.";
            diag("forgejo: browser sign-in returned no code");
            return;
        }
        String code = p.getString(PREF_OAUTH_CODE, "");
        if (code == null || code.isEmpty()) return;
        String verifier = p.getString(PREF_VERIFIER, "");
        p.edit().remove(PREF_OAUTH_CODE).remove(PREF_VERIFIER).apply();
        if (verifier == null || verifier.isEmpty()) {
            transientMessage = "The sign-in came back but its "
                + "check value was lost. Nothing was connected. "
                + "Try the browser sign-in again.";
            return;
        }
        final String fcode = code;
        final String fverifier = verifier;
        final String instance = savedInstance(this);
        transientMessage = "Finishing the sign-in...";
        new Thread(() -> {
            boolean ok = false;
            String detail = "";
            try {
                String out = Core.nativeForgejoExchange(instance,
                    fcode, fverifier,
                    savedClientId(ForgejoActivity.this));
                JSONObject o = new JSONObject(out == null ? "" : out);
                ok = o.optBoolean("ok", false);
                detail = o.optString("detail",
                    o.optString("error", ""));
                // The core grant shape names these "token"
                // and "refresh"; the OAuth spellings are
                // accepted too so either shape settles.
                String token = o.optString("token",
                    o.optString("access_token", ""));
                String refresh = o.optString("refresh",
                    o.optString("refresh_token", ""));
                if (ok && !token.isEmpty()) {
                    KeyVault.put(ForgejoActivity.this, TOKEN_RECORD, token);
                    if (!refresh.isEmpty()) {
                        KeyVault.put(ForgejoActivity.this,
                            REFRESH_RECORD, refresh);
                    }
                } else if (ok) {
                    ok = false;
                    detail = "The instance said the sign-in "
                        + "finished but sent no token. Nothing "
                        + "was connected.";
                }
            } catch (Throwable t) {
                diag("forgejo: exchange failed: "
                    + t.getClass().getSimpleName());
                detail = "The sign-in could not finish on this phone.";
            }
            final boolean fok = ok;
            final String fdetail = detail;
            if (ok) {
                runHealthAfterConnect();
            } else {
                pulse("forgejo_health_fail");
                runOnUiThread(() -> {
                    transientMessage = fdetail.isEmpty()
                        ? "The sign-in did not finish. Nothing "
                            + "was connected."
                        : fdetail;
                    refresh();
                });
            }
            if (fok) pulse("forgejo_connected");
        }, "forgejo-exchange").start();
    }

    private void refresh() {
        if (content == null) return;
        content.removeAllViews();
        if (!transientMessage.isEmpty()) {
            content.addView(bodyText(transientMessage));
        }
        if (isSignedIn(this)) {
            buildSignedIn();
        } else {
            buildSignedOut();
        }
    }

    private void buildSignedOut() {
        content.addView(bodyText(INTRO_TEXT));
        content.addView(bodyText(HONESTY_LINE));
        content.addView(bodyText(
            "Instance. No instance ships in the app: enter "
                + "the address of your own Forgejo or Gitea "
                + "instance. Nothing can connect until one "
                + "is set."));
        final EditText instanceInput = field("Instance address", false);
        instanceInput.setText(savedInstance(this));
        content.addView(instanceInput);
        content.addView(bodyText(
            "Client ID. Each instance's registration "
                + "differs, so no ID ships in the app. The "
                + "browser door stays off until an instance "
                + "and a client ID are both present."));
        content.addView(bodyText(REGISTRATION_TEXT));
        final EditText clientInput = field("Client ID", false);
        clientInput.setText(savedClientId(this));
        content.addView(clientInput);

        final TextView browserBtn = primaryBtn("Sign in with browser");
        final boolean hasClient = !savedClientId(this).isEmpty();
        final boolean hasInstance = !savedInstance(this).isEmpty();
        final boolean browserReady = hasClient && hasInstance;
        browserBtn.setEnabled(browserReady);
        browserBtn.setAlpha(browserReady ? 1f : 0.5f);
        browserBtn.setOnClickListener(v -> {
            saveSettings(ForgejoActivity.this,
                instanceInput.getText().toString(),
                clientInput.getText().toString());
            startBrowserSignIn();
        });
        content.addView(browserBtn);
        if (!browserReady) {
            content.addView(bodyText(!hasInstance
                ? "No instance is set yet, so both doors are "
                    + "off. Set your instance address first."
                : "No client ID is set yet, so the browser door "
                    + "is off. The token door below still works."));
        }

        content.addView(bodyText(TOKEN_DOOR_TEXT));
        final EditText tokenInput = field("Paste a token", true);
        content.addView(tokenInput);
        final TextView tokenStatus = statusText();
        content.addView(tokenStatus);
        TextView tokenBtn = primaryBtn("Connect with token");
        tokenBtn.setOnClickListener(v -> {
            saveSettings(ForgejoActivity.this,
                instanceInput.getText().toString(),
                clientInput.getText().toString());
            final String token = tokenInput.getText().toString().trim();
            if (savedInstance(ForgejoActivity.this).isEmpty()) {
                tokenStatus.setText("Set your instance address "
                    + "first. Nothing was connected.");
                return;
            }
            if (token.isEmpty()) {
                tokenStatus.setText("Paste a token first. "
                    + "Nothing was connected.");
                return;
            }
            tokenStatus.setText("Checking the token...");
            final String instance = savedInstance(ForgejoActivity.this);
            new Thread(() -> {
                boolean ok = false;
                String detail = "";
                String login = "";
                try {
                    String out = Core.nativeForgejoHealth(token, instance);
                    JSONObject o = new JSONObject(out == null ? "" : out);
                    ok = o.optBoolean("ok", false);
                    detail = o.optString("detail", "");
                    login = o.optString("login", "");
                } catch (Throwable t) {
                    diag("forgejo: token health check failed: "
                        + t.getClass().getSimpleName());
                    detail = "The check could not run on this phone.";
                }
                final boolean fok = ok;
                final String fdetail = detail;
                if (ok) {
                    KeyVault.put(ForgejoActivity.this, TOKEN_RECORD, token);
                    if (!login.isEmpty()) {
                        prefs(ForgejoActivity.this).edit()
                            .putString(PREF_LOGIN, login).apply();
                    }
                    saveHealth(ForgejoActivity.this, true, fdetail);
                    pulse("forgejo_connected");
                    pulse("forgejo_health_ok");
                    diag("forgejo: connected by token");
                } else {
                    pulse("forgejo_health_fail");
                }
                runOnUiThread(() -> {
                    if (fok) {
                        refresh();
                    } else {
                        tokenStatus.setText(fdetail.isEmpty()
                            ? "That token did not check out. "
                                + "Nothing was connected."
                            : fdetail);
                    }
                });
            }, "forgejo-token").start();
        });
        content.addView(tokenBtn);
    }

    private void buildSignedIn() {
        String login = savedLogin(this);
        content.addView(bodyText(login == null || login.isEmpty()
            ? "Signed in to Forgejo."
            : "Signed in as " + login + "."));
        content.addView(bodyText("Instance: " + savedInstance(this) + "."));
        content.addView(bodyText(healthLine(prefs(this), PREF_HEALTH_OK,
            PREF_HEALTH_DETAIL, PREF_HEALTH_MS)));
        TextView check = secondaryBtn("Check now");
        check.setOnClickListener(v -> runHealthCheck());
        content.addView(check);
        TextView disconnect = secondaryBtn("Disconnect");
        disconnect.setOnClickListener(v -> {
            clearSession(ForgejoActivity.this);
            diag("forgejo: disconnected, local copy deleted");
            pulse("forgejo_disconnected");
            refresh();
        });
        content.addView(disconnect);
        content.addView(bodyText(DISCONNECT_NOTE));
    }

    /** Starts the browser door: builds a PKCE verifier,
     *  asks the core for its challenge, and opens the
     *  instance authorize page. */
    private void startBrowserSignIn() {
        final String instance = savedInstance(this);
        final String clientId = savedClientId(this);
        if (instance.isEmpty()) {
            Toast.makeText(this, "Set your instance address first.",
                Toast.LENGTH_SHORT).show();
            return;
        }
        if (clientId.isEmpty()) {
            Toast.makeText(this, "Set a client ID first.",
                Toast.LENGTH_SHORT).show();
            return;
        }
        final String verifier = newPkceVerifier();
        prefs(this).edit().putString(PREF_VERIFIER, verifier).apply();
        new Thread(() -> {
            String challenge = "";
            String detail = "";
            try {
                String out = Core.nativeForgejoChallenge(verifier);
                JSONObject o = new JSONObject(out == null ? "" : out);
                if (o.optBoolean("ok", false)) {
                    challenge = o.optString("challenge",
                        o.optString("code_challenge", ""));
                } else {
                    detail = o.optString("error",
                        o.optString("detail", ""));
                }
            } catch (Throwable t) {
                diag("forgejo: challenge failed: "
                    + t.getClass().getSimpleName());
                detail = "The sign-in could not start on this phone.";
            }
            final String fchallenge = challenge;
            final String fdetail = detail;
            runOnUiThread(() -> {
                if (fchallenge.isEmpty()) {
                    transientMessage = fdetail.isEmpty()
                        ? "The sign-in could not start. Nothing "
                            + "was connected."
                        : fdetail;
                    refresh();
                    return;
                }
                String url = instance + "/login/oauth/authorize"
                    + "?client_id=" + Uri.encode(clientId)
                    + "&redirect_uri=" + Uri.encode(REDIRECT_URI)
                    + "&response_type=code"
                    + "&code_challenge=" + Uri.encode(fchallenge)
                    + "&code_challenge_method=S256";
                try {
                    startActivity(new Intent(Intent.ACTION_VIEW,
                        Uri.parse(url)));
                } catch (Throwable t) {
                    diag("forgejo: open authorize page failed: "
                        + t.getClass().getSimpleName());
                    transientMessage = "No browser could open "
                        + "the sign-in page on the instance.";
                    refresh();
                }
            });
        }, "forgejo-challenge").start();
    }

    /** A 64 character base64url PKCE verifier from
     *  SecureRandom (48 random bytes encode to exactly 64
     *  base64 characters). */
    static String newPkceVerifier() {
        byte[] bytes = new byte[48];
        new SecureRandom().nextBytes(bytes);
        return Base64.encodeToString(bytes,
            Base64.URL_SAFE | Base64.NO_PADDING | Base64.NO_WRAP);
    }

    /** Health check after a browser connect: stores the
     *  login and health, pulses the outcome, refreshes. */
    private void runHealthAfterConnect() {
        String token = KeyVault.get(this, TOKEN_RECORD);
        if (token == null) {
            runOnUiThread(this::refresh);
            return;
        }
        boolean ok = false;
        String detail = "";
        String login = "";
        try {
            String out = Core.nativeForgejoHealth(token, savedInstance(this));
            JSONObject o = new JSONObject(out == null ? "" : out);
            ok = o.optBoolean("ok", false);
            detail = o.optString("detail", "");
            login = o.optString("login", "");
        } catch (Throwable t) {
            diag("forgejo: first health check failed: "
                + t.getClass().getSimpleName());
            detail = "The check could not run on this phone.";
        }
        if (!login.isEmpty()) {
            prefs(this).edit().putString(PREF_LOGIN, login).apply();
        }
        saveHealth(this, ok, detail);
        pulse(ok ? "forgejo_health_ok" : "forgejo_health_fail");
        diag("forgejo: connected by browser");
        runOnUiThread(() -> {
            transientMessage = "";
            refresh();
        });
    }

    private void runHealthCheck() {
        final String token = KeyVault.get(this, TOKEN_RECORD);
        if (token == null) {
            refresh();
            return;
        }
        new Thread(() -> {
            boolean ok = false;
            String detail = "";
            String login = "";
            try {
                String out = Core.nativeForgejoHealth(token,
                    savedInstance(ForgejoActivity.this));
                JSONObject o = new JSONObject(out == null ? "" : out);
                ok = o.optBoolean("ok", false);
                detail = o.optString("detail", "");
                login = o.optString("login", "");
            } catch (Throwable t) {
                diag("forgejo: health check failed: "
                    + t.getClass().getSimpleName());
                detail = "The check could not run on this phone.";
            }
            if (!ok) {
                // One retry through the refresh token when
                // one is stored: the access token may simply
                // have expired.
                String refresh = KeyVault.get(ForgejoActivity.this,
                    REFRESH_RECORD);
                if (refresh != null && !refresh.isEmpty()) {
                    try {
                        String out = Core.nativeForgejoRefresh(
                            savedInstance(ForgejoActivity.this), refresh,
                            savedClientId(ForgejoActivity.this));
                        JSONObject o = new JSONObject(
                            out == null ? "" : out);
                        String newToken = o.optString("token",
                            o.optString("access_token", ""));
                        String newRefresh = o.optString("refresh",
                            o.optString("refresh_token", ""));
                        if (o.optBoolean("ok", false)
                                && !newToken.isEmpty()) {
                            KeyVault.put(ForgejoActivity.this,
                                TOKEN_RECORD, newToken);
                            if (!newRefresh.isEmpty()) {
                                KeyVault.put(ForgejoActivity.this,
                                    REFRESH_RECORD, newRefresh);
                            }
                            String hout = Core.nativeForgejoHealth(
                                newToken,
                                savedInstance(ForgejoActivity.this));
                            JSONObject h = new JSONObject(
                                hout == null ? "" : hout);
                            ok = h.optBoolean("ok", false);
                            detail = h.optString("detail", "");
                            login = h.optString("login", "");
                        }
                    } catch (Throwable t) {
                        diag("forgejo: refresh retry failed: "
                            + t.getClass().getSimpleName());
                    }
                }
            }
            if (!login.isEmpty()) {
                prefs(ForgejoActivity.this).edit()
                    .putString(PREF_LOGIN, login).apply();
            }
            saveHealth(ForgejoActivity.this, ok, detail);
            pulse(ok ? "forgejo_health_ok" : "forgejo_health_fail");
            diag("forgejo: health check " + (ok ? "ok" : "failed"));
            runOnUiThread(this::refresh);
        }, "forgejo-health").start();
    }
}
