package net.itak.phoneagent;

/** Thin Java face over the JNI bridge to llama.cpp. */
public class LlamaBridge {
    static {
        System.loadLibrary("ggml-base");
        System.loadLibrary("ggml-cpu");
        System.loadLibrary("ggml");
        System.loadLibrary("llama");
        System.loadLibrary("mtmd");
        System.loadLibrary("phoneagent");
    }

    public interface TokenListener {
        void onPiece(String piece);
    }

    private TokenListener listener;

    public void setTokenListener(TokenListener l) {
        listener = l;
    }

    // Called from native code for every generated piece. Pieces
    // travel as raw UTF-8 bytes: JNI NewStringUTF speaks modified
    // UTF-8 and mangles emoji, so bytes are the only safe road.
    @SuppressWarnings("unused")
    private void onTokenBytes(byte[] bytes) {
        if (listener != null) {
            listener.onPiece(new String(bytes, java.nio.charset.StandardCharsets.UTF_8));
        }
    }

    public native void nativeSetDiagPath(String path);
    public native boolean nativeLoad(String modelPath, int nCtx, int nThreads);
    public native void nativeSetLocalThinking(int mode);
    public native boolean nativeGenerate(byte[] userTextUtf8, int maxTokens);
    /** Cuts the running local generate mid step (KG17):
     *  sets the session cancel token in the core, which
     *  the generate loop checks once per token, so the
     *  generate ends as cancelled well inside the step
     *  instead of at the step boundary. No-op when no
     *  model is loaded. */
    public native void nativeCancelGenerate();
    /** Whether the last local generate ended on a cancel
     *  (KG17), as opposed to finishing or failing. Read
     *  after a generate returns, never during one. */
    public native boolean nativeLastGenerateCancelled();
    public native boolean nativeGenerateWithGrammar(byte[] userTextUtf8, int maxTokens, String grammar);
    public native void nativeSetSystemPrompt(String prompt);
    public native void nativeFree();
    public native boolean nativeLoadMultimodal(String modelPath, String mmprojPath, int nCtx, int nThreads);
    public native boolean nativeGenerateMedia(byte[] userUtf8, int maxTokens, String mediaJson);
    public native String nativeMediaSupportJson();
    public native int nativeLastMediaTokens();
}
