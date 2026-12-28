package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The crew exchange driver (Phase 22 Step 3): one small
 * driver beside ChatRunner that sequences turns across
 * the Pros of one crew in one crew thread. It holds no
 * brain of its own. For each turn it stamps the speaking
 * Pro onto the thread the way a solo chat stamps its
 * Pal, loads that Pro's brain when it names one of its
 * own, and runs one ChatRunner crew turn; the reply is
 * stored under that Pro's id as its speaker, and the
 * next speaker is picked by the core's exchange rules:
 * the Pro addressed by name speaks next (full mesh,
 * members only, so an outsider's name never opens a
 * road), otherwise the next member in listed order who
 * has not spoken since David's last message. A full
 * round with no addressing is the natural close.
 *
 * David can address the whole crew or one named Pro, by
 * name in the message or by the composer's pick, which
 * arrives here as an explicit id. David himself is
 * unbound by crew isolation. A message David sends
 * mid exchange is an interjection: it is queued, the
 * running turn finishes, and his message opens the next
 * round at once.
 *
 * Stopping: David's stop ends the exchange between
 * turns. The one safety bound is the named setting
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

    private final Context ctx;
    private final ChatEngine engine;
    private final DriverUi ui;
    private final Crews.Crew crew;
    private final Pals.State pros;
    private final ChatStore.ThreadData thread;
    private final ChatRunner runner;
    private final String crewJson;
    private final Map<String, String> names = new HashMap<>();
    private final List<String> spoken = new ArrayList<>();
    private int turns = 0;
    private int maxTurns = 40;
    private String capNote =
        "The crew reached the turn cap for one exchange, "
            + "so the exchange stopped there.";
    private boolean running = false;
    private boolean stopRequested = false;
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
     * composer's pick: a member Pro id, or null for the
     * whole crew (the named form in the text still
     * resolves through the exchange rules). The message
     * is stored under the "david" speaker id, a new round
     * begins, and the first turn starts at once. False
     * when an exchange is already running.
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
        spoken.clear();
        turns = 0;
        stopRequested = false;
        String first = null;
        if (addressPickId != null && crew.isMember(addressPickId)) {
            first = addressPickId;
        } else {
            String next = Crews.nextSpeaker(crewJson, spoken, text, null);
            if (!next.isEmpty()) first = next;
        }
        ui.onThreadChanged();
        if (first == null) {
            Core.nativeDiag("crews: no speaker could be picked for "
                + crew.id);
            return true;
        }
        running = true;
        ui.onExchangeRunning(true);
        startTurn(first, text);
        return true;
    }

    /** David stops the exchange: the running turn
     *  finishes and stores, and no further turn starts. */
    public void stop() {
        stopRequested = true;
        Core.nativeDiag("crews: stop requested for crew " + crew.id);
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
        if (!speaker.isEmpty() && !spoken.contains(speaker)) {
            spoken.add(speaker);
        }
        turns++;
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
        String next = Crews.nextSpeaker(crewJson, spoken,
            finalText == null ? "" : finalText, speaker);
        if (next.isEmpty()) {
            endExchange();
            return;
        }
        startTurn(next, finalText);
    }

    private void endExchange() {
        running = false;
        currentSpeaker = "";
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
