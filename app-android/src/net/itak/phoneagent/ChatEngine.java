package net.itak.phoneagent;

import android.content.Context;

import java.io.File;
import java.util.List;

/**
 * The engine layer: executes chat turns against the current
 * provider. It is the sole caller of the provider, owns the busy
 * state, measures turn duration, accumulates the full reply, and
 * emits the load and generate diagnostics and pulses. It never
 * touches views and never touches ChatStore; the run layer above
 * it owns state and persistence.
 */
public class ChatEngine {

    public interface LoadCallback {
        void onLoaded(boolean ok);
    }

    public interface ExecListener {
        void onPiece(String piece);
        void onDone(boolean ok, long durationMs, String finalText);

        /** The usage the door has reported so far,
         *  mid-stream (0.36.144): the live speed pill's
         *  input. Default no-op. */
        default void onUsageLive(String usageJson) {}
    }

    /**
     * The listener for one model step (see executeStep): pieces
     * stream like a turn's, and onDone hands back the whole
     * step outcome in one call: success, the full text, the tool
     * calls the step produced as a JSON array string ("" when
     * none), a finish reason ("" when the provider reports
     * none), and the measured duration.
     */
    public interface StepListener {
        void onPiece(String piece);
        void onDone(boolean ok, String finalText, String toolCallsJson,
                    String finishReason, long durationMs);

        /** The tool calls assembled so far, mid-stream
         *  (0.36.144): the live write card's input.
         *  Default no-op. */
        default void onToolCallsLive(String toolCallsJson) {}

        /** The usage the door has reported so far,
         *  mid-stream (0.36.144): the live speed pill's
         *  input. Default no-op. */
        default void onUsageLive(String usageJson) {}
    }

    public static final String DIAG_FILE_NAME = "last-step.txt";

    private Provider provider;

    /**
     * The current chat's effective NG10 stored thinking level
     * word, resolved by the runner (ThinkingSupport: the Pal
     * seed, the thread's pick, or the global pick) before
     * every turn and run. Synced onto each remote provider
     * this engine creates or holds, together with the current
     * entry, so each request resolves it against the attempt's
     * own door, model, and wire in the core. The on-device
     * provider carries the same word and resolves it against
     * the local TOGGLE spec at generate time; since 0.36.24
     * (NG10 R3b) the resolved answer reaches the local
     * engine's prompt render for templates that declare the
     * thinking variable.
     */
    public volatile String thinkingLevel = "";

    /** The chat's effective chosen custom levels (NG10 R5)
     *  as one JSON object ({key: name}), riding beside
     *  thinkingLevel through the same sync points. */
    public volatile String thinkingCustomLevels = "{}";

    /** Pushes the current thinking level and entry onto the
     *  loaded provider, remote or local. */
    private void syncThinking() {
        Provider p = provider;
        if (p instanceof RemoteProvider) {
            ((RemoteProvider) p).thinkingStoredLevel = thinkingLevel;
            ((RemoteProvider) p).thinkingCustomLevelsJson =
                thinkingCustomLevels;
            ((RemoteProvider) p).thinkingEntry = current;
        }
        if (p instanceof LocalProvider) {
            ((LocalProvider) p).thinkingStoredLevel = thinkingLevel;
            ((LocalProvider) p).thinkingCustomLevelsJson =
                thinkingCustomLevels;
        }
    }
    private ModelEntry current;
    private volatile boolean busy = false;
    private volatile boolean loading = false;

    /** Application context stashed by the load calls, so execute
     *  can consult the provider store and the router settings,
     *  which both need a context the execute signature lacks. */
    private Context appCtx;

    /** The served line of the last routed turn ("model - door"),
     *  or "" when the active selection served the turn itself. */
    private volatile String lastServedLine = "";
    /**
     * The per-reply model stamp of the last settled turn,
     * captured here at generation time from the provider that
     * actually produced the reply (ServedStamp): the router's
     * served line when a routed turn switched doors, the
     * loaded entry's stamp line otherwise. The run layer
     * stores it on the reply's message record, so the stamp
     * names the producing model forever, whatever the screen's
     * selection or the thread's recorded model later says.
     * Empty before any turn settles and after a turn that
     * produced no reply.
     */
    private volatile String lastTurnModelLine = "";
    /** A plain-words notice about the last turn (for example the
     *  oversize local fallback notice), or "" when there is none. */
    private volatile String lastTurnNotice = "";
    /** The router's plain-words failure for the last routed turn,
     *  folded into lastFailureMessage while it is set. */
    private volatile String routedFailureMessage = "";
    /** This engine's own plain-words failure for the last turn
     *  (a refusal, an exception, or an empty reply), folded into
     *  lastFailureMessage ahead of the provider's own message.
     *  Set at the settle that ends the turn, never before. */
    private volatile String turnFailureMessage = "";

