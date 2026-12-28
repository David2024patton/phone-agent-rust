package net.itak.phoneagent;

import android.content.SharedPreferences;
import android.os.Bundle;
import android.widget.EditText;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * The token door shape shared by Bitbucket, Azure DevOps,
 * and SourceHut: a signed-out screen that explains the door
 * in plain words, collects the plain (non-secret) fields the
 * connector needs plus the token, validates the token with
 * the connector health check before anything is stored as
 * connected, and a signed-in view with the login, the last
 * health check, Check now, and Disconnect.
 *
 * The token goes to KeyVault only, under the record the
 * subclass names. The plain fields and the login live in the
 * subclass preferences file. The token is never logged,
 * never pulsed, and never put in a preference.
 */
public abstract class ForgeTokenActivity extends ForgeBaseActivity {

    /** One plain field above the token field. */
    public static final class FieldSpec {
        public final String prefKey;
        public final String hint;
        public final boolean required;

        public FieldSpec(String prefKey, String hint, boolean required) {
            this.prefKey = prefKey;
            this.hint = hint;
            this.required = required;
        }
    }

    protected abstract String screenTitle();
    protected abstract String tokenRecord();
    protected abstract String prefsFile();
    protected abstract String loginKey();
    protected abstract String introText();
    protected abstract String disconnectNote();
    protected abstract String connectedPulse();
    protected abstract String healthOkPulse();
    protected abstract String healthFailPulse();
    protected abstract String disconnectedPulse();
    protected abstract List<FieldSpec> extraFields();

    /** Runs the connector health check for a candidate token
     *  and the current plain field values. Returns the reply
     *  JSON (ok, detail, login). */
    protected abstract JSONObject callHealth(String token,
        java.util.Map<String, String> fields) throws Exception;

    protected String healthOkKey() { return "health_ok"; }
    protected String healthDetailKey() { return "health_detail"; }
    protected String healthMsKey() { return "health_ms"; }

    private TextView status;

    protected SharedPreferences forgePrefs() {
        return prefs(this, prefsFile());
    }

    public boolean isSignedIn() {
        return KeyVault.get(this, tokenRecord()) != null;
    }

    public String savedLogin() {
        return forgePrefs().getString(loginKey(), "");
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        buildChrome(screenTitle());
        diag(screenTitle() + " connector opened");
        refresh();
    }

    @Override
    protected void onResume() {
        super.onResume();
        refresh();
    }

    protected void refresh() {
        if (content == null) return;
        content.removeAllViews();
        status = null;
        if (isSignedIn()) {
            buildSignedIn();
        } else {
            buildSignedOut();
        }
    }

