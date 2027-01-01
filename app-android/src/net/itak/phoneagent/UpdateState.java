package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

import java.io.File;

/**
 * The persisted updater state record. It lives in the
 * update_checks preferences file, the same file that already
 * stashes the expected SHA-256 fingerprint, and it is the
 * record every update surface reads before it offers or shows
 * anything: the launch pop-up in HomeActivity and the Updates
 * row in SettingsActivity both consult it, so a recreation
 * (rotation) renders the real state instead of a fresh offer.
 *
 * The record holds the phase, the offered version name and
 * code, the total byte count, and the refusal or failure
 * reason when there is one. Done bytes are never stored per
 * tick: any reader derives them from the versioned part file
 * length on disk, which is already the truth and already
 * survives process death. Percent and MB of total are computed
 * by the reader from done and the stored total.
 *
 * Scope honesty: since 0.36.112 the download itself runs
 * in the UpdateDownloadService foreground service, which
 * keeps it running while the user is in another app. This
 * record still does not survive process death on its own:
 * if the process dies anyway, the phase still says
 * downloading while nothing is running; readers pair this
 * record with the live fields (Updater's, and the service's
 * running flag), and when the live fields say nothing is
 * at the part file's byte count, continuable by a fresh
 * check(). It is never labeled paused: paused is its own phase
 * (PHASE_PAUSED, 0.36.111), entered only through pauseDownload,
 * which only Updater.requestPause calls, from a user tap on the
 * running download's Pause action. Before 0.36.111 the paused
 * shape was guessed from "downloading and not running", which
 * is why a fresh download's first frame showed Resume: the
 * worker had not claimed the slot yet, so nothing was running.
 */
public final class UpdateState {
    private UpdateState() {}

    public static final String PHASE_IDLE = "idle";
    public static final String PHASE_OFFERING = "offering";
    public static final String PHASE_DOWNLOADING = "downloading";
    public static final String PHASE_PAUSED = "paused";
    public static final String PHASE_VERIFYING = "verifying";
    public static final String PHASE_READY = "ready";
    public static final String PHASE_INSTALLING = "installing";
    public static final String PHASE_REFUSED = "refused";
    public static final String PHASE_FAILED = "failed";

    static final String PREFS = "update_checks";
    private static final String KEY_PHASE = "phase";
    private static final String KEY_NAME = "version_name";
    private static final String KEY_CODE = "version_code";
    private static final String KEY_TOTAL = "total_bytes";
    private static final String KEY_REASON = "reason";
    static final String KEY_SHA256 = "expected_sha256";

    /** One reading of the record. Done bytes are derived at
     *  read time from the part or final file, never stored. */
    public static final class Snapshot {
        public final String phase;
        public final String versionName;
        public final int versionCode;
        public final long totalBytes;
        public final long doneBytes;
        public final String reason;

        Snapshot(String phase, String versionName, int versionCode,
                 long totalBytes, long doneBytes, String reason) {
            this.phase = phase;
            this.versionName = versionName;
            this.versionCode = versionCode;
            this.totalBytes = totalBytes;
            this.doneBytes = doneBytes;
            this.reason = reason;
        }

        public boolean is(String p) { return phase.equals(p); }

        /** A phase a surface must show instead of a fresh
         *  offer for the same version. */
        public boolean isActiveState() {
            return is(PHASE_DOWNLOADING) || is(PHASE_PAUSED)
                || is(PHASE_VERIFYING)
                || is(PHASE_READY) || is(PHASE_REFUSED)
                || is(PHASE_FAILED);
        }

        /** True only for a download the user actually paused.
         *  This is the one gate for the Resume label and the
         *  Resume action on every surface. */
        public boolean resumeVisible() {
            return is(PHASE_PAUSED);
        }

        public int percent() {
            if (totalBytes <= 0) return 0;
            long p = doneBytes * 100 / totalBytes;
            if (p < 0) return 0;
            if (p > 100) return 100;
            return (int) p;
        }
    }

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    public static File updatesDir(Context ctx) {
        return new File(ctx.getFilesDir(), "updates");
    }

    public static File finalFile(Context ctx) {
        return new File(updatesDir(ctx), "update.apk");
    }

    /** The versioned part file name the Rust download side
     *  uses: update-{versionCode}-{bytes}.apk.part. */
    public static File partFile(Context ctx, int versionCode, long totalBytes) {
        return new File(updatesDir(ctx),
            "update-" + versionCode + "-" + totalBytes + ".apk.part");
    }

    /** Done bytes, derived from disk at read time. A finished
     *  file counts in full; otherwise the part file length is
     *  the truth, including after a process death. While a
     *  parallel download (0.36.146) holds the bytes, the part
     *  file does not exist yet and the truth is the sum of
     *  this update's own part-segment files beside where it
     *  will land. */
    public static long deriveDone(Context ctx, int versionCode,
                                  long totalBytes, String phase) {
        File fin = finalFile(ctx);
        if ((PHASE_VERIFYING.equals(phase) || PHASE_READY.equals(phase))
                && fin.exists()) {
            return fin.length();
        }
        if (versionCode > 0 && totalBytes > 0) {
            File part = partFile(ctx, versionCode, totalBytes);
            if (part.exists()) return part.length();
            long segments = segmentBytes(part);
            if (segments > 0) return segments;
        }
        if (PHASE_READY.equals(phase) && fin.exists()) return fin.length();
        return 0;
    }

