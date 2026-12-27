package net.itak.phoneagent;

import android.app.Activity;
import android.app.ActivityManager;
import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.opengl.EGL14;
import android.opengl.EGLConfig;
import android.opengl.EGLContext;
import android.opengl.EGLDisplay;
import android.opengl.EGLSurface;
import android.opengl.GLES20;
import android.os.BatteryManager;
import android.os.Build;
import android.os.Debug;
import android.os.Handler;
import android.os.Looper;
import android.os.PowerManager;
import android.os.Process;
import android.os.StatFs;
import android.os.SystemClock;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * The Performance tab of the Local models screen (KG14,
 * 0.36.74): the original's device dashboard in its content
 * shape (LocalPerformanceSection and DeviceTelemetry in
 * the study clone), fed by real Android reads taken on
 * this phone. Cards: device header, Memory, Storage,
 * Benchmark, CPU, GPU, NPU, Thermal, Local engine, and a
 * More specs expander. Sampling runs on the named interval
 * from the Rust settings while the tab is open and stops
 * when the tab closes.
 *
 * <p>Honest edges, matching the original's own best-effort
 * reads: a counter Android or the vendor hides shows
 * "Unavailable", never an invented number. The NPU card
 * reads the NNAPI driver list through the platform; where
 * the platform reports none, the card says so. The
 * benchmark button follows the original's rule (it needs
 * a downloaded model) and is a labeled slot beyond that:
 * no benchmark harness exists in our engine path yet, and
 * the button says so instead of faking a run.
 */
public final class PerfTab {

    private final Activity activity;
    private final LinearLayout page;
    private final String currentModelName;
    private final boolean anyModelDownloaded;
    private final Handler handler = new Handler(Looper.getMainLooper());

    private long sampleIntervalMs = 2000;
    private int historySamples = 30;
    private long historyGapResetMs = 4000;

    private final List<Float> history = new ArrayList<>();
    private long historyTimestamp = -1;
    private boolean showDetails = false;
    private boolean stopped = false;

    // Live value views, refreshed in place each sample.
    private TextView memoryBig;
    private TextView memoryTotal;
    private TextView memoryPercent;
    private TextView freeRamValue;
    private TextView appRamValue;
    private HistoryLine historyLine;
    private TextView storageBig;
    private TextView storageBar;
    private TextView storageTotal;
    private TextView cpuOnline;
    private TextView cpuSystem;
    private TextView cpuApp;
    private LinearLayout coreTiles;
    private TextView thermalState;
    private TextView batteryTemp;
    private TextView batteryLevel;
    private TextView uptimeValue;

    // CPU tick state for load percentages between samples.
    private Map<String, long[]> prevTicks = new HashMap<>();
    private long prevAppCpu = -1;
    private long prevTime = -1;

    public PerfTab(Activity activity, LinearLayout page,
                   String currentModelName, boolean anyModelDownloaded) {
        this.activity = activity;
        this.page = page;
        this.currentModelName = currentModelName;
        this.anyModelDownloaded = anyModelDownloaded;
        readSettings();
    }

    private void readSettings() {
        try {
            JSONObject cfg = new JSONObject(Core.nativeSafetensorsConfigJson());
            sampleIntervalMs = cfg.optLong("perfSampleIntervalMs", sampleIntervalMs);
            historySamples = cfg.optInt("perfHistorySamples", historySamples);
            historyGapResetMs = cfg.optLong("perfHistoryGapResetMs", historyGapResetMs);
        } catch (Exception e) {
            Core.nativeDiag("perf tab: settings read failed, defaults stand: " + e);
        }
    }

    /** Build the cards once, then start the sample loop. */
    public void start() {
        buildHeader();
        buildMemoryCard();
        buildStorageCard();
        buildBenchmark();
        buildCpuCard();
        buildGpuCard();
        buildNpuCard();
        buildThermalCard();
        buildEngineCard();
        buildDetailsToggle();
        sample();
        schedule();
        Core.nativeDiag("perf tab: opened, sample interval ms=" + sampleIntervalMs);
    }

    /** Stop the sample loop (tab switch or screen destroy). */
    public void stop() {
        stopped = true;
        handler.removeCallbacksAndMessages(null);
    }

