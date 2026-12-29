package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.os.Bundle;
import android.provider.Settings;
import android.text.InputType;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import org.json.JSONObject;

/**
 * The privilege bridge settings surface: the start
 * flow for Alpha83's own privileged server, reached
 * from the Settings row "Privilege bridge".
 *
 * The surface carries, in plain words:
 * - The state of the bridge and the privilege level
 *   the server's own check reported (never a
 *   stronger claim).
 * - The pairing card: the steps, the pairing port
 *   and code fields, and the Pair button. Pairing
 *   happens inside Alpha83 against the phone's own
 *   wireless debugging; no computer and no separate
 *   app are involved. The code field is a password
 *   field; the code is wiped after every attempt
 *   and is never stored or logged.
 * - The start card: Start on the wireless road and,
 *   where root exists, Start with root.
 * - The restart card, shown when the policy offers
 *   it: after a reboot the server is stopped, the
 *   pairing is still saved, and one tap restarts
 *   the server with no new pairing code.
 * - The honest limits card: the server stops at
 *   every reboot, and the next Alpha83 start raises
 *   it again on its own from the saved pairing; a
 *   new pairing is needed only when the pairing
 *   itself is gone or refused; ADB privilege is
 *   limited and depends on the Android version; the
 *   external Shizuku route remains as a fallback
 *   transport.
 *
 * The normal path is no path on this screen at all:
 * the server auto-starts when Alpha83 starts and
 * the launch check verifies it (David's order,
 * 2026-12-26). Everything manual on this screen is
 * the recovery path, and the screen says so.
 *
 * All flow decisions come from the core policy
 * through PrivilegeFlow; this screen renders and
 * collects, in that order.
 */
public class PrivilegeActivity extends Activity {

    public static final String TITLE = "Privilege bridge";

    public static final String LIMITS_TEXT =
        "Honest limits. The privileged server stops at every "
            + "reboot, but the next Alpha83 start raises it "
            + "again on its own from your saved pairing, and "
            + "the check at start verifies it is on and says "
            + "the level it reached. A new pairing is needed "
            + "only when the pairing itself is gone or "
            + "refused. ADB privilege is limited and what it "
            + "can reach depends on the Android version; it "
            + "is not root. Silent install and privileged "
            + "control ride this bridge first; the external "
            + "Shizuku route stays as a fallback transport.";

    public static final String RECOVERY_TEXT =
        "This manual flow is the recovery path. It is used "
            + "only when the automatic start check fails: "
            + "Alpha83 starts the server on its own at every "
            + "app start, from the saved pairing, and verifies "
            + "it is on. Pair or start by hand here only when "
            + "the status above says the server is off.";

    public static final String PAIR_INTRO =
        "Pair once, from inside Alpha83. No computer and no "
            + "separate app are involved.";

    private TextView statusLine;
    private TextView checkLine;
    private TextView levelLine;
    private TextView secureLine;
    private TextView raiseLine;
    private TextView messageLine;
    private EditText pairingPortField;
    private EditText pairingCodeField;
    private EditText connectPortField;
    private EditText fixedPortField;
    private Button grantButton;
    private Button restartButton;
    private volatile boolean working;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("privilege bridge settings opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);
        root.addView(BackBar.build(this, TITLE, UiTheme.COLOR_TEXT));

        root.addView(card(statusCard()));
        root.addView(card(pairCard()));
        root.addView(card(startCard()));
        root.addView(card(portCard()));
        root.addView(card(restartCard()));
        root.addView(card(limitsCard()));

        setContentView(scroll);
        PrivilegeFlow.refresh(this);
        render(null);
        discoverPorts();
    }

    @Override
    protected void onResume() {
        super.onResume();
        PrivilegeFlow.refresh(this);
        render(null);
    }

