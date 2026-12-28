package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.os.Handler;
import android.os.Looper;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.text.SimpleDateFormat;
import java.util.Calendar;
import java.util.Iterator;
import java.util.Locale;

/**
 * The approval prompt for tool asks (Phase 7), replacing the
 * Phase 6 interim prompt. When an agent session parks on an
 * await_tool_approval action, this bottom sheet is what the
 * human sees, in the SheetUi sheet family like the other
 * sheets. Every tool ask uses this prompt and no other.
 *
 * When the action carries a "prompt" object from the core, the
 * sheet renders it as given: its title, its "what" line, the
 * app it names, and its "changes" text verbatim. Without one it
 * falls back to the older rendering: a plain title for the
 * tool, the session's reason, and the call's key arguments in
 * plain words.
 *
 * The answers are decision words, not booleans: "allow_once"
 * and "deny_once" always; "always_allow" and "always_deny"
 * only when the action says a standing answer is offered. When
 * the action carries an expiry above zero, a timer answers
 * "expired" at that many seconds if no answer came first. A
 * dismissal (back press or a tap outside) answers "deny_once":
 * an ask that was never answered is never an allow.
 */
public final class ApprovalPrompt {
    private ApprovalPrompt() {}

    public interface Callback {
        void onAnswer(String decision);
    }

    public static final String DECISION_ALLOW_ONCE = "allow_once";
    public static final String DECISION_DENY_ONCE = "deny_once";
    public static final String DECISION_ALWAYS_ALLOW = "always_allow";
    public static final String DECISION_ALWAYS_DENY = "always_deny";
    public static final String DECISION_EXPIRED = "expired";

