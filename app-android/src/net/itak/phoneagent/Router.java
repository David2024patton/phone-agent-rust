package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;

/**
 * The free shelf router: the turn runner that walks the free
 * provider doors in shelf order until one answers, with the
 * on-device model as the last fallback. Every routing decision
 * (which door to try, whether to retry, when to fall back, when
 * to give up) is made by the Rust core through the router seam;
 * this class only builds the candidate list from the stored
 * providers and the core preset rows, runs the attempts the core
 * names, streams pieces to the listener as they arrive, and
 * reports each attempt's outcome back to the core. A switch can
 * only happen before the first piece of a turn: once any text
 * has streamed, the door that produced it owns the turn.
 */
public class Router {

    /** Router config key for the first token notice
     *  threshold, in the JSON Core.nativeRouterConfigJson
     *  hands back. Notice only: passing it writes a diag
     *  line, and no clock cancels an attempt (David's
     *  ruling, 2026-12-22). */
    public static final String CONFIG_FIRST_TOKEN_NOTICE_MS =
        "firstTokenNoticeMs";

    /** Fallback first token notice threshold, used only
     *  when the core router config cannot be read. */
    public static final int FALLBACK_FIRST_TOKEN_NOTICE_MS = 6000;

    /** Hard stop on decisions followed in one turn, so a core
     *  bug can never loop attempts forever. */
    public static final int MAX_DECISIONS_PER_TURN = 64;

    /** Preset JSON field names the core emits on each preset row. */
    public static final String FIELD_FREE_SHELF = "freeShelf";
    public static final String FIELD_DEFAULT_MODEL_WINDOW =
        "defaultModelWindow";

    /** Preset id of the single pooled free preset. */
    public static final String PRESET_ID_HARNESS = "harness";

    /** Decision action spellings from the core. */
    public static final String ACTION_ATTEMPT = "attempt";
    public static final String ACTION_RETRY = "retry";
    public static final String ACTION_LOCAL = "local";
    public static final String ACTION_SURFACE = "surface";
    public static final String ACTION_FAIL = "fail";
    public static final String ACTION_DONE = "done";

    /** Outcome code spellings this class reports to the core. */
    public static final String CODE_LOCAL_FAILED = "local_failed";
    public static final String CODE_NO_PROVIDER = "no_provider";

    /** Plain-words outcome messages this class words itself. */
    public static final String MSG_NO_PROVIDER =
        "The provider record is missing.";
    public static final String MSG_NO_LOCAL_MODEL =
        "No on-device model is downloaded.";
    public static final String MSG_LOCAL_LOAD_FAILED =
        "The on-device model could not be loaded.";
    public static final String MSG_LOCAL_GENERATE_FAILED =
        "The on-device model could not answer.";
    public static final String MSG_ROUTER_FAILED =
        "The router could not finish this turn.";
    public static final String MSG_ROUTER_NO_MESSAGE =
        "The turn could not be completed.";

    /** The exact notice stored ahead of a reply the on-device
     *  model gave for a conversation longer than its window. */
    public static final String NOTICE_OVERSIZE_LOCAL =
        "This conversation is longer than the on-device model's"
        + " window, so it answered from your latest message.";

    /** Separator inside a served line and inside a candidate key. */
    public static final String SERVED_SEPARATOR = " \u00B7 ";
    public static final String KEY_SEPARATOR = "|";

    /** The preset facts the router needs from one core row. */
    private static final class PresetInfo {
        boolean freeShelf = false;
        String defaultModel = "";
        int defaultModelWindow = 0;
    }

    /** One candidate door: a record plus one model it may serve. */
    private static final class Candidate {
        final ProviderStore.Record record;
        final PresetInfo preset;
        final String modelId;
        final int windowTokens;

        Candidate(ProviderStore.Record record, PresetInfo preset,
                  String modelId, int windowTokens) {
            this.record = record;
            this.preset = preset;
            this.modelId = modelId;
            this.windowTokens = windowTokens;
        }
    }

    /** The settled result of one attempt, remote or local. */
    private static final class AttemptResult {
        boolean ok = false;
        String code = "";
        String message = "";
        boolean gotFirstToken = false;
        long firstTokenMs = 0;
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    // ----------------------------------------------------------
    // Preset rows, read straight from the core JSON: the core
    // emits the free shelf fields on each preset row, and this
    // class reads them here.
    // ----------------------------------------------------------

