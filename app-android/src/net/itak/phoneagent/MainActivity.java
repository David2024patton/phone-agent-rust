package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.Bundle;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.TextView;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The chat screen for one thread. This activity only renders: the
 * header (model name and the quick menu button; the thinking
 * control lives in the model picker since 0.36.4),
 * the status and download rows, the message list, and the
 * composer. The App owns the ChatEngine (execution), the
 * ChatRunner owns the thread state and persistence, and the
 * provider layer under the engine owns the model.
 *
 * Opened with EXTRA_THREAD_ID it reopens a stored thread and
 * renders its messages; without it, it is a fresh chat and the
 * runner creates the thread on first send. The live model session
 * starts fresh either way.
 *
 * The first-run model pick and privacy step live in
 * OnboardingActivity, launched from here when no model is chosen
 * and none is downloaded yet.
 */
public class MainActivity extends Activity {
    public static final String EXTRA_THREAD_ID = "thread_id";
    /** Intent extra: the message index inside the opened thread
     *  to scroll to and highlight once its bubbles exist (the
     *  drawer message search hit anchor). Absent or negative
     *  means no scroll. */
    public static final String EXTRA_MESSAGE_INDEX = "message_index";
    /** Intent extra: open on a Code thread; sends run the agent. */
    public static final String EXTRA_CODE_THREAD = "code_thread";
    /**
     * Intent extra: an initial message to send on the opened
     * thread as soon as its model is ready, through the same
     * send path a typed message takes (the agent run on a Code
     * thread, ChatRunner.send on a plain one). The home
     * surface's suggestion cards and composer ride it.
     */
    public static final String EXTRA_RUN_TEXT = "run_text";
    /** Intent extra: the run text came from the home surface's
     *  explore card, not from typing. The empty workspace stop
     *  is scoped to this flag, so typed text that happens to
     *  read the same as the card still runs for real. */
    public static final String EXTRA_FROM_EXPLORE_CARD = "from_explore_card";
    /** Intent extra: this open came from the
     *  pending-approval notification's tap (0.36.143):
     *  a run on the opened thread is waiting on an
     *  approval ask, and the waiting card is
     *  re-presented on resume. */
    public static final String EXTRA_WAITING_ASK = "waiting_ask";

    /** The answer given locally, with no model run, when the
     *  explore card is tapped and the workspace is empty: the
     *  app states the state it already knows instead of
     *  burning a run to summarize an empty folder. */
    static final String EXPLORE_EMPTY_STOP =
        "Your workspace is empty, so there is nothing to explore yet. "
        + "Files the model builds for you live in this folder, and nothing has been built here yet. "
        + "To get started, turn on Write in the Tools screen, then ask for something to be built here, like the landing page card. "
        + "Repositories are separate: the GitHub tools work on your repos, not in this folder.";

    /** The red Stop fill for the composer button during a run. */
    private static final int RUN_STOP_BG = 0xFFB3261E;

    private static final int REQ_ONBOARDING = 7;
    /** Activity result codes for the attach system picks. */
    private static final int REQ_ATTACH_IMAGE = 21;
    private static final int REQ_ATTACH_AUDIO = 22;
    private static final int REQ_ATTACH_FILE = 23;
    private static final String READY_TEXT =
        "Ready. The brain is on this phone now. Say hello.";
    /** Estimate divisor for reply token counts, per drift 01. */
    private static final int CHARS_PER_TOKEN_ESTIMATE = 4;
    /** Middle dot joining duration and finish time in a meta row. */
    private static final String META_SEPARATOR = " \u00B7 ";
    /** The compact header (0.36.13, David's call: smaller):
     *  40 dp tall with 36 dp buttons, scoped to this header
     *  only. The shared UiTheme.ICON_BTN stays 44 for the
     *  composer and every other button in the app. Matches
     *  HomeSurface's top bar, its matched pair since 0.36.4. */
    private static final int HEADER_H = 40;
    private static final int HEADER_BTN = 36;

    private TextView status;
    private TextView modelName;
    private ChatLog chatLog;
    private BottomNav bottomNav;
    private TextView currentReply;
    /** The live speed pill (0.36.144): a small label in the
     *  message flow showing the current reply's rate from
     *  the door's real reported counts, updated in place
     *  while the reply streams and removed when it settles.
     *  Null whenever no pill is on screen. */
    private TextView speedPillView;
    /** The live write card (0.36.144): the card showing a
     *  file being written while its call's arguments are
     *  still streaming, removed when the call settles into
     *  its tool card. Null whenever no card is on screen. */
    private View writeCardView;
    private EditText input;
    private View sendBtn;
    private View lockBtn;
    private ImageView lockIcon;
    private Button dlBtn;
    private ProgressBar progress;
    private Button chooseBtn;
    private FindBar findBar;

    private ChatEngine engine;
    private ChatRunner runner;
    /** The composer's dictation controller (Phase 13 part
     *  one), built with the composer and bound to its input. */
    private VoiceController voiceController;
    /** The mic button's glyph, tinted while dictation runs. */
    private ImageView micIcon;
    /** The thread loaded in onCreate, kept so the plus sheet
     *  host can name the open thread before (and if) the
     *  runner holds one. */
    private ChatStore.ThreadData openThreadData;
    /** The thread id this screen stands registered under
     *  in App's live conversation registry (0.36.135), so
     *  onDestroy removes exactly its own entry. */
    private String registeredThreadId;
    /** Attachments picked for the next message, copied into the
     *  draft media folder and shown as chips above the composer
     *  until the send moves them into the thread's folder. */
    private final List<MediaItems.Item> pendingMedia = new ArrayList<>();
    /** The extracted text of each pending file attachment,
     *  keyed by the item's draft path: the FileAttach.Ready
     *  the importer produced, held until the send folds it
     *  into the message as inline blocks. */
    private final java.util.Map<String, FileAttach.Ready> pendingFileTexts =
        new java.util.HashMap<>();
    private LinearLayout attachBar;
    /** The skill attached to this conversation from the
     *  picker sheet or the slash list (KG32), or null.
     *  Attaching is composer state only: the send
     *  composes "/name note" through
     *  Core.nativeSkillAttachCompose and the existing
     *  slash loader loads it, the same path a typed
     *  slash name takes. The chip in the attach bar
     *  shows "/name" plus the source word, and tapping
     *  its close clears the attachment. */
    private String attachedSkill = null;
    private String attachedSkillSource = "";
    /** The slash list docked over the composer (KG32). */
    private SlashSkillList slashList;
    /** The snippets slash list (KG33), docked over the
     *  composer while a slash word is typed. */
    private SnippetSlashList snippetSlashList;
    private AgentRunner agentRunner;
    /** The approval ask this screen is holding for its
     *  run (0.36.143): set when the ask parks, cleared
     *  when it is answered. An ask that parks while the
     *  screen is not in front (backgrounded, screen off)
     *  is held here and re-presented on resume, which
     *  is also where the pending-approval
     *  notification's tap lands. */
    private JSONObject waitingAskAction;
    /** Whether waitingAskAction's card is on screen
     *  now, so a resume never stacks a second card. */
    private boolean waitingAskShown;
    /** Whether this screen is between onResume and
     *  onPause: the ask card shows only in front. */
    private boolean activityResumed;
    /** The hands emergency stop receiver: a HANDS_STOP
     *  broadcast stops the live run through the same path as
     *  the on-screen Stop button. Registered in onCreate,
     *  unregistered in onDestroy. */
    private final BroadcastReceiver handsStopReceiver =
        new BroadcastReceiver() {
            @Override public void onReceive(Context context,
                                            Intent intent) {
                onHandsStopBroadcast();
            }
        };
    private boolean codeThread = false;
    private String pendingRunText = null;
    private boolean pendingFromExploreCard = false;
    private LinearLayout runBar;
    private TextView runStateText;
    private TextView runPauseBtn;
    private TextView runStopBtn;
    private String runState = "";
    // The environment request card (0.36.140): above
    // the composer beside the status strip, present
    // only while a run's environment request stands
    // unanswered. Its decisions live in
    // LinuxEnvCardPolicy; these fields are its
    // transient state.
    private LinearLayout envCard;
    private TextView envCardText;
    private TextView envInstallBtn;
    private TextView envDismissBtn;
    private boolean envInstalling = false;
    private boolean envJustInstalled = false;
    private String envFailure = null;
    private View planCardView;
    private TextView planMarkView;
    private boolean modelReady = false;
    private boolean busy = false;
    /** KG3 (0.36.65): the entry to restore after a one-turn
     *  retry-with-another-model turn settles, or null when
     *  no retry turn is in flight. The chat's own model is
     *  never written by a retry; only this in-memory entry
     *  changes, and it changes back. */
    private ModelEntry retryRestoreEntry;
    /** KG3: the global provider selection as it stood
     *  before the retry picker opened (provider id, model
     *  id, pinned flag). The picker sheet writes a remote
     *  pick into the global selection itself, so a retry
     *  snapshots it on open and restoreRetryEntry writes
     *  it back when the retry turn settles: the retry
     *  lends the model for one turn and leaves the global
     *  selection exactly as it found it. */
    private String retryStoreId = "";
    private String retryStoreModel = "";
    private boolean retryStorePinned = false;
    private boolean retryStoreSnapshot = false;
    /** KG3: a regenerate waiting on the retry model's
     *  engine load to finish. */
    private boolean pendingRegenerateAfterLoad;
    /** KG3: the stamp line of the latest reply, captured
     *  when that reply settled (live) or read back from
     *  its answer version record (restored). A regenerate
     *  archives the current answer under this stamp, so
     *  the version keeps the name of the model that
     *  actually produced it. */
    private String lastReplyStamp = "";
    private boolean onboardingShowing = false;
    private boolean loadStarted = false;
    private ModelEntry selected;
    private final List<ModelEntry> models = new ArrayList<>();

    private volatile boolean animating = false;
    private boolean animRunning = false;
    private int animDots = 0;

    private final android.os.Handler poller =
        new android.os.Handler(android.os.Looper.getMainLooper());

    // ---- Diagnostics ---------------------------------------------

    private File stepFile() { return new File(getFilesDir(), "last-step.txt"); }

    private void diag(String msg) {
        Core.nativeDiag(msg);
    }

