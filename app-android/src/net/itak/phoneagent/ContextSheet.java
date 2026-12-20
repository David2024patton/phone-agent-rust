package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.List;
import java.util.Locale;

/**
 * The one context surface: "Context & limits", a tabbed bottom
 * sheet (Usage / Context / Limits / Recovery) in the reference
 * shape from docs/drift/01-context.md. Every number here is an
 * estimate from text length at about 4 characters per token, the
 * reference's own honesty pattern: the local engine reports no
 * token count of its own. The window is LocalProvider.CTX_TOKENS,
 * the one loaded value. Tool definitions, System Prompt, and Meta
 * Context are a true 0 today because ChatRunner sends only the
 * user text to the engine. Only the Usage tab's contents are
 * verified against a reference capture; the Context and Recovery
 * tabs carry honest labeled slot content until the provider
 * phases land, and Limits carries our real limit numbers.
 */
public final class ContextSheet {
    private ContextSheet() {}

    public static final String TITLE = "Context & limits";

    // The reference estimation divisor: about 4 characters per token.
    public static final int CHARS_PER_TOKEN = 4;

    private static final int TAB_USAGE = 0;
    private static final int TAB_CONTEXT = 1;
    private static final int TAB_LIMITS = 2;
    private static final int TAB_RECOVERY = 3;

    private static final String[] TAB_LABELS = {
        "Usage", "Context", "Limits", "Recovery",
    };
    private static final int[] TAB_ICONS = {
        R.drawable.ic_context, R.drawable.ic_pin,
        R.drawable.ic_gauge, R.drawable.ic_clock,
    };

    private static final int RING_DP = 96;
    private static final int DOT_DP = 10;
    private static final int BAR_H_DP = 14;
    private static final float BODY_H_FRACTION = 0.52f;

    /** Estimated tokens in the newest stored thread's messages. */
    public static int estimatedUsedTokens(Context ctx) {
        return estimateTokens(messageChars(ctx, null));
    }

    public static int estimateTokens(long chars) {
        return (int) ((chars + CHARS_PER_TOKEN - 1) / CHARS_PER_TOKEN);
    }

    /** Compact window style: 4096 reads "4K", smaller stays plain. */
    public static String compact(int tokens) {
        if (tokens >= 1024) return (tokens / 1024) + "K";
        return String.valueOf(tokens);
    }

    public static void show(final Activity act) {
        final int window = LocalProvider.CTX_TOKENS;
        final long msgChars = messageChars(act, null);
        final long userChars = messageChars(act, ChatRunner.ROLE_USER);
        final int used = estimateTokens(msgChars);
        final int free = Math.max(0, window - used);

        LinearLayout content = new LinearLayout(act);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_CARD);
        content.setPadding(pad, 0, pad, pad);

        TextView title = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(TITLE);
        content.addView(title);

