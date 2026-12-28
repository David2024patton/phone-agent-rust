package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.Locale;

/**
 * The Hands and acting settings screen (Phase 8 part two),
 * reached from the Settings row of the same name. It mirrors
 * the Eyes and screen reading screen card for card: a status
 * card, a switches card, a second screen card, and a test
 * card.
 *
 * The status card carries the eyes line (the same wording
 * the Eyes screen uses) and the hands line: whether the
 * hands are armed for an agent run right now, from
 * HandsControl. The switches card renders the actions
 * settings from Core.nativeActionsSettingsJson: the master
 * switch, one toggle per tool, the background work switch,
 * and the emergency stop switch, plus the battery floor and
 * heat pause as plain lines. Every switch change saves the
 * whole settings JSON back through
 * Core.nativeSaveActionsSettings at once; a refused save
 * reverts the switch, exactly as the Eyes screen does.
 *
 * The second screen card shows the session policy's own
 * line, the Shizuku facts in plain words, and the road into
 * the capsule. The test card runs the tap test through
 * Core.nativeActionsTestTap, the same path the agent's tap
 * tool runs. The device line at the bottom reads the
 * battery through ActionTools.deviceStatusJson.
 *
 * HandsControl and ActionTools are the actions lane's
 * classes; every call into them is guarded so a missing or
 * failing hand never crashes this screen.
 */
public class HandsActivity extends Activity {

    public static final String LOAD_FAILED_LINE =
        "Hands settings could not be loaded.";

    public static final String TITLE = "Hands and acting";

    public static final String MASTER_TITLE = "Acting";
    public static final String MASTER_LINE =
        "The assistant's hands: tapping, typing, and opening "
            + "apps. Turn the whole family off here.";

    public static final String HANDS_ARMED_LINE =
        "The hands are armed for an agent run right now.";
    public static final String HANDS_IDLE_LINE =
        "The hands work during agent runs. They are not "
            + "running now.";

    public static final String BACKGROUND_TITLE =
        "Background work";
    public static final String BACKGROUND_LINE =
        "Let the hands keep working while another app is in "
            + "front, on the second screen.";
    public static final String EMERGENCY_TITLE =
        "Emergency stop";
    public static final String EMERGENCY_LINE =
        "While this is on, the hands stop at once and stay "
            + "stopped. Every hand action is refused until "
            + "you turn this switch off.";

    public static final String TARGET_LABEL = "Hands test target";
    public static final String TARGET_TAPPED_LABEL =
        "Hands test target: tapped";
    public static final String TEST_NOTE =
        "The test runs the same path the agent's tap tool "
            + "runs. Tap the target yourself to set or clear "
            + "its tapped state.";

    private static final int DIVIDER_H = 1;

    // The working copy of the settings JSON. Every switch
    // reads from it and every save writes the whole of it.
    private JSONObject settings;
    // True while a switch is being set from code (a revert),
    // so the change listener does not save a second time.
    private boolean syncing;

    private LinearLayout secondScreenHolder;
    private TextView testResultView;
    private Button testTargetButton;
    private TextView deviceLine;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("hands settings opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this, TITLE, UiTheme.COLOR_TEXT));

        root.addView(withGapView(statusCard()));

        settings = loadSettings();
        if (settings == null) {
            LinearLayout card = UiTheme.rowCard(this);
            TextView failed = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            failed.setText(LOAD_FAILED_LINE);
            failed.setLineSpacing(0, 1.3f);
            card.addView(failed);
            root.addView(withGapView(card));
        } else {
            root.addView(withGapView(switchesCard()));
        }

        secondScreenHolder = new LinearLayout(this);
        secondScreenHolder.setOrientation(LinearLayout.VERTICAL);
        root.addView(withGapView(secondScreenHolder));
        refreshSecondScreenCard();

        root.addView(withGapView(testCard()));

        LinearLayout deviceCard = UiTheme.rowCard(this);
        deviceLine = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        deviceLine.setLineSpacing(0, 1.3f);
        deviceCard.addView(deviceLine);
        root.addView(withGapView(deviceCard));
        refreshDeviceLine();

        setContentView(scroll);
    }

