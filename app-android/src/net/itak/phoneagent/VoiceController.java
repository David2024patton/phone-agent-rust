package net.itak.phoneagent;

import android.Manifest;
import android.app.Activity;
import android.app.ActivityManager;
import android.app.AlertDialog;
import android.content.Context;
import android.content.pm.PackageManager;
import android.os.Handler;
import android.os.Looper;
import android.widget.EditText;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.HashSet;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * The dictation orchestrator (Phase 13 part one), one per
 * composer. A tap on the mic toggles: start runs the gates in
 * order (the voice master switch, the microphone permission,
 * the core's device gate with the phone's real free RAM, the
 * core session start), then the voice foreground service and
 * the microphone capture run until the next tap, or until
 * the core caps the recording at its named maximum length.
 *
 * While recording, each capture chunk is pushed into the
 * core session. The push reply carries the live level, which
 * feeds the hero emblem, and any segments the core finished;
 * each finished segment is transcribed in order on a single
 * worker, and its text grows the partial transcript in the
 * input, after whatever text was already there when the
 * recording started. Stopping settles the input to the base
 * text plus the final transcript, and when the Auto send
 * switch is on and words actually arrived, the host's send
 * path runs through the callbacks.
 *
 * Java enforces nothing about the maximum record length:
 * the core caps and flags the push reply, and the flag runs
 * the stop path here. Every failure is a popup in plain
 * words, never inline text, and the partial transcript
 * stays in the input so no spoken words are lost.
 */
public final class VoiceController {

    public interface Callbacks {
        /** The settled transcript should be sent now, through
         *  the host surface's own send path. */
        void onSendRequested();
        /** Recording started or stopped, so the host can tint
         *  its mic button. Always on the main thread. */
        void onRecordingChanged(boolean recording);
    }

    /** The permission request code the activities forward. */
    public static final int REQ_RECORD_AUDIO = 71;

    /** The KeyVault record holding the public door sign-in,
     *  a "user:pass" string. Read only when the public door
     *  is the active one; never logged, never shown. */
    public static final String DOOR_AUTH_RECORD = "voice_door_auth";

    private final Activity activity;
    private final EditText input;
    private final Callbacks callbacks;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ExecutorService transcribeWorker =
        Executors.newSingleThreadExecutor(r -> {
            Thread t = new Thread(r, "alphaaide-voice-transcribe");
            t.setDaemon(true);
            return t;
        });

    private MicCapture capture;
    private volatile boolean recording = false;
    private boolean starting = false;
    private boolean permissionPending = false;
    private String baseText = "";
    private final StringBuilder partial = new StringBuilder();
    private final Set<Integer> queuedSegments = new HashSet<>();
    private boolean cappedByCore = false;
    private boolean settling = false;

    public VoiceController(Activity activity, EditText input,
                           Callbacks callbacks) {
        this.activity = activity;
        this.input = input;
        this.callbacks = callbacks;
    }

    public boolean isRecording() {
        return recording;
    }

    /** The mic tap: stop when recording, start when not. */
    public void toggle() {
        if (recording) {
            stopAndSettle();
        } else {
            start();
        }
    }

    /**
     * The permission-result hook the hosting activities
     * forward from onRequestPermissionsResult. Returns true
     * when the result was this controller's request.
     */
    public boolean onRequestPermissionsResult(int requestCode,
            String[] permissions, int[] grantResults) {
        if (requestCode != REQ_RECORD_AUDIO) return false;
        boolean granted = grantResults != null
            && grantResults.length > 0
            && grantResults[0] == PackageManager.PERMISSION_GRANTED;
        if (!permissionPending) return true;
        permissionPending = false;
        if (granted) {
            Core.nativeDiag("voice: microphone permission granted,"
                + " resuming dictation start");
            startAfterPermission();
        } else {
            showNote("The microphone permission was not given, so"
                + " dictation cannot run. You can allow it in your"
                + " phone's settings, under Apps, AlphaAide,"
                + " Permissions.");
        }
        return true;
    }

    // ---- Start ------------------------------------------------