    private static Map<String, PresetInfo> presetMap() {
        Map<String, PresetInfo> out =
            new LinkedHashMap<String, PresetInfo>();
        try {
            String json = Core.nativeProviderPresetsJson();
            if (json == null || json.isEmpty()) return out;
            JSONObject root = new JSONObject(json);
            JSONArray rows = root.optJSONArray("presets");
            if (rows == null) return out;
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                PresetInfo info = new PresetInfo();
                info.freeShelf = row.optBoolean(FIELD_FREE_SHELF, false);
                info.defaultModel = row.optString("defaultModel", "");
                info.defaultModelWindow =
                    row.optInt(FIELD_DEFAULT_MODEL_WINDOW, 0);
                out.put(row.optString("id", ""), info);
            }
        } catch (Exception e) {
            diag("router: preset rows parse failed ("
                + e.getClass().getSimpleName() + ")");
        }
        return out;
    }

    // ----------------------------------------------------------
    // Candidates
    // ----------------------------------------------------------

    private static List<Candidate> buildCandidates(Context ctx) {
        List<Candidate> out = new ArrayList<Candidate>();
        if (ctx == null) return out;
        Map<String, PresetInfo> presets = presetMap();
        List<ProviderStore.Record> free =
            new ArrayList<ProviderStore.Record>();
        for (ProviderStore.Record r : ProviderStore.list(ctx)) {
            PresetInfo info = presets.get(r.presetId);
            if (info == null || !info.freeShelf) continue;
            if (!r.enabled) continue;
            if (!RouterSettings.doorEnabled(ctx, r.id)) continue;
            free.add(r);
        }
        String activeId = ProviderStore.activeId(ctx);
        String activeModel = ProviderStore.activeModel(ctx);
        for (ProviderStore.Record r : RouterSettings.shelfOrder(ctx, free)) {
            PresetInfo info = presets.get(r.presetId);
            if (info == null) continue;
            List<String> models = new ArrayList<String>();
            if (PRESET_ID_HARNESS.equals(r.presetId)) {
                // The harness record serves the pooled models in
                // pool order. The pool already leads with the
                // default model, so the record and preset default
                // models add nothing beyond the pool here.
                List<String> pool = HarnessStore.poolIds(ctx);
                if (pool != null) {
                    for (String poolId : pool) {
                        if (poolId != null && !poolId.isEmpty()
                                && !models.contains(poolId)) {
                            models.add(poolId);
                        }
                    }
                }
                // The active model comes first only when it is
                // pooled. A model outside the pool is a pinned
                // custom pick, never a shelf candidate, so it is
                // not added.
                if (r.id != null && r.id.equals(activeId)
                        && activeModel != null
                        && models.contains(activeModel)) {
                    models.remove(activeModel);
                    models.add(0, activeModel);
                }
            } else {
                if (r.id != null && r.id.equals(activeId)
                        && activeModel != null && !activeModel.isEmpty()) {
                    models.add(activeModel);
                }
                if (r.defaultModel != null && !r.defaultModel.isEmpty()
                        && !models.contains(r.defaultModel)) {
                    models.add(r.defaultModel);
                }
                if (info.defaultModel != null && !info.defaultModel.isEmpty()
                        && !models.contains(info.defaultModel)) {
                    models.add(info.defaultModel);
                }
            }
            for (String modelId : models) {
                int window = resolveWindowTokens(r, info, modelId);
                out.add(new Candidate(r, info, modelId, window));
            }
        }
        return out;
    }

    /**
     * The window for one candidate model, resolved in a fixed
     * order. First, a nonzero window from the shipped preset
     * default table wins when the model is the preset's default
     * model: those are David's named values and they beat the
     * catalog. Second, the models.dev catalog (Catalog.lookup)
     * supplies the window when it has one for this provider and
     * model. Anything else is 0, unknown, and the core never
     * skips an unknown window.
     *
     * The catalog provider key is the record's preset id when
     * the provider was made from a preset. That id is the stable
     * key the catalog is keyed by: preset rows carry it, records
     * copy it at creation (ProviderForm), and even a custom
     * provider carries a stable preset id such as "custom". The
     * record's own id cannot serve here: ProviderStore builds it
     * as a prefix plus a random UUID, different on every install.
     * Only a record with no preset id at all falls back to its
     * own id.
     */
    private static int resolveWindowTokens(ProviderStore.Record rec,
                                           PresetInfo info,
                                           String modelId) {
        if (rec == null || modelId == null || modelId.isEmpty()) {
            return 0;
        }
        if (info != null && modelId.equals(info.defaultModel)
                && info.defaultModelWindow != 0) {
            return info.defaultModelWindow;
        }
        String providerKey = rec.presetId != null
            && !rec.presetId.isEmpty() ? rec.presetId : rec.id;
        if (providerKey == null || providerKey.isEmpty()) return 0;
        try {
            Catalog.Facts facts = Catalog.lookup(providerKey, modelId);
            if (facts != null && facts.window > 0) {
                return (int) Math.min(facts.window, Integer.MAX_VALUE);
            }
        } catch (Throwable t) {
            diag("router: catalog window lookup failed for "
                + providerKey + "/" + modelId + " (" + t + ")");
        }
        return 0;
    }

