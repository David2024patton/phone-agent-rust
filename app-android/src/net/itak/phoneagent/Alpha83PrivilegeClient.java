package net.itak.phoneagent;

import android.content.Context;
import android.net.Uri;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Parcel;

/**
 * The binder client for Alpha83's own privilege server
 * (0.36.59): every call the app makes into the server
 * goes through here, raw transact against
 * IAlpha83Privilege, guarded so no failure can crash a
 * caller. The binder is read from
 * Alpha83PrivilegeProvider's held static first (the
 * provider runs in this process), then by a provider
 * call. A dead binder is cleared and reported, never
 * retried blindly.
 *
 * Level honesty lives here too: levelReport() measures
 * the server uid through TX_GET_UID and the permission
 * through TX_CHECK_PERMISSION and maps the uid through
 * PrivilegeLevel. It never assumes.
 */
public final class Alpha83PrivilegeClient {
    private Alpha83PrivilegeClient() {}

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    private static void pulse(String event) {
        try {
            Core.nativePulse(event);
        } catch (Throwable ignored) {}
    }

    /** The live server binder, or null when none is held
     *  or the held one is dead. */
    public static IBinder binder(Context ctx) {
        Alpha83PrivilegeProvider.clearIfDead();
        IBinder held = Alpha83PrivilegeProvider.heldBinder();
        if (held != null) return held;
        if (ctx == null) return null;
        try {
            Bundle out = ctx.getContentResolver().call(
                Uri.parse("content://"
                    + IAlpha83Privilege.AUTHORITY),
                Alpha83PrivilegeProvider.METHOD_GET_BINDER,
                null, null);
            if (out != null) {
                IBinder b = out.getBinder(
                    Alpha83PrivilegeProvider.KEY_BINDER);
                if (b != null && b.isBinderAlive()) return b;
            }
        } catch (Throwable t) {
            diag("privilege bridge: the binder read failed ("
                + t.getClass().getSimpleName() + ")");
        }
        return null;
    }

    /** True when a server binder answers a ping. */
    public static boolean isAlive(Context ctx) {
        IBinder b = binder(ctx);
        if (b == null) return false;
        Parcel data = Parcel.obtain();
        Parcel reply = Parcel.obtain();
        try {
            data.writeInterfaceToken(IAlpha83Privilege.DESCRIPTOR);
            boolean ok = b.transact(IAlpha83Privilege.TX_PING,
                data, reply, 0);
            if (!ok) return false;
            reply.readException();
            return reply.readInt() == 1;
        } catch (Throwable t) {
            return false;
        } finally {
            data.recycle();
            reply.recycle();
        }
    }

    /** The server uid as measured, or -1 when no server
     *  answers. The getUid half of the level check. */
    public static int serverUid(Context ctx) {
        IBinder b = binder(ctx);
        if (b == null) return -1;
        Parcel data = Parcel.obtain();
        Parcel reply = Parcel.obtain();
        try {
            data.writeInterfaceToken(IAlpha83Privilege.DESCRIPTOR);
            if (!b.transact(IAlpha83Privilege.TX_GET_UID,
                    data, reply, 0)) {
                return -1;
            }
            reply.readException();
            return reply.readInt();
        } catch (Throwable t) {
            return -1;
        } finally {
            data.recycle();
            reply.recycle();
        }
    }

    /** Whether the server grants this app access. The
     *  checkPermission half of the level check. */
    public static boolean checkPermission(Context ctx) {
        IBinder b = binder(ctx);
        if (b == null) return false;
        Parcel data = Parcel.obtain();
        Parcel reply = Parcel.obtain();
        try {
            data.writeInterfaceToken(IAlpha83Privilege.DESCRIPTOR);
            data.writeString(IAlpha83Privilege.PACKAGE);
            if (!b.transact(
                    IAlpha83Privilege.TX_CHECK_PERMISSION,
                    data, reply, 0)) {
                return false;
            }
            reply.readException();
            return reply.readInt() == 1;
        } catch (Throwable t) {
            return false;
        } finally {
            data.recycle();
            reply.recycle();
        }
    }

    /** One measured level report, as JSON for the core
     *  and the settings surface: server_uid,
     *  permission_granted, level word, and the plain
     *  user line for that level. */
    public static org.json.JSONObject levelReportJson(Context ctx) {
        org.json.JSONObject out = new org.json.JSONObject();
        try {
            int uid = serverUid(ctx);
            boolean granted = uid >= 0 && checkPermission(ctx);
            PrivilegeLevel level = uid < 0
                ? PrivilegeLevel.NONE
                : PrivilegeLevel.fromUid(uid);
            out.put("server_uid", uid);
            out.put("permission_granted", granted);
            out.put("level", level.name());
            out.put("user_line", level.userLine);
            diag("privilege bridge: level " + level.name()
                + " uid " + uid + " permission " + granted);
            pulse("privilege_level_measured");
        } catch (Throwable t) {
            diag("privilege bridge: the level report failed ("
                + t.getClass().getSimpleName() + ")");
        }
        return out;
    }

    /** Runs one command on the server. Null when no
     *  server answered at all; a ShellRun otherwise,
     *  including refusals (exit -2). Blocking: call off
     *  the UI thread. */
    public static ShellRun exec(Context ctx, String[] command) {
        IBinder b = binder(ctx);
        if (b == null) return null;
        Parcel data = Parcel.obtain();
        Parcel reply = Parcel.obtain();
        try {
            data.writeInterfaceToken(IAlpha83Privilege.DESCRIPTOR);
            data.writeStringArray(command);
            if (!b.transact(IAlpha83Privilege.TX_EXEC,
                    data, reply, 0)) {
                return null;
            }
            reply.readException();
            int exit = reply.readInt();
            String output = reply.readString();
            pulse("privilege_call_dispatched");
            return new ShellRun(exit, false,
                output == null ? "" : output);
        } catch (Throwable t) {
            diag("privilege bridge: an exec call failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        } finally {
            data.recycle();
            reply.recycle();
        }
    }

    /** Sends input tool words on the server. True only
     *  when the server ran them and exited 0. Blocking:
     *  call off the UI thread. */
    public static boolean input(Context ctx, String[] words) {
        IBinder b = binder(ctx);
        if (b == null) return false;
        Parcel data = Parcel.obtain();
        Parcel reply = Parcel.obtain();
        try {
            data.writeInterfaceToken(IAlpha83Privilege.DESCRIPTOR);
            data.writeStringArray(words);
            if (!b.transact(IAlpha83Privilege.TX_INPUT,
                    data, reply, 0)) {
                return false;
            }
            reply.readException();
            return reply.readInt() == 0;
        } catch (Throwable t) {
            diag("privilege bridge: an input call failed ("
                + t.getClass().getSimpleName() + ")");
            return false;
        } finally {
            data.recycle();
            reply.recycle();
        }
    }
}
