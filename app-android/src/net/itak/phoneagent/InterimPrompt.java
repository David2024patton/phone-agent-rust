package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONObject;

import java.text.SimpleDateFormat;
import java.util.Calendar;
import java.util.Iterator;
import java.util.Locale;

/**
 * The ONE interim approval prompt for tool asks in Phase 6
 * (Lane F). When an agent session parks on an
 * await_tool_approval action, this bottom sheet is what the
 * human sees: a title naming the tool in plain words, a body
 * with the session's reason plus the call's key arguments
 * rendered plainly, and two answers, "Allow once" and
 * "Not now". Built once here, in the SheetUi sheet family like
 * the other sheets; every tool ask uses this prompt and no
 * other. A dismissal (back press or a tap outside) answers
 * false, the same as "Not now": an ask that was never answered
 * is never an allow.
 */
public final class InterimPrompt {
    private InterimPrompt() {}

    public interface Callback {
        void onAnswer(boolean allow);
    }

    public static final String BTN_ALLOW_ONCE = "Allow once";
    public static final String BTN_NOT_NOW = "Not now";
    public static final String FALLBACK_TITLE = "Allow this tool call?";

    /** Standing sentence for a location ask: the location is
     *  approximate and it leaves the phone with the request. */
    public static final String LOCATION_NOTE =
        "The location is approximate, and it leaves this phone "
        + "as part of this request.";

    private static final int BTN_PAD_H = 20;
    private static final int BTN_PAD_V = 12;

