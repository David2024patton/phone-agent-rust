package net.itak.phoneagent;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import net.itak.phoneagent.runui.RunUi;
import net.itak.phoneagent.runui.ThoughtsRow;
import net.itak.phoneagent.runui.VerificationCard;
import net.itak.phoneagent.runui.WorkSummaryCard;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Static builders that render one RunStore record into chat
 * flow views: plan steps with proof ticks, tool rows, the Work
 * summary and Verification cards, and the Thoughts row. Every
 * text value comes from the record; nothing is invented here.
 */
public final class RunRender {
    private RunRender() {}

    private static final int TICK_DP = 18;
    private static final int CHARS_PER_TOKEN_ESTIMATE = 4;

    /**
     * The proof tick: a small drawn circle whose fill names the
     * proof behind a plan step. Open is a ring only, Claimed is
     * a ring with a dot (hollow: accepted on the model's word),
     * and Proven is a filled disc. A tick is filled only when
     * proof exists; claimed never draws as proven.
     */
    private static final class TickView extends View {
        private final String proof;
        TickView(Context ctx, String proof) {
            super(ctx);
            this.proof = proof == null ? "open" : proof;
            int s = UiTheme.dp(ctx, TICK_DP);
            setLayoutParams(new LinearLayout.LayoutParams(s, s));
        }
        @Override protected void onDraw(Canvas canvas) {
            super.onDraw(canvas);
            Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
            p.setColor(UiTheme.COLOR_MUTED);
            float cx = getWidth() / 2f;
            float cy = getHeight() / 2f;
            float outer = Math.min(getWidth(), getHeight()) / 2f - 2f;
            if ("proven".equals(proof)) {
                p.setStyle(Paint.Style.FILL);
                canvas.drawCircle(cx, cy, outer, p);
            } else {
                p.setStyle(Paint.Style.STROKE);
                p.setStrokeWidth(2f);
                canvas.drawCircle(cx, cy, outer, p);
                if ("claimed".equals(proof)) {
                    p.setStyle(Paint.Style.FILL);
                    canvas.drawCircle(cx, cy, outer / 3f, p);
                }
            }
        }
    }

    /** One row per plan step: proof tick plus title. */
    public static View planSteps(Context ctx, JSONArray plan) {
        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        if (plan == null) return col;
        for (int i = 0; i < plan.length(); i++) {
            JSONObject s = plan.optJSONObject(i);
            if (s == null) continue;
            LinearLayout row = new LinearLayout(ctx);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.setGravity(android.view.Gravity.CENTER_VERTICAL);
            row.addView(new TickView(ctx, s.optString("proof", "open")));
            TextView title = UiTheme.text(ctx, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            title.setText(s.optString("title", ""));
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            lp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
            title.setLayoutParams(lp);
            row.addView(title);
            col.addView(row);
        }
        return col;
    }

    /** Tool rows from a record: grouped counts when the record
     *  carries groups, else one row per tool event. */
    public static View toolRows(Context ctx, JSONObject record) {
        if (record == null) return new LinearLayout(ctx);
        JSONArray groups = record.optJSONArray("groups");
        if (groups != null && groups.length() > 0) {
            return toolRows(ctx, groups, null);
        }
        return toolRows(ctx, null, record.optJSONArray("toolEvents"));
    }

    /** Tool rows from groups ({name, count}) or events
     *  ({name, arguments, result}); groups win when both exist. */
    public static View toolRows(Context ctx, JSONArray groups,
                                  JSONArray events) {
        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        if (groups != null && groups.length() > 0) {
            for (int i = 0; i < groups.length(); i++) {
                JSONObject g = groups.optJSONObject(i);
                if (g == null) continue;
                col.addView(toolLine(ctx,
                    g.optString("name", "") + " \u00D7" + g.optInt("count", 0)));
            }
            return col;
        }
        if (events != null) {
            for (int i = 0; i < events.length(); i++) {
                JSONObject e = events.optJSONObject(i);
                if (e == null) continue;
                String name = e.optString("name", "");
                String result = e.optString("result", "");
                col.addView(toolLine(ctx,
                    result.isEmpty() ? name : name + " \u00B7 " + result));
            }
        }
        return col;
    }

    private static View toolLine(Context ctx, String text) {
        LinearLayout card = RunUi.card(ctx);
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(text);
        card.addView(t);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(ctx, UiTheme.GAP);
        card.setLayoutParams(lp);
        return card;
    }

    /**
     * The run cards for a record: the Work summary card built
     * from the record's real duration and step counts (done is
     * the plan's proven plus claimed count when a plan exists,
     * else stepsUsed; total is the plan total or stepsUsed),
     * then the Verification card when the record carries a
     * verification string.
     */
    public static View runCards(Context ctx, JSONObject record) {
        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        if (record == null) return col;
        long secs = Math.round(record.optLong("durationMs", 0) / 1000.0);
        int stepsUsed = record.optInt("stepsUsed", 0);
        JSONArray plan = record.optJSONArray("plan");
        int done = stepsUsed;
        int total = stepsUsed;
        if (plan != null && plan.length() > 0) {
            total = plan.length();
            done = 0;
            for (int i = 0; i < plan.length(); i++) {
                JSONObject s = plan.optJSONObject(i);
                if (s == null) continue;
                String proof = s.optString("proof", "open");
                if ("proven".equals(proof) || "claimed".equals(proof)) done++;
            }
        }
        col.addView(WorkSummaryCard.build(ctx, secs, done, total));
        String verification = record.optString("verification", "");
        if (!verification.isEmpty()) {
            View card = VerificationCard.build(ctx, verification);
            card.setLayoutParams(RunUi.belowGap(ctx));
            col.addView(card);
        }
        return col;
    }

    /**
     * The Thoughts row for a record whose thought flag is set:
     * the run's duration in seconds and an estimated token
     * count from the report text at chars per token, marked
     * estimated through the builder's own flag. Null when the
     * record carries no thought, so callers add nothing.
     */
    public static View thoughtsRow(Context ctx, JSONObject record) {
        if (record == null || !record.optBoolean("thought", false)) {
            return null;
        }
        long secs = Math.round(record.optLong("durationMs", 0) / 1000.0);
        String text = record.optString("report", "");
        long tokens = text.length() / CHARS_PER_TOKEN_ESTIMATE;
        return ThoughtsRow.build(ctx, secs, tokens, true);
    }
}
