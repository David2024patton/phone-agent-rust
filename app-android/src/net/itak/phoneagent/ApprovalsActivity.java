package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.KeyguardManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The Approvals screen (Phase 7), reached from the Settings
 * row "Approvals and blocked apps". Everything on it reads
 * and writes the Rust core's approvals seam, never a local
 * copy: the permission rung (with the PermissionsSheet as its
 * picker), the auto-continue switch, the GitHub write tools
 * switch, the tier of every installed app, and the standing
 * answers with a revoke button each.
 *
 * The blocked floor is shown, never softened: floor rows
 * carry a lock note and no change control, and tapping one
 * explains the floor in a popup box. Letting a category
 * blocked app be used takes the device credential first, and
 * the core still refuses anything on the floor itself. Every
 * seam failure lands in a popup box with its note, never a
 * small inline line and never silence.
 */
public class ApprovalsActivity extends Activity {

    public static final String TITLE = "Approvals and blocked apps";

    public static final String AUTO_CONTINUE_TITLE = "Auto-continue";
    public static final String AUTO_CONTINUE_LINE =
        "If an ask gets no answer in time, it can go ahead only "
        + "for reads this app itself classes as safe. Anything "
        + "that sends, posts, or changes the phone still waits "
        + "for a real answer.";

    public static final String APPROVAL_NOTIFY_TITLE =
        "Approval notifications";
    public static final String APPROVAL_NOTIFY_LINE =
        "When a run waits on an approval ask and you are "
        + "not looking at it, a notification carries the "
        + "ask to you, and tapping it opens the waiting "
        + "card. Turning this off never waives an ask; "
        + "asks still wait in their run.";

    public static final String GITHUB_WRITE_TITLE = "GitHub write tools";
    public static final String GITHUB_WRITE_LINE =
        "Off until you turn it on. Even when on, every write "
        + "still needs its approvals.";

    public static final String LOAD_FAILED_LINE =
        "Approvals could not be loaded. Nothing on this screen "
        + "was changed.";

    public static final String COMMAND_FAILED_LINE =
        "That change could not be made. Nothing was changed.";

    public static final String NO_LOCK_LINE =
        "Letting this app be used needs a secure lock screen "
        + "on this phone, and this phone does not have one set "
        + "up. Add a PIN, pattern, or password in the phone "
        + "settings first.";

    public static final String OVERRIDE_CANCELLED_LINE =
        "That app was not changed. It stays blocked.";

    public static final String FLOOR_FALLBACK_NOTE =
        "This app is on the blocked list that keeps you safe. "
        + "No setting can turn that off.";

    private static final int REQ_CONFIRM_OVERRIDE = 72;

    private static final String TIER_FLOOR = "blocked_floor";
    private static final String TIER_CATEGORY = "blocked_category";
    private static final String TIER_KNOWN = "known";
    private static final String TIER_UNKNOWN = "unknown";

    private LinearLayout host;
    private boolean syncing;
    private boolean loadFailureShown;
    private String pendingOverridePackage;

    /** One installed app, as the screen shows it. */
    private static final class AppRow {
        String pkg = "";
        String label = "";
        String tier = "";
        boolean floor;
        boolean override;
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("approvals screen opened");
        UiSettings.refreshRungFromCore(this);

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
        rebuild();
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode,
                                      Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (PermissionsSheet.handleConfirmResult(this, requestCode,
                resultCode)) {
            rebuild();
            return;
        }
        if (requestCode != REQ_CONFIRM_OVERRIDE) return;
        String pkg = pendingOverridePackage;
        pendingOverridePackage = null;
        if (pkg == null) return;
        if (resultCode != RESULT_OK) {
            Core.nativeDiag("approvals: category override not "
                + "confirmed for " + pkg);
            showNote(OVERRIDE_CANCELLED_LINE);
            return;
        }
        JSONObject cmd = new JSONObject();
        try {
            cmd.put("cmd", "set_override");
            cmd.put("package", pkg);
            cmd.put("tier", "known");
            cmd.put("credential_ok", true);
        } catch (Exception e) {
            showNote(COMMAND_FAILED_LINE);
            return;
        }
        JSONObject out = approvalsCommand(cmd);
        if (out == null) {
            showNote(COMMAND_FAILED_LINE);
            return;
        }
        String note = out.optString("note", "");
        // The core's own words for what happened, in a popup:
        // a success says the app can be used, and a refusal
        // (the floor outranks every override) says why.
        showNote(note.isEmpty()
            ? (out.optBoolean("ok", false)
                ? "That app can be used now."
                : COMMAND_FAILED_LINE)
            : note);
        rebuild();
    }

    // ---- Screen building ---------------------------------------

