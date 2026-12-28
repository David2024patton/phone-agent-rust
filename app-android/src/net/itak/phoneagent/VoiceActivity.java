package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import org.json.JSONObject;

import java.util.List;

/**
 * The Voice & speech screen (Phase 13 part one), reached
 * from the Settings row of the same name. It carries the
 * voice master switch, the dictation card (which road, the
 * dictation robustness switch, which door, the door sign-in,
 * and a door check), the output rules card (Phase 17: the
 * master switch and the no em dash rule switch, the
 * standing-behavior toggles' home), the plain
 * statement about where words and audio go, and the speech
 * card (speak replies, the offline voice, its speed, and a
 * sample). Nothing here keeps a local copy of the settings:
 * every refresh re-reads Core.nativeVoiceConfigJson through
 * VoiceConfig, and every change goes through a native setter
 * and then refreshes. A failed save reverts the control and
 * says so in a popup.
 *
 * The public door sign-in is stored in KeyVault under
 * VoiceController.DOOR_AUTH_RECORD as a "user:pass" string.
 * It is never logged and never shown; the screen only ever
 * says whether one is saved.
 */
public class VoiceActivity extends Activity {

    public static final String TITLE = "Voice & speech";

    public static final String SAVE_FAILED_LINE =
        "That change could not be saved. Nothing was changed.";

    public static final String PRIVACY_LINE =
        "When the brain answering you is a cloud or free model,"
        + " your words leave this phone as text, like any typed"
        + " chat. The audio itself goes only to your own"
        + " transcription door.";

    public static final String ON_DEVICE_LINE =
        "The on-device Whisper road arrives in Phase 13 part"
        + " two. Until then dictation will not work on this"
        + " road: the phone refuses it rather than guessing.";

    public static final String SAMPLE_LINE =
        "This is Alpha83 speaking. Your replies can be read"
        + " aloud, right on this phone.";

    /** The speech speeds the speed row cycles through. */
    private static final double[] RATES =
        {0.5, 0.75, 1.0, 1.25, 1.5};

    /** The deep settings search entries for this page
     *  (KG40, 0.36.96), declared beside the cards they
     *  point at: each anchor is the exact label the row
     *  renders below (the switchRow calls in dictationCard,
     *  outputRulesCard, and speechCard), and each within
     *  names the section header those cards render, so a
     *  renamed label renames its entry with it. Read by
     *  SettingsSearchIndex. */
    public static final SettingsDestination[] SEARCH_ENTRIES = {
        SettingsDestination.controlEntry(
            "Dictation robustness",
            "Treat dictated words as intent, resolved from context",
            SettingsDestination.PAGE_VOICE, TITLE,
            "Dictation robustness",
            java.util.Collections.singletonList("Dictation")),
        SettingsDestination.controlEntry(
            "Use the public door",
            "Send dictation through the public transcription door",
            SettingsDestination.PAGE_VOICE, TITLE,
            "Use the public door",
            java.util.Collections.singletonList("Dictation")),
        SettingsDestination.controlEntry(
            "No em dashes in replies",
            "Keep em dashes out of spoken and written replies",
            SettingsDestination.PAGE_VOICE, TITLE,
            "No em dashes in replies",
            java.util.Collections.singletonList("Output rules")),
        SettingsDestination.controlEntry(
            "Speak replies",
            "Read finished replies aloud",
            SettingsDestination.PAGE_VOICE, TITLE,
            "Speak replies",
            java.util.Collections.singletonList("Speech")),
    };

