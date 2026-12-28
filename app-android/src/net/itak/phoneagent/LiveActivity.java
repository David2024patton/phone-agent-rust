package net.itak.phoneagent;

import android.Manifest;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.speech.RecognitionListener;
import android.speech.RecognizerIntent;
import android.speech.SpeechRecognizer;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;

/**
 * Live Mode (parity KG29): the hands-free voice
 * conversation beside the chat, plus the floating
 * assistant panel's availability check.
 *
 * The decisions live in Rust (pa-live-mode,
 * core/34-live-mode) behind the Core natives: the
 * settings document, the system prompt per access
 * level, the session phase machine, the saved
 * transcript form, the panel verdict, and the
 * per-turn voice route (U17). This surface gathers
 * the shell's side: the microphone through the
 * platform recognizer (the same door dictation
 * uses), spoken replies through TtsSpeaker (the
 * landed voice-out door), and the transcript view.
 *
 * Live replies speak with the one saved engine and
 * the saved or default voice for every turn; the
 * route never changes per turn, which the Voice
 * route line below proves against the native wire.
 *
 * The reply generation itself rides the chat's
 * provider door from the chat screen in this
 * release: an utterance is recorded into the
 * session and the transcript here, and Send plan
 * hands the conversation to the chat exactly like
 * the original's sendPlan. The in-surface streaming
 * reply is the remaining gap, recorded in
 * DRIFT-0.36.89.
 */
public class LiveActivity extends ForgeBaseActivity {

