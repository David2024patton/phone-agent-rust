package net.itak.phoneagent;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import android.speech.tts.Voice;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * Speech out (Phase 13 part one): a wrapper over the system
 * text-to-speech engine that only ever speaks with an
 * offline voice. The on-device claim is the gate: when the
 * engine is ready, the current voice is checked with
 * isNetworkConnectionRequired, and an engine that is
 * missing, has no voice, or whose voice needs the network
 * makes the speaker unavailable with a plain-words reason
 * instead of quietly sending reply text off the phone.
 *
 * Reply text is prepared by the Rust core
 * (Core.nativeVoiceSpeakTextJson: think blocks stripped,
 * text chunked), and the returned chunks are queued as
 * utterances. While speech runs, the hero emblem's reserved
 * level is fed from the utterance range callbacks, stepped
 * per word, and cleared when speech ends or fails. The
 * voice foreground service runs for the length of the
 * playback so a reply survives the screen going off.
 *
 * One speaker per process: the activities share it through
 * get(Context). Engine callbacks arrive on binder threads;
 * every view touch is posted to the main thread.
 */
public final class TtsSpeaker {

    /** Told once the engine settles, ready or unavailable. */
    public interface InitCallback {
        void onReady(TtsSpeaker speaker);
    }

    private static final String STATE_WARMING = "warming";
    private static final String STATE_READY = "ready";
    private static final String STATE_UNAVAILABLE = "unavailable";

    /** The utterance id prefix; the chunk index follows it. */
    private static final String UTTERANCE_PREFIX = "voice-chunk-";

    private static TtsSpeaker shared;

    private final Context appContext;
    private final Handler main = new Handler(Looper.getMainLooper());

    private TextToSpeech tts;
    private volatile String state = STATE_WARMING;
    private volatile String unavailableReason = "";
    private volatile String readyVoiceName = "";
    private final List<InitCallback> waiters = new ArrayList<>();
    private boolean serviceStarted = false;
    private int chunkCount = 0;

    private TtsSpeaker(Context ctx) {
        appContext = ctx.getApplicationContext();
    }

    /** The shared speaker, creating it on first use. The
     *  engine itself warms up lazily at the first ensureReady
     *  or speak call, not here. */
    public static synchronized TtsSpeaker get(Context ctx) {
        if (shared == null) shared = new TtsSpeaker(ctx);
        return shared;
    }

    public boolean isReady() {
        return STATE_READY.equals(state);
    }

    public boolean isUnavailable() {
        return STATE_UNAVAILABLE.equals(state);
    }

    /** The plain-words reason speech is unavailable, or an
     *  empty string when it is ready or still warming. */
    public String unavailableReason() {
        return unavailableReason;
    }

    /** The name of the offline voice that will speak, once
     *  ready; empty before that. */
    public String voiceName() {
        return readyVoiceName;
    }

    /**
     * Warms the engine and calls back once it settles. When
     * the engine is already settled the callback runs at
     * once. The callback always runs on the main thread.
     */
    public void ensureReady(final InitCallback cb) {
        if (!STATE_WARMING.equals(state)) {
            if (cb != null) main.post(() -> cb.onReady(this));
            return;
        }
        if (cb != null) {
            synchronized (waiters) { waiters.add(cb); }
        }
        startEngine();
    }

    private synchronized void startEngine() {
        if (tts != null) return;
        try {
            tts = new TextToSpeech(appContext, status -> {
                if (status == TextToSpeech.SUCCESS) {
                    verifyOfflineVoice();
                } else {
                    settleUnavailable("This phone has no working"
                        + " speech voice, so replies cannot be"
                        + " read aloud.");
                }
            });
            tts.setOnUtteranceProgressListener(progressListener);
        } catch (Throwable t) {
            Core.nativeDiag("tts: engine build failed: "
                + t.getClass().getSimpleName());
            settleUnavailable("This phone has no working speech"
                + " voice, so replies cannot be read aloud.");
        }
    }

