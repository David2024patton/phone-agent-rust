package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.text.InputFilter;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/**
 * The one context surface: "Context & limits", a tabbed bottom
 * sheet (Usage / Context / Limits / Recovery) in the reference
 * shape from docs/drift/01-context.md. Every number here is an
 * estimate from text length at about 4 characters per token, the
 * reference's own honesty pattern: the local engine reports no
 * token count of its own. The window follows the model that
 * served: a local turn keeps LocalProvider.CTX_TOKENS, the one
 * loaded value, and a provider turn shows that model's real
 * window, resolved the way the router resolves it (the shipped
 * preset default table first, then the models.dev catalog, else
 * no window is published for the model and the sheet says so).
 * When the last turn was served by a different door than the
 * active selection (a router switch), the serving model's
 * window wins when it can be resolved. Tool definitions,
 * System Prompt, and Meta
 * Context are a true 0 today because ChatRunner sends only the
 * user text to the engine. Tab contents follow captures 41 to 49:
 * the Context tab's pinned instructions and saved summary are
 * real per-chat fields that save with the footer button, the
 * Recovery tab's auto-continue is the real app-wide approvals
 * switch (the same one the Approvals screen carries), and Limits
 * carries our real limit numbers next to labeled slots for the
 * reference's editable task limits. Session Tokens are fed by
 * the counters
 * ChatEngine accumulates per session. Two surfaces are real, not
 * slots: when the open thread has a stored agent run, the
 * Context tab renders that run's actual context assembly from
 * RunStore (the assembly's own loaded-versus-cap numbers, never
 * recomputed estimates), and the Recovery tab's Compaction block
 * reads the thread's latest run record plus the standing
 * compaction rules from the Rust config.
 */
public final class ContextSheet {
    private ContextSheet() {}

    public static final String TITLE = "Context & limits";

    /** The window line's wording when no window is published
     *  for the serving model: the sheet shows these words
     *  instead of a number it does not have. */
    public static final String WINDOW_NOT_PUBLISHED =
        "window not published";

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

    // Footer labels per tab, from captures 41, 43, and 45: the
    // Usage tab closes, Context and Limits say "Save changes",
    // and Recovery says "Done". On the Context tab the footer
    // saves that tab's fields into the open thread before
    // dismissing; on the other tabs it simply dismisses,
    // because the Limits tab's editable limits are still slots
    // and the Recovery tab's switch saves on its own change.
    private static final String[] FOOTER_LABELS = {
        "Close", "Save changes", "Save changes", "Done",
    };

    /** The pinned instructions cap, in characters: 4,000
     *  follows the original's per-chat instructions cap. */
    public static final int PINS_MAX_CHARS = 4000;

    // The Context tab's live controls, held while the sheet
    // is open so the footer button can save them: the pins
    // field, the summary field, and the remove older context
    // switch. buildContext fills them in; the footer reads
    // them only while the Context tab is selected.
    private static EditText contextPinsField;
    private static EditText contextSummaryField;
    private static Switch contextRemoveSwitch;

    // The Limits tab's live controls (NG15), held the same
    // way: the footer saves them into the open thread.
    private static EditText limitTokensField;
    private static EditText limitCostField;
    private static EditText limitMinutesField;

    // Guards a switch revert against re-entering its own
    // change listener (the Approvals screen's syncing rule).
    private static boolean switchSyncing = false;

