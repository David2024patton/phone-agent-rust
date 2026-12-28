package net.itak.phoneagent;

import android.os.Bundle;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.security.SecureRandom;

/**
 * Telegram remote control (KG27): pair a private Telegram
 * bot with this one account so the agent can be driven
 * from a phone chat.
 *
 * The bot token lives only in KeyVault under the
 * telegram_connection record. It is never logged, never
 * shown after entry (the field stays empty and masked),
 * never written to settings, and never sent anywhere but
 * the Bot API door named in settings. The paired owner's
 * chat is the whole allowlist: a message from any other
 * chat does nothing and says nothing, enforced in the
 * Rust gateway (pa-telegram), not here.
 *
 * The Poll once button drives one gateway step (poll,
 * process, deliver) against the named door, which is how
 * the stub door proof runs; the always-on service loop is
 * recorded as a gap in DRIFT-0.36.87.
 */
public class TelegramActivity extends ForgeBaseActivity {

    /** The KeyVault record the bot token lives under. */
    public static final String TOKEN_RECORD = "telegram_connection";

    private TextView statusView;
    private TextView requestsView;
    private EditText tokenField;
    private EditText baseUrlField;
    private EditText ownerField;
    private EditText pairCodeField;
    private CheckBox runtimeBox;
    private long pairOffset = 0;
    private String pairCode = "";
    private long pairStartedAtMs = 0;

