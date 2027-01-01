package net.itak.phoneagent;

import android.content.Context;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;

import org.json.JSONArray;
import org.json.JSONObject;

import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * The run layer for agent turns (Phase 5): one live runner per
 * thread, held by App. It appends the user message, builds the
 * nativeAgentBegin JSON, and hands the session's actions to
 * AgentDriver, which drives them step by step. Pause, resume,
 * stop, and plan approval are commands into the session; their
 * answers are routed to the driver through the park fields
 * below. All callbacks fire on the UI thread; the driver hops
 * threads itself. Persistence of the run itself is RunStore;
 * the thread's messages go through ChatStore, exactly the
 * ChatRunner pattern.
 */
public class AgentRunner {

    /** Fallback mirror of the pa-config setting
     *  assumed_window_unknown_tokens (8192): the window
     *  assumed for a remote entry whose catalog window is
     *  unknown. The setting is the source of truth and is
     *  read through the agent config JSON; this constant
     *  only stands in when that read fails. The assumption
     *  is logged every time it is used. */
    public static final int ASSUMED_WINDOW_UNKNOWN = 8192;

    public static final String MODE_ACT = "act";
    public static final String MODE_PLAN = "plan";

    public static final String STATE_RUNNING = "running";
    public static final String STATE_PAUSING = "pausing";
    public static final String STATE_PAUSED = "paused";
    public static final String STATE_WAITING = "waiting_approval";
    public static final String STATE_STOPPING = "stopping";
    public static final String STATE_DONE = "done";
    public static final String STATE_FAILED = "failed";
    public static final String STATE_STOPPED = "stopped";

    static final int PARK_NONE = 0;
    static final int PARK_LOOP_PAUSE = 1;
    static final int PARK_SESSION_PAUSED = 2;
    static final int PARK_APPROVAL = 3;
    static final int PARK_TOOL_APPROVAL = 4;

    public static final class Options {
        public String mode = MODE_ACT;
        public boolean planAutoApproved = false;
        public boolean dualPlanning = false;
        public ModelEntry planningEntry;
        public ModelEntry executionEntry;
    }

    public interface Callbacks {
        void onRunState(String state, int step);
        /** The full streaming step text so far. */
        void onLiveText(String fullTextSoFar);
        void onToolEvent(JSONObject event);
        void onPlanReady(JSONArray planArray, String planText);
        /** A tool ask is parked (await_tool_approval): the UI
         *  shows ApprovalPrompt for the action and answers
         *  through answerToolAsk with a decision word. Default
         *  is a no-op, so a surface that does not show tool
         *  asks is untouched; an unanswered ask stays parked,
         *  never allowed. */
        default void onToolAsk(JSONObject action) {}
        /** A post-answer nudge retracted the streamed
         *  draft (NG18, 0.36.35): the shell pulls the
         *  draft bubble back before the corrected answer
         *  streams. Default is a no-op, so a surface that
         *  does not stream drafts is untouched. */
        default void onDraftDiscarded() {}
        /** The live speed pill's label (0.36.144), from the
         *  door's real reported counts over the current
         *  step's elapsed time. Fires only when a rate was
         *  computable from real counts. Default is a
         *  no-op. */
        default void onSpeedPill(String label) {}
        /** The tool calls assembled so far in the current
         *  step (0.36.144), for the live write card.
         *  Default is a no-op. */
        default void onLiveToolCalls(String toolCallsJson) {}
        void onRunFinished(JSONObject recordSummary);
        void onRunFailed(String className, String message);
    }

    final Context ctx;
    final ChatEngine engine;
    final Callbacks cb;
    final Handler ui = new Handler(Looper.getMainLooper());
    final Object lock = new Object();

    ChatStore.ThreadData thread;
    Options options;
    JSONObject record;
    String recordId = "";
    long handle = 0;
    long startedMs = 0;
    String lastUserText = "";
    JSONArray lastMessages = new JSONArray();
    int compactionAttempts = 0;
    /** The overflow notice riding the current compact
     *  action (NG13), held between doCompact and
     *  afterCompaction so it lands on the run's
     *  compaction record. Empty when none rode. */
    String pendingCompactionNotice = "";

    /** True when this run's user message mentions GitHub: the
     *  begin JSON then carries the GitHub family and token, and
     *  the driver offers the GitHub tool definitions on its
     *  model steps. Set in buildBeginJson from lastUserText. */
    volatile boolean githubActive = false;
    private String githubToolsCache = null;
    private boolean githubToolsTried = false;

    /** One forge family's run state, the GitHub pattern
     *  generalized: an active flag set from the last user
     *  message's keywords, a tools JSON cache fetched once,
     *  the family name used for the begin JSON keys, and the
     *  config key carrying its token estimate. */
    static final class FamilyState {
        final String name;
        final String estimateKey;
        volatile boolean active = false;
        String cache = null;
        boolean tried = false;

        FamilyState(String name, String estimateKey) {
            this.name = name;
            this.estimateKey = estimateKey;
        }

        void reset() {
            cache = null;
            tried = false;
        }
    }

    final FamilyState gitlabFam = new FamilyState("gitlab",
        "gitlab_family_token_estimate");
    final FamilyState forgejoFam = new FamilyState("forgejo",
        "forgejo_family_token_estimate");
    final FamilyState bitbucketFam = new FamilyState("bitbucket",
        "bitbucket_family_token_estimate");
    final FamilyState azureFam = new FamilyState("azure",
        "azuredevops_family_token_estimate");
    final FamilyState sourcehutFam = new FamilyState("sourcehut",
        "sourcehut_family_token_estimate");

    /** The chat tools family (Phase 6): the on-device and web
     *  talents (time, calculation, drafts, alarms, reminders,
     *  location, page reads, search) the ToolHost and the core
     *  serve. Its FamilyState carries the begin JSON family
     *  name and its config estimate key; the tools flag itself
     *  is the plain "chat_tools" key, set in buildBeginJson. */
    final FamilyState chatFam = new FamilyState("chat_tools",
        "chat_family_token_estimate");
    volatile boolean chatActive = false;

    /** The perception family (Phase 8): the screen reading
     *  tools (current app, screen snapshot, screen capture)
     *  the ToolHost and the core serve. Its FamilyState
     *  carries the begin JSON family name and its config
     *  estimate key; the tools flag itself is the plain
     *  "perception_tools" key, set in buildBeginJson. */
    final FamilyState perceptionFam = new FamilyState("perception",
        "perception_family_token_estimate");
    volatile boolean perceptionActive = false;

    /** The actions family (Phase 8 part two): the hands tools (tap,
     *  scroll, swipe, typing, app launching) the ToolHost and
     *  the core serve. Its FamilyState carries the begin JSON
     *  family name and its config estimate key; the tools
     *  flag itself is the plain "action_tools" key, set in
     *  buildBeginJson. */
    final FamilyState actionsFam = new FamilyState("actions",
        "actions_family_token_estimate");
    volatile boolean actionsActive = false;

    /** The memory family (Phase 9): the remember, forget,
     *  memory list, scratchpad, and todo tools the core
     *  serves from the memory store. Its FamilyState carries
     *  the begin JSON family name and its config estimate
     *  key; the tools flag itself is the plain "memory_tools"
     *  key, set in buildBeginJson. */
    final FamilyState memoryFam = new FamilyState("memory",
        "memory_family_token_estimate");
    volatile boolean memoryActive = false;

    /** The skills family (Phase 10): the playbook tools the
     *  core serves from the skills catalog. Its FamilyState
     *  carries the begin JSON family name and its config
     *  estimate key; the tools flag itself is the plain
     *  "skills_tools" key, set in buildBeginJson. */
    final FamilyState skillsFam = new FamilyState("skills",
        "skills_family_token_estimate");
    volatile boolean skillsActive = false;

    /** The workspace family (0.36.0): the file and shell
     *  tools (Glob, Read, Write, Edit, Bash) the core serves
     *  from the app workspace folder. Its FamilyState
     *  carries the begin JSON family name and its config
     *  estimate key; the tools flag itself is the plain
     *  "workspace_tools" key, set in buildBeginJson. */
    private final FamilyState workspaceFam = new FamilyState("workspace",
        "workspace_family_token_estimate");
    volatile boolean workspaceActive = false;

    /** The settings tools family (NG32, 0.36.48): the
     *  find and change tools over the agent settings
     *  catalog. Its FamilyState carries the begin JSON
     *  family name and its config estimate key; the tools
     *  flag itself is the plain "settings_tools" key, set
     *  in buildBeginJson. */
    private final FamilyState settingsFam = new FamilyState("settings_tools",
        "settings_family_token_estimate");
    volatile boolean settingsActive = false;

    /** The browser family (KG20, 0.36.80): the fifteen
     *  browser tools over the offscreen WebView host the
     *  ToolHost and the core serve. Its FamilyState
     *  carries the begin JSON family name and its config
     *  estimate key; the tools flag itself is the plain
     *  "browser_tools" key, set in buildBeginJson. */
    private final FamilyState browserFam = new FamilyState("browser",
        "browser_family_token_estimate");
    volatile boolean browserActive = false;
    /** The MCP family (0.36.81, KG21): the tools of the
     *  MCP servers the user configured under Settings,
     *  Connected tools, discovered fresh by the core at
     *  run start. Its FamilyState carries the begin JSON
     *  family name and its config estimate key; the tools
     *  flag itself is the plain "mcp_tools" key, set in
     *  buildBeginJson. The family installs when the
     *  message names MCP or one of the configured
     *  servers, or when the active Pal's tool set names
     *  the family. */
    private final FamilyState mcpFam = new FamilyState("mcp",
        "mcp_family_token_estimate");
    volatile boolean mcpActive = false;
    /** The git tools family (KG22, 0.36.82): the ten
     *  local git tools over the workspace repository
     *  the core serves from pa-tools-git. Its
     *  FamilyState carries the begin JSON family name
     *  and its config estimate key; the tools flag
     *  itself is the plain "git_tools" key, set in
     *  buildBeginJson. */
    private final FamilyState gitFam = new FamilyState("git_tools",
        "git_family_token_estimate");
    volatile boolean gitActive = false;

    /** The shell tools family (KG22, 0.36.82): the
     *  shell family remainder (background jobs,
     *  packages, logcat, device owner shell, SDK
     *  install, env status, doctor) the core serves
     *  from pa-tools-shell. Its FamilyState carries
     *  the begin JSON family name and its config
     *  estimate key; the tools flag itself is the
     *  plain "shell_tools" key, set in
     *  buildBeginJson. */
    private final FamilyState shellFam = new FamilyState("shell_tools",
        "shell_family_token_estimate");
    volatile boolean shellActive = false;
    /** The transfer tools family (KG23, 0.36.83): FTP
     *  and SFTP sync, the FTP share server, and remote
     *  workspaces. Its FamilyState carries the begin
     *  JSON family name and its config estimate key; the
     *  tools flag itself is the plain "transfer_tools"
     *  key, set in buildBeginJson. */
    private final FamilyState transferFam = new FamilyState("transfer_tools",
        "transfer_family_token_estimate");
    volatile boolean transferActive = false;
    /** The envdiag family (KG25, 0.36.85): CodeGraph,
     *  the language server tool, plugins, doctor, and
     *  env_status. Its FamilyState carries the begin JSON
     *  family name "envdiag" and its config estimate key;
     *  the tools flag itself is the plain "envdiag_tools"
     *  key, set in buildBeginJson. */
    private final FamilyState envdiagFam = new FamilyState("envdiag",
        "envdiag_family_token_estimate");
    volatile boolean envdiagActive = false;
    /** The subagent family (KG26, 0.36.86): the task tool
     *  and its three control tools, served by the core
     *  from the child run records. Its FamilyState carries
     *  the begin JSON family name and its config estimate
     *  key; the tools flag itself is the plain
     *  "subagent_tools" key, set in buildBeginJson. */
    private final FamilyState subagentsFam = new FamilyState("subagents",
        "subagents_family_token_estimate");
    volatile boolean subagentsActive = false;

    /** The thread whose next begin should resume from its
     *  stored checkpoint (Phase 9): set by the resume seam
     *  (resumeNextForThread, called from the thread-open
     *  dialog's Resume button) and consumed exactly once by
     *  buildBeginJson when that thread's next run begins. */
    private static volatile String resumeThreadId = null;

    /** Ask that the next run begun on the given thread
     *  resume from its stored checkpoint. One shot: the
     *  flag is cleared when that thread's begin is built,
     *  whether or not a checkpoint is still held (the core
     *  answers honestly when none is). */
    public static void resumeNextForThread(String threadId) {
        if (threadId == null || threadId.isEmpty()) return;
        resumeThreadId = threadId;
    }

    /** True only while this run has armed the hands (see
     *  armHandsForRun). Run local, so the disarm in the
     *  settle path and the disarm in stop() pair with the
     *  arming exactly once between them. */
    private boolean handsArmed = false;

    /** The one ToolHost the core calls back into for intent
     *  tool work. Built and registered at construction and
     *  held here so the registration stays alive. */
    final ToolHost toolHost;

    private FamilyState[] forgeFamilies() {
        return new FamilyState[]{gitlabFam, forgejoFam,
            bitbucketFam, azureFam, sourcehutFam};
    }

    volatile boolean active = false;
    volatile boolean ended = false;
    volatile String state = STATE_RUNNING;
    volatile int step = 0;
    /** When the current step started, in wall clock millis,
     *  written by AgentDriver at each step start beside the
     *  record write. The run bar reads it to show how long
     *  the run has been on its current step. 0 before the
     *  first step. */
    volatile long stepStartedMs = 0;
    volatile boolean stepInFlight = false;
    volatile boolean thoughtSeen = false;

    // Park plumbing, all guarded by lock.
    int parkMode = PARK_NONE;
    boolean loopPauseRequested = false;
    boolean stopSettled = false;
    JSONObject injectedAction = null;
    /** The last action object whose prelude was applied,
     *  guarded by lock: see the guard in onActionPrelude. */
    private JSONObject preludeAppliedFor;

    public AgentRunner(Context ctx, ChatEngine engine, Callbacks cb) {
        this.ctx = ctx.getApplicationContext();
        this.engine = engine;
        this.cb = cb;
        toolHost = new ToolHost(this.ctx);
        try {
            // Contract (Phase 6, core lane): the core declares
            // nativeRegisterToolHost(Object) on Core; the core
            // calls back ToolHost.executeTool(name, argsJson)
            // for every intent tool a session runs.
            Core.nativeRegisterToolHost(toolHost);
        } catch (Throwable t) {
            Core.nativeDiag("agent run: tool host registration "
                + "failed: " + t.getClass().getSimpleName());
        }
    }

    public boolean isActive() { return active; }
    public String state() { return state; }
    public ChatStore.ThreadData thread() { return thread; }
    public String threadId() { return thread == null ? "" : thread.id; }

    // ---- Start -------------------------------------------------

