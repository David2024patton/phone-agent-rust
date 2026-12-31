package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.graphics.drawable.Drawable;
import android.os.Bundle;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.FrameLayout;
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
 * AlphaAide home, the app launcher. The content is the 07
 * workspace surface (HomeSurface); over it slides the drawer,
 * about 360 dp wide with rounded right corners and a tappable
 * scrim, holding the header, Code|Chat switch, the big New chat
 * button, search, the Chats|Projects lists, a Tools card, and
 * the Providers and Settings doors. Row building lives in
 * HomeRows. The launch duties live here: core setup, the crash
 * handler, the app_start pulse, the heartbeat, the launch update
 * pop-up, the notifications request, and the onboarding gate.
 * Colors and sizes come from UiTheme; choices go through UiSettings.
 */
public class HomeActivity extends Activity {
    private static final int REQ_ONBOARDING = 7;
    // Bottom navigation (0.36.116): a section opened from
    // another screen names itself and, for the two home
    // modes, the mode it wants, through these extras.
    public static final String EXTRA_NAV_SECTION = "nav_section";
    public static final String EXTRA_NAV_MODE = "nav_mode";
    private static final int HEADER_ICON = 36;
    private static final int PRIMARY_H = 56;
    // The harness New chat button corner: a 20 dp rounded
    // rectangle at 56 dp tall, not a full pill.
    private static final int PRIMARY_RADIUS = 20;
    // Scrim strip left visible beside the drawer at full width,
    // the Material modal drawer behavior the harness uses.
    private static final int SCRIM_STRIP_DP = 56;
    private static final int ROW_ICON = 20;
    private static final int COLLAPSE_ICON = 22;

    private FrameLayout root;
    private LinearLayout shell;
    // The static frame (0.36.134): this activity hosts
    // AppShell, which owns the content socket and the one
    // BottomNav. The home container below holds the two
    // room screens (0.36.136: Assistant and Code are two
    // different screens, each its own destination in the
    // frame); Pros, Crews, and Settings are modules the
    // shell pulls into the socket.
    private AppShell appShell;
    private BottomNav bottomNav;
    private BottomNav.Section navSection = BottomNav.Section.ASSISTANT;
    // The two room screens and the one on show. Each is
    // built once, in its own mode, and afterwards only
    // its visibility changes: a room switch never rebuilds
    // a surface (the rebuild was what read as "a new
    // screen" when David tapped Code from Pros).
    private LinearLayout surfaceChat;
    private LinearLayout surfaceCode;
    private LinearLayout surfaceView;
    // Root child slots the room screens occupy, counted
    // as they are added, so a lazily built second screen
    // still lands under the scrim and the drawer.
    private int surfaceSlots;
    private LinearLayout drawer;
    private View scrim;
    private EditText searchBox;
    private int drawerWidthPx;
    private boolean drawerOpen = false;
    private boolean showingArchived = false;
    private LinearLayout modeSeg;
    private LinearLayout body;
    private LinearLayout toolsHolder;
    private TextView primaryLabel;
    private String query = "";
    private boolean searchFuzzy = false;
    private final android.os.Handler searchDebounce =
        new android.os.Handler(android.os.Looper.getMainLooper());
    private Runnable pendingSearchRebuild;
    private int mode = UiSettings.MODE_CHAT;
    private int listTab = 0;
    private boolean toolsExpanded = false;
    private final List<ModelEntry> models = new ArrayList<>();
    private Updater updater;
    private File pendingUpdateApk;
    // The version the update pop-up was last shown for. The
    // cadence layer never re-shows the prompt for the same
    // available version (NG36); a different newer version
    // shows again.
    private String shownPromptName;
    private long pendingPromptBytes;
    private String pendingPromptReleaseUrl;
    private final android.os.Handler fgCheckHandler =
        new android.os.Handler(android.os.Looper.getMainLooper());
    private final Runnable fgCheckRunnable = () ->
        ForegroundUpdateChecks.shared().runAsync(this::runForegroundCheckOnce);
    private boolean onboardingShowing = false;
    private boolean onboardingLaunched = false;
    private boolean heartbeatStarted = false;
    private String pendingPromptName;
    private String pendingPromptNotes;
    private UpdateState.Snapshot pendingPromptState;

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
        // Bottom navigation arrival (0.36.116): a section
        // tap on another screen names the section, and the
        // Assistant and Code sections name their home mode.
        if (getIntent() != null) {
            if (getIntent().hasExtra(EXTRA_NAV_MODE)) {
                mode = getIntent().getIntExtra(EXTRA_NAV_MODE, mode);
                UiSettings.setHomeMode(this, mode);
            }
            String navName = getIntent().getStringExtra(EXTRA_NAV_SECTION);
            boolean named = false;
            if (navName != null && BottomNavPolicy.isSection(navName)) {
                navSection = BottomNav.Section.valueOf(navName);
                named = true;
            } else if (navName != null) {
                diag("bottom nav: unknown section " + navName);
            }
            if (!named) {
                // No section named (an ordinary cold start,
                // or a name the bar no longer carries): the
                // bar marks the section this surface's mode
                // belongs to, so the two never disagree
                // (0.36.130; before this the mark defaulted
                // to the removed Chats section).
                navSection = BottomNav.Section.valueOf(
                    BottomNavPolicy.homeSectionForMode(
                        mode == UiSettings.MODE_CODE));
            }
        }
        buildUi();
        setContentView(shell);
        if (!UiSettings.onboardingDone(this) && !hasAnyModel()
                && !onboardingLaunched) {
            onboardingLaunched = true;
            launchOnboarding(false);
        }
        // The notification permission ask lives in onboarding,
        // framed over the welcome step; it is not asked here.
        // The update check is a foreground cadence, not a
        // launch one shot (NG36): onResume schedules it after
        // the named initial delay, on every resume.
        diag("foreground update check runs from onResume");
        // Reopen the last conversation (0.36.114): one cold
        // start read of the remembered thread, after the
        // onboarding gate above so a first run is never
        // preempted. When the named switch is off, nothing
        // was remembered, or the conversation is gone, this
        // is a no-op and the home list stands.
        if (!onboardingLaunched
                && ShellPolicy.isHomeSection(navSection.name())) {
            ReopenLast.maybeReopen(this);
        }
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
    // Since Phase 1 a saved provider also counts: a provider-only
    // user finished onboarding on purpose and must not be sent back
    // into it on every cold start. Since 0.36.16 the first match is
    // also remembered in UiSettings: the length check below compares
    // against the current catalog's byte count, so a later release
    // that changes an entry's count would read a held model as
    // missing; the remembered mark keeps a matched model matched.
    private boolean hasAnyModel() {
        if (UiSettings.modelSeen(this)) return true;
        for (ModelEntry e : models) {
            File f = new File(getFilesDir(), e.fileName);
            if (f.exists() && f.length() == e.bytes) {
                UiSettings.setModelSeen(this);
                return true;
            }
            File part = new File(getFilesDir(), e.fileName + ".part");
            if (part.exists() && part.length() > 0) {
                UiSettings.setModelSeen(this);
                return true;
            }
        }
        if (!ProviderStore.list(this).isEmpty()) return true;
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
        if (PermissionsSheet.handleConfirmResult(this, requestCode,
                resultCode)) {
            return;
        }
        if (requestCode == REQ_ONBOARDING) {
            onboardingShowing = false;
            showPendingUpdatePrompt();
        }
    }

