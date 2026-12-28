package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The composer's plus sheet: a floating card anchored to the
 * left above the composer (drift 07 entry A1). Its first row is
 * the context summary in the Context & limits sheet's own
 * formats, and tapping it opens that sheet. Hairlines divide the
 * card into the reference's groups (entry A2). Slot rows dismiss
 * the sheet first, then open their placeholder screen.
 */
public final class PlusSheet {
    private PlusSheet() {}

    /** Attach actions the hosting chat screen runs: the sheet
     *  only decides whether a pick may open and why not; the
     *  host owns the system picker and the picked-file copy. */
    public interface Host {
        void onAttach(String kind);
        /** Open the skill picker sheet (KG32): attach a
         *  skill to this conversation. Hosts that are not
         *  a chat surface leave the default, and the row
         *  says so instead of opening. */
        default void onAttachSkill() {}
        /** The thread open on the hosting surface, or null
         *  when no thread is open. The attach gates and the
         *  summary window resolve the serving model from this
         *  thread, so a per-chat pick is honored instead of
         *  only the global pick. Surfaces with no thread keep
         *  the default and resolve globally, as before. */
        default ChatStore.ThreadData openThread() { return null; }
    }

    /**
     * Why an attach kind cannot open a picker right now, in
     * plain words for the row's subtitle, or an empty string
     * when the pick may open. The gates, in order: attachments
     * switched off in the multimodal config; for the file kind
     * nothing further (its content rides as text any model can
     * read); for photo and audio, the serving model is not the
     * on-device engine, or the loaded on-device session does
     * not report the sense this kind needs.
     */
    /** The effective serving entry for the open thread, or
     *  the global entry when no thread is open or the host is
     *  absent. */
    private static ModelEntry effectiveEntry(Activity act, Host host) {
        java.util.List<ModelEntry> library = ModelCatalog.loadLibrary(act);
        ModelEntry global = ModelScope.globalEntry(act, library);
        ChatStore.ThreadData open = host == null ? null : host.openThread();
        return ModelScope.resolve(act, open, global, library);
    }

    static String attachBlocker(Activity act, Host host, String kind) {
        if (!MediaConfig.get().enabled) {
            return "Attachments are switched off in the multimodal"
                + " settings.";
        }
        // A file attachment's content rides in the message as
        // text, so any serving model can read it: no on-device
        // or sense gate stands in front of the file pick. (The
        // FileImporter asks this same question for the image
        // kind when a photo arrives through the file pick.)
        if (MediaItems.KIND_FILE.equals(kind)) {
            return "";
        }
        ModelEntry effective = effectiveEntry(act, host);
        if (effective != null && effective.isRemote()) {
            return "Only the on-device model can look at attachments."
                + " Switch to it to attach.";
        }
        ChatEngine engine = App.get(act).engine();
        if (effective != null && !effective.isRemote()) {
            ModelEntry current = engine == null ? null : engine.current();
            if (current == null || effective.id == null
                    || !effective.id.equals(current.id)) {
                return "This chat's model is still loading."
                    + " Try again in a moment.";
            }
        }
        LocalProvider local = engine == null ? null : engine.localProvider();
        if (local == null || !local.isReady()) {
            if (effective != null && !effective.isRemote()) {
                return "This chat's model is still loading."
                    + " Try again in a moment.";
            }
            return "Only the on-device model can look at attachments."
                + " Switch to it to attach.";
        }
        LocalProvider.MediaSupport support = local.mediaSupport();
        if (MediaItems.KIND_IMAGE.equals(kind) && !support.vision) {
            return "This model cannot see photos. The multimodal"
                + " model can, once its vision and audio file is"
                + " on this phone.";
        }
        if (MediaItems.KIND_AUDIO.equals(kind) && !support.audio) {
            return "This model cannot hear audio. The multimodal"
                + " model can, once its vision and audio file is"
                + " on this phone.";
        }
        return "";
    }

    /**
     * The window the summary line divides by. No active provider
     * record means the on-device model is serving, so its window
     * stands. With a record, the active model's window is
     * resolved by Router.resolveWindowTokens (shipped preset
     * default first, then the models.dev catalog); 0 comes back
     * when the window is published nowhere we can read, and the
     * caller words it that way instead of borrowing a number.
     */
    private static int summaryWindow(Activity act, Host host) {
        try {
            ModelEntry effective = effectiveEntry(act, host);
            if (effective != null && effective.isRemote()) {
                ProviderStore.Record rec =
                    ProviderStore.get(act, effective.providerId);
                if (rec == null) return 0;
                return Router.resolveWindowTokens(act, rec,
                    effective.remoteModelId);
            }
            if (effective != null) {
                return LocalProvider.CTX_TOKENS;
            }
            String activeId = ProviderStore.activeId(act);
            if (activeId == null || activeId.isEmpty()) {
                return LocalProvider.CTX_TOKENS;
            }
            ProviderStore.Record rec = ProviderStore.get(act, activeId);
            if (rec == null) return LocalProvider.CTX_TOKENS;
            String modelId = ProviderStore.activeModel(act);
            if (modelId == null || modelId.isEmpty()) {
                modelId = rec.defaultModel == null ? "" : rec.defaultModel;
            }
            return Router.resolveWindowTokens(act, rec, modelId);
        } catch (Exception e) {
            Core.nativeDiag("plus sheet window lookup failed: " + e);
            return LocalProvider.CTX_TOKENS;
        }
    }