    private void rebuild() {
        if (host == null) return;
        host.removeAllViews();
        JSONObject approvals = UiSettings.approvalsJson();
        if (approvals == null && !loadFailureShown) {
            loadFailureShown = true;
            showNote(LOAD_FAILED_LINE);
        }
        host.addView(withGap(rungCard()));
        host.addView(withGap(toggleCard(AUTO_CONTINUE_TITLE,
            AUTO_CONTINUE_LINE,
            approvals != null && approvals.optBoolean("auto_continue", false),
            "auto_continue")));
        host.addView(withGap(toggleCard(GITHUB_WRITE_TITLE,
            GITHUB_WRITE_LINE,
            approvals != null
                && approvals.optBoolean("github_write_tools_enabled", false),
            "github_write_tools_enabled")));
        host.addView(withGap(toggleCard(APPROVAL_NOTIFY_TITLE,
            APPROVAL_NOTIFY_LINE,
            approvals == null
                || approvals.optBoolean("approval_notify", true),
            "approval_notify")));

        JSONObject state = approvalsState();
        host.addView(withGap(appsCard(state)));
        host.addView(withGap(standingCard(state)));
    }

    private View rungCard() {
        LinearLayout card = card();
        TextView header = sectionHeader("Permission rung");
        card.addView(header);
        int rung = UiSettings.rung(this);
        TextView current = UiTheme.text(this, UiTheme.TEXT_BODY,
            rung == UiSettings.RUNG_FULL_ACCESS
                ? UiTheme.COLOR_WARNING : UiTheme.COLOR_TEXT, false);
        current.setText("Now: " + UiSettings.RUNG_NAMES[rung]);
        current.setLayoutParams(gapLp());
        card.addView(current);
        TextView blurb = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        blurb.setText(UiSettings.RUNG_BLURBS[rung]);
        card.addView(blurb);
        TextView change = pillButton("Change rung");
        change.setOnClickListener(v ->
            PermissionsSheet.show(ApprovalsActivity.this,
                ApprovalsActivity.this::rebuild));
        card.addView(change, gapLp());
        return card;
    }

    private View toggleCard(String title, String line, boolean on,
                            final String field) {
        LinearLayout card = card();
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
        sw.setChecked(on);
        sw.setOnCheckedChangeListener((button, checked) -> {
            if (syncing) return;
            JSONObject partial = new JSONObject();
            try {
                partial.put(field, checked);
            } catch (Exception e) {
                revert(sw, !checked);
                showNote(COMMAND_FAILED_LINE);
                return;
            }
            if (UiSettings.saveApprovals(partial)) {
                Core.nativeDiag("approvals: " + field + " set to "
                    + checked);
            } else {
                Core.nativeDiag("approvals: " + field + " save "
                    + "refused by the core");
                revert(sw, !checked);
                showNote(COMMAND_FAILED_LINE);
            }
        });
        row.addView(sw);
        card.addView(row);
        TextView body = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        body.setText(line);
        body.setLineSpacing(0, 1.3f);
        body.setLayoutParams(gapLp());
        card.addView(body);
        return card;
    }

    private void revert(Switch sw, boolean value) {
        syncing = true;
        sw.setChecked(value);
        syncing = false;
    }

