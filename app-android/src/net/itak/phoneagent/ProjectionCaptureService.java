package net.itak.phoneagent;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.graphics.Bitmap;
import android.graphics.PixelFormat;
import android.hardware.display.DisplayManager;
import android.hardware.display.VirtualDisplay;
import android.media.Image;
import android.media.ImageReader;
import android.media.projection.MediaProjection;
import android.media.projection.MediaProjectionManager;
import android.os.Build;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.IBinder;
import android.util.DisplayMetrics;
import android.view.WindowManager;

import java.nio.ByteBuffer;

/**
 * The screen-seeing helper (Phase 8): a foreground service
 * that holds the media projection the user granted through
 * CaptureConsentActivity and keeps the latest frame of the
 * whole screen in memory. Nothing is written to disk here;
 * PerceptionTools asks for the latest frame, checks it, and
 * saves it. Frames from a secure window arrive as all black,
 * which isSecureBlack reports so the caller can say plainly
 * that the screen would not let itself be seen.
 *
 * Every failure is a diag line in plain words, never a crash:
 * the projection can be revoked by the system at any time.
 */
public class ProjectionCaptureService extends Service {

    private static final String CHANNEL_ID = "screen_seeing";
    private static final int NOTIFICATION_ID = 2;

    /** A frame older than this is stale and reads as no
     *  frame: the screen may have changed since it was taken. */
    private static final long FRAME_FRESH_MS = 2000L;

    private static volatile boolean running;
    private static volatile Bitmap latestFrame;
    private static volatile long latestFrameAtMs;

    private HandlerThread readerThread;
    private Handler readerHandler;
    private MediaProjection projection;
    private ImageReader reader;
    private VirtualDisplay display;

    public static void start(Context ctx) {
        Intent i = new Intent(ctx, ProjectionCaptureService.class);
        ctx.startForegroundService(i);
    }

    public static boolean isRunning() {
        return running;
    }

    /** A copy of the latest frame when it is fresh, else
     *  null. The copy is the caller's to recycle. */
    public static Bitmap captureLatest() {
        Bitmap frame = latestFrame;
        if (frame == null) return null;
        if (System.currentTimeMillis() - latestFrameAtMs
                > FRAME_FRESH_MS) {
            return null;
        }
        try {
            return frame.copy(frame.getConfig(), false);
        } catch (Throwable t) {
            return null;
        }
    }

    /** True when every sampled pixel is exactly opaque black,
     *  which is how a secure window presents through a media
     *  projection: the frame exists but shows nothing. */
    public static boolean isSecureBlack(Bitmap bitmap) {
        if (bitmap == null) return false;
        int w = bitmap.getWidth();
        int h = bitmap.getHeight();
        if (w <= 0 || h <= 0) return false;
        for (int y = 0; y < h; y += 64) {
            for (int x = 0; x < w; x += 64) {
                if (bitmap.getPixel(x, y) != 0xFF000000) return false;
            }
        }
        return true;
    }

    @Override
    public void onCreate() {
        super.onCreate();
        try {
            startForegroundWithNotification();
            if (!buildProjection()) {
                diag("screen seeing: the helper could not start "
                    + "because the go-ahead was not available.");
                stopSelf();
                return;
            }
            running = true;
            diag("screen seeing: the helper is running.");
        } catch (Throwable t) {
            diag("screen seeing: the helper failed to start: "
                + t.getClass().getSimpleName());
            running = false;
            stopSelf();
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        return START_STICKY;
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public void onDestroy() {
        running = false;
        try {
            if (display != null) display.release();
        } catch (Throwable ignored) {}
        display = null;
        try {
            if (reader != null) reader.close();
        } catch (Throwable ignored) {}
        reader = null;
        try {
            if (projection != null) projection.stop();
        } catch (Throwable ignored) {}
        projection = null;
        if (readerThread != null) {
            readerThread.quitSafely();
            readerThread = null;
        }
        Bitmap frame = latestFrame;
        latestFrame = null;
        if (frame != null) {
            try { frame.recycle(); } catch (Throwable ignored) {}
        }
        diag("screen seeing: the helper stopped.");
        super.onDestroy();
    }

    private void startForegroundWithNotification() {
        NotificationManager nm = (NotificationManager)
            getSystemService(NOTIFICATION_SERVICE);
        if (nm != null && nm.getNotificationChannel(CHANNEL_ID) == null) {
            nm.createNotificationChannel(new NotificationChannel(
                CHANNEL_ID, "Screen seeing",
                NotificationManager.IMPORTANCE_LOW));
        }
        Notification notification = new Notification.Builder(this,
                CHANNEL_ID)
            .setContentTitle("AlphaAide")
            .setContentText("AlphaAide can see other apps' screens "
                + "while you allow it. Stop it from the Eyes and "
                + "screen reading screen.")
            .setSmallIcon(android.R.drawable.ic_menu_view)
            .setOngoing(true)
            .build();
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(NOTIFICATION_ID, notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION);
        } else {
            startForeground(NOTIFICATION_ID, notification);
        }
    }

    private boolean buildProjection() {
        if (!ProjectionHolder.hasGrant()) return false;
        MediaProjectionManager mpm = (MediaProjectionManager)
            getSystemService(Context.MEDIA_PROJECTION_SERVICE);
        if (mpm == null) return false;

        readerThread = new HandlerThread("alphaaide-eyes-reader");
        readerThread.start();
        readerHandler = new Handler(readerThread.getLooper());

        projection = mpm.getMediaProjection(
            ProjectionHolder.resultCode(), ProjectionHolder.data());
        if (projection == null) return false;
        projection.registerCallback(new MediaProjection.Callback() {
            @Override
            public void onStop() {
                // The system ended the projection (the user
                // stopped it, or it was revoked): the grant
                // is over, so clear it and stop.
                ProjectionHolder.clear();
                diag("screen seeing: the system stopped the "
                    + "screen seeing, so the helper is stopping.");
                stopSelf();
            }
        }, readerHandler);

        WindowManager wm = (WindowManager)
            getSystemService(Context.WINDOW_SERVICE);
        if (wm == null) return false;
        DisplayMetrics metrics = new DisplayMetrics();
        wm.getDefaultDisplay().getRealMetrics(metrics);
        int width = metrics.widthPixels;
        int height = metrics.heightPixels;
        if (width <= 0 || height <= 0) return false;

        reader = ImageReader.newInstance(width, height,
            PixelFormat.RGBA_8888, 2);
        reader.setOnImageAvailableListener(
            new ImageReader.OnImageAvailableListener() {
                @Override
                public void onImageAvailable(ImageReader r) {
                    onFrame(r);
                }
            }, readerHandler);
        display = projection.createVirtualDisplay("alphaaide-eyes",
            width, height, metrics.densityDpi,
            DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
            reader.getSurface(), null, null);
        return display != null;
    }

    /** Copies the newest image into the shared latest frame,
     *  unwrapping the row padding ImageReader adds. */
    private void onFrame(ImageReader r) {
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
                frame = Bitmap.createBitmap(padded, 0, 0, width, height);
                padded.recycle();
            }
            Bitmap old = latestFrame;
            latestFrame = frame;
            latestFrameAtMs = System.currentTimeMillis();
            if (old != null && old != frame) {
                try { old.recycle(); } catch (Throwable ignored) {}
            }
        } catch (Throwable t) {
            diag("screen seeing: a frame could not be read: "
                + t.getClass().getSimpleName());
        } finally {
            if (image != null) {
                try { image.close(); } catch (Throwable ignored) {}
            }
        }
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }
}
