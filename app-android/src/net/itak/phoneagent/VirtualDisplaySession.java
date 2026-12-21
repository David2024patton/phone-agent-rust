package net.itak.phoneagent;

import android.app.ActivityOptions;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.PixelFormat;
import android.hardware.display.DisplayManager;
import android.hardware.display.VirtualDisplay;
import android.media.Image;
import android.media.ImageReader;
import android.os.Handler;
import android.os.HandlerThread;
import android.util.DisplayMetrics;
import android.view.Display;
import android.view.WindowManager;

import java.nio.ByteBuffer;

/**
 * The second screen itself (Phase 8 part two): a virtual
 * display this app owns, plus the newest frame it showed.
 * Apps the assistant works in are launched onto this display
 * instead of the phone's real screen, and the capsule viewer
 * shows its frames.
 *
 * This class is platform only. Whether a session may start,
 * stop, or be taken over is the session policy's call (the
 * Rust crate pa-virtual-display, stepped through
 * VirtualDisplayTools); this class just does what the
 * screens ask and reports what is true.
 *
 * All state is static and guarded: one session at a time,
 * and any failure leaves no half state behind.
 */
public final class VirtualDisplaySession {

    /** The display name shown by the system. */
    private static final String DISPLAY_NAME = "AlphaAide capsule";

    private static VirtualDisplay display;
    private static ImageReader reader;
    private static HandlerThread readerThread;
    private static Bitmap latestFrame;
    private static String launchedPackage = "";

    private VirtualDisplaySession() {}

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    /** True while a session display is live. */
    public static synchronized boolean isActive() {
        return display != null;
    }

    /** The live display's id, or -1 when no session runs. */
    public static synchronized int activeDisplayId() {
        try {
            if (display == null) return -1;
            Display d = display.getDisplay();
            return d == null ? -1 : d.getDisplayId();
        } catch (Throwable t) {
            return -1;
        }
    }

    /** The package last launched onto the second screen, or
     *  "" when nothing was launched (or the session ended). */
    public static synchronized String foregroundPackage() {
        return launchedPackage == null ? "" : launchedPackage;
    }

    /**
     * Builds the second screen at the main display's real
     * size. When a session is already active it is returned
     * as is (the same display id). Returns true when a live
     * session exists after the call; on any failure nothing
     * is left half built.
     */
    public static synchronized boolean create(Context ctx) {
        if (display != null) return true;
        ImageReader newReader = null;
        HandlerThread newThread = null;
        try {
            if (ctx == null) return false;
            WindowManager wm = (WindowManager)
                ctx.getSystemService(Context.WINDOW_SERVICE);
            if (wm == null) return false;
            DisplayMetrics metrics = new DisplayMetrics();
            wm.getDefaultDisplay().getRealMetrics(metrics);
            int width = metrics.widthPixels;
            int height = metrics.heightPixels;
            if (width <= 0 || height <= 0) return false;

            newThread = new HandlerThread("alphaaide-capsule-reader");
            newThread.start();
            Handler handler = new Handler(newThread.getLooper());

            newReader = ImageReader.newInstance(width, height,
                PixelFormat.RGBA_8888, 2);
            newReader.setOnImageAvailableListener(
                new ImageReader.OnImageAvailableListener() {
                    @Override
                    public void onImageAvailable(ImageReader r) {
                        onFrame(r);
                    }
                }, handler);

            DisplayManager dm = (DisplayManager)
                ctx.getSystemService(Context.DISPLAY_SERVICE);
            if (dm == null) throw new IllegalStateException(
                "no display manager");
            VirtualDisplay vd = dm.createVirtualDisplay(
                DISPLAY_NAME, width, height, metrics.densityDpi,
                newReader.getSurface(),
                DisplayManager.VIRTUAL_DISPLAY_FLAG_OWN_CONTENT_ONLY
                    | DisplayManager.VIRTUAL_DISPLAY_FLAG_PUBLIC);
            if (vd == null) throw new IllegalStateException(
                "no virtual display");

            display = vd;
            reader = newReader;
            readerThread = newThread;
            launchedPackage = "";
            diag("second screen: the capsule display is up.");
            return true;
        } catch (Throwable t) {
            diag("second screen: the capsule display could not "
                + "start (" + t.getClass().getSimpleName() + ")");
            if (newReader != null) {
                try { newReader.close(); } catch (Throwable ignored) {}
            }
            if (newThread != null) {
                try { newThread.quitSafely(); }
                catch (Throwable ignored) {}
            }
            display = null;
            reader = null;
            readerThread = null;
            return false;
        }
    }

