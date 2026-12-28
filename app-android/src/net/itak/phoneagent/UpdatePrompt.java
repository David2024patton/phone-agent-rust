package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.content.Intent;
import android.graphics.Paint;
import android.graphics.drawable.ClipDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.LayerDrawable;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.text.method.LinkMovementMethod;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.Locale;

/**
 * The update pop-up, now a state surface, not a one shot
 * question. When the start-of-app check finds a newer version
 * on the feed, this pop-up announces it on its own: nobody
 * should have to go hunting in a menu for an update (David's
 * order, 2026-12-20). It is built on the SheetUi sheet family,
 * the dark floating card the rest of the app uses, not a stock
 * platform dialog.
 *
 * The card renders the updater's real state, read from the
 * persisted record (UpdateState) plus Updater's live fields,
 * polled at the MainActivity precedent's 600 ms cadence while
 * the card is open: offering (the original shape), downloading
 * (a real progress bar with percent and MB of total),
 * verifying, ready to install, refused, and failed. Tapping
 * Update now swaps the same card to the downloading shape
 * instead of dismissing into nothing, and a recreation reads
 * the record and renders the current shape, never a second
 * fresh offer for a version already in flight. Dismissing the
 * card never cancels a download; the download keeps its own
 * thread and the record keeps the state. All copy lives here
 * as named constants.
 *
 * While a download or its verify is in flight the surface is
 * the centered card instead (SheetUi.centerCard, David's
 * order, 2026-12-24): middle of the screen, framed in the logo
 * gradient so it stands clear of the page, and locked, no
 * outside tap and no back press dismisses it, because a
 * download that slipped to the background invisibly is how
 * this surface lost his trust. The one deliberate exit on the
 * locked card is its Cancel button, which closes the card
 * only: the native download has no cancel hook, so the
 * download itself keeps running and the card reattaches from
 * the Settings Updates row or the next launch, the same
 * reattach the record already backs. When the download
 * finishes, the locked card gives way to the ordinary sheet
 * surface for the ready and failed shapes, and a refusal hands
 * over to the refusal pop-up as before.
 */
public final class UpdatePrompt {
    private UpdatePrompt() {}

    public static final String TITLE = "Update available";
    public static final String BODY_READY = "Version %s is ready.";
    public static final String BTN_UPDATE_NOW = "Update now";
    public static final String BTN_LATER = "Later";

    public static final String TITLE_REFUSED = "Update refused";
    public static final String BTN_OK = "OK";

    public static final String TITLE_DOWNLOADING = "Downloading update";
    public static final String TITLE_VERIFYING = "Checking update";
    public static final String TITLE_READY = "Update ready";
    public static final String TITLE_FAILED = "Update failed";
    public static final String BTN_INSTALL = "Install";
    public static final String BTN_RESUME = "Resume download";
    public static final String BTN_PAUSE = "Pause";
    public static final String BTN_CONTINUE = "Continue download";
    public static final String BTN_CANCEL = "Cancel";
    public static final String TITLE_PAUSED = "Update paused";
    public static final String BODY_DOWNLOADING =
        "Version %s\n%d%% downloaded: %.1f / %.1f MB.";
    public static final String BODY_PAUSED =
        "Version %s\nDownload paused at %.1f of %.1f MB. "
            + "Tap Resume download to continue from there.";
    // The stopped shape: a downloading record with nothing
    // running and no user pause on record (the process died
    // mid download, or a surface opened in the claim window
    // of a download that never landed). It is not a pause,
    // so it never carries the paused wording or Resume.
    public static final String BODY_STOPPED =
        "Version %s\nDownload stopped at %.1f of %.1f MB. "
            + "Tap Continue download to continue from there.";
    // The Available shape's changelog furniture (NG36, the
    // original's UpdateDialog): the size beside the version,
    // one decimal of mebibytes; the heading over the notes;
    // the blank notes wording; and the release page links.
    public static final String SIZE_FORMAT = "%.1f MB";
    public static final String HEADING_WHATS_NEW = "What's new";
    public static final String NO_NOTES = "No release notes provided.";
    public static final String LINK_RELEASE_PAGE = "Release page";
    public static final String LINK_OPEN_RELEASE = "Open release page";
    static final double BYTES_PER_MB = 1_048_576.0;
    public static final String BODY_VERIFYING =
        "The downloaded file is being checked before it can be installed.";
    public static final String BODY_READY_INSTALL =
        "Version %s is downloaded and checked. Tap Install to hand it "
            + "to the installer; Android will ask you to confirm.";
    public static final String BODY_FAILED = "The update did not finish.";