    /**
     * The same window resolution for callers outside the router
     * (the Context & limits sheet), so every surface resolves a
     * model's window the same way: preset default table first,
     * then the catalog, else 0 for unknown. The preset row is
     * read fresh here because callers do not hold a PresetInfo.
     */
    public static int resolveWindowTokens(Context ctx,
                                          ProviderStore.Record rec,
                                          String modelId) {
        if (rec == null) return 0;
        PresetInfo info = rec.presetId == null
            ? null : presetMap().get(rec.presetId);
        return resolveWindowTokens(rec, info, modelId);
    }

    // ----------------------------------------------------------
    // Configurable fallback chain (KG11): the user's own
    // chain, read from the core settings through the chain
    // JSON seam. The chain itself lives in Rust settings;
    // this class only reads it to know which extra doors
    // may be candidates. Validation and the walk order are
    // the core's: candidates arrive in any order here and
    // the core shapes them into the user's order, refusing
    // every door the chain does not name.
    // ----------------------------------------------------------

    /** The parsed chain: switch plus (providerId, modelId)
     *  targets in the user's order. */
    private static final class ChainConfig {
        boolean enabled = false;
        final List<String[]> targets = new ArrayList<String[]>();
    }

    private static ChainConfig chainConfig() {
        ChainConfig out = new ChainConfig();
        try {
            String json = Core.nativeRouterChainJson();
            if (json == null || json.isEmpty()) return out;
            JSONObject root = new JSONObject(json);
            out.enabled = root.optBoolean("enabled", false);
            JSONArray rows = root.optJSONArray("targets");
            if (rows != null) {
                for (int i = 0; i < rows.length(); i++) {
                    JSONObject row = rows.optJSONObject(i);
                    if (row == null) continue;
                    String pid = row.optString("providerId", "");
                    String mid = row.optString("modelId", "");
                    if (!pid.isEmpty() && !mid.isEmpty()) {
                        out.targets.add(new String[]{pid, mid});
                    }
                }
            }
        } catch (Exception e) {
            diag("router: fallback chain read failed ("
                + e.getClass().getSimpleName()
                + "), treating the chain as off");
            return new ChainConfig();
        }
        return out;
    }

    /** True when the chain switch is on and the chain names
     *  at least one target. */
    public static boolean chainActive() {
        ChainConfig chain = chainConfig();
        return chain.enabled && !chain.targets.isEmpty();
    }

    /**
     * The chain doors as candidates: every enabled provider
     * record the chain names, with the model the chain
     * names for it, in chain order. Paid and keyed doors
     * are included on purpose: the user put them in their
     * own chain, which is the only road by which the router
     * may ever switch to one. Doors already on the free
     * shelf are not repeated.
     */
    private static List<Candidate> buildChainCandidates(
            Context ctx, List<Candidate> shelf) {
        List<Candidate> out = new ArrayList<Candidate>();
        if (ctx == null) return out;
        ChainConfig chain = chainConfig();
        if (!chain.enabled || chain.targets.isEmpty()) return out;
        Map<String, PresetInfo> presets = presetMap();
        for (String[] target : chain.targets) {
            ProviderStore.Record rec =
                ProviderStore.get(ctx, target[0]);
            if (rec == null || !rec.enabled) continue;
            boolean already = false;
            for (Candidate c : shelf) {
                if (rec.id.equals(c.record.id)
                        && target[1].equals(c.modelId)) {
                    already = true;
                    break;
                }
            }
            if (already) continue;
            for (Candidate c : out) {
                if (rec.id.equals(c.record.id)
                        && target[1].equals(c.modelId)) {
                    already = true;
                    break;
                }
            }
            if (already) continue;
            PresetInfo info = presets.get(rec.presetId);
            if (info == null) info = new PresetInfo();
            int window = resolveWindowTokens(rec, info, target[1]);
            out.add(new Candidate(rec, info, target[1], window));
        }
        return out;
    }