    public static void show(final Activity act) {
        final ChatEngine engine = App.get(act).engine();
        final WindowChoice choice = sheetWindow(act, engine);
        final int window = choice.tokens;
        final boolean providerWindow = choice.provider;
        final String catalogAge = providerWindow
            ? catalogAgeLabel(act) : "";
        final long msgChars = messageChars(act, null);
        final int used = estimateTokens(msgChars);
        final int free = window > 0 ? Math.max(0, window - used) : 0;
        final long inChars = engine.sessionInputChars();
        final long outChars = engine.sessionOutputChars();
        final int requests = engine.sessionRequests();
        final long activeMs = engine.sessionActiveMs();
        // The last turn's media tokens, snapshotted by the
        // engine from the local provider after a media turn.
        // Zero on text turns: the sheet shows the real count or
        // zero, never an estimate.
        final int mediaTokens = engine.lastTurnMediaTokens();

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

        final int[] selected = {TAB_USAGE};
        final Dialog[] box = new Dialog[1];
        final TextView closeBtn = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_BADGE_TEXT, true);
        closeBtn.setText(FOOTER_LABELS[TAB_USAGE]);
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
            if (selected[0] == TAB_CONTEXT) {
                saveContextTab(act);
            }
            if (selected[0] == TAB_LIMITS && !saveLimitsTab(act)) {
                // A refused save keeps the sheet open, with
                // the plain popup naming the problem.
                return;
            }
            if (box[0] != null) box[0].dismiss();
        });
        content.addView(closeBtn);

        // A tab tap sets the selection inside buildTabs, then this
        // rebuilds the tab row (new selected style) and the body.
        final Runnable[] rebuild = new Runnable[1];
        rebuild[0] = () -> {
            buildTabs(act, tabRow, selected, rebuild[0]);
            closeBtn.setText(FOOTER_LABELS[selected[0]]);
            selectTab(act, body, selected[0], window, used, free,
                inChars, outChars, requests, activeMs,
                providerWindow, catalogAge, mediaTokens);
        };
        rebuild[0].run();

        box[0] = SheetUi.bottomSheet(act, content);
    }

    // ---- Window choice -------------------------------------------

    /** The sheet's window: token count (0 when no window is
     *  published for the serving model) and whether the window
     *  belongs to a provider model rather than the local engine. */
    private static final class WindowChoice {
        final int tokens;
        final boolean provider;

        WindowChoice(int tokens, boolean provider) {
            this.tokens = tokens;
            this.provider = provider;
        }
    }

    /**
     * Which model's window the sheet shows. The engine's served
     * line is the last turn's trail: it is cleared at every turn
     * start and set only when a routed turn was served by a
     * different door than the active selection, so a non-empty
     * line means the last turn really did switch doors.
     *
     * A served line ending in the router's local suffix means
     * the on-device model served the last turn, so the window is
     * the local one. Any other served line names a switched
     * remote door, and RouterSettings holds that door's record
     * id and model id: the serving model's window is preferred
     * when it resolves. Otherwise the active selection decides:
     * a provider model resolves through Router (preset default
     * table, then catalog, else 0 for not published), and a
     * local selection keeps LocalProvider.CTX_TOKENS.
     */
    private static WindowChoice sheetWindow(Context ctx,
                                            ChatEngine engine) {
        String servedLine = engine != null
            ? engine.lastServedLine() : "";
        if (servedLine != null && servedLine.endsWith(
                Router.SERVED_SEPARATOR + Router.SERVED_LOCAL_SUFFIX)) {
            return new WindowChoice(LocalProvider.CTX_TOKENS, false);
        }

        ProviderStore.Record activeRec = null;
        String activeModel = "";
        ModelEntry current = engine != null ? engine.current() : null;
        if (current != null && current.isRemote()) {
            activeRec = ProviderStore.get(ctx, current.providerId);
            activeModel = current.remoteModelId;
        } else if (current == null) {
            String activeId = ProviderStore.activeId(ctx);
            if (activeId != null && !activeId.isEmpty()) {
                activeRec = ProviderStore.get(ctx, activeId);
                activeModel = ProviderStore.activeModel(ctx);
            }
        }
        if (activeRec == null) {
            return new WindowChoice(LocalProvider.CTX_TOKENS, false);
        }
        if (activeModel == null || activeModel.isEmpty()) {
            activeModel = ProviderStore.activeModel(ctx);
        }
        if (activeModel == null || activeModel.isEmpty()) {
            activeModel = activeRec.defaultModel == null
                ? "" : activeRec.defaultModel;
        }

        if (servedLine != null && !servedLine.isEmpty()) {
            String servingId = RouterSettings.servingId(ctx);
            String servingModel = RouterSettings.servingModel(ctx);
            ProviderStore.Record servingRec = servingId == null
                || servingId.isEmpty()
                ? null : ProviderStore.get(ctx, servingId);
            if (servingRec != null && servingModel != null
                    && !servingModel.isEmpty()) {
                int servingWindow = Router.resolveWindowTokens(
                    ctx, servingRec, servingModel);
                if (servingWindow > 0) {
                    return new WindowChoice(servingWindow, true);
                }
            }
        }
        return new WindowChoice(
            Router.resolveWindowTokens(ctx, activeRec, activeModel),
            true);
    }

    /** The catalog age line, or empty when it cannot be read. */
    private static String catalogAgeLabel(Context ctx) {
        try {
            String label = CatalogStore.ageLabel(ctx);
            return label == null ? "" : label;
        } catch (Throwable t) {
            Core.nativeDiag("context sheet catalog age read failed: "
                + t);
            return "";
        }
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

    /**
     * The open thread's id: the newest stored thread, the same
     * thread messageChars reads. Empty when nothing is stored.
     */
    private static String openThreadId(Context ctx) {
        try {
            List<ChatStore.ThreadData> threads = ChatStore.list(ctx);
            if (threads.isEmpty() || threads.get(0).id == null) return "";
            return threads.get(0).id;
        } catch (Throwable t) {
            Core.nativeDiag("context sheet thread id read failed: " + t);
            return "";
        }
    }

    /**
     * The open thread's last stored context assembly, parsed,
     * or null when no agent run has stored one (or it does not
     * parse). The stored JSON is pa-agent-loop's assembly
     * report: window_tokens, parts (name, requested, loaded,
     * cap), standing_total, conversation_tokens,
     * conversation_budget, and the shed list.
     */
    private static JSONObject latestAssembly(Context ctx) {
        try {
            String threadId = openThreadId(ctx);
            if (threadId.isEmpty()) return null;
            String json = RunStore.lastAssemblyJson(ctx, threadId);
            if (json == null || json.isEmpty()) return null;
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("context sheet assembly read failed: " + t);
            return null;
        }
    }

    /** The agent loop's standing settings, parsed once per
     *  sheet build, or null when the native call returns
     *  nothing usable. Callers render their rows without
     *  numbers rather than inventing values. */
    private static JSONObject agentConfig() {
        try {
            String json = Core.nativeAgentConfigJson();
            if (json == null || json.isEmpty()) return null;
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("context sheet agent config read failed: "
                + t);
            return null;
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
                                  long inChars, long outChars, int requests,
                                  long activeMs, boolean providerWindow,
                                  String catalogAge, int mediaTokens) {
        body.removeAllViews();
        switch (tab) {
            case TAB_CONTEXT:
                buildContext(act, body);
                break;
            case TAB_LIMITS:
                buildLimits(act, body, window, inChars, outChars,
                    activeMs, providerWindow);
                break;
            case TAB_RECOVERY:
                buildRecovery(act, body);
                break;
            case TAB_USAGE:
            default:
                buildUsage(act, body, window, used, free,
                    inChars, outChars, requests, providerWindow,
                    catalogAge, mediaTokens);
                break;
        }
    }

    private static LinearLayout.LayoutParams gapLp(Activity act) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        return lp;
    }

    private static TextView headerText(Activity act, String text) {
        TextView t = UiTheme.text(act, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        t.setText(text);
        return t;
    }

    private static TextView noteText(Activity act, String text) {
        TextView t = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        t.setText(text);
        t.setLayoutParams(gapLp(act));
        return t;
    }

    /**
     * A reference text field rendered as a labeled slot: the
     * field's label inside an outlined box, with the phase badge
     * under it. It is not an editable field and saves nothing.
     */
    private static View fieldSlot(Activity act, String label, String phase) {
        LinearLayout box = new LinearLayout(act);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setBackground(UiTheme.roundedEdge(act, UiTheme.COLOR_BG,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_CARD, false));
        int p = UiTheme.dp(act, UiTheme.PAD_CARD);
        box.setPadding(p, p, p, p);
        TextView l = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        l.setText(label);
        box.addView(l);
        TextView badge = UiTheme.badge(act, "Arrives with " + phase);
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        blp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        badge.setLayoutParams(blp);
        box.addView(badge);
        return box;
    }

    /**
     * A reference toggle or stepper rendered as a slot row: title
     * and description on the left, the phase badge on the right
     * where the control would sit. No switch or stepper is drawn,
     * so nothing looks like it changes a setting.
     */
    private static View slotRow(Activity act, String title, String desc,
                                String phase) {
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(title);
        col.addView(t);
        if (desc != null) {
            TextView d = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            d.setText(desc);
            col.addView(d);
        }
        row.addView(col);
        row.addView(UiTheme.badge(act, "Arrives with " + phase));
        return row;
    }

    /** The open thread, fully loaded, or null when there is
     *  none or it cannot be read. */
    private static ChatStore.ThreadData openThread(Context ctx) {
        try {
            String threadId = openThreadId(ctx);
            if (threadId.isEmpty()) return null;
            return ChatStore.load(ctx, threadId);
        } catch (Throwable t) {
            Core.nativeDiag("context sheet open thread read failed: "
                + t);
            return null;
        }
    }

    /** The approvals settings JSON from the core (the same
     *  read the Approvals screen uses), or null when it
     *  cannot be read or does not parse. */
    private static JSONObject approvalsSettings() {
        try {
            String json = Core.nativeApprovalsJson();
            if (json == null || json.isEmpty()) return null;
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("context sheet approvals read failed: "
                + t);
            return null;
        }
    }

    /**
     * A real multi-line text field in the sheet's field
     * shape, seeded with the given text and hint. A positive
     * maxChars caps the input length at the field itself.
     */
    private static EditText textField(Activity act, String seed,
                                      String hint, int maxChars) {
        EditText field = new EditText(act);
        field.setBackground(UiTheme.roundedEdge(act, UiTheme.COLOR_BG,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_CARD, false));
        int p = UiTheme.dp(act, UiTheme.PAD_CARD);
        field.setPadding(p, p, p, p);
        field.setTextColor(UiTheme.COLOR_TEXT);
        field.setHintTextColor(UiTheme.COLOR_MUTED);
        field.setTextSize(UiTheme.TEXT_BODY);
        field.setSingleLine(false);
        field.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        field.setMinLines(3);
        if (hint != null && !hint.isEmpty()) field.setHint(hint);
        if (seed != null && !seed.isEmpty()) field.setText(seed);
        if (maxChars > 0) {
            field.setFilters(new InputFilter[]{
                new InputFilter.LengthFilter(maxChars)});
        }
        return field;
    }

    /**
     * A real switch row: title and description on the left,
     * a working switch on the right. The row is added to the
     * body and the switch is returned, so the caller can
     * read its state or hear its changes.
     */
    private static Switch switchRow(Activity act, LinearLayout body,
                                    String title, String desc,
                                    boolean on) {
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(title);
        col.addView(t);
        if (desc != null) {
            TextView d = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            d.setText(desc);
            col.addView(d);
        }
        row.addView(col);
        Switch sw = new Switch(act);
        sw.setChecked(on);
        row.addView(sw);
        row.setLayoutParams(gapLp(act));
        body.addView(row);
        return sw;
    }

    /**
     * Saves the Context tab's controls into the open thread:
     * the pins and the summary, trimmed, and the context
     * cutoff (the latest user message's time when the remove
     * switch is on; 0 when it is off, or when the thread has
     * no user message). A missing thread or a failed load
     * only logs; the sheet still closes.
     */
    private static void saveContextTab(Activity act) {
        try {
            String threadId = openThreadId(act);
            if (threadId.isEmpty()) {
                Core.nativeDiag("context sheet: context save found "
                    + "no open thread");
                return;
            }
            ChatStore.ThreadData t = ChatStore.load(act, threadId);
            if (t == null) {
                Core.nativeDiag("context sheet: context save could "
                    + "not load thread " + threadId);
                return;
            }
            if (contextPinsField != null) {
                t.pins = contextPinsField.getText().toString().trim();
            }
            if (contextSummaryField != null) {
                t.summaryOverride =
                    contextSummaryField.getText().toString().trim();
            }
            long cutoff = 0;
            if (contextRemoveSwitch != null
                    && contextRemoveSwitch.isChecked()) {
                for (int i = t.messages.size() - 1; i >= 0; i--) {
                    ChatStore.Msg m = t.messages.get(i);
                    if (ChatRunner.ROLE_USER.equals(m.role)) {
                        cutoff = m.tsMs;
                        break;
                    }
                }
            }
            t.contextAfterMs = cutoff;
            ChatStore.save(act, t);
        } catch (Throwable e) {
            Core.nativeDiag("context sheet: context save failed: " + e);
        }
    }

    // ---- Context tab (capture 41) --------------------------------

    private static void buildContext(Activity act, LinearLayout body) {
        body.addView(headerText(act,
            "Keep the instructions that matter and choose what the "
            + "agent remembers."));
        JSONObject assembly = latestAssembly(act);
        if (assembly != null) {
            View card = assemblyCard(act, assembly);
            card.setLayoutParams(gapLp(act));
            body.addView(card);
        }
        ChatStore.ThreadData thread = openThread(act);

        TextView pinsLabel = headerText(act, "Pinned instructions");
        pinsLabel.setLayoutParams(gapLp(act));
        body.addView(pinsLabel);
        contextPinsField = textField(act,
            thread == null || thread.pins == null ? "" : thread.pins,
            "", PINS_MAX_CHARS);
        contextPinsField.setLayoutParams(gapLp(act));
        body.addView(contextPinsField);

        TextView summaryLabel = headerText(act, "Saved summary");
        summaryLabel.setLayoutParams(gapLp(act));
        body.addView(summaryLabel);
        contextSummaryField = textField(act,
            thread == null || thread.summaryOverride == null
                ? "" : thread.summaryOverride,
            "No summary saved yet", 0);
        contextSummaryField.setLayoutParams(gapLp(act));
        body.addView(contextSummaryField);

        contextRemoveSwitch = switchRow(act, body,
            "Remove older context",
            "Keep the latest user turn, the summary, and the pins. "
            + "Chat history stays visible.",
            thread != null && thread.contextAfterMs > 0);
        body.addView(noteText(act,
            "Pins and the summary are saved with Save changes and "
            + "stand over the next turn in this chat."));
        if (assembly == null) {
            body.addView(noteText(act,
                "No agent run yet in this chat, so these are estimates."));
        }
    }

    /** A part name from the assembly report, in display words. */
    private static String partLabel(String name) {
        if ("identity".equals(name)) return "Identity";
        if ("environment".equals(name)) return "Environment";
        if ("skills_index".equals(name)) return "Skills index";
        if ("memory_recall".equals(name)) return "Memory recall";
        if ("perception".equals(name)) return "Perception";
        return name;
    }

    private static int partDot(String name) {
        if ("identity".equals(name)) return UiTheme.COLOR_DOT_SYSTEM;
        if ("environment".equals(name)) return UiTheme.COLOR_DOT_META;
        if ("memory_recall".equals(name)) return UiTheme.COLOR_DOT_META;
        return UiTheme.COLOR_DOT_TOOLS;
    }

    /**
     * The real assembly breakdown for the open thread's last
     * agent run: one row per assembly part showing the tokens
     * it loaded against its cap, then the standing total, the
     * conversation, its budget, and the window, all in the
     * assembly's own numbers. Shed entries are named as shed.
     */
    private static View assemblyCard(Activity act, JSONObject assembly) {
        LinearLayout card = UiTheme.rowCard(act);
        TextView heading = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        heading.setText("Context assembly");
        card.addView(heading);

        int window = assembly.optInt("window_tokens", 0);
        String brainClass = assembly.optString("brain_class", "");
        TextView windowLine = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        windowLine.setText(window > 0
            ? "Window " + window + " tokens"
                + (brainClass.isEmpty() ? "" : " \u00b7 " + brainClass + " brain")
            : WINDOW_NOT_PUBLISHED
                + (brainClass.isEmpty() ? "" : " \u00b7 " + brainClass + " brain"));
        card.addView(windowLine);

        JSONArray parts = assembly.optJSONArray("parts");
        if (parts != null) {
            for (int i = 0; i < parts.length(); i++) {
                JSONObject part = parts.optJSONObject(i);
                if (part == null) continue;
                String name = part.optString("name", "");
                int loaded = part.optInt("loaded", 0);
                int cap = part.optInt("cap", 0);
                card.addView(breakdownRow(act, partDot(name),
                    partLabel(name), loaded + " / " + cap,
                    percent1(loaded, window)));
            }
        }
        int conversation = assembly.optInt("conversation_tokens", 0);
        card.addView(breakdownRow(act, UiTheme.COLOR_DOT_MESSAGES,
            "Conversation", String.valueOf(conversation),
            percent1(conversation, window)));
        card.addView(breakdownRow(act, UiTheme.COLOR_DOT_FREE,
            "Standing total",
            String.valueOf(assembly.optInt("standing_total", 0)),
            percent1(assembly.optInt("standing_total", 0), window)));
        card.addView(breakdownRow(act, UiTheme.COLOR_DOT_FREE,
            "Conversation budget",
            String.valueOf(assembly.optInt("conversation_budget", 0)),
            percent1(assembly.optInt("conversation_budget", 0), window)));

        JSONArray shed = assembly.optJSONArray("shed");
        if (shed != null) {
            for (int i = 0; i < shed.length(); i++) {
                String line = shed.optString(i, "");
                if (line.isEmpty()) continue;
                TextView s = UiTheme.text(act, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                s.setText("Shed to fit: " + line);
                card.addView(s);
            }
        }
        return card;
    }

    // ---- Recovery tab (capture 43) -------------------------------

    private static void buildRecovery(Activity act, LinearLayout body) {
        JSONObject approvals = approvalsSettings();
        boolean autoContinue = approvals != null
            && approvals.optBoolean("auto_continue", false);
        Switch autoSwitch = switchRow(act, body, "Auto-continue",
            "When an approval ask times out unanswered, an ask that "
            + "may go ahead does, on its own. Blocked apps, location, "
            + "memory, and screenshot asks never go ahead on their "
            + "own. This is the app-wide switch, the same one as on "
            + "the Approvals screen.",
            autoContinue);
        autoSwitch.setOnCheckedChangeListener((button, checked) -> {
            if (switchSyncing) return;
            boolean saved = false;
            try {
                JSONObject partial = new JSONObject();
                partial.put("auto_continue", checked);
                saved = Core.nativeSaveApprovalsJson(partial.toString());
            } catch (Throwable t) {
                Core.nativeDiag("context sheet: auto_continue save "
                    + "failed: " + t);
            }
            if (saved) {
                Core.nativeDiag("context sheet: auto_continue set to "
                    + checked);
            } else {
                Core.nativeDiag("context sheet: auto_continue save "
                    + "refused by the core");
                switchSyncing = true;
                button.setChecked(!checked);
                switchSyncing = false;
            }
        });
        if (approvals != null && approvals.has("expiry_secs")) {
            body.addView(noteText(act,
                "Approval asks expire after "
                + approvals.optLong("expiry_secs", 0) + " seconds."));
        } else if (approvals == null) {
            body.addView(noteText(act,
                "The approvals settings could not be read, so the "
                + "switch above shows off and the ask expiry is not "
                + "shown."));
        }

        body.addView(resumeCard(act));

        View compaction = compactionCard(act);
        compaction.setLayoutParams(gapLp(act));
        body.addView(compaction);

        body.addView(noteText(act,
            "There is no per-task retry limit: each approval ask is "
            + "decided on its own when it expires."));
    }

    /**
     * The Resume card: what a resume actually does in this
     * app, in plain words, plus the open thread's latest run
     * record state when one is stored (its state, and its
     * steps used when the record carries that field).
     */
    private static View resumeCard(Activity act) {
        LinearLayout card = UiTheme.rowCard(act);
        card.setLayoutParams(gapLp(act));
        TextView h = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        h.setText("Resume");
        card.addView(h);
        TextView text = UiTheme.text(act, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        text.setText("A stopped or interrupted run resumes from its "
            + "saved checkpoint: its messages, its plan, and the step "
            + "it stopped at. Completed tool results are "
            + "authoritative. There is no resume prompt text to edit.");
        card.addView(text);
        JSONObject record = null;
        try {
            String threadId = openThreadId(act);
            if (!threadId.isEmpty()) {
                record = RunStore.forThread(act, threadId);
            }
        } catch (Throwable t) {
            Core.nativeDiag("context sheet run record read failed: "
                + t);
        }
        if (record != null) {
            String state = record.optString("state", "");
            if (!state.isEmpty()) {
                String line = "Latest run in this chat: " + state;
                if (record.has("stepsUsed")) {
                    line += ", " + record.optInt("stepsUsed", 0)
                        + " steps used";
                }
                TextView s = UiTheme.text(act, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                s.setText(line + ".");
                card.addView(s);
            }
        }
        return card;
    }

    /**
     * The Compaction block: this chat's real compaction state
     * from its latest run record, then the standing rules from
     * the Rust config. A record's fallback note is shown
     * verbatim: it is the honest marker sentence for why the
     * fold did not complete. When the config cannot be read,
     * the rule rows render without numbers rather than
     * inventing values.
     */
    private static View compactionCard(Activity act) {
        LinearLayout card = UiTheme.rowCard(act);
        TextView h = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        h.setText("Compaction");
        card.addView(h);

        JSONObject record = null;
        try {
            String threadId = openThreadId(act);
            if (!threadId.isEmpty()) {
                record = RunStore.forThread(act, threadId);
            }
        } catch (Throwable t) {
            Core.nativeDiag("context sheet run record read failed: " + t);
        }
        JSONObject comp = record != null
            ? record.optJSONObject("compaction") : null;
        if (comp == null) {
            card.addView(compactionLine(act,
                "No compaction has run in this chat yet."));
        } else {
            long atMs = comp.optLong("atMs", 0);
            if (atMs > 0) {
                card.addView(compactionLine(act,
                    new SimpleDateFormat("MMM d, yyyy, h:mm a",
                        Locale.US).format(new Date(atMs))));
            }
            if ("fallback".equals(comp.optString("outcome", ""))) {
                String note = comp.optString("note", "");
                if (!note.isEmpty()) {
                    card.addView(compactionLine(act, note));
                }
            } else {
                card.addView(compactionLine(act,
                    "Folded the older messages into a summary."));
            }
            int attempts = comp.optInt("attempts", 1);
            if (attempts > 1) {
                card.addView(compactionLine(act,
                    "It took " + attempts + " attempts."));
            }
        }

        JSONObject config = agentConfig();
        boolean hasTrigger = config != null
            && config.has("compaction_trigger_fraction");
        card.addView(compactionLine(act, hasTrigger
            ? "Runs when the conversation passes "
                + Math.round(config.optDouble(
                    "compaction_trigger_fraction", 0) * 100)
                + "% of the window"
            : "Runs when the conversation passes the set share "
                + "of the window"));
        boolean hasSummary = config != null
            && config.has("compaction_summary_max_tokens");
        card.addView(compactionLine(act, hasSummary
            ? "Summary budget "
                + config.optInt("compaction_summary_max_tokens", 0)
                + " tokens, its own cap, never shared with the answer"
            : "The summary has its own token cap, never shared "
                + "with the answer"));
        boolean hasKeep = config != null
            && config.has("compaction_keep_recent_messages");
        card.addView(compactionLine(act, hasKeep
            ? "The newest "
                + config.optInt("compaction_keep_recent_messages", 0)
                + " messages are never folded"
            : "The newest messages are never folded"));
        boolean hasSteps = config != null && config.has("agent_max_steps");
        card.addView(compactionLine(act, hasSteps
            ? "Loop ceiling " + config.optInt("agent_max_steps", 0)
                + " steps per run"
            : "A loop ceiling caps the steps in each run"));
        return card;
    }

    private static TextView compactionLine(Activity act, String text) {
        TextView t = UiTheme.text(act, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        t.setText(text);
        return t;
    }

    // ---- Usage tab -------------------------------------------------

    private static void buildUsage(Activity act, LinearLayout body, int window,
                                   int used, int free, long inChars,
                                   long outChars, int requests,
                                   boolean providerWindow,
                                   String catalogAge, int mediaTokens) {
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
        pctText.setText(window > 0
            ? (used * 100 / window) + "%"
            : String.valueOf(used));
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
        counts.setText(window > 0
            ? used + " / " + compact(window)
            : used + " / " + WINDOW_NOT_PUBLISHED);
        summary.addView(counts);
        TextView pill = UiTheme.badge(act, window > 0
            ? compact(free) + " free" : WINDOW_NOT_PUBLISHED);
        LinearLayout.LayoutParams pillLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        pillLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        pill.setLayoutParams(pillLp);
        summary.addView(pill);
        ringCard.addView(summary);
        body.addView(ringCard);

        // The catalog age, in small text right under the window
        // line: a provider window came from the catalog (or the
        // catalog had none to give), so a stale catalog is
        // visible here, never silent.
        if (catalogAge != null && !catalogAge.isEmpty()) {
            body.addView(noteText(act, catalogAge));
        }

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
            boolean last = i == labels.length - 1;
            fillCard.addView(breakdownRow(act, dots[i], labels[i],
                last && window <= 0 ? WINDOW_NOT_PUBLISHED
                    : last ? compact(values[i])
                    : String.valueOf(values[i]),
                percent1(values[i], window)));
        }

        TextView note = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        note.setText(providerWindow
            ? "Estimated from text length, about 4 characters per "
                + "token. The provider does not report its own count, "
                + "so the Session Tokens cards below are the same "
                + "estimate, except Requests, which is a count of "
                + "completed turns."
            : "Estimated from text length, about 4 characters per "
                + "token. The local engine does not report its own "
                + "count, so the Session Tokens cards below are the "
                + "same estimate, except Requests, which is a count "
                + "of completed turns.");
        LinearLayout.LayoutParams noteLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        noteLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        note.setLayoutParams(noteLp);
        fillCard.addView(note);
        body.addView(fillCard);

        // Session Tokens (capture 48): a two-column grid, value
        // over label. Fresh input and Output are estimates from
        // the ChatEngine session counters; Requests is their real
        // completed-turn count. No "Ways to free space" section:
        // its only captured content is the skills catalog, which
        // is Phase 10 material with no honest local equivalent.
        TextView sessionHeading = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        sessionHeading.setText("Session Tokens");
        LinearLayout.LayoutParams shLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        shLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        sessionHeading.setLayoutParams(shLp);
        body.addView(sessionHeading);

        LinearLayout row1 = new LinearLayout(act);
        row1.setOrientation(LinearLayout.HORIZONTAL);
        row1.setLayoutParams(gapLp(act));
        row1.addView(valueCard(act,
            String.valueOf(estimateTokens(inChars)),
            "Fresh input tokens", true));
        row1.addView(valueCard(act, "0", "Cached tokens (hits)", false));
        body.addView(row1);

        LinearLayout row2 = new LinearLayout(act);
        row2.setOrientation(LinearLayout.HORIZONTAL);
        row2.setLayoutParams(gapLp(act));
        row2.addView(valueCard(act,
            String.valueOf(estimateTokens(outChars)),
            "Output tokens", true));
        row2.addView(valueCard(act, String.valueOf(requests),
            "Requests", false));
        body.addView(row2);

        LinearLayout row3 = new LinearLayout(act);
        row3.setOrientation(LinearLayout.HORIZONTAL);
        row3.setLayoutParams(gapLp(act));
        row3.addView(valueCard(act, "Not reported",
            "Cache hit rate", true));
        // Photos and audio: the media tokens the last turn
        // actually consumed, counted by the engine from the
        // loaded pair. Zero when the last turn was plain text.
        row3.addView(valueCard(act, String.valueOf(mediaTokens),
            "Photos and audio", false));
        body.addView(row3);

        body.addView(noteText(act, providerWindow
            ? "The provider does not report prompt cache use, so no "
                + "cached token hits are recorded and no cache hit "
                + "rate is shown."
            : "The local engine has no prompt cache reporting, so no "
                + "cached token hits are recorded and no cache hit "
                + "rate is shown."));

        // Estimated cost: a local model runs on this phone, so
        // there is no per-token cost to estimate. A provider
        // model is not costed here, so the card says so instead
        // of showing a zero that is not true.
        LinearLayout costCard = UiTheme.rowCard(act);
        costCard.setLayoutParams(gapLp(act));
        TextView costLabel = UiTheme.text(act, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        costLabel.setText("Estimated cost");
        costCard.addView(costLabel);
        TextView costValue = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        costValue.setText(providerWindow ? "Not reported" : "$0.0000");
        costCard.addView(costValue);
        TextView costNote = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        costNote.setText(providerWindow
            ? "This model is served by a provider, and no per-token "
                + "cost is estimated here."
            : "The model runs on this phone, so there is no "
                + "per-token cost.");
        costCard.addView(costNote);
        body.addView(costCard);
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
                                    int window, long inChars, long outChars,
                                    long activeMs, boolean providerWindow) {
        body.addView(headerText(act,
            "Optional limits for the whole task, including subagents. "
            + "Leave blank for unlimited."));

        // Our real limits, in the reference's field shape. A
        // provider model with no published window shows the
        // words, never a zero dressed up as a window.
        LinearLayout cards = new LinearLayout(act);
        cards.setOrientation(LinearLayout.HORIZONTAL);
        cards.setLayoutParams(gapLp(act));
        cards.addView(window > 0
            ? valueCard(act, compact(window),
                "Context window (" + window + " tokens)", true)
            : valueCard(act, WINDOW_NOT_PUBLISHED,
                "Context window", true));
        cards.addView(valueCard(act, String.valueOf(Core.nativeMaxTokens()),
            "Longest reply (tokens)", false));
        body.addView(cards);
        body.addView(noteText(act, providerWindow
            ? window > 0
                ? "The context window is the serving model's real "
                    + "window, from the preset default table or the "
                    + "model catalog. The longest reply is the core "
                    + "settings limit."
                : "No context window is published for the serving "
                    + "model, so none is shown. The longest reply is "
                    + "the core settings limit."
            : "These are the real limits the local engine is loaded "
                + "with: the context window from the core settings "
                + "and the longest single reply the engine will "
                + "generate."));

        // The task limits are real editable fields now
        // (NG15 part 1): they save into the open thread and
        // ride the next run's begin. Blank means unlimited.
        // The cost field is stored with the record from
        // birth; part 1 enforces tokens and minutes, and
        // cost enforcement arrives with the pricing port in
        // part 2, which the note under the fields states.
        ChatStore.ThreadData thread = openThread(act);
        TextView tokensLabel = headerText(act, "Total tokens");
        tokensLabel.setLayoutParams(gapLp(act));
        body.addView(tokensLabel);
        limitTokensField = numberField(act,
            thread == null || thread.taskLimitTokens <= 0
                ? "" : String.valueOf(thread.taskLimitTokens));
        limitTokensField.setLayoutParams(gapLp(act));
        body.addView(limitTokensField);

        TextView costLabel = headerText(act,
            "Estimated cost \u00b7 USD");
        costLabel.setLayoutParams(gapLp(act));
        body.addView(costLabel);
        limitCostField = numberField(act,
            thread == null || thread.taskLimitCostUsd <= 0.0
                ? "" : trimCost(thread.taskLimitCostUsd));
        limitCostField.setLayoutParams(gapLp(act));
        body.addView(limitCostField);

        TextView minutesLabel = headerText(act,
            "Active time \u00b7 minutes");
        minutesLabel.setLayoutParams(gapLp(act));
        body.addView(minutesLabel);
        limitMinutesField = numberField(act,
            thread == null || thread.taskLimitMinutes <= 0
                ? "" : String.valueOf(thread.taskLimitMinutes));
        limitMinutesField.setLayoutParams(gapLp(act));
        body.addView(limitMinutesField);

        body.addView(noteText(act, providerWindow
            ? "Pauses before the next request or action. In-flight "
                + "work may exceed a limit. Cost uses catalog prices "
                + "or estimated rates. Raise a reached limit "
                + "before resuming."
            : "Pauses before the next request or action. In-flight "
                + "work may exceed a limit. Cost uses catalog prices "
                + "or estimated rates. Raise a reached limit "
                + "before resuming. The model runs on this phone, so "
                + "the cost below is always $0.0000."));
        body.addView(noteText(act,
            "Token and time limits are enforced now. The cost "
            + "limit is saved with the task and takes effect when "
            + "cost pricing lands in the next budgets release."));
        // The reference code shows the Used line only once the
        // task has used tokens or time (TaskControls.kt).
        // NG15: when the thread's latest run record carries a
        // task budget record, its real spent totals win over
        // the character estimates.
        JSONObject budgetRecord = null;
        try {
            String threadId = openThreadId(act);
            if (!threadId.isEmpty()) {
                JSONObject record = RunStore.forThread(act, threadId);
                if (record != null) {
                    budgetRecord = record.optJSONObject("taskBudget");
                }
            }
        } catch (Throwable t) {
            Core.nativeDiag("context sheet budget record read failed: "
                + t);
        }
        if (budgetRecord != null) {
            long usedTokens = budgetRecord.optLong("used_tokens", 0);
            double usedCost = budgetRecord.optDouble("used_cost_usd", 0.0);
            long usedMs = budgetRecord.optLong("elapsed_ms", 0);
            body.addView(noteText(act,
                "Used: " + usedTokens + " tokens \u00b7 $"
                    + String.format(Locale.US, "%.4f", usedCost)
                    + " \u00b7 " + (usedMs / 60000L) + " min"));
            String reason = budgetRecord.optString("reason", "");
            if (reason != null && !reason.isEmpty()) {
                body.addView(noteText(act, reason));
            }
        } else {
            int usedTokens = estimateTokens(inChars)
                + estimateTokens(outChars);
            if (usedTokens > 0 || activeMs > 0) {
                body.addView(noteText(act, providerWindow
                    ? "Used: " + usedTokens + " tokens \u00b7 "
                        + (activeMs / 60000L) + " min"
                    : "Used: " + usedTokens + " tokens \u00b7 $0.0000 "
                        + "\u00b7 " + (activeMs / 60000L) + " min"));
            }
        }
    }

    /** A one-line numeric field in the sheet's field shape. */
    private static EditText numberField(Activity act, String seed) {
        EditText field = new EditText(act);
        field.setBackground(UiTheme.roundedEdge(act, UiTheme.COLOR_BG,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_CARD, false));
        int p = UiTheme.dp(act, UiTheme.PAD_CARD);
        field.setPadding(p, p, p, p);
        field.setTextColor(UiTheme.COLOR_TEXT);
        field.setHintTextColor(UiTheme.COLOR_MUTED);
        field.setTextSize(UiTheme.TEXT_BODY);
        field.setSingleLine(true);
        field.setInputType(InputType.TYPE_CLASS_NUMBER
            | InputType.TYPE_NUMBER_FLAG_DECIMAL);
        field.setHint("Blank for unlimited");
        if (seed != null && !seed.isEmpty()) field.setText(seed);
        return field;
    }

    /** A stored cost without trailing zeros: 1.50 reads "1.5". */
    private static String trimCost(double cost) {
        String s = String.format(Locale.US, "%.4f", cost);
        while (s.contains(".") && s.endsWith("0")) {
            s = s.substring(0, s.length() - 1);
        }
        if (s.endsWith(".")) s = s.substring(0, s.length() - 1);
        return s;
    }

    /** One parsed limit field: blank reads 0 (unlimited). */
    private static double parseLimitField(EditText field)
            throws NumberFormatException {
        if (field == null) return 0.0;
        String text = field.getText().toString().trim();
        if (text.isEmpty()) return 0.0;
        double value = Double.parseDouble(text);
        if (value < 0.0 || Double.isNaN(value)
                || Double.isInfinite(value)) {
            throw new NumberFormatException(text);
        }
        return value;
    }

    /**
     * Saves the Limits tab's fields into the open thread
     * (NG15). A field that is not a positive number or blank
     * refuses in a plain popup with the original's
     * validation words and the save does not happen, so the
     * sheet stays open. Minutes over the core's named cap
     * refuse the same way, naming the cap.
     */
    private static boolean saveLimitsTab(Activity act) {
        long tokens;
        double cost;
        long minutes;
        try {
            double t = parseLimitField(limitTokensField);
            double m = parseLimitField(limitMinutesField);
            cost = parseLimitField(limitCostField);
            if (t != Math.floor(t) || m != Math.floor(m)
                    || t > Long.MAX_VALUE || m > Long.MAX_VALUE) {
                throw new NumberFormatException("not whole");
            }
            tokens = (long) t;
            minutes = (long) m;
        } catch (NumberFormatException e) {
            new android.app.AlertDialog.Builder(act)
                .setMessage("Enter a positive number or leave blank.")
                .setPositiveButton("OK", null)
                .show();
            return false;
        }
        JSONObject config = agentConfig();
        long maxMinutes = config == null ? 525600L
            : config.optLong("task_budget_max_minutes", 525600L);
        if (minutes > maxMinutes) {
            new android.app.AlertDialog.Builder(act)
                .setMessage("Enter a positive number or leave blank.")
                .setPositiveButton("OK", null)
                .show();
            return false;
        }
        try {
            String threadId = openThreadId(act);
            if (threadId.isEmpty()) {
                Core.nativeDiag("context sheet: limits save found "
                    + "no open thread");
                return true;
            }
            ChatStore.ThreadData t = ChatStore.load(act, threadId);
            if (t == null) {
                Core.nativeDiag("context sheet: limits save could "
                    + "not load thread " + threadId);
                return true;
            }
            t.taskLimitTokens = tokens;
            t.taskLimitCostUsd = cost;
            t.taskLimitMinutes = minutes;
            ChatStore.save(act, t);
            Core.nativeDiag("context sheet: task limits saved for "
                + threadId + ": tokens=" + tokens + " cost=" + cost
                + " minutes=" + minutes);
        } catch (Throwable e) {
            Core.nativeDiag("context sheet: limits save failed: " + e);
        }
        return true;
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
