package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONObject;

/**
 * The GitLab sign-in sheet, in the app's sheet family
 * (SheetUi.cardSheet, the UpdatePrompt pattern). On open it
 * asks the core for a Device Flow code on a background thread,
 * shows the user code large with a Copy button and a button
 * that opens the verification page, and polls the core at the
 * interval the server returned until the code is used, runs
 * out, or the sheet is cancelled.
 *
 * Polling rules, from the Device Flow contract: never faster
 * than 5 seconds, add 5 seconds on a slow_down answer, and
 * stop at the code lifetime (900 seconds unless the response
 * says otherwise). Cancel stops polling and closes.
 *
 * A poll that fails transiently (the call itself failed, or
 * the answer arrived in a shape that could not be read)
 * does not end the sign-in: the sheet keeps polling until
 * the code's own deadline, showing a waiting line that
 * names the trouble. Only expired and denied answers end
 * it early, plus the consecutive failure cap from settings
 * (gitlab_poll_max_consecutive_errors, carried in each poll
 * reply; DEFAULT_POLL_MAX_ERRORS is the sheet's fallback
 * copy of its default): that many transient failures in a
 * row ends the sign-in with the UNREACHABLE_END line. Any
 * readable answer resets the count.
 *
 * On done, the token (and the refresh token, when one comes
 * back) goes to KeyVault only, the login is fetched with a
 * health check and saved with the granted scopes in ordinary
 * preferences, and the connector screen refreshes. The token
 * and the device code are never logged, never put in a
 * diagnostic line, and never shown.
 */
public final class GitlabSignInSheet {
    private GitlabSignInSheet() {}

    public static final String TITLE = "Connect GitLab";
    public static final String WAITING =
        "Waiting for you to enter the code on GitLab. This sheet "
            + "checks on its own and closes when the sign-in "
            + "finishes.";
    public static final String LOADING = "Asking GitLab for a code...";
    public static final String EXPIRED =
        "That code ran out before it was used. Codes last about "
            + "15 minutes.";
    public static final String DENIED =
        "The sign-in was declined on GitLab's side. Nothing was "
            + "connected.";
    public static final String WAITING_UNREACHABLE =
        "Still waiting for you to enter the code on GitLab. "
            + "GitLab could not be reached just now, so this "
            + "sheet keeps checking.";
    public static final String WAITING_UNREADABLE =
        "Still waiting for you to enter the code on GitLab. "
            + "The last answer from GitLab could not be read, "
            + "so this sheet keeps checking.";
    public static final String UNREACHABLE_END =
        "GitLab could not be reached readably after several "
            + "tries. Nothing was connected. Check the "
            + "connection and try again.";
    public static final String BTN_COPY = "Copy code";
    public static final String BTN_OPEN = "Open GitLab verification page";
    public static final String BTN_CANCEL = "Cancel";
    public static final String BTN_TRY_AGAIN = "Try again";
    public static final String BTN_CLOSE = "Close";
    public static final String FALLBACK_VERIFY_URI =
        "https://gitlab.com/oauth/device";

    /** Fallback copy of the gitlab_poll_max_consecutive_errors
     *  settings default, used until a poll reply carries the
     *  live value. */
    private static final int DEFAULT_POLL_MAX_ERRORS = 6;
    private static final int MIN_INTERVAL_SECS = 5;
    private static final int SLOW_DOWN_ADD_SECS = 5;
    private static final int DEFAULT_LIFETIME_SECS = 900;
    private static final int CODE_TEXT_SP = 34;
    private static final int BTN_PAD_H = 20;
    private static final int BTN_PAD_V = 12;
    private static final int SLEEP_SLICE_MS = 500;

    /** One sheet run's mutable state, shared between the UI
     *  thread and the polling thread. */
    private static final class State {
        volatile boolean cancelled = false;
        volatile boolean settled = false;
        /** Transient poll failures in a row, and the cap
         *  from settings that ends the sign-in when they
         *  reach it. */
        volatile int consecutiveErrors = 0;
        volatile int maxErrors = DEFAULT_POLL_MAX_ERRORS;
        Dialog box;
        TextView status;
        TextView codeView;
        LinearLayout codeActions;
        TextView tryAgainBtn;
        String verifyUri = FALLBACK_VERIFY_URI;
    }