    private static String candidatesJson(List<Candidate> candidates) {
        try {
            JSONArray rows = new JSONArray();
            for (Candidate c : candidates) {
                JSONObject row = new JSONObject();
                row.put("key", c.record.id + KEY_SEPARATOR + c.modelId);
                row.put("providerId", c.record.id);
                row.put("presetId",
                    c.record.presetId == null ? "" : c.record.presetId);
                row.put("providerName",
                    c.record.name == null ? "" : c.record.name);
                row.put("modelId", c.modelId);
                row.put("windowTokens", c.windowTokens);
                rows.put(row);
            }
            return rows.toString();
        } catch (Exception e) {
            diag("router: candidates build failed ("
                + e.getClass().getSimpleName() + ")");
            return "[]";
        }
    }

    /** True when at least one candidate door exists. */
    public static boolean hasShelf(Context ctx) {
        return ctx != null && !buildCandidates(ctx).isEmpty();
    }

    /**
     * True when this turn should run through the router: the
     * current entry is remote, the router switch is on, the
     * current provider's preset is a free shelf door, the active
     * selection is not an explicit pinned pick (unless this turn
     * forces one route), and the shelf has at least one door.
     * Keyed doors and the server door never route on their own.
     */
    public static boolean shouldRoute(Context ctx, ModelEntry current,
                                      boolean forceRouteOnce) {
        return shouldRoute(ctx, current, forceRouteOnce, false);
    }

    /**
     * The same gate with the per-chat pinned rule: a turn whose
     * effective pick comes from the open thread's own override
     * is an explicit pick for that chat, so it is pinned for
     * that turn and never routes, exactly as a pinned global
     * pick never routes. When perChatPinned is false the gate
     * is the plain one above, untouched.
     */
    public static boolean shouldRoute(Context ctx, ModelEntry current,
                                      boolean forceRouteOnce,
                                      boolean perChatPinned) {
        if (perChatPinned) {
            diag("router: per-chat pick is pinned, not routing");
            return false;
        }
        if (ctx == null || current == null || !current.isRemote()) {
            return false;
        }
        if (!RouterSettings.routerEnabled(ctx)) return false;
        ProviderStore.Record rec =
            ProviderStore.get(ctx, current.providerId);
        if (rec == null) return false;
        PresetInfo info = presetMap().get(rec.presetId);
        boolean freeDoor = info != null && info.freeShelf;
        if (!freeDoor && !chainNamesProvider(current.providerId)) {
            return false;
        }
        if (ProviderStore.activePinned(ctx) && !forceRouteOnce) {
            return false;
        }
        return hasShelf(ctx) || chainActive();
    }

    /** True when the user's configured fallback chain is on
     *  and names at least one target on this provider, so a
     *  turn starting on a paid or keyed door the user chained
     *  may still walk their chain on a failure (KG11). */
    private static boolean chainNamesProvider(String providerId) {
        if (providerId == null || providerId.isEmpty()) return false;
        ChainConfig chain = chainConfig();
        if (!chain.enabled) return false;
        for (String[] target : chain.targets) {
            if (providerId.equals(target[0])) return true;
        }
        return false;
    }

    // ----------------------------------------------------------
    // Turn runner
    // ----------------------------------------------------------

    /**
     * Runs one routed turn on a new worker thread. Pieces stream
     * to the listener as they arrive; the listener's onDone fires
     * exactly once, when the turn settles, with the full streamed
     * text. The engine fields for the served line, the turn
     * notice, and a routed failure message are set before onDone.
     */
    public void run(final ChatEngine engine, final Context ctx,
                    final String userText,
                    final List<String[]> history,
                    final ChatEngine.ExecListener l) {
        new Thread(() -> runTurn(engine, ctx, userText, history, l))
            .start();
    }