    void setTurnFailureMessage(String message) {
        turnFailureMessage = message == null ? "" : message;
    }
    /** One-shot routing override: the next execute routes even
     *  when the active selection is pinned. Consumed by execute. */
    private volatile boolean forceRouteOnce = false;
    /** True while the open thread carries a per-chat model
     *  override: the turn's effective pick is an explicit pick
     *  for that chat, so the router treats it as pinned for the
     *  turn. Set by the run layer, which owns the thread, before
     *  each execute. */
    private volatile boolean perChatPinned = false;

    // The last non-routed remote turn's reported usage and the
    // catalog identity of the provider that served it, for the
    // chat meta row's cost estimate. Token counts stay -1 and
    // the strings empty for local turns, routed turns (whose
    // serving provider this layer does not hold), and remote
    // turns whose stream reported no usage.
    private volatile long lastTurnInTokens = -1;
    private volatile long lastTurnOutTokens = -1;
    /** The last turn's full reported usage (0.36.144): the
     *  door's own total, the cached and cache-write splits
     *  inside the prompt count, the reasoning split inside
     *  the completion count, and the counted reasoning
     *  bytes. Each stays -1 when the door reported nothing
     *  for it, and the thought flag is the serving
     *  provider's own signal (the remote stream's or the
     *  local engine's last-generate flag). */
    private volatile long lastTurnTotalTokens = -1;
    private volatile long lastTurnCachedTokens = -1;
    private volatile long lastTurnCacheWriteTokens = -1;
    private volatile long lastTurnReasoningTokens = -1;
    private volatile long lastTurnReasoningBytes = -1;
    private volatile boolean lastTurnThought = false;
    private volatile String lastTurnProviderKey = "";
    private volatile String lastTurnModelId = "";
    /** Media tokens the last media turn consumed, snapshotted
     *  from the local provider when the turn finished. Zero on
     *  text turns and before any media turn: never estimated. */
    private volatile int lastTurnMediaTokens = 0;

    public int lastTurnMediaTokens() {
        return lastTurnMediaTokens;
    }

    /** The current provider when it is the local one, else null.
     *  The attach surfaces read the loaded session's senses
     *  through it. */
    public LocalProvider localProvider() {
        Provider p = provider;
        return p instanceof LocalProvider ? (LocalProvider) p : null;
    }

    public long lastTurnInTokens() {
        return lastTurnInTokens;
    }

    public long lastTurnOutTokens() {
        return lastTurnOutTokens;
    }

    public long lastTurnTotalTokens() {
        return lastTurnTotalTokens;
    }

    public long lastTurnCachedTokens() {
        return lastTurnCachedTokens;
    }

    public long lastTurnCacheWriteTokens() {
        return lastTurnCacheWriteTokens;
    }

    public long lastTurnReasoningTokens() {
        return lastTurnReasoningTokens;
    }

    public long lastTurnReasoningBytes() {
        return lastTurnReasoningBytes;
    }

    /** True when the last turn or step thought before
     *  answering, by the serving provider's own signal. */
    public boolean lastTurnThought() {
        return lastTurnThought;
    }

    /** Clear the full usage snapshot: a turn or step whose
     *  door reports nothing must not inherit an earlier
     *  turn's counts. Called at every turn and step start. */
    private void clearUsageSnapshot() {
        lastTurnInTokens = -1;
        lastTurnOutTokens = -1;
        lastTurnTotalTokens = -1;
        lastTurnCachedTokens = -1;
        lastTurnCacheWriteTokens = -1;
        lastTurnReasoningTokens = -1;
        lastTurnReasoningBytes = -1;
        lastTurnThought = false;
    }

    /** Snapshot the serving provider's reported usage and
     *  thought signal, before the done callback reads
     *  them. A remote provider fills every field it
     *  reported; the local engine reports no counts, so
     *  its snapshot carries only the thought flag. */
    private void snapshotUsage(Provider p) {
        if (p instanceof RemoteProvider) {
            RemoteProvider rp = (RemoteProvider) p;
            lastTurnInTokens = rp.lastPromptTokens;
            lastTurnOutTokens = rp.lastCompletionTokens;
            lastTurnTotalTokens = rp.lastTotalTokens;
            lastTurnCachedTokens = rp.lastCachedTokens;
            lastTurnCacheWriteTokens = rp.lastCacheWriteTokens;
            lastTurnReasoningTokens = rp.lastReasoningTokens;
            lastTurnReasoningBytes = rp.lastReasoningBytes;
            lastTurnThought = rp.lastThought();
            lastTurnProviderKey = rp.providerKey();
            lastTurnModelId = rp.modelId();
        } else {
            try {
                lastTurnThought = Core.nativeLastGenerateThought();
            } catch (Throwable ignored) {}
        }
    }