    /**
     * Shows the sheet and starts the flow. onSignedIn runs on
     * the UI thread after a successful sign-in, so the caller
     * can refresh its screen.
     */
    public static void show(final Activity activity,
                            final Runnable onSignedIn) {
        final State st = new State();

        LinearLayout content = new LinearLayout(activity);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(activity, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(activity, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(TITLE);
        content.addView(title);

        st.status = UiTheme.text(activity, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        st.status.setText(LOADING);
        content.addView(gapped(activity, st.status));

        st.codeView = UiTheme.text(activity, CODE_TEXT_SP,
            UiTheme.COLOR_TEXT, true);
        st.codeView.setGravity(Gravity.CENTER);
        st.codeView.setVisibility(View.GONE);
        content.addView(gapped(activity, st.codeView));

        st.codeActions = new LinearLayout(activity);
        st.codeActions.setOrientation(LinearLayout.HORIZONTAL);
        st.codeActions.setGravity(Gravity.CENTER);
        st.codeActions.setVisibility(View.GONE);
        TextView copyBtn = pillButton(activity, BTN_COPY, false);
        copyBtn.setOnClickListener(v -> {
            ClipboardManager cm = (ClipboardManager)
                activity.getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText(
                    "GitLab code", st.codeView.getText().toString()));
                Toast.makeText(activity, "Code copied",
                    Toast.LENGTH_SHORT).show();
            }
        });
        st.codeActions.addView(copyBtn);
        TextView openBtn = pillButton(activity, BTN_OPEN, true);
        LinearLayout.LayoutParams oblp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        oblp.leftMargin = UiTheme.dp(activity, UiTheme.GAP);
        openBtn.setLayoutParams(oblp);
        openBtn.setOnClickListener(v -> {
            try {
                activity.startActivity(new Intent(Intent.ACTION_VIEW,
                    Uri.parse(st.verifyUri)));
            } catch (Throwable t) {
                GitlabActivity.diag("gitlab sign-in: open page failed: "
                    + t.getClass().getSimpleName());
                Toast.makeText(activity,
                    "No browser could open that page. The address is "
                        + st.verifyUri,
                    Toast.LENGTH_LONG).show();
            }
        });
        st.codeActions.addView(openBtn);
        content.addView(gapped(activity, st.codeActions));

        LinearLayout actions = new LinearLayout(activity);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        actions.setGravity(Gravity.CENTER_VERTICAL);
        TextView cancelBtn = UiTheme.text(activity, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        cancelBtn.setText(BTN_CANCEL);
        cancelBtn.setContentDescription(BTN_CANCEL);
        int cp = UiTheme.dp(activity, UiTheme.GAP);
        cancelBtn.setPadding(cp, cp, cp, cp);
        cancelBtn.setOnClickListener(v -> close(activity, st));
        actions.addView(cancelBtn);
        actions.addView(SheetUi.hSpacer(activity));
        st.tryAgainBtn = pillButton(activity, BTN_TRY_AGAIN, true);
        st.tryAgainBtn.setVisibility(View.GONE);
        st.tryAgainBtn.setOnClickListener(v -> {
            st.tryAgainBtn.setVisibility(View.GONE);
            st.codeView.setVisibility(View.GONE);
            st.codeActions.setVisibility(View.GONE);
            st.status.setText(LOADING);
            startFlow(activity, st, onSignedIn);
        });
        actions.addView(st.tryAgainBtn);
        content.addView(gapped(activity, actions));

        st.box = SheetUi.cardSheet(activity, content);
        st.box.setOnCancelListener(d -> st.cancelled = true);
        st.box.setOnDismissListener(d -> st.cancelled = true);

        startFlow(activity, st, onSignedIn);
    }

    private static View gapped(Activity act, View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        v.setLayoutParams(lp);
        return v;
    }

    private static TextView pillButton(Activity act, String label,
                                       boolean accent) {
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            accent ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_TEXT, true);
        t.setText(label);
        t.setContentDescription(label);
        t.setBackground(UiTheme.pill(act, accent
            ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_SURFACE));
        t.setPadding(UiTheme.dp(act, BTN_PAD_H),
            UiTheme.dp(act, BTN_PAD_V),
            UiTheme.dp(act, BTN_PAD_H),
            UiTheme.dp(act, BTN_PAD_V));
        return t;
    }

    private static void close(Activity activity, State st) {
        st.cancelled = true;
        if (st.box != null) st.box.dismiss();
    }

    private static void setStatus(final Activity activity,
                                  final State st, final String text) {
        activity.runOnUiThread(() -> {
            if (!st.cancelled && st.status != null) st.status.setText(text);
        });
    }

    /** Shows the expired, denied, or error end state, with a
     *  Try again offer where a fresh code could help. */
    private static void showEnd(final Activity activity, final State st,
                                final String text, final boolean tryAgain) {
        activity.runOnUiThread(() -> {
            if (st.cancelled || st.settled) return;
            if (st.status != null) st.status.setText(text);
            if (st.codeView != null) st.codeView.setVisibility(View.GONE);
            if (st.codeActions != null) {
                st.codeActions.setVisibility(View.GONE);
            }
            if (st.tryAgainBtn != null) {
                st.tryAgainBtn.setVisibility(tryAgain
                    ? View.VISIBLE : View.GONE);
            }
        });
    }

    // ---- The flow, on a background thread -------------------------

    private static void startFlow(final Activity activity, final State st,
                                  final Runnable onSignedIn) {
        st.cancelled = false;
        st.settled = false;
        st.consecutiveErrors = 0;
        st.maxErrors = DEFAULT_POLL_MAX_ERRORS;
        new Thread(() -> runFlow(activity, st, onSignedIn),
            "gitlab-signin").start();
    }

    /**
     * Counts one transient poll failure (kind "transport"
     * or "unreadable", the only words the core reports for
     * these) and says whether the sign-in must end: true
     * when the consecutive failure cap is reached, with the
     * end state shown. Otherwise the waiting line names the
     * trouble and polling continues. Only the kind word and
     * the counts reach the diagnostic line, never an answer
     * body.
     */
    private static boolean noteTransientFailure(
            final Activity activity, final State st, final String kind) {
        st.consecutiveErrors++;
        GitlabActivity.diag("gitlab sign-in: poll kind " + kind
            + ", failure " + st.consecutiveErrors + " of "
            + st.maxErrors + ", still waiting");
        if (st.consecutiveErrors >= st.maxErrors) {
            showEnd(activity, st, UNREACHABLE_END, true);
            return true;
        }
        setStatus(activity, st, "unreadable".equals(kind)
            ? WAITING_UNREADABLE : WAITING_UNREACHABLE);
        return false;
    }

    private static void runFlow(Activity activity, State st,
                                Runnable onSignedIn) {
        String codeJson;
        try {
            codeJson = Core.nativeGitlabRequestCode(
                GitlabActivity.savedBase(activity));
        } catch (Throwable t) {
            GitlabActivity.diag("gitlab sign-in: code request failed: "
                + t.getClass().getSimpleName());
            showEnd(activity, st,
                "The sign-in could not start. The GitLab door did "
                    + "not answer on this phone.", true);
            return;
        }
        String userCode;
        String deviceCode;
        String verifyUri;
        int interval;
        int lifetime;
        try {
            JSONObject o = new JSONObject(codeJson == null ? "" : codeJson);
            if (o.optBoolean("no_client_id", false)) {
                // This build carries no GitLab app ID yet, so
                // no code exists to show. The reply carries
                // the plain sentence for this case; show it
                // instead of a code.
                String err = o.optString("error", "");
                if (err.isEmpty()) err = o.optString("detail", "");
                showEnd(activity, st, err.isEmpty()
                    ? "GitLab sign-in is not set up in this "
                        + "build yet. Nothing was connected."
                    : err, false);
                return;
            }
            if (!o.optBoolean("ok", false)) {
                String err = o.optString("error", "");
                showEnd(activity, st, err.isEmpty()
                    ? "GitLab refused the sign-in code request."
                    : err, true);
                return;
            }
            userCode = o.optString("user_code", "");
            deviceCode = o.optString("device_code", "");
            verifyUri = o.optString("verification_uri", "");
            interval = Math.max(MIN_INTERVAL_SECS,
                o.optInt("interval", MIN_INTERVAL_SECS));
            lifetime = o.optInt("expires_in", DEFAULT_LIFETIME_SECS);
            if (lifetime <= 0) lifetime = DEFAULT_LIFETIME_SECS;
        } catch (Exception e) {
            GitlabActivity.diag("gitlab sign-in: code answer did not parse");
            showEnd(activity, st,
                "GitLab's answer could not be read. Nothing was "
                    + "connected.", true);
            return;
        }
        if (userCode.isEmpty() || deviceCode.isEmpty()) {
            showEnd(activity, st,
                "GitLab's answer was missing its code. Nothing was "
                    + "connected.", true);
            return;
        }
        st.verifyUri = verifyUri.isEmpty()
            ? GitlabActivity.savedBase(activity) + "/oauth/device"
            : verifyUri;
        final String shownCode = userCode;
        activity.runOnUiThread(() -> {
            if (st.cancelled) return;
            st.codeView.setText(shownCode);
            st.codeView.setVisibility(View.VISIBLE);
            st.codeActions.setVisibility(View.VISIBLE);
            st.status.setText(WAITING);
        });

        long deadline = System.currentTimeMillis() + lifetime * 1000L;
        while (!st.cancelled
                && System.currentTimeMillis() < deadline) {
            if (!sleepInterruptibly(st, interval * 1000L)) return;
            if (st.cancelled) return;
            String pollJson;
            try {
                pollJson = Core.nativeGitlabPoll(deviceCode,
                    GitlabActivity.savedBase(activity));
            } catch (Throwable t) {
                // The poll call itself failed: a transport
                // failure, worth retrying until the code's
                // deadline or the consecutive failure cap.
                if (noteTransientFailure(activity, st, "transport")) {
                    return;
                }
                continue;
            }
            String status;
            JSONObject poll;
            try {
                poll = new JSONObject(pollJson == null ? "" : pollJson);
                status = poll.optString("status", "error");
            } catch (Exception e) {
                // The core's own reply did not parse: treat
                // it as an unreadable answer and keep polling
                // on the same terms.
                if (noteTransientFailure(activity, st, "unreadable")) {
                    return;
                }
                continue;
            }
            int cap = poll.optInt("poll_max_consecutive_errors", 0);
            if (cap > 0) st.maxErrors = cap;
            if ("pending".equals(status)) {
                st.consecutiveErrors = 0;
                continue;
            }
            if ("slow_down".equals(status)) {
                st.consecutiveErrors = 0;
                interval += SLOW_DOWN_ADD_SECS;
                continue;
            }
            if ("done".equals(status)) {
                settleDone(activity, st, poll, onSignedIn);
                return;
            }
            if ("expired".equals(status)) {
                showEnd(activity, st, EXPIRED, true);
                return;
            }
            if ("denied".equals(status)) {
                GitlabActivity.pulse("gitlab_signin_denied");
                GitlabActivity.diag("gitlab sign-in: denied on GitLab side");
                showEnd(activity, st, DENIED, false);
                return;
            }
            String kind = poll.optString("kind", "");
            if ("transport".equals(kind) || "unreadable".equals(kind)) {
                if (noteTransientFailure(activity, st, kind)) return;
                continue;
            }
            String err = poll.optString("error", "");
            showEnd(activity, st, err.isEmpty()
                ? "The sign-in failed on GitLab's side." : err, true);
            return;
        }
        if (!st.cancelled) showEnd(activity, st, EXPIRED, true);
    }

    /** Sleeps in slices so a cancel lands promptly. Returns
     *  false when the wait was cut short by a cancel. */
    private static boolean sleepInterruptibly(State st, long ms) {
        long end = System.currentTimeMillis() + ms;
        while (System.currentTimeMillis() < end) {
            if (st.cancelled) return false;
            try {
                Thread.sleep(Math.min(SLEEP_SLICE_MS,
                    Math.max(1L, end - System.currentTimeMillis())));
            } catch (InterruptedException e) {
                return false;
            }
        }
        return !st.cancelled;
    }

    /**
     * Settles a done poll: stores the tokens in KeyVault,
     * fetches the login with a health check, saves the login
     * and scopes, pulses the success, closes the sheet, and
     * hands back so the connector screen refreshes. Runs on
     * the polling thread; only the close and the callback hop
     * to the UI thread.
     */
    private static void settleDone(final Activity activity, final State st,
                                   JSONObject poll,
                                   final Runnable onSignedIn) {
        String token = poll.optString("access_token", "");
        String refresh = poll.optString("refresh_token", "");
        String scope = poll.optString("scope", "");
        if (token.isEmpty()) {
            showEnd(activity, st,
                "GitLab said the sign-in finished but sent no token. "
                    + "Nothing was connected.", true);
            return;
        }
        KeyVault.put(activity, GitlabActivity.TOKEN_RECORD, token);
        if (!refresh.isEmpty()) {
            KeyVault.put(activity, GitlabActivity.REFRESH_RECORD, refresh);
        }
        GitlabActivity.saveGrant(activity,
            poll.optLong("expires_in", 0),
            poll.optLong("refresh_token_expires_in", 0));
        String login = "";
        boolean healthOk = false;
        String healthDetail = "";
        try {
            String out = Core.nativeGitlabHealth(token, GitlabActivity.savedBase(activity));
            JSONObject h = new JSONObject(out == null ? "" : out);
            healthOk = h.optBoolean("ok", false);
            healthDetail = h.optString("detail", "");
            login = h.optString("login", "");
        } catch (Throwable t) {
            GitlabActivity.diag("gitlab sign-in: first health check "
                + "failed: " + t.getClass().getSimpleName());
        }
        GitlabActivity.saveIdentity(activity,
            login.isEmpty() ? null : login);
        GitlabActivity.saveHealth(activity, healthOk, healthDetail);
        GitlabActivity.pulse("gitlab_signin_ok");
        GitlabActivity.diag("gitlab sign-in: connected");
        st.settled = true;
        activity.runOnUiThread(() -> {
            st.cancelled = true;
            if (st.box != null) st.box.dismiss();
            if (onSignedIn != null) onSignedIn.run();
        });
    }
}