    // The privileged install shapes (NG35), wording from the
    // original: the installing body and hint, and the done
    // title and via line the dialog shows after a silent
    // install confirms.
    public static final String TITLE_INSTALLING = "Installing update";
    public static final String BODY_INSTALLING =
        "Installing the verified APK. The app may close when "
            + "Android replaces it.";
    public static final String TITLE_INSTALLED =
        "Installation complete!";
    public static final String BODY_INSTALLED_VIA =
        "Update installed via %1$s.";

    // The poll cadence for a live surface, the same 600 ms the
    // MainActivity model download poll uses.
    static final int POLL_MS = 600;

    /** True while a surface that is already polling must
     *  schedule its next poll after rendering this phase.
     *  Mirrors UpdatePhase.surface_poll_continues in the
     *  Rust state machine (core/03-downloader update_state),
     *  the seam of record for this rule. Paused is the
     *  load-bearing case (the 0.36.111 proof findings): a
     *  poll started by a Resume tap can land while the
     *  record still says paused, before the resume worker
     *  claims the download and rewrites the record; if that
     *  poll were the last one, the open card froze in the
     *  paused shape for the whole resumed download, and a
     *  poll landing in the same claim window on a fresh
     *  start froze the downloading shape's progress text at
     *  its first frame. A surface that opens in the paused
     *  shape never starts a poll (begin polls only for
     *  downloading and verifying), so a standing pause is
     *  not polled forever; only a poll already running
     *  continues through paused until the record moves. */
    static boolean pollContinues(String phase) {
        return phase.equals(UpdateState.PHASE_DOWNLOADING)
            || phase.equals(UpdateState.PHASE_VERIFYING)
            || phase.equals(UpdateState.PHASE_PAUSED);
    }

    // The body scroll area never grows past this height, however
    // long the release notes run; shorter notes take only the
    // height they need.
    private static final int BODY_MAX_H = 320;
    private static final int BTN_PAD_H = 20;
    private static final int BTN_PAD_V = 12;
    // The progress bar's corner radius: the fill is the logo
    // gradient drawn as the bar's progress drawable, and the
    // track and fill share this rounding.
    private static final int PROGRESS_RADIUS_DP = 4;

    // True while a state surface card is open. Callers whose
    // onUpdateReady used to install straight away check this:
    // when the surface is open it owns the ready shape and its
    // Install button, so nobody installs twice.
    private static volatile boolean stateSurfaceOpen = false;

    public static boolean isStateSurfaceOpen() { return stateSurfaceOpen; }

    /**
     * Show the offer pop-up. Exactly one of the runnables runs
     * for the offer itself: onUpdateNow for Update now (the card
     * then swaps to the downloading shape and stays open),
     * onLater for Later, a back press, or a tap outside before
     * Update now was tapped.
     */
    public static void show(Activity activity, String versionName, String notes,
                            Runnable onUpdateNow, Runnable onLater) {
        show(activity, versionName, notes, 0, "", onUpdateNow, null, onLater);
    }

    /** The offer pop-up with an install action for the ready
     *  shape the card reaches after the download verifies. */
    public static void show(Activity activity, String versionName, String notes,
                            Runnable onUpdateNow, Runnable onInstall,
                            Runnable onLater) {
        show(activity, versionName, notes, 0, "", onUpdateNow, onInstall,
            onLater);
    }

    /** The offer pop-up with the feed's byte count and
     *  release page URL (NG36): the Available shape renders
     *  the size and the release link, and the notes render
     *  with tappable links. */
    public static void show(Activity activity, String versionName, String notes,
                            long bytes, String releaseUrl,
                            Runnable onUpdateNow, Runnable onInstall,
                            Runnable onLater) {
        Surface s = new Surface(activity, versionName, notes, bytes,
            releaseUrl, onUpdateNow, onInstall, onLater);
        s.begin(UpdateState.PHASE_OFFERING);
    }

    /**
     * Show the card in the shape a persisted record describes:
     * downloading, verifying, ready, refused, or failed. Entry
     * points call this instead of show() when the record holds
     * an active state for the version the feed offers, so a
     * recreation reattaches to the real state. onResume runs
     * the caller's check(), which dedupes or resumes; onInstall
     * runs the caller's install of the finished file.
     */
    public static void showState(Activity activity, UpdateState.Snapshot snap,
                                 Runnable onResume, Runnable onInstall,
                                 Runnable onLater) {
        if (snap.is(UpdateState.PHASE_REFUSED)) {
            showRefused(activity, snap.reason);
            return;
        }
        Surface s = new Surface(activity, snap.versionName, "",
            snap.totalBytes, "", onResume, onInstall, onLater);
        s.begin(snap.phase);
    }