    /** Pairing codes live ten minutes, matching the core
     *  challenge window (telegram_pairing_validity_ms). */
    private static final long PAIRING_VALIDITY_MS = 600_000L;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        buildChrome("Telegram");
        content.addView(bodyText(
            "Drive the agent from a private Telegram chat. "
                + "Pair one bot and one account: only that "
                + "private chat can command the agent, and "
                + "remote commands ride the same approvals "
                + "as local ones."));
        statusView = statusText();
        content.addView(statusView);
        tokenField = field("Bot token from BotFather", true);
        content.addView(tokenField);
        TextView connect = primaryBtn("Connect bot");
        connect.setOnClickListener(v -> connectBot());
        content.addView(connect);
        baseUrlField = field("Bot API door", false);
        content.addView(baseUrlField);
        ownerField = field("Paired owner chat id", false);
        content.addView(ownerField);
        runtimeBox = new CheckBox(this);
        runtimeBox.setText("Telegram runtime on");
        runtimeBox.setTextColor(UiTheme.COLOR_TEXT);
        runtimeBox.setLayoutParams(gapped());
        content.addView(runtimeBox);
        TextView save = secondaryBtn("Save Telegram settings");
        save.setOnClickListener(v -> saveSettings());
        content.addView(save);
        pairCodeField = field("Pairing code", false);
        pairCodeField.setEnabled(false);
        content.addView(pairCodeField);
        TextView beginPair = secondaryBtn("Begin pairing");
        beginPair.setOnClickListener(v -> beginPairing());
        content.addView(beginPair);
        TextView scanPair = secondaryBtn("Scan for pairing");
        scanPair.setOnClickListener(v -> scanPairing());
        content.addView(scanPair);
        TextView poll = primaryBtn("Poll once");
        poll.setOnClickListener(v -> pollOnce());
        content.addView(poll);
        requestsView = statusText();
        content.addView(requestsView);
        TextView disconnect = secondaryBtn("Disconnect bot");
        disconnect.setOnClickListener(v -> disconnect());
        content.addView(disconnect);
        refresh();
    }

    private JSONObject settings() {
        try {
            String json = Core.nativeTelegramSettingsJson();
            return json == null ? new JSONObject()
                : new JSONObject(json);
        } catch (Throwable t) {
            return new JSONObject();
        }
    }

    private void refresh() {
        JSONObject s = settings();
        boolean hasToken = KeyVault.get(this, TOKEN_RECORD) != null;
        String bot = s.optString("botUsername", "");
        long owner = 0;
        try {
            String saved = prefs(this, "telegram_screen")
                .getString("owner", "");
            if (saved != null && !saved.isEmpty()) {
                owner = Long.parseLong(saved);
            }
        } catch (Throwable ignored) {}
        statusView.setText("Bot: "
            + (bot.isEmpty() ? "not connected" : "@" + bot)
            + ". Token: " + (hasToken ? "saved in the key vault"
                : "not saved")
            + ". Paired: " + (s.optBoolean("ownerPaired", false)
                ? "yes" : "no") + ".");
        if (baseUrlField.getText().toString().isEmpty()) {
            baseUrlField.setText(s.optString("baseUrl",
                "https://api.telegram.org"));
        }
        runtimeBox.setChecked(s.optBoolean("runtimeEnabled", false));
        refreshRequests();
    }

    private void refreshRequests() {
        try {
            String json = Core.nativeTelegramRequestsJson();
            JSONObject doc = json == null ? new JSONObject()
                : new JSONObject(json);
            JSONArray rows = doc.optJSONArray("requests");
            if (rows == null || rows.length() == 0) {
                requestsView.setText("No Telegram requests yet.");
                return;
            }
            StringBuilder out = new StringBuilder("Requests:\n");
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                out.append("#").append(row.optLong("id"))
                    .append(" ").append(row.optString("status"))
                    .append(" ").append(row.optString("preview"))
                    .append("\n");
            }
            requestsView.setText(out.toString().trim());
        } catch (Throwable t) {
            requestsView.setText("Requests could not be read.");
        }
    }

    private void connectBot() {
        final String token = tokenField.getText().toString().trim();
        final String base = trimSlash(
            baseUrlField.getText().toString());
        if (token.isEmpty()) {
            statusView.setText("Paste the bot token first.");
            return;
        }
        statusView.setText("Checking the bot...");
        new Thread(() -> {
            String answer;
            try {
                answer = Core.nativeTelegramValidateJson(token, base);
            } catch (Throwable t) {
                answer = null;
            }
            final String shown = answer;
            runOnUiThread(() -> {
                try {
                    JSONObject doc = shown == null
                        ? new JSONObject() : new JSONObject(shown);
                    if (doc.optBoolean("ok", false)) {
                        KeyVault.put(TelegramActivity.this,
                            TOKEN_RECORD, token);
                        tokenField.setText("");
                        JSONObject save = new JSONObject();
                        save.put("botUsername",
                            doc.optString("botUsername", ""));
                        save.put("baseUrl", base);
                        Core.nativeTelegramSaveSettingsJson(
                            save.toString());
                        pulse("telegram.paired");
                        statusView.setText("Bot connected: @"
                            + doc.optString("botUsername", "")
                            + ". Token saved in the key vault.");
                    } else {
                        statusView.setText("Connect failed: "
                            + doc.optString("hint",
                                "Check the token and retry."));
                    }
                } catch (Throwable t) {
                    statusView.setText("Connect failed.");
                }
                refreshRequests();
            });
        }).start();
    }

    private void saveSettings() {
        try {
            JSONObject save = new JSONObject();
            save.put("baseUrl", trimSlash(
                baseUrlField.getText().toString()));
            String ownerText = ownerField.getText().toString().trim();
            if (!ownerText.isEmpty()) {
                save.put("ownerChatId", Long.parseLong(ownerText));
            }
            save.put("runtimeEnabled", runtimeBox.isChecked());
            boolean ok = Core.nativeTelegramSaveSettingsJson(
                save.toString());
            statusView.setText(ok ? "Telegram settings saved."
                : "Telegram settings were refused.");
        } catch (Throwable t) {
            statusView.setText("Telegram settings were refused.");
        }
        refresh();
    }

    private void beginPairing() {
        byte[] bytes = new byte[8];
        new SecureRandom().nextBytes(bytes);
        StringBuilder code = new StringBuilder();
        for (byte b : bytes) code.append(String.format("%02X", b));
        pairCode = code.toString();
        pairStartedAtMs = System.currentTimeMillis();
        pairOffset = 0;
        pairCodeField.setText(pairCode);
        statusView.setText("Send /pair " + pairCode
            + " to your bot from the account to pair, within "
            + "ten minutes, then tap Scan for pairing.");
    }

    private void scanPairing() {
        final String token = KeyVault.get(this, TOKEN_RECORD);
        if (token == null || pairCode.isEmpty()) {
            statusView.setText("Connect a bot and begin pairing first.");
            return;
        }
        if (System.currentTimeMillis() - pairStartedAtMs
                > PAIRING_VALIDITY_MS) {
            pairCode = "";
            pairCodeField.setText("");
            statusView.setText("Pairing expired. Start again "
                + "for a new code.");
            return;
        }
        final String base = trimSlash(baseUrlField.getText().toString());
        statusView.setText("Scanning for the pairing message...");
        new Thread(() -> {
            String answer;
            try {
                answer = Core.nativeTelegramPairScanJson(
                    token, base, pairCode, pairOffset);
            } catch (Throwable t) {
                answer = null;
            }
            final String shown = answer;
            runOnUiThread(() -> {
                try {
                    JSONObject doc = shown == null
                        ? new JSONObject() : new JSONObject(shown);
                    pairOffset = doc.optLong("nextOffset", pairOffset);
                    if (doc.optBoolean("found", false)) {
                        // Single use: a paired code is spent.
                        pairCode = "";
                        pairCodeField.setText("");
                        JSONObject save = new JSONObject();
                        save.put("ownerChatId", doc.optLong("userId"));
                        Core.nativeTelegramSaveSettingsJson(
                            save.toString());
                        ownerField.setText(
                            String.valueOf(doc.optLong("userId")));
                        statusView.setText("Paired: "
                            + doc.optString("name", "Telegram account")
                            + ". The runtime stays off until you "
                            + "switch it on and save.");
                    } else {
                        statusView.setText("No pairing message yet. "
                            + "Send the /pair message and scan again.");
                    }
                } catch (Throwable t) {
                    statusView.setText("Pairing scan failed.");
                }
                refresh();
            });
        }).start();
    }

    private void pollOnce() {
        final String token = KeyVault.get(this, TOKEN_RECORD);
        if (token == null) {
            statusView.setText("Connect a bot first.");
            return;
        }
        saveSettings();
        statusView.setText("Polling once...");
        new Thread(() -> {
            String answer;
            try {
                answer = Core.nativeTelegramStepJson(token);
            } catch (Throwable t) {
                answer = null;
            }
            final String shown = answer;
            runOnUiThread(() -> {
                if (shown == null) {
                    statusView.setText("The poll step could not run.");
                } else {
                    try {
                        JSONObject doc = new JSONObject(shown);
                        if (doc.optBoolean("ok", false)) {
                            statusView.setText("Poll step: "
                                + doc.optInt("ingested")
                                + " ingested, "
                                + doc.optInt("refused")
                                + " refused by the allowlist, "
                                + doc.optInt("commands")
                                + " commands answered, "
                                + doc.optInt("delivered")
                                + " delivered, "
                                + doc.optJSONArray("queued")
                                + " queued for the agent.");
                        } else {
                            statusView.setText("Poll step: "
                                + doc.optString("reason",
                                    doc.optString("hint",
                                        "could not run.")));
                        }
                    } catch (Throwable t) {
                        statusView.setText("The poll step could not run.");
                    }
                }
                refreshRequests();
            });
        }).start();
    }

    private void disconnect() {
        KeyVault.remove(this, TOKEN_RECORD);
        try {
            JSONObject save = new JSONObject();
            save.put("botUsername", "");
            save.put("ownerChatId", 0);
            save.put("runtimeEnabled", false);
            Core.nativeTelegramSaveSettingsJson(save.toString());
        } catch (Throwable ignored) {}
        tokenField.setText("");
        ownerField.setText("");
        statusView.setText("Bot disconnected. The token was "
            + "removed from the key vault.");
        refresh();
    }
}
