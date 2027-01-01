package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONObject;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.HashMap;
import java.util.Map;

/**
 * The crew exchange driver (Phase 22 Step 3, mention
 * rules 0.36.138): one small driver beside ChatRunner
 * that sequences turns across the Pros of one crew in
 * one crew thread. It holds no brain of its own. For
 * each turn it stamps the speaking Pro onto the thread
 * the way a solo chat stamps its Pal, loads that Pro's
 * brain when it names one of its own, sets the crew
 * table rules block for that Pro, and runs one
 * ChatRunner crew turn; the reply is stored under that
 * Pro's id as its speaker.
 *
 * Who speaks is settled by the core's mention policy
 * (pa-crews mentions), David's rule: a Pro in a crew
 * speaks only when a message @mentions it by name.
 * David's message @mentioning one or more Pros gives
 * exactly those Pros a turn, in mention order (the
 * composer's explicit pick still addresses its Pro
 * first). A Pro's reply @mentioning other Pros hands
 * them turns the same way, and the chain ends when a
 * reply mentions nobody new; chain turns on one David
 * message are capped by the named setting
 * crew_mention_chain_max_turns, a count and never a
 * clock. An @mention of a Pro outside the crew raises
 * a pull-in through the crew roster road
 * (crew_pull_in_mode settles it: ask waits for David's
 * tap, auto seats at once), and a Pro seated that way
 * takes the turn it was mentioned for, on the yes.
 * The Orchestrator is the one exemption, wired into
 * the policy: when David posts with no @mention and an
 * Orchestrator sits in the crew, it answers or routes.
 * When nobody is addressed and no Orchestrator sits in
 * the crew, nobody answers, and the no-address note
 * from the crew config goes into the thread so the
 * rule teaches itself in plain words, never silently.
 *
 * David can interject: a message sent mid exchange is
 * queued, the running turn finishes, and his message
 * opens the next round at once, under the same mention
 * rules.
 *
 * Pull-in events are written into the thread file by
 * the core, beside this driver's own copy of the
 * thread, so after any pull-in call the driver reloads
 * its thread from the store (between turns, or at the
 * next turn boundary when a settle lands mid turn);
 * otherwise its next save would write its stale copy
 * over the recorded event.
 *
 * Stopping: David's stop ends the exchange between
 * turns. The overall safety bound is the named setting
 * crew_exchange_max_turns, a count and never a clock;
 * reaching it stops the exchange and writes the cap
 * note into the thread as a system message, in plain
 * words, never silently.
 *
 * Approvals and tools ride the per-turn machinery: the
 * speaking Pro's snapshot carries its own tool set and
 * strictness, so the ladder applies per Pro at that
 * Pro's own rung, exactly as in its solo chats.
 */
public class CrewExchangeDriver {

    /** The screen seam: the thread changed (render from
     *  the store), or the exchange started or settled. */
    public interface DriverUi {
        void onThreadChanged();
        void onExchangeRunning(boolean running);
        void onPhase(int phase);
    }

    /** One queued turn: the Pro who speaks and the text
     *  that addressed it (David's message, or the reply
     *  whose @mention handed the turn over). */
    private static final class QueuedTurn {
        final String proId;
        final String promptText;
        QueuedTurn(String proId, String promptText) {
            this.proId = proId;
            this.promptText = promptText;
        }
    }

    private final Context ctx;
    private final ChatEngine engine;
    private final DriverUi ui;
    private Crews.Crew crew;
    private final Pals.State pros;
    private final ChatStore.ThreadData thread;
    private final ChatRunner runner;
    private String crewJson;
    private final Map<String, String> names = new HashMap<>();
    private final Deque<QueuedTurn> queue = new ArrayDeque<>();
    /** Pull-ins waiting for David's tap, by target Pro
     *  id: the text that mentioned them, which becomes
     *  the prompt of the turn they are owed on a yes. */
    private final Map<String, String> owedTurns = new HashMap<>();
    private int turns = 0;
    private int maxTurns = 40;
    private String capNote =
        "The crew reached the turn cap for one exchange, "
            + "so the exchange stopped there.";
    private int chainTurns = 0;
    private int chainCap = 20;
    private String noAddressNote =
        "Nobody answered. In a crew, a Pro speaks when "
            + "you @name it: @name a Pro and it will answer.";
    private String mentionReason =
        "Mentioned by name in the crew conversation.";
    private boolean running = false;
    private boolean stopRequested = false;
    private boolean threadSyncPending = false;
    private String currentSpeaker = "";
    private String pendingText = null;
    private String pendingPick = null;