    /**
     * The offline gate, run once the engine reports success:
     * the current voice must exist and must not need the
     * network. The configured voice and rate are applied
     * here, and again at each speak, so settings changes
     * land without a restart.
     */
    private void verifyOfflineVoice() {
        try {
            Voice voice = tts.getVoice();
            if (voice == null) voice = tts.getDefaultVoice();
            if (voice == null) {
                settleUnavailable("This phone's speech engine"
                    + " has no voice installed, so replies"
                    + " cannot be read aloud.");
                return;
            }
            if (voice.isNetworkConnectionRequired()) {
                settleUnavailable("This phone's speech voice"
                    + " needs the internet, and replies are"
                    + " never sent off this phone to be read"
                    + " aloud. Pick an offline voice in your"
                    + " phone's speech settings.");
                return;
            }
            readyVoiceName = voice.getName() == null
                ? "" : voice.getName();
            applySettings();
            state = STATE_READY;
            unavailableReason = "";
            Core.nativeDiag("tts: ready, offline voice "
                + readyVoiceName);
        } catch (Throwable t) {
            Core.nativeDiag("tts: voice check failed: "
                + t.getClass().getSimpleName());
            settleUnavailable("This phone's speech voice could"
                + " not be checked, so replies cannot be read"
                + " aloud.");
            return;
        }
        notifyWaiters();
    }

    private void settleUnavailable(String reason) {
        state = STATE_UNAVAILABLE;
        unavailableReason = reason;
        Core.nativeDiag("tts: unavailable: " + reason);
        notifyWaiters();
    }

    private void notifyWaiters() {
        final List<InitCallback> copy;
        synchronized (waiters) {
            copy = new ArrayList<>(waiters);
            waiters.clear();
        }
        if (copy.isEmpty()) return;
        main.post(() -> {
            for (InitCallback cb : copy) cb.onReady(this);
        });
    }

    /** Applies the configured rate and voice name to the
     *  engine. A voice name that matches nothing installed
     *  leaves the engine's voice alone, with a diag line. */
    private void applySettings() {
        if (tts == null) return;
        VoiceConfig cfg = VoiceConfig.get();
        try {
            tts.setSpeechRate((float) cfg.ttsRate);
        } catch (Throwable ignored) {}
        if (cfg.ttsVoice == null || cfg.ttsVoice.isEmpty()) return;
        try {
            Set<Voice> voices = tts.getVoices();
            if (voices == null) return;
            for (Voice v : voices) {
                if (cfg.ttsVoice.equals(v.getName())) {
                    if (v.isNetworkConnectionRequired()) {
                        Core.nativeDiag("tts: configured voice "
                            + "needs the network, keeping the"
                            + " offline voice");
                        return;
                    }
                    tts.setVoice(v);
                    readyVoiceName = v.getName();
                    return;
                }
            }
            Core.nativeDiag("tts: configured voice is not"
                + " installed, keeping the current voice");
        } catch (Throwable t) {
            Core.nativeDiag("tts: voice apply failed: "
                + t.getClass().getSimpleName());
        }
    }

    /**
     * The offline-capable voice names, for the settings
     * picker. Only meaningful once the engine is ready; an
     * empty list before that, or when none qualify.
     */
    public List<String> availableVoiceNames() {
        List<String> out = new ArrayList<>();
        if (tts == null || !isReady()) return out;
        try {
            Set<Voice> voices = tts.getVoices();
            if (voices == null) return out;
            Locale device = Locale.getDefault();
            for (Voice v : voices) {
                if (v.isNetworkConnectionRequired()) continue;
                if (v.getLocale() != null && device != null
                        && !v.getLocale().getLanguage()
                            .equals(device.getLanguage())) {
                    continue;
                }
                if (v.getName() != null) out.add(v.getName());
            }
        } catch (Throwable t) {
            Core.nativeDiag("tts: voice list failed: "
                + t.getClass().getSimpleName());
        }
        java.util.Collections.sort(out);
        return out;
    }

