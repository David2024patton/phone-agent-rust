package net.itak.phoneagent;

import android.content.Context;

import java.util.ArrayList;
import java.util.List;

/**
 * The run layer: schedules turns for one chat thread and owns its
 * state and persistence. It creates the thread on first send,
 * titles it from the first user message, appends and saves
 * messages through ChatStore, and drives the screen only through
 * RunnerUi. It never touches LlamaBridge and never touches views.
 */
public class ChatRunner {

    public static final int PHASE_THINKING = 0;
    public static final int PHASE_ANSWERING = 1;
    public static final int PHASE_IDLE = 2;

    public static final String ROLE_USER = "user";
    public static final String ROLE_ASSISTANT = "assistant";
    public static final String FAILED_SUFFIX = "\n[generation failed]";

    /** Prefix of a stored assistant message that records a plain
     *  provider failure instead of a reply. */
    public static final String FAILURE_PREFIX =
        "The provider could not answer:";

    /** Marker stored after a partial reply when a turn stops
     *  partway: the partial text stands, then this note names the
     *  failure in plain words. */
    public static final String STOPPED_PARTWAY_INFIX =
        "\n\n[Stopped partway: ";
    public static final String STOPPED_PARTWAY_SUFFIX = "]";

    /** Separator between a turn notice and the reply it heads. */
    public static final String NOTICE_SEPARATOR = "\n\n";

    public interface RunnerUi {
        void onUserMessage(String text);
        void onReplyStart();
        /** The full reply text so far, not just the new piece. */
        void onReplyPiece(String fullTextSoFar);
        void onReplyDone(String finalText, boolean ok, long durationMs);
        void onPhase(int phase);
    }

    private final Context ctx;
    private final ChatEngine engine;
    private final RunnerUi ui;
    private ChatStore.ThreadData thread;
    private ModelEntry selected;
    private volatile boolean busy = false;

    public ChatRunner(Context ctx, ChatEngine engine,
                      ChatStore.ThreadData threadOrNull,
                      ModelEntry selected, RunnerUi ui) {
        this.ctx = ctx.getApplicationContext();
        this.engine = engine;
        this.thread = threadOrNull;
        this.selected = selected;
        this.ui = ui;
    }

    public ChatStore.ThreadData thread() {
        return thread;
    }

    public boolean isBusy() {
        return busy;
    }

    /** Follows a model pick made after this runner was built. */
    public void setSelected(ModelEntry e) {
        selected = e;
    }

    /**
     * The history for a turn from the stored messages: every
     * message as a {role, text} pair, with the failure marker
     * stripped from assistant texts so a past failure is not fed
     * back to the provider as if it were part of the reply.
     * A thread carrying a system prompt (a Pal's prompt,
     * Phase 4) leads with it as a {"system", prompt} pair:
     * remote providers send it as the system message, and the
     * local provider lifts it into the session's system slot.
     */
    private List<String[]> buildHistory() {
        List<String[]> history = new ArrayList<String[]>();
        if (thread == null) return history;
        if (thread.systemPrompt != null
                && !thread.systemPrompt.isEmpty()) {
            history.add(new String[]{"system", thread.systemPrompt});
        }
        for (ChatStore.Msg m : thread.messages) {
            String t = m.text == null ? "" : m.text;
            if (ROLE_ASSISTANT.equals(m.role)
                    && t.endsWith(FAILED_SUFFIX)) {
                t = t.substring(0, t.length() - FAILED_SUFFIX.length());
            }
            history.add(new String[]{m.role, t});
        }
        return history;
    }

    /**
     * The listener one turn reports through, shared by send and
     * resend: pieces stream to the screen, and on done the reply
     * (or the failure wording) is stored, the thread is saved,
     * and the screen settles. A turn that produced partial text
     * before failing keeps that text, with the failure stated
     * after it; a successful turn with an engine notice stores
     * the notice ahead of the reply.
     */
    private ChatEngine.ExecListener newTurnListener() {
        final StringBuilder full = new StringBuilder();
        final boolean[] answering = {false};
        return new ChatEngine.ExecListener() {
            @Override
            public void onPiece(String piece) {
                full.append(piece);
                if (!answering[0]) {
                    answering[0] = true;
                    ui.onPhase(PHASE_ANSWERING);
                }
                ui.onReplyPiece(full.toString());
            }

            @Override
            public void onDone(boolean ok, long durationMs,
                               String finalText) {
                String failure = ok || engine == null
                    ? "" : engine.lastFailureMessage();
                String stored;
                if (ok) {
                    String notice = engine == null
                        ? "" : engine.lastTurnNotice();
                    if (notice != null && !notice.isEmpty()) {
                        stored = notice + NOTICE_SEPARATOR + finalText;
                    } else {
                        stored = finalText;
                    }
                } else if (finalText != null && !finalText.isEmpty()
                        && failure != null && !failure.isEmpty()) {
                    // The partial reply stands and the failure is
                    // stated after it, in plain words.
                    stored = finalText + STOPPED_PARTWAY_INFIX
                        + failure + STOPPED_PARTWAY_SUFFIX;
                } else if (failure != null && !failure.isEmpty()) {
                    // A remote failure carries a plain-words reason;
                    // store that as the message so the user sees
                    // what went wrong instead of a bare marker.
                    stored = FAILURE_PREFIX + " " + failure;
                } else {
                    stored = finalText + FAILED_SUFFIX;
                }
                if (thread != null) {
                    thread.messages.add(new ChatStore.Msg(
                        ROLE_ASSISTANT, stored,
                        System.currentTimeMillis()));
                    ChatStore.save(ctx, thread);
                }
                busy = false;
                ui.onPhase(PHASE_IDLE);
                ui.onReplyDone(stored, ok, durationMs);
            }
        };
    }