    @Override
    protected void onResume() {
        super.onResume();
        refreshSecondScreenCard();
        refreshDeviceLine();
    }

    /** The settings JSON from the core, or null when it
     *  cannot be read or does not parse. */
    private JSONObject loadSettings() {
        try {
            String json = Core.nativeActionsSettingsJson();
            if (json == null || json.isEmpty()) {
                Core.nativeDiag("hands settings: load failed, empty reply");
                return null;
            }
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("hands settings: load failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /**
     * Saves the whole working settings JSON through the core.
     * A refusal or a failure is written to the diagnostics
     * here, and the caller reverts its control.
     */
    private boolean saveSettings(String what) {
        try {
            boolean ok = Core.nativeSaveActionsSettings(settings.toString());
            if (!ok) {
                Core.nativeDiag("hands settings: save refused for " + what);
            }
            return ok;
        } catch (Throwable t) {
            Core.nativeDiag("hands settings: save failed for " + what
                + " (" + t.getClass().getSimpleName() + ")");
            return false;
        }
    }

    // ---- Status card -------------------------------------------

    private LinearLayout statusCard() {
        LinearLayout card = UiTheme.rowCard(this);
        boolean eyesOn = false;
        try {
            eyesOn = PerceptionService.isEnabled();
        } catch (Throwable t) {
            Core.nativeDiag("hands settings: eyes check failed ("
                + t.getClass().getSimpleName() + ")");
        }
        TextView eyes = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        eyes.setText(eyesOn ? PerceptionActivity.STATUS_ON_LINE
            : PerceptionActivity.STATUS_OFF_LINE);
        eyes.setLineSpacing(0, 1.3f);
        card.addView(eyes);

        boolean armed = false;
        try {
            armed = HandsControl.isArmed();
        } catch (Throwable t) {
            Core.nativeDiag("hands settings: armed check failed ("
                + t.getClass().getSimpleName() + ")");
        }
        TextView hands = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        hands.setText(armed ? HANDS_ARMED_LINE : HANDS_IDLE_LINE);
        hands.setLineSpacing(0, 1.3f);
        hands.setLayoutParams(withGap());
        card.addView(hands);
        return card;
    }

    // ---- Switches card -------------------------------------------

    private LinearLayout switchesCard() {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout head = switchRow(MASTER_TITLE, MASTER_LINE,
            settings.optBoolean("master_enabled", false));
        final Switch masterToggle = (Switch) head.getTag();
        masterToggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = settings.optBoolean("master_enabled", false);
            try { settings.put("master_enabled", on); }
            catch (Exception ignored) {}
            if (!saveSettings("master switch")) {
                try { settings.put("master_enabled", old); }
                catch (Exception ignored) {}
                revert(masterToggle, old);
            } else {
                Core.nativeDiag("hands settings: master set to " + on);
            }
        });
        card.addView(head);

        JSONArray tools = settings.optJSONArray("tools");
        if (tools != null) {
            for (int i = 0; i < tools.length(); i++) {
                JSONObject tool = tools.optJSONObject(i);
                if (tool == null) continue;
                card.addView(divider());
                card.addView(toolRow(tool));
            }
        }

        String backgroundKey = firstPresentKey(
            "background_enabled", "background_work_enabled");
        if (backgroundKey != null) {
            card.addView(divider());
            card.addView(boolRow(backgroundKey, BACKGROUND_TITLE,
                BACKGROUND_LINE, "background switch"));
        }
        String emergencyKey = firstPresentKey(
            "emergency_stop", "emergency_stop_enabled");
        if (emergencyKey != null) {
            card.addView(divider());
            card.addView(boolRow(emergencyKey, EMERGENCY_TITLE,
                EMERGENCY_LINE, "emergency stop switch"));
        }

        if (settings.has("battery_floor_percent")) {
            card.addView(divider());
            card.addView(lineView("Battery floor: the hands pause at "
                + settings.optLong("battery_floor_percent", 0)
                + " percent."));
        }
        if (settings.has("heat_pause_tenths_celsius")) {
            double heat = settings.optLong("heat_pause_tenths_celsius", 0)
                / 10.0;
            card.addView(lineView("Heat pause: the hands pause when "
                + "the battery reaches "
                + String.format(Locale.US, "%.1f", heat)
                + " degrees."));
        } else if (settings.has("heat_pause_c")) {
            double heat = settings.optDouble("heat_pause_c", 0.0);
            card.addView(lineView("Heat pause: the hands pause when "
                + "the battery reaches "
                + String.format(Locale.US, "%.1f", heat)
                + " degrees."));
        }
        return card;
    }

    /** The first of the candidate keys the settings actually
     *  carry, or null when none does. The actions settings
     *  shape is the core's; this screen renders the switches
     *  the shape names rather than inventing ones it lacks. */
    private String firstPresentKey(String... keys) {
        if (settings == null) return null;
        for (String key : keys) {
            if (settings.has(key)) return key;
        }
        return null;
    }

    /** One switch row bound to a plain boolean settings key. */
    private LinearLayout boolRow(final String key, String title,
                                 String line, final String what) {
        LinearLayout row = switchRow(title, line,
            settings.optBoolean(key, false));
        final Switch toggle = (Switch) row.getTag();
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = settings.optBoolean(key, false);
            try { settings.put(key, on); }
            catch (Exception ignored) {}
            if (!saveSettings(what)) {
                try { settings.put(key, old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("hands settings: " + what
                    + " set to " + on);
            }
        });
        return row;
    }

    private LinearLayout toolRow(final JSONObject tool) {
        String name = tool.optString("name", "");
        LinearLayout row = switchRow(tool.optString("title", name),
            tool.optString("description", ""),
            tool.optBoolean("enabled", false));
        final Switch toggle = (Switch) row.getTag();
        toggle.setContentDescription(tool.optString("title", name));
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = tool.optBoolean("enabled", false);
            try { tool.put("enabled", on); }
            catch (Exception ignored) {}
            if (!saveSettings("tool " + name)) {
                try { tool.put("enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("hands settings: " + name
                    + " set to " + on);
            }
        });
        return row;
    }