    /**
     * Show the locked centered card for a download the caller
     * has just started (the offer's Update now path): the
     * record may not say downloading yet at this instant, so
     * the surface begins in the downloading shape on the
     * caller's word and the poll picks the record up as it
     * lands. onResume is the caller's check(), which dedupes
     * against the in-flight download.
     */
    public static void showDownloading(Activity activity,
                                       String versionName,
                                       Runnable onResume,
                                       Runnable onInstall,
                                       Runnable onLater) {
        Surface s = new Surface(activity, versionName, "", 0, "",
            onResume, onInstall, onLater);
        s.begin(UpdateState.PHASE_DOWNLOADING);
    }

    /** One reading of the effective state a surface renders:
     *  live fields win while a download runs in this process;
     *  otherwise the persisted record, whose done bytes come
     *  from the part file on disk. */
    static final class Eff {
        String phase = UpdateState.PHASE_IDLE;
        String name = "";
        long done = 0;
        long total = 0;
        String reason = "";
        boolean running = false;

        int percent() {
            if (total <= 0) return 0;
            long p = done * 100 / total;
            if (p < 0) return 0;
            if (p > 100) return 100;
            return (int) p;
        }
    }

    static Eff effective(Activity activity, String wantName) {
        UpdateState.Snapshot rec = UpdateState.read(activity);
        Eff e = new Eff();
        boolean liveMatch = Updater.liveVersionCode != 0
            && rec.versionCode == Updater.liveVersionCode;
        boolean liveActive = liveMatch
            && (Updater.livePhase.equals(UpdateState.PHASE_DOWNLOADING)
                || Updater.livePhase.equals(UpdateState.PHASE_PAUSED)
                || Updater.livePhase.equals(UpdateState.PHASE_VERIFYING)
                || Updater.livePhase.equals(UpdateState.PHASE_INSTALLING)
                || Updater.livePhase.equals(UpdateState.PHASE_READY)
                || Updater.livePhase.equals(UpdateState.PHASE_FAILED)
                || Updater.livePhase.equals(UpdateState.PHASE_REFUSED));
        if (liveActive) {
            e.phase = Updater.livePhase;
            e.name = Updater.liveVersionName;
            e.done = Updater.liveDoneBytes;
            e.total = Updater.liveTotalBytes;
            e.reason = rec.reason;
            e.running = Updater.downloadRunning;
            return e;
        }
        e.phase = rec.phase;
        e.name = rec.versionName;
        e.done = rec.doneBytes;
        e.total = rec.totalBytes;
        e.reason = rec.reason;
        e.running = false;
        return e;
    }

    /** The card itself: one set of views, re-rendered in place
     *  as the phase changes, polled while a download or a
     *  verify is in flight. */
    private static final class Surface {
        private final Activity activity;
        private final String versionName;
        private final String notes;
        private final long bytes;
        private final String releaseUrl;
        private final Runnable onAction;
        private final Runnable onInstall;
        private final Runnable onLater;
        private final Handler poller =
            new Handler(Looper.getMainLooper());
        private final Dialog[] box = {null};
        private final boolean[] answered = {false};
        private boolean dismissed = false;
        private String shapeKey = "";
        // True while this surface is the locked centered card
        // (a download or verify in flight). A surface's mode
        // never changes in place: crossing between the sheet
        // and the centered card dismisses this surface and
        // opens a fresh one in the other mode through
        // showState, the reattach path the record backs.
        private boolean modal = false;

        private TextView title;
        private TextView body;
        private TextView linkLine;
        private ProgressBar bar;
        private LinearLayout actions;

        Surface(Activity activity, String versionName, String notes,
                long bytes, String releaseUrl,
                Runnable onAction, Runnable onInstall, Runnable onLater) {
            this.activity = activity;
            this.versionName = versionName == null ? "" : versionName;
            this.notes = notes == null ? "" : notes;
            this.bytes = bytes;
            this.releaseUrl = releaseUrl == null ? "" : releaseUrl;
            this.onAction = onAction;
            this.onInstall = onInstall;
            this.onLater = onLater;
        }

