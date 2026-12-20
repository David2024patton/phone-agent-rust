package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Two flows in one activity.
 *
 * First run (no pick_only extra) is a four step flow in the
 * reference shape: a welcome step, the model pick, the privacy
 * step, and a closing summary that names what is actually ready.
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
 * Surfaces we do not ship yet (Performance content, Safetensors,
 * Hugging Face browse, From link) are labeled slots, never fake
 * catalogs.
 *
 * Downloads run through DownloadService with the same intent
 * extras MainActivity uses; this activity only polls the service's
 * static state to paint the percent on the card.
 */
public class OnboardingActivity extends Activity {
    public static final String EXTRA_PICK_ONLY = "pick_only";

    // First-run steps, in order. The count is the real step count.
    private static final int STEP_WELCOME = 0;
    private static final int STEP_MODEL = 1;
    private static final int STEP_PRIVACY = 2;
    private static final int STEP_DONE = 3;
    private static final int STEP_COUNT = 4;

    // Pick-only tabs and Explore sub-tabs.
    private static final int TAB_MY_MODELS = 0;
    private static final int TAB_EXPLORE = 1;
    private static final int TAB_PERFORMANCE = 2;
    private static final int FORMAT_GGUF = 0;
    private static final int FORMAT_SAFETENSORS = 1;

    private static final int REQ_NOTIFICATIONS = 41;
    private static final int CHECK_CIRCLE_DP = 64;
    private static final int CHECK_GLYPH_DP = 32;
    private static final int ROW_CIRCLE_DP = 40;
    private static final int BANNER_TILE_DP = 56;

    private boolean pickOnly = false;
    private int step = STEP_WELCOME;
    private int tab = TAB_MY_MODELS;
    private int formatTab = FORMAT_GGUF;
    private final List<ModelEntry> models = new ArrayList<>();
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
    private boolean sawDownloading = false;
    private boolean advanced = false;
    private boolean notifAsked = false;
    private boolean notifGranted = false;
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

