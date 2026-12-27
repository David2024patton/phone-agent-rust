package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.text.InputType;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/**
 * Connection controls for one provider (KG9), or for the
 * global proxy when opened with no record id: the
 * original's ProviderControlsSheet as a full screen in this
 * app's shape.
 *
 * A provider's screen carries its custom headers (name,
 * value, enabled; the value is a secret and is shown only
 * as the KeyVault mask outside its own edit field) and its
 * proxy (mode, type, host, port, and for HTTP proxies a
 * username and password). The global screen carries only
 * the proxy, which every provider set to Inherit follows.
 *
 * Everything saved here goes to the KeyVault (headers and
 * proxy alike, Keystore-wrapped like the API key) and is
 * validated in the Rust core first; a refusal shows in a
 * plain popup and nothing is saved. Changes take effect on
 * the next request: ProviderNetwork resolves the stored
 * records at open time. No secret is logged; the diag
 * lines carry counts, modes, and header names only.
 */
public class ProviderControlsActivity extends Activity {

    public static final String EXTRA_RECORD_ID = "provider_record_id";

    private String recordId = "";
    private ProviderStore.Record rec;
    private boolean globalMode;
    private boolean headersEditable;

    private final List<ProviderHeaders.Header> headers =
        new ArrayList<ProviderHeaders.Header>();
    private ProviderProxy.Record proxy = ProviderProxy.fresh();

    private LinearLayout headerHost;
    private LinearLayout proxyFields;
    private EditText hostInput;
    private EditText portInput;
    private EditText userInput;
    private EditText passInput;
    private TextView modeInherit;
    private TextView modeDirect;
    private TextView modeCustom;
    private TextView typeHttp;
    private TextView typeSocks;

    public static void open(Context ctx, String recordId) {
        Intent i = new Intent(ctx, ProviderControlsActivity.class);
        i.putExtra(EXTRA_RECORD_ID, recordId == null ? "" : recordId);
        ctx.startActivity(i);
    }

