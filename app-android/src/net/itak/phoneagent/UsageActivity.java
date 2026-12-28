package net.itak.phoneagent;

import android.app.Activity;
import android.os.Bundle;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.List;
import java.util.Locale;
import java.util.TimeZone;

/**
 * The Usage and stats screen (KG44), behind the
 * Settings Usage row. The shape is the original's:
 * a period picker (Today, 1 week, 1 month, Lifetime),
 * a hero card with total tokens, sessions, turns, and
 * the estimated cost, a token and activity breakdown,
 * a by-model list, and a how-usage-is-counted card.
 *
 * Every figure comes from records the app already
 * keeps, aggregated by core/30-usage-stats through
 * Core.nativeUsageStatsJson: thread records give
 * sessions, turns, messages, and each thread's
 * provider and model; run records give agent runs,
 * steps, run time, and the task budget's spent tokens
 * and estimated cost. This screen keeps no store of
 * its own.
 *
 * Figures our records do not carry are shown as
 * unavailable, never as zeroes dressed as data: the
 * input and output token split, cached tokens and
 * the cache hit rate, provider request counts for
 * plain chats, and AI code change line counts. The
 * counting card names each gap in plain words.
 * Nothing about this screen leaves the device; the
 * telemetry pulses carry event names only, never
 * figures.
 */
public class UsageActivity extends Activity {

    private static final String[] PERIOD_KEYS = {
        "today", "week", "month", "lifetime"};
    private static final String[] PERIOD_LABELS = {
        "Today", "1 week", "1 month", "Lifetime"};

    private LinearLayout body;
    private String period = "week";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        try { Core.nativePulse("usage_stats_opened"); }
        catch (Throwable ignored) {}

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        root.addView(BackBar.build(this, "Usage",
            UiTheme.COLOR_TEXT));