    // ---- Second screen card --------------------------------------

    private void refreshSecondScreenCard() {
        if (secondScreenHolder == null) return;
        secondScreenHolder.removeAllViews();
        LinearLayout card = UiTheme.rowCard(this);

        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText("Second screen");
        card.addView(title);

        JSONObject step = null;
        try {
            step = VirtualDisplayTools.step(this, "probe");
        } catch (Throwable t) {
            Core.nativeDiag("hands settings: second screen probe "
                + "failed (" + t.getClass().getSimpleName() + ")");
        }
        String userLine = step == null ? ""
            : step.optString("user_line", "");
        TextView line = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        line.setText(userLine.isEmpty()
            ? VirtualDisplayTools.STEP_FAILED_LINE : userLine);
        line.setLineSpacing(0, 1.3f);
        line.setLayoutParams(withGap());
        card.addView(line);

        boolean installed = false;
        boolean alive = false;
        boolean granted = false;
        try {
            installed = ShizukuShim.isInstalled(this);
            alive = ShizukuShim.isAlive();
            granted = alive && ShizukuShim.isPermissionGranted();
        } catch (Throwable t) {
            Core.nativeDiag("hands settings: Shizuku facts failed ("
                + t.getClass().getSimpleName() + ")");
        }
        card.addView(lineView(installed
            ? "Shizuku is installed on this phone."
            : "Shizuku is not installed on this phone."));
        card.addView(lineView(alive
            ? "Shizuku is running."
            : "Shizuku is not running."));
        card.addView(lineView(granted
            ? "Alpha83 has Shizuku permission."
            : "Alpha83 does not have Shizuku permission yet."));

        // Alpha83's own privilege bridge (0.36.59): the
        // measured level of our own server, plus the
        // honest limits, in the same card. The external
        // lines above stay: that road is now the fallback
        // transport inside the one privilege module.
        TextView privTitle = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        privTitle.setText("Alpha83 privilege server");
        privTitle.setLayoutParams(withGap());
        card.addView(privTitle);
        String privStatus = "";
        try {
            privStatus = PrivilegeStatus.statusText(this);
        } catch (Throwable t) {
            Core.nativeDiag("hands settings: privilege status "
                + "failed (" + t.getClass().getSimpleName() + ")");
        }
        for (String privLine : privStatus.split("\n")) {
            if (!privLine.isEmpty()) {
                card.addView(lineView(privLine));
            }
        }
        Button checkPriv = UiTheme.secondaryButton(this,
            "Check Alpha83 privilege level");
        checkPriv.setLayoutParams(withGap());
        checkPriv.setOnClickListener(v -> {
            try {
                PrivilegeStatus.ensureLocalCarriage(
                    HandsActivity.this);
            } catch (Throwable t) {
                Core.nativeDiag("hands settings: privilege "
                    + "check failed ("
                    + t.getClass().getSimpleName() + ")");
            }
            refreshSecondScreenCard();
        });
        card.addView(checkPriv);

        Button open = UiTheme.secondaryButton(this, "Open the capsule");
        open.setLayoutParams(withGap());
        open.setOnClickListener(v -> {
            Core.nativeDiag("hands settings: opening the capsule");
            try {
                startActivity(new Intent(this, CapsuleActivity.class));
            } catch (Throwable t) {
                Core.nativeDiag("hands settings: the capsule could "
                    + "not open (" + t.getClass().getSimpleName() + ")");
                Toast.makeText(this, "The capsule could not be opened.",
                    Toast.LENGTH_LONG).show();
            }
        });
        card.addView(open);

        if (!granted) {
            Button request = UiTheme.secondaryButton(this,
                "Request Shizuku permission");
            request.setLayoutParams(withGap());
            request.setOnClickListener(v -> onRequestPermission());
            card.addView(request);
        }
        secondScreenHolder.addView(card);
    }

