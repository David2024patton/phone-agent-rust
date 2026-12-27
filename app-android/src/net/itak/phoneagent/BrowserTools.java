package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONObject;

import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;

/**
 * The ToolHost-facing door for the browser tools family
 * (KG20). ToolHost.executeTool routes every browser_* name
 * here, on the calling thread: the operations are
 * blocking page waits, so they run on this class's own
 * single browser thread and the answer comes back as one
 * JSON string in the perception host protocol shape:
 * {"ok": bool, ...} with a "state" object for state
 * operations, an "eval" outcome for browser_eval, a
 * "logs" array for browser_get_logs, a "shot" object for
 * browser_screenshot, and "url"/"title" for
 * browser_get_url. A failure is {"ok": false, "text":
 * plain sentence}, and the runners hand that sentence to
 * the model unchanged.
 *
 * One BrowserController lives for the process, so the
 * page, its history, and its console buffer survive
 * across calls, as the original's does. The "config"
 * object on every call carries the family's host caps
 * from the current settings, mapped by the core.
 *
 * No argument value is ever logged here: failures carry
 * only the operation's own plain sentence, and typed text
 * never reaches a diag line.
 */
public class BrowserTools {

    private static BrowserController controller;
    private static ExecutorService executor;

    private static synchronized BrowserController controller(Context ctx) {
        if (controller == null) {
            controller = new BrowserController(ctx);
        }
        if (executor == null) {
            executor = Executors.newSingleThreadExecutor(r -> {
                Thread thread = new Thread(r, "alpha83-browser-tools");
                thread.setDaemon(true);
                return thread;
            });
        }
        return controller;
    }

    /** Runs one browser tool by name and returns the
     *  reply JSON string. Never throws across the seam. */
    public static String execute(Context ctx, final String name, final JSONObject args) {
        final BrowserController browser = controller(ctx);
        try {
            Future<String> future = executor.submit(new Callable<String>() {
                @Override public String call() {
                    return run(browser, name, args == null ? new JSONObject() : args);
                }
            });
            // No clock gives up on the work (David's
            // ruling, 2026-12-22): the operations carry
            // their own bounded page waits inside.
            return future.get();
        } catch (Throwable t) {
            return fail("The browser tool could not run: "
                + t.getClass().getSimpleName());
        }
    }

    private static String run(BrowserController browser, String name, JSONObject args) {
        try {
            browser.applyConfig(args.optJSONObject("config"));
            switch (name) {
                case "browser_navigate":
                    return stateReply(browser.navigate(
                        required(args, "url")));
                case "browser_click":
                    return stateReply(browser.click(
                        optId(args), optStr(args, "selector")));
                case "browser_type":
                    return stateReply(browser.type(
                        optId(args), optStr(args, "selector"),
                        required(args, "text"),
                        args.optBoolean("clear_first", false)));
                case "browser_scroll":
                    return stateReply(browser.scroll(
                        args.optLong("dx", 0L), args.optLong("dy", 0L)));
                case "browser_get_dom":
                    return stateReply(browser.extractState());
                case "browser_read":
                    // browser_read is composed in the core
                    // from navigate and eval; the name never
                    // reaches the host. Answer honestly if
                    // it ever does.
                    return fail("browser_read runs in the core, not on the phone host.");
                case "browser_eval": {
                    JSONObject reply = new JSONObject();
                    reply.put("ok", true);
                    reply.put("eval", browser.evalUser(required(args, "code")));
                    return reply.toString();
                }
                case "browser_screenshot": {
                    JSONObject reply = new JSONObject();
                    reply.put("ok", true);
                    reply.put("shot", browser.screenshot());
                    return reply.toString();
                }
                case "browser_get_logs": {
                    JSONObject reply = new JSONObject();
                    reply.put("ok", true);
                    reply.put("logs", browser.getLogs(
                        optStr(args, "level"), optStr(args, "source"),
                        args.optBoolean("clear", false)));
                    return reply.toString();
                }
                case "browser_wait_for":
                    return stateReply(browser.waitFor(
                        required(args, "condition"), required(args, "value"),
                        args.optLong("timeout_ms", 5000L)));
                case "browser_back":
                    return stateReply(browser.back());
                case "browser_forward":
                    return stateReply(browser.forward());
                case "browser_refresh":
                    return stateReply(browser.refresh());
                case "browser_get_url": {
                    String[] urlTitle = browser.getUrl();
                    JSONObject reply = new JSONObject();
                    reply.put("ok", true);
                    reply.put("url", urlTitle[0]);
                    reply.put("title", urlTitle[1]);
                    return reply.toString();
                }
                case "browser_open_external":
                    browser.openExternal(required(args, "url"));
                    return okReply();
                default:
                    return fail("Unknown browser tool: " + name);
            }
        } catch (Throwable t) {
            String message = t.getMessage();
            return fail(message == null || message.isEmpty()
                ? "The browser tool failed: " + t.getClass().getSimpleName()
                : message);
        }
    }

    private static String required(JSONObject args, String key) throws Exception {
        String value = args.optString(key, "");
        if (value.isEmpty()) {
            throw new Exception("Missing required argument: " + key);
        }
        return value;
    }

    private static Long optId(JSONObject args) {
        if (args == null || args.isNull("id")) return null;
        return args.optLong("id", 0L);
    }

    private static String optStr(JSONObject args, String key) {
        if (args == null || args.isNull(key)) return null;
        String value = args.optString(key, "");
        return value.isEmpty() ? null : value;
    }

    private static String stateReply(JSONObject state) throws Exception {
        JSONObject reply = new JSONObject();
        reply.put("ok", true);
        reply.put("state", state);
        return reply.toString();
    }

    private static String okReply() {
        try {
            JSONObject reply = new JSONObject();
            reply.put("ok", true);
            return reply.toString();
        } catch (Throwable t) {
            return "{\"ok\":true}";
        }
    }

    private static String fail(String text) {
        try {
            JSONObject reply = new JSONObject();
            reply.put("ok", false);
            reply.put("text", text);
            return reply.toString();
        } catch (Throwable t) {
            return "{\"ok\":false,\"text\":\"The browser tool could not run.\"}";
        }
    }
}
