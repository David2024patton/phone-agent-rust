package net.itak.phoneagent;

import android.app.Activity;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.InputStream;
import java.net.HttpURLConnection;

/**
 * The Global proxy editor (KG13): the screen behind the
 * Providers list's Global proxy row, replacing the old
 * "Not built yet" slot.
 *
 * Three modes, in the original's shape: System default
 * (the global setting inherits whatever the device does),
 * Direct (provider traffic uses no proxy), and Custom
 * (one HTTP or SOCKS5 proxy for every provider
 * connection, with optional HTTP credentials). Save runs
 * the core's validation first and shows the refusal in a
 * plain status line; nothing saves on a refusal. Test
 * connection asks the active provider's models door
 * through the draft proxy and reports the HTTP status,
 * so the user can prove the route before saving. The
 * password field starts from the vault value's mask
 * only: leaving it untouched keeps the saved password,
 * clearing it removes it.
 *
 * All colors and sizes come from UiTheme; every bound
 * comes from GlobalProxy and the core settings behind it.
 */
public class GlobalProxyActivity extends Activity {

    private GlobalProxy.Spec draft;
    private boolean passwordTouched = false;

    private TextView status;
    private LinearLayout customBox;
    private TextView modeSystem;
    private TextView modeDirect;
    private TextView modeCustom;
    private TextView typeHttp;
    private TextView typeSocks;
    private EditText hostField;
    private EditText portField;
    private EditText userField;
    private EditText passField;
    private LinearLayout credsBox;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("global proxy editor opened");
        draft = GlobalProxy.loadFull(this);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(topBar());
        TextView hint = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        hint.setText("One proxy for every provider connection. "
            + "A provider with its own proxy set keeps its own; "
            + "this one covers the rest. If the proxy fails, "
            + "connections fail: traffic never falls back to "
            + "direct behind your back.");
        hint.setLineSpacing(0, 1.3f);
        root.addView(withGap(hint));

        modeSystem = modeRow("System default",
            "Use whatever route the device itself uses.");
        modeSystem.setOnClickListener(v -> {
            draft.mode = GlobalProxy.MODE_INHERIT; styleAll();
        });
        root.addView(withGap(modeSystem));
        modeDirect = modeRow("Direct",
            "Provider traffic uses no proxy at all.");
        modeDirect.setOnClickListener(v -> {
            draft.mode = GlobalProxy.MODE_DIRECT; styleAll();
        });
        root.addView(withGap(modeDirect));
        modeCustom = modeRow("Custom proxy",
            "Send provider traffic through one proxy.");
        modeCustom.setOnClickListener(v -> {
            draft.mode = GlobalProxy.MODE_CUSTOM; styleAll();
        });
        root.addView(withGap(modeCustom));

        customBox = new LinearLayout(this);
        customBox.setOrientation(LinearLayout.VERTICAL);
        LinearLayout typeRow = new LinearLayout(this);
        typeRow.setOrientation(LinearLayout.HORIZONTAL);
        typeHttp = chip("HTTP");
        typeHttp.setOnClickListener(v -> {
            draft.type = GlobalProxy.TYPE_HTTP; styleAll();
        });
        typeRow.addView(typeHttp);
        typeSocks = chip("SOCKS5");
        typeSocks.setOnClickListener(v -> {
            draft.type = GlobalProxy.TYPE_SOCKS5; styleAll();
        });
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        slp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        typeSocks.setLayoutParams(slp);
        typeRow.addView(typeSocks);
        customBox.addView(typeRow);

        hostField = field("Proxy host, for example proxy.local");
        hostField.setText(draft.host);
        customBox.addView(withGap(hostField));
        portField = field("Port");
        portField.setInputType(android.text.InputType.TYPE_CLASS_NUMBER);
        portField.setText(String.valueOf(draft.port));
        customBox.addView(withGap(portField));