        final LinearLayout body = new LinearLayout(act);
        body.setOrientation(LinearLayout.VERTICAL);
        ScrollView scroll = new ScrollView(act);
        scroll.addView(body);
        int bodyH = (int) (act.getResources().getDisplayMetrics().heightPixels
            * BODY_H_FRACTION);
        LinearLayout.LayoutParams scrollLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, bodyH);
        scrollLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        scroll.setLayoutParams(scrollLp);

        final LinearLayout tabRow = new LinearLayout(act);
        tabRow.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams tabRowLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        tabRowLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        tabRow.setLayoutParams(tabRowLp);
        content.addView(tabRow);
        content.addView(scroll);

        final Dialog[] box = new Dialog[1];
        TextView closeBtn = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_BADGE_TEXT, true);
        closeBtn.setText("Close");
        closeBtn.setGravity(Gravity.CENTER);
        closeBtn.setBackground(UiTheme.pill(act, UiTheme.COLOR_BADGE_BG));
        int cv = UiTheme.dp(act, 14);
        closeBtn.setPadding(0, cv, 0, cv);
        LinearLayout.LayoutParams closeLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        closeLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        closeBtn.setLayoutParams(closeLp);
        closeBtn.setOnClickListener(v -> {
            if (box[0] != null) box[0].dismiss();
        });
        content.addView(closeBtn);

        final int[] selected = {TAB_USAGE};
        // A tab tap sets the selection inside buildTabs, then this
        // rebuilds the tab row (new selected style) and the body.
        final Runnable[] rebuild = new Runnable[1];
        rebuild[0] = () -> {
            buildTabs(act, tabRow, selected, rebuild[0]);
            selectTab(act, body, selected[0], window, used, free, userChars);
        };
        rebuild[0].run();

        box[0] = SheetUi.bottomSheet(act, content);
    }

    // ---- Data ----------------------------------------------------

    /**
     * Total characters of the newest stored thread's message texts,
     * or of one role only when role is non-null. The open chat is
     * saved on every turn, so the newest stored thread is the
     * current one. Returns 0 when nothing is stored yet.
     */
    private static long messageChars(Context ctx, String role) {
        try {
            List<ChatStore.ThreadData> threads = ChatStore.list(ctx);
            if (threads.isEmpty() || threads.get(0).id == null) return 0;
            ChatStore.ThreadData t = ChatStore.load(ctx, threads.get(0).id);
            if (t == null) return 0;
            long chars = 0;
            for (ChatStore.Msg m : t.messages) {
                if (m.text == null) continue;
                if (role != null && !role.equals(m.role)) continue;
                chars += m.text.length();
            }
            return chars;
        } catch (Throwable t) {
            Core.nativeDiag("context sheet thread read failed: " + t);
            return 0;
        }
    }

    // ---- Tabs ------------------------------------------------------

    private static void buildTabs(Activity act, LinearLayout tabRow,
                                  final int[] selected, final Runnable onPick) {
        tabRow.removeAllViews();
        for (int i = 0; i < TAB_LABELS.length; i++) {
            final int tab = i;
            boolean isSel = tab == selected[0];
            LinearLayout cell = new LinearLayout(act);
            cell.setOrientation(LinearLayout.VERTICAL);
            cell.setGravity(Gravity.CENTER);
            cell.setBackground(isSel
                ? UiTheme.pill(act, UiTheme.COLOR_SELECT_SLATE)
                : UiTheme.pill(act, UiTheme.COLOR_SURFACE));
            int v = UiTheme.dp(act, 8);
            cell.setPadding(0, v, 0, v);
            cell.addView(UiTheme.iconView(act, TAB_ICONS[tab],
                UiTheme.ICON_GLYPH,
                isSel ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_MUTED));
            TextView label = UiTheme.text(act, UiTheme.TEXT_CHIP,
                isSel ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_MUTED, isSel);
            label.setText(TAB_LABELS[tab]);
            label.setGravity(Gravity.CENTER);
            cell.addView(label);
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            if (tab > 0) lp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
            cell.setLayoutParams(lp);
            cell.setOnClickListener(vw -> {
                selected[0] = tab;
                onPick.run();
            });
            tabRow.addView(cell);
        }
    }

    private static void selectTab(Activity act, LinearLayout body, int tab,
                                  int window, int used, int free,
                                  long userChars) {
        body.removeAllViews();
        switch (tab) {
            case TAB_CONTEXT:
                body.addView(slotCard(act, "Context",
                    "What the model receives, section by section, arrives "
                    + "with the provider phases. Today the local engine "
                    + "receives only your message text: no tool "
                    + "definitions, no system prompt, and no meta context "
                    + "are sent, which is why those rows read 0 on the "
                    + "Usage tab."));
                break;
            case TAB_LIMITS:
                buildLimits(act, body, window);
                break;
            case TAB_RECOVERY:
                body.addView(slotCard(act, "Recovery",
                    "Recovery arrives with the provider phases. There is "
                    + "no context recovery record in this build yet: if "
                    + "a chat is closed, its stored messages stay on this "
                    + "phone and the context is rebuilt from them."));
                break;
            case TAB_USAGE:
            default:
                buildUsage(act, body, window, used, free, userChars);
                break;
        }
    }

    private static View slotCard(Activity act, String heading, String text) {
        LinearLayout card = UiTheme.rowCard(act);
        TextView h = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        h.setText(heading);
        card.addView(h);
        TextView t = UiTheme.text(act, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        t.setText(text);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        t.setLayoutParams(lp);
        card.addView(t);
        return card;
    }

    // ---- Usage tab -------------------------------------------------

    private static void buildUsage(Activity act, LinearLayout body, int window,
                                   int used, int free, long userChars) {
        // Ring card: percent ring left, summary right.
        LinearLayout ringCard = UiTheme.rowCard(act);
        ringCard.setOrientation(LinearLayout.HORIZONTAL);
        ringCard.setGravity(Gravity.CENTER_VERTICAL);

        FrameLayout ringWrap = new FrameLayout(act);
        int ringPx = UiTheme.dp(act, RING_DP);
        ringWrap.setLayoutParams(new LinearLayout.LayoutParams(ringPx, ringPx));
        float pct = window > 0 ? (float) used / (float) window : 0f;
        ringWrap.addView(new RingView(act, pct));
        LinearLayout center = new LinearLayout(act);
        center.setOrientation(LinearLayout.VERTICAL);
        center.setGravity(Gravity.CENTER);
        center.setLayoutParams(new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            FrameLayout.LayoutParams.MATCH_PARENT));
        TextView pctText = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        pctText.setText((window > 0 ? used * 100 / window : 0) + "%");
        pctText.setGravity(Gravity.CENTER);
        center.addView(pctText);
        TextView usedWord = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        usedWord.setText("used");
        usedWord.setGravity(Gravity.CENTER);
        center.addView(usedWord);
        ringWrap.addView(center);
        ringCard.addView(ringWrap);

        LinearLayout summary = new LinearLayout(act);
        summary.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams sumLp = new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        sumLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        summary.setLayoutParams(sumLp);
        TextView cw = UiTheme.text(act, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        cw.setText("Context Window");
        summary.addView(cw);
        TextView counts = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        counts.setText(used + " / " + compact(window));
        summary.addView(counts);
        TextView pill = UiTheme.badge(act, compact(free) + " free");
        LinearLayout.LayoutParams pillLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        pillLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        pill.setLayoutParams(pillLp);
        summary.addView(pill);
        ringCard.addView(summary);
        body.addView(ringCard);

        // What fills the context: stacked bar, five rows, note.
        LinearLayout fillCard = UiTheme.rowCard(act);
        LinearLayout.LayoutParams fillLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        fillLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        fillCard.setLayoutParams(fillLp);
        TextView heading = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        heading.setText("What fills the context");
        fillCard.addView(heading);

        int[] values = {used, 0, 0, 0, free};
        int[] dots = {
            UiTheme.COLOR_DOT_MESSAGES, UiTheme.COLOR_DOT_TOOLS,
            UiTheme.COLOR_DOT_SYSTEM, UiTheme.COLOR_DOT_META,
            UiTheme.COLOR_DOT_FREE,
        };
        String[] labels = {
            "Messages", "Tool definitions", "System Prompt",
            "Meta Context", "Free space",
        };
        fillCard.addView(stackedBar(act, values, dots, window));

        for (int i = 0; i < labels.length; i++) {
            fillCard.addView(breakdownRow(act, dots[i], labels[i],
                i == labels.length - 1 ? compact(values[i])
                    : String.valueOf(values[i]),
                percent1(values[i], window)));
        }

        TextView note = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        note.setText("Estimated from text length, about 4 characters per "
            + "token. The local engine does not report its own count, so "
            + "the session figures below are the same estimate.");
        LinearLayout.LayoutParams noteLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        noteLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        note.setLayoutParams(noteLp);
        fillCard.addView(note);
        body.addView(fillCard);

        // Session Tokens: estimates from the same text, value over label.
        TextView sessionHeading = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        sessionHeading.setText("Session Tokens");
        LinearLayout.LayoutParams shLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        shLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        sessionHeading.setLayoutParams(shLp);
        body.addView(sessionHeading);

        LinearLayout cards = new LinearLayout(act);
        cards.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams cardsLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        cardsLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        cards.setLayoutParams(cardsLp);
        cards.addView(valueCard(act,
            String.valueOf(estimateTokens(userChars)),
            "Fresh input tokens", true));
        cards.addView(valueCard(act, "0", "Cached tokens (hits)", false));
        body.addView(cards);

        TextView cacheNote = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        cacheNote.setText("The local engine has no prompt cache reporting, "
            + "so no cached token hits are recorded.");
        LinearLayout.LayoutParams cnLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        cnLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        cacheNote.setLayoutParams(cnLp);
        body.addView(cacheNote);
    }

    private static View stackedBar(Activity act, int[] values, int[] colors,
                                   int window) {
        LinearLayout bar = new LinearLayout(act);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setBackground(UiTheme.rounded(act, colors[colors.length - 1],
            BAR_H_DP / 2));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, UiTheme.dp(act, BAR_H_DP));
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        lp.bottomMargin = UiTheme.dp(act, UiTheme.GAP);
        bar.setLayoutParams(lp);
        bar.setClipToOutline(true);
        for (int i = 0; i < values.length - 1; i++) {
            if (values[i] <= 0 || window <= 0) continue;
            View seg = new View(act);
            seg.setBackgroundColor(colors[i]);
            seg.setLayoutParams(new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.MATCH_PARENT,
                (float) values[i]));
            bar.addView(seg);
        }
        View freeSeg = new View(act);
        freeSeg.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.MATCH_PARENT,
            (float) Math.max(1, values[values.length - 1])));
        bar.addView(freeSeg);
        return bar;
    }

    private static View breakdownRow(Activity act, int dotColor, String label,
                                     String count, String percent) {
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        int v = UiTheme.dp(act, 6);
        row.setPadding(0, v, 0, v);
        View dot = new View(act);
        int d = UiTheme.dp(act, DOT_DP);
        dot.setBackground(UiTheme.pill(act, dotColor));
        LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(d, d);
        dlp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
        dot.setLayoutParams(dlp);
        row.addView(dot);
        TextView l = UiTheme.text(act, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        l.setText(label);
        l.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(l);
        TextView c = UiTheme.text(act, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        c.setText(count);
        row.addView(c);
        TextView p = UiTheme.text(act, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        p.setText(percent);
        LinearLayout.LayoutParams plp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, 52), LinearLayout.LayoutParams.WRAP_CONTENT);
        plp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        p.setLayoutParams(plp);
        p.setGravity(Gravity.RIGHT);
        row.addView(p);
        return row;
    }

    private static View valueCard(Activity act, String value, String label,
                                  boolean first) {
        LinearLayout card = UiTheme.rowCard(act);
        TextView v = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        v.setText(value);
        card.addView(v);
        TextView l = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        l.setText(label);
        card.addView(l);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        if (!first) lp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        card.setLayoutParams(lp);
        return card;
    }

    // ---- Limits tab --------------------------------------------------

    private static void buildLimits(Activity act, LinearLayout body,
                                    int window) {
        LinearLayout cards = new LinearLayout(act);
        cards.setOrientation(LinearLayout.HORIZONTAL);
        cards.addView(valueCard(act, compact(window),
            "Context window (" + window + " tokens)", true));
        cards.addView(valueCard(act, String.valueOf(Core.nativeMaxTokens()),
            "Longest reply (tokens)", false));
        body.addView(cards);
        TextView note = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        note.setText("These are the real limits the local engine is loaded "
            + "with: the context window from the core settings and the "
            + "longest single reply the engine will generate.");
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        note.setLayoutParams(lp);
        body.addView(note);
    }

    private static String percent1(int value, int window) {
        if (window <= 0) return "0.0%";
        return String.format(Locale.US, "%.1f%%", value * 100.0 / window);
    }

    /** A stroked circle with an accent arc for the used share. */
    private static final class RingView extends View {
        private final float fraction;
        private final Paint track = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Paint arc = new Paint(Paint.ANTI_ALIAS_FLAG);

        RingView(Context ctx, float fraction) {
            super(ctx);
            this.fraction = Math.max(0f, Math.min(1f, fraction));
            track.setStyle(Paint.Style.STROKE);
            track.setColor(UiTheme.COLOR_EDGE);
            arc.setStyle(Paint.Style.STROKE);
            arc.setColor(UiTheme.COLOR_ACCENT);
            arc.setStrokeCap(Paint.Cap.ROUND);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            float stroke = UiTheme.dp(getContext(), 8);
            track.setStrokeWidth(stroke);
            arc.setStrokeWidth(stroke);
            float half = stroke / 2f + 2f;
            android.graphics.RectF oval = new android.graphics.RectF(
                half, half, getWidth() - half, getHeight() - half);
            canvas.drawArc(oval, 0f, 360f, false, track);
            if (fraction > 0f) {
                canvas.drawArc(oval, -90f, fraction * 360f, false, arc);
            }
        }
    }
}