    /**
     * Starts a run on the given thread (created through
     * ChatStore when null, the ChatRunner.send pattern). Returns
     * false, with a diagnostic, when this runner already has a
     * run or the engine is busy; nothing is appended then.
     */
    public boolean start(ChatStore.ThreadData threadOrNull, String userText,
                         Options o) {
        if (active) {
            Core.nativeDiag("agent run refused: a run is already active on this runner");
            return false;
        }
        if (engine == null || engine.isBusy()) {
            Core.nativeDiag("agent run refused: the engine is busy");
            return false;
        }
        options = o == null ? new Options() : o;
        thread = threadOrNull;
        if (thread == null) {
            ModelEntry eff = effectiveEntry();
            thread = ChatStore.create(eff != null ? eff.fileName : "");
            try {
                Pals.applyActive(ctx, thread);
            } catch (Throwable t) {
                Core.nativeDiag("pals: apply on new run thread skipped: "
                    + t.getClass().getSimpleName());
            }
        }
        // NG15 fix (proof drive, 0.36.31): the Context
        // sheet saves the task budget limits through its
        // own ChatStore load and save, so the in-memory
        // thread this start was handed (loaded when the
        // chat opened) can carry stale limit fields, and
        // the save below would clobber the sheet's values
        // back to stale ones. Refresh the three limit
        // fields from the stored thread before anything
        // reads or saves them, so the begin carries the
        // limits the user actually set.
        try {
            ChatStore.ThreadData stored =
                ChatStore.load(ctx, thread.id);
            if (stored != null) {
                thread.taskLimitTokens = stored.taskLimitTokens;
                thread.taskLimitCostUsd = stored.taskLimitCostUsd;
                thread.taskLimitMinutes = stored.taskLimitMinutes;
            }
        } catch (Throwable ignored) {}
        if (ChatStore.DEFAULT_TITLE.equals(thread.title)) {
            thread.title = ChatStore.titleFor(userText);
        }
        thread.messages.add(new ChatStore.Msg(
            ChatRunner.ROLE_USER, userText, System.currentTimeMillis()));
        ChatStore.save(ctx, thread);
        lastUserText = userText == null ? "" : userText;

        boolean code = RunStore.isCodeThread(ctx, thread.id);
        // The core holds the approvals rung; refresh the local
        // mirror before the begin JSON reads it, so the rung in
        // force for this run is the core's rung.
        UiSettings.refreshRungFromCore(ctx);
        // The chat's effective NG10 stored thinking level
        // rides the same road as the plain turn's, through
        // the same seam (ThinkingSupport): the Pal seed
        // where the thread carries one, else the thread's
        // pick, else the global. Runs apply the Pal seed
        // exactly as chats do; before NG10 this runner
        // ignored the Pal thinking word entirely.
        engine.thinkingLevel = ThinkingSupport.effectiveLevel(
            ctx, thread);
        engine.thinkingCustomLevels =
            ThinkingSupport.effectiveCustomLevelsJson(ctx, thread);
        startedMs = System.currentTimeMillis();
        recordId = RunStore.create(ctx, thread.id, code,
            options.mode == null ? MODE_ACT : options.mode);
        record = RunStore.freshRecord(recordId, thread.id, code,
            options.mode == null ? MODE_ACT : options.mode, startedMs);
        App.get(ctx).registerAgentRunner(thread.id, this);

        // Read the resume flag before buildBeginJson consumes
        // it: a resume begin links its new record back to the
        // interrupted record it continues.
        boolean resumeBegin = thread != null && thread.id != null
            && thread.id.equals(resumeThreadId);
        String beginJson = buildBeginJson(code);
        if (resumeBegin) stampResumedFrom();
        String beginOut;
        try {
            beginOut = Core.nativeAgentBegin(beginJson);
        } catch (Throwable t) {
            Core.nativeDiag("agent run: begin failed: " + t);
            failLocally("failure", "The agent session could not start.");
            return true;
        }
        JSONObject firstAction = null;
        try {
            JSONObject parsed = new JSONObject(beginOut);
            handle = parsed.optLong("handle", 0);
            firstAction = parsed.optJSONObject("action");
            if (firstAction == null) firstAction = parsed;
        } catch (Exception e) {
            Core.nativeDiag("agent run: begin answer did not parse");
            failLocally("failure", "The agent session could not start.");
            return true;
        }
        active = true;
        // Carried D run-level seam: the run is live from here,
        // so the hero emblem hears WORKING at run start. Every
        // settle path flows through endSessionOnce, which sets
        // IDLE, so the pair stays balanced exactly once per run.
        GenerationState.set(GenerationState.State.WORKING);
        Core.nativeDiag("agent run: generation state set to "
            + "WORKING at run start (run-level seam, carried D)");
        ended = false;
        handsArmed = false;
        stopSettled = false;
        injectedAction = null;
        parkMode = PARK_NONE;
        loopPauseRequested = false;
        thoughtSeen = false;
        compactionAttempts = 0;
        stepStartedMs = 0;
        startHeartbeatLoop();
        setState(STATE_RUNNING, 0);
        armHandsForRun();
        final JSONObject first = firstAction;
        Thread worker = new Thread(new Runnable() {
            @Override public void run() {
                new AgentDriver(AgentRunner.this).drive(first);
            }
        }, "agent-runner");
        worker.start();
        return true;
    }

    /** Links a resume run's record to the interrupted record
     *  it continues: the thread's newest interrupted record,
     *  other than the record just created. No interrupted
     *  record means no link is written; the resume seam in
     *  the core still decides whether a checkpoint exists. */
    private void stampResumedFrom() {
        try {
            JSONObject prev = RunStore.latestInterruptedForThread(
                ctx, thread.id, recordId);
            if (prev == null) return;
            String prevId = prev.optString("runId", "");
            if (prevId.isEmpty()) return;
            record.put("resumedFromRun", prevId);
            RunStore.update(ctx, record);
        } catch (Exception ignored) {}
    }

    private void failLocally(String cls, String msg) {
        if (msg == null || msg.trim().isEmpty()) {
            msg = FailureText.noReasonReported("The run");
        }
        Core.nativeDiag("agent run: "
            + FailureText.diagLine(msg));
        try {
            record.put("state", RunStore.STATE_FAILED);
            record.put("failClass", cls);
            record.put("failMessage", msg);
            record.put("endedMs", System.currentTimeMillis());
            record.put("durationMs",
                System.currentTimeMillis() - startedMs);
            RunStore.update(ctx, record);
        } catch (Exception ignored) {}
        if (thread != null) {
            thread.messages.add(new ChatStore.Msg(ChatRunner.ROLE_ASSISTANT,
                FailureText.storedFailure(
                    ChatRunner.FAILURE_PREFIX, msg),
                System.currentTimeMillis()));
            ChatStore.save(ctx, thread);
        }
        fireFailed(cls, msg);
    }

    // ---- Begin JSON ---------------------------------------------

    ModelEntry effectiveEntry() {
        if (options != null && options.executionEntry != null) {
            return options.executionEntry;
        }
        if (options != null && options.planningEntry != null) {
            return options.planningEntry;
        }
        return engine == null ? null : engine.current();
    }

    /** The folded summary message shape, mirrored from the
     *  core's compaction (core/07-agent-loop/src/compact.rs,
     *  summary_message): a system message whose content is
     *  this prefix plus the summary text. A thread's saved
     *  summary override rides in exactly this shape. */
    static final String SUMMARY_PREFIX =
        "[Summary of earlier conversation]\n";

    private List<String[]> buildHistoryPairs() {
        List<String[]> history = new ArrayList<String[]>();
        if (thread == null) return history;
        // The thread's context controls (Context sheet,
        // Context tab) shape the model-facing history on a
        // fresh begin only: a resume begin leaves the
        // messages exactly as built, because the checkpoint
        // the core restores is authoritative for that run.
        boolean resume = thread.id != null
            && thread.id.equals(resumeThreadId);
        if (thread.systemPrompt != null && !thread.systemPrompt.isEmpty()) {
            history.add(new String[]{"system", thread.systemPrompt});
        }
        if (!resume && thread.summaryOverride != null
                && !thread.summaryOverride.trim().isEmpty()) {
            // The saved summary rides where compaction puts
            // a folded summary: after the system messages,
            // ahead of the conversation, in the core's own
            // summary shape.
            history.add(new String[]{"system",
                SUMMARY_PREFIX + thread.summaryOverride});
        }
        for (ChatStore.Msg m : thread.messages) {
            if (!resume && thread.contextAfterMs > 0
                    && m.tsMs < thread.contextAfterMs) {
                continue;
            }
            // A mode switch divider (written by 0.36.131,
            // which 0.36.136 removed) is a stored thread
            // record, never a turn for the model: skipped,
            // like the plain chat history builder skips it.
            if (ChatStore.isModeSwitchDivider(m.role)) {
                continue;
            }
            String t = m.text == null ? "" : m.text;
            if (ChatRunner.ROLE_ASSISTANT.equals(m.role)
                    && t.endsWith(ChatRunner.FAILED_SUFFIX)) {
                t = t.substring(0, t.length() - ChatRunner.FAILED_SUFFIX.length());
            }
            history.add(new String[]{m.role, t});
        }
        return history;
    }