        credsBox = new LinearLayout(this);
        credsBox.setOrientation(LinearLayout.VERTICAL);
        userField = field("Username (optional)");
        userField.setText(draft.username);
        credsBox.addView(withGap(userField));
        passField = field("Password (optional)");
        passField.setInputType(android.text.InputType.TYPE_CLASS_TEXT
            | android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD);
        if (!draft.password.isEmpty()) {
            passField.setText(KeyVault.MASK);
        }
        passField.addTextChangedListener(new android.text.TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void afterTextChanged(
                    android.text.Editable s) { passwordTouched = true; }
        });
        credsBox.addView(withGap(passField));
        customBox.addView(credsBox);
        root.addView(withGap(customBox));

        Button test = UiTheme.primaryButton(this, "Test connection");
        test.setOnClickListener(v -> testConnection());
        root.addView(withGap(test));
        Button save = UiTheme.primaryButton(this, "Save");
        save.setOnClickListener(v -> save());
        root.addView(withGap(save));

        status = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        status.setLineSpacing(0, 1.3f);
        root.addView(withGap(status));

        styleAll();
        setContentView(scroll);
    }

    private LinearLayout topBar() {
        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.TOP);
        BackArrowView back = new BackArrowView(this);
        int backSize = UiTheme.dp(this, UiTheme.ICON_BTN);
        back.setLayoutParams(new LinearLayout.LayoutParams(
            backSize, backSize));
        back.setOnClickListener(v -> finish());
        top.addView(back);
        TextView title = UiTheme.text(this, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Global proxy");
        top.addView(title);
        return top;
    }

    private TextView modeRow(String label, String sub) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(label + "\n" + sub);
        t.setPadding(UiTheme.dp(this, UiTheme.PAD_CARD),
            UiTheme.dp(this, UiTheme.ROW_PAD_V),
            UiTheme.dp(this, UiTheme.PAD_CARD),
            UiTheme.dp(this, UiTheme.ROW_PAD_V));
        return t;
    }

    private TextView chip(String label) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        t.setText(label);
        t.setGravity(Gravity.CENTER);
        int h = UiTheme.dp(this, 14);
        int v = UiTheme.dp(this, 8);
        t.setPadding(h, v, h, v);
        return t;
    }

    private EditText field(String hint) {
        EditText e = new EditText(this);
        e.setBackground(UiTheme.roundedEdge(this, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_INPUT, false));
        e.setTextColor(UiTheme.COLOR_TEXT);
        e.setHintTextColor(UiTheme.COLOR_MUTED);
        e.setHint(hint);
        e.setSingleLine(true);
        e.setTextSize(UiTheme.TEXT_BODY);
        int h = UiTheme.dp(this, UiTheme.PAD_CARD);
        int v = UiTheme.dp(this, UiTheme.GAP);
        e.setPadding(h, v, h, v);
        return e;
    }

    private void styleAll() {
        styleMode(modeSystem, GlobalProxy.MODE_INHERIT.equals(draft.mode));
        styleMode(modeDirect, GlobalProxy.MODE_DIRECT.equals(draft.mode));
        styleMode(modeCustom, GlobalProxy.MODE_CUSTOM.equals(draft.mode));
        styleChip(typeHttp, GlobalProxy.TYPE_HTTP.equals(draft.type));
        styleChip(typeSocks, GlobalProxy.TYPE_SOCKS5.equals(draft.type));
        boolean custom = GlobalProxy.MODE_CUSTOM.equals(draft.mode);
        customBox.setVisibility(custom ? View.VISIBLE : View.GONE);
        credsBox.setVisibility(GlobalProxy.TYPE_HTTP.equals(draft.type)
            ? View.VISIBLE : View.GONE);
    }

    private void styleMode(TextView t, boolean on) {
        t.setBackground(on
            ? UiTheme.roundedEdge(this, UiTheme.COLOR_SURFACE,
                UiTheme.COLOR_ACCENT, UiTheme.RADIUS_INPUT, false)
            : UiTheme.roundedEdge(this, UiTheme.COLOR_SURFACE,
                UiTheme.COLOR_EDGE, UiTheme.RADIUS_INPUT, false));
    }

    private void styleChip(TextView t, boolean on) {
        t.setBackground(on
            ? UiTheme.pill(this, UiTheme.COLOR_ACCENT)
            : UiTheme.roundedEdge(this, UiTheme.COLOR_SURFACE,
                UiTheme.COLOR_EDGE, 999, false));
        t.setTextColor(on ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_TEXT);
    }

    private void readFields() {
        draft.host = hostField.getText().toString().trim();
        String portText = portField.getText().toString().trim();
        try {
            draft.port = Integer.parseInt(portText);
        } catch (NumberFormatException e) {
            draft.port = 0;
        }
        draft.username = userField.getText().toString();
        if (passwordTouched) {
            String entered = passField.getText().toString();
            draft.password = KeyVault.MASK.equals(entered)
                ? GlobalProxy.load(this).password : entered;
        }
    }

    private void save() {
        readFields();
        String error = GlobalProxy.save(this, draft);
        if (error != null) {
            status.setText(error);
            return;
        }
        status.setText("Saved. Provider connections now use: "
            + GlobalProxy.summary(this) + ".");
    }

    // The test rides the draft, not the saved setting: the
    // active provider's models door is asked through the
    // draft proxy and the HTTP status comes back. Any
    // answer at all proves the route; a refusal or a
    // transport error is reported in plain words.
    private void testConnection() {
        readFields();
        String error = GlobalProxy.error(draft);
        if (error != null && !error.isEmpty()) {
            status.setText(error);
            return;
        }
        String target = testTarget();
        if (target == null) {
            status.setText("Add a provider first, then test: "
                + "the test asks that provider's door through "
                + "the proxy.");
            return;
        }
        status.setText("Testing through the proxy...");
        final GlobalProxy.Spec testDraft = copyOf(draft);
        final String url = target;
        final android.content.Context appCtx = getApplicationContext();
        new Thread(() -> {
            HttpURLConnection conn = null;
            try {
                conn = openWith(testDraft, url);
                conn.setRequestMethod("GET");
                conn.setConnectTimeout(ProviderPresets.configInt(
                    ProviderPresets.CONFIG_CONNECT_TIMEOUT_MS, 20000));
                conn.setReadTimeout(ProviderPresets.configInt(
                    ProviderPresets.CONFIG_READ_TIMEOUT_MS, 20000));
                int code = conn.getResponseCode();
                InputStream in = code >= 400
                    ? conn.getErrorStream() : conn.getInputStream();
                if (in != null) {
                    byte[] buf = new byte[512];
                    while (in.read(buf) != -1) { /* drain */ }
                    in.close();
                }
                GlobalProxy.diagTest(appCtx, true);
                final String msg = "The provider door answered "
                    + "through the proxy (HTTP " + code + ").";
                runOnUiThread(() -> status.setText(msg));
            } catch (Exception e) {
                GlobalProxy.diagTest(appCtx, false);
                final String msg = "Test failed: "
                    + (e.getMessage() == null
                        ? e.getClass().getSimpleName()
                        : e.getMessage());
                runOnUiThread(() -> status.setText(msg));
            } finally {
                if (conn != null) conn.disconnect();
            }
        }).start();
    }

    private static GlobalProxy.Spec copyOf(GlobalProxy.Spec s) {
        GlobalProxy.Spec out = new GlobalProxy.Spec();
        out.mode = s.mode; out.type = s.type; out.host = s.host;
        out.port = s.port; out.username = s.username;
        out.password = s.password;
        return out;
    }

    // Opens one connection through an explicit draft spec,
    // the test counterpart of GlobalProxy.open.
    private static HttpURLConnection openWith(GlobalProxy.Spec spec,
            String url) throws java.io.IOException {
        java.net.URL u = new java.net.URL(url);
        if (GlobalProxy.MODE_INHERIT.equals(spec.mode)) {
            return (HttpURLConnection) u.openConnection();
        }
        if (GlobalProxy.MODE_DIRECT.equals(spec.mode)) {
            return (HttpURLConnection) u.openConnection(
                java.net.Proxy.NO_PROXY);
        }
        java.net.Proxy.Type kind = GlobalProxy.TYPE_SOCKS5.equals(spec.type)
            ? java.net.Proxy.Type.SOCKS : java.net.Proxy.Type.HTTP;
        java.net.Proxy proxy = new java.net.Proxy(kind,
            java.net.InetSocketAddress.createUnresolved(
                spec.host.trim(), spec.port));
        return (HttpURLConnection) u.openConnection(proxy);
    }

    private String testTarget() {
        String activeId = ProviderStore.activeId(this);
        ProviderStore.Record rec = activeId == null || activeId.isEmpty()
            ? null : ProviderStore.get(this, activeId);
        if (rec == null || rec.baseUrl == null
                || rec.baseUrl.trim().isEmpty()) {
            java.util.List<ProviderStore.Record> all =
                ProviderStore.list(this);
            for (ProviderStore.Record r : all) {
                if (r.baseUrl != null && !r.baseUrl.trim().isEmpty()) {
                    rec = r;
                    break;
                }
            }
        }
        if (rec == null) return null;
        return RemoteProvider.joinUrl(rec.baseUrl, "models");
    }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(this, UiTheme.GAP), 0, 0);
        v.setLayoutParams(lp);
        return v;
    }
}
