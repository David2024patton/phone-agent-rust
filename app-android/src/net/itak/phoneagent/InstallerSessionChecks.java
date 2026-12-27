package net.itak.phoneagent;

import android.content.Context;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.os.Build;

import java.io.File;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Enumeration;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/**
 * The checks that run inside the PackageInstaller session
 * path itself (U25), on top of the download path's
 * verifyUpdateFile gate. Before installViaSystem creates any
 * session, this module re-reads the candidate file and checks
 * three things the session path used to take on trust:
 *
 * 1. Minimum SDK: the candidate's minSdkVersion must not be
 *    newer than the Android version level this device runs,
 *    or the system installer would refuse it mid-commit with
 *    a raw error.
 * 2. ABI: when the candidate carries native libraries, at
 *    least one of its ABI folders must match one of the ABI
 *    names this device supports. A candidate with no native
 *    libraries runs anywhere and passes.
 * 3. Signer: one of the candidate's signing certificates must
 *    be byte for byte one of this app's own signing
 *    certificates, checked here in the session path itself,
 *    not only inside verifyUpdateFile.
 *
 * Every refusal comes back as a plain-words reason; the
 * caller puts it on the refused pop-up and the diagnostics
 * channel, and no session is created. The on and off switch
 * is the core's named setting update_session_checks_enabled
 * in core/01-config, mirrored here the way
 * UpdateInstallPolicy mirrors its settings.
 */
public final class InstallerSessionChecks {
    private InstallerSessionChecks() {}

    /** The session checks switch, mirrored from the core
     *  setting update_session_checks_enabled (default on). */
    public static final boolean ENABLED = true;

    /** The folder prefix native libraries live under inside
     *  an APK, mirrored from the core setting
     *  update_session_abi_lib_prefix. */
    public static final String ABI_LIB_PREFIX = "lib/";

    /**
     * Runs all three session checks against the candidate
     * file. Returns null when the file passes, else the
     * refusal reason in plain words.
     */
    public static String check(Context ctx, File apk) {
        PackageManager pm = ctx.getPackageManager();
        PackageInfo info = pm.getPackageArchiveInfo(
            apk.getAbsolutePath(),
            PackageManager.GET_SIGNING_CERTIFICATES);
        if (info == null || info.applicationInfo == null) {
            return "the file does not parse as an app package";
        }
        String problem = minSdkProblem(
            info.applicationInfo.minSdkVersion, Build.VERSION.SDK_INT);
        if (problem != null) return problem;
        problem = abiProblem(apkAbis(apk), Build.SUPPORTED_ABIS);
        if (problem != null) return problem;
        return signerProblem(pm, ctx, info);
    }

    /** The minimum SDK check, pure so it can be exercised
     *  without a device: the candidate must not require a
     *  newer Android version level than the device runs. A
     *  candidate whose minimum could not be read is refused,
     *  because an unread value is not a check that passed. */
    static String minSdkProblem(int candidateMinSdk, int deviceSdk) {
        if (candidateMinSdk <= 0) {
            return "the update's minimum Android version could"
                + " not be read, so it was not installed";
        }
        if (candidateMinSdk > deviceSdk) {
            return "the update needs Android version level "
                + candidateMinSdk + " or newer, and this device"
                + " runs level " + deviceSdk
                + ", so it cannot be installed here";
        }
        return null;
    }

    /** The ABI check, pure: a candidate with no native
     *  libraries passes; otherwise at least one of its ABI
     *  names must be one the device supports. */
    static String abiProblem(Set<String> apkAbis, String[] deviceAbis) {
        if (apkAbis == null || apkAbis.isEmpty()) return null;
        if (deviceAbis != null) {
            for (String abi : deviceAbis) {
                if (abi != null && apkAbis.contains(abi)) return null;
            }
        }
        return "the update's built-in code is only for "
            + String.join(", ", apkAbis)
            + ", and this device uses "
            + (deviceAbis == null ? "none of those"
                                  : String.join(", ", deviceAbis))
            + ", so it cannot run here";
    }

    /** The ABI names an APK carries, read from its zip entry
     *  names: the second path segment of every entry under
     *  the lib folder. An unreadable file yields an empty
     *  set; the parse and signer checks judge readability. */
    static Set<String> apkAbis(File apk) {
        Set<String> abis = new LinkedHashSet<>();
        try (ZipFile zip = new ZipFile(apk)) {
            Enumeration<? extends ZipEntry> entries = zip.entries();
            while (entries.hasMoreElements()) {
                String abi = abiOfEntry(entries.nextElement().getName());
                if (abi != null) abis.add(abi);
            }
        } catch (Exception e) {
            Core.nativeDiag("session checks: the update file's"
                + " contents could not be listed: " + e.getMessage());
        }
        return abis;
    }

    /** The ABI name one zip entry belongs to, or null when
     *  the entry is not a native library under the lib
     *  folder. Pure, so the extraction is testable alone. */
    static String abiOfEntry(String entryName) {
        if (entryName == null || !entryName.startsWith(ABI_LIB_PREFIX)) {
            return null;
        }
        String rest = entryName.substring(ABI_LIB_PREFIX.length());
        int slash = rest.indexOf('/');
        if (slash <= 0 || slash == rest.length() - 1) return null;
        return rest.substring(0, slash);
    }

    /** The signer check, run here in the session path: one
     *  of the candidate's signing certificates must be byte
     *  for byte one of the running app's own. The certificate
     *  lists come from Updater.signerCerts, the one shared
     *  reader both gates use. */
    private static String signerProblem(PackageManager pm, Context ctx,
                                        PackageInfo candidate) {
        List<byte[]> candidateCerts =
            Updater.signerCerts(candidate.signingInfo);
        if (candidateCerts.isEmpty()) {
            return "the file's signing certificate could not be read";
        }
        PackageInfo mine;
        try {
            mine = pm.getPackageInfo(ctx.getPackageName(),
                PackageManager.GET_SIGNING_CERTIFICATES);
        } catch (Exception e) {
            return "this app's own signing certificate could not be read";
        }
        List<byte[]> myCerts = Updater.signerCerts(mine.signingInfo);
        String problem = signerMismatch(candidateCerts, myCerts);
        if (problem != null) return problem;
        return null;
    }

    /** The signer comparison, pure: passes when any candidate
     *  certificate equals any of this app's certificates. */
    static String signerMismatch(List<byte[]> candidateCerts,
                                 List<byte[]> myCerts) {
        if (myCerts == null || myCerts.isEmpty()) {
            return "this app's own signing certificate could not be read";
        }
        for (byte[] candidateCert : candidateCerts) {
            for (byte[] myCert : myCerts) {
                if (Arrays.equals(candidateCert, myCert)) return null;
            }
        }
        return "the file is signed with a different key than this app,"
            + " so it is not an update from the same maker";
    }

    /** The certificate list shape the pure helpers consume,
     *  kept as a plain list so tests need no Android types. */
    static List<byte[]> certList(byte[]... certs) {
        List<byte[]> out = new ArrayList<>();
        if (certs != null) out.addAll(Arrays.asList(certs));
        return out;
    }
}
