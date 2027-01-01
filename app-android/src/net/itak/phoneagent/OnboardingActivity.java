package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.OpenableColumns;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.URL;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Two flows in one activity.
 *
 * First run (no pick_only extra) is a flow in the
 * reference shape (KG42): a welcome step with Start fresh
 * and Restore cards, a storage step, a restore step (in
 * the step list only when Restore was picked, exactly as
 * the original drops it for a fresh start), the model
 * pick, the provider step, a PowerUps capability
 * checklist, the privacy step, and a closing summary that
 * names what is actually ready. The three KG42 steps can
 * each be switched off by name in core/01-config
 * (first_run_storage_step_enabled and its siblings); a
 * switched-off step leaves the step list entirely. The
 * restore step is a door into the backup and restore
 * path (see RestoreDoor), not a second restore engine.
 * The PowerUps rows are built in core/30-first-run from
 * capability facts read live off the device, so a row
 * never claims a capability the build does not have.
 * The provider step offers the external door
 * beside the on-device door: it opens AddProviderSheet, watches
 * ProviderStore for a saved provider while it is on screen, and
 * a saved provider counts as a way to finish even when no local
 * model was downloaded.
 * The notification permission is asked over the welcome step, and
 * its result is remembered and shown back on the summary as a done
 * row. Every step shares one bottom bar: a Back text button at the
 * left (hidden on step 1) and a filled pill with a right arrow at
 * the right, labeled for the step. The model step keeps our modal
 * download confirm and the numeric percent (on the card's button
 * slot), recorded as keep-by-design in drift 08 entry 12.
 *
 * Pick-only mode (the Settings "Local models" destination and the
 * chat screens' Choose a model buttons) is a titled sub-screen
 * instead: back arrow plus "Local models", no step dots, no skip
 * link, a plain background. It carries the reference's structure:
 * My models / Explore / Performance tabs, an "On this phone"
 * banner with real free RAM and free storage, a Storage card, and
 * on Explore the Suggested section with our three real tiers.
 * The Performance tab is the real device dashboard (PerfTab)
 * and the Safetensors sub-tab is a real on-device conversion
 * to GGUF (KG14, 0.36.74). Surfaces we do not ship yet are
 * labeled slots, never fake catalogs.
 * Explore also carries the two real imports: "Import file" (a
 * file pick) and "From link" (a pasted GGUF link, downloaded at
 * an unknown length through DownloadService).
 *
 * Downloads run through DownloadService with the same intent
 * extras MainActivity uses; this activity only polls the service's
 * static state to paint the percent on the card.
 */
public class OnboardingActivity extends Activity {
    public static final String EXTRA_PICK_ONLY = "pick_only";

    // First-run steps, in order. The live step list is
    // built by stepList(): the restore step joins only
    // when the user picked Restore on the welcome step,
    // and a step switched off in the named settings
    // leaves the list. The dots count follows the list.
    private static final int STEP_WELCOME = 0;
    private static final int STEP_STORAGE = 1;
    private static final int STEP_RESTORE = 2;
    private static final int STEP_MODEL = 3;
    private static final int STEP_PROVIDER = 4;
    private static final int STEP_POWERUPS = 5;
    private static final int STEP_PRIVACY = 6;
    private static final int STEP_DONE = 7;
    private static final int STEP_COUNT_MAX = 8;

    // Pick-only tabs and Explore sub-tabs.
    private static final int TAB_MY_MODELS = 0;
    private static final int TAB_EXPLORE = 1;
    private static final int TAB_PERFORMANCE = 2;
    private static final int FORMAT_GGUF = 0;
    private static final int FORMAT_SAFETENSORS = 1;

    private static final int REQ_NOTIFICATIONS = 41;
    private static final int REQ_IMPORT_FILE = 42;
    private static final int REQ_IMPORT_SAFETENSORS_TREE = 43;
    /** The live Performance tab, stopped on tab switch. */
    private PerfTab perfTab;
    private static final int REQ_RESTORE_CHATS = 44;
    private static final int REQ_RESTORE_SETTINGS = 45;
    private static final int REQ_MEDIA = 46;
    private static final int REQ_MIC = 47;
    /** File name a pasted link gets when its path names no file. */
    private static final String LINK_DEFAULT_FILE_NAME = "linked-model.gguf";
    private static final int COPY_BUFFER_BYTES = 1 << 16;
    private static final int CHECK_CIRCLE_DP = 64;
    private static final int CHECK_GLYPH_DP = 32;
    private static final int ROW_CIRCLE_DP = 40;
    private static final int BANNER_TILE_DP = 56;

    private boolean pickOnly = false;
    // Hub search (NG12): the Explore source state the hub
    // panel reads and writes across screen rebuilds.
    private boolean hubSource = false;
    private final HubSearchPanel.State hubState =
        new HubSearchPanel.State();
    private int step = STEP_WELCOME;
    private int tab = TAB_MY_MODELS;
    private int formatTab = FORMAT_GGUF;
    private final List<ModelEntry> models = new ArrayList<>();
    /** The library rows for the pick-only Explore tab: the
     *  chooser rows plus the library-only entries (the
     *  multimodal pair). The first-run chooser never reads
     *  this list, so it keeps showing exactly the three tiers. */
    private final List<ModelEntry> libraryModels = new ArrayList<>();
    private final List<TierCard> cards = new ArrayList<>();
    private StepDots dots;
    private FrameLayout pageHost;
    private LinearLayout bottomBar;
    private LinearLayout bannerHost;
    private LinearLayout tabHost;
    private TextView statusLine;
    private ModelEntry downloadingEntry;
    private ModelEntry failedEntry;
    private boolean downloading = false;
    private boolean linkDownloading = false;
    private boolean linkSawDownloading = false;
    private boolean linkSettled = false;
    private String linkFileName;
    private boolean sawDownloading = false;
    private boolean advanced = false;
    private boolean providerWatching = false;
    private boolean providerPolling = false;
    private boolean notifAsked = false;
    private boolean notifGranted = false;
    // KG42: the welcome Restore pick. True puts the
    // restore step in the step list; false drops it,
    // exactly the original's shape.
    private boolean restoring = false;
    // KG42: set when the storage step's Allow opened the
    // all-files door, so a grant seen on resume can
    // advance the flow on its own (the original's beat).
    private boolean storageRequested = false;
    private LinearLayout dotsHost;
    private final Handler poller = new Handler(Looper.getMainLooper());

    private void diag(String msg) {
        Core.nativeDiag(msg);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        pickOnly = getIntent().getBooleanExtra(EXTRA_PICK_ONLY, false);
        models.addAll(ModelCatalog.load(this));
        libraryModels.addAll(ModelCatalog.loadLibrary(this));
        notifGranted = notificationsGrantedNow();

        if (pickOnly) buildPickOnlyShell();
        else buildOnboardingShell();
    }

    // ----- shells -------------------------------------------------

    private void buildOnboardingShell() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackground(UiTheme.gradientBg());
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        dotsHost = new LinearLayout(this);
        dotsHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(dotsHost, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));

        pageHost = new FrameLayout(this);
        root.addView(pageHost, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        bottomBar = new LinearLayout(this);
        bottomBar.setOrientation(LinearLayout.HORIZONTAL);
        bottomBar.setGravity(Gravity.CENTER_VERTICAL);
        root.addView(bottomBar);

        setContentView(root);
        showWelcome();
        // The ask fires over the welcome step, framed by it, and
        // never over the model pick.
        askNotificationsOverWelcome();
    }

    private void buildPickOnlyShell() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        root.addView(subScreenHeader("Local models"));

        tabHost = new LinearLayout(this);
        tabHost.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams tabLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        tabLp.setMargins(0, UiTheme.dp(this, 10), 0, UiTheme.dp(this, 10));
        tabHost.setLayoutParams(tabLp);
        root.addView(tabHost);

        bannerHost = new LinearLayout(this);
        bannerHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(bannerHost);

        pageHost = new FrameLayout(this);
        ScrollView scroll = new ScrollView(this);
        scroll.addView(pageHost);
        root.addView(scroll, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        setContentView(root);
        tab = ModelCatalog.downloadedCount(this, models) > 0
            ? TAB_MY_MODELS : TAB_EXPLORE;
        refreshPickOnly();
    }

    /** Back arrow plus title, the sub-screen chrome other screens use. */
    private LinearLayout subScreenHeader(String title) {
        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.CENTER_VERTICAL);
        TextView back = UiTheme.text(this, UiTheme.TEXT_HEADLINE, UiTheme.COLOR_TEXT, false);
        back.setText("<");
        back.setGravity(Gravity.CENTER);
        back.setContentDescription("Back");
        int backSize = UiTheme.dp(this, UiTheme.ICON_BTN);
        back.setLayoutParams(new LinearLayout.LayoutParams(backSize, backSize));
        back.setOnClickListener(v -> finish());
        top.addView(back);
        TextView titleView = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        titleView.setText(title);
        top.addView(titleView);
        return top;
    }

    // ----- shared small builders ----------------------------------

    private TextView headline(String text) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_HEADLINE, UiTheme.COLOR_TEXT, true);
        t.setText(text);
        t.setPadding(0, UiTheme.dp(this, 20), 0, UiTheme.dp(this, 10));
        return t;
    }

    private void setPage(LinearLayout page) {
        ScrollView scroll = new ScrollView(this);
        scroll.addView(page);
        pageHost.removeAllViews();
        pageHost.addView(scroll);
    }

    /** Filled pill with a right arrow, the reference's primary action. */
    private LinearLayout pillButton(String label, View.OnClickListener action) {
        LinearLayout pill = new LinearLayout(this);
        pill.setOrientation(LinearLayout.HORIZONTAL);
        pill.setGravity(Gravity.CENTER);
        pill.setBackground(UiTheme.pill(this, UiTheme.COLOR_ACCENT));
        int h = UiTheme.dp(this, 20);
        int v = UiTheme.dp(this, 12);
        pill.setPadding(h, v, h, v);
        TextView t = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_ON_ACCENT, true);
        t.setText(label);
        pill.addView(t);
        pill.addView(UiTheme.iconView(this, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_ON_ACCENT));
        pill.setOnClickListener(action);
        return pill;
    }

    /**
     * The shared onboarding bottom bar: Back text at the left
     * (invisible on step 1 so the baseline never moves), filled
     * pill with arrow at the right.
     */
    private void setBottomBar(String pillLabel, View.OnClickListener pillAction,
                              boolean showBack, View.OnClickListener backAction) {
        bottomBar.removeAllViews();
        TextView back = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_MUTED, false);
        back.setText("Back");
        back.setContentDescription("Back");
        int bp = UiTheme.dp(this, 10);
        back.setPadding(bp, bp, bp, bp);
        back.setVisibility(showBack ? View.VISIBLE : View.INVISIBLE);
        if (backAction != null) back.setOnClickListener(backAction);
        bottomBar.addView(back);
        bottomBar.addView(SheetUi.hSpacer(this));
        bottomBar.addView(pillButton(pillLabel, pillAction));
    }

    private void slotDialog(String title, String body) {
        new AlertDialog.Builder(this)
            .setTitle(title)
            .setMessage(body)
            .setPositiveButton("OK", null)
            .show();
        diag("local models slot tapped: " + title);
    }

    // ----- notifications ------------------------------------------

    private boolean notificationsGrantedNow() {
        if (Build.VERSION.SDK_INT < 33) return true;
        return checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS)
            == PackageManager.PERMISSION_GRANTED;
    }

    private void askNotificationsOverWelcome() {
        if (pickOnly || notifAsked) return;
        notifAsked = true;
        if (Build.VERSION.SDK_INT >= 33 && !notifGranted) {
            diag("onboarding: notification ask over welcome step");
            requestPermissions(
                new String[]{android.Manifest.permission.POST_NOTIFICATIONS},
                REQ_NOTIFICATIONS);
        }
    }

    @Override
    public void onRequestPermissionsResult(int requestCode,
                                           String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        boolean granted = grantResults.length > 0
            && grantResults[0] == PackageManager.PERMISSION_GRANTED;
        if (requestCode == REQ_NOTIFICATIONS) {
            notifGranted = granted;
            diag("onboarding: notifications " + (granted ? "granted" : "not granted"));
            if (step == STEP_POWERUPS) {
                if (granted) {
                    try { Core.nativePulse("first_run_powerup_done"); }
                    catch (Throwable ignored) {}
                }
                showPowerUpsStep();
            }
            return;
        }
        if (requestCode == REQ_MEDIA) {
            diag("onboarding: media " + (granted ? "granted" : "not granted"));
            if (step == STEP_STORAGE) showStorageStep();
            return;
        }
        if (requestCode == REQ_MIC) {
            diag("onboarding: microphone " + (granted ? "granted" : "not granted"));
            if (step == STEP_POWERUPS) {
                if (granted) {
                    try { Core.nativePulse("first_run_powerup_done"); }
                    catch (Throwable ignored) {}
                }
                showPowerUpsStep();
            }
        }
    }

    /**
     * If the provider sheet ever runs as its own screen instead of
     * a dialog, its save lands while this activity is paused; on
     * return, repaint the provider step in its connected state.
     * The dialog case is covered by pollProviderSave.
     */
    @Override
    protected void onResume() {
        super.onResume();
        if (pickOnly) return;
        if (step == STEP_PROVIDER
                && connectedProvider() != null) {
            providerWatching = false;
            showProviderStep();
            return;
        }
        // KG42: the storage and PowerUps steps paint grant
        // state that changes on system surfaces (the
        // all-files page, the battery door, system
        // settings). Coming back re-reads the facts and
        // repaints; a storage grant that lands after this
        // page's own Allow advances the flow on its own,
        // after the named beat, as the original does.
        if (step == STEP_STORAGE) {
            if (storageRequested && FirstRunCaps.allFilesGranted(this)) {
                storageRequested = false;
                diag("onboarding: all-files granted from the storage step, advancing");
                try { Core.nativePulse("first_run_storage_granted"); }
                catch (Throwable ignored) {}
                long delay = 750;
                try { delay = Core.nativeFirstRunStorageAdvanceDelayMs(); }
                catch (Throwable ignored) {}
                poller.postDelayed(() -> {
                    if (step == STEP_STORAGE) goNext(STEP_STORAGE);
                }, Math.max(0, delay));
            }
            showStorageStep();
        } else if (step == STEP_POWERUPS) {
            showPowerUpsStep();
        }
    }

    // ----- first run steps ----------------------------------------

    /** The live step list, in flow order. The restore
     *  step joins only when restoring; a step switched
     *  off by its named setting leaves the list. */
    private List<Integer> stepList() {
        List<Integer> list = new ArrayList<>();
        list.add(STEP_WELCOME);
        if (stepEnabled("storage")) list.add(STEP_STORAGE);
        if (restoring && stepEnabled("restore")) list.add(STEP_RESTORE);
        list.add(STEP_MODEL);
        list.add(STEP_PROVIDER);
        if (stepEnabled("powerups")) list.add(STEP_POWERUPS);
        list.add(STEP_PRIVACY);
        list.add(STEP_DONE);
        return list;
    }

    private boolean stepEnabled(String name) {
        try { return Core.nativeFirstRunStepEnabled(name); }
        catch (Throwable t) {
            diag("onboarding: first-run step switch read failed for "
                + name + " (" + t + "), treating the step as on");
            return true;
        }
    }

    /** Rebuild the dots for the live step list and mark
     *  the current step's position in it. The welcome
     *  step shows no dots, as in the original. */
    private void refreshDots(int forStep) {
        if (dotsHost == null) return;
        dotsHost.removeAllViews();
        if (forStep == STEP_WELCOME) {
            dotsHost.setVisibility(View.GONE);
            return;
        }
        dotsHost.setVisibility(View.VISIBLE);
        List<Integer> list = stepList();
        dots = new StepDots(this, list.size());
        dots.setStep(Math.max(0, list.indexOf(forStep)));
        dotsHost.addView(dots.view(), new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));
    }

    /** Show the step after the given one in the live list. */
    private void goNext(int from) {
        List<Integer> list = stepList();
        int i = list.indexOf(from);
        if (i < 0 || i + 1 >= list.size()) return;
        showStep(list.get(i + 1));
    }

    /** Show the step before the given one in the live list. */
    private void goBack(int from) {
        List<Integer> list = stepList();
        int i = list.indexOf(from);
        if (i <= 0) return;
        showStep(list.get(i - 1));
    }

    private void showStep(int target) {
        switch (target) {
            case STEP_WELCOME: showWelcome(); break;
            case STEP_STORAGE: showStorageStep(); break;
            case STEP_RESTORE: showRestoreStep(); break;
            case STEP_MODEL: showModelStep(); break;
            case STEP_PROVIDER: showProviderStep(); break;
            case STEP_POWERUPS: showPowerUpsStep(); break;
            case STEP_PRIVACY: showPrivacyStep(); break;
            case STEP_DONE: showSummaryStep(); break;
            default: break;
        }
    }

    private void showWelcome() {
        step = STEP_WELCOME;
        refreshDots(STEP_WELCOME);

        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setGravity(Gravity.CENTER_HORIZONTAL);

        ImageView mark = new ImageView(this);
        mark.setImageResource(R.mipmap.ic_launcher);
        int markSize = UiTheme.dp(this, 72);
        LinearLayout.LayoutParams markLp = new LinearLayout.LayoutParams(markSize, markSize);
        markLp.setMargins(0, UiTheme.dp(this, 36), 0, 0);
        mark.setLayoutParams(markLp);
        page.addView(mark);

        TextView head = headline("Welcome to Alpha83");
        head.setGravity(Gravity.CENTER);
        page.addView(head);

        TextView body = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_MUTED, false);
        body.setText("Your on-device assistant, right on your phone. "
            + "Your chats and the model itself stay here. Let's get you set up.");
        body.setGravity(Gravity.CENTER);
        page.addView(body);

        // Two choice cards, the original's welcome shape:
        // Start fresh (primary) and Restore from a backup.
        // The Restore card is a real door since KG42: it
        // puts the restore step in the flow, where a picked
        // backup file is recorded as the pending restore
        // for the backup and restore path (RestoreDoor).
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout.LayoutParams cardLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        cardLp.setMargins(0, UiTheme.dp(this, 24), 0, 0);
        card.setLayoutParams(cardLp);
        LinearLayout cardRow = new LinearLayout(this);
        cardRow.setOrientation(LinearLayout.HORIZONTAL);
        cardRow.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView cardTitle = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        cardTitle.setText("Start fresh");
        col.addView(cardTitle);
        TextView cardBody = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        cardBody.setText("Set up a brand new Alpha83 on this phone.");
        col.addView(cardBody);
        cardRow.addView(col);
        cardRow.addView(UiTheme.iconView(this, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        card.addView(cardRow);
        card.setOnClickListener(v -> {
            restoring = false;
            goNext(STEP_WELCOME);
        });
        page.addView(card);

        LinearLayout restoreCard = UiTheme.rowCard(this);
        LinearLayout.LayoutParams restoreLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        restoreLp.setMargins(0, UiTheme.dp(this, 12), 0, 0);
        restoreCard.setLayoutParams(restoreLp);
        LinearLayout restoreRow = new LinearLayout(this);
        restoreRow.setOrientation(LinearLayout.HORIZONTAL);
        restoreRow.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout restoreCol = new LinearLayout(this);
        restoreCol.setOrientation(LinearLayout.VERTICAL);
        restoreCol.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView restoreTitle = UiTheme.text(this, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        restoreTitle.setText("Restore from a backup");
        restoreCol.addView(restoreTitle);
        TextView restoreBody = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        restoreBody.setText("Bring back your chats and settings from a backup file.");
        restoreCol.addView(restoreBody);
        restoreRow.addView(restoreCol);
        restoreRow.addView(UiTheme.iconView(this, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        restoreCard.addView(restoreRow);
        restoreCard.setOnClickListener(v -> {
            restoring = true;
            diag("onboarding: restore picked on the welcome step");
            goNext(STEP_WELCOME);
        });
        page.addView(restoreCard);

        setPage(page);
        setBottomBar("Get started", v -> {
            restoring = false;
            goNext(STEP_WELCOME);
        }, false, null);
    }

    // ----- storage step (KG42) --------------------------------

    /**
     * The storage step, in the original's shape: a badge
     * headline that swaps to the granted wording when
     * all-files access lands, an Optional body that names
     * the fallback in the same breath, and one card per
     * permission, each with its own inline Allow button.
     * The bottom pill reads "Skip for now" until any
     * grant lands, then "Continue". Granting all-files
     * from this page advances the flow on its own after
     * the named beat, as the original does.
     */
    private void showStorageStep() {
        step = STEP_STORAGE;
        refreshDots(STEP_STORAGE);
        boolean allFiles = FirstRunCaps.allFilesGranted(this);
        boolean media = FirstRunCaps.mediaGranted(this);
        diag("onboarding: storage step, all-files "
            + (allFiles ? "granted" : "not granted") + ", media "
            + (media ? "granted" : "not granted"));

        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.addView(headline(allFiles
            ? "File access is on" : "Allow file access"));
        TextView body = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        body.setText("Optional. Without it, Alpha83 works in its own "
            + "folder and asks through the system picker when a task "
            + "needs your files.");
        page.addView(body);

        if (Build.VERSION.SDK_INT < 30) {
            page.addView(PowerCard.card(this, R.drawable.ic_folder,
                "Storage access",
                allFiles
                    ? "Ready: the file and shell tools can reach your folders"
                    : "Read and edit any folder, the way the file and shell tools expect.",
                allFiles, "Allow",
                v -> {
                    storageRequested = true;
                    FirstRunCaps.openAllFilesDoor(this);
                }));
        } else if (FirstRunCaps.allFilesDoorAvailable(this)) {
            page.addView(PowerCard.card(this, R.drawable.ic_folder,
                "All files access",
                allFiles
                    ? "Ready: the file and shell tools can reach your folders"
                    : "Read and edit any folder, the way the file and shell tools expect.",
                allFiles, "Allow",
                v -> {
                    storageRequested = true;
                    if (!FirstRunCaps.openAllFilesDoor(this)) {
                        diag("onboarding: all-files door did not open");
                    }
                }));
        } else {
            TextView note = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            note.setText("All files access is not available on this "
                + "device. Alpha83 keeps working in its own folder.");
            note.setPadding(0, UiTheme.dp(this, 12), 0, 0);
            page.addView(note);
        }

        // Full access already reads everything the media
        // card would; the card hides once all-files lands,
        // as in the original.
        if (!allFiles) {
            boolean modern = Build.VERSION.SDK_INT >= 33;
            page.addView(PowerCard.card(this,
                modern ? R.drawable.ic_wave : R.drawable.ic_image,
                modern ? "Audio access" : "Photos and media",
                media
                    ? "Ready: your audio is readable"
                    : (modern
                        ? "Read your music and other audio."
                        : "Read your photos, videos and music."),
                media, "Allow",
                v -> requestPermissions(
                    new String[]{FirstRunCaps.mediaPermission()},
                    REQ_MEDIA)));
        }

        setPage(page);
        setBottomBar(allFiles || media ? "Continue" : "Skip for now",
            v -> goNext(STEP_STORAGE), true, v -> goBack(STEP_STORAGE));
    }

    // ----- restore step (KG42) --------------------------------

    /**
     * The restore step, in the original's shape: two
     * cards, one for chats and one for settings, each
     * with its own Choose a file button. A pick goes to
     * RestoreDoor as the pending restore for the backup
     * and restore path (KG41); the cards say that
     * plainly and never show a done check, because
     * nothing has been restored yet. The bottom pill
     * reads "Skip" until a pick is recorded, then
     * "Continue".
     */
    private void showRestoreStep() {
        step = STEP_RESTORE;
        refreshDots(STEP_RESTORE);
        String chatsName = RestoreDoor.pendingName(this, RestoreDoor.KIND_CHATS);
        String settingsName = RestoreDoor.pendingName(this, RestoreDoor.KIND_SETTINGS);
        diag("onboarding: restore step, chats pick "
            + (chatsName != null ? "recorded" : "none") + ", settings pick "
            + (settingsName != null ? "recorded" : "none"));

        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.addView(headline("Restore from a backup"));
        TextView body = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        body.setText("Pick the backup files to bring back. The restore "
            + "engine arrives with the backup and restore release; a "
            + "file you pick here is kept as the pending restore for "
            + "it, and nothing on this phone changes yet.");
        page.addView(body);

        page.addView(PowerCard.card(this, R.drawable.ic_chat,
            "Restore chats",
            chatsName != null
                ? "File picked: " + trimName(chatsName)
                    + ". Kept as the pending chats restore."
                : "Bring back your chats from a backup file.",
            false, chatsName != null ? "Choose another" : "Choose a file",
            v -> openRestorePicker(REQ_RESTORE_CHATS)));
        page.addView(PowerCard.card(this, R.drawable.ic_sliders,
            "Restore settings",
            settingsName != null
                ? "File picked: " + trimName(settingsName)
                    + ". Kept as the pending settings restore."
                : "Bring back your settings from a backup file.",
            false, settingsName != null ? "Choose another" : "Choose a file",
            v -> openRestorePicker(REQ_RESTORE_SETTINGS)));

        setPage(page);
        boolean anyPick = chatsName != null || settingsName != null;
        setBottomBar(anyPick ? "Continue" : "Skip",
            v -> goNext(STEP_RESTORE), true, v -> goBack(STEP_RESTORE));
    }

    private void openRestorePicker(int requestCode) {
        Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        pick.addCategory(Intent.CATEGORY_OPENABLE);
        pick.setType("*/*");
        pick.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION
            | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        try {
            startActivityForResult(pick, requestCode);
        } catch (Throwable t) {
            diag("onboarding: restore picker did not open (" + t + ")");
            Toast.makeText(this, "No file picker is available on this phone.",
                Toast.LENGTH_LONG).show();
        }
    }

    /** A picked file's display name, cut at the named
     *  cap with an ellipsis when it runs long. */
    private String trimName(String name) {
        long max = 48;
        try { max = Core.nativeFirstRunRestoreNameMaxChars(); }
        catch (Throwable ignored) {}
        if (max > 0 && name.length() > max) {
            return name.substring(0, (int) max) + "...";
        }
        return name;
    }

    /** The display name for a picked content uri. */
    private String displayNameFor(Uri uri) {
        String name = null;
        try (Cursor c = getContentResolver().query(uri,
                new String[]{OpenableColumns.DISPLAY_NAME},
                null, null, null)) {
            if (c != null && c.moveToFirst()) name = c.getString(0);
        } catch (Throwable t) {
            diag("onboarding: picked file name read failed (" + t + ")");
        }
        return name != null ? name : "backup file";
    }

    // ----- PowerUps step (KG42) -------------------------------

    /**
     * The PowerUps checklist, in the original's shape:
     * "All optional" framing, one card per capability,
     * the row button labeled with that row's own verb,
     * and a granted row shown as a check badge with no
     * button. The rows come from core/30-first-run,
     * built from the capability facts read live at this
     * moment; returning to the step rebuilds them.
     */
    private void showPowerUpsStep() {
        step = STEP_POWERUPS;
        refreshDots(STEP_POWERUPS);
        notifGranted = FirstRunCaps.notificationsGranted(this);

        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.addView(headline("Power-ups"));
        TextView body = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        body.setText("All optional. You can turn any of these on later in Settings.");
        page.addView(body);

        int doneCount = 0;
        int rowCount = 0;
        try {
            String json = Core.nativeFirstRunChecklistJson(
                FirstRunCaps.factsJson(this));
            org.json.JSONObject doc = new org.json.JSONObject(json);
            org.json.JSONArray rows = doc.optJSONArray("rows");
            doneCount = doc.optInt("doneCount", 0);
            rowCount = doc.optInt("rowCount", 0);
            if (rows != null) {
                for (int i = 0; i < rows.length(); i++) {
                    org.json.JSONObject r = rows.optJSONObject(i);
                    if (r == null) continue;
                    final String id = r.optString("id", "");
                    page.addView(PowerCard.card(this, powerIconFor(id),
                        r.optString("title", ""), r.optString("body", ""),
                        r.optBoolean("done", false), r.optString("verb", ""),
                        v -> onPowerVerb(id)));
                }
            }
        } catch (Throwable t) {
            diag("onboarding: power-ups checklist build failed (" + t + ")");
            TextView note = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            note.setText("The capability list could not be built. "
                + "Every capability here can also be turned on later in Settings.");
            page.addView(note);
        }
        diag("onboarding: power-ups step, " + doneCount + " of "
            + rowCount + " capabilities on");
        try { Core.nativePulse("first_run_powerups_shown"); }
        catch (Throwable ignored) {}

        setPage(page);
        setBottomBar("Continue", v -> goNext(STEP_POWERUPS),
            true, v -> goBack(STEP_POWERUPS));
    }

    private int powerIconFor(String id) {
        switch (id) {
            case "notifications": return R.drawable.ic_chat;
            case "storage": return R.drawable.ic_folder;
            case "shizuku": return R.drawable.ic_shield;
            case "linux_env": return R.drawable.ic_code;
            case "microphone": return R.drawable.ic_mic;
            case "battery": return R.drawable.ic_bolt;
            default: return R.drawable.ic_widgets;
        }
    }

    /** Route one PowerUps row verb tap to the real door
     *  for that capability. Every door is a system
     *  surface or the Shizuku shim; the step repaints
     *  from live facts when the app comes back. */
    private void onPowerVerb(String id) {
        switch (id) {
            case "notifications":
                if (Build.VERSION.SDK_INT >= 33) {
                    requestPermissions(new String[]{
                        android.Manifest.permission.POST_NOTIFICATIONS},
                        REQ_NOTIFICATIONS);
                }
                break;
            case "storage":
                storageRequested = false;
                FirstRunCaps.openAllFilesDoor(this);
                break;
            case "microphone":
                requestPermissions(new String[]{
                    android.Manifest.permission.RECORD_AUDIO}, REQ_MIC);
                break;
            case "shizuku":
                onShizukuVerb();
                break;
            case "linux_env":
                // The environment door is its own
                // screen (0.36.140): the install and
                // repair actions live there, and the
                // step repaints from live facts when
                // the app comes back.
                startActivity(new android.content.Intent(
                    this, LinuxEnvActivity.class));
                break;
            case "battery":
                FirstRunCaps.openBatteryDoor(this);
                break;
            default:
                diag("onboarding: power-ups verb for an unknown row (" + id + ")");
                break;
        }
    }

    private void onShizukuVerb() {
        try {
            if (ShizukuShim.isAlive()
                    && !ShizukuShim.isPermissionGranted()) {
                ShizukuShim.requestPermission(this, granted -> {
                    diag("onboarding: shizuku permission "
                        + (granted ? "granted" : "not granted"));
                    if (step == STEP_POWERUPS) showPowerUpsStep();
                });
            } else {
                // Refresh: the facts are re-read live, so a
                // repaint is the honest refresh.
                diag("onboarding: shizuku refresh, installed "
                    + ShizukuShim.isInstalled(this) + ", alive "
                    + ShizukuShim.isAlive());
                showPowerUpsStep();
            }
        } catch (Throwable t) {
            diag("onboarding: shizuku verb failed (" + t + ")");
        }
    }

    private void showModelStep() {
        step = STEP_MODEL;
        refreshDots(STEP_MODEL);

        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.addView(headline("Pick your model"));

        TextView sub = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_MUTED, false);
        sub.setText("You can change this later in Settings, under Local models.");
        page.addView(sub);

        buildTierCards(page);

        statusLine = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        statusLine.setPadding(0, UiTheme.dp(this, 10), 0, 0);
        page.addView(statusLine);

        setPage(page);
        setModelBottomBar();
        attachRunningDownload();
    }

    private void setModelBottomBar() {
        if (pickOnly || bottomBar == null) return;
        boolean hasModel = ModelCatalog.downloadedCount(this, models) > 0;
        // The skip path keeps its meaning inside the bar pattern:
        // with nothing downloaded yet the pill reads "Skip for now".
        setBottomBar(hasModel ? "Continue" : "Skip for now",
            v -> showProviderStep(), true, v -> goBack(STEP_MODEL));
    }

    // ----- provider step (first run only) -------------------------

    /**
     * The provider this onboarding can call connected: the active
     * record when one is set, else the first saved record. The
     * sheet persists through ProviderStore and sets the active id
     * on save; the list fallback covers a save that landed without
     * an active pick. Null when nothing is saved yet.
     */
    private ProviderStore.Record connectedProvider() {
        String active = ProviderStore.activeId(this);
        if (active != null && !active.isEmpty()) {
            ProviderStore.Record r = ProviderStore.get(this, active);
            if (r != null) return r;
        }
        List<ProviderStore.Record> all = ProviderStore.list(this);
        return all.isEmpty() ? null : all.get(0);
    }

    /** Example services for the provider door, named from the real
     *  preset list the core ships, never a copied list here. */
    private String providerExamplesLine() {
        List<ProviderPresets.Preset> presets = ProviderPresets.all();
        if (presets.isEmpty()) {
            return "A service you connect with its web address, and "
                + "its key when it needs one.";
        }
        StringBuilder sb = new StringBuilder("Services like ");
        for (int i = 0; i < presets.size(); i++) {
            if (i > 0) sb.append(", ");
            sb.append(presets.get(i).name);
        }
        sb.append(".");
        return sb.toString();
    }

    /** One door card on the provider step: bold title, plain body. */
    private LinearLayout doorCard(String title, String body) {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(this, 12), 0, 0);
        card.setLayoutParams(lp);
        TextView t = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        t.setText(title);
        card.addView(t);
        TextView b = UiTheme.text(this, UiTheme.TEXT_NOTE, UiTheme.COLOR_MUTED, false);
        b.setText(body);
        b.setPadding(0, UiTheme.dp(this, 6), 0, 0);
        card.addView(b);
        return card;
    }

    private void openProviderSheet() {
        diag("onboarding: add provider sheet opened from provider step");
        AddProviderSheet.show(this);
        providerWatching = true;
        pollProviderSave();
    }

    /**
     * The sheet is a dialog over this activity, so no result comes
     * back through onActivityResult: while the provider step is on
     * screen, poll ProviderStore and repaint the step in its
     * connected state the moment a saved provider appears.
     */
    private void pollProviderSave() {
        if (providerPolling) return;
        providerPolling = true;
        poller.postDelayed(() -> {
            providerPolling = false;
            if (!providerWatching || step != STEP_PROVIDER) return;
            if (connectedProvider() != null) {
                providerWatching = false;
                diag("onboarding: provider saved during onboarding");
                showProviderStep();
            } else {
                pollProviderSave();
            }
        }, 600);
    }

    private void showProviderStep() {
        step = STEP_PROVIDER;
        refreshDots(STEP_PROVIDER);
        ProviderStore.Record connected = connectedProvider();
        providerWatching = connected == null;
        diag("onboarding: provider step, " + (connected == null
            ? "no provider connected"
            : "connected to " + connected.name));

        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.addView(headline("Connect a provider?"));

        TextView intro = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_MUTED, false);
        intro.setText("The model on this phone works offline, with no "
            + "connection at all. A provider service can be faster or "
            + "stronger. You can use either one, or both side by side, "
            + "and the model picker switches between them whenever "
            + "you like.");
        page.addView(intro);

        ModelEntry ready = readyModel();
        page.addView(doorCard("On this phone",
            ready != null
                ? TierCard.modelName(ready) + " is downloaded on this "
                    + "phone and ready to chat, with no connection at all."
                : "No model downloaded yet. You can go back and pick "
                    + "one, or add one later in Settings, under Local "
                    + "models."));

        if (connected == null) {
            page.addView(doorCard("A provider service",
                providerExamplesLine() + " Connect one and chats you "
                    + "send it run through that service instead of the "
                    + "model on this phone."));
            TextView skip = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            skip.setText("Don't want to connect a provider? Use the app "
                + "without one for now.");
            skip.setGravity(Gravity.CENTER);
            int sp = UiTheme.dp(this, 12);
            skip.setPadding(sp, UiTheme.dp(this, 20), sp, sp);
            skip.setOnClickListener(v -> goNext(STEP_PROVIDER));
            page.addView(skip);
            setPage(page);
            setBottomBar("Connect a provider", v -> openProviderSheet(),
                true, v -> goBack(STEP_PROVIDER));
            pollProviderSave();
        } else {
            String modelLine = connected.defaultModel != null
                && !connected.defaultModel.isEmpty()
                ? "Model: " + connected.defaultModel + "."
                : "Model picked later, in the provider settings.";
            LinearLayout card = doorCard("A provider service",
                "Connected: " + connected.name + ". " + modelLine);
            Button change = UiTheme.secondaryButton(this,
                "Connect a different provider");
            LinearLayout.LayoutParams changeLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            changeLp.setMargins(0, UiTheme.dp(this, 10), 0, 0);
            change.setLayoutParams(changeLp);
            change.setOnClickListener(v -> openProviderSheet());
            card.addView(change);
            page.addView(card);
            setPage(page);
            setBottomBar("Continue", v -> goNext(STEP_PROVIDER),
                true, v -> goBack(STEP_PROVIDER));
        }
    }

    private void showPrivacyStep() {
        step = STEP_PRIVACY;
        refreshDots(STEP_PRIVACY);

        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.addView(headline("Data Handling & Privacy"));

        TextView intro = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_MUTED, false);
        intro.setText("What stays on this phone depends on how you chat. "
            + "The on-device model keeps everything here; a provider you "
            + "connect receives what you send it.");
        page.addView(intro);

        page.addView(PrivacyRow.row(this, R.drawable.ic_privacy_chats,
            "On-device chats stay on this phone",
            "Chats with the model on this phone live on this device and "
                + "are never uploaded. Chats you send to a provider you "
                + "connected go to that provider instead."));
        page.addView(PrivacyRow.row(this, R.drawable.ic_privacy_device,
            "The model runs on this phone",
            "The on-device AI brain runs right here, on your hardware. "
                + "It works with no connection at all. A provider you "
                + "connect runs on that service, not on this phone."));
        page.addView(PrivacyRow.row(this, R.drawable.ic_privacy_pulse,
            "Diagnostics are your call",
            "The app can send small diagnostic pulses to our own server: event "
                + "names and step notes only, never your chat words. Turn them "
                + "off any time with the Auto pulse switch in the menu."));

        setPage(page);
        setBottomBar("Continue", v -> showSummaryStep(), true, v -> goBack(STEP_PRIVACY));
    }

    private void showSummaryStep() {
        step = STEP_DONE;
        refreshDots(STEP_DONE);

        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setGravity(Gravity.CENTER_HORIZONTAL);

        LinearLayout circle = new LinearLayout(this);
        circle.setGravity(Gravity.CENTER);
        circle.setBackground(UiTheme.pill(this, UiTheme.COLOR_ACCENT));
        int circleSize = UiTheme.dp(this, CHECK_CIRCLE_DP);
        LinearLayout.LayoutParams circleLp = new LinearLayout.LayoutParams(circleSize, circleSize);
        circleLp.setMargins(0, UiTheme.dp(this, 28), 0, 0);
        circle.setLayoutParams(circleLp);
        circle.addView(UiTheme.iconView(this, R.drawable.ic_check,
            CHECK_GLYPH_DP, UiTheme.COLOR_ON_ACCENT));
        page.addView(circle);

        TextView head = headline("You're all set");
        head.setGravity(Gravity.CENTER);
        page.addView(head);

        TextView body = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_MUTED, false);
        body.setText("Here is what's ready to go.");
        body.setGravity(Gravity.CENTER);
        page.addView(body);

        LinearLayout rows = new LinearLayout(this);
        rows.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams rowsLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rowsLp.setMargins(0, UiTheme.dp(this, 20), 0, 0);
        rows.setLayoutParams(rowsLp);

        ModelEntry ready = readyModel();
        if (ready != null) {
            rows.addView(doneRow(true, "Model ready: " + ready.title,
                TierCard.modelName(ready)
                    + " is downloaded on this phone and ready to chat."));
        } else {
            rows.addView(doneRow(false, "No model yet",
                "You can pick one any time in Settings, under Local models."));
        }
        // A saved provider is a ready way to chat on its own, even
        // with no local model above: the summary names it as ready,
        // and Start chatting finishes the same either way.
        ProviderStore.Record connected = connectedProvider();
        if (connected != null) {
            String modelLine = connected.defaultModel != null
                && !connected.defaultModel.isEmpty()
                ? connected.defaultModel
                : "model picked later";
            rows.addView(doneRow(true, "Provider connected: " + connected.name,
                "Chats can run through " + connected.name + " (" + modelLine
                    + "). The model picker switches between it and a local "
                    + "model whenever you like."));
        } else {
            rows.addView(doneRow(false, "No provider connected",
                "You can connect one any time under Providers."));
        }
        // KG42 rows: named only from live facts and the
        // restore door's record, never from what the flow
        // hoped happened.
        if (stepEnabled("storage")) {
            if (FirstRunCaps.allFilesGranted(this)) {
                rows.addView(doneRow(true, "File access on",
                    "The file and shell tools can reach your folders directly."));
            } else if (FirstRunCaps.mediaGranted(this)) {
                rows.addView(doneRow(true, "Media access on",
                    "Your photos, videos and music are readable."));
            }
        }
        String chatsPick = RestoreDoor.pendingName(this, RestoreDoor.KIND_CHATS);
        String settingsPick = RestoreDoor.pendingName(this, RestoreDoor.KIND_SETTINGS);
        if (chatsPick != null || settingsPick != null) {
            StringBuilder sb = new StringBuilder("Kept as the pending restore: ");
            if (chatsPick != null) sb.append("chats (").append(trimName(chatsPick)).append(")");
            if (chatsPick != null && settingsPick != null) sb.append(", ");
            if (settingsPick != null) sb.append("settings (").append(trimName(settingsPick)).append(")");
            sb.append(". Nothing has been restored yet.");
            rows.addView(doneRow(false, "Restore file picked", sb.toString()));
        }
        if (stepEnabled("powerups")) {
            try {
                org.json.JSONObject doc = new org.json.JSONObject(
                    Core.nativeFirstRunChecklistJson(FirstRunCaps.factsJson(this)));
                int done = doc.optInt("doneCount", 0);
                int total = doc.optInt("rowCount", 0);
                if (total > 0) {
                    rows.addView(doneRow(done > 0,
                        "Power-ups: " + done + " of " + total + " on",
                        done == total
                            ? "Every offered capability is on."
                            : "The rest can be turned on later in Settings."));
                }
            } catch (Throwable t) {
                diag("onboarding: summary power-ups count failed (" + t + ")");
            }
        }
        if (notifGranted) {
            rows.addView(doneRow(true, "Notifications on",
                "Alpha83 can tell you when a download or a long run finishes."));
        } else {
            rows.addView(doneRow(false, "Notifications off",
                "You can turn them on later in the system settings for this app."));
        }
        page.addView(rows);

        setPage(page);
        setBottomBar("Start chatting", v -> finish(), true, v -> goBack(STEP_DONE));
    }

    /** A summary row: check badge when the thing is really ready. */
    private View doneRow(boolean done, String title, String body) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rowLp.setMargins(0, UiTheme.dp(this, 10), 0, UiTheme.dp(this, 10));
        row.setLayoutParams(rowLp);

        LinearLayout badge = new LinearLayout(this);
        badge.setGravity(Gravity.CENTER);
        badge.setBackground(UiTheme.pill(this,
            done ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_EDGE));
        int size = UiTheme.dp(this, ROW_CIRCLE_DP);
        LinearLayout.LayoutParams badgeLp = new LinearLayout.LayoutParams(size, size);
        badgeLp.setMargins(0, 0, UiTheme.dp(this, 12), 0);
        badge.setLayoutParams(badgeLp);
        badge.addView(UiTheme.iconView(this,
            done ? R.drawable.ic_check : R.drawable.ic_download,
            UiTheme.ICON_GLYPH,
            done ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_MUTED));
        row.addView(badge);

        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView t = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        t.setText(title);
        col.addView(t);
        TextView b = UiTheme.text(this, UiTheme.TEXT_NOTE, UiTheme.COLOR_MUTED, false);
        b.setText(body);
        col.addView(b);
        row.addView(col);
        return row;
    }

    /** The picked model if it is really on disk, else any downloaded one. */
    private ModelEntry readyModel() {
        ModelEntry current = ModelCatalog.currentEntry(this, models);
        if (current != null && ModelCatalog.isDownloaded(this, current)) return current;
        for (ModelEntry e : models) {
            if (ModelCatalog.isDownloaded(this, e)) return e;
        }
        return null;
    }

    /**
     * Every first-run exit lands here: the closing step's Start
     * chatting button, backing out of the welcome step, any other
     * finish the flow grows later. Leaving the first-run flow
     * writes the onboarding-done mark (UiSettings), so a user who
     * skipped setup and never downloaded a model or saved a
     * provider is not offered onboarding again on every cold
     * start (0.36.16, ledger NG38). Before this, the flow wrote
     * nothing when it finished and the launch gate could only
     * infer completion from a model or a provider. Pick-only
     * mode is a model picker sub-screen, not onboarding, and
     * never writes the mark.
     */
    @Override
    public void finish() {
        if (!pickOnly) {
            UiSettings.setOnboardingDone(this);
        }
        super.finish();
    }

    @Override
    public void onBackPressed() {
        if (!pickOnly) {
            if (step != STEP_WELCOME) { goBack(step); return; }
        }
        super.onBackPressed();
    }

    // ----- tier cards and downloads (both flows) ------------------

    private final TierCard.ActionListener cardActions = new TierCard.ActionListener() {
        @Override public void onDownload(ModelEntry e) { onCardDownload(e); }
        @Override public void onUseCurrent(ModelEntry e) { onUseCurrent(e); }
        @Override public void onDelete(ModelEntry e) { onDeleteModel(e); }
        @Override public void onLimits(ModelEntry e) {
            LocalModelSettingsSheet.show(OnboardingActivity.this, e);
        }
    };

    private void buildTierCards(LinearLayout page) {
        buildTierCards(page, models);
    }

    private void buildTierCards(LinearLayout page,
                                  List<ModelEntry> rows) {
        cards.clear();
        ModelEntry current = ModelCatalog.currentEntry(this, rows);
        for (ModelEntry e : rows) {
            TierCard card = new TierCard(this, e);
            card.setActionListener(cardActions);
            card.setOwnedState(ModelCatalog.isDownloaded(this, e), e == current);
            cards.add(card);
            page.addView(card.view());
        }
    }

    private void refreshOwnedStates() {
        ModelEntry current = ModelCatalog.currentEntry(this, models);
        for (TierCard c : cards) {
            c.setOwnedState(ModelCatalog.isDownloaded(this, c.entry()),
                c.entry() == current);
        }
        if (!pickOnly && step == STEP_MODEL) setModelBottomBar();
    }

    private void onCardDownload(ModelEntry e) {
        if (downloading) return;
        if (ModelCatalog.isDownloaded(this, e)) return;
        if (e == failedEntry) {
            startDownloadFor(e);
            return;
        }
        new AlertDialog.Builder(this)
            .setTitle("Download model?")
            .setMessage("This will download the model to your device. It is "
                + TierCard.sizeLine(e) + " in size."
                + (e.hasCompanion()
                    ? " Its vision and audio file is "
                        + e.companionSizeText()
                        + " more, and downloads right after it."
                    : ""))
            .setPositiveButton("Continue with download", (d, w) -> {
                // Same preference file and key MainActivity reads.
                SharedPreferences prefs =
                    getSharedPreferences(MainActivity.class.getSimpleName(), MODE_PRIVATE);
                prefs.edit().putString("model_file", e.fileName).apply();
                diag("chooser: picked " + e.id);
                startDownloadFor(e);
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void onUseCurrent(ModelEntry e) {
        SharedPreferences prefs =
            getSharedPreferences(MainActivity.class.getSimpleName(), MODE_PRIVATE);
        prefs.edit().putString("model_file", e.fileName).apply();
        diag("chooser: set current model " + e.id);
        refreshOwnedStates();
        if (pickOnly) refreshPickOnly();
    }

    private void onDeleteModel(ModelEntry e) {
        File f = new File(getFilesDir(), e.fileName);
        File part = new File(getFilesDir(), e.fileName + ".part");
        boolean removed = f.delete();
        if (part.exists()) removed = part.delete() || removed;
        // A paired model deletes as a pair: the companion file
        // and its record go with the model. There is no separate
        // delete for a companion.
        if (e.hasCompanion()) {
            File comp = new File(getFilesDir(), e.companionFileName);
            File compPart = new File(getFilesDir(),
                e.companionFileName + ".part");
            if (comp.exists()) removed = comp.delete() || removed;
            if (compPart.exists()) removed = compPart.delete() || removed;
            diag("chooser: deleted companion " + e.companionFileName
                + " with its model");
        }
        if (UserModels.isUserModel(e)) {
            // remove() drops the companion record with the model's.
            UserModels.remove(this, e.fileName);
            models.remove(e);
            libraryModels.remove(e);
        }
        diag("chooser: deleted model " + e.id + " removed=" + removed);
        refreshOwnedStates();
        if (pickOnly) refreshPickOnly();
    }

    // ----- import file (Explore, pick-only) -----------------------

    /** The system file pick behind the "Import file" button. */
    private void launchImportPicker() {
        Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        pick.addCategory(Intent.CATEGORY_OPENABLE);
        // GGUF has no registered MIME type, so the pick offers all
        // files and the validation after the copy does the gating.
        pick.setType("*/*");
        try {
            startActivityForResult(pick, REQ_IMPORT_FILE);
            diag("local models import: file pick launched");
        } catch (Exception e) {
            diag("local models import: no file picker available: " + e);
            slotDialog("Import file",
                "This phone has no file picker to offer, so a model "
                    + "file cannot be picked here.");
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQ_IMPORT_SAFETENSORS_TREE) {
            if (resultCode != RESULT_OK || data == null
                    || data.getData() == null) {
                diag("safetensors import: pick cancelled");
                return;
            }
            importSafetensorsTree(data.getData());
            return;
        }
        if (requestCode == REQ_RESTORE_CHATS
                || requestCode == REQ_RESTORE_SETTINGS) {
            String kind = requestCode == REQ_RESTORE_CHATS
                ? RestoreDoor.KIND_CHATS : RestoreDoor.KIND_SETTINGS;
            if (resultCode != RESULT_OK || data == null || data.getData() == null) {
                diag("onboarding: restore " + kind + " pick cancelled");
                return;
            }
            Uri uri = data.getData();
            RestoreDoor.recordPick(this, kind, uri, displayNameFor(uri));
            if (step == STEP_RESTORE) showRestoreStep();
            return;
        }
        if (requestCode != REQ_IMPORT_FILE) return;
        if (resultCode != RESULT_OK || data == null || data.getData() == null) {
            diag("local models import: pick cancelled");
            return;
        }
        copyImportedModel(data.getData());
    }

    /** The picked file's display name, or null when the provider hides it. */
    private String pickedDisplayName(Uri uri) {
        try (Cursor c = getContentResolver().query(uri,
                new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (idx >= 0) return c.getString(idx);
            }
        } catch (Exception e) {
            diag("local models import: display name read failed: " + e);
        }
        return null;
    }

    /** Keep only file-name-safe characters; the result names the copy on disk. */
    private static String sanitizeFileName(String name) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < name.length(); i++) {
            char ch = name.charAt(i);
            boolean safe = (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z')
                || (ch >= '0' && ch <= '9') || ch == '.' || ch == '-' || ch == '_';
            sb.append(safe ? ch : '_');
        }
        return sb.toString();
    }

    /**
     * Copy the picked GGUF into the model folder on a worker
     * thread (the file can be gigabytes), validate the copy, and
     * register it through UserModels so it joins the shared model
     * list. Any failure removes the copy and says why in a dialog:
     * a refusal states its reason, per the repo's diagnostics rule.
     */
    private void copyImportedModel(final Uri uri) {
        Toast.makeText(this, "Importing model file...", Toast.LENGTH_SHORT).show();
        new Thread(() -> {
            String failure = null;
            String finalName = null;
            File tmp = null;
            try {
                String display = pickedDisplayName(uri);
                if (display == null || display.trim().isEmpty()) {
                    failure = "the picked file has no name to import under";
                } else {
                    String name = sanitizeFileName(display.trim());
                    if (!name.toLowerCase(Locale.US).endsWith(".gguf")) {
                        failure = "the picked file is not a .gguf model file";
                    } else {
                        while (new File(getFilesDir(), name).exists()) {
                            name = "imported-" + name;
                        }
                        finalName = name;
                        tmp = new File(getFilesDir(), name + ".importing");
                        try (InputStream in = getContentResolver().openInputStream(uri);
                             OutputStream out = new FileOutputStream(tmp)) {
                            if (in == null) throw new Exception("the file could not be opened");
                            byte[] buf = new byte[COPY_BUFFER_BYTES];
                            int n;
                            while ((n = in.read(buf)) >= 0) out.write(buf, 0, n);
                        }
                        String problem = UserModels.validateGguf(tmp);
                        if (!problem.isEmpty()) {
                            failure = "the picked file failed the GGUF check: " + problem;
                        } else if (!tmp.renameTo(new File(getFilesDir(), name))) {
                            failure = "the copied file could not be moved into place";
                        } else {
                            tmp = null;
                            UserModels.register(this, name,
                                new File(getFilesDir(), name).length());
                        }
                    }
                }
            } catch (Exception e) {
                failure = "the copy failed: " + e.getMessage();
            }
            if (tmp != null && tmp.exists()) tmp.delete();
            final String failText = failure;
            final String okName = finalName;
            runOnUiThread(() -> {
                if (failText != null) {
                    diag("local models import FAILED: " + failText);
                    slotDialog("Import file", "The model was not imported: "
                        + failText + ".");
                    return;
                }
                diag("local models import done: " + okName);
                models.clear();
                models.addAll(ModelCatalog.load(this));
                libraryModels.clear();
                libraryModels.addAll(ModelCatalog.loadLibrary(this));
                tab = TAB_MY_MODELS;
                refreshPickOnly();
                Toast.makeText(this, "Imported " + okName + ". It is under My models.",
                    Toast.LENGTH_LONG).show();
            });
        }).start();
    }

    // ----- import from link (Explore, pick-only) ------------------

    /**
     * The dialog behind the "From link" button: one field for a
     * pasted GGUF link and a Download action. A link carries no
     * byte count, so the download starts in DownloadService's
     * unknown-length mode (the BYTES_UNKNOWN sentinel); the
     * service validates and registers the finished file through
     * UserModels, and this screen only watches the same static
     * state the catalog downloads report through.
     */
    private void showLinkDialog() {
        if (downloading || linkDownloading
                || "downloading".equals(DownloadService.state)) {
            slotDialog("From link",
                "A model download is already running. Wait for it to "
                    + "finish, then try the link again.");
            return;
        }
        EditText input = new EditText(this);
        input.setHint("Paste a GGUF link");
        input.setSingleLine(true);
        new AlertDialog.Builder(this)
            .setTitle("From link")
            .setMessage("Paste a direct link to a .gguf model file. "
                + "The size is not known up front; the file is checked "
                + "as a GGUF when the download finishes.")
            .setView(input)
            .setPositiveButton("Download",
                (d, w) -> startLinkDownload(input.getText().toString()))
            .setNegativeButton("Cancel", null)
            .show();
        diag("local models link: dialog opened");
    }

    /** Why a pasted link cannot be used, or an empty string when it can. */
    private String linkProblem(String link) {
        if (link.isEmpty()) return "no link was pasted";
        try {
            URL u = new URL(link);
            String proto = u.getProtocol();
            if (!"http".equals(proto) && !"https".equals(proto)) {
                return "the link must start with http:// or https://";
            }
            if (u.getHost() == null || u.getHost().isEmpty()) {
                return "the link has no server name in it";
            }
            return "";
        } catch (Exception e) {
            return "that link does not read as a web address";
        }
    }

    /**
     * The on-disk name for a linked model: the link path's last
     * segment, sanitized like an imported file's name, with a
     * .gguf ending (appended when the segment has none, since the
     * content check after the download is what gates the file).
     * A link whose path names no file gets LINK_DEFAULT_FILE_NAME.
     */
    private String linkFileNameFor(String link) {
        String segment = "";
        try {
            String path = new URL(link).getPath();
            if (path != null) segment = path.substring(path.lastIndexOf('/') + 1);
        } catch (Exception e) {
            diag("local models link: path read failed: " + e);
        }
        String name = sanitizeFileName(segment.trim());
        if (name.isEmpty() || ".".equals(name)) name = LINK_DEFAULT_FILE_NAME;
        if (!name.toLowerCase(Locale.US).endsWith(".gguf")) name = name + ".gguf";
        return name;
    }

    private void startLinkDownload(String raw) {
        String link = raw == null ? "" : raw.trim();
        String problem = linkProblem(link);
        if (!problem.isEmpty()) {
            diag("local models link FAILED: " + problem);
            slotDialog("From link", "The model was not imported: " + problem + ".");
            return;
        }
        String name = linkFileNameFor(link);
        // Same collision rule as the file import: never overwrite
        // a model already on the phone, and never take the file
        // name of a model already in the list (a link that names
        // a catalog file imports as its own user model instead).
        // A leftover .part file does not collide, so retrying the
        // same link resumes it.
        while (new File(getFilesDir(), name).exists() || modelNameTaken(name)) {
            name = "imported-" + name;
        }
        linkFileName = name;
        linkDownloading = true;
        linkSawDownloading = false;
        linkSettled = false;
        if (statusLine != null) {
            statusLine.setText("Downloading from link: 0 MB so far. The size is "
                + "not known up front. You can turn the screen off, it keeps going.");
        }
        diag("local models link download requested, file=" + name);
        Intent svc = new Intent(this, DownloadService.class);
        svc.putExtra("url", link);
        svc.putExtra("fileName", name);
        svc.putExtra("bytes", DownloadService.BYTES_UNKNOWN);
        if (Build.VERSION.SDK_INT >= 26) startForegroundService(svc);
        else startService(svc);
        pollLinkDownload();
    }

    private boolean modelNameTaken(String name) {
        for (ModelEntry e : models) if (name.equals(e.fileName)) return true;
        return false;
    }

    /**
     * The service's statics name this link run: the unknown mode
     * flag plus the file name this screen started. A fast finish
     * can land before the first poll sees the downloading state,
     * so a terminal state counts as this run's when both match,
     * and a stale terminal state from an earlier download (a
     * different file name) does not.
     */
    private boolean linkRunIsOurs() {
        return DownloadService.bytesUnknown && linkFileName != null
            && linkFileName.equals(DownloadService.activeFileName);
    }

    // If a link download is already running (the user backed out
    // and came back in), reattach its progress to the status line.
    private void attachRunningLinkDownload() {
        if (linkDownloading) return;
        if (!"downloading".equals(DownloadService.state)) return;
        if (!DownloadService.bytesUnknown) return;
        if (DownloadService.activeFileName == null
                || DownloadService.activeFileName.isEmpty()) return;
        linkFileName = DownloadService.activeFileName;
        linkDownloading = true;
        linkSawDownloading = true;
        linkSettled = false;
        pollLinkDownload();
    }

    private void pollLinkDownload() {
        poller.postDelayed(() -> {
            if (linkSettled || !linkDownloading) return;
            long done = DownloadService.doneBytes;
            long total = DownloadService.totalBytes;
            switch (DownloadService.state) {
                case "downloading":
                    linkSawDownloading = true;
                    if (statusLine != null) {
                        if (total > 0) {
                            statusLine.setText("Downloading from link: "
                                + (done / 1_000_000) + " of " + (total / 1_000_000)
                                + " MB. You can turn the screen off, it keeps going.");
                        } else {
                            statusLine.setText("Downloading from link: "
                                + (done / 1_000_000) + " MB so far. The size is not "
                                + "known up front. You can turn the screen off, "
                                + "it keeps going.");
                        }
                    }
                    pollLinkDownload();
                    break;
                case "done":
                    if (!linkSawDownloading && !linkRunIsOurs()) {
                        pollLinkDownload();
                        return;
                    }
                    linkSettled = true;
                    linkDownloading = false;
                    diag("local models link: download done " + linkFileName);
                    models.clear();
                    models.addAll(ModelCatalog.load(this));
                    libraryModels.clear();
                    libraryModels.addAll(ModelCatalog.loadLibrary(this));
                    tab = TAB_MY_MODELS;
                    refreshPickOnly();
                    Toast.makeText(this, "Imported " + linkFileName
                        + ". It is under My models.", Toast.LENGTH_LONG).show();
                    break;
                case "failed":
                    if (!linkSawDownloading && !linkRunIsOurs()) {
                        pollLinkDownload();
                        return;
                    }
                    linkSettled = true;
                    linkDownloading = false;
                    diag("local models link: download FAILED: " + DownloadService.detail);
                    if (statusLine != null) {
                        statusLine.setText("Download stopped: " + DownloadService.detail);
                    }
                    slotDialog("From link", "The model was not imported: "
                        + DownloadService.detail + ".");
                    break;
                default:
                    pollLinkDownload();
            }
        }, 600);
    }

    private void startDownloadFor(ModelEntry e) {
        downloading = true;
        sawDownloading = false;
        advanced = false;
        failedEntry = null;
        downloadingEntry = e;
        for (TierCard c : cards) {
            if (c.entry() == e) c.setDownloading();
            c.view().setEnabled(c.entry() == e);
        }
        if (statusLine != null) {
            statusLine.setText("Downloading: 0 of " + (e.bytes / 1_000_000)
                + " MB. You can turn the screen off, it keeps going.");
        }
        diag("chooser download requested, model=" + e.fileName);
        Intent svc = new Intent(this, DownloadService.class);
        svc.putExtra("url", e.url);
        svc.putExtra("fileName", e.fileName);
        svc.putExtra("bytes", e.bytes);
        if (e.hasCompanion()) {
            svc.putExtra("companionUrl", e.companionUrl);
            svc.putExtra("companionFileName", e.companionFileName);
            svc.putExtra("companionBytes", e.companionBytes);
        }
        if (Build.VERSION.SDK_INT >= 26) startForegroundService(svc);
        else startService(svc);
        pollDownload();
    }

    // If a download is already running (the user backed out and
    // came back in), reattach the progress to its card.
    private void attachRunningDownload() {
        if (!"downloading".equals(DownloadService.state)) return;
        SharedPreferences prefs =
            getSharedPreferences(MainActivity.class.getSimpleName(), MODE_PRIVATE);
        String saved = prefs.getString("model_file", null);
        if (saved == null) return;
        for (TierCard c : cards) {
            if (saved.equals(c.entry().fileName)) {
                downloading = true;
                sawDownloading = true;
                downloadingEntry = c.entry();
                c.setDownloading();
                for (TierCard o : cards) o.view().setEnabled(o == c);
                pollDownload();
                return;
            }
        }
    }

    private void pollDownload() {
        poller.postDelayed(() -> {
            if (advanced || downloadingEntry == null) return;
            long done = DownloadService.doneBytes;
            long total = DownloadService.totalBytes;
            TierCard card = cardFor(downloadingEntry);
            switch (DownloadService.state) {
                case "downloading":
                    sawDownloading = true;
                    if (card != null && total > 0) {
                        card.setPercent((int) (done * 100 / total));
                    }
                    if (statusLine != null) {
                        statusLine.setText("Downloading: " + (done / 1_000_000) + " of "
                            + (total / 1_000_000) + " MB"
                            + (DownloadService.detail.isEmpty() ? "" : " (" + DownloadService.detail + ")")
                            + ". You can turn the screen off, it keeps going.");
                    }
                    pollDownload();
                    break;
                case "done":
                    if (!sawDownloading) { pollDownload(); return; }
                    advanced = true;
                    downloading = false;
                    diag("chooser: download done " + downloadingEntry.id);
                    if (pickOnly) {
                        refreshOwnedStates();
                        refreshPickOnly();
                    } else {
                        showProviderStep();
                    }
                    break;
                case "failed":
                    if (!sawDownloading) { pollDownload(); return; }
                    advanced = true;
                    downloading = false;
                    failedEntry = downloadingEntry;
                    diag("chooser: download FAILED: " + DownloadService.detail);
                    if (card != null) card.setStopped();
                    for (TierCard c : cards) c.view().setEnabled(true);
                    if (statusLine != null) {
                        statusLine.setText("Download stopped: " + DownloadService.detail
                            + " Tap Download on the model again to resume.");
                    }
                    break;
                default:
                    pollDownload();
            }
        }, 600);
    }

    private TierCard cardFor(ModelEntry e) {
        for (TierCard c : cards) if (c.entry() == e) return c;
        return null;
    }

    // ----- pick-only Local models screen --------------------------

    private void refreshPickOnly() {
        if (perfTab != null) {
            perfTab.stop();
            perfTab = null;
        }
        buildBanner();
        buildTabs();
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        if (tab == TAB_MY_MODELS) buildMyModelsTab(page);
        else if (tab == TAB_EXPLORE) buildExploreTab(page);
        else buildPerformanceTab(page);
        pageHost.removeAllViews();
        pageHost.addView(page);
        if (tab == TAB_EXPLORE) {
            attachRunningDownload();
            attachRunningLinkDownload();
        }
    }

    private void buildTabs() {
        tabHost.removeAllViews();
        String[] labels = {"My models", "Explore", "Performance"};
        for (int i = 0; i < labels.length; i++) {
            final int idx = i;
            LinearLayout cell = new LinearLayout(this);
            cell.setOrientation(LinearLayout.VERTICAL);
            cell.setLayoutParams(new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
            TextView label = UiTheme.text(this, UiTheme.TEXT_BODY,
                i == tab ? UiTheme.COLOR_TEXT : UiTheme.COLOR_MUTED, i == tab);
            label.setText(labels[i]);
            label.setGravity(Gravity.CENTER);
            label.setPadding(0, UiTheme.dp(this, 8), 0, UiTheme.dp(this, 8));
            cell.addView(label);
            View underline = new View(this);
            underline.setBackground(UiTheme.pill(this,
                i == tab ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_EDGE));
            underline.setLayoutParams(new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, UiTheme.dp(this, 2)));
            cell.addView(underline);
            cell.setOnClickListener(v -> {
                tab = idx;
                diag("local models tab: " + labels[idx]);
                refreshPickOnly();
            });
            tabHost.addView(cell);
        }
    }

    /** The persistent device banner: real free RAM and free storage. */
    private void buildBanner() {
        bannerHost.removeAllViews();
        LinearLayout banner = UiTheme.rowCard(this);
        LinearLayout.LayoutParams bannerLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        bannerLp.setMargins(0, 0, 0, UiTheme.dp(this, 12));
        banner.setLayoutParams(bannerLp);

        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);

        LinearLayout tile = new LinearLayout(this);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(this, UiTheme.COLOR_TILE_BG, UiTheme.RADIUS_CARD));
        int tileSize = UiTheme.dp(this, BANNER_TILE_DP);
        LinearLayout.LayoutParams tileLp = new LinearLayout.LayoutParams(tileSize, tileSize);
        tileLp.setMargins(0, 0, UiTheme.dp(this, 12), 0);
        tile.setLayoutParams(tileLp);
        tile.addView(UiTheme.iconView(this, R.drawable.ic_chip,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_ON_ACCENT));
        row.addView(tile);

        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView heading = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        heading.setText("On this phone");
        col.addView(heading);
        double freeRamGb = ModelCatalog.freeRamBytes(this) / 1_000_000_000.0;
        double freeStorageGb = ModelCatalog.freeStorageBytes(this) / 1_000_000_000.0;
        TextView metrics = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        metrics.setText(String.format(Locale.US, "%.1f", freeRamGb) + " GB RAM free \u00B7 "
            + String.format(Locale.US, "%.1f", freeStorageGb) + " GB storage free");
        col.addView(metrics);
        row.addView(col);

        ImageView options = UiTheme.iconView(this, R.drawable.ic_sliders,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT);
        options.setContentDescription("Local model options");
        options.setOnClickListener(v -> slotDialog("Local model options",
            "Model options live in Settings for now. This button is a labeled "
                + "slot until they move here."));
        row.addView(options);

        banner.addView(row);
        bannerHost.addView(banner);
        diag("local models banner: free ram gb=" + freeRamGb
            + ", free storage gb=" + freeStorageGb);
    }

    private void buildMyModelsTab(LinearLayout page) {
        int downloaded = ModelCatalog.downloadedCount(this, libraryModels);
        if (downloaded == 0) {
            LinearLayout empty = UiTheme.rowCard(this);
            TextView head = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
            head.setText("No models added yet");
            empty.addView(head);
            TextView body = UiTheme.text(this, UiTheme.TEXT_NOTE, UiTheme.COLOR_MUTED, false);
            body.setText("Download a GGUF from Explore or import your own model "
                + "to get started.");
            body.setPadding(0, UiTheme.dp(this, 6), 0, 0);
            empty.addView(body);
            LinearLayout.LayoutParams goLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            goLp.setMargins(0, UiTheme.dp(this, 12), 0, 0);
            LinearLayout go = pillButton("Explore", v -> {
                tab = TAB_EXPLORE;
                refreshPickOnly();
            });
            go.setLayoutParams(goLp);
            empty.addView(go);
            page.addView(empty);
        } else {
            ModelEntry current = ModelCatalog.currentEntry(this, libraryModels);
            for (ModelEntry e : libraryModels) {
                if (!ModelCatalog.isDownloaded(this, e)) continue;
                page.addView(myModelRow(e, e == current));
            }
        }

        // Storage card: what local models cost and what is free.
        LinearLayout storage = UiTheme.rowCard(this);
        LinearLayout.LayoutParams storageLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        storageLp.setMargins(0, UiTheme.dp(this, 12), 0, 0);
        storage.setLayoutParams(storageLp);
        TextView sHead = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        sHead.setText("Storage");
        storage.addView(sHead);
        long used = ModelCatalog.usedByModelsBytes(this, libraryModels);
        double freeGb = ModelCatalog.freeStorageBytes(this) / 1_000_000_000.0;
        TextView sLine = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        sLine.setText(formatUsed(used) + " used by local models \u00B7 "
            + String.format(Locale.US, "%.1f", freeGb) + " GB free on this phone");
        sLine.setPadding(0, UiTheme.dp(this, 6), 0, 0);
        storage.addView(sLine);
        if (used == 0) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
            none.setText("No local model files yet.");
            storage.addView(none);
        }
        page.addView(storage);

        // Experimental features: an honest labeled slot. GPU preview
        // is not real in this engine build, so there is no live
        // looking toggle here.
        LinearLayout exp = UiTheme.rowCard(this);
        LinearLayout.LayoutParams expLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        expLp.setMargins(0, UiTheme.dp(this, 12), 0, 0);
        exp.setLayoutParams(expLp);
        TextView eHead = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        eHead.setText("Experimental features");
        exp.addView(eHead);
        TextView eSub = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        eSub.setText("GGUF GPU preview");
        exp.addView(eSub);
        TextView eSlot = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_WARNING, false);
        eSlot.setText("Labeled slot: GPU preview is not in this engine build yet, "
            + "so there is no switch to flip.");
        eSlot.setPadding(0, UiTheme.dp(this, 6), 0, 0);
        exp.addView(eSlot);
        page.addView(exp);
    }

    private View myModelRow(ModelEntry e, boolean isCurrent) {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(this, 6), 0, UiTheme.dp(this, 6));
        card.setLayoutParams(lp);
        TextView name = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        name.setText(TierCard.modelName(e));
        card.addView(name);
        TextView state = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        state.setText(TierCard.sizeLine(e) + " \u00B7 On this phone" + (isCurrent ? " - Current" : ""));
        card.addView(state);
        if (e.hasCompanion()) {
            TextView pair = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            pair.setText(ModelCatalog.isCompanionMissing(this, e)
                ? "Vision and audio file missing: text only for now"
                : e.senses);
            card.addView(pair);
        }
        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        actions.setPadding(0, UiTheme.dp(this, 10), 0, 0);
        if (!isCurrent) {
            Button use = UiTheme.secondaryButton(this, "Use this model");
            use.setOnClickListener(v -> onUseCurrent(e));
            actions.addView(use);
        }
        Button del = UiTheme.secondaryButton(this, "Delete");
        LinearLayout.LayoutParams delLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        delLp.setMargins(UiTheme.dp(this, 8), 0, 0, 0);
        del.setLayoutParams(delLp);
        del.setOnClickListener(v -> onDeleteModel(e));
        actions.addView(del);
        card.addView(actions);
        return card;
    }

    private String formatUsed(long bytes) {
        if (bytes < 1_000_000_000L) return (bytes / 1_000_000) + " MB";
        return String.format(Locale.US, "%.2f", bytes / 1_000_000_000.0) + " GB";
    }

    private void buildExploreTab(LinearLayout page) {
        // Format sub-tabs: GGUF is live, Safetensors is a labeled slot.
        LinearLayout formats = new LinearLayout(this);
        formats.setOrientation(LinearLayout.HORIZONTAL);
        formats.setGravity(Gravity.CENTER);
        String[] fmtLabels = {"GGUF", "Safetensors"};
        for (int i = 0; i < fmtLabels.length; i++) {
            final int idx = i;
            TextView t = UiTheme.segButton(this, fmtLabels[i], i == formatTab);
            LinearLayout.LayoutParams tLp = new LinearLayout.LayoutParams(
                0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            t.setLayoutParams(tLp);
            t.setOnClickListener(v -> {
                formatTab = idx;
                refreshPickOnly();
            });
            formats.addView(t);
        }
        page.addView(formats);

        // Source chips (NG12): Curated is our list; Hugging
        // Face is the hub search panel below. The chip row
        // only exists while the hub switch is on.
        if (HubSearchPanel.enabled(this)) {
            page.addView(buildSourceChips());
            if (hubSource) {
                HubSearchPanel panel = new HubSearchPanel(this,
                    hubState,
                    formatTab == FORMAT_SAFETENSORS
                        ? "safetensors" : "gguf",
                    (repoUrl, formatWire) ->
                        openHubFiles(repoUrl, formatWire));
                page.addView(panel.view());
                statusLine = UiTheme.text(this, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                statusLine.setPadding(0, UiTheme.dp(this, 10), 0, 0);
                page.addView(statusLine);
                return;
            }
        }

        if (formatTab == FORMAT_SAFETENSORS) {
            buildSafetensorsTab(page);
            return;
        }

        // Import row: both actions are real. "Import file" is a
        // system file pick that copies, validates, and registers
        // the GGUF through UserModels. "From link" downloads a
        // pasted GGUF link at an unknown length through
        // DownloadService, which validates and registers the
        // finished file the same way. Either way the model reaches
        // the chooser and the chat model picker.
        LinearLayout importRow = new LinearLayout(this);
        importRow.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams importLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        importLp.setMargins(0, UiTheme.dp(this, 12), 0, 0);
        importRow.setLayoutParams(importLp);
        Button fromLink = UiTheme.secondaryButton(this, "From link");
        fromLink.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        fromLink.setOnClickListener(v -> showLinkDialog());
        importRow.addView(fromLink);
        Button importFile = UiTheme.secondaryButton(this, "Import file");
        LinearLayout.LayoutParams fileLp = new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        fileLp.setMargins(UiTheme.dp(this, 8), 0, 0, 0);
        importFile.setLayoutParams(fileLp);
        importFile.setOnClickListener(v -> launchImportPicker());
        importRow.addView(importFile);
        page.addView(importRow);


        // Suggested section: heading plus the device subtitle in
        // the reference's three-fact pattern: the build device
        // name (Build.DEVICE, not the marketing model), total
        // memory at one decimal, and the chip class from the
        // core/01-config SoC mapping carried by ModelCatalog.
        // An unmapped SoC omits the third fact, never guesses it.
        TextView heading = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        heading.setText("Suggested for your phone");
        heading.setPadding(0, UiTheme.dp(this, 16), 0, 0);
        page.addView(heading);
        double totalGb = ModelCatalog.totalRamBytes(this) / 1_000_000_000.0;
        String chip = ModelCatalog.chipClass(this);
        TextView deviceLine = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        deviceLine.setText(ModelCatalog.deviceBuildName() + " \u00B7 "
            + String.format(Locale.US, "%.1f", totalGb) + " GB memory"
            + (chip.isEmpty() ? "" : " \u00B7 " + chip));
        page.addView(deviceLine);
        diag("local models suggested: device " + ModelCatalog.deviceBuildName()
            + ", total ram gb=" + totalGb + ", soc=" + ModelCatalog.socModel()
            + ", chip class=" + (chip.isEmpty() ? "(none)" : chip));

        // The Explore tab is a library surface: its cards come
        // from the library rows, so the multimodal pair is
        // listed here even though the first-run chooser (which
        // reads the chooser rows) never shows it.
        buildTierCards(page, libraryModels);

        // Free shelf: a read-only catalog list of the known free
        // models, under the existing Explore content. It renders
        // only entries the catalog actually carries and is
        // absent entirely when it carries none.
        View freeShelf = CatalogRows.freeShelfSection(this);
        if (freeShelf != null) page.addView(freeShelf);

        statusLine = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        statusLine.setPadding(0, UiTheme.dp(this, 10), 0, 0);
        page.addView(statusLine);
    }

    /** The Curated / Hugging Face source chips for Explore. */
    private View buildSourceChips() {
        LinearLayout chips = new LinearLayout(this);
        chips.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams chipsLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        chipsLp.setMargins(0, UiTheme.dp(this, 12), 0, 0);
        chips.setLayoutParams(chipsLp);
        int ch = UiTheme.dp(this, 14);
        int cv = UiTheme.dp(this, 8);
        TextView curated = UiTheme.text(this, UiTheme.TEXT_CHIP,
            hubSource ? UiTheme.COLOR_MUTED : UiTheme.COLOR_ON_ACCENT,
            !hubSource);
        curated.setText("Curated");
        curated.setBackground(hubSource
            ? UiTheme.roundedEdge(this, UiTheme.COLOR_SURFACE,
                UiTheme.COLOR_EDGE, 999, false)
            : UiTheme.pill(this, UiTheme.COLOR_ACCENT));
        curated.setPadding(ch, cv, ch, cv);
        curated.setOnClickListener(v -> {
            if (!hubSource) return;
            hubSource = false;
            refreshPickOnly();
        });
        chips.addView(curated);
        TextView hf = UiTheme.text(this, UiTheme.TEXT_CHIP,
            hubSource ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_MUTED,
            hubSource);
        hf.setText("Hugging Face");
        hf.setBackground(hubSource
            ? UiTheme.pill(this, UiTheme.COLOR_ACCENT)
            : UiTheme.roundedEdge(this, UiTheme.COLOR_SURFACE,
                UiTheme.COLOR_EDGE, 999, false));
        hf.setPadding(ch, cv, ch, cv);
        LinearLayout.LayoutParams hfLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        hfLp.setMargins(UiTheme.dp(this, 8), 0, 0, 0);
        hf.setLayoutParams(hfLp);
        hf.setOnClickListener(v -> {
            if (hubSource) return;
            hubSource = true;
            refreshPickOnly();
        });
        chips.addView(hf);
        return chips;
    }

    /**
     * View files on a hub result (NG12): list the repository
     * files from the hub, let the user pick one, and route
     * the pick through the standard link download flow. A
     * safetensors pick stops at a plain popup: conversion on
     * the phone is not built yet (KG14), so the honest move
     * is to name that and point at GGUF.
     */
    private void openHubFiles(String repoUrl, String formatWire) {
        String repo = repoUrl == null ? ""
            : repoUrl.replace("https://huggingface.co/", "");
        diag("hub view files: " + repo + " format=" + formatWire);
        final android.app.AlertDialog listing =
            new android.app.AlertDialog.Builder(this)
                .setTitle("View files")
                .setMessage("Listing the files in " + repo + "...")
                .setNegativeButton("Cancel", null)
                .show();
        new Thread(() -> {
            java.util.List<String> files = new ArrayList<>();
            String failure = "";
            try {
                java.net.URL api = new java.net.URL(
                    "https://huggingface.co/api/models/" + repo);
                java.net.HttpURLConnection conn =
                    (java.net.HttpURLConnection) api.openConnection();
                conn.setConnectTimeout(15000);
                conn.setReadTimeout(20000);
                conn.setRequestProperty("Accept", "application/json");
                int status = conn.getResponseCode();
                if (status < 200 || status >= 300) {
                    failure = Core.nativeHubErrorForStatus(status);
                } else {
                    java.io.ByteArrayOutputStream out =
                        new java.io.ByteArrayOutputStream();
                    java.io.InputStream in = conn.getInputStream();
                    byte[] buf = new byte[8192];
                    int n;
                    while ((n = in.read(buf)) >= 0) out.write(buf, 0, n);
                    in.close();
                    org.json.JSONObject obj = new org.json.JSONObject(
                        out.toString("UTF-8"));
                    org.json.JSONArray siblings =
                        obj.optJSONArray("siblings");
                    String ext = "safetensors".equals(formatWire)
                        ? ".safetensors" : ".gguf";
                    if (siblings != null) {
                        for (int i = 0; i < siblings.length(); i++) {
                            String name = siblings.getJSONObject(i)
                                .optString("rfilename", "");
                            if (name.toLowerCase(java.util.Locale.US)
                                    .endsWith(ext)) {
                                files.add(name);
                            }
                        }
                    }
                }
            } catch (Exception e) {
                failure = e.getMessage() == null
                    ? e.getClass().getSimpleName() : e.getMessage();
                diag("hub view files failed: " + e);
            }
            final String failText = failure;
            final java.util.List<String> found = files;
            runOnUiThread(() -> {
                listing.dismiss();
                if (!failText.isEmpty()) {
                    slotDialog("View files",
                        "Could not reach Hugging Face. " + failText);
                    return;
                }
                if (found.isEmpty()) {
                    slotDialog("View files",
                        "No matching files were listed for " + repo + ".");
                    return;
                }
                String[] names = found.toArray(new String[0]);
                new android.app.AlertDialog.Builder(this)
                    .setTitle(repo)
                    .setItems(names, (d, which) -> {
                        String file = names[which];
                        if (file.toLowerCase(java.util.Locale.US)
                                .endsWith(".safetensors")) {
                            slotDialog("View files",
                                "A single safetensors file cannot be "
                                    + "converted on its own: conversion "
                                    + "needs the model's whole folder "
                                    + "(config.json and tokenizer.json "
                                    + "beside the weights). Use Import "
                                    + "safetensors folder on the "
                                    + "Safetensors tab, or pick a GGUF "
                                    + "instead.");
                            return;
                        }
                        startLinkDownload(repoUrl + "/resolve/main/"
                            + file);
                    })
                    .setNegativeButton("Cancel", null)
                    .show();
            });
        }).start();
    }

    // ----- safetensors (Explore, pick-only, KG14) -----------

    /**
     * The Safetensors format tab: real on-device conversion.
     * The local engine loads GGUF, so a safetensors model is
     * converted to GGUF on this phone first, the same shape
     * as the original. The tab explains that, names the
     * architectures the converter takes, and offers the
     * folder import. Conversion itself lives in Rust
     * (pa-model-store); this shell copies the picked folder,
     * runs the conversion on a worker thread, and registers
     * the converted GGUF through UserModels.
     */
    private void buildSafetensorsTab(LinearLayout page) {
        boolean enabled = true;
        String architectures = "qwen2, qwen3, llama";
        try {
            org.json.JSONObject cfg =
                new org.json.JSONObject(Core.nativeSafetensorsConfigJson());
            enabled = cfg.optBoolean("enabled", true);
            org.json.JSONArray arch = cfg.optJSONArray("architectures");
            if (arch != null && arch.length() > 0) {
                StringBuilder sb = new StringBuilder();
                for (int i = 0; i < arch.length(); i++) {
                    if (i > 0) sb.append(", ");
                    sb.append(arch.optString(i));
                }
                architectures = sb.toString();
            }
        } catch (Exception e) {
            diag("safetensors tab: config read failed: " + e);
        }
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout.LayoutParams cardLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        cardLp.setMargins(0, UiTheme.dp(this, 12), 0, 0);
        card.setLayoutParams(cardLp);
        TextView head = UiTheme.text(this, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        head.setText("Safetensors");
        card.addView(head);
        TextView body = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        body.setText("Safetensors models are converted to GGUF on this "
            + "phone, then run by the same local engine as every other "
            + "model here. The converter takes dense " + architectures
            + " models with a BPE tokenizer and a chat template. "
            + "Anything else is refused in plain words, with the "
            + "preconverted GGUF as the way in.");
        body.setPadding(0, UiTheme.dp(this, 6), 0, 0);
        card.addView(body);
        TextView note = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        note.setText("Converted files stay in the F16 GGUF the "
            + "converter writes; this build does not shrink them to "
            + "Q4, so a converted model takes about twice the space "
            + "of its Q4 GGUF would.");
        note.setPadding(0, UiTheme.dp(this, 6), 0, 0);
        card.addView(note);
        page.addView(card);

        Button importFolder = UiTheme.secondaryButton(this,
            "Import safetensors folder");
        LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        btnLp.setMargins(0, UiTheme.dp(this, 12), 0, 0);
        importFolder.setLayoutParams(btnLp);
        importFolder.setEnabled(enabled);
        importFolder.setOnClickListener(v -> launchSafetensorsPicker());
        page.addView(importFolder);
        TextView hint = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        hint.setText("Pick the folder holding the model's "
            + ".safetensors files with config.json and "
            + "tokenizer.json beside them.");
        page.addView(hint);
        statusLine = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        statusLine.setPadding(0, UiTheme.dp(this, 10), 0, 0);
        page.addView(statusLine);
    }

    /** The system folder pick behind the safetensors import. */
    private void launchSafetensorsPicker() {
        Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
        try {
            startActivityForResult(pick, REQ_IMPORT_SAFETENSORS_TREE);
            diag("safetensors import: folder pick launched");
        } catch (Exception e) {
            diag("safetensors import: no folder picker available: " + e);
            slotDialog("Import safetensors folder",
                "This phone has no folder picker to offer, so a model "
                    + "folder cannot be picked here.");
        }
    }

    /**
     * Copy the picked folder's flat files into a staging
     * folder in the app folder, ask Rust for the conversion
     * plan, convert, and register the GGUF. Runs on a worker
     * thread; every failure cleans up and says why.
     */
    private void importSafetensorsTree(final Uri treeUri) {
        Toast.makeText(this, "Copying model folder...",
            Toast.LENGTH_SHORT).show();
        new Thread(() -> {
            String failure = null;
            String okName = null;
            File staging = new File(getFilesDir(),
                "safetensors-import-" + System.currentTimeMillis());
            try {
                if (!staging.mkdirs()) {
                    throw new Exception("the staging folder could not be made");
                }
                copyTreeFiles(treeUri, staging);
                String planJson = Core.nativeSafetensorsPlanJson(
                    staging.getAbsolutePath());
                org.json.JSONObject plan = new org.json.JSONObject(planJson);
                if (!plan.optBoolean("ok", false)) {
                    failure = plan.optString("error",
                        "the model folder was refused");
                } else {
                    long needed = plan.optLong("storageNeededBytes", 0);
                    long free = ModelCatalog.freeStorageBytes(this);
                    if (needed > 0 && free < needed) {
                        failure = "not enough free storage to convert "
                            + "this model: the conversion needs about "
                            + formatUsed(needed) + " and this phone has "
                            + formatUsed(free) + " free";
                    } else {
                        runOnUiThread(() -> Toast.makeText(this,
                            "Converting to GGUF. This can take a while...",
                            Toast.LENGTH_LONG).show());
                        String name = "safetensors-model.gguf";
                        while (new File(getFilesDir(), name).exists()) {
                            name = "imported-" + name;
                        }
                        File out = new File(getFilesDir(),
                            name + ".converting");
                        String resultJson = Core.nativeSafetensorsConvertJson(
                            staging.getAbsolutePath(),
                            out.getAbsolutePath());
                        org.json.JSONObject result =
                            new org.json.JSONObject(resultJson);
                        if (!result.optBoolean("ok", false)) {
                            out.delete();
                            failure = result.optString("error",
                                "the conversion failed");
                        } else if (!out.renameTo(new File(getFilesDir(), name))) {
                            out.delete();
                            failure = "the converted file could not be "
                                + "moved into place";
                        } else {
                            UserModels.register(this, name,
                                new File(getFilesDir(), name).length());
                            okName = name;
                        }
                    }
                }
            } catch (Exception e) {
                failure = "the import failed: " + e.getMessage();
            }
            deleteTree(staging);
            final String failText = failure;
            final String doneName = okName;
            runOnUiThread(() -> {
                if (failText != null) {
                    diag("safetensors import FAILED: " + failText);
                    slotDialog("Import safetensors folder",
                        "The model was not imported: " + failText + ".");
                    return;
                }
                diag("safetensors import done: " + doneName);
                models.clear();
                models.addAll(ModelCatalog.load(this));
                libraryModels.clear();
                libraryModels.addAll(ModelCatalog.loadLibrary(this));
                tab = TAB_MY_MODELS;
                refreshPickOnly();
                Toast.makeText(this, "Converted " + doneName
                    + ". It is under My models.", Toast.LENGTH_LONG).show();
            });
        }).start();
    }

    /**
     * Copy the flat files of a picked document tree into
     * `dest`, using the framework DocumentsContract queries.
     * Subfolders are skipped: the converter reads one flat
     * folder, as in the original's LocalModelDocuments.
     */
    private void copyTreeFiles(Uri treeUri, File dest) throws Exception {
        String treeId = android.provider.DocumentsContract
            .getTreeDocumentId(treeUri);
        Uri children = android.provider.DocumentsContract
            .buildChildDocumentsUriUsingTree(treeUri, treeId);
        String[] columns = {
            android.provider.DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            android.provider.DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            android.provider.DocumentsContract.Document.COLUMN_MIME_TYPE,
        };
        int copied = 0;
        try (Cursor c = getContentResolver().query(children, columns,
                null, null, null)) {
            if (c == null) throw new Exception("the folder could not be read");
            while (c.moveToNext()) {
                String docId = c.getString(0);
                String display = c.getString(1);
                String mime = c.getString(2);
                if (display == null || mime == null
                        || android.provider.DocumentsContract.Document
                            .MIME_TYPE_DIR.equals(mime)) {
                    continue;
                }
                String name = sanitizeFileName(display.trim());
                Uri doc = android.provider.DocumentsContract
                    .buildDocumentUriUsingTree(treeUri, docId);
                File target = new File(dest, name);
                try (InputStream in = getContentResolver()
                        .openInputStream(doc);
                     OutputStream out = new FileOutputStream(target)) {
                    if (in == null) {
                        throw new Exception("a file in the folder "
                            + "could not be opened: " + display);
                    }
                    byte[] buf = new byte[COPY_BUFFER_BYTES];
                    int n;
                    while ((n = in.read(buf)) >= 0) out.write(buf, 0, n);
                }
                copied++;
            }
        }
        diag("safetensors import: copied " + copied + " files");
        if (copied == 0) {
            throw new Exception("no files were found in the picked folder");
        }
    }

    private void deleteTree(File f) {
        if (f == null || !f.exists()) return;
        File[] kids = f.listFiles();
        if (kids != null) for (File k : kids) deleteTree(k);
        f.delete();
    }

    private void buildPerformanceTab(LinearLayout page) {
        ModelEntry current = ModelCatalog.currentEntry(this, libraryModels);
        String currentName = current == null ? null : TierCard.modelName(current);
        boolean anyDownloaded =
            ModelCatalog.downloadedCount(this, libraryModels) > 0;
        perfTab = new PerfTab(this, page, currentName, anyDownloaded);
        perfTab.start();
    }

    private View slotCard(String title, String body) {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(this, 12), 0, 0);
        card.setLayoutParams(lp);
        TextView head = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        head.setText(title);
        card.addView(head);
        TextView text = UiTheme.text(this, UiTheme.TEXT_NOTE, UiTheme.COLOR_MUTED, false);
        text.setText(body);
        text.setPadding(0, UiTheme.dp(this, 6), 0, 0);
        card.addView(text);
        return card;
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        if (perfTab != null) {
            perfTab.stop();
            perfTab = null;
        }
        poller.removeCallbacksAndMessages(null);
    }
}
