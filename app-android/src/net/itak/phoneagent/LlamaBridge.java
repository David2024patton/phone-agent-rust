package net.itak.phoneagent;

/** Thin Java face over the JNI bridge to llama.cpp. */
public class LlamaBridge {
    static {
        System.loadLibrary("ggml-base");
        System.loadLibrary("ggml-cpu");
        System.loadLibrary("ggml");
        System.loadLibrary("llama");
        System.loadLibrary("phoneagent");
    }

    public interface TokenListener {
        void onPiece(String piece);
    }

    private TokenListener listener;

    public void setTokenListener(TokenListener l) {
        listener = l;
    }

    // Called from native code for every generated piece.
    @SuppressWarnings("unused")
    private void onToken(String piece) {
        if (listener != null) listener.onPiece(piece);
    }

    public native void nativeSetDiagPath(String path);
    public native boolean nativeLoad(String modelPath, int nCtx, int nThreads);
    public native boolean nativeGenerate(String prompt, int maxTokens);
    public native void nativeFree();
}