        ScrollView scroll = new ScrollView(this);
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f);
        slp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        scroll.setLayoutParams(slp);
        body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(body);
        root.addView(scroll);
        setContentView(root);
        rebuild();
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (body != null) rebuild();
    }

    private LinearLayout.LayoutParams gapLp() {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        return lp;
    }

    private void rebuild() {
        body.removeAllViews();
        body.addView(periodRow());
        JSONObject report = aggregate(period);
        if (report == null) {
            body.addView(noteCard(
                "The usage figures could not be read."), gapLp());
            return;
        }
        if (!report.optBoolean("hasData", false)) {
            body.addView(noteCard(
                "No activity in this period yet. Chats and "
                + "agent runs you make will show up here, "
                + "counted from the records the app already "
                + "keeps."), gapLp());
            body.addView(gapsCard(report), gapLp());
            return;
        }
        body.addView(heroCard(report), gapLp());
        body.addView(breakdownCard(report), gapLp());
        body.addView(modelsCard(report), gapLp());
        body.addView(gapsCard(report), gapLp());
    }

    private View periodRow() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        for (int i = 0; i < PERIOD_KEYS.length; i++) {
            final String key = PERIOD_KEYS[i];
            TextView chip = UiTheme.text(this, UiTheme.TEXT_SMALL,
                key.equals(period) ? UiTheme.COLOR_TEXT
                    : UiTheme.COLOR_MUTED, key.equals(period));
            chip.setText(PERIOD_LABELS[i]);
            chip.setBackground(UiTheme.rounded(this,
                key.equals(period) ? UiTheme.COLOR_SURFACE
                    : UiTheme.COLOR_BG, UiTheme.RADIUS_CARD));
            int p = UiTheme.dp(this, 10);
            chip.setPadding(p, p, p, p);
            LinearLayout.LayoutParams lp =
                new LinearLayout.LayoutParams(0,
                    LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            lp.leftMargin = i == 0 ? 0 : UiTheme.dp(this, UiTheme.GAP);
            chip.setLayoutParams(lp);
            chip.setGravity(android.view.Gravity.CENTER);
            chip.setOnClickListener(v -> {
                if (!key.equals(period)) {
                    period = key;
                    try { Core.nativePulse("usage_stats_period"); }
                    catch (Throwable ignored) {}
                    rebuild();
                }
            });
            row.addView(chip);
        }
        return row;
    }

    /** Gather the records and aggregate one period.
     *  Thread message text never leaves the store: only
     *  each message's role and timestamp are passed. */
    private JSONObject aggregate(String periodKey) {
        try {
            JSONObject doc = new JSONObject();
            doc.put("nowMs", System.currentTimeMillis());
            doc.put("tzOffsetMinutes",
                TimeZone.getDefault().getOffset(
                    System.currentTimeMillis()) / 60000);
            doc.put("period", periodKey);
            JSONArray threads = new JSONArray();
            collectThreads(threads, ChatStore.list(this));
            collectThreads(threads, ChatStore.listArchived(this));
            doc.put("threads", threads);
            doc.put("records", RunStore.allRecords(this));
            String out = Core.nativeUsageStatsJson(doc.toString());
            return out == null ? null : new JSONObject(out);
        } catch (Exception e) {
            try {
                Core.nativeDiag("usage screen: aggregate failed ("
                    + e.getClass().getSimpleName() + ")");
            } catch (Throwable ignored) {}
            return null;
        }
    }

    private void collectThreads(JSONArray out,
                                List<ChatStore.ThreadData> summaries) {
        for (ChatStore.ThreadData s : summaries) {
            try {
                ChatStore.ThreadData full = ChatStore.load(this, s.id);
                if (full == null) continue;
                JSONObject t = new JSONObject();
                t.put("id", full.id);
                t.put("providerId",
                    full.providerId == null ? "" : full.providerId);
                t.put("modelId",
                    full.modelId == null ? "" : full.modelId);
                t.put("modelFile",
                    full.modelFile == null ? "" : full.modelFile);
                t.put("createdMs", full.createdMs);
                t.put("updatedMs", full.updatedMs);
                JSONArray msgs = new JSONArray();
                for (ChatStore.Msg m : full.messages) {
                    JSONObject mo = new JSONObject();
                    mo.put("role", m.role);
                    mo.put("tsMs", m.tsMs);
                    msgs.put(mo);
                }
                t.put("messages", msgs);
                out.put(t);
            } catch (Exception e) {
                try {
                    Core.nativeDiag("usage screen: thread read failed ("
                        + e.getClass().getSimpleName() + ")");
                } catch (Throwable ignored) {}
            }
        }
    }

    private View heroCard(JSONObject report) {
        LinearLayout card = UiTheme.rowCard(this);
        TextView head = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        head.setText("Model activity");
        card.addView(head);
        TextView big = UiTheme.text(this, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        big.setText(report.optBoolean("tokensKnown", false)
            ? compact(report.optLong("tokens", 0)) + " tokens"
            : "Tokens unavailable");
        card.addView(big);
        TextView sub = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText(report.optLong("turns", 0) + " turns in "
            + report.optLong("sessions", 0) + " sessions, "
            + report.optLong("runs", 0) + " agent runs");
        card.addView(sub);
        TextView cost = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        cost.setText("Estimated cost: "
            + (report.optBoolean("costKnown", false)
                ? String.format(Locale.US, "$%.2f",
                    report.optDouble("costUsd", 0.0))
                : "Unavailable"));
        card.addView(cost);
        TextView cache = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        cache.setText("Cache hit rate: Unavailable");
        card.addView(cache);
        if (!report.optBoolean("tokensKnown", false)) {
            TextView note = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            note.setText("Token totals come from agent run "
                + "records. Plain chats record no usage, so "
                + "no total is shown rather than a made up one.");
            card.addView(note);
        }
        return card;
    }

    private View breakdownCard(JSONObject report) {
        LinearLayout card = UiTheme.rowCard(this);
        TextView head = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        head.setText("Activity breakdown");
        card.addView(head);
        card.addView(line("Messages",
            compact(report.optLong("messages", 0))));
        card.addView(line("Turns",
            compact(report.optLong("turns", 0))));
        card.addView(line("Agent runs",
            compact(report.optLong("runs", 0))));
        card.addView(line("Steps",
            compact(report.optLong("steps", 0))));
        card.addView(line("Run time",
            duration(report.optLong("runTimeMs", 0))));
        card.addView(line("Total tokens",
            report.optBoolean("tokensKnown", false)
                ? compact(report.optLong("tokens", 0))
                : "Unavailable"));
        TextView split = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        split.setText("The input and output split is "
            + "unavailable: run records carry one combined "
            + "token total.");
        card.addView(split);
        return card;
    }

    private View modelsCard(JSONObject report) {
        LinearLayout card = UiTheme.rowCard(this);
        TextView head = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        head.setText("By model");
        card.addView(head);
        JSONArray models = report.optJSONArray("models");
        if (models == null || models.length() == 0) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            none.setText("No dated model activity in this period.");
            card.addView(none);
            return card;
        }
        for (int i = 0; i < models.length(); i++) {
            JSONObject m = models.optJSONObject(i);
            if (m == null) continue;
            TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, true);
            name.setText(m.optString("model", ""));
            card.addView(name);
            TextView facts = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            facts.setText(m.optString("provider", "") + ", "
                + m.optLong("turns", 0) + " turns, "
                + m.optLong("runs", 0) + " runs, "
                + (m.optBoolean("tokensKnown", false)
                    ? compact(m.optLong("tokens", 0)) + " tokens, "
                        + String.format(Locale.US, "about $%.2f",
                            m.optDouble("costUsd", 0.0))
                    : "tokens unavailable"));
            card.addView(facts);
        }
        long omitted = report.optLong("modelsOmitted", 0);
        if (omitted > 0) {
            TextView more = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            more.setText("And " + omitted + " more models, "
                + "counted in the totals above.");
            card.addView(more);
        }
        TextView note = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        note.setText("A run's tokens are counted under its "
            + "chat's current provider and model.");
        card.addView(note);
        return card;
    }

    private View gapsCard(JSONObject report) {
        LinearLayout card = UiTheme.rowCard(this);
        TextView head = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        head.setText("How usage is counted");
        card.addView(head);
        TextView base = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        base.setText("Sessions, turns, and messages are "
            + "counted from chat records by their own dates. "
            + "Tokens and cost are counted from agent run "
            + "records by the run's start. Today uses your "
            + "device's calendar day.");
        card.addView(base);
        JSONArray gaps = report.optJSONArray("gaps");
        if (gaps != null) {
            for (int i = 0; i < gaps.length(); i++) {
                String g = gaps.optString(i, "");
                if (g.isEmpty()) continue;
                TextView line = UiTheme.text(this,
                    UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
                line.setText(g);
                card.addView(line);
            }
        }
        return card;
    }

    private View noteCard(String text) {
        LinearLayout card = UiTheme.rowCard(this);
        TextView t = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(text);
        card.addView(t);
        return card;
    }

    private View line(String label, String value) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(label + ": " + value);
        return t;
    }

    /** Compact counts in the original's shape: 950,
     *  12.3K, 1.2M. */
    static String compact(long n) {
        if (n < 1000) return String.valueOf(n);
        if (n < 1_000_000) {
            return String.format(Locale.US, "%.1fK", n / 1000.0);
        }
        return String.format(Locale.US, "%.1fM", n / 1_000_000.0);
    }

    static String duration(long ms) {
        long seconds = ms / 1000;
        if (seconds < 60) return seconds + "s";
        if (seconds < 3600) return (seconds / 60) + "m "
            + (seconds % 60) + "s";
        return (seconds / 3600) + "h " + ((seconds % 3600) / 60) + "m";
    }
}
