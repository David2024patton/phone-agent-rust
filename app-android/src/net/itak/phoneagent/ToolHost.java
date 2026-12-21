package net.itak.phoneagent;

import android.Manifest;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.location.Location;
import android.location.LocationManager;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.provider.AlarmClock;
import android.provider.CalendarContract;

import org.json.JSONObject;

import java.text.SimpleDateFormat;
import java.util.Calendar;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

/**
 * The Java shell's tool execution side for the Phase 6 chat
 * tools (Lane F). The Rust core calls executeTool with a tool
 * name and a JSON arguments object; the work itself is Android
 * intent work, so it runs on the main thread and the answer
 * comes back as one JSON string:
 * {"ok": bool, "text": string}, plus the extra fields the
 * contract names for get_time (epoch_ms, offset_minutes, zone)
 * and for a get_location success (lat, lon, label).
 *
 * Every tool here is a draft or a read: the mail, messages, and
 * calendar tools open the matching app with the content filled
 * in and send nothing, and the alarm tool lets the clock app
 * show what was set. executeTool never throws across the JNI
 * boundary: every failure path returns ok=false with a plain
 * sentence. One instance is built and registered by
 * AgentRunner, which keeps it alive for the process.
 */
public class ToolHost {

    /** Fallback wait for the main-thread work when the core's
     *  tool settings cannot be read. The live value comes from
     *  nativeToolSettingsJson's tool_host_timeout_ms. */
    static final long DEFAULT_TIMEOUT_MS = 10000L;

    private final Context ctx;
    private final Handler main = new Handler(Looper.getMainLooper());

    public ToolHost(Context ctx) {
        this.ctx = ctx.getApplicationContext();
    }

    /**
     * The one entry the core calls (registered through
     * Core.nativeRegisterToolHost). Runs the tool on the main
     * thread, waiting at most the configured tool host timeout,
     * and returns the result JSON string.
     */
    public String executeTool(final String name, final String argsJson) {
        try {
            final JSONObject args = parseArgs(argsJson);
            if (Looper.myLooper() == Looper.getMainLooper()) {
                return runTool(name, args);
            }
            final AtomicReference<String> result = new AtomicReference<>();
            final CountDownLatch latch = new CountDownLatch(1);
            main.post(new Runnable() {
                @Override public void run() {
                    try {
                        result.set(runTool(name, args));
                    } catch (Throwable t) {
                        result.set(fail("The tool could not run: "
                            + t.getClass().getSimpleName()));
                    } finally {
                        latch.countDown();
                    }
                }
            });
            boolean done = latch.await(timeoutMs(), TimeUnit.MILLISECONDS);
            String out = result.get();
            if (!done || out == null) {
                return fail("The tool did not finish in time.");
            }
            return out;
        } catch (Throwable t) {
            return fail("The tool could not run: "
                + t.getClass().getSimpleName());
        }
    }

    /** The tool host timeout from the core's tool settings,
     *  defaulting to DEFAULT_TIMEOUT_MS when unreadable.
     *  Contract (Phase 6, core lane): nativeToolSettingsJson is
     *  declared on Core and its JSON carries
     *  "tool_host_timeout_ms". */
    private long timeoutMs() {
        try {
            String json = Core.nativeToolSettingsJson();
            if (json != null && !json.isEmpty()) {
                long v = new JSONObject(json)
                    .optLong("tool_host_timeout_ms", DEFAULT_TIMEOUT_MS);
                if (v > 0) return v;
            }
        } catch (Throwable ignored) {}
        return DEFAULT_TIMEOUT_MS;
    }

    private static JSONObject parseArgs(String argsJson) {
        if (argsJson == null || argsJson.trim().isEmpty()) {
            return new JSONObject();
        }
        try {
            return new JSONObject(argsJson);
        } catch (Exception e) {
            return new JSONObject();
        }
    }

