package net.itak.phoneagent;

import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;

import java.util.Arrays;

/**
 * The microphone capture (Phase 13 part one): a thin wrapper
 * over AudioRecord that pulls 16-bit PCM mono at the sample
 * rate VoiceConfig names, in chunks of about 100 ms, and
 * hands each chunk to its listener as a little-endian byte
 * array, which is the byte order AudioRecord fills on
 * Android. The Rust core owns the session, the voice
 * activity detection, and the segmenting; this class only
 * moves samples off the microphone.
 *
 * The device gate runs before anything records: the minimum
 * buffer size must be positive and the recorder must reach
 * STATE_INITIALIZED. Either failure reaches the listener as
 * a plain-words error and nothing starts. Every failure is
 * reported, never thrown at the caller.
 */
public final class MicCapture {

    public interface Listener {
        /** One chunk of PCM, little-endian 16-bit mono. The
         *  array is the listener's to keep. */
        void onChunk(byte[] pcmLe16);
        /** Capture could not start or broke, in plain words. */
        void onError(String plainWords);
    }

    /** Chunk length target: about a tenth of a second. */
    private static final int CHUNK_MS = 100;

    private final int sampleRateHz;
    private final Listener listener;

    private AudioRecord record;
    private Thread reader;
    private volatile boolean running;

    public MicCapture(int sampleRateHz, Listener listener) {
        this.sampleRateHz = sampleRateHz;
        this.listener = listener;
    }

    public boolean isRunning() {
        return running;
    }

    /**
     * Starts capture. Returns true when the reader thread is
     * running; on any device-gate failure the listener gets
     * the plain-words reason and false comes back.
     */
    public synchronized boolean start() {
        if (running) return true;
        if (sampleRateHz <= 0) {
            listener.onError("The recording rate is not set, so"
                + " the microphone cannot start.");
            return false;
        }
        int minBuffer = AudioRecord.getMinBufferSize(sampleRateHz,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT);
        if (minBuffer <= 0) {
            Core.nativeDiag("mic capture: minimum buffer size was "
                + minBuffer + " at " + sampleRateHz + " Hz");
            listener.onError("This phone would not say how much"
                + " microphone buffer it needs, so recording"
                + " cannot start.");
            return false;
        }
        int chunkBytes = Math.max(minBuffer,
            sampleRateHz * 2 * CHUNK_MS / 1000);
        // AudioRecord wants an even byte count for 16-bit samples.
        if ((chunkBytes & 1) != 0) chunkBytes++;
        AudioRecord rec;
        try {
            rec = new AudioRecord(MediaRecorder.AudioSource.MIC,
                sampleRateHz, AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT, chunkBytes * 2);
        } catch (Throwable t) {
            Core.nativeDiag("mic capture: recorder build failed: "
                + t.getClass().getSimpleName());
            listener.onError("The microphone could not be opened"
                + " on this phone, so recording cannot start.");
            return false;
        }
        if (rec.getState() != AudioRecord.STATE_INITIALIZED) {
            try { rec.release(); } catch (Throwable ignored) {}
            Core.nativeDiag("mic capture: recorder did not reach"
                + " the initialized state");
            listener.onError("The microphone did not get ready"
                + " on this phone. Another app may be using it.");
            return false;
        }
        record = rec;
        running = true;
        final int readSize = chunkBytes;
        reader = new Thread(() -> readLoop(readSize),
            "alphaaide-mic-capture");
        reader.start();
        Core.nativeDiag("mic capture: started at " + sampleRateHz
            + " Hz, chunk " + readSize + " bytes");
        return true;
    }

    /** Stops capture and joins the reader thread. Safe to
     *  call when nothing is running. */
    public synchronized void stop() {
        running = false;
        AudioRecord rec = record;
        record = null;
        if (rec != null) {
            try { rec.stop(); } catch (Throwable ignored) {}
            try { rec.release(); } catch (Throwable ignored) {}
        }
        Thread t = reader;
        reader = null;
        if (t != null && t != Thread.currentThread()) {
            try {
                t.join(1000);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }
    }

    private void readLoop(int chunkBytes) {
        byte[] buffer = new byte[chunkBytes];
        AudioRecord rec = record;
        if (rec == null) return;
        try {
            rec.startRecording();
        } catch (Throwable t) {
            running = false;
            Core.nativeDiag("mic capture: recording start failed: "
                + t.getClass().getSimpleName());
            listener.onError("The microphone would not start"
                + " recording on this phone.");
            return;
        }
        while (running) {
            int n = rec.read(buffer, 0, buffer.length);
            if (n > 0) {
                listener.onChunk(Arrays.copyOf(buffer, n));
            } else if (n < 0) {
                running = false;
                Core.nativeDiag("mic capture: read failed with "
                    + "code " + n);
                listener.onError("The microphone stopped"
                    + " mid-recording, so dictation stopped.");
                break;
            }
        }
    }
}
