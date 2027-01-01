package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * The chat details sheet, opened from a chat row's menu: the
 * thread's real facts only, read off its summary record. Title,
 * when it was created, how many messages it holds, the model
 * that serves it (the app default stated as such, or the chat's
 * own provider and model override), and its pinned and archived
 * state. Nothing is invented: a fact the record does not carry
 * is not shown.
 *
 * This file also owns the model-name resolution the chat rows
 * use, so the row line and this sheet can never disagree about
 * what a chat's override is called.
 */
public final class ChatDetailsSheet {
    private ChatDetailsSheet() {}

    /** Label for a chat with no override of its own. */
    public static final String DEFAULT_MODEL_LABEL = "App default model";

    private static final int ROW_GAP = 6;
    private static final int LABEL_W = 92;

    /** Show the details sheet for one thread summary. */
    public static void show(Activity act, ChatStore.ThreadData t) {
        LinearLayout root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(act, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Chat details");
        root.addView(title);

        root.addView(factRow(act, "Title",
            t.title == null || t.title.isEmpty()
                ? ChatStore.DEFAULT_TITLE : t.title), gapLp(act));
        root.addView(factRow(act, "Created", createdLabel(t.createdMs)),
            gapLp(act));
        root.addView(factRow(act, "Messages",
            String.valueOf(t.messageCount)), gapLp(act));
        root.addView(factRow(act, "Model", modelLabel(act, t)), gapLp(act));
        root.addView(factRow(act, "Pinned", t.pinned ? "Yes" : "No"),
            gapLp(act));
        root.addView(factRow(act, "Archived", t.archived ? "Yes" : "No"),
            gapLp(act));
        root.addView(pickerRow(act, "Search depth",
            depthLabel(t.searchDepth), v -> {
                String next = nextDepth(t.searchDepth);
                if (ChatStore.setSearchDepth(act, t.id, next)) {
                    t.searchDepth = next;
                }
                ((TextView) v).setText(depthLabel(t.searchDepth));
            }), gapLp(act));
        root.addView(pickerRow(act, "Images",
            frequencyLabel(t.imageFrequency), v -> {
                String next = nextFrequency(t.imageFrequency);
                if (ChatStore.setImageFrequency(act, t.id, next)) {
                    t.imageFrequency = next;
                }
                ((TextView) v).setText(frequencyLabel(t.imageFrequency));
            }), gapLp(act));
        // The Linux environment row (0.36.140): the
        // live state word from the backend; tapping
        // the value opens the environment screen,
        // where the install and repair actions live.
        root.addView(pickerRow(act, "Linux environment",
            linuxEnvLabel(), v -> {
                act.startActivity(new android.content.Intent(
                    act, LinuxEnvActivity.class));
            }), gapLp(act));
        // The Discover row (0.36.150): the connectors
        // and skills surface, reached from here until
        // the nav rebuild carries its own door.
        root.addView(pickerRow(act, "Discover",
            "Connectors and skills", v -> {
                act.startActivity(new android.content.Intent(
                    act, DiscoverActivity.class));
            }), gapLp(act));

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
        final android.app.Dialog[] holder = new android.app.Dialog[1];
        close.setOnClickListener(v -> {
            if (holder[0] != null) holder[0].dismiss();
        });
        root.addView(close);

        holder[0] = SheetUi.bottomSheet(act, root);
        Core.nativeDiag("chat details shown for thread " + t.id);
    }

    private static LinearLayout.LayoutParams gapLp(Activity act) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, ROW_GAP);
        return lp;
    }

    private static LinearLayout factRow(Activity act, String label,
                                        String value) {
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView name = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        name.setText(label);
        name.setLayoutParams(new LinearLayout.LayoutParams(
            UiTheme.dp(act, LABEL_W),
            LinearLayout.LayoutParams.WRAP_CONTENT));
        row.addView(name);
        TextView val = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        val.setText(value == null ? "" : value);
        row.addView(val);
        return row;
    }

    /** A fact row whose value cycles on tap (NG18 picks). */
    private static LinearLayout pickerRow(Activity act, String label,
            String value, View.OnClickListener cycle) {
        LinearLayout row = factRow(act, label, value);
        TextView val = (TextView) row.getChildAt(1);
        val.setOnClickListener(cycle);
        return row;
    }

    /** The environment's state word for the details
     *  sheet: the same words the environment screen
     *  uses, or "Unknown" when the read failed. */
    private static String linuxEnvLabel() {
        String state = LinuxEnv.stateWord();
        switch (state) {
            case "ready": return "Ready";
            case "broken": return "Broken, repair available";
            case "not_installed": return "Not installed";
            default: return "Unknown";
        }
    }

    /** The search depth words a chat can pick, in cycle order. */
    private static final String[] DEPTH_WORDS = {
        "", "instant", "deep", "deep_research", "max_research"};

    /** The image frequency words a chat can pick, in cycle order. */
    private static final String[] FREQUENCY_WORDS = {
        "", "never", "sometimes", "always"};

    private static String nextWord(String[] words, String current) {
        String cur = current == null ? "" : current;
        for (int i = 0; i < words.length; i++) {
            if (words[i].equals(cur)) {
                return words[(i + 1) % words.length];
            }
        }
        return words[0];
    }

    static String nextDepth(String current) {
        return nextWord(DEPTH_WORDS, current);
    }

    static String nextFrequency(String current) {
        return nextWord(FREQUENCY_WORDS, current);
    }

    /** Plain label for a stored search depth word. */
    public static String depthLabel(String word) {
        if (word == null || word.isEmpty()) return "App default";
        switch (word) {
            case "deep": return "Deep";
            case "deep_research": return "Deep research";
            case "max_research": return "Max research";
            default: return "Instant";
        }
    }

    /** Plain label for a stored image frequency word. */
    public static String frequencyLabel(String word) {
        if (word == null || word.isEmpty()) return "App default";
        switch (word) {
            case "never": return "Never";
            case "always": return "Always";
            default: return "Sometimes";
        }
    }

    /** Created date in plain form, or a plain note when unset. */
    public static String createdLabel(long createdMs) {
        if (createdMs <= 0) return "Not recorded";
        return new SimpleDateFormat("MMM d, yyyy, h:mm a", Locale.US)
            .format(new Date(createdMs));
    }

    /**
     * The model line for the details sheet: the app default
     * stated as such when the chat carries no override, else the
     * override's provider name and model name together.
     */
    public static String modelLabel(Context ctx, ChatStore.ThreadData t) {
        if (t.providerId == null || t.providerId.isEmpty()) {
            return DEFAULT_MODEL_LABEL;
        }
        String provider = providerName(ctx, t);
        String model = modelName(ctx, t);
        if (model.isEmpty()) return provider;
        return provider + " \u00B7 " + model;
    }

    /**
     * The chat's own model name for a row's quiet second line,
     * or an empty string when the chat rides the app default
     * (rows then show nothing extra).
     */
    public static String rowModelName(Context ctx, ChatStore.ThreadData t) {
        if (t.providerId == null || t.providerId.isEmpty()) return "";
        return modelName(ctx, t);
    }

    /**
     * The override's provider display name: the ProviderStore
     * record's name when the id names a configured provider, and
     * the on-device engine's name when it does not (a local
     * override has no provider record).
     */
    public static String providerName(Context ctx, ChatStore.ThreadData t) {
        ProviderStore.Record rec = ProviderStore.get(ctx, t.providerId);
        if (rec != null && !rec.name.isEmpty()) return rec.name;
        return ModelCatalog.PROVIDER_NAME;
    }

    /**
     * The override's model name. For a configured provider that
     * is the model id the chat carries (falling back to the
     * provider's default model). For a local override the model
     * id names a model file, resolved to its catalog title
     * through ModelCatalog; an id no catalog entry claims is
     * shown as it stands rather than hidden.
     */
    public static String modelName(Context ctx, ChatStore.ThreadData t) {
        String modelId = t.modelId == null ? "" : t.modelId;
        ProviderStore.Record rec = ProviderStore.get(ctx, t.providerId);
        if (rec != null) {
            if (!modelId.isEmpty()) return modelId;
            return rec.defaultModel == null ? "" : rec.defaultModel;
        }
        if (!modelId.isEmpty()) {
            for (ModelEntry e : ModelCatalog.load(ctx)) {
                if (modelId.equals(e.fileName) || modelId.equals(e.id)) {
                    return e.title;
                }
            }
        }
        return modelId;
    }
}