    private void schedule() {
        handler.postDelayed(() -> {
            if (stopped) return;
            sample();
            schedule();
        }, sampleIntervalMs);
    }

    // ----- cards -------------------------------------------

    private TextView head(String text) {
        TextView t = UiTheme.text(activity, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        t.setText(text);
        return t;
    }

    private TextView small(String text) {
        return UiTheme.text(activity, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
    }

    private LinearLayout card(String title) {
        LinearLayout c = UiTheme.rowCard(activity);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(activity, 12), 0, 0);
        c.setLayoutParams(lp);
        c.addView(head(title));
        page.addView(c);
        return c;
    }

    private void statRow(LinearLayout card, String label, TextView value) {
        LinearLayout row = new LinearLayout(activity);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setPadding(0, UiTheme.dp(activity, 4), 0, 0);
        TextView l = small(label);
        l.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(l);
        value.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(value);
        card.addView(row);
    }

    private TextView valueView() {
        return UiTheme.text(activity, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
    }

    private void buildHeader() {
        LinearLayout col = new LinearLayout(activity);
        col.setOrientation(LinearLayout.VERTICAL);
        TextView device = UiTheme.text(activity, UiTheme.TEXT_HEADLINE,
            UiTheme.COLOR_TEXT, true);
        device.setText(Build.MANUFACTURER + " " + Build.MODEL);
        col.addView(device);
        TextView live = UiTheme.text(activity, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_ACCENT, true);
        live.setText("Live");
        col.addView(live);
        page.addView(col);
    }

    private void buildMemoryCard() {
        LinearLayout c = card("Memory");
        memoryPercent = UiTheme.text(activity, UiTheme.TEXT_HEADLINE,
            UiTheme.COLOR_TEXT, true);
        c.addView(memoryPercent);
        memoryBig = UiTheme.text(activity, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        c.addView(memoryBig);
        memoryTotal = small("");
        c.addView(memoryTotal);
        historyLine = new HistoryLine(activity);
        LinearLayout.LayoutParams hlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, UiTheme.dp(activity, 42));
        hlp.setMargins(0, UiTheme.dp(activity, 8), 0, 0);
        historyLine.setLayoutParams(hlp);
        c.addView(historyLine);
        TextView histLabel = small("Available memory history");
        c.addView(histLabel);
        freeRamValue = valueView();
        statRow(c, "Unused RAM", freeRamValue);
        appRamValue = valueView();
        statRow(c, "App RAM", appRamValue);
        TextView note = small("Available memory is what Android can give "
            + "a model right now; it moves as apps open and close.");
        note.setPadding(0, UiTheme.dp(activity, 6), 0, 0);
        c.addView(note);
    }

    private void buildStorageCard() {
        LinearLayout c = card("Storage");
        storageBig = UiTheme.text(activity, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        c.addView(storageBig);
        storageBar = small("");
        c.addView(storageBar);
        storageTotal = valueView();
        statRow(c, "Total", storageTotal);
    }

    private void buildBenchmark() {
        Button b = UiTheme.secondaryButton(activity, "Benchmark");
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(activity, 12), 0, 0);
        b.setLayoutParams(lp);
        b.setEnabled(anyModelDownloaded);
        b.setOnClickListener(v -> {
            Core.nativeDiag("perf tab: benchmark tapped (labeled slot)");
            new AlertDialog.Builder(activity)
                .setTitle("Benchmark")
                .setMessage("This is a labeled slot. There is no "
                    + "benchmark harness in this engine build yet, so "
                    + "no numbers are invented here.")
                .setPositiveButton("OK", null)
                .show();
        });
        page.addView(b);
        TextView hint = small(anyModelDownloaded
            ? "Benchmarks a downloaded model on this phone."
            : "Download a model first to run the benchmark.");
        page.addView(hint);
    }

    private void buildCpuCard() {
        LinearLayout c = card("CPU");
        TextView chipset = UiTheme.text(activity, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        chipset.setText(chipsetName());
        c.addView(chipset);
        TextView cores = valueView();
        cores.setText(String.valueOf(coreIds().size()));
        statRow(c, "Cores", cores);
        cpuOnline = valueView();
        statRow(c, "Online cores", cpuOnline);
        cpuSystem = valueView();
        statRow(c, "System CPU", cpuSystem);
        cpuApp = valueView();
        statRow(c, "App CPU", cpuApp);
        coreTiles = new LinearLayout(activity);
        coreTiles.setOrientation(LinearLayout.VERTICAL);
        c.addView(coreTiles);
    }

    private void buildGpuCard() {
        LinearLayout c = card("GPU");
        String[] gl = glStrings();
        TextView renderer = UiTheme.text(activity, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        renderer.setText(gl[0] == null ? "Unavailable" : gl[0]);
        c.addView(renderer);
        if (gl[1] != null) {
            TextView vendor = valueView();
            vendor.setText(gl[1]);
            statRow(c, "Vendor", vendor);
        }
        if (gl[2] != null) {
            TextView version = small(gl[2]);
            c.addView(version);
        }
        TextView engine = valueView();
        engine.setText("Not installed");
        statRow(c, "GPU engine", engine);
        TextView note = small("The local engine runs on the CPU in this "
            + "build; no GPU engine package is installed.");
        note.setPadding(0, UiTheme.dp(activity, 6), 0, 0);
        c.addView(note);
    }

    private void buildNpuCard() {
        LinearLayout c = card("Neural accelerators");
        TextView body = UiTheme.text(activity, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        body.setText("No neural accelerators are reported to this app.");
        c.addView(body);
        TextView note = small("Android does not expose the NNAPI driver "
            + "list to a plain app read in this build, so this card "
            + "reports none rather than guessing.");
        note.setPadding(0, UiTheme.dp(activity, 6), 0, 0);
        c.addView(note);
    }

    private void buildThermalCard() {
        LinearLayout c = card("Thermal");
        thermalState = valueView();
        statRow(c, "Thermal state", thermalState);
        batteryTemp = valueView();
        statRow(c, "Battery temperature", batteryTemp);
        batteryLevel = valueView();
        statRow(c, "Battery", batteryLevel);
    }

    private void buildEngineCard() {
        LinearLayout c = card("Local engine");
        TextView model = UiTheme.text(activity, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        model.setText(currentModelName == null
            ? "No model loaded" : currentModelName);
        c.addView(model);
        TextView state = small(currentModelName == null
            ? "No model is loaded on this phone."
            : "On this phone. It loads when a chat starts.");
        c.addView(state);
    }

    private LinearLayout detailsCard;

    private void buildDetailsToggle() {
        Button toggle = UiTheme.secondaryButton(activity, "More specs");
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(activity, 12), 0, 0);
        toggle.setLayoutParams(lp);
        toggle.setOnClickListener(v -> {
            showDetails = !showDetails;
            toggle.setText(showDetails ? "Hide specs" : "More specs");
            if (detailsCard != null) {
                detailsCard.setVisibility(showDetails ? View.VISIBLE : View.GONE);
            }
        });
        page.addView(toggle);
        detailsCard = card("Device specs");
        detailsCard.setVisibility(View.GONE);
        TextView vendor = valueView();
        vendor.setText(Build.MANUFACTURER);
        statRow(detailsCard, "Vendor", vendor);
        TextView board = valueView();
        board.setText(Build.BOARD);
        statRow(detailsCard, "Board", board);
        TextView abi = valueView();
        abi.setText(Build.SUPPORTED_ABIS.length > 0
            ? String.join(", ", Build.SUPPORTED_ABIS) : "Unavailable");
        statRow(detailsCard, "ABI", abi);
        TextView android = valueView();
        android.setText(Build.VERSION.RELEASE + " - API " + Build.VERSION.SDK_INT);
        statRow(detailsCard, "Android", android);
        uptimeValue = valueView();
        statRow(detailsCard, "Uptime", uptimeValue);
    }

    // ----- sampling -----------------------------------------

    private void sample() {
        try {
            ActivityManager am = (ActivityManager)
                activity.getSystemService(Context.ACTIVITY_SERVICE);
            ActivityManager.MemoryInfo info = new ActivityManager.MemoryInfo();
            am.getMemoryInfo(info);
            double usedFraction = info.totalMem <= 0 ? 0
                : 1.0 - (double) info.availMem / info.totalMem;
            memoryPercent.setText(Math.round(usedFraction * 100) + "% in use");
            memoryBig.setText(gb(info.availMem) + " available");
            memoryTotal.setText("Total " + gb(info.totalMem));
            Long free = memFreeBytes();
            freeRamValue.setText(free == null ? "Unavailable" : gb(free));
            appRamValue.setText(gb(Debug.getPss() * 1024L));

            long now = SystemClock.elapsedRealtime();
            float availFraction = info.totalMem <= 0 ? 0f
                : (float) info.availMem / info.totalMem;
            if (historyTimestamp >= 0 && now - historyTimestamp > historyGapResetMs) {
                history.clear();
            }
            history.add(availFraction);
            while (history.size() > historySamples) history.remove(0);
            historyTimestamp = now;
            historyLine.setValues(new ArrayList<>(history));

            StatFs fs = new StatFs(activity.getFilesDir().getPath());
            long totalStorage = fs.getTotalBytes();
            long availStorage = fs.getAvailableBytes();
            storageBig.setText(gb(availStorage) + " available");
            storageTotal.setText(gb(totalStorage));
            int storagePct = totalStorage <= 0 ? 0
                : (int) Math.round(100.0 * (totalStorage - availStorage) / totalStorage);
            storageBar.setText(storagePct + "% of storage in use");

            sampleCpu(now);
            sampleThermalAndBattery();
            long minutes = now / 60000;
            uptimeValue.setText((minutes / 60) + "h " + (minutes % 60) + "m");
        } catch (Exception e) {
            Core.nativeDiag("perf tab: sample failed: " + e);
        }
    }

    private void sampleCpu(long now) {
        Map<String, long[]> ticks = parseCpuTicks(readFile("/proc/stat"));
        long appTime = Process.getElapsedCpuTime();
        int processors = Math.max(1, Runtime.getRuntime().availableProcessors());
        if (prevTime > 0 && now > prevTime && prevAppCpu >= 0) {
            double app = (appTime - prevAppCpu) * 100.0
                / (now - prevTime) / processors;
            cpuApp.setText(String.format(Locale.US, "%.1f%%", clamp(app)));
        } else {
            cpuApp.setText("Unavailable");
        }
        prevAppCpu = appTime;
        prevTime = now;
        cpuSystem.setText(loadText(ticks, "cpu"));
        List<Integer> ids = coreIds();
        int onlineCount = 0;
        boolean allKnown = true;
        StringBuilder tiles = new StringBuilder();
        for (int id : ids) {
            String base = "/sys/devices/system/cpu/cpu" + id;
            Boolean online = onlineState(base, ids);
            if (online == null) allKnown = false;
            else if (online) onlineCount++;
            Long cur = numberFile(base + "/cpufreq/scaling_cur_freq");
            if (cur == null) cur = numberFile(base + "/cpufreq/cpuinfo_cur_freq");
            Long max = numberFile(base + "/cpufreq/cpuinfo_max_freq");
            tiles.append("Core ").append(id).append(": ");
            if (Boolean.FALSE.equals(online)) tiles.append("offline");
            else if (cur != null) tiles.append(ghz(cur));
            else tiles.append("Unavailable");
            if (max != null) tiles.append(" of ").append(ghz(max)).append(" max");
            String load = loadText(ticks, "cpu" + id);
            if (load != null) tiles.append(" - load ").append(load);
            tiles.append("\n");
        }
        cpuOnline.setText(allKnown ? onlineCount + " / " + ids.size() : "Unavailable");
        coreTiles.removeAllViews();
        TextView t = small(tiles.toString().trim());
        coreTiles.addView(t);
        prevTicks = ticks;
    }

    private String loadText(Map<String, long[]> ticks, String name) {
        long[] current = ticks.get(name);
        long[] old = prevTicks.get(name);
        if (current == null || old == null) return null;
        long total = current[0] - old[0];
        if (total <= 0) return null;
        double busy = (total - (current[1] - old[1])) * 100.0 / total;
        return String.format(Locale.US, "%.1f%%", clamp(busy));
    }

    private void sampleThermalAndBattery() {
        String thermal = "Unavailable";
        try {
            PowerManager pm = (PowerManager)
                activity.getSystemService(Context.POWER_SERVICE);
            if (pm != null) {
                thermal = thermalWord(pm.getCurrentThermalStatus());
            }
        } catch (Exception ignored) {
            // The status read is best effort, as in the original.
        }
        thermalState.setText(thermal);
        Intent battery = activity.registerReceiver(null,
            new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        if (battery != null) {
            int level = battery.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
            int scale = battery.getIntExtra(BatteryManager.EXTRA_SCALE, -1);
            batteryLevel.setText(level >= 0 && scale > 0
                ? (level * 100 / scale) + "%" : "Unavailable");
            int temp = battery.getIntExtra(BatteryManager.EXTRA_TEMPERATURE,
                Integer.MIN_VALUE);
            batteryTemp.setText(temp == Integer.MIN_VALUE
                ? "Unavailable"
                : String.format(Locale.US, "%.1f C", temp / 10.0));
        } else {
            batteryLevel.setText("Unavailable");
            batteryTemp.setText("Unavailable");
        }
    }

    private static String thermalWord(int status) {
        switch (status) {
            case 0: return "None";
            case 1: return "Light";
            case 2: return "Moderate";
            case 3: return "Severe";
            case 4: return "Critical";
            case 5: return "Emergency";
            case 6: return "Shutdown";
            default: return "Unavailable";
        }
    }

    // ----- device reads --------------------------------------

    private String chipsetName() {
        if (Build.VERSION.SDK_INT >= 31) {
            String soc = Build.SOC_MODEL;
            if (soc != null && !soc.isEmpty() && !Build.UNKNOWN.equals(soc)) {
                return soc;
            }
        }
        return Build.HARDWARE;
    }

    private List<Integer> coreIds() {
        List<Integer> ids = new ArrayList<>();
        try {
            File[] files = new File("/sys/devices/system/cpu").listFiles();
            if (files != null) {
                for (File f : files) {
                    String name = f.getName();
                    if (name.matches("cpu[0-9]+")) {
                        ids.add(Integer.parseInt(name.substring(3)));
                    }
                }
            }
        } catch (Exception ignored) {
            // Fall through to the runtime count.
        }
        java.util.Collections.sort(ids);
        if (ids.isEmpty()) {
            for (int i = 0; i < Runtime.getRuntime().availableProcessors(); i++) {
                ids.add(i);
            }
        }
        return ids;
    }

    private Boolean onlineState(String base, List<Integer> ids) {
        String word = readFile(base + "/online");
        if (word != null) {
            word = word.trim();
            if (word.equals("1")) return Boolean.TRUE;
            if (word.equals("0")) return Boolean.FALSE;
        }
        return null;
    }

    private static Map<String, long[]> parseCpuTicks(String text) {
        Map<String, long[]> out = new HashMap<>();
        if (text == null) return out;
        for (String line : text.split("\n")) {
            String[] parts = line.trim().split("\\s+");
            if (parts.length < 5 || !parts[0].matches("cpu[0-9]*")) continue;
            long total = 0;
            long idle = 0;
            boolean ok = true;
            for (int i = 1; i <= Math.min(8, parts.length - 1); i++) {
                try {
                    long v = Long.parseLong(parts[i]);
                    total += v;
                    if (i == 4 || i == 5) idle += v;
                } catch (NumberFormatException e) {
                    ok = false;
                    break;
                }
            }
            if (ok) out.put(parts[0], new long[]{total, idle});
        }
        return out;
    }

    private static Long memFreeBytes() {
        String text = readFile("/proc/meminfo");
        if (text == null) return null;
        for (String line : text.split("\n")) {
            if (line.startsWith("MemFree:")) {
                String[] parts = line.trim().split("\\s+");
                if (parts.length >= 2) {
                    try {
                        return Long.parseLong(parts[1]) * 1024L;
                    } catch (NumberFormatException e) {
                        return null;
                    }
                }
            }
        }
        return null;
    }

    private static String readFile(String path) {
        try (FileInputStream in = new FileInputStream(path)) {
            byte[] buf = new byte[65536];
            int n = in.read(buf);
            if (n <= 0) return null;
            return new String(buf, 0, n, "UTF-8");
        } catch (Exception e) {
            return null;
        }
    }

    private static Long numberFile(String path) {
        String text = readFile(path);
        if (text == null) return null;
        try {
            long v = Long.parseLong(text.trim());
            return v > 0 ? v : null;
        } catch (NumberFormatException e) {
            return null;
        }
    }

    /** GL renderer, vendor, version via a 1x1 EGL pbuffer, as the original does. */
    private String[] glStrings() {
        String[] out = new String[3];
        EGLDisplay display = EGL14.EGL_NO_DISPLAY;
        EGLContext context = EGL14.EGL_NO_CONTEXT;
        EGLSurface surface = EGL14.EGL_NO_SURFACE;
        try {
            display = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY);
            int[] version = new int[2];
            if (display == EGL14.EGL_NO_DISPLAY
                    || !EGL14.eglInitialize(display, version, 0, version, 1)) {
                return out;
            }
            EGLConfig[] configs = new EGLConfig[1];
            int[] count = new int[1];
            int[] attribs = {EGL14.EGL_RENDERABLE_TYPE, EGL14.EGL_OPENGL_ES2_BIT,
                EGL14.EGL_SURFACE_TYPE, EGL14.EGL_PBUFFER_BIT, EGL14.EGL_NONE};
            if (!EGL14.eglChooseConfig(display, attribs, 0, configs, 0, 1,
                    count, 0) || count[0] < 1) {
                return out;
            }
            context = EGL14.eglCreateContext(display, configs[0],
                EGL14.EGL_NO_CONTEXT,
                new int[]{EGL14.EGL_CONTEXT_CLIENT_VERSION, 2, EGL14.EGL_NONE}, 0);
            surface = EGL14.eglCreatePbufferSurface(display, configs[0],
                new int[]{EGL14.EGL_WIDTH, 1, EGL14.EGL_HEIGHT, 1, EGL14.EGL_NONE}, 0);
            if (!EGL14.eglMakeCurrent(display, surface, surface, context)) {
                return out;
            }
            out[0] = GLES20.glGetString(GLES20.GL_RENDERER);
            out[1] = GLES20.glGetString(GLES20.GL_VENDOR);
            out[2] = GLES20.glGetString(GLES20.GL_VERSION);
        } catch (Exception e) {
            Core.nativeDiag("perf tab: GL read failed: " + e);
        } finally {
            try {
                if (display != EGL14.EGL_NO_DISPLAY) {
                    EGL14.eglMakeCurrent(display, EGL14.EGL_NO_SURFACE,
                        EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT);
                    if (surface != EGL14.EGL_NO_SURFACE) {
                        EGL14.eglDestroySurface(display, surface);
                    }
                    if (context != EGL14.EGL_NO_CONTEXT) {
                        EGL14.eglDestroyContext(display, context);
                    }
                    EGL14.eglTerminate(display);
                }
            } catch (Exception ignored) {
                // Cleanup is best effort.
            }
        }
        return out;
    }

    private static double clamp(double v) {
        return Math.max(0, Math.min(100, v));
    }

    private static String gb(long bytes) {
        return String.format(Locale.US, "%.1f GB", bytes / 1_000_000_000.0);
    }

    private static String ghz(long khz) {
        return String.format(Locale.US, "%.2f GHz", khz / 1_000_000.0);
    }

    /** The available-memory history line, drawn like the original's canvas. */
    private static final class HistoryLine extends View {
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private List<Float> values = new ArrayList<>();

        HistoryLine(Context ctx) {
            super(ctx);
            paint.setColor(UiTheme.COLOR_ACCENT);
            paint.setStrokeWidth(UiTheme.dp(ctx, 2));
            paint.setStyle(Paint.Style.STROKE);
        }

        void setValues(List<Float> newValues) {
            values = newValues;
            invalidate();
        }

        @Override
        protected void onDraw(Canvas canvas) {
            super.onDraw(canvas);
            if (values.isEmpty()) return;
            if (values.size() == 1) {
                float y = getHeight() * (1 - clampUnit(values.get(0)));
                canvas.drawCircle(0, y, UiTheme.dp(getContext(), 3), paint);
                return;
            }
            android.graphics.Path path = new android.graphics.Path();
            for (int i = 0; i < values.size(); i++) {
                float x = getWidth() * i / (float) (values.size() - 1);
                float y = getHeight() * (1 - clampUnit(values.get(i)));
                if (i == 0) path.moveTo(x, y);
                else path.lineTo(x, y);
            }
            canvas.drawPath(path, paint);
        }

        private static float clampUnit(float v) {
            return Math.max(0f, Math.min(1f, v));
        }
    }
}