    private LinearLayout host;
    private boolean syncing;
    private TextView ttsLine;
    private ScrollView scrollView;
    private boolean landingPending;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("voice screen opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this, TITLE, UiTheme.COLOR_TEXT));
        host = new LinearLayout(this);
        host.setOrientation(LinearLayout.VERTICAL);
        root.addView(host);
        scrollView = scroll;
        setContentView(scroll);
        refresh();
        // Settings search landing (KG40): scroll to and
        // highlight the anchor this page was opened with,
        // if any. The onResume refresh below replaces the
        // rows, so the landing is armed here and applied
        // after that refresh, once.
        landingPending =
            SettingsDestination.anchorOf(getIntent()) != null;
        if (landingPending) {
            SettingsAnchorLand.apply(this, scrollView, getIntent());
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        refresh();
        if (landingPending && scrollView != null) {
            landingPending = false;
            SettingsAnchorLand.apply(this, scrollView, getIntent());
        }
    }

    // ---- Screen building ---------------------------------------

    private void refresh() {
        if (host == null) return;
        VoiceConfig.refresh();
        VoiceConfig cfg = VoiceConfig.get();
        host.removeAllViews();
        host.addView(withGap(masterCard(cfg)));
        host.addView(withGap(dictationCard(cfg)));
        host.addView(withGap(outputRulesCard()));
        host.addView(withGap(briefCard()));
        host.addView(withGap(noteCard(PRIVACY_LINE)));
        host.addView(withGap(speechCard(cfg)));
        host.addView(withGap(noteCard(
            "On-device transcription will be judged against a"
            + " word-error ceiling of " + cfg.werCeilingPercent
            + " percent on a fixed phrase set, recorded in"
            + " STATUS.md.")));
    }

    private View masterCard(VoiceConfig cfg) {
        LinearLayout card = card();
        card.addView(switchRow("Voice", cfg.enabled, checked -> {
            boolean saved;
            try {
                saved = Core.nativeSetVoiceEnabled(checked);
            } catch (Throwable t) {
                Core.nativeDiag("voice: master switch save failed: "
                    + t.getClass().getSimpleName());
                saved = false;
            }
            return saved;
        }));
        TextView body = mutedLine("Off means no dictation and no"
            + " spoken replies anywhere in the app. Your voice"
            + " settings stay as they are.");
        card.addView(body, gapLp());
        return card;
    }

    private View dictationCard(VoiceConfig cfg) {
        LinearLayout card = card();
        card.addView(sectionHeader("Dictation"));
        TextView roadLine = bodyLine(cfg.isServerRoad()
            ? "Your words are recorded on this phone and sent as"
                + " sound to your own transcription door, which"
                + " sends back text."
            : "Your words are meant to be turned into text on"
                + " this phone itself.");
        card.addView(roadLine, gapLp());
        card.addView(roadRow(cfg), gapLp());
        card.addView(switchRow("Dictation robustness",
            cfg.dictationRobustnessEnabled, checked -> {
                boolean saved;
                try {
                    saved = Core.nativeSetDictationRobustnessEnabled(
                        checked);
                } catch (Throwable t) {
                    Core.nativeDiag("voice: dictation robustness"
                        + " save failed: "
                        + t.getClass().getSimpleName());
                    saved = false;
                }
                return saved;
            }), gapLp());
        TextView robustnessLine = mutedLine("Treat my words as a"
            + " voice transcript: allow for jumbled words and"
            + " stay on the task.");
        card.addView(robustnessLine, gapLp());
        if (cfg.isOnDeviceRoad()) {
            card.addView(bodyLine(ON_DEVICE_LINE), gapLp());
            return card;
        }
        card.addView(switchRow("Use the public door", cfg.usePublic,
            checked -> {
                boolean saved;
                try {
                    saved = Core.nativeSetTranscriptionUsePublic(checked);
                } catch (Throwable t) {
                    Core.nativeDiag("voice: door switch save failed: "
                        + t.getClass().getSimpleName());
                    saved = false;
                }
                return saved;
            }), gapLp());
        TextView door = mutedLine("Active door: "
            + (cfg.activeUrl.isEmpty() ? "none set" : cfg.activeUrl));
        card.addView(door, gapLp());
        if (cfg.usePublic) {
            boolean savedAuth = doorAuthSaved();
            TextView signIn = pillButton(savedAuth
                ? "Public door sign-in (saved)"
                : "Public door sign-in (not saved)");
            signIn.setOnClickListener(v -> showDoorSignIn());
            card.addView(signIn, gapLp());
        }
        TextView check = pillButton("Check the door");
        check.setOnClickListener(v -> checkDoor());
        card.addView(check, gapLp());
        return card;
    }

    /**
     * The output rules card (Phase 17): the master switch
     * and the no em dash rule switch. This screen is the
     * home of the standing-behavior toggles (the dictation
     * robustness switch above), and the general Settings
     * screen carries no switches of its own, only rows to
     * screens like this one, so the output rules line lives
     * here. The switches read their state from the core on
     * every refresh, like every other row on this screen,
     * and save through the native setters; a failed save
     * reverts the switch and shows the failure note, the
     * switchRow shape.
     */
    private View outputRulesCard() {
        LinearLayout card = card();
        card.addView(sectionHeader("Output rules"));
        card.addView(switchRow("Output rules",
            outputRulesEnabled(), checked -> {
                boolean saved;
                try {
                    saved = Core.nativeSetOutputRulesEnabled(
                        checked);
                } catch (Throwable t) {
                    Core.nativeDiag("output rules: master switch"
                        + " save failed: "
                        + t.getClass().getSimpleName());
                    saved = false;
                }
                return saved;
            }), gapLp());
        TextView body = mutedLine("On means the app itself"
            + " keeps the standing output rules in every"
            + " reply, on every model. Off means replies show"
            + " exactly as the model wrote them.");
        card.addView(body, gapLp());
        card.addView(switchRow("No em dashes in replies",
            outputRuleNoEmDash(), checked -> {
                boolean saved;
                try {
                    saved = Core.nativeSetOutputRuleNoEmDash(
                        checked);
                } catch (Throwable t) {
                    Core.nativeDiag("output rules: no em dash"
                        + " switch save failed: "
                        + t.getClass().getSimpleName());
                    saved = false;
                }
                return saved;
            }), gapLp());
        return card;
    }

    /**
     * The morning brief card (Phase 21 step 2): the brief
     * switch and the brief time, the two named settings
     * the Assistant home's brief card reads. This screen
     * is the home of the standing-behavior toggles, so the
     * brief's settings live here with them. The switch and
     * the time read their state from the core on every
     * refresh and save through the native setters; a
     * failed save shows the failure note and the row keeps
     * the stored value.
     */
    private View briefCard() {
        LinearLayout card = card();
        card.addView(sectionHeader("Morning brief"));
        card.addView(switchRow("Morning brief",
            assistantBriefEnabled(), checked -> {
                boolean saved;
                try {
                    saved = Core.nativeSetAssistantBriefEnabled(
                        checked);
                } catch (Throwable t) {
                    Core.nativeDiag("brief: switch save failed: "
                        + t.getClass().getSimpleName());
                    saved = false;
                }
                return saved;
            }), gapLp());
        TextView body = mutedLine("On means the Assistant home"
            + " opens the day with a brief assembled on this"
            + " phone from your runs, your waiting approvals,"
            + " and your playbooks, spoken in your active"
            + " Pro's name.");
        card.addView(body, gapLp());
        TextView timeRow = mutedLine("Brief time: "
            + assistantBriefTime() + ". Tap to change.");
        timeRow.setOnClickListener(v -> editBriefTime());
        card.addView(timeRow, gapLp());
        return card;
    }

    /** Ask for a new brief time in "HH:MM" form and save
     *  it through the core, which refuses a value that
     *  does not parse and keeps the stored time. */
    private void editBriefTime() {
        final EditText input = new EditText(this);
        input.setSingleLine(true);
        input.setText(assistantBriefTime());
        input.setHint("07:30");
        new AlertDialog.Builder(this)
            .setTitle("Brief time")
            .setMessage("The local time the morning brief"
                + " becomes due, as HH:MM in 24 hour time.")
            .setView(input)
            .setPositiveButton("Save", (d, w) -> {
                String value = input.getText() == null
                    ? "" : input.getText().toString().trim();
                boolean saved;
                try {
                    saved = Core.nativeSetAssistantBriefTime(value);
                } catch (Throwable t) {
                    Core.nativeDiag("brief: time save failed: "
                        + t.getClass().getSimpleName());
                    saved = false;
                }
                if (!saved) {
                    new AlertDialog.Builder(this)
                        .setMessage("That time was not saved."
                            + " Use HH:MM in 24 hour time, like"
                            + " 07:30.")
                        .setPositiveButton("OK", null)
                        .show();
                }
                refresh();
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    /** The brief switch state from the core; the settings
     *  default (on) when the read fails. */
    private boolean assistantBriefEnabled() {
        try {
            return Core.nativeAssistantBriefEnabled();
        } catch (Throwable t) {
            Core.nativeDiag("brief: switch read failed: "
                + t.getClass().getSimpleName());
            return true;
        }
    }

    /** The brief time from the core; the settings default
     *  when the read fails. */
    private String assistantBriefTime() {
        try {
            String time = Core.nativeAssistantBriefTime();
            return time == null || time.isEmpty() ? "07:30" : time;
        } catch (Throwable t) {
            Core.nativeDiag("brief: time read failed: "
                + t.getClass().getSimpleName());
            return "07:30";
        }
    }

    /** The output rules master switch state from the core;
     *  the settings default (on) when the read fails. */
    private boolean outputRulesEnabled() {
        try {
            return Core.nativeOutputRulesEnabled();
        } catch (Throwable t) {
            Core.nativeDiag("output rules: master switch read"
                + " failed: " + t.getClass().getSimpleName());
            return true;
        }
    }

    /** The no em dash rule switch state from the core;
     *  the settings default (on) when the read fails. */
    private boolean outputRuleNoEmDash() {
        try {
            return Core.nativeOutputRuleNoEmDash();
        } catch (Throwable t) {
            Core.nativeDiag("output rules: no em dash read"
                + " failed: " + t.getClass().getSimpleName());
            return true;
        }
    }

    /**
     * The road row: the server door is the only road offered.
     * The on-device road is not built yet (Phase 13 part two),
     * so it is not shown as a choice, and a muted note under
     * the row says so. A stored settings file can still carry
     * the on-device road; the dictation card then shows
     * ON_DEVICE_LINE, the core gate keeps refusing that road,
     * and this row's server pill is the way back to the
     * working road.
     */
    private View roadRow(VoiceConfig cfg) {
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        TextView server = pillButton("Server door"
            + (cfg.isServerRoad() ? " (chosen)" : ""));
        server.setOnClickListener(v -> setRoad(
            VoiceConfig.ROAD_SERVER));
        row.addView(server);
        col.addView(row);
        TextView note = mutedLine("On-device transcription is "
            + "not built yet, so it is not offered as a choice. "
            + "Dictation uses the server door.");
        col.addView(note, gapLp());
        return col;
    }

    private void setRoad(String road) {
        boolean saved;
        try {
            saved = Core.nativeSetTranscriptionRoad(road);
        } catch (Throwable t) {
            Core.nativeDiag("voice: road save failed: "
                + t.getClass().getSimpleName());
            saved = false;
        }
        if (saved) {
            refresh();
        } else {
            showNote(SAVE_FAILED_LINE);
        }
    }

    private View speechCard(VoiceConfig cfg) {
        LinearLayout card = card();
        card.addView(sectionHeader("Speech"));
        card.addView(switchRow("Speak replies", cfg.speechOutEnabled,
            checked -> {
                boolean saved;
                try {
                    saved = Core.nativeSetSpeechOutEnabled(checked);
                } catch (Throwable t) {
                    Core.nativeDiag("voice: speech switch save"
                        + " failed: "
                        + t.getClass().getSimpleName());
                    saved = false;
                }
                return saved;
            }), gapLp());
        ttsLine = mutedLine("Speech voice: checking...");
        card.addView(ttsLine, gapLp());
        TtsSpeaker.get(this).ensureReady(speaker -> {
            if (ttsLine == null) return;
            if (speaker.isReady()) {
                ttsLine.setText("Speech voice: ready, "
                    + speaker.voiceName()
                    + " (works without the internet)");
            } else {
                ttsLine.setText("Speech voice: "
                    + speaker.unavailableReason());
            }
        });
        TextView picker = pillButton("Speech voice: "
            + (cfg.ttsVoice.isEmpty() ? "the phone's own"
                : cfg.ttsVoice));
        picker.setOnClickListener(v -> showVoicePicker());
        card.addView(picker, gapLp());
        TextView speed = pillButton("Speech speed: "
            + rateLabel(cfg.ttsRate));
        speed.setOnClickListener(v -> cycleRate(cfg.ttsRate));
        card.addView(speed, gapLp());
        TextView sample = pillButton("Hear a sample");
        sample.setOnClickListener(v -> {
            TtsSpeaker speaker = TtsSpeaker.get(this);
            speaker.ensureReady(s -> {
                if (!s.speak(SAMPLE_LINE)) {
                    showNote(s.unavailableReason().isEmpty()
                        ? "Speech is not ready yet."
                        : s.unavailableReason());
                }
            });
        });
        card.addView(sample, gapLp());
        return card;
    }

    private void cycleRate(double current) {
        int next = 0;
        for (int i = 0; i < RATES.length; i++) {
            if (Math.abs(RATES[i] - current) < 0.01) {
                next = (i + 1) % RATES.length;
                break;
            }
        }
        boolean saved;
        try {
            saved = Core.nativeSetVoiceTtsRate(RATES[next]);
        } catch (Throwable t) {
            Core.nativeDiag("voice: rate save failed: "
                + t.getClass().getSimpleName());
            saved = false;
        }
        if (saved) {
            refresh();
        } else {
            showNote(SAVE_FAILED_LINE);
        }
    }

    private void showVoicePicker() {
        TtsSpeaker speaker = TtsSpeaker.get(this);
        speaker.ensureReady(s -> {
            if (!s.isReady()) {
                showNote(s.unavailableReason().isEmpty()
                    ? "Speech is not ready yet."
                    : s.unavailableReason());
                return;
            }
            List<String> names = s.availableVoiceNames();
            if (names.isEmpty()) {
                showNote("No offline speech voices were found"
                    + " on this phone.");
                return;
            }
            String[] items = names.toArray(new String[0]);
            new AlertDialog.Builder(this)
                .setTitle("Speech voice")
                .setItems(items, (dialog, which) -> {
                    boolean saved;
                    try {
                        saved = Core.nativeSetVoiceTtsVoice(
                            items[which]);
                    } catch (Throwable t) {
                        Core.nativeDiag("voice: voice save"
                            + " failed: "
                            + t.getClass().getSimpleName());
                        saved = false;
                    }
                    if (saved) {
                        refresh();
                    } else {
                        showNote(SAVE_FAILED_LINE);
                    }
                })
                .show();
        });
    }

    // ---- Door check and sign-in --------------------------------

    private void checkDoor() {
        showNote("Checking the door...");
        new Thread(() -> {
            JSONObject reply = null;
            try {
                String json = Core.nativeVoiceDoorHealthJson(doorAuth());
                if (json != null && !json.isEmpty()) {
                    reply = new JSONObject(json);
                }
            } catch (Throwable t) {
                Core.nativeDiag("voice: door check failed: "
                    + t.getClass().getSimpleName());
            }
            final JSONObject result = reply;
            runOnUiThread(() -> {
                if (result != null && result.optBoolean("ok", false)) {
                    String detail = result.optString("detail", "");
                    showNote("The door at "
                        + result.optString("door", "")
                        + " answered and is ready."
                        + (detail.isEmpty() ? "" : " It says: "
                            + detail));
                } else {
                    String error = result == null ? ""
                        : result.optString("error", "");
                    showNote(error.isEmpty()
                        ? "The door did not answer."
                        : "The door did not answer: " + error);
                }
            });
        }, "alphaaide-voice-door-check").start();
    }

    private void showDoorSignIn() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(this, UiTheme.PAD_CARD);
        box.setPadding(pad, pad, pad, pad);
        final EditText user = new EditText(this);
        user.setHint("User name");
        user.setTextColor(UiTheme.COLOR_TEXT);
        user.setHintTextColor(UiTheme.COLOR_MUTED);
        box.addView(user);
        final EditText pass = new EditText(this);
        pass.setHint("Password");
        pass.setTextColor(UiTheme.COLOR_TEXT);
        pass.setHintTextColor(UiTheme.COLOR_MUTED);
        pass.setInputType(android.text.InputType.TYPE_CLASS_TEXT
            | android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD);
        box.addView(pass);
        new AlertDialog.Builder(this)
            .setTitle("Public door sign-in")
            .setView(box)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Save", (dialog, which) -> {
                String u = user.getText().toString().trim();
                String p = pass.getText().toString();
                if (u.isEmpty() || p.isEmpty()) {
                    showNote("Both a user name and a password"
                        + " are needed. Nothing was saved.");
                    return;
                }
                KeyVault.put(this, VoiceController.DOOR_AUTH_RECORD,
                    u + ":" + p);
                Core.nativeDiag("voice: public door sign-in saved");
                showNote("The public door sign-in was saved on"
                    + " this phone.");
                refresh();
            })
            .show();
    }

    private boolean doorAuthSaved() {
        try {
            String saved = KeyVault.get(this,
                VoiceController.DOOR_AUTH_RECORD);
            return saved != null && !saved.isEmpty();
        } catch (Throwable t) {
            return false;
        }
    }

    private String doorAuth() {
        try {
            if (!VoiceConfig.get().usePublic) return "";
            String saved = KeyVault.get(this,
                VoiceController.DOOR_AUTH_RECORD);
            return saved == null ? "" : saved;
        } catch (Throwable t) {
            return "";
        }
    }

    // ---- Small building blocks ----------------------------------

    private interface SwitchSaver {
        boolean save(boolean checked);
    }

    /** A switch row in the SkillsActivity shape: a failed
     *  save reverts the switch and shows the failure note. */
    private View switchRow(String title, boolean checked,
                           final SwitchSaver saver) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        name.setText(title);
        name.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(name);
        final Switch sw = new Switch(this);
        sw.setChecked(checked);
        sw.setOnCheckedChangeListener((button, now) -> {
            if (syncing) return;
            if (saver.save(now)) {
                refresh();
            } else {
                revert(sw, !now);
                showNote(SAVE_FAILED_LINE);
            }
        });
        row.addView(sw);
        return row;
    }

