package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.graphics.drawable.Drawable;
import android.os.Bundle;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;

/**
 * AlphaAide home, the app launcher: header, Code|Chat switch, the
 * big New chat button, search, the Chats|Projects lists, a Tools
 * card, and the Providers and Settings doors. Row building lives
 * in HomeRows. The launch duties live here: core setup, the crash
 * handler, the app_start pulse, the heartbeat, the launch update
 * pop-up, the notifications request, and the onboarding gate.
 * Colors and sizes come from UiTheme; choices go through UiSettings.
 */
public class HomeActivity extends Activity {
    private static final int REQ_ONBOARDING = 7;
    private static final int HEADER_ICON = 36;
    private static final int PRIMARY_H = 56;
    private static final int ROW_ICON = 20;

    private LinearLayout root;
    private LinearLayout modeSeg;
    private LinearLayout body;
    private LinearLayout noModelBox;
    private TextView primaryLabel;
    private Button installUpdateBtn;
    private String query = "";
    private int mode = UiSettings.MODE_CHAT;
    private int listTab = 0;
    private final List<ModelEntry> models = new ArrayList<>();
    private Updater updater;
    private File pendingUpdateApk;
    private boolean updatePromptShown = false;
    private boolean onboardingShowing = false;
    private boolean onboardingLaunched = false;
    private boolean heartbeatStarted = false;
    private String pendingPromptName;
    private String pendingPromptNotes;

    private void diag(String msg) { Core.nativeDiag(msg); }
    private File stepFile() { return new File(getFilesDir(), "last-step.txt"); }