    private void buildSignedOut() {
        content.addView(bodyText(introText()));
        final List<EditText> inputs = new ArrayList<>();
        for (FieldSpec f : extraFields()) {
            EditText e = field(f.hint, false);
            String saved = forgePrefs().getString(f.prefKey, "");
            if (saved != null && !saved.isEmpty()) e.setText(saved);
            inputs.add(e);
            content.addView(e);
        }
        final EditText tokenInput = field("Paste your token", true);
        content.addView(tokenInput);
        status = statusText();
        content.addView(status);
        TextView connect = primaryBtn("Connect");
        connect.setOnClickListener(v -> {
            final java.util.Map<String, String> values =
                new java.util.HashMap<>();
            List<FieldSpec> specs = extraFields();
            for (int i = 0; i < specs.size(); i++) {
                String val = inputs.get(i).getText().toString().trim();
                if (specs.get(i).required && val.isEmpty()) {
                    status.setText("Fill in " + specs.get(i).hint
                        + " first. Nothing was connected.");
                    return;
                }
                values.put(specs.get(i).prefKey, val);
            }
            final String token = tokenInput.getText().toString().trim();
            if (token.isEmpty()) {
                status.setText("Paste a token first. Nothing was connected.");
                return;
            }
            status.setText("Checking the token...");
            new Thread(() -> {
                boolean ok = false;
                String detail = "";
                String login = "";
                try {
                    JSONObject o = callHealth(token, values);
                    ok = o.optBoolean("ok", false);
                    detail = o.optString("detail", "");
                    login = o.optString("login", "");
                } catch (Throwable t) {
                    diag(screenTitle() + ": health check failed: "
                        + t.getClass().getSimpleName());
                    detail = "The check could not run on this phone.";
                }
                final boolean fok = ok;
                final String fdetail = detail;
                final String flogin = login;
                if (ok) {
                    KeyVault.put(ForgeTokenActivity.this,
                        tokenRecord(), token);
                    SharedPreferences.Editor e = forgePrefs().edit();
                    for (java.util.Map.Entry<String, String> en
                            : values.entrySet()) {
                        e.putString(en.getKey(), en.getValue());
                    }
                    if (!flogin.isEmpty()) e.putString(loginKey(), flogin);
                    e.apply();
                    saveHealth(forgePrefs(), healthOkKey(),
                        healthDetailKey(), healthMsKey(), true, fdetail);
                    pulse(connectedPulse());
                    pulse(healthOkPulse());
                    diag(screenTitle() + ": connected");
                } else {
                    pulse(healthFailPulse());
                    diag(screenTitle() + ": connect check failed");
                }
                runOnUiThread(() -> {
                    if (fok) {
                        refresh();
                    } else if (status != null) {
                        status.setText(fdetail.isEmpty()
                            ? "That token did not check out. Nothing "
                                + "was connected."
                            : fdetail);
                    }
                });
            }, "forge-connect").start();
        });
        content.addView(connect);
    }

    private void buildSignedIn() {
        String login = savedLogin();
        content.addView(bodyText(login == null || login.isEmpty()
            ? "Signed in to " + screenTitle() + "."
            : "Signed in as " + login + "."));
        for (FieldSpec f : extraFields()) {
            String val = forgePrefs().getString(f.prefKey, "");
            if (val != null && !val.isEmpty()) {
                content.addView(bodyText(f.hint + ": " + val));
            }
        }
        content.addView(bodyText(healthLine(forgePrefs(), healthOkKey(),
            healthDetailKey(), healthMsKey())));
        TextView check = secondaryBtn("Check now");
        check.setOnClickListener(v -> runHealthCheck());
        content.addView(check);
        TextView disconnect = secondaryBtn("Disconnect");
        disconnect.setOnClickListener(v -> {
            KeyVault.remove(ForgeTokenActivity.this, tokenRecord());
            forgePrefs().edit().clear().apply();
            diag(screenTitle() + ": disconnected, local copy deleted");
            pulse(disconnectedPulse());
            refresh();
        });
        content.addView(disconnect);
        content.addView(bodyText(disconnectNote()));
    }

    private void runHealthCheck() {
        final String token = KeyVault.get(this, tokenRecord());
        if (token == null) {
            refresh();
            return;
        }
        final java.util.Map<String, String> values =
            new java.util.HashMap<>();
        for (FieldSpec f : extraFields()) {
            values.put(f.prefKey,
                forgePrefs().getString(f.prefKey, ""));
        }
        new Thread(() -> {
            boolean ok = false;
            String detail = "";
            String login = "";
            try {
                JSONObject o = callHealth(token, values);
                ok = o.optBoolean("ok", false);
                detail = o.optString("detail", "");
                login = o.optString("login", "");
            } catch (Throwable t) {
                diag(screenTitle() + ": health check failed: "
                    + t.getClass().getSimpleName());
                detail = "The check could not run on this phone.";
            }
            if (!login.isEmpty()) {
                forgePrefs().edit().putString(loginKey(), login).apply();
            }
            saveHealth(forgePrefs(), healthOkKey(), healthDetailKey(),
                healthMsKey(), ok, detail);
            pulse(ok ? healthOkPulse() : healthFailPulse());
            diag(screenTitle() + ": health check "
                + (ok ? "ok" : "failed"));
            runOnUiThread(this::refresh);
        }, "forge-health").start();
    }

    protected void toast(String msg) {
        Toast.makeText(this, msg, Toast.LENGTH_SHORT).show();
    }
}
