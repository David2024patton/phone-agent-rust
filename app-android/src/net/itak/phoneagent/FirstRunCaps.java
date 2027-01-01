package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.PowerManager;
import android.provider.Settings;

import org.json.JSONObject;

/**
 * Live capability facts for the first-run flow (KG42):
 * every fact here is read off the device at the moment
 * it is asked for, never stored and never assumed. The
 * PowerUps checklist in core/30-first-run is built from
 * these facts, and the storage step paints its grant
 * state from them, so what the flow says is what the
 * phone can prove at that moment.
 *
 * This file also owns the two system doors the flow
 * opens: the all-files access settings page and the
 * battery exemption request. Both doors are the
 * system's own surfaces; the app never grants itself
 * anything.
 */
public final class FirstRunCaps {
    private FirstRunCaps() {}

    private static void diag(String msg) {
        try { Core.nativeDiag("first-run: " + msg); }
        catch (Throwable ignored) {}
    }

    /** All-files access: the system grant behind
     *  MANAGE_EXTERNAL_STORAGE. Below Android 11 the
     *  everyday storage runtime permission is the full
     *  access of its day, so the legacy read permission
     *  is the fact there. */
    public static boolean allFilesGranted(Context ctx) {
        if (Build.VERSION.SDK_INT >= 30) {
            try { return Environment.isExternalStorageManager(); }
            catch (Throwable t) {
                diag("all-files check failed (" + t + "), reading as not granted");
                return false;
            }
        }
        return ctx.checkSelfPermission(
            android.Manifest.permission.READ_EXTERNAL_STORAGE)
            == PackageManager.PERMISSION_GRANTED;
    }

    /** Whether the system all-files door exists on this
     *  device at all. When it does not, the storage step
     *  shows the unavailable note instead of a dead
     *  Allow button (the original's shape). */
    public static boolean allFilesDoorAvailable(Context ctx) {
        if (Build.VERSION.SDK_INT < 30) return true;
        Intent probe = new Intent(
            Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
            Uri.parse("package:" + ctx.getPackageName()));
        return probe.resolveActivity(ctx.getPackageManager()) != null;
    }

    /** The media read grant the storage step's second
     *  card asks for: audio on Android 13 and up (photos
     *  and videos go through the system picker there),
     *  the broad read below it. */
    public static String mediaPermission() {
        return Build.VERSION.SDK_INT >= 33
            ? android.Manifest.permission.READ_MEDIA_AUDIO
            : android.Manifest.permission.READ_EXTERNAL_STORAGE;
    }

    public static boolean mediaGranted(Context ctx) {
        return ctx.checkSelfPermission(mediaPermission())
            == PackageManager.PERMISSION_GRANTED;
    }

    public static boolean microphoneGranted(Context ctx) {
        return ctx.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO)
            == PackageManager.PERMISSION_GRANTED;
    }

    public static boolean notificationsGranted(Context ctx) {
        if (Build.VERSION.SDK_INT < 33) return true;
        return ctx.checkSelfPermission(
            android.Manifest.permission.POST_NOTIFICATIONS)
            == PackageManager.PERMISSION_GRANTED;
    }

    public static boolean batteryExempt(Context ctx) {
        try {
            PowerManager pm = (PowerManager)
                ctx.getSystemService(Context.POWER_SERVICE);
            return pm != null
                && pm.isIgnoringBatteryOptimizations(ctx.getPackageName());
        } catch (Throwable t) {
            diag("battery exemption check failed (" + t + "), reading as not exempt");
            return false;
        }
    }

    /** The Shizuku fact in the checklist's words, read
     *  from the shell's own Shizuku shim. A phone with
     *  no Shizuku installed still gets the row (the
     *  original shows it with a Refresh verb); the
     *  absent value is reserved for a build with no
     *  Shizuku road, which this build is not. */
    public static String shizukuFact(Context ctx) {
        try {
            if (!ShizukuShim.isInstalled(ctx)) return "not_installed";
            if (!ShizukuShim.isAlive()) return "not_running";
            if (!ShizukuShim.isPermissionGranted()) return "running_no_permission";
            return ShizukuShim.isReady() ? "ready" : "granted_waiting";
        } catch (Throwable t) {
            diag("shizuku fact read failed (" + t + "), reading as not installed");
            return "not_installed";
        }
    }

    /** The Linux environment fact in the checklist's
     *  words (0.36.140), read from the environment
     *  backend's live status. The absent value is
     *  answered when the environment is turned off in
     *  settings or the status cannot be read, so a
     *  build or a phone without the environment gets
     *  no row. */
    public static String linuxEnvFact(Context ctx) {
        try {
            JSONObject o = LinuxEnv.status();
            if (o == null) return "absent";
            if (!o.optBoolean("enabled", false)) return "absent";
            String state = o.optString("state", "");
            if ("ready".equals(state)) return "ready";
            if ("broken".equals(state)) return "broken";
            return "not_installed";
        } catch (Throwable t) {
            diag("linux env fact read failed (" + t
                + "), reading as absent");
            return "absent";
        }
    }

    /** The facts document the checklist wire takes. */
    public static String factsJson(Context ctx) {
        JSONObject o = new JSONObject();
        try {
            o.put("notifications_granted", notificationsGranted(ctx));
            o.put("all_files_granted", allFilesGranted(ctx));
            o.put("microphone_granted", microphoneGranted(ctx));
            o.put("battery_exempt", batteryExempt(ctx));
            o.put("shizuku", shizukuFact(ctx));
            o.put("linux_env", linuxEnvFact(ctx));
        } catch (Throwable t) {
            diag("facts build failed (" + t + "), answering empty facts");
            return "{}";
        }
        return o.toString();
    }

    /** Open the system's all-files access page for this
     *  app. True when a door opened. */
    public static boolean openAllFilesDoor(Activity act) {
        try {
            if (Build.VERSION.SDK_INT >= 30) {
                Intent i = new Intent(
                    Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                    Uri.parse("package:" + act.getPackageName()));
                act.startActivity(i);
            } else {
                act.requestPermissions(new String[]{
                    android.Manifest.permission.READ_EXTERNAL_STORAGE}, 43);
            }
            return true;
        } catch (Throwable t) {
            diag("all-files door failed (" + t + ")");
            return false;
        }
    }

    /** Open the system's battery exemption request for
     *  this app, falling back to the exemption list
     *  page. True when a door opened. */
    public static boolean openBatteryDoor(Activity act) {
        try {
            Intent i = new Intent(
                Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS,
                Uri.parse("package:" + act.getPackageName()));
            act.startActivity(i);
            return true;
        } catch (Throwable t) {
            try {
                act.startActivity(new Intent(
                    Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS));
                return true;
            } catch (Throwable t2) {
                diag("battery door failed (" + t2 + ")");
                return false;
            }
        }
    }
}