    private String runTool(String name, JSONObject args) {
        if (name == null) return fail("No tool was named.");
        switch (name) {
            case "draft_email": return draftEmail(args);
            case "draft_sms": return draftSms(args);
            case "set_alarm": return setAlarm(args);
            case "set_reminder": return setReminder(args);
            case "open_app": return openApp(args);
            case "get_time": return getTime();
            case "get_location": return getLocation();
            case "perception_status": return PerceptionTools.status(ctx);
            case "current_app": return PerceptionTools.currentApp(ctx);
            case "screen_snapshot": return PerceptionTools.snapshot(ctx);
            case "screen_capture": return PerceptionTools.capture(ctx, args);
            case "action_press": return ActionTools.press(ctx, args);
            case "action_stroke": return ActionTools.stroke(ctx, args);
            case "action_set_text": return ActionTools.setText(ctx, args);
            case "action_launch": return ActionTools.launch(ctx, args);
            case "action_global": return ActionTools.global(ctx, args);
            case "device_status": return ActionTools.deviceStatus(ctx);
            case "active_surface": return ActionTools.activeSurface(ctx);
            default:
                return fail("There is no tool named " + name + ".");
        }
    }

    // ---- Draft tools: open the app, send nothing -------------

    private String draftEmail(JSONObject args) {
        String to = firstArg(args, "to", "address", "email");
        Uri uri = Uri.parse("mailto:" + to);
        Intent i = new Intent(Intent.ACTION_SENDTO, uri);
        String subject = args.optString("subject", "");
        if (!subject.isEmpty()) i.putExtra(Intent.EXTRA_SUBJECT, subject);
        String body = firstArg(args, "body", "text");
        if (!body.isEmpty()) i.putExtra(Intent.EXTRA_TEXT, body);
        return start(i, "The draft is open in your mail app. "
                + "Nothing has been sent.",
            "No mail app could be opened for the draft.");
    }

    private String draftSms(JSONObject args) {
        String to = firstArg(args, "to", "address", "number");
        Uri uri = Uri.parse("smsto:" + to);
        Intent i = new Intent(Intent.ACTION_SENDTO, uri);
        String body = firstArg(args, "body", "text");
        if (!body.isEmpty()) i.putExtra("sms_body", body);
        return start(i, "The draft is open in your messages app. "
                + "Nothing has been sent.",
            "No messages app could be opened for the draft.");
    }

    private String setAlarm(JSONObject args) {
        int hour = args.optInt("hour", -1);
        int minutes = args.optInt("minutes", 0);
        if (hour < 0 || hour > 23) {
            return fail("The alarm needs an hour between 0 and 23.");
        }
        Intent i = new Intent(AlarmClock.ACTION_SET_ALARM);
        i.putExtra(AlarmClock.EXTRA_HOUR, hour);
        i.putExtra(AlarmClock.EXTRA_MINUTES, minutes);
        String label = firstArg(args, "label", "message");
        if (!label.isEmpty()) i.putExtra(AlarmClock.EXTRA_MESSAGE, label);
        // The clock app shows the alarm, so the human sees
        // exactly what was set before it is saved.
        i.putExtra(AlarmClock.EXTRA_SKIP_UI, false);
        Calendar when = Calendar.getInstance();
        when.set(Calendar.HOUR_OF_DAY, hour);
        when.set(Calendar.MINUTE, minutes);
        String timeText = new SimpleDateFormat("h:mm a", Locale.US)
            .format(when.getTime());
        return start(i, "The clock app is showing an alarm for "
                + timeText + ". Check it there and save it.",
            "No clock app could be opened for the alarm.");
    }

    private String setReminder(JSONObject args) {
        long begin = firstLongArg(args,
            "begin_ms", "start_ms", "epoch_ms", "when_ms");
        if (begin <= 0) begin = System.currentTimeMillis();
        Intent i = new Intent(Intent.ACTION_INSERT);
        i.setData(CalendarContract.Events.CONTENT_URI);
        i.putExtra(CalendarContract.EXTRA_EVENT_BEGIN_TIME, begin);
        long end = firstLongArg(args, "end_ms", "finish_ms");
        if (end > begin) {
            i.putExtra(CalendarContract.EXTRA_EVENT_END_TIME, end);
        }
        String title = firstArg(args, "title", "summary");
        if (!title.isEmpty()) i.putExtra(CalendarContract.Events.TITLE, title);
        String notes = firstArg(args, "description", "notes", "body");
        if (!notes.isEmpty()) {
            i.putExtra(CalendarContract.Events.DESCRIPTION, notes);
        }
        return start(i, "The calendar editor is open with the event "
                + "filled in. Nothing is saved until you save it there.",
            "No calendar app could be opened for the reminder.");
    }

