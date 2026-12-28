package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.BatteryManager;
import android.view.KeyEvent;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The action tools behind ToolHost (Phase 8 part two): the
 * hands. The Rust core (pa-actions) decides whether a press,
 * stroke, text set, launch, or system button may happen;
 * these handlers only perform it and report what road it
 * took. Every entry returns the tool reply JSON string in
 * ToolHost's shape ({ok, text, ...}) and never throws:
 * failures are ok=false with a plain sentence.
 *
 * Two surfaces. On the main display the accessibility
 * service performs: node actions where a node target is
 * given, raw gestures otherwise. On the capsule (the second
 * screen a VirtualDisplaySession owns), node actions still
 * reach through accessibility, since they act on nodes
 * rather than pixels, but a raw touch has to ride the
 * Shizuku input road; when that road is not ready the tool
 * says so plainly instead of touching the wrong screen.
 *
 * No typed text, target text, or package names ever go to
 * the diagnostic channel from here; the only package named
 * in a reply is the one a launch was asked to open, in the
 * launch failure sentences the contract names.
 */
public final class ActionTools {

    /** At or above this duration a capsule press counts as a
     *  long press and rides a zero distance swipe, since the
     *  Shizuku road's named statics carry a tap and a swipe
     *  but no long press of their own. */
    private static final long LONG_PRESS_MS = 500L;

    private ActionTools() {}

    // ---- Press -------------------------------------------------

    public static String press(Context ctx, JSONObject args) {
        try {
            if (args == null) args = new JSONObject();
            int x = args.optInt("x", 0);
            int y = args.optInt("y", 0);
            long durationMs = args.optLong("duration_ms", 0L);
            long settleMs = args.optLong("settle_ms", 0L);
            PerceptionService.NodePressTarget target =
                parseTarget(args.optJSONObject("node"));
            int displayId = activeDisplayId();
            if (displayId >= 0) {
                if (target != null) {
                    PerceptionService service =
                        PerceptionService.instance();
                    if (service == null) {
                        return ToolHost.fail(PerceptionTools.EYES_OFF);
                    }
                    if (service.pressNode(target)) {
                        return okVia("node",
                            "The press landed on the named item.");
                    }
                    // The node is gone: the press would need
                    // the raw touch road on the capsule.
                }
                if (!shizukuReady()) {
                    return ToolHost.fail(
                        "That tap needs a plain touch on the "
                        + "second screen, and the touch road "
                        + "(privilege bridge) is not ready.");
                }
                boolean sent = durationMs >= LONG_PRESS_MS
                    ? PrivilegedControl.inputSwipe(displayId, x, y, x, y,
                        durationMs)
                    : PrivilegedControl.inputTap(displayId, x, y);
                if (!sent) {
                    return ToolHost.fail(
                        "The press did not go through on the "
                        + "second screen.");
                }
                return okVia("privileged_input",
                    "The press landed on the second screen.");
            }
            PerceptionService service = PerceptionService.instance();
            if (service == null) {
                return ToolHost.fail(PerceptionTools.EYES_OFF);
            }
            int code = service.pressAt(x, y, durationMs, target);
            if (code == PerceptionService.PRESS_VIA_NODE) {
                return okVia("node",
                    "The press landed on the named item.");
            }
            if (code == PerceptionService.PRESS_VIA_GESTURE) {
                return okVia("gesture", "The press landed.");
            }
            return ToolHost.fail("The press did not go through.");
        } catch (Throwable t) {
            return ToolHost.fail("The press did not go through.");
        }
    }

    // ---- Stroke --------------------------------------------------

    public static String stroke(Context ctx, JSONObject args) {
        try {
            if (args == null) args = new JSONObject();
            long durationMs = args.optLong("duration_ms", 0L);
            long settleMs = args.optLong("settle_ms", 0L);
            int[][] points = parsePoints(args.optJSONArray("points"));
            if (points == null || points.length == 0) {
                return ToolHost.fail(
                    "No path was given for the stroke.");
            }
            int displayId = activeDisplayId();
            if (displayId >= 0) {
                if (!shizukuReady()) {
                    return ToolHost.fail(
                        "That stroke needs a plain touch on the "
                        + "second screen, and the touch road "
                        + "(privilege bridge) is not ready.");
                }
                int[] first = points[0];
                int[] last = points[points.length - 1];
                if (!PrivilegedControl.inputSwipe(displayId,
                        first[0], first[1], last[0], last[1],
                        durationMs)) {
                    return ToolHost.fail(
                        "The stroke did not go through on the "
                        + "second screen.");
                }
                return okVia("privileged_input",
                    "The stroke landed on the second screen.");
            }
            PerceptionService service = PerceptionService.instance();
            if (service == null) {
                return ToolHost.fail(PerceptionTools.EYES_OFF);
            }
            if (!service.strokePath(points, durationMs)) {
                return ToolHost.fail("The stroke did not go through.");
            }
            return okVia("gesture", "The stroke landed.");
        } catch (Throwable t) {
            return ToolHost.fail("The stroke did not go through.");
        }
    }

