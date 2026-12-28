package net.itak.phoneagent;

import android.content.Intent;
import android.speech.RecognitionService;
import android.speech.SpeechRecognizer;

/**
 * The recognition service an assistant must name
 * (parity KG29). Android only accepts an assistant
 * that also names a speech recognizer. The panel is
 * text first, so this one turns every request down
 * instead of pretending to listen, exactly the
 * original's shape; the app's own voice input asks
 * another installed recognizer instead.
 */
public class AssistantRecognitionService extends RecognitionService {

    @Override
    protected void onStartListening(Intent recognizerIntent, Callback listener) {
        try {
            listener.error(SpeechRecognizer.ERROR_CLIENT);
        } catch (Exception ignored) {
        }
    }

    @Override
    protected void onCancel(Callback listener) {
    }

    @Override
    protected void onStopListening(Callback listener) {
    }
}
