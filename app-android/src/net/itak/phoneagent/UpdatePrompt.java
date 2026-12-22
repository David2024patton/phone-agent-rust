package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/**
 * The launch update pop-up. When the start-of-app check finds a
 * newer version on the feed, this pop-up announces it on its own:
 * nobody should have to go hunting in a menu for an update
 * (David's order, 2026-12-20). It is built on the SheetUi sheet
 * family, the dark floating card the rest of the app uses, not a
 * stock platform dialog. "Update now" hands back to the caller,
 * which runs the one existing updater flow (the same one the
 * Check for updates menu item runs). "Later" dismisses for this
 * launch only. All copy lives here as named constants.
 */
public final class UpdatePrompt {
    private UpdatePrompt() {}

    public static final String TITLE = "Update available";
    public static final String BODY_READY = "Version %s is ready.";
    public static final String BTN_UPDATE_NOW = "Update now";
    public static final String BTN_LATER = "Later";

    public static final String TITLE_REFUSED = "Update refused";
    public static final String BTN_OK = "OK";

    // The body scroll area never grows past this height, however
    // long the release notes run; shorter notes take only the
    // height they need.
    private static final int BODY_MAX_H = 320;
    private static final int BTN_PAD_H = 20;
    private static final int BTN_PAD_V = 12;

    /**
     * Show the pop-up. Exactly one of the two runnables runs:
     * onUpdateNow for the Update now button, onLater for the
     * Later button, a back press, or a tap outside.
     */
    public static void show(Activity activity, String versionName, String notes,
                            Runnable onUpdateNow, Runnable onLater) {
        String bodyText = String.format(BODY_READY, versionName);
        if (notes != null && !notes.isEmpty()) bodyText += "\n\n" + notes;
        final boolean[] answered = {false};
        final Dialog[] box = {null};
        Runnable laterOnce = () -> {
            if (!answered[0]) { answered[0] = true; onLater.run(); }
        };

        LinearLayout content = new LinearLayout(activity);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(activity, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(activity, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(TITLE);
        content.addView(title);

        TextView body = UiTheme.text(activity, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        body.setText(bodyText);
        final ScrollView scroll = new ScrollView(activity);
        scroll.addView(body);
        LinearLayout.LayoutParams scrollLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        scrollLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
        scroll.setLayoutParams(scrollLp);
        content.addView(scroll);
        // Cap the scroll area once it has measured: release notes
        // can run long, and the card must stay a card.
        final int bodyMax = UiTheme.dp(activity, BODY_MAX_H);
        scroll.post(() -> {
            if (body.getHeight() > bodyMax
                    && scroll.getLayoutParams().height
                        != bodyMax) {
                LinearLayout.LayoutParams lp =
                    (LinearLayout.LayoutParams) scroll.getLayoutParams();
                lp.height = bodyMax;
                scroll.setLayoutParams(lp);
            }
        });

        LinearLayout actions = new LinearLayout(activity);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        actions.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams actionsLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        actionsLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
        actions.setLayoutParams(actionsLp);

        TextView later = UiTheme.text(activity, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        later.setText(BTN_LATER);
        later.setContentDescription(BTN_LATER);
        int lp2 = UiTheme.dp(activity, UiTheme.GAP);
        later.setPadding(lp2, lp2, lp2, lp2);
        later.setOnClickListener(v -> {
            if (box[0] != null) box[0].dismiss();
            laterOnce.run();
        });
        actions.addView(later);
        actions.addView(SheetUi.hSpacer(activity));

        LinearLayout updateBtn = new LinearLayout(activity);
        updateBtn.setOrientation(LinearLayout.HORIZONTAL);
        updateBtn.setGravity(Gravity.CENTER);
        updateBtn.setBackground(UiTheme.pill(activity, UiTheme.COLOR_ACCENT));
        updateBtn.setPadding(UiTheme.dp(activity, BTN_PAD_H),
            UiTheme.dp(activity, BTN_PAD_V),
            UiTheme.dp(activity, BTN_PAD_H),
            UiTheme.dp(activity, BTN_PAD_V));
        updateBtn.setContentDescription(BTN_UPDATE_NOW);
        TextView updateText = UiTheme.text(activity, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ON_ACCENT, true);
        updateText.setText(BTN_UPDATE_NOW);
        updateBtn.addView(updateText);
        updateBtn.setOnClickListener(v -> {
            if (answered[0]) return;
            answered[0] = true;
            if (box[0] != null) box[0].dismiss();
            onUpdateNow.run();
        });
        actions.addView(updateBtn);
        content.addView(actions);

        box[0] = SheetUi.cardSheet(activity, content);
        // A back press or a tap on the scrim is a Later, exactly
        // as the old dialog's cancel was.
        box[0].setOnCancelListener(d -> laterOnce.run());
    }

    /**
     * The refusal pop-up: an update was downloaded (or offered)
     * and did not check out. The reason, in plain words, is the
     * body; the one OK button dismisses. Callers on other
     * threads post to the UI thread first (Updater does).
     */
    public static void showRefused(Activity activity, String reason) {
        final Dialog[] box = {null};

        LinearLayout content = new LinearLayout(activity);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(activity, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(activity, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(TITLE_REFUSED);
        content.addView(title);

        TextView body = UiTheme.text(activity, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        body.setText(reason);
        LinearLayout.LayoutParams bodyLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        bodyLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
        body.setLayoutParams(bodyLp);
        content.addView(body);

        LinearLayout actions = new LinearLayout(activity);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        actions.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams actionsLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        actionsLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
        actions.setLayoutParams(actionsLp);
        actions.addView(SheetUi.hSpacer(activity));

        LinearLayout okBtn = new LinearLayout(activity);
        okBtn.setOrientation(LinearLayout.HORIZONTAL);
        okBtn.setGravity(Gravity.CENTER);
        okBtn.setBackground(UiTheme.pill(activity, UiTheme.COLOR_ACCENT));
        okBtn.setPadding(UiTheme.dp(activity, BTN_PAD_H),
            UiTheme.dp(activity, BTN_PAD_V),
            UiTheme.dp(activity, BTN_PAD_H),
            UiTheme.dp(activity, BTN_PAD_V));
        okBtn.setContentDescription(BTN_OK);
        TextView okText = UiTheme.text(activity, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ON_ACCENT, true);
        okText.setText(BTN_OK);
        okBtn.addView(okText);
        okBtn.setOnClickListener(v -> {
            if (box[0] != null) box[0].dismiss();
        });
        actions.addView(okBtn);
        content.addView(actions);

        box[0] = SheetUi.cardSheet(activity, content);
    }
}
