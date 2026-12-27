package net.itak.phoneagent;

import android.app.Presentation;
import android.content.Context;
import android.graphics.PixelFormat;
import android.hardware.display.DisplayManager;
import android.hardware.display.VirtualDisplay;
import android.media.ImageReader;
import android.os.Handler;
import android.os.HandlerThread;
import android.view.ViewGroup;
import android.webkit.WebView;
import android.widget.FrameLayout;

/**
 * Gives the background browser a real window that nobody
 * sees: a Presentation on a private virtual display owned
 * by the app. A WebView with no window draws nothing, so a
 * screenshot of it comes out blank. In this window it
 * renders, runs animations and reports itself visible like
 * a shown page does, whether or not the app is on screen.
 *
 * Ported from the original's OffscreenBrowserHost.kt
 * (KG20). Main thread only.
 */
final class OffscreenBrowserHost {

    private final Context appContext;
    private HandlerThread frames;
    private ImageReader reader;
    private VirtualDisplay display;
    private Presentation presentation;
    private FrameLayout container;

    OffscreenBrowserHost(Context appContext) {
        this.appContext = appContext;
    }

    /** Puts the view in the offscreen window. False when
     *  the window could not be made. */
    boolean host(WebView view) {
        FrameLayout root = ensureWindow();
        if (root == null) return false;
        if (view.getParent() == root) return true;
        if (view.getParent() instanceof ViewGroup) {
            ((ViewGroup) view.getParent()).removeView(view);
        }
        root.removeAllViews();
        root.addView(view, new FrameLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.MATCH_PARENT));
        return true;
    }

    /** Takes the view out of the offscreen window. */
    void release(WebView view) {
        if (container != null && view.getParent() == container) {
            container.removeView(view);
        }
    }

    void close() {
        try { if (container != null) container.removeAllViews(); } catch (Throwable ignored) {}
        try { if (presentation != null) presentation.dismiss(); } catch (Throwable ignored) {}
        try { if (display != null) display.release(); } catch (Throwable ignored) {}
        try { if (reader != null) reader.close(); } catch (Throwable ignored) {}
        try { if (frames != null) frames.quitSafely(); } catch (Throwable ignored) {}
        presentation = null;
        display = null;
        reader = null;
        container = null;
        frames = null;
    }

    private FrameLayout ensureWindow() {
        if (container != null && presentation != null && presentation.isShowing()) {
            return container;
        }
        close();
        try {
            android.util.DisplayMetrics metrics = appContext.getResources().getDisplayMetrics();
            int width = Math.max(1, Math.min(metrics.widthPixels, metrics.heightPixels));
            int height = Math.max(1, Math.max(metrics.widthPixels, metrics.heightPixels));
            HandlerThread thread = new HandlerThread("alpha83-offscreen-browser");
            thread.start();
            frames = thread;
            // Frames are only needed so the window keeps
            // drawing; drop each one.
            ImageReader imageReader = ImageReader.newInstance(
                width, height, PixelFormat.RGBA_8888, 2);
            imageReader.setOnImageAvailableListener(r -> {
                try {
                    android.media.Image image = r.acquireLatestImage();
                    if (image != null) image.close();
                } catch (Throwable ignored) {}
            }, new Handler(thread.getLooper()));
            reader = imageReader;
            DisplayManager manager =
                (DisplayManager) appContext.getSystemService(Context.DISPLAY_SERVICE);
            VirtualDisplay virtual = manager.createVirtualDisplay(
                "alpha83-browser", width, height, metrics.densityDpi,
                imageReader.getSurface(), 0);
            if (virtual == null) throw new IllegalStateException("No virtual display");
            display = virtual;
            FrameLayout root = new FrameLayout(appContext);
            Presentation window = new Presentation(appContext, virtual.getDisplay());
            window.setContentView(root);
            window.setCancelable(false);
            window.show();
            presentation = window;
            container = root;
            return root;
        } catch (Throwable t) {
            close();
            return null;
        }
    }
}