    public CrewExchangeDriver(Context ctx, ChatEngine engine,
                              Crews.Crew crew, Pals.State pros,
                              ChatStore.ThreadData thread,
                              DriverUi ui) {
        this.ctx = ctx.getApplicationContext();
        this.engine = engine;
        this.crew = crew;
        this.pros = pros;
        this.thread = thread;
        this.ui = ui;
        for (String id : crew.memberIds) {
            Pals.Pal p = pros.find(id);
            names.put(id, p == null ? id : p.name);
        }
        this.crewJson = Crews.crewJsonForDriver(ctx, crew, pros);
        readConfig();
        this.runner = new ChatRunner(ctx, engine, thread, null,
            new ChatRunner.RunnerUi() {
                @Override public void onUserMessage(String text) {}
                @Override public void onReplyStart() {
                    ui.onThreadChanged();
                }
                @Override public void onReplyPiece(String full) {
                    ui.onThreadChanged();
                }
                @Override public void onReplyDone(String finalText,
                                                  boolean ok,
                                                  long durationMs) {
                    onTurnDone(finalText);
                }
                @Override public void onPhase(int phase) {
                    ui.onPhase(phase);
                }
            });
        runner.setCrewNames(names);
    }

    private void readConfig() {
        try {
            String json = Core.nativeCrewConfigJson();
            if (json == null || json.trim().isEmpty()) return;
            JSONObject o = new JSONObject(json.trim());
            int cap = o.optInt("exchangeMaxTurns", 0);
            if (cap > 0) maxTurns = cap;
            String note = o.optString("capNote", "");
            if (!note.isEmpty()) capNote = note;
            int chain = o.optInt("mentionChainMaxTurns", 0);
            if (chain > 0) chainCap = chain;
            String noAddress = o.optString("noAddressNote", "");
            if (!noAddress.isEmpty()) noAddressNote = noAddress;
            String reason = o.optString("mentionReason", "");
            if (!reason.isEmpty()) mentionReason = reason;
        } catch (Throwable t) {
            Core.nativeDiag("crews: config read skipped: "
                + t.getClass().getSimpleName());
        }
    }

    public ChatStore.ThreadData thread() {
        return thread;
    }

    public boolean isRunning() {
        return running;
    }

    /** The Pro id whose turn is running, or "". */
    public String currentSpeaker() {
        return currentSpeaker;
    }

    /**
     * David speaks to the crew. `addressPickId` is the
     * composer's pick: a member Pro id the pick
     * addresses first, or null when the pick names the
     * whole crew (the @mentions in the text then settle
     * who speaks, through the mention policy). The
     * message is stored under the "david" speaker id
     * and the addressed turns start at once. False only
     * when the text is empty; a message sent mid
     * exchange is an interjection and also answers true.
     */
    public boolean sendDavid(String text, String addressPickId) {
        if (text == null || text.trim().isEmpty()) return false;
        if (running) {
            // An interjection: David speaks while the
            // crew is mid exchange. The running turn
            // finishes and stores, the exchange settles,
            // and his message opens the next round at
            // once. His words are never refused and
            // never dropped.
            pendingText = text;
            pendingPick = addressPickId;
            stopRequested = true;
            Core.nativeDiag("crews: interjection queued for crew "
                + crew.id);
            return true;
        }
        thread.messages.add(new ChatStore.Msg(
            ChatRunner.ROLE_USER, text,
            System.currentTimeMillis(), "", Crews.SPEAKER_DAVID));
        thread.updatedMs = System.currentTimeMillis();
        ChatStore.save(ctx, thread);
        try {
            Core.nativePulse("crew_message");
        } catch (Throwable ignored) {}
        turns = 0;
        chainTurns = 0;
        stopRequested = false;
        queue.clear();
        Crews.MentionPlan plan = Crews.mentionPlan(crewJson,
            Crews.libraryJson(pros), text, Crews.SPEAKER_DAVID);
        if (addressPickId != null && crew.isMember(addressPickId)) {
            enqueue(addressPickId, text);
        }
        processAddressed(plan, Crews.SPEAKER_DAVID, text, false);
        if (queue.isEmpty() && !plan.orchestratorId.isEmpty()
                && crew.isMember(plan.orchestratorId)) {
            enqueue(plan.orchestratorId, text);
        }
        ui.onThreadChanged();
        if (queue.isEmpty()) {
            if (plan.addressed.isEmpty()
                    && plan.orchestratorId.isEmpty()) {
                // Nobody was addressed and no Orchestrator
                // sits in this crew: nobody answers, and
                // the note teaches the rule in the thread
                // instead of leaving silence.
                thread.messages.add(new ChatStore.Msg(
                    "system", noAddressNote,
                    System.currentTimeMillis()));
                thread.updatedMs = System.currentTimeMillis();
                ChatStore.save(ctx, thread);
                ui.onThreadChanged();
            } else {
                Core.nativeDiag("crews: the mentions in David's "
                    + "message raised only pull-ins still waiting, "
                    + "for crew " + crew.id);
            }
            return true;
        }
        running = true;
        ui.onExchangeRunning(true);
        startNext();
        return true;
    }