    private String openApp(JSONObject args) {
        String target = firstArg(args, "target", "url", "package", "app");
        if (target.isEmpty()) {
            return fail("No app or link was named to open.");
        }
        if (target.startsWith("http://") || target.startsWith("https://")) {
            Intent view = new Intent(Intent.ACTION_VIEW, Uri.parse(target));
            return start(view, "Opening " + target + ".",
                "The link " + target + " could not be opened.");
        }
        try {
            Intent launch = ctx.getPackageManager()
                .getLaunchIntentForPackage(target);
            if (launch == null) {
                return fail("The app " + target
                    + " is not installed on this phone.");
            }
            return start(launch, "Opening " + target + ".",
                "The app " + target + " could not be opened.");
        } catch (Throwable t) {
            return fail("The app " + target + " could not be opened.");
        }
    }

    // ---- Read tools -------------------------------------------

    private String getTime() {
        try {
            Calendar now = Calendar.getInstance();
            long epoch = now.getTimeInMillis();
            TimeZone zone = now.getTimeZone();
            int offsetMinutes = zone.getOffset(epoch) / 60000;
            String text = new SimpleDateFormat(
                "EEEE, MMMM d, yyyy, h:mm a", Locale.US)
                .format(new Date(epoch));
            JSONObject o = new JSONObject();
            o.put("ok", true);
            o.put("text", text);
            o.put("epoch_ms", epoch);
            o.put("offset_minutes", offsetMinutes);
            o.put("zone", zone.getID());
            return o.toString();
        } catch (Throwable t) {
            return fail("The time could not be read on this phone.");
        }
    }

    private String getLocation() {
        try {
            if (ctx.checkSelfPermission(
                    Manifest.permission.ACCESS_COARSE_LOCATION)
                    != PackageManager.PERMISSION_GRANTED) {
                // Never request the permission from here; the
                // sentence names the one place it can be given.
                return fail("Location permission is not granted. "
                    + "It can be allowed in the system settings "
                    + "for AlphaAide.");
            }
            LocationManager lm = (LocationManager)
                ctx.getSystemService(Context.LOCATION_SERVICE);
            if (lm == null) {
                return fail("Location is not available on this phone.");
            }
            Location loc = lastKnown(lm, LocationManager.NETWORK_PROVIDER);
            if (loc == null) {
                loc = lastKnown(lm, LocationManager.GPS_PROVIDER);
            }
            if (loc == null) {
                return fail("No recent location is available "
                    + "on this phone yet.");
            }
            JSONObject o = new JSONObject();
            o.put("ok", true);
            o.put("text", String.format(Locale.US,
                "Approximate location: %.4f, %.4f.",
                loc.getLatitude(), loc.getLongitude()));
            o.put("lat", loc.getLatitude());
            o.put("lon", loc.getLongitude());
            // No reverse geocoding in this phase; the label
            // stays empty rather than invented.
            o.put("label", "");
            return o.toString();
        } catch (Throwable t) {
            return fail("The location could not be read on this phone.");
        }
    }

    private Location lastKnown(LocationManager lm, String provider) {
        try {
            return lm.getLastKnownLocation(provider);
        } catch (Throwable t) {
            return null;
        }
    }

    // ---- Shared helpers ----------------------------------------

    /** Starts an intent from the app context and reports the
     *  outcome in the tool result shape. */
    private String start(Intent i, String okText, String failText) {
        try {
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            ctx.startActivity(i);
            return ok(okText);
        } catch (Throwable t) {
            return fail(failText);
        }
    }

    private static String firstArg(JSONObject args, String... keys) {
        for (String k : keys) {
            String v = args.optString(k, "");
            if (v != null && !v.trim().isEmpty()) return v;
        }
        return "";
    }

    private static long firstLongArg(JSONObject args, String... keys) {
        for (String k : keys) {
            if (args.has(k)) {
                long v = args.optLong(k, 0);
                if (v > 0) return v;
            }
        }
        return 0;
    }

    static String ok(String text) {
        return result(true, text);
    }

    static String fail(String text) {
        return result(false, text);
    }

    private static String result(boolean ok, String text) {
        try {
            JSONObject o = new JSONObject();
            o.put("ok", ok);
            o.put("text", text == null ? "" : text);
            return o.toString();
        } catch (Exception e) {
            return ok
                ? "{\"ok\":true,\"text\":\"\"}"
                : "{\"ok\":false,\"text\":\"The tool failed.\"}";
        }
    }
}
