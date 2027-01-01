package net.itak.phoneagent;

import android.content.Context;
import android.content.Intent;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import net.itak.phoneagent.runui.RunFacts;
import net.itak.phoneagent.runui.RunSummaryLine;
import net.itak.phoneagent.runui.RunUi;
import net.itak.phoneagent.runui.ThoughtsRow;
import net.itak.phoneagent.runui.ToolCard;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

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
     *  carries groups, else one card per tool event. The full
     *  events stay on the record either way, so a folded group
     *  card is handed the events it covers. */
    public static View toolRows(Context ctx, JSONObject record) {
        if (record == null) return new LinearLayout(ctx);
        JSONArray groups = record.optJSONArray("groups");
        JSONArray events = record.optJSONArray("toolEvents");
        if (groups != null && groups.length() > 0) {
            return toolRows(ctx, groups, events);
        }
        return toolRows(ctx, null, events);
    }

    /** Tool rows from groups ({name, count}) or events
     *  ({name, arguments, result, is_error, proof}); groups win
     *  when both exist. Every row is a ToolCard, so live events
     *  and restored records render identically. The plain tool
     *  titles are read once per render from the tool settings;
     *  when that read fails the cards fall back to raw names. */
    public static View toolRows(Context ctx, JSONArray groups,
                                  JSONArray events) {
        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        Map<String, String> titles = toolTitles(ctx);
        if (groups != null && groups.length() > 0) {
            // Index the events by name first, keeping event
            // order inside each name's list. A group must open
            // the records of the calls it folds, even if the
            // ledger order and the group order disagree, so
            // each group below draws from its own name's list
            // instead of walking one shared positional cursor.
            // A single cursor breaks on the first event of a
            // different name and never advances past it, which
            // starves every later group whose name differs.
            Map<String, List<JSONObject>> byName =
                new HashMap<String, List<JSONObject>>();
            Map<String, Integer> taken =
                new HashMap<String, Integer>();
            if (events != null) {
                for (int i = 0; i < events.length(); i++) {
                    JSONObject e = events.optJSONObject(i);
                    if (e == null) continue;
                    String eventName = e.optString("name", "");
                    List<JSONObject> named = byName.get(eventName);
                    if (named == null) {
                        named = new ArrayList<JSONObject>();
                        byName.put(eventName, named);
                    }
                    named.add(e);
                }
            }
            for (int i = 0; i < groups.length(); i++) {
                JSONObject g = groups.optJSONObject(i);
                if (g == null) continue;
                String name = g.optString("name", "");
                int count = g.optInt("count", 0);
                JSONArray mine = new JSONArray();
                List<JSONObject> named = byName.get(name);
                int start = 0;
                Integer takenCount = taken.get(name);
                if (takenCount != null) {
                    start = takenCount.intValue();
                }
                while (named != null && start < named.size()
                        && mine.length() < count) {
                    mine.put(named.get(start));
                    start++;
                }
                taken.put(name, Integer.valueOf(start));
                View card;
                if (count > 1) {
                    card = ToolCard.fromGroup(ctx, name, count, mine, titles);
                } else if (mine.length() == 1) {
                    card = ToolCard.fromEvent(ctx, mine.optJSONObject(0),
                        titles);
                } else {
                    card = ToolCard.fromGroup(ctx, name,
                        Math.max(count, 1), mine, titles);
                }
                card.setLayoutParams(RunUi.belowGap(ctx));
                col.addView(card);
            }
            return col;
        }
        if (events != null) {
            for (int i = 0; i < events.length(); i++) {
                JSONObject e = events.optJSONObject(i);
                if (e == null) continue;
                View card = ToolCard.fromEvent(ctx, e, titles);
                card.setLayoutParams(RunUi.belowGap(ctx));
                col.addView(card);
            }
        }
        return col;
    }

    /** The tool name to plain title map from the tool settings
     *  JSON, built once per render. Any failure (the native
     *  call, the parse, a missing tools array) leaves the map
     *  empty, and the cards fall back to the raw tool names. */
    private static Map<String, String> toolTitles(Context ctx) {
        Map<String, String> titles = new HashMap<String, String>();
        try {
            String json = Core.nativeToolSettingsJson();
            if (json == null || json.isEmpty()) return titles;
            JSONArray tools = new JSONObject(json).optJSONArray("tools");
            if (tools == null) return titles;
            for (int i = 0; i < tools.length(); i++) {
                JSONObject t = tools.optJSONObject(i);
                if (t == null) continue;
                String name = t.optString("name", "");
                String title = t.optString("title", "");
                if (!name.isEmpty() && !title.isEmpty()) {
                    titles.put(name, title);
                }
            }
        } catch (Throwable t) {
            Core.nativeDiag("run render: tool titles read failed ("
                + t.getClass().getSimpleName() + ")");
        }
        return titles;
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
        String ver = record.optString("verification", "");
        // The step records (0.36.144) outrank the plan and
        // the step counter when they exist: they are the
        // run's own per-step account, so the summary's
        // counts, failure count, and segments all come
        // from them. Records without them keep the plan
        // and counter reading, with plan segments marked
        // done or todo and no failure count shown.
        int failed = 0;
        int[] segments;
        JSONArray stepRecords = record.optJSONArray("stepRecords");
        if (stepRecords != null && stepRecords.length() > 0) {
            // Segments and counts speak of steps, not
            // attempts: a retried step reports once per
            // attempt, and RunFacts collapses the attempts
            // to one segment per step number.
            int[] stepNumbers = new int[stepRecords.length()];
            boolean[] attemptOks = new boolean[stepRecords.length()];
            for (int i = 0; i < stepRecords.length(); i++) {
                JSONObject sr = stepRecords.optJSONObject(i);
                stepNumbers[i] = sr == null
                    ? i + 1 : sr.optInt("step", i + 1);
                attemptOks[i] = sr != null
                    && sr.optBoolean("ok", false);
            }
            segments = RunFacts.collapseSegments(stepNumbers,
                attemptOks);
            total = segments.length;
            done = 0;
            failed = 0;
            for (int seg : segments) {
                if (seg == RunFacts.SEG_DONE) done++;
                if (seg == RunFacts.SEG_FAILED) failed++;
            }
        } else if (plan != null && plan.length() > 0) {
            segments = new int[plan.length()];
            for (int i = 0; i < plan.length(); i++) {
                JSONObject s = plan.optJSONObject(i);
                String proof = s == null ? "open"
                    : s.optString("proof", "open");
                segments[i] = ("proven".equals(proof)
                    || "claimed".equals(proof))
                    ? RunFacts.SEG_DONE : RunFacts.SEG_TODO;
            }
        } else {
            segments = new int[Math.max(0, stepsUsed)];
            for (int i = 0; i < segments.length; i++) {
                segments[i] = RunFacts.SEG_DONE;
            }
        }
        View line = RunSummaryLine.buildSummary(ctx, secs, done, total,
            failed, ver, segments);
        col.addView(line);
        // Tap the line to see the plan steps and the verification
        // text; a run with neither has nothing to expand.
        boolean hasPlan = plan != null && plan.length() > 0;
        boolean hasVer = !ver.trim().isEmpty();
        if (hasPlan || hasVer) {
            final LinearLayout details = new LinearLayout(ctx);
            details.setOrientation(LinearLayout.VERTICAL);
            details.setVisibility(View.GONE);
            if (hasPlan) details.addView(planSteps(ctx, plan));
            if (hasVer) {
                TextView vt = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                vt.setText("Verification: " + ver.trim());
                // When the record carries a checks report
                // (Phase 16, 0.36.125), the verification row
                // opens the Checks screen with that report;
                // the trailing words are the affordance.
                // Without a checks object the row is plain
                // text, exactly as before.
                JSONObject checks = record.optJSONObject("checks");
                if (checks != null) {
                    vt.setText("Verification: " + ver.trim()
                        + " · See findings");
                    final String checksJson = checks.toString();
                    vt.setOnClickListener(new View.OnClickListener() {
                        @Override public void onClick(View v) {
                            Intent intent = new Intent(ctx,
                                ChecksActivity.class);
                            intent.putExtra(
                                ChecksActivity.EXTRA_CHECKS_JSON,
                                checksJson);
                            ctx.startActivity(intent);
                        }
                    });
                }
                details.addView(vt);
            }
            col.addView(details);
            line.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    details.setVisibility(details.getVisibility()
                        == View.GONE ? View.VISIBLE : View.GONE);
                }
            });
        }
        return col;
    }

    /**
     * The interrupted card for a record the startup sweep
     * marked interrupted: a state line, the record's plain
     * interruptedNote, and the last step the run reached.
     * Every text value comes from the record; a missing note
     * falls back to the generic stopped line, and the step
     * line shows only when a step was recorded.
     */
    public static View interruptedCard(Context ctx, JSONObject record) {
        LinearLayout card = RunUi.card(ctx);
        if (record == null) return card;
        TextView state = UiTheme.text(ctx, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        state.setText("Interrupted");
        card.addView(state);
        String note = record.optString("interruptedNote", "");
        if (note.isEmpty()) {
            note = "The app stopped while this run was active.";
        }
        TextView noteView = UiTheme.text(ctx, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        noteView.setText(note);
        noteView.setLayoutParams(RunUi.belowGap(ctx));
        card.addView(noteView);
        int lastStep = record.optInt("lastStep", 0);
        if (lastStep <= 0) lastStep = record.optInt("currentStep", 0);
        if (lastStep > 0) {
            TextView stepView = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            stepView.setText("Last step: step " + lastStep);
            stepView.setLayoutParams(RunUi.belowGap(ctx));
            card.addView(stepView);
        }
        return card;
    }

    /**
     * The Thoughts rows for a record (0.36.144). With step
     * records, one row per step that thought: the door's
     * reported reasoning count when it reported one (exact,
     * no estimate mark), an estimate from the counted
     * reasoning bytes when it did not (marked estimated),
     * and a seconds-only row when neither exists. A record
     * with no step records keeps the older single row: the
     * run's duration and a count estimated from the report
     * text, marked estimated. Null when nothing thought, so
     * callers add nothing.
     */
    public static View thoughtsRow(Context ctx, JSONObject record) {
        if (record == null) return null;
        JSONArray stepRecords = record.optJSONArray("stepRecords");
        if (stepRecords != null && stepRecords.length() > 0) {
            // One row per step: a retried step reports once
            // per attempt, and the last attempt's record
            // stands for the step.
            java.util.LinkedHashMap<Integer, JSONObject> byStep =
                new java.util.LinkedHashMap<Integer, JSONObject>();
            for (int i = 0; i < stepRecords.length(); i++) {
                JSONObject sr = stepRecords.optJSONObject(i);
                if (sr != null) {
                    byStep.put(sr.optInt("step", i + 1), sr);
                }
            }
            LinearLayout col = new LinearLayout(ctx);
            col.setOrientation(LinearLayout.VERTICAL);
            boolean any = false;
            for (JSONObject sr : byStep.values()) {
                if (!sr.optBoolean("thought", false)) {
                    continue;
                }
                any = true;
                long secs = Math.round(
                    sr.optLong("duration_ms", 0) / 1000.0);
                JSONObject usage = sr.optJSONObject("usage");
                long reasoning = usage != null && usage.has("reasoning")
                    ? usage.optLong("reasoning", -1) : -1;
                long reasoningBytes = sr.optLong("reasoning_bytes", 0);
                int kind = RunFacts.thoughtFigureKind(reasoning,
                    reasoningBytes);
                if (kind == RunFacts.FIGURE_NONE) {
                    col.addView(ThoughtsRow.buildBare(ctx, secs));
                } else {
                    long tokens = RunFacts.thoughtTokens(kind, reasoning,
                        reasoningBytes, CHARS_PER_TOKEN_ESTIMATE);
                    col.addView(ThoughtsRow.build(ctx, secs, tokens,
                        kind == RunFacts.FIGURE_ESTIMATED));
                }
            }
            return any ? col : null;
        }
        if (!record.optBoolean("thought", false)) {
            return null;
        }
        long secs = Math.round(record.optLong("durationMs", 0) / 1000.0);
        String text = record.optString("report", "");
        long tokens = text.length() / CHARS_PER_TOKEN_ESTIMATE;
        return ThoughtsRow.build(ctx, secs, tokens, true);
    }
}
