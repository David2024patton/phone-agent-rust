package net.itak.phoneagent;

import android.content.Context;
import android.util.Base64;

import java.security.SecureRandom;

/**
 * The memory store key (Phase 9): 32 random bytes, generated
 * once on this phone, base64 encoded, and stored through
 * KeyVault under the record id "memory_db_key", so the key
 * itself is wrapped by the Android Keystore key KeyVault
 * owns and never sits beside the database it opens. The
 * core receives the key only through nativeMemoryOpen at
 * app start; the key value is never logged and never shown.
 */
public final class MemoryKey {
    private MemoryKey() {}

    /** The KeyVault record id the store key lives under. */
    public static final String RECORD_ID = "memory_db_key";

    /** The store key length, in bytes. */
    public static final int KEY_BYTES = 32;

    /**
     * Get the stored store key, creating and storing one
     * first when none exists yet. Null when the vault read
     * or the generation failed; the failure is logged in
     * plain words with no key material in the line.
     */
    private static String getOrCreate(Context ctx) {
        try {
            String existing = KeyVault.get(ctx, RECORD_ID);
            if (existing != null && !existing.isEmpty()) {
                return existing;
            }
            byte[] raw = new byte[KEY_BYTES];
            new SecureRandom().nextBytes(raw);
            String b64 = Base64.encodeToString(raw, Base64.NO_WRAP);
            KeyVault.put(ctx, RECORD_ID, b64);
            return b64;
        } catch (Throwable t) {
            try {
                Core.nativeDiag("memory: store key could not be "
                    + "prepared: " + t.getClass().getSimpleName());
            } catch (Throwable ignored) {}
            return null;
        }
    }

    /**
     * Open the memory store in the core with the stored
     * key, creating the key first on a fresh install. True
     * when the store opened. A failure is logged in plain
     * words and returns false; opening memory must never
     * block the app starting, so callers treat false as
     * "memory is not available this run" and carry on.
     */
    public static boolean open(Context ctx) {
        try {
            String b64 = getOrCreate(ctx);
            if (b64 == null || b64.isEmpty()) {
                Core.nativeDiag("memory: store not opened, no key "
                    + "is stored and one could not be made");
                return false;
            }
            boolean opened = Core.nativeMemoryOpen(b64);
            if (!opened) {
                Core.nativeDiag("memory: store not opened, the "
                    + "core refused the stored key");
            }
            return opened;
        } catch (Throwable t) {
            try {
                Core.nativeDiag("memory: store open failed: "
                    + t.getClass().getSimpleName());
            } catch (Throwable ignored) {}
            return false;
        }
    }
}