        dots = new StepDots(this, STEP_COUNT);
        root.addView(dots.view(), new LinearLayout.LayoutParams(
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
        View spacer = new View(this);
        bottomBar.addView(spacer, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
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
        if (requestCode != REQ_NOTIFICATIONS) return;
        notifGranted = grantResults.length > 0
            && grantResults[0] == PackageManager.PERMISSION_GRANTED;
        diag("onboarding: notifications " + (notifGranted ? "granted" : "not granted"));
    }

    // ----- first run steps ----------------------------------------

    private void showWelcome() {
        step = STEP_WELCOME;
        dots.setStep(STEP_WELCOME);
        dots.view().setVisibility(View.GONE);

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

        TextView head = headline("Welcome to AlphaAide");
        head.setGravity(Gravity.CENTER);
        page.addView(head);

        TextView body = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_MUTED, false);
        body.setText("Your on-device assistant, right on your phone. "
            + "Your chats and the model itself stay here. Let's get you set up.");
        body.setGravity(Gravity.CENTER);
        page.addView(body);

        // One primary choice card that enters setup. There is no
        // restore card: AlphaAide has no backup or restore feature,
        // and a card that opens nothing would be a fake door.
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
        cardBody.setText("Set up a brand new AlphaAide on this phone.");
        col.addView(cardBody);
        cardRow.addView(col);
        cardRow.addView(UiTheme.iconView(this, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        card.addView(cardRow);
        card.setOnClickListener(v -> showModelStep());
        page.addView(card);

        setPage(page);
        setBottomBar("Get started", v -> showModelStep(), false, null);
    }

    private void showModelStep() {
        step = STEP_MODEL;
        dots.view().setVisibility(View.VISIBLE);
        dots.setStep(STEP_MODEL);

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
            v -> showPrivacyStep(), true, v -> showWelcome());
    }

    private void showPrivacyStep() {
        step = STEP_PRIVACY;
        dots.view().setVisibility(View.VISIBLE);
        dots.setStep(STEP_PRIVACY);

        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.addView(headline("Data Handling & Privacy"));

        TextView intro = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_MUTED, false);
        intro.setText("With AlphaAide, your chats and the model itself stay on this phone.");
        page.addView(intro);

        page.addView(PrivacyRow.row(this, R.drawable.ic_privacy_chats,
            "Chats stay on this phone",
            "Your conversations live on this device. They are never uploaded, "
                + "and nothing you say to the model leaves the phone."));
        page.addView(PrivacyRow.row(this, R.drawable.ic_privacy_device,
            "The model runs on this phone",
            "The AI brain runs right here, on your hardware. It works with "
                + "no connection at all."));
        page.addView(PrivacyRow.row(this, R.drawable.ic_privacy_pulse,
            "Diagnostics are your call",
            "The app can send small diagnostic pulses to our own server: event "
                + "names and step notes only, never your chat words. Turn them "
                + "off any time with the Auto pulse switch in the menu."));

        setPage(page);
        setBottomBar("Continue", v -> showSummaryStep(), true, v -> showModelStep());
    }

    private void showSummaryStep() {
        step = STEP_DONE;
        dots.view().setVisibility(View.VISIBLE);
        dots.setStep(STEP_DONE);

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
        if (notifGranted) {
            rows.addView(doneRow(true, "Notifications on",
                "AlphaAide can tell you when a download or a long run finishes."));
        } else {
            rows.addView(doneRow(false, "Notifications off",
                "You can turn them on later in the system settings for this app."));
        }
        page.addView(rows);

        setPage(page);
        setBottomBar("Start chatting", v -> finish(), true, v -> showPrivacyStep());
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

    @Override
    public void onBackPressed() {
        if (!pickOnly) {
            if (step == STEP_MODEL) { showWelcome(); return; }
            if (step == STEP_PRIVACY) { showModelStep(); return; }
            if (step == STEP_DONE) { showPrivacyStep(); return; }
        }
        super.onBackPressed();
    }

    // ----- tier cards and downloads (both flows) ------------------

    private final TierCard.ActionListener cardActions = new TierCard.ActionListener() {
        @Override public void onDownload(ModelEntry e) { onCardDownload(e); }
        @Override public void onUseCurrent(ModelEntry e) { onUseCurrent(e); }
        @Override public void onDelete(ModelEntry e) { onDeleteModel(e); }
    };

    private void buildTierCards(LinearLayout page) {
        cards.clear();
        ModelEntry current = ModelCatalog.currentEntry(this, models);
        for (ModelEntry e : models) {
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
                + TierCard.sizeLine(e) + " in size.")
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
        diag("chooser: deleted model " + e.id + " removed=" + removed);
        refreshOwnedStates();
        if (pickOnly) refreshPickOnly();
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
                        showPrivacyStep();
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
        buildBanner();
        buildTabs();
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        if (tab == TAB_MY_MODELS) buildMyModelsTab(page);
        else if (tab == TAB_EXPLORE) buildExploreTab(page);
        else buildPerformanceTab(page);
        pageHost.removeAllViews();
        pageHost.addView(page);
        if (tab == TAB_EXPLORE) attachRunningDownload();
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
        int downloaded = ModelCatalog.downloadedCount(this, models);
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
            ModelEntry current = ModelCatalog.currentEntry(this, models);
            for (ModelEntry e : models) {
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
        long used = ModelCatalog.usedByModelsBytes(this, models);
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

        if (formatTab == FORMAT_SAFETENSORS) {
            page.addView(slotCard("Safetensors",
                "This tab is a labeled slot. AlphaAide loads GGUF models "
                    + "today; there is no Safetensors catalog or loader in "
                    + "this build."));
            return;
        }

        // Import row: both are labeled slots in this build. A copied
        // or linked file that the catalog and the chat picker cannot
        // see would be a fake door, so neither pretends to work.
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
        fromLink.setOnClickListener(v -> slotDialog("From link",
            "Downloading a model from a pasted link is a labeled slot in "
                + "this build. The three curated models below are the "
                + "downloads that really work today."));
        importRow.addView(fromLink);
        Button importFile = UiTheme.secondaryButton(this, "Import file");
        LinearLayout.LayoutParams fileLp = new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        fileLp.setMargins(UiTheme.dp(this, 8), 0, 0, 0);
        importFile.setLayoutParams(fileLp);
        importFile.setOnClickListener(v -> slotDialog("Import file",
            "Importing your own model file is a labeled slot in this "
                + "build. An imported file would not appear in the "
                + "catalog or the chat model picker yet, so this does "
                + "not pretend to import one."));
        importRow.addView(importFile);
        page.addView(importRow);

        // Source chips: our list is curated by construction, and the
        // Hugging Face browse chip is a labeled slot.
        LinearLayout chips = new LinearLayout(this);
        chips.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams chipsLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        chipsLp.setMargins(0, UiTheme.dp(this, 12), 0, 0);
        chips.setLayoutParams(chipsLp);
        TextView curated = UiTheme.text(this, UiTheme.TEXT_CHIP, UiTheme.COLOR_ON_ACCENT, true);
        curated.setText("Curated");
        curated.setBackground(UiTheme.pill(this, UiTheme.COLOR_ACCENT));
        int ch = UiTheme.dp(this, 14);
        int cv = UiTheme.dp(this, 8);
        curated.setPadding(ch, cv, ch, cv);
        chips.addView(curated);
        TextView hf = UiTheme.text(this, UiTheme.TEXT_CHIP, UiTheme.COLOR_MUTED, false);
        hf.setText("Hugging Face");
        hf.setBackground(UiTheme.roundedEdge(this, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, 999, false));
        hf.setPadding(ch, cv, ch, cv);
        LinearLayout.LayoutParams hfLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        hfLp.setMargins(UiTheme.dp(this, 8), 0, 0, 0);
        hf.setLayoutParams(hfLp);
        hf.setOnClickListener(v -> slotDialog("Hugging Face",
            "Browsing Hugging Face for models is a labeled slot in this "
                + "build. The curated list below is what really "
                + "downloads today."));
        chips.addView(hf);
        page.addView(chips);

        // Suggested section: heading plus the device subtitle built
        // from real facts (build device name, total memory at one
        // decimal). No chip class: no real source for one exists,
        // so it is omitted rather than guessed.
        TextView heading = UiTheme.text(this, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        heading.setText("Suggested for your phone");
        heading.setPadding(0, UiTheme.dp(this, 16), 0, 0);
        page.addView(heading);
        double totalGb = ModelCatalog.totalRamBytes(this) / 1_000_000_000.0;
        TextView deviceLine = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        deviceLine.setText(ModelCatalog.deviceBuildName() + " \u00B7 "
            + String.format(Locale.US, "%.1f", totalGb) + " GB memory");
        page.addView(deviceLine);
        diag("local models suggested: device " + ModelCatalog.deviceBuildName()
            + ", total ram gb=" + totalGb);

        buildTierCards(page);

        statusLine = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        statusLine.setPadding(0, UiTheme.dp(this, 10), 0, 0);
        page.addView(statusLine);
    }

    private void buildPerformanceTab(LinearLayout page) {
        page.addView(slotCard("Performance",
            "This tab is a labeled slot. Typing speed and download "
                + "measurements for your models will live here once "
                + "the measuring exists; nothing is invented for it "
                + "today."));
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
        poller.removeCallbacksAndMessages(null);
    }
}
