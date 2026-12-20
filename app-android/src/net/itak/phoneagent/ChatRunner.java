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
        }
        if (ChatStore.DEFAULT_TITLE.equals(thread.title)) {
            thread.title = ChatStore.titleFor(text);
        }
        thread.messages.add(new ChatStore.Msg(
            ROLE_USER, text, System.currentTimeMillis()));
        ChatStore.save(ctx, thread);

        // The history for this turn: every stored message as a
        // {role, text} pair, with the failure marker stripped from
        // assistant texts so a past failure is not fed back to the
        // provider as if it were part of the reply.
        final List<String[]> history = new ArrayList<String[]>();
        for (ChatStore.Msg m : thread.messages) {
            String t = m.text == null ? "" : m.text;
            if (ROLE_ASSISTANT.equals(m.role)
                    && t.endsWith(FAILED_SUFFIX)) {
                t = t.substring(0, t.length() - FAILED_SUFFIX.length());
            }
            history.add(new String[]{m.role, t});
        }

        busy = true;
        ui.onUserMessage(text);
        ui.onReplyStart();
        ui.onPhase(PHASE_THINKING);

        final StringBuilder full = new StringBuilder();
        final boolean[] answering = {false};
        engine.execute(text, history, new ChatEngine.ExecListener() {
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
                    stored = finalText;
                } else if (failure != null && !failure.isEmpty()) {
                    // A remote failure carries a plain-words reason;
                    // store that as the message so the user sees
                    // what went wrong instead of a bare marker.
                    stored = "The provider could not answer: " + failure;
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
        });
        return true;
    }
}