    public String lastTurnProviderKey() {
        return lastTurnProviderKey;
    }

    public String lastTurnModelId() {
        return lastTurnModelId;
    }

    public String lastServedLine() {
        return lastServedLine;
    }

    /** The last settled turn's per-reply model stamp. */
    public String lastTurnModelLine() {
        return lastTurnModelLine;
    }

    /**
     * Captures the producing model's stamp for a settling
     * turn, with the diag line and the Beacon pulse (event
     * name only) every stamp capture emits, so a wrong stamp
     * can be traced from the diag log to the turn that made it.
     */
    private void captureTurnStamp(String line) {
        lastTurnModelLine = line == null ? "" : line;
        if (!lastTurnModelLine.isEmpty()) {
            Core.nativeDiag("served stamp: " + lastTurnModelLine);
            Core.nativePulse("reply_stamped");
        }
    }

    public String lastTurnNotice() {
        return lastTurnNotice;
    }

    void setLastServedLine(String line) {
        lastServedLine = line == null ? "" : line;
    }

    void setLastTurnNotice(String notice) {
        lastTurnNotice = notice == null ? "" : notice;
    }

    void setRoutedFailureMessage(String message) {
        routedFailureMessage = message == null ? "" : message;
    }

    /** Arms (or clears) the one-shot routing override. */
    public void setForceRouteOnce(boolean on) {
        forceRouteOnce = on;
    }

    /** Marks whether the open thread's per-chat override pins
     *  this turn against routing. */
    public void setPerChatPinned(boolean pinned) {
        perChatPinned = pinned;
    }

    /** Reads and clears the one-shot routing override. */
    boolean consumeForceRouteOnce() {
        boolean was = forceRouteOnce;
        forceRouteOnce = false;
        return was;
    }

    // Session counters for the Context & limits sheet: cumulative
    // input and reply characters and a count of completed turns,
    // accumulated here because this layer sees every turn. The
    // sheet turns characters into token estimates; the engine
    // itself reports no token counts.
    private long sessionInputChars = 0;
    private long sessionOutputChars = 0;
    private long sessionActiveMs = 0;
    private int sessionRequests = 0;

    public synchronized long sessionInputChars() {
        return sessionInputChars;
    }

    public synchronized long sessionOutputChars() {
        return sessionOutputChars;
    }

    public synchronized long sessionActiveMs() {
        return sessionActiveMs;
    }

    public synchronized int sessionRequests() {
        return sessionRequests;
    }

    private synchronized void recordTurn(int inputChars, int outputChars,
                                         long durationMs) {
        sessionInputChars += inputChars;
        sessionOutputChars += outputChars;
        sessionActiveMs += durationMs;
        sessionRequests++;
    }

    public boolean isReady() {
        return provider != null && provider.isReady();
    }

    public boolean isBusy() {
        return busy;
    }

    public ModelEntry current() {
        return current;
    }

    /** File name of the loaded model, or "" when none is loaded. */
    public String currentFile() {
        return current != null ? current.fileName : "";
    }

    /**
     * Builds a LocalProvider for the entry and loads it. On
     * success the new provider becomes current and the old one is
     * released; on failure the previous provider stays current.
     * The callback may arrive on a background thread.
     */
    public void loadModel(Context ctx, final ModelEntry e, final LoadCallback cb) {
        if (ctx != null) appCtx = ctx.getApplicationContext();
        if (e == null) {
            Core.nativeDiag("load refused: no model entry");
            if (cb != null) cb.onLoaded(false);
            return;
        }
        if (loading) {
            Core.nativeDiag("load refused: a load is already running");
            if (cb != null) cb.onLoaded(false);
            return;
        }
        loading = true;
        Core.nativeDiag("load start");
        File filesDir = ctx.getFilesDir();
        final LocalProvider next = new LocalProvider(e,
            LocalProvider.modelPathFor(filesDir, e),
            new File(filesDir, DIAG_FILE_NAME).getAbsolutePath());
        next.thinkingStoredLevel = thinkingLevel;
        next.load(ok -> finishLoad(next, e, ok, cb));
    }

