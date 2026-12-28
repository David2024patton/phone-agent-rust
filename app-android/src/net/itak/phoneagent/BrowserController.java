package net.itak.phoneagent;

import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.ConsoleMessage;
import android.webkit.DownloadListener;
import android.webkit.JsPromptResult;
import android.webkit.JsResult;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import org.json.JSONArray;
import org.json.JSONObject;
import org.json.JSONTokener;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.Iterator;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.Callable;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

/**
 * The shell side of the browser tools family (KG20): one
 * WebView the agent drives, hosted in an offscreen window
 * (OffscreenBrowserHost) so it renders while nobody
 * watches. Ported from the original's BrowserController.kt:
 * navigation, click, type, scroll, eval, history, console
 * capture, screenshots and action tracking, with the same
 * honesty rules (the 0.36.63 law): every action captures a
 * baseline before it runs, waits for a real document
 * afterward through PageLoadTracker, and fails in plain
 * words when no page came instead of reporting the
 * previous one.
 *
 * Threading: the tool operations are blocking and run on
 * the browser executor thread (see BrowserTools), never on
 * the main thread. Every WebView touch is posted to the
 * main thread and awaited; the poll loops sleep here, so
 * the main thread stays free to deliver the callbacks the
 * waits depend on.
 *
 * The caps and labels the operations run on arrive per
 * call in the args' "config" object, mapped by the core
 * from the browser_* settings in 01-config; the defaults
 * below are the same values for the no-config path.
 */
final class BrowserController {

    /** The host caps one call runs under. */
    static final class HostConfig {
        long navigateTimeoutMs = 20_000L;
        long detectMs = 2_500L;
        long pollMs = 100L;
        long evalTimeoutMs = 10_000L;
        long promiseTimeoutMs = 10_000L;
        int logsMax = 200;
        int trackMax = 50;
        int domMaxElements = 120;
        int domTextMaxChars = 2_000;
        int historyMaxAttempts = 5;
        long pendingLoadMs = 8_000L;
        long scrollSettleMs = 1_500L;
        String screenshotsDir = ".alpha83/screenshots";
        String workspaceHost = "alpha83.workspace";
        String workspacePathPrefix = "/ws/";
        String userAgentSuffix = "Alpha83Agent/1.0";
        int viewportWidthPx = 1080;
        int viewportHeightPx = 1920;

        void apply(JSONObject json) {
            if (json == null) return;
            navigateTimeoutMs = json.optLong("navigate_timeout_ms", navigateTimeoutMs);
            detectMs = json.optLong("detect_ms", detectMs);
            pollMs = json.optLong("poll_ms", pollMs);
            evalTimeoutMs = json.optLong("eval_timeout_ms", evalTimeoutMs);
            promiseTimeoutMs = json.optLong("promise_timeout_ms", promiseTimeoutMs);
            logsMax = json.optInt("logs_max", logsMax);
            trackMax = json.optInt("track_max", trackMax);
            domMaxElements = json.optInt("dom_max_elements", domMaxElements);
            domTextMaxChars = json.optInt("dom_text_max_chars", domTextMaxChars);
            historyMaxAttempts = json.optInt("history_max_attempts", historyMaxAttempts);
            pendingLoadMs = json.optLong("pending_load_ms", pendingLoadMs);
            scrollSettleMs = json.optLong("scroll_settle_ms", scrollSettleMs);
            screenshotsDir = json.optString("screenshots_dir", screenshotsDir);
            workspaceHost = json.optString("workspace_host", workspaceHost);
            workspacePathPrefix = json.optString("workspace_path_prefix", workspacePathPrefix);
            userAgentSuffix = json.optString("user_agent_suffix", userAgentSuffix);
            viewportWidthPx = json.optInt("viewport_width_px", viewportWidthPx);
            viewportHeightPx = json.optInt("viewport_height_px", viewportHeightPx);
        }
    }

    /** One console message, the original's BrowserConsoleLog. */
    static final class ConsoleLog {
        final String level;
        final String message;
        final String source;
        final int line;
        final String url;
        final long timestamp;

        ConsoleLog(String level, String message, String source, int line, String url) {
            this.level = level;
            this.message = message;
            this.source = source;
            this.line = line;
            this.url = url;
            this.timestamp = System.currentTimeMillis();
        }

        JSONObject toJson() throws Exception {
            JSONObject json = new JSONObject();
            json.put("level", level);
            json.put("message", message);
            json.put("source", source);
            json.put("line", line);
            json.put("url", url);
            json.put("timestamp", timestamp);
            return json;
        }
    }

    /** Outcome of waiting for the navigation an action triggered. */
    private static final class NavOutcome {
        final boolean started;
        final boolean settled;
        final String error;
        final String download;

        NavOutcome(boolean started, boolean settled, String error, String download) {
            this.started = started;
            this.settled = settled;
            this.error = error;
            this.download = download;
        }

        NavOutcome withError(String newError) {
            return new NavOutcome(started, settled, newError, download);
        }
    }

    private static final String PROMISE_SENTINEL = "__alpha83_promise__";
    private static final long PROBE_TIMEOUT_MS = 3_000L;

    private final Context appContext;
    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private final OffscreenBrowserHost offscreen;
    private final PageLoadTracker loadTracker = new PageLoadTracker();
    private final File workspaceRoot;

    private volatile HostConfig config = new HostConfig();
    private WebView webView;
    private String baseUrlPath = null;

    private final List<ConsoleLog> consoleLogs = new ArrayList<>();
    private final List<String> pendingNotices = new ArrayList<>();
    private final List<String> actionTrack = new ArrayList<>();
    private final Object logLock = new Object();
    private String lastLoggedMessage = null;
    private long lastLoggedTimestamp = 0L;

    BrowserController(Context ctx) {
        this.appContext = ctx.getApplicationContext();
        this.offscreen = new OffscreenBrowserHost(appContext);
        this.workspaceRoot = new File(appContext.getFilesDir(), "workspace");
    }

    void applyConfig(JSONObject json) {
        HostConfig next = new HostConfig();
        next.apply(json);
        config = next;
    }

    // ------------------------------------------------------------
    // Main thread plumbing
    // ------------------------------------------------------------

