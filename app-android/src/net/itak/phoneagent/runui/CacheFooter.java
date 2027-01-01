package net.itak.phoneagent.runui;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import net.itak.phoneagent.CacheUsage;
import net.itak.phoneagent.R;
import net.itak.phoneagent.UiTheme;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * The reply cache pill and its expansion card
 * (0.36.145): the Android half of the cache surface,
 * fed by CacheUsage's pure summary over the run
 * record's per-request usage rows. The pill sits on
 * the reply's stamp row (through ChatLog) and at the
 * head of a finished run's views (through
 * MainActivity); tapping it opens the card under it.
 *
 * The information shape is the original's: the big
 * percent, the served-from-cache line with real
 * counts, one row per request with its bar, and an
 * honest cost line. The dressing is ours and plain:
 * a straight bar, no springs, no wavy line. Nothing
 * renders when the record carries no rows, and no
 * number renders that the door did not report.
 */
public final class CacheFooter {
    private CacheFooter() {}

    // Sizes, in dp.
    private static final int PILL_ICON_DP = 16;
    private static final int PILL_PAD_H_DP = 10;
    private static final int PILL_PAD_V_DP = 4;
    private static final int PILL_TEXT_GAP_DP = 4;
    private static final int ROW_GAP_DP = 4;
    private static final int CARD_GAP_DP = 8;
    private static final int BAR_H_DP = 6;
    private static final int BIG_PERCENT_SP = 30;
    private static final int BIG_LABEL_SP = 22;

    /** The record key the rows ride under. */
    public static final String RECORD_KEY = "usageRows";

    /** The block for a run record, or null when the
     *  record carries no usage rows at all: a run
     *  whose door reported no usage split shows no
     *  cache surface, exactly as a reply with no pill. */
    public static View fromRecord(Context ctx, JSONObject record,
                                  boolean running) {
        if (record == null) return null;
        return fromRows(ctx, record.optJSONArray(RECORD_KEY), running);
    }

    /** The block for stored rows, or null when there
     *  are none or none of them can say anything true. */
    public static View fromRows(Context ctx, JSONArray rowsJson,
                                boolean running) {
        List<CacheUsage.Row> rows = rowsFromJson(rowsJson);
        if (rows.isEmpty()) return null;
        CacheUsage.Summary summary = CacheUsage.summarize(rows);
        if (!summary.pillVisible()) return null;
        return build(ctx, rows, summary, running);
    }

    /** Stored rows into policy rows: counts as stored,
     *  costs present only when the record priced them. */
    public static List<CacheUsage.Row> rowsFromJson(JSONArray rowsJson) {
        List<CacheUsage.Row> rows = new ArrayList<CacheUsage.Row>();
        if (rowsJson == null) return rows;
        for (int i = 0; i < rowsJson.length(); i++) {
            JSONObject o = rowsJson.optJSONObject(i);
            if (o == null) continue;
            Double readCost = o.has("cache_read_cost")
                ? o.optDouble("cache_read_cost", 0) : null;
            Double inputCost = o.has("input_cost")
                ? o.optDouble("input_cost", 0) : null;
            rows.add(new CacheUsage.Row(
                o.optLong("input", 0),
                o.optLong("cached", 0),
                o.optLong("cache_write", 0),
                o.optBoolean("reported", false),
                readCost, inputCost));
        }
        return rows;
    }