    /**
     * Loads the provider behind an entry, local or remote. A
     * remote entry builds a RemoteProvider from its stored
     * provider record and remote model id; on success the new
     * provider becomes current and the old one is released, and
     * on failure the previous provider stays current. A local
     * entry goes through loadModel unchanged. The callback may
     * arrive on a background thread.
     */
    public void loadEntry(Context ctx, final ModelEntry e,
                          final LoadCallback cb) {
        if (ctx != null) appCtx = ctx.getApplicationContext();
        if (e == null) {
            Core.nativeDiag("load refused: no model entry");
            if (cb != null) cb.onLoaded(false);
            return;
        }
        if (!e.isRemote()) {
            loadModel(ctx, e, cb);
            return;
        }
        if (loading) {
            Core.nativeDiag("load refused: a load is already running");
            if (cb != null) cb.onLoaded(false);
            return;
        }
        ProviderStore.Record rec = ProviderStore.get(ctx, e.providerId);
        if (rec == null) {
            Core.nativeDiag("load refused: provider record missing");
            if (cb != null) cb.onLoaded(false);
            return;
        }
        loading = true;
        Core.nativeDiag("load start");
        final RemoteProvider next =
            new RemoteProvider(ctx, rec, e.remoteModelId);
        next.thinkingStoredLevel = thinkingLevel;
        next.thinkingCustomLevelsJson = thinkingCustomLevels;
        next.thinkingEntry = e;
        next.load(ok -> finishLoad(next, e, ok, cb));
    }

    /** Settles a finished load: reports it, swaps the provider in
     *  on success, and releases the loser either way. */
    private void finishLoad(Provider next, ModelEntry e, boolean ok,
                            LoadCallback cb) {
        loading = false;
        Core.nativeDiag("load result ok=" + ok);
        Core.nativePulse(ok ? "load_ok" : "load_error");
        if (ok) {
            Provider old = provider;
            provider = next;
            current = e;
            if (old != null && old != next) old.release();
        } else {
            next.release();
        }
        if (cb != null) cb.onLoaded(ok);
    }

    /**
     * The plain-words reason the last turn failed with: this
     * engine's own settle message first, then the router's,
     * then the serving provider's, remote or local. Empty only
     * when no seam recorded a cause; the run layer then words
     * the no-reason sentence itself through FailureText, so a
     * bare failure marker never reaches the user.
     */
    public String lastFailureMessage() {
        String own = turnFailureMessage;
        if (own != null && !own.isEmpty()) return own;
        String routed = routedFailureMessage;
        if (routed != null && !routed.isEmpty()) return routed;
        Provider p = provider;
        if (p instanceof RemoteProvider) {
            String m = ((RemoteProvider) p).lastErrorMessage();
            return m == null ? "" : m;
        }
        if (p instanceof LocalProvider) {
            String m = ((LocalProvider) p).lastErrorMessage();
            return m == null ? "" : m;
        }
        return "";
    }

    /** The serving label for failure wording: the current
     *  entry's title when one is loaded, else a plain name. */
    String servingLabel() {
        if (current != null && current.title != null
                && !current.title.isEmpty()) {
            return current.title;
        }
        Provider p = provider;
        if (p instanceof LocalProvider) return "The on-device model";
        if (p instanceof RemoteProvider) {
            String t = ((RemoteProvider) p).title();
            return t == null || t.isEmpty() ? "The provider" : t;
        }
        return "The provider";
    }

    /**
     * Runs one turn. Refuses, with a diagnostic, while busy or not
     * ready; the refusal still reports through onDone so callers
     * settle their state. Pieces and the final callback may arrive
     * on a background thread.
     */
    public void execute(final String userText, final ExecListener l) {
        execute(userText, null, l);
    }