    /**
     * Speaks one reply. The core prepares the text and its
     * chunks; the chunks queue as utterances and the voice
     * service starts for the playback. Returns false with
     * the plain-words reason readable from
     * unavailableReason when speech cannot run, including
     * while the engine is still warming.
     */
    public boolean speak(String replyText) {
        if (replyText == null || replyText.trim().isEmpty()) {
            return false;
        }
        if (STATE_WARMING.equals(state)) {
            startEngine();
            unavailableReason = "The speech voice is still"
                + " warming up. Try again in a moment.";
            return false;
        }
        if (!isReady()) return false;
        String prepared;
        try {
            prepared = Core.nativeVoiceSpeakTextJson(replyText);
        } catch (Throwable t) {
            Core.nativeDiag("tts: speech prepare failed: "
                + t.getClass().getSimpleName());
            unavailableReason = "That reply could not be made"
                + " ready to speak.";
            return false;
        }
        JSONArray chunks = null;
        try {
            JSONObject o = new JSONObject(
                prepared == null ? "" : prepared);
            if (o.optBoolean("ok", false)) {
                chunks = o.optJSONArray("chunks");
            }
        } catch (Throwable ignored) {}
        if (chunks == null || chunks.length() == 0) {
            unavailableReason = "That reply has nothing in it"
                + " that can be spoken.";
            return false;
        }
        applySettings();
        stop();
        VoiceSessionService.start(appContext);
        serviceStarted = true;
        chunkCount = chunks.length();
        for (int i = 0; i < chunks.length(); i++) {
            String chunk = chunks.optString(i, "");
            if (chunk.isEmpty()) continue;
            int mode = i == 0 ? TextToSpeech.QUEUE_FLUSH
                : TextToSpeech.QUEUE_ADD;
            int rc = tts.speak(chunk, mode, null,
                UTTERANCE_PREFIX + i);
            if (rc != TextToSpeech.SUCCESS) {
                Core.nativeDiag("tts: speak call failed for"
                    + " chunk " + i);
                endPlayback();
                unavailableReason = "The speech voice would"
                    + " not start speaking.";
                return false;
            }
        }
        Core.nativeDiag("tts: speaking " + chunkCount + " chunks");
        return true;
    }

    /** Stops any speech in flight and clears the emblem level. */
    public void stop() {
        if (tts != null) {
            try { tts.stop(); } catch (Throwable ignored) {}
        }
        endPlayback();
    }

    public boolean isSpeaking() {
        if (tts == null) return false;
        try {
            return tts.isSpeaking();
        } catch (Throwable t) {
            return false;
        }
    }

    private void endPlayback() {
        if (serviceStarted) {
            serviceStarted = false;
            VoiceSessionService.stop(appContext);
        }
        main.post(() -> HeroEmblemView.feedVoiceLevel(0f));
    }

    private final UtteranceProgressListener progressListener =
        new UtteranceProgressListener() {
            @Override public void onStart(String utteranceId) {}

            @Override public void onDone(String utteranceId) {
                if (isLastChunk(utteranceId)) endPlayback();
            }

            @Override public void onError(String utteranceId) {
                Core.nativeDiag("tts: utterance failed: "
                    + utteranceId);
                if (isLastChunk(utteranceId)) endPlayback();
            }

            @Override public void onRangeStart(String utteranceId,
                    int start, int end, int frame) {
                // The level follows the spoken word's place
                // inside its chunk: a stepped pulse per word,
                // higher mid-chunk, which the emblem turns
                // into its mechanical cadence.
                int index = chunkIndex(utteranceId);
                float within = chunkCount <= 0 ? 0f
                    : (index + 0.5f) / chunkCount;
                final float level = 0.35f + 0.55f
                    * (1f - Math.abs(0.5f - within) * 2f);
                main.post(() ->
                    HeroEmblemView.feedVoiceLevel(level));
            }
        };

    private boolean isLastChunk(String utteranceId) {
        return chunkIndex(utteranceId) >= chunkCount - 1;
    }

    private static int chunkIndex(String utteranceId) {
        if (utteranceId == null
                || !utteranceId.startsWith(UTTERANCE_PREFIX)) {
            return 0;
        }
        try {
            return Integer.parseInt(
                utteranceId.substring(UTTERANCE_PREFIX.length()));
        } catch (Throwable t) {
            return 0;
        }
    }
}
