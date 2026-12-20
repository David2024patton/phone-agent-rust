package net.itak.phoneagent;

import java.io.File;
import java.nio.charset.StandardCharsets;

/**
 * The local provider: one model file on this phone, run through
 * LlamaBridge. It owns the bridge session for its model: loading
 * frees any previous session first, and release frees it for good.
 * All native work runs on a worker thread owned here.
 */
public class LocalProvider implements Provider {
    public static final int CTX_TOKENS = 4096;
    public static final int LOAD_THREADS = 4;
    public static final String PROVIDER_ID = "local";

    private final ModelEntry entry;
    private final String modelPath;
    private final String diagPath;
    private LlamaBridge bridge;
    private volatile boolean ready = false;

    /**
     * The system prompt carried by the most recent list-based
     * generate (the open thread's stored prompt, a Pal's
     * prompt in Phase 4). The single-message generate consumes
     * it, so it applies to exactly one turn and never leaks
     * into another thread's turn.
     */
    private String pendingSystem = "";

    public LocalProvider(ModelEntry entry, String modelPath, String diagPath) {
        this.entry = entry;
        this.modelPath = modelPath;
        this.diagPath = diagPath;
    }

    @Override
    public String id() {
        return PROVIDER_ID;
    }

    @Override
    public String title() {
        return entry != null ? entry.title : "";
    }

    @Override
    public boolean isReady() {
        return ready && bridge != null;
    }

    @Override
    public void load(final LoadCallback cb) {
        new Thread(() -> {
            boolean ok = false;
            try {
                if (bridge != null) {
                    try { bridge.nativeFree(); } catch (Throwable ignored) {}
                    bridge = null;
                    ready = false;
                }
                bridge = new LlamaBridge();
                bridge.nativeSetDiagPath(diagPath);
                ok = bridge.nativeLoad(modelPath, CTX_TOKENS, LOAD_THREADS);
            } catch (Throwable t) {
                Core.nativeDiag("local provider load ERROR: " + t);
                ok = false;
            }
            ready = ok;
            if (cb != null) cb.onLoaded(ok);
        }).start();
    }

    /**
     * List-based generate: the local session takes one user
     * message per turn, so this reduces the history to its
     * last user message exactly like the interface default,
     * except that a "system" entry is first lifted out and
     * held for the single-message generate to apply through
     * the bridge's per-thread system prompt override.
     */
    @Override
    public void generate(final java.util.List<String[]> messages,
                         final GenListener l) {
        String lastUser = "";
        String system = "";
        if (messages != null) {
            for (String[] m : messages) {
                if (m == null || m.length < 2 || m[1] == null) continue;
                if ("user".equals(m[0])) {
                    lastUser = m[1];
                } else if ("system".equals(m[0])) {
                    system = m[1];
                }
            }
        }
        pendingSystem = system;
        generate(lastUser, l);
    }

    @Override
    public void generate(final String userText, final GenListener l) {
        if (!isReady()) {
            Core.nativeDiag("local provider generate refused: model not loaded");
            if (l != null) l.onDone(false);
            return;
        }
        final LlamaBridge b = bridge;
        final String system = pendingSystem;
        pendingSystem = "";
        new Thread(() -> {
            boolean ok = false;
            try {
                b.nativeSetSystemPrompt(system);
                b.setTokenListener(piece -> {
                    if (l != null) l.onPiece(piece);
                });
                ok = b.nativeGenerate(
                    userText.getBytes(StandardCharsets.UTF_8),
                    Core.nativeMaxTokens());
            } catch (Throwable t) {
                Core.nativeDiag("local provider generate ERROR: " + t);
                ok = false;
            }
            if (l != null) l.onDone(ok);
        }).start();
    }

    @Override
    public void release() {
        ready = false;
        if (bridge != null) {
            try { bridge.nativeFree(); } catch (Throwable ignored) {}
            bridge = null;
        }
    }

    /** The model file this provider serves, for path building. */
    public static String modelPathFor(java.io.File filesDir, ModelEntry e) {
        return new File(filesDir, e.fileName).getAbsolutePath();
    }
}