    /**
     * Runs one turn with a conversation history of {role, content}
     * pairs, or with just the user text when history is null. The
     * history goes to the provider's list-based generate, which a
     * remote provider sends in full and a local provider reduces
     * to the last user message, so both paths share this code.
     */
    public void execute(final String userText,
                        final List<String[]> history,
                        final ExecListener l) {
        lastServedLine = "";
        lastTurnModelLine = "";
        lastTurnNotice = "";
        routedFailureMessage = "";
        turnFailureMessage = "";
        clearUsageSnapshot();
        lastTurnProviderKey = "";
        lastTurnModelId = "";
        lastTurnMediaTokens = 0;
        if (busy) {
            Core.nativeDiag("generate refused: engine already busy");
            setTurnFailureMessage("Another reply is still "
                + "running, so this message was not answered.");
            safeDone(l, false, 0, "");
            return;
        }
        if (!isReady()) {
            Core.nativeDiag("generate refused: no model ready");
            setTurnFailureMessage("No model is loaded and ready, "
                + "so this message was not answered.");
            safeDone(l, false, 0, "");
            return;
        }
        syncThinking();
        boolean forcedOnce = consumeForceRouteOnce();
        boolean routed = appCtx != null && current != null
            && Router.shouldRoute(appCtx, current, forcedOnce,
                perChatPinned);
        if (routed) {
            busy = true;
            Core.nativeDiag("generate start (routed), chars="
                + userText.length());
            final long routeStartNs = System.nanoTime();
            final StringBuilder routeFull = new StringBuilder();
            ExecListener wrappedListener = new ExecListener() {
                @Override
                public void onPiece(String piece) {
                    if (piece == null || piece.isEmpty()) return;
                    routeFull.append(piece);
                    if (l != null) {
                        try { l.onPiece(piece); } catch (Throwable ignored) {}
                    }
                }

                @Override
                public void onDone(boolean okIn, long durationMs,
                                   String finalText) {
                    boolean ok = okIn;
                    if (ok && routeFull.length() == 0) {
                        ok = false;
                        setRoutedFailureMessage(
                            FailureText.emptyReply(servingLabel()));
                    }
                    // The router set the served line before this
                    // call when it switched doors; when it is
                    // empty the shelf door that served is the
                    // loaded entry itself, so its stamp stands.
                    captureTurnStamp(lastServedLine.isEmpty()
                        ? ServedStamp.ofEntry(current) : lastServedLine);
                    long measuredMs =
                        (System.nanoTime() - routeStartNs) / 1_000_000L;
                    recordTurn(userText.length(), routeFull.length(),
                        measuredMs);
                    Core.nativeDiag("generate result (routed) ok=" + ok);
                    Core.nativePulse(ok ? "generate_ok" : "generate_error");
                    busy = false;
                    safeDone(l, ok, measuredMs, routeFull.toString());
                }
            };
            try {
                new Router().run(this, appCtx, userText, history,
                    wrappedListener);
            } catch (Throwable t) {
                Core.nativeDiag("generate ERROR: " + t);
                Core.nativePulse("generate_error");
                setTurnFailureMessage(FailureText.appFailure(
                    "The routed generate", t));
                busy = false;
                long measuredMs =
                    (System.nanoTime() - routeStartNs) / 1_000_000L;
                recordTurn(userText.length(), routeFull.length(),
                    measuredMs);
                safeDone(l, false, measuredMs, routeFull.toString());
            }
            return;
        }
        busy = true;
        Core.nativeDiag("generate start, chars=" + userText.length());
        final long startNs = System.nanoTime();
        final StringBuilder full = new StringBuilder();
        try {
            Provider.GenListener genListener = new Provider.GenListener() {
                @Override
                public void onPiece(String piece) {
                    if (piece == null || piece.isEmpty()) return;
                    full.append(piece);
                    if (l != null) {
                        try { l.onPiece(piece); } catch (Throwable ignored) {}
                    }
                }

                @Override
                public void onUsageLive(String usageJson) {
                    if (l != null) {
                        try { l.onUsageLive(usageJson); }
                        catch (Throwable ignored) {}
                    }
                }

                @Override
                public void onDone(boolean okIn) {
                    boolean ok = okIn;
                    if (ok && full.length() == 0) {
                        ok = false;
                        setTurnFailureMessage(FailureText.emptyReply(
                            servingLabel()));
                    }
                    if (!ok && turnFailureMessage.isEmpty()) {
                        String cause = lastFailureMessage();
                        if (!cause.isEmpty()) {
                            Core.nativeDiag("chat engine: "
                                + FailureText.diagLine(cause));
                        }
                    }
                    long durationMs =
                        (System.nanoTime() - startNs) / 1_000_000L;
                    // Snapshot the serving provider's
                    // reported usage before the done callback, so
                    // the meta row can price this exact turn. A
                    // local provider leaves the counts empty.
                    Provider p = provider;
                    snapshotUsage(p);
                    captureTurnStamp(ServedStamp.ofEntry(current));
                    recordTurn(userText.length(), full.length(), durationMs);
                    Core.nativeDiag("generate result ok=" + ok
                        + ", thought=" + Core.nativeLastGenerateThought());
                    Core.nativePulse(ok ? "generate_ok" : "generate_error");
                    busy = false;
                    safeDone(l, ok, durationMs, full.toString());
                }
            };
            if (history != null) {
                provider.generate(history, genListener);
            } else {
                provider.generate(userText, genListener);
            }
        } catch (Throwable t) {
            Core.nativeDiag("generate ERROR: " + t);
            Core.nativePulse("generate_error");
            setTurnFailureMessage(FailureText.appFailure(
                "The generate", t));
            busy = false;
            long durationMs = (System.nanoTime() - startNs) / 1_000_000L;
            recordTurn(userText.length(), full.length(), durationMs);
            safeDone(l, false, durationMs, full.toString());
        }
    }

