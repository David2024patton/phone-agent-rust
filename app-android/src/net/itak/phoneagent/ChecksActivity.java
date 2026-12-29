package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The Run checks screen (Phase 16, deterministic layer,
 * 0.36.125). Two sections, either or both present:
 *
 * The findings section shows only when the screen was
 * opened with a run's "checks" object as the "checks_json"
 * intent extra (the chat UI passes it when the verification
 * line of an expanded run summary is tapped). It renders
 * the report's verification line as a header, then one
 * block per finding: severity word and rule title, the
 * file path and line, the message, and the evidence quote
 * in muted text. Refusals (checks that could not run at
 * all) are never an inline line: a single row opens a
 * plain popup listing each refused rule and its reason.
 * With no extra, there is no findings section at all; the
 * screen never invents a placeholder run.
 *
 * The settings section always shows: the master switch,
 * the auto-run switch, the fail severity row (tap cycles
 * low, medium, high, critical), and one switch per check
 * pack. Nothing here keeps a local copy of the settings:
 * every refresh re-reads the Core natives, and every
 * change goes through a native setter. A setter that
 * returns false reverts the control and says so in a
 * plain popup, the switchRow shape from VoiceActivity.
 */
public class ChecksActivity extends Activity {

    public static final String TITLE = "Run checks";

    public static final String EXTRA_CHECKS_JSON = "checks_json";

    public static final String SAVE_FAILED_LINE =
        "That change could not be saved. Nothing was changed.";

    /** The fail severity ladder, lowest first; the row
     *  cycles through these in order. */
    private static final String[] SEVERITIES =
        {"low", "medium", "high", "critical"};

