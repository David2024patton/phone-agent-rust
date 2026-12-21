package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.graphics.Bitmap;
import android.os.Handler;
import android.os.HandlerThread;
import android.view.PixelCopy;
import android.view.View;
import android.view.Window;

import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.util.Arrays;
import java.util.Comparator;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * The perception tools behind ToolHost (Phase 8): status,
 * current app, the screen snapshot, and screenshots. Every
 * entry returns the tool reply JSON string in ToolHost's
 * shape ({ok, text, ...}) and never throws: failures are
 * ok=false with a plain sentence, and the two named capture
 * refusals also carry their "code" (not_granted,
 * secure_unseen).
 *
 * Two screenshot roads: "self" copies this app's own window
 * with PixelCopy, and "screen" takes the latest frame from
 * the media projection helper, which needs the user's
 * per-session go-ahead first.
 */
public final class PerceptionTools {

    static final String EYES_OFF =
        "The eyes are off. AlphaAide's screen reading is not "
        + "switched on in the phone's accessibility settings, "
        + "so nothing on the screen can be read.";

    /** How long a self screenshot waits for PixelCopy to
     *  finish. This is an Android wait bound, not a policy
     *  setting: the perception config carries no capture
     *  timeout, so the bound lives here as a named constant
     *  rather than in the core config. */
    private static final long CAPTURE_WAIT_MS = 5000L;

    /** Fallback for how many saved screenshots are kept, used
     *  only when the core's perception config cannot be read;
     *  the live value is its capture_keep. */
    private static final int FALLBACK_CAPTURE_KEEP = 20;

    private static HandlerThread pixelCopyThread;
    private static Handler pixelCopyHandler;

    private PerceptionTools() {}

    // ---- Status and current app -------------------------------

    public static String status(Context ctx) {
        boolean on = PerceptionService.isEnabled();
        try {
            JSONObject o = new JSONObject();
            o.put("ok", true);
            o.put("service_on", on);
            o.put("text", on
                ? "The eyes are on. AlphaAide can read what is "
                    + "on the screen."
                : EYES_OFF);
            return o.toString();
        } catch (Throwable t) {
            return ToolHost.fail(EYES_OFF);
        }
    }

    public static String currentApp(Context ctx) {
        PerceptionService service = PerceptionService.instance();
        if (service == null) return ToolHost.fail(EYES_OFF);
        String pkg = service.foregroundPackage();
        if (pkg == null || pkg.isEmpty()) {
            return ToolHost.fail(
                "The app in front could not be read just now.");
        }
        try {
            JSONObject o = new JSONObject();
            o.put("ok", true);
            o.put("package", pkg);
            o.put("label", service.foregroundLabel());
            return o.toString();
        } catch (Throwable t) {
            return ToolHost.fail(
                "The app in front could not be read just now.");
        }
    }

    // ---- Snapshot ----------------------------------------------

    public static String snapshot(Context ctx) {
        PerceptionService service = PerceptionService.instance();
        if (service == null) return ToolHost.fail(EYES_OFF);
        String json = service.buildSnapshotJson();
        if (json == null) {
            return ToolHost.fail(
                "The screen could not be read just now.");
        }
        try {
            JSONObject o = new JSONObject();
            o.put("ok", true);
            o.put("snapshot_json", json);
            return o.toString();
        } catch (Throwable t) {
            return ToolHost.fail(
                "The screen could not be read just now.");
        }
    }

    // ---- Capture -------------------------------------------------

    public static String capture(Context ctx, JSONObject args) {
        String scope = args == null
            ? "self" : args.optString("scope", "self");
        if ("screen".equals(scope)) return captureScreen(ctx);
        return captureSelf(ctx);
    }

    private static String captureSelf(Context ctx) {
        Activity activity = CurrentActivity.get();
        if (activity == null) {
            return ToolHost.fail(
                "There is no app screen to capture right now.");
        }
        Window window = activity.getWindow();
        View decor = window == null ? null : window.getDecorView();
        if (decor == null || decor.getWidth() <= 0
                || decor.getHeight() <= 0) {
            return ToolHost.fail(
                "There is no app screen to capture right now.");
        }
        final Bitmap bitmap = Bitmap.createBitmap(decor.getWidth(),
            decor.getHeight(), Bitmap.Config.ARGB_8888);
        final AtomicInteger result =
            new AtomicInteger(Integer.MIN_VALUE);
        final CountDownLatch latch = new CountDownLatch(1);
        try {
            PixelCopy.request(window, bitmap,
                new PixelCopy.OnPixelCopyFinishedListener() {
                    @Override
                    public void onPixelCopyFinished(int copyResult) {
                        result.set(copyResult);
                        latch.countDown();
                    }
                }, pixelCopyHandler());
        } catch (Throwable t) {
            bitmap.recycle();
            return ToolHost.fail("The screenshot could not be taken.");
        }
        boolean done;
        try {
            done = latch.await(CAPTURE_WAIT_MS, TimeUnit.MILLISECONDS);
        } catch (InterruptedException e) {
            done = false;
        }
        if (!done || result.get() != PixelCopy.SUCCESS) {
            bitmap.recycle();
            return ToolHost.fail("The screenshot could not be taken.");
        }
        return saveAndReply(ctx, bitmap,
            "Screenshot of this app saved.");
    }

