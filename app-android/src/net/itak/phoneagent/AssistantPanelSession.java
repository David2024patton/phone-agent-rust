package net.itak.phoneagent;

import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.service.voice.VoiceInteractionSession;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONObject;

/**
 * One floating panel (parity KG29): a
 * VoiceInteractionSession window over the current
 * app, not a draw-over-other-apps overlay, so no
 * overlay permission is ever requested. The panel
 * carries a drag line, a state line, a text field,
 * and Send, Talk, and Close buttons. Send runs the
 * panel decision in Rust (pa-live-mode) through
 * Core.nativeLivePanelJson, then opens the app with
 * the line riding an intent extra for the chat.
 * Talk opens Live Mode. The screen as context rides
 * the assist data the system hands onShow; reading
 * it into a run is the chat door's work, recorded
 * in DRIFT-0.36.89.
 *
 * The panel is gated on its named switch
 * (assistant_panel_enabled, off by default): while
 * the switch is off the session builds no content
 * and finishes the moment it is shown, so the panel
 * never draws until the user turns it on.
 */
public class AssistantPanelSession extends VoiceInteractionSession {

    private TextView stateView;
    private EditText input;
    private String panelJson = "";
    private boolean panelOff = false;

    public AssistantPanelSession(Context context) {
        super(context);
    }

    // The panel switch, read on the settings wire.
    // Any failure reads as off: the panel fails
    // closed, never open.
    private boolean panelEnabled() {
        try {
            JSONObject doc = new JSONObject(
                Core.nativeLiveSettingsJson());
            return doc.optBoolean("panelEnabled", false);
        } catch (Exception e) {
            return false;
        }
    }

    @Override
    public View onCreateContentView() {
        Context ctx = getContext();
        if (!panelEnabled()) {
            panelOff = true;
            return new LinearLayout(ctx);
        }
        LinearLayout root = new LinearLayout(ctx);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setGravity(Gravity.BOTTOM);
        root.setPadding(32, 24, 32, 24);
        TextView drag = new TextView(ctx);
        drag.setText("Alpha83 panel");
        drag.setTextSize(16);
        root.addView(drag);
        stateView = new TextView(ctx);
        stateView.setText("Ask about this screen, or open Live Mode to talk.");
        root.addView(stateView);
        input = new EditText(ctx);
        input.setHint("Type a line for the assistant");
        root.addView(input);
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        Button send = new Button(ctx);
        send.setText("Send");
        send.setOnClickListener(v -> sendLine());
        row.addView(send);
        Button talk = new Button(ctx);
        talk.setText("Talk");
        talk.setOnClickListener(v -> openLive());
        row.addView(talk);
        Button close = new Button(ctx);
        close.setText("Close");
        close.setOnClickListener(v -> finish());
        row.addView(close);
        root.addView(row);
        return root;
    }

    @Override
    public void onShow(Bundle args, int showFlags) {
        super.onShow(args, showFlags);
        if (panelOff || !panelEnabled()) {
            // The switch is off: no panel state step,
            // no pulse, no draw. Dismiss at once.
            finish();
            return;
        }
        stepPanel("show", "");
        Core.nativePulse("live_panel.shown");
    }

    @Override
    public void onHide() {
        stepPanel("hide", "");
        super.onHide();
    }

    private JSONObject stepPanel(String action, String text) {
        try {
            JSONObject doc = new JSONObject();
            if (!panelJson.isEmpty()) {
                doc.put("panel", new JSONObject(panelJson));
            }
            doc.put("action", action);
            doc.put("text", text);
            doc.put("spoken", false);
            JSONObject out = new JSONObject(
                Core.nativeLivePanelJson(doc.toString()));
            JSONObject panel = out.optJSONObject("panel");
            if (panel != null) panelJson = panel.toString();
            return out;
        } catch (Exception e) {
            return new JSONObject();
        }
    }

    private void sendLine() {
        String text = input.getText().toString();
        stepPanel("draft", text);
        JSONObject out = stepPanel("send", "");
        JSONObject send = out.optJSONObject("send");
        if (send == null) {
            stateView.setText("Nothing to send yet.");
            return;
        }
        Core.nativePulse("live_panel.sent");
        input.setText("");
        stateView.setText("Sent. Opening the app.");
        Intent open = new Intent(getContext(), MainActivity.class);
        open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        open.putExtra("live_panel_text", send.optString("text", ""));
        getContext().startActivity(open);
        finish();
    }

    private void openLive() {
        Intent open = new Intent(getContext(), LiveActivity.class);
        open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        getContext().startActivity(open);
        finish();
    }
}