        void begin(String phase) {
            modal = phase.equals(UpdateState.PHASE_DOWNLOADING)
                || phase.equals(UpdateState.PHASE_VERIFYING);
            build();
            stateSurfaceOpen = true;
            render(effectiveNow(phase));
            if (phase.equals(UpdateState.PHASE_DOWNLOADING)
                    || phase.equals(UpdateState.PHASE_VERIFYING)) {
                poll();
            }
        }

        private Eff effectiveNow(String fallbackPhase) {
            Eff e = effective(activity, versionName);
            if (e.phase.equals(UpdateState.PHASE_IDLE)
                    || e.phase.equals(UpdateState.PHASE_OFFERING)) {
                // Nothing live or recorded yet (the moment right
                // after Update now is tapped, before check()
                // writes its record): render the caller's phase.
                // A downloading fallback is a download the caller
                // just started, so it renders as running from
                // this first frame: before 0.36.111 this branch
                // left running false and the first frame showed
                // the paused shape and a Resume button for a
                // download nobody had paused.
                e.phase = fallbackPhase;
                if (fallbackPhase.equals(UpdateState.PHASE_DOWNLOADING)) {
                    e.running = true;
                }
                e.name = versionName;
                UpdateState.Snapshot rec = UpdateState.read(activity);
                if (rec.totalBytes > 0) e.total = rec.totalBytes;
                if (rec.doneBytes > 0) e.done = rec.doneBytes;
            }
            return e;
        }

        private void build() {
            LinearLayout content = new LinearLayout(activity);
            content.setOrientation(LinearLayout.VERTICAL);
            int pad = UiTheme.dp(activity, UiTheme.PAD_CARD);
            content.setPadding(pad, pad, pad, pad);

            title = UiTheme.text(activity, UiTheme.TEXT_TITLE,
                UiTheme.COLOR_TEXT, true);
            content.addView(title);

            body = UiTheme.text(activity, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_TEXT, false);
            // Changelog links inside the notes are tappable
            // (NG36): the movement method is what delivers
            // the taps to the link spans ChangelogLinks lays.
            body.setMovementMethod(LinkMovementMethod.getInstance());
            final ScrollView scroll = new ScrollView(activity);
            scroll.addView(body);
            LinearLayout.LayoutParams scrollLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            scrollLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
            scroll.setLayoutParams(scrollLp);
            content.addView(scroll);
            final int bodyMax = UiTheme.dp(activity, BODY_MAX_H);
            scroll.post(() -> {
                if (body.getHeight() > bodyMax
                        && scroll.getLayoutParams().height != bodyMax) {
                    LinearLayout.LayoutParams lp =
                        (LinearLayout.LayoutParams) scroll.getLayoutParams();
                    lp.height = bodyMax;
                    scroll.setLayoutParams(lp);
                }
            });

            linkLine = UiTheme.text(activity, UiTheme.TEXT_BODY,
                UiTheme.COLOR_ACCENT, false);
            linkLine.setPaintFlags(linkLine.getPaintFlags()
                | Paint.UNDERLINE_TEXT_FLAG);
            linkLine.setVisibility(View.GONE);
            LinearLayout.LayoutParams linkLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            linkLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
            linkLine.setLayoutParams(linkLp);
            linkLine.setOnClickListener(v -> openReleasePage());
            content.addView(linkLine);

            bar = new ProgressBar(activity, null,
                android.R.attr.progressBarStyleHorizontal);
            bar.setMax(1000);
            bar.setProgressDrawable(logoProgressDrawable());
            LinearLayout.LayoutParams barLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            barLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
            bar.setLayoutParams(barLp);
            bar.setVisibility(View.GONE);
            content.addView(bar);

            actions = new LinearLayout(activity);
            actions.setOrientation(LinearLayout.HORIZONTAL);
            actions.setGravity(Gravity.CENTER_VERTICAL);
            LinearLayout.LayoutParams actionsLp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            actionsLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
            actions.setLayoutParams(actionsLp);
            content.addView(actions);

            if (modal) {
                box[0] = SheetUi.centerCard(activity, content);
                // Locked: no outside tap and no back press
                // dismisses the card while a download or its
                // verify is in flight. The Cancel button in
                // the actions row is the one deliberate exit.
                box[0].setCancelable(false);
                box[0].setCanceledOnTouchOutside(false);
            } else {
                box[0] = SheetUi.cardSheet(activity, content);
            }
            box[0].setOnCancelListener(d -> laterOnce());
            box[0].setOnDismissListener(d -> {
                dismissed = true;
                stateSurfaceOpen = false;
                poller.removeCallbacksAndMessages(null);
            });
        }

