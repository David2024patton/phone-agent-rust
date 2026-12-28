package net.itak.phoneagent;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.GestureDescription;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.graphics.Path;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.view.KeyEvent;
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
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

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

    /** The package of the app in front, or "" when not known.
     *  0.36.63: a live read of the active window root comes
     *  first. The cached value only changes when a window
     *  event is delivered to this process's main thread, and
     *  the thread that asks for the foreground (an approval
     *  answer running a tool) can be the very thread those
     *  events are waiting on, so a cache-only read verified
     *  nothing after a real app launch: the launched app was
     *  in front while the cache still named this app. The
     *  live read asks the system for the current root, so
     *  the answer is the real foreground at read time; the
     *  cache remains the fallback when no root is readable. */
    public String foregroundPackage() {
        try {
            AccessibilityNodeInfo root = getRootInActiveWindow();
            if (root != null && root.getPackageName() != null) {
                String pkg = root.getPackageName().toString();
                if (!pkg.isEmpty()) {
                    lastForegroundPackage = pkg;
                    return pkg;
                }
            }
        } catch (Throwable ignored) {}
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

    // ---- Hands: gestures, node actions, system buttons ------
    //
    // Phase 8 part two: the service performs, the Rust core
    // (pa-actions) decides. Nothing in this section carries
    // policy: no package checks, no approvals, no masking.
    // Callers in ActionTools route between this surface (the
    // main display) and the capsule roads.

    /** pressAt result codes: which road the press took, so the
     *  caller's reply can name it truthfully. */
    public static final int PRESS_FAILED = 0;
    public static final int PRESS_VIA_NODE = 1;
    public static final int PRESS_VIA_GESTURE = 2;

    /** How long a dispatched gesture waits for its result
     *  callback. An Android wait bound, not a policy setting. */
    private static final long GESTURE_WAIT_MS = 3000L;

    /** How far a re-found node's bounds may drift from the
     *  target bounds, per edge, on the fallback match. */
    private static final int BOUNDS_DRIFT_PX = 48;

    /** How long the volume down key must be held, while the
     *  hands are armed, to count as the emergency stop. */
    private static final long STOP_HOLD_MS = 600L;

    /**
     * A node a press or a text set aims at, carried in the
     * shape the snapshot produced: the package, the bounds
     * [left, top, right, bottom], the text and description,
     * and the press kind ("click" or "long_click"). The node
     * itself is never carried across a call; it is re-found
     * on the live tree at perform time.
     */
    public static final class NodePressTarget {
        public String packageName;
        public int[] bounds;
        public String text;
        public String desc;
        public String kind;
    }

    /** A found node plus whether this walk obtained it via
     *  getChild (and so owns its recycle below API 34). */
    private static class FoundNode {
        AccessibilityNodeInfo node;
        boolean owned;
    }

    /**
     * Presses at (x, y). With a target, the node is re-found
     * first and clicked or long clicked in place; only when
     * no node matches, or the node action fails, does the
     * press fall back to a raw gesture of durationMs at the
     * point. Returns PRESS_VIA_NODE, PRESS_VIA_GESTURE, or
     * PRESS_FAILED.
     */
    public int pressAt(int x, int y, long durationMs,
                       NodePressTarget target) {
        if (target != null && pressNode(target)) {
            return PRESS_VIA_NODE;
        }
        Path path = new Path();
        path.moveTo(x, y);
        GestureDescription gesture = new GestureDescription.Builder()
            .addStroke(new GestureDescription.StrokeDescription(
                path, 0, Math.max(1L, durationMs)))
            .build();
        return dispatchGestureSync(gesture)
            ? PRESS_VIA_GESTURE : PRESS_FAILED;
    }

    /** Re-finds the target node and performs its click or
     *  long click. False when the node is gone or the action
     *  refuses. */
    public boolean pressNode(NodePressTarget target) {
        if (target == null) return false;
        FoundNode found = findNode(target);
        if (found == null) return false;
        int action = "long_click".equals(target.kind)
            ? AccessibilityNodeInfo.ACTION_LONG_CLICK
            : AccessibilityNodeInfo.ACTION_CLICK;
        boolean ok = false;
        try {
            ok = found.node.performAction(action);
        } catch (Throwable ignored) {}
        recycleFound(found);
        return ok;
    }

    /** Dispatches one stroke through every point in order,
     *  over durationMs, and reports the gesture result. */
    public boolean strokePath(int[][] points, long durationMs) {
        if (points == null || points.length == 0) return false;
        Path path = new Path();
        try {
            path.moveTo(points[0][0], points[0][1]);
            for (int i = 1; i < points.length; i++) {
                path.lineTo(points[i][0], points[i][1]);
            }
        } catch (Throwable t) {
            return false;
        }
        GestureDescription gesture = new GestureDescription.Builder()
            .addStroke(new GestureDescription.StrokeDescription(
                path, 0, Math.max(1L, durationMs)))
            .build();
        return dispatchGestureSync(gesture);
    }

    /**
     * Sets text on a node. With a target, the node is
     * re-found and set in place. Without one, the focused
     * editable node takes the text. False when nothing
     * suitable exists or the action refuses.
     */
    public boolean setTextOn(NodePressTarget target, String text) {
        if (text == null) text = "";
        if (target != null) {
            FoundNode found = findNode(target);
            if (found == null) return false;
            boolean ok = setTextOnNode(found.node, text);
            recycleFound(found);
            return ok;
        }
        List<AccessibilityNodeInfo> roots = allRoots();
        for (AccessibilityNodeInfo root : roots) {
            AccessibilityNodeInfo focused = null;
            try {
                focused = root.findFocus(
                    AccessibilityNodeInfo.FOCUS_INPUT);
            } catch (Throwable ignored) {}
            if (focused == null) continue;
            boolean suitable = false;
            try {
                suitable = focused.isEditable();
            } catch (Throwable ignored) {}
            if (suitable) {
                boolean ok = setTextOnNode(focused, text);
                if (Build.VERSION.SDK_INT < 34) {
                    try { focused.recycle(); }
                    catch (Throwable ignored) {}
                }
                return ok;
            }
            if (Build.VERSION.SDK_INT < 34) {
                try { focused.recycle(); } catch (Throwable ignored) {}
            }
        }
        return false;
    }

    private boolean setTextOnNode(AccessibilityNodeInfo node,
                                  String text) {
        try {
            Bundle args = new Bundle();
            args.putCharSequence(
                AccessibilityNodeInfo
                    .ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text);
            return node.performAction(
                AccessibilityNodeInfo.ACTION_SET_TEXT, args);
        } catch (Throwable t) {
            return false;
        }
    }

    /** Performs one of the system buttons: back, home,
     *  recents, notifications. False for any other name or
     *  when the platform refuses. */
    public boolean globalAction(String button) {
        if (button == null) return false;
        int action;
        if ("back".equals(button)) {
            action = GLOBAL_ACTION_BACK;
        } else if ("home".equals(button)) {
            action = GLOBAL_ACTION_HOME;
        } else if ("recents".equals(button)) {
            action = GLOBAL_ACTION_RECENTS;
        } else if ("notifications".equals(button)) {
            action = GLOBAL_ACTION_NOTIFICATIONS;
        } else {
            return false;
        }
        try {
            return performGlobalAction(action);
        } catch (Throwable t) {
            return false;
        }
    }

    /** Dispatches a gesture and waits for its result callback
     *  (completed or cancelled) up to GESTURE_WAIT_MS. True
     *  only when the gesture ran to completion. */
    private boolean dispatchGestureSync(GestureDescription gesture) {
        final CountDownLatch latch = new CountDownLatch(1);
        final AtomicBoolean completed = new AtomicBoolean(false);
        boolean sent;
        try {
            sent = dispatchGesture(gesture,
                new GestureResultCallback() {
                    @Override
                    public void onCompleted(
                            GestureDescription description) {
                        completed.set(true);
                        latch.countDown();
                    }
                    @Override
                    public void onCancelled(
                            GestureDescription description) {
                        latch.countDown();
                    }
                }, null);
        } catch (Throwable t) {
            return false;
        }
        if (!sent) return false;
        try {
            latch.await(GESTURE_WAIT_MS, TimeUnit.MILLISECONDS);
        } catch (InterruptedException e) {
            return false;
        }
        return completed.get();
    }

    /** Re-finds a target node across every window. The first
     *  pass demands the exact package, text, description, and
     *  bounds the snapshot recorded; the second pass keeps
     *  the package, text, and description and lets every
     *  bounds edge drift by up to BOUNDS_DRIFT_PX. */
    private FoundNode findNode(NodePressTarget target) {
        List<AccessibilityNodeInfo> roots = windowRoots();
        boolean[] passes = new boolean[]{true, false};
        for (int p = 0; p < passes.length; p++) {
            for (AccessibilityNodeInfo root : roots) {
                FoundNode found = searchNode(root, target,
                    passes[p], false);
                if (found != null) return found;
            }
        }
        return null;
    }

    private FoundNode searchNode(AccessibilityNodeInfo node,
                                 NodePressTarget target,
                                 boolean exact, boolean owned) {
        if (node == null) return null;
        if (matchesTarget(node, target, exact)) {
            FoundNode found = new FoundNode();
            found.node = node;
            found.owned = owned;
            return found;
        }
        int childCount = 0;
        try {
            childCount = node.getChildCount();
        } catch (Throwable ignored) {}
        for (int i = 0; i < childCount; i++) {
            AccessibilityNodeInfo child = null;
            try {
                child = node.getChild(i);
            } catch (Throwable ignored) {}
            if (child == null) continue;
            FoundNode found = searchNode(child, target, exact, true);
            if (found != null) return found;
            if (Build.VERSION.SDK_INT < 34) {
                try { child.recycle(); } catch (Throwable ignored) {}
            }
        }
        return null;
    }

    private boolean matchesTarget(AccessibilityNodeInfo node,
                                  NodePressTarget target,
                                  boolean exact) {
        if (target == null || target.bounds == null
                || target.bounds.length < 4) {
            return false;
        }
        String pkg = "";
        if (node.getPackageName() != null) {
            pkg = node.getPackageName().toString();
        }
        if (!pkg.equals(target.packageName == null
                ? "" : target.packageName)) {
            return false;
        }
        // Password text is blanked here exactly as the
        // snapshot blanks it, so a target built from a
        // snapshot still matches its node.
        CharSequence rawText = node.isPassword() ? null : node.getText();
        String text = rawText == null ? "" : rawText.toString();
        if (!text.equals(target.text == null ? "" : target.text)) {
            return false;
        }
        CharSequence rawDesc = node.getContentDescription();
        String desc = rawDesc == null ? "" : rawDesc.toString();
        if (!desc.equals(target.desc == null ? "" : target.desc)) {
            return false;
        }
        Rect bounds = new Rect();
        node.getBoundsInScreen(bounds);
        if (exact) {
            return bounds.left == target.bounds[0]
                && bounds.top == target.bounds[1]
                && bounds.right == target.bounds[2]
                && bounds.bottom == target.bounds[3];
        }
        return Math.abs(bounds.left - target.bounds[0]) <= BOUNDS_DRIFT_PX
            && Math.abs(bounds.top - target.bounds[1]) <= BOUNDS_DRIFT_PX
            && Math.abs(bounds.right - target.bounds[2]) <= BOUNDS_DRIFT_PX
            && Math.abs(bounds.bottom - target.bounds[3])
                <= BOUNDS_DRIFT_PX;
    }

    /** The root of every window the platform reports. */
    private List<AccessibilityNodeInfo> windowRoots() {
        List<AccessibilityNodeInfo> roots =
            new ArrayList<AccessibilityNodeInfo>();
        List<AccessibilityWindowInfo> windows = null;
        try {
            windows = getWindows();
        } catch (Throwable ignored) {}
        if (windows == null) return roots;
        for (AccessibilityWindowInfo window : windows) {
            try {
                AccessibilityNodeInfo root = window.getRoot();
                if (root != null) roots.add(root);
            } catch (Throwable ignored) {}
        }
        return roots;
    }

    /** The active window's root first, then every window's
     *  root, for searches (like the focus search) that are
     *  not defined over windows alone. */
    private List<AccessibilityNodeInfo> allRoots() {
        List<AccessibilityNodeInfo> roots =
            new ArrayList<AccessibilityNodeInfo>();
        try {
            AccessibilityNodeInfo active = getRootInActiveWindow();
            if (active != null) roots.add(active);
        } catch (Throwable ignored) {}
        roots.addAll(windowRoots());
        return roots;
    }

    private void recycleFound(FoundNode found) {
        if (found != null && found.owned
                && Build.VERSION.SDK_INT < 34) {
            try { found.node.recycle(); } catch (Throwable ignored) {}
        }
    }

    // ---- Key event emergency stop ---------------------------
    //
    // While the hands are armed and the emergency stop is
    // switched on in the core's actions config, the volume
    // down key belongs to the stop: both events of a press
    // are consumed, and a hold of at least STOP_HOLD_MS fires
    // the stop on release. Every other key event, and every
    // volume press while the hands are not armed or the stop
    // is switched off, passes through untouched.

    private long volumeDownAtMs = -1L;

    @Override
    protected boolean onKeyEvent(KeyEvent event) {
        try {
            if (event != null
                    && event.getKeyCode()
                        == KeyEvent.KEYCODE_VOLUME_DOWN
                    && HandsControl.isArmed()
                    && HandsControl.isStopEnabled(
                        getApplicationContext())) {
                if (event.getAction() == KeyEvent.ACTION_DOWN) {
                    if (event.getRepeatCount() == 0) {
                        volumeDownAtMs = System.currentTimeMillis();
                    }
                    return true;
                }
                if (event.getAction() == KeyEvent.ACTION_UP) {
                    long held = volumeDownAtMs > 0
                        ? System.currentTimeMillis() - volumeDownAtMs
                        : 0L;
                    volumeDownAtMs = -1L;
                    if (held >= STOP_HOLD_MS) {
                        HandsControl.stopNow(getApplicationContext(),
                            "volume key");
                    }
                    return true;
                }
            }
        } catch (Throwable ignored) {
            // A key handling failure must never swallow the key.
        }
        return super.onKeyEvent(event);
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