    private void onRequestPermission() {
        ShizukuShim.requestPermission(this, granted -> {
            if (granted) {
                ShizukuShim.recordPairedBoot(HandsActivity.this);
                try {
                    VirtualDisplayTools.step(HandsActivity.this,
                        "permission_granted");
                } catch (Throwable ignored) {}
            } else {
                try {
                    VirtualDisplayTools.step(HandsActivity.this,
                        "permission_denied");
                } catch (Throwable ignored) {}
            }
            refreshSecondScreenCard();
        });
    }

    // ---- Test card -------------------------------------------------

    private LinearLayout testCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText("Test the hands");
        card.addView(title);

        testTargetButton = UiTheme.secondaryButton(this, TARGET_LABEL);
        testTargetButton.setLayoutParams(withGap());
        testTargetButton.setOnClickListener(v -> {
            // Tapping the target toggles its own label, so
            // the user can set the tapped state the tap test
            // looks for, or clear it again.
            String now = testTargetButton.getText() == null
                ? "" : testTargetButton.getText().toString();
            testTargetButton.setText(TARGET_LABEL.equals(now)
                ? TARGET_TAPPED_LABEL : TARGET_LABEL);
        });
        card.addView(testTargetButton);

        Button run = UiTheme.secondaryButton(this, "Run the tap test");
        run.setLayoutParams(withGap());
        run.setOnClickListener(v -> runTapTest());
        card.addView(run);

        testResultView = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        testResultView.setLineSpacing(0, 1.3f);
        testResultView.setLayoutParams(withGap());
        card.addView(testResultView);