    private static View build(Context ctx,
                              final List<CacheUsage.Row> rows,
                              final CacheUsage.Summary summary,
                              final boolean running) {
        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams colLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        int gap = UiTheme.dp(ctx, ROW_GAP_DP);
        colLp.setMargins(0, gap, 0, gap);
        col.setLayoutParams(colLp);

        final LinearLayout card = card(ctx, rows, summary, running);
        card.setVisibility(View.GONE);

        LinearLayout pill = pill(ctx, rows, summary, running);
        pill.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                card.setVisibility(card.getVisibility() == View.GONE
                    ? View.VISIBLE : View.GONE);
            }
        });
        col.addView(pill);
        col.addView(card);
        return col;
    }

    /** The pill: the summary label, or the last
     *  completed request's own label while the record
     *  stands running, with the expand chevron. */
    private static LinearLayout pill(Context ctx, List<CacheUsage.Row> rows,
                                     CacheUsage.Summary summary,
                                     boolean running) {
        LinearLayout pill = new LinearLayout(ctx);
        pill.setOrientation(LinearLayout.HORIZONTAL);
        pill.setGravity(Gravity.CENTER_VERTICAL);
        pill.setBackground(UiTheme.pill(ctx, UiTheme.COLOR_SURFACE));
        pill.setPadding(UiTheme.dp(ctx, PILL_PAD_H_DP),
            UiTheme.dp(ctx, PILL_PAD_V_DP),
            UiTheme.dp(ctx, PILL_PAD_H_DP),
            UiTheme.dp(ctx, PILL_PAD_V_DP));
        pill.addView(UiTheme.iconView(ctx, R.drawable.ic_archive,
            PILL_ICON_DP, UiTheme.COLOR_MUTED));
        TextView value = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        value.setText(running
            ? CacheUsage.runningPillLabel(rows) : summary.label());
        LinearLayout.LayoutParams vlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        vlp.leftMargin = UiTheme.dp(ctx, PILL_TEXT_GAP_DP);
        value.setLayoutParams(vlp);
        pill.addView(value);
        pill.addView(RunUi.chevron(ctx));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        pill.setLayoutParams(lp);
        return pill;
    }

    /** The expansion card: the big figure, the served
     *  line, the summary bar, the cost line with its
     *  note, and the per-request rows. */
    private static LinearLayout card(Context ctx, List<CacheUsage.Row> rows,
                                     CacheUsage.Summary summary,
                                     boolean running) {
        LinearLayout card = RunUi.card(ctx);
        LinearLayout.LayoutParams cardLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        cardLp.topMargin = UiTheme.dp(ctx, CARD_GAP_DP);
        card.setLayoutParams(cardLp);

        if (summary.hasRate()) {
            TextView big = UiTheme.text(ctx, BIG_PERCENT_SP,
                UiTheme.COLOR_TEXT, true);
            big.setText(CacheUsage.cachePercentage(
                summary.cachedTokens, summary.inputTokens) + "%");
            card.addView(big);
            TextView served = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            served.setText(CacheUsage.grouped(summary.cachedTokens)
                + CacheUsage.SERVED_MIDDLE
                + CacheUsage.grouped(summary.inputTokens)
                + CacheUsage.SERVED_END);
            card.addView(served);
            card.addView(bar(ctx, summary.inputTokens > 0
                ? (float) summary.cachedTokens / (float) summary.inputTokens
                : 0f));
        } else {
            TextView big = UiTheme.text(ctx, BIG_LABEL_SP,
                UiTheme.COLOR_TEXT, true);
            big.setText(summary.label());
            card.addView(big);
        }

        if (running && !rows.isEmpty()) {
            TextView last = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            last.setText(CacheUsage.LABEL_LAST_COMPLETED_REQUEST + " · "
                + CacheUsage.rowLabel(rows.get(rows.size() - 1)));
            card.addView(spaced(ctx, last));
        }

        boolean hit = summary.hit();
        Double cost = hit ? summary.readCost : summary.inputCost;
        TextView costLine = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        costLine.setText((hit ? CacheUsage.LABEL_COST_HIT
                : CacheUsage.LABEL_COST_INPUT) + ": "
            + (cost == null ? CacheUsage.LABEL_UNAVAILABLE
                : CacheUsage.EST_PREFIX + CacheUsage.formatMoney(cost)));
        card.addView(spaced(ctx, costLine));
        TextView note = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        note.setText(hit ? CacheUsage.NOTE_HIT : CacheUsage.NOTE_MISS);
        card.addView(note);

        if (summary.unknown > 0) {
            TextView unknown = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
                UiTheme.COLOR_MUTED, false);
            unknown.setText(summary.unknown + CacheUsage.UNKNOWN_SUFFIX);
            card.addView(unknown);
        }

        if (rows.size() > 1) {
            for (int i = 0; i < rows.size(); i++) {
                card.addView(requestRow(ctx, i + 1, rows.get(i)));
            }
        }
        return card;
    }

    /** One request's row: its number, its cached count
     *  or the plain unavailable, and its bar when the
     *  row reported usable counts. */
    private static View requestRow(Context ctx, int number,
                                   CacheUsage.Row row) {
        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams colLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        colLp.topMargin = UiTheme.dp(ctx, CARD_GAP_DP);
        col.setLayoutParams(colLp);
        LinearLayout line = new LinearLayout(ctx);
        line.setOrientation(LinearLayout.HORIZONTAL);
        TextView name = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, true);
        name.setText(CacheUsage.REQUEST_PREFIX + number);
        line.addView(name);
        TextView value = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        value.setText(CacheUsage.rowValid(row)
            ? CacheUsage.grouped(row.cached) + CacheUsage.CACHED_SUFFIX
            : CacheUsage.LABEL_UNAVAILABLE);
        LinearLayout.LayoutParams vlp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        vlp.leftMargin = UiTheme.dp(ctx, PILL_TEXT_GAP_DP);
        value.setLayoutParams(vlp);
        value.setGravity(Gravity.END);
        line.addView(value);
        col.addView(line);
        if (CacheUsage.rowValid(row)) {
            col.addView(bar(ctx, CacheUsage.rowShare(row)));
        }
        return col;
    }

    /** A plain straight bar: the cached share filled
     *  over the track, no animation dressing. */
    private static View bar(Context ctx, float share) {
        float clamped = share < 0f ? 0f : (share > 1f ? 1f : share);
        LinearLayout track = new LinearLayout(ctx);
        track.setOrientation(LinearLayout.HORIZONTAL);
        track.setBackground(UiTheme.rounded(ctx, UiTheme.COLOR_EDGE,
            BAR_H_DP));
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(ctx, BAR_H_DP));
        tlp.topMargin = UiTheme.dp(ctx, ROW_GAP_DP);
        track.setLayoutParams(tlp);
        if (clamped > 0f) {
            View fill = new View(ctx);
            fill.setBackground(UiTheme.rounded(ctx, RunUi.COLOR_SEG_DONE,
                BAR_H_DP));
            fill.setLayoutParams(new LinearLayout.LayoutParams(
                0, LinearLayout.LayoutParams.MATCH_PARENT, clamped));
            track.addView(fill);
        }
        if (clamped < 1f) {
            View rest = new View(ctx);
            rest.setLayoutParams(new LinearLayout.LayoutParams(
                0, LinearLayout.LayoutParams.MATCH_PARENT, 1f - clamped));
            track.addView(rest);
        }
        return track;
    }

    /** A line with the card's inner top spacing. */
    private static View spaced(Context ctx, TextView line) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(ctx, CARD_GAP_DP);
        line.setLayoutParams(lp);
        return line;
    }
}