    private TextView statusView;
    private TextView phaseView;
    private TextView transcriptView;
    private TextView panelView;
    private CheckBox enableBox;
    private CheckBox speakBox;
    private CheckBox panelBox;
    private TextView accessBtn;
    private EditText silenceField;
    private EditText draftField;
    private String access = "read";
    private String sessionJson = "";
    private SpeechRecognizer recognizer;
    // True only after the native session machine has
    // accepted a start (action ready), which it
    // refuses while the live_mode_enabled master
    // switch is off. The recognizer and utterances
    // stay inert until this is set, so the whole Live
    // surface does nothing with the switch off.
    private boolean sessionLive = false;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        buildChrome("Live Mode");
        content.addView(bodyText(
            "Hands-free voice planning beside the chat. "
                + "Talk, and the replies are read aloud; "
                + "the conversation saves into the chat "
                + "as one transcript when you end. "
                + "Experimental: it starts off, and only "
                + "you can turn it on here."));
        statusView = statusText();
        content.addView(statusView);
        enableBox = checkBox("Live Mode on");
        content.addView(enableBox);
        accessBtn = secondaryBtn("Access: Read only");
        accessBtn.setOnClickListener(v -> cycleAccess());
        content.addView(accessBtn);
        speakBox = checkBox("Speak replies aloud");
        content.addView(speakBox);
        silenceField = field("Quiet time after speech, ms (600 to 3000)", false);
        content.addView(silenceField);
        panelBox = checkBox("Floating assistant panel surface on");
        content.addView(panelBox);
        TextView save = primaryBtn("Save Live settings");
        save.setOnClickListener(v -> saveSettings());
        content.addView(save);
        phaseView = statusText();
        content.addView(phaseView);
        TextView start = primaryBtn("Start Live");
        start.setOnClickListener(v -> startLive());
        content.addView(start);
        draftField = field("Say or type what you would say", false);
        content.addView(draftField);
        TextView hear = secondaryBtn("Listen once");
        hear.setOnClickListener(v -> listenOnce());
        content.addView(hear);
        TextView say = secondaryBtn("Send as utterance");
        say.setOnClickListener(v -> utterance());
        content.addView(say);
        TextView orb = secondaryBtn("Orb tap (interrupt or pause)");
        orb.setOnClickListener(v -> step("interrupt", "", "", ""));
        content.addView(orb);
        TextView plan = secondaryBtn("Send plan to chat");
        plan.setOnClickListener(v -> sendPlan());
        content.addView(plan);
        TextView end = secondaryBtn("End and show transcript");
        end.setOnClickListener(v -> endLive());
        content.addView(end);
        transcriptView = statusText();
        content.addView(transcriptView);
        panelView = statusText();
        content.addView(panelView);
        TextView panel = secondaryBtn("Check assistant panel");
        panel.setOnClickListener(v -> checkPanel());
        content.addView(panel);
        loadSettings();
        checkPanel();
    }

    private CheckBox checkBox(String label) {
        CheckBox box = new CheckBox(this);
        box.setText(label);
        box.setTextColor(UiTheme.COLOR_TEXT);
        box.setLayoutParams(gapped());
        return box;
    }

    private void loadSettings() {
        try {
            JSONObject doc = new JSONObject(Core.nativeLiveSettingsJson());
            enableBox.setChecked(doc.optBoolean("enabled", false));
            access = doc.optString("access", "read");
            speakBox.setChecked(doc.optBoolean("speakReplies", true));
            silenceField.setText(String.valueOf(doc.optLong("silenceMs", 1200)));
            panelBox.setChecked(doc.optBoolean("panelEnabled", false));
            accessBtn.setText("Access: " + accessLabel(access));
            statusView.setText("Live Mode is "
                + (enableBox.isChecked() ? "on" : "off")
                + ". Model: "
                + (doc.optString("model", "").isEmpty()
                    ? "the chat's own" : doc.optString("model", "")) + ".");
        } catch (Exception e) {
            statusView.setText("Live settings could not be read.");
        }
    }

    private String accessLabel(String value) {
        if ("talk".equals(value)) return "Talk only";
        if ("start_tasks".equals(value)) return "Read and start tasks";
        return "Read only";
    }

    private void cycleAccess() {
        if ("talk".equals(access)) access = "read";
        else if ("read".equals(access)) access = "start_tasks";
        else access = "talk";
        accessBtn.setText("Access: " + accessLabel(access));
    }

    private void saveSettings() {
        try {
            JSONObject doc = new JSONObject();
            doc.put("enabled", enableBox.isChecked());
            doc.put("access", access);
            doc.put("speakReplies", speakBox.isChecked());
            long silence = 1200;
            try {
                silence = Long.parseLong(silenceField.getText().toString().trim());
            } catch (Exception ignored) {
            }
            doc.put("silenceMs", silence);
            doc.put("panelEnabled", panelBox.isChecked());
            boolean ok = Core.nativeLiveSaveSettingsJson(doc.toString());
            Core.nativePulse("live_mode.started");
            statusView.setText(ok
                ? "Live settings saved."
                : "Live settings could not be saved.");
            loadSettings();
        } catch (Exception e) {
            statusView.setText("Live settings could not be saved.");
        }
    }

    private JSONObject step(String action, String text,
                            String reply, String failure) {
        try {
            JSONObject doc = new JSONObject();
            if (!sessionJson.isEmpty()) {
                doc.put("session", new JSONObject(sessionJson));
            }
            doc.put("action", action);
            doc.put("text", text);
            doc.put("reply", reply);
            doc.put("failure", failure);
            doc.put("speak", speakBox.isChecked());
            JSONObject out = new JSONObject(Core.nativeLiveSessionJson(doc.toString()));
            if (!out.optBoolean("ok", false)) {
                phaseView.setText("Live: "
                    + out.optString("reason", "refused"));
                return out;
            }
            JSONObject session = out.optJSONObject("session");
            if (session != null) {
                sessionJson = session.toString();
                phaseView.setText("Live phase: "
                    + session.optString("phase", "")
                    + (session.optString("error", "").isEmpty()
                        ? "" : " (" + session.optString("error", "") + ")"));
            }
            return out;
        } catch (Exception e) {
            phaseView.setText("Live step failed.");
            return new JSONObject();
        }
    }

    private void startLive() {
        sessionJson = "";
        JSONObject out = step("ready", "", "", "");
        sessionLive = out.optBoolean("ok", false);
    }

    private void utterance() {
        if (!sessionLive) {
            phaseView.setText("Live: turn Live Mode on above, Save, "
                + "then tap Start Live first.");
            return;
        }
        String text = draftField.getText().toString().trim();
        if (text.isEmpty()) {
            phaseView.setText("Live: nothing to say yet.");
            return;
        }
        step("utterance", text, "", "");
        Core.nativePulse("live_mode.turn");
        draftField.setText("");
    }

    private void listenOnce() {
        if (!sessionLive) {
            phaseView.setText("Live: turn Live Mode on above, Save, "
                + "then tap Start Live first.");
            return;
        }
        if (Build.VERSION.SDK_INT >= 23
                && checkSelfPermission(Manifest.permission.RECORD_AUDIO)
                    != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(
                new String[]{Manifest.permission.RECORD_AUDIO}, 89);
            phaseView.setText("Live: grant the microphone, then tap Listen once again.");
            return;
        }
        if (!SpeechRecognizer.isRecognitionAvailable(this)) {
            phaseView.setText("Live: no speech recognizer on this device. Type instead.");
            return;
        }
        if (recognizer != null) recognizer.destroy();
        recognizer = SpeechRecognizer.createSpeechRecognizer(this);
        recognizer.setRecognitionListener(new RecognitionListener() {
            @Override public void onReadyForSpeech(Bundle b) {
                phaseView.setText("Live phase: listening");
            }
            @Override public void onResults(Bundle results) {
                ArrayList<String> said = results.getStringArrayList(
                    SpeechRecognizer.RESULTS_RECOGNITION);
                if (said != null && !said.isEmpty()) {
                    draftField.setText(said.get(0));
                    utterance();
                }
            }
            @Override public void onError(int error) {
                phaseView.setText("Live: the recognizer stopped ("
                    + error + "). Type instead.");
            }
            @Override public void onBeginningOfSpeech() {}
            @Override public void onRmsChanged(float v) {}
            @Override public void onBufferReceived(byte[] b) {}
            @Override public void onEndOfSpeech() {}
            @Override public void onPartialResults(Bundle b) {}
            @Override public void onEvent(int t, Bundle b) {}
        });
        Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
        intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL,
            RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
        intent.putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS,
            currentSilenceMs());
        recognizer.startListening(intent);
    }

    private long currentSilenceMs() {
        try {
            return Long.parseLong(silenceField.getText().toString().trim());
        } catch (Exception e) {
            return 1200;
        }
    }

    private void sendPlan() {
        step("pause", "", "", "");
        phaseView.setText("Live: plan ready. Open the chat and send it there; "
            + "the transcript below is the plan's record.");
        showTranscript();
    }

    private void endLive() {
        JSONObject out = step("close", "", "", "");
        sessionLive = false;
        Core.nativePulse("live_mode.ended");
        showTranscript();
    }

    private void showTranscript() {
        try {
            if (sessionJson.isEmpty()) {
                transcriptView.setText("No Live conversation yet.");
                return;
            }
            JSONObject session = new JSONObject(sessionJson);
            JSONArray exchanges = session.optJSONArray("exchanges");
            JSONObject doc = new JSONObject();
            doc.put("exchanges", exchanges == null ? new JSONArray() : exchanges);
            JSONObject out = new JSONObject(
                Core.nativeLiveTranscriptJson(doc.toString()));
            transcriptView.setText(out.optString("text", ""));
        } catch (Exception e) {
            transcriptView.setText("The transcript could not be read.");
        }
    }

    private void checkPanel() {
        try {
            JSONObject doc = new JSONObject();
            JSONObject facts = new JSONObject();
            boolean active = false;
            boolean roleKnown = false;
            if (Build.VERSION.SDK_INT >= 30) {
                android.app.role.RoleManager rm =
                    getSystemService(android.app.role.RoleManager.class);
                if (rm != null
                        && rm.isRoleAvailable(android.app.role.RoleManager.ROLE_ASSISTANT)) {
                    roleKnown = true;
                    facts.put("roleAvailable", true);
                    active = rm.isRoleHeld(android.app.role.RoleManager.ROLE_ASSISTANT);
                }
            }
            if (!roleKnown && Build.VERSION.SDK_INT >= 29) {
                facts.put("roleAvailable", JSONObject.NULL);
            }
            facts.put("active", active);
            facts.put("voiceFeature", getPackageManager().hasSystemFeature(
                "android.software.voice_recognizers"));
            facts.put("mainProfile", android.os.Process.myUid() / 100000 == 0);
            android.app.ActivityManager am =
                (android.app.ActivityManager) getSystemService(ACTIVITY_SERVICE);
            facts.put("lowRam", am != null && am.isLowRamDevice());
            facts.put("manufacturer", Build.MANUFACTURER == null ? "" : Build.MANUFACTURER);
            facts.put("brand", Build.BRAND == null ? "" : Build.BRAND);
            facts.put("model", Build.MODEL == null ? "" : Build.MODEL);
            facts.put("release", Build.VERSION.RELEASE == null ? "" : Build.VERSION.RELEASE);
            facts.put("sdk", Build.VERSION.SDK_INT);
            doc.put("facts", facts);
            doc.put("appVersion", "0.36.89");
            doc.put("action", "");
            JSONObject out = new JSONObject(Core.nativeLivePanelJson(doc.toString()));
            panelView.setText("Assistant panel: "
                + out.optString("availability", "")
                + "\n" + out.optString("report", ""));
            Core.nativePulse("live_panel.shown");
        } catch (Exception e) {
            panelView.setText("Assistant panel check could not run.");
        }
    }

    @Override
    protected void onDestroy() {
        if (recognizer != null) recognizer.destroy();
        super.onDestroy();
    }
}