    private String readFile(File f) {
        try {
            return new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8).trim();
        } catch (Exception e) { return ""; }
    }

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
        if (lastStep.startsWith("CRASH")) diag("previous run: " + lastStep);
        models.addAll(ModelCatalog.load(this));
        mode = UiSettings.homeMode(this);
        buildUi();
        setContentView(root);
        if (!hasAnyModel() && !onboardingLaunched) {
            onboardingLaunched = true;
            launchOnboarding(false);
        }
        if (android.os.Build.VERSION.SDK_INT >= 33
            && checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS)
                != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{android.Manifest.permission.POST_NOTIFICATIONS}, 1);
        }
        diag("auto update check on start");
        runAutoUpdateCheck();
        Core.nativePulse("app_start");
        startHeartbeat();
    }

    // Alive-pulse on a named interval; a no-op while the switch is off.
    private void startHeartbeat() {
        if (heartbeatStarted) return;
        heartbeatStarted = true;
        root.postDelayed(new Runnable() {
            @Override public void run() {
                Core.nativePulse("pulse");
                root.postDelayed(this, Core.nativeHeartbeatMs());
            }
        }, Core.nativeHeartbeatMs());
    }

    // A complete model, or a partial one to resume, counts as having one.
    private boolean hasAnyModel() {
        for (ModelEntry e : models) {
            File f = new File(getFilesDir(), e.fileName);
            if (f.exists() && f.length() == e.bytes) return true;
            File part = new File(getFilesDir(), e.fileName + ".part");
            if (part.exists() && part.length() > 0) return true;
        }
        return false;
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
            noModelBox.setVisibility(hasAnyModel() ? View.GONE : View.VISIBLE);
            showPendingUpdatePrompt();
        }
    }

    private void runUpdateCheck() {
        updater = new Updater(this, new Updater.Callback() {
            @Override public void onStatus(String msg) { diag("update status: " + msg); }
            @Override public void onUpToDate() { diag("update check: up to date"); }
            @Override public void onUpdateReady(File apk, String versionName) {
                diag("update ready: " + versionName + " at " + apk.getAbsolutePath());
                pendingUpdateApk = apk;
                installUpdateBtn.setText("Install update " + versionName);
                installUpdateBtn.setVisibility(View.VISIBLE);
            }
        });
        updater.check();
    }

    // Info only, no download. Up to date and failures stay silent: diag only.
    private void runAutoUpdateCheck() {
        Updater info = new Updater(this, new Updater.Callback() {
            @Override public void onStatus(String msg) { }
            @Override public void onUpdateReady(File apk, String versionName) { }
            @Override public void onUpToDate() { }
        });
        info.fetchInfo(new Updater.InfoCallback() {
            @Override public void onInfo(boolean available, String versionName, String notes) {
                if (!available) {
                    diag("update check: up to date");
                    return;
                }
                diag("update available: " + versionName);
                pendingPromptName = versionName;
                pendingPromptNotes = notes;
                showPendingUpdatePrompt();
            }
            @Override public void onInfoError(String error) {
                diag("update check failed: " + error);
            }
        });
    }

    // Once per launch, held while onboarding is in front; retried on its return.
    private void showPendingUpdatePrompt() {
        if (updatePromptShown || pendingPromptName == null) return;
        if (onboardingShowing || isFinishing()) return;
        updatePromptShown = true;
        final String name = pendingPromptName;
        final String notes = pendingPromptNotes == null ? "" : pendingPromptNotes;
        pendingPromptName = null;
        pendingPromptNotes = null;
        UpdatePrompt.show(this, name, notes,
            () -> {
                diag("update pop-up: update now for " + name);
                runUpdateCheck();
            },
            () -> diag("update pop-up: later for " + name));
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (body != null) rebuildBody();
    }

    private LinearLayout.LayoutParams wrapLp(int topGap) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        if (topGap > 0) lp.topMargin = UiTheme.dp(this, topGap);
        return lp;
    }

    private void buildUi() {
        root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        root.addView(buildHeader());
        installUpdateBtn = UiTheme.primaryButton(this, "Install update");
        installUpdateBtn.setVisibility(View.GONE);
        installUpdateBtn.setOnClickListener(v -> {
            if (pendingUpdateApk != null && updater != null) {
                diag("installing update from " + pendingUpdateApk.getAbsolutePath());
                updater.install(pendingUpdateApk);
            }
        });
        root.addView(installUpdateBtn, wrapLp(UiTheme.GAP));
        root.addView(buildNoModelBox(), wrapLp(UiTheme.GAP));
        modeSeg = new LinearLayout(this);
        modeSeg.setOrientation(LinearLayout.HORIZONTAL);
        root.addView(modeSeg, wrapLp(UiTheme.GAP));
        buildModeSeg();
        root.addView(buildPrimary(), wrapLp(UiTheme.GAP));
        root.addView(buildSearch(), wrapLp(UiTheme.GAP));
        body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        root.addView(body, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));
        rebuildBody();
        root.addView(HomeRows.toolsCard(this, v -> SlotActivity.open(this,
            "Tools", "Phase 6", "Tools let AlphaAide act: read files, search, "
                + "and work in a workspace, each behind the permissions ladder. "
                + "They arrive in Phase 6.")), wrapLp(UiTheme.GAP));
        root.addView(buildDoors(), wrapLp(UiTheme.GAP));
    }

    private LinearLayout buildHeader() {
        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        ImageView mark = new ImageView(this);
        try {
            Drawable icon = getPackageManager().getApplicationIcon(getPackageName());
            mark.setImageDrawable(icon);
        } catch (Exception ignored) { }
        int s = UiTheme.dp(this, HEADER_ICON);
        mark.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        header.addView(mark);
        TextView name = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        name.setText("AlphaAide");
        LinearLayout.LayoutParams nlp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        nlp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        name.setLayoutParams(nlp);
        header.addView(name);
        LinearLayout tune = new LinearLayout(this);
        tune.setGravity(Gravity.CENTER);
        tune.setBackground(UiTheme.pill(this, UiTheme.COLOR_SURFACE));
        int btn = UiTheme.dp(this, UiTheme.ICON_BTN);
        tune.setLayoutParams(new LinearLayout.LayoutParams(btn, btn));
        tune.addView(UiTheme.iconView(this, R.drawable.ic_sliders, ROW_ICON, UiTheme.COLOR_TEXT));
        tune.setOnClickListener(v -> startActivity(new Intent(this, SettingsActivity.class)));
        header.addView(tune);
        return header;
    }

    private LinearLayout buildNoModelBox() {
        noModelBox = new LinearLayout(this);
        noModelBox.setOrientation(LinearLayout.VERTICAL);
        noModelBox.setVisibility(View.GONE);
        TextView note = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        note.setText("No model yet");
        noModelBox.addView(note);
        Button choose = UiTheme.secondaryButton(this, "Choose a model");
        choose.setOnClickListener(v -> launchOnboarding(true));
        noModelBox.addView(choose, wrapLp(UiTheme.GAP));
        return noModelBox;
    }

    private void buildModeSeg() {
        modeSeg.removeAllViews();
        LinearLayout seg = HomeRows.segContainer(this);
        seg.addView(HomeRows.segHalf(this, R.drawable.ic_code, "Code",
            mode == UiSettings.MODE_CODE, v -> setMode(UiSettings.MODE_CODE)));
        seg.addView(HomeRows.segHalf(this, R.drawable.ic_chat, "Chat",
            mode == UiSettings.MODE_CHAT, v -> setMode(UiSettings.MODE_CHAT)));
        modeSeg.addView(seg, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));
    }

    private void setMode(int newMode) {
        mode = newMode;
        UiSettings.setHomeMode(this, newMode);
        primaryLabel.setText(newMode == UiSettings.MODE_CODE ? "New Code chat" : "New chat");
        buildModeSeg();
        rebuildBody();
    }

    private LinearLayout buildPrimary() {
        LinearLayout btn = new LinearLayout(this);
        btn.setOrientation(LinearLayout.HORIZONTAL);
        btn.setGravity(Gravity.CENTER);
        btn.setBackground(UiTheme.pill(this, UiTheme.COLOR_USER_BUBBLE));
        btn.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, UiTheme.dp(this, PRIMARY_H)));
        btn.addView(UiTheme.iconView(this, R.drawable.ic_plan, ROW_ICON, UiTheme.COLOR_ON_ACCENT));
        primaryLabel = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_ON_ACCENT, true);
        primaryLabel.setText(mode == UiSettings.MODE_CODE ? "New Code chat" : "New chat");
        LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        llp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        primaryLabel.setLayoutParams(llp);
        btn.addView(primaryLabel);
        btn.setOnClickListener(v -> {
            if (mode == UiSettings.MODE_CODE) {
                SlotActivity.open(this, "Code chats", "Phase 5",
                    "Code chats work inside a project workspace, with files and a terminal. "
                        + "They arrive with the agent loop in Phase 5. Plain chats work "
                        + "today, on the Chat side.");
            } else {
                startActivity(new Intent(this, MainActivity.class));
            }
        });
        return btn;
    }

    private LinearLayout buildSearch() {
        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setBackground(UiTheme.roundedEdge(this, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_INPUT, false));
        int p = UiTheme.dp(this, 12);
        bar.setPadding(p, 0, p, 0);
        bar.addView(UiTheme.iconView(this, R.drawable.ic_search, ROW_ICON, UiTheme.COLOR_MUTED));
        EditText searchBox = new EditText(this);
        searchBox.setHint("Search chats and messages");
        searchBox.setSingleLine(true);
        searchBox.setTextColor(UiTheme.COLOR_TEXT);
        searchBox.setHintTextColor(UiTheme.COLOR_MUTED);
        searchBox.setTextSize(UiTheme.TEXT_BODY);
        searchBox.setBackgroundColor(android.graphics.Color.TRANSPARENT);
        LinearLayout.LayoutParams elp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        elp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        searchBox.setLayoutParams(elp);
        searchBox.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) { }
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) { }
            @Override public void afterTextChanged(Editable s) {
                query = s == null ? "" : s.toString();
                if (mode == UiSettings.MODE_CHAT && listTab == 0) rebuildBody();
            }
        });
        bar.addView(searchBox);
        return bar;
    }

    private View projectsCard() {
        return HomeRows.projectsCard(this, v -> SlotActivity.open(this,
            "Projects", "Phase 5", "Projects group chats around a folder of work, "
                + "each with its own instructions and files. They arrive with the "
                + "agent loop in Phase 5."));
    }

    private void rebuildBody() {
        body.removeAllViews();
        if (mode == UiSettings.MODE_CODE) {
            body.addView(projectsCard(), wrapLp(UiTheme.GAP));
            TextView line = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
            line.setText("Code chats arrive with the agent loop (Phase 5).");
            body.addView(line, wrapLp(UiTheme.GAP));
            return;
        }
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout seg = HomeRows.segContainer(this);
        seg.addView(HomeRows.segHalf(this, R.drawable.ic_chat, "Chats", listTab == 0, v -> {
            listTab = 0;
            rebuildBody();
        }));
        seg.addView(HomeRows.segHalf(this, R.drawable.ic_layers, "Projects", listTab == 1, v -> {
            listTab = 1;
            rebuildBody();
        }));
        row.addView(seg, new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        LinearLayout archive = new LinearLayout(this);
        archive.setGravity(Gravity.CENTER);
        archive.setBackground(UiTheme.pill(this, UiTheme.COLOR_SURFACE));
        int ab = UiTheme.dp(this, UiTheme.ICON_BTN);
        LinearLayout.LayoutParams alp = new LinearLayout.LayoutParams(ab, ab);
        alp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        archive.setLayoutParams(alp);
        archive.addView(UiTheme.iconView(this, R.drawable.ic_archive, ROW_ICON, UiTheme.COLOR_TEXT));
        archive.setOnClickListener(v -> SlotActivity.open(this, "Archived chats",
            "Phase 4", "The archive view is a Phase 4 follow-up. Today, long-press "
                + "a chat in the list to delete it for good."));
        row.addView(archive);
        body.addView(row, wrapLp(UiTheme.GAP));
        if (listTab == 1) {
            body.addView(projectsCard(), wrapLp(UiTheme.GAP));
            return;
        }
        ScrollView scroll = new ScrollView(this);
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f);
        slp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        scroll.setLayoutParams(slp);
        scroll.addView(HomeRows.chatList(this, query, new HomeRows.ChatListener() {
            @Override public void onOpen(ChatStore.ThreadData t) {
                Intent i = new Intent(HomeActivity.this, MainActivity.class);
                i.putExtra(MainActivity.EXTRA_THREAD_ID, t.id);
                startActivity(i);
            }
            @Override public void onDeleted(ChatStore.ThreadData t) { rebuildBody(); }
        }));
        body.addView(scroll);
    }

    private LinearLayout buildDoors() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.addView(HomeRows.door(this, R.drawable.ic_nodes, "Providers",
            v -> startActivity(new Intent(this, ProvidersActivity.class))));
        LinearLayout settings = HomeRows.door(this, R.drawable.ic_gear, "Settings",
            v -> startActivity(new Intent(this, SettingsActivity.class)));
        LinearLayout.LayoutParams slp = (LinearLayout.LayoutParams) settings.getLayoutParams();
        slp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        settings.setLayoutParams(slp);
        row.addView(settings);
        return row;
    }
}