    private void runTurn(ChatEngine engine, Context ctx,
                         String userText, List<String[]> history,
                         ChatEngine.ExecListener l) {
        final Context appCtx =
            ctx != null ? ctx.getApplicationContext() : null;
        final StringBuilder full = new StringBuilder();
        final List<String[]> effectiveHistory =
            effectiveHistory(userText, history);
        final long startNs = System.nanoTime();
        final String activeIdAtStart =
            appCtx != null ? ProviderStore.activeId(appCtx) : "";
        final String activeModelAtStart =
            appCtx != null ? ProviderStore.activeModel(appCtx) : "";

        boolean okResult = false;
        String failureMessage = MSG_ROUTER_FAILED;
        String turnNotice = "";
        String servedProviderId = "";
        String servedModelId = "";
        String servedProviderName = "";
        ModelEntry servedLocalEntry = null;
        boolean servedByLocal = false;

        long handle = 0;
        boolean haveHandle = false;
        try {
            if (appCtx == null) {
                throw new IllegalStateException("no context");
            }
            List<Candidate> candidates = buildCandidates(appCtx);
            // KG11: the user's configured chain doors join
            // the candidate list only when the chain is on.
            // On the default road the core walks the whole
            // list it is given, so adding a paid door here
            // with the chain off would break the free-shelf
            // honesty rule; chainActive() is the gate.
            if (chainActive()) {
                candidates.addAll(
                    buildChainCandidates(appCtx, candidates));
            }
            long estimate = estimateTokens(userText, effectiveHistory);
            ModelEntry localEntry = firstDownloadedLocal(appCtx);
            int localWindow = localEntry != null
                ? LocalProvider.CTX_TOKENS : 0;
            String warm = warmProviderId(appCtx, candidates);
            int firstTokenNoticeMs = firstTokenNoticeMs();

            String beginJson = Core.nativeRouterBegin(
                candidatesJson(candidates), estimate, localWindow, warm);
            JSONObject begin = new JSONObject(
                beginJson == null ? "" : beginJson);
            if (!begin.has("handle")) {
                throw new IllegalStateException("router begin failed");
            }
            handle = begin.optLong("handle", 0);
            haveHandle = true;
            JSONObject decision = begin.optJSONObject("decision");
            if (decision == null) {
                throw new IllegalStateException("router begin failed");
            }

            boolean settled = false;
            for (int step = 0; step < MAX_DECISIONS_PER_TURN && !settled;
                    step++) {
                firePulses(decision);
                String action = decision.optString("action", "");
                if (ACTION_ATTEMPT.equals(action)
                        || ACTION_RETRY.equals(action)) {
                    if (ACTION_RETRY.equals(action)) {
                        sleepQuietly(decision.optLong("delayMs", 0));
                    }
                    String providerId =
                        decision.optString("providerId", "");
                    String modelId = decision.optString("modelId", "");
                    ProviderStore.Record rec =
                        ProviderStore.get(appCtx, providerId);
                    AttemptResult result;
                    if (rec == null) {
                        result = new AttemptResult();
                        result.code = CODE_NO_PROVIDER;
                        result.message = MSG_NO_PROVIDER;
                    } else {
                        result = runRemoteAttempt(appCtx, rec, modelId,
                            effectiveHistory, l, full,
                            firstTokenNoticeMs, engine.thinkingLevel,
                            engine.thinkingCustomLevels);
                        if (result.ok) {
                            servedProviderId = providerId;
                            servedModelId = modelId;
                            servedProviderName =
                                rec.name == null ? "" : rec.name;
                            servedByLocal = false;
                            servedLocalEntry = null;
                        }
                    }
                    decision = report(handle, result);
                    if (decision == null) {
                        throw new IllegalStateException("router report failed");
                    }
                } else if (ACTION_LOCAL.equals(action)) {
                    if (decision.optBoolean("oversize", false)) {
                        turnNotice = NOTICE_OVERSIZE_LOCAL;
                    }
                    AttemptResult result = runLocalAttempt(appCtx,
                        effectiveHistory, l, full);
                    if (result.ok) {
                        servedByLocal = true;
                        servedLocalEntry = lastLocalEntry;
                        servedProviderId = "";
                        servedModelId = "";
                        servedProviderName = "";
                    }
                    decision = report(handle, result);
                    if (decision == null) {
                        throw new IllegalStateException("router report failed");
                    }
                } else if (ACTION_SURFACE.equals(action)
                        || ACTION_FAIL.equals(action)) {
                    okResult = false;
                    String msg = decision.optString("message", "");
                    failureMessage = msg == null || msg.isEmpty()
                        ? MSG_ROUTER_NO_MESSAGE : msg;
                    settled = true;
                } else if (ACTION_DONE.equals(action)) {
                    okResult = true;
                    settled = true;
                } else {
                    okResult = false;
                    String msg = decision.optString("message", "");
                    failureMessage = msg == null || msg.isEmpty()
                        ? MSG_ROUTER_FAILED : msg;
                    settled = true;
                }
            }
            if (!settled && !okResult) {
                failureMessage = MSG_ROUTER_FAILED;
            }
        } catch (Throwable t) {
            diag("router: turn failed (" + t + ")");
            okResult = false;
            failureMessage = FailureText.appFailure(
                "The router", t);
        } finally {
            if (haveHandle) {
                try { Core.nativeRouterEnd(handle); } catch (Throwable ignored) {}
            }
        }

        if (okResult && full.length() == 0) {
            okResult = false;
            failureMessage = FailureText.emptyReply(
                servedByLocal ? "The on-device model"
                    : servedModelId.isEmpty() ? "The provider"
                        : servedModelId);
        }

        if (engine != null) {
            if (okResult) {
                if (servedByLocal && servedLocalEntry != null) {
                    // The stamp names the actual local model
                    // (its file identity, through ServedStamp),
                    // never the entry's tier title: a tier word
                    // like "Lightweight" is a shelf nickname,
                    // and stamping it on a reply is what made
                    // API answers read as local ones in 0.36.60
                    // and earlier.
                    engine.setLastServedLine(
                        ServedStamp.ofEntry(servedLocalEntry));
                } else if (!servedProviderId.isEmpty()
                        && !(servedProviderId.equals(activeIdAtStart)
                            && servedModelId.equals(activeModelAtStart))) {
                    RouterSettings.setServing(appCtx, servedProviderId,
                        servedModelId);
                    engine.setLastServedLine(ServedStamp.ofRoutedRemote(
                        servedModelId, servedProviderName));
                }
                if (!turnNotice.isEmpty()) {
                    engine.setLastTurnNotice(turnNotice);
                }
            } else {
                engine.setRoutedFailureMessage(failureMessage);
            }
        }
        long durationMs = (System.nanoTime() - startNs) / 1_000_000L;
        if (l != null) {
            try {
                l.onDone(okResult, durationMs, full.toString());
            } catch (Throwable t) {
                diag("router: listener ERROR: " + t);
            }
        }
    }