    /**
     * Sends one user message. Returns false, with a diagnostic,
     * when the engine is busy or not ready; nothing is appended or
     * saved in that case.
     */
    public boolean send(final String text) {
        if (busy) {
            Core.nativeDiag("send refused: a reply is already running");
            return false;
        }
        if (engine == null || !engine.isReady()) {
            Core.nativeDiag("send refused: model not ready");
            return false;
        }
        if (thread == null) {
            thread = ChatStore.create(
                selected != null ? selected.fileName : "");
            // A brand-new thread inherits the active Pal's brain
            // and prompt before its first save. Guarded: a
            // missing or failed Pals state changes nothing, and
            // the thread is created exactly as before.
            try {
                Pals.applyActive(ctx, thread);
            } catch (Throwable t) {
                Core.nativeDiag("pals: apply on new thread skipped: "
                    + t.getClass().getSimpleName());
            }
        }
        if (ChatStore.DEFAULT_TITLE.equals(thread.title)) {
            thread.title = ChatStore.titleFor(text);
        }
        thread.messages.add(new ChatStore.Msg(
            ROLE_USER, text, System.currentTimeMillis()));
        ChatStore.save(ctx, thread);

        final List<String[]> history = buildHistory();

        busy = true;
        ui.onUserMessage(text);
        ui.onReplyStart();
        ui.onPhase(PHASE_THINKING);

        // The turn's effective pick is the thread override when
        // one is set (ModelScope is the one resolution path, and
        // the screen keeps the engine loaded with that pick);
        // an override pick is explicit for this chat, so the
        // engine pins the turn against routing.
        engine.setPerChatPinned(ModelScope.hasOverride(thread));
        engine.execute(text, history, newTurnListener());
        return true;
    }

    /**
     * Re-runs the last user message as a fresh turn, for a reply
     * that failed or stopped partway. Returns false when a turn
     * is already running, when there is no thread, or when the
     * thread holds no user message. A trailing assistant message
     * that records a failure is dropped first, so the retry does
     * not stack a second failure note under the first. The user
     * bubble already exists, so the screen is not told about a
     * new user message; the thread is saved after the turn by
     * the shared turn listener, exactly as send saves it.
     */
    public boolean resendLastUser() {
        if (busy) {
            Core.nativeDiag("resend refused: a reply is already running");
            return false;
        }
        if (thread == null) {
            Core.nativeDiag("resend refused: no thread");
            return false;
        }
        if (engine == null) {
            Core.nativeDiag("resend refused: no engine");
            return false;
        }
        String lastUserText = null;
        for (int i = thread.messages.size() - 1; i >= 0; i--) {
            ChatStore.Msg m = thread.messages.get(i);
            if (ROLE_USER.equals(m.role)) {
                lastUserText = m.text == null ? "" : m.text;
                break;
            }
        }
        if (lastUserText == null) {
            Core.nativeDiag("resend refused: no user message in thread");
            return false;
        }
        int lastIdx = thread.messages.size() - 1;
        if (lastIdx >= 0) {
            ChatStore.Msg last = thread.messages.get(lastIdx);
            String t = last.text == null ? "" : last.text;
            if (ROLE_ASSISTANT.equals(last.role)
                    && (t.startsWith(FAILURE_PREFIX)
                        || t.endsWith(FAILED_SUFFIX))) {
                thread.messages.remove(lastIdx);
                ChatStore.save(ctx, thread);
            }
        }

        final List<String[]> history = buildHistory();

        busy = true;
        ui.onReplyStart();
        ui.onPhase(PHASE_THINKING);

        engine.setPerChatPinned(ModelScope.hasOverride(thread));
        engine.execute(lastUserText, history, newTurnListener());
        return true;
    }
}
