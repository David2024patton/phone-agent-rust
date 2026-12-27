package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;

import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.util.Arrays;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * API keys for configured providers, wrapped by a key that never
 * leaves the Android Keystore. Each provider record's key is
 * encrypted with AES in GCM mode under a 256-bit keystore key and
 * stored as Base64 of the IV followed by the ciphertext in
 * app-private SharedPreferences, under the record id. Plaintext
 * keys are never logged, never passed to the core diagnostic
 * channel, and never shown: mask is the only display form. When
 * the keystore wrap itself fails on a device, the key falls back
 * to the same app-private preferences with a marker prefix and a
 * diagnostic line that says the wrap failed; app-private storage
 * is the floor, and the key value never appears in that line.
 */
public final class KeyVault {
    private KeyVault() {}

    public static final String PREFS_FILE = "provider_keys";

    /** Alias of the wrapping key inside the Android Keystore. */
    public static final String KEY_ALIAS = "alphaaide_provider_keys";

    public static final String KEYSTORE_TYPE = "AndroidKeyStore";
    public static final String TRANSFORMATION = "AES/GCM/NoPadding";
    public static final int KEY_SIZE_BITS = 256;
    public static final int GCM_TAG_BITS = 128;
    public static final int GCM_IV_BYTES = 12;

    /** Marker in front of a value stored without the keystore wrap
     *  after a wrap failure, so get can tell the two forms apart. */
    public static final String FALLBACK_PREFIX = "unwrapped:";

    /** The only display form of a saved key: eight bullet marks
     *  (U+2022, written as escapes so the source stays plain ASCII),
     *  the same for every key, carrying no real characters. */
    public static final String MASK =
        "\u2022\u2022\u2022\u2022\u2022\u2022\u2022\u2022";

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS_FILE, Context.MODE_PRIVATE);
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    private static SecretKey getOrCreateKey() throws Exception {
        KeyStore ks = KeyStore.getInstance(KEYSTORE_TYPE);
        ks.load(null);
        if (ks.containsAlias(KEY_ALIAS)) {
            KeyStore.Entry entry = ks.getEntry(KEY_ALIAS, null);
            if (entry instanceof KeyStore.SecretKeyEntry) {
                return ((KeyStore.SecretKeyEntry) entry).getSecretKey();
            }
            diag("key vault: keystore entry has an unexpected type,"
                + " replacing the wrapping key");
            ks.deleteEntry(KEY_ALIAS);
        }
        KeyGenerator gen = KeyGenerator.getInstance(
            KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_TYPE);
        KeyGenParameterSpec spec = new KeyGenParameterSpec.Builder(
                KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(KEY_SIZE_BITS)
            .build();
        gen.init(spec);
        return gen.generateKey();
    }

    /**
     * Encrypt and store the key for one provider record. A null or
     * empty key removes any stored key instead. Never throws; a
     * keystore failure falls back to app-private storage as
     * described in the class comment.
     */
    public static void put(Context ctx, String recordId, String key) {
        putSecret(ctx, recordId, key);
    }

    /**
     * The stored key for one provider record, or null when none is
     * stored or the stored value cannot be unwrapped. Never throws
     * and never logs any part of the key.
     */
    public static String get(Context ctx, String recordId) {
        return getSecret(ctx, recordId);
    }

    /** Remove the stored key for one provider record. */
    public static void remove(Context ctx, String recordId) {
        removeSecret(ctx, recordId);
    }

    /**
     * Encrypt and store one secret value under an arbitrary
     * vault key (KG9: a provider's header list or proxy record,
     * stored beside its API key under a prefixed key). The wrap
     * is the same one the API keys get. A null or empty value
     * removes any stored value instead. Never throws and never
     * logs any part of the value.
     */
    public static void putSecret(Context ctx, String vaultKey,
                                 String value) {
        if (vaultKey == null || vaultKey.isEmpty()) {
            diag("key vault: put refused, vault key missing");
            return;
        }
        if (value == null || value.isEmpty()) {
            removeSecret(ctx, vaultKey);
            return;
        }
        try {
            Cipher cipher = Cipher.getInstance(TRANSFORMATION);
            cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey());
            byte[] iv = cipher.getIV();
            byte[] ct = cipher.doFinal(
                value.getBytes(StandardCharsets.UTF_8));
            byte[] blob = new byte[iv.length + ct.length];
            System.arraycopy(iv, 0, blob, 0, iv.length);
            System.arraycopy(ct, 0, blob, iv.length, ct.length);
            prefs(ctx).edit()
                .putString(vaultKey,
                    Base64.encodeToString(blob, Base64.NO_WRAP))
                .apply();
        } catch (Exception e) {
            diag("key vault: keystore wrap failed ("
                + e.getClass().getSimpleName()
                + "), storing the value in app-private storage only");
            try {
                prefs(ctx).edit()
                    .putString(vaultKey, FALLBACK_PREFIX + value)
                    .apply();
            } catch (Exception inner) {
                diag("key vault: fallback store failed ("
                    + inner.getClass().getSimpleName() + ")");
            }
        }
    }

    /**
     * The stored secret under one vault key, or null when none
     * is stored or the stored value cannot be unwrapped. Never
     * throws and never logs any part of the value.
     */
    public static String getSecret(Context ctx, String vaultKey) {
        if (vaultKey == null || vaultKey.isEmpty()) return null;
        String stored;
        try {
            stored = prefs(ctx).getString(vaultKey, null);
        } catch (Exception e) {
            diag("key vault: read failed ("
                + e.getClass().getSimpleName() + ")");
            return null;
        }
        if (stored == null || stored.isEmpty()) return null;
        if (stored.startsWith(FALLBACK_PREFIX)) {
            return stored.substring(FALLBACK_PREFIX.length());
        }
        try {
            byte[] blob = Base64.decode(stored, Base64.NO_WRAP);
            if (blob.length <= GCM_IV_BYTES) {
                diag("key vault: stored value too short to unwrap");
                return null;
            }
            byte[] iv = Arrays.copyOfRange(blob, 0, GCM_IV_BYTES);
            byte[] ct = Arrays.copyOfRange(blob, GCM_IV_BYTES, blob.length);
            Cipher cipher = Cipher.getInstance(TRANSFORMATION);
            cipher.init(Cipher.DECRYPT_MODE, getOrCreateKey(),
                new GCMParameterSpec(GCM_TAG_BITS, iv));
            return new String(cipher.doFinal(ct), StandardCharsets.UTF_8);
        } catch (Exception e) {
            diag("key vault: unwrap failed ("
                + e.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /** Remove the stored secret under one vault key. */
    public static void removeSecret(Context ctx, String vaultKey) {
        if (vaultKey == null || vaultKey.isEmpty()) return;
        try {
            prefs(ctx).edit().remove(vaultKey).apply();
        } catch (Exception e) {
            diag("key vault: remove failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }

    /**
     * The display form of a key: an empty string for no key, and
     * exactly eight bullet marks for any key that exists. No real
     * characters of the key ever appear in the result.
     */
    public static String mask(String key) {
        if (key == null || key.isEmpty()) return "";
        return MASK;
    }
}
