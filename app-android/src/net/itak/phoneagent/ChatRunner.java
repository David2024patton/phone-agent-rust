package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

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
    /** Legacy bare marker written by builds before 0.36.62.
     *  Nothing writes it any more: it is kept only so history
     *  building can strip it from old stored messages and the
     *  resend path can recognize an old failure message. New
     *  failures always carry their cause in plain words
     *  (FailureText). */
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

    /** The folded summary message shape, mirrored from the
     *  core's compaction (core/07-agent-loop/src/compact.rs,
     *  summary_message) and shared with AgentRunner: a
     *  system entry whose text is this prefix plus the
     *  summary text. A thread's saved summary override rides
     *  in exactly this shape. */
    static final String SUMMARY_PREFIX =
        "[Summary of earlier conversation]\n";

    /**
     * The output rules seam (Phase 17): one completed
     * assistant text goes through the core filter, which
     * reads the live output rule settings itself. Called
     * only at completion, on the whole text, never on a
     * streamed piece. Fails open: a null or empty text, a
     * missing core, or a failed call returns the text
     * unchanged, so filtering can never lose a reply.
     * AgentDriver's run settle uses this same seam for the
     * run's final text and report.
     */
    static String filterAssistantText(String text) {
        if (text == null || text.isEmpty()) return text;
        try {
            String out = Core.nativeFilterAssistantText(text);
            return out == null ? text : out;
        } catch (Throwable t) {
            Core.nativeDiag("chat: output rules filter skipped: "
                + t.getClass().getSimpleName());
            return text;
        }
    }

    public interface RunnerUi {
        void onUserMessage(String text);
        /** A user message with attachments: the media JSON is
         *  the thread shape, for rendering the chips on the
         *  bubble. The default renders the plain bubble. */
        default void onUserMessage(String text, String mediaJson) {
            onUserMessage(text);
        }
        void onReplyStart();
        /** The full reply text so far, not just the new piece. */
        void onReplyPiece(String fullTextSoFar);
        void onReplyDone(String finalText, boolean ok, long durationMs);
        void onPhase(int phase);
        /** The stored thread was truncated by an edit
         *  resend (KG4): reload its rendering before the
         *  resent turn's views land. The default does
         *  nothing; the chat screen reloads. */
        default void onThreadReloaded() {}
        /** The live speed pill's label (0.36.144), from the
         *  door's real reported counts over the turn's
         *  elapsed time. Fires only when a rate was
         *  computable from real counts. The default does
         *  nothing. */
        default void onSpeedPill(String label) {}
    }

    private final Context ctx;
    private final ChatEngine engine;
    private final RunnerUi ui;
    private ChatStore.ThreadData thread;
    private ModelEntry selected;
    private volatile boolean busy = false;
    /**
     * Crew turn state (Phase 22 Step 3), set by the crew
     * exchange driver for one turn at a time: the Pro id
     * the next stored reply is stamped with as its
     * speaker, and the crew's id-to-name map the history
     * builder uses to prefix other Pros' words with their
     * names. Both stay empty and null in a solo chat, so
     * solo storage and history are byte for byte what
     * they were.
     */
    private String turnSpeaker = "";
    private java.util.Map<String, String> crewNames;
    /** The crew table rules block for the next crew
     *  turn (0.36.138), set by the crew exchange driver
     *  beside the names map: the mention policy's own
     *  words for the table and the @mention road, built
     *  by the core per speaking Pro. Appended to the
     *  lead of a crew turn's history; empty in a solo
     *  chat, which never reads it. */
    private String crewRulesBlock = "";

    /** The plain compaction note of the turn now settling
     *  (U9): set when a fallback trim landed ahead of the
     *  turn, read by the turn listener when the engine
     *  carries no notice of its own, and cleared as it is
     *  read, so it can never ride a later turn. */
    private String pendingPlainNote = "";

    /** The plain compaction failure of the turn now
     *  settling (U9): set when a compaction failed plainly
     *  before any provider ran, read by the turn listener
     *  when the engine carries no failure of its own, and
     *  cleared as it is read. */
    private String pendingPlainFailure = "";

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

    /**
     * Resolves this chat's effective NG10 stored thinking
     * level onto the engine, which carries it onto its
     * remote providers: the Pal-seeded level where the
     * thread carries one, else the thread's own pick, else
     * the global pick (ThinkingSupport is the one seam both
     * runners use). Called before every turn, so a picker
     * pick lands on the very next send with no reload. The
     * stored word is never rewritten by resolution; each
     * request clamps it against the serving model's own
     * vocabulary in the core.
     */
    public void refreshThinking() {
        if (engine == null) return;
        engine.thinkingLevel = ThinkingSupport.effectiveLevel(
            ctx, thread);
        engine.thinkingCustomLevels =
            ThinkingSupport.effectiveCustomLevelsJson(ctx, thread);
    }

    /** The Pal profile JSON stamped on this thread at
     *  creation, or "" when the thread is a plain one or
     *  there is no thread. */
    private String palSnapshot() {
        if (thread == null || thread.palSnapshot == null) {
            return "";
        }
        return thread.palSnapshot;
    }

    /** One string field read from the Pal snapshot JSON, or
     *  "" when the thread carries no snapshot, the field is
     *  absent, or the snapshot does not parse. Guarded: any
     *  failure reads as absent, never as an error. */
    private String snapshotField(String key) {
        String snapshot = palSnapshot();
        if (snapshot.isEmpty()) return "";
        try {
            return new JSONObject(snapshot).optString(key, "");
        } catch (Throwable t) {
            Core.nativeDiag("chat: pal snapshot field read "
                + "skipped: " + t.getClass().getSimpleName());
            return "";
        }
    }

    /** The agent tools JSON for this thread's Pal snapshot,
     *  or "" when the thread carries no snapshot or the
     *  snapshot's Pal offers no agent tools. Guarded: the
     *  Pals wrapper never throws, and any failure here reads
     *  as no tools, so the turn falls back to a plain
     *  generate. */
    private String agentToolsJson() {
        String snapshot = palSnapshot();
        if (snapshot.isEmpty()) return "";
        try {
            String json = Pals.agentToolsJson(snapshot);
            return json == null ? "" : json;
        } catch (Throwable t) {
            Core.nativeDiag("chat: pal agent tools read "
                + "skipped: " + t.getClass().getSimpleName());
            return "";
        }
    }

    /**
     * Creates the thread when this chat has none yet, without
     * sending anything: the same creation the first send does
     * (a fresh thread inherits the active Pal first). The
     * attach flow calls this before a media send so the picked
     * files can move into the thread's own media folder, named
     * by the thread id, before the message is stored.
     */
    public ChatStore.ThreadData ensureThread() {
        if (thread == null) {
            thread = ChatStore.create(
                selected != null ? selected.fileName : "");
            try {
                Pals.applyActive(ctx, thread);
            } catch (Throwable t) {
                Core.nativeDiag("pals: apply on new thread skipped: "
                    + t.getClass().getSimpleName());
            }
        }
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
     * The thread's context controls (Context sheet, Context
     * tab) also shape the history here: the pinned
     * instructions ride the lead after the snapshot block,
     * the saved summary rides as a system entry in the
     * core's compaction shape, and a context cutoff drops
     * the stored messages older than it. The stored thread
     * itself is never changed by any of this.
     */
    private List<String[]> buildHistory() {
        List<String[]> history = new ArrayList<String[]>();
        if (thread == null) return history;
        // A thread created from a Pal carries that Pal's
        // profile snapshot, and its lead system entry is the
        // agent prompt block built from the snapshot, so the
        // turn runs with the Pal's full profile rather than
        // the bare prompt. When the snapshot is absent or the
        // block comes back empty, the lead falls back to the
        // thread's system prompt exactly as before.
        String snapshot = palSnapshot();
        String lead = null;
        if (!snapshot.isEmpty()) {
            try {
                String block = Pals.agentPromptBlock(snapshot);
                if (block != null && !block.isEmpty()) {
                    lead = block;
                }
            } catch (Throwable t) {
                Core.nativeDiag("chat: pal agent prompt block "
                    + "skipped: " + t.getClass().getSimpleName());
            }
        }
        if (lead == null && thread.systemPrompt != null
                && !thread.systemPrompt.isEmpty()) {
            lead = thread.systemPrompt;
        }
        // The thread's pinned instructions ride the lead,
        // after the snapshot block: the same heading and
        // text the agent path sends as its pins part. A
        // thread with no other lead gets one from the pins
        // alone, so the pins still reach the model.
        if (thread.pins != null && !thread.pins.trim().isEmpty()) {
            String pinsPart =
                "Pinned user instructions:\n" + thread.pins;
            lead = lead == null ? pinsPart : lead + "\n\n" + pinsPart;
        }
        // The master Pro list (Phase 22 addendum two): a
        // thread running under a Pro carries the roster of
        // every Pro on the phone in its lead, identity
        // basics only, so the Pro knows who exists and can
        // ask for a pull-in by name. The block is built by
        // the core from the Pro store (never from the
        // snapshot, so it is always the current roster),
        // and it rides solo chats exactly as it will ride
        // crew turns when the crews core lands. A thread
        // with no Pro snapshot carries no roster: there is
        // no Pro here to see the list. The core answers ""
        // when the roster switch is off.
        if (!snapshot.isEmpty()) {
            try {
                String roster = Crews.rosterBlock(snapshotField("id"));
                if (roster != null && !roster.isEmpty()) {
                    lead = lead == null ? roster : lead + roster;
                }
            } catch (Throwable t) {
                Core.nativeDiag("chat: roster block "
                    + "skipped: " + t.getClass().getSimpleName());
            }
        }
        // The crew table rules (0.36.138): on a crew turn
        // the speaking Pro's lead closes with the mention
        // policy's block, the table's names and the
        // @mention road in the core's words, so the model
        // knows a reply hands the conversation on only by
        // @naming the next Pro. Solo turns never carry it:
        // the names map is null there.
        if (crewNames != null && !crewRulesBlock.isEmpty()) {
            lead = lead == null ? crewRulesBlock.trim()
                : lead + crewRulesBlock;
        }
        if (lead != null) {
            history.add(new String[]{"system", lead});
        }
        // The thread's saved summary rides where the core's
        // compaction puts a folded summary: after the system
        // entries, ahead of the conversation, in the core's
        // own summary shape.
        if (thread.summaryOverride != null
                && !thread.summaryOverride.trim().isEmpty()) {
            history.add(new String[]{"system",
                SUMMARY_PREFIX + thread.summaryOverride});
        }
        for (ChatStore.Msg m : thread.messages) {
            if (thread.contextAfterMs > 0
                    && m.tsMs < thread.contextAfterMs) {
                continue;
            }
            // A mode switch divider (written by 0.36.131,
            // which 0.36.136 removed) is a stored thread
            // record, never a turn for the model: it is
            // skipped here so no provider ever receives
            // it as a message.
            if (ChatStore.isModeSwitchDivider(m.role)) {
                continue;
            }
            String t = m.text == null ? "" : m.text;
            if (ROLE_ASSISTANT.equals(m.role)
                    && t.endsWith(FAILED_SUFFIX)) {
                t = t.substring(0, t.length() - FAILED_SUFFIX.length());
            }
            if (crewNames != null && m.speaker != null
                    && !m.speaker.isEmpty()
                    && !"david".equals(m.speaker)) {
                // A crew turn: another Pro's words carry
                // its name into the history, so the
                // speaking Pro can tell the table apart.
                // David's words stay plain user text.
                String name = crewNames.get(m.speaker);
                if (name != null && !name.isEmpty()) {
                    t = name + ": " + t;
                }
            }
            history.add(new String[]{m.role, t});
        }
        applyMemoryRecall(history);
        applySkills(history);
        applyDictation(history);
        return history;
    }

    /**
     * The truthful capability line for a plain chat
     * turn (0.36.63): a plain turn installs no tool
     * families at all, so the core is asked for the
     * line for an empty family set and it is appended
     * to the lead system entry (or becomes it). The
     * model answering "what can you do" or "open an
     * app" in a plain turn then works from the run's
     * real tool set, which is none, instead of from
     * generic prompt material. Pal agent turns do not
     * come through here: the agent loop binds its own
     * line from the families it actually installs.
     * Any failure leaves the history exactly as it was.
     */
    private void appendPlainCapability(List<String[]> history) {
        try {
            String line = Core.nativeCapabilityLine(
                "{\"families\": []}");
            if (line == null || line.isEmpty()) return;
            if (!history.isEmpty()
                    && "system".equals(history.get(0)[0])) {
                String lead = history.get(0)[1];
                history.set(0, new String[]{"system",
                    (lead == null ? "" : lead) + "\n\n" + line});
            } else {
                history.add(0, new String[]{"system", line});
            }
        } catch (Throwable t) {
            Core.nativeDiag("chat: plain capability line "
                + "skipped: " + t.getClass().getSimpleName());
        }
    }

    /**
     * The plain chat memory recall (Phase 9): buildHistory
     * is the one assembly point both provider paths pass
     * through (the local provider reduces the history, the
     * remote provider sends it in full), so the recall
     * block from the core is inserted here, once, for both.
     * The block rides as its own system message right after
     * the lead system prompt when the thread has no lead,
     * it is appended to the lead instead: the local
     * provider lifts only the last system entry it sees,
     * so a second system entry would silently replace the
     * Pal's prompt there. Any failure leaves the history
     * exactly as it was; recall never blocks a chat.
     */
    private void applyMemoryRecall(List<String[]> history) {
        if (thread == null || thread.id == null) return;
        // A Pal snapshot whose memory mode is "off" turns
        // recall off for this thread's turns. "private" and
        // "shared" leave recall exactly as it runs today.
        if ("off".equals(snapshotField("memoryMode"))) return;
        String lastUser = "";
        for (String[] pair : history) {
            if (ROLE_USER.equals(pair[0])) lastUser = pair[1];
        }
        try {
            String json = Core.nativeMemoryRecallBlock(
                thread.id, lastUser, brainClassFor(selected));
            if (json == null || json.isEmpty()) return;
            String block = new JSONObject(json)
                .optString("block", "");
            if (block == null || block.isEmpty()) return;
            if (!history.isEmpty()
                    && "system".equals(history.get(0)[0])) {
                String lead = history.get(0)[1];
                history.set(0, new String[]{"system",
                    (lead == null ? "" : lead) + "\n\n" + block});
            } else {
                history.add(0, new String[]{"system", block});
            }
        } catch (Throwable t) {
            Core.nativeDiag("chat: memory recall skipped: "
                + t.getClass().getSimpleName());
        }
    }

    /**
     * The playbooks load (Phase 10), the memory recall
     * pattern: the core picks the playbooks that fit the
     * app in front and the last user message, and returns
     * a short index of what is available plus the full
     * text of the ones that load. Both ride the lead system
     * entry, index first, then the loaded text: the local
     * provider lifts only the last system entry it sees, so
     * everything rides the lead, exactly the recall
     * reasoning, and a thread with no lead gets one created
     * at position 0. Any failure leaves the history exactly
     * as it was; playbooks never block a chat.
     */
    private void applySkills(List<String[]> history) {
        if (history == null) return;
        String lastUser = "";
        for (String[] pair : history) {
            if (ROLE_USER.equals(pair[0])) lastUser = pair[1];
        }
        String foreground = "";
        try {
            PerceptionService svc = PerceptionService.instance();
            if (svc != null) {
                String fp = svc.foregroundPackage();
                if (fp != null) foreground = fp;
            }
        } catch (Throwable ignored) {}
        try {
            String json = Core.nativeSkillsPrepareJson(
                foreground, lastUser, brainClassFor(selected));
            if (json == null || json.isEmpty()) return;
            JSONObject prepared = new JSONObject(json);
            String index = prepared.optString("index", "");
            String block = prepared.optString("block", "");
            StringBuilder add = new StringBuilder();
            if (index != null && !index.isEmpty()) {
                add.append(index);
            }
            if (block != null && !block.isEmpty()) {
                if (add.length() > 0) add.append("\n\n");
                add.append(block);
            }
            if (add.length() == 0) return;
            if (!history.isEmpty()
                    && "system".equals(history.get(0)[0])) {
                String lead = history.get(0)[1];
                history.set(0, new String[]{"system",
                    (lead == null ? "" : lead) + "\n\n"
                        + add.toString()});
            } else {
                history.add(0, new String[]{"system",
                    add.toString()});
            }
        } catch (Throwable t) {
            Core.nativeDiag("chat: skills prepare skipped: "
                + t.getClass().getSimpleName());
        }
    }

    /**
     * The dictation robustness block, the memory recall
     * pattern: the core hands back the block text from the
     * live settings when the dictation robustness switch
     * is on, and an empty string when it is off, so an off
     * switch appends nothing. It is applied after the
     * skills load, so the lead system entry reads, in
     * order: the thread's prompt, the memory recall block,
     * the skills index and loaded text, then this block.
     * It rides the lead entry for the same reason recall
     * does: the local provider lifts only the last system
     * entry it sees into the session's system slot, so
     * everything rides the lead, and a thread with no lead
     * gets one created at position 0 carrying the block.
     * Any failure leaves the history exactly as it was;
     * the block never blocks a chat.
     */
    private void applyDictation(List<String[]> history) {
        if (history == null) return;
        try {
            String block = Core.nativeDictationBlock();
            if (block == null || block.isEmpty()) return;
            if (!history.isEmpty()
                    && "system".equals(history.get(0)[0])) {
                String lead = history.get(0)[1];
                history.set(0, new String[]{"system",
                    (lead == null ? "" : lead) + "\n\n" + block});
            } else {
                history.add(0, new String[]{"system", block});
            }
        } catch (Throwable t) {
            Core.nativeDiag("chat: dictation block skipped: "
                + t.getClass().getSimpleName());
        }
    }

    /** The brain class for one entry, the AgentRunner
     *  rule: "local" for a local entry, "free" for a remote
     *  entry on a free door (Kilo or Pollinations preset),
     *  else "cloud". */
    private String brainClassFor(ModelEntry e) {
        if (e == null || !e.isRemote()) return "local";
        try {
            ProviderStore.Record rec =
                ProviderStore.get(ctx, e.providerId);
            String preset = rec == null ? ""
                : (rec.presetId == null ? "" : rec.presetId);
            String name = rec == null ? ""
                : (rec.name == null ? "" : rec.name);
            String probe = (preset + " " + name + " "
                + (e.providerName == null ? "" : e.providerName))
                .toLowerCase(Locale.US);
            if (probe.contains("kilo")
                    || probe.contains("pollination")) {
                return "free";
            }
        } catch (Throwable t) {
            Core.nativeDiag("chat: brain class read failed, "
                + "using cloud: " + t.getClass().getSimpleName());
        }
        return "cloud";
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
        final long turnStartMs = System.currentTimeMillis();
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
            public void onUsageLive(String usageJson) {
                // The live speed pill (0.36.144): the door's
                // real completion count over the turn's
                // elapsed time. No rate exists when the door
                // reported no count, and then nothing fires.
                try {
                    org.json.JSONObject u =
                        new org.json.JSONObject(usageJson);
                    long completion = u.optLong("completionTokens", -1);
                    long rate = net.itak.phoneagent.runui.SpeedPill
                        .tokensPerSecond(completion,
                            System.currentTimeMillis() - turnStartMs);
                    if (rate >= 0) {
                        ui.onSpeedPill(
                            net.itak.phoneagent.runui.SpeedPill
                                .label(rate));
                    }
                } catch (Exception ignored) {}
            }

            @Override
            public void onDone(boolean okIn, long durationMs,
                               String finalText) {
                boolean ok = okIn;
                // An empty reply is a failure with a cause, never
                // a blank assistant message (0.36.62).
                if (ok && (finalText == null
                        || finalText.trim().isEmpty())) {
                    ok = false;
                    if (engine != null) {
                        engine.setTurnFailureMessage(
                            FailureText.emptyReply(
                                engine.servingLabel()));
                    }
                }
                String failure = ok || engine == null
                    ? "" : engine.lastFailureMessage();
                if (!ok && (failure == null || failure.isEmpty())
                        && !pendingPlainFailure.isEmpty()) {
                    failure = pendingPlainFailure;
                }
                pendingPlainFailure = "";
                final String plainNote = pendingPlainNote;
                pendingPlainNote = "";
                if (!ok && (failure == null || failure.isEmpty())
                        && engine != null) {
                    // A seam that refused through the turn notice
                    // (the media refusals) already worded its
                    // cause there; it is the failure cause.
                    String notice = engine.lastTurnNotice();
                    if (notice != null && !notice.isEmpty()) {
                        failure = notice;
                    }
                }
                if (!ok && (failure == null || failure.isEmpty())) {
                    // No seam recorded a cause: word the no-reason
                    // sentence for the serving model instead of
                    // ever storing a bare marker.
                    failure = FailureText.noReasonReported(
                        engine == null ? "The provider"
                            : engine.servingLabel());
                }
                if (!ok) {
                    // The same cause goes out on the diag channel
                    // at the same moment the thread text is set.
                    Core.nativeDiag("chat: "
                        + FailureText.diagLine(failure));
                }
                String stored;
                if (ok) {
                    // The output rules filter runs here, on the
                    // completed reply and before the store write
                    // below, so the stored text is the filtered
                    // text and every later surface (render, copy,
                    // speech) reads the same words. The engine
                    // notice is harness wording, not reply prose,
                    // and is not filtered.
                    String filtered = filterAssistantText(finalText);
                    String notice = engine == null
                        ? "" : engine.lastTurnNotice();
                    if ((notice == null || notice.isEmpty())
                            && !plainNote.isEmpty()) {
                        notice = plainNote;
                    }
                    if (notice != null && !notice.isEmpty()) {
                        stored = notice + NOTICE_SEPARATOR + filtered;
                    } else {
                        stored = filtered;
                    }
                } else if (finalText != null && !finalText.isEmpty()) {
                    // The partial reply stands and the failure is
                    // stated after it, in plain words. The partial
                    // text is completed prose for this turn, so it
                    // is filtered the same way; the failure wording
                    // is harness text and is not.
                    stored = filterAssistantText(finalText)
                        + FailureText.stoppedPartway(
                            STOPPED_PARTWAY_INFIX, failure,
                            STOPPED_PARTWAY_SUFFIX);
                } else {
                    // The failure wording itself is the message, so
                    // the user sees what went wrong instead of a
                    // bare marker.
                    stored = FailureText.storedFailure(
                        FAILURE_PREFIX, failure);
                }
                if (thread != null) {
                    // The stamp binds here, on the stored
                    // record, from the engine's capture of the
                    // provider that produced this reply. A turn
                    // that produced no reply text (a bare
                    // failure note) is harness wording, not a
                    // model's reply, and is stored unstamped.
                    boolean produced = ok || (finalText != null
                        && !finalText.isEmpty());
                    String stamp = produced && engine != null
                        ? engine.lastTurnModelLine() : "";
                    if (produced && engine != null) {
                        // The turn facts (0.36.144): the
                        // usage the serving door reported, its
                        // window, and the measured duration,
                        // recorded on the reply itself so the
                        // details sheet shows real numbers on
                        // restore too, not only at settle.
                        ModelEntry served = engine.current();
                        thread.messages.add(new ChatStore.Msg(
                            ROLE_ASSISTANT, stored,
                            System.currentTimeMillis(), "",
                            turnSpeaker == null ? "" : turnSpeaker,
                            "", "", "", stamp,
                            engine.lastTurnInTokens(),
                            engine.lastTurnOutTokens(),
                            engine.lastTurnTotalTokens(),
                            engine.lastTurnCachedTokens(),
                            engine.lastTurnCacheWriteTokens(),
                            engine.lastTurnReasoningTokens(),
                            served == null ? 0
                                : served.contextTokens,
                            durationMs,
                            served != null && served.isRemote()));
                    } else {
                        thread.messages.add(new ChatStore.Msg(
                            ROLE_ASSISTANT, stored,
                            System.currentTimeMillis(), "",
                            turnSpeaker == null ? "" : turnSpeaker,
                            stamp));
                    }
                    ChatStore.save(ctx, thread);
                }
                busy = false;
                GenerationState.set(GenerationState.State.IDLE);
                ui.onPhase(PHASE_IDLE);
                ui.onReplyDone(stored, ok, durationMs);
            }
        };
    }

    /**
     * Runs one plain turn (U9): the history first passes
     * the plain compaction check, and the turn runs on the
     * history the compactor hands back. A plain compaction
     * failure fails the turn through the shared turn
     * listener with the core's plain reason, so the stored
     * failure reads exactly like a provider failure and
     * the thread's stored messages stay exactly as they
     * were. The caller has already set the busy state, the
     * generation state, and the screen's thinking phase;
     * compaction summary calls stream nothing to the
     * screen, so the turn simply stays in its thinking
     * phase until the answer starts.
     */
    private void runPlainTurn(final String text,
                              final List<String[]> history,
                              final ChatEngine.ExecListener listener) {
        PlainChatCompactor.prepare(ctx, engine, history,
            new PlainChatCompactor.Done() {
                @Override
                public void onReady(List<String[]> ready,
                                    String note) {
                    pendingPlainNote = note == null ? "" : note;
                    engine.execute(text, ready, listener);
                }

                @Override
                public void onFailed(String reason) {
                    pendingPlainFailure =
                        reason == null ? "" : reason;
                    listener.onDone(false, 0, "");
                }
            });
    }

    /**
     * Sends one user message. Returns false, with a diagnostic,
     * when the engine is busy or not ready; nothing is appended or
     * saved in that case.
     */
    public boolean send(final String text) {
        return sendInternal(text, text, "", null);
    }

    /**
     * Sends one user message with attachments: mediaItems are
     * the picked files (already copied into the thread's media
     * folder by the caller), stored on the user message in the
     * thread media shape, and the turn runs through the engine's
     * media path with the engine shape built from the same items.
     */
    public boolean sendMedia(final String text,
                             final List<MediaItems.Item> mediaItems) {
        return sendMedia(text, mediaItems, "");
    }

    /**
     * Sends one user message with attachments and file content:
     * fileSuffix is the attached-file blocks built by FileAttach
     * from the file items' extracted text. The stored user
     * message carries the user's words plus the suffix, so the
     * content rides in history to any serving model and a later
     * turn still reads it; the title and the live bubble keep
     * the user's own words, and the bubble folds the blocks
     * away (ChatLog). The engine shape carries only image and
     * audio items, so a send of files alone runs the plain text
     * path, never the media path.
     */
    public boolean sendMedia(final String text,
                             final List<MediaItems.Item> mediaItems,
                             final String fileSuffix) {
        String threadJson = MediaItems.toThreadJson(mediaItems);
        String engineJson = MediaItems.toEngineJson(mediaItems);
        if ("[]".equals(engineJson)) engineJson = null;
        String stored = fileSuffix == null || fileSuffix.isEmpty()
            ? text
            : text.isEmpty() ? fileSuffix : text + "\n\n" + fileSuffix;
        return sendInternal(text, stored, threadJson, engineJson);
    }

    private boolean sendInternal(final String text,
                                 final String storedText,
                                 final String threadMediaJson,
                                 final String engineMediaJson) {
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
            ROLE_USER, storedText, System.currentTimeMillis(),
            threadMediaJson == null ? "" : threadMediaJson));
        ChatStore.save(ctx, thread);

        final List<String[]> history = buildHistory();

        busy = true;
        GenerationState.set(GenerationState.State.WORKING);
        if (threadMediaJson != null && !threadMediaJson.isEmpty()
                && !"[]".equals(threadMediaJson)) {
            ui.onUserMessage(text, threadMediaJson);
        } else {
            ui.onUserMessage(text);
        }
        ui.onReplyStart();
        ui.onPhase(PHASE_THINKING);

        // The turn's effective pick is the thread override when
        // one is set (ModelScope is the one resolution path, and
        // the screen keeps the engine loaded with that pick);
        // an override pick is explicit for this chat, so the
        // engine pins the turn against routing.
        engine.setPerChatPinned(ModelScope.hasOverride(thread));
        refreshThinking();
        if (engineMediaJson != null) {
            appendPlainCapability(history);
            engine.executeMedia(storedText, history, engineMediaJson,
                newTurnListener());
        } else {
            String toolsJson = agentToolsJson();
            if (!toolsJson.isEmpty()) {
                // A Pal thread whose Pal offers agent tools
                // runs the turn through the agent loop, which
                // settles through the same turn listener, so
                // storage, output filtering, and notices match
                // a plain turn.
                new ChatAgentLoop(engine, palSnapshot(),
                    toolsJson, history, newTurnListener()).start();
            } else {
                appendPlainCapability(history);
                runPlainTurn(storedText, history, newTurnListener());
            }
        }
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
        String lastUserMedia = "";
        for (int i = thread.messages.size() - 1; i >= 0; i--) {
            ChatStore.Msg m = thread.messages.get(i);
            if (ROLE_USER.equals(m.role)) {
                lastUserText = m.text == null ? "" : m.text;
                lastUserMedia = m.mediaJson == null ? "" : m.mediaJson;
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

        runResendTurn(lastUserText, lastUserMedia,
            ModelScope.hasOverride(thread));
        return true;
    }

    /**
     * Regenerates the latest reply (KG3, 0.36.65): the
     * current answer is archived into the answer-versions
     * store first, with the stamp captured for it when it
     * was produced (currentStamp, handed in by the screen,
     * which rendered that stamp under the reply), then it
     * leaves the thread and the last user message runs
     * again as a fresh turn. The new reply becomes the
     * turn's current version when it settles. When the
     * archive fails the answer stays in the thread and
     * false comes back: a regenerate never loses the
     * answer it would replace.
     *
     * pinTurn is the retry-with-another-model shape: the
     * turn is pinned against routing, so the answer
     * really comes from the model the user picked for
     * this one turn, with no silent fallback to another
     * door.
     *
     * A trailing failure note is not an answer and is
     * never archived: the plain resend path handles it
     * (it drops the note and re-runs), exactly as before.
     * Returns false when a turn is already running, when
     * there is no thread or no engine, or when the thread
     * holds no answer after its last user message.
     */
    public boolean regenerateLatest(String currentStamp, boolean pinTurn) {
        if (busy) {
            Core.nativeDiag("regenerate refused: a reply is already running");
            return false;
        }
        if (thread == null) {
            Core.nativeDiag("regenerate refused: no thread");
            return false;
        }
        if (engine == null) {
            Core.nativeDiag("regenerate refused: no engine");
            return false;
        }
        int lastUserIdx = -1;
        for (int i = thread.messages.size() - 1; i >= 0; i--) {
            if (ROLE_USER.equals(thread.messages.get(i).role)) {
                lastUserIdx = i;
                break;
            }
        }
        if (lastUserIdx < 0) {
            Core.nativeDiag("regenerate refused: no user message in thread");
            return false;
        }
        ChatStore.Msg last = thread.messages.get(
            thread.messages.size() - 1);
        String lastText = last.text == null ? "" : last.text;
        if (ROLE_ASSISTANT.equals(last.role)
                && (lastText.startsWith(FAILURE_PREFIX)
                    || lastText.endsWith(FAILED_SUFFIX))) {
            // A failure note is not an answer version; the
            // resend path drops it and re-runs, unarchived.
            return resendLastUser();
        }
        ChatStore.Msg answer = null;
        for (int i = thread.messages.size() - 1; i > lastUserIdx; i--) {
            ChatStore.Msg m = thread.messages.get(i);
            if (ROLE_ASSISTANT.equals(m.role)
                    && m.text != null && !m.text.trim().isEmpty()) {
                answer = m;
                break;
            }
        }
        if (answer == null) {
            Core.nativeDiag(
                "regenerate refused: no answer after the last user message");
            return false;
        }
        ChatStore.Msg userMsg = thread.messages.get(lastUserIdx);
        long groupKey = userMsg.tsMs;
        if (!AnswerVersions.archive(ctx, thread.id, groupKey,
                answer.text, currentStamp, answer.tsMs)) {
            Core.nativeDiag(
                "regenerate refused: the current answer could not be archived");
            return false;
        }
        // The archived answer leaves the thread; the fresh
        // turn's reply takes its place, the way the
        // original replaces the answer in place while the
        // versions stay switchable beside it.
        while (thread.messages.size() > lastUserIdx + 1) {
            thread.messages.remove(thread.messages.size() - 1);
        }
        ChatStore.save(ctx, thread);
        Core.nativePulse("answer_version_regenerated");
        String media = userMsg.mediaJson == null ? "" : userMsg.mediaJson;
        runResendTurn(userMsg.text == null ? "" : userMsg.text, media,
            pinTurn || ModelScope.hasOverride(thread));
        return true;
    }

    /**
     * The shared tail of resend and regenerate: build the
     * history from the thread as it now stands, settle the
     * screen into a fresh reply, and run the last user
     * message through the engine (media path when the
     * stored message carries engine media, the Pal agent
     * loop when the thread's Pal offers tools, plain
     * execute otherwise). pinTurn pins the turn against
     * routing for its whole run.
     */
    private void runResendTurn(final String lastUserText,
                               final String lastUserMedia,
                               boolean pinTurn) {
        final List<String[]> history = buildHistory();

        busy = true;
        GenerationState.set(GenerationState.State.WORKING);
        ui.onReplyStart();
        ui.onPhase(PHASE_THINKING);

        engine.setPerChatPinned(pinTurn);
        refreshThinking();
        String resendEngineJson = lastUserMedia.isEmpty()
            ? "[]" : MediaItems.toEngineJson(
                MediaItems.parse(lastUserMedia));
        if (!"[]".equals(resendEngineJson)) {
            // A resend of a media turn re-uses its stored media:
            // the attachment files persist in the thread's
            // chat-media folder and the stored paths still name
            // them, so the retry carries the media again through
            // the media path instead of dropping to plain text.
            // The engine shape holds only image and audio items:
            // a message whose attachments are all files has an
            // empty engine shape and resends as plain text, its
            // file content riding in the stored text itself.
            engine.executeMedia(lastUserText, history,
                resendEngineJson, newTurnListener());
        } else {
            String toolsJson = agentToolsJson();
            if (!toolsJson.isEmpty()) {
                // The agent loop path, the send path's shape:
                // a non-media resend on a Pal thread whose Pal
                // offers agent tools runs through the loop and
                // settles through the same turn listener.
                new ChatAgentLoop(engine, palSnapshot(),
                    toolsJson, history, newTurnListener()).start();
            } else {
                appendPlainCapability(history);
                runPlainTurn(lastUserText, history, newTurnListener());
            }
        }
    }

    // ---- Crew turns (Phase 22 Step 3) --------------------------------

    /**
     * Set the crew context for the turns that follow: the
     * id-to-name map used to prefix other Pros' words in
     * the history. A null map clears it (solo behavior).
     */
    public void setCrewNames(java.util.Map<String, String> names) {
        crewNames = names;
    }

    /**
     * Set the crew table rules block for the turns that
     * follow (0.36.138): the core's mention-policy words
     * naming the table and the @mention road, built per
     * speaking Pro (the Orchestrator reads its own
     * exemption). The driver sets it beside the names
     * map before each crew turn. An empty or null block
     * clears it (solo behavior).
     */
    public void setCrewRulesBlock(String block) {
        crewRulesBlock = block == null ? "" : block;
    }

    /**
     * Run one crew turn for the Pro named by `speakerId`:
     * the same turn machinery as a send, but no user
     * message is appended (the message this Pro answers
     * is already in the thread, from David or from another
     * Pro), and the stored reply is stamped with the
     * speaker's Pro id. The caller (the crew exchange
     * driver) first stamps the speaking Pro onto the
     * thread the way `Pals.applyPal` does, so the turn
     * resolves that Pro's brain scope, prompt block, tool
     * set, and thinking level through the same seams a
     * solo chat uses. `promptText` is the text of the
     * message being answered. Returns false, with a
     * diagnostic, when a turn is already running or the
     * engine is not ready.
     */
    public boolean runCrewTurn(final String speakerId,
                               final String promptText) {
        if (busy) {
            Core.nativeDiag("crew turn refused: a reply is already running");
            return false;
        }
        if (engine == null || !engine.isReady()) {
            Core.nativeDiag("crew turn refused: model not ready");
            return false;
        }
        if (thread == null) {
            Core.nativeDiag("crew turn refused: no thread");
            return false;
        }
        turnSpeaker = speakerId == null ? "" : speakerId;
        final List<String[]> history = buildHistory();
        busy = true;
        GenerationState.set(GenerationState.State.WORKING);
        ui.onReplyStart();
        ui.onPhase(PHASE_THINKING);
        engine.setPerChatPinned(ModelScope.hasOverride(thread));
        refreshThinking();
        String toolsJson = agentToolsJson();
        if (!toolsJson.isEmpty()) {
            new ChatAgentLoop(engine, palSnapshot(),
                toolsJson, history, newTurnListener()).start();
        } else {
            engine.execute(promptText == null ? "" : promptText,
                history, newTurnListener());
        }
        return true;
    }

    /**
     * Edit the sent user message at index and resend it
     * (KG4), the original's truncate-and-resend shape: the
     * core rule validates the edit and hands back the
     * thread truncated at that message (everything from
     * it onward dropped, the saved summary and context
     * cutoff cleared); the truncated record is saved, the
     * screen is told to reload the thread, and the edited
     * text is resent as a fresh turn through the shared
     * send path, carrying the original message's media
     * and folded file blocks. Returns the preparation, so
     * the caller can word a refusal from it; on a refusal
     * nothing is truncated, saved, or sent.
     */
    public ChatStore.EditPrep editAndResend(int index,
                                            String newText) {
        ChatStore.EditPrep prep = new ChatStore.EditPrep();
        if (busy) {
            Core.nativeDiag("edit resend refused: a reply is already running");
            prep.refusal = "busy";
            return prep;
        }
        if (thread == null) {
            Core.nativeDiag("edit resend refused: no thread");
            prep.refusal = "no_thread";
            return prep;
        }
        if (index < 0 || index >= thread.messages.size()) {
            prep.refusal = "no_such_message";
            return prep;
        }
        ChatStore.Msg target = thread.messages.get(index);
        String originalText = target.text == null ? "" : target.text;
        String blocks = FileAttach.foldedBlocks(originalText);
        prep = ChatStore.prepareEdit(thread, index, newText);
        if (!prep.ok) {
            Core.nativeDiag("edit resend refused: " + prep.refusal);
            return prep;
        }
        thread = prep.truncated;
        thread.updatedMs = System.currentTimeMillis();
        ChatStore.save(ctx, thread);
        ui.onThreadReloaded();
        String visible = newText == null ? "" : newText;
        java.util.List<MediaItems.Item> items =
            MediaItems.parse(prep.mediaJson);
        boolean sent;
        if (!items.isEmpty()) {
            sent = sendMedia(visible, items, blocks);
        } else if (!blocks.isEmpty()) {
            String stored = visible.isEmpty()
                ? blocks : visible + "\n\n" + blocks;
            sent = sendInternal(visible, stored, "", null);
        } else {
            sent = send(visible);
        }
        if (!sent) {
            Core.nativeDiag("edit resend: truncation saved, "
                + "resend did not start");
        }
        return prep;
    }
}