    public static final String BTN_ALLOW_ONCE = "Allow once";
    public static final String BTN_NOT_NOW = "Not now";
    public static final String BTN_ALWAYS_ALLOW = "Always allow";
    public static final String BTN_ALWAYS_DENY = "Always deny";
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
     * "arguments": {...}, "reason": "...", "class": ...,
     * "prompt": {...}, "standing_offered": bool,
     * "expires_secs": long}). Exactly one onAnswer call fires,
     * with one of the decision words above.
     */
    public static void show(Activity activity, JSONObject action,
                            final Callback cb) {
        final JSONObject safe = action == null ? new JSONObject() : action;
        String tool = safe.optString("tool", "");
        JSONObject args = safe.optJSONObject("arguments");
        if (args == null) args = new JSONObject();
        JSONObject prompt = safe.optJSONObject("prompt");
        boolean standingOffered = safe.optBoolean("standing_offered", false);
        long expiresSecs = safe.optLong("expires_secs", 0);

        final boolean[] answered = {false};
        final Dialog[] box = {null};
        final Handler timer = new Handler(Looper.getMainLooper());
        final Runnable expire = new Runnable() {
            @Override public void run() {
                if (answered[0]) return;
                answered[0] = true;
                if (box[0] != null) box[0].dismiss();
                if (cb != null) cb.onAnswer(DECISION_EXPIRED);
            }
        };
        final Runnable denyOnce = new Runnable() {
            @Override public void run() {
                answer(answered, timer, expire, box, cb,
                    DECISION_DENY_ONCE);
            }
        };

        LinearLayout content = new LinearLayout(activity);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(activity, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(activity, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(prompt != null
            ? prompt.optString("title", titleFor(tool, args))
            : titleFor(tool, args));
        content.addView(title);

        String bodyText = prompt != null
            ? promptBody(prompt) : bodyFor(safe, tool, args);
        if (!bodyText.isEmpty()) {
            TextView body = UiTheme.text(activity, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_TEXT, false);
            body.setText(bodyText);
            body.setLineSpacing(0, 1.3f);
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

        actions.addView(plainButton(activity, BTN_NOT_NOW,
            v -> denyOnce.run()));
        actions.addView(SheetUi.hSpacer(activity));
        actions.addView(pillButton(activity, BTN_ALLOW_ONCE,
            v -> answer(answered, timer, expire, box, cb,
                DECISION_ALLOW_ONCE)));
        content.addView(actions);

        if (standingOffered) {
            LinearLayout standing = new LinearLayout(activity);
            standing.setOrientation(LinearLayout.HORIZONTAL);
            standing.setGravity(Gravity.CENTER_VERTICAL);
            LinearLayout.LayoutParams standingLp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            standingLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
            standing.setLayoutParams(standingLp);
            standing.addView(plainButton(activity, BTN_ALWAYS_DENY,
                v -> answer(answered, timer, expire, box, cb,
                    DECISION_ALWAYS_DENY)));
            standing.addView(SheetUi.hSpacer(activity));
            standing.addView(pillButton(activity, BTN_ALWAYS_ALLOW,
                v -> answer(answered, timer, expire, box, cb,
                    DECISION_ALWAYS_ALLOW)));
            content.addView(standing);
        }

        box[0] = SheetUi.bottomSheet(activity, content);
        box[0].setOnCancelListener(d -> denyOnce.run());
        if (expiresSecs > 0) {
            timer.postDelayed(expire, expiresSecs * 1000L);
        }
    }

    /** The one answer path: the first answer wins, the timer
     *  is disarmed, the sheet closes, and the decision word
     *  goes to the callback. */
    private static void answer(boolean[] answered, Handler timer,
                               Runnable expire, Dialog[] box,
                               Callback cb, String decision) {
        if (answered[0]) return;
        answered[0] = true;
        timer.removeCallbacks(expire);
        if (box[0] != null) box[0].dismiss();
        if (cb != null) cb.onAnswer(decision);
    }

    private static TextView plainButton(Activity activity, String label,
                                        View.OnClickListener onClick) {
        TextView btn = UiTheme.text(activity, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        btn.setText(label);
        btn.setContentDescription(label);
        int p = UiTheme.dp(activity, UiTheme.GAP);
        btn.setPadding(p, p, p, p);
        btn.setOnClickListener(onClick);
        return btn;
    }

    private static LinearLayout pillButton(Activity activity, String label,
                                           View.OnClickListener onClick) {
        LinearLayout btn = new LinearLayout(activity);
        btn.setOrientation(LinearLayout.HORIZONTAL);
        btn.setGravity(Gravity.CENTER);
        btn.setBackground(UiTheme.pill(activity, UiTheme.COLOR_ACCENT));
        btn.setPadding(UiTheme.dp(activity, BTN_PAD_H),
            UiTheme.dp(activity, BTN_PAD_V),
            UiTheme.dp(activity, BTN_PAD_H),
            UiTheme.dp(activity, BTN_PAD_V));
        btn.setContentDescription(label);
        TextView text = UiTheme.text(activity, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ON_ACCENT, true);
        text.setText(label);
        btn.addView(text);
        btn.setOnClickListener(onClick);
        return btn;
    }

    /** The prompt object's body, as the core wrote it: what is
     *  being asked, the app it names, and the changes text
     *  verbatim (a string as it stands, a list one line each). */
    private static String promptBody(JSONObject prompt) {
        StringBuilder sb = new StringBuilder();
        addLine(sb, "", prompt.optString("what", ""));
        String appLabel = prompt.optString("app_label", "");
        if (!appLabel.isEmpty()) addLine(sb, "App", appLabel);
        Object changes = prompt.opt("changes");
        if (changes instanceof JSONArray) {
            JSONArray arr = (JSONArray) changes;
            for (int i = 0; i < arr.length(); i++) {
                String line = arr.optString(i, "");
                if (!line.isEmpty()) addLine(sb, "", line);
            }
        } else if (changes != null && changes != JSONObject.NULL) {
            String text = String.valueOf(changes);
            if (!text.isEmpty()) addLine(sb, "", text);
        }
        return sb.toString();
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

    /** The fallback body: the session's reason first, then the
     *  call's key arguments in plain words. */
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
        if (label != null && !label.isEmpty()) {
            sb.append(label).append(": ");
        }
        sb.append(value);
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
