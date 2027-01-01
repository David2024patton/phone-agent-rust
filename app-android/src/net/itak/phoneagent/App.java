package net.itak.phoneagent;

import android.app.Activity;
import android.app.Application;
import android.content.Context;
import android.os.Bundle;

/**
 * The composition root. The Application owns the one ChatEngine,
 * so the loaded model session survives activity navigation: the
 * engine is built lazily here and is never freed when an activity
 * is destroyed. Activities ask App for the engine and use it; they
 * do not build their own.
 */
public class App extends Application {
    private ChatEngine engine;

    /** Live agent runners by thread id: one per thread, so a
     *  run survives its chat screen being left and rejoined. */
    private static final java.util.Map<String, AgentRunner> RUNNERS =
        new java.util.HashMap<String, AgentRunner>();

    /** Live conversation screens by thread id (0.36.135):
     *  the room return asks whether the remembered
     *  conversation's screen is still alive in the task
     *  and still the one the user last stood in, so it can
     *  be brought forward untouched instead of reopened.
     *  Mirrors the runner registry above. */
    private static final java.util.Map<String, MainActivity> CONVERSATIONS =
        new java.util.HashMap<String, MainActivity>();
    private static MainActivity frontConversation;

    @Override
    public void onCreate() {
        super.onCreate();
        Core.setup(this);
        PrivilegedControl.registerAppContext(this);
        // Auto-start the privilege bridge at launch
        // (David's rule, 2026-12-26): no tap, a tiny
        // check verifies it is on. Guarded so a bridge
        // failure never blocks the app starting.
        try {
            Alpha83PrivilegeAutoStart.onAppLaunch(this);
        } catch (Throwable t) {
            Core.nativeDiag("privilege bridge: launch auto "
                + "start failed: "
                + t.getClass().getSimpleName());
        }
        // The recovery watchers (0.36.127): a network
        // change or the slow recheck re-runs the raise
        // decision on its own, so a bridge that went
        // down while the phone sat idle comes back
        // with no tap. Guarded like the launch entry.
        try {
            Alpha83PrivilegeAutoStart.watchNetwork(this);
            Alpha83PrivilegeAutoStart.armSlowRecheck(this);
        } catch (Throwable ignored) {}
        // Open the memory store (Phase 9) right after setup,
        // guarded so a key or store failure never blocks the
        // app starting: memory is simply unavailable then.
        try {
            MemoryKey.open(this);
        } catch (Throwable t) {
            Core.nativeDiag("memory: store open at app start "
                + "failed: " + t.getClass().getSimpleName());
        }
        // Open the playbooks catalog (Phase 10) right after
        // memory, guarded the same way: a catalog failure
        // never blocks the app starting, playbooks are
        // simply unavailable then.
        try {
            SkillsKey.open(this);
        } catch (Throwable t) {
            Core.nativeDiag("skills: open at app start failed: "
                + t.getClass().getSimpleName());
        }
        // Provision the documents module's OCR models
        // (Phase: documents) in the background: models
        // the harness needs download themselves after
        // install, no switch, no user action. Guarded
        // like the opens above: a failure never blocks
        // the app starting, and the first document that
        // needs OCR retries quietly.
        try {
            OcrModels.ensureAsync(this);
        } catch (Throwable t) {
            Core.nativeDiag("documents: OCR model provisioning "
                + "at app start failed: "
                + t.getClass().getSimpleName());
        }
        // Provision the signed-in GitHub token into the
        // local toolchain files (NG29), guarded like the
        // opens above: a provisioning failure never blocks
        // the app starting, and the next sign-in state
        // change retries it.
        try {
            GithubProvisioning.syncAsync(this);
        } catch (Throwable t) {
            Core.nativeDiag("github provision: start at app start "
                + "failed: " + t.getClass().getSimpleName());
        }
        // Self-heal the Linux environment (0.36.140):
        // relink, re-patch, and reinstall packages whose
        // files are gone, on a background thread. Guarded
        // like the provisions above: a repair failure
        // never blocks the app starting, and the next
        // start retries it.
        try {
            LinuxEnv.repairAsync(this);
        } catch (Throwable t) {
            Core.nativeDiag("linux env: repair start at app start "
                + "failed: " + t.getClass().getSimpleName());
        }
        // Drive the shell-tier deploy (0.36.143): keep
        // the deployed copy of the environment under
        // /data/local/tmp current with the app prefix,
        // auth synced, through the privilege bridge.
        // The drive defers itself when the bridge is
        // not up yet (the auto raise below fires at
        // this same start) and the environment screen
        // can drive it again by hand. Guarded like the
        // repair above.
        try {
            ShellTierDeploy.ensureAsync(this, null);
        } catch (Throwable t) {
            Core.nativeDiag("shell tier deploy: start at app "
                + "start failed: " + t.getClass().getSimpleName());
        }
        // Auto-start the privilege bridge (0.36.60,
        // David's order of 2026-12-26: the start is
        // auto triggered when Alpha83 starts, with a
        // tiny check to verify it is on). Guarded like
        // the opens above: the launch entry runs on
        // its own thread and a failed raise is a
        // recorded state, never a blocked start.
        try {
            Alpha83PrivilegeAutoStart.onAppLaunch(this);
        } catch (Throwable t) {
            Core.nativeDiag("privilege bridge: launch entry "
                + "failed: " + t.getClass().getSimpleName());
        }
        CatalogStore.refreshIfStale(this);
        RunStore.sweepInterrupted(this);
        // Track the activity in front inside this app so the
        // perception tools can copy its window for a self
        // screenshot (Phase 8).
        registerActivityLifecycleCallbacks(
            new ActivityLifecycleCallbacks() {
                @Override
                public void onActivityResumed(Activity activity) {
                    CurrentActivity.set(activity);
                    // The privilege launch notice
                    // (0.36.60): when the auto-start
                    // check failed and no screen was in
                    // front when it landed, the popup is
                    // offered to the first screen that
                    // comes forward. When the check
                    // passed, nothing is pending and
                    // nothing shows.
                    try {
                        PrivilegeLaunchNotice.maybeShow(activity);
                    } catch (Throwable ignored) {}
                }

                @Override
                public void onActivityPaused(Activity activity) {
                    CurrentActivity.clear(activity);
                }

                @Override
                public void onActivityCreated(Activity activity,
                                              Bundle state) {}

                @Override
                public void onActivityStarted(Activity activity) {}

                @Override
                public void onActivityStopped(Activity activity) {}

                @Override
                public void onActivitySaveInstanceState(
                        Activity activity, Bundle state) {}

                @Override
                public void onActivityDestroyed(Activity activity) {}
            });
    }

