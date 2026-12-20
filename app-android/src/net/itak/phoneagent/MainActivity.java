package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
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

/**
 * The chat screen for one thread. This activity only renders: the
 * header (model name, thinking pill, folder, GitHub, quick menu),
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

    private static final int REQ_ONBOARDING = 7;
    private static final int THINKING_ICON_DP = 16;
    private static final String READY_TEXT =
        "Ready. The brain is on this phone now. Say hello.";
    /** Estimate divisor for reply token counts, per drift 01. */
    private static final int CHARS_PER_TOKEN_ESTIMATE = 4;
    /** Middle dot joining duration and finish time in a meta row. */
    private static final String META_SEPARATOR = " \u00B7 ";

    private TextView status;
    private TextView modelName;
    private ChatLog chatLog;
    private TextView currentReply;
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
    private boolean modelReady = false;
    private boolean busy = false;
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

    private final ThinkingPopup.Host thinkingHost = new ThinkingPopup.Host() {
        @Override public void onSwitchModel() { openPicker(); }
    };

    private final QuickMenu.Host quickHost = new QuickMenu.Host() {
        @Override public void onFindInChat() {
            if (findBar != null) findBar.show();
        }
        @Override public void onOpenPermissions() {
            PermissionsSheet.show(MainActivity.this,
                MainActivity.this::refreshLockBtn);
        }
        @Override public void onOpenThinking() {
            ThinkingPopup.show(MainActivity.this, thinkingHost);
        }
        @Override public void onOpenPicker() { openPicker(); }
    };

    private final ModelPickerSheet.Callback pickerCallback =
        new ModelPickerSheet.Callback() {
            @Override public void onPick(ModelEntry e) {
                UiSettings.pushRecent(MainActivity.this, e.fileName);
                saveSelection(e.fileName);
                selected = e;
                if (runner != null) runner.setSelected(e);
                refreshHeader();
                if (!e.fileName.equals(engine.currentFile())) {
                    loadStarted = true;
                    setStatus("Model on phone (" + e.title + "). Loading it...");
                    startEngineLoad();
                }
            }
            @Override public void onDownload(ModelEntry e) {
                launchOnboarding(true);
            }
        };

    private final ChatRunner.RunnerUi runnerUi = new ChatRunner.RunnerUi() {
        @Override public void onUserMessage(String text) {
            chatLog.addUser(text);
        }
        @Override public void onReplyStart() {
            busy = true;
            refreshSendEnabled();
            currentReply = chatLog.addAssistant();
        }
        @Override public void onReplyPiece(final String fullTextSoFar) {
            runOnUiThread(() -> {
                if (currentReply != null) {
                    chatLog.setBubbleText(currentReply, fullTextSoFar);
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
                if (currentReply != null) {
                    // Finished reply: swap the plain streaming
                    // view for the rich rendering (code chips and
                    // code block cards) in the same spot.
                    chatLog.renderReply(currentReply, finalText);
                }
                long secs = Math.round(durationMs / 1000.0);
                String finish = timeText(System.currentTimeMillis());
                String title = selected != null ? selected.title : "Unknown model";
                ChatLog.MetaInfo info = new ChatLog.MetaInfo();
                info.timeLine = secs + "s" + META_SEPARATOR + finish;
                info.modelLine = title;
                info.detail = replyDetail(title, finish,
                    "Took " + secs + "s", finalText);
                info.pillLine = "Took " + secs + "s";
                info.copyText = finalText;
                chatLog.addMeta(info);
                setStatus(READY_TEXT);
                refreshSendEnabled();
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
        models.addAll(ModelCatalog.load(this));

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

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
        chatLog.setMetaListener(new ChatLog.MetaListener() {
            @Override public void onSpeak() {
                SlotActivity.open(MainActivity.this, "Speak reply", "Phase 6",
                    "Reading a reply aloud arrives with voice output in Phase 6.");
            }
            @Override public void onDetails(String detail) {
                new AlertDialog.Builder(MainActivity.this)
                    .setTitle("Reply details")
                    .setMessage(detail)
                    .setPositiveButton("Close", null)
                    .show();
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

        root.addView(buildComposer());

        setContentView(root);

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
        runner = new ChatRunner(this, engine, thread, selected, runnerUi);
        if (thread != null) renderThread(thread);

        // A complete model on the phone, or a partial one to
        // resume, means the app goes straight to work. Anything
        // else is a first run: hand over to the onboarding flow.
        if (hasCompleteModel() || hasPartialModel()) {
            enterFromState(false);
        } else {
            selected = null;
            if (runner != null) runner.setSelected(null);
            refreshHeader();
            dlBtn.setVisibility(View.GONE);
            launchOnboarding(false);
        }

        dlBtn.setOnClickListener(v -> startDownload());
    }

    @Override
    protected void onDestroy() {
        // The engine lives in App now; destroying this screen does
        // not free the loaded model.
        stopThinkAnim();
        poller.removeCallbacksAndMessages(null);
        super.onDestroy();
    }

    // ---- Header ------------------------------------------------------

    private View iconButton(int resId, int tint, int bgColor,
                            View.OnClickListener click) {
        LinearLayout box = new LinearLayout(this);
        box.setGravity(Gravity.CENTER);
        box.setBackground(UiTheme.pill(this, bgColor));
        int s = UiTheme.dp(this, UiTheme.ICON_BTN);
        box.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        box.addView(UiTheme.iconView(this, resId, UiTheme.ICON_GLYPH, tint));
        if (click != null) box.setOnClickListener(click);
        return box;
    }

    private View headerButton(int resId, View.OnClickListener click) {
        View b = iconButton(resId, UiTheme.COLOR_TEXT,
            UiTheme.COLOR_SURFACE, click);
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
            LinearLayout.LayoutParams.MATCH_PARENT, UiTheme.dp(this, 48)));

        header.addView(iconButton(R.drawable.ic_menu, UiTheme.COLOR_TEXT,
            UiTheme.COLOR_SURFACE, v -> finish()));

        // Model name plus chevron: one click target for the picker.
        LinearLayout modelBox = new LinearLayout(this);
        modelBox.setOrientation(LinearLayout.HORIZONTAL);
        modelBox.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams mblp = new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.MATCH_PARENT, 1f);
        mblp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        modelBox.setLayoutParams(mblp);
        modelName = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
        modelName.setSingleLine(true);
        modelName.setEllipsize(TextUtils.TruncateAt.END);
        modelBox.addView(modelName);
        modelBox.addView(UiTheme.iconView(this, R.drawable.ic_chev_down,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        modelBox.setOnClickListener(v -> openPicker());
        header.addView(modelBox);

        // Thinking pill.
        LinearLayout pillRow = new LinearLayout(this);
        pillRow.setOrientation(LinearLayout.HORIZONTAL);
        pillRow.setGravity(Gravity.CENTER);
        pillRow.setBackground(UiTheme.pill(this, UiTheme.COLOR_ACCENT));
        int ph = UiTheme.dp(this, 12);
        int pv = UiTheme.dp(this, 6);
        pillRow.setPadding(ph, pv, ph, pv);
        pillRow.addView(UiTheme.iconView(this, R.drawable.ic_brain,
            THINKING_ICON_DP, UiTheme.COLOR_ON_ACCENT));
        TextView pillText = UiTheme.text(this, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_ON_ACCENT, true);
        pillText.setText("Thinking");
        LinearLayout.LayoutParams ptlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        ptlp.leftMargin = UiTheme.dp(this, 4);
        pillText.setLayoutParams(ptlp);
        pillRow.addView(pillText);
        pillRow.setOnClickListener(v ->
            ThinkingPopup.show(MainActivity.this, thinkingHost));
        header.addView(pillRow);

        header.addView(headerButton(R.drawable.ic_folder, v ->
            SlotActivity.open(this, "Chat files", "Phase 5",
                "Files and a workspace attach to a chat when the agent loop lands in Phase 5. For now a chat is words only.")));
        header.addView(headerButton(R.drawable.ic_github, v ->
            SlotActivity.open(this, "GitHub", "Phase 11",
                "The GitHub connector arrives in Phase 11. This button is its home, and it does nothing until then.")));
        header.addView(headerButton(R.drawable.ic_dots_v, v ->
            QuickMenu.show(MainActivity.this, quickHost)));

        return header;
    }

    private void refreshHeader() {
        if (modelName == null) return;
        modelName.setText(selected == null ? "No model" : selected.title);
    }

    private void openPicker() {
        ModelPickerSheet.show(this, models,
            selected == null ? "" : selected.fileName, pickerCallback);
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
                    input.getText().toString()));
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
        bar.addView(input, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        View micBtn = iconButton(R.drawable.ic_mic, UiTheme.COLOR_MUTED,
            UiTheme.COLOR_SURFACE, v ->
                SlotActivity.open(this, "Voice input", "Phase 13",
                    "Voice input and speech arrive in Phase 13. The Auto send switch in the + sheet is already saved and waiting for it."));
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
        long estTokens = (replyText == null ? 0 : replyText.length())
            / CHARS_PER_TOKEN_ESTIMATE;
        StringBuilder sb = new StringBuilder(title);
        sb.append("\nFinished ").append(finish);
        if (tookLine != null) sb.append("\n").append(tookLine);
        sb.append("\nContext window: ")
            .append(String.format(Locale.US, "%,d",
                LocalProvider.CTX_TOKENS))
            .append(" tokens");
        sb.append("\nReply tokens: about ").append(estTokens)
            .append(" (estimated from text length, about ")
            .append(CHARS_PER_TOKEN_ESTIMATE)
            .append(" characters per token. The local engine does")
            .append(" not report its own count.)");
        return sb.toString();
    }

    private String modelTitleFor(String fileName) {
        if (fileName != null) {
            for (ModelEntry e : models) {
                if (e.fileName.equals(fileName)) return e.title;
            }
        }
        return "Unknown model";
    }

    private void renderThread(ChatStore.ThreadData thread) {
        for (ChatStore.Msg m : thread.messages) {
            if (m == null) continue;
            if (ChatRunner.ROLE_USER.equals(m.role)) {
                chatLog.addUser(m.text);
            } else {
                TextView v = chatLog.addAssistant();
                // Restored replies get the same rich rendering
                // a reply gets when it completes live.
                chatLog.renderReply(v, m.text);
                String title = modelTitleFor(thread.modelFile);
                String time = timeText(m.tsMs);
                ChatLog.MetaInfo info = new ChatLog.MetaInfo();
                // Restored messages store no duration, so the
                // meta line stays time only and no duration pill
                // renders: nothing is invented for an old reply.
                info.timeLine = time;
                info.modelLine = title;
                info.detail = replyDetail(title, time, null, m.text);
                info.copyText = m.text;
                chatLog.addMeta(info);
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
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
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
        engine.loadModel(this, selected, ok -> runOnUiThread(() -> {
            modelReady = ok;
            refreshHeader();
            refreshSendEnabled();
            setStatus(ok ? READY_TEXT : "Model failed to load.");
        }));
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

    // ---- Send ---------------------------------------------------------------------

    private void sendMessage() {
        String text = input.getText().toString().trim();
        if (text.isEmpty()) return;
        if (runner != null && runner.send(text)) {
            input.setText("");
        }
    }
}