    private void start() {
        VoiceConfig cfg = VoiceConfig.get();
        if (!cfg.enabled) {
            showNote("Voice is off. Turn it on under Settings,"
                + " Voice & speech, and dictation will work here.");
            return;
        }
        if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO)
                != PackageManager.PERMISSION_GRANTED) {
            permissionPending = true;
            activity.requestPermissions(
                new String[]{Manifest.permission.RECORD_AUDIO},
                REQ_RECORD_AUDIO);
            return;
        }
        startAfterPermission();
    }

    private void startAfterPermission() {
        if (recording || settling) return;
        JSONObject gate = parse(Core.nativeVoiceGateJson(freeRamMb()));
        if (gate == null || !gate.optBoolean("ok", false)) {
            String reason = gate == null ? ""
                : gate.optString("reason", "");
            showNote(reason.isEmpty()
                ? "Voice cannot run on this phone right now."
                : reason);
            return;
        }
        JSONObject session = parse(Core.nativeVoiceSessionStartJson());
        if (session == null || !session.optBoolean("ok", false)) {
            String error = session == null ? ""
                : session.optString("error", "");
            showNote(error.isEmpty()
                ? "Recording could not be started."
                : error);
            return;
        }
        baseText = input.getText() == null
            ? "" : input.getText().toString();
        partial.setLength(0);
        queuedSegments.clear();
        cappedByCore = false;
        VoiceConfig cfg = VoiceConfig.get();
        VoiceSessionService.start(activity);
        capture = new MicCapture(cfg.sampleRateHz, captureListener);
        starting = true;
        boolean started = capture.start();
        starting = false;
        if (!started) {
            // The listener already reported the plain reason.
            try { Core.nativeVoiceSessionStopJson(); }
            catch (Throwable ignored) {}
            VoiceSessionService.stop(activity);
            capture = null;
            return;
        }
        recording = true;
        Core.nativeDiag("voice: dictation started");
        if (callbacks != null) callbacks.onRecordingChanged(true);
    }

    private long freeRamMb() {
        try {
            ActivityManager am = (ActivityManager)
                activity.getSystemService(Context.ACTIVITY_SERVICE);
            ActivityManager.MemoryInfo info =
                new ActivityManager.MemoryInfo();
            if (am != null) {
                am.getMemoryInfo(info);
                return info.availMem / (1024L * 1024L);
            }
        } catch (Throwable t) {
            Core.nativeDiag("voice: free RAM read failed: "
                + t.getClass().getSimpleName());
        }
        return 0;
    }

    // ---- Capture and transcription ------------------------------

    private final MicCapture.Listener captureListener =
        new MicCapture.Listener() {
            @Override public void onChunk(byte[] pcm) {
                onCaptureChunk(pcm);
            }
            @Override public void onError(String plainWords) {
                Core.nativeDiag("voice: capture error: " + plainWords);
                // Decided here, not in the posted runnable: a
                // start-path failure reports synchronously,
                // before start() has cleared the starting flag.
                final boolean wasRecording = recording;
                final boolean wasStarting = starting;
                main.post(() -> {
                    if (wasRecording) {
                        showNote(plainWords);
                        stopAndSettle();
                    } else if (wasStarting) {
                        // The start path's device gate: the
                        // reason is the whole answer, shown
                        // once, and start() cleans up.
                        showNote(plainWords);
                    }
                });
            }
        };

    /** Runs on the capture reader thread: push the chunk into
     *  the core session, feed the emblem its level, and queue
     *  any finished segments for transcription. */
    private void onCaptureChunk(byte[] pcm) {
        JSONObject reply;
        try {
            reply = parse(Core.nativeVoiceSessionPushJson(pcm));
        } catch (Throwable t) {
            Core.nativeDiag("voice: session push failed: "
                + t.getClass().getSimpleName());
            return;
        }
        if (reply == null) return;
        if (!reply.optBoolean("ok", false)) {
            String error = reply.optString("error", "");
            Core.nativeDiag("voice: session push refused: " + error);
            main.post(() -> {
                if (recording) {
                    showNote(error.isEmpty()
                        ? "Recording stopped early." : error);
                    stopAndSettle();
                }
            });
            return;
        }
        final float level = (float) reply.optDouble("level", 0);
        main.post(() -> HeroEmblemView.feedVoiceLevel(level));
        queueSegments(reply.optJSONArray("segments"));
        if (reply.optBoolean("capped", false)) {
            // The core already finished the session on a capped
            // push, and its reply carries every segment; the
            // queue above dedupes by index, and the stop path
            // skips its own stop call for this session.
            cappedByCore = true;
            main.post(() -> {
                if (recording) stopAndSettle();
            });
        }
    }

    /** Queues each not-yet-queued segment for transcription,
     *  in order, on the single worker. */
    private void queueSegments(JSONArray segments) {
        if (segments == null) return;
        for (int i = 0; i < segments.length(); i++) {
            JSONObject seg = segments.optJSONObject(i);
            if (seg == null) continue;
            int index = seg.optInt("index", -1);
            final String path = seg.optString("path", "");
            if (index < 0 || path.isEmpty()) continue;
            if (!queuedSegments.add(index)) continue;
            transcribeWorker.execute(() -> transcribeSegment(path));
        }
    }

    /** Runs on the transcription worker: one segment to the
     *  door, its text appended to the partial transcript and
     *  shown in the input. A failed segment is a diag line
     *  and a popup; the words already gathered stay. */
    private void transcribeSegment(String path) {
        JSONObject reply;
        try {
            reply = parse(Core.nativeVoiceTranscribeJson(
                path, doorAuth()));
        } catch (Throwable t) {
            Core.nativeDiag("voice: transcribe call failed: "
                + t.getClass().getSimpleName());
            main.post(() -> showNote("One part of the recording"
                + " could not be transcribed. The rest is still"
                + " in the message box."));
            return;
        }
        if (reply == null || !reply.optBoolean("ok", false)) {
            String error = reply == null ? ""
                : reply.optString("error", "");
            Core.nativeDiag("voice: transcribe refused: " + error);
            main.post(() -> showNote(error.isEmpty()
                ? "One part of the recording could not be"
                    + " transcribed. The rest is still in the"
                    + " message box."
                : error));
            return;
        }
        String text = reply.optString("text", "").trim();
        if (text.isEmpty()) return;
        synchronized (partial) {
            if (partial.length() > 0) partial.append(' ');
            partial.append(text);
        }
        main.post(this::showPartialInInput);
    }

    private String doorAuth() {
        try {
            if (!VoiceConfig.get().usePublic) return "";
            String saved = KeyVault.get(activity, DOOR_AUTH_RECORD);
            return saved == null ? "" : saved;
        } catch (Throwable t) {
            Core.nativeDiag("voice: door sign-in read failed: "
                + t.getClass().getSimpleName());
            return "";
        }
    }

    // ---- Stop and settle ------------------------------------------

    /** The stop path: capture off, the core session finished,
     *  its trailing segments transcribed, then the input
     *  settles to the base text plus the final transcript. */
    private void stopAndSettle() {
        if (!recording || settling) return;
        settling = true;
        recording = false;
        if (capture != null) {
            capture.stop();
            capture = null;
        }
        if (callbacks != null) callbacks.onRecordingChanged(false);
        main.post(() -> HeroEmblemView.feedVoiceLevel(0f));
        transcribeWorker.execute(() -> {
            if (!cappedByCore) {
                JSONObject stopped = null;
                try {
                    stopped = parse(Core.nativeVoiceSessionStopJson());
                } catch (Throwable t) {
                    Core.nativeDiag("voice: session stop failed: "
                        + t.getClass().getSimpleName());
                }
                if (stopped != null
                        && stopped.optBoolean("ok", false)) {
                    queueSegments(stopped.optJSONArray("segments"));
                } else if (stopped != null) {
                    String error = stopped.optString("error", "");
                    Core.nativeDiag("voice: session stop refused: "
                        + error);
                }
            }
            // A marker task behind every queued transcription:
            // when it runs, the worker has drained in order and
            // the transcript is final.
            transcribeWorker.execute(this::settleOnMain);
        });
    }

    private void settleOnMain() {
        main.post(() -> {
            settling = false;
            cappedByCore = false;
            String transcript;
            synchronized (partial) {
                transcript = partial.toString().trim();
            }
            showPartialInInput();
            VoiceSessionService.stop(activity);
            Core.nativeDiag("voice: dictation settled, "
                + transcript.length() + " characters transcribed");
            if (!transcript.isEmpty()
                    && UiSettings.autoSend(activity)
                    && callbacks != null) {
                callbacks.onSendRequested();
            }
        });
    }

    /** The input shows the base text plus the transcript so
     *  far, joined with one space when both carry words. */
    private void showPartialInInput() {
        String transcript;
        synchronized (partial) {
            transcript = partial.toString().trim();
        }
        String base = baseText == null ? "" : baseText;
        String joined;
        if (base.isEmpty()) {
            joined = transcript;
        } else if (transcript.isEmpty()) {
            joined = base;
        } else if (base.endsWith(" ") || base.endsWith("\n")) {
            joined = base + transcript;
        } else {
            joined = base + " " + transcript;
        }
        input.setText(joined);
        input.setSelection(joined.length());
    }

    // ---- Small helpers --------------------------------------------

    private void showNote(String line) {
        if (activity.isFinishing()) return;
        new AlertDialog.Builder(activity)
            .setMessage(line)
            .setPositiveButton("OK", null)
            .show();
    }

    private static JSONObject parse(String json) {
        if (json == null || json.isEmpty()) return null;
        try {
            return new JSONObject(json);
        } catch (Throwable t) {
            return null;
        }
    }
}