        /** The progress bar's drawable: a plain track with the
         *  fill running the logo gradient, green on the left to
         *  blue on the right, clipped to the bar's progress. */
        private Drawable logoProgressDrawable() {
            GradientDrawable fill = new GradientDrawable(
                GradientDrawable.Orientation.LEFT_RIGHT,
                new int[]{UiTheme.COLOR_LOGO_GREEN,
                    UiTheme.COLOR_LOGO_BLUE});
            fill.setCornerRadius(
                UiTheme.dp(activity, PROGRESS_RADIUS_DP));
            ClipDrawable clip = new ClipDrawable(fill, Gravity.LEFT,
                ClipDrawable.HORIZONTAL);
            GradientDrawable track = UiTheme.rounded(activity,
                UiTheme.COLOR_EDGE, PROGRESS_RADIUS_DP);
            LayerDrawable layers = new LayerDrawable(
                new Drawable[]{track, clip});
            layers.setId(0, android.R.id.background);
            layers.setId(1, android.R.id.progress);
            return layers;
        }

        /** Cross to the other surface mode for the record's
         *  current state: dismiss this surface and open a fresh
         *  one through showState, which picks the sheet or the
         *  centered card from the phase. The caller's runnables
         *  carry over unchanged (onAction is showState's
         *  onResume, the deduping check()). */
        private void crossSurface() {
            UpdateState.Snapshot snap = UpdateState.read(activity);
            Runnable resume = onAction;
            Runnable install = onInstall;
            Runnable later = onLater;
            dismiss();
            if (snap.is(UpdateState.PHASE_REFUSED)) {
                showRefused(activity, snap.reason);
                return;
            }
            if (snap.is(UpdateState.PHASE_IDLE)
                    || snap.is(UpdateState.PHASE_OFFERING)) {
                // No state worth a surface (a finished install
                // cleared the record under us): stay closed.
                return;
            }
            showState(activity, snap, resume, install, later);
        }

        /** Open the release page in the browser, the
         *  original's ACTION_VIEW on release.htmlUrl. A
         *  relative feed URL resolves against the named
         *  release base setting first. */
        private void openReleasePage() {
            String url = ChangelogLinks.resolve(releaseUrl,
                ForegroundUpdateChecks.shared().releaseBaseUrl());
            if (url.isEmpty()) return;
            Core.nativeDiag("update pop-up: opening release page " + url);
            try {
                activity.startActivity(new Intent(Intent.ACTION_VIEW,
                    Uri.parse(url)));
            } catch (Exception e) {
                Core.nativeDiag("update pop-up: release page open"
                    + " failed: " + e);
            }
        }

        private void showReleaseLink(String label) {
            if (releaseUrl.isEmpty()) {
                linkLine.setVisibility(View.GONE);
                return;
            }
            linkLine.setText(label);
            linkLine.setContentDescription(label);
            linkLine.setVisibility(View.VISIBLE);
        }

        private void laterOnce() {
            if (!answered[0]) {
                answered[0] = true;
                if (onLater != null) onLater.run();
            }
        }

        private void dismiss() {
            if (box[0] != null) box[0].dismiss();
        }

