package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Bundle;
import android.text.Editable;
import android.text.TextWatcher;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The Devices sheet (Phase 14, the connection
 * release): the user's paired computers, in the
 * Antigravity study shape. Filter rows (All devices /
 * Remote), a search field, device rows carrying the
 * connection state the Rust core reads from the real
 * registry, the honest empty text, and one Connect a
 * Computer row.
 *
 * All logic lives in Rust (pa-device-link) behind
 * Core.nativeDeviceLinkSheetJson and
 * Core.nativeDeviceLinkCommand; this screen only
 * renders rows and moves strings. Pairing: the connect
 * row shows the pairing hint (the computer side's
 * Remote Control setting is what makes a computer show
 * its code) and a field for the scanned code's text.
 * The field is the seam a camera scanner plugs into;
 * it is also how the emulator proof drives pairing,
 * because the clone has no camera pointed at a real
 * computer screen. A refused pairing answers in a
 * plain popup box, never an inline line.
 */
public class DevicesActivity extends Activity {

    private LinearLayout listHost;
    private String filter = "all";
    private String search = "";
    private String pairingHint = "";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("devices sheet opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(SettingsPalette.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(SettingsPalette.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);
        root.addView(BackBar.build(this, "Devices",
            SettingsPalette.COLOR_TEXT));

        EditText searchField = new EditText(this);
        searchField.setHint("Search devices");
        searchField.setSingleLine(true);
        searchField.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) { }
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) { }
            @Override public void afterTextChanged(Editable s) {
                search = s == null ? "" : s.toString();
                rebuild();
            }
        });
        root.addView(searchField);

        listHost = new LinearLayout(this);
        listHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(listHost);
        setContentView(scroll);
        rebuild();
    }

    private void rebuild() {
        if (listHost == null) return;
        listHost.removeAllViews();
        try {
            JSONObject sheet = new JSONObject(
                Core.nativeDeviceLinkSheetJson(filter, search));
            pairingHint = sheet.optString("pairing_hint", "");
            JSONArray rows = sheet.optJSONArray("rows");
            if (rows == null) return;
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                String kind = row.optString("kind", "");
                TextView tv = UiTheme.text(this, UiTheme.TEXT_BODY,
                    SettingsPalette.COLOR_TEXT, "device".equals(kind));
                String label = row.optString("label", "");
                if ("filter".equals(kind) && row.optBoolean("checked", false)) {
                    label = label + " (selected)";
                }
                tv.setText(label);
                tv.setPadding(0, UiTheme.dp(this, UiTheme.GAP), 0,
                    UiTheme.dp(this, UiTheme.GAP));
                final String rowKind = kind;
                final String rowLabel = row.optString("label", "");
                final String deviceId = row.optString("device_id", "");
                tv.setOnClickListener(v -> onRowTap(rowKind, rowLabel, deviceId));
                listHost.addView(tv);
            }
        } catch (Exception e) {
            Core.nativeDiag("devices sheet render failed: " + e.getClass().getSimpleName());
        }
    }

    private void onRowTap(String kind, String label, String deviceId) {
        if ("filter".equals(kind)) {
            filter = label != null && label.startsWith("Remote") ? "remote" : "all";
            rebuild();
        } else if ("connect".equals(kind)) {
            pairingDialog();
        } else if ("device".equals(kind)) {
            deviceDialog(deviceId);
        }
    }

    /** The pairing surface: the hint first (pairing is
     *  gated by the computer side's Remote Control
     *  setting), then the scanned code's text field. */
    private void pairingDialog() {
        EditText input = new EditText(this);
        input.setHint("Pairing code text");
        new AlertDialog.Builder(this)
            .setTitle("Connect a Computer")
            .setMessage(pairingHint)
            .setView(input)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Pair", (d, w) -> {
                try {
                    JSONObject cmd = new JSONObject();
                    cmd.put("cmd", "pair");
                    cmd.put("payload", input.getText() == null
                        ? "" : input.getText().toString());
                    runCommand(cmd);
                } catch (Exception e) {
                    Core.nativeDiag("devices pair build failed: "
                        + e.getClass().getSimpleName());
                }
            })
            .show();
    }

    /** One device's actions: open its line, or remove
     *  it. Starting a run against a device goes through
     *  the run surfaces, which frame it through the
     *  core's start_run command with the placement gate
     *  and the approvals rung in force; this sheet never
     *  starts a run by itself. */
    private void deviceDialog(String deviceId) {
        new AlertDialog.Builder(this)
            .setTitle("Computer")
            .setItems(new String[]{"Open the line", "Remove"}, (d, which) -> {
                try {
                    JSONObject cmd = new JSONObject();
                    if (which == 0) {
                        cmd.put("cmd", "line_open");
                        cmd.put("now_ms", System.currentTimeMillis());
                    } else {
                        cmd.put("cmd", "remove");
                    }
                    cmd.put("device_id", deviceId);
                    runCommand(cmd);
                } catch (Exception e) {
                    Core.nativeDiag("devices command build failed: "
                        + e.getClass().getSimpleName());
                }
            })
            .show();
    }

    /** Run one command, pulse its events, show a
     *  refusal in a plain popup box, and rebuild. */
    private void runCommand(JSONObject cmd) {
        try {
            JSONObject result = new JSONObject(
                Core.nativeDeviceLinkCommand(cmd.toString()));
            pulseEvents(result);
            if (!result.optBoolean("ok", false)) {
                new AlertDialog.Builder(this)
                    .setMessage(result.optString("note", "That did not work."))
                    .setPositiveButton("OK", null)
                    .show();
            }
        } catch (Exception e) {
            Core.nativeDiag("devices command failed: " + e.getClass().getSimpleName());
        }
        rebuild();
    }

    /** Pulse the telemetry events a command result
     *  carries: event names only, through the existing
     *  Beacon path. */
    private void pulseEvents(JSONObject result) {
        JSONArray events = result.optJSONArray("events");
        if (events == null) return;
        for (int i = 0; i < events.length(); i++) {
            String name = events.optString(i, "");
            if (!name.isEmpty()) {
                try {
                    Core.nativePulse(name);
                } catch (Exception e) {
                    Core.nativeDiag("devices pulse failed: "
                        + e.getClass().getSimpleName());
                }
            }
        }
    }
}