    /** David stops the exchange: the running turn
     *  finishes and stores, and no further turn starts. */
    public void stop() {
        stopRequested = true;
        Core.nativeDiag("crews: stop requested for crew " + crew.id);
    }

    /**
     * David's tap approved a waiting pull-in (the screen
     * settled it through the crew roster road): the Pro
     * is a member now, and if a mention owes it a turn,
     * it takes that turn, at once when the table is idle
     * or queued behind the running exchange.
     */
    public void onPullInSeated(String targetId) {
        refreshCrew();
        String owed = owedTurns.remove(targetId);
        if (running) {
            threadSyncPending = true;
            if (owed != null) enqueue(targetId, owed);
            return;
        }
        syncThreadFromStore();
        ui.onThreadChanged();
        if (owed == null) return;
        turns = 0;
        chainTurns = 0;
        stopRequested = false;
        running = true;
        ui.onExchangeRunning(true);
        enqueue(targetId, owed);
        startNext();
    }

    /** David's tap refused a waiting pull-in: the turn
     *  it was owed is dropped with the refusal. */
    public void onPullInRefused(String targetId) {
        owedTurns.remove(targetId);
        if (running) {
            threadSyncPending = true;
        } else {
            syncThreadFromStore();
            ui.onThreadChanged();
        }
    }

    /**
     * Re-read the crew record and rebuild the driver's
     * picture of the table (names, driver JSON, the
     * runner's name map) after a pull-in changed the
     * membership. The Pro state is untouched: a pulled-in
     * Pro was always on the phone, just not at the table.
     */
    public void refreshCrew() {
        Crews.Crew fresh = Crews.load(ctx).find(crew.id);
        if (fresh != null) crew = fresh;
        names.clear();
        for (String id : crew.memberIds) {
            Pals.Pal p = pros.find(id);
            names.put(id, p == null ? id : p.name);
        }
        crewJson = Crews.crewJsonForDriver(ctx, crew, pros);
        runner.setCrewNames(names);
    }

    /** Queue one turn, once: a Pro already waiting, or
     *  the one speaking now, is not queued twice. */
    private void enqueue(String proId, String promptText) {
        if (proId == null || proId.isEmpty()) return;
        if (proId.equals(currentSpeaker)) return;
        for (QueuedTurn t : queue) {
            if (t.proId.equals(proId)) return;
        }
        queue.add(new QueuedTurn(proId, promptText));
    }

    /** Count one chain turn against the chain cap for
     *  this David message. False when the cap is already
     *  reached: the mention seats nobody, and the cut is
     *  on the diag channel. */
    private boolean seatChainTurn() {
        if (chainTurns >= chainCap) {
            Core.nativeDiag("crews: mention chain reached the "
                + "chain cap of " + chainCap + " for crew "
                + crew.id);
            return false;
        }
        chainTurns++;
        return true;
    }

    /**
     * Work one mention plan: members take their turns
     * (chain turns counted against the chain cap),
     * non-members route to the pull-in road. `authorId`
     * is who wrote the text the plan came from: David,
     * or the Pro whose reply it was.
     */
    private void processAddressed(Crews.MentionPlan plan,
                                  String authorId,
                                  String sourceText,
                                  boolean chain) {
        for (Crews.Addressed a : plan.addressed) {
            if (a.member) {
                if (chain && !seatChainTurn()) continue;
                enqueue(a.id, sourceText);
            } else {
                raisePullIn(authorId, a.id, sourceText, chain);
            }
        }
    }

    /**
     * Route one @mention of an outside Pro through the
     * pull-in road. Auto mode seats the Pro at once and
     * it takes the turn it was mentioned for; ask mode
     * records the request and the owed turn waits for
     * David's tap ({@link #onPullInSeated}); a refusal
     * is logged with its plain words reason. The core
     * writes the request or join event into the thread
     * file, so the driver's thread copy is reloaded from
     * the store before anything else reads it.
     */
    private void raisePullIn(String requesterId, String targetId,
                             String sourceText, boolean chain) {
        Crews.PullInOutcome o = Crews.requestPullIn(crew.id,
            thread.id, requesterId, targetId, mentionReason);
        syncThreadFromStore();
        ui.onThreadChanged();
        if ("joined".equals(o.outcome)) {
            refreshCrew();
            if (!chain || seatChainTurn()) {
                enqueue(targetId, sourceText);
            }
        } else if ("pending".equals(o.outcome)) {
            owedTurns.put(targetId, sourceText);
        } else {
            Core.nativeDiag("crews: mention pull-in for "
                + targetId + " answered " + o.outcome
                + (o.message == null || o.message.isEmpty()
                    ? "" : ": " + o.message));
        }
    }

