package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.content.SharedPreferences;
import android.os.Bundle;
import android.text.InputType;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONObject;

import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * Shared chrome and helpers for the forge connector screens
 * (GitLab, Forgejo, Bitbucket, Azure DevOps, SourceHut). Each
 * connector screen mirrors GithubActivity: a BackBar title, a
 * scrolling column, plain words signed out, and login, health,
 * Check now, and Disconnect signed in. This base carries the
 * parts that are identical across the family so each screen
 * file stays about its own connector only.
 *
 * Tokens live only in KeyVault. Nothing in this class logs,
 * pulses, or stores a token value; health results, logins, and
 * plain settings live in ordinary preferences.
 */
public abstract class ForgeBaseActivity extends Activity {

    protected LinearLayout content;

    protected void buildChrome(String title) {
        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);
        root.addView(BackBar.build(this, title, UiTheme.COLOR_TEXT));
        content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        root.addView(content);
        setContentView(scroll);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
    }

    protected TextView bodyText(String text) {
        TextView v = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        v.setText(text);
        v.setLineSpacing(0, 1.4f);
        v.setLayoutParams(gapped());
        return v;
    }

    protected TextView statusText() {
        TextView v = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        v.setLineSpacing(0, 1.4f);
        v.setLayoutParams(gapped());
        return v;
    }

    protected LinearLayout.LayoutParams gapped() {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP + 6);
        return lp;
    }

    protected TextView primaryBtn(String label) {
        TextView b = UiTheme.primaryButton(this, label);
        b.setContentDescription(label);
        b.setLayoutParams(gapped());
        return b;
    }

    protected TextView secondaryBtn(String label) {
        TextView b = UiTheme.secondaryButton(this, label);
        b.setContentDescription(label);
        b.setLayoutParams(gapped());
        return b;
    }

    /** A text field in the ProviderForm style. Secret fields
     *  (tokens) use the password input type so the value is
     *  masked on screen; the value itself is never logged. */
    protected EditText field(String hint, boolean secret) {
        EditText input = new EditText(this);
        input.setBackground(UiTheme.roundedEdge(this,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_INPUT, false));
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint(hint);
        input.setSingleLine(true);
        input.setTextSize(UiTheme.TEXT_BODY);
        if (secret) {
            input.setInputType(InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        }
        int h = UiTheme.dp(this, UiTheme.PAD_CARD);
        int v = UiTheme.dp(this, UiTheme.GAP);
        input.setPadding(h, v, h, v);
        input.setLayoutParams(gapped());
        return input;
    }

    static SharedPreferences prefs(Context ctx, String file) {
        return ctx.getSharedPreferences(file, Context.MODE_PRIVATE);
    }

    static void pulse(String event) {
        try { Core.nativePulse(event); } catch (Throwable ignored) {}
    }

    static void diag(String msg) {
        try { Core.nativeDiag(msg); } catch (Throwable ignored) {}
    }

    /** One value from the agent config JSON, the same config
     *  path AgentRunner reads its family estimates through.
     *  Returns the fallback when the config carries no such
     *  key or does not parse. */
    static String configString(String key, String fallback) {
        try {
            String json = Core.nativeAgentConfigJson();
            if (json == null || json.isEmpty()) return fallback;
            JSONObject cfg = new JSONObject(json);
            String v = cfg.optString(key, "");
            return v == null || v.isEmpty() ? fallback : v;
        } catch (Throwable t) {
            return fallback;
        }
    }

    static void saveHealth(SharedPreferences p, String okKey,
                           String detailKey, String msKey,
                           boolean ok, String detail) {
        p.edit()
            .putBoolean(okKey, ok)
            .putString(detailKey, detail == null ? "" : detail)
            .putLong(msKey, System.currentTimeMillis())
            .apply();
    }

    static String healthLine(SharedPreferences p, String okKey,
                             String detailKey, String msKey) {
        long ms = p.getLong(msKey, 0);
        if (ms <= 0) {
            return "Health check: not run yet on this screen.";
        }
        boolean ok = p.getBoolean(okKey, false);
        String detail = p.getString(detailKey, "");
        String when = new SimpleDateFormat("h:mm a, MMM d",
            Locale.US).format(new Date(ms));
        String line = "Last health check: " + (ok ? "ok" : "failed")
            + " at " + when + ".";
        if (detail != null && !detail.isEmpty()) line += " " + detail;
        return line;
    }

    static String trimSlash(String s) {
        if (s == null) return "";
        String t = s.trim();
        while (t.endsWith("/")) t = t.substring(0, t.length() - 1);
        return t;
    }
}
