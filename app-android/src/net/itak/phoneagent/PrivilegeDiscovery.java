package net.itak.phoneagent;

import android.content.Context;
import android.net.nsd.NsdManager;
import android.net.nsd.NsdServiceInfo;

import org.json.JSONObject;

import java.net.InetSocketAddress;
import java.net.Socket;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Finding the wireless debugging ports on this
 * phone, the way the Shizuku manager does: wireless
 * debugging advertises itself over mDNS as
 * _adb-tls-connect._tcp (the connect port) and
 * _adb-tls-pairing._tcp (the pairing port, only
 * while the pair screen is open).
 *
 * One job: ask NsdManager for one service type and
 * hand back the port it resolves, or 0 when nothing
 * answers in the time given. The ports change from
 * session to session; nothing here stores them past
 * the call, and no value found here is ever logged.
 */
public final class PrivilegeDiscovery {

    public static final String TYPE_CONNECT = "_adb-tls-connect._tcp";
    public static final String TYPE_PAIRING = "_adb-tls-pairing._tcp";

    /** The wireless debugging port range the sweep
     *  fallback scans: Android's TLS connect service
     *  picks from the ephemeral range. */
    static final int SWEEP_FIRST_PORT = 32768;
    static final int SWEEP_LAST_PORT = 60999;

    private PrivilegeDiscovery() {}

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    /** The privilege config JSON, or null. */
    private static JSONObject config() {
        try {
            String text = Core.nativePrivilegeConfigJson();
            return text != null ? new JSONObject(text) : null;
        } catch (Throwable t) {
            return null;
        }
    }

    /**
     * The connect port for a raise, in the bridge's
     * order (0.36.127, the adb-auto-enable take):
     * 1. The fixed port, when the named setting
     *    privilege_fixed_port_enabled is on and that
     *    port accepts a connection (a previous start
     *    switched adbd onto it).
     * 2. mDNS discovery of the wireless debugging
     *    connect service (the randomized TLS port).
     * 3. The sweep fallback: a bounded parallel
     *    socket scan of the ephemeral range, for the
     *    times mDNS finds nothing. A swept port is a
     *    candidate only; the starter's authenticated
     *    connect is the verification.
     * 0 when none of the three answers. Runs on the
     * caller's thread; call it off the UI thread.
     */
    public static int discoverConnectPort(Context ctx,
                                          long timeoutMs) {
        JSONObject cfg = config();
        if (cfg != null && cfg.optBoolean("fixed_port_enabled",
                false)) {
            int fixed = cfg.optInt("fixed_port", 5555);
            if (fixed > 0 && PrivilegeStarter.portAccepts(fixed)) {
                diag("privilege bridge: discovery took the"
                    + " fixed port " + fixed);
                return fixed;
            }
        }
        int found = discoverPort(ctx, TYPE_CONNECT, timeoutMs);
        if (found > 0) return found;
        int swept = sweepConnectPort(cfg);
        if (swept > 0) {
            diag("privilege bridge: discovery sweep found"
                + " a candidate port " + swept);
        }
        return swept;
    }

    /** The parallel socket sweep: worker threads
     *  from the named setting, one connect timeout
     *  from the named setting, first open port wins
     *  and stops the scan. */
    private static int sweepConnectPort(JSONObject cfg) {
        int threads = cfg != null
            ? cfg.optInt("sweep_threads", 32) : 32;
        int timeoutMs = cfg != null
            ? cfg.optInt("sweep_timeout_ms", 300) : 300;
        if (threads < 1) threads = 1;
        if (timeoutMs < 50) timeoutMs = 50;
        final AtomicInteger found = new AtomicInteger(0);
        final AtomicInteger next =
            new AtomicInteger(SWEEP_FIRST_PORT);
        ExecutorService pool =
            Executors.newFixedThreadPool(threads);
        try {
            for (int i = 0; i < threads; i++) {
                final int perSocketMs = timeoutMs;
                pool.execute(() -> {
                    while (found.get() == 0) {
                        int port = next.getAndIncrement();
                        if (port > SWEEP_LAST_PORT) return;
                        Socket socket = new Socket();
                        try {
                            socket.connect(new InetSocketAddress(
                                "127.0.0.1", port), perSocketMs);
                            found.compareAndSet(0, port);
                        } catch (Throwable ignored) {
                        } finally {
                            try { socket.close(); }
                            catch (Throwable ignored) {}
                        }
                    }
                });
            }
            pool.shutdown();
            // Bounded by the scan itself: every port
            // is tried once, each with its timeout.
            pool.awaitTermination(120, TimeUnit.SECONDS);
        } catch (Throwable t) {
            pool.shutdownNow();
        }
        return found.get();
    }

    /** Discover one service type and return its
     *  port, or 0 when none resolves in time. Runs
     *  on the caller's thread; call it off the UI
     *  thread. */
    public static int discoverPort(Context ctx, final String type,
                                   long timeoutMs) {
        final int[] found = {0};
        final CountDownLatch latch = new CountDownLatch(1);
        NsdManager nsd;
        try {
            nsd = (NsdManager) ctx.getSystemService(
                Context.NSD_SERVICE);
        } catch (Throwable t) {
            return 0;
        }
        if (nsd == null) return 0;
        final NsdManager.ResolveListener resolver =
            new NsdManager.ResolveListener() {
                @Override public void onResolveFailed(
                        NsdServiceInfo info, int errorCode) {
                    latch.countDown();
                }
                @Override public void onServiceResolved(
                        NsdServiceInfo info) {
                    if (info != null) found[0] = info.getPort();
                    latch.countDown();
                }
            };
        NsdManager.DiscoveryListener listener =
            new NsdManager.DiscoveryListener() {
                @Override public void onDiscoveryStarted(String type) {}
                @Override public void onServiceFound(NsdServiceInfo info) {
                    try {
                        nsd.resolveService(info, resolver);
                    } catch (Throwable t) {
                        latch.countDown();
                    }
                }
                @Override public void onServiceLost(NsdServiceInfo info) {}
                @Override public void onDiscoveryStopped(String type) {}
                @Override public void onStartDiscoveryFailed(
                        String type, int errorCode) {
                    latch.countDown();
                }
                @Override public void onStopDiscoveryFailed(
                        String type, int errorCode) {}
            };
        try {
            nsd.discoverServices(type, NsdManager.PROTOCOL_DNS_SD,
                listener);
            latch.await(timeoutMs, TimeUnit.MILLISECONDS);
        } catch (Throwable t) {
            return found[0];
        } finally {
            try { nsd.stopServiceDiscovery(listener); }
            catch (Throwable ignored) {}
        }
        return found[0];
    }
}