    /** The approval rung a run begins with: the active
     *  Pal's effective strictness when a Pal is active, else
     *  the ladder rung from UiSettings. Guarded: any failure
     *  reading the Pal falls back to the ladder rung. The
     *  rule the value carries is commented where buildBeginJson
     *  puts it. */
    private int approvalRungForRun() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal != null) return pal.effectiveStrictness;
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal strictness read "
                + "failed, using the ladder rung: "
                + t.getClass().getSimpleName());
        }
        return UiSettings.rung(ctx);
    }

    /** The active Pal's stored tool set string, or null
     *  when no Pal is active or the Pal carries none.
     *  Guarded like approvalRungForRun: any failure reads
     *  as no stamp, and the core then applies no
     *  restriction, exactly the pre-U1 behavior. */
    private String activePalToolSet() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal != null) return pal.toolSet;
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set read "
                + "failed, the begin carries no tool set: "
                + t.getClass().getSimpleName());
        }
        return null;
    }

    private String buildBeginJson(boolean code) {
        try {
            JSONObject o = new JSONObject();
            JSONArray msgs = new JSONArray();
            for (String[] pair : buildHistoryPairs()) {
                JSONObject m = new JSONObject();
                m.put("role", pair[0]);
                m.put("content", pair[1]);
                msgs.put(m);
            }
            o.put("messages", msgs);
            lastMessages = msgs;
            // Phase 9: the run's thread id (the memory tools'
            // source chat and the checkpoint key) and the
            // begin time (the checkpoint clock), plus the
            // one-shot resume ask when the resume seam set
            // it for this thread.
            o.put("thread_id", threadId());
            o.put("now_unix", System.currentTimeMillis() / 1000L);
            // Phase 10: the package of the app in front, when
            // the eyes know it, so the core can match
            // playbooks to the app the run is working in.
            PerceptionService svc = PerceptionService.instance();
            if (svc != null) {
                String fp = svc.foregroundPackage();
                if (fp != null && !fp.isEmpty()) {
                    o.put("foreground_package", fp);
                }
            }
            boolean resumeBegin = false;
            if (thread != null && thread.id != null
                    && thread.id.equals(resumeThreadId)) {
                o.put("resume_checkpoint", true);
                resumeThreadId = null;
                resumeBegin = true;
            }
            // NG15: the chat's task budget limits ride the
            // begin as the "task_limits" object when any of
            // them is set; all zero is budgets off, so
            // nothing is stamped and the core reads the run
            // exactly as before budgets existed.
            if (thread != null && (thread.taskLimitTokens > 0
                    || thread.taskLimitCostUsd > 0.0
                    || thread.taskLimitMinutes > 0)) {
                JSONObject limits = new JSONObject();
                limits.put("tokens", thread.taskLimitTokens);
                limits.put("cost_usd", thread.taskLimitCostUsd);
                limits.put("minutes", thread.taskLimitMinutes);
                o.put("task_limits", limits);
            }
            if (thread != null && thread.pins != null
                    && !thread.pins.trim().isEmpty()) {
                // The thread's pinned instructions ride the
                // begin as content under "pins"; the core
                // derives the charge from the text itself,
                // so no count is stated here.
                o.put("pins", thread.pins);
            }
            o.put("mode", options.mode == null ? MODE_ACT : options.mode);
            // NG18: a run on a non-Code thread is a Chat
            // turn. The chat's own search depth and image
            // frequency picks ride the begin when it has
            // them; an absent depth or frequency means the
            // core falls back to the global settings. The
            // image frequency rides resolved: the chat's
            // pick, or the global word when the chat is on
            // DEFAULT (no pick of its own).
            o.put("chat_turn", !code);
            if (thread != null) {
                if (thread.searchDepth != null
                        && !thread.searchDepth.isEmpty()) {
                    o.put("search_depth", thread.searchDepth);
                }
                String globalFrequency =
                    configString("chat_image_frequency");
                String perChat = thread.imageFrequency == null
                    ? "" : thread.imageFrequency;
                o.put("image_frequency", perChat.isEmpty()
                    ? globalFrequency : perChat);
                Core.nativeDiag("agent run: chat picks depth="
                    + (thread.searchDepth == null
                        || thread.searchDepth.isEmpty()
                        ? "global" : thread.searchDepth)
                    + " images="
                    + (perChat.isEmpty()
                        ? "global(" + globalFrequency + ")"
                        : perChat));
            }
            // The approval rung for this run is the active
            // Pal's effective strictness when a Pal is active,
            // else the ladder rung itself. Pals.load already
            // computes that effective value against the live
            // ladder with the floor rule and the Full access
            // carve-out: a Pal can raise the rung, never loosen
            // it past the ladder, and Full access needs the
            // ladder itself at Full access. Any failure reading
            // the Pal falls back to the ladder rung.
            o.put("approval_rung", approvalRungForRun());
            // U1: the active Pal's stored tool set rides
            // the begin so the core can intersect the
            // families this begin installs against it,
            // including any a resume reinstates on the
            // core's side from the checkpoint ledger. No
            // stamp when no Pal is active; the core reads
            // an absent stamp and "none" alike as no
            // restriction.
            String palToolSet = activePalToolSet();
            if (palToolSet != null) {
                o.put("pal_tool_set", palToolSet);
            }
            o.put("identity", "");
            ModelEntry eff = effectiveEntry();
            String date = new SimpleDateFormat("EEE, MMM d, yyyy",
                Locale.US).format(new Date());
            String env = date + " \u00B7 " + (code ? "Code" : "Assistant")
                + " \u00B7 " + Build.MODEL + " \u00B7 "
                + (eff == null ? "No model" : eff.title);
            if (code) {
                // The workspace snapshot line rides the
                // environment on Code runs, so the model is
                // told the workspace state the app already
                // knows instead of spending steps discovering
                // it. The line is charged against the existing
                // environment budget by the assembly, like the
                // other environment facts. Any snapshot failure
                // leaves env unchanged: it can never break a run.
                try {
                    String snapshot = Core.nativeWorkspaceSnapshotJson();
                    if (snapshot != null && !snapshot.isEmpty()) {
                        String line = new JSONObject(snapshot)
                            .optString("line", "");
                        if (line != null && !line.isEmpty()) {
                            env = env + " \u00B7 " + line;
                        }
                    }
                } catch (Throwable t) {
                    Core.nativeDiag("agent run: workspace snapshot "
                        + "line skipped: "
                        + t.getClass().getSimpleName());
                }
            }
            o.put("environment", env);
            // Standing content contract: the shell does not mint
            // standing content. The core's begin prep fills the
            // content parts (skills index, memory recall, playbook)
            // and the session derives their charges from the
            // content itself, so this JSON carries none of them.
            String lower = lastUserText == null ? ""
                : lastUserText.toLowerCase(Locale.US);
            githubActive = lower.contains("github");
            githubToolsCache = null;
            githubToolsTried = false;
            gitlabFam.active = lower.contains("gitlab");
            forgejoFam.active = lower.contains("forgejo")
                || lower.contains("gitea")
                || lower.contains("codeberg");
            bitbucketFam.active = lower.contains("bitbucket");
            azureFam.active = lower.contains("azure devops")
                || lower.contains("azure");
            sourcehutFam.active = lower.contains("sourcehut")
                || lower.contains("sr.ht");
            for (FamilyState st : forgeFamilies()) st.reset();
            chatFam.active = chatToolsWanted(lower);
            chatActive = chatFam.active;
            chatFam.reset();
            perceptionFam.active = perceptionWanted(lower);
            perceptionActive = perceptionFam.active;
            perceptionFam.reset();
            actionsFam.active = actionsWanted(lower);
            actionsActive = actionsFam.active;
            actionsFam.reset();
            memoryFam.active = memoryToolsWanted(lower);
            memoryActive = memoryFam.active;
            memoryFam.reset();
            skillsFam.active = skillsToolsWanted(lower);
            skillsActive = skillsFam.active;
            skillsFam.reset();
            workspaceFam.active = workspaceWanted(lower);
            workspaceActive = workspaceFam.active || palWantsWorkspace();
            workspaceFam.reset();
            settingsFam.active = settingsWanted(lower);
            settingsActive = settingsFam.active || palWantsSettingsTools();
            settingsFam.reset();
            browserFam.active = browserWanted(lower);
            browserActive = browserFam.active || palWantsBrowser();
            browserFam.reset();
            mcpFam.active = mcpWanted(lower);
            mcpActive = mcpFam.active || palWantsMcp();
            mcpFam.reset();
            gitFam.active = gitWanted(lower);
            gitActive = gitFam.active || palWantsGitTools();
            gitFam.reset();
            shellFam.active = shellWanted(lower);
            shellActive = shellFam.active || palWantsShellTools();
            shellFam.reset();
            transferFam.active = transferWanted(lower);
            transferActive = transferFam.active || palWantsTransferTools();
            transferFam.reset();
            envdiagFam.active = envdiagWanted(lower);
            envdiagActive = envdiagFam.active || palWantsEnvDiag();
            envdiagFam.reset();
            subagentsFam.active = subagentsWanted(lower);
            subagentsActive = subagentsFam.active || palWantsSubagents();
            subagentsFam.reset();
            if (resumeBegin) {
                // A resume begin also reinstates the families
                // the interrupted run already used, on top of
                // the keyword selection above, before the
                // begin JSON below is assembled from the flags.
                reinstateResumeFamilies();
            }
            // U1: the active Pal's tool set, when it names
            // a restricted set, caps every family flag
            // above (keyword picks, the Pal's own additive
            // picks, and resume reinstatements alike)
            // before the begin flags, the tool_families
            // charge entries, and the driver's offered
            // list are assembled from them below.
            applyPalToolSetRestriction();
            JSONArray families = new JSONArray();
            if (githubActive) {
                o.put("github_tools", true);
                // The token rides the begin JSON to the core
                // only; it is never logged and never shown.
                String ghToken = KeyVault.get(ctx,
                    GithubActivity.TOKEN_RECORD);
                if (ghToken != null && !ghToken.isEmpty()) {
                    o.put("github_token", ghToken);
                }
                JSONObject fam = new JSONObject();
                fam.put("name", "github");
                long estimate = githubFamilyEstimate();
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    // The config JSON carries no estimate in
                    // this build: charge 0 rather than invent
                    // a number, and say so in the diagnostics.
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: github family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            // The other forge families follow the GitHub
            // pattern exactly: tools flag, token from KeyVault
            // when one is stored (a family with no credential
            // still installs with no token, so its tools
            // answer the not-connected text), the plain extra
            // value the family needs, and a fam entry charged
            // from its config estimate.
            addFamily(o, families, gitlabFam,
                GitlabActivity.TOKEN_RECORD, "gitlab_token",
                "gitlab_base", GitlabActivity.savedBase(ctx));
            addFamily(o, families, forgejoFam,
                ForgejoActivity.TOKEN_RECORD, "forgejo_token",
                "forgejo_instance", ForgejoActivity.savedInstance(ctx));
            addFamily(o, families, bitbucketFam,
                BitbucketActivity.TOKEN_RECORD, "bitbucket_token",
                "bitbucket_email", ctx.getSharedPreferences(
                    BitbucketActivity.PREFS_FILE,
                    android.content.Context.MODE_PRIVATE)
                    .getString(BitbucketActivity.PREF_EMAIL, ""));
            addFamily(o, families, azureFam,
                AzureActivity.TOKEN_RECORD, "azure_token",
                "azure_org", ctx.getSharedPreferences(
                    AzureActivity.PREFS_FILE,
                    android.content.Context.MODE_PRIVATE)
                    .getString(AzureActivity.PREF_ORG, ""));
            addFamily(o, families, sourcehutFam,
                SourcehutActivity.TOKEN_RECORD, "sourcehut_token",
                null, null);
            if (chatActive) {
                // The chat family installs under its own flag
                // (not the "<family>_tools" addFamily shape):
                // the contract key is the plain "chat_tools".
                o.put("chat_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "chat_tools");
                long estimate = familyEstimate(chatFam.estimateKey);
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: chat family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (perceptionActive) {
                // The perception family installs under its
                // own flag, the chat family shape: the
                // contract key is the plain "perception_tools".
                o.put("perception_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "perception");
                long estimate = familyEstimate(
                    "perception_family_token_estimate");
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: perception family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (actionsActive) {
                // The actions family installs under its own
                // flag, the perception family shape: the
                // contract key is the plain "action_tools".
                o.put("action_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "actions");
                long estimate = familyEstimate(
                    "actions_family_token_estimate");
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: actions family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (memoryActive) {
                // The memory family installs under its own
                // flag, the chat family shape: the contract
                // key is the plain "memory_tools".
                o.put("memory_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "memory");
                long estimate = familyEstimate(
                    memoryFam.estimateKey);
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: memory family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (skillsActive) {
                // The skills family installs under its own
                // flag, the memory family shape: the contract
                // key is the plain "skills_tools".
                o.put("skills_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "skills");
                long estimate = familyEstimate(
                    skillsFam.estimateKey);
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: skills family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (workspaceActive) {
                // The workspace family installs under its
                // own flag, the chat family shape: the
                // contract key is the plain "workspace_tools".
                o.put("workspace_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "workspace");
                long estimate = familyEstimate(workspaceFam.estimateKey);
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: workspace family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (mcpActive) {
                // The MCP family installs under its own
                // flag, the chat family shape: the contract
                // key is the plain "mcp_tools". No credential
                // rides the begin: server headers and env
                // stay in the core's own store.
                o.put("mcp_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "mcp");
                long estimate = familyEstimate(
                    mcpFam.estimateKey);
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: mcp family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (settingsActive) {
                // The settings tools family installs under
                // its own flag, the chat family shape: the
                // contract key is the plain "settings_tools".
                o.put("settings_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "settings_tools");
                long estimate = familyEstimate(settingsFam.estimateKey);
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: settings tools family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (browserActive) {
                // The browser family installs under its
                // own flag, the workspace family shape:
                // the contract key is the plain
                // "browser_tools".
                o.put("browser_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "browser");
                long estimate = familyEstimate(browserFam.estimateKey);
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: browser family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (gitActive) {
                // The git tools family installs under its
                // own flag, the chat family shape: the
                // contract key is the plain "git_tools".
                o.put("git_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "git_tools");
                long estimate = familyEstimate(gitFam.estimateKey);
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: git tools family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (shellActive) {
                // The shell tools family installs under
                // its own flag, the chat family shape: the
                // contract key is the plain "shell_tools".
                o.put("shell_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "shell_tools");
                long estimate = familyEstimate(shellFam.estimateKey);
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: shell tools family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (transferActive) {
                // The transfer tools family installs under
                // its own flag, the settings family shape:
                // the contract key is the plain
                // "transfer_tools".
                o.put("transfer_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "transfer_tools");
                long estimate = familyEstimate(transferFam.estimateKey);
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: transfer tools family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (envdiagActive) {
                // The envdiag family installs under
                // its own flag, the chat family shape: the
                // contract key is the plain "settings_tools".
                o.put("envdiag_tools", true);
                JSONObject fam = new JSONObject();
                fam.put("name", "envdiag");
                long estimate = familyEstimate(envdiagFam.estimateKey);
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: envdiag family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            if (subagentsActive) {
                // The subagent family installs under its
                // own flag, the chat family shape: the
                // contract key is the plain "subagent_tools".
                o.put("subagent_tools", true);
                // The child door keys ride the begin like
                // the forge tokens: the door of the U6
                // override provider when one is set in the
                // subagent settings, otherwise the parent
                // run's own provider. The key is never
                // logged and never shown.
                try {
                    String subSettings = Core.nativeSubagentSettingsJson();
                    String overridePid = subSettings == null ? ""
                        : new JSONObject(subSettings)
                            .optString("model_override_provider_id", "");
                    ProviderStore.Record doorRec = null;
                    if (!overridePid.isEmpty()) {
                        doorRec = ProviderStore.get(ctx, overridePid);
                    }
                    if (doorRec == null && eff != null
                            && eff.providerId != null
                            && !eff.providerId.isEmpty()) {
                        doorRec = ProviderStore.get(ctx, eff.providerId);
                    }
                    if (doorRec != null && doorRec.baseUrl != null
                            && !doorRec.baseUrl.isEmpty()) {
                        o.put("subagent_door_base_url", doorRec.baseUrl);
                        String doorKey = KeyVault.get(ctx, doorRec.id);
                        if (doorKey != null && !doorKey.isEmpty()) {
                            o.put("subagent_door_api_key", doorKey);
                        }
                    }
                } catch (Throwable t) {
                    Core.nativeDiag("agent run: subagent door "
                        + "keys skipped: "
                        + t.getClass().getSimpleName());
                }
                JSONObject fam = new JSONObject();
                fam.put("name", "subagents");
                long estimate = familyEstimate(
                    subagentsFam.estimateKey);
                if (estimate >= 0) {
                    fam.put("tokens", estimate);
                } else {
                    fam.put("tokens", 0);
                    Core.nativeDiag("agent run: subagents family "
                        + "estimate missing from the agent config, "
                        + "charging 0");
                }
                families.put(fam);
            }
            o.put("tool_families", families);
            // 0.36.63: live availability for the core's
            // truthful capability line. Each flag is a
            // real probe of the Phase 8 surface, never a
            // setting or a guess: perception is the
            // accessibility service state, actions is
            // that same service (the hands act through
            // it on the main screen) or a live capsule
            // with its transport ready, and the virtual
            // display flag is a session actually active.
            // Any probe failure leaves the flag false, so
            // an unprobed surface is never claimed.
            try {
                JSONObject availability = new JSONObject();
                boolean eyesOn = PerceptionService.isEnabled();
                int vdDisplay = -1;
                try {
                    vdDisplay = VirtualDisplaySession.activeDisplayId();
                } catch (Throwable ignored) {}
                boolean capsuleLive = false;
                if (vdDisplay >= 0) {
                    try {
                        JSONObject surface = new JSONObject(
                            ActionTools.activeSurface(ctx));
                        capsuleLive = surface.optBoolean(
                            "shizuku_ready", false);
                    } catch (Throwable ignored) {}
                }
                availability.put("perception_available", eyesOn);
                availability.put("actions_available",
                    eyesOn || capsuleLive);
                availability.put("virtual_display_available",
                    vdDisplay >= 0);
                o.put("availability", availability);
                Core.nativeDiag("agent run: availability "
                    + "perception=" + eyesOn
                    + " actions=" + (eyesOn || capsuleLive)
                    + " virtual_display=" + (vdDisplay >= 0));
            } catch (Throwable t) {
                Core.nativeDiag("agent run: availability probe "
                    + "failed, claiming none: "
                    + t.getClass().getSimpleName());
            }
            o.put("brain_class", brainClassFor(eff));
            // NG14 begin facts: agent runs are never
            // router-managed fallback runs, and the door is
            // self-hosted when its address is this device
            // or a private LAN or tailnet address.
            o.put("managed_fallback", false);
            o.put("self_hosted", selfHostedFor(eff));
            o.put("window_tokens", windowFor(eff));
            // NG13: the overflow learning key rides the
            // begin as provider_id + model, so a door's
            // named window can be learned under
            // "providerId|model" and folded back in here
            // on later runs.
            o.put("provider_id", eff == null || eff.providerId == null
                ? "" : eff.providerId);
            o.put("model", modelFor(eff));
            o.put("plan_auto_approved", options.planAutoApproved);
            return o.toString();
        } catch (Exception e) {
            Core.nativeDiag("agent run: begin JSON build failed: " + e);
            return "{}";
        }
    }

    /** U1: cap this run's family selection at the active
     *  Pal's tool set. When the Pal's stored tool set names
     *  a restricted set (anything but "none" or empty, per
     *  Pals.resolveToolSet), every selected family the set
     *  leaves out is deselected here: keyword picks, the
     *  Pal's own additive picks, and resume reinstatements
     *  have all run by this point, and the begin flags, the
     *  tool_families charge entries, and the driver's
     *  offered list are all assembled from these same flags
     *  below, so all three carry the restricted set. A Pal
     *  carrying "none" or no tool set (every built-in
     *  included) names no restriction and this changes
     *  nothing. Restriction only ever deselects; it never
     *  selects a family the run had not already picked.
     *  The core applies the same intersection to the begin
     *  itself (the pal_tool_set stamp), so a family this
     *  pass somehow missed still never installs. Guarded:
     *  a failure reading the Pal leaves the selection as it
     *  was, and the core's pass still applies. */
    private void applyPalToolSetRestriction() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null) return;
            String trimmed = pal.toolSet.trim();
            if (trimmed.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(trimmed)) {
                return;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            if (res == null) return;
            Set<String> allowed = new HashSet<String>(res.families);
            if (githubActive && !allowed.contains("github_read")) {
                githubActive = false;
                palRestrictionDiag("github_read");
            }
            for (FamilyState st : forgeFamilies()) {
                String familyId = forgeFamilyId(st.name);
                if (st.active && !allowed.contains(familyId)) {
                    st.active = false;
                    palRestrictionDiag(familyId);
                }
            }
            if (chatActive && !allowed.contains("chat_tools")) {
                chatActive = false;
                chatFam.active = false;
                palRestrictionDiag("chat_tools");
            }
            if (perceptionActive && !allowed.contains("perception")) {
                perceptionActive = false;
                perceptionFam.active = false;
                palRestrictionDiag("perception");
            }
            if (actionsActive && !allowed.contains("actions")) {
                actionsActive = false;
                actionsFam.active = false;
                palRestrictionDiag("actions");
            }
            if (memoryActive && !allowed.contains("memory")) {
                memoryActive = false;
                memoryFam.active = false;
                palRestrictionDiag("memory");
            }
            if (skillsActive && !allowed.contains("skills")) {
                skillsActive = false;
                skillsFam.active = false;
                palRestrictionDiag("skills");
            }
            if (workspaceActive && !allowed.contains("workspace")) {
                workspaceActive = false;
                workspaceFam.active = false;
                palRestrictionDiag("workspace");
            }
            if (settingsActive && !allowed.contains("settings_tools")) {
                settingsActive = false;
                settingsFam.active = false;
                palRestrictionDiag("settings_tools");
            }
            if (browserActive && !allowed.contains("browser")) {
                browserActive = false;
                browserFam.active = false;
                palRestrictionDiag("browser");
            }
            if (mcpActive && !allowed.contains("mcp")) {
                mcpActive = false;
                mcpFam.active = false;
                palRestrictionDiag("mcp");
            }
            if (gitActive && !allowed.contains("git_tools")) {
                gitActive = false;
                gitFam.active = false;
                palRestrictionDiag("git_tools");
            }
            if (shellActive && !allowed.contains("shell_tools")) {
                shellActive = false;
                shellFam.active = false;
                palRestrictionDiag("shell_tools");
            }
            if (transferActive && !allowed.contains("transfer_tools")) {
                transferActive = false;
                transferFam.active = false;
                palRestrictionDiag("transfer_tools");
            }
            if (envdiagActive && !allowed.contains("envdiag")) {
                envdiagActive = false;
                envdiagFam.active = false;
                palRestrictionDiag("envdiag");
            }
            if (subagentsActive && !allowed.contains("subagents")) {
                subagentsActive = false;
                subagentsFam.active = false;
                palRestrictionDiag("subagents");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set "
                + "restriction failed, family selection left "
                + "as it was: " + t.getClass().getSimpleName());
        }
    }

    /** The tool set family id a forge family's begin name
     *  belongs to: the begin names are the short forge
     *  names, the resolver's known families name the read
     *  families. An unrecognized name passes through, so
     *  it matches nothing and the family is deselected. */
    private static String forgeFamilyId(String name) {
        if ("gitlab".equals(name)) return "gitlab_read";
        if ("forgejo".equals(name)) return "forgejo_read";
        if ("bitbucket".equals(name)) return "bitbucket_read";
        if ("azure".equals(name)) return "azuredevops_read";
        if ("sourcehut".equals(name)) return "sourcehut_read";
        return name;
    }

    private static void palRestrictionDiag(String familyId) {
        Core.nativeDiag("agent run: the active Pal's tool set "
            + "does not include the " + familyId + " family, "
            + "so it is not installed for this run");
    }

    /** Reinstate, on a resume begin only, the tool families
     *  the interrupted run this thread continues already used
     *  (run survival, the Java half of the core's
     *  family-from-ledger rule): family selection for a fresh
     *  run is keyword driven from the triggering message, so
     *  a resume message like "continue" selects nothing, and
     *  without this step the driver would offer the model
     *  none of the families the earlier run had, even though
     *  the core reinstates them on its side from the same
     *  ledger. The ledger here is the interrupted record's
     *  stored tool events, read through the same RunStore
     *  lookup that stamps the resume link (stampResumedFrom).
     *  The family that owns a tool name is resolved from the
     *  family's own tool definitions, the same JSON the
     *  driver fetches to offer that family on model steps
     *  (activeToolsJson and the per-family fetch methods),
     *  never a second hand-written name list. Setting a
     *  family's active flags here, before buildBeginJson
     *  assembles the begin from them, makes the begin take
     *  the family's normal selected path: its tools flag,
     *  its tool_families charge entry, and, for the GitHub
     *  and forge families, the stored KeyVault token under
     *  its token key, exactly as a fresh keyword selection
     *  produces (the github block above and addFamily read
     *  the vault when the flag is set, so a reinstated forge
     *  family carries its credential with no separate
     *  handling here). A family the message already selected
     *  is left exactly as it was. No interrupted record, or
     *  a record with no tool events, changes nothing. The
     *  actions, memory, and skills families have no
     *  driver-offered definitions JSON to resolve ownership
     *  from, so they are not reinstated on this side; the
     *  core's own reinstatement covers their begin flags. */
    private void reinstateResumeFamilies() {
        try {
            if (thread == null || thread.id == null) return;
            JSONObject prev = RunStore.latestInterruptedForThread(
                ctx, thread.id, recordId);
            if (prev == null) return;
            JSONArray events = prev.optJSONArray("toolEvents");
            if (events == null || events.length() == 0) return;
            Set<String> names = new HashSet<String>();
            for (int i = 0; i < events.length(); i++) {
                JSONObject ev = events.optJSONObject(i);
                if (ev == null) continue;
                String name = ev.optString("name",
                    ev.optString("tool", ""));
                if (name != null && !name.isEmpty()) {
                    names.add(name);
                }
            }
            if (names.isEmpty()) return;
            if (!githubActive && definitionsNameAny(
                    Core.nativeGithubToolsJson(), names)) {
                githubActive = true;
                Core.nativeDiag("agent run: resume reinstated "
                    + "the github tool family from the "
                    + "interrupted run's tool ledger");
            }
            for (FamilyState st : forgeFamilies()) {
                if (st.active) continue;
                if (definitionsNameAny(fetchToolsJson(st.name),
                        names)) {
                    st.active = true;
                    Core.nativeDiag("agent run: resume reinstated "
                        + "the " + st.name + " tool family from "
                        + "the interrupted run's tool ledger");
                }
            }
            if (!chatActive && definitionsNameAny(
                    Core.nativeChatToolsJson(), names)) {
                chatFam.active = true;
                chatActive = true;
                Core.nativeDiag("agent run: resume reinstated "
                    + "the " + chatFam.name + " tool family from "
                    + "the interrupted run's tool ledger");
            }
            if (!perceptionActive && definitionsNameAny(
                    Core.nativePerceptionToolsJson(), names)) {
                perceptionFam.active = true;
                perceptionActive = true;
                Core.nativeDiag("agent run: resume reinstated "
                    + "the " + perceptionFam.name + " tool family "
                    + "from the interrupted run's tool ledger");
            }
            if (!workspaceActive && definitionsNameAny(
                    Core.nativeWorkspaceToolsJson(), names)) {
                workspaceFam.active = true;
                workspaceActive = true;
                Core.nativeDiag("agent run: resume reinstated "
                    + "the " + workspaceFam.name + " tool family "
                    + "from the interrupted run's tool ledger");
            }
            if (!settingsActive && definitionsNameAny(
                    Core.nativeSettingsToolsJson(), names)) {
                settingsFam.active = true;
                settingsActive = true;
                Core.nativeDiag("agent run: resume reinstated "
                    + "the " + settingsFam.name + " tool family "
                    + "from the interrupted run's tool ledger");
            }
            if (!browserActive && definitionsNameAny(
                    Core.nativeBrowserToolsJson(), names)) {
                browserFam.active = true;
                browserActive = true;
                Core.nativeDiag("agent run: resume reinstated "
                    + "the " + browserFam.name + " tool family "
                    + "from the interrupted run's tool ledger");
            }
            if (!mcpActive && definitionsNameAny(
                    Core.nativeMcpToolsJson(), names)) {
                mcpFam.active = true;
                mcpActive = true;
                Core.nativeDiag("agent run: resume reinstated "
                    + "the " + mcpFam.name + " tool family from "
                    + "the interrupted run's tool ledger");
            }
            if (!gitActive && definitionsNameAny(
                    Core.nativeGitToolsJson(), names)) {
                gitFam.active = true;
                gitActive = true;
                Core.nativeDiag("agent run: resume reinstated "
                    + "the " + gitFam.name + " tool family from "
                    + "the interrupted run's tool ledger");
            }
            if (!shellActive && definitionsNameAny(
                    Core.nativeShellToolsJson(), names)) {
                shellFam.active = true;
                shellActive = true;
                Core.nativeDiag("agent run: resume reinstated "
                    + "the " + shellFam.name + " tool family "
                    + "from the interrupted run's tool ledger");
            }
            if (!transferActive && definitionsNameAny(
                    Core.nativeTransferToolsJson(), names)) {
                transferFam.active = true;
                transferActive = true;
                Core.nativeDiag("agent run: resume reinstated "
                    + "the " + transferFam.name + " tool family "
                    + "from the interrupted run's tool ledger");
            }
            if (!envdiagActive && definitionsNameAny(
                    Core.nativeEnvDiagToolsJson(), names)) {
                envdiagFam.active = true;
                envdiagActive = true;
                Core.nativeDiag("agent run: resume reinstated "
                    + "the " + envdiagFam.name + " tool family "
                    + "from the interrupted run's tool ledger");
            }
            if (!subagentsActive && definitionsNameAny(
                    Core.nativeSubagentToolsJson(), names)) {
                subagentsFam.active = true;
                subagentsActive = true;
                Core.nativeDiag("agent run: resume reinstated "
                    + "the " + subagentsFam.name + " tool family "
                    + "from the interrupted run's tool ledger");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: resume family "
                + "reinstatement failed: "
                + t.getClass().getSimpleName());
        }
    }

    /** True when a family's tool definitions JSON names any
     *  of the given tools. The definitions are the OpenAI
     *  style array the driver offers models: each entry
     *  carries its tool name under function.name (a plain
     *  top-level name is also accepted). An unusable JSON
     *  string names nothing. */
    private boolean definitionsNameAny(String toolsJson,
                                       Set<String> names) {
        if (toolsJson == null || toolsJson.trim().isEmpty()) {
            return false;
        }
        try {
            JSONArray defs = new JSONArray(toolsJson);
            for (int i = 0; i < defs.length(); i++) {
                JSONObject def = defs.optJSONObject(i);
                if (def == null) continue;
                String name = "";
                JSONObject fn = def.optJSONObject("function");
                if (fn != null) name = fn.optString("name", "");
                if (name.isEmpty()) {
                    name = def.optString("name", "");
                }
                if (!name.isEmpty() && names.contains(name)) {
                    return true;
                }
            }
        } catch (Exception e) {
            Core.nativeDiag("agent run: tools JSON did not "
                + "parse for resume family matching");
        }
        return false;
    }

    /** Keyword set covering the chat tools' talents: a user
     *  message mentioning any of these installs the chat
     *  family for the run. */
    private static final String[] CHAT_TOOL_KEYWORDS = {
        "calculate", "math", "multiply", "divide", "percent",
        "what time", "what date", "day of the week",
        "search", "look up", "google", "read the page",
        "open the link", "fetch", "draft", "email",
        "text message", "alarm", "wake me", "reminder",
        "remind me", "where am i", "my location", "render",
    };

    /** True when the chat tools family installs for this run:
     *  the user message names one of the talents, or the
     *  active Pal's resolved tool families include it. */
    private boolean chatToolsWanted(String lower) {
        if (lower != null) {
            for (String k : CHAT_TOOL_KEYWORDS) {
                if (lower.contains(k)) return true;
            }
        }
        return palWantsChatTools();
    }

    /** True when the active Pal's resolved families include
     *  "chat_tools". The resolution goes through the Pals
     *  lane's resolver (Pals.resolveToolSet, backed by the
     *  core's nativeResolveToolSet, which returns
     *  {"families": [...ids], "unknown": [...]}). The call is
     *  guarded anyway: any failure degrades the install test
     *  to keyword-only. */
    private boolean palWantsChatTools() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("chat_tools");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only chat tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** Keyword set covering the workspace tools' talents: a
     *  user message mentioning files, folders, a project, or
     *  the shell installs the workspace family for the run. */
    private static final String[] WORKSPACE_TOOL_KEYWORDS = {
        "workspace", "explore", "file", "files", "folder",
        "directory", "project", "python", "script", "shell",
        "bash", "glob", "terminal", "command", "html",
        "repository", "repo",
    };

    /** True when the workspace family installs for this run:
     *  the user message names one of its talents. The Pal
     *  check is folded into the active flag in
     *  buildBeginJson (palWantsWorkspace), the same split
     *  the flag block uses for this family. */
    private boolean workspaceWanted(String lower) {
        if (lower != null) {
            for (String k : WORKSPACE_TOOL_KEYWORDS) {
                if (lower.contains(k)) return true;
            }
        }
        return false;
    }

    /** True when the active Pal's resolved families include
     *  "workspace". The palWantsChatTools pattern, guarded
     *  the same way: any failure degrades the install test
     *  to keyword-only. */
    private boolean palWantsWorkspace() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("workspace");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only workspace tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** Keyword set covering the git tools' talents: a
     *  user message mentioning git, a commit, a branch,
     *  or pushing and pulling installs the git family
     *  for the run. */
    private static final String[] GIT_TOOL_KEYWORDS = {
        "git", "commit", "branch", "checkout", "push",
        "pull", "merge", "clone", "diff",
    };

    /** True when the git tools family installs for this
     *  run: the user message names one of its talents.
     *  The Pal check is folded into the active flag at
     *  the selection block, the workspace split. */
    private boolean gitWanted(String lower) {
        if (lower != null) {
            for (String k : GIT_TOOL_KEYWORDS) {
                if (lower.contains(k)) return true;
            }
        }
        return false;
    }

    /** True when the active Pal's resolved families
     *  include "git_tools". The palWantsWorkspace
     *  pattern, guarded the same way. */
    private boolean palWantsGitTools() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("git_tools");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only git tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** Keyword set covering the shell tools' talents: a
     *  user message mentioning background jobs,
     *  packages, the log, or a health check installs
     *  the shell family for the run. */
    private static final String[] SHELL_TOOL_KEYWORDS = {
        "background", "logcat", "device log", "package",
        "packages", "install package", "doctor",
        "environment status", "env status", "sdk",
        "server", "dev server",
    };

    /** True when the shell tools family installs for
     *  this run: the user message names one of its
     *  talents. The Pal check is folded into the active
     *  flag at the selection block, the workspace
     *  split. */
    private boolean shellWanted(String lower) {
        if (lower != null) {
            for (String k : SHELL_TOOL_KEYWORDS) {
                if (lower.contains(k)) return true;
            }
        }
        return false;
    }

    /** True when the active Pal's resolved families
     *  include "shell_tools". The palWantsWorkspace
     *  pattern, guarded the same way. */
    private boolean palWantsShellTools() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("shell_tools");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only shell tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** Keyword set covering the settings tools' talents:
     *  a user message mentioning settings, preferences, or
     *  changing how the app behaves installs the settings
     *  tools family for the run. */
    private static final String[] SETTINGS_TOOL_KEYWORDS = {
        "setting", "settings", "preference", "preferences",
        "configure", "configuration", "dark mode", "temperature",
        "toggle", "option", "options",
    };

    /** True when the settings tools family installs for
     *  this run: the user message names one of its talents.
     *  The Pal check is folded into the active flag at the
     *  selection block, the workspace split. */
    private boolean settingsWanted(String lower) {
        if (lower != null) {
            for (String k : SETTINGS_TOOL_KEYWORDS) {
                if (lower.contains(k)) return true;
            }
        }
        return false;
    }

    /** Keyword set covering the transfer tools'
     *  talents: a user message mentioning ftp, sftp,
     *  syncing files, sharing files, or a remote
     *  workspace installs the transfer tools family for
     *  the run. */
    private static final String[] TRANSFER_TOOL_KEYWORDS = {
        "ftp", "sftp", "sync", "synced", "syncing",
        "share files", "file sharing", "remote workspace",
        "remote server", "upload to", "download from",
    };

    /** True when the transfer tools family installs for
     *  this run: the user message names one of its
     *  talents. The settingsWanted pattern. */
    private boolean transferWanted(String lower) {
        if (lower != null) {
            for (String k : TRANSFER_TOOL_KEYWORDS) {
                if (lower.contains(k)) return true;
            }
        }
        return false;
    }

    /** True when the active Pal's resolved families
     *  include "transfer_tools". The
     *  palWantsSettingsTools pattern, guarded the same
     *  way. */
    private boolean palWantsTransferTools() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("transfer_tools");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only transfer tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** True when the active Pal's resolved families
     *  include "settings_tools". The palWantsWorkspace
     *  pattern, guarded the same way. */
    private boolean palWantsSettingsTools() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("settings_tools");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only settings tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** Keyword set covering the browser tools' talents:
     *  a user message mentioning browsing, a web page, a
     *  website, a URL, or reading a page online installs
     *  the browser tools family for the run. */
    private static final String[] BROWSER_TOOL_KEYWORDS = {
        "browser", "browse", "web page", "webpage", "website",
        "web site", "url", "link", "online page", "open the page",
        "read the page", "screenshot of the page",
    };

    /** True when the browser family installs for this run:
     *  the user message names one of its talents. The Pal
     *  check is folded into the active flag at the
     *  selection block, the workspace split. */
    private boolean browserWanted(String lower) {
        if (lower != null) {
            for (String k : BROWSER_TOOL_KEYWORDS) {
                if (lower.contains(k)) return true;
            }
        }
        return false;
    }

    /** True when the active Pal's resolved families
     *  include "browser". The palWantsWorkspace pattern,
     *  guarded the same way. */
    private boolean palWantsBrowser() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("browser");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only browser tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** Keyword set covering the envdiag tools' talents:
     *  a user message mentioning settings, preferences, or
     *  changing how the app behaves installs the settings
     *  tools family for the run. */
    private static final String[] ENVDIAG_TOOL_KEYWORDS = {
        "codegraph", "code graph", "language server", "lsp",
        "plugin", "plugins", "doctor", "env_status",
        "environment status", "diagnostics", "impact analysis",
        "affected tests",
    };

    /** True when the envdiag tools family installs for
     *  this run: the user message names one of its talents.
     *  The Pal check is folded into the active flag at the
     *  selection block, the workspace split. */
    private boolean envdiagWanted(String lower) {
        if (lower != null) {
            for (String k : ENVDIAG_TOOL_KEYWORDS) {
                if (lower.contains(k)) return true;
            }
        }
        return false;
    }

    /** True when the active Pal's resolved families
     *  include "envdiag". The palWantsWorkspace
     *  pattern, guarded the same way. */
    private boolean palWantsEnvDiag() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("envdiag");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only envdiag tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** Keyword set covering the subagent tools' talents:
     *  a user message naming delegation installs the
     *  subagent family for the run. */
    private static final String[] SUBAGENT_TOOL_KEYWORDS = {
        "subagent", "sub-agent", "sub agent", "delegate",
        "another agent", "child agent", "spawn an agent",
        "background task",
    };

    /** True when the subagent family installs for this
     *  run: the user message names delegation, or the
     *  active Pal's resolved families include it. */
    private boolean subagentsWanted(String lower) {
        if (lower != null) {
            for (String k : SUBAGENT_TOOL_KEYWORDS) {
                if (lower.contains(k)) return true;
            }
        }
        return palWantsSubagents();
    }

    /** True when the active Pal's resolved families
     *  include "subagents". The palWantsSettingsTools
     *  pattern, guarded the same way. */
    private boolean palWantsSubagents() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("subagents");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only subagent install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** Writes (or refreshes) the RunStore record for one
     *  child run, built from the core's subagent runs
     *  export: the child's own id as the record's runId,
     *  the parent link as parentRun, and the child's
     *  lifecycle state mapped onto the run record states
     *  with its ending written (a completed child's final
     *  answer as its report, a failed child's reason as
     *  its failMessage). A child still queued or running
     *  is written as running, so the parent gate names it
     *  honestly until it ends. The RunStore.create shape
     *  is followed field for field; update() inserts an
     *  id it does not hold yet. */
    private void upsertChildRunRecord(String childId,
                                      JSONObject parentRecord) {
        if (childId == null || childId.isEmpty()) return;
        try {
            JSONObject root = new JSONObject(Core.nativeSubagentRunsJson());
            JSONArray runs = root.optJSONArray("runs");
            if (runs == null) return;
            JSONObject child = null;
            for (int i = 0; i < runs.length(); i++) {
                JSONObject run = runs.optJSONObject(i);
                if (run != null && childId.equals(
                        run.optString("id", ""))) {
                    child = run;
                    break;
                }
            }
            if (child == null) return;
            String status = child.optString("status", "");
            String output = child.optString("output", "");
            JSONObject rec = new JSONObject();
            rec.put("runId", childId);
            rec.put("threadId", thread == null ? ""
                : thread.id);
            rec.put("parentRun",
                parentRecord.optString("runId", ""));
            rec.put("code", true);
            rec.put("mode",
                parentRecord.optString("mode", "act"));
            long created = child.optLong("created_at_ms", 0);
            long finished = child.optLong("finished_at_ms", 0);
            rec.put("startedMs", created);
            rec.put("endedMs", finished);
            rec.put("durationMs", finished > created
                ? finished - created : 0);
            rec.put("stepsUsed", 0);
            rec.put("plan", new JSONArray());
            rec.put("toolEvents", new JSONArray());
            rec.put("groups", new JSONArray());
            rec.put("verification", "");
            rec.put("thought", false);
            rec.put("currentStep", 0);
            rec.put("stepStartedMs", 0);
            rec.put("heartbeatMs", finished > 0
                ? finished : created);
            rec.put("lastStep", 0);
            rec.put("interruptedNote", "");
            rec.put("compactionNoProgressCount", 0);
            rec.put("children", new JSONArray());
            if ("completed".equals(status)) {
                rec.put("state", RunStore.STATE_DONE);
                rec.put("report", output.isEmpty()
                    ? child.optString("preview", "") : output);
            } else if ("failed".equals(status)) {
                rec.put("state", RunStore.STATE_FAILED);
                rec.put("report", "");
                rec.put("failMessage", output.isEmpty()
                    ? "The subagent run failed." : output);
            } else if ("stopped".equals(status)) {
                rec.put("state", RunStore.STATE_STOPPED);
                rec.put("report", output);
            } else if ("interrupted".equals(status)) {
                rec.put("state", RunStore.STATE_INTERRUPTED);
                rec.put("report", output.isEmpty()
                    ? "Interrupted when the app process stopped."
                    : output);
            } else {
                rec.put("state", RunStore.STATE_RUNNING);
                rec.put("report", "");
            }
            RunStore.update(ctx, rec);
        } catch (Throwable t) {
            Core.nativeDiag("agent run: child run record "
                + "write failed: "
                + t.getClass().getSimpleName());
        }
    }

    /** The child run id for one task tool event: the
     *  "task_id sub-..." token in a background spawn's
     *  result text, or, for a foreground task, the newest
     *  child record this thread parents in the core's
     *  runs export. Null when neither names one. */
    private String childIdForTaskEvent(JSONObject ev) {
        String result = ev.optString("result", "");
        int at = result.indexOf("task_id ");
        if (at >= 0) {
            String tail = result.substring(at + "task_id ".length());
            int end = 0;
            while (end < tail.length()
                    && !Character.isWhitespace(tail.charAt(end))
                    && tail.charAt(end) != '.') {
                end++;
            }
            if (end > 0) return tail.substring(0, end);
        }
        try {
            JSONObject root = new JSONObject(Core.nativeSubagentRunsJson());
            JSONArray runs = root.optJSONArray("runs");
            if (runs == null || thread == null) return null;
            for (int i = 0; i < runs.length(); i++) {
                JSONObject run = runs.optJSONObject(i);
                if (run != null && thread.id.equals(
                        run.optString("parent_run_id", ""))) {
                    return run.optString("id", "");
                }
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: child id lookup failed: "
                + t.getClass().getSimpleName());
        }
        return null;
    }

    /** Keyword set covering the perception tools' talents: a
     *  user message mentioning any of these installs the
     *  perception family for the run. */
    private static final String[] PERCEPTION_TOOL_KEYWORDS = {
        "screen", "screenshot", "what app", "what apps",
        "what's open", "what is open", "what's on", "what is on",
        "look at the screen", "see the screen", "what do you see",
    };

    /** True when the perception family installs for this run:
     *  the user message names one of the talents, or the
     *  active Pal's resolved tool families include it. */
    private boolean perceptionWanted(String lower) {
        if (lower != null) {
            for (String k : PERCEPTION_TOOL_KEYWORDS) {
                if (lower.contains(k)) return true;
            }
        }
        return palWantsPerception();
    }

    /** True when the active Pal's resolved families include
     *  "perception". The palWantsChatTools pattern, guarded
     *  the same way: any failure degrades the install test to
     *  keyword-only. */
    private boolean palWantsPerception() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("perception");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only perception tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** Keyword set covering the actions tools' talents: a
     *  user message asking the assistant to act on the phone
     *  (a tap, a scroll, typing, opening an app) installs the
     *  actions family for the run. */
    private static final String[] ACTIONS_TOOL_KEYWORDS = {
        "tap ", "tap the", "click", "press the", "scroll",
        "swipe", "type ", "type in", "open the app", "launch",
        "go back", "home screen", "on my screen", "on the screen",
        "touch the",
    };

    /** True when the actions family installs for this run:
     *  the user message asks for an action on the phone, or
     *  the active Pal's resolved tool families include it. */
    private boolean actionsWanted(String lower) {
        if (lower != null) {
            for (String k : ACTIONS_TOOL_KEYWORDS) {
                if (lower.contains(k)) return true;
            }
        }
        return palWantsActions();
    }

    /** Keyword set covering the memory tools' talents: a
     *  user message mentioning remembering, forgetting,
     *  notes, or a todo list installs the memory family for
     *  the run. */
    private static final String[] MEMORY_TOOL_KEYWORDS = {
        "remember", "forget", "memory", "memories",
        "scratchpad", "note to self", "todo", "to-do",
        "checklist", "my notes",
    };

    /** True when the memory family installs for this run:
     *  the user message names one of its talents, or the
     *  active Pal's resolved tool families include it. */
    private boolean memoryToolsWanted(String lower) {
        if (lower != null) {
            for (String k : MEMORY_TOOL_KEYWORDS) {
                if (lower.contains(k)) return true;
            }
        }
        return palWantsMemory();
    }

    /** True when the skills family installs for this run:
     *  the user message mentions a skill or a playbook, or
     *  the active Pal's resolved tool families include it.
     *  The memory family shape, with the two words the
     *  playbooks go by. */
    private boolean skillsToolsWanted(String lower) {
        if (lower != null
                && (lower.contains("skill")
                    || lower.contains("playbook"))) {
            return true;
        }
        return palWantsSkills();
    }

    /** True when the active Pal's resolved families include
     *  "skills". The palWantsMemory pattern, guarded the
     *  same way: any failure degrades the install test to
     *  keyword-only. */
    private boolean palWantsSkills() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("skills");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only skills tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** True when the active Pal's resolved families include
     *  "memory". The palWantsChatTools pattern, guarded the
     *  same way: any failure degrades the install test to
     *  keyword-only. */
    private boolean palWantsMemory() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("memory");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only memory tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** True when the active Pal's resolved families include
     *  "actions". The palWantsPerception pattern, guarded the
     *  same way: any failure degrades the install test to
     *  keyword-only. */
    private boolean palWantsActions() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("actions");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only actions tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    // ---- Hands arming -------------------------------------------

    /** Arms the hands for this run when the actions family is
     *  active and the actions config says the hands are
     *  enabled: the core's hands state is reset first, then
     *  the emergency stop control is armed. Any failure is
     *  logged and swallowed: arming must never break a run. */
    private void armHandsForRun() {
        if (!actionsActive) return;
        try {
            String json = Core.nativeActionsConfigJson();
            if (json == null || json.isEmpty()) return;
            JSONObject cfg = new JSONObject(json);
            if (!cfg.optBoolean("enabled", false)) return;
            Core.nativeHandsReset();
            HandsControl.arm(ctx);
            handsArmed = true;
        } catch (Throwable t) {
            Core.nativeDiag("agent run: hands arming failed: "
                + t.getClass().getSimpleName());
        }
    }

    /** Disarms the hands when this run armed them, exactly
     *  once: the flag is cleared first, so the settle path
     *  and stop() cannot both disarm for one arming. */
    private void disarmHandsIfArmed() {
        if (!handsArmed) return;
        handsArmed = false;
        try {
            HandsControl.disarm(ctx);
        } catch (Throwable t) {
            Core.nativeDiag("agent run: hands disarm failed: "
                + t.getClass().getSimpleName());
        }
    }

    /** The unknown-window assumption from the agent config
     *  JSON (the pa-config setting
     *  assumed_window_unknown_tokens), or the
     *  ASSUMED_WINDOW_UNKNOWN mirror when the config
     *  carries no such value. */
    private int assumedWindowUnknown() {
        long v = familyEstimate("assumed_window_unknown_tokens");
        if (v > 0 && v <= Integer.MAX_VALUE) return (int) v;
        return ASSUMED_WINDOW_UNKNOWN;
    }

    /** The GitHub family token estimate from the agent config
     *  JSON, or -1 when the config carries no such value. */
    private long githubFamilyEstimate() {
        return familyEstimate("github_family_token_estimate");
    }

    /** One family's token estimate from the agent config
     *  JSON under the given key, or -1 when the config
     *  carries no such value. */
    private long familyEstimate(String key) {
        try {
            String json = Core.nativeAgentConfigJson();
            if (json == null || json.isEmpty()) return -1;
            JSONObject cfg = new JSONObject(json);
            if (!cfg.has(key)) return -1;
            return cfg.optLong(key, -1);
        } catch (Throwable t) {
            Core.nativeDiag("agent run: " + key + " read "
                + "failed: " + t.getClass().getSimpleName());
            return -1;
        }
    }

    /** One string value from the agent config JSON
     *  under the given key, or "" when the config
     *  carries no such value. */
    private String configString(String key) {
        try {
            String json = Core.nativeAgentConfigJson();
            if (json == null || json.isEmpty()) return "";
            JSONObject cfg = new JSONObject(json);
            return cfg.optString(key, "");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: " + key + " read "
                + "failed: " + t.getClass().getSimpleName());
            return "";
        }
    }

    /** Adds one active forge family to the begin JSON, the
     *  GitHub pattern: the tools flag under
     *  "<family>_tools", the token under "<family>_token"
     *  when one is stored in KeyVault, the plain extra value
     *  under its key when the family has one, and the fam
     *  entry charged from the family's config estimate
     *  (charged 0 with a diagnostic when the estimate is
     *  missing, never an invented number). */
    private void addFamily(JSONObject o, JSONArray families,
                           FamilyState st, String tokenRecord,
                           String tokenKey, String extraKey,
                           String extraValue) throws Exception {
        if (!st.active) return;
        o.put(st.name + "_tools", true);
        String token = KeyVault.get(ctx, tokenRecord);
        if (token != null && !token.isEmpty()) {
            o.put(tokenKey, token);
        }
        if (extraKey != null) {
            o.put(extraKey, extraValue == null ? "" : extraValue);
        }
        JSONObject fam = new JSONObject();
        fam.put("name", st.name);
        long estimate = familyEstimate(st.estimateKey);
        if (estimate >= 0) {
            fam.put("tokens", estimate);
        } else {
            fam.put("tokens", 0);
            Core.nativeDiag("agent run: " + st.name + " family "
                + "estimate missing from the agent config, "
                + "charging 0");
        }
        families.put(fam);
    }

    /**
     * The GitHub tool definitions JSON for this run, fetched
     * once from the core and cached, or null when this run does
     * not mention GitHub or the core returns nothing usable.
     * Only the driver calls this, for remote model steps.
     */
    String githubToolsJson() {
        if (!githubActive) return null;
        if (githubToolsTried) return githubToolsCache;
        githubToolsTried = true;
        try {
            String json = Core.nativeGithubToolsJson();
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                githubToolsCache = json;
            } else {
                Core.nativeDiag("agent run: github tools JSON empty, "
                    + "offering no GitHub tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: github tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return githubToolsCache;
    }

    /** The raw tool definitions JSON for one forge family,
     *  from its matching native call. */
    private String fetchToolsJson(String family) {
        if ("gitlab".equals(family)) return Core.nativeGitlabToolsJson();
        if ("forgejo".equals(family)) return Core.nativeForgejoToolsJson();
        if ("bitbucket".equals(family)) {
            return Core.nativeBitbucketToolsJson();
        }
        if ("azure".equals(family)) return Core.nativeAzureToolsJson();
        if ("sourcehut".equals(family)) {
            return Core.nativeSourcehutToolsJson();
        }
        return null;
    }

    /** One forge family's tool definitions JSON for this run,
     *  fetched once from the core and cached, or null when
     *  the family is not active in this run or the core
     *  returns nothing usable. The githubToolsJson pattern,
     *  generalized. */
    String forgeToolsJson(FamilyState st) {
        if (st == null || !st.active) return null;
        if (st.tried) return st.cache;
        st.tried = true;
        try {
            String json = fetchToolsJson(st.name);
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                st.cache = json;
            } else {
                Core.nativeDiag("agent run: " + st.name
                    + " tools JSON empty, offering no "
                    + st.name + " tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: " + st.name
                + " tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return st.cache;
    }

    /** The chat tools definitions JSON for this run, fetched
     *  once from the core and cached, or null when the family
     *  is not active or the core returns nothing usable.
     *  Contract (Phase 6, core lane): nativeChatToolsJson on
     *  Core returns the toggle-filtered chat tool
     *  definitions. The githubToolsJson pattern. */
    String chatToolsJson() {
        if (!chatActive) return null;
        if (chatFam.tried) return chatFam.cache;
        chatFam.tried = true;
        try {
            String json = Core.nativeChatToolsJson();
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                chatFam.cache = json;
            } else {
                Core.nativeDiag("agent run: chat tools JSON empty, "
                    + "offering no chat tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: chat tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return chatFam.cache;
    }

    /** The workspace tools definitions JSON for this run,
     *  fetched once from the core and cached, or null when
     *  the family is not active or the core returns nothing
     *  usable. The chatToolsJson pattern over
     *  Core.nativeWorkspaceToolsJson. */
    String workspaceToolsJson() {
        if (!workspaceActive) return null;
        if (workspaceFam.tried) return workspaceFam.cache;
        workspaceFam.tried = true;
        try {
            String json = Core.nativeWorkspaceToolsJson();
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                workspaceFam.cache = json;
            } else {
                Core.nativeDiag("agent run: workspace tools JSON empty, "
                    + "offering no workspace tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: workspace tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return workspaceFam.cache;
    }

    /** The settings tools definitions JSON for this run,
     *  fetched once from the core and cached, or null when
     *  the family is not active or the core returns nothing
     *  usable. The chatToolsJson pattern over
     *  Core.nativeSettingsToolsJson. */
    String settingsToolsJson() {
        if (!settingsActive) return null;
        if (settingsFam.tried) return settingsFam.cache;
        settingsFam.tried = true;
        try {
            String json = Core.nativeSettingsToolsJson();
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                settingsFam.cache = json;
            } else {
                Core.nativeDiag("agent run: settings tools JSON empty, "
                    + "offering no settings tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: settings tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return settingsFam.cache;
    }

    /** The browser tools definitions JSON for this run,
     *  fetched once from the core and cached, or null when
     *  the family is not active or the core returns nothing
     *  usable. The workspaceToolsJson pattern over
     *  Core.nativeBrowserToolsJson. */
    String browserToolsJson() {
        if (!browserActive) return null;
        if (browserFam.tried) return browserFam.cache;
        browserFam.tried = true;
        try {
            String json = Core.nativeBrowserToolsJson();
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                browserFam.cache = json;
            } else {
                Core.nativeDiag("agent run: browser tools JSON empty, "
                    + "offering no browser tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: browser tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return browserFam.cache;
    }

    /** The git tools definitions JSON for this run,
     *  fetched once from the core and cached, or null when
     *  the family is not active or the core returns nothing
     *  usable. The chatToolsJson pattern over
     *  Core.nativeGitToolsJson. */
    String gitToolsJson() {
        if (!gitActive) return null;
        if (gitFam.tried) return gitFam.cache;
        gitFam.tried = true;
        try {
            String json = Core.nativeGitToolsJson();
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                gitFam.cache = json;
            } else {
                Core.nativeDiag("agent run: git tools JSON empty, "
                    + "offering no git tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: git tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return gitFam.cache;
    }

    /** The shell tools definitions JSON for this run,
     *  fetched once from the core and cached, or null when
     *  the family is not active or the core returns nothing
     *  usable. The chatToolsJson pattern over
     *  Core.nativeShellToolsJson. */
    String shellToolsJson() {
        if (!shellActive) return null;
        if (shellFam.tried) return shellFam.cache;
        shellFam.tried = true;
        try {
            String json = Core.nativeShellToolsJson();
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                shellFam.cache = json;
            } else {
                Core.nativeDiag("agent run: shell tools JSON empty, "
                    + "offering no shell tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: shell tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return shellFam.cache;
    }

    /** The transfer tools definitions JSON for this run,
     *  fetched once from the core and cached, or null when
     *  the family is not active or the core returns nothing
     *  usable. The settingsToolsJson pattern over
     *  Core.nativeTransferToolsJson. */
    String transferToolsJson() {
        if (!transferActive) return null;
        if (transferFam.tried) return transferFam.cache;
        transferFam.tried = true;
        try {
            String json = Core.nativeTransferToolsJson();
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                transferFam.cache = json;
            } else {
                Core.nativeDiag("agent run: transfer tools JSON empty, "
                    + "offering no transfer tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: transfer tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return transferFam.cache;
    }

    /** The envdiag tools definitions JSON for this run,
     *  fetched once from the core and cached, or null when
     *  the family is not active or the core returns nothing
     *  usable. The chatToolsJson pattern over
     *  Core.nativeEnvDiagToolsJson. */
    String envdiagToolsJson() {
        if (!envdiagActive) return null;
        if (envdiagFam.tried) return envdiagFam.cache;
        envdiagFam.tried = true;
        try {
            String json = Core.nativeEnvDiagToolsJson();
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                envdiagFam.cache = json;
            } else {
                Core.nativeDiag("agent run: envdiag tools JSON empty, "
                    + "offering no envdiag tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: envdiag tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return envdiagFam.cache;
    }

    /** The subagent tools definitions JSON for this run,
     *  fetched once from the core and cached, or null when
     *  the family is not active or the core returns nothing
     *  usable. The settingsToolsJson pattern over
     *  Core.nativeSubagentToolsJson. */
    String subagentToolsJson() {
        if (!subagentsActive) return null;
        if (subagentsFam.tried) return subagentsFam.cache;
        subagentsFam.tried = true;
        try {
            String json = Core.nativeSubagentToolsJson();
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                subagentsFam.cache = json;
            } else {
                Core.nativeDiag("agent run: subagent tools JSON empty, "
                    + "offering no subagent tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: subagent tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return subagentsFam.cache;
    }

    /** The perception tools definitions JSON for this run,
     *  fetched once from the core and cached, or null when
     *  the family is not active or the core returns nothing
     *  usable. The chatToolsJson pattern over
     *  Core.nativePerceptionToolsJson. */
    String perceptionToolsJson() {
        if (!perceptionActive) return null;
        if (perceptionFam.tried) return perceptionFam.cache;
        perceptionFam.tried = true;
        try {
            String json = Core.nativePerceptionToolsJson();
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                perceptionFam.cache = json;
            } else {
                Core.nativeDiag("agent run: perception tools JSON empty, "
                    + "offering no perception tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: perception tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return perceptionFam.cache;
    }

    /** The MCP tools definitions JSON for this run,
     *  fetched once from the core and cached, or null when
     *  the family is not active or no configured server
     *  answered discovery. The core runs a fresh discovery
     *  pass for this read, so what comes back is exactly
     *  what the servers answered with, never a stored
     *  claim. The workspaceToolsJson pattern over
     *  Core.nativeMcpToolsJson. */
    String mcpToolsJson() {
        if (!mcpActive) return null;
        if (mcpFam.tried) return mcpFam.cache;
        mcpFam.tried = true;
        try {
            String json = Core.nativeMcpToolsJson();
            if (json != null && !json.trim().isEmpty()
                    && !"[]".equals(json.trim())) {
                mcpFam.cache = json;
            } else {
                Core.nativeDiag("agent run: mcp tools JSON empty, "
                    + "offering no MCP tools this run");
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: mcp tools fetch failed: "
                + t.getClass().getSimpleName());
        }
        return mcpFam.cache;
    }

    /** True when the MCP family installs for this run:
     *  the user message names MCP itself or one of the
     *  configured servers by name. Server names come from
     *  the core's own store read; a failed read degrades
     *  the test to the MCP keyword alone. */
    private boolean mcpWanted(String lower) {
        if (lower == null) return false;
        if (lower.contains("mcp")) return true;
        try {
            JSONObject root = new JSONObject(
                Core.nativeMcpServersJson());
            JSONArray servers = root.optJSONArray("servers");
            if (servers == null) return false;
            for (int i = 0; i < servers.length(); i++) {
                JSONObject s = servers.optJSONObject(i);
                if (s == null) continue;
                String name = s.optString("name", "")
                    .toLowerCase(Locale.US);
                if (!name.isEmpty() && lower.contains(name)) {
                    return true;
                }
            }
        } catch (Throwable t) {
            Core.nativeDiag("agent run: mcp server name read "
                + "failed, keyword-only mcp tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    /** True when the active Pal's resolved families
     *  include "mcp". The palWantsWorkspace pattern,
     *  guarded the same way. */
    private boolean palWantsMcp() {
        try {
            Pals.Pal pal = Pals.active(ctx);
            if (pal == null || pal.toolSet == null
                    || pal.toolSet.isEmpty()
                    || Pals.TOOL_SET_NONE.equals(pal.toolSet)) {
                return false;
            }
            Pals.ToolSetResolution res =
                Pals.resolveToolSet(pal.toolSet);
            return res != null && res.families.contains("mcp");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: pal tool set resolution "
                + "failed, keyword-only mcp tool install: "
                + t.getClass().getSimpleName());
        }
        return false;
    }

    String gitlabToolsJson() { return forgeToolsJson(gitlabFam); }
    String forgejoToolsJson() { return forgeToolsJson(forgejoFam); }
    String bitbucketToolsJson() { return forgeToolsJson(bitbucketFam); }
    String azureToolsJson() { return forgeToolsJson(azureFam); }
    String sourcehutToolsJson() { return forgeToolsJson(sourcehutFam); }

    /** Every active family's tool definitions as one JSON
     *  array string (the GitHub family included when it is
     *  active), or null when no family is active or none
     *  returned tools. This is the combined offer a driver
     *  step can hand the model; the per-family methods above
     *  stay for family-by-family use. */
    String activeToolsJson() {
        try {
            JSONArray all = new JSONArray();
            if (githubActive) {
                mergeTools(all, githubToolsJson());
            }
            for (FamilyState st : forgeFamilies()) {
                mergeTools(all, forgeToolsJson(st));
            }
            if (chatActive) {
                mergeTools(all, chatToolsJson());
            }
            if (perceptionActive) {
                mergeTools(all, perceptionToolsJson());
            }
            if (workspaceActive) {
                mergeTools(all, workspaceToolsJson());
            }
            if (settingsActive) {
                mergeTools(all, settingsToolsJson());
            }
            if (browserActive) {
                mergeTools(all, browserToolsJson());
            }
            if (mcpActive) {
                mergeTools(all, mcpToolsJson());
            }
            if (gitActive) {
                mergeTools(all, gitToolsJson());
            }
            if (shellActive) {
                mergeTools(all, shellToolsJson());
            }
            if (transferActive) {
                mergeTools(all, transferToolsJson());
            }
            if (envdiagActive) {
                mergeTools(all, envdiagToolsJson());
            }
            if (subagentsActive) {
                mergeTools(all, subagentToolsJson());
            }
            // History hygiene (NG17): read_tool_output is
            // offered on every agent run while its switch
            // is on; the core returns an empty array when
            // the switch is off. The session executes it
            // against the stored history.
            mergeTools(all, Core.nativeReadToolOutputToolsJson());
            return all.length() == 0 ? null : all.toString();
        } catch (Throwable t) {
            Core.nativeDiag("agent run: combined tools build "
                + "failed: " + t.getClass().getSimpleName());
            return null;
        }
    }

    private void mergeTools(JSONArray all, String toolsJson) {
        if (toolsJson == null || toolsJson.trim().isEmpty()) return;
        try {
            JSONArray arr = new JSONArray(toolsJson);
            for (int i = 0; i < arr.length(); i++) all.put(arr.get(i));
        } catch (Exception e) {
            Core.nativeDiag("agent run: tools JSON did not parse "
                + "for merging");
        }
    }

    /** NG14: true when the entry's door address is the
     *  device itself or a private address (LAN or
     *  tailnet): a stall on such a door is final, because
     *  resending only restarts prompt processing. */
    boolean selfHostedFor(ModelEntry e) {
        if (e == null || !e.isRemote()) return true;
        ProviderStore.Record rec = ProviderStore.get(ctx, e.providerId);
        String base = rec == null || rec.baseUrl == null
            ? "" : rec.baseUrl;
        String host = "";
        try { host = new java.net.URL(base).getHost(); }
        catch (Exception ignored) {}
        if (host == null) host = "";
        String h = host.toLowerCase(java.util.Locale.US);
        return h.equals("localhost") || h.equals("127.0.0.1")
            || h.equals("::1") || h.startsWith("192.168.")
            || h.startsWith("10.")
            || h.startsWith("100.")
            || h.matches("172\\.(1[6-9]|2[0-9]|3[01])\\..*");
    }

    /** "local" for a local entry, "free" for a remote entry on a
     *  free door (Kilo or Pollinations preset), else "cloud". */
    String brainClassFor(ModelEntry e) {
        if (e == null || !e.isRemote()) return "local";
        ProviderStore.Record rec = ProviderStore.get(ctx, e.providerId);
        String preset = rec == null ? "" : (rec.presetId == null ? "" : rec.presetId);
        String name = rec == null ? "" : (rec.name == null ? "" : rec.name);
        String probe = (preset + " " + name + " " + e.providerName)
            .toLowerCase(Locale.US);
        if (probe.contains("kilo") || probe.contains("pollination")) {
            return "free";
        }
        return "cloud";
    }

    /** The model string the overflow learning key names:
     *  the remote model id for a remote entry, else the
     *  local file name. Empty when the entry names none. */
    private String modelFor(ModelEntry e) {
        if (e == null) return "";
        if (e.remoteModelId != null && !e.remoteModelId.isEmpty()) {
            return e.remoteModelId;
        }
        return e.fileName == null ? "" : e.fileName;
    }

    /** The overflow learning key for this entry,
     *  "providerId|model", or empty when either half is
     *  missing (then nothing can be learned or folded). */
    private String learningKeyFor(ModelEntry e) {
        if (e == null || e.providerId == null || e.providerId.isEmpty()) {
            return "";
        }
        String model = modelFor(e);
        return model.isEmpty() ? "" : e.providerId + "|" + model;
    }

    /** The learned window for this entry from the agent
     *  config JSON's learned_context_limits map (NG13),
     *  or -1 when no door has named a smaller window for
     *  this provider and model. */
    private long learnedWindowFor(ModelEntry e) {
        String key = learningKeyFor(e);
        if (key.isEmpty()) return -1;
        try {
            String json = Core.nativeAgentConfigJson();
            if (json == null || json.isEmpty()) return -1;
            JSONObject cfg = new JSONObject(json);
            JSONObject learned = cfg.optJSONObject("learned_context_limits");
            if (learned == null || !learned.has(key)) return -1;
            return learned.optLong(key, -1);
        } catch (Throwable t) {
            Core.nativeDiag("agent run: learned window read "
                + "failed: " + t.getClass().getSimpleName());
            return -1;
        }
    }

    /** The window a run budgets against: the base window
     *  below, lowered by any learned window for this
     *  provider and model (NG13). A learned value can
     *  only lower the window, never raise it, matching
     *  the original's minimum of catalog, server, and
     *  learned limits. */
    private int windowFor(ModelEntry e) {
        int base = windowBaseFor(e);
        long learned = learnedWindowFor(e);
        if (learned > 0 && learned < base) {
            Core.nativeDiag("agent run: window for "
                + (e == null ? "No model" : e.title)
                + " lowered by the learned window: "
                + learned + " under the base " + base);
            return (int) learned;
        }
        return base;
    }

    private int windowBaseFor(ModelEntry e) {
        if (e != null && e.contextTokens > 0) return e.contextTokens;
        if (e != null && e.isRemote()) {
            Catalog.Facts facts = CatalogRows.factsFor(ctx, e);
            if (facts != null && facts.window > 0) {
                return (int) Math.min(Integer.MAX_VALUE, facts.window);
            }
            int assumed = assumedWindowUnknown();
            Core.nativeDiag("agent run: window unknown for "
                + e.title + ", assuming ASSUMED_WINDOW_UNKNOWN="
                + assumed);
            return assumed;
        }
        return LocalProvider.CTX_TOKENS;
    }

    // ---- Commands -------------------------------------------------

    public void pause() {
        if (!active || handle == 0) return;
        JSONObject ans = sendCommand("pause", "");
        if (ans == null) return;
        onActionPrelude(ans);
        String a = ans.optString("action", "");
        if ("paused".equals(a)) {
            // Paused between steps: the driver parks at the top
            // of its loop before driving its next action.
            synchronized (lock) { loopPauseRequested = true; }
            setState(STATE_PAUSED, step);
        } else if ("state".equals(a) && ans.optBoolean("pause_pending", false)) {
            setState(STATE_PAUSING, step);
        } else if ("paused".equals(state)) {
            setState(STATE_PAUSED, step);
        }
    }

    public void resume() {
        if (!active || handle == 0) return;
        int mode;
        synchronized (lock) { mode = parkMode; }
        if (mode == PARK_NONE && !STATE_PAUSED.equals(state)
                && !STATE_PAUSING.equals(state)) return;
        JSONObject ans = sendCommand("resume", "");
        if (ans != null) onActionPrelude(ans);
        synchronized (lock) {
            loopPauseRequested = false;
            if (ans != null && isDrivable(ans)) {
                injectedAction = ans;
            }
            lock.notifyAll();
        }
        setState(STATE_RUNNING, step);
    }

    public void stop() {
        if (!active || handle == 0) return;
        disarmHandsIfArmed();
        setState(STATE_STOPPING, step);
        JSONObject ans = sendCommand("stop", "");
        if (ans == null) return;
        onActionPrelude(ans);
        String a = ans.optString("action", "");
        if ("abort_step".equals(a)) {
            // The in-flight step is cut where it can be; its
            // report still goes to the session, which answers
            // stopped, and the driver settles the run there.
            engine.cancelStep();
            return;
        }
        // No step in flight settles directly: wake any park so
        // the driver finishes the run as stopped.
        synchronized (lock) {
            stopSettled = true;
            lock.notifyAll();
        }
    }

    public void approvePlan() {
        if (!active || handle == 0) return;
        clearAskNotice();
        JSONObject ans = sendCommand("approve_plan", "");
        if (ans == null) return;
        onActionPrelude(ans);
        synchronized (lock) {
            if (isDrivable(ans)) injectedAction = ans;
            lock.notifyAll();
        }
        setState(STATE_RUNNING, step);
    }

    public void rejectPlan(String note) {
        if (!active || handle == 0) return;
        clearAskNotice();
        JSONObject ans = sendCommand("reject_plan", note == null ? "" : note);
        if (ans == null) return;
        onActionPrelude(ans);
        synchronized (lock) {
            if (isDrivable(ans)) injectedAction = ans;
            lock.notifyAll();
        }
    }

    /** Answers a parked tool ask with a boolean, kept for the
     *  older callers: allow is "allow_once", deny is
     *  "deny_once", stamped with the current time. */
    public void answerToolAsk(boolean allow) {
        answerToolAsk(allow
                ? ApprovalPrompt.DECISION_ALLOW_ONCE
                : ApprovalPrompt.DECISION_DENY_ONCE,
            System.currentTimeMillis() / 1000);
    }

    /** Answers a parked tool ask, the plan approval pattern:
     *  the tool_ask_decision command carries the human's
     *  decision word (allow_once, deny_once, always_allow,
     *  always_deny, expired) and the time it was given, in
     *  unix seconds, and the session's returned action is
     *  injected for the parked driver to continue with. The
     *  decision word passes through unchanged. */
    public void answerToolAsk(String decision, long atUnixSeconds) {
        if (!active || handle == 0) return;
        clearAskNotice();
        // Phase 21 step 4: a refused, expired, or
        // deferred ask for an outward action holds its
        // prepared work as a draft before the decision
        // goes to the session, so no prepared work is
        // lost at the ask.
        if (pendingToolAsk != null) {
            DraftsCapture.hold(ctx, pendingToolAsk, decision,
                recordId, atUnixSeconds);
            pendingToolAsk = null;
        }
        JSONObject ans = null;
        try {
            JSONObject c = new JSONObject();
            c.put("command", "tool_ask_decision");
            c.put("decision", decision == null
                ? ApprovalPrompt.DECISION_DENY_ONCE : decision);
            c.put("at_unix", atUnixSeconds);
            String out = Core.nativeAgentCommand(handle, c.toString());
            if (out != null && !out.isEmpty()) ans = new JSONObject(out);
        } catch (Exception e) {
            Core.nativeDiag("agent run: tool ask decision failed: " + e);
            return;
        }
        if (ans == null) return;
        onActionPrelude(ans);
        synchronized (lock) {
            if (isDrivable(ans)) injectedAction = ans;
            lock.notifyAll();
        }
        setState(STATE_RUNNING, step);
    }

    static boolean isDrivable(JSONObject a) {
        if (a == null) return false;
        String act = a.optString("action", "");
        return "call_model".equals(act) || "compact".equals(act)
            || "reroute".equals(act) || "finished".equals(act)
            || "failed".equals(act) || "await_plan_approval".equals(act)
            || "await_tool_approval".equals(act)
            || "paused".equals(act) || "stopped".equals(act);
    }

    // ---- KG19 loop extras -----------------------------------
    //
    // Steering, side questions, subagents, and goals ride
    // the same command channel as pause and the plan
    // answers. Each method returns the core's action
    // object (or null when no run is live); the extras'
    // actions are not drivable model actions, so they are
    // answered here and never injected into the driver.

    /** Sends one raw command object and parses the answer. */
    JSONObject sendExtra(JSONObject c) {
        if (!active || handle == 0 || c == null) return null;
        try {
            String out = Core.nativeAgentCommand(handle, c.toString());
            if (out == null || out.isEmpty()) return null;
            return new JSONObject(out);
        } catch (Exception e) {
            Core.nativeDiag("agent run: loop extra failed: " + e);
            return null;
        }
    }

    private JSONObject extraBase(String name) throws Exception {
        JSONObject c = new JSONObject();
        c.put("command", name);
        return c;
    }

    /** Queues a steering message for this run: in auto
     *  mode the loop reads it at its next step; in
     *  after-task mode it is held for the next turn and
     *  takeSteering() hands it over. */
    public JSONObject steer(String promptId, String text) {
        try {
            JSONObject c = extraBase("steer");
            c.put("prompt_id", promptId == null ? "" : promptId);
            c.put("text", text == null ? "" : text);
            return sendExtra(c);
        } catch (Exception e) {
            return null;
        }
    }

    /** Takes the held steering messages (after-task mode)
     *  as stored chat messages for the next turn. */
    public JSONObject takeSteering() {
        try {
            return sendExtra(extraBase("steer_take"));
        } catch (Exception e) {
            return null;
        }
    }

    /** Builds one side question on this run's live
     *  prefix. The answer carries the request messages
     *  and the read-only tools allowed; the caller runs
     *  the side model call and records the answer with
     *  recordSideAnswer. The main run never sees it. */
    public JSONObject sideQuestion(String question) {
        try {
            JSONObject c = extraBase("side_question");
            c.put("text", question == null ? "" : question);
            return sendExtra(c);
        } catch (Exception e) {
            return null;
        }
    }

    /** Records a finished side exchange in the side
     *  thread only. */
    public JSONObject recordSideAnswer(String question, String answer) {
        try {
            JSONObject c = extraBase("side_answer");
            c.put("text", question == null ? "" : question);
            c.put("note", answer == null ? "" : answer);
            return sendExtra(c);
        } catch (Exception e) {
            return null;
        }
    }

    /** Spawns a subagent: the core answers run_subagent
     *  with the delegate spec, or a refusal in plain
     *  words. The delegate runs as its own agent session
     *  under the same approvals ladder and BLOCKED floor;
     *  its outcome comes back through subagentReport. */
    public JSONObject spawnSubagent(String id, String name,
                                    String prompt, boolean background) {
        try {
            JSONObject c = extraBase("subagent_spawn");
            c.put("id", id == null ? "" : id);
            c.put("note", name == null ? "" : name);
            c.put("text", prompt == null ? "" : prompt);
            c.put("background", background);
            return sendExtra(c);
        } catch (Exception e) {
            return null;
        }
    }

    /** Reports a subagent's activity step (step non-null)
     *  or its finished outcome (step null). */
    public JSONObject subagentReport(String id, String step,
                                     boolean ok, String output) {
        try {
            JSONObject c = extraBase("subagent_report");
            c.put("id", id == null ? "" : id);
            if (step != null) {
                c.put("step", step);
            } else {
                c.put("allow", ok);
                c.put("text", output == null ? "" : output);
            }
            return sendExtra(c);
        } catch (Exception e) {
            return null;
        }
    }

    /** The subagent status report for one id, or for the
     *  whole chat when id is null. */
    public JSONObject subagentStatus(String id) {
        try {
            JSONObject c = extraBase("subagent_status");
            if (id != null) c.put("id", id);
            return sendExtra(c);
        } catch (Exception e) {
            return null;
        }
    }

    /** Asks one subagent to stop; the main run and the
     *  other subagents keep working. */
    public JSONObject subagentStop(String id) {
        try {
            JSONObject c = extraBase("subagent_stop");
            c.put("id", id == null ? "" : id);
            return sendExtra(c);
        } catch (Exception e) {
            return null;
        }
    }

    /** Sets this run's goal: the core answers with the
     *  kickoff message the goal's first turn sends. */
    public JSONObject goalSet(String text) {
        try {
            JSONObject c = extraBase("goal_set");
            c.put("text", text == null ? "" : text);
            return sendExtra(c);
        } catch (Exception e) {
            return null;
        }
    }

    /** The goal's current state, in words and as JSON. */
    public JSONObject goalStatus() {
        try {
            return sendExtra(extraBase("goal_status"));
        } catch (Exception e) {
            return null;
        }
    }

    /** Builds the judge check for the goal: the caller
     *  runs the judge model call on the returned messages
     *  plus the judge prompt, then hands the reply to
     *  goalCheck. The judge is a model verdict, never a
     *  timer. */
    public JSONObject goalCheckRequest() {
        try {
            return sendExtra(extraBase("goal_check_request"));
        } catch (Exception e) {
            return null;
        }
    }

    /** Hands the judge's reply back: a continue verdict
     *  answers goal_continue with the saved continuation
     *  message that starts the next turn on its own. */
    public JSONObject goalCheck(String judgeReply) {
        try {
            JSONObject c = extraBase("goal_check");
            c.put("text", judgeReply == null ? "" : judgeReply);
            return sendExtra(c);
        } catch (Exception e) {
            return null;
        }
    }

    /** Resumes a blocked or paused goal; the answer
     *  carries the resume message. */
    public JSONObject goalResume() {
        try {
            return sendExtra(extraBase("goal_resume"));
        } catch (Exception e) {
            return null;
        }
    }

    /** Clears the goal. */
    public JSONObject goalClear() {
        try {
            return sendExtra(extraBase("goal_clear"));
        } catch (Exception e) {
            return null;
        }
    }

    JSONObject sendCommand(String name, String note) {
        try {
            JSONObject c = new JSONObject();
            c.put("command", name);
            if (note != null && !note.isEmpty()) c.put("note", note);
            String out = Core.nativeAgentCommand(handle, c.toString());
            if (out == null || out.isEmpty()) return null;
            return new JSONObject(out);
        } catch (Exception e) {
            Core.nativeDiag("agent run: command " + name + " failed: " + e);
            return null;
        }
    }

    // ---- Shared action plumbing (used by AgentDriver) ------------

    /** Pulses, tool events, assembly, and plan carried on every
     *  action land in their homes before the action is driven. */
    /** The checkpoint's task budget record on an action,
     *  or null when the action carries no checkpoint budget. */
    private static JSONObject checkpointBudget(JSONObject action) {
        JSONObject checkpoint = action.optJSONObject("checkpoint");
        return checkpoint == null ? null
            : checkpoint.optJSONObject("task_budget");
    }

    /** The checkpoint's usage rows on an action (0.36.145),
     *  or null when the action carries no checkpoint rows. */
    private static JSONArray checkpointUsageRows(JSONObject action) {
        JSONObject checkpoint = action.optJSONObject("checkpoint");
        return checkpoint == null ? null
            : checkpoint.optJSONArray("usage_rows");
    }

    void onActionPrelude(JSONObject action) {
        if (action == null) return;
        // Apply each action object's prelude exactly once.
        // A command answer (pause, resume, stop, plan
        // approval or rejection, a tool ask answer) is
        // preluded by its command method, and when that
        // answer is drivable the same object is also stored
        // in injectedAction, so the driver calls this method
        // on it again when it drives it. Without this guard
        // the action's tool_events delta would be appended
        // to the run record and fired to the UI twice. The
        // check and the record of it are one step under
        // lock, because the command call runs on the UI
        // thread and the driver call on the driver thread.
        synchronized (lock) {
            if (preludeAppliedFor == action) return;
            preludeAppliedFor = action;
        }
        // NG18: a retracted draft. The core flags the
        // call_model action that follows the retraction;
        // the streamed draft bubble comes down here,
        // before the corrected answer streams.
        if (action.optBoolean("draft_discarded", false)) {
            Core.nativeDiag("agent run: draft discarded by a post-answer nudge");
            fireDraftDiscarded();
        }
        JSONArray pulses = action.optJSONArray("pulses");
        if (pulses != null) {
            for (int i = 0; i < pulses.length(); i++) {
                String p = pulses.optString(i, "");
                if (!p.isEmpty()) {
                    try { Core.nativePulse(p); } catch (Throwable ignored) {}
                }
            }
        }
        JSONObject assembly = action.optJSONObject("assembly");
        if (assembly != null && thread != null) {
            RunStore.putAssemblyJson(ctx, thread.id, assembly.toString());
        }
        JSONArray events = action.optJSONArray("tool_events");
        if (events != null && events.length() > 0) {
            try {
                JSONArray stored = record.optJSONArray("toolEvents");
                if (stored == null) stored = new JSONArray();
                for (int i = 0; i < events.length(); i++) {
                    JSONObject ev = events.optJSONObject(i);
                    if (ev == null) continue;
                    stored.put(ev);
                    // KG26: a task tool event links the
                    // child run into the parent record's
                    // children array (the RunStore shape
                    // has carried the field since the run
                    // record landed; this is its first
                    // writer).
                    if ("task".equals(ev.optString("name",
                            ev.optString("tool", "")))) {
                        try {
                            String childId = childIdForTaskEvent(ev);
                            if (childId != null
                                    && !childId.isEmpty()) {
                                JSONArray children =
                                    record.optJSONArray("children");
                                if (children == null) {
                                    children = new JSONArray();
                                }
                                boolean held = false;
                                for (int c = 0; c < children.length();
                                        c++) {
                                    if (childId.equals(
                                            children.optString(c, ""))) {
                                        held = true;
                                    }
                                }
                                if (!held) {
                                    children.put(childId);
                                    record.put("children", children);
                                }
                                // The run record law's other
                                // half: every child named on a
                                // parent must itself hold a
                                // RunStore record, terminal
                                // with its ending written, or
                                // the parent gate will not let
                                // the parent be called
                                // finished. Refresh every
                                // child's record from the
                                // core's subagent runs export
                                // each time this loop runs, so
                                // a background child that ends
                                // later is accounted for at
                                // the parent's settle.
                                JSONArray all = record
                                    .optJSONArray("children");
                                if (all != null) {
                                    for (int c = 0; c < all.length();
                                            c++) {
                                        upsertChildRunRecord(
                                            all.optString(c, ""),
                                            record);
                                    }
                                }
                            }
                        } catch (Exception e) {
                            Core.nativeDiag("agent run: child link "
                                + "stamp failed: " + e);
                        }
                    }
                    // One diag line per stored event, proof
                    // only: no argument values ever land in
                    // the diagnostics.
                    String evName = ev.optString("name",
                        ev.optString("tool", ""));
                    String evProof = ev.optString("proof", "");
                    boolean evOk = ev.has("ok")
                        ? ev.optBoolean("ok", true)
                        : !"error".equals(ev.optString("status", ""));
                    Core.nativeDiag("tool " + evName + ": " + evProof
                        + " (" + (evOk ? "ok" : "error") + ")");
                    fireToolEvent(ev);
                }
                record.put("toolEvents", stored);
                RunStore.update(ctx, record);
            } catch (Exception e) {
                Core.nativeDiag("agent run: tool event store failed: " + e);
            }
        }
        // The step records (0.36.144) ride the same delta
        // road into the same record: one per settled step,
        // appended in order, so the run surface can render
        // per-step rows, segments, and failure marks from
        // the record exactly as it does the tool events.
        JSONArray stepRecords = action.optJSONArray("step_records");
        if (stepRecords != null && stepRecords.length() > 0) {
            try {
                JSONArray storedSteps = record.optJSONArray("stepRecords");
                if (storedSteps == null) storedSteps = new JSONArray();
                for (int i = 0; i < stepRecords.length(); i++) {
                    JSONObject rec = stepRecords.optJSONObject(i);
                    if (rec != null) storedSteps.put(rec);
                }
                record.put("stepRecords", storedSteps);
                RunStore.update(ctx, record);
            } catch (Exception e) {
                Core.nativeDiag("agent run: step record store failed: "
                    + e);
            }
        }
        JSONArray plan = action.optJSONArray("plan");
        if (plan != null && plan.length() > 0) {
            try {
                record.put("plan", plan);
                RunStore.update(ctx, record);
            } catch (Exception ignored) {}
        }
        // NG15: an action's task budget record rides into
        // the run record, and a budget pause's reason rides
        // with it, so the record shows the plain reason and
        // the spent totals after the run is gone.
        JSONObject taskBudget = action.optJSONObject("task_budget");
        if (taskBudget == null && checkpointBudget(action) != null) {
            taskBudget = checkpointBudget(action);
        }
        if (taskBudget != null) {
            try {
                record.put("taskBudget", taskBudget);
                String reason = action.optString("reason", "");
                if (!reason.isEmpty()) {
                    record.put("taskBudgetReason", reason);
                }
                RunStore.update(ctx, record);
            } catch (Exception ignored) {}
        }
        // 0.36.145: an action's per-request usage rows ride
        // into the run record the same way, so the reply's
        // cache pill and its card read real rows after the
        // run is gone, and the live record carries them
        // while the run is still going.
        JSONArray usageRows = action.optJSONArray("usage_rows");
        if (usageRows == null) usageRows = checkpointUsageRows(action);
        if (usageRows != null && usageRows.length() > 0) {
            try {
                record.put("usageRows", usageRows);
                RunStore.update(ctx, record);
            } catch (Exception ignored) {}
        }
        JSONObject checkpoint = action.optJSONObject("checkpoint");
        if (checkpoint != null
                && checkpoint.has("compaction_no_progress_count")) {
            try {
                record.put("compactionNoProgressCount",
                    checkpoint.optLong("compaction_no_progress_count", 0));
                RunStore.update(ctx, record);
            } catch (Exception ignored) {}
        }
        // The terminal failed action for the compaction
        // no-progress class carries the count at the limit
        // as its own top-level field, because that action's
        // checkpoint is the clear marker and carries no
        // count. Copy an action-level count into the record
        // whenever an action carries one, so the record's
        // field always agrees with its failMessage.
        if (action.has("compaction_no_progress_count")) {
            try {
                record.put("compactionNoProgressCount",
                    action.optLong("compaction_no_progress_count", 0));
                RunStore.update(ctx, record);
            } catch (Exception ignored) {}
        }
    }

    // ---- Heartbeat ------------------------------------------------

    /** The heartbeat interval for a live run, from the core's
     *  run heartbeat setting through nativeRunHeartbeatMs.
     *  A 0, a negative value, or a failed read falls back to
     *  5000 ms, and the fallback is stated in the diagnostics
     *  when the read itself failed. */
    private long runHeartbeatIntervalMs() {
        try {
            long v = Core.nativeRunHeartbeatMs();
            if (v > 0) return v;
        } catch (Throwable t) {
            Core.nativeDiag("agent run: run heartbeat interval "
                + "read failed, falling back to 5000 ms: "
                + t.getClass().getSimpleName());
        }
        return 5000L;
    }

    private boolean heartbeatOn = false;

    private final Runnable heartbeatTick = new Runnable() {
        @Override public void run() {
            if (!heartbeatOn || !active || ended) {
                heartbeatOn = false;
                return;
            }
            try {
                if (record != null) {
                    record.put("heartbeatMs",
                        System.currentTimeMillis());
                    RunStore.update(ctx, record);
                }
            } catch (Exception ignored) {}
            // Refresh the run UI on the same beat, so the run
            // bar's elapsed time on the current step stays
            // live while a step runs quietly.
            if (cb != null) cb.onRunState(state, step);
            ui.postDelayed(this, runHeartbeatIntervalMs());
        }
    };

    /** Starts the record heartbeat for this run. Called once
     *  at run start; the loop stops itself at settle through
     *  stopHeartbeatLoop in endSessionOnce. */
    void startHeartbeatLoop() {
        if (heartbeatOn) return;
        heartbeatOn = true;
        ui.postDelayed(heartbeatTick, runHeartbeatIntervalMs());
    }

    void stopHeartbeatLoop() {
        heartbeatOn = false;
        ui.removeCallbacks(heartbeatTick);
    }

    void setState(final String s, final int st) {
        state = s;
        step = st;
        try {
            if (record != null) {
                String rs = STATE_PAUSING.equals(s) || STATE_STOPPING.equals(s)
                    ? RunStore.STATE_RUNNING : s;
                if (STATE_WAITING.equals(s)) rs = RunStore.STATE_WAITING;
                if (STATE_PAUSED.equals(s)) rs = RunStore.STATE_PAUSED;
                record.put("state", rs);
                RunStore.update(ctx, record);
            }
        } catch (Exception ignored) {}
        if (cb != null) {
            ui.post(new Runnable() {
                @Override public void run() { cb.onRunState(s, st); }
            });
        }
    }

    void fireLive(final String full) {
        if (cb == null) return;
        ui.post(new Runnable() {
            @Override public void run() { cb.onLiveText(full); }
        });
    }

    void fireToolEvent(final JSONObject ev) {
        if (cb == null) return;
        ui.post(new Runnable() {
            @Override public void run() { cb.onToolEvent(ev); }
        });
    }

    /** The live speed pill (0.36.144): the rate from the
     *  door's real completion count over the step's
     *  elapsed time. No rate exists when either input is
     *  not real, and then nothing fires. */
    void fireSpeed(long completionTokens, long elapsedMs) {
        if (cb == null) return;
        long rate = net.itak.phoneagent.runui.SpeedPill
            .tokensPerSecond(completionTokens, elapsedMs);
        if (rate < 0) return;
        final String label =
            net.itak.phoneagent.runui.SpeedPill.label(rate);
        ui.post(new Runnable() {
            @Override public void run() { cb.onSpeedPill(label); }
        });
    }

    /** The live write card's input (0.36.144): the calls
     *  assembled so far in the current step. */
    void fireLiveToolCalls(final String toolCallsJson) {
        if (cb == null) return;
        ui.post(new Runnable() {
            @Override public void run() {
                cb.onLiveToolCalls(toolCallsJson);
            }
        });
    }

    /** The parked tool ask currently waiting for an
     *  answer (Phase 21 step 4): kept so a refusal, an
     *  expiry, or a deferral can hold its prepared work
     *  as a draft. Cleared when the answer is sent. */
    JSONObject pendingToolAsk = null;

    void fireToolAsk(final JSONObject action) {
        pendingToolAsk = action;
        if (cb == null) return;
        ui.post(new Runnable() {
            @Override public void run() { cb.onToolAsk(action); }
        });
    }

    // ---- Pending-approval notification (0.36.143) ----
    //
    // When a run parks on an approval ask and the user
    // is not looking at the run, a notification carries
    // the ask to them; tapping it lands on the waiting
    // card. The surface is general (every tool ask and
    // plan approvals ride it, the non-waivable asks
    // included); the decision lives in
    // ApprovalNoticePolicy and the rendering in
    // ApprovalNotifier. The notification is cancelled
    // when the answer lands (answerToolAsk, approvePlan,
    // rejectPlan) and when the run settles
    // (endSessionOnce).

    /** True while this runner's posted ask notification
     *  is standing, so the cancel fires once. */
    private boolean askNoticePosted = false;

    /** A tool ask just parked (the driver's park path):
     *  notify when the policy says the user needs
     *  carrying to the card. */
    void noteToolAskWaiting(JSONObject action) {
        JSONObject prompt = action == null
            ? null : action.optJSONObject("prompt");
        String title = prompt == null
            ? "" : prompt.optString("title", "");
        String tool = action == null
            ? "" : action.optString("tool", "");
        maybePostAskNotice(ApprovalNoticePolicy.toolAskText(
            title, tool));
    }

    /** A plan approval just parked: notify on the same
     *  policy as a tool ask. */
    void notePlanWaiting() {
        maybePostAskNotice(ApprovalNoticePolicy.planText());
    }

    private void maybePostAskNotice(String text) {
        try {
            JSONObject approvals = UiSettings.approvalsJson();
            // A failed settings read leaves the switch
            // at its shipped default, on.
            boolean enabled = approvals == null
                || approvals.optBoolean("approval_notify", true);
            // "Looking" means the activity in front
            // right now (CurrentActivity, cleared on
            // pause) IS this thread's conversation
            // screen. The front-conversation record
            // alone names the screen the user last
            // stood in, which stays set while the app
            // sits in the background, exactly the case
            // this notification exists for.
            boolean looking = thread != null && thread.id != null
                && CurrentActivity.get()
                    == App.conversationFor(thread.id);
            boolean interactive = ScreenGate.isInteractive(ctx);
            if (!ApprovalNoticePolicy.shouldNotify(enabled,
                    looking, interactive)) {
                return;
            }
            ApprovalNotifier.post(ctx, threadId(), text);
            askNoticePosted = true;
            Core.nativeDiag("approval notification: posted "
                + "for a waiting ask");
        } catch (Throwable t) {
            Core.nativeDiag("approval notification: post "
                + "decision failed: "
                + t.getClass().getSimpleName());
        }
    }

    /** Cancel the standing ask notification, once. */
    void clearAskNotice() {
        if (!askNoticePosted) return;
        askNoticePosted = false;
        ApprovalNotifier.cancel(ctx);
    }

    /** Whether `action` is the tool ask this runner is
     *  still parked on (identity: the parked object
     *  itself). The conversation screen asks this
     *  before re-presenting a held ask on return. */
    boolean isAskWaiting(JSONObject action) {
        return action != null && pendingToolAsk == action;
    }

    void fireDraftDiscarded() {
        if (cb == null) return;
        ui.post(new Runnable() {
            @Override public void run() { cb.onDraftDiscarded(); }
        });
    }

    void firePlanReady(final JSONArray plan, final String planText) {
        if (cb == null) return;
        ui.post(new Runnable() {
            @Override public void run() { cb.onPlanReady(plan, planText); }
        });
    }

    void fireFinished(final JSONObject summary) {
        if (cb == null) return;
        ui.post(new Runnable() {
            @Override public void run() { cb.onRunFinished(summary); }
        });
    }

    void fireFailed(final String cls, final String msg) {
        if (cb == null) return;
        ui.post(new Runnable() {
            @Override public void run() { cb.onRunFailed(cls, msg); }
        });
    }

    /** Ends the native session exactly once and unregisters. */
    void endSessionOnce() {
        if (ended) return;
        ended = true;
        active = false;
        clearAskNotice();
        stopHeartbeatLoop();
        // Carried D run-level seam: every settle path (finished,
        // failed, stopped) flows through here exactly once, so
        // IDLE is set here and nowhere else in the run layer.
        // failLocally runs only before active = true, so it
        // never set WORKING and must not set IDLE.
        GenerationState.set(GenerationState.State.IDLE);
        Core.nativeDiag("agent run: generation state set to "
            + "IDLE at run settle (run-level seam, carried D)");
        disarmHandsIfArmed();
        if (handle != 0) {
            try { Core.nativeAgentEnd(handle); } catch (Throwable ignored) {}
            handle = 0;
        }
        if (thread != null) App.get(ctx).clearAgentRunner(thread.id, this);
    }
}