    // ---- Set text --------------------------------------------------

    public static String setText(Context ctx, JSONObject args) {
        try {
            if (args == null) args = new JSONObject();
            String text = args.optString("text", "");
            PerceptionService.NodePressTarget target =
                parseTarget(args.optJSONObject("node"));
            PerceptionService service = PerceptionService.instance();
            if (service == null) {
                return ToolHost.fail(PerceptionTools.EYES_OFF);
            }
            if (service.setTextOn(target, text)) {
                try {
                    JSONObject o = new JSONObject();
                    o.put("ok", true);
                    o.put("text", "The text was typed.");
                    return o.toString();
                } catch (Throwable t) {
                    return ToolHost.fail("The text was not typed.");
                }
            }
            if (target != null) {
                return ToolHost.fail(
                    "The field could not be found on the screen "
                    + "anymore, so nothing was typed.");
            }
            return ToolHost.fail(
                "No text field is focused right now, so nothing "
                + "was typed.");
        } catch (Throwable t) {
            return ToolHost.fail("The text was not typed.");
        }
    }

    // ---- Launch ----------------------------------------------------

    public static String launch(Context ctx, JSONObject args) {
        try {
            if (args == null) args = new JSONObject();
            String pkg = args.optString("package", "");
            long settleMs = args.optLong("settle_ms", 0L);
            if (pkg == null || pkg.isEmpty()) {
                return ToolHost.fail(
                    "No app package was named to open.");
            }
            Intent launchIntent = null;
            try {
                launchIntent = ctx.getPackageManager()
                    .getLaunchIntentForPackage(pkg);
            } catch (Throwable ignored) {}
            if (launchIntent == null) {
                return ToolHost.fail("The app " + pkg
                    + " is not installed on this phone.");
            }
            if (activeDisplayId() >= 0) {
                if (!VirtualDisplaySession.launchOnDisplay(ctx, pkg)) {
                    return ToolHost.fail("The app " + pkg
                        + " could not be opened.");
                }
                return ToolHost.ok("Opening " + pkg + " was requested.");
            }
            try {
                launchIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                ctx.startActivity(launchIntent);
            } catch (Throwable t) {
                return ToolHost.fail("The app " + pkg
                    + " could not be opened.");
            }
            return ToolHost.ok("Opening " + pkg + " was requested.");
        } catch (Throwable t) {
            return ToolHost.fail("The app could not be opened.");
        }
    }

    // ---- System buttons ----------------------------------------------

    public static String global(Context ctx, JSONObject args) {
        try {
            if (args == null) args = new JSONObject();
            String button = args.optString("button", "");
            boolean known = "back".equals(button)
                || "home".equals(button)
                || "recents".equals(button)
                || "notifications".equals(button);
            if (!known) {
                return ToolHost.fail(
                    "That is not one of the buttons the hands "
                    + "can press.");
            }
            int displayId = activeDisplayId();
            if (displayId >= 0) {
                if ("recents".equals(button)
                        || "notifications".equals(button)) {
                    return ToolHost.fail(
                        "That button works on the main screen only.");
                }
                if (!shizukuReady()) {
                    return ToolHost.fail(
                        "That button needs the touch road "
                        + "(privilege bridge) on the second screen, and "
                        + "it is not ready.");
                }
                int key = "back".equals(button)
                    ? KeyEvent.KEYCODE_BACK : KeyEvent.KEYCODE_HOME;
                if (!PrivilegedControl.inputKey(displayId, key)) {
                    return ToolHost.fail(
                        "That button press did not go through "
                        + "on the second screen.");
                }
                return ToolHost.ok("Pressed the " + button
                    + " button.");
            }
            PerceptionService service = PerceptionService.instance();
            if (service == null) {
                return ToolHost.fail(PerceptionTools.EYES_OFF);
            }
            if (!service.globalAction(button)) {
                return ToolHost.fail(
                    "That button press did not go through.");
            }
            return ToolHost.ok("Pressed the " + button + " button.");
        } catch (Throwable t) {
            return ToolHost.fail(
                "That button press did not go through.");
        }
    }

    // ---- Device status ------------------------------------------------

    /** The device_status tool handler; the same JSON the
     *  settings screen reads through deviceStatusJson. */
    public static String deviceStatus(Context ctx) {
        return deviceStatusJson(ctx);
    }

    /** The no context entry the hands settings screen calls:
     *  the current activity stands in as the context. */
    public static String deviceStatusJson() {
        Activity activity = CurrentActivity.get();
        if (activity == null) {
            return ToolHost.fail(
                "The device status could not be read just now.");
        }
        return deviceStatusJson(activity.getApplicationContext());
    }