    /** The local entry the last local attempt served from. */
    private volatile ModelEntry lastLocalEntry = null;

    private static List<String[]> effectiveHistory(String userText,
                                                   List<String[]> history) {
        if (history != null) return history;
        List<String[]> out = new ArrayList<String[]>();
        out.add(new String[]{"user", userText == null ? "" : userText});
        return out;
    }

    private static long estimateTokens(String userText,
                                       List<String[]> history) {
        long chars = userText == null ? 0 : userText.length();
        if (history != null) {
            for (String[] m : history) {
                if (m != null && m.length >= 2 && m[1] != null) {
                    chars += m[1].length();
                }
            }
        }
        return Math.max(1L, chars / 4L);
    }

    private static String warmProviderId(Context ctx,
                                         List<Candidate> candidates) {
        String serving = RouterSettings.servingId(ctx);
        if (serving == null || serving.isEmpty()) return "";
        for (Candidate c : candidates) {
            if (serving.equals(c.record.id)) return serving;
        }
        return "";
    }

    private static int firstTokenNoticeMs() {
        try {
            String json = Core.nativeRouterConfigJson();
            if (json == null || json.isEmpty()) {
                return FALLBACK_FIRST_TOKEN_NOTICE_MS;
            }
            JSONObject o = new JSONObject(json);
            int v = o.optInt(CONFIG_FIRST_TOKEN_NOTICE_MS, 0);
            return v > 0 ? v : FALLBACK_FIRST_TOKEN_NOTICE_MS;
        } catch (Exception e) {
            diag("router: config parse failed ("
                + e.getClass().getSimpleName()
                + "), using the fallback notice threshold");
            return FALLBACK_FIRST_TOKEN_NOTICE_MS;
        }
    }

    private static void firePulses(JSONObject decision) {
        try {
            JSONArray pulses = decision.optJSONArray("pulses");
            if (pulses == null) return;
            for (int i = 0; i < pulses.length(); i++) {
                String pulse = pulses.optString(i, "");
                if (pulse != null && !pulse.isEmpty()) {
                    try { Core.nativePulse(pulse); } catch (Throwable ignored) {}
                }
            }
        } catch (Throwable ignored) {}
    }

