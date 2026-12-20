package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * The first-run flow, separate from the chat home. Step 1 is the
 * model pick: three tier cards with drawn icons, the size and the
 * device fit verdict on each card, a confirm dialog before any
 * download, and the progress percent on the card itself while the
 * download runs. Step 2 is the privacy page, and every line on it
 * is true of this app (checked against the telemetry payload code:
 * pulses carry event names and diagnostic step notes, never chat
 * content). Finishing lands back in MainActivity, which re-resolves
 * the model state and loads whatever was downloaded.
 *
 * Triggered by MainActivity only when no model is chosen and none
 * is downloaded yet. With the "pick_only" extra set (the chat
 * home's Choose a model button), the flow ends right after the
 * pick instead of walking through the privacy step again.
 *
 * Downloads run through DownloadService with the same intent
 * extras MainActivity uses; this activity only polls the service's
 * static state to paint the percent on the card.
 */
public class OnboardingActivity extends Activity {
    public static final String EXTRA_PICK_ONLY = "pick_only";

    // Tier icons in catalog order (lightest to heaviest).
    private static final int[] TIER_ICONS = {
        R.drawable.ic_tier_lightweight,
        R.drawable.ic_tier_balanced,
        R.drawable.ic_tier_powerful,
    };

    private boolean pickOnly = false;
    private final List<ModelEntry> models = new ArrayList<>();
    private final List<TierCard> cards = new ArrayList<>();
    private StepDots dots;
    private FrameLayout pageHost;
    private LinearLayout bottomBar;
    private TextView statusLine;
    private TextView skipLink;
    private ModelEntry downloadingEntry;
    private ModelEntry failedEntry;
    private boolean downloading = false;
    private boolean sawDownloading = false;
    private boolean advanced = false;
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

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackground(UiTheme.gradientBg());
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        dots = new StepDots(this, 2);
        root.addView(dots.view());

        pageHost = new FrameLayout(this);
        root.addView(pageHost, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        bottomBar = new LinearLayout(this);
        bottomBar.setOrientation(LinearLayout.VERTICAL);
        root.addView(bottomBar);

        setContentView(root);
        showStep1();
    }

    private TextView headline(String text) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_HEADLINE, UiTheme.COLOR_TEXT, true);
        t.setText(text);
        t.setPadding(0, UiTheme.dp(this, 20), 0, UiTheme.dp(this, 10));
        return t;
    }

    private void showStep1() {
        dots.setStep(0);
        cards.clear();

        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.addView(headline("What model would you like to use?"));

        TextView sub = UiTheme.text(this, UiTheme.TEXT_BODY, UiTheme.COLOR_MUTED, false);
        sub.setText("You can change this later, but pick the one that best suits your needs.");
        page.addView(sub);

        long ram = ModelCatalog.totalRamBytes(this);
        double ramGb = ram / 1_000_000_000.0;
        TextView device = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        device.setText("This phone: " + Build.MODEL + ", "
            + String.format(Locale.US, "%.0f", ramGb) + " GB memory."
            + " The picks below are sized for it.");
        device.setPadding(0, UiTheme.dp(this, 8), 0, UiTheme.dp(this, 10));
        page.addView(device);
        diag("onboarding chooser: device " + Build.MODEL + ", ram bytes=" + ram);

        for (int i = 0; i < models.size(); i++) {
            ModelEntry e = models.get(i);
            int icon = TIER_ICONS[Math.min(i, TIER_ICONS.length - 1)];
            TierCard card = new TierCard(this, e, icon);
            if (TierCard.fits(e)) {
                card.view().setOnClickListener(v -> onCardTap(e));
            }
            cards.add(card);
            page.addView(card.view());
        }

        statusLine = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        statusLine.setPadding(0, UiTheme.dp(this, 10), 0, 0);
        page.addView(statusLine);

        ScrollView scroll = new ScrollView(this);
        scroll.addView(page);
        pageHost.removeAllViews();
        pageHost.addView(scroll);

        bottomBar.removeAllViews();
        skipLink = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_ACCENT, false);
        skipLink.setText("Don't want to download a model? Use the app without one for now.");
        skipLink.setPaintFlags(skipLink.getPaintFlags() | android.graphics.Paint.UNDERLINE_TEXT_FLAG);
        skipLink.setGravity(Gravity.CENTER);
        skipLink.setPadding(0, UiTheme.dp(this, 16), 0, UiTheme.dp(this, 8));
        skipLink.setOnClickListener(v -> onSkip());
        bottomBar.addView(skipLink);

        attachRunningDownload();
    }

    private void showStep2() {
        dots.setStep(1);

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

        ScrollView scroll = new ScrollView(this);
        scroll.addView(page);
        pageHost.removeAllViews();
        pageHost.addView(scroll);

        bottomBar.removeAllViews();
        android.widget.Button start = UiTheme.primaryButton(this, "Start chatting");
        start.setOnClickListener(v -> finish());
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(this, 12), 0, UiTheme.dp(this, 4));
        start.setLayoutParams(lp);
        bottomBar.addView(start);
    }

    private void onSkip() {
        if (downloading || pickOnly) {
            // Leaving mid-download is fine: the service keeps going
            // in the background and MainActivity picks the state up.
            diag("onboarding: left during download or pick-only skip");
            finish();
            return;
        }
        diag("first run: skipped model download");
        showStep2();
    }

    private void onCardTap(ModelEntry e) {
        if (downloading) return;
        if (e == failedEntry) {
            startDownloadFor(e);
            return;
        }
        new AlertDialog.Builder(this)
            .setTitle("Download model?")
            .setMessage("This will download the model to your device. It is " + e.sizeText + " in size.")
            .setPositiveButton("Continue with download", (d, w) -> {
                // Same preference file and key MainActivity reads.
                SharedPreferences prefs =
                    getSharedPreferences(MainActivity.class.getSimpleName(), MODE_PRIVATE);
                prefs.edit().putString("model_file", e.fileName).apply();
                diag("first run: picked " + e.id);
                startDownloadFor(e);
            })
            .setNegativeButton("Cancel", null)
            .show();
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
        statusLine.setText("Downloading: 0 of " + (e.bytes / 1_000_000)
            + " MB. You can turn the screen off, it keeps going.");
        diag("onboarding download requested, model=" + e.fileName);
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
                    statusLine.setText("Downloading: " + (done / 1_000_000) + " of "
                        + (total / 1_000_000) + " MB"
                        + (DownloadService.detail.isEmpty() ? "" : " (" + DownloadService.detail + ")")
                        + ". You can turn the screen off, it keeps going.");
                    pollDownload();
                    break;
                case "done":
                    if (!sawDownloading) { pollDownload(); return; }
                    advanced = true;
                    downloading = false;
                    diag("onboarding: download done " + downloadingEntry.id);
                    if (pickOnly) finish();
                    else showStep2();
                    break;
                case "failed":
                    if (!sawDownloading) { pollDownload(); return; }
                    advanced = true;
                    downloading = false;
                    failedEntry = downloadingEntry;
                    diag("onboarding: download FAILED: " + DownloadService.detail);
                    if (card != null) card.setStopped();
                    for (TierCard c : cards) c.view().setEnabled(true);
                    statusLine.setText("Download stopped: " + DownloadService.detail
                        + " Tap the model again to resume.");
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

    @Override
    protected void onDestroy() {
        super.onDestroy();
        poller.removeCallbacksAndMessages(null);
    }
}
