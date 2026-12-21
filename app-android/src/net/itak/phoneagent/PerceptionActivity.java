package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.os.Bundle;
import android.provider.Settings;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;

/**
 * The Eyes and screen reading settings screen, reached from
 * the Settings row of the same name. Four cards: the status
 * card (whether the accessibility service is on), the
 * switches card (the perception family master switch and one
 * toggle per tool, from Core.nativePerceptionSettingsJson,
 * saved exactly in the ToolsActivity pattern), the screen
 * grant card (the media projection grant for seeing other
 * apps' screens), and the test card (read this screen now,
 * screenshot this app), whose results are exactly what the
 * perception tools would hand the model.
 *
 * Status truth source: PerceptionService.instance() is the
 * primary source. The service instance exists only while
 * Android has bound our accessibility service, so a non-null
 * instance means the eyes are on; the system accessibility
 * list is not consulted for the headline state.
 *
 * Every switch change saves the full settings JSON back
 * through Core.nativeSavePerceptionSettings at once. A save
 * the core refuses is written to the diagnostics and the
 * switch is reverted to the value the settings still hold.
 * When the settings cannot be loaded at all, the switches
 * card says so in one plain sentence instead of rendering
 * blank.
 */
public class PerceptionActivity extends Activity {

    public static final String LOAD_FAILED_LINE =
        "Perception settings could not be loaded.";

    public static final String TITLE = "Eyes and screen reading";

    public static final String STATUS_OFF_LINE =
        "AlphaAide cannot read the screen yet. Android keeps "
            + "this switch in the phone's accessibility settings.";
    public static final String STATUS_ON_LINE =
        "The eyes are on. AlphaAide can read the screen as a "
            + "short summary; blocked apps are always masked.";

    public static final String MASTER_TITLE = "Screen reading";
    public static final String MASTER_LINE =
        "The assistant's screen reading tools. Turn the whole "
            + "family off here.";

    public static final String GRANT_HELD_LINE =
        "AlphaAide can see other apps' screens right now, "
            + "while the screen grant is held.";
    public static final String GRANT_NONE_LINE =
        "AlphaAide cannot see other apps' screens. Seeing "
            + "another app needs a screen grant from Android.";
    public static final String GRANT_NOTE =
        "Screenshots always ask first, at every permission "
            + "level, and a blocked app is never captured.";

    private static final int DIVIDER_H = 1;

    // The working copy of the settings JSON. Every switch
    // reads from it and every save writes the whole of it.
    private JSONObject settings;
    // True while a switch is being set from code (a revert),
    // so the change listener does not save a second time.
    private boolean syncing;

    private LinearLayout statusHolder;
    private LinearLayout grantHolder;
    private TextView testSummaryView;
    private TextView testCaptureNote;
    private ImageView testImageView;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("perception settings opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this, TITLE, UiTheme.COLOR_TEXT));

        statusHolder = new LinearLayout(this);
        statusHolder.setOrientation(LinearLayout.VERTICAL);
        root.addView(withGapView(statusHolder));
        refreshStatusCard();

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

        grantHolder = new LinearLayout(this);
        grantHolder.setOrientation(LinearLayout.VERTICAL);
        root.addView(withGapView(grantHolder));
        refreshGrantCard();

        root.addView(withGapView(testCard()));
        setContentView(scroll);
    }

    @Override
    protected void onResume() {
        super.onResume();
        refreshStatusCard();
        refreshGrantCard();
    }