    private void revert(Switch sw, boolean value) {
        syncing = true;
        sw.setChecked(value);
        syncing = false;
    }

    private static String rateLabel(double rate) {
        if (Math.abs(rate - Math.round(rate)) < 0.01) {
            return String.valueOf(Math.round(rate)) + ".0x";
        }
        return rate + "x";
    }

    private void showNote(String line) {
        new AlertDialog.Builder(this)
            .setMessage(line)
            .setPositiveButton("OK", null)
            .show();
    }

    private View noteCard(String line) {
        LinearLayout card = card();
        card.addView(bodyLine(line));
        return card;
    }

    private LinearLayout card() {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(UiTheme.rounded(this, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_CARD));
        int p = UiTheme.dp(this, UiTheme.PAD_CARD);
        card.setPadding(p, p, p, p);
        return card;
    }

    private TextView sectionHeader(String title) {
        TextView header = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        header.setText(title);
        return header;
    }

    private TextView bodyLine(String line) {
        TextView v = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        v.setText(line);
        v.setLineSpacing(0, 1.3f);
        return v;
    }

    private TextView mutedLine(String line) {
        TextView v = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        v.setText(line);
        v.setLineSpacing(0, 1.3f);
        return v;
    }

    private TextView pillButton(String label) {
        TextView btn = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ACCENT, true);
        btn.setText(label);
        btn.setContentDescription(label);
        int h = UiTheme.dp(this, UiTheme.GAP);
        btn.setPadding(h, h, h, h);
        return btn;
    }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        v.setLayoutParams(lp);
        return v;
    }

    private LinearLayout.LayoutParams gapLp() {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        return lp;
    }
}
