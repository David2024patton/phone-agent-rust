package net.itak.phoneagent;

/**
 * The provider layer: one model source the chat engine can load
 * and generate from. Implementations run their native work off
 * the UI thread inside load and generate, so callbacks may arrive
 * on a background thread; callers that touch views must hop back
 * to the UI thread themselves.
 */
public interface Provider {

    interface LoadCallback {
        void onLoaded(boolean ok);
    }

    interface GenListener {
        void onPiece(String piece);
        void onDone(boolean ok);

        /**
         * The tool calls a generate assembled, as a JSON array
         * string of {"id","name","arguments"} rows (the native
         * stream contract's shape). Fires before onDone when the
         * reply carried tool calls. The default is a no-op, so
         * listeners that do not drive a tool loop are untouched;
         * providers that never produce tool calls never call it.
         */
        default void onToolCalls(String toolCallsJson) {}

        /**
         * The tool calls assembled SO FAR, mid-stream, in
         * the same JSON shape onToolCalls reports at the
         * end (0.36.144). Fires when the assembled calls
         * change, so a listener can show a live card (the
         * write card) while a call's arguments are still
         * arriving. The default is a no-op.
         */
        default void onToolCallsLive(String toolCallsJson) {}

        /**
         * The usage the door has reported SO FAR, mid-stream,
         * as the stream usage JSON (0.36.144). Fires when the
         * reported counts change, so a listener can show a
         * live rate (the speed pill) from real counts. The
         * default is a no-op.
         */
        default void onUsageLive(String usageJson) {}
    }

    /** Stable provider id, e.g. "local". */
    String id();

    /** Human name of what this provider serves. */
    String title();

    /** True once a model is loaded and ready to generate. */
    boolean isReady();

    /** Loads the model off the UI thread; cb fires when done. */
    void load(LoadCallback cb);

    /** Generates a reply off the UI thread, streaming pieces. */
    void generate(String userText, GenListener l);

    /**
     * Generates a reply from a full conversation history, where
     * each element is a {role, content} pair. The default takes
     * the last "user" message and delegates to the single-message
     * generate, which is all a local provider needs; providers
     * that serve a remote API override this to send the whole
     * history.
     */
    default void generate(java.util.List<String[]> messages, GenListener l) {
        String lastUser = "";
        if (messages != null) {
            for (String[] m : messages) {
                if (m != null && m.length >= 2 && "user".equals(m[0])
                        && m[1] != null) {
                    lastUser = m[1];
                }
            }
        }
        generate(lastUser, l);
    }

    /** Frees the loaded model session, if any. */
    void release();
}
