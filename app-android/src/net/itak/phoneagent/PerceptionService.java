package net.itak.phoneagent;

import android.accessibilityservice.AccessibilityService;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.graphics.Rect;
import android.os.Build;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityWindowInfo;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * AlphaAide's eyes: the accessibility service that reads the
 * screen as a tree of nodes (Phase 8). The service holds no
 * policy: which packages are masked and how large a snapshot
 * may grow both come from the Rust core through
 * Core.nativePerceptionMasked and
 * Core.nativePerceptionConfigJson, and the core re-masks a
 * snapshot before anything reaches a model. What lives here is
 * only the platform work: tracking the foreground app and
 * walking the window and node trees into the snapshot JSON
 * shape the host protocol names.
 *
 * Masked packages are blanked before the walk: a masked window
 * enters the snapshot with root null, so its text never enters
 * the JSON at all. Password node text is likewise blanked
 * before it is written.
 */
public class PerceptionService extends AccessibilityService {

    /** Literal fallbacks used ONLY when the core's perception
     *  config cannot be read at all; the live caps come from
     *  nativePerceptionConfigJson on every snapshot build. */
    private static final int FALLBACK_MAX_NODES = 400;
    private static final int FALLBACK_MAX_DEPTH = 12;

    private static volatile PerceptionService instance;

    private String lastForegroundPackage = "";
    private final Map<String, String> labelCache =
        new HashMap<String, String>();
    private final Map<String, Boolean> maskedCache =
        new HashMap<String, Boolean>();

    /** The connected service, or null when the eyes are off. */
    public static PerceptionService instance() {
        return instance;
    }

    /** True while the service is connected. The settings
     *  surface also checks the system enabled-services list;
     *  the service being connected is the truth here. */
    public static boolean isEnabled() {
        return instance != null;
    }

    @Override
    public void onServiceConnected() {
        super.onServiceConnected();
        labelCache.clear();
        maskedCache.clear();
        instance = this;
        diag("perception: the screen reading service connected.");
    }

    @Override
    public void onDestroy() {
        if (instance == this) instance = null;
        diag("perception: the screen reading service disconnected.");
        super.onDestroy();
    }

    @Override
    public void onInterrupt() {
        // Nothing to interrupt: the service only reads on
        // demand and tracks the foreground app.
    }

    @Override
    public void onAccessibilityEvent(AccessibilityEvent event) {
        if (event == null) return;
        int type = event.getEventType();
        if (type != AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED
                && type != AccessibilityEvent.TYPE_WINDOWS_CHANGED) {
            return;
        }
        String pkg = null;
        CharSequence fromEvent = event.getPackageName();
        if (fromEvent != null && fromEvent.length() > 0) {
            pkg = fromEvent.toString();
        }
        if (pkg == null) {
            try {
                AccessibilityNodeInfo root = getRootInActiveWindow();
                if (root != null && root.getPackageName() != null) {
                    pkg = root.getPackageName().toString();
                }
            } catch (Throwable ignored) {}
        }
        if (pkg != null && !pkg.isEmpty()) {
            lastForegroundPackage = pkg;
        }
    }

    /** The package of the app in front, or "" when not known. */
    public String foregroundPackage() {
        return lastForegroundPackage == null ? "" : lastForegroundPackage;
    }

    /** The human label for the foreground app, cached per
     *  package; falls back to the package name itself when the
     *  label cannot be read. */
    public String foregroundLabel() {
        String pkg = foregroundPackage();
        if (pkg.isEmpty()) return "";
        return labelFor(pkg);
    }

    private String labelFor(String pkg) {
        String cached = labelCache.get(pkg);
        if (cached != null) return cached;
        String label = pkg;
        try {
            PackageManager pm = getPackageManager();
            ApplicationInfo info = pm.getApplicationInfo(pkg, 0);
            CharSequence text = pm.getApplicationLabel(info);
            if (text != null && text.length() > 0) {
                label = text.toString();
            }
        } catch (Throwable ignored) {
            // The package name stands in for the label.
        }
        labelCache.put(pkg, label);
        return label;
    }

    // ---- Snapshot ---------------------------------------------

    /** Mutable counters shared down one node walk. */
    private static class WalkState {
        int count;
        final int maxNodes;
        final int maxDepth;
        WalkState(int maxNodes, int maxDepth) {
            this.maxNodes = maxNodes;
            this.maxDepth = maxDepth;
        }
    }

