package net.itak.phoneagent;

import android.content.Context;

import java.util.List;

/**
 * The one resolution path for per-chat model scope. A thread
 * carries a model override as a (providerId, modelId) pair in
 * ChatStore.ThreadData: the override is set when providerId is
 * non-empty, and both empty clears it. The pair names a pick
 * exactly the way the model picker already names one:
 *
 * - Remote pick: providerId is the ProviderStore record id and
 *   modelId is the model id inside that provider (the same pair
 *   ProviderStore.setActivePinned stores for a global pick, and
 *   the same pair ModelCatalog.remoteEntry rebuilds an entry
 *   from).
 * - On-device pick: providerId is LOCAL_PROVIDER_ID and modelId
 *   is the entry file name, because the file name is the identity
 *   the picker already keys a local pick by (current check,
 *   recents, favourites). No second local scheme is invented.
 *
 * Every surface that needs the model a chat actually runs asks
 * here: the effective pick is the thread override when one is
 * set, else the global active selection. Failures (a provider
 * record that is gone, a local file that left the catalog) log
 * through the diag channel in plain words and fall back to the
 * global selection, never to a crash or a blank model.
 */
public final class ModelScope {
    private ModelScope() {}

    /** Provider id naming the on-device engine in an override
     *  pair. A local ModelEntry carries an empty providerId (the
     *  on-device engine has no ProviderStore record), so an
     *  override needs this named value to be non-empty, which is
     *  what marks the override as set. */
    public static final String LOCAL_PROVIDER_ID = "local";

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    /** True when the thread carries a per-chat model override. */
    public static boolean hasOverride(ChatStore.ThreadData t) {
        return t != null && t.providerId != null
            && !t.providerId.isEmpty();
    }

    /** The override provider id for a picked entry. */
    public static String providerIdFor(ModelEntry e) {
        if (e == null) return "";
        return e.isRemote() ? e.providerId : LOCAL_PROVIDER_ID;
    }

    /** The override model id for a picked entry: the remote
     *  model id for a remote pick, the file name for a local one. */
    public static String modelIdFor(ModelEntry e) {
        if (e == null) return "";
        return e.isRemote() ? e.remoteModelId
            : (e.fileName == null ? "" : e.fileName);
    }

    /**
     * The entry a thread override names, rebuilt through the
     * same entry shapes the picker produces: a remote entry from
     * ModelCatalog.remoteEntry over its provider record, a local
     * entry found by file name in the catalog list. Null when
     * there is no override, and null with a diagnostic when the
     * override names something that is gone.
     */
    public static ModelEntry entryFor(Context ctx,
                                      ChatStore.ThreadData t,
                                      List<ModelEntry> models) {
        if (!hasOverride(t)) return null;
        String modelId = t.modelId == null ? "" : t.modelId;
        if (LOCAL_PROVIDER_ID.equals(t.providerId)) {
            List<ModelEntry> list = models != null
                ? models : ModelCatalog.load(ctx);
            for (ModelEntry e : list) {
                if (e != null && !e.isRemote()
                        && modelId.equals(e.fileName)) {
                    return e;
                }
            }
            diag("model scope: per-chat local model " + modelId
                + " is not in the catalog, using the global model");
            return null;
        }
        ProviderStore.Record rec = ProviderStore.get(ctx, t.providerId);
        if (rec == null) {
            diag("model scope: per-chat provider " + t.providerId
                + " is gone, using the global model");
            return null;
        }
        if (modelId.isEmpty()) {
            diag("model scope: per-chat override for provider "
                + t.providerId + " names no model, using the"
                + " global model");
            return null;
        }
        return ModelCatalog.remoteEntry(ctx, rec, modelId);
    }

    /**
     * The global active selection as an entry, built from the
     * stores the picker already writes: the ProviderStore active
     * pair when a provider is active (falling back to the
     * record default model when no active model is stored),
     * else the saved local selection. Null when neither store
     * names a model synchronously (a remote selection whose
     * model must be fetched), so callers can run their existing
     * restore flow for that case.
     */
    public static ModelEntry globalEntry(Context ctx,
                                         List<ModelEntry> models) {
        String activeId = ProviderStore.activeId(ctx);
        if (activeId != null && !activeId.isEmpty()) {
            ProviderStore.Record rec = ProviderStore.get(ctx, activeId);
            if (rec == null) {
                diag("model scope: active provider " + activeId
                    + " is gone, using the local selection");
            } else {
                String modelId = ProviderStore.activeModel(ctx);
                if (modelId == null || modelId.isEmpty()) {
                    modelId = rec.defaultModel == null
                        ? "" : rec.defaultModel;
                }
                if (!modelId.isEmpty()) {
                    return ModelCatalog.remoteEntry(ctx, rec, modelId);
                }
                return null;
            }
        }
        List<ModelEntry> list = models != null
            ? models : ModelCatalog.load(ctx);
        return ModelCatalog.currentEntry(ctx, list);
    }

    /**
     * The home header entry (0.36.122): the global active
     * selection, resolved through globalEntry exactly the way
     * the chat header's restore path resolves it, so the home
     * pill and the chat pill can never name different models.
     * When the global selection cannot be built synchronously
     * (no selection stored, or a remote selection whose model
     * must be fetched), the recorded home fallback stands: the
     * first downloaded local model, or null when none is on
     * the phone. The resolution source is counted through the
     * Beacon pulse (event name only, never a model name) and
     * written to the diag channel in plain words.
     */
    public static ModelEntry homeEntry(Context ctx,
                                       List<ModelEntry> models) {
        List<ModelEntry> list = models != null
            ? models : ModelCatalog.load(ctx);
        ModelEntry fallback = null;
        for (ModelEntry e : list) {
            if (e != null && ModelCatalog.isDownloaded(ctx, e)) {
                fallback = e;
                break;
            }
        }
        ModelEntry resolved = resolveHome(globalEntry(ctx, list),
            fallback);
        try {
            Core.nativePulse(resolved == null
                ? "home_model_none"
                : resolved.isRemote()
                    ? "home_model_remote" : "home_model_local");
        } catch (Throwable ignored) {}
        if (resolved != null && resolved.isRemote()) {
            diag("model scope: home header resolved the active"
                + " remote selection");
        }
        return resolved;
    }

    /**
     * The pure home resolution seam: the global entry when one
     * resolved, else the recorded fallback (the first
     * downloaded local model), else null. Kept free of Android
     * state so the seam can be exercised directly in tests.
     */
    public static ModelEntry resolveHome(ModelEntry globalEntry,
                                         ModelEntry fallback) {
        return globalEntry != null ? globalEntry : fallback;
    }

    /**
     * The effective pick for a chat: the thread override entry
     * when the thread sets one and it still resolves, else the
     * given global entry. This is the single resolution the chat
     * turn code, the header, and the picker all share.
     */
    public static ModelEntry resolve(Context ctx,
                                     ChatStore.ThreadData t,
                                     ModelEntry globalEntry,
                                     List<ModelEntry> models) {
        if (!hasOverride(t)) return globalEntry;
        ModelEntry e = entryFor(ctx, t, models);
        return e != null ? e : globalEntry;
    }
}