    /**
     * Runs one media turn: the user text plus attachments named
     * by mediaJson ([{"kind","path"}], the shape MediaItems
     * builds). Media turns never route: they run only on a ready
     * LocalProvider whose loaded session reports the sense for
     * every kind in mediaJson. Any other state refuses, with a
     * diagnostic and a plain-words notice in lastTurnNotice, and
     * still reports through onDone so callers settle. On done,
     * the provider's media token count is snapshotted into
     * lastTurnMediaTokens, the way a remote turn's usage is.
     */
    public void executeMedia(final String userText,
                             final List<String[]> history,
                             final String mediaJson,
                             final ExecListener l) {
        lastServedLine = "";
        lastTurnModelLine = "";
        lastTurnNotice = "";
        routedFailureMessage = "";
        turnFailureMessage = "";
        clearUsageSnapshot();
        lastTurnProviderKey = "";
        lastTurnModelId = "";
        lastTurnMediaTokens = 0;
        if (busy) {
            Core.nativeDiag("media generate refused: engine already busy");
            lastTurnNotice = "Another reply is still running, so this"
                + " message was not sent.";
            safeDone(l, false, 0, "");
            return;
        }
        Provider p = provider;
        if (p == null || !p.isReady() || !(p instanceof LocalProvider)) {
            Core.nativeDiag("media generate refused: the current model"
                + " is not the on-device model");
            lastTurnNotice = "Only the on-device multimodal model can"
                + " look at attachments, so this message was not sent.";
            safeDone(l, false, 0, "");
            return;
        }
        final LocalProvider local = (LocalProvider) p;
        LocalProvider.MediaSupport support = local.mediaSupport();
        // Read text in images (KG28): when the loaded
        // model cannot see photos but can hear any audio
        // riding along, and the switch is on, the photos
        // are read on this phone and the message goes out
        // as text through the ordinary text path, the way
        // the original feeds a blind model. A read that
        // cannot run falls through to the refusal below.
        {
            java.util.List<String> kinds = MediaItems.kindsOf(mediaJson);
            boolean imageUncovered = kinds.contains(MediaItems.KIND_IMAGE)
                    && !support.vision;
            boolean audioUncovered = kinds.contains(MediaItems.KIND_AUDIO)
                    && !support.audio;
            if (imageUncovered && !audioUncovered
                    && ImageText.isEnabled()) {
                String substituted = ImageText.substituteForMedia(
                    appCtx, userText, mediaJson);
                if (substituted != null) {
                    Core.nativeDiag("media generate: images read as"
                        + " text for a model that cannot see them");
                    execute(substituted, history, l);
                    return;
                }
            }
        }
        for (String kind : MediaItems.kindsOf(mediaJson)) {
            boolean covered = MediaItems.KIND_IMAGE.equals(kind)
                    ? support.vision
                    : MediaItems.KIND_AUDIO.equals(kind)
                        ? support.audio : false;
            if (!covered) {
                String what = MediaItems.KIND_IMAGE.equals(kind)
                    ? "see photos" : MediaItems.KIND_AUDIO.equals(kind)
                        ? "hear audio" : "take attachments";
                Core.nativeDiag("media generate refused: the loaded"
                    + " model cannot " + what);
                lastTurnNotice = "The current model cannot " + what
                    + ", so this message was not sent. The multimodal"
                    + " model can, once its vision and audio file is"
                    + " on this phone.";
                safeDone(l, false, 0, "");
                return;
            }
        }
        busy = true;
        Core.nativeDiag("media generate start, chars=" + userText.length());
        final long startNs = System.nanoTime();
        final StringBuilder full = new StringBuilder();
        try {
            Provider.GenListener genListener = new Provider.GenListener() {
                @Override
                public void onPiece(String piece) {
                    if (piece == null || piece.isEmpty()) return;
                    full.append(piece);
                    if (l != null) {
                        try { l.onPiece(piece); } catch (Throwable ignored) {}
                    }
                }

                @Override
                public void onDone(boolean okIn) {
                    boolean ok = okIn;
                    if (ok && full.length() == 0) {
                        ok = false;
                        setTurnFailureMessage(FailureText.emptyReply(
                            servingLabel()));
                    }
                    long durationMs =
                        (System.nanoTime() - startNs) / 1_000_000L;
                    lastTurnMediaTokens = local.lastMediaTokens();
                    captureTurnStamp(ServedStamp.ofEntry(current));
                    recordTurn(userText.length(), full.length(), durationMs);
                    Core.nativeDiag("media generate result ok=" + ok
                        + ", mediaTokens=" + lastTurnMediaTokens);
                    Core.nativePulse(ok ? "generate_ok" : "generate_error");
                    busy = false;
                    safeDone(l, ok, durationMs, full.toString());
                }
            };
            if (history != null) {
                local.generateMedia(history, mediaJson, genListener);
            } else {
                local.generateMedia(userText, mediaJson, genListener);
            }
        } catch (Throwable t) {
            Core.nativeDiag("media generate ERROR: " + t);
            Core.nativePulse("generate_error");
            setTurnFailureMessage(FailureText.appFailure(
                "The media generate", t));
            busy = false;
            long durationMs = (System.nanoTime() - startNs) / 1_000_000L;
            recordTurn(userText.length(), full.length(), durationMs);
            safeDone(l, false, durationMs, full.toString());
        }
    }