    /** The settings JSON from the core, or null when it
     *  cannot be read or does not parse. */
    private JSONObject loadSettings() {
        try {
            String json = Core.nativePerceptionSettingsJson();
            if (json == null || json.isEmpty()) {
                Core.nativeDiag("perception settings: load failed, empty reply");
                return null;
            }
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("perception settings: load failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /**
     * Saves the whole working settings JSON through the core.
     * Returns what the core answered; a refusal or a failure
     * is written to the diagnostics here, and the caller
     * reverts its control.
     */
    private boolean saveSettings(String what) {
        try {
            boolean ok = Core.nativeSavePerceptionSettings(settings.toString());
            if (!ok) {
                Core.nativeDiag("perception settings: save refused for " + what);
            }
            return ok;
        } catch (Throwable t) {
            Core.nativeDiag("perception settings: save failed for " + what
                + " (" + t.getClass().getSimpleName() + ")");
            return false;
        }
    }

    // ---- Status card -------------------------------------------

    private void refreshStatusCard() {
        if (statusHolder == null) return;
        statusHolder.removeAllViews();
        LinearLayout card = UiTheme.rowCard(this);
        // Primary truth source: the live service instance.
        boolean on = false;
        try {
            on = PerceptionService.instance() != null;
        } catch (Throwable t) {
            Core.nativeDiag("perception settings: service instance "
                + "check failed (" + t.getClass().getSimpleName() + ")");
        }
        TextView line = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        line.setText(on ? STATUS_ON_LINE : STATUS_OFF_LINE);
        line.setLineSpacing(0, 1.3f);
        card.addView(line);
        if (!on) {
            Button open = UiTheme.secondaryButton(this,
                "Open accessibility settings");
            open.setOnClickListener(v -> {
                Core.nativeDiag("perception settings: opening "
                    + "accessibility settings");
                try {
                    startActivity(new Intent(
                        Settings.ACTION_ACCESSIBILITY_SETTINGS));
                } catch (Throwable t) {
                    Core.nativeDiag("perception settings: accessibility "
                        + "settings could not open ("
                        + t.getClass().getSimpleName() + ")");
                    Toast.makeText(this,
                        "Accessibility settings could not be opened.",
                        Toast.LENGTH_LONG).show();
                }
            });
            open.setLayoutParams(withGap());
            card.addView(open);
        }
        statusHolder.addView(card);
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
                Core.nativeDiag("perception settings: master set to " + on);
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

        card.addView(divider());
        if (settings.has("summary_token_cap")) {
            card.addView(lineView("Screen summaries are capped at "
                + settings.optLong("summary_token_cap", 0) + " tokens."));
        }
        if (settings.has("max_nodes")) {
            card.addView(lineView("At most "
                + settings.optLong("max_nodes", 0)
                + " screen items are read in one summary."));
        }
        if (settings.has("max_depth")) {
            card.addView(lineView("Screen reading goes at most "
                + settings.optLong("max_depth", 0) + " levels deep."));
        }
        if (settings.has("capture_keep")) {
            card.addView(lineView("The last "
                + settings.optLong("capture_keep", 0)
                + " screenshots are kept on this phone."));
        }
        return card;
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
                Core.nativeDiag("perception settings: " + name
                    + " set to " + on);
            }
        });
        return row;
    }

    // ---- Screen grant card ---------------------------------------

    private void refreshGrantCard() {
        if (grantHolder == null) return;
        grantHolder.removeAllViews();
        LinearLayout card = UiTheme.rowCard(this);
        boolean held = false;
        try {
            held = ProjectionHolder.hasGrant();
        } catch (Throwable t) {
            Core.nativeDiag("perception settings: grant check failed ("
                + t.getClass().getSimpleName() + ")");
        }
        TextView line = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        line.setText(held ? GRANT_HELD_LINE : GRANT_NONE_LINE);
        line.setLineSpacing(0, 1.3f);
        card.addView(line);

        Button grant = UiTheme.secondaryButton(this,
            "Let AlphaAide see other apps' screens");
        grant.setOnClickListener(v -> {
            Core.nativeDiag("perception settings: screen grant requested");
            try {
                startActivity(new Intent(this, CaptureConsentActivity.class));
            } catch (Throwable t) {
                Core.nativeDiag("perception settings: consent screen "
                    + "could not open (" + t.getClass().getSimpleName() + ")");
                Toast.makeText(this,
                    "The screen grant screen could not be opened.",
                    Toast.LENGTH_LONG).show();
            }
        });
        grant.setLayoutParams(withGap());
        card.addView(grant);

        if (held) {
            Button stop = UiTheme.secondaryButton(this,
                "Stop seeing other screens");
            stop.setOnClickListener(v -> {
                Core.nativeDiag("perception settings: screen grant stopped");
                try {
                    stopService(new Intent(this,
                        ProjectionCaptureService.class));
                } catch (Throwable ignored) {}
                try {
                    ProjectionHolder.clear();
                } catch (Throwable ignored) {}
                refreshGrantCard();
            });
            stop.setLayoutParams(withGap());
            card.addView(stop);
        }

        TextView note = lineView(GRANT_NOTE);
        LinearLayout.LayoutParams nlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        nlp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        note.setLayoutParams(nlp);
        card.addView(note);
        grantHolder.addView(card);
    }

