package net.itak.phoneagent;

import android.content.Context;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * The on-device catalog cache: the last fetched models.dev
 * body and the time it was fetched, kept under
 * filesDir/catalog/. A refresh runs only when the cache is
 * missing or older than the interval the core config names,
 * and always on a worker thread: the calling thread only
 * checks the cache age (and, on the first call, loads an
 * existing cache body into the core once). A failed refresh
 * keeps the old cache untouched and writes one diagnostic
 * line; the catalog body itself is never logged.
 */
public final class CatalogStore {
    private CatalogStore() {}

    /** Cache layout under the app files dir. */
    public static final String DIR_NAME = "catalog";
    public static final String CACHE_FILE_NAME = "catalog-cache.json";
    public static final String FETCHED_AT_FILE_NAME = "fetched-at.txt";

    /** Plain-words label pieces for ageLabel. */
    public static final String LABEL_UPDATED_PREFIX = "Catalog updated ";
    public static final String LABEL_SNAPSHOT_PREFIX = "Catalog snapshot ";

    /** The exact diagnostic line a failed refresh writes. */
    public static final String DIAG_REFRESH_FAILED =
        "catalog: refresh failed, keeping cache";

    /** Whether the first-call cache load has run. */
    private static final AtomicBoolean FIRST_LOAD_DONE =
        new AtomicBoolean(false);

    /** Whether a refresh worker is already running. */
    private static final AtomicBoolean REFRESH_RUNNING =
        new AtomicBoolean(false);

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    private static File cacheDir(Context ctx) {
        return new File(ctx.getFilesDir(), DIR_NAME);
    }

    private static File cacheFile(Context ctx) {
        return new File(cacheDir(ctx), CACHE_FILE_NAME);
    }

    private static File fetchedAtFile(Context ctx) {
        return new File(cacheDir(ctx), FETCHED_AT_FILE_NAME);
    }

    /** When the cache was fetched, in epoch milliseconds,
     *  or 0 when no fetch time is on record. */
    private static long fetchedAtMs(Context ctx) {
        try {
            File f = fetchedAtFile(ctx);
            if (!f.isFile()) return 0;
            String text = readText(f).trim();
            if (text.isEmpty()) return 0;
            return Long.parseLong(text);
        } catch (Exception e) {
            return 0;
        }
    }

    private static String readText(File f) throws Exception {
        FileInputStream in = new FileInputStream(f);
        try {
            ByteArrayOutputStream buf = new ByteArrayOutputStream();
            byte[] chunk = new byte[8192];
            int n;
            while ((n = in.read(chunk)) != -1) buf.write(chunk, 0, n);
            return new String(buf.toByteArray(), StandardCharsets.UTF_8);
        } finally {
            in.close();
        }
    }

    private static void writeText(File f, String text) throws Exception {
        File parent = f.getParentFile();
        if (parent != null) parent.mkdirs();
        FileOutputStream out = new FileOutputStream(f);
        try {
            out.write(text.getBytes(StandardCharsets.UTF_8));
        } finally {
            out.close();
        }
    }

    /**
     * Load an existing cache body into the core, once per
     * process, so the fetched catalog serves from the first
     * lookup even before any refresh runs.
     */
    private static void loadCacheOnce(Context ctx) {
        if (!FIRST_LOAD_DONE.compareAndSet(false, true)) return;
        try {
            File f = cacheFile(ctx);
            if (f.isFile()) {
                String body = readText(f);
                if (!body.isEmpty()) Catalog.loadCacheJson(body);
            }
        } catch (Exception e) {
            diag("catalog: cache read failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }

    /**
     * Refresh the cache when it is missing or older than the
     * configured interval. The check itself is cheap; the
     * fetch runs on a worker thread and never blocks the
     * caller. Safe to call on every startup.
     */
    public static void refreshIfStale(Context ctx) {
        if (ctx == null) return;
        final Context appCtx = ctx.getApplicationContext();
        loadCacheOnce(appCtx);
        File cache = cacheFile(appCtx);
        boolean stale;
        if (!cache.isFile()) {
            stale = true;
        } else {
            long fetchedAt = fetchedAtMs(appCtx);
            stale = fetchedAt <= 0
                || System.currentTimeMillis() - fetchedAt
                    > Catalog.refreshIntervalMs();
        }
        if (!stale) return;
        if (!REFRESH_RUNNING.compareAndSet(false, true)) return;
        Thread t = new Thread(new Runnable() {
            @Override public void run() {
                try {
                    fetchAndStore(appCtx);
                } finally {
                    REFRESH_RUNNING.set(false);
                }
            }
        });
        t.start();
    }

    /**
     * One fetch: GET the catalog URL with the configured
     * timeout. On HTTP 200 the body replaces the cache file,
     * the fetch time is recorded, and the body is loaded
     * into the core. Any failure keeps the old cache and
     * writes the one diagnostic line.
     */
    private static void fetchAndStore(Context ctx) {
        HttpURLConnection conn = null;
        try {
            String url = Catalog.url();
            if (url == null || url.isEmpty()) {
                diag(DIAG_REFRESH_FAILED);
                return;
            }
            conn = (HttpURLConnection) new URL(url).openConnection();
            conn.setRequestMethod("GET");
            int timeout = Catalog.fetchTimeoutMs();
            conn.setConnectTimeout(timeout);
            conn.setReadTimeout(timeout);
            int status = conn.getResponseCode();
            if (status != HttpURLConnection.HTTP_OK) {
                diag(DIAG_REFRESH_FAILED);
                return;
            }
            InputStream in = conn.getInputStream();
            String body;
            try {
                ByteArrayOutputStream buf = new ByteArrayOutputStream();
                byte[] chunk = new byte[8192];
                int n;
                while ((n = in.read(chunk)) != -1) {
                    buf.write(chunk, 0, n);
                }
                body = new String(buf.toByteArray(),
                    StandardCharsets.UTF_8);
            } finally {
                in.close();
            }
            if (body.isEmpty()) {
                diag(DIAG_REFRESH_FAILED);
                return;
            }
            writeText(cacheFile(ctx), body);
            writeText(fetchedAtFile(ctx),
                Long.toString(System.currentTimeMillis()));
            Catalog.loadCacheJson(body);
        } catch (Exception e) {
            diag(DIAG_REFRESH_FAILED);
        } finally {
            if (conn != null) conn.disconnect();
        }
    }

    /**
     * A plain-words line saying how current the serving
     * catalog is: the fetch date when a cache file exists,
     * or the bundled snapshot's date when none does yet.
     */
    public static String ageLabel(Context ctx) {
        if (ctx != null) {
            try {
                Context appCtx = ctx.getApplicationContext();
                if (cacheFile(appCtx).isFile()) {
                    long fetchedAt = fetchedAtMs(appCtx);
                    if (fetchedAt > 0) {
                        String day = new SimpleDateFormat(
                            "yyyy-MM-dd", Locale.US)
                            .format(new Date(fetchedAt));
                        return LABEL_UPDATED_PREFIX + day;
                    }
                }
            } catch (Exception e) {
                diag("catalog: age label failed ("
                    + e.getClass().getSimpleName() + ")");
            }
        }
        return LABEL_SNAPSHOT_PREFIX + Catalog.snapshotDate();
    }
}