    /**
     * The plain-words code of the current provider's last step
     * failure, when it is a remote provider; empty otherwise.
     * Pairs with lastStepErrorMessage so the loop layer can
     * build its outcome report for a failed step the way the run
     * layer uses lastFailureMessage for a failed turn.
     */
    public String lastStepErrorCode() {
        Provider p = provider;
        if (p instanceof RemoteProvider) {
            String c = ((RemoteProvider) p).lastErrorCode();
            return c == null ? "" : c;
        }
        if (p instanceof LocalProvider) {
            String c = ((LocalProvider) p).lastErrorCode();
            return c == null ? "" : c;
        }
        return "";
    }

    /**
     * The plain-words message of the current provider's last
     * step failure, when it is a remote provider; empty
     * otherwise. See lastStepErrorCode.
     */
    public String lastStepErrorMessage() {
        Provider p = provider;
        if (p instanceof RemoteProvider) {
            String m = ((RemoteProvider) p).lastErrorMessage();
            return m == null ? "" : m;
        }
        if (p instanceof LocalProvider) {
            String m = ((LocalProvider) p).lastErrorMessage();
            return m == null ? "" : m;
        }
        return "";
    }

    /** NG14: the last step failure's HTTP status from a
     *  remote provider, or -1 when none was reported. */
    public int lastStepErrorStatus() {
        Provider p = provider;
        if (p instanceof RemoteProvider) {
            return ((RemoteProvider) p).lastErrorStatus();
        }
        return -1;
    }

    /** NG14: the last step failure's Retry-After in
     *  seconds from a remote provider, or -1. */
    public long lastStepRetryAfterSeconds() {
        Provider p = provider;
        if (p instanceof RemoteProvider) {
            return ((RemoteProvider) p).lastRetryAfterSeconds();
        }
        return -1;
    }

    /** NG14: the last step failure's own retryable flag
     *  from a remote provider, or null when it took no
     *  position (or the provider is not remote). */
    public Boolean lastStepRetryable() {
        Provider p = provider;
        if (p instanceof RemoteProvider) {
            return ((RemoteProvider) p).lastRetryable();
        }
        return null;
    }

    /**
     * Runs ONE model step against the current provider, with no
     * routing: the messages JSON (which may carry tool plumbing)
     * goes verbatim to a remote provider's generateRaw, or to a
     * local provider's generateRaw, which reduces it to the
     * last user message. This is the direct path an agent loop
     * drives step by step; a step that wants routing goes
     * through execute instead, untouched.
     *
     * Refuses, with a diagnostic, while busy or not ready; the
     * refusal still reports through onDone so callers settle
     * their state. The busy flag is the same one execute uses,
     * so a step in flight makes execute refuse and a turn in
     * flight makes a step refuse. Pieces and the final callback
     * may arrive on a background thread.
     *
     * The finish reason is derived here because the providers
     * do not report one: on a successful step it is "tool_calls"
     * when the step produced tool calls and "stop" otherwise;
     * a failed step reports "".
     */
    public void executeStep(final String messagesJson,
                            final int maxTokens,
                            final StepListener l) {
        executeStep(messagesJson, maxTokens, null, l);
    }