    /**
     * Reload the driver's thread from the store. The
     * pull-in road appends its events to the thread file
     * through the core, beside this copy; between turns
     * the file and this copy otherwise agree (the runner
     * saves every reply before reporting it done), so a
     * reload keeps both the talk and the events whole.
     */
    private void syncThreadFromStore() {
        ChatStore.ThreadData fresh = ChatStore.load(ctx, thread.id);
        if (fresh == null) return;
        thread.messages.clear();
        thread.messages.addAll(fresh.messages);
        thread.updatedMs = fresh.updatedMs;
    }

    private void startNext() {
        QueuedTurn next = queue.poll();
        if (next == null) {
            endExchange();
            return;
        }
        startTurn(next.proId, next.promptText);
    }

    private void startTurn(final String proId, final String promptText) {
        final Pals.Pal pal = pros.find(proId);
        if (pal == null) {
            Core.nativeDiag("crews: speaker " + proId
                + " is no longer a known Pro, exchange stopped");
            endExchange();
            return;
        }
        currentSpeaker = proId;
        // Stamp the speaking Pro onto the thread exactly
        // as a solo chat stamps its Pal: brain scope,
        // system prompt, and the full snapshot, so the
        // turn resolves this Pro's own prompt block, tool
        // set, thinking level, knowledge, and memory mode.
        if (!pal.hasBrain()) {
            thread.providerId = "";
            thread.modelId = "";
        }
        Pals.applyPal(ctx, thread, pal);
        // The table rules for this speaker ride its turn:
        // the names at the table and the @mention road,
        // in the mention policy's words (the Orchestrator
        // reads its own exemption).
        runner.setCrewRulesBlock(Crews.rulesBlock(crewJson, proId));
        // The Pro's own brain loads when it names one and
        // the engine does not already hold it; a Pro with
        // no brain of its own rides the crew thread's
        // current engine, the global default brain.
        ModelEntry entry = null;
        if (pal.hasBrain()) {
            entry = ModelScope.entryFor(ctx, thread, null);
        }
        if (entry != null && (engine.current() == null
                || !entry.id.equals(engine.current().id))) {
            final ModelEntry toLoad = entry;
            engine.loadEntry(ctx, toLoad, ok -> {
                if (!ok) {
                    Core.nativeDiag("crews: brain load failed for "
                        + proId + ", exchange stopped");
                    endExchange();
                    return;
                }
                runner.setSelected(toLoad);
                if (!runner.runCrewTurn(proId, promptText)) {
                    endExchange();
                }
            });
        } else {
            if (!runner.runCrewTurn(proId, promptText)) {
                endExchange();
            }
        }
    }

    private void onTurnDone(String finalText) {
        String speaker = currentSpeaker;
        currentSpeaker = "";
        turns++;
        if (threadSyncPending) {
            threadSyncPending = false;
            syncThreadFromStore();
        }
        ui.onThreadChanged();
        if (stopRequested) {
            endExchange();
            return;
        }
        if (turns >= maxTurns) {
            // The cap is a count, never a clock, and it
            // never stops silently: the note goes into
            // the thread in plain words.
            thread.messages.add(new ChatStore.Msg(
                "system", capNote, System.currentTimeMillis()));
            thread.updatedMs = System.currentTimeMillis();
            ChatStore.save(ctx, thread);
            try {
                Core.nativePulse("crew_cap_reached");
            } catch (Throwable ignored) {}
            ui.onThreadChanged();
            endExchange();
            return;
        }
        String text = finalText == null ? "" : finalText;
        Crews.MentionPlan plan = Crews.mentionPlan(crewJson,
            Crews.libraryJson(pros), text, speaker);
        processAddressed(plan, speaker, text, true);
        if (queue.isEmpty()) {
            endExchange();
            return;
        }
        startNext();
    }

    private void endExchange() {
        running = false;
        currentSpeaker = "";
        queue.clear();
        ui.onExchangeRunning(false);
        ui.onThreadChanged();
        if (pendingText != null) {
            String text = pendingText;
            String pick = pendingPick;
            pendingText = null;
            pendingPick = null;
            sendDavid(text, pick);
        }
    }
}