    private static JSONObject report(long handle, AttemptResult result) {
        try {
            JSONObject outcome = new JSONObject();
            outcome.put("ok", result.ok);
            outcome.put("code", result.code == null ? "" : result.code);
            outcome.put("message",
                result.message == null ? "" : result.message);
            outcome.put("gotFirstToken", result.gotFirstToken);
            outcome.put("firstTokenMs", result.firstTokenMs);
            String json = Core.nativeRouterReport(handle, outcome.toString());
            if (json == null || json.isEmpty()) return null;
            return new JSONObject(json);
        } catch (Exception e) {
            diag("router: report failed ("
                + e.getClass().getSimpleName() + ")");
            return null;
        }
    }

    private static void sleepQuietly(long ms) {
        if (ms <= 0) return;
        try {
            Thread.sleep(ms);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    // ----------------------------------------------------------
    // Attempts
    // ----------------------------------------------------------

    /**
     * One remote attempt: generates on this thread (the provider
     * spawns its own thread; a latch waits for its onDone) while
     * a notice thread writes one diag line when no first piece
     * has arrived inside the configured notice threshold. The
     * attempt itself is never cancelled by a clock (David's
     * ruling, 2026-12-22): it waits for its first token as
     * long as it takes, and door switching happens on
     * provider errors and on the user's stop. Pieces forward
     * to the listener as they arrive. A settle guard keeps a
     * late provider callback from reporting twice.
     */
    private AttemptResult runRemoteAttempt(
            Context ctx, ProviderStore.Record rec, String modelId,
            List<String[]> history, ChatEngine.ExecListener l,
            StringBuilder full, int firstTokenNoticeMs,
            String thinkingLevel, String thinkingCustomLevels) {
        final RemoteProvider provider =
            new RemoteProvider(ctx, rec, modelId);
        provider.thinkingStoredLevel = thinkingLevel;
        provider.thinkingCustomLevelsJson =
            thinkingCustomLevels == null ? "" : thinkingCustomLevels;
        final CountDownLatch latch = new CountDownLatch(1);
        final AtomicBoolean providerDone = new AtomicBoolean(false);
        final AtomicBoolean attemptActive = new AtomicBoolean(true);
        final AtomicBoolean settledLatch = new AtomicBoolean(false);
        final AtomicBoolean providerOk = new AtomicBoolean(false);
        final AtomicInteger pieceCount = new AtomicInteger(0);
        final AtomicLong firstPieceMs = new AtomicLong(0);
        final long attemptStartNs = System.nanoTime();

        Thread notice = new Thread(() -> {
            sleepQuietly(firstTokenNoticeMs);
            if (pieceCount.get() == 0 && !providerDone.get()) {
                diag("router: " + rec.name
                    + " has not answered after "
                    + firstTokenNoticeMs
                    + " ms; still waiting for its first token");
            }
        });
        notice.setDaemon(true);
        notice.start();

        Provider.GenListener genListener = new Provider.GenListener() {
            @Override
            public void onPiece(String piece) {
                if (!attemptActive.get()) return;
                if (piece == null || piece.isEmpty()) return;
                int n = pieceCount.incrementAndGet();
                if (n == 1) {
                    firstPieceMs.set(
                        (System.nanoTime() - attemptStartNs) / 1_000_000L);
                }
                full.append(piece);
                if (l != null) {
                    try { l.onPiece(piece); } catch (Throwable ignored) {}
                }
            }

            @Override
            public void onDone(boolean ok) {
                providerOk.set(ok);
                providerDone.set(true);
                if (settledLatch.compareAndSet(false, true)) {
                    latch.countDown();
                }
            }
        };
        try {
            provider.generate(history, genListener);
            latch.await();
        } catch (Throwable t) {
            diag("router: remote attempt failed (" + t + ")");
        }
        attemptActive.set(false);

        AttemptResult result = new AttemptResult();
        long measuredFirst = firstPieceMs.get();
        if (providerOk.get()) {
            result.ok = true;
            result.code = "";
            result.message = "";
            result.gotFirstToken = true;
            result.firstTokenMs = measuredFirst;
        } else {
            result.ok = false;
            String code = provider.lastErrorCode();
            String message = provider.lastErrorMessage();
            result.code = code == null ? "" : code;
            result.message = FailureText.causeOrFallback(
                result.code, message,
                (rec.name == null || rec.name.isEmpty()
                    ? "The provider" : rec.name)
                    + " (" + modelId + ")");
            result.gotFirstToken = pieceCount.get() > 0;
            result.firstTokenMs = measuredFirst;
        }
        return result;
    }

    /**
     * The local fallback attempt: loads the downloaded on-device
     * model, generates with pieces streaming to the listener (no
     * notice thread: the local model is ours), and releases the
     * provider before the outcome is reported, so it is always
     * released by the time the turn ends.
     */
    private AttemptResult runLocalAttempt(
            Context ctx, List<String[]> history,
            ChatEngine.ExecListener l, StringBuilder full) {
        lastLocalEntry = null;
        AttemptResult result = new AttemptResult();
        ModelEntry entry = firstDownloadedLocal(ctx);
        if (entry == null) {
            result.code = CODE_LOCAL_FAILED;
            result.message = MSG_NO_LOCAL_MODEL;
            return result;
        }
        final LocalProvider local = new LocalProvider(entry,
            LocalProvider.modelPathFor(ctx.getFilesDir(), entry),
            new File(ctx.getFilesDir(), ChatEngine.DIAG_FILE_NAME)
                .getAbsolutePath());

        final CountDownLatch loadLatch = new CountDownLatch(1);
        final AtomicBoolean loadOk = new AtomicBoolean(false);
        try {
            local.load(ok -> {
                loadOk.set(ok);
                loadLatch.countDown();
            });
            loadLatch.await();
        } catch (Throwable t) {
            diag("router: local load failed (" + t + ")");
        }
        if (!loadOk.get()) {
            try { local.release(); } catch (Throwable ignored) {}
            result.code = CODE_LOCAL_FAILED;
            result.message = MSG_LOCAL_LOAD_FAILED;
            return result;
        }

        final CountDownLatch genLatch = new CountDownLatch(1);
        final AtomicBoolean genOk = new AtomicBoolean(false);
        final AtomicBoolean genSettled = new AtomicBoolean(false);
        final AtomicInteger pieceCount = new AtomicInteger(0);
        final AtomicLong firstPieceMs = new AtomicLong(0);
        final long genStartNs = System.nanoTime();
        try {
            local.generate(history, new Provider.GenListener() {
                @Override
                public void onPiece(String piece) {
                    if (piece == null || piece.isEmpty()) return;
                    int n = pieceCount.incrementAndGet();
                    if (n == 1) {
                        firstPieceMs.set((System.nanoTime() - genStartNs)
                            / 1_000_000L);
                    }
                    full.append(piece);
                    if (l != null) {
                        try { l.onPiece(piece); } catch (Throwable ignored) {}
                    }
                }

                @Override
                public void onDone(boolean ok) {
                    genOk.set(ok);
                    if (genSettled.compareAndSet(false, true)) {
                        genLatch.countDown();
                    }
                }
            });
            genLatch.await();
        } catch (Throwable t) {
            diag("router: local generate failed (" + t + ")");
        }
        try { local.release(); } catch (Throwable ignored) {}

        if (genOk.get()) {
            lastLocalEntry = entry;
            result.ok = true;
            result.code = "";
            result.message = "";
            result.gotFirstToken = pieceCount.get() > 0;
            result.firstTokenMs = firstPieceMs.get();
        } else {
            result.code = CODE_LOCAL_FAILED;
            String localCause = local.lastErrorMessage();
            result.message = localCause == null || localCause.isEmpty()
                ? MSG_LOCAL_GENERATE_FAILED : localCause;
            result.gotFirstToken = pieceCount.get() > 0;
            result.firstTokenMs = firstPieceMs.get();
        }
        return result;
    }

    /**
     * The local entry the router falls back to: the catalog's
     * current entry when it is downloaded, else the first
     * downloaded entry. Null when no local model is downloaded.
     */
    private static ModelEntry firstDownloadedLocal(Context ctx) {
        try {
            List<ModelEntry> models = ModelCatalog.load(ctx);
            ModelEntry current = ModelCatalog.currentEntry(ctx, models);
            if (current != null && !current.isRemote()
                    && ModelCatalog.isDownloaded(ctx, current)) {
                return current;
            }
            for (ModelEntry e : models) {
                if (e != null && !e.isRemote()
                        && ModelCatalog.isDownloaded(ctx, e)) {
                    return e;
                }
            }
        } catch (Throwable t) {
            diag("router: local model lookup failed (" + t + ")");
        }
        return null;
    }
}
