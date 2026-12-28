package net.itak.phoneagent;

import android.app.AlertDialog;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The Connected accounts screen (KG7): the ChatGPT
 * accounts panel from the original, in this app's
 * chrome. It lists the accounts from the core's account
 * view (which never carries a token), starts or cancels
 * a sign-in, and offers per account: select, Refresh
 * models, Check newer models, Reconnect, and Sign out.
 * The footer opens the ChatGPT usage page.
 *
 * Sign-in runs the original flow: the core mints state,
 * nonce, and verifier and builds the authorize URL; the
 * browser opens on the provider's own surface; the
 * loopback receiver catches the return; the core
 * validates the callback, exchanges the code, verifies
 * the identity, and fetches the catalog. The whole
 * attempt holds the chatgpt_sign_in_timeout_ms setting
 * as its deadline, and Cancel closes the loopback
 * receiver. Credentials live only in the KeyVault.
 */
public class ChatGptActivity extends ForgeBaseActivity {

    private TextView status;
    private volatile boolean signingIn = false;
    private volatile ChatGptAccounts.Loopback loopback = null;
    private Thread signInThread = null;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        buildChrome("Connected accounts");
        render();
    }

    @Override
    protected void onDestroy() {
        cancelSignIn();
        super.onDestroy();
    }

    private void render() {
        content.removeAllViews();
        content.addView(bodyText(
            "Run requests against a ChatGPT plan instead of"
                + " an API key. Sign-ins stay encrypted on"
                + " this device and are never part of a"
                + " settings backup."));
        TextView add = primaryBtn(signingIn
            ? "Cancel sign-in" : "Add account");
        add.setOnClickListener(v -> {
            if (signingIn) {
                cancelSignIn();
                setStatus("ChatGPT sign-in cancelled.");
                render();
            } else {
                startSignIn(null);
            }
        });
        content.addView(add);
        status = statusText();
        content.addView(status);
        loadAccounts();
        TextView usage = secondaryBtn("Limits & usage");
        usage.setOnClickListener(v -> {
            String url = configString("chatgpt_usage_url",
                "https://chatgpt.com/settings/usage");
            try {
                startActivity(new Intent(Intent.ACTION_VIEW,
                    Uri.parse(url)));
            } catch (Throwable ignored) {}
        });
        content.addView(usage);
    }

    private void setStatus(String text) {
        if (status != null) status.setText(text);
    }

    private void loadAccounts() {
        final LinearLayout host = new LinearLayout(this);
        host.setOrientation(LinearLayout.VERTICAL);
        content.addView(host);
        new Thread(() -> {
            JSONArray accounts = new JSONArray();
            try {
                JSONObject reply = new JSONObject(
                    Core.nativeChatgptAccountsJson(
                        ChatGptAccounts.storeJson(this)));
                accounts = reply.optJSONArray("accounts");
                if (accounts == null) accounts = new JSONArray();
            } catch (Throwable ignored) {}
            final JSONArray list = accounts;
            runOnUiThread(() -> {
                host.removeAllViews();
                if (list.length() == 0) {
                    host.addView(bodyText(
                        "No ChatGPT account connected yet."));
                    return;
                }
                for (int i = 0; i < list.length(); i++) {
                    JSONObject account = list.optJSONObject(i);
                    if (account == null) continue;
                    host.addView(accountRow(account));
                }
            });
        }).start();
    }

    private View accountRow(final JSONObject account) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.VERTICAL);
        final String providerId =
            account.optString("providerId", "");
        final boolean connected =
            account.optBoolean("connected", false);
        JSONArray models = account.optJSONArray("models");
        int modelCount = models == null ? 0 : models.length();
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText("ChatGPT \u00b7 "
            + account.optString("label", "Account"));
        row.addView(title);
        row.addView(bodyText(connected
            ? "Connected \u00b7 " + modelCount
                + (modelCount == 1 ? " model" : " models")
            : "Not connected \u00b7 reconnect to use this"
                + " account"));
        if (connected) {
            TextView select = secondaryBtn("Use this account");
            select.setOnClickListener(v -> selectAccount(providerId));
            row.addView(select);
            TextView refresh = secondaryBtn("Refresh models");
            refresh.setOnClickListener(v -> refreshModels(providerId));
            row.addView(refresh);
            TextView check = secondaryBtn("Check newer models");
            check.setOnClickListener(v -> checkModels(providerId));
            row.addView(check);
        }
        TextView reconnect = secondaryBtn(connected
            ? "Reconnect" : "Sign in again");
        reconnect.setOnClickListener(v -> startSignIn(providerId));
        row.addView(reconnect);
        TextView signOut = secondaryBtn("Sign out");
        signOut.setOnClickListener(v -> confirmSignOut(
            providerId, account.optString("label", "Account")));
        row.addView(signOut);
        return row;
    }

    // -- Sign-in -------------------------------------------------

    private void startSignIn(final String reconnectProviderId) {
        if (signingIn) return;
        signingIn = true;
        setStatus("Opening ChatGPT sign-in\u2026");
        render();
        signInThread = new Thread(() -> {
            String error = null;
            JSONObject config = null;
            boolean welcome = false;
            try {
                ChatGptAccounts.Loopback receiver =
                    new ChatGptAccounts.Loopback();
                loopback = receiver;
                String redirect = receiver.redirectUri();
                JSONObject begin = new JSONObject(
                    Core.nativeChatgptBeginSignIn(
                        ChatGptAccounts.storeJson(this), redirect,
                        reconnectProviderId == null
                            ? "" : reconnectProviderId));
                if (!begin.optBoolean("ok", false)) {
                    error = begin.optString("error",
                        "ChatGPT sign-in could not start.");
                    receiver.close();
                } else {
                    String updated = begin.optString(
                        "storeJson", "");
                    if (!updated.isEmpty()) {
                        ChatGptAccounts.saveStore(this, updated);
                    }
                    final String url = begin.optString("url", "");
                    runOnUiThread(() -> {
                        try {
                            startActivity(new Intent(
                                Intent.ACTION_VIEW,
                                Uri.parse(url)));
                        } catch (Throwable ignored) {}
                    });
                    String reconnectClient = "";
                    if (reconnectProviderId != null
                        && reconnectProviderId.startsWith(
                            ChatGptAccounts.PROVIDER_PREFIX)) {
                        reconnectClient =
                            reconnectProviderId.substring(
                                ChatGptAccounts.PROVIDER_PREFIX
                                    .length());
                    }
                    long timeout = 300000L;
                    try {
                        timeout = Long.parseLong(configString(
                            "chatgpt_sign_in_timeout_ms",
                            "300000"));
                    } catch (Throwable ignored) {}
                    ChatGptAccounts.Loopback.Result result =
                        receiver.receive(
                            begin.optString("state", ""),
                            reconnectClient,
                            System.currentTimeMillis() + timeout);
                    receiver.close();
                    if (!result.error.isEmpty()) {
                        error = result.error;
                    } else {
                        // Rebuild the callback URL the core
                        // validator already accepted, so the
                        // finish call re-validates the same
                        // shape before exchanging.
                        String callbackUrl = redirect
                            + "?state="
                            + begin.optString("state", "")
                            + "&code=" + result.code
                            + "&client_id=" + result.clientId;
                        JSONObject finish = new JSONObject(
                            Core.nativeChatgptFinishSignIn(
                                ChatGptAccounts.storeJson(this),
                                redirect, callbackUrl,
                                begin.optString("state", ""),
                                begin.optString("nonce", ""),
                                begin.optString("verifier", ""),
                                reconnectProviderId == null
                                    ? "" : reconnectProviderId));
                        String updatedStore = finish.optString(
                            "storeJson", "");
                        if (!updatedStore.isEmpty()) {
                            ChatGptAccounts.saveStore(this,
                                updatedStore);
                        }
                        if (finish.optBoolean("ok", false)) {
                            config = finish.optJSONObject("config");
                            welcome = finish.optBoolean(
                                "welcome", false);
                        } else {
                            error = finish.optString("error",
                                "ChatGPT sign-in failed.");
                        }
                    }
                }
            } catch (Throwable t) {
                error = "ChatGPT sign-in failed. Please try again.";
            }
            loopback = null;
            signingIn = false;
            final String finalError = error;
            final JSONObject finalConfig = config;
            final boolean finalWelcome = welcome;
            runOnUiThread(() -> {
                if (finalConfig != null) {
                    ChatGptAccounts.applyConfig(this, finalConfig);
                    setStatus("ChatGPT account connected.");
                    if (finalWelcome) showWelcome();
                } else if (finalError != null) {
                    setStatus(finalError);
                }
                render();
                if (finalConfig != null) {
                    setStatus("ChatGPT account connected.");
                } else if (finalError != null) {
                    setStatus(finalError);
                }
            });
        });
        signInThread.start();
    }

    private void cancelSignIn() {
        ChatGptAccounts.Loopback receiver = loopback;
        if (receiver != null) receiver.close();
        signingIn = false;
    }

    private void showWelcome() {
        new AlertDialog.Builder(this)
            .setTitle("ChatGPT connected")
            .setMessage("Your ChatGPT plan is now a provider."
                + " Pick it in Models & providers, or tap Use"
                + " this account here, and chats run against"
                + " your plan.")
            .setPositiveButton("Done", (d, w) -> {
                new Thread(() -> {
                    try {
                        JSONObject reply = new JSONObject(
                            Core.nativeChatgptDismissWelcome(
                                ChatGptAccounts.storeJson(this)));
                        String updated = reply.optString(
                            "storeJson", "");
                        if (!updated.isEmpty()) {
                            ChatGptAccounts.saveStore(this,
                                updated);
                        }
                    } catch (Throwable ignored) {}
                }).start();
            })
            .show();
    }

    // -- Account actions ------------------------------------------

    private void selectAccount(final String providerId) {
        setStatus("Refreshing models\u2026");
        new Thread(() -> {
            String error = null;
            JSONObject config = null;
            try {
                String current = ProviderStore.activeModel(this);
                JSONObject reply = new JSONObject(
                    Core.nativeChatgptSelectAccount(
                        ChatGptAccounts.storeJson(this),
                        providerId,
                        current == null ? "" : current));
                String updated = reply.optString("storeJson", "");
                if (!updated.isEmpty()) {
                    ChatGptAccounts.saveStore(this, updated);
                }
                if (reply.optBoolean("ok", false)) {
                    config = reply.optJSONObject("config");
                } else {
                    error = reply.optString("error",
                        "Could not select this account.");
                }
            } catch (Throwable t) {
                error = "Could not select this account.";
            }
            final String finalError = error;
            final JSONObject finalConfig = config;
            runOnUiThread(() -> {
                if (finalConfig != null) {
                    ChatGptAccounts.applyConfig(this, finalConfig);
                    setStatus("Account selected.");
                } else {
                    setStatus(finalError);
                }
                render();
                if (finalConfig != null) {
                    setStatus("Account selected.");
                } else if (finalError != null) {
                    setStatus(finalError);
                }
            });
        }).start();
    }

    private void refreshModels(final String providerId) {
        setStatus("Refreshing models\u2026");
        new Thread(() -> {
            String message;
            try {
                JSONObject reply = new JSONObject(
                    Core.nativeChatgptRefreshModels(
                        ChatGptAccounts.storeJson(this),
                        providerId));
                String updated = reply.optString("storeJson", "");
                if (!updated.isEmpty()) {
                    ChatGptAccounts.saveStore(this, updated);
                }
                if (reply.optBoolean("ok", false)) {
                    JSONArray models = reply.optJSONArray("models");
                    int count = models == null ? 0 : models.length();
                    message = "Models refreshed: " + count
                        + (count == 1 ? " model." : " models.");
                } else {
                    message = reply.optString("error",
                        "Could not refresh models.");
                }
            } catch (Throwable t) {
                message = "Could not refresh models.";
            }
            final String text = message;
            runOnUiThread(() -> {
                render();
                setStatus(text);
            });
        }).start();
    }

    private void checkModels(final String providerId) {
        setStatus("Checking newer models\u2026");
        new Thread(() -> {
            String message;
            try {
                JSONObject reply = new JSONObject(
                    Core.nativeChatgptCheckNewerModels(
                        ChatGptAccounts.storeJson(this),
                        providerId));
                String updated = reply.optString("storeJson", "");
                if (!updated.isEmpty()) {
                    ChatGptAccounts.saveStore(this, updated);
                }
                if (reply.optBoolean("ok", false)) {
                    message = reply.optString("result",
                        "Model check finished.");
                } else {
                    message = reply.optString("error",
                        "Could not check newer models.");
                }
            } catch (Throwable t) {
                message = "Could not check newer models.";
            }
            final String text = message;
            runOnUiThread(() -> {
                render();
                setStatus(text);
            });
        }).start();
    }

    private void confirmSignOut(final String providerId,
                                String label) {
        new AlertDialog.Builder(this)
            .setTitle("Sign out")
            .setMessage("Sign out of ChatGPT \u00b7 " + label
                + "? Chats using this account stop until you"
                + " reconnect.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Sign out", (d, w) -> signOut(providerId))
            .show();
    }

    private void signOut(final String providerId) {
        new Thread(() -> {
            String message = "Signed out.";
            try {
                JSONObject reply = new JSONObject(
                    Core.nativeChatgptSignOut(
                        ChatGptAccounts.storeJson(this),
                        providerId));
                String updated = reply.optString("storeJson", "");
                if (!updated.isEmpty()) {
                    ChatGptAccounts.saveStore(this, updated);
                }
                ChatGptAccounts.removeAccount(this, providerId);
                if (!reply.optBoolean("revoked", true)) {
                    message = "Signed out locally. Remote"
                        + " disconnection could not be confirmed."
                        + " Disconnect Alpha83 in ChatGPT"
                        + " settings.";
                }
            } catch (Throwable t) {
                message = "Signed out locally.";
                ChatGptAccounts.removeAccount(this, providerId);
            }
            final String text = message;
            runOnUiThread(() -> {
                render();
                setStatus(text);
            });
        }).start();
    }
}
