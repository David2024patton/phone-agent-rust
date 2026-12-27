package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The morning brief card (Phase 21 step 2): the first
 * card on the Assistant home once the day's brief time
 * has passed. It renders one assembled brief exactly as
 * the core built it (core/29-brief, gathered through
 * BriefInput): a title naming the brief and its date, a
 * line naming the Pro the brief speaks as, the brief's
 * lines, and two named actions.
 *
 * The actions:
 *
 * - "Read it to me" speaks the brief's speech text
 *   through TtsSpeaker, the shell side of
 *   core/06-voice-out, the same path the reply speak
 *   button uses. When the speaker is unavailable its
 *   plain-words reason is shown in a popup, never as a
 *   small inline line.
 * - "Rebuild brief" is the named reassembly action: it
 *   calls BriefInput.rebuildBrief and re-renders the
 *   card with the fresh brief. Reassembly is never a
 *   silent refresh; nothing in this card rebuilds on a
 *   timer, a resume, or a scroll.
 *
 * Under the brief, the active Pro's starters are offered
 * as tappable rows, as they are offered on the new chat
 * surface today; a tap hands the starter text to the
 * host, which opens a new chat sending it.
 *
 * Telemetry: showing, rebuilding, and speaking the brief
 * each send one pulse with the event name only
 * (brief_shown, brief_rebuilt, brief_spoken) through the
 * app telemetry channel. Brief text never rides a pulse.
 */
public final class BriefCard {
    private BriefCard() {}

    /** What the host does with a tapped starter. */
    public interface StarterListener {
        void onStarter(String text);
    }

    /** What the host does after a rebuild lands: it
     *  re-renders its body, this card included. */
    public interface RebuiltListener {
        void onRebuilt();
    }

    private static void pulse(String event) {
        try { Core.nativePulse(event); } catch (Throwable ignored) {}
    }

    private static void diag(String msg) {
        try { Core.nativeDiag(msg); } catch (Throwable ignored) {}
    }

    /** Build the card for one brief, or null when there
     *  is no brief to show. */
    public static View build(final Activity act,
                             final BriefInput.BriefData data,
                             final StarterListener starters,
                             final RebuiltListener rebuilt) {
        if (data == null) return null;
        pulse("brief_shown");
        LinearLayout card = new LinearLayout(act);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(UiTheme.roundedEdge(act,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE, 14, false));
        int pad = UiTheme.dp(act, 14);
        card.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Morning brief, " + data.date);
        card.addView(title);

        TextView from = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        from.setText("From " + data.palName + ", your Assistant.");
        card.addView(from, gapLp(act));

        for (String line : data.lines) {
            if (line == null || line.isEmpty()) continue;
            TextView row = UiTheme.text(act, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            row.setText(line);
            card.addView(row, gapLp(act));
        }

        LinearLayout actions = new LinearLayout(act);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        actions.addView(actionChip(act, "Read it to me", v -> {
            pulse("brief_spoken");
            speak(act, data.speechText);
        }));
        LinearLayout.LayoutParams second = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        second.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        actions.addView(actionChip(act, "Rebuild brief", v -> {
            BriefInput.BriefData fresh =
                BriefInput.rebuildBrief(act);
            if (fresh != null) {
                pulse("brief_rebuilt");
                if (rebuilt != null) rebuilt.onRebuilt();
            } else {
                diag("brief: rebuild asked, the core showed no brief");
            }
        }), second);
        card.addView(actions, gapLp(act));

        if (!data.starters.isEmpty()) {
            TextView head = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, true);
            head.setText("Start the day");
            card.addView(head, gapLp(act));
            for (final String starter : data.starters) {
                TextView row = UiTheme.text(act, UiTheme.TEXT_BODY,
                    UiTheme.COLOR_ACCENT, false);
                row.setText(starter);
                row.setOnClickListener(v -> {
                    if (starters != null) starters.onStarter(starter);
                });
                card.addView(row, gapLp(act));
            }
        }
        return card;
    }

    private static LinearLayout.LayoutParams gapLp(Activity act) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        return lp;
    }

    private static TextView actionChip(Activity act, String label,
                                       View.OnClickListener onTap) {
        TextView chip = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        chip.setText(label);
        chip.setBackground(UiTheme.pill(act, UiTheme.COLOR_SEG_SELECTED));
        int h = UiTheme.dp(act, 12);
        int v = UiTheme.dp(act, 8);
        chip.setPadding(h, v, h, v);
        chip.setOnClickListener(onTap);
        return chip;
    }

    /** Speak the brief through the shared speaker, the
     *  reply speak path: an unavailable speaker answers
     *  with its plain-words reason in a popup. */
    private static void speak(final Activity act, final String text) {
        if (text == null || text.trim().isEmpty()) return;
        TtsSpeaker speaker = TtsSpeaker.get(act);
        speaker.ensureReady(s -> {
            if (!s.speak(text)) {
                String reason = s.unavailableReason();
                if (reason == null || reason.isEmpty()) {
                    reason = "Speech is not ready yet.";
                }
                if (!act.isFinishing()) {
                    new AlertDialog.Builder(act)
                        .setMessage(reason)
                        .setPositiveButton("OK", null)
                        .show();
                }
            }
        });
    }
}