        private TextView plainButton(String label, Runnable run) {
            TextView b = UiTheme.text(activity, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            b.setText(label);
            b.setContentDescription(label);
            int p = UiTheme.dp(activity, UiTheme.GAP);
            b.setPadding(p, p, p, p);
            b.setOnClickListener(v -> run.run());
            return b;
        }

        private LinearLayout pillButton(String label, Runnable run) {
            LinearLayout btn = new LinearLayout(activity);
            btn.setOrientation(LinearLayout.HORIZONTAL);
            btn.setGravity(Gravity.CENTER);
            btn.setBackground(UiTheme.pill(activity, UiTheme.COLOR_ACCENT));
            btn.setPadding(UiTheme.dp(activity, BTN_PAD_H),
                UiTheme.dp(activity, BTN_PAD_V),
                UiTheme.dp(activity, BTN_PAD_H),
                UiTheme.dp(activity, BTN_PAD_V));
            btn.setContentDescription(label);
            TextView t = UiTheme.text(activity, UiTheme.TEXT_BODY,
                UiTheme.COLOR_ON_ACCENT, true);
            t.setText(label);
            btn.addView(t);
            btn.setOnClickListener(v -> run.run());
            return btn;
        }

        /** Render one state. The actions row is rebuilt only
         *  when the shape key changes; the bar and body text
         *  update on every render, so a poll tick moves the bar
         *  without rebuilding the card. */
        private void render(Eff e) {
            if (dismissed) return;
            String name = e.name.isEmpty() ? versionName : e.name;
            if (e.phase.equals(UpdateState.PHASE_OFFERING)) {
                title.setText(TITLE);
                long shownBytes = bytes > 0 ? bytes : e.total;
                String head = String.format(BODY_READY, name);
                if (shownBytes > 0) {
                    head += " " + String.format(Locale.US, SIZE_FORMAT,
                        shownBytes / BYTES_PER_MB);
                }
                String notesPart = notes.trim().isEmpty()
                    ? NO_NOTES : notes;
                String full = head + "\n\n" + HEADING_WHATS_NEW + "\n"
                    + notesPart;
                body.setText(ChangelogLinks.linkify(full,
                    ForegroundUpdateChecks.shared().releaseBaseUrl()));
                showReleaseLink(LINK_RELEASE_PAGE);
                bar.setVisibility(View.GONE);
                if (!shapeKey.equals("offering")) {
                    shapeKey = "offering";
                    actions.removeAllViews();
                    actions.addView(plainButton(BTN_LATER, () -> {
                        dismiss();
                        laterOnce();
                    }));
                    actions.addView(SheetUi.hSpacer(activity));
                    actions.addView(pillButton(BTN_UPDATE_NOW, () -> {
                        if (answered[0]) return;
                        answered[0] = true;
                        // Start (or reattach to) the download,
                        // then hand the surface over to the
                        // locked centered card: the offer sheet
                        // closes and the downloading card opens
                        // in its place, so the download is never
                        // shown by a card that can be clicked
                        // out of.
                        dismiss();
                        if (onAction != null) onAction.run();
                        showDownloading(activity, versionName,
                            onAction, onInstall, onLater);
                    }));
                }
            } else if (e.phase.equals(UpdateState.PHASE_DOWNLOADING)) {
                title.setText(TITLE_DOWNLOADING);
                linkLine.setVisibility(View.GONE);
                if (e.running) {
                    body.setText(String.format(Locale.US, BODY_DOWNLOADING,
                        name, e.percent(), e.done / BYTES_PER_MB,
                        e.total / BYTES_PER_MB));
                } else {
                    // Downloading on record, nothing running,
                    // and no user pause: the download stopped
                    // (the process died, or its claim never
                    // landed). Stopped wording, Continue
                    // action: Resume belongs to a real pause
                    // only, and this is not one.
                    body.setText(String.format(Locale.US, BODY_STOPPED,
                        name, e.done / BYTES_PER_MB,
                        e.total / BYTES_PER_MB));
                }
                bar.setVisibility(View.VISIBLE);
                bar.setIndeterminate(e.total <= 0);
                if (e.total > 0) {
                    bar.setProgress((int) (e.done * 1000 / e.total));
                }
                String key = e.running ? "downloading" : "stopped";
                if (!shapeKey.equals(key)) {
                    shapeKey = key;
                    actions.removeAllViews();
                    if (modal) {
                        // The locked card's one deliberate exit.
                        // Cancel closes the card only: the
                        // download has no cancel hook and keeps
                        // running, reattachable from the
                        // Settings Updates row or the next
                        // launch (see the class comment).
                        actions.addView(plainButton(BTN_CANCEL,
                            this::dismiss));
                    } else {
                        actions.addView(plainButton(BTN_LATER,
                            this::dismiss));
                    }
                    actions.addView(SheetUi.hSpacer(activity));
                    if (e.running) {
                        // The one road into the paused phase:
                        // a user tap here, on a download that
                        // is actually running.
                        actions.addView(pillButton(BTN_PAUSE, () -> {
                            Updater.requestPause();
                            shapeKey = "";
                            poll();
                        }));
                    } else {
                        actions.addView(pillButton(BTN_CONTINUE, () -> {
                            shapeKey = "";
                            if (onAction != null) onAction.run();
                            poll();
                        }));
                    }
                }
            } else if (e.phase.equals(UpdateState.PHASE_PAUSED)) {
                // The paused shape, reachable only from a real
                // user pause (UpdateState.pauseDownload refuses
                // every other source). This is the one shape
                // that may carry the Resume label and action.
                title.setText(TITLE_PAUSED);
                linkLine.setVisibility(View.GONE);
                body.setText(String.format(Locale.US, BODY_PAUSED, name,
                    e.done / BYTES_PER_MB, e.total / BYTES_PER_MB));
                bar.setVisibility(View.VISIBLE);
                bar.setIndeterminate(e.total <= 0);
                if (e.total > 0) {
                    bar.setProgress((int) (e.done * 1000 / e.total));
                }
                if (!shapeKey.equals("paused")) {
                    shapeKey = "paused";
                    actions.removeAllViews();
                    actions.addView(plainButton(BTN_LATER,
                        this::dismiss));
                    actions.addView(SheetUi.hSpacer(activity));
                    actions.addView(pillButton(BTN_RESUME, () -> {
                        shapeKey = "";
                        if (onAction != null) onAction.run();
                        poll();
                    }));
                }
            } else if (e.phase.equals(UpdateState.PHASE_VERIFYING)) {
                title.setText(TITLE_VERIFYING);
                linkLine.setVisibility(View.GONE);
                body.setText(BODY_VERIFYING);
                bar.setVisibility(View.VISIBLE);
                bar.setIndeterminate(true);
                if (!shapeKey.equals("verifying")) {
                    shapeKey = "verifying";
                    actions.removeAllViews();
                    actions.addView(plainButton(
                        modal ? BTN_CANCEL : BTN_LATER, this::dismiss));
                }
            } else if (e.phase.equals(UpdateState.PHASE_READY)) {
                title.setText(TITLE_READY);
                linkLine.setVisibility(View.GONE);
                body.setText(String.format(BODY_READY_INSTALL, name));
                bar.setVisibility(View.VISIBLE);
                bar.setIndeterminate(false);
                bar.setProgress(1000);
                if (!shapeKey.equals("ready")) {
                    shapeKey = "ready";
                    actions.removeAllViews();
                    actions.addView(plainButton(BTN_LATER, this::dismiss));
                    actions.addView(SheetUi.hSpacer(activity));
                    actions.addView(pillButton(BTN_INSTALL, () -> {
                        dismiss();
                        if (onInstall != null) onInstall.run();
                    }));
                }
            } else if (e.phase.equals(UpdateState.PHASE_INSTALLING)) {
                title.setText(TITLE_INSTALLING);
                body.setText(BODY_INSTALLING);
                bar.setVisibility(View.VISIBLE);
                bar.setIndeterminate(true);
                if (!shapeKey.equals("installing")) {
                    shapeKey = "installing";
                    actions.removeAllViews();
                    actions.addView(plainButton(BTN_LATER,
                        this::dismiss));
                }
            } else if (e.phase.equals(UpdateState.PHASE_FAILED)) {
                title.setText(TITLE_FAILED);
                // The original's Error state offers the
                // release page link when a release is
                // attached (NG36).
                showReleaseLink(LINK_OPEN_RELEASE);
                body.setText(e.reason.isEmpty() ? BODY_FAILED
                    : BODY_FAILED + " " + e.reason);
                bar.setVisibility(View.GONE);
                if (!shapeKey.equals("failed")) {
                    shapeKey = "failed";
                    actions.removeAllViews();
                    actions.addView(SheetUi.hSpacer(activity));
                    actions.addView(pillButton(BTN_OK, this::dismiss));
                }
            }
        }

        private void poll() {
            poller.removeCallbacksAndMessages(null);
            poller.postDelayed(new Runnable() {
                @Override public void run() {
                    if (dismissed) return;
                    Eff e = effectiveNow(UpdateState.PHASE_DOWNLOADING);
                    if (e.phase.equals(UpdateState.PHASE_REFUSED)) {
                        // The refusal pop-up is its own shape;
                        // hand over to it instead of rendering
                        // a refusal inside this card.
                        String reason = e.reason;
                        dismiss();
                        showRefused(activity, reason);
                        return;
                    }
                    if (modal && e.phase.equals(
                            UpdateState.PHASE_PAUSED)) {
                        // The user paused from the locked card:
                        // the pause ends the download, so the
                        // locked card gives way to the ordinary
                        // sheet, whose paused shape carries the
                        // Resume button and can be dismissed.
                        crossSurface();
                        return;
                    }
                    if (modal && (e.phase.equals(UpdateState.PHASE_READY)
                            || e.phase.equals(
                                UpdateState.PHASE_FAILED))) {
                        // The download is done: the locked card
                        // gives way to the ordinary sheet
                        // surface, whose ready shape carries the
                        // Install button (and whose failed shape
                        // carries the reason), dismissible as
                        // before.
                        crossSurface();
                        return;
                    }
                    render(e);
                    // The continuation rule is the state
                    // machine's (pollContinues, mirroring
                    // surface_poll_continues in the Rust
                    // seam): downloading and verifying keep
                    // the poll, and so does paused, because
                    // a poll started by a Resume tap can land
                    // while the record still says paused and
                    // must not be the last poll the card
                    // ever takes. Before this fix the loop
                    // ended on that tick and the card froze
                    // in whatever shape it had rendered.
                    if (pollContinues(e.phase)) {
                        poller.postDelayed(this, POLL_MS);
                    }
                }
            }, POLL_MS);
        }
    }