    private LinearLayout card(LinearLayout inner) {
        LinearLayout wrap = new LinearLayout(this);
        wrap.setOrientation(LinearLayout.VERTICAL);
        wrap.setBackground(UiTheme.roundedEdge(this,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE, 12, false));
        int pad = UiTheme.dp(this, 12);
        wrap.setPadding(pad, pad, pad, pad);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(this, 8), 0, 0);
        wrap.setLayoutParams(lp);
        wrap.addView(inner);
        return wrap;
    }

    private TextView text(String value, int color, float sizeSp) {
        TextView tv = new TextView(this);
        tv.setText(value);
        tv.setTextColor(color);
        tv.setTextSize(sizeSp);
        return tv;
    }

    private LinearLayout statusCard() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.addView(text("Status", UiTheme.COLOR_TEXT, 16));
        statusLine = text("", UiTheme.COLOR_MUTED, 14);
        box.addView(statusLine);
        checkLine = text("", UiTheme.COLOR_MUTED, 14);
        box.addView(checkLine);
        levelLine = text("", UiTheme.COLOR_MUTED, 14);
        box.addView(levelLine);
        secureLine = text("", UiTheme.COLOR_MUTED, 14);
        box.addView(secureLine);
        raiseLine = text("", UiTheme.COLOR_MUTED, 14);
        box.addView(raiseLine);
        grantButton = UiTheme.secondaryButton(this,
            "Grant through the bridge");
        grantButton.setOnClickListener(v -> onGrantTapped());
        box.addView(grantButton);
        messageLine = text("", UiTheme.COLOR_BADGE_TEXT, 14);
        box.addView(messageLine);
        return box;
    }

    /**
     * The ADB port card (0.36.127, the port of the
     * reference's port controls): the fixed-port
     * switch and its port, both named settings. The
     * switch is off by default, and the card says
     * why: discovery of the wireless debugging port
     * is the normal road and needs no fixed port,
     * while a fixed port stays open for any host to
     * try until ADB restarts.
     */
    private LinearLayout portCard() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.addView(text("ADB port", UiTheme.COLOR_TEXT, 16));
        box.addView(text(
            "Off by default. Alpha83 finds the wireless "
                + "debugging port on its own each time; "
                + "turn this on only to pin ADB to one "
                + "fixed port after each start. A fixed "
                + "port stays reachable on the network "
                + "until ADB restarts, which is why it is "
                + "not the default.",
            UiTheme.COLOR_MUTED, 14));
        JSONObject cfg = privilegeConfig();
        boolean enabled = cfg != null
            && cfg.optBoolean("fixed_port_enabled", false);
        int fixed = cfg != null ? cfg.optInt("fixed_port", 5555)
            : 5555;
        final Switch sw = new Switch(this);
        sw.setText("Use a fixed ADB port");
        sw.setTextColor(UiTheme.COLOR_TEXT);
        sw.setChecked(enabled);
        sw.setOnCheckedChangeListener((button, now) -> {
            boolean saved = false;
            try {
                saved = Core.nativeSetPrivilegeFixedPortEnabled(now);
            } catch (Throwable ignored) {}
            if (!saved) {
                sw.setChecked(!now);
                render("That change could not be saved.");
            } else {
                render(now
                    ? "Fixed port on. The next start switches "
                        + "ADB to the port below."
                    : "Fixed port off. Discovery is the road "
                        + "again.");
            }
        });
        box.addView(sw);
        fixedPortField = numberField("Fixed port");
        fixedPortField.setText(String.valueOf(fixed));
        box.addView(fixedPortField);
        Button save = UiTheme.secondaryButton(this, "Save port");
        save.setOnClickListener(v -> onSaveFixedPort());
        box.addView(save);
        Button forget = UiTheme.secondaryButton(this,
            "Forget pairing");
        forget.setOnClickListener(v -> onForgetTapped());
        box.addView(forget);
        box.addView(text(
            "Forget pairing removes the stored pairing and "
                + "keys from this phone. The next start then "
                + "needs the one-time pairing again.",
            UiTheme.COLOR_MUTED, 14));
        return box;
    }

    /** The privilege config JSON from the core, or
     *  null. */
    private JSONObject privilegeConfig() {
        try {
            String text = Core.nativePrivilegeConfigJson();
            return text != null ? new JSONObject(text) : null;
        } catch (Throwable ignored) {}
        return null;
    }

    /** The grant retry (0.36.127, the port of the
     *  reference's permission retry): with the server
     *  up, run the self-grant again and say plainly
     *  what came back. */
    private void onGrantTapped() {
        if (working) return;
        working = true;
        render("Granting through the bridge.");
        new Thread(() -> {
            boolean held = PrivilegeSelfGrant.ensureGranted(this);
            final String line = held
                ? "Secure settings permission held. After a "
                    + "reboot, Alpha83 can turn wireless "
                    + "debugging back on by itself."
                : "The grant did not land. Some makers add "
                    + "their own developer security switch "
                    + "that must be on first; without the "
                    + "permission the bridge still raises "
                    + "whenever wireless debugging is on.";
            runOnUiThread(() -> {
                working = false;
                render(line);
            });
        }).start();
    }

    private void onSaveFixedPort() {
        String text = fixedPortField.getText().toString().trim();
        final int port;
        try {
            port = Integer.parseInt(text);
        } catch (Exception e) {
            render("Type the fixed port as a number.");
            return;
        }
        boolean saved = false;
        try {
            saved = Core.nativeSetPrivilegeFixedPort(port);
        } catch (Throwable ignored) {}
        render(saved
            ? "Fixed port saved: " + port + "."
            : "That port could not be saved. Use a number "
                + "from 1 to 65535.");
    }

    /** Forget pairing, behind a plain confirm: it is
     *  the one destructive control on this screen. */
    private void onForgetTapped() {
        new AlertDialog.Builder(this)
            .setMessage("Forget the stored pairing? The next "
                + "start will need the one-time pairing again.")
            .setPositiveButton("Forget", (dialog, which) -> {
                PrivilegeFlow.forgetPairing(this);
                render("Pairing forgotten. Pair again from "
                    + "the recovery card above when you are "
                    + "ready.");
            })
            .setNegativeButton("Keep", null)
            .show();
    }

    private LinearLayout pairCard() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.addView(text("Recovery: pair with wireless debugging",
            UiTheme.COLOR_TEXT, 16));
        box.addView(text(RECOVERY_TEXT, UiTheme.COLOR_MUTED, 14));
        box.addView(text(PAIR_INTRO, UiTheme.COLOR_MUTED, 14));
        String[] steps = {
            "1. Open Developer options with the button below, "
                + "then Wireless debugging, and turn it on. "
                + "(Developer options itself is turned on in "
                + "system Settings, About phone, by tapping "
                + "Build number seven times; that switch is "
                + "Android's, and no app can flip it for you.)",
            "2. On that screen, tap Pair device with pairing "
                + "code. The phone shows a code and a pairing port.",
            "3. Type the port and the code here and tap Pair. "
                + "The start follows on its own; there is no "
                + "second tap.",
            "4. Pairing is stored on the phone. It survives a "
                + "reboot, so a restart never asks for a new code.",
        };
        for (String stepText : steps) {
            box.addView(text(stepText, UiTheme.COLOR_MUTED, 14));
        }
        Button devOptions = UiTheme.secondaryButton(this,
            "Open Developer options");
        devOptions.setOnClickListener(v -> openDeveloperOptions());
        box.addView(devOptions);
        pairingPortField = numberField("Pairing port");
        box.addView(pairingPortField);
        pairingCodeField = new EditText(this);
        pairingCodeField.setHint("Pairing code");
        pairingCodeField.setInputType(InputType.TYPE_CLASS_NUMBER
            | InputType.TYPE_NUMBER_VARIATION_PASSWORD);
        pairingCodeField.setTextColor(UiTheme.COLOR_TEXT);
        pairingCodeField.setHintTextColor(UiTheme.COLOR_MUTED);
        box.addView(pairingCodeField);
        Button pair = UiTheme.secondaryButton(this, "Pair");
        pair.setOnClickListener(v -> onPairTapped());
        box.addView(pair);
        return box;
    }

    private LinearLayout startCard() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.addView(text("Recovery: start the privileged server",
            UiTheme.COLOR_TEXT, 16));
        box.addView(text(
            "Starts Alpha83's own privileged server on this "
                + "phone, with the shell identity ADB gives it.",
            UiTheme.COLOR_MUTED, 14));
        connectPortField = numberField("Wireless debugging port");
        box.addView(connectPortField);
        Button start = UiTheme.secondaryButton(this,
            "Start the server");
        start.setOnClickListener(v -> onStartTapped());
        box.addView(start);
        Button root = UiTheme.secondaryButton(this,
            "Start with root");
        root.setOnClickListener(v -> onRootTapped());
        box.addView(root);
        return box;
    }

    private LinearLayout restartCard() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.addView(text("After a reboot",
            UiTheme.COLOR_TEXT, 16));
        box.addView(text(
            "The server stops at every reboot. Your pairing "
                + "is still saved, so the next Alpha83 start "
                + "raises it again on its own and verifies it; "
                + "no tap and no new pairing code. This button "
                + "is the recovery path when that automatic "
                + "raise has failed.",
            UiTheme.COLOR_MUTED, 14));
        restartButton = UiTheme.secondaryButton(this,
            "Restart the server");
        restartButton.setOnClickListener(v -> onStartTapped());
        box.addView(restartButton);
        return box;
    }

    private LinearLayout limitsCard() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.addView(text("Limits", UiTheme.COLOR_TEXT, 16));
        box.addView(text(LIMITS_TEXT, UiTheme.COLOR_MUTED, 14));
        return box;
    }

    private EditText numberField(String hint) {
        EditText field = new EditText(this);
        field.setHint(hint);
        field.setInputType(InputType.TYPE_CLASS_NUMBER);
        field.setTextColor(UiTheme.COLOR_TEXT);
        field.setHintTextColor(UiTheme.COLOR_MUTED);
        return field;
    }

    private void render(String message) {
        String state = PrivilegeFlow.stateWord(this);
        if (statusLine != null) {
            statusLine.setText("Bridge state: "
                + state.replace('_', ' '));
        }
        if (checkLine != null) {
            JSONObject check =
                Alpha83PrivilegeAutoStart.checkJson(this);
            checkLine.setText(check.optString("user_line", ""));
        }
        if (levelLine != null) {
            String level = PrivilegeProbe.reportedLevelWord(this);
            String line;
            if ("root".equals(level)) {
                line = "Privilege level: root. The server runs as root.";
            } else if ("shell".equals(level)) {
                line = "Privilege level: shell (ADB). Stronger than "
                    + "the app alone, weaker than root. What it can "
                    + "reach depends on the Android version.";
            } else {
                line = "Privilege level: none. The privileged "
                    + "server is not running.";
            }
            levelLine.setText(line);
        }
        if (secureLine != null) {
            secureLine.setText(PrivilegeSelfGrant.holdsPermission(this)
                ? "Secure settings permission: held. After a "
                    + "reboot, Alpha83 turns wireless debugging "
                    + "back on by itself."
                : "Secure settings permission: not held. The "
                    + "bridge raises whenever wireless debugging "
                    + "is on; it cannot turn it on by itself.");
        }
        if (raiseLine != null) {
            String word =
                Alpha83PrivilegeAutoStart.lastRaiseWord(this);
            String line =
                Alpha83PrivilegeAutoStart.lastRaiseLine(this);
            raiseLine.setText(word.isEmpty()
                ? "Last automatic raise: none recorded yet."
                : "Last automatic raise: " + line);
        }
        if (grantButton != null) {
            // The grant retry is offered exactly when it
            // can work: the server is up and the
            // permission is missing (0.36.127).
            boolean offer = PrivilegeProbe.serverAlive(this)
                && !PrivilegeSelfGrant.holdsPermission(this);
            grantButton.setVisibility(offer ? View.VISIBLE
                : View.GONE);
            grantButton.setEnabled(offer && !working);
        }
        if (messageLine != null && message != null) {
            messageLine.setText(message);
        }
        if (restartButton != null) {
            // The recovery start: offered whenever the
            // server is off, which is exactly when the
            // automatic raise has failed or not run.
            restartButton.setEnabled(
                !working && !PrivilegeProbe.serverAlive(this));
        }
    }

    private void onPairTapped() {
        if (working) return;
        String portText = pairingPortField.getText().toString().trim();
        String codeText = pairingCodeField.getText().toString().trim();
        pairingCodeField.setText("");
        if (codeText.length() != 6 || !codeText.matches("[0-9]+")) {
            render("That code is not six digits. Check the code "
                + "on the wireless debugging screen and type it again.");
            return;
        }
        final int port;
        try {
            port = Integer.parseInt(portText);
        } catch (Exception e) {
            render("Type the pairing port the wireless debugging "
                + "screen shows.");
            return;
        }
        final char[] code = codeText.toCharArray();
        working = true;
        render("Pairing with wireless debugging on this phone.");
        new Thread(() -> {
            JSONObject step = PrivilegeFlow.pair(this, port, code);
            String line = step.optString("user_line", "");
            // The start follows the pairing on its own
            // (0.36.127: no second tap to begin). With
            // the pairing stored and the server still
            // down, run the same wireless start road
            // the auto-start raises on, at the port
            // discovery finds.
            if (PrivilegeFlow.pairingStored(this)
                    && !PrivilegeProbe.serverAlive(this)) {
                int connect = PrivilegeDiscovery.discoverConnectPort(
                    this, 4000);
                if (connect <= 0) connect = fallbackConnectPort();
                JSONObject started =
                    PrivilegeFlow.startWireless(this, connect);
                String startLine = started.optString("user_line", "");
                if (!startLine.isEmpty()) line = startLine;
            }
            final String out = line;
            runOnUiThread(() -> {
                working = false;
                render(out);
            });
        }).start();
    }

    /** The connect port of last resort for the
     *  pair-then-start chain: the configured default
     *  from the core, or 5555. */
    private int fallbackConnectPort() {
        try {
            String text = Core.nativePrivilegeConfigJson();
            if (text != null) {
                return new JSONObject(text)
                    .optInt("adb_default_port", 5555);
            }
        } catch (Throwable ignored) {}
        return 5555;
    }

    /** Deep-link to the Developer options settings
     *  page, the deepest page Android lets an app open
     *  (wireless debugging lives on it). Falls back to
     *  the top Settings page when a device does not
     *  answer the specific action. This link is a
     *  convenience inside the walk-through, never a
     *  gate: the steps above work without it. */
    private void openDeveloperOptions() {
        try {
            startActivity(new Intent(
                Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS));
            return;
        } catch (Throwable ignored) {}
        try {
            startActivity(new Intent(Settings.ACTION_SETTINGS));
        } catch (Throwable ignored) {}
    }

    private void onStartTapped() {
        if (working) return;
        String portText = connectPortField.getText().toString().trim();
        final int port;
        try {
            port = Integer.parseInt(portText);
        } catch (Exception e) {
            render("Type the wireless debugging port, or wait for "
                + "Alpha83 to find it on its own.");
            return;
        }
        working = true;
        render("Connecting to wireless debugging on this phone.");
        new Thread(() -> {
            JSONObject step = PrivilegeFlow.startWireless(this, port);
            final String line = step.optString("user_line", "");
            runOnUiThread(() -> {
                working = false;
                render(line);
            });
        }).start();
    }

    private void onRootTapped() {
        if (working) return;
        if (!PrivilegeStarter.rootAvailable()) {
            render("This phone does not offer the root road. Use "
                + "the wireless debugging road.");
            return;
        }
        working = true;
        render("Starting the privileged server as root.");
        new Thread(() -> {
            JSONObject step = PrivilegeFlow.startRoot(this);
            final String line = step.optString("user_line", "");
            runOnUiThread(() -> {
                working = false;
                render(line);
            });
        }).start();
    }

    /** Fill the port fields from mDNS discovery, the
     *  way the connect and pairing ports are found
     *  without typing them. Typed values always win:
     *  a field the user filled is left alone. */
    private void discoverPorts() {
        new Thread(() -> {
            final int connect = PrivilegeDiscovery.discoverPort(
                this, PrivilegeDiscovery.TYPE_CONNECT, 4000);
            final int pairing = PrivilegeDiscovery.discoverPort(
                this, PrivilegeDiscovery.TYPE_PAIRING, 4000);
            runOnUiThread(() -> {
                if (connect > 0 && connectPortField != null
                        && connectPortField.getText().length() == 0) {
                    connectPortField.setText(String.valueOf(connect));
                }
                if (pairing > 0 && pairingPortField != null
                        && pairingPortField.getText().length() == 0) {
                    pairingPortField.setText(String.valueOf(pairing));
                }
            });
        }).start();
    }
}