    private View appsCard(JSONObject state) {
        LinearLayout card = card();
        card.addView(sectionHeader("Apps"));
        if (state == null) {
            TextView failed = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            failed.setText(LOAD_FAILED_LINE);
            failed.setLayoutParams(gapLp());
            card.addView(failed);
            return card;
        }
        final String floorNote = state.optString("floor_note", "");
        List<AppRow> rows = appRows(state);
        if (rows.isEmpty()) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            none.setText("No installed apps were found.");
            none.setLayoutParams(gapLp());
            card.addView(none);
            return card;
        }
        for (final AppRow row : rows) {
            card.addView(appRowView(row, floorNote), gapLp());
        }
        return card;
    }

    private View appRowView(final AppRow row, final String floorNote) {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        name.setText(row.label.isEmpty() ? row.pkg : row.label);
        box.addView(name);
        TextView pkg = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        pkg.setText(row.pkg);
        box.addView(pkg);
        TextView tier = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        tier.setText(tierLine(row));
        tier.setLineSpacing(0, 1.3f);
        box.addView(tier);
        if (row.floor) {
            // No change control on a floor row, by rule. A tap
            // explains the floor in a popup box.
            box.setOnClickListener(v -> showNote(
                floorNote.isEmpty() ? FLOOR_FALLBACK_NOTE : floorNote));
        } else if (TIER_CATEGORY.equals(row.tier) && !row.override) {
            TextView btn = pillButton("Let this app be used");
            btn.setOnClickListener(v -> askCredentialForOverride(row.pkg));
            box.addView(btn, gapLp());
        } else if (row.override) {
            TextView btn = pillButton("Ask again for this app");
            btn.setOnClickListener(v -> {
                JSONObject cmd = new JSONObject();
                try {
                    cmd.put("cmd", "clear_override");
                    cmd.put("package", row.pkg);
                } catch (Exception e) {
                    showNote(COMMAND_FAILED_LINE);
                    return;
                }
                JSONObject out = approvalsCommand(cmd);
                if (out == null || !out.optBoolean("ok", false)) {
                    String note = out == null ? ""
                        : out.optString("note", "");
                    showNote(note.isEmpty() ? COMMAND_FAILED_LINE : note);
                    return;
                }
                Core.nativeDiag("approvals: override cleared for "
                    + row.pkg);
                rebuild();
            });
            box.addView(btn, gapLp());
        }
        return box;
    }

    private static String tierLine(AppRow row) {
        if (row.floor) {
            return "Blocked. This app is on the safety floor and "
                + "can never be used.";
        }
        if (row.override) {
            return "You let this app be used. It is treated as "
                + "a known app.";
        }
        if (TIER_CATEGORY.equals(row.tier)) {
            return "Blocked by its kind. You can let this app "
                + "be used.";
        }
        if (TIER_KNOWN.equals(row.tier)) return "Known app.";
        return "Not known yet. The assistant asks before "
            + "using it.";
    }

    private View standingCard(JSONObject state) {
        LinearLayout card = card();
        card.addView(sectionHeader("Standing answers"));
        JSONArray standing = state == null ? null
            : state.optJSONArray("standing");
        if (standing == null || standing.length() == 0) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            none.setText("You have no standing answers. When you "
                + "answer an ask with Always allow or Always "
                + "deny, it shows here and you can take it back.");
            none.setLineSpacing(0, 1.3f);
            none.setLayoutParams(gapLp());
            card.addView(none);
            return card;
        }
        for (int i = 0; i < standing.length(); i++) {
            JSONObject entry = standing.optJSONObject(i);
            if (entry == null) continue;
            card.addView(standingRowView(entry), gapLp());
        }
        return card;
    }

    private View standingRowView(final JSONObject entry) {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        TextView tool = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        tool.setText(entry.optString("tool", ""));
        box.addView(tool);
        StringBuilder line = new StringBuilder();
        String app = entry.optString("app", "");
        String recipient = entry.optString("recipient", "");
        if (!app.isEmpty()) line.append("App: ").append(app);
        if (!recipient.isEmpty()) {
            if (line.length() > 0) line.append("\n");
            line.append("To: ").append(recipient);
        }
        String decision = entry.optString("decision", "");
        if (line.length() > 0) line.append("\n");
        line.append("deny".equals(decision)
            ? "You said always deny" : "You said always allow");
        String expires = entry.optString("expires", "");
        if (!expires.isEmpty()) {
            line.append("\nUntil: ").append(expires);
        }
        TextView detail = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        detail.setText(line.toString());
        detail.setLineSpacing(0, 1.3f);
        box.addView(detail);
        final String id = entry.optString("id", "");
        TextView revoke = pillButton("Revoke");
        revoke.setOnClickListener(v -> {
            JSONObject cmd = new JSONObject();
            try {
                cmd.put("cmd", "revoke_standing");
                cmd.put("id", id);
            } catch (Exception e) {
                showNote(COMMAND_FAILED_LINE);
                return;
            }
            JSONObject out = approvalsCommand(cmd);
            if (out == null || !out.optBoolean("ok", false)) {
                String note = out == null ? ""
                    : out.optString("note", "");
                showNote(note.isEmpty() ? COMMAND_FAILED_LINE : note);
                return;
            }
            Core.nativeDiag("approvals: standing answer revoked");
            rebuild();
        });
        box.addView(revoke, gapLp());
        return box;
    }

    // ---- Seam reads ----------------------------------------------

    /** The approvals state JSON from the core, or null when it
     *  cannot be read or does not parse. */
    private JSONObject approvalsState() {
        try {
            String json = Core.nativeApprovalsStateJson();
            if (json == null || json.isEmpty()) return null;
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("approvals: state read failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    /** One approvals command through the core, returning its
     *  {"ok":bool,"note":string} answer, or null when the call
     *  itself failed. */
    private JSONObject approvalsCommand(JSONObject cmd) {
        try {
            String out = Core.nativeApprovalsCommand(cmd.toString());
            if (out == null || out.isEmpty()) return null;
            return new JSONObject(out);
        } catch (Throwable t) {
            Core.nativeDiag("approvals: command failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    /**
     * Every installed app, classified through the core and
     * ordered for the screen: the blocked floor first, then
     * category blocked, then apps David let be used, then
     * known apps, then unknown ones, each group by label.
     */
    private List<AppRow> appRows(JSONObject state) {
        List<AppRow> rows = new ArrayList<>();
        Set<String> floor = new HashSet<>();
        JSONArray floorArr = state.optJSONArray("floor");
        if (floorArr != null) {
            for (int i = 0; i < floorArr.length(); i++) {
                String p = floorArr.optString(i, "");
                if (!p.isEmpty()) floor.add(p);
            }
        }
        Map<String, String> overrides = new HashMap<>();
        JSONArray overrideArr = state.optJSONArray("overrides");
        if (overrideArr != null) {
            for (int i = 0; i < overrideArr.length(); i++) {
                JSONObject o = overrideArr.optJSONObject(i);
                if (o == null) continue;
                String p = o.optString("package", "");
                if (!p.isEmpty()) {
                    overrides.put(p, o.optString("tier", ""));
                }
            }
        }

        PackageManager pm = getPackageManager();
        List<ApplicationInfo> apps;
        try {
            apps = pm.getInstalledApplications(0);
        } catch (Throwable t) {
            Core.nativeDiag("approvals: installed apps read failed: "
                + t.getClass().getSimpleName());
            return rows;
        }
        JSONArray packages = new JSONArray();
        Map<String, String> labels = new HashMap<>();
        for (ApplicationInfo info : apps) {
            if (info == null || info.packageName == null) continue;
            packages.put(info.packageName);
            String label = "";
            try {
                CharSequence cs = pm.getApplicationLabel(info);
                if (cs != null) label = cs.toString();
            } catch (Throwable ignored) {}
            labels.put(info.packageName, label);
        }

        Map<String, String> tiers = new HashMap<>();
        try {
            String out = Core.nativeClassifyAppsJson(packages.toString());
            if (out != null && !out.isEmpty()) {
                JSONArray classified = new JSONArray(out);
                for (int i = 0; i < classified.length(); i++) {
                    JSONObject c = classified.optJSONObject(i);
                    if (c == null) continue;
                    String p = c.optString("package", "");
                    if (!p.isEmpty()) {
                        tiers.put(p, c.optString("tier", ""));
                    }
                }
            }
        } catch (Throwable t) {
            Core.nativeDiag("approvals: app classify failed: "
                + t.getClass().getSimpleName());
        }

        for (int i = 0; i < packages.length(); i++) {
            String p = packages.optString(i, "");
            if (p.isEmpty()) continue;
            AppRow row = new AppRow();
            row.pkg = p;
            String label = labels.get(p);
            row.label = label == null ? "" : label;
            String tier = tiers.get(p);
            row.tier = tier == null ? "" : tier;
            row.floor = floor.contains(p) || TIER_FLOOR.equals(row.tier);
            row.override = overrides.containsKey(p);
            if (row.override && !row.floor) {
                String overrideTier = overrides.get(p);
                if (overrideTier != null && !overrideTier.isEmpty()) {
                    row.tier = overrideTier;
                }
            }
            rows.add(row);
        }
        Collections.sort(rows, new Comparator<AppRow>() {
            @Override public int compare(AppRow a, AppRow b) {
                int ga = groupOf(a);
                int gb = groupOf(b);
                if (ga != gb) return ga - gb;
                String la = a.label.isEmpty() ? a.pkg : a.label;
                String lb = b.label.isEmpty() ? b.pkg : b.label;
                return la.compareToIgnoreCase(lb);
            }
        });
        return rows;
    }

    private static int groupOf(AppRow row) {
        if (row.floor) return 0;
        if (TIER_CATEGORY.equals(row.tier) && !row.override) return 1;
        if (row.override) return 2;
        if (TIER_KNOWN.equals(row.tier)) return 3;
        return 4;
    }

    // ---- Credential gate for a category override -----------------

    /**
     * Letting a category blocked app be used takes the device
     * credential, like Full access does: no secure lock screen
     * means it cannot be done here, and only a confirmed
     * credential sends the override command (from
     * onActivityResult, with credential_ok true). The core
     * still refuses floor packages no matter what this screen
     * sends.
     */
    private void askCredentialForOverride(String pkg) {
        KeyguardManager km = (KeyguardManager)
            getSystemService(Context.KEYGUARD_SERVICE);
        if (km == null || !km.isDeviceSecure()) {
            Core.nativeDiag("approvals: override refused, no "
                + "secure lock screen");
            showNote(NO_LOCK_LINE);
            return;
        }
        Intent intent = km.createConfirmDeviceCredentialIntent(
            "Let this app be used",
            "Confirm it is you, and this app can be used.");
        if (intent == null) {
            Core.nativeDiag("approvals: override refused, no "
                + "credential confirm available");
            showNote(NO_LOCK_LINE);
            return;
        }
        pendingOverridePackage = pkg;
        startActivityForResult(intent, REQ_CONFIRM_OVERRIDE);
    }

    // ---- Small building blocks ------------------------------------

    private void showNote(String line) {
        new AlertDialog.Builder(this)
            .setMessage(line)
            .setPositiveButton("OK", null)
            .show();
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