    /**
     * Shows the prompt for one parked tool ask action
     * ({"action": "await_tool_approval", "tool": name,
     * "arguments": {...}, "reason": "...", "class": ...}).
     * Exactly one onAnswer call fires: true for Allow once,
     * false for Not now, a back press, or a tap outside.
     */
    public static void show(Activity activity, JSONObject action,
                            final Callback cb) {
        final JSONObject safe = action == null ? new JSONObject() : action;
        String tool = safe.optString("tool", "");
        JSONObject args = safe.optJSONObject("arguments");
        if (args == null) args = new JSONObject();

        final boolean[] answered = {false};
        final Dialog[] box = {null};
        final Runnable denyOnce = new Runnable() {
            @Override public void run() {
                if (!answered[0]) {
                    answered[0] = true;
                    if (cb != null) cb.onAnswer(false);
                }
            }
        };

        LinearLayout content = new LinearLayout(activity);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(activity, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(activity, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(titleFor(tool, args));
        content.addView(title);

        String bodyText = bodyFor(safe, tool, args);
        if (!bodyText.isEmpty()) {
            TextView body = UiTheme.text(activity, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_TEXT, false);
            body.setText(bodyText);
            LinearLayout.LayoutParams bodyLp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            bodyLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
            body.setLayoutParams(bodyLp);
            content.addView(body);
        }

        LinearLayout actions = new LinearLayout(activity);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        actions.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams actionsLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        actionsLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
        actions.setLayoutParams(actionsLp);

        TextView notNow = UiTheme.text(activity, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        notNow.setText(BTN_NOT_NOW);
        notNow.setContentDescription(BTN_NOT_NOW);
        int p2 = UiTheme.dp(activity, UiTheme.GAP);
        notNow.setPadding(p2, p2, p2, p2);
        notNow.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                if (box[0] != null) box[0].dismiss();
                denyOnce.run();
            }
        });
        actions.addView(notNow);
        actions.addView(SheetUi.hSpacer(activity));

        LinearLayout allowBtn = new LinearLayout(activity);
        allowBtn.setOrientation(LinearLayout.HORIZONTAL);
        allowBtn.setGravity(Gravity.CENTER);
        allowBtn.setBackground(UiTheme.pill(activity, UiTheme.COLOR_ACCENT));
        allowBtn.setPadding(UiTheme.dp(activity, BTN_PAD_H),
            UiTheme.dp(activity, BTN_PAD_V),
            UiTheme.dp(activity, BTN_PAD_H),
            UiTheme.dp(activity, BTN_PAD_V));
        allowBtn.setContentDescription(BTN_ALLOW_ONCE);
        TextView allowText = UiTheme.text(activity, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ON_ACCENT, true);
        allowText.setText(BTN_ALLOW_ONCE);
        allowBtn.addView(allowText);
        allowBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                if (answered[0]) return;
                answered[0] = true;
                if (box[0] != null) box[0].dismiss();
                if (cb != null) cb.onAnswer(true);
            }
        });
        actions.addView(allowBtn);
        content.addView(actions);

        box[0] = SheetUi.bottomSheet(activity, content);
        box[0].setOnCancelListener(d -> denyOnce.run());
    }

    /** The plain-words title for a tool, from the fixed map;
     *  the generic title covers anything unmapped. */
    static String titleFor(String tool, JSONObject args) {
        if ("set_alarm".equals(tool)) return "Set an alarm?";
        if ("get_location".equals(tool)) {
            return "Share your approximate location?";
        }
        if ("open_app".equals(tool)) {
            String target = args.optString("target",
                args.optString("url", ""));
            if (target.startsWith("http://")
                    || target.startsWith("https://")) {
                return "Open this link?";
            }
            return "Open an app?";
        }
        if ("draft_email".equals(tool)) return "Draft an email?";
        if ("draft_sms".equals(tool)) return "Draft a message?";
        if ("set_reminder".equals(tool)) return "Add a reminder?";
        if ("read_url".equals(tool)) return "Read this page?";
        if ("web_search".equals(tool)) return "Search the web?";
        if ("get_time".equals(tool)) return "Check the time?";
        if ("calculate".equals(tool)) return "Do this calculation?";
        return FALLBACK_TITLE;
    }

    /** The body: the session's reason first, then the call's
     *  key arguments in plain words. */
    static String bodyFor(JSONObject action, String tool, JSONObject args) {
        StringBuilder sb = new StringBuilder();
        String reason = action.optString("reason", "");
        if (!reason.isEmpty()) sb.append(reason);
        String detail = detailFor(tool, args);
        if (!detail.isEmpty()) {
            if (sb.length() > 0) sb.append("\n\n");
            sb.append(detail);
        }
        return sb.toString();
    }

    private static String detailFor(String tool, JSONObject args) {
        if ("get_location".equals(tool)) return LOCATION_NOTE;
        if ("set_alarm".equals(tool)) {
            int hour = args.optInt("hour", -1);
            if (hour < 0) return genericArgs(args);
            Calendar when = Calendar.getInstance();
            when.set(Calendar.HOUR_OF_DAY, hour);
            when.set(Calendar.MINUTE, args.optInt("minutes", 0));
            String line = "Time: " + new SimpleDateFormat("h:mm a",
                Locale.US).format(when.getTime());
            String label = args.optString("label",
                args.optString("message", ""));
            if (!label.isEmpty()) line += "\nLabel: " + label;
            return line;
        }
        if ("read_url".equals(tool)) {
            String url = args.optString("url", "");
            return url.isEmpty() ? genericArgs(args) : url;
        }
        if ("web_search".equals(tool)) {
            String q = args.optString("query", "");
            return q.isEmpty() ? genericArgs(args) : q;
        }
        if ("open_app".equals(tool)) {
            String target = args.optString("target",
                args.optString("url", ""));
            return target.isEmpty() ? genericArgs(args) : target;
        }
        if ("draft_email".equals(tool)) {
            StringBuilder sb = new StringBuilder();
            addLine(sb, "To", args.optString("to",
                args.optString("address", "")));
            addLine(sb, "Subject", args.optString("subject", ""));
            return sb.length() > 0 ? sb.toString() : genericArgs(args);
        }
        if ("draft_sms".equals(tool)) {
            String to = args.optString("to",
                args.optString("address", ""));
            return to.isEmpty() ? genericArgs(args) : "To: " + to;
        }
        if ("set_reminder".equals(tool)) {
            String title = args.optString("title", "");
            return title.isEmpty() ? genericArgs(args) : title;
        }
        return genericArgs(args);
    }

    private static void addLine(StringBuilder sb, String label,
                                String value) {
        if (value == null || value.isEmpty()) return;
        if (sb.length() > 0) sb.append('\n');
        sb.append(label).append(": ").append(value);
    }

    /** Every argument on its own plain line, for tools with no
     *  specific rendering above. */
    private static String genericArgs(JSONObject args) {
        StringBuilder sb = new StringBuilder();
        Iterator<String> keys = args.keys();
        while (keys.hasNext()) {
            String k = keys.next();
            Object v = args.opt(k);
            if (v == null) continue;
            if (sb.length() > 0) sb.append('\n');
            sb.append(k).append(": ").append(String.valueOf(v));
        }
        return sb.toString();
    }
}