    /**
     * executeStep with tool definitions: a non-empty toolsJson
     * (a JSON array of tool definitions) is offered to a remote
     * provider, whose request builder path carries a top-level
     * tools array. A local provider carries the same definitions
     * through its grammar path instead (generateRawWithTools):
     * the reply is constrained to the call envelope, parsed, and
     * reported through the same onToolCalls channel, so a step
     * sees one shape from either brain. With no tools offered,
     * the local step is a plain generate, as before.
     */
    public void executeStep(final String messagesJson,
                            final int maxTokens,
                            final String toolsJson,
                            final StepListener l) {
        lastTurnModelLine = "";
        turnFailureMessage = "";
        if (busy) {
            Core.nativeDiag("step refused: engine already busy");
            setTurnFailureMessage("Another reply is still "
                + "running, so this step was not run.");
            safeStepDone(l, false, "", "", "", 0);
            return;
        }
        if (!isReady()) {
            Core.nativeDiag("step refused: no model ready");
            setTurnFailureMessage("No model is loaded and ready, "
                + "so this step was not run.");
            safeStepDone(l, false, "", "", "", 0);
            return;
        }
        syncThinking();
        final Provider p = provider;
        if (!(p instanceof RemoteProvider)
                && !(p instanceof LocalProvider)) {
            Core.nativeDiag("step refused: provider cannot run steps");
            safeStepDone(l, false, "", "", "", 0);
            return;
        }
        // The step path reports the door's usage through the
        // same snapshot the chat path fills (see execute), so
        // clear it at step start: a step whose door reports
        // nothing must not inherit an earlier turn's counts.
        clearUsageSnapshot();
        lastTurnProviderKey = "";
        lastTurnModelId = "";
        final boolean remote = p instanceof RemoteProvider;
        final int inputChars = messagesJson == null ? 0
            : messagesJson.length();
        busy = true;
        Core.nativeDiag("step start, chars=" + inputChars);
        final long startNs = System.nanoTime();
        final StringBuilder full = new StringBuilder();
        final String[] toolCalls = new String[]{""};
        try {
            Provider.GenListener genListener = new Provider.GenListener() {
                @Override
                public void onPiece(String piece) {
                    if (piece == null || piece.isEmpty()) return;
                    full.append(piece);
                    if (l != null) {
                        try { l.onPiece(piece); } catch (Throwable ignored) {}
                    }
                }

                @Override
                public void onToolCalls(String toolCallsJson) {
                    toolCalls[0] = toolCallsJson == null ? ""
                        : toolCallsJson;
                }

                @Override
                public void onToolCallsLive(String toolCallsJson) {
                    if (l != null) {
                        try { l.onToolCallsLive(toolCallsJson); }
                        catch (Throwable ignored) {}
                    }
                }

                @Override
                public void onUsageLive(String usageJson) {
                    if (l != null) {
                        try { l.onUsageLive(usageJson); }
                        catch (Throwable ignored) {}
                    }
                }

                @Override
                public void onDone(boolean ok) {
                    long durationMs =
                        (System.nanoTime() - startNs) / 1_000_000L;
                    String calls = toolCalls[0];
                    String finishReason = "";
                    if (ok) {
                        finishReason = calls.isEmpty()
                            ? "stop" : "tool_calls";
                    }
                    // Snapshot the serving provider's
                    // reported usage before the done callback,
                    // exactly as execute does for chat turns:
                    // the agent driver's step report reads these
                    // fields to price the step (NG15), and
                    // without them a remote step reports no
                    // usage at all. A local provider leaves
                    // the counts empty.
                    snapshotUsage(p);
                    captureTurnStamp(ServedStamp.ofEntry(current));
                    recordTurn(inputChars, full.length(), durationMs);
                    Core.nativeDiag("step result ok=" + ok);
                    Core.nativePulse(ok ? "generate_ok" : "generate_error");
                    busy = false;
                    safeStepDone(l, ok, full.toString(), calls,
                        finishReason, durationMs);
                }
            };
            if (remote) {
                ((RemoteProvider) p).generateRaw(messagesJson, maxTokens,
                    toolsJson, genListener);
            } else if (toolsJson != null && !toolsJson.isEmpty()) {
                ((LocalProvider) p).generateRawWithTools(messagesJson,
                    maxTokens, toolsJson, genListener);
            } else {
                ((LocalProvider) p).generateRaw(messagesJson, maxTokens,
                    genListener);
            }
        } catch (Throwable t) {
            Core.nativeDiag("step ERROR: " + t);
            Core.nativePulse("generate_error");
            setTurnFailureMessage(FailureText.appFailure(
                "The model step", t));
            busy = false;
            long durationMs = (System.nanoTime() - startNs) / 1_000_000L;
            recordTurn(inputChars, full.length(), durationMs);
            safeStepDone(l, false, full.toString(), "", "", durationMs);
        }
    }

    /**
     * Cancels the current step on every path it can be
     * running on (KG17), so the caller's stop lands inside
     * the step instead of at the next step boundary:
     * a RemoteProvider aborts its in-flight request (its
     * cancel disconnects the connection being read and the
     * stream settles as cancelled, never as success), a
     * LocalProvider cuts its generate mid stream through
     * the bridge cancel token, and the workspace run
     * cancel latch is set so a tool step in flight (above
     * all a Bash command) is cut at its next poll. The
     * step's own settle still reports to the session,
     * which answers stopped, and the driver settles the
     * run record as stopped from that report.
     */
    public void cancelStep() {
        Provider p = provider;
        if (p instanceof RemoteProvider) {
            ((RemoteProvider) p).cancel();
        } else if (p instanceof LocalProvider) {
            ((LocalProvider) p).cancel();
        }
        try {
            Core.nativeRequestRunCancel();
        } catch (Throwable t) {
            Core.nativeDiag("engine run cancel ERROR: " + t);
        }
    }

    private void safeStepDone(StepListener l, boolean ok, String finalText,
                              String toolCallsJson, String finishReason,
                              long durationMs) {
        if (l == null) return;
        try {
            l.onDone(ok, finalText, toolCallsJson, finishReason, durationMs);
        } catch (Throwable t) {
            Core.nativeDiag("engine step listener ERROR: " + t);
        }
    }

    private void safeDone(ExecListener l, boolean ok, long durationMs,
                          String finalText) {
        if (l == null) return;
        try {
            l.onDone(ok, durationMs, finalText);
        } catch (Throwable t) {
            Core.nativeDiag("engine listener ERROR: " + t);
        }
    }
}
