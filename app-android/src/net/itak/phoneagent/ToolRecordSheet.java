package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.graphics.Typeface;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import net.itak.phoneagent.runui.CaptureThumb;
import net.itak.phoneagent.runui.ToolCard;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.Map;

/**
 * The full record of one tool call, as a bottom sheet in the
 * SheetUi family: the tool's plain title, its family or class
 * line when the tool settings name one, the full arguments as
 * pretty printed JSON in a monospace block under "Input", the
 * full result text under "Result", and one plain proof
 * sentence saying what the run ledger holds for the call.
 * Nothing is invented: a section the record does not carry is
 * not shown.
 *
 * The group entry lists each call folded into a group as its
 * own row; tapping a row opens that call's full record here.
 */
public final class ToolRecordSheet {
    private ToolRecordSheet() {}

    private static final int ROW_GAP = 6;

    /** Show one tool call's full record. */
    public static void show(Activity act, JSONObject event, String title) {
        LinearLayout root = sheetRoot(act);

        TextView titleView = UiTheme.text(act, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        titleView.setText(title == null || title.isEmpty()
            ? (event == null ? "" : event.optString("name", "")) : title);
        root.addView(titleView);

        if (event != null) {
            String cls = classFor(event.optString("name", ""));
            if (!cls.isEmpty()) {
                TextView clsView = UiTheme.text(act, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                clsView.setText("Class: " + cls);
                root.addView(clsView, gapLp(act));
            }

            String rungLine = ToolCard.rungLine(event);
            if (rungLine != null) {
                TextView rungView = UiTheme.text(act, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                rungView.setText(rungLine);
                root.addView(rungView, gapLp(act));
            }
            String approvalLine = ToolCard.approvalLine(event);
            if (approvalLine != null) {
                TextView approvalView = UiTheme.text(act,
                    UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
                approvalView.setText(approvalLine);
                root.addView(approvalView, gapLp(act));
            }

            String resultText = event.optString("result", "");
            if (!resultText.isEmpty()) {
                View thumb = CaptureThumb.build(act, resultText);
                if (thumb != null) root.addView(thumb);
            }

            root.addView(sectionLabel(act, "Input"), gapLp(act));
            root.addView(inputBlock(act, event));

            String result = event.optString("result", "");
            if (!result.isEmpty()) {
                root.addView(sectionLabel(act, "Result"), gapLp(act));
                TextView resultView = UiTheme.text(act, UiTheme.TEXT_BODY,
                    UiTheme.COLOR_TEXT, false);
                resultView.setText(result);
                resultView.setLineSpacing(0, 1.3f);
                resultView.setTextIsSelectable(true);
                root.addView(resultView);
            }

            String proofLine = proofLine(event);
            if (proofLine != null) {
                TextView proofView = UiTheme.text(act, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                proofView.setText(proofLine);
                proofView.setLineSpacing(0, 1.3f);
                root.addView(proofView, gapLp(act));
            }
        }

        final Dialog[] holder = new Dialog[1];
        root.addView(closeRow(act, holder));
        holder[0] = SheetUi.bottomSheet(act, scrollWrap(act, root));
        Core.nativeDiag("tool record shown: "
            + (event == null ? "" : event.optString("name", "")));
    }

    /** Show the calls folded into one group, one row per call. */
    public static void showGroup(Activity act, String title,
                                 JSONArray events,
                                 Map<String, String> titles) {
        LinearLayout root = sheetRoot(act);

        TextView titleView = UiTheme.text(act, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        titleView.setText(title == null ? "" : title);
        root.addView(titleView);

        if (events == null || events.length() == 0) {
            TextView none = UiTheme.text(act, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            none.setText("No call records were kept for this group.");
            root.addView(none, gapLp(act));
        } else {
            for (int i = 0; i < events.length(); i++) {
                final JSONObject e = events.optJSONObject(i);
                if (e == null) continue;
                root.addView(callRow(act, e, titles), gapLp(act));
            }
        }

        final Dialog[] holder = new Dialog[1];
        root.addView(closeRow(act, holder));
        holder[0] = SheetUi.bottomSheet(act, scrollWrap(act, root));
        Core.nativeDiag("tool group shown: " + title);
    }

    // One row in the group list: the telling input, or the
    // tool name when no input reads plainly, plus the proof
    // word in plain form when the record carries one. A tap
    // opens the call's own full record.
    private static View callRow(final Activity act, final JSONObject event,
                                final Map<String, String> titles) {
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.VERTICAL);
        row.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_CARD));
        int p = UiTheme.dp(act, UiTheme.PAD_CARD);
        row.setPadding(p, p, p, p);

        String input = ToolCard.summaryInput(event);
        TextView main = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        main.setText(input.isEmpty()
            ? event.optString("name", "") : input);
        main.setMaxLines(2);
        main.setEllipsize(android.text.TextUtils.TruncateAt.END);
        row.addView(main);

        String label = ToolCard.proofLabel(ToolCard.proofWord(event));
        if (label != null) {
            TextView proof = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            proof.setText(label);
            row.addView(proof);
        }
        String rungLine = ToolCard.rungLine(event);
        if (rungLine != null) {
            TextView rung = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            rung.setText(rungLine);
            row.addView(rung);
        }
        String approvalLine = ToolCard.approvalLine(event);
        if (approvalLine != null) {
            TextView approval = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            approval.setText(approvalLine);
            row.addView(approval);
        }
        final String title = ToolCard.titleFor(
            event.optString("name", ""), titles);
        row.setOnClickListener(v -> show(act, event, title));
        return row;
    }

    private static LinearLayout sheetRoot(Activity act) {
        LinearLayout root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        return root;
    }

    private static ScrollView scrollWrap(Activity act, View content) {
        ScrollView scroll = new ScrollView(act);
        scroll.addView(content);
        return scroll;
    }

    private static TextView sectionLabel(Activity act, String label) {
        TextView t = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        t.setText(label);
        return t;
    }

    // The full arguments as pretty printed JSON in a monospace
    // block. Arguments that are not an object print as they
    // stand; a record with no arguments says so plainly.
    private static View inputBlock(Activity act, JSONObject event) {
        TextView block = UiTheme.text(act, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        block.setTypeface(Typeface.MONOSPACE);
        block.setTextIsSelectable(true);
        Object args = event.opt("arguments");
        if (args == null || args == JSONObject.NULL) {
            block.setText("No input was recorded.");
        } else if (args instanceof JSONObject) {
            try {
                block.setText(((JSONObject) args).toString(2));
            } catch (Exception e) {
                block.setText(args.toString());
            }
        } else if (args instanceof JSONArray) {
            try {
                block.setText(((JSONArray) args).toString(2));
            } catch (Exception e) {
                block.setText(args.toString());
            }
        } else {
            block.setText(String.valueOf(args));
        }
        LinearLayout box = new LinearLayout(act);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_CARD));
        int p = UiTheme.dp(act, UiTheme.PAD_CARD);
        box.setPadding(p, p, p, p);
        box.addView(block);
        return box;
    }

    /**
     * The one plain proof sentence for a call, or null when
     * the record carries no proof word and no error flag, so
     * nothing is claimed for older records.
     */
    private static String proofLine(JSONObject event) {
        String proof = ToolCard.proofWord(event);
        if (proof == null) return null;
        if (ToolCard.PROOF_EXECUTED.equals(proof)) {
            return "Proof: executed and recorded in this run's ledger.";
        }
        if (ToolCard.PROOF_DRAFTED.equals(proof)) {
            return "Proof: a draft was opened, nothing was sent, and "
                + "that is recorded in this run's ledger.";
        }
        if (ToolCard.PROOF_REFUSED.equals(proof)) {
            return "Proof: the tool refused this call, and the "
                + "refusal is recorded in this run's ledger.";
        }
        if (ToolCard.PROOF_DENIED.equals(proof)) {
            return "Proof: you said no to this call, and that is "
                + "recorded in this run's ledger.";
        }
        if (ToolCard.PROOF_ERROR.equals(proof)) {
            return "Proof: this call ended in an error, recorded "
                + "in this run's ledger.";
        }
        return "Proof: " + proof + ", recorded in this run's ledger.";
    }

    /**
     * The tool's class from the tool settings JSON, read
     * through the core. An empty string when the settings
     * cannot be read or name no class for this tool.
     */
    private static String classFor(String name) {
        if (name == null || name.isEmpty()) return "";
        try {
            String json = Core.nativeToolSettingsJson();
            if (json == null || json.isEmpty()) return "";
            JSONArray tools = new JSONObject(json).optJSONArray("tools");
            if (tools == null) return "";
            for (int i = 0; i < tools.length(); i++) {
                JSONObject t = tools.optJSONObject(i);
                if (t != null && name.equals(t.optString("name", ""))) {
                    return t.optString("class", "");
                }
            }
        } catch (Throwable ignored) {}
        return "";
    }

    private static View closeRow(Activity act, final Dialog[] holder) {
        TextView close = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_BADGE_TEXT, false);
        close.setText("Close");
        close.setGravity(Gravity.CENTER);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        close.setLayoutParams(clp);
        close.setPadding(0, UiTheme.dp(act, UiTheme.GAP), 0, 0);
        close.setOnClickListener(v -> {
            if (holder[0] != null) holder[0].dismiss();
        });
        return close;
    }

    private static LinearLayout.LayoutParams gapLp(Activity act) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, ROW_GAP);
        return lp;
    }
}