    /**
     * Launches a package onto the second screen. True when
     * the launch intent was handed to the system; the package
     * is then remembered as the session's foreground package.
     */
    public static synchronized boolean launchOnDisplay(
            Context ctx, String packageName) {
        try {
            if (ctx == null || display == null
                    || packageName == null
                    || packageName.isEmpty()) {
                return false;
            }
            int displayId = activeDisplayId();
            if (displayId < 0) return false;
            Intent intent = ctx.getPackageManager()
                .getLaunchIntentForPackage(packageName);
            if (intent == null) return false;
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            ActivityOptions options =
                ActivityOptions.makeBasic();
            options.setLaunchDisplayId(displayId);
            ctx.startActivity(intent, options.toBundle());
            launchedPackage = packageName;
            diag("second screen: an app was opened on the "
                + "capsule display.");
            return true;
        } catch (Throwable t) {
            diag("second screen: the app could not be opened "
                + "on the capsule display ("
                + t.getClass().getSimpleName() + ")");
            return false;
        }
    }

    /** Ends the session: the display is released, the reader
     *  closed, the frame dropped, and the launched package
     *  forgotten. Safe to call when no session runs. */
    public static synchronized void release() {
        try {
            if (display != null) display.release();
        } catch (Throwable ignored) {}
        display = null;
        try {
            if (reader != null) reader.close();
        } catch (Throwable ignored) {}
        reader = null;
        if (readerThread != null) {
            try { readerThread.quitSafely(); }
            catch (Throwable ignored) {}
            readerThread = null;
        }
        Bitmap frame = latestFrame;
        latestFrame = null;
        if (frame != null) {
            try { frame.recycle(); } catch (Throwable ignored) {}
        }
        launchedPackage = "";
        diag("second screen: the capsule display is down.");
    }

    /** A copy of the newest frame, or null when no frame has
     *  arrived. The copy is the caller's to recycle. */
    public static synchronized Bitmap latestFrame() {
        Bitmap frame = latestFrame;
        if (frame == null) return null;
        try {
            return frame.copy(frame.getConfig(), false);
        } catch (Throwable t) {
            return null;
        }
    }

    /** Copies the newest image into the shared latest frame,
     *  unwrapping the row padding ImageReader adds. The same
     *  copy the screen-seeing helper performs. */
    private static synchronized void onFrame(ImageReader r) {
        Image image = null;
        try {
            image = r.acquireLatestImage();
            if (image == null) return;
            Image.Plane[] planes = image.getPlanes();
            if (planes == null || planes.length == 0) return;
            ByteBuffer buffer = planes[0].getBuffer();
            int pixelStride = planes[0].getPixelStride();
            int rowStride = planes[0].getRowStride();
            if (pixelStride <= 0 || rowStride <= 0) return;
            int width = image.getWidth();
            int height = image.getHeight();
            int paddedWidth = rowStride / pixelStride;
            Bitmap padded = Bitmap.createBitmap(paddedWidth, height,
                Bitmap.Config.ARGB_8888);
            padded.copyPixelsFromBuffer(buffer);
            Bitmap frame;
            if (paddedWidth == width) {
                frame = padded;
            } else {
                frame = Bitmap.createBitmap(padded, 0, 0,
                    width, height);
                padded.recycle();
            }
            Bitmap old = latestFrame;
            latestFrame = frame;
            if (old != null && old != frame) {
                try { old.recycle(); } catch (Throwable ignored) {}
            }
        } catch (Throwable t) {
            diag("second screen: a capsule frame could not be "
                + "read (" + t.getClass().getSimpleName() + ")");
        } finally {
            if (image != null) {
                try { image.close(); } catch (Throwable ignored) {}
            }
        }
    }
}
