package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * The Drafts surface (Phase 21 step 4): every draft
 * held for a tap, beside the brief in the Assistant
 * home. The list comes from the core's drafts store
 * (Core.nativeDraftsJson); each open draft opens to
 * its full content, where the user can edit the
 * content (and the subject, for an email), approve
 * it, or discard it.
 *
 * Approval runs through the core's approvals path
 * only: the approve command runs core/12-approvals in
 * the core and answers executed, needs_answer (this
 * surface then shows the ordinary ApprovalPrompt for
 * the same ask and sends the decision back), ready
 * (this surface runs the same chat tool call that
 * prepared the draft through ToolHost, then finishes
 * the draft in the core), refused, failed, or closed.
 * There is no send path here that skips the ladder.
 * Discarding is final and is recorded in the core as
 * discarded, by the user, with the time.
 *
 * This file only builds views and moves strings
 * across the Core seam; all drafts logic lives in
 * Rust (pa-drafts).
 */
public class DraftsActivity extends Activity {

    private LinearLayout listCol;
    private String label = "Drafts";
    private String emptyText = "";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        root.addView(BackBar.build(this, label, UiTheme.COLOR_TEXT));

        ScrollView scroll = new ScrollView(this);
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f);
        slp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        scroll.setLayoutParams(slp);
        listCol = new LinearLayout(this);
        listCol.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(listCol);
        root.addView(scroll);

        setContentView(root);
        rebuildList();
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (listCol != null) rebuildList();
    }

    /** Pulse the telemetry events a command result
     *  carries, through the existing Beacon path.
     *  Event names only; the core never puts draft
     *  content in one. */
    static void pulseEvents(JSONObject result) {
        if (result == null) return;
        JSONArray events = result.optJSONArray("events");
        if (events == null) return;
        for (int i = 0; i < events.length(); i++) {
            String name = events.optString(i, "");
            if (!name.isEmpty()) {
                try {
                    Core.nativePulse(name);
                } catch (Throwable ignored) {}
            }
        }
    }

    /** Run one drafts command in the core and pulse
     *  its events. Returns the parsed result, or null
     *  when the seam itself failed. */
    static JSONObject command(JSONObject cmd) {
        try {
            String out = Core.nativeDraftsCommand(cmd.toString());
            if (out == null || out.isEmpty()) return null;
            JSONObject result = new JSONObject(out);
            pulseEvents(result);
            return result;
        } catch (Throwable t) {
            try {
                Core.nativeDiag("drafts: command failed: "
                    + t.getClass().getSimpleName());
            } catch (Throwable ignored) {}
            return null;
        }
    }

    private JSONObject readSurface() {
        try {
            String out = Core.nativeDraftsJson();
            if (out == null || out.isEmpty()) return new JSONObject();
            return new JSONObject(out);
        } catch (Throwable t) {
            return new JSONObject();
        }
    }

    private void rebuildList() {
        JSONObject surface = readSurface();
        label = surface.optString("label", "Drafts");
        emptyText = surface.optString("empty_text", "");
        JSONArray drafts = surface.optJSONArray("drafts");
        listCol.removeAllViews();
        int shown = 0;
        if (drafts != null) {
            for (int i = 0; i < drafts.length(); i++) {
                JSONObject draft = drafts.optJSONObject(i);
                if (draft == null) continue;
                listCol.addView(buildRow(draft));
                shown++;
            }
        }
        if (shown == 0) {
            TextView empty = UiTheme.text(this, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_MUTED, false);
            empty.setText(emptyText.isEmpty()
                ? "No drafts are waiting." : emptyText);
            empty.setLineSpacing(0, 1.3f);
            listCol.addView(empty);
        }
        Core.nativeDiag("drafts opened, "
            + surface.optInt("open_count", 0) + " waiting");
    }

    private View buildRow(final JSONObject draft) {
        String status = draft.optString("status", "held");
        boolean open = "held".equals(status) || "stale".equals(status);
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.VERTICAL);
        row.setBackground(UiTheme.pill(this, UiTheme.COLOR_SURFACE));
        int p = UiTheme.dp(this, 12);
        row.setPadding(p, p, p, p);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        row.setLayoutParams(rlp);

        TextView head = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        head.setText(headLine(draft));
        row.addView(head);

        TextView line = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        line.setText(draft.optString("list_line", ""));
        LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        llp.topMargin = UiTheme.dp(this, 4);
        line.setLayoutParams(llp);
        row.addView(line);

        String meta = metaLine(draft);
        if (!meta.isEmpty()) {
            TextView metaView = UiTheme.text(this, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_MUTED, false);
            metaView.setText(meta);
            LinearLayout.LayoutParams mlp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            mlp.topMargin = UiTheme.dp(this, 4);
            metaView.setLayoutParams(mlp);
            row.addView(metaView);
        }

        if ("stale".equals(status)) {
            TextView fail = UiTheme.text(this, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_WARNING, false);
            fail.setText("It did not go through: "
                + draft.optString("failure_note", ""));
            LinearLayout.LayoutParams flp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            flp.topMargin = UiTheme.dp(this, 4);
            fail.setLayoutParams(flp);
            row.addView(fail);
        }

        if (open) {
            row.setOnClickListener(v -> openDetail(draft));
        }
        return row;
    }

    private static String kindLabel(String kind) {
        if ("email".equals(kind)) return "Email";
        if ("message".equals(kind)) return "Message";
        if ("forge_write".equals(kind)) return "Forge write";
        return "Action";
    }

    private static String headLine(JSONObject draft) {
        String status = draft.optString("status", "held");
        String base = kindLabel(draft.optString("kind", ""))
            + " draft";
        String target = draft.optString("target", "");
        if (!target.isEmpty()) base += " to " + target;
        if ("discarded".equals(status)) base += " (discarded)";
        if ("executed".equals(status)) base += " (sent)";
        if ("stale".equals(status)) base += " (kept, needs a look)";
        return base;
    }

    private static String metaLine(JSONObject draft) {
        StringBuilder sb = new StringBuilder();
        String pal = draft.optString("pal_name", "");
        if (!pal.isEmpty()) sb.append("Prepared by ").append(pal);
        long at = draft.optLong("created_at_unix", 0);
        if (at > 0) {
            if (sb.length() > 0) sb.append(", ");
            sb.append(new SimpleDateFormat("MMM d, h:mm a", Locale.US)
                .format(new Date(at * 1000L)));
        }
        String status = draft.optString("status", "held");
        if ("discarded".equals(status)) {
            long when = draft.optLong("discarded_at_unix", 0);
            sb.append(". Discarded by you");
            if (when > 0) {
                sb.append(" on ").append(new SimpleDateFormat(
                    "MMM d, h:mm a", Locale.US).format(new Date(when * 1000L)));
            }
            sb.append(".");
        }
        return sb.toString();
    }

    // ---- Detail: full content, edit, approve, discard ------

    private void openDetail(final JSONObject draft) {
        final String id = draft.optString("id", "");
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        int p = UiTheme.dp(this, 12);
        box.setPadding(p, p, p, p);

        TextView head = UiTheme.text(this, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        head.setText(headLine(draft));
        box.addView(head);

        final EditText subjectBox = new EditText(this);
        if ("email".equals(draft.optString("kind", ""))) {
            subjectBox.setHint("Subject");
            subjectBox.setSingleLine(true);
            subjectBox.setText(draft.optString("subject", ""));
            subjectBox.setTextColor(UiTheme.COLOR_TEXT);
            subjectBox.setHintTextColor(UiTheme.COLOR_MUTED);
            box.addView(subjectBox, gapLp());
        }

        final EditText contentBox = new EditText(this);
        contentBox.setHint("Draft content");
        contentBox.setText(draft.optString("content", ""));
        contentBox.setTextColor(UiTheme.COLOR_TEXT);
        contentBox.setHintTextColor(UiTheme.COLOR_MUTED);
        contentBox.setMinLines(4);
        contentBox.setGravity(Gravity.TOP);
        box.addView(contentBox, gapLp());

        String meta = metaLine(draft);
        if (!meta.isEmpty()) {
            TextView metaView = UiTheme.text(this, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_MUTED, false);
            metaView.setText(meta);
            box.addView(metaView, gapLp());
        }

        final AlertDialog[] dialog = {null};
        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        actions.setGravity(Gravity.CENTER_VERTICAL);
        actions.addView(textButton("Discard", v -> {
            if (dialog[0] != null) dialog[0].dismiss();
            confirmDiscard(id);
        }));
        actions.addView(SheetUi.hSpacer(this));
        actions.addView(textButton("Save edit", v -> {
            saveEdit(id, contentBox, subjectBox,
                "email".equals(draft.optString("kind", "")));
        }));
        actions.addView(SheetUi.hSpacer(this));
        actions.addView(textButton("Approve", v -> {
            // Approve the words on screen: save any
            // edit first, then run the approvals path.
            JSONObject edit = new JSONObject();
            try {
                edit.put("cmd", "edit");
                edit.put("id", id);
                edit.put("content", contentBox.getText().toString());
                if ("email".equals(draft.optString("kind", ""))) {
                    edit.put("subject", subjectBox.getText().toString());
                }
            } catch (Throwable ignored) {}
            JSONObject saved = command(edit);
            if (saved == null || !saved.optBoolean("ok", false)) {
                toast(saved == null ? "The edit could not be saved."
                    : saved.optString("note", "The edit could not be saved."));
                return;
            }
            if (dialog[0] != null) dialog[0].dismiss();
            approve(id, null);
        }));
        box.addView(actions, gapLp());

        dialog[0] = new AlertDialog.Builder(this)
            .setView(box)
            .setNegativeButton("Close", null)
            .create();
        dialog[0].show();
    }

    private LinearLayout.LayoutParams gapLp() {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        return lp;
    }

    private TextView textButton(String text, View.OnClickListener onClick) {
        TextView btn = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ACCENT, true);
        btn.setText(text);
        btn.setContentDescription(text);
        int p = UiTheme.dp(this, UiTheme.GAP);
        btn.setPadding(p, p, p, p);
        btn.setOnClickListener(onClick);
        return btn;
    }

    private void saveEdit(String id, EditText contentBox,
                          EditText subjectBox, boolean isEmail) {
        try {
            JSONObject cmd = new JSONObject();
            cmd.put("cmd", "edit");
            cmd.put("id", id);
            cmd.put("content", contentBox.getText().toString());
            if (isEmail) cmd.put("subject", subjectBox.getText().toString());
            JSONObject result = command(cmd);
            toast(result == null ? "The edit could not be saved."
                : result.optString("note", ""));
            if (result != null && result.optBoolean("ok", false)) {
                rebuildList();
            }
        } catch (Throwable ignored) {}
    }

    private void confirmDiscard(final String id) {
        new AlertDialog.Builder(this)
            .setTitle("Discard this draft?")
            .setMessage("Discarding is final. The record will say "
                + "you discarded it, with the time.")
            .setNegativeButton("Keep it", null)
            .setPositiveButton("Discard", (d, w) -> {
                try {
                    JSONObject cmd = new JSONObject();
                    cmd.put("cmd", "discard");
                    cmd.put("id", id);
                    cmd.put("at_unix", System.currentTimeMillis() / 1000);
                    JSONObject result = command(cmd);
                    toast(result == null ? "The discard did not land."
                        : result.optString("note", ""));
                    rebuildList();
                } catch (Throwable ignored) {}
            })
            .show();
    }

    // ---- Approve: through the approvals path only -----------

    /**
     * Approve one draft. With no decision yet, the core
     * runs the ladder; a needs_answer result shows the
     * ordinary approval prompt for the same ask and the
     * decision goes back to the core, which records it
     * in the approval log. A ready result runs the same
     * chat tool call that prepared the draft through
     * ToolHost and finishes the draft in the core with
     * the outcome. A forge write draft executes inside
     * the core through the connector registry.
     */
    void approve(final String id, String decision) {
        try {
            JSONObject cmd = new JSONObject();
            cmd.put("cmd", "approve");
            cmd.put("id", id);
            cmd.put("at_unix", System.currentTimeMillis() / 1000);
            if (decision != null) cmd.put("decision", decision);
            String ghToken = KeyVault.get(this, GithubActivity.TOKEN_RECORD);
            if (ghToken != null && !ghToken.isEmpty()) {
                cmd.put("github_token", ghToken);
            }
            JSONObject result = command(cmd);
            if (result == null) {
                toast("The approval could not run.");
                return;
            }
            String outcome = result.optString("outcome", "");
            if ("needs_answer".equals(outcome)) {
                JSONObject action = new JSONObject();
                action.put("tool", "draft_approve");
                JSONObject prompt = result.optJSONObject("prompt");
                if (prompt != null) action.put("prompt", prompt);
                action.put("expires_secs", result.optLong("expires_secs", 0));
                ApprovalPrompt.show(this, action, decided -> {
                    if (ApprovalPrompt.DECISION_ALLOW_ONCE.equals(decided)
                        || ApprovalPrompt.DECISION_ALWAYS_ALLOW.equals(decided)) {
                        approve(id, "allow");
                    } else if (ApprovalPrompt.DECISION_EXPIRED.equals(decided)) {
                        toast("The ask expired unanswered, so nothing ran. "
                            + "The draft stays in the list.");
                    } else {
                        approve(id, "deny");
                    }
                });
                return;
            }
            if ("ready".equals(outcome)) {
                runPreparedCall(id, result);
                return;
            }
            toast(result.optString("note", ""));
            rebuildList();
        } catch (Throwable t) {
            Core.nativeDiag("drafts: approve failed: "
                + t.getClass().getSimpleName());
            toast("The approval could not run.");
        }
    }

    /** Run a ready draft's preparing call through the
     *  tool host (the same call that prepared it), then
     *  finish the draft in the core with the outcome. */
    private void runPreparedCall(final String id, JSONObject ready) {
        final String tool = ready.optString("tool", "");
        final JSONObject args = ready.optJSONObject("arguments");
        new Thread(() -> {
            String text;
            boolean ok;
            try {
                String out = new ToolHost(DraftsActivity.this)
                    .executeTool(tool, args == null ? "{}" : args.toString());
                JSONObject parsed = new JSONObject(out);
                ok = parsed.optBoolean("ok", false);
                text = parsed.optString("text", "");
            } catch (Throwable t) {
                ok = false;
                text = "The prepared call could not run: "
                    + t.getClass().getSimpleName();
            }
            final boolean ranOk = ok;
            final String resultText = text;
            runOnUiThread(() -> {
                try {
                    JSONObject cmd = new JSONObject();
                    cmd.put("cmd", "finish");
                    cmd.put("id", id);
                    cmd.put("at_unix", System.currentTimeMillis() / 1000);
                    cmd.put("ok", ranOk);
                    cmd.put("result", resultText);
                    JSONObject result = command(cmd);
                    toast(result == null ? "The result could not be recorded."
                        : result.optString("note", ""));
                    rebuildList();
                } catch (Throwable ignored) {}
            });
        }).start();
    }

    private void toast(String text) {
        if (text == null || text.isEmpty()) return;
        Toast.makeText(this, text, Toast.LENGTH_LONG).show();
    }
}