    private Updater newUpdater() {
        return new Updater(this, new Updater.Callback() {
            @Override public void onStatus(String msg) { diag("update status: " + msg); }
            @Override public void onUpToDate() { diag("update check: up to date"); }
            @Override public void onUpdateReady(File apk, String versionName) {
                diag("update ready: " + versionName + " at " + apk.getAbsolutePath());
                pendingUpdateApk = apk;
                // While the update pop-up surface is open it owns
                // the ready shape and its Install button. With no
                // surface open, the launch pop-up already asked;
                // install straight away instead of parking a
                // button on the home column.
                if (!UpdatePrompt.isStateSurfaceOpen() && updater != null) {
                    updater.install(apk);
                }
            }
        });
    }

    private void runUpdateCheck() {
        updater = newUpdater();
        updater.check();
    }

    // Install the finished update file through a fresh updater
    // bound to this activity. The state surface's Install
    // button runs this.
    private void installPendingUpdate() {
        updater = newUpdater();
        updater.install(UpdateState.finalFile(this));
    }

    // One automatic check attempt for the foreground cadence
    // (NG36). Info only, no download. Runs on the cadence's
    // worker thread; its Boolean is the cadence's success
    // signal. Up to date and failures stay silent: failures
    // are logged inside checkOnceAutomatic and return false,
    // which is what makes the cadence retry at 10 s and 30 s.
    private boolean runForegroundCheckOnce() {
        Updater info = new Updater(this, new Updater.Callback() {
            @Override public void onStatus(String msg) { }
            @Override public void onUpdateReady(File apk, String versionName) { }
            @Override public void onUpToDate() { }
        });
        return info.checkOnceAutomatic((versionName, notes, bytes,
                                        releaseUrl) -> {
            diag("update available: " + versionName);
            // Consult the persisted record before offering
            // anything: an in-flight, ready, refused, or
            // failed state for this version is shown as
            // that state, never as a fresh offer. A stale
            // record or a ready record with no file is
            // cleared inside forFeed.
            final UpdateState.Snapshot state =
                UpdateState.forFeed(HomeActivity.this, versionName, 0);
            runOnUiThread(() -> {
                pendingPromptState = state;
                pendingPromptName = versionName;
                pendingPromptNotes = notes;
                pendingPromptBytes = bytes;
                pendingPromptReleaseUrl = releaseUrl;
                showPendingUpdatePrompt();
            });
        });
    }

    // Once per available version, held while onboarding is in
    // front; retried on its return.
    private void showPendingUpdatePrompt() {
        if (pendingPromptName == null) return;
        if (pendingPromptName.equals(shownPromptName)) return;
        if (onboardingShowing || isFinishing()) return;
        shownPromptName = pendingPromptName;
        final String name = pendingPromptName;
        final String notes = pendingPromptNotes == null ? "" : pendingPromptNotes;
        final long bytes = pendingPromptBytes;
        final String releaseUrl = pendingPromptReleaseUrl == null
            ? "" : pendingPromptReleaseUrl;
        final UpdateState.Snapshot state = pendingPromptState;
        pendingPromptName = null;
        pendingPromptNotes = null;
        pendingPromptState = null;
        pendingPromptBytes = 0;
        pendingPromptReleaseUrl = null;
        if (state != null) {
            // The record holds a real state for this version:
            // show that shape. Resume and Install run through
            // an updater bound to this activity, so nothing
            // fires through the destroyed one a rotation left.
            updater = newUpdater();
            updater.bind();
            UpdatePrompt.showState(this, state,
                () -> {
                    diag("update pop-up: resume for " + name);
                    runUpdateCheck();
                },
                () -> {
                    diag("update pop-up: install for " + name);
                    installPendingUpdate();
                },
                () -> diag("update pop-up: later for " + name));
            return;
        }
        UpdatePrompt.show(this, name, notes, bytes, releaseUrl,
            () -> {
                diag("update pop-up: update now for " + name);
                runUpdateCheck();
            },
            () -> {
                diag("update pop-up: install for " + name);
                installPendingUpdate();
            },
            () -> diag("update pop-up: later for " + name));
    }