    /**
     * Builds the snapshot JSON string in the host protocol
     * shape, or null when the build fails outright.
     */
    public String buildSnapshotJson() {
        try {
            int[] caps = readCaps();
            WalkState state = new WalkState(caps[0], caps[1]);

            AccessibilityNodeInfo activeRoot = null;
            try {
                activeRoot = getRootInActiveWindow();
            } catch (Throwable ignored) {}
            String activePkg = "";
            int activeWindowId = -1;
            if (activeRoot != null) {
                if (activeRoot.getPackageName() != null) {
                    activePkg = activeRoot.getPackageName().toString();
                }
                activeWindowId = activeRoot.getWindowId();
            }
            if (!activePkg.isEmpty()) {
                lastForegroundPackage = activePkg;
            }

            List<AccessibilityWindowInfo> windows = null;
            try {
                windows = getWindows();
            } catch (Throwable ignored) {}
            if (windows == null) {
                windows = new ArrayList<AccessibilityWindowInfo>();
            }

            // Order: foreground first, then by layer, highest
            // layer (closest to the user) first.
            final int fgWindowId = activeWindowId;
            List<AccessibilityWindowInfo> ordered =
                new ArrayList<AccessibilityWindowInfo>(windows);
            Collections.sort(ordered,
                new Comparator<AccessibilityWindowInfo>() {
                    @Override
                    public int compare(AccessibilityWindowInfo a,
                                       AccessibilityWindowInfo b) {
                        boolean aFg = a.getId() == fgWindowId;
                        boolean bFg = b.getId() == fgWindowId;
                        if (aFg != bFg) return aFg ? -1 : 1;
                        return Integer.compare(b.getLayer(), a.getLayer());
                    }
                });

            JSONArray windowArray = new JSONArray();
            for (AccessibilityWindowInfo window : ordered) {
                windowArray.put(buildWindow(window, activeRoot,
                    activePkg, state));
            }

            JSONObject snapshot = new JSONObject();
            snapshot.put("foreground_package", foregroundPackage());
            snapshot.put("windows", windowArray);
            diag("perception: snapshot built with "
                + windowArray.length() + " windows and "
                + state.count + " nodes.");
            return snapshot.toString();
        } catch (Throwable t) {
            diag("perception: the snapshot build failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    private JSONObject buildWindow(AccessibilityWindowInfo window,
                                   AccessibilityNodeInfo activeRoot,
                                   String activePkg,
                                   WalkState state) throws Exception {
        JSONObject out = new JSONObject();
        AccessibilityNodeInfo root = null;
        try {
            root = window.getRoot();
        } catch (Throwable ignored) {}
        String pkg = "";
        if (root != null && root.getPackageName() != null) {
            pkg = root.getPackageName().toString();
        }

        out.put("surface", surfaceFor(window, root, pkg, activeRoot,
            activePkg));

        // Masked pre-blank: a masked package's window enters
        // with root null and is never walked, so its text
        // never enters the JSON at all.
        if (!pkg.isEmpty() && isMasked(pkg)) {
            out.put("package", pkg);
            out.put("masked", true);
            out.put("root", JSONObject.NULL);
            return out;
        }

        out.put("package", pkg);
        out.put("masked", false);
        if (root == null) {
            out.put("root", JSONObject.NULL);
        } else {
            JSONObject node = buildNode(root, 0, state);
            out.put("root", node == null ? JSONObject.NULL : node);
        }
        return out;
    }

    /**
     * Maps one platform window onto the snapshot's small
     * surface vocabulary. The mapping stays inside what the
     * platform can actually tell apart:
     * - The window holding the active root is the foreground.
     * - A picture-in-picture application window is "pip" where
     *   the platform reports that mode (API 26+).
     * - Another application window that shares the screen with
     *   the foreground window instead of covering it is
     *   "split"; a full-screen one behind it is "other".
     * - Windows from com.android.systemui: TYPE_SYSTEM covers
     *   the status bar and the notification shade, and a
     *   systemui application window (recents/overview) is NOT
     *   reliably distinguishable from the shade through this
     *   API, so systemui windows map to "shade" either way.
     *   No finer precision is claimed than the platform gives.
     */
    private String surfaceFor(AccessibilityWindowInfo window,
                              AccessibilityNodeInfo root,
                              String pkg,
                              AccessibilityNodeInfo activeRoot,
                              String activePkg) {
        if ("com.android.systemui".equals(pkg)) {
            return "shade";
        }
        int type = window.getType();
        if (type == AccessibilityWindowInfo.TYPE_APPLICATION) {
            if (Build.VERSION.SDK_INT >= 26
                    && window.isInPictureInPictureMode()) {
                return "pip";
            }
            boolean holdsActive = false;
            if (root != null && activeRoot != null) {
                holdsActive =
                    root.getWindowId() == activeRoot.getWindowId();
            } else if (!activePkg.isEmpty()) {
                holdsActive = activePkg.equals(pkg) && window.isActive();
            }
            if (holdsActive) return "foreground";
            if (sharesScreen(window)) return "split";
            return "other";
        }
        return "other";
    }

    /** True when the window's bounds cover only part of the
     *  screen, which is how a split-screen pane presents. A
     *  full-screen window behind the foreground is not split. */
    private boolean sharesScreen(AccessibilityWindowInfo window) {
        try {
            Rect bounds = new Rect();
            window.getBoundsInScreen(bounds);
            if (bounds.isEmpty()) return false;
            int screenW = getResources().getDisplayMetrics().widthPixels;
            int screenH = getResources().getDisplayMetrics().heightPixels;
            return bounds.width() < screenW || bounds.height() < screenH;
        } catch (Throwable t) {
            return false;
        }
    }

    private JSONObject buildNode(AccessibilityNodeInfo node, int depth,
                                 WalkState state) throws Exception {
        if (node == null || state.count >= state.maxNodes) return null;
        state.count++;
        JSONObject out = new JSONObject();
        out.put("class", node.getClassName() == null
            ? "" : node.getClassName().toString());
        boolean password = node.isPassword();
        // Password text never enters the JSON at all.
        CharSequence text = password ? null : node.getText();
        out.put("text", text == null ? "" : text.toString());
        CharSequence desc = node.getContentDescription();
        out.put("desc", desc == null ? "" : desc.toString());
        Rect bounds = new Rect();
        node.getBoundsInScreen(bounds);
        JSONArray box = new JSONArray();
        box.put(bounds.left);
        box.put(bounds.top);
        box.put(bounds.right);
        box.put(bounds.bottom);
        out.put("bounds", box);
        out.put("visible", node.isVisibleToUser());
        out.put("clickable", node.isClickable());
        out.put("long_clickable", node.isLongClickable());
        out.put("scrollable", node.isScrollable());
        out.put("editable", node.isEditable());
        out.put("password", password);
        out.put("checkable", node.isCheckable());
        out.put("checked", node.isChecked());
        out.put("selected", node.isSelected());
        out.put("focused", node.isFocused());
        out.put("enabled", node.isEnabled());

        JSONArray children = new JSONArray();
        if (depth < state.maxDepth) {
            int childCount = node.getChildCount();
            for (int i = 0; i < childCount; i++) {
                if (state.count >= state.maxNodes) break;
                AccessibilityNodeInfo child = null;
                try {
                    child = node.getChild(i);
                } catch (Throwable ignored) {}
                if (child == null) continue;
                try {
                    JSONObject childJson = buildNode(child, depth + 1,
                        state);
                    if (childJson != null) children.put(childJson);
                } finally {
                    // getChild hands back a fresh instance that
                    // this walk owns. On API 34 recycle() is
                    // deprecated and a no-op, so it is only
                    // called below that level. The window root
                    // itself is never recycled here; only these
                    // obtained child copies are.
                    if (Build.VERSION.SDK_INT < 34) {
                        try { child.recycle(); } catch (Throwable ignored) {}
                    }
                }
            }
        }
        out.put("children", children);
        return out;
    }

    // ---- Core config and masking ------------------------------

    /** The masked verdict for a package, cached per package
     *  for the life of this connection. Any JNI failure reads
     *  as not masked: the Rust side re-masks the snapshot
     *  before the model sees it, so a missed verdict here is
     *  not the last line of defense. */
    private boolean isMasked(String pkg) {
        Boolean cached = maskedCache.get(pkg);
        if (cached != null) return cached.booleanValue();
        boolean masked = false;
        try {
            masked = Core.nativePerceptionMasked(pkg);
        } catch (Throwable ignored) {
            masked = false;
        }
        maskedCache.put(pkg, Boolean.valueOf(masked));
        return masked;
    }

    /** Reads max_nodes and max_depth from the core's
     *  perception config, fresh on every snapshot build. The
     *  literal fallbacks apply only when the config cannot be
     *  read at all, and that case is logged. */
    private int[] readCaps() {
        try {
            String json = Core.nativePerceptionConfigJson();
            if (json != null && !json.isEmpty()) {
                JSONObject o = new JSONObject(json);
                int nodes = o.optInt("max_nodes", 0);
                int depth = o.optInt("max_depth", 0);
                if (nodes > 0 && depth > 0) {
                    return new int[]{nodes, depth};
                }
            }
        } catch (Throwable ignored) {}
        diag("perception: the perception config could not be read; "
            + "using the fallback caps.");
        return new int[]{FALLBACK_MAX_NODES, FALLBACK_MAX_DEPTH};
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }
}