    /** Runs work on the main thread and waits for its
     *  answer. Browser operations never run on the main
     *  thread themselves, so waiting here cannot deadlock
     *  the callbacks the WebView needs. */
    private <T> T onMain(final Callable<T> work) throws Exception {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            return work.call();
        }
        final AtomicReference<T> result = new AtomicReference<>();
        final AtomicReference<Throwable> failure = new AtomicReference<>();
        final CountDownLatch latch = new CountDownLatch(1);
        mainHandler.post(() -> {
            try {
                result.set(work.call());
            } catch (Throwable t) {
                failure.set(t);
            } finally {
                latch.countDown();
            }
        });
        latch.await();
        if (failure.get() != null) {
            Throwable t = failure.get();
            if (t instanceof Exception) throw (Exception) t;
            throw new Exception(t);
        }
        return result.get();
    }

    private static void sleep(long ms) throws Exception {
        try {
            Thread.sleep(ms);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new Exception("interrupted while waiting for the page");
        }
    }

    // ------------------------------------------------------------
    // Notices, console logs, and the action trail
    // ------------------------------------------------------------

    void reportBrowserNotice(String message) {
        String trimmed = message.length() > 2000 ? message.substring(0, 2000) : message;
        synchronized (pendingNotices) {
            pendingNotices.add(trimmed);
            while (pendingNotices.size() > 20) pendingNotices.remove(0);
        }
        recordConsole(new ConsoleLog("WARN", trimmed, "browser automation", 0, activeUrl()));
    }

    private List<String> takeNotices() {
        synchronized (pendingNotices) {
            List<String> out = new ArrayList<>(pendingNotices);
            pendingNotices.clear();
            return out;
        }
    }

    private void recordConsole(ConsoleLog log) {
        String signature = log.level + ":" + log.message + ":" + log.source + ":" + log.line;
        long now = System.currentTimeMillis();
        synchronized (logLock) {
            if (signature.equals(lastLoggedMessage) && now - lastLoggedTimestamp < 150L) {
                // Deduplicate identical duplicate dispatches.
                return;
            }
            lastLoggedMessage = signature;
            lastLoggedTimestamp = now;
            consoleLogs.add(log);
            while (consoleLogs.size() > config.logsMax) consoleLogs.remove(0);
        }
    }

    void recordConsoleMessage(ConsoleMessage msg, String currentUrl) {
        if (msg == null) return;
        String level;
        switch (msg.messageLevel()) {
            case ERROR: level = "ERROR"; break;
            case WARNING: level = "WARN"; break;
            case DEBUG: level = "DEBUG"; break;
            default: level = "LOG"; break;
        }
        String sourceUrl = currentUrl != null ? currentUrl : activeUrl();
        recordConsole(new ConsoleLog(
            level,
            msg.message() == null ? "" : msg.message(),
            msg.sourceId() == null ? "" : msg.sourceId(),
            msg.lineNumber(),
            sourceUrl == null ? "" : sourceUrl));
    }

    private void track(String action, String detail, boolean ok) {
        synchronized (actionTrack) {
            actionTrack.add(action + " " + detail + (ok ? "" : " (failed)"));
            while (actionTrack.size() > config.trackMax) actionTrack.remove(0);
        }
        try {
            Core.nativeDiag("browser: " + action + (ok ? " executed" : " error"));
        } catch (Throwable ignored) {}
    }

    /** Retrieves recent console logs, the original's
     *  getLogs: level and source filters, clear after read. */
    JSONArray getLogs(String levelFilter, String sourceFilter, boolean clear) throws Exception {
        track("logs", (levelFilter == null || levelFilter.isEmpty()
            ? "all" : levelFilter.toUpperCase(Locale.US)), true);
        synchronized (logLock) {
            List<ConsoleLog> list = new ArrayList<>();
            for (ConsoleLog log : consoleLogs) {
                if (levelFilter != null && !levelFilter.isEmpty()
                    && !log.level.equalsIgnoreCase(levelFilter)) continue;
                if (sourceFilter != null && !sourceFilter.isEmpty()
                    && !log.url.toLowerCase(Locale.US).contains(sourceFilter.toLowerCase(Locale.US))
                    && !log.source.toLowerCase(Locale.US).contains(sourceFilter.toLowerCase(Locale.US))) continue;
                list.add(log);
            }
            if (clear) {
                if ((levelFilter == null || levelFilter.isEmpty())
                    && (sourceFilter == null || sourceFilter.isEmpty())) {
                    consoleLogs.clear();
                } else {
                    consoleLogs.removeAll(list);
                }
            }
            JSONArray out = new JSONArray();
            for (ConsoleLog log : list) out.put(log.toJson());
            return out;
        }
    }

    // ------------------------------------------------------------
    // The WebView and its clients
    // ------------------------------------------------------------

    private String activeUrl() {
        try {
            return onMain(() -> webView == null ? null : webView.getUrl());
        } catch (Throwable t) {
            return null;
        }
    }

    private final DownloadListener downloadListener = (url, userAgent, contentDisposition, mimeType, contentLength) -> {
        StringBuilder desc = new StringBuilder();
        desc.append(mimeType == null || mimeType.isEmpty() ? "unknown content type" : mimeType);
        String name = "";
        if (contentDisposition != null) {
            int idx = contentDisposition.indexOf("filename=");
            if (idx >= 0) {
                name = contentDisposition.substring(idx + "filename=".length())
                    .trim().replace("\"", "");
            }
        }
        if (!name.isEmpty()) desc.append(" named \"").append(name).append("\"");
        desc.append(" from ").append(url == null ? "" : url.substring(0, Math.min(120, url.length())));
        loadTracker.onDownload(desc.toString());
    };

    private WebView getOrCreateWebView() throws Exception {
        return onMain(() -> {
            if (webView != null) return webView;
            final WebView wv = new WebView(appContext);
            WebSettings settings = wv.getSettings();
            settings.setJavaScriptEnabled(true);
            settings.setDomStorageEnabled(true);
            settings.setAllowFileAccess(false);
            settings.setAllowContentAccess(false);
            settings.setUserAgentString(settings.getUserAgentString() + " " + config.userAgentSuffix);
            wv.layout(0, 0, config.viewportWidthPx, config.viewportHeightPx);
            settings.setSupportMultipleWindows(true);
            settings.setJavaScriptCanOpenWindowsAutomatically(true);
            wv.setWebChromeClient(new WebChromeClient() {
                @Override public boolean onConsoleMessage(ConsoleMessage msg) {
                    recordConsoleMessage(msg, wv.getUrl() == null ? "" : wv.getUrl());
                    return true;
                }
                @Override public boolean onJsAlert(WebView view, String url, String message, JsResult result) {
                    reportBrowserNotice("JavaScript alert dismissed: " + (message == null ? "" : message));
                    result.confirm();
                    return true;
                }
                @Override public boolean onJsConfirm(WebView view, String url, String message, JsResult result) {
                    reportBrowserNotice("JavaScript confirm cancelled (false): " + (message == null ? "" : message));
                    result.cancel();
                    return true;
                }
                @Override public boolean onJsPrompt(WebView view, String url, String message, String defaultValue, JsPromptResult result) {
                    reportBrowserNotice("JavaScript prompt cancelled (null): " + (message == null ? "" : message));
                    result.cancel();
                    return true;
                }
                @Override public boolean onJsBeforeUnload(WebView view, String url, String message, JsResult result) {
                    reportBrowserNotice("Before-unload dialog accepted to continue navigation: " + (message == null ? "" : message));
                    result.confirm();
                    return true;
                }
                @Override public boolean onCreateWindow(WebView view, boolean isDialog, boolean isUserGesture, android.os.Message resultMsg) {
                    reportBrowserNotice("Popup window blocked. Navigate its target in the current browser tab instead.");
                    return false;
                }
            });
            wv.setWebViewClient(new WebViewClient() {
                @Override public void onPageStarted(WebView view, String url, Bitmap favicon) {
                    loadTracker.onStarted();
                }
                @Override public void onPageFinished(WebView view, String url) {
                    loadTracker.onFinished(url);
                }
                @Override public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
                    // A main-frame failure still replaces
                    // the page with an error document, so
                    // the wait must end here; the reason is
                    // worth reporting instead of a silent
                    // error page.
                    if (request != null && request.isForMainFrame()) {
                        loadTracker.onError(error == null || error.getDescription() == null
                            ? null : error.getDescription().toString());
                    }
                }
                @Override public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                    WebResourceResponse response = request == null
                        ? null : interceptWorkspaceRequest(request.getUrl());
                    return response != null ? response : super.shouldInterceptRequest(view, request);
                }
                @Override public boolean onRenderProcessGone(WebView view, android.webkit.RenderProcessGoneDetail detail) {
                    if (webView == view) webView = null;
                    try {
                        if (view.getParent() instanceof ViewGroup) {
                            ((ViewGroup) view.getParent()).removeView(view);
                        }
                        view.destroy();
                    } catch (Throwable ignored) {}
                    return true;
                }
            });
            wv.setDownloadListener(downloadListener);
            webView = wv;
            offscreen.host(wv);
            wv.loadUrl("about:blank");
            return wv;
        });
    }

    // ------------------------------------------------------------
    // Workspace file serving under the fixed host origin
    // ------------------------------------------------------------

    /** Serves workspace pages under the configured
     *  workspace host by request interception: no sockets,
     *  and every local page is a real navigation with real
     *  history. Returns null for hosts the handler does not
     *  own so callers fall through to default loading. */
    private WebResourceResponse interceptWorkspaceRequest(Uri uri) {
        if (uri == null || !config.workspaceHost.equals(uri.getHost())) return null;
        String rel = sanitizeRelPath(uri.getPath());
        if (rel == null) return notFound("Invalid path: " + uri.getPath());
        File file = resolveWorkspaceFile(rel);
        if (file == null) {
            // A folder resolves to its index.html.
            File dir = new File(workspaceRoot, rel);
            File index = new File(dir, "index.html");
            if (dir.isDirectory() && index.isFile()) file = index;
        }
        if (file == null) return notFound("Not found: /" + rel);
        try {
            return new WebResourceResponse(mimeFor(rel), "utf-8", new FileInputStream(file));
        } catch (Throwable t) {
            return notFound("Read failed: /" + rel);
        }
    }

    private File resolveWorkspaceFile(String rel) {
        try {
            File file = new File(workspaceRoot, rel).getCanonicalFile();
            File root = workspaceRoot.getCanonicalFile();
            if (!file.getPath().startsWith(root.getPath() + File.separator)) return null;
            return file.isFile() ? file : null;
        } catch (Throwable t) {
            return null;
        }
    }

    /** Normalizes a request path to a workspace-relative
     *  file path: strips the synthetic prefix, applies the
     *  workspace index fallback for the site root, and
     *  rejects traversal. Null means reject. */
    private String sanitizeRelPath(String path) {
        String prefix = config.workspacePathPrefix.replace("/", "");
        String rel = path == null ? "" : path.trim();
        while (rel.startsWith("/")) rel = rel.substring(1);
        if (!prefix.isEmpty() && (rel.equals(prefix) || rel.startsWith(prefix + "/"))) {
            rel = rel.substring(prefix.length());
            while (rel.startsWith("/")) rel = rel.substring(1);
        }
        if (rel.isEmpty()) rel = "index.html";
        List<String> segments = new ArrayList<>();
        for (String segment : rel.split("/")) {
            if (segment.isEmpty() || segment.equals(".")) continue;
            if (segment.equals("..") || segment.equals("\\")) return null;
            segments.add(segment);
        }
        if (segments.isEmpty()) return null;
        StringBuilder joined = new StringBuilder();
        for (String segment : segments) {
            if (joined.length() > 0) joined.append('/');
            joined.append(segment);
        }
        return joined.toString();
    }

    private static String mimeFor(String rel) {
        String ext = "";
        int dot = rel.lastIndexOf('.');
        if (dot >= 0) ext = rel.substring(dot + 1).toLowerCase(Locale.US);
        switch (ext) {
            case "html": case "htm": return "text/html";
            case "css": return "text/css";
            case "js": case "mjs": return "application/javascript";
            case "json": return "application/json";
            case "png": return "image/png";
            case "jpg": case "jpeg": return "image/jpeg";
            case "gif": return "image/gif";
            case "svg": return "image/svg+xml";
            case "ico": return "image/x-icon";
            case "woff": return "font/woff";
            case "woff2": return "font/woff2";
            case "ttf": return "font/ttf";
            case "txt": case "md": return "text/plain";
            case "wasm": return "application/wasm";
            default: return "application/octet-stream";
        }
    }

    private static WebResourceResponse notFound(String message) {
        try {
            return new WebResourceResponse(
                "text/plain", "utf-8", 404, "Not Found",
                java.util.Collections.singletonMap("Cache-Control", "no-store"),
                new ByteArrayInputStream(message.getBytes("UTF-8")));
        } catch (Throwable t) {
            return new WebResourceResponse(
                "text/plain", "utf-8", new ByteArrayInputStream(message.getBytes()));
        }
    }

    // ------------------------------------------------------------
    // JavaScript evaluation plumbing
    // ------------------------------------------------------------

    /** Decodes one evaluateJavascript result: the result
     *  arrives JSON-encoded, so a page string comes back
     *  quoted; unwrap that layer. */
    static String decodeJsJson(String raw) {
        if (raw == null) return null;
        String trimmed = raw.trim();
        if (trimmed.length() >= 2 && trimmed.startsWith("\"") && trimmed.endsWith("\"")) {
            try {
                Object value = new JSONTokener(trimmed).nextValue();
                return value instanceof String ? (String) value : trimmed;
            } catch (Throwable t) {
                return trimmed;
            }
        }
        return trimmed.isEmpty() ? null : trimmed;
    }

    private String evalRawOn(final WebView wv, final String code, final long timeoutMs) throws Exception {
        final AtomicReference<String> result = new AtomicReference<>();
        final CountDownLatch latch = new CountDownLatch(1);
        onMain(() -> {
            wv.evaluateJavascript(code, value -> {
                result.set(value == null ? "null" : value);
                latch.countDown();
            });
            return null;
        });
        boolean done = latch.await(timeoutMs, TimeUnit.MILLISECONDS);
        if (!done) {
            unwedgeWebView(wv);
            throw new Exception("JavaScript execution timed out after " + timeoutMs
                + "ms (infinite loop or hang). Render process terminated.");
        }
        return result.get();
    }

    private void unwedgeWebView(final WebView wv) {
        try {
            onMain(() -> {
                try {
                    if (android.os.Build.VERSION.SDK_INT >= 29
                        && wv.getWebViewRenderProcess() != null) {
                        wv.getWebViewRenderProcess().terminate();
                    }
                } catch (Throwable ignored) {}
                try {
                    wv.stopLoading();
                    wv.getSettings().setJavaScriptEnabled(false);
                    wv.loadUrl("about:blank");
                    wv.getSettings().setJavaScriptEnabled(true);
                } catch (Throwable ignored) {}
                if (webView == wv) webView = null;
                try {
                    if (wv.getParent() instanceof ViewGroup) {
                        ((ViewGroup) wv.getParent()).removeView(wv);
                    }
                    wv.destroy();
                } catch (Throwable ignored) {}
                return null;
            });
        } catch (Throwable ignored) {}
    }

    private String evalRaw(String code) throws Exception {
        WebView view = getOrCreateWebView();
        boolean hidden = onMain(() ->
            !view.isAttachedToWindow() || !view.isShown()
                || view.getWindowVisibility() != View.VISIBLE);
        try {
            evalRawOn(view, "window.__alpha83SurfaceHidden=" + hidden + ";\n"
                + HIDDEN_SCROLL_SCRIPT, config.evalTimeoutMs);
        } catch (Throwable ignored) {
            // The prefix is best effort; the real call decides.
        }
        return evalRawOn(view, code, config.evalTimeoutMs);
    }

    /** Reads the URL of the document actually on screen,
     *  not the provisional one. */
    private String committedPageUrl() {
        PageLoadTracker.DocumentProbe probe = readDocumentProbe();
        if (probe != null && probe.url != null) return probe.url;
        return activeUrl();
    }

    /** Asks the page itself where it is and whether it is
     *  done loading. WebView.url reports a navigation's
     *  TARGET as soon as it starts; location.href only
     *  moves when the new document commits. */
    private PageLoadTracker.DocumentProbe readDocumentProbe() {
        try {
            WebView view = getOrCreateWebView();
            String raw = evalRawOn(view, DOCUMENT_PROBE_SCRIPT,
                Math.min(config.evalTimeoutMs, PROBE_TIMEOUT_MS));
            String decoded = decodeJsJson(raw);
            if (decoded == null) return null;
            JSONObject obj = new JSONObject(decoded);
            String href = obj.optString("href", "");
            return new PageLoadTracker.DocumentProbe(
                href.isEmpty() ? null : href, obj.optBoolean("ready", false));
        } catch (Throwable t) {
            return null;
        }
    }

    // ------------------------------------------------------------
    // Waiting for navigations
    // ------------------------------------------------------------

    /** Waits for the navigation triggered by the last
     *  action: first for it to begin, then for its document
     *  to commit and finish loading. The baseline is passed
     *  in: a caller that triggers a navigation captures it
     *  BEFORE its own call, since onPageStarted can fire
     *  before that call returns. */
    private NavOutcome awaitNavigation(int generationBefore, String urlBefore,
                                       long detectMs, long finishMs) throws Exception {
        PageLoadTracker.DocumentProbe probe = null;
        boolean started = PageLoadTracker.didStart(
            loadTracker.snapshot(probe), generationBefore, urlBefore);
        long detectWaited = 0L;
        while (!started && detectWaited < detectMs && !loadTracker.hasDownload()) {
            sleep(config.pollMs);
            detectWaited += config.pollMs;
            if (loadTracker.currentGeneration() > generationBefore) {
                started = true;
                break;
            }
            PageLoadTracker.DocumentProbe fresh = readDocumentProbe();
            if (fresh != null) probe = fresh;
            started = PageLoadTracker.didStart(
                loadTracker.snapshot(probe), generationBefore, urlBefore);
        }
        if (loadTracker.hasDownload()) {
            PageLoadTracker.Snapshot snap = loadTracker.snapshot(probe);
            return new NavOutcome(started, false, snap.error, loadTracker.takeDownload());
        }
        if (!started) {
            PageLoadTracker.Snapshot snap = loadTracker.snapshot(probe);
            return new NavOutcome(false, false, snap.error, null);
        }
        boolean settled = PageLoadTracker.isSettled(
            loadTracker.snapshot(probe), generationBefore, urlBefore);
        long finishWaited = 0L;
        while (!settled && finishWaited < finishMs && !loadTracker.hasDownload()) {
            sleep(config.pollMs);
            finishWaited += config.pollMs;
            if (PageLoadTracker.isSettled(
                loadTracker.snapshot(null), generationBefore, urlBefore)) {
                settled = true;
                break;
            }
            PageLoadTracker.DocumentProbe fresh = readDocumentProbe();
            if (fresh != null) probe = fresh;
            settled = PageLoadTracker.isSettled(
                loadTracker.snapshot(probe), generationBefore, urlBefore);
        }
        PageLoadTracker.Snapshot snap = loadTracker.snapshot(probe);
        return new NavOutcome(true, settled, snap.error, loadTracker.takeDownload());
    }

    /** Waits for a navigation still in flight to finish,
     *  so an action does not act on a page whose history
     *  entry does not exist yet. Bounded. */
    private void awaitPendingLoad(long maxMs) throws Exception {
        long waited = 0L;
        while (loadTracker.isLoading() && waited < maxMs) {
            sleep(config.pollMs);
            waited += config.pollMs;
        }
    }

    /** Carries what the wait learned into the reported
     *  state: a load error, a download where a page should
     *  have been, and an honest still-loading note. */
    private JSONObject withLoadNote(JSONObject state, NavOutcome outcome) {
        List<String> notes = new ArrayList<>();
        if (outcome.download != null) {
            notes.add("the browser received a download (" + outcome.download
                + ") instead of a page, so the page did not change");
        }
        if (outcome.error != null) {
            notes.add("the page reported a load error: " + outcome.error);
        }
        if (outcome.started && !outcome.settled && outcome.download == null) {
            notes.add("the page was still loading when this state was read, so it may "
                + "be incomplete or still show the previous document");
        }
        if (notes.isEmpty()) return state;
        StringBuilder joined = new StringBuilder();
        for (String note : notes) {
            if (joined.length() > 0) joined.append("; ");
            joined.append(note);
        }
        String existing = state.optString("error", "");
        try {
            state.put("error", existing.isEmpty()
                ? joined.toString() : existing + "; " + joined);
        } catch (Throwable ignored) {}
        return state;
    }

    /** Smooth-scroll animations race the snapshot; wait
     *  until scrollY reads the same twice in a row. */
    private void awaitScrollSettle() {
        long deadline = System.currentTimeMillis() + config.scrollSettleMs;
        int last = -1;
        try {
            WebView view = getOrCreateWebView();
            while (System.currentTimeMillis() < deadline) {
                String raw = evalRawOn(view,
                    "String(Math.round(window.scrollY || 0))", PROBE_TIMEOUT_MS);
                String cleaned = raw == null ? "" : raw.replace("\"", "").trim();
                int y;
                try {
                    y = Integer.parseInt(cleaned);
                } catch (Throwable t) {
                    y = 0;
                }
                if (y == last) return;
                last = y;
                sleep(150L);
            }
        } catch (Throwable ignored) {}
    }

    /** Settle sequence after a mutating action: catch
     *  navigation, then scroll. */
    private NavOutcome awaitSettle(int generationBefore, String urlBefore) throws Exception {
        NavOutcome outcome = awaitNavigation(generationBefore, urlBefore,
            config.detectMs, 15_000L);
        if (!outcome.started) sleep(350L); // brief settle for SPA re-renders
        awaitScrollSettle();
        return outcome;
    }

    // ------------------------------------------------------------
    // State extraction
    // ------------------------------------------------------------

    /** Extracts interactive elements, DOM summary, page
     *  title, and URL from the committed document. */
    JSONObject extractState() throws Exception {
        String rawJson = evalRaw(domIndexingScript());
        JSONObject state;
        try {
            String clean = decodeJsJson(rawJson);
            state = new JSONObject(clean == null ? "{}" : clean);
        } catch (Throwable t) {
            state = new JSONObject();
            state.put("url", activeUrl() == null ? "" : activeUrl());
            state.put("title", "");
            state.put("error", "Failed to parse DOM state: " + t.getMessage());
        }
        int errors = 0;
        synchronized (logLock) {
            for (ConsoleLog log : consoleLogs) {
                if ("ERROR".equals(log.level)) errors++;
            }
        }
        state.put("consoleErrorCount", errors);
        JSONArray notices = new JSONArray();
        for (String notice : takeNotices()) notices.put(notice);
        state.put("notices", notices);
        if (!state.has("interactiveElements")) state.put("interactiveElements", new JSONArray());
        if (!state.has("textSummary")) state.put("textSummary", "");
        if (!state.has("scrollY")) state.put("scrollY", 0);
        if (!state.has("visibility")) state.put("visibility", "unknown");
        if (!state.has("documentVisibility")) state.put("documentVisibility", "unknown");
        if (!state.has("hasFocus")) state.put("hasFocus", false);
        return state;
    }

    private String domIndexingScript() {
        return DOM_INDEXING_SCRIPT_TEMPLATE
            .replace("__MAX_ELEMENTS__", String.valueOf(config.domMaxElements))
            .replace("__MAX_TEXT__", String.valueOf(config.domTextMaxChars));
    }

    // ------------------------------------------------------------
    // The operations the tools call
    // ------------------------------------------------------------

    /** Navigate to an external URL, a localhost dev
     *  server, or a workspace HTML file served under the
     *  workspace host. Fails, rather than reporting the
     *  previous page, when the target produces no page. */
    JSONObject navigate(String url) throws Exception {
        String detail = url.length() > 120 ? url.substring(0, 120) : url;
        track("navigate", detail, true);
        try {
            String target = url.trim();
            Uri uri = Uri.parse(target);
            if (config.workspaceHost.equals(uri.getHost())) {
                String rel = sanitizeRelPath(uri.getPath());
                if (rel == null || resolveWorkspaceFile(rel) == null) {
                    throw new Exception("Workspace file not found: " + rel
                        + " (workspace: " + workspaceRoot.getPath() + ")");
                }
                baseUrlPath = rel;
            } else {
                baseUrlPath = null;
            }
            // The document on screen BEFORE the load, read
            // from the page: a provisional WebView.url can
            // already be the target.
            String before = committedPageUrl();
            loadTracker.clearDownload();
            final int generationBefore = loadTracker.currentGeneration();
            final WebView wv = getOrCreateWebView();
            onMain(() -> {
                wv.loadUrl(target);
                return null;
            });
            NavOutcome outcome = awaitNavigation(generationBefore, before,
                config.detectMs, config.navigateTimeoutMs);
            // A download is a failure whether or not a
            // navigation was observed: either way no
            // document is coming and the browser still
            // shows the previous page.
            if (outcome.download != null || !outcome.started) {
                track("navigate", detail, false);
                throw new Exception(describeFailedNavigation(target, outcome));
            }
            awaitScrollSettle();
            return withLoadNote(extractState(), outcome);
        } catch (Exception e) {
            track("navigate", detail, false);
            throw e;
        }
    }

    /** Why nothing loaded, in plain words for the model. */
    private String describeFailedNavigation(String target, NavOutcome outcome) {
        if (outcome.download != null) {
            return "The browser did not open '" + target + "': the response was a download ("
                + outcome.download + "), which WebView does not display. The page did not change.";
        }
        return "The browser never started loading '" + target + "', so nothing changed. "
            + "WebView refuses some targets outright (downloads, mailto:/intent:/blob: "
            + "schemes, unsupported content types) and reports no error for them. Check "
            + "the URL and how the server answers it (an attachment or non-page content "
            + "type will not open here).";
    }

    /** Click an interactive element by its assigned index
     *  or CSS selector. The selector was already chosen
     *  over the id by the runners when both were given. */
    JSONObject click(Long elementId, String selector) throws Exception {
        String detail = selector != null
            ? (selector.length() > 80 ? selector.substring(0, 80) : selector)
            : "#" + elementId;
        track("click", detail, true);
        String js = buildClickJs(elementId, selector);
        String before = committedPageUrl();
        int generationBefore = loadTracker.currentGeneration();
        try {
            String raw = evalRaw(js);
            String error = parseActionError(raw);
            if (error != null) {
                track("click", detail, false);
                throw new Exception(error);
            }
            NavOutcome outcome = awaitSettle(generationBefore, before);
            JSONObject state = withActionNote(extractState(), raw);
            return withLoadNote(state, outcome);
        } catch (Exception e) {
            track("click", detail, false);
            throw e;
        }
    }

    /** Type text into an input or textarea element. The
     *  text never reaches the track or a diag line. */
    JSONObject type(Long elementId, String selector, String text, boolean clearFirst) throws Exception {
        String detail = selector != null
            ? (selector.length() > 40 ? selector.substring(0, 40) : selector)
            : "#" + elementId;
        track("type", detail, true);
        String js = buildTypeJs(elementId, selector, text, clearFirst);
        String before = committedPageUrl();
        int generationBefore = loadTracker.currentGeneration();
        try {
            String raw = evalRaw(js);
            String error = parseActionError(raw);
            if (error != null) {
                track("type", detail, false);
                throw new Exception(error);
            }
            NavOutcome outcome = awaitSettle(generationBefore, before);
            JSONObject state = withActionNote(extractState(), raw);
            return withLoadNote(state, outcome);
        } catch (Exception e) {
            track("type", detail, false);
            throw e;
        }
    }

    /** Carries the page's own warning (a disabled control)
     *  into the returned state. The selector-over-id note
     *  is the runners' to add, as in the original's split. */
    private JSONObject withActionNote(JSONObject state, String raw) {
        String warning = parseActionWarning(raw);
        if (warning == null || warning.isEmpty()) return state;
        String existing = state.optString("error", "");
        try {
            state.put("error", existing.isEmpty() ? warning : existing + "; " + warning);
        } catch (Throwable ignored) {}
        return state;
    }

    /** Scroll the viewport by a signed pixel delta. */
    JSONObject scroll(long dx, long dy) throws Exception {
        track("scroll", dx + "," + dy + "px", true);
        evalRaw("window.scrollBy({ top: " + dy + ", left: " + dx + ", behavior: 'instant' });");
        awaitScrollSettle();
        return extractState();
    }

    /** Reload the current page in place. Console logs are
     *  preserved. */
    JSONObject refresh() throws Exception {
        track("refresh", "reload", true);
        String before = committedPageUrl();
        final int generationBefore = loadTracker.currentGeneration();
        final WebView wv = getOrCreateWebView();
        onMain(() -> {
            wv.reload();
            return null;
        });
        NavOutcome outcome = awaitSettle(generationBefore, before);
        return withLoadNote(extractState(), outcome);
    }

    /** Blocks until a condition holds on the current page:
     *  "selector", "text", or "url_contains". The runners
     *  validate the condition word and clamp the timeout
     *  before the call arrives. */
    JSONObject waitFor(String condition, String value, long timeoutMs) throws Exception {
        String shown = value.length() > 60 ? value.substring(0, 60) : value;
        track("wait", condition + "=" + shown, true);
        String predicate;
        String encoded = JSONObject.quote(value);
        switch (condition.toLowerCase(Locale.US)) {
            case "selector":
                predicate = "(function(){ const el = document.querySelector(" + encoded + "); "
                    + "if (!el) return false; const r = el.getBoundingClientRect(); "
                    + "const s = window.getComputedStyle(el); return s.display !== 'none' "
                    + "&& s.visibility !== 'hidden' && r.width > 0 && r.height > 0; })()";
                break;
            case "text":
                predicate = "((document.body ? (document.body.innerText || '') : '')"
                    + ".indexOf(" + encoded + ") !== -1)";
                break;
            case "url_contains":
                predicate = "window.location.href.indexOf(" + encoded + ") !== -1";
                break;
            default:
                throw new Exception("Unknown condition '" + condition
                    + "'. Use selector, text, or url_contains.");
        }
        String js = "(function(){ try { return JSON.stringify({ ok: true, hit: !!("
            + predicate + ") }); } catch(e) { return JSON.stringify({ ok: false, error: String(e) }); } })()";
        long deadline = System.currentTimeMillis() + timeoutMs;
        while (System.currentTimeMillis() < deadline) {
            Boolean hit = parsePredicateHit(evalRaw(js));
            if (hit == null) {
                throw new Exception("Wait condition script failed on this page.");
            }
            if (hit) {
                awaitScrollSettle();
                return extractState();
            }
            sleep(250L);
        }
        track("wait", condition + "=" + shown, false);
        throw new Exception("Timed out after " + timeoutMs + "ms waiting for "
            + condition + " '" + value + "'.");
    }

    /** Cheap read of the current URL and title, from the
     *  page itself. */
    String[] getUrl() throws Exception {
        String raw = evalRaw("(function(){ try { return JSON.stringify({ href: String(window.location.href || ''), title: String(document.title || '') }); } catch (e) { return ''; } })()");
        String url = "";
        String title = "";
        try {
            String decoded = decodeJsJson(raw);
            if (decoded != null && !decoded.isEmpty()) {
                JSONObject obj = new JSONObject(decoded);
                url = obj.optString("href", "");
                title = obj.optString("title", "");
            }
        } catch (Throwable ignored) {}
        if (url.isEmpty()) {
            final WebView wv = getOrCreateWebView();
            String[] fallback = onMain(() -> new String[]{
                wv.getUrl() == null ? "" : wv.getUrl(),
                wv.getTitle() == null ? "" : wv.getTitle()});
            url = fallback[0];
            title = fallback[1];
        }
        track("url", url.length() > 80 ? url.substring(0, 80) : url, true);
        return new String[]{url, title};
    }

    /** Ask Android to resolve the user's browser. Ok here
     *  means the request was dispatched; nothing about the
     *  other browser is verified, and the tool's success
     *  text says exactly that. */
    void openExternal(String url) throws Exception {
        Uri uri = Uri.parse(url);
        String scheme = uri.getScheme() == null ? "" : uri.getScheme().toLowerCase(Locale.US);
        if (!("http".equals(scheme) || "https".equals(scheme))
            || uri.getHost() == null || uri.getHost().isEmpty()) {
            throw new Exception("Use an absolute http or https URL");
        }
        Intent intent = new Intent(Intent.ACTION_VIEW, uri)
            .addCategory(Intent.CATEGORY_BROWSABLE)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        appContext.startActivity(intent);
        track("open_external", "dispatched", true);
    }

    // ------------------------------------------------------------
    // History steps
    // ------------------------------------------------------------

    JSONObject back() throws Exception {
        return historyStep(true);
    }

    JSONObject forward() throws Exception {
        return historyStep(false);
    }

    /** Shared body of back and forward. Two things must
     *  hold before a step is judged, or the retry walks
     *  backwards through entries the caller never asked to
     *  skip: the current navigation is finished first, and
     *  the landing is only judged once its own load has
     *  settled. */
    private JSONObject historyStep(final boolean back) throws Exception {
        String action = back ? "back" : "forward";
        track(action, "history", true);
        awaitPendingLoad(config.pendingLoadMs);
        BrowserHistory.Position start = historyPosition();
        if (start == null) {
            throw new Exception("The browser has no history to step through yet.");
        }
        final WebView wv = getOrCreateWebView();
        boolean canGo = onMain(() -> back ? wv.canGoBack() : wv.canGoForward());
        if (!canGo) {
            throw new Exception(back ? "No previous page in history." : "No next page in history.");
        }
        String startUrl = start.url != null ? start.url : committedPageUrl();
        if (startUrl == null) startUrl = "";
        int attempts = 0;
        while (true) {
            attempts++;
            BrowserHistory.Position from = historyPosition();
            if (from == null) from = start;
            final int targetIndex = BrowserHistory.targetIndex(from.index, back);
            final int baseline = loadTracker.currentGeneration();
            onMain(() -> {
                wv.goBackOrForward(back ? -1 : 1);
                return null;
            });
            boolean reached = awaitHistoryIndex(targetIndex, 5_000L);
            BrowserHistory.Position position = historyPosition();
            if (position == null) position = from;
            NavOutcome outcome = awaitNavigation(baseline, startUrl,
                config.detectMs, 8_000L);
            final boolean canStepFurther = onMain(() -> back ? wv.canGoBack() : wv.canGoForward());
            BrowserHistory.Outcome decision = BrowserHistory.decide(
                startUrl, targetIndex, position, reached, back,
                attempts, config.historyMaxAttempts, canStepFurther);
            switch (decision.kind) {
                case BrowserHistory.LANDED: {
                    awaitScrollSettle();
                    return withLoadNote(extractState(), outcome);
                }
                case BrowserHistory.CORRECT: {
                    boolean landed = awaitLandOnIndex(decision.index);
                    awaitScrollSettle();
                    if (!landed) {
                        outcome = outcome.withError(
                            "The browser skipped the requested history entry and could "
                                + "not restore it. The displayed page is not the requested destination.");
                    }
                    return withLoadNote(extractState(), outcome);
                }
                case BrowserHistory.BOUNCE: {
                    // Step again from the new position.
                    break;
                }
                default: { // STALLED
                    awaitScrollSettle();
                    if (outcome.error == null) {
                        outcome = outcome.withError(decision.reason);
                    }
                    return withLoadNote(extractState(), outcome);
                }
            }
        }
    }

    /** Where the WebView stands in its own back/forward
     *  list, or null if unavailable. */
    private BrowserHistory.Position historyPosition() {
        try {
            final WebView wv = getOrCreateWebView();
            return onMain(() -> {
                android.webkit.WebBackForwardList list = wv.copyBackForwardList();
                if (list == null) return null;
                int index = list.getCurrentIndex();
                android.webkit.WebHistoryItem item = list.getItemAtIndex(index);
                return new BrowserHistory.Position(
                    index, list.getSize(), item == null ? null : item.getUrl());
            });
        } catch (Throwable t) {
            return null;
        }
    }

    /** Waits for the back/forward list to arrive at the
     *  index. True when the list was OBSERVED there, even
     *  if it has since moved off it. Bounded. */
    private boolean awaitHistoryIndex(int index, long timeoutMs) throws Exception {
        long waited = 0L;
        boolean observed = false;
        while (waited < timeoutMs) {
            BrowserHistory.Position position = historyPosition();
            if (position != null && position.index == index) observed = true;
            if (observed && !loadTracker.isLoading()) return true;
            sleep(config.pollMs);
            waited += config.pollMs;
        }
        BrowserHistory.Position position = historyPosition();
        return observed || (position != null && position.index == index);
    }

    /** Steps until the index is the current entry, within
     *  the history-step budget. */
    private boolean awaitLandOnIndex(int index) throws Exception {
        BrowserHistory.Position current = historyPosition();
        if (current == null) return false;
        if (current.index == index) return true;
        final WebView wv = getOrCreateWebView();
        final int delta = index - current.index;
        onMain(() -> {
            wv.evaluateJavascript("history.go(" + delta + ");", null);
            return null;
        });
        awaitHistoryIndex(index, 3_000L);
        BrowserHistory.Position after = historyPosition();
        return after != null && after.index == index;
    }

    // ------------------------------------------------------------
    // Sandboxed eval
    // ------------------------------------------------------------

    /** Evaluates JavaScript in the page inside a sandboxed
     *  wrapper: the completion value (or an explicit
     *  return) is the result, and both runtime throws and
     *  syntax errors surface as the outcome's error instead
     *  of a bare null. A Promise result is staged into the
     *  page by the script and polled here. */
    JSONObject evalUser(String code) throws Exception {
        String detail = code.replace('\n', ' ');
        if (detail.length() > 80) detail = detail.substring(0, 80);
        try {
            JSONObject outcome = parseEvalOutcome(evalRaw(buildEvalJs(code)));
            if (outcome.optBoolean("ok", false)
                && PROMISE_SENTINEL.equals(outcome.optString("value", ""))) {
                outcome = awaitStagedPromise(config.promiseTimeoutMs);
            }
            track("eval", detail, outcome.optBoolean("ok", false));
            JSONArray notices = new JSONArray();
            for (String notice : takeNotices()) notices.put(notice);
            outcome.put("notices", notices);
            if (!outcome.has("value") || outcome.isNull("value")) {
                // The wire shape carries value as a string.
                Object value = outcome.opt("value");
                outcome.put("value", value == null || value == JSONObject.NULL
                    ? JSONObject.NULL : String.valueOf(value));
            }
            return outcome;
        } catch (Exception e) {
            track("eval", detail, false);
            JSONObject outcome = new JSONObject();
            outcome.put("ok", false);
            outcome.put("value", JSONObject.NULL);
            outcome.put("error", e.getMessage() == null ? "Evaluation failed" : e.getMessage());
            JSONArray notices = new JSONArray();
            for (String notice : takeNotices()) notices.put(notice);
            outcome.put("notices", notices);
            return outcome;
        }
    }

    /** Polls for the value a staged promise parked in the
     *  page. A promise that never settles and a page that
     *  navigated away mid-await are told apart by the probe
     *  script, as in the original. */
    private JSONObject awaitStagedPromise(long timeoutMs) throws Exception {
        long deadline = System.currentTimeMillis() + timeoutMs;
        while (System.currentTimeMillis() < deadline) {
            JSONObject staged = parseEvalOutcome(evalRaw(STAGED_PROMISE_PROBE_SCRIPT));
            if (staged.optBoolean("ok", false)
                && !PROMISE_SENTINEL.equals(staged.optString("value", ""))) {
                return staged;
            }
            if (!staged.optBoolean("ok", false)) return staged;
            sleep(150L);
        }
        JSONObject outcome = new JSONObject();
        outcome.put("ok", false);
        outcome.put("value", JSONObject.NULL);
        outcome.put("error", "Promise did not settle within " + timeoutMs + "ms");
        return outcome;
    }

    /** Parses a sandboxed eval envelope into an outcome
     *  object: {ok, value, error} with value rendered as a
     *  string, the shape the core's BrowserEvalOutcome
     *  carries. */
    private JSONObject parseEvalOutcome(String raw) throws Exception {
        JSONObject outcome = new JSONObject();
        String decoded = decodeJsJson(raw);
        if (decoded == null) {
            outcome.put("ok", false);
            outcome.put("value", JSONObject.NULL);
            outcome.put("error", "No result returned from evaluation.");
            return outcome;
        }
        try {
            JSONObject obj = new JSONObject(decoded);
            boolean ok = obj.optBoolean("ok", false);
            outcome.put("ok", ok);
            if (ok) {
                Object value = obj.opt("value");
                if (value == null || value == JSONObject.NULL) {
                    outcome.put("value", "null");
                } else if (value instanceof String) {
                    outcome.put("value", value);
                } else {
                    outcome.put("value", value.toString());
                }
                outcome.put("error", JSONObject.NULL);
            } else {
                outcome.put("value", JSONObject.NULL);
                String error = obj.optString("error", "");
                outcome.put("error", error.isEmpty() ? "Unknown error" : error);
            }
            return outcome;
        } catch (Throwable t) {
            // The page returned something non-envelope (a
            // raw expression); pass it through as the value.
            outcome.put("ok", true);
            outcome.put("value", decoded);
            outcome.put("error", JSONObject.NULL);
            return outcome;
        }
    }

    // ------------------------------------------------------------
    // Screenshot
    // ------------------------------------------------------------

    /** Captures a screenshot of the current page as a
     *  JPEG, saves it into the workspace under the
     *  configured screenshots dir, and reports what was
     *  saved. A blank frame is a failure, never evidence. */
    JSONObject screenshot() throws Exception {
        try {
            final WebView wv = getOrCreateWebView();
            awaitCaptureFrame(wv);
            JSONObject shot = onMain(() -> {
                int width = wv.getWidth() > 0 ? wv.getWidth() : config.viewportWidthPx;
                int height = wv.getHeight() > 0 ? wv.getHeight() : config.viewportHeightPx;
                if (wv.getWidth() <= 0 || wv.getHeight() <= 0) {
                    wv.measure(
                        View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY),
                        View.MeasureSpec.makeMeasureSpec(height, View.MeasureSpec.EXACTLY));
                    wv.layout(0, 0, width, height);
                }
                // DOM scroll offset and DPR, read on the
                // captured view itself.
                double domScrollX = 0.0;
                double domScrollY = 0.0;
                double dpr = appContext.getResources().getDisplayMetrics().density;
                try {
                    String raw = evalRawSync(wv,
                        "(function(){ try { return JSON.stringify({ "
                            + "x: Number(window.scrollX || window.pageXOffset || 0), "
                            + "y: Number(window.scrollY || window.pageYOffset || 0), "
                            + "dpr: Number(window.devicePixelRatio || 1) "
                            + "}); } catch(e) { return ''; } })()");
                    String decoded = decodeJsJson(raw);
                    if (decoded != null && !decoded.isEmpty()) {
                        JSONObject obj = new JSONObject(decoded);
                        domScrollX = obj.optDouble("x", 0.0);
                        domScrollY = obj.optDouble("y", 0.0);
                        double read = obj.optDouble("dpr", 0.0);
                        if (read > 0.0) dpr = read;
                    }
                } catch (Throwable ignored) {}
                int scrollXPx = (int) Math.round(domScrollX * dpr);
                int scrollYPx = (int) Math.round(domScrollY * dpr);

                Bitmap bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
                Canvas canvas = new Canvas(bitmap);
                int prevLayer = wv.getLayerType();
                try {
                    wv.setLayerType(View.LAYER_TYPE_SOFTWARE, null);
                    int saveCount = canvas.save();
                    canvas.translate(-scrollXPx, -scrollYPx);
                    wv.draw(canvas);
                    canvas.restoreToCount(saveCount);
                } finally {
                    wv.setLayerType(prevLayer, null);
                }
                // A detached or blank compositor frame is a
                // capture failure, never visual evidence.
                Bitmap sample = Bitmap.createScaledBitmap(bitmap, 64, 64, true);
                int[] colors = new int[64 * 64];
                sample.getPixels(colors, 0, 64, 0, 0, 64, 64);
                sample.recycle();
                boolean varied = false;
                for (int color : colors) {
                    if (color != colors[0]) { varied = true; break; }
                }
                if (!varied) {
                    bitmap.recycle();
                    throw new Exception("The browser produced an empty frame. No screenshot was attached.");
                }
                java.io.ByteArrayOutputStream baos = new java.io.ByteArrayOutputStream();
                bitmap.compress(Bitmap.CompressFormat.JPEG, 90, baos);
                bitmap.recycle();
                byte[] jpeg = baos.toByteArray();

                String filename = new SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US)
                    .format(new Date()) + ".jpg";
                String relPath = config.screenshotsDir + "/" + filename;
                File target = new File(workspaceRoot, relPath);
                if (target.getParentFile() != null) target.getParentFile().mkdirs();
                FileOutputStream out = new FileOutputStream(target);
                out.write(jpeg);
                out.close();

                JSONObject result = new JSONObject();
                result.put("filename", filename);
                result.put("relPath", relPath);
                result.put("sizeBytes", jpeg.length);
                result.put("mime", "image/jpeg");
                return result;
            });
            track("screenshot", shot.optString("filename", ""), true);
            return shot;
        } catch (Exception e) {
            track("screenshot", "failed", false);
            throw e;
        }
    }

    /** A synchronous evaluateJavascript for use inside an
     *  onMain block (the capture path already holds the
     *  main thread, so the latch shape cannot be used). */
    private String evalRawSync(WebView wv, String code) {
        final AtomicReference<String> result = new AtomicReference<>();
        final CountDownLatch latch = new CountDownLatch(1);
        wv.evaluateJavascript(code, value -> {
            result.set(value);
            latch.countDown();
        });
        try {
            latch.await(500L, TimeUnit.MILLISECONDS);
        } catch (Throwable ignored) {}
        return result.get();
    }

    private void requireVisibleCapture(WebView view) throws Exception {
        boolean visible = onMain(() ->
            view.isAttachedToWindow() && view.isShown()
                && view.getWindowVisibility() == View.VISIBLE);
        if (!visible) {
            throw new Exception("The page is in the offscreen browser, which is not "
                + "drawn right now. Retry when the browser has rendered. No image was captured.");
        }
    }

    /** Waits for a stable, rendered frame: document
     *  complete, fonts loaded, images complete, no finite
     *  animation still running, then one visual state
     *  callback. */
    private void awaitCaptureFrame(final WebView view) throws Exception {
        requireVisibleCapture(view);
        long deadline = System.currentTimeMillis() + 5_000L;
        boolean ready = false;
        while (System.currentTimeMillis() < deadline) {
            requireVisibleCapture(view);
            String raw = evalRawOn(view,
                "(function(){return document.visibilityState === 'visible' && document.readyState === 'complete' && "
                    + "(!document.fonts || document.fonts.status === 'loaded') && "
                    + "Array.from(document.images).every(function(i){ return i.complete; }) && "
                    + "(!document.getAnimations || !document.getAnimations().some(function(a){ "
                    + "var t=a.effect && a.effect.getComputedTiming(); "
                    + "return a.playState === 'running' && t && isFinite(t.endTime); }));})()",
                PROBE_TIMEOUT_MS);
            if ("true".equals(raw)) {
                ready = true;
                break;
            }
            sleep(100L);
        }
        if (!ready) {
            throw new Exception("Page is hidden, loading, or still animating. Wait for "
                + "a visible stable page and retry; no image was captured.");
        }
        final CountDownLatch frame = new CountDownLatch(1);
        onMain(() -> {
            view.postVisualStateCallback(System.nanoTime(), new WebView.VisualStateCallback() {
                @Override public void onComplete(long requestId) {
                    frame.countDown();
                }
            });
            return null;
        });
        if (!frame.await(2_000L, TimeUnit.MILLISECONDS)) {
            throw new Exception("Browser did not produce a rendered frame. Retry the screenshot; no image was captured.");
        }
        requireVisibleCapture(view);
    }

    // ------------------------------------------------------------
    // Page scripts
    // ------------------------------------------------------------

    /** Lookup prologue: by id only when no selector was
     *  supplied. The id attribute is the one the DOM
     *  indexing script assigns. */
    private static String elementLookupJs(Long elementId, String selector) {
        if (selector != null) {
            String missing = JSONObject.quote("No element matches selector '" + selector
                + "'. Re-run browser_get_dom for fresh ids.");
            return "const el = document.querySelector(" + JSONObject.quote(selector) + ");\n"
                + "if (!el) return { ok: false, error: " + missing + " };";
        }
        String missing = JSONObject.quote("Element with id " + elementId
            + " not found. The page re-rendered; re-run browser_get_dom for fresh ids.");
        return "const el = document.querySelector('[data-alpha83-id=\\\""
            + elementId + "\\\"]');\n"
            + "if (!el) return { ok: false, error: " + missing + " };";
    }

    private static final String DISABLED_WARNING_JS =
        ", warning: (el.disabled === true || el.getAttribute('aria-disabled') === 'true')"
            + " ? 'element is disabled, so this action most likely did nothing' : null";

    /** Page script for one click. */
    private static String buildClickJs(Long elementId, String selector) {
        return "(function() {\n"
            + elementLookupJs(elementId, selector) + "\n"
            + "el.scrollIntoView({ behavior: 'instant', block: 'center' });\n"
            + "el.focus();\n"
            + "el.click();\n"
            + "return { ok: true" + DISABLED_WARNING_JS + " };\n"
            + "})();";
    }

    /** Page script that types text into the target. */
    private static String buildTypeJs(Long elementId, String selector, String text, boolean clearFirst) {
        String encodedText = JSONObject.quote(text);
        String subject = selector != null
            ? "Element matching '" + selector + "'"
            : "Element " + elementId;
        String notTextField = JSONObject.quote(subject + " is a <");
        return "(function() {\n"
            + elementLookupJs(elementId, selector) + "\n"
            + "const tag = (el.tagName || '').toLowerCase();\n"
            + "if (tag !== 'input' && tag !== 'textarea' && tag !== 'select' && el.isContentEditable !== true) {\n"
            + "    return { ok: false, error: " + notTextField + " + tag + \", not a text field.\" };\n"
            + "}\n"
            + "el.scrollIntoView({ behavior: 'instant', block: 'center' });\n"
            + "el.focus();\n"
            + (clearFirst ? "el.value = '';\n" : "")
            + "el.value = (el.value || '') + " + encodedText + ";\n"
            + "el.dispatchEvent(new Event('input', { bubbles: true }));\n"
            + "el.dispatchEvent(new Event('change', { bubbles: true }));\n"
            + "return { ok: true" + DISABLED_WARNING_JS + " };\n"
            + "})();";
    }

    /** Builds the sandboxed eval script for code. The
     *  eval-first, Function-retry shape is the original's
     *  buildEvalJs: bare trailing expressions work through
     *  eval's completion value, an explicit return works
     *  through the retry, and a thenable result is staged
     *  for polling. */
    private static String buildEvalJs(String code) {
        String literal = JSONObject.quote(code);
        return "(function() {\n"
            + STAGE_PROMISE_FN + "\n"
            + "function __stageOf(v) {\n"
            + "    const staged = __alpha83Stage(v);\n"
            + "    return staged === null ? null : JSON.stringify({ ok: true, value: \"" + PROMISE_SENTINEL + "\" });\n"
            + "}\n"
            + "try {\n"
            + "    let __v = eval(" + literal + ");\n"
            + "    const __s = __stageOf(__v);\n"
            + "    if (__s !== null) return __s;\n"
            + "    return JSON.stringify({ ok: true, value: __v === undefined ? null : __v });\n"
            + "} catch (e) {\n"
            + "    if (e instanceof SyntaxError) {\n"
            + "        try {\n"
            + "            const __AsyncFunction = (function() {\n"
            + "                try { return Object.getPrototypeOf(async function(){}).constructor; } catch(_) { return null; }\n"
            + "            })() || Function;\n"
            + "            const __f = (typeof __AsyncFunction === 'function' && __AsyncFunction !== Function)\n"
            + "                ? new __AsyncFunction(" + literal + ")\n"
            + "                : new Function(" + literal + ");\n"
            + "            const __r = __f.call(window);\n"
            + "            const __s = __stageOf(__r);\n"
            + "            if (__s !== null) return __s;\n"
            + "            return JSON.stringify({ ok: true, value: __r === undefined ? null : __r });\n"
            + "        } catch (e2) {\n"
            + "            return JSON.stringify({ ok: false, error: String(e2 && e2.message || e2) });\n"
            + "        }\n"
            + "    }\n"
            + "    return JSON.stringify({ ok: false, error: String(e && e.message || e) });\n"
            + "}\n"
            + "})();";
    }

    private static final String STAGE_PROMISE_FN =
        "function __alpha83Stage(v) {\n"
            + "    if (v !== undefined && v !== null && typeof v.then === 'function') {\n"
            + "        window.__alpha83Async = null;\n"
            + "        window.__alpha83AsyncActive = true;\n"
            + "        Promise.resolve(v).then(\n"
            + "            function(pv) {\n"
            + "                try {\n"
            + "                    window.__alpha83Async = JSON.stringify({ ok: true, value: pv === undefined ? null : pv });\n"
            + "                } catch (e) {\n"
            + "                    window.__alpha83Async = JSON.stringify({ ok: false, error: String(e && e.message || e) });\n"
            + "                }\n"
            + "                window.__alpha83AsyncActive = false;\n"
            + "            },\n"
            + "            function(pe) {\n"
            + "                window.__alpha83Async = JSON.stringify({ ok: false, error: String(pe && pe.message || pe) });\n"
            + "                window.__alpha83AsyncActive = false;\n"
            + "            }\n"
            + "        );\n"
            + "        return { ok: true, value: \"" + PROMISE_SENTINEL + "\" };\n"
            + "    }\n"
            + "    return null;\n"
            + "}";

    private static final String STAGED_PROMISE_PROBE_SCRIPT =
        "(function(){\n"
            + "    try {\n"
            + "        if (typeof window.__alpha83Async === 'string') return String(window.__alpha83Async);\n"
            + "        if (window.__alpha83AsyncActive !== true) {\n"
            + "            return JSON.stringify({ ok: false, error: \"the page navigated away before the promise settled\" });\n"
            + "        }\n"
            + "        return JSON.stringify({ ok: true, value: \"" + PROMISE_SENTINEL + "\" });\n"
            + "    } catch (e) { return JSON.stringify({ ok: false, error: String(e) }); }\n"
            + "})();";

    private static final String DOCUMENT_PROBE_SCRIPT =
        "(function(){ try { return JSON.stringify({ "
            + "href: String(window.location.href || ''), "
            + "ready: document.readyState === 'complete' }); } catch (e) { return ''; } })()";

    /** Hidden WebViews do not advance smooth scroll
     *  animations reliably. Keep page behavior intact
     *  while visible; normalize only hidden tool actions. */
    private static final String HIDDEN_SCROLL_SCRIPT =
        "(function(){\n"
            + "  if(window.__alpha83HiddenScroll){window.__alpha83UpdateScroll();return;}\n"
            + "  window.__alpha83HiddenScroll=true;\n"
            + "  var style=document.createElement('style');\n"
            + "  style.setAttribute('data-alpha83-scroll','');\n"
            + "  (document.head || document.documentElement).appendChild(style);\n"
            + "  function hidden(){return document.hidden || window.__alpha83SurfaceHidden;}\n"
            + "  function update(){style.textContent=hidden() ? '*{scroll-behavior:auto!important}' : '';}\n"
            + "  window.__alpha83UpdateScroll=update;\n"
            + "  document.addEventListener('visibilitychange',update); update();\n"
            + "  function wrap(owner,name){\n"
            + "    var original=owner[name]; if(typeof original!=='function') return;\n"
            + "    owner[name]=function(){\n"
            + "      var args=Array.prototype.slice.call(arguments);\n"
            + "      if(hidden()) {\n"
            + "        if(args[0] && typeof args[0]==='object') args[0]=Object.assign({},args[0],{behavior:'instant'});\n"
            + "        else if(name==='scrollIntoView') args[0]={block:args[0]===false?'end':'start',behavior:'instant'};\n"
            + "        else args=[{left:Number(args[0]||0),top:Number(args[1]||0),behavior:'instant'}];\n"
            + "      }\n"
            + "      return original.apply(this,args);\n"
            + "    };\n"
            + "  }\n"
            + "  ['scroll','scrollTo','scrollBy'].forEach(function(n){wrap(window,n);wrap(Element.prototype,n);});\n"
            + "  wrap(Element.prototype,'scrollIntoView');\n"
            + "})();";

    /** Robust DOM indexing and interactive element
     *  extractor script, the original's
     *  DOM_INDEXING_SCRIPT with this app's id attribute and
     *  the element and text caps interpolated from the
     *  family's named settings. */
    private static final String DOM_INDEXING_SCRIPT_TEMPLATE =
        "(function() {\n"
            + "    try {\n"
            + "        let idCounter = 1;\n"
            + "        const elements = [];\n"
            + "        const interactiveSelectors = 'a, button, input, textarea, select, [role=\"button\"], [role=\"link\"], [role=\"checkbox\"], [role=\"menuitem\"], [role=\"tab\"], [tabindex]:not([tabindex=\"-1\"]), [onclick]';\n"
            + "        const nodes = document.querySelectorAll(interactiveSelectors);\n"
            + "        nodes.forEach(el => {\n"
            + "            const rect = el.getBoundingClientRect();\n"
            + "            const style = window.getComputedStyle(el);\n"
            + "            const isVisible = style.display !== 'none' &&\n"
            + "                              style.visibility !== 'hidden' &&\n"
            + "                              parseFloat(style.opacity || '1') > 0 &&\n"
            + "                              (rect.width > 0 || rect.height > 0 || el.tagName === 'INPUT');\n"
            + "            if (isVisible) {\n"
            + "                const harnessId = idCounter++;\n"
            + "                el.setAttribute('data-alpha83-id', String(harnessId));\n"
            + "                const inViewport = rect.top < window.innerHeight && rect.bottom > 0 &&\n"
            + "                                   rect.left < window.innerWidth && rect.right > 0;\n"
            + "                const disabled = el.disabled === true || el.getAttribute('aria-disabled') === 'true';\n"
            + "                elements.push({\n"
            + "                    id: harnessId,\n"
            + "                    tag: el.tagName.toLowerCase(),\n"
            + "                    type: el.getAttribute('type'),\n"
            + "                    name: el.getAttribute('name'),\n"
            + "                    text: (el.innerText || el.textContent || '').trim().substring(0, 100),\n"
            + "                    placeholder: el.getAttribute('placeholder'),\n"
            + "                    ariaLabel: el.getAttribute('aria-label'),\n"
            + "                    role: el.getAttribute('role'),\n"
            + "                    href: el.getAttribute('href'),\n"
            + "                    isVisible: true,\n"
            + "                    isClickable: true,\n"
            + "                    inViewport: inViewport,\n"
            + "                    disabled: disabled\n"
            + "                });\n"
            + "            }\n"
            + "        });\n"
            + "        const bodyText = (document.body ? (document.body.innerText || '') : '')\n"
            + "            .split('\\n')\n"
            + "            .map(l => l.trim())\n"
            + "            .filter(l => l.length > 0)\n"
            + "            .slice(0, 40)\n"
            + "            .join('\\n');\n"
            + "        return JSON.stringify({\n"
            + "            url: window.location.href,\n"
            + "            title: document.title || '',\n"
            + "            interactiveElements: elements.slice(0, __MAX_ELEMENTS__),\n"
            + "            textSummary: bodyText.substring(0, __MAX_TEXT__),\n"
            + "            consoleErrorCount: 0,\n"
            + "            scrollY: Math.round(window.scrollY || 0),\n"
            + "            visibility: window.__alpha83SurfaceHidden ? 'hidden' : document.visibilityState,\n"
            + "            documentVisibility: document.visibilityState,\n"
            + "            hasFocus: document.hasFocus()\n"
            + "        });\n"
            + "    } catch (e) {\n"
            + "        return JSON.stringify({\n"
            + "            url: window.location.href || '',\n"
            + "            title: document.title || '',\n"
            + "            interactiveElements: [],\n"
            + "            textSummary: '',\n"
            + "            error: String(e)\n"
            + "        });\n"
            + "    }\n"
            + "})();";

    /** Extracts the error message from a {ok:false,error}
     *  action envelope, or null on success. */
    private static String parseActionError(String raw) {
        String decoded = decodeJsJson(raw);
        if (decoded == null) return "No response from page script.";
        try {
            JSONObject obj = new JSONObject(decoded);
            if (obj.optBoolean("ok", false)) return null;
            String error = obj.optString("error", "");
            return error.isEmpty() ? "Unknown page script failure." : error;
        } catch (Throwable t) {
            return null; // non-envelope result = treat as success
        }
    }

    /** Extracts the warning from a {ok:true,warning}
     *  action envelope, or null when the action had
     *  nothing to report. */
    private static String parseActionWarning(String raw) {
        String decoded = decodeJsJson(raw);
        if (decoded == null) return null;
        try {
            JSONObject obj = new JSONObject(decoded);
            if (!obj.optBoolean("ok", false)) return null;
            String warning = obj.optString("warning", "");
            return warning.isEmpty() ? null : warning;
        } catch (Throwable t) {
            return null;
        }
    }

    /** Parses a {ok, hit} predicate envelope: true/false
     *  when the condition evaluated, null when the script
     *  itself threw. */
    private static Boolean parsePredicateHit(String raw) {
        String decoded = decodeJsJson(raw);
        if (decoded == null) return null;
        try {
            JSONObject obj = new JSONObject(decoded);
            if (!obj.optBoolean("ok", false)) return null;
            return obj.optBoolean("hit", false);
        } catch (Throwable t) {
            return null;
        }
    }

    /** Drops references so the WebView and its offscreen
     *  window can be released. Not wired to a tool; kept
     *  for the shell's lifecycle use. */
    void close() {
        try {
            onMain(() -> {
                if (webView != null) {
                    if (webView.getParent() instanceof ViewGroup) {
                        ((ViewGroup) webView.getParent()).removeView(webView);
                    }
                    webView.destroy();
                    webView = null;
                }
                offscreen.close();
                return null;
            });
        } catch (Throwable ignored) {}
    }
}