    /** The summed length of one update's parallel part
     *  files: the files named after the part file with a
     *  ".seg" suffix and a part number. Zero when none. */
    private static long segmentBytes(File part) {
        File dir = part.getParentFile();
        if (dir == null) return 0;
        String prefix = part.getName() + ".seg";
        File[] files = dir.listFiles();
        if (files == null) return 0;
        long sum = 0;
        for (File f : files) {
            if (f.getName().startsWith(prefix)) sum += f.length();
        }
        return sum;
    }

    public static Snapshot read(Context ctx) {
        SharedPreferences p = prefs(ctx);
        String phase = p.getString(KEY_PHASE, PHASE_IDLE);
        if (phase == null) phase = PHASE_IDLE;
        String name = p.getString(KEY_NAME, "");
        if (name == null) name = "";
        int code = p.getInt(KEY_CODE, 0);
        long total = p.getLong(KEY_TOTAL, 0);
        String reason = p.getString(KEY_REASON, "");
        if (reason == null) reason = "";
        long done = deriveDone(ctx, code, total, phase);
        return new Snapshot(phase, name, code, total, done, reason);
    }

    public static void write(Context ctx, String phase, String versionName,
                             int versionCode, long totalBytes, String reason) {
        prefs(ctx).edit()
            .putString(KEY_PHASE, phase)
            .putString(KEY_NAME, versionName == null ? "" : versionName)
            .putInt(KEY_CODE, versionCode)
            .putLong(KEY_TOTAL, totalBytes)
            .putString(KEY_REASON, reason == null ? "" : reason)
            .apply();
    }

    /** Enter the paused phase. The transition refuses every
     *  source phase except downloading, so no caller can put
     *  a record into paused for a download that is not in
     *  flight: not a fresh start, not an offer, not a verify.
     *  Returns true when the pause landed. The only caller
     *  is Updater.requestPause, the user's Pause action. */
    public static boolean pauseDownload(Context ctx) {
        Snapshot s = read(ctx);
        if (!s.is(PHASE_DOWNLOADING)) return false;
        write(ctx, PHASE_PAUSED, s.versionName, s.versionCode,
            s.totalBytes, "");
        return true;
    }

    /** Leave the paused phase back to downloading, at the
     *  moment a resume (a fresh check()) claims the download
     *  slot again. Refuses every source phase except paused.
     *  Returns true when the resume landed. */
    public static boolean resumeDownload(Context ctx) {
        Snapshot s = read(ctx);
        if (!s.is(PHASE_PAUSED)) return false;
        write(ctx, PHASE_DOWNLOADING, s.versionName, s.versionCode,
            s.totalBytes, "");
        return true;
    }

    /** Move only the phase (and reason) of the current record,
     *  keeping its version and total. */
    public static void writePhase(Context ctx, String phase, String reason) {
        Snapshot s = read(ctx);
        write(ctx, phase, s.versionName, s.versionCode, s.totalBytes, reason);
    }

    /** Record an offer, unless an active state for the same
     *  version already stands: an offer never overwrites an
     *  in-flight, ready, refused, or failed record. */
    public static void writeOffering(Context ctx, String versionName,
                                     int versionCode, long totalBytes) {
        Snapshot s = read(ctx);
        if (s.versionCode == versionCode && versionCode > 0
                && s.isActiveState()) {
            return;
        }
        write(ctx, PHASE_OFFERING, versionName, versionCode, totalBytes, "");
    }

    public static void clear(Context ctx) {
        prefs(ctx).edit()
            .remove(KEY_PHASE).remove(KEY_NAME).remove(KEY_CODE)
            .remove(KEY_TOTAL).remove(KEY_REASON)
            .apply();
    }

    /**
     * The snapshot a surface should show for the version the
     * feed is offering, or null when the surface should make a
     * fresh offer. Matching is by version code when the caller
     * knows it, else by version name. Housekeeping happens
     * here so both entry points share it: a record for a
     * different version is stale and cleared, and a ready
     * record whose file was deleted is cleared, because ready
     * with no file is not a state anyone can act on.
     */
    public static Snapshot forFeed(Context ctx, String feedName, int feedCode) {
        Snapshot s = read(ctx);
        if (s.is(PHASE_IDLE) || s.is(PHASE_OFFERING)) return null;
        boolean match = feedCode > 0
            ? s.versionCode == feedCode
            : (feedName != null && feedName.equals(s.versionName));
        if (!match) {
            // Stale record: the feed no longer offers the
            // version this record describes.
            clear(ctx);
            return null;
        }
        if (s.is(PHASE_READY) && !finalFile(ctx).exists()) {
            clear(ctx);
            return null;
        }
        return s;
    }
}