        TextView note = lineView(TEST_NOTE);
        note.setLayoutParams(withGap());
        card.addView(note);
        return card;
    }

    /** The tap test, on a worker thread: the core runs the
     *  same path the agent's tap tool runs against the test
     *  target, and its outcome text is shown in the card. */
    private void runTapTest() {
        if (testResultView != null) {
            testResultView.setText("Running the tap test...");
        }
        new Thread(() -> {
            String out;
            try {
                // The core reaches the phone side through the
                // registered tool host, which an agent run
                // normally registers. This screen can be the
                // first surface opened, so register one here
                // the same way AgentRunner does; a later run
                // replaces it with its own.
                try {
                    Core.nativeRegisterToolHost(new ToolHost(
                        HandsActivity.this));
                } catch (Throwable ignored) {}
                String reply = Core.nativeActionsTestTap(TARGET_LABEL);
                out = outcomeText(reply);
            } catch (Throwable t) {
                Core.nativeDiag("hands test: the tap test failed ("
                    + t.getClass().getSimpleName() + ")");
                out = "The tap test could not run.";
            }
            final String shown = out;
            runOnUiThread(() -> {
                if (testResultView != null) {
                    testResultView.setText(shown);
                }
            });
        }, "hands-test-tap").start();
    }

    /** The outcome text from a tap test reply: the reply
     *  itself when it is plain text, or its outcome wording
     *  when it arrives as JSON. */
    private static String outcomeText(String reply) {
        if (reply == null || reply.isEmpty()) {
            return "The tap test came back empty.";
        }
        try {
            JSONObject r = new JSONObject(reply);
            String out = r.optString("outcome", "");
            if (out.isEmpty()) out = r.optString("user_line", "");
            if (out.isEmpty()) out = r.optString("text", "");
            return out.isEmpty() ? reply : out;
        } catch (Throwable t) {
            return reply;
        }
    }

    // ---- Device line -----------------------------------------------

    /** Battery now, in plain words, from the actions lane's
     *  device status. The status arrives as JSON; the fields
     *  are read defensively and anything unreadable leaves a
     *  plain could-not-be-read line. */
    private void refreshDeviceLine() {
        if (deviceLine == null) return;
        String line;
        try {
            String json = ActionTools.deviceStatusJson(this);
            JSONObject status = new JSONObject(
                json == null ? "" : json);
            long percent = -1;
            if (status.has("battery_percent")) {
                percent = status.optLong("battery_percent", -1);
            } else if (status.has("percent")) {
                percent = status.optLong("percent", -1);
            }
            double temp = Double.NaN;
            if (status.has("battery_temp_tenths")) {
                temp = status.optLong("battery_temp_tenths", 0)
                    / 10.0;
            } else if (status.has("battery_temp_tenths_c")) {
                temp = status.optLong("battery_temp_tenths_c", 0)
                    / 10.0;
            } else if (status.has("temperature_tenths_c")) {
                temp = status.optLong("temperature_tenths_c", 0)
                    / 10.0;
            } else if (status.has("battery_temp_c")) {
                temp = status.optDouble("battery_temp_c", Double.NaN);
            }
            if (percent >= 0 && !Double.isNaN(temp)) {
                line = "Battery now: " + percent + " percent, "
                    + String.format(Locale.US, "%.1f", temp)
                    + " degrees.";
            } else if (percent >= 0) {
                line = "Battery now: " + percent + " percent.";
            } else {
                line = "The battery state could not be read.";
            }
        } catch (Throwable t) {
            Core.nativeDiag("hands settings: device status failed ("
                + t.getClass().getSimpleName() + ")");
            line = "The battery state could not be read.";
        }
        deviceLine.setText(line);
    }

    // ---- Shared row helpers (the PerceptionActivity pattern) -------

    private LinearLayout switchRow(String title, String description,
                                   boolean on) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.TOP);
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView titleView = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        titleView.setText(title);
        col.addView(titleView);
        if (description != null && !description.isEmpty()) {
            col.addView(lineView(description));
        }
        row.addView(col);
        Switch toggle = new Switch(this);
        toggle.setChecked(on);
        row.addView(toggle);
        row.setTag(toggle);
        return row;
    }

    private TextView lineView(String text) {
        TextView v = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        v.setText(text);
        v.setLineSpacing(0, 1.3f);
        return v;
    }

    private void revert(Switch toggle, boolean old) {
        syncing = true;
        toggle.setChecked(old);
        syncing = false;
        Toast.makeText(this, "That change could not be saved.",
            Toast.LENGTH_LONG).show();
    }

    private View divider() {
        View d = new View(this);
        d.setBackgroundColor(UiTheme.COLOR_EDGE);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(this, DIVIDER_H));
        lp.setMargins(0, UiTheme.dp(this, UiTheme.GAP),
            0, UiTheme.dp(this, UiTheme.GAP));
        d.setLayoutParams(lp);
        return d;
    }

    private LinearLayout.LayoutParams withGap() {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        return lp;
    }

    private View withGapView(View v) {
        v.setLayoutParams(withGap());
        return v;
    }
}