    @Override
    public void onRequestPermissionsResult(int requestCode,
            String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions,
            grantResults);
        // The home surface's voice controller asked for the
        // microphone from this activity; hand the answer back
        // so a granted dictation resumes instead of waiting
        // for the next mic tap.
        HomeSurface.forwardPermissionResult(requestCode, permissions,
            grantResults);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (body != null) rebuildBody();
        HomeSurface.refreshLock(this);
        // The foreground update check (NG36): every resume
        // schedules a cadence run after the named initial
        // delay (the original delays 2,000 ms inside
        // repeatOnLifecycle RESUMED, then calls
        // checkOnForeground). The cadence's own guard and
        // success cooldown decide whether a network call
        // actually happens, so a resume inside the cooldown
        // costs nothing.
        fgCheckHandler.removeCallbacks(fgCheckRunnable);
        fgCheckHandler.postDelayed(fgCheckRunnable,
            ForegroundUpdateChecks.shared().initialDelayMs());
        // Standing jobs (Phase 21 step 3): a job that came
        // due starts when the app next runs, as an ordinary
        // run. The check is throttled to the named check
        // interval inside StandingJobs, and a launch opens
        // MainActivity, which leaves this resume behind.
        StandingJobs.launchDueIfAny(this);
        // Scheduled automations (KG35): advance any
        // workflow run whose current step settled while
        // the app was away, then check for a workflow that
        // came due. Both ride the automations store's own
        // cadence; at the 0.36.53 landing join this hook
        // sits beside the standing jobs due check on the
        // same resume, one launch per opening between
        // them. A due workflow that finds a step launch
        // already made by the advance pass stays due for
        // the next resume.
        Automations.advanceIfAny(this);
        Automations.launchDueIfAny(this);
        // The visible destination refreshes with the host
        // (0.36.134), the way its own onResume used to.
        if (appShell != null) appShell.onHostResume();
    }

    @Override
    protected void onPause() {
        // A resume that never matured into a run leaves no
        // delayed check behind to fire into the background.
        fgCheckHandler.removeCallbacks(fgCheckRunnable);
        // The visible destination pauses with the host
        // (0.36.134), the way its own onPause used to.
        if (appShell != null) appShell.onHostPause();
        super.onPause();
    }

    private LinearLayout.LayoutParams wrapLp(int topGap) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        if (topGap > 0) lp.topMargin = UiTheme.dp(this, topGap);
        return lp;
    }

    private void buildUi() {
        root = new FrameLayout(this);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        // The stored mode's room screen is built now; the
        // other room's screen is built on its first entry
        // (showRoomSurface), the way the shell builds its
        // modules on first use.
        showRoomSurface(mode == UiSettings.MODE_CODE);
        scrim = new View(this);
        scrim.setBackgroundColor(UiTheme.COLOR_SCRIM);
        scrim.setVisibility(View.GONE);
        scrim.setOnClickListener(v -> closeDrawer());
        root.addView(scrim, new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            FrameLayout.LayoutParams.MATCH_PARENT));
        root.addView(buildDrawer(), new FrameLayout.LayoutParams(
            drawerWidthPx, FrameLayout.LayoutParams.MATCH_PARENT,
            Gravity.LEFT));
        drawer.setTranslationX(-drawerWidthPx);
        drawer.setVisibility(View.INVISIBLE);
        // The static frame (0.36.134): AppShell is built
        // once around the home frame. Its content socket
        // holds the home container (root, holding the two
        // room screens with the drawer over them) for the
        // two home destinations, and its one BottomNav
        // stands under the socket. A section tap swaps
        // the socket's destination in place; neither the
        // frame nor the bar is ever rebuilt. An arrival
        // naming a swapped-in section shows that module
        // from the first frame.
        appShell = new AppShell(this, root, navSection.name(),
            BottomNavPolicy.homeSectionForMode(
                mode == UiSettings.MODE_CODE),
            codeMode -> {
                showRoom(codeMode ? UiSettings.MODE_CODE
                    : UiSettings.MODE_CHAT);
                closeDrawer();
            },
            codeMode -> ReopenLast.maybeRestoreRoom(
                HomeActivity.this, codeMode),
            destination -> createDestination(destination));
        shell = (LinearLayout) appShell.view();
        bottomNav = appShell.nav();
        // The shell's constructor lands on the arrival's
        // named section itself; there is no second call
        // here, so the landing has exactly one road.
    }

    /** The shell's module factory: each destination name
     *  builds its module, once, on first use. The Settings
     *  module built here carries no title extra, so it
     *  opens under its plain "Settings" title; the titled
     *  sign-in open still goes through the standalone
     *  SettingsActivity wrapper. */
    private DestinationModule createDestination(String destination) {
        switch (destination) {
            case ShellPolicy.PROS:
                return new ProsModule(this);
            case ShellPolicy.CREWS:
                return new CrewsModule(this);
            case ShellPolicy.SETTINGS:
                return new SettingsModule(this, null);
            default:
                return null;
        }
    }

    /** Bottom navigation: a section named from outside the
     *  frame (a wrapper screen's bar, a door) lands in the
     *  shell, which swaps its socket in place. */
    public void bottomNavGoSection(String section) {
        if (appShell != null) appShell.showSection(section);
    }

    /** A section arriving on the standing shell (this
     *  activity is singleTop): the intent is taken in and
     *  the named section is shown in place, with no new
     *  window and no rebuilt bar. */
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        if (intent == null || appShell == null) return;
        String navName = intent.getStringExtra(EXTRA_NAV_SECTION);
        if (navName != null && BottomNavPolicy.isSection(navName)) {
            appShell.showSection(navName);
        } else if (intent.hasExtra(EXTRA_NAV_MODE)) {
            appShell.showSection(BottomNavPolicy.homeSectionForMode(
                intent.getIntExtra(EXTRA_NAV_MODE, mode)
                    == UiSettings.MODE_CODE));
        }
    }

    /** Bottom navigation (0.36.116): the Assistant and
     *  Code sections land on that room's own screen. The
     *  shell owns the landing now (0.36.136): this entry
     *  names the room's section and the shell swaps it
     *  into the socket, marks the bar, and fires the room
     *  entry, exactly as a tap on the shell's own bar
     *  does. */
    public void bottomNavGoMode(int newMode) {
        if (appShell != null) {
            appShell.showSection(BottomNavPolicy.homeSectionForMode(
                newMode == UiSettings.MODE_CODE));
        } else {
            showRoom(newMode);
            closeDrawer();
        }
        diag("bottom nav: home room "
            + (newMode == UiSettings.MODE_CODE ? "Code" : "Assistant"));
    }

    // The drawer column: the old full-screen home column, now
    // inside a panel about 360 dp wide (never wider than the
    // screen) with rounded right corners, sliding over the
    // workspace surface.
    private LinearLayout buildDrawer() {
        int screenW = getResources().getDisplayMetrics().widthPixels;
        drawerWidthPx = Math.min(UiTheme.dp(this, UiTheme.DRAWER_W),
            screenW - UiTheme.dp(this, SCRIM_STRIP_DP));
        drawer = new LinearLayout(this);
        drawer.setOrientation(LinearLayout.VERTICAL);
        drawer.setBackground(UiTheme.rightRounded(this, UiTheme.COLOR_BG,
            UiTheme.DRAWER_RADIUS));
        if (android.os.Build.VERSION.SDK_INT >= 21) {
            drawer.setElevation(UiTheme.dp(this, 8));
        }
        drawer.setClickable(true);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        drawer.setPadding(pad, pad, pad, pad);
        drawer.addView(buildHeader());
        modeSeg = new LinearLayout(this);
        modeSeg.setOrientation(LinearLayout.HORIZONTAL);
        drawer.addView(modeSeg, wrapLp(UiTheme.GAP));
        buildModeSeg();
        drawer.addView(buildPrimary(), wrapLp(UiTheme.GAP));
        drawer.addView(buildSearch(), wrapLp(UiTheme.GAP));
        body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        drawer.addView(body, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));
        rebuildBody();
        toolsHolder = new LinearLayout(this);
        toolsHolder.setOrientation(LinearLayout.VERTICAL);
        drawer.addView(toolsHolder, wrapLp(UiTheme.GAP));
        rebuildTools();
        drawer.addView(buildDoors(), wrapLp(UiTheme.GAP));
        return drawer;
    }

    private void openDrawer() {
        if (drawerOpen) return;
        drawerOpen = true;
        drawer.setVisibility(View.VISIBLE);
        scrim.setVisibility(View.VISIBLE);
        scrim.setAlpha(0f);
        scrim.animate().alpha(1f).setDuration(UiTheme.DRAWER_ANIM_MS).start();
        drawer.animate().translationX(0f)
            .setDuration(UiTheme.DRAWER_ANIM_MS).start();
    }

    private void closeDrawer() {
        if (!drawerOpen) return;
        drawerOpen = false;
        // The harness collapses the drawer search when the drawer
        // closes, so the next open starts fresh.
        if (searchBox != null && searchBox.getText().length() > 0) {
            searchBox.setText("");
        }
        scrim.animate().alpha(0f).setDuration(UiTheme.DRAWER_ANIM_MS)
            .withEndAction(() -> {
                scrim.setVisibility(View.GONE);
                drawer.setVisibility(View.INVISIBLE);
            }).start();
        drawer.animate().translationX(-drawerWidthPx)
            .setDuration(UiTheme.DRAWER_ANIM_MS).start();
    }

    @Override
    public void onBackPressed() {
        if (drawerOpen) {
            closeDrawer();
            return;
        }
        // Back inside the frame (0.36.134): at a swapped-in
        // destination, Back returns to the home destination
        // in place instead of leaving the app.
        if (appShell != null && appShell.handleBack()) {
            return;
        }
        super.onBackPressed();
    }

    // The Tools card expands in place; rebuilding swaps the card
    // inside its holder so the doors below never move.
    private void rebuildTools() {
        toolsHolder.removeAllViews();
        toolsHolder.addView(HomeRows.toolsCard(this, toolsExpanded,
            v -> {
                toolsExpanded = !toolsExpanded;
                rebuildTools();
            },
            key -> {
                if (HomeRows.TOOL_TERMINAL.equals(key)) {
                    SlotActivity.open(this, "Terminal", "Phase 6",
                        "A terminal for the workspace arrives with the tool set in Phase 6.");
                } else if (HomeRows.TOOL_BUILD.equals(key)) {
                    SlotActivity.open(this, "Build & test", "Phase 6",
                        "Build and test runs arrive with the tool set in Phase 6.");
                } else if (HomeRows.TOOL_SCHEDULED.equals(key)) {
                    // The Scheduled tasks row was the
                    // original's slot for the automation
                    // editor; KG35 makes it the real
                    // Scheduled automations surface.
                    startActivity(new Intent(HomeActivity.this,
                        AutomationsActivity.class));
                } else if (HomeRows.TOOL_WORKSPACES.equals(key)) {
                    SlotActivity.open(this, "Workspaces for this chat", "Phase 5",
                        "Workspaces group chats around a folder of work. They arrive "
                            + "with the agent loop in Phase 5. Today the one workspace is "
                            + UiSettings.workspaceName(this) + ".");
                }
            }));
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
        name.setText("Alpha83");
        LinearLayout.LayoutParams nlp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        nlp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        name.setLayoutParams(nlp);
        header.addView(name);
        // The header's only right-side control collapses the
        // drawer. Settings lives on the bottom door, not here.
        LinearLayout collapse = new LinearLayout(this);
        collapse.setGravity(Gravity.CENTER);
        int cs = UiTheme.dp(this, UiTheme.ICON_BTN);
        collapse.setLayoutParams(new LinearLayout.LayoutParams(cs, cs));
        collapse.addView(new CollapseIconView(this, COLLAPSE_ICON,
            UiTheme.COLOR_TEXT));
        collapse.setOnClickListener(v -> closeDrawer());
        header.addView(collapse);
        return header;
    }

    private void buildModeSeg() {
        modeSeg.removeAllViews();
        LinearLayout seg = HomeRows.segContainer(this);
        seg.addView(HomeRows.segHalf(this, R.drawable.ic_code, "Code",
            mode == UiSettings.MODE_CODE, v -> showRoom(UiSettings.MODE_CODE)));
        seg.addView(HomeRows.segHalf(this, R.drawable.ic_chat, "Assistant",
            mode == UiSettings.MODE_CHAT, v -> showRoom(UiSettings.MODE_CHAT)));
        modeSeg.addView(seg, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));
    }

    /**
     * Show a room (0.36.136: two different screens again).
     * The room's own screen takes the home container, the
     * drawer follows the room (its segment, its New chat
     * button, its list), and the stored home mode records
     * the room so a cold start lands where the user left.
     * A call naming the room already on show changes
     * nothing.
     *
     * Before this release one surface served both rooms
     * and a switch rebuilt it in place (0.36.130, which
     * had fixed the dead bar stops of the build before
     * it): the rebuild was the "new screen" David felt
     * when he tapped Code from Pros. Now each room's
     * screen is built once and only its visibility
     * changes, so a room switch is a swap, not a rebuild,
     * and each screen keeps its own composer text and
     * state while the other room is on show.
     */
    private void showRoom(int newMode) {
        if (mode != newMode) {
            HomeRows.clearSelection();
            mode = newMode;
            // Switching rooms leaves the archived view,
            // like the harness sidebar does.
            showingArchived = false;
            UiSettings.setHomeMode(this, newMode);
            primaryLabel.setText(newMode == UiSettings.MODE_CODE
                ? "New Code chat" : "New chat");
            buildModeSeg();
            rebuildBody();
            showRoomSurface(newMode == UiSettings.MODE_CODE);
        }
        // The bottom bar's mark follows the room
        // (0.36.116): the two never disagree about which
        // home section is showing.
        navSection = newMode == UiSettings.MODE_CODE
            ? BottomNav.Section.CODE : BottomNav.Section.ASSISTANT;
        if (bottomNav != null) bottomNav.setActive(navSection);
    }

    /** Put a room's screen on show inside the home
     *  container, building it on first entry. The other
     *  room's screen is hidden, never removed or rebuilt,
     *  so its state stands exactly as it was left. The
     *  surface's live seams follow the room on show, so
     *  the lock face and the dictation grant land on the
     *  surface the user is looking at. */
    private void showRoomSurface(boolean code) {
        LinearLayout target = code ? surfaceCode : surfaceChat;
        if (target == null) {
            target = HomeSurface.build(this, surfaceHost, !code);
            if (code) {
                surfaceCode = target;
            } else {
                surfaceChat = target;
            }
            root.addView(target, surfaceSlots++,
                new FrameLayout.LayoutParams(
                    FrameLayout.LayoutParams.MATCH_PARENT,
                    FrameLayout.LayoutParams.MATCH_PARENT));
        }
        if (surfaceView != null && surfaceView != target) {
            surfaceView.setVisibility(View.GONE);
        }
        target.setVisibility(View.VISIBLE);
        surfaceView = target;
        HomeSurface.activate(!code);
    }

    private LinearLayout buildPrimary() {
        LinearLayout btn = new LinearLayout(this);
        btn.setOrientation(LinearLayout.HORIZONTAL);
        btn.setGravity(Gravity.CENTER);
        btn.setBackground(UiTheme.rounded(this, UiTheme.COLOR_PRIMARY, PRIMARY_RADIUS));
        btn.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, UiTheme.dp(this, PRIMARY_H)));
        btn.addView(UiTheme.iconView(this, R.drawable.ic_compose, ROW_ICON, UiTheme.COLOR_ON_ACCENT));
        primaryLabel = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_ON_ACCENT, true);
        primaryLabel.setText(mode == UiSettings.MODE_CODE ? "New Code chat" : "New chat");
        LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        llp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        primaryLabel.setLayoutParams(llp);
        btn.addView(primaryLabel);
        btn.setOnClickListener(v -> {
            if (mode == UiSettings.MODE_CODE) {
                // New Code chat: create the thread, mark it as a
                // Code thread in RunStore, and open it in
                // MainActivity through the same thread id extra
                // the chat list uses, plus the code extra.
                ModelEntry current = currentModelEntry();
                ChatStore.ThreadData t = ChatStore.create(
                    current == null ? "" : current.fileName);
                try {
                    Pals.applyActive(HomeActivity.this, t);
                } catch (Throwable e) {
                    Core.nativeDiag("pals: apply on new code chat skipped: "
                        + e.getClass().getSimpleName());
                }
                ChatStore.save(HomeActivity.this, t);
                RunStore.markCodeThread(HomeActivity.this, t.id);
                UiSettings.setLastOpenedThread(HomeActivity.this, t.id);
                UiSettings.setLastThreadForRoom(HomeActivity.this,
                    true, t.id);
                Intent i = new Intent(HomeActivity.this, MainActivity.class);
                i.putExtra(MainActivity.EXTRA_THREAD_ID, t.id);
                i.putExtra(MainActivity.EXTRA_CODE_THREAD, true);
                startActivity(i);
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
        bar.setBackground(UiTheme.pill(this, UiTheme.COLOR_SURFACE));
        int p = UiTheme.dp(this, 12);
        bar.setPadding(p, 0, p, 0);
        bar.addView(UiTheme.iconView(this, R.drawable.ic_search, ROW_ICON, UiTheme.COLOR_MUTED));
        searchBox = new EditText(this);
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
                // A blank query resets search to word mode, the
                // default each time search starts.
                if (query.trim().isEmpty()) searchFuzzy = false;
                // Debounce: a burst of keystrokes rebuilds once,
                // after the typing settles.
                if (pendingSearchRebuild != null) {
                    searchDebounce.removeCallbacks(pendingSearchRebuild);
                }
                pendingSearchRebuild = () -> rebuildBody();
                searchDebounce.postDelayed(pendingSearchRebuild,
                    ChatSearch.SEARCH_DEBOUNCE_MS);
            }
        });
        bar.addView(searchBox);
        return bar;
    }

    // The archived view swaps only the list area, the way the
    // harness sidebar does: the toggle row above stays, the
    // archive affordance becomes the way back, and an Archived
    // chats section header sits over the archived rows, whose
    // overflow offers Unarchive and Delete.
    private void toggleArchived() {
        HomeRows.clearSelection();
        showingArchived = !showingArchived;
        rebuildBody();
    }

    private boolean queryActive() {
        return query != null && !query.trim().isEmpty();
    }

    // The search mode toggle chip: word mode by default, the
    // label naming the active mode. Shown only while the query
    // is non-blank; tapping flips the mode and rebuilds.
    private LinearLayout searchModeToggleRow() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout chip = new LinearLayout(this);
        chip.setOrientation(LinearLayout.HORIZONTAL);
        chip.setGravity(Gravity.CENTER_VERTICAL);
        chip.setBackground(UiTheme.pill(this, UiTheme.COLOR_SURFACE));
        int h = UiTheme.dp(this, 12);
        int v = UiTheme.dp(this, 8);
        chip.setPadding(h, v, h, v);
        TextView label = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        label.setText(searchFuzzy ? "Contains text" : "Match words");
        chip.addView(label);
        chip.setOnClickListener(x -> {
            searchFuzzy = !searchFuzzy;
            rebuildBody();
        });
        row.addView(chip);
        return row;
    }

    private HomeRows.MessageHitListener hitListener() {
        return hit -> {
            UiSettings.setLastOpenedThread(HomeActivity.this, hit.threadId);
            UiSettings.setLastThreadForRoom(HomeActivity.this,
                RunStore.isCodeThread(HomeActivity.this, hit.threadId),
                hit.threadId);
            Intent i = new Intent(HomeActivity.this, MainActivity.class);
            i.putExtra(MainActivity.EXTRA_THREAD_ID, hit.threadId);
            i.putExtra(MainActivity.EXTRA_MESSAGE_INDEX, hit.index);
            startActivity(i);
        };
    }

    // The list view plus the Messages hits section under it,
    // in one vertical container for the list scroll.
    private LinearLayout listWithHits(View list, boolean codeOnly,
                                      boolean archivedView) {
        LinearLayout container = new LinearLayout(this);
        container.setOrientation(LinearLayout.VERTICAL);
        container.addView(list);
        View hits = HomeRows.messageHits(this, query, searchFuzzy,
            codeOnly, archivedView, hitListener());
        if (hits != null) {
            LinearLayout.LayoutParams hlp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            hlp.topMargin = UiTheme.dp(this, UiTheme.GAP);
            hits.setLayoutParams(hlp);
            container.addView(hits);
        }
        return container;
    }

    private void addArchivedBody() {
        body.addView(HomeRows.sectionHeader(this, "Archived chats"),
            wrapLp(UiTheme.GAP));
        if (queryActive()) {
            body.addView(searchModeToggleRow(), wrapLp(UiTheme.GAP));
        }
        boolean codeOnly = mode == UiSettings.MODE_CODE;
        body.addView(listScroll(listWithHits(
            HomeRows.archivedList(this, query, chatListener(),
                Boolean.valueOf(codeOnly)), codeOnly, true)));
    }

    /** Run state labels for Code rows, from the thread's latest
     *  RunStore record. Null when the thread has no record. */
    private final HomeRows.RunStateProvider runStateProvider =
        new HomeRows.RunStateProvider() {
            @Override public String stateFor(String threadId) {
                org.json.JSONObject rec = RunStore.forThread(
                    HomeActivity.this, threadId);
                if (rec == null) return null;
                String state = rec.optString("state", "");
                if (RunStore.STATE_RUNNING.equals(state)) return "Running";
                if (RunStore.STATE_PAUSED.equals(state)) return "Paused";
                if (RunStore.STATE_WAITING.equals(state)) {
                    return "Waiting for your approval";
                }
                if (RunStore.STATE_DONE.equals(state)) return "Done";
                if (RunStore.STATE_FAILED.equals(state)) return "Failed";
                if (RunStore.STATE_STOPPED.equals(state)) return "Stopped";
                if (RunStore.STATE_INTERRUPTED.equals(state)) return "Interrupted";
                return null;
            }
        };

    private HomeRows.ChatListener chatListener() {
        return new HomeRows.ChatListener() {
            @Override public void onOpen(ChatStore.ThreadData t) {
                UiSettings.setLastOpenedThread(HomeActivity.this, t.id);
                // The room record (0.36.135): the thread is
                // remembered under the room its own mode
                // names, beside the global record.
                UiSettings.setLastThreadForRoom(HomeActivity.this,
                    RunStore.isCodeThread(HomeActivity.this, t.id),
                    t.id);
                Intent i = new Intent(HomeActivity.this, MainActivity.class);
                i.putExtra(MainActivity.EXTRA_THREAD_ID, t.id);
                startActivity(i);
            }
            @Override public void onDeleted(ChatStore.ThreadData t) {
                // A deleted conversation is remembered by
                // no room (0.36.135); the restore's own
                // existence check covers deletes that
                // arrive by other roads.
                UiSettings.clearRoomThreadEverywhere(
                    HomeActivity.this, t.id);
                rebuildBody();
            }
            @Override public void onArchived(ChatStore.ThreadData t) { rebuildBody(); }
            @Override public void onChanged() { rebuildBody(); }
        };
    }

    private ScrollView listScroll(View list) {
        ScrollView scroll = new ScrollView(this);
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f);
        slp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        scroll.setLayoutParams(slp);
        scroll.addView(list);
        return scroll;
    }

    private void rebuildBody() {
        body.removeAllViews();
        if (mode == UiSettings.MODE_CHAT) {
            // Chat mode: the toggle row is replaced by the single
            // labeled Archived pill chip, which toggles the
            // archived view in the list area under it.
            LinearLayout chipRow = new LinearLayout(this);
            chipRow.setOrientation(LinearLayout.HORIZONTAL);
            chipRow.addView(HomeRows.archivedChip(this, v -> toggleArchived()));
            View savedChip = HomeSurface.savedRow(this);
            if (savedChip != null) {
                LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
                slp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
                savedChip.setLayoutParams(slp);
                chipRow.addView(savedChip);
            }
            body.addView(chipRow, wrapLp(UiTheme.GAP));
            if (showingArchived) {
                addArchivedBody();
            } else {
                // The morning brief (Phase 21 step 2) is
                // the first card on the Assistant home once
                // the day's brief time has passed. The core
                // serves the stored brief for today or
                // assembles it once; before the time, with
                // the switch off, or on a store problem it
                // answers no brief and no card is added.
                android.view.View briefCard = BriefCard.build(
                    this, BriefInput.todaysBrief(this),
                    text -> openNewChatSending(text),
                    () -> rebuildBody());
                if (briefCard != null) {
                    body.addView(briefCard, wrapLp(UiTheme.GAP));
                }
                if (queryActive()) {
                    body.addView(searchModeToggleRow(), wrapLp(UiTheme.GAP));
                }
                body.addView(listScroll(listWithHits(
                    HomeRows.chatList(this, query, chatListener(),
                        Boolean.FALSE, null), false, false)));
            }
            return;
        }
        // Code mode: Chats/Projects toggle with the bare archive
        // icon beside it, then the list for the active tab.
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
        LinearLayout archive = HomeRows.bareArchiveButton(this, showingArchived,
            v -> toggleArchived());
        LinearLayout.LayoutParams alp = (LinearLayout.LayoutParams) archive.getLayoutParams();
        alp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        archive.setLayoutParams(alp);
        row.addView(archive);
        body.addView(row, wrapLp(UiTheme.GAP));
        if (showingArchived) {
            addArchivedBody();
            return;
        }
        if (queryActive()) {
            body.addView(searchModeToggleRow(), wrapLp(UiTheme.GAP));
        }
        if (listTab == 1) {
            LinearLayout proj = new LinearLayout(this);
            proj.setOrientation(LinearLayout.VERTICAL);
            ProjectsUi.build(this, proj, new ProjectsUi.Host() {
                @Override public void rebuild() { rebuildBody(); }
                @Override public void openThread(ChatStore.ThreadData t) { chatListener().onOpen(t); }
            });
            body.addView(listScroll(proj));
            return;
        }
        body.addView(listScroll(listWithHits(
            HomeRows.groupedChatList(this, query, chatListener(),
                Boolean.TRUE, runStateProvider), true, false)));
    }

    // ---- Workspace surface host --------------------------------

    // The home entry resolves through ModelScope, the one
    // resolution road the chat header's restore path also
    // uses (0.36.122): an active remote selection names the
    // home pill, a local selection keeps the saved local
    // entry, and the first downloaded local model is the
    // fallback when nothing is selected. Before this release
    // this method read the model_file preference against the
    // local catalog only, so the home pill could never show
    // an API model and fell back to a local name instead.
    private ModelEntry currentModelEntry() {
        return ModelScope.homeEntry(this, models);
    }

    /** Rebuild the room screens in place (the model pick
     *  is the standing caller: the pill has to name the
     *  new pick). Each built screen is rebuilt in its own
     *  slot with its visibility kept, so the room on show
     *  stays on show and the hidden room's screen names
     *  the pick correctly when it is next entered. The
     *  live seams are re-pointed at the room on show
     *  afterwards, since a build makes its own seams
     *  live. Room switches never come through here; they
     *  swap visibility only (showRoomSurface). */
    private void refreshSurface() {
        if (root == null || surfaceView == null) return;
        boolean code = mode == UiSettings.MODE_CODE;
        rebuildSurface(code);
        rebuildSurface(!code);
        HomeSurface.activate(!code);
    }

    private void rebuildSurface(boolean code) {
        LinearLayout old = code ? surfaceCode : surfaceChat;
        if (old == null) return;
        int idx = root.indexOfChild(old);
        boolean wasVisible = old == surfaceView;
        root.removeView(old);
        LinearLayout fresh = HomeSurface.build(this, surfaceHost, !code);
        fresh.setVisibility(wasVisible
            ? View.VISIBLE : View.GONE);
        root.addView(fresh, idx, new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            FrameLayout.LayoutParams.MATCH_PARENT));
        if (code) {
            surfaceCode = fresh;
        } else {
            surfaceChat = fresh;
        }
        if (wasVisible) surfaceView = fresh;
    }

    private final ModelPickerSheet.Callback homePickerCallback =
        new ModelPickerSheet.Callback() {
            @Override public void onPick(ModelEntry e) {
                // The pick lands in the same stored shape the
                // chat screen's pick writes (MainActivity
                // applyPick), so ModelScope reads it back the
                // same way on both screens. A remote pick's
                // global selection is the ProviderStore active
                // pair the picker sheet already stored before
                // this callback; a remote entry's file name is
                // empty, so writing it to model_file (the old
                // home behavior) erased the local selection and
                // still named no remote model. A remote pick
                // therefore writes no model_file at all, and its
                // recent rides the entry id, as on the chat
                // screen. A local pick clears the active
                // provider (the same clear the chat screen's
                // local fallback switch makes) and saves the
                // local selection, so the local pick is the
                // active selection the resolver reads.
                UiSettings.pushRecent(HomeActivity.this,
                    e.isRemote() ? e.id : e.fileName);
                if (e.isRemote()) {
                    Core.nativePulse("home_pick_remote");
                } else {
                    ProviderStore.clearActive(HomeActivity.this);
                    getSharedPreferences("MainActivity", MODE_PRIVATE)
                        .edit().putString("model_file", e.fileName)
                        .apply();
                    Core.nativePulse("home_pick_local");
                }
                refreshSurface();
            }
            @Override public void onDownload(ModelEntry e) {
                launchOnboarding(true);
            }
        };

    private void openHomePicker() {
        ModelEntry current = currentModelEntry();
        ModelPickerSheet.show(this, models,
            current == null ? "" : current.fileName, homePickerCallback);
    }

    private final QuickMenu.Host homeQuickHost = new QuickMenu.Host() {
        @Override public void onFindInChat() { openDrawer(); }
        @Override public void onOpenPermissions() {
            PermissionsSheet.show(HomeActivity.this,
                () -> HomeSurface.refreshLock(HomeActivity.this));
        }
        @Override public void onOpenPicker() { openHomePicker(); }
    };

    private final HomeSurface.Host surfaceHost = new HomeSurface.Host() {
        @Override public void onOpenDrawer() { openDrawer(); }
        @Override public void onOpenModelPicker() { openHomePicker(); }
        @Override public void onOpenOverflow() {
            QuickMenu.show(HomeActivity.this, homeQuickHost);
        }
        @Override public void onSuggestion(String text) {
            // A suggestion tap is a send: the card's text starts
            // a new chat as its first message, for real. The
            // explore card is flagged as such: the empty
            // workspace stop in MainActivity is scoped to the
            // card, and typed text that happens to read the
            // same is not the card.
            openNewChatSending(text,
                HomeSurface.EXPLORE_SUGGESTION.equals(text));
        }
        @Override public void onComposerSend(String text) {
            // The typed message starts a new chat the same way:
            // sent, not parked in the thread unsent.
            openNewChatSending(text, false);
        }
        @Override public String modelShortName() {
            ModelEntry current = currentModelEntry();
            return current == null ? "No model" : current.pillLabel();
        }
        @Override public boolean hasModel() { return hasAnyModel(); }
    };

    /**
     * Starts a brand-new chat whose first user message is
     * `text`, sent for real. The thread is created empty here:
     * the current model pick, the active Pal applied the same
     * guarded way ChatRunner applies it, and in Code mode the
     * Code thread marking the New Code chat button uses. The
     * text itself rides MainActivity.EXTRA_RUN_TEXT, and
     * MainActivity runs it through the exact send path a typed
     * message takes (ChatRunner.send, or the agent run on a
     * Code thread) as soon as its model is ready, so the
     * message is appended, titled, and answered by the same
     * code that answers typing. Before 0.32.0 a suggestion tap
     * carried its text as a draft extra nothing read, and the
     * composer path saved its message into the thread without
     * ever starting the reply; both left David in a room where
     * nothing had been sent.
     */
    private void openNewChatSending(String text) {
        openNewChatSending(text, false);
    }

    private void openNewChatSending(String text, boolean fromExploreCard) {
        ModelEntry current = currentModelEntry();
        ChatStore.ThreadData t = ChatStore.create(
            current == null ? "" : current.fileName);
        // The active Pal lands on a thread born here too,
        // the same guarded apply ChatRunner does on its
        // create site; a Pals failure changes nothing.
        try {
            Pals.applyActive(HomeActivity.this, t);
        } catch (Throwable e) {
            Core.nativeDiag("pals: apply on home new chat skipped: "
                + e.getClass().getSimpleName());
        }
        ChatStore.save(HomeActivity.this, t);
        boolean code = mode == UiSettings.MODE_CODE;
        if (code) {
            RunStore.markCodeThread(HomeActivity.this, t.id);
        }
        UiSettings.setLastOpenedThread(HomeActivity.this, t.id);
        UiSettings.setLastThreadForRoom(HomeActivity.this, code, t.id);
        Intent i = new Intent(HomeActivity.this, MainActivity.class);
        i.putExtra(MainActivity.EXTRA_THREAD_ID, t.id);
        if (code) {
            i.putExtra(MainActivity.EXTRA_CODE_THREAD, true);
        }
        i.putExtra(MainActivity.EXTRA_RUN_TEXT, text);
        if (fromExploreCard) {
            i.putExtra(MainActivity.EXTRA_FROM_EXPLORE_CARD, true);
        }
        startActivity(i);
    }

    private LinearLayout buildDoors() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.addView(HomeRows.door(this, R.drawable.ic_nodes, "Providers",
            v -> startActivity(new Intent(this, ProvidersActivity.class))));
        LinearLayout jobs = HomeRows.door(this, R.drawable.ic_clock, "Jobs",
            v -> startActivity(new Intent(this, JobsActivity.class)));
        LinearLayout.LayoutParams jlp = (LinearLayout.LayoutParams) jobs.getLayoutParams();
        jlp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        jobs.setLayoutParams(jlp);
        row.addView(jobs);
        LinearLayout settings = HomeRows.door(this, R.drawable.ic_gear, "Settings",
            v -> {
                // The drawer's Settings door (0.36.134)
                // swaps the Settings module into the frame
                // in place, like a bar tap; it no longer
                // opens a separate window.
                closeDrawer();
                if (appShell != null) {
                    appShell.showSection(BottomNavPolicy.SETTINGS);
                }
            });
        LinearLayout.LayoutParams slp = (LinearLayout.LayoutParams) settings.getLayoutParams();
        slp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        settings.setLayoutParams(slp);
        row.addView(settings);
        return row;
    }
}