    /**
     * Reads the battery through the sticky battery intent:
     * battery_percent only when the level and scale are both
     * known (a missing or negative value reads as null in
     * the core), charging, and battery_temp_tenths only when
     * the temperature extra is present and above zero.
     */
    public static String deviceStatusJson(Context ctx) {
        try {
            JSONObject o = new JSONObject();
            o.put("ok", true);
            String text = "Device status read.";
            Intent battery = null;
            try {
                battery = ctx.registerReceiver(null,
                    new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
            } catch (Throwable ignored) {}
            if (battery != null) {
                int level = battery.getIntExtra(
                    BatteryManager.EXTRA_LEVEL, -1);
                int scale = battery.getIntExtra(
                    BatteryManager.EXTRA_SCALE, -1);
                if (level >= 0 && scale > 0) {
                    int percent = Math.round(
                        level * 100f / (float) scale);
                    o.put("battery_percent", percent);
                    text = "Battery at " + percent + " percent.";
                }
                int status = battery.getIntExtra(
                    BatteryManager.EXTRA_STATUS, -1);
                boolean charging =
                    status == BatteryManager.BATTERY_STATUS_CHARGING
                    || status == BatteryManager.BATTERY_STATUS_FULL;
                o.put("charging", charging);
                if (charging) {
                    text = text + " The battery is charging.";
                }
                if (battery.hasExtra(BatteryManager.EXTRA_TEMPERATURE)) {
                    int tenths = battery.getIntExtra(
                        BatteryManager.EXTRA_TEMPERATURE, 0);
                    if (tenths > 0) {
                        o.put("battery_temp_tenths", tenths);
                        // The same value under the name the
                        // hands settings screen reads.
                        o.put("battery_temp_tenths_c", tenths);
                    }
                }
            }
            o.put("text", text);
            return o.toString();
        } catch (Throwable t) {
            return ToolHost.fail(
                "The device status could not be read just now.");
        }
    }

    // ---- Active surface -------------------------------------------------

    public static String activeSurface(Context ctx) {
        try {
            int displayId = activeDisplayId();
            boolean capsule = displayId >= 0;
            JSONObject o = new JSONObject();
            o.put("ok", true);
            o.put("kind", capsule ? "capsule" : "main");
            o.put("display_id", displayId);
            o.put("shizuku_ready", shizukuReady());
            o.put("text", capsule
                ? "The hands are working on the second screen."
                : "The hands are working on the main screen.");
            return o.toString();
        } catch (Throwable t) {
            return ToolHost.fail(
                "The active surface could not be read just now.");
        }
    }

    // ---- Shared helpers ---------------------------------------------------

    /** The capsule's display id, or -1 when no session is
     *  active or the session class cannot answer. */
    private static int activeDisplayId() {
        try {
            return VirtualDisplaySession.activeDisplayId();
        } catch (Throwable t) {
            return -1;
        }
    }

    private static boolean shizukuReady() {
        try {
            return PrivilegedControl.isReady();
        } catch (Throwable t) {
            return false;
        }
    }

    private static PerceptionService.NodePressTarget parseTarget(
            JSONObject node) {
        if (node == null) return null;
        PerceptionService.NodePressTarget target =
            new PerceptionService.NodePressTarget();
        target.packageName = node.optString("package", "");
        target.text = node.optString("text", "");
        target.desc = node.optString("desc", "");
        target.kind = node.optString("kind", "click");
        JSONArray bounds = node.optJSONArray("bounds");
        if (bounds != null && bounds.length() >= 4) {
            target.bounds = new int[]{
                bounds.optInt(0), bounds.optInt(1),
                bounds.optInt(2), bounds.optInt(3)};
        }
        return target;
    }

    private static int[][] parsePoints(JSONArray array) {
        if (array == null) return null;
        int[][] points = new int[array.length()][];
        for (int i = 0; i < array.length(); i++) {
            JSONArray pair = array.optJSONArray(i);
            if (pair == null || pair.length() < 2) return null;
            points[i] = new int[]{pair.optInt(0), pair.optInt(1)};
        }
        return points;
    }

    // There is deliberately no settle wait in this class.
    // The host performs on the main thread, and sleeping
    // here would block the very thread that has to deliver
    // the tap and repaint the screen, so the core waits
    // out the settle on its own thread after the perform
    // returns, and the verify read that follows sees the
    // settled screen.

    private static String okVia(String via, String text) {
        try {
            JSONObject o = new JSONObject();
            o.put("ok", true);
            o.put("via", via);
            o.put("text", text);
            return o.toString();
        } catch (Throwable t) {
            return ToolHost.fail("The action did not go through.");
        }
    }
}