    // ---- Test card -------------------------------------------------

    private LinearLayout testCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText("Test the eyes");
        card.addView(title);
        TextView intro = lineView(
            "These tests use the same path the tools use, so "
                + "what shows here is what the model would receive.");
        card.addView(intro);

        Button read = UiTheme.secondaryButton(this, "Read this screen now");
        read.setLayoutParams(withGap());
        read.setOnClickListener(v -> runSnapshotTest());
        card.addView(read);

        testSummaryView = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        testSummaryView.setLineSpacing(0, 1.3f);
        testSummaryView.setLayoutParams(withGap());
        card.addView(testSummaryView);

        Button shot = UiTheme.secondaryButton(this, "Screenshot this app");
        shot.setLayoutParams(withGap());
        shot.setOnClickListener(v -> runCaptureTest());
        card.addView(shot);

        testCaptureNote = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        testCaptureNote.setLineSpacing(0, 1.3f);
        testCaptureNote.setLayoutParams(withGap());
        card.addView(testCaptureNote);

        testImageView = new ImageView(this);
        testImageView.setAdjustViewBounds(true);
        testImageView.setLayoutParams(withGap());
        card.addView(testImageView);
        return card;
    }

    /** The snapshot test, on a worker thread: run the
     *  screen_snapshot tool through ToolHost, pull
     *  snapshot_json out of its reply, and summarize that
     *  JSON through the core. The returned summary is shown
     *  in the card. */
    private void runSnapshotTest() {
        if (testSummaryView != null) {
            testSummaryView.setText("Reading this screen...");
        }
        new Thread(() -> {
            String out;
            try {
                String reply = new ToolHost(PerceptionActivity.this)
                    .executeTool("screen_snapshot", "{}");
                JSONObject r = new JSONObject(reply == null ? "" : reply);
                String snapshotJson = r.optString("snapshot_json", "");
                if (snapshotJson.isEmpty()) {
                    out = reply == null || reply.isEmpty()
                        ? "The screen could not be read." : reply;
                } else {
                    String summary = Core.nativePerceptionSummarize(snapshotJson);
                    out = summary == null || summary.isEmpty()
                        ? "The screen summary came back empty." : summary;
                }
            } catch (Throwable t) {
                Core.nativeDiag("perception test: snapshot failed ("
                    + t.getClass().getSimpleName() + ")");
                out = "The screen could not be read.";
            }
            final String shown = out;
            runOnUiThread(() -> {
                if (testSummaryView != null) testSummaryView.setText(shown);
            });
        }, "perception-test-snapshot").start();
    }

    /** The capture test, on a worker thread: run the
     *  screen_capture tool for this app through ToolHost and
     *  show the captured file from filesDir/captures, or the
     *  reply's text when the capture did not produce one. */
    private void runCaptureTest() {
        if (testCaptureNote != null) {
            testCaptureNote.setText("Taking a screenshot of this app...");
        }
        new Thread(() -> {
            String note;
            Bitmap bitmap = null;
            try {
                String reply = new ToolHost(PerceptionActivity.this)
                    .executeTool("screen_capture", "{\"scope\":\"self\"}");
                JSONObject r = new JSONObject(reply == null ? "" : reply);
                String file = r.optString("file", "");
                if (!file.isEmpty()) {
                    File path = new File(new File(getFilesDir(), "captures"), file);
                    Bitmap decoded = BitmapFactory.decodeFile(path.getAbsolutePath());
                    if (decoded != null) {
                        bitmap = decoded;
                        note = "Screenshot taken: " + file;
                    } else {
                        note = reply;
                    }
                } else {
                    note = reply == null || reply.isEmpty()
                        ? "The screenshot could not be taken." : reply;
                }
            } catch (Throwable t) {
                Core.nativeDiag("perception test: capture failed ("
                    + t.getClass().getSimpleName() + ")");
                note = "The screenshot could not be taken.";
            }
            final String shown = note;
            final Bitmap shownBitmap = bitmap;
            runOnUiThread(() -> {
                if (testCaptureNote != null) testCaptureNote.setText(shown);
                if (testImageView != null && shownBitmap != null) {
                    testImageView.setImageBitmap(shownBitmap);
                }
            });
        }, "perception-test-capture").start();
    }

    // ---- Shared row helpers (the ToolsActivity pattern) -------------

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