    private static String captureScreen(Context ctx) {
        if (!ProjectionHolder.hasGrant()) {
            return codedFail("not_granted",
                "The app does not have your go-ahead to see other "
                + "apps' screens. It can be given on the Eyes and "
                + "screen reading screen in Settings.");
        }
        if (!ProjectionCaptureService.isRunning()) {
            return ToolHost.fail("The screen-seeing helper is not "
                + "running, so no screenshot could be taken.");
        }
        Bitmap frame = ProjectionCaptureService.captureLatest();
        if (frame == null) {
            return ToolHost.fail("No picture of the screen was "
                + "available just now.");
        }
        if (ProjectionCaptureService.isSecureBlack(frame)) {
            frame.recycle();
            return codedFail("secure_unseen",
                "That screen would not let itself be seen, so no "
                + "screenshot was taken.");
        }
        return saveAndReply(ctx, frame,
            "Screenshot of the screen saved.");
    }

    // ---- Saving ----------------------------------------------------

    private static String saveAndReply(Context ctx, Bitmap bitmap,
                                       String okText) {
        String name = saveCapture(ctx, bitmap);
        int width = bitmap.getWidth();
        int height = bitmap.getHeight();
        bitmap.recycle();
        if (name == null) {
            return ToolHost.fail("The screenshot could not be saved.");
        }
        try {
            JSONObject o = new JSONObject();
            o.put("ok", true);
            o.put("text", okText);
            o.put("file", name);
            o.put("width", width);
            o.put("height", height);
            return o.toString();
        } catch (Throwable t) {
            return ToolHost.fail("The screenshot could not be saved.");
        }
    }

    /** Saves the bitmap as a PNG under filesDir/captures named
     *  by epoch millis, prunes the oldest beyond the keep
     *  count, and returns the file name only (never the path),
     *  or null when the save fails. */
    private static String saveCapture(Context ctx, Bitmap bitmap) {
        FileOutputStream out = null;
        try {
            File dir = new File(ctx.getFilesDir(), "captures");
            if (!dir.exists()) dir.mkdirs();
            String name = System.currentTimeMillis() + ".png";
            File file = new File(dir, name);
            out = new FileOutputStream(file);
            if (!bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)) {
                return null;
            }
            out.flush();
            out.close();
            out = null;
            pruneCaptures(dir);
            return name;
        } catch (Throwable t) {
            return null;
        } finally {
            if (out != null) {
                try { out.close(); } catch (Throwable ignored) {}
            }
        }
    }

    private static void pruneCaptures(File dir) {
        try {
            File[] files = dir.listFiles();
            if (files == null) return;
            int keep = captureKeep();
            if (files.length <= keep) return;
            Arrays.sort(files, new Comparator<File>() {
                @Override
                public int compare(File a, File b) {
                    return Long.compare(a.lastModified(),
                        b.lastModified());
                }
            });
            int excess = files.length - keep;
            for (int i = 0; i < excess; i++) {
                try { files[i].delete(); } catch (Throwable ignored) {}
            }
        } catch (Throwable ignored) {}
    }

    private static int captureKeep() {
        try {
            String json = Core.nativePerceptionConfigJson();
            if (json != null && !json.isEmpty()) {
                int keep = new JSONObject(json)
                    .optInt("capture_keep", 0);
                if (keep > 0) return keep;
            }
        } catch (Throwable ignored) {}
        return FALLBACK_CAPTURE_KEEP;
    }

    // ---- Helpers ---------------------------------------------------

    private static String codedFail(String code, String text) {
        try {
            JSONObject o = new JSONObject();
            o.put("ok", false);
            o.put("text", text);
            o.put("code", code);
            return o.toString();
        } catch (Throwable t) {
            return ToolHost.fail(text);
        }
    }

    private static synchronized Handler pixelCopyHandler() {
        if (pixelCopyHandler == null) {
            pixelCopyThread = new HandlerThread("alphaaide-pixelcopy");
            pixelCopyThread.start();
            pixelCopyHandler = new Handler(pixelCopyThread.getLooper());
        }
        return pixelCopyHandler;
    }
}
