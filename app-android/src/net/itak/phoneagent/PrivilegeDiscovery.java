package net.itak.phoneagent;

import android.content.Context;
import android.net.nsd.NsdManager;
import android.net.nsd.NsdServiceInfo;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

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

    private PrivilegeDiscovery() {}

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