    private String readFile(File f) {
        try {
            return new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8).trim();
        } catch (Exception e) {
            return "";
        }
    }

    // ---- Hosts for sheets and menus --------------------------------

    /** The plus sheet host: picks go to the attach picker,
     *  and the open thread is the runner's thread when the
     *  runner holds one, else the thread loaded in onCreate,
     *  so the sheet resolves this chat's own model pick. */
    private final PlusSheet.Host plusHost = new PlusSheet.Host() {
        @Override public void onAttach(String kind) {
            launchAttachPicker(kind);
        }
        @Override public void onAttachSkill() {
            SkillAttachSheet.show(MainActivity.this,
                name -> attachSkill(name));
        }
        @Override public ChatStore.ThreadData openThread() {
            if (runner != null && runner.thread() != null) {
                return runner.thread();
            }
            return openThreadData;
        }
    };

    private final QuickMenu.Host quickHost = new QuickMenu.Host() {
        @Override public void onFindInChat() {
            if (findBar != null) findBar.show();
        }
        @Override public void onOpenPermissions() {
            PermissionsSheet.show(MainActivity.this,
                MainActivity.this::refreshLockBtn);
        }
        @Override public void onOpenPicker() { openPicker(); }
    };

    private final ModelPickerSheet.Callback pickerCallback =
        new ModelPickerSheet.Callback() {
            @Override public void onPick(ModelEntry e) {
                applyPick(e, false);
            }
            @Override public void onPickForChat(ModelEntry e) {
                applyPick(e, true);
            }
            @Override public void onUseGlobalModel() {
                revertToGlobalSelection();
            }
            @Override public void onDownload(ModelEntry e) {
                launchOnboarding(true);
            }
        };

    /**
     * Settles one picker pick on this screen. A global pick
     * (perChat false) runs the global writes exactly as before:
     * recents, and the saved local selection for a local model
     * (a remote pick leaves that alone, so it still names the
     * last local model for the failure fallback and the local
     * restore). A per-chat pick runs none of those writes: the
     * sheet already stored the thread override, and the global
     * selection stays untouched.
     *
     * Either way the screen then settles on the effective pick
     * for the open chat, resolved through ModelScope: the thread
     * override when one is set, else the pick just made. The
     * engine loads when the effective pick is not what it holds.
     */
    private void applyPick(ModelEntry e, boolean perChat) {
        UiSettings.pushRecent(MainActivity.this,
            e.isRemote() ? e.id : e.fileName);
        if (!perChat && !e.isRemote()) saveSelection(e.fileName);
        ModelEntry effective = e;
        if (runner != null && runner.thread() != null) {
            ModelEntry resolved = ModelScope.resolve(this,
                runner.thread(), e, models);
            if (resolved != null) effective = resolved;
        }
        selected = effective;
        if (runner != null) runner.setSelected(effective);
        refreshHeader();
        if (engine.current() == null
                || !effective.id.equals(engine.current().id)) {
            loadStarted = true;
            setStatus(loadStatusFor(effective));
            startEngineLoad();
        }
    }

    /** The loading status line for an entry, remote or local. */
    private String loadStatusFor(ModelEntry e) {
        return e.isRemote()
            ? "Loading " + e.title + " from " + e.providerName + "..."
            : "Model on phone (" + e.title + "). Loading it...";
    }

    /**
     * The "Use the global model" settle: the sheet has already
     * cleared the thread override, so this chat reverts to the
     * global active selection (ModelScope.globalEntry) and loads
     * it when the engine holds something else. When the global
     * selection cannot be built synchronously (a remote
     * selection whose model must be fetched), the existing
     * restore flows run instead, exactly as at launch.
     */
    private void revertToGlobalSelection() {
        ModelEntry g = ModelScope.globalEntry(this, models);
        if (g == null) {
            if (!tryRemoteRestore()) enterLocalFromState();
            return;
        }
        selected = g;
        if (runner != null) runner.setSelected(g);
        refreshHeader();
        dlBtn.setVisibility(View.GONE);
        chooseBtn.setVisibility(View.GONE);
        if (engine.current() == null
                || !g.id.equals(engine.current().id)) {
            loadStarted = true;
            setStatus(loadStatusFor(g));
            startEngineLoad();
        }
    }

    private final ChatRunner.RunnerUi runnerUi = new ChatRunner.RunnerUi() {
        @Override public void onUserMessage(String text) {
            chatLog.addUser(text, "", lastUserIndex());
        }
        @Override public void onUserMessage(String text, String mediaJson) {
            chatLog.addUser(text, mediaJson, lastUserIndex());
        }
        @Override public void onThreadReloaded() {
            runOnUiThread(() -> {
                chatLog.clearMessages();
                if (runner != null && runner.thread() != null) {
                    renderThread(runner.thread());
                }
            });
        }
        @Override public void onReplyStart() {
            busy = true;
            refreshSendEnabled();
            currentReply = chatLog.addAssistant();
        }
        @Override public void onSpeedPill(final String label) {
            runOnUiThread(() -> showSpeedPill(label));
        }
        @Override public void onReplyPiece(final String fullTextSoFar) {
            runOnUiThread(() -> {
                if (currentReply != null) {
                    // Live rendering (0.36.139): pieces go
                    // through the segment renderer, so a
                    // fence becomes its box as it opens
                    // instead of raw code on the bubble.
                    chatLog.renderStreaming(currentReply,
                        fullTextSoFar);
                    chatLog.scrollToBottom();
                }
            });
        }
        @Override public void onReplyDone(final String finalText,
                                          final boolean ok,
                                          final long durationMs) {
            runOnUiThread(() -> {
                busy = false;
                stopThinkAnim();
                hideSpeedPill();
                if (currentReply != null) {
                    // Finished reply: swap the plain streaming
                    // view for the rich rendering (code chips and
                    // code block cards) in the same spot.
                    chatLog.renderReply(currentReply, finalText);
                }
                long secs = Math.round(durationMs / 1000.0);
                String finish = timeText(System.currentTimeMillis());
                ChatLog.MetaInfo info = new ChatLog.MetaInfo();
                info.timeLine = secs + "s" + META_SEPARATOR + finish;
                // The meta line is the reply's own stamp: the
                // producing model the runner recorded on the
                // stored message (ServedStamp, captured by the
                // engine from the provider that served the
                // turn). It is never rebuilt from the screen's
                // current selection: that was the 0.36.61
                // defect, where a thread's replies were stamped
                // from whatever model the screen or the thread
                // record happened to name at render time. The
                // engine's own capture is the fallback when no
                // stored message carries the stamp.
                String stamp = "";
                ChatStore.Msg doneMsg = null;
                ChatStore.ThreadData doneThread = runner.thread();
                if (doneThread != null) {
                    info.saveThreadId = doneThread.id;
                    info.saveThreadTitle = doneThread.title;
                    for (int i = doneThread.messages.size() - 1; i >= 0; i--) {
                        ChatStore.Msg m = doneThread.messages.get(i);
                        if (ChatRunner.ROLE_ASSISTANT.equals(m.role)) {
                            info.saveAnsweredMs = m.tsMs;
                            stamp = m.modelLine == null
                                ? "" : m.modelLine;
                            doneMsg = m;
                            break;
                        }
                    }
                }
                if (stamp.isEmpty()) {
                    stamp = engine.lastTurnModelLine();
                }
                info.modelLine = stamp;
                // KG3 ServedStamp re-point (landing of
                // 0.36.65 onto the 0.36.61 base): the reply's
                // answer version is recorded under the same
                // stamp the meta line carries, the message's
                // own stored ServedStamp read above (with the
                // engine capture as its fallback), never
                // recomputed from the current selection. A
                // later regenerate archives the answer under
                // this stamp.
                lastReplyStamp = stamp;
                // List-price cost estimate for a provider turn,
                // only when the stream reported usage and the
                // catalog can price the answering model at above
                // zero; the suffix is empty otherwise (local
                // turns, routed turns, free and unpriced models),
                // so nothing is appended for them.
                info.modelLine += CatalogRows.estimateSuffix(
                    engine.lastTurnProviderKey(),
                    engine.lastTurnModelId(),
                    engine.lastTurnInTokens(),
                    engine.lastTurnOutTokens());
                String title = stamp.isEmpty()
                    ? (selected != null ? selected.title
                        : "Unknown model")
                    : stamp;
                info.detail = replyDetail(title, finish,
                    "Took " + secs + "s", finalText, selected, doneMsg);
                info.pillLine = "Took " + secs + "s";
                info.copyText = finalText;
                // KG3: record the settled reply as its
                // turn's current answer version, under the
                // stamp captured above, and give the meta
                // row its version actions. A failed turn
                // stores a failure note, not a version, so
                // only a settled reply lands here. The
                // thread fields were already filled from
                // doneThread above (0.36.61 base).
                if (ok && doneThread != null && info.saveAnsweredMs > 0) {
                    AnswerVersions.setCurrent(MainActivity.this,
                        doneThread.id, latestGroupKey(doneThread),
                        finalText, lastReplyStamp, info.saveAnsweredMs);
                if (doneThread != null) {
                    for (int fi = doneThread.messages.size() - 1; fi >= 0; fi--) {
                        ChatStore.Msg fm = doneThread.messages.get(fi);
                        if (ChatRunner.ROLE_ASSISTANT.equals(fm.role)) {
                            info.forkThreadId = doneThread.id;
                            info.forkIndex = fi;
                            break;
                        }
                    }
                }
                }
                fillVersionInfo(info, doneThread);
                chatLog.addMeta(info);
                setStatus(READY_TEXT);
                refreshSendEnabled();
                if (ok && VoiceConfig.get().speechOutEnabled) {
                    speakReply(finalText);
                }
                // KG3: a retry-with-another-model turn has
                // settled, so the chat's own model comes
                // back before anything else reads the
                // selection. The thread's recorded model
                // was never touched.
                restoreRetryEntry();
                if (!ok) maybeOfferLocalFallback();
            });
        }
        @Override public void onPhase(final int phase) {
            runOnUiThread(() -> {
                if (phase == ChatRunner.PHASE_THINKING) {
                    startThinkAnim();
                } else if (phase == ChatRunner.PHASE_ANSWERING) {
                    stopThinkAnim();
                    setStatus("Answering...");
                } else {
                    stopThinkAnim();
                }
            });
        }
    };

    // ---- Answer versions (KG3) ---------------------------------------

    /** The group key of a thread's latest turn: the
     *  timestamp of its last user message, the identity
     *  every version of that turn's answer shares. 0 when
     *  the thread holds no user message. */
    private static long latestGroupKey(ChatStore.ThreadData thread) {
        if (thread == null) return 0;
        for (int i = thread.messages.size() - 1; i >= 0; i--) {
            ChatStore.Msg m = thread.messages.get(i);
            if (m != null && ChatRunner.ROLE_USER.equals(m.role)) {
                return m.tsMs;
            }
        }
        return 0;
    }

    /**
     * Give one meta row its KG3 version actions: the
     * Regenerate and Retry with another model buttons,
     * labelled from the named settings, and the version
     * switcher data when the latest turn holds two or
     * more versions. Called only for the latest reply's
     * row (live settle and thread restore alike); every
     * other reply's row stays exactly as before. The
     * master switch off leaves the row untouched.
     */
    private void fillVersionInfo(ChatLog.MetaInfo info,
                                 ChatStore.ThreadData thread) {
        if (info == null || thread == null) return;
        AnswerVersions.Config cfg = AnswerVersions.config(this);
        if (!cfg.enabled) return;
        info.versionActions = true;
        info.regenerateLabel = cfg.regenerateLabel;
        info.retryModelLabel = cfg.retryModelLabel;
        info.versionCountFormat = cfg.countFormat;
        info.versionPreviousLabel = cfg.previousLabel;
        info.versionNextLabel = cfg.nextLabel;
        List<AnswerVersions.Version> versions = AnswerVersions.list(
            this, thread.id, latestGroupKey(thread));
        if (versions.size() >= 2) {
            info.versionIds = new ArrayList<>();
            for (AnswerVersions.Version v : versions) {
                info.versionIds.add(v.id);
                if (v.current) info.currentVersionId = v.id;
            }
        }
    }

    /** The version row's Regenerate tap: archive the
     *  current answer under its captured stamp and answer
     *  the latest question again on the chat's own model. */
    private void onRegenerateReply() {
        if (runner == null || busy) return;
        // The old reply block comes off the column first:
        // the runner adds the replacement bubble
        // synchronously inside regenerateLatest, so dropping
        // after the call would take the new bubble with it.
        chatLog.dropAfterLastUser();
        runner.regenerateLatest(lastReplyStamp, false);
    }

    /** The version row's Retry with another model tap:
     *  the picker opens in its threadless form, so a pick
     *  writes no thread override; the sheet does write a
     *  remote pick into the global selection, so the
     *  current global selection is snapshotted here and
     *  restored when the retry turn settles. The pick
     *  only lends its model to the one retry turn. */
    private void onRetryWithAnotherModel() {
        if (runner == null || busy || runner.thread() == null) return;
        retryStoreId = ProviderStore.activeId(this);
        retryStoreModel = ProviderStore.activeModel(this);
        retryStorePinned = ProviderStore.activePinned(this);
        retryStoreSnapshot = true;
        ModelPickerSheet.show(this, models,
            selected == null ? "" : selected.fileName, selected,
            retryPickerCallback);
    }

    private final ModelPickerSheet.Callback retryPickerCallback =
        new ModelPickerSheet.Callback() {
            @Override public void onPick(ModelEntry e) {
                beginRetryWithModel(e);
            }
            @Override public void onDownload(ModelEntry e) {
                launchOnboarding(true);
            }
        };

    /**
     * Start the one-turn retry on the picked model: the
     * chat's current entry is kept aside, the picked
     * entry loads, and when the load lands the regenerate
     * runs pinned to that entry (no silent fallback, so
     * the answer really comes from the picked model).
     * Picking the model already loaded regenerates at
     * once. The thread's model and the recents are never
     * written; the sheet's own global-selection write is
     * rolled back at settle by restoreRetryEntry.
     */
    private void beginRetryWithModel(ModelEntry e) {
        if (runner == null || e == null) return;
        if (engine.current() != null && e.id.equals(engine.current().id)) {
            retryRestoreEntry = selected;
            selected = e;
            runner.setSelected(e);
            chatLog.dropAfterLastUser();
            runner.regenerateLatest(lastReplyStamp, true);
            return;
        }
        retryRestoreEntry = selected;
        selected = e;
        runner.setSelected(e);
        refreshHeader();
        pendingRegenerateAfterLoad = true;
        loadStarted = true;
        setStatus(loadStatusFor(e));
        startEngineLoad();
    }

    /**
     * Bring the chat's own model back after a retry turn
     * (or after the retry model's load failed): the entry
     * kept aside becomes the selection again and reloads
     * when the engine holds the retry model. No-op when
     * no retry is in flight.
     */
    private void restoreRetryEntry() {
        if (retryRestoreEntry == null) return;
        ModelEntry restore = retryRestoreEntry;
        retryRestoreEntry = null;
        if (retryStoreSnapshot) {
            // Roll the picker's global-selection write
            // back to the snapshot taken when the retry
            // picker opened, pinned flag included, so the
            // next launch restores the chat's own model,
            // not the retry model (the 0.36.65 proof found
            // active_model left on the retry model after a
            // relaunch).
            retryStoreSnapshot = false;
            if (retryStorePinned) {
                ProviderStore.setActivePinned(this,
                    retryStoreId, retryStoreModel);
            } else {
                ProviderStore.setActive(this,
                    retryStoreId, retryStoreModel);
            }
        }
        selected = restore;
        if (runner != null) runner.setSelected(restore);
        refreshHeader();
        if (restore != null && (engine.current() == null
                || !restore.id.equals(engine.current().id))) {
            loadStarted = true;
            setStatus(loadStatusFor(restore));
            startEngineLoad();
        }
    }

    /**
     * The switcher's pick: swap the thread's latest reply
     * for the picked version (its own text, its own
     * timestamp), mark that version current, and reopen
     * the thread so the whole screen, meta stamp
     * included, renders the version that is now current.
     * The version that was showing stays in the store as
     * an archived version, so switching is lossless both
     * ways.
     */
    private void onSwitchVersion(String targetId) {
        ChatStore.ThreadData thread = runner != null
            ? runner.thread() : null;
        if (thread == null || targetId == null || busy) return;
        AnswerVersions.Version target = null;
        for (AnswerVersions.Version v : AnswerVersions.list(
                this, thread.id, latestGroupKey(thread))) {
            if (targetId.equals(v.id)) target = v;
        }
        if (target == null) {
            diag("versions: switch target " + targetId
                + " is no longer stored for thread " + thread.id);
            return;
        }
        boolean swapped = false;
        for (int i = thread.messages.size() - 1; i >= 0; i--) {
            ChatStore.Msg m = thread.messages.get(i);
            if (m != null && !ChatRunner.ROLE_USER.equals(m.role)) {
                thread.messages.set(i, new ChatStore.Msg(
                    m.role, target.text, target.answeredMs, m.mediaJson));
                swapped = true;
                break;
            }
        }
        if (!swapped) {
            diag("versions: thread " + thread.id
                + " holds no reply to switch");
            return;
        }
        ChatStore.save(this, thread);
        AnswerVersions.markCurrent(this, targetId);
        Intent reopen = new Intent(this, MainActivity.class);
        reopen.putExtra(EXTRA_THREAD_ID, thread.id);
        startActivity(reopen);
        finish();
    }

    // ---- Agent run surface ------------------------------------------

    /** Plan mode is the UiSettings switch the QuickMenu row
     *  flips; runs read it here so there is one source. */
    private boolean isPlanModeOn() {
        return UiSettings.planMode(this);
    }

    /**
     * One dual planning pick resolved to an entry, through the
     * same path ModelScope resolves a per-chat override: the
     * stored (providerId, modelId) pair rides a scratch thread
     * into ModelScope.entryFor, so a remote pick rebuilds from
     * its ProviderStore record and a local pick finds its file
     * in the catalog. Null when the pick is unset, and null with
     * ModelScope's diagnostic when it names something gone;
     * either way the caller falls back to the chat's entry.
     */
    private ModelEntry dualPickEntry(String providerId, String modelId) {
        if (providerId == null || providerId.isEmpty()) return null;
        ChatStore.ThreadData probe = new ChatStore.ThreadData();
        probe.providerId = providerId;
        probe.modelId = modelId == null ? "" : modelId;
        return ModelScope.entryFor(this, probe, models);
    }

    private boolean isCodeSend() {
        if (codeThread) return true;
        ChatStore.ThreadData t = runner != null ? runner.thread() : null;
        if (t != null) return RunStore.isCodeThread(this, t.id);
        String tid = getIntent() != null
            ? getIntent().getStringExtra(EXTRA_THREAD_ID) : null;
        return tid != null && RunStore.isCodeThread(this, tid);
    }

    private AgentRunner ensureAgentRunner() {
        ChatStore.ThreadData t = runner != null ? runner.thread() : null;
        if (t != null) {
            AgentRunner live = App.agentRunnerFor(t.id);
            if (live != null) agentRunner = live;
        }
        if (agentRunner == null) {
            agentRunner = new AgentRunner(this, engine, agentCallbacks);
        }
        return agentRunner;
    }

    private final AgentRunner.Callbacks agentCallbacks =
        new AgentRunner.Callbacks() {
            @Override public void onRunState(String state, int step) {
                runState = state;
                busy = agentRunner != null && agentRunner.isActive();
                refreshRunControls(step);
                // A run that needed the environment
                // raises its request as it settles; the
                // card refresh rides the same beat
                // (0.36.140).
                refreshEnvCard();
            }
            @Override public void onLiveText(String fullTextSoFar) {
                if (currentReply == null) {
                    currentReply = chatLog.addAssistant();
                }
                // Live rendering (0.36.139), same road as
                // the chat runner's pieces.
                chatLog.renderStreaming(currentReply,
                    fullTextSoFar);
                chatLog.scrollToBottom();
            }
            @Override public void onDraftDiscarded() {
                // NG18: a post-answer nudge retracted the
                // streamed draft; pull its bubble back so
                // only the corrected answer stays on screen.
                if (currentReply != null) {
                    chatLog.removeBubble(currentReply);
                    currentReply = null;
                }
            }
            @Override public void onToolEvent(JSONObject event) {
                // The call settled: its live write card
                // leaves and the finished tool card lands.
                hideWriteCard();
                JSONArray events = new JSONArray();
                events.put(event);
                chatLog.addRunView(RunRender.toolRows(
                    MainActivity.this, null, events));
            }
            @Override public void onSpeedPill(String label) {
                showSpeedPill(label);
            }
            @Override public void onLiveToolCalls(String toolCallsJson) {
                showLiveWriteCard(toolCallsJson);
            }
            @Override public void onPlanReady(JSONArray plan, String planText) {
                showPlanApproval(plan, planText);
            }
            @Override public void onToolAsk(final JSONObject action) {
                // The ask is held on this screen first
                // (0.36.143): shown at once when the
                // screen is in front and interactive,
                // otherwise held and re-presented on
                // resume, with the pending-approval
                // notification carrying it to the user
                // meanwhile (the runner posts it on the
                // park path). Spoken approval is not
                // approval: with the screen off the ask
                // waits, unanswered. The ask's own expiry
                // timer lives in ApprovalPrompt and starts
                // only when the prompt shows, and the core
                // acts only on the decision word this
                // callback sends, so a held ask cannot
                // expire unseen.
                waitingAskAction = action;
                waitingAskShown = false;
                if (!ScreenGate.isInteractive(MainActivity.this)) {
                    Core.nativeDiag("approval ask held: screen is"
                        + " off, spoken approval is not approval");
                    ScreenGate.whenScreenOn(MainActivity.this, () -> {
                        if (isFinishing() || isDestroyed()) return;
                        showWaitingAsk();
                    });
                    return;
                }
                if (activityResumed) {
                    showWaitingAsk();
                } else {
                    Core.nativeDiag("approval ask held: the "
                        + "conversation is not in front");
                }
            }
            @Override public void onRunFinished(JSONObject recordSummary) {
                // The run settled: no ask can still be
                // waiting on it (0.36.143).
                waitingAskAction = null;
                waitingAskShown = false;
                finishRunUi(recordSummary, true);
            }
            @Override public void onRunFailed(String className, String message) {
                waitingAskAction = null;
                waitingAskShown = false;
                finishRunUi(null, false);
                setStatus("Run failed: " + message);
            }
        };

    /**
     * Show the held approval ask's card, once (0.36.143).
     * Called when the ask parks in front of the user,
     * when the screen comes back on over a held ask, on
     * resume, and on the pending-approval notification's
     * tap landing. The runner must still be parked on
     * this exact ask: an ask answered or settled since
     * it parked shows nothing. Answering clears the
     * hold before the decision goes to the runner.
     */
    private void showWaitingAsk() {
        final JSONObject action = waitingAskAction;
        if (action == null || waitingAskShown) return;
        if (isFinishing() || isDestroyed()) return;
        // The card shows only in front: a caller that
        // fires early (the screen-on hook lands before
        // the resume) leaves the ask held, and onResume
        // presents it.
        if (!activityResumed) return;
        final AgentRunner runner = agentRunner;
        if (runner == null || !runner.isAskWaiting(action)) {
            waitingAskAction = null;
            return;
        }
        waitingAskShown = true;
        ApprovalPrompt.show(this, action, decision -> {
            if (waitingAskAction == action) {
                waitingAskAction = null;
                waitingAskShown = false;
            }
            runner.answerToolAsk(decision,
                System.currentTimeMillis() / 1000);
        });
    }

    private void showPlanApproval(JSONArray plan, String planText) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.addView(RunRender.planSteps(this, plan));
        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        TextView runBtn = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ACCENT, true);
        runBtn.setText("Run this plan");
        runBtn.setPadding(UiTheme.dp(this, 8), UiTheme.dp(this, 8),
            UiTheme.dp(this, 8), UiTheme.dp(this, 8));
        runBtn.setOnClickListener(v -> {
            markPlanAnswered("Plan approved");
            if (agentRunner != null) agentRunner.approvePlan();
        });
        buttons.addView(runBtn);
        TextView noBtn = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        noBtn.setText("Do not run it");
        noBtn.setPadding(UiTheme.dp(this, 8), UiTheme.dp(this, 8),
            UiTheme.dp(this, 8), UiTheme.dp(this, 8));
        noBtn.setOnClickListener(v -> {
            markPlanAnswered("Plan not run");
            if (agentRunner != null) agentRunner.rejectPlan("");
        });
        buttons.addView(noBtn);
        card.addView(buttons);
        planMarkView = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        planMarkView.setVisibility(View.GONE);
        card.addView(planMarkView);
        planCardView = card;
        chatLog.addRunView(card);
    }

    private void markPlanAnswered(String line) {
        if (planMarkView != null) {
            planMarkView.setText(line);
            planMarkView.setVisibility(View.VISIBLE);
        }
    }

    /** Show or update the live speed pill (0.36.144): one
     *  small pill in the flow, its text replaced as the
     *  door's reported counts grow. */
    private void showSpeedPill(String label) {
        if (label == null || label.isEmpty()) return;
        if (speedPillView == null) {
            speedPillView = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_TEXT, true);
            speedPillView.setBackground(UiTheme.pill(this,
                UiTheme.COLOR_SELECT_SLATE));
            int h = UiTheme.dp(this, 10);
            int v = UiTheme.dp(this, 4);
            speedPillView.setPadding(h, v, h, v);
            chatLog.addRunView(speedPillView);
        }
        speedPillView.setText(label);
    }

    /** Remove the speed pill: its reply has settled. */
    private void hideSpeedPill() {
        if (speedPillView != null) {
            chatLog.removeRunView(speedPillView);
            speedPillView = null;
        }
    }

    /**
     * Show or refresh the live write card (0.36.144) from
     * the calls assembled so far: the latest write-family
     * call's draft is the card. A call set with no write
     * call leaves the screen as it is.
     */
    private void showLiveWriteCard(String toolCallsJson) {
        if (toolCallsJson == null || toolCallsJson.isEmpty()) return;
        try {
            JSONArray calls = new JSONArray(toolCallsJson);
            net.itak.phoneagent.runui.WritePreview.Draft draft = null;
            for (int i = calls.length() - 1; i >= 0; i--) {
                JSONObject call = calls.optJSONObject(i);
                if (call == null) continue;
                String name = call.optString("name", "");
                if (!net.itak.phoneagent.runui.WritePreview
                        .isWriteTool(name)) {
                    continue;
                }
                draft = net.itak.phoneagent.runui.WritePreview.parse(
                    name, call.optString("arguments", ""));
                if (draft != null) break;
            }
            if (draft == null) return;
            View card = net.itak.phoneagent.runui.WriteCard.build(
                this, draft);
            if (writeCardView != null) {
                chatLog.removeRunView(writeCardView);
            }
            writeCardView = card;
            chatLog.addRunView(card);
        } catch (Exception ignored) {}
    }

    /** Remove the live write card: its call has settled. */
    private void hideWriteCard() {
        if (writeCardView != null) {
            chatLog.removeRunView(writeCardView);
            writeCardView = null;
        }
    }

    /** Settles the run surface: rich final text, run cards from
     *  the record, and the controls back to their idle shape. */
    private void finishRunUi(JSONObject recordSummary, boolean ok) {
        busy = false;
        stopThinkAnim();
        hideSpeedPill();
        hideWriteCard();
        ChatStore.ThreadData t = agentRunner != null
            ? agentRunner.thread() : null;
        JSONObject rec = recordSummary;
        if (rec == null && t != null) rec = RunStore.forThread(this, t.id);
        String runFinalText = "";
        if (currentReply != null && t != null && !t.messages.isEmpty()) {
            ChatStore.Msg last = t.messages.get(t.messages.size() - 1);
            if (ChatRunner.ROLE_ASSISTANT.equals(last.role)) {
                chatLog.renderReply(currentReply, last.text);
                runFinalText = last.text;
            }
        }
        currentReply = null;
        if (rec != null) {
            // 0.36.145: the cache pill and its card sit
            // directly under the finished reply, ahead of
            // the run's own rows, the original's position.
            View cache = net.itak.phoneagent.runui.CacheFooter
                .fromRecord(this, rec, false);
            if (cache != null) chatLog.addRunView(cache);
            View thoughts = RunRender.thoughtsRow(this, rec);
            if (thoughts != null) chatLog.addRunView(thoughts);
            JSONArray plan = rec.optJSONArray("plan");
            if (plan != null && plan.length() > 0) {
                chatLog.addRunView(RunRender.planSteps(this, plan));
            }
            chatLog.addRunView(RunRender.toolRows(this, rec));
            chatLog.addRunView(RunRender.runCards(this, rec));
        }
        runState = "";
        refreshRunControls(0);
        refreshSendEnabled();
        setStatus(READY_TEXT);
        if (ok && !runFinalText.isEmpty()
                && VoiceConfig.get().speechOutEnabled) {
            speakReply(runFinalText);
        }
    }

    /**
     * Speaks one reply through TtsSpeaker, the manual speak
     * button and the speak-replies switch sharing this path.
     * When the speaker is unavailable its plain-words reason
     * is the answer, shown as a popup, never inline.
     */
    private void speakReply(final String text) {
        if (text == null || text.trim().isEmpty()) return;
        TtsSpeaker speaker = TtsSpeaker.get(this);
        speaker.ensureReady(s -> {
            if (!s.speak(text)) {
                String reason = s.unavailableReason();
                if (reason == null || reason.isEmpty()) {
                    reason = "Speech is not ready yet.";
                }
                if (!isFinishing()) {
                    new AlertDialog.Builder(MainActivity.this)
                        .setMessage(reason)
                        .setPositiveButton("OK", null)
                        .show();
                }
            }
        });
    }

    private String runStateLabel(String state, int step) {
        if (AgentRunner.STATE_WAITING.equals(state)) {
            return "Waiting for your approval";
        }
        if (AgentRunner.STATE_PAUSED.equals(state)) return "Paused";
        if (AgentRunner.STATE_PAUSING.equals(state)) return "Pausing...";
        if (AgentRunner.STATE_STOPPING.equals(state)) return "Stopping...";
        // A step in flight shows how long it has been running,
        // from the step start the runner holds, refreshed on
        // the runner's heartbeat beat.
        long stepStarted = agentRunner != null
            ? agentRunner.stepStartedMs : 0;
        if (stepStarted > 0) {
            long secs = Math.max(0,
                (System.currentTimeMillis() - stepStarted) / 1000);
            return "Working, step " + Math.max(1, step)
                + ", for " + secs + "s";
        }
        return "Working, step " + Math.max(1, step);
    }

    /** Rebuild the environment request card from the
     *  live facts (0.36.140): the standing request,
     *  the environment's enabled flag and state word,
     *  and the card's own transient flags, decided by
     *  LinuxEnvCardPolicy. Called on resume and on
     *  every run state change, so a request a run
     *  raises shows on the settle that follows it. */
    private void refreshEnvCard() {
        if (envCard == null) return;
        org.json.JSONObject o = LinuxEnv.status();
        boolean enabled = o != null
            && o.optBoolean("enabled", false);
        String state = o == null ? "" : o.optString("state", "");
        boolean pending = LinuxEnv.requestPending();
        int mode = LinuxEnvCardPolicy.decide(pending, enabled,
            state, envInstalling, envJustInstalled,
            envFailure != null);
        if (mode == LinuxEnvCardPolicy.HIDE) {
            envCard.setVisibility(View.GONE);
            return;
        }
        envCard.setVisibility(View.VISIBLE);
        int buttons = LinuxEnvCardPolicy.buttonsVisible(mode)
            ? View.VISIBLE : View.GONE;
        envInstallBtn.setVisibility(buttons);
        envDismissBtn.setVisibility(buttons);
        switch (mode) {
            case LinuxEnvCardPolicy.INSTALLING: {
                String line = LinuxEnv.progressLine();
                envCardText.setText(line.isEmpty()
                    ? "Installing the Linux environment..."
                    : line);
                break;
            }
            case LinuxEnvCardPolicy.FAILED:
                envCardText.setText(envFailure);
                break;
            case LinuxEnvCardPolicy.READY:
                envCardText.setText(LinuxEnvCardPolicy.textFor(
                    mode, state));
                // The ready line shows once; the next
                // refresh decides from the facts again.
                envJustInstalled = false;
                break;
            default:
                envCardText.setText(LinuxEnvCardPolicy.textFor(
                    mode, state));
                break;
        }
    }

    /** The card's Install tap (0.36.140): run the core
     *  set through the one install routine, with the
     *  card showing progress, the ready line on a
     *  landing, and the failure words (with both
     *  buttons back) on a failure. */
    private void installEnvFromCard() {
        if (envInstalling) return;
        envInstalling = true;
        envFailure = null;
        refreshEnvCard();
        LinuxEnv.installAsync("core", new LinuxEnv.InstallCallback() {
            @Override
            public void onProgress(final String line) {
                runOnUiThread(() -> refreshEnvCard());
            }

            @Override
            public void onDone(final boolean ok,
                    final String detail) {
                runOnUiThread(() -> {
                    envInstalling = false;
                    if (ok) {
                        envJustInstalled = true;
                    } else {
                        envFailure = detail;
                    }
                    refreshEnvCard();
                });
            }
        });
    }

    private void refreshRunControls(int step) {
        boolean active = agentRunner != null && agentRunner.isActive();
        if (runBar != null) {
            runBar.setVisibility(active ? View.VISIBLE : View.GONE);
            if (active && runStateText != null) {
                runStateText.setText(runStateLabel(runState, step));
            }
            if (active && runPauseBtn != null) {
                boolean paused = AgentRunner.STATE_PAUSED.equals(runState);
                runPauseBtn.setText(paused ? "Resume" : "Pause");
            }
        }
        if (sendBtn != null) {
            if (active) {
                sendBtn.setBackground(UiTheme.pill(this, RUN_STOP_BG));
                sendBtn.setContentDescription("Stop");
                sendBtn.setEnabled(true);
                sendBtn.setAlpha(1f);
                sendBtn.setOnClickListener(v -> {
                    if (agentRunner != null) agentRunner.stop();
                });
                if (input != null) input.setHint("Queue message");
            } else {
                sendBtn.setBackground(UiTheme.pill(this,
                    UiTheme.COLOR_ACCENT));
                sendBtn.setContentDescription("Send message");
                sendBtn.setOnClickListener(v -> sendMessage());
                if (input != null) input.setHint("Message\u2026");
            }
        }
        if (active) setStatus(runStateLabel(runState, step));
        if (active) startToolProgressPoll();
        else {
            toolProgressPolling = false;
            toolProgressShown = "";
        }
    }

    /** Tool install progress on the run bar (0.36.142):
     *  while a run is active, poll the environment
     *  progress line (the same snapshot the doors read)
     *  and show it on the run state text while a
     *  pkg_install is running, so the install's phase,
     *  current package, and counts reach the run card.
     *  The full run surface is part D of the series;
     *  this is the progress value's road onto the bar
     *  that exists. The poll follows the download
     *  poll's shape and stops with the run. */
    private boolean toolProgressPolling;
    private String toolProgressShown = "";

    private void startToolProgressPoll() {
        if (toolProgressPolling) return;
        toolProgressPolling = true;
        poller.postDelayed(this::pollToolProgressTick, 600);
    }

    private void pollToolProgressTick() {
        if (!toolProgressPolling) return;
        boolean active = agentRunner != null && agentRunner.isActive();
        if (!active) {
            toolProgressPolling = false;
            toolProgressShown = "";
            return;
        }
        String line = LinuxEnv.progressLine();
        if (!line.isEmpty()) {
            if (!line.equals(toolProgressShown)) {
                toolProgressShown = line;
                if (runStateText != null) {
                    runStateText.setText("Installing packages: " + line);
                }
            }
        } else if (!toolProgressShown.isEmpty()) {
            toolProgressShown = "";
            refreshRunControls(0);
        }
        poller.postDelayed(this::pollToolProgressTick, 600);
    }

    /** The HANDS_STOP broadcast settle: when a run is going,
     *  stop it through the same call the UI Stop button and
     *  the composer stop button make. No run going means the
     *  broadcast changes nothing. */
    private void onHandsStopBroadcast() {
        if (agentRunner != null && agentRunner.isActive()) {
            agentRunner.stop();
        }
    }

    private boolean startAgentRun(String text) {
        AgentRunner ar = ensureAgentRunner();
        AgentRunner.Options o = new AgentRunner.Options();
        o.mode = isPlanModeOn() ? AgentRunner.MODE_PLAN : AgentRunner.MODE_ACT;
        int rung = UiSettings.rung(this);
        o.planAutoApproved = rung == UiSettings.RUNG_FULL_AUTO
            || rung == UiSettings.RUNG_FULL_ACCESS;
        o.planningEntry = selected;
        o.executionEntry = selected;
        o.dualPlanning = UiSettings.dualPlanning(this);
        if (o.dualPlanning) {
            // Each phase runs on its stored pick when one
            // resolves; an unset or stale pick leaves that
            // phase on the chat's effective entry, set above.
            ModelEntry planPick = dualPickEntry(
                UiSettings.planningProvider(this),
                UiSettings.planningModel(this));
            if (planPick != null) o.planningEntry = planPick;
            ModelEntry execPick = dualPickEntry(
                UiSettings.executionProvider(this),
                UiSettings.executionModel(this));
            if (execPick != null) o.executionEntry = execPick;
            diag("agent run dual planning: planning="
                + (planPick != null ? planPick.id : "chat model")
                + " execution="
                + (execPick != null ? execPick.id : "chat model"));
        }
        ChatStore.ThreadData t = runner != null ? runner.thread() : null;
        currentReply = null;
        boolean started = ar.start(t, text, o);
        if (started) {
            chatLog.addUser(text);
            busy = true;
            runState = AgentRunner.STATE_RUNNING;
            refreshRunControls(1);
        }
        return started;
    }

    /** True only when the core's workspace snapshot parses
     *  and reports zero files. Fail open: any exception, a
     *  null snapshot, or a missing count returns false, so a
     *  broken snapshot never stops a run. The failure is
     *  logged by name only, with no snapshot values. */
    private boolean workspaceIsEmpty() {
        try {
            String json = Core.nativeWorkspaceSnapshotJson();
            if (json == null) {
                Core.nativeDiag("workspace: snapshot returned null, "
                    + "explore stop not applied");
                return false;
            }
            return new JSONObject(json).optLong("file_count", -1) == 0;
        } catch (Throwable t) {
            Core.nativeDiag("workspace: snapshot read failed ("
                + t.getClass().getSimpleName()
                + "), explore stop not applied");
            return false;
        }
    }

    /** The explore card on an empty workspace, answered
     *  locally: no AgentRunner.start and no RunStore record,
     *  so no model run is burned summarizing an empty folder.
     *  The card text and the plain answer are appended to the
     *  opened thread and rendered into the chat log the way
     *  the live paths render a finished exchange, and the
     *  busy and run state stay untouched because nothing
     *  started. */
    private void stopExploreOnEmptyWorkspace(String text) {
        ChatStore.ThreadData t = runner != null ? runner.thread() : null;
        if (t == null) t = openThreadData;
        if (t != null) {
            if (ChatStore.DEFAULT_TITLE.equals(t.title)) {
                t.title = ChatStore.titleFor(text);
            }
            t.messages.add(new ChatStore.Msg(
                ChatRunner.ROLE_USER, text, System.currentTimeMillis()));
            t.messages.add(new ChatStore.Msg(
                ChatRunner.ROLE_ASSISTANT, EXPLORE_EMPTY_STOP,
                System.currentTimeMillis()));
            ChatStore.save(this, t);
        }
        chatLog.addUser(text);
        TextView reply = chatLog.addAssistant();
        chatLog.renderReply(reply, EXPLORE_EMPTY_STOP);
        Core.nativeDiag("workspace: explore card stopped before a run, "
            + "the workspace is empty");
    }

    // ---- Lifecycle ---------------------------------------------------

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);

        Thread.setDefaultUncaughtExceptionHandler((t, e) -> {
            diag("JAVA CRASH: " + e);
            android.os.Process.killProcess(android.os.Process.myPid());
        });
        diag("app start, android " + android.os.Build.VERSION.RELEASE
            + ", device " + android.os.Build.MODEL);
        String lastStep = readFile(stepFile());
        if (lastStep.startsWith("CRASH")) {
            diag("previous run: " + lastStep);
        }

        engine = App.get(this).engine();
        // The chat screen's list is the library list: the model
        // picker it opens is a library surface, so the paired
        // multimodal entry is listed and selectable here. The
        // first-run chooser keeps the chooser rows (load()).
        models.addAll(ModelCatalog.loadLibrary(this));

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        // The one bottom bar law (0.36.131): the bar is a
        // sibling under the content in an unpadded shell,
        // the exact shape HomeActivity, PalsActivity,
        // CrewsActivity, and SettingsActivity all use, so
        // the bar's bounds are identical on every surface.
        // This screen used to add the bar inside the
        // padded root above, which inset it by PAD_ROOT on
        // both sides and floated it over a bottom pad: a
        // visibly different bar from every other surface.
        LinearLayout shell = new LinearLayout(this);
        shell.setOrientation(LinearLayout.VERTICAL);
        shell.setBackgroundColor(UiTheme.COLOR_BG);
        shell.addView(root, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        root.addView(buildHeader());

        dlBtn = UiTheme.primaryButton(this, "Download model (2.7 GB)");
        root.addView(dlBtn);

        chooseBtn = UiTheme.secondaryButton(this, "Choose a model");
        chooseBtn.setVisibility(View.GONE);
        chooseBtn.setOnClickListener(v -> launchOnboarding(true));
        root.addView(chooseBtn);

        progress = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        progress.setMax(1000);
        progress.setVisibility(View.GONE);
        progress.setProgressTintList(
            android.content.res.ColorStateList.valueOf(UiTheme.COLOR_ACCENT));
        root.addView(progress);

        chatLog = new ChatLog(this);
        chatLog.setVersionListener(new ChatLog.VersionListener() {
            @Override public void onRegenerate() {
                onRegenerateReply();
            }
            @Override public void onRetryWithModel() {
                onRetryWithAnotherModel();
            }
            @Override public void onSwitchVersion(String targetId) {
                // Qualified on purpose: the unqualified name
                // resolves to this listener's own method and
                // recursed to a stack overflow on the first
                // switcher tap (0.36.65 emulator proof).
                MainActivity.this.onSwitchVersion(targetId);
            }
        });
        chatLog.setUserEditListener((index, visibleText) ->
            onUserMessageEdit(index, visibleText));
        chatLog.setMetaListener(new ChatLog.MetaListener() {
            @Override public void onSpeak(String text) {
                speakReply(text);
            }
            @Override public void onDetails(String detail) {
                new AlertDialog.Builder(MainActivity.this)
                    .setTitle("Reply details")
                    .setMessage(detail)
                    .setPositiveButton("Close", null)
                    .show();
            }
            @Override public void onFork(String threadId, int messageIndex) {
                requestFork(threadId, messageIndex);
            }
        });
        root.addView(chatLog.view(), new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        findBar = new FindBar(this, chatLog);
        root.addView(findBar.view());

        // Status strip: directly above the composer, present only
        // while something is running, waiting, or reporting a
        // problem. When the chat is idle there is no status line
        // on screen at all (see setStatus).
        status = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        status.setBackground(UiTheme.rounded(this, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_CARD));
        int statusPad = UiTheme.dp(this, UiTheme.GAP);
        status.setPadding(statusPad, statusPad, statusPad, statusPad);
        LinearLayout.LayoutParams statusLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        statusLp.setMargins(0, UiTheme.dp(this, UiTheme.GAP), 0,
            UiTheme.dp(this, UiTheme.GAP));
        status.setLayoutParams(statusLp);
        status.setVisibility(View.GONE);
        root.addView(status);

        // Environment request card (0.36.140): directly
        // above the composer next to the status strip,
        // gone unless a run raised an environment
        // request (see refreshEnvCard and
        // LinuxEnvCardPolicy).
        envCard = new LinearLayout(this);
        envCard.setOrientation(LinearLayout.HORIZONTAL);
        envCard.setGravity(Gravity.CENTER_VERTICAL);
        envCard.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
        int envPad = UiTheme.dp(this, UiTheme.GAP);
        envCard.setPadding(envPad, envPad, envPad, envPad);
        LinearLayout.LayoutParams envLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        envLp.setMargins(0, UiTheme.dp(this, UiTheme.GAP), 0,
            UiTheme.dp(this, UiTheme.GAP));
        envCard.setLayoutParams(envLp);
        envCard.setVisibility(View.GONE);
        envCardText = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        envCard.addView(envCardText, new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        envInstallBtn = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ACCENT, true);
        envInstallBtn.setText("Install");
        envInstallBtn.setPadding(UiTheme.dp(this, 8),
            UiTheme.dp(this, 8), UiTheme.dp(this, 8),
            UiTheme.dp(this, 8));
        envInstallBtn.setOnClickListener(v -> installEnvFromCard());
        envCard.addView(envInstallBtn);
        envDismissBtn = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, true);
        envDismissBtn.setText("Not now");
        envDismissBtn.setPadding(UiTheme.dp(this, 8),
            UiTheme.dp(this, 8), UiTheme.dp(this, 8),
            UiTheme.dp(this, 8));
        envDismissBtn.setOnClickListener(v -> {
            envFailure = null;
            envJustInstalled = false;
            LinuxEnv.dismissRequest();
            refreshEnvCard();
        });
        envCard.addView(envDismissBtn);
        root.addView(envCard);

        // Run controls on the same strip above the composer:
        // state text plus Pause/Resume and Stop while a run is
        // active on the open thread, gone otherwise.
        runBar = new LinearLayout(this);
        runBar.setOrientation(LinearLayout.HORIZONTAL);
        runBar.setGravity(Gravity.CENTER_VERTICAL);
        runBar.setVisibility(View.GONE);
        runStateText = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        runBar.addView(runStateText, new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        runPauseBtn = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ACCENT, true);
        runPauseBtn.setText("Pause");
        runPauseBtn.setPadding(UiTheme.dp(this, 8), UiTheme.dp(this, 8),
            UiTheme.dp(this, 8), UiTheme.dp(this, 8));
        runPauseBtn.setOnClickListener(v -> {
            if (agentRunner == null) return;
            if (AgentRunner.STATE_PAUSED.equals(runState)) {
                agentRunner.resume();
            } else {
                agentRunner.pause();
            }
        });
        runBar.addView(runPauseBtn);
        runStopBtn = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_WARNING, true);
        runStopBtn.setText("Stop");
        runStopBtn.setPadding(UiTheme.dp(this, 8), UiTheme.dp(this, 8),
            UiTheme.dp(this, 8), UiTheme.dp(this, 8));
        runStopBtn.setOnClickListener(v -> {
            if (agentRunner != null) agentRunner.stop();
        });
        runBar.addView(runStopBtn);
        root.addView(runBar);

        // The composer column: the attachment chips bar (only
        // visible while picked files wait to be sent) over the
        // composer bar itself.
        LinearLayout composerCol = new LinearLayout(this);
        composerCol.setOrientation(LinearLayout.VERTICAL);
        attachBar = new LinearLayout(this);
        attachBar.setOrientation(LinearLayout.HORIZONTAL);
        attachBar.setGravity(Gravity.CENTER_VERTICAL);
        attachBar.setVisibility(View.GONE);
        attachBar.setPadding(0, UiTheme.dp(this, UiTheme.GAP), 0, 0);
        composerCol.addView(attachBar);
        // The slash list docks over the composer, above
        // the attach bar (KG32): it renders while a slash
        // word is typed and hides on a pick or a send.
        slashList = new SlashSkillList(this, (name, leftover) -> {
            attachSkill(name);
            input.setText(leftover);
            input.setSelection(leftover.length());
        });
        composerCol.addView(slashList.view());
        snippetSlashList = new SnippetSlashList(this,
            (name, start, end) -> {
                // The original's pick for a snippet: the
                // slash word goes into the composer and
                // the user finishes and sends by hand.
                if (input == null) return;
                String text = input.getText().toString();
                int s = Math.max(0, Math.min(start, text.length()));
                int e = Math.max(s, Math.min(end, text.length()));
                String placed = text.substring(0, s) + "/" + name + " "
                    + text.substring(e);
                input.setText(placed);
                input.setSelection(Math.min(placed.length(),
                    s + name.length() + 2));
                if (snippetSlashList != null) snippetSlashList.hide();
            });
        composerCol.addView(snippetSlashList.view());
        composerCol.addView(buildComposer());
        root.addView(composerCol);

        // The bottom navigation bar (0.36.116) takes its own
        // space under the composer column in the shell, so
        // it can never cover the composer, and it stands in
        // the same bounds as on every other surface
        // (0.36.131, see the shell note at the root's
        // creation). A thread screen belongs to its mode's
        // section; the mark is corrected below once the
        // thread's Code flag is resolved. Section switches
        // never finish this activity, so unsent composer
        // text and any in-flight run survive them.
        boolean codeGuess = getIntent() != null
            && getIntent().getBooleanExtra(EXTRA_CODE_THREAD, false);
        bottomNav = BottomNav.attach(this, codeGuess
            ? BottomNav.Section.CODE : BottomNav.Section.ASSISTANT);
        // No in-conversation mode switching (0.36.136,
        // David's order: two different screens again). A
        // conversation's mode is fixed at its creation;
        // the bar's Assistant and Code stops are plain
        // navigation to that room's screen, exactly as on
        // every other surface, and a tap on this
        // conversation's own room is no move at all.
        shell.addView(bottomNav.view());

        setContentView(shell);

        if (lastStep.startsWith("CRASH")) {
            setStatus("Heads up: last run crashed. " + lastStep + ". The Share debug log item in Settings sends me the details.");
        }

        resolveSelection();
        refreshHeader();
        refreshLockBtn();
        refreshSendEnabled();

        // Reopen the stored thread when one was named; otherwise
        // this is a fresh chat and the runner creates the thread
        // on first send.
        ChatStore.ThreadData thread = null;
        String threadId = getIntent() != null
            ? getIntent().getStringExtra(EXTRA_THREAD_ID) : null;
        if (threadId != null && !threadId.isEmpty()) {
            thread = ChatStore.load(this, threadId);
        }
        codeThread = getIntent() != null
            && getIntent().getBooleanExtra(EXTRA_CODE_THREAD, false);
        if (!codeThread && thread != null) {
            codeThread = RunStore.isCodeThread(this, thread.id);
        }
        if (bottomNav != null) {
            bottomNav.setActive(codeThread
                ? BottomNav.Section.CODE : BottomNav.Section.ASSISTANT);
        }
        if (getIntent() != null) {
            pendingRunText = getIntent().getStringExtra(EXTRA_RUN_TEXT);
            pendingFromExploreCard = getIntent().getBooleanExtra(
                EXTRA_FROM_EXPLORE_CARD, false);
        }
        openThreadData = thread;
        // Remember this conversation as the last one open
        // (0.36.114), on the same UiSettings road the home
        // open paths write, so a cold start can reopen it.
        // The room record (0.36.135) rides the same write:
        // the conversation is remembered under the room
        // its resolved mode names.
        if (thread != null) {
            UiSettings.setLastOpenedThread(this, thread.id);
            UiSettings.setLastThreadForRoom(this, codeThread,
                thread.id);
        }
        // Carried B: resolve the thread's own model pick
        // before the runner is constructed and the thread is
        // rendered, so both start from this chat's effective
        // entry instead of the global pick. The entry is
        // resolved once here; tryOverrideRestore below runs
        // its engine-load side effect with this same entry.
        // No thread and no override keep the global selected,
        // exactly as before.
        ModelEntry overrideEntry = null;
        if (thread != null && ModelScope.hasOverride(thread)) {
            overrideEntry = ModelScope.entryFor(this, thread, models);
            if (overrideEntry != null) {
                selected = overrideEntry;
                refreshHeader();
            }
        }
        runner = new ChatRunner(this, engine, thread, selected, runnerUi);
        if (thread != null) {
            AgentRunner live = App.agentRunnerFor(thread.id);
            if (live != null) {
                agentRunner = live;
                runState = live.state();
                busy = live.isActive();
            }
            renderThread(thread);
            // A drawer message hit names the message to land
            // on: after the render the bubbles exist, so post
            // the scroll the way the other scroll calls post.
            int messageIndex = getIntent() != null
                ? getIntent().getIntExtra(EXTRA_MESSAGE_INDEX, -1) : -1;
            if (messageIndex >= 0) {
                final int targetIndex = messageIndex;
                chatLog.view().post(() -> chatLog.scrollToMessage(targetIndex));
            }
            if (agentRunner != null && agentRunner.isActive()) {
                refreshRunControls(0);
            }
            renderInterruptedRecordIfAny(thread);
        }
        maybeOfferCheckpointResume(thread);

        // A reopened thread's per-chat override restores first:
        // it is the effective pick for this chat, ahead of the
        // global selection. Otherwise a stored remote selection
        // restores when its provider record still exists, and
        // otherwise the local entry state decides, exactly as
        // before: a complete model on the phone, or a partial
        // one to resume, means the app goes straight to work,
        // and anything else is a first run handed to the
        // onboarding flow.
        if (!tryOverrideRestore(thread, overrideEntry)) {
            if (!tryRemoteRestore()) {
                enterLocalFromState();
            }
        }

        // The hands emergency stop: this app is the only
        // sender, so the receiver is not exported. The
        // three-arg form with the flag is required on API 33
        // and up (the app targets 34); older devices take the
        // two-arg form.
        IntentFilter handsStopFilter =
            new IntentFilter(HandsControl.ACTION_HANDS_STOP);
        if (android.os.Build.VERSION.SDK_INT >= 33) {
            registerReceiver(handsStopReceiver, handsStopFilter,
                Context.RECEIVER_NOT_EXPORTED);
        } else {
            registerReceiver(handsStopReceiver, handsStopFilter);
        }

        dlBtn.setOnClickListener(v -> startDownload());
    }

    /** Run survival: when a reopened thread's latest record
     *  was swept to interrupted, render that record into the
     *  chat the way finishRunUi renders a settled one: the
     *  plan steps and tool rows it holds, the Work summary
     *  shapes, and the interrupted card naming the last step.
     *  A live runner for the thread means the record is not
     *  the latest word, so nothing is rendered then. The
     *  checkpoint resume dialog stays the resume offer; this
     *  only shows what happened. */
    private void renderInterruptedRecordIfAny(
            ChatStore.ThreadData thread) {
        if (thread == null || thread.id == null) return;
        if (agentRunner != null && agentRunner.isActive()) return;
        JSONObject rec = RunStore.forThread(this, thread.id);
        if (rec == null) return;
        if (!RunStore.STATE_INTERRUPTED.equals(
                rec.optString("state", ""))) return;
        View thoughts = RunRender.thoughtsRow(this, rec);
        if (thoughts != null) chatLog.addRunView(thoughts);
        JSONArray plan = rec.optJSONArray("plan");
        if (plan != null && plan.length() > 0) {
            chatLog.addRunView(RunRender.planSteps(this, plan));
        }
        chatLog.addRunView(RunRender.toolRows(this, rec));
        chatLog.addRunView(RunRender.runCards(this, rec));
        chatLog.addRunView(RunRender.interruptedCard(this, rec));
    }

    /** Phase 9: when the opened thread holds a live run
     *  checkpoint (a job stopped mid-run, most often because
     *  the app was killed), offer to resume it where it
     *  stopped or to throw the saved state away. Only the
     *  checkpoint's step and state are read here, never its
     *  message text. A live runner for the thread, or an
     *  explicit new run riding the intent, skips the offer:
     *  both already say what happens next. */
    private void maybeOfferCheckpointResume(
            ChatStore.ThreadData thread) {
        if (thread == null || thread.id == null
            || thread.id.isEmpty() || agentRunner != null
            || (pendingRunText != null
                && !pendingRunText.isEmpty())) {
            return;
        }
        String payload;
        try {
            payload = Core.nativeMemoryCheckpointJson(thread.id);
        } catch (Throwable t) {
            return;
        }
        if (payload == null || payload.isEmpty()) {
            return;
        }
        long step = -1;
        String stateWord = "";
        try {
            JSONObject o = new JSONObject(payload);
            step = o.optLong("current_step", -1);
            stateWord = o.optString("state", "");
        } catch (Exception e) {
            return;
        }
        if ("done".equals(stateWord) || "failed".equals(stateWord)
            || "stopped".equals(stateWord)) {
            return;
        }
        String message = step > 0
            ? "A job in this chat stopped mid-run, at step "
                + step + ". Resume picks it up where it "
                + "stopped. Discard throws the saved state "
                + "away."
            : "A job in this chat stopped mid-run. Resume "
                + "picks it up where it stopped. Discard "
                + "throws the saved state away.";
        final String threadId = thread.id;
        new AlertDialog.Builder(this)
            .setTitle("Unfinished job")
            .setMessage(message)
            .setPositiveButton("Resume", (d, w) -> {
                AgentRunner.resumeNextForThread(threadId);
                Core.nativeDiag("memory: resume accepted for "
                    + "thread " + threadId);
                setStatus("This job will resume where it "
                    + "stopped on your next message.");
            })
            .setNegativeButton("Discard", (d, w) -> {
                Core.nativeMemoryDiscardCheckpoint(threadId);
                setStatus("The saved state for the "
                    + "interrupted job was thrown away.");
            })
            .show();
    }

    @Override
    protected void onResume() {
        super.onResume();
        // The room return's live-instance record (0.36.135):
        // this screen, keyed by the conversation it holds,
        // is how a room entry knows the remembered
        // conversation is still alive to be brought forward
        // untouched, and that it is the conversation the
        // user last stood in. The thread resolution is the
        // onPause chain below: the runner's thread first
        // (a fresh chat gains its thread on first send),
        // then the agent runner's, then the opened thread.
        ChatStore.ThreadData t = runner != null ? runner.thread() : null;
        if (t == null && agentRunner != null) {
            t = agentRunner.thread();
        }
        if (t == null) t = openThreadData;
        if (t != null && t.id != null && !t.id.isEmpty()) {
            registeredThreadId = t.id;
            App.registerConversation(t.id, this);
        }
        App.noteConversationResumed(this);
        // The environment request card re-decides from
        // live facts on every return (0.36.140).
        refreshEnvCard();
        // A held approval ask re-presents on return
        // (0.36.143): one that parked while this screen
        // was not in front, and the landing of the
        // pending-approval notification's tap, which
        // carries the waiting-ask flag and names the
        // thread. Adopt the runner's parked ask when
        // this screen holds none (a screen recreated by
        // the tap has no hold of its own yet).
        activityResumed = true;
        AgentRunner live = agentRunner;
        if (live == null && registeredThreadId != null) {
            live = App.agentRunnerFor(registeredThreadId);
        }
        if (waitingAskAction == null && live != null
                && getIntent() != null
                && getIntent().getBooleanExtra(
                    EXTRA_WAITING_ASK, false)) {
            waitingAskAction = live.pendingToolAsk;
            waitingAskShown = false;
        }
        if (live != null && live == agentRunner) {
            showWaitingAsk();
        }
    }

    /**
     * A new intent on the standing screen (0.36.143):
     * the pending-approval notification's tap lands
     * here when this screen is already alive. A tap
     * naming a different conversation reopens on it
     * (the version-switch pattern), so the tap lands
     * on the run that waits; a tap for this
     * conversation falls through to onResume, which
     * re-presents the waiting ask.
     */
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        if (intent == null) return;
        String target = intent.getStringExtra(EXTRA_THREAD_ID);
        String current = registeredThreadId;
        if (current == null && openThreadData != null) {
            current = openThreadData.id;
        }
        if (target != null && !target.isEmpty()
                && (current == null || !target.equals(current))) {
            Intent reopen = new Intent(this, MainActivity.class);
            reopen.putExtras(intent);
            startActivity(reopen);
            finish();
            return;
        }
        setIntent(intent);
    }

    @Override
    protected void onPause() {
        activityResumed = false;
        // Remember the conversation in front of the user
        // (0.36.114): a fresh chat only gains its thread when
        // the runner creates it on first send, after every
        // onCreate write has passed, so the pause records
        // the runner's thread too. The id only, never any
        // content, on the UiSettings road. The room record
        // (0.36.135) rides the same write, under the room
        // the conversation's current mode names.
        ChatStore.ThreadData t = runner != null ? runner.thread() : null;
        if (t == null && agentRunner != null) {
            t = agentRunner.thread();
        }
        if (t == null) t = openThreadData;
        if (t != null && t.id != null && !t.id.isEmpty()) {
            UiSettings.setLastOpenedThread(this, t.id);
            UiSettings.setLastThreadForRoom(this, codeThread, t.id);
            // The creation settle: a thread born on this
            // screen (a fresh chat's first send created it
            // here) takes the mode this screen was opened
            // in, written once when the two disagree. A
            // conversation's mode is fixed at its creation
            // (0.36.136: two screens again; the 0.36.131
            // in-conversation flip that also fed this
            // write is gone), and an existing thread's
            // record already names its mode, which is
            // where this screen's flag was resolved from,
            // so the write never moves a mode.
            if (RunStore.isCodeThread(this, t.id) != codeThread) {
                RunStore.setCodeThread(this, t.id, codeThread);
            }
        }
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        // The engine lives in App now; destroying this screen does
        // not free the loaded model.
        if (registeredThreadId != null) {
            App.clearConversation(registeredThreadId, this);
        }
        try { unregisterReceiver(handsStopReceiver); }
        catch (Throwable ignored) {}
        if (voiceController != null && voiceController.isRecording()) {
            voiceController.toggle();
        }
        stopThinkAnim();
        poller.removeCallbacksAndMessages(null);
        super.onDestroy();
    }

    // ---- Header ------------------------------------------------------

    private View iconButton(int resId, int tint, int bgColor,
                            View.OnClickListener click) {
        return iconButton(resId, tint, bgColor, click,
            UiTheme.ICON_BTN);
    }

    private View iconButton(int resId, int tint, int bgColor,
                            View.OnClickListener click, int sizeDp) {
        LinearLayout box = new LinearLayout(this);
        box.setGravity(Gravity.CENTER);
        box.setBackground(UiTheme.pill(this, bgColor));
        int s = UiTheme.dp(this, sizeDp);
        box.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        box.addView(UiTheme.iconView(this, resId, UiTheme.ICON_GLYPH, tint));
        if (click != null) box.setOnClickListener(click);
        return box;
    }

    private View headerButton(int resId, View.OnClickListener click) {
        View b = iconButton(resId, UiTheme.COLOR_TEXT,
            UiTheme.COLOR_SURFACE, click, HEADER_BTN);
        LinearLayout.LayoutParams lp =
            (LinearLayout.LayoutParams) b.getLayoutParams();
        lp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        b.setLayoutParams(lp);
        return b;
    }

    private LinearLayout buildHeader() {
        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(this, HEADER_H)));

        header.addView(iconButton(R.drawable.ic_menu, UiTheme.COLOR_TEXT,
            UiTheme.COLOR_SURFACE, v -> finish(), HEADER_BTN));

        // Model name plus chevron in the same compact pill the
        // home top bar carries: one click target for the picker.
        // The pill fits its label instead of stretching across
        // the bar (David's order, 2026-12-24); the label caps at
        // MODEL_PILL_MAX_W and ellipsizes past it.
        LinearLayout modelBox = new LinearLayout(this);
        modelBox.setOrientation(LinearLayout.HORIZONTAL);
        modelBox.setGravity(Gravity.CENTER_VERTICAL);
        modelBox.setBackground(UiTheme.pill(this,
            UiTheme.COLOR_SURFACE));
        modelBox.setPadding(UiTheme.dp(this, 10), UiTheme.dp(this, 5),
            UiTheme.dp(this, 10), UiTheme.dp(this, 5));
        LinearLayout.LayoutParams mblp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        mblp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        modelBox.setLayoutParams(mblp);
        modelName = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
        modelName.setSingleLine(true);
        modelName.setEllipsize(TextUtils.TruncateAt.END);
        modelName.setMaxWidth(UiTheme.dp(this, UiTheme.MODEL_PILL_MAX_W));
        modelBox.addView(modelName);
        modelBox.addView(UiTheme.iconView(this, R.drawable.ic_chev_down,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        modelBox.setOnClickListener(v -> openPicker());
        header.addView(modelBox);

        // Since 0.36.4 the header carries only the model
        // button and the quick menu button: the thinking
        // control lives in the model picker, and the folder
        // and GitHub shortcut buttons are gone (sign-in still
        // lives in the QuickMenu and in Settings, the
        // workspace in the Tools screen).
        header.addView(headerButton(R.drawable.ic_dots_v, v ->
            QuickMenu.show(MainActivity.this, quickHost)));

        return header;
    }

    private void refreshHeader() {
        // selected is always the effective pick for the open
        // chat (the thread override when one is set, resolved
        // through ModelScope at restore and at pick time), so
        // the pill names the model this chat actually runs, in
        // the pill label's shape: the clean model name plus
        // where it runs, Local or API, with no quant and no
        // size (ModelEntry.pillLabel).
        if (modelName == null) return;
        if (selected == null) {
            modelName.setText("No model");
        } else {
            modelName.setText(selected.pillLabel());
        }
    }

    private void openPicker() {
        // With an open thread the picker gets it, so its scope
        // chip is live and This chat picks can land on the
        // thread. A fresh chat has no thread yet, so the picker
        // opens in its threadless form and every pick is global.
        ChatStore.ThreadData thread = runner != null
            ? runner.thread() : null;
        if (thread != null) {
            ModelPickerSheet.show(this, models,
                selected == null ? "" : selected.fileName, selected,
                thread, pickerCallback);
        } else {
            ModelPickerSheet.show(this, models,
                selected == null ? "" : selected.fileName, selected,
                pickerCallback);
        }
    }

    // ---- Composer ------------------------------------------------------

    private LinearLayout buildComposer() {
        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setBackground(UiTheme.rounded(this, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_INPUT));
        int barPad = UiTheme.dp(this, 6);
        bar.setPadding(barPad, barPad, barPad, barPad);

        View plusBtn = iconButton(R.drawable.ic_plus, UiTheme.COLOR_ON_ACCENT,
            UiTheme.COLOR_ACCENT, v ->
                PlusSheet.show(MainActivity.this, selected != null,
                    input.getText().toString(), plusHost));
        bar.addView(plusBtn);

        // Lock button: its face follows the permission rung.
        lockBtn = new LinearLayout(this);
        ((LinearLayout) lockBtn).setGravity(Gravity.CENTER);
        int lockSize = UiTheme.dp(this, UiTheme.ICON_BTN);
        LinearLayout.LayoutParams lockLp = new LinearLayout.LayoutParams(
            lockSize, lockSize);
        lockLp.leftMargin = UiTheme.dp(this, 4);
        lockBtn.setLayoutParams(lockLp);
        lockIcon = new ImageView(this);
        int glyph = UiTheme.dp(this, UiTheme.ICON_GLYPH);
        lockIcon.setLayoutParams(new LinearLayout.LayoutParams(glyph, glyph));
        ((LinearLayout) lockBtn).addView(lockIcon);
        lockBtn.setOnClickListener(v ->
            PermissionsSheet.show(MainActivity.this, this::refreshLockBtn));
        bar.addView(lockBtn);

        input = new EditText(this);
        input.setHint("Message\u2026");
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setTextSize(UiTheme.TEXT_BODY);
        input.setBackground(null);
        input.setPadding(UiTheme.dp(this, 8), 0, 0, 0);
        input.addTextChangedListener(new android.text.TextWatcher() {
            @Override public void beforeTextChanged(
                    CharSequence s, int start, int count, int after) {}
            @Override public void onTextChanged(
                    CharSequence s, int start, int before, int count) {}
            @Override public void afterTextChanged(
                    android.text.Editable s) {
                if (snippetSlashList != null && input != null) {
                    snippetSlashList.update(s.toString(),
                        input.getSelectionStart());
                }
            }
        });
        bar.addView(input, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        // The slash list follows the composer (KG32):
        // while no skill is attached, every change asks
        // the core what the menu should show at the
        // cursor. While one is attached the menu stays
        // down, the original's rule.
        input.addTextChangedListener(new android.text.TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s,
                    int start, int before, int count) {}
            @Override public void afterTextChanged(
                    android.text.Editable s) {
                if (slashList == null) return;
                if (attachedSkill != null) {
                    slashList.hide();
                    return;
                }
                slashList.update(s.toString(),
                    input.getSelectionStart());
            }
        });

        voiceController = new VoiceController(this, input,
            new VoiceController.Callbacks() {
                @Override public void onSendRequested() {
                    // The controller settled the input to the
                    // final transcript just before this call;
                    // sendMessage's own guards still apply.
                    sendMessage();
                }
                @Override public void onRecordingChanged(
                        boolean recording) {
                    if (micIcon != null) {
                        micIcon.setColorFilter(recording
                            ? UiTheme.COLOR_ACCENT
                            : UiTheme.COLOR_MUTED);
                    }
                }
            });
        View micBtn = iconButton(R.drawable.ic_mic, UiTheme.COLOR_MUTED,
            UiTheme.COLOR_SURFACE, v -> {
                if (voiceController != null) voiceController.toggle();
            });
        if (micBtn instanceof LinearLayout
                && ((LinearLayout) micBtn).getChildCount() > 0
                && ((LinearLayout) micBtn).getChildAt(0)
                    instanceof ImageView) {
            micIcon = (ImageView) ((LinearLayout) micBtn).getChildAt(0);
        }
        bar.addView(micBtn);

        sendBtn = iconButton(R.drawable.ic_arrow_up, UiTheme.COLOR_ON_ACCENT,
            UiTheme.COLOR_ACCENT, v -> sendMessage());
        sendBtn.setEnabled(false);
        bar.addView(sendBtn);

        return bar;
    }

    private void refreshLockBtn() {
        if (lockBtn == null || lockIcon == null) return;
        int rung = UiSettings.rung(this);
        if (rung == UiSettings.RUNG_FULL_ACCESS) {
            // Neutral edge fill, not the old accent user bubble
            // color: the rung is told apart by its icon and tint.
            lockBtn.setBackground(UiTheme.pill(this, UiTheme.COLOR_EDGE));
            lockIcon.setImageResource(R.drawable.ic_lock_open);
            lockIcon.setColorFilter(UiTheme.COLOR_WARNING);
        } else if (rung == UiSettings.RUNG_FULL_AUTO) {
            lockBtn.setBackground(UiTheme.pill(this, UiTheme.COLOR_EDGE));
            lockIcon.setImageResource(R.drawable.ic_bolt);
            lockIcon.setColorFilter(UiTheme.COLOR_ACCENT);
        } else {
            lockBtn.setBackground(UiTheme.pill(this, UiTheme.COLOR_EDGE));
            lockIcon.setImageResource(R.drawable.ic_lock);
            lockIcon.setColorFilter(UiTheme.COLOR_MUTED);
        }
    }

    private void refreshSendEnabled() {
        if (sendBtn == null) return;
        if (agentRunner != null && agentRunner.isActive()) {
            // The composer button is the run's Stop button now.
            sendBtn.setEnabled(true);
            sendBtn.setAlpha(1f);
            return;
        }
        boolean enabled = modelReady && !busy;
        sendBtn.setEnabled(enabled);
        sendBtn.setAlpha(enabled ? 1f : 0.5f);
    }

    // ---- Threads -------------------------------------------------------

    private static String timeText(long ms) {
        return new SimpleDateFormat("h:mm a", Locale.US).format(new Date(ms));
    }

    /**
     * The per-reply details text. The context window is read from
     * its one source, LocalProvider.CTX_TOKENS, never a written
     * out literal. The reply token count is an estimate from the
     * reply text length, labelled as one: the local engine
     * reports no count of its own. tookLine is null on a restored
     * thread, where no duration was stored, so none is shown.
     */
    private String replyDetail(String title, String finish,
                               String tookLine, String replyText) {
        return replyDetail(title, finish, tookLine, replyText, null);
    }

    /**
     * The reply details for a reply whose own turn facts
     * were recorded on its stored message (0.36.144). When
     * the serving door reported usage, the sheet shows the
     * real numbers: the door's own context window, the
     * prompt and reply counts exactly as reported, the
     * door's total when it gave one, and the cached,
     * cache-write, and reasoning splits when it reported
     * them. A remote door whose window is unknown says so,
     * never the local engine's window. When the door
     * reported nothing, the sheet falls back to the
     * estimate wording, exactly as before.
     */
    private String replyDetail(String title, String finish,
                               String tookLine, String replyText,
                               ModelEntry entry, ChatStore.Msg msg) {
        if (msg == null || msg.usageOut < 0) {
            return replyDetail(title, finish, tookLine, replyText,
                entry);
        }
        StringBuilder sb = new StringBuilder(title);
        sb.append("\nFinished ").append(finish);
        if (tookLine != null) sb.append("\n").append(tookLine);
        if (msg.remoteDoor && msg.contextTokens > 0) {
            sb.append("\nContext window: ")
                .append(String.format(Locale.US, "%,d",
                    msg.contextTokens))
                .append(" tokens");
        } else if (msg.remoteDoor) {
            sb.append("\nContext window: not reported by this provider");
        } else {
            sb.append("\nContext window: ")
                .append(String.format(Locale.US, "%,d",
                    LocalProvider.CTX_TOKENS))
                .append(" tokens");
        }
        if (msg.usageIn >= 0) {
            sb.append("\nPrompt tokens: ")
                .append(String.format(Locale.US, "%,d", msg.usageIn));
        }
        sb.append("\nReply tokens: ")
            .append(String.format(Locale.US, "%,d", msg.usageOut));
        if (msg.usageTotal >= 0) {
            sb.append("\nTotal tokens: ")
                .append(String.format(Locale.US, "%,d",
                    msg.usageTotal));
        }
        if (msg.usageCached >= 0) {
            sb.append("\nCached prompt tokens: ")
                .append(String.format(Locale.US, "%,d",
                    msg.usageCached));
        }
        if (msg.usageCacheWrite >= 0) {
            sb.append("\nCache write tokens: ")
                .append(String.format(Locale.US, "%,d",
                    msg.usageCacheWrite));
        }
        if (msg.usageReasoning >= 0) {
            sb.append("\nReasoning tokens: ")
                .append(String.format(Locale.US, "%,d",
                    msg.usageReasoning));
        }
        return sb.toString();
    }

    /**
     * The reply details for one entry. A local entry (or a
     * restored thread, which passes no entry) reads exactly as
     * before. A remote entry reports only what its provider
     * actually carries: the context window is the entry's own
     * when it is known and "not reported" when it is not (remote
     * entries carry 0 for unknown), never the local engine's
     * window, and the token estimate note names the provider
     * instead of the local engine.
     */
    private String replyDetail(String title, String finish,
                               String tookLine, String replyText,
                               ModelEntry entry) {
        long estTokens = (replyText == null ? 0 : replyText.length())
            / CHARS_PER_TOKEN_ESTIMATE;
        boolean remote = entry != null && entry.isRemote();
        StringBuilder sb = new StringBuilder(title);
        sb.append("\nFinished ").append(finish);
        if (tookLine != null) sb.append("\n").append(tookLine);
        if (remote && entry.contextTokens > 0) {
            sb.append("\nContext window: ")
                .append(String.format(Locale.US, "%,d",
                    entry.contextTokens))
                .append(" tokens");
        } else if (remote) {
            sb.append("\nContext window: not reported by this provider");
        } else {
            sb.append("\nContext window: ")
                .append(String.format(Locale.US, "%,d",
                    LocalProvider.CTX_TOKENS))
                .append(" tokens");
        }
        sb.append("\nReply tokens: about ").append(estTokens)
            .append(" (estimated from text length, about ")
            .append(CHARS_PER_TOKEN_ESTIMATE)
            .append(remote
                ? " characters per token. The provider does"
                    + " not report its own count.)"
                : " characters per token. The local engine does"
                    + " not report its own count.)");
        return sb.toString();
    }

    /**
     * The display name of the model a thread recorded for
     * itself, for restored history. The record is the per-chat
     * (providerId, modelId) pair the picker writes (ModelScope
     * is its one reader), not the thread's modelFile: that field
     * names the model the chat was created with and is never
     * updated when the chat is re-pinned, so reading it showed
     * the old model, and a remote re-pin never matched a local
     * file name at all. The pair resolves through ModelScope
     * into the same entries the picker offers (a local library
     * entry by file name, a provider entry rebuilt from its
     * provider record). When the named entry is gone, the
     * recorded model id itself is shown in readable form rather
     * than a blank verdict, and "Unknown model" remains only
     * for a thread that recorded nothing.
     */
    private String modelTitleFor(ChatStore.ThreadData thread) {
        if (thread == null) return "Unknown model";
        if (ModelScope.hasOverride(thread)) {
            ModelEntry e = ModelScope.entryFor(this, thread, models);
            if (e != null && e.title != null && !e.title.isEmpty()) {
                return e.title;
            }
            String recorded = readableModelId(thread.modelId);
            if (!recorded.isEmpty()) return recorded;
        }
        String fileName = thread.modelFile;
        if (fileName != null && !fileName.isEmpty()) {
            for (ModelEntry e : models) {
                if (e != null && fileName.equals(e.fileName)) {
                    return e.title;
                }
            }
            return readableModelId(fileName);
        }
        String recorded = readableModelId(thread.modelId);
        if (!recorded.isEmpty()) return recorded;
        return "Unknown model";
    }

    /** A recorded model id in readable form: the id itself,
     *  with a local file name's .gguf ending dropped. */
    private static String readableModelId(String recorded) {
        if (recorded == null) return "";
        String s = recorded.trim();
        if (s.toLowerCase(Locale.US).endsWith(".gguf")) {
            s = s.substring(0, s.length() - ".gguf".length());
        }
        return s;
    }

    // ---- Fork a turn (KG5) ------------------------------------

    private static final String FORK_PREFS = "thread_fork";
    private static final String FORK_PROMO_SEEN = "fork_promo_seen";

    /**
     * Fork entry from a reply's meta row. The first fork shows
     * the one-time promo dialog (the original's shape); later
     * forks run directly. The promo seen flag lives in its own
     * prefs file, set on both confirm and cancel.
     */
    private void requestFork(final String threadId, final int messageIndex) {
        boolean seen = getSharedPreferences(FORK_PREFS, MODE_PRIVATE)
            .getBoolean(FORK_PROMO_SEEN, false);
        if (seen) {
            doFork(threadId, messageIndex);
            return;
        }
        new AlertDialog.Builder(this)
            .setTitle("Fork conversation from here")
            .setMessage("Forking branches this chat into a new"
                + " session carrying the history up to this turn."
                + " The original chat stays untouched.")
            .setPositiveButton("Fork chat", (d, w) -> {
                markForkPromoSeen();
                doFork(threadId, messageIndex);
            })
            .setNegativeButton("Cancel", (d, w) -> markForkPromoSeen())
            .show();
    }

    private void markForkPromoSeen() {
        getSharedPreferences(FORK_PREFS, MODE_PRIVATE).edit()
            .putBoolean(FORK_PROMO_SEEN, true).apply();
    }

    /** Run the fork through the Rust store and open the new
     *  session; a refusal toasts plainly and stays here. */
    private void doFork(String threadId, int messageIndex) {
        String newId = ChatStore.fork(this, threadId, messageIndex);
        if (newId == null) {
            android.widget.Toast.makeText(this, "Fork failed",
                android.widget.Toast.LENGTH_SHORT).show();
            return;
        }
        Intent i = new Intent(this, MainActivity.class);
        i.putExtra(EXTRA_THREAD_ID, newId);
        startActivity(i);
    }

    private void renderThread(ChatStore.ThreadData thread) {
        JSONObject runRecord = RunStore.forThread(this, thread.id);
        int lastAssistantIdx = -1;
        // KG3: the latest reply overall, whose meta row
        // carries the version actions and whose stamp the
        // version record owns.
        int lastReplyIdx = -1;
        for (int i = thread.messages.size() - 1; i >= 0; i--) {
            ChatStore.Msg mm = thread.messages.get(i);
            if (mm != null && !ChatRunner.ROLE_USER.equals(mm.role)
                    && !ChatStore.isModeSwitchDivider(mm.role)) {
                lastReplyIdx = i;
                break;
            }
        }
        if (runRecord != null) {
            for (int i = thread.messages.size() - 1; i >= 0; i--) {
                ChatStore.Msg mm = thread.messages.get(i);
                if (mm != null && !ChatRunner.ROLE_USER.equals(mm.role)
                        && !ChatStore.isModeSwitchDivider(mm.role)) {
                    lastAssistantIdx = i;
                    break;
                }
            }
        }
        for (int idx = 0; idx < thread.messages.size(); idx++) {
            ChatStore.Msg m = thread.messages.get(idx);
            if (m == null) continue;
            if (ChatStore.isModeSwitchDivider(m.role)) {
                // A mode switch divider stored by 0.36.131:
                // the switching that wrote it was removed
                // in 0.36.136 (two screens again), and the
                // stored entries are never rendered. They
                // stay in the thread's file untouched,
                // skipped here and by both history
                // builders, so they reach neither the eye
                // nor a model.
                continue;
            }
            if (ChatRunner.ROLE_USER.equals(m.role)) {
                chatLog.addUser(m.text,
                    m.hasMedia() ? m.mediaJson : "", idx);
            } else {
                TextView v = chatLog.addAssistant();
                // Restored replies get the same rich rendering
                // a reply gets when it completes live.
                chatLog.renderReply(v, m.text);
                String time = timeText(m.tsMs);
                ChatLog.MetaInfo info = new ChatLog.MetaInfo();
                // Restored messages store no duration, so the
                // meta line stays time only and no duration pill
                // renders: nothing is invented for an old reply.
                info.timeLine = time;
                // The restored stamp is the message's own
                // recorded stamp, the model that produced that
                // reply. A message stored before stamps existed
                // carries none, and renders no model line: the
                // thread's recorded model is not shown in its
                // place, because a thread's replies were not
                // all produced by that one model (that borrow
                // was the 0.36.61 defect).
                info.modelLine = m.modelLine == null
                    ? "" : m.modelLine;
                info.detail = replyDetail(
                    info.modelLine.isEmpty()
                        ? "Unknown model" : info.modelLine,
                    time,
                    m.durationMs >= 0
                        ? "Took " + Math.round(m.durationMs / 1000.0)
                            + "s"
                        : null,
                    m.text, null, m);
                if (m.durationMs >= 0) {
                    info.pillLine = "Took "
                        + Math.round(m.durationMs / 1000.0) + "s";
                }
                info.copyText = m.text;
                info.saveThreadId = thread.id;
                info.saveThreadTitle = thread.title;
                info.saveAnsweredMs = m.tsMs;
                if (idx == lastReplyIdx) {
                    // KG3: the latest reply's stamp comes
                    // from its own answer version record
                    // when one is stored for this message,
                    // so a version produced by another
                    // model renders that model's stamp
                    // after a switch or a restart, never
                    // the thread's or the screen's current
                    // model. No record (a reply from before
                    // versions existed) keeps the thread
                    // title line it has always rendered.
                    AnswerVersions.Version current =
                        AnswerVersions.current(
                            this, thread.id, latestGroupKey(thread));
                    if (current != null
                            && current.answeredMs == m.tsMs
                            && current.stamp != null
                            && !current.stamp.isEmpty()) {
                        info.modelLine = current.stamp;
                    }
                    lastReplyStamp = info.modelLine;
                    fillVersionInfo(info, thread);
                }
                info.forkThreadId = thread.id;
                info.forkIndex = idx;
                if (runRecord != null && idx == lastAssistantIdx) {
                    // 0.36.145: the run's per-request usage
                    // rows ride its final reply's stamp row
                    // as the cache pill and its card. A
                    // record still standing running speaks
                    // of its last completed request.
                    info.cacheRows =
                        runRecord.optJSONArray("usageRows");
                    info.cacheRunning = RunStore.STATE_RUNNING.equals(
                        runRecord.optString("state", ""));
                }
                chatLog.addMeta(info);
                if (runRecord != null && idx == lastAssistantIdx) {
                    View thoughts = RunRender.thoughtsRow(this, runRecord);
                    if (thoughts != null) chatLog.addRunView(thoughts);
                    JSONArray plan = runRecord.optJSONArray("plan");
                    if (plan != null && plan.length() > 0) {
                        chatLog.addRunView(RunRender.planSteps(this, plan));
                    }
                    chatLog.addRunView(RunRender.toolRows(this, runRecord));
                    chatLog.addRunView(RunRender.runCards(this, runRecord));
                }
            }
        }
    }

    // ---- Selection and entry state --------------------------------------

    private File modelFile() {
        return new File(getFilesDir(),
            selected != null ? selected.fileName : "unused");
    }

    // Pick the model to use from what is already on the phone. The
    // Rust core resolves the saved choice against what is actually
    // downloaded (complete files first, then a partial to resume)
    // and hands back the winning file name, or "" for none.
    private void resolveSelection() {
        String saved = getPreferences(MODE_PRIVATE).getString("model_file", null);
        String chosen = Core.nativeResolveSelection(saved == null ? "" : saved);
        selected = null;
        if (chosen != null && !chosen.isEmpty()) {
            for (ModelEntry e : models) {
                if (e.fileName.equals(chosen)) {
                    selected = e;
                    return;
                }
            }
        }
    }

    private void saveSelection(String fileName) {
        getPreferences(MODE_PRIVATE).edit()
            .putString("model_file", fileName).apply();
    }

    /** The local entry state resolution used at launch when no
     *  remote selection restores (and as its fallback). */
    private void enterLocalFromState() {
        if (hasCompleteModel() || hasPartialModel()) {
            enterFromState(false);
        } else {
            selected = null;
            if (runner != null) runner.setSelected(null);
            refreshHeader();
            dlBtn.setVisibility(View.GONE);
            launchOnboarding(false);
        }
    }

    /**
     * Restores a reopened thread's per-chat model override.
     * Returns true when an override entry is loading and the
     * caller must not run the global restore flows. False when
     * the thread has no override, and false with a diagnostic
     * when the override names something that is gone (a deleted
     * provider, a local model that left the catalog), so the
     * global flows take over instead of the chat losing its
     * model.
     */
    private boolean tryOverrideRestore(ChatStore.ThreadData thread,
                                       ModelEntry preResolved) {
        if (thread == null || !ModelScope.hasOverride(thread)) {
            return false;
        }
        // The entry was already resolved once in onCreate,
        // before the runner was constructed; this method only
        // runs the engine-load side effect with that entry.
        ModelEntry e = preResolved;
        if (e == null) {
            diag("per-chat model override could not be restored"
                + " for thread " + thread.id
                + ", using the global model");
            return false;
        }
        selected = e;
        if (runner != null) runner.setSelected(e);
        refreshHeader();
        dlBtn.setVisibility(View.GONE);
        chooseBtn.setVisibility(View.GONE);
        loadStarted = true;
        setStatus(loadStatusFor(e));
        startEngineLoad();
        return true;
    }

    /**
     * Restores the stored remote selection at launch. Returns
     * true when a remote entry is loading (or its model list
     * fetch is running) and the caller must not run the local
     * entry flow. The model is the stored active model, else the
     * record's default model; when both are empty, the first
     * model from a background fetch is used, and a failed or
     * empty fetch falls back to the local entry flow exactly as
     * if no remote selection existed. False when there is no
     * active provider or its record is gone.
     */
    private boolean tryRemoteRestore() {
        String activeId = ProviderStore.activeId(this);
        if (activeId == null || activeId.isEmpty()) return false;
        final ProviderStore.Record rec = ProviderStore.get(this, activeId);
        if (rec == null) return false;
        String modelId = ProviderStore.activeModel(this);
        if (modelId == null || modelId.isEmpty()) {
            modelId = rec.defaultModel == null ? "" : rec.defaultModel;
        }
        if (!modelId.isEmpty()) {
            beginRemoteRestore(ModelCatalog.remoteEntry(this, rec,
                modelId));
            return true;
        }
        ModelCatalog.fetchRemoteModels(this, rec,
            new ModelCatalog.RemoteModelsCallback() {
                @Override public void onModels(
                        final List<ModelEntry> entries) {
                    runOnUiThread(() -> {
                        if (!entries.isEmpty()) {
                            beginRemoteRestore(entries.get(0));
                        } else {
                            enterLocalFromState();
                        }
                    });
                }
                @Override public void onError(String reason) {
                    diag("remote restore fetch failed: " + reason);
                    runOnUiThread(() -> enterLocalFromState());
                }
            });
        return true;
    }

    /** Selects a restored remote entry and loads it. */
    private void beginRemoteRestore(ModelEntry entry) {
        selected = entry;
        if (runner != null) runner.setSelected(entry);
        refreshHeader();
        dlBtn.setVisibility(View.GONE);
        chooseBtn.setVisibility(View.GONE);
        loadStarted = true;
        setStatus("Loading " + entry.title + " from "
            + entry.providerName + "...");
        startEngineLoad();
    }

    private boolean hasCompleteModel() {
        if (selected == null) return false;
        File model = modelFile();
        return model.exists() && model.length() == selected.bytes;
    }

    private boolean hasPartialModel() {
        if (selected == null) return false;
        File part = new File(getFilesDir(), selected.fileName + ".part");
        return part.exists() && part.length() > 0;
    }

    // Entry state resolution. Used on first create and again when
    // the onboarding flow returns: a complete model loads, a
    // partial one resumes, and anything else leaves the chat in
    // no-model mode with the Choose a model button showing.
    private void enterFromState(boolean afterOnboarding) {
        resolveSelection();
        if (runner != null) runner.setSelected(selected);
        refreshHeader();
        if (hasCompleteModel()) {
            dlBtn.setVisibility(View.GONE);
            chooseBtn.setVisibility(View.GONE);
            setStatus("Model on phone (" + selected.title + "). Loading it...");
            loadStarted = true;
            startEngineLoad();
        } else if (hasPartialModel()) {
            File part = new File(getFilesDir(), selected.fileName + ".part");
            dlBtn.setText("Resume download");
            dlBtn.setVisibility(View.VISIBLE);
            chooseBtn.setVisibility(View.GONE);
            setStatus("Part of the " + selected.title + " model is already here (" + (part.length() / 1_000_000)
                + " MB). Resuming where it left off.");
            startDownload();
        } else {
            dlBtn.setVisibility(View.GONE);
            selected = null;
            if (runner != null) runner.setSelected(null);
            refreshHeader();
            chooseBtn.setVisibility(View.VISIBLE);
            if (afterOnboarding) {
                setStatus("No model loaded. Everything else still works. Tap Choose a model whenever you are ready.");
            }
        }
    }

    private void launchOnboarding(boolean pickOnly) {
        onboardingShowing = true;
        Intent i = new Intent(this, OnboardingActivity.class);
        i.putExtra(OnboardingActivity.EXTRA_PICK_ONLY, pickOnly);
        startActivityForResult(i, REQ_ONBOARDING);
    }

    @Override
    public void onRequestPermissionsResult(int requestCode,
            String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions,
            grantResults);
        if (voiceController != null) {
            voiceController.onRequestPermissionsResult(requestCode,
                permissions, grantResults);
        }
        // The home surface's controller shares this process;
        // HomeActivity forwards its own result the same way.
        HomeSurface.forwardPermissionResult(requestCode, permissions,
            grantResults);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQ_ATTACH_IMAGE
                || requestCode == REQ_ATTACH_AUDIO) {
            if (resultCode != RESULT_OK || data == null
                    || data.getData() == null) {
                diag("attach: pick cancelled");
                return;
            }
            final String kind = requestCode == REQ_ATTACH_IMAGE
                ? MediaItems.KIND_IMAGE : MediaItems.KIND_AUDIO;
            final android.net.Uri uri = data.getData();
            // The copy can be large, so it runs off the UI
            // thread; the chip or the refusal lands when it ends.
            new Thread(() -> {
                final MediaFiles.Result r = MediaFiles.copyPicked(
                    MainActivity.this, uri, kind, MediaFiles.DRAFT_FOLDER);
                runOnUiThread(() -> {
                    if (r.item == null) {
                        showRefusal(r.refusalTitle, r.refusalMessage);
                    } else {
                        pendingMedia.add(r.item);
                        refreshAttachBar();
                    }
                });
            }).start();
            return;
        }
        if (requestCode == REQ_ATTACH_FILE) {
            if (resultCode != RESULT_OK || data == null
                    || data.getData() == null) {
                diag("attach: file pick cancelled");
                return;
            }
            final android.net.Uri uri = data.getData();
            // The import reads and extracts off the UI thread
            // (a PDF can take a while); the chip or the plain
            // refusal popup lands when it ends.
            new Thread(() -> {
                final FileImporter.Outcome o = FileImporter.importPicked(
                    MainActivity.this, plusHost, uri);
                runOnUiThread(() -> {
                    if (o.item == null) {
                        showRefusal(o.refusalTitle, o.refusalMessage);
                    } else {
                        pendingMedia.add(o.item);
                        if (o.ready != null) {
                            pendingFileTexts.put(o.item.path, o.ready);
                        }
                        refreshAttachBar();
                    }
                });
            }, "attach-file-import").start();
            return;
        }
        if (PermissionsSheet.handleConfirmResult(this, requestCode,
                resultCode)) {
            refreshLockBtn();
            return;
        }
        if (requestCode == REQ_ONBOARDING) {
            onboardingShowing = false;
            enterFromState(true);
        }
    }

    private void setStatus(String s) {
        runOnUiThread(() -> {
            // The ready sentence is the idle state: the strip
            // goes away instead of staying on screen permanently.
            if (s == null || s.isEmpty() || READY_TEXT.equals(s)) {
                status.setText("");
                status.setVisibility(View.GONE);
            } else {
                status.setText(s);
                status.setVisibility(View.VISIBLE);
            }
        });
    }

    // ---- Download ---------------------------------------------------------

    private void startDownload() {
        String fn = modelFile().getName();
        diag("download requested, model=" + fn + ", part bytes="
            + (new File(getFilesDir(), fn + ".part").exists()
                ? new File(getFilesDir(), fn + ".part").length() : 0));
        dlBtn.setEnabled(false);
        progress.setVisibility(View.VISIBLE);
        android.content.Intent svc = new android.content.Intent(this, DownloadService.class);
        if (selected != null) {
            svc.putExtra("url", selected.url);
            svc.putExtra("fileName", selected.fileName);
            svc.putExtra("bytes", selected.bytes);
            if (selected.hasCompanion()) {
                svc.putExtra("companionUrl", selected.companionUrl);
                svc.putExtra("companionFileName", selected.companionFileName);
                svc.putExtra("companionBytes", selected.companionBytes);
            }
        }
        if (android.os.Build.VERSION.SDK_INT >= 26) startForegroundService(svc);
        else startService(svc);
        pollDownload();
    }

    private void pollDownload() {
        poller.postDelayed(() -> {
            long done = DownloadService.doneBytes;
            long total = DownloadService.totalBytes;
            if (total > 0) progress.setProgress((int) (done * 1000 / total));
            switch (DownloadService.state) {
                case "downloading":
                    setStatus("Downloading: " + (done / 1_000_000) + " of "
                        + (total / 1_000_000) + " MB"
                        + (DownloadService.detail.isEmpty() ? "" : " (" + DownloadService.detail + ")")
                        + ". You can turn the screen off, it keeps going.");
                    pollDownload();
                    break;
                case "done":
                    diag("service reports download done");
                    progress.setVisibility(View.GONE);
                    dlBtn.setVisibility(View.GONE);
                    setStatus("Download done. Loading the model...");
                    if (!loadStarted) { loadStarted = true; startEngineLoad(); }
                    break;
                case "failed":
                    diag("service reports FAILED: " + DownloadService.detail);
                    setStatus("Download stopped: " + DownloadService.detail);
                    progress.setVisibility(View.GONE);
                    dlBtn.setEnabled(true);
                    dlBtn.setText("Resume download");
                    break;
                default:
                    pollDownload();
            }
        }, 600);
    }

    // ---- Model load through the engine -------------------------------------

    private void startEngineLoad() {
        if (selected == null) return;
        engine.loadEntry(this, selected, ok -> runOnUiThread(() -> {
            modelReady = ok;
            refreshHeader();
            refreshSendEnabled();
            setStatus(ok ? READY_TEXT : "Model failed to load.");
            if (ok && pendingRunText != null && !pendingRunText.isEmpty()) {
                String initial = pendingRunText;
                pendingRunText = null;
                boolean fromExploreCard = pendingFromExploreCard;
                pendingFromExploreCard = false;
                if (fromExploreCard && isCodeSend()
                        && workspaceIsEmpty()) {
                    stopExploreOnEmptyWorkspace(initial);
                } else if (isCodeSend()) {
                    startAgentRun(initial);
                } else if (runner != null) {
                    // The plain chat send, the same call the
                    // composer's send button ends in: the
                    // runner appends the message to the thread
                    // and starts the reply.
                    runner.send(initial);
                }
            }
            if (pendingRegenerateAfterLoad) {
                pendingRegenerateAfterLoad = false;
                if (ok && runner != null) {
                    // KG3: the retry model is loaded, so the
                    // one-turn retry runs now, pinned to it.
                    chatLog.dropAfterLastUser();
                    runner.regenerateLatest(lastReplyStamp, true);
                } else {
                    // The retry model would not load: the
                    // chat keeps its own model and its
                    // current answer, and the load failure
                    // status above says why.
                    diag("versions: retry model failed to load, "
                        + "keeping the chat's own model");
                    restoreRetryEntry();
                }
            }
        }));
    }

    // ---- Remote failure fallback --------------------------------------------

    /**
     * After a failed remote turn, offers the on-device model in a
     * plain-words popup (never a small inline line). Called once
     * from the reply-done path, so it shows at most once per
     * failed turn. It stays quiet unless the current entry is
     * remote and the engine kept a plain failure message for the
     * turn. Runs on the UI thread (the reply-done callback posts
     * there before calling this).
     */
    private void maybeOfferLocalFallback() {
        if (selected == null || !selected.isRemote()) return;
        String failure = engine.lastFailureMessage();
        if (failure == null || failure.isEmpty()) return;
        final ModelEntry local = bestLocalEntry();
        String useLabel = local != null
            ? "Use the on-device model" : "Choose a model";
        AlertDialog.Builder builder = new AlertDialog.Builder(this)
            .setTitle("Provider could not answer")
            .setMessage(failure)
            .setPositiveButton(useLabel, (d, w) -> {
                if (local == null) {
                    openPicker();
                    return;
                }
                // The user picked the on-device model over the
                // remote one: the remote active selection goes,
                // so the next launch restores this local pick.
                ProviderStore.clearActive(MainActivity.this);
                UiSettings.pushRecent(MainActivity.this, local.fileName);
                saveSelection(local.fileName);
                selected = local;
                if (runner != null) runner.setSelected(local);
                refreshHeader();
                loadStarted = true;
                setStatus("Model on phone (" + local.title
                    + "). Loading it...");
                startEngineLoad();
            })
            .setNegativeButton("Stay", null);
        // The free shelf offer appears only when the user picked
        // the active model themselves, the router is on, and the
        // shelf has a door to try. Picking it routes the resend
        // of the failed turn once; when there is nothing to
        // resend, the force stays set so the next manual send
        // routes instead.
        if (ProviderStore.activePinned(this)
                && RouterSettings.routerEnabled(this)
                && Router.hasShelf(this)) {
            builder.setNeutralButton("Try the free shelf", (d, w) -> {
                engine.setForceRouteOnce(true);
                boolean resent = runner != null
                    && runner.resendLastUser();
                diag("failure offer: try the free shelf picked, "
                    + "resent=" + resent);
            });
        }
        builder.show();
    }

    /**
     * The local entry the failure offer would switch to: the last
     * local selection when its file is fully on the phone, else
     * the chooser's recommended model when that one is downloaded.
     * Null when no local model is downloaded.
     */
    private ModelEntry bestLocalEntry() {
        String saved = getPreferences(MODE_PRIVATE)
            .getString("model_file", null);
        if (saved != null) {
            for (ModelEntry e : models) {
                if (saved.equals(e.fileName)
                        && ModelCatalog.isDownloaded(this, e)) {
                    return e;
                }
            }
        }
        for (ModelEntry e : models) {
            if (e.recommended && ModelCatalog.isDownloaded(this, e)) {
                return e;
            }
        }
        return null;
    }

    // ---- Thinking animation ---------------------------------------------------

    // The thinking animation: animated dots in the status line
    // while the model is inside its think block (or has not
    // produced any visible answer yet). The think text itself
    // never reaches the chat: pieces arriving from the bridge are
    // already think-filtered by the Rust core.
    private void startThinkAnim() {
        if (animRunning) return;
        animRunning = true;
        animating = true;
        animDots = 0;
        status.setVisibility(View.VISIBLE);
        status.post(new Runnable() {
            @Override public void run() {
                if (!animating) { animRunning = false; return; }
                StringBuilder sb = new StringBuilder("Thinking");
                for (int i = 0; i < animDots % 4; i++) sb.append('.');
                animDots++;
                status.setVisibility(View.VISIBLE);
                status.setText(sb.toString());
                status.postDelayed(this, 400);
            }
        });
    }

    private void stopThinkAnim() { animating = false; }

    // ---- Attach ---------------------------------------------------------

    /**
     * Opens the system document picker for one attach kind. The
     * PlusSheet has already checked that the current model can
     * take the kind in; the picked file is copied and checked
     * against the config limits in onActivityResult.
     */
    private void launchAttachPicker(String kind) {
        Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        pick.addCategory(Intent.CATEGORY_OPENABLE);
        int request;
        if (MediaItems.KIND_IMAGE.equals(kind)) {
            pick.setType("image/*");
            request = REQ_ATTACH_IMAGE;
        } else if (MediaItems.KIND_AUDIO.equals(kind)) {
            pick.setType("audio/*");
            request = REQ_ATTACH_AUDIO;
        } else {
            // Any file: the importer classifies the pick and
            // reads what chat can read (FileImporter).
            pick.setType("*/*");
            request = REQ_ATTACH_FILE;
        }
        try {
            startActivityForResult(pick, request);
            diag("attach: picker launched for " + kind);
        } catch (Exception e) {
            diag("attach: no picker available: " + e);
            showRefusal("No file picker",
                "This phone has no file picker to offer, so a file"
                    + " cannot be picked here.");
        }
    }

    /** A plain-words refusal popup, the app's refusal pattern. */
    private void showRefusal(String title, String message) {
        new AlertDialog.Builder(this)
            .setTitle(title)
            .setMessage(message)
            .setPositiveButton("Close", null)
            .show();
    }

    /**
     * The pending attachment chips above the composer: one chip
     * per picked file (drawn kind icon, kind label, file name)
     * with a close icon that drops the file from the next
     * message and deletes its draft copy.
     */
    /** Attach a skill to this conversation (KG32): the
     *  picker sheet and the slash list both land here.
     *  The source word is read back from the picker's
     *  own answer for the name, so the chip identifies
     *  the skill the way the rest of the app does, by
     *  name plus source. */
    private void attachSkill(String name) {
        if (name == null || name.trim().isEmpty()) return;
        attachedSkill = name.trim();
        attachedSkillSource = "";
        try {
            String json = Core.nativeSkillAttachPickerJson(attachedSkill);
            org.json.JSONObject doc = new org.json.JSONObject(json);
            org.json.JSONArray groups = doc.optJSONArray("groups");
            if (groups != null) {
                for (int g = 0; g < groups.length()
                        && attachedSkillSource.isEmpty(); g++) {
                    org.json.JSONArray skills =
                        groups.getJSONObject(g).optJSONArray("skills");
                    if (skills == null) continue;
                    for (int i = 0; i < skills.length(); i++) {
                        org.json.JSONObject row = skills.getJSONObject(i);
                        if (attachedSkill.equals(row.optString("name"))) {
                            attachedSkillSource =
                                row.optString("source", "");
                            break;
                        }
                    }
                }
            }
        } catch (Exception e) {
            diag("skill attach: source lookup failed: " + e);
        }
        if (slashList != null) slashList.hide();
        if (input != null) input.setHint("Add a note or send");
        refreshAttachBar();
    }

    /** Clear the attached skill, on the chip's close
     *  tap or after a send carried it. */
    private void clearAttachedSkill(boolean pulse) {
        if (attachedSkill == null) return;
        attachedSkill = null;
        attachedSkillSource = "";
        if (pulse) {
            try { Core.nativePulse("skill_attach_cleared"); }
            catch (Throwable ignored) {}
        }
        if (input != null) input.setHint("Message\u2026");
        refreshAttachBar();
    }

    private void refreshAttachBar() {
        if (attachBar == null) return;
        attachBar.removeAllViews();
        attachBar.setVisibility(pendingMedia.isEmpty()
            && attachedSkill == null ? View.GONE : View.VISIBLE);
        if (attachedSkill != null) {
            LinearLayout chip = new LinearLayout(this);
            chip.setOrientation(LinearLayout.HORIZONTAL);
            chip.setGravity(Gravity.CENTER_VERTICAL);
            chip.setBackground(UiTheme.rounded(this, UiTheme.COLOR_SURFACE,
                UiTheme.RADIUS_BUBBLE));
            int h = UiTheme.dp(this, 8);
            int v = UiTheme.dp(this, 4);
            chip.setPadding(h, v, h, v);
            LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            clp.leftMargin = UiTheme.dp(this, 4);
            chip.setLayoutParams(clp);
            chip.addView(UiTheme.iconView(this, R.drawable.ic_bolt,
                UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
            TextView label = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_TEXT, false);
            label.setText(" /" + attachedSkill
                + (attachedSkillSource.isEmpty()
                    ? "" : " \u00b7 " + attachedSkillSource));
            label.setSingleLine(true);
            label.setEllipsize(TextUtils.TruncateAt.END);
            label.setMaxWidth(UiTheme.dp(this, 200));
            chip.addView(label);
            ImageView drop = UiTheme.iconView(this, R.drawable.ic_close,
                UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED);
            drop.setContentDescription(
                "Remove skill " + attachedSkill);
            int dp = UiTheme.dp(this, 4);
            drop.setPadding(dp, dp, dp, dp);
            drop.setOnClickListener(vw -> clearAttachedSkill(true));
            chip.addView(drop);
            attachBar.addView(chip);
        }
        for (final MediaItems.Item item : pendingMedia) {
            LinearLayout chip = new LinearLayout(this);
            chip.setOrientation(LinearLayout.HORIZONTAL);
            chip.setGravity(Gravity.CENTER_VERTICAL);
            chip.setBackground(UiTheme.rounded(this, UiTheme.COLOR_SURFACE,
                UiTheme.RADIUS_BUBBLE));
            int h = UiTheme.dp(this, 8);
            int v = UiTheme.dp(this, 4);
            chip.setPadding(h, v, h, v);
            LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            clp.leftMargin = UiTheme.dp(this, 4);
            chip.setLayoutParams(clp);
            chip.addView(UiTheme.iconView(this,
                MediaItems.kindIcon(item.kind), UiTheme.ICON_GLYPH,
                UiTheme.COLOR_MUTED));
            TextView label = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_TEXT, false);
            label.setText(" " + MediaItems.kindLabel(item.kind)
                + ": " + item.name);
            label.setSingleLine(true);
            label.setEllipsize(TextUtils.TruncateAt.END);
            label.setMaxWidth(UiTheme.dp(this, 200));
            chip.addView(label);
            ImageView drop = UiTheme.iconView(this, R.drawable.ic_close,
                UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED);
            drop.setContentDescription("Remove " + item.name);
            int dp = UiTheme.dp(this, 4);
            drop.setPadding(dp, dp, dp, dp);
            drop.setOnClickListener(vw -> {
                pendingMedia.remove(item);
                pendingFileTexts.remove(item.path);
                new File(item.path).delete();
                diag("attach: removed " + item.name);
                refreshAttachBar();
            });
            chip.addView(drop);
            attachBar.addView(chip);
        }
    }

    // ---- Edit a sent message (KG4) ---------------------------------------------

    /** The stored index of the most recent user message in
     *  the runner's thread, or -1 when there is none. */
    private int lastUserIndex() {
        if (runner == null || runner.thread() == null) return -1;
        java.util.List<ChatStore.Msg> msgs = runner.thread().messages;
        for (int i = msgs.size() - 1; i >= 0; i--) {
            if (ChatRunner.ROLE_USER.equals(msgs.get(i).role)) return i;
        }
        return -1;
    }

    /**
     * Long press on a user bubble: open the edit sheet for
     * that message. Plain chats only in this build (code
     * threads run the agent, whose turns are not the chat
     * store's messages), and never while a reply is running.
     * The labels come from the core's message_edit_*
     * settings through a preparation call that saves
     * nothing; the real preparation runs again inside
     * ChatRunner.editAndResend after the confirm.
     */
    private void onUserMessageEdit(int index, String visibleText) {
        if (isCodeSend() || busy || runner == null
                || runner.thread() == null) {
            return;
        }
        ChatStore.ThreadData t = runner.thread();
        if (index < 0 || index >= t.messages.size()) return;
        final ChatStore.EditPrep labels =
            ChatStore.prepareEdit(t, index, visibleText);
        if (!labels.enabled) {
            showRefusal("Edit is off",
                "Editing a sent message is turned off in the"
                    + " message edit settings.");
            return;
        }
        EditMessageSheet.show(this, labels, visibleText,
            newText -> {
                ChatStore.EditPrep prep =
                    runner.editAndResend(index, newText);
                if (!prep.ok) {
                    if ("empty".equals(prep.refusal)) {
                        showRefusal(labels.sheetTitle,
                            labels.emptyRefusal);
                    } else {
                        showRefusal(labels.sheetTitle,
                            "That edit could not be resent. "
                                + "Nothing after your message "
                                + "was changed unless the resend "
                                + "started; check the chat.");
                    }
                }
            });
    }

    // ---- Send ---------------------------------------------------------------------

    private void sendMessage() {
        // An attached skill composes into the sent text
        // (KG32): "/name note", or "/name" alone, through
        // the core's compose step, so the send rides the
        // one slash load path. With nothing attached the
        // typed text sends as it always has.
        String text;
        if (attachedSkill != null) {
            try {
                text = Core.nativeSkillAttachCompose(attachedSkill,
                    input.getText().toString());
            } catch (Throwable t) {
                diag("skill attach: compose failed: " + t);
                text = input.getText().toString().trim();
            }
        } else {
            text = input.getText().toString().trim();
        }
        // Snippet expansion (KG33): the one expansion
        // runs here, at the top of the one send path,
        // ahead of the media, plain chat, and Code
        // branches, so the expanded text rides the same
        // path as typed text and changes nothing about
        // approvals. A slash word a skill owns is left
        // untouched by the core, which keeps the skill
        // precedence.
        if (!text.isEmpty()) {
            try {
                String expanded = Core.nativeSnippetsExpand(text);
                if (expanded != null && !expanded.equals(text)) {
                    text = expanded;
                    try { Core.nativePulse("snippets_expanded"); }
                    catch (Throwable ignored) {}
                }
            } catch (Throwable t) {
                Core.nativeDiag("snippets expand failed: " + t);
            }
        }
        if (snippetSlashList != null) snippetSlashList.hide();
        if (!pendingMedia.isEmpty()) {
            if (runner == null) return;
            if (isCodeSend()) {
                showRefusal("Attachments need a plain chat",
                    "Code threads run the agent on words only in this"
                        + " build, so attachments cannot be sent here."
                        + " Remove them, or open a plain chat.");
                return;
            }
            // The thread is created first so the picked files
            // move out of the draft folder into the thread's own
            // media folder, named by its id; the stored message
            // then names the files where they will stay, and a
            // resend carries the same media again.
            // The file blocks are built before the move: the
            // extracted texts are keyed by the draft paths the
            // move replaces.
            List<FileAttach.Ready> readyFiles = new ArrayList<>();
            for (MediaItems.Item item : pendingMedia) {
                FileAttach.Ready ready = pendingFileTexts.get(item.path);
                if (ready != null) readyFiles.add(ready);
            }
            String fileSuffix = readyFiles.isEmpty()
                ? "" : FileAttach.buildMessageSuffix(readyFiles);
            ChatStore.ThreadData t = runner.ensureThread();
            List<MediaItems.Item> moved = new ArrayList<>();
            for (MediaItems.Item item : pendingMedia) {
                moved.add(MediaFiles.moveTo(this, item, t.id));
            }
            if (runner.sendMedia(text, moved, fileSuffix)) {
                pendingMedia.clear();
                pendingFileTexts.clear();
                refreshAttachBar();
                sentAttachedSkill();
                input.setText("");
            }
            return;
        }
        if (text.isEmpty()) return;
        if (isCodeSend()) {
            if (startAgentRun(text)) {
                sentAttachedSkill();
                input.setText("");
            }
            return;
        }
        if (runner != null && runner.send(text)) {
            sentAttachedSkill();
            input.setText("");
        }
    }

    /** A send carried the attached skill: pulse the
     *  event and clear the attachment, the original's
     *  send behavior. No attachment, nothing happens. */
    private void sentAttachedSkill() {
        if (attachedSkill == null) return;
        try { Core.nativePulse("skill_attach_sent"); }
        catch (Throwable ignored) {}
        clearAttachedSkill(false);
        if (slashList != null) slashList.hide();
    }
}