    /**
     * The installed pop-up (NG35): a privileged install
     * confirmed, so there was no system installer to say so.
     * The title is the original's done title and the body names
     * the backend that installed it. The one OK button
     * dismisses. Callers post to the UI thread first.
     */
    public static void showInstalled(Activity activity,
                                     String viaLabel) {
        final Dialog[] box = {null};

        LinearLayout content = new LinearLayout(activity);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(activity, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(activity, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(TITLE_INSTALLED);
        content.addView(title);

        TextView body = UiTheme.text(activity, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        body.setText(String.format(BODY_INSTALLED_VIA, viaLabel));
        LinearLayout.LayoutParams bodyLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        bodyLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
        body.setLayoutParams(bodyLp);
        content.addView(body);

        LinearLayout actions = new LinearLayout(activity);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        actions.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams actionsLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        actionsLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
        actions.setLayoutParams(actionsLp);
        actions.addView(SheetUi.hSpacer(activity));

        LinearLayout okBtn = new LinearLayout(activity);
        okBtn.setOrientation(LinearLayout.HORIZONTAL);
        okBtn.setGravity(Gravity.CENTER);
        okBtn.setBackground(UiTheme.pill(activity, UiTheme.COLOR_ACCENT));
        okBtn.setPadding(UiTheme.dp(activity, BTN_PAD_H),
            UiTheme.dp(activity, BTN_PAD_V),
            UiTheme.dp(activity, BTN_PAD_H),
            UiTheme.dp(activity, BTN_PAD_V));
        okBtn.setContentDescription(BTN_OK);
        TextView okText = UiTheme.text(activity, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ON_ACCENT, true);
        okText.setText(BTN_OK);
        okBtn.addView(okText);
        okBtn.setOnClickListener(v -> {
            if (box[0] != null) box[0].dismiss();
        });
        actions.addView(okBtn);
        content.addView(actions);

        box[0] = SheetUi.cardSheet(activity, content);
    }

    /**
     * The refusal pop-up: an update was downloaded (or offered)
     * and did not check out. The reason, in plain words, is the
     * body; the one OK button dismisses. Callers on other
     * threads post to the UI thread first (Updater does).
     */
    public static void showRefused(Activity activity, String reason) {
        final Dialog[] box = {null};

        LinearLayout content = new LinearLayout(activity);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(activity, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(activity, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(TITLE_REFUSED);
        content.addView(title);

        TextView body = UiTheme.text(activity, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        body.setText(reason);
        LinearLayout.LayoutParams bodyLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        bodyLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
        body.setLayoutParams(bodyLp);
        content.addView(body);

        LinearLayout actions = new LinearLayout(activity);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        actions.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams actionsLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        actionsLp.topMargin = UiTheme.dp(activity, UiTheme.GAP);
        actions.setLayoutParams(actionsLp);
        actions.addView(SheetUi.hSpacer(activity));

        LinearLayout okBtn = new LinearLayout(activity);
        okBtn.setOrientation(LinearLayout.HORIZONTAL);
        okBtn.setGravity(Gravity.CENTER);
        okBtn.setBackground(UiTheme.pill(activity, UiTheme.COLOR_ACCENT));
        okBtn.setPadding(UiTheme.dp(activity, BTN_PAD_H),
            UiTheme.dp(activity, BTN_PAD_V),
            UiTheme.dp(activity, BTN_PAD_H),
            UiTheme.dp(activity, BTN_PAD_V));
        okBtn.setContentDescription(BTN_OK);
        TextView okText = UiTheme.text(activity, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ON_ACCENT, true);
        okText.setText(BTN_OK);
        okBtn.addView(okText);
        okBtn.setOnClickListener(v -> {
            if (box[0] != null) box[0].dismiss();
        });
        actions.addView(okBtn);
        content.addView(actions);

        box[0] = SheetUi.cardSheet(activity, content);
    }
}