    private LinearLayout host;
    private boolean syncing;
    private String checksJson;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("checks screen opened");
        checksJson = getIntent() == null ? null
            : getIntent().getStringExtra(EXTRA_CHECKS_JSON);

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
        setContentView(scroll);
        refresh();
    }

    @Override
    protected void onResume() {
        super.onResume();
        refresh();
    }

    // ---- Screen building ---------------------------------------

    private void refresh() {
        if (host == null) return;
        host.removeAllViews();
        JSONObject checks = parseChecks();
        if (checks != null) {
            host.addView(withGap(findingsCard(checks)));
        }
        host.addView(withGap(settingsCard()));
    }

    /** The run's checks object from the intent extra, or
     *  null when there is no extra or it does not parse.
     *  Older records may miss any field; the readers below
     *  all go through opt* so a missing field renders as
     *  empty rather than failing. */
    private JSONObject parseChecks() {
        if (checksJson == null || checksJson.trim().isEmpty()) {
            return null;
        }
        try {
            return new JSONObject(checksJson);
        } catch (Throwable t) {
            Core.nativeDiag("checks: findings read failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    private View findingsCard(JSONObject checks) {
        LinearLayout card = card();
        card.addView(sectionHeader("Findings"));
        String line = checks.optString("verification_line", "");
        if (!line.trim().isEmpty()) {
            TextView header = bodyLine(line.trim());
            card.addView(header, gapLp());
        }
        JSONArray findings = checks.optJSONArray("findings");
        if (findings == null || findings.length() == 0) {
            card.addView(mutedLine("No findings"), gapLp());
        } else {
            for (int i = 0; i < findings.length(); i++) {
                JSONObject f = findings.optJSONObject(i);
                if (f == null) continue;
                card.addView(findingBlock(f), gapLp());
            }
        }
        JSONArray refusals = checks.optJSONArray("refusals");
        if (refusals != null && refusals.length() > 0) {
            TextView row = pillButton("Some checks could not run");
            final JSONArray shown = refusals;
            row.setOnClickListener(v -> showRefusals(shown));
            card.addView(row, gapLp());
        }
        return card;
    }

    /** One finding: severity word and rule title first,
     *  then the file path and line, then the message, then
     *  the evidence quote in muted text. Empty parts are
     *  skipped rather than rendered as blank lines. */
    private View findingBlock(JSONObject f) {
        LinearLayout block = new LinearLayout(this);
        block.setOrientation(LinearLayout.VERTICAL);
        String severity = f.optString("severity", "");
        String title = f.optString("title", "");
        if (title.isEmpty()) title = f.optString("rule_id", "");
        String head = severity.isEmpty() ? title
            : capitalized(severity) + ": " + title;
        TextView headView = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        headView.setText(head);
        block.addView(headView);
        String path = f.optString("path", "");
        int lineNo = f.optInt("line", 0);
        if (!path.isEmpty()) {
            String where = lineNo > 0 ? path + ":" + lineNo : path;
            block.addView(mutedLine(where), gapLp());
        }
        String message = f.optString("message", "");
        if (!message.isEmpty()) {
            block.addView(bodyLine(message), gapLp());
        }
        String quote = f.optString("quote", "");
        if (!quote.isEmpty()) {
            block.addView(mutedLine(quote), gapLp());
        }
        return block;
    }

    /** The refusals popup: a plain box listing each
     *  refused rule's id and reason, per the UI law that
     *  refusals show in a popup, never a small inline
     *  error line. */
    private void showRefusals(JSONArray refusals) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < refusals.length(); i++) {
            JSONObject r = refusals.optJSONObject(i);
            if (r == null) continue;
            if (sb.length() > 0) sb.append("\n\n");
            sb.append(r.optString("rule_id", "unknown rule"));
            String reason = r.optString("reason", "");
            if (!reason.isEmpty()) sb.append(": ").append(reason);
        }
        new AlertDialog.Builder(this)
            .setTitle("Some checks could not run")
            .setMessage(sb.length() == 0
                ? "No reason was recorded." : sb.toString())
            .setPositiveButton("OK", null)
            .show();
    }

    private View settingsCard() {
        LinearLayout card = card();
        card.addView(sectionHeader("Check settings"));
        card.addView(switchRow("Run checks", checksEnabled(),
            checked -> {
                boolean saved;
                try {
                    saved = Core.nativeSetChecksEnabled(checked);
                } catch (Throwable t) {
                    Core.nativeDiag("checks: master switch save"
                        + " failed: "
                        + t.getClass().getSimpleName());
                    saved = false;
                }
                return saved;
            }), gapLp());
        TextView masterBody = mutedLine("On means finished"
            + " Code runs are checked on this phone by the"
            + " built-in rules. Off means runs end with"
            + " \"Checks not run\", as before.");
        card.addView(masterBody, gapLp());
        card.addView(switchRow("Check automatically after"
            + " Code runs", checksAutoRun(), checked -> {
                boolean saved;
                try {
                    saved = Core.nativeSetChecksAutoRun(checked);
                } catch (Throwable t) {
                    Core.nativeDiag("checks: auto-run switch"
                        + " save failed: "
                        + t.getClass().getSimpleName());
                    saved = false;
                }
                return saved;
            }), gapLp());
        card.addView(severityRow(), gapLp());
        JSONArray packs = checkPacks();
        for (int i = 0; i < packs.length(); i++) {
            JSONObject p = packs.optJSONObject(i);
            if (p == null) continue;
            card.addView(packBlock(p), gapLp());
        }
        return card;
    }

    /** The fail severity row: label on the left, current
     *  value on the right; a tap cycles to the next rung
     *  of the ladder and saves it. A failed save keeps
     *  the stored value and says so in a popup. */
    private View severityRow() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        name.setText("Fail severity");
        name.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(name);
        final TextView value = UiTheme.text(this,
            UiTheme.TEXT_BODY, UiTheme.COLOR_ACCENT, true);
        value.setText(checksFailSeverity());
        row.addView(value);
        row.setOnClickListener(v -> {
            String next = nextSeverity(checksFailSeverity());
            boolean saved;
            try {
                saved = Core.nativeSetChecksFailSeverity(next);
            } catch (Throwable t) {
                Core.nativeDiag("checks: fail severity save"
                    + " failed: " + t.getClass().getSimpleName());
                saved = false;
            }
            if (saved) {
                refresh();
            } else {
                value.setText(checksFailSeverity());
                showNote(SAVE_FAILED_LINE);
            }
        });
        return row;
    }

    /** One pack: a switch row with the pack name, and its
     *  blurb under it in muted text. */
    private View packBlock(JSONObject pack) {
        LinearLayout block = new LinearLayout(this);
        block.setOrientation(LinearLayout.VERTICAL);
        final String id = pack.optString("id", "");
        String name = pack.optString("name", "");
        if (name.isEmpty()) name = id;
        block.addView(switchRow(name,
            pack.optBoolean("enabled", false), checked -> {
                boolean saved;
                try {
                    saved = Core.nativeSetCheckPackEnabled(id,
                        checked);
                } catch (Throwable t) {
                    Core.nativeDiag("checks: pack switch save"
                        + " failed: "
                        + t.getClass().getSimpleName());
                    saved = false;
                }
                return saved;
            }));
        String blurb = pack.optString("blurb", "");
        if (!blurb.isEmpty()) {
            block.addView(mutedLine(blurb), gapLp());
        }
        return block;
    }

    // ---- Native reads (fail soft, like the other screens) -----

    private boolean checksEnabled() {
        try {
            return Core.nativeChecksEnabled();
        } catch (Throwable t) {
            Core.nativeDiag("checks: master switch read failed: "
                + t.getClass().getSimpleName());
            return false;
        }
    }

    private boolean checksAutoRun() {
        try {
            return Core.nativeChecksAutoRun();
        } catch (Throwable t) {
            Core.nativeDiag("checks: auto-run read failed: "
                + t.getClass().getSimpleName());
            return false;
        }
    }

    private String checksFailSeverity() {
        try {
            String value = Core.nativeChecksFailSeverity();
            if (value != null && !value.trim().isEmpty()) {
                return value.trim();
            }
        } catch (Throwable t) {
            Core.nativeDiag("checks: fail severity read failed: "
                + t.getClass().getSimpleName());
        }
        return "high";
    }

    private JSONArray checkPacks() {
        try {
            String json = Core.nativeCheckPacksJson();
            if (json != null && !json.trim().isEmpty()) {
                return new JSONArray(json);
            }
        } catch (Throwable t) {
            Core.nativeDiag("checks: pack list read failed: "
                + t.getClass().getSimpleName());
        }
        return new JSONArray();
    }

    private static String nextSeverity(String current) {
        int idx = -1;
        for (int i = 0; i < SEVERITIES.length; i++) {
            if (SEVERITIES[i].equals(current)) idx = i;
        }
        if (idx < 0) idx = 2; // unrecognized reads as "high"
        return SEVERITIES[(idx + 1) % SEVERITIES.length];
    }

    private static String capitalized(String word) {
        if (word == null || word.isEmpty()) return "";
        return Character.toUpperCase(word.charAt(0))
            + word.substring(1);
    }

    // ---- Small building blocks (VoiceActivity shapes) ----------

    private interface SwitchSaver {
        boolean save(boolean checked);
    }

    /** A switch row in the VoiceActivity shape: a failed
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

    private void showNote(String line) {
        new AlertDialog.Builder(this)
            .setMessage(line)
            .setPositiveButton("OK", null)
            .show();
    }

    private LinearLayout card() {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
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