    /** The live runner for a thread, or null when none runs there. */
    public static synchronized AgentRunner agentRunnerFor(String threadId) {
        if (threadId == null) return null;
        return RUNNERS.get(threadId);
    }

    public static synchronized void registerAgentRunner(String threadId,
                                                        AgentRunner runner) {
        if (threadId == null || threadId.isEmpty() || runner == null) return;
        RUNNERS.put(threadId, runner);
    }

    /** Removes the runner only when it is still the registered one. */
    public static synchronized void clearAgentRunner(String threadId,
                                                     AgentRunner runner) {
        if (threadId == null) return;
        if (RUNNERS.get(threadId) == runner) RUNNERS.remove(threadId);
    }

    /** The live conversation screen for a thread, or null
     *  when none is alive in this process. */
    public static synchronized MainActivity conversationFor(String threadId) {
        if (threadId == null) return null;
        return CONVERSATIONS.get(threadId);
    }

    public static synchronized void registerConversation(String threadId,
                                                         MainActivity act) {
        if (threadId == null || threadId.isEmpty() || act == null) return;
        CONVERSATIONS.put(threadId, act);
    }

    /** Removes the screen only when it is still the
     *  registered one, and forgets it as the front
     *  conversation when it was. */
    public static synchronized void clearConversation(String threadId,
                                                      MainActivity act) {
        if (threadId == null) return;
        if (CONVERSATIONS.get(threadId) == act) {
            CONVERSATIONS.remove(threadId);
        }
        if (frontConversation == act) frontConversation = null;
    }

    /** Marks a conversation screen as the one the user
     *  last stood in (its onResume). */
    public static synchronized void noteConversationResumed(
            MainActivity act) {
        if (act != null) frontConversation = act;
    }

    /** The conversation screen the user last stood in, or
     *  null when none has been in front in this process. */
    public static synchronized MainActivity frontConversation() {
        return frontConversation;
    }

    public static App get(Context ctx) {
        return (App) ctx.getApplicationContext();
    }

    /** The one shared engine, built on first use. */
    public synchronized ChatEngine engine() {
        if (engine == null) engine = new ChatEngine();
        return engine;
    }
}