    public static void show(final Activity act, boolean hasModel,
                            String composerText) {
        show(act, hasModel, composerText, null);
    }

    public static void show(final Activity act, boolean hasModel,
                            String composerText, final Host host) {
        LinearLayout content = new LinearLayout(act);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        final Dialog[] box = new Dialog[1];

        // Context and Usage: the sheet's own wording. Before the
        // first request the reference line stands; after it, the
        // "<used> / <window> tokens used" format (entry A3). The
        // used count is the ContextSheet estimate, and the window
        // is the serving model's: the on-device window, or the
        // active provider model's window resolved the router's
        // way. A provider window nobody publishes is said so,
        // never filled in with the local number.
        int used = ContextSheet.estimatedUsedTokens(act);
        int window = summaryWindow(act, host);
        String contextSub;
        if (used <= 0) {
            contextSub = "Context usage will appear after the first request.";
        } else if (window > 0) {
            contextSub = used + " / " + ContextSheet.compact(window)
                + " tokens used";
        } else {
            contextSub = used + " tokens used \u00b7 window not published";
        }
        content.addView(contextRow(act, "Context and Usage", contextSub,
            v -> {
                dismiss(box);
                ContextSheet.show(act);
            }));

        content.addView(divider(act));

        // Attach rows: live when the serving model can take
        // the kind in. A blocked row shows the plain-words
        // reason as its subtitle and opens nothing; a live row
        // dismisses the sheet and hands the pick to the host,
        // which opens the system picker.
        content.addView(attachRow(act, box, host, MediaItems.KIND_IMAGE,
            R.drawable.ic_image, "Photo or image"));
        content.addView(attachRow(act, box, host, MediaItems.KIND_AUDIO,
            R.drawable.ic_wave, "Audio clip"));

        content.addView(attachRow(act, box, host, MediaItems.KIND_FILE,
            R.drawable.ic_file, "Any file"));

        // Attach a skill (KG32): the skill picker sheet's
        // door in this sheet, beside the file attach rows.
        // The pick attaches the skill to the conversation;
        // the send then loads it through the same slash
        // path a typed "/name" takes.
        if (host == null) {
            content.addView(row(act, R.drawable.ic_bolt,
                UiTheme.COLOR_TEXT, "Attach a skill",
                "Open a chat to attach a skill.", null, null, false));
        } else {
            content.addView(row(act, R.drawable.ic_bolt,
                UiTheme.COLOR_TEXT, "Attach a skill",
                "Pick one to load it into this chat.", null, v -> {
                    dismiss(box);
                    host.onAttachSkill();
                }, false));
        }

        content.addView(divider(act));

        // Auto send: a saved switch, live today, used by voice in
        // Phase 13. The state text is accent when ON, muted when
        // OFF (entry A10).
        boolean autoOn = UiSettings.autoSend(act);
        final TextView autoState = UiTheme.text(act, UiTheme.TEXT_SMALL,
            autoOn ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_MUTED, true);
        autoState.setText(autoOn ? "ON" : "OFF");
        LinearLayout autoRow = rowLayout(act);
        autoRow.addView(UiTheme.iconView(act, R.drawable.ic_plane,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        LinearLayout autoCol = new LinearLayout(act);
        autoCol.setOrientation(LinearLayout.VERTICAL);
        autoCol.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView autoTitle = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        autoTitle.setText("Auto send");
        autoCol.addView(autoTitle);
        TextView autoSub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        autoSub.setText("Send the prompt automatically once you stop speaking, without waiting for the send button.");
        autoCol.addView(autoSub);
        autoRow.addView(autoCol);
        autoRow.addView(autoState);
        // A tap dismisses the sheet first, then flips the
        // setting, matching the reference row (entry A10). The
        // stored setting itself does not change.
        autoRow.setOnClickListener(v -> {
            dismiss(box);
            boolean on = !UiSettings.autoSend(act);
            UiSettings.setAutoSend(act, on);
            Core.nativeDiag("auto send set to " + on);
        });
        content.addView(autoRow);

        content.addView(divider(act));

        // Live Mode: in the reference the row sits after Auto
        // send, divider above, titled "Live Mode" with subtitle
        // "Experimental" and the four bar Live glyph (entry A8).
        // Ours is the honest slot note, same as the Settings
        // row: Live Mode is not built yet, so the row opens the
        // slot note with no phase claim, not a working toggle.
        // The ic_wave glyph is the sheet's four bar wave mark,
        // the same icon the Settings Live Mode row uses.
        content.addView(row(act, R.drawable.ic_wave,
            UiTheme.COLOR_TEXT, "Live Mode", "Experimental", null, v -> {
                dismiss(box);
                SlotActivity.open(act, "Live Mode", "No phase in the plan",
                    "Live Mode is not built yet. It is a hands-free voice mode on a fast model. Voice today is dictation and spoken replies, under Voice and speech.");
            }, false));

        content.addView(divider(act));

        // Schedule message follows the composer state exactly
        // (entry A6, captures 17 and 50). Empty composer: the
        // whole row container is disabled, with the subtitle
        // "Write a message first". Text present: the row is
        // enabled at full brightness with no subtitle at all,
        // and tapping it opens the labeled slot for the feature.
        boolean hasText = composerText != null
            && !composerText.trim().isEmpty();
        if (hasText) {
            content.addView(row(act, R.drawable.ic_clock,
                UiTheme.COLOR_TEXT, "Schedule message", null, null, v -> {
                    dismiss(box);
                    SlotActivity.open(act, "Schedule message", "Phase 6",
                        "Scheduling a message to send later arrives with the tool set in Phase 6.");
                }, false));
        } else {
            View schedule = row(act, R.drawable.ic_clock,
                UiTheme.COLOR_MUTED, "Schedule message",
                "Write a message first", null, null, true);
            schedule.setEnabled(false);
            content.addView(schedule);
        }

        box[0] = SheetUi.leftCard(act, content);
    }

    private static void dismiss(Dialog[] box) {
        if (box[0] != null) box[0].dismiss();
    }

    /**
     * One attach row. When the kind is blocked (or the host
     * cannot take a pick, as on the home surface), the row
     * carries the reason as its subtitle and has no click
     * action; when it is live, the subtitle is empty and a tap
     * dismisses the sheet and starts the host's pick.
     */
    private static View attachRow(final Activity act, final Dialog[] box,
                                  final Host host, final String kind,
                                  int iconRes, String title) {
        String blocker = host == null
            ? "Open a chat to attach a file."
            : attachBlocker(act, host, kind);
        if (!blocker.isEmpty()) {
            return row(act, iconRes, UiTheme.COLOR_TEXT, title, blocker,
                null, null, false);
        }
        return row(act, iconRes, UiTheme.COLOR_TEXT, title, null, null,
            v -> {
                dismiss(box);
                host.onAttach(kind);
            }, false);
    }

    private static View divider(Activity act) {
        View line = new View(act);
        line.setBackgroundColor(UiTheme.COLOR_EDGE);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, UiTheme.dp(act, 1));
        line.setLayoutParams(lp);
        return line;
    }

    private static LinearLayout rowLayout(Activity act) {
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(0, UiTheme.dp(act, UiTheme.ROW_PAD_V),
            0, UiTheme.dp(act, UiTheme.ROW_PAD_V));
        row.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));
        return row;
    }

    /**
     * The context row: its icon is the two-tone ring drawable
     * (grey ring, light-blue arc, entry A7), so it is added
     * without a color tint.
     */
    private static View contextRow(Activity act, String title, String subtitle,
                                   View.OnClickListener click) {
        LinearLayout row = rowLayout(act);
        android.widget.ImageView icon = new android.widget.ImageView(act);
        icon.setImageResource(R.drawable.ic_context_ring);
        int s = UiTheme.dp(act, UiTheme.ICON_GLYPH);
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(s, s);
        ilp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
        icon.setLayoutParams(ilp);
        row.addView(icon);

        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(title);
        col.addView(t);
        TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText(subtitle);
        col.addView(sub);
        row.addView(col);
        if (click != null) row.setOnClickListener(click);
        return row;
    }

    private static View row(Activity act, int iconRes, int iconTint,
                            String title, String subtitle, String rightText,
                            View.OnClickListener click, boolean muted) {
        LinearLayout row = rowLayout(act);
        android.widget.ImageView icon = UiTheme.iconView(act, iconRes,
            UiTheme.ICON_GLYPH, iconTint);
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, UiTheme.ICON_GLYPH),
            UiTheme.dp(act, UiTheme.ICON_GLYPH));
        ilp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
        icon.setLayoutParams(ilp);
        row.addView(icon);

        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            muted ? UiTheme.COLOR_MUTED : UiTheme.COLOR_TEXT, false);
        t.setText(title);
        col.addView(t);
        if (subtitle != null) {
            TextView s = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            s.setText(subtitle);
            col.addView(s);
        }
        row.addView(col);

        if (rightText != null) {
            TextView r = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, true);
            r.setText(rightText);
            row.addView(r);
        }
        if (click != null) row.setOnClickListener(click);
        return row;
    }
}