    public static void openGlobal(Context ctx) {
        open(ctx, "");
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        recordId = getIntent() == null ? ""
            : orEmpty(getIntent().getStringExtra(EXTRA_RECORD_ID));
        globalMode = recordId.isEmpty();
        rec = globalMode ? null : ProviderStore.get(this, recordId);
        headersEditable = !globalMode && rec != null
            && ProviderHeaders.editable(rec);
        Core.nativeDiag(globalMode
            ? "provider controls opened: global proxy"
            : "provider controls opened: one provider");
        try {
            Core.nativePulse("provider_controls_opened");
        } catch (Throwable ignored) {}

        if (!globalMode) {
            headers.clear();
            headers.addAll(ProviderHeaders.load(this, rec));
            proxy = ProviderProxy.load(this, recordId);
        } else {
            proxy = ProviderProxy.loadGlobal(this);
        }

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this,
            globalMode ? "Global proxy" : "Connection controls",
            UiTheme.COLOR_TEXT));

        TextView hint = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        hint.setText(globalMode
            ? "Applies to every provider set to inherit. "
                + "Changes take effect on the next request."
            : (rec == null ? "" : rec.name)
                + ". Changes take effect on the next request.");
        root.addView(hint);

        if (headersEditable) {
            root.addView(sectionTitle("Custom headers"));
            TextView headersHint = UiTheme.text(this,
                UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
            headersHint.setText("Sent on every request through "
                + "this provider. Values are stored in the "
                + "KeyVault and never shown or logged.");
            root.addView(headersHint);
            headerHost = new LinearLayout(this);
            headerHost.setOrientation(LinearLayout.VERTICAL);
            root.addView(headerHost);
            TextView add = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, true);
            add.setText("+ Add header");
            add.setPadding(0, UiTheme.dp(this, UiTheme.GAP), 0,
                UiTheme.dp(this, UiTheme.GAP));
            add.setOnClickListener(v -> headerDialog(-1));
            root.addView(add);
            rebuildHeaders();
        } else if (!globalMode) {
            TextView note = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            note.setText("Custom headers are not available for "
                + "this provider.");
            root.addView(note);
        }

        root.addView(sectionTitle("Proxy"));
        LinearLayout modes = new LinearLayout(this);
        modes.setOrientation(LinearLayout.HORIZONTAL);
        modeInherit = UiTheme.segButton(this,
            globalMode ? "System default" : "Inherit",
            ProviderProxy.MODE_INHERIT.equals(proxy.mode));
        modeDirect = UiTheme.segButton(this, "Direct",
            ProviderProxy.MODE_DIRECT.equals(proxy.mode));
        modeCustom = UiTheme.segButton(this, "Custom",
            ProviderProxy.MODE_CUSTOM.equals(proxy.mode));
        modeInherit.setOnClickListener(v -> setMode(
            ProviderProxy.MODE_INHERIT));
        modeDirect.setOnClickListener(v -> setMode(
            ProviderProxy.MODE_DIRECT));
        modeCustom.setOnClickListener(v -> setMode(
            ProviderProxy.MODE_CUSTOM));
        modes.addView(modeInherit);
        modes.addView(modeDirect);
        modes.addView(modeCustom);
        root.addView(modes);

        proxyFields = new LinearLayout(this);
        proxyFields.setOrientation(LinearLayout.VERTICAL);
        root.addView(proxyFields);
        rebuildProxyFields();

        Button save = UiTheme.primaryButton(this, "Save");
        save.setOnClickListener(v -> saveAll());
        root.addView(save);

        setContentView(scroll);
    }

    private TextView sectionTitle(String label) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        t.setText(label);
        t.setPadding(0, UiTheme.dp(this, UiTheme.GAP), 0,
            UiTheme.dp(this, UiTheme.GAP));
        return t;
    }

    private void setMode(String mode) {
        readProxyFields();
        proxy.mode = mode;
        paintSeg(modeInherit, ProviderProxy.MODE_INHERIT.equals(mode));
        paintSeg(modeDirect, ProviderProxy.MODE_DIRECT.equals(mode));
        paintSeg(modeCustom, ProviderProxy.MODE_CUSTOM.equals(mode));
        rebuildProxyFields();
    }

    private void paintSeg(TextView seg, boolean selected) {
        if (selected) {
            seg.setBackground(UiTheme.pill(this,
                UiTheme.COLOR_SEG_SELECTED));
            seg.setTextColor(UiTheme.COLOR_ON_ACCENT);
        } else {
            seg.setBackground(null);
            seg.setTextColor(UiTheme.COLOR_MUTED);
        }
    }

    private void rebuildProxyFields() {
        if (proxyFields == null) return;
        proxyFields.removeAllViews();
        if (!ProviderProxy.MODE_CUSTOM.equals(proxy.mode)) return;

        LinearLayout types = new LinearLayout(this);
        types.setOrientation(LinearLayout.HORIZONTAL);
        typeHttp = UiTheme.segButton(this, "HTTP",
            ProviderProxy.TYPE_HTTP.equals(proxy.type));
        typeSocks = UiTheme.segButton(this, "SOCKS5",
            ProviderProxy.TYPE_SOCKS5.equals(proxy.type));
        typeHttp.setOnClickListener(v -> {
            readProxyFields();
            proxy.type = ProviderProxy.TYPE_HTTP;
            rebuildProxyFields();
        });
        typeSocks.setOnClickListener(v -> {
            readProxyFields();
            proxy.type = ProviderProxy.TYPE_SOCKS5;
            rebuildProxyFields();
        });
        types.addView(typeHttp);
        types.addView(typeSocks);
        proxyFields.addView(types);

        hostInput = field("Proxy host", proxy.host, false);
        proxyFields.addView(hostInput);
        portInput = field("Port", String.valueOf(proxy.port), false);
        portInput.setInputType(InputType.TYPE_CLASS_NUMBER);
        proxyFields.addView(portInput);
        if (ProviderProxy.TYPE_HTTP.equals(proxy.type)) {
            userInput = field("Proxy username", proxy.username, false);
            proxyFields.addView(userInput);
            passInput = field("Proxy password", proxy.password, true);
            proxyFields.addView(passInput);
        } else {
            userInput = null;
            passInput = null;
            TextView socksNote = UiTheme.text(this,
                UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
            socksNote.setText("Proxy authentication is available "
                + "for HTTP proxies.");
            proxyFields.addView(socksNote);
        }
    }

    private EditText field(String label, String value, boolean secret) {
        EditText e = new EditText(this);
        e.setHint(label);
        e.setText(value == null ? "" : value);
        e.setSingleLine(true);
        e.setTextColor(UiTheme.COLOR_TEXT);
        e.setHintTextColor(UiTheme.COLOR_MUTED);
        if (secret) {
            e.setInputType(InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        }
        return e;
    }

    /** Pull the visible proxy fields back into the record.
     *  Fields that are not on screen keep their values. */
    private void readProxyFields() {
        if (hostInput != null && hostInput.getParent() != null) {
            proxy.host = hostInput.getText().toString().trim();
        }
        if (portInput != null && portInput.getParent() != null) {
            try {
                proxy.port = Integer.parseInt(
                    portInput.getText().toString().trim());
            } catch (NumberFormatException e) {
                proxy.port = 0;
            }
        }
        if (userInput != null && userInput.getParent() != null) {
            proxy.username = userInput.getText().toString();
        }
        if (passInput != null && passInput.getParent() != null) {
            proxy.password = passInput.getText().toString();
        }
        if (ProviderProxy.TYPE_SOCKS5.equals(proxy.type)) {
            proxy.username = "";
            proxy.password = "";
        }
    }

    private void rebuildHeaders() {
        if (headerHost == null) return;
        headerHost.removeAllViews();
        for (int i = 0; i < headers.size(); i++) {
            final int idx = i;
            ProviderHeaders.Header h = headers.get(i);
            TextView row = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            row.setText(h.name + "  "
                + (h.value.isEmpty() ? "(no value)"
                    : KeyVault.mask(h.value))
                + (h.enabled ? "" : "  (off)"));
            row.setPadding(0, UiTheme.dp(this, UiTheme.GAP), 0,
                UiTheme.dp(this, UiTheme.GAP));
            row.setOnClickListener(v -> headerDialog(idx));
            headerHost.addView(row);
        }
        if (headers.isEmpty()) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            none.setText("No custom headers yet.");
            headerHost.addView(none);
        }
    }

    private void headerDialog(final int idx) {
        final ProviderHeaders.Header existing =
            idx >= 0 ? headers.get(idx) : null;
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        final EditText nameInput = field("Header name",
            existing == null ? "" : existing.name, false);
        final EditText valueInput = field("Header value",
            existing == null ? "" : existing.value, false);
        final Switch enabledSwitch = new Switch(this);
        enabledSwitch.setText("Enabled");
        enabledSwitch.setTextColor(UiTheme.COLOR_TEXT);
        enabledSwitch.setChecked(existing == null || existing.enabled);
        box.addView(nameInput);
        box.addView(valueInput);
        box.addView(enabledSwitch);
        AlertDialog.Builder b = new AlertDialog.Builder(this)
            .setTitle(existing == null ? "Add header" : "Edit header")
            .setView(box)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Save header", (d, w) -> {
                ProviderHeaders.Header h = new ProviderHeaders.Header(
                    nameInput.getText().toString(),
                    valueInput.getText().toString(),
                    enabledSwitch.isChecked());
                List<ProviderHeaders.Header> trial =
                    new ArrayList<ProviderHeaders.Header>(headers);
                if (existing == null) {
                    trial.add(h);
                } else {
                    trial.set(idx, h);
                }
                String err = ProviderHeaders.validate(trial);
                if (!err.isEmpty()) {
                    popup(err);
                    return;
                }
                headers.clear();
                headers.addAll(trial);
                rebuildHeaders();
            });
        if (existing != null) {
            b.setNeutralButton("Remove", (d, w) -> {
                headers.remove(idx);
                rebuildHeaders();
            });
        }
        b.show();
    }

    private void saveAll() {
        readProxyFields();
        if (headersEditable) {
            String err = ProviderHeaders.save(this, rec, headers);
            if (!err.isEmpty()) {
                popup(err);
                return;
            }
        }
        String err = globalMode
            ? ProviderProxy.saveGlobal(this, proxy)
            : ProviderProxy.save(this, recordId, proxy);
        if (!err.isEmpty()) {
            popup(err);
            return;
        }
        Core.nativeDiag("provider controls saved");
        finish();
    }

    /** A refusal or error in a plain popup box, never a
     *  small inline line (David's rule). */
    private void popup(String message) {
        new AlertDialog.Builder(this)
            .setMessage(message)
            .setPositiveButton("OK", null)
            .show();
    }

    private static String orEmpty(String s) {
        return s == null ? "" : s;
    }
}
